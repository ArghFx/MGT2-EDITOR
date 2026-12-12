// SPDX-License-Identifier: GPL-3.0-or-later
//! People page: names, motivation, skills and perks.

use eframe::egui;
use eframe::egui::RichText;
use crate::save::Save;
use crate::labels::Labels;
use crate::data;
use super::{Out, hint, float_edit};

pub(crate) fn people_ui(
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
                            out.report(save.set_text("characters_S", i, &nm));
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
                            out.say(true, "Person maxed. Press Save changes.");
                        }
                        if ui.button("Max everyone").clicked() {
                            for p in 0..st.n {
                                for k in 3..=11 {
                                    let _ = save.set_float("characters_F", p * st.f + k, 100.0);
                                }
                            }
                            out.say(true, "Everyone maxed. Press Save changes.");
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
                                    out.report(save.set_flag("characters_perks", idx, b));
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
                                    out.report(save.set_flag("characters_perks", idx, b));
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
