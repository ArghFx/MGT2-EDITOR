// SPDX-License-Identifier: GPL-3.0-or-later
//! Safe picture operations: decoding with limits, resizing, backing up and replacing files.

use crate::paths;
use anyhow::{anyhow, Context, Result};
use eframe::egui;
use image::{imageops::FilterType, DynamicImage, ImageFormat, ImageReader, Limits, RgbaImage};
use std::{fs, path::{Path, PathBuf}};

const MAX_SOURCE_DIM: u32 = 8192;
const MAX_TARGET_DIM: u32 = 4096;
pub(super) const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;


pub(super) fn load_limited(path: &Path, max_bytes: u64) -> Result<DynamicImage> {
    let meta = fs::metadata(path).with_context(|| format!("opening {}", path.display()))?;
    if meta.len() > max_bytes {
        return Err(anyhow!("that file is larger than {} MB", max_bytes / (1024 * 1024)));
    }
    let mut reader = ImageReader::open(path)
        .with_context(|| format!("opening {}", path.display()))?
        .with_guessed_format()
        .context("could not read the file")?;
    let mut lim = Limits::default();
    lim.max_image_width = Some(MAX_SOURCE_DIM);
    lim.max_image_height = Some(MAX_SOURCE_DIM);
    lim.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(lim);
    reader
        .decode()
        .map_err(|e| anyhow!("could not read that picture: {e}"))
}

pub(super) fn to_color_image(img: &DynamicImage) -> egui::ColorImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw())
}

pub(super) fn render(src: &DynamicImage, w: u32, h: u32, fit_pad: bool) -> RgbaImage {
    if fit_pad {
        let fitted = src.resize(w, h, FilterType::Lanczos3).to_rgba8();
        let mut canvas = RgbaImage::new(w, h);
        let x = (w.saturating_sub(fitted.width()) / 2) as i64;
        let y = (h.saturating_sub(fitted.height()) / 2) as i64;
        image::imageops::overlay(&mut canvas, &fitted, x, y);
        canvas
    } else {
        src.resize_to_fill(w, h, FilterType::Lanczos3).to_rgba8()
    }
}


pub(super) fn check_target(root: &Path, target: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(target).context("the picture no longer exists")?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(anyhow!("refusing to touch something that is not a normal file"));
    }
    let r = root.canonicalize().context("the pictures folder is not available")?;
    let t = target.canonicalize().context("the picture no longer exists")?;
    if !t.starts_with(&r) {
        return Err(anyhow!("that file is outside the pictures folder"));
    }
    if !t.extension().map(|x| x.eq_ignore_ascii_case("png")).unwrap_or(false) {
        return Err(anyhow!("only .png pictures can be replaced"));
    }
    Ok(())
}

pub(super) fn originals_dir() -> PathBuf {
    paths::data_dir().join("picture-originals")
}

pub(super) fn backup_original(root: &Path, target: &Path) -> Result<()> {
    let rel = target
        .strip_prefix(root)
        .map_err(|_| anyhow!("that file is outside the pictures folder"))?;
    let dest = originals_dir().join(rel);
    if dest.exists() {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).context("creating the backup folder")?;
    }
    fs::copy(target, &dest).context("backing up the original picture")?;
    Ok(())
}

pub(super) fn apply(root: &Path, target: &Path, src: &DynamicImage, fit_pad: bool, backups_on: bool) -> Result<()> {
    check_target(root, target)?;
    let (w, h) = image::image_dimensions(target).context("could not read the current picture size")?;
    if w == 0 || h == 0 || w > MAX_TARGET_DIM || h > MAX_TARGET_DIM {
        return Err(anyhow!("unexpected picture size"));
    }
    if backups_on {
        backup_original(root, target)?;
    }
    let out = render(src, w, h, fit_pad);
    let mut tmp = target.as_os_str().to_owned();
    tmp.push(".mgt2tmp");
    let tmp = PathBuf::from(tmp);
    out.save_with_format(&tmp, ImageFormat::Png)
        .context("writing the new picture")?;
    fs::rename(&tmp, target).context("replacing the picture (is the game running?)")?;
    Ok(())
}

pub(super) fn restore_one(root: &Path, target: &Path) -> Result<()> {
    check_target(root, target)?;
    let rel = target
        .strip_prefix(root)
        .map_err(|_| anyhow!("that file is outside the pictures folder"))?;
    let src = originals_dir().join(rel);
    if !src.is_file() {
        return Err(anyhow!("there is no saved original for this picture"));
    }
    fs::copy(&src, target).context("restoring the picture (is the game running?)")?;
    Ok(())
}

pub(super) fn restore_all(root: &Path) -> Result<usize> {
    let base = originals_dir();
    let mut stack = vec![base.clone()];
    let mut count = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.is_file() {
                if let Ok(rel) = p.strip_prefix(&base) {
                    let dest = root.join(rel);
                    if check_target(root, &dest).is_ok() && fs::copy(&p, &dest).is_ok() {
                        count += 1;
                    }
                }
            }
        }
    }
    Ok(count)
}


/// Decodes PNG bytes (from a pack) with strict size limits.
pub(super) fn decode_png_bytes(data: &[u8]) -> Result<DynamicImage> {
    let mut reader = ImageReader::with_format(std::io::Cursor::new(data), ImageFormat::Png);
    let mut lim = Limits::default();
    lim.max_image_width = Some(MAX_TARGET_DIM);
    lim.max_image_height = Some(MAX_TARGET_DIM);
    lim.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(lim);
    reader.decode().map_err(|e| anyhow!("could not read a picture in the pack: {e}"))
}
