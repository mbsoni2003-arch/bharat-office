//! Right docked Clipboard History Pane powered by `session.clip_history` (up to 24 items).

use bharat_design::{Palette, muted_caption};
use egui::{Color32, CornerRadius, ScrollArea, Stroke, Ui, Vec2};
use wordcraft_engine::Session;

use crate::{PaneAction, pill_action_btn};

pub(crate) fn show_clipboard_body(
    ui: &mut Ui,
    pal: &Palette,
    session: &Session,
    actions: &mut Vec<PaneAction>,
) {
    let items = session.clip_history.items();
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("{} of 24 items", items.len()))
                .size(11.0)
                .color(pal.ink_muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(!items.is_empty(), |ui| {
                if pill_action_btn(ui, "Clear All", false, pal) {
                    actions.push(PaneAction::ClearClips);
                }
                if pill_action_btn(ui, "Paste All", true, pal) {
                    actions.push(PaneAction::PasteAllClips);
                }
            });
        });
    });
    ui.add_space(6.0);

    if items.is_empty() {
        egui::Frame::NONE
            .fill(pal.card_alt)
            .stroke(Stroke::new(1.0, pal.divider))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new("Clipboard is empty").size(12.5).strong().color(pal.ink));
                ui.add_space(4.0);
                muted_caption(
                    ui,
                    "Use Ctrl+C or Ctrl+X on any text or object. Bharat Office collects up to 24 recent clips so you can re-paste them anytime.",
                    pal,
                );
            });
        return;
    }

    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for (idx, item) in items.iter().enumerate() {
            let preview = item.preview();
            let char_count = item.text.chars().count();
            let obj_count = item.text.matches(wordcraft_doc::para::OBJ).count();
            let meta = if obj_count > 0 {
                format!("{char_count} chars · {obj_count} object{}", if obj_count == 1 { "" } else { "s" })
            } else {
                format!("{char_count} char{}", if char_count == 1 { "" } else { "s" })
            };

            let frame = egui::Frame::NONE
                .fill(pal.card_alt)
                .stroke(Stroke::new(1.0, pal.divider))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(8));
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let clip_label = if preview.is_empty() { "(non-text object)" } else { &preview };
                    let paste_resp = ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(clip_label).size(11.8).color(pal.ink),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .wrap()
                            .min_size(Vec2::new((ui.available_width() - 28.0).max(80.0), 20.0)),
                        )
                        .on_hover_text("Click to paste at caret");
                    if paste_resp.clicked() {
                        actions.push(PaneAction::PasteClip(idx));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        let del_resp = ui
                            .add(
                                egui::Button::new(egui::RichText::new("×").size(13.0).color(pal.ink_muted))
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .min_size(Vec2::splat(20.0)),
                            )
                            .on_hover_text("Remove clip");
                        if del_resp.clicked() {
                            actions.push(PaneAction::RemoveClip(idx));
                        }
                    });
                });
                muted_caption(ui, &meta, pal);
            });
            ui.add_space(4.0);
        }
    });
}
