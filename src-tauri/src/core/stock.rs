// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Common label sizes, and where each label sits on its sheet.
use super::model::{Mark, Media, Outline, OutlineKind, Stock};
use serde::Serialize;

const IN: f64 = 25.4;

#[derive(Debug, Clone, Serialize)]
pub struct Shelf {
    pub vendor: &'static str,
    pub items: Vec<Stock>,
}

#[allow(clippy::too_many_arguments)] // One line per product reads best as a table.
fn sheet(vendor: &str, code: &str, name: &str, w: f64, h: f64, cols: u32, rows: u32, page: (f64, f64), at: (f64, f64), pitch: (f64, f64), kind: OutlineKind, r: f64) -> Stock {
    Stock {
        id: format!("{}-{}", vendor.to_lowercase(), code.to_lowercase()),
        vendor: vendor.into(),
        code: code.into(),
        name: name.into(),
        w,
        h,
        shape: Outline { kind, r, hole: 0.0 },
        media: Media::Sheet { page_w: page.0, page_h: page.1, left: at.0, top: at.1, pitch_x: pitch.0, pitch_y: pitch.1, cols, rows, cut: false },
    }
}

const A4: (f64, f64) = (210.0, 297.0);
const LETTER: (f64, f64) = (8.5 * IN, 11.0 * IN);

/// A4 sheets are centred, with the makers' usual 2.5 mm between columns and none between rows.
fn a4(code: &str, name: &str, w: f64, h: f64, cols: u32, rows: u32) -> Stock {
    let px = w + if cols > 1 { 2.54 } else { 0.0 };
    let left = (A4.0 - px * f64::from(cols - 1) - w) / 2.0;
    let top = (A4.1 - h * f64::from(rows)) / 2.0;
    sheet("Avery", code, name, w, h, cols, rows, A4, (left, top), (px, h), OutlineKind::Rect, 2.5)
}
#[allow(clippy::too_many_arguments)]
fn us(code: &str, name: &str, w: f64, h: f64, cols: u32, rows: u32, left: f64, top: f64, px: f64, py: f64, kind: OutlineKind) -> Stock {
    sheet("Avery", code, name, w * IN, h * IN, cols, rows, LETTER, (left * IN, top * IN), (px * IN, py * IN), kind, if kind == OutlineKind::Rect { 1.6 } else { 0.0 })
}
#[allow(clippy::too_many_arguments)]
fn roll(vendor: &str, code: &str, name: &str, w: f64, h: f64, mark: Mark, kind: OutlineKind, r: f64) -> Stock {
    Stock {
        id: format!("{}-{}", vendor.to_lowercase(), code.to_lowercase().replace([' ', '×', '.'], "-")),
        vendor: vendor.into(),
        code: code.into(),
        name: name.into(),
        w,
        h,
        shape: Outline { kind, r, hole: 0.0 },
        media: Media::Roll { gap: if mark == Mark::Continuous { 0.0 } else { 3.0 }, across: 1, across_gap: 0.0, mark },
    }
}

pub fn shelves() -> Vec<Shelf> {
    use Mark::{Continuous, Gap};
    use OutlineKind::{Oval, Rect};
    let z = |code: &str, name: &str, w: f64, h: f64| roll("Zebra", code, name, w * IN, h * IN, Gap, Rect, 1.5);
    let d = |code: &str, name: &str, w, h| roll("DYMO", code, name, w, h, Gap, Rect, 1.5);
    let b = |code: &str, name: &str, w, h| roll("Brother", code, name, w, h, Gap, Rect, 1.5);
    vec![
        Shelf {
            vendor: "Avery",
            items: vec![
                us("5160", "Address, 30 a sheet", 2.625, 1.0, 3, 10, 0.1875, 0.5, 2.75, 1.0, Rect),
                us("5161", "Address, 20 a sheet", 4.0, 1.0, 2, 10, 0.15625, 0.5, 4.1875, 1.0, Rect),
                us("5162", "Address, 14 a sheet", 4.0, 4.0 / 3.0, 2, 7, 0.15625, 5.0 / 6.0, 4.1875, 4.0 / 3.0, Rect),
                us("5163", "Shipping, 10 a sheet", 4.0, 2.0, 2, 5, 0.15625, 0.5, 4.1875, 2.0, Rect),
                us("5164", "Shipping, 6 a sheet", 4.0, 10.0 / 3.0, 2, 3, 0.15625, 0.5, 4.1875, 10.0 / 3.0, Rect),
                us("5167", "Return address, 80 a sheet", 1.75, 0.5, 4, 20, 0.28125, 0.5, 2.0625, 0.5, Rect),
                us("5195", "Return address, 60 a sheet", 1.75, 2.0 / 3.0, 4, 15, 0.28125, 0.5, 2.0625, 2.0 / 3.0, Rect),
                us("5168", "Large, 4 a sheet", 3.5, 5.0, 2, 2, 0.5, 0.5, 4.0, 5.0, Rect),
                us("22805", "Square, 24 a sheet", 1.5, 1.5, 4, 6, 0.625, 0.625, 1.9166667, 1.65, Rect),
                us("5294", "Round 2.5 in, 9 a sheet", 2.5, 2.5, 3, 3, 0.25, 0.75, 2.75, 3.5, Oval),
                a4("L7651", "Mini, 65 a sheet", 38.1, 21.2, 5, 13),
                a4("L7636", "Small, 48 a sheet", 45.7, 21.2, 4, 12),
                a4("L7654", "Small, 40 a sheet", 45.7, 25.4, 4, 10),
                a4("L7159", "Address, 24 a sheet", 63.5, 33.9, 3, 8),
                a4("L7160", "Address, 21 a sheet", 63.5, 38.1, 3, 7),
                a4("L7161", "Address, 18 a sheet", 63.5, 46.6, 3, 6),
                a4("L7164", "Address, 12 a sheet", 63.5, 72.0, 3, 4),
                a4("L7162", "Wide, 16 a sheet", 99.1, 33.9, 2, 8),
                a4("L7163", "Wide, 14 a sheet", 99.1, 38.1, 2, 7),
                a4("L7173", "Parcel, 10 a sheet", 99.1, 57.0, 2, 5),
                a4("L7165", "Parcel, 8 a sheet", 99.1, 67.7, 2, 4),
                a4("L7166", "Parcel, 6 a sheet", 99.1, 93.1, 2, 3),
                a4("L7169", "Parcel, 4 a sheet", 99.1, 139.0, 2, 2),
                a4("L7168", "Half page, 2 a sheet", 199.6, 143.5, 1, 2),
                a4("L7167", "Full page", 199.6, 289.1, 1, 1),
            ],
        },
        Shelf {
            vendor: "Zebra",
            items: vec![
                z("4×6", "Shipping, 4 × 6 in", 4.0, 6.0),
                z("4×4", "Pallet, 4 × 4 in", 4.0, 4.0),
                z("4×3", "Carton, 4 × 3 in", 4.0, 3.0),
                z("4×2", "Shelf, 4 × 2 in", 4.0, 2.0),
                z("3×2", "Product, 3 × 2 in", 3.0, 2.0),
                z("3×1", "Product, 3 × 1 in", 3.0, 1.0),
                z("2.25×1.25", "Price, 2¼ × 1¼ in", 2.25, 1.25),
                z("2×1", "Asset, 2 × 1 in", 2.0, 1.0),
                z("1.5×1", "Small, 1½ × 1 in", 1.5, 1.0),
            ],
        },
        Shelf {
            vendor: "DYMO",
            items: vec![
                d("99010", "Address, 89 × 28 mm", 89.0, 28.0),
                d("99012", "Large address, 89 × 36 mm", 89.0, 36.0),
                d("99014", "Shipping, 101 × 54 mm", 101.0, 54.0),
                d("11354", "Multi-purpose, 57 × 32 mm", 57.0, 32.0),
                d("11352", "Return address, 54 × 25 mm", 54.0, 25.0),
                d("11355", "Multi-purpose, 51 × 19 mm", 51.0, 19.0),
                d("30252", "Address, 3½ × 1⅛ in", 3.5 * IN, 1.125 * IN),
                d("30336", "Small, 2⅛ × 1 in", 2.125 * IN, IN),
                d("30334", "Medium, 2¼ × 1¼ in", 2.25 * IN, 1.25 * IN),
                d("4XL 104×159", "Extra large, 104 × 159 mm", 104.0, 159.0),
            ],
        },
        Shelf {
            vendor: "Brother",
            items: vec![
                b("DK-11201", "Address, 90 × 29 mm", 90.0, 29.0),
                b("DK-11208", "Large address, 90 × 38 mm", 90.0, 38.0),
                b("DK-11209", "Small address, 62 × 29 mm", 62.0, 29.0),
                b("DK-11202", "Shipping, 62 × 100 mm", 62.0, 100.0),
                b("DK-11204", "Multi-purpose, 54 × 17 mm", 54.0, 17.0),
                b("DK-11221", "Square, 23 × 23 mm", 23.0, 23.0),
                roll("Brother", "DK-11218", "Round, 24 mm", 24.0, 24.0, Gap, Oval, 0.0),
                b("DK-11241", "Large shipping, 102 × 152 mm", 102.0, 152.0),
                roll("Brother", "DK-22205", "Continuous, 62 mm wide", 62.0, 40.0, Continuous, Rect, 0.0),
                roll("Brother", "DK-22210", "Continuous, 29 mm wide", 29.0, 60.0, Continuous, Rect, 0.0),
            ],
        },
    ]
}

/// Labels on one page, or one step of a roll.
pub fn per_page(m: &Media) -> u32 {
    match m {
        Media::Sheet { cols, rows, .. } => (cols * rows).max(1),
        Media::Roll { across, .. } => (*across).max(1),
    }
}

/// Size of one page: a sheet, or the width of the roll by one label.
pub fn page(s: &Stock) -> (f64, f64) {
    match s.media {
        Media::Sheet { page_w, page_h, .. } => (page_w, page_h),
        Media::Roll { across, across_gap, .. } => {
            let n = f64::from(across.max(1));
            (s.w * n + across_gap * (n - 1.0), s.h)
        }
    }
}

/// Top left corner of a place on the page, counted along each row.
pub fn slot(s: &Stock, n: u32) -> (f64, f64) {
    match s.media {
        Media::Sheet { left, top, pitch_x, pitch_y, cols, .. } => {
            let c = cols.max(1);
            (left + pitch_x * f64::from(n % c), top + pitch_y * f64::from(n / c))
        }
        Media::Roll { across_gap, .. } => ((s.w + across_gap) * f64::from(n), 0.0),
    }
}

/// The same labels set out on ordinary paper, with lines to cut along.
pub fn on_paper(s: &Stock, page_w: f64, page_h: f64) -> Result<Stock, String> {
    const MARGIN: f64 = 8.0;
    const GAP: f64 = 4.0;
    let fit = |page: f64, size: f64| ((page - 2.0 * MARGIN + GAP) / (size + GAP) + 1e-6).floor().clamp(0.0, 40.0) as u32;
    let (cols, rows) = (fit(page_w, s.w), fit(page_h, s.h));
    if cols == 0 || rows == 0 {
        return Err(format!("A {:.0} × {:.0} mm label does not fit on {page_w:.0} × {page_h:.0} mm paper.", s.w, s.h));
    }
    let used = |n: u32, size: f64| f64::from(n) * (size + GAP) - GAP;
    let media = Media::Sheet { page_w, page_h, left: (page_w - used(cols, s.w)) / 2.0, top: (page_h - used(rows, s.h)) / 2.0, pitch_x: s.w + GAP, pitch_y: s.h + GAP, cols, rows, cut: true };
    let out = Stock { media, ..s.clone() };
    check(&out)?;
    Ok(out)
}

/// Is this stock something that can exist?
pub fn check(s: &Stock) -> Result<(), String> {
    let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && v >= lo && v <= hi;
    if !ok(s.w, 5.0, 500.0) || !ok(s.h, 5.0, 1000.0) {
        return Err("A label must be between 5 and 500 mm wide, and 5 and 1000 mm high.".into());
    }
    if !ok(s.shape.r, 0.0, 500.0) || !ok(s.shape.hole, 0.0, s.w.min(s.h) / 2.0) {
        return Err("The corner radius or hole does not fit this label.".into());
    }
    match s.media {
        Media::Sheet { page_w, page_h, left, top, pitch_x, pitch_y, cols, rows, .. } => {
            if !(1..=50).contains(&cols) || !(1..=100).contains(&rows) {
                return Err("A sheet needs 1 to 50 columns and 1 to 100 rows.".into());
            }
            if !ok(page_w, 20.0, 1500.0) || !ok(page_h, 20.0, 1500.0) || !ok(left, 0.0, page_w) || !ok(top, 0.0, page_h) {
                return Err("The sheet size or margins are not possible.".into());
            }
            if (cols > 1 && pitch_x < s.w - 0.01) || (rows > 1 && pitch_y < s.h - 0.01) {
                return Err("The labels overlap. The step from one label to the next must be at least the label size.".into());
            }
            let (x, y) = slot(s, cols * rows - 1);
            if x + s.w > page_w + 0.5 || y + s.h > page_h + 0.5 {
                return Err(format!("{cols} by {rows} labels do not fit on this sheet. They need {:.1} by {:.1} mm.", x + s.w, y + s.h));
            }
        }
        Media::Roll { gap, across, across_gap, .. } => {
            if !ok(gap, 0.0, 50.0) || !ok(across_gap, 0.0, 50.0) || !(1..=12).contains(&across) {
                return Err("A roll needs gaps under 50 mm and 1 to 12 labels across.".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_size_fits_its_sheet_and_ids_are_unique() {
        let mut ids = std::collections::HashSet::new();
        for s in shelves().into_iter().flat_map(|s| s.items) {
            check(&s).unwrap_or_else(|e| panic!("{}: {e}", s.id));
            assert!(ids.insert(s.id.clone()), "{}", s.id);
            let n = per_page(&s.media);
            if let Media::Sheet { page_w, left, .. } = s.media {
                // Makers centre their sheets left to right.
                let (x, _) = slot(&s, n - 1);
                assert!((page_w - x - s.w - left).abs() < 0.3, "{} is off centre", s.id);
            }
        }
        assert!(ids.len() > 50);
    }
    #[test]
    fn known_positions() {
        let all: Vec<Stock> = shelves().into_iter().flat_map(|s| s.items).collect();
        let find = |id: &str| all.iter().find(|s| s.id == id).unwrap();
        let (x, y) = slot(find("avery-5160"), 4);
        assert!((x - 74.6125).abs() < 1e-6 && (y - 38.1).abs() < 1e-6);
        let (x, y) = slot(find("avery-l7160"), 0);
        assert!((x - 7.21).abs() < 0.01 && (y - 15.15).abs() < 0.01);
        let mut bad = find("avery-l7160").clone();
        bad.h = 60.0;
        assert!(check(&bad).unwrap_err().contains("overlap"));
    }
}
