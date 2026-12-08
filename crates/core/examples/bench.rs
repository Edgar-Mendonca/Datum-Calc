// Speed probe: each pack worked out (median of 7 runs) and the size of what the window receives after an edit.
// cargo run -q --release -p datum-core --example bench
use datum_core::{eval, packs};
use std::time::Instant;

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] }

fn main() {
    // `bench big`: every pack in one sheet, as the window's state (for timing the window with tests_ui).
    if std::env::args().nth(1).as_deref() == Some("big") {
        let mut s = datum_core::Sheet::new("Big");
        for p in &packs::PACKS { for mut r in packs::sheet(p.id).unwrap().regions { r.id = s.regions.len() as u32 + 1; s.regions.push(r); } }
        s.next_id = s.regions.len() as u32 + 1;
        let t = Instant::now();
        let calc = eval::run(&s);
        eprintln!("{} regions worked out in {:.1} ms", s.regions.len(), t.elapsed().as_secs_f64() * 1e3);
        println!("{}", serde_json::json!({ "state": { "sheet": s, "calc": calc, "path": null, "dirty": false, "undo": false, "redo": false, "rev": 1 } }));
        return;
    }
    let mut rows = vec![];
    for id in packs::PACKS.iter().map(|p| p.id).chain(["getting-started"]) {
        let s = packs::sheet(id).unwrap();
        let t = median((0..7).map(|_| { let t = Instant::now(); let _ = eval::run(&s); t.elapsed().as_secs_f64() * 1e3 }).collect());
        let o = eval::run(&s);
        let size = serde_json::to_string(&s).unwrap().len() + serde_json::to_string(&o).unwrap().len();
        rows.push((t, id, size));
    }
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let total: f64 = rows.iter().map(|r| r.0).sum();
    for (t, id, size) in &rows { println!("{t:8.2} ms  {:>8} B  {id}", size); }
    println!("total {total:.1} ms");
}
