// Accuracy probe: cases on stdin as "### id" followed by sheet lines; prints y in SI units at full precision.
use datum_core::{eval, sheet::{Kind, Region, Sheet}};
use std::io::Read;
fn main() {
    let mut inp = String::new();
    std::io::stdin().read_to_string(&mut inp).unwrap();
    let f = eval::Fmt { digits: 4, eng: false, us: false, polar: false, exact: false };
    for case in inp.split("### ").filter(|c| !c.trim().is_empty()) {
        let mut lines = case.lines();
        let id = lines.next().unwrap().trim();
        let mut s = Sheet::new("a");
        for (i, l) in lines.filter(|l| !l.trim().is_empty()).enumerate() {
            s.regions.push(Region { id: i as u32 + 1, kind: if l.starts_with("check") { Kind::Check } else { Kind::Math }, text: l.replace("\\n", "\n"), ..Default::default() });
        }
        let (o, env) = eval::run_env(&s, &f);
        let errs: Vec<String> = o.regions.iter().filter_map(|r| r.error.as_ref().map(|e| e.msg.clone())).collect();
        match env.vars.get("y") {
            Some(v) if errs.is_empty() => println!("{id}\tOK\t{}\t{}", v.v.iter().map(|x| format!("{x:.17e}")).collect::<Vec<_>>().join(","), v.im.iter().map(|x| format!("{x:.17e}")).collect::<Vec<_>>().join(",")),
            _ => println!("{id}\tERR\t{}", errs.join(" | ")),
        }
    }
}
