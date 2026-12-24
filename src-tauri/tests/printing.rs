// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Real printing: Microsoft Print to PDF, files, and a pretend network printer on this computer.
use std::io::Read;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tagpress_lib::core::job::Copies;
use tagpress_lib::core::model::*;
use tagpress_lib::core::text::Fonts;
use tagpress_lib::core::{starters, stock};
use tagpress_lib::db::Db;
use tagpress_lib::engine::printers::{PrintSystem, Printer, Talk, Via};
use tagpress_lib::engine::run::{self, Request, Rows, Tools};

const PDF: &str = "Microsoft Print to PDF";

struct Bench {
    db: Db,
    fonts: Fonts,
    sys: Box<dyn PrintSystem>,
    stop: AtomicBool,
    pictures: tagpress_lib::engine::pictures::Pictures,
}
impl Bench {
    fn new() -> Bench {
        // SAFETY: set before any thread of this test program reads it.
        unsafe { std::env::set_var("TAGPRESS_SAFE_PRINTING", "1") };
        Bench { db: Db::memory().unwrap(), fonts: Fonts::new(false), sys: tagpress_lib::platform::printing(), stop: AtomicBool::new(false), pictures: Default::default() }
    }
    fn tools(&self) -> Tools<'_> {
        Tools { db: &self.db, fonts: &self.fonts, pictures: &self.pictures, sys: &*self.sys, stop: &self.stop }
    }
}
impl Bench {
    /// Build servers often have no Microsoft Print to PDF.
    fn has_pdf_printer(&self) -> bool {
        let there = self.sys.queues().is_ok_and(|q| q.iter().any(|q| q.name == PDF));
        if !there {
            println!("skipped: {PDF} is not installed");
        }
        there
    }
}
fn starter(id: &str) -> Design {
    starters::all().into_iter().find(|s| s.id == id).unwrap().design
}
fn on(d: Design, id: &str) -> Design {
    let s = stock::shelves().into_iter().flat_map(|s| s.items).find(|s| s.id == id).unwrap();
    Design { stock: s, ..d }
}
fn ask(design: Design, rows: Rows, n: u32) -> Request {
    Request { design, rows, copies: Copies::Same { n }, printer: String::new(), start: 0, output: None, plain: None, skip_bad: false }
}
fn out(name: &str) -> std::path::PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.fixtures/proof/printed");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.canonicalize().unwrap().display().to_string().trim_start_matches(r"\\?\").to_owned();
    let p = Path::new(&p).join(name);
    let _ = std::fs::remove_file(&p);
    p
}

#[test]
fn prints_sheets_to_the_pdf_printer() {
    let b = Bench::new();
    if !b.has_pdf_printer() {
        return;
    }
    let sheets: Vec<String> = stock::shelves().into_iter().flat_map(|s| s.items).filter(|s| matches!(s.media, Media::Sheet { .. })).map(|s| s.id).collect();
    assert!(sheets.len() > 10);
    let letter = sheets.iter().find(|s| s.contains("5160")).unwrap();
    let a4 = sheets.iter().find(|s| s.contains("l7160")).unwrap();
    let mut sizes = vec![];
    for (id, name) in [(letter, "letter.pdf"), (a4, "a4.pdf")] {
        let d = run::test_page(&on(starters::blank(), id).stock);
        let n = stock::per_page(&d.stock.media);
        let mut r = run::single(d, 3, n).unwrap();
        r.design.name = "Test sheet".into();
        let p = out(name);
        let done = run::print(&b.tools(), &r, &Printer::queue(PDF), Some(&p), &[], false, &|_| {}).unwrap();
        // Starting at the fourth place pushes three labels onto a second sheet.
        assert_eq!((done.pages, done.labels), (2, n as usize));
        assert!(std::fs::metadata(&p).unwrap().len() > 1000);
        let s = &r.design.stock;
        let at: Vec<_> = (3..n).map(|i| stock::slot(s, i)).collect();
        sizes.push(serde_json::json!({ "file": name, "page": stock::page(s), "w": s.w, "h": s.h, "at": at }));
    }
    std::fs::write(out("printed.json"), serde_json::to_vec(&sizes).unwrap()).unwrap();
    let left = std::fs::read_dir(out("x").parent().unwrap()).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().contains(".part") && f.file_name().to_string_lossy().starts_with(['l', 'a'])).count();
    assert_eq!(left, 0, "half-made files stay behind");
}

#[test]
fn sets_roll_labels_out_on_paper() {
    let b = Bench::new();
    if !b.has_pdf_printer() {
        return;
    }
    let d = starter("asset");
    b.db.stage_samples(&d).unwrap();
    let dev = run::target(&*b.sys, &Printer::queue(PDF), &d.stock);
    assert_eq!(dev.unwrap_err().code, "paper");
    let r = run::prepare(&b.db, &Request { plain: Some((210.0, 297.0)), ..ask(d.clone(), Rows::None, 31) }).unwrap();
    let s = &r.design.stock;
    let n = stock::per_page(&s.media);
    assert!(n >= 27 && matches!(s.media, Media::Sheet { cut: true, .. }), "{s:?}");
    let dev = run::target(&*b.sys, &Printer::queue(PDF), s).unwrap();
    let (report, bad) = run::inspect(&b.tools(), &r, dev, &|_| {}).unwrap();
    assert_eq!((report.scanned, report.bad_labels, report.pages), (31, 0, 31usize.div_ceil(n as usize)));
    let p = out("cut.pdf");
    assert_eq!(run::print(&b.tools(), &r, &Printer::queue(PDF), Some(&p), &bad, false, &|_| {}).unwrap().labels, 31);
    // Too large for the paper: a plain sentence.
    let big = Design { stock: Stock { w: 400.0, ..d.stock.clone() }, ..d };
    assert_eq!(run::prepare(&b.db, &Request { plain: Some((210.0, 297.0)), ..ask(big, Rows::None, 1) }).err().unwrap().code, "stock");
}

#[test]
fn prints_records_with_counters_and_history() {
    let b = Bench::new();
    if !b.has_pdf_printer() {
        return;
    }
    let d = starter("jar");
    b.db.stage_samples(&d).unwrap();
    let before = b.db.counters().unwrap();
    let table = d.table.clone().unwrap();
    let r = run::prepare(&b.db, &ask(d, Rows::All { table }, 2)).unwrap();
    let dev = run::target(&*b.sys, &Printer { talk: Talk::Zpl, via: Via::File, ..Printer::queue("z") }, &r.design.stock).unwrap();
    let (report, bad) = run::inspect(&b.tools(), &r, dev, &|_| {}).unwrap();
    assert_eq!(report.labels, r.records.len() * 2);
    assert_eq!(report.bad_labels, 0, "{:?}", report.groups);
    let zpl = Printer { talk: Talk::Zpl, via: Via::File, ..Printer::queue("z") };
    let p = out("jar.zpl");
    let done = run::print(&b.tools(), &r, &zpl, Some(&p), &bad, false, &|_| {}).unwrap();
    let text = std::fs::read_to_string(&p).unwrap();
    assert_eq!(text.matches("^XA").count(), text.matches("^XZ").count());
    let moved = b.db.counters().unwrap() != before;
    // Again gives the same bytes, and does not use up numbers twice.
    let now = b.db.counters().unwrap();
    let (again, _) = run::again(&b.db, done.job).unwrap();
    let q = out("jar-again.zpl");
    run::print(&b.tools(), &again, &zpl, Some(&q), &[], true, &|_| {}).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), std::fs::read(&q).unwrap());
    assert_eq!(b.db.counters().unwrap(), now);
    assert_eq!(b.db.jobs().unwrap().len(), 2);
    println!("counters moved: {moved}");
}

#[test]
fn talks_to_a_network_printer() {
    let b = Bench::new();
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    let heard = std::thread::spawn(move || {
        let mut v = vec![];
        door.accept().unwrap().0.read_to_end(&mut v).unwrap();
        v
    });
    let d = starter("bin");
    let p = Printer { talk: Talk::Tspl, via: Via::Network { host: "127.0.0.1".into(), port }, dx: 1.0, ..Printer::queue("t") };
    let r = run::prepare(&b.db, &ask(Design { table: None, objects: vec![], ..d }, Rows::None, 3)).unwrap();
    run::print(&b.tools(), &r, &p, None, &[], false, &|_| {}).unwrap();
    let v = heard.join().unwrap();
    assert!(String::from_utf8_lossy(&v).contains("PRINT 1,3"), "{}", String::from_utf8_lossy(&v));
    // Nobody home: a plain sentence, and nothing in the history.
    let e = run::print(&b.tools(), &r, &Printer { via: Via::Network { host: "127.0.0.1".into(), port }, ..p }, None, &[], false, &|_| {}).unwrap_err();
    assert_eq!(e.code, "printer_gone");
    assert_eq!(b.db.jobs().unwrap().len(), 1);
}

#[test]
fn refuses_what_cannot_work() {
    let b = Bench::new();
    if !b.has_pdf_printer() {
        return;
    }
    let r = run::single(starters::blank(), 0, 1).unwrap();
    // The safety switch keeps tests away from real printers.
    assert_eq!(run::print(&b.tools(), &r, &Printer::queue("Office LaserJet"), None, &[], false, &|_| {}).unwrap_err().code, "safe");
    let far = Printer { talk: Talk::Zpl, via: Via::Network { host: "192.168.1.5".into(), port: 9100 }, ..Printer::queue("n") };
    assert_eq!(run::print(&b.tools(), &r, &far, None, &[], false, &|_| {}).unwrap_err().code, "safe");
    assert_eq!(run::print(&b.tools(), &r, &Printer { talk: Talk::Zpl, via: Via::File, ..Printer::queue("n") }, Some(&out("bad.zpl")), &[true], false, &|_| {}).unwrap_err().code, "empty");
    assert!(b.sys.paper("No such printer", 100.0, 50.0).is_err());
    b.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let p = out("stopped.pdf");
    let mut d = starters::blank();
    d.stock = stock::shelves().into_iter().flat_map(|s| s.items).find(|s| s.id.contains("5160")).unwrap();
    let r = run::single(d, 0, 1).unwrap();
    assert_eq!(run::print(&b.tools(), &r, &Printer::queue(PDF), Some(&p), &[], false, &|_| {}).unwrap_err().code, "cancelled");
    assert!(!p.exists());
}

#[test]
fn saves_pdf_and_png() {
    let b = Bench::new();
    let d = starter("shelf-price");
    b.db.stage_samples(&d).unwrap();
    let table = d.table.clone().unwrap();
    let r = run::prepare(&b.db, &ask(d, Rows::All { table }, 1)).unwrap();
    let p = out("prices.pdf");
    assert_eq!(run::save_pdf(&b.tools(), &r, &[], &p, &|_| {}).unwrap(), r.records.len());
    let dir = tempfile::tempdir().unwrap();
    let first = run::save_png(&b.tools(), &r, &[], dir.path(), 300, &|_| {}).unwrap();
    let second = run::save_png(&b.tools(), &r, &[], dir.path(), 300, &|_| {}).unwrap();
    assert!(first.iter().chain(&second).collect::<std::collections::HashSet<_>>().len() == r.records.len() * 2);
}
