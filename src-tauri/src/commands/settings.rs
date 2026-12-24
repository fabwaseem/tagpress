// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Settings, backup and windows.
use super::library::{Asset, take_assets};
use super::{App, AppState, file_path, work};
use crate::core::job::Counter;
use crate::core::model::{Design, Stock};
use crate::core::text::FamilyInfo;
use crate::db::Line;
use crate::engine::printers::Printer;
use crate::error::{AppError, Res};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::PoisonError;
use tauri::{Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Boot {
    version: String,
    settings: BTreeMap<String, String>,
    data_dir: String,
    updates: bool,
    /// Label files to open, from a double click in Explorer.
    files: Vec<String>,
}
#[tauri::command]
pub async fn boot(app: AppState<'_>, handle: tauri::AppHandle, window: tauri::WebviewWindow) -> Res<Boot> {
    let version = handle.package_info().version.to_string();
    let main = window.label() == "main";
    work(&app, move |a| {
        let files = if main { std::mem::take(&mut *a.waiting.lock().unwrap_or_else(PoisonError::into_inner)) } else { vec![] };
        let mut settings = a.db.settings()?;
        // Left over from versions that had licence keys.
        settings.remove("licence");
        Ok(Boot { version, settings, data_dir: a.data_dir.display().to_string(), updates: crate::updates_enabled(), files })
    })
    .await
}
#[tauri::command]
pub async fn fonts(app: AppState<'_>) -> Res<Vec<FamilyInfo>> {
    work(&app, |a| Ok(a.fonts().families())).await
}

/// Settings the interface may write.
const KEYS: [&str; 16] = ["theme", "units", "printer", "table", "design", "grid", "snap", "rulers", "side", "lists", "quickTop", "quickDesign", "quickPrinter", "toured", "pngDpi", "roll"];
#[tauri::command]
pub async fn setting_set(app: AppState<'_>, handle: tauri::AppHandle, key: String, value: String) -> Res<()> {
    if !KEYS.contains(&key.as_str()) || value.len() > 4000 {
        return Err(AppError::internal(format!("setting {key}")));
    }
    if key == "theme" {
        let _ = handle.emit("theme", &value);
    }
    work(&app, move |a| a.db.set(&key, &value)).await
}

#[derive(Serialize, Deserialize)]
struct Backup {
    tagpress: String,
    designs: Vec<Design>,
    tables: Vec<BackupTable>,
    counters: Vec<Counter>,
    printers: Vec<Printer>,
    stocks: Vec<Stock>,
    assets: Vec<Asset>,
}
#[derive(Serialize, Deserialize)]
struct BackupTable {
    id: String,
    name: String,
    columns: Vec<String>,
    lines: Vec<Line>,
}

#[tauri::command]
pub async fn export_data(app: AppState<'_>, path: String) -> Res<()> {
    work(&app, move |a| {
        let p = file_path(&path, &["json"])?;
        let mut tables = vec![];
        for t in a.db.tables()? {
            tables.push(BackupTable { lines: a.db.all_lines(&t.id)?, id: t.id, name: t.name, columns: t.columns });
        }
        let mut assets = vec![];
        for i in a.db.assets()? {
            if let Some((name, png)) = a.db.asset(&i.id)? {
                assets.push(Asset { id: i.id, name, png: B64.encode(png) });
            }
        }
        let b = Backup {
            tagpress: "backup".into(),
            designs: a.db.designs()?.into_iter().map(|d| d.design).collect(),
            tables,
            counters: a.db.counters()?,
            printers: a.db.printers()?,
            stocks: a.db.stocks()?,
            assets,
        };
        std::fs::write(p, serde_json::to_vec(&b)?)?;
        Ok(())
    })
    .await
}

#[derive(Serialize)]
pub struct Restored {
    designs: usize,
    tables: usize,
}
/// Bring back what is missing. Things that are still here stay as they are.
#[tauri::command]
pub async fn restore_data(app: AppState<'_>, path: String) -> Res<Restored> {
    work(&app, move |a| {
        let p = file_path(&path, &["json"])?;
        let bad = || AppError::new("file", "This is not a Tagpress backup, or it is damaged.", "Choose the file made with “Save a backup”.");
        let mut b: Backup = serde_json::from_slice(&std::fs::read(p)?).map_err(|_| bad())?;
        if b.tagpress != "backup" {
            return Err(bad());
        }
        let mut fresh = vec![];
        for d in std::mem::take(&mut b.designs) {
            crate::engine::run::check_design(&d)?;
            if !a.db.design_known(&d.id)? {
                fresh.push(d);
            }
        }
        take_assets(&a, &b.assets, &mut fresh)?;
        let mut tables = 0;
        for t in &b.tables {
            if !a.db.table_exists(&t.id)? {
                a.db.table_put(&t.id, &t.name, &t.columns, None, &[])?;
                let lines: Vec<Line> = t.lines.iter().map(|l| Line { id: 0, ..l.clone() }).collect();
                a.db.add_lines(&t.id, &lines)?;
                tables += 1;
            }
        }
        for d in &fresh {
            a.db.design_put(d)?;
        }
        let have = a.db.counters()?;
        for c in b.counters.iter().filter(|c| !have.iter().any(|h| h.name.eq_ignore_ascii_case(&c.name))) {
            a.db.counter_put(None, c)?;
        }
        let have = a.db.printers()?;
        for p in b.printers.iter().filter(|p| p.check().is_ok() && !have.iter().any(|h| h.id == p.id)) {
            a.db.printer_put(p)?;
        }
        let have = a.db.stocks()?;
        for s in b.stocks.iter().filter(|s| crate::core::stock::check(s).is_ok() && !have.iter().any(|h| h.id == s.id)) {
            a.db.stock_put(s)?;
        }
        Ok(Restored { designs: fresh.len(), tables })
    })
    .await
}

fn opened<E: std::fmt::Display>(r: Result<(), E>) -> Res<()> {
    r.map_err(|e| {
        tracing::warn!(%e, "open");
        AppError::new("open", "Windows could not open that.", "Open it yourself in File Explorer or your browser.")
    })
}
#[tauri::command]
pub fn show_data_folder(app: AppState<'_>, handle: tauri::AppHandle) -> Res<()> {
    opened(handle.opener().open_path(app.data_dir.display().to_string(), None::<&str>))
}
/// Only files this app has written: they are in the history.
#[tauri::command]
pub async fn show_in_folder(app: AppState<'_>, handle: tauri::AppHandle, path: String) -> Res<()> {
    let known = work(&app, {
        let p = path.clone();
        move |a: std::sync::Arc<App>| Ok(a.db.jobs()?.iter().any(|j| j.note == p))
    })
    .await?;
    if !known || !std::path::Path::new(&path).exists() {
        return Err(AppError::new("not_found", "That file is no longer there.", "It may have been moved or renamed."));
    }
    opened(handle.opener().reveal_item_in_dir(path))
}
/// The maker's page or the source code, from the About screen.
#[tauri::command]
pub fn open_website(handle: tauri::AppHandle, source: bool) -> Res<()> {
    let page = if source { "https://github.com/fabwaseem/tagpress" } else { "https://fabwaseem.com/" };
    opened(handle.opener().open_url(page, None::<&str>))
}
#[tauri::command]
pub async fn open_quick(handle: tauri::AppHandle) -> Res<()> {
    crate::quick_window(&handle)
}
#[tauri::command]
pub fn open_main(handle: tauri::AppHandle) {
    if let Some(w) = handle.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
