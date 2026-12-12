// SPDX-License-Identifier: GPL-3.0-or-later
//! The Pictures page: folder picker, thumbnails, replace / restore, and picture packs.

use super::catalog::{detect_roots, list_pngs, list_subs, looks_valid, CATS};
use super::ops::{apply, load_limited, render, restore_all, restore_one, to_color_image, MAX_SOURCE_BYTES};
use super::pack;
use crate::theme::Palette;
use eframe::egui::{self, RichText};
use image::DynamicImage;
use std::{collections::{HashMap, HashSet}, path::PathBuf};

const THUMBS_PER_FRAME: usize = 8;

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
    confirm_shame: bool,
}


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

    // Reserved bottom area (restore everything + picture packs). It is laid out BEFORE the
    // thumbnails so the scrolling grid cannot push it off-screen.
    egui::TopBottomPanel::bottom("pics_bottom")
        .resizable(false)
        .show_inside(ui, |ui| {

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
            ui.add_space(8.0);
            ui.separator();
            ui.label(RichText::new("Picture packs").strong());
            ui.label(
                RichText::new(
                    "A pack holds the pictures you changed, so you can share them or put them back after a game \
                     update. Only share pictures you have the right to share, and only load packs from people \
                     you trust.",
                )
                .small()
                .weak(),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Save my changed pictures as a pack...").clicked() {
                    if let Some(dest) = rfd::FileDialog::new()
                        .add_filter("Picture pack", &[pack::EXT])
                        .set_file_name(format!("my-pictures.{}", pack::EXT))
                        .save_file()
                    {
                        msg = Some(match pack::export(&root, &dest) {
                            Ok(n) => (format!("Pack saved with {n} pictures"), true),
                            Err(e) => (format!("{e:#}"), false),
                        });
                    }
                }
                if ui.button("Apply a pack...").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Picture pack", &[pack::EXT])
                        .pick_file()
                    {
                        msg = Some(match pack::import(&root, &p, backups_on) {
                            Ok(r) => {
                                st.thumbs.clear();
                                st.failed.clear();
                                if r.rejected == 0 {
                                    (format!("Pack applied: {} pictures", r.applied), true)
                                } else {
                                    let note = if r.quarantined { " The pack was copied to the Shame Corner." } else { "" };
                                    (format!("Applied {}, rejected {}.{note}", r.applied, r.rejected), r.applied > 0)
                                }
                            }
                            Err(e) => (format!("{e:#}"), false),
                        });
                    }
                }
            });
            ui.horizontal(|ui| {
                let n = pack::shame_count();
                ui.label(RichText::new(format!("Shame Corner: {n} quarantined file(s)")).small().weak());
                if n > 0 {
                    if st.confirm_shame {
                        if ui.small_button("Yes, empty it").clicked() {
                            let removed = pack::empty_shame();
                            msg = Some((format!("Removed {removed} quarantined file(s)"), true));
                            st.confirm_shame = false;
                        }
                        if ui.small_button("Cancel").clicked() {
                            st.confirm_shame = false;
                        }
                    } else if ui.small_button("Empty it...").clicked() {
                        st.confirm_shame = true;
                    }
                }
            });
        });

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
    msg
}
