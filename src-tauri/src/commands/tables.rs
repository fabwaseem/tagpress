// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Tables of records, and counters.
use super::{AppState, file_path, name, work};
use crate::core::job::Counter;
use crate::core::tables::{self, MAX_COLS, MAX_ROWS, Sheet};
use crate::db::{Found, Line, Source, TableInfo, new_id};
use crate::engine::run;
use crate::error::{AppError, Res};
use serde::Serialize;

const FILES: [&str; 9] = ["csv", "tsv", "txt", "xlsx", "xlsm", "xls", "xlsb", "ods", "tab"];

fn plain(e: String) -> AppError {
    AppError::new("table", e, "Check the file in a spreadsheet program, then try again.")
}

#[tauri::command]
pub async fn tables(app: AppState<'_>) -> Res<Vec<TableInfo>> {
    work(&app, |a| a.db.tables()).await
}
#[tauri::command]
pub async fn lines(app: AppState<'_>, table: String, find: String, sort: Option<(usize, bool)>, offset: i64, limit: i64) -> Res<Found> {
    work(&app, move |a| {
        a.db.table(&table)?;
        a.db.lines(&table, &find, sort.filter(|s| s.0 < MAX_COLS), offset.max(0), limit.clamp(1, 500))
    })
    .await
}
/// Every row number that matches, for “select all” and for stepping through records.
#[tauri::command]
pub async fn line_ids(app: AppState<'_>, table: String, find: String, sort: Option<(usize, bool)>) -> Res<Vec<i64>> {
    work(&app, move |a| Ok(a.db.lines(&table, &find, sort.filter(|s| s.0 < MAX_COLS), 0, -1)?.lines.iter().map(|l| l.id).collect())).await
}
#[tauri::command]
pub async fn some_lines(app: AppState<'_>, ids: Vec<i64>) -> Res<Vec<Line>> {
    work(&app, move |a| a.db.some_lines(&ids[..ids.len().min(500)])).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    #[serde(flatten)]
    sheet: Sheet,
    total: usize,
}
#[tauri::command]
pub async fn table_look(app: AppState<'_>, path: String, sheet: Option<String>, headers: bool) -> Res<Look> {
    work(&app, move |_| {
        let mut s = tables::read(&file_path(&path, &FILES)?, sheet.as_deref(), headers).map_err(plain)?;
        let total = s.rows.len();
        s.rows.truncate(50);
        Ok(Look { sheet: s, total })
    })
    .await
}
#[tauri::command]
pub async fn table_import(app: AppState<'_>, path: String, sheet: Option<String>, headers: bool, title: String) -> Res<TableInfo> {
    work(&app, move |a| {
        let s = tables::read(&file_path(&path, &FILES)?, sheet.as_deref(), headers).map_err(plain)?;
        let id = new_id("t");
        a.db.table_put(&id, &name(&title, "table")?, &s.columns, Some(&Source { path, sheet, headers }), &s.rows)?;
        a.db.table(&id)
    })
    .await
}
/// Read the same file again.
#[tauri::command]
pub async fn table_refresh(app: AppState<'_>, id: String) -> Res<TableInfo> {
    work(&app, move |a| {
        let t = a.db.table(&id)?;
        let src = t.source.ok_or_else(|| AppError::new("table", "This table was typed in, so there is no file to read again.", "Change it here, or import a file."))?;
        let s = tables::read(&file_path(&src.path, &FILES)?, src.sheet.as_deref(), src.headers).map_err(plain)?;
        a.db.table_put(&id, &t.name, &s.columns, Some(&src), &s.rows)?;
        a.db.table(&id)
    })
    .await
}

pub fn columns_ok(c: &[String]) -> Res<Vec<String>> {
    let c: Vec<String> = c.iter().map(|x| x.trim().replace(['{', '}', '|'], "")).collect();
    let mut seen: Vec<String> = c.iter().map(|x| x.to_lowercase()).collect();
    seen.sort();
    if c.is_empty() || c.len() > MAX_COLS || c.iter().any(|x| x.is_empty() || x.starts_with('#')) || seen.windows(2).any(|w| w[0] == w[1]) {
        return Err(AppError::new("columns", "Every column needs its own name.", "Names cannot be empty, start with #, or appear twice."));
    }
    Ok(c)
}

#[tauri::command]
pub async fn table_new(app: AppState<'_>, title: String, columns: Vec<String>, rows: Vec<Vec<String>>) -> Res<TableInfo> {
    work(&app, move |a| {
        let c = columns_ok(&columns)?;
        if rows.len() > MAX_ROWS {
            return Err(AppError::new("table", format!("A table can hold up to {MAX_ROWS} rows."), "Split the list into parts."));
        }
        let id = new_id("t");
        a.db.table_put(&id, &name(&title, "table")?, &c, None, &rows)?;
        a.db.table(&id)
    })
    .await
}
/// Text copied from a spreadsheet, as cells.
#[tauri::command]
pub async fn cells_from_text(app: AppState<'_>, text: String, headers: bool) -> Res<Sheet> {
    work(&app, move |_| tables::csv(text.as_bytes(), headers).map_err(plain)).await
}
#[tauri::command]
pub async fn table_rename(app: AppState<'_>, id: String, title: String) -> Res<()> {
    work(&app, move |a| a.db.table_name(&id, &name(&title, "table")?)).await
}
#[tauri::command]
pub async fn table_delete(app: AppState<'_>, id: String) -> Res<()> {
    work(&app, move |a| a.db.table_gone(&id, true)).await
}
#[tauri::command]
pub async fn table_restore(app: AppState<'_>, id: String) -> Res<()> {
    work(&app, move |a| a.db.table_gone(&id, false)).await
}
#[tauri::command]
pub async fn table_columns(app: AppState<'_>, id: String, names: Vec<String>, from: Vec<Option<usize>>) -> Res<TableInfo> {
    work(&app, move |a| {
        let n = columns_ok(&names)?;
        if n.len() != from.len() {
            return Err(AppError::internal("columns differ"));
        }
        a.db.columns(&id, &n, &from)?;
        a.db.table(&id)
    })
    .await
}
#[tauri::command]
pub async fn cell_set(app: AppState<'_>, row: i64, col: usize, value: String) -> Res<()> {
    work(&app, move |a| {
        if col >= MAX_COLS || value.len() > 20_000 {
            return Err(AppError::new("cell", "This text is too long for a cell.", "Keep it under 20,000 letters."));
        }
        a.db.cell(row, col, &value)
    })
    .await
}
#[tauri::command]
pub async fn lines_add(app: AppState<'_>, table: String, lines: Vec<Line>) -> Res<Vec<i64>> {
    work(&app, move |a| {
        if a.db.table(&table)?.rows as usize + lines.len() > MAX_ROWS {
            return Err(AppError::new("table", format!("A table can hold up to {MAX_ROWS} rows."), "Split the list into parts."));
        }
        a.db.add_lines(&table, &lines)
    })
    .await
}
#[tauri::command]
pub async fn lines_delete(app: AppState<'_>, ids: Vec<i64>) -> Res<Vec<Line>> {
    work(&app, move |a| a.db.drop_lines(&ids)).await
}
#[tauri::command]
pub async fn lines_design(app: AppState<'_>, ids: Vec<i64>, design: Option<String>) -> Res<()> {
    work(&app, move |a| a.db.line_design(&ids, design.as_deref())).await
}
#[tauri::command]
pub async fn column_values(app: AppState<'_>, table: String, field: String) -> Res<Vec<String>> {
    work(&app, move |a| Ok(run::tally(&run::records(&a.db, &run::Rows::All { table })?, &field))).await
}
#[tauri::command]
pub async fn table_export(app: AppState<'_>, id: String, path: String) -> Res<()> {
    work(&app, move |a| {
        let p = file_path(&path, &["csv"])?;
        let t = a.db.table(&id)?;
        let mut w = csv::Writer::from_writer(vec![0xef, 0xbb, 0xbf]);
        w.write_record(t.columns.iter().map(|c| tables::harmless(c).into_owned())).map_err(AppError::internal)?;
        for l in a.db.all_lines(&id)? {
            let cells = l.cells.iter().map(|c| tables::harmless(c).into_owned()).chain(std::iter::repeat(String::new())).take(t.columns.len());
            w.write_record(cells).map_err(AppError::internal)?;
        }
        std::fs::write(p, w.into_inner().map_err(AppError::internal)?)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn counters(app: AppState<'_>) -> Res<Vec<Counter>> {
    work(&app, |a| a.db.counters()).await
}
#[tauri::command]
pub async fn counter_save(app: AppState<'_>, old: Option<String>, mut counter: Counter) -> Res<()> {
    work(&app, move |a| {
        counter.name = name(&counter.name, "counter")?.replace(['{', '}', '|', ':'], "");
        if counter.name.trim().is_empty() || counter.step == 0 || counter.width > 20 {
            return Err(AppError::new("counter", "This counter would never move.", "Use a step such as 1, and at most 20 digits."));
        }
        let taken = a.db.counters()?.iter().any(|c| c.name.eq_ignore_ascii_case(&counter.name) && !old.as_ref().is_some_and(|o| o.eq_ignore_ascii_case(&c.name)));
        if taken {
            return Err(AppError::new("counter", format!("There is already a counter called “{}”.", counter.name), "Choose another name."));
        }
        a.db.counter_put(old.as_deref(), &counter)
    })
    .await
}
#[tauri::command]
pub async fn counter_delete(app: AppState<'_>, title: String) -> Res<()> {
    work(&app, move |a| a.db.counter_drop(&title)).await
}
