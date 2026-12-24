// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Finished labels for the screen, as vector paths.
use super::{App, AppState, work};
use crate::core::job::Counter;
use crate::core::model::*;
use crate::core::path::{Path, Tf};
use crate::core::scene::{self, BarInfo, Device, Op, Rgb};
use crate::core::{raster, stock, symbols, template};
use crate::engine::run;
use crate::error::Res;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::PoisonError;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "t")]
pub enum Mark {
    Fill { d: String, c: String },
    Line { d: String, c: String, w: f64, dash: Option<f64> },
    Pic { src: String, m: [f64; 6], w: u32, h: u32, clip: [f64; 4], turn: [f64; 6] },
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Piece {
    id: String,
    marks: Vec<Mark>,
    ink: Option<[f64; 4]>,
    bar: Option<BarInfo>,
    /// Widths that give whole printer dots, just smaller and just larger than now.
    widths: Option<[f64; 2]>,
    size: Option<f64>,
    text: Option<String>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Label {
    w: f64,
    h: f64,
    outline: String,
    pieces: Vec<Piece>,
    issues: Vec<Issue>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    design: Design,
    /// Rows of the design's table.
    #[serde(default)]
    ids: Vec<i64>,
    /// Or records sent along.
    #[serde(default)]
    records: Vec<Record>,
    /// Place of the first one in the job, from one.
    #[serde(default)]
    first: u64,
    #[serde(default)]
    total: u64,
}

pub fn preview(app: &App, d: &Design, rec: &Record, ctx: &Ctx) -> Label {
    let dev = Device::dpi(d.dpi, d.mono);
    let s = scene::build(d, rec, ctx, dev, &app.fonts(), &|id| app.pictures.get(&app.db, id));
    // A black-only printer has one ink, whatever colour was chosen.
    let css = |c: &Rgb| if d.mono { if c.light() < 0.5 { "#000000".to_owned() } else { "#ffffff".to_owned() } } else { c.css() };
    let mut pieces = Vec::with_capacity(s.items.len());
    for (i, it) in s.items.iter().enumerate() {
        let mut marks = vec![];
        for op in &it.ops {
            marks.push(match op {
                Op::Fill { path, color } => Mark::Fill { d: path.svg(), c: css(color) },
                Op::Stroke { path, width, color, dash } => Mark::Line { d: path.svg(), c: css(color), w: *width, dash: *dash },
                Op::Bars { dots, color } => {
                    let mut p = Path::default();
                    for b in dots {
                        p.extend(Path::rect(f64::from(b[0]) / dev.dx, f64::from(b[1]) / dev.dy, f64::from(b[2]) / dev.dx, f64::from(b[3]) / dev.dy));
                    }
                    Mark::Fill { d: p.svg(), c: css(color) }
                }
                Op::Picture { image, key, place, clip, turn, tone, threshold } => {
                    if d.mono {
                        let id = Sha256::digest(format!("{key}{place:?}{clip:?}{turn:?}{tone:?}{threshold}{dev:?}{}x{}", s.w, s.h)).iter().take(12).map(|b| format!("{b:02x}")).collect::<String>();
                        let known = app.proofs.lock().unwrap_or_else(PoisonError::into_inner).get(&id).is_some();
                        let (w, h) = ((s.w * dev.dx).round() as u32, (s.h * dev.dy).round() as u32);
                        if !known && let Some(png) = proof(&s, i) {
                            app.proofs.lock().unwrap_or_else(PoisonError::into_inner).put(id.clone(), png);
                        }
                        Mark::Pic { src: format!("proof/{id}"), m: Tf::scale(1.0 / dev.dx, 1.0 / dev.dy).0, w, h, clip: [0.0, 0.0, s.w, s.h], turn: Tf::at(0.0, 0.0).0 }
                    } else {
                        Mark::Pic { src: format!("asset/{key}"), m: place.0, w: image.width(), h: image.height(), clip: *clip, turn: turn.0 }
                    }
                }
            });
        }
        let widths = it.bar.as_ref().map(|b| [scene::width_for(b, b.module_dots.saturating_sub(1).max(1), dev), scene::width_for(b, b.module_dots + 1, dev)]);
        pieces.push(Piece { id: it.id.clone(), marks, ink: it.ink, bar: it.bar.clone(), widths, size: it.size, text: it.text.clone() });
    }
    Label { w: s.w, h: s.h, outline: scene::outline(&d.stock).svg(), pieces, issues: s.issues }
}

/// One picture as black dots on nothing, exactly as the printer gets it.
fn proof(s: &scene::Scene, item: usize) -> Option<Vec<u8>> {
    let r = raster::render(s, 0, &|i| i == item).ok()?;
    let mut out = image::RgbaImage::new(r.w, r.h);
    for (o, p) in out.pixels_mut().zip(r.rgb.as_chunks::<3>().0) {
        o.0 = [0, 0, 0, if Rgb(p[0], p[1], p[2]).light() < 0.5 { 255 } else { 0 }];
    }
    let mut png = std::io::Cursor::new(vec![]);
    out.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

fn context(counters: &[Counter], at: u64, total: u64) -> Ctx {
    let on = at.saturating_sub(1) as i64;
    Ctx { now: template::now(), record: at, records: total, copy: 1, copies: 1, counters: counters.iter().map(|c| (c.name.clone(), c.show(c.next.saturating_add(c.step.saturating_mul(on))))).collect() }
}

#[tauri::command]
pub async fn render(app: AppState<'_>, ask: Ask) -> Res<Vec<Label>> {
    work(&app, move |a| {
        run::check_design(&ask.design)?;
        let mut recs = ask.records;
        if let (false, Some(t)) = (ask.ids.is_empty(), ask.design.table.as_ref()) {
            let t = a.db.table(t)?;
            recs.extend(a.db.some_lines(&ask.ids)?.iter().map(|l| run::record(&t, l)));
        }
        if recs.is_empty() {
            recs.push(Record::new());
        }
        let counters = a.db.counters()?;
        let total = ask.total.max(recs.len() as u64);
        Ok(recs.iter().take(200).enumerate().map(|(i, r)| preview(&a, &ask.design, r, &context(&counters, ask.first.max(1) + i as u64, total))).collect())
    })
    .await
}

/// Small pictures of designs, each with a fitting record.
#[tauri::command]
pub async fn thumbs(app: AppState<'_>, designs: Vec<Design>, records: Vec<Option<Record>>) -> Res<Vec<Label>> {
    work(&app, move |a| {
        let counters = a.db.counters()?;
        let mut out = vec![];
        for (i, d) in designs.iter().take(200).enumerate() {
            run::check_design(d)?;
            let rec = match (records.get(i).cloned().flatten(), &d.table) {
                (Some(r), _) => r,
                (None, Some(t)) => match a.db.table(t) {
                    Ok(t) => a.db.lines(&t.id, "", None, 0, 1)?.lines.first().map(|l| run::record(&t, l)).unwrap_or_default(),
                    Err(_) => Record::new(),
                },
                _ => Record::new(),
            };
            // A starter's counters are only made once it is used.
            let mut ctx = context(&counters, 1, 1);
            for name in used_counters(d) {
                ctx.counters.entry(name).or_insert_with(|| "0042".into());
            }
            out.push(preview(&a, d, &rec, &ctx));
        }
        Ok(out)
    })
    .await
}

/// Names of the counters a design prints.
pub fn used_counters(d: &Design) -> Vec<String> {
    let text = serde_json::to_string(&d.objects).unwrap_or_default();
    text.split("{#counter:").skip(1).filter_map(|s| s.split(['}', '|']).next()).map(|s| s.trim().to_owned()).collect()
}

#[derive(Serialize)]
pub struct SymbolDto {
    id: &'static str,
    name: &'static str,
    d: &'static [String],
}
#[derive(Serialize)]
pub struct SymbolGroup {
    name: &'static str,
    items: Vec<SymbolDto>,
}
#[tauri::command]
pub async fn symbol_library() -> Vec<SymbolGroup> {
    symbols::library().iter().map(|g| SymbolGroup { name: &g.group, items: g.items.iter().map(|s| SymbolDto { id: &s.id, name: &s.name, d: &s.d }).collect() }).collect()
}

/// The die-cut outline of a label size.
#[tauri::command]
pub async fn outline(stock: Stock) -> Res<String> {
    stock::check(&stock).map_err(|e| crate::error::AppError::new("stock", e, "Change the size."))?;
    Ok(scene::outline(&stock).svg())
}
