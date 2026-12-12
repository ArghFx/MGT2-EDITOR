// SPDX-License-Identifier: GPL-3.0-or-later
//! Unofficial, fan-made save editor for MGT2. The three editions share this code:
//! Lite (plain, numbers only), Standard (full editing) and Creator (Standard + picture tools).
//! Contains no game assets or game text.

#![forbid(unsafe_code)]

mod app;
mod data;
mod labels;
mod paths;
mod pics;
mod prefs;
mod preset;
mod save;
mod terms;
mod theme;
mod views;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edition {
    Lite,
    Standard,
    Creator,
}

impl Edition {
    pub fn title(self) -> &'static str {
        match self {
            Edition::Lite => "MGT2 Save Editor Lite",
            Edition::Standard => "MGT2 Save Editor",
            Edition::Creator => "MGT2 Creator Edition",
        }
    }
}

pub use app::run;
