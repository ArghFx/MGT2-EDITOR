// SPDX-License-Identifier: GPL-3.0-or-later
//! The pages of the editor (one file per tab) and the small widgets they share.

use eframe::egui;
use eframe::egui::RichText;
use crate::save::Save;
use crate::theme::Palette;
use crate::theme;
use std::path::PathBuf;

mod achievements;
mod advanced;
mod backups;
mod banner;
mod company;
mod help;
mod people;
mod rules;

pub(crate) use achievements::achievements_ui;
pub(crate) use advanced::{explorer_gate, explorer_ui, EXPLORER_KEYS};
pub(crate) use backups::backups_ui;
pub(crate) use banner::banner_job;
pub(crate) use company::company_ui;
pub(crate) use help::{help_ui, pics_gate, welcome_ui};
pub(crate) use people::people_ui;
pub(crate) use rules::rules_ui;

/// Deferred actions collected while drawing the UI.
#[derive(Default)]
pub(crate) struct Out {
    pub(crate) status: Option<(String, bool)>,
    pub(crate) reload: bool,
    pub(crate) refresh_backups: bool,
    pub(crate) restore: Option<PathBuf>,
    pub(crate) snapshot: bool,
    pub(crate) ask_delete: bool,
    pub(crate) diff_original: bool,
    pub(crate) diff_file: bool,
    pub(crate) prefs_changed: bool,
    pub(crate) autodetect: Option<bool>,
    pub(crate) preset_export: bool,
    pub(crate) preset_apply: bool,
}

impl Out {
    /// Shows an error message if the result is an error.
    pub(crate) fn report(&mut self, r: anyhow::Result<()>) {
        if let Err(e) = r {
            self.status = Some((format!("{e:#}"), false));
        }
    }

    /// Shows a short message.
    pub(crate) fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.status = Some((text.into(), ok));
    }
}

pub(crate) fn fmt(n: i64) -> String {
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

/// Runs `add` normally when there is at least `min_width` of room; otherwise puts it in a
/// sideways-scrolling area with a fixed width so nothing is cut off.
pub(crate) fn h_scroll(ui: &mut egui::Ui, min_width: f32, add: impl FnOnce(&mut egui::Ui)) {
    if ui.available_width() >= min_width {
        add(ui);
    } else {
        egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(min_width);
            add(ui);
        });
    }
}

pub(crate) fn primary_button(ui: &mut egui::Ui, pal: &Palette, text: &str, enabled: bool) -> bool {
    let b = egui::Button::new(RichText::new(text).strong().color(theme::on(pal.accent)))
        .fill(pal.accent)
        .min_size(egui::vec2(150.0, 34.0));
    ui.add_enabled(enabled, b).clicked()
}

pub(crate) fn num_edit(ui: &mut egui::Ui, v: &mut i64, min: i64, max: i64, speed: f64) -> bool {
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
pub(crate) fn plain_int(ui: &mut egui::Ui, save: &mut Save, key: &str, idx: usize, min: i64, max: i64, out: &mut Out) {
    let mut v = save.int(key, idx).unwrap_or(min);
    if ui.add(egui::DragValue::new(&mut v).range(min..=max).speed(1.0)).changed() {
        out.report(save.set_int(key, idx, v));
    }
}

pub(crate) fn card(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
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

pub(crate) fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).small().weak());
}

/// Drop-down bound to an integer slot.
pub(crate) fn combo_int(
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
                out.report(save.set_int(key, idx, *v));
            }
        }
    });
}

pub(crate) fn float_edit(ui: &mut egui::Ui, save: &mut Save, key: &str, flat: usize, out: &mut Out) {
    let mut v = save.float(key, flat).unwrap_or(0.0);
    if ui
        .add(egui::DragValue::new(&mut v).range(0.0..=100.0).speed(0.5).max_decimals(1))
        .changed()
    {
        let r = (v * 10.0).round() / 10.0;
        out.report(save.set_float(key, flat, r));
    }
}
