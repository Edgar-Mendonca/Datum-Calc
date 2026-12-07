//! Process and heat transfer (0.2.14): heat exchangers by the log-mean temperature difference (with the correction
//! for one shell pass) and by effectiveness and NTU, convection correlations for flow in tubes, across cylinders and
//! in natural convection, and the error function for transient conduction. Every function works element by element
//! over vectors; correlations refuse values outside the range they were fitted to, and say which.
use crate::eval::Val;
use crate::parse::{Error, Span};
use crate::units::{self, Dim, TEMP};

type R<T> = Result<T, Error>;
fn fail<T>(msg: impl Into<String>, at: Span) -> R<T> { Err(Error { msg: msg.into(), at }) }

const PLAIN: Dim = [0; 8];

/// The functions of this module: name, arguments, what it does (for help and the window's menus).
pub const FUNCTIONS: [(&str, &str); 15] = [
    ("lmtd(ΔT₁, ΔT₂)", "log-mean temperature difference of the two end differences of a heat exchanger"),
    ("lmtd_F(T₁, T₂, t₁, t₂)", "LMTD correction factor for one shell pass and an even number of tube passes: shell side T₁ → T₂, tube side t₁ → t₂"),
    ("eff_counter(NTU, Cr)", "effectiveness of a counterflow heat exchanger (Cr = C_min/C_max)"),
    ("eff_parallel(NTU, Cr)", "effectiveness of a parallel-flow heat exchanger"),
    ("eff_shell(NTU, Cr)", "effectiveness of a shell-and-tube heat exchanger: one shell pass, 2, 4 … tube passes"),
    ("eff_cross(NTU, Cr)", "effectiveness of a crossflow heat exchanger, both fluids unmixed (an approximate formula, good to a few per cent)"),
    ("ntu_counter(ε, Cr)", "NTU a counterflow heat exchanger needs for an effectiveness ε"),
    ("ntu_shell(ε, Cr)", "NTU a shell-and-tube heat exchanger (one shell pass) needs for an effectiveness ε"),
    ("nu_dittus(Re, Pr)", "Nusselt number in a tube, turbulent (Dittus–Boelter), the fluid heated; nu_dittus(Re, Pr, 0.3) cooled"),
    ("nu_gnielinski(Re, Pr)", "Nusselt number in a smooth tube, transitional and turbulent (Gnielinski)"),
    ("nu_cyl(Re, Pr)", "mean Nusselt number of a cylinder in crossflow (Churchill–Bernstein)"),
    ("nu_vplate(Ra, Pr)", "mean Nusselt number of a vertical plate in natural convection (Churchill–Chu)"),
    ("nu_hcyl(Ra, Pr)", "mean Nusselt number of a horizontal cylinder in natural convection (Churchill–Chu)"),
    ("erf(x)", "error function, for transient conduction: T in a semi-infinite solid"),
    ("erfc(x)", "complementary error function, 1 − erf(x)"),
];

pub fn is_fn(f: &str) -> bool { FUNCTIONS.iter().any(|x| x.0.split('(').next() == Some(f)) }

/// erf by its series below 2.5 and erfc by its continued fraction (Lentz) from 1.5, where 1 − erf would lose
/// figures: both to about 1e-15.
pub fn erf(x: f64) -> f64 { if x < 0.0 { -erf(-x) } else if x < 2.5 { erf_series(x) } else { 1.0 - erfc_cf(x) } }
pub fn erfc(x: f64) -> f64 { if x < 0.0 { 2.0 - erfc(-x) } else if x < 1.5 { 1.0 - erf_series(x) } else { erfc_cf(x) } }

fn erf_series(x: f64) -> f64 {
    // erf x = (2/√π) e^(−x²) Σ 2ⁿ x^(2n+1)/(1·3·…·(2n+1)): every term positive, so no cancellation.
    let (mut term, mut sum) = (x, x);
    for n in 1..200 {
        term *= 2.0 * x * x / (2 * n + 1) as f64;
        sum += term;
        if term < 1e-17 * sum { break; }
    }
    2.0 / std::f64::consts::PI.sqrt() * (-x * x).exp() * sum
}

fn erfc_cf(x: f64) -> f64 {
    // erfc x = e^(−x²)/√π · 1/(x + (1/2)/(x + 1/(x + (3/2)/(x + 2/(x + …))))), by the modified Lentz method.
    let tiny = 1e-300;
    let (mut f, mut c, mut d) = (x, x, 0.0);
    for n in 1..2000 {
        let a = n as f64 / 2.0;
        d = x + a * d;
        if d.abs() < tiny { d = tiny; }
        c = x + a / c;
        if c.abs() < tiny { c = tiny; }
        d = 1.0 / d;
        let delta = c * d;
        f *= delta;
        if (delta - 1.0).abs() < 1e-16 { break; }
    }
    (-x * x).exp() / std::f64::consts::PI.sqrt() / f
}

// Written with e^x − 1 and ln(1 + x) taken whole, so Cr near 1 and small NTU keep every figure.
fn eff_counter(ntu: f64, cr: f64) -> f64 {
    if cr == 1.0 { return ntu / (1.0 + ntu); }
    let em = (-ntu * (1.0 - cr)).exp_m1();
    -em / ((1.0 - cr) - cr * em)
}

fn eff_shell(ntu: f64, cr: f64) -> f64 {
    let s = (1.0 + cr * cr).sqrt();
    let em = -(-ntu * s).exp_m1();
    2.0 / (1.0 + cr + s * (2.0 - em) / em)
}

/// One of this module's functions, with its arguments worked out.
pub fn call(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let n = a.len();
    let want = |m: &[usize]| -> R<()> {
        if m.contains(&n) { Ok(()) } else { fail(format!("{f} takes {} value{}.", m.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" or "), if m == [1] { "" } else { "s" }), at) }
    };
    match f {
        "lmtd" => want(&[2])?,
        "lmtd_F" => want(&[4])?,
        "nu_dittus" => want(&[2, 3])?,
        "erf" | "erfc" => want(&[1])?,
        _ => want(&[2])?,
    }
    // Units: temperatures for lmtd and lmtd_F, plain numbers for the rest.
    for (k, v) in a.iter().enumerate() {
        if v.cx() || v.mat() { return fail(format!("{f}: each value is real, one or a vector of them."), at); }
        match f {
            "lmtd" => {
                if !units::same(&v.dim, &TEMP) { return fail("lmtd takes the two end temperature differences of the exchanger, in K (or °C differences).", at); }
                if v.abs { return fail("lmtd takes temperature differences: subtract the temperatures first (ΔT₁ = T_h,in − T_c,out for counterflow).", at); }
            }
            "lmtd_F" => {
                if !units::same(&v.dim, &TEMP) { return fail("lmtd_F takes the four temperatures: shell side in and out, tube side in and out.", at); }
                if v.abs != a[0].abs { return fail("lmtd_F takes four temperatures of the same kind: all in °C (or °F, K), not some of them differences.", at); }
            }
            _ => if !units::is_none(&v.dim) { return fail(format!("{f}: value {} is a plain number, not {}.", k + 1, units::label(&v.dim)), at); },
        }
    }
    let len = a.iter().filter(|v| v.vec).map(|v| v.v.len()).max();
    if let Some(m) = len {
        if a.iter().any(|v| v.many() && v.v.len() != m) { return fail(format!("{f}: the vectors given need the same length."), at); }
        if m == 0 { return fail(format!("{f}: a vector given is empty."), at); }
        if m > 100_000 { return fail(format!("{f} takes at most 100,000 values at once."), at); }
    }
    let x = |j: usize, k: usize| { let v = &a[j]; v.v[if v.many() { k } else { 0 }] };
    let mut res = Vec::with_capacity(len.unwrap_or(1));
    for k in 0..len.unwrap_or(1) {
        let range = |what: &str, v: f64, lo: f64, hi: f64, who: &str| -> R<()> {
            if v >= lo && v <= hi { Ok(()) } else { fail(format!("{f}: {what} = {} is outside the range of {who} ({} to {}).", fmt(v), fmt(lo), fmt(hi)), at) }
        };
        let cr = |j: usize| -> R<f64> { let c = x(j, k); if (0.0..=1.0).contains(&c) { Ok(c) } else { fail(format!("{f}: Cr = C_min/C_max is from 0 to 1, not {}.", fmt(c)), at) } };
        let ntu = || -> R<f64> { let v = x(0, k); if v >= 0.0 && v.is_finite() { Ok(v) } else { fail(format!("{f}: NTU is 0 or more."), at) } };
        let y = match f {
            "lmtd" => {
                let (d1, d2) = (x(0, k), x(1, k));
                if !(d1 > 0.0 && d2 > 0.0 || d1 < 0.0 && d2 < 0.0) {
                    return fail("lmtd: both end differences must be on the same side of zero: the streams cross, or touch, so this arrangement cannot transfer the heat.", at);
                }
                if d1 == d2 { d1 } else { (d1 - d2) / ((d1 - d2) / d2).ln_1p() }
            }
            "lmtd_F" => {
                let (t1, t2, c1, c2) = (x(0, k), x(1, k), x(2, k), x(3, k));
                if t1 == c1 { return fail("lmtd_F: the two inlets are at the same temperature: no heat flows.", at); }
                // The hotter stream cools and the colder warms, neither past the other's inlet.
                let ok = if t1 > c1 { t2 <= t1 && c2 >= c1 && t2 >= c1 && c2 <= t1 } else { t2 >= t1 && c2 <= c1 && t2 <= c1 && c2 >= t1 };
                if !ok { return fail("lmtd_F: these streams do not exchange heat with each other: the hotter one must cool and the colder one warm, neither past the other's inlet (shell T₁ → T₂, tube t₁ → t₂).", at); }
                // One stream at a constant temperature (a condenser or boiler): any arrangement is as good as counterflow.
                if c1 == c2 || t1 == t2 { res.push(1.0); continue; }
                let r = (t1 - t2) / (c2 - c1);
                let p = (c2 - c1) / (t1 - c1);
                let s = (r * r + 1.0).sqrt();
                let fv = if (r - 1.0).abs() < 1e-9 {
                    (p * std::f64::consts::SQRT_2 / (1.0 - p)) / ((2.0 - p * (2.0 - std::f64::consts::SQRT_2)) / (2.0 - p * (2.0 + std::f64::consts::SQRT_2))).ln()
                } else {
                    s / (r - 1.0) * ((1.0 - p) / (1.0 - p * r)).ln() / ((2.0 - p * (r + 1.0 - s)) / (2.0 - p * (r + 1.0 + s))).ln()
                };
                if !(fv > 0.0 && fv <= 1.0 + 1e-12) || !fv.is_finite() {
                    return fail(format!("lmtd_F: these temperatures (R = {}, P = {}) cannot be reached with one shell pass: use more shells in series.", fmt(r), fmt(p)), at);
                }
                fv.min(1.0)
            }
            "eff_counter" => eff_counter(ntu()?, cr(1)?),
            "eff_parallel" => { let (t, c) = (ntu()?, cr(1)?); -(-t * (1.0 + c)).exp_m1() / (1.0 + c) }
            "eff_shell" => { let (t, c) = (ntu()?, cr(1)?); if t == 0.0 { 0.0 } else { eff_shell(t, c) } }
            "eff_cross" => {
                let (t, c) = (ntu()?, cr(1)?);
                if c == 0.0 { -(-t).exp_m1() } else { -((1.0 / c) * t.powf(0.22) * (-c * t.powf(0.78)).exp_m1()).exp_m1() }
            }
            "ntu_counter" | "ntu_shell" => {
                let (e, c) = (x(0, k), cr(1)?);
                // Counterflow approaches ε = 1 at any Cr as NTU grows; one shell pass approaches 2/(1 + Cr + √(1 + Cr²)).
                let top = if f == "ntu_counter" { 1.0 } else { 2.0 / (1.0 + c + (1.0 + c * c).sqrt()) };
                if !(e >= 0.0 && e < top) { return fail(format!("{f}: ε = {} cannot be reached at Cr = {}: the most is {}.", fmt(e), fmt(c), fmt(top)), at); }
                if e == 0.0 { 0.0 } else if f == "ntu_counter" {
                    if c == 1.0 { e / (1.0 - e) } else { (e * (1.0 - c) / (e * c - 1.0)).ln_1p() / (c - 1.0) }
                } else {
                    let s = (1.0 + c * c).sqrt();
                    let ee = (2.0 / e - (1.0 + c)) / s;
                    -((ee - 1.0) / (ee + 1.0)).ln() / s
                }
            }
            "nu_dittus" => {
                let (re, pr) = (x(0, k), x(1, k));
                range("Re", re, 1e4, f64::INFINITY, "the Dittus–Boelter equation")?;
                range("Pr", pr, 0.6, 160.0, "the Dittus–Boelter equation")?;
                let nexp = if n == 3 { x(2, k) } else { 0.4 };
                let nexp = if (nexp - 0.4).abs() < 1e-9 { 0.4 } else if (nexp - 0.3).abs() < 1e-9 { 0.3 } else { f64::NAN };
                if nexp.is_nan() { return fail("nu_dittus: the exponent of Pr is 0.4 (fluid heated) or 0.3 (fluid cooled).", at); }
                0.023 * re.powf(0.8) * pr.powf(nexp)
            }
            "nu_gnielinski" => {
                let (re, pr) = (x(0, k), x(1, k));
                range("Re", re, 3000.0, 5e6, "the Gnielinski equation")?;
                range("Pr", pr, 0.5, 2000.0, "the Gnielinski equation")?;
                let fr = (0.790 * re.ln() - 1.64).powi(-2);
                (fr / 8.0) * (re - 1000.0) * pr / (1.0 + 12.7 * (fr / 8.0).sqrt() * (pr.powf(2.0 / 3.0) - 1.0))
            }
            "nu_cyl" => {
                let (re, pr) = (x(0, k), x(1, k));
                if !(re > 0.0 && pr > 0.0) { return fail("nu_cyl: Re and Pr are above zero.", at); }
                range("Re·Pr", re * pr, 0.2, f64::INFINITY, "the Churchill–Bernstein equation")?;
                0.3 + 0.62 * re.sqrt() * pr.powf(1.0 / 3.0) / (1.0 + (0.4 / pr).powf(2.0 / 3.0)).powf(0.25) * (1.0 + (re / 282_000.0).powf(5.0 / 8.0)).powf(0.8)
            }
            "nu_vplate" | "nu_hcyl" => {
                let (ra, pr) = (x(0, k), x(1, k));
                if pr.is_nan() || pr <= 0.0 { return fail(format!("{f}: Pr is above zero."), at); }
                let (c0, c1, hi) = if f == "nu_vplate" { (0.825, 0.492, 1e12) } else { (0.60, 0.559, 1e12) };
                range("Ra", ra, if f == "nu_hcyl" { 1e-5 } else { 0.0 }, hi, "the Churchill–Chu equation")?;
                (c0 + 0.387 * ra.powf(1.0 / 6.0) / (1.0 + (c1 / pr).powf(9.0 / 16.0)).powf(8.0 / 27.0)).powi(2)
            }
            "erf" => erf(x(0, k)),
            "erfc" => erfc(x(0, k)),
            _ => return fail(format!("{f} is not a heat-transfer function."), at),
        };
        if !y.is_finite() { return fail(format!("{f}: the result is not finite for these values."), at); }
        res.push(y);
    }
    let dim = if f == "lmtd" { TEMP } else { PLAIN };
    Ok(Val { v: res, dim, vec: len.is_some(), ..Default::default() })
}

/// A number for a message: up to six figures.
fn fmt(x: f64) -> String {
    if x.is_infinite() { return "∞".into(); }
    let t = format!("{:.6}", x);
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if x.abs() >= 1e6 { format!("{x:e}") } else { t.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn error_function() {
        // scipy.special: erf(0.5) = 0.5204998778130465, erf(2) = 0.9953222650189527, erfc(3) = 2.209049699858544e-05,
        // erfc(6) = 2.151973671249892e-17, erf(2.4999) and erf(2.5001) either side of the switch.
        assert!((erf(0.5) - 0.520_499_877_813_046_5).abs() < 1e-15);
        assert!((erf(2.0) - 0.995_322_265_018_952_7).abs() < 1e-15);
        assert!((erfc(3.0) / 2.209_049_699_858_544e-5 - 1.0).abs() < 1e-13);
        assert!((erfc(6.0) / 2.151_973_671_249_892e-17 - 1.0).abs() < 1e-13);
        assert!((erf(-0.5) + erf(0.5)).abs() < 1e-16 && (erfc(-1.0) - (2.0 - erfc(1.0))).abs() < 1e-16);
    }
}
