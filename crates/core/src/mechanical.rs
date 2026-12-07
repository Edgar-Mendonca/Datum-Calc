//! Mechanical and structural (0.2.16): stress at a point (von Mises, Tresca, principal stresses), fatigue safety
//! factors (modified Goodman, Gerber, Soderberg), column buckling (Euler or Johnson by slenderness), thick cylinders
//! (Lamé) and press fits, rolling-bearing life (L10) and gear-tooth bending (Lewis). Values carry their units; the
//! functions work element by element over vectors.
use crate::eval::Val;
use crate::parse::{Error, Span};
use crate::units::{self, Dim};
use std::f64::consts::PI;

type R<T> = Result<T, Error>;
fn fail<T>(msg: impl Into<String>, at: Span) -> R<T> { Err(Error { msg: msg.into(), at }) }

const PLAIN: Dim = [0; 8];
const LEN: Dim = [1, 0, 0, 0, 0, 0, 0, 0];
const AREA: Dim = [2, 0, 0, 0, 0, 0, 0, 0];
const MOM2: Dim = [4, 0, 0, 0, 0, 0, 0, 0];
const PRESS: Dim = [-1, 1, -2, 0, 0, 0, 0, 0];
const FORCE: Dim = [1, 1, -2, 0, 0, 0, 0, 0];
const FREQ: Dim = [0, 0, -1, 0, 0, 0, 0, 0];
const TIME: Dim = [0, 0, 1, 0, 0, 0, 0, 0];

/// The functions of this module: name, arguments, what it does (for help and the window's menus).
pub const FUNCTIONS: [(&str, &str); 14] = [
    ("vonmises(σx, σy, τxy)", "von Mises equivalent stress in plane stress"),
    ("tresca(σx, σy, τxy)", "Tresca equivalent stress (twice the largest shear stress) in plane stress, with σz = 0"),
    ("principal(σx, σy, τxy)", "principal stresses [σ₁, σ₂] in plane stress, the larger first"),
    ("goodman(σa, σm, Se, Sut)", "fatigue safety factor by the modified Goodman line: 1/(σa/Se + σm/Sut)"),
    ("gerber(σa, σm, Se, Sut)", "fatigue safety factor by the Gerber parabola"),
    ("soderberg(σa, σm, Se, Sy)", "fatigue safety factor by the Soderberg line: 1/(σa/Se + σm/Sy)"),
    ("buckling(E, I, A, L, K, Sy)", "critical load of a column: Euler when slender, Johnson's parabola when short (effective length K·L)"),
    ("lame_hoop(p_i, p_o, a, b, r)", "hoop stress at radius r in a thick cylinder, bore a, outside b, pressures inside and out (Lamé)"),
    ("lame_radial(p_i, p_o, a, b, r)", "radial stress at radius r in a thick cylinder (Lamé)"),
    ("press_fit(δ, d, d_i, d_o, E)", "contact pressure of a press fit of one material: diametral interference δ at diameter d, hollow shaft bore d_i, hub outside d_o"),
    ("l10_ball(C, P, n)", "basic rating life of a ball bearing, in hours: (C/P)³ million revolutions at speed n"),
    ("l10_roller(C, P, n)", "basic rating life of a roller bearing, in hours: (C/P)^(10/3) million revolutions"),
    ("lewis_Y(N)", "Lewis form factor of a spur gear with N teeth (12 or more), 20° pressure angle, full depth (interpolated; towards the rack's 0.485 beyond 400)"),
    ("lewis(Wt, F, m, N)", "Lewis bending stress in a spur gear tooth: Wt/(F·m·Y), face width F, module m, N teeth"),
];

pub fn is_fn(f: &str) -> bool { FUNCTIONS.iter().any(|x| x.0.split('(').next() == Some(f)) }

/// Lewis form factor Y for 20° full-depth teeth (Shigley's Table 14-2), N teeth from 12 to a rack.
const LEWIS: [(f64, f64); 25] = [
    (12.0, 0.245), (13.0, 0.261), (14.0, 0.277), (15.0, 0.290), (16.0, 0.296), (17.0, 0.303), (18.0, 0.309), (19.0, 0.314),
    (20.0, 0.322), (21.0, 0.328), (22.0, 0.331), (24.0, 0.337), (26.0, 0.346), (28.0, 0.353), (30.0, 0.359), (34.0, 0.371),
    (38.0, 0.384), (43.0, 0.397), (50.0, 0.409), (60.0, 0.422), (75.0, 0.435), (100.0, 0.447), (150.0, 0.460), (300.0, 0.472),
    (400.0, 0.480),
];

pub fn lewis_y(n: f64) -> Option<f64> {
    // Whole teeth from 12; beyond the table's 400 towards the rack's 0.485 (as 1/N).
    if n.fract() != 0.0 || n < 12.0 { return None; }
    if n > 400.0 { return Some(0.485 - 0.005 * 400.0 / n); }
    let k = LEWIS.iter().position(|p| p.0 >= n)?;
    if LEWIS[k].0 == n || k == 0 { return Some(LEWIS[k].1); }
    let (a, b) = (LEWIS[k - 1], LEWIS[k]);
    Some(a.1 + (b.1 - a.1) * (n - a.0) / (b.0 - a.0))
}

/// Principal stresses of plane stress, the larger first.
fn principal(sx: f64, sy: f64, txy: f64) -> (f64, f64) {
    let (c, r) = ((sx + sy) / 2.0, ((sx - sy) / 2.0).hypot(txy));
    (c + r, c - r)
}

/// One of this module's functions, with its arguments worked out.
pub fn call(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let n = a.len();
    let want = |m: usize| -> R<()> { if n == m { Ok(()) } else { fail(format!("{f} takes {m} value{}.", if m == 1 { "" } else { "s" }), at) } };
    let (dims, names, out): (Vec<Dim>, Vec<&str>, Dim) = match f {
        "vonmises" | "tresca" | "principal" => { want(3)?; (vec![PRESS; 3], vec!["σx", "σy", "τxy"], PRESS) }
        "goodman" | "gerber" => { want(4)?; (vec![PRESS; 4], vec!["σa", "σm", "Se", "Sut"], PLAIN) }
        "soderberg" => { want(4)?; (vec![PRESS; 4], vec!["σa", "σm", "Se", "Sy"], PLAIN) }
        "buckling" => { want(6)?; (vec![PRESS, MOM2, AREA, LEN, PLAIN, PRESS], vec!["E", "I", "A", "L", "K", "Sy"], FORCE) }
        "lame_hoop" | "lame_radial" => { want(5)?; (vec![PRESS, PRESS, LEN, LEN, LEN], vec!["p_i", "p_o", "a", "b", "r"], PRESS) }
        "press_fit" => { want(5)?; (vec![LEN, LEN, LEN, LEN, PRESS], vec!["δ", "d", "d_i", "d_o", "E"], PRESS) }
        "l10_ball" | "l10_roller" => { want(3)?; (vec![FORCE, FORCE, FREQ], vec!["C", "P", "n"], TIME) }
        "lewis_Y" => { want(1)?; (vec![PLAIN], vec!["N"], PLAIN) }
        "lewis" => { want(4)?; (vec![FORCE, LEN, LEN, PLAIN], vec!["Wt", "F", "m", "N"], PRESS) }
        _ => return fail(format!("{f} is not a mechanical function."), at),
    };
    for (k, v) in a.iter().enumerate() {
        if v.cx() || v.mat() { return fail(format!("{f}: {} is one real value or a vector of them.", names[k]), at); }
        if v.abs { return fail(format!("{f}: {} cannot be a temperature.", names[k]), at); }
        if !units::same(&v.dim, &dims[k]) {
            return fail(format!("{f}: {} needs units of {}, not {}.", names[k], if dims[k] == PLAIN { "none".to_string() } else { units::label(&dims[k]) }, if units::is_none(&v.dim) { "none".to_string() } else { units::label(&v.dim) }), at);
        }
    }
    let len = a.iter().filter(|v| v.vec).map(|v| v.v.len()).max();
    if let Some(m) = len {
        if a.iter().any(|v| v.many() && v.v.len() != m) { return fail(format!("{f}: the vectors given need the same length."), at); }
        if m == 0 { return fail(format!("{f}: a vector given is empty."), at); }
        if m > 100_000 { return fail(format!("{f} takes at most 100,000 values at once."), at); }
    }
    if f == "principal" && len.is_some() { return fail("principal gives two stresses: give it single values.", at); }
    let x = |j: usize, k: usize| { let v = &a[j]; v.v[if v.many() { k } else { 0 }] };
    let mut res = Vec::with_capacity(len.unwrap_or(1));
    for k in 0..len.unwrap_or(1) {
        let pos = |j: usize| -> R<f64> { let v = x(j, k); if v > 0.0 && v.is_finite() { Ok(v) } else { fail(format!("{f}: {} must be above zero.", names[j]), at) } };
        let y = match f {
            "vonmises" => {
                // Scaled by the largest, so stresses near the largest number there is do not overflow when squared.
                let (sx, sy, t) = (x(0, k), x(1, k), x(2, k));
                let m = sx.abs().max(sy.abs()).max(t.abs());
                if m == 0.0 { 0.0 } else { let (a, b, c) = (sx / m, sy / m, t / m); m * (a * a - a * b + b * b + 3.0 * c * c).sqrt() }
            }
            "tresca" => {
                let (s1, s2) = principal(x(0, k), x(1, k), x(2, k));
                // With σz = 0 the third principal stress is 0: the largest difference of the three.
                (s1 - s2).max(s1.abs()).max(s2.abs())
            }
            "principal" => { let (s1, s2) = principal(x(0, k), x(1, k), x(2, k)); return Ok(Val { v: vec![s1, s2], dim: out, vec: true, ..Default::default() }); }
            "goodman" | "gerber" | "soderberg" => {
                let (sa, sm, se, su) = (x(0, k).abs(), x(1, k), pos(2)?, pos(3)?);
                if sm < 0.0 { return fail(format!("{f}: σm is compressive; these lines are for a tensile mean stress (for a compressive one, the safety factor is Se/σa)."), at); }
                if sa == 0.0 && sm == 0.0 { return fail(format!("{f}: with no stress there is no safety factor to give."), at); }
                match f {
                    "gerber" if sm > 0.0 => {
                        // n from n·σa/Se + (n·σm/Sut)² = 1, its root written 2/(q + √(q² + 4r)) so a tiny σm keeps every
                        // figure (it tends to Se/σa) and σa = 0 gives Sut/σm.
                        let q = sa / se;
                        let r = (sm / su).powi(2);
                        2.0 / (q + (q * q + 4.0 * r).sqrt())
                    }
                    "gerber" => se / sa,
                    _ => 1.0 / (sa / se + sm / su),
                }
            }
            "buckling" => {
                let (e, i, ar, l, kf, sy) = (pos(0)?, pos(1)?, pos(2)?, pos(3)?, pos(4)?, pos(5)?);
                let le = kf * l;
                let rg = (i / ar).sqrt();
                let sl = le / rg;
                let transition = (2.0 * PI * PI * e / sy).sqrt();
                if sl >= transition { PI * PI * e * i / (le * le) } else { ar * (sy - (sy * sl / (2.0 * PI)).powi(2) / e) }
            }
            "lame_hoop" | "lame_radial" => {
                let (pi_, po, ai, bo, r) = (x(0, k), x(1, k), pos(2)?, pos(3)?, pos(4)?);
                if ai >= bo { return fail(format!("{f}: the bore a must be smaller than the outside b."), at); }
                if r < ai * (1.0 - 1e-12) || r > bo * (1.0 + 1e-12) { return fail(format!("{f}: r must be between the bore a and the outside b."), at); }
                let (a2, b2, r2) = (ai * ai, bo * bo, r * r);
                let c1 = (pi_ * a2 - po * b2) / (b2 - a2);
                let c2 = a2 * b2 * (pi_ - po) / ((b2 - a2) * r2);
                if f == "lame_hoop" { c1 + c2 } else { c1 - c2 }
            }
            "press_fit" => {
                let (dl, d, di, dout, e) = (pos(0)?, pos(1)?, x(2, k), pos(3)?, pos(4)?);
                if di < 0.0 || di >= d || dout <= d { return fail("press_fit: the diameters need 0 ≤ d_i < d < d_o (d_i = 0 for a solid shaft).", at); }
                // Shigley eq. 3-57 with radii: p = Eδ_r/(2R³)·(r_o² − R²)(R² − r_i²)/(r_o² − r_i²), δ_r = δ/2.
                let (rr, ri, ro) = (d / 2.0, di / 2.0, dout / 2.0);
                e * (dl / 2.0) / (2.0 * rr.powi(3)) * (ro * ro - rr * rr) * (rr * rr - ri * ri) / (ro * ro - ri * ri)
            }
            "l10_ball" | "l10_roller" => {
                let (c, p) = (pos(0)?, pos(1)?);
                let v = &a[2];
                // n as a frequency of rotation: rpm and rad/s are radians a second, Hz revolutions a second.
                let revs = if v.w || v.dim[7] != 0 { x(2, k) / (2.0 * PI) } else { x(2, k) };
                if revs.is_nan() || revs <= 0.0 { return fail(format!("{f}: the speed n must be above zero."), at); }
                let e = if f == "l10_ball" { 3.0 } else { 10.0 / 3.0 };
                (c / p).powf(e) * 1e6 / revs
            }
            "lewis_Y" => lewis_y(x(0, k)).map_or_else(|| fail("lewis_Y: N is a whole number of teeth, 12 or more (the table starts at 12).", at), Ok)?,
            "lewis" => {
                let (wt, fw, m, nt) = (x(0, k).abs(), pos(1)?, pos(2)?, x(3, k));
                let y = lewis_y(nt).map_or_else(|| fail("lewis: N is a whole number of teeth, 12 or more (the form factor's table starts at 12).", at), Ok)?;
                wt / (fw * m * y)
            }
            _ => unreachable!(),
        };
        if !y.is_finite() { return fail(format!("{f}: the result is not finite for these values."), at); }
        res.push(y);
    }
    Ok(Val { v: res, dim: out, vec: len.is_some(), ..Default::default() })
}
