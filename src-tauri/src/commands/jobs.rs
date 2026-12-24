// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Printing, exporting and history.
use super::render::{Label, preview};
use super::{App, AppState, file_path, folder, work};
use crate::core::model::Stock;
use crate::core::scene::Device;
use crate::db::{Job, Kept, new_id};
use crate::engine::printers::{self, Paper, Printer, Queue, Talk, Via};
use crate::engine::trace::{self, Trace};
use crate::engine::run::{self, Printed, Progress, Ready, Report, Request, Tools};
use crate::error::{AppError, Res};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::PoisonError;
use tauri::ipc::Channel;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Printers {
    /// Set up here, plus every Windows printer with its settings.
    list: Vec<Printer>,
    queues: Vec<Queue>,
}
#[tauri::command]
pub async fn printers(app: AppState<'_>) -> Res<Printers> {
    work(&app, |a| {
        let queues = a.sys.queues()?;
        let mut list = a.db.printers()?;
        // A printer Windows no longer has keeps its corrections, but is not offered.
        list.retain(|p| if let Via::Queue { name } = &p.via { queues.iter().any(|q| q.name == *name) } else { true });
        for q in &queues {
            if !list.iter().any(|p| p.id == format!("queue:{}", q.name)) {
                list.push(Printer::queue(&q.name));
            }
        }
        list.sort_by_key(|p| match &p.via {
            Via::Queue { name } => queues.iter().position(|q| q.name == *name).unwrap_or(usize::MAX),
            _ => usize::MAX,
        });
        Ok(Printers { list, queues })
    })
    .await
}
#[tauri::command]
pub async fn printer_save(app: AppState<'_>, mut printer: Printer) -> Res<Printer> {
    work(&app, move |a| {
        printer.check()?;
        if printer.id.is_empty() {
            printer.id = new_id("p");
        }
        a.db.printer_put(&printer)?;
        Ok(printer)
    })
    .await
}
#[tauri::command]
pub async fn printer_delete(app: AppState<'_>, id: String) -> Res<()> {
    work(&app, move |a| a.db.printer_drop(&id)).await
}
fn printer(a: &App, id: &str) -> Res<Printer> {
    if let Some(p) = a.db.printers()?.into_iter().find(|p| p.id == id) {
        return Ok(p);
    }
    id.strip_prefix("queue:").map(Printer::queue).ok_or_else(|| AppError::new("printer", "This printer is no longer set up.", "Choose another printer."))
}

/// The paper a Windows printer will really use for this label size.
#[tauri::command]
pub async fn paper(app: AppState<'_>, id: String, stock: Stock) -> Res<Option<Paper>> {
    work(&app, move |a| {
        let p = printer(&a, &id)?;
        let (w, h) = crate::core::stock::page(&stock);
        match (&p.via, p.talk) {
            (Via::Queue { name }, Talk::Windows) => a.sys.paper(name, w, h).map(Some),
            _ => Ok(None),
        }
    })
    .await
}

#[tauri::command]
pub fn stop_job(app: AppState<'_>, job: u32) {
    app.stop_flag(job).store(true, Ordering::Relaxed);
}

fn tools<'a>(a: &'a App, fonts: &'a crate::core::text::Fonts, stop: &'a std::sync::atomic::AtomicBool) -> Tools<'a> {
    Tools { db: &a.db, fonts, pictures: &a.pictures, sys: &*a.sys, stop }
}

/// The same job, looked over with the same data, needs no second look.
fn mark(a: &App, r: &Request, to: &str) -> Res<String> {
    Ok(format!("{to}{}{:?}{:?}{}{}{}{:?}", serde_json::to_string(&r.design)?, r.rows, r.copies, r.start, r.printer, a.db.changes(), r.plain))
}

fn looked(a: &App, t: &Tools, r: &Request, ready: &Ready, dev: Device, to: &str, tick: run::Tick) -> Res<Vec<bool>> {
    let key = mark(a, r, to)?;
    if let Some((k, bad)) = &*a.checked.lock().unwrap_or_else(PoisonError::into_inner)
        && *k == key
    {
        return Ok(bad.clone());
    }
    Ok(run::inspect(t, ready, dev, tick)?.1)
}

fn stop_if_bad(bad: &[bool], skip: bool) -> Res<()> {
    let n = bad.iter().filter(|b| **b).count();
    if n > 0 && !skip {
        return Err(AppError::new("bad_labels", format!("{n} of {} labels would not print properly.", bad.len()), "Fix them, or choose to leave them out."));
    }
    Ok(())
}

/// Without a printer it is an export, at the design's own sharpness.
fn device(a: &App, r: &Request, ready: &Ready) -> Res<Device> {
    if r.printer.is_empty() {
        return Ok(Device::dpi(r.design.dpi, r.design.mono));
    }
    run::target(&*a.sys, &printer(a, &r.printer)?, &ready.design.stock)
}

fn sender(c: Channel<Progress>) -> impl Fn(Progress) + Sync {
    move |p| {
        let _ = c.send(p);
    }
}

#[tauri::command]
pub async fn check_job(app: AppState<'_>, request: Request, job: u32, progress: Channel<Progress>) -> Res<Report> {
    let stop = app.stop_flag(job);
    work(&app, move |a| {
        let ready = run::prepare(&a.db, &request)?;
        let key = mark(&a, &request, "")?;
        let dev = device(&a, &request, &ready)?;
        let fonts = a.fonts();
        let (report, bad) = run::inspect(&tools(&a, &fonts, &stop), &ready, dev, &sender(progress))?;
        *a.checked.lock().unwrap_or_else(PoisonError::into_inner) = Some((key, bad));
        Ok(report)
    })
    .await
}

#[derive(Serialize)]
pub struct Placed {
    page: usize,
    slot: u32,
    row: usize,
    label: Label,
}
#[derive(Serialize)]
pub struct Stretch {
    labels: usize,
    pages: usize,
    items: Vec<Placed>,
    /// How the labels lie: the design's own, or set out on ordinary paper.
    stock: Stock,
}
/// Part of a job as it will come out, for the screen.
#[tauri::command]
pub async fn stretch(app: AppState<'_>, request: Request, from: usize, count: usize) -> Res<Stretch> {
    work(&app, move |a| {
        let r = run::prepare(&a.db, &request)?;
        let pages = run::pages(&r, &|_| false);
        let all = pages.iter().enumerate().flat_map(|(p, v)| v.iter().map(move |(slot, i)| (p, *slot, *i)));
        let items = all
            .skip(from)
            .take(count.min(400))
            .map(|(page, slot, i)| {
                let u = &r.plan.units[i];
                Placed { page, slot, row: u.row, label: preview(&a, &r.design, &r.records[u.row], &r.plan.ctx(u)) }
            })
            .collect();
        let stock = r.design.stock.clone();
        Ok(Stretch { stock, labels: r.plan.units.len(), pages: pages.len(), items })
    })
    .await
}

fn output(p: &Printer, path: Option<&String>) -> Res<Option<PathBuf>> {
    let Some(path) = path else { return Ok(None) };
    let ext: &[&str] = match p.talk {
        Talk::Windows => &["pdf", "oxps", "xps", "prn"],
        Talk::Zpl => &["zpl", "prn", "txt"],
        Talk::Tspl => &["tspl", "prn", "txt"],
    };
    Ok(Some(file_path(path, ext)?))
}

#[tauri::command]
pub async fn print_job(app: AppState<'_>, request: Request, job: u32, progress: Channel<Progress>) -> Res<Printed> {
    let stop = app.stop_flag(job);
    work(&app, move |a| {
        let p = printer(&a, &request.printer)?;
        printers::guard(&p.via)?;
        let out = output(&p, request.output.as_ref())?;
        let ready = run::prepare(&a.db, &request)?;
        let fonts = a.fonts();
        let t = tools(&a, &fonts, &stop);
        let tick = sender(progress);
        let bad = looked(&a, &t, &request, &ready, device(&a, &request, &ready)?, "", &tick)?;
        stop_if_bad(&bad, request.skip_bad)?;
        run::print(&t, &ready, &p, out.as_deref(), &bad, false, &tick)
    })
    .await
}

#[tauri::command]
pub async fn export_pdf(app: AppState<'_>, mut request: Request, path: String, job: u32, progress: Channel<Progress>) -> Res<Printed> {
    let stop = app.stop_flag(job);
    work(&app, move |a| {
        let p = file_path(&path, &["pdf"])?;
        request.printer = String::new();
        let ready = run::prepare(&a.db, &request)?;
        let fonts = a.fonts();
        let t = tools(&a, &fonts, &stop);
        let tick = sender(progress);
        let bad = looked(&a, &t, &request, &ready, device(&a, &request, &ready)?, "", &tick)?;
        stop_if_bad(&bad, request.skip_bad)?;
        let labels = run::save_pdf(&t, &ready, &bad, &p, &tick)?;
        finish(&a, &ready, "PDF file", labels, &p.display().to_string())
    })
    .await
}

#[tauri::command]
pub async fn export_png(app: AppState<'_>, mut request: Request, path: String, dpi: u32, job: u32, progress: Channel<Progress>) -> Res<Printed> {
    let stop = app.stop_flag(job);
    work(&app, move |a| {
        let p = folder(&path)?;
        if !(72..=1200).contains(&dpi) {
            return Err(AppError::new("dpi", "Choose a sharpness from 72 to 1200 dots per inch.", "300 suits most uses."));
        }
        request.printer = String::new();
        request.design.dpi = dpi;
        let ready = run::prepare(&a.db, &request)?;
        let fonts = a.fonts();
        let t = tools(&a, &fonts, &stop);
        let tick = sender(progress);
        let bad = looked(&a, &t, &request, &ready, device(&a, &request, &ready)?, "", &tick)?;
        stop_if_bad(&bad, request.skip_bad)?;
        let made = run::save_png(&t, &ready, &bad, &p, dpi, &tick)?;
        finish(&a, &ready, "PNG pictures", made.len(), &p.display().to_string())
    })
    .await
}

/// Exports are kept in the history too, and use up counter numbers like a print does.
fn finish(a: &App, r: &Ready, to: &str, labels: usize, out: &str) -> Res<Printed> {
    let kept = Kept { design: r.design.clone(), records: r.records.clone(), copies: r.copies.clone(), counters: r.counters.clone(), printer: String::new(), start: r.start, when: r.plan.now.to_string() };
    let job = a.db.job_add(&r.design.name, to, labels, "done", out, &kept, &r.plan.counters_after(r.plan.units.len()))?;
    Ok(Printed { job, labels, pages: run::pages(r, &|_| false).len(), skipped: r.plan.units.len().saturating_sub(labels), output: Some(out.into()) })
}

/// One page to measure with a ruler.
#[tauri::command]
pub async fn print_test(app: AppState<'_>, printer: Printer, stock: Stock, output_path: Option<String>) -> Res<(f64, f64)> {
    work(&app, move |a| {
        printer.check()?;
        let out = output(&printer, output_path.as_ref())?;
        let n = crate::core::stock::per_page(&stock.media);
        let ready = run::single(run::test_page(&stock), 0, n)?;
        let stop = Default::default();
        let fonts = a.fonts();
        run::send(&tools(&a, &fonts, &stop), &ready, &printer, out.as_deref())?;
        Ok(run::test_lengths(&stock))
    })
    .await
}

#[tauri::command]
pub async fn history(app: AppState<'_>) -> Res<Vec<Job>> {
    work(&app, |a| a.db.jobs()).await
}
/// Which printed labels carried this batch, date, number or word?
#[tauri::command]
pub async fn history_find(app: AppState<'_>, find: String) -> Res<Trace> {
    work(&app, move |a| trace::trace(&a.db, &find, std::time::Duration::from_secs(8))).await
}
#[tauri::command]
pub async fn history_find_save(app: AppState<'_>, find: String, path: String) -> Res<usize> {
    work(&app, move |a| {
        let to = file_path(&path, &["csv"])?;
        let t = trace::trace(&a.db, &find, std::time::Duration::from_secs(60))?;
        std::fs::write(&to, trace::csv(&t)).map_err(|e| AppError::new("write", format!("The list could not be saved: {e}"), "Choose another folder, or close the file if it is open."))?;
        Ok(t.hits.len())
    })
    .await
}
#[tauri::command]
pub async fn history_job(app: AppState<'_>, id: i64) -> Res<Kept> {
    work(&app, move |a| {
        let mut k = a.db.job(id)?;
        k.records.truncate(100);
        Ok(k)
    })
    .await
}
#[tauri::command]
pub async fn history_clear(app: AppState<'_>) -> Res<()> {
    work(&app, |a| a.db.jobs_clear()).await
}
/// The same labels again: same records, numbers and dates, whatever changed since.
#[tauri::command]
pub async fn reprint(app: AppState<'_>, id: i64, printer_id: String, output_path: Option<String>, job: u32, progress: Channel<Progress>) -> Res<Printed> {
    let stop = app.stop_flag(job);
    work(&app, move |a| {
        let p = printer(&a, &printer_id)?;
        let out = output(&p, output_path.as_ref())?;
        let (ready, _) = run::again(&a.db, id)?;
        let fonts = a.fonts();
        let t = tools(&a, &fonts, &stop);
        let tick = sender(progress);
        let dev = run::target(&*a.sys, &p, &ready.design.stock)?;
        let (_, bad) = run::inspect(&t, &ready, dev, &tick)?;
        run::print(&t, &ready, &p, out.as_deref(), &bad, true, &tick)
    })
    .await
}

/// The whole job as ZPL or TSPL, for people who want to read it.
#[tauri::command]
pub async fn code_of(app: AppState<'_>, request: Request, talk: Talk) -> Res<String> {
    work(&app, move |a| {
        let mut p = if request.printer.is_empty() { Printer::queue("code") } else { printer(&a, &request.printer)? };
        p.talk = talk;
        p.via = Via::File;
        if request.printer.is_empty() {
            p.dpi = request.design.dpi.clamp(100, 1200);
        }
        let ready = run::prepare(&a.db, &request)?;
        let stop = Default::default();
        let fonts = a.fonts();
        run::first_code(&tools(&a, &fonts, &stop), &ready, &p)
    })
    .await
}
