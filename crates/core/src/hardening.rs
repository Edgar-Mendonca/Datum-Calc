//! The hardening standard (FAMILY §11): failed edits change nothing, random sheets and edits never
//! panic and keep their invariants, damaged files open or fail clearly, and a speed gate.
use crate::sheet::*;
use serde_json::json;

/// A small xorshift generator, so the tests need no extra crate and always run the same.
pub(crate) struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    pub fn below(&mut self, n: usize) -> usize { (self.next() % n.max(1) as u64) as usize }
    pub fn text(&mut self, alphabet: &[u8], max: usize) -> String { (0..self.below(max + 1)).map(|_| alphabet[self.below(alphabet.len())] as char).collect() }
}

const KINDS: [Kind; 7] = [Kind::Math, Kind::Text, Kind::Check, Kind::Solve, Kind::Plot, Kind::Table, Kind::Image];

fn random_op(r: &mut Rng, s: &Sheet) -> Op {
    let id = if s.regions.is_empty() || r.below(8) == 0 { r.next() as u32 } else { s.regions[r.below(s.regions.len())].id };
    match r.below(11) {
        0 | 1 => Op::Insert { at: r.below(s.regions.len() + 3), kind: KINDS[r.below(7)], text: r.text(b"x=12 m*+-/^()abc", 12), data: Default::default() },
        // Sliders (0.2.29): on or off anywhere, moved to any value, ranges good and bad.
        9 => if r.below(2) == 0 { Op::Slider { id, on: r.below(3) > 0 } } else { Op::Slide { id, value: [0.0, -1e308, 1e308, f64::NAN, 3.7, -0.5][r.below(6)] } },
        10 => Op::Set { id, field: "data".into(), value: [json!({ "slider": { "lo": 0, "hi": 1 } }), json!({ "slider": { "lo": 1, "hi": 0 } }), json!({ "slider": { "lo": -1e308, "hi": 1e308, "step": 1e-300 } }), json!({ "slider": "x" })][r.below(4)].clone() },
        2 => Op::Set { id, field: ["text", "unit", "style", "kind", "data", "nope", "lock", "lock"][r.below(8)].into(), value: [json!("kN"), json!(3), json!("math"), json!(null), json!({"a": 1}), json!(true), json!(false)][r.below(7)].clone() },
        3 => Op::Delete { ids: vec![id] },
        4 => Op::Move { ids: vec![id], up: r.below(2) == 0 },
        5 => Op::Title { field: ["project", "by", "rev", "bad"][r.below(4)].into(), value: r.text(b"AB 12", 6) },
        6 => Op::SheetSet { field: ["name", "units", "digits", "paper", "margins", "x"][r.below(6)].into(), value: [json!("US"), json!(""), json!(5), json!(99), json!([1, 2, 3, 4])][r.below(5)].clone() },
        7 => Op::Ui { key: "zoom".into(), value: json!(r.below(200)) },
        _ => Op::Batch((0..r.below(4)).map(|_| Op::Delete { ids: vec![r.next() as u32] }).collect()),
    }
}

fn invariants(s: &Sheet) {
    let mut ids: Vec<u32> = s.regions.iter().map(|r| r.id).collect();
    assert!(ids.iter().all(|&i| i > 0 && i < s.next_id), "ids below next_id");
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), s.regions.len(), "ids are unique");
    assert!((2..=10).contains(&s.digits));
    assert!(s.units == "SI" || s.units == "US");
}

#[test]
fn failed_edit_changes_nothing() {
    let mut d = Doc::new(Sheet::new("T"));
    d.apply(Op::Insert { at: 0, kind: Kind::Math, text: "a = 2 m".into(), data: Default::default() }).unwrap();
    let before = d.s.clone();
    let (u, r) = (d.can_undo(), d.can_redo());
    // The first op succeeds, the second fails: the batch as a whole must leave nothing behind.
    let bad = Op::Batch(vec![Op::Insert { at: 9, kind: Kind::Text, text: "x".into(), data: Default::default() }, Op::Set { id: 999, field: "text".into(), value: json!("y") }]);
    assert!(d.apply(bad).is_err());
    for op in [Op::Set { id: 1, field: "colour".into(), value: json!("red") }, Op::Title { field: "nope".into(), value: "x".into() }, Op::SheetSet { field: "digits".into(), value: json!(40) }, Op::Delete { ids: vec![77] }] {
        assert!(d.apply(op).is_err());
    }
    assert_eq!(d.s, before);
    assert_eq!((d.can_undo(), d.can_redo()), (u, r));
}

#[test]
fn random_edits_keep_invariants_and_undo_restores() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..60 {
        let mut d = Doc::new(Sheet::new("R"));
        let mut history = vec![d.s.clone()];
        for _ in 0..80 {
            let op = random_op(&mut r, &d.s);
            let rev = d.rev();
            if d.apply(op).is_ok() && d.rev() != rev { history.push(d.s.clone()); }
            invariants(&d.s);
            let back = Sheet::from_json(&d.s.json()).unwrap();
            assert_eq!(back, d.s, "save and open give the same sheet");
        }
        // Undo walks back through every state, in order.
        while d.can_undo() {
            history.pop();
            d.undo();
            assert_eq!(&d.s, history.last().unwrap());
        }
    }
}

#[test]
fn damaged_files_open_or_fail_clearly() {
    let mut d = Doc::new(Sheet::new("Damaged"));
    for k in 0..30 { d.apply(Op::Insert { at: k, kind: KINDS[k % 7], text: format!("x{k} = {k} m"), data: Default::default() }).unwrap(); }
    let good = d.s.json();
    let mut r = Rng(42);
    for n in 0..2000 {
        let mut b = good.clone().into_bytes();
        match n % 3 {
            0 => b.truncate(r.below(b.len())),
            1 => for _ in 0..1 + r.below(6) { let i = r.below(b.len()); b[i] = b"{}[]\",:0x\\\n"[r.below(11)]; },
            _ => { let i = r.below(b.len()); let j = (i + r.below(200)).min(b.len()); b.drain(i..j); }
        }
        let text = String::from_utf8_lossy(&b);
        match Sheet::from_json(&text) { Ok(s) => invariants(&s), Err(e) => assert!(!e.is_empty()) }
    }
    // A damaged region is dropped; the rest of the sheet survives.
    let mut v: serde_json::Value = serde_json::from_str(&good).unwrap();
    v["regions"][3]["kind"] = json!("hologram");
    v["regions"][5] = json!(17);
    v["title"]["by"] = json!(["not", "text"]);
    let s = Sheet::from_json(&v.to_string()).unwrap();
    assert_eq!(s.regions.len(), 28);
    assert_eq!(s.name, "Damaged");
    // Duplicate and zero ids are renumbered.
    v = serde_json::from_str(&good).unwrap();
    v["regions"][1]["id"] = json!(1);
    v["regions"][2]["id"] = json!(0);
    v["next_id"] = json!(0);
    invariants(&Sheet::from_json(&v.to_string()).unwrap());
    assert!(Sheet::from_json(r#"{"format": 99}"#).unwrap_err().contains("newer"));
    assert!(Sheet::from_json("[1, 2]").is_err());
    assert!(Sheet::from_json("").is_err());
}

#[test]
fn speed_gate_large_sheet() {
    let t = std::time::Instant::now();
    let mut d = Doc::new(Sheet::new("Big"));
    for k in 0..2000 { d.apply(Op::Insert { at: k, kind: Kind::Math, text: format!("x{k} = {k} kN*m"), data: Default::default() }).unwrap(); }
    let s = Sheet::from_json(&d.s.json()).unwrap();
    assert_eq!(s.regions.len(), 2000);
    let limit = if cfg!(debug_assertions) { 20.0 } else { 3.0 };
    assert!(t.elapsed().as_secs_f64() < limit, "2,000 inserts and a round trip took {:?}", t.elapsed());
}

#[test]
fn random_text_never_panics_the_parser_or_evaluator() {
    let mut r = Rng(0xDA7A_CA1C);
    let pieces: [&str; 40] = ["x", "y", "=", "+", "-", "*", "/", "^", "(", ")", ",", "..", "1", "0", "2.5", "1e308", "-1e-308", "m", "kg", "s", "°C", "°F", "kN*m", "m^3/h",
        "sqrt(", "sin(", "if(", "max(", "f(", "check ", "solve ", "plot ", " for x in ", "<=", ">", "σ", "_", "²", "%", " "];
    let mut texts: Vec<String> = (0..3000).map(|_| (0..1 + r.below(12)).map(|_| pieces[r.below(pieces.len())]).collect()).collect();
    texts.extend((0..1000).map(|_| r.text(b"xy=+-*/^().,0123456789 me<>_!$#[]{}\\\"'", 24)));
    for chunk in texts.chunks(8) {
        let mut s = Sheet::new("fuzz");
        s.regions.push(Region { id: 1, kind: Kind::Math, text: "f(x) = x^2".into(), ..Default::default() });
        for (i, t) in chunk.iter().enumerate() {
            let _ = crate::parse::statement(t, &[]);
            s.regions.push(Region { id: i as u32 + 2, kind: if t.starts_with("check") { Kind::Check } else { Kind::Math }, text: t.clone(), ..Default::default() });
        }
        let o = crate::eval::run(&s);
        assert_eq!(o.regions.len(), s.regions.len());
        for g in &o.regions {
            if let Some(e) = &g.error { assert!(!e.msg.is_empty() && e.from <= e.to && e.to <= 200, "{e:?}"); }
        }
    }
}

#[test]
fn evaluation_speed_gate() {
    let mut s = Sheet::new("Big");
    s.regions.push(Region { id: 1, kind: Kind::Math, text: "x0 = 1 m".into(), ..Default::default() });
    for k in 1..1500 { s.regions.push(Region { id: k + 1, kind: Kind::Math, text: format!("x{k} = x{} * 1.001 + 2 mm", k - 1), ..Default::default() }); }
    s.regions.push(Region { id: 9000, kind: Kind::Math, text: "v = 0, 0.002 .. 100".into(), ..Default::default() });
    s.regions.push(Region { id: 9001, kind: Kind::Math, text: "w = sum(sqrt(v)*2)".into(), ..Default::default() });
    let t = std::time::Instant::now();
    let o = crate::eval::run(&s);
    assert_eq!(o.errors, 0);
    let limit = if cfg!(debug_assertions) { 10.0 } else { 1.0 };
    assert!(t.elapsed().as_secs_f64() < limit, "1,500 lines took {:?}", t.elapsed());
}

/// Undo keeps whole copies of the sheet: with large pictures it keeps fewer steps (at least 10), not gigabytes.
#[test]
fn undo_memory_is_bounded_with_pictures() {
    let mut s = Sheet::new("Photos");
    for id in 1..=2 { s.regions.push(Region { id, kind: Kind::Image, data: json!({ "src": format!("data:image/jpeg;base64,{}", "A".repeat(7 << 20)) }), ..Default::default() }); }
    s.regions.push(Region { id: 3, kind: Kind::Math, text: "x = 1".into(), ..Default::default() });
    s.next_id = 4;
    let mut d = Doc::new(s);
    for k in 0..30 { d.apply(Op::Set { id: 3, field: "text".into(), value: json!(format!("x = {k}")) }).unwrap(); }
    let mut n = 0;
    while d.can_undo() { d.undo(); n += 1; }
    assert_eq!(n, 18, "14 MB of pictures a step: the 256 MB budget keeps 18 steps");
    // A sheet without pictures keeps its 30 steps.
    let mut d = Doc::new(lines(&["x = 1"]));
    for k in 0..30 { d.apply(Op::Set { id: 1, field: "text".into(), value: json!(format!("x = {k}")) }).unwrap(); }
    let mut n = 0;
    while d.can_undo() { d.undo(); n += 1; }
    assert_eq!(n, 30);
}

fn lines(ls: &[&str]) -> Sheet {
    let mut s = Sheet::new("Limits");
    for (i, l) in ls.iter().enumerate() { s.regions.push(Region { id: i as u32 + 1, kind: Kind::Math, text: (*l).into(), ..Default::default() }); }
    s
}

/// A function tree that doubles its work at each level (2³⁰ calls) and a loop over a long vector stop at the line's time;
/// the lines below still work; past the sheet's time the rest are stopped too. A panic stops only its own line.
#[test]
fn slow_lines_stop_and_the_rest_works_out() {
    use std::time::{Duration, Instant};
    let f = crate::eval::Fmt { digits: 4, eng: false, us: false, polar: false, exact: false };
    let mut ls: Vec<String> = vec!["f_1(x) = x + 1".into()];
    for k in 2..=30 { ls.push(format!("f_{k}(x) = f_{}(x) + f_{}(x)", k - 1, k - 1)); }
    ls.extend(["y = f_30(1)".into(), "plot f_30(q) for q in 0 .. 1".into(), "z = 2 m".into()]);
    let s = lines(&ls.iter().map(|x| x.as_str()).collect::<Vec<_>>());
    let t = Instant::now();
    let (o, _) = crate::eval::run_limited(&s, &f, Duration::from_millis(300), Duration::from_secs(60));
    assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
    let n = o.regions.len();
    for g in &o.regions[n - 3..n - 1] { assert!(g.error.as_ref().unwrap().msg.starts_with("This line took more than 5 seconds"), "{:?}", g.error); }
    assert_eq!(o.regions[n - 1].result, "2 m");
    // The sheet's own limit: the slow line uses it up, and the lines after it say so.
    let (o, _) = crate::eval::run_limited(&s, &f, Duration::from_secs(60), Duration::from_millis(300));
    assert!(o.regions[n - 3].error.as_ref().unwrap().msg.contains("sheet took more than 20 seconds"));
    assert!(o.regions[n - 1].error.as_ref().unwrap().msg.starts_with("Not worked out"));
    // A loop of 100,000 rounds over a vector of 100,000 values.
    let s = lines(&["x = 1 .. 100000", "s = 0", "w = 3"]);
    let mut s2 = s.clone();
    s2.regions[1] = Region { id: 2, kind: Kind::Program, text: "s = 0\nfor i in 1 .. 100000\ns = s + sum(x)\nend".into(), ..Default::default() };
    let (o, _) = crate::eval::run_limited(&s2, &f, Duration::from_millis(300), Duration::from_secs(60));
    assert!(o.regions[1].error.as_ref().unwrap().msg.starts_with("This line took"), "{:?}", o.regions[1].error);
    assert_eq!(o.regions[2].result, "3");
    // A bug that panics shows on its own line.
    let o = crate::eval::run(&lines(&["a = 1", "b = test_panic(a)", "c = a + 1"]));
    assert!(o.regions[1].error.as_ref().unwrap().msg.contains("internal error"));
    assert_eq!((o.regions[0].result.as_str(), o.regions[2].result.as_str()), ("1", "2"));
    // Nothing the panicking line left half done reaches the lines below: x is still 5, not the 1 given to f.
    let o = crate::eval::run(&lines(&["x = 5", "f(x) = test_panic(x)", "y = f(1)", "z = x", "w = test_panic(2)", "v = z + 1"]));
    assert!(o.regions[2].error.as_ref().unwrap().msg.contains("internal error") && o.regions[4].error.as_ref().unwrap().msg.contains("internal error"));
    assert_eq!((o.regions[3].result.as_str(), o.regions[5].result.as_str()), ("5", "6"));
    // Functions nested more than 40 deep say so once, without a name for each level.
    let mut ls: Vec<String> = vec!["g_1(x) = x + 1".into()];
    for k in 2..=44 { ls.push(format!("g_{k}(x) = g_{}(x) + 1", k - 1)); }
    ls.push("y = g_44(1)".into());
    let o = crate::eval::run(&lines(&ls.iter().map(|x| x.as_str()).collect::<Vec<_>>()));
    let m = &o.regions.last().unwrap().error.as_ref().unwrap().msg;
    assert!(m.contains("more than 40 deep") && m.matches("g_").count() == 1, "{m}");
}

/// The calls of the sheet's own functions on one line are limited too (release builds: in debug the time limit comes first).
#[test]
#[cfg_attr(debug_assertions, ignore)]
fn function_calls_on_a_line_are_limited() {
    let mut ls: Vec<String> = vec!["f_1(x) = x + 1".into()];
    for k in 2..=24 { ls.push(format!("f_{k}(x) = f_{}(x) + f_{}(x)", k - 1, k - 1)); }
    ls.push("y = f_24(1)".into());
    let o = crate::eval::run_limited(&lines(&ls.iter().map(|x| x.as_str()).collect::<Vec<_>>()), &crate::eval::Fmt { digits: 4, eng: false, us: false, polar: false, exact: false }, std::time::Duration::from_secs(60), std::time::Duration::from_secs(60)).0;
    assert!(o.regions.last().unwrap().error.as_ref().unwrap().msg.starts_with("The functions on this line were called more than 5,000,000 times"));
}

/// A random expression from the grammar: numbers with units, names, operators, functions, brackets.
fn random_expr(r: &mut Rng, depth: u32) -> String {
    const UNITS: [&str; 15] = ["zu", "m", "mm", "kg", "s", "N", "kN*m", "m^3/h", "MPa", "°C", "°F", "K", "rpm", "W/(m^2*K)", "%"];
    const NUMS: [&str; 10] = ["0", "1", "2.5", "-3", "1e-9", "1e9", "1e300", "1e-300", "0.0001", "42"];
    const FUNCS: [&str; 43] = ["median", "var", "sort", "gamma", "fact", "eig", "eigvecs", "transpose", "inv", "det", "norm", "rows", "cols", "lsolve", "dot", "cross", "sqrt", "sin", "cos", "ln", "log", "exp", "abs", "min", "max", "round", "sum", "mean", "len", "if", "hypot", "f", "re", "im", "arg", "conj", "polar", "par", "db", "cosh", "simplify", "expand", "factor"];
    // Complex values and units after brackets (0.1.8).
    const CX: [&str; 13] = ["4j", "-2.5j V", "(1 + 2j) Ω", "j", "1e300j", "(a) m", "0j", "2i kN*m", "(b - 1j) mA", "10 Ω∠30°", "5/_-45 deg", "2*pi*50 Hz", "a∠a"];
    // Vectors and matrices (0.2.4), well and badly formed.
    // Water, steam and gas properties (0.2.6), with good, odd and missing arguments.
    const FLUID: [&str; 12] = ["water_h(20 °C, 1 bar)", "water_T(1 bar, a)", "water_x(10 bar, 2000 kJ/kg)", "water_rho(a, b)", "water_cp(374 °C, 220.64 bar)", "water_psat(v)",
        "gas_cp(air, a)", "gas_rho(CO2, 1e9 K, 1e-300 Pa)", "gas_mu(He, 1 K)", "water_s(1e-300 Pa, 1e300 kJ/kg)", "water_h(1 bar, 1e-9)", "gas_cp(zz, 300 K)"];
    const MAT: [&str; 14] = ["det(identity(50)*1 W)", "transpose(v)*v", "[1, 2]", "[[1, 2], [3, 4]]", "[[2, 1], [1, 3]] kN/m", "M", "M[1, 2]", "M[2]", "[[1], [2, 3]]", "[a, 2 m]", "[]", "identity(3)", "M^-1", "[[1e300, 0], [0, 1e-300]]"];
    // Dynamic systems (0.2.11): transfer functions well and badly formed, stable and not.
    const DYN: [&str; 14] = ["poles(tf)", "step(tf, b*1 s)", "step(H, v*1 s)", "overshoot(H)", "pm(H)", "gm(tf)", "zeros(H)", "settling(tf)", "impulse(H, 1e300 s)", "wn(H)", "dcgain(f)", "step(tf, 1e-300 s, 3 N)", "poles(zz)", "zeta(H)"];
    // Signal processing (0.2.12): samples of every kind, rates and cut-offs good and bad.
    const SIG: [&str; 16] = ["fft(v)", "spectrum(v*1 V)", "freqs(v, 1 kHz)", "fpeak(v, 1e-300 s)", "rms(v*a)", "std(v)", "thd(v, 1 kHz, 50 Hz)", "lowpass(v, 1 kHz, 499 Hz, 10)",
        "highpass(v, 1e9 Hz, 1e-9 Hz)", "filter([1, 2], [1, 0.5], v)", "movmean(v, 1e9)", "conv(v, v)", "trapz(v, v)", "hann(b)", "ifft(fft(v*1j))", "spectrum([])"];
    // Pumps and fluids (0.2.13): pipe flow, orifice plates, specific speeds, with good and odd values.
    const FLOWS: [&str; 12] = ["fdarcy(b*1e5, 0.001)", "pipe_dp(v*1 m^3/s, 0.1 m, 100 m, 0 m, 1000 kg/m^3, 1e-300 Pa*s)", "pipe_q(1e300 Pa, 1 m, 1e-300 m, 0.1 mm, 1 kg/m^3, 1 Pa*s)",
        "fhead(a*1 m^2/s, a, a, 0 m, 1e-6 m^2/s)", "ns(1 m^3/s, a, 1450 rpm)", "nss(v*1 m^3/s, 1 m, 50 Hz)", "orifice_C(b/5, 1e9, 1 m)", "orifice_eps(0.5, 1 Pa, 1e-300 Pa, 1.4)",
        "orifice_m(60 mm, 100 mm, v*1 kPa, 1000 kg/m^3, 0.001 Pa*s)", "orifice_m(a, a, 1 Pa, 1 kg/m^3, 1 Pa*s, 1 Pa, 0)", "wavespeed(2 GPa, 1000 kg/m^3, a, 1e-300 m, 200 GPa)", "fdarcy(1e300, 0.49)"];
    // Process and heat transfer (0.2.14): exchangers and correlations at and beyond their ranges.
    const HEAT: [&str; 12] = ["eff_counter(b, 1)", "eff_shell(v, 0.5)", "eff_cross(1e300, 1e-300)", "ntu_counter(0.999999, 1)", "ntu_shell(v/4, 1)", "lmtd(a/(1 m)*1 K, 1 K)",
        "lmtd_F(150 °C, 90 °C, 30 °C, v*1 K)", "nu_dittus(1e300, 5)", "nu_gnielinski(b*1e4, 0.7)", "nu_cyl(1e-300, 1e300)", "nu_hcyl(v, 0.7)", "erfc(b*1e10)"];
    // Electrical (0.2.15): cables, faults and phasors with good and odd values.
    const ELEC: [&str; 12] = ["r_cu(a, 1e-300 m^2, 20 °C)", "r_al(v*1 m, 240 mm^2, 1e300 K)", "vdrop3(b*1 A, a, 1 mΩ/m, 0 mΩ/m, 0.9)", "q_pfc(1 kW, 1e-300, 1)",
        "z_tr(400 V, 1e-300 VA, 6 %)", "isc3(400 V, (1e-300 + 1e-300j) Ω)", "ipeak(1 kA, (1 + 0j) Ω)", "s_min(v*1 A, 1 s, 115)", "symcomp(1 V, 1j V, (b + 1j) V)",
        "phases(1e300 V, 1e300 V, 1e300 V)", "l_line(a, 1e-300 m)", "n_sync(v*1 Hz, 4)"];
    // Mechanical and structural (0.2.16): stress, fatigue, columns, cylinders, bearings and gears at odd values.
    const MECH: [&str; 12] = ["vonmises(v*1 MPa, 1e300 Pa, a/(1 m)*1 MPa)", "principal(1 MPa, -1e300 MPa, 0 Pa)", "goodman(v*1 MPa, 1 MPa, 1e-300 Pa, 1 MPa)", "gerber(0 MPa, 0 MPa, 1 MPa, 1 MPa)",
        "buckling(1 Pa, 1e-300 m^4, 1 m^2, a, b, 1 Pa)", "lame_hoop(1 MPa, 1e300 Pa, 1 mm, 2 mm, 1.5 mm)", "press_fit(a, 50 mm, 0 mm, 100 mm, 1 Pa)", "l10_ball(1 kN, 1e-300 N, 1 rpm)",
        "l10_roller(v*1 kN, 1 kN, 1 Hz)", "lewis_Y(b*10)", "lewis(1 kN, a, 1 mm, 400)", "tresca(v*1 Pa, v*1 Pa, v*1 Pa)"];
    // HVAC (0.2.17): moist air at and beyond its ranges.
    const AIR: [&str; 12] = ["psy_w(v*10 °C, 0.5)", "psy_w(20 °C, b, 1 Pa)", "psy_rh(20 °C, v/100)", "psy_dew(v/1000)", "psy_wb(-90 °C, 1e-6)", "psy_wb(199 °C, 1e300)",
        "psy_h(1e300 K, 0.01)", "psy_v(20 °C, v, 1e7 Pa)", "psy_rho(a/(1 m)*1 K, 0.01)", "psy_t(1e300 J/kg, 0.01)", "psy_pws(v*1 K)", "deq_rect(a, 1e-300 m)"];
    // Calculus (0.2.18): integrals and derivatives of odd functions over odd ranges, and roots.
    const CALC: [&str; 10] = ["integral(x^2*a, x, 0, b)", "integral(1/x, x, -1, 1)", "integral(v, x, 0, 1)", "integral(sin(1/x), x, 1e-3, 1)", "derivative(abs(x)*a, x, 0, 4)",
        "derivative(1e300*x^4, x, 1e300, 2)", "derivative(sqrt(x), x, 0)", "polyroots(v)", "polyroots([1e300, 1e-300, 1])", "integral(f(x), x, -1e300, 1e300)"];
    if depth == 0 || r.below(4) == 0 {
        return match r.below(15) { 14 => CALC[r.below(10)].into(), 13 => AIR[r.below(12)].into(), 12 => MECH[r.below(12)].into(), 11 => ELEC[r.below(12)].into(), 10 => HEAT[r.below(12)].into(), 9 => FLOWS[r.below(12)].into(), 8 => SIG[r.below(16)].into(), 7 => DYN[r.below(14)].into(), 6 => FLUID[r.below(12)].into(), 5 => MAT[r.below(14)].into(), 4 => CX[r.below(13)].into(), 0 => NUMS[r.below(10)].into(), 1 => format!("{} {}", NUMS[r.below(10)], UNITS[r.below(15)]), 2 => ["a", "b", "v", "g", "pi", "zz"][r.below(6)].into(), _ => format!("({})", random_expr(r, depth.saturating_sub(1))) };
    }
    match r.below(4) {
        0 | 1 => format!("{} {} {}", random_expr(r, depth - 1), ["+", "-", "*", "/", "^", "<=", ">"][r.below(7)], random_expr(r, depth - 1)),
        2 => { let f = FUNCS[r.below(43)]; let n = if f == "if" { 3 } else if matches!(f, "min" | "max" | "round" | "hypot" | "polar" | "par" | "lsolve" | "dot" | "cross") { 2 } else { 1 }; format!("{f}({})", (0..n).map(|_| random_expr(r, depth - 1)).collect::<Vec<_>>().join(", ")) }
        _ => format!("-{}", random_expr(r, depth - 1)),
    }
}

#[test]
fn random_expressions_never_panic() {
    let mut r = Rng(0x5EED_CA1C_0001);
    for round in 0..600 {
        let mut s = Sheet::new("fuzz");
        let mut push = |kind: Kind, text: String, data: serde_json::Value| { let id = s.regions.len() as u32 + 1; s.regions.push(Region { id, kind, text, data, ..Default::default() }); };
        push(Kind::Math, "a = 2 m".into(), json!(null));
        push(Kind::Math, "b = 3".into(), json!(null));
        push(Kind::Math, "v = 0, 0.5 .. 3".into(), json!(null));
        push(Kind::Math, "f(x) = x^2 + b".into(), json!(null));
        push(Kind::Math, "M = [[4, -1], [-1, 4]] kN/m".into(), json!(null));
        push(Kind::Math, "tf(s) = 1/(s^2 + 0.1*s + 1)".into(), json!(null));
        let h = ["1/(s + 1)", "(s^2 + 1e9*s)/(s^3 + 2*s^2 + 1e-9)", "s^25", "1/(s - 1)", "0", "(1e300*s + 1)/(s + 1e-300)", "H(s)", "1/(s^2 + 1)", "tf(s)/(1 + tf(s))", "1/s^20"];
        let k = r.below(11);
        push(Kind::Math, if k < 10 { format!("H(s) = {}", h[k]) } else { format!("H(s) = 1/(s + {})", random_expr(&mut r, 2)) }, json!(null));
        push(Kind::Math, ["unit zu = 2.5 m", "unit zu = 0 m", "unit m = 1 ft", "unit zu = a*b"][round % 4].into(), json!(null));
        if round % 5 == 0 {
            let cell = |r: &mut Rng| [json!("1"), json!("2 m"), json!(""), json!("x"), json!(3), json!(null), json!("1e400")][r.below(7)].clone();
            let rows: Vec<serde_json::Value> = (0..r.below(5)).map(|_| json!([cell(&mut r), cell(&mut r)])).collect();
            push(Kind::Table, String::new(), json!({ "cols": [{ "name": "c1", "unit": (["", "m", "zz", "°C"][r.below(4)]) }, { "name": "c2", "formula": (["", "c1*2", "c1 +", "sum(c1)"][r.below(4)]) }], "rows": rows }));
        }
        // A program (0.2.5): random lines, blocks sometimes left open or closed twice, a function sometimes.
        if round % 2 == 0 {
            let mut t = String::from(["", "pf(x) =\n", "pg(x, y) =\n"][r.below(3)]);
            for _ in 0..r.below(9) {
                let line = match r.below(10) {
                    0 => format!("if {} > {}", random_expr(&mut r, 2), random_expr(&mut r, 1)),
                    1 => format!("for k in {} .. {}", random_expr(&mut r, 1), random_expr(&mut r, 1)),
                    2 => format!("while {} < {}", random_expr(&mut r, 2), random_expr(&mut r, 1)),
                    3 => "else".into(),
                    4 => "end".into(),
                    5 => "break".into(),
                    6 => format!("return {}", random_expr(&mut r, 2)),
                    7 => format!("for k in {}", random_expr(&mut r, 1)),
                    _ => format!("p{} = {}", r.below(3), random_expr(&mut r, 3)),
                };
                t.push_str(&format!("{}{line}\n", " ".repeat(r.below(3))));
            }
            if r.below(2) == 0 { t.push_str("end"); }
            if !t.contains('\n') { t.push('\n'); }
            push(Kind::Program, t, json!(null));
            push(Kind::Math, format!("pf({}) + pg(1, 2) + p0", random_expr(&mut r, 1)), json!(null));
        }
        for _ in 0..8 {
            let e = random_expr(&mut r, 4);
            let text = match r.below(7) {
                0 => format!("check {e} <= {}", random_expr(&mut r, 2)),
                1 if r.below(2) == 0 => format!("solve {e} = {}, x - y = {} for x = {}, y = {}", random_expr(&mut r, 2), random_expr(&mut r, 1), random_expr(&mut r, 1), random_expr(&mut r, 1)),
                1 if r.below(4) == 0 => format!("ode x' = {} for t in {} .. {} from x = {}", ["-x/(2 s)", "x^2/(1 m*s)", "-x*b/(1 s)", "a/(1 s)", "sin(x/(1 m))*1 m/s"][r.below(5)], ["0", "1 s", "a"][r.below(3)], ["5 s", "1e9 s", "0 s", "b"][r.below(4)], random_expr(&mut r, 1)),
                1 if r.below(3) == 0 => format!("fit ff(x) = {e} to {}, {}{}", ["v", "[1, 2, 3] m", "a", "[0, 1, 2]"][r.below(4)], ["[3, 2, 1]", "v", "[1, 2] s", "v*2"][r.below(4)], [" for a = 1 m, zz = 2", " for zz", ""][r.below(3)]),
                1 => format!("solve {e} = {} for x in {} .. {}", random_expr(&mut r, 2), random_expr(&mut r, 1), random_expr(&mut r, 1)),
                2 if r.below(3) == 0 => format!("{} {e} for x in {} .. {}", ["minimize", "maximize"][r.below(2)], random_expr(&mut r, 1), random_expr(&mut r, 1)),
                2 if r.below(2) == 0 => format!("{} {e} + x^2 for x = {}, y = {}{}", ["minimize", "maximize"][r.below(2)], random_expr(&mut r, 1), random_expr(&mut r, 1),
                    [" with x + y <= 1", " with x >= y, x*y = 2", " with x > 1e300", ""][r.below(4)]),
                // A contour plot (0.2.28): any value over two ranges, which may clash, be empty or not finite.
                2 if r.below(3) == 0 => format!("contour {e} for x in {} .. {}, {} in {} .. {}", ["0", "1 m", "a", "-1e308"][r.below(4)], random_expr(&mut r, 1), ["y", "x", "b"][r.below(3)], ["0", "1 s", "b"][r.below(3)], random_expr(&mut r, 1)),
                2 => format!("plot {e} for x in {} .. {}{}", ["0", "1 Hz", "a"][r.below(3)], random_expr(&mut r, 1), [" log", ""][r.below(2)]),
                3 if r.below(3) == 0 => format!("w{} = {}((x + {e})^{} / (x - 1))", r.below(5), ["simplify", "expand", "factor"][r.below(3)], r.below(5)),
                3 => format!("w{} = {e}  # note", r.below(5)),
                4 => format!("v{} = {} .. {}", r.below(3), random_expr(&mut r, 1), random_expr(&mut r, 1)),
                // A parameter study (0.2.27) over an input above, or a name that is not one.
                5 => format!("study {e}, w{} for {} in {}", r.below(5), ["a", "b", "x", "v0", "zz"][r.below(5)],
                    ["1 .. 2", "[1, 2] m", "a .. 2*a", "0, 1e-300 .. 1", "[]", "1 m, 2 m .. 3 m", "[[1, 2], [3, 4]]"][r.below(7)]),
                _ => format!("{e} ="),
            };
            let kind = if text.starts_with("check") { Kind::Check } else { Kind::Math };
            push(kind, text, json!(null));
        }
        for us in [false, true] {
            let o = crate::eval::run_with(&s, &crate::eval::Fmt { digits: [2, 4, 10][round % 3], eng: round % 7 == 0, us, polar: round % 5 == 0, exact: round % 3 == 0 });
            assert_eq!(o.regions.len(), s.regions.len());
            for g in &o.regions {
                assert!(g.result.len() < 2000 && g.latex.len() < 20_000, "{}", g.latex);
                if let Some(e) = &g.error { assert!(!e.msg.is_empty() && e.from <= e.to); }
                if let Some(p) = &g.plot { assert!(p.series.iter().all(|s| s.ys.len() == p.xs.len())); }
                if let Some(t) = &g.table { assert!(t.cols.iter().all(|c| c.cells.len() == t.rows), "{:?}", t); }
                if let Some(c) = &g.contour { assert!(c.z.len() == c.xs.len() * c.ys.len() && c.lines.len() == c.levels.len() && c.lines.iter().all(|l| l.len() % 4 == 0 && l.iter().all(|v| v.is_finite()))); }
            }
        }
    }
}

#[test]
fn units_latex_and_numbers_never_panic() {
    let mut r = Rng(77);
    for _ in 0..20_000 {
        let t = r.text("m/^*()23-ksNPaW°CF·²³µΩ%h_ ".as_bytes(), 14);
        if let Ok(u) = crate::units::parse(&t) { assert!(u.factor.is_finite() || u.factor == 0.0, "{t}"); }
        let _ = crate::latex::unit(&crate::units::pretty(&t));
        let _ = crate::units::system(&t);
    }
    let specials = [0.0, -0.0, f64::MIN_POSITIVE, 5e-324, 1e-300, 1e-12, 0.999_999_5, 999_999.5, 1e21, f64::MAX, -f64::MAX, f64::NAN, f64::INFINITY, -1e-7];
    for x in specials.iter().copied().chain((0..20_000).map(|_| f64::from_bits(r.next()))) {
        for d in [2, 4, 10] { for eng in [false, true] {
            let (t, l) = crate::eval::fmt_num(x, d, eng);
            assert!(!t.is_empty() && !l.is_empty() && t.len() < 60, "{x:e} → {t}");
        } }
    }
}

#[test]
fn damaged_tables_and_pictures_open_and_work_out() {
    let mut r = Rng(9);
    let good = json!({ "format": 1, "name": "T", "regions": [
        { "id": 1, "kind": "table", "text": "", "data": { "cols": [{ "name": "Q", "unit": "m^3/h" }, { "name": "H", "unit": "m", "formula": "" }], "rows": [["0", "60"], ["50", "55"]] } },
        { "id": 2, "kind": "image", "text": "caption", "data": { "src": "data:image/png;base64,AAAA", "width": 60 } },
        { "id": 3, "kind": "math", "text": "x = interp(25 m^3/h, Q, H)" } ] }).to_string();
    for n in 0..3000 {
        let mut b = good.clone().into_bytes();
        for _ in 0..1 + r.below(4) { let i = r.below(b.len()); b[i] = b"{}[]\",:0x-9\\ "[r.below(13)]; }
        if n % 4 == 0 { b.truncate(r.below(b.len())); }
        if let Ok(s) = Sheet::from_json(&String::from_utf8_lossy(&b)) { let o = crate::eval::run(&s); assert_eq!(o.regions.len(), s.regions.len()); }
    }
}

#[test]
fn saving_is_atomic_and_opening_has_limits() {
    let dir = std::env::temp_dir().join(format!("datum-calc-hardening-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.dcalc");
    let mut d = Doc::new(Sheet::new("A"));
    d.apply(Op::Insert { at: 0, kind: Kind::Math, text: "x = 1 m".into(), data: json!(null) }).unwrap();
    d.save(&path, false).unwrap();
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["a.dcalc"], "no temporary file is left behind");
    let before = std::fs::read_to_string(&path).unwrap();
    // A save that cannot happen (the target is a folder) leaves no partial file and changes nothing.
    assert!(d.save(&dir, false).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    assert_eq!(Doc::open(&path).unwrap().s, d.s);
    // Bytes that are not UTF-8 are replaced, so the rest of the sheet still opens.
    let mut b = before.clone().into_bytes();
    let i = before.find("x = 1 m").unwrap();
    b[i + 4] = 0xFF;
    std::fs::write(&path, &b).unwrap();
    assert_eq!(Doc::open(&path).unwrap().s.regions.len(), 1);
    // A huge file is refused without reading it.
    let big = dir.join("big.dcalc");
    std::fs::File::create(&big).unwrap().set_len(65_000_000).unwrap();
    assert!(Doc::open(&big).err().unwrap_or_default().contains("never that large"));
    // Edits that would exceed the limits fail and change nothing; a file beyond them is cut to them.
    assert!(d.apply(Op::Set { id: 1, field: "text".into(), value: json!("x".repeat(20_001)) }).is_err());
    assert!(d.apply(Op::Set { id: 1, field: "data".into(), value: json!({ "rows": vec![json!([]); 2001] }) }).is_err());
    let mut v: serde_json::Value = serde_json::from_str(&before).unwrap();
    v["regions"][0]["text"] = json!("é".repeat(15_000));
    v["regions"][0]["data"] = json!({ "src": "x".repeat(9_000_000), "cols": vec![json!({}); 80] });
    let s = Sheet::from_json(&v.to_string()).unwrap();
    assert!(s.regions[0].text.len() <= 20_000 && s.regions[0].data["src"].is_null() && s.regions[0].data["cols"].as_array().unwrap().len() == 50);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_pack_survives_saving_and_damage() {
    let mut r = Rng(31);
    for p in crate::packs::PACKS.iter().chain([&crate::packs::GETTING_STARTED]) {
        let s = Sheet::from_json(p.json).unwrap();
        assert_eq!(Sheet::from_json(&s.json()).unwrap(), s, "{} round-trips", p.id);
        for n in 0..300 {
            let mut b = p.json.as_bytes().to_vec();
            for _ in 0..1 + r.below(5) { let i = r.below(b.len()); b[i] = b"{}[]\",:0-9x\\ m^/*"[r.below(17)]; }
            if n % 5 == 0 { b.truncate(r.below(b.len())); }
            if let Ok(s) = Sheet::from_json(&String::from_utf8_lossy(&b)) { assert_eq!(crate::eval::run(&s).regions.len(), s.regions.len()); }
        }
    }
}

#[test]
fn damaged_material_regions_never_panic() {
    // A material region's data as a damaged or hand-edited file might hold it.
    let datas = [
        json!(null), json!(7), json!("steel"), json!({ "id": 5 }), json!({ "id": "steel-s355", "name": 3 }), json!({ "id": "steel-s355", "name": "s", "pick": [1] }),
        json!({ "id": "x", "name": "m", "mat": { "props": { "E": [1e308, 1e308, "s"], "rho": ["a", 2, "s"], "sy": [-1, null, "s"] } } }),
        json!({ "name": "m", "mat": { "name": "", "props": { "E": [1e300, -1e300, ""], "tm": [-1e6, 1e9, "s"], "zz": [1, 2, "s"] } } }),
        json!({ "id": "steel-s355", "name": "averyveryverylongnamethatgoesonandon" }), json!({ "id": "steel-s355", "name": "ü_ß" }),
    ];
    for (k, d) in datas.into_iter().enumerate() {
        let mut s = Sheet::new("m");
        s.regions.push(Region { id: 1, kind: Kind::Material, data: d, ..Default::default() });
        s.regions.push(Region { id: 2, kind: Kind::Math, text: "E_m =".into(), ..Default::default() });
        for us in [false, true] {
            let o = crate::eval::run_with(&s, &crate::eval::Fmt { digits: 4, eng: false, us, polar: false, exact: k % 2 == 0 });
            assert_eq!(o.regions.len(), 2);
        }
    }
}

#[test]
fn water_properties_never_panic_or_hang() {
    // Random states, inside and far outside the formulation, through every entry: finite results or a message.
    let mut r = Rng(0x57EA_0F1F_0097);
    let pick = |r: &mut Rng, lo: f64, hi: f64| lo * (hi / lo).powf(r.below(10_001) as f64 / 10_000.0);
    let t0 = std::time::Instant::now();
    for _ in 0..4000 {
        let (t, p) = (pick(&mut r, 100.0, 3000.0), pick(&mut r, 1.0, 2e8));
        if let Ok(s) = crate::fluids::tp(t, p) {
            assert!(s.rho.is_finite() && s.h.is_finite() && s.s.is_finite() && s.rho > 0.0, "{t} {p}");
            if s.t <= 1173.15 { assert!(crate::fluids::mu(s.rho, s.t).is_finite() && crate::fluids::k(&s).is_finite(), "{t} {p}"); }
        }
        let h = [-1e6, 0.0, 1e5, 2e6, 3e6, 8e6, f64::NAN][r.below(7)] + r.below(1000) as f64 * 1e3;
        let _ = crate::fluids::p_and(p, h, r.below(2));
        let _ = crate::fluids::tx(t, r.below(13) as f64 / 10.0 - 0.1);
        let _ = crate::fluids::px(p, 0.5);
        let _ = crate::fluids::sat(t);
    }
    let limit = if cfg!(debug_assertions) { 30.0 } else { 3.0 };
    assert!(t0.elapsed().as_secs_f64() < limit, "{:?}", t0.elapsed());
}

#[test]
fn pasted_text_never_panics() {
    // Random cells, separators, quotes, units and line ends through the table reader: a table or a message.
    let mut r = Rng(0x7AB1_E1A5_0007);
    let bits = ["1", "-2,5", "3.25e3", "\"a,b\"", "\"\"", "Q (m3/h)", "H [m]", "x (furlongs)", "é", "∞", "", " ", "1e999", "(", "]", "m3", "kg/m3", "NaN", "\u{feff}"];
    let seps = ["\t", ";", ",", " ", "\"", "\r\n", "\n", "\r"];
    for _ in 0..3000 {
        let n = r.below(60);
        let t: String = (0..n).map(|_| if r.below(3) == 0 { seps[r.below(8)] } else { bits[r.below(19)] }).collect();
        if let Ok(v) = crate::tabin::parse(&t, r.below(2) == 0) {
            let w = v["cols"].as_array().unwrap().len();
            assert!(w <= 50 && v["rows"].as_array().unwrap().iter().all(|row| row.as_array().unwrap().len() == w), "{t:?}");
        }
    }
}

#[test]
fn every_function_with_extreme_arguments_never_panics() {
    // Every function and operator, with arguments of every kind: zero, huge, tiny, negative, complex, temperatures, true/false,
    // matrices, one-entry and long vectors and a blank table cell. Each gives a finite value or an error, never a panic or NaN.
    use crate::eval;
    const POOL: [&str; 30] = ["2", "0", "-1", "1e308", "1e-308", "0.5", "300 K", "20 degC", "-300 degC", "1 bar", "2 m", "-2 m", "50 Hz", "0 Hz", "400 V", "(0.1 + 0.2j) ohm", "1j",
        "100 MPa", "1450 rpm", "30 deg", "(1 < 2)", "[[1, 2], [3, 4]]", "[[1, 2], [2, 4]]", "[1, 2, 3]", "[1 m, 2 m]", "tb", "e1", "xs", "sig", "G"];
    let pre = ["G(s) = 10/(s^2 + 2*s + 10)", "t = 0 s, 0.125 ms .. 7.875 ms", "sig = sin(2*pi*1 kHz*t)", "xs = [1, 2, 3, 4]", "e1 = [5]"];
    let mut sigs: Vec<&str> = eval::FUNCTIONS.iter().chain(eval::FLUID_FUNCTIONS.iter()).map(|f| f.0).collect();
    for m in [&crate::dynsys::FUNCTIONS[..], &crate::signal::FUNCTIONS[..], &crate::pipeflow::FUNCTIONS[..], &crate::heat::FUNCTIONS[..], &crate::electrical::FUNCTIONS[..],
        &crate::mechanical::FUNCTIONS[..], &crate::hvac::FUNCTIONS[..], &crate::calculus::FUNCTIONS[..]] { sigs.extend(m.iter().map(|f| f.0)); }
    sigs.extend(["+(a, b)", "-(a, b)", "*(a, b)", "/(a, b)", "^(a, b)", "<(a, b)", "==(a, b)"]);
    let mut r = Rng(0x2545_F491_4F6C_DD1D);
    for sig in sigs {
        let (name, args) = sig.split_once('(').unwrap();
        let arity = args.split(',').count();
        for _ in 0..25 {
            let n = (arity + r.below(3)).saturating_sub(1).max(1);
            let a: Vec<&str> = (0..n).map(|_| POOL[r.below(POOL.len())]).collect();
            let e = if name.len() <= 2 && !name.chars().any(|c| c.is_alphanumeric()) { format!("({}) {name} ({})", a[0], a[1.min(n - 1)]) } else { format!("{name}({})", a.join(", ")) };
            let mut s = Sheet::new("x");
            for (i, l) in pre.iter().enumerate() { s.regions.push(Region { id: 10 + i as u32, kind: Kind::Math, text: l.to_string(), ..Default::default() }); }
            s.regions.push(Region { id: 30, kind: Kind::Table, data: json!({ "cols": [{ "name": "ta" }, { "name": "tb" }], "rows": [["1", "2"], ["2", ""]] }), ..Default::default() });
            s.regions.push(Region { id: 1, kind: Kind::Math, text: format!("y = {e}"), ..Default::default() });
            let o = eval::run(&s);
            let rg = o.regions.last().unwrap();
            let low = rg.result.to_lowercase();
            assert!(rg.error.is_some() || !(low.contains("nan") || low.contains("inf")), "{e} = {}", rg.result);
        }
    }
}
