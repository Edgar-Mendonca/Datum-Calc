//! Sliders on inputs (0.2.29): an input line such as `Q = 120 m^3/h` can carry a slider (its region's data holds
//! `slider: { lo, hi, step }` in the unit typed on the line). Moving it rewrites the number on the line, so the text
//! stays the one source of the value: the sheet, its file and its print are as if the number had been typed.
use crate::parse::{self, Tok};
use serde::Serialize;

/// A slider as the window draws it: its range and step, and the line's number, in the unit typed after it.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct SliderOut { pub lo: f64, pub hi: f64, pub step: f64, pub value: f64, pub unit: String }

/// The plain number of an input line `name = 120 unit` (or `= -3 unit`), and the characters it takes on the line,
/// from its minus sign. Nothing for a line that works something out.
pub fn number(text: &str) -> Option<(f64, (usize, usize))> {
    let code = crate::eval::split_note(text).0;
    let t = parse::lex(code).ok()?;
    if !matches!(t.as_slice(), [(Tok::Id(_), _), (Tok::Op("="), _), ..]) { return None; }
    let (neg, k) = if matches!(t.get(2), Some((Tok::Op("-"), _))) { (true, 3) } else { (false, 2) };
    let (Tok::Num(v), (_, end)) = t.get(k)?.clone() else { return None };
    // The rest is a unit (or nothing): the line parses as a number with a unit.
    let input = match parse::statement(code, &[]) {
        // A temperature in °C or °F takes its minus into the number (−10 °C is not −(10 °C)).
        Ok(parse::Stmt::Assign { e, .. }) => match &e.e {
            parse::E::Num(..) | parse::E::Unit(..) => true,
            parse::E::Neg(x) => neg && matches!(x.e, parse::E::Num(..)),
            _ => false,
        },
        _ => false,
    };
    input.then_some((if neg { -v } else { v }, (t[2].1 .0, end)))
}

/// A round step: 1, 2, 2.5 or 5 times a power of ten, about a hundredth of the range.
pub fn step_for(lo: f64, hi: f64) -> f64 {
    let raw = (hi - lo) / 100.0;
    let p = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * p).find(|s| *s >= raw * 0.999).unwrap_or(10.0 * p)
}

/// A range for a new slider: zero to twice the value (or twice the value to zero when it is negative), with a round
/// step the value is on (123 steps by 1, not 2.5), so the first touch does not move it. Nothing for a value whose
/// double is not finite.
pub fn defaults(v: f64) -> Option<(f64, f64, f64)> {
    let (lo, hi) = if v > 0.0 { (0.0, 2.0 * v) } else if v < 0.0 { (2.0 * v, 0.0) } else { (0.0, 1.0) };
    if !(lo.is_finite() && hi.is_finite()) { return None; }
    let s = step_for(lo, hi);
    let on = |st: f64| { let k = v / st; (k - k.round()).abs() < 1e-9 * k.abs().max(1.0) };
    // Smaller round steps, down to a thousandth of the first: 2.5, 2, 1, 0.5, 0.25, 0.2, 0.1 …
    let p = 10f64.powf(s.log10().floor());
    let found = (0..4).flat_map(|k| [10.0, 5.0, 2.5, 2.0].map(|m| m * p / 10f64.powi(k))).find(|st| *st <= s * 1.0001 && on(*st));
    Some((lo, hi, found.unwrap_or(s)))
}

/// The slider's range and step from the region's data: a missing or bad step is chosen from the range, and a range
/// that does not reach the line's number is widened to it.
pub fn settings(data: &serde_json::Value, v: f64) -> Option<(f64, f64, f64)> {
    let s = data.get("slider")?;
    let f = |k: &str| s.get(k).and_then(|x| x.as_f64()).filter(|x| x.is_finite());
    let (lo, hi) = (f("lo")?, f("hi")?);
    if lo >= hi { return None; }
    let (lo, hi) = (lo.min(v), hi.max(v));
    let step = f("step").filter(|s| *s > 0.0 && (hi - lo) / s <= 100_000.0).unwrap_or_else(|| step_for(lo, hi));
    Some((lo, hi, step))
}

/// A value on the slider as text: snapped to a step from the low end, with as many decimals as the step has (0.125
/// has three), or in e notation for very large or small values (6.022e23, 1.5e-15), without trailing zeros.
pub fn format(v: f64, (lo, hi, step): (f64, f64, f64)) -> String {
    let v = (lo + ((v - lo) / step).round() * step).clamp(lo, hi);
    let trim = |t: String| if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t };
    let a = v.abs();
    if a != 0.0 && !(1e-4..1e15).contains(&a) {
        // Enough figures to tell one step from the next.
        let sig = ((a / step).log10().ceil().max(0.0) as usize + 1).min(16);
        let t = format!("{v:.*e}", sig.saturating_sub(1));
        let (m, e) = t.split_once('e').unwrap_or((&t, "0"));
        return format!("{}e{e}", trim(m.to_string()));
    }
    // The step's own decimals, as written shortest (0.125 → 3, 2.5 → 1, 2e-17 → 17).
    let d = format!("{step}").split_once('.').map(|x| x.1.len()).unwrap_or(0).min(20);
    let t = trim(format!("{v:.d$}"));
    if t == "-0" { "0".into() } else { t }
}

/// The line with its number set to `v` (snapped), its name, unit and note kept.
pub fn set(text: &str, data: &serde_json::Value, v: f64) -> Option<String> {
    let (now, (a, b)) = number(text)?;
    let s = settings(data, now)?;
    let c: Vec<char> = text.chars().collect();
    Some(format!("{}{}{}", c[..a].iter().collect::<String>(), format(v, s), c[b..].iter().collect::<String>()))
}

/// The slider of an input line, for the window.
pub fn out(text: &str, data: &serde_json::Value) -> Option<SliderOut> {
    let (value, (_, b)) = number(text)?;
    let (lo, hi, step) = settings(data, value)?;
    let code = crate::eval::split_note(text).0;
    let unit = code.chars().skip(b).collect::<String>().trim().to_string();
    Some(SliderOut { lo, hi, step, value, unit: crate::units::pretty(&unit) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_on_input_lines() {
        assert_eq!(number("Q = 120 m^3/h"), Some((120.0, (4, 7))));
        assert_eq!(number("dT = -5.5 K  # a note"), Some((-5.5, (5, 9))));
        assert_eq!(number("eta = 0.75"), Some((0.75, (6, 10))));
        assert_eq!(number("x = 1e3 Pa"), Some((1000.0, (4, 7))));
        for t in ["P = rho*g*Q", "Q = 120 m^3/h + 1 m^3/h", "Q = 2*3", "check Q <= 1", "Q = -x", "Q = (5) m", "plot x for x in 0 .. 1", ""] {
            assert_eq!(number(t), None, "{t}");
        }
    }

    #[test]
    fn ranges_steps_and_text() {
        assert_eq!(defaults(120.0), Some((0.0, 240.0, 2.5)));
        assert_eq!(defaults(-3.0), Some((-6.0, 0.0, 0.1)));
        assert_eq!(defaults(0.0), Some((0.0, 1.0, 0.01)));
        // The review's cases: the value stays on the step; huge, tiny and fine steps keep their figures.
        assert_eq!(defaults(123.0), Some((0.0, 246.0, 1.0)));
        assert_eq!(defaults(75.0), Some((0.0, 150.0, 1.0)));
        assert_eq!(defaults(1.5e308), None);
        for (t, v) in [("e = 75 %", 75.0), ("x = 123 m", 123.0), ("x = 1e-15 m", 1e-15), ("N = 6.022e23", 6.022e23), ("k = 0.7861", 0.7861)] {
            let (lo, hi, step) = defaults(v).unwrap();
            let d = json!({ "slider": { "lo": lo, "hi": hi, "step": step } });
            assert_eq!(number(&set(t, &d, v).unwrap()).unwrap().0, number(t).unwrap().0, "{t}");
        }
        assert_eq!(format(0.375, (0.0, 1.0, 0.125)), "0.375");
        assert_eq!(format(1e-15, (0.0, 2e-15, 2e-17)), "1e-15");
        assert_eq!(format(6.022e23, (0.0, 1.2044e24, 1e22)), "6e23");
        assert_eq!(format(6.0234e23, (0.0, 1.2044e24, 1e20)), "6.023e23");
        // Temperatures in °C and °F across zero.
        assert_eq!(number("T = -10 °C"), Some((-10.0, (4, 7))));
        let t = json!({ "slider": { "lo": -20, "hi": 40, "step": 1 } });
        assert_eq!(set("T = 20 °C", &t, -5.0).unwrap(), "T = -5 °C");
        assert_eq!(set("T = -5 °F", &t, 12.0).unwrap(), "T = 12 °F");
        let d = json!({ "slider": { "lo": 50, "hi": 150, "step": 5 } });
        assert_eq!(set("Q = 120 m^3/h  # flow", &d, 133.0).unwrap(), "Q = 135 m^3/h  # flow");
        assert_eq!(set("Q = 120 m^3/h", &d, 1e9).unwrap(), "Q = 150 m^3/h");
        assert_eq!(set("dT = -5 K", &json!({ "slider": { "lo": -10, "hi": 10, "step": 0.1 } }), 0.30000000000000004).unwrap(), "dT = 0.3 K");
        assert_eq!(set("dT = -5 K", &json!({ "slider": { "lo": -10, "hi": 10, "step": 0.5 } }), -7.4).unwrap(), "dT = -7.5 K");
        assert_eq!(set("e = 0.75", &json!({ "slider": { "lo": 0, "hi": 1 } }), 0.123).unwrap(), "e = 0.12");
        // A range that does not reach the number is widened; a bad one is no slider.
        assert_eq!(settings(&d, 200.0), Some((50.0, 200.0, 5.0)));
        assert_eq!(settings(&json!({ "slider": { "lo": 5, "hi": 5 } }), 5.0), None);
        assert_eq!(settings(&json!({ "slider": { "lo": 0, "hi": 1, "step": 1e-9 } }), 0.5), Some((0.0, 1.0, 0.01)));
        let o = out("Q = 120 m^3/h", &d).unwrap();
        assert_eq!((o.lo, o.hi, o.step, o.value, o.unit.as_str()), (50.0, 150.0, 5.0, 120.0, "m³/h"));
        assert!(out("P = rho*g", &d).is_none() && out("Q = 120 m^3/h", &json!(null)).is_none());
    }
}
