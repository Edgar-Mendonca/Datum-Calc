//! Built-in functions and constants (0.3.5, out of eval.rs): the tables of names, a call worked out (the sheet's
//! own functions and programs first, then the modules' and the built-in ones), and the built-in functions themselves.
use super::*;

/// Built-in constants (a name defined on the sheet takes their place).
pub(super) fn constant(name: &str) -> Option<Val> {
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

impl Env {
    pub(super) fn call(&mut self, f: &str, args: &[Node], at: Span) -> R<Val> {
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
    pub(super) fn call_vals(&mut self, f: &str, vals: Vec<Val>, at: Span) -> R<Val> {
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

pub(super) fn builtin(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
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
