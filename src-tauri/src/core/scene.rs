// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! One finished label: a design, one record and one printer give drawing steps and a list of problems.
//! Screen, PDF, PNG and every printer draw from this, so they cannot disagree.
use super::barcode::{self, Code, Pattern};
use super::model::*;
use super::path::{Path, Tf};
use super::symbols;
use super::template;
use super::text::{Fonts, PT, Style2};
use image::RgbaImage;
use serde::Serialize;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Device {
    /// Dots per millimetre, after any size correction.
    pub dx: f64,
    pub dy: f64,
    pub mono: bool,
}
impl Device {
    pub fn dpi(dpi: u32, mono: bool) -> Device {
        let d = f64::from(dpi.clamp(72, 2400)) / 25.4;
        Device { dx: d, dy: d, mono }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb(pub u8, pub u8, pub u8);
impl Rgb {
    pub fn parse(s: &str) -> Rgb {
        let h = s.trim_start_matches('#');
        let n = u32::from_str_radix(h, 16).unwrap_or(0);
        if h.len() == 3 { Rgb((n >> 8 & 15) as u8 * 17, (n >> 4 & 15) as u8 * 17, (n & 15) as u8 * 17) } else { Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8) }
    }
    pub fn light(self) -> f64 {
        (0.2126 * f64::from(self.0) + 0.7152 * f64::from(self.1) + 0.0722 * f64::from(self.2)) / 255.0
    }
    /// What a scanner's red light gets back.
    fn red(self) -> f64 {
        f64::from(self.0) / 255.0
    }
    pub fn css(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

#[derive(Debug, Clone)]
pub enum Op {
    Fill { path: Path, color: Rgb },
    Stroke { path: Path, width: f64, color: Rgb, dash: Option<f64> },
    /// Rectangles that sit exactly on printer dots: left, top, width, height.
    Bars { dots: Vec<[i32; 4]>, color: Rgb },
    /// Picture placed by a transform from its pixels to millimetres.
    Picture { image: Arc<RgbaImage>, key: String, place: Tf, clip: [f64; 4], turn: Tf, tone: Tone, threshold: u8 },
}

/// Facts about a barcode for the inspector and for printer languages.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BarInfo {
    /// Width of the thinnest bar.
    pub module: f64,
    pub module_dots: u32,
    pub modules: u32,
    /// Clear space needed, as a box on the label.
    pub quiet: [f64; 4],
    pub reads: String,
    #[serde(skip)]
    pub kind: Symbology,
    #[serde(skip)]
    pub code: Code,
    /// Bars only: left, top, width, height in dots on the label.
    #[serde(skip)]
    pub dots: [i32; 4],
    /// Quarter turns clockwise.
    #[serde(skip)]
    pub turns: u8,
    /// Nothing but plain bars, so a printer can draw it by itself.
    #[serde(skip)]
    pub simple: bool,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub id: String,
    pub ops: Vec<Op>,
    /// What the ink covers, after turning.
    pub ink: Option<[f64; 4]>,
    pub bar: Option<BarInfo>,
    /// Type size after fitting.
    pub size: Option<f64>,
    pub text: Option<String>,
    /// Printed height of a small x and of a figure, in millimetres.
    pub heights: Option<[f64; 2]>,
}

impl Item {
    /// A plain hairline that belongs to no object.
    pub fn line(path: Path, width: f64, color: Rgb) -> Item {
        Item { id: String::new(), ops: vec![Op::Stroke { path, width, color, dash: None }], ink: None, bar: None, size: None, text: None, heights: None }
    }
}

#[derive(Debug, Clone)]
pub struct Scene {
    pub w: f64,
    pub h: f64,
    pub dev: Device,
    pub items: Vec<Item>,
    pub issues: Vec<Issue>,
}

pub type Pictures<'a> = &'a dyn Fn(&str) -> Option<Arc<RgbaImage>>;

pub fn build(d: &Design, rec: &Record, ctx: &Ctx, dev: Device, fonts: &Fonts, pics: Pictures) -> Scene {
    let mut s = Scene { w: d.stock.w, h: d.stock.h, dev, items: vec![], issues: vec![] };
    for o in d.objects.iter().filter(|o| !o.hidden) {
        if let Some(w) = &o.when {
            match template::holds(w, rec, ctx) {
                Ok(true) => {}
                Ok(false) => continue,
                Err(e) => {
                    s.issues.push(Issue::new(Level::Stop, Some(&o.id), "field", e, "Fix the condition on this object."));
                    continue;
                }
            }
        }
        let item = draw(o, rec, ctx, dev, fonts, pics, &mut s.issues);
        s.items.push(item);
    }
    look_over(d, &mut s);
    s
}

fn tint(s: &str) -> Rgb {
    Rgb::parse(s)
}

fn draw(o: &Obj, rec: &Record, ctx: &Ctx, dev: Device, fonts: &Fonts, pics: Pictures, issues: &mut Vec<Issue>) -> Item {
    let mut it = Item { id: o.id.clone(), ops: vec![], ink: None, bar: None, size: None, text: None, heights: None };
    let turn = Tf::turn(o.rot, o.x + o.w / 2.0, o.y + o.h / 2.0);
    let mut say = |level, code, m: String, h: &str| issues.push(Issue::new(level, Some(&o.id), code, m, h));
    match &o.kind {
        Kind::Text { text, font, weight, italic, size, align, valign, leading, tracking, fit, color, caps } => {
            let t = match template::fill(text, rec, ctx) {
                Ok(t) => t,
                Err(e) => {
                    say(Level::Stop, "field", e, "Pick the field again from the list, or fix the table.");
                    return it;
                }
            };
            let t = if *caps { t.to_uppercase() } else { t };
            let style = Style2 { font, weight: *weight, italic: *italic, size: *size, align: *align, valign: *valign, leading: *leading, tracking: *tracking, fit: *fit };
            let l = fonts.lay(&t, &style, o.w, o.h);
            if l.too_big && !t.trim().is_empty() {
                say(Level::Care, "overflow", format!("“{}” does not fit its box.", short(&t)), "Make the box larger, or choose Shrink to fit.");
            }
            if l.no_font {
                say(Level::Care, "font", format!("The font {font} is not on this computer. Another one is used."), "Install the font, or choose one that comes with Tagpress.");
            }
            if let Some(c) = l.no_glyph {
                say(Level::Care, "glyph", format!("No installed font can draw “{c}”."), "Choose a font that covers this language.");
            }
            if l.size < 4.0 && !t.trim().is_empty() {
                say(Level::Care, "tiny", format!("“{}” prints at {:.1} pt, which is hard to read.", short(&t), l.size), "Shorten the text or make its box larger.");
            }
            it.size = Some(l.size);
            it.heights = Some(fonts.heights(&style, l.size));
            it.text = Some(t);
            it.ops.push(Op::Fill { path: l.path.map(Tf::at(o.x, o.y).then(turn)), color: tint(color) });
        }
        Kind::Shape { shape, fill, stroke, stroke_w, radius, dash } => {
            let sw = if stroke.is_some() { stroke_w.max(0.0) } else { 0.0 };
            let outer = figure(*shape, o, *radius);
            if let (Some(c), true) = (fill, *shape != Figure::Line) {
                it.ops.push(Op::Fill { path: outer.map(turn), color: tint(c) });
            }
            if let Some(c) = stroke.as_ref().filter(|_| sw > 0.0) {
                // Strokes stay inside the box, so the box is the printed size.
                let i = Obj { x: o.x + sw / 2.0, y: o.y + sw / 2.0, w: (o.w - sw).max(0.0), h: (o.h - sw).max(0.0), ..o.clone() };
                let p = if *shape == Figure::Line { Path(vec![super::path::Seg::M(o.x as f32, (o.y + o.h / 2.0) as f32), super::path::Seg::L((o.x + o.w) as f32, (o.y + o.h / 2.0) as f32)]) } else { figure(*shape, &i, (radius - sw / 2.0).max(0.0)) };
                it.ops.push(Op::Stroke { path: p.map(turn), width: sw, color: tint(c), dash: dash.then_some(sw * 2.5) });
            }
        }
        Kind::Symbol { symbol, color, heft } => match symbols::path(symbol) {
            Some(p) => {
                let k = o.w.min(o.h) / 24.0;
                let place = Tf::scale(k, k).then(Tf::at(o.x + (o.w - 24.0 * k) / 2.0, o.y + (o.h - 24.0 * k) / 2.0)).then(turn);
                it.ops.push(Op::Stroke { path: p.map(place), width: 2.0 * k * heft.clamp(0.25, 3.0), color: tint(color), dash: None });
            }
            None => say(Level::Stop, "symbol", "This symbol is not in the library.".into(), "Choose another symbol."),
        },
        Kind::Image { asset, fit, tone, threshold } => match pics(asset) {
            Some(img) => {
                let (iw, ih) = (f64::from(img.width()), f64::from(img.height()));
                let (kx, ky) = match fit {
                    PicFit::Stretch => (o.w / iw, o.h / ih),
                    PicFit::Contain => {
                        let k = (o.w / iw).min(o.h / ih);
                        (k, k)
                    }
                    PicFit::Cover => {
                        let k = (o.w / iw).max(o.h / ih);
                        (k, k)
                    }
                };
                let sharp = 25.4 / kx.max(ky);
                if sharp < 100.0 && *tone == Tone::Dots {
                    say(Level::Care, "soft", format!("This picture has only {sharp:.0} dots per inch at this size."), "Use a larger picture, or make it smaller on the label.");
                }
                let place = Tf::scale(kx, ky).then(Tf::at(o.x + (o.w - iw * kx) / 2.0, o.y + (o.h - ih * ky) / 2.0));
                it.ops.push(Op::Picture { image: img, key: asset.clone(), place, clip: [o.x, o.y, o.w, o.h], turn, tone: *tone, threshold: *threshold });
            }
            None => say(Level::Stop, "picture", "The picture is missing from the library.".into(), "Choose the picture again."),
        },
        Kind::Barcode { symbology, data, human, human_size, font, color, ecc, bearer } => {
            let v = match template::fill(data, rec, ctx) {
                Ok(v) => v,
                Err(e) => {
                    say(Level::Stop, "field", e, "Pick the field again from the list, or fix the table.");
                    return it;
                }
            };
            let code = match barcode::encode(*symbology, &v, *ecc) {
                Ok(c) => c,
                Err(e) => {
                    say(Level::Stop, "barcode", e, "Correct the number, or choose another barcode type.");
                    return it;
                }
            };
            it.text = Some(v);
            place_code(o, *symbology, code, *human, *human_size, font, tint(color), *bearer, dev, fonts, &mut it, &mut say);
        }
    }
    it.ink = it.ops.iter().filter_map(|op| ink(op, dev)).reduce(join);
    it
}

fn short(s: &str) -> String {
    let t: String = s.split_whitespace().collect::<Vec<_>>().join(" ").replace("**", "");
    if t.chars().count() > 28 { format!("{}…", t.chars().take(27).collect::<String>()) } else { t }
}

fn join(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
    [x, y, (a[0] + a[2]).max(b[0] + b[2]) - x, (a[1] + a[3]).max(b[1] + b[3]) - y]
}

fn ink(op: &Op, dev: Device) -> Option<[f64; 4]> {
    let from = |b: [f64; 4], m: f64| [b[0] - m, b[1] - m, b[2] - b[0] + 2.0 * m, b[3] - b[1] + 2.0 * m];
    match op {
        Op::Fill { path, .. } => path.bounds().map(|b| from(b, 0.0)),
        Op::Stroke { path, width, .. } => path.bounds().map(|b| from(b, width / 2.0)),
        Op::Bars { dots, .. } => dots.iter().map(|r| [f64::from(r[0]) / dev.dx, f64::from(r[1]) / dev.dy, f64::from(r[2]) / dev.dx, f64::from(r[3]) / dev.dy]).reduce(join),
        Op::Picture { clip: c, turn, .. } => Path::rect(c[0], c[1], c[2], c[3]).map(*turn).bounds().map(|b| from(b, 0.0)),
    }
}

fn figure(kind: Figure, o: &Obj, radius: f64) -> Path {
    let (x, y, w, h) = (o.x, o.y, o.w, o.h);
    let at = |u: f64, v: f64| (x + u * w, y + v * h);
    let round = |n: usize, f: &dyn Fn(usize) -> f64| {
        let p: Vec<_> = (0..n)
            .map(|i| {
                let (s, c) = (std::f64::consts::TAU * i as f64 / n as f64 - std::f64::consts::FRAC_PI_2).sin_cos();
                at(0.5 + 0.5 * f(i) * c, 0.5 + 0.5 * f(i) * s)
            })
            .collect();
        Path::poly(&p)
    };
    match kind {
        Figure::Rect => Path::rounded(x, y, w, h, radius),
        Figure::Ellipse => Path::oval(x, y, w, h),
        Figure::Line => Path::rect(x, y, w, h),
        Figure::Triangle => Path::poly(&[at(0.5, 0.0), at(1.0, 1.0), at(0.0, 1.0)]),
        Figure::Hexagon => Path::poly(&[at(0.25, 0.0), at(0.75, 0.0), at(1.0, 0.5), at(0.75, 1.0), at(0.25, 1.0), at(0.0, 0.5)]),
        Figure::Star => round(10, &|i| if i % 2 == 0 { 1.0 } else { 0.42 }),
        Figure::Burst => round(40, &|i| if i % 2 == 0 { 1.0 } else { 0.86 }),
        Figure::Arrow => Path::poly(&[at(0.0, 0.3), at(0.6, 0.3), at(0.6, 0.0), at(1.0, 0.5), at(0.6, 1.0), at(0.6, 0.7), at(0.0, 0.7)]),
    }
}

/// The edge of the label itself.
pub fn outline(s: &Stock) -> Path {
    let (w, h, r) = (s.w, s.h, s.shape.r);
    let mut p = match s.shape.kind {
        OutlineKind::Rect => Path::rounded(0.0, 0.0, w, h, r),
        OutlineKind::Oval => Path::oval(0.0, 0.0, w, h),
        OutlineKind::Tag => {
            let c = r.max(1.0).min(w / 2.5).min(h / 2.5);
            Path::poly(&[(c, 0.0), (w - c, 0.0), (w, c), (w, h), (0.0, h), (0.0, c)])
        }
        OutlineKind::Hexagon => Path::poly(&[(w * 0.25, 0.0), (w * 0.75, 0.0), (w, h * 0.5), (w * 0.75, h), (w * 0.25, h), (0.0, h * 0.5)]),
        OutlineKind::Arch => {
            use super::path::Seg::*;
            let (rx, ry, k) = (w / 2.0, (w / 2.0).min(h), 0.447_715_3);
            let f = |v: f64| v as f32;
            Path(vec![M(0.0, f(h)), L(0.0, f(ry)), C(0.0, f(ry * k), f(rx * k), 0.0, f(rx), 0.0), C(f(w - rx * k), 0.0, f(w), f(ry * k), f(w), f(ry)), L(f(w), f(h)), Z])
        }
        OutlineKind::Scallop => {
            // Bumps all the way round, drawn as quadratic arcs between points on an inner ring.
            let n = ((std::f64::consts::PI * w.min(h) / 5.0) as usize).clamp(12, 48);
            let pt = |a: f64, k: f64| ((w / 2.0 * (1.0 + k * a.cos())) as f32, (h / 2.0 * (1.0 + k * a.sin())) as f32);
            let step = std::f64::consts::TAU / n as f64;
            let first = pt(0.0, 0.94);
            let mut v = vec![super::path::Seg::M(first.0, first.1)];
            for i in 0..n {
                let (c, e) = (pt((i as f64 + 0.5) * step, 1.06), pt((i + 1) as f64 * step, 0.94));
                v.push(super::path::Seg::Q(c.0, c.1, e.0, e.1));
            }
            v.push(super::path::Seg::Z);
            Path(v)
        }
    };
    if s.shape.hole > 0.0 {
        let (d, y) = (s.shape.hole, hole_y(s));
        let mut hole = Path::oval(w / 2.0 - d / 2.0, y - d / 2.0, d, d);
        // Opposite direction, so both fill rules leave it open.
        hole = hole.map(Tf([-1.0, 0.0, 0.0, 1.0, w, 0.0]));
        p.extend(hole);
    }
    p
}

fn hole_y(s: &Stock) -> f64 {
    s.shape.hole * 1.5 + 1.0
}

/// Is a point on the label, away from the punched hole?
fn on_label(s: &Stock, x: f64, y: f64) -> bool {
    let (w, h, r) = (s.w, s.h, s.shape.r);
    let e = 0.05;
    if x < -e || y < -e || x > w + e || y > h + e {
        return false;
    }
    if s.shape.hole > 0.0 && (x - w / 2.0).hypot(y - hole_y(s)) < s.shape.hole / 2.0 {
        return false;
    }
    let (cx, cy) = ((x - w / 2.0).abs(), (y - h / 2.0).abs());
    match s.shape.kind {
        OutlineKind::Rect => {
            let (dx, dy) = ((cx - (w / 2.0 - r)).max(0.0), (cy - (h / 2.0 - r)).max(0.0));
            dx.hypot(dy) <= r + e || r == 0.0
        }
        OutlineKind::Oval => (cx / (w / 2.0)).hypot(cy / (h / 2.0)) <= 1.0 + e / w,
        OutlineKind::Scallop => (cx / (w / 2.0)).hypot(cy / (h / 2.0)) <= 0.94,
        OutlineKind::Tag => {
            let c = r.max(1.0).min(w / 2.5).min(h / 2.5);
            y >= c || cx <= w / 2.0 - c + y
        }
        OutlineKind::Hexagon => cx / (w / 2.0) <= 1.0 - 0.5 * cy / (h / 2.0) + e,
        OutlineKind::Arch => {
            let ry = (w / 2.0).min(h);
            y >= ry || (cx / (w / 2.0)).hypot((ry - y) / ry) <= 1.0
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn place_code(o: &Obj, kind: Symbology, code: Code, human: Human, human_size: f64, font: &str, color: Rgb, bearer: bool, dev: Device, fonts: &Fonts, it: &mut Item, say: &mut dyn FnMut(Level, &'static str, String, &str)) {
    let turns = ((o.rot / 90.0).round() as i64).rem_euclid(4) as u8;
    // Along the bars and across them, in dots.
    let (du, dv) = if turns.is_multiple_of(2) { (dev.dx, dev.dy) } else { (dev.dy, dev.dx) };
    let retail = kind.retail();
    let inner = if retail { code.quiet } else { (0, 0) };
    let total = code.modules() + inner.0 + inner.1;
    let show = human != Human::None;
    let size = human_size.clamp(3.0, 60.0);
    let strip = if show { size * PT * if retail { 0.92 } else { 1.15 } } else { 0.0 };
    let bars_h = o.h - strip;
    let (box_u, box_v) = ((o.w * du + 0.01).floor(), (bars_h * dv + 0.01).floor());
    let m = if kind.square() { (box_u / f64::from(total)).min(box_v / f64::from(code.rows())).floor() } else { (box_u / f64::from(total)).floor() } as i32;
    if m < 1 || box_v < 2.0 {
        let need = f64::from(total) / du;
        say(Level::Stop, "narrow", format!("This barcode does not fit. At this print sharpness it needs at least {need:.1} mm."), "Make the box wider, or shorten the number.");
        return;
    }
    let (code_u, code_v) = (code.modules() as i32 * m, if kind.square() { code.rows() as i32 * m } else { box_v as i32 });
    // The box on the label, turned about its middle.
    let (bw, bh) = if turns.is_multiple_of(2) { (o.w, o.h) } else { (o.h, o.w) };
    let (left, top) = (o.x + o.w / 2.0 - bw / 2.0, o.y + o.h / 2.0 - bh / 2.0);
    let (ox, oy) = ((left * dev.dx).round() as i32, (top * dev.dy).round() as i32);
    let (full_u, full_v) = ((o.w * du).round() as i32, (o.h * dv).round() as i32);
    let u0 = (full_u - total as i32 * m) / 2 + inner.0 as i32 * m;
    let above = human == Human::Above;
    let v0 = if above { full_v - code_v } else { 0 } + if kind.square() && !show { (full_v - code_v) / 2 } else { 0 };
    let spin = |[u, v, w, h]: [i32; 4]| match turns {
        0 => [ox + u, oy + v, w, h],
        1 => [ox + full_v - v - h, oy + u, h, w],
        2 => [ox + full_u - u - w, oy + full_v - v - h, w, h],
        _ => [ox + v, oy + full_u - u - w, h, w],
    };
    let mut dots = vec![];
    match &code.pattern {
        Pattern::Bars(b) => {
            let mut u = 0;
            let drop = if show && retail && !above { 5 * m } else { 0 };
            for (i, w) in b.iter().enumerate() {
                let w = i32::from(*w);
                if i % 2 == 0 {
                    let guard = code.guards.iter().any(|g| u >= g.0 as i32 && u < g.1 as i32);
                    // Guard bars reach down between the digits, never past the box.
                    let h = code_v + if guard { drop.min(full_v - v0 - code_v).max(0) } else { 0 };
                    dots.push(spin([u0 + u * m, v0, w * m, h]));
                }
                u += w;
            }
            if bearer {
                let t = (2 * m).max(1);
                let pad = 10 * m;
                dots.push(spin([u0 - pad, v0, code_u + 2 * pad, t]));
                dots.push(spin([u0 - pad, v0 + code_v - t, code_u + 2 * pad, t]));
            }
        }
        Pattern::Grid { n, dark, .. } => {
            // Runs of dark squares become one rectangle.
            for (y, row) in dark.chunks(*n).enumerate() {
                let mut x = 0;
                while x < *n {
                    let len = row[x..].iter().take_while(|d| **d).count();
                    if len > 0 {
                        dots.push(spin([u0 + x as i32 * m, v0 + y as i32 * m, len as i32 * m, m]));
                    }
                    x += len.max(1);
                }
            }
        }
    }
    let area = spin([u0, v0, code_u, code_v]);
    it.ops.push(Op::Bars { dots, color });
    let turn = Tf::turn(f64::from(turns) * 90.0, o.x + o.w / 2.0, o.y + o.h / 2.0);
    if show {
        let mm = |u: f64| u / du;
        let style = |fit| Style2 { font, weight: 500, italic: false, size, align: Align::Center, valign: VAlign::Middle, leading: 1.0, tracking: if retail { 0.0 } else { 40.0 }, fit };
        let mut path = Path::default();
        // Digits hang just below the bars, or sit just above them.
        let y = if above { 0.0 } else { mm(f64::from(v0 + code_v)) };
        if code.digits.is_empty() {
            let l = fonts.lay(&code.human, &style(Fit::Line), o.w, strip);
            path.extend(l.path.map(Tf::at(o.x, o.y + y)));
        } else {
            // Digits must fit between the guards at seven modules each.
            let room = mm(7.0 * f64::from(m));
            let s = Style2 { size: size.min(room / PT * 1.75), ..style(Fit::Wrap) };
            for (at, d) in &code.digits {
                let l = fonts.lay(d, &Style2 { size: s.size, ..style(Fit::Line) }, 40.0, strip);
                path.extend(l.path.map(Tf::at(o.x + mm(f64::from(u0) + f64::from(*at) * f64::from(m)) - 20.0, o.y + y)));
            }
        }
        it.ops.push(Op::Fill { path: path.map(turn), color });
    }
    let q = |[u, v, w, h]: [i32; 4]| {
        let r = spin([u, v, w, h]);
        [f64::from(r[0]) / dev.dx, f64::from(r[1]) / dev.dy, f64::from(r[2]) / dev.dx, f64::from(r[3]) / dev.dy]
    };
    let (ql, qr) = (code.quiet.0 as i32 * m, code.quiet.1 as i32 * m);
    let qv = if kind.square() { ql } else { 0 };
    let module = f64::from(m) / du;
    let least = match kind {
        k if k.retail() => 0.26,
        Symbology::Itf14 => 0.49,
        k if k.square() => 0.25,
        _ => 0.165,
    };
    if module < least {
        say(Level::Care, "fine", format!("The thinnest bar is {module:.2} mm. Many scanners need {least:.2} mm for this type."), "Make the barcode wider.");
    }
    let tall = f64::from(code_v) / dv;
    let (floor, why) = if retail { (12.0, "at a till") } else { (6.0, "by hand") };
    if !kind.square() && tall < floor {
        say(Level::Care, "low", format!("Bars {tall:.1} mm high are hard to scan {why}."), "Make the barcode taller.");
    }
    if color.red() > 0.45 && !dev.mono {
        say(Level::Care, "contrast", "Scanners use red light and may not see this bar colour.".into(), "Use black, dark blue or dark green bars.");
    }
    it.bar = Some(BarInfo {
        module,
        module_dots: m as u32,
        modules: code.modules(),
        quiet: q([u0 - ql, v0 - qv, code_u + ql + qr, code_v + 2 * qv]),
        reads: code.reads.clone(),
        kind,
        dots: area,
        turns,
        simple: color.light() < 0.3 && !(show && retail) && !bearer,
        code,
    });
}

/// Box width that gives bars of `dots` printer dots each.
pub fn width_for(info: &BarInfo, dots: u32, dev: Device) -> f64 {
    let extra = if info.kind.retail() { info.code.quiet.0 + info.code.quiet.1 } else { 0 };
    let d = if info.turns.is_multiple_of(2) { dev.dx } else { dev.dy };
    f64::from((info.modules + extra) * dots) / d
}

fn hits(a: [f64; 4], b: [f64; 4]) -> bool {
    let e = 0.02;
    a[0] + e < b[0] + b[2] && b[0] + e < a[0] + a[2] && a[1] + e < b[1] + b[3] && b[1] + e < a[1] + a[3]
}
fn within(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] >= b[0] - 0.02 && a[1] >= b[1] - 0.02 && a[0] + a[2] <= b[0] + b[2] + 0.02 && a[1] + a[3] <= b[1] + b[3] + 0.02
}

/// Checks that need the whole label.
fn look_over(d: &Design, s: &mut Scene) {
    let mut found = vec![];
    let objs: Vec<&Obj> = s.items.iter().filter_map(|i| d.objects.iter().find(|o| o.id == i.id)).collect();
    for (n, (it, o)) in s.items.iter().zip(&objs).enumerate() {
        let Some(ink) = it.ink else { continue };
        let corners = |[x, y, w, h]: [f64; 4]| [(x, y), (x + w, y), (x, y + h), (x + w, y + h)];
        let page = [0.0, 0.0, s.w, s.h];
        // Shapes and pictures may bleed over the edge on purpose.
        let bleeds = matches!(o.kind, Kind::Shape { .. } | Kind::Image { .. });
        if !hits(ink, page) {
            found.push(Issue::new(Level::Care, Some(&o.id), "outside", "This object is off the label and will not print.", "Move it back, or delete it."));
        } else if !bleeds && !corners(ink).iter().all(|(x, y)| on_label(&d.stock, *x, *y)) {
            let level = if it.bar.is_some() { Level::Stop } else { Level::Care };
            found.push(Issue::new(level, Some(&o.id), "edge", if it.bar.is_some() { "Part of the barcode is off the label." } else { "Part of this object is off the label." }, "Move it inside the edge."));
        }
        let Some(b) = &it.bar else {
            // Light ink vanishes on a printer that only knows black.
            if s.dev.mono {
                let pale = it.ops.iter().any(|op| matches!(op, Op::Fill { color, .. } | Op::Stroke { color, .. } if (0.5..0.95).contains(&color.light())));
                if pale {
                    found.push(Issue::new(Level::Care, Some(&o.id), "pale", "This colour is too light for a black-only printer and will not show.", "Use black, or a much darker colour."));
                }
            }
            continue;
        };
        let q = b.quiet;
        let mut crowd: Option<String> = None;
        if !corners(q).iter().all(|(x, y)| on_label(&d.stock, *x, *y)) {
            crowd = Some("the edge of the label".into());
        }
        let mut under = Rgb::parse(&d.paper);
        for (k, (other, oo)) in s.items.iter().zip(&objs).enumerate() {
            if k == n {
                continue;
            }
            let Some(oi) = other.ink.filter(|i| hits(*i, q)) else { continue };
            if let Kind::Shape { shape, fill, stroke, stroke_w, .. } = &oo.kind {
                let sw = if stroke.is_some() { *stroke_w } else { 0.0 };
                let hollow = [oi[0] + sw, oi[1] + sw, oi[2] - 2.0 * sw, oi[3] - 2.0 * sw];
                if matches!(shape, Figure::Rect) && within(q, hollow) {
                    if let Some(f) = fill {
                        if k > n {
                            found.push(Issue::new(Level::Stop, Some(&o.id), "covered", "A filled shape covers this barcode.", "Send the shape to the back."));
                        }
                        under = Rgb::parse(f);
                    }
                    continue;
                }
                // Plain white patches do no harm next to the bars.
                if fill.as_ref().is_some_and(|f| Rgb::parse(f).light() > 0.9) && sw == 0.0 && k < n {
                    continue;
                }
            }
            let name = other.text.as_ref().map_or_else(|| "another object".to_owned(), |t| format!("“{}”", short(t)));
            crowd.get_or_insert(name);
        }
        if under.red() < 0.6 {
            found.push(Issue::new(Level::Stop, Some(&o.id), "contrast", "The background is too dark for a scanner to find the bars.", "Put a white or light shape behind the barcode."));
        }
        if let Some(c) = crowd {
            let need = if b.kind.square() { b.module * f64::from(b.code.quiet.0) } else { b.module * f64::from(b.code.quiet.0.max(b.code.quiet.1)) };
            found.push(Issue::new(Level::Care, Some(&o.id), "quiet", format!("The barcode is too close to {c}. It needs {need:.1} mm of clear space beside it."), "Move things apart, or make the barcode smaller."));
        }
    }
    s.issues.extend(found);
    s.issues.sort_by_key(|i| i.level);
}
