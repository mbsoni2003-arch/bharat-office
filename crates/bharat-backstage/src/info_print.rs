//! Info & Protect Studio (properties, `review.restrict`, `file.inspect`)
//! and live Print Preview Studio with page pager & PDF export CTA.

use bharat_design::{Palette, accent_button, muted_caption, section_header};
use egui::{Color32, CornerRadius, Stroke, Ui, Vec2};
use serde_json::Value;
use wordcraft_engine::Session;

use crate::{BackstageAction, BackstageContext, BackstageState, parse_page_range};

pub(crate) fn show_info_protect(
    ui: &mut Ui,
    pal: &Palette,
    ctx_data: &BackstageContext<'_>,
    session: &Session,
    state: &mut BackstageState,
    actions: &mut Vec<BackstageAction>,
) {
    section_header(
        ui,
        "Document Info & Protect",
        "Manage metadata, editing restrictions, and inspect hidden content before sharing.",
        pal,
    );

    // 1. Live stats strip.
    let paper = if (session.doc.last_section.page_w - 595.28).abs() < 2.0 {
        "A4 (210 × 297 mm)"
    } else {
        "Letter / Custom"
    };
    ui.horizontal_wrapped(|ui| {
        info_tile(ui, pal, "Words", &ctx_data.words.to_string());
        info_tile(ui, pal, "Characters", &ctx_data.chars.to_string());
        info_tile(ui, pal, "Paragraphs", &ctx_data.paragraphs.to_string());
        info_tile(ui, pal, "Pages", &ctx_data.page_textures.len().max(1).to_string());
        info_tile(ui, pal, "Paper", paper);
    });
    ui.add_space(16.0);

    // 2. Protect Document (wired to `review.restrict`).
    let protected = session
        .doc
        .settings
        .protection
        .as_deref()
        .is_some_and(|p| !p.is_empty() && p != "none")
        || session.doc.settings.protect_formatting;
    let has_pw = !session.doc.settings.protect_hash.is_empty();
    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(1.0, if protected { pal.green } else { pal.divider }))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width((ui.available_width()).min(720.0));
            ui.label(
                egui::RichText::new(if protected {
                    "Protection Active"
                } else {
                    "Protect Document"
                })
                .size(13.5)
                .strong()
                .color(if protected { pal.green } else { pal.ink }),
            );
            if protected {
                let mode_label = session
                    .doc
                    .settings
                    .protection
                    .as_deref()
                    .unwrap_or("formatting");
                muted_caption(
                    ui,
                    &format!(
                        "Mode: {mode_label}{}",
                        if has_pw { " · Password required to unlock" } else { "" }
                    ),
                    pal,
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if has_pw {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.unlock_password)
                                .password(true)
                                .hint_text("Password to unlock…")
                                .desired_width(200.0),
                        );
                    }
                    if accent_button(ui, "Stop Protection", pal) {
                        let pw = if state.unlock_password.is_empty() {
                            None
                        } else {
                            Some(state.unlock_password.clone())
                        };
                        actions.push(BackstageAction::StopProtection { password: pw });
                        state.unlock_password.clear();
                    }
                });
            } else {
                muted_caption(ui, "Restrict edits to Read Only, Comments, Tracked Changes, or Forms (optional password).", pal);
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for (code, label) in [
                        ("readOnly", "Read Only"),
                        ("comments", "Comments Only"),
                        ("trackedChanges", "Tracked Changes"),
                        ("forms", "Forms"),
                    ] {
                        if ui.selectable_label(state.protect_mode == code, label).clicked() {
                            state.protect_mode = code.to_string();
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.protect_password)
                            .password(true)
                            .hint_text("Optional password…")
                            .desired_width(200.0),
                    );
                    if accent_button(ui, "Enforce Protection", pal) {
                        let pw = if state.protect_password.is_empty() {
                            None
                        } else {
                            Some(state.protect_password.clone())
                        };
                        actions.push(BackstageAction::EnforceProtection {
                            mode: state.protect_mode.clone(),
                            password: pw,
                        });
                        state.protect_password.clear();
                    }
                });
            }
        });

    ui.add_space(14.0);

    // 3. Document Inspector (`file.inspect`).
    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(1.0, pal.divider))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width((ui.available_width()).min(720.0));
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Inspect Document").size(13.5).strong().color(pal.ink));
                if ui.button("Run Inspector").clicked() {
                    actions.push(BackstageAction::InspectDocument);
                }
            });
            if let Some(report) = &state.inspect_report {
                let found = report.get("found").unwrap_or(report);
                let comments = found.get("comments").and_then(Value::as_u64).unwrap_or(0);
                let revisions = found.get("revisions").and_then(Value::as_u64).unwrap_or(0);
                let hidden = found.get("hiddenCount").and_then(Value::as_u64).unwrap_or(0);
                muted_caption(
                    ui,
                    &format!("Found: {comments} comment(s) · {revisions} revision(s) · {hidden} hidden text run(s)"),
                    pal,
                );
                ui.horizontal(|ui| {
                    if comments > 0 && ui.button("Remove Comments").clicked() {
                        actions.push(BackstageAction::RemoveInspected(vec!["comments".into()]));
                    }
                    if revisions > 0 && ui.button("Remove Revisions").clicked() {
                        actions.push(BackstageAction::RemoveInspected(vec!["revisions".into()]));
                    }
                    if ui.button("Remove Properties").clicked() {
                        actions.push(BackstageAction::RemoveInspected(vec!["properties".into()]));
                    }
                });
            } else {
                muted_caption(ui, "Scan for comments, tracked changes, personal properties, and hidden text.", pal);
            }
        });

    ui.add_space(14.0);

    // 3b. Manage Document / Recovery card.
    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(1.0, pal.divider))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width((ui.available_width()).min(720.0));
            ui.label(egui::RichText::new("Manage Document").size(13.5).strong().color(pal.ink));
            muted_caption(
                ui,
                "AutoSave recovery snapshots are stored under your Bharat Office config directory. Use Save a Copy before major edits.",
                pal,
            );
        });

    ui.add_space(14.0);

    // 4. Core Properties editor.
    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(1.0, pal.divider))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width((ui.available_width()).min(720.0));
            ui.label(egui::RichText::new("Document Properties").size(13.5).strong().color(pal.ink));
            ui.add_space(6.0);
            egui::Grid::new("bo-props-grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label("Title:");
                ui.add(egui::TextEdit::singleline(&mut state.prop_title).desired_width(360.0));
                ui.end_row();
                ui.label("Subject:");
                ui.add(egui::TextEdit::singleline(&mut state.prop_subject).desired_width(360.0));
                ui.end_row();
                ui.label("Author:");
                ui.add(egui::TextEdit::singleline(&mut state.prop_creator).desired_width(360.0));
                ui.end_row();
                ui.label("Keywords:");
                ui.add(egui::TextEdit::singleline(&mut state.prop_keywords).desired_width(360.0));
                ui.end_row();
                ui.label("Category:");
                ui.add(egui::TextEdit::singleline(&mut state.prop_category).desired_width(360.0));
                ui.end_row();
            });
            ui.add_space(8.0);
            if accent_button(ui, "Save Properties", pal) {
                actions.push(BackstageAction::ApplyProperties {
                    title: state.prop_title.clone(),
                    subject: state.prop_subject.clone(),
                    creator: state.prop_creator.clone(),
                    keywords: state.prop_keywords.clone(),
                    category: state.prop_category.clone(),
                });
            }
        });
}

fn info_tile(ui: &mut Ui, pal: &Palette, label: &str, value: &str) {
    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(1.0, pal.divider))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(label).size(10.0).color(pal.ink_muted));
                ui.label(egui::RichText::new(value).size(14.0).strong().color(pal.accent));
            });
        });
}

pub(crate) fn show_print_preview(
    ui: &mut Ui,
    pal: &Palette,
    ctx_data: &BackstageContext<'_>,
    session: &Session,
    state: &mut BackstageState,
    actions: &mut Vec<BackstageAction>,
) {
    section_header(
        ui,
        "Print Preview Studio",
        "Inspect final A4 pagination before exporting a print-ready vector PDF.",
        pal,
    );
    let total_pages = ctx_data.page_textures.len().max(1);
    if state.print_page >= total_pages {
        state.print_page = total_pages - 1;
    }

    let narrow = ui.available_width() < 640.0;
    let render_controls = |ui: &mut Ui, state: &mut BackstageState, actions: &mut Vec<BackstageAction>| {
        egui::Frame::NONE
            .fill(pal.card_alt)
            .stroke(Stroke::new(1.0, pal.divider))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_width(if narrow { ui.available_width().min(520.0) } else { 240.0 });
                ui.label(egui::RichText::new("Print Settings").size(13.0).strong().color(pal.ink));
                ui.add_space(6.0);
                let coming_soon = "Exports full document PDF (page range & copies coming soon).";
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Copies:").color(pal.ink_muted));
                    ui.add_enabled(false, egui::DragValue::new(&mut state.print_copies).range(1..=99))
                        .on_disabled_hover_text(coming_soon);
                });
                ui.add_space(6.0);
                ui.add_enabled(false, egui::Checkbox::new(&mut state.print_all_pages, "Print All Pages"))
                    .on_disabled_hover_text(coming_soon);
                if !state.print_all_pages {
                    ui.add_enabled(
                        false,
                        egui::TextEdit::singleline(&mut state.print_range)
                            .hint_text("e.g. 1-3, 5")
                            .desired_width(180.0),
                    )
                    .on_disabled_hover_text(coming_soon);
                    let parsed = parse_page_range(&state.print_range, total_pages);
                    if parsed.is_empty() {
                        muted_caption(ui, "Enter valid page numbers.", pal);
                    } else {
                        let list = parsed.iter().map(usize::to_string).collect::<Vec<_>>().join(", ");
                        muted_caption(ui, &format!("Selected pages: {list}"), pal);
                    }
                }
                ui.add_space(4.0);
                ui.label(egui::RichText::new(coming_soon).size(10.5).color(pal.saffron_text));
                ui.add_space(8.0);
                let sec = &session.doc.last_section;
                let orient = if sec.landscape { "Landscape" } else { "Portrait" };
                muted_caption(ui, &format!("Paper: {:.0} × {:.0} pt ({orient})", sec.page_w, sec.page_h), pal);
                muted_caption(
                    ui,
                    &format!(
                        "Margins (pt): T {:.0} · B {:.0} · L {:.0} · R {:.0}",
                        sec.margin_top, sec.margin_bottom, sec.margin_left, sec.margin_right
                    ),
                    pal,
                );
                ui.add_space(12.0);
                if accent_button(ui, "Export Full PDF…", pal) {
                    actions.push(BackstageAction::ExportPdf);
                }
                ui.add_space(6.0);
                muted_caption(ui, "Tip: Print the exported PDF with any OS/CUPS printer.", pal);
            });
    };

    let render_preview = |ui: &mut Ui, state: &mut BackstageState, max_preview_w: f32| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                if ui.add_enabled(state.print_page > 0, egui::Button::new("← Prev")).clicked() {
                    state.print_page -= 1;
                }
                ui.label(
                    egui::RichText::new(format!("Page {} of {total_pages}", state.print_page + 1))
                        .size(12.5)
                        .strong()
                        .color(pal.ink),
                );
                if ui.add_enabled(state.print_page + 1 < total_pages, egui::Button::new("Next →")).clicked() {
                    state.print_page += 1;
                }
            });
            ui.add_space(8.0);
            if let Some((size_pt, tex)) = ctx_data.page_textures.get(state.print_page) {
                let target_w = max_preview_w.clamp(180.0, 440.0);
                let scale = (target_w / size_pt.x.max(1.0)).min(580.0 / size_pt.y.max(1.0)).clamp(0.25, 1.4);
                let draw_size = *size_pt * scale;
                let (rect, _) = ui.allocate_exact_size(draw_size + Vec2::splat(16.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::same(8), pal.desk);
                let page_r = egui::Rect::from_center_size(rect.center(), draw_size);
                ui.painter().rect_filled(page_r.translate(Vec2::new(2.0, 3.0)), 0.0, Color32::from_black_alpha(38));
                ui.painter().image(
                    tex.id(),
                    page_r,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                ui.painter().rect_stroke(page_r, 0.0, Stroke::new(1.0, pal.border), egui::StrokeKind::Inside);
            } else {
                muted_caption(ui, "Preview will render when a document is open.", pal);
            }
        });
    };

    if narrow {
        ui.vertical(|ui| {
            render_controls(ui, state, actions);
            ui.add_space(14.0);
            let avail_w = ui.available_width() - 20.0;
            render_preview(ui, state, avail_w);
        });
    } else {
        ui.horizontal_top(|ui| {
            render_controls(ui, state, actions);
            ui.add_space(18.0);
            let avail_w = ui.available_width() - 20.0;
            render_preview(ui, state, avail_w);
        });
    }
}
