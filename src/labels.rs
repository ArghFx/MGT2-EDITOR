// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional LOCAL label pack that overrides the built-in descriptions on the user's own machine, e.g.
//!   ach.12 = Some name
//!   perk.14 = Some name
//! It is read from the editor's data folder and is never part of this repository.

use std::{collections::HashMap, path::PathBuf};

use crate::paths::data_dir;

#[derive(Default)]
pub struct Labels {
    map: HashMap<String, String>,
}

impl Labels {
    pub fn path() -> PathBuf {
        data_dir().join("labels.local.txt")
    }

    pub fn load() -> Self {
        let mut map = HashMap::new();
        if let Ok(t) = crate::save::read_capped(&Self::path(), 1_048_576) {
            for l in t.lines() {
                let l = l.trim();
                if l.is_empty() || l.starts_with('#') {
                    continue;
                }
                if let Some((k, v)) = l.split_once('=') {
                    map.insert(k.trim().to_string(), v.trim().to_string());
                }
            }
        }
        Labels { map }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.map.get(key).map(|s| s.as_str())
    }

    pub fn ach(&self, i: usize) -> String {
        if let Some(s) = self.get(&format!("ach.{i}")) {
            return s.to_string();
        }
        match crate::data::ACH_LABELS.get(i) {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => format!("Achievement {}", i + 1),
        }
    }

    pub fn perk(&self, slot: usize) -> String {
        if let Some(s) = self.get(&format!("perk.{slot}")) {
            return s.to_string();
        }
        match crate::data::perk_label(slot) {
            Some(s) => s.to_string(),
            None => format!("Negative trait (slot {slot})"),
        }
    }
}
