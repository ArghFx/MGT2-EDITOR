// SPDX-License-Identifier: GPL-3.0-or-later
//! Saved preferences (theme, text size, backups on/off, ...), stored next to the backups.

use crate::{paths, save};
use std::{fs, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum UiSize {
    Tiny,
    Small,
    Default,
    Large,
}

impl UiSize {
    pub(crate) const ALL: [UiSize; 4] = [UiSize::Tiny, UiSize::Small, UiSize::Default, UiSize::Large];

    pub(crate) fn label(self) -> &'static str {
        match self {
            UiSize::Tiny => "Tiny",
            UiSize::Small => "Small",
            UiSize::Default => "Default",
            UiSize::Large => "Large",
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            UiSize::Tiny => "tiny",
            UiSize::Small => "small",
            UiSize::Default => "default",
            UiSize::Large => "large",
        }
    }

    pub(crate) fn scale(self) -> f32 {
        match self {
            UiSize::Tiny => 0.7,
            UiSize::Small => 0.85,
            UiSize::Default => 1.0,
            UiSize::Large => 1.25,
        }
    }

    pub(crate) fn from_key(s: &str) -> UiSize {
        match s {
            "tiny" => UiSize::Tiny,
            "small" => UiSize::Small,
            "large" => UiSize::Large,
            _ => UiSize::Default,
        }
    }
}

pub(crate) struct Prefs {
    pub(crate) theme: String,
    pub(crate) ui_size: UiSize,
    pub(crate) banner_always: bool,
    pub(crate) backups_on: bool,
    pub(crate) autodetect: Option<bool>, // None = not asked yet
    pub(crate) pics_terms: bool,
}

impl Prefs {
    pub(crate) fn path() -> PathBuf {
        paths::data_dir().join("settings.txt")
    }

    pub(crate) fn load() -> Self {
        let mut s = Prefs {
            theme: "Dark".into(),
            ui_size: UiSize::Default,
            banner_always: false,
            backups_on: true,
            autodetect: None,
            pics_terms: false,
        };
        if let Ok(t) = save::read_capped(&Self::path(), 65_536) {
            for l in t.lines() {
                if let Some((k, v)) = l.split_once('=') {
                    let v = v.trim();
                    match k.trim() {
                        "theme" => s.theme = v.to_string(),
                        "ui_size" => s.ui_size = UiSize::from_key(v),
                        "banner_always" => s.banner_always = v == "true",
                        "backups" => s.backups_on = v != "false",
                        "pics_terms" => s.pics_terms = v == "yes",
                        "autodetect" => {
                            s.autodetect = match v {
                                "yes" => Some(true),
                                "no" => Some(false),
                                _ => None,
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        s
    }

    pub(crate) fn store(&self) {
        let ad = match self.autodetect {
            Some(true) => "yes",
            Some(false) => "no",
            None => "ask",
        };
        let _ = fs::create_dir_all(paths::data_dir());
        let _ = fs::write(
            Self::path(),
            format!(
                "theme={}\nui_size={}\nbanner_always={}\nbackups={}\nautodetect={}\npics_terms={}\n",
                self.theme,
                self.ui_size.key(),
                self.banner_always,
                self.backups_on,
                ad,
                if self.pics_terms { "yes" } else { "no" }
            ),
        );
    }
}
