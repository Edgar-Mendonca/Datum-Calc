//! The calc sheet: regions top to bottom, the title block and the page; edit operations with
//! undo/redo, and .dcalc files (JSON with a format version).
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The .dcalc format written by this version. Older files are migrated in `Sheet::from_json`.
pub const FORMAT: u32 = 1;
const UNDO_LIMIT: usize = 200;
/// The memory undo may hold (each step is a whole copy of the sheet, pictures included): at least 10 steps are kept.
const UNDO_BYTES: usize = 256 << 20;

/// About how much memory a sheet takes: its texts and the strings in its data (pictures are most of it).
fn weight(s: &Sheet) -> usize {
    fn val(v: &serde_json::Value) -> usize {
        match v {
            serde_json::Value::String(t) => t.len(),
            serde_json::Value::Array(a) => a.iter().map(val).sum::<usize>() + 8 * a.len(),
            serde_json::Value::Object(m) => m.iter().map(|(k, v)| k.len() + val(v)).sum(),
            _ => 8,
        }
    }
    s.title.logo.len() + val(&s.ui) + s.regions.iter().map(|r| 64 + r.text.len() + r.unit.len() + r.style.len() + val(&r.data)).sum::<usize>()
}
const MAX_FILE: u64 = 64_000_000;
/// Limits a sheet read from a file is held to (beyond them the rest is left out).
const MAX_REGIONS: usize = 5000;
const MAX_TEXT: usize = 20_000;
const MAX_PICTURE: usize = 8_000_000;
const MAX_ROWS: usize = 2000;
const MAX_COLS: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Math,
    Text,
    Check,
    Solve,
    Plot,
    Table,
    Image,
    /// A material from the library: its properties become names with units.
    Material,
    /// A small program: if, for, while, over several lines (0.2.5).
    Program,
}

/// One region of the sheet. `text` is what the user types (an equation, a paragraph, a check);
/// `unit` is the unit its result is shown in (empty: chosen automatically); `style` marks inputs,
/// headings and references; `data` holds what a kind needs beyond text (plot ranges, table cells, a picture).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Region {
    pub id: u32,
    pub kind: Kind,
    pub text: String,
    pub unit: String,
    pub style: String,
    pub data: serde_json::Value,
    /// Kept out of print and exports, still worked out (0.2.10).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide: bool,
    /// A heading whose section is folded away on the screen; it still prints (0.2.10).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fold: bool,
    /// Locked against changes (0.2.31): its text, unit, kind, style and data cannot be changed, and it cannot be
    /// deleted or moved, until it is unlocked. A guard against accidents in a checked calculation, not a protection:
    /// anyone can unlock it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lock: bool,
}

/// What a locked region says when an edit would change it.
pub const LOCKED: &str = "This region is locked: unlock it to change it (right-click › Unlock).";

/// The block printed at the top of every calc sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TitleBlock {
    pub project: String,
    pub number: String,
    pub title: String,
    pub by: String,
    pub checked: String,
    pub date: String,
    pub rev: String,
    pub company: String,
    pub client: String,
    pub logo: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub paper: String,
    /// Top, right, bottom, left in millimetres.
    pub margins: [f64; 4],
}

impl Default for Page {
    fn default() -> Self { Self { paper: "A4".into(), margins: [15.0, 15.0, 15.0, 20.0] } }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    pub format: u32,
    pub name: String,
    pub title: TitleBlock,
    pub page: Page,
    /// "SI" or "US": the default units results are shown in.
    pub units: String,
    /// Significant figures for results.
    pub digits: u8,
    /// Show each equation again with its numbers put in (P = ρgQH/η = 998 · 9.807 · … = 19.57 kW).
    pub subst: bool,
    /// Show complex values as magnitude and angle (5∠53.13°) instead of 3 + 4j.
    pub polar: bool,
    /// Show results that are fractions as fractions (1/3, not 0.3333), and whole numbers in full.
    pub exact: bool,
    pub regions: Vec<Region>,
    pub next_id: u32,
    /// Window settings saved with the sheet (zoom, panels).
    pub ui: serde_json::Value,
    /// Preferred units (0.2.32): the unit each kind of quantity is shown in when a result has none of its own, such
    /// as bar for pressures and gn for accelerations. Only how results are shown; never what is typed or worked out.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub prefer: Vec<String>,
}

impl Default for Sheet {
    fn default() -> Self {
        Self { format: FORMAT, name: "Calc1".into(), title: TitleBlock::default(), page: Page::default(), units: "SI".into(), digits: 4, subst: false, polar: false, exact: false, regions: vec![], next_id: 1, ui: serde_json::Value::Null, prefer: vec![] }
    }
}

impl Region {
    /// A heading or subheading: the regions that fold away under it.
    pub fn heading(&self) -> bool { self.kind == Kind::Text && (self.style == "heading" || self.style == "subheading") }
}

impl Sheet {
    pub fn new(name: &str) -> Self { Self { name: name.into(), ..Default::default() } }

    pub fn idx(&self, id: u32) -> Option<usize> { self.regions.iter().position(|r| r.id == id) }

    /// Reads a .dcalc file. A file that is not JSON fails with a clear message; a file whose regions
    /// are partly damaged opens with every region that can be read (the rest are dropped).
    pub fn from_json(text: &str) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("the file is damaged ({e})"))?;
        let o = v.as_object().ok_or("the file holds no calc sheet")?;
        if o.get("format").and_then(|f| f.as_u64()).is_some_and(|f| f > FORMAT as u64) {
            return Err("it was saved by a newer Datum Calc. Update Datum Calc to open it.".into());
        }
        let mut s: Sheet = match serde_json::from_value(v.clone()) {
            Ok(s) => s,
            Err(_) => {
                // Field by field, so one damaged value does not lose the whole sheet.
                let mut s = Sheet::default();
                let get = |k: &str| o.get(k).cloned().unwrap_or(serde_json::Value::Null);
                if let Ok(n) = serde_json::from_value(get("name")) { s.name = n; }
                if let Ok(t) = serde_json::from_value(get("title")) { s.title = t; }
                if let Ok(p) = serde_json::from_value(get("page")) { s.page = p; }
                if let Ok(u) = serde_json::from_value(get("units")) { s.units = u; }
                if let Ok(d) = serde_json::from_value(get("digits")) { s.digits = d; }
                s.regions = get("regions").as_array().map(|a| a.iter().filter_map(|r| serde_json::from_value(r.clone()).ok()).collect()).unwrap_or_default();
                s
            }
        };
        s.format = FORMAT;
        s.normalize();
        Ok(s)
    }

    /// Keeps the invariants every reader and edit relies on: unique non-zero ids, next_id above them all,
    /// sane digits and units.
    pub fn normalize(&mut self) {
        self.regions.truncate(MAX_REGIONS);
        for r in &mut self.regions {
            if r.text.len() > MAX_TEXT { let mut k = MAX_TEXT; while !r.text.is_char_boundary(k) { k -= 1; } r.text.truncate(k); }
            if r.data.get("src").and_then(|v| v.as_str()).is_some_and(|v| v.len() > MAX_PICTURE) { r.data["src"] = serde_json::Value::Null; }
            if let Some(rows) = r.data.get_mut("rows").and_then(|v| v.as_array_mut()) { rows.truncate(MAX_ROWS); }
            if let Some(cols) = r.data.get_mut("cols").and_then(|v| v.as_array_mut()) { cols.truncate(MAX_COLS); }
        }
        let mut seen = std::collections::HashSet::new();
        let mut next = self.regions.iter().map(|r| r.id).max().unwrap_or(0).max(self.next_id.saturating_sub(1));
        for r in &mut self.regions {
            if r.id == 0 || !seen.insert(r.id) {
                next = next.saturating_add(1);
                r.id = next;
                seen.insert(r.id);
            }
        }
        self.next_id = next.saturating_add(1).max(1);
        self.digits = self.digits.clamp(2, 10);
        if self.units != "US" { self.units = "SI".into(); }
        if !self.page.margins.iter().all(|m| m.is_finite() && (0.0..=60.0).contains(m)) { self.page.margins = Page::default().margins; }
    }

    pub fn json(&self) -> String { serde_json::to_string_pretty(self).unwrap_or_default() }
}

#[derive(Debug, Clone, Deserialize)]
pub enum Op {
    /// A new region before position `at` (at the end when past it).
    Insert { at: usize, kind: Kind, text: String, #[serde(default)] data: serde_json::Value },
    /// Sets one field of a region: text, unit, style, kind or data (JSON).
    Set { id: u32, field: String, value: serde_json::Value },
    Delete { ids: Vec<u32> },
    Move { ids: Vec<u32>, up: bool },
    /// Sets a title block field.
    Title { field: String, value: String },
    /// Sets a sheet-level value: name, units, digits, paper, margins.
    SheetSet { field: String, value: serde_json::Value },
    /// Stores window settings under a key.
    Ui { key: String, value: serde_json::Value },
    Batch(Vec<Op>),
    /// A slider on an input line, or none (0.2.29): its range is chosen from the line's number.
    Slider { id: u32, on: bool },
    /// Moves a slider: the line's number set to this value, snapped to the slider's step.
    Slide { id: u32, value: f64 },
}

fn exec(s: &mut Sheet, op: Op) -> Result<(), String> {
    match op {
        Op::Insert { at, kind, text, data } => {
            if s.regions.len() >= 5000 { return Err("A sheet holds at most 5,000 regions.".into()); }
            let id = s.next_id;
            s.next_id += 1;
            let at = at.min(s.regions.len());
            s.regions.insert(at, Region { id, kind, text, data, ..Default::default() });
        }
        Op::Set { id, field, value } => {
            let i = s.idx(id).ok_or("That region no longer exists.")?;
            let r = &mut s.regions[i];
            let text = || value.as_str().map(String::from).ok_or_else(|| format!("{field} must be text."));
            if r.lock && matches!(field.as_str(), "text" | "unit" | "style" | "kind" | "data") { return Err(LOCKED.into()); }
            match field.as_str() {
                "lock" => r.lock = value.as_bool().ok_or("lock is true or false.")?,
                "text" => { let t = text()?; if t.len() > MAX_TEXT { return Err("A region holds at most 20,000 characters.".into()); } r.text = t; }
                "unit" => r.unit = text()?,
                "style" => { r.style = text()?; r.fold &= r.heading(); }
                "hide" => r.hide = value.as_bool().ok_or("hide is true or false.")?,
                "fold" => {
                    r.fold = value.as_bool().ok_or("fold is true or false.")?;
                    if r.fold && !r.heading() { r.fold = false; return Err("Only a heading or subheading folds its section: make the region a heading first.".into()); }
                }
                "kind" => { r.kind = serde_json::from_value(value.clone()).map_err(|_| "Unknown region kind.")?; r.fold &= r.heading(); }
                "data" => {
                    if value.get("src").and_then(|v| v.as_str()).is_some_and(|v| v.len() > MAX_PICTURE) { return Err("Choose a picture smaller than 6 MB.".into()); }
                    if value.get("rows").and_then(|v| v.as_array()).is_some_and(|v| v.len() > MAX_ROWS) { return Err("A table holds at most 2,000 rows.".into()); }
                    if value.get("cols").and_then(|v| v.as_array()).is_some_and(|v| v.len() > MAX_COLS) { return Err("A table holds at most 50 columns.".into()); }
                    if let Some(sl) = value.get("slider") {
                        let f = |k: &str| sl.get(k).and_then(|x| x.as_f64()).filter(|x| x.is_finite());
                        match (f("lo"), f("hi")) { (Some(a), Some(b)) if a < b => {}, _ => return Err("A slider's least value must be a number below its greatest.".into()) }
                        if sl.get("step").is_some_and(|s| !s.as_f64().is_some_and(|s| s > 0.0 && s.is_finite())) { return Err("A slider's step must be a number above zero.".into()); }
                    }
                    r.data = value;
                }
                f => return Err(format!("Regions have no field {f}.")),
            }
        }
        Op::Delete { ids } => {
            if ids.iter().all(|id| s.idx(*id).is_none()) { return Err("Select a region first.".into()); }
            if s.regions.iter().any(|r| r.lock && ids.contains(&r.id)) { return Err(if ids.len() > 1 { "A selected region is locked: unlock it to delete it (right-click › Unlock).".into() } else { LOCKED.into() }); }
            s.regions.retain(|r| !ids.contains(&r.id));
        }
        Op::Move { ids, up } => {
            let mut pos: Vec<usize> = ids.iter().filter_map(|id| s.idx(*id)).collect();
            if pos.iter().any(|&i| s.regions[i].lock) { return Err(if pos.len() > 1 { "A region in the selection (or the section) is locked: unlock it to move it (right-click › Unlock).".into() } else { LOCKED.into() }); }
            pos.sort_unstable();
            if pos.is_empty() { return Err("Select a region first.".into()); }
            if up {
                if pos[0] == 0 { return Ok(()); }
                for i in pos { s.regions.swap(i - 1, i); }
            } else {
                if *pos.last().unwrap() + 1 >= s.regions.len() { return Ok(()); }
                for i in pos.into_iter().rev() { s.regions.swap(i, i + 1); }
            }
        }
        Op::Title { field, value } => {
            let t = &mut s.title;
            let f = match field.as_str() {
                "project" => &mut t.project, "number" => &mut t.number, "title" => &mut t.title, "by" => &mut t.by, "checked" => &mut t.checked,
                "date" => &mut t.date, "rev" => &mut t.rev, "company" => &mut t.company, "client" => &mut t.client, "logo" => &mut t.logo,
                f => return Err(format!("The title block has no field {f}.")),
            };
            *f = value;
        }
        Op::SheetSet { field, value } => match field.as_str() {
            "name" => { let n = value.as_str().unwrap_or("").trim(); if n.is_empty() { return Err("Give the sheet a name.".into()); } s.name = n.into(); }
            "units" => s.units = match value.as_str() { Some("US") => "US".into(), Some("SI") => "SI".into(), _ => return Err("Units are SI or US.".into()) },
            "subst" => s.subst = value.as_bool().ok_or("Show numbers is on or off.")?,
            "polar" => s.polar = value.as_bool().ok_or("Polar form is on or off.")?,
            "exact" => s.exact = value.as_bool().ok_or("Fractions are on or off.")?,
            "digits" => s.digits = value.as_u64().filter(|d| (2..=10).contains(d)).ok_or("Significant figures are 2 to 10.")? as u8,
            "paper" => s.page.paper = value.as_str().ok_or("Paper must be text.")?.into(),
            "margins" => s.page.margins = serde_json::from_value(value).map_err(|_| "Margins are four numbers in mm.")?,
            "prefer" => s.prefer = crate::units::prefer_check(&serde_json::from_value::<Vec<String>>(value).map_err(|_| "Preferred units are a list of units, such as bar and kW.")?)?,
            f => return Err(format!("The sheet has no setting {f}.")),
        },
        Op::Ui { key, value } => {
            if !s.ui.is_object() { s.ui = serde_json::json!({}); }
            s.ui[key] = value;
        }
        Op::Batch(ops) => for o in ops { exec(s, o)? },
        Op::Slider { id, on } => {
            let i = s.idx(id).ok_or("That region no longer exists.")?;
            let r = &mut s.regions[i];
            if r.lock { return Err(LOCKED.into()); }
            if !r.data.is_object() { r.data = serde_json::json!({}); }
            let d = r.data.as_object_mut().unwrap();
            if on {
                let v = crate::slider::number(&r.text).filter(|_| r.kind == Kind::Math).ok_or("A slider goes on a math line that sets a number, such as Q = 120 m^3/h.")?.0;
                let (lo, hi, step) = crate::slider::defaults(v).ok_or("This number is too large for a slider.")?;
                d.insert("slider".into(), serde_json::json!({ "lo": lo, "hi": hi, "step": step }));
            } else { d.remove("slider"); }
        }
        Op::Slide { id, value } => {
            let i = s.idx(id).ok_or("That region no longer exists.")?;
            let r = &mut s.regions[i];
            if r.lock { return Err(LOCKED.into()); }
            if !value.is_finite() { return Err("A slider takes a finite value.".into()); }
            r.text = crate::slider::set(&r.text, &r.data, value).ok_or("This line no longer sets a number with a slider, such as Q = 120 m^3/h.")?;
        }
    }
    Ok(())
}

/// An open sheet with its file and history.
pub struct Doc {
    pub s: Sheet,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    undo: Vec<Sheet>,
    redo: Vec<Sheet>,
}

impl Doc {
    pub fn new(s: Sheet) -> Self { Self { s, path: None, dirty: false, undo: vec![], redo: vec![] } }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
    /// Changes whenever the history does, so the window knows to redraw.
    pub fn rev(&self) -> u64 { (self.undo.len() as u64) * 1_000_003 + (self.redo.len() as u64) * 7919 + self.s.next_id as u64 }

    /// Applies `op` to a copy and keeps it only if every part succeeded: a failed edit changes nothing.
    pub fn apply(&mut self, op: Op) -> Result<(), String> {
        let mut q = self.s.clone();
        exec(&mut q, op)?;
        q.normalize();
        if q == self.s { return Ok(()); }
        self.undo.push(std::mem::replace(&mut self.s, q));
        if self.undo.len() > UNDO_LIMIT { self.undo.remove(0); }
        let mut total: usize = self.undo.iter().map(weight).sum();
        while self.undo.len() > 10 && total > UNDO_BYTES { total -= weight(&self.undo[0]); self.undo.remove(0); }
        self.redo.clear();
        self.dirty = true;
        Ok(())
    }

    /// The sheet as it would be after an edit, without making it (a slider being dragged: the sheet follows it, and
    /// only letting go is one step to undo).
    pub fn preview(&self, op: Op) -> Result<Sheet, String> {
        let mut q = self.s.clone();
        exec(&mut q, op)?;
        q.normalize();
        Ok(q)
    }

    pub fn undo(&mut self) {
        if let Some(s) = self.undo.pop() { self.redo.push(std::mem::replace(&mut self.s, s)); self.dirty = true; }
    }

    pub fn redo(&mut self) {
        if let Some(s) = self.redo.pop() { self.undo.push(std::mem::replace(&mut self.s, s)); self.dirty = true; }
    }

    /// Opens a .dcalc file. Files over 64 MB are refused (a sheet is a few hundred kB even with pictures);
    /// bytes that are not UTF-8 are replaced, so a damaged file still opens as far as it can.
    pub fn open(path: &Path) -> Result<Self, String> {
        let len = std::fs::metadata(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?.len();
        if len > MAX_FILE { return Err(format!("{} is {} MB; a Datum Calc sheet is never that large.", path.display(), len / 1_000_000)); }
        let bytes = std::fs::read(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
        let s = Sheet::from_json(&String::from_utf8_lossy(&bytes)).map_err(|e| format!("This is not a Datum Calc sheet: {e}"))?;
        let mut d = Self::new(s);
        d.path = Some(path.into());
        Ok(d)
    }

    /// Saves safely: the sheet is written to a temporary file next to the target, which then replaces
    /// it in one step, so a crash or a full disk never leaves a half-written sheet.
    pub fn save(&mut self, path: &Path) -> Result<(), String> {
        let tmp = path.with_extension("dcalc.saving");
        let fail = |e: std::io::Error| format!("Could not save {}: {e}", path.display());
        std::fs::write(&tmp, self.s.json()).map_err(|e| { let _ = std::fs::remove_file(&tmp); fail(e) })?;
        std::fs::rename(&tmp, path).map_err(|e| { let _ = std::fs::remove_file(&tmp); fail(e) })?;
        self.path = Some(path.into());
        self.dirty = false;
        Ok(())
    }
}
