// SPDX-License-Identifier: GPL-3.0-or-later
//! Picture tools (Creator edition only).
//!
//! Replaces pictures inside the user's OWN game install with the user's OWN images, cropped or
//! padded to the size of the picture being replaced and converted to PNG. Nothing from the game
//! is copied into this program or its repository: sizes and file names are read from the user's
//! own folder at run time.

#[cfg(feature = "pics")]
mod real {
    use crate::{paths, theme::Palette};
    use anyhow::{anyhow, Context, Result};
    use eframe::egui::{self, RichText};
    use image::{imageops::FilterType, DynamicImage, ImageFormat, ImageReader, Limits, RgbaImage};
    use std::{
        collections::{HashMap, HashSet},
        fs,
        path::{Path, PathBuf},
    };

    /// Folder names inside the game install (functional constants, needed to find the folder).
    const GAME_DIR: &str = "Mad Games Tycoon 2";
    const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;
    const MAX_SOURCE_DIM: u32 = 8192;
    const MAX_TARGET_DIM: u32 = 4096;
    const THUMBS_PER_FRAME: usize = 8;

    struct Cat {
        name: &'static str,
        dir: &'static str,
        nested: bool,
        hint: &'static str,
    }

    static CATS: [Cat; 5] = [
        Cat { name: "Company logos", dir: "CompanyLogos", nested: false, hint: "Shows up while the game is running." },
        Cat { name: "Console icons", dir: "Icons_Hardware", nested: false, hint: "Shows up while the game is running." },
        Cat { name: "Platform icons", dir: "Icons_Platforms", nested: false, hint: "Not tested while the game is running - restart the game to be safe." },
        Cat { name: "Genre icons", dir: "Icons_Genres", nested: false, hint: "Does NOT update while the game is running - restart the game to see changes." },
        Cat { name: "Game pictures", dir: "Screenshots", nested: true, hint: "Shows up while the game is running, but the game picks its pictures at random, so yours may take a while to appear." },
    ];

    #[derive(Default)]
    pub struct PicsState {
        found: Vec<PathBuf>,
        scanned: bool,
        root: Option<PathBuf>,
        cat: usize,
        sub: usize,
        subs: Vec<String>,
        files: Vec<PathBuf>,
        listed_for: Option<(usize, usize)>,
        sel: Option<usize>,
        thumbs: HashMap<PathBuf, egui::TextureHandle>,
        failed: HashSet<PathBuf>,
        source: Option<(PathBuf, DynamicImage)>,
        fit_pad: bool,
        preview: Option<egui::TextureHandle>,
        preview_key: Option<(PathBuf, PathBuf, bool)>,
        confirm_all: bool,
        logo_ack: bool,
    }

    // ------------------------------------------------------------ discovery & listing

    fn detect_roots() -> Vec<PathBuf> {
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

    fn looks_valid(p: &Path) -> bool {
        p.join("CompanyLogos").is_dir() || p.join("Screenshots").is_dir() || p.join("Icons_Hardware").is_dir()
    }

    fn nat_key(p: &Path) -> (u32, String) {
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        (stem.parse::<u32>().unwrap_or(u32::MAX), stem.to_lowercase())
    }

    fn list_pngs(dir: &Path) -> Vec<PathBuf> {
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

    fn list_subs(dir: &Path) -> Vec<String> {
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

    // ------------------------------------------------------------ image handling

    fn load_limited(path: &Path, max_bytes: u64) -> Result<DynamicImage> {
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

    fn to_color_image(img: &DynamicImage) -> egui::ColorImage {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw())
    }

    fn render(src: &DynamicImage, w: u32, h: u32, fit_pad: bool) -> RgbaImage {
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

    // ------------------------------------------------------------ safe file operations

    fn check_target(root: &Path, target: &Path) -> Result<()> {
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

    fn originals_dir() -> PathBuf {
        paths::data_dir().join("picture-originals")
    }

    fn backup_original(root: &Path, target: &Path) -> Result<()> {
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

    fn apply(root: &Path, target: &Path, src: &DynamicImage, fit_pad: bool, backups_on: bool) -> Result<()> {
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

    fn restore_one(root: &Path, target: &Path) -> Result<()> {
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

    fn restore_all(root: &Path) -> Result<usize> {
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

    // ------------------------------------------------------------ UI

    pub fn ui(
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        st: &mut PicsState,
        pal: &Palette,
        backups_on: bool,
    ) -> Option<(String, bool)> {
        let mut msg: Option<(String, bool)> = None;
        if !st.scanned {
            st.found = detect_roots();
            st.scanned = true;
            if st.root.is_none() {
                st.root = st.found.first().cloned();
            }
        }

        ui.label(
            RichText::new(
                "Replace pictures in your own game folder with your own images. Only use pictures you \
                 have the right to use (see Help & settings, terms).",
            )
            .small()
            .weak(),
        );
        ui.add_space(4.0);

        let mut choose = false;
        let mut rescan = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Pictures folder");
            let cur = st
                .root
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "not found".to_string());
            egui::ComboBox::new("pics_root", "").selected_text(cur).show_ui(ui, |ui| {
                for p in st.found.clone() {
                    let sel = st.root.as_ref() == Some(&p);
                    if ui.selectable_label(sel, p.display().to_string()).clicked() {
                        st.root = Some(p);
                        st.listed_for = None;
                        st.thumbs.clear();
                        st.failed.clear();
                    }
                }
            });
            if ui.button("Choose folder...").clicked() {
                choose = true;
            }
            if ui.button("Re-scan").clicked() {
                rescan = true;
            }
        });
        if choose {
            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                if looks_valid(&d) {
                    st.root = Some(d);
                    st.listed_for = None;
                    st.thumbs.clear();
                    st.failed.clear();
                } else {
                    msg = Some((
                        "That folder does not look like the game's pictures folder (it should contain folders such as CompanyLogos and Screenshots).".to_string(),
                        false,
                    ));
                }
            }
        }
        if rescan {
            st.found = detect_roots();
            if st.root.is_none() {
                st.root = st.found.first().cloned();
            }
        }

        let Some(root) = st.root.clone() else {
            ui.add_space(10.0);
            ui.label(
                "The game's pictures folder was not found automatically. Use Choose folder... and pick \
                 the folder called Extern, inside the game's _Data folder.",
            );
            return msg;
        };

        // category row
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (i, c) in CATS.iter().enumerate() {
                if ui.selectable_label(st.cat == i, c.name).clicked() && st.cat != i {
                    st.cat = i;
                    st.sub = 0;
                    st.listed_for = None;
                    st.sel = None;
                }
            }
        });
        let cat = &CATS[st.cat.min(CATS.len() - 1)];
        ui.label(RichText::new(cat.hint).small().weak());
        if st.cat == 0 {
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Careful: replacing a company logo overwrites the game's own picture in its main \
                     files and changes it in every save that uses that logo. Changing logos is at your \
                     own risk. The editor keeps a copy of the original so you can put it back.",
                )
                .color(pal.bad),
            );
            ui.checkbox(&mut st.logo_ack, "I understand and accept this risk");
        }

        // (re)list files when the category/folder changed
        if st.listed_for != Some((st.cat, st.sub)) {
            st.subs = if cat.nested { list_subs(&root.join(cat.dir)) } else { Vec::new() };
            if st.sub >= st.subs.len().max(1) {
                st.sub = 0;
            }
            let sub_name = st.subs.get(st.sub).cloned();
            let mut dir = root.join(cat.dir);
            if let Some(s) = sub_name {
                dir = dir.join(s);
            }
            st.files = list_pngs(&dir);
            st.sel = None;
            st.listed_for = Some((st.cat, st.sub));
        }
        if cat.nested && !st.subs.is_empty() {
            ui.horizontal(|ui| {
                ui.label("Folder");
                let cur = st.subs.get(st.sub).cloned().unwrap_or_default();
                egui::ComboBox::new("pics_sub", "").selected_text(cur).show_ui(ui, |ui| {
                    for (i, s) in st.subs.clone().iter().enumerate() {
                        if ui.selectable_label(st.sub == i, s.as_str()).clicked() {
                            st.sub = i;
                            st.listed_for = None;
                        }
                    }
                });
            });
        }
        ui.separator();

        if st.files.is_empty() {
            ui.label("No .png pictures found here.");
            return msg;
        }

        let can_apply = st.cat != 0 || st.logo_ack;
        let total_w = ui.available_width().min(1100.0);
        let mut pending = false;
        let mut budget = THUMBS_PER_FRAME;
        ui.horizontal_top(|ui| {
            // ---- left: thumbnails ----
            ui.vertical(|ui| {
                ui.set_width(total_w * 0.55);
                ui.push_id("pics_grid", |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for i in 0..st.files.len() {
                                let path = st.files[i].clone();
                                if !st.thumbs.contains_key(&path) && !st.failed.contains(&path) {
                                    if budget > 0 {
                                        budget -= 1;
                                        match load_limited(&path, 8 * 1024 * 1024) {
                                            Ok(img) => {
                                                let t = img.thumbnail(128, 128);
                                                let tex = ctx.load_texture(
                                                    path.to_string_lossy().into_owned(),
                                                    to_color_image(&t),
                                                    egui::TextureOptions::LINEAR,
                                                );
                                                st.thumbs.insert(path.clone(), tex);
                                            }
                                            Err(_) => {
                                                st.failed.insert(path.clone());
                                            }
                                        }
                                    } else {
                                        pending = true;
                                    }
                                }
                                let name = path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                if let Some(tex) = st.thumbs.get(&path) {
                                    let s = tex.size_vec2();
                                    let k = (96.0 / s.x.max(s.y).max(1.0)).min(2.0);
                                    let img = egui::Image::new(tex)
                                        .fit_to_exact_size(egui::vec2(s.x * k, s.y * k));
                                    let resp = ui
                                        .add(egui::ImageButton::new(img).selected(st.sel == Some(i)))
                                        .on_hover_text(name);
                                    if resp.clicked() {
                                        st.sel = Some(i);
                                    }
                                } else if ui.button(name).clicked() {
                                    st.sel = Some(i);
                                }
                            }
                        });
                    });
                });
            });
            ui.separator();

            // ---- right: editor ----
            ui.vertical(|ui| {
                let Some(target) = st.sel.and_then(|i| st.files.get(i).cloned()) else {
                    ui.label("Click a picture on the left to replace it.");
                    return;
                };
                let name = target
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ui.label(RichText::new(name).strong().size(20.0));
                let dims = image::image_dimensions(&target).ok();
                if let Some((w, h)) = dims {
                    ui.label(RichText::new(format!("{w} x {h} pixels")).small().weak());
                }
                if let Some(tex) = st.thumbs.get(&target) {
                    let s = tex.size_vec2();
                    let k = (140.0 / s.x.max(s.y).max(1.0)).min(3.0);
                    ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(s.x * k, s.y * k)));
                }
                ui.add_space(6.0);
                if ui.button("Choose your picture...").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
                        .pick_file()
                    {
                        match load_limited(&p, MAX_SOURCE_BYTES) {
                            Ok(img) => {
                                st.source = Some((p, img));
                                st.preview_key = None;
                            }
                            Err(e) => msg = Some((format!("{e:#}"), false)),
                        }
                    }
                }
                if let (Some((spath, simg)), Some((w, h))) = (st.source.as_ref(), dims) {
                    let sname = spath
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    ui.label(
                        RichText::new(format!("Your picture: {sname} ({} x {})", simg.width(), simg.height()))
                            .small(),
                    );
                    if ui
                        .checkbox(&mut st.fit_pad, "Keep the whole picture (add see-through borders)")
                        .changed()
                    {
                        st.preview_key = None;
                    }
                    let key = (target.clone(), spath.clone(), st.fit_pad);
                    if st.preview_key.as_ref() != Some(&key) {
                        let out = render(simg, w, h, st.fit_pad);
                        let ci = egui::ColorImage::from_rgba_unmultiplied(
                            [w as usize, h as usize],
                            out.as_raw(),
                        );
                        st.preview = Some(ctx.load_texture("pics_preview", ci, egui::TextureOptions::LINEAR));
                        st.preview_key = Some(key);
                    }
                    if let Some(tex) = st.preview.as_ref() {
                        let s = tex.size_vec2();
                        let k = (140.0 / s.x.max(s.y).max(1.0)).min(3.0);
                        ui.label(RichText::new("Preview").small().weak());
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(s.x * k, s.y * k)));
                    }
                    ui.add_space(6.0);
                    let apply_btn = egui::Button::new(
                        RichText::new("Replace this picture")
                            .strong()
                            .color(crate::theme::on(pal.accent)),
                    )
                    .fill(pal.accent)
                    .min_size(egui::vec2(180.0, 34.0));
                    if ui.add_enabled(can_apply, apply_btn).clicked() {
                        match apply(&root, &target, simg, st.fit_pad, backups_on) {
                            Ok(()) => {
                                st.thumbs.remove(&target);
                                st.failed.remove(&target);
                                msg = Some((format!("Replaced {}", target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()), true));
                            }
                            Err(e) => msg = Some((format!("{e:#}"), false)),
                        }
                    }
                }
                ui.add_space(4.0);
                if ui.button("Put the original back").clicked() {
                    match restore_one(&root, &target) {
                        Ok(()) => {
                            st.thumbs.remove(&target);
                            st.failed.remove(&target);
                            msg = Some(("Original picture restored".to_string(), true));
                        }
                        Err(e) => msg = Some((format!("{e:#}"), false)),
                    }
                }
            });
        });
        if pending {
            ctx.request_repaint();
        }

        ui.add_space(8.0);
        ui.separator();
        ui.horizontal(|ui| {
            if st.confirm_all {
                ui.label("Put back every original picture you changed?");
                if ui.button("Yes, restore all").clicked() {
                    match restore_all(&root) {
                        Ok(n) => {
                            st.thumbs.clear();
                            st.failed.clear();
                            msg = Some((format!("Restored {n} original pictures"), true));
                        }
                        Err(e) => msg = Some((format!("{e:#}"), false)),
                    }
                    st.confirm_all = false;
                }
                if ui.button("Cancel").clicked() {
                    st.confirm_all = false;
                }
            } else if ui.button("Restore ALL original pictures...").clicked() {
                st.confirm_all = true;
            }
        });
        msg
    }
}

#[cfg(feature = "pics")]
pub use real::*;

#[cfg(not(feature = "pics"))]
mod stub {
    use crate::theme::Palette;
    use eframe::egui;

    #[derive(Default)]
    pub struct PicsState;

    pub fn ui(
        ui: &mut egui::Ui,
        _ctx: &egui::Context,
        _st: &mut PicsState,
        _pal: &Palette,
        _backups_on: bool,
    ) -> Option<(String, bool)> {
        ui.label("The picture tools are only part of the Creator edition.");
        None
    }
}

#[cfg(not(feature = "pics"))]
pub use stub::*;
