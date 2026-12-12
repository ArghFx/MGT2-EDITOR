// SPDX-License-Identifier: GPL-3.0-or-later
//! The editor window shared by all editions. Contains no game assets or game text.

use crate::labels::Labels;
use crate::prefs::Prefs;
use crate::save::{self, Backup, Save};
use crate::theme::{self, Palette};
use crate::views::{
    achievements_ui, backups_ui, banner_job, company_ui, explorer_gate, explorer_ui, h_scroll, help_ui,
    people_ui, pics_gate, primary_button, rules_ui, welcome_ui, Out, EXPLORER_KEYS,
};
use crate::{paths, pics, preset, Edition};
use eframe::egui::{self, RichText};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

// ------------------------------------------------------------------ helpers


fn slot_label(p: &Path) -> String {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let digits: String = name.chars().filter(|c| c.is_ascii_digit()).collect();
    match digits.parse::<u32>() {
        Ok(0) => format!("Autosave   ({name})"),
        Ok(n) => format!("Slot {n}   ({name})"),
        Err(_) => name,
    }
}




// ------------------------------------------------------------------ preferences





// ------------------------------------------------------------------ app

/// What the window is for right now: editing saves, or the Creator edition's picture tools.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Saves,
    Pictures,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Tab {
    Home,
    Company,
    Rules,
    People,
    Achievements,
    Advanced,
    Pictures,
    Backups,
    Help,
}

fn tabs_for(ed: Edition, has_save: bool, mode: Mode) -> Vec<(Tab, &'static str)> {
    let mut v: Vec<(Tab, &'static str)> = Vec::new();
    if mode == Mode::Pictures {
        v.push((Tab::Pictures, "Pictures"));
        v.push((Tab::Help, "Help & settings"));
        return v;
    }
    if !has_save {
        v.push((Tab::Home, "Home"));
        v.push((Tab::Help, "Help & settings"));
        return v;
    }
    v.push((Tab::Company, "Company"));
    v.push((Tab::Rules, "Game rules"));
    if ed != Edition::Lite {
        v.push((Tab::People, "People"));
        v.push((Tab::Achievements, "Achievements"));
        v.push((Tab::Advanced, "Advanced"));
    }
    v.push((Tab::Backups, "Backups"));
    v.push((Tab::Help, "Help & settings"));
    v
}


struct App {
    edition: Edition,
    prefs: Prefs,
    labels: Labels,
    style_dirty: bool,
    found: Vec<paths::Found>,
    dir: Option<PathBuf>,
    files: Vec<PathBuf>,
    save: Option<Save>,
    backups: Vec<Backup>,
    mode: Mode,
    tab: Tab,
    status: String,
    ok: bool,
    status_gen: u64,
    status_seen: u64,
    status_time: f64,
    log: Vec<(bool, String)>,
    explorer_key: usize,
    explorer_ok: bool,
    diff: Vec<String>,
    confirm_restore: Option<PathBuf>,
    delete_step: u8,
    staff_sel: usize,
    staff_filter: String,
    preset_name: String,
    pics: pics::PicsState,
}

impl App {
    fn new(edition: Edition, arg: Option<PathBuf>) -> Self {
        let prefs = Prefs::load();
        let found = if prefs.autodetect == Some(true) {
            paths::find_save_dirs()
        } else {
            vec![]
        };
        let mut app = App {
            edition,
            prefs,
            labels: Labels::load(),
            style_dirty: true,
            found,
            dir: None,
            files: vec![],
            save: None,
            backups: vec![],
            mode: Mode::Saves,
            tab: Tab::Home,
            status: String::new(),
            ok: true,
            status_gen: 0,
            status_seen: 0,
            status_time: 0.0,
            log: vec![],
            explorer_key: 0,
            explorer_ok: false,
            diff: vec![],
            confirm_restore: None,
            delete_step: 0,
            staff_sel: 0,
            staff_filter: String::new(),
            preset_name: String::new(),
            pics: Default::default(),
        };
        match arg {
            Some(p) if p.is_file() => app.open(p),
            Some(p) if p.is_dir() => app.set_dir(p),
            _ => {
                if let Some(d) = app.found.first().map(|f| f.dir.clone()) {
                    app.set_dir(d);
                }
            }
        }
        app
    }

    fn palette(&self) -> &'static Palette {
        if self.edition == Edition::Lite {
            theme::find("Plain")
        } else {
            theme::find(&self.prefs.theme)
        }
    }

    /// Short message shown for a few seconds (and kept in the activity log).
    fn tell(&mut self, ok: bool, text: impl Into<String>) {
        self.status = text.into();
        self.ok = ok;
        self.status_gen += 1;
    }

    /// Detail that only goes to the activity log.
    fn note(&mut self, ok: bool, text: impl Into<String>) {
        self.log.push((ok, text.into()));
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    fn set_dir(&mut self, d: PathBuf) {
        self.files = paths::list_saves(&d);
        self.dir = Some(d);
    }

    fn open(&mut self, p: PathBuf) {
        match Save::load(p.clone(), self.prefs.backups_on) {
            Ok((s, note)) => {
                self.backups = save::list_backups(&p);
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.note(true, format!("Opened {} - {}", p.display(), note));
                self.tell(!note.starts_with("WARNING"), format!("Opened {name}"));
                self.save = Some(s);
                self.confirm_restore = None;
                self.diff.clear();
                self.staff_sel = 0;
                if self.tab == Tab::Home {
                    self.tab = Tab::Company;
                }
                if let Some(parent) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                    if self.dir.as_deref() != Some(parent) {
                        self.set_dir(parent.to_path_buf());
                    }
                }
            }
            Err(e) => {
                let m = format!("{e:#}");
                self.tell(false, m);
            }
        }
    }

    fn run_diff(&mut self, other: &Path) {
        let Some(save) = self.save.as_ref() else { return };
        let parsed = save::read_capped(other, save::MAX_SAVE_BYTES).and_then(|t| Save::parse(&t));
        match parsed {
            Ok(base) => {
                self.diff = save::diff(&base, &save.root, &EXPLORER_KEYS);
                let n = self.diff.len();
                self.tell(true, format!("{n} differences found"));
            }
            Err(e) => self.tell(false, format!("Comparison failed: {e:#}")),
        }
    }

    fn export_preset(&mut self) {
        let Some(save) = self.save.as_ref() else { return };
        let name = if self.preset_name.trim().is_empty() {
            "My preset".to_string()
        } else {
            self.preset_name.trim().to_string()
        };
        let dlg = rfd::FileDialog::new()
            .add_filter("Preset", &[preset::EXT])
            .set_file_name(format!("{name}.{}", preset::EXT));
        if let Some(p) = dlg.save_file() {
            let text = serde_json::to_string_pretty(&preset::export(save, &name));
            let res = text
                .map_err(anyhow::Error::from)
                .and_then(|t| fs::write(&p, t).map_err(anyhow::Error::from));
            match res {
                Ok(()) => self.tell(true, "Preset saved"),
                Err(e) => self.tell(false, format!("Could not save the preset: {e:#}")),
            }
        }
    }

    fn apply_preset(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("Preset", &[preset::EXT]).pick_file() else {
            return;
        };
        let Some(save) = self.save.as_mut() else { return };
        let parsed = save::read_capped(&p, 1_048_576)
            .and_then(|t| serde_json::from_str::<Value>(&t).map_err(anyhow::Error::from));
        match parsed.and_then(|v| preset::apply(save, &v)) {
            Ok((n, skipped)) => {
                if skipped.is_empty() {
                    self.tell(true, format!("Preset applied ({n} settings). Press Save changes."));
                } else {
                    self.note(false, format!("Preset fields ignored: {}", skipped.join(", ")));
                    self.tell(true, format!("Preset applied ({n} settings, some ignored). Press Save changes."));
                }
            }
            Err(e) => self.tell(false, format!("Could not apply the preset: {e:#}")),
        }
    }
}

pub fn run(edition: Edition) -> eframe::Result {
    let arg = std::env::args().nth(1).map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1250.0, 860.0])
            .with_min_inner_size([900.0, 620.0])
            .with_title(edition.title()),
        ..Default::default()
    };
    eframe::run_native(
        edition.title(),
        options,
        Box::new(move |_cc| Ok(Box::new(App::new(edition, arg)))),
    )
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let pal = self.palette();
        if self.style_dirty {
            theme::apply(ctx, pal, self.prefs.ui_size.scale());
            self.style_dirty = false;
        }
        let now = ctx.input(|i| i.time);
        if self.status_gen != self.status_seen {
            self.status_seen = self.status_gen;
            self.status_time = now;
            let (ok, text) = (self.ok, self.status.clone());
            self.note(ok, text);
        }
        let fancy = self.edition != Edition::Lite;

        // ---- first start: ask about auto-detection, nothing else on screen ----
        if self.prefs.autodetect.is_none() {
            let mut choice: Option<bool> = None;
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.10).max(10.0));
                    if fancy {
                        ui.add(egui::Label::new(banner_job(pal, 12.0)).selectable(false));
                    } else {
                        ui.add_space(60.0);
                    }
                    ui.add_space(24.0);
                    ui.label(RichText::new("Enable auto-detection for save files?").size(24.0));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        let pad = ((ui.available_width() - 200.0) / 2.0).max(0.0);
                        ui.add_space(pad);
                        if ui.button("   Yes   ").clicked() {
                            choice = Some(true);
                        }
                        if ui.button("   No   ").clicked() {
                            choice = Some(false);
                        }
                    });
                });
            });
            if let Some(c) = choice {
                self.prefs.autodetect = Some(c);
                self.prefs.store();
                if c {
                    self.found = paths::find_save_dirs();
                    if self.dir.is_none() {
                        if let Some(d) = self.found.first().map(|f| f.dir.clone()) {
                            self.set_dir(d);
                        }
                    }
                }
                ctx.request_repaint();
            }
            return;
        }

        if let Some(s) = self.save.as_mut() {
            s.backups_on = self.prefs.backups_on;
        }

        let mut out = Out::default();
        let mut pick_dir: Option<PathBuf> = None;
        let mut open_file: Option<PathBuf> = None;
        let mut rescan = false;
        let mut browse_dir = false;
        let mut browse_file = false;
        let mut do_delete = false;
        let title = self.edition.title();
        let creator = self.edition == Edition::Creator;
        let show_banner =
            fancy && self.mode == Mode::Saves && (self.save.is_none() || self.prefs.banner_always);
        let mode_label = if self.mode == Mode::Saves {
            "Picture tools  >"
        } else {
            "<  Back to save editing"
        };
        let mut toggle_mode = false;

        // ---- top: logo on the welcome screen, a slim title bar otherwise ----
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(4.0);
            let mode_button = || {
                egui::Button::new(RichText::new(mode_label).strong()).min_size(egui::vec2(190.0, 30.0))
            };
            if show_banner {
                ui.vertical_centered(|ui| {
                    ui.add(egui::Label::new(banner_job(pal, 9.5)).selectable(false));
                    ui.label(RichText::new(title).color(pal.accent2));
                    if creator && ui.add(mode_button()).clicked() {
                        toggle_mode = true;
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).strong().size(20.0));
                    ui.label(RichText::new("unofficial, fan-made").small().weak());
                    if creator {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(mode_button()).clicked() {
                                toggle_mode = true;
                            }
                        });
                    }
                });
            }
            ui.add_space(4.0);
        });
        if toggle_mode {
            self.mode = if self.mode == Mode::Saves { Mode::Pictures } else { Mode::Saves };
            self.tab = match self.mode {
                Mode::Pictures => Tab::Pictures,
                Mode::Saves => {
                    if self.save.is_some() {
                        Tab::Company
                    } else {
                        Tab::Home
                    }
                }
            };
        }

        // ---- bottom: short message that disappears by itself ----
        if !self.status.is_empty() && now - self.status_time < 6.0 {
            egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
                ui.add_space(4.0);
                let color = if self.ok { pal.good } else { pal.bad };
                let prefix = if self.ok { "" } else { "Problem: " };
                ui.label(RichText::new(format!("{prefix}{}", self.status)).color(color));
                ui.add_space(4.0);
            });
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        // ---- left: your saves (default: half the window) ----
        if self.mode == Mode::Saves {
        let total_w = ctx.screen_rect().width();
        egui::SidePanel::left("saves")
            .resizable(true)
            .default_width((total_w * 0.5).max(300.0))
            .width_range(240.0..=(total_w * 0.85).max(300.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_space(6.0);
                    ui.heading("Your saves");
                    ui.add_space(4.0);

                    if self.prefs.autodetect == Some(true) {
                        if self.found.is_empty() {
                            ui.label(RichText::new("No save folder found automatically.").weak());
                        } else {
                            let cur = self
                                .found
                                .iter()
                                .find(|f| Some(&f.dir) == self.dir.as_ref())
                                .map(|f| f.label.clone())
                                .unwrap_or_else(|| "Pick a location".to_string());
                            egui::ComboBox::new("dir_combo", "").selected_text(cur).show_ui(ui, |ui| {
                                for f in &self.found {
                                    let sel = self.dir.as_ref() == Some(&f.dir);
                                    if ui
                                        .selectable_label(sel, f.label.as_str())
                                        .on_hover_text(f.dir.display().to_string())
                                        .clicked()
                                    {
                                        pick_dir = Some(f.dir.clone());
                                    }
                                }
                            });
                        }
                        if ui.small_button("Look again").clicked() {
                            rescan = true;
                        }
                        ui.add_space(4.0);
                    }

                    for p in &self.files {
                        let selected = self.save.as_ref().map(|s| &s.path == p).unwrap_or(false);
                        if ui.selectable_label(selected, slot_label(p)).clicked() && !selected {
                            open_file = Some(p.clone());
                        }
                    }
                    if self.files.is_empty() {
                        ui.label(RichText::new("No saves shown yet. Use \"Other location\" below.").weak());
                    }

                    ui.add_space(8.0);
                    egui::CollapsingHeader::new("Other location").show(ui, |ui| {
                        if ui.button("Open a save file...").clicked() {
                            browse_file = true;
                        }
                        if ui.button("Choose a folder...").clicked() {
                            browse_dir = true;
                        }
                    });
                });
            });
        }

        // ---- centre ----
        egui::CentralPanel::default().show(ctx, |ui| {
            match self.mode {
                Mode::Pictures => {
                    if !matches!(self.tab, Tab::Pictures | Tab::Help) {
                        self.tab = Tab::Pictures;
                    }
                }
                Mode::Saves => {
                    if self.tab == Tab::Pictures {
                        self.tab = Tab::Home;
                    }
                    if self.save.is_none() && !matches!(self.tab, Tab::Home | Tab::Help) {
                        self.tab = Tab::Home;
                    }
                    if self.save.is_some() && self.tab == Tab::Home {
                        self.tab = Tab::Company;
                    }
                }
            }

            // If the window is narrower than a page needs, the whole page slides sideways.
            h_scroll(ui, 560.0, |ui| {
                if self.mode == Mode::Saves {
                    if let Some(save) = self.save.as_mut() {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(save.text("globals_string", 0)).size(26.0).strong());
                                let year = save
                                    .int("globals_int", 3)
                                    .map(|y| y.to_string())
                                    .unwrap_or_else(|| "?".into());
                                let extra = if save.dirty { "   -   unsaved changes" } else { "" };
                                ui.label(RichText::new(format!("In-game year {year}{extra}")).weak());
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if primary_button(ui, pal, "Save changes", save.dirty) {
                                    out.status = Some(match save.write() {
                                        Ok(_) => {
                                            if save.backups_on {
                                                ("Saved. Reload the save in the game to see it.".to_string(), true)
                                            } else {
                                                ("Saved (backups are off, no safety copy made).".to_string(), true)
                                            }
                                        }
                                        Err(e) => (format!("Save failed: {e:#}"), false),
                                    });
                                    out.refresh_backups = true;
                                }
                                if ui.add_enabled(save.dirty, egui::Button::new("Undo changes")).clicked() {
                                    out.reload = true;
                                }
                            });
                        });
                        ui.add_space(6.0);
                    }
                } else {
                    ui.label(RichText::new("Picture tools").size(26.0).strong());
                    ui.add_space(6.0);
                }

                // The tab strip never wraps: it slides sideways when there is not enough room.
                let tabs = tabs_for(self.edition, self.save.is_some(), self.mode);
                ui.push_id("tab_strip", |ui| {
                    egui::ScrollArea::horizontal().auto_shrink([false, true]).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (t, name) in tabs {
                                ui.selectable_value(&mut self.tab, t, name);
                            }
                        });
                    });
                });
                ui.separator();
                ui.add_space(4.0);

                match self.tab {
                    Tab::Help => help_ui(ui, &mut self.prefs, self.edition, &self.log, &mut out),
                    Tab::Pictures => {
                        if self.prefs.pics_terms {
                            if let Some(m) = pics::ui(ui, ctx, &mut self.pics, pal, self.prefs.backups_on) {
                                out.status = Some(m);
                            }
                        } else {
                            pics_gate(ui, &mut self.prefs, &mut out);
                        }
                    }
                    Tab::Home => welcome_ui(ui),
                    other => {
                        if let Some(save) = self.save.as_mut() {
                            match other {
                                Tab::Company => company_ui(ui, save, pal, &mut out),
                                Tab::Rules => rules_ui(ui, save, &mut self.preset_name, fancy, &mut out),
                                Tab::People => people_ui(
                                    ui,
                                    save,
                                    &mut self.staff_sel,
                                    &mut self.staff_filter,
                                    &self.labels,
                                    &mut out,
                                ),
                                Tab::Achievements => achievements_ui(ui, save, &self.labels, pal, &mut out),
                                Tab::Advanced => {
                                    if self.explorer_ok {
                                        explorer_ui(ui, save, &mut self.explorer_key, &self.diff, &self.labels, pal, &mut out);
                                    } else {
                                        explorer_gate(ui, &mut self.explorer_ok, &mut self.tab, pal);
                                    }
                                }
                                Tab::Backups => backups_ui(
                                    ui,
                                    save,
                                    &self.backups,
                                    &mut self.confirm_restore,
                                    &mut self.prefs.backups_on,
                                    pal,
                                    fancy,
                                    &mut out,
                                ),
                                _ => {}
                            }
                        } else {
                            welcome_ui(ui);
                        }
                    }
                }
            });
        });

        // ---- delete-all-backups popups (two confirmations) ----
        if self.delete_step > 0 {
            egui::Window::new("Delete all backups")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0_f32, 0.0_f32])
                .show(ctx, |ui| {
                    if self.delete_step == 1 {
                        ui.label("If you delete these you will no longer have access to any backups from before.");
                        ui.horizontal(|ui| {
                            if ui.button("Continue").clicked() {
                                self.delete_step = 2;
                            }
                            if ui.button("Cancel").clicked() {
                                self.delete_step = 0;
                            }
                        });
                    } else {
                        ui.label("Second confirmation: are you sure? This cannot be undone.");
                        ui.horizontal(|ui| {
                            if ui.button("Yes, delete everything").clicked() {
                                do_delete = true;
                                self.delete_step = 0;
                            }
                            if ui.button("Cancel").clicked() {
                                self.delete_step = 0;
                            }
                        });
                    }
                });
        }

        // ---- apply deferred actions ----
        if out.prefs_changed {
            self.prefs.store();
            self.style_dirty = true;
            ctx.request_repaint();
        }
        if let Some(ad) = out.autodetect {
            self.prefs.autodetect = Some(ad);
            self.prefs.store();
            if ad {
                self.found = paths::find_save_dirs();
            } else {
                self.found.clear();
            }
        }
        if out.ask_delete {
            self.delete_step = 1;
        }
        if do_delete {
            match save::delete_all_backups() {
                Ok(()) => {
                    self.backups.clear();
                    self.tell(true, "All backups made by this editor were deleted.");
                }
                Err(e) => self.tell(false, format!("Could not delete backups: {e:#}")),
            }
        }
        if let Some(d) = pick_dir {
            self.set_dir(d);
        }
        if rescan {
            self.found = paths::find_save_dirs();
            if let Some(d) = self.dir.clone() {
                self.set_dir(d);
            }
        }
        if browse_dir {
            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                self.set_dir(d);
            }
        }
        if browse_file {
            let mut dlg = rfd::FileDialog::new().add_filter("Save file", &["sav"]);
            if let Some(d) = &self.dir {
                dlg = dlg.set_directory(d);
            }
            if let Some(p) = dlg.pick_file() {
                open_file = Some(p);
            }
        }
        if let Some(p) = open_file {
            if self.save.as_ref().map(|s| s.dirty).unwrap_or(false) {
                self.tell(false, "You have unsaved changes: press Save changes or Undo changes first.");
            } else {
                self.open(p);
            }
        }
        if out.preset_export {
            self.export_preset();
        }
        if out.preset_apply {
            self.apply_preset();
        }

        let cur_path = self.save.as_ref().map(|s| s.path.clone());
        if let Some(path) = cur_path {
            if let Some(b) = out.restore.take() {
                match save::restore(&path, &b) {
                    Ok(()) => {
                        out.reload = true;
                        out.status = Some(("Restored. Your previous file was kept as a snapshot.".into(), true));
                    }
                    Err(e) => out.status = Some((format!("Restore failed: {e:#}"), false)),
                }
            }
            if out.snapshot {
                out.status = Some(match save::snapshot(&path, "manual") {
                    Ok(_) => ("Backup created.".to_string(), true),
                    Err(e) => (format!("Backup failed: {e:#}"), false),
                });
                out.refresh_backups = true;
            }
            if out.reload {
                let msg = out.status.take();
                self.open(path.clone());
                if let Some((m, ok)) = msg {
                    self.tell(ok, m);
                }
            }
            if out.refresh_backups {
                self.backups = save::list_backups(&path);
            }
            if out.diff_original {
                let orig = save::backup_dir(&path).join("original.sav");
                self.run_diff(&orig);
            }
            if out.diff_file {
                if let Some(p) = rfd::FileDialog::new().add_filter("Save file", &["sav"]).pick_file() {
                    self.run_diff(&p);
                }
            }
        }
        if let Some((m, ok)) = out.status {
            self.tell(ok, m);
        }
    }
}

// ------------------------------------------------------------------ shared widgets









// ------------------------------------------------------------------ pages











