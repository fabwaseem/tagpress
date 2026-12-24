// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Zebra's printer language. Bars are drawn by the printer where that gives exactly the same bars,
//! everything else goes as a one-to-one picture.
use super::barcode::{Native, Pattern};
use super::model::{Mark, Media, Symbology};
use super::raster::{Mono, render};
use super::scene::{BarInfo, Op, Scene};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Thermal {
    /// Let the printer draw plain barcodes.
    pub native: bool,
    /// -15 to 15 for ZPL, 0 to 15 for TSPL. None leaves the printer's own setting.
    pub darkness: Option<i32>,
    /// Inches per second.
    pub speed: Option<u32>,
    pub after: After,
    /// Print upside down.
    pub flip: bool,
}
impl Default for Thermal {
    fn default() -> Self {
        Thermal { native: true, darkness: None, speed: None, after: After::Tear, flip: false }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum After {
    Tear,
    Peel,
    Cut,
}

/// Which items the printer may draw itself: plain bars that nothing else touches.
pub fn native_items(s: &Scene) -> Vec<usize> {
    let hit = |a: [f64; 4], b: [f64; 4]| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
    (0..s.items.len())
        .filter(|i| {
            let it = &s.items[*i];
            let Some(b) = it.bar.as_ref().filter(|b| b.simple && !matches!(b.code.native, Native::None)) else { return false };
            let d = b.dots;
            let on = d[0] >= 0 && d[1] >= 0 && f64::from(d[0] + d[2]) <= s.w * s.dev.dx && f64::from(d[1] + d[3]) <= s.h * s.dev.dy;
            on && it.ink.is_some_and(|ink| s.items.iter().enumerate().skip(i + 1).all(|(_, o)| o.ink.is_none_or(|k| !hit(ink, k))))
        })
        .collect()
}

/// Everything but the native bars, as one picture.
pub fn rest(s: &Scene, native: &[usize]) -> Result<Mono, String> {
    let mut t = s.clone();
    for i in native {
        // The printed number under the bars stays; only the bars go.
        t.items[*i].ops.retain(|o| !matches!(o, Op::Bars { .. }));
    }
    Ok(render(&t, 0, &|_| true)?.mono())
}

/// Smallest box around the ink, its left edge on a byte.
pub fn trim(m: &Mono) -> Option<(usize, usize, usize, usize)> {
    let rows = || m.bits.chunks(m.stride);
    let used = |r: &[u8]| r.iter().any(|b| *b != 0);
    let top = rows().position(used)?;
    let bottom = m.h as usize - rows().rev().position(used)?;
    let left = (0..m.stride).find(|c| rows().any(|r| r[*c] != 0))?;
    let right = (0..m.stride).rev().find(|c| rows().any(|r| r[*c] != 0))? + 1;
    Some((left, top, right, bottom))
}

/// Hex with Zebra's run lengths: `,` zeros to the end of the row, `!` ones, `:` same row again.
fn pack(m: &Mono, (l, t, r, b): (usize, usize, usize, usize)) -> String {
    let mut out = String::new();
    let mut last: Option<&[u8]> = None;
    for y in t..b {
        let row = &m.bits[y * m.stride + l..y * m.stride + r];
        if last == Some(row) {
            out.push(':');
            continue;
        }
        last = Some(row);
        let hex: Vec<u8> = row.iter().flat_map(|b| [b >> 4, b & 15]).collect();
        let end = hex.iter().rposition(|h| *h != 0).map_or(0, |i| i + 1);
        let mut i = 0;
        while i < end {
            let n = hex[i..end].iter().take_while(|h| **h == hex[i]).count();
            let mut left = n;
            while left > 0 {
                let step = left.min(419);
                if step >= 20 {
                    out.push((b'f' + (step / 20) as u8) as char);
                }
                if step % 20 > 0 && step > 1 {
                    out.push((b'F' + (step % 20) as u8) as char);
                }
                let _ = write!(out, "{:X}", hex[i]);
                left -= step;
            }
            i += n;
        }
        if end < hex.len() {
            out.push(',');
        }
    }
    out
}

fn field(s: &str) -> String {
    let mut o = String::from("^FH_^FD");
    for b in s.bytes() {
        if matches!(b, b'^' | b'~' | b'_') || !(32..127).contains(&b) {
            let _ = write!(o, "_{b:02X}");
        } else {
            o.push(b as char);
        }
    }
    o.push_str("^FS");
    o
}

/// Exact symbols for `^BC`, so the printer makes the same bars as the screen. Text that changes to
/// set C half way, or ends one character after a change, goes as a picture instead: the bars are the
/// same, and no reference renderer could confirm the command.
fn code128(v: &[u8]) -> Option<String> {
    let mut set = v.first()? - 103;
    let mut o = String::from([">9", ">:", ">;"][usize::from(set)]);
    if v.len() >= 3 && matches!(v[v.len() - 2], 100 | 101) {
        return None;
    }
    for x in &v[1..] {
        match (*x, set) {
            (102, _) => o.push_str(">8"),
            (99, 0 | 1) => return None,
            (100, 0 | 2) => {
                set = 1;
                o.push_str(">6");
            }
            (101, 1 | 2) => {
                set = 0;
                o.push_str(">7");
            }
            // Zebra spells sets A and C as pairs of digits, set B as the characters themselves.
            (n, 0 | 2) => {
                let _ = write!(o, "{n:02}");
            }
            (n, _) if n + 32 == b'>' => o.push_str(">0"),
            (n, _) if n + 32 < 127 => o.push((n + 32) as char),
            _ => return None,
        }
    }
    Some(o)
}

fn bar(b: &BarInfo) -> Option<String> {
    let turn = ["N", "R", "I", "B"][usize::from(b.turns)];
    let h = if b.turns.is_multiple_of(2) { b.dots[3] } else { b.dots[2] };
    let m = b.module_dots;
    let body = match (&b.code.native, b.kind) {
        (Native::C128(v), _) => format!("^BY{m}^BC{turn},{h},N,N,N,N{}", field(&code128(v)?)),
        (Native::Digits(d), Symbology::Ean13) => format!("^BY{m}^BE{turn},{h},N,N{}", field(&d[..12])),
        (Native::Digits(d), Symbology::Itf | Symbology::Itf14) => format!("^BY{m},3.0^B2{turn},{h},N,N,N{}", field(d)),
        (Native::Code39(d), _) => format!("^BY{m},3.0^B3{turn},N,{h},N,N{}", field(d)),
        _ => return None,
    };
    // Bearer bars are not part of the symbol.
    if let Pattern::Bars(_) = b.code.pattern { Some(format!("^FO{},{}{body}", b.dots[0], b.dots[1])) } else { None }
}

/// One printed step. `places` are labels side by side, each with its left edge in dots.
pub fn label(places: &[(i32, &Scene)], page_w: f64, media: &Media, t: &Thermal, copies: u32) -> Result<String, String> {
    let Some((_, first)) = places.first() else { return Err("There is nothing to print.".into()) };
    let (w, h) = ((page_w * first.dev.dx).round() as u32, (first.h * first.dev.dy).round() as u32);
    let mut o = String::from("^XA^CI28");
    if let Media::Roll { mark, .. } = media {
        o.push_str(match mark {
            Mark::Gap => "^MNY",
            Mark::Black => "^MNM",
            Mark::Continuous => "^MNN",
        });
    }
    let _ = write!(o, "^MM{}^PW{w}^LL{h}^LH0,0^LS0{}", match t.after { After::Tear => "T", After::Peel => "P", After::Cut => "C" }, if t.flip { "^POI" } else { "^PON" });
    if let Some(d) = t.darkness {
        let _ = write!(o, "^MD{}", d.clamp(-30, 30));
    }
    if let Some(s) = t.speed {
        let _ = write!(o, "^PR{}", s.clamp(1, 14));
    }
    o.push('\n');
    for (left, s) in places {
        let native: Vec<(usize, String)> = if t.native { native_items(s).into_iter().filter_map(|i| s.items[i].bar.as_ref().filter(|b| b.dots[0] + left >= 0).and_then(bar).map(|z| (i, z))).collect() } else { vec![] };
        let ids: Vec<usize> = native.iter().map(|n| n.0).collect();
        let m = rest(s, &ids)?;
        if let Some(b) = trim(&m) {
            let (bw, bh) = (b.2 - b.0, b.3 - b.1);
            let _ = writeln!(o, "^FO{},{}^GFA,{n},{n},{bw},{}^FS", (b.0 as i32 * 8 + left).max(0), b.1, pack(&m, b), n = bw * bh);
        }
        for (i, z) in native {
            let z = match (&s.items[i].bar, *left) {
                (Some(b), l) if l != 0 => z.replacen(&format!("^FO{},", b.dots[0]), &format!("^FO{},", b.dots[0] + l), 1),
                _ => z,
            };
            o.push_str(&z);
            o.push('\n');
        }
    }
    let _ = writeln!(o, "^PQ{},0,1,Y^XZ", copies.max(1));
    Ok(o)
}
