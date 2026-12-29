//! Values (0.3.4, out of eval.rs): numbers and vectors with units, their arithmetic (real, complex, matrices,
//! angular frequencies, gauge pressures) and how they are written.
use super::*;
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
    pub(super) fn vector(v: Vec<f64>, dim: Dim) -> Self { Self { v, dim, vec: true, ..Default::default() } }
    /// The first value (a scalar's value); NaN for an empty vector, never a panic.
    pub fn x(&self) -> f64 { self.v.first().copied().unwrap_or(f64::NAN) }
    pub fn cx(&self) -> bool { !self.im.is_empty() }
    /// More than one value: a vector of one entry (a one-row table's column) is one value where one is needed.
    pub fn many(&self) -> bool { self.vec && self.v.len() != 1 }
    /// A one-entry vector as the single value it holds (a starting value or guess keeps no brackets).
    pub(super) fn one(self) -> Self { if self.many() || self.mat() { self } else { Val { vec: false, ..self } } }
    /// A matrix keeps its entries row by row in `v`, with `rows` rows (0 for a number or a vector).
    pub fn mat(&self) -> bool { self.rows > 0 }
    /// (rows, columns): a vector is a column, a number is 1 × 1.
    pub fn shape(&self) -> (usize, usize) { if self.rows > 0 { (self.rows, self.v.len() / self.rows) } else if self.vec { (self.v.len(), 1) } else { (1, 1) } }
    /// Value k as (real, imaginary); a scalar gives its one value for every k.
    pub(super) fn at(&self, k: usize) -> (f64, f64) { let i = if self.many() { k } else { 0 }; (self.v.get(i).copied().unwrap_or(f64::NAN), self.im.get(i).copied().unwrap_or(0.0)) }
    /// A complex value whose imaginary parts are negligible is real (j² = −1, not −1 + 0j).
    /// A real part that is round-off beside its imaginary part is zero (polar(1, 90°) is 1j).
    pub(super) fn tidy(mut self) -> Self {
        if self.im.iter().zip(&self.v).all(|(b, a)| b.abs() <= 1e-13 * a.abs() || *b == 0.0) { self.im.clear(); }
        for (a, b) in self.v.iter_mut().zip(&self.im) { if a.abs() <= 1e-13 * b.abs() { *a = 0.0; } }
        self
    }
}

/// Checks, comparisons, ranges, solve, plot and tables work on real values only.
pub fn real(v: &Val, what: &str, at: Span) -> R<()> {
    if v.cx() { return fail(format!("{what} needs a real value, not a complex one: use abs, re, im or arg."), at); }
    Ok(())
}

pub(super) fn same_or(a: &Val, b: &Val, what: &str, at: Span) -> R<()> {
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
pub(super) fn zip(a: &Val, b: &Val, at: Span, f: impl Fn(f64, f64) -> f64) -> R<Vec<f64>> {
    match (a.many(), b.many()) {
        (false, false) => Ok(vec![f(a.x(), b.x())]),
        (true, false) => Ok(a.v.iter().map(|x| f(*x, b.x())).collect()),
        (false, true) => Ok(b.v.iter().map(|y| f(a.x(), *y)).collect()),
        (true, true) if a.v.len() == b.v.len() => Ok(a.v.iter().zip(&b.v).map(|(x, y)| f(*x, *y)).collect()),
        _ => fail(format!("These vectors have different lengths ({} and {}).", a.v.len(), b.v.len()), at),
    }
}

pub(super) fn ang(a: &Dim, b: &Dim) -> i8 { if a[7] != 0 { a[7] } else { b[7] } }

/// A blank table cell is not a number: it is refused where it is used, never taken as false or skipped.
pub(super) fn blank(v: &Val) -> bool { v.v.iter().chain(&v.im).any(|x| x.is_nan()) }

pub fn bin(op: &str, a: Val, b: Val, at: Span, rat: Span) -> R<Val> {
    if blank(&a) || blank(&b) { return fail("A value here is blank (an empty table cell) or not a number.", at); }
    let r = bin_raw(op, a, b, at, rat)?;
    if r.v.iter().chain(&r.im).any(|x| !x.is_finite()) { return fail("The result is too large to hold (beyond about 10³⁰⁸) or not a number.", at); }
    if r.dim.iter().any(|e| e.unsigned_abs() > 60) { return fail("Units with powers above 60 cannot be worked out.", at); }
    Ok(r.tidy())
}

pub(super) const FORCE: Dim = [1, 1, -2, 0, 0, 0, 0, 0];
pub(super) const ENERGY: Dim = [2, 1, -2, 0, 0, 0, 0, 0];

/// A force (or a load per length) times a length reads as a moment in N·m rather than J; a plain
/// factor keeps that reading (F·d/2), and so does adding two moments.
pub(super) fn moment(op: &str, a: &Val, b: &Val, dim: &Dim) -> bool {
    let force = |v: &Val| units::same(&v.dim, &FORCE) || units::same(&v.dim, &[0, 1, -2, 0, 0, 0, 0, 0]);
    match op {
        "+" | "-" => a.nm || b.nm,
        "*" => units::same(dim, &ENERGY) && dim[7] == 0 && (force(a) || force(b) || (a.nm && units::is_none(&b.dim)) || (b.nm && units::is_none(&a.dim))),
        "/" => a.nm && units::is_none(&b.dim) && dim[7] == 0,
        _ => false,
    }
}

/// A matrix from its shape and entries: n × 1 is a vector, 1 × 1 a number.
pub(super) const ABS_MAT: &str = "A matrix cannot hold absolute temperatures; use differences (K).";

pub(super) fn mat_val(r: usize, c: usize, v: Vec<f64>, dim: Dim) -> Val {
    match (r, c) { (1, 1) => Val::num(v[0], dim), (_, 1) => Val { v, dim, vec: true, ..Default::default() }, _ => Val { v, dim, vec: true, rows: r, ..Default::default() } }
}

/// The matrix product of (m × k) and (k × n), entries row by row.
pub(super) fn matmul(a: &[f64], (m, k): (usize, usize), b: &[f64], n: usize) -> Vec<f64> {
    let mut out = vec![0.0; m * n];
    for i in 0..m { for t in 0..k { let x = a[i * k + t]; if x != 0.0 { for j in 0..n { out[i * n + j] += x * b[t * n + j]; } } } }
    out
}

/// The rows of a square matrix, for the LU factorisation.
pub(super) fn rows_of(a: &[f64], n: usize) -> Vec<Vec<f64>> { (0..n).map(|i| a[i * n..(i + 1) * n].to_vec()).collect() }

/// The inverse of a square matrix from one LU factorisation; None when singular.
pub(super) fn inverse(a: &[f64], n: usize) -> Option<Vec<f64>> {
    let lu = crate::solve::Lu::new(rows_of(a, n))?;
    let mut out = vec![0.0; n * n];
    for j in 0..n {
        let col = lu.solve(&(0..n).map(|i| if i == j { 1.0 } else { 0.0 }).collect::<Vec<_>>())?;
        for i in 0..n { out[i * n + j] = col[i]; }
    }
    Some(out)
}

/// Matrix functions work on differences, not absolute temperatures.
pub(super) fn no_abs(a: &[Val], at: Span) -> R<()> { if a.iter().any(|v| v.abs) { fail(ABS_MAT, at) } else { Ok(()) } }

/// Arithmetic with a matrix (+ − × ÷ and powers): entry by entry with a number or a matrix of the same shape; × of two is the
/// matrix product (rows of the first by columns of the second); a square matrix to a whole power, −1 its inverse.
pub(super) fn mat_bin(op: &str, a: &Val, b: &Val, at: Span, rat: Span) -> R<Val> {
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
pub(super) fn pow_dim(d: &Dim, p: f64, at: Span) -> R<Dim> {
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
pub(super) fn cmul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) { (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0) }
pub(super) fn cdiv(a: (f64, f64), b: (f64, f64)) -> (f64, f64) { let d = b.0 * b.0 + b.1 * b.1; ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d) }
pub(super) fn cexp(a: (f64, f64)) -> (f64, f64) { let r = a.0.exp(); (r * a.1.cos(), r * a.1.sin()) }
pub(super) fn cln(a: (f64, f64)) -> (f64, f64) { (a.0.hypot(a.1).ln(), a.1.atan2(a.0)) }
pub(super) fn csin(a: (f64, f64)) -> (f64, f64) { (a.0.sin() * a.1.cosh(), a.0.cos() * a.1.sinh()) }
pub(super) fn ccos(a: (f64, f64)) -> (f64, f64) { (a.0.cos() * a.1.cosh(), -a.0.sin() * a.1.sinh()) }
pub(super) fn csinh(a: (f64, f64)) -> (f64, f64) { (a.0.sinh() * a.1.cos(), a.0.cosh() * a.1.sin()) }
pub(super) fn ccosh(a: (f64, f64)) -> (f64, f64) { (a.0.cosh() * a.1.cos(), a.0.sinh() * a.1.sin()) }
pub(super) fn csqrt(a: (f64, f64)) -> (f64, f64) { let r = a.0.hypot(a.1); (((r + a.0) / 2.0).sqrt(), ((r - a.0) / 2.0).sqrt().copysign(a.1)) }

/// The number of values an operation on a and b gives (vectors must match).
pub(super) fn count(a: &Val, b: &Val, at: Span) -> R<usize> {
    match (a.many(), b.many()) {
        (false, false) => Ok(1),
        (true, false) => Ok(a.v.len()),
        (false, true) => Ok(b.v.len()),
        (true, true) if a.v.len() == b.v.len() => Ok(a.v.len()),
        _ => fail(format!("These vectors have different lengths ({} and {}).", a.v.len(), b.v.len()), at),
    }
}

/// The one power of a vector of powers on a value with units: every entry the same (to round-off), so the result has one unit.
pub(super) fn one_power(b: &Val, rat: Span) -> R<f64> {
    let p = match b.v.first() { Some(p) if !b.v.iter().any(|x| x.is_nan()) => *p, Some(_) => return fail("A power is blank or not a number.", rat), None => return fail("The vector of powers is empty.", rat) };
    if b.v.iter().any(|x| (x - p).abs() > 1e-9 * p.abs().max(1.0)) { return fail("With units, a vector of powers must be one power for every entry, so the result has one unit: take the units out first, as (x/(1 m))^p.", rat); }
    Ok(p)
}

pub(super) fn bin_complex(op: &str, a: Val, b: Val, at: Span, rat: Span) -> R<Val> {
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
pub(super) fn angular(op: &str, a: &Val, b: &Val, mut r: Val) -> Val {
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
pub(super) fn in_hz(u: &units::UnitExpr) -> bool { units::same(&u.dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && u.dim[7] == 0 && u.text.contains("Hz") }

/// How closely something is met, in words: "to round-off" below 1e-15 (the last figures of a double), else "to 3e-12
/// of its size" (`whose`: its or their).
pub(super) fn rel_text(v: f64, whose: &str) -> String {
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
pub(super) fn radians(v: &Val) -> bool { units::same(&v.dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && (v.dim[7] == 1 || (v.w && v.dim[7] == 0)) }
/// Only a value known to be in cycles (typed in Hz, or made from one): a plain 1/s, such as ω = √(k/m) or v/r, may
/// be radians a second and is left as it is (the review of 0.2.33 found √(k/m) taken as cycles, so a FAIL passed).
pub(super) fn cycles(v: &Val) -> bool { units::same(&v.dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && v.dim[7] == 0 && v.cyc && !v.w }
/// A plain 1/s that is not known to count cycles or radians.
pub(super) fn bare_hz(v: &Val) -> bool { units::same(&v.dim, &[0, 0, -1, 0, 0, 0, 0, 0]) && v.dim[7] == 0 && !v.cyc && !v.w }
pub(crate) fn in_cycles(v: Val) -> Val {
    if !radians(&v) { return v; }
    let k = 1.0 / std::f64::consts::TAU;
    let mut d = v.dim;
    d[7] = 0;
    Val { v: v.v.iter().map(|x| x * k).collect(), im: v.im.iter().map(|x| x * k).collect(), dim: d, w: false, cyc: true, ..v }
}
/// A pressure dimension, for gauge pressures.
pub(super) const PRESS: Dim = [-1, 1, -2, 0, 0, 0, 0, 0];
/// A gauge pressure (0.3.1): a pressure over the local atmosphere, typed in barg, kPag, MPag or psig. It is kept
/// in the `abs` mark, which on a pressure means gauge (on a temperature, absolute).
pub(crate) fn gauge(v: &Val) -> bool { v.abs && units::same(&v.dim, &PRESS) }
thread_local! { pub(super) static GAUGE_ATM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub(super) const GAUGE_ATM_MSG: &str = "A pressure the size of the atmosphere is added to (or taken from) a gauge pressure here, and the result stays gauge. For the absolute pressure write to_abs(p, p_atm); if it is a real difference, this note can be ignored.";
pub(super) const GAUGE_USE: &str = "A gauge pressure is over the atmosphere, so it is not multiplied, divided or raised to a power as it is: for a gas law or a pressure ratio convert it with to_abs(p, p_atm); for the pressure over the atmosphere (as in a wall stress) write p - 0 barg.";

/// What a gauge pressure can be in an operation: gauge ± a pressure difference is gauge, gauge − gauge a difference,
/// gauge compared with gauge; scaled by a plain number. The rest would mix it with an absolute pressure unseen.
pub(super) fn gauge_rules(op: &str, a: &Val, b: &Val, at: Span) -> R<()> {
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

pub(super) fn bin_raw(op: &str, a: Val, b: Val, at: Span, rat: Span) -> R<Val> {
    let (a, b) = if matches!(op, "+" | "-" | "<" | "<=" | ">" | ">=" | "==" | "!=") { same_turns(a, b) } else { (a, b) };
    let r = bin_raw2(op, &a, &b, at, rat)?;
    Ok(angular(op, &a, &b, r))
}

pub(super) fn bin_raw2(op: &str, a: &Val, b: &Val, at: Span, rat: Span) -> R<Val> {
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
pub(super) fn shown_dim(v: &Val) -> Dim { let mut d = v.dim; if v.w && d[7] == 0 { d[7] = 1; } d }

/// A complex number as text and LaTeX: 3 + 4j, or 5∠53.13° in polar form.
pub(super) fn fmt_cx(x: f64, y: f64, f: &Fmt) -> (String, String) {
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
pub(super) fn unit_choices(dim: &Dim, abs: bool, nm: bool) -> Vec<String> {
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
