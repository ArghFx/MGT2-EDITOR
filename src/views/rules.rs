// SPDX-License-Identifier: GPL-3.0-or-later
//! Game-rules page: difficulty, speed, competition, randomness options and presets.

use eframe::egui;
use crate::save::Save;
use crate::data;
use super::{Out, card, hint, num_edit, combo_int};

pub(crate) fn rules_ui(ui: &mut egui::Ui, save: &mut Save, preset_name: &mut String, full: bool, out: &mut Out) {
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
                            out.report(save.set_float("globals_float", 6, *v));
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
                        out.report(save.set_float("globals_float", 6, r));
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
                    out.report(save.set_int("globals_int", 14, v));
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
                        out.report(save.set_flag("globals_bool", *slot, b));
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
