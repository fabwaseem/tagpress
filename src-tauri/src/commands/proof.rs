// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The label check: food rules, worn barcodes, changes, and photos of what came out of the printer.
use super::{App, AppState, file_path, work};
use crate::core::check;
use crate::core::food::SOURCES;
use crate::core::scene::Device;
use crate::core::stress::Trial;
use crate::engine::proof::{self, Proof};
use crate::engine::run::{self, Progress, Request, Tools};
use crate::error::{AppError, Res};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::sync::PoisonError;
use tauri::ipc::Channel;
use tauri_plugin_opener::OpenerExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    #[serde(flatten)]
    proof: Proof,
    /// Pictures of the damaged barcodes, in the order of `codes` and their trials.
    pictures: Vec<Vec<String>>,
}

/// The damaged barcode as the reader saw it, small enough for the screen.
fn picture(a: &App, t: &Trial) -> Option<String> {
    let p = &t.picture;
    // Leave the empty border out.
    let (x, y, w, h) = (p.pad / 2, p.pad / 2, p.w - p.pad, p.h - p.pad);
    let img = image::GrayImage::from_fn(w as u32, h as u32, |i, j| image::Luma([p.luma[(y + j as usize) * p.w + x + i as usize]]));
    let most = 420;
    let img = if img.width() > most { image::imageops::resize(&img, most, (img.height() * most / img.width()).max(1), image::imageops::FilterType::Triangle) } else { img };
    let id = Sha256::digest(img.as_raw()).iter().take(12).map(|b| format!("{b:02x}")).collect::<String>();
    let mut png = std::io::Cursor::new(vec![]);
    img.write_to(&mut png, image::ImageFormat::Png).ok()?;
    a.proofs.lock().unwrap_or_else(PoisonError::into_inner).put(id.clone(), png.into_inner());
    Some(id)
}

fn run_proof(a: &App, request: &Request, at: usize, one: bool, wear: bool, stop: &std::sync::atomic::AtomicBool, tick: run::Tick) -> Res<(Proof, run::Ready)> {
    let ready = run::prepare(&a.db, request)?;
    let fonts = a.fonts();
    let t = Tools { db: &a.db, fonts: &fonts, pictures: &a.pictures, sys: &*a.sys, stop };
    let p = proof::proof(&t, &ready, at, one, wear, tick)?;
    Ok((p, ready))
}

#[tauri::command]
pub async fn proof_labels(app: AppState<'_>, request: Request, at: usize, one: Option<bool>, wear: bool, job: u32, progress: Channel<Progress>) -> Res<Shown> {
    let stop = app.stop_flag(job);
    work(&app, move |a| {
        let (proof, _) = run_proof(&a, &request, at, one.unwrap_or_default(), wear, &stop, &|p| {
            let _ = progress.send(p);
        })?;
        let pictures = proof.codes.iter().map(|c| c.strength.trials.iter().filter_map(|t| picture(&a, t)).collect()).collect();
        Ok(Shown { proof, pictures })
    })
    .await
}

/// The check as a PDF to keep with the batch papers.
#[tauri::command]
pub async fn proof_sheet(app: AppState<'_>, request: Request, at: usize, path: String, job: u32, progress: Channel<Progress>) -> Res<()> {
    let stop = app.stop_flag(job);
    work(&app, move |a| {
        let to = file_path(&path, &["pdf"])?;
        let tick = |p| {
            let _ = progress.send(p);
        };
        let (mut p, ready) = run_proof(&a, &request, at, false, false, &stop, &tick)?;
        p.codes = run_proof(&a, &request, at, false, true, &stop, &tick)?.0.codes;
        let fonts = a.fonts();
        let t = Tools { db: &a.db, fonts: &fonts, pictures: &a.pictures, sys: &*a.sys, stop: &stop };
        std::fs::write(&to, proof::sheet(&t, &ready, &p, at)).map_err(|e| AppError::new("write", format!("The PDF could not be saved: {e}"), "Choose another folder, or close the file if it is open."))
    })
    .await
}

/// Open the text a rule comes from. Only addresses that are built in.
#[tauri::command]
pub fn open_source(handle: tauri::AppHandle, id: String) -> Res<()> {
    let s = SOURCES.iter().find(|s| s.id == id).ok_or_else(|| AppError::new("source", "This source is not known.", "Nothing was opened."))?;
    handle.opener().open_url(s.url, None::<&str>).map_err(|_| AppError::new("browser", "Windows could not open the browser.", format!("The address is {}.", s.url)))
}

#[derive(Serialize)]
pub struct Code {
    kind: String,
    text: String,
    /// Rows whose label should carry this code, from one.
    rows: Vec<usize>,
}

/// Read every barcode in a photo or scan of printed labels and say which rows they belong to.
#[tauri::command]
pub async fn read_photo(app: AppState<'_>, path: String, request: Request) -> Res<Vec<Code>> {
    work(&app, move |a| {
        let p = file_path(&path, &["png", "jpg", "jpeg", "bmp", "webp"])?;
        let bad = |m: String| AppError::new("photo", m, "Use a JPG or PNG photo, or a scan.");
        let size = std::fs::metadata(&p).map_err(|_| bad("That photo cannot be opened.".into()))?.len();
        if size > 60_000_000 {
            return Err(bad("That photo is larger than 60 MB.".into()));
        }
        let mut r = image::ImageReader::open(&p).and_then(image::ImageReader::with_guessed_format).map_err(|_| bad("That photo cannot be opened.".into()))?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(20_000);
        limits.max_image_height = Some(20_000);
        limits.max_alloc = Some(512 * 1024 * 1024);
        r.limits(limits);
        let img = r.decode().map_err(|_| bad("That file is not a photo Tagpress can read.".into()))?;
        let img = if img.width().max(img.height()) > 3200 { img.resize(3200, 3200, image::imageops::FilterType::Triangle) } else { img };
        let grey = img.to_luma8();
        let (w, h) = grey.dimensions();
        let found = check::read_photo(grey.into_raw(), w, h);
        let ready = run::prepare(&a.db, &request)?;
        let fonts = a.fonts();
        let stop = Default::default();
        let t = Tools { db: &a.db, fonts: &fonts, pictures: &a.pictures, sys: &*a.sys, stop: &stop };
        let dev = Device::dpi(ready.design.dpi, ready.design.mono);
        let plain = |s: &str| s.replace('\u{1d}', "").trim_start_matches('0').to_owned();
        let mut out: Vec<Code> = found.iter().map(|r| Code { kind: r.kind.clone(), text: r.text.clone(), rows: vec![] }).collect();
        if !out.is_empty() {
            for u in ready.plan.units.iter().filter(|u| !u.same).take(5000) {
                for b in t.scene(&ready, u, dev).items.iter().filter_map(|i| i.bar.as_ref()) {
                    for c in out.iter_mut().filter(|c| plain(&c.text) == plain(&b.reads)) {
                        if c.rows.len() < 20 && !c.rows.contains(&(u.row + 1)) {
                            c.rows.push(u.row + 1);
                        }
                    }
                }
            }
        }
        let real: Vec<bool> = out.iter().map(|c| !c.rows.is_empty()).collect();
        let ghost = |i: usize| !real[i] && (!found[i].sure || (0..found.len()).any(|k| real[k] && found[i].ghost_of(&found[k])));
        let mut out: Vec<Code> = out.into_iter().enumerate().filter(|(i, _)| !ghost(*i)).map(|x| x.1).collect();
        for c in &mut out {
            c.text = c.text.replace('\u{1d}', "·");
        }
        Ok(out)
    })
    .await
}
