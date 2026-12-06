// SPDX-License-Identifier: GPL-3.0-or-later
//! Finding the game's save folders (Windows, Linux/Proton, macOS).

use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// Steam App ID of MGT2 (as shown in its Steam store URL).
pub const APP_ID: &str = "1342330";

pub struct Found {
    pub label: String,
    pub dir: PathBuf,
}

pub fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// Where this tool keeps its own data (settings + backups). Never inside the game's folder.
pub fn data_dir() -> PathBuf {
    let base = if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home_dir().map(|h| h.join("Library/Application Support"))
    } else {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home_dir().map(|h| h.join(".local/share")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join("mgt2-editor")
}

fn game_subdir(base: PathBuf) -> PathBuf {
    base.join("Eggcode").join("Mad Games Tycoon 2")
}

fn push_unique(out: &mut Vec<Found>, label: String, dir: PathBuf) {
    if dir.is_dir() && !out.iter().any(|f| f.dir == dir) {
        out.push(Found { label, dir });
    }
}

pub fn steam_roots() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    if let Some(home) = home_dir() {
        v.push(home.join(".local/share/Steam"));
        v.push(home.join(".steam/steam"));
        v.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
        v.push(home.join("Library/Application Support/Steam"));
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(pf) = env::var_os(var) {
            v.push(PathBuf::from(pf).join("Steam"));
        }
    }
    v.into_iter().filter(|p| p.is_dir()).collect()
}

/// A Steam root plus every extra library listed in libraryfolders.vdf.
pub fn library_paths(root: &Path) -> Vec<PathBuf> {
    let mut v = vec![root.to_path_buf()];
    if let Ok(t) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
        for line in t.lines() {
            let l = line.trim();
            if l.starts_with("\"path\"") {
                // "path"   "/mnt/games/SteamLibrary"
                let parts: Vec<&str> = l.split('"').collect();
                if parts.len() >= 4 {
                    v.push(PathBuf::from(parts[3].replace("\\\\", "\\")));
                }
            }
        }
    }
    v
}

pub fn find_save_dirs() -> Vec<Found> {
    let mut out = Vec::new();

    // Windows: saves live in LocalLow, regardless of which Steam library the game is installed in.
    if let Some(up) = env::var_os("USERPROFILE") {
        let d = game_subdir(PathBuf::from(up).join("AppData").join("LocalLow"));
        push_unique(&mut out, "Windows (AppData/LocalLow)".into(), d);
    }

    // macOS
    if let Some(h) = home_dir() {
        let d = game_subdir(h.join("Library/Application Support"));
        push_unique(&mut out, "macOS (Application Support)".into(), d);
    }

    // Linux (Proton): search every Steam library for this app's Wine prefix.
    for root in steam_roots() {
        for lib in library_paths(&root) {
            let d = game_subdir(
                lib.join("steamapps/compatdata")
                    .join(APP_ID)
                    .join("pfx/drive_c/users/steamuser/AppData/LocalLow"),
            );
            push_unique(&mut out, format!("Steam/Proton ({})", lib.display()), d);
        }
    }
    out
}

/// Only files named savegame<N>.sav (N = 0 is the autosave), sorted by N.
pub fn list_saves(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .map(|n| {
                            let n = n.to_string_lossy().to_lowercase();
                            n.starts_with("savegame") && n.ends_with(".sav")
                        })
                        .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|p| {
        p.file_name()
            .map(|n| {
                n.to_string_lossy()
                    .chars()
                    .filter(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u32>()
                    .unwrap_or(u32::MAX)
            })
            .unwrap_or(u32::MAX)
    });
    v
}
