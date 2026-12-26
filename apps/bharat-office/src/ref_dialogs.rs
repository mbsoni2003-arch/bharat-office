//! Native themed modals backing **References** tab buttons that need user input:
//! - **Insert Caption** (`references.caption`) + nested `New Label…` & `Numbering…` sub-dialogs
//! - **Cross-reference** (`insert.crossReference` — lists real headings, bookmarks, figures, tables, equations)
//! - **Mark Index Entry** (`references.markEntry` + `references.index`)
//! - **Mark Citation / Table of Authorities** (`references.markCitation` + `references.tableOfAuthorities`)
//! - **Footnote and Endnote** (`references.notes` + `references.noteOptions` + `references.convertNotes`)

use bharat_design::{Palette, accent_button, section_header};
use egui::{Align2, CornerRadius, Id, Key, RichText, ScrollArea, Stroke, StrokeKind, TextEdit, Vec2};
use serde_json::{Value, json};
use wordcraft_doc::para::InlineObject;
use wordcraft_doc::props::CharProps;
use wordcraft_doc::{Pos, StoryRef};
use wordcraft_engine::Session;

const CAPTION_BUILTIN_LABELS: &[&str] = &["Figure", "Table", "Equation"];
const CAPTION_POSITIONS: &[(&str, &str)] = &[
    ("below", "Below selected item"),
    ("above", "Above selected item"),
];
const CAPTION_FORMATS: &[(&str, &str)] = &[
    ("ARABIC", "1, 2, 3, ..."),
    ("alphabetic", "a, b, c, ..."),
    ("ALPHABETIC", "A, B, C, ..."),
    ("roman", "i, ii, iii, ..."),
    ("ROMAN", "I, II, III, ..."),
];
const CAPTION_SEPARATORS: &[(&str, &str)] = &[
    ("-", "- (hyphen)"),
    (".", ". (period)"),
    (":", ": (colon)"),
    ("\u{2014}", "— (em dash)"),
    ("\u{2013}", "– (en dash)"),
];

const XREF_KINDS: &[(&str, &str)] = &[
    ("heading", "Heading"),
    ("bookmark", "Bookmark"),
    ("figure", "Figure"),
    ("table", "Table"),
    ("equation", "Equation"),
];

const XREF_SHOW: &[(&str, &str)] = &[
    ("text", "Full text / label"),
    ("page", "Page number"),
    ("number", "Number only"),
    ("aboveBelow", "Above / below"),
];

/// All 8 Microsoft Word 2007 Table of Authorities categories.
pub const TOA_CATEGORIES: &[&str] = &[
    "Cases",
    "Statutes",
    "Other Authorities",
    "Rules",
    "Treatises",
    "Regulations",
    "Constitutional Provisions",
    "All",
];

const NOTE_NUM_FORMATS: &[(&str, &str)] = &[
    ("decimal", "1, 2, 3, ..."),
    ("lowerRoman", "i, ii, iii, ..."),
    ("upperRoman", "I, II, III, ..."),
    ("lowerLetter", "a, b, c, ..."),
    ("upperLetter", "A, B, C, ..."),
    ("chicago", "*, †, ‡, §, ..."),
];

const FOOTNOTE_POSITIONS: &[(&str, &str)] = &[
    ("pageBottom", "Bottom of page"),
    ("beneathText", "Below text"),
];

const ENDNOTE_POSITIONS: &[(&str, &str)] = &[
    ("docEnd", "End of document"),
    ("sectEnd", "End of section"),
];

const NOTE_RESTARTS: &[(&str, &str)] = &[
    ("continuous", "Continuous"),
    ("eachSect", "Restart each section"),
    ("eachPage", "Restart each page"),
];

const NOTE_SCOPES: &[(&str, &str)] = &[
    ("document", "Whole document"),
    ("section", "This section"),
];

/// Radio selection for Mark Index Entry › Options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IndexEntryOption {
    CrossReference,
    #[default]
    CurrentPage,
    PageRangeBookmark,
}

/// Radio selection for Footnote & Endnote › Convert… sub-dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoteConvertMode {
    #[default]
    FootnotesToEndnotes,
    EndnotesToFootnotes,
    SwapAll,
}

#[derive(Clone, Debug)]
pub struct RefDialogsState {
    // ── Caption (plus backward-compatible fields) ───────────────────────
    pub cap_label: usize,
    pub cap_custom_label: String,
    pub cap_custom_labels: Vec<String>,
    pub cap_text: String,
    pub cap_pos: usize,
    pub cap_fmt: usize,
    pub cap_exclude_label: bool,
    pub cap_include_chapter: bool,
    pub cap_chapter_level: u8,
    pub cap_separator: usize,
    pub cap_new_label_open: bool,
    pub cap_new_label_draft: String,
    pub cap_numbering_open: bool,
    pub cap_feedback: String,

    // ── Cross-reference ─────────────────────────────────────────────────
    pub xref_kind: usize,
    pub xref_show: usize,
    pub xref_target: String,
    pub xref_feedback: String,

    // ── Index entry ─────────────────────────────────────────────────────
    pub idx_entry: String,
    pub idx_subentry: String,
    pub idx_option: IndexEntryOption,
    pub idx_xref: String,
    pub idx_bookmark: String,
    pub idx_bold: bool,
    pub idx_italic: bool,
    pub idx_mark_all: bool,
    pub idx_feedback: String,

    // ── Table of Authorities citation ───────────────────────────────────
    pub toa_entry: String,
    pub toa_short_citation: String,
    pub toa_category: usize,
    pub toa_feedback: String,

    // ── Footnote and Endnote options & converter ────────────────────────
    pub notes_loaded: bool,
    pub notes_kind_endnote: bool,
    pub notes_fn_pos: usize,
    pub notes_en_pos: usize,
    pub notes_fmt_idx: usize,
    pub notes_custom_mark: String,
    pub notes_start_at: u32,
    pub notes_restart_idx: usize,
    pub notes_scope_idx: usize,
    pub notes_convert_open: bool,
    pub notes_convert_mode: NoteConvertMode,
    pub notes_feedback: String,
}

impl Default for RefDialogsState {
    fn default() -> Self {
        Self {
            cap_label: 0,
            cap_custom_label: String::new(),
            cap_custom_labels: Vec::new(),
            cap_text: String::new(),
            cap_pos: 0,
            cap_fmt: 0,
            cap_exclude_label: false,
            cap_include_chapter: false,
            cap_chapter_level: 1,
            cap_separator: 0,
            cap_new_label_open: false,
            cap_new_label_draft: String::new(),
            cap_numbering_open: false,
            cap_feedback: String::new(),

            xref_kind: 0,
            xref_show: 0,
            xref_target: String::new(),
            xref_feedback: String::new(),

            idx_entry: String::new(),
            idx_subentry: String::new(),
            idx_option: IndexEntryOption::CurrentPage,
            idx_xref: String::new(),
            idx_bookmark: String::new(),
            idx_bold: false,
            idx_italic: false,
            idx_mark_all: false,
            idx_feedback: String::new(),

            toa_entry: String::new(),
            toa_short_citation: String::new(),
            toa_category: 0,
            toa_feedback: String::new(),

            notes_loaded: false,
            notes_kind_endnote: false,
            notes_fn_pos: 0,
            notes_en_pos: 0,
            notes_fmt_idx: 0,
            notes_custom_mark: String::new(),
            notes_start_at: 1,
            notes_restart_idx: 0,
            notes_scope_idx: 0,
            notes_convert_open: false,
            notes_convert_mode: NoteConvertMode::FootnotesToEndnotes,
            notes_feedback: String::new(),
        }
    }
}

fn frame(pal: &Palette) -> egui::Frame {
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
        })
}

fn esc(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(Key::Escape))
}

fn clamped_width(ctx: &egui::Context, preferred: f32) -> f32 {
    let max_w = (ctx.content_rect().width() - 32.0).max(320.0);
    preferred.min(max_w)
}

fn format_sample_num(fmt: &str, n: u32) -> &'static str {
    match (fmt, n) {
        ("alphabetic", _) => "a",
        ("ALPHABETIC", _) => "A",
        ("roman", _) => "i",
        ("ROMAN", _) => "I",
        _ => "1",
    }
}

fn caption_labels_list(custom: &[String]) -> Vec<String> {
    let mut all: Vec<String> = CAPTION_BUILTIN_LABELS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    for c in custom {
        let t = c.trim();
        if !t.is_empty() && !all.iter().any(|x| x.eq_ignore_ascii_case(t)) {
            all.push(t.to_string());
        }
    }
    all
}

pub fn show_caption_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut RefDialogsState,
) -> (bool, Option<String>, bool) {
    let any_sub = st.cap_new_label_open || st.cap_numbering_open;
    let mut keep = !(esc(ctx) && !any_sub);
    if esc(ctx) && any_sub {
        st.cap_new_label_open = false;
        st.cap_numbering_open = false;
    }
    let mut status = None;
    let mut changed = false;

    let labels = caption_labels_list(&st.cap_custom_labels);
    if st.cap_label >= labels.len() {
        st.cap_label = 0;
    }
    let selected_label = labels[st.cap_label].clone();
    let is_custom = st.cap_label >= CAPTION_BUILTIN_LABELS.len();
    let fmt_key = CAPTION_FORMATS.get(st.cap_fmt).map(|(k, _)| *k).unwrap_or("ARABIC");
    let sep_key = CAPTION_SEPARATORS.get(st.cap_separator).map(|(k, _)| *k).unwrap_or("-");

    let preview_text = {
        let num = format_sample_num(fmt_key, 1);
        let prefix = if st.cap_exclude_label {
            String::new()
        } else {
            format!("{selected_label} ")
        };
        let chap = if st.cap_include_chapter {
            format!("{}{}", st.cap_chapter_level, sep_key)
        } else {
            String::new()
        };
        let suffix = if st.cap_text.trim().is_empty() {
            String::new()
        } else {
            format!(": {}", st.cap_text.trim())
        };
        format!("{prefix}{chap}{num}{suffix}")
    };

    egui::Window::new("Caption")
        .id(Id::unique("bo-modal-caption"))
        .collapsible(false)
        .resizable(false)
        .default_width(clamped_width(ctx, 450.0))
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(
                    ui,
                    "Insert Caption",
                    "Numbered label for figures, tables, equations, or custom items",
                    pal,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep = false;
                    }
                });
            });
            ui.separator();

            // Live caption preview box
            let preview_bg = if pal.is_dark { pal.card_alt } else { egui::Color32::WHITE };
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(240.0), 34.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(6), preview_bg);
            ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, pal.border), StrokeKind::Inside);
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(10.0, 6.0))),
                |ui| {
                    ui.label(RichText::new(&preview_text).italics().size(12.0).color(pal.ink));
                },
            );

            ui.add_space(8.0);
            egui::Grid::new("bo-cap-grid")
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Caption:");
                    ui.add(
                        TextEdit::singleline(&mut st.cap_text)
                            .desired_width(250.0)
                            .hint_text("Description after label number"),
                    );
                    ui.end_row();

                    ui.label("Label:");
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("bo-cap-label")
                            .selected_text(&selected_label)
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for (i, l) in labels.iter().enumerate() {
                                    ui.selectable_value(&mut st.cap_label, i, l);
                                }
                            });
                        if ui.button("New Label…").clicked() {
                            st.cap_new_label_draft.clear();
                            st.cap_new_label_open = true;
                        }
                        if ui.add_enabled(is_custom, egui::Button::new("Delete Label")).clicked() {
                            if let Some(pos) = st.cap_custom_labels.iter().position(|c| c.eq_ignore_ascii_case(&selected_label)) {
                                st.cap_custom_labels.remove(pos);
                                st.cap_label = 0;
                                st.cap_feedback = format!("Deleted label '{selected_label}'.");
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Position:");
                    egui::ComboBox::from_id_salt("bo-cap-pos")
                        .selected_text(CAPTION_POSITIONS[st.cap_pos].1)
                        .width(200.0)
                        .show_ui(ui, |ui| {
                            for (i, (_, lbl)) in CAPTION_POSITIONS.iter().enumerate() {
                                ui.selectable_value(&mut st.cap_pos, i, *lbl);
                            }
                        });
                    ui.end_row();
                });

            ui.add_space(4.0);
            ui.checkbox(&mut st.cap_exclude_label, "Exclude label from caption");

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Numbering…").clicked() {
                    st.cap_numbering_open = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                    if accent_button(ui, "OK", pal) {
                        let lbl = if !st.cap_custom_label.trim().is_empty() {
                            st.cap_custom_label.trim().to_string()
                        } else {
                            selected_label.clone()
                        };
                        let mut params = json!({
                            "label": lbl,
                            "text": st.cap_text.trim(),
                            "position": CAPTION_POSITIONS[st.cap_pos].0,
                            "excludeLabel": st.cap_exclude_label,
                            "format": fmt_key,
                        });
                        if st.cap_include_chapter {
                            params["chapter"] = json!(st.cap_chapter_level.clamp(1, 9));
                            params["separator"] = json!(sep_key);
                        }
                        match session.run("references.caption", &params) {
                            Ok(_) => {
                                st.cap_text.clear();
                                status = Some(format!("Inserted {lbl} caption"));
                                changed = true;
                                keep = false;
                            }
                            Err(e) => st.cap_feedback = format!("{e}"),
                        }
                    }
                });
            });
            if !st.cap_feedback.is_empty() {
                ui.label(RichText::new(&st.cap_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    if st.cap_new_label_open {
        let mut open = st.cap_new_label_open;
        egui::Window::new("New Label")
            .id(Id::unique("bo-modal-cap-new-label"))
            .collapsible(false)
            .resizable(false)
            .default_width(clamped_width(ctx, 320.0))
            .constrain(true)
            .anchor(Align2::CENTER_CENTER, Vec2::new(18.0, 18.0))
            .frame(frame(pal))
            .show(ctx, |ui| {
                section_header(ui, "New Label", "Create a custom caption label", pal);
                ui.separator();
                ui.label("Label:");
                ui.add(
                    TextEdit::singleline(&mut st.cap_new_label_draft)
                        .desired_width(f32::INFINITY)
                        .hint_text("e.g. Chart, Map, Exhibit"),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if accent_button(ui, "OK", pal) {
                        let name = st.cap_new_label_draft.trim().to_string();
                        if !name.is_empty() {
                            let existing = caption_labels_list(&st.cap_custom_labels);
                            if let Some(idx) = existing.iter().position(|x| x.eq_ignore_ascii_case(&name)) {
                                st.cap_label = idx;
                            } else {
                                st.cap_custom_labels.push(name.clone());
                                st.cap_label = CAPTION_BUILTIN_LABELS.len() + st.cap_custom_labels.len() - 1;
                            }
                            st.cap_feedback = format!("Added caption label '{name}'.");
                            open = false;
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        open = false;
                    }
                });
            });
        st.cap_new_label_open = open;
    }

    if st.cap_numbering_open {
        let mut open = st.cap_numbering_open;
        egui::Window::new("Caption Numbering")
            .id(Id::unique("bo-modal-cap-numbering"))
            .collapsible(false)
            .resizable(false)
            .default_width(clamped_width(ctx, 360.0))
            .constrain(true)
            .anchor(Align2::CENTER_CENTER, Vec2::new(20.0, 20.0))
            .frame(frame(pal))
            .show(ctx, |ui| {
                section_header(ui, "Caption Numbering", "Number format and optional chapter prefix", pal);
                ui.separator();

                egui::Grid::new("bo-cap-num-grid")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Format:");
                        egui::ComboBox::from_id_salt("bo-cap-fmt")
                            .selected_text(CAPTION_FORMATS[st.cap_fmt].1)
                            .width(170.0)
                            .show_ui(ui, |ui| {
                                for (i, (_, lbl)) in CAPTION_FORMATS.iter().enumerate() {
                                    ui.selectable_value(&mut st.cap_fmt, i, *lbl);
                                }
                            });
                        ui.end_row();
                    });

                ui.add_space(6.0);
                ui.checkbox(&mut st.cap_include_chapter, "Include chapter number");
                ui.add_enabled_ui(st.cap_include_chapter, |ui| {
                    egui::Grid::new("bo-cap-chap-grid")
                        .num_columns(2)
                        .spacing([10.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Chapter starts with style:");
                            egui::ComboBox::from_id_salt("bo-cap-chap-lvl")
                                .selected_text(format!("Heading {}", st.cap_chapter_level))
                                .width(130.0)
                                .show_ui(ui, |ui| {
                                    for lvl in 1..=9u8 {
                                        ui.selectable_value(
                                            &mut st.cap_chapter_level,
                                            lvl,
                                            format!("Heading {lvl}"),
                                        );
                                    }
                                });
                            ui.end_row();

                            ui.label("Use separator:");
                            egui::ComboBox::from_id_salt("bo-cap-sep")
                                .selected_text(CAPTION_SEPARATORS[st.cap_separator].1)
                                .width(130.0)
                                .show_ui(ui, |ui| {
                                    for (i, (_, lbl)) in CAPTION_SEPARATORS.iter().enumerate() {
                                        ui.selectable_value(&mut st.cap_separator, i, *lbl);
                                    }
                                });
                            ui.end_row();
                        });
                });

                ui.add_space(8.0);
                let sample_fmt = CAPTION_FORMATS[st.cap_fmt].0;
                let sample_sep = CAPTION_SEPARATORS[st.cap_separator].0;
                let sample = if st.cap_include_chapter {
                    format!(
                        "{selected_label} {}{}{}",
                        st.cap_chapter_level,
                        sample_sep,
                        format_sample_num(sample_fmt, 1)
                    )
                } else {
                    format!("{selected_label} {}", format_sample_num(sample_fmt, 1))
                };
                ui.label(RichText::new(format!("Example: {sample}")).size(11.0).color(pal.ink_muted));

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if accent_button(ui, "OK", pal) {
                        open = false;
                    }
                    if ui.button("Cancel").clicked() {
                        open = false;
                    }
                });
            });
        st.cap_numbering_open = open;
    }

    (keep, status, changed)
}

pub fn show_cross_ref_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut RefDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = !esc(ctx);
    let mut status = None;
    let mut changed = false;

    let listed = session.run("insert.crossReference", &json!({})).ok();

    egui::Window::new("Cross-reference")
        .id(Id::unique("bo-modal-xref"))
        .collapsible(false)
        .resizable(true)
        .default_width(clamped_width(ctx, 480.0))
        .default_height(380.0)
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(
                    ui,
                    "Cross-reference",
                    "Link to headings, bookmarks, figures, tables, or equations",
                    pal,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep = false;
                    }
                });
            });
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Reference type:");
                egui::ComboBox::from_id_salt("bo-xref-kind")
                    .selected_text(XREF_KINDS[st.xref_kind].1)
                    .show_ui(ui, |ui| {
                        for (i, (_, lbl)) in XREF_KINDS.iter().enumerate() {
                            ui.selectable_value(&mut st.xref_kind, i, *lbl);
                        }
                    });
                ui.label("Insert:");
                egui::ComboBox::from_id_salt("bo-xref-show")
                    .selected_text(XREF_SHOW[st.xref_show].1)
                    .show_ui(ui, |ui| {
                        for (i, (_, lbl)) in XREF_SHOW.iter().enumerate() {
                            ui.selectable_value(&mut st.xref_show, i, *lbl);
                        }
                    });
            });

            let kind_key = XREF_KINDS[st.xref_kind].0;
            let targets: Vec<String> = listed
                .as_ref()
                .and_then(|v| {
                    v.get(match kind_key {
                        "heading" => "headings",
                        "bookmark" => "bookmarks",
                        "figure" => "figures",
                        "table" => "tables",
                        "equation" => "equations",
                        _ => "headings",
                    })
                })
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            item.as_str()
                                .map(str::to_string)
                                .or_else(|| item.get("text").and_then(Value::as_str).map(str::to_string))
                                .or_else(|| item.get("name").and_then(Value::as_str).map(str::to_string))
                        })
                        .collect()
                })
                .unwrap_or_default();

            ui.add_space(6.0);
            ui.label(
                RichText::new("Select target (or type manually):")
                    .size(11.0)
                    .color(pal.ink_muted),
            );
            ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                if targets.is_empty() {
                    ui.label(
                        RichText::new(format!("No {kind_key} targets found in document yet."))
                            .size(11.0)
                            .color(pal.ink_muted),
                    );
                }
                for t in &targets {
                    if ui.selectable_label(st.xref_target == *t, t).clicked() {
                        st.xref_target = t.clone();
                    }
                }
            });
            ui.add(
                TextEdit::singleline(&mut st.xref_target)
                    .desired_width(f32::INFINITY)
                    .hint_text("Target text, bookmark name, or number"),
            );

            ui.add_space(8.0);
            if accent_button(ui, "Insert Cross-reference", pal) {
                if st.xref_target.trim().is_empty() {
                    st.xref_feedback = "Select or type a target first.".into();
                } else {
                    match session.run(
                        "insert.crossReference",
                        &json!({
                            "to": kind_key,
                            "target": st.xref_target.trim(),
                            "show": XREF_SHOW[st.xref_show].0,
                        }),
                    ) {
                        Ok(_) => {
                            status = Some(format!(
                                "Inserted cross-reference to '{}'",
                                st.xref_target.trim()
                            ));
                            changed = true;
                            keep = false;
                        }
                        Err(e) => st.xref_feedback = format!("{e}"),
                    }
                }
            }
            if !st.xref_feedback.is_empty() {
                ui.label(RichText::new(&st.xref_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    (keep, status, changed)
}

pub fn show_mark_entry_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut RefDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = !esc(ctx);
    let mut status = None;
    let mut changed = false;

    if st.idx_entry.is_empty() {
        let sel = session.selected_text();
        if !sel.trim().is_empty() {
            st.idx_entry = sel.trim().to_string();
        }
    }

    let bookmarks: Vec<String> = session
        .doc
        .bookmarks()
        .into_iter()
        .map(|(n, _)| n)
        .collect();

    let run_mark = |session: &mut Session, st: &mut RefDialogsState, mark_all: bool| -> (Option<String>, bool) {
        if st.idx_entry.trim().is_empty() {
            st.idx_feedback = "Enter a main index entry.".into();
            return (None, false);
        }
        let mut p = json!({
            "entry": st.idx_entry.trim(),
            "bold": st.idx_bold,
            "italic": st.idx_italic,
            "all": mark_all,
        });
        if !st.idx_subentry.trim().is_empty() {
            p["subentry"] = json!(st.idx_subentry.trim());
        }
        match st.idx_option {
            IndexEntryOption::CrossReference => {
                if !st.idx_xref.trim().is_empty() {
                    p["crossReference"] = json!(st.idx_xref.trim());
                }
            }
            IndexEntryOption::PageRangeBookmark => {
                if !st.idx_bookmark.trim().is_empty() {
                    p["bookmark"] = json!(st.idx_bookmark.trim());
                }
            }
            IndexEntryOption::CurrentPage => {}
        }
        match session.run("references.markEntry", &p) {
            Ok(v) => {
                let n = v.get("marked").and_then(Value::as_u64).unwrap_or(1);
                let msg = if mark_all {
                    format!("Marked {n} occurrence(s) of '{}'", st.idx_entry.trim())
                } else {
                    format!("Marked index entry '{}'", st.idx_entry.trim())
                };
                st.idx_feedback = msg.clone();
                st.idx_entry.clear();
                st.idx_subentry.clear();
                (Some(msg), true)
            }
            Err(e) => {
                st.idx_feedback = format!("{e}");
                (None, false)
            }
        }
    };

    egui::Window::new("Mark Index Entry")
        .id(Id::unique("bo-modal-mark-entry"))
        .collapsible(false)
        .resizable(false)
        .default_width(clamped_width(ctx, 450.0))
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(
                    ui,
                    "Mark Index Entry",
                    "Add XE field for keyword index (Alt+Shift+X)",
                    pal,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep = false;
                    }
                });
            });
            ui.separator();

            egui::Grid::new("bo-idx-grid")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Main entry:");
                    ui.add(TextEdit::singleline(&mut st.idx_entry).desired_width(270.0));
                    ui.end_row();
                    ui.label("Subentry:");
                    ui.add(
                        TextEdit::singleline(&mut st.idx_subentry)
                            .desired_width(270.0)
                            .hint_text("Optional"),
                    );
                    ui.end_row();
                });

            ui.add_space(6.0);
            ui.label(RichText::new("Options").size(11.0).strong().color(pal.ink_muted));
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut st.idx_option,
                    IndexEntryOption::CrossReference,
                    "Cross-reference:",
                );
                ui.add_enabled(
                    st.idx_option == IndexEntryOption::CrossReference,
                    TextEdit::singleline(&mut st.idx_xref)
                        .desired_width(200.0)
                        .hint_text("See also…"),
                );
            });
            ui.radio_value(
                &mut st.idx_option,
                IndexEntryOption::CurrentPage,
                "Current page",
            );
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut st.idx_option,
                    IndexEntryOption::PageRangeBookmark,
                    "Page range bookmark:",
                );
                ui.add_enabled_ui(st.idx_option == IndexEntryOption::PageRangeBookmark, |ui| {
                    egui::ComboBox::from_id_salt("bo-idx-bm")
                        .selected_text(if st.idx_bookmark.is_empty() {
                            "(select)"
                        } else {
                            st.idx_bookmark.as_str()
                        })
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            if bookmarks.is_empty() {
                                ui.label(RichText::new("(no bookmarks)").size(10.5).color(pal.ink_muted));
                            }
                            for bm in &bookmarks {
                                ui.selectable_value(&mut st.idx_bookmark, bm.clone(), bm);
                            }
                        });
                });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Page number format:").size(11.0).strong().color(pal.ink_muted));
                ui.checkbox(&mut st.idx_bold, "Bold");
                ui.checkbox(&mut st.idx_italic, "Italic");
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if accent_button(ui, "Mark", pal) {
                    let (m, c) = run_mark(session, st, false);
                    if m.is_some() {
                        status = m;
                    }
                    changed |= c;
                }
                if ui.button("Mark All").clicked() {
                    let (m, c) = run_mark(session, st, true);
                    if m.is_some() {
                        status = m;
                    }
                    changed |= c;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        keep = false;
                    }
                });
            });
            if !st.idx_feedback.is_empty() {
                ui.label(RichText::new(&st.idx_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    (keep, status, changed)
}

fn mark_all_citations(session: &mut Session, short: &str, long: &str, category_num: usize) -> Result<u32, String> {
    let needle = short.trim();
    if needle.is_empty() {
        return Err("Enter a short citation to match for Mark All.".into());
    }
    let clean_long = long.trim().replace('"', "");
    let clean_short = needle.replace('"', "");
    let instr = format!("TA \\l \"{clean_long}\" \\s \"{clean_short}\" \\c {category_num}");
    let hidden = CharProps { hidden: Some(true), ..Default::default() };
    let mut marked = 0u32;
    for path in session.doc.para_paths(StoryRef::Body) {
        let Some(para) = session.doc.para(StoryRef::Body, &path) else {
            continue;
        };
        if para.objects.iter().any(|o| matches!(o, InlineObject::Field { instr: i, .. } if *i == instr)) {
            continue;
        }
        let Some(end) = para.text.find(needle).map(|a| a + needle.len()) else {
            continue;
        };
        let field = InlineObject::Field {
            instr: instr.clone(),
            result: String::new(),
            locked: false,
            dirty: false,
            code: false,
            form: String::new(),
        };
        session
            .doc
            .insert_object(&Pos { story: StoryRef::Body, path, off: end }, field, &hidden)
            .map_err(|e| format!("{e}"))?;
        marked += 1;
    }
    session.clamp_selection();
    Ok(marked)
}

pub fn show_mark_authority_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut RefDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = !esc(ctx);
    let mut status = None;
    let mut changed = false;

    if st.toa_entry.is_empty() && st.toa_short_citation.is_empty() {
        let sel = session.selected_text();
        if !sel.trim().is_empty() {
            st.toa_entry = sel.trim().to_string();
            st.toa_short_citation = sel.trim().to_string();
        }
    }

    egui::Window::new("Mark Citation")
        .id(Id::unique("bo-modal-toa"))
        .collapsible(false)
        .resizable(false)
        .default_width(clamped_width(ctx, 480.0))
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(
                    ui,
                    "Mark Citation",
                    "Mark legal authorities for the Table of Authorities (Alt+Shift+I)",
                    pal,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep = false;
                    }
                });
            });
            ui.separator();

            egui::Grid::new("bo-toa-mark-grid")
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Selected text / Short citation:");
                    ui.add(
                        TextEdit::singleline(&mut st.toa_short_citation)
                            .desired_width(260.0)
                            .hint_text("e.g. Kesavananda Bharati"),
                    );
                    ui.end_row();

                    ui.label("Category:");
                    egui::ComboBox::from_id_salt("bo-toa-mark-cat")
                        .selected_text(TOA_CATEGORIES.get(st.toa_category).copied().unwrap_or("Cases"))
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for (i, cat) in TOA_CATEGORIES.iter().enumerate() {
                                ui.selectable_value(&mut st.toa_category, i, *cat);
                            }
                        });
                    ui.end_row();
                });

            ui.add_space(6.0);
            ui.label("Long citation:");
            ui.add(
                TextEdit::multiline(&mut st.toa_entry)
                    .desired_width(f32::INFINITY)
                    .desired_rows(3)
                    .hint_text("e.g. Kesavananda Bharati v. State of Kerala, AIR 1973 SC 1461"),
            );

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if accent_button(ui, "Mark", pal) {
                    let long = if !st.toa_entry.trim().is_empty() {
                        st.toa_entry.trim().to_string()
                    } else {
                        st.toa_short_citation.trim().to_string()
                    };
                    if long.is_empty() {
                        st.toa_feedback = "Enter a citation or select text first.".into();
                    } else {
                        let cat = TOA_CATEGORIES.get(st.toa_category).copied().unwrap_or("Cases");
                        match session.run(
                            "references.markCitation",
                            &json!({
                                "entry": long,
                                "shortCitation": st.toa_short_citation.trim(),
                                "category": cat,
                            }),
                        ) {
                            Ok(_) => {
                                st.toa_feedback = format!("Marked '{long}' ({cat})");
                                status = Some(st.toa_feedback.clone());
                                changed = true;
                            }
                            Err(e) => st.toa_feedback = format!("{e}"),
                        }
                    }
                }
                if ui.button("Mark All").clicked() {
                    let long = if !st.toa_entry.trim().is_empty() {
                        st.toa_entry.trim().to_string()
                    } else {
                        st.toa_short_citation.trim().to_string()
                    };
                    let short = if !st.toa_short_citation.trim().is_empty() {
                        st.toa_short_citation.trim().to_string()
                    } else {
                        long.clone()
                    };
                    let cat_num = st.toa_category + 1;
                    match mark_all_citations(session, &short, &long, cat_num) {
                        Ok(n) => {
                            st.toa_feedback = format!("Marked {n} occurrence(s) of '{short}'.");
                            status = Some(st.toa_feedback.clone());
                            changed = n > 0;
                        }
                        Err(e) => st.toa_feedback = e,
                    }
                }
                if ui.button("Insert TOA").clicked() {
                    match session.run("references.tableOfAuthorities", &json!({})) {
                        Ok(_) => {
                            status = Some("Inserted Table of Authorities".into());
                            changed = true;
                            keep = false;
                        }
                        Err(e) => st.toa_feedback = format!("{e}"),
                    }
                }
                if ui.button("Update TOA").clicked() {
                    match session.run("references.updateAuthorities", &json!({})) {
                        Ok(_) => {
                            status = Some("Updated Table of Authorities".into());
                            changed = true;
                        }
                        Err(e) => st.toa_feedback = format!("{e}"),
                    }
                }
            });
            if !st.toa_feedback.is_empty() {
                ui.label(RichText::new(&st.toa_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    (keep, status, changed)
}

fn load_note_options_into_state(session: &mut Session, st: &mut RefDialogsState) {
    let Ok(v) = session.run("references.noteOptions", &json!({})) else {
        st.notes_loaded = true;
        return;
    };
    let active = if st.notes_kind_endnote {
        v.get("endnote")
    } else {
        v.get("footnote")
    };
    if let Some(opt) = active {
        if let Some(pos) = opt.get("pos").and_then(Value::as_str) {
            if st.notes_kind_endnote {
                if let Some(i) = ENDNOTE_POSITIONS.iter().position(|(k, _)| *k == pos) {
                    st.notes_en_pos = i;
                }
            } else if let Some(i) = FOOTNOTE_POSITIONS.iter().position(|(k, _)| *k == pos) {
                st.notes_fn_pos = i;
            }
        }
        if let Some(fmt) = opt.get("numFmt").and_then(Value::as_str)
            && let Some(i) = NOTE_NUM_FORMATS.iter().position(|(k, _)| *k == fmt)
        {
            st.notes_fmt_idx = i;
        }
        if let Some(start) = opt.get("numStart").and_then(Value::as_u64) {
            st.notes_start_at = start.clamp(1, 32767) as u32;
        }
        if let Some(restart) = opt.get("numRestart").and_then(Value::as_str)
            && let Some(i) = NOTE_RESTARTS.iter().position(|(k, _)| *k == restart)
        {
            st.notes_restart_idx = i;
        }
    }
    st.notes_loaded = true;
}

fn build_note_options_params(st: &RefDialogsState) -> (&'static str, Value) {
    let kind = if st.notes_kind_endnote { "endnote" } else { "footnote" };
    let pos = if st.notes_kind_endnote {
        ENDNOTE_POSITIONS[st.notes_en_pos].0
    } else {
        FOOTNOTE_POSITIONS[st.notes_fn_pos].0
    };
    let params = json!({
        "kind": kind,
        "pos": pos,
        "numFmt": NOTE_NUM_FORMATS[st.notes_fmt_idx].0,
        "numStart": st.notes_start_at.clamp(1, 32767),
        "numRestart": NOTE_RESTARTS[st.notes_restart_idx].0,
        "scope": NOTE_SCOPES[st.notes_scope_idx].0,
    });
    (kind, params)
}

pub fn show_notes_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut RefDialogsState,
) -> (bool, Option<String>, bool) {
    let any_sub = st.notes_convert_open;
    let mut keep = !(esc(ctx) && !any_sub);
    if esc(ctx) && any_sub {
        st.notes_convert_open = false;
    }
    let mut status = None;
    let mut changed = false;

    if !st.notes_loaded {
        load_note_options_into_state(session, st);
    }

    let notes = session.run("references.notes", &json!({})).ok();

    egui::Window::new("Footnote and Endnote")
        .id(Id::unique("bo-modal-notes"))
        .collapsible(false)
        .resizable(true)
        .default_width(clamped_width(ctx, 500.0))
        .default_height(460.0)
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(
                    ui,
                    "Footnote and Endnote",
                    "Configure location, numbering, custom marks, and conversion",
                    pal,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep = false;
                    }
                });
            });
            ui.separator();

            // ── Location ───────────────────────────────────────────────
            ui.label(RichText::new("Location").size(11.0).strong().color(pal.ink_muted));
            let prev_endnote = st.notes_kind_endnote;
            egui::Grid::new("bo-notes-loc-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.radio_value(&mut st.notes_kind_endnote, false, "Footnotes:");
                    ui.add_enabled_ui(!st.notes_kind_endnote, |ui| {
                        egui::ComboBox::from_id_salt("bo-notes-fn-pos")
                            .selected_text(FOOTNOTE_POSITIONS[st.notes_fn_pos].1)
                            .width(180.0)
                            .show_ui(ui, |ui| {
                                for (i, (_, lbl)) in FOOTNOTE_POSITIONS.iter().enumerate() {
                                    ui.selectable_value(&mut st.notes_fn_pos, i, *lbl);
                                }
                            });
                    });
                    ui.end_row();

                    ui.radio_value(&mut st.notes_kind_endnote, true, "Endnotes:");
                    ui.add_enabled_ui(st.notes_kind_endnote, |ui| {
                        egui::ComboBox::from_id_salt("bo-notes-en-pos")
                            .selected_text(ENDNOTE_POSITIONS[st.notes_en_pos].1)
                            .width(180.0)
                            .show_ui(ui, |ui| {
                                for (i, (_, lbl)) in ENDNOTE_POSITIONS.iter().enumerate() {
                                    ui.selectable_value(&mut st.notes_en_pos, i, *lbl);
                                }
                            });
                    });
                    ui.end_row();
                });
            if st.notes_kind_endnote != prev_endnote {
                if st.notes_kind_endnote && st.notes_restart_idx == 2 {
                    st.notes_restart_idx = 0; // eachPage is footnotes only
                }
                load_note_options_into_state(session, st);
            }

            ui.add_space(6.0);
            if ui.button("Convert…").clicked() {
                st.notes_convert_open = true;
            }

            ui.add_space(8.0);
            ui.label(RichText::new("Format").size(11.0).strong().color(pal.ink_muted));
            egui::Grid::new("bo-notes-fmt-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Number format:");
                    egui::ComboBox::from_id_salt("bo-notes-numfmt")
                        .selected_text(NOTE_NUM_FORMATS[st.notes_fmt_idx].1)
                        .width(180.0)
                        .show_ui(ui, |ui| {
                            for (i, (_, lbl)) in NOTE_NUM_FORMATS.iter().enumerate() {
                                ui.selectable_value(&mut st.notes_fmt_idx, i, *lbl);
                            }
                        });
                    ui.end_row();

                    ui.label("Custom mark:");
                    ui.add(
                        TextEdit::singleline(&mut st.notes_custom_mark)
                            .desired_width(120.0)
                            .hint_text("Optional (*, †, …)"),
                    );
                    ui.end_row();

                    ui.label("Start at:");
                    let mut start = st.notes_start_at;
                    if ui
                        .add(egui::DragValue::new(&mut start).range(1..=32767))
                        .changed()
                    {
                        st.notes_start_at = start.clamp(1, 32767);
                    }
                    ui.end_row();

                    ui.label("Numbering:");
                    let valid_restarts: Vec<(usize, &(&str, &str))> = NOTE_RESTARTS
                        .iter()
                        .enumerate()
                        .filter(|(_, (k, _))| !st.notes_kind_endnote || *k != "eachPage")
                        .collect();
                    let cur_lbl = NOTE_RESTARTS
                        .get(st.notes_restart_idx)
                        .map(|(_, l)| *l)
                        .unwrap_or("Continuous");
                    egui::ComboBox::from_id_salt("bo-notes-restart")
                        .selected_text(cur_lbl)
                        .width(180.0)
                        .show_ui(ui, |ui| {
                            for (i, (_, lbl)) in valid_restarts {
                                ui.selectable_value(&mut st.notes_restart_idx, i, *lbl);
                            }
                        });
                    ui.end_row();

                    ui.label("Apply changes to:");
                    egui::ComboBox::from_id_salt("bo-notes-scope")
                        .selected_text(NOTE_SCOPES[st.notes_scope_idx].1)
                        .width(180.0)
                        .show_ui(ui, |ui| {
                            for (i, (_, lbl)) in NOTE_SCOPES.iter().enumerate() {
                                ui.selectable_value(&mut st.notes_scope_idx, i, *lbl);
                            }
                        });
                    ui.end_row();
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if accent_button(ui, "Insert", pal) {
                    let (_, opt_params) = build_note_options_params(st);
                    if let Err(e) = session.run("references.noteOptions", &opt_params) {
                        st.notes_feedback = format!("{e}");
                    } else {
                        let cmd_id = if st.notes_kind_endnote {
                            "references.endnote"
                        } else {
                            "references.footnote"
                        };
                        let mut params = json!({});
                        if !st.notes_custom_mark.trim().is_empty() {
                            params["mark"] = json!(st.notes_custom_mark.trim());
                        }
                        match session.run(cmd_id, &params) {
                            Ok(_) => {
                                status = Some(if st.notes_kind_endnote {
                                    "Inserted Endnote".into()
                                } else {
                                    "Inserted Footnote".into()
                                });
                                changed = true;
                                keep = false;
                            }
                            Err(e) => st.notes_feedback = format!("{e}"),
                        }
                    }
                }
                if ui.button("Apply").clicked() {
                    let (kind, params) = build_note_options_params(st);
                    match session.run("references.noteOptions", &params) {
                        Ok(_) => {
                            st.notes_feedback = format!("Applied {kind} options.");
                            status = Some(st.notes_feedback.clone());
                            changed = true;
                        }
                        Err(e) => st.notes_feedback = format!("{e}"),
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });

            if !st.notes_feedback.is_empty() {
                ui.label(RichText::new(&st.notes_feedback).size(11.0).color(pal.ink_muted));
            }

            ui.separator();
            let count = notes.as_ref().and_then(Value::as_array).map_or(0, Vec::len);
            ui.label(
                RichText::new(format!("Document Notes ({count})"))
                    .size(11.0)
                    .strong()
                    .color(pal.ink_muted),
            );
            ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
                let arr = notes.as_ref().and_then(Value::as_array);
                if arr.is_none_or(Vec::is_empty) {
                    ui.label(
                        RichText::new("No footnotes or endnotes in this document yet.")
                            .size(11.0)
                            .color(pal.ink_muted),
                    );
                } else if let Some(list) = arr {
                    for (idx, item) in list.iter().enumerate() {
                        let kind = item.get("kind").and_then(Value::as_str).unwrap_or("note");
                        let text = item.get("text").and_then(Value::as_str).unwrap_or("");
                        egui::Frame::NONE
                            .fill(pal.card_alt)
                            .stroke(Stroke::new(1.0, pal.divider))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(egui::Margin::same(6))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("#{} ({kind})", idx + 1))
                                        .strong()
                                        .size(10.5)
                                        .color(pal.ink),
                                );
                                ui.label(
                                    RichText::new(if text.trim().is_empty() {
                                        "(empty note)"
                                    } else {
                                        text.trim()
                                    })
                                    .size(11.0)
                                    .color(pal.ink),
                                );
                            });
                        ui.add_space(3.0);
                    }
                }
            });
        });

    if st.notes_convert_open {
        let mut open = st.notes_convert_open;
        egui::Window::new("Convert Notes")
            .id(Id::unique("bo-modal-notes-convert"))
            .collapsible(false)
            .resizable(false)
            .default_width(clamped_width(ctx, 360.0))
            .constrain(true)
            .anchor(Align2::CENTER_CENTER, Vec2::new(20.0, 20.0))
            .frame(frame(pal))
            .show(ctx, |ui| {
                section_header(ui, "Convert Notes", "Batch-convert footnotes and endnotes", pal);
                ui.separator();

                ui.radio_value(
                    &mut st.notes_convert_mode,
                    NoteConvertMode::FootnotesToEndnotes,
                    "Convert all footnotes to endnotes",
                );
                ui.radio_value(
                    &mut st.notes_convert_mode,
                    NoteConvertMode::EndnotesToFootnotes,
                    "Convert all endnotes to footnotes",
                );
                ui.radio_value(
                    &mut st.notes_convert_mode,
                    NoteConvertMode::SwapAll,
                    "Swap footnotes and endnotes",
                );

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if accent_button(ui, "OK", pal) {
                        let to = match st.notes_convert_mode {
                            NoteConvertMode::FootnotesToEndnotes => "endnote",
                            NoteConvertMode::EndnotesToFootnotes => "footnote",
                            NoteConvertMode::SwapAll => "swap",
                        };
                        match session.run("references.convertNotes", &json!({ "to": to })) {
                            Ok(v) => {
                                let n = v.get("converted").and_then(Value::as_u64).unwrap_or(0);
                                st.notes_feedback = format!("Converted {n} note(s).");
                                status = Some(st.notes_feedback.clone());
                                changed = true;
                                open = false;
                            }
                            Err(e) => st.notes_feedback = format!("{e}"),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        open = false;
                    }
                });
            });
        st.notes_convert_open = open;
    }

    (keep, status, changed)
}
