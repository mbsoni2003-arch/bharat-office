//! Home / New Template Gallery, Open (Recent + Pinned), and Save & Export pages.

use std::path::PathBuf;

use bharat_design::{Palette, accent_button, muted_caption, section_header};
use bharat_templates::{TEMPLATES, TemplateCategory};
use egui::{Color32, CornerRadius, Stroke, Ui, Vec2};

use crate::previews::draw_template_preview;
use crate::{BackstageAction, BackstageContext, BackstagePage, BackstageState};

const ALL_CATEGORIES: [TemplateCategory; 5] = [
    TemplateCategory::Everyday,
    TemplateCategory::Business,
    TemplateCategory::Government,
    TemplateCategory::Legal,
    TemplateCategory::Education,
];

pub(crate) fn show_home_or_new(
    ui: &mut Ui,
    pal: &Palette,
    ctx_data: &BackstageContext<'_>,
    state: &mut BackstageState,
    actions: &mut Vec<BackstageAction>,
) {
    let title = if state.page == BackstagePage::Home {
        "Namaste — Bharat Office"
    } else {
        "New Document — Indian Template Gallery"
    };
    section_header(
        ui,
        title,
        "Styled A4 government, GST business, legal, academic, and personal templates with built-in outlines.",
        pal,
    );

    // Search + category filter bar.
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.template_search)
                .hint_text("Search templates (GST, RTI, OM, Resume)…")
                .desired_width(240.0),
        );
        ui.add_space(6.0);
        if ui.selectable_label(state.template_category.is_none(), "All").clicked() {
            state.template_category = None;
        }
        for cat in ALL_CATEGORIES {
            if ui.selectable_label(state.template_category == Some(cat), cat.label()).clicked() {
                state.template_category = Some(cat);
            }
        }
    });
    ui.add_space(10.0);

    let q = state.template_search.trim().to_lowercase();
    let mut shown_count = 0usize;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(14.0, 14.0);
        for spec in TEMPLATES {
            if let Some(cat) = state.template_category
                && spec.category != cat
            {
                continue;
            }
            if !q.is_empty()
                && !spec.title.to_lowercase().contains(&q)
                && !spec.description.to_lowercase().contains(&q)
                && !spec.category.label().to_lowercase().contains(&q)
            {
                continue;
            }
            shown_count += 1;
            let badge_color = match spec.category {
                TemplateCategory::Government => pal.saffron,
                TemplateCategory::Business => pal.green,
                TemplateCategory::Legal => pal.danger,
                _ => pal.accent,
            };
            // Portrait MS Word–style template card: A4 visual preview + title/category/wrapped description.
            let card_size = Vec2::new(184.0, 272.0);
            let (rect, resp) = ui.allocate_exact_size(card_size, egui::Sense::click());
            let hovered = resp.hovered();
            if hovered {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let bg = if hovered { pal.card_hover } else { pal.card_alt };
            ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(10),
                Stroke::new(if hovered { 1.6 } else { 1.0 }, if hovered { badge_color } else { pal.border }),
                egui::StrokeKind::Inside,
            );
            // Category top accent strip.
            ui.painter().rect_filled(
                egui::Rect::from_min_max(
                    rect.min + Vec2::new(12.0, 0.0),
                    egui::Pos2::new(rect.max.x - 12.0, rect.min.y + 3.0),
                ),
                CornerRadius::same(2),
                badge_color,
            );
            // Recessed tray holding the miniature white A4 document preview.
            let tray = egui::Rect::from_min_size(
                rect.min + Vec2::new(10.0, 10.0),
                Vec2::new(card_size.x - 20.0, 184.0),
            );
            ui.painter().rect_filled(tray, CornerRadius::same(6), pal.card.gamma_multiply(0.55));
            let sheet_w = 124.0;
            let sheet_h = 166.0;
            let sheet = egui::Rect::from_center_size(tray.center(), Vec2::new(sheet_w, sheet_h));
            draw_template_preview(ui.painter(), sheet, spec.id, hovered);

            // Title, category badge, and word-wrapped description clipped strictly to card bounds.
            let text_x = rect.min.x + 12.0;
            let text_w = card_size.x - 24.0;
            let card_painter = ui.painter().with_clip_rect(rect.shrink(4.0));
            card_painter.text(
                egui::Pos2::new(text_x, tray.max.y + 15.0),
                egui::Align2::LEFT_CENTER,
                spec.title,
                egui::FontId::proportional(12.6),
                pal.ink,
            );
            card_painter.text(
                egui::Pos2::new(text_x, tray.max.y + 31.0),
                egui::Align2::LEFT_CENTER,
                spec.category.label(),
                egui::FontId::proportional(9.8),
                badge_color,
            );
            let desc_galley = card_painter.layout(
                spec.description.to_string(),
                egui::FontId::proportional(10.0),
                pal.ink_muted,
                text_w,
            );
            card_painter.galley(
                egui::Pos2::new(text_x, tray.max.y + 41.0),
                desc_galley,
                pal.ink_muted,
            );

            if resp.clicked() {
                actions.push(BackstageAction::NewTemplate { id: spec.id, title: spec.title });
            }
        }
    });

    if shown_count == 0 {
        ui.add_space(16.0);
        egui::Frame::NONE
            .fill(pal.card_alt)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(18))
            .show(ui, |ui| {
                ui.label(egui::RichText::new("No templates match your search.").size(13.5).strong().color(pal.ink));
                ui.add_space(4.0);
                muted_caption(ui, "Try a different keyword like GST, RTI, Resume, or Legal — or reset your filters.", pal);
                ui.add_space(8.0);
                if accent_button(ui, "Clear Filters", pal) {
                    state.template_search.clear();
                    state.template_category = None;
                }
            });
    }

    if state.page == BackstagePage::Home && !ctx_data.recent.is_empty() {
        ui.add_space(22.0);
        section_header(ui, "Recent Documents", "Click any document to reopen immediately.", pal);
        show_recent_list(ui, pal, ctx_data, "", actions);
    }
}

pub(crate) fn show_open(
    ui: &mut Ui,
    pal: &Palette,
    ctx_data: &BackstageContext<'_>,
    state: &mut BackstageState,
    actions: &mut Vec<BackstageAction>,
) {
    section_header(
        ui,
        "Open Document",
        "Supports .docx, .doc, .odt, .rtf, .md, .txt, .html, .hwp, .hwpx, and native .json.",
        pal,
    );
    ui.horizontal(|ui| {
        if accent_button(ui, "Browse Computer…", pal) {
            actions.push(BackstageAction::OpenDialog);
        }
        ui.add_space(8.0);
        ui.add(
            egui::TextEdit::singleline(&mut state.recent_filter)
                .hint_text("Filter recent files…")
                .desired_width(240.0),
        );
        if !ctx_data.recent.is_empty() && ui.button("Clear Recent").clicked() {
            actions.push(BackstageAction::ClearRecent);
        }
    });
    ui.add_space(16.0);
    if ctx_data.recent.is_empty() {
        muted_caption(ui, "No recent documents yet. Click Browse Computer… or create a file from Templates.", pal);
    } else {
        show_recent_list(ui, pal, ctx_data, &state.recent_filter, actions);
    }
}

fn show_recent_list(
    ui: &mut Ui,
    pal: &Palette,
    ctx_data: &BackstageContext<'_>,
    filter: &str,
    actions: &mut Vec<BackstageAction>,
) {
    let f = filter.trim().to_lowercase();
    // Show pinned documents first.
    let mut ordered: Vec<(bool, &String)> = Vec::new();
    for p in ctx_data.recent {
        if !f.is_empty() && !p.to_lowercase().contains(&f) {
            continue;
        }
        let pinned = ctx_data.pinned.iter().any(|x| x == p);
        ordered.push((pinned, p));
    }
    ordered.sort_by_key(|(pinned, _)| !*pinned);

    for (pinned, path) in ordered {
        egui::Frame::NONE
            .fill(pal.card_alt)
            .stroke(Stroke::new(1.0, if pinned { pal.saffron } else { pal.divider }))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width((ui.available_width()).min(720.0));
                ui.horizontal(|ui| {
                    let pin_label = if pinned { "★" } else { "☆" };
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(pin_label)
                                    .size(14.0)
                                    .color(if pinned { pal.saffron } else { pal.ink_muted }),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(if pinned { "Unpin document" } else { "Pin document" })
                        .clicked()
                    {
                        actions.push(BackstageAction::TogglePinRecent(path.clone()));
                    }
                    let name = PathBuf::from(path)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.clone());
                    let open_btn = ui
                        .add(
                            egui::Button::new(egui::RichText::new(format!("{name}\n{path}")).size(11.5).color(pal.ink))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .wrap(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if open_btn.clicked() {
                        actions.push(BackstageAction::OpenPath(PathBuf::from(path)));
                    }
                });
            });
        ui.add_space(4.0);
    }
}

pub(crate) fn show_save_export(
    ui: &mut Ui,
    pal: &Palette,
    ctx_data: &BackstageContext<'_>,
    actions: &mut Vec<BackstageAction>,
) {
    section_header(
        ui,
        "Save & Export",
        &format!("Current document: {}", ctx_data.doc_title),
        pal,
    );
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(12.0, 12.0);
        if export_card(ui, pal, "Save", "Ctrl+S", "Write changes back to the current file (or pick a destination).", pal.accent) {
            actions.push(BackstageAction::SaveCurrent { force_dialog: false });
        }
        if export_card(ui, pal, "Save a Copy / As…", "Ctrl+Shift+S", "Save under a new name or export .docx, .odt, .rtf, .md, .txt.", pal.green) {
            actions.push(BackstageAction::SaveCurrent { force_dialog: true });
        }
        if export_card(ui, pal, "Export PDF", "Vector A4", "Generate a crisp print-ready PDF with embedded fonts.", pal.saffron) {
            actions.push(BackstageAction::ExportPdf);
        }
    });
    ui.add_space(18.0);
    if let Some(path) = ctx_data.doc_path {
        muted_caption(ui, &format!("Saved path: {path}"), pal);
    } else {
        muted_caption(ui, "This document has not been saved to disk yet.", pal);
    }
}

fn export_card(ui: &mut Ui, pal: &Palette, title: &str, badge: &str, desc: &str, accent: Color32) -> bool {
    let card_w = ui.available_width().clamp(200.0, 236.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 114.0), egui::Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if resp.hovered() { pal.card_hover } else { pal.card_alt };
    ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(if resp.hovered() { 1.5 } else { 1.0 }, if resp.hovered() { accent } else { pal.border }),
        egui::StrokeKind::Inside,
    );
    ui.painter().rect_filled(
        egui::Rect::from_min_max(rect.min, egui::Pos2::new(rect.min.x + 4.0, rect.max.y)),
        CornerRadius::same(4),
        accent,
    );
    let painter = ui.painter().with_clip_rect(rect.shrink(4.0));
    let text_x = rect.min.x + 16.0;
    let text_w = (rect.width() - 28.0).max(80.0);
    painter.text(egui::Pos2::new(text_x, rect.min.y + 24.0), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(14.0), pal.ink);
    painter.text(egui::Pos2::new(text_x, rect.min.y + 44.0), egui::Align2::LEFT_CENTER, badge, egui::FontId::proportional(10.5), accent);
    let desc_galley = painter.layout(desc.to_string(), egui::FontId::proportional(10.5), pal.ink_muted, text_w);
    painter.galley(egui::Pos2::new(text_x, rect.min.y + 60.0), desc_galley, pal.ink_muted);
    resp.clicked()
}
