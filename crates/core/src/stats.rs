//! Statistics and special functions (0.2.27): the middle, spread and quantiles of measured values with their units,
//! correlation, the normal and Student t distributions (for tolerances and confidence intervals), and the gamma
//! function with factorials and combinations. Distribution functions work element by element over vectors.
#![allow(clippy::excessive_precision)] // coefficients and reference values as published, to all their figures
use crate::eval::Val;
use crate::parse::{Error, Span};
use crate::units::{self, Dim};

type R<T> = Result<T, Error>;
fn fail<T>(msg: impl Into<String>, at: Span) -> R<T> { Err(Error { msg: msg.into(), at }) }

const PLAIN: Dim = [0; 8];

/// The functions of this module: name, arguments, what it does (for help and the window's menus).
pub const FUNCTIONS: [(&str, &str); 14] = [
    ("median(v)", "middle value of a vector, in its units"),
    ("var(v)", "sample variance (n − 1), in the units squared; std(v) is its square root"),
    ("quantile(v, q)", "value below which a fraction q of the values lie (0.95 or 95 %), between points by straight lines"),
    ("sort(v)", "the values in increasing order"),
    ("corr(x, y)", "correlation coefficient of two vectors of the same length, from −1 to 1"),
    ("normcdf(x, μ, σ)", "probability that a normal value with mean μ and standard deviation σ is below x"),
    ("normpdf(x, μ, σ)", "normal probability density at x, per unit of x"),
    ("norminv(p, μ, σ)", "value with a probability p below it, of a normal distribution (μ + 1.645σ for p = 0.95)"),
    ("tcdf(t, ν)", "probability that a Student t value with ν degrees of freedom is below t"),
    ("tinv(p, ν)", "Student t value with a probability p below it: a confidence interval is mean ± tinv(0.975, n − 1)·s/√n"),
    ("gamma(x)", "gamma function: gamma(n + 1) = n!"),
    ("fact(n)", "factorial n! of a whole number"),
    ("comb(n, k)", "number of ways to choose k of n (n over k)"),
    ("lgamma(x)", "natural logarithm of the gamma function, for large x"),
];

pub fn is_fn(f: &str) -> bool { FUNCTIONS.iter().any(|x| x.0.split('(').next() == Some(f)) }

pub fn call(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let r = work(f, a, at)?;
    if r.v.iter().any(|x| !x.is_finite()) { return fail(format!("{f}: the result is not a finite number."), at); }
    Ok(r)
}

/// Real values, a number or a vector (not a matrix), at least `min` of them.
fn data<'a>(f: &str, v: &'a Val, min: usize, at: Span) -> R<&'a [f64]> {
    if v.cx() || v.mat() || v.logic { return fail(format!("{f} works on a vector of real values."), at); }
    if v.v.len() < min { return fail(format!("{f} needs at least {min} value{}.", if min == 1 { "" } else { "s" }), at); }
    Ok(&v.v)
}

fn plain(f: &str, v: &Val, what: &str, at: Span) -> R<()> {
    if v.cx() || v.mat() || !units::is_none(&v.dim) { return fail(format!("{f}: {what} is a plain number."), at); }
    Ok(())
}

/// A value of the same kind as the first (each element mapped), plain.
fn each(x: &Val, g: impl Fn(f64) -> f64) -> Val { Val { v: x.v.iter().map(|v| g(*v)).collect(), vec: x.vec, rows: x.rows, ..Default::default() } }

fn work(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let want = |n: usize| -> R<()> { if a.len() == n { Ok(()) } else { fail(format!("{f} takes {n} value{}.", if n == 1 { "" } else { "s" }), at) } };
    match f {
        "median" | "quantile" | "sort" => {
            want(if f == "quantile" { 2 } else { 1 })?;
            let mut s = data(f, &a[0], 1, at)?.to_vec();
            s.sort_by(f64::total_cmp);
            let keep = |v: Vec<f64>, vec: bool| Val { v, dim: a[0].dim, abs: a[0].abs, vec, ..Default::default() };
            match f {
                "sort" => Ok(keep(s, a[0].vec)),
                "median" => Ok(keep(vec![quantile(&s, 0.5)], false)),
                _ => {
                    plain(f, &a[1], "the fraction q", at)?;
                    if a[1].v.iter().any(|q| !(0.0..=1.0).contains(q)) { return fail("quantile takes a fraction q from 0 to 1 (95 % is 0.95).", at); }
                    Ok(keep(a[1].v.iter().map(|q| quantile(&s, *q)).collect(), a[1].many()))
                }
            }
        }
        "var" => {
            want(1)?;
            let x = data(f, &a[0], 2, at)?;
            // Of temperatures in °C, a spread of differences (K²).
            Ok(Val::num(variance(x), units::mul(&a[0].dim, &a[0].dim)))
        }
        "corr" => {
            want(2)?;
            let (x, y) = (data(f, &a[0], 2, at)?, data(f, &a[1], 2, at)?);
            if x.len() != y.len() { return fail("corr needs two vectors of the same length.", at); }
            let (mx, my) = (mean(x), mean(y));
            let (sxy, sxx, syy) = x.iter().zip(y).fold((0.0, 0.0, 0.0), |(a, b, c), (p, q)| (a + (p - mx) * (q - my), b + (p - mx).powi(2), c + (q - my).powi(2)));
            if sxx == 0.0 || syy == 0.0 { return fail("corr: one of the vectors does not vary, so it has no correlation.", at); }
            Ok(Val::plain((sxy / (sxx * syy).sqrt()).clamp(-1.0, 1.0)))
        }
        "normcdf" | "normpdf" | "norminv" => {
            want(3)?;
            let (x, mu, sd) = (&a[0], &a[1], &a[2]);
            if [x, mu, sd].iter().any(|v| v.cx() || v.mat()) { return fail(format!("{f} works on real values."), at); }
            if mu.many() || sd.many() { return fail(format!("{f}: μ and σ are single values."), at); }
            if !units::same(&mu.dim, &sd.dim) { return fail(format!("{f}: μ and σ need the same units."), at); }
            if sd.abs { return fail(format!("{f}: σ is a spread, a temperature difference (K), not a temperature."), at); }
            let (m, s) = (mu.x(), sd.x());
            if s.is_nan() || s <= 0.0 { return fail(format!("{f}: σ must be above zero."), at); }
            if f == "norminv" {
                plain(f, x, "the probability p", at)?;
                if x.v.iter().any(|p| !(*p > 0.0 && *p < 1.0)) { return fail("norminv takes a probability p between 0 and 1.", at); }
                return Ok(Val { dim: mu.dim, abs: mu.abs, ..each(x, |p| m + s * norm_inv(p)) });
            }
            if !units::same(&x.dim, &mu.dim) || x.abs != mu.abs { return fail(format!("{f}: x and μ need the same units."), at); }
            let z = |v: f64| (v - m) / s;
            if f == "normcdf" { Ok(each(x, |v| 0.5 * crate::heat::erfc(-z(v) / std::f64::consts::SQRT_2))) }
            else { Ok(Val { dim: units::div(&PLAIN, &sd.dim), ..each(x, |v| (-0.5 * z(v) * z(v)).exp() / (s * (2.0 * std::f64::consts::PI).sqrt())) }) }
        }
        "tcdf" | "tinv" => {
            want(2)?;
            plain(f, &a[0], if f == "tcdf" { "t" } else { "the probability p" }, at)?;
            plain(f, &a[1], "ν, the degrees of freedom,", at)?;
            if a[1].many() { return fail(format!("{f}: ν is a single value."), at); }
            let nu = a[1].x();
            if nu.is_nan() || nu <= 0.0 { return fail(format!("{f}: the degrees of freedom ν must be above zero."), at); }
            if f == "tcdf" { return Ok(each(&a[0], |t| t_cdf(t, nu))); }
            if a[0].v.iter().any(|p| !(*p > 0.0 && *p < 1.0)) { return fail("tinv takes a probability p between 0 and 1.", at); }
            Ok(each(&a[0], |p| t_inv(p, nu)))
        }
        "gamma" | "lgamma" | "fact" => {
            want(1)?;
            plain(f, &a[0], "x", at)?;
            if f == "fact" {
                if a[0].v.iter().any(|n| *n < 0.0 || n.fract() != 0.0) { return fail("fact takes a whole number from 0 (fact(5) = 120).", at); }
                if a[0].v.iter().any(|n| *n > 170.0) { return fail("fact: above 170! the result is too large to hold; use lgamma(n + 1) for its logarithm.", at); }
                return Ok(each(&a[0], |n| (1..=n as u32).fold(1.0, |p, k| p * k as f64)));
            }
            if a[0].v.iter().any(|x| *x <= 0.0 && x.fract() == 0.0) { return fail(format!("{f} is not defined at 0 and the negative whole numbers."), at); }
            if f == "lgamma" {
                if a[0].v.iter().any(|x| *x < 0.0) { return fail("lgamma takes values above zero.", at); }
                return Ok(each(&a[0], ln_gamma));
            }
            Ok(each(&a[0], gamma))
        }
        "comb" => {
            want(2)?;
            plain(f, &a[0], "n", at)?;
            plain(f, &a[1], "k", at)?;
            if a[0].many() || a[1].many() { return fail("comb takes single values n and k.", at); }
            let (n, k) = (a[0].x(), a[1].x());
            if n < 0.0 || k < 0.0 || n.fract() != 0.0 || k.fract() != 0.0 { return fail("comb takes whole numbers from 0.", at); }
            if k > n { return Ok(Val::plain(0.0)); }
            // A product that stays whole at each step: C(n, i) = C(n, i − 1)·(n − i + 1)/i.
            let k = k.min(n - k);
            // C(2k, k) passes 10³⁰⁸ before k = 515: anything with k beyond that cannot be held.
            if k > 1030.0 { return fail("comb: the result is too large to hold (beyond about 10³⁰⁸).", at); }
            Ok(Val::plain((1..=k as u64).fold(1.0f64, |c, i| (c * (n - i as f64 + 1.0) / i as f64).round())))
        }
        _ => fail(format!("{f} is not a statistics function."), at),
    }
}

fn mean(x: &[f64]) -> f64 { x.iter().sum::<f64>() / x.len() as f64 }
fn variance(x: &[f64]) -> f64 { let m = mean(x); x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (x.len() - 1) as f64 }

/// Of sorted values: straight lines between points at positions q·(n − 1) (the usual definition, 0.5 the median).
fn quantile(s: &[f64], q: f64) -> f64 {
    let h = q * (s.len() - 1) as f64;
    let (i, t) = (h.floor() as usize, h - h.floor());
    if i + 1 >= s.len() { s[s.len() - 1] } else { s[i] + t * (s[i + 1] - s[i]) }
}

/// The standard normal quantile: Acklam's rational approximation (to about 1e-9), then one Halley step on erfc,
/// which brings it to the last figures.
fn norm_inv(p: f64) -> f64 {
    // Upper half by symmetry, so the step works on a small tail probability (1 − p is exact for p ≥ 1/2).
    if p > 0.5 { return -norm_inv(1.0 - p); }
    const A: [f64; 6] = [-3.969683028665376e1, 2.209460984245205e2, -2.759285104469687e2, 1.383577518672690e2, -3.066479806614716e1, 2.506628277459239];
    const B: [f64; 5] = [-5.447609879822406e1, 1.615858368580409e2, -1.556989798598866e2, 6.680131188771972e1, -1.328068155288572e1];
    const C: [f64; 6] = [-7.784894002430293e-3, -3.223964580411365e-1, -2.400758277161838, -2.549732539343734, 4.374664141464968, 2.938163982698783];
    const D: [f64; 4] = [7.784695709041462e-3, 3.224671290700398e-1, 2.445134137142996, 3.754408661907416];
    let tail = |q: f64| (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5]) / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0);
    let x = if p < 0.02425 { tail((-2.0 * p.ln()).sqrt()) } else if p > 1.0 - 0.02425 { -tail((-2.0 * (1.0 - p).ln()).sqrt()) } else {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    };
    let e = 0.5 * crate::heat::erfc(-x / std::f64::consts::SQRT_2) - p;
    let u = e * (2.0 * std::f64::consts::PI).sqrt() * (x * x / 2.0).exp();
    x - u / (1.0 + x * u / 2.0)
}

/// The gamma function by Lanczos's approximation (g = 7, nine terms, about 15 figures), with the reflection formula
/// below 1/2.
fn gamma(x: f64) -> f64 {
    if x < 0.5 { return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma(1.0 - x)); }
    if x > 171.7 { return f64::INFINITY; }
    // Whole numbers exactly.
    if x.fract() == 0.0 && x <= 171.0 { return (1..x as u32).fold(1.0, |p, k| p * k as f64); }
    ln_gamma(x).exp()
}

fn ln_gamma(x: f64) -> f64 {
    const G: [f64; 9] = [0.999_999_999_999_809_9, 676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7];
    if x < 0.5 { return (std::f64::consts::PI / (std::f64::consts::PI * x).sin().abs()).ln() - ln_gamma(1.0 - x); }
    let x = x - 1.0;
    let s = G[1..].iter().enumerate().fold(G[0], |s, (i, g)| s + g / (x + i as f64 + 1.0));
    let t = x + 7.5;
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + s.ln()
}

/// ln(Γ(a + ½)/Γ(a)): by its asymptotic series for large a, where the difference of two large logarithms would
/// lose figures.
fn ln_gamma_half_ratio(a: f64) -> f64 {
    if a < 50.0 { return ln_gamma(a + 0.5) - ln_gamma(a); }
    let r = 1.0 / a;
    0.5 * a.ln() - r / 8.0 + r.powi(3) / 192.0 + r.powi(5) / 640.0 - 17.0 * r.powi(7) / 14336.0
}

/// The regularised incomplete beta function I_x(a, b), with y = 1 − x and both logarithms given separately (so neither loses figures),
/// and ln B(a, b): the continued fraction (modified Lentz) on whichever side converges fast. No recursion: the side is
/// chosen once.
fn beta_inc((x, lx): (f64, f64), (y, ly): (f64, f64), a: f64, b: f64, ln_beta: f64) -> f64 {
    // x itself may underflow while ln x is still finite (|t| near the top of the range): go by the logarithms.
    if lx == f64::NEG_INFINITY { return 0.0; }
    if ly == f64::NEG_INFINITY { return 1.0; }
    // The logarithms come in whole: with a large a, a·ln x from a rounded x would lose figures.
    let front = (a * lx + b * ly - ln_beta).exp();
    let cf = |x: f64, a: f64, b: f64| {
        let tiny = 1e-300;
        let (mut c, mut d) = (1.0, 1.0 - (a + b) * x / (a + 1.0));
        if d.abs() < tiny { d = tiny; }
        d = 1.0 / d;
        let mut f = d;
        for m in 1..20_000 {
            let m = m as f64;
            for num in [m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m)), -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0))] {
                d = 1.0 + num * d;
                if d.abs() < tiny { d = tiny; }
                c = 1.0 + num / c;
                if c.abs() < tiny { c = tiny; }
                d = 1.0 / d;
                f *= c * d;
            }
            if (c * d - 1.0).abs() < 1e-16 { break; }
        }
        f
    };
    if x > (a + 1.0) / (a + b + 2.0) { 1.0 - front * cf(y, b, a) / b } else { front * cf(x, a, b) / a }
}

/// Above a million degrees of freedom the t distribution is the normal one to within 1/ν², and the series below are
/// exact to the last figures; the incomplete beta would need ever more terms.
const BIG_NU: f64 = 1e6;

fn t_cdf(t: f64, nu: f64) -> f64 {
    if nu > BIG_NU {
        let z = t * (1.0 - 1.0 / (4.0 * nu)) / (1.0 + t * t / (2.0 * nu)).sqrt();
        return 0.5 * crate::heat::erfc(-z / std::f64::consts::SQRT_2);
    }
    // x = ν/(ν + t²) and 1 − x, each formed directly (t² can overflow: then x is (√ν/t)²).
    let q = t / nu.sqrt();
    let (x, y) = if q.abs() > 1e150 { let l = -2.0 * q.abs().ln(); ((l.exp(), l), (1.0, 0.0)) } else {
        let u = q * q;
        ((1.0 / (1.0 + u), -u.ln_1p()), (u / (1.0 + u), u.ln() - u.ln_1p()))
    };
    let ln_beta = 0.5 * std::f64::consts::PI.ln() - ln_gamma_half_ratio(nu / 2.0);
    let tail = 0.5 * beta_inc(x, y, nu / 2.0, 0.5, ln_beta);
    if t > 0.0 { 1.0 - tail } else { tail }
}

/// By bisection on the distribution: always converges, to the last figures (the t density has no closed inverse).
/// For a very large ν, the normal quantile with the Cornish–Fisher terms.
fn t_inv(p: f64, nu: f64) -> f64 {
    if p == 0.5 { return 0.0; }
    if nu > BIG_NU {
        let z = norm_inv(p);
        return z + (z.powi(3) + z) / (4.0 * nu) + (5.0 * z.powi(5) + 16.0 * z.powi(3) + 3.0 * z) / (96.0 * nu * nu);
    }
    let (mut lo, mut hi) = (-1.0, 1.0);
    while t_cdf(lo, nu) > p { lo *= 2.0; if lo < -1e300 { return f64::NEG_INFINITY; } }
    while t_cdf(hi, nu) < p { hi *= 2.0; if hi > 1e300 { return f64::INFINITY; } }
    for _ in 0..2200 {
        let m = 0.5 * (lo + hi);
        if m <= lo || m >= hi { break; }
        if t_cdf(m, nu) < p { lo = m; } else { hi = m; }
    }
    0.5 * (lo + hi)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn close(a: f64, b: f64, tol: f64) -> bool { (a - b).abs() <= tol * b.abs().max(1e-300) }

    #[test]
    fn distributions_against_reference_values() {
        // Reference values from mpmath at 30 digits.
        assert!(close(0.5 * crate::heat::erfc(-1.96 / std::f64::consts::SQRT_2), 0.9750021048517795, 1e-14));
        for (p, z) in [(0.975, 1.959963984540054), (0.95, 1.6448536269514722), (0.5, 0.0), (1e-10, -6.361340902404056), (0.999999, 4.753424308822899)] {
            // 0.999999 is not exact in binary: its quantile is good to about 1e-11 at best.
            assert!(if z == 0.0 { norm_inv(p).abs() < 1e-15 } else { close(norm_inv(p), z, if p > 0.99 { 1e-11 } else { 1e-13 }) }, "{p}: {}", norm_inv(p));
        }
        for (p, nu, t) in [(0.975, 10.0, 2.2281388519862747), (0.975, 1.0, 12.706204736174698), (0.95, 30.0, 1.6972608865939578), (0.995, 4.0, 4.6040948713499932)] {
            assert!(close(t_inv(p, nu), t, 1e-12), "{p} {nu}: {}", t_inv(p, nu));
        }
        assert!(close(t_cdf(2.0, 5.0), 0.9490302605850709, 1e-13));
        // The review's cases: a one-ulp point where the old symmetry swap recursed without end; very large ν (by the
        // expansion) and ν near the switch; |t| whose square overflows.
        assert!(close(t_cdf(1.7040018407389033, 60.255047943175576), 0.9532334320231387, 1e-13));
        // Near a million degrees of freedom both ways agree to about 1e-11: past the 10 figures a result can show.
        assert!(close(t_inv(0.975, 5e5), 1.9599687290938048, 1e-11));
        assert!(close(t_inv(0.975, 2e6), 1.9599651706763750, 1e-11));
        for (nu, t) in [(999e3, 1.9599663591887586), (1.001e6, 1.9599663544442001), (1e8, 1.9599640082627668)] {
            assert!(close(t_inv(0.975, nu), t, 1e-11), "{nu}: {}", t_inv(0.975, nu));
        }
        for nu in [1e14, 1e300] { assert!(close(t_inv(0.975, nu), 1.959963984540054, 1e-12), "{nu}"); }
        assert!(close(t_cdf(2.0, 1e300), 0.9772498680518208, 1e-14));
        assert!(close(t_cdf(-50.0, 3.0), 8.808576020635987e-6, 1e-12));
        assert!(close(t_inv(1e-300, 1.0), -3.183098861837907e299, 1e-10), "{}", t_inv(1e-300, 1.0));
        assert!(t_inv(0.975, 0.001).is_infinite());
        assert!(close(gamma(0.5), 1.7724538509055159, 1e-14));
        assert!(close(gamma(4.5), 11.631728396567448, 1e-13));
        assert_eq!(gamma(6.0), 120.0);
        assert!(close(ln_gamma(100.0), 359.1342053695754, 1e-14));
        assert!(close(gamma(-1.5), 2.3632718012073548, 1e-13));
    }

    #[test]
    fn spread_and_quantiles() {
        assert!(close(variance(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]), 4.571428571428571, 1e-15));
        assert_eq!(quantile(&[1.0, 2.0, 3.0, 4.0], 0.25), 1.75);
        assert_eq!(quantile(&[1.0, 2.0, 3.0, 4.0], 0.5), 2.5);
        assert_eq!(quantile(&[7.0], 0.9), 7.0);
    }
}
