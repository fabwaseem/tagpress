// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The built-in symbol library, drawn on a 24 by 24 grid with a stroke of 2.
use super::path::Path;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Symbol {
    pub id: String,
    pub name: String,
    pub d: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    pub group: String,
    pub items: Vec<Symbol>,
}

pub fn library() -> &'static [Group] {
    static ALL: OnceLock<Vec<Group>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../../resources/symbols.json")).unwrap_or_default())
}

pub fn path(id: &str) -> Option<&'static Path> {
    static PATHS: OnceLock<HashMap<&'static str, Path>> = OnceLock::new();
    PATHS
        .get_or_init(|| {
            let all = library().iter().flat_map(|g| &g.items);
            all.filter_map(|s| {
                let mut p = Path::default();
                for d in &s.d {
                    p.extend(Path::parse(d)?);
                }
                Some((s.id.as_str(), p))
            })
            .collect()
        })
        .get(id)
}

#[test]
fn every_symbol_reads_and_stays_on_its_grid() {
    let all: Vec<_> = library().iter().flat_map(|g| &g.items).collect();
    assert!(all.len() > 80);
    for s in all {
        let b = path(&s.id).unwrap_or_else(|| panic!("{} does not read", s.id)).bounds().unwrap();
        assert!(b[0] > -1.5 && b[1] > -1.5 && b[2] < 25.5 && b[3] < 25.5, "{} {b:?}", s.id);
    }
}
