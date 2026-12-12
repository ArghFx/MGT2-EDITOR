// SPDX-License-Identifier: GPL-3.0-or-later
//! Picture packs (.mgtpack): a tiny container for the user's own PNGs, keyed by picture slot.
//!
//! Our own format on purpose (no zip library): every length is bounds-checked, slot paths must
//! match a strict pattern, every picture is decoded and re-drawn into a clean PNG (which drops
//! any hidden extra data), and anything that fails is copied to the "Shame Corner" quarantine
//! folder - never opened or run.

use super::{catalog::CATS, ops};
use crate::{paths, save};
use anyhow::{anyhow, Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) const EXT: &str = "mgtpack";
const MAGIC: &[u8; 8] = b"MGT2PACK";
const VERSION: u8 = 1;
const MAX_ENTRIES: usize = 4096;
const MAX_PNG: usize = 8 * 1024 * 1024;
const MAX_PACK: u64 = 256 * 1024 * 1024;
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

pub(super) struct ImportReport {
    pub(super) applied: usize,
    pub(super) rejected: usize,
    pub(super) quarantined: bool,
}

fn is_png_name(f: &str) -> bool {
    f.len() > 4 && f.to_ascii_lowercase().ends_with(".png")
}

fn clean_part(p: &str) -> bool {
    !p.is_empty()
        && p != "."
        && p != ".."
        && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// Only `<category folder>/<name>.png` or `Screenshots-style/<digits>/<name>.png` are accepted.
fn valid_slot(rel: &str) -> bool {
    if rel.is_empty() || rel.len() > 128 {
        return false;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    if !parts.iter().all(|p| clean_part(p)) {
        return false;
    }
    match parts.as_slice() {
        [dir, file] => CATS.iter().any(|c| c.dir == *dir && !c.nested) && is_png_name(file),
        [dir, sub, file] => {
            CATS.iter().any(|c| c.dir == *dir && c.nested)
                && sub.chars().all(|c| c.is_ascii_digit())
                && is_png_name(file)
        }
        _ => false,
    }
}

struct Cur<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.i.checked_add(n)?;
        let s = self.b.get(self.i..end)?;
        self.i = end;
        Some(s)
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
}

fn parse(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let damaged = || anyhow!("this pack is damaged or is not a picture pack");
    let mut c = Cur { b: bytes, i: 0 };
    if c.take(8) != Some(&MAGIC[..]) {
        return Err(anyhow!("this is not a picture pack"));
    }
    let version = c.take(1).and_then(|v| v.first().copied()).ok_or_else(damaged)?;
    if version != VERSION {
        return Err(anyhow!("this pack was made by a different version"));
    }
    let count = c.u32().ok_or_else(damaged)? as usize;
    if count > MAX_ENTRIES {
        return Err(anyhow!("this pack has too many pictures"));
    }
    let mut out = Vec::with_capacity(count.min(256));
    for _ in 0..count {
        let plen = c.u16().ok_or_else(damaged)? as usize;
        if plen > 128 {
            return Err(damaged());
        }
        let path = String::from_utf8_lossy(c.take(plen).ok_or_else(damaged)?).into_owned();
        let dlen = c.u32().ok_or_else(damaged)? as usize;
        if dlen > MAX_PNG {
            return Err(anyhow!("a picture in this pack is too large"));
        }
        let data = c.take(dlen).ok_or_else(damaged)?.to_vec();
        out.push((path, data));
    }
    if c.i != bytes.len() {
        return Err(anyhow!("this pack has unexpected extra data"));
    }
    Ok(out)
}

/// Writes every picture that differs from its saved original into a pack file.
pub(super) fn export(root: &Path, dest: &Path) -> Result<usize> {
    let base = ops::originals_dir();
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut stack = vec![base.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if !p.is_file() {
                continue;
            }
            let Ok(rel) = p.strip_prefix(&base) else { continue };
            let rel_s = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            if !valid_slot(&rel_s) {
                continue;
            }
            let target = root.join(rel);
            if ops::check_target(root, &target).is_err() {
                continue;
            }
            let (Ok(cur), Ok(orig)) = (fs::read(&target), fs::read(&p)) else { continue };
            if cur == orig || cur.len() > MAX_PNG || !cur.starts_with(PNG_MAGIC) {
                continue;
            }
            entries.push((rel_s, cur));
            if entries.len() >= MAX_ENTRIES {
                break;
            }
        }
    }
    if entries.is_empty() {
        return Err(anyhow!(
            "no changed pictures were found (the editor compares against the originals it saved)"
        ));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut buf: Vec<u8> = Vec::new();
    buf.extend_from_slice(MAGIC);
    buf.push(VERSION);
    buf.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (p, d) in &entries {
        buf.extend_from_slice(&(p.len() as u16).to_le_bytes());
        buf.extend_from_slice(p.as_bytes());
        buf.extend_from_slice(&(d.len() as u32).to_le_bytes());
        buf.extend_from_slice(d);
    }
    save::atomic_write(dest, &buf).context("writing the pack")?;
    Ok(entries.len())
}

/// Applies a pack. Every picture is validated, decoded and re-drawn to the target's size.
pub(super) fn import(root: &Path, pack: &Path, backups_on: bool) -> Result<ImportReport> {
    let bytes = save::read_bytes_capped(pack, MAX_PACK)?;
    let entries = match parse(&bytes) {
        Ok(e) => e,
        Err(e) => {
            let note = if quarantine(pack).is_ok() {
                " A copy was put in the Shame Corner."
            } else {
                ""
            };
            return Err(anyhow!("{e:#}.{note}"));
        }
    };
    let (mut applied, mut rejected) = (0usize, 0usize);
    for (rel, data) in entries {
        if !valid_slot(&rel) || !data.starts_with(PNG_MAGIC) {
            rejected += 1;
            continue;
        }
        let target = root.join(&rel);
        let Ok(img) = ops::decode_png_bytes(&data) else {
            rejected += 1;
            continue;
        };
        match ops::apply(root, &target, &img, false, backups_on) {
            Ok(()) => applied += 1,
            Err(_) => rejected += 1,
        }
    }
    let quarantined = rejected > 0 && quarantine(pack).is_ok();
    Ok(ImportReport { applied, rejected, quarantined })
}

// ------------------------------------------------------------------ Shame Corner

fn shame_dir() -> PathBuf {
    paths::data_dir().join("shame-corner")
}

/// Keeps a copy of a rejected file (renamed, never opened) so the user's own file is untouched.
fn quarantine(p: &Path) -> Result<PathBuf> {
    let meta = fs::metadata(p).context("reading the file")?;
    if meta.len() > MAX_PACK {
        return Err(anyhow!("too large to keep"));
    }
    let dir = shame_dir();
    fs::create_dir_all(&dir).context("creating the Shame Corner")?;
    let name: String = p
        .file_name()
        .map(|n| {
            n.to_string_lossy()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
                .take(60)
                .collect()
        })
        .unwrap_or_default();
    let name = if name.is_empty() { "unnamed".to_string() } else { name };
    let dest = dir.join(format!("{}-{}.quarantined", save::now_secs(), name));
    fs::copy(p, &dest).context("copying to the Shame Corner")?;
    Ok(dest)
}

pub(super) fn shame_count() -> usize {
    fs::read_dir(shame_dir())
        .map(|rd| rd.filter_map(|e| e.ok()).filter(|e| e.path().is_file()).count())
        .unwrap_or(0)
}

pub(super) fn empty_shame() -> usize {
    let mut n = 0usize;
    if let Ok(rd) = fs::read_dir(shame_dir()) {
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if p.is_file() && fs::remove_file(&p).is_ok() {
                n += 1;
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_paths_are_strict() {
        assert!(valid_slot("CompanyLogos/11.png"));
        assert!(valid_slot("Screenshots/3/12.png"));
        assert!(!valid_slot("../etc/passwd"));
        assert!(!valid_slot("CompanyLogos/../x.png"));
        assert!(!valid_slot("Screenshots/a/1.png"));
        assert!(!valid_slot("CompanyLogos\\11.png"));
        assert!(!valid_slot("Unknown/1.png"));
        assert!(!valid_slot(""));
    }

    #[test]
    fn garbage_is_rejected() {
        assert!(parse(b"").is_err());
        assert!(parse(b"MGT2PACK").is_err());
        assert!(parse(b"PK\x03\x04 this is a zip, not a pack").is_err());
        let mut huge_count = Vec::new();
        huge_count.extend_from_slice(b"MGT2PACK");
        huge_count.push(1);
        huge_count.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&huge_count).is_err());
    }
}
