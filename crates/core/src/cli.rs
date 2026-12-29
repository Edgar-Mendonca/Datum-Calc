//! The command line (0.3.7): sheets checked and exported without the window, for batch files and CI.
//! `check` works each sheet out and lists its checks; it exits 0 when every check passes and no line has an error,
//! 1 when one does not, and 2 when a file cannot be read or the command is not understood.
use crate::eval::{self, SheetOut};
use crate::sheet::{Kind, Sheet};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const HELP: &str = "Datum Calc on the command line

  dcalc check SHEET.dcalc [MORE.dcalc …] [--quiet]
      Works each sheet out and lists its checks (PASS, FAIL, NOT WORKED OUT) and the lines with errors.
      Exit code: 0 when every check passes and no line has an error, 1 otherwise, 2 when a file cannot be read.
      --quiet prints only each sheet's summary.

  dcalc export SHEET.dcalc OUT.docx
      Writes the sheet as a Word document (plots are drawn by the window, so this one leaves them out).

  dcalc export SHEET.dcalc OUT.xlsx   (or OUT.csv)
      Writes each table and study of the sheet as a workbook (or CSV file); with more than one, the files are
      named OUT - title.xlsx.

  dcalc --version
  dcalc help
";

/// Whether the arguments ask for the command line rather than the window (a .dcalc path alone opens the window).
pub fn is_command(args: &[String]) -> bool {
    matches!(args.first().map(|a| a.as_str()), Some("check" | "export" | "help" | "--help" | "-h" | "/?" | "--version" | "-V"))
}

/// Runs a command; what it prints goes to `out`, and the result is the exit code.
pub fn run(args: &[String], out: &mut dyn Write) -> i32 {
    let mut say = |t: String| { let _ = writeln!(out, "{t}"); };
    match args.first().map(|a| a.as_str()) {
        Some("check") => {
            let quiet = args.iter().any(|a| a == "--quiet" || a == "-q");
            let files: Vec<&String> = args[1..].iter().filter(|a| !a.starts_with("--") && *a != "-q").collect();
            if files.is_empty() { say("dcalc check: name at least one sheet, such as dcalc check pump.dcalc".into()); return 2; }
            let mut code = 0;
            for f in files {
                match open(Path::new(f)) {
                    Err(e) => { say(format!("{f}: {e}")); code = 2; }
                    Ok((s, notes)) => {
                        let o = eval::run(&s);
                        for t in report(f, &s, &o, &notes, quiet) { say(t); }
                        if !o.summary.ok && code == 0 { code = 1; }
                    }
                }
            }
            code
        }
        Some("export") => {
            let (Some(src), Some(dst)) = (args.get(1), args.get(2)) else { say("dcalc export: give the sheet and the file to write, such as dcalc export pump.dcalc pump.docx".into()); return 2; };
            let (s, notes) = match open(Path::new(src)) { Ok(x) => x, Err(e) => { say(format!("{src}: {e}")); return 2; } };
            for n in &notes { say(format!("{src}: note: {n}")); }
            let o = eval::run(&s);
            match export(&s, &o, Path::new(dst)) {
                Ok(written) => { for w in written { say(format!("Wrote {}", w.display())); } 0 }
                Err(e) => { say(format!("dcalc export: {e}")); 2 }
            }
        }
        Some("--version" | "-V") => { say(format!("Datum Calc {}", env!("CARGO_PKG_VERSION"))); 0 }
        Some("help" | "--help" | "-h" | "/?") => { say(HELP.trim_end().into()); 0 }
        _ => { say(HELP.trim_end().into()); 2 }
    }
}

/// A sheet from its file, with notes on what a damaged file lost.
fn open(path: &Path) -> Result<(Sheet, Vec<String>), String> {
    if !path.exists() { return Err("there is no such file".into()); }
    crate::sheet::Doc::open_report(path).map(|(d, notes)| (d.s, notes))
}

/// What `check` prints for a sheet: its notes, each check, the lines with errors, and the engine's summary.
pub fn report(file: &str, s: &Sheet, o: &SheetOut, notes: &[String], quiet: bool) -> Vec<String> {
    let mut v: Vec<String> = notes.iter().map(|n| format!("{file}: note: {n}")).collect();
    if !quiet {
        for (i, (r, x)) in s.regions.iter().zip(&o.regions).enumerate() {
            let line = i + 1;
            let hid = if r.hide { " (hidden in print)" } else { "" };
            if eval::is_check(r) {
                let text = eval::split_note(&r.text).0.trim();
                v.push(match (&x.check, &x.error) {
                    (_, Some(e)) => format!("{file}:{line}: NOT WORKED OUT  {text}{hid}: {}", e.msg),
                    (Some(c), None) => format!("{file}:{line}: {}  {text}{hid}  ({} {} {}{})", if c.pass { "PASS" } else { "FAIL" }, c.lhs, sym(&c.op), c.rhs, c.ratio.map(|q| format!(", ratio {q:.2}")).unwrap_or_default()),
                    (None, None) => format!("{file}:{line}: NOT WORKED OUT  {text}{hid}"),
                });
            } else if let Some(e) = &x.error {
                if !matches!(r.kind, Kind::Text | Kind::Image) { v.push(format!("{file}:{line}: error  {}: {}", r.text.lines().next().unwrap_or("").trim(), e.msg)); }
            }
        }
    }
    v.push(format!("{file}: {}", o.summary.text));
    v
}

fn sym(op: &str) -> &str { match op { "<=" => "≤", ">=" => "≥", "!=" => "≠", "==" => "=", o => o } }

/// Writes the sheet to `dst`: a .docx, or each table and study as .xlsx or .csv.
fn export(s: &Sheet, o: &SheetOut, dst: &Path) -> Result<Vec<PathBuf>, String> {
    let ext = dst.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let write = |p: &Path, b: &[u8]| std::fs::write(p, b).map_err(|e| format!("could not write {}: {e}", p.display()));
    match ext.as_str() {
        "docx" => { write(dst, &crate::docx::document(s, o, &Default::default()))?; Ok(vec![dst.to_path_buf()]) }
        "xlsx" | "csv" => {
            let tables: Vec<(String, &eval::TableOut)> = s.regions.iter().zip(&o.regions).filter_map(|(r, x)| {
                let t = x.table.as_ref().filter(|t| !t.cols.is_empty())?;
                let title = if !r.text.trim().is_empty() && r.kind == Kind::Table { r.text.trim().to_string() } else if r.kind == Kind::Table { "Table".into() } else { "Study".into() };
                Some((title, t))
            }).collect();
            if tables.is_empty() { return Err("this sheet has no table or study to write".into()); }
            let one = tables.len() == 1;
            let stem = dst.with_extension("");
            let mut done = vec![];
            for (k, (title, t)) in tables.iter().enumerate() {
                let safe: String = title.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect::<String>().trim().chars().take(60).collect();
                let p = if one { dst.to_path_buf() } else { PathBuf::from(format!("{} - {}{}.{ext}", stem.display(), safe, if tables.iter().filter(|x| &x.0 == title).count() > 1 { format!(" {}", k + 1) } else { String::new() })) };
                let bytes = if ext == "xlsx" { crate::xlsx::write(t, title) } else { crate::xlsx::csv(t).into_bytes() };
                write(&p, &bytes)?;
                done.push(p);
            }
            Ok(done)
        }
        _ => Err(format!("{} is not a .docx, .xlsx or .csv file", dst.display())),
    }
}
