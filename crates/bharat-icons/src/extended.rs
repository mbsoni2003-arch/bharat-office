//! Extended MS Office–parity vector icons drawn directly with `egui::Painter`.

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};

use crate::IconKind;

pub(crate) fn draw_extended(painter: &Painter, rect: Rect, kind: IconKind, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let u = s / 16.0;
    let st = Stroke::new((1.4 * u).max(1.0), color);
    let thin = Stroke::new((1.0 * u).max(0.8), color);
    let pt = |x: f32, y: f32| Pos2::new(c.x + (x - 8.0) * u, c.y + (y - 8.0) * u);

    match kind {
        IconKind::Painter => {
            // Classic MS Office angled paintbrush: wooden handle + ferrule + golden bristles.
            painter.line_segment([pt(12.6, 2.8), pt(8.4, 7.0)], Stroke::new((2.2 * u).max(1.8), Color32::from_rgb(0xF5, 0x9E, 0x0B)));
            // Silver ferrule.
            painter.line_segment([pt(8.6, 6.8), pt(6.8, 8.6)], Stroke::new((2.6 * u).max(2.1), Color32::from_rgb(0x94, 0xA3, 0xB8)));
            // Flared bristle head.
            let head = vec![pt(6.8, 8.4), pt(9.0, 10.6), pt(4.8, 13.8), pt(2.6, 11.6)];
            painter.add(egui::Shape::convex_polygon(head, Color32::from_rgb(0xFF, 0xBB, 0x33), Stroke::new((0.9 * u).max(0.8), color)));
        }
        IconKind::History => {
            painter.circle_filled(c, 5.2 * u, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 18));
            painter.circle_stroke(c, 5.2 * u, st);
            painter.line_segment([c, pt(8.0, 4.6)], Stroke::new((1.35 * u).max(1.0), Color32::from_rgb(0x60, 0xA5, 0xFA)));
            painter.line_segment([c, pt(11.0, 9.4)], Stroke::new((1.25 * u).max(1.0), color));
            painter.circle_filled(c, 0.9 * u, color);
        }
        IconKind::Sort => {
            painter.text(pt(5.0, 5.5), Align2::CENTER_CENTER, "A", FontId::proportional((7.0 * u).max(7.0)), Color32::from_rgb(0x60, 0xA5, 0xFA));
            painter.text(pt(5.0, 11.6), Align2::CENTER_CENTER, "Z", FontId::proportional((6.5 * u).max(6.5)), color);
            let arrow = Stroke::new((1.4 * u).max(1.1), Color32::from_rgb(0x60, 0xA5, 0xFA));
            painter.line_segment([pt(11.4, 2.8), pt(11.4, 13.0)], arrow);
            painter.line_segment([pt(9.0, 10.5), pt(11.4, 13.2)], arrow);
            painter.line_segment([pt(13.8, 10.5), pt(11.4, 13.2)], arrow);
        }
        IconKind::Borders => {
            let box_r = Rect::from_two_pos(pt(2.5, 2.5), pt(13.5, 13.5));
            let grid_col = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 115);
            painter.rect_stroke(box_r, CornerRadius::same(1), Stroke::new((1.0 * u).max(0.8), grid_col), StrokeKind::Inside);
            painter.line_segment([pt(2.5, 8.0), pt(13.5, 8.0)], Stroke::new((0.9 * u).max(0.7), grid_col));
            painter.line_segment([pt(8.0, 2.5), pt(8.0, 13.5)], Stroke::new((0.9 * u).max(0.7), grid_col));
            // Bold accented bottom border (classic Word Borders icon).
            painter.line_segment([pt(2.3, 13.5), pt(13.7, 13.5)], Stroke::new((2.2 * u).max(1.8), Color32::from_rgb(0x60, 0xA5, 0xFA)));
        }
        IconKind::Replace => {
            painter.text(pt(4.5, 6.2), Align2::CENTER_CENTER, "a", FontId::proportional((7.0 * u).max(7.0)), color);
            painter.line_segment([pt(7.0, 8.0), pt(10.2, 8.0)], thin);
            painter.line_segment([pt(9.0, 6.4), pt(10.4, 8.0)], thin);
            painter.text(pt(12.2, 10.0), Align2::CENTER_CENTER, "b", FontId::proportional((7.0 * u).max(7.0)), color);
        }
        IconKind::SelectAll => {
            painter.rect_stroke(Rect::from_two_pos(pt(2.5, 2.5), pt(13.5, 13.5)), CornerRadius::same(1), thin, StrokeKind::Inside);
            painter.rect_filled(Rect::from_two_pos(pt(5.0, 5.0), pt(11.0, 11.0)), CornerRadius::same(1), color);
        }
        IconKind::Speaker => {
            painter.line_segment([pt(2.5, 6.2), pt(5.5, 6.2)], st);
            painter.line_segment([pt(5.5, 6.2), pt(9.0, 3.2)], st);
            painter.line_segment([pt(9.0, 3.2), pt(9.0, 12.8)], st);
            painter.line_segment([pt(9.0, 12.8), pt(5.5, 9.8)], st);
            painter.line_segment([pt(5.5, 9.8), pt(2.5, 9.8)], st);
            painter.line_segment([pt(2.5, 9.8), pt(2.5, 6.2)], st);
            painter.line_segment([pt(11.2, 5.8), pt(12.8, 8.0)], thin);
            painter.line_segment([pt(12.8, 8.0), pt(11.2, 10.2)], thin);
        }
        IconKind::Picture => {
            let pic = Rect::from_two_pos(pt(2.0, 2.8), pt(14.0, 13.2));
            painter.rect_filled(pic, CornerRadius::same(1), Color32::from_rgba_unmultiplied(0x38, 0xBD, 0xF8, 44));
            painter.circle_filled(pt(5.4, 5.9), 1.5 * u, Color32::from_rgb(0xFB, 0xBF, 0x24));
            // Filled crisp mountain range polygon.
            let mtn = vec![pt(2.6, 12.6), pt(6.4, 8.2), pt(9.0, 10.7), pt(11.0, 8.8), pt(13.4, 12.6)];
            painter.add(egui::Shape::convex_polygon(mtn, Color32::from_rgb(0x22, 0xC5, 0x5E), Stroke::NONE));
            painter.rect_stroke(pic, CornerRadius::same(1), Stroke::new((1.15 * u).max(0.95), color), StrokeKind::Inside);
        }
        IconKind::Shape => {
            painter.rect_filled(Rect::from_two_pos(pt(2.4, 5.2), pt(9.2, 12.0)), CornerRadius::same(1), Color32::from_rgba_unmultiplied(0x60, 0xA5, 0xFA, 90));
            painter.rect_stroke(Rect::from_two_pos(pt(2.4, 5.2), pt(9.2, 12.0)), CornerRadius::same(1), Stroke::new((1.1 * u).max(0.9), Color32::from_rgb(0x60, 0xA5, 0xFA)), StrokeKind::Inside);
            painter.circle_filled(pt(10.6, 6.2), 3.1 * u, Color32::from_rgb(0xFF, 0x99, 0x33));
        }
        IconKind::RectShape => {
            let r = Rect::from_two_pos(pt(2.4, 3.8), pt(13.6, 12.2));
            painter.rect_filled(r, CornerRadius::same(2), Color32::from_rgba_unmultiplied(0x60, 0xA5, 0xFA, 72));
            painter.rect_stroke(r, CornerRadius::same(2), Stroke::new((1.35 * u).max(1.05), Color32::from_rgb(0x60, 0xA5, 0xFA)), StrokeKind::Inside);
        }
        IconKind::EllipseShape => {
            painter.circle_filled(c, 5.2 * u, Color32::from_rgba_unmultiplied(0xFF, 0x99, 0x33, 72));
            painter.circle_stroke(c, 5.2 * u, Stroke::new((1.35 * u).max(1.05), Color32::from_rgb(0xFF, 0x99, 0x33)));
        }
        IconKind::Chart => {
            painter.line_segment([pt(2.2, 13.4), pt(13.8, 13.4)], Stroke::new((1.2 * u).max(1.0), color));
            painter.rect_filled(Rect::from_two_pos(pt(3.4, 8.2), pt(5.9, 12.8)), CornerRadius::same(1), Color32::from_rgb(0xFF, 0x99, 0x33));
            painter.rect_filled(Rect::from_two_pos(pt(6.8, 3.4), pt(9.3, 12.8)), CornerRadius::same(1), Color32::from_rgb(0x60, 0xA5, 0xFA));
            painter.rect_filled(Rect::from_two_pos(pt(10.2, 6.2), pt(12.7, 12.8)), CornerRadius::same(1), Color32::from_rgb(0x22, 0xC5, 0x5E));
        }
        IconKind::SmartArt => {
            painter.line_segment([pt(8.0, 5.8), pt(8.0, 8.6)], thin);
            painter.line_segment([pt(4.6, 8.6), pt(11.4, 8.6)], thin);
            painter.line_segment([pt(4.6, 8.6), pt(4.6, 10.2)], thin);
            painter.line_segment([pt(11.4, 8.6), pt(11.4, 10.2)], thin);
            painter.rect_filled(Rect::from_two_pos(pt(5.2, 2.4), pt(10.8, 6.0)), CornerRadius::same(1), Color32::from_rgb(0x22, 0xC5, 0x5E));
            painter.rect_filled(Rect::from_two_pos(pt(2.2, 10.0), pt(7.0, 13.4)), CornerRadius::same(1), Color32::from_rgb(0x60, 0xA5, 0xFA));
            painter.rect_filled(Rect::from_two_pos(pt(9.0, 10.0), pt(13.8, 13.4)), CornerRadius::same(1), Color32::from_rgb(0xFF, 0x99, 0x33));
        }
        IconKind::Equation => {
            painter.text(c, Align2::CENTER_CENTER, "π", FontId::proportional((13.0 * u).max(12.0)), Color32::from_rgb(0x60, 0xA5, 0xFA));
        }
        IconKind::Link => {
            let lk = Stroke::new((1.35 * u).max(1.05), Color32::from_rgb(0x60, 0xA5, 0xFA));
            painter.rect_stroke(Rect::from_two_pos(pt(2.0, 5.6), pt(8.6, 10.4)), CornerRadius::same(3), lk, StrokeKind::Inside);
            painter.rect_stroke(Rect::from_two_pos(pt(7.4, 5.6), pt(14.0, 10.4)), CornerRadius::same(3), lk, StrokeKind::Inside);
        }
        IconKind::CrossRef => {
            let doc = Rect::from_two_pos(pt(5.8, 2.6), pt(13.6, 13.4));
            painter.rect_filled(doc, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 20));
            painter.rect_stroke(doc, CornerRadius::same(1), thin, StrokeKind::Inside);
            let ar = Stroke::new((1.35 * u).max(1.05), Color32::from_rgb(0x60, 0xA5, 0xFA));
            painter.line_segment([pt(2.0, 8.0), pt(9.0, 8.0)], ar);
            painter.line_segment([pt(6.6, 5.6), pt(9.2, 8.0)], ar);
            painter.line_segment([pt(6.6, 10.4), pt(9.2, 8.0)], ar);
        }
        IconKind::Bookmark => {
            painter.line_segment([pt(4.5, 2.5), pt(11.5, 2.5)], st);
            painter.line_segment([pt(11.5, 2.5), pt(11.5, 13.5)], st);
            painter.line_segment([pt(11.5, 13.5), pt(8.0, 10.4)], st);
            painter.line_segment([pt(8.0, 10.4), pt(4.5, 13.5)], st);
            painter.line_segment([pt(4.5, 13.5), pt(4.5, 2.5)], st);
        }
        IconKind::TextBox => {
            painter.rect_stroke(Rect::from_two_pos(pt(2.5, 3.0), pt(13.5, 13.0)), CornerRadius::same(1), st, StrokeKind::Inside);
            painter.text(c, Align2::CENTER_CENTER, "A", FontId::proportional((8.5 * u).max(8.0)), color);
        }
        IconKind::Calendar => {
            let cal = Rect::from_two_pos(pt(2.4, 3.8), pt(13.6, 13.4));
            painter.rect_filled(cal, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 18));
            painter.rect_filled(Rect::from_two_pos(pt(2.4, 3.8), pt(13.6, 6.8)), CornerRadius::same(1), Color32::from_rgb(0xFF, 0x99, 0x33));
            painter.rect_stroke(cal, CornerRadius::same(1), Stroke::new((1.1 * u).max(0.95), color), StrokeKind::Inside);
            painter.line_segment([pt(5.4, 2.0), pt(5.4, 4.6)], st);
            painter.line_segment([pt(10.6, 2.0), pt(10.6, 4.6)], st);
            for (dx, dy) in [(5.2, 9.2), (8.0, 9.2), (10.8, 9.2), (5.2, 11.4), (8.0, 11.4)] {
                painter.circle_filled(pt(dx, dy), 0.75 * u, color);
            }
        }
        IconKind::Columns => {
            painter.rect_stroke(Rect::from_two_pos(pt(2.2, 2.8), pt(7.0, 13.2)), CornerRadius::same(1), st, StrokeKind::Inside);
            painter.rect_stroke(Rect::from_two_pos(pt(9.0, 2.8), pt(13.8, 13.2)), CornerRadius::same(1), st, StrokeKind::Inside);
        }
        IconKind::Check => {
            painter.line_segment([pt(3.0, 8.5), pt(6.5, 12.0)], st);
            painter.line_segment([pt(6.5, 12.0), pt(13.2, 4.2)], st);
        }
        IconKind::Close => {
            painter.line_segment([pt(3.8, 3.8), pt(12.2, 12.2)], st);
            painter.line_segment([pt(12.2, 3.8), pt(3.8, 12.2)], st);
        }
        IconKind::Compare => {
            painter.rect_stroke(Rect::from_two_pos(pt(2.0, 3.0), pt(7.6, 13.0)), CornerRadius::same(1), st, StrokeKind::Inside);
            painter.rect_stroke(Rect::from_two_pos(pt(8.4, 3.0), pt(14.0, 13.0)), CornerRadius::same(1), thin, StrokeKind::Inside);
            painter.line_segment([pt(4.0, 7.5), pt(6.0, 7.5)], thin);
            painter.line_segment([pt(10.0, 7.5), pt(12.0, 7.5)], thin);
        }
        IconKind::Eye => {
            painter.line_segment([pt(2.0, 8.0), pt(5.5, 4.5)], st);
            painter.line_segment([pt(5.5, 4.5), pt(10.5, 4.5)], st);
            painter.line_segment([pt(10.5, 4.5), pt(14.0, 8.0)], st);
            painter.line_segment([pt(14.0, 8.0), pt(10.5, 11.5)], st);
            painter.line_segment([pt(10.5, 11.5), pt(5.5, 11.5)], st);
            painter.line_segment([pt(5.5, 11.5), pt(2.0, 8.0)], st);
            painter.circle_filled(c, 1.9 * u, color);
        }
        IconKind::Envelope => {
            let env = Rect::from_two_pos(pt(2.0, 4.0), pt(14.0, 12.5));
            painter.rect_filled(env, CornerRadius::same(1), Color32::from_rgba_unmultiplied(0xFF, 0x99, 0x33, 30));
            painter.rect_stroke(env, CornerRadius::same(1), st, StrokeKind::Inside);
            painter.line_segment([pt(2.2, 4.2), pt(8.0, 9.0)], st);
            painter.line_segment([pt(8.0, 9.0), pt(13.8, 4.2)], st);
        }
        IconKind::Grid => {
            let g = Rect::from_two_pos(pt(2.5, 2.5), pt(13.5, 13.5));
            painter.rect_filled(Rect::from_two_pos(pt(2.5, 2.5), pt(13.5, 6.2)), 0.0, Color32::from_rgba_unmultiplied(0x22, 0xC5, 0x5E, 52));
            painter.rect_stroke(g, CornerRadius::same(1), thin, StrokeKind::Inside);
            for v in [6.2, 9.8] {
                painter.line_segment([pt(v, 2.5), pt(v, 13.5)], thin);
                painter.line_segment([pt(2.5, v), pt(13.5, v)], thin);
            }
        }
        IconKind::Macro => {
            painter.line_segment([pt(5.2, 4.5), pt(2.5, 8.0)], st);
            painter.line_segment([pt(2.5, 8.0), pt(5.2, 11.5)], st);
            painter.line_segment([pt(10.8, 4.5), pt(13.5, 8.0)], st);
            painter.line_segment([pt(13.5, 8.0), pt(10.8, 11.5)], st);
            painter.line_segment([pt(9.0, 3.8), pt(7.0, 12.2)], thin);
        }
        IconKind::Pen => {
            painter.line_segment([pt(3.5, 12.5), pt(5.2, 8.5)], st);
            painter.line_segment([pt(5.2, 8.5), pt(11.5, 2.5)], st);
            painter.line_segment([pt(11.5, 2.5), pt(13.5, 4.5)], st);
            painter.line_segment([pt(13.5, 4.5), pt(7.5, 10.8)], st);
            painter.line_segment([pt(7.5, 10.8), pt(3.5, 12.5)], st);
        }
        IconKind::Replay => {
            painter.line_segment([pt(5.0, 3.5), pt(12.5, 8.0)], st);
            painter.line_segment([pt(12.5, 8.0), pt(5.0, 12.5)], st);
            painter.line_segment([pt(5.0, 12.5), pt(5.0, 3.5)], st);
        }
        IconKind::Watermark => {
            painter.rect_stroke(Rect::from_two_pos(pt(3.0, 2.2), pt(13.0, 13.8)), CornerRadius::same(1), thin, StrokeKind::Inside);
            painter.line_segment([pt(4.5, 11.0), pt(11.5, 5.0)], st);
        }
        IconKind::Info => {
            painter.circle_stroke(c, 5.5 * u, st);
            painter.circle_filled(pt(8.0, 5.2), 0.9 * u, color);
            painter.line_segment([pt(8.0, 7.6), pt(8.0, 11.4)], st);
        }
        IconKind::Layers => {
            painter.line_segment([pt(8.0, 3.0), pt(13.5, 6.0)], st);
            painter.line_segment([pt(13.5, 6.0), pt(8.0, 9.0)], st);
            painter.line_segment([pt(8.0, 9.0), pt(2.5, 6.0)], st);
            painter.line_segment([pt(2.5, 6.0), pt(8.0, 3.0)], st);
            painter.line_segment([pt(3.0, 9.6), pt(8.0, 12.6)], thin);
            painter.line_segment([pt(8.0, 12.6), pt(13.0, 9.6)], thin);
        }
        IconKind::Book => {
            painter.rect_stroke(Rect::from_two_pos(pt(3.0, 2.5), pt(13.0, 13.5)), CornerRadius::same(1), st, StrokeKind::Inside);
            painter.line_segment([pt(5.5, 2.5), pt(5.5, 13.5)], thin);
            painter.line_segment([pt(7.2, 6.2), pt(11.2, 6.2)], thin);
            painter.line_segment([pt(7.2, 9.2), pt(11.2, 9.2)], thin);
        }
        IconKind::ArrowLeft => {
            painter.line_segment([pt(12.5, 8.0), pt(4.0, 8.0)], st);
            painter.line_segment([pt(7.0, 4.8), pt(3.8, 8.0)], st);
            painter.line_segment([pt(7.0, 11.2), pt(3.8, 8.0)], st);
        }
        IconKind::ArrowRight => {
            painter.line_segment([pt(3.5, 8.0), pt(12.0, 8.0)], st);
            painter.line_segment([pt(9.0, 4.8), pt(12.2, 8.0)], st);
            painter.line_segment([pt(9.0, 11.2), pt(12.2, 8.0)], st);
        }
        IconKind::Trash => {
            painter.line_segment([pt(3.2, 4.5), pt(12.8, 4.5)], st);
            painter.rect_stroke(Rect::from_two_pos(pt(4.5, 4.5), pt(11.5, 13.2)), CornerRadius::same(1), st, StrokeKind::Inside);
            painter.line_segment([pt(6.2, 2.8), pt(9.8, 2.8)], thin);
        }
        IconKind::DocCheck => {
            let r = Rect::from_two_pos(pt(3.2, 2.2), pt(12.8, 13.8));
            painter.rect_filled(r, CornerRadius::same(1), Color32::from_rgba_unmultiplied(0x22, 0xC5, 0x5E, 36));
            painter.rect_stroke(r, CornerRadius::same(1), st, StrokeKind::Inside);
            painter.line_segment([pt(5.5, 8.4), pt(7.4, 10.4)], st);
            painter.line_segment([pt(7.4, 10.4), pt(10.8, 6.2)], st);
        }
        _ => {}
    }
}
