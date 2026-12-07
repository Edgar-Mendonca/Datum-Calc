// Limits probe: cases on stdin as "### id" then sheet lines (a line starting "@prog " is a program, \n between its lines);
// each runs with a time limit and prints its time, last result and errors. Release build:
// cargo run -q --release -p datum-core --example hang -- 30 < tools/limits/cases.txt
use datum_core::{eval, sheet::{Kind, Region, Sheet}};
use std::io::Read;
use std::time::{Duration, Instant};
fn main() {
    let mut inp = String::new();
    std::io::stdin().read_to_string(&mut inp).unwrap();
    let limit: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(10);
    for case in inp.split("### ").filter(|c| !c.trim().is_empty()) {
        let mut lines = case.lines();
        let id = lines.next().unwrap().trim().to_string();
        let mut s = Sheet::new("a");
        for (i, l) in lines.filter(|l| !l.trim().is_empty()).enumerate() {
            let kind = if l.starts_with("check") { Kind::Check } else if l.starts_with("plot") { Kind::Plot } else if l.starts_with("solve") { Kind::Solve } else if l.starts_with("@prog ") { Kind::Program } else { Kind::Math };
            s.regions.push(Region { id: i as u32 + 1, kind, text: l.trim_start_matches("@prog ").replace("\\n", "\n"), ..Default::default() });
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let t0 = Instant::now();
        std::thread::spawn(move || { let o = eval::run(&s); let _ = tx.send(o); });
        match rx.recv_timeout(Duration::from_secs(limit)) {
            Ok(o) => {
                let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.chars().take(90).collect())).collect();
                let last = o.regions.last().map(|r| r.result.chars().take(60).collect::<String>()).unwrap_or_default();
                println!("{id:<14} {:>7.2}s  {}  {}", t0.elapsed().as_secs_f64(), if o.regions.is_empty() { "NO REGIONS (panic?)".into() } else { last }, errs.join(" | "));
            }
            Err(_) => { println!("{id:<14} TIMEOUT >{limit}s"); std::process::exit(2); }
        }
    }
}
