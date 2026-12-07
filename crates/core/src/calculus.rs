//! Calculus (0.2.18): definite integrals and derivatives of an expression in a variable named on the line, with
//! units (∫ f dx has the units of f times those of x), and the roots of a polynomial. The integral is adaptive
//! Gauss–Kronrod (7 and 15 points), the derivative central differences extrapolated by Ridders' method, the roots
//! Aberth's method (as poles and zeros in the dynamics module).
use crate::eval::{canon, Env, Val};
use crate::parse::{Error, Node, Span, E};
use crate::units::{self, Dim};

type R<T> = Result<T, Error>;
fn fail<T>(msg: impl Into<String>, at: Span) -> R<T> { Err(Error { msg: msg.into(), at }) }

/// Evaluations of the expression allowed for one line, nested integrals and derivatives included.
const BUDGET: u64 = 2_000_000;
thread_local! { static WORK: std::cell::Cell<(u32, u64)> = const { std::cell::Cell::new((0, 0)) }; }

/// The functions of this module: name, arguments, what it does (for help and the window's menus).
pub const FUNCTIONS: [(&str, &str); 3] = [
    ("integral(f, x, a, b)", "definite integral of the expression f in the variable x from a to b, with units: integral(x^2, x, 0, 3) is 9"),
    ("derivative(f, x, x0)", "derivative of f with respect to x at x0; derivative(f, x, x0, n) the n-th, up to the 4th"),
    ("polyroots(v)", "roots of the polynomial v₀ + v₁x + v₂x² + …, lowest power first: polyroots([-6, 11, -6, 1]) are 1, 2, 3"),
];

pub fn is_fn(f: &str) -> bool { FUNCTIONS.iter().any(|x| x.0.split('(').next() == Some(f)) }

// Gauss–Kronrod 7–15 nodes and weights (QUADPACK's qk15).
const XGK: [f64; 8] = [0.991_455_371_120_812_6, 0.949_107_912_342_758_5, 0.864_864_423_359_769_1, 0.741_531_185_599_394_4, 0.586_087_235_467_691_1, 0.405_845_151_377_397_2, 0.207_784_955_007_898_5, 0.0];
const WGK: [f64; 8] = [0.022_935_322_010_529_22, 0.063_092_092_629_978_55, 0.104_790_010_322_250_2, 0.140_653_259_715_525_9, 0.169_004_726_639_267_9, 0.190_350_578_064_785_4, 0.204_432_940_075_298_9, 0.209_482_141_084_727_8];
const WG: [f64; 4] = [0.129_484_966_168_869_7, 0.279_705_391_489_276_7, 0.381_830_050_505_118_9, 0.417_959_183_673_469_4];

/// The integral over [a, b], the Gauss–Kronrod error estimate, and the integral of |f| (for the scale of the error).
fn gk15(g: &mut dyn FnMut(f64) -> R<f64>, a: f64, b: f64) -> R<(f64, f64, f64)> {
    let (c, h) = ((a + b) / 2.0, (b - a) / 2.0);
    let fc = g(c)?;
    let (mut k, mut gs, mut ab) = (fc * WGK[7], fc * WG[3], fc.abs() * WGK[7]);
    for j in 0..7 {
        let dx = h * XGK[j];
        let (f1, f2) = (g(c - dx)?, g(c + dx)?);
        k += WGK[j] * (f1 + f2);
        ab += WGK[j] * (f1.abs() + f2.abs());
        if j % 2 == 1 { gs += WG[j / 2] * (f1 + f2); }
    }
    Ok((k * h, ((k - gs) * h).abs(), ab * h.abs()))
}

/// Adaptive integration: split the interval with the largest error until the total is within tolerance, relative to
/// the integral or (for one that comes out near zero, as a whole period of a sine) to the integral of |f|.
fn integrate(g: &mut dyn FnMut(f64) -> R<f64>, a: f64, b: f64, at: Span, show: &dyn Fn(f64) -> String) -> R<f64> {
    let mut parts = vec![(a, b, gk15(g, a, b)?)];
    let done = |parts: &[(f64, f64, (f64, f64, f64))], tol: f64| {
        let (t, e, s) = parts.iter().fold((0.0, 0.0, 0.0), |m, p| (m.0 + p.2 .0, m.1 + p.2 .1, m.2 + p.2 .2));
        // An integral below round-off of ∫|f| (a whole period of a sine) is 0: what is left is only rounding.
        (if t.abs() <= 1e-13 * s { 0.0 } else { t }, e, e <= tol * t.abs() || e <= 1e-14 * s || e <= 1e-300)
    };
    for _ in 0..2000 {
        if let (t, _, true) = done(&parts, 1e-11) { return Ok(t); }
        let (i, _) = parts.iter().enumerate().max_by(|x, y| x.1 .2 .1.total_cmp(&y.1 .2 .1)).unwrap();
        let (lo, hi, _) = parts.swap_remove(i);
        let mid = (lo + hi) / 2.0;
        if mid == lo || mid == hi { parts.push((lo, hi, (0.0, f64::INFINITY, 0.0))); break; }
        parts.push((lo, mid, gk15(g, lo, mid)?));
        parts.push((mid, hi, gk15(g, mid, hi)?));
    }
    if let (t, _, true) = done(&parts, 1e-6) { return Ok(t); }
    let (_, e, _) = done(&parts, 0.0);
    let worst = parts.iter().max_by(|x, y| x.2 .1.total_cmp(&y.2 .1)).map(|p| (p.0 + p.1) / 2.0).unwrap_or(a);
    let t: f64 = parts.iter().map(|p| p.2 .0).sum();
    fail(format!("The integral does not settle (its error is about {:.1e} of its value), worst near {}: the function may be unbounded there; split the range at that point.", e / t.abs().max(1e-300), show(worst)), at)
}

/// The n-th central difference over step h (each with error in even powers of h).
fn central(g: &mut dyn FnMut(f64) -> R<f64>, x: f64, h: f64, n: u32) -> R<f64> {
    Ok(match n {
        1 => (g(x + h)? - g(x - h)?) / (2.0 * h),
        2 => (g(x + h)? - 2.0 * g(x)? + g(x - h)?) / (h * h),
        3 => (g(x + 2.0 * h)? - 2.0 * g(x + h)? + 2.0 * g(x - h)? - g(x - 2.0 * h)?) / (2.0 * h * h * h),
        _ => (g(x + 2.0 * h)? - 4.0 * g(x + h)? + 6.0 * g(x)? - 4.0 * g(x - h)? + g(x - 2.0 * h)?) / (h * h * h * h),
    })
}

/// Ridders' extrapolation of central differences to a zero step: the value and its error estimate.
fn ridders(g: &mut dyn FnMut(f64) -> R<f64>, x: f64, h0: f64, n: u32) -> R<(f64, f64)> {
    const CON: f64 = 1.4;
    const N: usize = 12;
    let mut a = [[0.0f64; N]; N];
    let mut h = h0;
    a[0][0] = central(g, x, h, n)?;
    let (mut ans, mut err) = (a[0][0], f64::INFINITY);
    for i in 1..N {
        h /= CON;
        a[0][i] = central(g, x, h, n)?;
        let mut fac = CON * CON;
        for j in 1..=i {
            a[j][i] = (a[j - 1][i] * fac - a[j - 1][i - 1]) / (fac - 1.0);
            fac *= CON * CON;
            let e = (a[j][i] - a[j - 1][i]).abs().max((a[j][i] - a[j - 1][i - 1]).abs());
            if e <= err { err = e; ans = a[j][i]; }
        }
        if (a[i][i] - a[i - 1][i - 1]).abs() >= 2.0 * err { break; }
    }
    Ok((ans, err))
}

/// One of this module's functions, called with its arguments as written (integral and derivative bind their variable).
pub fn call(env: &mut Env, f: &str, args: &[Node], at: Span) -> R<Val> {
    if f == "polyroots" {
        if args.len() != 1 { return fail("polyroots takes one vector of coefficients, lowest power first.", at); }
        let v = env.eval(&args[0])?;
        if !v.vec || v.mat() || v.cx() || v.abs { return fail("polyroots takes a vector of real coefficients, lowest power first: polyroots([-6, 11, -6, 1]).", at); }
        let mut c = v.v.clone();
        while c.len() > 1 && c.last() == Some(&0.0) { c.pop(); }
        if c.len() < 2 { return fail("polyroots: the polynomial needs a power of x with a coefficient other than 0.", at); }
        if c.len() > 61 { return fail("polyroots takes polynomials up to the 60th power.", at); }
        if c.iter().any(|x| !x.is_finite()) { return fail("polyroots: a coefficient is not finite.", at); }
        let r = crate::dynsys::roots(&c);
        let cx = r.iter().any(|z| z.1 != 0.0);
        return Ok(Val { v: r.iter().map(|z| z.0).collect(), im: if cx { r.iter().map(|z| z.1).collect() } else { vec![] }, dim: units::NONE, vec: true, ..Default::default() });
    }
    // A shared budget: nested integrals multiply their work.
    shared(|| calc(env, f, args, at)).0
}

/// Runs `f` with the integrals and derivatives inside sharing one budget of evaluations (nested ones, or the many
/// evaluations of an optimisation); also says whether the budget ran out.
pub(crate) fn shared<T>(f: impl FnOnce() -> T) -> (T, bool) {
    let (depth, used) = WORK.with(|w| w.get());
    WORK.with(|w| w.set((depth + 1, if depth == 0 { 0 } else { used })));
    let r = f();
    let (_, u) = WORK.with(|w| w.get());
    WORK.with(|w| w.set((depth, if depth == 0 { 0 } else { u })));
    (r, u > BUDGET)
}

fn calc(env: &mut Env, f: &str, args: &[Node], at: Span) -> R<Val> {
    let want = if f == "integral" { 4..=4 } else { 3..=4 };
    if !want.contains(&args.len()) {
        return fail(if f == "integral" { "integral takes the expression, its variable and the two limits: integral(x^2, x, 0 m, 3 m)." } else { "derivative takes the expression, its variable and the point: derivative(x^3, x, 2); a fourth value for the 2nd, 3rd or 4th derivative." }, at);
    }
    let name = match &args[1].e {
        E::Var(v) => canon(v),
        _ => return fail(format!("{f}: the second value is the variable's name, such as x."), args[1].at),
    };
    let order = if f == "derivative" && args.len() == 4 {
        let n = env.eval(&args[3])?;
        if n.many() || !units::is_none(&n.dim) || !(1.0..=4.0).contains(&n.x()) || n.x().fract() != 0.0 { return fail("derivative: the order is 1, 2, 3 or 4.", args[3].at); }
        n.x() as u32
    } else { 1 };
    // The points: the limits of an integral, or where a derivative is taken.
    let pts: Vec<Val> = if f == "integral" { vec![env.eval(&args[2])?, env.eval(&args[3])?] } else { vec![env.eval(&args[2])?] };
    for p in &pts {
        if p.many() || p.mat() || p.cx() { return fail(format!("{f}: the {} one real value.", if f == "integral" { "limits are each" } else { "point is" }), at); }
        if !p.x().is_finite() { return fail(format!("{f}: the {} must be finite.", if f == "integral" { "limits" } else { "point" }), at); }
    }
    if f == "integral" && (!units::same(&pts[0].dim, &pts[1].dim) || pts[0].abs != pts[1].abs) {
        return fail("integral: the two limits need the same units (and both temperatures, or both differences).", at);
    }
    let (xdim, xabs) = (pts[0].dim, pts[0].abs);
    // A point of the variable for a message, in the units typed for a temperature, else in SI with its unit.
    let show = move |x: f64| if xabs { format!("{} °C", fmt(x - 273.15)) } else if units::is_none(&xdim) { fmt(x) } else { format!("{} {}", fmt(x), units::label(&xdim)) };
    // The variable is bound while the expression is worked out, then put back as it was.
    let saved = env.vars.get(&name).cloned();
    let mut ydim: Option<(Dim, bool)> = None;
    let body = &args[0];
    let result = {
        let mut g = |x: f64| -> R<f64> {
            let over = WORK.with(|w| { let (d, u) = w.get(); w.set((d, u + 1)); u + 1 > BUDGET });
            if over { return fail(format!("{f}: this is too much work (more than {BUDGET} evaluations, as nested integrals of a hard function take); simplify the inner function or its range."), at); }
            env.vars.insert(name.clone(), Val { v: vec![x], dim: xdim, abs: xabs, ..Default::default() });
            let y = env.eval(body).map_err(|e| Error { msg: format!("{f}: at {name} = {}, {}{}", show(x), e.msg.chars().next().map(|c| c.to_lowercase().to_string()).unwrap_or_default(), e.msg.chars().skip(1).collect::<String>()), at: e.at })?;
            if y.many() || y.mat() { return fail(format!("{f}: the expression must give one value at each point, not a vector."), body.at); }
            if y.cx() { return fail(format!("{f}: the expression is complex here; {f} works on real values (take re or abs first)."), body.at); }
            match ydim {
                None => ydim = Some((y.dim, y.abs)),
                Some((d, _)) if !units::same(&d, &y.dim) => return fail(format!("{f}: the expression changes its units across the range."), body.at),
                _ => {}
            }
            let v = y.x();
            if !v.is_finite() { return fail(format!("{f}: the expression is not finite at {name} = {}.", show(x)), body.at); }
            Ok(v)
        };
        if f == "integral" {
            let (a, b) = (pts[0].x(), pts[1].x());
            // Equal limits: 0, in the units the integrand has there.
            if a == b { g(a).map(|_| 0.0) } else { integrate(&mut g, a.min(b), a.max(b), at, &show).map(|v| if a > b { -v } else { v }) }
        } else {
            let x0 = pts[0].x();
            // First steps from a tenth of the point's size (of 10 for a temperature, so 1 K) down by tens; the one with the
            // smallest error is kept, so a fast function, a large or small x0 and a narrow range of validity all work.
            let m = if xabs { 10.0 } else { x0.abs().max(1.0) };
            let fx = g(x0)?;
            let mut best: Option<(f64, f64)> = None;
            let mut first_err = None;
            for k in 0..7 {
                match ridders(&mut g, x0, 0.1 * m * 10f64.powi(-k), order) {
                    Ok((v, e)) if best.is_none_or(|b| e < b.1) => best = Some((v, e)),
                    Ok(_) => {}
                    Err(e) => { if first_err.is_none() { first_err = Some(e); } }
                }
            }
            match best {
                // Settled: relative to the result, or to the function's own size over the scale of x.
                Some((v, e)) if e.is_finite() && (e <= 1e-5 * v.abs() || e <= 1e-9 * fx.abs().max(1e-300) / m.powi(order as i32)) => Ok(v),
                Some(_) => fail(format!("{f}: the derivative does not settle at this point (the function may have a kink or jump there, or change too fast)."), at),
                None => Err(first_err.unwrap_or_else(|| Error { msg: format!("{f}: no derivative here."), at })),
            }
        }
    };
    match saved { Some(v) => { env.vars.insert(name.clone(), v); } None => { env.vars.remove(&name); } }
    let v = result?;
    let (fd, _) = ydim.unwrap_or((units::NONE, false));
    let dim = if f == "integral" { units::mul(&fd, &xdim) } else { (0..order).fold(fd, |d, _| units::div(&d, &xdim)) };
    if !v.is_finite() { return fail(format!("{f}: the result is not finite."), at); }
    Ok(Val::num(v, dim))
}

/// A number for a message: up to six decimals, or in powers of ten when large or small.
fn fmt(x: f64) -> String {
    if x != 0.0 && !(1e-4..1e9).contains(&x.abs()) { return format!("{x:.4e}"); }
    let t = format!("{x:.6}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules() {
        let show = |x: f64| fmt(x);
        let mut sq = |x: f64| -> R<f64> { Ok(x * x) };
        assert!((integrate(&mut sq, 0.0, 3.0, (0, 0), &show).unwrap() - 9.0).abs() < 1e-13);
        let mut s = |x: f64| -> R<f64> { Ok(x.sin()) };
        assert!((integrate(&mut s, 0.0, std::f64::consts::PI, (0, 0), &show).unwrap() - 2.0).abs() < 1e-13);
        let mut e = |x: f64| -> R<f64> { Ok(x.exp()) };
        let (d, _) = ridders(&mut e, 1.0, 0.1, 1).unwrap();
        assert!((d - 1f64.exp()).abs() < 1e-10);
        let (d2, _) = ridders(&mut e, 1.0, 0.1, 2).unwrap();
        assert!((d2 - 1f64.exp()).abs() < 1e-8);
    }
}
