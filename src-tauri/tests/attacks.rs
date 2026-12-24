// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Files made to break the app: each must end in a plain error or a usable result, quickly.
use std::time::{Duration, Instant};
use tagpress_lib::core::{model::*, stock, tables, template};
use tagpress_lib::db::Db;
use tagpress_lib::engine::{pictures::Pictures, run::check_design};

fn quick<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let r = f();
    assert!(t.elapsed() < Duration::from_secs(20), "{what} took {:?}", t.elapsed());
    r
}
fn put32(v: &mut Vec<u8>, n: u32) {
    v.extend(n.to_be_bytes());
}
/// A PNG header that promises a picture of any size, followed by nothing.
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = b"IHDR".to_vec();
    put32(&mut head, w);
    put32(&mut head, h);
    head.extend([8, 6, 0, 0, 0]);
    put32(&mut v, 13);
    let mut crc = u32::MAX;
    for b in &head {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { crc >> 1 ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    v.extend(&head);
    put32(&mut v, !crc);
    v
}

#[test]
fn tables() {
    let csv = |b: &[u8]| tables::csv(b, true);
    for bad in [&b""[..], b"\0\0\0\0", b"\xff\xfe", b"\"", b"\n\n\n"] {
        let _ = quick("broken csv", || csv(bad));
    }
    assert!(csv("a;".repeat(100_000).as_bytes()).is_err());
    let long = quick("long csv", || csv(format!("a,b\n{}", "1,2\n".repeat(150_000)).as_bytes())).unwrap();
    assert!(long.rows.len() <= tables::MAX_ROWS && !long.notes.is_empty());
    // One quote that never closes swallows the rest of the file.
    let _ = quick("open quote", || csv(format!("a,b\n\"{}", "x,y\n".repeat(500_000)).as_bytes()));
    let dir = tempfile::tempdir().unwrap();
    for (name, body) in [("a.xlsx", &b"PK\x03\x04 broken"[..]), ("b.xls", b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"), ("c.ods", b""), ("d.exe", b"MZ")] {
        let p = dir.path().join(name);
        std::fs::write(&p, body).unwrap();
        assert!(tables::read(&p, None, true).is_err(), "{name}");
    }
}

#[test]
fn pictures() {
    let db = Db::memory().unwrap();
    let p = Pictures::default();
    for (what, bytes) in [("30 GB picture", png(90_000, 90_000)), ("endless picture", png(u32::MAX, u32::MAX)), ("empty", vec![]), ("words", b"<svg onload=alert(1)>".to_vec())] {
        assert!(quick(what, || p.add(&db, "x", &bytes)).is_err(), "{what}");
    }
    assert!(p.add(&db, "x", &vec![0; 81 << 20]).is_err());
}

#[test]
fn templates_and_labels() {
    let (r, c) = (Record::new(), Ctx::default());
    for t in ["{".repeat(50_000), "{a|".repeat(20_000), "{x|pad:4000000000}".into(), "{x|add:99999999999y}".into(), "{=1/0}".into(), "}{".into()] {
        let _ = quick(&t[..t.len().min(12)], || template::fill(&t, &r, &c));
    }
    let good = tagpress_lib::core::starters::all().into_iter().next().unwrap().design;
    assert!(check_design(&good).is_ok());
    let broken = |f: &dyn Fn(&mut Design)| {
        let mut d = good.clone();
        f(&mut d);
        check_design(&d).is_err()
    };
    assert!(broken(&|d| d.objects[0].x = f64::NAN));
    assert!(broken(&|d| d.objects[0].w = 1e300));
    assert!(broken(&|d| d.stock.w = 1e9));
    assert!(broken(&|d| d.stock.h = -5.0));
    assert!(broken(&|d| d.objects = vec![d.objects[0].clone(); 501]));
    assert!(stock::check(&good.stock).is_ok());
}

#[test]
fn formulas_do_not_reach_excel() {
    for bad in ["=1+1", "@SUM(A1)", "+cmd|' /C calc'!A0", "-2+3+cmd|x", "\t=1"] {
        assert!(tables::harmless(bad).starts_with('\''), "{bad}");
    }
    for fine in ["-5", "+44 20 7946 0000", "-4,50", "Fig", "'quoted'", ""] {
        assert_eq!(tables::harmless(fine), fine);
    }
    let back = tables::csv(b"a,b\n'=1+1,'tis\n", true).unwrap();
    assert_eq!(back.rows[0], ["=1+1", "'tis"]);
}
