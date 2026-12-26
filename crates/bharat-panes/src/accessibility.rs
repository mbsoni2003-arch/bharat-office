//! Right docked Accessibility & Indic Script Readiness Pane:
//! - Live `file.accessibility` checker categorized into Errors / Warnings / Tips with click-to-jump
//! - Live Indian script detector over document text showing recommended Noto/Lohit fonts & active language

use bharat_design::{Palette, muted_caption};
use bharat_indic::SCHEDULED_LANGUAGES;
use egui::{Color32, CornerRadius, ScrollArea, Stroke, Ui};
use serde_json::{Value, json};
use wordcraft_doc::{Path, Pos, StoryRef};
use wordcraft_engine::Session;

use crate::{PaneAction, PaneState, pill_action_btn};

/// Summary of an Indian script detected in the active document text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptReport {
    pub script: &'static str,
    pub char_count: usize,
    pub sample_language: &'static str,
    pub recommended_fonts: &'static [&'static str],
    pub rtl: bool,
}

fn script_for_char(c: char) -> Option<&'static str> {
    match c as u32 {
        0x0900..=0x097F => Some("Devanagari"),
        0x0980..=0x09FF => Some("Bengali"),
        0x0A00..=0x0A7F => Some("Gurmukhi"),
        0x0A80..=0x0AFF => Some("Gujarati"),
        0x0B00..=0x0B7F => Some("Odia"),
        0x0B80..=0x0BFF => Some("Tamil"),
        0x0C00..=0x0C7F => Some("Telugu"),
        0x0C80..=0x0CFF => Some("Kannada"),
        0x0D00..=0x0D7F => Some("Malayalam"),
        0x0600..=0x06FF => Some("Perso-Arabic"),
        0xABC0..=0xABFF => Some("Meitei Mayek"),
        0x1C50..=0x1C7F => Some("Ol Chiki"),
        _ => None,
    }
}

/// Detect all Indic scripts present in `text` and attach recommended Noto/Lohit fonts.
pub fn detect_indian_scripts(text: &str) -> Vec<ScriptReport> {
    let mut counts: std::collections::BTreeMap<&'static str, usize> = std::collections::BTreeMap::new();
    for c in text.chars() {
        if let Some(script) = script_for_char(c) {
            *counts.entry(script).or_insert(0) += 1;
        }
    }
    counts
        .into_iter()
        .map(|(script, char_count)| {
            let meta = SCHEDULED_LANGUAGES
                .iter()
                .find(|l| l.script == script)
                .unwrap_or(&SCHEDULED_LANGUAGES[0]);
            ScriptReport {
                script,
                char_count,
                sample_language: meta.english,
                recommended_fonts: meta.preferred_fonts,
                rtl: meta.rtl,
            }
        })
        .collect()
}

fn parse_pos(val: &Value) -> Option<Pos> {
    let arr = val.get("path")?.as_array()?;
    let path_vec: Vec<u32> = arr.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect();
    if path_vec.is_empty() {
        return None;
    }
    let off = val.get("off").and_then(Value::as_u64).unwrap_or(0) as usize;
    Some(Pos::new(StoryRef::Body, Path(path_vec), off))
}

pub(crate) fn show_accessibility_body(
    ui: &mut Ui,
    pal: &Palette,
    session: &mut Session,
    state: &mut PaneState,
    cache_key: (u64, u64),
    actions: &mut Vec<PaneAction>,
) {
    if state.cached_access_key != cache_key {
        let findings = session.run("file.accessibility", &json!({})).ok();
        state.cached_access = findings
            .and_then(|v| {
                v.as_array()
                    .cloned()
                    .or_else(|| v.get("issues").and_then(Value::as_array).cloned())
                    .or_else(|| v.get("findings").and_then(Value::as_array).cloned())
            })
            .unwrap_or_default();
        state.cached_access_key = cache_key;
    }

    let body_text = session.doc.plain_text(StoryRef::Body);
    let scripts = detect_indian_scripts(&body_text);
    let rupee_count = body_text.matches('₹').count();

    let errors = state.cached_access.iter().filter(|f| f.get("kind").and_then(Value::as_str) == Some("error")).count();
    let warnings = state.cached_access.iter().filter(|f| f.get("kind").and_then(Value::as_str) == Some("warning")).count();
    let tips = state.cached_access.len().saturating_sub(errors + warnings);

    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        // 1. Indic Language & Script Readiness Card.
        egui::Frame::NONE
            .fill(pal.card_alt)
            .stroke(Stroke::new(1.0, pal.divider))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("INDIC READINESS").size(9.5).strong().color(pal.accent));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if pill_action_btn(ui, "Indic Tools", false, pal) {
                            actions.push(PaneAction::OpenIndicTools);
                        }
                    });
                });
                ui.label(
                    egui::RichText::new(format!("Active: {}", state.active_language_name))
                        .size(12.0)
                        .strong()
                        .color(pal.ink),
                );
                if rupee_count > 0 {
                    muted_caption(ui, &format!("{rupee_count} Rupee (₹) symbol{} detected", if rupee_count == 1 { "" } else { "s" }), pal);
                }
                ui.add_space(4.0);
                if scripts.is_empty() {
                    muted_caption(ui, "Latin script only. Ready for English (India) and bilingual Indic input.", pal);
                } else {
                    for s in &scripts {
                        let rtl_tag = if s.rtl { " · RTL" } else { "" };
                        ui.label(
                            egui::RichText::new(format!("{} ({} chars{rtl_tag})", s.script, s.char_count))
                                .size(11.4)
                                .strong()
                                .color(pal.green),
                        );
                        muted_caption(ui, &format!("Recommended: {}", s.recommended_fonts.join(", ")), pal);
                    }
                }
            });

        ui.add_space(8.0);

        // 2. Accessibility Summary Bar.
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("ACCESSIBILITY").size(9.5).strong().color(pal.ink_muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_action_btn(ui, "Re-check", false, pal) {
                    state.cached_access_key = (u64::MAX, u64::MAX);
                }
            });
        });
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            count_chip(ui, &format!("{errors} Errors"), if errors > 0 { pal.danger } else { pal.green });
            count_chip(ui, &format!("{warnings} Warn"), if warnings > 0 { pal.saffron } else { pal.green });
            count_chip(ui, &format!("{tips} Tips"), pal.accent);
        });
        ui.add_space(6.0);

        if state.cached_access.is_empty() {
            egui::Frame::NONE
                .fill(pal.card_alt)
                .stroke(Stroke::new(1.0, pal.green))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new("No accessibility issues found!").size(12.0).strong().color(pal.green));
                });
            return;
        }

        for finding in &state.cached_access {
            let kind = finding.get("kind").and_then(Value::as_str).unwrap_or("tip");
            let rule = finding.get("rule").and_then(Value::as_str).unwrap_or("check");
            let issue = finding.get("issue").and_then(Value::as_str).unwrap_or("Issue");
            let fix = finding.get("fix").and_then(Value::as_str).unwrap_or("");
            let accent = match kind {
                "error" => pal.danger,
                "warning" => pal.saffron,
                _ => pal.accent,
            };
            let pos = finding.get("pos").and_then(parse_pos);

            egui::Frame::NONE
                .fill(pal.card_alt)
                .stroke(Stroke::new(1.0, accent))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(egui::Margin::same(7))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(kind.to_uppercase()).size(9.5).strong().color(accent));
                        ui.label(egui::RichText::new(rule).size(9.5).color(pal.ink_muted));
                        if let Some(p) = pos {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if pill_action_btn(ui, "Jump", false, pal) {
                                    actions.push(PaneAction::JumpTo { pos: p, page_hint: None });
                                }
                            });
                        }
                    });
                    ui.label(egui::RichText::new(issue).size(11.4).color(pal.ink));
                    if !fix.is_empty() {
                        muted_caption(ui, fix, pal);
                    }
                });
            ui.add_space(4.0);
        }
    });
}

fn count_chip(ui: &mut Ui, text: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 32);
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(10.5).strong().color(color));
        });
}
