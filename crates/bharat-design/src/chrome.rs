//! Signature chrome painters: crisp 3 px Tricolour stripe, Chakra-inspired monogram emblem,
//! vertical header gradient, elevated floating cards, and glass pills.

use std::f32::consts::TAU;

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

use crate::palette::{INDIA_GREEN, Palette, SAFFRON, TRICOLOUR_WHITE};

/// Paint the subtle 3 px Indian Tricolour band along the top edge of the app window.
pub fn paint_tricolour_stripe(painter: &Painter, rect: Rect) {
    let w = rect.width() / 3.0;
    let r1 = Rect::from_min_max(rect.min, Pos2::new(rect.min.x + w, rect.max.y));
    let r2 = Rect::from_min_max(Pos2::new(rect.min.x + w, rect.min.y), Pos2::new(rect.min.x + 2.0 * w, rect.max.y));
    let r3 = Rect::from_min_max(Pos2::new(rect.min.x + 2.0 * w, rect.min.y), rect.max);
    painter.rect_filled(r1, 0.0, SAFFRON);
    painter.rect_filled(r2, 0.0, TRICOLOUR_WHITE);
    painter.rect_filled(r3, 0.0, INDIA_GREEN);
}

/// Paint a smooth vertical gradient rectangle.
pub fn paint_vertical_gradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let steps = 14usize;
    let h = rect.height() / steps as f32;
    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        let mix = |a: u8, b: u8| (f32::from(a) * (1.0 - t) + f32::from(b) * t).round().clamp(0.0, 255.0) as u8;
        let c = Color32::from_rgb(mix(top.r(), bottom.r()), mix(top.g(), bottom.g()), mix(top.b(), bottom.b()));
        let slice = Rect::from_min_max(
            Pos2::new(rect.min.x, rect.min.y + i as f32 * h),
            Pos2::new(rect.max.x, rect.min.y + (i + 1) as f32 * h + 0.6),
        );
        painter.rect_filled(slice, 0.0, c);
    }
}

/// Paint an elevated floating card with two-layer soft shadow and crisp hairline border.
pub fn paint_card(painter: &Painter, rect: Rect, radius: u8, fill: Color32, border: Color32, shadow: Color32) {
    if shadow != Color32::TRANSPARENT {
        let outer_shadow = rect.translate(Vec2::new(0.0, 4.0));
        painter.rect_filled(
            outer_shadow,
            CornerRadius::same(radius),
            Color32::from_rgba_unmultiplied(shadow.r(), shadow.g(), shadow.b(), shadow.a() / 3),
        );
        let near_shadow = rect.translate(Vec2::new(0.0, 1.5));
        painter.rect_filled(near_shadow, CornerRadius::same(radius), shadow);
    }
    painter.rect_filled(rect, CornerRadius::same(radius), fill);
    painter.rect_stroke(rect, CornerRadius::same(radius), Stroke::new(1.0, border), StrokeKind::Inside);
}

/// Paint a translucent rounded pill surface inside dark/navy header bars.
pub fn paint_pill_bg(painter: &Painter, rect: Rect, alpha: u8, border_alpha: u8) {
    let rad = (rect.height() * 0.5).clamp(6.0, 20.0) as u8;
    painter.rect_filled(rect, CornerRadius::same(rad), Color32::from_white_alpha(alpha));
    painter.rect_stroke(rect, CornerRadius::same(rad), Stroke::new(1.0, Color32::from_white_alpha(border_alpha)), StrokeKind::Inside);
}

/// Paint the iconic rounded geometric **Bharat Office** monogram emblem:
/// a subtle 24-tick Ashoka Chakra–inspired halo around a bold `B` with a saffron spark.
pub fn paint_chakra_emblem(painter: &Painter, center: Pos2, size: f32, pal: &Palette) {
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    let rad = (size * 0.28) as u8;
    painter.rect_filled(rect, CornerRadius::same(rad), Color32::from_white_alpha(26));
    painter.rect_stroke(rect, CornerRadius::same(rad), Stroke::new(1.0, Color32::from_white_alpha(84)), StrokeKind::Inside);

    // Subtle 24-spoke Chakra halo ring.
    let inner_r = size * 0.34;
    let outer_r = size * 0.42;
    let spoke_color = Color32::from_white_alpha(52);
    for i in 0..24 {
        let ang = (i as f32 / 24.0) * TAU;
        let dir = Vec2::new(ang.cos(), ang.sin());
        painter.line_segment([center + dir * inner_r, center + dir * outer_r], Stroke::new(0.7, spoke_color));
    }

    // Crisp monogram letter `B`.
    painter.text(
        Pos2::new(center.x - 0.5, center.y + 0.5),
        Align2::CENTER_CENTER,
        "B",
        FontId::proportional(size * 0.56),
        pal.header_ink,
    );

    // Saffron spark dot + subtle green accent dot along right corner.
    let saffron_pos = Pos2::new(rect.max.x - size * 0.14, rect.min.y + size * 0.16);
    painter.circle_filled(saffron_pos, size * 0.13, pal.saffron);
    let green_pos = Pos2::new(rect.max.x - size * 0.14, rect.max.y - size * 0.16);
    painter.circle_filled(green_pos, size * 0.08, pal.green);
}
