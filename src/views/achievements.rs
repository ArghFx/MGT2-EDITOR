// SPDX-License-Identifier: GPL-3.0-or-later
//! Achievements page (in-game flags only).

use eframe::egui;
use eframe::egui::RichText;
use crate::save::Save;
use crate::save;
use crate::labels::Labels;
use crate::theme::Palette;
use crate::data;
use super::{Out, hint};

pub(crate) fn achievements_ui(ui: &mut egui::Ui, save: &mut Save, labels: &Labels, pal: &Palette, out: &mut Out) {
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
            out.say(true, "All achievements unlocked. Press Save changes.");
        }
        if ui.button("Lock all").clicked() {
            for i in 0..have {
                if data::ach_used(i) {
                    let _ = save.set_flag(save::ACH_KEY, i, false);
                }
            }
            out.say(true, "All achievements locked. Press Save changes.");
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
                    out.report(save.set_flag(save::ACH_KEY, i, b));
                }
                n += 1;
                if n % 2 == 0 {
                    ui.end_row();
                }
            }
        });
    });
}
