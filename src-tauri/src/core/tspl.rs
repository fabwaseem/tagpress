// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! TSC's printer language, also spoken by many low-cost label printers.
use super::barcode::Native;
use super::model::{Mark, Media, Symbology};
use super::scene::{BarInfo, Scene};
use super::zpl::{After, Thermal, native_items, rest, trim};

fn code128(v: &[u8]) -> Option<String> {
    let mut set = v.first()? - 103;
    let mut o = format!("!{}", v[0]);
    for x in &v[1..] {
        match (*x, set) {
            (n @ (99..=101), s) if n != 101 - s => {
                set = 101 - n;
                o.push_str(&format!("!{n:03}"));
            }
            (102, _) => o.push_str("!102"),
            (n, 2) => o.push_str(&format!("{n:02}")),
            // These would end the text, or start a command.
            (n, _) if n + 32 == b'"' || n + 32 == b'!' || n + 32 == b'\\' => return None,
            (n, _) if n + 32 < 127 && !(set == 0 && n >= 64) => o.push((n + 32) as char),
            _ => return None,
        }
    }
    Some(o)
}

fn bar(b: &BarInfo, left: i32) -> Option<String> {
    let [x, y, w, h] = b.dots;
    // The turning point is the symbol's own top left corner, wherever that ends up.
    let (x, y, tall) = match b.turns {
        0 => (x, y, h),
        1 => (x + w, y, w),
        2 => (x + w, y + h, h),
        _ => (x, y + h, w),
    };
    let m = b.module_dots;
    let (name, data, wide) = match (&b.code.native, b.kind) {
        (Native::C128(v), _) => ("128M", code128(v)?, m),
        (Native::Digits(d), Symbology::Ean13) => ("EAN13", d[..12].to_owned(), m),
        (Native::Digits(d), Symbology::Ean8) => ("EAN8", d[..7].to_owned(), m),
        (Native::Digits(d), Symbology::Upca) => ("UPCA", d[..11].to_owned(), m),
        _ => return None,
    };
    Some(format!("BARCODE {},{y},\"{name}\",{tall},0,{},{m},{wide},\"{data}\"\r\n", x + left, u32::from(b.turns) * 90))
}

/// One printed step. The result holds raw picture bytes and must be sent as it is.
pub fn label(places: &[(i32, &Scene)], page_w: f64, media: &Media, t: &Thermal, copies: u32) -> Result<Vec<u8>, String> {
    let Some((_, first)) = places.first() else { return Err("There is nothing to print.".into()) };
    let mut o = format!("SIZE {page_w:.2} mm,{:.2} mm\r\n", first.h);
    if let Media::Roll { gap, mark, .. } = media {
        o.push_str(&match mark {
            Mark::Gap => format!("GAP {gap:.2} mm,0 mm\r\n"),
            Mark::Black => format!("BLINE {gap:.2} mm,0 mm\r\n"),
            Mark::Continuous => "GAP 0,0\r\n".into(),
        });
    }
    if let Some(d) = t.darkness {
        o.push_str(&format!("DENSITY {}\r\n", d.clamp(0, 15)));
    }
    if let Some(s) = t.speed {
        o.push_str(&format!("SPEED {}\r\n", s.clamp(1, 14)));
    }
    o.push_str(match t.after {
        After::Tear => "SET TEAR ON\r\n",
        After::Peel => "SET PEEL ON\r\n",
        After::Cut => "SET CUTTER 1\r\n",
    });
    o.push_str(&format!("DIRECTION {}\r\nREFERENCE 0,0\r\nCLS\r\n", if t.flip { 0 } else { 1 }));
    let mut out = o.into_bytes();
    for (left, s) in places {
        let native: Vec<(usize, String)> = if t.native { native_items(s).into_iter().filter_map(|i| s.items[i].bar.as_ref().and_then(|b| bar(b, *left)).map(|z| (i, z))).collect() } else { vec![] };
        let ids: Vec<usize> = native.iter().map(|n| n.0).collect();
        let m = rest(s, &ids)?;
        if let Some((l, tp, r, b)) = trim(&m) {
            out.extend(format!("BITMAP {},{tp},{},{},0,", (l as i32 * 8 + left).max(0), r - l, b - tp).bytes());
            for y in tp..b {
                // Here a zero bit is ink.
                out.extend(m.bits[y * m.stride + l..y * m.stride + r].iter().map(|v| !v));
            }
            out.extend(b"\r\n");
        }
        for (_, z) in native {
            out.extend(z.bytes());
        }
    }
    out.extend(format!("PRINT 1,{}\r\n", copies.max(1)).bytes());
    Ok(out)
}
