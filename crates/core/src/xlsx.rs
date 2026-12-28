//! Spreadsheet files (0.2.30): reading the first sheet with values of an .xlsx workbook (ISO/IEC 29500) into the
//! text the table reader takes, and writing a table, or a study's results, as an .xlsx workbook or a CSV file at full
//! precision. Only what a table needs: values and text, no formulas, formats or charts.
use crate::eval::TableOut;

const MAX_PART: usize = 50_000_000;
/// All the parts read from one workbook together: a small file that unpacks to gigabytes is refused.
const MAX_TOTAL: usize = 100_000_000;

/// A part of a zip archive, found in its directory and unpacked only when asked for.
struct Entry { name: String, method: usize, start: usize, csize: usize, size: usize, crc: u32 }

/// The parts of a zip archive (stored or deflated), by name.
fn unzip(b: &[u8]) -> Result<Vec<Entry>, String> {
    let bad = || "This file is not a spreadsheet workbook (.xlsx), or it is damaged.".to_string();
    let u16_at = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize).ok_or_else(bad);
    let u32_at = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize).ok_or_else(bad);
    // The end record is in the last 64 KiB (after an archive comment of up to 65,535 bytes).
    let end = (0..b.len().saturating_sub(21)).rev().take(65_557).find(|&i| b[i..i + 4] == [0x50, 0x4b, 0x05, 0x06]).ok_or_else(bad)?;
    let (n, mut at) = (u16_at(end + 10)?, u32_at(end + 16)?);
    let mut out = vec![];
    for _ in 0..n {
        if u32_at(at)? != 0x0201_4b50 { return Err(bad()); }
        let (method, crc, csize, size, nlen, xlen, clen, off) = (u16_at(at + 10)?, u32_at(at + 16)? as u32, u32_at(at + 20)?, u32_at(at + 24)?, u16_at(at + 28)?, u16_at(at + 30)?, u16_at(at + 32)?, u32_at(at + 42)?);
        let name = String::from_utf8_lossy(b.get(at + 46..at + 46 + nlen).ok_or_else(bad)?).replace('\\', "/");
        at += 46 + nlen + xlen + clen;
        if u32_at(off)? != 0x0403_4b50 { return Err(bad()); }
        let start = off + 30 + u16_at(off + 26)? + u16_at(off + 28)?;
        if b.get(start..start.saturating_add(csize)).is_none() { return Err(bad()); }
        out.push(Entry { name, method, start, csize, size, crc });
    }
    Ok(out)
}

/// The CRC-32 a zip file keeps for each part (the IEEE polynomial, as zip uses).
fn crc32(b: &[u8]) -> u32 {
    let mut c = !0u32;
    for &x in b { c ^= x as u32; for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; } }
    !c
}

/// One part unpacked, within what is left of the budget (which it takes from).
fn unpack(b: &[u8], e: &Entry, budget: &mut usize) -> Result<Vec<u8>, String> {
    let big = || "The workbook is too large to read: its parts unpack to more than 100 MB.".to_string();
    if e.size > MAX_PART || e.size > *budget { return Err(big()); }
    let data = &b[e.start..e.start + e.csize];
    let bad = || format!("Part {} of the workbook is damaged (its size or checksum does not match); save it again as .xlsx.", e.name);
    let out = match e.method {
        // A stored part is its own size: a directory that says otherwise is damaged (0.2.33).
        0 if e.csize == e.size => data.to_vec(),
        0 => return Err(bad()),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_PART.min(*budget)).map_err(|_| big())?,
        _ => return Err("This workbook is packed in a way Datum Calc does not read; save it again as .xlsx.".into()),
    };
    if out.len() != e.size || crc32(&out) != e.crc { return Err(bad()); }
    *budget = budget.checked_sub(out.len()).ok_or_else(big)?;
    Ok(out)
}

/// A piece of XML: an opening tag (name without its prefix, attributes, self-closing), a closing tag, or text.
#[derive(Debug, PartialEq)]
enum Ev { Open(String, Vec<(String, String)>, bool), Close(String), Text(String) }

fn unescape(s: &str) -> String {
    if !s.contains('&') { return s.to_string(); }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(j) = rest.find(';').filter(|j| *j < 12) else { out.push('&'); rest = &rest[1..]; continue };
        let e = &rest[1..j];
        let c = match e { "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''),
            _ if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
            _ if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None };
        match c { Some(c) => { out.push(c); rest = &rest[j + 1..]; } None => { out.push('&'); rest = &rest[1..]; } }
    }
    out.push_str(rest);
    out
}

fn local(n: &str) -> String { n.rsplit(':').next().unwrap_or(n).to_string() }

fn xml(s: &str) -> Vec<Ev> {
    let mut out = vec![];
    let mut rest = s;
    while !rest.is_empty() {
        let Some(i) = rest.find('<') else { out.push(Ev::Text(unescape(rest))); break };
        if i > 0 { out.push(Ev::Text(unescape(&rest[..i]))); }
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let j = r.find("]]>").unwrap_or(r.len());
            out.push(Ev::Text(r[..j].to_string()));
            rest = r.get(j + 3..).unwrap_or("");
            continue;
        }
        let close = if rest.starts_with("<!--") { rest.find("-->").map(|j| j + 3) } else { rest.find('>').map(|j| j + 1) };
        let Some(j) = close else { break };
        let tag = &rest[1..j - 1];
        rest = &rest[j..];
        if tag.starts_with('?') || tag.starts_with('!') { continue; }
        if let Some(n) = tag.strip_prefix('/') { out.push(Ev::Close(local(n.trim()))); continue; }
        let selfclose = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let name_end = tag.find(char::is_whitespace).unwrap_or(tag.len());
        let mut attrs = vec![];
        let mut a = &tag[name_end..];
        while let Some(eq) = a.find('=') {
            let key = local(a[..eq].trim());
            let v = a[eq + 1..].trim_start();
            let Some(q) = v.chars().next().filter(|c| *c == '"' || *c == '\'') else { break };
            let Some(e) = v[1..].find(q) else { break };
            attrs.push((key, unescape(&v[1..1 + e])));
            a = &v[e + 2..];
        }
        out.push(Ev::Open(local(&tag[..name_end]), attrs, selfclose));
    }
    out
}

fn attr<'a>(a: &'a [(String, String)], k: &str) -> Option<&'a str> { a.iter().find(|x| x.0 == k).map(|x| x.1.as_str()) }

/// The column and row (from 0) of a cell reference such as B12.
fn cell_ref(r: &str) -> Option<(usize, usize)> {
    let letters = r.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    if letters == 0 || letters > 3 { return None; }
    let col = r[..letters].bytes().fold(0usize, |n, c| n * 26 + (c.to_ascii_uppercase() - b'A' + 1) as usize) - 1;
    let row: usize = r[letters..].parse().ok()?;
    (row > 0).then(|| (col, row - 1))
}

/// The strings a workbook shares between its cells (each the text of its runs; reading guides left out).
fn shared(x: &str) -> Vec<String> {
    let (mut out, mut cur, mut in_t, mut skip) = (vec![], String::new(), false, 0);
    for e in xml(x) {
        match e {
            Ev::Open(n, _, sc) if n == "si" && !sc => cur.clear(),
            Ev::Open(n, _, true) if n == "si" => out.push(String::new()),
            Ev::Open(n, _, false) if n == "rPh" => skip += 1,
            Ev::Close(n) if n == "rPh" => skip -= 1,
            Ev::Open(n, _, sc) if n == "t" => in_t = !sc,
            Ev::Close(n) if n == "t" => in_t = false,
            Ev::Text(t) if in_t && skip == 0 => cur.push_str(&t),
            Ev::Close(n) if n == "si" => out.push(std::mem::take(&mut cur)),
            _ => {}
        }
    }
    out
}

/// A sheet's cells as rows of text (numbers as written in the file), empty rows and leading empty columns left out.
/// A sheet's values as rows, with where they are (0.2.34): each row's number in the sheet and how many of its cells
/// held a formula (whose value is the one last saved in the workbook), and the first and last column.
struct Grid { rows: Vec<(usize, Vec<String>, usize)>, c0: usize, c1: usize }

#[cfg(test)]
fn grid(x: &str, strings: &[String]) -> Result<Vec<Vec<String>>, String> { Ok(grid_at(x, strings)?.rows.into_iter().map(|r| r.1).collect()) }

fn grid_at(x: &str, strings: &[String]) -> Result<Grid, String> {
    let mut cells: Vec<(usize, usize, String, bool)> = vec![];
    let (mut row, mut col, mut kind, mut val, mut in_v, mut in_cell, mut skip, mut formula) = (0usize, 0usize, String::new(), String::new(), false, false, 0, false);
    let mut next_row = 0usize;
    for e in xml(x) {
        match e {
            Ev::Open(n, a, _) if n == "row" => { row = attr(&a, "r").and_then(|r| r.parse::<usize>().ok()).map(|r| r.saturating_sub(1)).unwrap_or(next_row); next_row = row.saturating_add(1); col = 0; }
            Ev::Open(n, a, sc) if n == "c" => {
                if let Some((c, r)) = attr(&a, "r").and_then(cell_ref) { col = c; row = r; }
                kind = attr(&a, "t").unwrap_or("n").to_string();
                val.clear();
                formula = false;
                in_cell = !sc;
                if sc { col = col.saturating_add(1); }
            }
            Ev::Open(n, _, _) if n == "f" && in_cell => formula = true,
            Ev::Open(n, _, sc) if (n == "v" || n == "t") && in_cell => in_v = !sc,
            Ev::Close(n) if n == "v" || n == "t" => in_v = false,
            Ev::Open(n, _, false) if n == "rPh" => skip += 1,
            Ev::Close(n) if n == "rPh" => skip -= 1,
            Ev::Text(t) if in_v && skip == 0 => val.push_str(&t),
            Ev::Close(n) if n == "c" => {
                in_cell = false;
                let text = match kind.as_str() {
                    "s" => val.trim().parse::<usize>().ok().and_then(|i| strings.get(i)).cloned().unwrap_or_default(),
                    "b" => if val.trim() == "1" { "TRUE".into() } else { "FALSE".into() },
                    _ => val.clone(),
                };
                if !text.trim().is_empty() {
                    if row > 20_000 || col > 200 { return Err("The sheet has values beyond row 20,000 or column 200: a table holds at most 2,000 rows and 50 columns.".into()); }
                    cells.push((row, col, text, formula));
                }
                col = col.saturating_add(1);
            }
            _ => {}
        }
    }
    let (Some(c0), Some(c1)) = (cells.iter().map(|c| c.1).min(), cells.iter().map(|c| c.1).max()) else { return Ok(Grid { rows: vec![], c0: 0, c1: 0 }) };
    let mut rows: std::collections::BTreeMap<usize, (Vec<String>, usize)> = Default::default();
    for (r, c, t, f) in cells { let v = rows.entry(r).or_insert_with(|| (vec![String::new(); c1 - c0 + 1], 0)); v.0[c - c0] = t; v.1 += f as usize; }
    Ok(Grid { rows: rows.into_iter().map(|(r, (v, f))| (r, v, f)).collect(), c0, c1 })
}

/// A table read from a workbook, with where it came from (0.2.34).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Read {
    /// Tab-separated, for the table reader.
    pub text: String,
    pub sheet: String,
    /// A title written above the table (left out of the text).
    pub title: String,
    /// The cells read, such as B4:D20.
    pub range: String,
    /// How many of them held a formula: their values are those last saved in the workbook.
    pub formulas: usize,
    /// The sheets of the workbook that have values, in order.
    pub sheets: Vec<String>,
}

/// A title written above a table: up to two rows of one word-cell each over rows with more cells (a single number is
/// a value, a row missing the rest), taken out of the rows.
fn split_title(mut rows: Vec<Vec<String>>) -> (Vec<Vec<String>>, String) {
    let filled = |r: &Vec<String>| r.iter().filter(|c| !c.trim().is_empty()).count();
    let words = |r: &Vec<String>| r.iter().all(|c| c.trim().is_empty() || c.trim().parse::<f64>().is_err());
    let wide = rows.iter().map(filled).max().unwrap_or(0);
    let mut title = vec![];
    while title.len() < 2 && rows.len() > 1 && wide >= 2 && filled(&rows[0]) <= 1 && words(&rows[0]) { title.extend(rows.remove(0).into_iter().filter(|c| !c.trim().is_empty())); }
    (rows, title.join(" – "))
}

/// The first sheet with values in a workbook, as tab-separated text for the table reader, the sheet's name, and a title
/// written above the table (a row with one cell over rows with more), which is left out of the text.
pub fn read(bytes: &[u8]) -> Result<(String, String, String), String> { read_sheet(bytes, None).map(|r| (r.text, r.sheet, r.title)) }

/// A sheet of a workbook (by name, or the first with values), with where its values are and which sheets have values.
pub fn read_sheet(bytes: &[u8], want: Option<&str>) -> Result<Read, String> {
    let files = unzip(bytes)?;
    let mut budget = MAX_TOTAL;
    let mut part = |n: &str| -> Result<Option<String>, String> {
        match files.iter().find(|f| f.name.trim_start_matches('/').eq_ignore_ascii_case(n)) {
            Some(e) => Ok(Some(String::from_utf8_lossy(&unpack(bytes, e, &mut budget)?).into_owned())),
            None => Ok(None),
        }
    };
    let book = part("xl/workbook.xml")?.ok_or("This file is not a spreadsheet workbook (.xlsx): it has no workbook.")?;
    let rels = part("xl/_rels/workbook.xml.rels")?.unwrap_or_default();
    let targets: Vec<(String, String)> = xml(&rels).into_iter().filter_map(|e| match e { Ev::Open(n, a, _) if n == "Relationship" => Some((attr(&a, "Id")?.to_string(), attr(&a, "Target")?.to_string())), _ => None }).collect();
    let strings = part("xl/sharedStrings.xml")?.map(|s| shared(&s)).unwrap_or_default();
    let sheets: Vec<(String, String)> = xml(&book).into_iter().filter_map(|e| match e { Ev::Open(n, a, _) if n == "sheet" => Some((attr(&a, "name").unwrap_or("").to_string(), attr(&a, "id")?.to_string())), _ => None }).collect();
    let mut found: Option<Read> = None;
    let mut with_values = vec![];
    for (name, id) in sheets {
        let Some(t) = targets.iter().find(|t| t.0 == id).map(|t| t.1.clone()) else { continue };
        let path = if let Some(p) = t.strip_prefix('/') { p.to_string() } else { format!("xl/{t}") };
        // Another sheet that cannot be read (too large, damaged) does not stop the one wanted: it is listed, not read.
        let other = found.is_some() || want.is_some_and(|w| w != name);
        let g = match part(&path).and_then(|x| x.map(|x| grid_at(&x, &strings)).transpose()) {
            Ok(Some(g)) => g,
            Ok(None) => continue,
            Err(_) if other => { with_values.push(name.clone()); continue }
            Err(e) => return Err(e),
        };
        if g.rows.is_empty() { continue; }
        with_values.push(name.clone());
        if other { continue; }
        let all: Vec<Vec<String>> = g.rows.iter().map(|r| r.1.clone()).collect();
        let n = all.len();
        let (rows, title) = split_title(all);
        let kept = &g.rows[n - rows.len()..];
        // Tab-separated; a cell with a quote mark (2" for inches) is quoted, its marks doubled, as the reader expects.
        let cell = |c: &String| { let c = c.replace(['\t', '\r', '\n'], " "); if c.contains('"') { format!("\"{}\"", c.replace('"', "\"\"")) } else { c } };
        let text = rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n");
        // The cells of the table itself: its first and last filled column, without a title above it.
        let filled = |r: &Vec<String>| r.iter().enumerate().filter(|(_, c)| !c.trim().is_empty()).map(|(k, _)| k).collect::<Vec<_>>();
        let (k0, k1) = kept.iter().flat_map(|r| filled(&r.1)).fold((usize::MAX, 0), |(a, b), k| (a.min(k), b.max(k)));
        let _ = g.c1;
        let range = format!("{}{}:{}{}", col_name(g.c0 + k0), kept[0].0 + 1, col_name(g.c0 + k1), kept[kept.len() - 1].0 + 1);
        found = Some(Read { text, sheet: name, title, range, formulas: kept.iter().map(|r| r.2).sum(), sheets: vec![] });
    }
    match found {
        Some(mut r) => { r.sheets = with_values; Ok(r) }
        None if want.is_some() => Err(format!("The workbook has no sheet {} with values.", want.unwrap_or(""))),
        None => Err("The workbook has no values to read.".into()),
    }
}

/// The table's cells for a file: a heading per column (its name and unit), then each row, a number at full precision
/// where the column has one, else the text shown (an em dash, a value that could not be worked out, is left empty).
fn cells(t: &TableOut) -> (Vec<String>, Vec<Vec<Result<f64, String>>>) {
    let head = t.cols.iter().enumerate().map(|(j, c)| {
        let n = if c.name.is_empty() { format!("Column {}", j + 1) } else { c.name.clone() };
        if c.unit.is_empty() { n } else { format!("{n} ({})", c.unit) }
    }).collect();
    let rows = (0..t.rows).map(|i| t.cols.iter().map(|c| match c.nums.get(i) {
        Some(x) if x.is_finite() => Ok(*x),
        _ => Err(c.cells.get(i).filter(|s| s.as_str() != "—").cloned().unwrap_or_default()),
    }).collect()).collect();
    (head, rows)
}

/// Text for XML: escaped, without the control characters XML 1.0 does not allow, at most 32,767 characters (a cell's most).
fn esc(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r')).take(32_767).collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A number as written in a file: plain, or in e notation when very large or small (1e300, not 301 digits).
fn number(v: f64) -> String { let a = v.abs(); if a != 0.0 && !(1e-5..1e15).contains(&a) { format!("{v:e}") } else { format!("{v}") } }

fn col_name(mut j: usize) -> String {
    let mut s = String::new();
    loop { s.insert(0, (b'A' + (j % 26) as u8) as char); if j < 26 { break; } j = j / 26 - 1; }
    s
}

/// A table as an .xlsx workbook of one sheet: the headings in bold, frozen above the values.
pub fn write(t: &TableOut, sheet: &str) -> Vec<u8> {
    let (head, rows) = cells(t);
    let text = |r: usize, j: usize, s: &str, bold: bool| format!("<c r=\"{}{r}\" t=\"inlineStr\"{}><is><t xml:space=\"preserve\">{}</t></is></c>", col_name(j), if bold { " s=\"1\"" } else { "" }, esc(s));
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>");
    x.push_str(&format!("<cols><col min=\"1\" max=\"{}\" width=\"16\" customWidth=\"1\"/></cols><sheetData>", head.len().max(1)));
    x.push_str(&format!("<row r=\"1\">{}</row>", head.iter().enumerate().map(|(j, h)| text(1, j, h, true)).collect::<String>()));
    for (i, row) in rows.iter().enumerate() {
        let r = i + 2;
        x.push_str(&format!("<row r=\"{r}\">"));
        for (j, c) in row.iter().enumerate() {
            match c {
                Ok(v) => x.push_str(&format!("<c r=\"{}{r}\"><v>{}</v></c>", col_name(j), number(*v))),
                Err(s) if !s.is_empty() => x.push_str(&text(r, j, s, false)),
                Err(_) => {}
            }
        }
        x.push_str("</row>");
    }
    x.push_str("</sheetData></worksheet>");
    let name: String = sheet.chars().filter(|c| !"[]:*?/\\".contains(*c) && !c.is_control()).take(31).collect::<String>().trim_matches('\'').to_string();
    let name = if name.trim().is_empty() { "Table".to_string() } else { name };
    let files = vec![
        ("[Content_Types].xml".to_string(), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/></Types>".to_string()),
        ("_rels/.rels".to_string(), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>".to_string()),
        ("xl/workbook.xml".to_string(), format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>", esc(&name))),
        ("xl/_rels/workbook.xml.rels".to_string(), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>".to_string()),
        ("xl/styles.xml".to_string(), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf/></cellStyleXfs><cellXfs count=\"2\"><xf xfId=\"0\"/><xf fontId=\"1\" xfId=\"0\" applyFont=\"1\"/></cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>".to_string()),
        ("xl/worksheets/sheet1.xml".to_string(), x),
    ];
    crate::docx::zip(&files.into_iter().map(|(n, s)| (n, s.into_bytes())).collect::<Vec<_>>())
}

/// A table as CSV: commas, a dot for decimals, quotes where a cell needs them, UTF-8 with a byte-order mark (so a
/// spreadsheet reads m³/h as written) and CRLF line ends.
pub fn csv(t: &TableOut) -> String {
    let (head, rows) = cells(t);
    // Text that a spreadsheet would take for a formula (=, +, -, @ first) gets a ' before it.
    let q = |s: &str| {
        let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.to_string() };
        if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
    };
    let mut out = String::from("\u{feff}");
    out.push_str(&head.iter().map(|h| q(h)).collect::<Vec<_>>().join(","));
    out.push_str("\r\n");
    for r in rows {
        out.push_str(&r.iter().map(|c| match c { Ok(v) => number(*v), Err(s) => q(s) }).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

/// A small table for the tests here.
#[cfg(test)]
fn tests_table() -> TableOut {
    use crate::eval::ColOut;
    let col = |name: &str, unit: &str, cells: &[&str], nums: &[f64]| ColOut { name: name.into(), unit: unit.into(), cells: cells.iter().map(|s| s.to_string()).collect(), nums: nums.to_vec(), ..Default::default() };
    TableOut { source: String::new(), rows: 3, cols: vec![
        col("Q", "m³/h", &["60", "90", "120"], &[60.0, 90.0, 120.0]),
        col("P", "kW", &["6.525", "—", "13.05"], &[6.524_966_666_666_667, f64::NAN, 13.049_933_333_333_333]),
        col("ok", "", &["true", "false", "a, \"b\" < c"], &[]),
    ] }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table() -> TableOut { tests_table() }

    #[test]
    fn writes_and_reads_back() {
        let t = table();
        let (text, sheet, title) = read(&write(&t, "Pump: study")).unwrap();
        assert_eq!(title, "");
        assert_eq!(sheet, "Pump study");
        assert_eq!(text, "Q (m³/h)\tP (kW)\tok\n60\t6.524966666666667\ttrue\n90\t\tfalse\n120\t13.049933333333334\t\"a, \"\"b\"\" < c\"");
        let v = crate::tabin::parse(&text, true).unwrap();
        assert_eq!(v["rows"][2][2], "a, \"b\" < c");
        // The table reader takes it: names and units from the headings, full precision kept.
        let v = crate::tabin::parse(&text, true).unwrap();
        assert_eq!(v["cols"][0]["name"], "Q");
        assert_eq!(v["cols"][1]["unit"], "kW");
        assert_eq!(v["rows"][0][1], "6.524966666666667");
        let c = csv(&t);
        assert_eq!(c, "\u{feff}Q (m³/h),P (kW),ok\r\n60,6.524966666666667,true\r\n90,,false\r\n120,13.049933333333334,\"a, \"\"b\"\" < c\"\r\n");
    }

    #[test]
    fn reads_a_deflated_workbook_with_shared_strings() {
        // A workbook as a spreadsheet writes it: deflated parts, shared strings with runs and a reading guide, a title
        // above the table, a gap column, cell types s, n, b and inlineStr, rows by reference.
        let sheet = r#"<?xml version="1.0"?><x:worksheet xmlns:x="m"><x:sheetData><x:row r="2"><x:c r="B2" t="s"><x:v>0</x:v></x:c></x:row><x:row r="4"><x:c r="B4" t="s"><x:v>1</x:v></x:c><x:c r="D4" t="inlineStr"><x:is><x:t>H [m]</x:t></x:is></x:c></x:row><x:row r="5"><x:c r="B5"><x:v>1.5E-2</x:v></x:c><x:c r="D5" t="b"><x:v>1</x:v></x:c></x:row></x:sheetData></x:worksheet>"#;
        let strings = r#"<sst><si><r><t>Pump </t></r><r><t xml:space="preserve">test &amp; data</t></r><rPh><t>ポンプ</t></rPh></si><si><t>Q (m3/h)</t></si></sst>"#;
        let book = r#"<workbook><sheets><sheet name="Empty" sheetId="2" r:id="rId2"/><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
        let rels = r#"<Relationships><Relationship Id="rId1" Target="/xl/worksheets/sheet1.xml"/><Relationship Id="rId2" Target="worksheets/sheet2.xml"/></Relationships>"#;
        let deflate = |s: &str| miniz_oxide::deflate::compress_to_vec(s.as_bytes(), 6);
        // A zip with deflated entries, written here by hand (method 8).
        let mut out = vec![];
        let mut central = vec![];
        let parts = [("xl/workbook.xml", book), ("xl/_rels/workbook.xml.rels", rels), ("xl/sharedStrings.xml", strings), ("xl/worksheets/sheet1.xml", sheet), ("xl/worksheets/sheet2.xml", "<worksheet><sheetData/></worksheet>")];
        for (name, s) in parts {
            let data = deflate(s);
            let off = out.len() as u32;
            let h = |sig: u32, cen: bool| {
                let mut v = vec![];
                v.extend(sig.to_le_bytes());
                if cen { v.extend(20u16.to_le_bytes()); }
                v.extend(20u16.to_le_bytes()); v.extend(0u16.to_le_bytes()); v.extend(8u16.to_le_bytes()); v.extend(0u32.to_le_bytes()); v.extend(crc32(s.as_bytes()).to_le_bytes());
                v.extend((data.len() as u32).to_le_bytes()); v.extend((s.len() as u32).to_le_bytes()); v.extend((name.len() as u16).to_le_bytes()); v.extend(0u16.to_le_bytes());
                if cen { v.extend([0u8; 6]); v.extend(0u32.to_le_bytes()); v.extend(off.to_le_bytes()); }
                v.extend(name.as_bytes());
                v
            };
            let (l, c) = (h(0x0403_4b50, false), h(0x0201_4b50, true));
            out.extend(l); out.extend(&data); central.extend(c);
        }
        let (start, size) = (out.len() as u32, central.len() as u32);
        out.extend(central);
        out.extend(0x0605_4b50u32.to_le_bytes()); out.extend([0u8; 4]); out.extend((parts.len() as u16).to_le_bytes()); out.extend((parts.len() as u16).to_le_bytes());
        out.extend(size.to_le_bytes()); out.extend(start.to_le_bytes()); out.extend(0u16.to_le_bytes());
        let (text, name, title) = read(&out).unwrap();
        assert_eq!((name.as_str(), title.as_str()), ("Data", "Pump test & data"));
        assert_eq!(text, "Q (m3/h)\t\tH [m]\n1.5E-2\t\tTRUE");
        // Not a workbook, or damaged.
        assert!(read(b"Q,H\n1,2").unwrap_err().contains("not a spreadsheet workbook"));
        assert!(read(&out[..out.len() - 30]).is_err());
        assert!(read(&crate::docx::zip(&[("a.txt".into(), b"x".to_vec())])).unwrap_err().contains("no workbook"));
    }

    #[test]
    fn the_reviews_cases() {
        // Inch marks stay in their cells; a one-column sheet is not split at commas; a single number is not a title;
        // control characters and extreme numbers are written so files stay valid.
        let col = |name: &str, cells: &[&str]| crate::eval::ColOut { name: name.into(), cells: cells.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let t = TableOut { source: String::new(), rows: 3, cols: vec![col("D", &["2\"", "4\"", "5"]), col("L", &["1", "2", "3"])] };
        let (text, _, _) = read(&write(&t, "'x'")).unwrap();
        let v = crate::tabin::parse(&text, true).unwrap();
        assert_eq!(v["rows"], serde_json::json!([["2\"", "1"], ["4\"", "2"], ["5", "3"]]));
        let t = TableOut { source: String::new(), rows: 2, cols: vec![col("x", &["1,5", "a, b"])] };
        let (text, _, _) = read(&write(&t, "S")).unwrap();
        assert_eq!(crate::tabin::parse(&text, true).unwrap()["cols"].as_array().unwrap().len(), 1);
        let r = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(split_title(vec![r(&["1", ""]), r(&["2", "5"])]).1, "");
        assert_eq!(split_title(vec![r(&["Pump", ""]), r(&["Test 3", ""]), r(&["Note", ""]), r(&["Q", "H"])]), (vec![r(&["Note", ""]), r(&["Q", "H"])], "Pump – Test 3".into()));
        assert_eq!(split_title(vec![r(&["x"]), r(&["1"])]).1, "", "a one-column table keeps its heading");
        let x = write(&TableOut { source: String::new(), rows: 1, cols: vec![crate::eval::ColOut { name: "a\u{1}b".into(), cells: vec!["=HYPERLINK(1)".into()], nums: vec![], ..Default::default() }, crate::eval::ColOut { name: "n".into(), cells: vec![String::new()], nums: vec![1e300], ..Default::default() }] }, "a\u{2}");
        let mut budget = MAX_TOTAL;
        let s: String = unzip(&x).unwrap().iter().filter(|e| e.name.ends_with(".xml")).map(|e| String::from_utf8_lossy(&unpack(&x, e, &mut budget).unwrap()).into_owned()).collect();
        assert!(!s.contains('\u{1}') && !s.contains('\u{2}') && s.contains("<v>1e300</v>"));
        let c = csv(&TableOut { source: String::new(), rows: 1, cols: vec![col("f", &["=HYPERLINK(1)"]), crate::eval::ColOut { name: "n".into(), cells: vec![String::new()], nums: vec![1e-30], ..Default::default() }] });
        assert!(c.ends_with("'=HYPERLINK(1),1e-30\r\n"), "{c}");
        // Values only far down count against the size; an empty styled cell does not; a row number at the top of usize does not overflow.
        assert!(grid(r#"<row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c></row><row r="30000"><c r="A30000" s="1"></c></row>"#, &[]).is_ok());
        assert!(grid(r#"<row r="18446744073709551615"/><row><c><v>1</v></c></row>"#, &[]).is_err());
    }

    /// A part whose size or checksum does not match its directory entry is refused, not read (0.2.33).
    #[test]
    fn a_wrong_size_or_checksum_is_refused() {
        let good = write(&tests_table(), "T");
        assert!(read(&good).is_ok());
        // The written workbook stores its parts: change one byte of the sheet's text, keep the directory.
        let i = good.windows(8).position(|w| w == b"<row r=\"").unwrap() + 5;
        let mut b = good.clone();
        b[i] = b'R';
        assert!(read(&b).unwrap_err().contains("damaged"));
        // A stored part whose directory claims another size.
        let mut c = good.clone();
        let cd = (0..c.len() - 4).rev().find(|&k| c[k..k + 4] == [0x50, 0x4b, 0x01, 0x02]).unwrap();
        c[cd + 24] ^= 1;
        assert!(read(&c).is_err());
    }

    /// The same part listed many times in the directory (a zip bomb) is refused, not unpacked again and again.
    #[test]
    fn a_zip_bomb_is_refused() {
        let big = vec![b'a'; 49_000_000];
        let data = miniz_oxide::deflate::compress_to_vec(&big, 6);
        let names = ["xl/workbook.xml", "xl/_rels/workbook.xml.rels", "xl/sharedStrings.xml"];
        let mut out = vec![];
        let crc = crc32(&big).to_le_bytes();
        out.extend(0x0403_4b50u32.to_le_bytes()); out.extend([20, 0, 0, 0, 8, 0, 0, 0, 0, 0]); out.extend(crc);
        out.extend((data.len() as u32).to_le_bytes()); out.extend((big.len() as u32).to_le_bytes()); out.extend(1u16.to_le_bytes()); out.extend(0u16.to_le_bytes()); out.push(b'a');
        out.extend(&data);
        let start = out.len() as u32;
        for n in names {
            out.extend(0x0201_4b50u32.to_le_bytes()); out.extend([20, 0, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0]); out.extend(crc);
            out.extend((data.len() as u32).to_le_bytes()); out.extend((big.len() as u32).to_le_bytes()); out.extend((n.len() as u16).to_le_bytes()); out.extend([0u8; 12]); out.extend(0u32.to_le_bytes());
            out.extend(n.as_bytes());
        }
        let size = out.len() as u32 - start;
        out.extend(0x0605_4b50u32.to_le_bytes()); out.extend([0u8; 4]); out.extend(3u16.to_le_bytes()); out.extend(3u16.to_le_bytes()); out.extend(size.to_le_bytes()); out.extend(start.to_le_bytes()); out.extend(0u16.to_le_bytes());
        assert!(read(&out).unwrap_err().contains("too large"));
    }

    /// Where a table came from (0.2.34): the cells read, formula cells counted, and a sheet chosen by name.
    #[test]
    fn provenance_and_sheet_choice() {
        let sheet = |rows: &str| format!(r#"<worksheet><sheetData>{rows}</sheetData></worksheet>"#);
        let a = sheet(r#"<row r="3"><c r="B3" t="inlineStr"><is><t>Q (m3/h)</t></is></c><c r="C3" t="inlineStr"><is><t>H [m]</t></is></c></row><row r="4"><c r="B4"><v>50</v></c><c r="C4"><f>B4*0.8</f><v>40</v></c></row><row r="5"><c r="B5"><v>100</v></c><c r="C5"><f>B5*0.3</f><v>30</v></c></row>"#);
        let b = sheet(r#"<row r="1"><c r="A1" t="inlineStr"><is><t>x</t></is></c><c r="B1" t="inlineStr"><is><t>y</t></is></c></row><row r="2"><c r="A2"><v>1</v></c><c r="B2"><v>2</v></c></row>"#);
        let files: Vec<(String, Vec<u8>)> = [
            ("xl/workbook.xml", r#"<workbook><sheets><sheet name="Pump" sheetId="1" r:id="r1"/><sheet name="Empty" sheetId="2" r:id="r2"/><sheet name="Other" sheetId="3" r:id="r3"/></sheets></workbook>"#.to_string()),
            ("xl/_rels/workbook.xml.rels", r#"<Relationships><Relationship Id="r1" Target="worksheets/a.xml"/><Relationship Id="r2" Target="worksheets/e.xml"/><Relationship Id="r3" Target="worksheets/b.xml"/></Relationships>"#.to_string()),
            ("xl/worksheets/a.xml", a), ("xl/worksheets/e.xml", sheet("")), ("xl/worksheets/b.xml", b),
        ].into_iter().map(|(n, t)| (n.to_string(), t.into_bytes())).collect();
        let z = crate::docx::zip(&files);
        let r = read_sheet(&z, None).unwrap();
        assert_eq!((r.sheet.as_str(), r.range.as_str(), r.formulas, r.sheets.clone()), ("Pump", "B3:C5", 2, vec!["Pump".to_string(), "Other".to_string()]));
        assert_eq!(r.text, "Q (m3/h)\tH [m]\n50\t40\n100\t30");
        let o = read_sheet(&z, Some("Other")).unwrap();
        assert_eq!((o.sheet.as_str(), o.range.as_str(), o.formulas, o.text.as_str()), ("Other", "A1:B2", 0, "x\ty\n1\t2"));
        assert!(read_sheet(&z, Some("Empty")).unwrap_err().contains("no sheet Empty"));
    }

    #[test]
    fn xml_pieces() {
        assert_eq!(unescape("a &lt; b &amp;&amp; &#916; &#x3a9; &bogus; &"), "a < b && Δ Ω &bogus; &");
        assert_eq!(cell_ref("AB12"), Some((27, 11)));
        assert_eq!(cell_ref("A0"), None);
        assert_eq!(col_name(0) + &col_name(25) + &col_name(26) + &col_name(701), "AZAAZZ");
    }
}

#[cfg(test)]
mod damaged {
    /// A workbook with bytes changed at random never stops the program: it reads, or says it cannot.
    #[test]
    fn random_damage_is_an_error_not_a_crash() {
        let t = super::tests_table();
        let good = super::write(&t, "T");
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
        for _ in 0..3000 {
            let mut b = good.clone();
            for _ in 0..1 + next() % 6 { let i = (next() as usize) % b.len(); b[i] = next() as u8; }
            if next() % 4 == 0 { b.truncate((next() as usize) % b.len()); }
            let _ = super::read(&b);
        }
    }
}
