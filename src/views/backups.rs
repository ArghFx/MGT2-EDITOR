// SPDX-License-Identifier: GPL-3.0-or-later
//! Backups page: restore the original, earlier versions, backup settings.

use eframe::egui;
use eframe::egui::RichText;
use crate::save::Save;
use crate::save::Backup;
use crate::save;
use crate::theme::Palette;
use std::path::PathBuf;
use super::{Out, card, hint};

pub(crate) fn restore_row(ui: &mut egui::Ui, b: &Backup, title: &str, confirm: &mut Option<PathBuf>, out: &mut Out) {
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
pub(crate) fn backups_ui(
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
