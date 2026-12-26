//! Visual live galleries inside the Ribbon: Styles cards, Quick Fonts, Color swatches,
//! Pens, Symbols, and Document Theme swatches.

use bharat_design::{BharatTheme, Palette};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Sense, Stroke, StrokeKind, Ui, Vec2};
use serde_json::json;

use crate::RibbonAction;
use crate::helpers::{cmd_p, insert_text, swatch_btn, sym_chip};

/// Quick font families offered in the Home › Font dropdown (Latin + Indic ready).
pub const QUICK_FONTS: &[&str] = &[
    "Noto Sans",
    "Noto Serif",
    "Noto Sans Devanagari",
    "Noto Sans Tamil",
    "Noto Sans Bengali",
    "Noto Sans Telugu",
    "Noto Sans Gujarati",
    "Liberation Sans",
    "Inter",
    "Georgia",
    "Times New Roman",
];

/// Quick font sizes matching MS Office.
pub const QUICK_SIZES: &[f32] = &[8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 36.0, 48.0];

/// Curated color swatches including Indian Tricolour accents.
pub const TEXT_COLORS: &[(&str, &str, [u8; 3])] = &[
    ("Black", "000000", [0x00, 0x00, 0x00]),
    ("Ashoka Navy", "000080", [0x00, 0x00, 0x80]),
    ("Word Blue", "185ABD", [0x18, 0x5A, 0xBD]),
    ("Saffron", "E8710A", [0xE8, 0x71, 0x0A]),
    ("India Green", "138808", [0x13, 0x88, 0x08]),
    ("Crimson", "B91C1C", [0xB9, 0x1C, 0x1C]),
];

/// Highlighter marker colors.
pub const HIGHLIGHT_COLORS: &[(&str, &str, [u8; 3])] = &[
    ("Yellow", "yellow", [0xFE, 0xF0, 0x8A]),
    ("Green", "green", [0xBB, 0xF7, 0xD0]),
    ("Cyan", "cyan", [0xA5, 0xF3, 0xFC]),
    ("Pink", "magenta", [0xFB, 0xCF, 0xE8]),
];

/// Draw visual Styles Gallery cards (`Normal`, `No Spacing`, `Title`, `Subtitle`, `Heading 1`, `Heading 2`).
pub fn styles_gallery(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    let cards: &[(&str, &str, f32, bool, Color32)] = &[
        ("Normal", "Normal", 11.0, false, pal.ink),
        ("Title", "Title", 14.0, true, pal.accent),
        ("Subtitle", "Subtitle", 10.5, false, pal.ink_muted),
        ("Heading 1", "Heading 1", 12.5, true, pal.accent),
        ("Heading 2", "Heading 2", 11.5, true, pal.ink),
    ];
    for (display, id, sz, bold, col) in cards {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(60.0, 44.0), Sense::click());
        let bg = if resp.hovered() { pal.accent_soft } else { pal.card_alt };
        let brd = if resp.hovered() { Stroke::new(1.4, pal.accent) } else { Stroke::new(1.0, pal.border) };
        ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
        ui.painter().rect_stroke(rect, CornerRadius::same(7), brd, StrokeKind::Inside);
        let sample = if *bold { "AaBb" } else { "Aa" };
        ui.painter().text(
            Pos2::new(rect.center().x, rect.min.y + 16.0),
            Align2::CENTER_CENTER,
            sample,
            FontId::proportional(*sz),
            *col,
        );
        ui.painter().text(
            Pos2::new(rect.center().x, rect.max.y - 10.0),
            Align2::CENTER_CENTER,
            *display,
            FontId::proportional(9.2),
            pal.ink_muted,
        );
        if resp.on_hover_text(format!("Apply {display} style")).clicked() {
            cmd_p(actions, "para.style", json!({"style": id}));
        }
    }
}

/// Compact color swatch strip for Font Color or Shading.
pub fn font_color_strip(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (name, hex, [r, g, b]) in TEXT_COLORS {
            if swatch_btn(ui, Color32::from_rgb(*r, *g, *b), name, pal) {
                cmd_p(actions, "format.color", json!({"color": hex}));
            }
        }
    });
}

/// Compact highlight marker strip.
pub fn highlight_strip(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (name, key, [r, g, b]) in HIGHLIGHT_COLORS {
            if swatch_btn(ui, Color32::from_rgb(*r, *g, *b), &format!("Highlight: {name}"), pal) {
                cmd_p(actions, "format.highlight", json!({"color": key}));
            }
        }
    });
}

/// Compact theme preset quick-picker strip shown in Design › Document Themes.
pub fn theme_swatch_strip(ui: &mut Ui, active: BharatTheme, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    for theme in BharatTheme::ALL.iter().take(6) {
        let p = theme.palette();
        let selected = *theme == active;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(56.0, 44.0), Sense::click());
        let brd = if selected { Stroke::new(2.0, pal.saffron) } else { Stroke::new(1.0, pal.border) };
        ui.painter().rect_filled(rect, CornerRadius::same(7), p.desk);
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), 12.0)),
            CornerRadius::same(6),
            p.header_top,
        );
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.min + Vec2::new(5.0, 16.0), Vec2::new(rect.width() - 10.0, 14.0)),
            CornerRadius::same(3),
            p.card,
        );
        ui.painter().rect_stroke(rect, CornerRadius::same(7), brd, StrokeKind::Inside);
        ui.painter().text(
            Pos2::new(rect.center().x, rect.max.y - 7.0),
            Align2::CENTER_CENTER,
            theme.label().split(' ').next().unwrap_or(""),
            FontId::proportional(8.8),
            p.ink,
        );
        if resp.on_hover_text(theme.label()).clicked() {
            actions.push(RibbonAction::SelectTheme(*theme));
        }
    }
}

/// Quick symbol strip for Insert › Symbols and Equation tabs.
pub fn quick_symbol_strip(ui: &mut Ui, pal: &Palette, syms: &[(&str, &str)], actions: &mut Vec<RibbonAction>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
        for (sym, tip) in syms {
            if sym_chip(ui, pal, sym, tip) {
                insert_text(actions, sym);
            }
        }
    });
}
