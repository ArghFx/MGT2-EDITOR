// SPDX-License-Identifier: GPL-3.0-or-later
//! Colour themes + bigger fonts.

use eframe::egui::{self, Color32, FontId, Rounding, Stroke, TextStyle, Visuals};

pub struct Palette {
    pub name: &'static str,
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub widget: Color32,
    pub hover: Color32,
    pub text: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub good: Color32,
    pub bad: Color32,
}

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub static PALETTES: [Palette; 11] = [
    Palette { name: "Dark", dark: true, bg: c(22, 24, 29), panel: c(31, 34, 41), widget: c(48, 52, 62), hover: c(64, 70, 84), text: c(225, 228, 235), accent: c(90, 160, 255), accent2: c(255, 196, 86), good: c(110, 200, 130), bad: c(240, 110, 110) },
    Palette { name: "Light", dark: false, bg: c(255, 255, 255), panel: c(243, 244, 247), widget: c(226, 229, 236), hover: c(208, 214, 226), text: c(30, 33, 40), accent: c(36, 99, 235), accent2: c(190, 100, 0), good: c(22, 140, 70), bad: c(200, 40, 40) },
    // Finnish flag: white + blue (#003580). Errors stay red so they remain readable.
    Palette { name: "Finnish", dark: false, bg: c(255, 255, 255), panel: c(247, 250, 255), widget: c(222, 233, 250), hover: c(196, 214, 244), text: c(0, 53, 128), accent: c(0, 53, 128), accent2: c(0, 53, 128), good: c(0, 53, 128), bad: c(180, 30, 30) },
    Palette { name: "Cyberpunk", dark: true, bg: c(8, 8, 18), panel: c(18, 13, 32), widget: c(38, 22, 62), hover: c(70, 30, 100), text: c(228, 240, 255), accent: c(255, 42, 109), accent2: c(0, 240, 255), good: c(5, 255, 161), bad: c(252, 238, 10) },
    Palette { name: "Dracula", dark: true, bg: c(33, 34, 44), panel: c(40, 42, 54), widget: c(68, 71, 90), hover: c(98, 114, 164), text: c(248, 248, 242), accent: c(189, 147, 249), accent2: c(255, 121, 198), good: c(80, 250, 123), bad: c(255, 85, 85) },
    Palette { name: "Nord", dark: true, bg: c(46, 52, 64), panel: c(59, 66, 82), widget: c(67, 76, 94), hover: c(76, 86, 106), text: c(236, 239, 244), accent: c(136, 192, 208), accent2: c(235, 203, 139), good: c(163, 190, 140), bad: c(191, 97, 106) },
    Palette { name: "Gruvbox", dark: true, bg: c(40, 40, 40), panel: c(50, 48, 47), widget: c(80, 73, 69), hover: c(102, 92, 84), text: c(235, 219, 178), accent: c(250, 189, 47), accent2: c(254, 128, 25), good: c(184, 187, 38), bad: c(251, 73, 52) },
    Palette { name: "Solarized Dark", dark: true, bg: c(0, 43, 54), panel: c(7, 54, 66), widget: c(18, 72, 86), hover: c(34, 96, 112), text: c(147, 161, 161), accent: c(38, 139, 210), accent2: c(181, 137, 0), good: c(133, 153, 0), bad: c(220, 50, 47) },
    Palette { name: "Catppuccin Mocha", dark: true, bg: c(24, 24, 37), panel: c(30, 30, 46), widget: c(49, 50, 68), hover: c(69, 71, 90), text: c(205, 214, 244), accent: c(203, 166, 247), accent2: c(250, 179, 135), good: c(166, 227, 161), bad: c(243, 139, 168) },
    Palette { name: "Tokyo Night", dark: true, bg: c(22, 22, 30), panel: c(26, 27, 38), widget: c(41, 46, 66), hover: c(59, 66, 97), text: c(192, 202, 245), accent: c(122, 162, 247), accent2: c(224, 175, 104), good: c(158, 206, 106), bad: c(247, 118, 142) },
    Palette { name: "Plain", dark: true, bg: c(0, 0, 0), panel: c(0, 0, 0), widget: c(28, 28, 28), hover: c(60, 60, 60), text: c(255, 255, 255), accent: c(255, 255, 255), accent2: c(170, 170, 170), good: c(255, 255, 255), bad: c(255, 255, 255) },
];

pub fn find(name: &str) -> &'static Palette {
    PALETTES.iter().find(|p| p.name == name).unwrap_or(&PALETTES[0])
}

/// Readable text colour on top of `c`.
pub fn on(c: Color32) -> Color32 {
    let l = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    if l > 150.0 {
        Color32::from_rgb(20, 22, 28)
    } else {
        Color32::WHITE
    }
}

pub fn apply(ctx: &egui::Context, p: &Palette, scale: f32) {
    let mut v = if p.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.widget;
    v.hyperlink_color = p.accent;
    v.window_stroke = Stroke::new(1.0_f32, p.widget);
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0_f32, on(p.accent));

    let r = Rounding::same(8.0);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.widget);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    w.noninteractive.rounding = r;

    w.inactive.bg_fill = p.widget;
    w.inactive.weak_bg_fill = p.widget;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, p.widget);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    w.inactive.rounding = r;

    w.hovered.bg_fill = p.hover;
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    w.hovered.fg_stroke = Stroke::new(1.5_f32, p.text);
    w.hovered.rounding = r;

    w.active.bg_fill = p.accent;
    w.active.weak_bg_fill = p.accent;
    w.active.bg_stroke = Stroke::new(1.0_f32, p.accent2);
    w.active.fg_stroke = Stroke::new(2.0_f32, on(p.accent));
    w.active.rounding = r;

    w.open.bg_fill = p.widget;
    w.open.weak_bg_fill = p.widget;
    w.open.fg_stroke = Stroke::new(1.0_f32, p.text);
    w.open.rounding = r;

    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, FontId::proportional(30.0)),
            (TextStyle::Body, FontId::proportional(18.0)),
            (TextStyle::Button, FontId::proportional(18.0)),
            (TextStyle::Small, FontId::proportional(14.0)),
            (TextStyle::Monospace, FontId::monospace(16.0)),
        ]
        .into_iter()
        .collect();
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
    });
    ctx.set_zoom_factor(scale);
}
