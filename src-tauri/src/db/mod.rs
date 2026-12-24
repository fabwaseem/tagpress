// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The library: designs, tables, pictures, counters, printers and history in one SQLite file.
use crate::core::job::Counter;
use crate::core::model::{Design, Record, Stock};
use crate::core::starters;
use crate::engine::printers::Printer;
use crate::error::{AppError, Res};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub struct Db(Mutex<Connection>);

const MIGRATIONS: &[&str] = &["
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
CREATE TABLE designs (id TEXT PRIMARY KEY, name TEXT NOT NULL, body TEXT NOT NULL, created INTEGER NOT NULL, updated INTEGER NOT NULL, gone INTEGER) STRICT;
CREATE TABLE tables (id TEXT PRIMARY KEY, name TEXT NOT NULL, columns TEXT NOT NULL, source TEXT, updated INTEGER NOT NULL, gone INTEGER) STRICT;
CREATE TABLE rows (id INTEGER PRIMARY KEY, tab TEXT NOT NULL REFERENCES tables(id), pos INTEGER NOT NULL, cells TEXT NOT NULL, design TEXT) STRICT;
CREATE INDEX rows_order ON rows(tab, pos, id);
CREATE TABLE assets (id TEXT PRIMARY KEY, name TEXT NOT NULL, png BLOB NOT NULL, w INTEGER NOT NULL, h INTEGER NOT NULL, added INTEGER NOT NULL) STRICT;
CREATE TABLE counters (name TEXT PRIMARY KEY COLLATE NOCASE, body TEXT NOT NULL) STRICT;
CREATE TABLE printers (id TEXT PRIMARY KEY, body TEXT NOT NULL) STRICT;
CREATE TABLE stocks (id TEXT PRIMARY KEY, body TEXT NOT NULL) STRICT;
CREATE TABLE jobs (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, name TEXT NOT NULL, printer TEXT NOT NULL, labels INTEGER NOT NULL, records INTEGER NOT NULL, status TEXT NOT NULL, note TEXT NOT NULL, body TEXT NOT NULL) STRICT;
"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub path: String,
    pub sheet: Option<String>,
    pub headers: bool,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableInfo {
    pub id: String,
    pub name: String,
    pub columns: Vec<String>,
    pub rows: i64,
    pub source: Option<Source>,
    pub updated: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub pos: i64,
    pub cells: Vec<String>,
    /// The label usually printed for this product.
    #[serde(default)]
    pub design: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub total: i64,
    pub lines: Vec<Line>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub design: Design,
    pub created: i64,
    pub updated: i64,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetInfo {
    pub id: String,
    pub name: String,
    pub w: u32,
    pub h: u32,
}
/// Everything needed to print a job again exactly as it was.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub design: Design,
    pub records: Vec<Record>,
    pub copies: crate::core::job::Copies,
    pub counters: Vec<Counter>,
    pub printer: String,
    pub start: u32,
    /// Local date and time, so a reprint shows the same dates.
    pub when: String,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: i64,
    pub at: i64,
    pub name: String,
    pub printer: String,
    pub labels: i64,
    pub records: i64,
    pub status: String,
    pub note: String,
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
pub fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros()).unwrap_or(0);
    format!("{prefix}{t:x}{:x}", N.fetch_add(1, Ordering::Relaxed) & 0xfff)
}
fn json<T: for<'a> Deserialize<'a>>(r: &Row, i: usize) -> rusqlite::Result<T> {
    let s: String = r.get(i)?;
    serde_json::from_str(&s).map_err(|e| rusqlite::Error::FromSqlConversionFailure(i, rusqlite::types::Type::Text, Box::new(e)))
}
fn missing(what: &str) -> AppError {
    AppError::new("gone", format!("This {what} is no longer in the library."), "It may have been deleted in another window. Choose another one.")
}
fn line(r: &Row) -> rusqlite::Result<Line> {
    Ok(Line { id: r.get(0)?, pos: r.get(1)?, cells: json(r, 2)?, design: r.get(3)? })
}
const DAY: i64 = 86_400;

impl Db {
    pub fn open(path: &Path) -> Res<Db> {
        Self::init(Connection::open(path)?)
    }
    pub fn memory() -> Res<Db> {
        Self::init(Connection::open_in_memory()?)
    }
    fn init(mut c: Connection) -> Res<Db> {
        c.pragma_update(None, "journal_mode", "WAL")?;
        c.pragma_update(None, "synchronous", "NORMAL")?;
        c.pragma_update(None, "foreign_keys", "ON")?;
        let v = c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
        for (i, m) in MIGRATIONS.iter().enumerate().skip(v) {
            let t = c.transaction()?;
            t.execute_batch(m)?;
            t.pragma_update(None, "user_version", i as i64 + 1)?;
            t.commit()?;
        }
        // Deleted things can be brought back for 30 days.
        let old = now() - 30 * DAY;
        c.execute("DELETE FROM designs WHERE gone < ?1", [old])?;
        c.execute("DELETE FROM rows WHERE tab IN (SELECT id FROM tables WHERE gone < ?1)", [old])?;
        c.execute("DELETE FROM tables WHERE gone < ?1", [old])?;
        Ok(Db(Mutex::new(c)))
    }
    fn c(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Goes up whenever anything is written.
    pub fn changes(&self) -> u64 {
        self.c().total_changes()
    }

    // ---- Settings ----
    pub fn get(&self, key: &str) -> Res<Option<String>> {
        Ok(self.c().query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }
    pub fn set(&self, key: &str, value: &str) -> Res<()> {
        self.c().execute("INSERT INTO settings VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2", [key, value])?;
        Ok(())
    }
    pub fn settings(&self) -> Res<std::collections::BTreeMap<String, String>> {
        let c = self.c();
        let mut s = c.prepare("SELECT key, value FROM settings")?;
        Ok(s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?)
    }

    // ---- Designs ----
    pub fn designs(&self) -> Res<Vec<Saved>> {
        let c = self.c();
        let mut s = c.prepare("SELECT body, created, updated FROM designs WHERE gone IS NULL ORDER BY updated DESC, rowid DESC")?;
        Ok(s.query_map([], |r| Ok(Saved { design: json(r, 0)?, created: r.get(1)?, updated: r.get(2)? }))?.collect::<Result<_, _>>()?)
    }
    pub fn design_count(&self) -> Res<i64> {
        Ok(self.c().query_row("SELECT count(*) FROM designs WHERE gone IS NULL", [], |r| r.get(0))?)
    }
    pub fn design(&self, id: &str) -> Res<Design> {
        self.c().query_row("SELECT body FROM designs WHERE id = ?1 AND gone IS NULL", [id], |r| json(r, 0)).optional()?.ok_or_else(|| missing("design"))
    }
    pub fn design_known(&self, id: &str) -> Res<bool> {
        Ok(self.c().query_row("SELECT 1 FROM designs WHERE id = ?1 AND gone IS NULL", [id], |_| Ok(())).optional()?.is_some())
    }
    pub fn design_put(&self, d: &Design) -> Res<()> {
        self.c().execute(
            "INSERT INTO designs (id, name, body, created, updated) VALUES (?1, ?2, ?3, ?4, ?4) ON CONFLICT(id) DO UPDATE SET name = ?2, body = ?3, updated = ?4, gone = NULL",
            params![d.id, d.name, serde_json::to_string(d)?, now()],
        )?;
        Ok(())
    }
    pub fn design_gone(&self, id: &str, gone: bool) -> Res<()> {
        self.c().execute("UPDATE designs SET gone = ?2 WHERE id = ?1", params![id, gone.then(now)])?;
        Ok(())
    }

    // ---- Tables ----
    pub fn tables(&self) -> Res<Vec<TableInfo>> {
        let c = self.c();
        let mut s = c.prepare("SELECT t.id, t.name, t.columns, t.source, t.updated, (SELECT count(*) FROM rows r WHERE r.tab = t.id) FROM tables t WHERE gone IS NULL ORDER BY t.rowid")?;
        Ok(s.query_map([], Self::info)?.collect::<Result<_, _>>()?)
    }
    fn info(r: &Row) -> rusqlite::Result<TableInfo> {
        let src: Option<String> = r.get(3)?;
        Ok(TableInfo { id: r.get(0)?, name: r.get(1)?, columns: json(r, 2)?, source: src.and_then(|s| serde_json::from_str(&s).ok()), updated: r.get(4)?, rows: r.get(5)? })
    }
    pub fn table(&self, id: &str) -> Res<TableInfo> {
        self.c()
            .query_row("SELECT t.id, t.name, t.columns, t.source, t.updated, (SELECT count(*) FROM rows r WHERE r.tab = t.id) FROM tables t WHERE id = ?1 AND gone IS NULL", [id], Self::info)
            .optional()?
            .ok_or_else(|| missing("table"))
    }
    pub fn table_put(&self, id: &str, name: &str, columns: &[String], source: Option<&Source>, rows: &[Vec<String>]) -> Res<()> {
        let mut c = self.c();
        let t = c.transaction()?;
        // Reading a file again keeps the label chosen for each product, matched by its first two cells.
        let kept: std::collections::HashMap<Vec<String>, String> = {
            let mut s = t.prepare("SELECT cells, design FROM rows WHERE tab = ?1 AND design IS NOT NULL")?;
            let v = s.query_map([id], |r| Ok((json::<Vec<String>>(r, 0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
            v.into_iter().map(|(c, d)| (c.into_iter().take(2).collect(), d)).collect()
        };
        t.execute("DELETE FROM rows WHERE tab = ?1", [id])?;
        t.execute(
            "INSERT INTO tables (id, name, columns, source, updated) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(id) DO UPDATE SET name = ?2, columns = ?3, source = ?4, updated = ?5, gone = NULL",
            params![id, name, serde_json::to_string(columns)?, source.map(serde_json::to_string).transpose()?, now()],
        )?;
        {
            let mut s = t.prepare("INSERT INTO rows (tab, pos, cells, design) VALUES (?1, ?2, ?3, ?4)")?;
            for (i, r) in rows.iter().enumerate() {
                let key: Vec<String> = r.iter().take(2).cloned().collect();
                s.execute(params![id, i as i64, serde_json::to_string(r)?, kept.get(&key)])?;
            }
        }
        t.commit()?;
        Ok(())
    }
    pub fn table_name(&self, id: &str, name: &str) -> Res<()> {
        self.c().execute("UPDATE tables SET name = ?2 WHERE id = ?1", [id, name])?;
        Ok(())
    }
    pub fn table_gone(&self, id: &str, gone: bool) -> Res<()> {
        self.c().execute("UPDATE tables SET gone = ?2 WHERE id = ?1", params![id, gone.then(now)])?;
        Ok(())
    }
    pub fn table_exists(&self, id: &str) -> Res<bool> {
        Ok(self.c().query_row("SELECT 1 FROM tables WHERE id = ?1 AND gone IS NULL", [id], |_| Ok(())).optional()?.is_some())
    }
    /// Change the columns; `from` says which old column each new one takes its cells from.
    pub fn columns(&self, id: &str, names: &[String], from: &[Option<usize>]) -> Res<()> {
        let mut c = self.c();
        let t = c.transaction()?;
        {
            let mut s = t.prepare("SELECT id, pos, cells, design FROM rows WHERE tab = ?1")?;
            let all = s.query_map([id], line)?.collect::<Result<Vec<_>, _>>()?;
            let mut u = t.prepare("UPDATE rows SET cells = ?2 WHERE id = ?1")?;
            for l in all {
                let cells: Vec<String> = from.iter().map(|f| f.and_then(|i| l.cells.get(i).cloned()).unwrap_or_default()).collect();
                u.execute(params![l.id, serde_json::to_string(&cells)?])?;
            }
        }
        t.execute("UPDATE tables SET columns = ?2, updated = ?3 WHERE id = ?1", params![id, serde_json::to_string(names)?, now()])?;
        t.commit()?;
        Ok(())
    }
    pub fn lines(&self, id: &str, find: &str, sort: Option<(usize, bool)>, offset: i64, limit: i64) -> Res<Found> {
        let c = self.c();
        let like = format!("%{}%", find.trim().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        let filter = if find.trim().is_empty() { "?2 = ?2" } else { "EXISTS (SELECT 1 FROM json_each(cells) j WHERE j.value LIKE ?2 ESCAPE '\\')" };
        let total = c.query_row(&format!("SELECT count(*) FROM rows WHERE tab = ?1 AND {filter}"), params![id, like], |r| r.get(0))?;
        let order = match sort {
            // Numbers sort as numbers, everything else by letter.
            Some((i, down)) => {
                let (v, d) = (format!("json_extract(cells, '$[{i}]')"), if down { "DESC" } else { "ASC" });
                format!("CASE WHEN {v} GLOB '[0-9]*' AND {v} NOT GLOB '*[^0-9.]*' THEN CAST({v} AS REAL) END {d}, {v} COLLATE NOCASE {d}, pos, id")
            }
            None => "pos, id".into(),
        };
        let mut s = c.prepare(&format!("SELECT id, pos, cells, design FROM rows WHERE tab = ?1 AND {filter} ORDER BY {order} LIMIT ?3 OFFSET ?4"))?;
        let lines = s.query_map(params![id, like, limit, offset], line)?.collect::<Result<_, _>>()?;
        Ok(Found { total, lines })
    }
    pub fn all_lines(&self, id: &str) -> Res<Vec<Line>> {
        Ok(self.lines(id, "", None, 0, -1)?.lines)
    }
    /// Lines by number, in the order asked for.
    pub fn some_lines(&self, ids: &[i64]) -> Res<Vec<Line>> {
        let c = self.c();
        let mut s = c.prepare("SELECT id, pos, cells, design FROM rows WHERE id = ?1")?;
        let mut out = vec![];
        for i in ids {
            out.extend(s.query_row([i], line).optional()?);
        }
        Ok(out)
    }
    pub fn cell(&self, row: i64, col: usize, value: &str) -> Res<()> {
        let c = self.c();
        let cells: Option<Vec<String>> = c.query_row("SELECT cells FROM rows WHERE id = ?1", [row], |r| json(r, 0)).optional()?;
        let mut cells = cells.ok_or_else(|| missing("row"))?;
        if cells.len() <= col {
            cells.resize(col + 1, String::new());
        }
        cells[col] = value.into();
        c.execute("UPDATE rows SET cells = ?2 WHERE id = ?1", params![row, serde_json::to_string(&cells)?])?;
        Ok(())
    }
    pub fn line_design(&self, rows: &[i64], design: Option<&str>) -> Res<()> {
        let mut c = self.c();
        let t = c.transaction()?;
        for r in rows {
            t.execute("UPDATE rows SET design = ?2 WHERE id = ?1", params![r, design])?;
        }
        t.commit()?;
        Ok(())
    }
    /// Lines with an id go back where they were; new ones go to the end.
    pub fn add_lines(&self, tab: &str, lines: &[Line]) -> Res<Vec<i64>> {
        let mut c = self.c();
        let t = c.transaction()?;
        let mut last: i64 = t.query_row("SELECT coalesce(max(pos), -1) FROM rows WHERE tab = ?1", [tab], |r| r.get(0))?;
        let mut ids = vec![];
        for l in lines {
            let (id, pos) = if l.id > 0 { (Some(l.id), l.pos) } else {
                last += 1;
                (None, last)
            };
            t.execute("INSERT INTO rows (id, tab, pos, cells, design) VALUES (?1, ?2, ?3, ?4, ?5)", params![id, tab, pos, serde_json::to_string(&l.cells)?, l.design])?;
            ids.push(t.last_insert_rowid());
        }
        t.commit()?;
        Ok(ids)
    }
    pub fn drop_lines(&self, ids: &[i64]) -> Res<Vec<Line>> {
        let gone = self.some_lines(ids)?;
        let mut c = self.c();
        let t = c.transaction()?;
        for i in ids {
            t.execute("DELETE FROM rows WHERE id = ?1", [i])?;
        }
        t.commit()?;
        Ok(gone)
    }

    // ---- Pictures ----
    pub fn asset_put(&self, id: &str, name: &str, png: &[u8], w: u32, h: u32) -> Res<()> {
        self.c().execute("INSERT INTO assets VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(id) DO NOTHING", params![id, name, png, w, h, now()])?;
        Ok(())
    }
    pub fn asset(&self, id: &str) -> Res<Option<(String, Vec<u8>)>> {
        Ok(self.c().query_row("SELECT name, png FROM assets WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }
    pub fn assets(&self) -> Res<Vec<AssetInfo>> {
        let c = self.c();
        let mut s = c.prepare("SELECT id, name, w, h FROM assets ORDER BY added DESC, rowid DESC")?;
        Ok(s.query_map([], |r| Ok(AssetInfo { id: r.get(0)?, name: r.get(1)?, w: r.get(2)?, h: r.get(3)? }))?.collect::<Result<_, _>>()?)
    }

    // ---- Counters, printers, sizes ----
    fn bodies<T: for<'a> Deserialize<'a>>(&self, table: &str) -> Res<Vec<T>> {
        let c = self.c();
        let mut s = c.prepare(&format!("SELECT body FROM {table} ORDER BY rowid"))?;
        Ok(s.query_map([], |r| json(r, 0))?.collect::<Result<_, _>>()?)
    }
    pub fn counters(&self) -> Res<Vec<Counter>> {
        self.bodies("counters")
    }
    pub fn counter_put(&self, old: Option<&str>, k: &Counter) -> Res<()> {
        let c = self.c();
        if let Some(o) = old.filter(|o| !o.eq_ignore_ascii_case(&k.name)) {
            c.execute("DELETE FROM counters WHERE name = ?1", [o])?;
        }
        c.execute("INSERT INTO counters VALUES (?1, ?2) ON CONFLICT(name) DO UPDATE SET name = ?1, body = ?2", params![k.name, serde_json::to_string(k)?])?;
        Ok(())
    }
    pub fn counter_drop(&self, name: &str) -> Res<()> {
        self.c().execute("DELETE FROM counters WHERE name = ?1", [name])?;
        Ok(())
    }
    pub fn printers(&self) -> Res<Vec<Printer>> {
        self.bodies("printers")
    }
    pub fn printer_put(&self, p: &Printer) -> Res<()> {
        self.c().execute("INSERT INTO printers VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET body = ?2", params![p.id, serde_json::to_string(p)?])?;
        Ok(())
    }
    pub fn printer_drop(&self, id: &str) -> Res<()> {
        self.c().execute("DELETE FROM printers WHERE id = ?1", [id])?;
        Ok(())
    }
    pub fn stocks(&self) -> Res<Vec<Stock>> {
        self.bodies("stocks")
    }
    pub fn stock_put(&self, s: &Stock) -> Res<()> {
        self.c().execute("INSERT INTO stocks VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET body = ?2", params![s.id, serde_json::to_string(s)?])?;
        Ok(())
    }
    pub fn stock_drop(&self, id: &str) -> Res<()> {
        self.c().execute("DELETE FROM stocks WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- History ----
    /// Record a finished job and move its counters on, both or neither.
    #[allow(clippy::too_many_arguments)]
    pub fn job_add(&self, name: &str, printer: &str, labels: usize, status: &str, note: &str, kept: &Kept, counters: &[Counter]) -> Res<i64> {
        let mut c = self.c();
        let t = c.transaction()?;
        t.execute(
            "INSERT INTO jobs (at, name, printer, labels, records, status, note, body) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![now(), name, printer, labels as i64, kept.records.len() as i64, status, note, serde_json::to_string(kept)?],
        )?;
        let id = t.last_insert_rowid();
        for k in counters {
            t.execute("UPDATE counters SET body = ?2 WHERE name = ?1", params![k.name, serde_json::to_string(k)?])?;
        }
        // Old jobs hold whole tables; keep the last 500.
        t.execute("DELETE FROM jobs WHERE id <= ?1 - 500", [id])?;
        t.commit()?;
        Ok(id)
    }
    pub fn jobs(&self) -> Res<Vec<Job>> {
        let c = self.c();
        let mut s = c.prepare("SELECT id, at, name, printer, labels, records, status, note FROM jobs ORDER BY id DESC")?;
        Ok(s.query_map([], |r| Ok(Job { id: r.get(0)?, at: r.get(1)?, name: r.get(2)?, printer: r.get(3)?, labels: r.get(4)?, records: r.get(5)?, status: r.get(6)?, note: r.get(7)? }))?.collect::<Result<_, _>>()?)
    }
    pub fn job(&self, id: i64) -> Res<Kept> {
        self.c().query_row("SELECT body FROM jobs WHERE id = ?1", [id], |r| json(r, 0)).optional()?.ok_or_else(|| missing("job"))
    }
    /// Records of the latest jobs of one design, newest first.
    pub fn past_records(&self, design: &str, most: usize) -> Res<Vec<(i64, Vec<Record>)>> {
        let c = self.c();
        let mut s = c.prepare("SELECT at, body FROM jobs WHERE json_extract(body, '$.design.id') = ?1 AND status != 'failed' ORDER BY id DESC LIMIT ?2")?;
        let rows = s.query_map(params![design, most as i64], |r| Ok((r.get(0)?, json::<Kept>(r, 1)?.records)))?.collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn jobs_clear(&self) -> Res<()> {
        self.c().execute("DELETE FROM jobs", [])?;
        Ok(())
    }

    /// Put a starter's sample records and counters in place, once.
    pub fn stage_samples(&self, d: &Design) -> Res<()> {
        if let Some(t) = d.table.as_ref()
            && !self.table_exists(t)?
            && let Some(s) = starters::tables().into_iter().find(|x| x.id == t)
        {
            self.table_put(s.id, s.name, &s.columns, None, &s.rows)?;
        }
        let have = self.counters()?;
        for c in starters::counters() {
            let used = crate::core::job::texts(d).any(|t| t.contains(&format!("#counter:{}", c.name)));
            if used && !have.iter().any(|h| h.name.eq_ignore_ascii_case(&c.name)) {
                self.counter_put(None, &c)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_owned()).collect()
    }
    #[test]
    fn tables_edit_sort_find_and_undo() {
        let d = Db::memory().unwrap();
        d.table_put("t", "T", &s(&["Name", "Price"]), None, &[s(&["b_x", "10"]), s(&["a", "9"]), s(&["c", ""])]).unwrap();
        let by = |c, down| d.lines("t", "", Some((c, down)), 0, 10).unwrap().lines.iter().map(|l| l.cells[0].clone()).collect::<Vec<_>>();
        assert_eq!(by(0, false), ["a", "b_x", "c"]);
        assert_eq!(by(1, true), ["b_x", "a", "c"]);
        assert_eq!(d.lines("t", "_", None, 0, 10).unwrap().total, 1);
        let ids: Vec<i64> = d.all_lines("t").unwrap().iter().map(|l| l.id).collect();
        d.line_design(&ids[..1], Some("x")).unwrap();
        let gone = d.drop_lines(&ids[..2]).unwrap();
        assert_eq!(d.table("t").unwrap().rows, 1);
        d.add_lines("t", &gone).unwrap();
        assert_eq!(d.all_lines("t").unwrap().iter().map(|l| l.id).collect::<Vec<_>>(), ids);
        d.columns("t", &s(&["Price", "New"]), &[Some(1), None]).unwrap();
        assert_eq!(d.all_lines("t").unwrap()[0].cells, ["10", ""]);
        d.cell(ids[0], 1, "z").unwrap();
        // Reading the file again keeps the chosen label.
        d.table_put("t", "T", &s(&["Price", "New"]), None, &[s(&["10", "z"]), s(&["1", ""])]).unwrap();
        assert_eq!(d.all_lines("t").unwrap()[0].design.as_deref(), Some("x"));
    }
    #[test]
    fn deleted_designs_come_back() {
        let d = Db::memory().unwrap();
        let x = Design { id: "a".into(), ..starters::blank() };
        d.design_put(&x).unwrap();
        d.design_gone("a", true).unwrap();
        assert!(d.design("a").is_err() && d.design_count().unwrap() == 0);
        d.design_gone("a", false).unwrap();
        assert_eq!(d.design("a").unwrap(), x);
    }
}
