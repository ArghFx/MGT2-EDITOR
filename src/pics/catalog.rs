// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the game keeps its pictures: categories, folder detection and listing.

use crate::paths;
use std::{fs, path::{Path, PathBuf}};

/// Folder names inside the game install (functional constants, needed to find the folder).
const GAME_DIR: &str = "Mad Games Tycoon 2";

pub(super) struct Cat {
    pub(super) name: &'static str,
    pub(super) dir: &'static str,
    pub(super) nested: bool,
    pub(super) hint: &'static str,
}

pub(super) static CATS: [Cat; 5] = [
    Cat { name: "Company logos", dir: "CompanyLogos", nested: false, hint: "Shows up while the game is running." },
    Cat { name: "Console icons", dir: "Icons_Hardware", nested: false, hint: "Shows up while the game is running." },
    Cat { name: "Platform icons", dir: "Icons_Platforms", nested: false, hint: "Not tested while the game is running - restart the game to be safe." },
    Cat { name: "Genre icons", dir: "Icons_Genres", nested: false, hint: "Does NOT update while the game is running - restart the game to see changes." },
    Cat { name: "Game pictures", dir: "Screenshots", nested: true, hint: "Shows up while the game is running, but the game picks its pictures at random, so yours may take a while to appear." },
];


pub(super) fn detect_roots() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for root in paths::steam_roots() {
        for lib in paths::library_paths(&root) {
            let p = lib
                .join("steamapps")
                .join("common")
                .join(GAME_DIR)
                .join(format!("{GAME_DIR}_Data"))
                .join("Extern");
            if p.is_dir() && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

pub(super) fn looks_valid(p: &Path) -> bool {
    p.join("CompanyLogos").is_dir() || p.join("Screenshots").is_dir() || p.join("Icons_Hardware").is_dir()
}

pub(super) fn nat_key(p: &Path) -> (u32, String) {
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    (stem.parse::<u32>().unwrap_or(u32::MAX), stem.to_lowercase())
}

pub(super) fn list_pngs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.extension().map(|x| x.eq_ignore_ascii_case("png")).unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|p| nat_key(p));
    v
}

pub(super) fn list_subs(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|s| (s.parse::<u32>().unwrap_or(u32::MAX), s.to_lowercase()));
    v
}

