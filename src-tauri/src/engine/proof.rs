// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The whole label check: every record, the weakest barcode of all of them, and what changed since the last print.
use super::run::{Group, Progress, Ready, Tick, Tools};
use crate::core::allergens::Allergen;
use crate::core::food::{self, Fact, Finding};
use crate::core::model::*;
use crate::core::scene::{self, BarInfo, Device, Scene};
use crate::core::stress::{self, Grade, Strength};
use crate::core::check;
use crate::core::pdf::Writer;
use crate::core::text::{Fonts, Style2};
use crate::error::{AppError, Res};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    #[serde(flatten)]
    pub finding: Finding,
    pub count: usize,
    /// The first few rows, from one.
    pub rows: Vec<usize>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Weakest {
    #[serde(flatten)]
    pub strength: Strength,
    /// The row it was tested on, from one.
    pub row: usize,
    /// A change of size or colour that makes it stronger.
    pub better: Option<Better>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Better {
    pub object: Obj,
    pub passed: usize,
    pub note: String,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub row: usize,
    pub name: String,
    pub added: Vec<&'static str>,
    pub gone: Vec<&'static str>,
    pub at: i64,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proof {
    pub records: usize,
    pub looked: usize,
    pub facts: Vec<Fact>,
    pub found: Vec<Found>,
    pub groups: Vec<Group>,
    pub codes: Vec<Weakest>,
    pub changes: Vec<Change>,
    /// Barcodes read back undamaged.
    pub scanned: usize,
}

struct Seen {
    row: usize,
    issues: Vec<Issue>,
    findings: Vec<Finding>,
    facts: Vec<Fact>,
    allergens: Vec<Allergen>,
    bars: Vec<(String, f64, u32)>,
    scanned: usize,
}

/// Which product a record is about: its name, or its first column in alphabetical order.
pub fn title(r: &Record) -> String {
    let by = |w: &str| r.iter().find(|(k, _)| k.to_lowercase() == w).map(|(_, v)| v.trim().to_owned());
    ["name", "product", "product name", "title", "item", "sku", "gtin"].iter().find_map(|w| by(w).filter(|v| !v.is_empty())).or_else(|| r.values().next().cloned()).unwrap_or_default()
}

/// `at` is the record on screen; its parts are listed. `alone` looks at that record alone, with its own place in the counters,
/// and `wear` damages the weakest barcodes instead of reading the labels, which takes longer.
pub fn proof(t: &Tools, r: &Ready, at: usize, alone: bool, wear: bool, tick: Tick) -> Res<Proof> {
    let dev = Device::dpi(r.design.dpi, r.design.mono);
    let today = r.plan.now.date();
    let mut units: Vec<usize> = (0..r.plan.units.len()).filter(|i| !r.plan.units[*i].same).collect();
    let records = units.len();
    if alone {
        units.retain(|i| r.plan.units[*i].row == at);
    }
    let empty = Record::new();
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let seen: Mutex<Vec<Seen>> = Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(i) = units.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if t.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let u = &r.plan.units[*i];
                    let sc = t.scene(r, u, dev);
                    let bars = sc.items.iter().filter_map(|i| i.bar.as_ref().map(|b| (i.id.clone(), b.module, b.modules))).collect();
                    if wear {
                        seen.lock().unwrap_or_else(PoisonError::into_inner).push(Seen { row: u.row, issues: vec![], findings: vec![], facts: vec![], allergens: vec![], bars, scanned: 0 });
                        continue;
                    }
                    let mut issues = sc.issues.clone();
                    let mut scanned = 0;
                    match check::scan(&sc) {
                        Ok(v) => {
                            scanned = v.len();
                            issues.extend(check::failures(&v).into_iter().filter(|f| !sc.issues.iter().any(|i| i.level == Level::Stop && i.object == f.object)));
                        }
                        Err(e) => issues.push(Issue::new(Level::Stop, None, "size", e, "Choose a smaller label or a lower print sharpness.")),
                    }
                    let rec = r.records.get(u.row).unwrap_or(&empty);
                    let (facts, findings, allergens) = match &r.design.food {
                        Some(f) => {
                            let v = food::check(&r.design, f, rec, &sc, t.fonts, today);
                            (v.facts, v.findings, v.allergens)
                        }
                        None => (vec![], vec![], food::in_record(rec)),
                    };
                    seen.lock().unwrap_or_else(PoisonError::into_inner).push(Seen { row: u.row, issues, findings, facts, allergens, bars, scanned });
                    let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if d.is_multiple_of(8) || d == units.len() {
                        tick(Progress { done: d, total: units.len(), note: "Checking labels".into() });
                    }
                }
            });
        }
    });
    t.go_on()?;
    let mut seen = seen.into_inner().unwrap_or_else(PoisonError::into_inner);
    seen.sort_by_key(|s| s.row);

    let mut found: Vec<Found> = vec![];
    let mut groups: Vec<Group> = vec![];
    for s in &seen {
        let row = s.row + 1;
        for f in &s.findings {
            // A fix from the record on screen is the one people can see working.
            match found.iter_mut().find(|x| x.finding.code == f.code && x.finding.object == f.object && (x.finding.title == f.title || f.code != "claim")) {
                Some(x) => {
                    x.count += 1;
                    if x.rows.len() < 6 && x.rows.last() != Some(&row) {
                        x.rows.push(row);
                    }
                    if s.row == at {
                        x.finding = f.clone();
                    }
                }
                None => found.push(Found { finding: f.clone(), count: 1, rows: vec![row] }),
            }
        }
        for i in &s.issues {
            match groups.iter_mut().find(|g| g.issue.object == i.object && g.issue.code == i.code) {
                Some(g) => {
                    g.count += 1;
                    if g.rows.len() < 6 && !g.rows.contains(&row) {
                        g.rows.push(row);
                    }
                }
                None => groups.push(Group { issue: i.clone(), count: 1, rows: vec![row] }),
            }
        }
    }
    found.sort_by_key(|f| f.finding.weight);
    groups.sort_by_key(|g| g.issue.level);

    // The record whose bars are finest, and then the longest code, is the first to fail.
    let mut worst: BTreeMap<String, (usize, f64, u32)> = BTreeMap::new();
    for s in seen.iter().filter(|_| wear) {
        for (id, module, n) in &s.bars {
            let w = worst.entry(id.clone()).or_insert((s.row, *module, *n));
            if (*module, std::cmp::Reverse(*n)) < (w.1, std::cmp::Reverse(w.2)) {
                *w = (s.row, *module, *n);
            }
        }
    }
    let mut codes = vec![];
    for (k, (id, (row, ..))) in worst.iter().enumerate() {
        t.go_on()?;
        tick(Progress { done: k, total: worst.len(), note: "Wearing out barcodes".into() });
        let Some(u) = r.plan.units.iter().find(|u| u.row == *row) else { continue };
        let sc = t.scene(r, u, dev);
        let Some(strength) = one(&sc, id)? else { continue };
        let better = if strength.grade == Grade::Strong { None } else { improve(t, r, *row, &strength, &sc)? };
        codes.push(Weakest { strength, row: row + 1, better });
    }
    codes.sort_by_key(|c| (c.strength.grade, c.strength.passed));

    let facts = seen.iter().find(|s| s.row == at).or(seen.first()).map(|s| s.facts.clone()).unwrap_or_default();
    let changes = changes(t, r, &seen)?;
    Ok(Proof { records, looked: seen.len(), facts, found, groups, codes, changes, scanned: seen.iter().map(|s| s.scanned).sum() })
}

/// Damage one barcode only, with everything around it in place.
fn one(sc: &Scene, id: &str) -> Res<Option<Strength>> {
    let mut s = sc.clone();
    for i in &mut s.items {
        if i.id != id {
            i.bar = None;
        }
    }
    Ok(stress::test(&s).map_err(|e| AppError::new("size", e, "Choose a smaller label or a lower print sharpness."))?.pop())
}

/// Darker ink and wider bars, as far as the label has room.
fn improve(t: &Tools, r: &Ready, row: usize, now: &Strength, sc: &Scene) -> Res<Option<Better>> {
    let Some(old) = r.design.objects.iter().find(|o| o.id == now.object) else { return Ok(None) };
    let Some(info) = sc.items.iter().find(|i| i.id == now.object).and_then(|i| i.bar.clone()) else { return Ok(None) };
    let Some(u) = r.plan.units.iter().find(|u| u.row == row) else { return Ok(None) };
    let quiet_here = |s: &Scene| !s.issues.iter().any(|i| i.object.as_deref() == Some(now.object.as_str()));
    let was_fine = quiet_here(sc);
    let mut best: Option<Better> = None;
    for wider in 0..=3u32 {
        t.go_on()?;
        let Some((o, note)) = wider_by(&r.design, old, &info, wider, now.contrast < 90) else { continue };
        if o == *old {
            continue;
        }
        let mut d = r.design.clone();
        for x in &mut d.objects {
            if x.id == o.id {
                *x = o.clone();
            }
        }
        let trial = Ready { design: d, records: r.records.clone(), plan: r.plan.clone(), copies: r.copies.clone(), counters: r.counters.clone(), start: r.start };
        let s = t.scene(&trial, u, sc.dev);
        if was_fine && !quiet_here(&s) {
            continue;
        }
        if let Some(x) = one(&s, &now.object)?
            && x.passed > best.as_ref().map_or(now.passed, |b| b.passed)
        {
            best = Some(Better { object: o, passed: x.passed, note });
        }
    }
    Ok(best)
}

fn wider_by(d: &Design, old: &Obj, info: &BarInfo, dots: u32, blacken: bool) -> Option<(Obj, String)> {
    let mut o = old.clone();
    let mut said = vec![];
    if blacken && let Kind::Barcode { color, .. } = &mut o.kind {
        *color = "#000000".into();
        said.push("black bars".to_owned());
    }
    if dots > 0 {
        let dev = Device::dpi(d.dpi, d.mono);
        let w = scene::width_for(info, info.module_dots + dots, dev) + 0.02;
        let k = w / o.w;
        let h = if info.kind.square() { o.h * k } else { o.h };
        if k <= 1.0 {
            return None;
        }
        let quiet = if info.kind.retail() { 0.0 } else { f64::from(info.code.quiet.0) * f64::from(info.module_dots + dots) / dev.dx };
        // Stay on the label, with the clear space the code needs.
        let place = |from: f64, was: f64, now: f64, all: f64| {
            let (lo, hi) = (quiet, all - quiet - now);
            (hi >= lo).then(|| (from + (was - now) / 2.0).clamp(lo, hi))
        };
        let turned = !info.turns.is_multiple_of(2);
        if turned {
            return None;
        }
        o.x = place(o.x, o.w, w, d.stock.w)?;
        if info.kind.square() {
            o.y = place(o.y, o.h, h, d.stock.h)?;
        }
        (o.w, o.h) = (w, h);
        said.push(format!("{:.1} mm wide instead of {:.1}", w, old.w));
    }
    Some((o, said.join(", ")))
}

/// Allergens that a product gained or lost since labels for it were last printed.
fn changes(t: &Tools, r: &Ready, seen: &[Seen]) -> Res<Vec<Change>> {
    if r.design.id.is_empty() || seen.iter().all(|s| s.allergens.is_empty()) {
        return Ok(vec![]);
    }
    let mut before: BTreeMap<String, (i64, Vec<Allergen>)> = BTreeMap::new();
    for (at, records) in t.db.past_records(&r.design.id, 40)? {
        for rec in &records {
            before.entry(title(rec)).or_insert_with(|| (at, food::in_record(rec)));
        }
    }
    let mut out = vec![];
    for s in seen {
        let Some(rec) = r.records.get(s.row) else { continue };
        let name = title(rec);
        let Some((at, old)) = before.get(&name) else { continue };
        let now = food::in_record(rec);
        let less = |a: &[Allergen], b: &[Allergen]| a.iter().filter(|x| !b.contains(x)).map(|x| x.name()).collect::<Vec<_>>();
        let (added, gone) = (less(&now, old), less(old, &now));
        if !added.is_empty() || !gone.is_empty() {
            out.push(Change { row: s.row + 1, name, added, gone, at: *at });
        }
    }
    out.sort_by_key(|c| c.added.is_empty());
    out.truncate(50);
    Ok(out)
}

const LEFT: f64 = 18.0;
const FOOT: f64 = 281.0;

/// Text set on A4 pages from the top down, as objects of an ordinary design.
struct Sheets<'a> {
    fonts: &'a Fonts,
    pages: Vec<Vec<Obj>>,
    y: f64,
}
impl Sheets<'_> {
    fn text(&mut self, text: &str, weight: u16, size: f64, inset: f64, gap: f64) {
        let font = if weight == 700 { "Barlow Condensed" } else { "Barlow" };
        let (x, w) = (LEFT + inset, 210.0 - 2.0 * LEFT - inset);
        // Two stars would switch bold on and off, and brackets would be fields.
        let text = text.replace("**", "");
        let style = Style2 { font, weight, italic: false, size, align: Align::Left, valign: VAlign::Top, leading: 1.25, tracking: 0.0, fit: Fit::Wrap };
        let h = self.fonts.lay(&text, &style, w, 1e4).h + 0.2;
        if self.y + h > FOOT {
            self.pages.push(vec![]);
            self.y = 18.0;
        }
        let kind = Kind::Text { text: text.replace('{', "{{").replace('}', "}}"), font: font.into(), weight, italic: false, size, align: Align::Left, valign: VAlign::Top, leading: 1.25, tracking: 0.0, fit: Fit::Wrap, color: "#16130f".into(), caps: false };
        if let Some(l) = self.pages.last_mut() {
            l.push(Obj { id: format!("t{}", l.len()), name: String::new(), x, y: self.y, w, h, rot: 0.0, locked: false, hidden: false, when: None, kind });
        }
        self.y += h + gap;
    }
    fn head(&mut self, t: &str) {
        self.y += 3.0;
        self.text(t, 700, 15.0, 0.0, 1.5);
    }
}

/// A page or two to keep with the batch papers: the label at true size and everything that was looked at.
pub fn sheet(t: &Tools, r: &Ready, p: &Proof, at: usize) -> Vec<u8> {
    let mut o = Sheets { fonts: t.fonts, pages: vec![vec![]], y: 18.0 };
    o.text("Label check", 700, 26.0, 0.0, 0.5);
    o.text(&format!("{}, {}. {} of {} different labels looked at.", r.design.name, r.plan.now.strftime("%-d %B %Y, %H:%M"), p.looked, p.records), 400, 10.0, 0.0, 4.0);
    let label = r.plan.units.iter().find(|u| u.row == at).or(r.plan.units.first()).map(|u| t.scene(r, u, Device::dpi(r.design.dpi, r.design.mono))).filter(|l| l.h < 180.0 && l.w <= 174.0);
    o.text(&format!("Row {}{}", at + 1, if label.is_some() { ", at its true size" } else { " is too large to show on this page" }), 600, 9.0, 0.0, 1.5);
    let label_at = o.y;
    o.y += label.as_ref().map_or(0.0, |l| l.h + 5.0);

    let must = p.found.iter().filter(|f| f.finding.weight == food::Weight::Must).count() + p.groups.iter().filter(|g| g.issue.level == Level::Stop).count();
    o.head(&if must == 0 { "Nothing to put right was found".to_owned() } else { format!("{must} to put right") });
    let on = |count: usize, rows: &[usize]| {
        let list = rows.iter().map(usize::to_string).collect::<Vec<_>>().join(", ");
        if p.records > 1 { format!(" On {count} label{}, row {list}{}.", if count == 1 { "" } else { "s" }, if count > rows.len() { " and more" } else { "" }) } else { String::new() }
    };
    let sign = |must: bool| if must { "Must" } else { "Look" };
    for f in &p.found {
        let x = &f.finding;
        o.text(&format!("{}: {}", sign(x.weight == food::Weight::Must), x.title), 600, 10.0, 0.0, 0.2);
        o.text(&format!("{}{} {}", x.detail, on(f.count, &f.rows), x.source.map(|s| format!("{}, {}", s.label, s.url)).unwrap_or_default()), 400, 8.5, 6.0, 2.0);
    }
    for g in &p.groups {
        o.text(&format!("{}: {}", sign(g.issue.level == Level::Stop), g.issue.message), 600, 10.0, 0.0, 0.2);
        o.text(&format!("{}{}", g.issue.hint, on(g.count, &g.rows)), 400, 8.5, 6.0, 2.0);
    }
    if !p.facts.is_empty() {
        o.head(&format!("What row {} says", at + 1));
        for f in p.facts.iter().filter(|f| f.needed || f.state == "here") {
            let what = match f.state {
                "here" => f.text.replace('\n', " / "),
                "elsewhere" => "on another label of this pack, as told by the user".into(),
                "unneeded" => "not needed, as told by the user".into(),
                _ => "not found".into(),
            };
            o.text(&format!("{:?}: {what}", f.role), 400, 9.0, 0.0, 0.8);
        }
    }
    if !p.codes.is_empty() {
        o.head("Barcodes after damage");
        for c in &p.codes {
            let s = &c.strength;
            o.text(&format!("{} “{}”, row {}: {} of {} damage steps read. Bars {:.3} mm, contrast {}%.", s.kind, s.reads, c.row, s.passed, s.total, s.module, s.contrast), 400, 9.0, 0.0, 0.8);
        }
    }
    if !p.changes.is_empty() {
        o.head("Allergens changed since the last print");
        for c in &p.changes {
            let mut said = vec![];
            if !c.added.is_empty() {
                said.push(format!("now holds {}", c.added.join(", ")));
            }
            if !c.gone.is_empty() {
                said.push(format!("no longer holds {}", c.gone.join(", ")));
            }
            o.text(&format!("Row {}, {}: {}.", c.row, c.name, said.join(", ")), 400, 9.0, 0.0, 0.8);
        }
    }
    o.y += 4.0;
    o.text("This sheet lists what a program found by reading the label. It is not legal advice, and no proof that the label or the food is right. The barcode test is a practical one with a software reader, not an ISO 15416 or 15415 grade.", 400, 8.0, 0.0, 6.0);
    o.text("Checked by ______________________________     Date ____________________", 400, 10.0, 0.0, 0.0);

    let mut d = crate::core::starters::blank();
    d.stock.w = 210.0;
    d.stock.h = 297.0;
    d.stock.shape = Outline { kind: OutlineKind::Rect, r: 0.0, hole: 0.0 };
    let mut pdf = Writer::new(&format!("Label check, {}", r.design.name));
    let shown = label.map(|mut l| {
        l.items.push(scene::Item::line(scene::outline(&r.design.stock), 0.15, scene::Rgb::parse("#8c8c8c")));
        l
    });
    for (i, objects) in o.pages.into_iter().enumerate() {
        d.objects = objects;
        let s = scene::build(&d, &Record::new(), &Ctx::default(), Device::dpi(300, false), t.fonts, &|_| None);
        let mut all = vec![(0.0, 0.0, &s)];
        if let (0, Some(l)) = (i, &shown) {
            all.push((LEFT, label_at, l));
        }
        pdf.page(210.0, 297.0, &all, 0.0);
    }
    pdf.finish()
}
