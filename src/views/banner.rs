// SPDX-License-Identifier: GPL-3.0-or-later
//! The ASCII logo.

use crate::theme::Palette;
use eframe::egui::{text::LayoutJob, Color32, FontId, TextFormat};

const BANNER: &str = include_str!("../banner.txt");

fn banner_lines() -> Vec<String> {
    let lines: Vec<&str> = BANNER.lines().map(|l| l.trim_end()).collect();
    let indent = lines
        .iter()
        .filter(|l| !l.is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut v: Vec<String> = lines
        .iter()
        .map(|l| if l.len() >= indent { l[indent..].to_string() } else { String::new() })
        .collect();
    while v.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        v.pop();
    }
    while v.first().map(|l| l.trim().is_empty()).unwrap_or(false) {
        v.remove(0);
    }
    v
}

pub(crate) fn banner_job(p: &Palette, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(size);
    let tf = |c: Color32| TextFormat { font_id: font.clone(), color: c, ..Default::default() };
    for line in banner_lines() {
        match line.find("MGT2 EDITOR") {
            Some(pos) => {
                job.append(&line[..pos], 0.0, tf(p.accent));
                job.append("MGT2 EDITOR", 0.0, tf(p.accent2));
                job.append(&line[pos + 11..], 0.0, tf(p.accent));
            }
            None => job.append(&line, 0.0, tf(p.accent)),
        }
        job.append("\n", 0.0, tf(p.accent));
    }
    job
}
