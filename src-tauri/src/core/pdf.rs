// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! PDF with true curves and exact sizes. Parts that repeat are stored once.
use super::path::{Path, Seg, Tf};
use super::scene::{Op, Rgb, Scene};
use image::RgbaImage;
use pdf_writer::types::{LineCapStyle, LineJoinStyle};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, TextStr};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Write;

const MM: f64 = 72.0 / 25.4;

pub struct Writer {
    pdf: Pdf,
    next: i32,
    pages: Vec<Ref>,
    forms: HashMap<[u8; 32], Ref>,
    images: HashMap<(String, u32, u32, bool), Ref>,
    title: String,
}

fn squeeze(b: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    // Writing to memory does not fail.
    let _ = e.write_all(b);
    e.finish().unwrap_or_default()
}

fn trace(c: &mut Content, p: &Path) {
    let (mut x, mut y) = (0.0f32, 0.0f32);
    for s in &p.0 {
        match *s {
            Seg::M(a, b) => {
                c.move_to(a, b);
                (x, y) = (a, b);
            }
            Seg::L(a, b) => {
                c.line_to(a, b);
                (x, y) = (a, b);
            }
            Seg::Q(a, b, d, e) => {
                let k = 2.0 / 3.0;
                c.cubic_to(x + (a - x) * k, y + (b - y) * k, d + (a - d) * k, e + (b - e) * k, d, e);
                (x, y) = (d, e);
            }
            Seg::C(a, b, d, e, f, g) => {
                c.cubic_to(a, b, d, e, f, g);
                (x, y) = (f, g);
            }
            Seg::Z => {
                c.close_path();
            }
        }
    }
}

fn ink(c: &mut Content, r: Rgb, stroke: bool) {
    let f = |v: u8| f32::from(v) / 255.0;
    // Black as pure black ink, so colour printers do not mix it.
    match (r.0 == r.1 && r.1 == r.2, stroke) {
        (true, false) => c.set_fill_gray(f(r.0)),
        (true, true) => c.set_stroke_gray(f(r.0)),
        (false, false) => c.set_fill_rgb(f(r.0), f(r.1), f(r.2)),
        (false, true) => c.set_stroke_rgb(f(r.0), f(r.1), f(r.2)),
    };
}

impl Writer {
    pub fn new(title: &str) -> Writer {
        Writer { pdf: Pdf::new(), next: 4, pages: vec![], forms: HashMap::new(), images: HashMap::new(), title: title.into() }
    }
    fn id(&mut self) -> Ref {
        self.next += 1;
        Ref::new(self.next - 1)
    }

    /// Add a page of labels. Sizes are millimetres from the top left; `bleed` lets ink run a little over each label.
    pub fn page(&mut self, w: f64, h: f64, labels: &[(f64, f64, &Scene)], bleed: f64) {
        let mut c = Content::new();
        c.transform([MM as f32, 0.0, 0.0, -MM as f32, 0.0, (h * MM) as f32]);
        let mut used: Vec<Ref> = vec![];
        for (x, y, s) in labels {
            c.save_state();
            c.transform([1.0, 0.0, 0.0, 1.0, *x as f32, *y as f32]);
            c.rect(-bleed as f32, -bleed as f32, (s.w + 2.0 * bleed) as f32, (s.h + 2.0 * bleed) as f32).clip_nonzero().end_path();
            for op in s.items.iter().flat_map(|i| &i.ops) {
                if let Some(id) = self.form(op, s) {
                    if !used.contains(&id) {
                        used.push(id);
                    }
                    c.x_object(Name(format!("X{}", id.get()).as_bytes()));
                }
            }
            c.restore_state();
        }
        let (page, body) = (self.id(), self.id());
        self.pdf.stream(body, &squeeze(c.finish().as_slice())).filter(Filter::FlateDecode);
        let mut p = self.pdf.page(page);
        p.media_box(Rect::new(0.0, 0.0, (w * MM) as f32, (h * MM) as f32)).parent(Ref::new(2)).contents(body);
        let mut res = p.resources();
        let mut xo = res.x_objects();
        for id in used {
            xo.pair(Name(format!("X{}", id.get()).as_bytes()), id);
        }
        xo.finish();
        res.finish();
        p.finish();
        self.pages.push(page);
    }

    fn form(&mut self, op: &Op, s: &Scene) -> Option<Ref> {
        let mut c = Content::new();
        let mut image = None;
        match op {
            Op::Fill { path, color } => {
                path.bounds()?;
                ink(&mut c, *color, false);
                trace(&mut c, path);
                c.fill_nonzero();
            }
            Op::Stroke { path, width, color, dash } => {
                ink(&mut c, *color, true);
                c.set_line_width(*width as f32);
                let curved = path.0.iter().any(|s| matches!(s, Seg::C(..) | Seg::Q(..)));
                let round = path.0.len() > 2 && dash.is_none();
                c.set_line_cap(if round { LineCapStyle::RoundCap } else { LineCapStyle::ButtCap });
                c.set_line_join(if round && curved { LineJoinStyle::RoundJoin } else { LineJoinStyle::MiterJoin });
                if let Some(d) = dash {
                    c.set_dash_pattern([*d as f32; 2], 0.0);
                }
                trace(&mut c, path);
                c.stroke();
            }
            Op::Bars { dots, color } => {
                ink(&mut c, *color, false);
                for r in dots {
                    c.rect((f64::from(r[0]) / s.dev.dx) as f32, (f64::from(r[1]) / s.dev.dy) as f32, (f64::from(r[2]) / s.dev.dx) as f32, (f64::from(r[3]) / s.dev.dy) as f32);
                }
                c.fill_nonzero();
            }
            Op::Picture { image: img, key, place, clip, turn, .. } => {
                let k = place.0[0].hypot(place.0[1]).max(place.0[2].hypot(place.0[3]));
                // 400 dots an inch is as fine as a picture gets on paper.
                let shrink = (400.0 / 25.4 * k).min(1.0);
                let size = |n: u32| ((f64::from(n) * shrink).round() as u32).max(1);
                let id = self.image(img, key, size(img.width()), size(img.height()), s.dev.mono);
                trace(&mut c, &Path::rect(clip[0], clip[1], clip[2], clip[3]).map(*turn));
                c.clip_nonzero().end_path();
                // A PDF picture fills the unit square with its first row on top.
                let t = Tf([1.0, 0.0, 0.0, -1.0, 0.0, 1.0]).then(Tf::scale(f64::from(img.width()), f64::from(img.height()))).then(*place).then(*turn);
                c.transform(t.0.map(|v| v as f32));
                c.x_object(Name(b"I"));
                image = Some(id);
            }
        }
        let body = c.finish();
        let mut hash = Sha256::new();
        hash.update(body.as_slice());
        hash.update(image.map_or(0, Ref::get).to_le_bytes());
        let hash: [u8; 32] = hash.finalize().into();
        if let Some(id) = self.forms.get(&hash) {
            return Some(*id);
        }
        let id = self.id();
        let data = squeeze(body.as_slice());
        let mut f = self.pdf.form_xobject(id, &data);
        f.filter(Filter::FlateDecode);
        f.bbox(Rect::new(-2000.0, -2000.0, 4000.0, 4000.0));
        if let Some(i) = image {
            f.resources().x_objects().pair(Name(b"I"), i);
        }
        f.finish();
        self.forms.insert(hash, id);
        Some(id)
    }

    fn image(&mut self, img: &RgbaImage, key: &str, w: u32, h: u32, grey: bool) -> Ref {
        let k = (key.to_owned(), w, h, grey);
        if let Some(id) = self.images.get(&k) {
            return *id;
        }
        let small;
        let src = if (w, h) == img.dimensions() {
            img
        } else {
            small = image::imageops::resize(img, w, h, image::imageops::FilterType::CatmullRom);
            &small
        };
        let (id, mask) = (self.id(), self.id());
        let see_through = src.pixels().any(|p| p.0[3] < 255);
        let body: Vec<u8> = if grey { src.pixels().map(|p| (Rgb(p.0[0], p.0[1], p.0[2]).light() * 255.0).round() as u8).collect() } else { src.pixels().flat_map(|p| [p.0[0], p.0[1], p.0[2]]).collect() };
        let data = squeeze(&body);
        let mut x = self.pdf.image_xobject(id, &data);
        x.filter(Filter::FlateDecode);
        x.width(w as i32).height(h as i32).bits_per_component(8);
        if grey { x.color_space().device_gray() } else { x.color_space().device_rgb() };
        if see_through {
            x.s_mask(mask);
        }
        x.finish();
        if see_through {
            let a = squeeze(&src.pixels().map(|p| p.0[3]).collect::<Vec<_>>());
            let mut m = self.pdf.image_xobject(mask, &a);
            m.filter(Filter::FlateDecode);
            m.width(w as i32).height(h as i32).bits_per_component(8);
            m.color_space().device_gray();
            m.finish();
        }
        self.images.insert(k, id);
        id
    }

    pub fn finish(mut self) -> Vec<u8> {
        let (cat, tree, info) = (Ref::new(1), Ref::new(2), Ref::new(3));
        // Ask viewers not to scale when printing, or labels miss their places.
        self.pdf.catalog(cat).pages(tree).viewer_preferences().pair(Name(b"PrintScaling"), Name(b"None"));
        self.pdf.pages(tree).count(self.pages.len() as i32).kids(self.pages.iter().copied());
        self.pdf.document_info(info).title(TextStr(&self.title)).producer(TextStr("Tagpress"));
        self.pdf.finish()
    }
}
