//! Evaluation: the sheet top to bottom with a symbol table. Each region gets its own result or its
//! own error; an error never stops the rest of the sheet.
use crate::latex;
use crate::parse::{self, Error, Node, Span, Stmt, E};
use crate::sheet::{Kind, Region, Sheet};
use crate::units::{self, Dim, NONE, TEMP};
use serde::Serialize;
use std::collections::HashMap;

/// A value: one number or a vector, in SI base units, with its dimension. `abs` marks an absolute
/// temperature (given in °C or °F); `logic` marks the result of a comparison. `im` holds the imaginary
/// parts of a complex value (empty when it is real); `nm` marks a force times a length, shown in N·m;
/// `pi` is the power of π in a plain number (2π: 1, 1/(2π): −1); `w` marks a frequency made with it (ω = 2πf), shown in rad/s.
/// Neither changes the dimension, so nothing worked out from ω (ωτ, ωL/R) is taken for an angle.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Val { pub v: Vec<f64>, pub dim: Dim, pub abs: bool, pub vec: bool, pub logic: bool, pub im: Vec<f64>, pub nm: bool, pub pi: i8, pub w: bool, pub rows: usize, pub cyc: bool }

impl Val {
    pub fn num(x: f64, dim: Dim) -> Self { Self { v: vec![x], dim, ..Default::default() } }
    pub fn plain(x: f64) -> Self { Self::num(x, NONE) }
    fn vector(v: Vec<f64>, dim: Dim) -> Self { Self { v, dim, vec: true, ..Default::default() } }
    /// The first value (a scalar's value); NaN for an empty vector, never a panic.
    pub fn x(&self) -> f64 { self.v.first().copied().unwrap_or(f64::NAN) }
    pub fn cx(&self) -> bool { !self.im.is_empty() }
    /// More than one value: a vector of one entry (a one-row table's column) is one value where one is needed.
    pub fn many(&self) -> bool { self.vec && self.v.len() != 1 }
    /// A one-entry vector as the single value it holds (a starting value or guess keeps no brackets).
    fn one(self) -> Self { if self.many() || self.mat() { self } else { Val { vec: false, ..self } } }
    /// A matrix keeps its entries row by row in `v`, with `rows` rows (0 for a number or a vector).
    pub fn mat(&self) -> bool { self.rows > 0 }
    /// (rows, columns): a vector is a column, a number is 1 × 1.
    pub fn shape(&self) -> (usize, usize) { if self.rows > 0 { (self.rows, self.v.len() / self.rows) } else if self.vec { (self.v.len(), 1) } else { (1, 1) } }
    /// Value k as (real, imaginary); a scalar gives its one value for every k.
    fn at(&self, k: usize) -> (f64, f64) { let i = if self.many() { k } else { 0 }; (self.v.get(i).copied().unwrap_or(f64::NAN), self.im.get(i).copied().unwrap_or(0.0)) }
    /// A complex value whose imaginary parts are negligible is real (j² = −1, not −1 + 0j).
    /// A real part that is round-off beside its imaginary part is zero (polar(1, 90°) is 1j).
    fn tidy(mut self) -> Self {
        if self.im.iter().zip(&self.v).all(|(b, a)| b.abs() <= 1e-13 * a.abs() || *b == 0.0) { self.im.clear(); }
        for (a, b) in self.v.iter_mut().zip(&self.im) { if a.abs() <= 1e-13 * b.abs() { *a = 0.0; } }
        self
    }
}

type R<T> = Result<T, Error>;
fn fail<T>(msg: impl Into<String>, at: Span) -> R<T> { Err(Error { msg: msg.into(), at }) }

const GREEK: [(&str, &str); 34] = [
    ("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ε"), ("zeta", "ζ"), ("eta", "η"), ("theta", "θ"), ("iota", "ι"), ("kappa", "κ"),
    ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"), ("pi", "π"), ("rho", "ρ"), ("sigma", "σ"), ("tau", "τ"), ("upsilon", "υ"), ("phi", "φ"), ("chi", "χ"),
    ("psi", "ψ"), ("omega", "ω"), ("Gamma", "Γ"), ("Delta", "Δ"), ("Theta", "Θ"), ("Lambda", "Λ"), ("Xi", "Ξ"), ("Pi", "Π"), ("Sigma", "Σ"), ("Phi", "Φ"),
    ("Psi", "Ψ"), ("Omega", "Ω"), ("varphi", "ϕ"),
];
pub fn greek(word: &str) -> Option<&'static str> { GREEK.iter().find(|g| g.0 == word).map(|g| g.1) }
pub fn greek_name(sym: &str) -> Option<&'static str> { GREEK.iter().find(|g| g.1 == sym).map(|g| g.0) }

/// One spelling per name: Greek words become letters, so `sigma_allow` and `σ_allow` are the same name.
pub fn canon(name: &str) -> String {
    name.split('_').map(|p| greek(p).unwrap_or(p)).collect::<Vec<_>>().join("_")
}

/// Built-in constants (a name defined on the sheet takes their place).
fn constant(name: &str) -> Option<Val> {
    Some(match name {
        "π" => Val { pi: 1, ..Val::plain(std::f64::consts::PI) },
        "e" => Val::plain(std::f64::consts::E),
        "g" => Val::num(9.806_65, [1, 0, -2, 0, 0, 0, 0, 0]),
        "R" => Val::num(8.314_462_618, [2, 1, -2, -1, 0, -1, 0, 0]),
        "σ_SB" => Val::num(5.670_374_419e-8, [0, 1, -3, -4, 0, 0, 0, 0]),
        "N_A" => Val::num(6.022_140_76e23, [0, 0, 0, 0, 0, -1, 0, 0]),
        "k_B" => Val::num(1.380_649e-23, [2, 1, -2, -1, 0, 0, 0, 0]),
        "c_0" => Val::num(299_792_458.0, [1, 0, -1, 0, 0, 0, 0, 0]),
        "g_c" => Val::plain(1.0),
        "i" | "j" => Val { im: vec![1.0], ..Val::plain(0.0) },
        _ => return None,
    })
}
pub const CONSTANTS: [(&str, &str); 9] = [("π", "pi, 3.14159…"), ("j", "the imaginary unit √−1 (also i); 4j is 4 times j"), ("e", "Euler's number, 2.71828…"), ("g", "standard gravity, 9.80665 m/s²"), ("R", "molar gas constant, 8.314462618 J/(mol·K)"),
    ("σ_SB", "Stefan–Boltzmann constant, 5.670374419×10⁻⁸ W/(m²·K⁴)"), ("N_A", "Avogadro constant, 6.02214076×10²³ /mol"), ("k_B", "Boltzmann constant, 1.380649×10⁻²³ J/K"), ("c_0", "speed of light, 299792458 m/s")];

/// Built-in functions: name, arguments, what it does (for help and the window's menus).
/// Water, steam and gas properties (0.2.6); listed apart so the main list stays readable.
pub const FLUID_FUNCTIONS: [(&str, &str); 27] = [
    ("water_rho(T, p)", "density of water or steam (IAPWS-IF97); any two of T, p, h, s, x"), ("water_v(T, p)", "specific volume"),
    ("water_h(T, p)", "specific enthalpy, also water_h(p, s) for an expansion"), ("water_u(T, p)", "specific internal energy"),
    ("water_s(T, p)", "specific entropy"), ("water_cp(T, p)", "specific heat at constant pressure"), ("water_cv(T, p)", "specific heat at constant volume"),
    ("water_w(T, p)", "speed of sound"), ("water_T(p, h)", "temperature, such as from a pressure and an enthalpy"), ("water_p(T, x)", "pressure"),
    ("water_x(p, h)", "vapour fraction (thermodynamic quality outside the dome)"), ("water_mu(T, p)", "dynamic viscosity (IAPWS 2008)"),
    ("water_nu(T, p)", "kinematic viscosity"), ("water_k(T, p)", "thermal conductivity (IAPWS 2011)"), ("water_Pr(T, p)", "Prandtl number"),
    ("water_psat(T)", "saturation pressure at a temperature"), ("water_Tsat(p)", "saturation temperature at a pressure"), ("water_sigma(T)", "surface tension (IAPWS 2014)"),
    ("gas_cp(air, T)", "specific heat of a gas: air, N2, O2, Ar, CO2, H2, He or CH4"), ("gas_cv(air, T)", "specific heat at constant volume"),
    ("gas_gamma(air, T)", "ratio of specific heats cp/cv"), ("gas_h(air, T)", "enthalpy above 25 °C"), ("gas_s(air, T, p)", "entropy (ideal gas)"),
    ("gas_rho(air, T, p)", "density (ideal gas)"), ("gas_mu(air, T)", "dynamic viscosity"), ("gas_k(air, T)", "thermal conductivity"), ("gas_Pr(air, T)", "Prandtl number"),
];

/// A name of the core functions, which the sheet's own names may not take. The engineering modules' functions
/// (dynamic systems, signals) are only called with brackets, and a sheet's own function of the same name wins, so
/// their names stay free for older sheets: a program std(x) =, a symbol conv in exact maths.
pub fn reserved(k: &str) -> bool { FUNCTIONS.iter().chain(FLUID_FUNCTIONS.iter()).any(|f| f.0.split('(').next() == Some(k)) || ["gas_M", "gas_R", "gas_nu"].contains(&k) }

/// A built-in function's name (not one of the sheet's own).
pub fn builtin_name(k: &str) -> bool { FUNCTIONS.iter().chain(FLUID_FUNCTIONS.iter()).chain(crate::dynsys::FUNCTIONS.iter()).chain(crate::signal::FUNCTIONS.iter()).chain(crate::pipeflow::FUNCTIONS.iter()).chain(crate::heat::FUNCTIONS.iter()).chain(crate::electrical::FUNCTIONS.iter()).chain(crate::mechanical::FUNCTIONS.iter()).chain(crate::hvac::FUNCTIONS.iter()).chain(crate::calculus::FUNCTIONS.iter()).chain(crate::numeric::FUNCTIONS.iter()).chain(crate::stats::FUNCTIONS.iter()).any(|f| f.0.split('(').next() == Some(k)) || ["gas_M", "gas_R", "gas_nu"].contains(&k) }

pub const FUNCTIONS: [(&str, &str); 50] = [
    ("to_abs(p, p_atm)", "a gauge pressure as an absolute pressure, over the atmosphere p_atm"), ("to_gauge(p, p_atm)", "an absolute pressure as a gauge pressure (barg)"),
    ("sqrt(x)", "square root"), ("cbrt(x)", "cube root"), ("abs(x)", "absolute value"), ("exp(x)", "e to the power x"), ("ln(x)", "natural logarithm"), ("log(x)", "logarithm base 10"),
    ("sin(x)", "sine (x in rad, or with deg)"), ("cos(x)", "cosine"), ("tan(x)", "tangent"), ("asin(x)", "inverse sine (an angle)"), ("acos(x)", "inverse cosine"), ("atan(x)", "inverse tangent"),
    ("atan2(y, x)", "angle of the point (x, y)"), ("sinh(x)", "hyperbolic sine"), ("cosh(x)", "hyperbolic cosine"), ("tanh(x)", "hyperbolic tangent"),
    ("min(a, b, …)", "smallest value"), ("max(a, b, …)", "largest value"), ("round(x, n)", "x rounded to n decimals"), ("floor(x)", "round down"), ("ceil(x)", "round up"),
    ("if(test, a, b)", "a when the test holds, otherwise b"), ("sum(v)", "sum of a vector"), ("mean(v)", "mean of a vector"), ("len(v)", "number of values"),
    ("interp(x, xs, ys)", "straight-line interpolation in a table"), ("hypot(a, b)", "√(a² + b²)"),
    ("re(z)", "real part of a complex value"), ("im(z)", "imaginary part"), ("arg(z)", "angle of a complex value"), ("conj(z)", "complex conjugate"),
    ("polar(r, θ)", "the complex value r∠θ; also written r∠θ (or r/_θ)"), ("par(a, b, …)", "values in parallel: 1/(1/a + 1/b + …), for impedances"),
    ("db(x)", "decibels of a ratio: 20·log₁₀|x|"),
    ("simplify(e)", "an expression in lowest terms: like terms collected, fractions cancelled"), ("expand(e)", "an expression multiplied out: (x + 1)² → x² + 2x + 1"),
    ("factor(e)", "an expression as a product: x² − 1 → (x − 1)(x + 1)"),
    ("transpose(M)", "rows and columns swapped"), ("inv(M)", "inverse of a square matrix (also M^-1)"), ("det(M)", "determinant of a square matrix"),
    ("lsolve(A, b)", "x with A x = b, a linear system"), ("identity(n)", "the n × n identity matrix"), ("dot(a, b)", "dot product of two vectors"),
    ("points(xs, ys)", "measured points on a plot, beside the curves: plot H(Q), points(Q_d, H_d) for Q in …"),
    ("cross(a, b)", "cross product of two 3-vectors"), ("norm(v)", "length of a vector (Frobenius norm of a matrix)"), ("rows(M)", "number of rows"), ("cols(M)", "number of columns"),
];

/// How long one line, and the whole sheet, may take before they are stopped (the window waits for the sheet). Debug builds
/// (the tests) run about ten times slower.
pub const LINE_TIME: std::time::Duration = std::time::Duration::from_secs(if cfg!(debug_assertions) { 50 } else { 5 });
pub const SHEET_TIME: std::time::Duration = std::time::Duration::from_secs(if cfg!(debug_assertions) { 200 } else { 20 });
const LINE_TIME_MSG: &str = "This line took more than 5 seconds to work out and was stopped: lighten it (fewer points, a shorter range, simpler functions inside).";
const SHEET_TIME_MSG: &str = "Not worked out: the sheet took more than 20 seconds in all, so the lines from here on were stopped. Lighten the slow lines above.";

const PANIC_MSG: &str = "Calc could not work this line out (an internal error, which is a bug): please report it with the line. The rest of the sheet is worked out.";

/// Messages about a limit of the whole line or of nesting, which no function name should prefix.
fn plain_limit(m: &str) -> bool { m == CALLS_MSG || m == crate::prog::LINE_MSG || m == LINE_TIME_MSG || m == SHEET_TIME_MSG || m.contains("call each other more than 40 deep") }

/// How many calls of the sheet's own functions one line may make (about five seconds of work).
pub const MAX_CALLS: u64 = 5_000_000;
const CALLS_MSG: &str = "The functions on this line were called more than 5,000,000 times in all: a function that calls another more than once, many levels deep, multiplies the work at each level.";

pub struct Env {
    pub vars: HashMap<String, Val>,
    pub funcs: HashMap<String, (Vec<String>, Node)>,
    /// The unit each name is shown in on its own line, so substituted values read the same.
    pub shown: HashMap<String, String>,
    /// Names that hold an exact expression from simplify, expand or factor (y = expand((x+1)^2)).
    pub exprs: HashMap<String, crate::sym::RatF>,
    /// The fitted values a fitted function was made with (0.2.7), put in place while it runs.
    pub fitted: HashMap<String, Vec<(String, Val)>>,
    /// The states of solved differential equations (0.2.8), each a function of time: the solution and its index.
    pub odes: HashMap<String, (std::sync::Arc<crate::ode::Solved>, usize, bool)>,
    /// Functions written as programs (0.2.5).
    pub progs: HashMap<String, std::sync::Arc<crate::prog::Prog>>,
    /// Times round the loops of programs on the current line (a plot calls a function once per point).
    steps: u64,
    /// When this line and the whole sheet must stop (`late`: 1 for the line, 2 for the sheet), checked every 1024 evaluations.
    line_end: Option<std::time::Instant>,
    sheet_end: Option<std::time::Instant>,
    evals: u32,
    late: u8,
    /// Calls of the sheet's own functions on this line: a function that calls another twice, many levels deep, doubles the work at each level.
    calls: u64,
    /// Names a program sets only on some paths, not set on this run.
    unset: std::collections::HashSet<String>,
    /// The sheet's own units by symbol, so one used above its line is said to be further down.
    pub(crate) later_units: std::collections::HashSet<String>,
    /// Names that are defined further down the sheet, or whose own line has an error.
    later: HashMap<String, bool>,
    /// The line (from 1) whose error took each name's value away (0.2.33), for the message where it is used.
    failed: HashMap<String, usize>,
    /// Names whose values come from a material's typical values (0.3.3), directly or through other lines: the material.
    from_mat: HashMap<String, Vec<String>>,
    /// Materials whose values are typical values for a generic grade (draft).
    mat_draft: std::collections::HashSet<String>,
    pub(crate) depth: u32,
    /// A study (0.2.27): the sheet (when it has a study), the index of the line being worked out, and while the lines
    /// above a study are worked out again, the input it holds at one value (and whether a line set it).
    sheet: Option<std::sync::Arc<Sheet>>,
    at: usize,
    held: Option<(String, Val)>,
    held_used: bool,
    bad: Vec<usize>,
}

impl Env {
    /// One more round of a program's loop on this line; the count so far.
    /// Whether the line's or the sheet's time is up (and which, in `late`).
    fn past(&mut self) -> bool {
        let now = std::time::Instant::now();
        if self.sheet_end.is_some_and(|t| now > t) { self.late = 2; } else if self.line_end.is_some_and(|t| now > t) { self.late = 1; }
        self.late != 0
    }
    pub(crate) fn tick(&mut self) -> u64 { self.steps += 1; self.steps }
    pub(crate) fn steps(&self) -> u64 { self.steps }

    pub fn new() -> Self { Self { vars: HashMap::new(), funcs: HashMap::new(), shown: HashMap::new(), exprs: HashMap::new(), progs: HashMap::new(), fitted: HashMap::new(), odes: HashMap::new(), later_units: Default::default(), steps: 0, calls: 0, line_end: None, sheet_end: None, evals: 0, late: 0, unset: Default::default(), later: HashMap::new(), failed: HashMap::new(), from_mat: HashMap::new(), mat_draft: Default::default(), depth: 0, sheet: None, at: 0, held: None, held_used: false, bad: vec![] } }

    /// What a name is for exact maths: a plain number (as a fraction), a kept expression, or a symbol.
    fn look(&self, v: &str) -> crate::sym::Look {
        use crate::sym::Look;
        let k = canon(v);
        if let Some(r) = self.exprs.get(&k) { return Look::Expr(r.clone()); }
        // A name the sheet would refuse on a numeric line is refused here too, rather than taken for a symbol.
        if !self.vars.contains_key(&k) {
            if self.funcs.contains_key(&k) || self.progs.contains_key(&k) || self.odes.contains_key(&k) || reserved(&k) { return Look::Refuse(format!("{k} is a function; exact maths works on names and numbers.")); }
            match self.later.get(&k) {
                Some(true) => return Look::Refuse(format!("{k} has an error on its own line.")),
                Some(false) => return Look::Refuse(format!("{k} is defined further down: move its line above this one.")),
                None => {}
            }
        }
        let val = self.vars.get(&k).cloned().or_else(|| if matches!(k.as_str(), "π" | "e") { None } else { constant(&k) });
        match val {
            None => Look::Symbol,
            Some(x) if x.cx() => Look::Refuse(format!("{k} is complex; exact maths works on real numbers.")),
            Some(x) if x.vec => Look::Refuse(format!("{k} is a vector; exact maths works on single values.")),
            Some(x) if !units::is_none(&x.dim) => Look::Refuse(format!("{k} has units; exact maths works on plain numbers and symbols.")),
            Some(x) => crate::sym::fraction(x.x(), 1_000_000).map(Look::Value).unwrap_or_else(|| Look::Refuse(format!("{k} = {} is not a fraction exact maths can keep.", fmt_plain(x.x(), 6)))),
        }
    }

    /// A name whose line failed: said with the line, so the error is followed to its cause.
    fn failed_msg(&self, k: &str) -> String {
        match self.failed.get(k) { Some(n) => format!("{} has an error on its own line (line {n}), so it has no value here.", show(k)), None => format!("{} has an error on its own line.", show(k)) }
    }

    /// A line that failed takes its names' values away, an earlier value included (0.2.33: a check passed on the value
    /// a failed redefinition had replaced). A later line that defines the name again gives it a value again.
    fn forget(&mut self, k: &str, line: usize) {
        self.vars.remove(k);
        self.funcs.remove(k);
        self.exprs.remove(k);
        self.progs.remove(k);
        self.fitted.remove(k);
        self.odes.remove(k);
        self.later.insert(k.to_string(), true);
        self.failed.insert(k.to_string(), line);
    }

    fn var(&self, name: &str, at: Span) -> R<Val> {
        let k = canon(name);
        if let Some(v) = self.vars.get(&k) { return Ok(v.clone()); }
        if self.exprs.contains_key(&k) { return fail(format!("{k} is an expression, not a value: use it inside simplify, expand or factor, such as factor({k})."), at); }
        // A name whose line failed is that error, not the constant it may share a name with (i, j, e, g).
        if self.later.get(&k) == Some(&true) { return fail(self.failed_msg(&k), at); }
        if let Some(v) = constant(&k) { return Ok(v); }
        if self.unset.contains(&k) { return fail(format!("{} is set by the program above only on a path it did not take this time.", show(&k)), at); }
        match self.later.get(&k) {
            Some(true) => fail(self.failed_msg(&k), at),
            Some(false) => fail(format!("{} is defined further down: move its line above this one.", show(&k)), at),
            None if env_unit_later(self, name) => fail(format!("{name} is a unit defined further down: move its line above this one."), at),
            None if units::find(name).is_some() => fail(format!("“{name}” is a unit: put a number before it (1 {name})."), at),
            None => match near(name, self.vars.keys().map(|v| v.as_str()).chain(CONSTANTS.iter().map(|c| c.0)).chain(["pi"])) {
                Some(s) => fail(format!("{} is not defined: did you mean {s}?", show(&k)), at),
                None => fail(format!("{} is not defined. Define it above this line, such as {} = 1.", show(&k), name), at),
            },
        }
    }

    pub fn eval(&mut self, n: &Node) -> R<Val> {
        self.evals = self.evals.wrapping_add(1);
        if self.late != 0 || (self.evals & 1023 == 0 && self.past()) { return fail(if self.late == 2 { SHEET_TIME_MSG } else { LINE_TIME_MSG }, n.at); }
        match &n.e {
            E::Num(x, u) => Ok(match u {
                None => Val::plain(*x),
                // A torque typed as a force times a length (50 N*m, 2 kN·m) keeps that reading in later lines; 50 J stays energy.
                Some(u) => Val { v: vec![x * u.factor + u.offset], dim: u.dim, abs: u.offset != 0.0 || units::is_gauge(&u.text), nm: units::same(&u.dim, &ENERGY) && u.text.contains('*'), cyc: in_hz(u), ..Default::default() },
            }),
            E::Im(_, e) => { let v = self.eval(e)?; if v.abs { return fail("A temperature cannot be imaginary.", n.at); } Ok(Val { im: v.v.clone(), v: vec![0.0; v.v.len()], ..v }.tidy()) }
            E::Mat(matrix, rows) => {
                // Every entry a single real value with the same units; a matrix is kept row by row.
                // A vector may hold complex values (phasors, impedances), as fft gives; a matrix holds real ones.
                let (mut v, mut im, mut dim, mut abs): (Vec<f64>, Vec<f64>, Option<Dim>, Option<bool>) = (vec![], vec![], None, None);
                if rows.len() * rows[0].len() > 10_000 { return fail("A matrix holds at most 10,000 values.", n.at); }
                for x in rows.iter().flatten() {
                    let e = self.eval(x)?;
                    if *matrix { real(&e, "A matrix", x.at)?; }
                    if e.many() { return fail("An entry of a matrix is one value.", x.at); }
                    // A vector may hold temperatures (20 °C, 30 °C), as a range or a table column does; a matrix may not.
                    if e.abs && *matrix { return fail(ABS_MAT, x.at); }
                    if abs.is_some_and(|a| a != e.abs) { return fail(if units::same(&e.dim, &PRESS) { "Every entry needs the same kind of pressure: all gauge (barg), or none." } else { "Every entry needs the same kind of temperature: all in °C (or °F), or all differences." }, x.at); }
                    abs = Some(e.abs);
                    match dim { Some(d) if !units::same(&d, &e.dim) => return fail(format!("Every entry needs the same units: this is {}, the first is {}.", dim_name(&e.dim), dim_name(&d)), x.at), None => dim = Some(e.dim), _ => {} }
                    v.push(e.x());
                    im.push(e.at(0).1);
                }
                if im.iter().all(|y| *y == 0.0) { im.clear(); }
                Ok(Val { v, im, dim: dim.unwrap_or(NONE), abs: abs.unwrap_or(false), vec: true, rows: if *matrix { rows.len() } else { 0 }, ..Default::default() })
            }
            E::Index(a, idx) => {
                let base = self.eval(a)?;
                if !self.eval(a)?.vec { return fail("Only a vector or a matrix has entries.", n.at); }
                let ix = idx.iter().map(|x| { let v = self.eval(x)?; if !units::is_none(&v.dim) || v.cx() || v.vec || v.x().fract() != 0.0 || v.x() < 1.0 { return fail("An index is a whole number from 1.", x.at); } Ok(v.x() as usize) }).collect::<R<Vec<usize>>>()?;
                let (r, c) = base.shape();
                let k = match (base.mat(), ix.as_slice()) {
                    (true, [i, j]) if *i <= r && *j <= c => (i - 1) * c + j - 1,
                    (false, [i]) if base.vec && *i <= r => i - 1,
                    (true, [_, _]) | (false, [_]) => return fail(format!("Out of range: {} has {r} row{}{}.", if let E::Var(v) = &a.e { show(&canon(v)) } else { "this".into() }, if r == 1 { "" } else { "s" }, if base.mat() { format!(" and {c} column{}", if c == 1 { "" } else { "s" }) } else { String::new() }), n.at),
                    (true, _) => return fail("A matrix entry needs a row and a column: M[1, 2].", n.at),
                    _ => return fail(if base.vec { "A vector entry needs one index: v[2]." } else { "Only a vector or a matrix has entries." }, n.at),
                };
                let (x, y) = base.at(k);
                Ok(Val { v: vec![x], im: if base.cx() { vec![y] } else { vec![] }, dim: base.dim, abs: base.abs, ..Default::default() })
            }
            E::Unit(e, u) => {
                let v = self.eval(e)?;
                // (3 + 4j) Ω gives a plain number its unit; it is not a conversion of a value that has one.
                if !units::is_none(&v.dim) { return fail(format!("A unit after brackets needs a plain number inside, not {}; to show a result in {}, choose it in the result's unit menu.", dim_name(&v.dim), units::pretty(&u.text)), n.at); }
                bin("*", v, Val { cyc: in_hz(u), ..Val::num(u.factor, u.dim) }, n.at, n.at)
            }
            E::Var(s) => self.var(s, n.at),
            E::Group(e) => self.eval(e),
            E::Neg(e) => { let mut v = self.eval(e)?; v.v.iter_mut().chain(v.im.iter_mut()).for_each(|x| *x = -*x); v.abs = gauge(&v); v.logic = false; Ok(v) }
            E::Bin(op, a, b) => { let (x, y) = (self.eval(a)?, self.eval(b)?); bin(op, x, y, n.at, b.at) }
            E::Call(f, args) => self.call(f, args, n.at),
        }
    }

    fn call(&mut self, f: &str, args: &[Node], at: Span) -> R<Val> {
        let k = canon(f);
        if self.later.get(&k) == Some(&true) && !builtin_name(f) && !self.odes.contains_key(&k) && !self.funcs.contains_key(&k) && !self.progs.contains_key(&k) { return fail(format!("{} has an error on its own line.", show(&k)), at); }
        if let Some((s, i, rate)) = self.odes.get(&k).cloned() {
            if args.len() != 1 { return fail(format!("{f} takes one value: the {}.", if units::same(&s.tdim, &[0, 0, 1, 0, 0, 0, 0, 0]) { "time" } else { "variable" }), at); }
            let a = self.eval(&args[0])?;
            real(&a, f, args[0].at)?;
            if a.mat() { return fail(format!("{f} takes a value or a vector."), args[0].at); }
            if !units::same(&a.dim, &s.tdim) { return fail(format!("{f} takes {}, not {}.", dim_name(&s.tdim), dim_name(&a.dim)), args[0].at); }
            let (t0, t1) = (s.path.ts[0], *s.path.ts.last().unwrap_or(&s.path.ts[0]));
            let tol = 1e-12 * (t1 - t0).abs();
            let mut v = vec![];
            for t in &a.v {
                if *t < t0 - tol || *t > t1 + tol || !t.is_finite() {
                    // Both ends in the unit of the end: from 0 s to 10 s.
                    let fm = Fmt { digits: 4, eng: false, us: false, polar: false, exact: false };
                    let r = |x: f64, u: &str| show_val(&Val { v: vec![x], dim: s.tdim, abs: s.tabs, ..Default::default() }, u, &fm);
                    let (hi, _, _, u) = r(t1, "");
                    return fail(format!("{f} is solved from {} to {hi} only.", r(t0, &u).0), args[0].at);
                }
                v.push(if rate { s.path.slope(i, t.clamp(t0, t1)) } else { s.path.at(i, t.clamp(t0, t1)) });
            }
            // The highest derivative is the rate of the last state: its units over time, never absolute.
            return Ok(Val { v, dim: if rate { units::div(&s.dims[i], &s.tdim) } else { s.dims[i] }, abs: s.abs[i] && !rate, vec: a.vec, ..Default::default() });
        }
        if let Some(p) = self.progs.get(&k).cloned() {
            self.calls += 1;
            if self.calls > MAX_CALLS { return fail(CALLS_MSG, at); }
            if self.steps > crate::prog::MAX_LINE { return fail(crate::prog::LINE_MSG, at); }
            let params = &p.head.as_ref().expect("a function program").1;
            if params.len() != args.len() { return fail(format!("{f} takes {} value{}.", params.len(), if params.len() == 1 { "" } else { "s" }), at); }
            if self.depth > 40 { return fail(format!("{f}: functions call each other more than 40 deep here (one may call itself without end)."), at); }
            let vals = args.iter().map(|a| self.eval(a)).collect::<R<Vec<_>>>()?;
            // Its parameters and the names it sets are its own: put back afterwards.
            let mut keys: Vec<String> = params.iter().chain(&p.sets).map(|n| canon(n)).collect();
            keys.dedup();
            let saved: Vec<(String, Option<Val>)> = keys.iter().map(|k| (k.clone(), self.vars.get(k).cloned())).collect();
            let saved_x: Vec<(String, crate::sym::RatF)> = keys.iter().filter_map(|k| self.exprs.get(k).map(|x| (k.clone(), x.clone()))).collect();
            for (n, v) in params.iter().zip(vals) { self.vars.insert(canon(n), v); }
            self.depth += 1;
            let mut steps = 0;
            let r = crate::prog::exec(self, &p.body, &mut steps);
            self.depth -= 1;
            for (k, v) in saved { match v { Some(v) => { self.vars.insert(k, v); } None => { self.vars.remove(&k); } } }
            self.exprs.extend(saved_x);
            return match r {
                Ok(crate::prog::Flow::Return(v)) => Ok(v),
                Ok(_) => fail(format!("{f} ended without return: give it a return line."), at),
                Err(e) => fail(if e.msg.starts_with("In ") || plain_limit(&e.msg) { e.msg } else { format!("In {f}: {}", e.msg) }, at),
            };
        }
        if let Some((params, body)) = self.funcs.get(&k).cloned() {
            self.calls += 1;
            if self.calls > MAX_CALLS { return fail(CALLS_MSG, at); }
            if params.len() != args.len() { return fail(format!("{f} takes {} value{}.", params.len(), if params.len() == 1 { "" } else { "s" }), at); }
            if self.depth > 40 { return fail(format!("{f}: functions call each other more than 40 deep here (one may call itself without end)."), at); }
            let vals = args.iter().map(|a| self.eval(a)).collect::<R<Vec<_>>>()?;
            let bound = self.fitted.get(&k).cloned().unwrap_or_default();
            let saved: Vec<(String, Option<Val>)> = params.iter().map(|p| canon(p)).chain(bound.iter().map(|b| b.0.clone())).map(|p| (p.clone(), self.vars.get(&p).cloned())).collect();
            for (n, v) in bound { self.vars.insert(n, v); }
            for (p, v) in params.iter().zip(vals) { self.vars.insert(canon(p), v); }
            self.depth += 1;
            let r = self.eval(&body);
            self.depth -= 1;
            for (p, v) in saved.into_iter().rev() { match v { Some(v) => { self.vars.insert(p, v); } None => { self.vars.remove(&p); } } }
            // The innermost function names itself once ("In f: …"); the limits of the whole line need no name.
            return r.map_err(|e| if e.at.0 < body.at.0 || e.at.1 > body.at.1 || e.msg.starts_with("In ") || plain_limit(&e.msg) { Error { msg: e.msg, at } } else { Error { msg: format!("In {f}: {}", e.msg), at } });
        }
        #[cfg(test)]
        if f == "test_panic" { panic!("a bug, for the tests"); }
        // Calculus (0.2.18): integral and derivative bind their variable while the expression is worked out.
        if crate::calculus::is_fn(f) { return crate::calculus::call(self, f, args, at); }
        // Dynamic systems (0.2.11) take a transfer function by its name: poles(G), step(G, t).
        if crate::dynsys::is_fn(f) { return crate::dynsys::call(self, f, args, at); }
        // Gas properties name the gas first: gas_cp(air, 300 K).
        if let Some(prop) = f.strip_prefix("gas_").filter(|_| builtin_name(f)) {
            let g = match args.first().map(|a| &a.e) { Some(E::Var(g)) => crate::fluids::gas(g), _ => None };
            let Some(g) = g else { return fail(format!("{f} needs a gas first: {}.", crate::fluids::gas_ids().join(", ")), at) };
            let vals = args[1..].iter().map(|a| self.eval(a)).collect::<R<Vec<_>>>()?;
            if vals.iter().any(blank) { return fail(format!("{f}: a value is blank (an empty table cell) or not a number."), at); }
            if vals.iter().any(gauge) { return fail(format!("{f} takes an absolute pressure: convert the gauge pressure with to_abs(p, p_atm)."), at); }
            return crate::propfn::gas(f, prop, g, &vals, at);
        }
        if let Some(prop) = f.strip_prefix("water_").filter(|_| builtin_name(f)) {
            let vals = args.iter().map(|a| self.eval(a)).collect::<R<Vec<_>>>()?;
            if vals.iter().any(blank) { return fail(format!("{f}: a value is blank (an empty table cell) or not a number."), at); }
            if vals.iter().any(gauge) { return fail(format!("{f} takes an absolute pressure: convert the gauge pressure with to_abs(p, p_atm)."), at); }
            return crate::propfn::water(f, prop, &vals, at);
        }
        // An unknown function is named before its values are worked out (root(x^2 - 2, x) is about root, not x).
        if !builtin_name(f) && !["log10", "points", "if"].contains(&f) && !crate::sym::OPS.contains(&f) {
            if self.later.get(&k) == Some(&false) { return fail(format!("{f} is defined further down: move its line above this one."), at); }
            let mine: Vec<&str> = self.funcs.keys().chain(self.progs.keys()).chain(self.odes.keys()).map(|x| x.as_str()).collect();
            let all = FUNCTIONS.iter().chain(FLUID_FUNCTIONS.iter()).chain(crate::dynsys::FUNCTIONS.iter()).chain(crate::signal::FUNCTIONS.iter()).chain(crate::pipeflow::FUNCTIONS.iter()).chain(crate::heat::FUNCTIONS.iter()).chain(crate::electrical::FUNCTIONS.iter()).chain(crate::mechanical::FUNCTIONS.iter()).chain(crate::hvac::FUNCTIONS.iter()).chain(crate::calculus::FUNCTIONS.iter()).chain(crate::numeric::FUNCTIONS.iter()).chain(crate::stats::FUNCTIONS.iter()).filter_map(|x| x.0.split('(').next());
            return match near(f, mine.into_iter().chain(all)) {
                Some(s) => fail(format!("{f} is not a function: did you mean {s}?"), at),
                None => fail(format!("{f} is not a function. Define it first, such as {f}(x) = 2*x."), at),
            };
        }
        let n = args.len();
        let want = |m: usize| -> R<()> { if n == m { Ok(()) } else { fail(format!("{f} takes {m} value{}.", if m == 1 { "" } else { "s" }), at) } };
        if f == "points" { return fail("points(xs, ys) marks measured values on a plot: plot H(Q), points(Q_d, H_d) for Q in 0 .. 150 m^3/h.", at); }
        if crate::sym::OPS.contains(&f) { return fail(format!("{f} gives an expression, not a value: write it on its own line, such as {f}((x + 1)^2) or y = {f}(…)."), at); }
        if f == "if" {
            want(3)?;
            let c = self.eval(&args[0])?;
            real(&c, "if", at)?;
            if blank(&c) { return fail("A value here is blank (an empty table cell) or not a number.", args[0].at); }
            if !c.many() { return if c.x() != 0.0 { self.eval(&args[1]) } else { self.eval(&args[2]) }; }
            let (a, b) = (self.eval(&args[1])?, self.eval(&args[2])?);
            if !units::same(&a.dim, &b.dim) { return fail("Both choices of if must have the same units.", at); }
            if a.cx() || b.cx() { return fail("if over a vector needs real choices.", at); }
            if [&a, &b].iter().any(|v| v.many() && v.v.len() != c.v.len()) { return fail(format!("if over {} values needs choices of one value or {} values.", c.v.len(), c.v.len()), at); }
            let pick = |i: usize, v: &Val| if v.many() { v.v.get(i).copied().unwrap_or(f64::NAN) } else { v.x() };
            return Ok(Val { v: c.v.iter().enumerate().map(|(i, t)| if *t != 0.0 { pick(i, &a) } else { pick(i, &b) }).collect(), vec: true, ..a });
        }
        let vals = args.iter().map(|a| self.eval(a)).collect::<R<Vec<_>>>()?;
        // The mean, median and sorted order of gauge pressures are gauge pressures.
        if matches!(f, "mean" | "median" | "sort") && vals.len() == 1 && gauge(&vals[0]) {
            let r = self.call_vals(f, vec![Val { abs: false, ..vals[0].clone() }], at)?;
            return Ok(Val { abs: units::same(&r.dim, &PRESS), ..r });
        }
        if vals.iter().any(gauge) && !matches!(f, "to_abs" | "to_gauge" | "min" | "max" | "len" | "rows" | "cols") { return fail(format!("{f} cannot take a gauge pressure: convert it first with to_abs(p, p_atm).", ), at); }
        self.call_vals(f, vals, at)
    }

    /// A built-in function of values already worked out.
    fn call_vals(&mut self, f: &str, vals: Vec<Val>, at: Span) -> R<Val> {
        if !matches!(f, "len" | "rows" | "cols") && vals.iter().any(blank) { return fail(format!("{f}: a value is blank (an empty table cell) or not a number."), at); }
        // Signal processing (0.2.12) works on vectors of samples.
        if crate::signal::is_fn(f) { return crate::signal::call(f, vals, at); }
        // Pumps and fluids (0.2.13): pipe flow, specific speeds, orifice plates, pressure waves.
        if crate::pipeflow::is_fn(f) { return crate::pipeflow::call(f, vals, at); }
        // Process and heat transfer (0.2.14): heat exchangers, convection correlations, the error function.
        if crate::heat::is_fn(f) { return crate::heat::call(f, vals, at); }
        // Electrical (0.2.15): cables, short circuits, power factor, symmetrical components, lines, machines.
        if crate::electrical::is_fn(f) { return crate::electrical::call(f, vals, at); }
        // Mechanical and structural (0.2.16): stress, fatigue, buckling, thick cylinders, bearings, gears.
        if crate::mechanical::is_fn(f) { return crate::mechanical::call(f, vals, at); }
        // HVAC (0.2.17): moist air and ducts.
        if crate::hvac::is_fn(f) { return crate::hvac::call(f, vals, at); }
        // Numeric tools (0.2.26): splines, 2-D interpolation, eigenvalues and eigenvectors.
        if crate::numeric::is_fn(f) { return crate::numeric::call(f, vals, at); }
        // Statistics and special functions (0.2.27): median, variance, quantiles, correlation, distributions, gamma.
        if crate::stats::is_fn(f) { return crate::stats::call(f, vals, at); }
        builtin(f, vals, at)
    }
}

impl Default for Env { fn default() -> Self { Self::new() } }

/// Checks, comparisons, ranges, solve, plot and tables work on real values only.
pub fn real(v: &Val, what: &str, at: Span) -> R<()> {
    if v.cx() { return fail(format!("{what} needs a real value, not a complex one: use abs, re, im or arg."), at); }
    Ok(())
}

fn same_or(a: &Val, b: &Val, what: &str, at: Span) -> R<()> {
    if units::same(&a.dim, &b.dim) { return Ok(()); }
    // A standard volume (moles of gas) beside an actual volume: they differ by the gas's state.
    let std = (0..8).all(|i| match i { 0 => (a.dim[0] - b.dim[0]).abs() == 3, 5 => a.dim[5] - b.dim[5] == if a.dim[0] > b.dim[0] { -1 } else { 1 }, _ => a.dim[i] == b.dim[i] });
    let zero = |p: &Val, q: &Val| units::is_none(&p.dim) && p.x() == 0.0 && gauge(q);
    if zero(a, b) || zero(b, a) { return fail("Give 0 with its unit here: 0 barg and 0 bar are not the same pressure.", at); }
    let hint = if std { " A standard volume (Nm3, Sm3, scf) counts the gas, in moles; an actual volume depends on its pressure and temperature: convert with V = n*Z*R*T/p." } else { "" };
    fail(format!("Cannot {what} {} and {}: the units do not match.{hint}", dim_name(&a.dim), dim_name(&b.dim)), at)
}

/// A plain word for a dimension, for messages: "a length", "a pressure", or its SI units.
pub fn dim_name(d: &Dim) -> String {
    let named: [(&str, Dim); 14] = [("a plain number", NONE), ("a length", [1, 0, 0, 0, 0, 0, 0, 0]), ("a mass", [0, 1, 0, 0, 0, 0, 0, 0]), ("a time", [0, 0, 1, 0, 0, 0, 0, 0]),
        ("a temperature", TEMP), ("an area", [2, 0, 0, 0, 0, 0, 0, 0]), ("a volume", [3, 0, 0, 0, 0, 0, 0, 0]), ("a force", [1, 1, -2, 0, 0, 0, 0, 0]),
        ("a pressure", [-1, 1, -2, 0, 0, 0, 0, 0]), ("an energy", [2, 1, -2, 0, 0, 0, 0, 0]), ("a power", [2, 1, -3, 0, 0, 0, 0, 0]), ("a speed", [1, 0, -1, 0, 0, 0, 0, 0]),
        ("a flow", [3, 0, -1, 0, 0, 0, 0, 0]), ("a current", [0, 0, 0, 0, 1, 0, 0, 0])];
    named.iter().find(|x| units::same(&x.1, d)).map(|x| x.0.to_string()).unwrap_or_else(|| format!("a value in {}", units::label(d)))
}

/// Value by value; a single value (or a one-entry vector, as a one-row table's column) goes with every entry.
fn zip(a: &Val, b: &Val, at: Span, f: impl Fn(f64, f64) -> f64) -> R<Vec<f64>> {
    match (a.many(), b.many()) {
        (false, false) => Ok(vec![f(a.x(), b.x())]),
        (true, false) => Ok(a.v.iter().map(|x| f(*x, b.x())).collect()),
        (false, true) => Ok(b.v.iter().map(|y| f(a.x(), *y)).collect()),
        (true, true) if a.v.len() == b.v.len() => Ok(a.v.iter().zip(&b.v).map(|(x, y)| f(*x, *y)).collect()),
        _ => fail(format!("These vectors have different lengths ({} and {}).", a.v.len(), b.v.len()), at),
    }
}

fn ang(a: &Dim, b: &Dim) -> i8 { if a[7] != 0 { a[7] } else { b[7] } }

/// A blank table cell is not a number: it is refused where it is used, never taken as false or skipped.
fn blank(v: &Val) -> bool { v.v.iter().chain(&v.im).any(|x| x.is_nan()) }

pub fn bin(op: &str, a: Val, b: Val, at: Span, rat: Span) -> R<Val> {
    if blank(&a) || blank(&b) { return fail("A value here is blank (an empty table cell) or not a number.", at); }
    let r = bin_raw(op, a, b, at, rat)?;
    if r.v.iter().chain(&r.im).any(|x| !x.is_finite()) { return fail("The result is too large to hold (beyond about 10³⁰⁸) or not a number.", at); }
    if r.dim.iter().any(|e| e.unsigned_abs() > 60) { return fail("Units with powers above 60 cannot be worked out.", at); }
    Ok(r.tidy())
}

const FORCE: Dim = [1, 1, -2, 0, 0, 0, 0, 0];
const ENERGY: Dim = [2, 1, -2, 0, 0, 0, 0, 0];

/// A force (or a load per length) times a length reads as a moment in N·m rather than J; a plain
/// factor keeps that reading (F·d/2), and so does adding two moments.
fn moment(op: &str, a: &Val, b: &Val, dim: &Dim) -> bool {
    let force = |v: &Val| units::same(&v.dim, &FORCE) || units::same(&v.dim, &[0, 1, -2, 0, 0, 0, 0, 0]);
    match op {
        "+" | "-" => a.nm || b.nm,
        "*" => units::same(dim, &ENERGY) && dim[7] == 0 && (force(a) || force(b) || (a.nm && units::is_none(&b.dim)) || (b.nm && units::is_none(&a.dim))),
        "/" => a.nm && units::is_none(&b.dim) && dim[7] == 0,
        _ => false,
    }
}

/// A matrix from its shape and entries: n × 1 is a vector, 1 × 1 a number.
const ABS_MAT: &str = "A matrix cannot hold absolute temperatures; use differences (K).";

fn mat_val(r: usize, c: usize, v: Vec<f64>, dim: Dim) -> Val {
    match (r, c) { (1, 1) => Val::num(v[0], dim), (_, 1) => Val { v, dim, vec: true, ..Default::default() }, _ => Val { v, dim, vec: true, rows: r, ..Default::default() } }
}

/// The matrix product of (m × k) and (k × n), entries row by row.
fn matmul(a: &[f64], (m, k): (usize, usize), b: &[f64], n: usize) -> Vec<f64> {
    let mut out = vec![0.0; m * n];
    for i in 0..m { for t in 0..k { let x = a[i * k + t]; if x != 0.0 { for j in 0..n { out[i * n + j] += x * b[t * n + j]; } } } }
    out
}

/// The rows of a square matrix, for the LU factorisation.
fn rows_of(a: &[f64], n: usize) -> Vec<Vec<f64>> { (0..n).map(|i| a[i * n..(i + 1) * n].to_vec()).collect() }

/// The inverse of a square matrix from one LU factorisation; None when singular.
fn inverse(a: &[f64], n: usize) -> Option<Vec<f64>> {
    let lu = crate::solve::Lu::new(rows_of(a, n))?;
    let mut out = vec![0.0; n * n];
    for j in 0..n {
        let col = lu.solve(&(0..n).map(|i| if i == j { 1.0 } else { 0.0 }).collect::<Vec<_>>())?;
        for i in 0..n { out[i * n + j] = col[i]; }
    }
    Some(out)
}

/// Matrix functions work on differences, not absolute temperatures.
fn no_abs(a: &[Val], at: Span) -> R<()> { if a.iter().any(|v| v.abs) { fail(ABS_MAT, at) } else { Ok(()) } }

/// Arithmetic with a matrix (+ − × ÷ and powers): entry by entry with a number or a matrix of the same shape; × of two is the
/// matrix product (rows of the first by columns of the second); a square matrix to a whole power, −1 its inverse.
fn mat_bin(op: &str, a: &Val, b: &Val, at: Span, rat: Span) -> R<Val> {
    if a.cx() || b.cx() { return fail("Matrices of complex values are not supported.", at); }
    if a.abs || b.abs { return fail(ABS_MAT, at); }
    let (sa, sb) = (a.shape(), b.shape());
    let scalar = |v: &Val| !v.vec;
    let each = |f: &dyn Fn(f64, f64) -> f64, dim: Dim| -> R<Val> {
        let (r, c) = if scalar(a) { sb } else { sa };
        if !scalar(a) && !scalar(b) && sa != sb { return fail(format!("These have different shapes ({}×{} and {}×{}).", sa.0, sa.1, sb.0, sb.1), at); }
        let v = (0..r * c).map(|k| f(if scalar(a) { a.x() } else { a.v[k] }, if scalar(b) { b.x() } else { b.v[k] })).collect();
        Ok(mat_val(r, c, v, dim))
    };
    match op {
        "+" | "-" => { same_or(a, b, if op == "+" { "add" } else { "subtract" }, at)?; each(&|x, y| if op == "+" { x + y } else { x - y }, a.dim) }
        "*" if scalar(a) || scalar(b) => each(&|x, y| x * y, units::mul(&a.dim, &b.dim)),
        "*" => {
            if sa.1 != sb.0 { return fail(format!("A {}×{} times a {}×{}: the columns of the first must match the rows of the second.", sa.0, sa.1, sb.0, sb.1), at); }
            if sa.0 * sb.1 > 10_000 { return fail(format!("A {}×{} result: a matrix holds at most 10,000 values.", sa.0, sb.1), at); }
            Ok(mat_val(sa.0, sb.1, matmul(&a.v, sa, &b.v, sb.1), units::mul(&a.dim, &b.dim)))
        }
        "/" if scalar(b) => { if b.x() == 0.0 { return fail("Division by zero.", rat); } each(&|x, y| x / y, units::div(&a.dim, &b.dim)) }
        "/" => fail("To divide by a matrix, multiply by its inverse: A*inv(B).", rat),
        "^" => {
            if !scalar(b) || !units::is_none(&b.dim) || b.x().fract() != 0.0 || b.x().abs() > 64.0 { return fail("A matrix power is a whole number up to 64 (−1 for the inverse).", rat); }
            if sa.0 != sa.1 { return fail("Only a square matrix has powers.", at); }
            let n = sa.0;
            let mut base = a.v.clone();
            if b.x() < 0.0 { base = inverse(&a.v, n).ok_or_else(|| Error { msg: "This matrix has no inverse (it is singular).".into(), at })?; }
            let mut r: Vec<f64> = (0..n * n).map(|k| if k / n == k % n { 1.0 } else { 0.0 }).collect();
            for _ in 0..b.x().abs() as usize { r = matmul(&r, (n, n), &base, n); }
            Ok(mat_val(n, n, r, pow_dim(&a.dim, b.x(), at)?))
        }
        _ => { same_or(a, b, "compare", at)?; let mut v = each(&|x, y| { let t = |x: f64, y: f64| (x - y).abs() <= 1e-12 * x.abs().max(y.abs()); (match op { "<" => x < y, "<=" => x <= y || t(x, y), ">" => x > y, ">=" => x >= y || t(x, y), "==" => t(x, y), _ => !t(x, y) }) as u8 as f64 }, NONE)?; v.logic = true; Ok(v) }
    }
}

/// The values of a range `a .. b` or `a, next .. b` (a range line, or a program's for loop).
pub(crate) fn range_vals(env: &mut Env, start: &Node, next: Option<&Node>, end: &Node) -> R<Val> {
    // Ends in cycles and radians (0 Hz .. 600 rpm) are both taken in cycles.
    let (a, b) = same_turns(env.eval(start)?, env.eval(end)?);
    real(&a, "A range", start.at)?;
    real(&b, "A range", end.at)?;
    if a.many() || b.many() { return fail("A range goes between single values.", (start.at.0, end.at.1)); }
    // A bare 0 at the start takes the unit of the rest: L = 0, 1 m .. 3 m.
    let a = if a.x() == 0.0 && units::is_none(&a.dim) { Val { dim: b.dim, ..a } } else { a };
    let st = match next { Some(n) => { let c = env.eval(n)?; real(&c, "A range", n.at)?; same_or(&a, &c, "use", n.at)?; bin("-", c, a.clone(), n.at, n.at)? } None => Val::num(1.0, a.dim) };
    let st = if units::is_none(&st.dim) && !units::is_none(&b.dim) && next.is_none() { return fail("Give the step with its unit: x = 0, 10 m .. 100 m.", end.at) } else { st };
    same_or(&a, &b, "use", end.at)?;
    if st.x() == 0.0 || (b.x() - a.x()) / st.x() < 0.0 { return fail("The step must go from the first value towards the last.", end.at); }
    let count = ((b.x() - a.x()) / st.x() + 1e-9).floor() + 1.0;
    if !(1.0..=100_000.0).contains(&count) { return fail("A range holds at most 100,000 values.", end.at); }
    let n = count as usize;
    Ok(Val { abs: a.abs, ..Val::vector((0..n).map(|i| a.x() + st.x() * i as f64).collect(), a.dim) })
}

/// The units of a value to a power: whole exponents only (x^2, x^0.5 of an area); the angle tag is soft.
fn pow_dim(d: &Dim, p: f64, at: Span) -> R<Dim> {
    let mut dim = NONE;
    for (i, (o, x)) in dim.iter_mut().zip(d).enumerate() {
        let e = *x as f64 * p;
        if i == 7 && (e - e.round()).abs() > 1e-9 { *o = 0; continue; }
        if (e - e.round()).abs() > 1e-9 { return fail(format!("{} to the power {} has no unit; divide by a unit first, such as (L/(1 m))^{}.", upper(&dim_name(d)), fmt_plain(p, 4), fmt_plain(p, 4)), at); }
        *o = e.round() as i8;
    }
    Ok(dim)
}

/// Complex arithmetic, value by value: (re, im) pairs.
fn cmul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) { (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0) }
fn cdiv(a: (f64, f64), b: (f64, f64)) -> (f64, f64) { let d = b.0 * b.0 + b.1 * b.1; ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d) }
fn cexp(a: (f64, f64)) -> (f64, f64) { let r = a.0.exp(); (r * a.1.cos(), r * a.1.sin()) }
fn cln(a: (f64, f64)) -> (f64, f64) { (a.0.hypot(a.1).ln(), a.1.atan2(a.0)) }
fn csin(a: (f64, f64)) -> (f64, f64) { (a.0.sin() * a.1.cosh(), a.0.cos() * a.1.sinh()) }
fn ccos(a: (f64, f64)) -> (f64, f64) { (a.0.cos() * a.1.cosh(), -a.0.sin() * a.1.sinh()) }
fn csinh(a: (f64, f64)) -> (f64, f64) { (a.0.sinh() * a.1.cos(), a.0.cosh() * a.1.sin()) }
fn ccosh(a: (f64, f64)) -> (f64, f64) { (a.0.cosh() * a.1.cos(), a.0.sinh() * a.1.sin()) }
fn csqrt(a: (f64, f64)) -> (f64, f64) { let r = a.0.hypot(a.1); (((r + a.0) / 2.0).sqrt(), ((r - a.0) / 2.0).sqrt().copysign(a.1)) }

/// The number of values an operation on a and b gives (vectors must match).
fn count(a: &Val, b: &Val, at: Span) -> R<usize> {
    match (a.many(), b.many()) {
        (false, false) => Ok(1),
        (true, false) => Ok(a.v.len()),
        (false, true) => Ok(b.v.len()),
        (true, true) if a.v.len() == b.v.len() => Ok(a.v.len()),
        _ => fail(format!("These vectors have different lengths ({} and {}).", a.v.len(), b.v.len()), at),
    }
}

/// The one power of a vector of powers on a value with units: every entry the same (to round-off), so the result has one unit.
fn one_power(b: &Val, rat: Span) -> R<f64> {
    let p = match b.v.first() { Some(p) if !b.v.iter().any(|x| x.is_nan()) => *p, Some(_) => return fail("A power is blank or not a number.", rat), None => return fail("The vector of powers is empty.", rat) };
    if b.v.iter().any(|x| (x - p).abs() > 1e-9 * p.abs().max(1.0)) { return fail("With units, a vector of powers must be one power for every entry, so the result has one unit: take the units out first, as (x/(1 m))^p.", rat); }
    Ok(p)
}

fn bin_complex(op: &str, a: Val, b: Val, at: Span, rat: Span) -> R<Val> {
    let n = count(&a, &b, at)?;
    let dim = match op {
        "+" | "-" => { same_or(&a, &b, if op == "+" { "add" } else { "subtract" }, at)?; let mut d = a.dim; d[7] = ang(&a.dim, &b.dim); d }
        "*" => units::mul(&a.dim, &b.dim),
        "/" => { if !b.vec && b.x() == 0.0 && b.at(0).1 == 0.0 { return fail("Division by zero.", rat); } units::div(&a.dim, &b.dim) }
        "^" => {
            if !units::is_none(&b.dim) { return fail(format!("A power must be a plain number, not {}.", dim_name(&b.dim)), rat); }
            if b.cx() && !units::is_none(&a.dim) { return fail("A complex power needs a plain number below it.", at); }
            // A vector of powers on a plain number (an angle too, whose tag a power drops) works entry by entry.
            if b.cx() || (b.vec && units::is_none(&a.dim)) { NONE } else { pow_dim(&a.dim, if b.vec { one_power(&b, rat)? } else { b.x() }, at)? }
        }
        "<" | "<=" | ">" | ">=" | "==" | "!=" => return fail("Complex values cannot be compared: compare abs(z), re(z) or im(z).", at),
        o => return fail(format!("“{o}” cannot be used here."), at),
    };
    let (mut re, mut im) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for k in 0..n {
        let (x, y) = (a.at(k), b.at(k));
        let r = match op {
            "+" => (x.0 + y.0, x.1 + y.1),
            "-" => (x.0 - y.0, x.1 - y.1),
            "*" => cmul(x, y),
            "/" => cdiv(x, y),
            // 0 to a power is 0 only when the power's real part is positive.
            _ if x == (0.0, 0.0) => if y.0 > 0.0 { (0.0, 0.0) } else { (f64::NAN, 0.0) },
            _ => cexp(cmul(y, cln(x))),
        };
        re.push(r.0);
        im.push(r.1);
    }
    Ok(Val { v: re, im, dim, vec: a.vec || b.vec, nm: moment(op, &a, &b, &dim), ..Default::default() })
}

/// 2π times a frequency in cycles (Hz), or 2π over a period, is an angular frequency, shown in rad/s; ω/(2π) is
/// back in Hz. A plain number made with π keeps its mark through plain factors (2*pi, pi/30), and ω keeps
/// its mark through plain factors and sums of angular frequencies.
fn angular(op: &str, a: &Val, b: &Val, mut r: Val) -> Val {
    let plain = |v: &Val| units::is_none(&v.dim) && v.dim[7] == 0;
    let freq = |v: &Val| units::same(&v.dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && v.dim[7] == 0;
    let angvel = |v: &Val| units::same(&v.dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && v.dim[7] == 1;
    // Exactly 2π (or 1/(2π)): one turn in radians. ω/π is not a frequency in cycles.
    let tau = |p: &Val, inv: bool| plain(p) && !p.many() && p.pi == if inv { -1 } else { 1 } && { let t = if inv { 1.0 / std::f64::consts::TAU } else { std::f64::consts::TAU }; (p.x() - t).abs() < 1e-12 * t };
    // A factor 2π (π to the power +1) turns cycles into radians; 1/(2π) (power −1) turns them back.
    let up = |p: &Val| plain(p) && p.pi > 0;
    let down = |p: &Val| plain(p) && p.pi < 0;
    match op {
        "*" | "/" if plain(a) && plain(b) => r.pi = if op == "*" { a.pi.saturating_add(b.pi) } else { a.pi.saturating_sub(b.pi) },
        "*" if (up(a) && freq(b) && !b.w) || (up(b) && freq(a) && !a.w) => r.w = true,
        "*" if (down(a) && freq(b) && b.w) || (down(b) && freq(a) && a.w) => r.w = false,
        "/" if up(a) && units::same(&b.dim, &[0, 0, 1, 0, 0, 0, 0, 0]) && b.dim[7] == 0 => r.w = true,
        "/" if up(b) && freq(a) && a.w => r.w = false,
        "/" if down(b) && freq(a) && !a.w => r.w = true,
        // An angular speed typed in rad/s or rpm over 2π is cycles per second too (0.2.28).
        "/" if tau(b, false) && angvel(a) => { r.dim[7] = 0; r.w = false; }
        "*" if (tau(a, true) && angvel(b)) || (tau(b, true) && angvel(a)) => { r.dim[7] = 0; r.w = false; }
        "*" | "/" => r.w = freq(&r) && ((a.w && plain(b)) || (op == "*" && b.w && plain(a))),
        "+" | "-" => r.w = freq(&r) && (a.w || b.w),
        _ => {}
    }
    // Cycles stay marked through plain factors without π and through sums (0.2.33); rpm/(2π) is in cycles too.
    let bare = |p: &Val| plain(p) && p.pi == 0;
    r.cyc = freq(&r) && !r.w && match op {
        "*" | "/" if (tau(b, false) && angvel(a)) || (op == "*" && ((tau(a, true) && angvel(b)) || (tau(b, true) && angvel(a)))) => true,
        "*" => (a.cyc && bare(b)) || (b.cyc && bare(a)),
        "/" => a.cyc && bare(b),
        "+" | "-" => a.cyc || b.cyc,
        _ => false,
    };
    r
}

/// A unit in cycles a second: Hz and its multiples (a plain 1/s may be cycles or radians a second).
fn in_hz(u: &units::UnitExpr) -> bool { units::same(&u.dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && u.dim[7] == 0 && u.text.contains("Hz") }

/// How closely something is met, in words: "to round-off" below 1e-15 (the last figures of a double), else "to 3e-12
/// of its size" (`whose`: its or their).
fn rel_text(v: f64, whose: &str) -> String {
    if !v.is_finite() { return "to an unknown part".into(); }
    if v < 1e-15 { return "to round-off".into(); }
    // 2×10⁻¹⁴, as a person writes it, not 2e-14.
    let e = v.log10().floor() as i32;
    let m = (v / 10f64.powi(e)).round() as i64;
    let (m, e) = if m >= 10 { (1, e + 1) } else { (m, e) };
    let sup: String = e.to_string().chars().map(|c| match c { '-' => '⁻', d => ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][d.to_digit(10).unwrap_or(0) as usize] }).collect();
    let x = if e == 0 { m.to_string() } else if m == 1 { format!("10{sup}") } else { format!("{m}×10{sup}") };
    format!("to {x} of {whose} size")
}

/// A frequency counts cycles (Hz) and an angular speed radians (rad/s, rpm, or ω made as 2πf): before they are added,
/// subtracted or compared, both are put in cycles, one turn being 2π rad (0.2.33: 100 Hz <= 1000 rpm compared 100
/// with 104.7 rad/s and passed; it is 100 against 16.67 cycles a second).
fn radians(v: &Val) -> bool { units::same(&v.dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && (v.dim[7] == 1 || (v.w && v.dim[7] == 0)) }
/// Only a value known to be in cycles (typed in Hz, or made from one): a plain 1/s, such as ω = √(k/m) or v/r, may
/// be radians a second and is left as it is (the review of 0.2.33 found √(k/m) taken as cycles, so a FAIL passed).
fn cycles(v: &Val) -> bool { units::same(&v.dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && v.dim[7] == 0 && v.cyc && !v.w }
/// A plain 1/s that is not known to count cycles or radians.
fn bare_hz(v: &Val) -> bool { units::same(&v.dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && v.dim[7] == 0 && !v.cyc && !v.w }
pub(crate) fn in_cycles(v: Val) -> Val {
    if !radians(&v) { return v; }
    let k = 1.0 / std::f64::consts::TAU;
    let mut d = v.dim;
    d[7] = 0;
    Val { v: v.v.iter().map(|x| x * k).collect(), im: v.im.iter().map(|x| x * k).collect(), dim: d, w: false, cyc: true, ..v }
}
/// A pressure dimension, for gauge pressures.
const PRESS: Dim = [-1, 1, -2, 0, 0, 0, 0, 0];
/// A gauge pressure (0.3.1): a pressure over the local atmosphere, typed in barg, kPag, MPag or psig. It is kept
/// in the `abs` mark, which on a pressure means gauge (on a temperature, absolute).
pub(crate) fn gauge(v: &Val) -> bool { v.abs && units::same(&v.dim, &PRESS) }
thread_local! { static GAUGE_ATM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
const GAUGE_ATM_MSG: &str = "A pressure the size of the atmosphere is added to (or taken from) a gauge pressure here, and the result stays gauge. For the absolute pressure write to_abs(p, p_atm); if it is a real difference, this note can be ignored.";
const GAUGE_USE: &str = "A gauge pressure is over the atmosphere, so it is not multiplied, divided or raised to a power as it is: for a gas law or a pressure ratio convert it with to_abs(p, p_atm); for the pressure over the atmosphere (as in a wall stress) write p - 0 barg.";

/// What a gauge pressure can be in an operation: gauge ± a pressure difference is gauge, gauge − gauge a difference,
/// gauge compared with gauge; scaled by a plain number. The rest would mix it with an absolute pressure unseen.
fn gauge_rules(op: &str, a: &Val, b: &Val, at: Span) -> R<()> {
    let (ga, gb) = (gauge(a), gauge(b));
    let plain = |v: &Val| units::is_none(&v.dim) && !v.abs && !v.cx();
    // A plain pressure the size of the atmosphere added to (or taken from) a gauge pressure is likely the old way
    // of making it absolute; the result stays gauge, and its line says so.
    if matches!(op, "+" | "-") && ga != gb {
        let other = if ga { b } else { a };
        if units::same(&other.dim, &PRESS) && other.v.iter().any(|x| (0.9..=1.1).contains(&(x.abs() / 101_325.0))) { GAUGE_ATM.with(|g| g.set(true)); }
    }
    match op {
        "+" if ga && gb => fail("Two gauge pressures do not add: each is over the atmosphere. Subtract them for a difference, or convert them with to_abs(p, p_atm).", at),
        "-" if gb && !ga => fail("A pressure minus a gauge pressure mixes absolute and gauge: convert the gauge pressure with to_abs(p, p_atm), or write both as gauge (3 barg).", at),
        "+" | "-" => Ok(()),
        "<" | "<=" | ">" | ">=" | "==" | "!=" if ga != gb => fail("Compare a gauge pressure with a gauge pressure (such as 10 barg), or convert it first with to_abs(p, p_atm).", at),
        "<" | "<=" | ">" | ">=" | "==" | "!=" => Ok(()),
        "*" if (ga && plain(b)) || (gb && plain(a)) => Ok(()),
        "/" if ga && plain(b) => Ok(()),
        _ => fail(GAUGE_USE, at),
    }
}

/// Both in cycles when one counts cycles and the other radians; else as they are.
pub(crate) fn same_turns(a: Val, b: Val) -> (Val, Val) {
    if (radians(&a) && cycles(&b)) || (cycles(&a) && radians(&b)) { (in_cycles(a), in_cycles(b)) } else { (a, b) }
}

fn bin_raw(op: &str, a: Val, b: Val, at: Span, rat: Span) -> R<Val> {
    let (a, b) = if matches!(op, "+" | "-" | "<" | "<=" | ">" | ">=" | "==" | "!=") { same_turns(a, b) } else { (a, b) };
    let r = bin_raw2(op, &a, &b, at, rat)?;
    Ok(angular(op, &a, &b, r))
}

fn bin_raw2(op: &str, a: &Val, b: &Val, at: Span, rat: Span) -> R<Val> {
    let (a, b) = (a.clone(), b.clone());
    if gauge(&a) || gauge(&b) { gauge_rules(op, &a, &b, at)?; }
    // 230 V∠-30° is polar(230 V, -30°).
    // A bare number after ∠ is in degrees, as phasors are written (230∠-30); an angle keeps its own unit.
    if op == "∠" {
        let b = if units::is_none(&b.dim) && b.dim[7] == 0 && !b.cx() { Val { v: b.v.iter().map(|x| x.to_radians()).collect(), dim: units::ANGLE, ..b } } else { b };
        return builtin("polar", vec![a, b], at);
    }
    if a.mat() || b.mat() { return mat_bin(op, &a, &b, at, rat); }
    if a.cx() || b.cx() { return bin_complex(op, a, b, at, rat); }
    let vec = a.vec || b.vec;
    let mk = |v: Vec<f64>, dim: Dim, abs: bool| Val { v, dim, abs, vec, nm: moment(op, &a, &b, &dim), ..Default::default() };
    match op {
        "+" | "-" => {
            same_or(&a, &b, if op == "+" { "add" } else { "subtract" }, at)?;
            let mut dim = a.dim;
            dim[7] = ang(&a.dim, &b.dim);
            let abs = if op == "+" { a.abs || b.abs } else { a.abs && !b.abs };
            Ok(mk(zip(&a, &b, at, |x, y| if op == "+" { x + y } else { x - y })?, dim, abs))
        }
        "*" => {
            let abs = (a.abs && units::is_none(&b.dim)) || (b.abs && units::is_none(&a.dim));
            Ok(mk(zip(&a, &b, at, |x, y| x * y)?, units::mul(&a.dim, &b.dim), abs))
        }
        "/" => {
            if !b.vec && b.x() == 0.0 { return fail("Division by zero.", rat); }
            let abs = a.abs && units::is_none(&b.dim);
            Ok(mk(zip(&a, &b, at, |x, y| x / y)?, units::div(&a.dim, &b.dim), abs))
        }
        "^" => {
            if !units::is_none(&b.dim) { return fail(format!("A power must be a plain number, not {}.", dim_name(&b.dim)), rat); }
            // A vector of powers (a table's column, even of one row) works entry by entry on a plain number; with
            // units, every entry's power must be the same, so the result has one unit.
            let neg = |x: &f64, y: &f64| *x < 0.0 && y.is_finite() && y.fract() != 0.0;
            if a.v.iter().any(|x| *x < 0.0) && (if a.v.len() == b.v.len() { a.v.iter().zip(&b.v).any(|(x, y)| neg(x, y)) } else if a.v.len() == 1 || b.v.len() == 1 { a.v.iter().any(|x| b.v.iter().any(|y| neg(x, y))) } else { false }) {
                return fail("A negative number to a fractional power has no real value; for a cube root write cbrt(x).", at);
            }
            if units::is_none(&a.dim) && (a.dim[7] == 0 || b.vec) { return Ok(mk(zip(&a, &b, at, f64::powf)?, NONE, false)); }
            if b.vec { count(&a, &b, at)?; }
            let p = if b.vec { one_power(&b, rat)? } else { b.x() };
            if b.vec && !a.vec { return Ok(mk(vec![a.x().powf(p); b.v.len()], pow_dim(&a.dim, p, at)?, false)); }
            // With units, the power must give whole exponents (x^2, x^0.5 of an area, x^(1/3) of a volume).
            Ok(mk(a.v.iter().map(|x| x.powf(p)).collect(), pow_dim(&a.dim, p, at)?, false))
        }
        "<" | "<=" | ">" | ">=" | "==" | "!=" => {
            same_or(&a, &b, "compare", at)?;
            let tol = |x: f64, y: f64| (x - y).abs() <= 1e-12 * x.abs().max(y.abs());
            let v = zip(&a, &b, at, |x, y| (match op { "<" => x < y, "<=" => x <= y || tol(x, y), ">" => x > y, ">=" => x >= y || tol(x, y), "==" => tol(x, y), _ => !tol(x, y) }) as u8 as f64)?;
            Ok(Val { v, dim: NONE, vec, logic: true, ..Default::default() })
        }
        o => fail(format!("“{o}” cannot be used here."), at),
    }
}

fn builtin(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let n = a.len();
    let want = |m: usize| -> R<()> { if n == m { Ok(()) } else { fail(format!("{f} takes {m} value{}.", if m == 1 { "" } else { "s" }), at) } };
    let map = |v: &Val, dim: Dim, g: &dyn Fn(f64) -> f64| Val { v: v.v.iter().map(|x| g(*x)).collect(), dim, vec: v.vec, rows: v.rows, ..Default::default() };
    // A complex function, value by value; the result is complex.
    let cmap = |v: &Val, dim: Dim, g: &dyn Fn((f64, f64)) -> (f64, f64)| { let (re, im) = (0..v.v.len()).map(|k| g(v.at(k))).unzip(); Val { v: re, im, dim, vec: v.vec, ..Default::default() } };
    let plain = |v: &Val| -> R<()> { if units::is_none(&v.dim) { Ok(()) } else { Err(Error { msg: format!("{f} needs a plain number, not {}.", dim_name(&v.dim)), at }) } };
    let fail = |m: String| -> R<Val> { Err(Error { msg: m, at }) };
    if a.iter().any(|v| v.cx()) && !matches!(f, "abs" | "sqrt" | "exp" | "ln" | "re" | "im" | "arg" | "conj" | "sum" | "mean" | "len" | "sin" | "cos" | "tan" | "sinh" | "cosh" | "tanh" | "db" | "par") {
        return fail(format!("{f} needs real values: use abs, re, im or arg of a complex value."));
    }
    let r = match f {
        "sqrt" | "cbrt" => {
            want(1)?;
            let k = if f == "sqrt" { 2 } else { 3 };
            // The angle tag is soft: it is dropped when it does not divide evenly (∛ of N·m/rad is fine).
            if a[0].dim[..7].iter().any(|e| e % k != 0) { return fail(format!("{f} of {} has no unit; divide by a unit first, such as {f}(L/(1 m)).", dim_name(&a[0].dim))); }
            let dim = std::array::from_fn(|i| if i == 7 && a[0].dim[7] % k != 0 { 0 } else { a[0].dim[i] / k });
            if a[0].cx() { cmap(&a[0], dim, &csqrt) } else {
                if f == "sqrt" && a[0].v.iter().any(|x| *x < 0.0) { return fail("sqrt of a negative number.".into()); }
                map(&a[0], dim, &|x| if k == 2 { x.sqrt() } else { x.cbrt() })
            }
        }
        "to_abs" | "to_gauge" => {
            want(2)?;
            if !a.iter().all(|v| units::same(&v.dim, &PRESS)) { return fail(format!("{f} takes two pressures, such as {f}({}, 1.013 bar).", if f == "to_abs" { "3 barg" } else { "4 bar" })); }
            if gauge(&a[1]) { return fail("The atmosphere is an absolute pressure, such as 1.013 bar or 1 atm, not a gauge pressure.".into()); }
            if (f == "to_abs") != gauge(&a[0]) { return fail(if f == "to_abs" { "to_abs takes a gauge pressure, such as 3 barg: this one is absolute already (or a difference).".into() } else { "to_gauge takes an absolute pressure, such as 4 bar: this one is a gauge pressure already.".into() }); }
            let s = if f == "to_abs" { 1.0 } else { -1.0 };
            Val { v: zip(&a[0], &a[1], at, |x, y| x + s * y)?, dim: PRESS, abs: f == "to_gauge", vec: a[0].vec || a[1].vec, ..Default::default() }
        }
        "abs" => { want(1)?; Val { v: (0..a[0].v.len()).map(|k| { let (x, y) = a[0].at(k); x.hypot(y) }).collect(), im: vec![], abs: a[0].abs && !a[0].cx(), ..a[0].clone() } }
        "re" | "im" | "conj" => {
            want(1)?;
            let z = &a[0];
            match f {
                "re" => Val { im: vec![], abs: z.abs && !z.cx(), ..z.clone() },
                "im" => Val { v: (0..z.v.len()).map(|k| z.at(k).1).collect(), im: vec![], abs: false, ..z.clone() },
                _ => Val { im: z.im.iter().map(|y| -y).collect(), ..z.clone() },
            }
        }
        "db" => {
            want(1)?;
            plain(&a[0])?;
            let v: Vec<f64> = (0..a[0].v.len()).map(|k| { let (x, y) = a[0].at(k); 20.0 * x.hypot(y).log10() }).collect();
            if v.iter().any(|x| !x.is_finite()) { return fail("db of zero.".into()); }
            Val { v, vec: a[0].vec, ..Default::default() }
        }
        "par" => {
            if n < 2 { return fail("par needs two or more values: par(Z1, Z2).".into()); }
            for x in &a[1..] { same_or(&a[0], x, "combine", at)?; }
            let n2 = a.iter().try_fold(1usize, |m, x| if x.many() && m > 1 && x.v.len() != m { Err(()) } else { Ok(if x.many() { x.v.len() } else { m }) }).map_err(|_| Error { msg: "These vectors have different lengths.".into(), at })?;
            let mut out = (vec![], vec![]);
            for k in 0..n2 {
                let mut y = (0.0, 0.0);
                for x in &a { let z = x.at(k); if z == (0.0, 0.0) { return fail("par of a zero value (a short circuit).".into()); } let r = cdiv((1.0, 0.0), z); y = (y.0 + r.0, y.1 + r.1); }
                let z = cdiv((1.0, 0.0), y);
                out.0.push(z.0);
                out.1.push(z.1);
            }
            Val { v: out.0, im: if a.iter().any(|x| x.cx()) { out.1 } else { vec![] }, dim: a[0].dim, vec: a.iter().any(|x| x.vec), ..Default::default() }
        }
        "arg" => { want(1)?; Val { v: (0..a[0].v.len()).map(|k| { let (x, y) = a[0].at(k); y.atan2(x) }).collect(), dim: units::ANGLE, vec: a[0].vec, ..Default::default() } }
        "polar" => {
            want(2)?;
            if !units::is_none(&a[1].dim) { return fail(format!("polar needs an angle second, not {}.", dim_name(&a[1].dim))); }
            let n = count(&a[0], &a[1], at)?;
            let (re, im) = (0..n).map(|k| { let (r, t) = (a[0].at(k).0, a[1].at(k).0); (r * t.cos(), r * t.sin()) }).unzip();
            Val { v: re, im, dim: a[0].dim, vec: a[0].vec || a[1].vec, ..Default::default() }
        }
        "exp" | "ln" | "log" | "log10" | "sinh" | "cosh" | "tanh" => {
            want(1)?;
            plain(&a[0])?;
            if a[0].cx() {
                if f == "ln" && (0..a[0].v.len()).any(|k| a[0].at(k) == (0.0, 0.0)) { return fail("ln of zero.".into()); }
                if f.starts_with("log") { return fail(format!("{f} needs real values: use ln, or db for a ratio in decibels.")); }
                cmap(&a[0], NONE, &|z| match f { "exp" => cexp(z), "ln" => cln(z), "sinh" => csinh(z), "cosh" => ccosh(z), _ => cdiv(csinh(z), ccosh(z)) })
            } else {
            if (f == "ln" || f.starts_with("log")) && a[0].v.iter().any(|x| *x <= 0.0) { return fail(format!("{f} of zero or a negative number.")); }
            map(&a[0], NONE, &|x| match f { "exp" => x.exp(), "ln" => x.ln(), "sinh" => x.sinh(), "cosh" => x.cosh(), "tanh" => x.tanh(), _ => x.log10() })
            }
        }
        "sin" | "cos" | "tan" => {
            want(1)?;
            if !units::is_none(&a[0].dim) { return fail(format!("{f} needs an angle or a plain number, not {}.", dim_name(&a[0].dim))); }
            if a[0].cx() { cmap(&a[0], NONE, &|z| match f { "sin" => csin(z), "cos" => ccos(z), _ => cdiv(csin(z), ccos(z)) }) }
            else { map(&a[0], NONE, &|x| match f { "sin" => x.sin(), "cos" => x.cos(), _ => x.tan() }) }
        }
        "asin" | "acos" | "atan" => {
            want(1)?;
            if !units::is_none(&a[0].dim) { return fail(format!("{f} needs a plain number.")); }
            if f != "atan" && a[0].v.iter().any(|x| x.abs() > 1.0) { return fail(format!("{f} needs a value between −1 and 1.")); }
            map(&a[0], units::ANGLE, &|x| match f { "asin" => x.asin(), "acos" => x.acos(), _ => x.atan() })
        }
        "atan2" | "hypot" => {
            want(2)?;
            same_or(&a[0], &a[1], "combine", at)?;
            let v = zip(&a[0], &a[1], at, |y, x| if f == "atan2" { y.atan2(x) } else { y.hypot(x) })?;
            Val { v, dim: if f == "atan2" { units::ANGLE } else { a[0].dim }, vec: a[0].vec || a[1].vec, ..Default::default() }
        }
        "min" | "max" => {
            if n == 0 { return fail(format!("{f} needs at least one value.")); }
            for x in &a[1..] { same_or(&a[0], x, "compare", at)?; }
            if a.iter().any(gauge) && !a.iter().all(gauge) { return fail(format!("{f} of gauge and absolute pressures: write them all as gauge (3 barg), or convert with to_abs(p, p_atm).")); }
            // Cycles and radians together: all in cycles.
            let a: Vec<Val> = if a.iter().any(radians) && a.iter().any(cycles) { a.iter().cloned().map(in_cycles).collect() } else { a.to_vec() };
            let all: Vec<f64> = a.iter().flat_map(|x| x.v.iter().copied()).collect();
            let m = if f == "min" { all.iter().copied().fold(f64::INFINITY, f64::min) } else { all.iter().copied().fold(f64::NEG_INFINITY, f64::max) };
            Val { v: vec![m], dim: a[0].dim, abs: a.iter().all(|x| x.abs), nm: a[0].nm, ..Default::default() }
        }
        "round" | "floor" | "ceil" => {
            if n == 0 || n > 2 { return fail(format!("{f} takes one or two values.")); }
            let d = if n == 2 { plain(&a[1])?; a[1].x().round() as i32 } else { 0 };
            let s = 10f64.powi(d);
            Val { v: a[0].v.iter().map(|x| match f { "round" => (x * s).round() / s, "floor" => (x * s).floor() / s, _ => (x * s).ceil() / s }).collect(), ..a[0].clone() }
        }
        "sum" | "mean" => {
            want(1)?;
            let k = if f == "sum" { 1.0 } else { a[0].v.len() as f64 };
            let im = if a[0].cx() { vec![a[0].im.iter().sum::<f64>() / k] } else { vec![] };
            Val { v: vec![a[0].v.iter().sum::<f64>() / k], im, dim: a[0].dim, abs: f == "mean" && a[0].abs, nm: a[0].nm, ..Default::default() }
        }
        "len" => { want(1)?; Val::plain(a[0].v.len() as f64) }
        "rows" | "cols" => { want(1)?; let (r, c) = a[0].shape(); Val::plain(if f == "rows" { r } else { c } as f64) }
        "transpose" => {
            want(1)?;
            no_abs(&a, at)?;
            let (r, c) = a[0].shape();
            if !a[0].vec { return fail("transpose needs a vector or a matrix.".into()); }
            let v: Vec<f64> = (0..r * c).map(|k| a[0].v[(k % r) * c + k / r]).collect();
            // A vector (a column) becomes a row: a 1 × n matrix.
            if c == 1 { Val { v, dim: a[0].dim, vec: true, rows: 1, ..Default::default() } } else { mat_val(c, r, v, a[0].dim) }
        }
        "inv" | "det" => {
            want(1)?;
            no_abs(&a, at)?;
            let (r, c) = if a[0].vec { a[0].shape() } else { (1, 1) };
            if (a[0].vec && !a[0].mat()) || r != c { return fail(format!("{f} needs a square matrix.")); }
            if f == "inv" {
                let v = inverse(&a[0].v, r).ok_or_else(|| Error { msg: "This matrix has no inverse (it is singular).".into(), at })?;
                mat_val(r, r, v, units::pow(&a[0].dim, -1))
            } else {
                // Its units to the power n: refused beyond the powers units can hold, as for x^n.
                if a[0].dim.iter().take(7).any(|p| (*p as i32 * r as i32).abs() > 60) { return fail(format!("The determinant of this {r} × {r} matrix would raise its units to the power {r}, beyond what units can hold.")); }
                let d = crate::solve::Lu::new(rows_of(&a[0].v, r)).map(|l| l.det()).unwrap_or(0.0);
                Val::num(d, pow_dim(&a[0].dim, r as f64, at)?)
            }
        }
        "lsolve" => {
            want(2)?;
            let ((r, c), (rb, cb)) = (a[0].shape(), a[1].shape());
            no_abs(&a, at)?;
            let ((r, c), (rb, cb)) = if a[0].vec { ((r, c), (rb, cb)) } else { ((1, 1), (if a[1].vec { rb } else { 1 }, cb)) };
            if (a[0].vec && !a[0].mat()) || r != c { return fail("lsolve(A, b) needs a square matrix A.".into()); }
            if (r > 1 && !a[1].vec) || cb != 1 || rb != r { return fail(format!("lsolve(A, b) needs a vector b of {r} value{}.", if r == 1 { "" } else { "s" })); }
            let x = crate::solve::linear(rows_of(&a[0].v, r), a[1].v.clone()).ok_or_else(|| Error { msg: "The system has no single solution (the matrix is singular).".into(), at })?;
            mat_val(r, 1, x, units::div(&a[1].dim, &a[0].dim))
        }
        "identity" => {
            want(1)?;
            plain(&a[0])?;
            let n = a[0].x();
            if n.fract() != 0.0 || !(1.0..=100.0).contains(&n) { return fail("identity(n) needs a whole number n from 1 to 100.".into()); }
            let n = n as usize;
            mat_val(n, n, (0..n * n).map(|k| if k / n == k % n { 1.0 } else { 0.0 }).collect(), NONE)
        }
        "dot" | "cross" => {
            want(2)?;
            no_abs(&a, at)?;
            if a[0].mat() || a[1].mat() || !a[0].vec || !a[1].vec || a[0].v.len() != a[1].v.len() { return fail(format!("{f} needs two vectors of the same length.")); }
            let dim = units::mul(&a[0].dim, &a[1].dim);
            if f == "dot" { Val::num(a[0].v.iter().zip(&a[1].v).map(|(x, y)| x * y).sum(), dim) } else {
                if a[0].v.len() != 3 { return fail("cross needs two vectors of 3 values.".into()); }
                let (x, y) = (&a[0].v, &a[1].v);
                Val { v: vec![x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]], dim, vec: true, ..Default::default() }
            }
        }
        "norm" => {
            // Scaled by the largest entry first, so 1e200 and 1e-200 do not overflow or vanish.
            want(1)?;
            no_abs(&a, at)?;
            let m = a[0].v.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            Val::num(if m == 0.0 { 0.0 } else { m * a[0].v.iter().map(|x| (x / m).powi(2)).sum::<f64>().sqrt() }, a[0].dim)
        }
        "interp" => {
            want(3)?;
            let (x, xs, ys) = (&a[0], &a[1], &a[2]);
            same_or(x, xs, "look up", at)?;
            if xs.v.len() != ys.v.len() || xs.v.len() < 2 { return fail("interp needs two vectors of the same length (at least two points).".into()); }
            if xs.v.windows(2).any(|w| w[1] <= w[0]) { return fail("interp needs the xs in increasing order.".into()); }
            let one = |q: f64| {
                let k = xs.v.partition_point(|v| *v <= q).clamp(1, xs.v.len() - 1);
                let (x0, x1, y0, y1) = (xs.v[k - 1], xs.v[k], ys.v[k - 1], ys.v[k]);
                y0 + (y1 - y0) * (q - x0) / (x1 - x0)
            };
            Val { v: x.v.iter().map(|q| one(*q)).collect(), dim: ys.dim, abs: ys.abs, vec: x.vec, ..Default::default() }
        }
        _ if crate::sym::OPS.contains(&f) => return fail(format!("{f} gives an expression, not a value: write it on its own line, such as {f}((x + 1)^2) or y = {f}(…).")),
        _ => return fail(format!("{f} is not a function. Define it first, such as {f}(x) = 2*x.")),
    };
    if r.v.iter().chain(&r.im).any(|x| !x.is_finite()) { return fail(format!("{f} gave a value that is not a finite number.")); }
    Ok(r.tidy())
}

// ---------- the sheet ----------

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct CheckOut { pub pass: bool, pub ratio: Option<f64>, pub lhs: String, pub rhs: String, pub op: String }

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Series {
    pub label: String,
    pub ys: Vec<f64>,
    /// Measured points (points(xs, ys)): their own x values, drawn as markers without a line.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub xs: Vec<f64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub points: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct PlotOut { pub xs: Vec<f64>, pub xlabel: String, pub xunit: String, pub series: Vec<Series>, pub yunit: String, pub logx: bool }

/// A contour plot as shown (0.2.28): the grid in the units shown (`z` row by row, a row per y value, NaN where the
/// value cannot be worked out), its round levels, the line segments at each level (x1, y1, x2, y2 …), and a caption
/// with the least and greatest values.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct ContourOut { pub xs: Vec<f64>, pub ys: Vec<f64>, pub z: Vec<f64>, pub xlabel: String, pub xunit: String, pub ylabel: String, pub yunit: String, pub zlabel: String, pub zunit: String, pub levels: Vec<f64>, pub lines: Vec<Vec<f64>>, pub caption: String }

/// A table region worked out: each column's heading (LaTeX), unit and cells as shown.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct TableOut {
    pub cols: Vec<ColOut>, pub rows: usize,
    /// Where the cells came from, in words (0.2.34), such as "From pump.xlsx, sheet Data, cells B4:D20, read 28-Dec-2026".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct ColOut {
    pub name: String, pub tex: String, pub unit: String, pub formula: String, pub cells: Vec<String>, pub error: String,
    /// The values at full precision in the unit shown (NaN where a cell has none), for spreadsheet files (0.2.30).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nums: Vec<f64>,
}

/// The data of a table region: columns with a name, a unit and either typed cells or a formula.
#[derive(Debug, Clone, serde::Deserialize, Default)]
#[serde(default)]
pub struct TableData { pub cols: Vec<TableCol>, pub rows: Vec<Vec<String>>, pub source: Option<Source> }

/// Where a table's cells came from (0.2.34): the file, and for a workbook its sheet, the cells read and how many of
/// them held a formula. Kept with the table so print and exports can say so.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, Default, PartialEq)]
#[serde(default)]
pub struct Source { pub file: String, pub sheet: String, pub range: String, pub formulas: usize, pub read: String }

#[derive(Debug, Clone, serde::Deserialize, Default)]
#[serde(default)]
pub struct TableCol { pub name: String, pub unit: String, pub formula: String }

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct ErrOut { pub msg: String, pub from: usize, pub to: usize }

/// What the window shows for one region.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct RegionOut {
    pub id: u32,
    /// The maths of what was typed.
    pub latex: String,
    /// "= 18.4 kW" as LaTeX, and as text for copying.
    pub result_tex: String,
    pub result: String,
    /// The value and unit alone (for copying a result).
    pub value: String,
    pub unit: String,
    /// The name defined (for the Variables panel and unit menus).
    pub name: String,
    /// The typed expression was a plain input (a number with a unit), so the result repeats it.
    pub input: bool,
    pub error: Option<ErrOut>,
    pub warn: String,
    pub check: Option<CheckOut>,
    pub plot: Option<PlotOut>,
    pub contour: Option<ContourOut>,
    /// A slider on an input line (0.2.29).
    pub slider: Option<crate::slider::SliderOut>,
    /// How a solve, minimize or maximize ended (0.3.0): converged and how closely, by which method, local or over a
    /// whole range. Shown under the line, in print and in exports.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub status: String,
    pub table: Option<TableOut>,
    /// A material region worked out: its datasheet.
    pub material: Option<MatOut>,
    /// Names a table defines (one per column), for the Variables panel.
    pub defs: Vec<VarOut>,
    /// Units this result can be shown in (same dimension), for the unit menu.
    pub units: Vec<String>,
    /// The description after `#` on the line.
    pub note: String,
    /// The equation again with each name replaced by its value (when the sheet shows numbers).
    pub subst_tex: String,
}

/// A material region as shown: the material, which end of the ranges is used, and a row per property.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct MatOut { pub title: String, pub family: String, pub des: String, pub notes: String, pub pick: String, pub draft: bool, pub rows: Vec<MatRow>, pub sources: Vec<String>,
    /// What the values are, in one wording for the sheet, print and exports (0.3.3).
    pub basis: String }

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct MatRow { pub tex: String, pub what: String, pub value: String, pub unit: String, pub range: String, pub source: String }

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct VarOut { pub name: String, pub tex: String, pub value: String, pub unit: String, pub id: u32 }

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct SheetOut {
    pub regions: Vec<RegionOut>,
    pub vars: Vec<VarOut>,
    pub checks: usize,
    pub failed: usize,
    pub errors: usize,
    /// Every check of the sheet counted one way for the window, print and exports (0.2.33).
    pub summary: Summary,
    /// The sheet's own units (0.2.9), for work done with the sheet elsewhere (its .docx export reads its lines again).
    #[serde(skip)]
    pub units: Vec<(String, f64, Dim)>,
}

/// The checks of a sheet, counted once by the engine so the window, the print and every export say the same (0.2.33):
/// hidden checks and checks that could not be worked out are counted too, never left out of a verdict.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Summary {
    /// Check lines: those that pass, fail, or could not be worked out (an error on the line or above it).
    pub checks: usize,
    pub pass: usize,
    pub fail: usize,
    pub not_worked: usize,
    /// Check lines hidden in print (counted in the verdict and listed in a printed summary).
    pub hidden: usize,
    /// Other lines with errors.
    pub errors: usize,
    /// True when every check passes and no line has an error.
    pub ok: bool,
    /// The verdict in words, the same everywhere.
    pub text: String,
    /// The check lines, by region, in order: what a printed summary lists.
    pub ids: Vec<u32>,
}

/// Whether a region is a check line (worked out or not): a check region with text, or a math line that starts with
/// the word check. Text that mentions a check, and an empty new check, are not checks.
pub fn is_check(r: &Region) -> bool { !r.text.trim().is_empty() && (r.kind == Kind::Check || (r.kind == Kind::Math && first_word(&r.text) == "check")) }

fn summarize(s: &Sheet, out: &[RegionOut]) -> Summary {
    let mut m = Summary::default();
    for (r, o) in s.regions.iter().zip(out) {
        if is_check(r) {
            m.checks += 1;
            m.ids.push(r.id);
            match &o.check { Some(c) if o.error.is_none() => if c.pass { m.pass += 1 } else { m.fail += 1 }, _ => m.not_worked += 1 }
            if r.hide { m.hidden += 1; }
        } else if o.error.is_some() { m.errors += 1; }
    }
    let n = m.checks;
    let pl = |k: usize, one: &str, many: &str| if k == 1 { one.to_string() } else { many.to_string() };
    let mut t = if n == 0 { "This sheet has no checks.".to_string() } else if m.fail == 0 && m.not_worked == 0 { format!("All {n} {} pass.", pl(n, "check", "checks")) } else {
        let mut p = vec![];
        if m.fail > 0 { p.push(format!("{} of {n} {} {}", m.fail, pl(n, "check", "checks"), pl(m.fail, "fails", "fail"))); }
        if m.not_worked > 0 { p.push(format!("{} of {n} could not be worked out", m.not_worked)); }
        format!("{}.", p.join("; "))
    };
    if m.hidden > 0 { t.push_str(&format!(" {} {} hidden in print.", m.hidden, pl(m.hidden, "check is", "checks are"))); }
    if m.errors > 0 { t.push_str(&format!(" {} other {} errors.", m.errors, pl(m.errors, "line has", "lines have"))); }
    m.ok = m.fail == 0 && m.not_worked == 0 && m.errors == 0;
    m.text = t;
    m
}

/// How results are written: significant figures, engineering notation, US units, complex values as r∠θ.
pub struct Fmt { pub digits: u8, pub eng: bool, pub us: bool, pub polar: bool, pub exact: bool }

/// A number with `digits` significant figures, as text and as LaTeX. Very large or small numbers
/// (or every number with `eng`) use engineering notation: a power of ten in steps of three.
pub fn fmt_num(x: f64, digits: u8, eng: bool) -> (String, String) {
    if !x.is_finite() { return ("—".into(), "\\text{—}".into()); }
    // Below 10⁻³⁰⁰ (subnormal) the powers of ten underflow; such values are zero for any engineering purpose.
    if x == 0.0 || x.abs() < 1e-300 { return ("0".into(), "0".into()); }
    let a = x.abs();
    if eng || !(1e-3..1e6).contains(&a) {
        let mut e3 = (a.log10() / 3.0).floor() as i32 * 3;
        let mut m = x / 10f64.powi(e3);
        let mt = fmt_plain(m, digits);
        if mt.trim_start_matches('-').starts_with("1\u{2009}000") || mt.trim_start_matches('-').starts_with("1000") { e3 += 3; m /= 1000.0; }
        let mt = fmt_plain(m, digits);
        if e3 == 0 { return (mt.clone(), mt); }
        let sup: String = e3.to_string().chars().map(|c| match c { '-' => '⁻', '0' => '⁰', '1' => '¹', '2' => '²', '3' => '³', '4' => '⁴', '5' => '⁵', '6' => '⁶', '7' => '⁷', '8' => '⁸', _ => '⁹' }).collect();
        return (format!("{mt}×10{sup}"), format!("{mt} \\times 10^{{{e3}}}"));
    }
    let t = fmt_plain(x, digits);
    if t.replace('\u{2009}', "").parse::<f64>().is_ok_and(|r| r.abs() >= 1e6) { return fmt_num(x, digits, true); }
    (t.clone(), t.replace('\u{2009}', "\\,"))
}

/// A number as shown on a sheet: with View › Fractions, a fraction as one (1/3) and a whole number in full;
/// otherwise `fmt_num`.
pub fn fmt_val(x: f64, f: &Fmt) -> (String, String) {
    if f.exact && x.abs() < 1e15 {
        if let Some(q) = crate::sym::fraction(x, 10_000) {
            if q.d != 1 { return crate::sym::q_text(q); }
            let t = fmt_plain(q.n as f64, 16);
            return (t.clone(), t.replace('\u{2009}', "\\,"));
        }
    }
    fmt_num(x, f.digits, f.eng)
}

/// Significant figures without exponent, trailing zeros removed; whole parts of five digits or more
/// are grouped in threes with a thin space (274 900).
pub fn fmt_plain(x: f64, digits: u8) -> String {
    if x == 0.0 || !x.is_finite() { return if x.is_finite() { "0".into() } else { "—".into() }; }
    let mag = x.abs().log10().floor() as i32;
    let dec = (digits as i32 - 1 - mag).clamp(0, 15) as usize;
    // Large numbers keep only their significant figures: 274 863 → 274 900 with 4.
    let x = if mag >= digits as i32 { let q = 10f64.powi(mag - digits as i32 + 1); (x / q).round() * q } else { x };
    let s = format!("{:.*}", dec, x);
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" { return "0".into(); }
    let (sign, rest) = s.strip_prefix('-').map(|r| ("-", r)).unwrap_or(("", &s));
    let (int, frac) = rest.split_once('.').map(|(a, b)| (a, Some(b))).unwrap_or((rest, None));
    if int.len() < 5 { return s.clone(); }
    let mut g = String::new();
    for (i, ch) in int.chars().enumerate() { if i > 0 && (int.len() - i) % 3 == 0 { g.push('\u{2009}'); } g.push(ch); }
    format!("{sign}{g}{}", frac.map(|f| format!(".{f}")).unwrap_or_default())
}

/// A value in the unit it is shown in: (text, LaTeX, unit label).
pub fn show_val(v: &Val, want: &str, f: &Fmt) -> (String, String, String, String) {
    if v.logic {
        let t = if v.vec { format!("[{}]", v.v.iter().take(8).map(|x| if *x != 0.0 { "true" } else { "false" }).collect::<Vec<_>>().join(", ")) } else if v.x() != 0.0 { "true".into() } else { "false".into() };
        return (t.clone(), format!("\\text{{{t}}}"), String::new(), String::new());
    }
    let big = (0..v.v.len()).map(|k| { let (x, y) = v.at(k); x.hypot(y) }).filter(|x| x.is_finite()).fold(0.0f64, f64::max);
    // A force times a length reads as a torque (N·m), as a power over a speed does (J/rad).
    // An angular frequency (ω = 2πf) reads in rad/s, and as cycles in Hz or rpm when one is chosen.
    let dim = if v.nm && v.dim[7] == 0 && want.trim().is_empty() { let mut d = v.dim; d[7] = -1; d } else { shown_dim(v) };
    let (k, off, label) = units::display(big, &dim, v.abs, want, f.us);
    let one = |(x, y): (f64, f64)| if v.cx() { fmt_cx((x - off) / k, y / k, f) } else { fmt_val((x - off) / k, f) };
    let (text, tex) = if v.mat() {
        // A matrix in brackets, up to 12 rows and columns shown (… for the rest).
        let (r, c) = v.shape();
        let (sr, sc) = (r.min(12), c.min(12));
        let cell = |i: usize, j: usize| one(v.at(i * c + j));
        let t = (0..sr).map(|i| format!("[{}{}]", (0..sc).map(|j| cell(i, j).0).collect::<Vec<_>>().join(", "), if sc < c { ", …" } else { "" })).collect::<Vec<_>>().join(", ");
        let x = (0..sr).map(|i| format!("{}{}", (0..sc).map(|j| cell(i, j).1).collect::<Vec<_>>().join(" & "), if sc < c { " & \\cdots" } else { "" })).collect::<Vec<_>>().join(" \\\\ ");
        (format!("[{t}{}]", if sr < r { ", …" } else { "" }), format!("\\begin{{bmatrix}} {x}{} \\end{{bmatrix}}", if sr < r { " \\\\ \\vdots" } else { "" }))
    } else if v.vec {
        let n = v.v.len();
        let pick: Vec<usize> = if n <= 6 { (0..n).collect() } else { vec![0, 1, 2, n - 1] };
        let parts: Vec<(String, String)> = pick.iter().map(|i| one(v.at(*i))).collect();
        let join = |i: usize| -> String {
            let p: Vec<&str> = parts.iter().map(|x| if i == 0 { x.0.as_str() } else { x.1.as_str() }).collect();
            if n <= 6 { p.join(", ") } else if i == 0 { format!("{}, {}, {}, … {}", p[0], p[1], p[2], p[3]) } else { format!("{}, {}, {}, \\ldots, {}", p[0], p[1], p[2], p[3]) }
        };
        (format!("[{}]", join(0)), format!("\\left[{}\\right]", join(1)))
    } else { one(v.at(0)) };
    let unit_tex = latex::unit(&label);
    // (3 + 4j) Ω: a complex value in rectangular form is bracketed before its unit.
    let rect = v.cx() && !v.vec && !f.polar && !label.is_empty() && text.contains(' ');
    let (bt, bx) = if rect { (format!("({text})"), format!("\\left({tex}\\right)")) } else { (text.clone(), tex) };
    // A fraction before a unit is bracketed in text: (2/3) m.
    let bt = if !rect && !v.vec && !label.is_empty() && label != "°" && text.contains('/') { format!("({bt})") } else { bt };
    let full_t = if label.is_empty() { text.clone() } else if label == "°" { format!("{bt}°") } else { format!("{bt} {label}") };
    let full_x = if label.is_empty() { bx } else if label == "°" { format!("{bx}{unit_tex}") } else { format!("{bx}\\,{unit_tex}") };
    (full_t, full_x, text, label)
}

/// The dimension a value is shown with: an angular frequency (ω = 2πf) as rad/s.
fn shown_dim(v: &Val) -> Dim { let mut d = v.dim; if v.w && d[7] == 0 { d[7] = 1; } d }

/// A complex number as text and LaTeX: 3 + 4j, or 5∠53.13° in polar form.
fn fmt_cx(x: f64, y: f64, f: &Fmt) -> (String, String) {
    if f.polar {
        let (r, t) = (fmt_num(x.hypot(y), f.digits, f.eng), fmt_num(y.atan2(x).to_degrees(), f.digits, false));
        return (format!("{}∠{}°", r.0, t.0), format!("{}\\angle{{{}}}^{{\\circ}}", r.1, t.1));
    }
    let (a, b) = (fmt_val(x, f), fmt_val(y.abs(), f));
    // A fraction before j is bracketed in text: (1/4)j, not 1/4j.
    let b = if b.0.contains('/') { (format!("({})", b.0), b.1) } else { b };
    let sign = if y < 0.0 { "−" } else { "+" };
    if b.0 == "0" { return a; }
    if a.0 == "0" { return (format!("{}{}j", if y < 0.0 { "-" } else { "" }, b.0), format!("{}{}\\,\\mathrm{{j}}", if y < 0.0 { "-" } else { "" }, b.1)); }
    (format!("{} {sign} {}j", a.0, b.0), format!("{} {} {}\\,\\mathrm{{j}}", a.1, if y < 0.0 { "-" } else { "+" }, b.1))
}

/// Units the window offers for a result: every unit of the same kind, plus the automatic choices.
fn unit_choices(dim: &Dim, abs: bool, nm: bool) -> Vec<String> {
    if units::is_none(dim) { return if dim[7] != 0 { vec!["°".into(), "rad".into()] } else { vec![] }; }
    let mut v: Vec<String> = vec![];
    if abs && units::same(dim, &TEMP) { v.push("°C".into()); v.push("°F".into()); }
    // A gauge pressure is offered gauge units, any other pressure plain ones.
    let g = abs && units::same(dim, &PRESS);
    v.extend(units::UNITS.iter().filter(|u| units::same(&u.dim, dim) && !units::ALIASES.contains(&u.sym) && (!units::same(dim, &PRESS) || units::GAUGE.contains(&u.sym) == g)).map(|u| u.sym.to_string()));
    if units::same(dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && !v.iter().any(|u| u == "rad/s") { v.push("rad/s".into()); }
    // Torque and moments share the units of energy.
    if units::same(dim, &ENERGY) {
        let t = ["N·m", "kN·m", "N·mm", "MN·m", "lbf·ft", "lbf·in", "kip·ft"].map(String::from);
        v = if nm || dim[7] < 0 { [t.to_vec(), v].concat() } else { [v, t.to_vec()].concat() };
    }
    let dim = &if nm && dim[7] == 0 { let mut d = *dim; d[7] = -1; d } else { *dim };
    for us in [false, true] {
        let (_, _, l) = units::display(1.0, dim, abs, "", us);
        if !l.is_empty() && !v.iter().any(|x| units::pretty(x) == l) { v.push(l); }
    }
    v
}

/// A name as shown in messages: σ_allow.
pub fn show(name: &str) -> String { name.to_string() }

/// The name meant by a mistyped one: the same but for capitals or underscores (PI, Sin, x1 for x_1), or for one
/// letter (sinn, interp for linterp) when the name is four letters or more.
fn near<'a>(w: &str, names: impl Iterator<Item = &'a str>) -> Option<String> {
    let key = |s: &str| s.to_lowercase().replace('_', "");
    let (wk, mut one) = (key(w), None);
    for n in names {
        if n == w { continue; }
        let nk = key(n);
        if nk == wk { return Some(n.to_string()); }
        if one.is_none() && wk.chars().count() >= 4 && edit1(&wk, &nk) { one = Some(n.to_string()); }
    }
    one
}

fn upper(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default() }

/// Whether two words differ by one letter added, dropped or changed.
fn edit1(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (s, l) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if l.len() - s.len() > 1 { return false; }
    let p = s.iter().zip(&l).take_while(|(x, y)| x == y).count();
    if s.len() == l.len() { s[p + 1..] == l[p + 1..] } else { s[p..] == l[p + 1..] }
}

/// Evaluates the whole sheet, top to bottom.
pub fn run(s: &Sheet) -> SheetOut {
    let f = Fmt { digits: s.digits, eng: false, us: s.units == "US", polar: s.polar, exact: s.exact };
    run_with(s, &f)
}

pub fn run_with(s: &Sheet, f: &Fmt) -> SheetOut { run_env(s, f).0 }

/// The sheet worked out, with the final symbol table (the packs' tests read values from it). It runs on
/// its own thread with a large stack: the window's thread has 1 MB on Windows, and user functions nest.
pub fn run_env(s: &Sheet, f: &Fmt) -> (SheetOut, Env) { run_limited(s, f, LINE_TIME, SHEET_TIME) }

/// The sheet worked out with time limits for each line and for the whole sheet.
pub fn run_limited(s: &Sheet, f: &Fmt, line: std::time::Duration, sheet: std::time::Duration) -> (SheetOut, Env) {
    let (s2, f2) = (std::sync::Arc::new(s.clone()), Fmt { digits: f.digits, eng: f.eng, us: f.us, polar: f.polar, exact: f.exact });
    std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
        // A line that panics (a bug) is skipped and the sheet worked out again, so nothing it left half done (a
        // function's parameter, a plot's variable) reaches the lines below. Each pass skips one more line.
        let (end, mut bad) = (std::time::Instant::now() + sheet, std::collections::HashSet::new());
        loop { if let Some(r) = run_here(&s2, &f2, line, end, &mut bad) { return r; } }
    }).ok()
        .and_then(|h| h.join().ok())
        .unwrap_or_else(|| (SheetOut { errors: 1, ..Default::default() }, Env::new()))
}

fn run_here(s: &std::sync::Arc<Sheet>, f: &Fmt, line: std::time::Duration, end: std::time::Instant, bad: &mut std::collections::HashSet<usize>) -> Option<(SheetOut, Env)> {
    let mut env = Env::new();
    env.sheet_end = Some(end);
    units::custom_clear();
    units::prefer_set(&s.prefer);
    LATER_UNITS.with(|l| l.borrow_mut().clear());
    // Names defined anywhere, so a name used too early gets a helpful message.
    for r in &s.regions {
        if r.kind == Kind::Material {
            let d: crate::materials::MatData = serde_json::from_value(r.data.clone()).unwrap_or_default();
            if let Some(m) = d.mat.as_ref().or_else(|| crate::materials::find(&d.id)) { for k in crate::materials::KEYS.iter().filter(|k| m.props.contains_key(k.0)) { env.later.insert(canon(&format!("{}_{}", k.1, d.name)), false); } }
        } else if r.kind == Kind::Table {
            for c in serde_json::from_value::<TableData>(r.data.clone()).unwrap_or_default().cols { if !c.name.trim().is_empty() { env.later.insert(canon(c.name.trim()), false); } }
        } else { for n in region_names(r) { env.later.insert(canon(&n), false); } }
        if let Ok(t) = parse::lex(split_note(&r.text).0) {
            if let [(parse::Tok::Id(w), _), (parse::Tok::Id(n), _), (parse::Tok::Op("="), _), ..] = t.as_slice() { if w == "unit" { env.later_units.insert(n.clone()); LATER_UNITS.with(|l| l.borrow_mut().insert(n.clone())); } }
        }
    }
    let mut out = SheetOut::default();
    let mut known: Vec<String> = vec![];
    // A study works the lines above it out again: it shares the sheet, and passes over the lines that broke (bad).
    if s.regions.iter().any(|r| is_study(&r.text)) { env.sheet = Some(s.clone()); env.bad = bad.iter().copied().collect(); }
    for (ri, r) in s.regions.iter().enumerate() {
        env.at = ri;
        env.line_end = Some(std::time::Instant::now() + line);
        if env.late == 1 { env.late = 0; }
        let mut o = if env.late == 2 && !matches!(r.kind, Kind::Text | Kind::Image) { RegionOut { id: r.id, error: Some(ErrOut { msg: SHEET_TIME_MSG.into(), from: 0, to: 0 }), ..Default::default() } } else {
            // A panic (a bug in Calc) stops only its own line: the rest of the sheet still works out.
            if bad.contains(&ri) { RegionOut { id: r.id, error: Some(ErrOut { msg: PANIC_MSG.into(), from: 0, to: 0 }), ..Default::default() } } else {
                GAUGE_ATM.with(|g| g.set(false));
                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| region(&mut env, r, f, &mut known, s.subst))) {
                    Ok(mut o) => {
                        if GAUGE_ATM.with(|g| g.get()) && o.error.is_none() { o.warn = if o.warn.is_empty() { GAUGE_ATM_MSG.into() } else { format!("{} {GAUGE_ATM_MSG}", o.warn) }; }
                        o
                    }
                    Err(_) => { bad.insert(ri); return None; }
                }
            }
        };
        // A slider on a line that still sets a number; a line that no longer does says so.
        if r.data.get("slider").is_some() && o.error.is_none() && r.kind == Kind::Math {
            match crate::slider::out(&r.text, &r.data) {
                Some(sl) => o.slider = Some(sl),
                None => o.warn = "The slider sets a number typed on this line, such as Q = 120 m^3/h: type a number again, or take the slider away (right-click › Slider).".into(),
            }
        }
        // Time up: say so, whatever the line made of its stopped work (a solve with no root, a plot with gaps).
        if env.late != 0 && !matches!(r.kind, Kind::Text | Kind::Image) { o.error = Some(ErrOut { msg: if env.late == 2 { SHEET_TIME_MSG } else { LINE_TIME_MSG }.into(), from: 0, to: r.text.chars().count() }); }
        if o.error.is_none() && env.steps() > crate::prog::MAX_LINE { o.error = Some(ErrOut { msg: crate::prog::LINE_MSG.into(), from: 0, to: r.text.chars().count() }); }
        if o.error.is_none() && env.calls > MAX_CALLS { o.error = Some(ErrOut { msg: CALLS_MSG.into(), from: 0, to: r.text.chars().count() }); }
        mat_uses(&mut env, r, &mut o);
        if let Some(c) = &o.check { out.checks += 1; if !c.pass { out.failed += 1; } }
        if o.error.is_some() {
            out.errors += 1;
            if !o.name.is_empty() { env.forget(&canon(&o.name), ri + 1); }
            if r.kind != Kind::Table && r.kind != Kind::Material { for n in region_names(r) { env.forget(&canon(&n), ri + 1); } }
        }
        for v in &o.defs { out.vars.retain(|x| x.name != v.name); out.vars.push(v.clone()); }
        if let Some(t) = &o.table { for c in t.cols.iter().filter(|c| !c.error.is_empty() && !c.name.is_empty()) { env.forget(&canon(&c.name), ri + 1); } }
        if o.error.is_none() && !o.name.is_empty() && !o.unit.is_empty() { env.shown.insert(canon(&o.name), o.unit.clone()); }
        for d in &o.defs { env.shown.insert(d.name.clone(), d.unit.clone()); }
        if o.error.is_none() && !o.name.is_empty() && !o.value.is_empty() {
            out.vars.retain(|v| v.name != o.name);
            out.vars.push(VarOut { name: o.name.clone(), tex: latex::name(&o.name), value: o.value.clone(), unit: o.unit.clone(), id: r.id });
        }
        out.regions.push(o);
    }
    out.units = units::custom_list();
    out.summary = summarize(s, &out.regions);
    Some((out, env))
}

/// The first word of a line (`study`, `plot`, `check`).
fn first_word(t: &str) -> &str { t.trim_start().split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("") }

/// A study line (not `study = 5`, a name).
fn is_study(t: &str) -> bool {
    first_word(t) == "study" && parse::lex(split_note(t).0).is_ok_and(|t| t.len() > 1 && t[1].0 != parse::Tok::Op("=") && !parse::is_def(&t))
}

/// The lines above a study worked out again with its input held at one value: each result, whether time ran out (1
/// for the line, 2 for the sheet), whether a line set the input, and the first line that failed (its error says
/// more than a result left undefined by it). Plots, checks, text, other studies and lines that broke define nothing,
/// so they are passed over.
fn rework(s: &Sheet, upto: usize, f: &Fmt, held: (String, Val), from: &Env, outs: &[Node]) -> (Vec<R<Val>>, u8, bool, Option<String>) {
    let mut env = Env::new();
    (env.line_end, env.sheet_end, env.held) = (from.line_end, from.sheet_end, Some(held));
    let (mut known, mut failed) = (vec![], None);
    for (i, r) in s.regions[..upto].iter().enumerate() {
        if matches!(r.kind, Kind::Text | Kind::Image | Kind::Check | Kind::Plot) || ["plot", "check", "contour"].contains(&first_word(&r.text)) || is_study(&r.text) || from.bad.contains(&i) { continue; }
        let o = region(&mut env, r, f, &mut known, false);
        if env.late != 0 { return (vec![], env.late, true, None); }
        // A line that fails here takes its names' values away, as on the sheet (an earlier value is not used).
        if o.error.is_some() {
            if !o.name.is_empty() { env.forget(&canon(&o.name), i + 1); }
            if r.kind != Kind::Table && r.kind != Kind::Material { for n in region_names(r) { env.forget(&canon(&n), i + 1); } }
        }
        if let Some(t) = &o.table { for c in t.cols.iter().filter(|c| !c.error.is_empty() && !c.name.is_empty()) { env.forget(&canon(&c.name), i + 1); } }
        if let (None, Some(e)) = (&failed, o.error) { failed = Some(e.msg); }
    }
    let res = outs.iter().map(|e| env.eval(e)).collect();
    (res, env.late, env.held_used, failed)
}

/// Every name a region of text defines: a program's function or the names it sets, else its line's.
fn region_names(r: &Region) -> Vec<String> {
    if r.kind != Kind::Program { return defined_names(split_note(&r.text).0); }
    match crate::prog::names(&r.text) { (Some((n, _)), ..) => vec![n], (None, sets, loops) => sets.into_iter().filter(|n| !loops.contains(n)).collect() }
}

/// What a material's values are (0.3.3): typical values for a generic grade, which end of the ranges, and what they
/// are not.
fn mat_basis(m: &MatOut) -> String {
    let which = match m.pick.as_str() { "low" => "the low end of each range", "high" => "the high end of each range", _ => "the middle of each range" };
    if m.draft { format!("Typical values for a generic grade ({which}), from published ranges. These are not design values, a standard's minimum values or a certificate's values: before relying on a result, check them against the governing standard or the supplier's certificate, or type the design values in as inputs.") }
    else { format!("Values for this grade ({which}) from the sources below: check them against the governing standard or the supplier's certificate for the product form and temperature used.") }
}

/// The names a line uses, as words of its text before any note (a material's names among them), line by line.
fn words(t: &str) -> Vec<String> { t.lines().flat_map(|l| split_note(l).0.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '\'')).filter(|w| !w.is_empty()).map(canon).collect::<Vec<_>>()).collect() }

/// Names that come from a material's values, followed down the sheet (0.3.3): line by line within a region, a name
/// set from material values carries the materials on, one set from other values drops them; a check that uses them
/// says so.
fn mat_uses(env: &mut Env, r: &Region, o: &mut RegionOut) {
    if !matches!(r.kind, Kind::Math | Kind::Check | Kind::Solve | Kind::Program | Kind::Table) || env.from_mat.is_empty() && o.check.is_none() { return; }
    let mut used: Vec<String> = vec![];
    let mut local: HashMap<String, Vec<String>> = HashMap::new();
    let look = |w: &String, local: &HashMap<String, Vec<String>>, env: &Env| local.get(w).cloned().or_else(|| env.from_mat.get(w).cloned()).unwrap_or_default();
    let mut lines: Vec<(Vec<String>, Vec<String>)> = vec![];
    if r.kind == Kind::Table {
        for c in r.data.get("cols").and_then(|c| c.as_array()).into_iter().flatten() {
            let (n, fx) = (c.get("name").and_then(|x| x.as_str()).unwrap_or(""), c.get("formula").and_then(|x| x.as_str()).unwrap_or(""));
            if !n.is_empty() { lines.push((vec![canon(n)], words(fx))); }
        }
    } else {
        for l in r.text.lines() {
            let code = split_note(l).0;
            // name = …, name(params) = … (its parameters are its own, not the sheet's), else a line that uses names.
            let eq = code.char_indices().find(|&(i, c)| c == '=' && !code[..i].ends_with(['<', '>', '=', '!']) && !code[i + 1..].starts_with('='));
            let lhs_ok = eq.is_some_and(|(i, _)| { let h = code[..i].trim(); !h.starts_with("solve") && !h.starts_with("check") && !h.contains(' ') && !h.is_empty() });
            match eq.filter(|_| lhs_ok) {
                Some((i, _)) => {
                    let h = code[..i].trim();
                    let (name, params) = match h.find('(') { Some(k) => (canon(&h[..k]), words(&h[k..])), None => (canon(h), vec![]) };
                    lines.push((vec![name], words(&code[i + 1..]).into_iter().filter(|w| !params.contains(w)).collect()));
                }
                None => lines.push((vec![], words(code))),
            }
        }
        // A line that sets names some other way (a solve, a program's loop) sets those it names.
        let mut more: Vec<String> = o.defs.iter().map(|d| d.name.clone()).chain(region_names(r).iter().map(|n| canon(n))).collect();
        if !o.name.is_empty() { more.push(o.name.clone()); }
        more.retain(|n| !lines.iter().any(|l| l.0.contains(n)));
        if !more.is_empty() { let all: Vec<String> = lines.iter().flat_map(|l| l.1.clone()).collect(); lines.push((more, all)); }
    }
    for (sets, uses) in lines {
        let mut m: Vec<String> = uses.iter().flat_map(|w| look(w, &local, env)).collect();
        m.sort();
        m.dedup();
        used.extend(m.iter().cloned());
        for n in sets { local.insert(n, m.clone()); }
    }
    for (n, m) in local { if m.is_empty() { env.from_mat.remove(&n); } else { env.from_mat.insert(n, m); } }
    used.sort();
    used.dedup();
    if o.check.is_some() && o.error.is_none() && !used.is_empty() {
        let w = if used.iter().any(|m| env.mat_draft.contains(m)) { format!("This check uses typical material values ({}), not design values: confirm them against the governing standard or the supplier's certificate before relying on it.", used.join(", ")) }
            else { format!("This check uses material values ({}): confirm them against the governing standard or the supplier's certificate for the product form and temperature used.", used.join(", ")) };
        o.warn = if o.warn.is_empty() { w } else { format!("{} {w}", o.warn) };
    }
}

/// A program region: a function for the lines below, or lines run once whose names are defined below.
fn program(env: &mut Env, r: &Region, f: &Fmt, known: &mut Vec<String>, o: &mut RegionOut) {
    if r.text.trim().is_empty() { return; }
    let p = match crate::prog::parse(&r.text, known) {
        Ok(p) => p,
        Err(e) => { o.error = Some(ErrOut { msg: e.msg, from: e.at.0, to: e.at.1 }); o.latex = latex::escape_text(r.text.lines().next().unwrap_or("")); return; }
    };
    o.latex = p.tex.clone();
    if let Some((name, _)) = p.head.clone() {
        let k = canon(&name);
        if reserved(&k) { o.error = Some(ErrOut { msg: format!("{name} is a built-in function: choose another name."), from: 0, to: name.chars().count() }); return; }
        o.name = k.clone();
        env.funcs.remove(&k);
        env.odes.remove(&k);
        env.fitted.remove(&k);
        env.progs.insert(k, std::sync::Arc::new(p));
        known.push(name.clone());
        return;
    }
    let before: Vec<(String, Option<Val>, Option<crate::sym::RatF>)> = p.sets.iter().map(|n| { let k = canon(n); (k.clone(), env.vars.get(&k).cloned(), env.exprs.get(&k).cloned()) }).collect();
    let mut steps = 0;
    let res = crate::prog::exec(env, &p.body, &mut steps);
    let put_back = |env: &mut Env, k: &str, v: &Option<Val>, x: &Option<crate::sym::RatF>| {
        match v { Some(v) => { env.vars.insert(k.to_string(), v.clone()); } None => { env.vars.remove(k); } }
        if let Some(x) = x { env.exprs.insert(k.to_string(), x.clone()); }
    };
    for (k, v, x) in before.iter().filter(|b| res.is_err() || p.loops.iter().any(|n| canon(n) == b.0)) { put_back(env, k, v, x); }
    match res {
        Err(e) => { o.error = Some(ErrOut { msg: e.msg, from: e.at.0, to: e.at.1 }); }
        Ok(_) => {
            for n in p.sets.iter().filter(|n| !p.loops.contains(n) && !env.vars.contains_key(&canon(n))) { env.unset.insert(canon(n)); }
            let (mut texts, mut texes) = (vec![], vec![]);
            for name in p.sets.iter().filter(|n| !p.loops.contains(n)) {
                let k = canon(name);
                let Some(v) = env.vars.get(&k).cloned() else { continue };
                let (t, tx, value, unit) = show_val(&v, "", f);
                texts.push(format!("{k} = {t}"));
                texes.push(format!("{} = {tx}", latex::name(name)));
                o.defs.push(VarOut { name: k.clone(), tex: latex::name(name), value, unit: unit.clone(), id: r.id });
                if !unit.is_empty() { env.shown.insert(k.clone(), unit); }
                known.push(name.clone());
            }
            o.result = texts.join(", ");
            o.result_tex = if texes.is_empty() { String::new() } else { format!("\\Rightarrow\\; {}", texes.join(",\\; ")) };
        }
    }
}

/// Is this the sheet's own unit, defined further down (not yet known)?
fn env_unit_later(env: &Env, name: &str) -> bool { env.later_units.contains(name) && units::find(name).is_none() }

thread_local! { static LATER_UNITS: std::cell::RefCell<std::collections::HashSet<String>> = Default::default(); }
/// The same, for the display unit of a result (set where the sheet starts).
fn env_has_later_unit(u: &str) -> bool { LATER_UNITS.with(|l| l.borrow().contains(u)) }

/// The expressions of a statement.
fn stmt_nodes(st: &Stmt) -> Vec<&Node> {
    match st {
        Stmt::Assign { e, .. } | Stmt::Func { e, .. } | Stmt::Check { e } | Stmt::UnitDef { e, .. } | Stmt::Show { e } => vec![e],
        Stmt::Range { start, next, end, .. } => [Some(start), next.as_ref(), Some(end)].into_iter().flatten().collect(),
        Stmt::Solve { lhs, rhs, lo, hi, .. } => vec![lhs, rhs, lo, hi],
        Stmt::SolveSys { eqs, vars } => eqs.iter().flat_map(|(a, b)| [a, b]).chain(vars.iter().map(|v| &v.1)).collect(),
        Stmt::Optimize { f, vars, range, cons, .. } => std::iter::once(f).chain(vars.iter().map(|v| &v.1)).chain(range.iter().flat_map(|r| [&r.1, &r.2])).chain(cons.iter().flat_map(|c| [&c.0, &c.2])).collect(),
        Stmt::Fit { model, xs, ys, params, .. } => [model, xs, ys].into_iter().chain(params.iter().filter_map(|p| p.1.as_ref())).collect(),
        Stmt::Ode { eqs, lo, hi, inits, .. } => eqs.iter().map(|e| &e.1).chain([lo, hi]).chain(inits.iter().map(|i| &i.1)).collect(),
        Stmt::Plot { ys, lo, hi, .. } => ys.iter().chain([lo, hi]).collect(),
        Stmt::Contour { z, x, y } => vec![z, &x.1, &x.2, &y.1, &y.2],
        Stmt::Study { outs, lo, next, hi, .. } => outs.iter().chain([Some(lo), next.as_ref(), hi.as_ref()].into_iter().flatten()).collect(),
        Stmt::Empty => vec![],
    }
}

/// A number with a unit, then × or ÷ (typed without spaces, as a unit is) and a name of the sheet's that is also a unit
/// symbol: (the number and unit typed, the name). `2 N * L` with spaces is a product meant as such.
fn clash(n: &Node, known: &[String], code: &str) -> Option<(String, String)> {
    fn first(n: &Node) -> Option<&str> { match &n.e { E::Var(v) => Some(v), E::Bin(_, a, _) | E::Index(a, _) => first(a), _ => None } }
    // The number just before the operator: 2*998 kg/m^3 and −998 kg/m^3 end in 998 kg.
    fn last(n: &Node) -> Option<&Node> { match &n.e { E::Num(_, Some(_)) => Some(n), E::Bin("*" | "/", _, b) => last(b), E::Neg(a) => last(a), _ => None } }
    match &n.e {
        E::Bin(op, a, b) => {
            if matches!(*op, "*" | "/") {
                if let (Some(num), Some(v)) = (last(a), first(b)) {
                    let gap: String = code.chars().skip(num.at.1).take(b.at.0.saturating_sub(num.at.1)).collect();
                    if let E::Num(_, Some(u)) = &num.e {
                        if !gap.contains(' ') && known.iter().any(|k| k == v) && units::find(v).is_some() { return Some((format!("{} {}", typed_num(num), u.text), v.to_string())); }
                    }
                }
            }
            clash(a, known, code).or_else(|| clash(b, known, code))
        }
        E::Neg(a) | E::Group(a) | E::Unit(a, _) | E::Im(_, a) => clash(a, known, code),
        E::Call(_, args) => args.iter().find_map(|x| clash(x, known, code)),
        E::Mat(_, rows) => rows.iter().flatten().find_map(|x| clash(x, known, code)),
        E::Index(a, ix) => clash(a, known, code).or_else(|| ix.iter().find_map(|x| clash(x, known, code))),
        E::Var(_) | E::Num(..) => None,
    }
}

fn typed_num(n: &Node) -> String { match &n.e { E::Num(x, _) => { let t = format!("{x}"); if t.len() > 12 { format!("{x:e}") } else { t } } _ => String::new() } }

/// Every name in an expression.
fn names_in(n: &Node, out: &mut Vec<String>) {
    match &n.e {
        E::Var(v) => out.push(v.clone()),
        E::Neg(a) | E::Group(a) | E::Unit(a, _) | E::Im(_, a) => names_in(a, out),
        E::Bin(_, a, b) => { names_in(a, out); names_in(b, out); }
        E::Call(_, a) => a.iter().for_each(|x| names_in(x, out)),
        E::Mat(_, rows) => rows.iter().flatten().for_each(|x| names_in(x, out)),
        E::Index(a, i) => { names_in(a, out); i.iter().for_each(|x| names_in(x, out)); }
        E::Num(..) => {}
    }
}

/// A model as a sum of signed terms: a + b*Q − c*Q^2 → (+, a), (+, b*Q), (−, c*Q^2).
fn terms<'a>(n: &'a Node, sign: f64, out: &mut Vec<(f64, &'a Node)>) {
    match &n.e {
        E::Bin("+", a, b) => { terms(a, sign, out); terms(b, sign, out); }
        E::Bin("-", a, b) => { terms(a, sign, out); terms(b, -sign, out); }
        E::Neg(a) => terms(a, -sign, out),
        E::Group(a) => terms(a, sign, out),
        _ => out.push((sign, n)),
    }
}

/// Which parameter a term is proportional to: Some(None) for a term with none, Some(Some(j)) when parameter j
/// appears once as a factor (b, b*Q, Q^2*c, b*Q/D), None when the term is not linear in the parameters.
fn factor_of(t: &Node, names: &[String]) -> Option<Option<usize>> {
    let mut all = vec![];
    names_in(t, &mut all);
    let used: Vec<usize> = all.iter().filter_map(|n| names.iter().position(|p| *p == canon(n))).collect();
    if used.is_empty() { return Some(None); }
    if used.len() != 1 { return None; }
    let p = &names[used[0]];
    fn has(n: &Node, p: &str) -> bool { let mut a = vec![]; names_in(n, &mut a); a.iter().any(|x| canon(x) == p) }
    fn factor(n: &Node, p: &str) -> bool {
        match &n.e {
            E::Var(v) => canon(v) == p,
            E::Group(a) | E::Neg(a) => factor(a, p),
            E::Bin("*", a, b) => (factor(a, p) && !has(b, p)) || (factor(b, p) && !has(a, p)),
            E::Bin("/", a, b) => factor(a, p) && !has(b, p),
            _ => false,
        }
    }
    factor(t, p).then_some(Some(used[0]))
}

/// Every name a line defines: one, or the unknowns of `solve … for x = g, y = g`.
fn defined_names(t: &str) -> Vec<String> {
    let Ok(toks) = parse::lex(t) else { return vec![] };
    if matches!(toks.first().map(|x| &x.0), Some(parse::Tok::Id(w)) if w == "ode") {
        let to = toks.iter().position(|x| x.0 == parse::Tok::Id("for".into())).unwrap_or(toks.len());
        let mut out = vec![];
        for j in 1..to {
            if let (parse::Tok::Id(n), Some((parse::Tok::Op("="), _))) = (&toks[j].0, toks.get(j + 1)) {
                let base = n.trim_end_matches('\'');
                for k in 0..=n.len() - base.len() { out.push(format!("{base}{}", "'".repeat(k))); }
            }
        }
        return out;
    }
    if matches!(toks.first().map(|x| &x.0), Some(parse::Tok::Id(w)) if w == "fit") {
        let mut out: Vec<String> = toks.get(1).and_then(|x| if let parse::Tok::Id(n) = &x.0 { Some(n.clone()) } else { None }).into_iter().collect();
        if let Some(k) = toks.iter().position(|x| x.0 == parse::Tok::Id("for".into())) {
            for j in k + 1..toks.len() { if let (parse::Tok::Id(n), Some(prev)) = (&toks[j].0, toks.get(j - 1)) { if matches!(&prev.0, parse::Tok::Op(",")) || prev.0 == parse::Tok::Id("for".into()) { out.push(n.clone()); } } }
        }
        return out;
    }
    if matches!(toks.first().map(|x| &x.0), Some(parse::Tok::Id(w)) if w == "minimize" || w == "maximize") {
        let Some(k) = toks.iter().position(|x| x.0 == parse::Tok::Id("for".into())) else { return vec![] };
        let to = toks.iter().position(|x| x.0 == parse::Tok::Id("with".into())).unwrap_or(toks.len()).max(k + 1);
        let sys: Vec<String> = (k + 1..to).filter_map(|j| match (&toks[j].0, toks.get(j + 1).map(|x| &x.0)) { (parse::Tok::Id(n), Some(parse::Tok::Op("="))) => Some(n.clone()), _ => None }).collect();
        if !sys.is_empty() { return sys; }
        return match toks.get(k + 1) { Some((parse::Tok::Id(n), _)) => vec![n.clone()], _ => vec![] };
    }
    if matches!(toks.first().map(|x| &x.0), Some(parse::Tok::Id(w)) if w == "solve") {
        if let Some(k) = toks.iter().position(|x| x.0 == parse::Tok::Id("for".into())) {
            let sys: Vec<String> = (k + 1..toks.len()).filter_map(|j| match (&toks[j].0, toks.get(j + 1).map(|x| &x.0)) { (parse::Tok::Id(n), Some(parse::Tok::Op("="))) => Some(n.clone()), _ => None }).collect();
            if !sys.is_empty() { return sys; }
        }
    }
    defined_name(t).into_iter().collect()
}

/// The name a line defines (`x = …`, `f(x) = …`, `solve … for x in …`), without parsing it fully.
fn defined_name(t: &str) -> Option<String> {
    let toks = parse::lex(t).ok()?;
    match (toks.first().map(|x| &x.0), toks.get(1).map(|x| &x.0)) {
        (Some(parse::Tok::Id(w)), _) if w == "solve" || w == "minimize" || w == "maximize" => toks.iter().position(|x| x.0 == parse::Tok::Id("for".into())).and_then(|i| match toks.get(i + 1) { Some((parse::Tok::Id(n), _)) => Some(n.clone()), _ => None }),
        (Some(parse::Tok::Id(n)), Some(parse::Tok::Op("=" | "("))) if n != "check" && n != "plot" => Some(n.clone()),
        _ => None,
    }
}

/// A complex number written out, such as 3 + 4j, -2j or (8 + 6j) Ω: an input, so its value is not repeated.
fn complex_literal(n: &Node) -> bool {
    fn lit(n: &Node, im: &mut bool) -> bool {
        match &n.e {
            E::Num(..) => true,
            E::Im(..) => { *im = true; true }
            E::Neg(x) | E::Group(x) | E::Unit(x, _) => lit(x, im),
            E::Bin("+" | "-", a, b) => lit(a, im) && lit(b, im),
            _ => false,
        }
    }
    let mut im = false;
    lit(n, &mut im) && im
}

/// `\\mathrm{j}` for j or i when the sheet has no name of that spelling.
fn imag_unit(env: &Env, v: &str) -> Option<String> {
    matches!(v, "i" | "j").then_some(()).filter(|_| !env.vars.contains_key(v)).map(|_| format!("\\mathrm{{{v}}}"))
}

/// The expression with each name replaced by its value in the unit it is shown in; π and e stay symbols.
fn substituted(env: &Env, e: &Node, f: &Fmt) -> String {
    let has_name = |n: &Node| { let mut st = vec![n]; while let Some(x) = st.pop() { match &x.e { E::Var(v) if !matches!(canon(v).as_str(), "π" | "e") && !(matches!(v.as_str(), "i" | "j") && !env.vars.contains_key(v.as_str())) => return true, E::Neg(a) | E::Group(a) => st.push(a), E::Bin(_, a, b) => { st.push(a); st.push(b); } E::Call(_, a) => st.extend(a.iter()), _ => {} } } false };
    if !has_name(e) { return String::new(); }
    let sub = |name: &str| -> Option<String> {
        let k = canon(name);
        if k == "π" || k == "e" { return None; }
        if let Some(t) = imag_unit(env, name) { return Some(t); }
        let v = env.vars.get(&k).cloned().or_else(|| constant(&k).filter(|v| !v.cx())).filter(|v| !v.vec && !v.logic)?;
        // An angle is put in as radians: e^(0.3·2.840 rad), not e^(0.3·162.7°), which reads as 48.8 in the exponent.
        let want = if units::is_none(&v.dim) && v.dim[7] != 0 { "rad" } else { env.shown.get(&k).map(|u| u.as_str()).unwrap_or("") };
        let t = show_val(&v, want, f).1;
        // A complex value inside a product is bracketed: (3 + 4j) · 2.
        Some(if v.cx() && !t.starts_with("\\left(") { format!("\\left({t}\\right)") } else { t })
    };
    latex::node_with(e, &sub)
}

fn region(env: &mut Env, r: &Region, f: &Fmt, known: &mut Vec<String>, subst: bool) -> RegionOut {
    let mut o = RegionOut { id: r.id, ..Default::default() };
    env.steps = 0;
    env.calls = 0;
    if r.kind == Kind::Table { table(env, r, f, known, &mut o); return o; }
    if r.kind == Kind::Material { material(env, r, f, known, &mut o); return o; }
    if r.kind == Kind::Program { program(env, r, f, known, &mut o); return o; }
    if !matches!(r.kind, Kind::Math | Kind::Check | Kind::Solve | Kind::Plot) || r.text.trim().is_empty() { return o; }
    // Text after # describes the line: `Q = 120 m^3/h  # design flow`.
    let (code, note) = split_note(&r.text);
    o.note = note.into();
    let st = match parse::statement(code, known) {
        Ok(s) => s,
        Err(mut e) => {
            // A unit of the sheet's own used above its line.
            if let Some(u) = env.later_units.iter().find(|u| e.msg.starts_with(&format!("“{u}” is not a unit")) || e.msg.ends_with(&format!("before “{u}”."))) { e.msg = format!("{u} is a unit defined further down: move its line above this one."); }
            o.error = Some(ErrOut { msg: e.msg, from: e.at.0, to: e.at.1 });
            o.latex = latex::escape_text(code);
            if let Some(n) = defined_name(code) { o.name = canon(&n); }
            return o;
        }
    };
    // A name of the sheet's that is also a unit's symbol stops a unit after a number (998 kg/m^3 divides by the m above):
    // say so, and how to write the unit.
    // The line's own names (a function's parameters, the unknown of solve or plot) are meant as names.
    let own: Vec<String> = match &st { Stmt::Func { params, .. } => params.clone(), Stmt::Solve { var, .. } | Stmt::Plot { var, .. } | Stmt::Study { var, .. } | Stmt::Fit { var, .. } | Stmt::Ode { var, .. } => vec![var.clone()], Stmt::SolveSys { vars, .. } => vars.iter().map(|v| v.0.clone()).collect(), Stmt::Optimize { vars, range, .. } => vars.iter().map(|v| v.0.clone()).chain(range.iter().map(|r| r.0.clone())).collect(), Stmt::Contour { x, y, .. } => vec![x.0.clone(), y.0.clone()], _ => vec![] };
    let sheet_names: Vec<String> = known.iter().filter(|k| !own.contains(k)).cloned().collect();
    let full = |name: &str| units::list().into_iter().find(|u| u.0 == name).map(|u| u.1).unwrap_or("the unit");
    if let Some((unit, name)) = stmt_nodes(&st).into_iter().find_map(|n| clash(n, &sheet_names, code)) {
        o.warn = format!("After {unit}, {name} is read as your name {name} defined above, not {name} the unit ({}). For the unit, put the units in brackets, such as 998 (kg/m^3); or give your {name} another name.", full(&name));
    } else if let Some(name) = parse::names_read_as_units().into_iter().find(|n| sheet_names.contains(n)) {
        o.warn = format!("In brackets after a number, {name} is read as the unit {name} ({}), not your name {name}: brackets after a number hold units. For your name, write the number and a *: 1.5*({name}…).", full(&name));
    }
    if r.kind == Kind::Check && !matches!(st, Stmt::Check { .. } | Stmt::Empty) {
        o.latex = latex::stmt(&st);
        o.error = Some(ErrOut { msg: "A check starts with “check”, such as check sigma <= sigma_allow.".into(), from: 0, to: code.chars().count() });
        return o;
    }
    // j and i, when they are the imaginary unit rather than a name of the sheet, are drawn upright like a unit.
    let bound: Vec<&str> = match &st { Stmt::Func { params, .. } => params.iter().map(|p| p.as_str()).collect(), Stmt::Solve { var, .. } | Stmt::Plot { var, .. } | Stmt::Study { var, .. } => vec![var.as_str()], Stmt::SolveSys { vars, .. } => vars.iter().map(|v| v.0.as_str()).collect(), Stmt::Fit { var, .. } | Stmt::Ode { var, .. } => vec![var.as_str()], Stmt::Optimize { vars, range, .. } => vars.iter().map(|v| v.0.as_str()).chain(range.iter().map(|r| r.0.as_str())).collect(), Stmt::Contour { x, y, .. } => vec![x.0.as_str(), y.0.as_str()], _ => vec![] };
    o.latex = latex::stmt_with(&st, &|v| imag_unit(env, v).filter(|_| !bound.contains(&v)));
    // simplify, expand and factor give an exact expression, not a value.
    let sym_call = |e: &Node| match &e.e { E::Call(fname, args) if crate::sym::OPS.contains(&fname.as_str()) && args.len() == 1 => Some((fname.clone(), args[0].clone())), _ => None };
    let symbolic = match &st { Stmt::Show { e } => sym_call(e).map(|c| (None, c, e.at)), Stmt::Assign { name, e, .. } => sym_call(e).map(|c| (Some(name.clone()), c, e.at)), _ => None };
    if let Some((name, (op, arg), at)) = symbolic {
        let nm = |v: &str| latex::name(v);
        let res = crate::sym::from_node(&arg, &|v| env.look(v)).and_then(|r| {
            let (t, x) = if op == "factor" {
                let (mut n, mut d) = (crate::sym::factor(&r.num)?, crate::sym::factor(&r.den)?);
                // One whole-number constant on each side: 3/(2(x + 1)(x − 1)), not (3/2)/((x + 1)(x − 1)).
                if r.den.as_const() != Some(crate::sym::Q::ONE) { let q = crate::sym::Q::new(n.c.n * d.c.d, n.c.d * d.c.n).map_err(|e| e.to_string())?; (n.c, d.c) = (crate::sym::Q::int(q.n), crate::sym::Q::int(q.d)); }
                let (nt, nx) = crate::sym::factored_text(&n, &nm);
                if r.den.as_const() == Some(crate::sym::Q::ONE) { (nt, nx) } else { let (dt, dx) = crate::sym::factored_text(&d, &nm); (format!("{}/{}", crate::sym::bracket(nt, crate::sym::factored_term(&n)), crate::sym::bracket(dt, crate::sym::factored_atom(&d))), format!("\\frac{{{nx}}}{{{dx}}}")) }
            } else { crate::sym::ratf_text(&r, &nm) };
            Ok((r, t, x))
        });
        match res {
            Ok((r, t, x)) => {
                o.result = t.clone();
                o.value = t;
                o.result_tex = x;
                if let Some(n) = name {
                    o.name = canon(&n);
                    env.vars.remove(&canon(&n));
                    env.exprs.insert(canon(&n), r);
                    known.push(n);
                }
            }
            Err(m) => { o.error = Some(ErrOut { msg: m, from: at.0, to: at.1 }); if let Some(n) = name { o.name = canon(&n); } }
        }
        return o;
    }
    let res: R<()> = (|| {
        match &st {
            Stmt::Empty => {}
            Stmt::UnitDef { name, at, e } => {
                // A sheet written before 0.3.1 that defined a standard volume itself keeps its own definition.
                let own_std = units::STANDARD.contains(&name.as_str()) || units::GAUGE.contains(&name.as_str());
                if units::find(name).is_some() && !own_std { return fail(format!("{name} is a unit already: choose another symbol."), *at); }
                // Words the sheet reads as keywords or functions cannot be units.
                if ["for", "in", "to", "from", "log", "if", "else", "while", "end", "break", "return", "check", "solve", "plot", "fit", "ode", "unit", "then", "and", "or", "not", "minimize", "maximize", "with", "study", "contour"].contains(&name.as_str()) || builtin_name(name) || FUNCTIONS.iter().any(|f| f.0.split('(').next() == Some(name.as_str())) {
                    return fail(format!("{name} is a word the sheet reads itself: choose another symbol for the unit."), *at);
                }
                // A name anywhere on the sheet (above, or further down) would be read two ways.
                if env.vars.contains_key(&canon(name)) || env.funcs.contains_key(&canon(name)) || env.progs.contains_key(&canon(name)) || env.odes.contains_key(&canon(name)) || env.later.contains_key(&canon(name)) || constant(&canon(name)).is_some() {
                    return fail(format!("{} is a name on this sheet already: choose another symbol for the unit.", show(&canon(name))), *at);
                }
                if !name.chars().all(|c| c.is_alphanumeric() || c == '_') { return fail("A unit's symbol is letters and digits, such as bbl or kWh_th.", *at); }
                let v = env.eval(e)?;
                real(&v, "A unit", e.at)?;
                if v.many() { return fail("A unit is one value, such as 158.987 L.", e.at); }
                if gauge(&v) { return fail("A unit cannot be a gauge pressure; use a pressure (bar).", e.at); }
                if v.abs { return fail("A unit cannot be an absolute temperature; use a difference (K).", e.at); }
                if v.x().is_infinite() { return fail("This unit is too large to hold (beyond about 10³⁰⁸ in SI).", e.at); }
                if !(v.x() > 0.0 && v.x().is_finite()) { return fail("A unit is a size above zero.", e.at); }
                units::custom_add(name, v.x(), v.dim);
                if own_std { o.warn = format!("{name} is built in from 0.3.1 as {}; this sheet's own definition is used here. Delete this line to use the built-in one.", if units::GAUGE.contains(&name.as_str()) { "a gauge pressure, over the atmosphere" } else { "a standard volume of gas, counted in moles" }); }
                let (t, tx, _, _) = show_val(&v, "", f);
                o.result = format!("1 {name} = {t}");
                o.result_tex = tx;
                // Written as a number with its unit (158.987 L), the value is not repeated.
                o.input = matches!(e.e, E::Num(..));
            }
            Stmt::Ode { eqs, var, lo, hi, inits } => {
                let (a, b) = (env.eval(lo)?, env.eval(hi)?);
                real(&a, "The range", lo.at)?;
                real(&b, "The range", hi.at)?;
                if a.many() || b.many() { return fail("The range goes between single values.", (lo.at.0, hi.at.1)); }
                // A bare 0 at either end takes the other end's unit (for t in 0 .. 10 s); not an absolute temperature's.
                let bare = |v: &Val| v.x() == 0.0 && units::is_none(&v.dim);
                if (bare(&a) && b.abs) || (bare(&b) && a.abs) { return fail(if gauge(&a) || gauge(&b) { "Give 0 with its unit here: 0 barg and 0 bar are not the same pressure." } else { "Give 0 with its unit here: 0 °C or 0 K are not the same temperature." }, (lo.at.0, hi.at.1)); }
                let a = if bare(&a) { Val { dim: b.dim, ..a } } else { a };
                let b = if bare(&b) { Val { dim: a.dim, ..b } } else { b };
                let (a, b) = same_turns(a, b);
                same_or(&a, &b, "use", hi.at)?;
                if b.x().partial_cmp(&a.x()) != Some(std::cmp::Ordering::Greater) || !(b.x() - a.x()).is_finite() { return fail("The range must go from a smaller to a larger value.", (lo.at.0, hi.at.1)); }
                let tdim = a.dim;
                if var.ends_with('\'') { return fail("The variable after for is a plain name, such as t.", lo.at); }
                // The states: each equation's name and its lower derivatives (x'' gives x and x'), in order.
                let span = (eqs[0].1.at.0, eqs[eqs.len() - 1].1.at.1);
                let mut states: Vec<(String, usize, Option<usize>)> = vec![]; // name, equation, index of the next state
                for (k, (n, _)) in eqs.iter().enumerate() {
                    let base = n.trim_end_matches('\'');
                    let order = n.len() - base.len();
                    if order > 4 { return fail("At most a fourth derivative.", span); }
                    for j in 0..order {
                        let s = format!("{base}{}", "'".repeat(j));
                        if states.iter().any(|x| x.0 == s) { return fail(format!("{} has two equations.", show(&canon(&s))), span); }
                        if canon(&s) == canon(var) { return fail(format!("{} is the variable the equations run over; name the state otherwise.", show(&canon(var))), span); }
                        let next = (j + 1 < order).then_some(states.len() + 1);
                        states.push((s, k, next));
                    }
                }
                if states.len() > 20 { return fail("At most 20 states.", span); }
                for (k, (n, x)) in inits.iter().enumerate() { if inits[..k].iter().any(|(m, _)| canon(m) == canon(n)) { return fail(format!("{} has two starting values.", show(&canon(n))), x.at); } }
                for (n, x) in inits { if !states.iter().any(|s| canon(&s.0) == canon(n)) { return fail(format!("{} is not one of these equations' states: they are {}.", show(&canon(n)), states.iter().map(|s| show(&canon(&s.0))).collect::<Vec<_>>().join(", ")), x.at); } }
                // Starting values give the units: each derivative is its state's units per unit of time (a bare 0 takes them).
                let mut y0 = vec![];
                let mut vals: Vec<Val> = vec![];
                for (k, (s, _, _)) in states.iter().enumerate() {
                    let Some((_, x)) = inits.iter().find(|(n, _)| canon(n) == canon(s)) else { return fail(format!("Give a starting value for {}: … from {} = …", show(&canon(s)), s), span) };
                    let mut v = env.eval(x)?.one();
                    real(&v, "A starting value", x.at)?;
                    if v.many() { return fail("A starting value is one value.", x.at); }
                    let lower = (k > 0 && states[k - 1].2 == Some(k)).then(|| vals[k - 1].dim);
                    if let Some(d) = lower {
                        let want = units::div(&d, &tdim);
                        if v.x() == 0.0 && units::is_none(&v.dim) { v.dim = want; }
                        if !units::same(&v.dim, &want) { return fail(format!("{} is the rate of {}, so it is in {} per {}; this is {}.", show(&canon(s)), show(&canon(&states[k - 1].0)), dim_name(&d), dim_name(&tdim), dim_name(&v.dim)), x.at); }
                        v.abs = false;
                    }
                    y0.push(v.x());
                    vals.push(v);
                }
                let keys: Vec<String> = states.iter().map(|s| canon(&s.0)).chain([canon(var)]).collect();
                let saved: Vec<Option<Val>> = keys.iter().map(|k| env.vars.get(k).cloned()).collect();
                let restore = |env: &mut Env| for (k, s) in keys.iter().zip(&saved) { match s { Some(v) => { env.vars.insert(k.clone(), v.clone()); } None => { env.vars.remove(k); } } };
                let mut rhs = |t: f64, y: &[f64]| -> R<Vec<f64>> {
                    env.vars.insert(canon(var), Val { v: vec![t], dim: tdim, abs: a.abs, ..Default::default() });
                    for (k, s) in states.iter().enumerate() { env.vars.insert(canon(&s.0), Val { v: vec![y[k]], ..vals[k].clone() }); }
                    let mut d = vec![0.0; states.len()];
                    for (k, s) in states.iter().enumerate() {
                        d[k] = match s.2 {
                            Some(next) => y[next],
                            None => {
                                let e = &eqs[s.1].1;
                                let v = env.eval(e)?;
                                real(&v, "A derivative", e.at)?;
                                if v.many() { return fail("A derivative is one value at each time.", e.at); }
                                let want = units::div(&vals[k].dim, &tdim);
                                if !units::same(&v.dim, &want) { return fail(format!("{} must be in {} per {} (the units of {} over time); this is {}.{}", show(&canon(&eqs[s.1].0)), dim_name(&vals[k].dim), dim_name(&tdim), show(&canon(&s.0)), dim_name(&v.dim), if units::same(&v.dim, &vals[k].dim) && units::same(&tdim, &[0, 0, 1, 0, 0, 0, 0, 0]) { " Divide it by a time, such as -x/(1 s)." } else { "" }), e.at); }
                                v.x()
                            }
                        };
                    }
                    Ok(d)
                };
                let f0 = match rhs(a.x(), &y0) { Ok(v) => v, Err(e) => { restore(env); return Err(e); } };
                let scale: Vec<f64> = y0.iter().zip(&f0).map(|(y, d)| if *y != 0.0 { y.abs() } else if *d != 0.0 { d.abs() * (b.x() - a.x()) } else { 1.0 }).collect();
                let solved = crate::ode::solve(&mut rhs, a.x(), b.x(), y0, &scale);
                restore(env);
                // The end of the range in the unit it was typed in (100 s, not 1.667 min).
                let unit_of = |n: &Node| match &n.e { E::Num(_, Some(u)) => Some(u.text.clone()), E::Neg(x) => match &x.e { E::Num(_, Some(u)) => Some(u.text.clone()), _ => None }, _ => None };
                let typed = unit_of(hi).or_else(|| unit_of(lo)).unwrap_or_default();
                let at_t = |t: f64| show_val(&Val { v: vec![t], ..b.clone() }, &typed, f).0;
                let path = match solved {
                    Ok(p) => p,
                    Err((t, Some(e))) => return Err(Error { msg: format!("At {} = {}: {}", show(&canon(var)), at_t(t), e.msg), at: e.at }),
                    Err((t, None)) => return fail(format!("The solution changes too fast to follow after {} = {} (the equations may be stiff, or blow up): try a shorter range or other values.", show(&canon(var)), at_t(t)), span),
                };
                let sol = std::sync::Arc::new(crate::ode::Solved { path, dims: vals.iter().map(|v| v.dim).collect(), abs: vals.iter().map(|v| v.abs).collect(), tdim, tabs: a.abs });
                // Each state is a function of time for the lines below; the line shows the values at the end.
                let (end, end_tex, _, xu_end) = show_val(&b, &typed, f);
                let (mut texts, mut texes) = (vec![], vec![]);
                let last = sol.path.ys.last().cloned().unwrap_or_default();
                for (k, (s, _, _)) in states.iter().enumerate() {
                    let key = canon(s);
                    env.funcs.remove(&key);
                    env.progs.remove(&key);
                    env.fitted.remove(&key);
                    env.odes.insert(key.clone(), (sol.clone(), k, false));
                    let (t, tx, _, _) = show_val(&Val { v: vec![last[k]], ..vals[k].clone() }, "", f);
                    texts.push(format!("{key} = {t}"));
                    texes.push(format!("{} = {tx}", latex::name(s)));
                    known.push(s.clone());
                }
                // Each equation's own derivative (h' for h' = …, y'' for y'' = …) is a function too.
                for (n, _) in eqs {
                    let base = n.trim_end_matches('\'');
                    let last = format!("{base}{}", "'".repeat(n.len() - base.len() - 1));
                    if let Some(k) = states.iter().position(|s| s.0 == last) {
                        let key = canon(n);
                        env.funcs.remove(&key);
                        env.progs.remove(&key);
                        env.fitted.remove(&key);
                        env.odes.insert(key, (sol.clone(), k, true));
                        known.push(n.clone());
                    }
                }
                o.name = canon(&states[0].0);
                o.result = format!("at {} = {end}: {}", show(&canon(var)), texts.join(", "));
                o.result_tex = format!("\\text{{at }} {} = {end_tex}:\\; {}", latex::name(var), texes.join(",\\; "));
                // A plot of the states themselves (not their derivatives) that share the first one's units.
                let base: Vec<usize> = (0..states.len()).filter(|k| *k == 0 || states[k - 1].2 != Some(*k)).filter(|k| units::same(&vals[*k].dim, &vals[0].dim)).collect();
                let n = 121;
                let xs: Vec<f64> = (0..n).map(|i| a.x() + (b.x() - a.x()) * i as f64 / (n - 1) as f64).collect();
                let mut p = PlotOut::default();
                // The time axis in the unit of the end of the range (0 .. 10 min reads in min, not ms).
                let xu = xu_end;
                let (xk, xo, _) = units::display(b.x(), &shown_dim(&b), b.abs, &xu, f.us);
                p.xs = xs.iter().map(|x| (x - xo) / xk).collect();
                p.xlabel = show(&canon(var));
                p.xunit = xu;
                let mut big = 0.0f64;
                for k in &base {
                    let ys: Vec<f64> = xs.iter().map(|x| sol.path.at(*k, *x)).collect();
                    big = ys.iter().fold(big, |m, v| m.max(v.abs()));
                    p.series.push(Series { label: show(&canon(&states[*k].0)), ys, ..Default::default() });
                }
                let (yk, yo, yl) = units::display(big, &shown_dim(&vals[0]), vals[0].abs, &r.unit, f.us);
                for s in &mut p.series { for v in &mut s.ys { *v = (*v - yo) / yk; } }
                p.yunit = yl;
                o.plot = Some(p);
            }
            Stmt::Fit { name, var, model, xs, ys, params } => {
                let (xv, yv) = (env.eval(xs)?, env.eval(ys)?);
                for (v, n) in [(&xv, xs), (&yv, ys)] {
                    real(v, "fit", n.at)?;
                    if !v.vec || v.mat() { return fail("The data are two vectors of the same length, such as two columns of a table.", n.at); }
                }
                let m = xv.v.len();
                if yv.v.len() != m { return fail(format!("The data have {m} x values and {} y values: they need the same number.", yv.v.len()), (xs.at.0, ys.at.1)); }
                for (v, n, w) in [(&xv, xs, "x"), (&yv, ys, "y")] {
                    if let Some(i) = v.v.iter().position(|x| !x.is_finite()) { return fail(format!("Value {} of the {w} data is empty or not a number.", i + 1), n.at); }
                }
                let mut in_model = vec![];
                names_in(model, &mut in_model);
                let in_model: Vec<String> = in_model.iter().map(|n| canon(n)).collect();
                for (k, p) in params.iter().enumerate() {
                    let c = canon(&p.0);
                    if c == canon(var) { return fail(format!("{} is the model's variable, not a parameter.", show(&c)), model.at); }
                    if params[..k].iter().any(|q| canon(&q.0) == c) { return fail(format!("{} is listed twice.", show(&c)), model.at); }
                    if !in_model.contains(&c) { return fail(format!("{} is listed but is not in the model.", show(&c)), model.at); }
                }
                // The parameters: as listed, or every name in the model the sheet does not define (not the variable, not a constant).
                let names: Vec<String> = if params.is_empty() {
                    let mut all = vec![];
                    names_in(model, &mut all);
                    let mut ps: Vec<String> = vec![];
                    for n in all { let k = canon(&n); if k != canon(var) && !env.vars.contains_key(&k) && constant(&k).is_none() && imag_unit(env, &n).is_none() && !ps.contains(&k) { ps.push(k); } }
                    ps
                } else { params.iter().map(|p| canon(&p.0)).collect() };
                if names.is_empty() {
                    let mut all = vec![];
                    names_in(model, &mut all);
                    let mut taken: Vec<String> = all.iter().map(|n| canon(n)).filter(|k| *k != canon(var) && env.vars.contains_key(k)).collect();
                    taken.dedup();
                    return fail(if taken.is_empty() { "This model has nothing to fit: name its parameters, such as a + b*Q.".to_string() } else { format!("Every name in this model is defined on the sheet already: list the parameters to fit after for, such as … for {}.", taken.join(", ")) }, model.at);
                }
                if names.len() > 10 { return fail("A fit has at most 10 parameters.", model.at); }
                if m < names.len() { return fail(format!("{} parameters need at least {} data points; there are {m}.", names.len(), names.len()), (xs.at.0, ys.at.1)); }
                if m > 100_000 { return fail("A fit takes at most 100,000 points.", (xs.at.0, ys.at.1)); }
                let mut keys: Vec<String> = names.clone();
                keys.push(canon(var));
                let saved: Vec<Option<Val>> = keys.iter().map(|k| env.vars.get(k).cloned()).collect();
                let restore = |env: &mut Env| for (k, s) in keys.iter().zip(&saved) { match s { Some(v) => { env.vars.insert(k.clone(), v.clone()); } None => { env.vars.remove(k); } } };
                let xi = |i: usize| Val { v: vec![xv.v[i]], dim: xv.dim, abs: xv.abs, ..Default::default() };
                let units_out: std::cell::RefCell<Vec<String>> = Default::default();
                let found: R<(Vec<Val>, f64)> = (|| {
                    let mut ts = vec![];
                    terms(model, 1.0, &mut ts);
                    let lin: Option<Vec<Option<usize>>> = ts.iter().map(|(_, t)| factor_of(t, &names)).collect();
                    let guesses = params.iter().all(|p| p.1.is_some()) && !params.is_empty();
                    match lin {
                        // Linear in its parameters: y − (known terms) = Σ p_j g_j(x), solved at once; each p_j takes y's units over g_j's.
                        Some(which) if !guesses => {
                            let (mut a, mut b) = (vec![vec![0.0; names.len()]; m], vec![0.0; m]);
                            let mut gdim: Vec<Option<Dim>> = vec![None; names.len()];
                            for i in 0..m {
                                env.vars.insert(canon(var), xi(i));
                                let mut rest = yv.v[i];
                                for ((sign, t), w) in ts.iter().zip(&which) {
                                    if let Some(j) = w { env.vars.insert(names[*j].clone(), Val::plain(1.0)); }
                                    let g = env.eval(t)?;
                                    real(&g, "fit", t.at)?;
                                    if g.many() { return fail("Each term of the model is one value at each point.", t.at); }
                                    match w {
                                        Some(j) => {
                                            if gdim[*j].is_some_and(|d| !units::same(&d, &g.dim)) { return fail(format!("{} multiplies terms in different units, so it cannot have one unit.", show(&names[*j])), t.at); }
                                            gdim[*j] = Some(g.dim);
                                            a[i][*j] += sign * g.x();
                                        }
                                        None => { same_or(&yv, &g, "add", t.at)?; rest -= sign * g.x(); }
                                    }
                                }
                                b[i] = rest;
                            }
                            let p = crate::solve::lstsq(&a, &b).ok_or_else(|| Error { msg: "The data do not fix every parameter (they are not independent here): check the model, or give more points with different x values.".into(), at: model.at })?;
                            let ymax = yv.v.iter().fold(0.0f64, |m, v| m.max(v.abs()));
                            let vals: Vec<Val> = p.iter().enumerate().zip(&gdim).map(|((j, v), d)| {
                                // A coefficient whose whole contribution is round-off beside the data is zero.
                                let gmax = a.iter().fold(0.0f64, |m, r| m.max(r[j].abs()));
                                let v = if (v * gmax).abs() <= 1e-12 * ymax { 0.0 } else { *v };
                                let d = d.unwrap_or(NONE);
                                let abs = yv.abs && units::is_none(&d);
                                // An absolute temperature of 0 °C up to round-off is 0 °C.
                                let v = if abs && (v - 273.15).abs() <= 1e-12 * ymax { 273.15 } else { v };
                                Val { abs, ..Val::num(v, units::div(&yv.dim, &d)) }
                            }).collect();
                            {
                                    let shown = |n: &Node, v: &Val| match &n.e { E::Var(k) => env.shown.get(&canon(k)).cloned(), _ => None }.unwrap_or_else(|| show_val(v, "", f).3);
                                    let (yu, xu) = (shown(ys, &yv), shown(xs, &xv));
                                    *units_out.borrow_mut() = gdim.iter().map(|d| {
                                        let d = d.unwrap_or(NONE);
                                        if units::is_none(&d) { return yu.clone(); }
                                        (-6i8..=6).filter(|k| *k != 0).find(|k| units::same(&units::pow(&xv.dim, *k), &d)).map(|k| {
                                            // A slope of an absolute temperature is a difference: K for °C, Δ°F for °F.
                                            let yy = if yu.is_empty() { "1".to_string() } else { yu.replace("°C", "K").replace("°F", "Δ°F") };
                                            // Brackets only around a compound unit: m/s, m/(m³/h).
                                            let xu = if xu.contains(['/', '·', '*', ' ']) { format!("({xu})") } else { xu.clone() };
                                            match k { 1 => format!("{yy}/{xu}"), -1 => format!("{yy}*{xu}"), k if k > 0 => format!("{yy}/{xu}^{k}"), k => format!("{yy}*{xu}^{}", -k) }
                                        }).unwrap_or_default()
                                    }).collect();
                            }
                            Ok((vals, 0.0))
                        }
                        // Not linear (or guesses given): Levenberg–Marquardt from the guesses, which give the units.
                        _ => {
                            let gs: Vec<Val> = names.iter().map(|n| params.iter().find(|p| canon(&p.0) == *n).and_then(|p| p.1.as_ref())).map(|g| g.map(|g| env.eval(g).map(Val::one))).collect::<Option<R<Vec<Val>>>>().ok_or_else(|| Error { msg: format!("This model is not linear in its parameters as written: multiply out brackets such as 2*(a + b*x), or give each parameter a starting guess, such as fit {name}({var}) = … to …, … for {} = 1, …", names[0]), at: model.at })??;
                            for (g, p) in gs.iter().zip(params) { real(g, "A starting guess", p.1.as_ref().map(|n| n.at).unwrap_or(model.at))?; if g.many() { return fail("A starting guess is one value.", model.at); } }
                            if m > 5000 { return fail("A fit from starting guesses takes at most 5,000 points.", (xs.at.0, ys.at.1)); }
                            let cs: Vec<f64> = gs.iter().map(|g| if g.x() != 0.0 { g.x().abs() } else { 1.0 }).collect();
                            let ys_scale = (yv.v.iter().map(|v| v * v).sum::<f64>() / m as f64).sqrt().max(1e-300);
                            let evals = std::cell::Cell::new(0usize);
                            let resid = |env: &mut Env, p: &[f64]| -> R<Vec<f64>> {
                                evals.set(evals.get() + m);
                                for (k, (n, g)) in names.iter().zip(&gs).enumerate() { env.vars.insert(n.clone(), Val { v: vec![p[k]], ..g.clone() }); }
                                (0..m).map(|i| {
                                    env.vars.insert(canon(var), xi(i));
                                    let f = env.eval(model)?;
                                    real(&f, "fit", model.at)?;
                                    if f.many() { return fail("The model is one value at each point.", model.at); }
                                    same_or(&yv, &f, "compare", model.at)?;
                                    Ok((f.x() - yv.v[i]) / ys_scale)
                                }).collect()
                            };
                            let mut p: Vec<f64> = gs.iter().map(|g| g.x()).collect();
                            let mut r = resid(env, &p)?;
                            if r.iter().any(|v| !v.is_finite()) { return fail("The model cannot be worked out at every point from these guesses.", model.at); }
                            let ss = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
                            let n = p.len();
                            let mut lam: f64 = 1e-3;
                            let mut settled = false;
                            for step in 0..300 {
                                // The Jacobian in relative parameters, then a damped step, the damping eased when a step helps.
                                let mut aug = vec![vec![0.0; n]; m + n];
                                for j in 0..n {
                                    let h = 1e-7 * if p[j] != 0.0 { p[j].abs() } else { cs[j] };
                                    let mut ph = p.clone();
                                    ph[j] += h;
                                    let rh = resid(env, &ph)?;
                                    for i in 0..m { aug[i][j] = (rh[i] - r[i]) / h * cs[j]; }
                                    if step == 0 && (0..m).all(|i| aug[i][j] == 0.0) { return fail(format!("{} does not change the model at its starting guess, so the data cannot fix it: try another guess.", show(&names[j])), model.at); }
                                }
                                let d: Vec<f64> = (0..n).map(|j| (0..m).map(|i| aug[i][j] * aug[i][j]).sum::<f64>().sqrt().max(1e-12)).collect();
                                let mut rhs: Vec<f64> = r.iter().map(|v| -v).collect();
                                rhs.extend(std::iter::repeat_n(0.0, n));
                                let mut moved = false;
                                for _ in 0..30 {
                                    for j in 0..n { aug[m + j].iter_mut().for_each(|x| *x = 0.0); aug[m + j][j] = lam.sqrt() * d[j]; }
                                    let Some(dy) = crate::solve::lstsq(&aug, &rhs) else { lam *= 10.0; continue };
                                    let pn: Vec<f64> = p.iter().zip(&dy).zip(&cs).map(|((a, d), c)| a + d * c).collect();
                                    match resid(env, &pn) {
                                        Ok(rn) if rn.iter().all(|v| v.is_finite()) && ss(&rn) < ss(&r) => {
                                            let small = dy.iter().all(|d| d.abs() < 1e-10) || (ss(&r) - ss(&rn)) <= 1e-14 * ss(&r).max(1e-300);
                                            p = pn; r = rn; lam = (lam / 10.0).max(1e-12);
                                            moved = true;
                                            settled = small;
                                            break;
                                        }
                                        _ => lam *= 10.0,
                                    }
                                    if evals.get() > 3_000_000 { break; }
                                }
                                // No step helps even with heavy damping: a minimum (the gradient is as small as it gets).
                                if !moved { settled = true; }
                                if settled || evals.get() > 3_000_000 { break; }
                            }
                            if !settled { return fail("The fit did not settle from these guesses: try guesses closer to the answer.", model.at); }
                            // Each parameter in its guess's unit (h/m³ as typed, not s/m³).
                            *units_out.borrow_mut() = names.iter().map(|nm| params.iter().find(|q| canon(&q.0) == *nm).and_then(|q| q.1.as_ref()).and_then(|g| match &g.e { E::Num(_, Some(u)) => Some(u.text.clone()), E::Neg(x) => match &x.e { E::Num(_, Some(u)) => Some(u.text.clone()), _ => None }, _ => None }).unwrap_or_default()).collect();
                            Ok((p.iter().zip(&gs).map(|(v, g)| Val { v: vec![*v], ..g.clone() }).collect(), 0.0))
                        }
                    }
                })();
                let (vals, _) = match found { Ok(x) => x, Err(e) => { restore(env); return Err(e); } };
                // How well it fits: R² = 1 − Σ(y − f)²/Σ(y − ȳ)².
                for (n, v) in names.iter().zip(&vals) { env.vars.insert(n.clone(), v.clone()); }
                let mut sse = 0.0;
                for (i, y) in yv.v.iter().enumerate() {
                    env.vars.insert(canon(var), xi(i));
                    match env.eval(model) { Ok(f) => sse += (f.x() - y).powi(2), Err(e) => { restore(env); return Err(e); } }
                }
                let mean = yv.v.iter().sum::<f64>() / m as f64;
                let sst: f64 = yv.v.iter().map(|y| (y - mean).powi(2)).sum();
                match saved.last().cloned().flatten() { Some(v) => { env.vars.insert(canon(var), v); } None => { env.vars.remove(&canon(var)); } }
                let (mut texts, mut texes) = (vec![], vec![]);
                let want = units_out.into_inner();
                for (k, (n, v)) in names.iter().zip(&vals).enumerate() {
                    let w = want.get(k).filter(|u| !u.is_empty() && units::parse(u).is_ok_and(|x| units::same(&x.dim, &v.dim))).map(|u| u.as_str()).unwrap_or("");
                    let (t, tx, value, unit) = show_val(v, w, f);
                    texts.push(format!("{n} = {t}"));
                    texes.push(format!("{} = {tx}", latex::name(n)));
                    o.defs.push(VarOut { name: n.clone(), tex: latex::name(n), value, unit: unit.clone(), id: r.id });
                    if !unit.is_empty() { env.shown.insert(n.clone(), unit); }
                    env.exprs.remove(n);
                    known.push(n.clone());
                }
                let ysq: f64 = yv.v.iter().map(|y| y * y).sum();
                let r2t = if sst > 0.0 { format!("{:.4}", 1.0 - sse / sst) } else if sse <= 1e-20 * ysq.max(1e-300) { "1".into() } else { "—".into() };
                // Names of the model the fit did not change (from the sheet, or constants such as e and g) are said.
                let mut held: Vec<String> = in_model.iter().filter(|k| **k != canon(var) && !names.contains(k) && **k != "π").cloned().collect();
                held.dedup();
                held.sort();
                held.dedup();
                let held_t = if held.is_empty() { String::new() } else { format!("; {} as defined", held.iter().map(|h| show(h)).collect::<Vec<_>>().join(", ")) };
                o.result = format!("{}; R² = {r2t}{held_t}", texts.join(", "));
                o.result_tex = format!("\\Rightarrow\\; {},\\quad R^2 = {r2t}", texes.join(",\\; "));
                o.name = canon(name);
                env.exprs.remove(&canon(name));
                env.progs.remove(&canon(name));
                env.odes.remove(&canon(name));
                env.funcs.insert(canon(name), (vec![var.clone()], model.clone()));
                env.fitted.insert(canon(name), names.iter().cloned().zip(vals.iter().cloned()).collect());
                known.push(name.clone());
            }
            Stmt::Assign { name, e, .. } => {
                o.name = canon(name);
                let mut v = env.eval(e)?;
                // A study holds this input at one of its values.
                if let Some((k, h)) = env.held.clone().filter(|h| h.0 == canon(name) && !env.held_used) {
                    if !units::same(&v.dim, &h.dim) || v.abs != h.abs { return fail(format!("The study gives {} in {}, but this line makes it {}.", show(&k), dim_name(&h.dim), dim_name(&v.dim)), e.at); }
                    v = h;
                    env.held_used = true;
                }
                o.input = matches!(e.e, E::Num(..)) || matches!(&e.e, E::Neg(x) if matches!(x.e, E::Num(..))) || complex_literal(e);
                if subst && !o.input { o.subst_tex = substituted(env, e, f); }
                // An input keeps the unit it was typed in (8356 cm⁴ stays cm⁴), unless it belongs to the other unit system.
                let typed = match &e.e { E::Num(_, Some(u)) | E::Unit(_, u) => Some(u.text.clone()), E::Im(_, x) => match &x.e { E::Num(_, Some(u)) => Some(u.text.clone()), _ => None }, E::Neg(x) => match &x.e { E::Num(_, Some(u)) => Some(u.text.clone()), _ => None }, _ => None };
                match typed.filter(|t| r.unit.trim().is_empty() && (units::system(t).is_none_or(|us| us == f.us) || !units::has_ladder(&v.dim, f.us))) {
                    Some(t) => set_result(&mut o, &v, &Region { unit: t, ..r.clone() }, f),
                    None => set_result(&mut o, &v, r, f),
                }
                env.exprs.remove(&canon(name)); env.vars.insert(canon(name), v);
                known.push(name.clone());
            }
            Stmt::Func { name, params, e } => {
                o.name = canon(name);
                env.exprs.remove(&canon(name));
                env.progs.remove(&canon(name));
                env.fitted.remove(&canon(name));
                env.odes.remove(&canon(name));
                env.funcs.insert(canon(name), (params.clone(), e.clone()));
                known.push(name.clone());
            }
            Stmt::Range { name, start, next, end, .. } => {
                o.name = canon(name);
                let v = range_vals(env, start, next.as_ref(), end)?;
                set_result(&mut o, &v, r, f);
                env.exprs.remove(&canon(name)); env.vars.insert(canon(name), v);
                known.push(name.clone());
            }
            Stmt::Check { e } => {
                let E::Bin(op, a, b) = &e.e else { return fail("A check compares two values: check a <= b.", e.at) };
                if !matches!(*op, "<" | "<=" | ">" | ">=" | "==" | "!=") { return fail("A check compares two values with <, <=, >, >= or ==.", e.at); }
                let (x, y) = same_turns(env.eval(a)?.one(), env.eval(b)?.one());
                if (radians(&x) && bare_hz(&y)) || (bare_hz(&x) && radians(&y)) {
                    o.warn = "One side is in 1/s and the other an angular speed (rad/s or rpm): the 1/s is taken as rad/s. Give it in Hz if it counts cycles, or in rad/s, to say which.".into();
                }
                real(&x, "A check", a.at)?;
                real(&y, "A check", b.at)?;
                let t = bin(op, x.clone(), y.clone(), e.at, b.at)?;
                if subst { o.subst_tex = substituted(env, e, f); }
                if t.many() { return fail("A check needs single values, not vectors (use max or min).", e.at); }
                let pass = t.x() != 0.0;
                // A utilisation of absolute temperatures (in kelvin) means nothing: 30 °C against 60 °C is not 91 %.
                let ratio = match *op { _ if x.abs || y.abs => None, "<" | "<=" if y.x() != 0.0 => Some(x.x() / y.x()), ">" | ">=" if x.x() != 0.0 => Some(y.x() / x.x()), _ => None };
                // The left side reads in the check's own unit, else in the unit its name is shown in (3 %, not 0.03).
                let want = if r.unit.trim().is_empty() { match &a.e { E::Var(n) => env.shown.get(&canon(n)).cloned().unwrap_or_default(), _ => String::new() } } else { r.unit.clone() };
                let (lt, _, _, lu) = show_val(&x, &want, f);
                let (rt, _, _, _) = show_val(&y, &lu, f);
                o.check = Some(CheckOut { pass, ratio, lhs: lt, rhs: rt, op: op.to_string() });
                let sym = match *op { "<=" => "≤", ">=" => "≥", "!=" => "≠", "==" => "=", o => o };
                o.result = format!("{} ({} {sym} {})", if pass { "PASS" } else { "FAIL" }, o.check.as_ref().unwrap().lhs, o.check.as_ref().unwrap().rhs);
            }
            Stmt::Solve { lhs, rhs, var, lo, hi } => {
                o.name = canon(var);
                let (a, b) = (env.eval(lo)?, env.eval(hi)?);
                real(&a, "solve", lo.at)?;
                real(&b, "solve", hi.at)?;
                let (a, b) = same_turns(a, b);
                same_or(&a, &b, "use", hi.at)?;
                let k = canon(var);
                let saved = env.vars.get(&k).cloned();
                let mut first_err: Option<Error> = None;
                let mut evals = 0usize;
                let mut fx = |x: f64| -> f64 {
                    evals += 1;
                    env.vars.insert(k.clone(), Val { v: vec![x], ..a.clone() });
                    match env.eval(lhs).and_then(|l| { let rr = env.eval(rhs)?; real(&l, "solve", lhs.at)?; real(&rr, "solve", rhs.at)?; if l.many() || rr.many() { return fail("solve needs an equation between single values; for a vector or matrix equation use lsolve, or solve its entries together.", (lhs.at.0, rhs.at.1)); } same_or(&l, &rr, "compare", rhs.at)?; let (l, rr) = same_turns(l, rr); Ok(l.x() - rr.x()) }) {
                        Ok(v) => v,
                        Err(e) => { if first_err.is_none() { first_err = Some(e); } f64::NAN }
                    }
                };
                let root = crate::solve::root_checked(&mut fx, a.x(), b.x());
                // How closely the two sides agree at the root, against the size of the equation over the range (the sides at
                // the root and at both ends): f(x) = 0 has a right side of zero, and its left near zero at the root.
                let agree = root.as_ref().ok().and_then(|(x, _)| {
                    let mut sides = |x: f64| -> Option<(f64, f64)> {
                        env.vars.insert(k.clone(), Val { v: vec![x], ..a.clone() });
                        let (l, rr) = same_turns(env.eval(lhs).ok()?, env.eval(rhs).ok()?);
                        Some((l.x(), rr.x()))
                    };
                    let (l, rr) = sides(*x)?;
                    let s = [*x, a.x(), b.x()].iter().filter_map(|&t| sides(t)).fold(0.0f64, |m, (p, q)| if p.is_finite() && q.is_finite() { m.max(p.abs()).max(q.abs()) } else { m });
                    Some(if s > 0.0 { (l - rr).abs() / s } else { 0.0 })
                });
                match saved { Some(v) => { env.vars.insert(k.clone(), v); } None => { env.vars.remove(&k); } }
                let x = match root {
                    Ok((x, how)) => {
                        use crate::solve::Found;
                        if how == Found::Touch { o.warn = "The equation only touches zero here (a double root): a small change in the inputs can move this root or remove it.".into(); }
                        let n = format!("{evals} evaluation{}", if evals == 1 { "" } else { "s" });
                        let agree = rel_text(agree.unwrap_or(f64::NAN), "their");
                        o.status = match how {
                            Found::Exact => format!("Found exactly at a point of the scan, after {n}: the two sides agree {agree}."),
                            Found::Brent => format!("Converged: the two sides agree {agree}, after {n} (a scan of 201 points for a change of sign, then Brent's method)."),
                            Found::Touch => format!("Found where the equation touches zero: the two sides agree {agree}, after {n} (a scan of 201 points, then the least difference refined)."),
                        };
                        x
                    }
                    Err(msg) => { if let Some(e) = first_err.filter(|_| !msg.contains("pole") && !msg.contains("jumps")) { return Err(e); } let (lt, ..) = show_val(&a, "", f); let (ht, ..) = show_val(&b, "", f); return fail(match msg.split_once(": ") { Some((head, why)) => format!("{head} between {lt} and {ht}: {why}."), None => format!("{msg} between {lt} and {ht}.") }, (lo.at.0, hi.at.1)); }
                };
                let v = Val { v: vec![x], ..a.clone() };
                set_result(&mut o, &v, r, f);
                o.result_tex = format!("\\Rightarrow\\; {} = {}", latex::name(var), o.result_tex);
                env.exprs.remove(&k);
                env.vars.insert(k, v);
                known.push(var.clone());
            }
            Stmt::SolveSys { eqs, vars } => {
                let n = vars.len();
                if eqs.len() != n { return fail(format!("{} equation{} for {} unknown{}: give as many equations as unknowns.", eqs.len(), if eqs.len() == 1 { "" } else { "s" }, n, if n == 1 { "" } else { "s" }), (eqs[0].0.at.0, vars[n - 1].1.at.1)); }
                if n > 20 { return fail("At most 20 equations can be solved together.", vars[20].1.at); }
                // The guesses give each unknown its starting value and its unit.
                let mut g = vec![];
                for (_, e) in vars { let v = env.eval(e)?.one(); real(&v, "A starting guess", e.at)?; if v.many() { return fail("A starting guess is one value.", e.at); } g.push(v); }
                let keys: Vec<String> = vars.iter().map(|v| canon(&v.0)).collect();
                let saved: Vec<Option<Val>> = keys.iter().map(|k| env.vars.get(k).cloned()).collect();
                let restore = |env: &mut Env| for (k, s) in keys.iter().zip(&saved) { match s { Some(v) => { env.vars.insert(k.clone(), v.clone()); } None => { env.vars.remove(k); } } };
                // Each equation as left − right. It is measured against the size of its terms (the larger side, or
                // how strongly it moves with the unknowns), so equations in different units weigh alike and an
                // equation of small quantities is not held to one SI unit.
                let residual = |env: &mut Env, x: &[f64]| -> R<(Vec<f64>, Vec<f64>)> {
                    for (i, k) in keys.iter().enumerate() { env.vars.insert(k.clone(), Val { v: vec![x[i]], ..g[i].clone() }); }
                    let (mut d, mut size) = (vec![0.0; n], vec![0.0; n]);
                    for (i, (a, b)) in eqs.iter().enumerate() {
                        let (l, rr) = (env.eval(a)?, env.eval(b)?);
                        real(&l, "solve", a.at)?;
                        real(&rr, "solve", b.at)?;
                        if l.many() || rr.many() { return fail("Each equation is between single values.", (a.at.0, b.at.1)); }
                        same_or(&l, &rr, "compare", (a.at.0, b.at.1))?;
                        let (l, rr) = same_turns(l, rr);
                        d[i] = l.x() - rr.x();
                        size[i] = l.x().abs().max(rr.x().abs());
                    }
                    Ok((d, size))
                };
                let nf = || Error { msg: "No solution found from these guesses: try others closer to the answer.".into(), at: (eqs[0].0.at.0, vars[n - 1].1.at.1) };
                let rel = |d: &[f64], size: &[f64], term: &[f64]| d.iter().enumerate().fold(0.0f64, |m, (i, v)| {
                    let s = size[i].max(term[i]);
                    m.max(if s > 0.0 && s.is_finite() { v.abs() / s } else { v.abs() })
                });
                let mut x: Vec<f64> = g.iter().map(|v| v.x()).collect();
                let (mut steps, mut last) = (0usize, f64::NAN);
                let res: R<Vec<f64>> = (|| {
                    let (mut d, mut size) = residual(env, &x)?;
                    let mut term = vec![0.0; n];
                    for step in 0..200 {
                        steps = step;
                        // The Jacobian by forward differences, each unknown relative to its size (so MPa beside mm²
                        // or a strain stays well conditioned); a step of √ε, larger if that moves nothing.
                        let cs: Vec<f64> = (0..n).map(|j| if x[j] != 0.0 { x[j].abs() } else if g[j].x() != 0.0 { g[j].x().abs() } else { 1.0 }).collect();
                        let mut jac = vec![vec![0.0; n]; n];
                        for j in 0..n {
                            for h in [1.5e-8, 1e-5, 1e-2].map(|e| e * cs[j]) {
                                let mut xh = x.clone();
                                xh[j] += h;
                                let (dh, _) = residual(env, &xh)?;
                                for i in 0..n { jac[i][j] = (dh[i] - d[i]) / h * cs[j]; }
                                if (0..n).any(|i| jac[i][j] != 0.0) { break; }
                            }
                        }
                        for i in 0..n { term[i] = jac[i].iter().map(|v| v.abs()).sum(); }
                        let m = rel(&d, &size, &term);
                        last = m;
                        if m < 1e-12 { return Ok(x.clone()); }
                        // Each row divided by its size, then a Newton step, halved until it does better.
                        let s: Vec<f64> = (0..n).map(|i| { let s = size[i].max(term[i]); if s > 0.0 && s.is_finite() { s } else { 1.0 } }).collect();
                        let a = jac.iter().zip(&s).map(|(r, s)| r.iter().map(|v| v / s).collect()).collect();
                        // Singular at the guess: the equations do not fix the unknowns. Later on the way: no solution there.
                        let Some(dy) = crate::solve::linear(a, d.iter().zip(&s).map(|(v, s)| -v / s).collect()) else {
                            return Err(if step == 0 { Error { msg: "The equations do not fix every unknown here (they are not independent at this point): check that each unknown appears, or try other guesses.".into(), at: (eqs[0].0.at.0, eqs[n - 1].1.at.1) } } else { nf() });
                        };
                        let mut lam = 1.0;
                        loop {
                            let xn: Vec<f64> = x.iter().zip(dy.iter().zip(&cs)).map(|(a, (d, c))| a + lam * d * c).collect();
                            match residual(env, &xn) {
                                Ok((dn, sn)) if dn.iter().all(|v| v.is_finite()) && (rel(&dn, &sn, &term) < m || lam < 1e-4) => {
                                    let small = dy.iter().all(|v| (lam * v).abs() <= 1e-14);
                                    (x, d, size) = (xn, dn, sn);
                                    last = rel(&d, &size, &term);
                                    if small && last < 1e-9 { steps += 1; return Ok(x.clone()); }
                                    break;
                                }
                                _ if lam < 1e-4 => return Err(nf()),
                                _ => lam /= 2.0,
                            }
                        }
                    }
                    steps = 200;
                    last = rel(&d, &size, &term);
                    if last < 1e-9 { Ok(x.clone()) } else { Err(nf()) }
                })();
                let x = match res { Ok(x) => x, Err(e) => { restore(env); return Err(e); } };
                let (mut texts, mut texes) = (vec![], vec![]);
                for (i, (name, _)) in vars.iter().enumerate() {
                    let v = Val { v: vec![x[i]], ..g[i].clone() };
                    let (t, tx, value, unit) = show_val(&v, "", f);
                    texts.push(format!("{} = {t}", canon(name)));
                    texes.push(format!("{} = {tx}", latex::name(name)));
                    o.defs.push(VarOut { name: keys[i].clone(), tex: latex::name(name), value, unit: unit.clone(), id: r.id });
                    if !unit.is_empty() { env.shown.insert(keys[i].clone(), unit); }
                    env.exprs.remove(&keys[i]);
                    env.vars.insert(keys[i].clone(), v);
                    known.push(name.clone());
                }
                o.name = keys[0].clone();
                o.result = texts.join(", ");
                o.result_tex = format!("\\Rightarrow\\; {}", texes.join(",\\; "));
                o.status = if steps == 0 { format!("The guesses already meet every equation {}.", rel_text(last, "its")) } else { format!("Converged after {steps} Newton step{} from the guesses: each equation is met {}. Other guesses may lead to another solution.", if steps == 1 { "" } else { "s" }, rel_text(last, "its")) };
            }
            Stmt::Optimize { max, f: obj, vars, range, cons } => {
                let (sgn, word) = if *max { (-1.0, "max") } else { (1.0, "min") };
                // The objective is one real value, in the same unit wherever it is worked out.
                let one = |v: &Val, at: Span| -> R<()> { real(v, "The value to make least or greatest", at)?; if v.many() { return fail("The value to make least or greatest is one value, not a vector: pick an entry, or use max or sum of it.", at); } Ok(()) };
                let (keys, guess, lohi): (Vec<String>, Vec<Val>, Option<(Val, Val)>) = if let Some((var, lo, hi)) = range {
                    let (a, b) = (env.eval(lo)?, env.eval(hi)?);
                    real(&a, "A range", lo.at)?;
                    real(&b, "A range", hi.at)?;
                    let (a, b) = same_turns(a, b);
                same_or(&a, &b, "use", hi.at)?;
                    if a.many() || b.many() { return fail("A range is between two single values.", (lo.at.0, hi.at.1)); }
                    if !(b.x() - a.x()).is_finite() || a.x() == b.x() { return fail("The range must be two different finite values.", (lo.at.0, hi.at.1)); }
                    (vec![canon(var)], vec![a.clone()], Some((a, b)))
                } else {
                    if vars.len() > 20 { return fail("At most 20 variables can be varied together.", vars[20].1.at); }
                    let mut g = vec![];
                    for (_, e) in vars {
                        let v = env.eval(e)?.one();
                        real(&v, "A starting guess", e.at)?;
                        if v.many() { return fail("A starting guess is one value.", e.at); }
                        if !v.x().is_finite() { return fail("A starting guess is a finite value.", e.at); }
                        g.push(v);
                    }
                    (vars.iter().map(|v| canon(&v.0)).collect(), g, None)
                };
                let names: Vec<&String> = vars.iter().map(|v| &v.0).chain(range.iter().map(|r| &r.0)).collect();
                let saved: Vec<Option<Val>> = keys.iter().map(|k| env.vars.get(k).cloned()).collect();
                let restore = |env: &mut Env| for (k, s) in keys.iter().zip(&saved) { match s { Some(v) => { env.vars.insert(k.clone(), v.clone()); } None => { env.vars.remove(k); } } };
                let put = |env: &mut Env, x: &[f64]| for (i, k) in keys.iter().enumerate() { env.vars.insert(k.clone(), Val { v: vec![x[i]], ..guess[i].clone() }); };
                let at_all = (obj.at.0, cons.last().map(|c| c.2.at.1).or(range.as_ref().map(|r| r.2.at.1)).or(vars.last().map(|v| v.1.at.1)).unwrap_or(obj.at.1));
                let mut first_err: Option<Error> = None;
                // Each constraint's size at the guesses (for its scale and for naming the limits that hold).
                let mut size: Vec<f64> = vec![];
                // At most 100 000 evaluations, with the integrals inside sharing one budget.
                let (mut calls, mut over) = (0u32, false);
                let (res, spent) = crate::calculus::shared(|| -> R<Vec<f64>> {
                    if let Some((a, b)) = &lohi {
                        let mut fx = |x: f64| -> Option<f64> {
                            put(env, &[x]);
                            match env.eval(obj).and_then(|v| { one(&v, obj.at)?; Ok(v) }) { Ok(v) => Some(sgn * v.x()), Err(e) => { if first_err.is_none() { first_err = Some(e); } None } }
                        };
                        return match crate::optim::min_range(&mut fx, a.x().min(b.x()), a.x().max(b.x())) {
                            Ok(x) => Ok(vec![x]),
                            Err(crate::optim::Fail::Pole(x)) => fail(format!("There is no {}: the value {} without limit near {} = {}.", if *max { "greatest value" } else { "least value" }, if *max { "grows" } else { "falls" }, canon(&keys[0]), show_val(&Val { v: vec![x], ..a.clone() }, "", f).0), obj.at),
                            Err(_) => Err(first_err.take().unwrap_or_else(|| Error { msg: "The value cannot be worked out anywhere in the range.".into(), at: obj.at })),
                        };
                    }
                    // At the guesses, every part is worked out strictly, so a mismatch of units is reported as such.
                    let x0: Vec<f64> = guess.iter().map(|g| g.x()).collect();
                    put(env, &x0);
                    let f0 = env.eval(obj)?;
                    one(&f0, obj.at)?;
                    for (l, op, r) in cons {
                        let (a, b) = (env.eval(l)?, env.eval(r)?);
                        for (v, e) in [(&a, l), (&b, r)] { real(v, "A constraint", e.at)?; if v.many() { return fail("Each side of a constraint is one value: write one constraint per entry.", e.at); } }
                        same_or(&a, &b, "compare", (l.at.0, r.at.1))?;
                        if gauge(&a) != gauge(&b) { return fail("Compare a gauge pressure with a gauge pressure (such as 10 barg), or convert it first with to_abs(p, p_atm).", (l.at.0, r.at.1)); }
                        if a.abs != b.abs && *op != "=" && *op != "==" { return fail("Compare a temperature with a temperature (both in °C, or both differences).", (l.at.0, r.at.1)); }
                    }
                    // Each variable over the size of its guess; a guess of zero over its unit (0 MPa: 1 MPa), else 1 in SI.
                    let mut cs: Vec<f64> = x0.iter().zip(vars).map(|(x, (_, e))| if *x != 0.0 { x.abs() } else {
                        match &e.e { E::Num(_, Some(u)) if u.factor > 0.0 && u.factor.is_finite() => u.factor, _ => 1.0 }
                    }).collect();
                    // Each constraint is left − right (≤ 0, or = 0) over its size at the guesses: the larger side, or how
                    // much it moves when the variables move by their scales (x − y <= 0 m from x = y), else 1 in SI.
                    let side = |env: &mut Env, x: &[f64], i: usize| -> Option<(f64, f64)> {
                        put(env, x);
                        let (l, _, r) = &cons[i];
                        let (a, b) = (env.eval(l).ok()?, env.eval(r).ok()?);
                        if a.cx() || b.cx() || a.many() || b.many() { return None; }
                        Some((a.x(), b.x()))
                    };
                    for i in 0..cons.len() {
                        let (a, b) = side(env, &x0, i).unwrap_or((0.0, 0.0));
                        let mut s = a.abs().max(b.abs());
                        for j in 0..x0.len() {
                            let mut xh = x0.clone();
                            xh[j] += 0.01 * cs[j];
                            if let Some((ah, bh)) = side(env, &xh, i) { let m = ((ah - bh) - (a - b)).abs() / 0.01; if m.is_finite() { s = s.max(m); } }
                        }
                        size.push(if s > 0.0 && s.is_finite() { s } else { 1.0 });
                    }
                    let eq: Vec<bool> = cons.iter().map(|c| matches!(c.1, "=" | "==")).collect();
                    let ge: Vec<bool> = cons.iter().map(|c| matches!(c.1, ">=" | ">")).collect();
                    let strict: Vec<bool> = cons.iter().map(|c| matches!(c.1, "<" | ">")).collect();
                    let (mut x, cs0) = (x0.clone(), cs.clone());
                    for pass in 0..3 {
                        let found = {
                            // An inequality is kept a billionth of its sides (and 1e-13 of its size) inside, so a check
                            // of it at the optimum passes.
                            let mut prob = |z: &[f64]| -> Option<(f64, Vec<f64>)> {
                                calls += 1;
                                if calls > 100_000 { over = true; return None; }
                                let x: Vec<f64> = z.iter().zip(&cs).map(|(z, c)| z * c).collect();
                                put(env, &x);
                                let r: R<(f64, Vec<f64>)> = (|| {
                                    let v = env.eval(obj)?;
                                    one(&v, obj.at)?;
                                    let mut c = vec![];
                                    for (i, (l, _, r)) in cons.iter().enumerate() {
                                        let (a, b) = (env.eval(l)?, env.eval(r)?);
                                        if a.cx() || b.cx() || a.many() || b.many() { return fail("A constraint has no real value here.", (l.at.0, r.at.1)); }
                                        let margin = if eq[i] { 0.0 } else { 1e-9 * a.x().abs().max(b.x().abs()) + 1e-13 * size[i] };
                                        c.push((if ge[i] { b.x() - a.x() } else { a.x() - b.x() } + margin) / size[i]);
                                    }
                                    Ok((sgn * v.x(), c))
                                })();
                                match r { Ok(v) => Some(v), Err(e) => { if first_err.is_none() { first_err = Some(e); } None } }
                            };
                            let z0: Vec<f64> = x.iter().zip(&cs).map(|(x, c)| x / c).collect();
                            crate::optim::min_from(&mut prob, &z0, &eq)
                        };
                        match found {
                            Ok(z) => x = z.iter().zip(&cs).map(|(z, c)| z * c).collect(),
                            Err(crate::optim::Fail::Unbounded) => return fail(format!("There is no {}: the value {} without limit. Add constraints that bound the variables, such as x >= 0 m or x <= 2 m.", if *max { "greatest value" } else { "least value" }, if *max { "grows" } else { "falls" }), at_all),
                            Err(crate::optim::Fail::Infeasible(v)) => return fail(format!("The constraints cannot all be met near these guesses (the nearest point found misses one by {} % of its size): check that they agree, or try other guesses.", if v < 0.1 { format!("{:.1e}", v * 100.0) } else { format!("{:.1}", v * 100.0) }), at_all),
                            Err(crate::optim::Fail::Unsettled) => return fail("The search does not settle: the constraints may leave almost no room (meeting at a single point), or the value may have no least value near these guesses. Check the constraints, or try other guesses.", at_all),
                            Err(_) => return Err(first_err.take().unwrap_or_else(|| Error { msg: "The value cannot be worked out at these guesses.".into(), at: obj.at })),
                        }
                        // Far from the scales it started from (a guess of zero, or of the wrong size): again, scaled by the
                        // answer, for its full accuracy.
                        let off = x.iter().zip(&cs).any(|(x, c)| { let q = x.abs() / c; q > 30.0 || (q > 1e-10 && q < 0.03) });
                        if !off || pass == 2 { break; }
                        cs = x.iter().zip(&cs).map(|(x, c)| if x.abs() > 1e-10 * c { x.abs() } else { *c }).collect();
                    }
                    // A variable within a millionth of its scale of zero is 0 (a bound at zero, y >= 0 m, is met exactly),
                    // where zero meets every constraint and the value is no worse.
                    let near: Vec<usize> = (0..x.len()).filter(|&j| x[j] != 0.0 && x[j].abs() <= 1e-6 * cs0[j]).collect();
                    if !near.is_empty() {
                        let mut y = x.clone();
                        for &j in &near { y[j] = 0.0; }
                        let mut raw = |x: &[f64]| -> Option<(f64, bool)> {
                            put(env, x);
                            let v = env.eval(obj).ok()?;
                            let mut ok = true;
                            for i in 0..cons.len() {
                                let (a, b) = side(env, x, i)?;
                                let d = if ge[i] { b - a } else { a - b };
                                ok &= if eq[i] { d.abs() <= 1e-12 * size[i] } else if strict[i] { d < 0.0 } else { d <= 0.0 };
                            }
                            Some((sgn * v.x(), ok && v.x().is_finite()))
                        };
                        // From a point that misses a constraint by round-off, zero may cost that round-off.
                        if let (Some((fx, okx)), Some((fy, true))) = (raw(&x), raw(&y)) {
                            if fy <= fx + if okx { 1e-14 } else { 1e-9 } * fx.abs().max(f0.x().abs()).max(1e-300) { x = y; }
                        }
                    }
                    Ok(x)
                });
                let res = if over || spent { fail(format!("{}: this is too much work (more than 100 000 evaluations, or two million inside its integrals): try guesses closer to the answer, or fewer variables.", if *max { "maximize" } else { "minimize" }), at_all) } else { res };
                let x = match res { Ok(x) => x, Err(e) => { restore(env); return Err(e); } };
                put(env, &x);
                let best = match env.eval(obj) { Ok(v) => v, Err(e) => { restore(env); return Err(e); } };
                // Which inequality constraints hold the optimum (their sides equal to a millionth of their size).
                let mut limits = vec![];
                for (i, (l, op, r)) in cons.iter().enumerate().filter(|c| !matches!(c.1 .1, "=" | "==")) {
                    if let (Ok(a), Ok(b)) = (env.eval(l), env.eval(r)) {
                        if (a.x() - b.x()).abs() <= 1e-6 * a.x().abs().max(b.x().abs()).max(size.get(i).copied().unwrap_or(0.0)).max(1e-300) {
                            let sym = match *op { "<=" | "<" => "\\le", _ => "\\ge" };
                            limits.push((code.chars().skip(l.at.0).take(r.at.1.saturating_sub(l.at.0)).collect::<String>(), format!("{} {sym} {}", latex::node(l), latex::node(r))));
                        }
                    }
                }
                let (mut texts, mut texes) = (vec![], vec![]);
                for (i, name) in names.iter().enumerate() {
                    let v = Val { v: vec![x[i]], ..guess[i].clone() };
                    let (t, tx, value, unit) = show_val(&v, "", f);
                    texts.push(format!("{} = {t}", canon(name)));
                    texes.push(format!("{} = {tx}", latex::name(name)));
                    o.defs.push(VarOut { name: keys[i].clone(), tex: latex::name(name), value, unit: unit.clone(), id: r.id });
                    if !unit.is_empty() { env.shown.insert(keys[i].clone(), unit); }
                    env.exprs.remove(&keys[i]);
                    env.vars.insert(keys[i].clone(), v);
                    known.push(name.to_string());
                }
                let (bt, btx, _, _) = show_val(&best, &r.unit, f);
                o.name = keys[0].clone();
                o.result = format!("{}; {word} = {bt}{}", texts.join(", "), if limits.is_empty() { String::new() } else { format!(", limited by {}", limits.iter().map(|l| l.0.trim().to_string()).collect::<Vec<_>>().join(" and ")) });
                o.result_tex = format!("\\Rightarrow\\; {};\\quad \\{word} = {btx}{}", texes.join(",\\; "), if limits.is_empty() { String::new() } else { format!("\\quad \\text{{limited by }} {}", limits.iter().map(|l| l.1.clone()).collect::<Vec<_>>().join(",\\; ")) });
                // How it ended: over a whole range, or a local optimum near the guesses with its constraints met to so much.
                let word2 = if *max { "greatest" } else { "least" };
                o.status = if lohi.is_some() {
                    format!("The {word2} value over the whole range: a scan of 201 points, then Brent's method. A {} narrower than a 200th of the range could be missed.", if *max { "peak" } else { "dip" })
                } else {
                    let mut worst = 0.0f64;
                    for (i, (l, op, rr)) in cons.iter().enumerate() {
                        if let (Ok(a), Ok(b)) = (env.eval(l), env.eval(rr)) {
                            let d = match *op { "<=" | "<" => a.x() - b.x(), ">=" | ">" => b.x() - a.x(), _ => (a.x() - b.x()).abs() };
                            worst = worst.max(d.max(0.0) / size.get(i).copied().filter(|s| *s > 0.0).unwrap_or_else(|| a.x().abs().max(b.x().abs()).max(1e-300)));
                        }
                    }
                    if cons.is_empty() { format!("A local {word2} value near the guesses (quasi-Newton steps). Other guesses may find a better one.") }
                    else { format!("A local {word2} value near the guesses (augmented Lagrangian with quasi-Newton steps): every constraint is met{}. Other guesses may find a better one.", if worst > 0.0 { format!(" {}", rel_text(worst, "its")) } else { String::new() }) }
                };
                // At an end of the range: the value still falls (or grows) beyond it.
                if let Some((a, b)) = &lohi {
                    if x[0] == a.x() || x[0] == b.x() {
                        o.warn = format!("The {} value is at the end of the range ({} = {}): it may go on {} beyond it, so widen the range if {} may go further.", if *max { "greatest" } else { "least" }, canon(names[0]), show_val(&Val { v: vec![x[0]], ..a.clone() }, "", f).0, if *max { "growing" } else { "falling" }, canon(names[0]));
                    }
                }
            }
            Stmt::Study { outs, var, lo, next, hi } => {
                let k = canon(var);
                let Some(sheet) = env.sheet.clone() else { return fail("A study is not worked out inside another study's lines.", (0, code.chars().count())) };
                let Some(cur) = env.vars.get(&k).cloned() else { return fail(format!("{} is not defined above: a study varies an input set on a line above it, such as {var} = 120 m^3/h.", show(&k)), lo.at) };
                if cur.many() || cur.logic { return fail(format!("{} is a list or a condition: a study varies a single input, such as {var} = 120 m^3/h.", show(&k)), lo.at); }
                let span = (lo.at.0, hi.as_ref().or(next.as_ref()).unwrap_or(lo).at.1);
                let vals = match (next, hi) {
                    (Some(_), Some(h)) => range_vals(env, lo, next.as_ref(), h)?,
                    (None, Some(h)) => {
                        let (a, b) = (env.eval(lo)?, env.eval(h)?);
                        real(&a, "A study's range", lo.at)?;
                        real(&b, "A study's range", h.at)?;
                        if a.many() || b.many() { return fail("A study's range goes between single values.", span); }
                        let (a, b) = same_turns(a, b);
                        same_or(&a, &b, "use", h.at)?;
                        Val { abs: a.abs, ..Val::vector((0..11).map(|i| a.x() + (b.x() - a.x()) * i as f64 / 10.0).collect(), a.dim) }
                    }
                    _ => env.eval(lo)?,
                };
                real(&vals, "A study's values", span)?;
                if vals.mat() { return fail("A study's values are a list, such as [50, 100, 150] m^3/h.", span); }
                if vals.v.len() > 101 { return fail("A study takes at most 101 values.", span); }
                if !units::same(&vals.dim, &cur.dim) || vals.abs != cur.abs { return fail(format!("{} is in {}; these values are {}.", show(&k), dim_name(&cur.dim), dim_name(&vals.dim)), span); }
                let held = |x: f64| Val { v: vec![x], dim: vals.dim, abs: vals.abs, w: cur.w, ..Default::default() };
                let mut rows: Vec<(Vec<R<Val>>, Option<String>)> = vec![];
                for x in &vals.v {
                    let (res, late, used, failed) = rework(&sheet, env.at, f, (k.clone(), held(*x)), env, outs);
                    if late != 0 { env.late = late; return fail("Time up.", span); }
                    if !used { return fail(format!("{} is not set by a line {var} = … above (it comes from a table, a program or a solve): a study varies an input written that way.", show(&k)), lo.at); }
                    rows.push((res, failed));
                }
                // A column per value: the input in the unit it is shown in, each result in its own (from its first value).
                let text = |e: &Node| code.chars().skip(e.at.0).take(e.at.1 - e.at.0).collect::<String>().trim().to_string();
                // A condition shows as true or false; a number in the column's unit.
                let column = |name: String, tex: String, want: String, cells: Vec<Option<Val>>| {
                    let unit = cells.iter().flatten().next().map(|v| show_val(v, &want, f).3).unwrap_or_default();
                    // The values at full precision in the column's unit, for spreadsheet files.
                    let nums = cells.iter().map(|c| c.as_ref().filter(|v| !v.logic && !v.cx()).map(|v| { let (k, off, _) = units::display(v.x(), &shown_dim(v), v.abs, &unit, f.us); (v.x() - off) / k }).unwrap_or(f64::NAN)).collect();
                    ColOut { name, tex, unit: unit.clone(), cells: cells.iter().map(|c| c.as_ref().map(|v| if v.logic { show_val(v, "", f).0 } else { show_val(v, &unit, f).2 }).unwrap_or_else(|| "—".into())).collect(), nums, ..Default::default() }
                };
                let mut cols = vec![column(var.clone(), latex::name(var), env.shown.get(&k).cloned().unwrap_or_default(), vals.v.iter().map(|x| Some(held(*x))).collect())];
                let mut first_err: Option<String> = None;
                for (j, e) in outs.iter().enumerate() {
                    let want = match &e.e { E::Var(n) => env.shown.get(&canon(n)).cloned().unwrap_or_default(), _ => String::new() };
                    let at = |i: usize| show_val(&held(vals.v[i]), &cols[0].unit, f).0;
                    let mut first: Option<(Dim, bool, bool)> = None;
                    let cells = rows.iter().enumerate().map(|(i, (r, failed))| match &r[j] {
                        Ok(v) if !v.many() && !v.mat() => {
                            // One column, one kind of quantity: a value in other units (a result that changes its unit with
                            // the input) is left out and said.
                            let kind = (v.dim, v.abs, v.logic);
                            if *first.get_or_insert(kind) == kind { Some(v.clone().one()) } else { first_err.get_or_insert_with(|| format!("At {} = {}: {} is in {}, not {} as above.", show(&k), at(i), text(e), dim_name(&v.dim), dim_name(&first.unwrap().0))); None }
                        }
                        Ok(_) => { first_err.get_or_insert_with(|| format!("{} is not a single value.", text(e))); None }
                        Err(er) => { first_err.get_or_insert_with(|| format!("At {} = {}: {}", show(&k), at(i), failed.as_ref().filter(|_| er.msg.contains("not defined")).unwrap_or(&er.msg))); None }
                    }).collect();
                    cols.push(column(text(e), latex::node(e), want, cells));
                }
                if let Some(m) = first_err { o.warn = m; }
                o.table = Some(TableOut { rows: vals.v.len(), cols, source: String::new() });
            }
            Stmt::Contour { z, x, y } => {
                // A grid of 41 × 41 points: fine enough for smooth lines, quick enough to redraw on every edit.
                let n = 41;
                let mut axes = vec![];
                for (v, lo, hi) in [x, y] {
                    let (a, b) = (env.eval(lo)?, env.eval(hi)?);
                    real(&a, "A contour range", lo.at)?;
                    real(&b, "A contour range", hi.at)?;
                    if a.many() || b.many() { return fail("A contour range goes between single values.", (lo.at.0, hi.at.1)); }
                    let (a, b) = same_turns(a, b);
                same_or(&a, &b, "use", hi.at)?;
                    if !(b.x() - a.x()).is_finite() || a.x() == b.x() { return fail("Each contour range must be two different finite values.", (lo.at.0, hi.at.1)); }
                    axes.push((canon(v), a, b));
                }
                if axes[0].0 == axes[1].0 { return fail(format!("A contour varies two different inputs: {} is both.", show(&axes[0].0)), y.1.at); }
                let grid = |a: &Val, b: &Val| (0..n).map(|i| a.x() + (b.x() - a.x()) * i as f64 / (n - 1) as f64).collect::<Vec<f64>>();
                let (gx, gy) = (grid(&axes[0].1, &axes[0].2), grid(&axes[1].1, &axes[1].2));
                let saved: Vec<Option<Val>> = axes.iter().map(|a| env.vars.get(&a.0).cloned()).collect();
                let (mut zs, mut zdim, mut res, mut first_err) = (Vec::with_capacity(n * n), None::<(Dim, bool)>, Ok(()), None);
                'grid: for yv in &gy {
                    for xv in &gx {
                        env.vars.insert(axes[0].0.clone(), Val { v: vec![*xv], ..axes[0].1.clone() });
                        env.vars.insert(axes[1].0.clone(), Val { v: vec![*yv], ..axes[1].1.clone() });
                        match env.eval(z) {
                            Ok(v) if v.cx() => { res = fail("A contour shows real values: contour abs(z) or arg(z).", z.at); break 'grid; }
                            Ok(v) if v.many() || v.mat() => { res = fail("A contour shows a single value at each point.", z.at); break 'grid; }
                            Ok(v) => {
                                if let Some((d, _)) = &zdim { if !units::same(d, &v.dim) { res = fail("The value changes its units across the grid.", z.at); break 'grid; } } else { zdim = Some((shown_dim(&v), v.abs)); }
                                zs.push(v.x());
                            }
                            Err(e) => { first_err.get_or_insert(e); zs.push(f64::NAN); }
                        }
                        if env.late != 0 { break 'grid; }
                    }
                }
                for (a, v) in axes.iter().zip(saved) { match v { Some(v) => { env.vars.insert(a.0.clone(), v); } None => { env.vars.remove(&a.0); } } }
                res?;
                if env.late != 0 { return fail("Time up.", z.at); }
                let Some((d, abs)) = zdim else { return match first_err { Some(e) => Err(e), None => fail("The value has no points in the ranges.", z.at) } };
                // Each axis in the unit its range was given in; the value in its own unit.
                let mut c = ContourOut { zlabel: latex::plain(z), ..Default::default() };
                let shown = |a: &Val, g: &[f64]| { let (_, _, _, u) = show_val(a, "", f); let (k, off, _) = units::display(a.x(), &shown_dim(a), a.abs, &u, f.us); (g.iter().map(|x| (x - off) / k).collect::<Vec<f64>>(), u) };
                (c.xs, c.xunit) = shown(&axes[0].1, &gx);
                (c.ys, c.yunit) = shown(&axes[1].1, &gy);
                (c.xlabel, c.ylabel) = (show(&x.0), show(&y.0));
                let big = zs.iter().copied().filter(|v| v.is_finite()).fold(0.0f64, |m, v| m.max(v.abs()));
                let (zk, zo, zl) = units::display(big, &d, abs, &r.unit, f.us);
                c.z = zs.iter().map(|v| (v - zo) / zk).collect();
                c.zunit = zl;
                // The least and greatest values, where they are.
                let fin = || c.z.iter().enumerate().filter(|(_, v)| v.is_finite());
                let (lo, hi) = (fin().min_by(|a, b| a.1.total_cmp(b.1)).unwrap(), fin().max_by(|a, b| a.1.total_cmp(b.1)).unwrap());
                let vu = |v: f64, u: &str| { let t = fmt_val(v, f).0; if u.is_empty() { t } else { format!("{t} {u}") } };
                let at = |(i, v): (usize, &f64)| format!("{} at {} = {}, {} = {}", vu(*v, &c.zunit), c.xlabel, vu(c.xs[i % n], &c.xunit), c.ylabel, vu(c.ys[i / n], &c.yunit));
                c.caption = format!("Least {}; greatest {}.", at(lo), at(hi));
                c.levels = crate::contour::levels(*lo.1, *hi.1, 10);
                c.lines = c.levels.iter().map(|l| crate::contour::lines(&c.xs, &c.ys, &c.z, *l)).collect();
                let gaps = c.z.iter().filter(|v| !v.is_finite()).count();
                if gaps > 0 { o.warn = format!("The value cannot be worked out at {gaps} of the {} points{}; those are left blank.", n * n, first_err.map(|e| format!(" ({})", e.msg.trim_end_matches('.'))).unwrap_or_default()); }
                o.contour = Some(c);
            }
            Stmt::Plot { ys, var, lo, hi, log } => {
                let (a, b) = (env.eval(lo)?, env.eval(hi)?);
                real(&a, "A plot range", lo.at)?;
                real(&b, "A plot range", hi.at)?;
                let (a, b) = same_turns(a, b);
                same_or(&a, &b, "use", hi.at)?;
                if !(b.x() - a.x()).is_finite() || a.x() == b.x() { return fail("The plot range must be two different finite values.", (lo.at.0, hi.at.1)); }
                let k = canon(var);
                let saved = env.vars.get(&k).cloned();
                let n = 121;
                if *log && (a.x() <= 0.0 || b.x() <= 0.0 || a.abs) { return fail("A log scale needs a range above zero, such as 10 Hz .. 100 kHz.", (lo.at.0, hi.at.1)); }
                // A log scale spaces the points evenly in decades: as many per decade over 10 Hz .. 100 kHz as 0 .. 10 gets on a line.
                let xs: Vec<f64> = (0..n).map(|i| { let t = i as f64 / (n - 1) as f64; if *log { a.x() * (b.x() / a.x()).powf(t) } else { a.x() + (b.x() - a.x()) * t } }).collect();
                let mut p = PlotOut { logx: *log, ..Default::default() };
                let (_, _, _, xu) = show_val(&a, "", f);
                let (xk, xo, _) = units::display(a.x(), &shown_dim(&a), a.abs, &xu, f.us);
                p.xs = xs.iter().map(|x| (x - xo) / xk).collect();
                p.xlabel = show(var);
                p.xunit = xu;
                let mut ydim: Option<(Dim, bool)> = None;
                let mut res = Ok(());
                // Each curve's angle tag as shown, so f (cycles) and ω (radians) on one plot share the axis' reading.
                let mut tags: Vec<i8> = vec![];
                for y in ys {
                    // Measured points: two vectors drawn as markers, the x values in the plot's own unit.
                    if let E::Call(fname, args) = &y.e {
                        if fname == "points" {
                            if args.len() != 2 { res = fail("points takes two vectors: points(Q_d, H_d).", y.at); break; }
                            let (px, py) = match (env.eval(&args[0]), env.eval(&args[1])) { (Ok(a), Ok(b)) => (a, b), (Err(e), _) | (_, Err(e)) => { res = Err(e); break; } };
                            if px.cx() || py.cx() || px.mat() || py.mat() || px.v.len() != py.v.len() { res = fail("points takes two real vectors of the same length.", y.at); break; }
                            if !units::same(&px.dim, &a.dim) { res = fail(format!("The points' x values are {}, the plot's x is {}.", dim_name(&px.dim), dim_name(&a.dim)), args[0].at); break; }
                            if let Some((d, _)) = &ydim { if !units::same(d, &py.dim) { res = fail("Every curve on a plot must have the same units.", y.at); break; } } else { ydim = Some((shown_dim(&py), py.abs)); }
                            p.series.push(Series { label: latex::plain(&args[1]), ys: py.v.clone(), xs: px.v.iter().map(|x| (x - xo) / xk).collect(), points: true });
                            tags.push(shown_dim(&py)[7]);
                            continue;
                        }
                    }
                    let mut vals = vec![];
                    let mut tag = 0;
                    for x in &xs {
                        env.vars.insert(k.clone(), Val { v: vec![*x], ..a.clone() });
                        match env.eval(y) {
                            Ok(v) if v.cx() => { res = fail("A plot shows real values: plot abs(z), db(z) or arg(z) (a Bode plot: add log after the range).", y.at); break; }
                            Ok(v) => {
                                if let Some((d, _)) = &ydim { if !units::same(d, &v.dim) { res = fail("Every curve on a plot must have the same units.", y.at); break; } } else { ydim = Some((shown_dim(&v), v.abs)); }
                                tag = shown_dim(&v)[7];
                                vals.push(if v.many() { f64::NAN } else { v.x() });
                            }
                            Err(_) => vals.push(f64::NAN),
                        }
                    }
                    if vals.iter().all(|v| v.is_nan()) { res = env.eval(y).map(|_| ()); if res.is_ok() { res = fail("This curve has no values in the range.", y.at); } }
                    p.series.push(Series { label: latex::plain(y), ys: vals, ..Default::default() });
                    tags.push(tag);
                    if res.is_err() { break; }
                }
                match saved { Some(v) => { env.vars.insert(k, v); } None => { env.vars.remove(&k); } }
                res?;
                if let Some((d, abs)) = ydim {
                    if units::same(&d, &[0, 0, -1, 0, 0, 0, 0, 0]) {
                        for (s, t) in p.series.iter_mut().zip(&tags) { if *t != d[7] { let c = (2.0 * std::f64::consts::PI).powi((d[7] - t) as i32); s.ys.iter_mut().for_each(|v| *v *= c); } }
                    }
                    let big = p.series.iter().flat_map(|s| s.ys.iter()).copied().filter(|v| v.is_finite()).fold(0.0f64, |m, v| m.max(v.abs()));
                    let (yk, yo, yl) = units::display(big, &d, abs, &r.unit, f.us);
                    for s in &mut p.series { for v in &mut s.ys { *v = (*v - yo) / yk; } }
                    p.yunit = yl;
                }
                o.plot = Some(p);
            }
            Stmt::Show { e } => {
                let v = env.eval(e)?;
                if subst { o.subst_tex = substituted(env, e, f); }
                set_result(&mut o, &v, r, f);
            }
        }
        Ok(())
    })();
    if let Err(mut e) = res {
        // An unknown that starts as a plain number (for x in 0 .. 5, for x = 1) takes no unit: say so where its units clash.
        if e.msg.ends_with("the units do not match.") {
            let plain = |n: &Node| matches!(&n.e, E::Num(_, None)) || matches!(&n.e, E::Neg(a) if matches!(a.e, E::Num(_, None)));
            let bare = match &st {
                Stmt::Solve { var, lo, hi, .. } | Stmt::Optimize { range: Some((var, lo, hi)), .. } if plain(lo) && plain(hi) => Some(format!("{var} has no unit: give its range the unit it needs, such as {var} in 0 m .. 5 m.")),
                Stmt::SolveSys { vars, .. } | Stmt::Optimize { vars, .. } => vars.iter().find(|v| plain(&v.1)).map(|v| format!("{} has no unit: give its guess the unit it needs, such as {} = 1 m.", v.0, v.0)),
                _ => None,
            };
            if let Some(h) = bare { e.msg = format!("{} {h}", e.msg); }
        }
        o.error = Some(ErrOut { msg: e.msg, from: e.at.0, to: e.at.1 });
        o.result.clear();
        o.result_tex.clear();
    }
    o
}

fn set_result(o: &mut RegionOut, v: &Val, r: &Region, f: &Fmt) {
    let (t, x, val, unit) = show_val(v, &r.unit, f);
    if !r.unit.trim().is_empty() && !v.logic {
        // A gauge pressure is shown in a gauge unit, an absolute one in a plain unit (0.3.1).
        if let Ok(u) = units::parse(&r.unit) { if units::same(&u.dim, &v.dim) && units::same(&v.dim, &PRESS) && units::is_gauge(&u.text) != gauge(v) {
            let w = if gauge(v) { format!("This is a gauge pressure, so it is shown in {unit}, not {}: convert it with to_abs(p, p_atm) for an absolute pressure.", units::pretty(&r.unit)) } else { format!("This is an absolute pressure (or a difference), so it is shown in {unit}, not {}: convert it with to_gauge(p, p_atm) for a gauge pressure.", units::pretty(&r.unit)) };
            o.warn = if o.warn.is_empty() { w } else { format!("{} {w}", o.warn) };
        } }
        if let Ok(u) = units::parse(&r.unit) { if !units::same(&u.dim, &v.dim) { let w = format!("{} cannot show {}; shown in {}.", units::pretty(&r.unit), dim_name(&v.dim), if unit.is_empty() { "plain numbers".into() } else { unit.clone() }); o.warn = if o.warn.is_empty() { w } else { format!("{} {w}", o.warn) }; } }
        else if env_has_later_unit(&r.unit) { o.warn = format!("{} is a unit defined further down: move its line above this one.", r.unit); }
        else { o.warn = format!("“{}” is not a unit.", r.unit); }
    }
    o.result = t;
    o.result_tex = x;
    o.value = val;
    o.unit = unit;
    o.units = unit_choices(&v.dim, v.abs, v.nm);
    // The sheet's own units of this kind, in its unit menu.
    if !v.abs { for u in units::custom_like(&v.dim) { if !o.units.contains(&u) { o.units.push(u); } } }
}

/// Whether a cell has a unit or a name in it (5 %, 3 m, p_atm), so the column's unit does not apply to it again.
fn has_unit(n: &Node) -> bool {
    match &n.e {
        E::Num(_, u) => u.is_some(),
        E::Unit(..) | E::Var(_) => true,
        E::Neg(a) | E::Group(a) | E::Im(_, a) => has_unit(a),
        E::Bin(_, a, b) => has_unit(a) || has_unit(b),
        E::Call(_, a) => a.iter().any(has_unit),
        E::Mat(_, rows) => rows.iter().flatten().any(has_unit),
        E::Index(a, i) => has_unit(a) || i.iter().any(has_unit),
    }
}

/// A table: typed columns become vectors (a cell without a unit takes the column's unit); formula
/// columns are worked out from the columns to their left and from names above, value by value.
fn table(env: &mut Env, r: &Region, f: &Fmt, known: &mut Vec<String>, o: &mut RegionOut) {
    let d: TableData = serde_json::from_value(r.data.clone()).unwrap_or_default();
    let mut n = d.rows.iter().rposition(|row| row.iter().any(|c| !c.trim().is_empty())).map(|i| i + 1).unwrap_or(0);
    // A table of formulas only (results worked out from columns above) has as many rows as its first column has values.
    let all_formulas = n == 0 && !d.cols.is_empty() && d.cols.iter().all(|c| !c.formula.trim().is_empty());
    let mut t = TableOut { cols: vec![], rows: n, source: String::new() };
    let mut first_err: Option<String> = None;
    // Formulas that use no name (0.831, 35.71 + 273.15) are values typed in the wrong row: say so.
    let mut fixed: Vec<String> = vec![];
    for (j, c) in d.cols.iter().enumerate() {
        let name = c.name.trim();
        let mut co = ColOut { name: name.into(), tex: if name.is_empty() { String::new() } else { latex::name(name) }, unit: String::new(), formula: c.formula.clone(), cells: vec![String::new(); n], error: String::new(), nums: vec![] };
        let unit = if c.unit.trim().is_empty() { None } else { match units::parse(c.unit.trim()) { Ok(u) => Some(u), Err(e) => { co.error = e; None } } };
        let val: Result<Val, String> = if !c.formula.trim().is_empty() {
            let src = c.formula.trim().trim_start_matches('=');
            parse::statement(src, known).map_err(|e| e.msg).and_then(|st| match st { Stmt::Show { e } => {
                let mut used = vec![];
                names_in(&e, &mut used);
                let v = env.eval(&e).map_err(|e| e.msg);
                // A vector ([1, 2, 3]) fills the rows itself; only a single value is a value typed in the wrong row.
                if used.is_empty() && v.as_ref().is_ok_and(|v| !v.many()) { fixed.push(if name.is_empty() { format!("column {}", j + 1) } else { name.to_string() }); }
                v
            } _ => Err("A formula column holds an expression, such as rho*g*Q*H.".into()) })
                .map(|v| if v.vec || n == 0 { v } else { let (x, y) = v.at(0); Val { v: vec![x; n], im: if v.cx() { vec![y; n] } else { vec![] }, vec: true, ..v } })
        } else {
            let (mut vals, mut ims) = (Vec::with_capacity(n), Vec::with_capacity(n));
            let mut dim: Option<units::Dim> = None;
            let mut res = Ok(());
            let mut abs = false;
            for (i, row) in d.rows.iter().take(n).enumerate() {
                let cell = row.get(j).map(|x| x.trim()).unwrap_or("");
                if cell.is_empty() { vals.push(f64::NAN); ims.push(0.0); continue; }
                // The column's unit applies to a plain number: 5 in a % column is 5 %.
                let (v, bare) = match parse::statement(cell, known) { Ok(Stmt::Show { e }) => (env.eval(&e).map_err(|e| e.msg), !has_unit(&e)), Ok(_) => (Err("a cell holds a value".into()), false), Err(e) => (Err(e.msg), false) };
                let v = match (v, &unit) {
                    (Ok(v), Some(u)) if v.cx() && u.offset != 0.0 => Err(format!("{} cannot be complex.", dim_name(&u.dim))),
                    (Ok(v), Some(u)) if units::is_none(&v.dim) && (bare || !units::is_none(&u.dim)) => { let (x, y) = v.at(0); Ok(Val { v: vec![x * u.factor + u.offset], im: if v.cx() { vec![y * u.factor] } else { vec![] }, dim: u.dim, abs: u.offset != 0.0 || units::is_gauge(&u.text), ..Default::default() }) }
                    (v, _) => v,
                };
                match v {
                    Ok(v) if v.many() => { res = Err(format!("Row {}: a cell holds one value.", i + 1)); break; }
                    Ok(v) => {
                        if let Some(d0) = &dim { if !units::same(d0, &v.dim) || (gauge(&v) && !abs) || (abs && units::same(d0, &PRESS) && !v.abs) { res = Err(format!("Row {}: {} does not match the rest of the column{}.", i + 1, dim_name(&v.dim), if units::same(d0, &PRESS) { " (gauge and absolute pressures)" } else { "" })); break; } } else { dim = Some(v.dim); abs = v.abs; }
                        vals.push(v.x());
                        ims.push(v.at(0).1);
                    }
                    Err(m) => { res = Err(format!("Row {}: {m}", i + 1)); break; }
                }
            }
            // A column with a complex cell is complex (an impedance per frequency); otherwise real.
            let im = if ims.iter().any(|y| *y != 0.0) { ims } else { vec![] };
            res.map(|_| Val { v: vals, im, dim: dim.or(unit.as_ref().map(|u| u.dim)).unwrap_or(units::NONE), abs, vec: true, ..Default::default() })
        };
        if all_formulas && j == 0 { if let Ok(v) = &val { if v.vec && !v.mat() { n = v.v.len().min(2000); t.rows = n; co.cells = vec![String::new(); n]; } } }
        // A table shows at most 2,000 rows, typed or worked out (a range of 100,000 values would freeze the window).
        let val = val.and_then(|v| if all_formulas && v.v.len() > 2000 { Err(format!("A table shows at most 2,000 rows; this column has {}. Work it out on a line of its own instead.", v.v.len())) } else { Ok(v) });
        match val {
            Ok(v) => {
                if v.v.len() != n && n > 0 { co.error = format!("{} values for {} rows.", v.v.len(), n); }
                let big = (0..v.v.len()).map(|i| { let (x, y) = v.at(i); x.hypot(y) }).filter(|x| x.is_finite()).fold(0.0f64, f64::max);
                let (k, off, label) = units::display(big, &shown_dim(&v), v.abs, &c.unit, f.us);
                co.unit = label;
                co.cells = (0..n).map(|i| v.v.get(i).filter(|x| x.is_finite()).map(|x| if v.cx() { fmt_cx((x - off) / k, v.at(i).1 / k, f).0 } else { fmt_val((x - off) / k, f).0 }).unwrap_or_default()).collect();
                if !v.cx() && !v.logic { co.nums = (0..n).map(|i| v.v.get(i).map(|x| (x - off) / k).unwrap_or(f64::NAN)).collect(); }
                if !name.is_empty() && co.error.is_empty() {
                    let (_, _, value, unit) = show_val(&v, &c.unit, f);
                    o.defs.push(VarOut { name: canon(name), tex: latex::name(name), value, unit, id: r.id });
                    env.exprs.remove(&canon(name)); env.vars.insert(canon(name), v);
                    known.push(name.into());
                }
            }
            Err(m) => co.error = m,
        }
        if !co.error.is_empty() && first_err.is_none() { first_err = Some(format!("{}: {}", if name.is_empty() { format!("Column {}", j + 1) } else { name.to_string() }, co.error)); }
        t.cols.push(co);
    }
    if let Some(m) = first_err { o.error = Some(ErrOut { msg: m, from: 0, to: 0 }); }
    if let Some(s) = d.source.as_ref().filter(|s| !s.file.is_empty()) {
        t.source = format!("From {}{}{}{}.", s.file, if s.sheet.is_empty() { String::new() } else { format!(", sheet {}", s.sheet) }, if s.range.is_empty() { String::new() } else { format!(", cells {}", s.range) }, if s.read.is_empty() { String::new() } else { format!(", read {}", s.read) });
        if s.formulas > 0 { o.warn = format!("{} of the cells read held formulas in the workbook: their values are those last saved there, not worked out again. Open and save the workbook first if its inputs changed.", s.formulas); }
    }
    if !fixed.is_empty() {
        let (list, one) = (fixed.join(", "), fixed.len() == 1);
        let w = format!("The formula row of {list} {} a single value, which fills every row. The formula row works a column out from the others, such as rho*g*Q*H; to type values, leave it empty and type them in the rows below{}.", if one { "holds" } else { "each hold" }, if n == 0 { " (the table has no rows yet)" } else { "" });
        o.warn = if o.warn.is_empty() { w } else { format!("{} {w}", o.warn) };
    }
    o.table = Some(t);
}

/// A material region: each property the material has becomes a name (ρ_steel, σ_y,steel) with its unit, from
/// the values kept in the sheet (or the library, for a sheet written by hand), at the end of the range chosen.
fn material(env: &mut Env, r: &Region, f: &Fmt, known: &mut Vec<String>, o: &mut RegionOut) {
    use crate::materials::{self as mats, KEYS};
    let d: mats::MatData = serde_json::from_value(r.data.clone()).unwrap_or_default();
    let Some(m) = d.mat.clone().or_else(|| mats::find(&d.id).cloned()) else {
        o.error = Some(ErrOut { msg: if d.id.is_empty() { "Choose a material from the list.".into() } else { format!("“{}” is not in this version's materials.", d.id) }, from: 0, to: 0 });
        return;
    };
    let mut mo = MatOut { title: m.name.clone(), family: m.family.clone(), des: m.des.clone(), notes: m.notes.clone(), pick: if d.pick.is_empty() { "typical".into() } else { d.pick.clone() }, draft: m.status == "draft", ..Default::default() };
    if !mats::valid_name(&d.name) {
        o.material = Some(mo);
        o.error = Some(ErrOut { msg: "Give the material a short name of letters and digits, such as steel: its properties become ρ_steel, E_steel …".into(), from: 0, to: 0 });
        return;
    }
    // Names another material (or line) above already defined are replaced from here: say so, as a second
    // material given the same short name would otherwise change the first one's values silently.
    let reused = KEYS.iter().filter(|k| m.props.contains_key(k.0)).any(|k| env.vars.contains_key(&canon(&format!("{}_{}", k.1, d.name))));
    if reused { o.warn = format!("Names ending _{} are already defined above; this material's values replace them from here. Give it another name to keep both.", d.name); }
    for (key, base, what, unit) in KEYS {
        let Some((lo, hi, src)) = m.props.get(key) else { continue };
        if !lo.is_finite() || !hi.is_finite() { continue; }
        let u = if unit.is_empty() { None } else { units::parse(unit).ok() };
        let val = |x: f64| match &u { Some(u) => Val { v: vec![x * u.factor + u.offset], dim: u.dim, abs: u.offset != 0.0, ..Default::default() }, None => Val::plain(x) };
        let v = val(mats::pick(*lo, *hi, &d.pick));
        // Shown in the unit the library keeps (US units on a US sheet).
        // % is the same in both systems: elongation reads 21 %, not 0.21.
        let want = if unit.is_empty() || (f.us && unit != "%") { String::new() } else { units::pretty(unit) };
        let (_, _, value, shown) = show_val(&v, &want, f);
        let (_, _, a, _) = show_val(&val(*lo), &shown, f);
        let (_, _, b, _) = show_val(&val(*hi), &shown, f);
        let raw = format!("{base}_{}", d.name);
        let k = canon(&raw);
        mo.rows.push(MatRow { tex: latex::name(&raw), what: what.to_string(), value: value.clone(), unit: if key == "hv" { "HV".into() } else { shown.clone() }, range: if a == b { String::new() } else { format!("{a} – {b}") }, source: d.sources.get(src).cloned().unwrap_or_else(|| mats::source_title(src)) });
        o.defs.push(VarOut { name: k.clone(), tex: latex::name(&raw), value, unit: shown.clone(), id: r.id });
        env.shown.insert(k.clone(), shown);
        env.exprs.remove(&k);
        env.from_mat.insert(k.clone(), vec![m.name.clone()]);
        if m.status == "draft" { env.mat_draft.insert(m.name.clone()); }
        env.vars.insert(k, v);
        known.push(raw);
    }
    mo.basis = mat_basis(&mo);
    let mut srcs: Vec<String> = mo.rows.iter().map(|x| x.source.clone()).collect();
    srcs.sort();
    srcs.dedup();
    mo.sources = srcs;
    o.material = Some(mo);
}

/// The code of a line and its description after `#`.
pub fn split_note(t: &str) -> (&str, &str) {
    match t.split_once('#') { Some((c, n)) => (c, n.trim()), None => (t, "") }
}
