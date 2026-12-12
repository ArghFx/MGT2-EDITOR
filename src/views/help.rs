// SPDX-License-Identifier: GPL-3.0-or-later
//! Welcome screen, Help & settings page and the picture-tools terms gate.

use eframe::egui;
use eframe::egui::RichText;
use crate::theme;
use crate::terms;
use crate::Edition;
use crate::prefs::{Prefs, UiSize};
use super::{Out, card, hint};

pub(crate) const HELP_PATHS: &str = "\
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


pub(crate) fn welcome_ui(ui: &mut egui::Ui) {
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

pub(crate) fn help_ui(ui: &mut egui::Ui, prefs: &mut Prefs, edition: Edition, log: &[(bool, String)], out: &mut Out) {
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

pub(crate) fn pics_gate(ui: &mut egui::Ui, prefs: &mut Prefs, out: &mut Out) {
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
