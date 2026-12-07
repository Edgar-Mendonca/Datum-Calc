//! HVAC (0.2.17): moist air by the ideal-gas relations of ASHRAE Fundamentals (2017, ch. 1): humidity ratio,
//! relative humidity, dew point, wet-bulb temperature, enthalpy, specific volume and density, and the temperature
//! from enthalpy; the saturation pressure over water (IAPWS-IF97) and over ice (IAPWS 2011); and the equivalent
//! diameter of a rectangular duct. A state is a dry-bulb temperature and a humidity ratio W (kg of water per kg of
//! dry air), which mixing and sensible heating keep; the total pressure is sea level unless given.
use crate::eval::Val;
use crate::parse::{Error, Span};
use crate::units::{self, Dim, TEMP};

type R<T> = Result<T, Error>;
fn fail<T>(msg: impl Into<String>, at: Span) -> R<T> { Err(Error { msg: msg.into(), at }) }

const PLAIN: Dim = [0; 8];
const LEN: Dim = [1, 0, 0, 0, 0, 0, 0, 0];
const PRESS: Dim = [-1, 1, -2, 0, 0, 0, 0, 0];
const ENTH: Dim = [2, 0, -2, 0, 0, 0, 0, 0];
const SPVOL: Dim = [3, -1, 0, 0, 0, 0, 0, 0];
const DENS: Dim = [-3, 1, 0, 0, 0, 0, 0, 0];
const P0: f64 = 101_325.0;
/// Molar-mass ratio of water to dry air (ASHRAE).
const EPS: f64 = 0.621_945;

/// The functions of this module: name, arguments, what it does (for help and the window's menus).
pub const FUNCTIONS: [(&str, &str); 10] = [
    ("psy_pws(T)", "saturation pressure of water vapour: over water (IAPWS-IF97) from 0 °C, over ice (IAPWS 2011) below"),
    ("psy_w(T, RH)", "humidity ratio of moist air, kg of water per kg of dry air, from the temperature and relative humidity; psy_w(T, RH, p) at a total pressure p"),
    ("psy_rh(T, W)", "relative humidity from the temperature and humidity ratio; psy_rh(T, W, p)"),
    ("psy_dew(W)", "dew point of air with humidity ratio W; psy_dew(W, p)"),
    ("psy_wb(T, W)", "thermodynamic wet-bulb temperature; psy_wb(T, W, p)"),
    ("psy_h(T, W)", "enthalpy of moist air per kg of dry air, from 0 at 0 °C dry air"),
    ("psy_v(T, W)", "specific volume of moist air per kg of dry air; psy_v(T, W, p)"),
    ("psy_rho(T, W)", "density of moist air (dry air and its water per volume); psy_rho(T, W, p)"),
    ("psy_t(h, W)", "dry-bulb temperature from the enthalpy and humidity ratio (after mixing, for example)"),
    ("deq_rect(a, b)", "equivalent diameter of a rectangular duct a × b for equal friction and flow: 1.30(ab)^0.625/(a + b)^0.25"),
];

pub fn is_fn(f: &str) -> bool { FUNCTIONS.iter().any(|x| x.0.split('(').next() == Some(f)) }

/// Saturation pressure in Pa at T in K: IAPWS 2011 sublimation below 273.15 K, IAPWS-IF97 region 4 above.
pub fn pws(t: f64) -> Option<f64> {
    if !(173.15..=473.15).contains(&t) { return None; }
    if t < 273.15 {
        let th = t / 273.16;
        let s = -21.214_400_6 * th.powf(0.003_333_333_33) + 27.320_381_9 * th.powf(1.206_666_67) - 6.105_981_30 * th.powf(1.703_333_33);
        Some(611.657 * (s / th).exp())
    } else {
        crate::fluids::psat(t).ok()
    }
}

/// Humidity ratio at saturation, W_s, at T (K) and p (Pa).
fn ws(t: f64, p: f64) -> Option<f64> { let pw = pws(t)?; if pw < p { Some(EPS * pw / (p - pw)) } else { None } }

/// Enthalpy in J/kg of dry air (ASHRAE eq. 32): 1.006t + W(2501 + 1.86t) kJ/kg with t in °C.
fn h(t: f64, w: f64) -> f64 { let c = t - 273.15; 1000.0 * (1.006 * c + w * (2501.0 + 1.86 * c)) }

/// Humidity ratio from a wet-bulb temperature t* (ASHRAE eqs. 33 and 35).
fn w_from_wb(t: f64, tw: f64, p: f64) -> Option<f64> {
    let (c, cw) = (t - 273.15, tw - 273.15);
    let wsw = ws(tw, p)?;
    Some(if cw >= 0.0 {
        ((2501.0 - 2.326 * cw) * wsw - 1.006 * (c - cw)) / (2501.0 + 1.86 * c - 4.186 * cw)
    } else {
        ((2830.0 - 0.24 * cw) * wsw - 1.006 * (c - cw)) / (2830.0 + 1.86 * c - 2.1 * cw)
    })
}

/// One of this module's functions, with its arguments worked out.
pub fn call(f: &str, a: Vec<Val>, at: Span) -> R<Val> {
    let n = a.len();
    let want = |m: &[usize]| -> R<()> {
        if m.contains(&n) { Ok(()) } else { fail(format!("{f} takes {} value{}.", m.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" or "), if m == [1] { "" } else { "s" }), at) }
    };
    // The units of each argument; T is a temperature (in °C or K), p a pressure, last and optional.
    let (dims, names): (Vec<Dim>, Vec<&str>) = match f {
        "psy_pws" => { want(&[1])?; (vec![TEMP], vec!["T"]) }
        "psy_w" => { want(&[2, 3])?; (vec![TEMP, PLAIN, PRESS], vec!["T", "RH", "p"]) }
        "psy_rh" | "psy_wb" | "psy_v" | "psy_rho" => { want(&[2, 3])?; (vec![TEMP, PLAIN, PRESS], vec!["T", "W", "p"]) }
        "psy_h" => { want(&[2])?; (vec![TEMP, PLAIN], vec!["T", "W"]) }
        "psy_dew" => { want(&[1, 2])?; (vec![PLAIN, PRESS], vec!["W", "p"]) }
        "psy_t" => { want(&[2])?; (vec![ENTH, PLAIN], vec!["h", "W"]) }
        "deq_rect" => { want(&[2])?; (vec![LEN, LEN], vec!["a", "b"]) }
        _ => return fail(format!("{f} is not an HVAC function."), at),
    };
    for (k, v) in a.iter().enumerate() {
        if v.cx() || v.mat() { return fail(format!("{f}: {} is one real value or a vector of them.", names[k]), at); }
        if !units::same(&v.dim, &dims[k]) {
            return fail(format!("{f}: {} needs units of {}, not {}.", names[k], if dims[k] == PLAIN { "none".to_string() } else { units::label(&dims[k]) }, if units::is_none(&v.dim) { "none".to_string() } else { units::label(&v.dim) }), at);
        }
        if dims[k] == TEMP && !v.abs && v.x() < 100.0 { return fail(format!("{f}: T is the air's temperature, such as 24 °C (a value in K is read as an absolute temperature)."), at); }
        if dims[k] != TEMP && v.abs { return fail(format!("{f}: {} cannot be a temperature.", names[k]), at); }
    }
    let len = a.iter().filter(|v| v.vec).map(|v| v.v.len()).max();
    if let Some(m) = len {
        if a.iter().any(|v| v.many() && v.v.len() != m) { return fail(format!("{f}: the vectors given need the same length."), at); }
        if m == 0 { return fail(format!("{f}: a vector given is empty."), at); }
        if m > 100_000 { return fail(format!("{f} takes at most 100,000 values at once."), at); }
    }
    let x = |j: usize, k: usize| { let v = &a[j]; v.v[if v.many() { k } else { 0 }] };
    let out: (Dim, bool) = match f {
        "psy_pws" => (PRESS, false),
        "psy_dew" | "psy_wb" | "psy_t" => (TEMP, true),
        "psy_h" => (ENTH, false),
        "psy_v" => (SPVOL, false),
        "psy_rho" => (DENS, false),
        "deq_rect" => (LEN, false),
        _ => (PLAIN, false),
    };
    let mut res = Vec::with_capacity(len.unwrap_or(1));
    for k in 0..len.unwrap_or(1) {
        // The total pressure: the last value when given, else sea level.
        let pidx = match f { "psy_dew" => 1, "psy_w" | "psy_rh" | "psy_wb" | "psy_v" | "psy_rho" => 2, _ => usize::MAX };
        let p = if pidx < n { x(pidx, k) } else { P0 };
        if !(1000.0..=1e7).contains(&p) { return fail(format!("{f}: the total pressure is from 1 kPa to 100 bar."), at); }
        let temp = |j: usize| -> R<f64> {
            let t = x(j, k);
            if (173.15..=473.15).contains(&t) { Ok(t) } else { fail(format!("{f}: the temperature is from −100 °C to 200 °C."), at) }
        };
        let hum = |j: usize| -> R<f64> { let w = x(j, k); if w >= 0.0 && w.is_finite() { Ok(w) } else { fail(format!("{f}: W is a humidity ratio, kg of water per kg of dry air, 0 or more (0.0093 is 9.3 g/kg)."), at) } };
        let y = match f {
            "psy_pws" => pws(temp(0)?).map_or_else(|| fail("psy_pws: the temperature is from −100 °C to 200 °C.", at), Ok)?,
            "psy_w" => {
                let (t, rh) = (temp(0)?, x(1, k));
                if !(0.0..=1.0).contains(&rh) { return fail(format!("psy_w: RH is from 0 to 1 (or 0 % to 100 %), not {rh}."), at); }
                let pw = rh * pws(t).unwrap_or(f64::NAN);
                if pw.is_nan() || pw >= p { return fail("psy_w: at this temperature the vapour pressure reaches the total pressure: there is no air left to hold it.", at); }
                EPS * pw / (p - pw)
            }
            "psy_rh" => {
                let (t, w) = (temp(0)?, hum(1)?);
                let pw = p * w / (EPS + w);
                let rh = pw / pws(t).unwrap_or(f64::NAN);
                if rh > 1.0 + 1e-9 { return fail(format!("psy_rh: W = {w} is above saturation at this temperature: the air would be fog (RH {:.0} %).", rh * 100.0), at); }
                rh
            }
            "psy_dew" => {
                let w = hum(0)?;
                if w == 0.0 { return fail("psy_dew: dry air (W = 0) has no dew point.", at); }
                let pw = p * w / (EPS + w);
                // pws rises with T: bisect for pws(T) = pw.
                let (mut lo, mut hi) = (173.15, 473.15);
                if pw < pws(lo).unwrap_or(0.0) || pw > pws(hi).unwrap_or(f64::INFINITY) { return fail("psy_dew: the dew point is outside −100 °C to 200 °C.", at); }
                for _ in 0..80 { let m = (lo + hi) / 2.0; if m == lo || m == hi { break; } else if pws(m).unwrap_or(f64::NAN) < pw { lo = m; } else { hi = m; } }
                (lo + hi) / 2.0
            }
            "psy_wb" => {
                let (t, w) = (temp(0)?, hum(1)?);
                // Air hotter than the boiling point at p holds any W unsaturated; otherwise W above saturation is fog.
                if let Some(wst) = ws(t, p) {
                    if w > wst * (1.0 + 1e-9) { return fail(format!("psy_wb: W = {w} is above saturation at this temperature ({}): the air would be fog.", (wst * 1e6).round() / 1e6), at); }
                }
                // The humidity ratio from a wet bulb rises with the wet bulb on each branch, but the ice branch (eq. 35)
                // ends higher at 0 °C than the water branch (eq. 33) starts, so a W between them has a root on each: the
                // ice root is taken first (the wet bulb freezes), the water branch only when W is above the ice branch.
                let ice_top = if t > 273.15 { w_from_wb(t, 273.15 - 1e-9, p) } else { None };
                let (mut lo, mut hi) = match ice_top { Some(top) if w > top => (273.15, t), _ => (173.15, t.min(273.15 - 1e-9)) };
                for _ in 0..80 {
                    let m = (lo + hi) / 2.0;
                    if m == lo || m == hi { break; }
                    match w_from_wb(t, m, p) { Some(v) if v < w => lo = m, _ => hi = m }
                }
                (lo + hi) / 2.0
            }
            "psy_h" => h(temp(0)?, hum(1)?),
            "psy_v" | "psy_rho" => {
                let (t, w) = (temp(0)?, hum(1)?);
                // ASHRAE eq. 28: v = 0.287042(t + 273.15)(1 + 1.607858W)/p, kPa.
                let v = 287.042 * t * (1.0 + 1.607_858 * w) / p;
                if f == "psy_v" { v } else { (1.0 + w) / v }
            }
            "psy_t" => {
                let (hh, w) = (x(0, k) / 1000.0, hum(1)?);
                let c = (hh - 2501.0 * w) / (1.006 + 1.86 * w);
                if !(-100.0..=200.0).contains(&c) { return fail("psy_t: the temperature found is outside −100 °C to 200 °C.", at); }
                c + 273.15
            }
            "deq_rect" => {
                let (aa, bb) = (x(0, k), x(1, k));
                if aa.is_nan() || bb.is_nan() || aa <= 0.0 || bb <= 0.0 { return fail("deq_rect: the sides a and b are above zero.", at); }
                1.30 * (aa * bb).powf(0.625) / (aa + bb).powf(0.25)
            }
            _ => unreachable!(),
        };
        if !y.is_finite() { return fail(format!("{f}: the result is not finite for these values."), at); }
        res.push(y);
    }
    Ok(Val { v: res, dim: out.0, abs: out.1, vec: len.is_some(), ..Default::default() })
}
