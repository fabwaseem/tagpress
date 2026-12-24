// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! A label must not take longer to draw because the PC has many fonts.
use std::time::Instant;
use tagpress_lib::core::{check, model::*, scene, starters, text::Fonts};

#[test]
fn many_installed_fonts_do_not_slow_a_label_down() {
    let d = starters::all().into_iter().find(|s| s.id == "ingredients").unwrap().design;
    let t = starters::tables().into_iter().find(|x| Some(x.id) == d.table.as_deref()).unwrap();
    let rec: Record = t.columns.iter().cloned().zip(t.rows[1].iter().cloned()).collect();
    let time = |f: &Fonts| {
        let draw = || scene::build(&d, &rec, &Ctx::default(), scene::Device::dpi(300, true), f, &|_| None);
        draw();
        let mut all: Vec<_> = (0..9).map(|_| { let at = Instant::now(); draw(); at.elapsed().as_secs_f64() * 1000.0 }).collect();
        all.sort_by(f64::total_cmp);
        all[4]
    };
    let (few, many) = (time(&Fonts::new(false)), time(&Fonts::new(true)));
    let sc = scene::build(&d, &rec, &Ctx::default(), scene::Device::dpi(300, true), &Fonts::new(false), &|_| None);
    let at = Instant::now();
    check::scan(&sc).unwrap();
    println!("built-in fonts {few:.1} ms, all fonts {many:.1} ms, reading the barcode {:.1} ms", at.elapsed().as_secs_f64() * 1000.0);
    assert!(many < few * 3.0 + 10.0, "{few} against {many}");
}
