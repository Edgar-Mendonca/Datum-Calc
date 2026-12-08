// Error-message probe: cases on stdin as "### id" then sheet lines (as in hang.rs); prints each line that has an error
// or a warning, the part of the line the error marks in [brackets], and the message, for reading by eye.
// cargo run -q -p datum-core --example errs < tools/errors/cases.txt
use datum_core::{eval, sheet::{Kind, Region, Sheet}};
use std::io::Read;
fn main() {
    let mut inp = String::new();
    std::io::stdin().read_to_string(&mut inp).unwrap();
    for case in inp.split("### ").filter(|c| !c.trim().is_empty()) {
        let mut lines = case.lines();
        let id = lines.next().unwrap().trim().to_string();
        let mut s = Sheet::new("a");
        for (i, l) in lines.filter(|l| !l.trim().is_empty()).enumerate() {
            let kind = if l.starts_with("check") { Kind::Check } else if l.starts_with("plot") { Kind::Plot } else if l.starts_with("solve") { Kind::Solve } else if l.starts_with("@prog ") { Kind::Program } else { Kind::Math };
            s.regions.push(Region { id: i as u32 + 1, kind, text: l.trim_start_matches("@prog ").replace("\\n", "\n"), ..Default::default() });
        }
        let o = eval::run(&s);
        println!("### {id}");
        for (r, x) in s.regions.iter().zip(&o.regions) {
            if let Some(e) = &x.error {
                let t = &r.text;
                let (a, b) = (e.from.min(t.len()), e.to.min(t.len()).max(e.from.min(t.len())));
                let marked = if t.is_char_boundary(a) && t.is_char_boundary(b) { format!("{}[{}]{}", &t[..a], &t[a..b], &t[b..]) } else { t.clone() };
                println!("  {marked}\n    ✗ {}", e.msg);
            } else if !x.warn.is_empty() {
                println!("  {}  = {}\n    ⚠ {}", r.text, x.result, x.warn);
            }
        }
    }
}
