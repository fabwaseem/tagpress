// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The risky part: exact sizes, and barcodes that other programs can read.
//! Writes everything to `.fixtures/proof` for `tools/proof.mjs`, which reads it with zxing-cpp and Zebrash.
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use tagpress_lib::core::model::*;
use tagpress_lib::core::scene::{Device, Scene, build};
use tagpress_lib::core::text::Fonts;
use tagpress_lib::core::zpl::Thermal;
use tagpress_lib::core::{check, pdf, raster, stock, tspl, zpl};

fn none(_: &str) -> Option<Arc<image::RgbaImage>> {
    None
}
fn obj(id: &str, x: f64, y: f64, w: f64, h: f64, rot: f64, kind: Kind) -> Obj {
    Obj { id: id.into(), name: String::new(), x, y, w, h, rot, locked: false, hidden: false, when: None, kind }
}
fn code(symbology: Symbology, data: &str, human: Human) -> Kind {
    Kind::Barcode { symbology, data: data.into(), human, human_size: 8.0, font: "Barlow".into(), color: "#000000".into(), ecc: Ecc::M, bearer: false }
}
fn design(w: f64, h: f64, objects: Vec<Obj>) -> Design {
    let stock = Stock { id: "t".into(), vendor: "Test".into(), code: "t".into(), name: "t".into(), w, h, shape: Outline { kind: OutlineKind::Rect, r: 0.0, hole: 0.0 }, media: Media::Roll { gap: 3.0, across: 1, across_gap: 0.0, mark: Mark::Gap } };
    Design { id: "d".into(), name: "t".into(), stock, dpi: 203, mono: true, paper: "#ffffff".into(), objects, table: None, food: None }
}
fn scene(d: &Design, dpi: u32, f: &Fonts) -> Scene {
    build(d, &Record::new(), &Ctx::default(), Device::dpi(dpi, d.mono), f, &none)
}
fn dir() -> PathBuf {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.fixtures/proof");
    std::fs::create_dir_all(&p).unwrap();
    p
}

const DATA: &[(Symbology, &[&str])] = &[
    (Symbology::Code128, &["TAG-0042", "1234567890", "a1B2 c3>D4!", "12345", "https://x.eu/9"]),
    (Symbology::Gs1128, &["(01)09501101530003(17)271231(10)LOT7", "(10)AB-1(21)998877", "(00)106141411234567897"]),
    (Symbology::Ean13, &["400638133393", "9780201379624", "0012345678905"]),
    (Symbology::Ean8, &["7351353", "96385074"]),
    (Symbology::Upca, &["03600029145", "725272730706"]),
    (Symbology::Upce, &["123450", "01234531", "012000003455"]),
    (Symbology::Itf, &["12345678", "042019"]),
    (Symbology::Itf14, &["1540014128876"]),
    (Symbology::Code39, &["SHELF-B12", "A+B/C$1.5%"]),
    (Symbology::Qr, &["https://tagpress.example/p/42?lot=7", "Käse & Brötchen – 4,50 €", "0123456789"]),
    (Symbology::Datamatrix, &["TOOL 00817", "Grüße", "123456"]),
    (Symbology::Gs1datamatrix, &["(01)09501101530003(17)271231(10)LOT7(21)A1"]),
];

#[test]
fn every_barcode_reads_back_at_every_sharpness_and_turn() {
    let f = &Fonts::default();
    let mut cases = vec![];
    for (k, all) in DATA {
        for (i, data) in all.iter().enumerate() {
            for dpi in [203, 300, 600] {
                for turn in 0..4 {
                    let human = [Human::Below, Human::None, Human::Above][(i + turn) % 3];
                    let (w, h) = if k.square() { (22.0, if human == Human::None { 22.0 } else { 27.0 }) } else { (80.0, 22.0) };
                    let d = design(84.0, 84.0, vec![obj("b", 42.0 - w / 2.0, 42.0 - h / 2.0, w, h, turn as f64 * 90.0, code(*k, data, human))]);
                    cases.push((*k, *data, dpi, turn, human, d));
                }
            }
        }
    }
    let scenes: Vec<Scene> = cases.iter().map(|c| scene(&c.5, c.2, f)).collect();
    let work: Vec<_> = cases.iter().zip(&scenes).collect();
    std::thread::scope(|t| {
        for part in work.chunks(work.len().div_ceil(6)) {
            t.spawn(move || {
                for ((k, data, dpi, turn, ..), s) in part {
                    assert!(s.issues.iter().all(|i| i.level != Level::Stop), "{k:?} {data} {:?}", s.issues);
                    let r = check::scan(s).unwrap();
                    assert!(r.len() == 1 && r[0].ok, "{k:?} “{data}” {dpi} dpi, {turn} quarter turns: {r:?}");
                }
            });
        }
    });
    // Other readers get a sample of these, not all.
    let out = dir();
    let mut list = vec![];
    let mut writer = pdf::Writer::new("Proof");
    for (n, ((k, _, dpi, turn, human, d), s)) in work.iter().filter(|c| c.0.2 == 203 || c.0.3 == 0).enumerate() {
        let name = format!("{n:03}");
        let bar = s.items[0].bar.as_ref().unwrap();
        std::fs::write(out.join(format!("{name}.png")), raster::render(s, 0, &|_| true).unwrap().png((f64::from(*dpi), f64::from(*dpi))).unwrap()).unwrap();
        if *dpi == 203 {
            let t = Thermal::default();
            std::fs::write(out.join(format!("{name}.zpl")), zpl::label(&[(0, s)], s.w, &d.stock.media, &t, 1).unwrap()).unwrap();
            std::fs::write(out.join(format!("{name}.tspl")), tspl::label(&[(0, s)], s.w, &d.stock.media, &t, 1).unwrap()).unwrap();
        }
        writer.page(s.w, s.h, &[(0.0, 0.0, s)], 0.0);
        list.push(json!({ "name": name, "kind": k, "dpi": dpi, "turn": turn, "reads": bar.reads, "zpl": *dpi == 203, "native": !zpl::native_items(s).is_empty(), "human": human }));
    }
    std::fs::write(out.join("codes.pdf"), writer.finish()).unwrap();
    std::fs::write(out.join("codes.json"), serde_json::to_vec(&list).unwrap()).unwrap();
}

/// Rows and columns of ink at the edges of a mono picture.
fn extent(m: &raster::Mono) -> (u32, u32, u32, u32) {
    let ink = |x: u32, y: u32| m.bits[y as usize * m.stride + x as usize / 8] & (0x80 >> (x % 8)) != 0;
    let (mut l, mut t, mut r, mut b) = (m.w, m.h, 0, 0);
    for y in 0..m.h {
        for x in 0..m.w {
            if ink(x, y) {
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
            }
        }
    }
    (l, t, r, b)
}

#[test]
fn printed_sizes_are_true_to_one_dot() {
    let f = Fonts::default();
    let shape = |fill: Option<&str>, stroke: Option<&str>, stroke_w| Kind::Shape { shape: Figure::Rect, fill: fill.map(Into::into), stroke: stroke.map(Into::into), stroke_w, radius: 0.0, dash: false };
    for dpi in [203u32, 300, 600] {
        let per = f64::from(dpi) / 25.4;
        for (x, y, w, h) in [(10.0, 5.0, 50.0, 25.0), (3.3, 7.7, 63.5, 38.1)] {
            for k in [shape(Some("#000000"), None, 0.0), shape(None, Some("#000000"), 0.5)] {
                let d = design(100.0, 60.0, vec![obj("r", x, y, w, h, 0.0, k)]);
                let r = raster::render(&scene(&d, dpi, &f), 0, &|_| true).unwrap();
                assert_eq!((r.w, r.h), ((100.0 * per).round() as u32, (60.0 * per).round() as u32));
                let e = extent(&r.mono());
                for (got, want) in [(e.0, x), (e.1, y), (e.2, x + w), (e.3, y + h)] {
                    assert!((f64::from(got) - want * per).abs() <= 1.0, "{dpi} dpi: {got} against {}", want * per);
                }
            }
        }
        // A barcode's bars are whole dots, so its width is a whole multiple of the module.
        let d = design(100.0, 60.0, vec![obj("b", 5.0, 5.0, 90.0, 20.0, 0.0, code(Symbology::Code128, "WIDTH", Human::None))]);
        let s = scene(&d, dpi, &f);
        let b = s.items[0].bar.as_ref().unwrap();
        let e = extent(&raster::render(&s, 0, &|_| true).unwrap().mono());
        assert_eq!(e.2 - e.0, b.modules * b.module_dots);
        assert!(((f64::from(e.2 - e.0) / per) - f64::from(b.modules) * b.module).abs() < 1e-9);
    }
}

/// A full sheet as PDF, measured by another program in `tools/proof.mjs`.
#[test]
fn sheets_land_where_the_maker_cut_them() {
    let f = Fonts::default();
    let mut jobs = vec![];
    for id in ["avery-l7160", "avery-5160", "avery-l7651"] {
        let st = stock::shelves().into_iter().flat_map(|s| s.items).find(|s| s.id == id).unwrap();
        let mut d = design(st.w, st.h, vec![]);
        d.objects.push(obj("r", 0.0, 0.0, st.w, st.h, 0.0, Kind::Shape { shape: Figure::Rect, fill: Some("#000000".into()), stroke: None, stroke_w: 0.0, radius: 0.0, dash: false }));
        d.stock = st.clone();
        let s = scene(&d, 600, &f);
        let (w, h) = stock::page(&st);
        let mut p = pdf::Writer::new("Sheet");
        // Every other label, so neighbours that touch can be told apart.
        let at: Vec<(f64, f64)> = (0..stock::per_page(&st.media)).filter(|n| n % 7 == 0).map(|n| stock::slot(&st, n)).collect();
        p.page(w, h, &at.iter().map(|(x, y)| (*x, *y, &s)).collect::<Vec<_>>(), 0.0);
        std::fs::write(dir().join(format!("sheet-{id}.pdf")), p.finish()).unwrap();
        jobs.push(json!({ "file": format!("sheet-{id}.pdf"), "page": [w, h], "size": [st.w, st.h], "at": at }));
    }
    std::fs::write(dir().join("sheets.json"), serde_json::to_vec(&jobs).unwrap()).unwrap();
}

#[test]
fn problems_are_noticed() {
    let f = Fonts::default();
    let issues = |objs: Vec<Obj>| scene(&design(60.0, 40.0, objs), 203, &f).issues.into_iter().map(|i| i.code).collect::<Vec<_>>();
    let qr = |x| obj("b", x, 10.0, 20.0, 20.0, 0.0, code(Symbology::Qr, "https://tagpress.example", Human::None));
    let fill = |id: &str, x, c: &str, w| obj(id, x, 0.0, w, 40.0, 0.0, Kind::Shape { shape: Figure::Rect, fill: Some(c.into()), stroke: None, stroke_w: 0.0, radius: 0.0, dash: false });
    assert_eq!(issues(vec![qr(20.0)]), Vec::<&str>::new());
    assert_eq!(issues(vec![qr(0.2)]), ["quiet"]);
    assert_eq!(issues(vec![qr(20.0), fill("s", 41.0, "#000000", 10.0)]), ["quiet"]);
    assert_eq!(issues(vec![fill("s", 0.0, "#202020", 60.0), qr(20.0)]), ["contrast"]);
    assert_eq!(issues(vec![qr(20.0), fill("s", 0.0, "#ffffff", 60.0)]), ["covered"]);
    assert_eq!(issues(vec![qr(-8.0)]), ["edge", "quiet"]);
    assert_eq!(issues(vec![obj("b", 25.0, 10.0, 10.0, 20.0, 0.0, code(Symbology::Code128, "FAR TOO LONG FOR THIS", Human::None))]), ["narrow"]);
    assert_eq!(issues(vec![obj("b", 5.0, 10.0, 50.0, 20.0, 0.0, code(Symbology::Ean13, "4006381333932", Human::Below))]), ["barcode"]);
}
