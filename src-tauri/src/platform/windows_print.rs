// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Windows printers: pictures through GDI, and raw bytes for label printers.
use crate::core::raster::Raster;
use crate::engine::printers::{Paper, PrintJob, PrintSystem, Queue};
use crate::error::{AppError, Res};
use std::path::Path;
use windows::Win32::Foundation::{ERROR_CANCELLED, GetLastError, POINT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Printing::*;
use windows::Win32::Storage::Xps::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

pub struct WindowsPrint;

fn gone(name: &str) -> AppError {
    AppError::new("printer_gone", format!("Windows cannot reach the printer “{name}”."), "Check that it is switched on and connected, or choose another printer.")
}
fn failed(detail: impl std::fmt::Display) -> AppError {
    tracing::warn!(%detail, "print job");
    AppError::new("print_failed", "The printer did not accept the job.", "Check the printer and its queue in Windows Settings, then print again.")
}

struct Handle(PRINTER_HANDLE);
impl Handle {
    fn open(name: &str) -> Res<Handle> {
        let mut h = PRINTER_HANDLE::default();
        // SAFETY: the name outlives the call, and drop closes the handle.
        unsafe { OpenPrinterW(&HSTRING::from(name), &mut h, None) }.map_err(|_| gone(name))?;
        Ok(Handle(h))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened in `open`, closed once.
        let _ = unsafe { ClosePrinter(self.0) };
    }
}

fn wide(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}

/// Paper numbers a driver offers, with their size in millimetres.
fn papers(queue: &HSTRING) -> Vec<(i16, f64, f64)> {
    // SAFETY: each list is as long as the driver said it would be.
    unsafe {
        let ask = |c, p: Option<PWSTR>| DeviceCapabilitiesW(queue, PCWSTR::null(), c, p, None).max(0) as usize;
        let n = ask(DC_PAPERS, None);
        if n == 0 || ask(DC_PAPERSIZE, None) != n {
            return vec![];
        }
        let mut ids = vec![0u16; n + 1];
        let mut sizes = vec![POINT::default(); n + 1];
        ask(DC_PAPERS, Some(PWSTR(ids.as_mut_ptr())));
        ask(DC_PAPERSIZE, Some(PWSTR(sizes.as_mut_ptr().cast())));
        (0..n).map(|i| (ids[i] as i16, f64::from(sizes[i].x) / 10.0, f64::from(sizes[i].y) / 10.0)).collect()
    }
}

/// The driver's settings block with its private tail. `u64` keeps it aligned.
struct Mode(Vec<u64>);
impl Mode {
    fn new(queue: &str, w: f64, h: f64) -> Res<Mode> {
        let (name, p) = (HSTRING::from(queue), Handle::open(queue)?);
        let near = |a: f64, b: f64| (a - b).abs() < 1.2;
        let all = papers(&name);
        let upright = all.iter().find(|q| near(q.1, w) && near(q.2, h)).map(|q| (q.0, false));
        // Some makers list a wide label as a tall one that is turned.
        let known = upright.or_else(|| all.iter().find(|q| near(q.1, h) && near(q.2, w)).map(|q| (q.0, true)));
        // SAFETY: the size comes from the driver, and both buffers are that long and live through the calls.
        unsafe {
            let n = DocumentPropertiesW(None, p.0, &name, None, None, 0);
            if n < size_of::<DEVMODEW>() as i32 {
                return Err(gone(queue));
            }
            let mut m = Mode(vec![0; (n as usize).div_ceil(8) + 8]);
            if DocumentPropertiesW(None, p.0, &name, Some(m.0.as_mut_ptr().cast()), None, DM_OUT_BUFFER.0) < 0 {
                return Err(gone(queue));
            }
            let d = &mut *m.0.as_mut_ptr().cast::<DEVMODEW>();
            let s = &mut d.Anonymous1.Anonymous1;
            s.dmCopies = 1;
            s.dmScale = 100;
            s.dmOrientation = DMORIENT_PORTRAIT as i16;
            d.dmFields |= DM_ORIENTATION | DM_COPIES | DM_PAPERSIZE;
            d.dmFields &= !DM_FORMNAME;
            if let Some((id, turned)) = known {
                s.dmPaperSize = id;
                if turned {
                    s.dmOrientation = DMORIENT_LANDSCAPE as i16;
                }
                // A leftover custom size would win over the paper number.
                d.dmFields &= !(DM_PAPERLENGTH | DM_PAPERWIDTH);
            } else {
                s.dmPaperSize = 256;
                s.dmPaperWidth = (w * 10.0).round() as i16;
                s.dmPaperLength = (h * 10.0).round() as i16;
                d.dmFields |= DM_PAPERLENGTH | DM_PAPERWIDTH;
            }
            let mut out = Mode(vec![0; m.0.len()]);
            if DocumentPropertiesW(None, p.0, &name, Some(out.0.as_mut_ptr().cast()), Some(m.ptr()), (DM_IN_BUFFER | DM_OUT_BUFFER).0) < 0 {
                return Err(failed("settings refused"));
            }
            Ok(out)
        }
    }
    fn ptr(&self) -> *const DEVMODEW {
        self.0.as_ptr().cast()
    }
}

struct Dc(HDC);
impl Drop for Dc {
    fn drop(&mut self) {
        // SAFETY: created by us, deleted once.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

fn paper_of(dc: HDC) -> Paper {
    // SAFETY: plain questions to a live device context.
    let g = |i| f64::from(unsafe { GetDeviceCaps(Some(dc), i) });
    let (x, y) = (g(LOGPIXELSX).max(1.0), g(LOGPIXELSY).max(1.0));
    let (kx, ky) = (25.4 / x, 25.4 / y);
    Paper { w: g(PHYSICALWIDTH) * kx, h: g(PHYSICALHEIGHT) * ky, left: g(PHYSICALOFFSETX) * kx, top: g(PHYSICALOFFSETY) * ky, width: g(HORZRES) * kx, height: g(VERTRES) * ky, dpi_x: x, dpi_y: y }
}

/// Printing on other paper than asked would put every label in the wrong place.
fn right_size(p: Paper, w: f64, h: f64, queue: &str) -> Res<Paper> {
    if (p.w - w).abs() < 2.0 && (p.h - h).abs() < 2.0 {
        return Ok(p);
    }
    Err(AppError::new(
        "paper",
        {
            let n = |v: f64| (v * 10.0).round() / 10.0;
            format!("“{queue}” has no {} × {} mm paper. It would use {} × {} mm.", n(w), n(h), n(p.w), n(p.h))
        },
        "Add this size in the printer's own settings in Windows, or choose another label size.",
    ))
}

fn trouble(status: u32, attributes: u32) -> Option<&'static str> {
    let has = |f: u32| status & f != 0;
    if attributes & PRINTER_ATTRIBUTE_WORK_OFFLINE != 0 || has(PRINTER_STATUS_OFFLINE | PRINTER_STATUS_NOT_AVAILABLE | PRINTER_STATUS_SERVER_UNKNOWN) {
        Some("offline")
    } else if has(PRINTER_STATUS_PAUSED) {
        Some("paused")
    } else if has(PRINTER_STATUS_PAPER_JAM) {
        Some("jammed")
    } else if has(PRINTER_STATUS_PAPER_OUT | PRINTER_STATUS_PAPER_PROBLEM) {
        Some("out of labels")
    } else if has(PRINTER_STATUS_ERROR | PRINTER_STATUS_DOOR_OPEN | PRINTER_STATUS_USER_INTERVENTION | PRINTER_STATUS_OUT_OF_MEMORY | PRINTER_STATUS_NO_TONER) {
        Some("needs attention")
    } else {
        None
    }
}

impl PrintSystem for WindowsPrint {
    fn queues(&self) -> Res<Vec<Queue>> {
        // SAFETY: the buffer is sized by the first call and outlives every string read from it.
        unsafe {
            let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
            let (mut need, mut n) = (0, 0);
            let _ = EnumPrintersW(flags, PCWSTR::null(), 2, None, &mut need, &mut n);
            if need == 0 {
                return Ok(vec![]);
            }
            let mut b = vec![0u64; (need as usize).div_ceil(8)];
            let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr().cast::<u8>(), b.len() * 8);
            EnumPrintersW(flags, PCWSTR::null(), 2, Some(bytes), &mut need, &mut n).map_err(|e| {
                tracing::warn!(%e, "printers");
                AppError::new("printers", "Windows could not list your printers.", "Check that the Print Spooler service is running, then try again.")
            })?;
            let mut len = 260;
            let mut d = [0u16; 260];
            let default = if GetDefaultPrinterW(Some(PWSTR(d.as_mut_ptr())), &mut len).as_bool() { wide(&d) } else { String::new() };
            let text = |p: PWSTR| if p.is_null() { String::new() } else { p.to_string().unwrap_or_default() };
            let mut v: Vec<Queue> = std::slice::from_raw_parts(b.as_ptr().cast::<PRINTER_INFO_2W>(), n as usize)
                .iter()
                .map(|p| {
                    let (name, port) = (text(p.pPrinterName), text(p.pPortName).to_uppercase());
                    Queue { default: name == default, trouble: trouble(p.Status, p.Attributes), waiting: p.cJobs, to_file: port.starts_with("PORTPROMPT:") || port.starts_with("FILE:"), name }
                })
                .collect();
            v.sort_by_key(|p| (!p.default, p.name.to_lowercase()));
            Ok(v)
        }
    }

    fn paper(&self, queue: &str, w: f64, h: f64) -> Res<Paper> {
        let m = Mode::new(queue, w, h)?;
        // SAFETY: an information context only answers questions; it prints nothing.
        let dc = Dc(unsafe { CreateICW(PCWSTR::null(), &HSTRING::from(queue), PCWSTR::null(), Some(m.ptr())) });
        if dc.0.is_invalid() { Err(gone(queue)) } else { right_size(paper_of(dc.0), w, h, queue) }
    }

    fn start(&self, queue: &str, w: f64, h: f64, title: &str, output: Option<&Path>) -> Res<Box<dyn PrintJob>> {
        let m = Mode::new(queue, w, h)?;
        let (doc, out) = (HSTRING::from(title), output.map(|p| HSTRING::from(p.as_os_str())));
        // SAFETY: strings and settings outlive the calls; the context is deleted on drop.
        unsafe {
            let dc = Dc(CreateDCW(PCWSTR::null(), &HSTRING::from(queue), PCWSTR::null(), Some(m.ptr())));
            if dc.0.is_invalid() {
                return Err(gone(queue));
            }
            let paper = right_size(paper_of(dc.0), w, h, queue)?;
            let info = DOCINFOW { cbSize: size_of::<DOCINFOW>() as i32, lpszDocName: PCWSTR(doc.as_ptr()), lpszOutput: out.as_ref().map_or(PCWSTR::null(), |o| PCWSTR(o.as_ptr())), ..Default::default() };
            let id = StartDocW(dc.0, &info);
            if id <= 0 {
                let e = GetLastError();
                return Err(if e == ERROR_CANCELLED { AppError::cancelled() } else { failed(format!("StartDoc {e:?}")) });
            }
            Ok(Box::new(Job { dc, paper, id: id as u32, queue: queue.into(), done: false, to_file: output.is_some() }))
        }
    }

    fn raw(&self, queue: &str, title: &str, bytes: &[u8]) -> Res<()> {
        let h = Handle::open(queue)?;
        let (mut doc, mut kind): (Vec<u16>, Vec<u16>) = (title.encode_utf16().chain([0]).collect(), "RAW\0".encode_utf16().collect());
        let info = DOC_INFO_1W { pDocName: PWSTR(doc.as_mut_ptr()), pOutputFile: PWSTR::null(), pDatatype: PWSTR(kind.as_mut_ptr()) };
        // SAFETY: the strings and bytes outlive every call, and the document is closed on each way out.
        unsafe {
            if StartDocPrinterW(h.0, 1, &info) == 0 {
                return Err(failed("StartDocPrinter"));
            }
            let mut left = bytes;
            while !left.is_empty() {
                let mut n = 0u32;
                let part = &left[..left.len().min(1 << 20)];
                if !WritePrinter(h.0, part.as_ptr().cast(), part.len() as u32, &mut n).as_bool() || n == 0 {
                    let _ = AbortPrinter(h.0);
                    return Err(failed("WritePrinter"));
                }
                left = &left[n as usize..];
            }
            if EndDocPrinter(h.0).as_bool() { Ok(()) } else { Err(failed("EndDocPrinter")) }
        }
    }
}

struct Job {
    dc: Dc,
    paper: Paper,
    id: u32,
    queue: String,
    done: bool,
    to_file: bool,
}
impl Job {
    fn ok(&self, code: i32, what: &str) -> Res<()> {
        match code {
            c if c > 0 => Ok(()),
            SP_APPABORT | SP_USERABORT => Err(AppError::new("print_stopped", "The job was cancelled in the printer's queue.", "Print again when you are ready.")),
            SP_OUTOFDISK => Err(AppError::new("disk_full", "The disk is full, so Windows cannot prepare the print.", "Free some space, then print again.")),
            c => Err(failed(format!("{what} {c}"))),
        }
    }
}

const STRIP: usize = 1024;

impl PrintJob for Job {
    fn paper(&self) -> Paper {
        self.paper
    }
    fn begin(&mut self) -> Res<()> {
        // SAFETY: the document was started on this context.
        self.ok(unsafe { StartPage(self.dc.0) }, "StartPage")
    }
    fn draw(&mut self, r: &Raster, left: i32, top: i32) -> Res<()> {
        #[repr(C)]
        struct Head {
            head: BITMAPINFOHEADER,
            greys: [RGBQUAD; 256],
        }
        // The context starts at the printable corner, not at the edge of the paper.
        let (left, top) = (left - (self.paper.left * self.paper.dpi_x / 25.4).round() as i32, top - (self.paper.top * self.paper.dpi_y / 25.4).round() as i32);
        let w = r.w as usize;
        let grey = r.rgb.as_chunks::<3>().0.iter().all(|p| p[0] == p[1] && p[1] == p[2]);
        let deep = if grey { 1 } else { 3 };
        for (n, rows) in r.rgb.chunks(w * 3 * STRIP).enumerate() {
            let h = rows.len() / (w * 3);
            let stride = (w * deep).next_multiple_of(4);
            let mut out = vec![0u8; stride * h];
            // Bottom row first, blue before red: every driver understands that.
            for (o, i) in out.chunks_exact_mut(stride).rev().zip(rows.chunks_exact(w * 3)) {
                for (x, p) in i.as_chunks::<3>().0.iter().enumerate() {
                    if grey {
                        o[x] = p[0];
                    } else {
                        o[x * 3..x * 3 + 3].copy_from_slice(&[p[2], p[1], p[0]]);
                    }
                }
            }
            let head = Head {
                head: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: h as i32, biPlanes: 1, biBitCount: 8 * deep as u16, biCompression: BI_RGB.0, ..Default::default() },
                greys: std::array::from_fn(|i| RGBQUAD { rgbBlue: i as u8, rgbGreen: i as u8, rgbRed: i as u8, rgbReserved: 0 }),
            };
            // SAFETY: the buffer is exactly as large as the header says, and the palette follows it.
            let got = unsafe {
                SetStretchBltMode(self.dc.0, COLORONCOLOR);
                StretchDIBits(self.dc.0, left, top + (n * STRIP) as i32, w as i32, h as i32, 0, 0, w as i32, h as i32, Some(out.as_ptr().cast()), (&raw const head).cast(), DIB_RGB_COLORS, SRCCOPY)
            };
            if got == 0 {
                return Err(failed("StretchDIBits"));
            }
        }
        Ok(())
    }
    fn end(&mut self) -> Res<()> {
        // SAFETY: a page was started on this context.
        self.ok(unsafe { EndPage(self.dc.0) }, "EndPage")
    }
    fn finish(mut self: Box<Self>) -> Res<()> {
        // SAFETY: the document was started on this context.
        let code = unsafe { EndDoc(self.dc.0) };
        self.done = true;
        self.ok(code, "EndDoc")?;
        watch(&self.queue, self.id, self.to_file)
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        if !self.done {
            // SAFETY: cancels the started document and takes it out of the queue.
            unsafe { AbortDoc(self.dc.0) };
        }
    }
}

/// Most failures show up at once, so stay a moment. A file is only finished when its job has left the queue.
fn watch(queue: &str, id: u32, to_file: bool) -> Res<()> {
    let h = Handle::open(queue)?;
    let wait = |m: &str, hint: &str| Err(AppError::new("print_waiting", m, hint));
    for _ in 0..if to_file { 600 } else { 16 } {
        let mut need = 0;
        // SAFETY: sized by the first call; the record is read while the buffer lives.
        let status = unsafe {
            let _ = GetJobW(h.0, id, 1, None, &mut need);
            if need == 0 {
                return Ok(());
            }
            let mut b = vec![0u64; (need as usize).div_ceil(8)];
            let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr().cast::<u8>(), b.len() * 8);
            if !GetJobW(h.0, id, 1, Some(bytes), &mut need).as_bool() {
                return Ok(());
            }
            (*b.as_ptr().cast::<JOB_INFO_1W>()).Status
        };
        if !to_file && status & (JOB_STATUS_PRINTED | JOB_STATUS_COMPLETE | JOB_STATUS_DELETED | JOB_STATUS_DELETING) != 0 {
            return Ok(());
        }
        if status & JOB_STATUS_PAPEROUT != 0 {
            return wait("The printer is out of labels.", "Load more. The job is waiting and carries on by itself.");
        }
        if status & JOB_STATUS_OFFLINE != 0 {
            return wait("The printer is offline.", "The job is waiting and prints when the printer is back.");
        }
        if status & (JOB_STATUS_ERROR | JOB_STATUS_BLOCKED_DEVQ | JOB_STATUS_USER_INTERVENTION) != 0 {
            return Err(failed(format!("job status {status:#x}")));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Ok(())
}
