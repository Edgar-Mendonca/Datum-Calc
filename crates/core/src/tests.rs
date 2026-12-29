#![allow(clippy::approx_constant)]
//! Engine tests: every unit factor against NIST SP 811 (2008) Appendix B, temperatures, dimension
//! errors, display choice, the parser, evaluation, LaTeX and solving. Expected values are worked
//! out by hand (or quoted from the source) before running.
use crate::eval::{self, fmt_num, Fmt};
use crate::sheet::{Kind, Region, Sheet};
use crate::units::{self, lookup};

fn close(a: f64, b: f64, rel: f64) -> bool { (a - b).abs() <= rel * b.abs().max(1e-300) }

/// Each unit's factor to SI, as published (NIST SP 811 App. B.8/B.9, exact where NIST says exact).
#[test]
fn unit_factors_match_nist() {
    let table: &[(&str, f64)] = &[
        ("m", 1.0), ("km", 1000.0), ("cm", 0.01), ("mm", 0.001), ("µm", 1e-6), ("um", 1e-6), ("nm", 1e-9), ("in", 0.0254), ("ft", 0.3048), ("yd", 0.9144), ("mi", 1609.344), ("nmi", 1852.0), ("mil", 2.54e-5),
        ("kg", 1.0), ("g", 1e-3), ("mg", 1e-6), ("t", 1000.0), ("tonne", 1000.0), ("lb", 0.45359237), ("lbm", 0.45359237), ("oz", 2.834952e-2), ("slug", 1.459390e1), ("ton_us", 9.071847e2), ("grain", 6.479891e-5),
        ("s", 1.0), ("ms", 1e-3), ("µs", 1e-6), ("us", 1e-6), ("min", 60.0), ("h", 3600.0), ("hr", 3600.0), ("day", 86400.0), ("week", 604800.0), ("yr", 3.15576e7),
        ("K", 1.0), ("°R", 5.0 / 9.0), ("degR", 5.0 / 9.0), ("Δ°C", 1.0), ("delta°C", 1.0), ("deltaC", 1.0), ("Δ°F", 5.0 / 9.0), ("delta°F", 5.0 / 9.0), ("deltaF", 5.0 / 9.0),
        ("A", 1.0), ("mA", 1e-3), ("kA", 1e3), ("mol", 1.0), ("kmol", 1e3), ("mmol", 1e-3), ("lbmol", 453.59237), ("cd", 1.0),
        ("rad", 1.0), ("deg", 1.745329e-2), ("°", 1.745329e-2), ("rev", 6.283185), ("arcmin", 2.908882e-4), ("arcsec", 4.848137e-6),
        ("ha", 1e4), ("acre", 4.046856e3), ("L", 1e-3), ("l", 1e-3), ("mL", 1e-6), ("ml", 1e-6), ("gal", 3.785412e-3), ("gal_uk", 4.54609e-3), ("bbl", 1.589873e-1),
        ("N", 1.0), ("mN", 1e-3), ("kN", 1e3), ("MN", 1e6), ("kgf", 9.80665), ("lbf", 4.448222), ("kip", 4.448222e3), ("dyn", 1e-5),
        ("Pa", 1.0), ("kPa", 1e3), ("MPa", 1e6), ("GPa", 1e9), ("hPa", 100.0), ("bar", 1e5), ("mbar", 100.0), ("atm", 1.01325e5), ("psi", 6.894757e3), ("ksi", 6.894757e6),
        ("psf", 4.788026e1), ("torr", 1.333224e2), ("mmHg", 1.333224e2), ("inHg", 3.386389e3), ("mH2O", 9.80665e3), ("inH2O", 2.490889e2),
        ("J", 1.0), ("kJ", 1e3), ("MJ", 1e6), ("GJ", 1e9), ("Wh", 3600.0), ("kWh", 3.6e6), ("MWh", 3.6e9), ("cal", 4.184), ("kcal", 4184.0), ("BTU", 1.055056e3), ("Btu", 1.055056e3),
        ("therm", 1.055056e8), ("eV", 1.602177e-19), ("erg", 1e-7),
        ("W", 1.0), ("mW", 1e-3), ("kW", 1e3), ("MW", 1e6), ("GW", 1e9), ("hp", 7.456999e2), ("hp_metric", 7.354988e2), ("PS", 7.354988e2), ("TR", 3.516853e3),
        ("VA", 1.0), ("kVA", 1e3), ("MVA", 1e6), ("var", 1.0), ("kvar", 1e3),
        ("Hz", 1.0), ("kHz", 1e3), ("MHz", 1e6), ("rpm", 1.047198e-1), ("rps", 6.283185),
        ("mph", 4.4704e-1), ("kn", 5.144444e-1), ("knot", 5.144444e-1), ("kph", 2.777778e-1), ("fpm", 5.08e-3), ("fps", 3.048e-1),
        ("gpm", 6.309020e-5), ("cfm", 4.719474e-4), ("lpm", 1.666667e-5), ("bpd", 1.840131e-6), ("MGD", 4.381264e-2), ("tph", 2.777778e-1),
        ("P", 0.1), ("cP", 1e-3), ("St", 1e-4), ("cSt", 1e-6),
        ("V", 1.0), ("mV", 1e-3), ("kV", 1e3), ("Ω", 1.0), ("ohm", 1.0), ("kΩ", 1e3), ("kohm", 1e3), ("MΩ", 1e6), ("mΩ", 1e-3), ("µΩ", 1e-6), ("nΩ", 1e-9), ("S", 1.0), ("C", 1.0), ("Ah", 3600.0), ("mAh", 3.6),
        ("F", 1.0), ("µF", 1e-6), ("uF", 1e-6), ("nF", 1e-9), ("pF", 1e-12), ("H", 1.0), ("mH", 1e-3), ("Wb", 1.0), ("T", 1.0), ("mT", 1e-3),
        ("sg", 1000.0), ("%", 0.01), ("ppm", 1e-6), ("ppb", 1e-9),
        ("dm", 0.1), ("Mg", 1e3), ("µg", 1e-9), ("ns", 1e-9), ("gon", 1.570796e-2), ("cc", 1e-6), ("qt", 9.463529e-4), ("pt", 4.731765e-4), ("fl_oz", 2.957353e-5),
        ("tf", 9.80665e3), ("ozf", 2.780139e-1), ("at", 9.80665e4), ("psia", 6.894757e3), ("MMBTU", 1.055056e9), ("TJ", 1e12), ("GHz", 1e9), ("gph", 1.051503e-6),
        ("barg", 1e5), ("kPag", 1e3), ("MPag", 1e6), ("psig", 6.894757e3),
        // Standard volumes: molar volumes of ideal gas 22.413 97 L/mol (0 °C) and 23.644 83 L/mol (15 °C) at
        // 101.325 kPa; 379.482 8 ft³/lbmol at 60 °F and 14.696 psia.
        ("Nm3", 1e3 / 22.413_97), ("Sm3", 1e3 / 23.644_83), ("scf", 453.592_37 / 379.482_8), ("MMscf", 453.592_37e6 / 379.482_8),
        ("MMSCFD", 453.592_37e6 / 379.482_8 / 86_400.0), ("SCFM", 453.592_37 / 379.482_8 / 60.0),
        ("gn", 9.80665), ("µA", 1e-6), ("uA", 1e-6), ("GΩ", 1e9), ("µH", 1e-6), ("G", 1e-4), ("µT", 1e-6), ("lm", 1.0), ("lx", 1.0), ("pcf", 1.601846e1),
    ];
    // NIST gives 7 significant figures for inexact factors.
    for (sym, want) in table {
        let u = lookup(sym).unwrap_or_else(|| panic!("{sym} is missing"));
        assert!(close(u.factor, *want, 5e-7), "{sym}: {} vs {want}", u.factor);
    }
    // Every unit in the table is tested.
    for u in units::UNITS { assert!(table.iter().any(|t| t.0 == u.sym), "{} has no factor test", u.sym); }
    assert!(units::UNITS.len() + units::ABS_TEMPS.len() >= 180, "about 200 units");
}

#[test]
fn unit_dimensions() {
    let dim = |s: &str| units::parse(s).unwrap().dim;
    assert_eq!(dim("N"), dim("kg*m/s^2"));
    assert_eq!(dim("Pa"), dim("N/m^2"));
    assert_eq!(dim("J"), dim("N*m"));
    assert_eq!(dim("W"), dim("J/s"));
    assert_eq!(dim("V"), dim("W/A"));
    assert_eq!(dim("Ω"), dim("V/A"));
    assert_eq!(dim("C"), dim("A*s"));
    assert_eq!(dim("F"), dim("C/V"));
    assert_eq!(dim("H"), dim("Wb/A"));
    assert_eq!(dim("T"), dim("Wb/m^2"));
    assert_eq!(dim("S"), dim("A/V"));
    assert_eq!(dim("gpm"), dim("m^3/s"));
    assert_eq!(dim("cP"), dim("Pa*s"));
    assert_eq!(dim("cSt"), dim("m^2/s"));
    assert_eq!(dim("kWh"), dim("J"));
    assert_eq!(dim("psi"), dim("lbf/in^2"));
    assert!(units::same(&dim("rpm"), &dim("Hz")), "rotation and frequency differ only by the angle tag");
}

#[test]
fn unit_expressions() {
    let f = |s: &str| units::parse(s).unwrap().factor;
    assert!(close(f("m^3/h"), 1.0 / 3600.0, 1e-12));
    assert!(close(f("kN*m"), 1000.0, 1e-12));
    assert!(close(f("W/(m^2*K)"), 1.0, 1e-12));
    assert!(close(f("W/m^2/K"), 1.0, 1e-12));
    assert!(close(f("lbf/in^2"), lookup("psi").unwrap().factor, 1e-12));
    assert!(close(f("ft^3/min"), lookup("cfm").unwrap().factor, 1e-12));
    assert!(close(f("m/s²"), 1.0, 1e-12));
    assert!(close(f("m³"), 1.0, 1e-12));
    assert!(close(f("N·m"), 1.0, 1e-12));
    assert!(close(f("BTU/(h*ft^2*°R)"), 5.678263, 1e-6), "W/(m²·K) per BTU/(h·ft²·°F), NIST");
    assert!(close(f("kg/m^3"), 1.0, 1e-12));
    assert!(close(f("s^-1"), 1.0, 1e-12));
    assert!(units::parse("m^3/hx").is_err());
    assert!(units::parse("").is_err());
    assert!(units::parse("°C^2").is_err(), "an absolute temperature has no powers");
}

fn sheet(lines: &[&str]) -> Sheet {
    let mut s = Sheet::new("t");
    for (i, l) in lines.iter().enumerate() {
        let kind = if l.starts_with("check") { Kind::Check } else if l.contains('\n') { Kind::Program } else { Kind::Math };
        s.regions.push(Region { id: i as u32 + 1, kind, text: l.to_string(), ..Default::default() });
    }
    s
}
fn run(lines: &[&str]) -> eval::SheetOut { eval::run(&sheet(lines)) }
/// The SI value of the last region's result.
fn val(lines: &[&str]) -> f64 {
    let s = sheet(lines);
    let o = eval::run(&s);
    if let Some(e) = o.regions.iter().find_map(|r| r.error.clone()) { panic!("{lines:?}: {}", e.msg); }
    let mut env = eval::Env::new();
    let mut known = vec![];
    let mut last = f64::NAN;
    for l in lines {
        match crate::parse::statement(l, &known).unwrap() {
            crate::parse::Stmt::Assign { name, e, .. } => { let v = env.eval(&e).unwrap(); last = v.x(); env.vars.insert(eval::canon(&name), v); known.push(name); }
            crate::parse::Stmt::Show { e } => last = env.eval(&e).unwrap().x(),
            crate::parse::Stmt::Func { name, params, e } => { env.funcs.insert(eval::canon(&name), (params, e)); }
            _ => {}
        }
    }
    last
}
fn result(lines: &[&str]) -> String { let o = run(lines); let r = o.regions.last().unwrap(); r.error.as_ref().map(|e| format!("ERR {}", e.msg)).unwrap_or(r.result.clone()) }
fn error(lines: &[&str]) -> String { run(lines).regions.last().unwrap().error.clone().map(|e| e.msg).unwrap_or_default() }

#[test]
fn temperatures() {
    assert!(close(val(&["T = 20 °C"]), 293.15, 1e-12));
    assert!(close(val(&["T = 68 °F"]), 293.15, 1e-12));
    assert!(close(val(&["T = -40 °C"]), 233.15, 1e-12));
    assert!(close(val(&["T = -40 °F"]), 233.15, 1e-12), "−40 is the same on both scales");
    assert!(close(val(&["T = 0 degF"]), 255.372_222, 1e-6));
    assert!(close(val(&["T = 491.67 °R"]), 273.15, 1e-12));
    assert_eq!(result(&["T = 20 °C"]), "20 °C");
    assert_eq!(result(&["T1 = 20 °C", "T2 = 80 °C", "dT = T2 - T1"]), "60 K", "a difference is not a temperature");
    assert_eq!(result(&["T1 = 20 °C", "T2 = 30 °C", "Tm = (T1 + T2)/2"]), "25 °C", "a mean of temperatures stays a temperature");
    assert_eq!(result(&["T1 = 20 °C", "T2 = T1 + 15 K"]), "35 °C");
    assert_eq!(result(&["T1 = 20 °C", "T2 = T1 + 15 Δ°C"]), "35 °C");
    let mut s = sheet(&["T1 = 20 °C", "T2 = 80 °C", "dT = T2 - T1"]);
    s.regions[2].unit = "°F".into();
    assert_eq!(eval::run(&s).regions[2].result, "108 Δ°F", "a difference shown in °F is a Δ°F");
    s.regions[1].unit = "°F".into();
    assert_eq!(eval::run(&s).regions[1].result, "176 °F");
    s.regions[1].unit = "K".into();
    assert_eq!(eval::run(&s).regions[1].result, "353.1 K");
    let mut s = sheet(&["T = 100 °C"]);
    s.units = "US".into();
    assert_eq!(eval::run(&s).regions[0].result, "212 °F");
}

#[test]
fn dimension_errors_are_caught_on_their_line() {
    let o = run(&["a = 2 m", "b = 3 s", "c = a + b", "d = a * 2"]);
    let e = o.regions[2].error.as_ref().unwrap();
    assert!(e.msg.contains("a length") && e.msg.contains("a time"), "{}", e.msg);
    assert_eq!((e.from, e.to), (4, 9), "the error points at a + b");
    assert!(o.regions[3].error.is_none(), "the rest of the sheet still works");
    assert_eq!(o.regions[3].result, "4 m");
    assert!(error(&["x = 2 m", "y = sin(x)"]).contains("angle"));
    assert!(error(&["x = 2 m", "y = ln(x)"]).contains("plain number"));
    assert!(error(&["x = 2 m", "y = 2^x"]).contains("plain number"));
    assert!(error(&["x = 2 m", "check x < 3 s"]).contains("compare"));
    assert!(error(&["x = sqrt(2 m)"]).contains("no unit; divide by a unit first"));
    assert_eq!(result(&["A = 4 m^2", "x = sqrt(A)"]), "2 m");
    assert_eq!(result(&["T = 8 N*m/rad", "x = cbrt(T/(1 N/m^2))"]), "2 m", "the soft angle tag never blocks a root");
    assert_eq!(result(&["T = 4 N*m/rad", "x = (T*1 m/(1 N))^0.5"]), "2 m");
    assert_eq!(result(&["V = 8 m^3", "x = cbrt(V)"]), "2 m");
    assert_eq!(result(&["A = 4 m^2", "x = A^0.5"]), "2 m");
}

#[test]
fn display_picks_a_good_unit() {
    assert_eq!(result(&["P = 18400 W*1"]), "18.4 kW");
    assert_eq!(result(&["p = 2500000 Pa*1"]), "2.5 MPa");
    assert_eq!(result(&["p = 250 Pa*1"]), "250 Pa");
    assert_eq!(result(&["F = 2 kg * 9.81 m/s^2"]), "19.62 N");
    assert_eq!(result(&["L = 0.25 m*1"]), "250 mm");
    assert_eq!(result(&["L = 2500 m*1"]), "2.5 km");
    assert_eq!(result(&["Q = 120 m^3/h"]), "120 m³/h");
    assert_eq!(result(&["v = 3 m/s"]), "3 m/s");
    assert_eq!(result(&["x = 3 m * 2 N / (4 s)"]), "1.5 W");
    assert_eq!(result(&["k = 0.5 W/(m*K)"]), "0.5 W/(m·K)");
    assert_eq!(result(&["U = 450 W/(m^2*K)"]), "450 W/(m²·K)");
    assert_eq!(result(&["w = 2 kg*m^2/s"]), "2 kg·m²/s");
    assert_eq!(result(&["w = 2 kg*m^2/s*1"]), "2 J·s", "a kind with no unit of its own reads in named units");
    assert_eq!(result(&["r = 3 m / (2 m)"]), "1.5");
    assert_eq!(result(&["θ = 30 deg"]), "30 deg");
    assert_eq!(result(&["θ = 30 deg*1"]), "30°");
    assert_eq!(result(&["I = 8356 cm^4"]), "8356 cm⁴", "an input keeps the unit it was typed in");
    assert_eq!(result(&["D = 1200 mm"]), "1200 mm");
    let mut s = sheet(&["D = 1200 mm", "L = 3 ft"]);
    s.units = "US".into();
    let o = eval::run(&s);
    assert_eq!((o.regions[0].result.as_str(), o.regions[1].result.as_str()), ("3.937 ft", "3 ft"), "a metric input converts in a US sheet; a US input stays");
    let mut s = sheet(&["R = 0.193 ohm/km"]);
    s.units = "US".into();
    assert_eq!(eval::run(&s).regions[0].result, "0.193 ohm/km", "with no US unit for it, an input keeps its own");
    assert_eq!(result(&["n = 1500 rpm"]), "1500 rpm");
    assert_eq!(result(&["n = 1500 rpm*1"]), "157.1 rad/s");
    let mut s = sheet(&["n = 1500 rpm"]);
    s.regions[0].unit = "rpm".into();
    assert_eq!(eval::run(&s).regions[0].result, "1500 rpm");
    let mut s = sheet(&["P = 18.4 kW"]);
    s.regions[0].unit = "hp".into();
    assert_eq!(eval::run(&s).regions[0].result, "24.67 hp");
    s.regions[0].unit = "m".into();
    let o = eval::run(&s);
    assert!(o.regions[0].warn.contains("cannot show"), "{}", o.regions[0].warn);
    assert_eq!(o.regions[0].result, "18.4 kW");
    let mut s = sheet(&["p = 1 MPa", "F = 10 kN", "L = 3 ft"]);
    s.units = "US".into();
    let o = eval::run(&s);
    assert_eq!(o.regions[0].result, "145 psi");
    assert_eq!(o.regions[1].result, "2.248 kip");
    assert_eq!(o.regions[2].result, "3 ft");
}

#[test]
fn number_formatting() {
    assert_eq!(fmt_num(18.4, 4, false).0, "18.4");
    assert_eq!(fmt_num(19.6133, 4, false).0, "19.61");
    assert_eq!(fmt_num(0.00012345, 4, false).0, "123.5×10⁻⁶");
    assert_eq!(fmt_num(1234567.0, 4, false).0, "1.235×10⁶");
    assert_eq!(fmt_num(999999.9, 3, false).0, "1×10⁶");
    assert_eq!(fmt_num(12500.0, 3, true).0, "12.5×10³");
    assert_eq!(fmt_num(-0.5, 4, false).0, "-0.5");
    assert_eq!(fmt_num(0.0, 4, false).0, "0");
    assert_eq!(fmt_num(100.0, 4, false).0, "100");
    assert_eq!(fmt_num(274_863.3, 4, false).0, "274\u{2009}900", "large numbers keep their significant figures, grouped");
    assert_eq!(fmt_num(274_863.3, 4, false).1, "274\\,900");
    assert_eq!(fmt_num(29_007.5, 4, false).0, "29\u{2009}010");
    assert_eq!(fmt_num(1234.6, 4, false).0, "1235", "four digits are not grouped");
    assert_eq!(fmt_num(-56_789.0, 5, false).0, "-56\u{2009}789");
    assert_eq!(fmt_num(1e6, 4, false).1, "1 \\times 10^{6}");
    assert_eq!(fmt_num(f64::NAN, 4, false).0, "—");
}

#[test]
fn arithmetic_and_precedence() {
    assert_eq!(val(&["x = 2 + 3 * 4"]), 14.0);
    assert_eq!(val(&["x = (2 + 3) * 4"]), 20.0);
    assert_eq!(val(&["x = 2^3^2"]), 512.0, "powers group from the right");
    assert_eq!(val(&["x = -2^2"]), -4.0);
    assert_eq!(val(&["x = 2*-3"]), -6.0);
    assert_eq!(val(&["x = 10 / 4 / 5"]), 0.5);
    assert_eq!(val(&["x = 7 - 2 - 1"]), 4.0);
    assert_eq!(val(&["x = 3²"]), 9.0);
    assert_eq!(val(&["x = 2**3"]), 8.0);
    assert_eq!(val(&["x = 1.5e3 + .5"]), 1500.5);
    assert_eq!(val(&["x = 6 × 7 ÷ 2"]), 21.0);
    assert!(close(val(&["x = sin(30 deg)"]), 0.5, 1e-12));
    assert!(close(val(&["x = cos(pi)"]), -1.0, 1e-12));
    assert!(close(val(&["x = cos(π)"]), -1.0, 1e-12));
    assert!(close(val(&["x = tan(45 °)"]), 1.0, 1e-12));
    assert!(close(val(&["x = asin(0.5)"]), std::f64::consts::PI / 6.0, 1e-12));
    assert!(close(val(&["x = ln(e)"]), 1.0, 1e-12));
    assert!(close(val(&["x = log(1000)"]), 3.0, 1e-12));
    assert!(close(val(&["x = exp(0)"]), 1.0, 1e-12));
    assert_eq!(val(&["x = abs(-3 m)"]), 3.0);
    assert_eq!(val(&["x = min(3, 1, 2)"]), 1.0);
    assert_eq!(val(&["x = max(3 m, 400 mm)"]), 3.0);
    assert_eq!(val(&["x = round(2.345, 2)"]), 2.35);
    assert_eq!(val(&["x = floor(2.7)"]), 2.0);
    assert_eq!(val(&["x = ceil(2.1)"]), 3.0);
    assert_eq!(val(&["x = if(2 > 1, 10, 20)"]), 10.0);
    assert_eq!(val(&["x = if(2 < 1, 10, 20)"]), 20.0);
    assert_eq!(val(&["x = if(1 > 0, 1, sqrt(-1))"]), 1.0, "if only works out the branch it takes");
    assert_eq!(val(&["x = hypot(3, 4)"]), 5.0);
    assert!(close(val(&["x = atan2(1, 1)"]), std::f64::consts::FRAC_PI_4, 1e-12));
    assert!(close(val(&["x = 5 %"]), 0.05, 1e-12));
}

#[test]
fn names_greek_and_subscripts() {
    assert_eq!(val(&["sigma_allow = 250 MPa", "x = σ_allow / 2"]), 125e6, "sigma and σ are the same name");
    assert_eq!(val(&["ρ = 1000 kg/m^3", "x = rho * 2"]), 2000.0);
    assert_eq!(val(&["eta_motor = 0.9", "x = η_motor"]), 0.9);
    assert_eq!(val(&["P_in' = 3", "x = P_in' * 2"]), 6.0);
    assert_eq!(val(&["g = 10 m/s^2", "x = g"]), 10.0, "a name on the sheet takes the place of a constant");
    assert!(close(val(&["x = g"]), 9.80665, 1e-12));
    assert!(close(val(&["x = R"]), 8.314462618, 1e-12));
    assert!(close(val(&["x = σ_SB"]), 5.670374419e-8, 1e-12));
}

#[test]
fn units_after_numbers() {
    assert!(close(val(&["Q = 120 m^3/h"]), 120.0 / 3600.0, 1e-12));
    assert!(close(val(&["M = 2.5 kN*m"]), 2500.0, 1e-12));
    assert!(close(val(&["h = 1.2 W/(m^2*K)"]), 1.2, 1e-12));
    assert!(close(val(&["x = 2 m * 3"]), 6.0, 1e-12), "* followed by a number ends the unit");
    assert!(close(val(&["t = 4", "x = 2*t"]), 8.0, 1e-12), "a unit must follow the number directly");
    assert!(close(val(&["t = 4", "x = 2 m*t"]), 8.0, 1e-12), "a name on the sheet is not taken as a unit");
    assert!(close(val(&["x = 2 m*t"]), 2000.0, 1e-12), "without a name t is the tonne");
    assert!(close(val(&["x = 1000 kg/m^3*g"]), 9806.65, 1e-12), "g after a unit is gravity, not grams");
    assert!(close(val(&["f(t) = 2 m*t", "x = f(3)"]), 6.0, 1e-12), "a parameter is not a unit");
    assert_eq!(result(&["plot 2 m*t for t in 0 .. 1"]), "", "the plotted variable is not a unit");
    assert!(run(&["plot 2 m*t for t in 0 .. 1"]).regions[0].plot.as_ref().unwrap().yunit == "m");
    assert!(close(val(&["x = 10 m/s / 2"]), 5.0, 1e-12));
    assert!(close(val(&["v = 3 m/s", "x = 9 m / v"]), 3.0, 1e-12));
    assert!(error(&["x = 2 metres"]).contains("not a unit"));
}

#[test]
fn user_functions_and_vectors() {
    assert_eq!(val(&["f(x) = 3*x^2 + 2", "y = f(2)"]), 14.0);
    assert_eq!(val(&["A(d) = pi*d^2/4", "y = A(2 m)"]), std::f64::consts::PI);
    assert_eq!(val(&["h(a, b) = sqrt(a^2 + b^2)", "y = h(3 m, 4 m)"]), 5.0);
    assert!(error(&["f(x) = x", "y = f(1, 2)"]).contains("takes 1"));
    assert!(error(&["f(x) = f(x)", "y = f(1)"]).contains("more than 40 deep"));
    let o = run(&["x = 0, 0.5 .. 2", "s = sum(x)", "m = mean(x)", "n = len(x)", "y = x^2", "mx = max(y)"]);
    assert_eq!(o.regions[0].result, "[0, 0.5, 1, 1.5, 2]");
    assert_eq!(o.regions[1].result, "5");
    assert_eq!(o.regions[2].result, "1");
    assert_eq!(o.regions[3].result, "5");
    assert_eq!(o.regions[5].result, "4");
    assert_eq!(result(&["x = 0 .. 3"]), "[0, 1, 2, 3]");
    assert_eq!(result(&["L = 0, 1 m .. 3 m"]), "[0, 1, 2, 3] m");
    assert!(result(&["x = 0, 0.1 .. 10"]).starts_with("[0, 0.1, 0.2, … 10]"));
    assert!(error(&["x = 0, -1 .. 10"]).contains("step"));
    assert_eq!(result(&["xs = 0 .. 2", "x = interp(1.5, xs, xs^2)"]), "2.5");
}

#[test]
fn checks_pass_fail_and_utilisation() {
    let o = run(&["sigma = 205 MPa", "sigma_allow = 250 MPa", "check sigma <= sigma_allow"]);
    let c = o.regions[2].check.as_ref().unwrap();
    assert!(c.pass);
    assert!(close(c.ratio.unwrap(), 0.82, 1e-12));
    assert_eq!((c.lhs.as_str(), c.rhs.as_str()), ("205 MPa", "250 MPa"));
    let o = run(&["P = 18.4 kW", "P_motor = 15 kW", "check P_motor >= P"]);
    let c = o.regions[2].check.as_ref().unwrap();
    assert!(!c.pass);
    assert!(close(c.ratio.unwrap(), 18.4 / 15.0, 1e-12), "utilisation is demand over capacity");
    assert_eq!((o.checks, o.failed), (1, 1));
    let o = run(&["a = 300 mm", "check a <= 0.3 m"]);
    assert!(o.regions[1].check.as_ref().unwrap().pass, "equal within rounding passes ≤");
    assert_eq!(o.regions[1].check.as_ref().unwrap().rhs, "300 mm", "the right side is shown in the left side's unit");
    assert!(error(&["check 3"]).contains("compares"));
}

#[test]
fn errors_say_where_and_why() {
    let o = run(&["x = y + 1", "y = 2"]);
    assert!(o.regions[0].error.as_ref().unwrap().msg.contains("further down"), "{:?}", o.regions[0].error);
    let o = run(&["a = 1 m + 1 s", "b = a * 2"]);
    assert!(o.regions[1].error.as_ref().unwrap().msg.contains("error on its own line"));
    assert!(error(&["x = z * 2"]).contains("not defined"));
    assert!(error(&["x = (2 + 3"]).contains("“)”"));
    assert!(error(&["x = 2 + 3)"]).contains("bracket"));
    assert!(error(&["x = 2 +"]).contains("missing"));
    assert!(error(&["x = 2 $"]).contains("“$”"));
    assert!(error(&["x = 1 / 0"]).contains("zero"));
    assert!(error(&["x = sqrt(-4)"]).contains("negative"));
    assert!(error(&["x = foo(2)"]).contains("not a function"));
    assert!(error(&["x = 2 3"]).contains("operator"));
    assert!(error(&["x = kN"]).contains("is a unit"));
    let o = run(&["x = (2 + 3"]);
    let e = o.regions[0].error.as_ref().unwrap();
    assert_eq!((e.from, e.to), (10, 10), "a missing bracket points at the end");
}

#[test]
fn solve_finds_roots() {
    let o = run(&["solve x^2 = 2 for x in 0 .. 3"]);
    assert!(o.regions[0].error.is_none(), "{:?}", o.regions[0].error);
    assert!(close(val(&["x = 0"]), 0.0, 1.0));
    let mut env = eval::Env::new();
    let _ = &mut env;
    assert_eq!(o.regions[0].result, "1.414");
    assert_eq!(o.vars[0].name, "x");
    // Colebrook: ε/D = 0.0001, Re = 1e5 → f ≈ 0.0185 (Moody chart; Haaland gives 0.01848).
    let o = run(&["eps = 0.0001", "Re = 100000", "solve 1/sqrt(f) = -2*log(eps/3.7 + 2.51/(Re*sqrt(f))) for f in 0.005 .. 0.1", "y = f * 2"]);
    assert!(o.regions[2].error.is_none(), "{:?}", o.regions[2].error);
    assert_eq!(o.regions[2].result, "0.01851");
    assert_eq!(o.regions[3].result, "0.03703");
    let o = run(&["solve x^2 = -1 for x in 0 .. 3"]);
    assert!(o.regions[0].error.as_ref().unwrap().msg.starts_with("No root between 0 and 3"), "{:?}", o.regions[0].error);
    let o = run(&["solve x^2 = 4 m^2 for x in 0 m .. 10 m"]);
    assert_eq!(o.regions[0].result, "2 m");
    let mut f = |x: f64| x.cos() - x;
    assert!(close(crate::solve::root(&mut f, 0.0, 1.0).unwrap(), 0.739_085_133_215_160_6, 1e-12));
}

#[test]
fn plots_sample_their_curves() {
    let o = run(&["H_pump(Q) = 60 m - 0.002 m/(m^3/h)^2 * Q^2", "H_sys(Q) = 20 m + 0.001 m/(m^3/h)^2 * Q^2", "plot H_pump(Q), H_sys(Q) for Q in 0 m^3/h .. 150 m^3/h"]);
    let p = o.regions[2].plot.as_ref().unwrap_or_else(|| panic!("{:?}", o.regions[2].error));
    assert_eq!(p.xs.len(), 121);
    assert_eq!(p.xunit, "m³/h");
    assert!(close(p.xs[120], 150.0, 1e-12));
    assert_eq!(p.series.len(), 2);
    assert!(close(p.series[0].ys[0], 60.0, 1e-12) && p.yunit == "m", "{} {}", p.series[0].ys[0], p.yunit);
    assert!(close(p.series[1].ys[120], 42.5, 1e-9));
}

#[test]
fn latex_shows_what_is_computed() {
    let t = |s: &str| crate::latex::stmt(&crate::parse::statement(s, &[]).unwrap());
    assert_eq!(t("P = rho*g*Q*H/eta"), "P = \\frac{\\rho \\cdot g \\cdot Q \\cdot H}{\\eta}");
    assert_eq!(t("sigma_allow = 250 MPa"), "\\sigma_{\\mathrm{allow}} = 250\\,\\mathrm{MPa}");
    assert_eq!(t("Q = 120 m^3/h"), "Q = 120\\,\\mathrm{m^{3}/h}");
    assert_eq!(t("x = sqrt(a^2 + b^2)"), "x = \\sqrt{{a}^{2} + {b}^{2}}");
    assert_eq!(t("x = (a + b)/(c - d)"), "x = \\frac{a + b}{c - d}");
    assert_eq!(t("x = (a + b)*c"), "x = \\left(a + b\\right) \\cdot c");
    assert_eq!(t("x = a - (b - c)"), "x = a - \\left(b - c\\right)");
    assert_eq!(t("check sigma <= sigma_allow"), "\\sigma \\le \\sigma_{\\mathrm{allow}}");
    assert_eq!(t("f(x) = 3*x^2"), "f\\left(x\\right) = 3 \\cdot {x}^{2}");
    assert_eq!(t("T = 20 °C"), "T = 20\\,\\mathrm{{^\\circ}C}");
    assert_eq!(t("x = sin(30 deg)"), "x = \\sin\\left(30\\,\\mathrm{deg}\\right)");
    assert_eq!(t("Re = rho*v*D/mu"), "\\mathrm{Re} = \\frac{\\rho \\cdot v \\cdot D}{\\mu}");
    assert_eq!(t("x = 1.5e-5"), "x = 1.5 \\times 10^{-5}");
    assert_eq!(t("x = 0.0015"), "x = 0.0015");
    assert_eq!(crate::latex::unit("W/(m²·K)"), "\\mathrm{W/(m^{2}\\cdot K)}");
    assert_eq!(crate::latex::unit("m·s⁻¹"), "\\mathrm{m\\cdot s^{-1}}");
    let o = run(&["P = 18400 W*1"]);
    assert_eq!(o.regions[0].result_tex, "18.4\\,\\mathrm{kW}");
}

#[test]
fn whole_sheet_pump_power() {
    // Hydraulic power P = ρ·g·Q·H / η: 1000 × 9.80665 × (120/3600) × 45 / 0.75 = 19 613.3 W.
    let mut s = sheet(&["rho = 1000 kg/m^3", "Q = 120 m^3/h", "H = 45 m", "eta = 0.75", "P = rho*g*Q*H/eta", "P_motor = 22 kW", "check P <= P_motor"]);
    s.regions.insert(0, Region { id: 99, kind: Kind::Text, text: "Pump power".into(), ..Default::default() });
    let o = eval::run(&s);
    assert_eq!(o.regions[5].result, "19.61 kW");
    assert!(o.regions[2].input && !o.regions[5].input);
    let c = o.regions[7].check.as_ref().unwrap();
    assert!(c.pass && close(c.ratio.unwrap(), 19613.3 / 22000.0, 1e-5));
    assert_eq!(o.vars.len(), 6);
    assert_eq!(o.vars[4].name, "P");
    assert_eq!(o.errors, 0);
    let f = Fmt { digits: 3, eng: false, us: true, polar: false, exact: false };
    let o = eval::run_with(&s, &f);
    assert_eq!(o.regions[5].result, "26.3 hp");
}

#[test]
fn tables_define_columns_and_work_out_formulas() {
    let mut s = sheet(&["rho = 1000 kg/m^3"]);
    s.regions.push(Region { id: 2, kind: Kind::Table, data: serde_json::json!({
        "cols": [{ "name": "Q", "unit": "m^3/h" }, { "name": "H", "unit": "m" }, { "name": "P_h", "unit": "kW", "formula": "rho*g*Q*H" }],
        "rows": [["0", "60"], ["50", "55"], ["100", "40"], ["150", "15 m"], ["", ""]] }), ..Default::default() });
    s.regions.push(Region { id: 3, kind: Kind::Math, text: "H_at(q) = interp(q, Q, H)".into(), ..Default::default() });
    s.regions.push(Region { id: 4, kind: Kind::Math, text: "H_75 = H_at(75 m^3/h)".into(), ..Default::default() });
    let o = eval::run(&s);
    let t = o.regions[1].table.as_ref().unwrap();
    assert!(o.regions[1].error.is_none(), "{:?}", o.regions[1].error);
    assert_eq!(t.rows, 4, "trailing empty rows are left out");
    assert_eq!(t.cols[0].cells, ["0", "50", "100", "150"]);
    assert_eq!(t.cols[0].unit, "m³/h");
    // ρgQH: 1000 × 9.80665 × (100/3600) × 40 = 10 896 W.
    assert_eq!(t.cols[2].cells[2], "10.9");
    assert_eq!(t.cols[2].unit, "kW");
    assert_eq!(o.regions[3].result, "47.5 m", "interpolated halfway between 55 m and 40 m");
    assert_eq!(o.vars.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["ρ", "Q", "H", "P_h", "H_75"]);
    assert!(o.regions[1].warn.is_empty(), "a formula that uses other columns is not a typed value");
    // Values typed in the formula row by mistake (with no rows below) are pointed out.
    let mut w = sheet(&[]);
    w.regions.push(Region { id: 1, kind: Kind::Table, data: serde_json::json!({ "cols": [{ "name": "a", "formula": "0.831" }, { "name": "b", "unit": "K", "formula": "=35.71 + 273.15" }, { "name": "c" }],
        "rows": [["", "", ""]] }), ..Default::default() });
    let ow = eval::run(&w);
    assert!(ow.regions[0].warn.starts_with("The formula row of a, b each hold a single value"), "{}", ow.regions[0].warn);
    assert!(ow.regions[0].warn.ends_with("(the table has no rows yet)."), "{}", ow.regions[0].warn);
    // A plain number in a % (or ppm) column takes the column's unit; one typed with a unit, or a name, keeps its own.
    // A table of formulas only has a row for each value its first column works out.
    let mut pc = sheet(&["f = 0.5"]);
    pc.regions.push(Region { id: 2, kind: Kind::Table, data: serde_json::json!({ "cols": [{ "name": "eta", "unit": "%" }, { "name": "c", "unit": "ppm" }],
        "rows": [["80"], ["75 %", "20"], ["f", "3 %"]] }), ..Default::default() });
    pc.regions.push(Region { id: 3, kind: Kind::Table, data: serde_json::json!({ "cols": [{ "name": "a", "formula": "2*eta" }, { "name": "b", "formula": "1" }], "rows": [] }), ..Default::default() });
    let (op, e) = eval::run_env(&pc, &Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
    assert_eq!(e.vars[&eval::canon("eta")].v, [0.8, 0.75, 0.5]);
    assert!(close(e.vars["c"].v[1], 20e-6, 1e-12) && close(e.vars["c"].v[2], 0.03, 1e-12));
    let t = op.regions[2].table.as_ref().unwrap();
    assert_eq!((t.rows, &t.cols[0].cells, &t.cols[1].cells), (3, &vec!["1.6".to_string(), "1.5".into(), "1".into()], &vec!["1".to_string(); 3]));
    // A vector typed as a formula fills the rows itself: no wrong-row warning. A one-entry vector is one choice of if.
    pc.regions.push(Region { id: 4, kind: Kind::Table, data: serde_json::json!({ "cols": [{ "name": "x", "formula": "[1, 2, 3]" }, { "name": "y", "formula": "2*x" }], "rows": [] }), ..Default::default() });
    pc.regions.push(Region { id: 5, kind: Kind::Math, text: "z = if(x > 1, [5], 0)".into(), ..Default::default() });
    pc.regions.push(Region { id: 6, kind: Kind::Math, text: "w = if(x > 1, [5, 6], 0)".into(), ..Default::default() });
    let (op, e) = eval::run_env(&pc, &Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
    assert!(op.regions[3].warn.is_empty() && op.regions[3].table.as_ref().unwrap().rows == 3, "{}", op.regions[3].warn);
    assert_eq!(e.vars["z"].v, [0.0, 5.0, 5.0]);
    assert!(op.regions[5].error.as_ref().unwrap().msg.starts_with("if over 3 values needs choices"));
    // A table of formulas from a long range is refused, not drawn with 100,000 rows.
    let mut big = sheet(&["x = 1 .. 100000"]);
    big.regions.push(Region { id: 2, kind: Kind::Table, data: serde_json::json!({ "cols": [{ "name": "q", "formula": "2*x" }], "rows": [] }), ..Default::default() });
    let ob = eval::run(&big);
    assert!(ob.regions[1].error.as_ref().unwrap().msg.contains("at most 2,000 rows") && ob.regions[1].table.as_ref().unwrap().rows <= 2000, "{:?}", ob.regions[1].error);
    // A cell with the wrong kind of unit is an error on that column, not a crash.
    s.regions[1].data["rows"][1][1] = serde_json::json!("55 s");
    let o = eval::run(&s);
    assert!(o.regions[1].error.as_ref().unwrap().msg.starts_with("H: Row 2"), "{:?}", o.regions[1].error);
    assert!(o.regions[3].error.as_ref().unwrap().msg.contains("error on its own line"));
    // Damaged table data never panics.
    for bad in [serde_json::json!(null), serde_json::json!({"cols": 3}), serde_json::json!({"cols": [{"name": "x"}], "rows": [[1, 2]]}), serde_json::json!({"cols": [{"name": "y", "formula": "=("}], "rows": [["1"]]})] {
        s.regions[1].data = bad;
        let _ = eval::run(&s);
    }
}

#[test]
fn powers_from_a_table_work_entry_by_entry() {
    // A table's columns are vectors even with one row, so a power worked out from them is a vector too.
    let mut s = sheet(&[]);
    s.regions.push(Region { id: 1, kind: Kind::Table, data: serde_json::json!({
        "cols": [{ "name": "pa" }, { "name": "pb" }, { "name": "n" }, { "name": "nb" }], "rows": [["1", "4", "1.25", ""]] }), ..Default::default() });
    for t in ["k = (n - 1)/n", "W = n/(n - 1)*((pb/pa)^k - 1)", "W2 = (pb/pa)^((n - 1)/n)", "v = 0 .. 3", "q = 2^v", "w = 1 .. 3", "r = w^w", "z = v^w",
              "u = (2 m)^(n/n*2)", "e = (2 m)^w", "f = 2^(1 m)",
              "g = (2 m)^((n/n*0.1 + 0.2)*10)", "h = (0.5 rad)^w", "j = (2 m)^nb"] {
        s.regions.push(Region { id: s.regions.len() as u32 + 1, kind: Kind::Math, text: t.into(), ..Default::default() });
    }
    let o = eval::run(&s);
    let r = |i: usize| o.regions[i].error.as_ref().map(|e| format!("ERR {}", e.msg)).unwrap_or(o.regions[i].result.clone());
    assert_eq!(r(1), "[0.2]");
    assert!(r(2).starts_with("[1.59"), "{}", r(2));
    assert!(r(3).starts_with("[1.32"), "{}", r(3));
    assert_eq!(r(5), "[1, 2, 4, 8]");
    assert_eq!(r(7), "[1, 4, 27]");
    assert!(r(8).starts_with("ERR"), "{}", r(8));
    assert_eq!(r(9), "[4] m²");
    assert!(r(10).contains("one power for every entry"), "{}", r(10));
    assert!(r(11).contains("plain number, not"), "{}", r(11));
    assert_eq!(r(12), "[8] m³", "equal to round-off is one power");
    assert_eq!(r(13), "[0.5, 0.25, 0.125]", "an angle's tag is dropped by a power");
    assert!(r(14).contains("not a number"), "{}", r(14));
}

#[test]
fn one_row_columns_and_blank_cells() {
    // A one-entry vector (a one-row table's column) is one value where one is needed, and goes with every entry of a longer vector.
    assert_eq!(result(&["a = [2 m]", "check a <= 3 m"]), "PASS (2 m ≤ 3 m)");
    assert_eq!(result(&["a = [2]", "x = 1 .. 3", "y = x*a + a"]), "[4, 6, 8]");
    assert_eq!(result(&["a = [2]", "y = if(a > 1, 1 m, 2 s)"]), "1 m");
    assert_eq!(result(&["T = [2 s]", "t = 0 s .. T"]), "[0, 1, 2] s");
    assert_eq!(result(&["k = [3]", "solve x^2 = k for x = [1]"]), "x = 1.732");
    assert_eq!(result(&["h0 = [2 m]", "ode h' = -h/(1 s) for t in 0 .. 1 s from h = h0"]), "at t = 1 s: h = 735.8 mm");
    assert_eq!(result(&["Z = [(8 + 6j) Ω, 2 Ω]"]), "[8 + 6j, 2] Ω");
    assert!(error(&["a = [1, 2]", "check a <= 3"]).contains("use max or min"));
    assert!(error(&["x = [1, 2]", "y = x + [1, 2, 3]"]).contains("different lengths"));
    // A failed line is that error, also when its name is a constant's (i, j, e, g); a built-in function stays callable.
    for c in ["i", "j", "e", "g"] { assert!(error(&[&format!("{c} = 1/0"), &format!("y = 2*{c}")]).contains("has an error on its own line"), "{c}"); }
    assert!(error(&["ode h' = -h for t in 0 .. 1 s from h = [1, 2]", "y = h(1 s)"]).contains("h has an error on its own line"));
    assert_eq!(result(&["sqrt = 1/0", "y = sqrt(4)"]), "2");
    assert!(error(&["derivative(x^3, x, [2, 3])"]).ends_with("the point is one real value."));
    assert!(error(&["integral(x, x, [0, 1], 2)"]).ends_with("the limits are each one real value."));
    // A blank cell is refused where it is used: never skipped, never taken as false.
    let mut s = sheet(&[]);
    s.regions.push(Region { id: 1, kind: Kind::Table, data: serde_json::json!({ "cols": [{ "name": "ta" }, { "name": "tb", "unit": "m" }], "rows": [["1", "2"], ["2", ""]] }), ..Default::default() });
    let lines = ["a = tb + 1 m", "b = max(tb)", "c = tb > 1 m", "check tb[2] <= 5 m", "d = if(tb[2] > 1 m, 1, 0)", "f = water_rho(300 K, tb[2]/(1 m)*1 bar)", "n = len(tb)"];
    for (i, t) in lines.iter().enumerate() { s.regions.push(Region { id: 2 + i as u32, kind: if t.starts_with("check") { Kind::Check } else { Kind::Math }, text: t.to_string(), ..Default::default() }); }
    let o = eval::run(&s);
    for (r, t) in o.regions[1..].iter().zip(lines) {
        if t.starts_with("n =") { assert_eq!(r.result, "2"); continue; }
        assert!(r.error.as_ref().is_some_and(|e| e.msg.contains("blank")), "{t}: {:?} {}", r.error, r.result);
    }
}

#[test]
fn notes_after_hash_describe_a_line() {
    let o = run(&["Q = 120 m^3/h  # design flow, from the process data sheet", "x = Q*2 # twice"]);
    assert_eq!(o.regions[0].note, "design flow, from the process data sheet");
    assert_eq!(o.regions[0].latex, "Q = 120\\,\\mathrm{m^{3}/h}");
    assert_eq!(o.regions[1].result, "240 m³/h");
    let o = run(&["x = 2 +  # broken"]);
    assert_eq!(o.regions[0].error.as_ref().unwrap().from, 7, "error positions count from the start of the line");
}

/// Every calc pack is a test: its results are compared with a hand calculation worked out before
/// running (the same formulas evaluated independently), quoted with the source in each pack.
mod packs {
    use super::close;
    use crate::eval::{self, Fmt};

    fn run(id: &str) -> (eval::SheetOut, eval::Env) {
        let s = crate::packs::sheet(id).unwrap_or_else(|| panic!("{id} does not open"));
        let r = eval::run_env(&s, &Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
        let errs: Vec<String> = r.0.regions.iter().filter_map(|o| o.error.as_ref().map(|e| format!("region {}: {}", o.id, e.msg))).collect();
        assert!(errs.is_empty(), "{id}: {errs:?}");
        assert!(r.0.regions.iter().all(|o| o.warn.is_empty()), "{id}: a unit cannot show its value");
        r
    }
    fn v(env: &eval::Env, name: &str) -> f64 { env.vars.get(&eval::canon(name)).unwrap_or_else(|| panic!("{name} missing")).x() }
    fn checks(o: &eval::SheetOut) -> Vec<(bool, f64)> { o.regions.iter().filter_map(|r| r.check.as_ref().map(|c| (c.pass, c.ratio.unwrap_or(f64::NAN)))).collect() }

    /// Every pack works the same with each plain input as a one-entry vector, as a one-row table's column is: same
    /// results (in brackets), same checks, no new errors.
    #[test]
    fn packs_work_with_one_row_inputs() {
        use crate::sheet::Kind;
        let unvec = |s: &str| -> String {
            let t = match s.strip_prefix('[').and_then(|r| r.find(']').map(|e| (r, e))) { Some((r, e)) if !r[..e].contains(", ") => format!("{}{}", &r[..e], &r[e + 1..]), _ => s.into() };
            t.replace(['(', ')'], "")
        };
        for id in crate::packs::PACKS.iter().map(|p| p.id).chain(["getting-started"]) {
            let s = crate::packs::sheet(id).unwrap();
            let o = eval::run(&s);
            let mut v = s.clone();
            for (r, ro) in v.regions.iter_mut().zip(&o.regions) {
                if r.kind != Kind::Math || !ro.input { continue; }
                let (body, note) = r.text.split_at(r.text.find('#').unwrap_or(r.text.len()));
                let Some((name, rhs)) = body.split_once('=') else { continue };
                r.text = format!("{name}= [{}] {note}", rhs.trim());
            }
            let ov = eval::run(&v);
            for ((a, b), r) in o.regions.iter().zip(&ov.regions).zip(&s.regions) {
                let at = format!("{id}: {}", r.text);
                assert_eq!(a.error.as_ref().map(|e| &e.msg), b.error.as_ref().map(|e| &e.msg), "{at}");
                assert_eq!(a.check.as_ref().map(|c| c.pass), b.check.as_ref().map(|c| c.pass), "{at}");
                if !a.input && r.kind == Kind::Math { assert_eq!(unvec(&a.result), unvec(&b.result), "{at}"); }
            }
        }
    }

    #[test]
    fn all_packs_open_and_list() {
        let cards = crate::packs::cards();
        assert_eq!(cards.len(), 39);
        for c in &cards { assert!(!c.name.is_empty() && !c.desc.is_empty() && !c.field.is_empty() && c.checks > 0, "{}", c.id); }
    }

    #[test]
    fn getting_started_works_out_with_no_errors() {
        // The sheet that teaches the app must itself be right: M = 12 × 6²/8 = 54 kN·m; Wallis's cubic root 2.0946.
        let (o, e) = run("getting-started");
        assert!(close(v(&e, "M"), 54_000.0, 1e-9));
        assert!(close(v(&e, "r"), 2.094_551_48, 1e-7));
        assert!(close(v(&e, "H_75"), 37.5, 1e-9));
        assert_eq!(o.regions.iter().find(|r| r.name == "dT").unwrap().result, "15 K");
        // T = 2.5 kN × 0.2 m = 500 N·m; I = 230/(8 + 6j) = 230 (8 − 6j)/100 = 18.4 − 13.8j A; |I| = 23 A.
        assert_eq!(o.regions.iter().find(|r| r.name == "T").unwrap().result, "500 N·m");
        assert_eq!(o.regions.iter().find(|r| r.name == "I").unwrap().result, "(18.4 − 13.8j) A");
        assert!(close(v(&e, "I_rms"), 23.0, 1e-12));
        assert!(checks(&o)[0].0);
    }

    #[test]
    fn shaft() {
        // ω = 1480 × 2π/60 = 154.99 rad/s; T = 75 000/154.99 = 483.9 N·m; τ = 16 × 483.9/(π 0.06³) = 11.41 MPa;
        // d_min = ∛(16 × 483.9/(π 40e6)) = 39.50 mm; θ = 483.9 × 0.8/(79.3e9 × 1.2723e-6) = 3.837e-3 rad = 0.2198°.
        let (o, e) = run("shaft");
        assert!(close(v(&e, "T"), 483.917_06, 1e-6));
        assert!(close(v(&e, "tau"), 11.410_043e6, 1e-6));
        assert!(close(v(&e, "d_min"), 39.496_658e-3, 1e-6));
        assert!(close(v(&e, "theta"), 3.836_920_8e-3, 1e-6));
        assert!(o.regions.iter().any(|r| r.result == "0.2198°"), "the twist shows in degrees");
        assert!(o.regions.iter().any(|r| r.result == "483.9 N·m"));
        assert!(checks(&o).iter().all(|c| c.0));
        assert!(close(checks(&o)[2].1, 0.879_357, 1e-5));
    }

    #[test]
    fn tank() {
        // V = π 3²/4 × 4 = 28.27 m³; V_w = 25.45 m³; m = 25.45 t; p = 1000 × 9.80665 × 3.6 = 35.30 kPa; t = 25.45/20 = 1.272 h.
        let (o, e) = run("tank");
        assert!(close(v(&e, "V"), 28.274_334, 1e-6));
        assert!(close(v(&e, "m_l"), 25_446.900, 1e-6));
        assert!(close(v(&e, "p_b"), 35_303.94, 1e-6));
        assert!(close(v(&e, "t_fill"), 1.272_345 * 3600.0, 1e-6));
        assert!(o.regions.iter().any(|r| r.result == "1.272 h"), "a time of an hour or more shows in hours");
        assert!(checks(&o)[0].0 && close(checks(&o)[0].1, 0.636_17, 1e-4));
    }

    #[test]
    fn thermal_expansion() {
        // ΔT = 165 K; ΔL = 12e-6 × 50 × 165 = 99 mm; σ = 200e9 × 12e-6 × 165 = 396 MPa; A = π/4 (168.3² − 154.1²) = 3596 mm²; F = 1424 kN.
        let (o, e) = run("thermal-expansion");
        assert!(close(v(&e, "dT"), 165.0, 1e-9));
        assert!(close(v(&e, "dL"), 0.099, 1e-9));
        assert!(close(v(&e, "sigma_r"), 396e6, 1e-9));
        assert!(close(v(&e, "F_r"), 1_423_863.79, 1e-6));
        let c = checks(&o);
        assert!(c[0].0 && close(c[0].1, 0.825, 1e-9));
        assert!(!c[1].0, "the fully restrained case fails, as the pack explains");
    }

    #[test]
    fn pipe_wall() {
        // t = 4.0 MPa × 168.3/(2 (138 + 4.0 × 0.4)) = 2.411 mm; + 1.5 = 3.911 mm; /(1 − 0.125) = 4.470 mm ≤ 7.11 mm.
        let (o, e) = run("pipe-wall");
        assert!(close(v(&e, "t"), 2.411_174_8e-3, 1e-6));
        assert!(close(v(&e, "t_req"), 4.469_914e-3, 1e-6));
        assert!(checks(&o)[0].0 && close(checks(&o)[0].1, 0.628_680, 1e-5));
    }

    #[test]
    fn column() {
        // P_cr = π² × 200e9 × 603.8e-8/4² = 744.9 kN; σ = 138.5 MPa; r = 33.50 mm; λ = 119.4; 200/(744.9/3) = 0.805.
        let (o, e) = run("column");
        assert!(close(v(&e, "P_cr"), 744_908.39, 1e-6));
        assert!(close(v(&e, "sigma_cr"), 138.458_81e6, 1e-6));
        assert!(close(v(&e, "lambda"), 119.400_07, 1e-6));
        assert!(o.regions.iter().any(|r| r.result == "744.9 kN"));
        assert!(checks(&o).iter().all(|c| c.0));
        assert!(close(checks(&o)[0].1, 0.805_468, 1e-5));
    }

    #[test]
    fn cable_drop() {
        // sin φ = √(1 − 0.86²) = 0.5103; ΔV = √3 × 132.5 × 0.08 km × (0.193 × 0.86 + 0.08 × 0.5103) Ω/km = 3.797 V = 0.949 %.
        let (o, e) = run("cable-drop");
        assert!(close(v(&e, "dV"), 3.796_858_6, 1e-6));
        assert!(close(v(&e, "dV_pct"), 0.009_492_15, 1e-6));
        assert!(o.regions.iter().any(|r| r.result == "0.9492 %"));
        assert!(o.regions.iter().any(|r| r.result == "PASS (0.9492 % ≤ 3 %)"), "a check reads in the unit its name is shown in");
        assert!(checks(&o)[0].0 && close(checks(&o)[0].1, 0.316_405, 1e-5));
    }

    #[test]
    fn ac_circuit() {
        // ω = 100π = 314.16 rad/s; Z_L = 8 + 9.4248j Ω; I_L = 230/Z_L = 12.040 − 14.184j A, |I_L| = 18.605 A; PF_L = 8/|Z_L| = 0.64713;
        // Z_C = −21.2207j Ω; Y = 1/Z_L + jωC = 0.052347 − 0.014546j S; I = 230 Y = 12.0398 − 3.34556j A, |I| = 12.4960 A, ∠ −15.529°;
        // S = V I* = 2769.15 + 769.48j VA; PF = 2769.15/2873.98 = 0.96349.
        let (o, e) = run("ac-circuit");
        let z = |n: &str| { let x = e.vars.get(&eval::canon(n)).unwrap(); (x.v[0], x.im.first().copied().unwrap_or(0.0)) };
        assert!(close(z("I").0, 12.039_801_5, 1e-8) && close(z("I").1, -3.345_562_35, 1e-8));
        assert!(close(z("S").0, 2_769.154_35, 1e-8) && close(z("S").1, 769.479_34, 1e-8));
        assert!(close(v(&e, "I_L_rms"), 18.604_953_5, 1e-8));
        assert!(close(v(&e, "PF_L"), 0.647_128_8, 1e-6));
        assert!(close(v(&e, "I_rms"), 12.495_983_7, 1e-8));
        assert!(close(v(&e, "phi").to_degrees(), -15.529_293, 1e-6));
        assert!(close(v(&e, "PF"), 0.963_493_7, 1e-7));
        for (want, why) in [("(8 + 9.425j) Ω", "rectangular with its unit"), ("(12.04 − 3.346j) A", "the supply current"), ("-21.22j Ω", "pure imaginary, no brackets"), ("314.2 rad/s", "ω in its unit"), ("2.769 kW", "real power")] {
            assert!(o.regions.iter().any(|r| r.result == want), "{why}: {want}");
        }
        assert!(checks(&o).iter().all(|c| c.0));
        let mut s = crate::packs::sheet("ac-circuit").unwrap();
        s.polar = true;
        assert!(eval::run(&s).regions.iter().any(|r| r.result == "12.5∠-15.53° A"), "polar form");
    }

    #[test]
    fn insulated_pipe() {
        // r₁ = 84.15 mm, r₂ = 134.15 mm; R_ins = ln(1.59418)/(2π 0.040) = 1.85558 K·m/W; R_o = 1/(2π 0.13415 × 10) = 0.118640 K·m/W;
        // q = 160/1.97422 = 81.045 W/m; Q = 8.1045 kW over 100 m; T_s = 20 + 81.045 × 0.11864 = 29.615 °C.
        let (o, e) = run("insulated-pipe");
        assert!(close(v(&e, "R_ins"), 1.855_578_16, 1e-8));
        assert!(close(v(&e, "R_o"), 0.118_639_54, 1e-8));
        assert!(close(v(&e, "q"), 81.044_760_3, 1e-8));
        assert!(close(v(&e, "Q"), 8_104.476_03, 1e-8));
        assert!(close(v(&e, "T_s") - 273.15, 29.615_113_1, 1e-8));
        assert!(o.regions.iter().any(|r| r.result == "29.62 °C") && o.regions.iter().any(|r| r.result == "81.04 W/m"));
        let c = checks(&o);
        assert!(c[0].0 && c[0].1.is_nan(), "no utilisation for absolute temperatures");
        assert!(c[1].0 && close(c[1].1, 0.810_447_6, 1e-6));
    }

    #[test]
    fn fillet_weld() {
        // f_vw,d = 490/(√3 × 0.9 × 1.25) = 251.468 MPa; F_w,Rd = 251.468 × 6 = 1508.81 N/mm; F_w,Ed = 250 000/300 = 833.33 N/mm;
        // F_Rd = 1508.81 × 300 = 452.64 kN; utilisation 0.5523; length limit max(30, 36) = 36 mm.
        let (o, e) = run("fillet-weld");
        assert!(close(v(&e, "f_vw_d"), 251.468_117e6, 1e-8));
        assert!(close(v(&e, "F_w_Rd"), 1_508_808.70, 1e-8));
        assert!(close(v(&e, "F_Rd"), 452_642.61, 1e-8));
        assert!(o.regions.iter().any(|r| r.result == "1509 N/mm") && o.regions.iter().any(|r| r.result == "PASS (150 mm ≥ 36 mm)"));
        let c = checks(&o);
        assert!(c.iter().all(|c| c.0) && close(c[0].1, 0.552_312_1, 1e-6));
    }

    #[test]
    fn rc_filter() {
        // τ = 1.6 kΩ × 100 nF = 160 µs; f_c = 1/(2π τ) = 994.72 Hz; H(5 kHz) = 1/(1 + j 2π 5000 τ) = 0.038072 − 0.19137j;
        // |H| = 0.19512 → −14.194 dB; ∠ −78.748°; attenuation 14.194 dB ≥ 12 dB.
        let (o, e) = run("rc-filter");
        assert!(close(v(&e, "f_c"), 994.718_394, 1e-8));
        let h = e.vars.get("H_s").unwrap();
        assert!(close(h.v[0], 0.038_071_761, 1e-7) && close(h.im[0], -0.191_369_543, 1e-7));
        assert!(close(v(&e, "G_s"), -14.193_970_4, 1e-8));
        assert!(close(v(&e, "phi_s").to_degrees(), -78.748_274_3, 1e-8));
        assert!(o.regions.iter().any(|r| r.result == "994.7 Hz") && o.regions.iter().any(|r| r.result == "0.03807 − 0.1914j"), "a ratio, not an angle");
        assert!(checks(&o)[0].0);
        let plots: Vec<_> = o.regions.iter().filter_map(|r| r.plot.as_ref()).collect();
        assert!(plots.len() == 2 && plots.iter().all(|p| p.logx && p.xunit == "Hz"));
        let p = plots[0];
        assert!(close(p.xs[0], 10.0, 1e-12) && close(*p.xs.last().unwrap(), 100_000.0, 1e-9) && close(p.xs[30], 100.0, 1e-9), "evenly spaced in decades");
        assert!(close(p.series[0].ys[60], 20.0 * (1.0 / (1.0f64 + (1000.0 / 994.718_394f64).powi(2)).sqrt()).log10(), 1e-6), "−3 dB near the cut-off");
        assert_eq!(plots[1].yunit, "°");
    }

    #[test]
    fn flange_bolts() {
        // H = π/4 0.2² 2e6 = 62 831.9 N; H_p = 2 0.008 π 0.2 3 2e6 = 60 318.6 N; W_m1 = 123 150.4 N; W_m2 = π 0.008 0.2 69e6 = 346 831.8 N;
        // A_m = max(716.0, 2016.5) mm² = 2016.5 mm²; A_b = 12 × 225.2 = 2702.4 mm²; utilisation 0.74618.
        let (o, e) = run("flange-bolts");
        assert!(close(v(&e, "W_m1"), 123_150.432, 1e-8) && close(v(&e, "W_m2"), 346_831.829, 1e-8));
        assert!(close(v(&e, "A_m"), 2016.464122e-6, 1e-8) && close(v(&e, "A_b"), 2702.4e-6, 1e-12));
        assert!(checks(&o)[0].0 && close(checks(&o)[0].1, 2016.464122 / 2702.4, 1e-8));
    }

    #[test]
    fn tank_heating() {
        // m = 4990 kg; UA = 5 × 18 = 90 W/K; τ = 4990 × 4182/90 = 231 868.7 s; t = τ ln((50 000 − 90×5)/(50 000 − 90×50)) = 19 771.4 s = 5.4921 h;
        // without losses 4990 × 4182 × 45/50 000 = 18 781.4 s = 5.2170 h: the losses add about 5 %.
        let (o, e) = run("tank-heating");
        assert!(close(v(&e, "tau"), 231_868.666_7, 1e-9));
        assert!(close(v(&e, "t"), 19_771.426_09, 1e-8) && close(v(&e, "t_0"), 18_781.362, 1e-8));
        assert!(o.regions.iter().any(|r| r.result == "5.492 h") && checks(&o)[0].0);
    }

    #[test]
    fn three_phase() {
        // I_1 = 75 000/(√3 400 0.82) = 132.016 A; S_1 = 91.463 kVA; Q_1 = 52.350 kvar; Q_c = 75 000 (0.69800 − 0.32868) = 27.699 kvar;
        // I_2 = 113.951 A; ω = 314.16 rad/s; C = 27 699/(3 × 314.16 × 400²) = 183.68 µF.
        let (o, e) = run("three-phase");
        assert!(close(v(&e, "I_1"), 132.016_068, 1e-8) && close(v(&e, "I_2"), 113.950_711, 1e-8));
        assert!(close(v(&e, "Q_c"), 27_699.014_14, 1e-8) && close(v(&e, "C"), 183.684_792e-6, 1e-8));
        assert!(o.regions.iter().any(|r| r.result == "314.2 rad/s") && o.regions.iter().any(|r| r.result == "183.7 µF"));
        assert!(checks(&o)[0].0);
    }

    #[test]
    fn spring() {
        // C = 8; K_B = 34/29 = 1.17241; k = 81e9 × 0.003⁴/(8 × 0.024³ × 8) = 7415.77 N/m; y = 20.227 mm; τ = K_B 8 150 0.024/(π 0.003³) = 398.07 MPa;
        // S_ut = 2211/3^0.145 = 1885.41 MPa; τ_allow = 848.44 MPa (Shigley Table 10-6, 45 %).
        let (o, e) = run("spring");
        assert!(close(v(&e, "k"), 7415.771484, 1e-9) && close(v(&e, "tau"), 398.070294e6, 1e-8));
        assert!(close(v(&e, "S_ut"), 1885.411539e6, 1e-8) && close(v(&e, "y"), 20.22716e-3, 1e-7));
        assert!(o.regions.iter().any(|r| r.result == "7.416 N/mm") && checks(&o)[0].0 && close(checks(&o)[0].1, 0.469_182, 1e-5));
    }

    #[test]
    fn belt_drive() {
        // θ = π − 2 asin(240/1600) = 2.840456 rad (162.75°); v = 1450 × 2π/60 × 0.08 = 12.1475 m/s; ΔT = 617.411 N; e^(0.3θ) = 2.344652;
        // T_2 = 459.161 N; T_1 = 1076.572 N; n_2 = 580 rpm; L = 2.497646 m.
        let (o, e) = run("belt-drive");
        assert!(close(v(&e, "theta"), 2.840_456_108, 1e-9) && close(v(&e, "v"), 12.147_491_59, 1e-9));
        assert!(close(v(&e, "T_1"), 1076.572291, 1e-8) && close(v(&e, "T_2"), 459.160873, 1e-8));
        assert!(close(v(&e, "L"), 2.497_645_943, 1e-9));
        assert!(o.regions.iter().any(|r| r.result == "580 rpm") && o.regions.iter().any(|r| r.result == "162.7°"));
        // With its numbers put in, the angle in the exponent reads in radians.
        let mut s = crate::packs::sheet("belt-drive").unwrap();
        s.subst = true;
        let r = eval::run(&s).regions.into_iter().find(|r| r.name == "R").unwrap();
        assert!(r.subst_tex.contains("2.84\\,\\mathrm{rad}") && !r.subst_tex.contains("circ"), "{}", r.subst_tex);
        assert!(checks(&o)[0].0);
    }

    #[test]
    fn parallel_pipes() {
        // K_i = f L/D ρ/(2A²): K_1 = 8.08948e7, K_2 = 1.55529e8 Pa/(m³/s)²; Q_1/Q_2 = √(K_2/K_1) = 1.38659; Q_1 = 58.099 m³/h,
        // Q_2 = 41.901 m³/h; Δp = K_1 Q_1² = 21.069 kPa; v_1 = 2.0548 m/s, v_2 = 2.3155 m/s.
        let (o, e) = run("parallel-pipes");
        assert!(close(v(&e, "Q_1") * 3600.0, 58.099_058_17, 1e-8) && close(v(&e, "Q_2") * 3600.0, 41.900_941_83, 1e-8));
        assert!(close(v(&e, "dp_12"), 21_069.487_2, 1e-8) && close(v(&e, "v_2"), 2.315_535_421, 1e-8));
        assert!(o.regions.iter().any(|r| r.result == "Q_1 = 58.1 m³/h, Q_2 = 41.9 m³/h") && checks(&o)[0].0);
    }

    #[test]
    fn speed_control() {
        // scipy.signal and numpy: plant poles −8.41520, −32.08480 rad/s, gain K/(bR + K²) = 1.851852 rad/(s·V); closed-loop
        // poles −22.07297, −9.21352 ± 5.32652j; gain crossover 8.294868 rad/s, phase margin 70.59258°; step overshoot
        // 2.23082 %, peak 0.39515 s, rise time (10–90 %) 0.178698 s, settling (2 %) 0.445124 s.
        let (o, e) = run("speed-control");
        let p = e.vars.get("p_P").unwrap();
        assert!(close(p.v[0], -8.415_199_62, 1e-8) && close(p.v[1], -32.084_800_38, 1e-8) && p.im.is_empty());
        let t = e.vars.get("p_T").unwrap();
        assert!(close(t.v[0], -9.213_516_2, 1e-7) && close(t.im[0], 5.326_521_38, 1e-7) && close(t.im[1], -5.326_521_38, 1e-7) && close(t.v[2], -22.072_967_59, 1e-8));
        assert!(close(v(&e, "k_P"), 1.851_851_851_851_85, 1e-12) && close(v(&e, "k_T"), 1.0, 1e-12));
        assert!(close(v(&e, "ω_c"), 8.294_868_335_213_51, 1e-9) && close(v(&e, "PM").to_degrees(), 70.592_575_573_523_66, 1e-9));
        assert!(close(v(&e, "OS"), 0.022_308_215_6, 1e-6) && close(v(&e, "t_r"), 0.178_698_404_9, 1e-5) && close(v(&e, "t_s"), 0.445_124, 1e-5));
        assert!(checks(&o).iter().all(|c| c.0) && checks(&o).len() == 3 && o.regions.iter().all(|r| r.error.is_none()));
        assert!(o.regions.iter().filter(|r| r.plot.is_some()).count() == 2);
    }

    #[test]
    fn harmonics() {
        // numpy on the same 1,000 samples: rms 7.1850539316 A (by hand √(10² + 1.5² + 1²)/√2), THD √(1.5² + 1²)/10 =
        // 0.180278, winding heat 0.5 Ω × trapezoid(i², t) = 5.16242092 J; the lines at 50, 250 and 350 Hz are 10, 1.5 and
        // 1 A exactly (ten whole cycles); scipy butter(4, 100, fs=5000) by sosfilt: i_f at samples 300 and 1000 =
        // −9.83772297178 and −9.83772218026 A.
        let (o, e) = run("harmonics");
        assert!(close(v(&e, "I_rms"), 7.185_053_931_599_957, 1e-12) && close(v(&e, "I_h"), 7.185_053_931_599_957, 1e-12));
        assert!(close(v(&e, "THD"), (3.25f64).sqrt() / 10.0, 1e-9) && close(v(&e, "THD_h"), (3.25f64).sqrt() / 10.0, 1e-12));
        assert!(close(v(&e, "Q_w"), 5.162_420_915_811_854, 1e-12) && close(v(&e, "f_d"), 50.0, 1e-9));
        assert!(close(v(&e, "A_1"), 10.0, 1e-12) && close(v(&e, "A_5"), 1.5, 1e-12) && close(v(&e, "A_7"), 1.0, 1e-12));
        let f = e.vars.get("i_f").unwrap();
        assert!(close(f.v[299], -9.837_722_971_782_295, 1e-10) && close(f.v[999], -9.837_722_180_259_462, 1e-10));
        assert!(checks(&o).iter().all(|c| c.0) && checks(&o).len() == 2 && o.regions.iter().all(|r| r.error.is_none()));
        assert_eq!(o.regions.iter().filter(|r| r.plot.is_some()).count(), 2);
    }

    #[test]
    fn orifice_meter() {
        // Python on its own: water at 20 °C and 4 bar by the iapws package (ρ = 998.342673 kg/m³, μ = 1.00150518 mPa·s);
        // ISO 5167-2's Reader-Harris/Gallagher equation written out again and the flow solved by brentq: q_m =
        // 12.9543400 kg/s (46.713043 m³/h), Re_D = 161 052.11, C = 0.60884253, permanent loss 16 054.777 Pa; 10 m of pipe
        // by Colebrook 2 306.501 Pa.
        let (o, e) = run("orifice-meter");
        assert!(close(v(&e, "ρ"), 998.342_673_053_698_7, 1e-9) && close(v(&e, "μ"), 0.001_001_505_183_795_422_6, 1e-9));
        assert!(close(v(&e, "q_m"), 12.954_340_019_052_928, 1e-8) && close(v(&e, "Q") * 3600.0, 46.713_042_853_254_97, 1e-8));
        assert!(close(v(&e, "Re_D"), 161_052.110_620_474_18, 1e-8) && close(v(&e, "C"), 0.608_842_527_535_591_4, 1e-9));
        assert!(close(v(&e, "q_h"), v(&e, "q_m"), 1e-12) && close(v(&e, "Δp_loss"), 16_054.777_302_108_922, 1e-8));
        assert!(close(v(&e, "Δp_pipe"), 2_306.501_124_562_633_3, 1e-8));
        assert!(checks(&o).iter().all(|c| c.0) && checks(&o).len() == 3 && o.regions.iter().all(|r| r.error.is_none()));
        assert_eq!(o.regions.iter().filter(|r| r.plot.is_some()).count(), 1);
    }

    #[test]
    fn double_pipe() {
        // Python on its own (iapws water at 26 °C and 72 °C, 3 bar; Gnielinski, resistances and ε-NTU written again):
        // Re 19 954.738 and 19 947.531, h 3 844.0956 and 4 230.2848 W/(m²·K), U 1 358.3109 W/(m²·K), NTU 0.51033003,
        // ε 0.35254968, Q 28 742.389 W, outlets 37.915729 °C and 62.846418 °C; the LMTD 44.903744 K gives the same Q.
        let (o, e) = run("double-pipe");
        assert!(close(v(&e, "Re_c"), 19_954.738_215_139_61, 1e-8) && close(v(&e, "Re_h"), 19_947.530_613_520_01, 1e-8));
        assert!(close(v(&e, "h_c"), 3_844.095_603_738_563, 1e-8) && close(v(&e, "h_h"), 4_230.284_825_165_917, 1e-8));
        assert!(close(v(&e, "U"), 1_358.310_881_476_177_9, 1e-8) && close(v(&e, "NTU"), 0.510_330_029_693_407_9, 1e-8));
        assert!(close(v(&e, "ε"), 0.352_549_676_117_455_75, 1e-8) && close(v(&e, "Q"), 28_742.389_057_952_554, 1e-8));
        assert!(close(v(&e, "T_co") - 273.15, 37.915_728_947_634_626, 1e-8) && close(v(&e, "T_ho") - 273.15, 62.846_418_128_753_875, 1e-8));
        assert!(close(v(&e, "ΔT_lm"), 44.903_743_880_017_71, 1e-8) && close(v(&e, "Q_lm"), v(&e, "Q"), 1e-12));
        assert!(checks(&o).iter().all(|c| c.0) && checks(&o).len() == 3 && o.regions.iter().all(|r| r.error.is_none()));
        assert_eq!(o.regions.iter().filter(|r| r.plot.is_some()).count(), 1);
    }

    #[test]
    fn short_circuit() {
        // Python on its own (IEC 60909 written again): Z_Q 0.704 mΩ, X_Q 0.70050618 mΩ, R_T 1.68 mΩ, X_T 9.4518570 mΩ,
        // K_T 0.96335442, R_L 1.0775862 mΩ; Z_k = 2.7660722 + 11.005994j mΩ; I_k 21 367.774 A, κ 1.4810839, i_p 44 756.277 A;
        // a fault at the start of one cable: I_kT 24 369.824 A, κ 1.6046334, m 0.099377325, I_th 25 552.052 A, needing
        // 79.910666 mm² for 0.2 s.
        let (o, e) = run("short-circuit");
        assert!(close(v(&e, "X_Q"), 0.000_700_506_181_907_832_5, 1e-10) && close(v(&e, "X_T"), 0.009_451_856_960_407_304, 1e-10));
        assert!(close(v(&e, "K_T"), 0.963_354_419_348_047_4, 1e-10) && close(v(&e, "R_L"), 0.001_077_586_206_896_551_7, 1e-10));
        let z = e.vars.get("Z_k").unwrap();
        assert!(close(z.v[0], 0.002_766_072_249_592_054_6, 1e-10) && close(z.im[0], 0.011_005_994_355_761_81, 1e-10));
        assert!(close(v(&e, "I_k"), 21_367.773_940_025_03, 1e-10) && close(v(&e, "i_p"), 44_756.276_686_541, 1e-10));
        assert!(close(v(&e, "I_kT"), 24_369.824_394_286_705, 1e-10) && close(v(&e, "m_dc"), 0.099_377_324_545_512_07, 1e-9));
        assert!(close(v(&e, "I_th"), 25_552.052_274_065_11, 1e-10) && close(v(&e, "A_min"), 79.910_665_523_689_06e-6, 1e-10));
        assert!(checks(&o).iter().all(|c| c.0) && checks(&o).len() == 3 && o.regions.iter().all(|r| r.error.is_none()));
    }

    #[test]
    fn shaft_fatigue() {
        // Python on its own (Shigley's forms written again): k_a 0.79777704, k_b 0.83560545, S_e 229.98626 MPa; K_f 1.595,
        // K_fs 1.45; σ_a 76.155640 MPa, τ_m 46.154933 MPa, σ_m' 79.942690 MPa; n_f 2.2371854 (Goodman), n_y 5.2531157;
        // L10 of C 30.7 kN at 2.5 kN and 1450 rpm 21 285.107 h.
        let (o, e) = run("shaft-fatigue");
        assert!(close(v(&e, "S_e"), 229_986_261.656_521_47, 1e-10) && close(v(&e, "σ_a"), 76_155_640.269_471_9, 1e-10));
        assert!(close(v(&e, "σ_m'"), 79_942_689.836_159_83, 1e-10) && close(v(&e, "n_f"), 2.237_185_366_502_493_4, 1e-10));
        assert!(close(v(&e, "n_y"), 5.253_115_664_848_773, 1e-10) && close(v(&e, "L_10h") / 3600.0, 21_285.107_494_252_872, 1e-10));
        assert!(checks(&o).iter().all(|c| c.0) && checks(&o).len() == 3 && o.regions.iter().all(|r| r.error.is_none()));
        assert_eq!(o.regions.iter().filter(|r| r.plot.is_some()).count(), 1);
    }

    #[test]
    fn box_beam() {
        // scipy.optimize.minimize (SLSQP, from four starts, all to the same point): b 0.12260859 m, h 0.30652147 m,
        // t 4 mm, A 3.3690405e-3 m²; the deflection limit, the thinnest wall and h = 2.5b bind; σ 308.97364 MPa,
        // δ 24 mm, mass 158.68181 kg.
        let (o, e) = run("box-beam");
        assert!(close(v(&e, "b"), 0.122_608_59, 1e-7) && close(v(&e, "h"), 0.306_521_47, 1e-7) && close(v(&e, "t"), 0.004, 1e-8));
        assert!(close(v(&e, "A"), 3.369_040_463_767_685e-3, 1e-8) && close(v(&e, "m"), 158.681_805_843_453_1, 1e-8));
        assert!(close(v(&e, "sigma"), 308_973_641.739, 1e-7) && close(v(&e, "delta"), 0.024, 1e-8));
        // Every check passes, the deflection's at its limit.
        assert!(checks(&o).iter().all(|c| c.0) && checks(&o).len() == 4, "{:?}", checks(&o));
        let opt = o.regions.iter().find(|r| r.result.contains("min =")).unwrap();
        assert!(opt.result.contains("limited by 5*w_s*L^4/(384*E*I_x(b, h, t)) <= delta_max and t >= t_min and h <= 2.5*b"), "{}", opt.result);
        assert_eq!(o.regions.iter().filter(|r| r.plot.is_some()).count(), 1);
    }

    #[test]
    fn ahu_coil() {
        // Python on its own (ASHRAE's relations written again, saturation by the iapws package): W_o 0.014225787, W_r
        // 0.0093001049, mixed 0.010777809 at 54 368.065 J/kg and 26.716876 °C; coil 0.0088599731, 35 451.027 J/kg; 3.0407051
        // kg/s of dry air; condensate 0.0058315748 kg/s; load 57 203.791 W, sensible 42 646.574 W; dew points 12.218452 and
        // 12.946382 °C; outdoor wet bulb 23.454186 °C; equivalent diameter 0.83995861 m.
        let (o, e) = run("ahu-coil");
        assert!(close(v(&e, "W_o"), 0.014_225_786_610_223_676, 1e-9) && close(v(&e, "W_r"), 0.009_300_104_899_629_407, 1e-9));
        assert!(close(v(&e, "h_m"), 54_368.064_653_976_3, 1e-9) && close(v(&e, "T_m") - 273.15, 26.716_876_172_453_89, 1e-9));
        assert!(close(v(&e, "m_a"), 3.040_705_084_522_570_7, 1e-9) && close(v(&e, "m_w"), 0.005_831_574_755_981_522, 1e-8));
        assert!(close(v(&e, "Q"), 57_203.790_654_783_785, 1e-9) && close(v(&e, "Q_s"), 42_646.574_108_343_49, 1e-9));
        assert!(close(v(&e, "T_dpc") - 273.15, 12.218_452_085_594_89, 1e-8) && close(v(&e, "T_dpr") - 273.15, 12.946_382_287_239_715, 1e-8));
        assert!(close(v(&e, "T_wbo") - 273.15, 23.454_186_385_732_67, 1e-8) && close(v(&e, "D_eq"), 0.839_958_613_755_126_1, 1e-12));
        assert!(checks(&o).iter().all(|c| c.0) && checks(&o).len() == 4 && o.regions.iter().all(|r| r.error.is_none()));
        assert_eq!(o.regions.iter().filter(|r| r.plot.is_some()).count(), 1);
        // Dry outdoor air: the mix is drier than the coil's leaving air, no condensate forms, and the check says so.
        let mut s = crate::packs::sheet("ahu-coil").unwrap();
        s.regions.iter_mut().find(|r| r.text.starts_with("RH_o = ")).unwrap().text = "RH_o = 10 %".into();
        let o = eval::run(&s);
        assert!(o.regions.iter().any(|r| r.check.as_ref().is_some_and(|c| !c.pass)), "negative condensate must fail");
    }

    #[test]
    fn tank_drain() {
        // Exact: √h = √h₀ − (C_d A_o/A_t) √(2g)/2 · t; A_o = 1.9635e-3 m²; empties at t_e = 786.94 s; after 10 min
        // h = 0.112859 m ≥ 0.1 m; the outflow then is C_d A_o √(2gh) = 1.8104 L/s.
        let (o, e) = run("tank-drain");
        assert!(close(v(&e, "h_10"), 0.112_859_097_128_226, 1e-8) && close(v(&e, "h_x"), 0.112_859_097_128_226, 1e-12));
        assert!(close(v(&e, "t_e"), 786.935_862_178, 1e-12) && checks(&o)[0].0);
        let q = 0.62 * 0.001_963_495_408_49 * (2.0 * 9.80665 * 0.112_859_097_128f64).sqrt();
        assert!(close(v(&e, "Q_10"), q, 1e-7) && o.regions.iter().all(|r| r.error.is_none()));
        assert!(o.regions.iter().any(|r| r.plot.is_some()));
    }

    #[test]
    fn pump_test() {
        // Least squares (numpy.polyfit) through the six test points: a = 61.992857 m, b = 0.0094 m/(m³/h),
        // c = −0.00178857 m/(m³/h)², R² = 0.999991; k = 23/90² = 0.00283951 m/(m³/h)²; the curves meet at
        // Q = 101.787 m³/h, H = 44.419 m (scipy brentq).
        let (o, e) = run("pump-test");
        let h = 3600.0;
        assert!(close(v(&e, "a"), 61.992_857_142_86, 1e-9) && close(v(&e, "b") / h, 0.0094, 1e-8) && close(v(&e, "c") / (h * h), -0.001_788_571_428_57, 1e-9));
        assert!(close(v(&e, "Q_op") * h, 101.787_026_624_8, 1e-9) && close(v(&e, "H_op"), 44.418_984_216, 1e-9) && checks(&o)[0].0);
        assert!(o.regions.iter().all(|r| r.error.is_none()) && o.regions.iter().any(|r| r.result.ends_with("R² = 1.0000")));
        assert!(o.regions.iter().any(|r| r.plot.as_ref().is_some_and(|p| p.series.len() == 3 && p.series[2].points && p.series[2].xs.len() == 6)));
    }

    #[test]
    fn rankine() {
        // Independent IAPWS-IF97 values (another implementation): h₁ = 3214.374 kJ/kg, s₁ = 6.771192 kJ/(kg·K) at 40 bar,
        // 400 °C; h₂s = 2144.459; h₂ = h₁ − 0.85 (h₁ − h₂s) = 2304.946, x₂ = 0.883390, 45.81 °C; h₃ = 191.812,
        // v₃ = 1.010261 L/kg; w_p = v₃ Δp/0.75 = 5.37459; q_in = 3017.187; η = (909.427 − 5.375)/3017.187 = 0.299634;
        // P = 20 × 904.05 = 18.081 MW; Q_cond = 42.263 MW. Steam tables give 3213.6 kJ/kg and 6.7690 at 40 bar, 400 °C.
        let (o, e) = run("rankine");
        assert!(close(v(&e, "h_1"), 3_214_373.508_87, 1e-9) && close(v(&e, "s_1"), 6_771.191_993_87, 1e-9));
        assert!(close(v(&e, "h_2s"), 2_144_459.331_47, 1e-8) && close(v(&e, "x_2"), 0.883_389_726_14, 1e-8));
        assert!(close(v(&e, "T_2"), 318.957_548_207, 1e-9) && close(v(&e, "h_3"), 191_812.295_194, 1e-8));
        assert!(close(v(&e, "eta_th"), 0.299_634_254_08, 1e-8) && close(v(&e, "P_net"), 18_081_049.29, 1e-8));
        assert!(close(v(&e, "Q_cond"), 42_262_683.26, 1e-8) && checks(&o)[0].0);
        assert!(o.regions.iter().all(|r| r.error.is_none()) && o.regions.iter().any(|r| r.result == "18.08 MW"));
    }

    #[test]
    fn pipe_regimes() {
        // A = π 0.0266²/4 = 5.5572e-4 m²; Q_1 = 0.05 m³/h: v = 0.024993 m/s, Re = 663.48 (laminar), f = 64/Re = 0.096461,
        // Δp = f L/D ρ v²/2 = 22.606 Pa. Q_2 = 3 m³/h: v = 1.49957 m/s, Re = 39 808.7, Colebrook with ε/D = 0.0016917 gives
        // f = 0.0264692 (Haaland 0.0262), Δp = 22 331.7 Pa ≤ 30 kPa.
        let (o, e) = run("pipe-regimes");
        assert!(close(v(&e, "Re_1"), 663.478_000_02, 1e-8) && close(v(&e, "f_1"), 0.096_461_374_75, 1e-8));
        assert!(close(v(&e, "f_2"), 0.026_469_227_09, 1e-8) && close(v(&e, "dp_1"), 22.606_381_36, 1e-8));
        assert!(close(v(&e, "dp_2"), 22_331.678_32, 1e-8) && checks(&o)[0].0);
        assert!(o.regions.iter().all(|r| r.error.is_none()) && o.regions.iter().any(|r| r.plot.as_ref().is_some_and(|p| p.series[0].ys.iter().all(|y| y.is_finite()))));
    }

    #[test]
    fn pump_power() {
        // P_h = 998 × 9.80665 × (120/3600) × 45 = 14 680.6 W; /0.75 = 19 574.1 W; /0.93 = 21 047.4 W; ×1.15 = 22 510.2 W.
        let (o, e) = run("pump-power");
        assert!(close(v(&e, "P_h"), 14_680.555, 1e-6));
        assert!(close(v(&e, "P_shaft"), 19_574.073, 1e-6));
        assert!(close(v(&e, "P_in"), 21_047.391, 1e-6));
        assert!(close(v(&e, "P_req"), 22_510.184, 1e-6));
        assert_eq!(checks(&o).len(), 1);
        assert!(checks(&o)[0].0 && close(checks(&o)[0].1, 0.750_34, 1e-4));
        assert!(o.regions.iter().any(|r| r.result == "14.68 kW"));
    }

    #[test]
    fn npsh() {
        // NPSHa = (101 325 − 7 385)/(992.2 × 9.80665) + 2 − 0.8 = 10.855 m ≥ 4.5 + 1 m.
        let (o, e) = run("npsh");
        assert!(close(v(&e, "NPSH_a"), 10.854_52, 1e-6));
        assert!(checks(&o)[0].0 && close(checks(&o)[0].1, 0.506_70, 1e-4));
    }

    #[test]
    fn pipe_pressure_drop() {
        // v = 0.03333/(π 0.1541²/4) = 1.7872 m/s; Re = 274 863; Colebrook (ε/D = 2.92×10⁻⁴) f = 0.017067
        // (the Moody chart reads about 0.017); Δp = (f L/D + K) ρ v²/2 = 57.68 kPa; h_L = 5.894 m.
        let (o, e) = run("pipe-dp");
        assert!(close(v(&e, "v"), 1.787_243, 1e-6));
        assert!(close(v(&e, "Re"), 274_863.3, 1e-6));
        assert!(close(v(&e, "f"), 0.017_066_69, 1e-6));
        assert!(close(v(&e, "dp"), 57_680.44, 1e-5));
        assert!(close(v(&e, "h_L"), 5.893_55, 1e-5));
        assert!(checks(&o)[0].0);
    }

    #[test]
    fn operating_point() {
        // Between 120 and 160 m³/h the pump line is 46 − 13 (q − 120)/40; with 20 + 0.0012 q² they meet at q = 133.85 m³/h, H = 41.50 m.
        let (o, e) = run("operating-point");
        assert!(close(v(&e, "Q_op") * 3600.0, 133.849_63, 1e-6));
        assert!(close(v(&e, "H_op"), 41.498_87, 1e-6));
        assert!(checks(&o)[0].0);
        let plot = o.regions.iter().find_map(|r| r.plot.clone()).unwrap();
        assert_eq!(plot.series.len(), 2);
        assert!(close(plot.series[0].ys[0], 62.0, 1e-9) && close(plot.series[1].ys[0], 20.0, 1e-9));
    }

    #[test]
    fn compressor() {
        // (n−1)/n = 0.27/(1.27 × 0.78) = 0.272562; H_p = 8314.46/18.5 × 303.15/0.272562 × (3^0.272562 − 1) = 174.51 kJ/kg;
        // T2 = 303.15 × 3^0.272562 = 135.83 °C; P_gas = 2.5 × 174.51/0.78 = 559.3 kW; P_shaft = 570.7 kW.
        let (o, e) = run("compressor");
        assert!(close(v(&e, "x"), 0.272_562_08, 1e-7));
        assert!(close(v(&e, "H_p"), 174_505.2, 1e-6));
        assert!(close(v(&e, "T_2") - 273.15, 135.830_6, 1e-6));
        assert!(close(v(&e, "P_shaft"), 570_726.07, 1e-6));
        assert!(o.regions.iter().any(|r| r.result == "135.8 °C"), "the discharge temperature shows in °C");
        assert!(checks(&o).iter().all(|c| c.0));
    }

    #[test]
    fn compressor_datasheet() {
        // Case 1, section 1: p 7.013 → 18.513 bar a, k̄ 1.255, η 80.5 %: x = 0.255/(1.255 × 0.805) = 0.252412;
        // H = 0.9785 × 8.314463 × 313.15/0.0199/x × (2.63981^x − 1) = 140.823 kJ/kg; T_d = 313.15 × 0.982/0.975 × 2.63981^x
        // = 129.815 °C; P = 52 000/3600 × H/0.805 = 2526.84 kW; Q = 9526.74 m³/h; 52.467 MMSCFD (725.865 mol/s, at 60 °F and
        // 14.696 psia: 1.195291 mol per standard cubic foot). Section 2: 123.641 kJ/kg,
        // 2289.65 kW; P_tol = 1.04 × (2526.84 + 2289.65 + 180) = 5196.35 kW. Speed from the fitted curve 0.99930, turndown 32.87 %.
        let (o, e) = run("compressor-datasheet");
        assert!(close(v(&e, "H_1"), 140_822.625, 1e-7));
        assert!(close(v(&e, "T_d1") - 273.15, 129.814_747, 1e-7));
        assert!(close(v(&e, "P_1"), 2_526_837.99, 1e-7));
        assert!(close(v(&e, "Q_s1") * 3600.0, 9_526.744_48, 1e-7));
        assert!(close(v(&e, "Qstd_1") * 86_400.0 / 1.195_291_106_2 / 1e6, 52.467_191_9, 1e-7));
        assert!(close(v(&e, "H_2"), 123_641.029, 1e-7));
        assert!(close(v(&e, "P_tol"), 5_196_346.15, 1e-7));
        assert!(close(v(&e, "s_1"), 0.999_303_05, 1e-6));
        assert!(close(v(&e, "TD_1"), 0.328_675_23, 1e-5));
        assert_eq!(e.vars[&eval::canon("P_1")].v.len(), 3, "a column per case");
        let t = o.regions.iter().find_map(|r| r.table.as_ref().filter(|t| t.cols[0].name == "p_s1")).expect("the worked-out table");
        assert_eq!((t.rows, t.cols[0].cells[0].as_str()), (3, "7.013"), "a table of formulas has a row per case");
        assert_eq!(o.regions.iter().filter(|r| r.plot.is_some()).count(), 3);
        assert!(checks(&o).iter().all(|c| c.0));
    }

    #[test]
    fn heat_exchanger() {
        // Q = 3 × 2200 × 50 = 330 kW; m_c = 330 000/(4180 × 20) = 3.947 kg/s; LMTD = 30/ln(75/45) = 58.73 K; A = 330 000/(350 × 58.73) = 16.05 m².
        let (o, e) = run("hx-lmtd");
        assert!(close(v(&e, "Q"), 330_000.0, 1e-9));
        assert!(close(v(&e, "m_c"), 3.947_368, 1e-6));
        assert!(close(v(&e, "LMTD"), 58.728_456, 1e-6));
        assert!(close(v(&e, "A_req"), 16.054_52, 1e-6));
        assert!(checks(&o)[0].0 && close(checks(&o)[0].1, 0.802_73, 1e-4));
    }

    #[test]
    fn pressure_vessel() {
        // In the corroded condition (UG-27): R = 600 + 1.5 = 601.5 mm, t = 12 − 1.5 = 10.5 mm.
        // σ_h = 1.5 × 1203/(2 × 10.5) = 85.93 MPa; σ_l = 42.96 MPa; t = 1.5 × 601.5/(138 × 0.85 − 0.9) + 1.5 = 9.251 mm.
        // Limits of UG-27(c)(1): 7.751 mm ≤ R/2 = 300.75 mm; 1.5 MPa ≤ 0.385 × 138 × 0.85 = 45.16 MPa.
        let (o, e) = run("pressure-vessel");
        assert!(close(v(&e, "sigma_h"), 85.928_571e6, 1e-6));
        assert!(close(v(&e, "sigma_l"), 42.964_286e6, 1e-6));
        assert!(close(v(&e, "t_req"), 9.251_289e-3, 1e-6));
        assert_eq!(checks(&o).iter().filter(|c| c.0).count(), 5);
    }

    #[test]
    fn beams() {
        // M = 12 × 6²/8 = 54 kN·m; σ = 54e3/557.1e-6 = 96.93 MPa; δ = 5 × 12e3 × 6⁴/(384 × 200e9 × 8356e-8) = 12.12 mm ≤ 24 mm.
        // Cantilever: M = 25 kN·m; δ = 10e3 × 2.5³/(3 × 200e9 × 8356e-8) = 3.117 mm ≤ 13.9 mm.
        let (o, e) = run("beams");
        assert!(close(v(&e, "M_max"), 54_000.0, 1e-9));
        assert!(close(v(&e, "sigma"), 96.930_533e6, 1e-6));
        assert!(close(v(&e, "delta"), 12.117_042e-3, 1e-6));
        assert!(close(v(&e, "delta_c"), 3.116_523e-3, 1e-6));
        assert!(o.regions.iter().any(|r| r.result == "54 kN·m"), "moments show in kN·m");
        assert!(checks(&o).iter().all(|c| c.0));
        assert!(close(checks(&o)[0].1, 0.504_88, 1e-4));
    }

    #[test]
    fn bolt() {
        // A_s = π/4 (16 − 1.8764)² = 156.67 mm² (ISO table: 157); F_i = 0.75 × 156.67 × 580 = 68.15 kN; T = 0.2 × 68.15 × 0.016 = 218.1 N·m;
        // F_b = 68.15 + 0.25 × 30 = 75.65 kN ≤ 90.87 kN.
        let (o, e) = run("bolt");
        assert!(close(v(&e, "A_s"), 156.668_14e-6, 1e-6));
        assert!(close(v(&e, "F_i"), 68_150.64, 1e-6));
        assert!(close(v(&e, "T"), 218.082_06, 1e-6));
        assert!(close(v(&e, "sigma_b"), 482.871_9e6, 1e-6));
        assert!(o.regions.iter().any(|r| r.result == "218.1 N·m"));
        assert!(checks(&o).iter().all(|c| c.0));
    }

    #[test]
    fn motor() {
        // P_in = 75/0.95 = 78.95 kW; I = 78 947/(√3 × 400 × 0.86) = 132.5 A; S = 91.80 kVA; Q = 46.84 kvar; I_start = 927.5 A.
        let (o, e) = run("motor");
        assert!(close(v(&e, "I_FL"), 132.500_83, 1e-6));
        assert!(close(v(&e, "S"), 91_799.27, 1e-6));
        assert!(close(v(&e, "Q_r"), 46_844.62, 1e-6));
        assert!(close(v(&e, "I_start"), 927.505_8, 1e-6));
        assert!(o.regions.iter().any(|r| r.result == "91.8 kVA") && o.regions.iter().any(|r| r.result == "46.84 kvar"));
        assert!(checks(&o)[0].0 && close(checks(&o)[0].1, 0.828_13, 1e-4));
    }
}

#[test]
fn equations_with_numbers_substituted() {
    let mut s = sheet(&["rho = 998 kg/m^3", "Q = 120 m^3/h", "H = 45 m", "eta = 0.75", "P = rho*g*Q*H/eta", "A = pi*(2 m)^2/4", "s_x = -3 m", "y = s_x^2", "check P <= 30 kW"]);
    assert!(eval::run(&s).regions[4].subst_tex.is_empty(), "off unless the sheet shows numbers");
    s.subst = true;
    let o = eval::run(&s);
    assert_eq!(o.regions[4].subst_tex, "\\frac{998\\,\\mathrm{kg/m^{3}} \\cdot 9.807\\,\\mathrm{m/s^{2}} \\cdot 120\\,\\mathrm{m^{3}/h} \\cdot 45\\,\\mathrm{m}}{0.75}");
    assert!(o.regions[0].subst_tex.is_empty(), "an input is not repeated");
    assert!(o.regions[5].subst_tex.is_empty(), "π alone is not a substitution");
    assert_eq!(o.regions[7].subst_tex, "{\\left(-3\\,\\mathrm{m}\\right)}^{2}", "a negative value is bracketed under a power");
    assert!(o.regions[8].subst_tex.contains("\\le 30\\,\\mathrm{kW}"));
    let mut s = sheet(&["P = 75 kW", "n = 1480 rpm", "T = P/n", "x = T*2"]);
    s.regions[2].unit = "N*m".into();
    s.subst = true;
    assert_eq!(eval::run(&s).regions[3].subst_tex, "483.9\\,\\mathrm{N\\cdot m} \\cdot 2", "a value is put in with the unit it is shown in");
    let s2 = Sheet { subst: true, ..Default::default() };
    assert!(Sheet::from_json(&s2.json()).unwrap().subst, "the setting is saved with the sheet");
}

#[test]
fn torque_reads_in_newton_metres() {
    // Issue 2: 120 N × 0.35 m = 42 N·m, not 42 J; w L²/8 = 12 kN/m × 36 m²/8 = 54 kN·m; P/n = 75 kW/(1480 × 2π/60 s⁻¹) = 483.9 N·m.
    assert_eq!(result(&["F = 120 N", "d = 0.35 m", "T = F*d"]), "42 N·m");
    assert_eq!(result(&["F = 120 N", "d = 0.35 m", "T = F*d/2 + 1 N*m"]), "22 N·m", "a moment keeps its reading through plain factors and sums");
    assert_eq!(result(&["M = 12 kN/m * (6 m)^2/8"]), "54 kN·m");
    assert_eq!(result(&["T = 75 kW/(1480 rpm)"]), "483.9 N·m");
    assert_eq!(result(&["F = 20 N", "T = F*2 mm"]), "40 N·mm");
    assert_eq!(result(&["E = 2 kW * 3 h"]), "21.6 MJ", "a power times a time is an energy");
    let mut s = sheet(&["F = 100 lbf", "T = F*3 ft"]);
    s.units = "US".into();
    assert_eq!(eval::run(&s).regions[1].result, "300 lbf·ft");
    let o = run(&["F = 120 N", "d = 0.35 m", "T = F*d", "E = 2 kW * 3 h"]);
    assert_eq!(o.regions[2].units[..3], ["N·m", "kN·m", "N·mm"], "torque units first for a moment");
    assert!(o.regions[3].units.contains(&"N·m".to_string()) && o.regions[3].units[0] == "J", "and offered for any energy");
    // A torque typed with its unit keeps the reading; a torque times an angle is work (review of 0.1.8).
    assert_eq!(result(&["M2 = 50 N*m", "M3 = M2*2"]), "100 N·m");
    assert_eq!(result(&["M2 = 50 N*m", "M2 + M2"]), "100 N·m");
    assert_eq!(result(&["E = 50 J", "E*2"]), "100 J", "an energy typed in J stays an energy");
    assert_eq!(result(&["F = 20 kN", "d = 1 m", "M = F*d", "W = M*(90 deg)"]), "31.42 kJ");
    let mut s = sheet(&["T = 120 N * 0.35 m"]);
    s.regions[0].unit = "kN·m".into();
    assert_eq!(eval::run(&s).regions[0].result, "0.042 kN·m");
}

#[test]
fn complex_numbers() {
    // Issue 1. (3 + 4j)(1 − 2j) = 3 − 6j + 4j + 8 = 11 − 2j; (3 + 4j)/(1 − 2j) = (3 + 4j)(1 + 2j)/5 = (−5 + 10j)/5 = −1 + 2j.
    assert_eq!(result(&["z = 3 + 4j", "z*(1 - 2j)"]), "11 − 2j");
    assert_eq!(result(&["z = 3 + 4j", "z/(1 - 2j)"]), "-1 + 2j");
    assert_eq!(result(&["j*j"]), "-1", "j² is real");
    assert_eq!(result(&["i^2"]), "-1", "i is the same unit");
    assert_eq!(result(&["exp(j*pi) + 1"]), "0", "Euler's identity, the round-off tidied");
    assert_eq!(result(&["z = 3 + 4j", "abs(z)"]), "5");
    assert_eq!(result(&["z = 3 + 4j", "arg(z)"]), "53.13°");
    assert_eq!(result(&["z = 3 + 4j", "conj(z)"]), "3 − 4j");
    assert_eq!(result(&["z = 3 + 4j", "re(z) + im(z)"]), "7");
    assert_eq!(result(&["sqrt(-3 - 4j)"]), "1 − 2j", "principal root");
    assert_eq!(result(&["z = 3 + 4j", "z^2"]), "-7 + 24j");
    assert_eq!(result(&["z = 3 + 4j", "ln(z)"]), "1.609 + 0.9273j");
    assert_eq!(result(&["polar(2, 90 deg)"]), "2j");
    assert_eq!(result(&["Z = (3 + 4j) kΩ"]), "(3 + 4j) kΩ", "a unit after brackets, kept as typed");
    assert_eq!(result(&["V = 10 V", "Z = (3 + 4j) kΩ", "I = V/Z"]), "(1.2 − 1.6j) mA");
    assert_eq!(result(&["X = 5j mA"]), "5j mA");
    assert_eq!(result(&["x = 0j", "check x < 1"]), "PASS (0 < 1)", "0j is real");
    assert!(run(&["Z = (8 + 6j) Ω"]).regions[0].input, "a complex number written out is an input");
    assert!(!run(&["x = 2 + 3"]).regions[0].input, "a sum still shows its result");
    assert_eq!(result(&["x = 1, 2 .. 3", "x*(1 + 1j)"]), "[1 + 1j, 2 + 2j, 3 + 3j]");
    assert_eq!(result(&["x = 1, 2 .. 3", "sum(x*1j)"]), "6j");
    assert_eq!(result(&["j = 3", "2*j + 4j"]), "6 + 4j", "a name on the sheet takes j's place; 4j stays imaginary");
    // Real-only places say so.
    for (lines, msg) in [
        (&["z = 3 + 4j", "check z <= 5"][..], "A check needs a real value"),
        (&["z = 3 + 4j", "z < 5"][..], "Complex values cannot be compared"),
        (&["z = 3 + 4j", "min(z, 1)"][..], "min needs real values"),
        (&["x = 0 .. 1j"][..], "A range needs a real value"),
        (&["3 + 4j Ω"][..], "Cannot add a plain number and"),
        (&["z = 1j", "z/(0j)"][..], "Division by zero"),
        (&["(2 + 1j) m ^ (1j)"][..], "A complex power needs a plain number"),
        (&["F = 10 kN", "A = 2 m^2", "(F/A) MPa"][..], "A unit after brackets needs a plain number inside"),
    ] { assert!(error(lines).starts_with(msg), "{lines:?}: {}", error(lines)); }
    let o = run(&["z = 1j", "plot z*x for x in 0 .. 1", "solve z*x = 1 for x in 0 .. 2"]);
    assert!(o.regions[1].error.as_ref().unwrap().msg.starts_with("A plot shows real values"));
    assert!(o.regions[2].error.as_ref().unwrap().msg.starts_with("solve needs a real value"));
    // Polar form, and the substituted line brackets a complex value.
    let mut s = sheet(&["Z = (3 + 4j) Ω", "I = 10 V/Z"]);
    s.polar = true;
    s.subst = true;
    let o = eval::run(&s);
    assert_eq!(o.regions[0].result, "5∠53.13° Ω");
    assert_eq!(o.regions[1].result, "2∠-53.13° A");
    s.polar = false;
    let o = eval::run(&s);
    assert_eq!(o.regions[1].subst_tex, "\\frac{10\\,\\mathrm{V}}{\\left(3 + 4\\,\\mathrm{j}\\right)\\,\\mathrm{\\Omega }}");
    assert_eq!(o.regions[0].latex, "Z = \\left(3 + 4\\,\\mathrm{j}\\right)\\,\\mathrm{\\Omega }");
    // j drawn upright when it is the imaginary unit; a parameter, a plot variable or a name on the sheet stays italic.
    let o = run(&["w = 2", "Z = 3 + j*w", "f(j) = j^2", "plot i*w for i in 0 .. 1", "j = 5", "k = j*2"]);
    let tex: Vec<&str> = o.regions.iter().map(|r| r.latex.as_str()).collect();
    assert_eq!(tex[1..], ["Z = 3 + \\mathrm{j} \\cdot w", "f\\left(j\\right) = {j}^{2}", "i \\cdot w \\quad \\text{for } i \\in \\left[0, 1\\right]", "j = 5", "k = j \\cdot 2"]);
    assert!(!crate::sheet::Sheet::from_json(&serde_json::to_string(&s).unwrap()).unwrap().polar);
}

#[test]
fn angular_frequency_and_named_units() {
    // ω = 2π × 50 Hz = 314.16 rad/s = 3000 rpm; 50 Hz = 3000 rpm (one revolution a cycle); 1480 rpm = 24.667 Hz.
    assert_eq!(result(&["f = 50 Hz", "w = 2*pi*f"]), "314.2 rad/s");
    assert_eq!(result(&["w = 2*pi/(20 ms)"]), "314.2 rad/s");
    assert_eq!(result(&["f = 50 Hz", "w = 2*pi*f", "w/(2*pi)"]), "50 Hz");
    let shown = |lines: &[&str], unit: &str| { let mut s = sheet(lines); s.regions.last_mut().unwrap().unit = unit.into(); eval::run(&s).regions.last().unwrap().result.clone() };
    assert_eq!(shown(&["f = 50 Hz"], "rpm"), "3000 rpm");
    assert_eq!(shown(&["f = 50 Hz", "w = 2*pi*f"], "rpm"), "3000 rpm");
    assert_eq!(shown(&["f = 50 Hz", "w = 2*pi*f"], "Hz"), "50 Hz");
    assert_eq!(shown(&["f = 50 Hz"], "rad/s"), "314.2 rad/s");
    assert_eq!(shown(&["n = 1480 rpm"], "Hz"), "24.67 Hz");
    // Nothing worked out from ω is an angle: Q = ωL/R and 1/(1 + jωτ) are plain numbers.
    assert_eq!(result(&["f = 50 Hz", "w = 2*pi*f", "Q = w*30 mH/(10 Ω)"]), "0.9425");
    assert_eq!(result(&["f = 50 Hz", "w = 2*pi*f", "X = w*30 mH"]), "9.425 Ω");
    assert!(run(&["f = 50 Hz"]).regions[0].units.contains(&"rad/s".to_string()));
    // Review of 0.1.11: 1/(2π) undoes the radians (the textbook natural frequency), ω on a plot's x axis, ω and f on one plot.
    assert_eq!(result(&["k = 1000 N/m", "m = 0.1 kg", "f_n = 1/(2*pi)*sqrt(k/m)"]), "15.92 Hz");
    assert_eq!(shown(&["tau = 1 ms", "f_c = 1/(2*pi)/tau"], "Hz"), "159.2 Hz");
    assert_eq!(result(&["f = 50 Hz", "w = 2*pi*f", "w*(1/(2*pi))"]), "50 Hz");
    let o = run(&["f = 50 Hz", "w = 2*pi*f", "plot x*1 s for x in w .. 2*w", "plot w, f for x in 0 .. 1"]);
    let (p, q) = (o.regions[2].plot.as_ref().unwrap(), o.regions[3].plot.as_ref().unwrap());
    assert!(close(p.xs[0], 314.159_265, 1e-8) && p.xunit == "rad/s", "{:?}", &p.xs[..2]);
    assert!(q.yunit == "rad/s" && close(q.series[1].ys[0], 314.159_265, 1e-8), "f drawn as 2π f on a rad/s axis");
    // Every automatic label is a unit that can be typed back, with the same dimension.
    for e in 0..625 {
        let p = |k: u32| (e / 5u32.pow(k) % 5) as i8 - 2;
        let dim = [p(0), p(1), p(2), p(3), 0, 0, 0, 0];
        if dim == [0; 8] { continue; }
        let l = units::label(&dim);
        let u = units::parse(&l).unwrap_or_else(|e| panic!("{dim:?} → {l}: {e}"));
        assert!(units::same(&u.dim, &dim), "{dim:?} → {l}");
    }
    // Kinds with no unit of their own read in named SI units, not base units.
    for (line, want) in [("q = 81 W/m", "81 W/m"), ("R = 1.86 K*m/W*1", "1.86 m·K/W"), ("G = 3 kg/(m^2*s)*1", "3 kg/(m²·s)"), ("k = 5 W/K*1", "5 W/K"),
        ("p = 4 N*s*1", "4 N·s"), ("E = 2 V/m*1", "2 V/m"), ("I = 2 kg*m^2*1", "2 kg·m²"), ("x = 2 W/m^2*1", "2 W/m²")] {
        assert_eq!(result(&[line]), want, "{line}");
        assert!(units::parse(&result(&[line]).split_once(' ').unwrap().1.replace('·', "*")).is_ok(), "{line}: the label is a unit that can be typed");
    }
}

#[test]
fn complex_numbers_for_ac_analysis() {
    // 10 Ω∠30° = 8.660 + 5j Ω; par(10, −20j) = −200j/(10 − 20j) = 8 − 4j; cosh(1 + j) = 0.83373 + 0.98890j; sin(2j) = 3.6269j;
    // db(1/(1 + j)) = 20 log₁₀(0.70711) = −3.0103.
    assert_eq!(result(&["Z = 10 Ω∠30°"]), "(8.66 + 5j) Ω");
    assert_eq!(result(&["V = 230 V/_-30 deg"]), "(199.2 − 115j) V", "/_ is the typed form of ∠");
    assert_eq!(result(&["2*10∠90°"]), "20j", "∠ binds before ×");
    assert_eq!(result(&["V = 230∠-30"]), "199.2 − 115j", "a bare number after ∠ is in degrees");
    assert_eq!(result(&["10^2∠30°"]), "86.6 + 50j", "∠ does not bind inside a power");
    assert!(error(&["plot x for x in -10 °C .. 50 °C log"]).starts_with("A log scale needs a range above zero"));
    assert_eq!(result(&["par(10 Ω, -20j Ω)"]), "(8 − 4j) Ω");
    assert_eq!(result(&["par(2 Ω, 2 Ω, 1 Ω)"]), "500 mΩ");
    assert_eq!(result(&["cosh(1 + 1j)"]), "0.8337 + 0.9889j");
    assert_eq!(result(&["sin(2j)"]), "3.627j");
    assert_eq!(result(&["db(1/(1 + 1j))"]), "-3.01");
    assert_eq!(error(&["par(1 Ω, 0 Ω)"]), "par of a zero value (a short circuit).");
    assert!(error(&["db(2 V)"]).starts_with("db needs a plain number"));
    assert!(error(&["plot x for x in 0 Hz .. 1 kHz log"]).starts_with("A log scale needs a range above zero"));
    assert_eq!(run(&["Z = 10 Ω∠30°"]).regions[0].latex, "Z = 10\\,\\mathrm{\\Omega }\\angle 30\\,\\mathrm{{^\\circ}}");
    // A table of impedances over frequency: a complex formula column, and complex cells typed with the column's unit.
    let mut s = sheet(&["L = 30 mH"]);
    s.regions.push(Region { id: 9, kind: Kind::Table, data: serde_json::json!({ "cols": [{ "name": "f_t", "unit": "Hz" }, { "name": "Z_t", "formula": "10 Ω + j*2*pi*f_t*L" }, { "name": "Z_m", "unit": "Ω" }], "rows": [["50", "", "3 + 4j"], ["100", "", "1j"]] }), ..Default::default() });
    let o = eval::run(&s);
    let t = o.regions[1].table.as_ref().unwrap();
    assert!(o.regions[1].error.is_none(), "{:?}", o.regions[1].error);
    assert_eq!(t.cols[1].cells, ["10 + 9.425j", "10 + 18.85j"]);
    assert_eq!(t.cols[1].unit, "Ω");
    assert_eq!(t.cols[2].cells, ["3 + 4j", "1j"]);
}

#[test]
fn exact_algebra() {
    // Worked by hand: (x + 1)² = x² + 2x + 1; (x² − 1)/(x − 1) = x + 1; 2x² − x − 1 = (2x + 1)(x − 1);
    // 6x²y + 9xy = 3xy(2x + 3); x³ − 6x² + 11x − 6 = (x − 1)(x − 2)(x − 3); x⁴ − 1 = (x + 1)(x − 1)(x² + 1).
    for (line, want) in [
        ("expand((x+1)^2)", "x² + 2x + 1"), ("expand((x+1)*(x-1))", "x² − 1"), ("simplify((x^2-1)/(x-1))", "x + 1"),
        ("simplify(3*(x+2) - x)", "2x + 6"), ("simplify(x/2 + x/3)", "(5/6)x"), ("simplify((x^2+2*x+1)/(x^2-1))", "(x + 1)/(x − 1)"),
        ("factor(x^2-1)", "(x + 1)(x − 1)"), ("factor(2*x^2 - x - 1)", "(2x + 1)(x − 1)"), ("factor(6*x^2*y + 9*x*y)", "3xy(2x + 3)"),
        ("factor(x^3 - 6*x^2 + 11*x - 6)", "(x − 1)(x − 2)(x − 3)"), ("factor(x^4 - 1)", "(x + 1)(x − 1)(x² + 1)"), ("factor(x^2 + 1)", "x² + 1"),
        ("factor(3*x^2 - 3)", "3(x + 1)(x − 1)"), ("factor(-x^2 + 1)", "-(x + 1)(x − 1)"), ("factor((x+1)^3)", "(x + 1)³"),
        ("expand(pi*(r+1)^2)", "πr² + 2πr + π"), ("expand(0.1*x + 0.2*x)", "(3/10)x"), ("simplify(x^2*y/(x*y^2))", "x/y"), ("factor(0)", "0"),
    ] { assert_eq!(result(&[line]), want, "{line}"); }
    // Defined plain numbers are put in; an expression kept in a name is used by later lines.
    assert_eq!(result(&["a = 2", "expand((x+a)^2)"]), "x² + 4x + 4");
    assert_eq!(result(&["y = expand((x+1)^3)", "factor(y)"]), "(x + 1)³");
    assert_eq!(run(&["factor(2*x^2 - x - 1)"]).regions[0].result_tex, "\\left(2x + 1\\right)\\left(x - 1\\right)");
    // What exact maths refuses, and says so.
    for (lines, msg) in [
        (&["simplify(2 m*x)"][..], "Exact maths works on numbers, names, + − × ÷ and whole powers, not units."),
        (&["simplify(sin(x))"][..], "Exact maths works on numbers, names, + − × ÷ and whole powers, not the function sin."),
        (&["2*expand(x)"][..], "expand gives an expression, not a value"),
        (&["y = expand(x)", "y + 1"][..], "y is an expression, not a value"),
        (&["L = 2 m", "expand(L*x)"][..], "L has units"),
        (&["expand(x^0.5)"][..], "Exact maths needs a whole-number power."),
        (&["simplify(1/(x - x))"][..], "Division by zero."),
        (&["expand((x+1)^200)"][..], "The numbers grow too large for exact maths."),
    ] { assert!(error(lines).starts_with(msg), "{lines:?}: {}", error(lines)); }
}

#[test]
fn exact_algebra_holds_for_random_polynomials() {
    use crate::sym::{factor, Poly, Q, RatF};
    let mut seed = 0x0200_5EEDu64;
    let mut rnd = |n: i128| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed % (2 * n as u64 + 1)) as i128 - n };
    let x = Poly::symbol("x");
    let y = Poly::symbol("y");
    for round in 0..1000 {
        // A product of linear factors with small roots, times a random quadratic, in x (and sometimes y).
        let mut p = Poly::constant(Q::int(rnd(3).max(1)));
        for _ in 0..(round % 4) { p = p.mul(&x.scale(Q::int(rnd(2).max(1))).unwrap().add(&Poly::constant(Q::int(rnd(4)))).unwrap()).unwrap(); }
        let mut q = x.mul(&x).unwrap().add(&Poly::constant(Q::int(rnd(5)))).unwrap();
        if round % 3 == 0 { q = q.add(&y.scale(Q::int(rnd(3))).unwrap()).unwrap(); }
        let pq = p.mul(&q).unwrap();
        // factor, multiplied back, is the polynomial.
        let f = factor(&pq).unwrap();
        let mut back = Poly::constant(f.c).mul(&Poly(std::iter::once((f.mono.clone(), Q::ONE)).collect())).unwrap();
        for (part, k) in &f.parts { back = back.mul(&part.pow(*k).unwrap()).unwrap(); }
        assert_eq!(back, pq, "round {round}: factor does not multiply back");
        // (p·q)/q is p.
        if !q.is_zero() {
            let r = RatF::poly(pq.clone()).div(&RatF::poly(q.clone())).unwrap();
            assert_eq!(r, RatF::poly(p.clone()), "round {round}: (p q)/q is not p");
        }
    }
}

#[test]
fn fractions_shown_exactly() {
    let shown = |lines: &[&str]| { let mut s = sheet(lines); s.exact = true; eval::run(&s).regions.last().unwrap().result.clone() };
    assert_eq!(shown(&["x = 1/3"]), "1/3");
    assert_eq!(shown(&["0.1 + 0.2"]), "3/10", "the decimal round-off of 3/10 is still 3/10");
    let mut s = sheet(&["x = 7/12*1 m"]);
    (s.exact, s.regions[0].unit) = (true, "m".into());
    assert_eq!(eval::run(&s).regions[0].result, "(7/12) m", "in the unit chosen, bracketed before it");
    assert_eq!(shown(&["z = 274863"]), "274\u{2009}863", "whole numbers in full, grouped with a thin space");
    assert_eq!(shown(&["sqrt(2)"]), "1.414", "not a fraction: decimals as before");
    assert_eq!(shown(&["pi"]), "3.142");
    assert_eq!(shown(&["w = 2/3 + 1j/4"]), "2/3 + (1/4)j");
    assert_eq!(shown(&["check 1/3 <= 1/2"]), "PASS (1/3 ≤ 1/2)");
    assert_eq!(result(&["x = 1/3"]), "0.3333", "off by default: engineers keep decimals");
    assert_eq!(crate::sym::fraction(0.333_333_333_333, 10_000), None, "a decimal typed short of 1/3 is not 1/3");
}

#[test]
fn exact_algebra_stays_quick() {
    // The worst cases a sheet can write: a constant with very many divisors, a large power, many symbols.
    let t = std::time::Instant::now();
    let lines = ["factor(963761198400*x^2 - 963761198400)", "expand((x+1)^64)", "expand((x+y+z)^12)", "factor(x^24 - 1)", "simplify((x^20 - 1)/(x^5 - 1))", "expand((a+b+c+d)^9)"];
    for l in lines { let o = run(&[l]); assert!(o.regions[0].error.is_none() || o.regions[0].error.as_ref().unwrap().msg.contains("too"), "{l}: {:?}", o.regions[0].error); }
    let limit = if cfg!(debug_assertions) { 10.0 } else { 1.0 };
    assert!(t.elapsed().as_secs_f64() < limit, "took {:?}", t.elapsed());
    assert!(result(&["factor(x^24 - 1)"]).matches("(").count() >= 2);
}

#[test]
fn exact_algebra_review_of_0_2_0() {
    // Inputs that filled memory or wrapped the exponent: refused at once (the limit is a power of 1000).
    let t = std::time::Instant::now();
    for line in ["simplify((((((x^64)^64)^64)^64)^64)/(x+1))", "expand(((((((x^64)^64)^64)^64)^64)^64))", "expand(((((((x^64)^64)^64)^64)^64)^64)*x)", "expand((x+1)^1000)", "factor(10^30*x + 1/10^9)"] {
        let e = error(&[line]);
        assert!(e.contains("too large"), "{line}: {e}");
    }
    assert!(t.elapsed().as_secs_f64() < if cfg!(debug_assertions) { 10.0 } else { 1.0 }, "took {:?}", t.elapsed());
    assert_eq!(result(&["expand(x^1000)"]), "x¹⁰⁰⁰");
    assert_eq!(error(&["expand(1e20*x)"]), "Numbers above 10¹⁵ are too large for exact maths.");
    // Text that reads as meant: brackets around a sum or a product on either side of /, whole-number constants.
    for (line, want) in [("factor((x+1)/(x-1))", "(x + 1)/(x − 1)"), ("factor(x*y/(x+y))", "xy/(x + y)"), ("factor(6/(4*x^2-4))", "3/(2(x + 1)(x − 1))"),
        ("factor(x/2)", "(1/2)x"), ("factor((x+1)/(2*x-2))", "(x + 1)/(2(x − 1))"), ("simplify((x+1)/(x*y))", "(x + 1)/(xy)"), ("simplify(1/(2*x))", "1/(2x)")] {
        assert_eq!(result(&[line]), want, "{line}");
    }
    // A name redefined as a value drops its expression; names the sheet would refuse are refused, not symbols.
    assert_eq!(result(&["y = expand((x+1)^2)", "y = 3", "expand(y)"]), "3");
    assert!(error(&["expand((a+1)^2)", "a = 2"][..1]).is_empty() && run(&["expand((a+1)^2)", "a = 2"]).regions[0].error.as_ref().unwrap().msg.contains("defined further down"));
    assert!(error(&["b = 1/0", "expand((b+1)^2)"]).contains("has an error on its own line"));
    assert!(error(&["f(t) = t^2", "expand(f + 1)"]).contains("f is a function"));
    assert!(error(&["expand(sin)"]).contains("sin is a function"));
    // A fraction before a unit is bracketed in text.
    let mut s = sheet(&["q = 2/3*1 m"]);
    (s.exact, s.regions[0].unit) = (true, "m".into());
    assert_eq!(eval::run(&s).regions[0].result, "(2/3) m");
}

mod materials {
    use super::close;
    use crate::eval;
    use crate::sheet::{Kind, Region, Sheet};

    fn with_material(data: serde_json::Value, lines: &[&str]) -> Sheet {
        let mut s = Sheet::new("m");
        s.regions.push(Region { id: 1, kind: Kind::Material, data, ..Default::default() });
        for (i, l) in lines.iter().enumerate() { s.regions.push(Region { id: i as u32 + 2, kind: if l.starts_with("check") { Kind::Check } else { Kind::Math }, text: l.to_string(), ..Default::default() }); }
        s
    }

    #[test]
    fn the_library_loads_and_every_unit_reads() {
        let lib = crate::materials::library();
        assert_eq!(lib.materials.len(), 252, "{}", lib.from);
        assert!(lib.from.starts_with("Datum Atlas"));
        for (_, _, _, unit) in crate::materials::KEYS { assert!(unit.is_empty() || crate::units::parse(unit).is_ok(), "{unit}"); }
        for m in &lib.materials { for (_, _, src) in m.props.values() { assert!(lib.sources.contains_key(src), "{}: {src}", m.id); } }
    }

    #[test]
    fn s355_defines_its_properties_with_units() {
        // Atlas S355: ρ 7850–7870 kg/m³, E 200–210 GPa, σy 345–375 MPa, α 11.5–12.5 µm/(m·K), Tmax 350–400 °C, ρe 16–18 µΩ·cm.
        let s = with_material(serde_json::json!({ "id": "steel-s355", "name": "steel" }), &["check 200 MPa <= sigma_y_steel/1.1", "m = rho_steel*1 m^3"]);
        let (o, e) = eval::run_env(&s, &eval::Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
        let v = |n: &str| e.vars.get(&eval::canon(n)).unwrap_or_else(|| panic!("{n}")).x();
        assert!(close(v("rho_steel"), 7860.0, 1e-12) && close(v("E_steel"), 205e9, 1e-12) && close(v("sigma_y_steel"), 360e6, 1e-12));
        assert!(close(v("alpha_steel"), 12e-6, 1e-12) && close(v("T_max_steel"), 375.0 + 273.15, 1e-12) && close(v("rho_e_steel"), 17e-8, 1e-12));
        assert!(e.vars.get(&eval::canon("T_max_steel")).unwrap().abs, "an absolute temperature");
        let m = o.regions[0].material.as_ref().unwrap();
        assert_eq!(m.title, "Structural steel, EN S355");
        assert!(m.draft && m.rows.len() >= 10 && m.sources.len() == 1);
        let row = |w: &str| m.rows.iter().find(|r| r.what == w).unwrap();
        assert_eq!((row("yield strength").value.as_str(), row("yield strength").unit.as_str(), row("yield strength").range.as_str()), ("360", "MPa", "345 – 375"));
        assert_eq!(row("thermal expansion").unit, "µm/(m·K)");
        assert!(o.regions[1].check.as_ref().unwrap().pass);
        assert_eq!(o.regions[2].result, "7.86 t");
        assert!(o.vars.iter().any(|v| v.name == eval::canon("sigma_y_steel") && v.value == "360" && v.unit == "MPa"), "listed in Variables");
        // Low and high ends.
        let low = |pk: &str| eval::run_env(&with_material(serde_json::json!({ "id": "steel-s355", "name": "s", "pick": pk }), &[]), &eval::Fmt { digits: 4, eng: false, us: false, polar: false, exact: false }).1.vars[&eval::canon("sigma_y_s")].x();
        assert!(close(low("low"), 345e6, 1e-12) && close(low("high"), 375e6, 1e-12));
    }

    #[test]
    fn a_sheet_keeps_its_values() {
        // A kept material wins over the library: the sheet reads as it did when the material was picked.
        let kept = serde_json::json!({ "id": "steel-s355", "name": "steel", "mat": { "id": "steel-s355", "name": "Structural steel, EN S355", "family": "Metals", "status": "draft", "props": { "E": [100, 100, "atlas-typ"] } }, "sources": { "atlas-typ": "Kept title" } });
        let o = eval::run(&with_material(kept, &["E_steel ="]));
        assert_eq!(o.regions[1].result, "100 GPa");
        assert_eq!(o.regions[0].material.as_ref().unwrap().sources, ["Kept title"]);
        // A material this version does not have, but the sheet kept, still works.
        let gone = serde_json::json!({ "id": "no-such", "name": "x", "mat": { "id": "no-such", "name": "Old alloy", "props": { "rho": [2700, 2700, "src"] } } });
        assert_eq!(eval::run(&with_material(gone, &["rho_x ="])).regions[1].result, "2700 kg/m³");
    }

    #[test]
    fn what_a_material_region_says_when_it_cannot() {
        let err = |d: serde_json::Value| eval::run(&with_material(d, &[])).regions[0].error.as_ref().map(|e| e.msg.clone()).unwrap_or_default();
        assert_eq!(err(serde_json::json!({})), "Choose a material from the list.");
        assert!(err(serde_json::json!({ "id": "no-such", "name": "x" })).contains("is not in this version's materials"));
        assert!(err(serde_json::json!({ "id": "steel-s355", "name": "" })).starts_with("Give the material a short name"));
        assert!(err(serde_json::json!({ "id": "steel-s355", "name": "2bad" })).starts_with("Give the material a short name"));
        // Used above the region: defined further down.
        let mut s = with_material(serde_json::json!({ "id": "steel-s355", "name": "steel" }), &[]);
        s.regions.insert(0, Region { id: 9, kind: Kind::Math, text: "E_steel =".into(), ..Default::default() });
        assert!(eval::run(&s).regions[0].error.as_ref().unwrap().msg.contains("defined further down"));
    }

    /// A material's values say what they are, everywhere (0.3.3); a check that rests on them, directly or through other
    /// lines, says so; a line that stops using them stops saying so.
    #[test]
    fn material_values_say_what_they_are() {
        let s = with_material(serde_json::json!({ "id": "steel-s355", "name": "steel" }), &["S_a = 0.6*sigma_y_steel", "sigma = 120 MPa", "check sigma <= S_a", "check sigma <= 300 MPa", "S_a = 200 MPa", "check sigma <= S_a"]);
        let o = eval::run(&s);
        let m = o.regions[0].material.as_ref().unwrap();
        assert!(m.basis.starts_with("Typical values for a generic grade (the middle of each range)") && m.basis.contains("not design values"), "{}", m.basis);
        let w: Vec<&str> = o.regions.iter().map(|r| r.warn.as_str()).collect();
        assert!(w[3].contains("typical material values (Structural steel, EN S355)"), "{w:?}");
        assert!(w[1].is_empty() && w[4].is_empty() && w[6].is_empty(), "{w:?}");
        let doc = String::from_utf8_lossy(&crate::docx::document(&s, &o, &Default::default())).into_owned();
        assert!(doc.contains("Typical values for a generic grade") && doc.contains("This check uses typical material values"));
        // The review's cases: a solve, a program with a note, a program that replaces the value, two materials, a
        // function's own parameter.
        let flag = |extra: Vec<Region>| {
            let mut s = with_material(serde_json::json!({ "id": "steel-s355", "name": "steel" }), &[]);
            s.regions.push(Region { id: 50, kind: Kind::Material, data: serde_json::json!({ "id": "ss-304", "name": "ss" }), ..Default::default() });
            s.regions.extend(extra);
            eval::run(&s).regions.last().unwrap().warn.clone()
        };
        let reg = |id: u32, kind: Kind, t: &str| Region { id, kind, text: t.into(), ..Default::default() };
        assert!(flag(vec![reg(60, Kind::Solve, "solve E_steel*t = 2 GPa*m for t in 0 m .. 1 m"), reg(61, Kind::Check, "check t <= 1 m")]).contains("typical material values"));
        assert!(flag(vec![reg(60, Kind::Program, "a = 1 # c\nb = E_steel*2"), reg(61, Kind::Check, "check b <= 1000 GPa")]).contains("typical material values"));
        assert!(flag(vec![reg(60, Kind::Program, "E_steel = 210 GPa\nb = E_steel"), reg(61, Kind::Check, "check b <= 1000 GPa")]).is_empty());
        let w = flag(vec![reg(60, Kind::Math, "k = E_steel + E_ss"), reg(61, Kind::Check, "check k <= 1000 GPa")]);
        assert!(w.contains("Structural steel, EN S355") && w.contains(", "), "{w}");
        assert!(flag(vec![reg(60, Kind::Math, "g(E_steel) = E_steel*2"), reg(61, Kind::Check, "check g(1) <= 3")]).is_empty());
        let s = with_material(serde_json::json!({ "id": "steel-s355", "name": "steel", "pick": "low" }), &[]);
        assert!(eval::run(&s).regions[0].material.as_ref().unwrap().basis.contains("the low end of each range"));
    }

    #[test]
    fn review_of_0_2_1() {
        // A second material with the same short name warns: its values replace the first one's from here.
        let mut s = with_material(serde_json::json!({ "id": "steel-s355", "name": "steel" }), &[]);
        s.regions.push(Region { id: 7, kind: Kind::Material, data: serde_json::json!({ "id": "ss-304", "name": "steel" }), ..Default::default() });
        let o = eval::run(&s);
        assert!(o.regions[0].warn.is_empty() && o.regions[1].warn.starts_with("Names ending _steel are already defined above"), "{:?}", o.regions[1].warn);
        // Elongation keeps its % on a US sheet; hardness shows HV.
        let mut s = with_material(serde_json::json!({ "id": "steel-s355", "name": "steel" }), &[]);
        s.units = "US".into();
        let o = eval::run(&s);
        let row = o.regions[0].material.as_ref().unwrap().rows.iter().find(|r| r.what == "elongation at fracture").unwrap().clone();
        assert_eq!((row.value.as_str(), row.unit.as_str()), ("21", "%"));
        let hv = crate::materials::library().materials.iter().find(|m| m.props.contains_key("hv")).unwrap();
        let o = eval::run(&with_material(serde_json::json!({ "id": hv.id, "name": "h" }), &[]));
        assert_eq!(o.regions[0].material.as_ref().unwrap().rows.iter().find(|r| r.what == "Vickers hardness").unwrap().unit, "HV");
    }

    #[test]
    fn every_material_works_out_in_si_and_us() {
        for m in &crate::materials::library().materials {
            for us in [false, true] {
                let mut s = with_material(serde_json::json!({ "id": m.id, "name": "m" }), &[]);
                if us { s.units = "US".into(); }
                let o = eval::run(&s);
                assert!(o.regions[0].error.is_none(), "{}: {:?}", m.id, o.regions[0].error);
                let mo = o.regions[0].material.as_ref().unwrap();
                assert!(!mo.rows.is_empty() && mo.rows.iter().all(|r| !r.value.is_empty() && !r.value.contains("NaN") && r.value != "—"), "{}: {:?}", m.id, mo.rows);
            }
        }
    }
}

#[test]
fn several_equations_solved_together() {
    // x + y = 3, x − y = 1 → (2, 1); x² + y² = 25 with y = x + 1 → (3, 4) from (1, 1); beam reactions R_A + R_B = F,
    // 4 R_B = 1 F → 750 N, 250 N; series resonance 1/(2π √(LC)) = 1 s⁻¹·… with L = 2 mH, C = 100 µF → 355.88 Hz.
    assert_eq!(result(&["solve x + y = 3, x - y = 1 for x = 0, y = 0"]), "x = 2, y = 1");
    assert_eq!(result(&["solve x^2 + y^2 = 25, y = x + 1 for x = 1, y = 1"]), "x = 3, y = 4");
    // Unknowns of very different sizes (GPa beside a strain, MPa beside mm²), guesses far off, and an equation that
    // is exactly zero at the guess with small quantities (y = x³ ≈ 8×10⁻²⁷, not held to one SI unit).
    assert_eq!(result(&["solve E_s*eps = 200 MPa, eps = 0.001 for E_s = 100 GPa, eps = 0.002"]), "E_s = 200 GPa, eps = 0.001");
    assert_eq!(result(&["solve sigma = F/A_s, F = 2 kN, A_s = 10 mm^2 for sigma = 1 MPa, F = 1 N, A_s = 1 mm^2"]), "σ = 200 MPa, F = 2 kN, A_s = 10 mm²");
    assert_eq!(result(&["solve x^3 - y = 0, x + y = 2e-9 for x = 1e-3, y = 1e-9"]), "x = 2×10⁻⁹, y = 8×10⁻²⁷");
    assert_eq!(result(&["F = 1000 N", "solve R_A + R_B = F, R_B*4 m = F*1 m for R_A = 0 N, R_B = 0 N"]), "R_A = 750 N, R_B = 250 N");
    assert_eq!(result(&["C = 100 µF", "solve 2*pi*f_r*sqrt(L_r*C) = 1, L_r = 2 mH for f_r = 50 Hz, L_r = 1 mH", "f_r ="]), "355.9 Hz");
    assert_eq!(result(&["solve exp(t) = 5 for t = 0"]), "t = 1.609", "one equation from a guess");
    assert_eq!(result(&["solve x + y = 3, x - y = 1 for x = 0, y = 0", "x*y ="]), "2", "the unknowns are defined below");
    let o = run(&["solve x + y = 3, x - y = 1 for x = 0, y = 0"]);
    assert!(o.vars.iter().any(|v| v.name == "x") && o.vars.iter().any(|v| v.name == "y"), "both in the Variables panel");
    assert!(o.regions[0].latex.contains("\\begin{cases}") && o.regions[0].result_tex.starts_with("\\Rightarrow"));
    // What it says when it cannot.
    for (lines, msg) in [
        (&["solve x + y = 1 for x = 0, y = 0"][..], "1 equation for 2 unknowns"),
        (&["solve x + y = 1, 2*x + 2*y = 2 for x = 0, y = 0"][..], "The equations do not fix every unknown"),
        (&["solve x^2 + 1 = 0 for x = 1"][..], "No solution found from these guesses"),
        (&["solve a + b = 1, a - b = 2 m for a = 0, b = 0"][..], "Cannot compare a plain number and a length"),
        (&["solve x = 1, y = 2 for x in 0 .. 1"][..], "Several equations need a starting guess"),
        (&["solve x = 1j for x = 0"][..], "solve needs a real value"),
    ] { assert!(error(lines).starts_with(msg), "{lines:?}: {}", error(lines)); }
    // A failed solve marks its unknowns as errors further down, an earlier value included (0.2.33: using the old
    // value was a result the solve never gave).
    assert!(error(&["solve x^2 + 1 = 0 for x = 1", "x + 1"]).contains("has an error on its own line"));
    assert!(result(&["x = 7", "solve x^2 + 1 = 0 for x = 1", "x + 1 ="]).contains("x has an error on its own line (line 2)"));
}

#[test]
fn vectors_and_matrices() {
    // A = [[2, 1], [1, 3]]: det 5, inverse [[0.6, −0.2], [−0.2, 0.4]], A x = [3, 5] → x = [0.8, 1.4]; A² = [[5, 5], [5, 10]].
    let a = "A = [[2, 1], [1, 3]]";
    assert_eq!(result(&[a, "det(A)"]), "5");
    assert_eq!(result(&[a, "inv(A)"]), "[[0.6, -0.2], [-0.2, 0.4]]");
    assert_eq!(result(&[a, "A^-1"]), "[[0.6, -0.2], [-0.2, 0.4]]");
    assert_eq!(result(&[a, "lsolve(A, [3, 5])"]), "[0.8, 1.4]");
    assert_eq!(result(&[a, "A*lsolve(A, [3, 5])"]), "[3, 5]", "multiplies back");
    assert_eq!(result(&[a, "A^2"]), "[[5, 5], [5, 10]]");
    assert_eq!(result(&[a, "A*[[1, 2, 3], [4, 5, 6]]"]), "[[6, 9, 12], [13, 17, 21]]");
    assert_eq!(result(&[a, "transpose([[1, 2, 3], [4, 5, 6]])"]), "[[1, 4], [2, 5], [3, 6]]");
    assert_eq!(result(&[a, "A[1, 2] + A[2, 2]"]), "4");
    assert_eq!(result(&["v = [3, 4] m", "norm(v)"]), "5 m");
    assert_eq!(result(&["cross([1, 0, 0], [0, 1, 0])"]), "[0, 0, 1]");
    assert_eq!(result(&["dot([1, 2, 3], [4, 5, 6])"]), "32");
    assert_eq!(result(&["identity(2)*3"]), "[[3, 0], [0, 3]]");
    // Units follow the algebra: two springs, K u = F → u = [6.667, 3.333] m; det K in N²/m².
    let k = ["K = [[2, -1], [-1, 2]] kN/m", "F = [10, 0] kN"];
    assert_eq!(result(&[k[0], k[1], "u = lsolve(K, F)"]), "[6.667, 3.333] m");
    assert_eq!(result(&[k[0], "det(K)"]), "3×10⁶ N²/m²");
    let o = run(&[k[0], k[1], "u = lsolve(K, F)", "u_2 = u[2]"]);
    assert_eq!(o.regions[3].result, "3.333 m");
    assert!(o.regions[0].result_tex.contains("\\begin{bmatrix}") && o.regions[0].latex.contains("\\begin{bmatrix}"));
    // What it says when it cannot.
    for (lines, msg) in [
        (&[a, "A + [1, 2]"][..], "These have different shapes (2×2 and 2×1)."),
        (&["[[1, 2], [3]]"][..], "Every row of a matrix needs the same number of values."),
        (&[a, "A[3, 1]"][..], "Out of range: A has 2 rows and 2 columns."),
        (&["[1 m, 2 s]"][..], "Every entry needs the same units"),
        (&["inv([[1, 2], [2, 4]])"][..], "This matrix has no inverse (it is singular)."),
        (&[a, "A*[[1, 2, 3]]"][..], "A 2×2 times a 1×3"),
        (&[a, "A/A"][..], "To divide by a matrix, multiply by its inverse"),
        (&["det([[1, 2, 3], [4, 5, 6]])"][..], "det needs a square matrix."),
        (&[a, "A[1]"][..], "A matrix entry needs a row and a column"),
        (&["[[20 °C, 30 °C]]"][..], "A matrix cannot hold absolute temperatures"),
    ] { assert!(error(lines).starts_with(msg), "{lines:?}: {}", error(lines)); }
}

#[test]
fn matrices_review() {
    // Limits: an outer product of a long range is refused rather than filling memory; units of det stay in range.
    assert!(error(&["v = 1, 2 .. 100000", "W = v*transpose(v)"]).starts_with("A 100000×100000 result: a matrix holds at most 10,000 values."));
    assert!(error(&["det(identity(50)*1 W)"]).starts_with("The determinant of this 50 × 50 matrix"));
    assert_eq!(result(&["det(identity(5)*1 kN/m)"]), "1×10¹⁵ kg⁵/s¹⁰");
    assert!(run(&["det(identity(5)*1 kN/m)"]).regions[0].result_tex.contains("s^{10}"), "two-digit powers draw as one superscript");
    // Singular means singular, judged row by row: det 0; a badly scaled but regular system solves.
    assert_eq!(result(&["det([[1, 2, 3], [4, 5, 6], [7, 8, 9]])"]), "0");
    assert_eq!(result(&["lsolve([[1, 1], [1e-14, 2e-14]], [2, 3e-14])"]), "[1, 1]");
    assert_eq!(result(&["det([[2, -1], [-1, 2]] kN/m)"]), "3×10⁶ N²/m²");
    // A number is a 1 × 1 matrix; norm does not overflow.
    assert_eq!(result(&["det([[2]] m)"]), "2 m");
    assert_eq!(result(&["lsolve(2 m, 4 m^2)"]), "2 m");
    assert_eq!(result(&["norm([1e200, 1e200])"]), "141.4×10¹⁹⁸");
    for (lines, msg) in [
        (&["solve [[1, 2], [3, 4]]*[x, 1] = [3, 4] for x in -10 .. 10"][..], "solve needs an equation between single values"),
        (&["M = [[1, 2], [3, 4]] K", "M + 20 °C"][..], "A matrix cannot hold absolute temperatures"),
        (&["T = 20 °C, 30 °C .. 40 °C", "norm(T)"][..], "A matrix cannot hold absolute temperatures"),
        (&["T = 20 °C", "T*identity(2)"][..], "A matrix cannot hold absolute temperatures"),
        (&["x = 3", "x[1]"][..], "Only a vector or a matrix has entries."),
        (&["[1, 2][1 + 1j]"][..], "An index is a whole number from 1."),
    ] { assert!(error(lines).starts_with(msg), "{lines:?}: {}", error(lines)); }
}

#[test]
fn programs() {
    // A function as a program: laminar 64/Re, else the Colebrook equation by fixed-point iteration. At Re = 10⁵ and
    // k/D = 0.001 the friction factor is 0.0222 (Moody chart); at Re = 1000 it is 64/1000 = 0.064.
    let fd = "f_D(Re, k) =\n  if Re < 2300\n    return 64/Re\n  end\n  f = 0.02\n  for i in 1 .. 50\n    f = (-2*log(k/3.7 + 2.51/(Re*sqrt(f))))^-2\n  end\n  return f";
    assert_eq!(result(&[fd, "f_D(1000, 0.001)"]), "0.064");
    assert_eq!(result(&[fd, "f_D(1e5, 0.001)"]), "0.02217");
    // Run once: every name it sets is defined below, with units; the loop's own name is not.
    let p = "total = 0 kN\nF = [10, 20, 30] kN\nfor x in F\n  total = total + x\nend\nn = 0\nwhile 2^n < 1000\n  n = n + 1\nend";
    assert_eq!(result(&[p]), "total = 60 kN, F = [10, 20, 30] kN, n = 10");
    assert_eq!(result(&[p, "total*2 + n*1 kN"]), "130 kN");
    assert!(error(&[p, "x"]).contains("not defined") || result(&[p, "x"]).starts_with("ERR"), "the loop name stays local");
    assert_eq!(result(&["L = 6 m\nif L > 5 m\n  c = 1\nelse if L > 2 m\n  c = 2\nelse\n  c = 3\nend"]), "L = 6 m, c = 1");
    assert_eq!(result(&["L = 3 m\nif L > 5 m\n  c = 1\nelse if L > 2 m\n  c = 2\nelse\n  c = 3\nend"]), "L = 3 m, c = 2");
    assert_eq!(result(&["s = 0\nfor i in 1, 3 .. 9\n  s = s + i\nend"]), "s = 25");
    assert_eq!(result(&["s = 0\nfor i in 1 .. 10\n  if i > 4\n    break\n  end\n  s = s + i\nend"]), "s = 10");
    assert_eq!(result(&["h(n) =\n  if n <= 1\n    return 1\n  end\n  return n*h(n - 1)", "h(5)"]), "120");
    // Names that read as units (m, s) are the program's own names.
    assert_eq!(result(&["m = 2\ns = m*3 kg"]), "m = 2, s = 6 kg");
    // Drawn as maths, keywords in bold, one line each.
    let o = run(&[fd]);
    assert!(o.regions[0].latex.starts_with("\\begin{array}{l} f_{D}\\left(\\mathrm{Re}, k\\right) =") && o.regions[0].latex.contains("\\textbf{for}"), "{}", o.regions[0].latex);
    // What it says, and where.
    for (lines, msg, at) in [
        (&["x = 1\nwhile x > 0\n  x = x + 1\nend"][..], "The loops went round more than 100,000 times", (6, 17)),
        (&["if 1\n  y = 2"][..], "This block needs an end below it.", (0, 4)),
        (&["a = 1\nreturn a"][..], "return is for a program that is a function", (6, 14)),
        (&["z = 5 m\nq = z + 2 s"][..], "Cannot add a length and a time", (12, 19)),
        (&["a = 1\nend"][..], "This end has no if, for or while to close.", (6, 9)),
        (&["a = 1\nelse"][..], "This else has no if above it.", (6, 10)),
        (&["a = 1\nbreak"][..], "break is for leaving a for or while loop.", (6, 11)),
        (&["a = 1\nplot a for a in 0 .. 1"][..], "A program line sets a name", (6, 28)),
    ] {
        let o = run(lines);
        let e = o.regions.last().unwrap().error.clone().unwrap_or_else(|| panic!("{lines:?}"));
        assert!(e.msg.starts_with(msg) && (e.from, e.to) == at, "{lines:?}: {} {:?}", e.msg, (e.from, e.to));
    }
    assert!(error(&["g(a) =\n  b = a*2", "g(3)"]).starts_with("g ended without return"));
    assert!(error(&["g(a) =\n  return a + 1 m", "g(3)"]).starts_with("In g: Cannot add"));
    assert!(error(&["sqrt(a) =\n  return a"]).starts_with("sqrt is a built-in function"));
}

#[test]
fn programs_review() {
    // The rounds of every program on a line count together, so a plot or solve that calls a slow function stops
    // quickly and says so, rather than running for minutes or drawing half a curve.
    let f = "f(x) =\n  i = 0\n  while i < 50000\n    i = i + 1\n  end\n  return i + x";
    let t = std::time::Instant::now();
    assert!(error(&[f, "plot f(x) for x in 0 .. 100"]).starts_with("The programs on this line went round more than 1,000,000 times"));
    assert!(error(&[f, "solve f(x) = 50010 for x in 0 .. 100"]).contains("went round more than 1,000,000 times"));
    assert!(error(&["f(n) =\n  i = 0\n  while i < 99000\n    i = i + 1\n  end\n  if n <= 0\n    return 0\n  end\n  return f(n - 1)", "z = f(39)"]).contains("1,000,000"));
    assert!(t.elapsed().as_secs_f64() < if cfg!(debug_assertions) { 60.0 } else { 6.0 }, "{:?}", t.elapsed());
    assert_eq!(result(&[f, "z = f(3)"]), "50\u{2009}000", "a single call is well within the budget");
    // A line f(x) = … below a program function replaces it.
    assert_eq!(result(&["f(x) =\n  return x + 1", "f(x) = x^2", "z = f(3)"]), "9");
    // A function's names are its own: a sheet expression or a primed name of the same spelling stays as it was.
    assert_eq!(result(&["q = expand((x+1)^2)", "g(x) =\n  q = x\n  return q", "z = g(3)", "factor(q)"]), "(x + 1)²");
    assert_eq!(result(&["x' = 7", "f(a) =\n  x' = a\n  return x'", "z = f(1)", "w = x'"]), "7");
    assert_eq!(result(&["x' = 3\ny = x' + 1"]), "x' = 3, y = 4");
    // A program that fails part way gives none of its names a value, not even an earlier one (0.2.33).
    assert!(error(&["b = 10", "a = 1\nb = b + 1\nc = qq", "y = a + b"]).starts_with("a has an error on its own line"));
    assert!(error(&["b = 10", "a = 1\nb = b + 1\nc = qq", "y2 = b"]).starts_with("b has an error on its own line (line 2)"));
    // A name set only on a path that did not run says so.
    assert!(error(&["a = 1\nif a > 5\n  b = 1\nend", "z = b"]).starts_with("b is set by the program above only on a path it did not take"));
    // Tabs and non-breaking spaces after keywords; error positions in characters.
    assert_eq!(result(&["s = 0\nfor\tk in\t1 .. 3\n  s = s + k\nend"]), "s = 6");
    let o = run(&["a = 1\nif a > 5\n  b = 1\nelse\u{a0}if σ < qq\n  b = 2\nend"]);
    let e = o.regions[0].error.clone().unwrap();
    assert!(e.msg.starts_with("σ is not defined") && (e.from, e.to) == (31, 32), "{e:?}");
}

#[test]
fn iapws_if97_verification_tables() {
    use crate::fluids;
    // The computer-program verification values printed in IAPWS R7-97(2012): tables 5 (region 1), 15 (region 2),
    // 33 (region 3, from density), 35 and 36 (saturation), 42 (region 5). v in m³/kg, h in kJ/kg, s and cp in kJ/(kg·K).
    let rel = |a: f64, b: f64| ((a - b) / b).abs() < 6e-9;
    for (t, p, v, h, s, cp, w) in [
        (300.0, 3e6, 0.100215168e-2, 0.115331273e3, 0.392294792, 0.417301218e1, 0.150773921e4),
        (300.0, 80e6, 0.971180894e-3, 0.184142828e3, 0.368563852, 0.401008987e1, 0.163469054e4),
        (500.0, 3e6, 0.120241800e-2, 0.975542239e3, 0.258041912e1, 0.465580682e1, 0.124071337e4),
        (300.0, 0.0035e6, 0.394913866e2, 0.254991145e4, 0.852238967e1, 0.191300162e1, 0.427920172e3),
        (700.0, 0.0035e6, 0.923015898e2, 0.333568375e4, 0.101749996e2, 0.208141274e1, 0.644289068e3),
        (700.0, 30e6, 0.542946619e-2, 0.263149474e4, 0.517540298e1, 0.103505092e2, 0.480386523e3),
        (1500.0, 0.5e6, 0.138455090e1, 0.521976855e4, 0.965408875e1, 0.261609445e1, 0.917068690e3),
        (1500.0, 30e6, 0.230761299e-1, 0.516723514e4, 0.772970133e1, 0.272724317e1, 0.928548002e3),
        (2000.0, 30e6, 0.311385219e-1, 0.657122604e4, 0.853640523e1, 0.288569882e1, 0.106736948e4),
    ] {
        let st = fluids::tp(t, p).unwrap();
        assert!(rel(1.0 / st.rho, v) && rel(st.h / 1e3, h) && rel(st.s / 1e3, s) && rel(st.cp / 1e3, cp) && rel(st.w, w), "{t} K {p} Pa: {st:?}");
    }
    // Region 3 from (T, p) must land on the tabled density (table 33 gives p from ρ = 500 and 200 kg/m³).
    for (rho, t, p, h, s) in [(500.0, 650.0, 0.255837018e2, 0.186343019e4, 0.405427273e1), (200.0, 650.0, 0.222930643e2, 0.237512401e4, 0.485438792e1), (500.0, 750.0, 0.783095639e2, 0.225868845e4, 0.446971906e1)] {
        let st = fluids::tp(t, p * 1e6).unwrap();
        assert!(((st.rho - rho) / rho).abs() < 1e-7 && ((st.h / 1e3 - h) / h).abs() < 1e-7 && ((st.s / 1e3 - s) / s).abs() < 1e-7, "{st:?}");
    }
    for (t, p) in [(300.0, 0.353658941e-2), (500.0, 0.263889776e1), (600.0, 0.123443146e2)] { assert!(rel(fluids::psat(t).unwrap() / 1e6, p)); }
    for (p, t) in [(0.1, 0.372755919e3), (1.0, 0.453035632e3), (10.0, 0.584149488e3)] { assert!(rel(fluids::tsat(p * 1e6).unwrap(), t)); }
    // Viscosity (IAPWS R12-08, table 4, µPa·s, at the tabled densities).
    for (t, rho, mu) in [(298.15, 998.0, 889.735100), (298.15, 1200.0, 1437.649467), (373.15, 1000.0, 307.883622), (433.15, 1.0, 14.538324), (433.15, 1000.0, 217.685358), (873.15, 1.0, 32.619287), (873.15, 100.0, 35.802262), (873.15, 600.0, 77.430195), (1173.15, 1.0, 44.217245), (1173.15, 100.0, 47.640433), (1173.15, 400.0, 64.154608)] {
        assert!((fluids::mu(rho, t) * 1e6 - mu).abs() < 5e-7, "{t} {rho}: {}", fluids::mu(rho, t) * 1e6);
    }
    // Out of range says so; (p, h) and (p, s) give back the temperature.
    assert!(fluids::tp(250.0, 1e5).is_err() && fluids::tp(1200.0, 60e6).is_err() && fluids::psat(700.0).is_err());
    for (t, p) in [(300.0, 1e5), (450.0, 1e6), (700.0, 30e6), (650.0, 25e6), (1500.0, 1e6)] {
        let st = fluids::tp(t, p).unwrap();
        assert!((fluids::p_and(p, st.h, 0).unwrap().t - t).abs() < 1e-7 && (fluids::p_and(p, st.s, 1).unwrap().t - t).abs() < 1e-7);
    }
}

#[test]
fn water_and_gas_properties_on_a_sheet() {
    // Steam tables: 40 bar, 400 °C: h = 3214 kJ/kg, s = 6.771 kJ/(kg·K); 1 atm boils at 99.97 °C; water at 20 °C,
    // 1 bar: ρ = 998.2 kg/m³, μ = 1.002 mPa·s, k = 0.598 W/(m·K), Pr = 7.01, σ = 72.74 mN/m.
    assert_eq!(result(&["water_h(400 °C, 40 bar)"]), "3214 kJ/kg");
    assert_eq!(result(&["water_s(40 bar, 400 °C)"]), "6.771 kJ/(kg·K)", "either order");
    assert_eq!(result(&["water_Tsat(1 atm)"]), "99.97 °C");
    assert_eq!(result(&["water_rho(20 °C, 1 bar)"]), "998.2 kg/m³");
    assert_eq!(result(&["water_k(20 °C, 1 bar)"]), "0.598 W/(m·K)");
    assert_eq!(result(&["water_Pr(20 °C, 1 bar)"]), "7.009");
    assert_eq!(result(&["water_sigma(20 °C)"]), "0.07274 N/m");
    // Wet steam from a pressure and an enthalpy; a vector of temperatures gives a vector (100 °C at 1 bar is steam).
    assert_eq!(result(&["water_x(0.1 bar, 2144 kJ/kg)"]), "0.8161");
    assert_eq!(result(&["T = 20 °C, 40 °C .. 100 °C", "water_rho(T, 1 bar)"]), "[998.2, 992.2, 983.2, 971.8, 0.5896] kg/m³");
    // Gases (ideal gas; air 20 °C, 1 atm: 1.204 kg/m³; γ = 1.40; Pr = 0.706).
    assert_eq!(result(&["gas_rho(air, 20 °C, 1 atm)"]), "1.204 kg/m³");
    assert_eq!(result(&["gas_gamma(air, 300 K)"]), "1.4");
    assert_eq!(result(&["gas_Pr(air, 300 K)"]), "0.7063");
    assert_eq!(result(&["gas_M(CH4)"]), "0.01604 kg/mol");
    // Dilute-gas viscosity and conductivity within 0.3 % of the reference correlations over each range (0.2.21: the
    // nitrogen and methane viscosity fits had drifted up to 2.4 % at the ends). Nitrogen conductivity follows Lemmon and
    // Jacobsen (2004), 65.35 mW/(m·K) at 1000 K; CoolProp's dilute term runs 6 % above it there, and above air's.
    for (e, want) in [("gas_k(N2, 1000 K)", 0.06535), ("gas_k(N2, 1500 K)", 0.0880), ("gas_mu(N2, 200 K)", 1.28226e-05), ("gas_mu(N2, 625 K)", 3.02482e-05),
                      ("gas_mu(CH4, 200 K)", 7.66547e-06), ("gas_mu(CH4, 400 K)", 1.41613e-05)] {
        assert!(close(val(&[&format!("y = {e}")]), want, 3e-3), "{e}: {}", val(&[&format!("y = {e}")]));
    }
    assert!(run(&["gas_cp(CO2, 500 K)"]).regions[0].latex.contains("c_{p,\\mathrm{CO_2}}"));
    for (lines, msg) in [
        (&["water_h(180 °C, 10)"][..], "A value without a unit is read as a vapour fraction x"),
        (&["water_cp(0.1 bar, 0.5)"][..], "cp is not defined for wet steam"),
        (&["water_h(1 m, 2 s)"][..], "water_h takes two of: a temperature, a pressure"),
        (&["water_h(-10 °C, 1 bar)"][..], "Water and steam properties are given from 0 °C"),
        (&["gas_cp(steam, 300 K)"][..], "gas_cp needs a gas first: air, N2, O2, Ar, CO2, H2, He, CH4."),
        (&["gas_mu(CH4, 800 K)"][..], "Methane: viscosity and conductivity are given from 200 K to 625 K"),
        (&["gas_rho(air, 300 K)"][..], "gas_rho takes the gas, a temperature and a pressure."),
    ] { assert!(error(lines).starts_with(msg), "{lines:?}: {}", error(lines)); }
}

#[test]
fn properties_review() {
    // Within millikelvins of the critical point the liquid and vapour branches meet at about ρc = 322 kg/m³.
    assert_eq!(result(&["water_T(220.638 bar, 2000 kJ/kg)"]), "373.9 °C");
    assert_eq!(result(&["water_rho(373.945 °C, 0.5)"]), "322.1 kg/m³");
    assert_eq!(result(&["water_h(220.639 bar, 0)"]), "2084 kJ/kg");
    // The ends of the range give themselves back.
    assert_eq!(result(&["water_T(10 bar, water_h(2000 °C, 10 bar))"]), "2000 °C");
    assert_eq!(result(&["water_T(10 bar, water_s(0 °C, 10 bar))"]), "0 °C");
    // Nitrogen and air below 300 K from coefficients valid there: cp(N₂, 200 K) = 1.040 kJ/(kg·K).
    assert_eq!(result(&["gas_cp(N2, 200 K)"]), "1.04 kJ/(kg·K)");
    // A sheet's own gas_flow(q) is drawn and worked out as any function; the gas is drawn as the library writes it.
    let o = run(&["gas_flow(q) = 2*q", "y = gas_flow(3)", "gas_s(co2, 300 K, 1 bar)"]);
    assert!(o.regions[1].result == "6" && o.regions[1].latex.contains("\\left(3\\right)") && o.regions[2].latex.contains("s_{\\mathrm{CO_2}}"), "{}", o.regions[1].latex);
    for (lines, msg) in [
        (&["water_x(500 Pa, 50 °C)"][..], "No vapour fraction below 611.2 Pa"),
        (&["water_Tsat(611.2 Pa)"][..], "Saturation is from 611.213 Pa"),
        (&["gas_rho(air, -300 °C, 1 bar)"][..], "An ideal gas needs an absolute temperature and a pressure above zero."),
        (&["water_h(1 bar, 0.5 rad)"][..], "water_h takes two of"),
        (&["water_cp(373.946 °C, 220.64 bar)"][..], "cp goes to infinity at the critical point"),
        (&["gas_mu(CH4, 100 K)"][..], "Methane: viscosity and conductivity are given from 200 K to 625 K (−73 °C"),
    ] { assert!(error(lines).starts_with(msg), "{lines:?}: {}", error(lines)); }
}

#[test]
fn data_into_tables() {
    let parse = |t: &str| crate::tabin::parse(t, false);
    let t = |v: &serde_json::Value| (v["cols"].as_array().unwrap().iter().map(|c| format!("{}|{}", c["name"].as_str().unwrap(), c["unit"].as_str().unwrap())).collect::<Vec<_>>(), v["rows"].clone(), v["notes"].as_array().unwrap().len());
    // Copied from a spreadsheet: tabs, a heading with units in brackets (m3 is m^3).
    let (c, r, n) = t(&parse("Q (m3/h)\tH [m]\n0\t50.3\n40\t46.5\n80\t37.4\n").unwrap());
    assert_eq!(c, ["Q|m^3/h", "H|m"]);
    assert_eq!(r, serde_json::json!([["0", "50.3"], ["40", "46.5"], ["80", "37.4"]]));
    assert_eq!(n, 0);
    // A European CSV: semicolons and a decimal comma; a second row of units; quotes; a byte-order mark.
    let (c, r, _) = t(&parse("\u{feff}\"Flow rate\";Head\r\nm3/h;m\r\n1,5;20,25\r\n2;\"19,5\"\r\n").unwrap());
    assert_eq!(c, ["Flow_rate|m^3/h", "Head|m"]);
    assert_eq!(r, serde_json::json!([["1.5", "20.25"], ["2", "19.5"]]));
    // A plain CSV with commas, names made valid and kept apart, an unknown unit noted, a short row padded.
    let (c, r, n) = t(&parse("T (degC),T (degC),3rd col (furlongs)\n1,2,3\n4,5\n").unwrap());
    assert_eq!(c, ["T|degC", "T_2|degC", "c3rd_col|"]);
    assert_eq!(r[1], serde_json::json!(["4", "5", ""]));
    assert_eq!(n, 1);
    // Numbers only: columns c1, c2.
    let (c, _, _) = t(&parse("1\t2\n3\t4").unwrap());
    assert_eq!(c, ["c1|", "c2|"]);
    assert!(parse("\n  \n").is_err());
    let big: String = (0..2500).map(|i| format!("{i}\n")).collect();
    assert_eq!(parse(&big).unwrap()["rows"].as_array().unwrap().len(), 2000);
    // A parsed table on a sheet: its columns are vectors with their units.
    let v = parse("Q (m3/h)\tH [m]\n0\t50.3\n40\t46.5\n80\t37.4\n120\t20.9\n160\t-1\n").unwrap();
    let mut s = sheet(&["fit H_f(q) = a + b*q + c*q^2 to Q, H", "H_f(100 m^3/h)"]);
    s.regions.insert(0, Region { id: 99, kind: Kind::Table, text: "Pump curve".into(), data: serde_json::json!({ "cols": v["cols"], "rows": v["rows"] }), ..Default::default() });
    let o = eval::run(&s);
    assert!(o.regions.iter().all(|r| r.error.is_none()), "{:?}", o.regions.iter().filter_map(|r| r.error.clone()).collect::<Vec<_>>());
    assert_eq!(o.regions[1].result, "a = 50.23 m, b = -0.009071 m/(m³/h), c = -0.001946 m/(m³/h)²; R² = 0.9999");
}

#[test]
fn curve_fitting() {
    // A name's SI value after the whole sheet is worked out.
    let val = |lines: &[&str]| -> f64 {
        let (name, rest) = lines.split_last().unwrap();
        let s = sheet(rest);
        let (o, env) = eval::run_env(&s, &eval::Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
        assert!(o.regions.iter().all(|r| r.error.is_none()), "{rest:?}");
        env.vars.get(&eval::canon(name)).map(|v| v.x()).unwrap_or(f64::NAN)
    };
    // Least squares against numpy.polyfit (a, b, c) and scipy curve_fit (A, τ; k, n).
    let q = ["Q_d = [0, 40, 80, 120, 160] m^3/h", "H_d = [50.3, 46.5, 37.4, 20.9, -1.0] m", "fit H(Q) = a + b*Q + c*Q^2 to Q_d, H_d"];
    assert_eq!(result(&q), "a = 50.23 m, b = -0.009071 m/(m³/h), c = -0.001946 m/(m³/h)²; R² = 0.9999");
    assert!((val(&[q[0], q[1], q[2], "a"]) - 50.231_428_571_428_6).abs() < 1e-9);
    assert!((val(&[q[0], q[1], q[2], "c"]) / -0.001_946_428_571_428_6 * 3600f64.powi(-2) - 1.0).abs() < 1e-9);
    assert_eq!(result(&[q[0], q[1], q[2], "H(100 m^3/h)"]), "29.86 m", "the fit defines its function");
    let t = ["t_d = [0, 1, 2, 3, 4, 5] s", "y_d = [10, 6.2, 3.5, 2.3, 1.3, 0.9] mm"];
    let e = [t[0], t[1], "fit y(t) = A*exp(-t/tau) to t_d, y_d for A = 5 mm, tau = 1 s"];
    assert_eq!(result(&e), "A = 10.03 mm, τ = 1.995 s; R² = 0.9990");
    assert!((val(&[e[0], e[1], e[2], "A"]) / 0.010_026_959_247_719_6 - 1.0).abs() < 1e-7 && (val(&[e[0], e[1], e[2], "tau"]) / 1.994_649_891_514_43 - 1.0).abs() < 1e-7);
    let p = ["x = [10, 20, 40, 80]", "y = [1.1, 4.1, 15.8, 62.5]", "fit f(z) = k*z^n to x, y for k = 0.01, n = 2"];
    assert!((val(&[p[0], p[1], p[2], "k"]) / 0.010_716_427_912_555 - 1.0).abs() < 1e-6 && (val(&[p[0], p[1], p[2], "n"]) / 1.978_769_928_007_445 - 1.0).abs() < 1e-7);
    // Listed parameters, a known term (no parameter) subtracted, a straight line through exact points.
    assert_eq!(result(&["L = 2 m", "x = [0, 1, 2] s", "y = [2, 4, 6] m", "fit s(t) = L + v*t to x, y for v"]), "v = 2 m/s; R² = 1.0000; L as defined", "a name the fit holds is said");
    assert_eq!(result(&["x = [1, 2, 4] m", "y = [3, 2, 1.5] N", "fit F(r) = a + b/r to x, y"]), "a = 1 N, b = 2 N·m; R² = 1.0000");
    for (lines, msg) in [
        (&["x = [1, 2, 3]", "y = [1, 2]", "fit f(z) = a + b*z to x, y"][..], "The data have 3 x values and 2 y values"),
        (&["x = [1, 2]", "y = [1, 2]", "fit f(z) = a + b*z + c*z^2 to x, y"][..], "3 parameters need at least 3 data points"),
        (&["x = [1, 1, 1]", "y = [1, 2, 3]", "fit f(z) = a + b*z to x, y"][..], "The data do not fix every parameter"),
        (&["x = [1, 2, 3]", "y = [1, 2, 3]", "fit f(z) = a*exp(b*z) to x, y"][..], "This model is not linear in its parameters"),
        (&["x = [1, 2, 3]", "y = [1, 2, 3]", "a = 1", "fit f(z) = a*z to x, y"][..], "Every name in this model is defined on the sheet already"),
        (&["x = [1, 2, 3] m", "y = [1, 2, 3] s", "fit f(z) = a + b*z to x, 3"][..], "The data are two vectors"),
        (&["x = [1, 2, 3] m", "y = [1, 2, 3] s", "fit f(z) = a + a*z to x, y"][..], "a multiplies terms in different units"),
        (&["x = [1, 2, 3] m", "y = [1, 2, 3] s", "fit f(z) = a + b*z to x, y"][..], ""),
        (&["x = [1, 2, 3]", "y = [1, 2, 3]", "fit f(z) = a + b*z"][..], "Give the data after the model"),
        (&["points([1, 2], [3, 4])"][..], "points(xs, ys) marks measured values on a plot"),
        (&["x = [1, 2] m", "y = [3, 4] s", "plot 2*q, points(x, y) for q in 0 .. 3"][..], "The points' x values are a length, the plot's x is a plain number."),
    ] { let got = error(lines); assert!(if msg.is_empty() { got.is_empty() } else { got.starts_with(msg) }, "{lines:?}: {got}"); }
}

#[test]
fn fitting_review() {
    let x = ["xs = [0, 1, 2, 3]", "ys = [1.1, 2.9, 5.1, 7]", "zs = [0, 1, 4, 9]"];
    // A fitted function keeps its own fitted values when a later fit reuses the names.
    let o = run(&[x[0], x[1], x[2], "fit f(z) = a + b*z to xs, ys", "y_1 = f(2)", "fit g(z) = a + b*z^2 to xs, zs for a, b", "y_2 = f(2)"]);
    assert!(o.regions[4].result == o.regions[6].result && o.regions[4].result == "5.02", "{} {}", o.regions[4].result, o.regions[6].result);
    // An absolute temperature stays absolute: T = −30 °C + 5 K/kW·P.
    let t = ["P_d = [0, 4, 8, 12] kW", "T_d = [-30, -10, 10, 30] °C", "fit T(P) = a + b*P to P_d, T_d"];
    assert_eq!(result(&t), "a = -30 °C, b = 5 K/kW; R² = 1.0000");
    assert_eq!(result(&[t[0], t[1], t[2], "T(16 kW)"]), "50 °C");
    // Exact data: round-off shown as 0; all y the same: R² is not defined unless the fit is exact.
    assert_eq!(result(&["Q_d = [0, 40, 80] m^3/h", "H_d = [50, 46.8, 37.2] m", "fit H(Q) = a + b*Q + c*Q^2 to Q_d, H_d"]), "a = 50 m, b = 0 m/(m³/h), c = -0.002 m/(m³/h)²; R² = 1.0000");
    assert_eq!(result(&["xs = [1, 2, 3, 4]", "ys = [5, 5, 5, 5]", "fit f(z) = b*z to xs, ys"]), "b = 1.667; R² = —");
    for (lines, msg) in [
        (&[x[0], x[1], "fit f(z) = p*q*z to xs, ys for p = 0, q = 0"][..], "p does not change the model at its starting guess"),
        (&[x[0], x[1], "fit f(z) = s*z to xs, ys for s = 1, w = 2"][..], "w is listed but is not in the model."),
        (&[x[0], x[1], "fit f(z) = a + b*z to xs, ys for a, a"][..], "a is listed twice."),
        (&[x[0], x[1], "fit f(z) = a + b*z to xs, ys for a, z"][..], "z is the model's variable, not a parameter."),
        (&[x[0], "ys = [1, 2, 0/0, 4]", "fit f(z) = a + b*z to xs, ys"][..], ""),
        (&["xs = 1, 2 .. 6000", "ys = xs*2", "fit f(z) = a*exp(b*z/6000) to xs, ys for a = 1, b = 1"][..], "A fit from starting guesses takes at most 5,000 points."),
        (&[x[0], x[1], "fit f(z) = 2*(a + b*z) to xs, ys"][..], "This model is not linear in its parameters as written: multiply out brackets"),
        (&[x[0], x[1], "fit f(z) = a + b*z + 1 m to xs, ys"][..], "Cannot add"),
    ] { let got = error(lines); assert!(if msg.is_empty() { !got.is_empty() } else { got.starts_with(msg) }, "{lines:?}: {got}"); }
    // A blank cell in a table column is said, not taken for dependent data.
    let mut s = sheet(&["fit f(z) = a + b*z to X, Y"]);
    s.regions.insert(0, Region { id: 99, kind: Kind::Table, data: serde_json::json!({ "cols": [{ "name": "X" }, { "name": "Y" }], "rows": [["1", "2"], ["2", ""], ["3", "6"]] }), ..Default::default() });
    let e = eval::run(&s).regions[1].error.clone().map(|e| e.msg).unwrap_or_default();
    assert!(e.starts_with("Value 2 of the y data is empty or not a number."), "{e}");
}

#[test]
fn reading_data_review() {
    let rows = |t: &str, pasted: bool| { let v = crate::tabin::parse(t, pasted).unwrap(); (v["cols"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap().to_string()).collect::<Vec<_>>(), v["rows"].clone(), v["notes"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect::<Vec<_>>()) };
    // One column copied with decimal commas (no tabs): one column, not two.
    assert_eq!(rows("1,5\n2,5\n3,5", true).1, serde_json::json!([["1.5"], ["2.5"], ["3.5"]]));
    // A title above the table is left out; 1,2 in a comma file is two cells.
    let (c, r, n) = rows("Pump test 2026\nQ,H\n1,2\n3,4", false);
    assert!(c == ["Q", "H"] && r == serde_json::json!([["1", "2"], ["3", "4"]]) && n[0].starts_with("Left out 1 line"), "{c:?} {r} {n:?}");
    // Thousands with commas in tab-separated text; thousands with points or spaces before a decimal comma.
    let (_, r, n) = rows("1,234\t2\n5,678\t3", true);
    assert!(r == serde_json::json!([["1234", "2"], ["5678", "3"]]) && n.iter().any(|x| x.contains("thousands")), "{r}");
    assert_eq!(rows("Q;H\n1.234,5;2\n1 234,5;3", false).1, serde_json::json!([["1234.5", "2"], ["1234.5", "3"]]));
    // Values with units are data, not a heading; quoted line breaks; old line ends; a heading alone.
    assert_eq!(rows("12 m;3 s\n4 m;5 s", false).1, serde_json::json!([["12 m", "3 s"], ["4 m", "5 s"]]));
    assert_eq!(rows("a,b\n\"multi\nline\",2\n3,4", false).1, serde_json::json!([["multi\nline", "2"], ["3", "4"]]));
    assert_eq!(rows("Q,H\r1,2\r3,4", false).1, serde_json::json!([["1", "2"], ["3", "4"]]));
    let (c, r, _) = rows("Q (m3/h);H [m]", false);
    assert!(c == ["Q", "H"] && r == serde_json::json!([["", ""]]), "{c:?} {r}");
}

#[test]
fn differential_equations() {
    // Against exact solutions: decay x = e^(−t/τ); a spring y = A cos ωt, y' = −Aω sin ωt (ω = √(k/m) = 10 rad/s);
    // cooling T = T_a + (T₀ − T_a) e^(−t/τ); a = e^t and b = e^t − 1 together (b' = a).
    let close = |lines: &[&str], want: f64| {
        let (o, env) = eval::run_env(&sheet(lines), &eval::Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
        assert!(o.regions.iter().all(|r| r.error.is_none()), "{lines:?}: {:?}", o.regions.iter().filter_map(|r| r.error.clone()).collect::<Vec<_>>());
        let got = env.vars.get("got").map(|v| v.x()).unwrap();
        assert!(((got - want) / want).abs() < 1e-7, "{lines:?}: {got} against {want}");
    };
    close(&["tau = 2 s", "ode x' = -x/tau for t in 0 s .. 10 s from x = 1 m", "got = x(3.7 s)"], (-3.7f64 / 2.0).exp());
    let spring = ["k = 100 N/m", "m_1 = 1 kg", "ode y'' = -k/m_1*y for t in 0 .. 1 s from y = 1 cm, y' = 0"];
    close(&[spring[0], spring[1], spring[2], "got = y(0.73 s)"], 0.01 * (10.0f64 * 0.73).cos());
    close(&[spring[0], spring[1], spring[2], "got = y'(0.05 s)"], -0.1 * (0.5f64).sin());
    close(&["T_a = 20 °C", "ode T' = (T_a - T)/(600 s) for t in 0 .. 1 h from T = 80 °C", "got = T(10 min)"], 293.15 + 60.0 * (-1.0f64).exp());
    close(&["ode a' = a/(1 s), b' = a for t in 0 .. 3 s from a = 1 m, b = 0 m*s", "got = b(3 s)"], 3f64.exp() - 1.0);
    // What the line shows: the values at the end, and a plot of the states.
    let o = run(&["T_a = 20 °C", "ode T' = (T_a - T)/(600 s) for t in 0 .. 1 h from T = 80 °C", "T(10 min)"]);
    assert_eq!(o.regions[1].result, "at t = 1 h: T = 20.15 °C");
    assert_eq!(o.regions[2].result, "42.07 °C", "an absolute temperature stays absolute");
    assert!(o.regions[1].plot.as_ref().is_some_and(|p| p.series.len() == 1 && p.yunit == "°C" && p.xs.len() == 121));
    assert_eq!(result(&[spring[0], spring[1], spring[2]]), "at t = 1 s: y = -8.391 mm, y' = 0.0544 m/s");
    for (lines, msg) in [
        (&["ode z' = z^2 for t in 0 .. 2 s from z = 1 Hz"][..], "The solution changes too fast to follow"),
        (&["ode q' = 3 for t in 0 .. 1 s from q = 1 m"][..], "q' must be in a length per a time"),
        (&["ode q'' = -q/(1 s^2) for t in 0 .. 1 s from q = 1 m"][..], "Give a starting value for q'"),
        (&["ode u' = -u/(1 s) for t in 0 .. 1 s from u = 1 m, w = 2"][..], "w is not one of these equations' states: they are u."),
        (&["ode u = -u for t in 0 .. 1 s from u = 1 m"][..], "Write each equation for a derivative"),
        (&["ode u' = -u/(1 s) for t in 1 s .. 0 s from u = 1 m"][..], "The range must go from a smaller to a larger value."),
        (&["ode u' = -u/(1 s) for t in 0 .. 1 s"][..], "Give the starting values after the range"),
        (&["ode u'' = -u/(1 s^2) for t in 0 .. 1 s from u = 1 m, u' = 1 m"][..], "u' is the rate of u, so it is in a length per a time"),
        (&["ode x' = -x/(2 s) for t in 0 s .. 10 s from x = 1 m", "x(20 s)"][..], "x is solved from 0 s to 10 s only."),
        (&["ode x' = -x/(2 s) for t in 0 s .. 10 s from x = 1 m", "x(2 m)"][..], "x takes a time, not a length."),
    ] { assert!(error(lines).starts_with(msg), "{lines:?}: {}", error(lines)); }
}

#[test]
fn differential_equations_review() {
    // A trial step that overshoots below zero (√ of a negative) shortens the step instead of failing the line.
    assert_eq!(result(&["ode z' = -sqrt(z)^2/(1 s) for t in 0 .. 10 s from z = 1"]), "at t = 10 s: z = 45.4×10⁻⁶");
    // Past the time the tank empties, it says when, and the time reads in the unit typed.
    assert!(error(&["ode h' = -0.001*sqrt(2*g*h) for t in 0 .. 15 min from h = 2 m"]).starts_with("At t = 10.64 min: sqrt of a negative number"));
    // Units after numbers stay units on an ode line, also with powers and brackets.
    assert_eq!(result(&["ode V' = 0.5 m^3/h for t in 0 .. 2 h from V = 0 m^3"]), "at t = 2 h: V = 1 m³");
    assert_eq!(result(&["A = 2 m^2", "C = 1 MJ/K", "ode T' = -10 W/(m^2*K)*A*(T - 20 °C)/C for t in 0 .. 1 h from T = 80 °C"]), "at t = 1 h: T = 75.83 °C");
    // A state at rest with a rate of round-off; a fast decay over a long time ends near zero.
    assert!(error(&["ode x' = 1 m/s*(sin(t/(1 s))^2 + cos(t/(1 s))^2 - 1) for t in 0 .. 10 s from x = 0 m"]).is_empty());
    let (_, env) = eval::run_env(&sheet(&["ode w' = -1000*w/(1 s) for t in 0 .. 100 s from w = 1 m", "got = w(100 s)"]), &eval::Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
    assert!(env.vars.get("got").unwrap().x().abs() < 1e-11);
    // A later program function replaces a solved state of the same name.
    assert_eq!(result(&["ode x' = -x/(1 s) for t in 0 .. 1 s from x = 1 m", "x(a) =\n  return 7*a", "x(2)"]), "14");
    // Between steps, as accurate as at them: the dense output of the method.
    let (_, env) = eval::run_env(&sheet(&["ode y'' = -y/(1 s^2) for t in 0 .. 20 s from y = 1 m, y' = 0"]), &eval::Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
    let sol = env.odes.get("y").unwrap().0.clone();
    for k in 0..140 { let t = 0.07 + k as f64 * 0.1421; assert!((sol.path.at(0, t) - t.cos()).abs() < 1e-8 && (sol.path.slope(1, t) + t.cos()).abs() < 5e-8, "{t}"); }
    for (lines, msg) in [
        (&["ode x' = if(t < 1 s, -x/(1 s), 1) for t in 0 .. 3 s from x = 1 m"][..], "At t = 1 s: x' must be in a length per a time"),
        (&["ode x' = 1 m/K for T in 0 .. 40 °C from x = 0 m"][..], "Give 0 with its unit here"),
        (&["ode t' = -t/(1 s) for t in 0 .. 1 s from t = 1 s"][..], "t is the variable the equations run over"),
        (&["ode u' = -u/(1 s) for t in 0 .. 1 s from u = 1 m, u = 2 m"][..], "u has two starting values."),
        (&["ode u' = -u/(1 s) for t' in 0 .. 1 s from u = 1 m"][..], "The variable after for is a plain name"),
    ] { assert!(error(lines).starts_with(msg), "{lines:?}: {}", error(lines)); }
    assert_eq!(result(&["ode q' = -q/(1 s) for t in -1 s .. 0 from q = 1 m"]), "at t = 0 s: q = 367.9 mm");
}

#[test]
fn units_of_the_sheets_own() {
    // An oil barrel is 158.987294928 L (42 US gallons): 2 bbl = 317.97 L; 50 000 bbl/day = 331.2 m³/h.
    let u = ["unit bbl_oil = 158.987294928 L", "unit kbbl = 1000 bbl_oil"];
    assert_eq!(result(&[u[0]]), "1 bbl_oil = 159 L");
    assert_eq!(result(&[u[0], "V = 2 bbl_oil", "V*1"]), "318 L");
    assert_eq!(result(&[u[0], u[1], "Q = 50 kbbl/day", "Q*1"]), "331.2 m³/h");
    // A result shown in the sheet's own unit, as chosen in its unit menu.
    let mut s = sheet(&[u[0], "V = 1 m^3*5"]);
    s.regions[1].unit = "bbl_oil".into();
    assert_eq!(eval::run(&s).regions[1].result, "31.45 bbl_oil");
    assert!(run(&[u[0]]).regions[0].latex.starts_with("\\text{unit } 1\\,\\mathrm{bbl\\_oil} ="));
    // A unit is known only below its line, and only on its sheet.
    assert!(error(&["V = 2 bbl_oil", u[0]]).is_empty() && result(&["V = 2 bbl_oil", u[0]]).starts_with("1 bbl_oil"));
    assert!(run(&["V = 2 bbl_oil", u[0]]).regions[0].error.is_some());
    assert!(run(&["W = 2 bbl_oil"]).regions[0].error.is_some(), "another sheet does not know it");
    assert_eq!(result(&["unit = 3"]), "3", "unit is still a name");
    for (lines, msg) in [
        (&["unit m = 2 ft"][..], "m is a unit already"),
        (&["x = 3", "unit x = 2 m"][..], "x is a name on this sheet already"),
        (&["unit tc = 20 °C"][..], "A unit cannot be an absolute temperature"),
        (&["unit z = 0 m"][..], "A unit is a size above zero."),
        (&["unit w = [1, 2] m"][..], "A unit is one value"),
    ] { assert!(error(lines).starts_with(msg), "{lines:?}: {}", error(lines)); }
}

#[test]
fn units_of_the_sheets_own_review() {
    // The definition shows its value once; a unit is in the menu of results of its kind.
    let o = run(&["unit bbl_oil = 158.987 L", "V = 2 m^3"]);
    assert!(o.regions[0].input && o.regions[1].units.contains(&"bbl_oil".to_string()));
    assert_eq!(result(&["unit q = 2 m", "unit qq = 3 q"]), "1 qq = 6 m");
    for (lines, msg) in [
        (&["x = 2 qq", "unit qq = 2 m"][..], "qq is a unit defined further down: move its line above this one."),
        (&["z = zu", "unit zu = 3 m"][..], "zu is a unit defined further down"),
        (&["unit for = 2 m"][..], "for is a word the sheet reads itself"),
        (&["unit sin = 2 m"][..], "sin is a word the sheet reads itself"),
        (&["unit water_h = 2 m"][..], "water_h is a word the sheet reads itself"),
        (&["unit hh = 2 m", "hh = 3"][..], ""),
        (&["unit zz = 1e10 m", "unit yy = 1e300 zz"][..], "This unit is too large to hold"),
    ] {
        let o = run(lines);
        let first = o.regions.iter().find_map(|r| r.error.clone()).map(|e| e.msg).unwrap_or_default();
        assert!(if msg.is_empty() { first.starts_with("hh is a name on this sheet already") } else { first.starts_with(msg) }, "{lines:?}: {first}");
    }
    // A display unit defined further down says so.
    let mut s = sheet(&["V = 1 m^3", "unit zz = 2 m^3"]);
    s.regions[0].unit = "zz".into();
    assert!(eval::run(&s).regions[0].warn.starts_with("zz is a unit defined further down"));
}

#[test]
fn dynamic_systems() {
    let o = run(&[
        "w_n = 2 rad/s", "z = 0.3", "G(s) = w_n^2/(s^2 + 2*z*w_n*s + w_n^2)",
        "a = step(G, 1.5 s)", "b = impulse(G, 1 s)", "c = overshoot(G)", "d = risetime(G)", "e = settling(G)", "f = peaktime(G)", "h = wn(G)", "k = zeta(G)",
        "L(s) = 5/(s*(s + 1)*(s + 2))", "pmL = pm(L)", "n = gm(L)", "q = wgc(L)", "r = wpc(L)",
        "m_1 = 2 kg", "c_1 = 3 kg/s", "k_1 = 4 N/m", "M(s) = 1/(m_1*s^2 + c_1*s + k_1)", "W(s) = 1/(2 kg*s^2 + 3 kg/s*s + 4 N/m)", "dcgain(W)", "u = dcgain(M)", "x = step(M, [0 s, 1 s], 8 N)",
        "X(s) = 1/(s + 1 kg)", "y = poles(X)", "D(s) = exp(-s*1 s)", "poles(D)", "E(s) = s + 1", "step(E, 1 s)", "step(G, -1 s)", "overshoot(L)",
        "pm(M)", "I(s) = 1/s", "dcgain(I)", "zeros(I)", "poles(G + G)", "P(s) = s^0.5", "poles(P)", "poles(w_n)",
    ]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| (r.result.clone(), r.error.as_ref().map(|e| e.msg.clone()).unwrap_or_default())).unwrap();
    // scipy.signal: step(1.5 s) = 1.355454, impulse(1 s) = 1.085869; overshoot e^(−πζ/√(1−ζ²)) = 0.3723, peak π/ω_d = 1.6466 s,
    // rise 0.66067 s, settling 5.61504 s. 5/(s(s+1)(s+2)): phase crossover √2 rad/s with gain margin 1.2; crossover 1.2885 rad/s.
    assert_eq!(res("a").0, "1.355");
    assert_eq!(res("b").0, "1.086 Hz");
    assert_eq!((res("c").0, res("d").0, res("e").0, res("f").0), ("0.3723".into(), "660.7 ms".into(), "5.615 s".into(), "1.647 s".into()));
    assert_eq!((res("h").0, res("k").0), ("2 rad/s".into(), "0.3".into()));
    assert_eq!((res("n").0, res("r").0, res("q").0), ("1.2".into(), "1.414 rad/s".into(), "1.289 rad/s".into()));
    assert!(res("pmL").0.starts_with("5.0"), "{:?}", res("pmL"));
    // Units: a mass on a spring settles at F/k; 8 N on 4 N/m is 2 m.
    assert_eq!(res("u"), ("0.25 m/N".into(), String::new()));
    assert!(res("x").0 == "[0, 1.106] m", "{:?}", res("x"));
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    for want in ["Terms with different units", "does not make a transfer function", "more zeros than poles", "has no finite zeros", "times of 0 s or more",
        "pole at s = 0 (an integrator): its step response does not settle", "has units", "is the variable: give values with units", "gain grows without limit", "whole numbers", "is not a transfer function: define it above", "takes the name of a transfer function"] {
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
}

#[test]
fn dynamic_systems_hard_cases() {
    // From the 0.2.11 review, each against an exact answer: a 20th-order lag (20!/((s+1)…(s+20)) at 3 s = 0.36014),
    // eight poles a decade apart (partial fractions in exact arithmetic: 5.86663e-21 at 1 s), repeated poles that settle
    // late ((s+1)^-8 settles at 14.82 s; (s+1)^-20 rises in 11.38 s and settles at 30.22 s), a lightly damped pair (peak
    // at π s, overshoot e^(−πζ/√(1−ζ²)) = 0.99969), loops crossing far from their poles (1000/(s+1): 999.9995 rad/s and
    // 90.057°), plain-number transfer functions with no units, and factors that cancel when repeated.
    let o = run(&[
        "W(s) = 2432902008176640000/((s+1)*(s+2)*(s+3)*(s+4)*(s+5)*(s+6)*(s+7)*(s+8)*(s+9)*(s+10)*(s+11)*(s+12)*(s+13)*(s+14)*(s+15)*(s+16)*(s+17)*(s+18)*(s+19)*(s+20))",
        "a = step(W, 3 s)",
        "F(s) = 1e8/((s+1)*(s+10)*(s+100)*(s+1000)*(s+10000)*(s+100000)*(s+1000000)*(s+10000000))", "b = step(F, 1 s)",
        "A(s) = 1/(s + 1)^8", "c = settling(A)", "B(s) = 1/(s + 1)^20", "d = risetime(B)", "e2 = settling(B)",
        "Z(s) = 1/(s^2 + 2e-4*s + 1)", "f = peaktime(Z)", "h = overshoot(Z)",
        "L(s) = 1000/(s + 1)", "k = pm(L)", "m2 = wgc(L)", "M(s) = 0.001/(s*(s + 1))", "n = wgc(M)",
        "I(s) = 1/s", "q = step(I, 2 s)", "K(s) = 10/s", "r = pm(K)",
        "Y(s) = (s + 1)^3/((s + 1)^3*(s + 2))", "u = poles(Y)", "V(s) = 1/(s^4 + 2.6131*s^3 + 3.4142*s^2 + 2.6131*s + 1)", "w = poles(V)",
        "G(s) = 1/(s + 1e9)", "step(G, 1e300 s)", "Q(s) = (s + 1)/(s + 2)", "x = risetime(Q)", "C(s) = 5", "risetime(C)",
    ]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_else(|| panic!("{n}"));
    assert_eq!((res("a"), res("b")), ("0.3601".into(), "5.867×10⁻²¹".into()));
    assert_eq!((res("c"), res("d"), res("e2")), ("14.82 s".into(), "11.38 s".into(), "30.22 s".into()));
    assert_eq!((res("f"), res("h")), ("3.142 s".into(), "0.9997".into()));
    assert_eq!((res("k"), res("m2"), res("n")), ("90.06°".into(), "1000 rad/s".into(), "1×10⁻³ rad/s".into()));
    assert_eq!((res("q"), res("r")), ("2".into(), "90°".into()));
    assert_eq!(res("u"), "[-2] rad/s");
    assert_eq!(res("w"), "[-0.3827 + 0.9239j, -0.3827 − 0.9239j, -0.9239 + 0.3827j, -0.9239 − 0.3827j] rad/s");
    assert_eq!(res("x"), "0 ms");
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    assert!(errs.iter().any(|e| e.contains("grows too large")) && errs.iter().any(|e| e.contains("constant gain")), "{errs:?}");
    assert_eq!(errs.len(), 2, "{errs:?}");
}

#[test]
fn signal_processing() {
    let o = run(&[
        "t = 0 s, 0.2 ms .. 199.8 ms", "x = sin(2*pi*123.4 Hz*t)", "a = fpeak(x, 5 kHz)", "b = fpeak(x, 0.2 ms)",
        "y = 2 V*cos(2*pi*100 Hz*t) + 0.5 V", "c = spectrum(y)", "d = c[21]", "e1 = c[1]", "f = freqs(y, 5 kHz)", "g = f[21]", "h = rms(y)",
        "k = std([2, 4, 4, 4, 5, 5, 7, 9])", "m = conv([1, 2, 3], [0.5, -1])", "n = movmean([1, 2, 3, 4, 5], 3)", "q = trapz([0, 1, 4] W, [0, 1, 2] s)",
        "r = hann(5)", "u = filter([1], [1, -0.5], [1, 0, 0, 0])", "X = fft([1, 0, -1, 0])", "w = ifft(fft([1 m, 2 m, 3 m]))",
        "rms([1, 2] °C)", "fpeak(x, 5 m)", "thd(x, 5 kHz, 3 Hz)", "lowpass(x, 5 kHz, 3 kHz)", "lowpass(x, 5 kHz, 100 Hz, 11)", "filter([1], [0, 1], x)",
        "trapz([1, 2], [1, 2, 3])", "movmean(x, 0)", "filter([1], [1, -2], x)", "spectrum(fft(x))", "hann(2.5)",
    ]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_else(|| panic!("{n}"));
    assert_eq!((res("a"), res("b")), ("123.4 Hz".into(), "123.4 Hz".into()));
    assert_eq!((res("d"), res("e1"), res("g"), res("h")), ("2 V".into(), "500 mV".into(), "100 Hz".into(), "1.5 V".into()));
    // numpy: std(ddof=1) of the eight values = 2.13809; convolve([1,2,3],[0.5,-1]) = [0.5, 0, −0.5, −3].
    assert_eq!((res("k"), res("m")), ("2.138".into(), "[0.5, 0, -0.5, -3]".into()));
    assert_eq!((res("n"), res("q"), res("r")), ("[1.5, 2, 3, 4, 4.5]".into(), "3 J".into(), "[0, 0.5, 1, 0.5, 0]".into()));
    assert_eq!((res("u"), res("X"), res("w")), ("[1, 0.5, 0.25, 0.125]".into(), "[0, 2, 0, 2]".into(), "[1, 2, 3] m".into()));
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    for want in ["temperature differences", "sampling rate is a frequency", "too few cycles", "between 0 and half the sampling rate", "whole number from 1 to 10",
        "first of a must not be zero", "same length", "whole number of samples", "unstable", "real samples", "whole number of points"] {
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
    assert_eq!(errs.len(), 11, "{errs:?}");
}

#[test]
fn signal_processing_review() {
    // From the 0.2.12 review, each against its exact answer: angular frequencies read as cycles (314.159 rad/s, 3000 rpm
    // and 2π·50 Hz are 50 Hz); THD of a tone with 5 % and 3 % harmonics is √(0.05² + 0.03²) = 0.0583095 (to 0.2 % at 7.7 cycles),
    // with a fundamental given 2 % off, and refused below 7 cycles; a constant is refused; transforms of real even
    // signals are real; a moving mean wider than the signal is the mean; rms and std near the largest number.
    let o = run(&[
        "t = 0 s, 0.2 ms .. 199.8 ms", "x = sin(2*pi*50 Hz*t) + 0.1*sin(2*pi*150 Hz*t)",
        "a = thd(x, 5 kHz, 314.159 rad/s)", "b = thd(x, 5 kHz, 3000 rpm)", "c = fpeak(x, 2*pi*5 kHz)",
        "y1 = lowpass(x, 5 kHz, 1000 rad/s)", "y2 = lowpass(x, 5 kHz, 159.15494309 Hz)", "d = y1[501] - y2[501]",
        "t2 = 0 s, 1 ms .. 153 ms", "z = sin(2*pi*50 Hz*t2) + 0.05*sin(2*pi*150 Hz*t2) + 0.03*sin(2*pi*250 Hz*t2)", "e1 = thd(z, 1 kHz, 50 Hz)",
        "t3 = 0 s, 1 ms .. 1999 ms", "z3 = sin(2*pi*50 Hz*t3) + 0.05*sin(2*pi*150 Hz*t3) + 0.03*sin(2*pi*250 Hz*t3)", "g = thd(z3, 1 kHz, 49 Hz)",
        "h = ifft(fft([1, 0, 2, 0, 3]))", "k = fft([1, 1, 1, 1])", "m = movmean([1, 2, 3], 1e30)", "n = rms([1e308, 1e308])", "q = std([20, 21, 22] °C)",
        "t4 = 0 s, 1 ms .. 99 ms", "thd(sin(2*pi*50 Hz*t4), 1 kHz, 50 Hz)", "fpeak(0.1 + 0*t4/(1 s), 1 kHz)", "rms([1e308, -1e308])*1e10",
    ]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_else(|| panic!("{n}"));
    assert_eq!((res("a"), res("b"), res("c")), ("0.1".into(), "0.1".into(), "50 Hz".into()));
    assert!(res("d") == "0" || res("d").contains("10⁻"), "{}", res("d"));
    // At 7.7 cycles, not whole, the window's leakage leaves 0.2 %: 0.05841.
    assert_eq!((res("e1"), res("g")), ("0.05841".into(), "0.05831".into()));
    assert_eq!((res("h"), res("k"), res("m")), ("[1, 0, 2, 0, 3]".into(), "[4, 0, 0, 0]".into(), "[2, 2, 2]".into()));
    assert_eq!((res("n"), res("q")), ("100×10³⁰⁶".into(), "1 K".into()));
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    for want in ["at least 7", "constant", "too large"] { assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}"); }
    assert_eq!(errs.len(), 3, "{errs:?}");
}

#[test]
fn pumps_and_fluids() {
    // Python on its own (scipy brentq for Colebrook; ISO 5167-2 written out again): 120 m³/h in 200 m of 154 mm pipe
    // (ε 0.045 mm, ρ 998, μ 1 mPa·s) loses 35 420.743 Pa, a head of 3.6191489 m; ns at 0.1 m³/s, 30 m, 1450 rpm is
    // 0.67595093, nss at 4 m 3.0634523; C at β 0.6, Re 1e5, D 100 mm is 0.61084457; ε at 20 kPa of 300 kPa, κ 1.4,
    // 0.98077530; a gas through 60/102.26 mm at 25 kPa (ρ 3.5, μ 18 µPa·s, 300 kPa) 0.74594833 kg/s; the wave speed in
    // a 300 × 8 mm steel pipe of water 1249.2571 m/s.
    let o = run(&[
        "Q = 120 m^3/h", "D = 154 mm", "L = 200 m", "ε = 0.045 mm", "ρ = 998 kg/m^3", "μ = 0.001 Pa*s",
        "a = pipe_dp(Q, D, L, ε, ρ, μ)", "b = pipe_q(a, D, L, ε, ρ, μ)", "c = fhead(Q, D, L, ε, μ/ρ)", "d = pipe_dp(-Q, D, L, ε, ρ, μ)",
        "Qs = 0 m^3/h, 60 m^3/h .. 120 m^3/h", "e2 = pipe_dp(Qs, D, L, ε, ρ, μ)",
        "f = ns(0.1 m^3/s, 30 m, 1450 rpm)", "f2 = ns(0.1 m^3/s, 30 m, 151.84364 rad/s)", "h = nss(0.1 m^3/s, 4 m, 1450 rpm)",
        "k = orifice_C(0.6, 1e5, 100 mm)", "eo = orifice_eps(0.6, 20 kPa, 300 kPa, 1.4)",
        "n = orifice_m(60 mm, 102.26 mm, 25 kPa, 3.5 kg/m^3, 0.000018 Pa*s, 300 kPa, 1.4)", "q = wavespeed(2.2 GPa, 998 kg/m^3, 300 mm, 8 mm, 200 GPa)",
        "r = fdarcy(1000, 0.01)", "u = pipe_q(1 Pa, D, L, ε, ρ, μ)",
        "orifice_C(0.8, 1e5, 100 mm)", "orifice_C(0.5, 3000, 100 mm)", "orifice_m(10 mm, 102 mm, 25 kPa, 998 kg/m^3, 0.001 Pa*s)", "pipe_dp(Q, D, L, 1 m, ρ, μ)",
        "ns(1 m^3/s, 3 m, 1 m)", "pipe_dp(Q, D, L, ε, ρ, 1 m)", "fdarcy(-5, 0)", "orifice_eps(0.5, 100 kPa, 300 kPa, 1.4)", "pipe_dp([1 m^3/s, 2 m^3/s], [1 m, 2 m, 3 m], L, ε, ρ, μ)",
    ]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_else(|| panic!("{n}"));
    assert_eq!((res("a"), res("b"), res("c"), res("d")), ("35.42 kPa".into(), "120 m³/h".into(), "3.619 m".into(), "-35.42 kPa".into()));
    assert!(res("e2").starts_with("[0, ") && res("e2").ends_with("35.42] kPa"), "{}", res("e2"));
    assert_eq!((res("f"), res("f2"), res("h")), ("0.676".into(), "0.676".into(), "3.063".into()));
    assert_eq!((res("k"), res("eo"), res("n"), res("q")), ("0.6108".into(), "0.9808".into(), "0.7459 kg/s".into(), "1249 m/s".into()));
    assert_eq!((res("r"), res("u")), ("0.064".into(), "0.2485 m³/h".into()));
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    for want in ["outside ISO 5167-2 (0.1 to 0.75)", "below ISO 5167-2's 5000", "β = d/D = 0.0980", "below half the diameter", "frequency of rotation",
        "needs units of", "Re must be above zero", "below ISO 5167-2's 0.75", "the same length"] {
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
    assert_eq!(errs.len(), 9, "{errs:?}");
}

#[test]
fn pumps_and_fluids_review() {
    // From the 0.2.13 review: in a 0.1 m pipe, 100 m long (ρ 1000, μ 1 mPa·s), laminar flow ends at 7.36 Pa (Re 2300,
    // 0.6503 m³/h) and turbulent flow starts near 12.5 Pa: between them the flow is held at Re 2300, so the flow never
    // falls as the pressure drop rises. κ outside 1 to 2 is refused; no differential pressure gives no flow; the
    // functions of the modules are drawn upright.
    let o = run(&[
        "D = 0.1 m", "L = 100 m", "ρ = 1000 kg/m^3", "μ = 0.001 Pa*s",
        "a = pipe_q(7.3 Pa, D, L, 0 m, ρ, μ)", "b = pipe_q(7.4 Pa, D, L, 0 m, ρ, μ)", "c = pipe_q(10 Pa, D, L, 0 m, ρ, μ)", "d = pipe_q(20 Pa, D, L, 0 m, ρ, μ)",
        "e1 = orifice_m(60 mm, 102.26 mm, [0 kPa, 25 kPa], 998.3 kg/m^3, 0.001 Pa*s)",
        "orifice_m(60 mm, 102.26 mm, 25 kPa, 3.5 kg/m^3, 0.000018 Pa*s, 300 kPa, 0.0001)", "orifice_eps(0.5, 1 kPa, 300 kPa, 3)",
    ]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_else(|| panic!("{n}"));
    assert_eq!((res("a"), res("b"), res("c"), res("d")), ("0.645 m³/h".into(), "0.6503 m³/h".into(), "0.6503 m³/h".into(), "0.8588 m³/h".into()));
    assert_eq!(res("e1"), "[0, 12.95] kg/s");
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    assert!(errs.len() == 2 && errs.iter().all(|e| e.contains("not a ratio of specific heats")), "{errs:?}");
    let tex = &o.regions[4].latex;
    assert!(tex.contains("\\operatorname{pipe\\_q}"), "{tex}");
}

#[test]
fn heat_transfer() {
    // Python on its own (Incropera's formulas written again): at NTU 1, Cr 0.5 the effectiveness is 0.56473340 counter,
    // 0.51791323 parallel, 0.53993956 one shell pass, 0.54476371 crossflow unmixed; the inverses give NTU 1 back.
    // lmtd(60 K, 20 K) = 36.409569 K. F for a shell 150 → 90 °C, tubes 30 → 70 °C is 0.91048060, the same found
    // from ε-NTU (NTU_counter/NTU_shell at the same ε). Dittus–Boelter at Re 5e4, Pr 5: 251.47328 heated, 214.08924
    // cooled; Gnielinski 285.17328; Churchill–Bernstein at Re 6071, Pr 0.7, 40.637086 (Incropera's Example 7.4: 40.6);
    // Churchill–Chu, a vertical plate at Ra 1e9, 122.61506, a horizontal cylinder at Ra 1e6, 14.510191.
    let o = run(&[
        "a1 = eff_counter(1, 0.5)", "a2 = eff_parallel(1, 0.5)", "a3 = eff_shell(1, 0.5)", "a4 = eff_cross(1, 0.5)",
        "a5 = ntu_counter(a1, 0.5)", "a6 = ntu_shell(a3, 0.5)", "a7 = ntu_counter(0.9, 1)",
        "b1 = lmtd(60 K, 20 K)", "b2 = lmtd_F(150 °C, 90 °C, 30 °C, 70 °C)", "b3 = lmtd_F(100 °C, 100 °C, 20 °C, 60 °C)",
        "c1 = nu_dittus(5e4, 5)", "c2 = nu_dittus(5e4, 5, 0.3)", "c3 = nu_gnielinski(5e4, 5)", "c4 = nu_cyl(6071, 0.7)",
        "c5 = nu_vplate(1e9, 0.7)", "c6 = nu_hcyl(1e6, 0.7)", "d1 = erf(0.5)", "d2 = erfc(3)", "d3 = eff_counter([0.5, 1, 2], 0.5)",
        "ntu_shell(0.9, 1)", "lmtd(20 K, -5 K)", "lmtd_F(150 °C, 90 °C, 30 °C, 140 °C)", "nu_dittus(5000, 5)", "eff_counter(1, 1.5)",
        "lmtd(150 °C, 90 °C)", "nu_gnielinski(1e4, 1 m)", "nu_dittus(1e5, 5, 0.5)", "nu_vplate(1e13, 0.7)", "eff_counter(-1, 0.5)",
    ]);
    let x = |n: &str| o.regions.iter().find(|r| r.name == n).and_then(|r| r.value.replace(' ', "").parse::<f64>().ok()).unwrap_or(f64::NAN);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_default();
    for (n, want) in [("a1", 0.5647), ("a2", 0.5179), ("a3", 0.5399), ("a4", 0.5448), ("a5", 1.0), ("a6", 1.0), ("a7", 9.0), ("b2", 0.9105), ("b3", 1.0),
        ("c1", 251.5), ("c2", 214.1), ("c3", 285.2), ("c4", 40.64), ("c5", 122.6), ("c6", 14.51), ("d1", 0.5205)] {
        assert!((x(n) - want).abs() <= 1e-4 * want.abs().max(1.0), "{n}: {} ≠ {want}", res(n));
    }
    assert_eq!((res("b1"), res("d2"), res("d3")), ("36.41 K".into(), "22.09×10⁻⁶".into(), "[0.3623, 0.5647, 0.7746]".into()));
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    for want in ["cannot be reached at Cr = 1", "same side of zero", "use more shells", "range of the Dittus–Boelter", "from 0 to 1, not 1.5",
        "subtract the temperatures first", "a plain number", "0.4 (fluid heated) or 0.3", "range of the Churchill–Chu", "NTU is 0 or more"] {
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
    assert_eq!(errs.len(), 10, "{errs:?}");
}

#[test]
fn heat_transfer_review() {
    // From the 0.2.14 review, against 50-digit arithmetic: streams that do not exchange heat with each other are refused
    // (also for one stream at a constant temperature), and a mix of temperatures and differences; crossflow at Cr 1e-17
    // is 1 − e⁻¹ = 0.63212056; Cr near 1 and tiny NTU keep their figures; ntu_shell(0) is 0; an exponent 0.1·3 is 0.3.
    let o = run(&[
        "lmtd_F(90 °C, 150 °C, 70 °C, 30 °C)", "lmtd_F(100 °C, 100 °C, 20 °C, 120 °C)", "lmtd_F(150 °C, 10 °C, 30 °C, 30 °C)", "lmtd_F(150 °C, 90 °C, 30 °C, 70 K)",
        "a = lmtd_F(30 °C, 70 °C, 150 °C, 90 °C)", "b = eff_cross(1, 1e-17)", "check abs(eff_counter(1, 0.99999999)/0.5 - 1) <= 1e-8", "d = eff_shell(1e-17, 0.5)*1e17",
        "e1 = ntu_shell(0, 0.5)", "f = nu_dittus(1e4, 0.7, 0.1*3)", "check abs(lmtd(60 K, 60.0000001 K)/(60.00000005 K) - 1) <= 1e-12",
    ]);
    let x = |n: &str| o.regions.iter().find(|r| r.name == n).and_then(|r| r.value.replace(' ', "").replace('−', "-").parse::<f64>().ok()).unwrap_or(f64::NAN);
    assert!((x("a") - 0.9105).abs() < 1e-4 && (x("b") - 0.632_120_56).abs() < 1e-4 && (x("d") - 1.0).abs() < 1e-4 && x("e1") == 0.0);
    // ε at Cr = 1 − 1e-8 differs from Cr = 1 (0.5) by about 1e-9 relative; 4 figures show 0 for both, the value must not be off by more.
    assert!(o.regions.iter().filter_map(|r| r.check.as_ref()).filter(|c| c.pass).count() == 2, "Cr near 1 and nearly equal differences");
    assert!((x("f") - 0.023 * 1e4f64.powf(0.8) * 0.7f64.powf(0.3)).abs() < 1e-2);
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    assert_eq!(errs.iter().filter(|e| e.contains("do not exchange heat with each other")).count(), 3, "{errs:?}");
    assert!(errs.iter().any(|e| e.contains("of the same kind")) && errs.len() == 4, "{errs:?}");
}

#[test]
fn electrical() {
    // Python on its own: copper 2.5 mm², 100 m, 0.68965517 Ω at 20 °C and 0.82517241 Ω at 70 °C; aluminium 240 mm², 1 km
    // at 90 °C 0.15098864 Ω; drop of 100 A over 50 m (0.727 + j0.08 mΩ/m, pf 0.85) 5.7165697 V three-phase, 16 A over
    // 30 m single-phase 7.1136 V; 400 kW from pf 0.75 to 0.95 needs 221 293.20 var; 1000 kVA at 6 % on 400 V is 9.6 mΩ;
    // (2 + 9j) mΩ at 400 V: 27 553.869 A (c 1.1), 26 301.420 A (c 1.05), peak 59 352.622 A; 10 kA for 0.1 s on k 115
    // needs 27.498067 mm²; Fortescue of 230∠0°, 200∠−110°, 210∠125° V gives 13.714973 − 5.3055316j, 212.05415 +
    // 17.677447j, 4.2308810 − 12.371916j V; a line at 1 m spacing, 10 mm radius 0.97103404 µH/m and 12.080444 pF/m;
    // 4 poles at 50 Hz 157.07963 rad/s (1500 rpm).
    let o = run(&[
        "a1 = r_cu(100 m, 2.5 mm^2, 20 °C)", "a2 = r_cu(100 m, 2.5 mm^2, 70 °C)", "a3 = r_al(1 km, 240 mm^2, 90 °C)",
        "b1 = vdrop3(100 A, 50 m, 0.727 mΩ/m, 0.08 mΩ/m, 0.85)", "b2 = vdrop1(16 A, 30 m, 7.41 mΩ/m, 0.1 mΩ/m, 1)", "b3 = q_pfc(400 kW, 0.75, 0.95)",
        "b4 = z_tr(400 V, 1000 kVA, 6 %)", "Z = (2 + 9j) mΩ", "c1 = isc3(400 V, Z)", "c2 = isc3(400 V, Z, 1.05)", "c3 = ipeak(c1, Z)", "c4 = s_min(10 kA, 0.1 s, 115)",
        "d1 = symcomp(230 V, 200 V∠-110°, 210 V∠125°)", "d2 = phases(d1[1], d1[2], d1[3])", "d3 = symcomp(230 V∠0°, 230 V∠-120°, 230 V∠120°)",
        "e1 = l_line(1 m, 10 mm)", "e2 = c_line(1 m, 10 mm)", "e3 = n_sync(50 Hz, 4)",
        "r_cu(100 m, 2.5 mm^2, 20 K)", "q_pfc(400 kW, 0.95, 0.75)", "isc3(400 V, Z, 2)", "ipeak(c1, 5 mΩ)", "n_sync(50 Hz, 3)", "vdrop3(100 A, 50 m, 1 Ω, 0 Ω, 0.85)",
        "symcomp(230 V, 200 A, 210 V)", "l_line(1 mm, 10 mm)",
    ]);
    let x = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_default();
    assert_eq!((x("a1"), x("a2"), x("a3")), ("689.7 mΩ".into(), "825.2 mΩ".into(), "151 mΩ".into()));
    assert_eq!((x("b1"), x("b2"), x("b4")), ("5.717 V".into(), "7.114 V".into(), "9.6 mΩ".into()));
    assert_eq!((x("c1"), x("c2"), x("c3"), x("c4")), ("27.55 kA".into(), "26.3 kA".into(), "59.35 kA".into(), "27.5 mm²".into()));
    assert_eq!(x("d1"), "[13.71 − 5.306j, 212.1 + 17.68j, 4.231 − 12.37j] V");
    assert_eq!((x("d2"), x("d3")), ("[230, -68.4 − 187.9j, -120.5 + 172j] V".into(), "[0, 230, 0] V".into()));
    assert_eq!((x("e1"), x("e2"), x("e3")), ("971×10⁻⁹ H/m".into(), "12.08×10⁻¹² F/m".into(), "157.1 rad/s".into()));
    let b3 = o.regions.iter().find(|r| r.name == "b3").unwrap();
    assert!(b3.result.starts_with("221.3 k"), "{}", b3.result);
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    for want in ["conductor's temperature", "the power factor wanted", "voltage factor c", "reactance X above zero", "even whole number", "needs units of",
        "same units", "larger than the radius"] {
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
    assert_eq!(errs.len(), 8, "{errs:?}");
}

#[test]
fn electrical_review() {
    // From the 0.2.15 review: phasors near the largest number do not overflow to zeros; results too large are refused;
    // negative voltages, currents and lengths are refused; pf 0 is a purely reactive load and a negative pf a leading
    // one (sin φ below zero): 100 A over 100 m of 0.1 + j0.08 mΩ/m at pf 0 drops √3·100·100·0.08e-3 = 1.3856406 V,
    // at pf −0.8 √3·100·100·(0.1e-3·0.8 − 0.08e-3·0.6) = 0.55425626 V.
    let o = run(&[
        "a = symcomp(1e308 V, 1e308 V, 1e308 V)", "isc3(1e308 V, 1e-300 Ω)", "isc3(-400 V, 1 Ω)", "ipeak(-1 kA, (1 + 1j) Ω)", "r_cu(-5 m, 2.5 mm^2, 20 °C)",
        "vdrop3(-100 A, 1 m, 1 mΩ/m, 0 mΩ/m, 0.9)", "b = vdrop3(100 A, 100 m, 0.1 mΩ/m, 0.08 mΩ/m, 0)", "c = vdrop3(100 A, 100 m, 0.1 mΩ/m, 0.08 mΩ/m, -0.8)",
        "vdrop3(100 A, 100 m, 0.1 mΩ/m, 0.08 mΩ/m, 1.2)",
    ]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_default();
    assert_eq!((res("a"), res("b"), res("c")), ("[100×10³⁰³, 0, 0] kV".into(), "1.386 V".into(), "554.3 mV".into()));
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    for want in ["too large to give", "above zero", "Ik is 0 or more", "L must be above zero", "I is 0 or more", "from −1 (leading) to 1"] {
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
    assert_eq!(errs.len(), 6, "{errs:?}");
}

#[test]
fn mechanical() {
    // Python on its own: σx 100, σy −50, τ 40 MPa give von Mises 149.33185, principal 110 and −60, Tresca 170 MPa;
    // σa 100, σm 150, Se 250, Sut 600 MPa give Goodman 1.5384615, Gerber 1.9224994, Soderberg (Sy 400) 1.2903226;
    // a column E 200 GPa, I 8.33e-7 m⁴, A 1e-3 m², Sy 250 MPa: Johnson at 2 m (slenderness 69.3 below 125.7)
    // 211.98935 kN, 247.62433 kN at 0.5 m, Euler at 5 m 65.771 kN; Lamé at 100 MPa inside, 50/100 mm: hoop 166.67 MPa at the
    // bore and 66.67 at the outside, radial −100; a press fit of 0.05 mm on 50 mm into a 100 mm hub of 207 GPa 77.625 MPa
    // (also from the two displacements); L10 of 30/5 kN at 1500 rpm 2400 h (ball), 4361.0894 h (roller); Lewis Y(25) 0.3415,
    // 2 kN on a 30 mm face, module 3 mm, 65.072393 MPa.
    let o = run(&[
        "a1 = vonmises(100 MPa, -50 MPa, 40 MPa)", "a2 = principal(100 MPa, -50 MPa, 40 MPa)", "a3 = tresca(100 MPa, -50 MPa, 40 MPa)", "a4 = tresca(100 MPa, 50 MPa, 0 MPa)",
        "b1 = goodman(100 MPa, 150 MPa, 250 MPa, 600 MPa)", "b2 = gerber(100 MPa, 150 MPa, 250 MPa, 600 MPa)", "b3 = soderberg(100 MPa, 150 MPa, 250 MPa, 400 MPa)",
        "c1 = buckling(200 GPa, 8.33e-7 m^4, 1e-3 m^2, 2 m, 1, 250 MPa)", "c2 = buckling(200 GPa, 8.33e-7 m^4, 1e-3 m^2, 0.5 m, 1, 250 MPa)", "c3 = buckling(200 GPa, 8.33e-7 m^4, 1e-3 m^2, 5 m, 1, 250 MPa)",
        "d1 = lame_hoop(100 MPa, 0 MPa, 50 mm, 100 mm, 50 mm)", "d2 = lame_hoop(100 MPa, 0 MPa, 50 mm, 100 mm, 100 mm)", "d3 = lame_radial(100 MPa, 0 MPa, 50 mm, 100 mm, 50 mm)",
        "e1 = press_fit(0.05 mm, 50 mm, 0 mm, 100 mm, 207 GPa)", "e2 = l10_ball(30 kN, 5 kN, 1500 rpm)", "e3 = l10_roller(30 kN, 5 kN, 1500 rpm)",
        "f1 = lewis_Y(25)", "f2 = lewis(2 kN, 30 mm, 3 mm, 25)", "f3 = vonmises([100, 200] MPa, 0 MPa, 0 MPa)",
        "goodman(100 MPa, -10 MPa, 250 MPa, 600 MPa)", "lame_hoop(100 MPa, 0 MPa, 50 mm, 100 mm, 120 mm)", "press_fit(0.05 mm, 50 mm, 60 mm, 100 mm, 207 GPa)",
        "lewis_Y(8)", "vonmises(100 MPa, 1 m, 0 MPa)", "principal([1, 2] MPa, 0 MPa, 0 MPa)", "buckling(200 GPa, 8.33e-7 m^4, 1e-3 m^2, 0 m, 1, 250 MPa)", "l10_ball(30 kN, 5 kN, 0 rpm)",
    ]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_default();
    assert_eq!((res("a1"), res("a2"), res("a3"), res("a4")), ("149.3 MPa".into(), "[110, -60] MPa".into(), "170 MPa".into(), "100 MPa".into()));
    assert_eq!((res("b1"), res("b2"), res("b3")), ("1.538".into(), "1.922".into(), "1.29".into()));
    assert_eq!((res("c1"), res("c2"), res("c3")), ("212 kN".into(), "247.6 kN".into(), "65.77 kN".into()));
    assert_eq!((res("d1"), res("d2"), res("d3")), ("166.7 MPa".into(), "66.67 MPa".into(), "-100 MPa".into()));
    assert_eq!((res("e1"), res("e2"), res("e3")), ("77.62 MPa".into(), "2400 h".into(), "4361 h".into()));
    assert_eq!((res("f1"), res("f2"), res("f3")), ("0.3415".into(), "65.07 MPa".into(), "[100, 200] MPa".into()));
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    for want in ["σm is compressive", "between the bore a and the outside b", "0 ≤ d_i < d < d_o", "whole number of teeth", "needs units of", "give it single values", "L must be above zero", "speed n must be above zero"] {
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
    assert_eq!(errs.len(), 8, "{errs:?}");
}

#[test]
fn mechanical_review() {
    // From the 0.2.16 review: Gerber with a mean stress of round-off is Se/σa (2), not 0; von Mises of 1e300 MPa fits
    // (1e306 Pa); a fractional number of teeth is refused; beyond 400 teeth the form factor runs towards the rack's 0.485.
    let o = run(&["a = gerber(100 MPa, 1 Pa, 200 MPa, 600 MPa)", "b = gerber(0 MPa, 150 MPa, 250 MPa, 600 MPa)", "c = vonmises(1e300 MPa, 0 MPa, 0 MPa)",
        "d = lewis_Y(800)", "lewis_Y(12.5)"]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_default();
    assert_eq!((res("a"), res("b"), res("c"), res("d")), ("2".into(), "4".into(), "1×10²⁹⁷ GPa".into(), "0.4825".into()));
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    assert!(errs.len() == 1 && errs[0].contains("whole number of teeth"), "{errs:?}");
}

#[test]
fn hvac() {
    // Python on its own (ASHRAE's relations, iapws saturation): p_ws 2339.2148 Pa at 20 °C, 259.87381 Pa over ice at −10 °C;
    // 32 °C, 50 %: W 0.014957697, dew point 20.276791 °C, wet bulb 23.655997 °C, h 70 491.483 J/kg, v 0.88524465 m³/kg,
    // ρ 1.1465279 kg/m³; −5 °C, 80 %: W 0.0019790249, wet bulb −5.8840891 °C, frost point −7.5849412 °C (CoolProp, with
    // its enhancement factor: −5.887 and −7.585); at 85 kPa W 0.017913196; a 600 × 300 mm duct is 457.01 mm round.
    let o = run(&[
        "a1 = psy_pws(20 °C)", "a2 = psy_pws(-10 °C)", "W = psy_w(32 °C, 50 %)", "b1 = psy_rh(32 °C, W)", "b2 = psy_dew(W)", "b3 = psy_wb(32 °C, W)",
        "b4 = psy_h(32 °C, W)", "b5 = psy_v(32 °C, W)", "b6 = psy_rho(32 °C, W)", "b7 = psy_t(b4, W)",
        "W2 = psy_w(-5 °C, 80 %)", "c1 = psy_wb(-5 °C, W2)", "c2 = psy_dew(W2)", "c3 = psy_w(32 °C, 50 %, 85 kPa)", "c4 = deq_rect(600 mm, 300 mm)",
        "psy_w(32 °C, 1.5)", "psy_wb(20 °C, 0.05)", "psy_dew(0)", "psy_w(150 °C, 100 %)", "psy_h(20 K, 0.01)", "psy_w(300 °C, 0.5)", "deq_rect(0 mm, 300 mm)", "psy_w(20 °C, 0.5, 10 Pa)",
    ]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_default();
    assert_eq!((res("a1"), res("a2"), res("W")), ("2.339 kPa".into(), "259.9 Pa".into(), "0.01496".into()));
    assert_eq!((res("b1"), res("b2"), res("b3"), res("b4")), ("0.5".into(), "20.28 °C".into(), "23.66 °C".into(), "70.49 kJ/kg".into()));
    assert_eq!((res("b5"), res("b6"), res("b7")), ("0.8852 m³/kg".into(), "1.147 kg/m³".into(), "32 °C".into()));
    assert_eq!((res("W2"), res("c1"), res("c2"), res("c3"), res("c4")), ("0.001979".into(), "-5.884 °C".into(), "-7.585 °C".into(), "0.01791".into(), "457 mm".into()));
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    for want in ["RH is from 0 to 1", "above saturation", "has no dew point", "reaches the total pressure", "air's temperature", "−100 °C to 200 °C", "sides a and b", "1 kPa to 100 bar"] {
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
    assert_eq!(errs.len(), 8, "{errs:?}");
}

#[test]
fn hvac_review() {
    // From the 0.2.17 review, against the same relations in Python (and CoolProp): air at 150 °C, W 0.01 has a wet bulb of
    // 42.342 °C (CoolProp 42.346); near 0 °C the ice root is taken first: at 5 °C, W 0.0018 → −0.2866 °C, 0.0019 → −0.1355 °C
    // (CoolProp −0.314 and −0.163), 0.0021 (above the ice branch) → 0.5047 °C on water (CoolProp 0.482); RH above
    // saturation is refused; W far above 10 (near boiling) is accepted.
    let o = run(&["a = psy_wb(150 °C, 0.01)", "b = psy_wb(5 °C, 0.0018)", "c = psy_wb(5 °C, 0.0019)", "d = psy_wb(5 °C, 0.0021)",
        "e1 = psy_h(99 °C, psy_w(99 °C, 1))", "psy_rh(20 °C, 0.05)"]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_default();
    assert_eq!((res("a"), res("b"), res("c"), res("d")), ("42.34 °C".into(), "-0.2866 °C".into(), "-0.1355 °C".into(), "0.5047 °C".into()));
    assert_eq!(res("e1"), "47\u{2009}150 kJ/kg");
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    assert!(errs.len() == 1 && errs[0].contains("above saturation"), "{errs:?}");
}

#[test]
fn calculus() {
    // scipy.integrate.quad: ∫ e^(−x²) over −10 … 10 = √π = 1.7724539; ∫ 1/√x over 0 … 1 = 2; ∫ (1000 + 0.2(T − 300 K)) dT
    // from 20 °C to 80 °C = 60 277.8 J/kg. Derivatives: d(x³)/dx at 2 = 12, d²(sin x)/dx² at 1 = −sin 1 = −0.84147098,
    // d³(x⁴) and d⁴(x⁴) at 1 = 24, d(g t²/2)/dt at 3 s = 29.43 m/s. Roots of x³ − 6x² + 11x − 6 are 1, 2, 3; of x² + 1, ±j.
    let o = run(&[
        "a1 = integral(x^2, x, 0, 3)", "a2 = integral(exp(-x^2), x, -10, 10)", "a3 = integral(1/sqrt(x), x, 0, 1)",
        "c_p(T) = 1000 J/(kg*K) + 0.2 J/(kg*K^2)*(T - 300 K)", "a4 = integral(c_p(T), T, 20 °C, 80 °C)", "a5 = integral(x, x, 3, 0)",
        "x = 7 m", "a6 = integral(x^2, x, 0, 1)", "a7 = x",
        "b1 = derivative(x^3, x, 2)", "b2 = derivative(sin(x), x, 1, 2)", "b3 = derivative(x^4, x, 1, 3)", "b4 = derivative(x^4, x, 1, 4)", "b5 = derivative(t^2*9.81 m/s^2/2, t, 3 s)",
        "c1 = polyroots([-6, 11, -6, 1])", "c2 = polyroots([1, 0, 1])",
        "integral(x^2, x, 0 m, 3 s)", "integral([x, x], x, 0, 1)", "derivative(x, x, 1, 5)", "integral(x, 3, 0, 1)", "polyroots([3])", "integral(1/(x - 0.5)^2, x, 0, 1)",
    ]);
    let res = |n: &str| o.regions.iter().find(|r| r.name == n).map(|r| r.result.clone()).unwrap_or_default();
    assert_eq!((res("a1"), res("a2"), res("a3"), res("a4"), res("a5")), ("9".into(), "1.772".into(), "2".into(), "60.28 kJ/kg".into(), "-4.5".into()));
    assert_eq!((res("a6"), res("a7")), ("0.3333".into(), "7 m".into()), "the variable is the line's own; x keeps its value");
    assert_eq!((res("b1"), res("b2"), res("b3"), res("b4"), res("b5")), ("12".into(), "-0.8415".into(), "24".into(), "24".into(), "29.43 m/s".into()));
    assert_eq!((res("c1"), res("c2")), ("[1, 2, 3]".into(), "[1j, -1j]".into()));
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    for want in ["same units", "one value at each point", "order is 1, 2, 3 or 4", "variable's name", "needs a power of x", "at x = 0.5, division by zero"] {
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
    assert_eq!(errs.len(), 6, "{errs:?}");
    // Drawn as written by hand.
    assert!(o.regions[0].latex.contains("\\int_{0}^{3}") && o.regions[10].latex.contains("\\frac{\\mathrm{d}^{2}}{\\mathrm{d}x^{2}}"), "{}", o.regions[10].latex);
}

#[test]
fn units_and_names_that_clash() {
    // A name of the sheet's that is also a unit's symbol reads as the name after a number, and the line says so; units
    // in brackets are units.
    let o = run(&["m = 2 kg", "a = 998 kg/m^3", "b = 998 (kg/m^3)", "L = 3 m", "c = 2 N*L", "d = 2 (N*L)", "e2 = 5 kg/s"]);
    let r = |n: &str| o.regions.iter().find(|r| r.name == n).unwrap();
    assert!(r("a").warn.contains("m is read as your name m") && r("a").result == "124.8 1/kg²", "{:?}", r("a").warn);
    assert!(r("b").warn.is_empty() && r("b").result == "998 kg/m³", "{} {}", r("b").result, r("b").warn);
    assert!(r("c").warn.contains("L is read as your name L") && r("c").result == "6 N·m");
    assert!(r("d").warn.is_empty() && r("d").result == "2 N·L", "{}", r("d").result);
    assert!(r("e2").warn.is_empty());
}

#[test]
fn calculus_review() {
    // From the 0.2.18 review: derivatives at a large point, of a fast function and of water at 20 °C (a step of 1 K, not
    // 29 K); integrals that come out near zero (a whole period, nested); a sum as the integrand drawn in brackets; the
    // clash warned through 2*998 kg/m^3 and −998 kg/m^3 and for a bracket that reads a name as a unit; not for a
    // function's own parameter, nor for a product typed with spaces. Exact: cos(100) = 0.86231887, sin(50) = −0.26237485,
    // 1000·cos(1000) = 562.37964.
    let o = run(&[
        "a1 = derivative(sin(x), x, 100)", "a2 = derivative(sin(x), x, 50, 4)", "a3 = derivative(sin(1000*x), x, 1)", "a4 = derivative(water_h(T, 1 bar), T, 20 °C)",
        "b1 = integral(sin(y + 0.24), y, 0, 2*pi)", "b2 = integral(integral(sin(y)*exp(x), y, 0, 2*pi), x, 0, 1)", "b3 = integral(x - 0.5, x, 0, 1)",
        "m = 3 kg", "c1 = 2*998 kg/m^3", "c2 = -998 kg/m^3", "c3 = 1.5 (m*s)", "f(m) = 2 kg*m", "c4 = 2 N * m",
    ]);
    let r = |n: &str| o.regions.iter().find(|r| r.name == n).unwrap();
    assert_eq!((r("a1").result.as_str(), r("a2").result.as_str(), r("a3").result.as_str()), ("0.8623", "-0.2624", "562.4"));
    assert!(r("a4").result.starts_with("4.18") && r("a4").error.is_none(), "{} {:?}", r("a4").result, r("a4").error);
    assert_eq!((r("b1").result.as_str(), r("b2").result.as_str(), r("b3").result.as_str()), ("0", "0", "0"));
    assert!(r("b3").latex.contains("\\left(x - 0.5\\right)"), "{}", r("b3").latex);
    assert!(r("c1").warn.contains("m is read as your name m") && r("c2").warn.contains("m is read as your name m"));
    assert!(r("c3").warn.contains("read as the unit m"), "{}", r("c3").warn);
    assert!(r("f").warn.is_empty() && r("c4").warn.is_empty(), "{} | {}", r("f").warn, r("c4").warn);
}

#[test]
fn word_export() {
    // The parts of a .docx, read back from our own zip: names, sizes and CRC-32 as stored.
    fn parts(z: &[u8]) -> Vec<(String, Vec<u8>)> {
        let e = (0..z.len() - 21).rev().find(|&i| z[i..i + 4] == [0x50, 0x4b, 0x05, 0x06]).expect("end of the central directory");
        let n = u16::from_le_bytes([z[e + 10], z[e + 11]]) as usize;
        let mut at = u32::from_le_bytes(z[e + 16..e + 20].try_into().unwrap()) as usize;
        let crc_table: Vec<u32> = (0..256u32).map(|n| (0..8).fold(n, |c, _| if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 })).collect();
        (0..n).map(|_| {
            assert_eq!(z[at..at + 4], [0x50, 0x4b, 0x01, 0x02]);
            let (crc, size) = (u32::from_le_bytes(z[at + 16..at + 20].try_into().unwrap()), u32::from_le_bytes(z[at + 24..at + 28].try_into().unwrap()) as usize);
            let nl = u16::from_le_bytes([z[at + 28], z[at + 29]]) as usize;
            let off = u32::from_le_bytes(z[at + 42..at + 46].try_into().unwrap()) as usize;
            let name = String::from_utf8(z[at + 46..at + 46 + nl].to_vec()).unwrap();
            assert_eq!(z[off..off + 4], [0x50, 0x4b, 0x03, 0x04]);
            let data = z[off + 30 + nl..off + 30 + nl + size].to_vec();
            assert_eq!(!data.iter().fold(!0u32, |c, x| crc_table[((c ^ *x as u32) & 0xFF) as usize] ^ (c >> 8)), crc, "{name}");
            at += 46 + nl;
            (name, data)
        }).collect()
    }
    let mut s = crate::packs::sheet("rankine").unwrap();
    s.regions.iter_mut().find(|r| r.text.contains("turbine inlet temperature")).unwrap().hide = true; // T_1 = 400 °C, left out of the export
    let o = eval::run(&s);
    let z = crate::docx::document(&s, &o, &Default::default());
    let p = parts(&z);
    let names: Vec<&str> = p.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(names, ["[Content_Types].xml", "_rels/.rels", "word/document.xml", "word/_rels/document.xml.rels", "word/styles.xml"]);
    let doc = String::from_utf8(p[2].1.clone()).unwrap();
    assert!(doc.contains("<m:oMath>") && doc.contains("PASS") && doc.contains(">3214 kJ/kg<") && doc.contains(">water<"), "equations, results and checks");
    assert!(!doc.contains("turbine inlet temperature"), "a region hidden in print is left out");
    assert_eq!(doc.matches("<w:p>").count() + doc.matches("<w:p/>").count(), doc.matches("</w:p>").count() + doc.matches("<w:p/>").count(), "paragraphs close");
    // Every pack exports, with pictures from picture regions where there are some.
    for c in crate::packs::cards() {
        let s = crate::packs::sheet(c.id).unwrap();
        let z = crate::docx::document(&s, &eval::run(&s), &Default::default());
        assert!(parts(&z).len() >= 5, "{}", c.id);
    }
    // A region hidden or folded is kept in the file; hidden is false by default and not written.
    let mut d = crate::sheet::Doc::new(crate::sheet::Sheet::new("x"));
    d.apply(crate::sheet::Op::Insert { at: 0, kind: Kind::Math, text: "a = 1".into(), data: Default::default() }).unwrap();
    let id = d.s.regions[0].id;
    assert!(!d.s.json().contains("\"hide\""));
    d.apply(crate::sheet::Op::Set { id, field: "hide".into(), value: serde_json::json!(true) }).unwrap();
    assert!(d.s.regions[0].hide && d.s.json().contains("\"hide\": true"));
    assert!(d.apply(crate::sheet::Op::Set { id, field: "fold".into(), value: serde_json::json!("yes") }).is_err());
    // Only a heading folds; a heading made plain text again is unfolded.
    assert!(d.apply(crate::sheet::Op::Set { id, field: "fold".into(), value: serde_json::json!(true) }).is_err() && !d.s.regions[0].fold);
    d.apply(crate::sheet::Op::Insert { at: 1, kind: Kind::Text, text: "Loads".into(), data: Default::default() }).unwrap();
    let h = d.s.regions[1].id;
    d.apply(crate::sheet::Op::Set { id: h, field: "style".into(), value: serde_json::json!("heading") }).unwrap();
    d.apply(crate::sheet::Op::Set { id: h, field: "fold".into(), value: serde_json::json!(true) }).unwrap();
    d.apply(crate::sheet::Op::Set { id: h, field: "style".into(), value: serde_json::json!("") }).unwrap();
    assert!(!d.s.regions[1].fold);

    // The review's cases: control characters, the sheet's own units, a material, an empty table, a table error,
    // references at the end, the summary of checks, A3 with the sheet's margins, a picture's width, the title's
    // client and the sheet name standing in for an empty title.
    let mut s = crate::sheet::Sheet::new("Tank sizing");
    s.page.paper = "A3".into();
    s.page.margins = [20.0, 10.0, 20.0, 25.0];
    s.title.client = "Harbour Board".into();
    s.ui = serde_json::json!({ "print": { "summary": true } });
    let png = |w: u32, h: u32| { let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec(); b.extend(w.to_be_bytes()); b.extend(h.to_be_bytes()); b.extend([8, 6, 0, 0, 0]); b };
    let rows: Vec<(Kind, &str, &str, serde_json::Value)> = vec![
        (Kind::Text, "Ref: tank code, part 4", "ref", serde_json::Value::Null),
        (Kind::Text, "bell\u{7}here", "", serde_json::Value::Null),
        (Kind::Math, "unit bbl = 158.987 L", "", serde_json::Value::Null),
        (Kind::Math, "v = 3 bbl", "input", serde_json::Value::Null),
        (Kind::Check, "check v <= 1 m^3", "", serde_json::Value::Null),
        (Kind::Material, "", "", serde_json::json!({ "id": "ss-304", "name": "steel" })),
        (Kind::Table, "", "", serde_json::json!({ "cols": [], "rows": [] })),
        (Kind::Table, "", "", serde_json::json!({ "cols": [{ "name": "q", "unit": "", "formula": "nosuch * 2" }], "rows": [[""]] })),
        (Kind::Image, "Tank", "", serde_json::json!({ "width": 50 })),
    ];
    for (k, (kind, text, style, data)) in rows.into_iter().enumerate() {
        s.regions.push(Region { id: k as u32 + 1, kind, text: text.into(), style: style.into(), data, ..Default::default() });
    }
    s.next_id = 10;
    let o = eval::run(&s);
    let pics: std::collections::HashMap<u32, crate::docx::Picture> = [(9, crate::docx::picture(png(400, 100)).unwrap())].into();
    let z = crate::docx::document(&s, &o, &pics);
    assert_eq!(u32::from_le_bytes(z[10..14].try_into().unwrap()), 0x0021_0000, "a valid zip date");
    let p = parts(&z);
    let doc = String::from_utf8(p[2].1.clone()).unwrap();
    assert!(!doc.contains('\u{7}') && doc.contains("bellhere"), "control characters are left out");
    assert!(doc.contains("\u{2009}bbl</m:t>") && !doc.contains("Unknown unit"), "the sheet's own units read again");
    assert!(doc.contains("<w:pStyle w:val=\"Input\"/>"), "inputs shaded");
    assert!(doc.contains(">Summary of checks<") && doc.contains(&o.summary.text), "the summary of checks, as the engine words it: {}", o.summary.text);
    assert!(doc.contains(">Property<") && doc.contains("304"), "the material's datasheet");
    assert!(!doc.contains("<w:tr></w:tr>") && !doc.contains("<w:tr><w:trPr><w:tblHeader/></w:trPr></w:tr>"), "no empty rows");
    assert!(doc.contains("⚠"), "the table's error");
    let (refs, end) = (doc.find("tank code").unwrap(), doc.find(">References<").unwrap());
    assert!(end < refs && refs > doc.find("Property").unwrap(), "references at the end");
    assert!(doc.contains("w:w=\"16838\" w:h=\"23811\"") && doc.contains("w:top=\"1133\"") && doc.contains("w:left=\"1417\""), "A3 and the sheet's margins");
    assert!(doc.contains(">Harbour Board<") && doc.contains(">Tank sizing<"), "the client, and the sheet's name for an empty title");
    // The picture: half the text width (A3 297 mm less 35 mm of margins), in proportion.
    let w = (16838 - 566 - 1417) as u64 * 635 / 2;
    assert!(doc.contains(&format!("cx=\"{w}\" cy=\"{}\"", w / 4)), "picture size");
    assert!(p.iter().any(|x| x.0 == "word/media/image1.png"));
    assert!(crate::units::custom_list().is_empty(), "the sheet's units do not stay behind");
    assert!(crate::docx::picture(b"GIF89a....".to_vec()).is_none() && crate::docx::picture_from_data_url("data:image/png;base64,/9j/4AAQ").is_none());
}

#[test]
fn optimisation() {
    // Exact or from scipy.optimize: a tank of 1 m³ with the least surface has r = (1/(2π))^(1/3) = 0.54192607 m and
    // h = 2r; Rosenbrock's valley from (−1.2, 1) ends at (1, 1); the least x + y on the unit circle is at −1/√2 each;
    // problem 71 of Hock and Schittkowski is 17.014017 at (1, 4.7429997, 3.8211499, 1.3794083) (SLSQP); a box of 6 m²
    // of surface holds most as a cube of 1 m. Over a range: (1 − cos k)/k is greatest at k = 2.3311224 (0.72461135),
    // x ln x least at 1/e, and x least at the range's end, with a warning.
    let s = sheet(&[
        "minimize 2*pi*r^2 + 2*pi*r*h for r = 0.5 m, h = 1 m with pi*r^2*h = 1 m^3",
        "minimize (1 - a)^2 + 100*(b - a^2)^2 for a = -1.2, b = 1",
        "minimize x + y for x = 1 m, y = 0.5 m with x^2 + y^2 = 1 m^2",
        "minimize p*s*(p + q + u) + u for p = 1, q = 5, u = 5, s = 1 with p*q*u*s >= 25, p^2 + q^2 + u^2 + s^2 = 40, p >= 1, q >= 1, u >= 1, s >= 1, p <= 5, q <= 5, u <= 5, s <= 5",
        "maximize c_x*c_y*c_z for c_x = 2 m, c_y = 1 m, c_z = 0.5 m with 2*c_x*c_y + 2*c_y*c_z + 2*c_x*c_z = 6 m^2",
        "maximize (1 - cos(k))/k for k in 0.1 .. 10",
        "minimize w*ln(w) for w in 0.1 .. 2",
        "minimize z for z in 1 m .. 3 m",
        "minimize y_1^2 + y_2 for y_1 = 1 m, y_2 = 1 m^2 with y_2 >= 0 m^2", "check y_2 >= 0 m^2",
        "minimize (n - 1 m)^2 + (o - 10 um)^2 for n = 3 m, o = 2 m with o >= 0 m",
        "minimize g_1 for g_1 = 1", "minimize g_2 for g_2 = 1 with g_2^2 = -1", "minimize g_3 + 1 m for g_3 = 1 s", "minimize [g_4, 1] for g_4 in 0 .. 1",
        "minimize g_5 for g_5 in 0 .. 1 with g_5 > 0", "minimize for g_6 = 1", "minimize g_7 for g_7 = 1, g_7 = 2", "minimize sqrt(g_8 - 9) for g_8 in 0 .. 5",
    ]);
    let (o, e) = eval::run_env(&s, &eval::Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
    let v = |n: &str| e.vars.get(n).unwrap_or_else(|| panic!("{n}")).x();
    let r0 = (1.0 / (2.0 * std::f64::consts::PI)).cbrt();
    assert!(close(v("r"), r0, 1e-8) && close(v("h"), 2.0 * r0, 1e-8), "{} {}", v("r"), v("h"));
    assert!(close(v("a"), 1.0, 1e-7) && close(v("b"), 1.0, 1e-7));
    assert!(close(v("x"), -(0.5f64).sqrt(), 1e-8) && close(v("y"), -(0.5f64).sqrt(), 1e-8));
    assert!(close(v("p"), 1.0, 1e-8) && close(v("q"), 4.742_999_67, 1e-7) && close(v("u"), 3.821_149_94, 1e-7) && close(v("s"), 1.379_408_3, 1e-7));
    assert!(close(v("c_x"), 1.0, 1e-8) && close(v("c_y"), 1.0, 1e-8) && close(v("c_z"), 1.0, 1e-8));
    assert!(close(v("k"), 2.331_122_370_414_423, 1e-8) && close(v("w"), (-1.0f64).exp(), 1e-8) && v("z") == 1.0);
    // A bound at zero is met exactly, so its check passes; a value just inside a bound is kept.
    assert!(v("y_2") == 0.0 && o.regions[9].check.as_ref().unwrap().pass && close(v("o"), 1e-5, 1e-6), "{} {}", v("y_2"), v("o"));
    let res = |i: usize| o.regions[i].result.clone();
    assert_eq!((res(0).as_str(), res(5).as_str()), ("r = 541.9 mm, h = 1.084 m; min = 5.536 m²", "k = 2.331; max = 0.7246"));
    assert!(res(3).ends_with("min = 17.01, limited by p*q*u*s >= 25 and p >= 1"), "{}", res(3));
    assert!(o.regions[7].warn.contains("end of the range") && o.regions[0].warn.is_empty());
    let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
    for want in ["no least value", "cannot all be met", "Cannot add a time and a length", "one value, not a vector", "need a starting guess", "Write what to make least", "given twice", "sqrt of a negative"] {
        assert!(errs.iter().any(|e| e.contains(want)), "{want}: {errs:?}");
    }
    assert_eq!(errs.len(), 8, "{errs:?}");
    // From the 0.2.19 review: objectives that grow faster than the penalty (x·y·z, b·h², an area with a volume),
    // constraints with both sides zero at the guesses, strict inequalities, checks of equalities, guesses of zero,
    // poles, and values without a least one. References: SLSQP or exact.
    let o2 = run(&[
        "maximize x*y*z for x = 1 m, y = 1 m, z = 1 m with x + 2*y + 2*z <= 72 m, x >= 0 m, y >= 0 m, z >= 0 m",
        "maximize b*h^2/6 for b = 100 mm, h = 100 mm with b*h <= 0.01 m^2, b >= 50 mm, h <= 400 mm",
        "minimize 2*pi*r^2 + 2*pi*r*h for r = 10 cm, h = 10 cm with pi*r^2*h >= 330 mL, r >= 1 mm, h >= 1 mm",
        "minimize (x - 5 nm)^2/(1 nm^2) + (y - 3 nm)^2/(1 nm^2) for x = 1 nm, y = 1 nm with x - y <= 0 m", "check x - y <= 0 m",
        "minimize (T - 50 °C)^2/(1 K^2) for T = 20 °C with T - 30 °C <= 0 K", "check T - 30 °C <= 0 K",
        "minimize (w + 5)^2 for w = 1 with w > 0", "check w > 0",
        "minimize v^2 + q^2 for v = 3, q = 4 with v - q = 1", "check v - q == 1",
        "minimize (s - 300 MPa)^2/(1 MPa^2) for s = 0 Pa",
        "minimize k^2 + n^2 for k = 0, n = 0 with k + n >= 1e-6",
        "minimize 1/(a - 1) for a in 0 .. 2", "minimize -c^2 for c = 1", "minimize d^2 for d in 0 .. 5",
        "minimize f for e = 1, f = 1 with e^2 + f^2 <= 1, (e - 2)^2 + f^2 <= 1",
    ]);
    let rs: Vec<String> = o2.regions.iter().map(|r| r.error.as_ref().map(|e| format!("ERR {}", e.msg)).unwrap_or(r.result.clone())).collect();
    assert_eq!(rs[0], "x = 24 m, y = 12 m, z = 12 m; max = 3456 m³, limited by x + 2*y + 2*z <= 72 m");
    assert_eq!(rs[1], "b = 50 mm, h = 200 mm; max = 333\u{2009}300 mm³, limited by b*h <= 0.01 m^2 and b >= 50 mm");
    assert_eq!(rs[2], "r = 37.45 mm, h = 74.9 mm; min = 26\u{2009}440 mm², limited by pi*r^2*h >= 330 mL");
    assert!(rs[3].starts_with("x = 4×10⁻⁶ mm, y = 4×10⁻⁶ mm; min = 2, limited by x - y <= 0 m"), "{}", rs[3]);
    assert!(rs[5].ends_with("limited by T - 30 °C <= 0 K") && rs[7].ends_with("limited by w > 0") && rs[9].starts_with("v = 0.5, q = -0.5"), "{rs:?}");
    for i in [4, 6, 8, 10] { assert!(o2.regions[i].check.as_ref().unwrap().pass, "{}", rs[i]); }
    assert!(rs[11].starts_with("s = 300 MPa") && rs[12].starts_with("k = 500×10⁻⁹, n = 500×10⁻⁹"), "{} {}", rs[11], rs[12]);
    assert!(rs[13].contains("falls without limit near a = 1") && rs[14].contains("no least value") && rs[15].starts_with("d = 0;") && o2.regions[15].warn.contains("end"), "{rs:?}");
    assert!(rs[16].contains("does not settle"), "{}", rs[16]);
    // The variables are defined for the lines below; drawn as min over the variables.
    assert!(o.regions[0].latex.starts_with("\\min_{r, h}") && o.regions[5].latex.starts_with("\\max_{k \\in"), "{}", o.regions[5].latex);
}

/// Error messages say what is wrong and what to write instead (0.2.22, step 6; the probe is `examples/errs.rs`).
#[test]
fn error_messages_say_what_to_do() {
    for (lines, want) in [
        (&["x = 1.2.3"][..], "more than one decimal point"),
        (&["y = Sin(1)"][..], "did you mean sin?"),
        (&["y = linterp(1, [1, 2], [3, 4])"][..], "did you mean interp?"),
        (&["y = PI"][..], "did you mean pi?"),
        (&["x_1 = 2", "y = x1"][..], "did you mean x_1?"),
        (&["y = root(x^2 - 2, x)"][..], "root is not a function"),
        (&["y = 3 kw"][..], "did you mean kW?"),
        (&["y = 3 metres"][..], "did you mean m?"),
        (&["y = 2 inches"][..], "did you mean in?"),
        (&["y = 3 barg", "z = y/(1 bar)"][..], "to_abs(p, p_atm)"),
        (&["y = 3 kpag"][..], "did you mean kPag?"),
        (&["v = [-1, 4]", "w = [0.5, 2, 3]", "y = v^w"][..], "different lengths"),
        (&["y = 3 m m"][..], "Join units with * or /"),
        (&["y = 3 m in mm"][..], "unit menu"),
        (&["y = 5 m -> ft"][..], "unit menu"),
        (&["x + 1 = 4"][..], "use solve"),
        (&["h(1) = 2"][..], "brackets hold names"),
        (&["g(x, x) = x"][..], "x is given twice"),
        (&["x = 3 m", "check x = 3 m"][..], "check x == 3 m"),
        (&["solve x^2 = 4 for x from 0 to 3"][..], "for x in 0 .. 10"),
        (&["y = 3 > 1 and 2 > 1"][..], "multiply tests"),
        (&["y = (-8)^(1/3)"][..], "cbrt"),
        (&["solve x^2 = 4 m^2 for x in 0 .. 5"][..], "x in 0 m .. 5 m"),
        (&["solve x + y = 3 m, x - y = 1 m for x = 0, y = 0 m"][..], "x = 1 m"),
        (&["ode x' = -x for t in 0 s .. 1 s from x = 1"][..], "-x/(1 s)"),
        (&["v = [1, 2]", "y = v[3]"][..], "v has 2 rows"),
        (&["L = 3 m", "y = L^0.5"][..], "divide by a unit first"),
    ] {
        let e = error(lines);
        assert!(e.contains(want), "{lines:?}: {e}");
    }
    let o = run(&["y = f(2)", "f(x) = x"]);
    assert!(o.regions[0].error.as_ref().unwrap().msg.contains("f is defined further down"));
    // Close names are only offered when they are close: a short unknown name keeps the plain message.
    assert_eq!(error(&["y = zq"]), "zq is not defined. Define it above this line, such as zq = 1.");
    assert_eq!(result(&["a = 2", "b = 1", "y = (a > 1)*(b < 2)"]), "1");
}

#[test]
fn numeric_tools_on_the_sheet() {
    // Splines with units: a pump curve's head between its points (reference values from SciPy's natural CubicSpline
    // and PchipInterpolator: 53.475, 53.3775, 50.44 m); a straight line stays straight.
    let pts = ["Q = [0, 50, 100, 150] m^3/h", "H = [60, 57, 48, 32] m"];
    for (line, want) in [("spline(75 m^3/h, Q, H)", "53.48 m"), ("pchip(75 m^3/h, Q, H)", "53.38 m"), ("spline(25 L/s, Q, H)", "50.44 m")] {
        assert_eq!(result(&[pts[0], pts[1], line]), want, "{line}");
    }
    assert_eq!(result(&["xs = [0, 1, 2, 3] s", "spline([0.5, 4] s, xs, 2*xs)"]), "[1, 8] s");
    // 2-D: efficiency over flow and speed, bilinear between the grid's points; pairs of values give a vector.
    let g = ["Qs = [0, 100] m^3/h", "ns = [1000, 2000] rpm", "E = [[0.5, 0.7], [0.6, 0.8]]"];
    assert_eq!(result(&[g[0], g[1], g[2], "interp2(50 m^3/h, 1500 rpm, Qs, ns, E)"]), "0.65");
    assert_eq!(result(&[g[0], g[1], g[2], "interp2([0, 100] m^3/h, [1000, 2000] rpm, Qs, ns, E)"]), "[0.5, 0.8]");
    // Eigenvalues: two masses on three springs; natural frequencies from K and M, in rad/s and Hz.
    let km = ["K = [[200, -100], [-100, 200]] N/m", "M = [[1, 0], [0, 1]] kg"];
    assert_eq!(result(&[km[0], km[1], "eig(K, M)"]), "[100, 300] 1/s²");
    assert_eq!(result(&[km[0], km[1], "ω = sqrt(eig(K, M))"]), "[10, 17.32] rad/s");
    assert_eq!(result(&[km[0], km[1], "eigvecs(K, M)"]), "[[1, 1], [1, -1]]");
    assert_eq!(result(&["eig([[0, 1], [-4, -0.4]])"]), "[-0.2 − 1.99j, -0.2 + 1.99j]");
    // What it says when it cannot.
    for (lines, msg) in [
        (&[pts[0], pts[1], "spline(75 m, Q, H)"][..], "Cannot look up a length and"),
        (&["spline(1, [0, 2, 1], [1, 2, 3])"][..], "spline needs the xs in increasing order."),
        (&["eig([[1, 2, 3], [4, 5, 6]])"][..], "eig needs a square matrix."),
        (&["eigvecs([[0, -1], [1, 0]])"][..], "eigvecs: this matrix has complex eigenvalues"),
        (&["eig([[2, 0], [0, 1]], [[1, 0], [0, -1]])"][..], "eig: M is not positive definite"),
        (&[g[0], g[1], "interp2(50 m^3/h, 1500 rpm, Qs, ns, [[1, 2, 3], [4, 5, 6]])"][..], "interp2 needs Z with a row for each of the 2 ys"),
    ] { assert!(error(lines).starts_with(msg), "{lines:?}: {}", error(lines)); }
}

#[test]
fn numeric_tools_edge_cases() {
    // Huge entries (no endless balancing, no overflow); torsion K/J in rad/s; a difference among temperatures refused;
    // rpm looked up among Hz; a repeated eigenvalue with two vectors, a defective matrix refused, a badly scaled one;
    // the shape of x kept; round-off zero; conjugate pairs together.
    for (l, want) in [
        ("eig([[1, 2, 3], [1e308, 1, 1], [1e308, 1, 1]])", "[-22.36×10¹⁵³, 0, 22.36×10¹⁵³]"),
        ("eig([[1e300, 1e300], [-1e300, 1e300]])", "[1×10³⁰⁰ − 1×10³⁰⁰j, 1×10³⁰⁰ + 1×10³⁰⁰j]"),
        ("sqrt(eig([[200, -100], [-100, 200]] N*m/rad, [[1, 0], [0, 1]] kg*m^2))", "[10, 17.32] rad/s"),
        ("spline(3000 rpm, [0, 25, 50, 75] Hz, [0, 0.5, 1, 1.5])", "1"),
        ("interp2(1, 3000 rpm, [0, 2], [0, 100] Hz, [[0, 0], [1, 1]])", "0.5"),
        ("eigvecs([[2, 0, 1], [0, 2, 0], [0, 0, 3]])", "[[-0.1818, 1, 1], [1, 0.1818, 0], [0, 0, 1]]"),
        ("eigvecs([[1e6, 1, 1], [0, 1e-6, 1], [0, 0, 2e-6]])", "[[-1×10⁻⁶, -1×10⁻⁶, 1], [1, 1, 0], [0, 1×10⁻⁶, 0]]"),
        ("interp2([[0.5, 1.5], [0.2, 0.8]], 0.5, [0, 2], [0, 1], [[0, 2], [2, 4]])", "[[1.5, 2.5], [1.2, 1.8]]"),
        ("eig([[0, 0, 0, 1], [1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]])", "[-1, -1j, 1j, 1]"),
        ("eig([[1, -2, 0], [2, 1, 0], [0, 0, 1]])", "[1, 1 − 2j, 1 + 2j]"),
    ] { assert_eq!(result(&[l]), want, "{l}"); }
    assert!(error(&["spline(20 delta°C, [0, 50, 100] °C, [1, 2, 3])"]).contains("temperature difference"));
    assert!(error(&["eigvecs([[0, 1, 0], [0, 0, 1], [0, 0, 0]])"]).contains("full set"));
}

#[test]
fn statistics_on_the_sheet() {
    let d = ["x = [12.1, 11.8, 12.4, 12.0, 11.9, 12.6, 12.2] mm"];
    for (l, want) in [
        ("median(x)", "12.1 mm"), ("var(x)", "0.07952 mm²"), ("std(x)", "0.282 mm"), ("quantile(x, 0.9)", "12.48 mm"), ("quantile(x, 90 %)", "12.48 mm"),
        ("sort([3, 1, 2] kN)", "[1, 2, 3] kN"), ("corr(x, 2*x + 1 mm)", "1"),
        ("normcdf(12.5 mm, mean(x), std(x))", "0.8973"), ("norminv(0.95, 100 MPa, 5 MPa)", "108.2 MPa"), ("normpdf(0 m, 0 m, 2 m)", "0.1995 1/m"),
        ("tinv(0.975, 6)", "2.447"), ("tcdf(2, 5)", "0.949"), ("gamma(0.5)", "1.772"), ("fact(5)", "120"), ("comb(10, 3)", "120"), ("lgamma(100)", "359.1"),
        // The upper end of a 95 % confidence interval of the mean.
        ("mean(x) + tinv(0.975, len(x) - 1)*std(x)/sqrt(len(x))", "12.4 mm"),
    ] { let mut lines = d.to_vec(); lines.push(l); assert_eq!(result(&lines), *want, "{l}"); }
    // Temperatures: the spread of °C values is in K², the median stays a temperature.
    assert_eq!(result(&["T = [20, 22, 24] °C", "median(T)"]), "22 °C");
    assert_eq!(result(&["T = [20, 22, 24] °C", "var(T)"]), "4 K²");
    for (l, msg) in [("quantile([1, 2], 1.5)", "from 0 to 1"), ("normcdf(1 m, 0 s, 1 s)", "same units"), ("norminv(1.2, 0, 1)", "between 0 and 1"),
                     ("fact(2.5)", "whole number"), ("gamma(-2)", "not defined"), ("corr([1, 2], [1, 2, 3])", "same length"), ("var(3)", "at least 2")] {
        assert!(error(&[l]).contains(msg), "{l}: {}", error(&[l]));
    }
}

#[test]
fn parameter_study() {
    let s = ["rho = 998 kg/m^3", "H = 30 m", "Q = 120 m^3/h", "eta = 0.75", "P = rho*g*Q*H/eta", "check P <= 20 kW"];
    let go = |extra: &str| { let mut l = s.to_vec(); l.push(extra); run(&l) };
    let o = go("study P, P/Q for Q in 60 m^3/h .. 160 m^3/h");
    let r = o.regions.last().unwrap();
    assert!(r.error.is_none(), "{:?}", r.error);
    let t = r.table.as_ref().unwrap();
    assert_eq!(t.rows, 11);
    assert_eq!((t.cols[0].name.as_str(), t.cols[0].unit.as_str(), t.cols[0].cells[0].as_str(), t.cols[0].cells[10].as_str()), ("Q", "m³/h", "60", "160"));
    assert_eq!((t.cols[1].name.as_str(), t.cols[1].unit.as_str(), t.cols[1].cells[0].as_str(), t.cols[1].cells[2].as_str()), ("P", "kW", "6.525", "8.7"));
    assert_eq!(t.cols[2].name, "P/Q");
    // The lines above are not changed: P is still its own value, and nothing else is defined.
    assert_eq!(o.regions[4].result, "13.05 kW");
    // Given values, by a step, with the shown unit of the input.
    let t2 = go("study P for Q in [50, 100] m^3/h").regions.last().unwrap().table.clone().unwrap();
    assert_eq!((t2.rows, t2.cols[1].cells.clone()), (2, vec!["5.437".to_string(), "10.87".to_string()]));
    assert_eq!(go("study P for Q in 50 m^3/h, 75 m^3/h .. 150 m^3/h").regions.last().unwrap().table.as_ref().unwrap().rows, 5);
    // A value that fails on one row shows a dash and says why.
    let o = run(&["a = 2 m", "b = 1/(a - 1 m)", "study b for a in [3, 1, 4] m"]);
    let r = o.regions.last().unwrap();
    assert_eq!(r.table.as_ref().unwrap().cols[1].cells[1], "—");
    assert!(r.warn.starts_with("At a = 1 m"), "{}", r.warn);
    // Errors: not defined above, not an input line, wrong units, a study within a study's lines.
    for (lines, msg) in [
        (vec!["study P for Q in [1, 2] m"], "not defined above"),
        (vec!["x = 1, 2 .. 3", "y = 2*x", "study y for x in [1, 2]"], "a list or a condition"),
        (vec!["Q = 1 m", "study Q for Q in [1, 2] s"], "is in"),
    ] { assert!(error(&lines).contains(msg), "{lines:?}: {}", error(&lines)); }
    // A study below another: the first is passed over when the second works the lines out.
    let o = run(&["Q = 1 m", "A = 2*Q", "study A for Q in [1, 2] m", "B = A + 1 m", "study B for Q in [3] m"]);
    assert_eq!(o.regions.last().unwrap().table.as_ref().unwrap().cols[1].cells, vec!["7".to_string()]);
    assert!(o.regions[2].latex.contains("study"));
    // A temperature keeps its scale in the warning; a line that fails gives its own reason, not a name left undefined.
    let o = run(&["T = 20 °C", "r = 1/(T - 30 °C)", "q = 2*r", "study q for T in [20, 30] °C"]);
    let w = &o.regions.last().unwrap().warn;
    assert!(w.starts_with("At T = 30 °C") && !w.contains("not defined"), "{w}");
    // A condition shows true or false; a result that changes its unit is left out of the column and said.
    let t = run(&["Q = 1 m", "study Q < 2 m for Q in [1, 3] m"]).regions.last().unwrap().table.clone().unwrap();
    assert_eq!(t.cols[1].cells, ["true", "false"]);
    let o = run(&["n = 1", "y = (2 m)^n", "study y for n in [1, 2]"]);
    let r = o.regions.last().unwrap();
    assert_eq!((r.table.as_ref().unwrap().cols[1].cells[1].as_str(), r.warn.contains("is in")), ("—", true), "{}", r.warn);
    // study stays a name where it is one: a variable or a function.
    assert_eq!(result(&["study = 5", "y = 2*study"]), "10");
    assert_eq!(result(&["study(x) = 3*x", "z = study(2)"]), "6");
    // An export carries the study's table and warning.
    let s = sheet(&["a = 2 m", "b = 1/(a - 1 m)", "study b for a in [3, 1] m"]);
    let z = crate::docx::document(&s, &eval::run(&s), &Default::default());
    let doc = String::from_utf8_lossy(&z);
    assert!(doc.contains(">b (1/m)<") && doc.contains(">0.5<") && doc.contains("At a = 1 m"), "the study's table and warning in the export");
}

#[test]
fn contour_plots() {
    // A value over two inputs, each axis in the unit of its range, the value in its own; round levels and lines.
    let o = run(&["rho = 998 kg/m^3", "contour rho*g*Q*H/0.75 for Q in 50 m^3/h .. 150 m^3/h, H in 10 m .. 40 m"]);
    let r = o.regions.last().unwrap();
    assert!(r.error.is_none(), "{:?}", r.error);
    let c = r.contour.as_ref().unwrap();
    assert_eq!((c.xs.len(), c.ys.len(), c.z.len()), (41, 41, 41 * 41));
    assert_eq!((c.xunit.as_str(), c.yunit.as_str(), c.zunit.as_str(), c.xlabel.as_str(), c.ylabel.as_str()), ("m³/h", "m", "kW", "Q", "H"));
    assert!(close(c.xs[0], 50.0, 1e-12) && close(c.ys[40], 40.0, 1e-12));
    // ρgQH/η at 150 m³/h and 40 m: 21.75 kW.
    assert!(close(c.z[41 * 41 - 1], 998.0 * 9.80665 * 150.0 / 3600.0 * 40.0 / 0.75 / 1000.0, 1e-12));
    assert_eq!(c.levels, [2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0]);
    assert_eq!(c.lines.len(), c.levels.len());
    assert!(c.lines.iter().all(|l| !l.is_empty() && l.len() % 4 == 0));
    assert_eq!(c.caption, "Least 1.812 kW at Q = 50 m³/h, H = 10 m; greatest 21.75 kW at Q = 150 m³/h, H = 40 m.");
    // The inputs are only names for the line: a value of the same name above keeps its value.
    let o = run(&["x = 5", "contour x*y for x in 0 .. 1, y in 0 .. 1", "z = x"]);
    assert_eq!(o.regions[2].result, "5");
    // Points where the value fails are left blank and said.
    let r = run(&["contour 1/x for x in -1 .. 1, y in 0 .. 1"]).regions.last().unwrap().clone();
    assert!(r.error.is_none() && r.warn.contains("41 of the 1681 points") && r.contour.unwrap().z.iter().filter(|v| v.is_nan()).count() == 41, "{}", r.warn);
    // Errors.
    for (lines, msg) in [
        (vec!["contour x for x in 0 .. 1, x in 0 .. 1"], "two different inputs"),
        (vec!["contour x for x in 0 .. 1 m, y in 0 .. 1"], "units do not match"),
        (vec!["contour x for x in 0 .. 1"], "second input after a comma"),
        (vec!["contour x for x in 1 .. 1, y in 0 .. 1"], "two different finite values"),
        (vec!["contour x*j for x in 0 .. 1, y in 0 .. 1"], "real values"),
        (vec!["contour [x, y] for x in 0 .. 1, y in 0 .. 1"], "single value"),
        (vec!["contour q for x in 0 .. 1, y in 0 .. 1"], "not defined"),
    ] { assert!(error(&lines).contains(msg), "{lines:?}: {}", error(&lines)); }
    // contour stays a name where it is one.
    assert_eq!(result(&["contour = 5", "y = 2*contour"]), "10");
    assert_eq!(result(&["contour(x) = 3*x", "z = contour(2)"]), "6");
}

#[test]
fn gravity_unit_and_cycles() {
    // gn is standard gravity as a unit; g after a number stays the gram.
    assert!(close(val(&["a = 3 gn"]), 3.0 * 9.80665, 1e-12));
    assert_eq!(result(&["a = 3 gn", "b = 2*a"]), "58.84 m/s²");
    assert!(run(&["a = 3 gn"]).regions[0].units.contains(&"gn".to_string()));
    assert_eq!(result(&["m = 3 g"]), "3 g");
    // Shown as g (0.2.32): an acceleration typed or chosen in gn reads "g"; a study or plot in g stays in g.
    assert_eq!(result(&["a = 3 gn"]), "3 g");
    assert!(run(&["a = 3 gn"]).regions[0].latex.contains("\\mathrm{g}") && !run(&["a = 3 gn"]).regions[0].latex.contains("gn"));
    assert_eq!(units::pretty("gn"), "g");
    assert_eq!(units::pretty("m/s^2"), "m/s²");
    assert_eq!(units::pretty("gn*s"), "gn·s", "only gn on its own is shown as g");
    let t = run(&["k = 2", "a = k*9.80665 m/s^2", "study a for k in [1, 2]"]).regions[2].table.clone().unwrap();
    assert_eq!(t.cols[1].cells, ["9.807", "19.61"]);
    let mut s = sheet(&["k = 2", "a = k*9.80665 m/s^2", "study a for k in [1, 2]"]);
    s.regions[1].unit = "gn".into();
    let o = eval::run(&s);
    assert_eq!(o.regions[1].result, "2 g");
    let t = o.regions[2].table.clone().unwrap();
    assert_eq!((t.cols[1].unit.as_str(), t.cols[1].cells.clone()), ("g", vec!["1".to_string(), "2".to_string()]));
    // An angular speed over 2π is cycles a second; 2π times a frequency is back in rad/s.
    assert_eq!(result(&["w = 3 rad/s", "f = w/(2*pi)"]), "0.4775 Hz");
    assert_eq!(result(&["n = 1500 rpm", "f = n/(2*pi)"]), "25 Hz");
    assert_eq!(result(&["w = 3 rad/s", "f = w*(1/(2*pi))"]), "0.4775 Hz");
    assert_eq!(result(&["f = 50 Hz", "w = 2*pi*f"]), "314.2 rad/s");
    assert_eq!(result(&["w = 3 rad/s", "x = w/2"]), "1.5 rad/s");
    // Only one turn (2π) makes cycles: ω/π or n/(4π) stay angular speeds.
    assert_eq!(result(&["w = 3 rad/s", "x = w/pi"]), "0.9549 rad/s");
    assert!(!result(&["n = 1500 rpm", "x = n/(4*pi)"]).ends_with("Hz"));
    // A value with round-off only, or too small to divide, has no levels, and the engine returns.
    let c = run(&["contour sin(x)^2 + cos(x)^2 for x in 0 .. 3, y in 0 .. 1"]).regions[0].contour.clone().unwrap();
    assert!(c.levels.is_empty() && c.lines.is_empty());
    assert!(run(&["contour x*5e-324 for x in 0 .. 1, y in 0 .. 1"]).regions[0].contour.as_ref().unwrap().levels.is_empty());
}

#[test]
fn sliders_on_inputs() {
    use crate::{Doc, Op};
    let mut d = Doc::new(sheet(&["Q = 120 m^3/h  # design flow", "P = 1000 kg/m^3*g*Q*30 m"]));
    let (q, p) = (d.s.regions[0].id, d.s.regions[1].id);
    // On: a range from zero to twice the value; only on a line that sets a number.
    d.apply(Op::Slider { id: q, on: true }).unwrap();
    assert_eq!(d.s.regions[0].data["slider"], serde_json::json!({ "lo": 0.0, "hi": 240.0, "step": 2.5 }));
    assert!(d.apply(Op::Slider { id: p, on: true }).unwrap_err().contains("sets a number"));
    // Only a math line: a text region that reads like one takes no slider.
    let mut t = Doc::new(sheet(&["x = 5 m"]));
    let tid = t.s.regions[0].id;
    t.apply(Op::Set { id: tid, field: "kind".into(), value: "text".into() }).unwrap();
    assert!(t.apply(Op::Slider { id: tid, on: true }).is_err());
    let o = eval::run(&d.s);
    let sl = o.regions[0].slider.clone().unwrap();
    assert_eq!((sl.lo, sl.hi, sl.value, sl.unit.as_str()), (0.0, 240.0, 120.0, "m³/h"));
    // A preview works the sheet out with the value without making the edit; moving it is one step to undo.
    let pv = d.preview(Op::Slide { id: q, value: 150.4 }).unwrap();
    assert_eq!(pv.regions[0].text, "Q = 150 m^3/h  # design flow");
    assert_eq!(eval::run(&pv).regions[1].result, "12.26 kW");
    assert_eq!(d.s.regions[0].text, "Q = 120 m^3/h  # design flow");
    let steps = d.can_undo();
    d.apply(Op::Slide { id: q, value: 150.4 }).unwrap();
    assert_eq!(d.s.regions[0].text, "Q = 150 m^3/h  # design flow");
    d.undo();
    assert_eq!((d.s.regions[0].text.as_str(), d.can_undo()), ("Q = 120 m^3/h  # design flow", steps));
    // The range and step as set; a bad range is refused.
    d.apply(Op::Set { id: q, field: "data".into(), value: serde_json::json!({ "slider": { "lo": 50, "hi": 150, "step": 10 } }) }).unwrap();
    d.apply(Op::Slide { id: q, value: 97.0 }).unwrap();
    assert_eq!(d.s.regions[0].text, "Q = 100 m^3/h  # design flow");
    assert!(d.apply(Op::Set { id: q, field: "data".into(), value: serde_json::json!({ "slider": { "lo": 5, "hi": 1 } }) }).unwrap_err().contains("below its greatest"));
    assert!(d.apply(Op::Set { id: q, field: "data".into(), value: serde_json::json!({ "slider": { "lo": 0, "hi": 1, "step": 0 } }) }).unwrap_err().contains("above zero"));
    // A line that no longer sets a number keeps its slider data but says so, and cannot be slid.
    d.apply(Op::Set { id: q, field: "text".into(), value: "Q = 2*60 m^3/h".into() }).unwrap();
    let o = eval::run(&d.s);
    assert!(o.regions[0].slider.is_none() && o.regions[0].warn.contains("type a number again"));
    assert!(d.apply(Op::Slide { id: q, value: 1.0 }).is_err());
    // Off: the line keeps its number.
    d.apply(Op::Set { id: q, field: "text".into(), value: "Q = 80 m^3/h".into() }).unwrap();
    d.apply(Op::Slider { id: q, on: false }).unwrap();
    assert!(d.s.regions[0].data.get("slider").is_none() && eval::run(&d.s).regions[0].slider.is_none());
    assert_eq!(d.s.regions[0].text, "Q = 80 m^3/h");
}

#[test]
fn spreadsheet_files() {
    // A study's results and a table go out at full precision with their units, and come back as the same table.
    let o = run(&["rho = 998 kg/m^3", "H = 30 m", "Q = 120 m^3/h", "P = rho*g*Q*H/0.75", "study P for Q in [50, 100] m^3/h"]);
    let t = o.regions.last().unwrap().table.clone().unwrap();
    assert_eq!(t.cols[1].cells, ["5.437", "10.87"]);
    let p50 = 998.0 * 9.80665 * 50.0 / 3600.0 * 30.0 / 0.75 / 1000.0;
    assert!(close(t.cols[1].nums[0], p50, 1e-15), "{:?}", t.cols[1].nums);
    let (text, _, _) = crate::xlsx::read(&crate::xlsx::write(&t, "Study")).unwrap();
    let v = crate::tabin::parse(&text, true).unwrap();
    assert_eq!((v["cols"][0]["name"].as_str(), v["cols"][0]["unit"].as_str(), v["cols"][1]["unit"].as_str()), (Some("Q"), Some("m³/h"), Some("kW")));
    assert!(units::parse("m³/h").is_ok_and(|u| close(u.factor, 1.0 / 3600.0, 1e-15)), "the unit as written is read");
    assert!(close(v["rows"][0][1].as_str().unwrap().parse::<f64>().unwrap(), p50, 1e-15));
    assert!(crate::xlsx::csv(&t).starts_with("\u{feff}Q (m³/h),P (kW)\r\n50,5.43"));
    // A table region: typed and formula columns, a temperature in °C, a comparison (1 or 0, as shown), an empty cell.
    let mut s = sheet(&[]);
    s.regions.push(Region { id: 1, kind: Kind::Table, text: "Data".into(), data: serde_json::json!({ "cols": [{ "name": "T", "unit": "°C", "formula": "" }, { "name": "D", "unit": "mm", "formula": "" }, { "name": "A", "unit": "", "formula": "pi*D^2/4" }, { "name": "big", "unit": "", "formula": "D > 15 mm" }], "rows": [["20", "10"], ["", "20"]] }), ..Default::default() });
    let t = eval::run(&s).regions[0].table.clone().unwrap();
    let c = crate::xlsx::csv(&t);
    assert!(c.starts_with("\u{feff}T (°C),D (mm),A (mm²),big\r\n20,10,78.539816339744"), "{c}");
    assert!(c.contains("\r\n,20,314.159265358979") && c.ends_with(",1\r\n"), "{c}");
}

#[test]
fn locked_regions() {
    use crate::{Doc, Op};
    use serde_json::json;
    let mut d = Doc::new(sheet(&["Q = 120 m^3/h", "P = 1000 kg/m^3*g*Q*30 m", "check P <= 20 kW"]));
    let ids: Vec<u32> = d.s.regions.iter().map(|r| r.id).collect();
    let set = |id: u32, field: &str, value: serde_json::Value| Op::Set { id, field: field.into(), value };
    d.apply(set(ids[1], "lock", json!(true))).unwrap();
    // Nothing that changes the line goes through, and the sheet is as it was.
    let before = d.s.clone();
    for op in [set(ids[1], "text", json!("P = 1 W")), set(ids[1], "unit", json!("hp")), set(ids[1], "kind", json!("text")), set(ids[1], "style", json!("input")), set(ids[1], "data", json!({ "x": 1 })),
        Op::Delete { ids: vec![ids[1]] }, Op::Delete { ids: vec![ids[0], ids[1]] }, Op::Move { ids: vec![ids[1]], up: true }, Op::Slider { id: ids[1], on: true },
        Op::Batch(vec![set(ids[0], "text", json!("Q = 1 m^3/h")), set(ids[1], "text", json!("P = 2 W"))])] {
        let e = d.apply(op).unwrap_err();
        assert!(e.contains("locked"), "{e}");
        assert_eq!(d.s, before, "a refused edit changes nothing, a batch included");
    }
    // Several ids, one of them locked (a folded section): the message says so.
    assert!(d.apply(Op::Move { ids: vec![ids[0], ids[1]], up: false }).unwrap_err().contains("in the selection"));
    // What does not change the line still works: hiding in print, the lines around it, a slider above it.
    d.apply(set(ids[1], "hide", json!(true))).unwrap();
    d.apply(set(ids[0], "text", json!("Q = 100 m^3/h"))).unwrap();
    d.apply(Op::Slider { id: ids[0], on: true }).unwrap();
    d.apply(Op::Move { ids: vec![ids[2]], up: true }).unwrap();
    assert_eq!(eval::run(&d.s).regions[2].result, "8.172 kW");
    // A file keeps the lock, and an older file (no lock) opens unlocked; unlocking (or undoing) lets edits through.
    let j = serde_json::to_value(&d.s).unwrap();
    assert_eq!(j["regions"][2]["lock"], json!(true));
    assert!(j["regions"][0].get("lock").is_none());
    let old: Sheet = serde_json::from_value(json!({ "regions": [{ "id": 1, "kind": "math", "text": "x = 1" }] })).unwrap();
    assert!(!old.regions[0].lock);
    d.apply(set(ids[1], "lock", json!(false))).unwrap();
    d.apply(set(ids[1], "text", json!("P = 1 W"))).unwrap();
    d.undo(); d.undo();
    assert!(d.s.regions.iter().find(|r| r.id == ids[1]).unwrap().lock);
}

#[test]
fn preferred_units() {
    use crate::{Doc, Op};
    use serde_json::json;
    let mut s = sheet(&["p = 2.5 MPa*0.1", "a = 2*g", "Q = 0.02 m^3/s*1", "dT = 10 K*1", "T = 20 °C", "p2 = 3 psi", "x = 1", "plot p*x for x in 0 .. 1", "study a*x for x in [1, 2]", "Pw = 100 kW"]);
    s.prefer = vec!["bar".into(), "gn".into(), "L/s".into(), "°F".into()];
    let o = eval::run(&s);
    let r = |i: usize| o.regions[i].result.clone();
    // Results with no unit of their own take the preferred unit; a typed input keeps its own (an input in the other
    // system is shown in this one, so in the preferred unit); kinds with no preference are as before.
    assert_eq!((r(0), r(1), r(2), r(3), r(4), r(5), r(9)), ("2.5 bar".into(), "2 g".into(), "20 L/s".into(), "18 Δ°F".into(), "20 °C".into(), "0.2068 bar".into(), "100 kW".into()));
    assert_eq!(o.regions[7].plot.as_ref().unwrap().yunit, "bar");
    assert_eq!(o.regions[8].table.as_ref().unwrap().cols[1].cells, ["2", "4"]);
    // A result's own unit wins; nothing worked out changes; US sheets use them too.
    s.regions[0].unit = "kPa".into();
    s.units = "US".into();
    let o = eval::run(&s);
    assert_eq!((o.regions[0].result.as_str(), o.regions[2].result.as_str()), ("250 kPa", "20 L/s"));
    // Set on the sheet, checked, kept in the file; one per kind (a later one replaces an earlier one).
    let mut d = Doc::new(sheet(&["p = 2 bar*2"]));
    d.apply(Op::SheetSet { field: "prefer".into(), value: json!(["kPa", "psi", "hp"]) }).unwrap();
    assert_eq!(d.s.prefer, ["psi", "hp"]);
    for (v, msg) in [(json!(["bogus"]), "not a unit"), (json!(["%"]), "no dimension"), (json!("bar"), "a list of units")] {
        assert!(d.apply(Op::SheetSet { field: "prefer".into(), value: v }).unwrap_err().contains(msg));
    }
    assert_eq!(serde_json::to_value(&d.s).unwrap()["prefer"], json!(["psi", "hp"]));
    assert!(serde_json::to_value(sheet(&["x = 1"])).unwrap().get("prefer").is_none(), "no preferences, nothing in the file");
    assert_eq!(eval::run(&d.s).regions[0].result, "58.02 psi");
    // A temperature difference unit is taken as its scale, so an absolute temperature is not shown as a difference.
    d.apply(Op::SheetSet { field: "prefer".into(), value: json!(["Δ°F"]) }).unwrap();
    assert_eq!(d.s.prefer, ["°F"]);
    let mut t = sheet(&["T = 20 °C", "dT = 10 K*1", "T2 = T + dT"]);
    t.prefer = units::prefer_check(&["deltaC".into()]).unwrap();
    let o = eval::run(&t);
    assert_eq!((o.regions[1].result.as_str(), o.regions[2].result.as_str()), ("10 Δ°C", "30 °C"));
    d.apply(Op::SheetSet { field: "prefer".into(), value: json!([]) }).unwrap();
    assert_eq!(eval::run(&d.s).regions[0].result, "400 kPa", "back to the automatic choice");
}


/// Packs against values worked out independently from the same inputs with textbook formulas (a 2026 review), at full
/// precision in SI rather than the figures shown (0.2.33). A change that moves one of these is a change of method.
#[test]
fn packs_match_independent_reference_values() {
    let refs: [(&str, &str, f64); 24] = [
        ("pump-power", "P_h", 14680.55505),
        ("pump-power", "P_shaft", 19574.0734),
        ("pump-power", "P_in", 21047.3907526882),
        ("pump-power", "P_req", 22510.18441),
        ("npsh", "NPSH_a", 10.854519355689),
        ("hx-lmtd", "Q", 330000.0),
        ("hx-lmtd", "LMTD", 58.7284556691365),
        ("hx-lmtd", "A_req", 16.054519604074),
        ("hx-lmtd", "m_c", 3.94736842105263),
        ("beams", "M_max", 54000.0),
        ("beams", "sigma", 96930533.1179321),
        ("beams", "delta", 0.0121170416467209),
        ("pipe-dp", "v", 1.78724292474816),
        ("pipe-dp", "Re", 274863.306434283),
        ("pipe-dp", "f", 0.0170666899329783),
        ("pipe-dp", "dp", 57680.4363807415),
        ("pipe-dp", "h_L", 5.89355472435712),
        ("pipe-wall", "t_req", 0.00446991404011461),
        // The audit's values used the uncorroded radius; from 0.3.2 the pack takes it corroded, as UG-27 does.
        ("pressure-vessel", "sigma_h", 85928571.4285714),
        ("pressure-vessel", "sigma_l", 42964285.7142857),
        ("pressure-vessel", "t_req", 0.00925128865979381),
        ("compressor", "H_p", 174505.204194255),
        ("compressor", "T_2", 408.980626508072),
        ("compressor", "P_shaft", 570726.073372106),
    ];
    let f = Fmt { digits: 4, eng: false, us: false, polar: false, exact: false };
    for (pack, name, want) in refs {
        let (_, env) = eval::run_env(&crate::packs::sheet(pack).unwrap(), &f);
        let got = env.vars.get(&eval::canon(name)).unwrap_or_else(|| panic!("{pack}: {name} is not defined")).x();
        assert!(close(got, want, 1e-9), "{pack} {name}: {got} against {want}");
    }
}

/// The four findings of the 2026 review that could give a wrong result without a word (0.2.33).
#[test]
fn integrity_no_silent_wrong_results() {
    // 1. Cycles (Hz) and radians (rpm, rad/s, 2πf) are put in one count before they are added or compared.
    let o = run(&["f = 100 Hz", "n = 1000 rpm", "check f <= n", "s = f + n", "m = max(f, n)", "check n >= 10 Hz"]);
    assert!(!o.regions[2].check.as_ref().unwrap().pass, "100 Hz is above 1000 rpm (16.67 Hz)");
    assert_eq!(o.regions[2].result, "FAIL (100 Hz ≤ 16.67 Hz)");
    assert!(close(o.regions[2].check.as_ref().unwrap().ratio.unwrap(), 6.0, 1e-12), "utilisation 100/16.67");
    assert_eq!((o.regions[3].result.as_str(), o.regions[4].result.as_str()), ("116.7 Hz", "100 Hz"));
    assert!(o.regions[5].check.as_ref().unwrap().pass);
    assert!(run(&["n = 3000 rpm", "check n <= 100 Hz"]).regions[1].check.as_ref().unwrap().pass, "3000 rpm is 50 Hz");
    let o = run(&["f = 50 Hz", "w = 2*pi*f", "d = w - 3000 rpm", "check w <= 3001 rpm", "e = 1 rad/s + 1 rad/s"]);
    assert_eq!((o.regions[2].result.as_str(), o.regions[4].result.as_str()), ("0 rad/s", "2 rad/s"));
    assert!(o.regions[3].check.as_ref().unwrap().pass);
    assert!(close(val(&["f = 1 Hz", "n = 60 rpm", "d = f - n"]), 0.0, 1e-12));

    // 2. A line that fails takes its names' values away, also an earlier value: what uses it fails and names the line.
    let o = run(&["stress = 80 MPa", "stress = 1 MPa / 0", "limit = 100 MPa", "check stress <= limit", "stress = 90 MPa", "check stress <= limit"]);
    assert!(o.regions[3].check.is_none() && o.regions[3].error.as_ref().unwrap().msg.contains("stress has an error on its own line (line 2)"));
    assert!(o.regions[5].check.as_ref().unwrap().pass, "a later definition gives it a value again");
    // A function: a redefinition that does not parse leaves no earlier f behind; a body that fails says so where called.
    assert!(error(&["f(x) = 2*x", "f(x) = (x", "y = f(2)"]).contains("f has an error on its own line"), "a function");
    assert!(error(&["f(x) = 2*x", "f(x) = x/0 m", "y = f(2)"]).contains("In f: Division by zero"));
    let mut s = sheet(&["Q_d = 5 m^3/h", "y = Q_d"]);
    s.regions.insert(1, Region { id: 9, kind: Kind::Table, data: serde_json::json!({ "cols": [{ "name": "Q_d", "unit": "m^3/h", "formula": "" }], "rows": [["1"], ["x y"]] }), ..Default::default() });
    let o = eval::run(&s);
    assert!(o.regions[2].error.as_ref().is_some_and(|e| e.msg.contains("line 2")), "a table column");
    assert!(error(&["x = 1", "x = 1 m + 1 s", "check x <= 2"]).contains("line 2"));

    // 3. A change of sign is a root only when the equation passes through zero there.
    assert!(error(&["solve 1/(x - 0.123456789) = 0 for x in 0 .. 1"]).contains("a pole"));
    assert!(error(&["solve if(x < 0.5, -1, 1) = 0 for x in 0 .. 1"]).contains("jumps across zero near x = 0.5"));
    let o = run(&["solve (x - 0.123456789)^2 = 0 for x in 0 .. 1"]);
    assert!(close(val(&["c = 0.123456789"]), 0.123456789, 0.0) && o.regions[0].warn.contains("double root"));
    for (line, want) in [("solve tanh(1e9*(x - 0.3)) = 0 for x in 0 .. 1", 0.3), ("solve 1/(x - 0.3) + 1/(x - 0.7) = 0 for x in 0 .. 1", 0.5), ("solve 1e-20*(x - 2) = 0 for x in 0 .. 5", 2.0), ("solve 1e20*(x - 2) = 0 for x in 0 .. 5", 2.0), ("solve x^3 = 2 for x in 0 .. 5", 2f64.cbrt())] {
        let o = run(&[line]);
        assert!(o.regions[0].error.is_none(), "{line}: {:?}", o.regions[0].error);
        let (_, env) = eval::run_env(&sheet(&[line]), &Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
        assert!(close(env.vars["x"].x(), want, 1e-9), "{line}: {}", env.vars["x"].x());
    }
    // 0.2537 lies between the points of the scan, so it is found as a root that only touches zero.
    let (x, how) = crate::solve::root_checked(&mut |x| (x - 0.2537) * (x - 0.2537), 0.0, 1.0).unwrap();
    assert!(how == crate::solve::Found::Touch && (x - 0.2537).abs() < 1e-6, "{x}");
    assert!(crate::solve::root_checked(&mut |x| (x - 0.25) * (x - 0.25) + 1.0, 0.0, 1.0).is_err());

    // 4. One summary of every check, hidden ones and ones that could not be worked out included.
    let mut s = sheet(&["P = 10 kW", "check P <= 20 kW", "check P <= 5 kW", "check P <= qq", "z = 1/0"]);
    s.regions[2].hide = true;
    let o = eval::run(&s);
    let m = &o.summary;
    assert_eq!((m.checks, m.pass, m.fail, m.not_worked, m.hidden, m.errors, m.ok), (3, 1, 1, 1, 1, 1, false));
    assert_eq!(m.text, "1 of 3 checks fails; 1 of 3 could not be worked out. 1 check is hidden in print. 1 other line has errors.");
    assert_eq!(run(&["P = 1 kW", "check P <= 2 kW"]).summary.text, "All 1 check pass.");
    assert_eq!(run(&["P = 1 kW"]).summary.text, "This sheet has no checks.");
    // The .docx summary is the engine's, with the hidden and the not-worked-out checks listed.
    s.ui = serde_json::json!({ "print": { "summary": true } });
    let doc = String::from_utf8_lossy(&crate::docx::document(&s, &o, &Default::default())).into_owned();
    assert!(doc.contains("1 of 3 checks fails") && doc.contains("(hidden in print)") && doc.contains("NOT WORKED OUT") && doc.contains("Could not be worked out"));
}

/// The review's findings on the first build of 0.2.33.
#[test]
fn integrity_review_cases() {
    // A plain 1/s may count radians (ω = √(k/m), v/r): it is not taken as cycles, and a check says it is ambiguous.
    let o = run(&["k = 1e6 N/m", "m = 10 kg", "wn = sqrt(k/m)", "check wn >= 1.2*3000 rpm"]);
    assert!(!o.regions[3].check.as_ref().unwrap().pass, "316 rad/s is below 377 rad/s: {}", o.regions[3].result);
    assert!(o.regions[3].warn.contains("taken as rad/s"));
    assert!(run(&["v = 10 m/s", "r = 0.1 m", "w = v/r", "check w <= 3000 rpm"]).regions[3].check.as_ref().unwrap().pass);
    // Typed Hz stays cycles through plain factors and sums; rpm/(2π) is cycles too.
    assert!(!run(&["f = 2*50 Hz", "check f <= 1000 rpm"]).regions[1].check.as_ref().unwrap().pass);
    assert!(run(&["f = 50 Hz + 10 Hz", "check f <= 3601 rpm"]).regions[1].check.as_ref().unwrap().pass);
    assert!(run(&["n = 600 rpm", "f = n/(2*pi)", "check f <= 11 Hz"]).regions[2].check.as_ref().unwrap().pass);
    // solve, systems and ranges convert too.
    let (_, env) = eval::run_env(&sheet(&["solve x + 1 Hz = 600 rpm for x in 0 Hz .. 100 Hz"]), &Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
    assert!(close(env.vars["x"].x(), 9.0, 1e-9), "{}", env.vars["x"].x());
    let (_, env) = eval::run_env(&sheet(&["r = 0 Hz, 2 Hz .. 600 rpm"]), &Fmt { digits: 4, eng: false, us: false, polar: false, exact: false });
    assert_eq!(env.vars["r"].v.len(), 6, "0 .. 10 Hz by 2");
    // No root is not a touching root.
    for line in ["solve (x - 1)^2 + 0.01 = 0 for x in 0 .. 1e5", "solve abs(x - 1) + 0.001 = 0 for x in 0 .. 1e8", "solve cosh(x) - 0.999 = 0 for x in -50 .. 50"] {
        assert!(error(&[line]).starts_with("No root"), "{line}: {}", error(&[line]));
    }
    assert!(run(&["solve (x - 0.7)^2 = 0 for x in 0 .. 1e3"]).regions[0].warn.contains("double root"));
    // A pole the scan lands on is still called a pole.
    assert!(error(&["solve 1/(x - 1) + 1 = 0 for x in 0.5 .. 3"]).contains("pole"), "{}", error(&["solve 1/(x - 1) + 1 = 0 for x in 0.5 .. 3"]));
    // A study does not use the value a failed line had before.
    let o = run(&["h = 1 m", "x = 5", "x = sqrt(2 - h/(1 m))", "y = x*2", "study y for h in [1, 3] m"]);
    let t = o.regions[4].table.as_ref().unwrap();
    assert_eq!(t.cols[1].cells[1], "—");
    assert!(o.regions[4].warn.contains("At h = 3 m"), "{}", o.regions[4].warn);
    // Text that mentions a check, and an empty check region, are not checks.
    let mut s = sheet(&["P = 1 kW", "check P <= 2 kW"]);
    s.regions.push(Region { id: 50, kind: Kind::Text, text: "check the beam below".into(), ..Default::default() });
    s.regions.push(Region { id: 51, kind: Kind::Check, text: "  ".into(), ..Default::default() });
    let m = eval::run(&s).summary;
    assert_eq!((m.checks, m.pass, m.ok, m.ids.len()), (1, 1, true, 1));
}

/// Damaged files open as a copy with what was lost said; saving never writes over a file changed elsewhere unasked (0.2.34).
#[test]
fn damaged_files_and_safe_saving() {
    use crate::Doc;
    use serde_json::json;
    let dir = std::env::temp_dir().join(format!("datum-calc-safe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // A good file reads exactly, with nothing to say, and keeps its path.
    let mut d = Doc::new(sheet(&["P = 10 kW", "check P <= 20 kW"]));
    let good = dir.join("good.dcalc");
    d.save(&good, false).unwrap();
    let (d2, notes) = Doc::open_report(&good).unwrap();
    assert!(notes.is_empty() && d2.path.as_deref() == Some(good.as_path()) && !d2.dirty);
    // A region that cannot be read, a field of the wrong type, a table over the limit, bytes that are not text: each said.
    let mut v: serde_json::Value = serde_json::from_str(&d.s.json()).unwrap();
    v["regions"][1]["kind"] = json!("nonsense");
    v["digits"] = json!("many");
    v["regions"].as_array_mut().unwrap().push(json!({ "id": 7, "kind": "table", "text": "Data", "data": { "cols": [{ "name": "a" }], "rows": vec![json!(["1"]); 2100] } }));
    let mut bytes = v.to_string().into_bytes();
    let k = bytes.windows(3).position(|w| w == b"P =").unwrap();
    bytes.splice(k + 3..k + 3, [0xFFu8]);
    let bad = dir.join("bad.dcalc");
    std::fs::write(&bad, &bytes).unwrap();
    let (d3, notes) = Doc::open_report(&bad).unwrap();
    let all = notes.join("\n");
    assert!(all.contains("not text") && all.contains("Region 2 (“check P <= 20 kW”) could not be read") && all.contains("number of figures") && all.contains("2100 rows"), "{all}");
    assert!(d3.path.is_none() && d3.dirty, "opens as an unsaved copy, not over the original");
    assert_eq!(std::fs::read(&bad).unwrap(), bytes, "the original is not changed");
    // Saving over the file it came from checks it is still the version read.
    let mut a = Doc::open(&good).unwrap();
    std::fs::write(&good, "{\"name\": \"changed elsewhere\"}").unwrap();
    assert_eq!(a.save(&good, false).unwrap_err(), crate::sheet::CHANGED);
    a.save(&good, true).unwrap();
    a.s.name = "again".into();
    a.save(&good, false).unwrap();
    // A sheet with no fingerprint of the file (a recovered one) asks before replacing it.
    let mut r = Doc::open(&good).unwrap();
    r.disk = None;
    assert!(r.save(&good, false).is_err());
    // Save As to another file needs no check; no temporary files are left behind.
    r.save(&dir.join("other.dcalc"), false).unwrap();
    let left: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.contains("saving")).collect();
    assert!(left.is_empty(), "{left:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A table read from a file says where it came from, and warns when workbook cells held formulas (0.2.34).
#[test]
fn table_source_and_formula_cells() {
    let mut s = sheet(&[]);
    s.regions.push(Region { id: 1, kind: Kind::Table, text: "Pump".into(), data: serde_json::json!({ "cols": [{ "name": "Q", "unit": "m^3/h" }], "rows": [["50"], ["100"]], "source": { "file": "pump.xlsx", "sheet": "Data", "range": "B3:B5", "formulas": 2, "read": "28-Dec-2026" } }), ..Default::default() });
    let o = eval::run(&s);
    let r = &o.regions[0];
    assert_eq!(r.table.as_ref().unwrap().source, "From pump.xlsx, sheet Data, cells B3:B5, read 28-Dec-2026.");
    assert!(r.warn.starts_with("2 of the cells read held formulas"));
    // The .docx carries the source line.
    let doc = String::from_utf8_lossy(&crate::docx::document(&s, &o, &Default::default())).into_owned();
    assert!(doc.contains("From pump.xlsx, sheet Data, cells B3:B5"));
    // A CSV's source has only the file; a table typed in the sheet has none.
    s.regions[0].data["source"] = serde_json::json!({ "file": "log.csv", "read": "28-Dec-2026" });
    let o = eval::run(&s);
    assert_eq!((o.regions[0].table.as_ref().unwrap().source.as_str(), o.regions[0].warn.as_str()), ("From log.csv, read 28-Dec-2026.", ""));
    s.regions[0].data.as_object_mut().unwrap().remove("source");
    assert_eq!(eval::run(&s).regions[0].table.as_ref().unwrap().source, "");
}

/// The review of 0.2.34: another sheet that cannot be read does not stop the one wanted; the cells read are the
/// table's own; a bad region counter is not a loss.
#[test]
fn data_safety_review_cases() {
    let files: Vec<(String, Vec<u8>)> = [
        ("xl/workbook.xml", r#"<workbook><sheets><sheet name="Data" sheetId="1" r:id="r1"/><sheet name="Log" sheetId="2" r:id="r2"/></sheets></workbook>"#.to_string()),
        ("xl/_rels/workbook.xml.rels", r#"<Relationships><Relationship Id="r1" Target="worksheets/a.xml"/><Relationship Id="r2" Target="worksheets/b.xml"/></Relationships>"#.to_string()),
        ("xl/worksheets/a.xml", r#"<worksheet><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Pump test</t></is></c></row><row r="3"><c r="B3" t="inlineStr"><is><t>Q</t></is></c><c r="C3" t="inlineStr"><is><t>H</t></is></c></row><row r="4"><c r="B4"><v>1</v></c><c r="C4"><v>2</v></c></row></sheetData></worksheet>"#.to_string()),
        ("xl/worksheets/b.xml", r#"<worksheet><sheetData><row r="25000"><c r="A25000"><v>1</v></c></row></sheetData></worksheet>"#.to_string()),
    ].into_iter().map(|(n, t)| (n.to_string(), t.into_bytes())).collect();
    let z = crate::docx::zip(&files);
    let r = crate::xlsx::read_sheet(&z, None).unwrap();
    assert_eq!((r.title.as_str(), r.range.as_str(), r.sheets.len()), ("Pump test", "B3:C4", 2));
    assert!(crate::xlsx::read_sheet(&z, Some("Data")).is_ok());
    assert!(crate::xlsx::read_sheet(&z, Some("Log")).unwrap_err().contains("beyond row 20,000"));
    let mut v: serde_json::Value = serde_json::from_str(&sheet(&["x = 1"]).json()).unwrap();
    v["next_id"] = serde_json::json!(-1);
    let (s, notes) = Sheet::from_json_report(&v.to_string()).unwrap();
    assert!(notes.is_empty() && s.next_id >= 2, "{notes:?}");
}

/// Every pack says what it covers, what it does not and its basis, near the top; the simplified versions of what a
/// standard or a vendor governs say they are preliminary, and their cards show it (0.2.35).
#[test]
fn every_pack_states_its_scope() {
    for card in crate::packs::cards() {
        let s = crate::packs::sheet(card.id).unwrap();
        let scopes: Vec<(usize, &Region)> = s.regions.iter().enumerate().filter(|(_, r)| r.style == "scope").collect();
        assert_eq!(scopes.len(), 1, "{}: one scope block", card.id);
        let (at, r) = scopes[0];
        assert!(at <= 3 && r.kind == Kind::Text, "{}: near the top, as text", card.id);
        let lines: Vec<&str> = r.text.lines().collect();
        assert!(lines.len() >= 3 && lines[0].starts_with("Covers: ") && lines[1].starts_with("Does not cover: ") && lines[2].starts_with("Basis: "), "{}", card.id);
        assert_eq!(card.preliminary, r.text.contains("\nPreliminary calculation: "), "{}", card.id);
        assert!(!card.scope.is_empty());
    }
    let pre: Vec<&str> = crate::packs::cards().into_iter().filter(|c| c.preliminary).map(|c| c.id).collect();
    for id in ["pipe-wall", "pressure-vessel", "short-circuit", "orifice-meter", "compressor", "compressor-datasheet", "box-beam", "fillet-weld", "flange-bolts"] {
        assert!(pre.contains(&id), "{id} is preliminary");
    }
    assert!(!pre.contains(&"pump-power") && !pre.contains(&"ac-circuit"));
    // The .docx carries the block, framed, under its heading.
    let s = crate::packs::sheet("pipe-wall").unwrap();
    let doc = String::from_utf8_lossy(&crate::docx::document(&s, &eval::run(&s), &Default::default())).into_owned();
    assert!(doc.contains("w:styleId=\"Scope\"") && doc.contains(">Scope and limits<") && doc.contains("Preliminary calculation"));
}

/// How each solve and optimisation ended, said under its line (0.3.0); failures keep their own messages.
#[test]
fn solver_and_optimizer_status() {
    let st = |l: &[&str]| run(l).regions.last().unwrap().status.clone();
    let s = st(&["solve x^3 = 2 for x in 0 .. 5"]);
    assert!(s.starts_with("Converged: the two sides agree to round-off, after ") && s.contains("Brent's method"), "{s}");
    let s = st(&["solve (x - 0.2537)^2 = 0 for x in 0 .. 1"]);
    assert!(s.starts_with("Found where the equation touches zero"), "{s}");
    let s = st(&["solve x + y = 3, x - y = 1 for x = 0, y = 0"]);
    assert!(s.starts_with("Converged after ") && s.contains("Newton step") && s.contains("each equation is met to round-off") && s.contains("Other guesses may lead to another solution"), "{s}");
    let s = st(&["minimize (x - 2 m)^2 for x in 0 m .. 5 m"]);
    assert!(s.starts_with("The least value over the whole range") && s.contains("200th of the range"), "{s}");
    let s = st(&["maximize -(x - 2)^2 - (y + 1)^2 for x = 0, y = 0"]);
    assert_eq!(s, "A local greatest value near the guesses (quasi-Newton steps). Other guesses may find a better one.");
    let s = st(&["minimize x + y for x = 1, y = 1 with x^2 + y^2 <= 2, x >= 0.5"]);
    assert!(s.starts_with("A local least value near the guesses (augmented Lagrangian") && s.contains("every constraint is met"), "{s}");
    // Lines that are not solves or optimisations, and failures, have no status; failures say why.
    assert!(st(&["x = 1"]).is_empty());
    let o = run(&["minimize x for x = 1"]);
    assert!(o.regions[0].status.is_empty() && o.regions[0].error.as_ref().unwrap().msg.contains("without limit"));
    assert!(error(&["minimize x for x = 1 with x^2 <= -1"]).contains("cannot all be met"));
    // The .docx carries the status.
    let s = sheet(&["solve x^3 = 2 for x in 0 .. 5"]);
    let doc = String::from_utf8_lossy(&crate::docx::document(&s, &eval::run(&s), &Default::default())).into_owned();
    assert!(doc.contains("Converged: the two sides agree"));
}

/// Gauge and absolute pressures, actual and standard volumes (0.3.1): each kind kept apart, with the conversions
/// that need their reference; mixing them unconverted is an error that says how to convert.
#[test]
fn quantity_kinds() {
    let fm = eval::Fmt { digits: 4, eng: false, us: false, polar: false, exact: false };
    let with_units = |l: &[(&str, &str)]| {
        let mut s = sheet(&[]);
        for (i, (t, u)) in l.iter().enumerate() { s.regions.push(Region { id: 100 + i as u32, kind: Kind::Math, text: t.to_string(), unit: u.to_string(), ..Default::default() }); }
        eval::run_env(&s, &fm)
    };
    let v = |e: &eval::Env, n: &str| e.vars.get(&eval::canon(n)).unwrap_or_else(|| panic!("{n}")).x();
    let (o, e) = with_units(&[("p = 3 barg", ""), ("p_a = to_abs(p, 1.013 bar)", ""), ("q = to_gauge(p_a, 1 atm)", ""), ("d = p - 0.5 bar", ""), ("dp = p - 1 barg", ""), ("c = 2*p", ""), ("check p <= 10 barg", ""), ("m = max(p, 1 barg)", ""), ("v = -0.2 barg", "")]);
    assert!(o.regions.iter().all(|r| r.error.is_none()), "{:?}", o.regions.iter().map(|r| &r.error).collect::<Vec<_>>());
    assert!(close(v(&e, "p_a"), 401_300.0, 1e-12) && close(v(&e, "q"), 401_300.0 - 101_325.0, 1e-12) && close(v(&e, "dp"), 200_000.0, 1e-12));
    let r = |l: &[&str]| run(l).regions.last().unwrap().result.clone();
    assert_eq!(r(&["p = 3 barg"]), "3 barg");
    assert!(r(&["p = 3 barg", "d = p - 0.5 bar"]).ends_with("kPag") && r(&["p = 3 barg", "x = p - 1 barg"]).ends_with(" kPa"));
    // Mixing without converting: each says how to convert.
    for (lines, says) in [
        (&["p = 3 barg", "x = p + p"][..], "Two gauge pressures do not add"),
        (&["p = 3 barg", "x = 2 bar - p"][..], "mixes absolute and gauge"),
        (&["p = 3 barg", "check p <= 10 bar"][..], "Compare a gauge pressure with a gauge pressure"),
        (&["p = 3 barg", "rho = p/(287 J/(kg*K)*300 K)"][..], "to_abs(p, p_atm)"),
        (&["p = 3 barg", "r = (p - 0 bar)/(1 barg)"][..], "pressure ratio"),
        (&["p = 3 barg", "h = water_h(p, 100 °C)"][..], "takes an absolute pressure"),
        (&["p = 3 barg", "y = sqrt(p)"][..], "cannot take a gauge pressure"),
        (&["p = to_abs(3 bar, 1 atm)"][..], "takes a gauge pressure"),
        (&["p = to_gauge(3 barg, 1 atm)"][..], "absolute pressure"),
        (&["p = to_abs(3 barg, 1 barg)"][..], "The atmosphere is an absolute pressure"),
        (&["m = max(3 barg, 2 bar)"][..], "gauge and absolute"),
        (&["u = 3 barg/m"][..], ""),
        (&["Q = 1200 Nm3/h", "x = Q + 10 m^3/h"][..], "A standard volume (Nm3, Sm3, scf) counts the gas"),
        (&["a = 50 Nm"][..], "N*m"),
    ] { let m = error(lines); assert!(m.contains(says), "{lines:?}: {m}"); }
    // Shown in its own kind of unit, with a note when another kind is asked for.
    let (o, _) = with_units(&[("p = 3 barg", "psig"), ("y = p", "bar"), ("z = to_abs(p, 1 atm)", "barg")]);
    assert!(o.regions[0].result.ends_with("psig") && o.regions[1].result.ends_with("barg") && o.regions[1].warn.contains("gauge pressure") && o.regions[2].result.ends_with(" bar") && o.regions[2].warn.contains("to_gauge"));
    // Standard volumes are moles of ideal gas at their reference: 1 Nm³ is 44.615 mol, 1 Sm³ 42.293 mol, 1 scf 1.19529 mol.
    let (o, e) = with_units(&[("Q = 1200 Nm3/h", ""), ("m = Q*16 g/mol", "kg/h"), ("S = Q", "Sm3/h"), ("F = Q", "MMSCFD"), ("n = 1 scf", "mol")]);
    assert!(close(v(&e, "Q"), 1200.0 / 3600.0 * 101_325.0 / (8.314_462_618 * 273.15), 1e-12));
    assert!(o.regions[2].result.starts_with("1266 ") && o.regions[3].result.starts_with("1.075 ") && o.regions[4].result.starts_with("1.195 "), "{:?}", o.regions.iter().map(|r| &r.result).collect::<Vec<_>>());
    // A sheet from before 0.3.1 that defined MMSCFD itself keeps its own, and is told.
    let o = run(&["unit MMSCFD = 1e6 ft^3/day", "q = 3 MMSCFD + 1 ft^3/s"]);
    assert!(o.regions[1].error.is_none() && o.regions[0].warn.contains("this sheet's own definition is used"));
    // The review's cases (0.3.1): the old way of adding the atmosphere is noted; a complex factor, a negation, a mean
    // and a sort keep the kind right; a preferred unit stands for both kinds; an old sheet's own psig is kept.
    let o = run(&["p = 3 barg + 1 atm", "q = 3 barg - 0.5 bar", "n = -(0.5 barg)", "m = mean([1, 2, 4] barg)", "s = sort([3, 1] barg)"]);
    assert!(o.regions[0].warn.contains("to_abs(p, p_atm)") && o.regions[1].warn.is_empty());
    assert!(o.regions[2..].iter().all(|r| r.error.is_none() && r.result.ends_with("kPag")), "{:?}", o.regions.iter().map(|r| &r.result).collect::<Vec<_>>());
    assert!(o.regions[0].units.iter().all(|u| units::GAUGE.contains(&u.as_str())));
    assert!(error(&["p = 3 barg", "z = p*1j"]).contains("to_abs") && error(&["v = [1 barg, 2 bar]"]).contains("same kind of pressure"));
    assert!(error(&["solve p = 3 barg for p in 0 .. 10 barg"]).contains("0 barg and 0 bar"));
    for (pref, plain, g) in [("barg", "3 bar", "2 barg"), ("psig", "43.51 psi", "29.01 psig")] {
        let mut s = sheet(&["y = 3 bar*1", "q = 2 barg*1"]);
        s.prefer = vec![pref.into()];
        let o = eval::run(&s);
        assert_eq!((o.regions[0].result.as_str(), o.regions[1].result.as_str()), (plain, g));
    }
    let o = run(&["unit psig = 1 psi", "x = 3 psig", "y = x*2 m^2"]);
    assert!(o.regions[0].warn.contains("own definition") && o.regions[2].error.is_none());
    // A table column in barg holds gauge pressures; one cell in bar beside them is an error.
    let mut s = sheet(&[]);
    s.regions.push(Region { id: 9, kind: Kind::Table, data: serde_json::json!({ "cols": [{ "name": "pg", "unit": "barg", "formula": "" }, { "name": "pa", "unit": "bar", "formula": "to_abs(pg, 1 atm)" }], "rows": [["3", ""], ["4", ""]] }), ..Default::default() });
    let t = eval::run(&s).regions[0].table.clone().unwrap();
    let mut s = sheet(&[]);
    s.regions.push(Region { id: 9, kind: Kind::Table, data: serde_json::json!({ "cols": [{ "name": "pg", "unit": "barg", "formula": "" }], "rows": [["3"], ["4 bar"]] }), ..Default::default() });
    let bad = eval::run(&s).regions[0].table.clone().unwrap();
    assert!(bad.cols[0].error.contains("gauge and absolute"), "{bad:?}");
    assert!(t.cols[0].error.is_empty() && t.cols[1].error.is_empty() && t.cols[0].unit == "barg" && t.cols[1].cells[0].starts_with("4.013"), "{t:?}");
}

/// The command line (0.3.7): check lists every check and exits 0, 1 or 2; export writes a .docx or the tables.
#[test]
fn command_line() {
    let dir = std::env::temp_dir().join(format!("dcalc-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pack = |id: &str| { let p = dir.join(format!("{id}.dcalc")); crate::sheet::Doc::new(crate::packs::sheet(id).unwrap()).save(&p, true).unwrap(); p.display().to_string() };
    let go = |a: &[&str]| { let mut out = vec![]; let code = crate::cli::run(&a.iter().map(|x| x.to_string()).collect::<Vec<_>>(), &mut out); (code, String::from_utf8(out).unwrap()) };
    let pv = pack("pressure-vessel");
    let (code, out) = go(&["check", &pv]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(":17: PASS  check t_req <= t  (9.251 mm ≤ 12 mm, ratio 0.77)") && out.trim_end().ends_with("All 5 checks pass."), "{out}");
    assert!(!out.contains("# thin-wall"), "notes are left out: {out}");
    // A failing check exits 1; --quiet prints the summary alone.
    let mut s = crate::packs::sheet("pressure-vessel").unwrap();
    s.regions.iter_mut().find(|r| r.text.starts_with("P = ")).unwrap().text = "P = 15 MPa".into();
    let bad = dir.join("bad.dcalc");
    crate::sheet::Doc::new(s).save(&bad, true).unwrap();
    let (code, out) = go(&["check", "--quiet", bad.to_str().unwrap()]);
    assert_eq!((code, out.lines().count()), (1, 1), "{out}");
    assert!(out.contains("2 of 5 checks fail"));
    // A missing or damaged file exits 2, and the others are still checked.
    std::fs::write(dir.join("broken.dcalc"), "{\"regions\": [").unwrap();
    let (code, out) = go(&["check", dir.join("broken.dcalc").to_str().unwrap(), dir.join("none.dcalc").to_str().unwrap(), &pv]);
    assert!(code == 2 && out.contains("there is no such file") && out.contains("damaged") && out.contains("All 5 checks pass."), "{out}");
    // A line with an error is listed and makes the sheet fail.
    let mut s = crate::sheet::Sheet::new("e");
    s.regions.push(Region { id: 1, kind: Kind::Math, text: "x = 2 m + 3 s".into(), ..Default::default() });
    let e = dir.join("err.dcalc");
    crate::sheet::Doc::new(s).save(&e, true).unwrap();
    let (code, out) = go(&["check", e.to_str().unwrap()]);
    assert!(code == 1 && out.contains(":1: error  x = 2 m + 3 s: Cannot add"), "{out}");
    // Export: a .docx, a table as .xlsx; a sheet without tables, or another file type, is refused.
    assert_eq!(go(&["export", &pv, dir.join("pv.docx").to_str().unwrap()]).0, 0);
    assert!(std::fs::read(dir.join("pv.docx")).unwrap().starts_with(b"PK"));
    let pt = pack("pump-test");
    let (code, out) = go(&["export", &pt, dir.join("pt.xlsx").to_str().unwrap()]);
    assert!(code == 0 && out.starts_with("Wrote "), "{out}");
    assert!(crate::xlsx::read(&std::fs::read(dir.join("pt.xlsx")).unwrap()).is_ok());
    assert!(go(&["export", &pv, dir.join("pv.xlsx").to_str().unwrap()]).1.contains("no table or study"));
    assert_eq!(go(&["export", &pv, dir.join("pv.pdf").to_str().unwrap()]).0, 2);
    // Which arguments are commands: a .dcalc path alone opens the window.
    assert!(crate::cli::is_command(&["check".into()]) && !crate::cli::is_command(&["pump.dcalc".into()]) && !crate::cli::is_command(&[]));
    assert_eq!(go(&["--version"]), (0, format!("Datum Calc {}\n", env!("CARGO_PKG_VERSION"))));
    let _ = std::fs::remove_dir_all(&dir);
}
