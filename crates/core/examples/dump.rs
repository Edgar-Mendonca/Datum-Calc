//! Writes the fixture the UI tests run against: a small sheet as the shell's `state` command returns it.
//! cargo run -q -p datum-core --example dump > tests_ui/fixture.json
use datum_core::{eval, Doc, Kind, Op, Sheet};

fn main() {
    // With a pack id (and "us"), dump that pack instead: cargo run --example dump -- shaft us
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(mut s) = args.first().and_then(|id| datum_core::packs::sheet(id)) {
        if args.iter().any(|a| a == "us") { s.units = "US".into(); }
        if args.iter().any(|a| a == "numbers") { s.subst = true; }
        let state = serde_json::json!({ "sheet": s, "calc": eval::run(&s), "path": null, "dirty": false, "undo": false, "redo": false, "rev": 1 });
        println!("{}", serde_json::json!({ "state": state, "packs": datum_core::packs::cards() }));
        return;
    }
    let mut d = Doc::new(Sheet::new("Pump power"));
    let rows: [(Kind, &str, &str); 11] = [
        (Kind::Text, "Pump power and motor size", "heading"),
        (Kind::Math, "Q = 120 m^3/h", "input"),
        (Kind::Math, "H = 45 m", "input"),
        (Kind::Math, "rho = 1000 kg/m^3", "input"),
        (Kind::Math, "eta = 0.75", "input"),
        (Kind::Math, "P = rho*g*Q*H/eta", ""),
        (Kind::Math, "P_motor = 22 kW", ""),
        (Kind::Check, "check P <= P_motor", ""),
        (Kind::Math, "x = P + Q", ""),
        (Kind::Plot, "plot P*Q_/Q for Q_ in 0 m^3/h .. 150 m^3/h", ""),
        (Kind::Text, "Ref: any fluid mechanics textbook (hydraulic power)", "ref"),
    ];
    for (k, (kind, text, style)) in rows.into_iter().enumerate() {
        d.apply(Op::Insert { at: k, kind, text: text.into(), data: Default::default() }).unwrap();
        d.apply(Op::Set { id: d.s.regions[k].id, field: "style".into(), value: style.into() }).unwrap();
    }
    d.apply(Op::Title { field: "project".into(), value: "Cooling water upgrade".into() }).unwrap();
    d.apply(Op::Title { field: "number".into(), value: "CALC-001".into() }).unwrap();
    // A table and a picture before the reference.
    let at = d.s.regions.len() - 1;
    let table = serde_json::json!({ "cols": [{ "name": "Q_d", "unit": "m^3/h", "formula": "" }, { "name": "H_d", "unit": "m", "formula": "" }, { "name": "P_d", "unit": "kW", "formula": "rho*g*Q_d*H_d" }], "rows": [["0", "60"], ["50", "55"], ["100", "40"]] });
    let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    d.apply(Op::Insert { at, kind: Kind::Table, text: "Pump curve".into(), data: table }).unwrap();
    d.apply(Op::Insert { at: at + 1, kind: Kind::Image, text: "Free-body diagram".into(), data: serde_json::json!({ "src": png, "width": 40 }) }).unwrap();
    let state = serde_json::json!({ "sheet": d.s, "calc": eval::run(&d.s), "path": null, "dirty": false, "undo": true, "redo": false, "rev": d.rev() });
    // The AC circuit pack in polar form with its numbers: complex results drawn in the window (0.1.8).
    let mut ac = datum_core::packs::sheet("ac-circuit").expect("the AC pack opens");
    (ac.polar, ac.subst) = (true, true);
    let ac = serde_json::json!({ "sheet": ac, "calc": eval::run(&ac), "path": null, "dirty": false, "undo": false, "redo": false, "rev": 1 });
    // The RC filter pack: Bode plots on a log frequency axis (0.1.11).
    let rc = datum_core::packs::sheet("rc-filter").expect("the RC pack opens");
    let rc = serde_json::json!({ "sheet": rc, "calc": eval::run(&rc), "path": null, "dirty": false, "undo": false, "redo": false, "rev": 1 });
    // Exact maths with View › Fractions on (0.2.0), a matrix (0.2.4), a program (0.2.5) and properties (0.2.6).
    let mut alg = Sheet::new("Algebra");
    for (k, t) in ["expand((x+1)^2)", "factor(2*x^2 - x - 1)", "y = expand((x+1)^3)", "factor(y)", "a = 1/3", "simplify((x^2 - 1)/(x - 1))", "K = [[2, -1], [-1, 2]] kN/m", "u = lsolve(K, [10, 0] kN)"].iter().enumerate() {
        alg.regions.push(datum_core::Region { id: k as u32 + 1, kind: Kind::Math, text: t.to_string(), ..Default::default() });
    }
    alg.regions.push(datum_core::Region { id: 9, kind: Kind::Program, text: "s = 0\nfor i in 1 .. 10\n  if i > 4\n    break\n  end\n  s = s + i\nend".into(), ..Default::default() });
    alg.regions.push(datum_core::Region { id: 10, kind: Kind::Math, text: "h_1 = water_h(400 °C, 40 bar)".into(), ..Default::default() });
    alg.regions.push(datum_core::Region { id: 11, kind: Kind::Math, text: "c_p = gas_cp(CO2, 500 K)".into(), ..Default::default() });
    // Dynamic systems (0.2.11): a transfer function, its poles and its step response.
    for (id, kind, t) in [(12, Kind::Math, "G(s) = 4/(s^2 + 2*s + 4)"), (13, Kind::Math, "p_G = poles(G)"), (14, Kind::Plot, "plot step(G, t) for t in 0 s .. 5 s")] {
        alg.regions.push(datum_core::Region { id, kind, text: t.into(), ..Default::default() });
    }
    // Signal processing (0.2.12): samples, a dominant frequency.
    for (id, t) in [(15, "t_s = 0 s, 1 ms .. 99 ms"), (16, "x_s = sin(2*pi*50 Hz*t_s)"), (17, "f_p = fpeak(x_s, 1 kHz)")] {
        alg.regions.push(datum_core::Region { id, kind: Kind::Math, text: t.into(), ..Default::default() });
    }
    // Pumps and fluids (0.2.13): a pressure drop.
    alg.regions.push(datum_core::Region { id: 18, kind: Kind::Math, text: "Δp_f = pipe_dp(120 m^3/h, 154 mm, 200 m, 0.045 mm, 998 kg/m^3, 1 cP)".into(), ..Default::default() });
    // Process and heat transfer (0.2.14): an effectiveness.
    alg.regions.push(datum_core::Region { id: 19, kind: Kind::Math, text: "ε_x = eff_counter(1, 0.5)".into(), ..Default::default() });
    // Electrical (0.2.15): a short-circuit current.
    alg.regions.push(datum_core::Region { id: 20, kind: Kind::Math, text: "I_sc = isc3(400 V, (2 + 9j) mΩ)".into(), ..Default::default() });
    // Mechanical and structural (0.2.16): a von Mises stress.
    alg.regions.push(datum_core::Region { id: 21, kind: Kind::Math, text: "σ_v = vonmises(100 MPa, -50 MPa, 40 MPa)".into(), ..Default::default() });
    // HVAC (0.2.17): a humidity ratio and its dew point.
    alg.regions.push(datum_core::Region { id: 22, kind: Kind::Math, text: "T_d = psy_dew(psy_w(32 °C, 50 %))".into(), ..Default::default() });
    // Calculus (0.2.18): an integral drawn as ∫.
    alg.regions.push(datum_core::Region { id: 23, kind: Kind::Math, text: "I_x = integral(x^2, x, 0, 3)".into(), ..Default::default() });
    // A contour plot (0.2.28).
    alg.regions.push(datum_core::Region { id: 24, kind: Kind::Plot, text: "contour x^2 + y^2 for x in -2 .. 2, y in -2 .. 2".into(), ..Default::default() });
    alg.next_id = 24;
    alg.exact = true;
    let alg = serde_json::json!({ "sheet": alg, "calc": eval::run(&alg), "path": null, "dirty": false, "undo": false, "redo": false, "rev": 1 });
    // A material region (0.2.1): S355 as "steel", used by the lines below.
    let mut mat = Sheet::new("Materials");
    mat.regions.push(datum_core::Region { id: 1, kind: Kind::Material, data: serde_json::json!({ "id": "steel-s355", "name": "steel", "pick": "typical" }), ..Default::default() });
    for (k, t) in ["sigma = 200 MPa", "check sigma <= sigma_y_steel/1.1", "m = rho_steel*0.5 m^3"].iter().enumerate() {
        mat.regions.push(datum_core::Region { id: k as u32 + 2, kind: if t.starts_with("check") { Kind::Check } else { Kind::Math }, text: t.to_string(), ..Default::default() });
    }
    mat.next_id = 5;
    let mat = serde_json::json!({ "sheet": mat, "calc": eval::run(&mat), "path": null, "dirty": false, "undo": false, "redo": false, "rev": 1 });
    // Data in and a fit (0.2.7): a table read from text, a fitted curve and the measured points on one plot.
    let tab = datum_core::tabin::parse("Q (m3/h)\tH [m]\n0\t50.3\n40\t46.5\n80\t37.4\n120\t20.9\n160\t-1\n", true).unwrap_or_default();
    let mut fit = Sheet::new("Fit");
    fit.regions.push(datum_core::Region { id: 1, kind: Kind::Table, text: "Pump curve".into(), data: serde_json::json!({ "cols": tab["cols"], "rows": tab["rows"] }), ..Default::default() });
    fit.regions.push(datum_core::Region { id: 2, kind: Kind::Math, text: "fit H_f(q) = a + b*q + c*q^2 to Q, H".into(), ..Default::default() });
    fit.regions.push(datum_core::Region { id: 3, kind: Kind::Plot, text: "plot H_f(q), points(Q, H) for q in 0 m^3/h .. 170 m^3/h".into(), ..Default::default() });
    fit.regions.push(datum_core::Region { id: 4, kind: Kind::Math, text: "ode y'' = -y/(0.01 s^2) for t in 0 .. 1 s from y = 1 cm, y' = 0".into(), ..Default::default() });
    fit.next_id = 5;
    let fit = serde_json::json!({ "sheet": fit, "calc": eval::run(&fit), "path": null, "dirty": false, "undo": false, "redo": false, "rev": 1 });
    // Folding, hiding and export (0.2.10): a folded heading over a line, a line hidden in print, a plot.
    let mut ex = Sheet::new("Export");
    let rows: [(Kind, &str, &str, bool, bool); 7] = [
        (Kind::Text, "Folded part", "heading", true, false), (Kind::Math, "a_fold = 2 m", "", false, false), (Kind::Plot, "plot 2*x for x in 0 .. 1", "", false, false),
        (Kind::Text, "Shown part", "heading", false, false), (Kind::Math, "b = 3 m", "", false, false),
        (Kind::Math, "secret = 99 kg", "", false, true), (Kind::Plot, "plot b*x for x in 0 .. 2", "", false, false),
    ];
    for (k, (kind, text, style, fold, hide)) in rows.into_iter().enumerate() {
        ex.regions.push(datum_core::Region { id: k as u32 + 1, kind, text: text.into(), style: style.into(), fold, hide, ..Default::default() });
    }
    ex.next_id = 8;
    let ex = serde_json::json!({ "sheet": ex, "calc": eval::run(&ex), "path": null, "dirty": false, "undo": false, "redo": false, "rev": 1 });
    let mut tabin = tab.clone();
    tabin["caption"] = "pump".into();
    // A value above a plot and a contour, before and after an edit (0.2.28): both draw again.
    let stale = |k: &str| {
        let mut s = Sheet::new("Redraw");
        for (id, kind, t) in [(1, Kind::Math, format!("k = {k}")), (2, Kind::Plot, "plot k*x for x in 0 .. 1".into()), (3, Kind::Plot, "contour k*x*y for x in 0 .. 1, y in 0 .. 1".into())] {
            s.regions.push(datum_core::Region { id, kind, text: t, ..Default::default() });
        }
        serde_json::json!({ "sheet": s, "calc": eval::run(&s), "path": null, "dirty": false, "undo": false, "redo": false, "rev": 1 })
    };
    let redraw = serde_json::json!([stale("1"), stale("-1")]);
    // A slider on an input (0.2.29).
    let mut sl = Sheet::new("Slider");
    for (id, t, data) in [(1, "Q = 120 m^3/h", serde_json::json!({ "slider": { "lo": 50, "hi": 150, "step": 5 } })), (2, "P = 1000 kg/m^3*g*Q*30 m", serde_json::Value::Null)] {
        sl.regions.push(datum_core::Region { id, kind: Kind::Math, text: t.into(), data, ..Default::default() });
    }
    // A summary of checks with a hidden failing check and one that cannot be worked out (0.2.33).
    let mut sm = Sheet::new("Checks");
    for (id, kind, t, hide) in [(1, Kind::Math, "P = 10 kW", false), (2, Kind::Check, "check P <= 20 kW", false), (3, Kind::Check, "check P <= 5 kW", true), (4, Kind::Check, "check P <= qq", false)] {
        sm.regions.push(datum_core::Region { id, kind, text: t.into(), hide, ..Default::default() });
    }
    sm.ui = serde_json::json!({ "print": { "summary": true } });
    let summary = serde_json::json!({ "sheet": sm, "calc": eval::run(&sm), "path": null, "dirty": false, "undo": false, "redo": false, "rev": 1 });
    let slider = serde_json::json!({ "sheet": sl, "calc": eval::run(&sl), "path": null, "dirty": false, "undo": false, "redo": false, "rev": 1 });
    println!("{}", serde_json::json!({ "state": state, "packs": datum_core::packs::cards(), "ac": ac, "rc": rc, "alg": alg, "redraw": redraw, "slider": slider, "summary": summary, "mat": mat, "fit": fit, "tabin": tabin, "ex": ex, "lists": { "units": datum_core::units::list(), "aliases": datum_core::units::ALIASES, "constants": eval::CONSTANTS.to_vec(), "groups": datum_core::function_groups(), "functions": datum_core::function_groups().iter().flat_map(|g| g.1.iter()).copied().collect::<Vec<_>>() } }));
}
