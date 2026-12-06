// SPDX-License-Identifier: GPL-3.0-or-later
//! The editor window shared by all editions. Contains no game assets or game text.

use crate::labels::Labels;
use crate::save::{self, Backup, Save};
use crate::theme::{self, Palette};
use crate::{data, paths, pics, preset, terms, Edition};
use eframe::egui::{self, text::LayoutJob, Color32, FontId, RichText, TextFormat};
use serde_json::{Number, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

const BANNER: &str = include_str!("banner.txt");

const EXPLORER_KEYS: [&str; 10] = [
    "globals_int",
    "globals_long",
    "globals_float",
    "globals_bool",
    "globals_string",
    "achivements",
    "unlock->unlock",
    "buildings",
    "genres_FANS",
    "genres_UNLOCK",
];

const HELP_PATHS: &str = "\
Windows:
  %USERPROFILE%\\AppData\\LocalLow\\<developer folder>\\<game folder>\\

Linux (Steam / Proton):
  <steam library>/steamapps/compatdata/<app id>/pfx/drive_c/users/steamuser/AppData/LocalLow/<developer folder>/<game folder>/
  (the Steam app id is 1342330)

macOS:
  ~/Library/Application Support/<developer folder>/<game folder>/

The folders are named after the game's developer and title. Automatic detection finds them for \
you (the README lists the exact names). Saves are called savegame0.sav (autosave) and \
savegame1.sav ... savegame20.sav.";

// ------------------------------------------------------------------ helpers

fn fmt(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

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

/// What we know about individual slots (shown in the Advanced tab).
fn known(key: &str, idx: usize) -> Option<&'static str> {
    match (key, idx) {
        ("globals_long", 0) => Some("Cash (verified)"),
        ("globals_long", 1) => Some("Credit / loan balance (verified)"),
        ("globals_int", 3) => Some("Current year (verified)"),
        ("globals_int", 4) => Some("Current month (verified)"),
        ("globals_int", 5) => Some("Current week of the month (verified)"),
        ("globals_int", 11) => Some("Close to total fans but NOT equal - unclear"),
        ("globals_int", 13) => Some("Difficulty 0..5 (verified)"),
        ("globals_int", 14) => Some("Competitor limit, 99999 = unlimited (verified)"),
        ("globals_int", 53) => Some("Studio reputation points, 4500 = max (verified)"),
        ("globals_int", 76) => Some("Development time: 0 standard, 2 short (verified)"),
        ("globals_int", 77) => Some("Start year (verified)"),
        ("globals_int", 93) => Some("Competition: 0 low, 1 normal, 2 high (verified)"),
        ("globals_int", 95) => Some("Review-score spread level 1-4 (verified)"),
        ("globals_int", 96) => Some("Platform-popularity level 1-4 (slot assumed)"),
        ("globals_int", 6..=10) | ("globals_int", 30..=33) => Some("random per new game - ignore"),
        ("globals_float", 1) => Some("random per new game - ignore"),
        ("globals_float", 6) => Some("Game speed factor: 0.01, 0.03, 0.05 (default), 0.07, 0.1 (verified)"),
        ("globals_bool", 5) => Some("Modifier: review spread (verified)"),
        ("globals_bool", 10) => Some("random per new game - ignore"),
        ("globals_bool", 14) => Some("Modifier: popularity extends lifetime (verified)"),
        ("globals_bool", 19) => Some("Modifier: random platform popularity (verified)"),
        ("globals_bool", 20) => Some("Modifier: random concept settings (verified)"),
        ("globals_bool", 21) => Some("Modifier: random genre combinations (verified)"),
        ("globals_bool", 35) => Some("Modifier: subsidiaries keep consoles (verified)"),
        ("globals_bool", 39) => Some("Modifier: random genre/platform suitability (verified)"),
        ("globals_string", 0) => Some("Company name"),
        ("globals_string", 2) => Some("Save timestamp"),
        ("genres_FANS", _) => Some("Fans per genre (sum = total fans, verified)"),
        _ => None,
    }
}

fn banner_lines() -> Vec<String> {
    let lines: Vec<&str> = BANNER.lines().map(|l| l.trim_end()).collect();
    let indent = lines
        .iter()
        .filter(|l| !l.is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut v: Vec<String> = lines
        .iter()
        .map(|l| if l.len() >= indent { l[indent..].to_string() } else { String::new() })
        .collect();
    while v.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        v.pop();
    }
    while v.first().map(|l| l.trim().is_empty()).unwrap_or(false) {
        v.remove(0);
    }
    v
}

fn banner_job(p: &Palette, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(size);
    let tf = |c: Color32| TextFormat { font_id: font.clone(), color: c, ..Default::default() };
    for line in banner_lines() {
        match line.find("MGT2 EDITOR") {
            Some(pos) => {
                job.append(&line[..pos], 0.0, tf(p.accent));
                job.append("MGT2 EDITOR", 0.0, tf(p.accent2));
                job.append(&line[pos + 11..], 0.0, tf(p.accent));
            }
            None => job.append(&line, 0.0, tf(p.accent)),
        }
        job.append("\n", 0.0, tf(p.accent));
    }
    job
}

// ------------------------------------------------------------------ preferences

#[derive(Clone, Copy, PartialEq, Eq)]
enum UiSize {
    Tiny,
    Small,
    Default,
    Large,
}

impl UiSize {
    const ALL: [UiSize; 4] = [UiSize::Tiny, UiSize::Small, UiSize::Default, UiSize::Large];

    fn label(self) -> &'static str {
        match self {
            UiSize::Tiny => "Tiny",
            UiSize::Small => "Small",
            UiSize::Default => "Default",
            UiSize::Large => "Large",
        }
    }

    fn key(self) -> &'static str {
        match self {
            UiSize::Tiny => "tiny",
            UiSize::Small => "small",
            UiSize::Default => "default",
            UiSize::Large => "large",
        }
    }

    fn scale(self) -> f32 {
        match self {
            UiSize::Tiny => 0.7,
            UiSize::Small => 0.85,
            UiSize::Default => 1.0,
            UiSize::Large => 1.25,
        }
    }

    fn from_key(s: &str) -> UiSize {
        match s {
            "tiny" => UiSize::Tiny,
            "small" => UiSize::Small,
            "large" => UiSize::Large,
            _ => UiSize::Default,
        }
    }
}

struct Prefs {
    theme: String,
    ui_size: UiSize,
    banner_always: bool,
    backups_on: bool,
    autodetect: Option<bool>, // None = not asked yet
    pics_terms: bool,
}

impl Prefs {
    fn path() -> PathBuf {
        paths::data_dir().join("settings.txt")
    }

    fn load() -> Self {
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

    fn store(&self) {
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

// ------------------------------------------------------------------ app

/// What the window is for right now: editing saves, or the Creator edition's picture tools.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Saves,
    Pictures,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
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

/// Deferred actions collected while drawing the UI.
#[derive(Default)]
struct Out {
    status: Option<(String, bool)>,
    reload: bool,
    refresh_backups: bool,
    restore: Option<PathBuf>,
    snapshot: bool,
    ask_delete: bool,
    diff_original: bool,
    diff_file: bool,
    prefs_changed: bool,
    autodetect: Option<bool>,
    preset_export: bool,
    preset_apply: bool,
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

/// Runs `add` normally when there is at least `min_width` of room; otherwise puts it in a
/// sideways-scrolling area with a fixed width so nothing is cut off.
fn h_scroll(ui: &mut egui::Ui, min_width: f32, add: impl FnOnce(&mut egui::Ui)) {
    if ui.available_width() >= min_width {
        add(ui);
    } else {
        egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(min_width);
            add(ui);
        });
    }
}

fn primary_button(ui: &mut egui::Ui, pal: &Palette, text: &str, enabled: bool) -> bool {
    let b = egui::Button::new(RichText::new(text).strong().color(theme::on(pal.accent)))
        .fill(pal.accent)
        .min_size(egui::vec2(150.0, 34.0));
    ui.add_enabled(enabled, b).clicked()
}

fn num_edit(ui: &mut egui::Ui, v: &mut i64, min: i64, max: i64, speed: f64) -> bool {
    ui.add(
        egui::DragValue::new(v)
            .range(min..=max)
            .speed(speed)
            .custom_formatter(|n, _| fmt(n as i64))
            .custom_parser(|s| s.replace([',', ' ', '_'], "").parse::<f64>().ok()),
    )
    .changed()
}

/// Integer slot editor without thousands separators (years, months, ...).
fn plain_int(ui: &mut egui::Ui, save: &mut Save, key: &str, idx: usize, min: i64, max: i64, out: &mut Out) {
    let mut v = save.int(key, idx).unwrap_or(min);
    if ui.add(egui::DragValue::new(&mut v).range(min..=max).speed(1.0)).changed() {
        if let Err(e) = save.set_int(key, idx, v) {
            out.status = Some((format!("{e:#}"), false));
        }
    }
}

fn card(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let fill = ui.visuals().extreme_bg_color;
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    egui::Frame::none()
        .fill(fill)
        .stroke(stroke)
        .rounding(10.0_f32)
        .inner_margin(14.0_f32)
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(900.0));
            ui.label(RichText::new(title).strong().size(19.0));
            ui.add_space(4.0);
            add(ui);
        });
    ui.add_space(10.0);
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).small().weak());
}

/// Drop-down bound to an integer slot.
fn combo_int(
    ui: &mut egui::Ui,
    id: &str,
    save: &mut Save,
    key: &str,
    idx: usize,
    opts: &[(i64, &str)],
    out: &mut Out,
) {
    let cur = save.int(key, idx);
    let text = match cur {
        Some(c) => opts
            .iter()
            .find(|(v, _)| *v == c)
            .map(|(_, l)| l.to_string())
            .unwrap_or_else(|| format!("{c} (unknown option)")),
        None => "n/a".to_string(),
    };
    egui::ComboBox::new(id, "").selected_text(text).show_ui(ui, |ui| {
        for (v, l) in opts {
            if ui.selectable_label(cur == Some(*v), *l).clicked() {
                if let Err(e) = save.set_int(key, idx, *v) {
                    out.status = Some((format!("{e:#}"), false));
                }
            }
        }
    });
}

fn float_edit(ui: &mut egui::Ui, save: &mut Save, key: &str, flat: usize, out: &mut Out) {
    let mut v = save.float(key, flat).unwrap_or(0.0);
    if ui
        .add(egui::DragValue::new(&mut v).range(0.0..=100.0).speed(0.5).max_decimals(1))
        .changed()
    {
        let r = (v * 10.0).round() / 10.0;
        if let Err(e) = save.set_float(key, flat, r) {
            out.status = Some((format!("{e:#}"), false));
        }
    }
}

// ------------------------------------------------------------------ pages

fn welcome_ui(ui: &mut egui::Ui) {
    ui.add_space(20.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("Welcome").size(32.0).strong());
        ui.label("Change money, game rules and more in your MGT2 saves.");
    });
    ui.add_space(16.0);
    card(ui, "How it works", |ui| {
        ui.label("1.  Pick a save on the left.");
        ui.label("2.  Change what you like.");
        ui.label("3.  Press Save changes, then load the save in the game.");
    });
    hint(ui, "Your original save is backed up automatically the first time you open it.");
}

fn help_ui(ui: &mut egui::Ui, prefs: &mut Prefs, edition: Edition, log: &[(bool, String)], out: &mut Out) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::CollapsingHeader::new("Quick start").default_open(true).show(ui, |ui| {
            ui.label("1.  Pick a save in the list on the left.");
            ui.label("2.  Change values on the tabs.");
            ui.label("3.  Press Save changes, then load that save in the game.");
            ui.add_space(4.0);
            hint(
                ui,
                "The game can stay open while you edit, but reload the save in the game afterwards. \
                 Avoid editing the slot the game currently has loaded (on Windows it may be locked).",
            );
        });

        egui::CollapsingHeader::new("Where are my saves?").show(ui, |ui| {
            ui.label(HELP_PATHS);
        });

        egui::CollapsingHeader::new("App settings").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Text size");
                egui::ComboBox::new("cmb_size", "")
                    .selected_text(prefs.ui_size.label())
                    .show_ui(ui, |ui| {
                        for s in UiSize::ALL {
                            if ui.selectable_label(prefs.ui_size == s, s.label()).clicked() {
                                prefs.ui_size = s;
                                out.prefs_changed = true;
                            }
                        }
                    });
            });
            if edition != Edition::Lite {
                ui.horizontal(|ui| {
                    ui.label("Colour theme");
                    egui::ComboBox::new("theme_combo", "")
                        .selected_text(prefs.theme.as_str())
                        .show_ui(ui, |ui| {
                            for p in theme::PALETTES.iter() {
                                if ui.selectable_label(prefs.theme == p.name, p.name).clicked() {
                                    prefs.theme = p.name.to_string();
                                    out.prefs_changed = true;
                                }
                            }
                        });
                });
                if ui.checkbox(&mut prefs.banner_always, "Always show the big logo").changed() {
                    out.prefs_changed = true;
                }
            }
            let mut ad = prefs.autodetect == Some(true);
            if ui.checkbox(&mut ad, "Look for save folders automatically").changed() {
                out.autodetect = Some(ad);
            }
        });

        egui::CollapsingHeader::new("Recent activity").show(ui, |ui| {
            if log.is_empty() {
                ui.label(RichText::new("Nothing yet.").weak());
            }
            for (ok, m) in log.iter().rev().take(60) {
                let prefix = if *ok { "" } else { "Problem: " };
                ui.label(RichText::new(format!("{prefix}{m}")).small());
            }
        });

        egui::CollapsingHeader::new("About, terms and responsibility").show(ui, |ui| {
            for (i, t) in terms::TERMS.iter().enumerate() {
                ui.label(format!("{}.  {t}", i + 1));
                ui.add_space(4.0);
            }
        });
    });
}

fn pics_gate(ui: &mut egui::Ui, prefs: &mut Prefs, out: &mut Out) {
    ui.label(RichText::new("Before you use the picture tools").size(22.0).strong());
    ui.label("Please read and accept the terms below. They explain that you alone are responsible for the pictures you use.");
    ui.add_space(6.0);
    egui::ScrollArea::vertical()
        .max_height((ui.available_height() - 110.0).max(120.0))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (i, t) in terms::TERMS.iter().enumerate() {
                ui.label(format!("{}.  {t}", i + 1));
                ui.add_space(4.0);
            }
        });
    ui.separator();
    let id = ui.id().with("pics_accept");
    let mut checked = ui.data_mut(|d| d.get_temp::<bool>(id).unwrap_or(false));
    if ui
        .checkbox(&mut checked, "I have read the terms and accept that I am solely responsible for what I use")
        .changed()
    {
        ui.data_mut(|d| d.insert_temp(id, checked));
    }
    if ui.add_enabled(checked, egui::Button::new("Accept and continue")).clicked() {
        prefs.pics_terms = true;
        out.prefs_changed = true;
    }
}

fn company_ui(ui: &mut egui::Ui, save: &mut Save, pal: &Palette, out: &mut Out) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        card(ui, "Cash", |ui| {
            ui.horizontal(|ui| {
                let mut v = save.int("globals_long", 0).unwrap_or(0);
                if num_edit(ui, &mut v, -999_999_999_999_999, 999_999_999_999_999, 100_000.0) {
                    if let Err(e) = save.set_int("globals_long", 0, v) {
                        out.status = Some((format!("{e:#}"), false));
                    }
                }
                for (lbl, amt) in [("+1M", 1_000_000i64), ("+1B", 1_000_000_000), ("+100B", 100_000_000_000)] {
                    if ui.small_button(lbl).clicked() {
                        let cur = save.int("globals_long", 0).unwrap_or(0);
                        let nv = cur.saturating_add(amt).clamp(-999_999_999_999_999, 999_999_999_999_999);
                        let _ = save.set_int("globals_long", 0, nv);
                    }
                }
                if ui.small_button("Set 0").clicked() {
                    let _ = save.set_int("globals_long", 0, 0);
                }
            });
        });

        card(ui, "Loan", |ui| {
            ui.horizontal(|ui| {
                let mut v = save.int("globals_long", 1).unwrap_or(0);
                if num_edit(ui, &mut v, 0, 100_000_000_000, 10_000.0) {
                    if let Err(e) = save.set_int("globals_long", 1, v) {
                        out.status = Some((format!("{e:#}"), false));
                    }
                }
                if ui.small_button("Pay off").clicked() {
                    let _ = save.set_int("globals_long", 1, 0);
                }
            });
            if let Some(i) = save.int("finanzenMonatLast", 11) {
                if i < 0 {
                    ui.label(
                        RichText::new("The monthly interest looks broken (negative). Use the repair button below.")
                            .color(pal.bad),
                    );
                    if ui.button("Repair loan").clicked() {
                        out.status = Some(match save.fix_loan() {
                            Ok(()) => ("Loan repaired. Press Save changes.".into(), true),
                            Err(e) => (format!("{e:#}"), false),
                        });
                    }
                }
            }
        });

        card(ui, "Fans", |ui| {
            ui.horizontal(|ui| {
                let mut v = save.fans_total();
                if num_edit(ui, &mut v, 0, i32::MAX as i64, 1000.0) {
                    if let Err(e) = save.set_fans_total(v) {
                        out.status = Some((format!("{e:#}"), false));
                    }
                }
                for (lbl, amt) in [("+100K", 100_000i64), ("+1M", 1_000_000), ("+10M", 10_000_000)] {
                    if ui.small_button(lbl).clicked() {
                        let cur = save.fans_total();
                        let _ = save.set_fans_total(cur.saturating_add(amt));
                    }
                }
                if ui.small_button("Max").clicked() {
                    let _ = save.set_fans_total(i32::MAX as i64);
                }
            });
            hint(ui, "Spread over all genres in proportion. Maximum is 2,147,483,647.");
        });

        card(ui, "Studio reputation", |ui| {
            ui.horizontal(|ui| {
                let mut v = save.int("globals_int", 53).unwrap_or(0);
                if num_edit(ui, &mut v, 0, data::MAX_REPUTATION, 10.0) {
                    if let Err(e) = save.set_int("globals_int", 53, v) {
                        out.status = Some((format!("{e:#}"), false));
                    }
                }
                if ui.small_button("+500").clicked() {
                    let cur = save.int("globals_int", 53).unwrap_or(0);
                    let _ = save.set_int("globals_int", 53, (cur + 500).min(data::MAX_REPUTATION));
                }
                if ui.small_button("Max").clicked() {
                    let _ = save.set_int("globals_int", 53, data::MAX_REPUTATION);
                }
            });
            hint(ui, "4500 is the top rating. Higher values change nothing.");
        });

        card(ui, "Date", |ui| {
            ui.horizontal(|ui| {
                ui.label("Year");
                plain_int(ui, save, "globals_int", 3, 1900, 9999, out);
                ui.label("Month");
                plain_int(ui, save, "globals_int", 4, 1, 12, out);
                ui.label("Week");
                plain_int(ui, save, "globals_int", 5, 1, 4, out);
            });
            ui.horizontal(|ui| {
                ui.label("Start year");
                plain_int(ui, save, "globals_int", 77, 1900, 9999, out);
            });
            hint(ui, "Date-based unlocks trigger once the game reaches the next week after loading.");
        });
    });
}

fn rules_ui(ui: &mut egui::Ui, save: &mut Save, preset_name: &mut String, full: bool, out: &mut Out) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        hint(ui, "These are the options chosen when a game is created.");
        ui.add_space(4.0);

        card(ui, "Difficulty", |ui| {
            combo_int(ui, "cmb_diff", save, "globals_int", 13, &data::DIFFICULTY, out);
        });

        card(ui, "Game speed", |ui| {
            let cur = save.float("globals_float", 6);
            let text = data::GAME_SPEED
                .iter()
                .find(|(v, _)| cur.map(|c| (c - *v).abs() < 1e-6).unwrap_or(false))
                .map(|(_, l)| l.to_string())
                .unwrap_or_else(|| match cur {
                    Some(c) => format!("custom ({c})"),
                    None => "n/a".to_string(),
                });
            ui.horizontal(|ui| {
                egui::ComboBox::new("cmb_speed", "").selected_text(text).show_ui(ui, |ui| {
                    for (v, l) in data::GAME_SPEED.iter() {
                        let selected = cur.map(|c| (c - *v).abs() < 1e-6).unwrap_or(false);
                        if ui.selectable_label(selected, *l).clicked() {
                            if let Err(e) = save.set_float("globals_float", 6, *v) {
                                out.status = Some((format!("{e:#}"), false));
                            }
                        }
                    }
                });
                if full {
                    ui.label("or a custom value");
                    let mut v = cur.unwrap_or(0.05);
                    if ui
                        .add(egui::DragValue::new(&mut v).range(0.001..=1.0).speed(0.001).max_decimals(4))
                        .changed()
                    {
                        let r = (v * 10_000.0).round() / 10_000.0;
                        if let Err(e) = save.set_float("globals_float", 6, r) {
                            out.status = Some((format!("{e:#}"), false));
                        }
                    }
                }
            });
        });

        card(ui, "Development time", |ui| {
            combo_int(ui, "cmb_dev", save, "globals_int", 76, &data::DEV_TIME, out);
        });

        card(ui, "Competition", |ui| {
            combo_int(ui, "cmb_comp", save, "globals_int", 93, &data::COMPETITION, out);
            ui.horizontal(|ui| {
                ui.label("Number of competitors");
                let mut v = save.int("globals_int", 14).unwrap_or(99_999);
                if num_edit(ui, &mut v, 1, 99_999, 1.0) {
                    if let Err(e) = save.set_int("globals_int", 14, v) {
                        out.status = Some((format!("{e:#}"), false));
                    }
                }
                for n in [20i64, 40, 60, 80, 100] {
                    if ui.small_button(n.to_string()).clicked() {
                        let _ = save.set_int("globals_int", 14, n);
                    }
                }
            });
        });

        if full {
            card(ui, "Randomness options", |ui| {
                for (_field, desc, slot) in data::MODIFIERS.iter() {
                    let mut b = save.flag("globals_bool", *slot);
                    if ui.checkbox(&mut b, *desc).changed() {
                        if let Err(e) = save.set_flag("globals_bool", *slot, b) {
                            out.status = Some((format!("{e:#}"), false));
                        }
                    }
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Review-score spread");
                    combo_int(ui, "cmb_rev", save, "globals_int", 95, &data::REVIEW_LEVEL, out);
                });
                ui.horizontal(|ui| {
                    ui.label("Platform-popularity level");
                    combo_int(ui, "cmb_pop", save, "globals_int", 96, &data::POPULARITY_LEVEL, out);
                });
                hint(ui, "Options that only act while a game is created will not re-randomise an existing game.");
            });

            card(ui, "Share these settings", |ui| {
                hint(
                    ui,
                    "A preset file holds only the options on this page - never your company, people or \
                     progress. To share an exact game, share your .sav file.",
                );
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(preset_name).desired_width(200.0));
                });
                ui.horizontal(|ui| {
                    if ui.button("Save as preset file...").clicked() {
                        out.preset_export = true;
                    }
                    if ui.button("Apply a preset file...").clicked() {
                        out.preset_apply = true;
                    }
                });
            });
        }
    });
}

fn people_ui(
    ui: &mut egui::Ui,
    save: &mut Save,
    sel: &mut usize,
    filter: &mut String,
    labels: &Labels,
    out: &mut Out,
) {
    let Some(st) = save.staff_strides() else {
        ui.label("No staff data found in this save.");
        return;
    };
    let names: Vec<String> = (0..st.n).map(|i| save.text("characters_S", i)).collect();
    if *sel >= st.n {
        *sel = 0;
    }

    ui.horizontal_top(|ui| {
        // ---- left: list ----
        ui.vertical(|ui| {
            ui.set_width(250.0);
            ui.add(
                egui::TextEdit::singleline(filter)
                    .hint_text("Search name...")
                    .desired_width(230.0),
            );
            let f = filter.to_lowercase();
            let shown: Vec<usize> = (0..st.n)
                .filter(|&i| f.is_empty() || names[i].to_lowercase().contains(&f))
                .collect();
            ui.label(RichText::new(format!("{} people", shown.len())).small().weak());
            let row_h = ui.text_style_height(&egui::TextStyle::Body) + 8.0;
            ui.push_id("staff_list", |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show_rows(ui, row_h, shown.len(), |ui, range| {
                        for r in range {
                            let i = shown[r];
                            let label = if i == 0 {
                                format!("{} (CEO)", names[i])
                            } else {
                                names[i].clone()
                            };
                            if ui.selectable_label(*sel == i, label).clicked() {
                                *sel = i;
                            }
                        }
                    });
            });
        });
        ui.separator();

        // ---- right: editor ----
        ui.vertical(|ui| {
            let i = *sel;
            let base = i * st.f;
            ui.push_id("staff_edit", |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        let mut nm = names[i].clone();
                        if ui.add(egui::TextEdit::singleline(&mut nm).desired_width(260.0)).changed() {
                            if let Err(e) = save.set_text("characters_S", i, &nm) {
                                out.status = Some((format!("{e:#}"), false));
                            }
                        }
                    });
                    hint(ui, "Skills and motivation go from 0 to 100.");
                    egui::Grid::new("skills_grid").num_columns(2).show(ui, |ui| {
                        ui.label("Motivation");
                        float_edit(ui, save, "characters_F", base + 3, out);
                        ui.end_row();
                        for (k, label) in data::SKILLS.iter().enumerate() {
                            ui.label(*label);
                            float_edit(ui, save, "characters_F", base + 4 + k, out);
                            ui.end_row();
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Max this person").clicked() {
                            for k in 3..=11 {
                                let _ = save.set_float("characters_F", base + k, 100.0);
                            }
                            out.status = Some(("Person maxed. Press Save changes.".into(), true));
                        }
                        if ui.button("Max everyone").clicked() {
                            for p in 0..st.n {
                                for k in 3..=11 {
                                    let _ = save.set_float("characters_F", p * st.f + k, 100.0);
                                }
                            }
                            out.status = Some(("Everyone maxed. Press Save changes.".into(), true));
                        }
                    });
                    ui.add_space(8.0);
                    egui::CollapsingHeader::new("Positive perks").default_open(true).show(ui, |ui| {
                        egui::Grid::new("perk_grid").num_columns(2).spacing([30.0_f32, 6.0_f32]).show(ui, |ui| {
                            let mut n = 0;
                            for s in data::POSITIVE_SLOTS {
                                if s >= st.p {
                                    continue;
                                }
                                let idx = i * st.p + s;
                                let mut b = save.flag("characters_perks", idx);
                                if ui.checkbox(&mut b, labels.perk(s)).changed() {
                                    if let Err(e) = save.set_flag("characters_perks", idx, b) {
                                        out.status = Some((format!("{e:#}"), false));
                                    }
                                }
                                n += 1;
                                if n % 2 == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                    });
                    egui::CollapsingHeader::new("Negative traits").show(ui, |ui| {
                        hint(ui, "Every other slot is a negative trait.");
                        egui::Grid::new("neg_grid").num_columns(2).spacing([30.0_f32, 6.0_f32]).show(ui, |ui| {
                            let mut n = 0;
                            for s in 0..data::PERK_SLOTS_SHOWN.min(st.p) {
                                if data::POSITIVE_SLOTS.contains(&s) {
                                    continue;
                                }
                                let idx = i * st.p + s;
                                let mut b = save.flag("characters_perks", idx);
                                if ui.checkbox(&mut b, labels.perk(s)).changed() {
                                    if let Err(e) = save.set_flag("characters_perks", idx, b) {
                                        out.status = Some((format!("{e:#}"), false));
                                    }
                                }
                                n += 1;
                                if n % 2 == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                    });
                });
            });
        });
    });
}

fn achievements_ui(ui: &mut egui::Ui, save: &mut Save, labels: &Labels, pal: &Palette, out: &mut Out) {
    let have = save.len(save::ACH_KEY);
    if have == 0 {
        ui.label("This save has no achievement list.");
        return;
    }
    let got = (0..have)
        .filter(|&i| data::ach_used(i) && save.flag(save::ACH_KEY, i))
        .count();
    ui.label(
        RichText::new(
            "Notice: this editor does not use the game's own achievement names. The names below are our \
             own short descriptions of what each one asks for, so they will not match the in-game \
             titles word for word.",
        )
        .color(pal.accent2),
    );
    ui.add_space(4.0);
    ui.label(RichText::new(format!("{got} of {} unlocked in this save", data::ACH_REAL)).strong());
    hint(ui, "In-game only: Steam does not register these.");
    ui.horizontal(|ui| {
        if ui.button("Unlock all").clicked() {
            for i in 0..have {
                if data::ach_used(i) {
                    let _ = save.set_flag(save::ACH_KEY, i, true);
                }
            }
            out.status = Some(("All achievements unlocked. Press Save changes.".into(), true));
        }
        if ui.button("Lock all").clicked() {
            for i in 0..have {
                if data::ach_used(i) {
                    let _ = save.set_flag(save::ACH_KEY, i, false);
                }
            }
            out.status = Some(("All achievements locked. Press Save changes.".into(), true));
        }
    });
    ui.separator();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Grid::new("ach_grid").num_columns(2).spacing([40.0_f32, 6.0_f32]).show(ui, |ui| {
            let mut n = 0;
            for i in 0..have {
                if !data::ach_used(i) {
                    continue;
                }
                let mut b = save.flag(save::ACH_KEY, i);
                if ui.checkbox(&mut b, labels.ach(i)).changed() {
                    if let Err(e) = save.set_flag(save::ACH_KEY, i, b) {
                        out.status = Some((format!("{e:#}"), false));
                    }
                }
                n += 1;
                if n % 2 == 0 {
                    ui.end_row();
                }
            }
        });
    });
}

fn explorer_gate(ui: &mut egui::Ui, ok: &mut bool, tab: &mut Tab, pal: &Palette) {
    ui.add_space(20.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("Experimental area").size(26.0).strong().color(pal.bad));
        ui.add_space(8.0);
        ui.label(
            "This page shows every raw value in the save. Editing them is for experimenting only \
             and might break your game. Keep backups turned on.",
        );
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let pad = ((ui.available_width().min(900.0) - 360.0) / 2.0).max(0.0);
            ui.add_space(pad);
            if ui.button("I understand, show me").clicked() {
                *ok = true;
            }
            if ui.button("Go back").clicked() {
                *tab = Tab::Company;
            }
        });
    });
}

fn explorer_ui(
    ui: &mut egui::Ui,
    save: &mut Save,
    key_idx: &mut usize,
    diff: &[String],
    labels: &Labels,
    pal: &Palette,
    out: &mut Out,
) {
    ui.horizontal(|ui| {
        ui.label("List");
        egui::ComboBox::new("exp_key", "")
            .selected_text(EXPLORER_KEYS[*key_idx])
            .show_ui(ui, |ui| {
                for (i, k) in EXPLORER_KEYS.iter().enumerate() {
                    ui.selectable_value(key_idx, i, *k);
                }
            });
        if ui.button("Compare with original").clicked() {
            out.diff_original = true;
        }
        if ui.button("Compare with a file...").clicked() {
            out.diff_file = true;
        }
    });
    hint(
        ui,
        "To find what a value does: change one thing in the game, save, press Undo changes here to \
         reload, then compare.",
    );
    ui.separator();

    let key = EXPLORER_KEYS[*key_idx];
    let mut changed = false;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if !diff.is_empty() {
            egui::CollapsingHeader::new(format!("Differences ({})", diff.len()))
                .default_open(true)
                .show(ui, |ui| {
                    for d in diff.iter().take(300) {
                        ui.label(RichText::new(d.as_str()).monospace().small());
                    }
                });
            ui.separator();
        }
        if let Some(arr) = save
            .root
            .get_mut(key)
            .and_then(|k| k.get_mut("value"))
            .and_then(|v| v.as_array_mut())
        {
            for (i, v) in arr.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("[{i:>3}]")).monospace());
                    match v {
                        Value::Bool(b) => {
                            if ui.checkbox(b, "").changed() {
                                changed = true;
                            }
                        }
                        Value::String(s) => {
                            if ui.add(egui::TextEdit::singleline(s).desired_width(260.0)).changed() {
                                changed = true;
                            }
                        }
                        Value::Number(n) => {
                            if let Some(mut x) = n.as_i64() {
                                if ui.add(egui::DragValue::new(&mut x).speed(1.0)).changed() {
                                    *n = Number::from(x);
                                    changed = true;
                                }
                            } else if let Some(mut f) = n.as_f64() {
                                if ui.add(egui::DragValue::new(&mut f).speed(0.01)).changed() {
                                    if let Some(nn) = Number::from_f64(f) {
                                        *n = nn;
                                        changed = true;
                                    }
                                }
                            }
                        }
                        other => {
                            ui.label(other.to_string());
                        }
                    }
                    let note: Option<String> = if key == "achivements" {
                        if data::ach_used(i) {
                            Some(labels.ach(i))
                        } else {
                            Some("unused slot".to_string())
                        }
                    } else {
                        known(key, i).map(|s| s.to_string())
                    };
                    if let Some(k) = note {
                        ui.label(RichText::new(k).small().color(pal.accent2));
                    }
                });
            }
        }
    });
    if changed {
        save.dirty = true;
    }
}

fn restore_row(ui: &mut egui::Ui, b: &Backup, title: &str, confirm: &mut Option<PathBuf>, out: &mut Out) {
    ui.horizontal(|ui| {
        ui.label(title);
        if confirm.as_ref() == Some(&b.path) {
            if ui.button("Confirm restore").clicked() {
                out.restore = Some(b.path.clone());
                *confirm = None;
            } else if ui.button("Cancel").clicked() {
                *confirm = None;
            }
        } else if ui.button("Restore").clicked() {
            *confirm = Some(b.path.clone());
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn backups_ui(
    ui: &mut egui::Ui,
    save: &Save,
    backups: &[Backup],
    confirm: &mut Option<PathBuf>,
    backups_on: &mut bool,
    pal: &Palette,
    full: bool,
    out: &mut Out,
) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        card(ui, "Something went wrong in the game?", |ui| {
            ui.label("Put back the original, untouched version of this save. Your current file is kept as a snapshot first.");
            match backups.iter().find(|b| b.tag == "original") {
                Some(b) => {
                    let title = format!("Original (first opened {})", save::fmt_time(b.secs));
                    restore_row(ui, b, &title, confirm, out);
                }
                None => {
                    ui.label("No original backup found for this save.");
                }
            }
        });
        if ui.button("Make a backup now").clicked() {
            out.snapshot = true;
        }
        ui.add_space(8.0);

        if !full {
            hint(ui, "Backups are stored outside the game folder.");
            return;
        }

        ui.label(RichText::new("Earlier versions").strong().size(18.0));
        let mut any = false;
        for b in backups.iter().filter(|b| b.tag != "original") {
            any = true;
            let title = format!("{}   [{}]", save::fmt_time(b.secs), b.tag);
            restore_row(ui, b, &title, confirm, out);
        }
        if !any {
            ui.label(RichText::new("None yet").weak());
        }
        ui.add_space(10.0);

        card(ui, "Backup settings", |ui| {
            hint(
                ui,
                "The original is kept the first time a save is opened, and every save snapshots the \
                 previous file first (newest 25 kept).",
            );
            ui.label(RichText::new(save::backup_dir(&save.path).display().to_string()).small().weak());
            let mut stop = !*backups_on;
            if ui.checkbox(&mut stop, "Stop all future backups").changed() {
                *backups_on = !stop;
                out.prefs_changed = true;
            }
            if stop {
                ui.label(
                    RichText::new("Backups are OFF: saves are overwritten without any safety copy.")
                        .color(pal.bad),
                );
            }
            ui.add_space(4.0);
            if ui.button("Delete all backups this editor ever made...").clicked() {
                out.ask_delete = true;
            }
        });
    });
}
