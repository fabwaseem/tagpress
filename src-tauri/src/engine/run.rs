// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Checking, printing and exporting whole jobs.
use super::pictures::Pictures;
use super::printers::{self, PrintSystem, Printer, Talk, Via};
use crate::core::job::{self, Copies, Counter, Plan, Unit};
use crate::core::model::*;
use crate::core::raster::{self, Raster};
use crate::core::scene::{self, Device, Rgb, Scene};
use crate::core::text::Fonts;
use crate::core::{check, pdf, stock, template, tspl, zpl};
use crate::db::{Db, Kept, Line, TableInfo};
use crate::error::{AppError, Res};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Rows {
    /// One label without a table.
    None,
    All { table: String },
    Some { table: String, ids: Vec<i64> },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub design: Design,
    pub rows: Rows,
    pub copies: Copies,
    pub printer: String,
    /// First free place on the first sheet, from zero.
    #[serde(default)]
    pub start: u32,
    /// For printers that write files.
    #[serde(default)]
    pub output: Option<String>,
    /// Set labels from a roll out on ordinary paper of this size.
    #[serde(default)]
    pub plain: Option<(f64, f64)>,
    /// Leave out labels that cannot print properly.
    #[serde(default)]
    pub skip_bad: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub note: String,
}
pub type Tick<'a> = &'a (dyn Fn(Progress) + Sync);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    #[serde(flatten)]
    pub issue: Issue,
    pub count: usize,
    /// The first few rows it happens on, from one.
    pub rows: Vec<usize>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub labels: usize,
    pub records: usize,
    pub pages: usize,
    /// Different labels looked at.
    pub checked: usize,
    /// Barcodes read back.
    pub scanned: usize,
    /// Only some of them, as the job is very long.
    pub sampled: bool,
    pub bad_labels: usize,
    pub groups: Vec<Group>,
}

/// A job with its records in hand.
pub struct Ready {
    pub design: Design,
    pub records: Vec<Record>,
    pub plan: Plan,
    pub copies: Copies,
    pub counters: Vec<Counter>,
    pub start: u32,
}

pub fn record(t: &TableInfo, l: &Line) -> Record {
    t.columns.iter().cloned().zip(l.cells.iter().cloned().chain(std::iter::repeat(String::new()))).collect()
}

pub fn records(db: &Db, rows: &Rows) -> Res<Vec<Record>> {
    Ok(match rows {
        Rows::None => vec![Record::new()],
        Rows::All { table } => {
            let t = db.table(table)?;
            db.all_lines(table)?.iter().map(|l| record(&t, l)).collect()
        }
        Rows::Some { table, ids } => {
            let t = db.table(table)?;
            db.some_lines(ids)?.iter().map(|l| record(&t, l)).collect()
        }
    })
}

fn plain(e: String) -> AppError {
    AppError::new("job", e, "Correct this, then try again.")
}

pub fn check_design(d: &Design) -> Res<()> {
    stock::check(&d.stock).map_err(|e| AppError::new("stock", e, "Change the label size."))?;
    if d.objects.len() > 500 {
        return Err(AppError::new("design", "A label can hold up to 500 objects.", "Remove some objects first."));
    }
    let fine = |v: f64| v.is_finite() && v.abs() < 5000.0;
    if !d.objects.iter().all(|o| [o.x, o.y, o.w, o.h, o.rot].into_iter().all(fine) && o.w >= 0.0 && o.h >= 0.0) {
        return Err(AppError::new("design", "An object has an impossible size or place.", "Undo the last change."));
    }
    let words = |o: &Obj| match &o.kind {
        Kind::Text { text, .. } => text.len(),
        Kind::Barcode { data, .. } => data.len(),
        _ => 0,
    };
    if d.objects.iter().any(|o| words(o) > 20_000) {
        return Err(AppError::new("design", "One text on this label is far too long to print.", "Shorten it to under 20,000 letters."));
    }
    Ok(())
}

pub fn prepare(db: &Db, r: &Request) -> Res<Ready> {
    check_design(&r.design)?;
    let records = records(db, &r.rows)?;
    if records.is_empty() {
        return Err(AppError::new("empty", "There are no records to print.", "Select some rows, or add some to the table."));
    }
    let counters = db.counters()?;
    let plan = job::plan(&r.design, &records, &r.copies, &counters, template::now()).map_err(plain)?;
    let mut design = r.design.clone();
    if let (Some((w, h)), Media::Roll { .. }) = (r.plain, &design.stock.media) {
        design.stock = stock::on_paper(&design.stock, w, h).map_err(|e| AppError::new("stock", e, "Choose larger paper, or a smaller label."))?;
    }
    ready(design, records, plan, r.copies.clone(), counters, r.start)
}
fn ready(design: Design, records: Vec<Record>, plan: Plan, copies: Copies, counters: Vec<Counter>, start: u32) -> Res<Ready> {
    if plan.units.is_empty() {
        return Err(AppError::new("empty", "Every quantity is zero, so there is nothing to print.", "Enter how many labels you want."));
    }
    let start = start.min(stock::per_page(&design.stock.media) - 1);
    Ok(Ready { design, records, plan, copies, counters, start })
}
pub fn again(db: &Db, id: i64) -> Res<(Ready, String)> {
    let k = db.job(id)?;
    let when = k.when.parse().unwrap_or_else(|_| template::now());
    let plan = job::plan(&k.design, &k.records, &k.copies, &k.counters, when).map_err(plain)?;
    Ok((ready(k.design, k.records, plan, k.copies, k.counters, k.start)?, k.printer))
}

pub struct Tools<'a> {
    pub db: &'a Db,
    pub fonts: &'a Fonts,
    pub pictures: &'a Pictures,
    pub sys: &'a dyn PrintSystem,
    pub stop: &'a AtomicBool,
}
impl Tools<'_> {
    pub fn scene(&self, r: &Ready, u: &Unit, dev: Device) -> Scene {
        let empty = Record::new();
        let mut s = scene::build(&r.design, r.records.get(u.row).unwrap_or(&empty), &r.plan.ctx(u), dev, self.fonts, &|id| self.pictures.get(self.db, id));
        if matches!(r.design.stock.media, Media::Sheet { cut: true, .. }) {
            let grey = if dev.mono { "#000000" } else { "#8c8c8c" };
            s.items.push(scene::Item::line(scene::outline(&r.design.stock), 0.12, Rgb::parse(grey)));
        }
        s
    }
    pub fn go_on(&self) -> Res<()> {
        if self.stop.load(Ordering::Relaxed) { Err(AppError::cancelled()) } else { Ok(()) }
    }
}

/// Labels by page: the place on the page, and which unit goes there.
pub fn pages(r: &Ready, skip: &dyn Fn(usize) -> bool) -> Vec<Vec<(u32, usize)>> {
    let n = stock::per_page(&r.design.stock.media);
    let mut out: Vec<Vec<(u32, usize)>> = vec![vec![]];
    let mut at = r.start;
    for i in (0..r.plan.units.len()).filter(|i| !skip(*i)) {
        if at == n {
            at = 0;
            out.push(vec![]);
        }
        if let Some(p) = out.last_mut() {
            p.push((at, i));
        }
        at += 1;
    }
    out.retain(|p| !p.is_empty());
    out
}

const SCAN_MOST: usize = 600;

/// Look at every different label and read its barcodes back.
pub fn inspect(t: &Tools, r: &Ready, dev: Device, tick: Tick) -> Res<(Report, Vec<bool>)> {
    let different: Vec<usize> = (0..r.plan.units.len()).filter(|i| !r.plan.units[*i].same).collect();
    let coded = r.design.objects.iter().any(|o| matches!(o.kind, Kind::Barcode { .. }));
    let every = if coded { different.len().div_ceil(SCAN_MOST).max(1) } else { 1 };
    let (next, done, scanned) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let found: Mutex<Vec<(usize, Vec<Issue>)>> = Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some(i) = different.get(k) else { break };
                    if t.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let u = &r.plan.units[*i];
                    let sc = t.scene(r, u, dev);
                    let mut issues = sc.issues.clone();
                    if coded && k.is_multiple_of(every) {
                        match check::scan(&sc) {
                            Ok(v) => {
                                scanned.fetch_add(v.len(), Ordering::Relaxed);
                                // A covered or crowded bar already has its reason.
                                issues.extend(check::failures(&v).into_iter().filter(|f| !sc.issues.iter().any(|i| i.level == Level::Stop && i.object == f.object)));
                            }
                            Err(e) => issues.push(Issue::new(Level::Stop, None, "size", e, "Choose a smaller label or a lower print sharpness.")),
                        }
                    }
                    if !issues.is_empty() {
                        found.lock().unwrap_or_else(PoisonError::into_inner).push((*i, issues));
                    }
                    let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if d.is_multiple_of(8) || d == different.len() {
                        tick(Progress { done: d, total: different.len(), note: "Checking labels".into() });
                    }
                }
            });
        }
    });
    t.go_on()?;
    let mut found = found.into_inner().unwrap_or_else(PoisonError::into_inner);
    found.sort_by_key(|f| f.0);
    let mut groups: Vec<Group> = vec![];
    let mut bad = vec![false; r.plan.units.len()];
    for (i, issues) in found {
        for issue in issues {
            if issue.level == Level::Stop {
                bad[i] = true;
            }
            let row = r.plan.units[i].row + 1;
            match groups.iter_mut().find(|g| g.issue.object == issue.object && g.issue.code == issue.code) {
                Some(g) => {
                    g.count += 1;
                    if g.rows.len() < 6 && !g.rows.contains(&row) {
                        g.rows.push(row);
                    }
                }
                None => groups.push(Group { issue, count: 1, rows: vec![row] }),
            }
        }
    }
    for i in 1..bad.len() {
        if r.plan.units[i].same {
            bad[i] = bad[i - 1];
        }
    }
    groups.sort_by_key(|g| g.issue.level);
    let report = Report {
        labels: r.plan.units.len(),
        records: r.records.len(),
        pages: pages(r, &|_| false).len(),
        checked: different.len(),
        scanned: scanned.into_inner(),
        sampled: every > 1,
        bad_labels: bad.iter().filter(|b| **b).count(),
        groups,
    };
    Ok((report, bad))
}

/// The printer's own dots, corrected for size.
fn device(p: &Printer, dpi: (f64, f64)) -> Device {
    Device { dx: dpi.0 / 25.4 * p.sx / 100.0, dy: dpi.1 / 25.4 * p.sy / 100.0, mono: p.mono }
}

pub fn target(sys: &dyn PrintSystem, p: &Printer, s: &Stock) -> Res<Device> {
    if p.talk != Talk::Windows {
        if matches!(s.media, Media::Sheet { .. }) {
            return Err(AppError::new("media", "This design is for sheets, and a thermal printer uses rolls.", "Choose an office printer, or change the label size to a roll."));
        }
        return Ok(device(p, (f64::from(p.dpi), f64::from(p.dpi))));
    }
    let Via::Queue { name } = &p.via else { return Err(AppError::internal("driver without a queue")) };
    let (w, h) = stock::page(s);
    let paper = sys.paper(name, w, h)?;
    Ok(device(p, (paper.dpi_x, paper.dpi_y)))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Printed {
    pub job: i64,
    pub labels: usize,
    pub pages: usize,
    pub skipped: usize,
    pub output: Option<String>,
}

/// Print a job that was looked over. History and counters follow what really went out.
#[allow(clippy::too_many_arguments)]
pub fn print(t: &Tools, r: &Ready, p: &Printer, output: Option<&Path>, bad: &[bool], reprint: bool, tick: Tick) -> Res<Printed> {
    p.check()?;
    printers::guard(&p.via)?;
    let sheets = matches!(r.design.stock.media, Media::Sheet { .. });
    if p.talk != Talk::Windows && sheets {
        return Err(AppError::new("media", "This design is for sheets, and a thermal printer uses rolls.", "Choose an office printer, or change the label size to a roll."));
    }
    let skip = |i: usize| bad.get(i).copied().unwrap_or(false);
    let pages = pages(r, &skip);
    let total: usize = pages.iter().map(Vec::len).sum();
    if total == 0 {
        return Err(AppError::new("empty", "Every label has a problem, so nothing was printed.", "Fix the problems listed, then print again."));
    }
    let sent = AtomicUsize::new(0);
    let went = to_file(output, |out| {
        if p.talk == Talk::Windows { drive(t, r, p, out, &pages, total, &sent, tick) } else { speak(t, r, p, out, &pages, total, &sent, tick) }
    });
    let n = sent.load(Ordering::Relaxed);
    let kept = Kept { design: r.design.clone(), records: r.records.clone(), copies: r.copies.clone(), counters: r.counters.clone(), printer: p.id.clone(), start: r.start, when: r.plan.now.to_string() };
    let (status, note) = match &went {
        Ok(()) => ("done", output.map(|o| o.display().to_string()).unwrap_or_default()),
        Err(e) if e.code == "cancelled" => ("stopped", String::new()),
        Err(e) => ("failed", e.message.clone()),
    };
    // A file that was not finished is thrown away, so none of its numbers were used.
    let n = if went.is_err() && output.is_some() { 0 } else { n };
    let last = pages.iter().flatten().nth(n.wrapping_sub(1)).map_or(0, |x| x.1 + 1);
    let counters = if reprint { vec![] } else { r.plan.counters_after(if went.is_ok() { r.plan.units.len() } else { last }) };
    let job = if n > 0 || went.is_ok() { t.db.job_add(&r.design.name, &p.name, n, status, &note, &kept, &counters)? } else { 0 };
    went?;
    Ok(Printed { job, labels: total, pages: pages.len(), skipped: r.plan.units.len() - total, output: output.map(|o| o.display().to_string()) })
}

/// Print without checking or keeping a record, for the test page.
pub fn send(t: &Tools, r: &Ready, p: &Printer, output: Option<&Path>) -> Res<()> {
    p.check()?;
    printers::guard(&p.via)?;
    if p.talk != Talk::Windows && matches!(r.design.stock.media, Media::Sheet { .. }) {
        return Err(AppError::new("media", "A thermal printer cannot take sheets.", "Choose a roll size to test it with."));
    }
    let pages = pages(r, &|_| false);
    let (n, sent) = (r.plan.units.len(), AtomicUsize::new(0));
    to_file(output, |out| if p.talk == Talk::Windows { drive(t, r, p, out, &pages, n, &sent, &|_| {}) } else { speak(t, r, p, out, &pages, n, &sent, &|_| {}) })
}

/// The first page of a job in the printer's language. Bytes that are not text are shown as dots.
pub fn first_code(t: &Tools, r: &Ready, p: &Printer) -> Res<String> {
    let mut one = pages(r, &|_| false);
    one.truncate(1);
    let dir = std::env::temp_dir().join(format!("tagpress-{}-{}.txt", std::process::id(), crate::db::new_id("c")));
    let made = speak(t, r, p, Some(&dir), &one, 1, &AtomicUsize::new(0), &|_| {}).and_then(|()| Ok(std::fs::read(&dir)?));
    let _ = std::fs::remove_file(&dir);
    Ok(made?.iter().map(|b| if matches!(b, b'\n' | b'\r' | 32..=126) { char::from(*b) } else { '·' }).collect())
}

/// Write under another name first, so stopping never leaves half a file or ruins the one that was there.
fn to_file(output: Option<&Path>, f: impl FnOnce(Option<&Path>) -> Res<()>) -> Res<()> {
    let Some(out) = output else { return f(None) };
    let ext = out.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let part = out.with_extension(format!("{}.part.{ext}", std::process::id()));
    let done = f(Some(&part)).and_then(|()| {
        if std::fs::metadata(&part)?.len() == 0 {
            return Err(AppError::new("print_failed", "The printer made an empty file.", "Try again, or choose another folder."));
        }
        Ok(std::fs::rename(&part, out)?)
    });
    if done.is_err() {
        // Windows may hold the file for a moment after a job is cancelled.
        for _ in 0..20 {
            if !part.exists() || std::fs::remove_file(&part).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    done
}

/// How far ink may run past a label: half of the space to its neighbour, at most 1 mm.
fn bleed(s: &Stock) -> f64 {
    match s.media {
        Media::Sheet { pitch_x, pitch_y, cols, rows, .. } => {
            let gap = |p: f64, l: f64, n: u32| if n > 1 { (p - l).max(0.0) / 2.0 } else { 1.0 };
            gap(pitch_x, s.w, cols).min(gap(pitch_y, s.h, rows)).min(1.0)
        }
        Media::Roll { .. } => 0.0,
    }
}

#[allow(clippy::too_many_arguments)]
fn drive(t: &Tools, r: &Ready, p: &Printer, out: Option<&Path>, pages: &[Vec<(u32, usize)>], total: usize, sent: &AtomicUsize, tick: Tick) -> Res<()> {
    let Via::Queue { name } = &p.via else { return Err(AppError::internal("driver without a queue")) };
    let s = &r.design.stock;
    let (w, h) = stock::page(s);
    let mut job = t.sys.start(name, w, h, &r.design.name, out)?;
    let paper = job.paper();
    let dev = device(p, (paper.dpi_x, paper.dpi_y));
    let edge = (bleed(s) * dev.dx.min(dev.dy)).floor() as u32;
    let mut last: Option<(usize, Raster)> = None;
    let mut done = 0;
    for page in pages {
        t.go_on()?;
        job.begin()?;
        for (slot, i) in page {
            let u = &r.plan.units[*i];
            let again = u.same && last.as_ref().is_some_and(|l| r.plan.units[l.0].row == u.row);
            if !again {
                last = Some((*i, raster::render(&t.scene(r, u, dev), edge, &|_| true).map_err(plain)?));
            }
            let (x, y) = stock::slot(s, *slot);
            if let Some((_, img)) = &last {
                // Corrections move and stretch the whole sheet, so far corners land right as well.
                let left = (x * dev.dx + p.dx * paper.dpi_x / 25.4).round() as i32 - edge as i32;
                let top = (y * dev.dy + p.dy * paper.dpi_y / 25.4).round() as i32 - edge as i32;
                job.draw(img, left, top)?;
            }
            done += 1;
            if done % 10 == 0 {
                t.go_on()?;
                tick(Progress { done, total, note: "Printing".into() });
            }
        }
        job.end()?;
        sent.store(done, Ordering::Relaxed);
        tick(Progress { done, total, note: "Printing".into() });
    }
    job.finish()
}

const CHUNK: usize = 2 * 1024 * 1024;

#[allow(clippy::too_many_arguments)]
fn speak(t: &Tools, r: &Ready, p: &Printer, out: Option<&Path>, pages: &[Vec<(u32, usize)>], total: usize, sent: &AtomicUsize, tick: Tick) -> Res<()> {
    use std::io::Write;
    let s = &r.design.stock;
    let dev = target(t.sys, p, s)?;
    let mut file = match (&p.via, out) {
        (Via::File, Some(o)) => Some(std::fs::File::create(o)?),
        (Via::File, None) => return Err(AppError::new("output", "Choose where to save the file.", "Pick a folder and a name.")),
        _ => None,
    };
    let mut send = |b: &[u8]| -> Res<()> {
        match (&p.via, &mut file) {
            (_, Some(f)) => Ok(f.write_all(b)?),
            (Via::Queue { name }, _) => t.sys.raw(name, &r.design.name, b),
            (Via::Network { host, port }, _) => printers::network(host, *port, b),
            _ => Err(AppError::internal("no way out")),
        }
    };
    let (page_w, _) = stock::page(s);
    let (mx, my) = ((p.dx * dev.dx).round() as i32, (p.dy * dev.dy).round() as i32);
    let mut buf: Vec<u8> = vec![];
    let (mut k, mut done) = (0, 0);
    while k < pages.len() {
        t.go_on()?;
        let page = &pages[k];
        // Runs of the same single label become one command with a count.
        let run = if page.len() == 1 { 1 + pages[k + 1..].iter().take_while(|q| q.len() == 1 && r.plan.units[q[0].1].same).count() } else { 1 };
        let mut scenes = vec![];
        for (slot, i) in page {
            let mut sc = t.scene(r, &r.plan.units[*i], dev);
            shift(&mut sc, mx, my);
            scenes.push(((stock::slot(s, *slot).0 * dev.dx).round() as i32, sc));
        }
        let places: Vec<(i32, &Scene)> = scenes.iter().map(|(x, s)| (*x, s)).collect();
        match p.talk {
            Talk::Tspl => buf.extend(tspl::label(&places, page_w, &s.media, &p.thermal, run as u32).map_err(plain)?),
            _ => buf.extend(zpl::label(&places, page_w, &s.media, &p.thermal, run as u32).map_err(plain)?.bytes()),
        }
        k += run;
        done += page.len() * run;
        if buf.len() > CHUNK {
            send(&buf)?;
            buf.clear();
            sent.store(done, Ordering::Relaxed);
        }
        tick(Progress { done, total, note: "Printing".into() });
    }
    send(&buf)?;
    sent.store(done, Ordering::Relaxed);
    Ok(())
}

/// Move everything by whole dots, for printers that start in the wrong place.
fn shift(s: &mut Scene, x: i32, y: i32) {
    use crate::core::path::Tf;
    use crate::core::scene::Op;
    if (x, y) == (0, 0) {
        return;
    }
    let (mx, my) = (f64::from(x) / s.dev.dx, f64::from(y) / s.dev.dy);
    let t = Tf::at(mx, my);
    for i in &mut s.items {
        for op in &mut i.ops {
            match op {
                Op::Fill { path, .. } | Op::Stroke { path, .. } => *path = path.map(t),
                Op::Bars { dots, .. } => dots.iter_mut().for_each(|d| {
                    d[0] += x;
                    d[1] += y;
                }),
                Op::Picture { turn, .. } => *turn = turn.then(t),
            }
        }
        if let Some(b) = &mut i.bar {
            b.dots[0] += x;
            b.dots[1] += y;
        }
        if let Some(k) = &mut i.ink {
            k[0] += mx;
            k[1] += my;
        }
    }
}

pub fn save_pdf(t: &Tools, r: &Ready, bad: &[bool], out: &Path, tick: Tick) -> Res<usize> {
    let s = &r.design.stock;
    let (w, h) = stock::page(s);
    let dev = Device::dpi(r.design.dpi, r.design.mono);
    let pages = pages(r, &|i| bad.get(i).copied().unwrap_or(false));
    let total: usize = pages.iter().map(Vec::len).sum();
    if total == 0 {
        return Err(AppError::new("empty", "Every label has a problem, so nothing was saved.", "Fix the problems listed, then try again."));
    }
    let mut p = pdf::Writer::new(&r.design.name);
    let mut done = 0;
    let mut last: Option<(usize, Scene)> = None;
    for page in &pages {
        t.go_on()?;
        let mut scenes: Vec<(f64, f64, Scene)> = vec![];
        for (slot, i) in page {
            let u = &r.plan.units[*i];
            let sc = match &last {
                Some((k, sc)) if u.same && r.plan.units[*k].row == u.row => sc.clone(),
                _ => t.scene(r, u, dev),
            };
            last = Some((*i, sc.clone()));
            let (x, y) = stock::slot(s, *slot);
            scenes.push((x, y, sc));
        }
        p.page(w, h, &scenes.iter().map(|(x, y, s)| (*x, *y, s)).collect::<Vec<_>>(), bleed(s));
        done += page.len();
        tick(Progress { done, total, note: "Making the PDF".into() });
    }
    let bytes = p.finish();
    to_file(Some(out), |o| Ok(std::fs::write(o.unwrap_or(out), &bytes)?))?;
    Ok(total)
}

/// One picture for each different label.
pub fn save_png(t: &Tools, r: &Ready, bad: &[bool], folder: &Path, dpi: u32, tick: Tick) -> Res<Vec<PathBuf>> {
    let units: Vec<usize> = (0..r.plan.units.len()).filter(|i| !r.plan.units[*i].same && !bad.get(*i).copied().unwrap_or(false)).collect();
    let dev = Device::dpi(dpi, r.design.mono);
    let mut out = vec![];
    let base = safe_name(&r.design.name);
    let mut used: HashMap<String, usize> = HashMap::new();
    for (k, i) in units.iter().enumerate() {
        t.go_on()?;
        let u = &r.plan.units[*i];
        let first = r.records.get(u.row).and_then(|x| ["Name", "Title", "SKU", "Order"].iter().find_map(|n| template::lookup(x, n)).filter(|v| !v.trim().is_empty()).cloned());
        let mut name = first.map_or_else(|| base.clone(), |f| format!("{base} - {}", safe_name(&f)));
        let n = used.entry(name.to_lowercase()).or_insert(0);
        *n += 1;
        if *n > 1 {
            name = format!("{name} {n}");
        }
        // Never write over a picture that is already there.
        let mut path = folder.join(format!("{name}.png"));
        let mut c = 2;
        while path.exists() {
            path = folder.join(format!("{name} ({c}).png"));
            c += 1;
        }
        let img = raster::render(&t.scene(r, u, dev), 0, &|_| true).map_err(plain)?;
        std::fs::write(&path, img.png((f64::from(dpi), f64::from(dpi))).map_err(plain)?)?;
        out.push(path);
        tick(Progress { done: k + 1, total: units.len(), note: "Saving pictures".into() });
    }
    Ok(out)
}

pub fn safe_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = t.trim_matches(['.', ' ']).chars().take(80).collect();
    let taken = matches!(t.to_uppercase().as_str(), "CON" | "PRN" | "AUX" | "NUL" | "COM1" | "LPT1");
    if t.is_empty() || taken { "Label".into() } else { t }
}

/// A page to measure with a ruler: an edge around every label and a 50 mm cross.
pub fn test_page(stock_: &Stock) -> Design {
    let (w, h) = (stock_.w, stock_.h);
    let mut objects = vec![];
    let mut add = |x: f64, y: f64, w: f64, h: f64, rot: f64, kind: Kind| objects.push(Obj { id: format!("t{}", objects.len()), name: String::new(), x, y, w, h, rot, locked: false, hidden: false, when: None, kind });
    let line = |w: f64| Kind::Shape { shape: Figure::Line, fill: None, stroke: Some("#000000".into()), stroke_w: w, radius: 0.0, dash: false };
    add(0.0, 0.0, w, h, 0.0, Kind::Shape { shape: Figure::Rect, fill: None, stroke: Some("#000000".into()), stroke_w: 0.25, radius: 0.0, dash: false });
    // The longest whole number of centimetres that fits, with a mark at every centimetre.
    let ruler = |len: f64| ((len - 6.0) / 10.0).floor().max(1.0);
    let (nx, ny) = (ruler(w), ruler(h));
    let (cx, cy) = ((w - nx * 10.0) / 2.0, (h - ny * 10.0) / 2.0);
    add(cx, h / 2.0 - 0.15, nx * 10.0, 0.3, 0.0, line(0.3));
    add(w / 2.0 - ny * 5.0, h / 2.0 - 0.15, ny * 10.0, 0.3, 90.0, line(0.3));
    for i in 0..=nx as u32 {
        add(cx + f64::from(i) * 10.0 - 1.5, h / 2.0 - 0.15, 3.0, 0.3, 90.0, line(0.3));
    }
    for i in 0..=ny as u32 {
        add(w / 2.0 - 1.5, cy + f64::from(i) * 10.0 - 0.15, 3.0, 0.3, 0.0, line(0.3));
    }
    let say = |t: String| Kind::Text { text: t, font: "Barlow".into(), weight: 600, italic: false, size: 7.0, align: Align::Left, valign: VAlign::Top, leading: 1.1, tracking: 0.0, fit: Fit::Shrink, color: "#000000".into(), caps: false };
    add(1.5, 1.5, (w / 2.0 - 4.0).max(4.0), (h / 2.0 - 5.0).max(3.0), 0.0, say(format!("Across: {:.0} mm\nDown: {:.0} mm", nx * 10.0, ny * 10.0)));
    Design { id: "test".into(), name: "Test print".into(), stock: stock_.clone(), dpi: 600, mono: true, paper: "#ffffff".into(), objects, table: None, food: None }
}

/// How long the test page's two lines really are.
pub fn test_lengths(s: &Stock) -> (f64, f64) {
    let r = |len: f64| ((len - 6.0) / 10.0).floor().max(1.0) * 10.0;
    (r(s.w), r(s.h))
}

pub fn single(design: Design, start: u32, copies: u32) -> Res<Ready> {
    let copies = Copies::Same { n: copies };
    let records = vec![Record::new()];
    let plan = job::plan(&design, &records, &copies, &[], template::now()).map_err(plain)?;
    ready(design, records, plan, copies, vec![], start)
}

/// Column values worth offering for a condition.
pub fn tally(rows: &[Record], field: &str) -> Vec<String> {
    let mut m: BTreeMap<&str, usize> = BTreeMap::new();
    for v in rows.iter().filter_map(|r| template::lookup(r, field)).filter(|v| !v.is_empty()) {
        *m.entry(v).or_default() += 1;
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    v.into_iter().take(20).map(|x| x.0.to_owned()).collect()
}
