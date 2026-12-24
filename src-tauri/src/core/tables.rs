// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Reading CSV and Excel files into plain rows of text.
use super::model::Record;
use calamine::{Data, Reader};
use serde::Serialize;
use std::path::Path;

pub const MAX_ROWS: usize = 100_000;
pub const MAX_COLS: usize = 200;
const MAX_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Sheet names in a workbook. Empty for CSV.
    pub sheets: Vec<String>,
    /// Things worth knowing, such as rows left out.
    pub notes: Vec<String>,
}

impl Sheet {
    pub fn records(&self) -> impl Iterator<Item = Record> + '_ {
        self.rows.iter().map(|r| self.columns.iter().cloned().zip(r.iter().cloned()).collect())
    }
}

pub fn read(path: &Path, sheet: Option<&str>, headers: bool) -> Result<Sheet, String> {
    let size = std::fs::metadata(path).map_err(|_| "That file is no longer there.".to_owned())?.len();
    if size > MAX_BYTES {
        return Err("This file is over 200 MB. Split it into smaller files.".into());
    }
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "csv" | "tsv" | "txt" => csv(&std::fs::read(path).map_err(|_| "The file could not be read. Close it in other programs and try again.")?, headers),
        "xlsx" | "xlsm" | "xls" | "ods" => excel(path, sheet, headers),
        _ => Err("Tagpress reads CSV, TSV, XLSX, XLS and ODS files.".into()),
    }
}

/// Paste from a spreadsheet arrives as tab separated text.
pub fn csv(bytes: &[u8], headers: bool) -> Result<Sheet, String> {
    let mut notes = vec![];
    let text = if let Some((enc, skip)) = encoding_rs::Encoding::for_bom(bytes) {
        enc.decode_without_bom_handling(&bytes[skip..]).0.into_owned()
    } else if let Ok(s) = std::str::from_utf8(bytes) {
        s.to_owned()
    } else {
        // Excel on Windows saves plain CSV in the old Western code page.
        notes.push("Read as Windows Western text. If accents look wrong, save the file as UTF-8.".into());
        encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned()
    };
    let (sep, text) = match text.lines().next().and_then(|l| l.trim().strip_prefix("sep=")) {
        Some(s) if s.len() == 1 => (s.as_bytes()[0], text.split_once('\n').map_or("", |t| t.1).to_owned()),
        _ => (guess(&text), text),
    };
    let mut r = csv::ReaderBuilder::new().delimiter(sep).has_headers(false).flexible(true).from_reader(text.as_bytes());
    let mut all = vec![];
    let mut cut = false;
    for rec in r.records() {
        let rec = rec.map_err(|e| format!("Row {} cannot be read. Check its quotation marks.", e.position().map_or(0, |p| p.line())))?;
        if all.len() > MAX_ROWS {
            cut = true;
            break;
        }
        all.push(rec.iter().map(|c| unmark(c.trim()).to_owned()).collect());
    }
    finish(all, headers, vec![], notes, cut)
}

fn runs(s: &str) -> bool {
    s.starts_with(['=', '@', '\t', '\r']) || (s.starts_with(['+', '-']) && s.len() > 1 && s[1..].contains(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | ' ' | '-' | '/' | '(' | ')' | '%'))))
}
/// A cell for a file that a spreadsheet will open: nothing in it may run as a formula. Plain numbers stay as they are.
pub fn harmless(s: &str) -> std::borrow::Cow<'_, str> {
    if runs(s) { format!("'{s}").into() } else { s.into() }
}
/// The other way round, so that a list comes back as it left.
fn unmark(s: &str) -> &str {
    s.strip_prefix('\'').filter(|r| runs(r)).unwrap_or(s)
}

fn guess(text: &str) -> u8 {
    let mut quoted = false;
    let mut n = [0usize; 4];
    for c in text.chars().take(20_000) {
        match c {
            '"' => quoted = !quoted,
            // The heading row decides.
            '\n' if !quoted => break,
            _ if quoted => {}
            ',' => n[0] += 1,
            ';' => n[1] += 1,
            '\t' => n[2] += 1,
            '|' => n[3] += 1,
            _ => {}
        }
    }
    let best = (0..4).max_by_key(|i| (n[*i], 4 - i)).unwrap_or(0);
    b",;\t|"[best]
}

fn excel(path: &Path, sheet: Option<&str>, headers: bool) -> Result<Sheet, String> {
    let bad = |e: &dyn std::fmt::Display| {
        tracing::warn!(%e, "workbook");
        "This workbook cannot be read. If it has a password, remove it, then save it again as XLSX.".to_owned()
    };
    let mut wb = calamine::open_workbook_auto(path).map_err(|e| bad(&e))?;
    let sheets = wb.sheet_names().to_vec();
    let name = sheet.map(str::to_owned).or_else(|| sheets.first().cloned()).ok_or("This workbook has no sheets.")?;
    if !sheets.contains(&name) {
        return Err(format!("There is no sheet called “{name}” any more."));
    }
    let range = wb.worksheet_range(&name).map_err(|e| bad(&e))?;
    let mut all = vec![];
    let mut cut = false;
    for row in range.rows() {
        if all.len() > MAX_ROWS {
            cut = true;
            break;
        }
        all.push(row.iter().map(cell).collect());
    }
    finish(all, headers, sheets, vec![], cut)
}

fn cell(c: &Data) -> String {
    match c {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_owned(),
        Data::Float(f) => plain(*f),
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => if *b { "Yes" } else { "No" }.into(),
        Data::DateTime(d) => {
            let (y, m, day, h, min, s, _) = d.to_ymd_hms_milli();
            if d.as_f64() < 1.0 {
                format!("{h:02}:{min:02}")
            } else if (h, min, s) == (0, 0, 0) {
                format!("{y:04}-{m:02}-{day:02}")
            } else {
                format!("{y:04}-{m:02}-{day:02} {h:02}:{min:02}")
            }
        }
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.trim_end_matches("T00:00:00").to_owned(),
        Data::Error(_) => String::new(),
        #[allow(unreachable_patterns)]
        other => other.to_string(),
    }
}

/// Barcode numbers must not turn into 4.00638E+12.
fn plain(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e15 { format!("{f:.0}") } else { format!("{}", (f * 1e9).round() / 1e9) }
}

fn finish(mut all: Vec<Vec<String>>, headers: bool, sheets: Vec<String>, mut notes: Vec<String>, cut: bool) -> Result<Sheet, String> {
    all.retain(|r| r.iter().any(|c| !c.is_empty()));
    let cols = all.iter().map(Vec::len).max().unwrap_or(0);
    let cols = (0..cols).rev().find(|c| all.iter().any(|r| r.get(*c).is_some_and(|v| !v.is_empty()))).map_or(0, |c| c + 1);
    if cols == 0 {
        return Err("This file has no data in it.".into());
    }
    if cols > MAX_COLS {
        return Err(format!("This table has {cols} columns. Tagpress reads up to {MAX_COLS}."));
    }
    if cut {
        notes.push(format!("Only the first {MAX_ROWS} rows were read."));
    }
    let head = if headers { all.remove(0) } else { vec![] };
    let mut columns: Vec<String> = vec![];
    for i in 0..cols {
        // Brackets, bars and a leading # mean something inside a field.
        let h: String = head.get(i).map(|h| h.split_whitespace().collect::<Vec<_>>().join(" ").replace(['{', '}', '|'], "").trim_start_matches('#').trim().to_owned()).unwrap_or_default();
        let base = if h.is_empty() { format!("Column {}", i + 1) } else { h };
        let mut name = base.clone();
        let mut n = 2;
        while columns.iter().any(|c| c.eq_ignore_ascii_case(&name)) {
            name = format!("{base} {n}");
            n += 1;
        }
        columns.push(name);
    }
    for r in &mut all {
        r.resize(cols, String::new());
    }
    Ok(Sheet { columns, rows: all, sheets, notes })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_spreadsheets_write() {
        let s = csv("\u{feff}Name;Price;Name\r\n\"Jam; fig\";4,50;x\r\n;;\r\nTea;3\r\n".as_bytes(), true).unwrap();
        assert_eq!(s.columns, ["Name", "Price", "Name 2"]);
        assert_eq!(s.rows, [["Jam; fig", "4,50", "x"], ["Tea", "3", ""]]);
        let old = csv(b"Name,Note\nCaf\xe9,\"two\nlines\"", true).unwrap();
        assert_eq!(old.rows[0], ["Café", "two\nlines"]);
        assert_eq!(old.notes.len(), 1);
        assert_eq!(csv(b"a\tb,c\n1\t2", false).unwrap().columns, ["Column 1", "Column 2"]);
        assert!(csv(b"\n\n", true).is_err());
        assert_eq!(plain(4006381333931.0), "4006381333931");
        assert_eq!(plain(0.1 + 0.2), "0.3");
    }
}
