//! Options (Themes, ONLYOFFICE x2t Engine + binary path picker, Default Indic language)
//! and About & Licenses pages.

use bharat_design::{BharatTheme, Palette, muted_caption, section_header, theme_swatch_card};
use bharat_indic::{SCHEDULED_LANGUAGES, detect_installed_font};
use egui::{CornerRadius, Stroke, Ui};
use wordcraft_engine::io::oo;

use crate::{BackstageAction, BackstageContext, BackstageState};

pub(crate) fn show_options(
    ui: &mut Ui,
    pal: &Palette,
    ctx_data: &BackstageContext<'_>,
    state: &mut BackstageState,
    actions: &mut Vec<BackstageAction>,
) {
    section_header(
        ui,
        "Options — Themes, Engine & Indic",
        "Customize Bharat Office's Tricolour look, ONLYOFFICE x2t sidecar path, and default language.",
        pal,
    );

    // 1. Themes grid.
    ui.label(egui::RichText::new("Visual Theme").size(13.5).strong().color(pal.ink));
    ui.add_space(4.0);
    for preset in BharatTheme::ALL {
        if theme_swatch_card(ui, preset, ctx_data.theme == preset, pal) {
            actions.push(BackstageAction::SelectTheme(preset));
        }
        ui.add_space(4.0);
    }

    ui.add_space(14.0);
    ui.separator();
    ui.add_space(8.0);

    // 2. Document Processing Engine + custom x2t path picker.
    ui.label(egui::RichText::new("Document Processing Engine").size(13.5).strong().color(pal.ink));
    let st = oo::status();
    muted_caption(
        ui,
        &if st.available {
            format!("ONLYOFFICE x2t sidecar ready · Mode: {}", st.mode.label())
        } else {
            format!("Running Native Rust (x2t binary not found) · Mode: {}", st.mode.label())
        },
        pal,
    );
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        for m in oo::ProcessingEngine::ALL {
            if ui.selectable_label(oo::mode() == m, m.label()).clicked() {
                actions.push(BackstageAction::SetEngineMode(m.code().to_string()));
            }
        }
    });
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label("x2t Path:");
        ui.add(
            egui::TextEdit::singleline(&mut state.x2t_path_draft)
                .hint_text("Optional path to ONLYOFFICE x2t binary…")
                .desired_width(280.0),
        );
        if ui.button("Browse…").clicked()
            && let Some(p) = rfd::FileDialog::new().pick_file()
        {
            state.x2t_path_draft = p.to_string_lossy().to_string();
        }
        if ui.button("Apply").clicked() {
            let trimmed = state.x2t_path_draft.trim().to_string();
            actions.push(BackstageAction::SetX2tPath(if trimmed.is_empty() { None } else { Some(trimmed) }));
        }
        if !state.x2t_path_draft.is_empty() && ui.button("Clear").clicked() {
            state.x2t_path_draft.clear();
            actions.push(BackstageAction::SetX2tPath(None));
        }
    });
    if state.x2t_path_draft.trim() != ctx_data.x2t_path.unwrap_or("").trim() {
        ui.label(
            egui::RichText::new("Unsaved path change — click Apply to activate.")
                .size(11.0)
                .color(pal.saffron_text),
        );
    }

    ui.add_space(14.0);
    ui.separator();
    ui.add_space(8.0);

    // 3. Default Indic language selector.
    ui.label(egui::RichText::new("Default Document Language").size(13.5).strong().color(pal.ink));
    ui.add_space(4.0);
    let selected = SCHEDULED_LANGUAGES
        .get(ctx_data.language_index)
        .unwrap_or(&SCHEDULED_LANGUAGES[0]);
    egui::ComboBox::from_id_salt("bo-bs-lang")
        .selected_text(format!("{} — {} ({})", selected.english, selected.native, selected.bcp47))
        .width(340.0)
        .show_ui(ui, |ui| {
            for (idx, lang) in SCHEDULED_LANGUAGES.iter().enumerate() {
                let tag = if detect_installed_font(lang.preferred_fonts).is_some() {
                    "✓"
                } else {
                    "○"
                };
                if ui
                    .selectable_label(
                        ctx_data.language_index == idx,
                        format!("{tag} {} — {} ({})", lang.english, lang.native, lang.script),
                    )
                    .clicked()
                {
                    actions.push(BackstageAction::SetLanguageIndex(idx));
                }
            }
        });
}

pub(crate) fn show_about(ui: &mut Ui, pal: &Palette) {
    section_header(
        ui,
        "About Bharat Office",
        "Sovereign Indian-first MS Office–style productivity suite.",
        pal,
    );
    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(1.0, pal.divider))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width((ui.available_width()).min(720.0));
            ui.label(egui::RichText::new("Architecture & Crates").size(13.5).strong().color(pal.accent));
            ui.add_space(4.0);
            ui.label("• Design System: bharat-design (Tricolour stripe, Ashoka Navy, Chakra emblem, 8 WCAG AA themes)");
            ui.label("• Productivity UI: bharat-icons, bharat-ribbon (14+7 tabs), bharat-panes (5 panes), bharat-dialogs, bharat-backstage");
            ui.label("• Indian Stack: bharat-indic (22 Scheduled Languages, ₹, GST, phonetic Hindi), bharat-templates (12 A4 templates)");
            ui.label("• Core Engine: WordCraft pure-Rust editing, layout, rendering & OOXML engine (MIT OR Apache-2.0)");
            ui.label("• Optional Sidecar: ONLYOFFICE x2t converter (AGPL-3.0-only external subprocess — never linked)");
            ui.add_space(10.0);
            let st = oo::status();
            ui.label(
                egui::RichText::new(format!(
                    "x2t sidecar status: {} ({})",
                    if st.available { "Available & ready" } else { "Not installed — running Native Rust" },
                    st.mode.label()
                ))
                .size(12.0)
                .color(if st.available { pal.green } else { pal.ink_muted }),
            );
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Key Shortcuts").size(13.0).strong().color(pal.accent));
            muted_caption(ui, "Alt+Q: Tell Me   ·   Ctrl+K: Insert Link   ·   Ctrl+F: Navigation Pane   ·   Ctrl+H: Find & Replace   ·   F10: KeyTips   ·   Ctrl+Wheel: Zoom", pal);
        });
}
