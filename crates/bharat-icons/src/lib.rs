//! **bharat-icons** — crisp, DPI-independent vector icons painted directly with `egui::Painter`.
//! No PNG/SVG runtime decoding required; every icon honors the active theme color.

mod extended;

use std::f32::consts::TAU;

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

/// Semantic icon catalog shared across Bharat Writer, Calc, Slides, and Backstage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconKind {
    // Files & QAT
    NewDoc,
    Open,
    Save,
    ExportPdf,
    Print,
    Undo,
    Redo,
    Search,
    Settings,
    Customize,
    // Clipboard & Editing
    Paste,
    PasteText,
    PasteMerge,
    PasteAll,
    Cut,
    Copy,
    // Typography
    GrowFont,
    ShrinkFont,
    ClearFormat,
    Bold,
    Italic,
    Underline,
    Strike,
    // Paragraph & Lists
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignJustify,
    Bullets,
    Numbering,
    MultilevelList,
    Indent,
    Outdent,
    // Insert & Layout
    CoverPage,
    PageBreak,
    Table,
    HorizontalRule,
    HeaderFooter,
    HeaderIcon,
    FooterIcon,
    PageNumIcon,
    Margins,
    Orientation,
    LandscapeIcon,
    BringFront,
    SendBack,
    Rotate90,
    GroupIcon,
    UngroupIcon,
    // Review & View
    TrackChanges,
    Comment,
    DarkPage,
    Ruler,
    // Indian Suite & Engine
    Rupee,
    Sparkle,
    Globe,
    Chakra,
    Palette,
    Bolt,
    Shield,
    Keyboard,
    Ribbon,
    CollapseUp,
    CollapseDown,
    Footnote,
    // Extended MS Office parity icons
    Painter,
    History,
    Sort,
    Borders,
    Replace,
    SelectAll,
    Speaker,
    Picture,
    Shape,
    RectShape,
    EllipseShape,
    Chart,
    SmartArt,
    Equation,
    Link,
    CrossRef,
    Bookmark,
    TextBox,
    Calendar,
    Columns,
    Check,
    Close,
    Compare,
    Eye,
    Envelope,
    Grid,
    Macro,
    Pen,
    Replay,
    Watermark,
    Info,
    Layers,
    Book,
    ArrowLeft,
    ArrowRight,
    Trash,
    DocCheck,
}

/// Paint `kind` centered inside `rect` using `color`.
pub fn draw_icon(painter: &Painter, rect: Rect, kind: IconKind, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let u = s / 16.0;
    let st = Stroke::new((1.4 * u).max(1.0), color);
    let thin = Stroke::new((1.0 * u).max(0.8), color);

    let pt = |x: f32, y: f32| Pos2::new(c.x + (x - 8.0) * u, c.y + (y - 8.0) * u);

    match kind {
        IconKind::Save => {
            let box_r = Rect::from_two_pos(pt(2.5, 2.5), pt(13.5, 13.5));
            painter.rect_filled(box_r, CornerRadius::same(2), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28));
            painter.rect_stroke(box_r, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.rect_filled(Rect::from_two_pos(pt(4.5, 2.5), pt(10.5, 6.2)), 0.0, Color32::from_rgb(0xFF, 0x99, 0x33));
            painter.rect_stroke(Rect::from_two_pos(pt(4.5, 8.8), pt(11.5, 13.5)), 0.0, thin, StrokeKind::Inside);
        }
        IconKind::Open => {
            let folder = Rect::from_two_pos(pt(2.0, 6.5), pt(14.0, 13.0));
            painter.rect_filled(folder, CornerRadius::same(1), Color32::from_rgba_unmultiplied(0xFF, 0x99, 0x33, 52));
            painter.line_segment([pt(2.0, 5.0), pt(6.5, 5.0)], st);
            painter.line_segment([pt(6.5, 5.0), pt(8.0, 6.5)], st);
            painter.rect_stroke(folder, CornerRadius::same(1), st, StrokeKind::Inside);
        }
        IconKind::NewDoc | IconKind::ExportPdf => {
            let doc = Rect::from_two_pos(pt(3.5, 2.0), pt(12.5, 14.0));
            painter.rect_filled(
                doc,
                CornerRadius::same(1),
                if kind == IconKind::ExportPdf {
                    Color32::from_rgba_unmultiplied(0xDC, 0x26, 0x26, 42)
                } else {
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 20)
                },
            );
            painter.rect_stroke(doc, CornerRadius::same(1), st, StrokeKind::Inside);
            if kind == IconKind::ExportPdf {
                painter.text(pt(8.0, 9.5), Align2::CENTER_CENTER, "PDF", FontId::proportional((4.4 * u).max(6.0)), color);
            } else {
                painter.line_segment([pt(5.5, 6.5), pt(10.5, 6.5)], thin);
                painter.line_segment([pt(5.5, 9.5), pt(10.5, 9.5)], thin);
            }
        }
        IconKind::Print => {
            painter.rect_stroke(Rect::from_two_pos(pt(4.5, 2.5), pt(11.5, 6.0)), 0.0, thin, StrokeKind::Inside);
            let body = Rect::from_two_pos(pt(2.5, 6.0), pt(13.5, 11.0));
            painter.rect_filled(body, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 30));
            painter.rect_stroke(body, CornerRadius::same(1), st, StrokeKind::Inside);
            painter.rect_filled(Rect::from_two_pos(pt(4.5, 9.5), pt(11.5, 13.8)), 0.0, Color32::from_rgba_unmultiplied(0x22, 0xC5, 0x5E, 48));
            painter.rect_stroke(Rect::from_two_pos(pt(4.5, 9.5), pt(11.5, 13.8)), 0.0, thin, StrokeKind::Inside);
        }
        IconKind::Undo | IconKind::Redo => {
            let flip = kind == IconKind::Redo;
            let fx = |x: f32| if flip { 16.0 - x } else { x };
            // Smooth curved return arc using 6 sampled segments.
            let pts = [
                pt(fx(3.4), 6.2),
                pt(fx(9.2), 6.2),
                pt(fx(11.4), 6.7),
                pt(fx(12.6), 8.2),
                pt(fx(12.6), 10.3),
                pt(fx(11.2), 11.9),
                pt(fx(8.4), 12.5),
            ];
            for w in pts.windows(2) {
                painter.line_segment([w[0], w[1]], st);
            }
            // Crisp arrowhead.
            painter.line_segment([pt(fx(3.0), 6.2), pt(fx(6.2), 3.3)], st);
            painter.line_segment([pt(fx(3.0), 6.2), pt(fx(6.2), 9.1)], st);
        }
        IconKind::Search => {
            painter.circle_stroke(pt(7.0, 7.0), 4.0 * u, st);
            painter.line_segment([pt(10.0, 10.0), pt(13.5, 13.5)], st);
        }
        IconKind::Paste | IconKind::PasteText | IconKind::PasteMerge | IconKind::PasteAll => {
            // Back board frame.
            let board = Rect::from_two_pos(pt(2.6, 3.6), pt(11.8, 13.8));
            painter.rect_filled(board, CornerRadius::same(2), Color32::from_rgba_unmultiplied(0xC2, 0x8E, 0x4E, 58));
            painter.rect_stroke(board, CornerRadius::same(2), Stroke::new((1.2 * u).max(1.0), color), StrokeKind::Inside);
            // Metallic top clip.
            let clip = Rect::from_two_pos(pt(5.0, 1.9), pt(9.4, 4.6));
            painter.rect_filled(clip, CornerRadius::same(1), Color32::from_rgb(0x60, 0xA5, 0xFA));
            // Inset white paper sheet.
            let sheet = Rect::from_two_pos(pt(4.8, 5.4), pt(12.4, 13.8));
            painter.rect_filled(sheet, CornerRadius::same(1), Color32::from_rgba_unmultiplied(248, 250, 252, 235));
            painter.rect_stroke(sheet, CornerRadius::same(1), Stroke::new((1.0 * u).max(0.9), Color32::from_rgb(0x47, 0x55, 0x69)), StrokeKind::Inside);
            let ink_line = Stroke::new((0.95 * u).max(0.8), Color32::from_rgb(0x33, 0x41, 0x55));
            match kind {
                IconKind::Paste => {
                    painter.line_segment([pt(6.2, 8.2), pt(10.8, 8.2)], ink_line);
                    painter.line_segment([pt(6.2, 10.3), pt(10.8, 10.3)], ink_line);
                    painter.line_segment([pt(6.2, 12.1), pt(9.2, 12.1)], ink_line);
                }
                IconKind::PasteText => {
                    painter.text(pt(8.6, 9.8), Align2::CENTER_CENTER, "A", FontId::proportional((6.8 * u).max(7.0)), Color32::from_rgb(0x1E, 0x3A, 0x8A));
                }
                IconKind::PasteMerge => {
                    let arrow = Stroke::new((1.2 * u).max(1.0), Color32::from_rgb(0x0F, 0x76, 0x6E));
                    painter.line_segment([pt(6.4, 9.6), pt(10.8, 9.6)], arrow);
                    painter.line_segment([pt(9.0, 7.6), pt(11.0, 9.6)], arrow);
                    painter.line_segment([pt(9.0, 11.6), pt(11.0, 9.6)], arrow);
                }
                IconKind::PasteAll => {
                    let top_sheet = Rect::from_two_pos(pt(6.6, 6.8), pt(13.8, 14.2));
                    painter.rect_filled(top_sheet, CornerRadius::same(1), Color32::from_rgb(0xE0, 0xF2, 0xFE));
                    painter.rect_stroke(top_sheet, CornerRadius::same(1), Stroke::new((0.95 * u).max(0.8), Color32::from_rgb(0x02, 0x84, 0xC7)), StrokeKind::Inside);
                    painter.line_segment([pt(8.0, 9.5), pt(12.2, 9.5)], ink_line);
                    painter.line_segment([pt(8.0, 11.6), pt(11.2, 11.6)], ink_line);
                }
                _ => {}
            }
        }
        IconKind::Cut => {
            let accent = Color32::from_rgb(0x60, 0xA5, 0xFA);
            painter.circle_stroke(pt(4.8, 11.4), 2.1 * u, Stroke::new((1.35 * u).max(1.0), accent));
            painter.circle_stroke(pt(11.2, 11.4), 2.1 * u, Stroke::new((1.35 * u).max(1.0), accent));
            painter.line_segment([pt(6.1, 9.7), pt(11.6, 2.7)], st);
            painter.line_segment([pt(9.9, 9.7), pt(4.4, 2.7)], st);
            painter.circle_filled(pt(8.0, 7.2), 0.9 * u, color);
        }
        IconKind::Copy => {
            let back = Rect::from_two_pos(pt(2.6, 2.4), pt(10.0, 11.0));
            painter.rect_stroke(back, CornerRadius::same(1), thin, StrokeKind::Inside);
            let front = Rect::from_two_pos(pt(5.6, 5.0), pt(13.2, 13.6));
            painter.rect_filled(front, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 34));
            painter.rect_stroke(front, CornerRadius::same(1), st, StrokeKind::Inside);
            painter.line_segment([pt(7.2, 8.2), pt(11.6, 8.2)], thin);
            painter.line_segment([pt(7.2, 10.6), pt(10.8, 10.6)], thin);
        }
        IconKind::AlignLeft | IconKind::AlignCenter | IconKind::AlignRight | IconKind::AlignJustify => {
            let rows: [(f32, f32, f32); 4] = match kind {
                IconKind::AlignLeft => [(2.5, 13.5, 3.5), (2.5, 9.5, 6.5), (2.5, 13.5, 9.5), (2.5, 10.5, 12.5)],
                IconKind::AlignCenter => [(2.5, 13.5, 3.5), (4.5, 11.5, 6.5), (2.5, 13.5, 9.5), (4.0, 12.0, 12.5)],
                IconKind::AlignRight => [(2.5, 13.5, 3.5), (6.5, 13.5, 6.5), (2.5, 13.5, 9.5), (5.5, 13.5, 12.5)],
                _ => [(2.5, 13.5, 3.5), (2.5, 13.5, 6.5), (2.5, 13.5, 9.5), (2.5, 13.5, 12.5)],
            };
            for (x0, x1, y) in rows {
                painter.line_segment([pt(x0, y), pt(x1, y)], st);
            }
        }
        IconKind::Bullets => {
            let dot = Color32::from_rgb(0x60, 0xA5, 0xFA);
            for y in [3.8, 8.0, 12.2] {
                painter.circle_filled(pt(3.2, y), 1.35 * u, dot);
                painter.line_segment([pt(6.4, y), pt(13.8, y)], st);
            }
        }
        IconKind::Numbering => {
            let num_col = Color32::from_rgb(0x60, 0xA5, 0xFA);
            for (n, y) in [("1", 3.8), ("2", 8.0), ("3", 12.2)] {
                painter.text(pt(3.3, y), Align2::CENTER_CENTER, n, FontId::proportional((5.0 * u).max(6.2)), num_col);
                painter.line_segment([pt(6.5, y), pt(13.8, y)], st);
            }
        }
        IconKind::MultilevelList => {
            let accent = Color32::from_rgb(0xFF, 0x99, 0x33);
            painter.text(pt(2.8, 3.6), Align2::CENTER_CENTER, "1", FontId::proportional((4.8 * u).max(6.0)), accent);
            painter.line_segment([pt(5.8, 3.6), pt(13.8, 3.6)], st);
            painter.text(pt(5.2, 8.0), Align2::CENTER_CENTER, "a", FontId::proportional((4.6 * u).max(5.8)), accent);
            painter.line_segment([pt(8.0, 8.0), pt(13.8, 8.0)], thin);
            painter.circle_filled(pt(7.2, 12.2), 1.0 * u, accent);
            painter.line_segment([pt(9.6, 12.2), pt(13.8, 12.2)], thin);
        }
        IconKind::Table => {
            let tbl = Rect::from_two_pos(pt(2.2, 2.8), pt(13.8, 13.2));
            let hdr_fill = Color32::from_rgb(0x3B, 0x82, 0xF6);
            painter.rect_filled(tbl, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 18));
            painter.rect_filled(Rect::from_two_pos(pt(2.2, 2.8), pt(13.8, 6.0)), CornerRadius::same(1), hdr_fill);
            painter.rect_stroke(tbl, CornerRadius::same(1), Stroke::new((1.15 * u).max(1.0), color), StrokeKind::Inside);
            let grid = Stroke::new((0.9 * u).max(0.75), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 145));
            painter.line_segment([pt(2.2, 9.6), pt(13.8, 9.6)], grid);
            painter.line_segment([pt(6.1, 6.0), pt(6.1, 13.2)], grid);
            painter.line_segment([pt(9.9, 6.0), pt(9.9, 13.2)], grid);
        }
        IconKind::CoverPage => {
            let doc = Rect::from_two_pos(pt(3.0, 2.0), pt(13.0, 14.0));
            painter.rect_filled(doc, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 20));
            painter.rect_filled(Rect::from_two_pos(pt(3.0, 2.0), pt(13.0, 6.4)), CornerRadius::same(1), Color32::from_rgb(0x3B, 0x82, 0xF6));
            painter.rect_filled(Rect::from_two_pos(pt(3.0, 6.4), pt(13.0, 7.6)), 0.0, Color32::from_rgb(0xFF, 0x99, 0x33));
            painter.rect_stroke(doc, CornerRadius::same(1), Stroke::new((1.15 * u).max(1.0), color), StrokeKind::Inside);
            painter.line_segment([pt(5.0, 10.0), pt(11.0, 10.0)], thin);
            painter.line_segment([pt(5.0, 12.0), pt(9.2, 12.0)], thin);
        }
        IconKind::PageBreak => {
            let top = Rect::from_two_pos(pt(3.5, 2.0), pt(12.5, 6.0));
            let bot = Rect::from_two_pos(pt(3.5, 10.0), pt(12.5, 14.0));
            painter.rect_filled(top, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 22));
            painter.rect_filled(bot, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 22));
            painter.rect_stroke(top, CornerRadius::same(1), thin, StrokeKind::Inside);
            painter.rect_stroke(bot, CornerRadius::same(1), thin, StrokeKind::Inside);
            let dash = Stroke::new((1.4 * u).max(1.1), Color32::from_rgb(0x60, 0xA5, 0xFA));
            for x in [2.2, 5.8, 9.4, 12.6] {
                painter.line_segment([pt(x, 8.0), pt((x + 2.0).min(13.8), 8.0)], dash);
            }
        }
        IconKind::HorizontalRule => {
            let mid_col = Color32::from_rgb(0x60, 0xA5, 0xFA);
            painter.line_segment([pt(2.6, 8.0), pt(13.4, 8.0)], Stroke::new((1.9 * u).max(1.4), color));
            painter.circle_filled(pt(2.6, 8.0), 1.3 * u, mid_col);
            painter.circle_filled(pt(13.4, 8.0), 1.3 * u, mid_col);
        }
        IconKind::Rupee => {
            painter.circle_filled(c, 6.1 * u, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 36));
            painter.circle_stroke(c, 6.1 * u, Stroke::new((1.2 * u).max(1.0), color));
            // Vector Rupee glyph so it never degrades to a missing font box or low-contrast mint.
            let rst = Stroke::new((1.25 * u).max(1.0), color);
            painter.line_segment([pt(5.5, 4.7), pt(10.5, 4.7)], rst);
            painter.line_segment([pt(5.5, 6.9), pt(10.5, 6.9)], rst);
            painter.line_segment([pt(8.0, 4.7), pt(9.0, 5.8)], rst);
            painter.line_segment([pt(9.0, 5.8), pt(8.5, 7.8)], rst);
            painter.line_segment([pt(8.5, 7.8), pt(6.0, 8.6)], rst);
            painter.line_segment([pt(6.0, 8.6), pt(9.6, 12.0)], rst);
        }
        IconKind::Sparkle => {
            // Crisp four-point vector sparkle replacing Unicode ✦ (U+2726).
            // Built as a triangle fan Mesh (star polygon is concave, so convex_polygon would glitch).
            let rim = [
                pt(8.0, 1.8),
                pt(9.4, 6.6),
                pt(14.2, 8.0),
                pt(9.4, 9.4),
                pt(8.0, 14.2),
                pt(6.6, 9.4),
                pt(1.8, 8.0),
                pt(6.6, 6.6),
            ];
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(c, color);
            for p in rim {
                mesh.colored_vertex(p, color);
            }
            for i in 0..8u32 {
                mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 8);
            }
            painter.add(egui::Shape::mesh(mesh));
        }
        IconKind::Chakra => {
            let r = 5.6 * u;
            painter.circle_filled(c, r, Color32::from_rgba_unmultiplied(0xFF, 0x99, 0x33, 36));
            painter.circle_stroke(c, r, st);
            painter.circle_filled(c, 1.1 * u, Color32::from_rgb(0xFF, 0x99, 0x33));
            for i in 0..12 {
                let a = (i as f32 / 12.0) * TAU;
                painter.line_segment([c, c + Vec2::new(a.cos(), a.sin()) * r], thin);
            }
        }
        IconKind::Globe => {
            painter.circle_filled(c, 5.5 * u, Color32::from_rgba_unmultiplied(0x22, 0xC5, 0x5E, 32));
            painter.circle_stroke(c, 5.5 * u, st);
            painter.line_segment([pt(2.5, 8.0), pt(13.5, 8.0)], thin);
            painter.line_segment([pt(8.0, 2.5), pt(8.0, 13.5)], thin);
            painter.rect_stroke(Rect::from_center_size(c, Vec2::new(5.5 * u, 11.0 * u)), CornerRadius::same((3.0 * u) as u8), thin, StrokeKind::Inside);
        }
        IconKind::Palette => {
            painter.circle_filled(c, 5.5 * u, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 22));
            painter.circle_stroke(c, 5.5 * u, st);
            painter.circle_filled(pt(6.0, 6.0), 1.3 * u, Color32::from_rgb(0xFF, 0x99, 0x33));
            painter.circle_filled(pt(10.0, 6.0), 1.3 * u, Color32::from_rgb(0x22, 0xC5, 0x5E));
            painter.circle_filled(pt(6.0, 10.0), 1.3 * u, Color32::from_rgb(0x3B, 0x82, 0xF6));
            painter.circle_filled(pt(10.5, 10.0), 1.3 * u, color);
        }
        IconKind::Bolt => {
            painter.line_segment([pt(9.5, 2.0), pt(4.5, 8.5)], st);
            painter.line_segment([pt(4.5, 8.5), pt(8.2, 8.5)], st);
            painter.line_segment([pt(8.2, 8.5), pt(6.5, 14.0)], st);
            painter.line_segment([pt(6.5, 14.0), pt(11.5, 7.5)], st);
            painter.line_segment([pt(11.5, 7.5), pt(7.8, 7.5)], st);
            painter.line_segment([pt(7.8, 7.5), pt(9.5, 2.0)], st);
        }
        IconKind::Shield => {
            painter.line_segment([pt(8.0, 2.0), pt(13.0, 4.2)], st);
            painter.line_segment([pt(13.0, 4.2), pt(12.2, 9.8)], st);
            painter.line_segment([pt(12.2, 9.8), pt(8.0, 14.0)], st);
            painter.line_segment([pt(8.0, 14.0), pt(3.8, 9.8)], st);
            painter.line_segment([pt(3.8, 9.8), pt(3.0, 4.2)], st);
            painter.line_segment([pt(3.0, 4.2), pt(8.0, 2.0)], st);
            painter.circle_filled(pt(8.0, 7.8), 2.1 * u, Color32::from_rgba_unmultiplied(0x22, 0xC5, 0x5E, 140));
        }
        IconKind::DarkPage => {
            let r = 5.2 * u;
            painter.circle_stroke(c, r, st);
            let left_clip = Rect::from_min_max(Pos2::new(c.x - r - 1.0, c.y - r - 1.0), Pos2::new(c.x, c.y + r + 1.0));
            painter.with_clip_rect(left_clip).circle_filled(c, r, color);
        }
        IconKind::TrackChanges | IconKind::Comment => {
            let box_r = Rect::from_two_pos(pt(2.5, 3.0), pt(13.5, 10.8));
            painter.rect_filled(box_r, CornerRadius::same(2), Color32::from_rgba_unmultiplied(0xFF, 0x99, 0x33, 44));
            painter.rect_stroke(box_r, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment([pt(5.5, 10.8), pt(4.0, 13.6)], st);
            painter.line_segment([pt(4.0, 13.6), pt(8.5, 10.8)], st);
        }
        IconKind::Keyboard => {
            painter.rect_stroke(Rect::from_two_pos(pt(2.0, 4.2), pt(14.0, 12.2)), CornerRadius::same(1), st, StrokeKind::Inside);
            for x in [4.5, 7.0, 9.5, 11.5] {
                painter.circle_filled(pt(x, 7.0), 0.7 * u, color);
            }
            painter.line_segment([pt(5.0, 10.0), pt(11.0, 10.0)], thin);
        }
        IconKind::CollapseUp => {
            painter.line_segment([pt(4.0, 10.0), pt(8.0, 6.0)], st);
            painter.line_segment([pt(8.0, 6.0), pt(12.0, 10.0)], st);
        }
        IconKind::CollapseDown => {
            painter.line_segment([pt(4.0, 6.0), pt(8.0, 10.0)], st);
            painter.line_segment([pt(8.0, 10.0), pt(12.0, 6.0)], st);
        }
        IconKind::Bold => {
            let heavy = Stroke::new((2.1 * u).max(1.6), color);
            // Crisp geometric bold "B" (distinct heavy stem + dual bowls, font-independent).
            painter.line_segment([pt(4.6, 3.0), pt(4.6, 13.0)], heavy);
            painter.line_segment([pt(3.8, 3.0), pt(9.0, 3.0)], heavy);
            painter.line_segment([pt(3.8, 7.9), pt(9.4, 7.9)], heavy);
            painter.line_segment([pt(3.8, 13.0), pt(9.6, 13.0)], heavy);
            painter.line_segment([pt(9.0, 3.0), pt(10.6, 4.4)], heavy);
            painter.line_segment([pt(10.6, 4.4), pt(10.6, 6.5)], heavy);
            painter.line_segment([pt(10.6, 6.5), pt(9.4, 7.9)], heavy);
            painter.line_segment([pt(9.4, 7.9), pt(11.3, 9.5)], heavy);
            painter.line_segment([pt(11.3, 9.5), pt(11.3, 11.6)], heavy);
            painter.line_segment([pt(11.3, 11.6), pt(9.6, 13.0)], heavy);
        }
        IconKind::Italic => {
            let slant = Stroke::new((1.55 * u).max(1.2), color);
            // Crisp slanted italic "I" with top/bottom serifs (font-independent).
            painter.line_segment([pt(6.6, 3.2), pt(11.4, 3.2)], slant);
            painter.line_segment([pt(9.0, 3.2), pt(6.8, 12.8)], slant);
            painter.line_segment([pt(4.4, 12.8), pt(9.2, 12.8)], slant);
        }
        IconKind::Underline => {
            painter.text(pt(8.0, 7.2), Align2::CENTER_CENTER, "U", FontId::proportional((11.0 * u).max(10.0)), color);
            painter.line_segment([pt(4.5, 13.0), pt(11.5, 13.0)], st);
        }
        IconKind::Strike => {
            painter.text(c, Align2::CENTER_CENTER, "S", FontId::proportional((11.0 * u).max(10.0)), color);
            painter.line_segment([pt(3.5, 8.2), pt(12.5, 8.2)], st);
        }
        IconKind::GrowFont => {
            painter.text(pt(6.2, 8.8), Align2::CENTER_CENTER, "A", FontId::proportional((12.4 * u).max(12.0)), color);
            let tri = vec![pt(12.2, 3.6), pt(10.1, 6.8), pt(14.3, 6.8)];
            painter.add(egui::Shape::convex_polygon(tri, Color32::from_rgb(0x60, 0xA5, 0xFA), Stroke::NONE));
        }
        IconKind::ShrinkFont => {
            painter.text(pt(6.2, 9.2), Align2::CENTER_CENTER, "A", FontId::proportional((10.0 * u).max(10.0)), color);
            let tri = vec![pt(12.2, 8.2), pt(10.3, 5.2), pt(14.1, 5.2)];
            painter.add(egui::Shape::convex_polygon(tri, Color32::from_rgb(0x60, 0xA5, 0xFA), Stroke::NONE));
        }
        IconKind::ClearFormat => {
            painter.text(pt(6.0, 7.6), Align2::CENTER_CENTER, "A", FontId::proportional((11.6 * u).max(11.0)), color);
            // Crisp pink/coral eraser block angled at bottom-right.
            let er = vec![pt(9.8, 13.0), pt(13.4, 9.4), pt(14.8, 11.0), pt(11.4, 14.4)];
            painter.add(egui::Shape::convex_polygon(er, Color32::from_rgb(0xF4, 0x72, 0xB6), Stroke::new((0.8 * u).max(0.7), Color32::from_rgb(0xBE, 0x18, 0x5D))));
        }
        IconKind::Indent | IconKind::Outdent => {
            for y in [3.5, 6.5, 9.5, 12.5] {
                painter.line_segment([pt(7.0, y), pt(13.5, y)], thin);
            }
            if kind == IconKind::Indent {
                painter.line_segment([pt(2.5, 5.5), pt(5.0, 8.0)], st);
                painter.line_segment([pt(5.0, 8.0), pt(2.5, 10.5)], st);
            } else {
                painter.line_segment([pt(5.0, 5.5), pt(2.5, 8.0)], st);
                painter.line_segment([pt(2.5, 8.0), pt(5.0, 10.5)], st);
            }
        }
        IconKind::HeaderFooter => {
            painter.rect_stroke(Rect::from_two_pos(pt(3.0, 2.5), pt(13.0, 13.5)), CornerRadius::same(1), st, StrokeKind::Inside);
            painter.line_segment([pt(3.0, 5.5), pt(13.0, 5.5)], thin);
        }
        IconKind::Margins => {
            let page = Rect::from_two_pos(pt(3.0, 2.0), pt(13.0, 14.0));
            painter.rect_filled(page, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 16));
            painter.rect_stroke(page, CornerRadius::same(1), Stroke::new((1.1 * u).max(0.9), color), StrokeKind::Inside);
            let inner = Rect::from_two_pos(pt(5.2, 4.2), pt(10.8, 11.8));
            painter.rect_stroke(inner, CornerRadius::ZERO, Stroke::new((1.15 * u).max(0.9), Color32::from_rgb(0x60, 0xA5, 0xFA)), StrokeKind::Inside);
        }
        IconKind::Orientation => {
            let page = Rect::from_two_pos(pt(4.0, 2.0), pt(12.0, 14.0));
            painter.rect_filled(page, CornerRadius::same(1), Color32::from_rgba_unmultiplied(0x60, 0xA5, 0xFA, 42));
            painter.rect_stroke(page, CornerRadius::same(1), Stroke::new((1.2 * u).max(0.95), Color32::from_rgb(0x60, 0xA5, 0xFA)), StrokeKind::Inside);
            painter.line_segment([pt(5.8, 5.6), pt(10.2, 5.6)], thin);
            painter.line_segment([pt(5.8, 8.2), pt(10.2, 8.2)], thin);
        }
        IconKind::LandscapeIcon => {
            let page = Rect::from_two_pos(pt(2.0, 4.2), pt(14.0, 11.8));
            painter.rect_filled(page, CornerRadius::same(1), Color32::from_rgba_unmultiplied(0xFF, 0x99, 0x33, 42));
            painter.rect_stroke(page, CornerRadius::same(1), Stroke::new((1.2 * u).max(0.95), Color32::from_rgb(0xFF, 0x99, 0x33)), StrokeKind::Inside);
            painter.line_segment([pt(4.2, 6.8), pt(11.8, 6.8)], thin);
            painter.line_segment([pt(4.2, 9.2), pt(9.8, 9.2)], thin);
        }
        IconKind::Ruler => {
            let bar = Rect::from_two_pos(pt(1.8, 5.2), pt(14.2, 10.8));
            painter.rect_filled(bar, CornerRadius::same(1), Color32::from_rgba_unmultiplied(0xFF, 0x99, 0x33, 46));
            painter.rect_stroke(bar, CornerRadius::same(1), Stroke::new((1.15 * u).max(0.9), color), StrokeKind::Inside);
            for (i, x) in [4.0, 6.0, 8.0, 10.0, 12.0].iter().enumerate() {
                let tick_h = if i % 2 == 0 { 3.0 } else { 1.8 };
                painter.line_segment([pt(*x, 5.2), pt(*x, 5.2 + tick_h)], thin);
            }
        }
        IconKind::BringFront => {
            let back = Rect::from_two_pos(pt(2.4, 2.4), pt(9.4, 9.4));
            painter.rect_stroke(back, CornerRadius::same(1), thin, StrokeKind::Inside);
            let front = Rect::from_two_pos(pt(6.2, 6.2), pt(13.6, 13.6));
            painter.rect_filled(front, CornerRadius::same(1), Color32::from_rgb(0x60, 0xA5, 0xFA));
            painter.rect_stroke(front, CornerRadius::same(1), Stroke::new((1.0 * u).max(0.85), color), StrokeKind::Inside);
        }
        IconKind::SendBack => {
            let back = Rect::from_two_pos(pt(2.4, 2.4), pt(9.8, 9.8));
            painter.rect_filled(back, CornerRadius::same(1), Color32::from_rgb(0xFF, 0x99, 0x33));
            painter.rect_stroke(back, CornerRadius::same(1), Stroke::new((1.0 * u).max(0.85), color), StrokeKind::Inside);
            let front = Rect::from_two_pos(pt(6.6, 6.6), pt(13.6, 13.6));
            painter.rect_filled(front, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26));
            painter.rect_stroke(front, CornerRadius::same(1), thin, StrokeKind::Inside);
        }
        IconKind::Rotate90 => {
            let pts = [
                pt(12.2, 5.6),
                pt(9.8, 3.0),
                pt(6.2, 3.0),
                pt(3.4, 5.6),
                pt(3.4, 9.8),
                pt(6.2, 12.6),
                pt(10.2, 12.6),
            ];
            let ar = Stroke::new((1.35 * u).max(1.05), Color32::from_rgb(0x60, 0xA5, 0xFA));
            for w in pts.windows(2) {
                painter.line_segment([w[0], w[1]], ar);
            }
            painter.line_segment([pt(12.2, 5.6), pt(12.6, 2.6)], ar);
            painter.line_segment([pt(12.2, 5.6), pt(9.2, 5.8)], ar);
        }
        IconKind::GroupIcon => {
            let outer = Rect::from_two_pos(pt(2.4, 2.4), pt(13.6, 13.6));
            painter.rect_stroke(outer, CornerRadius::same(1), Stroke::new((0.95 * u).max(0.8), Color32::from_rgb(0x60, 0xA5, 0xFA)), StrokeKind::Inside);
            painter.rect_filled(Rect::from_two_pos(pt(4.2, 4.2), pt(8.6, 8.6)), CornerRadius::same(1), Color32::from_rgb(0xFF, 0x99, 0x33));
            painter.rect_filled(Rect::from_two_pos(pt(7.4, 7.4), pt(11.8, 11.8)), CornerRadius::same(1), Color32::from_rgb(0x22, 0xC5, 0x5E));
        }
        IconKind::UngroupIcon => {
            painter.rect_stroke(Rect::from_two_pos(pt(2.4, 2.4), pt(7.6, 7.6)), CornerRadius::same(1), Stroke::new((1.2 * u).max(0.95), Color32::from_rgb(0xFF, 0x99, 0x33)), StrokeKind::Inside);
            painter.rect_stroke(Rect::from_two_pos(pt(8.4, 8.4), pt(13.6, 13.6)), CornerRadius::same(1), Stroke::new((1.2 * u).max(0.95), Color32::from_rgb(0x22, 0xC5, 0x5E)), StrokeKind::Inside);
            painter.circle_filled(pt(2.4, 2.4), 0.9 * u, color);
            painter.circle_filled(pt(13.6, 13.6), 0.9 * u, color);
        }
        IconKind::HeaderIcon => {
            let doc = Rect::from_two_pos(pt(3.0, 2.2), pt(13.0, 13.8));
            painter.rect_filled(doc, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 16));
            painter.rect_filled(Rect::from_two_pos(pt(3.0, 2.2), pt(13.0, 5.4)), CornerRadius::same(1), Color32::from_rgb(0xFF, 0x99, 0x33));
            painter.rect_stroke(doc, CornerRadius::same(1), thin, StrokeKind::Inside);
            painter.line_segment([pt(5.0, 8.4), pt(11.0, 8.4)], thin);
            painter.line_segment([pt(5.0, 10.8), pt(9.5, 10.8)], thin);
        }
        IconKind::FooterIcon => {
            let doc = Rect::from_two_pos(pt(3.0, 2.2), pt(13.0, 13.8));
            painter.rect_filled(doc, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 16));
            painter.rect_filled(Rect::from_two_pos(pt(3.0, 10.6), pt(13.0, 13.8)), CornerRadius::same(1), Color32::from_rgb(0xFF, 0x99, 0x33));
            painter.rect_stroke(doc, CornerRadius::same(1), thin, StrokeKind::Inside);
            painter.line_segment([pt(5.0, 5.2), pt(11.0, 5.2)], thin);
            painter.line_segment([pt(5.0, 7.6), pt(9.5, 7.6)], thin);
        }
        IconKind::PageNumIcon => {
            let doc = Rect::from_two_pos(pt(3.0, 2.2), pt(13.0, 13.8));
            painter.rect_filled(doc, CornerRadius::same(1), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 16));
            painter.rect_stroke(doc, CornerRadius::same(1), thin, StrokeKind::Inside);
            painter.line_segment([pt(5.0, 5.0), pt(11.0, 5.0)], thin);
            painter.line_segment([pt(5.0, 7.4), pt(9.5, 7.4)], thin);
            painter.text(pt(9.8, 11.1), Align2::CENTER_CENTER, "#", FontId::proportional((6.2 * u).max(6.8)), Color32::from_rgb(0x60, 0xA5, 0xFA));
        }
        IconKind::Settings | IconKind::Customize | IconKind::Ribbon => {
            painter.circle_stroke(c, 2.5 * u, st);
            painter.circle_stroke(c, 4.8 * u, thin);
            for i in 0..8 {
                let a = (i as f32 / 8.0) * TAU;
                let dir = Vec2::new(a.cos(), a.sin());
                painter.line_segment([c + dir * (4.8 * u), c + dir * (6.7 * u)], st);
            }
        }
        IconKind::Footnote => {
            painter.text(pt(7.0, 8.5), Align2::CENTER_CENTER, "1", FontId::proportional((10.5 * u).max(10.0)), color);
            painter.text(pt(11.5, 4.5), Align2::CENTER_CENTER, "*", FontId::proportional((7.0 * u).max(7.0)), color);
        }
        other => extended::draw_extended(painter, rect, other, color),
    }
}

/// Draw a clickable icon button inside a toolbar or header bar.
pub fn icon_button(ui: &mut Ui, kind: IconKind, size: f32, color: Color32, hover_bg: Color32, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), hover_bg);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    draw_icon(ui.painter(), rect.shrink(size * 0.2), kind, color);
    resp.on_hover_text(tip).clicked()
}
