//! **bharat-dialogs** — clean, decoupled MS Office–style dialog suite for **Bharat Office**.
//!
//! Each dialog returns a [`DialogCommand`] (a WordCraft command id + JSON params) so the
//! host app simply executes `run_cmd(cmd.id, cmd.params)`.

use bharat_design::{Palette, accent_button, section_header};
use egui::{Align2, Color32, CornerRadius, Sense, Stroke, StrokeKind, Vec2};
use serde_json::{Value, json};

/// Which Office dialog is currently open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogKind {
    #[default]
    None,
    FindReplace,
    Font,
    Paragraph,
    PageSetup,
    WordCount,
    InsertTable,
}

/// Command emitted by a dialog button click.
#[derive(Clone, Debug)]
pub struct DialogCommand {
    pub id: &'static str,
    pub params: Value,
    pub close_dialog: bool,
}

/// Persistent scratch state for all Office dialogs.
#[derive(Clone, Debug)]
pub struct DialogState {
    pub kind: DialogKind,
    // Find & Replace
    pub find_text: String,
    pub replace_text: String,
    pub match_case: bool,
    // Font dialog
    pub font_family: String,
    pub font_size: f32,
    pub font_bold: bool,
    pub font_italic: bool,
    pub font_underline: bool,
    pub font_color_hex: String,
    // Paragraph dialog
    pub para_align: &'static str,
    pub line_spacing: f32,
    pub space_before: f32,
    pub space_after: f32,
    // Page Setup (A4 default — standard across India!)
    pub paper_size: &'static str,
    pub orientation: &'static str,
    pub margin_preset: &'static str,
    // Insert Table Grid Picker
    pub table_rows: usize,
    pub table_cols: usize,
}

impl Default for DialogState {
    fn default() -> Self {
        Self {
            kind: DialogKind::None,
            find_text: String::new(),
            replace_text: String::new(),
            match_case: false,
            font_family: "Noto Sans".into(),
            font_size: 11.0,
            font_bold: false,
            font_italic: false,
            font_underline: false,
            font_color_hex: "131C2E".into(),
            para_align: "left",
            line_spacing: 1.15,
            space_before: 0.0,
            space_after: 6.0,
            paper_size: "a4",
            orientation: "portrait",
            margin_preset: "normal",
            table_rows: 3,
            table_cols: 3,
        }
    }
}

/// Live document statistics displayed in the Word Count dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DocStats {
    pub pages: usize,
    pub words: usize,
    pub chars_with_spaces: usize,
    pub chars_no_spaces: usize,
    pub paragraphs: usize,
}

impl DocStats {
    pub fn from_text(text: &str, pages: usize) -> Self {
        let words = text.split_whitespace().count();
        let chars_with_spaces = text.chars().count();
        let chars_no_spaces = text.chars().filter(|c| !c.is_whitespace()).count();
        let paragraphs = text.lines().filter(|l| !l.trim().is_empty()).count().max(1);
        Self { pages: pages.max(1), words, chars_with_spaces, chars_no_spaces, paragraphs }
    }

    pub fn reading_minutes(self) -> usize {
        (self.words / 220).max(usize::from(self.words > 0))
    }
}

const FONT_FAMILIES: &[&str] = &[
    "Noto Sans",
    "Noto Serif",
    "Noto Sans Devanagari",
    "Noto Sans Tamil",
    "Noto Sans Bengali",
    "Noto Sans Telugu",
    "Noto Sans Gujarati",
    "Liberation Sans",
    "Liberation Serif",
    "Inter",
    "Georgia",
    "Times New Roman",
];

const COLOR_SWATCHES: &[(&str, &str, [u8; 3])] = &[
    ("Ink", "131C2E", [0x13, 0x1C, 0x2E]),
    ("Ashoka Navy", "000080", [0x00, 0x00, 0x80]),
    ("Word Blue", "185ABD", [0x18, 0x5A, 0xBD]),
    ("Saffron", "E8710A", [0xE8, 0x71, 0x0A]),
    ("India Green", "138808", [0x13, 0x88, 0x08]),
    ("Crimson", "B91C1C", [0xB9, 0x1C, 0x1C]),
    ("Slate", "475569", [0x47, 0x55, 0x69]),
];

/// Build all commands emitted by clicking "Apply Font" in the Font dialog.
pub fn font_apply_commands(state: &DialogState) -> Vec<DialogCommand> {
    vec![
        DialogCommand {
            id: "format.font",
            params: json!({"name": state.font_family}),
            close_dialog: false,
        },
        DialogCommand {
            id: "format.size",
            params: json!({"size": state.font_size}),
            close_dialog: false,
        },
        DialogCommand {
            id: "format.bold",
            params: json!({"value": state.font_bold}),
            close_dialog: false,
        },
        DialogCommand {
            id: "format.italic",
            params: json!({"value": state.font_italic}),
            close_dialog: false,
        },
        DialogCommand {
            id: "format.underline",
            params: json!({"value": state.font_underline}),
            close_dialog: false,
        },
        DialogCommand {
            id: "format.color",
            params: json!({"color": state.font_color_hex}),
            close_dialog: true,
        },
    ]
}

/// Build all commands emitted by clicking "Apply Paragraph" in the Paragraph dialog.
pub fn paragraph_apply_commands(state: &DialogState) -> Vec<DialogCommand> {
    vec![
        DialogCommand {
            id: "para.align",
            params: json!({"value": state.para_align}),
            close_dialog: false,
        },
        DialogCommand {
            id: "para.lineSpacing",
            params: json!({"value": state.line_spacing}),
            close_dialog: false,
        },
        DialogCommand {
            id: "para.spacing",
            params: json!({"before": state.space_before, "after": state.space_after}),
            close_dialog: true,
        },
    ]
}

/// Build all commands emitted by clicking "Apply Page Setup" in the Page Setup dialog.
pub fn page_setup_apply_commands(state: &DialogState) -> Vec<DialogCommand> {
    vec![
        DialogCommand {
            id: "layout.size",
            params: json!({"name": state.paper_size}),
            close_dialog: false,
        },
        DialogCommand {
            id: "layout.orientation",
            params: json!({"value": state.orientation}),
            close_dialog: false,
        },
        DialogCommand {
            id: "layout.margins",
            params: json!({"preset": state.margin_preset}),
            close_dialog: true,
        },
    ]
}

/// Render the currently active dialog (if any) and return the first triggered command.
/// Prefer [`show_active_dialog_cmds`] so multi-command dialogs (Font, Paragraph, Page Setup)
/// apply all selected fields.
pub fn show_active_dialog(state: &mut DialogState, stats: DocStats, ctx: &egui::Context, pal: &Palette) -> Option<DialogCommand> {
    show_active_dialog_cmds(state, stats, ctx, pal).into_iter().next()
}

/// Render the currently active dialog (if any) and return all commands triggered by the user.
pub fn show_active_dialog_cmds(state: &mut DialogState, stats: DocStats, ctx: &egui::Context, pal: &Palette) -> Vec<DialogCommand> {
    let mut cmds = Vec::new();
    let mut open = true;
    let mut close_req = false;
    let last_kind_id = egui::Id::unique("bo-dialog-last-kind");
    let prev_kind = ctx.data(|d| d.get_temp::<DialogKind>(last_kind_id)).unwrap_or(DialogKind::None);
    let just_opened = prev_kind != state.kind;
    ctx.data_mut(|d| d.insert_temp(last_kind_id, state.kind));
    if state.kind != DialogKind::None && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        open = false;
    }
    match state.kind {
        DialogKind::None => return cmds,
        DialogKind::FindReplace => {
            egui::Window::new("Find and Replace")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .fixed_size(Vec2::new(430.0, 224.0))
                .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 110.0))
                .show(ctx, |ui| {
                    ui.label("Find what:");
                    let find_resp = ui.add(egui::TextEdit::singleline(&mut state.find_text).desired_width(f32::INFINITY));
                    if just_opened {
                        find_resp.request_focus();
                    }
                    ui.add_space(6.0);
                    ui.label("Replace with:");
                    let replace_resp = ui.add(egui::TextEdit::singleline(&mut state.replace_text).desired_width(f32::INFINITY));
                    let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter))
                        && (find_resp.has_focus() || find_resp.lost_focus() || replace_resp.has_focus() || replace_resp.lost_focus());
                    ui.checkbox(&mut state.match_case, "Match case");
                    ui.add_space(10.0);
                    let can_find = !state.find_text.is_empty();
                    ui.horizontal(|ui| {
                        let find_btn = ui.add_enabled(
                            can_find,
                            egui::Button::new(egui::RichText::new("Find Next").size(12.5).strong().color(pal.accent_ink))
                                .fill(pal.accent)
                                .corner_radius(CornerRadius::same(7))
                                .min_size(Vec2::new(0.0, 30.0)),
                        );
                        if (find_btn.clicked() || enter_pressed) && can_find {
                            cmds.push(DialogCommand {
                                id: "edit.find",
                                params: json!({"text": state.find_text, "matchCase": state.match_case}),
                                close_dialog: false,
                            });
                        }
                        if ui.add_enabled(can_find, egui::Button::new("Replace")).clicked() {
                            cmds.push(DialogCommand {
                                id: "edit.replace",
                                params: json!({"text": state.find_text, "with": state.replace_text, "matchCase": state.match_case}),
                                close_dialog: false,
                            });
                        }
                        if ui.add_enabled(can_find, egui::Button::new("Replace All")).clicked() {
                            cmds.push(DialogCommand {
                                id: "edit.replaceAll",
                                params: json!({"text": state.find_text, "with": state.replace_text, "matchCase": state.match_case}),
                                close_dialog: false,
                            });
                        }
                        if ui.button("Close").clicked() {
                            close_req = true;
                        }
                    });
                });
        }
        DialogKind::Font => {
            egui::Window::new("Font")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .fixed_size(Vec2::new(460.0, 320.0))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    section_header(ui, "Typography", "Choose Latin or Indic font families and styling.", pal);
                    egui::ComboBox::from_label("Font family")
                        .selected_text(&state.font_family)
                        .show_ui(ui, |ui| {
                            for f in FONT_FAMILIES {
                                if ui.selectable_label(state.font_family == *f, *f).clicked() {
                                    state.font_family = (*f).to_string();
                                }
                            }
                        });
                    ui.add(egui::Slider::new(&mut state.font_size, 8.0..=72.0).text("Size (pt)"));
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut state.font_bold, "Bold");
                        ui.checkbox(&mut state.font_italic, "Italic");
                        ui.checkbox(&mut state.font_underline, "Underline");
                    });
                    ui.add_space(6.0);
                    ui.label("Font color:");
                    ui.horizontal(|ui| {
                        for (name, hex, [r, g, b]) in COLOR_SWATCHES {
                            let c = Color32::from_rgb(*r, *g, *b);
                            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                            if resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            ui.painter().rect_filled(rect, CornerRadius::same(5), c);
                            if state.font_color_hex == *hex {
                                ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(2.0, pal.saffron), StrokeKind::Outside);
                            } else {
                                ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0, pal.border), StrokeKind::Inside);
                            }
                            if resp.on_hover_text(*name).clicked() {
                                state.font_color_hex = (*hex).to_string();
                            }
                        }
                    });
                    ui.add_space(12.0);
                    let enter_ok = !just_opened && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        if accent_button(ui, "Apply Font", pal) || enter_ok {
                            cmds.extend(font_apply_commands(state));
                        }
                        if ui.button("Cancel").clicked() {
                            close_req = true;
                        }
                    });
                });
        }
        DialogKind::Paragraph => {
            egui::Window::new("Paragraph")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .fixed_size(Vec2::new(420.0, 270.0))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    section_header(ui, "Alignment & Spacing", "Fine-tune paragraph rhythm.", pal);
                    ui.horizontal(|ui| {
                        for (id, lbl) in [("left", "Left"), ("center", "Center"), ("right", "Right"), ("justify", "Justify")] {
                            if ui.selectable_label(state.para_align == id, lbl).clicked() {
                                state.para_align = id;
                            }
                        }
                    });
                    ui.add(egui::Slider::new(&mut state.line_spacing, 1.0..=3.0).text("Line spacing (×)"));
                    ui.add(egui::Slider::new(&mut state.space_before, 0.0..=36.0).text("Before (pt)"));
                    ui.add(egui::Slider::new(&mut state.space_after, 0.0..=36.0).text("After (pt)"));
                    ui.add_space(10.0);
                    let enter_ok = !just_opened && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        if accent_button(ui, "Apply Paragraph", pal) || enter_ok {
                            cmds.extend(paragraph_apply_commands(state));
                        }
                        if ui.button("Cancel").clicked() {
                            close_req = true;
                        }
                    });
                });
        }
        DialogKind::PageSetup => {
            egui::Window::new("Page Setup")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .fixed_size(Vec2::new(430.0, 270.0))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    section_header(ui, "Paper & Margins", "Defaults to A4 — standard across India.", pal);
                    ui.label("Paper size:");
                    ui.horizontal(|ui| {
                        for (id, lbl) in [("a4", "A4 (India Standard)"), ("legal", "Legal"), ("letter", "Letter")] {
                            if ui.selectable_label(state.paper_size == id, lbl).clicked() {
                                state.paper_size = id;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.label("Orientation:");
                    ui.horizontal(|ui| {
                        for (id, lbl) in [("portrait", "Portrait"), ("landscape", "Landscape")] {
                            if ui.selectable_label(state.orientation == id, lbl).clicked() {
                                state.orientation = id;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.label("Margins:");
                    ui.horizontal(|ui| {
                        for (id, lbl) in [("normal", "Normal"), ("narrow", "Narrow"), ("wide", "Wide")] {
                            if ui.selectable_label(state.margin_preset == id, lbl).clicked() {
                                state.margin_preset = id;
                            }
                        }
                    });
                    ui.add_space(12.0);
                    let enter_ok = !just_opened && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        if accent_button(ui, "Apply Page Setup", pal) || enter_ok {
                            cmds.extend(page_setup_apply_commands(state));
                        }
                        if ui.button("Cancel").clicked() {
                            close_req = true;
                        }
                    });
                });
        }
        DialogKind::WordCount => {
            egui::Window::new("Word Count")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .fixed_size(Vec2::new(340.0, 240.0))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    section_header(ui, "Document Statistics", "", pal);
                    for (k, v) in [
                        ("Pages", stats.pages.to_string()),
                        ("Words", stats.words.to_string()),
                        ("Characters (with spaces)", stats.chars_with_spaces.to_string()),
                        ("Characters (no spaces)", stats.chars_no_spaces.to_string()),
                        ("Paragraphs", stats.paragraphs.to_string()),
                        ("Est. reading time", format!("{} min", stats.reading_minutes())),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(k).color(pal.ink_muted));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new(v).strong().color(pal.ink));
                            });
                        });
                    }
                    ui.add_space(8.0);
                    if ui.button("Close").clicked() || (!just_opened && ctx.input(|i| i.key_pressed(egui::Key::Enter))) {
                        close_req = true;
                    }
                });
        }
        DialogKind::InsertTable => {
            egui::Window::new("Insert Table")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .fixed_size(Vec2::new(260.0, 290.0))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(egui::RichText::new(format!("{} × {} Table", state.table_rows, state.table_cols)).strong().color(pal.accent));
                    ui.add_space(6.0);
                    for r in 1..=8usize {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            for c in 1..=8usize {
                                let filled = r <= state.table_rows && c <= state.table_cols;
                                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                if resp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    state.table_rows = r;
                                    state.table_cols = c;
                                }
                                ui.painter().rect_filled(rect, CornerRadius::same(3), if filled { pal.accent_soft } else { pal.card_alt });
                                ui.painter().rect_stroke(
                                    rect,
                                    CornerRadius::same(3),
                                    Stroke::new(1.0, if filled { pal.accent } else { pal.border }),
                                    StrokeKind::Inside,
                                );
                                if resp.clicked() {
                                    cmds.push(DialogCommand {
                                        id: "insert.table",
                                        params: json!({"rows": r, "cols": c}),
                                        close_dialog: true,
                                    });
                                }
                            }
                        });
                    }
                });
        }
    }

    if !open || close_req || cmds.iter().any(|c| c.close_dialog) {
        state.kind = DialogKind::None;
    }
    cmds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_stats_counts_accurately() {
        let s = DocStats::from_text("Namaste Bharat Office.\n\nSecond paragraph here.", 2);
        assert_eq!(s.pages, 2);
        assert_eq!(s.words, 6);
        assert_eq!(s.paragraphs, 2);
        assert_eq!(s.reading_minutes(), 1);
    }

    #[test]
    fn page_setup_defaults_to_a4_for_india() {
        let d = DialogState::default();
        assert_eq!(d.paper_size, "a4");
        assert_eq!(d.orientation, "portrait");
    }

    #[test]
    fn apply_builders_emit_all_dialog_fields() {
        let d = DialogState {
            font_family: "Inter".into(),
            font_size: 14.0,
            font_bold: true,
            font_italic: true,
            font_underline: false,
            font_color_hex: "000080".into(),
            para_align: "justify",
            line_spacing: 1.5,
            space_before: 4.0,
            space_after: 8.0,
            paper_size: "legal",
            orientation: "landscape",
            margin_preset: "narrow",
            ..Default::default()
        };

        let font_cmds = font_apply_commands(&d);
        assert_eq!(font_cmds.len(), 6);
        assert_eq!(font_cmds[0].id, "format.font");
        assert_eq!(font_cmds[0].params["name"], "Inter");
        assert_eq!(font_cmds[2].params["value"], true);
        assert_eq!(font_cmds[5].params["color"], "000080");
        assert!(font_cmds.last().unwrap().close_dialog);

        let para_cmds = paragraph_apply_commands(&d);
        assert_eq!(para_cmds.len(), 3);
        assert_eq!(para_cmds[0].id, "para.align");
        assert_eq!(para_cmds[0].params["value"], "justify");
        assert_eq!(para_cmds[1].id, "para.lineSpacing");
        assert_eq!(para_cmds[1].params["value"], 1.5);
        assert_eq!(para_cmds[2].id, "para.spacing");

        let page_cmds = page_setup_apply_commands(&d);
        assert_eq!(page_cmds.len(), 3);
        assert_eq!(page_cmds[0].id, "layout.size");
        assert_eq!(page_cmds[0].params["name"], "legal");
        assert_eq!(page_cmds[1].id, "layout.orientation");
        assert_eq!(page_cmds[1].params["value"], "landscape");
        assert_eq!(page_cmds[2].id, "layout.margins");
        assert_eq!(page_cmds[2].params["preset"], "narrow");
    }
}
