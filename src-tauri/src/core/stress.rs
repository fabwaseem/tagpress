// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Damages a finished barcode the way printing, handling and packing do, and tries to read it after each step.
//! This is a practical test with one software reader. It is not an ISO 15416 or 15415 grade.
use super::check::{self, Patch};
use super::raster::render;
use super::scene::Scene;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Harm {
    /// Too much heat or ink: bars grow.
    Spread,
    /// Too little: bars shrink and go grey.
    Faint,
    /// A burnt dot in a thermal print head, or a blocked nozzle.
    DeadDot,
    /// Rubbed in transport.
    Scratch,
    /// A cheap scanner, or a phone held too close.
    Blur,
    /// Stuck on a jar or bottle.
    Curve,
    /// Low light and a dirty window.
    Dirt,
}
impl Harm {
    pub const ALL: [Harm; 7] = [Harm::Spread, Harm::Faint, Harm::DeadDot, Harm::Scratch, Harm::Blur, Harm::Curve, Harm::Dirt];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Grade {
    /// Fails after light damage.
    Weak,
    /// Survives light damage only.
    Fair,
    /// Survives everyday damage of every kind.
    Strong,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trial {
    pub harm: Harm,
    /// Damage survived: 0 none, 1 light, 2 everyday, 3 heavy.
    pub survived: u8,
    /// What the damage is, in plain numbers, at the level shown.
    pub note: String,
    #[serde(skip)]
    pub picture: Patch,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Strength {
    pub object: String,
    pub kind: &'static str,
    pub reads: String,
    pub grade: Grade,
    pub passed: usize,
    pub total: usize,
    pub module: f64,
    /// Difference between bars and gaps under red light, 0 to 100.
    pub contrast: u32,
    pub trials: Vec<Trial>,
}
impl std::fmt::Debug for Patch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}", self.w, self.h)
    }
}

pub fn test(s: &Scene) -> Result<Vec<Strength>, String> {
    if s.items.iter().all(|i| i.bar.is_none()) {
        return Ok(vec![]);
    }
    let r = render(s, 0, &|_| true)?;
    let mut out = vec![];
    for (it, b) in s.items.iter().filter_map(|i| i.bar.as_ref().map(|b| (i, b))) {
        // Enough pixels to a module for damage finer than a dot.
        let mut p = check::patch(&r, b, s.dev.mono, (8 / b.module_dots.max(1) as i32).max(1));
        if !b.kind.square() {
            crop(&mut p);
        }
        let inside = |p: &Patch| (p.pad..p.h - p.pad).flat_map(|y| p.luma[y * p.w + p.pad..(y + 1) * p.w - p.pad].to_vec()).collect::<Vec<u8>>();
        let v = inside(&p);
        let contrast = u32::from(v.iter().max().copied().unwrap_or(0) - v.iter().min().copied().unwrap_or(0)) * 100 / 255;
        let mm = b.module / p.module as f64;
        let mut trials = vec![];
        for harm in Harm::ALL {
            let mut survived = 0;
            let mut last = hurt(&p, harm, 1, mm);
            for level in 1..=3 {
                last = hurt(&p, harm, level, mm);
                if !check::reads(&last.0, b) && !check::reads(&spot(&last.0, &b.kind), b) {
                    break;
                }
                survived = level;
            }
            trials.push(Trial { harm, survived, note: last.1, picture: last.0 });
        }
        let passed = trials.iter().map(|t| usize::from(t.survived)).sum();
        let least = trials.iter().map(|t| t.survived).min().unwrap_or(0);
        let grade = match least {
            0 => Grade::Weak,
            1 => Grade::Fair,
            _ => Grade::Strong,
        };
        out.push(Strength { object: it.id.clone(), kind: b.kind.name(), reads: b.reads.replace('\u{1d}', "·"), grade, passed, total: trials.len() * 3, module: b.module, contrast, trials });
    }
    Ok(out)
}

/// A scanner does not see edges as sharp as a file has them: its spot of light covers about a third of a thin bar,
/// so a hair of missing ink inside a bar disappears.
fn spot(p: &Patch, kind: &super::model::Symbology) -> Patch {
    blur(p, p.module as f64 * if kind.square() { 0.2 } else { 0.35 })
}

/// Bars look the same all the way up, so a band of them is enough to test.
fn crop(p: &mut Patch) {
    let most = p.module * 30 + 2 * p.pad;
    if p.h > most {
        let from = (p.h - most) / 2;
        // Keep the empty border above and below.
        let body = p.luma[(from + p.pad) * p.w..(from + most - p.pad) * p.w].to_vec();
        let edge = vec![255u8; p.pad * p.w];
        p.luma = [edge.clone(), body, edge].concat();
        p.h = most;
    }
}

fn hurt(p: &Patch, harm: Harm, level: u8, mm: f64) -> (Patch, String) {
    let l = usize::from(level - 1);
    // Damage does not care how large the code is, so it is measured in millimetres.
    let px = |v: f64| v / mm;
    match harm {
        Harm::Spread => {
            let g = [0.04, 0.08, 0.13][l];
            (grow(p, px(g), true), format!("{g:.2} mm"))
        }
        Harm::Faint => {
            let g = [0.03, 0.06, 0.1][l];
            let mut q = grow(p, px(g), false);
            let k = [0.7, 0.5, 0.35][l];
            for v in &mut q.luma {
                *v = 255 - (f64::from(255 - *v) * k) as u8;
            }
            (q, format!("{:.0}% ink", k * 100.0))
        }
        Harm::DeadDot => {
            // White lines one dot wide along the way the paper moves, at the worst place: through bars.
            let mut q = p.clone();
            let n = [1, 2, 4][l];
            let y = p.h / 2;
            let mut hit = 0;
            for i in 0..n {
                let want = p.pad + (p.w - 2 * p.pad) * (2 * i + 1) / (2 * n);
                let Some(x) = (want..p.w - p.pad).find(|x| q.luma[y * p.w + x] < 128) else { continue };
                let x = p.pad + (x - p.pad) / p.dot * p.dot;
                for y in p.pad..p.h - p.pad {
                    q.luma[y * p.w + x..y * p.w + x + p.dot].fill(255);
                }
                hit += 1;
            }
            (q, format!("{hit} dot{}", if hit == 1 { "" } else { "s" }))
        }
        Harm::Scratch => {
            let mut q = p.clone();
            let wide = px([0.4, 0.8, 1.5][l]);
            let (w, h) = ((p.w - 2 * p.pad) as f64, (p.h - 2 * p.pad) as f64);
            for y in 0..p.h {
                // Leaning across the code from corner to corner.
                let mid = p.pad as f64 + w * (0.25 + 0.5 * (y as f64 - p.pad as f64) / h);
                for x in 0..p.w {
                    if (x as f64 - mid).abs() < wide / 2.0 {
                        q.luma[y * p.w + x] = 255;
                    }
                }
            }
            (q, format!("{:.1} mm", wide * mm))
        }
        Harm::Blur => {
            let s = [0.07, 0.12, 0.2][l];
            (blur(p, px(s)), format!("{s:.2} mm"))
        }
        Harm::Curve => {
            let d = [80.0, 55.0, 35.0][l];
            (wrap(p, d / 2.0 / mm), format!("{d:.0} mm jar"))
        }
        Harm::Dirt => {
            let mut q = blur(p, px(0.06));
            let k = [0.75, 0.5, 0.3][l];
            let mut seed = 0x9E37_79B9u32;
            let grain = (px(0.1) as usize).max(1);
            let cells = p.w / grain + 1;
            let mut row = vec![0i32; cells];
            for y in 0..p.h {
                if y % grain == 0 {
                    for c in &mut row {
                        seed ^= seed << 13;
                        seed ^= seed >> 17;
                        seed ^= seed << 5;
                        *c = (seed % 61) as i32 - 30;
                    }
                }
                for x in 0..p.w {
                    let v = &mut q.luma[y * p.w + x];
                    *v = (215.0 - (255.0 - f64::from(*v)) * k * 0.8 + f64::from(row[x / grain]) * (l as f64 + 1.0) / 3.0).clamp(0.0, 255.0) as u8;
                }
            }
            (q, format!("{:.0}% ink", k * 80.0))
        }
    }
}

/// Bars grow or shrink by this many pixels in all, on every side.
fn grow(p: &Patch, by: f64, dark: bool) -> Patch {
    let r = ((by / 2.0).round() as usize).max(1);
    let pick = |v: &mut dyn Iterator<Item = u8>| if dark { v.min() } else { v.max() }.unwrap_or(255);
    let mut a = p.luma.clone();
    for y in 0..p.h {
        for x in 0..p.w {
            let (f, t) = (x.saturating_sub(r), (x + r).min(p.w - 1));
            a[y * p.w + x] = pick(&mut p.luma[y * p.w + f..=y * p.w + t].iter().copied());
        }
    }
    let mut b = a.clone();
    for y in 0..p.h {
        let (f, t) = (y.saturating_sub(r), (y + r).min(p.h - 1));
        for x in 0..p.w {
            b[y * p.w + x] = pick(&mut (f..=t).map(|j| a[j * p.w + x]));
        }
    }
    Patch { luma: b, ..p.clone() }
}

fn blur(p: &Patch, sigma: f64) -> Patch {
    let r = (sigma * 2.5).ceil() as i64;
    let k: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f64 / (2.0 * sigma * sigma)).exp() as f32).collect();
    let sum: f32 = k.iter().sum();
    let run = |src: &[f32], dx: i64, dy: i64| -> Vec<f32> {
        let (w, h) = (p.w as i64, p.h as i64);
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| k.iter().zip(-r..=r).map(|(k, i)| k * src[((y + i * dy).clamp(0, h - 1) * w + (x + i * dx).clamp(0, w - 1)) as usize]).sum::<f32>() / sum).collect()
    };
    let a: Vec<f32> = p.luma.iter().map(|v| f32::from(*v)).collect();
    Patch { luma: run(&run(&a, 1, 0), 0, 1).into_iter().map(|v| v.round() as u8).collect(), ..p.clone() }
}

/// Seen from the front, a label on a round jar gets narrower towards its sides and then disappears.
fn wrap(p: &Patch, radius: f64) -> Patch {
    let mid = p.w as f64 / 2.0;
    let mut q = Patch { luma: vec![255; p.luma.len()], ..p.clone() };
    for x in 0..p.w {
        let s = (x as f64 + 0.5 - mid) / radius;
        // Past about 65 degrees light no longer comes back to the reader.
        if s.abs() > 0.9 {
            continue;
        }
        let from = mid + radius * s.asin();
        if from < 0.0 || from >= p.w as f64 {
            continue;
        }
        for y in 0..p.h {
            q.luma[y * p.w + x] = p.luma[y * p.w + from as usize];
        }
    }
    q
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::*;
    use crate::core::scene::{self, Device};
    use crate::core::{starters, text::Fonts};
    fn code(k: Symbology, data: &str, w: f64, h: f64, color: &str, dpi: u32) -> Vec<Strength> {
        let o = Obj { id: "b".into(), name: String::new(), x: 5.0, y: 5.0, w, h, rot: 0.0, locked: false, hidden: false, when: None, kind: Kind::Barcode { symbology: k, data: data.into(), human: Human::None, human_size: 8.0, font: "Barlow".into(), color: color.into(), ecc: Ecc::M, bearer: false } };
        let mut d = Design { objects: vec![o], dpi, ..starters::blank() };
        d.stock.w = w + 10.0;
        test(&scene::build(&d, &Record::new(), &Ctx::default(), Device::dpi(dpi, false), &Fonts::default(), &|_| None)).unwrap()
    }
    #[test]
    fn a_roomy_code_is_strong_and_a_cramped_one_is_not() {
        let good = &code(Symbology::Code128, "TAG-1042", 60.0, 20.0, "#000000", 300)[0];
        assert_eq!(good.grade, Grade::Strong, "{good:?}");
        assert!(good.contrast > 95);
        let bad = &code(Symbology::Code128, "TAG-1042-LONG-NUMBER-7781", 44.0, 12.0, "#000000", 203)[0];
        assert!(bad.grade < Grade::Strong && bad.passed < good.passed, "{bad:?}");
    }
    #[test]
    fn red_bars_vanish_under_red_light() {
        let r = &code(Symbology::Ean13, "4006381333931", 40.0, 25.0, "#ff2020", 300)[0];
        assert!(r.contrast < 5 && r.grade == Grade::Weak, "{r:?}");
        assert!(code(Symbology::Ean13, "4006381333931", 40.0, 25.0, "#103a7a", 300)[0].contrast > 85);
    }
    #[test]
    fn a_wide_code_cannot_go_round_a_small_jar() {
        let wide = &code(Symbology::Code128, "4006381333931", 70.0, 20.0, "#000000", 300)[0];
        let at = |s: &Strength, h: Harm| s.trials.iter().find(|t| t.harm == h).unwrap().survived;
        assert!(at(wide, Harm::Curve) < 3, "{wide:?}");
        let small = &code(Symbology::Qr, "https://example.com", 16.0, 16.0, "#000000", 300)[0];
        assert!(at(small, Harm::Curve) > at(wide, Harm::Curve), "{small:?}");
        assert!(at(small, Harm::Scratch) >= 2, "{small:?}");
    }
}
