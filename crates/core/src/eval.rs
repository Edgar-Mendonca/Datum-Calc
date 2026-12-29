//! Evaluation: the sheet top to bottom with a symbol table. Each region gets its own result or its
//! own error; an error never stops the rest of the sheet.
use crate::latex;
use crate::parse::{self, Error, Node, Span, Stmt, E};
use crate::sheet::{Kind, Region, Sheet};
use crate::units::{self, Dim, NONE, TEMP};
use serde::Serialize;
use std::collections::HashMap;

mod value;
pub use value::*;
mod builtins;
pub use builtins::*;
mod stmt;
use stmt::*;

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

}

impl Default for Env { fn default() -> Self { Self::new() } }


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

/// The code of a line and its description after `#`.
pub fn split_note(t: &str) -> (&str, &str) {
    match t.split_once('#') { Some((c, n)) => (c, n.trim()), None => (t, "") }
}
