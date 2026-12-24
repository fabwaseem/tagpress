// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! What a photo of a printed label gives back.
use tagpress_lib::core::{check, model::*, raster, scene, starters, text::Fonts};

#[test]
fn a_clean_print_has_no_ghost_codes() {
    let f = Fonts::default();
    let tables = starters::tables();
    let mut read = 0;
    for s in starters::all() {
        let d = &s.design;
        let Some(t) = d.table.as_ref().map(|t| tables.iter().find(|x| x.id == t).unwrap()) else { continue };
        for row in &t.rows {
            let rec: Record = t.columns.iter().cloned().zip(row.iter().cloned()).collect();
            let sc = scene::build(d, &rec, &Ctx::default(), scene::Device::dpi(300, true), &f, &|_| None);
            let wanted: Vec<String> = sc.items.iter().filter_map(|i| i.bar.as_ref()).map(|b| b.reads.replace('\u{1d}', "")).collect();
            if wanted.is_empty() {
                continue;
            }
            let r = raster::render(&sc, 0, &|_| true).unwrap();
            let all = check::read_photo(r.rgb.as_chunks::<3>().0.iter().map(|p| p[1]).collect(), r.w, r.h);
            let real: Vec<_> = all.iter().filter(|r| wanted.iter().any(|x| x.trim_start_matches('0') == r.text.replace('\u{1d}', "").trim_start_matches('0'))).collect();
            assert!(!real.is_empty(), "{} {}", s.id, row[0]);
            read += real.len();
            for r in &all {
                let known = real.iter().any(|x| x.text == r.text);
                assert!(known || !r.sure || real.iter().any(|x| r.ghost_of(x)), "{}: {} {} at {:?}, beside {:?}", s.id, r.kind, r.text, r.at, real.iter().map(|x| (&x.text, x.at)).collect::<Vec<_>>());
            }
        }
    }
    assert!(read > 25);
}

#[test]
fn a_short_code_from_another_shop_is_still_seen() {
    let mut d = starters::blank();
    d.objects = vec![Obj { id: "b".into(), name: String::new(), x: 10.0, y: 10.0, w: 30.0, h: 18.0, rot: 0.0, locked: false, hidden: false, when: None, kind: Kind::Barcode { symbology: Symbology::Ean8, data: "96385074".into(), human: Human::None, human_size: 8.0, font: "Barlow".into(), color: "#000000".into(), ecc: Ecc::M, bearer: false } }];
    for rot in [0.0, 90.0, 4.0] {
        d.objects[0].rot = rot;
        let r = raster::render(&scene::build(&d, &Record::new(), &Ctx::default(), scene::Device::dpi(300, true), &Fonts::default(), &|_| None), 0, &|_| true).unwrap();
        let all = check::read_photo(r.rgb.as_chunks::<3>().0.iter().map(|p| p[1]).collect(), r.w, r.h);
        assert!(all.iter().any(|x| x.text == "96385074" && x.sure), "turned by {rot}");
    }
}
