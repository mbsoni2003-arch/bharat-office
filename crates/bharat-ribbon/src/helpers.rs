//! Shared button helpers, KeyTip mappings, and command emission helpers for `bharat-ribbon`.

use bharat_design::Palette;
use bharat_icons::{IconKind, draw_icon};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use serde_json::{Value, json};

use crate::RibbonAction;

/// Unique KeyTip badges for every primary tab in the Ribbon strip.
pub const PRIMARY_KEYTIPS: &[(&str, &str)] = &[
    ("File", "F"),
    ("Home", "H"),
    ("Insert", "N"),
    ("Draw", "JI"),
    ("Design", "G"),
    ("Layout", "P"),
    ("References", "S"),
    ("Mailings", "M"),
    ("Review", "R"),
    ("View", "W"),
    ("Indic", "I"),
    ("Developer", "L"),
    ("Citations", "C"),
    ("Help", "Y"),
];

/// Contextual tab badges (drawn with a subtle Saffron/Accent header pill).
pub const CONTEXTUAL_KEYTIPS: &[(&str, &str)] = &[
    ("Table Design", "JT"),
    ("Table Layout", "JL"),
    ("Picture Format", "JP"),
    ("Shape Format", "JD"),
    ("Equation", "JE"),
    ("Chart Design", "JC"),
    ("SmartArt Design", "JS"),
];

/// Look up the KeyTip code for a tab name.
pub fn tab_keytip(name: &str) -> Option<&'static str> {
    PRIMARY_KEYTIPS
        .iter()
        .chain(CONTEXTUAL_KEYTIPS.iter())
        .find(|(tab, _)| *tab == name)
        .map(|(_, code)| *code)
}

/// Helper to push a simple engine command with empty params.
pub fn cmd(actions: &mut Vec<RibbonAction>, id: &'static str) {
    actions.push(RibbonAction::Command { id: id.to_string(), params: json!({}) });
}

/// Helper to push an engine command with JSON params.
pub fn cmd_p(actions: &mut Vec<RibbonAction>, id: &'static str, params: Value) {
    actions.push(RibbonAction::Command { id: id.to_string(), params });
}

/// Helper to push an `insertText` action.
pub fn insert_text(actions: &mut Vec<RibbonAction>, text: &str) {
    cmd_p(actions, "text.insert", json!({"text": text}));
}

/// Large stacked ribbon button with a vector icon on top and crisp short label below.
pub fn large_btn(ui: &mut Ui, pal: &Palette, icon: IconKind, label: &str, tip: &str) -> bool {
    large_btn_tinted(ui, pal, icon, pal.accent, label, tip)
}

/// Large stacked ribbon button with an explicit semantic icon color (e.g. India Green / Saffron).
pub fn large_btn_tinted(
    ui: &mut Ui,
    pal: &Palette,
    icon: IconKind,
    icon_color: Color32,
    label: &str,
    tip: &str,
) -> bool {
    let w = (label.len() as f32 * 5.8 + 18.0).max(52.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 50.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(7), pal.card_hover);
    }
    let ir = Rect::from_center_size(Pos2::new(rect.center().x, rect.min.y + 17.0), Vec2::splat(22.0));
    draw_icon(ui.painter(), ir, icon, icon_color);
    ui.painter().text(
        Pos2::new(rect.center().x, rect.max.y - 10.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(10.5),
        pal.ink,
    );
    resp.on_hover_text(tip).clicked()
}

/// Compact horizontal row button with small vector icon and label.
pub fn small_row(ui: &mut Ui, pal: &Palette, icon: IconKind, label: &str, tip: &str) -> bool {
    small_row_tinted(ui, pal, icon, pal.ink, label, tip)
}

/// Compact horizontal row button with an explicit semantic icon tint.
pub fn small_row_tinted(
    ui: &mut Ui,
    pal: &Palette,
    icon: IconKind,
    icon_color: Color32,
    label: &str,
    tip: &str,
) -> bool {
    let w = (label.len() as f32 * 6.0 + 26.0).max(54.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 20.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), pal.card_hover);
    }
    let ir = Rect::from_center_size(Pos2::new(rect.min.x + 10.0, rect.center().y), Vec2::splat(13.0));
    draw_icon(ui.painter(), ir, icon, icon_color);
    ui.painter().text(
        Pos2::new(rect.min.x + 21.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.0),
        pal.ink,
    );
    resp.on_hover_text(tip).clicked()
}

/// Compact text-only ribbon button.
pub fn small_btn(ui: &mut Ui, pal: &Palette, label: &str, tip: &str) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(11.0).color(pal.ink))
            .fill(Color32::TRANSPARENT)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 19.0)),
    )
    .on_hover_text(tip)
    .clicked()
}

/// Tiny clickable color swatch square (used for Font Color, Highlight, Pens, Shading, Borders).
/// Uses a high-contrast hairline border on dark themes so pure-black swatches remain clearly visible.
pub fn swatch_btn(ui: &mut Ui, color: Color32, tip: &str, pal: &Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
    ui.painter().rect_filled(rect, CornerRadius::same(4), color);
    let luma = (color.r() as u32 * 299 + color.g() as u32 * 587 + color.b() as u32 * 114) / 1000;
    let base_border = if pal.is_dark && luma < 60 {
        Color32::from_white_alpha(95)
    } else if !pal.is_dark && luma > 220 {
        Color32::from_black_alpha(65)
    } else {
        pal.border
    };
    let stroke = if resp.hovered() { Stroke::new(1.8, pal.saffron) } else { Stroke::new(1.0, base_border) };
    ui.painter().rect_stroke(rect, CornerRadius::same(4), stroke, StrokeKind::Inside);
    resp.on_hover_text(tip).clicked()
}

/// Clickable icon button with live active-state highlight pill (for Alignment, Lists, etc.).
pub fn icon_toggle_button(
    ui: &mut Ui,
    kind: IconKind,
    size: f32,
    active: bool,
    pal: &Palette,
    tip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(6), pal.accent_soft);
        ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, pal.accent), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), pal.card_hover);
    }
    let col = if active { pal.accent } else { pal.ink };
    draw_icon(ui.painter(), rect.shrink(size * 0.2), kind, col);
    resp.on_hover_text(tip).clicked()
}

/// Classic MS Office vector diagonal dialog box launcher arrow (no missing Unicode glyphs).
pub fn launcher_btn(ui: &mut Ui, pal: &Palette, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(5), pal.card_hover);
    }
    let col = if resp.hovered() { pal.accent } else { pal.ink_muted };
    let st = Stroke::new(1.25, col);
    let r = rect.shrink(5.0);
    // Tiny box corner + diagonal south-east arrow.
    ui.painter().line_segment([r.min, Pos2::new(r.max.x - 1.5, r.min.y)], st);
    ui.painter().line_segment([r.min, Pos2::new(r.min.x, r.max.y - 1.5)], st);
    ui.painter().line_segment([r.min + Vec2::new(2.0, 2.0), r.max], st);
    ui.painter().line_segment([Pos2::new(r.max.x - 4.0, r.max.y), r.max], st);
    ui.painter().line_segment([Pos2::new(r.max.x, r.max.y - 4.0), r.max], st);
    resp.on_hover_text(tip).clicked()
}

/// Tiny symbol chip button (used for Equation, Quick Symbols, Rupee, Legal marks).
pub fn sym_chip(ui: &mut Ui, pal: &Palette, sym: &str, tip: &str) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(sym).size(12.5).strong().color(pal.ink))
            .fill(pal.card_alt)
            .stroke(Stroke::new(0.8, pal.divider))
            .corner_radius(CornerRadius::same(5))
            .min_size(Vec2::new(24.0, 22.0)),
    )
    .on_hover_text(tip)
    .clicked()
}
