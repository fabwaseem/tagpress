// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Everything that depends on the operating system.
use crate::engine::printers::PrintSystem;

#[cfg(windows)]
mod snap;
#[cfg(windows)]
mod windows_print;

/// Offer the system's window layouts over the drawn maximise button.
#[cfg(windows)]
pub fn snap_button(w: &tauri::WebviewWindow) {
    use tauri::Emitter;
    if let Ok(h) = w.hwnd() {
        let app = w.clone();
        snap::attach(h.0 as isize, move |on| {
            let _ = app.emit("maximise-hover", on);
        });
    }
}
#[cfg(not(windows))]
pub fn snap_button(_: &tauri::WebviewWindow) {}

#[cfg(windows)]
pub fn printing() -> Box<dyn PrintSystem> {
    Box::new(windows_print::WindowsPrint)
}
#[cfg(not(windows))]
pub fn printing() -> Box<dyn PrintSystem> {
    compile_error!("Printing is only written for Windows so far.")
}
