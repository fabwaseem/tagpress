// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The picture library, decoded once and kept in memory.
use crate::db::{AssetInfo, Db};
use crate::error::{AppError, Res};
use image::{ImageReader, RgbaImage};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Default)]
pub struct Pictures(Mutex<HashMap<String, Arc<RgbaImage>>>);

const LARGEST: u32 = 6000;

fn unreadable() -> AppError {
    AppError::new("picture", "This picture cannot be read.", "Use a PNG, JPEG, WebP, BMP or GIF file.")
}

fn decode(bytes: &[u8]) -> Res<RgbaImage> {
    let mut r = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|_| unreadable())?;
    let mut l = image::Limits::default();
    l.max_image_width = Some(30_000);
    l.max_image_height = Some(30_000);
    l.max_alloc = Some(1024 * 1024 * 1024);
    r.limits(l);
    let mut d = r.into_decoder().map_err(|_| unreadable())?;
    let turn = image::ImageDecoder::orientation(&mut d).ok();
    let mut i = image::DynamicImage::from_decoder(d).map_err(|_| unreadable())?;
    // Phone photos carry their turn beside the pixels.
    if let Some(t) = turn {
        i.apply_orientation(t);
    }
    Ok(i.into_rgba8())
}

impl Pictures {
    pub fn get(&self, db: &Db, id: &str) -> Option<Arc<RgbaImage>> {
        if let Some(i) = self.0.lock().unwrap_or_else(PoisonError::into_inner).get(id) {
            return Some(i.clone());
        }
        let (_, png) = db.asset(id).ok()??;
        let i = Arc::new(decode(&png).ok()?);
        let mut m = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if m.len() > 24 {
            m.clear();
        }
        m.insert(id.into(), i.clone());
        Some(i)
    }

    pub fn add(&self, db: &Db, name: &str, bytes: &[u8]) -> Res<AssetInfo> {
        if bytes.len() > 80 * 1024 * 1024 {
            return Err(AppError::new("picture", "This picture is over 80 MB.", "Save a smaller copy and use that."));
        }
        let mut i = decode(bytes)?;
        let most = i.width().max(i.height());
        if most > LARGEST {
            let k = f64::from(LARGEST) / f64::from(most);
            let s = |n: u32| ((f64::from(n) * k).round() as u32).max(1);
            i = image::imageops::resize(&i, s(i.width()), s(i.height()), image::imageops::FilterType::CatmullRom);
        }
        let mut png = vec![];
        image::DynamicImage::ImageRgba8(i.clone()).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).map_err(AppError::internal)?;
        let id = Sha256::digest(&png).iter().take(12).map(|b| format!("{b:02x}")).collect::<String>();
        db.asset_put(&id, name, &png, i.width(), i.height())?;
        let info = AssetInfo { id: id.clone(), name: name.into(), w: i.width(), h: i.height() };
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(id, Arc::new(i));
        Ok(info)
    }
}
