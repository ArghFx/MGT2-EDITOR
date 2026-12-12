// SPDX-License-Identifier: GPL-3.0-or-later
//! Company page: cash, loan, fans, reputation and the in-game date.

use eframe::egui;
use eframe::egui::RichText;
use crate::save::Save;
use crate::theme::Palette;
use crate::data;
use super::{Out, card, hint, num_edit, plain_int};

pub(crate) fn company_ui(ui: &mut egui::Ui, save: &mut Save, pal: &Palette, out: &mut Out) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        card(ui, "Cash", |ui| {
            ui.horizontal(|ui| {
                let mut v = save.int("globals_long", 0).unwrap_or(0);
                if num_edit(ui, &mut v, -999_999_999_999_999, 999_999_999_999_999, 100_000.0) {
                    out.report(save.set_int("globals_long", 0, v));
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
                    out.report(save.set_int("globals_long", 1, v));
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
                    out.report(save.set_fans_total(v));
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
                    out.report(save.set_int("globals_int", 53, v));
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
