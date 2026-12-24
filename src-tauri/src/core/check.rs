// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Reads barcodes back with a decoder that shares no code with the encoder.
use super::model::{Level, Issue, Symbology};
use super::raster::{Raster, render};
use super::scene::{BarInfo, Scene};
use rxing::{BarcodeFormat, DecodeHints};
use serde::Serialize;
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scan {
    pub object: String,
    pub ok: bool,
    pub wanted: String,
    pub got: Option<String>,
}

fn formats(k: Symbology) -> HashSet<BarcodeFormat> {
    use BarcodeFormat as F;
    HashSet::from(match k {
        Symbology::Code128 | Symbology::Gs1128 => [F::CODE_128],
        Symbology::Ean13 => [F::EAN_13],
        Symbology::Ean8 => [F::EAN_8],
        Symbology::Upca => [F::UPC_A],
        Symbology::Upce => [F::UPC_E],
        Symbology::Itf | Symbology::Itf14 => [F::ITF],
        Symbology::Code39 => [F::CODE_39],
        Symbology::Qr => [F::QR_CODE],
        Symbology::Datamatrix | Symbology::Gs1datamatrix => [F::DATA_MATRIX],
    })
}

/// Read every barcode on a finished label, as printed.
pub fn scan(s: &Scene) -> Result<Vec<Scan>, String> {
    if s.items.iter().all(|i| i.bar.is_none()) {
        return Ok(vec![]);
    }
    let r = render(s, 0, &|_| true)?;
    Ok(s.items
        .iter()
        .filter_map(|i| i.bar.as_ref().map(|b| (i, b)))
        .map(|(i, b)| {
            let got = read(&r, b, s.dev.mono);
            let wanted = b.reads.clone();
            Scan { object: i.id.clone(), ok: got.as_deref().is_some_and(|g| same(g, &wanted, b.kind)), wanted: wanted.replace('\u{1d}', "·"), got: got.map(|g| g.replace('\u{1d}', "·")) }
        })
        .collect())
}

fn same(got: &str, want: &str, k: Symbology) -> bool {
    let g = got.trim_start_matches("]C1").trim_start_matches("]d2").trim_start_matches('\u{1d}');
    g == want || (k == Symbology::Upca && g.strip_prefix('0') == Some(want))
}

fn read(r: &Raster, b: &BarInfo, mono: bool) -> Option<String> {
    let m = b.module_dots as i32;
    // Three pixels a module at least, as the decoder was made for camera pictures.
    decode(&patch(r, b, mono, (3 / m.max(1)).max(1) + i32::from(m == 2)), b)
}

/// A barcode cut out of a label with its clear space, upright, as a red scanner light sees it.
#[derive(Clone)]
pub struct Patch {
    pub w: usize,
    pub h: usize,
    pub luma: Vec<u8>,
    /// Pixels to one printer dot, and to one module.
    pub dot: usize,
    pub module: usize,
    /// Empty border that is not part of the label.
    pub pad: usize,
}

pub fn patch(r: &Raster, b: &BarInfo, mono: bool, k: i32) -> Patch {
    let q = &b.dots;
    let m = b.module_dots as i32;
    // The quiet zone is taken from the label itself, so ink in it spoils the reading as it would for real.
    let (ql, qr) = (b.code.quiet.0 as i32 * m, b.code.quiet.1 as i32 * m);
    let square = b.kind.square();
    let (l, t, rt, bt) = if square { (ql, ql, ql, ql) } else { match b.turns { 0 => (ql, 0, qr, 0), 1 => (0, ql, 0, qr), 2 => (qr, 0, ql, 0), _ => (0, qr, 0, ql) } };
    let (x0, y0, w, h) = (q[0] - l, q[1] - t, q[2] + l + rt, q[3] + t + bt);
    let pad = 4 * m * k;
    let (ow, oh) = (w * k + 2 * pad, h * k + 2 * pad);
    let odd = b.turns % 2 == 1;
    let (fw, fh) = if odd { (oh, ow) } else { (ow, oh) };
    let mut luma = vec![255u8; (fw * fh) as usize];
    for y in 0..h * k {
        for x in 0..w * k {
            let (sx, sy) = (x0 + x / k, y0 + y / k);
            if sx < 0 || sy < 0 || sx >= r.w as i32 || sy >= r.h as i32 {
                continue;
            }
            let i = (sy as usize * r.w as usize + sx as usize) * 3;
            // Red channel: what a laser or red LED scanner sees.
            let red = r.rgb[i];
            let grey = if mono { if (u32::from(red) + u32::from(r.rgb[i + 1]) + u32::from(r.rgb[i + 2])) / 3 < 128 { 0 } else { 255 } } else { red };
            let (px, py) = (x + pad, y + pad);
            let j = if odd { py + (fh - 1 - px) * fw } else { px + py * fw };
            luma[j as usize] = grey;
        }
    }
    Patch { w: fw as usize, h: fh as usize, luma, dot: k as usize, module: (m * k) as usize, pad: pad as usize }
}

fn decode(p: &Patch, b: &BarInfo) -> Option<String> {
    let mut hints = DecodeHints { TryHarder: Some(true), PossibleFormats: Some(formats(b.kind)), AllowedLengths: Some(vec![b.reads.chars().count() as u32]), AssumeGs1: Some(matches!(b.kind, Symbology::Gs1128)), ..Default::default() };
    rxing::helpers::detect_in_luma_with_hints(p.luma.clone(), p.w as u32, p.h as u32, None, &mut hints).ok().map(|r| r.getText().to_owned())
}
/// Does this picture still give the right number?
pub fn reads(p: &Patch, b: &BarInfo) -> bool {
    decode(p, b).is_some_and(|g| same(&g, &b.reads, b.kind))
}

/// A barcode found in a photo.
pub struct Read {
    pub kind: String,
    pub text: String,
    /// Left, top, right, bottom of the spots the reader went by. Flat for bars, which are read along one line.
    pub at: [f32; 4],
    /// Short codes with little to check them by can turn up in plain letters. False if this looks like one of those.
    pub sure: bool,
}
impl Read {
    fn from(r: &rxing::RXingResult) -> Read {
        let mut at = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in r.getPoints() {
            at = [at[0].min(p.x), at[1].min(p.y), at[2].max(p.x), at[3].max(p.y)];
        }
        Read { kind: format!("{}", r.getBarcodeFormat()), text: r.getText().to_owned(), at, sure: true }
    }
    /// Readers sometimes see a short code in the middle of a long one's bars. It is not on the label.
    pub fn ghost_of(&self, real: &Read) -> bool {
        let (a, b) = (self.at, real.at);
        let long = (b[2] - b[0]).max(b[3] - b[1]);
        // Bars are rarely taller than two thirds of their length.
        let (x, y) = ((long * 0.7 - (b[2] - b[0])).max(0.0) + long * 0.05, (long * 0.7 - (b[3] - b[1])).max(0.0) + long * 0.05);
        self.text.len() < real.text.len() && a[0] >= b[0] - x && a[2] <= b[2] + x && a[1] >= b[1] - y && a[3] <= b[3] + y
    }
}

/// Bars go on above and below the line they were read on. Letters do not.
fn has_bars(luma: &[u8], w: usize, h: usize, at: [f32; 4]) -> bool {
    let flat = at[2] - at[0] >= at[3] - at[1];
    let (from, to, line) = if flat { (at[0], at[2], (at[1] + at[3]) / 2.0) } else { (at[1], at[3], (at[0] + at[2]) / 2.0) };
    let (from, to, line) = (from.max(0.0) as i64, to.max(0.0) as i64, line as i64);
    let get = |along: i64, across: i64| {
        let (x, y) = if flat { (along, across) } else { (across, along) };
        (x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h).then(|| f64::from(luma[y as usize * w + x as usize]))
    };
    let far = ((to - from) / 20).max(4);
    let alike = |other: i64| {
        // A tilted photo shifts the bars a little from line to line.
        (-far..=far)
            .step_by(2)
            .map(|shift| {
                let v: Vec<(f64, f64)> = (from..to).filter_map(|i| Some((get(i, line)?, get(i + shift, other)?))).collect();
                let n = v.len().max(1) as f64;
                let (a, b) = (v.iter().map(|p| p.0).sum::<f64>() / n, v.iter().map(|p| p.1).sum::<f64>() / n);
                let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
                for (x, y) in &v {
                    ab += (x - a) * (y - b);
                    aa += (x - a).powi(2);
                    bb += (y - b).powi(2);
                }
                if aa * bb > 0.0 { ab / (aa * bb).sqrt() } else { 0.0 }
            })
            .fold(0.0, f64::max)
    };
    alike(line - far) > 0.8 || alike(line + far) > 0.8
}

/// Every barcode in a photo or scan.
pub fn read_photo(luma: Vec<u8>, w: u32, h: u32) -> Vec<Read> {
    let mut hints = DecodeHints { TryHarder: Some(true), AlsoInverted: Some(true), ..Default::default() };
    let many = rxing::helpers::detect_multiple_in_luma_with_hints(luma.clone(), w, h, &mut hints).unwrap_or_default();
    let mut out: Vec<Read> = many.iter().map(Read::from).collect();
    if out.is_empty()
        && let Ok(r) = rxing::helpers::detect_in_luma_with_hints(luma.clone(), w, h, None, &mut hints)
    {
        out.push(Read::from(&r));
    }
    use rxing::BarcodeFormat as F;
    let short = [F::EAN_8, F::UPC_E, F::ITF, F::CODABAR, F::CODE_39, F::CODE_93].map(|f| f.to_string());
    for r in out.iter_mut().filter(|r| short.contains(&r.kind)) {
        r.sure = has_bars(&luma, w as usize, h as usize, r.at);
    }
    out.sort_by(|a, b| (&a.kind, &a.text).cmp(&(&b.kind, &b.text)));
    out.dedup_by(|a, b| a.kind == b.kind && a.text == b.text);
    out
}

pub fn failures(scans: &[Scan]) -> Vec<Issue> {
    scans
        .iter()
        .filter(|s| !s.ok)
        .map(|s| {
            let what = match &s.got {
                Some(g) => format!("The barcode reads “{g}” instead of “{}”.", s.wanted),
                None => format!("The test reader could not read the barcode “{}”.", s.wanted),
            };
            Issue::new(Level::Stop, Some(&s.object), "scan", what, "Make it larger, keep other things away from it, and use dark bars on white.")
        })
        .collect()
}
