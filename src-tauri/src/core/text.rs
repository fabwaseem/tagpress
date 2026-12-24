// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Text to outlines. What the screen shows, what a PDF holds and what a printer burns are the same curves.
use super::model::{Align, Fit, VAlign};
use super::path::{Path, Seg, Tf};
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap, fontdb};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub const PT: f64 = 25.4 / 72.0;
/// Layout runs at ten units to the millimetre.
const K: f64 = 10.0;

const BUILT_IN: &[&[u8]] = &[
    include_bytes!("../../resources/fonts/Barlow-Regular.ttf"),
    include_bytes!("../../resources/fonts/Barlow-Italic.ttf"),
    include_bytes!("../../resources/fonts/Barlow-SemiBold.ttf"),
    include_bytes!("../../resources/fonts/Barlow-Bold.ttf"),
    include_bytes!("../../resources/fonts/Barlow-ExtraBold.ttf"),
    include_bytes!("../../resources/fonts/BarlowCondensed-Medium.ttf"),
    include_bytes!("../../resources/fonts/BarlowCondensed-SemiBold.ttf"),
    include_bytes!("../../resources/fonts/BarlowCondensed-Bold.ttf"),
    include_bytes!("../../resources/fonts/BarlowCondensed-ExtraBold.ttf"),
    include_bytes!("../../resources/fonts/AllertaStencil-Regular.ttf"),
    include_bytes!("../../resources/fonts/BebasNeue-Regular.ttf"),
    include_bytes!("../../resources/fonts/Bitter-Variable.ttf"),
    include_bytes!("../../resources/fonts/DMSerifDisplay-Regular.ttf"),
    include_bytes!("../../resources/fonts/Kalam-Bold.ttf"),
    include_bytes!("../../resources/fonts/Pacifico-Regular.ttf"),
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyInfo {
    pub name: String,
    pub weights: Vec<u16>,
    pub italic: bool,
    /// Ships with Tagpress, so it looks the same on every computer.
    pub built_in: bool,
}

struct Inner {
    fs: FontSystem,
    glyphs: HashMap<(fontdb::ID, u16, u16), Arc<Path>>,
    built_in: usize,
}

pub struct Fonts(Mutex<Inner>);

pub struct Style2<'a> {
    pub font: &'a str,
    pub weight: u16,
    pub italic: bool,
    /// Points.
    pub size: f64,
    pub align: Align,
    pub valign: VAlign,
    pub leading: f64,
    pub tracking: f64,
    pub fit: Fit,
}

#[derive(Debug, Clone, Default)]
pub struct Laid {
    /// Millimetres from the top left of the box.
    pub path: Path,
    pub lines: usize,
    /// Size used, in points.
    pub size: f64,
    /// Space the text needs.
    pub w: f64,
    pub h: f64,
    pub too_big: bool,
    pub no_font: bool,
    /// The first character no installed font can draw.
    pub no_glyph: Option<char>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new(false)
    }
}

impl Fonts {
    pub fn new(system: bool) -> Fonts {
        let mut db = fontdb::Database::new();
        for f in BUILT_IN {
            db.load_font_source(fontdb::Source::Binary(Arc::new(*f)));
        }
        let built_in = db.len();
        if system {
            db.load_system_fonts();
        }
        db.set_sans_serif_family("Barlow");
        Fonts(Mutex::new(Inner { fs: FontSystem::new_with_locale_and_db("en-US".into(), db), glyphs: HashMap::new(), built_in }))
    }
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn families(&self) -> Vec<FamilyInfo> {
        let g = self.lock();
        let n = g.built_in;
        let mut m: BTreeMap<String, FamilyInfo> = BTreeMap::new();
        for (i, f) in g.fs.db().faces().enumerate() {
            let Some((name, _)) = f.families.first() else { continue };
            // Vertical writing copies and symbol sets that hold no letters.
            if name.starts_with('@') || name.starts_with('.') {
                continue;
            }
            let e = m.entry(name.clone()).or_insert_with(|| FamilyInfo { name: name.clone(), weights: vec![], italic: false, built_in: false });
            e.built_in |= i < n;
            if name == "Bitter" {
                e.weights.extend([400, 600, 700, 800]);
            }
            e.weights.push(f.weight.0);
            e.italic |= f.style != Style::Normal;
        }
        m.into_values()
            .map(|mut f| {
                f.weights.sort_unstable();
                f.weights.dedup();
                f
            })
            .collect()
    }

    /// How tall a small x and the figure 1 print, measured on the letters themselves.
    pub fn heights(&self, s: &Style2, size: f64) -> [f64; 2] {
        let mut g = self.lock();
        let mut tall = |t: &str| g.run(t, s, 100.0, None).path.bounds().map_or(0.0, |b| b[3] - b[1]) * size / 100.0;
        [tall("x"), tall("1")]
    }

    /// Asks the font list through `db()`: `db_mut()` makes the font system forget which fonts fit, and
    /// ranking every font of the PC again for each text took most of a second for one label.
    pub fn lay(&self, text: &str, s: &Style2, w: f64, h: f64) -> Laid {
        let mut g = self.lock();
        let no_font = !g.fs.db().faces().any(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(s.font)));
        let start = s.size.clamp(1.0, 2000.0);
        let mut one = |size: f64, wrap: Option<f64>| g.run(text, s, size, wrap);
        let slack = 0.02;
        let mut l = match s.fit {
            Fit::Wrap => one(start, Some(w)),
            Fit::Line => {
                let l = one(start, None);
                let k = (w / l.w.max(1e-6)).min(h / l.h.max(1e-6));
                if k < 1.0 && l.w > 0.0 { one((start * k * 0.998).max(1.0), None) } else { l }
            }
            Fit::Shrink => {
                let ok = |l: &Laid| l.h <= h + slack && l.w <= w + slack;
                let l = one(start, Some(w));
                if ok(&l) {
                    l
                } else {
                    let (mut lo, mut hi) = (1.0f64.min(start), start);
                    let mut best = one(lo, Some(w));
                    for _ in 0..12 {
                        let mid = (lo + hi) / 2.0;
                        let t = one(mid, Some(w));
                        if ok(&t) {
                            lo = mid;
                            best = t;
                        } else {
                            hi = mid;
                        }
                    }
                    best
                }
            }
        };
        l.too_big = l.w > w + slack || l.h > h + slack;
        l.no_font = no_font;
        // Lines are already placed across the width given to the layout; a single line has none.
        let dx = if s.fit == Fit::Line {
            match s.align {
                Align::Left => 0.0,
                Align::Center => (w - l.w) / 2.0,
                Align::Right => w - l.w,
            }
        } else {
            0.0
        };
        let dy = match s.valign {
            VAlign::Top => 0.0,
            VAlign::Middle => (h - l.h) / 2.0,
            VAlign::Bottom => h - l.h,
        };
        l.path = l.path.map(Tf::at(dx, dy));
        l
    }
}

/// `**bold**` parts of a text.
pub fn spans(text: &str) -> Vec<(&str, bool)> {
    let n = text.matches("**").count();
    let mut out = vec![];
    for (i, p) in text.split("**").enumerate() {
        // An unpaired mark at the end does nothing.
        if !p.is_empty() {
            out.push((p, i % 2 == 1 && i < n + n % 2 && !(n % 2 == 1 && i == n)));
        }
    }
    out
}

impl Inner {
    fn run(&mut self, text: &str, s: &Style2, size: f64, wrap: Option<f64>) -> Laid {
        let px = (size * PT * K) as f32;
        let mut b = Buffer::new_empty(Metrics::new(px, px * s.leading.clamp(0.5, 5.0) as f32));
        b.set_wrap(if wrap.is_some() { Wrap::WordOrGlyph } else { Wrap::None });
        b.set_size(wrap.map(|w| (w * K) as f32), None);
        let base = Attrs::new().family(Family::Name(s.font)).weight(Weight(s.weight)).style(if s.italic { Style::Italic } else { Style::Normal }).letter_spacing((s.tracking / 1000.0) as f32);
        let heavy = base.clone().weight(Weight(if s.weight >= 600 { 800 } else { 700 }));
        let align = match s.align {
            Align::Left => cosmic_text::Align::Left,
            Align::Center => cosmic_text::Align::Center,
            Align::Right => cosmic_text::Align::Right,
        };
        let parts = spans(text);
        b.set_rich_text(parts.iter().map(|(t, bold)| (*t, if *bold { heavy.clone() } else { base.clone() })), &base, Shaping::Advanced, wrap.map(|_| align));
        b.shape_until_scroll(&mut self.fs, false);
        let mut out = Laid { size, ..Default::default() };
        let mut placed = vec![];
        for r in b.layout_runs() {
            out.lines += 1;
            out.w = out.w.max(f64::from(r.line_w) / K);
            out.h = out.h.max(f64::from(r.line_top + r.line_height) / K);
            for g in r.glyphs {
                if g.glyph_id == 0 && out.no_glyph.is_none() {
                    out.no_glyph = r.text.get(g.start..g.end).and_then(|t| t.chars().find(|c| !c.is_whitespace() && !c.is_control()));
                }
                placed.push((g.font_id, g.glyph_id, g.font_weight.0, g.x + g.x_offset * g.font_size, r.line_y + g.y - g.y_offset * g.font_size, g.font_size));
            }
        }
        for (font, id, weight, x, y, fs) in placed {
            let p = self.glyph(font, id, weight);
            let k = f64::from(fs) / K;
            out.path.extend(p.map(Tf([k, 0.0, 0.0, k, f64::from(x) / K, f64::from(y) / K])));
        }
        out
    }

    /// One glyph on a one-unit em, y down.
    fn glyph(&mut self, font: fontdb::ID, id: u16, weight: u16) -> Arc<Path> {
        if let Some(p) = self.glyphs.get(&(font, id, weight)) {
            return p.clone();
        }
        let p = self
            .fs
            .db()
            .with_face_data(font, |data, index| {
                let mut f = ttf_parser::Face::parse(data, index).ok()?;
                if f.is_variable() {
                    f.set_variation(ttf_parser::Tag::from_bytes(b"wght"), f32::from(weight));
                }
                let mut pen = Pen { k: 1.0 / f32::from(f.units_per_em()), out: vec![] };
                f.outline_glyph(ttf_parser::GlyphId(id), &mut pen);
                Some(Path(pen.out))
            })
            .flatten()
            .unwrap_or_default();
        let p = Arc::new(p);
        self.glyphs.insert((font, id, weight), p.clone());
        p
    }
}

struct Pen {
    k: f32,
    out: Vec<Seg>,
}
impl ttf_parser::OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.out.push(Seg::M(x * self.k, -y * self.k));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.out.push(Seg::L(x * self.k, -y * self.k));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.out.push(Seg::Q(a * self.k, -b * self.k, x * self.k, -y * self.k));
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.out.push(Seg::C(a * self.k, -b * self.k, c * self.k, -d * self.k, x * self.k, -y * self.k));
    }
    fn close(&mut self) {
        self.out.push(Seg::Z);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn st(fit: Fit) -> Style2<'static> {
        Style2 { font: "Barlow", weight: 400, italic: false, size: 72.0, align: Align::Left, valign: VAlign::Top, leading: 1.0, tracking: 0.0, fit }
    }
    #[test]
    fn letters_have_their_true_height() {
        let f = Fonts::default();
        // Barlow's capital height is 700 of 1000 units; 72 pt is 25.4 mm.
        let b = f.lay("H", &st(Fit::Line), 100.0, 100.0).path.bounds().unwrap();
        assert!((b[3] - b[1] - 17.78).abs() < 0.02, "{b:?}");
    }
    #[test]
    fn shrinks_until_it_fits_and_says_when_it_cannot() {
        let f = Fonts::default();
        let long = "Strawberry and elderflower preserve with Madagascan vanilla";
        let l = f.lay(long, &st(Fit::Shrink), 50.0, 12.0);
        assert!(!l.too_big && l.size < 20.0 && l.size > 6.0 && l.lines >= 2, "{} {}", l.size, l.lines);
        assert!(f.lay(long, &st(Fit::Wrap), 50.0, 12.0).too_big);
        assert_eq!(f.lay(long, &st(Fit::Line), 50.0, 12.0).lines, 1);
        assert!(f.lay("x", &Style2 { font: "No Such Font", ..st(Fit::Wrap) }, 50.0, 40.0).no_font);
    }
    #[test]
    fn bold_marks() {
        assert_eq!(spans("a **milk** b"), [("a ", false), ("milk", true), (" b", false)]);
        assert_eq!(spans("**a"), [("a", false)]);
        assert_eq!(spans("**a** **b"), [("a", true), (" ", false), ("b", false)]);
        let f = Fonts::default();
        let w = |t| f.lay(t, &st(Fit::Line), 1000.0, 100.0).w;
        assert!(w("**milk**") > w("milk") * 1.02);
    }
}
