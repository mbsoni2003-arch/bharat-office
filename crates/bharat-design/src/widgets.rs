//! Reusable high-craft Fluent/Tricolour UI widgets shared across Bharat Office apps.

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::palette::{BharatTheme, Palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

#[derive(Clone, Copy, Debug)]
pub struct KeytipAnchor {
    pub pos: Pos2,
    pub code: &'static str,
}

/// Primary accent button (rounded, solid fill, crisp hover/press feedback).
pub fn accent_button(ui: &mut Ui, label: &str, pal: &Palette) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(12.5).strong().color(pal.accent_ink))
            .fill(pal.accent)
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 30.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

/// Ribbon tab pill with crisp Saffron/Accent underline when active.
pub fn ribbon_tab_button(ui: &mut Ui, label: &str, active: bool, pal: &Palette) -> egui::Response {
    let txt_color = if active { pal.accent } else { pal.ink_muted };
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(label).size(12.5).strong().color(txt_color))
            .fill(if active { pal.accent_soft } else { Color32::TRANSPARENT })
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 24.0)),
    );
    if active {
        let bar_color = if pal.show_tricolour { pal.saffron } else { pal.accent };
        let bar = Rect::from_min_max(
            Pos2::new(resp.rect.min.x + 8.0, resp.rect.max.y - 2.5),
            Pos2::new(resp.rect.max.x - 8.0, resp.rect.max.y),
        );
        ui.painter().rect_filled(bar, CornerRadius::same(2), bar_color);
    }
    resp
}

/// Toggle chip used for Bold / Italic / Underline / Alignment / List buttons.
pub fn format_toggle_chip(ui: &mut Ui, label: &str, active: bool, bold: bool, italic: bool, tip: &str, pal: &Palette) -> bool {
    let mut rt = egui::RichText::new(label).size(12.0).color(if active { pal.accent } else { pal.ink });
    if bold {
        rt = rt.strong();
    }
    if italic {
        rt = rt.italics();
    }
    let fill = if active { pal.accent_soft } else { pal.card_alt };
    let stroke = Stroke::new(1.0, if active { pal.accent } else { pal.divider });
    ui.add(egui::Button::new(rt).fill(fill).stroke(stroke).corner_radius(CornerRadius::same(6)).min_size(Vec2::new(26.0, 22.0)))
        .on_hover_text(tip)
        .clicked()
}

/// Vertical hairline separator between MS Office ribbon groups.
pub fn group_divider(ui: &mut Ui, height: f32, pal: &Palette) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, height), Sense::hover());
    ui.painter().line_segment([Pos2::new(r.center().x, r.min.y + 4.0), Pos2::new(r.center().x, r.max.y - 4.0)], Stroke::new(1.0, pal.divider));
}

/// Single-source-of-truth Ribbon geometry constants.
pub const RIBBON_CARD_H: f32 = 152.0;
pub const RIBBON_CONTENT_MIN_H: f32 = 72.0;
pub const RIBBON_LABEL_H: f32 = 16.0;

/// Framed MS Office ribbon group with bottom micro-label and trailing hairline.
/// The label always sits strictly below the tallest control row (never overlapping).
pub fn ribbon_group(ui: &mut Ui, title: &str, pal: &Palette, body: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let top_y = ui.cursor().min.y;
        let inner = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            body(ui);
        });
        let min_content_bottom = top_y + RIBBON_CONTENT_MIN_H;
        let content_bottom = inner.response.rect.max.y.max(min_content_bottom);
        let gap = (content_bottom - inner.response.rect.max.y).max(0.0);
        if gap > 0.0 {
            ui.add_space(gap);
        }
        let w = inner.response.rect.width().max(title.len() as f32 * 5.9 + 10.0);
        let (lbl_rect, _) = ui.allocate_exact_size(Vec2::new(w, RIBBON_LABEL_H), Sense::hover());
        ui.painter().text(
            Pos2::new(inner.response.rect.min.x + w * 0.5, lbl_rect.center().y),
            Align2::CENTER_CENTER,
            title,
            FontId::proportional(10.0),
            pal.ink_muted,
        );
    });
    group_divider(ui, RIBBON_CONTENT_MIN_H + RIBBON_LABEL_H - 4.0, pal);
}

/// Backstage navigation rail button rendered in crisp white ink over Ashoka Navy.
pub fn nav_rail_button(ui: &mut Ui, label: &str, active: bool, pal: &Palette) -> bool {
    let fill = if active { Color32::from_white_alpha(36) } else { Color32::TRANSPARENT };
    let resp = ui
        .add(
            egui::Button::new(egui::RichText::new(label).size(13.0).strong().color(pal.header_ink))
                .fill(fill)
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(196.0, 32.0)),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if active {
        let mark_col = if pal.show_tricolour { pal.saffron } else { pal.header_ink };
        let mark = Rect::from_min_max(
            Pos2::new(resp.rect.min.x + 2.0, resp.rect.min.y + 6.0),
            Pos2::new(resp.rect.min.x + 5.0, resp.rect.max.y - 6.0),
        );
        ui.painter().rect_filled(mark, CornerRadius::same(2), mark_col);
    }
    resp.clicked()
}

/// Small semantic status pill used in headers, status bar, and inspector dialogs.
pub fn status_pill(ui: &mut Ui, text: &str, tone: BadgeTone, pal: &Palette) -> egui::Response {
    let (bg, border, fg) = match tone {
        BadgeTone::Neutral => (Color32::from_white_alpha(26), Stroke::NONE, pal.status_ink),
        BadgeTone::Accent => (
            Color32::from_white_alpha(48),
            Stroke::new(1.0, if pal.show_tricolour { pal.saffron } else { pal.status_ink }),
            pal.status_ink,
        ),
        BadgeTone::Success => (Color32::from_rgba_unmultiplied(pal.green.r(), pal.green.g(), pal.green.b(), 64), Stroke::new(1.0, Color32::from_white_alpha(52)), pal.status_ink),
        BadgeTone::Warning => (Color32::from_rgba_unmultiplied(pal.saffron.r(), pal.saffron.g(), pal.saffron.b(), 72), Stroke::new(1.0, Color32::from_white_alpha(52)), pal.status_ink),
        BadgeTone::Danger => (Color32::from_rgba_unmultiplied(pal.danger.r(), pal.danger.g(), pal.danger.b(), 78), Stroke::new(1.0, Color32::from_white_alpha(52)), pal.status_ink),
    };
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(11.0).strong().color(fg))
            .fill(bg)
            .stroke(border)
            .corner_radius(CornerRadius::same(10))
            .min_size(Vec2::new(0.0, 20.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Floating toast notification banner rendered at bottom-right when needed.
pub fn toast_banner(painter: &egui::Painter, rect: Rect, text: &str, tone: BadgeTone, pal: &Palette) {
    let accent = match tone {
        BadgeTone::Success => pal.green,
        BadgeTone::Warning => pal.saffron,
        BadgeTone::Danger => pal.danger,
        _ => pal.accent,
    };
    painter.rect_filled(rect, CornerRadius::same(9), pal.card);
    painter.rect_stroke(rect, CornerRadius::same(9), Stroke::new(1.0, pal.border), StrokeKind::Inside);
    let strip = Rect::from_min_max(rect.min, Pos2::new(rect.min.x + 4.0, rect.max.y));
    painter.rect_filled(strip, CornerRadius::same(4), accent);
    painter.text(Pos2::new(rect.min.x + 14.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(12.0), pal.ink);
}

/// Paint a crisp keyboard KeyTip badge (shown on `Alt` / `F10`).
pub fn keytip_badge(painter: &egui::Painter, anchor: KeytipAnchor, pal: &Palette) {
    let w = (anchor.code.len() as f32 * 7.5 + 8.0).max(16.0);
    let rect = Rect::from_center_size(anchor.pos, Vec2::new(w, 15.0));
    painter.rect_filled(rect, CornerRadius::same(4), pal.ink);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0, pal.saffron), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, anchor.code, FontId::proportional(9.5), pal.card);
}

/// Consistent section heading inside Backstage & dialogs.
pub fn section_header(ui: &mut Ui, title: &str, subtitle: &str, pal: &Palette) {
    ui.label(egui::RichText::new(title).size(20.0).strong().color(pal.ink));
    if !subtitle.is_empty() {
        ui.label(egui::RichText::new(subtitle).size(12.0).color(pal.ink_muted));
    }
    ui.add_space(6.0);
}

/// Muted explanatory caption.
pub fn muted_caption(ui: &mut Ui, text: &str, pal: &Palette) {
    ui.label(egui::RichText::new(text).size(11.5).color(pal.ink_muted));
}

/// Visual theme preview card showing header, tricolour accent dot, and desk swatch.
pub fn theme_swatch_card(ui: &mut Ui, theme: BharatTheme, selected: bool, pal: &Palette) -> bool {
    let p = theme.palette();
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 42.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if selected { pal.accent_soft } else if resp.hovered() { pal.card_hover } else { pal.card_alt };
    let border = Stroke::new(if selected { 1.8 } else { 1.0 }, if selected { pal.accent } else { pal.border });
    ui.painter().rect_filled(rect, CornerRadius::same(9), bg);
    ui.painter().rect_stroke(rect, CornerRadius::same(9), border, StrokeKind::Inside);

    // Mini window preview swatch on left.
    let sw = Rect::from_min_size(rect.min + Vec2::new(10.0, 7.0), Vec2::new(38.0, 28.0));
    ui.painter().rect_filled(sw, CornerRadius::same(4), p.desk);
    ui.painter().rect_filled(Rect::from_min_size(sw.min, Vec2::new(sw.width(), 9.0)), CornerRadius::same(3), p.header_top);
    ui.painter().rect_filled(Rect::from_min_size(sw.min + Vec2::new(4.0, 12.0), Vec2::new(sw.width() - 8.0, 12.0)), CornerRadius::same(2), p.card);
    if p.show_tricolour {
        ui.painter().rect_filled(Rect::from_min_size(sw.min, Vec2::new(sw.width() / 3.0, 2.0)), 0.0, p.saffron);
        ui.painter().rect_filled(Rect::from_min_size(sw.min + Vec2::new(sw.width() * 2.0 / 3.0, 0.0), Vec2::new(sw.width() / 3.0, 2.0)), 0.0, p.green);
    }
    ui.painter().rect_stroke(sw, CornerRadius::same(4), Stroke::new(0.8, pal.border), StrokeKind::Inside);

    let txt_painter = ui.painter().with_clip_rect(rect.shrink(6.0));
    txt_painter.text(Pos2::new(sw.max.x + 12.0, rect.min.y + 13.0), Align2::LEFT_CENTER, theme.label(), FontId::proportional(13.0), if selected { pal.accent } else { pal.ink });
    txt_painter.text(Pos2::new(sw.max.x + 12.0, rect.min.y + 29.0), Align2::LEFT_CENTER, theme.subtitle(), FontId::proportional(10.8), pal.ink_muted);
    resp.clicked()
}
