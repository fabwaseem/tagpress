// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Scenes to printer dots.
use super::model::Tone;
use super::path::{Path, Seg, Tf};
use super::scene::{Op, Rgb, Scene};
use image::RgbaImage;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use tiny_skia as sk;

/// Straight RGB on white, one pixel per printer dot.
#[derive(Debug, Clone, PartialEq)]
pub struct Raster {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
}

/// One bit per dot, set where ink goes. Rows are padded to whole bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct Mono {
    pub w: u32,
    pub h: u32,
    pub stride: usize,
    pub bits: Vec<u8>,
}

impl Raster {
    pub fn mono(&self) -> Mono {
        let stride = (self.w as usize).div_ceil(8);
        let mut bits = vec![0u8; stride * self.h as usize];
        for (i, p) in self.rgb.as_chunks::<3>().0.iter().enumerate() {
            if dark(p) {
                let (x, y) = (i % self.w as usize, i / self.w as usize);
                bits[y * stride + x / 8] |= 0x80 >> (x % 8);
            }
        }
        Mono { w: self.w, h: self.h, stride, bits }
    }
    pub fn png(&self, dpi: (f64, f64)) -> Result<Vec<u8>, String> {
        let mut out = vec![];
        image::ImageEncoder::write_image(image::codecs::png::PngEncoder::new(&mut out), &self.rgb, self.w, self.h, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
        // Say how large the picture is, right after the header block, so other programs place it at true size.
        let mut c = b"pHYs".to_vec();
        for d in [dpi.0, dpi.1] {
            c.extend(((d / 0.0254).round() as u32).to_be_bytes());
        }
        c.push(1);
        let mut crc = flate2::Crc::new();
        crc.update(&c);
        let mut block = 9u32.to_be_bytes().to_vec();
        block.extend(&c);
        block.extend(crc.sum().to_be_bytes());
        out.splice(33..33, block);
        Ok(out)
    }
}

fn dark(p: &[u8]) -> bool {
    (u32::from(p[0]) * 2126 + u32::from(p[1]) * 7152 + u32::from(p[2]) * 722) / 10000 < 128
}

pub fn skia(p: &Path, t: Tf) -> Option<sk::Path> {
    let mut b = sk::PathBuilder::with_capacity(p.0.len(), p.0.len() * 2);
    for s in &p.map(t).0 {
        match *s {
            Seg::M(x, y) => b.move_to(x, y),
            Seg::L(x, y) => b.line_to(x, y),
            Seg::Q(a, c, x, y) => b.quad_to(a, c, x, y),
            Seg::C(a, c, d, e, x, y) => b.cubic_to(a, c, d, e, x, y),
            Seg::Z => b.close(),
        }
    }
    b.finish()
}

fn paint(c: Rgb) -> sk::Paint<'static> {
    let mut p = sk::Paint::default();
    p.set_color_rgba8(c.0, c.1, c.2, 255);
    p
}

/// Largest side in dots. A4 at 1200 dpi fits.
const MOST: u32 = 16_000;

/// Draw a label. `bleed` is extra room on every side, in dots. `keep` picks which items to draw.
pub fn render(s: &Scene, bleed: u32, keep: &dyn Fn(usize) -> bool) -> Result<Raster, String> {
    let (w, h) = ((s.w * s.dev.dx).round().max(1.0) as u32 + 2 * bleed, (s.h * s.dev.dy).round().max(1.0) as u32 + 2 * bleed);
    let too_big = || "This label is too large to draw at this print sharpness.".to_owned();
    if w > MOST || h > MOST {
        return Err(too_big());
    }
    let mut px = sk::Pixmap::new(w, h).ok_or_else(too_big)?;
    px.fill(sk::Color::WHITE);
    let b = f64::from(bleed);
    let dots = Tf::scale(s.dev.dx, s.dev.dy).then(Tf::at(b, b));
    for (_, it) in s.items.iter().enumerate().filter(|(i, _)| keep(*i)) {
        for op in &it.ops {
            match op {
                Op::Fill { path, color } => {
                    if let Some(p) = skia(path, dots) {
                        px.fill_path(&p, &paint(*color), sk::FillRule::Winding, sk::Transform::identity(), None);
                    }
                }
                Op::Stroke { path, width, color, dash } => {
                    if let Some(p) = skia(path, dots) {
                        let k = (s.dev.dx + s.dev.dy) / 2.0;
                        let width = ((width * k) as f32).max(1.0);
                        let round = path.0.len() > 2 && dash.is_none();
                        let st = sk::Stroke {
                            width,
                            line_cap: if round { sk::LineCap::Round } else { sk::LineCap::Butt },
                            line_join: if round && !path.0.iter().all(|s| matches!(s, Seg::M(..) | Seg::L(..) | Seg::Z)) { sk::LineJoin::Round } else { sk::LineJoin::Miter },
                            dash: dash.and_then(|d| sk::StrokeDash::new(vec![(d * k) as f32; 2], 0.0)),
                            ..Default::default()
                        };
                        px.stroke_path(&p, &paint(*color), &st, sk::Transform::identity(), None);
                    }
                }
                Op::Bars { dots, color } => {
                    // Whole dots only: written straight into memory, with nothing in between.
                    let c = sk::ColorU8::from_rgba(color.0, color.1, color.2, 255).premultiply();
                    let all = px.pixels_mut();
                    for r in dots {
                        let clamp = |v: i32, n: u32| (v + bleed as i32).clamp(0, n as i32) as usize;
                        let (x0, x1, y0, y1) = (clamp(r[0], w), clamp(r[0] + r[2], w), clamp(r[1], h), clamp(r[1] + r[3], h));
                        for y in y0..y1 {
                            all[y * w as usize + x0..y * w as usize + x1].fill(c);
                        }
                    }
                }
                Op::Picture { image, key, place, clip, turn, tone, threshold } => {
                    let t = place.then(*turn).then(dots);
                    let edge = Path::rect(clip[0], clip[1], clip[2], clip[3]).map(*turn);
                    picture(&mut px, image, key, t, &edge.map(dots), s.dev.mono.then_some((*tone, *threshold)));
                }
            }
        }
    }
    Ok(Raster { w, h, rgb: px.data().as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect() })
}

type Sized = HashMap<(String, u32, u32), Arc<sk::Pixmap>>;

/// The picture at about the size it prints, remembered between labels.
fn sized(img: &RgbaImage, key: &str, w: u32, h: u32) -> Option<Arc<sk::Pixmap>> {
    static KEPT: Mutex<Option<Sized>> = Mutex::new(None);
    let mut g = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let m = g.get_or_insert_default();
    let id = (key.to_owned(), w, h);
    if let Some(p) = m.get(&id) {
        return Some(p.clone());
    }
    let small;
    let src = if w < img.width() || h < img.height() {
        small = image::imageops::resize(img, w, h, image::imageops::FilterType::CatmullRom);
        &small
    } else {
        img
    };
    let mut p = sk::Pixmap::new(src.width(), src.height())?;
    for (o, i) in p.pixels_mut().iter_mut().zip(src.pixels()) {
        *o = sk::ColorU8::from_rgba(i.0[0], i.0[1], i.0[2], i.0[3]).premultiply();
    }
    if m.len() >= 12 {
        m.clear();
    }
    let p = Arc::new(p);
    m.insert(id, p.clone());
    Some(p)
}

fn picture(px: &mut sk::Pixmap, img: &RgbaImage, key: &str, t: Tf, edge: &Path, mono: Option<(Tone, u8)>) {
    let kx = t.0[0].hypot(t.0[1]);
    let ky = t.0[2].hypot(t.0[3]);
    let (iw, ih) = (f64::from(img.width()), f64::from(img.height()));
    let want = |n: f64, k: f64| ((n * k).round().max(1.0) as u32).min(MOST);
    let Some(p) = sized(img, key, want(iw, kx), want(ih, ky)) else { return };
    let t = Tf::scale(iw / f64::from(p.width()), ih / f64::from(p.height())).then(t);
    let m = t.0.map(|v| v as f32);
    let sk_t = sk::Transform::from_row(m[0], m[1], m[2], m[3], m[4], m[5]);
    let (Some(mut mask), Some(clip)) = (sk::Mask::new(px.width(), px.height()), skia(edge, Tf::ID)) else { return };
    mask.fill_path(&clip, sk::FillRule::Winding, false, sk::Transform::identity());
    let how = sk::PixmapPaint { quality: sk::FilterQuality::Bilinear, ..Default::default() };
    let Some((tone, threshold)) = mono else {
        px.draw_pixmap(0, 0, (*p).as_ref(), &how, sk_t, Some(&mask));
        return;
    };
    let Some(mut layer) = sk::Pixmap::new(px.width(), px.height()) else { return };
    layer.draw_pixmap(0, 0, (*p).as_ref(), &how, sk_t, Some(&mask));
    let Some(b) = edge.bounds() else { return };
    let (w, h) = (px.width() as usize, px.height() as usize);
    let (x0, x1) = (b[0].floor().max(0.0) as usize, (b[2].ceil().max(0.0) as usize).min(w));
    let (y0, y1) = (b[1].floor().max(0.0) as usize, (b[3].ceil().max(0.0) as usize).min(h));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let n = x1 - x0;
    let (mut now, mut next) = (vec![0f32; n + 2], vec![0f32; n + 2]);
    let black = sk::ColorU8::from_rgba(0, 0, 0, 255).premultiply();
    for y in y0..y1 {
        for x in x0..x1 {
            let c = layer.pixels()[y * w + x];
            let a = f32::from(c.alpha());
            if a == 0.0 {
                now[x - x0 + 1] = 0.0;
                continue;
            }
            // Already multiplied by alpha, so adding the rest as white lays it on paper.
            let grey = 0.2126 * f32::from(c.red()) + 0.7152 * f32::from(c.green()) + 0.0722 * f32::from(c.blue()) + 255.0 - a;
            let ink = match tone {
                Tone::Solid => grey < f32::from(threshold),
                Tone::Dots => {
                    // Floyd and Steinberg.
                    let v = grey + now[x - x0 + 1];
                    let ink = v < 128.0;
                    let e = v - if ink { 0.0 } else { 255.0 };
                    let i = x - x0 + 1;
                    if i < n + 1 {
                        now[i + 1] += e * 7.0 / 16.0;
                        next[i + 1] += e / 16.0;
                    }
                    next[i - 1] += e * 3.0 / 16.0;
                    next[i] += e * 5.0 / 16.0;
                    ink
                }
            };
            if ink {
                px.pixels_mut()[y * w + x] = black;
            }
        }
        std::mem::swap(&mut now, &mut next);
        next.fill(0.0);
    }
}
