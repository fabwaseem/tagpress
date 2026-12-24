// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Thin commands: check arguments, hand over to the engine, return plain data.
pub mod jobs;
pub mod library;
pub mod proof;
pub mod render;
pub mod settings;
pub mod tables;

use crate::core::text::Fonts;
use crate::db::Db;
use crate::engine::pictures::Pictures;
use crate::engine::printers::PrintSystem;
use crate::error::{AppError, Res};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

pub struct App {
    pub db: Db,
    pub fonts: RwLock<Arc<Fonts>>,
    pub pictures: Pictures,
    pub sys: Box<dyn PrintSystem>,
    /// Pictures as a black-only printer will draw them, for the screen.
    pub proofs: Mutex<Proofs>,
    pub stops: Mutex<HashMap<u32, Arc<AtomicBool>>>,
    /// The last job looked over, so printing does not do it again.
    pub checked: Mutex<Option<(String, Vec<bool>)>>,
    pub data_dir: PathBuf,
    /// Files given on the command line before the interface was ready.
    pub waiting: Mutex<Vec<String>>,
}

#[derive(Default)]
pub struct Proofs {
    order: Vec<String>,
    map: HashMap<String, Vec<u8>>,
}
impl Proofs {
    pub fn get(&self, k: &str) -> Option<&Vec<u8>> {
        self.map.get(k)
    }
    pub fn put(&mut self, k: String, v: Vec<u8>) {
        if self.map.insert(k.clone(), v).is_none() {
            self.order.push(k);
        }
        if self.order.len() > 160 {
            let old = self.order.remove(0);
            self.map.remove(&old);
        }
    }
}

pub type AppState<'a> = tauri::State<'a, Arc<App>>;

impl App {
    pub fn fonts(&self) -> Arc<Fonts> {
        self.fonts.read().unwrap_or_else(PoisonError::into_inner).clone()
    }
    pub fn stop_flag(&self, job: u32) -> Arc<AtomicBool> {
        let mut m = self.stops.lock().unwrap_or_else(PoisonError::into_inner);
        // Forget finished work only: a long print must stay stoppable however much is checked beside it.
        if m.len() > 32 {
            m.retain(|_, f| Arc::strong_count(f) > 1);
        }
        m.entry(job).or_default().clone()
    }
}

/// Run blocking work away from the interface thread.
pub async fn work<T: Send + 'static>(app: &AppState<'_>, f: impl FnOnce(Arc<App>) -> Res<T> + Send + 'static) -> Res<T> {
    let a = Arc::clone(app);
    tauri::async_runtime::spawn_blocking(move || f(a)).await.map_err(AppError::internal)?
}

/// A path from the interface: absolute, ordinary, with one of these endings.
pub fn file_path(p: &str, ext: &[&str]) -> Res<PathBuf> {
    let path = PathBuf::from(p);
    let bad = |m: &str| AppError::new("path", m, "Choose the file again with the file picker.");
    if !path.is_absolute() || p.starts_with(r"\\.\") || p.starts_with(r"\\?\GLOBALROOT") || path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(bad("That file location is not valid."));
    }
    if !path.extension().and_then(|e| e.to_str()).is_some_and(|e| ext.iter().any(|x| x.eq_ignore_ascii_case(e))) {
        return Err(bad(&format!("That is not a {} file.", ext.join(", ").to_uppercase())));
    }
    Ok(path)
}

pub fn folder(p: &str) -> Res<PathBuf> {
    let path = PathBuf::from(p);
    if !path.is_absolute() || !Path::is_dir(&path) {
        return Err(AppError::new("path", "That folder does not exist.", "Choose another folder."));
    }
    Ok(path)
}

/// Names typed by people: trimmed, and never empty or endless.
pub fn name(s: &str, what: &str) -> Res<String> {
    let t = s.trim();
    if t.is_empty() {
        return Err(AppError::new("name", format!("Give the {what} a name."), "Type a few letters."));
    }
    Ok(t.chars().take(120).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_checked() {
        assert!(file_path(r"C:\a\b.PDF", &["pdf"]).is_ok());
        for p in [r"b.pdf", r"C:\a\..\b.pdf", r"\\.\PhysicalDrive0", r"C:\a\b.exe", ""] {
            assert!(file_path(p, &["pdf"]).is_err(), "{p}");
        }
        assert!(folder(r"C:\definitely\not\here").is_err());
        assert!(name("  ", "table").is_err());
    }
    #[test]
    fn proofs_forget_the_oldest() {
        let mut p = Proofs::default();
        for i in 0..170 {
            p.put(i.to_string(), vec![i as u8]);
        }
        assert!(p.get("0").is_none() && p.get("169").is_some() && p.map.len() == 160);
    }
}
