//! Authentic **Microsoft PowerPoint Fluent Ribbon** for **Bharat Slides**.
//!
//! 9 tabs (`Home` · `Insert` · `Design` · `Transitions` · `Animations` · `Slide Show` · `Review` · `View` · `Impress`)
//! in PowerPoint Coral (`#C43E1C`), true vector icons, visual mini Shapes Gallery, styled theme cards,
//! KeyTip badges, and live LibreOffice Impress backend indicator.

use bharat_design::Palette;
use bharat_icons::{IconKind, draw_icon};
use bharat_slides::{AnimationKind, ShapeKind, SlideLayout, SlideSize, THEME_PRESETS, TextAlign, TransitionKind};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

pub const PPT_CORAL: Color32 = Color32::from_rgb(0xC4, 0x3E, 0x1C);
pub const PPT_CORAL_DARK: Color32 = Color32::from_rgb(0x9E, 0x30, 0x15);
pub const PPT_CORAL_SOFT: Color32 = Color32::from_rgba_premultiplied(20, 6, 3, 26);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlidesTab {
    #[default]
    Home,
    Insert,
    Design,
    Transitions,
    Animations,
    SlideShow,
    Review,
    View,
    Impress,
}

impl SlidesTab {
    pub const ALL: [(SlidesTab, &'static str); 9] = [
        (SlidesTab::Home, "Home"),
        (SlidesTab::Insert, "Insert"),
        (SlidesTab::Design, "Design"),
        (SlidesTab::Transitions, "Transitions"),
        (SlidesTab::Animations, "Animations"),
        (SlidesTab::SlideShow, "Slide Show"),
        (SlidesTab::Review, "Review"),
        (SlidesTab::View, "View"),
        (SlidesTab::Impress, "Impress"),
    ];

    pub fn keytip(self) -> &'static str {
        match self {
            SlidesTab::Home => "H",
            SlidesTab::Insert => "N",
            SlidesTab::Design => "G",
            SlidesTab::Transitions => "K",
            SlidesTab::Animations => "A",
            SlidesTab::SlideShow => "S",
            SlidesTab::Review => "R",
            SlidesTab::View => "W",
            SlidesTab::Impress => "L",
        }
    }
}

#[derive(Clone, Debug)]
pub enum SlidesAction {
    // File & LibreOffice Impress I/O
    NewDeck,
    OpenDeck,
    SavePptx,
    SaveAsOdp,
    ExportPdf,
    // Undo/Redo & Clipboard
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Duplicate,
    Delete,
    FormatPainter,
    // Slides
    NewSlide(SlideLayout),
    SetLayout(SlideLayout),
    DuplicateSlide,
    DeleteSlide,
    ToggleHideSlide,
    MoveSlideUp,
    MoveSlideDown,
    // Text Formatting (selected element)
    ToggleBold,
    ToggleItalic,
    ToggleUnderline,
    ToggleStrike,
    ToggleSuperscript,
    ToggleSubscript,
    GrowFont,
    ShrinkFont,
    ClearFormatting,
    SetAlign(TextAlign),
    IndentList,
    OutdentList,
    ToggleBullets,
    // Insert Elements
    InsertShape(ShapeKind),
    OpenSmartArtStudio,
    // Arrange
    BringToFront,
    BringForward,
    SendBackward,
    SendToBack,
    Group,
    Ungroup,
    Regroup,
    // Design
    ApplyTheme(usize),
    SetSlideSize(SlideSize),
    OpenMasterEditor,
    OpenFormatBackground,
    OpenPageSetup,
    ApplyDeckTemplate(&'static str),
    ExportHtml5Bundle,
    SetAnimTrigger(bharat_slides::AnimTrigger),
    // Transitions & Animations
    SetTransition(TransitionKind),
    ApplyTransitionAll,
    SetAnimation(AnimationKind),
    PreviewAnimation,
    ApplyAnimPainter,
    OpenEffectOptions,
    // Slide Show
    StartFromBeginning,
    StartFromCurrent,
    StartPresenterView,
    RehearseTimings,
    OpenSetUpShow,
    ExportHandoutSvg,
    ToggleAnimPane,
    InsertPictureFile,
    // Insert subfunction dialogs
    OpenHeaderFooter,
    OpenActionSettings,
    // Review
    AddComment,
    SpellCheck,
    // View
    ToggleGridlines,
    ToggleRuler,
    ToggleNotes,
    ToggleSorter,
    ToggleFormatPane,
    ToggleCommentsPane,
    SetZoom(u32),
    // Help
    OpenShortcuts,
}

pub struct SlidesRibbonView {
    pub active_tab: SlidesTab,
    pub lo_available: bool,
    pub lo_label: String,
    pub ribbon_collapsed: bool,
    pub keytip_prefix: Option<String>,
    pub cur_theme: String,
    pub cur_font_size: f32,
    pub cur_bold: bool,
    pub cur_italic: bool,
    pub cur_underline: bool,
    pub cur_strike: bool,
    pub cur_superscript: bool,
    pub cur_subscript: bool,
    pub cur_align: TextAlign,
    pub cur_bullets: bool,
    pub cur_transition: TransitionKind,
    pub cur_animation: AnimationKind,
    pub cur_layout: SlideLayout,
    pub cur_size: SlideSize,
    pub cur_hidden: bool,
    pub show_gridlines: bool,
    pub show_ruler: bool,
    pub show_notes: bool,
    pub sorter_view: bool,
    pub show_comments_pane: bool,
    pub format_painter_active: bool,
    pub rehearse_active: bool,
    pub total_rehearse_ms: u32,
    pub zoom_pct: u32,
}

fn fluent_group(ui: &mut Ui, pal: &Palette, title: &str, body: impl FnOnce(&mut Ui)) {
    let start_x = ui.cursor().min.x;
    let start_y = ui.cursor().min.y;
    ui.vertical(|ui| {
        ui.set_min_height(78.0);
        ui.set_max_height(78.0);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.horizontal(|ui| {
            ui.set_min_height(58.0);
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
            body(ui);
        });
        ui.add_space(2.0);
        let group_w = (ui.min_rect().width()).max(46.0);
        let (lbl_r, _) = ui.allocate_exact_size(Vec2::new(group_w, 13.0), Sense::hover());
        ui.painter().text(
            Pos2::new(lbl_r.center().x, lbl_r.center().y),
            Align2::CENTER_CENTER,
            title,
            FontId::proportional(9.5),
            pal.ink_muted,
        );
    });
    let _ = start_x;
    let sep_x = ui.min_rect().max.x;
    let _ = sep_x;
    let (div_r, _) = ui.allocate_exact_size(Vec2::new(9.0, 74.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(div_r.center().x, start_y + 3.0), Pos2::new(div_r.center().x, start_y + 73.0)],
        Stroke::new(0.8, pal.divider),
    );
}

fn r_large(ui: &mut Ui, pal: &Palette, icon: IconKind, tint: Color32, line1: &str, line2: &str, active: bool, tip: &str) -> bool {
    let w = (line1.len().max(line2.len()) as f32 * 5.8 + 18.0).max(48.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(4), PPT_CORAL_SOFT);
        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0, PPT_CORAL), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), pal.card_hover);
    }
    let ic = Rect::from_center_size(Pos2::new(rect.center().x, rect.min.y + 18.0), Vec2::splat(22.0));
    draw_icon(ui.painter(), ic, icon, if active { PPT_CORAL } else { tint });
    if line2.is_empty() {
        ui.painter().text(Pos2::new(rect.center().x, rect.max.y - 12.0), Align2::CENTER_CENTER, line1, FontId::proportional(10.0), pal.ink);
    } else {
        ui.painter().text(Pos2::new(rect.center().x, rect.max.y - 19.0), Align2::CENTER_CENTER, line1, FontId::proportional(9.8), pal.ink);
        ui.painter().text(Pos2::new(rect.center().x, rect.max.y - 8.0), Align2::CENTER_CENTER, line2, FontId::proportional(9.8), pal.ink);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

fn r_sm(ui: &mut Ui, pal: &Palette, icon: IconKind, tint: Color32, label: &str, active: bool, tip: &str) -> bool {
    let w = 23.0 + label.len() as f32 * 5.9;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(3), PPT_CORAL_SOFT);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(3), pal.card_hover);
    }
    let ic = Rect::from_center_size(Pos2::new(rect.min.x + 10.0, rect.center().y), Vec2::splat(13.0));
    draw_icon(ui.painter(), ic, icon, if active { PPT_CORAL } else { tint });
    ui.painter().text(
        Pos2::new(rect.min.x + 20.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(10.4),
        if active { PPT_CORAL } else { pal.ink },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

fn r_icon_sq(ui: &mut Ui, pal: &Palette, icon: IconKind, active: bool, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(23.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(3), PPT_CORAL_SOFT);
        ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0, PPT_CORAL), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(3), pal.card_hover);
    } else {
        ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(0.6, pal.divider), StrokeKind::Inside);
    }
    let ic = Rect::from_center_size(rect.center(), Vec2::splat(14.0));
    draw_icon(ui.painter(), ic, icon, if active { PPT_CORAL } else { pal.ink });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

fn r_toggle_chip(ui: &mut Ui, pal: &Palette, text: &str, active: bool, bold: bool, tip: &str) -> bool {
    let w = (text.len() as f32 * 6.2 + 13.0).max(23.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 23.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(3), PPT_CORAL_SOFT);
        ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0, PPT_CORAL), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(3), pal.card_hover);
    } else {
        ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(0.6, pal.divider), StrokeKind::Inside);
    }
    let fam = if bold { egui::FontFamily::Name("bo-bold".into()) } else { egui::FontFamily::Proportional };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::new(10.8, fam), if active { PPT_CORAL } else { pal.ink });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

fn r_mini_shape(ui: &mut Ui, pal: &Palette, kind: ShapeKind) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(25.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(3), PPT_CORAL_SOFT);
        ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(0.9, PPT_CORAL), StrokeKind::Inside);
    } else {
        ui.painter().rect_filled(rect, CornerRadius::same(3), if pal.is_dark { pal.card_alt } else { Color32::WHITE });
        ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(0.6, pal.divider), StrokeKind::Inside);
    }
    let p = ui.painter();
    let ir = rect.shrink(5.0);
    let st = Stroke::new(1.3, PPT_CORAL);
    let fill = Color32::from_rgba_unmultiplied(0xC4, 0x3E, 0x1C, 38);
    match kind {
        ShapeKind::Rect => {
            p.rect_filled(ir, CornerRadius::ZERO, fill);
            p.rect_stroke(ir, CornerRadius::ZERO, st, StrokeKind::Inside);
        }
        ShapeKind::RoundedRect => {
            p.rect_filled(ir, CornerRadius::same(3), fill);
            p.rect_stroke(ir, CornerRadius::same(3), st, StrokeKind::Inside);
        }
        ShapeKind::Ellipse => {
            p.circle_filled(ir.center(), ir.width() * 0.48, fill);
            p.circle_stroke(ir.center(), ir.width() * 0.48, st);
        }
        ShapeKind::Triangle => {
            let pts = vec![Pos2::new(ir.center().x, ir.min.y), Pos2::new(ir.max.x, ir.max.y), Pos2::new(ir.min.x, ir.max.y)];
            p.add(egui::Shape::convex_polygon(pts, fill, st));
        }
        ShapeKind::Diamond => {
            let pts = vec![
                Pos2::new(ir.center().x, ir.min.y),
                Pos2::new(ir.max.x, ir.center().y),
                Pos2::new(ir.center().x, ir.max.y),
                Pos2::new(ir.min.x, ir.center().y),
            ];
            p.add(egui::Shape::convex_polygon(pts, fill, st));
        }
        ShapeKind::RightArrow => {
            let my = ir.center().y;
            p.line_segment([Pos2::new(ir.min.x, my), Pos2::new(ir.max.x - 1.0, my)], st);
            p.line_segment([Pos2::new(ir.max.x - 5.0, my - 4.0), Pos2::new(ir.max.x - 1.0, my)], st);
            p.line_segment([Pos2::new(ir.max.x - 5.0, my + 4.0), Pos2::new(ir.max.x - 1.0, my)], st);
        }
        ShapeKind::LeftArrow => {
            let my = ir.center().y;
            p.line_segment([Pos2::new(ir.min.x + 1.0, my), Pos2::new(ir.max.x, my)], st);
            p.line_segment([Pos2::new(ir.min.x + 5.0, my - 4.0), Pos2::new(ir.min.x + 1.0, my)], st);
            p.line_segment([Pos2::new(ir.min.x + 5.0, my + 4.0), Pos2::new(ir.min.x + 1.0, my)], st);
        }
        ShapeKind::Callout => {
            let box_r = Rect::from_min_max(ir.min, Pos2::new(ir.max.x, ir.max.y - 3.5));
            p.rect_filled(box_r, CornerRadius::same(2), fill);
            p.rect_stroke(box_r, CornerRadius::same(2), st, StrokeKind::Inside);
            p.line_segment([Pos2::new(ir.min.x + 4.0, box_r.max.y), Pos2::new(ir.min.x + 2.0, ir.max.y)], st);
        }
        ShapeKind::Star => {
            p.text(rect.center(), Align2::CENTER_CENTER, "★", FontId::proportional(13.0), PPT_CORAL);
        }
        _ => {
            p.line_segment([Pos2::new(ir.min.x, ir.max.y - 1.0), Pos2::new(ir.max.x, ir.min.y + 1.0)], st);
        }
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(kind.label()).clicked()
}

fn draw_star_poly(p: &egui::Painter, center: Pos2, outer_r: f32, inner_r: f32, fill: Color32, stroke: Stroke) {
    // Draw a crisp 5-point PowerPoint star using 5 convex triangles around center (zero concave skew!).
    for i in 0..5 {
        let a0 = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 5.0;
        let al = a0 - std::f32::consts::FRAC_PI_2 / 2.5;
        let ar = a0 + std::f32::consts::FRAC_PI_2 / 2.5;
        let tip = Pos2::new(center.x + outer_r * a0.cos(), center.y + outer_r * a0.sin());
        let pl = Pos2::new(center.x + inner_r * al.cos(), center.y + inner_r * al.sin());
        let pr = Pos2::new(center.x + inner_r * ar.cos(), center.y + inner_r * ar.sin());
        p.add(egui::Shape::convex_polygon(vec![center, pl, tip, pr], fill, Stroke::NONE));
        p.line_segment([pl, tip], stroke);
        p.line_segment([tip, pr], stroke);
    }
}

/// Authentic PowerPoint color-coded Star Animation tile (Green=Entrance, Amber=Emphasis, Red=Exit, Gray=None).
fn r_anim_card(ui: &mut Ui, pal: &Palette, kind: AnimationKind, label: &str, active: bool) -> bool {
    let w = (label.len() as f32 * 5.6 + 18.0).max(52.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 54.0), Sense::click());
    let (star_col, soft_bg) = match kind {
        AnimationKind::None => (Color32::from_rgb(0x94, 0xA3, 0xB8), Color32::from_rgba_unmultiplied(148, 163, 184, 24)),
        AnimationKind::FadeIn | AnimationKind::FlyIn | AnimationKind::ZoomIn | AnimationKind::WipeIn => {
            (Color32::from_rgb(0x16, 0xA3, 0x4A), Color32::from_rgba_unmultiplied(22, 163, 74, 26))
        }
        AnimationKind::Pulse | AnimationKind::Spin | AnimationKind::Bounce => {
            (Color32::from_rgb(0xD9, 0x77, 0x06), Color32::from_rgba_unmultiplied(217, 119, 6, 26))
        }
        AnimationKind::FadeOut => (Color32::from_rgb(0xDC, 0x26, 0x26), Color32::from_rgba_unmultiplied(220, 38, 38, 24)),
    };
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(4), soft_bg);
        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.5, star_col), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), pal.card_hover);
    }
    let sc = Pos2::new(rect.center().x, rect.min.y + 20.0);
    let p = ui.painter();
    match kind {
        AnimationKind::None => {
            draw_star_poly(p, sc, 10.0, 4.4, Color32::TRANSPARENT, Stroke::new(1.1, star_col));
            p.line_segment([sc + Vec2::new(-8.0, 8.0), sc + Vec2::new(8.0, -8.0)], Stroke::new(1.2, Color32::from_rgb(0x64, 0x74, 0x8B)));
        }
        AnimationKind::FadeIn | AnimationKind::FadeOut => {
            draw_star_poly(p, sc, 10.5, 4.6, Color32::from_rgba_unmultiplied(star_col.r(), star_col.g(), star_col.b(), if kind == AnimationKind::FadeIn { 190 } else { 90 }), Stroke::new(1.1, star_col));
        }
        AnimationKind::FlyIn => {
            for dy in [-5.0, 0.0, 5.0] {
                p.line_segment([Pos2::new(sc.x - 14.0, sc.y + dy), Pos2::new(sc.x - 5.0, sc.y + dy)], Stroke::new(1.2, star_col));
            }
            draw_star_poly(p, sc + Vec2::new(3.0, 0.0), 9.5, 4.2, star_col, Stroke::new(0.8, star_col));
        }
        AnimationKind::ZoomIn => {
            let zr = Rect::from_center_size(sc, Vec2::splat(22.0));
            p.rect_stroke(zr, CornerRadius::same(2), Stroke::new(0.9, star_col), StrokeKind::Inside);
            draw_star_poly(p, sc, 8.5, 3.8, star_col, Stroke::new(0.8, star_col));
        }
        AnimationKind::WipeIn => {
            p.rect_filled(Rect::from_min_max(Pos2::new(sc.x - 11.0, sc.y - 10.0), Pos2::new(sc.x, sc.y + 10.0)), CornerRadius::ZERO, Color32::from_rgba_unmultiplied(star_col.r(), star_col.g(), star_col.b(), 60));
            draw_star_poly(p, sc, 9.5, 4.2, star_col, Stroke::new(0.9, star_col));
        }
        AnimationKind::Pulse => {
            p.circle_stroke(sc, 12.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(star_col.r(), star_col.g(), star_col.b(), 130)));
            draw_star_poly(p, sc, 8.5, 3.8, star_col, Stroke::new(0.8, star_col));
        }
        AnimationKind::Spin => {
            p.circle_stroke(sc, 11.5, Stroke::new(1.2, star_col));
            p.line_segment([sc + Vec2::new(8.0, -8.0), sc + Vec2::new(12.0, -2.0)], Stroke::new(1.3, star_col));
            draw_star_poly(p, sc, 7.8, 3.4, star_col, Stroke::new(0.8, star_col));
        }
        AnimationKind::Bounce => {
            p.line_segment([sc + Vec2::new(-12.0, 9.0), sc + Vec2::new(12.0, 9.0)], Stroke::new(1.1, star_col));
            draw_star_poly(p, sc + Vec2::new(0.0, -2.0), 8.5, 3.8, star_col, Stroke::new(0.8, star_col));
        }
    }
    p.text(Pos2::new(rect.center().x, rect.max.y - 10.0), Align2::CENTER_CENTER, label, FontId::proportional(9.8), if active { star_col } else { pal.ink });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(label).clicked()
}

/// Crisp PowerPoint Transition mini-card with vector graphic indicator.
fn r_transition_card(ui: &mut Ui, pal: &Palette, kind: TransitionKind, label: &str, active: bool) -> bool {
    let w = (label.len() as f32 * 5.8 + 20.0).max(54.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 54.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(4), PPT_CORAL_SOFT);
        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.5, PPT_CORAL), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), pal.card_hover);
    }
    let card = Rect::from_center_size(Pos2::new(rect.center().x, rect.min.y + 19.0), Vec2::new(34.0, 22.0));
    let p = ui.painter();
    p.rect_filled(card, CornerRadius::same(2), if pal.is_dark { pal.card_alt } else { Color32::WHITE });
    p.rect_stroke(card, CornerRadius::same(2), Stroke::new(0.9, if active { PPT_CORAL } else { pal.divider }), StrokeKind::Inside);
    let c = if active { PPT_CORAL } else { Color32::from_rgb(0x64, 0x74, 0x8B) };
    match kind {
        TransitionKind::None => {
            p.line_segment([card.min + Vec2::new(6.0, 5.0), card.max - Vec2::new(6.0, 5.0)], Stroke::new(1.0, c));
        }
        TransitionKind::Cut => {
            p.rect_filled(Rect::from_min_max(card.min + Vec2::new(2.0, 2.0), Pos2::new(card.center().x, card.max.y - 2.0)), CornerRadius::ZERO, c);
        }
        TransitionKind::Fade => {
            p.rect_filled(card.shrink(3.0), CornerRadius::same(1), Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 120));
        }
        TransitionKind::Push => {
            let my = card.center().y;
            p.line_segment([Pos2::new(card.min.x + 7.0, my), Pos2::new(card.max.x - 7.0, my)], Stroke::new(1.6, c));
            p.line_segment([Pos2::new(card.max.x - 12.0, my - 4.0), Pos2::new(card.max.x - 7.0, my)], Stroke::new(1.6, c));
            p.line_segment([Pos2::new(card.max.x - 12.0, my + 4.0), Pos2::new(card.max.x - 7.0, my)], Stroke::new(1.6, c));
        }
        TransitionKind::Wipe => {
            p.rect_filled(Rect::from_min_max(card.min + Vec2::new(2.0, 2.0), Pos2::new(card.center().x + 4.0, card.max.y - 2.0)), CornerRadius::ZERO, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 80));
            p.line_segment([Pos2::new(card.center().x + 4.0, card.min.y + 2.0), Pos2::new(card.center().x + 4.0, card.max.y - 2.0)], Stroke::new(1.6, c));
        }
        TransitionKind::Split => {
            p.line_segment([Pos2::new(card.center().x, card.min.y + 3.0), Pos2::new(card.center().x, card.max.y - 3.0)], Stroke::new(1.5, c));
            p.line_segment([Pos2::new(card.center().x - 3.0, card.center().y), Pos2::new(card.min.x + 6.0, card.center().y)], Stroke::new(1.2, c));
            p.line_segment([Pos2::new(card.center().x + 3.0, card.center().y), Pos2::new(card.max.x - 6.0, card.center().y)], Stroke::new(1.2, c));
        }
        TransitionKind::Reveal => {
            p.circle_filled(card.center(), 6.5, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 110));
        }
        TransitionKind::Morph => {
            p.circle_filled(Pos2::new(card.min.x + 10.0, card.center().y), 4.0, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 110));
            p.rect_filled(Rect::from_center_size(Pos2::new(card.max.x - 10.0, card.center().y), Vec2::splat(9.0)), CornerRadius::same(2), c);
        }
    }
    p.text(Pos2::new(rect.center().x, rect.max.y - 10.0), Align2::CENTER_CENTER, label, FontId::proportional(9.8), if active { PPT_CORAL } else { pal.ink });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(label).clicked()
}

fn r_check(ui: &mut Ui, pal: &Palette, checked: &mut bool, label: &str) -> bool {
    let w = 22.0 + label.len() as f32 * 6.2;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(3), pal.card_hover);
    }
    let box_r = Rect::from_center_size(Pos2::new(rect.min.x + 9.0, rect.center().y), Vec2::splat(13.0));
    ui.painter().rect_filled(box_r, CornerRadius::same(2), if *checked { PPT_CORAL } else if pal.is_dark { pal.card_alt } else { Color32::WHITE });
    ui.painter().rect_stroke(
        box_r,
        CornerRadius::same(2),
        Stroke::new(1.0, if *checked { PPT_CORAL } else if pal.is_dark { pal.border } else { Color32::from_rgb(0x64, 0x74, 0x8B) }),
        StrokeKind::Inside,
    );
    if *checked {
        let c = box_r.center();
        let st = Stroke::new(1.8, Color32::WHITE);
        ui.painter().line_segment([c + Vec2::new(-3.5, 0.2), c + Vec2::new(-1.0, 2.8)], st);
        ui.painter().line_segment([c + Vec2::new(-1.0, 2.8), c + Vec2::new(3.8, -2.8)], st);
    }
    ui.painter().text(Pos2::new(rect.min.x + 20.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(10.8), pal.ink);
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        *checked = !*checked;
        true
    } else {
        false
    }
}

fn draw_kt_badge(ui: &Ui, rect: Rect, text: &str) {
    let badge = Rect::from_center_size(Pos2::new(rect.center().x, rect.max.y - 1.0), Vec2::new(16.0, 14.0));
    let p = ui.painter();
    p.rect_filled(badge, CornerRadius::same(2), Color32::from_rgb(0x18, 0x18, 0x1B));
    p.rect_stroke(badge, CornerRadius::same(2), Stroke::new(0.8, Color32::WHITE), StrokeKind::Outside);
    p.text(badge.center(), Align2::CENTER_CENTER, text, FontId::proportional(9.5), Color32::WHITE);
}

pub fn show_slides_ribbon(ui: &mut Ui, pal: &Palette, view: &mut SlidesRibbonView) -> Vec<SlidesAction> {
    let mut actions = Vec::new();
    let tab_bar_bg = if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF3, 0xF2, 0xF1) };
    let ribbon_bg = if pal.is_dark { pal.card } else { Color32::from_rgb(0xFA, 0xF9, 0xF8) };

    egui::Frame::NONE
        .fill(ribbon_bg)
        .stroke(Stroke::new(0.8, pal.border))
        .show(ui, |ui| {
            // Top PowerPoint tab strip (`File` pill in Coral `#C43E1C` + 9 tabs + Impress status dot).
            egui::Frame::NONE
                .fill(tab_bar_bg)
                .inner_margin(egui::Margin::symmetric(10, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let (file_r, file_resp) = ui.allocate_exact_size(Vec2::new(46.0, 22.0), Sense::click());
                        ui.painter().rect_filled(file_r, CornerRadius::same(3), if file_resp.hovered() { PPT_CORAL_DARK } else { PPT_CORAL });
                        ui.painter().text(file_r.center(), Align2::CENTER_CENTER, "File", FontId::proportional(11.2), Color32::WHITE);
                        if view.keytip_prefix.as_deref() == Some("") {
                            draw_kt_badge(ui, file_r, "F");
                        }
                        if file_resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Open presentation (.pptx / .ppsx / .potx / .pptm / .odp / .ppt / .bslides)  Ctrl+O").clicked() {
                            actions.push(SlidesAction::OpenDeck);
                        }
                        ui.add_space(4.0);

                        for (tab, label) in SlidesTab::ALL {
                            let active = view.active_tab == tab;
                            let tw = 18.0 + label.len() as f32 * 6.8;
                            let (tr, resp) = ui.allocate_exact_size(Vec2::new(tw, 24.0), Sense::click());
                            if active {
                                ui.painter().rect_filled(tr, CornerRadius::same(3), ribbon_bg);
                                ui.painter().line_segment(
                                    [Pos2::new(tr.min.x + 6.0, tr.max.y - 1.5), Pos2::new(tr.max.x - 6.0, tr.max.y - 1.5)],
                                    Stroke::new(2.2, PPT_CORAL),
                                );
                            } else if resp.hovered() {
                                ui.painter().rect_filled(tr, CornerRadius::same(3), pal.card_hover);
                            }
                            let fam = if active { egui::FontFamily::Name("bo-bold".into()) } else { egui::FontFamily::Proportional };
                            ui.painter().text(
                                Pos2::new(tr.center().x.round(), tr.center().y.round()),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::new(12.0, fam),
                                if active { PPT_CORAL } else { pal.ink },
                            );
                            if view.keytip_prefix.as_deref() == Some("") {
                                draw_kt_badge(ui, tr, tab.keytip());
                            }
                            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                view.active_tab = tab;
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(&view.lo_label).size(9.8).color(pal.ink_muted));
                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.2, if view.lo_available { PPT_CORAL } else { pal.accent });
                        });
                    });
                });

            if let Some(ref kp) = view.keytip_prefix {
                crate::slides_keytips::show_hint_bar(ui, pal, kp);
            }

            if !view.ribbon_collapsed {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        egui::ScrollArea::horizontal().id_salt("bo-slides-fluent-scroll").show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.set_min_height(78.0);
                                ui.spacing_mut().item_spacing.x = 2.0;
                                match view.active_tab {
                                    SlidesTab::Home => {
                                        fluent_group(ui, pal, "Clipboard", |ui| {
                                            if r_large(ui, pal, IconKind::Paste, PPT_CORAL, "Paste", "", false, "Paste (Ctrl+V)") {
                                                actions.push(SlidesAction::Paste);
                                            }
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::Cut, pal.ink, "Cut", false, "Cut (Ctrl+X)") { actions.push(SlidesAction::Cut); }
                                                if r_sm(ui, pal, IconKind::Copy, pal.ink, "Copy", false, "Copy (Ctrl+C)") { actions.push(SlidesAction::Copy); }
                                                if r_sm(ui, pal, IconKind::Painter, PPT_CORAL, "Format", view.format_painter_active, "Format Painter (Ctrl+Shift+C)") {
                                                    actions.push(SlidesAction::FormatPainter);
                                                }
                                            });
                                        });
                                        fluent_group(ui, pal, "Slides", |ui| {
                                            if r_large(ui, pal, IconKind::NewDoc, PPT_CORAL, "New", "Slide", false, "New Slide (Ctrl+M)") {
                                                actions.push(SlidesAction::NewSlide(SlideLayout::TitleAndContent));
                                            }
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 3.0;
                                                let layout_btn = ui.menu_button(
                                                    egui::RichText::new(format!("{}  ▾", view.cur_layout.label())).size(10.6),
                                                    |ui| {
                                                        for (lay, lbl) in SlideLayout::ALL {
                                                            if ui.selectable_label(view.cur_layout == lay, lbl).clicked() {
                                                                actions.push(SlidesAction::SetLayout(lay));
                                                                ui.close();
                                                            }
                                                        }
                                                    },
                                                );
                                                let _ = layout_btn;
                                                if r_sm(ui, pal, IconKind::Copy, pal.ink, "Duplicate", false, "Duplicate slide (Ctrl+D)") {
                                                    actions.push(SlidesAction::DuplicateSlide);
                                                }
                                                if r_sm(ui, pal, IconKind::Close, Color32::from_rgb(0xDC, 0x26, 0x26), "Delete", false, "Delete slide") {
                                                    actions.push(SlidesAction::DeleteSlide);
                                                }
                                            });
                                        });
                                        fluent_group(ui, pal, "Font", |ui| {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 4.0;
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.0;
                                                    if r_toggle_chip(ui, pal, "B", view.cur_bold, true, "Bold (Ctrl+B)") { actions.push(SlidesAction::ToggleBold); }
                                                    if r_toggle_chip(ui, pal, "I", view.cur_italic, false, "Italic (Ctrl+I)") { actions.push(SlidesAction::ToggleItalic); }
                                                    if r_toggle_chip(ui, pal, "U", view.cur_underline, false, "Underline (Ctrl+U)") { actions.push(SlidesAction::ToggleUnderline); }
                                                    if r_toggle_chip(ui, pal, "S", view.cur_strike, false, "Strikethrough") { actions.push(SlidesAction::ToggleStrike); }
                                                    if r_toggle_chip(ui, pal, "x²", view.cur_superscript, false, "Superscript (Ctrl+Shift+=)") { actions.push(SlidesAction::ToggleSuperscript); }
                                                    if r_toggle_chip(ui, pal, "x₂", view.cur_subscript, false, "Subscript (Ctrl+=)") { actions.push(SlidesAction::ToggleSubscript); }
                                                });
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.0;
                                                    let (sz_r, _) = ui.allocate_exact_size(Vec2::new(38.0, 22.0), Sense::hover());
                                                    ui.painter().rect_filled(sz_r, CornerRadius::same(3), if pal.is_dark { pal.card_alt } else { Color32::WHITE });
                                                    ui.painter().rect_stroke(sz_r, CornerRadius::same(3), Stroke::new(0.6, pal.divider), StrokeKind::Inside);
                                                    ui.painter().text(sz_r.center(), Align2::CENTER_CENTER, format!("{:.0} pt", view.cur_font_size), FontId::proportional(10.0), pal.ink);
                                                    if r_icon_sq(ui, pal, IconKind::GrowFont, false, "Increase Font Size (Ctrl+Shift+.)") { actions.push(SlidesAction::GrowFont); }
                                                    if r_icon_sq(ui, pal, IconKind::ShrinkFont, false, "Decrease Font Size (Ctrl+Shift+,)") { actions.push(SlidesAction::ShrinkFont); }
                                                    if r_icon_sq(ui, pal, IconKind::ClearFormat, false, "Clear All Formatting (Ctrl+Space)") { actions.push(SlidesAction::ClearFormatting); }
                                                });
                                            });
                                        });
                                        fluent_group(ui, pal, "Paragraph", |ui| {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 4.0;
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.0;
                                                    if r_icon_sq(ui, pal, IconKind::AlignLeft, view.cur_align == TextAlign::Left, "Align Left (Ctrl+L)") { actions.push(SlidesAction::SetAlign(TextAlign::Left)); }
                                                    if r_icon_sq(ui, pal, IconKind::AlignCenter, view.cur_align == TextAlign::Center, "Center (Ctrl+E)") { actions.push(SlidesAction::SetAlign(TextAlign::Center)); }
                                                    if r_icon_sq(ui, pal, IconKind::AlignRight, view.cur_align == TextAlign::Right, "Align Right (Ctrl+R)") { actions.push(SlidesAction::SetAlign(TextAlign::Right)); }
                                                    if r_icon_sq(ui, pal, IconKind::AlignJustify, view.cur_align == TextAlign::Justify, "Justify (Ctrl+J)") { actions.push(SlidesAction::SetAlign(TextAlign::Justify)); }
                                                });
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.0;
                                                    if r_icon_sq(ui, pal, IconKind::Outdent, false, "Decrease List Level (Shift+Tab)") { actions.push(SlidesAction::OutdentList); }
                                                    if r_icon_sq(ui, pal, IconKind::Indent, false, "Increase List Level (Tab)") { actions.push(SlidesAction::IndentList); }
                                                    if r_icon_sq(ui, pal, IconKind::Bullets, view.cur_bullets, "Toggle Bullets") { actions.push(SlidesAction::ToggleBullets); }
                                                });
                                            });
                                        });
                                        fluent_group(ui, pal, "Arrange", |ui| {
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::BringFront, pal.ink, "Bring Front", false, "Bring to Front (Ctrl+Shift+])") { actions.push(SlidesAction::BringToFront); }
                                                if r_sm(ui, pal, IconKind::SendBack, pal.ink, "Send Back", false, "Send to Back (Ctrl+Shift+[)") { actions.push(SlidesAction::SendToBack); }
                                                if r_sm(ui, pal, IconKind::Palette, PPT_CORAL, "Format Pane", false, "Toggle Format Shape pane") { actions.push(SlidesAction::ToggleFormatPane); }
                                            });
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::GroupIcon, pal.ink, "Group", false, "Group (Ctrl+Alt+G)") { actions.push(SlidesAction::Group); }
                                                if r_sm(ui, pal, IconKind::UngroupIcon, pal.ink, "Ungroup", false, "Ungroup (Ctrl+Alt+Shift+G)") { actions.push(SlidesAction::Ungroup); }
                                                if r_sm(ui, pal, IconKind::Rotate90, pal.ink, "Forward", false, "Bring Forward (Ctrl+])") { actions.push(SlidesAction::BringForward); }
                                            });
                                        });
                                        fluent_group(ui, pal, "Editing", |ui| {
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::Undo, pal.ink, "Undo", false, "Undo (Ctrl+Z)") { actions.push(SlidesAction::Undo); }
                                                if r_sm(ui, pal, IconKind::Redo, pal.ink, "Redo", false, "Redo (Ctrl+Y)") { actions.push(SlidesAction::Redo); }
                                                if r_sm(ui, pal, IconKind::Keyboard, PPT_CORAL, "Shortcuts (F1)", false, "DeckCraft + PowerPoint Shortcuts (F1)") {
                                                    actions.push(SlidesAction::OpenShortcuts);
                                                }
                                            });
                                        });
                                    }
                                    SlidesTab::Insert => {
                                        fluent_group(ui, pal, "Text & Data", |ui| {
                                            if r_large(ui, pal, IconKind::TextBox, PPT_CORAL, "Text", "Box", false, "Insert Text Box (Alt+N, X)") {
                                                actions.push(SlidesAction::InsertShape(ShapeKind::TextBox));
                                            }
                                            if r_large(ui, pal, IconKind::Table, PPT_CORAL, "Table", "", false, "Insert 3×3 Table (Alt+N, T)") {
                                                actions.push(SlidesAction::InsertShape(ShapeKind::Table));
                                            }
                                            if r_large(ui, pal, IconKind::Chart, PPT_CORAL, "Chart", "", false, "Insert Column Chart (Alt+N, C)") {
                                                actions.push(SlidesAction::InsertShape(ShapeKind::Chart));
                                            }
                                            if r_large(ui, pal, IconKind::SmartArt, PPT_CORAL, "SmartArt", "", false, "Insert SmartArt Graphic (8 MS Office layouts)") {
                                                actions.push(SlidesAction::OpenSmartArtStudio);
                                            }
                                            if r_large(ui, pal, IconKind::Picture, PPT_CORAL, "Picture", "", false, "Insert PNG Picture from disk") {
                                                actions.push(SlidesAction::InsertPictureFile);
                                            }
                                        });
                                        fluent_group(ui, pal, "Shapes Gallery", |ui| {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                                                ui.horizontal(|ui| {
                                                    for k in [ShapeKind::Rect, ShapeKind::RoundedRect, ShapeKind::Ellipse, ShapeKind::Triangle, ShapeKind::Diamond] {
                                                        if r_mini_shape(ui, pal, k) { actions.push(SlidesAction::InsertShape(k)); }
                                                    }
                                                });
                                                ui.horizontal(|ui| {
                                                    for k in [ShapeKind::RightArrow, ShapeKind::LeftArrow, ShapeKind::Callout, ShapeKind::Star, ShapeKind::Line] {
                                                        if r_mini_shape(ui, pal, k) { actions.push(SlidesAction::InsertShape(k)); }
                                                    }
                                                });
                                            });
                                        });
                                        fluent_group(ui, pal, "Links & Text", |ui| {
                                            if r_large(ui, pal, IconKind::HeaderFooter, PPT_CORAL, "Header &", "Footer", false, "Header and Footer (Slide & Notes/Handouts)") {
                                                actions.push(SlidesAction::OpenHeaderFooter);
                                            }
                                            if r_large(ui, pal, IconKind::Link, PPT_CORAL, "Action", "", false, "Action Settings / Hyperlink on click") {
                                                actions.push(SlidesAction::OpenActionSettings);
                                            }
                                        });
                                        fluent_group(ui, pal, "Comments", |ui| {
                                            if r_large(ui, pal, IconKind::Comment, PPT_CORAL, "Comment", "", false, "Add Comment (Ctrl+Alt+M)") {
                                                actions.push(SlidesAction::AddComment);
                                            }
                                        });
                                    }
                                    SlidesTab::Design => {
                                        fluent_group(ui, pal, "Themes", |ui| {
                                            for (i, preset) in THEME_PRESETS.iter().enumerate() {
                                                let bg = parse_hex_color(preset.bg_hex, Color32::WHITE);
                                                let ac = parse_hex_color(preset.accent_hex, PPT_CORAL);
                                                let is_active = view.cur_theme == preset.name;
                                                let (tr, resp) = ui.allocate_exact_size(Vec2::new(78.0, 50.0), Sense::click());
                                                ui.painter().rect_filled(tr, CornerRadius::same(4), bg);
                                                ui.painter().rect_filled(Rect::from_min_size(tr.min, Vec2::new(tr.width(), 6.0)), CornerRadius::same(2), ac);
                                                // Mini slide skeleton lines inside theme card
                                                let sk = if bg.r() < 40 { Color32::from_white_alpha(65) } else { Color32::from_black_alpha(45) };
                                                ui.painter().rect_filled(Rect::from_min_size(tr.min + Vec2::new(8.0, 14.0), Vec2::new(40.0, 3.5)), CornerRadius::same(1), ac);
                                                ui.painter().rect_filled(Rect::from_min_size(tr.min + Vec2::new(8.0, 21.0), Vec2::new(56.0, 2.0)), CornerRadius::same(1), sk);
                                                ui.painter().rect_stroke(
                                                    tr,
                                                    CornerRadius::same(4),
                                                    Stroke::new(
                                                        if is_active { 2.2 } else if resp.hovered() { 1.6 } else { 0.8 },
                                                        if is_active || resp.hovered() { PPT_CORAL } else { pal.border },
                                                    ),
                                                    StrokeKind::Inside,
                                                );
                                                let tx_col = if bg.r() < 40 { Color32::WHITE } else { Color32::from_rgb(0x1E, 0x29, 0x3B) };
                                                let short = preset.name.split_whitespace().next().unwrap_or(preset.name);
                                                ui.painter().text(Pos2::new(tr.min.x + 8.0, tr.max.y - 10.0), Align2::LEFT_CENTER, short, FontId::proportional(9.4), tx_col);
                                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(preset.name).clicked() {
                                                    actions.push(SlidesAction::ApplyTheme(i));
                                                }
                                            }
                                        });
                                        fluent_group(ui, pal, "Page Setup", |ui| {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 3.0;
                                                if r_toggle_chip(ui, pal, "16:9 Widescreen", view.cur_size == SlideSize::Widescreen16x9, view.cur_size == SlideSize::Widescreen16x9, "Widescreen 16:9") {
                                                    actions.push(SlidesAction::SetSlideSize(SlideSize::Widescreen16x9));
                                                }
                                                if r_toggle_chip(ui, pal, "4:3 Standard", view.cur_size == SlideSize::Standard4x3, view.cur_size == SlideSize::Standard4x3, "Standard 4:3") {
                                                    actions.push(SlidesAction::SetSlideSize(SlideSize::Standard4x3));
                                                }
                                                if r_sm(ui, pal, IconKind::Orientation, PPT_CORAL, "Page Setup…", false, "Open Page Setup / Slide Size dialog") {
                                                    actions.push(SlidesAction::OpenPageSetup);
                                                }
                                            });
                                        });
                                        fluent_group(ui, pal, "Background", |ui| {
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::Palette, PPT_CORAL, "Format Background", false, "Solid fill, gradient presets & live preview") {
                                                    actions.push(SlidesAction::OpenFormatBackground);
                                                }
                                                if r_sm(ui, pal, IconKind::Layers, PPT_CORAL, "Slide Master", false, "Edit Slide Master background, accent & footer") {
                                                    actions.push(SlidesAction::OpenMasterEditor);
                                                }
                                                ui.menu_button("Templates ▾", |ui| {
                                                    for t in bharat_slides::DECK_TEMPLATES {
                                                        if ui.button(t.title).on_hover_text(t.description).clicked() {
                                                            actions.push(SlidesAction::ApplyDeckTemplate(t.id));
                                                            ui.close();
                                                        }
                                                    }
                                                });
                                            });
                                        });
                                    }
                                    SlidesTab::Transitions => {
                                        fluent_group(ui, pal, "Transition to This Slide", |ui| {
                                            for (tr, lbl) in TransitionKind::ALL {
                                                if r_transition_card(ui, pal, tr, lbl, view.cur_transition == tr) {
                                                    actions.push(SlidesAction::SetTransition(tr));
                                                }
                                            }
                                        });
                                        fluent_group(ui, pal, "Timing", |ui| {
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::Bolt, PPT_CORAL, "Preview (Alt+P)", false, "Preview Transition (Alt+P)") {
                                                    actions.push(SlidesAction::PreviewAnimation);
                                                }
                                                if r_sm(ui, pal, IconKind::Check, PPT_CORAL, "Apply to All", false, "Apply transition to all slides") {
                                                    actions.push(SlidesAction::ApplyTransitionAll);
                                                }
                                            });
                                        });
                                    }
                                    SlidesTab::Animations => {
                                        fluent_group(ui, pal, "Animation (Entrance · Emphasis · Exit)", |ui| {
                                            for (ak, lbl) in AnimationKind::ALL {
                                                if r_anim_card(ui, pal, ak, lbl, view.cur_animation == ak) {
                                                    actions.push(SlidesAction::SetAnimation(ak));
                                                }
                                            }
                                        });
                                        fluent_group(ui, pal, "Preview & Painter", |ui| {
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    if r_sm(ui, pal, IconKind::Bolt, PPT_CORAL, "Play Preview", false, "Preview animation (Alt+P)") {
                                                        actions.push(SlidesAction::PreviewAnimation);
                                                    }
                                                    if r_sm(ui, pal, IconKind::Painter, PPT_CORAL, "Anim Painter", false, "Apply Animation Painter (Alt+Shift+V)") {
                                                        actions.push(SlidesAction::ApplyAnimPainter);
                                                    }
                                                    if r_sm(ui, pal, IconKind::Columns, PPT_CORAL, "Anim Pane", false, "Open Animation Pane timeline") {
                                                        actions.push(SlidesAction::ToggleAnimPane);
                                                    }
                                                });
                                                ui.vertical(|ui| {
                                                    if r_sm(ui, pal, IconKind::Settings, PPT_CORAL, "Effect Options…", false, "Open Effect Options & Transition Timing dialog") {
                                                        actions.push(SlidesAction::OpenEffectOptions);
                                                    }
                                                    ui.menu_button("Start ▾", |ui| {
                                                        for (tr, lbl) in [
                                                            (bharat_slides::AnimTrigger::OnClick, "On Click"),
                                                            (bharat_slides::AnimTrigger::WithPrevious, "With Previous"),
                                                            (bharat_slides::AnimTrigger::AfterPrevious, "After Previous"),
                                                        ] {
                                                            if ui.button(lbl).clicked() {
                                                                actions.push(SlidesAction::SetAnimTrigger(tr));
                                                                ui.close();
                                                            }
                                                        }
                                                    });
                                                });
                                            });
                                        });
                                    }
                                    SlidesTab::SlideShow => {
                                        fluent_group(ui, pal, "Start Slide Show", |ui| {
                                            if r_large(ui, pal, IconKind::Bolt, PPT_CORAL, "From", "Beginning", false, "Play from Start (F5 / Ctrl+Shift+Enter)") {
                                                actions.push(SlidesAction::StartFromBeginning);
                                            }
                                            if r_large(ui, pal, IconKind::NewDoc, PPT_CORAL, "Current", "Slide", false, "Play from Current Slide (Shift+F5 / Ctrl+Enter)") {
                                                actions.push(SlidesAction::StartFromCurrent);
                                            }
                                            if r_large(ui, pal, IconKind::Comment, PPT_CORAL, "Presenter", "View", false, "Start Slide Show in Presenter View with next slide, notes & timer") {
                                                actions.push(SlidesAction::StartPresenterView);
                                            }
                                            if r_large(ui, pal, IconKind::Bolt, PPT_CORAL, "Rehearse", "Timings", view.rehearse_active, "Rehearse Slide Show and record elapsed time per slide") {
                                                actions.push(SlidesAction::RehearseTimings);
                                            }
                                            if r_large(ui, pal, IconKind::Open, PPT_CORAL, "HTML5", "Bundle", false, "Export standalone HTML5 slideshow viewer (replaces Package for CD)") {
                                                actions.push(SlidesAction::ExportHtml5Bundle);
                                            }
                                            if r_large(ui, pal, IconKind::Print, PPT_CORAL, "Handout", "SVG", false, "Export multi-slide handout grid as pure-Rust SVG (no LibreOffice needed)") {
                                                actions.push(SlidesAction::ExportHandoutSvg);
                                            }
                                        });
                                        fluent_group(ui, pal, "Set Up", |ui| {
                                            if r_large(ui, pal, IconKind::Settings, PPT_CORAL, "Set Up", "Show", false, "Set Up Slide Show (type, loop, range, timings & pen color)") {
                                                actions.push(SlidesAction::OpenSetUpShow);
                                            }
                                            ui.vertical(|ui| {
                                                if r_check(ui, pal, &mut view.cur_hidden, "Hide Slide") {
                                                    actions.push(SlidesAction::ToggleHideSlide);
                                                }
                                                if view.total_rehearse_ms > 0 {
                                                    let tot_s = (view.total_rehearse_ms / 1000) as u64;
                                                    let badge = format!("Total Timing: {:02}:{:02}", tot_s / 60, tot_s % 60);
                                                    ui.label(egui::RichText::new(badge).size(10.4).strong().color(PPT_CORAL));
                                                }
                                                ui.label(egui::RichText::new("In show: I=Ink, C=Clear, L=Laser, B=Black, W=White, P=Presenter, Esc=Exit").size(10.0).color(pal.ink_muted));
                                            });
                                        });
                                    }
                                    SlidesTab::Review => {
                                        fluent_group(ui, pal, "Proofing", |ui| {
                                            if r_large(ui, pal, IconKind::Check, PPT_CORAL, "Spelling", "", false, "Check Spelling (F7)") {
                                                actions.push(SlidesAction::SpellCheck);
                                            }
                                        });
                                        fluent_group(ui, pal, "Comments", |ui| {
                                            if r_large(ui, pal, IconKind::Comment, PPT_CORAL, "New", "Comment", false, "New Comment (Ctrl+Alt+M)") {
                                                actions.push(SlidesAction::AddComment);
                                            }
                                            ui.vertical(|ui| {
                                                if r_check(ui, pal, &mut view.show_comments_pane, "Show Comments") {
                                                    actions.push(SlidesAction::ToggleCommentsPane);
                                                }
                                            });
                                        });
                                    }
                                    SlidesTab::View => {
                                        fluent_group(ui, pal, "Views", |ui| {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 4.0;
                                                if r_toggle_chip(ui, pal, "Normal", !view.sorter_view, !view.sorter_view, "Normal editing view") && view.sorter_view {
                                                    actions.push(SlidesAction::ToggleSorter);
                                                }
                                                if r_toggle_chip(ui, pal, "Slide Sorter", view.sorter_view, view.sorter_view, "Slide Sorter grid") && !view.sorter_view {
                                                    actions.push(SlidesAction::ToggleSorter);
                                                }
                                            });
                                        });
                                        fluent_group(ui, pal, "Show", |ui| {
                                            ui.vertical(|ui| {
                                                if r_check(ui, pal, &mut view.show_gridlines, "Gridlines") { actions.push(SlidesAction::ToggleGridlines); }
                                                if r_check(ui, pal, &mut view.show_ruler, "Ruler") { actions.push(SlidesAction::ToggleRuler); }
                                                if r_check(ui, pal, &mut view.show_notes, "Speaker Notes") { actions.push(SlidesAction::ToggleNotes); }
                                            });
                                        });
                                        fluent_group(ui, pal, "Zoom", |ui| {
                                            for z in [75u32, 100, 125] {
                                                let active = view.zoom_pct == z;
                                                if r_toggle_chip(ui, pal, &format!("{z}%"), active, active, "Set Zoom") {
                                                    actions.push(SlidesAction::SetZoom(z));
                                                }
                                            }
                                        });
                                    }
                                    SlidesTab::Impress => {
                                        fluent_group(ui, pal, "LibreOffice Impress Backend", |ui| {
                                            if r_large(ui, pal, IconKind::NewDoc, PPT_CORAL, "New", "Deck", false, "New Blank Presentation (Ctrl+N)") { actions.push(SlidesAction::NewDeck); }
                                            if r_large(ui, pal, IconKind::Open, PPT_CORAL, "Open", "PPTX/ODP", false, "Open .pptx / .odp / .ppt via LibreOffice Impress (Ctrl+O)") { actions.push(SlidesAction::OpenDeck); }
                                            if r_large(ui, pal, IconKind::Save, PPT_CORAL, "Save", ".PPTX", false, "Save OOXML .pptx (Ctrl+S)") { actions.push(SlidesAction::SavePptx); }
                                            if r_large(ui, pal, IconKind::Save, PPT_CORAL, "Export", ".ODP", false, "Convert via LibreOffice Impress to .odp") { actions.push(SlidesAction::SaveAsOdp); }
                                            if r_large(ui, pal, IconKind::Print, PPT_CORAL, "Export", "PDF", false, "Export PDF via LibreOffice Impress") { actions.push(SlidesAction::ExportPdf); }
                                        });
                                        fluent_group(ui, pal, "Slide Order", |ui| {
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::BringFront, pal.ink, "Move Slide Up", false, "Move slide earlier") { actions.push(SlidesAction::MoveSlideUp); }
                                                if r_sm(ui, pal, IconKind::SendBack, pal.ink, "Move Slide Down", false, "Move slide later") { actions.push(SlidesAction::MoveSlideDown); }
                                            });
                                        });
                                        fluent_group(ui, pal, "Shortcuts", |ui| {
                                            if r_large(ui, pal, IconKind::Keyboard, PPT_CORAL, "DeckCraft", "Keys (F1)", false, "Open DeckCraft + PowerPoint Shortcuts (F1)") {
                                                actions.push(SlidesAction::OpenShortcuts);
                                            }
                                        });
                                    }
                                }
                            });
                        });
                    });
            }
        });

    actions
}

pub fn parse_hex_color(hex: &str, fallback: Color32) -> Color32 {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return fallback;
    }
    let Ok(r) = u8::from_str_radix(&h[0..2], 16) else { return fallback };
    let Ok(g) = u8::from_str_radix(&h[2..4], 16) else { return fallback };
    let Ok(b) = u8::from_str_radix(&h[4..6], 16) else { return fallback };
    Color32::from_rgb(r, g, b)
}
