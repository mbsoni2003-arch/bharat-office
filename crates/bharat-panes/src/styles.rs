//! Right docked Styles & Style Inspector Pane with live typographic previews,
//! quick style creation, filter toggle, and Clear Formatting action.

use bharat_design::{Palette, muted_caption};
use egui::{Color32, CornerRadius, ScrollArea, Stroke, Ui, Vec2};
use serde_json::json;
use wordcraft_doc::props::TextColor;
use wordcraft_doc::styles::StyleKind;
use wordcraft_engine::Session;

use crate::{PaneAction, PaneState, pill_action_btn};

pub(crate) fn show_styles_body(
    ui: &mut Ui,
    pal: &Palette,
    session: &Session,
    state: &mut PaneState,
    actions: &mut Vec<PaneAction>,
) {
    // 1. Live Style Inspector summary card for caret position.
    let current_para = session.doc.para_at(&session.sel.focus);
    let current_style_id = current_para
        .and_then(|p| p.props.style.as_deref())
        .unwrap_or("Normal");
    let resolved_p = current_para
        .map(|p| session.doc.styles.resolve_para(&p.props))
        .unwrap_or_else(|| session.doc.styles.resolve_para(&Default::default()));
    let resolved_c = current_para
        .and_then(|p| p.runs.first())
        .map(|r| session.doc.styles.resolve_char(Some(current_style_id), &r.props))
        .unwrap_or_else(|| session.doc.styles.resolve_char(Some(current_style_id), &Default::default()));

    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(1.0, pal.divider))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("INSPECTOR").size(9.5).strong().color(pal.accent));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill_action_btn(ui, "Clear Format", false, pal) {
                        actions.push(PaneAction::Command {
                            id: "format.clear".into(),
                            params: json!({}),
                        });
                    }
                });
            });
            ui.label(egui::RichText::new(current_style_id).size(13.0).strong().color(pal.ink));
            let flags = [
                if resolved_c.bold { Some("Bold") } else { None },
                if resolved_c.italic { Some("Italic") } else { None },
                resolved_p.outline_level.filter(|l| *l < 9).map(|_| "Heading"),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            let summary = if flags.is_empty() {
                format!("{} · {:.0} pt", resolved_c.font, resolved_c.size)
            } else {
                format!("{} · {:.0} pt · {flags}", resolved_c.font, resolved_c.size)
            };
            muted_caption(ui, &summary, pal);
        });

    ui.add_space(6.0);

    // 2. Search filter & Gallery/All toggle chips.
    ui.add(
        egui::TextEdit::singleline(&mut state.style_filter)
            .hint_text("Filter styles…")
            .desired_width(f32::INFINITY),
    );
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if pill_action_btn(ui, "All", !state.style_quick_only, pal) {
            state.style_quick_only = false;
        }
        if pill_action_btn(ui, "Gallery", state.style_quick_only, pal) {
            state.style_quick_only = true;
        }
        if pill_action_btn(ui, "Update Match", false, pal) {
            actions.push(PaneAction::Command {
                id: "styles.updateToMatch".into(),
                params: json!({"style": current_style_id}),
            });
        }
    });
    ui.add_space(6.0);

    // 3. Scrollable live-preview style list.
    let filter_low = state.style_filter.trim().to_lowercase();
    let list_h = (ui.available_height() - 56.0).max(120.0);
    ScrollArea::vertical()
        .max_height(list_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut shown = 0usize;
            for st in &session.doc.styles.styles {
                if st.hidden {
                    continue;
                }
                if state.style_quick_only && !st.quick {
                    continue;
                }
                if !matches!(st.kind, StyleKind::Paragraph | StyleKind::Character) {
                    continue;
                }
                if !filter_low.is_empty()
                    && !st.name.to_lowercase().contains(&filter_low)
                    && !st.id.to_lowercase().contains(&filter_low)
                {
                    continue;
                }
                shown += 1;
                let active = st.id == current_style_id;
                let rc = session.doc.styles.resolve_char(Some(&st.id), &st.chr);
                let preview_color = match rc.color {
                    TextColor::Rgb(rgb) if !pal.is_dark => Color32::from_rgb(rgb.0, rgb.1, rgb.2),
                    _ => {
                        if active { pal.accent } else { pal.ink }
                    }
                };
                let mut rt = egui::RichText::new(&st.name)
                    .size(rc.size.clamp(11.0, 17.0))
                    .color(preview_color);
                if rc.bold {
                    rt = rt.strong();
                }
                if rc.italic {
                    rt = rt.italics();
                }
                let kind_badge = if st.kind == StyleKind::Paragraph { "¶" } else { "a" };
                let bg = if active { pal.accent_soft } else { pal.card_alt };
                let stroke = Stroke::new(if active { 1.4 } else { 1.0 }, if active { pal.accent } else { pal.divider });

                let resp = ui.add(
                    egui::Button::new(rt)
                        .fill(bg)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(ui.available_width(), 28.0)),
                );
                if active && pal.show_tricolour {
                    let mark = egui::Rect::from_min_max(
                        egui::Pos2::new(resp.rect.min.x + 1.0, resp.rect.min.y + 5.0),
                        egui::Pos2::new(resp.rect.min.x + 4.0, resp.rect.max.y - 5.0),
                    );
                    ui.painter().rect_filled(mark, CornerRadius::same(2), pal.saffron);
                }
                ui.painter().text(
                    egui::Pos2::new(resp.rect.max.x - 10.0, resp.rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    kind_badge,
                    egui::FontId::proportional(10.5),
                    pal.ink_muted,
                );
                if resp.clicked() {
                    actions.push(PaneAction::ApplyStyle(st.id.clone()));
                }
                ui.add_space(3.0);
            }
            if shown == 0 {
                muted_caption(ui, "No matching styles.", pal);
            }
        });

    ui.add_space(6.0);
    // 4. Quick custom style creator footer.
    ui.horizontal(|ui| {
        let st_resp = ui.add(
            egui::TextEdit::singleline(&mut state.new_style_name)
                .hint_text("New style name…")
                .desired_width((ui.available_width() - 62.0).max(80.0)),
        );
        let enter = st_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if pill_action_btn(ui, "Create", false, pal) || enter {
            let name = state.new_style_name.trim().to_string();
            if !name.is_empty() {
                actions.push(PaneAction::Command {
                    id: "styles.create".into(),
                    params: json!({"name": name, "basedOn": current_style_id, "fromSelection": true}),
                });
                state.new_style_name.clear();
            }
        }
    });
}
