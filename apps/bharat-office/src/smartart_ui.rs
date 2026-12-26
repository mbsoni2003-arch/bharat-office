//! **MS Office–Style SmartArt Studio & Live Text Pane** shared across
//! **Bharat Writer** (`wordcraft_doc::smart_art` + `smartArt.*` commands)
//! and **Bharat Slides** (`ShapeKind::SmartArt` vector renderer).
//!
//! Features:
//! - Full **8-layout gallery** (`Basic List`, `Basic Process`, `Basic Cycle`,
//!   `Hierarchy / Org Chart`, `Basic Pyramid`, `Basic Radial`, `Basic Matrix`, `Basic Venn`)
//!   with category filters and live miniature vector previews.
//! - **7 color palettes** (`Colorful`, `Accent 1`–`Accent 6`).
//! - **Interactive Outline / Text Pane** (`Add Item`, `Add Sub-item`, `Promote`, `Demote`,
//!   `Move ↑/↓`, `Delete`, live inline text editing).
//! - Shared crisp `egui::Painter` vector renderer for slide canvas, slideshow, and previews.

use bharat_design::{Palette, accent_button, section_header};
use egui::{
    Align2, Color32, CornerRadius, FontId, Key, Painter, Pos2, Rect, ScrollArea, Sense, Stroke,
    StrokeKind, TextEdit, Vec2,
};
use serde_json::json;
use wordcraft_doc::props::Rgb;
use wordcraft_doc::smart_art::{SmartArtColors, SmartArtItem, SmartArtLayout, SmartArtSpec};
use wordcraft_engine::Session;

const CATEGORIES: &[&str] = &["All", "List", "Process", "Cycle", "Hierarchy", "Relationship", "Matrix", "Pyramid"];

const COLOR_VARIANTS: &[(SmartArtColors, &str, &str)] = &[
    (SmartArtColors::Colorful, "colorful", "Colorful"),
    (SmartArtColors::Accent1, "accent1", "Navy (A1)"),
    (SmartArtColors::Accent2, "accent2", "Saffron (A2)"),
    (SmartArtColors::Accent3, "accent3", "Green (A3)"),
    (SmartArtColors::Accent4, "accent4", "Teal (A4)"),
    (SmartArtColors::Accent5, "accent5", "Purple (A5)"),
    (SmartArtColors::Accent6, "accent6", "Slate (A6)"),
];

/// Default Indian-ready Bharat Office theme accents matching `wordcraft_doc::smart_art`.
const DEFAULT_ACCENTS: [Rgb; 6] = [
    Rgb(0x0F, 0x33, 0x7D), // Ashoka Navy
    Rgb(0xE9, 0x71, 0x32), // Saffron
    Rgb(0x13, 0x88, 0x08), // India Green
    Rgb(0x0F, 0x9E, 0xD5), // Sky Teal
    Rgb(0x71, 0x2E, 0x8D), // Royal Purple
    Rgb(0x47, 0x55, 0x69), // Slate
];

#[derive(Clone, Debug)]
pub struct SmartArtStudioState {
    pub open: bool,
    pub category: usize,
    pub layout: SmartArtLayout,
    pub colors: SmartArtColors,
    pub items: Vec<SmartArtItem>,
    pub selected_item: usize,
    /// When editing an existing SmartArt element in Slides, holds its element ID.
    pub editing_slide_el: Option<u32>,
    /// True when opened from Writer to insert/edit in `Session`.
    pub for_writer: bool,
}

impl Default for SmartArtStudioState {
    fn default() -> Self {
        let spec = default_spec(SmartArtLayout::Process);
        Self {
            open: false,
            category: 0,
            layout: spec.layout,
            colors: spec.colors,
            items: spec.items,
            selected_item: 0,
            editing_slide_el: None,
            for_writer: false,
        }
    }
}

pub fn default_spec(layout: SmartArtLayout) -> SmartArtSpec {
    let items = match layout {
        SmartArtLayout::BasicList => vec![
            SmartArtItem::new("Executive Summary", 0),
            SmartArtItem::new("Key Milestones", 0),
            SmartArtItem::new("Next Quarter Plan", 0),
        ],
        SmartArtLayout::Process => vec![
            SmartArtItem::new("Plan", 0),
            SmartArtItem::new("Build", 0),
            SmartArtItem::new("Review", 0),
            SmartArtItem::new("Launch", 0),
        ],
        SmartArtLayout::Cycle => vec![
            SmartArtItem::new("Discover", 0),
            SmartArtItem::new("Design", 0),
            SmartArtItem::new("Deliver", 0),
            SmartArtItem::new("Measure", 0),
        ],
        SmartArtLayout::Hierarchy => vec![
            SmartArtItem::new("Director", 0),
            SmartArtItem::new("Product", 1),
            SmartArtItem::new("Engineering", 1),
            SmartArtItem::new("Operations", 1),
        ],
        SmartArtLayout::Pyramid => vec![
            SmartArtItem::new("Vision", 0),
            SmartArtItem::new("Strategy", 0),
            SmartArtItem::new("Execution", 0),
        ],
        SmartArtLayout::Radial => vec![
            SmartArtItem::new("Core Goal", 0),
            SmartArtItem::new("Quality", 1),
            SmartArtItem::new("Speed", 1),
            SmartArtItem::new("Scale", 1),
            SmartArtItem::new("Trust", 1),
        ],
        SmartArtLayout::Matrix => vec![
            SmartArtItem::new("Strengths", 0),
            SmartArtItem::new("Weaknesses", 0),
            SmartArtItem::new("Opportunities", 0),
            SmartArtItem::new("Threats", 0),
        ],
        SmartArtLayout::Venn => vec![
            SmartArtItem::new("Design", 0),
            SmartArtItem::new("Tech", 0),
            SmartArtItem::new("Business", 0),
        ],
    };
    SmartArtSpec {
        layout,
        colors: SmartArtColors::Colorful,
        items,
    }
}

pub fn palette_color(colors: SmartArtColors, idx: usize, opacity: f32) -> Color32 {
    let base = match colors {
        SmartArtColors::Colorful => DEFAULT_ACCENTS[idx % DEFAULT_ACCENTS.len()],
        SmartArtColors::Accent1 => DEFAULT_ACCENTS[0],
        SmartArtColors::Accent2 => DEFAULT_ACCENTS[1],
        SmartArtColors::Accent3 => DEFAULT_ACCENTS[2],
        SmartArtColors::Accent4 => DEFAULT_ACCENTS[3],
        SmartArtColors::Accent5 => DEFAULT_ACCENTS[4],
        SmartArtColors::Accent6 => DEFAULT_ACCENTS[5],
    };
    let shade = if colors == SmartArtColors::Colorful {
        1.0
    } else {
        1.0 - (idx % 4) as f32 * 0.14
    };
    let r = (base.0 as f32 * shade + 255.0 * (1.0 - shade) * 0.25).clamp(0.0, 255.0) as u8;
    let g = (base.1 as f32 * shade + 255.0 * (1.0 - shade) * 0.25).clamp(0.0, 255.0) as u8;
    let b = (base.2 as f32 * shade + 255.0 * (1.0 - shade) * 0.25).clamp(0.0, 255.0) as u8;
    let a = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

fn color_id(colors: SmartArtColors) -> &'static str {
    COLOR_VARIANTS
        .iter()
        .find(|(c, _, _)| *c == colors)
        .map(|(_, id, _)| *id)
        .unwrap_or("colorful")
}

/// Draw a crisp vector SmartArt graphic into `rect` (works at thumbnail AND full slide sizes).
pub fn draw_smartart_vector(p: &Painter, rect: Rect, spec: &SmartArtSpec, opacity: f32, show_labels: bool) {
    let cp = p.with_clip_rect(rect);
    let pad = if show_labels { (rect.width().min(rect.height()) * 0.06).clamp(6.0, 16.0) } else { 4.0 };
    let inner = rect.shrink(pad);
    if inner.width() < 8.0 || inner.height() < 8.0 {
        return;
    }
    let items: Vec<&SmartArtItem> = spec.items.iter().collect();
    if items.is_empty() {
        return;
    }
    let fsz = if show_labels {
        (inner.height() / 16.0).clamp(8.5, 13.5)
    } else {
        6.0
    };
    let draw_label = |br: Rect, txt: &str, col: Color32| {
        if !show_labels || txt.trim().is_empty() {
            return;
        }
        let max_chars = ((br.width() / (fsz * 0.56)).floor() as usize).max(3);
        let s: String = if txt.chars().count() > max_chars {
            let mut t: String = txt.chars().take(max_chars.saturating_sub(1)).collect();
            t.push('…');
            t
        } else {
            txt.to_string()
        };
        cp.text(br.center(), Align2::CENTER_CENTER, s, FontId::proportional(fsz), col);
    };

    match spec.layout {
        SmartArtLayout::BasicList => {
            let n = items.len().min(6);
            let gap = if show_labels { 6.0 } else { 2.5 };
            let rh = ((inner.height() - gap * (n.saturating_sub(1) as f32)) / n as f32).max(4.0);
            for (i, it) in items.iter().take(n).enumerate() {
                let indent = if show_labels { it.level as f32 * 14.0 } else { 0.0 };
                let br = Rect::from_min_size(
                    Pos2::new(inner.min.x + indent, inner.min.y + i as f32 * (rh + gap)),
                    Vec2::new((inner.width() - indent).max(12.0), rh),
                );
                cp.rect_filled(br, CornerRadius::same(if show_labels { 6 } else { 2 }), palette_color(spec.colors, i, opacity));
                draw_label(br, &it.text, Color32::WHITE);
            }
        }
        SmartArtLayout::Process => {
            let n = items.len().min(6);
            let arrow_w = if show_labels { 14.0 } else { 5.0 };
            let bw = ((inner.width() - arrow_w * (n.saturating_sub(1) as f32)) / n as f32).max(6.0);
            let bh = (inner.height() * 0.56).max(8.0);
            let by = inner.center().y - bh * 0.5;
            for (i, it) in items.iter().take(n).enumerate() {
                let bx = inner.min.x + i as f32 * (bw + arrow_w);
                let br = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(bw, bh));
                cp.rect_filled(br, CornerRadius::same(if show_labels { 8 } else { 2 }), palette_color(spec.colors, i, opacity));
                draw_label(br, &it.text, Color32::WHITE);
                if i + 1 < n {
                    let ax = bx + bw + arrow_w * 0.5;
                    let ay = br.center().y;
                    let r = if show_labels { 4.5 } else { 1.8 };
                    cp.add(egui::Shape::convex_polygon(
                        vec![Pos2::new(ax - r, ay - r), Pos2::new(ax + r, ay), Pos2::new(ax - r, ay + r)],
                        palette_color(spec.colors, i, opacity * 0.85),
                        Stroke::NONE,
                    ));
                }
            }
        }
        SmartArtLayout::Cycle => {
            let n = items.len().min(8);
            let ctr = inner.center();
            let rad = (inner.width().min(inner.height()) * 0.34).max(6.0);
            let node_r = if show_labels { (rad * 0.42).clamp(14.0, 34.0) } else { 4.2 };
            cp.circle_stroke(ctr, rad, Stroke::new(if show_labels { 2.0 } else { 1.0 }, Color32::from_gray(175)));
            for (i, it) in items.iter().take(n).enumerate() {
                let ang = -std::f32::consts::FRAC_PI_2 + (i as f32 / n as f32) * std::f32::consts::TAU;
                let nc = Pos2::new(ctr.x + ang.cos() * rad, ctr.y + ang.sin() * rad);
                let nr = Rect::from_center_size(nc, Vec2::splat(node_r * 2.0));
                cp.circle_filled(nc, node_r, palette_color(spec.colors, i, opacity));
                draw_label(nr, &it.text, Color32::WHITE);
            }
        }
        SmartArtLayout::Hierarchy => {
            let root = items[0];
            let kids: Vec<&SmartArtItem> = items.iter().skip(1).take(5).copied().collect();
            let bw = (inner.width() * 0.34).max(10.0);
            let bh = (inner.height() * 0.24).max(6.0);
            let root_r = Rect::from_center_size(Pos2::new(inner.center().x, inner.min.y + bh * 0.65), Vec2::new(bw, bh));
            let line_col = Color32::from_rgb(0x64, 0x74, 0x8B);
            if !kids.is_empty() {
                let kn = kids.len();
                let gap = if show_labels { 8.0 } else { 2.5 };
                let kw = ((inner.width() - gap * (kn.saturating_sub(1) as f32)) / kn as f32).max(6.0);
                let ky = inner.max.y - bh * 1.15;
                let mid_y = (root_r.max.y + ky) * 0.5;
                cp.line_segment([Pos2::new(root_r.center().x, root_r.max.y), Pos2::new(root_r.center().x, mid_y)], Stroke::new(1.5, line_col));
                let left_x = inner.min.x + kw * 0.5;
                let right_x = inner.min.x + (kn - 1) as f32 * (kw + gap) + kw * 0.5;
                cp.line_segment([Pos2::new(left_x, mid_y), Pos2::new(right_x, mid_y)], Stroke::new(1.5, line_col));
                for (i, k) in kids.iter().enumerate() {
                    let kr = Rect::from_min_size(Pos2::new(inner.min.x + i as f32 * (kw + gap), ky), Vec2::new(kw, bh));
                    cp.line_segment([Pos2::new(kr.center().x, mid_y), Pos2::new(kr.center().x, kr.min.y)], Stroke::new(1.5, line_col));
                    cp.rect_filled(kr, CornerRadius::same(if show_labels { 6 } else { 2 }), palette_color(spec.colors, i + 1, opacity));
                    draw_label(kr, &k.text, Color32::WHITE);
                }
            }
            cp.rect_filled(root_r, CornerRadius::same(if show_labels { 6 } else { 2 }), palette_color(spec.colors, 0, opacity));
            draw_label(root_r, &root.text, Color32::WHITE);
        }
        SmartArtLayout::Pyramid => {
            let n = items.len().min(6);
            let gap = if show_labels { 4.0 } else { 1.5 };
            let bh = ((inner.height() - gap * (n.saturating_sub(1) as f32)) / n as f32).max(4.0);
            for (i, it) in items.iter().take(n).enumerate() {
                let frac_top = i as f32 / n as f32;
                let frac_bot = (i + 1) as f32 / n as f32;
                let y0 = inner.min.y + i as f32 * (bh + gap);
                let y1 = y0 + bh;
                let hw0 = inner.width() * 0.5 * (0.14 + 0.86 * frac_top);
                let hw1 = inner.width() * 0.5 * (0.14 + 0.86 * frac_bot);
                let cx = inner.center().x;
                cp.add(egui::Shape::convex_polygon(
                    vec![Pos2::new(cx - hw0, y0), Pos2::new(cx + hw0, y0), Pos2::new(cx + hw1, y1), Pos2::new(cx - hw1, y1)],
                    palette_color(spec.colors, i, opacity),
                    Stroke::NONE,
                ));
                let tr = Rect::from_center_size(Pos2::new(cx, (y0 + y1) * 0.5), Vec2::new((hw0 + hw1).max(16.0), bh));
                draw_label(tr, &it.text, Color32::WHITE);
            }
        }
        SmartArtLayout::Radial => {
            let ctr = inner.center();
            let rad = (inner.width().min(inner.height()) * 0.34).max(6.0);
            let cr = if show_labels { (rad * 0.48).clamp(16.0, 38.0) } else { 5.2 };
            let sr = if show_labels { (rad * 0.34).clamp(12.0, 28.0) } else { 3.5 };
            let sats: Vec<&SmartArtItem> = items.iter().skip(1).take(6).copied().collect();
            for (i, s) in sats.iter().enumerate() {
                let ang = -std::f32::consts::FRAC_PI_2 + (i as f32 / sats.len().max(1) as f32) * std::f32::consts::TAU;
                let sc = Pos2::new(ctr.x + ang.cos() * rad, ctr.y + ang.sin() * rad);
                cp.line_segment([ctr, sc], Stroke::new(if show_labels { 2.0 } else { 1.0 }, Color32::from_gray(165)));
                cp.circle_filled(sc, sr, palette_color(spec.colors, i + 1, opacity));
                draw_label(Rect::from_center_size(sc, Vec2::splat(sr * 2.0)), &s.text, Color32::WHITE);
            }
            cp.circle_filled(ctr, cr, palette_color(spec.colors, 0, opacity));
            draw_label(Rect::from_center_size(ctr, Vec2::splat(cr * 2.0)), &items[0].text, Color32::WHITE);
        }
        SmartArtLayout::Matrix => {
            let gap = if show_labels { 6.0 } else { 2.0 };
            let qw = ((inner.width() - gap) * 0.5).max(6.0);
            let qh = ((inner.height() - gap) * 0.5).max(6.0);
            for i in 0..items.len().min(4) {
                let c = (i % 2) as f32;
                let r = (i / 2) as f32;
                let qr = Rect::from_min_size(
                    Pos2::new(inner.min.x + c * (qw + gap), inner.min.y + r * (qh + gap)),
                    Vec2::new(qw, qh),
                );
                cp.rect_filled(qr, CornerRadius::same(if show_labels { 6 } else { 2 }), palette_color(spec.colors, i, opacity));
                draw_label(qr, &items[i].text, Color32::WHITE);
            }
        }
        SmartArtLayout::Venn => {
            let n = items.len().min(4);
            let ctr = inner.center();
            let rad = (inner.width().min(inner.height()) * 0.31).max(6.0);
            let off = rad * 0.52;
            for (i, it) in items.iter().take(n).enumerate() {
                let ang = -std::f32::consts::FRAC_PI_2 + (i as f32 / n as f32) * std::f32::consts::TAU;
                let cc = Pos2::new(ctr.x + ang.cos() * off, ctr.y + ang.sin() * off);
                cp.circle_filled(cc, rad, palette_color(spec.colors, i, opacity * 0.72));
                cp.circle_stroke(cc, rad, Stroke::new(if show_labels { 1.4 } else { 0.6 }, Color32::WHITE));
                let lp = Pos2::new(ctr.x + ang.cos() * off * 1.45, ctr.y + ang.sin() * off * 1.45);
                draw_label(Rect::from_center_size(lp, Vec2::new(rad * 1.4, 24.0)), &it.text, Color32::WHITE);
            }
        }
    }
}

/// Show the full **MS Office "Choose a SmartArt Graphic" Studio** modal.
/// Returns `Some(SmartArtSpec)` when the user clicks **Insert / Apply**.
pub fn show_smartart_studio(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut SmartArtStudioState,
) -> Option<SmartArtSpec> {
    if !st.open {
        return None;
    }
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        st.open = false;
        return None;
    }
    let mut open = st.open;
    let mut close_req = false;
    let mut result = None;

    let screen = ctx.content_rect();
    let max_w = (screen.width() - 36.0).clamp(480.0, 820.0);
    let max_h = (screen.height() - 56.0).clamp(380.0, 560.0);

    egui::Window::new("SmartArt Graphic Studio")
        .id(egui::Id::unique("bo-smartart-studio"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(max_w, max_h))
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::NONE
                .fill(pal.card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(16))
                .shadow(egui::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: pal.shadow,
                }),
        )
        .show(ctx, |ui| {
            let mode_lbl = if st.editing_slide_el.is_some() {
                "Edit SmartArt diagram layout, colors, and outline"
            } else {
                "Choose a SmartArt graphic, customize colors, and edit items"
            };
            section_header(ui, "Choose a SmartArt Graphic", mode_lbl, pal);
            ui.separator();

            // Category filter row
            ui.horizontal_wrapped(|ui| {
                for (i, cat) in CATEGORIES.iter().enumerate() {
                    if ui.selectable_label(st.category == i, *cat).clicked() {
                        st.category = i;
                    }
                }
            });
            ui.add_space(6.0);

            let body_h = (max_h - 170.0).max(200.0);
            ui.horizontal_top(|ui| {
                // LEFT: Visual 8-layout gallery
                ui.vertical(|ui| {
                    ui.set_width(300.0);
                    ui.label(egui::RichText::new("Layouts").size(11.5).strong().color(pal.ink));
                    ScrollArea::vertical().id_salt("bo-sa-gallery").max_height(body_h).show(ui, |ui| {
                        let cat_name = CATEGORIES[st.category];
                        let filtered: Vec<SmartArtLayout> = SmartArtLayout::ALL
                            .into_iter()
                            .filter(|l| st.category == 0 || l.category().eq_ignore_ascii_case(cat_name))
                            .collect();
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                            for lay in filtered {
                                let selected = st.layout == lay;
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(138.0, 86.0), Sense::click());
                                ui.painter().rect_filled(r, CornerRadius::same(8), if selected { pal.accent_soft } else { pal.card_alt });
                                ui.painter().rect_stroke(
                                    r,
                                    CornerRadius::same(8),
                                    Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { pal.accent } else { pal.divider }),
                                    StrokeKind::Inside,
                                );
                                let preview = Rect::from_min_max(Pos2::new(r.min.x + 8.0, r.min.y + 6.0), Pos2::new(r.max.x - 8.0, r.max.y - 22.0));
                                let demo = SmartArtSpec { layout: lay, colors: st.colors, items: default_spec(lay).items };
                                draw_smartart_vector(ui.painter(), preview, &demo, 1.0, false);
                                ui.painter().text(
                                    Pos2::new(r.center().x, r.max.y - 10.0),
                                    Align2::CENTER_CENTER,
                                    lay.label(),
                                    FontId::proportional(10.5),
                                    pal.ink,
                                );
                                if resp.clicked() {
                                    st.layout = lay;
                                }
                            }
                        });
                    });
                });

                ui.separator();

                // RIGHT: Live preview + Color swatches + Interactive Outline / Text Pane
                ui.vertical(|ui| {
                    let preview_w = ui.available_width().max(260.0);
                    let live_spec = SmartArtSpec {
                        layout: st.layout,
                        colors: st.colors,
                        items: st.items.clone(),
                    };
                    let (pr, _) = ui.allocate_exact_size(Vec2::new(preview_w, 150.0), Sense::hover());
                    ui.painter().rect_filled(pr, CornerRadius::same(8), Color32::WHITE);
                    ui.painter().rect_stroke(pr, CornerRadius::same(8), Stroke::new(1.0, pal.divider), StrokeKind::Inside);
                    draw_smartart_vector(ui.painter(), pr, &live_spec, 1.0, true);

                    ui.add_space(6.0);
                    // Color palette strip
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new("Colors:").size(11.0).strong().color(pal.ink));
                        for (c, _, lbl) in COLOR_VARIANTS {
                            let active = st.colors == *c;
                            if ui.selectable_label(active, *lbl).clicked() {
                                st.colors = *c;
                            }
                        }
                    });

                    ui.add_space(4.0);
                    // Outline toolbar (MS Office Create Graphic controls)
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Text Pane").size(11.0).strong().color(pal.ink));
                        if ui.small_button("+ Item").clicked() && st.items.len() < 20 {
                            let lvl = st.items.get(st.selected_item).map(|it| it.level).unwrap_or(0);
                            st.items.push(SmartArtItem::new(format!("Item {}", st.items.len() + 1), lvl));
                            st.selected_item = st.items.len() - 1;
                        }
                        if ui.small_button("← Promote").clicked()
                            && let Some(it) = st.items.get_mut(st.selected_item)
                        {
                            it.level = it.level.saturating_sub(1);
                        }
                        if ui.small_button("→ Demote").clicked()
                            && let Some(it) = st.items.get_mut(st.selected_item)
                        {
                            it.level = (it.level + 1).min(4);
                        }
                        if ui.small_button("Delete").clicked() && st.items.len() > 1 {
                            let idx = st.selected_item.min(st.items.len() - 1);
                            st.items.remove(idx);
                            st.selected_item = idx.saturating_sub(1);
                        }
                    });

                    ScrollArea::vertical().id_salt("bo-sa-outline").max_height((body_h - 210.0).max(90.0)).show(ui, |ui| {
                        for (idx, it) in st.items.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.add_space(it.level as f32 * 14.0);
                                let dot_col = palette_color(st.colors, idx, 1.0);
                                let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                ui.painter().circle_filled(dr.center(), 3.5, dot_col);
                                let resp = ui.add(
                                    TextEdit::singleline(&mut it.text)
                                        .desired_width((ui.available_width() - 8.0).max(120.0)),
                                );
                                if resp.gained_focus() || resp.clicked() {
                                    st.selected_item = idx;
                                }
                            });
                        }
                    });
                });
            });

            ui.separator();
            ui.horizontal(|ui| {
                let cta = if st.editing_slide_el.is_some() { "Apply Changes" } else { "Insert SmartArt" };
                if accent_button(ui, cta, pal) {
                    result = Some(SmartArtSpec {
                        layout: st.layout,
                        colors: st.colors,
                        items: st.items.clone(),
                    });
                    close_req = true;
                }
                if ui.button("Cancel").clicked() {
                    close_req = true;
                }
            });
        });

    st.open = open && !close_req;
    result
}

/// Live docked **SmartArt Text Pane** for Bharat Writer (shown when `session.view.smart_art_pane` is true).
pub fn show_writer_smartart_pane(
    ui: &mut egui::Ui,
    pal: &Palette,
    session: &mut Session,
    changed: &mut bool,
    status: &mut String,
) {
    let spec_opt = wordcraft_engine::cmd::smart_art::selected_smart_art(session);
    egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("SmartArt Text Pane").strong().size(12.5).color(pal.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("×").clicked() {
                        session.view.smart_art_pane = false;
                    }
                });
            });
            ui.separator();

            let Some(spec) = spec_opt else {
                ui.label(egui::RichText::new("Select a SmartArt graphic on the page to edit its outline, layout, and colors.").size(11.2).color(pal.ink_muted));
                return;
            };

            let mut items = spec.items.clone();
            let mut dirty = false;

            ui.horizontal_wrapped(|ui| {
                if ui.small_button("+ After").clicked() {
                    let _ = session.run("smartArt.addShape", &json!({"text": "New item"}));
                    *changed = true;
                    *status = "Added SmartArt shape".into();
                    return;
                }
                if ui.small_button("+ Sub").clicked() {
                    let _ = session.run("smartArt.addShape", &json!({"text": "Sub item", "below": true}));
                    *changed = true;
                    *status = "Added SmartArt sub-item".into();
                    return;
                }
                if ui.small_button("← Promote").clicked() {
                    let _ = session.run("smartArt.promote", &json!({}));
                    *changed = true;
                }
                if ui.small_button("→ Demote").clicked() {
                    let _ = session.run("smartArt.demote", &json!({}));
                    *changed = true;
                }
                if ui.small_button("Reset").clicked() {
                    let _ = session.run("smartArt.reset", &json!({}));
                    *changed = true;
                }
            });

            // Quick layout switcher
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Layout:").size(11.0).color(pal.ink_muted));
                egui::ComboBox::from_id_salt("bo-sa-writer-layout")
                    .selected_text(spec.layout.label())
                    .show_ui(ui, |ui| {
                        for lay in SmartArtLayout::ALL {
                            if ui.selectable_label(spec.layout == lay, lay.label()).clicked() {
                                let _ = session.run("smartArt.layout", &json!({"layout": lay.id()}));
                                *changed = true;
                            }
                        }
                    });
            });

            // Quick color switcher
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Colors:").size(11.0).color(pal.ink_muted));
                egui::ComboBox::from_id_salt("bo-sa-writer-color")
                    .selected_text(color_id(spec.colors))
                    .show_ui(ui, |ui| {
                        for (c, id, lbl) in COLOR_VARIANTS {
                            if ui.selectable_label(spec.colors == *c, *lbl).clicked() {
                                let _ = session.run("smartArt.colors", &json!({"variant": id}));
                                *changed = true;
                            }
                        }
                    });
            });

            ui.separator();
            ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                let mut remove_idx = None;
                let items_len = items.len();
                for (idx, it) in items.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add_space(it.level as f32 * 10.0);
                        if ui.add(TextEdit::singleline(&mut it.text).desired_width((ui.available_width() - 28.0).max(80.0))).changed() {
                            dirty = true;
                        }
                        if items_len > 1 && ui.small_button("×").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                }
                if let Some(i) = remove_idx {
                    items.remove(i);
                    dirty = true;
                }
            });

            if dirty {
                let json_items: Vec<serde_json::Value> = items
                    .iter()
                    .map(|it| json!({"text": it.text, "level": it.level}))
                    .collect();
                let _ = session.run("smartArt.items", &json!({"items": json_items}));
                *changed = true;
            }
        });
}
