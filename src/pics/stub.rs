// SPDX-License-Identifier: GPL-3.0-or-later
use crate::theme::Palette;
use eframe::egui;

#[derive(Default)]
pub struct PicsState;

pub fn ui(
    ui: &mut egui::Ui,
    _ctx: &egui::Context,
    _st: &mut PicsState,
    _pal: &Palette,
    _backups_on: bool,
) -> Option<(String, bool)> {
    ui.label("The picture tools are only part of the Creator edition.");
    None
}
