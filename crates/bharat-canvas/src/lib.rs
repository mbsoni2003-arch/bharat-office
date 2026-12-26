//! **bharat-canvas** — interactive multi-page document desk for **Bharat Office**.
//!
//! Renders cached page textures with drop shadows, margin guides, live blinking caret,
//! multi-line selection highlight overlays, click-to-place cursor, drag-to-select,
//! optional horizontal ruler, and `Ctrl+Wheel` smooth zoom.

use bharat_design::{Palette, paint_card};
use bharat_icons::{IconKind, draw_icon};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2};
use wordcraft_doc::{Document, Pos, StoryRef};
use wordcraft_layout::DocLayout;

/// Minimum and maximum supported document zoom percentages.
pub const MIN_ZOOM: u32 = 50;
pub const MAX_ZOOM: u32 = 250;

/// Cached proofing issue (spelling or grammar) for right-click suggestions.
#[derive(Clone, Debug)]
pub struct ProofSquiggle {
    pub start: Pos,
    pub end: Pos,
    pub word: String,
    pub is_grammar: bool,
    pub message: String,
    pub suggestions: Vec<String>,
}

/// Bounds of a currently selected picture, shape, text box, or chart for direct manipulation.
#[derive(Clone, Copy, Debug)]
pub struct SelectedObjectFrame {
    pub page_idx: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug)]
struct ObjDragState {
    page_idx: usize,
    /// `0..=7`: NW, N, NE, E, SE, S, SW, W resize handles; `8`: move entire object.
    handle: u8,
    start_ptr: Pos2,
    orig_doc: Rect,
}

/// Axis of a draggable table border or corner resize handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableEdgeKind {
    Column,
    Row,
    Corner,
}

/// Interactive table border hit zone (in document points) for visual drag resizing.
#[derive(Clone, Copy, Debug)]
pub struct TableBorderZone {
    pub page_idx: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub kind: TableEdgeKind,
}

#[derive(Clone, Copy, Debug)]
struct TableDragState {
    page_idx: usize,
    kind: TableEdgeKind,
    start_doc: Pos2,
}

/// User interaction events emitted by the canvas each frame.
#[derive(Clone, Debug)]
pub enum CanvasEvent {
    SetCaret(Pos),
    ExtendSelection(Pos),
    DoubleClickWord(Pos),
    TripleClickParagraph(Pos),
    SelectObject { story: StoryRef, path: wordcraft_doc::Path, off: usize, page_idx: usize },
    MoveOrResizeObject { page_idx: usize, x: f32, y: f32, width: f32, height: f32 },
    ResizeTableBorder { page_idx: usize, from_x: f32, from_y: f32, to_x: f32, to_y: f32, shift: bool, ctrl: bool },
    ReplaceProofIssue { start: Pos, end: Pos, replacement: String },
    IgnoreProofWord(String),
    AddProofWord(String),
    CheckSpelling,
    VisibleRangeChanged { start: usize, end: usize },
    ZoomTo(u32),
    FocusCanvas,
    RunCommand(&'static str),
    ApplyStyle(&'static str),
    OpenFindDialog,
    OpenFontDialog,
    OpenParagraphDialog,
    OpenCommentPane,
    AskGemini,
    CopyAsMarkdown,
}

/// Draw the page-aligned horizontal ruler above the multi-page desk (centered over A4 page width).
pub fn show_ruler(ui: &mut Ui, pal: &Palette, zoom_pct: u32) {
    let avail = ui.available_rect_before_wrap();
    let scale = (zoom_pct as f32 / 100.0).clamp(0.4, 2.5);
    // Align ruler directly above the centered A4 page (8.27in × 72px = ~595px @ 100%).
    let page_w = (595.0 * scale).min((avail.width() - 24.0).max(200.0));
    let left_x = avail.center().x - page_w * 0.5;
    let r_rect = Rect::from_min_max(Pos2::new(left_x, avail.min.y), Pos2::new(left_x + page_w, avail.min.y + 20.0));
    ui.allocate_space(Vec2::new(avail.width(), 24.0));
    ui.painter().rect_filled(r_rect, CornerRadius::same(6), pal.card);
    ui.painter().rect_stroke(r_rect, CornerRadius::same(6), Stroke::new(1.0, pal.divider), StrokeKind::Inside);

    // Subtle margin tint bands on both ends (representing 1-inch margins visually).
    let px_per_inch = (72.0 * scale).max(28.0);
    let margin_px = px_per_inch.min(r_rect.width() * 0.22);
    let left_m = Rect::from_min_max(r_rect.min + Vec2::new(1.0, 1.0), Pos2::new(r_rect.min.x + margin_px, r_rect.max.y - 1.0));
    let right_m = Rect::from_min_max(Pos2::new(r_rect.max.x - margin_px, r_rect.min.y + 1.0), r_rect.max - Vec2::new(1.0, 1.0));
    ui.painter().rect_filled(left_m, CornerRadius::same(5), pal.card_alt);
    ui.painter().rect_filled(right_m, CornerRadius::same(5), pal.card_alt);

    let mut inch = 0usize;
    let start_x = r_rect.min.x + margin_px;
    while start_x + inch as f32 * px_per_inch <= r_rect.max.x - margin_px + 2.0 {
        let x = start_x + inch as f32 * px_per_inch;
        ui.painter().line_segment([Pos2::new(x, r_rect.max.y - 9.0), Pos2::new(x, r_rect.max.y - 1.0)], Stroke::new(1.0, pal.ink_muted));
        if inch > 0 {
            ui.painter().text(
                Pos2::new(x, r_rect.min.y + 7.0),
                egui::Align2::CENTER_CENTER,
                format!("{inch}"),
                egui::FontId::proportional(9.0),
                pal.ink_muted,
            );
        }
        // Half-inch and quarter-inch sub-ticks.
        for frac in [0.25f32, 0.5, 0.75] {
            let sx = x + frac * px_per_inch;
            if sx < r_rect.max.x - margin_px {
                let h = if (frac - 0.5).abs() < 0.01 { 6.0 } else { 3.5 };
                ui.painter().line_segment([Pos2::new(sx, r_rect.max.y - h), Pos2::new(sx, r_rect.max.y - 1.0)], Stroke::new(0.8, pal.border));
            }
        }
        inch += 1;
    }
    // Margin boundary marker triangles.
    for mx in [r_rect.min.x + margin_px, r_rect.max.x - margin_px] {
        let pts = vec![Pos2::new(mx - 4.0, r_rect.min.y + 1.0), Pos2::new(mx + 4.0, r_rect.min.y + 1.0), Pos2::new(mx, r_rect.min.y + 6.0)];
        ui.painter().add(egui::Shape::convex_polygon(pts, pal.accent, Stroke::NONE));
    }
}

/// Inputs required to render the multi-page interactive document canvas.
pub struct CanvasFrame<'a> {
    pub doc: &'a Document,
    pub layout: &'a DocLayout,
    pub textures: &'a [(Vec2, Option<TextureHandle>)],
    pub anchor: &'a Pos,
    pub focus: &'a Pos,
    pub page_hint: usize,
    pub zoom_pct: u32,
    pub dark_page: bool,
    pub focused: bool,
    pub show_margin_guides: bool,
    pub max_height: f32,
    pub proof_issues: &'a [ProofSquiggle],
    pub selected_object: Option<SelectedObjectFrame>,
    pub table_borders: &'a [TableBorderZone],
    pub scroll_to_page: Option<usize>,
}

/// Render all pages, handle click/drag hit-testing and `Ctrl+Wheel` zoom, and paint live selection + caret.
pub fn show_canvas(ui: &mut Ui, pal: &Palette, frame: &CanvasFrame<'_>) -> Vec<CanvasEvent> {
    let mut events = Vec::new();
    let scale = frame.zoom_pct as f32 / 100.0;

    // Smooth Ctrl+Wheel zoom.
    let (scroll_y, ctrl_held) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers.ctrl || i.modifiers.command));
    if ctrl_held && scroll_y.abs() > 1.0 && ui.rect_contains_pointer(ui.available_rect_before_wrap()) {
        let delta = if scroll_y > 0.0 { 10i32 } else { -10i32 };
        let next = clamp_zoom(frame.zoom_pct as i32 + delta);
        if next != frame.zoom_pct {
            events.push(CanvasEvent::ZoomTo(next));
        }
    }

    let sel_rects = if frame.anchor != frame.focus {
        frame.layout.selection_rects(frame.doc, frame.anchor, frame.focus, frame.page_hint)
    } else {
        Vec::new()
    };
    let caret = frame.layout.caret_on(frame.focus, frame.page_hint);

    // Blink caret at ~1.9 Hz when focused.
    let time = ui.input(|i| i.time);
    let caret_visible = frame.focused && ((time * 1.9) as u64).is_multiple_of(2);
    if frame.focused {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(280));
    }

    let sel_fill = if frame.dark_page {
        Color32::from_rgba_unmultiplied(77, 143, 255, 92)
    } else {
        Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 54)
    };
    let caret_color = if frame.dark_page {
        Color32::from_rgb(0xFF, 0xB3, 0x47)
    } else if pal.show_tricolour {
        pal.accent
    } else {
        pal.ink
    };

    let page_fill = if frame.dark_page { Color32::from_rgb(0x18, 0x1A, 0x20) } else { Color32::WHITE };

    egui::ScrollArea::both()
        .id_salt("bo-desk-scroll")
        .max_height(frame.max_height)
        .show(ui, |ui| {
            let view_rect = ui.clip_rect();
            let mut first_vis: Option<usize> = None;
            let mut last_vis: usize = 0;
            #[allow(clippy::cognitive_complexity)]
            ui.vertical_centered(|ui| {
                ui.add_space(18.0);
                for (page_idx, (size_pt, tex_opt)) in frame.textures.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(*size_pt, Sense::click_and_drag());
                    if frame.scroll_to_page == Some(page_idx) {
                        ui.scroll_to_rect(rect, Some(egui::Align::TOP));
                    }
                    let prefetch = size_pt.y.max(400.0) * 0.9;
                    let in_viewport = rect.max.y >= view_rect.min.y - prefetch && rect.min.y <= view_rect.max.y + prefetch;
                    if !in_viewport {
                        // Reserve the exact same footer slot height as visible pages to avoid scrollbar jitter.
                        ui.allocate_exact_size(Vec2::new(size_pt.x.max(120.0), 26.0), Sense::hover());
                        continue;
                    }
                    if first_vis.is_none() {
                        first_vis = Some(page_idx);
                    }
                    last_vis = page_idx;
                    paint_card(ui.painter(), rect, 3, page_fill, pal.border, pal.shadow);
                    if let Some(tex) = tex_opt {
                        ui.painter().image(
                            tex.id(),
                            rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            format!("Page {}", page_idx + 1),
                            FontId::proportional(13.0),
                            pal.ink_muted,
                        );
                    }

                    // Optional subtle margin corner crops (MS Office "show crop marks" vibe).
                    if frame.show_margin_guides && let Some(page) = frame.layout.pages.get(page_idx) {
                        let m = rect.shrink2(Vec2::new(page.w * 0.095 * scale, page.h * 0.08 * scale));
                        let guide = Color32::from_rgba_unmultiplied(pal.border.r(), pal.border.g(), pal.border.b(), 120);
                        ui.painter().rect_stroke(m, 0.0, Stroke::new(0.7, guide), StrokeKind::Inside);
                    }

                    // Draw selection highlight overlays for this page and track top anchor for mini-toolbar.
                    let mut first_sel_rect: Option<Rect> = None;
                    for (sp, sr) in &sel_rects {
                        if *sp == page_idx {
                            let screen_r = doc_rect_to_screen(rect.min, scale, sr.x, sr.y, sr.w, sr.h);
                            ui.painter().rect_filled(screen_r, CornerRadius::same(2), sel_fill);
                            if first_sel_rect.is_none() {
                                first_sel_rect = Some(screen_r);
                            }
                        }
                    }

                    // Floating MS Word–style mini-toolbar above the active text selection.
                    // Suppressed when unfocused (e.g. modal/dialog open) or scrolled out of view.
                    if frame.focused
                        && let Some(sr) = first_sel_rect
                        && sr.intersects(view_rect)
                    {
                        let min_y = view_rect.min.y.max(rect.min.y + 6.0);
                        let max_y = (view_rect.max.y - 38.0).max(min_y);
                        let above_y = sr.min.y - 38.0;
                        let tb_y = if above_y < min_y {
                            (sr.max.y + 6.0).clamp(min_y, max_y)
                        } else {
                            above_y.clamp(min_y, max_y)
                        };
                        let tb_min_x = view_rect.min.x.max(rect.min.x + 8.0);
                        let tb_max_x = (view_rect.max.x.min(rect.max.x) - 248.0).max(tb_min_x);
                        let tb_pos = Pos2::new(sr.min.x.clamp(tb_min_x, tb_max_x), tb_y);
                        egui::Area::new(egui::Id::unique(("bo-mini-tb", page_idx)))
                            .fixed_pos(tb_pos)
                            .order(egui::Order::Foreground)
                            .show(ui.ctx(), |ui| {
                                egui::Frame::NONE
                                    .fill(pal.card)
                                    .stroke(Stroke::new(1.0, pal.border))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(egui::Margin::symmetric(6, 4))
                                    .shadow(egui::Shadow {
                                        offset: [0, 3],
                                        blur: 10,
                                        spread: 0,
                                        color: pal.shadow,
                                    })
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 3.0;
                                            for (lbl, cmd_id, bold, italic, tip) in [
                                                ("B", "format.bold", true, false, "Bold (Ctrl+B)"),
                                                ("I", "format.italic", false, true, "Italic (Ctrl+I)"),
                                                ("U", "format.underline", false, false, "Underline (Ctrl+U)"),
                                                ("S", "format.strikethrough", false, false, "Strikethrough"),
                                            ] {
                                                let mut rt = egui::RichText::new(lbl).size(11.5).color(pal.ink);
                                                if bold {
                                                    rt = rt.strong();
                                                }
                                                if italic {
                                                    rt = rt.italics();
                                                }
                                                if ui
                                                    .add(
                                                        egui::Button::new(rt)
                                                            .fill(Color32::TRANSPARENT)
                                                            .corner_radius(CornerRadius::same(5))
                                                            .min_size(Vec2::new(22.0, 22.0)),
                                                    )
                                                    .on_hover_text(tip)
                                                    .clicked()
                                                {
                                                    events.push(CanvasEvent::RunCommand(cmd_id));
                                                }
                                            }
                                            ui.separator();
                                            if ui.small_button("Comment").on_hover_text("Add comment on selection").clicked() {
                                                events.push(CanvasEvent::OpenCommentPane);
                                            }
                                            let (gem_r, gem_resp) = ui.allocate_exact_size(Vec2::new(66.0, 22.0), Sense::click());
                                            let gem_bg = if gem_resp.hovered() { pal.card_hover } else { pal.accent_soft };
                                            ui.painter().rect_filled(gem_r, CornerRadius::same(6), gem_bg);
                                            let gem_ir = Rect::from_center_size(Pos2::new(gem_r.min.x + 12.0, gem_r.center().y), Vec2::splat(11.5));
                                            draw_icon(ui.painter(), gem_ir, IconKind::Sparkle, pal.accent);
                                            ui.painter().text(
                                                Pos2::new(gem_r.min.x + 22.0, gem_r.center().y),
                                                Align2::LEFT_CENTER,
                                                "Gemini",
                                                FontId::proportional(10.8),
                                                pal.accent,
                                            );
                                            if gem_resp
                                                .on_hover_text("Ask Gemini about this selection (Ctrl+Shift+G)")
                                                .clicked()
                                            {
                                                events.push(CanvasEvent::AskGemini);
                                            }
                                        });
                                    });
                            });
                    }

                    // Draw live blinking caret on its active page (unless a floating object is selected).
                    if caret_visible
                        && frame.selected_object.is_none()
                        && let Some(c) = &caret
                        && c.page == page_idx
                    {
                        let cx = rect.min.x + c.x * scale;
                        let top = rect.min.y + c.top * scale;
                        let bot = top + (c.height * scale).max(14.0);
                        ui.painter().line_segment([Pos2::new(cx, top), Pos2::new(cx, bot)], Stroke::new(1.8, caret_color));
                    }

                    // Direct mouse manipulation for selected floating/inline pictures, shapes, and text boxes.
                    let obj_drag_id = egui::Id::unique(("bo-obj-drag", page_idx));
                    let mut active_obj_drag = ui.ctx().data_mut(|d| d.get_temp::<ObjDragState>(obj_drag_id));
                    let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    if active_obj_drag.is_some() && (esc_pressed || !frame.focused) {
                        ui.ctx().data_mut(|d| d.remove::<ObjDragState>(obj_drag_id));
                        active_obj_drag = None;
                    }
                    let mut consumed_by_obj = false;
                    let mut hovering_obj_or_border = false;
                    if let Some(sel_obj) = frame.selected_object
                        && sel_obj.page_idx == page_idx
                    {
                        let orig_doc = Rect::from_min_size(Pos2::new(sel_obj.x, sel_obj.y), Vec2::new(sel_obj.w.max(8.0), sel_obj.h.max(8.0)));
                        let ptr = ui.input(|i| i.pointer.latest_pos());
                        let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
                        let primary_released = ui.input(|i| i.pointer.primary_released());
                        let can_start_drag = frame.focused && !ui.ctx().egui_is_using_pointer();
                        let obj_screen = doc_rect_to_screen(rect.min, scale, orig_doc.min.x, orig_doc.min.y, orig_doc.width(), orig_doc.height());
                        let handles = object_handle_points(obj_screen);

                        if active_obj_drag.is_none()
                            && can_start_drag
                            && let Some(p) = ptr
                            && view_rect.contains(p)
                            && resp.hovered()
                        {
                            let hit_handle = handles.iter().find(|(_, hp, _)| hp.distance(p) <= 7.5);
                            if let Some((idx, _, cursor)) = hit_handle {
                                ui.ctx().set_cursor_icon(*cursor);
                                hovering_obj_or_border = true;
                                if primary_pressed {
                                    let next = ObjDragState { page_idx, handle: *idx, start_ptr: p, orig_doc };
                                    active_obj_drag = Some(next);
                                    ui.ctx().data_mut(|d| d.insert_temp(obj_drag_id, next));
                                    consumed_by_obj = true;
                                }
                            } else if obj_screen.contains(p) {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
                                hovering_obj_or_border = true;
                                if primary_pressed {
                                    let next = ObjDragState { page_idx, handle: 8, start_ptr: p, orig_doc };
                                    active_obj_drag = Some(next);
                                    ui.ctx().data_mut(|d| d.insert_temp(obj_drag_id, next));
                                    consumed_by_obj = true;
                                }
                            }
                        }

                        let preview_doc = if let (Some(ds), Some(p)) = (active_obj_drag, ptr) {
                            if ds.page_idx == page_idx {
                                let delta_doc = Vec2::new((p.x - ds.start_ptr.x) / scale.max(0.01), (p.y - ds.start_ptr.y) / scale.max(0.01));
                                let next_doc = apply_object_drag(ds.orig_doc, ds.handle, delta_doc);
                                consumed_by_obj = true;
                                if primary_released {
                                    ui.ctx().data_mut(|d| d.remove::<ObjDragState>(obj_drag_id));
                                    active_obj_drag = None;
                                    if (next_doc.min - ds.orig_doc.min).length() > 0.5 || (next_doc.size() - ds.orig_doc.size()).length() > 0.5 {
                                        events.push(CanvasEvent::MoveOrResizeObject {
                                            page_idx,
                                            x: next_doc.min.x,
                                            y: next_doc.min.y,
                                            width: next_doc.width(),
                                            height: next_doc.height(),
                                        });
                                    }
                                }
                                next_doc
                            } else {
                                orig_doc
                            }
                        } else {
                            orig_doc
                        };

                        let draw_r = doc_rect_to_screen(rect.min, scale, preview_doc.min.x, preview_doc.min.y, preview_doc.width(), preview_doc.height());
                        let is_dragging = active_obj_drag.is_some();
                        ui.painter().rect_stroke(draw_r, CornerRadius::same(1), Stroke::new(if is_dragging { 1.6 } else { 1.3 }, pal.accent), StrokeKind::Outside);
                        if is_dragging {
                            let badge = format!("{:.0} × {:.0} pt", preview_doc.width(), preview_doc.height());
                            let bp = Pos2::new(draw_r.center().x, (draw_r.min.y - 16.0).max(rect.min.y + 8.0));
                            ui.painter().rect_filled(Rect::from_center_size(bp, Vec2::new(82.0, 18.0)), CornerRadius::same(4), pal.accent);
                            ui.painter().text(bp, Align2::CENTER_CENTER, badge, FontId::proportional(10.0), Color32::WHITE);
                        }
                        for (_, hp, _) in object_handle_points(draw_r) {
                            let hr = Rect::from_center_size(hp, Vec2::splat(7.5));
                            ui.painter().rect_filled(hr, CornerRadius::same(2), Color32::WHITE);
                            ui.painter().rect_stroke(hr, CornerRadius::same(2), Stroke::new(1.3, pal.accent), StrokeKind::Outside);
                        }
                    }

                    // Track the right-clicked document position for context-menu proofing suggestions.
                    let ctx_pos_id = egui::Id::unique(("bo-ctx-pos", page_idx));
                    if resp.secondary_clicked()
                        && let Some(p) = resp.interact_pointer_pos()
                    {
                        let (dx, dy) = screen_to_doc(rect.min, scale, p);
                        if let Some(pos) = frame.layout.hit(page_idx, dx, dy, StoryRef::Body) {
                            ui.ctx().data_mut(|d| d.insert_temp(ctx_pos_id, pos));
                        } else {
                            ui.ctx().data_mut(|d| d.remove::<Pos>(ctx_pos_id));
                        }
                    }

                    // Track interactive table column/row/corner border dragging (just like Microsoft Word).
                    let tbl_drag_id = egui::Id::unique(("bo-tbl-drag", page_idx));
                    let mut active_tbl_drag = ui.ctx().data_mut(|d| d.get_temp::<TableDragState>(tbl_drag_id));
                    if active_tbl_drag.is_some() && (esc_pressed || !frame.focused) {
                        ui.ctx().data_mut(|d| d.remove::<TableDragState>(tbl_drag_id));
                        active_tbl_drag = None;
                    }
                    if !consumed_by_obj && !frame.table_borders.is_empty() {
                        let ptr = ui.input(|i| i.pointer.latest_pos());
                        let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
                        let primary_released = ui.input(|i| i.pointer.primary_released());
                        let (shift_held, ctrl_held) = ui.input(|i| (i.modifiers.shift, i.modifiers.ctrl || i.modifiers.command));
                        let can_start_tbl = frame.focused && !ui.ctx().egui_is_using_pointer();

                        if active_tbl_drag.is_none()
                            && can_start_tbl
                            && let Some(p) = ptr
                            && view_rect.contains(p)
                            && resp.hovered()
                            && let Some(zone) = frame.table_borders.iter().find(|z| {
                                z.page_idx == page_idx
                                    && doc_rect_to_screen(rect.min, scale, z.x, z.y, z.w, z.h).expand(2.0).contains(p)
                            })
                        {
                            let cursor = match zone.kind {
                                TableEdgeKind::Column => egui::CursorIcon::ResizeHorizontal,
                                TableEdgeKind::Row => egui::CursorIcon::ResizeVertical,
                                TableEdgeKind::Corner => egui::CursorIcon::ResizeNwSe,
                            };
                            ui.ctx().set_cursor_icon(cursor);
                            hovering_obj_or_border = true;
                            let zr = doc_rect_to_screen(rect.min, scale, zone.x, zone.y, zone.w, zone.h);
                            ui.painter().rect_filled(zr, CornerRadius::same(1), Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 70));
                            if primary_pressed {
                                let (dx, dy) = screen_to_doc(rect.min, scale, p);
                                let ds = TableDragState { page_idx, kind: zone.kind, start_doc: Pos2::new(dx, dy) };
                                active_tbl_drag = Some(ds);
                                ui.ctx().data_mut(|d| d.insert_temp(tbl_drag_id, ds));
                                consumed_by_obj = true;
                            }
                        } else if let (Some(ds), Some(p)) = (active_tbl_drag, ptr)
                            && ds.page_idx == page_idx
                        {
                            consumed_by_obj = true;
                            let (dx, dy) = screen_to_doc(rect.min, scale, p);
                            let cur = Pos2::new(dx, dy);
                            let guide_col = pal.accent;
                            match ds.kind {
                                TableEdgeKind::Column => {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                                    ui.painter().line_segment(
                                        [Pos2::new(p.x, rect.min.y + 12.0), Pos2::new(p.x, rect.max.y - 12.0)],
                                        Stroke::new(1.5, guide_col),
                                    );
                                }
                                TableEdgeKind::Row => {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                                    ui.painter().line_segment(
                                        [Pos2::new(rect.min.x + 12.0, p.y), Pos2::new(rect.max.x - 12.0, p.y)],
                                        Stroke::new(1.5, guide_col),
                                    );
                                }
                                TableEdgeKind::Corner => {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                                    let r = Rect::from_two_pos(
                                        Pos2::new(rect.min.x + ds.start_doc.x * scale, rect.min.y + ds.start_doc.y * scale),
                                        p,
                                    );
                                    ui.painter().rect_stroke(r, 0.0, Stroke::new(1.2, guide_col), StrokeKind::Outside);
                                }
                            }
                            if primary_released {
                                ui.ctx().data_mut(|d| d.remove::<TableDragState>(tbl_drag_id));
                                active_tbl_drag = None;
                                if (cur - ds.start_doc).length() > 1.5 {
                                    events.push(CanvasEvent::ResizeTableBorder {
                                        page_idx,
                                        from_x: ds.start_doc.x,
                                        from_y: ds.start_doc.y,
                                        to_x: cur.x,
                                        to_y: cur.y,
                                        shift: shift_held,
                                        ctrl: ctrl_held,
                                    });
                                }
                            }
                        }
                    }

                    // Show I-beam text cursor when hovering editable page body.
                    if !consumed_by_obj && !hovering_obj_or_border && active_tbl_drag.is_none() && active_obj_drag.is_none() && resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
                    }

                    // Triple-click to select paragraph, double-click for word, single-click for caret/object, drag to select text.
                    if !consumed_by_obj && active_tbl_drag.is_none() {
                        if resp.triple_clicked() {
                            events.push(CanvasEvent::FocusCanvas);
                            if let Some(p) = resp.interact_pointer_pos() {
                                let (dx, dy) = screen_to_doc(rect.min, scale, p);
                                if let Some(pos) = frame.layout.hit(page_idx, dx, dy, StoryRef::Body) {
                                    events.push(CanvasEvent::TripleClickParagraph(pos));
                                }
                            }
                        } else if resp.double_clicked() {
                            events.push(CanvasEvent::FocusCanvas);
                            if let Some(p) = resp.interact_pointer_pos() {
                                let (dx, dy) = screen_to_doc(rect.min, scale, p);
                                if let Some(pos) = frame.layout.hit(page_idx, dx, dy, StoryRef::Body) {
                                    events.push(CanvasEvent::DoubleClickWord(pos));
                                }
                            }
                        } else if resp.clicked() || resp.drag_started() {
                            events.push(CanvasEvent::FocusCanvas);
                            if let Some(p) = resp.interact_pointer_pos() {
                                let (dx, dy) = screen_to_doc(rect.min, scale, p);
                                if let Some(hit_obj) = frame.layout.object_at(page_idx, dx, dy, 4.0)
                                    && resp.clicked()
                                {
                                    events.push(CanvasEvent::SelectObject {
                                        story: hit_obj.story,
                                        path: hit_obj.path,
                                        off: hit_obj.off,
                                        page_idx,
                                    });
                                } else if let Some(pos) = frame.layout.hit(page_idx, dx, dy, StoryRef::Body) {
                                    events.push(CanvasEvent::SetCaret(pos));
                                }
                            }
                        } else if resp.dragged()
                            && active_obj_drag.is_none()
                            && let Some(p) = resp.interact_pointer_pos()
                        {
                            let (dx, dy) = screen_to_doc(rect.min, scale, p);
                            if let Some(pos) = frame.layout.hit(page_idx, dx, dy, StoryRef::Body) {
                                events.push(CanvasEvent::ExtendSelection(pos));
                            }
                        }
                    }

                    // Authentic MS Word 365–style right-click context menu:
                    // proofing suggestions (when right-clicking a flagged word) + formatting mini-strip + icon rows.
                    let saved_ctx_pos = ui.ctx().data(|d| d.get_temp::<Pos>(ctx_pos_id));
                    resp.context_menu(|ui| {
                        ui.set_min_width(232.0);
                        ui.spacing_mut().item_spacing.y = 2.0;

                        let target_pos = saved_ctx_pos.as_ref().unwrap_or(frame.focus);
                        if let Some(issue) = proof_issue_at(frame.proof_issues, target_pos) {
                            let hdr_color = if issue.is_grammar { Color32::from_rgb(0x25, 0x63, 0xEB) } else { Color32::from_rgb(0xDC, 0x26, 0x26) };
                            let hdr_label = if issue.is_grammar { "Grammar" } else { "Spelling" };
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(hdr_label).size(10.5).strong().color(hdr_color));
                                if !issue.message.is_empty() {
                                    ui.label(egui::RichText::new(format!("· {}", issue.message)).size(10.0).color(pal.ink_muted));
                                }
                            });
                            if issue.suggestions.is_empty() {
                                ui.label(egui::RichText::new("(No spelling suggestions)").size(11.0).italics().color(pal.ink_muted));
                            } else {
                                for s in issue.suggestions.iter().take(5) {
                                    if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new(s).size(12.2).strong().color(pal.ink))
                                                .fill(Color32::TRANSPARENT)
                                                .corner_radius(CornerRadius::same(5))
                                                .min_size(Vec2::new(ui.available_width().max(216.0), 24.0)),
                                        )
                                        .clicked()
                                    {
                                        events.push(CanvasEvent::ReplaceProofIssue {
                                            start: issue.start.clone(),
                                            end: issue.end.clone(),
                                            replacement: s.clone(),
                                        });
                                        ui.close();
                                    }
                                }
                            }
                            if ctx_menu_row(ui, pal, IconKind::Check, "Ignore All", "", pal.ink) {
                                events.push(CanvasEvent::IgnoreProofWord(issue.word.clone()));
                                ui.close();
                            }
                            if !issue.is_grammar && ctx_menu_row(ui, pal, IconKind::Book, "Add to Dictionary", "", pal.ink) {
                                events.push(CanvasEvent::AddProofWord(issue.word.clone()));
                                ui.close();
                            }
                            if ctx_menu_row(ui, pal, IconKind::DocCheck, "Spelling & Grammar…", "F7", pal.accent) {
                                events.push(CanvasEvent::CheckSpelling);
                                ui.close();
                            }
                            ctx_divider(ui, pal);
                        }

                        // Extended MS Word 365–style Mini Toolbar (2 compact rows).
                        egui::Frame::NONE
                            .fill(pal.card_alt)
                            .stroke(Stroke::new(1.0, pal.divider))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(egui::Margin::symmetric(6, 5))
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                                ui.horizontal(|ui| {
                                    for (lbl, cmd_id, bold, italic, tip) in [
                                        ("B", "format.bold", true, false, "Bold (Ctrl+B)"),
                                        ("I", "format.italic", false, true, "Italic (Ctrl+I)"),
                                        ("U", "format.underline", false, false, "Underline (Ctrl+U)"),
                                        ("S", "format.strikethrough", false, false, "Strikethrough"),
                                        ("x²", "format.superscript", false, false, "Superscript"),
                                        ("x₂", "format.subscript", false, false, "Subscript"),
                                    ] {
                                        let mut rt = egui::RichText::new(lbl).size(11.3).color(pal.ink);
                                        if bold { rt = rt.strong(); }
                                        if italic { rt = rt.italics(); }
                                        if ui
                                            .add(
                                                egui::Button::new(rt)
                                                    .fill(Color32::TRANSPARENT)
                                                    .corner_radius(CornerRadius::same(4))
                                                    .min_size(Vec2::new(23.0, 21.0)),
                                            )
                                            .on_hover_text(tip)
                                            .clicked()
                                        {
                                            events.push(CanvasEvent::RunCommand(cmd_id));
                                            ui.close();
                                        }
                                    }
                                    ui.separator();
                                    if ctx_icon_btn(ui, pal, IconKind::GrowFont, "Grow Font") {
                                        events.push(CanvasEvent::RunCommand("format.growFont"));
                                        ui.close();
                                    }
                                    if ctx_icon_btn(ui, pal, IconKind::ShrinkFont, "Shrink Font") {
                                        events.push(CanvasEvent::RunCommand("format.shrinkFont"));
                                        ui.close();
                                    }
                                    if ui.add(egui::Button::new(egui::RichText::new("Tx").size(10.5).color(pal.ink_muted)).fill(Color32::TRANSPARENT).corner_radius(CornerRadius::same(4)).min_size(Vec2::new(22.0, 21.0))).on_hover_text("Clear All Formatting").clicked() {
                                        events.push(CanvasEvent::RunCommand("format.clear"));
                                        ui.close();
                                    }
                                });
                                ui.horizontal(|ui| {
                                    for (icon, cmd_id, tip) in [
                                        (IconKind::AlignLeft, "para.alignLeft", "Align Left"),
                                        (IconKind::AlignCenter, "para.alignCenter", "Center"),
                                        (IconKind::AlignRight, "para.alignRight", "Align Right"),
                                        (IconKind::AlignJustify, "para.justify", "Justify"),
                                    ] {
                                        if ctx_icon_btn(ui, pal, icon, tip) {
                                            events.push(CanvasEvent::RunCommand(cmd_id));
                                            ui.close();
                                        }
                                    }
                                    ui.separator();
                                    for (icon, cmd_id, tip) in [
                                        (IconKind::Bullets, "para.bullets", "Bullets"),
                                        (IconKind::Numbering, "para.numbering", "Numbering"),
                                        (IconKind::Outdent, "para.outdent", "Decrease Indent"),
                                        (IconKind::Indent, "para.indent", "Increase Indent"),
                                    ] {
                                        if ctx_icon_btn(ui, pal, icon, tip) {
                                            events.push(CanvasEvent::RunCommand(cmd_id));
                                            ui.close();
                                        }
                                    }
                                });
                            });

                        ui.add_space(4.0);
                        if ctx_menu_row(ui, pal, IconKind::Cut, "Cut", "Ctrl+X", pal.ink) {
                            events.push(CanvasEvent::RunCommand("edit.cut"));
                            ui.close();
                        }
                        if ctx_menu_row(ui, pal, IconKind::Copy, "Copy", "Ctrl+C", pal.ink) {
                            events.push(CanvasEvent::RunCommand("edit.copy"));
                            ui.close();
                        }
                        if ctx_menu_row(ui, pal, IconKind::Copy, "Copy as Markdown (AI)", "", pal.ink) {
                            events.push(CanvasEvent::CopyAsMarkdown);
                            ui.close();
                        }
                        // Dedicated MS Word Paste Options strip.
                        ui.horizontal(|ui| {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("Paste Options:").size(10.5).color(pal.ink_muted));
                            if ui.small_button("Keep").on_hover_text("Keep Source Formatting (Ctrl+V)").clicked() {
                                events.push(CanvasEvent::RunCommand("edit.paste"));
                                ui.close();
                            }
                            if ui.small_button("Merge").on_hover_text("Merge Formatting").clicked() {
                                events.push(CanvasEvent::RunCommand("edit.pasteMerge"));
                                ui.close();
                            }
                            if ui.small_button("Text").on_hover_text("Keep Text Only (Ctrl+Shift+V)").clicked() {
                                events.push(CanvasEvent::RunCommand("edit.pasteText"));
                                ui.close();
                            }
                        });

                        ctx_divider(ui, pal);
                        // Styles & Line Spacing submenus (just like MS Word 365).
                        ui.menu_button("Styles", |ui| {
                            for style in ["Normal", "Heading 1", "Heading 2", "Heading 3", "Title", "Quote"] {
                                if ui.button(style).clicked() {
                                    events.push(CanvasEvent::ApplyStyle(style));
                                    ui.close();
                                }
                            }
                        });
                        ui.menu_button("Table (Insert / Delete / Merge)", |ui| {
                            for (lbl, cmd) in [
                                ("Insert Row Above", "table.insertRowAbove"),
                                ("Insert Row Below", "table.insertRowBelow"),
                                ("Insert Column Left", "table.insertColumnLeft"),
                                ("Insert Column Right", "table.insertColumnRight"),
                                ("Delete Row", "table.deleteRow"),
                                ("Delete Column", "table.deleteColumn"),
                                ("Delete Table", "table.deleteTable"),
                                ("Merge Cells", "table.merge"),
                                ("Split Cells", "table.split"),
                            ] {
                                if ui.button(lbl).clicked() {
                                    events.push(CanvasEvent::RunCommand(cmd));
                                    ui.close();
                                }
                            }
                        });
                        if ctx_menu_row(ui, pal, IconKind::GrowFont, "Font…", "Ctrl+D", pal.ink) {
                            events.push(CanvasEvent::OpenFontDialog);
                            ui.close();
                        }
                        if ctx_menu_row(ui, pal, IconKind::AlignJustify, "Paragraph…", "", pal.ink) {
                            events.push(CanvasEvent::OpenParagraphDialog);
                            ui.close();
                        }

                        ctx_divider(ui, pal);
                        if ctx_menu_row(ui, pal, IconKind::Undo, "Undo", "Ctrl+Z", pal.ink) {
                            events.push(CanvasEvent::RunCommand("edit.undo"));
                            ui.close();
                        }
                        if ctx_menu_row(ui, pal, IconKind::Redo, "Redo", "Ctrl+Y", pal.ink) {
                            events.push(CanvasEvent::RunCommand("edit.redo"));
                            ui.close();
                        }
                        if ctx_menu_row(ui, pal, IconKind::Search, "Find & Replace…", "Ctrl+H", pal.ink) {
                            events.push(CanvasEvent::OpenFindDialog);
                            ui.close();
                        }
                        if ctx_menu_row(ui, pal, IconKind::Check, "Select All", "Ctrl+A", pal.ink) {
                            events.push(CanvasEvent::RunCommand("select.all"));
                            ui.close();
                        }

                        ctx_divider(ui, pal);
                        if ctx_menu_row(ui, pal, IconKind::Comment, "New Comment", "", pal.ink) {
                            events.push(CanvasEvent::OpenCommentPane);
                            ui.close();
                        }
                        if ctx_menu_row(ui, pal, IconKind::Link, "Hyperlink…", "Ctrl+K", pal.ink) {
                            events.push(CanvasEvent::RunCommand("insert.link"));
                            ui.close();
                        }
                        if ctx_menu_row(ui, pal, IconKind::Chakra, "Ask Gemini / Translate", "Ctrl+Shift+G", pal.accent) {
                            events.push(CanvasEvent::AskGemini);
                            ui.close();
                        }
                    });

                    // Fixed-height page badge footer (matches culled page slot height to eliminate scrollbar jitter).
                    ui.allocate_ui_with_layout(
                        Vec2::new(size_pt.x.max(120.0), 26.0),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(format!("Page {} of {}", page_idx + 1, frame.textures.len()))
                                    .size(10.0)
                                    .color(pal.ink_muted),
                            );
                        },
                    );
                }
            });
            if let Some(start) = first_vis {
                events.push(CanvasEvent::VisibleRangeChanged {
                    start: start.saturating_sub(1),
                    end: last_vis.saturating_add(1).min(frame.textures.len().saturating_sub(1)),
                });
            }
        });

    events
}

/// Convert screen coordinates inside a page card back into document points.
pub fn screen_to_doc(page_origin: Pos2, scale: f32, screen: Pos2) -> (f32, f32) {
    let s = scale.max(0.01);
    ((screen.x - page_origin.x) / s, (screen.y - page_origin.y) / s)
}

/// Convert a document-space rectangle to screen coordinates.
pub fn doc_rect_to_screen(page_origin: Pos2, scale: f32, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(page_origin.x + x * scale, page_origin.y + y * scale), Vec2::new(w * scale, h * scale))
}

/// Clamp zoom percentage safely within [`MIN_ZOOM`]..=[`MAX_ZOOM`].
pub fn clamp_zoom(zoom: i32) -> u32 {
    zoom.clamp(MIN_ZOOM as i32, MAX_ZOOM as i32) as u32
}

fn ctx_icon_btn(ui: &mut Ui, pal: &Palette, icon: IconKind, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), pal.card_hover);
    }
    draw_icon(ui.painter(), rect.shrink(4.0), icon, pal.ink);
    resp.on_hover_text(tip).clicked()
}

fn ctx_menu_row(
    ui: &mut Ui,
    pal: &Palette,
    icon: IconKind,
    label: &str,
    shortcut: &str,
    label_color: Color32,
) -> bool {
    let w = ui.available_width().max(220.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    if resp.hovered() {
        let fill = if label_color == pal.accent { pal.accent_soft } else { pal.card_hover };
        ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
    }
    let ir = Rect::from_center_size(Pos2::new(rect.min.x + 14.0, rect.center().y), Vec2::splat(14.5));
    draw_icon(ui.painter(), ir, icon, if label_color == pal.accent { pal.accent } else { pal.ink });
    ui.painter().text(
        Pos2::new(rect.min.x + 30.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        label_color,
    );
    if !shortcut.is_empty() {
        ui.painter().text(
            Pos2::new(rect.max.x - 8.0, rect.center().y),
            Align2::RIGHT_CENTER,
            shortcut,
            FontId::proportional(10.2),
            pal.ink_muted,
        );
    }
    resp.clicked()
}

fn ctx_divider(ui: &mut Ui, pal: &Palette) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(220.0), 7.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(r.min.x + 6.0, r.center().y), Pos2::new(r.max.x - 6.0, r.center().y)],
        Stroke::new(1.0, pal.divider),
    );
}

/// Find the proofing issue containing `pos` (exact spelling issues preferred over grammar).
pub fn proof_issue_at<'a>(issues: &'a [ProofSquiggle], pos: &Pos) -> Option<&'a ProofSquiggle> {
    let contains = |i: &ProofSquiggle| i.start.story == pos.story && i.start.path == pos.path && i.start.off <= pos.off && pos.off <= i.end.off;
    issues
        .iter()
        .find(|i| !i.is_grammar && contains(i))
        .or_else(|| issues.iter().find(|i| contains(i)))
}

fn object_handle_points(r: Rect) -> [(u8, Pos2, egui::CursorIcon); 8] {
    [
        (0, r.min, egui::CursorIcon::ResizeNwSe),
        (1, Pos2::new(r.center().x, r.min.y), egui::CursorIcon::ResizeVertical),
        (2, Pos2::new(r.max.x, r.min.y), egui::CursorIcon::ResizeNeSw),
        (3, Pos2::new(r.max.x, r.center().y), egui::CursorIcon::ResizeHorizontal),
        (4, r.max, egui::CursorIcon::ResizeNwSe),
        (5, Pos2::new(r.center().x, r.max.y), egui::CursorIcon::ResizeVertical),
        (6, Pos2::new(r.min.x, r.max.y), egui::CursorIcon::ResizeNeSw),
        (7, Pos2::new(r.min.x, r.center().y), egui::CursorIcon::ResizeHorizontal),
    ]
}

/// Apply a drag delta (in document points) to an object frame for handle `0..=7` or `8` (move).
pub fn apply_object_drag(orig: Rect, handle: u8, delta: Vec2) -> Rect {
    let min_side = 12.0;
    let mut x0 = orig.min.x;
    let mut y0 = orig.min.y;
    let mut x1 = orig.max.x;
    let mut y1 = orig.max.y;
    match handle {
        0 => {
            x0 = (x0 + delta.x).min(x1 - min_side);
            y0 = (y0 + delta.y).min(y1 - min_side);
        }
        1 => {
            y0 = (y0 + delta.y).min(y1 - min_side);
        }
        2 => {
            x1 = (x1 + delta.x).max(x0 + min_side);
            y0 = (y0 + delta.y).min(y1 - min_side);
        }
        3 => {
            x1 = (x1 + delta.x).max(x0 + min_side);
        }
        4 => {
            x1 = (x1 + delta.x).max(x0 + min_side);
            y1 = (y1 + delta.y).max(y0 + min_side);
        }
        5 => {
            y1 = (y1 + delta.y).max(y0 + min_side);
        }
        6 => {
            x0 = (x0 + delta.x).min(x1 - min_side);
            y1 = (y1 + delta.y).max(y0 + min_side);
        }
        7 => {
            x0 = (x0 + delta.x).min(x1 - min_side);
        }
        _ => {
            return orig.translate(delta);
        }
    }
    Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinate_conversion_round_trips() {
        let origin = Pos2::new(100.0, 50.0);
        let scale = 1.25;
        let r = doc_rect_to_screen(origin, scale, 72.0, 144.0, 200.0, 16.0);
        let (dx, dy) = screen_to_doc(origin, scale, r.min);
        assert!((dx - 72.0).abs() < 0.01);
        assert!((dy - 144.0).abs() < 0.01);
    }

    #[test]
    fn zoom_clamps_to_safe_bounds() {
        assert_eq!(clamp_zoom(10), MIN_ZOOM);
        assert_eq!(clamp_zoom(125), 125);
        assert_eq!(clamp_zoom(999), MAX_ZOOM);
    }

    #[test]
    fn virtualized_visible_range_handles_300_pages() {
        let total = 300usize;
        let page_h = 842.0_f32;
        let gap = 18.0_f32;
        let stride = page_h + gap;
        // Simulate scrolling to page 140
        let view_min = 140.0 * stride;
        let view_max = view_min + 900.0;
        let visible: Vec<usize> = (0..total)
            .filter(|&i| {
                let y0 = i as f32 * stride;
                let y1 = y0 + page_h;
                y1 >= view_min - page_h * 0.9 && y0 <= view_max + page_h * 0.9
            })
            .collect();
        assert!(visible.contains(&140));
        assert!(visible.len() <= 5, "expected <=5 rasterized pages, got {}", visible.len());
    }

    #[test]
    fn apply_object_drag_moves_and_resizes_safely() {
        let orig = Rect::from_min_size(Pos2::new(100.0, 80.0), Vec2::new(120.0, 60.0));
        let moved = apply_object_drag(orig, 8, Vec2::new(15.0, -10.0));
        assert_eq!(moved.min, Pos2::new(115.0, 70.0));
        assert_eq!(moved.size(), Vec2::new(120.0, 60.0));

        let resized_se = apply_object_drag(orig, 4, Vec2::new(30.0, 20.0));
        assert_eq!(resized_se.size(), Vec2::new(150.0, 80.0));

        let clamped_nw = apply_object_drag(orig, 0, Vec2::new(500.0, 500.0));
        assert!(clamped_nw.width() >= 12.0 && clamped_nw.height() >= 12.0);
    }

    #[test]
    fn proof_issue_at_prefers_spelling_over_grammar() {
        let p0 = Pos::body(0, 0);
        let p10 = Pos::body(0, 10);
        let issues = vec![
            ProofSquiggle {
                start: p0.clone(),
                end: p10.clone(),
                word: "teh dog".into(),
                is_grammar: true,
                message: "Check phrase".into(),
                suggestions: vec!["the dog".into()],
            },
            ProofSquiggle {
                start: Pos::body(0, 0),
                end: Pos::body(0, 3),
                word: "teh".into(),
                is_grammar: false,
                message: String::new(),
                suggestions: vec!["the".into()],
            },
        ];
        let hit = proof_issue_at(&issues, &Pos::body(0, 1)).expect("issue hit");
        assert!(!hit.is_grammar);
        assert_eq!(hit.word, "teh");
    }
}
