// SPDX-License-Identifier: GPL-3.0-or-later
//! Advanced page: every raw value in the save, behind an experimental warning.

use eframe::egui;
use eframe::egui::RichText;
use serde_json::{Number, Value};
use crate::save::Save;
use crate::labels::Labels;
use crate::theme::Palette;
use crate::data;
use crate::app::Tab;
use super::{Out, hint};

pub(crate) const EXPLORER_KEYS: [&str; 10] = [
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


/// What we know about individual slots (shown in the Advanced tab).
pub(crate) fn known(key: &str, idx: usize) -> Option<&'static str> {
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

pub(crate) fn explorer_gate(ui: &mut egui::Ui, ok: &mut bool, tab: &mut Tab, pal: &Palette) {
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

pub(crate) fn explorer_ui(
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
