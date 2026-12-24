// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Designs, starter designs, label sizes and pictures.
use super::{App, AppState, file_path, name, work};
use crate::core::model::*;
use crate::core::{starters, stock};
use crate::db::{AssetInfo, Saved, new_id};
use crate::engine::run::check_design;
use crate::error::{AppError, Res};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde::{Deserialize, Serialize};

#[tauri::command]
pub async fn designs(app: AppState<'_>) -> Res<Vec<Saved>> {
    work(&app, |a| a.db.designs()).await
}

#[tauri::command]
pub async fn design_save(app: AppState<'_>, mut design: Design) -> Res<Design> {
    work(&app, move |a| {
        check_design(&design)?;
        design.name = name(&design.name, "label")?;
        if design.id.is_empty() {
            design.id = new_id("d");
        }
        if design.id.len() > 80 {
            return Err(AppError::internal("design id"));
        }
        if !a.db.design_known(&design.id)? {
            let taken: Vec<String> = a.db.designs()?.into_iter().map(|d| d.design.name).collect();
            design.name = unused_name(&design.name, &taken);
        }
        a.db.design_put(&design)?;
        Ok(design)
    })
    .await
}

#[tauri::command]
pub async fn design_delete(app: AppState<'_>, id: String) -> Res<()> {
    work(&app, move |a| a.db.design_gone(&id, true)).await
}

#[tauri::command]
pub async fn design_restore(app: AppState<'_>, id: String) -> Res<()> {
    work(&app, move |a| {
        a.db.design_gone(&id, false)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StarterDto {
    #[serde(flatten)]
    starter: starters::Starter,
    /// Something to show in it.
    record: Option<Record>,
}

#[tauri::command]
pub async fn starters_list() -> Vec<StarterDto> {
    let tables = starters::tables();
    starters::all()
        .into_iter()
        .map(|s| {
            let t = s.design.table.as_ref().and_then(|t| tables.iter().find(|x| x.id == t));
            let record = t.and_then(|t| Some(t.columns.iter().cloned().zip(t.rows.get(starters::shows(s.id))?.iter().cloned()).collect()));
            StarterDto { starter: s, record }
        })
        .collect()
}

/// A copy of a starter, with its sample table and counters in place.
#[tauri::command]
pub async fn starter_use(app: AppState<'_>, id: String) -> Res<Design> {
    work(&app, move |a| {
        let s = starters::all().into_iter().find(|s| s.id == id).ok_or_else(|| AppError::internal("no such starter"))?;
        a.db.stage_samples(&s.design)?;
        let taken: Vec<String> = a.db.designs()?.into_iter().map(|d| d.design.name).collect();
        let d = Design { id: new_id("d"), name: unused_name(&s.design.name, &taken), ..s.design };
        a.db.design_put(&d)?;
        Ok(d)
    })
    .await
}

fn unused_name(want: &str, taken: &[String]) -> String {
    let mut n = want.to_owned();
    let mut i = 2;
    while taken.iter().any(|t| t.eq_ignore_ascii_case(&n)) {
        n = format!("{want} {i}");
        i += 1;
    }
    n
}

#[derive(Serialize)]
pub struct ShelfDto {
    vendor: String,
    items: Vec<Stock>,
}
#[tauri::command]
pub async fn stocks(app: AppState<'_>) -> Res<Vec<ShelfDto>> {
    work(&app, |a| {
        let mut out = vec![ShelfDto { vendor: "My sizes".into(), items: a.db.stocks()? }];
        out.extend(stock::shelves().into_iter().map(|s| ShelfDto { vendor: s.vendor.into(), items: s.items }));
        Ok(out)
    })
    .await
}
#[tauri::command]
pub async fn stock_save(app: AppState<'_>, mut stock: Stock) -> Res<Stock> {
    work(&app, move |a| {
        stock::check(&stock).map_err(|e| AppError::new("stock", e, "Change the size."))?;
        stock.name = name(&stock.name, "size")?;
        stock.vendor = "My sizes".into();
        if !stock.id.starts_with("own-") {
            stock.id = new_id("own-");
        }
        a.db.stock_put(&stock)?;
        Ok(stock)
    })
    .await
}
#[tauri::command]
pub async fn stock_delete(app: AppState<'_>, id: String) -> Res<()> {
    work(&app, move |a| a.db.stock_drop(&id)).await
}

pub const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];

#[tauri::command]
pub async fn assets(app: AppState<'_>) -> Res<Vec<AssetInfo>> {
    work(&app, |a| a.db.assets()).await
}
#[tauri::command]
pub async fn asset_add(app: AppState<'_>, path: String) -> Res<AssetInfo> {
    work(&app, move |a| {
        let p = file_path(&path, &PICTURES)?;
        let n = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        a.pictures.add(&a.db, &n, &std::fs::read(&p)?)
    })
    .await
}
/// A picture pasted or dropped, sent as plain bytes.
#[tauri::command]
pub async fn asset_paste(app: AppState<'_>, request: tauri::ipc::Request<'_>) -> Res<AssetInfo> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err(AppError::internal("picture body")) };
    let bytes = bytes.clone();
    work(&app, move |a| a.pictures.add(&a.db, "Pasted picture", &bytes)).await
}

/// A design in a file, with its pictures.
#[derive(Serialize, Deserialize)]
struct File {
    tagpress: u32,
    design: Design,
    #[serde(default)]
    assets: Vec<Asset>,
    #[serde(default)]
    columns: Vec<String>,
}
#[derive(Serialize, Deserialize)]
pub struct Asset {
    pub id: String,
    pub name: String,
    pub png: String,
}

#[tauri::command]
pub async fn design_export(app: AppState<'_>, design: Design, path: String) -> Res<()> {
    work(&app, move |a| {
        let p = file_path(&path, &["tagpress"])?;
        check_design(&design)?;
        let mut assets = vec![];
        for o in &design.objects {
            if let Kind::Image { asset, .. } = &o.kind
                && !assets.iter().any(|x: &Asset| x.id == *asset)
                && let Some((n, png)) = a.db.asset(asset)?
            {
                assets.push(Asset { id: asset.clone(), name: n, png: B64.encode(png) });
            }
        }
        // Column names travel along, the records stay here: they may hold addresses.
        let columns = design.table.as_ref().and_then(|t| a.db.table(t).ok()).map(|t| t.columns).unwrap_or_default();
        std::fs::write(p, serde_json::to_vec_pretty(&File { tagpress: 1, design, assets, columns })?)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn design_import(app: AppState<'_>, path: String) -> Res<Design> {
    work(&app, move |a| {
        let p = file_path(&path, &["tagpress"])?;
        let bad = || AppError::new("file", "This is not a Tagpress label, or it is damaged.", "Ask for the file again, or choose another one.");
        if std::fs::metadata(&p)?.len() > 300 * 1024 * 1024 {
            return Err(bad());
        }
        let f: File = serde_json::from_slice(&std::fs::read(&p)?).map_err(|_| bad())?;
        if f.tagpress != 1 {
            return Err(AppError::new("file", "This label was made with a newer Tagpress.", "Update Tagpress, then open it again."));
        }
        check_design(&f.design)?;
        let mut d = f.design;
        take_assets(&a, &f.assets, std::slice::from_mut(&mut d))?;
        let known = match &d.table {
            Some(t) => a.db.table_exists(t)?,
            None => true,
        };
        if !known {
            // An empty table with the right columns, ready to fill in.
            let id = new_id("t");
            let columns = super::tables::columns_ok(&f.columns).map_err(|_| bad())?;
            let blank = vec![String::new(); columns.len()];
            a.db.table_put(&id, &format!("{} records", d.name), &columns, None, &[blank])?;
            d.table = Some(id);
        }
        let taken: Vec<String> = a.db.designs()?.into_iter().map(|d| d.design.name).collect();
        d.id = new_id("d");
        d.name = unused_name(&name(&d.name, "label")?, &taken);
        a.db.design_put(&d)?;
        Ok(d)
    })
    .await
}

/// Bring pictures in, and point designs at them.
pub fn take_assets(a: &App, assets: &[Asset], designs: &mut [Design]) -> Res<()> {
    for x in assets {
        let bytes = B64.decode(&x.png).map_err(|_| AppError::new("file", "A picture in this file is damaged.", "Ask for the file again."))?;
        let new = a.pictures.add(&a.db, &x.name, &bytes)?.id;
        for o in designs.iter_mut().flat_map(|d| &mut d.objects) {
            if let Kind::Image { asset, .. } = &mut o.kind
                && *asset == x.id
            {
                *asset = new.clone();
            }
        }
    }
    Ok(())
}
