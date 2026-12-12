// SPDX-License-Identifier: GPL-3.0-or-later
//! Save-file model, backups and diffing.

use anyhow::{anyhow, Context, Result};
use std::borrow::Cow;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::paths::data_dir;

pub const KEEP_SNAPSHOTS: usize = 25;
/// Upper bound for any save/backup file we are willing to load (real saves are ~1-15 MB).
pub const MAX_SAVE_BYTES: u64 = 128 * 1024 * 1024;

/// Reads a UTF-8 text file but refuses anything larger than `max` bytes.
pub fn read_capped(path: &Path, max: u64) -> Result<String> {
    use std::io::Read;
    let f = fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut s = String::new();
    f.take(max + 1)
        .read_to_string(&mut s)
        .with_context(|| format!("reading {}", path.display()))?;
    if s.len() as u64 > max {
        return Err(anyhow!("{} is larger than the allowed {} bytes", path.display(), max));
    }
    Ok(s)
}

pub(crate) fn read_bytes_capped(path: &Path, max: u64) -> Result<Vec<u8>> {
    use std::io::Read;
    let f = fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut v = Vec::new();
    f.take(max + 1)
        .read_to_end(&mut v)
        .with_context(|| format!("reading {}", path.display()))?;
    if v.len() as u64 > max {
        return Err(anyhow!("{} is larger than the allowed {} bytes", path.display(), max));
    }
    Ok(v)
}
const INTEREST_ARRAYS: [&str; 4] = [
    "finanzenMonat",
    "finanzenMonatLast",
    "finanzenJahr",
    "finanzenJahrLast",
];
const INTEREST_IDX: usize = 11;
pub const ACH_KEY: &str = "achivements"; // sic - the game's own spelling

#[derive(Clone, Copy)]
pub struct Strides {
    pub n: usize,
    pub f: usize,
    pub p: usize,
}

pub struct Save {
    pub path: PathBuf,
    pub root: Value,
    pub dirty: bool,
    pub backups_on: bool,
}

impl Save {
    pub fn parse(text: &str) -> Result<Value> {
        let masked = mask_non_finite(text.trim_start_matches('\u{feff}'));
        let root: Value = serde_json::from_str(&masked)
            .context("not valid JSON - is this an MGT2 save?")?;
        if root.get("globals_long").is_none() || root.get("globals_int").is_none() {
            return Err(anyhow!("missing globals arrays - unsupported save"));
        }
        Ok(root)
    }

    /// Loads a save and makes sure the untouched original is backed up (first time only).
    pub fn load(path: PathBuf, backups_on: bool) -> Result<(Self, String)> {
        let text = read_capped(&path, MAX_SAVE_BYTES)?;
        let root = Self::parse(&text)?;
        let note = if !backups_on {
            "Backups are turned off.".to_string()
        } else {
            match ensure_original(&path) {
                Ok(true) => "Original backed up (first time this file was opened).".to_string(),
                Ok(false) => "Original backup already exists.".to_string(),
                Err(e) => format!("WARNING: could not back up original: {e:#}"),
            }
        };
        Ok((Save { path, root, dirty: false, backups_on }, note))
    }

    fn arr(&self, key: &str) -> Option<&Vec<Value>> {
        self.root.get(key)?.get("value")?.as_array()
    }

    pub fn slot(&self, key: &str, idx: usize) -> Option<&Value> {
        self.arr(key)?.get(idx)
    }

    pub fn int(&self, key: &str, idx: usize) -> Option<i64> {
        self.slot(key, idx)?.as_i64()
    }

    pub fn text(&self, key: &str, idx: usize) -> String {
        self.slot(key, idx)
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string()
    }

    pub fn flag(&self, key: &str, idx: usize) -> bool {
        self.slot(key, idx).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn len(&self, key: &str) -> usize {
        self.arr(key).map(|a| a.len()).unwrap_or(0)
    }

    fn slot_mut(&mut self, key: &str, idx: usize) -> Result<&mut Value> {
        self.root
            .get_mut(key)
            .and_then(|k| k.get_mut("value"))
            .and_then(|a| a.get_mut(idx))
            .ok_or_else(|| anyhow!("slot {key}[{idx}] not found"))
    }

    pub fn set_int(&mut self, key: &str, idx: usize, v: i64) -> Result<()> {
        *self.slot_mut(key, idx)? = Value::from(v);
        self.dirty = true;
        Ok(())
    }

    pub fn set_text(&mut self, key: &str, idx: usize, s: &str) -> Result<()> {
        *self.slot_mut(key, idx)? = Value::String(s.to_string());
        self.dirty = true;
        Ok(())
    }

    pub fn set_flag(&mut self, key: &str, idx: usize, v: bool) -> Result<()> {
        *self.slot_mut(key, idx)? = Value::from(v);
        self.dirty = true;
        Ok(())
    }

    /// Total fans = sum of the per-genre fan counters (confirmed against an in-game screenshot).
    pub fn fans_total(&self) -> i64 {
        self.arr("genres_FANS")
            .map(|a| a.iter().filter_map(Value::as_i64).sum())
            .unwrap_or(0)
    }

    /// Sets the total by scaling the genre counters proportionally (even split if all are zero).
    pub fn set_fans_total(&mut self, target: i64) -> Result<()> {
        let old: Vec<i64> = self
            .arr("genres_FANS")
            .context("genres_FANS not found")?
            .iter()
            .map(|v| v.as_i64().unwrap_or(0))
            .collect();
        let n = old.len();
        if n == 0 {
            return Err(anyhow!("genres_FANS is empty"));
        }
        let target = target.clamp(0, i32::MAX as i64) as i128;
        let total: i128 = old.iter().map(|&x| x as i128).sum();
        let mut new: Vec<i64> = if total > 0 {
            old.iter()
                .map(|&x| ((x as i128 * target) / total) as i64)
                .collect()
        } else {
            vec![(target / n as i128) as i64; n]
        };
        let mut rem = target - new.iter().map(|&x| x as i128).sum::<i128>();
        let mut i = 0;
        while rem > 0 && i < n * 4 {
            new[i % n] += 1;
            rem -= 1;
            i += 1;
        }
        for (i, v) in new.iter().enumerate() {
            self.set_int("genres_FANS", i, *v)?;
        }
        Ok(())
    }

    /// Resets the loan balance and the interest bookkeeping (fixes the old overflow bug).
    pub fn fix_loan(&mut self) -> Result<()> {
        self.set_int("globals_long", 1, 0)?;
        for k in INTEREST_ARRAYS {
            self.set_int(k, INTEREST_IDX, 0)?;
        }
        Ok(())
    }


    pub fn float(&self, key: &str, idx: usize) -> Option<f64> {
        self.slot(key, idx)?.as_f64()
    }

    pub fn set_float(&mut self, key: &str, idx: usize, v: f64) -> Result<()> {
        let n = serde_json::Number::from_f64(v).ok_or_else(|| anyhow!("not a finite number"))?;
        *self.slot_mut(key, idx)? = Value::Number(n);
        self.dirty = true;
        Ok(())
    }

    /// Staff record layout (current build): per person 24 floats (index 3 = motivation,
    /// 4..=11 = the eight skills) and 40 perk flags; one name string each.
    pub fn staff_strides(&self) -> Option<Strides> {
        let n = self.root.get("anzCharacter")?.get("value")?.as_u64()? as usize;
        if n == 0 {
            return None;
        }
        let f = self.len("characters_F") / n;
        let p = self.len("characters_perks") / n;
        if f < 12 || p == 0 || self.len("characters_S") < n {
            return None;
        }
        Some(Strides { n, f, p })
    }

    /// Snapshot the current file, then write. Returns the backup folder.
    pub fn write(&mut self) -> Result<PathBuf> {
        if self.backups_on {
            ensure_original(&self.path).context("backing up original")?;
            snapshot(&self.path, "save").context("making pre-save snapshot")?;
        }
        let out = serialize(&self.root)?;
        // Redundancy: only replace the real file if what we are about to write can be read back.
        Self::parse(&out).context("internal check failed - refusing to overwrite your save")?;
        atomic_write(&self.path, out.as_bytes())?;
        self.dirty = false;
        Ok(backup_dir(&self.path))
    }
}

/// The game writes a newline after every top-level value; we mimic that layout.
fn serialize(root: &Value) -> Result<String> {
    let obj = root.as_object().context("save root is not an object")?;
    let mut out = String::from("{");
    for (i, (k, v)) in obj.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&serde_json::to_string(k)?);
        out.push(':');
        out.push_str(&serde_json::to_string(v)?);
        out.push('\n');
    }
    out.push('}');
    Ok(unmask_non_finite(out))
}

const NAN_MASK: &str = "\"@@NaN@@\"";
const INF_MASK: &str = "\"@@Inf@@\"";
const NEG_INF_MASK: &str = "\"@@-Inf@@\"";

/// The game's own JSON writer can emit bare NaN / Infinity values, which strict JSON parsers
/// reject. Swap them for sentinel strings before parsing (outside of quoted text only) and
/// swap them back when writing, so such saves load and round-trip unchanged.
fn mask_non_finite(text: &str) -> Cow<'_, str> {
    if !(text.contains("NaN") || text.contains("Infinity")) {
        return Cow::Borrowed(text);
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len() + 64);
    let (mut i, mut last, mut in_str) = (0usize, 0usize, false);
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
                i = (i + 2).min(bytes.len());
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        let rest = &bytes[i..];
        if b == b'"' {
            in_str = true;
            i += 1;
        } else if b == b'-' && rest.starts_with(b"-Infinity") {
            out.push_str(&text[last..i]);
            out.push_str(NEG_INF_MASK);
            i += 9;
            last = i;
        } else if b == b'I' && rest.starts_with(b"Infinity") {
            out.push_str(&text[last..i]);
            out.push_str(INF_MASK);
            i += 8;
            last = i;
        } else if b == b'N' && rest.starts_with(b"NaN") {
            out.push_str(&text[last..i]);
            out.push_str(NAN_MASK);
            i += 3;
            last = i;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[last..]);
    Cow::Owned(out)
}

fn unmask_non_finite(s: String) -> String {
    if !s.contains("@@") {
        return s;
    }
    s.replace(NAN_MASK, "NaN")
        .replace(NEG_INF_MASK, "-Infinity")
        .replace(INF_MASK, "Infinity")
}

pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        use std::io::Write;
        let mut f = fs::File::create(&tmp).context("creating temp file")?;
        f.write_all(bytes).context("writing temp file")?;
        f.sync_all().context("flushing temp file")?;
    }
    fs::rename(&tmp, path).context("replacing save file")?;
    Ok(())
}

// ---------------------------------------------------------------- backups

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// <data dir>/backups/<file name>-<hash of full path>/
pub fn backup_dir(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_else(|| "save".into());
    let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let h = fnv(full.to_string_lossy().as_bytes()) & 0xffff_ffff;
    data_dir().join("backups").join(format!("{name}-{h:08x}"))
}

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Copies the file to original.sav if that does not exist yet. Ok(true) = created now.
pub fn ensure_original(path: &Path) -> Result<bool> {
    let dir = backup_dir(path);
    fs::create_dir_all(&dir)?;
    let orig = dir.join("original.sav");
    if orig.exists() {
        return Ok(false);
    }
    fs::copy(path, &orig)?;
    Ok(true)
}

pub fn snapshot(path: &Path, tag: &str) -> Result<PathBuf> {
    let dir = backup_dir(path);
    fs::create_dir_all(&dir)?;
    let secs = now_secs();
    let mut dest = dir.join(format!("{secs}-{tag}.sav"));
    let mut n = 1;
    while dest.exists() {
        dest = dir.join(format!("{secs}-{tag}{n}.sav"));
        n += 1;
    }
    fs::copy(path, &dest)?;
    prune(&dir);
    Ok(dest)
}

fn prune(dir: &Path) {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.file_name().map(|n| n != "original.sav").unwrap_or(false))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    while v.len() > KEEP_SNAPSHOTS {
        let old = v.remove(0);
        let _ = fs::remove_file(old);
    }
}

pub struct Backup {
    pub path: PathBuf,
    pub secs: i64,
    pub tag: String,
}

/// Original first, then newest to oldest.
pub fn list_backups(path: &Path) -> Vec<Backup> {
    let dir = backup_dir(path);
    let mut v: Vec<Backup> = fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let p = e.path();
                    let stem = p.file_stem()?.to_string_lossy().into_owned();
                    if p.extension()? != "sav" {
                        return None;
                    }
                    if stem == "original" {
                        let secs = e
                            .metadata()
                            .and_then(|m| m.modified())
                            .ok()
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map(|d| d.as_secs() as i64)
                            .unwrap_or(0);
                        return Some(Backup { path: p, secs, tag: "original".into() });
                    }
                    let (a, b) = stem.split_once('-')?;
                    let secs: i64 = a.parse().ok()?;
                    Some(Backup { path: p, secs, tag: b.trim_end_matches(char::is_numeric).to_string() })
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| {
        (b.tag == "original")
            .cmp(&(a.tag == "original"))
            .then(b.secs.cmp(&a.secs))
    });
    v
}

pub fn restore(path: &Path, backup: &Path) -> Result<()> {
    if path.exists() {
        snapshot(path, "prerestore").context("snapshotting current file before restore")?;
    }
    let bytes = read_bytes_capped(backup, MAX_SAVE_BYTES).context("reading backup")?;
    atomic_write(path, &bytes)
}

/// Unix seconds -> "YYYY-MM-DD HH:MM:SS UTC" (Howard Hinnant's civil-from-days).
pub fn fmt_time(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, mi, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02} UTC")
}

// ---------------------------------------------------------------- diffing

/// Lists slots that differ between two saves, for the given arrays (reverse-engineering helper).
pub fn diff(base: &Value, cur: &Value, keys: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for key in keys {
        let get = |v: &Value| -> Option<Vec<Value>> {
            v.get(*key)?.get("value")?.as_array().cloned()
        };
        if let (Some(a), Some(b)) = (get(base), get(cur)) {
            for i in 0..a.len().min(b.len()) {
                if a[i] != b[i] {
                    out.push(format!("{key}[{i}]:  {}  ->  {}", a[i], b[i]));
                    if out.len() >= 1000 {
                        return out;
                    }
                }
            }
        }
    }
    out
}

/// Removes every backup this editor ever made (the whole backups folder).
pub fn delete_all_backups() -> Result<()> {
    let dir = data_dir().join("backups");
    // Safety net: only ever delete the folder this editor itself created.
    let name_ok = dir.file_name().map(|n| n == "backups").unwrap_or(false)
        && dir
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n == "mgt2-editor")
            .unwrap_or(false);
    if !name_ok {
        return Err(anyhow!("refusing to delete an unexpected folder"));
    }
    if dir.exists() {
        fs::remove_dir_all(&dir).context("deleting the backup folder")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_finite_values_round_trip() -> Result<()> {
        let text = r#"{"x":{"value":[1.5,NaN,-Infinity,Infinity,"NaN stays text"]}}"#;
        let masked = mask_non_finite(text);
        let v: Value = serde_json::from_str(&masked)?;
        let out = unmask_non_finite(serde_json::to_string(&v)?);
        assert!(out.contains(",NaN,"));
        assert!(out.contains("-Infinity"));
        assert!(out.contains("\"NaN stays text\""));
        assert!(!out.contains("@@"));
        Ok(())
    }

    #[test]
    fn plain_json_is_left_alone() {
        let text = r#"{"a":[1,2,3]}"#;
        assert!(matches!(mask_non_finite(text), Cow::Borrowed(_)));
    }

    #[test]
    fn time_formatting_is_sane() {
        assert_eq!(fmt_time(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(fmt_time(86_400), "1970-01-02 00:00:00 UTC");
    }
}
