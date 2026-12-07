//! Pumps and fluids (0.2.13): pipe friction and flow, pump specific speeds, orifice-plate flow measurement by
//! ISO 5167-2 and the pressure-wave speed in a pipe. Every function takes values with units and works element by
//! element over vectors (a flow range gives a system curve); results carry their units.
use crate::eval::Val;
use crate::parse::{Error, Span};
use crate::units::{self, Dim};
use std::f64::consts::PI;

type R<T> = Result<T, Error>;
fn fail<T>(msg: impl Into<String>, at: Span) -> R<T> { Err(Error { msg: msg.into(), at }) }

const PLAIN: Dim = [0; 8];
const LEN: Dim = [1, 0, 0, 0, 0, 0, 0, 0];
const FLOW: Dim = [3, 0, -1, 0, 0, 0, 0, 0];
const PRESS: Dim = [-1, 1, -2, 0, 0, 0, 0, 0];
const DENS: Dim = [-3, 1, 0, 0, 0, 0, 0, 0];
const VISC: Dim = [-1, 1, -1, 0, 0, 0, 0, 0];
const MFLOW: Dim = [0, 1, -1, 0, 0, 0, 0, 0];
const SPEED: Dim = [1, 0, -1, 0, 0, 0, 0, 0];
const FREQ: Dim = [0, 0, -1, 0, 0, 0, 0, 0];
const G: f64 = 9.806_65;
/// Laminar flow in a pipe up to this Reynolds number.
const RE_LAM: f64 = 2300.0;

/// The functions of this module: name, arguments, what it does (for help and the window's menus).
pub const FUNCTIONS: [(&str, &str); 10] = [
    ("fdarcy(Re, rr)", "Darcy friction factor for a Reynolds number and relative roughness ε/D: 64/Re when laminar (Re ≤ 2300), else Colebrook–White solved exactly"),
    ("pipe_dp(Q, D, L, ε, ρ, μ)", "pressure drop of a flow Q in a straight pipe (Darcy–Weisbach with fdarcy)"),
    ("pipe_q(Δp, D, L, ε, ρ, μ)", "flow through a straight pipe for a pressure drop: pipe_dp the other way round"),
    ("ns(Q, H, n)", "pump specific speed, dimensionless: ω√Q/(gH)^¾ at the best efficiency point (per impeller stage and eye)"),
    ("nss(Q, NPSHr, n)", "suction specific speed, dimensionless: ω√Q/(g·NPSHr)^¾"),
    ("orifice_C(β, Re, D)", "discharge coefficient of an orifice plate with flange tappings (ISO 5167-2, Reader-Harris/Gallagher)"),
    ("orifice_eps(β, Δp, p₁, κ)", "expansibility factor of an orifice plate for a gas (ISO 5167-2); 1 for a liquid"),
    ("orifice_m(d, D, Δp, ρ, μ)", "mass flow through an orifice plate with flange tappings (ISO 5167-2), the coefficient found with the flow; orifice_m(d, D, Δp, ρ, μ, p₁, κ) for a gas"),
    ("wavespeed(K, ρ, D, e, E)", "speed of a pressure wave in a liquid-filled pipe with elastic walls (Korteweg): for water hammer, Δp = ρ·a·Δv"),
    ("fhead(Q, D, L, ε, ν)", "friction head loss of a flow Q in a straight pipe from the kinematic viscosity ν"),
];

pub fn is_fn(f: &str) -> bool { FUNCTIONS.iter().any(|x| x.0.split('(').next() == Some(f)) }

/// The Darcy friction factor: 64/Re laminar, else Colebrook–White 1/√f = −2 log₁₀(rr/3.7 + 2.51/(Re√f)) by Newton.
pub fn fdarcy(re: f64, rr: f64) -> Option<f64> {
    if !(re > 0.0 && re.is_finite() && rr >= 0.0 && rr.is_finite()) { return None; }
    if re <= RE_LAM { return Some(64.0 / re); }
    // x = 1/√f solves g(x) = x + 2 log₁₀(rr/3.7 + 2.51x/Re) = 0; g is increasing, so Newton from a start above the root.
    let mut x = 8.0f64.max(-2.0 * (rr / 3.7 + 5.74 / re.powf(0.9)).log10());
    for _ in 0..100 {
        let a = rr / 3.7 + 2.51 * x / re;
        let g = x + 2.0 * a.log10();
        let dg = 1.0 + 2.0 * 2.51 / (re * a * std::f64::consts::LN_10);
        let nx = x - g / dg;
        if !nx.is_finite() || nx <= 0.0 { return None; }
        if (nx - x).abs() <= 1e-15 * nx { x = nx; break; }
        x = nx;
    }
    Some(1.0 / (x * x))
}

/// The velocity in a pipe for a pressure drop per length and density: laminar by Hagen–Poiseuille, turbulent by the
/// Colebrook equation rearranged, v = −2G log₁₀(ε/3.7D + 2.51μ/(ρDG)) with G = √(2DΔp/(ρL)) = v√f. The friction
/// factor jumps at Re 2300 (64/Re below, Colebrook above), so a band of pressure drops has no flow of its own: there
/// the flow is held at Re 2300, and the curve of flow against pressure drop never goes back.
fn pipe_v(dp: f64, d: f64, l: f64, eps: f64, rho: f64, mu: f64) -> f64 {
    let vl = dp * d * d / (32.0 * mu * l);
    if rho * vl * d / mu <= RE_LAM { return vl; }
    let g = (2.0 * d * dp / (rho * l)).sqrt();
    let vt = -2.0 * g * (eps / (3.7 * d) + 2.51 * mu / (rho * d * g)).log10();
    vt.max(RE_LAM * mu / (rho * d))
}

/// The discharge coefficient of ISO 5167-2:2003 (5.3.2.1), flange tappings (L1 = L2' = 25.4 mm/D).
pub fn orifice_c(beta: f64, re: f64, d_pipe: f64) -> f64 {
    let l = 0.0254 / d_pipe;
    let a = (19_000.0 * beta / re).powf(0.8);
    let m2 = 2.0 * l / (1.0 - beta);
    let b4 = beta.powi(4);
    let mut c = 0.5961 + 0.0261 * beta * beta - 0.216 * beta.powi(8) + 0.000_521 * (1e6 * beta / re).powf(0.7)
        + (0.0188 + 0.0063 * a) * beta.powf(3.5) * (1e6 / re).powf(0.3)
        + (0.043 + 0.080 * (-10.0 * l).exp() - 0.123 * (-7.0 * l).exp()) * (1.0 - 0.11 * a) * b4 / (1.0 - b4)
        - 0.031 * (m2 - 0.8 * m2.powf(1.1)) * beta.powf(1.3);
    if d_pipe < 0.071_12 { c += 0.011 * (0.75 - beta) * (2.8 - d_pipe / 0.0254); }
    c
}

/// The expansibility of ISO 5167-2:2003 (5.3.2.2): 1 − (0.351 + 0.256β⁴ + 0.93β⁸)[1 − (p₂/p₁)^(1/κ)].
pub fn orifice_e(beta: f64, dp: f64, p1: f64, kappa: f64) -> f64 {
    1.0 - (0.351 + 0.256 * beta.powi(4) + 0.93 * beta.powi(8)) * (1.0 - ((p1 - dp) / p1).powf(1.0 / kappa))
}

/// The limits of ISO 5167-2 (5.3.1) for flange tappings; the message when outside them.
fn orifice_limits(beta: f64, re: f64, d_pipe: f64) -> Option<String> {
    if !(0.1..=0.75).contains(&beta) { return Some(format!("β = {beta:.4} is outside ISO 5167-2 (0.1 to 0.75).")); }
    if !(0.05..=1.0).contains(&d_pipe) { return Some(format!("D = {:.1} mm is outside ISO 5167-2 (50 mm to 1000 mm).", d_pipe * 1000.0)); }
    if beta * d_pipe < 0.0125 { return Some(format!("d = {:.2} mm is below ISO 5167-2's 12.5 mm.", beta * d_pipe * 1000.0)); }
    let min = 5000.0f64.max(170.0 * beta * beta * d_pipe * 1000.0);
    if re < min { return Some(format!("Re_D = {re:.0} is below ISO 5167-2's {min:.0} for flange tappings at this β and D.")); }
    None
}

/// The values of argument k (one, or one per element of a vector), after checking its units.
struct Arg<'a> { v: &'a Val, name: &'static str }

fn check(a: &Val, dim: &Dim, what: &str, f: &str, at: Span) -> R<()> {
    if a.cx() || a.mat() { return fail(format!("{f}: {what} is one real value or a vector of them."), at); }
    if a.abs { return fail(format!("{f}: {what} cannot be a temperature in °C or °F."), at); }
    if !units::same(&a.dim, dim) { return fail(format!("{f}: {what} needs units of {}, not {}.", units::label(dim), units::label(&a.dim)), at); }
    Ok(())
}

/// A frequency of rotation as ω in rad/s: rpm and rad/s as they are, Hz (cycles a second) times 2π.
fn omega(v: &Val, k: usize) -> f64 { let x = v.v[if v.many() { k } else { 0 }]; if v.w || v.dim[7] != 0 { x } else { 2.0 * PI * x } }

/// One of this module's functions, with its arguments worked out.
pub fn call(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let n = a.len();
    let want = |m: &[usize]| -> R<()> {
        if m.contains(&n) { Ok(()) } else { fail(format!("{f} takes {} values.", m.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" or ")), at) }
    };
    // Units of each argument, and of the result.
    let (dims, names, out): (Vec<Dim>, Vec<&'static str>, Dim) = match f {
        "fdarcy" => { want(&[2])?; (vec![PLAIN, PLAIN], vec!["Re", "the relative roughness ε/D"], PLAIN) }
        "pipe_dp" => { want(&[6])?; (vec![FLOW, LEN, LEN, LEN, DENS, VISC], vec!["Q", "D", "L", "ε", "ρ", "μ"], PRESS) }
        "pipe_q" => { want(&[6])?; (vec![PRESS, LEN, LEN, LEN, DENS, VISC], vec!["Δp", "D", "L", "ε", "ρ", "μ"], FLOW) }
        "fhead" => { want(&[5])?; (vec![FLOW, LEN, LEN, LEN, [2, 0, -1, 0, 0, 0, 0, 0]], vec!["Q", "D", "L", "ε", "ν"], LEN) }
        "ns" | "nss" => { want(&[3])?; (vec![FLOW, LEN, FREQ], vec!["Q", if f == "ns" { "H" } else { "NPSHr" }, "the speed n"], PLAIN) }
        "orifice_C" => { want(&[3])?; (vec![PLAIN, PLAIN, LEN], vec!["β", "Re_D", "D"], PLAIN) }
        "orifice_eps" => { want(&[4])?; (vec![PLAIN, PRESS, PRESS, PLAIN], vec!["β", "Δp", "p₁", "κ"], PLAIN) }
        "orifice_m" => { want(&[5, 7])?; (vec![LEN, LEN, PRESS, DENS, VISC, PRESS, PLAIN], vec!["d", "D", "Δp", "ρ", "μ", "p₁", "κ"], MFLOW) }
        "wavespeed" => { want(&[5])?; (vec![PRESS, DENS, LEN, LEN, PRESS], vec!["K", "ρ", "D", "e", "E"], SPEED) }
        _ => return fail(format!("{f} is not a pumps-and-fluids function."), at),
    };
    let args: Vec<Arg> = a.iter().zip(&names).map(|(v, name)| Arg { v, name }).collect();
    for (k, x) in args.iter().enumerate() {
        // A speed of rotation may be in rpm, rad/s or Hz; the rest as listed.
        if (f == "ns" || f == "nss") && k == 2 {
            if x.v.cx() || x.v.mat() || !units::same(&x.v.dim, &FREQ) { return fail(format!("{f}: the speed n is a frequency of rotation, such as 1450 rpm."), at); }
            continue;
        }
        check(x.v, &dims[k], x.name, f, at)?;
    }
    // Element by element: every vector the same length, single values repeated.
    let len = a.iter().filter(|v| v.vec).map(|v| v.v.len()).max();
    if let Some(m) = len {
        if a.iter().any(|v| v.many() && v.v.len() != m) { return fail(format!("{f}: the vectors given need the same length."), at); }
        if m == 0 { return fail(format!("{f}: a vector given is empty."), at); }
        if m > 100_000 { return fail(format!("{f} takes at most 100,000 values at once."), at); }
    }
    let x = |j: usize, k: usize| { let v = &a[j]; v.v[if v.many() { k } else { 0 }] };
    let mut res = Vec::with_capacity(len.unwrap_or(1));
    for k in 0..len.unwrap_or(1) {
        let pos = |j: usize, what: &str| -> R<f64> { let v = x(j, k); if v > 0.0 && v.is_finite() { Ok(v) } else { fail(format!("{f}: {what} must be above zero."), at) } };
        let y = match f {
            "fdarcy" => {
                let (re, rr) = (pos(0, "Re")?, x(1, k));
                if !(0.0..0.5).contains(&rr) { return fail("fdarcy: the relative roughness ε/D is from 0 to below 0.5.", at); }
                fdarcy(re, rr).map_or_else(|| fail("fdarcy: no friction factor for these values.", at), Ok)?
            }
            "pipe_dp" | "fhead" => {
                let (q, d, l) = (x(0, k), pos(1, "D")?, pos(2, "L")?);
                let eps = x(3, k);
                if !(eps >= 0.0 && eps < 0.5 * d) { return fail(format!("{f}: the roughness ε is from 0 to below half the diameter."), at); }
                let area = PI * d * d / 4.0;
                let v = q.abs() / area;
                // ρ and μ, or the kinematic viscosity ν alone for a head.
                let (rho, nu) = if f == "pipe_dp" { let rho = pos(4, "ρ")?; (rho, pos(5, "μ")? / rho) } else { (1.0, pos(4, "ν")?) };
                if v == 0.0 { 0.0 } else {
                    let fr = fdarcy(v * d / nu, eps / d).map_or_else(|| fail(format!("{f}: no friction factor for these values."), at), Ok)?;
                    // A flow in reverse loses pressure the other way.
                    let h = fr * l / d * v * v / 2.0;
                    q.signum() * if f == "pipe_dp" { rho * h } else { h / G }
                }
            }
            "pipe_q" => {
                let (dp, d, l, rho, mu) = (x(0, k), pos(1, "D")?, pos(2, "L")?, pos(4, "ρ")?, pos(5, "μ")?);
                let eps = x(3, k);
                if !(eps >= 0.0 && eps < 0.5 * d) { return fail("pipe_q: the roughness ε is from 0 to below half the diameter.", at); }
                if dp == 0.0 { 0.0 } else { dp.signum() * pipe_v(dp.abs(), d, l, eps, rho, mu) * PI * d * d / 4.0 }
            }
            "ns" | "nss" => {
                let (q, h) = (pos(0, "Q")?, pos(1, if f == "ns" { "H" } else { "NPSHr" })?);
                let w = omega(&a[2], k);
                if w.is_nan() || w <= 0.0 { return fail(format!("{f}: the speed n must be above zero."), at); }
                w * q.sqrt() / (G * h).powf(0.75)
            }
            "orifice_C" => {
                let (beta, re, d) = (pos(0, "β")?, pos(1, "Re_D")?, pos(2, "D")?);
                if let Some(m) = orifice_limits(beta, re, d) { return fail(m, at); }
                orifice_c(beta, re, d)
            }
            "orifice_eps" => {
                let (beta, dp, p1, kappa) = (pos(0, "β")?, x(1, k), pos(2, "p₁")?, pos(3, "κ")?);
                if !(1.0..=2.0).contains(&kappa) { return fail(format!("orifice_eps: κ = {kappa} is not a ratio of specific heats (1 to 5/3 for gases)."), at); }
                if !(0.1..=0.75).contains(&beta) { return fail(format!("orifice_eps: β = {beta:.4} is outside ISO 5167-2 (0.1 to 0.75)."), at); }
                if dp.is_nan() || dp < 0.0 { return fail("orifice_eps: Δp is 0 or more.", at); }
                // ISO 5167-2 holds for p₂/p₁ ≥ 0.75.
                if (p1 - dp) / p1 < 0.75 { return fail(format!("orifice_eps: p₂/p₁ = {:.3} is below ISO 5167-2's 0.75: the pressure drop is too large for the plate.", (p1 - dp) / p1), at); }
                orifice_e(beta, dp, p1, kappa)
            }
            "orifice_m" => {
                let (dd, dp_pipe, rho, mu) = (pos(0, "d")?, pos(1, "D")?, pos(3, "ρ")?, pos(4, "μ")?);
                let dp = x(2, k);
                if dp.is_nan() || dp < 0.0 { return fail("orifice_m: Δp is 0 or more.", at); }
                let beta = dd / dp_pipe;
                let e = if n == 7 {
                    let (p1, kappa) = (pos(5, "p₁")?, pos(6, "κ")?);
                    if !(1.0..=2.0).contains(&kappa) { return fail(format!("orifice_m: κ = {kappa} is not a ratio of specific heats (1 to 5/3 for gases)."), at); }
                    if (p1 - dp) / p1 < 0.75 { return fail(format!("orifice_m: p₂/p₁ = {:.3} is below ISO 5167-2's 0.75: the pressure drop is too large for the plate.", (p1 - dp) / p1), at); }
                    orifice_e(beta, dp, p1, kappa)
                } else { 1.0 };
                let b4 = beta.powi(4);
                if !(0.1..=0.75).contains(&beta) { return fail(format!("orifice_m: β = d/D = {beta:.4} is outside ISO 5167-2 (0.1 to 0.75)."), at); }
                // No pressure difference, no flow (a curve from 0 kPa starts at 0).
                if dp == 0.0 { res.push(0.0); continue; }
                let flow = |c: f64| c / (1.0 - b4).sqrt() * e * PI / 4.0 * dd * dd * (2.0 * dp * rho).sqrt();
                // The coefficient depends on Re_D, which depends on the flow: iterate from C = 0.6 to a fixed point.
                let mut c = 0.6;
                for _ in 0..100 {
                    let nc = orifice_c(beta, 4.0 * flow(c) / (PI * mu * dp_pipe), dp_pipe);
                    if (nc - c).abs() <= 1e-14 { c = nc; break; }
                    c = nc;
                }
                let qm = flow(c);
                if let Some(m) = orifice_limits(beta, 4.0 * qm / (PI * mu * dp_pipe), dp_pipe) { return fail(format!("orifice_m: {m}"), at); }
                qm
            }
            "wavespeed" => {
                let (kf, rho, d, e, ew) = (pos(0, "K")?, pos(1, "ρ")?, pos(2, "D")?, pos(3, "e")?, pos(4, "E")?);
                ((kf / rho) / (1.0 + kf * d / (ew * e))).sqrt()
            }
            _ => unreachable!(),
        };
        if !y.is_finite() { return fail(format!("{f}: the result is not finite for these values."), at); }
        res.push(y);
    }
    Ok(Val { v: res, dim: out, vec: len.is_some(), ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colebrook_and_its_inverse() {
        // Colebrook solved by scipy's brentq: smooth pipe at Re 1e5, f = 0.0179897731; ε/D = 0.001 at Re 1e6, f = 0.0199434658.
        assert!((fdarcy(1e5, 0.0).unwrap() / 0.017_989_773_084_273_84 - 1.0).abs() < 1e-12);
        assert!((fdarcy(1e6, 0.001).unwrap() / 0.019_943_465_840_476_796 - 1.0).abs() < 1e-12);
        assert_eq!(fdarcy(1000.0, 0.01), Some(0.064));
        // pipe_v inverts Darcy–Weisbach with the same friction factor.
        let (d, l, eps, rho, mu) = (0.1, 100.0, 4.5e-5, 998.0, 1.0e-3);
        for v in [0.01, 0.5, 2.0, 7.0] {
            let f = fdarcy(rho * v * d / mu, eps / d).unwrap();
            let dp = f * l / d * rho * v * v / 2.0;
            assert!((pipe_v(dp, d, l, eps, rho, mu) / v - 1.0).abs() < 1e-12, "{v}");
        }
    }
}
