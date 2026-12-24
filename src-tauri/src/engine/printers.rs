// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Printer profiles and the ways a job can leave the computer.
use crate::core::raster::Raster;
use crate::core::zpl::Thermal;
use crate::error::{AppError, Res};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Via {
    /// A Windows printer queue. USB label printers appear here.
    Queue { name: String },
    Network { host: String, port: u16 },
    File,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Talk {
    /// Pictures through the printer's own Windows driver.
    Windows,
    Zpl,
    Tspl,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Printer {
    pub id: String,
    pub name: String,
    pub talk: Talk,
    pub via: Via,
    /// Used for ZPL and TSPL. Windows drivers say theirs.
    pub dpi: u32,
    pub mono: bool,
    /// Where labels land, moved by this many millimetres right and down.
    pub dx: f64,
    pub dy: f64,
    /// How large they come out, in percent.
    pub sx: f64,
    pub sy: f64,
    pub thermal: Thermal,
}
impl Printer {
    pub fn queue(name: &str) -> Printer {
        let low = name.to_lowercase();
        let label = ["zebra", "zdesigner", "dymo", "brother ql", "tsc", "godex", "label", "rollo", "bixolon", "sato", "citizen cl"].iter().any(|w| low.contains(w));
        Printer { id: format!("queue:{name}"), name: name.into(), talk: Talk::Windows, via: Via::Queue { name: name.into() }, dpi: 203, mono: label, dx: 0.0, dy: 0.0, sx: 100.0, sy: 100.0, thermal: Thermal::default() }
    }
    pub fn check(&self) -> Res<()> {
        let bad = |m: &str, h: &str| Err(AppError::new("printer", m, h));
        if self.name.trim().is_empty() || self.name.len() > 200 {
            return bad("Give the printer a name.", "Any name you will recognise is fine.");
        }
        if !(100..=1200).contains(&self.dpi) {
            return bad("The print sharpness must be 100 to 1200 dots per inch.", "Most label printers use 203 or 300.");
        }
        if !(self.dx.abs() <= 50.0 && self.dy.abs() <= 50.0 && (90.0..=110.0).contains(&self.sx) && (90.0..=110.0).contains(&self.sy)) {
            return bad("The correction is out of range.", "Move by up to 50 mm, and size between 90 and 110 percent.");
        }
        match &self.via {
            Via::Network { host, port } => {
                let ok = !host.is_empty() && host.len() < 254 && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:_[]".contains(c)) && *port > 0;
                if !ok {
                    return bad("That is not a printer address.", "Enter its IP address, such as 192.168.1.40, and port 9100.");
                }
            }
            Via::Queue { name } if name.is_empty() => return bad("Choose a Windows printer.", "Pick one from the list."),
            _ => {}
        }
        if self.talk == Talk::Windows && !matches!(self.via, Via::Queue { .. }) {
            return bad("A Windows driver needs a Windows printer.", "Choose one from the list, or change the language to ZPL or TSPL.");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    pub name: String,
    pub default: bool,
    /// Why it may not print right now. None is ready.
    pub trouble: Option<&'static str>,
    pub waiting: u32,
    /// Writes a file, and must be told where.
    pub to_file: bool,
}

/// The paper as the printer sees it, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Paper {
    pub w: f64,
    pub h: f64,
    /// The part ink can reach.
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub dpi_x: f64,
    pub dpi_y: f64,
}

pub trait PrintSystem: Send + Sync {
    fn queues(&self) -> Res<Vec<Queue>>;
    /// Ask for paper of this size and hear what the printer will really use.
    fn paper(&self, queue: &str, w: f64, h: f64) -> Res<Paper>;
    fn start(&self, queue: &str, w: f64, h: f64, title: &str, output: Option<&Path>) -> Res<Box<dyn PrintJob>>;
    /// Send bytes to the printer untouched.
    fn raw(&self, queue: &str, title: &str, bytes: &[u8]) -> Res<()>;
}

/// Dropping a job that was not finished cancels it.
pub trait PrintJob {
    fn paper(&self) -> Paper;
    fn begin(&mut self) -> Res<()>;
    /// Left and top in printer dots from the corner of the paper. One picture dot is one printer dot.
    fn draw(&mut self, r: &Raster, left: i32, top: i32) -> Res<()>;
    fn end(&mut self) -> Res<()>;
    fn finish(self: Box<Self>) -> Res<()>;
}

/// Tests set this so that nothing can ever reach a physical printer.
pub fn guard(via: &Via) -> Res<()> {
    if std::env::var_os("TAGPRESS_SAFE_PRINTING").is_none() {
        return Ok(());
    }
    let ok = match via {
        Via::Queue { name } => name == "Microsoft Print to PDF",
        Via::Network { host, .. } => host == "127.0.0.1",
        Via::File => true,
    };
    if ok { Ok(()) } else { Err(AppError::new("safe", "Safe printing is on, so this printer is blocked.", "Remove TAGPRESS_SAFE_PRINTING to use real printers.")) }
}

/// Send bytes to a network label printer.
pub fn network(host: &str, port: u16, bytes: &[u8]) -> Res<()> {
    use std::io::Write;
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::Duration;
    let away = |e: &dyn std::fmt::Display| {
        tracing::warn!(%e, "network printer");
        AppError::new("printer_gone", format!("No printer answers at {host}, port {port}."), "Check that it is switched on, on this network, and that the address is right.")
    };
    let addr = (host.trim_matches(['[', ']']), port).to_socket_addrs().map_err(|e| away(&e))?.next().ok_or_else(|| away(&"no address"))?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(|e| away(&e))?;
    let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
    let cut = |e: std::io::Error| {
        tracing::warn!(%e, "network printer");
        AppError::new("print_failed", "The printer stopped answering part way through.", "Check its paper and ribbon. Some labels may already be printed.")
    };
    s.write_all(bytes).map_err(cut)?;
    s.flush().map_err(cut)?;
    // Closing the sending side lets everything arrive before the line goes down.
    let _ = s.shutdown(std::net::Shutdown::Write);
    Ok(())
}
