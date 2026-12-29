//! Datum Calc desktop shell: owns the open sheet, files, options and recovery, and talks to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod update;

use datum_core::{eval, Doc, Op, Sheet};
use serde::{Deserialize, Serialize};
use std::{path::{Path, PathBuf}, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Options {
    /// Minutes between recovery saves; 0 turns them off.
    autosave: u32,
    /// Offer beta (pre-release) versions in Check for updates.
    beta: bool,
    /// auto, light or dark.
    theme: String,
    /// Reopen the last sheet at start.
    open_last: bool,
    /// Defaults for new sheets: unit system (SI or US), significant figures, paper.
    units: String,
    digits: u8,
    paper: String,
    /// Defaults for the title block of new sheets: the company's own, saved from a sheet's title block (0.2.9).
    company: String,
    by: String,
    logo: String,
    client: String,
    checked: String,
    /// Number format: "auto" (plain, engineering above 1e6) or "eng" (always engineering).
    number: String,
    /// Text size of the window in percent (0.2.25): 100, 112, 125 or 150.
    text_size: u16,
    /// Preferred units for new sheets (0.2.32), such as bar and gn.
    prefer: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self { autosave: 5, beta: false, theme: "auto".into(), open_last: false, units: "SI".into(), digits: 4, paper: "A4".into(), company: String::new(), by: String::new(), logo: String::new(), client: String::new(), checked: String::new(), number: "auto".into(), text_size: 100, prefer: vec![] }
    }
}

struct App {
    doc: Doc,
    opts: Options,
    /// This window's recovery name, and the lock it holds on `<id>.lock` while it runs.
    id: String,
    _lock: Option<std::fs::File>,
}

struct St(Mutex<App>);

impl St {
    /// The open sheet. A command that panicked must not lock every later one out, so a poisoned lock is reused.
    fn lock(&self) -> std::sync::MutexGuard<'_, App> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
}
type R<T> = Result<T, String>;

/// What the window needs after every change: the sheet and the file state.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Out {
    sheet: Sheet,
    /// The sheet worked out: results, maths, checks, errors and variables.
    calc: eval::SheetOut,
    path: Option<String>,
    dirty: bool,
    undo: bool,
    redo: bool,
    rev: u64,
    /// What could not be read as it was when the file opened (0.2.34): the window shows it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notes: Vec<String>,
}

fn out(a: &App) -> Out { worked_out(unworked(a)) }

/// What the window gets, before the sheet is worked out: taken under the lock, worked out after it is released, so the
/// lock is never held through a long calculation.
fn unworked(a: &App) -> (Out, eval::Fmt) {
    let d = &a.doc;
    let f = eval::Fmt { digits: d.s.digits, eng: a.opts.number == "eng", us: d.s.units == "US", polar: d.s.polar, exact: d.s.exact };
    (Out { sheet: d.s.clone(), calc: Default::default(), path: d.path.as_ref().map(|p| p.display().to_string()), dirty: d.dirty, undo: d.can_undo(), redo: d.can_redo(), rev: d.rev(), notes: vec![] }, f)
}
fn worked_out((mut o, f): (Out, eval::Fmt)) -> Out { o.calc = eval::run_with(&o.sheet, &f); o }

fn today() -> String { chrono::Local::now().format("%d-%b-%Y").to_string() }

/// A new sheet gets the user's defaults for units, paper and the title block.
fn fresh(a: &App, mut s: Sheet) -> Sheet {
    let o = &a.opts;
    s.units = o.units.clone();
    s.digits = o.digits;
    s.page.paper = o.paper.clone();
    // Each saved preference on its own: one that is no longer a unit is left out, not the rest with it.
    s.prefer = datum_core::units::prefer_check(&o.prefer.iter().filter(|u| datum_core::units::prefer_check(std::slice::from_ref(*u)).is_ok()).cloned().collect::<Vec<_>>()).unwrap_or_default();
    title_defaults(a, s)
}

/// The company's title block, date and revision on a new sheet whose own fields are empty (a template keeps its
/// units, figures and paper; only this part is filled in).
fn title_defaults(a: &App, mut s: Sheet) -> Sheet {
    let o = &a.opts;
    if s.title.company.is_empty() { s.title.company = o.company.clone(); }
    if s.title.by.is_empty() { s.title.by = o.by.clone(); }
    if s.title.logo.is_empty() { s.title.logo = o.logo.clone(); }
    if s.title.client.is_empty() { s.title.client = o.client.clone(); }
    if s.title.checked.is_empty() { s.title.checked = o.checked.clone(); }
    if s.title.date.is_empty() { s.title.date = today(); }
    if s.title.rev.is_empty() { s.title.rev = "A".into(); }
    s.normalize();
    s
}

fn dir(app: &AppHandle, data: bool) -> Option<PathBuf> {
    let d = if data { app.path().app_data_dir() } else { app.path().app_config_dir() }.ok()?;
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

#[tauri::command]
fn state(st: State<St>) -> Out { out(&st.lock()) }

// Edits, undo and redo run off the window's thread (async), so a slow sheet does not stop the window; the window sends
// them one at a time, in order (`serial` in store.ts).
#[tauri::command(async)]
fn apply(st: State<'_, St>, op: Op) -> R<Out> {
    let u = { let mut a = st.lock(); a.doc.apply(op)?; unworked(&a) };
    Ok(worked_out(u))
}

/// A slider being dragged (0.2.29): the sheet worked out with the edit, which is not made (no undo step, nothing to save).
#[tauri::command(async)]
fn preview(st: State<'_, St>, op: Op) -> R<Out> {
    let ((mut u, f), q) = { let a = st.lock(); (unworked(&a), a.doc.preview(op)) };
    u.sheet = q?;
    Ok(worked_out((u, f)))
}

#[tauri::command(async)]
fn history(st: State<'_, St>, redo: bool) -> Out {
    let u = { let mut a = st.lock(); if redo { a.doc.redo() } else { a.doc.undo() } unworked(&a) };
    worked_out(u)
}

#[tauri::command]
fn new_sheet(st: State<St>) -> Out {
    let mut a = st.lock();
    let s = fresh(&a, Sheet::new("Calc1"));
    a.doc = Doc::new(s);
    out(&a)
}

/// The calc packs for File › New from pack.
#[tauri::command]
fn packs() -> Vec<datum_core::packs::Card> { datum_core::packs::cards() }

#[tauri::command]
fn new_from_pack(st: State<St>, id: String) -> R<Out> {
    let s = datum_core::packs::sheet(&id).ok_or("That calc pack is not in this version.")?;
    let mut a = st.lock();
    let mut s = fresh(&a, s);
    s.units = "SI".into();
    a.doc = Doc::new(s);
    Ok(out(&a))
}

/// File › Export › Document: the sheet as a .docx with editable equations; the window gives its plots as PNG pictures
/// (region id, data URL, width, height).
#[tauri::command]
async fn export_docx(app: AppHandle, st: State<'_, St>, plots: Vec<(u32, String, u32, u32)>, name: String) -> R<Option<String>> {
    let (s, o) = { let a = st.lock(); let s = a.doc.s.clone(); let o = datum_core::eval::run(&s); (s, o) };
    let pics: std::collections::HashMap<u32, datum_core::docx::Picture> = plots.into_iter().filter_map(|(id, src, w, h)| {
        let p = datum_core::docx::picture_from_data_url(&src)?;
        Some((id, datum_core::docx::Picture { w: w.max(1), h: h.max(1), ..p }))
    }).collect();
    let bytes = datum_core::docx::document(&s, &o, &pics);
    let Some(path) = app.dialog().file().add_filter("Document", &["docx"]).set_file_name(&name).blocking_save_file().and_then(|f| f.into_path().ok()).map(|p| with_ext(p, "docx")) else { return Ok(None) };
    std::fs::write(&path, bytes).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
    Ok(Some(path.display().to_string()))
}

/// A template: a sheet saved for starting new ones (0.2.9), kept in the templates folder of the app's settings.
#[derive(serde::Serialize)]
struct Template { id: String, name: String, regions: usize }

fn templates_dir(app: &AppHandle) -> Option<PathBuf> {
    let d = dir(app, false)?.join("templates");
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

/// A template's file from its id: plain letters, digits, - and _ only, so an id cannot reach outside the folder.
fn template_file(app: &AppHandle, id: &str) -> R<PathBuf> {
    if id.is_empty() || id.starts_with('.') || id.contains("..") || !id.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ' | '.')) { return Err("That is not a template.".into()); }
    Ok(templates_dir(app).ok_or("The templates folder cannot be opened.")?.join(format!("{id}.dcalc")))
}

/// The saved templates, by name.
#[tauri::command]
fn templates(app: AppHandle) -> Vec<Template> {
    let Some(d) = templates_dir(&app) else { return vec![] };
    let mut out: Vec<Template> = std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        if p.extension()? != "dcalc" { return None; }
        let id = p.file_stem()?.to_str()?.to_string();
        // One that cannot be read (damaged, or saved by a newer Datum Calc) is listed, and says why when opened.
        Some(match Doc::open(&p) { Ok(d) => Template { id, name: d.s.name.clone(), regions: d.s.regions.len() }, Err(_) => Template { name: format!("{id} (cannot be read here)"), id, regions: 0 } })
    }).collect();
    out.sort_by_key(|t| t.name.to_lowercase());
    out
}

/// Saves the sheet as a template under a name (replacing one of the same name).
#[tauri::command]
fn save_template(app: AppHandle, st: State<St>, name: String) -> R<()> {
    let name = name.trim();
    if name.is_empty() { return Err("Give the template a name.".into()); }
    let base: String = name.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '-' }).collect::<String>().trim_matches('-').chars().take(60).collect();
    let base = if base.is_empty() { "template".to_string() } else { base };
    // Windows keeps device names for itself (CON, AUX, COM1 …).
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&base.to_uppercase().as_str()) || (base.len() == 4 && ["COM", "LPT"].contains(&base[..3].to_uppercase().as_str()) && base.as_bytes()[3].is_ascii_digit());
    let base = if reserved { format!("{base}-template") } else { base };
    // Another name that reads the same as a file (Pump A and Pump-A, or pump on Windows) gets its own file.
    let mut id = base.clone();
    for k in 2.. {
        let f = template_file(&app, &id)?;
        let other = std::fs::read_dir(f.parent().ok_or("The templates folder cannot be opened.")?).into_iter().flatten().flatten()
            .find(|e| e.path().file_stem().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case(&id)))
            .and_then(|e| Doc::open(&e.path()).ok()).map(|d| d.s.name);
        match other { Some(n) if !n.eq_ignore_ascii_case(name) => id = format!("{base}-{k}"), _ => break }
    }
    let mut s = st.lock().doc.s.clone();
    s.name = name.to_string();
    // A template starts each new sheet: no date and the first revision.
    s.title.date.clear();
    s.title.rev = "A".into();
    let mut d = Doc::new(s);
    d.save(&template_file(&app, &id)?, true)
}

/// A new sheet from a template: its regions and title block, with today's date and nothing to save yet.
#[tauri::command]
fn new_from_template(app: AppHandle, st: State<St>, id: String) -> R<Out> {
    let s = Doc::open(&template_file(&app, &id)?)?.s;
    let mut a = st.lock();
    let mut s = title_defaults(&a, s);
    s.name = "Calc1".into();
    // A new sheet starts open for editing, whatever the template had locked.
    s.regions.iter_mut().for_each(|r| r.lock = false);
    a.doc = Doc::new(s);
    Ok(out(&a))
}

#[tauri::command]
fn delete_template(app: AppHandle, id: String) -> R<()> { std::fs::remove_file(template_file(&app, &id)?).map_err(|e| e.to_string()) }

/// A saved file keeps its extension even when the name typed in the save box has none (`pump` → `pump.dcalc`),
/// so Explorer still opens it with Datum Calc.
fn with_ext(path: PathBuf, ext: &str) -> PathBuf {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) { return path; }
    let mut p = path.into_os_string();
    p.push(format!(".{ext}"));
    PathBuf::from(p)
}

fn pick(app: &AppHandle, name: &str, exts: &[&str]) -> Option<PathBuf> {
    app.dialog().file().add_filter(name, exts).blocking_pick_file().and_then(|f| f.into_path().ok())
}

#[tauri::command]
async fn open(app: AppHandle, st: State<'_, St>, path: Option<String>) -> R<Option<Out>> {
    let Some(path) = path.map(PathBuf::from).or_else(|| pick(&app, "Datum Calc", &["dcalc"])) else { return Ok(None) };
    // A file that did not read exactly opens as an unsaved copy, with what was lost or changed (0.2.34).
    let (d, notes) = Doc::open_report(&path)?;
    if notes.is_empty() { remember(&app, &path); }
    let mut a = st.lock();
    a.doc = d;
    let mut o = out(&a);
    o.notes = notes;
    Ok(Some(o))
}

#[tauri::command]
async fn save(app: AppHandle, st: State<'_, St>, as_new: bool, force: Option<bool>) -> R<Option<Out>> {
    let (known, name) = {
        let a = st.lock();
        (a.doc.path.clone().filter(|_| !as_new), a.doc.s.name.clone())
    };
    let path = match known {
        Some(p) => p,
        None => match app.dialog().file().add_filter("Datum Calc", &["dcalc"]).set_file_name(format!("{name}.dcalc")).blocking_save_file() {
            Some(f) => {
                let typed = f.into_path().map_err(|e| e.to_string())?;
                let p = with_ext(typed.clone(), "dcalc");
                // The save box asked about replacing the name typed, not this one.
                if p != typed && p.exists() { return Err(format!("{} already exists. Save again and choose it to replace it.", p.display())); }
                p
            }
            None => return Ok(None),
        },
    };
    let mut a = st.lock();
    if as_new || a.doc.path.is_none() {
        if let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) { a.doc.s.name = stem; }
    }
    // A file changed elsewhere since it was opened: the window asks, then saves again with force (0.2.34).
    a.doc.save(&path, force.unwrap_or(false))?;
    remember(&app, &path);
    if let Some((x, y)) = own_files(&app, &a) { remove_all(&[Some(x), Some(y)]); }
    Ok(Some(out(&a)))
}

/// Saves a file the window made (CSV, SVG, PNG data URL or HTML text).
#[tauri::command]
async fn save_file(app: AppHandle, name: String, data: String) -> R<Option<String>> {
    let ext = name.rsplit('.').next().unwrap_or("txt").to_string();
    let Some(path) = app.dialog().file().add_filter(ext.to_uppercase(), &[&ext]).set_file_name(&name).blocking_save_file().and_then(|f| f.into_path().ok()).map(|p| with_ext(p, &ext)) else { return Ok(None) };
    let bytes = match data.strip_prefix("data:").and_then(|d| d.split_once(";base64,")) {
        Some((_, b64)) => base64_decode(b64)?,
        None => data.into_bytes(),
    };
    std::fs::write(&path, bytes).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
    Ok(Some(path.display().to_string()))
}

fn base64_decode(s: &str) -> R<Vec<u8>> {
    let val = |c: u8| match c { b'A'..=b'Z' => Some(c - b'A'), b'a'..=b'z' => Some(c - b'a' + 26), b'0'..=b'9' => Some(c - b'0' + 52), b'+' => Some(62), b'/' => Some(63), _ => None };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        acc = acc << 6 | val(c).ok_or("The picture data is damaged.")? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

/// A table from pasted text: cells copied from a spreadsheet (tabs) or CSV.
#[tauri::command]
fn table_text(text: String) -> R<serde_json::Value> { datum_core::tabin::parse(&text, true) }

/// A table from a spreadsheet workbook (.xlsx, its first sheet with values), a CSV or a text file, its name as the caption.
#[tauri::command]
async fn import_table(app: AppHandle, path: Option<String>, sheet: Option<String>) -> R<Option<serde_json::Value>> {
    // A path and sheet come back from the window when a workbook has several sheets with values (0.2.34).
    let Some(path) = path.map(PathBuf::from).or_else(|| pick(&app, "Data", &["xlsx", "csv", "txt", "tsv"])) else { return Ok(None) };
    if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > 5_000_000 { return Err("Choose a file smaller than 5 MB.".into()); }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Data").to_string();
    // A workbook: by its name, or a zip file's first bytes (a CSV may start with the letters PK).
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xlsx")) || bytes.starts_with(b"PK\x03\x04") {
        let r = datum_core::xlsx::read_sheet(&bytes, sheet.as_deref())?;
        // Several sheets with values and none chosen: the window asks which.
        if sheet.is_none() && r.sheets.len() > 1 { return Ok(Some(serde_json::json!({ "choose": r.sheets, "path": path.display().to_string() }))); }
        // Split at tabs only: a cell's commas (1,5 or a, b) stay in it.
        let mut v = datum_core::tabin::parse(&r.text, true)?;
        // The caption: a title written above the table, else the file's name (and the sheet's, when it has its own).
        v["caption"] = serde_json::Value::String(if !r.title.is_empty() { r.title.clone() } else if r.sheet.is_empty() || r.sheet.starts_with("Sheet") { stem } else { format!("{stem} – {}", r.sheet) });
        v["source"] = serde_json::json!({ "file": file_name(&path), "sheet": r.sheet, "range": r.range, "formulas": r.formulas, "read": today() });
        return Ok(Some(v));
    }
    // UTF-16 (a spreadsheet's "Unicode text") by its byte-order mark; else UTF-8, or else a one-byte code page
    // (as many instruments write), read byte by byte.
    let utf16 = |be: bool| char::decode_utf16(bytes[2..].chunks(2).filter(|c| c.len() == 2).map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })).map(|c| c.unwrap_or('\u{fffd}')).collect::<String>();
    let text = match bytes.get(..2) {
        Some([0xFF, 0xFE]) => utf16(false),
        Some([0xFE, 0xFF]) => utf16(true),
        _ => String::from_utf8(bytes.clone()).unwrap_or_else(|_| bytes.iter().map(|&b| b as char).collect()),
    };
    let mut v = datum_core::tabin::parse(&text, false)?;
    v["caption"] = serde_json::Value::String(path.file_stem().and_then(|s| s.to_str()).unwrap_or("Data").to_string());
    v["source"] = serde_json::json!({ "file": file_name(&path), "read": today() });
    Ok(Some(v))
}

/// A file's name without its folders, for a table's source line.
fn file_name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }

/// A table, or a study's results, as a spreadsheet workbook (.xlsx) or a CSV file (0.2.30), at full precision.
#[tauri::command]
async fn export_table(app: AppHandle, st: State<'_, St>, id: u32, xlsx: bool) -> R<Option<String>> {
    let o = worked_out({ let a = st.lock(); unworked(&a) });
    let (r, c) = o.sheet.regions.iter().zip(&o.calc.regions).find(|(r, _)| r.id == id).ok_or("That region no longer exists.")?;
    let t = c.table.as_ref().filter(|t| !t.cols.is_empty()).ok_or("This region has no table to export.")?;
    let title = if r.kind == datum_core::Kind::Table && !r.text.trim().is_empty() { r.text.trim().to_string() } else if r.kind == datum_core::Kind::Table { "Table".into() } else { "Study".into() };
    let file: String = title.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect::<String>().trim().trim_end_matches('.').chars().take(60).collect();
    // A name left empty, or one Windows keeps for devices (CON, NUL, COM1 …), is Table.
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&file.to_uppercase().as_str()) || (file.len() == 4 && ["COM", "LPT"].iter().any(|p| file.to_uppercase().starts_with(p)) && file.ends_with(|c: char| c.is_ascii_digit()));
    let file = if file.is_empty() || reserved { "Table".to_string() } else { file };
    let ext = if xlsx { "xlsx" } else { "csv" };
    let Some(path) = app.dialog().file().add_filter(if xlsx { "Workbook" } else { "CSV" }, &[ext]).set_file_name(format!("{file}.{ext}")).blocking_save_file().and_then(|f| f.into_path().ok()).map(|p| with_ext(p, ext)) else { return Ok(None) };
    let bytes = if xlsx { datum_core::xlsx::write(t, &title) } else { datum_core::xlsx::csv(t).into_bytes() };
    std::fs::write(&path, bytes).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
    Ok(Some(path.display().to_string()))
}

/// Reads a picture (logo or image region) and returns it as a data URL.
#[tauri::command]
async fn pick_image(app: AppHandle) -> R<Option<String>> {
    let Some(path) = pick(&app, "Pictures", &["png", "jpg", "jpeg", "svg", "gif"]) else { return Ok(None) };
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    if bytes.len() > 4_000_000 {
        return Err("Choose a picture smaller than 4 MB.".into());
    }
    let mime = match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() { "svg" => "image/svg+xml", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", _ => "image/png" };
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut b64 = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for ch in bytes.chunks(3) {
        let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            b64.push(if k <= ch.len() { T[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    Ok(Some(format!("data:{mime};base64,{b64}")))
}

fn options_file(app: &AppHandle) -> Option<PathBuf> { dir(app, false).map(|d| d.join("options.json")) }

#[tauri::command]
fn options(st: State<St>) -> Options { st.lock().opts.clone() }

/// The window's text size (Options › Text size) by the webview's own zoom, as Ctrl and + in a browser: the page's
/// coordinates and printing stay as they are, unlike CSS zoom.
#[tauri::command]
fn text_size(app: AppHandle, n: u16) {
    for w in app.webview_windows().values() { let _ = w.set_zoom(f64::from(n.clamp(100, 150)) / 100.0); }
}

#[tauri::command]
fn set_options(app: AppHandle, st: State<St>, opts: Options) -> Out {
    if let Some(f) = options_file(&app) {
        let _ = std::fs::write(f, serde_json::to_string(&opts).unwrap_or_default());
    }
    let mut a = st.lock();
    a.opts = opts;
    out(&a)
}

// ---------- recovery: a copy of unsaved work, kept until it is saved or discarded ----------
// Each window (two sheets double-clicked in Explorer are two windows) keeps its own copy, `<id>.dcalc`
// and `<id>.json`, and holds a lock on `<id>.lock` while it runs. A copy whose lock is free belongs to a
// window that closed without saving or crashed, and is offered at the next start; a running window's
// copy is never offered, overwritten or deleted by another.
#[derive(Serialize, Deserialize)]
struct Recovery { name: String, path: Option<String>, saved: String, #[serde(default)] id: String }

fn recovery_dir(app: &AppHandle) -> Option<PathBuf> { let d = dir(app, true)?.join("recovery"); std::fs::create_dir_all(&d).ok()?; Some(d) }

/// This window's lock, taken at start.
fn take_lock(app: &AppHandle, id: &str) -> Option<std::fs::File> {
    let path = recovery_dir(app)?.join(format!("{id}.lock"));
    let f = std::fs::File::create(&path).ok()?;
    if f.try_lock().is_err() { drop(f); let _ = std::fs::remove_file(&path); return None; }
    Some(f)
}

/// The window that wrote a copy is still running when its lock is held.
fn running(lock: &Path) -> bool {
    matches!(std::fs::File::open(lock).map(|f| f.try_lock()), Ok(Err(std::fs::TryLockError::WouldBlock)))
}

/// The newest copy left by a window that is no longer running, or the one named `want`: (sheet, info, lock).
/// Copies kept by 0.1.8 and earlier (recovery.dcalc in the data folder, named "") count too.
fn orphan(app: &AppHandle, own: &str, want: Option<&str>) -> Option<(PathBuf, PathBuf, Option<PathBuf>)> {
    let d = recovery_dir(app)?;
    let mut found: Vec<(std::time::SystemTime, PathBuf, PathBuf, Option<PathBuf>)> = vec![];
    for e in std::fs::read_dir(&d).ok()?.flatten() {
        let p = e.path();
        let (Some(stem), Some(ext)) = (p.file_stem().and_then(|s| s.to_str()), p.extension().and_then(|s| s.to_str())) else { continue };
        if stem == own || want.is_some_and(|w| w != stem) { continue; }
        let lock = d.join(format!("{stem}.lock"));
        match ext {
            "json" if !running(&lock) && d.join(format!("{stem}.dcalc")).exists() => {
                if let Ok(t) = e.metadata().and_then(|m| m.modified()) { found.push((t, d.join(format!("{stem}.dcalc")), p.clone(), Some(lock))); }
            }
            // A lock left by a window that closed or crashed with nothing to recover.
            // (Not one made in the last minute: a window starting now creates its lock just before locking it.)
            "lock" if !d.join(format!("{stem}.json")).exists() && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a.as_secs() > 60)) && !running(&p) => { let _ = std::fs::remove_file(&p); }
            _ => {}
        }
    }
    let old = dir(app, true)?;
    let (sheet, meta) = (old.join("recovery.dcalc"), old.join("recovery.json"));
    if let (Ok(t), None | Some("")) = (std::fs::metadata(&meta).and_then(|m| m.modified()), want) { if sheet.exists() { found.push((t, sheet, meta, None)); } }
    found.into_iter().max_by_key(|x| x.0).map(|x| (x.1, x.2, x.3))
}

fn remove_all(files: &[Option<PathBuf>]) { for f in files.iter().flatten() { let _ = std::fs::remove_file(f); } }

/// This window's own copy (not its lock).
fn own_files(app: &AppHandle, a: &App) -> Option<(PathBuf, PathBuf)> { recovery_dir(app).map(|d| (d.join(format!("{}.dcalc", a.id)), d.join(format!("{}.json", a.id)))) }

fn clear_recovery(app: &AppHandle) {
    let st = app.state::<St>();
    let a = st.lock();
    if let Some((x, y)) = own_files(app, &a) { remove_all(&[Some(x), Some(y)]); }
}

/// On closing: the copy and the lock go (a window that closes unsaved has already asked).
fn leave(app: &AppHandle) {
    clear_recovery(app);
    let st = app.state::<St>();
    let a = st.lock();
    if let Some(d) = recovery_dir(app) { let _ = std::fs::remove_file(d.join(format!("{}.lock", a.id))); }
}

fn write_recovery(app: &AppHandle, a: &App) {
    if let (true, Some((sheet, meta))) = (a.doc.dirty, own_files(app, a)) {
        let info = Recovery { name: a.doc.s.name.clone(), path: a.doc.path.as_ref().map(|p| p.display().to_string()), saved: chrono::Local::now().format("%d-%b-%y %H:%M").to_string(), id: a.id.clone() };
        let _ = std::fs::write(sheet, a.doc.s.json());
        let _ = std::fs::write(meta, serde_json::to_string(&info).unwrap_or_default());
    }
}

#[tauri::command]
fn autosave(app: AppHandle, st: State<St>) { write_recovery(&app, &st.lock()); }

#[tauri::command]
fn recovery(app: AppHandle, st: State<St>) -> Option<Recovery> {
    let own = st.lock().id.clone();
    let (_, meta, lock) = orphan(&app, &own, None)?;
    let r: Recovery = serde_json::from_str(&std::fs::read_to_string(meta).ok()?).ok()?;
    // The copy is named, so Recover and Discard act on the one the window showed, not on whichever is newest by then.
    Some(Recovery { id: lock.and_then(|l| l.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_default(), ..r })
}

/// Takes back (or discards) the copy `recovery` offered. A recovered sheet is written at once as this
/// window's own copy before the old one is removed, so no moment is left without one.
#[tauri::command]
fn recover(app: AppHandle, st: State<St>, keep: bool, id: Option<String>) -> R<Option<Out>> {
    let own = st.lock().id.clone();
    let (sheet, meta, lock) = orphan(&app, &own, Some(id.as_deref().unwrap_or(""))).ok_or("That recovered sheet is no longer there (another window took it).")?;
    if !keep {
        remove_all(&[Some(sheet), Some(meta), lock]);
        return Ok(None);
    }
    let info: Option<Recovery> = std::fs::read_to_string(&meta).ok().and_then(|t| serde_json::from_str(&t).ok());
    let mut d = Doc::open(&sheet)?;
    d.path = info.and_then(|i| i.path).map(PathBuf::from);
    // The file on disk is not the one recovered: saving over it asks first.
    d.disk = None;
    d.dirty = true;
    let mut a = st.lock();
    a.doc = d;
    write_recovery(&app, &a);
    remove_all(&[Some(sheet), Some(meta), lock]);
    Ok(Some(out(&a)))
}

#[derive(Serialize)]
struct Recent { path: String, name: String, modified: String }

fn recent_paths(app: &AppHandle) -> Vec<String> {
    options_file(app).map(|f| f.with_file_name("recent.json")).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn remember(app: &AppHandle, path: &Path) {
    let p = path.display().to_string();
    let mut v = recent_paths(app);
    v.retain(|x| *x != p);
    v.insert(0, p);
    v.truncate(15);
    if let Some(f) = options_file(app).map(|f| f.with_file_name("recent.json")) {
        let _ = std::fs::write(f, serde_json::to_string(&v).unwrap_or_default());
    }
}

#[tauri::command]
fn recent(app: AppHandle) -> Vec<Recent> {
    recent_paths(&app)
        .into_iter()
        .filter_map(|p| {
            let m = std::fs::metadata(&p).ok()?.modified().ok()?;
            let modified = chrono::DateTime::<chrono::Local>::from(m).format("%d-%b-%y %H:%M").to_string();
            let name = Path::new(&p).file_stem()?.to_string_lossy().into_owned();
            Some(Recent { path: p, name, modified })
        })
        .collect()
}

/// A .dcalc path passed on the command line (double-clicked in Explorer), or the last sheet.
#[tauri::command]
fn startup_file(app: AppHandle, st: State<St>) -> Option<String> {
    let last = || if st.lock().opts.open_last { recent_paths(&app).into_iter().find(|p| Path::new(p).exists()) } else { None };
    std::env::args().skip(1).find(|a| a.to_lowercase().ends_with(".dcalc")).or_else(last)
}

/// Opens one of the project's GitHub pages or the family site in the browser (only those).
#[tauri::command]
fn open_url(url: String) -> R<()> {
    if !url.starts_with("https://github.com/Edgar-Mendonca/Datum-Calc") && !url.starts_with("https://edgar-mendonca.github.io/Datum/") {
        return Err("Only the Datum Calc GitHub pages can be opened.".into());
    }
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(&url).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// Every unit, constant and function, for the Units and Help lists.
#[derive(Serialize)]
struct Lists { units: Vec<(&'static str, &'static str, &'static str, String)>, aliases: &'static [&'static str], constants: Vec<(&'static str, &'static str)>, functions: Vec<(&'static str, &'static str)>, groups: Vec<(&'static str, &'static [(&'static str, &'static str)])> }

#[tauri::command]
fn lists() -> Lists {
    let groups = datum_core::function_groups();
    Lists { units: datum_core::units::list(), aliases: &datum_core::units::ALIASES, constants: eval::CONSTANTS.to_vec(), functions: groups.iter().flat_map(|g| g.1.iter()).copied().collect(), groups }
}

#[tauri::command]
fn version() -> &'static str { env!("CARGO_PKG_VERSION") }

/// The materials library (from Datum Atlas) for Insert › Material, as JSON.
#[tauri::command]
fn materials() -> &'static str { datum_core::materials::JSON }

#[tauri::command]
fn quit(app: AppHandle) {
    leave(&app);
    app.exit(0);
}

#[tauri::command]
async fn check_update(st: State<'_, St>) -> R<update::Info> {
    let beta = st.lock().opts.beta;
    tauri::async_runtime::spawn_blocking(move || update::check(beta)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_update(app: AppHandle, url: String, sums: Option<String>, discard: Option<bool>) -> R<()> {
    let a2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || update::install(&a2, &url, sums.as_deref())).await.map_err(|e| e.to_string())??;
    // The installer waits for this window to close. Unsaved work goes into a recovery copy first, so the
    // new version offers it at its first start.
    if discard != Some(true) { write_recovery(&app, &app.state::<St>().lock()); }
    app.exit(0);
    Ok(())
}

/// The command line (0.3.7): `check` and `export` run without the window. On Windows the program has no console of
/// its own, so it writes to the one it was started from (dcalc.cmd waits for it and passes its exit code on).
fn command_line() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !datum_core::cli::is_command(&args) { return; }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" { fn AttachConsole(process: u32) -> i32; }
        // SAFETY: a plain Win32 call with no pointers; ATTACH_PARENT_PROCESS is (DWORD)-1.
        unsafe { AttachConsole(u32::MAX); }
    }
    let code = datum_core::cli::run(&args, &mut std::io::stdout());
    std::process::exit(code);
}

fn main() {
    command_line();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let opts: Options = options_file(app.handle()).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            // A window whose lock cannot be taken tries another name: without its lock, its copy would look abandoned.
            let new_id = |k: u32| format!("{}-{}-{k}", std::process::id(), chrono::Local::now().format("%Y%m%d%H%M%S%3f"));
            let (id, lock) = (0..5).map(|k| { let id = new_id(k); let l = take_lock(app.handle(), &id); (id, l) }).find(|x| x.1.is_some()).unwrap_or_else(|| (new_id(9), None));
            let mut a = App { doc: Doc::new(Sheet::new("Calc1")), opts, id, _lock: lock };
            a.doc = Doc::new(fresh(&a, Sheet::new("Calc1")));
            app.manage(St(Mutex::new(a)));
            // The window is made here, from tauri.conf.json, so the Windows install test can open WebView2's
            // debugging port (tests_win/smoke.ps1 sets DATUM_CALC_TEST_PORT); a user's start never sets it.
            let cfg = app.config().app.windows.iter().find(|w| w.label == "main").cloned().ok_or("The window settings are missing.")?;
            let mut w = tauri::WebviewWindowBuilder::from_config(app.handle(), &cfg)?;
            if let Some(port) = std::env::var("DATUM_CALC_TEST_PORT").ok().and_then(|p| p.parse::<u16>().ok()) {
                w = w.additional_browser_args(&format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={port}"));
            }
            w.build()?;
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                let dirty = w.state::<St>().lock().doc.dirty;
                if dirty {
                    api.prevent_close();
                    let _ = w.emit("close-requested", ());
                } else {
                    leave(w.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            state, apply, preview, history, new_sheet, packs, new_from_pack, open, save, save_file, export_docx, export_table, pick_image, table_text, import_table, templates, save_template, new_from_template, delete_template,
            lists, materials, options, set_options, text_size, autosave, recovery, recover, recent, startup_file, version, open_url, quit, check_update, install_update
        ])
        .run(tauri::generate_context!())
        .expect("Datum Calc failed to start");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_files_keep_their_extension() {
        assert_eq!(with_ext("calcs/pump".into(), "dcalc"), PathBuf::from("calcs/pump.dcalc"));
        assert_eq!(with_ext("calcs/pump.DCALC".into(), "dcalc"), PathBuf::from("calcs/pump.DCALC"));
        assert_eq!(with_ext("calcs/rev 1.2".into(), "dcalc"), PathBuf::from("calcs/rev 1.2.dcalc"), "a dot in the name is not an extension to replace");
        assert_eq!(with_ext("out/results".into(), "csv"), PathBuf::from("out/results.csv"));
    }
}
