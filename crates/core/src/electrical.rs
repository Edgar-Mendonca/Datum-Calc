//! Electrical (0.2.15): conductor resistance at temperature (the resistivities of IEC 60028 and IEC 60889; IEC 60228's
//! tabulated maxima per size are a little higher), voltage drop, power-factor correction, short-circuit
//! currents by IEC 60909 (initial symmetrical current, peak current, transformer impedance), the adiabatic minimum
//! cross-section, symmetrical components, line inductance and capacitance, and synchronous speed. Values carry their
//! units; impedances may be complex (R + jX); the real-valued functions work element by element over vectors.
use crate::eval::Val;
use crate::parse::{Error, Span};
use crate::units::{self, Dim, TEMP};
use std::f64::consts::PI;

type R<T> = Result<T, Error>;
fn fail<T>(msg: impl Into<String>, at: Span) -> R<T> { Err(Error { msg: msg.into(), at }) }

const PLAIN: Dim = [0; 8];
const LEN: Dim = [1, 0, 0, 0, 0, 0, 0, 0];
const AREA: Dim = [2, 0, 0, 0, 0, 0, 0, 0];
const TIME: Dim = [0, 0, 1, 0, 0, 0, 0, 0];
const FREQ: Dim = [0, 0, -1, 0, 0, 0, 0, 0];
const ANGVEL: Dim = [0, 0, -1, 0, 0, 0, 0, 1];
const AMP: Dim = [0, 0, 0, 0, 1, 0, 0, 0];
const VOLT: Dim = [2, 1, -3, 0, -1, 0, 0, 0];
const OHM: Dim = [2, 1, -3, 0, -2, 0, 0, 0];
const OHM_M: Dim = [1, 1, -3, 0, -2, 0, 0, 0];
const POWER: Dim = [2, 1, -3, 0, 0, 0, 0, 0];
const HENRY_M: Dim = [1, 1, -2, 0, -2, 0, 0, 0];
const FARAD_M: Dim = [-3, -1, 4, 0, 2, 0, 0, 0];
const MU0: f64 = 1.256_637_062_12e-6;
const EPS0: f64 = 8.854_187_818_8e-12;

/// The functions of this module: name, arguments, what it does (for help and the window's menus).
pub const FUNCTIONS: [(&str, &str); 14] = [
    ("r_cu(L, A, T)", "DC resistance of a copper conductor of length L and cross-section A at temperature T (annealed copper, IEC 60028: 1/58 Ω·mm²/m at 20 °C, α 0.00393/K)"),
    ("r_al(L, A, T)", "DC resistance of an aluminium conductor (IEC 60889: 0.028264 Ω·mm²/m at 20 °C, α 0.00403/K)"),
    ("vdrop3(I, L, R', X', pf)", "voltage drop, line to line, of a three-phase circuit: √3·I·L·(R'cos φ + X'sin φ), R' and X' per length"),
    ("vdrop1(I, L, R', X', pf)", "voltage drop of a single-phase circuit, out and back: 2·I·L·(R'cos φ + X'sin φ)"),
    ("q_pfc(P, pf₁, pf₂)", "reactive power of capacitors to raise the power factor of a load P from pf₁ to pf₂"),
    ("z_tr(U, S, uk)", "impedance of a transformer from its short-circuit voltage uk (a fraction or %), on the side of voltage U"),
    ("isc3(U, Z)", "initial symmetrical short-circuit current of a three-phase fault, IEC 60909: c·U/(√3·|Z|) with c = 1.1; isc3(U, Z, c) with another c"),
    ("ipeak(Ik, Z)", "peak short-circuit current, IEC 60909: κ·√2·Ik with κ = 1.02 + 0.98·e^(−3R/X) of the impedance Z = R + jX"),
    ("s_min(I, t, k)", "least cross-section to carry a fault current I for t seconds (adiabatic): √(I²t)/k, k a plain number, the tabulated value in A·√s/mm² (115 for copper with PVC, 143 with XLPE)"),
    ("symcomp(Va, Vb, Vc)", "symmetrical components [zero, positive, negative] of three phasors (Fortescue)"),
    ("phases(V0, V1, V2)", "the three phasors [a, b, c] from their symmetrical components"),
    ("l_line(D, r)", "inductance per length of a transposed three-phase line: conductor spacing D (geometric mean), radius r"),
    ("c_line(D, r)", "capacitance per length to neutral of a transposed three-phase line"),
    ("n_sync(f, p)", "synchronous speed of a machine with p poles on a supply of frequency f"),
];

pub fn is_fn(f: &str) -> bool { FUNCTIONS.iter().any(|x| x.0.split('(').next() == Some(f)) }

type C = (f64, f64);
fn cmul(a: C, b: C) -> C { (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0) }
fn cadd(a: C, b: C) -> C { (a.0 + b.0, a.1 + b.1) }

/// A phasor from a value: one complex number.
fn phasor(v: &Val, f: &str, at: Span) -> R<C> {
    if v.many() || v.mat() { return fail(format!("{f} takes three single phasors, such as 230 V∠0°."), at); }
    if v.abs { return fail(format!("{f} works on electrical quantities, not temperatures."), at); }
    Ok((v.x(), v.im.first().copied().unwrap_or(0.0)))
}

/// A complex vector of three, with the given units.
fn three(c: [C; 3], dim: Dim) -> Val {
    let tidy = |x: f64, big: f64| if x.abs() <= 1e-13 * big { 0.0 } else { x };
    let big = c.iter().fold(0.0f64, |m, z| m.max(z.0.hypot(z.1)));
    let re: Vec<f64> = c.iter().map(|z| tidy(z.0, big)).collect();
    let im: Vec<f64> = c.iter().map(|z| tidy(z.1, big)).collect();
    let cx = im.iter().any(|x| *x != 0.0);
    Val { v: re, im: if cx { im } else { vec![] }, dim, vec: true, ..Default::default() }
}

/// A frequency in cycles a second (rad/s and rpm divided by 2π, as everywhere on the sheet).
fn hz(v: &Val, k: usize) -> f64 { let x = v.v[if v.many() { k } else { 0 }]; if v.w || v.dim[7] != 0 { x / (2.0 * PI) } else { x } }

/// One of this module's functions, with its arguments worked out.
pub fn call(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let n = a.len();
    let want = |m: &[usize]| -> R<()> {
        if m.contains(&n) { Ok(()) } else { fail(format!("{f} takes {} values.", m.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" or ")), at) }
    };
    let a120: C = (-0.5, 3f64.sqrt() / 2.0);
    let a240: C = (-0.5, -3f64.sqrt() / 2.0);
    match f {
        // Phasors: complex single values.
        "symcomp" | "phases" => {
            want(&[3])?;
            let p: Vec<C> = a.iter().map(|v| phasor(v, f, at)).collect::<R<_>>()?;
            if !units::same(&a[0].dim, &a[1].dim) || !units::same(&a[0].dim, &a[2].dim) { return fail(format!("{f}: the three phasors need the same units."), at); }
            let r = if f == "symcomp" {
                // Each divided by 3 before adding, so phasors near the largest number do not overflow.
                let s = |x: C, y: C, z: C| { let t = |c: C| (c.0 / 3.0, c.1 / 3.0); cadd(cadd(t(x), t(y)), t(z)) };
                [s(p[0], p[1], p[2]), s(p[0], cmul(a120, p[1]), cmul(a240, p[2])), s(p[0], cmul(a240, p[1]), cmul(a120, p[2]))]
            } else {
                [cadd(cadd(p[0], p[1]), p[2]), cadd(cadd(p[0], cmul(a240, p[1])), cmul(a120, p[2])), cadd(cadd(p[0], cmul(a120, p[1])), cmul(a240, p[2]))]
            };
            if r.iter().any(|z| !z.0.is_finite() || !z.1.is_finite()) { return fail(format!("{f}: the result is too large to give."), at); }
            return Ok(three(r, a[0].dim));
        }
        // Short circuit: an impedance that may be complex.
        "isc3" | "ipeak" => {
            want(if f == "isc3" { &[2, 3] } else { &[2] })?;
            let (u, z) = (&a[0], &a[1]);
            if u.many() || z.many() || u.mat() || z.mat() { return fail(format!("{f} takes single values."), at); }
            if !units::same(&z.dim, &OHM) { return fail(format!("{f}: Z is an impedance in Ω (R + jX), not {}.", units::label(&z.dim)), at); }
            let (r, x) = (z.x(), z.im.first().copied().unwrap_or(0.0));
            if f == "isc3" {
                if !units::same(&u.dim, &VOLT) || u.cx() { return fail("isc3: U is the nominal line-to-line voltage, such as 400 V.", at); }
                let c = match a.get(2) {
                    Some(c) if units::is_none(&c.dim) && !c.many() && !c.cx() && (0.9..=1.2).contains(&c.x()) => c.x(),
                    Some(_) => return fail("isc3: the voltage factor c is a plain number from 0.9 to 1.2 (IEC 60909: 1.05 or 1.10 for the largest current at low voltage, 0.95 for the smallest).", at),
                    None => 1.1,
                };
                let m = r.hypot(x);
                if m.is_nan() || m <= 0.0 { return fail("isc3: the impedance to the fault must be above zero.", at); }
                if u.x().is_nan() || u.x() <= 0.0 { return fail("isc3: U is the nominal voltage, above zero.", at); }
                let ik = c * u.x() / (3f64.sqrt() * m);
                if !ik.is_finite() { return fail("isc3: the result is too large to give.", at); }
                return Ok(Val::num(ik, AMP));
            }
            if !units::same(&u.dim, &AMP) || u.cx() { return fail("ipeak: Ik is the initial symmetrical short-circuit current, such as 25 kA.", at); }
            if x.is_nan() || x <= 0.0 || r < 0.0 { return fail("ipeak: Z = R + jX needs a reactance X above zero and R of 0 or more: κ comes from R/X.", at); }
            if u.x().is_nan() || u.x() < 0.0 { return fail("ipeak: Ik is 0 or more.", at); }
            let kappa = 1.02 + 0.98 * (-3.0 * r / x).exp();
            let ip = kappa * 2f64.sqrt() * u.x();
            if !ip.is_finite() { return fail("ipeak: the result is too large to give.", at); }
            return Ok(Val::num(ip, AMP));
        }
        _ => {}
    }
    // The rest: real values, element by element.
    let (dims, names, out): (Vec<Dim>, Vec<&str>, Dim) = match f {
        "r_cu" | "r_al" => { want(&[3])?; (vec![LEN, AREA, TEMP], vec!["L", "A", "T"], OHM) }
        "vdrop3" | "vdrop1" => { want(&[5])?; (vec![AMP, LEN, OHM_M, OHM_M, PLAIN], vec!["I", "L", "R'", "X'", "pf"], VOLT) }
        "q_pfc" => { want(&[3])?; (vec![POWER, PLAIN, PLAIN], vec!["P", "pf₁", "pf₂"], POWER) }
        "z_tr" => { want(&[3])?; (vec![VOLT, POWER, PLAIN], vec!["U", "S", "uk"], OHM) }
        "s_min" => { want(&[3])?; (vec![AMP, TIME, PLAIN], vec!["I", "t", "k"], AREA) }
        "l_line" | "c_line" => { want(&[2])?; (vec![LEN, LEN], vec!["D", "r"], if f == "l_line" { HENRY_M } else { FARAD_M }) }
        "n_sync" => { want(&[2])?; (vec![FREQ, PLAIN], vec!["f", "p"], ANGVEL) }
        _ => return fail(format!("{f} is not an electrical function."), at),
    };
    for (k, v) in a.iter().enumerate() {
        if v.cx() || v.mat() { return fail(format!("{f}: {} is one real value or a vector of them.", names[k]), at); }
        if !units::same(&v.dim, &dims[k]) { return fail(format!("{f}: {} needs units of {}, not {}.", names[k], if dims[k] == PLAIN { "none".into() } else { units::label(&dims[k]) }, units::label(&v.dim)), at); }
        if v.abs && dims[k] != TEMP { return fail(format!("{f}: {} cannot be a temperature.", names[k]), at); }
    }
    if (f == "r_cu" || f == "r_al") && !a[2].abs && a[2].x() < 100.0 {
        return fail(format!("{f}: T is the conductor's temperature, such as 70 °C (a value in K is read as an absolute temperature)."), at);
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
        let pos = |j: usize| -> R<f64> { let v = x(j, k); if v > 0.0 && v.is_finite() { Ok(v) } else { fail(format!("{f}: {} must be above zero.", names[j]), at) } };
        let pf = |j: usize| -> R<f64> { let v = x(j, k); if v > 0.0 && v <= 1.0 { Ok(v) } else { fail(format!("{f}: a power factor is above 0 and at most 1, not {v}."), at) } };
        let y = match f {
            "r_cu" | "r_al" => {
                let (rho, alpha) = if f == "r_cu" { (1.0 / 58.0 * 1e-6, 0.003_93) } else { (0.028_264e-6, 0.004_03) };
                let t = x(2, k) - 293.15;
                if !(-200.0..=400.0).contains(&t) { return fail(format!("{f}: T must be between −180 °C and 420 °C for a conductor."), at); }
                rho * (1.0 + alpha * t) * pos(0)? / pos(1)?
            }
            "vdrop3" | "vdrop1" => {
                // pf from 0 to 1 for a lagging load; a negative pf is a leading one (sin φ below zero).
                let p = x(4, k);
                if !(-1.0..=1.0).contains(&p) { return fail(format!("{f}: pf is from −1 (leading) to 1, not {p}."), at); }
                for (j, name) in names.iter().enumerate().take(3) { if x(j, k).is_nan() || x(j, k) < 0.0 { return fail(format!("{f}: {name} is 0 or more."), at); } }
                let k3 = if f == "vdrop3" { 3f64.sqrt() } else { 2.0 };
                k3 * x(0, k) * x(1, k) * (x(2, k) * p.abs() + x(3, k) * (1.0 - p * p).sqrt() * p.signum())
            }
            "q_pfc" => {
                let (p1, p2) = (pf(1)?, pf(2)?);
                if p2 < p1 { return fail("q_pfc: pf₂ is the power factor wanted, at least pf₁.", at); }
                let t = |p: f64| (1.0 - p * p).sqrt() / p;
                x(0, k) * (t(p1) - t(p2))
            }
            "z_tr" => {
                let uk = x(2, k);
                if !(uk > 0.0 && uk < 0.5) { return fail("z_tr: uk is a fraction such as 0.06, or a percentage such as 6 %.", at); }
                uk * x(0, k).powi(2) / pos(1)?
            }
            "s_min" => {
                let (i, t, kf) = (x(0, k).abs(), pos(1)?, pos(2)?);
                // k in A·√s/mm² as tabulated: the area comes out in mm².
                (i * i * t).sqrt() / kf * 1e-6
            }
            "l_line" | "c_line" => {
                let (d, r) = (pos(0)?, pos(1)?);
                if d <= r { return fail(format!("{f}: the spacing D must be larger than the radius r."), at); }
                if f == "l_line" { MU0 / (2.0 * PI) * (d / ((-0.25f64).exp() * r)).ln() } else { 2.0 * PI * EPS0 / (d / r).ln() }
            }
            "n_sync" => {
                let p = x(1, k);
                if !(p >= 2.0 && p.fract() == 0.0 && (p as i64) % 2 == 0) { return fail("n_sync: p is the number of poles, an even whole number (2, 4, 6 …).", at); }
                4.0 * PI * hz(&a[0], k) / p
            }
            _ => unreachable!(),
        };
        if !y.is_finite() { return fail(format!("{f}: the result is not finite for these values."), at); }
        res.push(y);
    }
    Ok(Val { v: res, dim: out, vec: len.is_some(), ..Default::default() })
}
