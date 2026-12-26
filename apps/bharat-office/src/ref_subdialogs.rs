//! Microsoft Word 2007 References tab sub-function dialogs with live Print Previews
//! and nested sub-dialogs (`Options…`, `Modify…`):
//! - **Table of Figures** (`references.tableOfFigures`) + `Options…` + `Modify…`
//! - **Custom Table of Contents** (`references.toc`) + `Options…` + `Modify…`
//! - **Update Table of Contents** (`references.updateToc`)
//! - **Insert Index** (`references.index`) + `Modify…` + `Mark Entry…`
//! - **Table of Authorities** (`references.tableOfAuthorities`) + `Modify…` + `Mark Citation…`

use bharat_design::{Palette, accent_button, section_header};
use egui::{Align2, Color32, CornerRadius, Id, Key, RichText, ScrollArea, Stroke, StrokeKind, TextEdit, Vec2};
use serde_json::{Map, Value, json};
use wordcraft_doc::props::{CharProps, TextColor};
use wordcraft_engine::Session;

/// Active modal managed by `ref_subdialogs`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RefSubModal {
    #[default]
    None,
    TableOfFigures,
    TableOfContents,
    UpdateTocChoice,
    InsertIndex,
    TableOfAuthorities,
}

/// Outcome returned by [`show_active_ref_submodal`].
#[derive(Clone, Debug, Default)]
pub struct RefSubResult {
    pub status: Option<String>,
    pub changed: bool,
    pub open_mark_entry: bool,
    pub open_mark_citation: bool,
}

/// Font/size/color specification used inside nested `Modify…` style dialogs.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleModifySpec {
    pub font_idx: usize,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: [u8; 3],
}

impl Default for StyleModifySpec {
    fn default() -> Self {
        Self {
            font_idx: 0,
            size: 11.0,
            bold: false,
            italic: false,
            color: [0x1B, 0x24, 0x32],
        }
    }
}

pub const TAB_LEADERS: &[(&str, &str)] = &[
    ("dot", ".........."),
    ("hyphen", "----------"),
    ("underscore", "__________"),
    ("none", "(none)"),
];

pub const TOF_FORMATS: &[&str] = &[
    "From template",
    "Classic",
    "Distinctive",
    "Centered",
    "Formal",
    "Simple",
];

pub const TOC_FORMATS: &[&str] = &[
    "From template",
    "Classic",
    "Distinctive",
    "Fancy",
    "Modern",
    "Formal",
    "Simple",
];

pub const INDEX_FORMATS: &[&str] = &[
    "From template",
    "Classic",
    "Fancy",
    "Modern",
    "Bulleted",
    "Formal",
    "Simple",
];

pub const INDEX_TYPES: &[(&str, &str)] = &[("indented", "Indented"), ("runIn", "Run-in")];

pub const TOA_CATEGORIES: &[&str] = &[
    "All",
    "Cases",
    "Statutes",
    "Other Authorities",
    "Rules",
    "Treatises",
    "Regulations",
    "Constitutional Provisions",
];

pub const TOA_FORMATS: &[&str] = &[
    "From template",
    "Classic",
    "Distinctive",
    "Formal",
    "Simple",
];

const PREVIEW_FONTS: &[&str] = &[
    "Noto Sans",
    "Noto Serif",
    "Liberation Sans",
    "Liberation Serif",
    "DejaVu Sans",
    "DejaVu Serif",
    "Courier New",
];

const STYLE_COLORS: &[(&str, [u8; 3])] = &[
    ("Automatic", [0x1B, 0x24, 0x32]),
    ("Navy", [0x0B, 0x25, 0x61]),
    ("Blue", [0x1F, 0x4E, 0x79]),
    ("Slate", [0x47, 0x55, 0x69]),
    ("Green", [0x13, 0x88, 0x08]),
    ("Crimson", [0x99, 0x1B, 0x1B]),
];

const BUILTIN_CAPTION_LABELS: &[&str] = &["Figure", "Table", "Equation"];

#[derive(Clone, Debug)]
pub struct RefSubDialogsState {
    // ── Table of Figures ────────────────────────────────────────────────
    pub tof_show_page_numbers: bool,
    pub tof_right_align: bool,
    pub tof_tab_leader: usize,
    pub tof_format: usize,
    pub tof_label: String,
    pub tof_custom_labels: Vec<String>,
    pub tof_include_label: bool,
    pub tof_use_hyperlinks: bool,
    pub tof_options_open: bool,
    pub tof_build_from_style: bool,
    pub tof_selected_style: String,
    pub tof_use_table_entry_fields: bool,
    pub tof_field_id: String,
    pub tof_modify_open: bool,
    pub tof_modify_style: StyleModifySpec,
    pub tof_feedback: String,

    // ── Custom Table of Contents ────────────────────────────────────────
    pub toc_title: String,
    pub toc_show_page_numbers: bool,
    pub toc_right_align: bool,
    pub toc_tab_leader: usize,
    pub toc_format: usize,
    pub toc_show_levels: u8,
    pub toc_use_hyperlinks: bool,
    pub toc_options_open: bool,
    pub toc_opt_heading_styles: bool,
    pub toc_opt_outline_levels: bool,
    pub toc_opt_tc_fields: bool,
    pub toc_style_levels: Vec<(String, u8)>,
    pub toc_new_style_name: String,
    pub toc_new_style_level: u8,
    pub toc_modify_open: bool,
    pub toc_modify_idx: usize,
    pub toc_modify_styles: [StyleModifySpec; 3],
    pub toc_feedback: String,

    // ── Update Table of Contents ────────────────────────────────────────
    pub update_toc_entire: bool,
    pub update_toc_feedback: String,

    // ── Insert Index ────────────────────────────────────────────────────
    pub idx_type: usize,
    pub idx_columns: u8,
    pub idx_right_align: bool,
    pub idx_tab_leader: usize,
    pub idx_format: usize,
    pub idx_letter_headings: bool,
    pub idx_modify_open: bool,
    pub idx_modify_style: StyleModifySpec,
    pub idx_feedback: String,

    // ── Table of Authorities ────────────────────────────────────────────
    pub toa_category: usize,
    pub toa_use_passim: bool,
    pub toa_keep_original_fmt: bool,
    pub toa_tab_leader: usize,
    pub toa_format: usize,
    pub toa_modify_open: bool,
    pub toa_modify_style: StyleModifySpec,
    pub toa_feedback: String,

    // ── Queued style modifications for styles created on generation ─────
    pub pending_style_mods: Vec<(String, StyleModifySpec)>,
}

impl Default for RefSubDialogsState {
    fn default() -> Self {
        Self {
            tof_show_page_numbers: true,
            tof_right_align: true,
            tof_tab_leader: 0,
            tof_format: 0,
            tof_label: "Figure".to_string(),
            tof_custom_labels: Vec::new(),
            tof_include_label: true,
            tof_use_hyperlinks: true,
            tof_options_open: false,
            tof_build_from_style: false,
            tof_selected_style: "Caption".to_string(),
            tof_use_table_entry_fields: false,
            tof_field_id: "F".to_string(),
            tof_modify_open: false,
            tof_modify_style: StyleModifySpec::default(),
            tof_feedback: String::new(),

            toc_title: "Contents".to_string(),
            toc_show_page_numbers: true,
            toc_right_align: true,
            toc_tab_leader: 0,
            toc_format: 0,
            toc_show_levels: 3,
            toc_use_hyperlinks: true,
            toc_options_open: false,
            toc_opt_heading_styles: true,
            toc_opt_outline_levels: true,
            toc_opt_tc_fields: false,
            toc_style_levels: vec![
                ("Heading 1".to_string(), 1),
                ("Heading 2".to_string(), 2),
                ("Heading 3".to_string(), 3),
            ],
            toc_new_style_name: String::new(),
            toc_new_style_level: 1,
            toc_modify_open: false,
            toc_modify_idx: 0,
            toc_modify_styles: [
                StyleModifySpec {
                    font_idx: 0,
                    size: 11.5,
                    bold: true,
                    italic: false,
                    color: [0x0B, 0x25, 0x61],
                },
                StyleModifySpec {
                    font_idx: 0,
                    size: 10.5,
                    bold: false,
                    italic: false,
                    color: [0x1B, 0x24, 0x32],
                },
                StyleModifySpec {
                    font_idx: 0,
                    size: 10.0,
                    bold: false,
                    italic: true,
                    color: [0x47, 0x55, 0x69],
                },
            ],
            toc_feedback: String::new(),

            update_toc_entire: false,
            update_toc_feedback: String::new(),

            idx_type: 0,
            idx_columns: 2,
            idx_right_align: false,
            idx_tab_leader: 0,
            idx_format: 0,
            idx_letter_headings: true,
            idx_modify_open: false,
            idx_modify_style: StyleModifySpec::default(),
            idx_feedback: String::new(),

            toa_category: 0,
            toa_use_passim: true,
            toa_keep_original_fmt: true,
            toa_tab_leader: 0,
            toa_format: 0,
            toa_modify_open: false,
            toa_modify_style: StyleModifySpec::default(),
            toa_feedback: String::new(),

            pending_style_mods: Vec::new(),
        }
    }
}

/// Pure helper mapping a tab-leader key to its preview fill character.
pub fn leader_glyph(leader: &str) -> char {
    match leader {
        "dot" => '.',
        "hyphen" => '-',
        "underscore" => '_',
        _ => ' ',
    }
}

/// Pure helper formatting a single live Print Preview line with tab leaders and page numbers.
pub fn format_leader_line(
    left: &str,
    page: &str,
    width_chars: usize,
    show_page: bool,
    right_align: bool,
    leader: &str,
) -> String {
    if !show_page {
        return left.to_string();
    }
    if !right_align {
        return format!("{left} {page}");
    }
    let left_len = left.chars().count();
    let page_len = page.chars().count();
    let gap = width_chars.saturating_sub(left_len + page_len);
    if gap <= 1 {
        return format!("{left} {page}");
    }
    let ch = leader_glyph(leader);
    if ch == ' ' {
        return format!("{left}{}{page}", " ".repeat(gap));
    }
    let fill = ch.to_string().repeat(gap.saturating_sub(2).max(1));
    format!("{left} {fill} {page}")
}

/// Build the JSON payload sent to `references.tableOfFigures`.
pub fn build_tof_params(st: &RefSubDialogsState) -> Value {
    let leader = TAB_LEADERS
        .get(st.tof_tab_leader)
        .map(|(k, _)| *k)
        .unwrap_or("dot");
    let format = TOF_FORMATS
        .get(st.tof_format)
        .copied()
        .unwrap_or("From template");
    let label = if st.tof_label.trim().is_empty() {
        "Figure"
    } else {
        st.tof_label.trim()
    };
    let mut obj = json!({
        "label": label,
        "format": format,
        "includeLabel": st.tof_include_label,
        "pageNumbers": st.tof_show_page_numbers,
        "rightAlign": st.tof_right_align,
        "tabLeader": leader,
        "hyperlinks": st.tof_use_hyperlinks,
    });
    if st.tof_build_from_style {
        let style = st.tof_selected_style.trim();
        if !style.is_empty() {
            obj["style"] = json!(style);
        }
    }
    if st.tof_use_table_entry_fields {
        obj["tableEntryFields"] = json!(true);
        let field_id = st.tof_field_id.trim();
        if !field_id.is_empty() {
            obj["fieldId"] = json!(field_id);
        }
    }
    obj
}

/// Build the JSON payload sent to `references.toc`.
pub fn build_toc_params(st: &RefSubDialogsState) -> Value {
    let leader = TAB_LEADERS
        .get(st.toc_tab_leader)
        .map(|(k, _)| *k)
        .unwrap_or("dot");
    let format = TOC_FORMATS
        .get(st.toc_format)
        .copied()
        .unwrap_or("From template");
    let mut style_levels = Map::new();
    for (name, lvl) in &st.toc_style_levels {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            style_levels.insert(trimmed.to_string(), json!((*lvl).clamp(1, 9)));
        }
    }
    let title = if st.toc_title.trim().is_empty() {
        "Contents"
    } else {
        st.toc_title.trim()
    };
    let mut obj = json!({
        "title": title,
        "format": format,
        "levels": st.toc_show_levels.clamp(1, 9),
        "pageNumbers": st.toc_show_page_numbers,
        "rightAlign": st.toc_right_align,
        "tabLeader": leader,
        "hyperlinks": st.toc_use_hyperlinks,
        "headingStyles": st.toc_opt_heading_styles,
        "outlineLevels": st.toc_opt_outline_levels,
        "tcFields": st.toc_opt_tc_fields,
    });
    if !style_levels.is_empty() {
        obj["styleLevels"] = Value::Object(style_levels);
    }
    obj
}

/// Build the JSON payload sent to `references.index`.
pub fn build_index_params(st: &RefSubDialogsState) -> Value {
    let idx_type = INDEX_TYPES
        .get(st.idx_type)
        .map(|(k, _)| *k)
        .unwrap_or("indented");
    let leader = TAB_LEADERS
        .get(st.idx_tab_leader)
        .map(|(k, _)| *k)
        .unwrap_or("dot");
    let format = INDEX_FORMATS
        .get(st.idx_format)
        .copied()
        .unwrap_or("From template");
    json!({
        "type": idx_type,
        "format": format,
        "columns": st.idx_columns.clamp(1, 4),
        "rightAlign": st.idx_right_align,
        "tabLeader": leader,
        "headings": st.idx_letter_headings,
    })
}

/// Build the JSON payload sent to `references.tableOfAuthorities`.
pub fn build_toa_params(st: &RefSubDialogsState) -> Value {
    let category = TOA_CATEGORIES
        .get(st.toa_category)
        .copied()
        .unwrap_or("All");
    let leader = TAB_LEADERS
        .get(st.toa_tab_leader)
        .map(|(k, _)| *k)
        .unwrap_or("dot");
    json!({
        "category": category,
        "usePassim": st.toa_use_passim,
        "keepOriginalFormatting": st.toa_keep_original_fmt,
        "tabLeader": leader,
        "format": TOA_FORMATS.get(st.toa_format).copied().unwrap_or("From template"),
    })
}

fn dialog_frame(pal: &Palette) -> egui::Frame {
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

fn preview_paper_colors(pal: &Palette) -> (Color32, Color32, Color32) {
    if pal.is_dark {
        (
            Color32::from_rgb(0x18, 0x1E, 0x2B),
            Color32::from_rgb(0xE8, 0xEE, 0xF7),
            Color32::from_rgb(0x94, 0xA3, 0xB8),
        )
    } else {
        (
            Color32::WHITE,
            Color32::from_rgb(0x1B, 0x24, 0x32),
            Color32::from_rgb(0x5B, 0x67, 0x7A),
        )
    }
}

fn preview_box(
    ui: &mut egui::Ui,
    pal: &Palette,
    title: &str,
    height: f32,
    content: impl FnOnce(&mut egui::Ui, Color32, Color32),
) {
    let (paper_bg, paper_ink, paper_muted) = preview_paper_colors(pal);
    ui.label(RichText::new(title).size(11.0).strong().color(pal.ink_muted));
    let avail = ui.available_width().max(240.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(avail, height), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), paper_bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(Vec2::new(12.0, 9.0));
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            content(ui, paper_ink, paper_muted);
        },
    );
}

fn esc_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(Key::Escape))
}

fn clamped_width(ctx: &egui::Context, preferred: f32) -> f32 {
    let max_w = (ctx.content_rect().width() - 32.0).max(320.0);
    preferred.min(max_w)
}

fn apply_style_modify(session: &mut Session, style_name: &str, spec: &StyleModifySpec) -> Result<(), String> {
    let font = PREVIEW_FONTS.get(spec.font_idx).copied().unwrap_or("Noto Sans");
    let hex = format!("#{:02X}{:02X}{:02X}", spec.color[0], spec.color[1], spec.color[2]);
    let chr = CharProps {
        font: Some(font.to_string()),
        size: Some(spec.size.clamp(6.0, 72.0)),
        bold: Some(spec.bold),
        italic: Some(spec.italic),
        color: TextColor::parse(&hex),
        ..Default::default()
    };
    let chr_val = serde_json::to_value(chr).map_err(|e| e.to_string())?;
    session
        .run("styles.modify", &json!({ "style": style_name, "chr": chr_val }))
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn is_missing_style_err(err: &str) -> bool {
    err.contains("no style ") || err.contains("no such style")
}

fn remove_pending_style(pending: &mut Vec<(String, StyleModifySpec)>, style_name: &str) {
    pending.retain(|(n, _)| n != style_name);
}

fn queue_or_replace_pending_style(
    pending: &mut Vec<(String, StyleModifySpec)>,
    style_name: &str,
    spec: &StyleModifySpec,
) {
    if let Some((_, existing)) = pending.iter_mut().find(|(n, _)| n == style_name) {
        *existing = spec.clone();
    } else {
        pending.push((style_name.to_string(), spec.clone()));
    }
}

fn flush_pending_style_mods(
    session: &mut Session,
    pending: &mut Vec<(String, StyleModifySpec)>,
    style_names: &[&str],
) -> Result<usize, String> {
    let mut applied = 0usize;
    let mut remaining = Vec::with_capacity(pending.len());
    let mut first_err: Option<String> = None;
    for (name, spec) in std::mem::take(pending) {
        if style_names.iter().any(|s| *s == name.as_str()) {
            match apply_style_modify(session, &name, &spec) {
                Ok(()) => applied += 1,
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(format!("Style '{name}': {e}"));
                    }
                    if is_missing_style_err(&e) {
                        remaining.push((name, spec));
                    }
                }
            }
        } else {
            remaining.push((name, spec));
        }
    }
    *pending = remaining;
    match first_err {
        Some(err) => Err(err),
        None => Ok(applied),
    }
}

fn show_style_modify_subdialog(
    ctx: &egui::Context,
    pal: &Palette,
    window_id: &str,
    heading: &str,
    style_name: &str,
    spec: &mut StyleModifySpec,
    open: &mut bool,
    session: &mut Session,
    feedback: &mut String,
    pending: &mut Vec<(String, StyleModifySpec)>,
) {
    let mut keep = *open;
    egui::Window::new(heading)
        .id(Id::unique(window_id))
        .collapsible(false)
        .resizable(false)
        .default_width(clamped_width(ctx, 380.0))
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::new(22.0, 22.0))
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            section_header(ui, heading, &format!("Formatting for style '{style_name}'"), pal);
            ui.separator();

            egui::Grid::new(format!("{window_id}-grid"))
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Font:");
                    egui::ComboBox::from_id_salt(format!("{window_id}-font"))
                        .selected_text(PREVIEW_FONTS.get(spec.font_idx).copied().unwrap_or("Noto Sans"))
                        .width(190.0)
                        .show_ui(ui, |ui| {
                            for (i, f) in PREVIEW_FONTS.iter().enumerate() {
                                ui.selectable_value(&mut spec.font_idx, i, *f);
                            }
                        });
                    ui.end_row();

                    ui.label("Size (pt):");
                    ui.add(egui::DragValue::new(&mut spec.size).range(6.0..=36.0).speed(0.5).suffix(" pt"));
                    ui.end_row();

                    ui.label("Emphasis:");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut spec.bold, "Bold");
                        ui.checkbox(&mut spec.italic, "Italic");
                    });
                    ui.end_row();

                    ui.label("Color:");
                    ui.horizontal_wrapped(|ui| {
                        for (lbl, rgb) in STYLE_COLORS {
                            let c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                            let selected = spec.color == *rgb;
                            let btn = egui::Button::new(RichText::new("■").color(c).size(13.0))
                                .stroke(if selected {
                                    Stroke::new(1.5, pal.accent)
                                } else {
                                    Stroke::new(1.0, pal.divider)
                                })
                                .small();
                            if ui.add(btn).on_hover_text(*lbl).clicked() {
                                spec.color = *rgb;
                            }
                        }
                    });
                    ui.end_row();
                });

            ui.add_space(6.0);
            preview_box(ui, pal, "Style Preview", 56.0, |ui, paper_ink, _| {
                let is_auto = spec.color == [0x1B, 0x24, 0x32];
                let sample_col = if is_auto {
                    paper_ink
                } else {
                    Color32::from_rgb(spec.color[0], spec.color[1], spec.color[2])
                };
                let mut rt = RichText::new(format!(
                    "{style_name}: Sample Entry Title . . . . . 4"
                ))
                .size(spec.size.clamp(9.0, 20.0))
                .color(sample_col);
                if spec.bold {
                    rt = rt.strong();
                }
                if spec.italic {
                    rt = rt.italics();
                }
                ui.label(rt);
                ui.label(
                    RichText::new(format!(
                        "{} · {:.1} pt",
                        PREVIEW_FONTS.get(spec.font_idx).copied().unwrap_or("Noto Sans"),
                        spec.size
                    ))
                    .size(9.5)
                    .color(pal.ink_muted),
                );
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if accent_button(ui, "OK", pal) {
                    match apply_style_modify(session, style_name, spec) {
                        Ok(()) => {
                            remove_pending_style(pending, style_name);
                            *feedback = format!("Updated style '{style_name}'.");
                            keep = false;
                        }
                        Err(e) if is_missing_style_err(&e) => {
                            queue_or_replace_pending_style(pending, style_name, spec);
                            *feedback = format!("Queued '{style_name}' — will apply when generated.");
                            keep = false;
                        }
                        Err(e) => {
                            *feedback = format!("Failed to update style '{style_name}': {e}");
                        }
                    }
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
        });
    *open = keep;
}

fn collect_caption_labels(session: &Session, custom: &[String]) -> Vec<String> {
    let mut labels: Vec<String> = BUILTIN_CAPTION_LABELS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    for l in wordcraft_engine::cmd::citations::caption_labels(session) {
        if !labels.iter().any(|x| x.eq_ignore_ascii_case(&l)) {
            labels.push(l);
        }
    }
    for l in custom {
        let t = l.trim();
        if !t.is_empty() && !labels.iter().any(|x| x.eq_ignore_ascii_case(t)) {
            labels.push(t.to_string());
        }
    }
    labels
}

fn format_accent_color(format_name: &str, paper_ink: Color32, pal: &Palette) -> Color32 {
    match format_name {
        "Classic" | "Formal" => {
            if pal.is_dark {
                Color32::from_rgb(0x93, 0xC5, 0xFD)
            } else {
                Color32::from_rgb(0x0B, 0x25, 0x61)
            }
        }
        "Distinctive" | "Fancy" => pal.saffron_text,
        "Modern" => pal.accent,
        _ => paper_ink,
    }
}

/// Dispatcher that renders whichever [`RefSubModal`] is currently active and updates `active`.
pub fn show_active_ref_submodal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    active: &mut RefSubModal,
    st: &mut RefSubDialogsState,
) -> RefSubResult {
    let mut res = RefSubResult::default();
    match *active {
        RefSubModal::None => {}
        RefSubModal::TableOfFigures => {
            let (keep, msg, changed) = show_table_of_figures_modal(ctx, pal, session, st);
            res.status = msg;
            res.changed = changed;
            if !keep {
                *active = RefSubModal::None;
            }
        }
        RefSubModal::TableOfContents => {
            let (keep, msg, changed) = show_toc_modal(ctx, pal, session, st);
            res.status = msg;
            res.changed = changed;
            if !keep {
                *active = RefSubModal::None;
            }
        }
        RefSubModal::UpdateTocChoice => {
            let (keep, msg, changed) = show_update_toc_modal(ctx, pal, session, st);
            res.status = msg;
            res.changed = changed;
            if !keep {
                *active = RefSubModal::None;
            }
        }
        RefSubModal::InsertIndex => {
            let (keep, msg, changed, open_mark) = show_index_modal(ctx, pal, session, st);
            res.status = msg;
            res.changed = changed;
            res.open_mark_entry = open_mark;
            if !keep {
                *active = RefSubModal::None;
            }
        }
        RefSubModal::TableOfAuthorities => {
            let (keep, msg, changed, open_mark) = show_toa_modal(ctx, pal, session, st);
            res.status = msg;
            res.changed = changed;
            res.open_mark_citation = open_mark;
            if !keep {
                *active = RefSubModal::None;
            }
        }
    }
    res
}

/// Microsoft Word 2007 **Table of Figures** dialog with live Print Preview, `Options…`, and `Modify…`.
pub fn show_table_of_figures_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut RefSubDialogsState,
) -> (bool, Option<String>, bool) {
    let any_sub = st.tof_options_open || st.tof_modify_open;
    let mut keep = !(esc_pressed(ctx) && !any_sub);
    if esc_pressed(ctx) && any_sub {
        st.tof_options_open = false;
        st.tof_modify_open = false;
    }
    let mut status = None;
    let mut changed = false;

    let labels = collect_caption_labels(session, &st.tof_custom_labels);
    if !labels.iter().any(|l| l == &st.tof_label) {
        st.tof_label = labels.first().cloned().unwrap_or_else(|| "Figure".into());
    }

    egui::Window::new("Table of Figures")
        .id(Id::unique("bo-submodal-tof"))
        .collapsible(false)
        .resizable(false)
        .default_width(clamped_width(ctx, 500.0))
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(
                    ui,
                    "Table of Figures",
                    "Generate a numbered list of captions with live preview",
                    pal,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep = false;
                    }
                });
            });
            ui.separator();

            let leader_key = TAB_LEADERS
                .get(st.tof_tab_leader)
                .map(|(k, _)| *k)
                .unwrap_or("dot");
            let fmt_name = TOF_FORMATS
                .get(st.tof_format)
                .copied()
                .unwrap_or("From template");
            let sample_lbl = if st.tof_label.trim().is_empty() {
                "Figure".to_string()
            } else {
                st.tof_label.trim().to_string()
            };

            preview_box(ui, pal, "Print Preview", 96.0, |ui, paper_ink, paper_muted| {
                let col = format_accent_color(fmt_name, paper_ink, pal);
                let centered = fmt_name == "Centered";
                let samples = [
                    ("System Architecture", "2"),
                    ("Performance Benchmark", "5"),
                    ("Deployment Topology", "8"),
                ];
                for (idx, (desc, pg)) in samples.iter().enumerate() {
                    let left = if st.tof_include_label {
                        format!("{sample_lbl} {}: {desc}", idx + 1)
                    } else {
                        (*desc).to_string()
                    };
                    let line = format_leader_line(
                        &left,
                        pg,
                        50,
                        st.tof_show_page_numbers,
                        st.tof_right_align,
                        leader_key,
                    );
                    let mut rt = RichText::new(line)
                        .family(egui::FontFamily::Monospace)
                        .size(11.0)
                        .color(if st.tof_use_hyperlinks && !st.tof_show_page_numbers {
                            pal.accent
                        } else {
                            col
                        });
                    if fmt_name == "Distinctive" && idx == 0 {
                        rt = rt.strong();
                    }
                    if centered {
                        ui.vertical_centered(|ui| {
                            ui.label(rt);
                        });
                    } else {
                        ui.label(rt);
                    }
                }
                if st.tof_use_table_entry_fields {
                    ui.label(
                        RichText::new(format!("Source: TC field identifier \\f {}", st.tof_field_id.trim()))
                            .size(9.5)
                            .color(paper_muted),
                    );
                } else if st.tof_build_from_style {
                    ui.label(
                        RichText::new(format!("Source: Style '{}'", st.tof_selected_style))
                            .size(9.5)
                            .color(paper_muted),
                    );
                }
            });

            ui.add_space(8.0);
            egui::Grid::new("bo-tof-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.checkbox(&mut st.tof_show_page_numbers, "Show page numbers");
                    ui.horizontal(|ui| {
                        ui.label("Tab leader:");
                        ui.add_enabled_ui(st.tof_show_page_numbers && st.tof_right_align, |ui| {
                            egui::ComboBox::from_id_salt("bo-tof-leader")
                                .selected_text(TAB_LEADERS[st.tof_tab_leader].1)
                                .width(120.0)
                                .show_ui(ui, |ui| {
                                    for (i, (_, lbl)) in TAB_LEADERS.iter().enumerate() {
                                        ui.selectable_value(&mut st.tof_tab_leader, i, *lbl);
                                    }
                                });
                        });
                    });
                    ui.end_row();

                    ui.add_enabled_ui(st.tof_show_page_numbers, |ui| {
                        ui.checkbox(&mut st.tof_right_align, "Right align page numbers");
                    });
                    ui.horizontal(|ui| {
                        ui.label("Formats:");
                        egui::ComboBox::from_id_salt("bo-tof-format")
                            .selected_text(fmt_name)
                            .width(120.0)
                            .show_ui(ui, |ui| {
                                for (i, f) in TOF_FORMATS.iter().enumerate() {
                                    ui.selectable_value(&mut st.tof_format, i, *f);
                                }
                            });
                    });
                    ui.end_row();

                    ui.label("Caption label:");
                    egui::ComboBox::from_id_salt("bo-tof-label")
                        .selected_text(&sample_lbl)
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            for l in &labels {
                                ui.selectable_value(&mut st.tof_label, l.clone(), l);
                            }
                        });
                    ui.end_row();

                    ui.checkbox(&mut st.tof_include_label, "Include label and number");
                    ui.checkbox(
                        &mut st.tof_use_hyperlinks,
                        "Use hyperlinks instead of page numbers",
                    );
                    ui.end_row();
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Options…").clicked() {
                    st.tof_options_open = true;
                }
                if ui.button("Modify…").clicked() {
                    st.tof_modify_open = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                    if accent_button(ui, "OK", pal) {
                        let params = build_tof_params(st);
                        match session.run("references.tableOfFigures", &params) {
                            Ok(_) => {
                                let base = format!("Inserted Table of {sample_lbl}s");
                                status = Some(match flush_pending_style_mods(
                                    session,
                                    &mut st.pending_style_mods,
                                    &["ListEntry"],
                                ) {
                                    Ok(0) => base,
                                    Ok(n) => format!("{base} (applied {n} queued style update(s))"),
                                    Err(e) => format!("{base} (style warning: {e})"),
                                });
                                changed = true;
                                keep = false;
                            }
                            Err(e) => st.tof_feedback = format!("{e}"),
                        }
                    }
                });
            });
            if !st.tof_feedback.is_empty() {
                ui.label(RichText::new(&st.tof_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    if st.tof_options_open {
        let style_names: Vec<String> = session
            .doc
            .styles
            .styles
            .iter()
            .map(|s| s.name.clone())
            .collect();
        let mut open = st.tof_options_open;
        egui::Window::new("Table of Figures Options")
            .id(Id::unique("bo-submodal-tof-options"))
            .collapsible(false)
            .resizable(false)
            .default_width(clamped_width(ctx, 360.0))
            .constrain(true)
            .anchor(Align2::CENTER_CENTER, Vec2::new(18.0, 18.0))
            .frame(dialog_frame(pal))
            .show(ctx, |ui| {
                section_header(ui, "Build table of figures from", "Choose style or TC entry fields", pal);
                ui.separator();

                ui.checkbox(&mut st.tof_build_from_style, "Style:");
                ui.add_enabled_ui(st.tof_build_from_style, |ui| {
                    egui::ComboBox::from_id_salt("bo-tof-opt-style")
                        .selected_text(&st.tof_selected_style)
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            if style_names.is_empty() {
                                for fallback in ["Caption", "Normal", "Heading 1", "Heading 2"] {
                                    ui.selectable_value(
                                        &mut st.tof_selected_style,
                                        fallback.to_string(),
                                        fallback,
                                    );
                                }
                            } else {
                                for name in &style_names {
                                    ui.selectable_value(
                                        &mut st.tof_selected_style,
                                        name.clone(),
                                        name,
                                    );
                                }
                            }
                        });
                });

                ui.add_space(6.0);
                ui.checkbox(&mut st.tof_use_table_entry_fields, "Table entry fields");
                ui.add_enabled_ui(st.tof_use_table_entry_fields, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Table identifier:");
                        ui.add(TextEdit::singleline(&mut st.tof_field_id).desired_width(60.0));
                    });
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if accent_button(ui, "OK", pal) {
                        st.tof_feedback = if st.tof_use_table_entry_fields {
                            format!("Table identifier set to '{}'.", st.tof_field_id.trim())
                        } else if st.tof_build_from_style {
                            format!("Building from style '{}'.", st.tof_selected_style)
                        } else {
                            "Building from caption label.".into()
                        };
                        open = false;
                    }
                    if ui.button("Cancel").clicked() {
                        open = false;
                    }
                });
            });
        st.tof_options_open = open;
    }

    if st.tof_modify_open {
        let mut open = st.tof_modify_open;
        show_style_modify_subdialog(
            ctx,
            pal,
            "bo-submodal-tof-modify",
            "Modify Table of Figures Style",
            "ListEntry",
            &mut st.tof_modify_style,
            &mut open,
            session,
            &mut st.tof_feedback,
            &mut st.pending_style_mods,
        );
        st.tof_modify_open = open;
    }

    (keep, status, changed)
}

/// Microsoft Word 2007 **Custom Table of Contents** dialog with live Print Preview,
/// `Options…` (heading styles, outline levels, TC fields, `styleLevels`), and `Modify…` (TOC 1–3).
pub fn show_toc_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut RefSubDialogsState,
) -> (bool, Option<String>, bool) {
    let any_sub = st.toc_options_open || st.toc_modify_open;
    let mut keep = !(esc_pressed(ctx) && !any_sub);
    if esc_pressed(ctx) && any_sub {
        st.toc_options_open = false;
        st.toc_modify_open = false;
    }
    let mut status = None;
    let mut changed = false;

    egui::Window::new("Table of Contents")
        .id(Id::unique("bo-submodal-toc"))
        .collapsible(false)
        .resizable(false)
        .default_width(clamped_width(ctx, 520.0))
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(
                    ui,
                    "Table of Contents",
                    "Configure heading levels, leaders, styles, and live preview",
                    pal,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep = false;
                    }
                });
            });
            ui.separator();

            let leader_key = TAB_LEADERS
                .get(st.toc_tab_leader)
                .map(|(k, _)| *k)
                .unwrap_or("dot");
            let fmt_name = TOC_FORMATS
                .get(st.toc_format)
                .copied()
                .unwrap_or("From template");

            preview_box(ui, pal, "Print Preview", 118.0, |ui, paper_ink, _| {
                let col = format_accent_color(fmt_name, paper_ink, pal);
                let title_text = if st.toc_title.trim().is_empty() {
                    "Contents"
                } else {
                    st.toc_title.trim()
                };
                ui.label(RichText::new(title_text).strong().size(12.5).color(col));
                let sample_entries: &[(u8, &str, &str)] = &[
                    (1, "1. Introduction", "1"),
                    (2, "1.1 Project Scope", "2"),
                    (3, "1.1.1 Assumptions", "3"),
                    (1, "2. Methodology", "4"),
                    (2, "2.1 Architecture", "6"),
                    (3, "2.1.1 Data Model", "7"),
                    (4, "2.1.1.1 Indexing", "8"),
                ];
                let max_l = st.toc_show_levels.clamp(1, 9);
                for (lvl, text, pg) in sample_entries {
                    if *lvl > max_l {
                        continue;
                    }
                    let indent = "  ".repeat((*lvl as usize).saturating_sub(1));
                    let left = format!("{indent}{text}");
                    let line = format_leader_line(
                        &left,
                        pg,
                        50,
                        st.toc_show_page_numbers,
                        st.toc_right_align,
                        leader_key,
                    );
                    let spec_idx = (*lvl as usize).saturating_sub(1).min(2);
                    let mut rt = RichText::new(line)
                        .family(egui::FontFamily::Monospace)
                        .size(10.5)
                        .color(if st.toc_use_hyperlinks && !st.toc_show_page_numbers {
                            pal.accent
                        } else {
                            col
                        });
                    if st.toc_modify_styles[spec_idx].bold || (fmt_name == "Classic" && *lvl == 1) {
                        rt = rt.strong();
                    }
                    if st.toc_modify_styles[spec_idx].italic {
                        rt = rt.italics();
                    }
                    ui.label(rt);
                }
            });

            ui.add_space(8.0);
            egui::Grid::new("bo-toc-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Title:");
                    ui.add(TextEdit::singleline(&mut st.toc_title).desired_width(180.0));
                    ui.end_row();

                    ui.checkbox(&mut st.toc_show_page_numbers, "Show page numbers");
                    ui.horizontal(|ui| {
                        ui.label("Tab leader:");
                        ui.add_enabled_ui(st.toc_show_page_numbers && st.toc_right_align, |ui| {
                            egui::ComboBox::from_id_salt("bo-toc-leader")
                                .selected_text(TAB_LEADERS[st.toc_tab_leader].1)
                                .width(120.0)
                                .show_ui(ui, |ui| {
                                    for (i, (_, lbl)) in TAB_LEADERS.iter().enumerate() {
                                        ui.selectable_value(&mut st.toc_tab_leader, i, *lbl);
                                    }
                                });
                        });
                    });
                    ui.end_row();

                    ui.add_enabled_ui(st.toc_show_page_numbers, |ui| {
                        ui.checkbox(&mut st.toc_right_align, "Right align page numbers");
                    });
                    ui.horizontal(|ui| {
                        ui.label("Formats:");
                        egui::ComboBox::from_id_salt("bo-toc-format")
                            .selected_text(fmt_name)
                            .width(120.0)
                            .show_ui(ui, |ui| {
                                for (i, f) in TOC_FORMATS.iter().enumerate() {
                                    ui.selectable_value(&mut st.toc_format, i, *f);
                                }
                            });
                    });
                    ui.end_row();

                    ui.horizontal(|ui| {
                        ui.label("Show levels:");
                        let mut lv = st.toc_show_levels as u32;
                        if ui.add(egui::DragValue::new(&mut lv).range(1..=9)).changed() {
                            st.toc_show_levels = lv.clamp(1, 9) as u8;
                        }
                    });
                    ui.checkbox(
                        &mut st.toc_use_hyperlinks,
                        "Use hyperlinks instead of page numbers",
                    );
                    ui.end_row();
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Options…").clicked() {
                    st.toc_options_open = true;
                }
                if ui.button("Modify…").clicked() {
                    st.toc_modify_open = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                    if accent_button(ui, "OK", pal) {
                        let params = build_toc_params(st);
                        match session.run("references.toc", &params) {
                            Ok(_) => {
                                let base = "Inserted Table of Contents".to_string();
                                status = Some(match flush_pending_style_mods(
                                    session,
                                    &mut st.pending_style_mods,
                                    &["TOC1", "TOC2", "TOC3"],
                                ) {
                                    Ok(0) => base,
                                    Ok(n) => format!("{base} (applied {n} queued style update(s))"),
                                    Err(e) => format!("{base} (style warning: {e})"),
                                });
                                changed = true;
                                keep = false;
                            }
                            Err(e) => st.toc_feedback = format!("{e}"),
                        }
                    }
                });
            });
            if !st.toc_feedback.is_empty() {
                ui.label(RichText::new(&st.toc_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    if st.toc_options_open {
        let mut open = st.toc_options_open;
        egui::Window::new("Table of Contents Options")
            .id(Id::unique("bo-submodal-toc-options"))
            .collapsible(false)
            .resizable(false)
            .default_width(clamped_width(ctx, 400.0))
            .constrain(true)
            .anchor(Align2::CENTER_CENTER, Vec2::new(20.0, 20.0))
            .frame(dialog_frame(pal))
            .show(ctx, |ui| {
                section_header(
                    ui,
                    "Build table of contents from",
                    "Styles, outline levels, and TC fields",
                    pal,
                );
                ui.separator();

                ui.checkbox(&mut st.toc_opt_heading_styles, "Styles (Heading 1–9)");
                ui.checkbox(&mut st.toc_opt_outline_levels, "Outline levels");
                ui.checkbox(&mut st.toc_opt_tc_fields, "Table entry fields (TC)");

                ui.add_space(6.0);
                ui.label(RichText::new("TOC level mapping (styleLevels):").size(11.0).strong().color(pal.ink_muted));
                let mut remove_idx = None;
                ScrollArea::vertical().max_height(130.0).show(ui, |ui| {
                    egui::Grid::new("bo-toc-opt-styles")
                        .num_columns(3)
                        .spacing([8.0, 4.0])
                        .show(ui, |ui| {
                            for (i, (style_name, lvl)) in st.toc_style_levels.iter_mut().enumerate() {
                                ui.label(style_name.as_str());
                                let mut lv = *lvl as u32;
                                if ui.add(egui::DragValue::new(&mut lv).range(1..=9)).changed() {
                                    *lvl = lv.clamp(1, 9) as u8;
                                }
                                if ui.small_button("✕").clicked() {
                                    remove_idx = Some(i);
                                }
                                ui.end_row();
                            }
                        });
                });
                if let Some(i) = remove_idx {
                    st.toc_style_levels.remove(i);
                }

                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut st.toc_new_style_name)
                            .desired_width(150.0)
                            .hint_text("Add style (e.g. Title)"),
                    );
                    let mut lv = st.toc_new_style_level as u32;
                    if ui.add(egui::DragValue::new(&mut lv).range(1..=9)).changed() {
                        st.toc_new_style_level = lv.clamp(1, 9) as u8;
                    }
                    if ui.small_button("Add").clicked() {
                        let name = st.toc_new_style_name.trim().to_string();
                        if !name.is_empty() {
                            if let Some(existing) = st
                                .toc_style_levels
                                .iter_mut()
                                .find(|(n, _)| n.eq_ignore_ascii_case(&name))
                            {
                                existing.1 = st.toc_new_style_level;
                            } else {
                                st.toc_style_levels.push((name, st.toc_new_style_level));
                            }
                            st.toc_new_style_name.clear();
                        }
                    }
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if accent_button(ui, "OK", pal) {
                        st.toc_feedback = "Updated Table of Contents options.".into();
                        open = false;
                    }
                    if ui.button("Reset").clicked() {
                        st.toc_opt_heading_styles = true;
                        st.toc_opt_outline_levels = true;
                        st.toc_opt_tc_fields = false;
                        st.toc_style_levels = vec![
                            ("Heading 1".to_string(), 1),
                            ("Heading 2".to_string(), 2),
                            ("Heading 3".to_string(), 3),
                        ];
                    }
                    if ui.button("Cancel").clicked() {
                        open = false;
                    }
                });
            });
        st.toc_options_open = open;
    }

    if st.toc_modify_open {
        let mut open = st.toc_modify_open;
        let toc_labels = ["TOC 1", "TOC 2", "TOC 3"];
        let toc_ids = ["TOC1", "TOC2", "TOC3"];
        egui::Window::new("Style (TOC 1–3)")
            .id(Id::unique("bo-submodal-toc-modify"))
            .collapsible(false)
            .resizable(false)
            .default_width(clamped_width(ctx, 410.0))
            .constrain(true)
            .anchor(Align2::CENTER_CENTER, Vec2::new(24.0, 24.0))
            .frame(dialog_frame(pal))
            .show(ctx, |ui| {
                section_header(ui, "Modify TOC Styles", "Select TOC 1–3 and customize formatting", pal);
                ui.separator();

                ui.horizontal(|ui| {
                    for (i, lbl) in toc_labels.iter().enumerate() {
                        ui.selectable_value(&mut st.toc_modify_idx, i, *lbl);
                    }
                });
                let idx = st.toc_modify_idx.min(2);
                let style_id = toc_ids[idx];
                let spec = &mut st.toc_modify_styles[idx];

                egui::Grid::new("bo-toc-mod-grid")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Font:");
                        egui::ComboBox::from_id_salt("bo-toc-mod-font")
                            .selected_text(PREVIEW_FONTS.get(spec.font_idx).copied().unwrap_or("Noto Sans"))
                            .width(190.0)
                            .show_ui(ui, |ui| {
                                for (i, f) in PREVIEW_FONTS.iter().enumerate() {
                                    ui.selectable_value(&mut spec.font_idx, i, *f);
                                }
                            });
                        ui.end_row();
                        ui.label("Size (pt):");
                        ui.add(egui::DragValue::new(&mut spec.size).range(6.0..=36.0).speed(0.5).suffix(" pt"));
                        ui.end_row();
                        ui.label("Emphasis:");
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut spec.bold, "Bold");
                            ui.checkbox(&mut spec.italic, "Italic");
                        });
                        ui.end_row();
                        ui.label("Color:");
                        ui.horizontal_wrapped(|ui| {
                            for (lbl, rgb) in STYLE_COLORS {
                                let c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                let btn = egui::Button::new(RichText::new("■").color(c).size(13.0))
                                    .stroke(if spec.color == *rgb {
                                        Stroke::new(1.5, pal.accent)
                                    } else {
                                        Stroke::new(1.0, pal.divider)
                                    })
                                    .small();
                                if ui.add(btn).on_hover_text(*lbl).clicked() {
                                    spec.color = *rgb;
                                }
                            }
                        });
                        ui.end_row();
                    });

                ui.add_space(6.0);
                preview_box(ui, pal, "Preview", 56.0, |ui, paper_ink, _| {
                    let is_auto = spec.color == [0x1B, 0x24, 0x32];
                    let sample_col = if is_auto {
                        paper_ink
                    } else {
                        Color32::from_rgb(spec.color[0], spec.color[1], spec.color[2])
                    };
                    let mut rt = RichText::new(format!(
                        "{}: Section Heading . . . . . {}",
                        toc_labels[idx],
                        idx + 2
                    ))
                    .size(spec.size.clamp(9.0, 20.0))
                    .color(sample_col);
                    if spec.bold {
                        rt = rt.strong();
                    }
                    if spec.italic {
                        rt = rt.italics();
                    }
                    ui.label(rt);
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if accent_button(ui, "OK", pal) {
                        match apply_style_modify(session, style_id, spec) {
                            Ok(()) => {
                                remove_pending_style(&mut st.pending_style_mods, style_id);
                                st.toc_feedback = format!("Updated style '{style_id}'.");
                                open = false;
                            }
                            Err(e) if is_missing_style_err(&e) => {
                                queue_or_replace_pending_style(&mut st.pending_style_mods, style_id, spec);
                                st.toc_feedback = format!("Queued {} — will apply when generated.", toc_labels[idx]);
                                open = false;
                            }
                            Err(e) => {
                                st.toc_feedback = format!("Failed to update style '{style_id}': {e}");
                            }
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        open = false;
                    }
                });
            });
        st.toc_modify_open = open;
    }

    (keep, status, changed)
}

/// Microsoft Word 2007 **Update Table of Contents** choice dialog.
pub fn show_update_toc_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut RefSubDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = !esc_pressed(ctx);
    let mut status = None;
    let mut changed = false;

    egui::Window::new("Update Table of Contents")
        .id(Id::unique("bo-submodal-update-toc"))
        .collapsible(false)
        .resizable(false)
        .default_width(clamped_width(ctx, 380.0))
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            section_header(
                ui,
                "Update Table of Contents",
                "Choose how to refresh this table",
                pal,
            );
            ui.separator();

            ui.label("Select one of the following options:");
            ui.add_space(4.0);
            ui.radio_value(
                &mut st.update_toc_entire,
                false,
                "Update page numbers only",
            );
            ui.radio_value(
                &mut st.update_toc_entire,
                true,
                "Update entire table",
            );

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                    if accent_button(ui, "OK", pal) {
                        let params = json!({
                            "pageNumbersOnly": !st.update_toc_entire,
                            "entireTable": st.update_toc_entire,
                        });
                        match session.run("references.updateToc", &params) {
                            Ok(_) => {
                                status = Some(if st.update_toc_entire {
                                    "Updated entire Table of Contents".into()
                                } else {
                                    "Updated Table of Contents page numbers".into()
                                });
                                changed = true;
                                keep = false;
                            }
                            Err(e) => st.update_toc_feedback = format!("{e}"),
                        }
                    }
                });
            });
            if !st.update_toc_feedback.is_empty() {
                ui.label(RichText::new(&st.update_toc_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    (keep, status, changed)
}

/// Microsoft Word 2007 **Index** dialog with live Print Preview, `Modify…`, and `Mark Entry…`.
///
/// Returns `(keep_open, status_message, doc_changed, open_mark_entry)`.
pub fn show_index_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut RefSubDialogsState,
) -> (bool, Option<String>, bool, bool) {
    let any_sub = st.idx_modify_open;
    let mut keep = !(esc_pressed(ctx) && !any_sub);
    if esc_pressed(ctx) && any_sub {
        st.idx_modify_open = false;
    }
    let mut status = None;
    let mut changed = false;
    let mut open_mark_entry = false;

    egui::Window::new("Index")
        .id(Id::unique("bo-submodal-index"))
        .collapsible(false)
        .resizable(false)
        .default_width(clamped_width(ctx, 500.0))
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(
                    ui,
                    "Index",
                    "Configure columns, leaders, type, and live preview",
                    pal,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep = false;
                    }
                });
            });
            ui.separator();

            let leader_key = TAB_LEADERS
                .get(st.idx_tab_leader)
                .map(|(k, _)| *k)
                .unwrap_or("dot");
            let fmt_name = INDEX_FORMATS
                .get(st.idx_format)
                .copied()
                .unwrap_or("From template");
            let run_in = st.idx_type == 1;

            preview_box(ui, pal, "Print Preview", 104.0, |ui, paper_ink, _| {
                let col = format_accent_color(fmt_name, paper_ink, pal);
                let cols = st.idx_columns.clamp(1, 4) as usize;
                let display_cols = cols.min(2);
                ui.columns(display_cols, |uis| {
                    for (ci, cui) in uis.iter_mut().enumerate() {
                        let letter = if ci == 0 { "A" } else { "B" };
                        if st.idx_letter_headings {
                            cui.label(RichText::new(letter).strong().size(11.5).color(col));
                        }
                        if ci == 0 {
                            if run_in {
                                let main = format_leader_line(
                                    "Algorithm; sort, 2; search, 5",
                                    "1",
                                    24,
                                    true,
                                    st.idx_right_align,
                                    leader_key,
                                );
                                cui.label(RichText::new(main).family(egui::FontFamily::Monospace).size(10.0).color(col));
                            } else {
                                cui.label(RichText::new("Algorithm").family(egui::FontFamily::Monospace).size(10.0).color(col));
                                let sub1 = format_leader_line("  search", "5", 22, true, st.idx_right_align, leader_key);
                                let sub2 = format_leader_line("  sort", "2", 22, true, st.idx_right_align, leader_key);
                                cui.label(RichText::new(sub1).family(egui::FontFamily::Monospace).size(10.0).color(col));
                                cui.label(RichText::new(sub2).family(egui::FontFamily::Monospace).size(10.0).color(col));
                            }
                        } else {
                            let b1 = format_leader_line("Benchmark", "4", 22, true, st.idx_right_align, leader_key);
                            let b2 = format_leader_line("Buffer", "7", 22, true, st.idx_right_align, leader_key);
                            cui.label(RichText::new(b1).family(egui::FontFamily::Monospace).size(10.0).color(col));
                            cui.label(RichText::new(b2).family(egui::FontFamily::Monospace).size(10.0).color(col));
                        }
                    }
                });
                if cols > 2 {
                    ui.label(
                        RichText::new(format!("({cols}-column layout shown scaled in preview)"))
                            .size(9.5)
                            .color(pal.ink_muted),
                    );
                }
            });

            ui.add_space(8.0);
            egui::Grid::new("bo-subidx-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Type:");
                        for (i, (_, lbl)) in INDEX_TYPES.iter().enumerate() {
                            ui.radio_value(&mut st.idx_type, i, *lbl);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Columns:");
                        let mut c = st.idx_columns as u32;
                        if ui.add(egui::DragValue::new(&mut c).range(1..=4)).changed() {
                            st.idx_columns = c.clamp(1, 4) as u8;
                        }
                    });
                    ui.end_row();

                    ui.checkbox(&mut st.idx_right_align, "Right align page numbers");
                    ui.horizontal(|ui| {
                        ui.label("Tab leader:");
                        ui.add_enabled_ui(st.idx_right_align, |ui| {
                            egui::ComboBox::from_id_salt("bo-subidx-leader")
                                .selected_text(TAB_LEADERS[st.idx_tab_leader].1)
                                .width(120.0)
                                .show_ui(ui, |ui| {
                                    for (i, (_, lbl)) in TAB_LEADERS.iter().enumerate() {
                                        ui.selectable_value(&mut st.idx_tab_leader, i, *lbl);
                                    }
                                });
                        });
                    });
                    ui.end_row();

                    ui.horizontal(|ui| {
                        ui.label("Formats:");
                        egui::ComboBox::from_id_salt("bo-subidx-format")
                            .selected_text(fmt_name)
                            .width(130.0)
                            .show_ui(ui, |ui| {
                                for (i, f) in INDEX_FORMATS.iter().enumerate() {
                                    ui.selectable_value(&mut st.idx_format, i, *f);
                                }
                            });
                    });
                    ui.checkbox(&mut st.idx_letter_headings, "Letter headings (A, B, C…)");
                    ui.end_row();
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Mark Entry…").clicked() {
                    open_mark_entry = true;
                    keep = false;
                }
                if ui.button("Modify…").clicked() {
                    st.idx_modify_open = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                    if accent_button(ui, "OK", pal) {
                        let params = build_index_params(st);
                        match session.run("references.index", &params) {
                            Ok(_) => {
                                let base = "Inserted Index".to_string();
                                status = Some(match flush_pending_style_mods(
                                    session,
                                    &mut st.pending_style_mods,
                                    &["ListEntry"],
                                ) {
                                    Ok(0) => base,
                                    Ok(n) => format!("{base} (applied {n} queued style update(s))"),
                                    Err(e) => format!("{base} (style warning: {e})"),
                                });
                                changed = true;
                                keep = false;
                            }
                            Err(e) => st.idx_feedback = format!("{e}"),
                        }
                    }
                });
            });
            if !st.idx_feedback.is_empty() {
                ui.label(RichText::new(&st.idx_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    if st.idx_modify_open {
        let mut open = st.idx_modify_open;
        show_style_modify_subdialog(
            ctx,
            pal,
            "bo-submodal-idx-modify",
            "Modify Index Style",
            "ListEntry",
            &mut st.idx_modify_style,
            &mut open,
            session,
            &mut st.idx_feedback,
            &mut st.pending_style_mods,
        );
        st.idx_modify_open = open;
    }

    (keep, status, changed, open_mark_entry)
}

/// Microsoft Word 2007 **Table of Authorities** dialog with live Print Preview,
/// `Modify…`, and `Mark Citation…`.
///
/// Returns `(keep_open, status_message, doc_changed, open_mark_citation)`.
pub fn show_toa_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut RefSubDialogsState,
) -> (bool, Option<String>, bool, bool) {
    let any_sub = st.toa_modify_open;
    let mut keep = !(esc_pressed(ctx) && !any_sub);
    if esc_pressed(ctx) && any_sub {
        st.toa_modify_open = false;
    }
    let mut status = None;
    let mut changed = false;
    let mut open_mark_citation = false;

    egui::Window::new("Table of Authorities")
        .id(Id::unique("bo-submodal-toa"))
        .collapsible(false)
        .resizable(false)
        .default_width(clamped_width(ctx, 510.0))
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(
                    ui,
                    "Table of Authorities",
                    "Configure legal citation categories, passim, and live preview",
                    pal,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep = false;
                    }
                });
            });
            ui.separator();

            let cat_name = TOA_CATEGORIES
                .get(st.toa_category)
                .copied()
                .unwrap_or("All");
            let leader_key = TAB_LEADERS
                .get(st.toa_tab_leader)
                .map(|(k, _)| *k)
                .unwrap_or("dot");
            let fmt_name = TOA_FORMATS
                .get(st.toa_format)
                .copied()
                .unwrap_or("From template");

            preview_box(ui, pal, "Print Preview", 104.0, |ui, paper_ink, _| {
                let col = format_accent_color(fmt_name, paper_ink, pal);
                let heading = if cat_name == "All" { "Cases" } else { cat_name };
                ui.label(RichText::new(heading).strong().size(11.5).color(col));
                let pg1 = if st.toa_use_passim { "passim" } else { "2, 4, 7, 9, 12" };
                let l1 = format_leader_line("Kesavananda Bharati v. Kerala", pg1, 48, true, true, leader_key);
                let l2 = format_leader_line("Maneka Gandhi v. Union of India", "3, 11", 48, true, true, leader_key);
                let mut rt1 = RichText::new(l1).family(egui::FontFamily::Monospace).size(10.5).color(col);
                if st.toa_keep_original_fmt {
                    rt1 = rt1.italics();
                }
                ui.label(rt1);
                ui.label(RichText::new(l2).family(egui::FontFamily::Monospace).size(10.5).color(col));
                if cat_name == "All" {
                    ui.add_space(2.0);
                    ui.label(RichText::new("Statutes").strong().size(11.5).color(col));
                    let l3 = format_leader_line("Constitution of India, Art. 21", "4, 8", 48, true, true, leader_key);
                    ui.label(RichText::new(l3).family(egui::FontFamily::Monospace).size(10.5).color(col));
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Category:").size(11.0).strong().color(pal.ink_muted));
                    ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
                        for (i, cat) in TOA_CATEGORIES.iter().enumerate() {
                            ui.selectable_value(&mut st.toa_category, i, *cat);
                        }
                    });
                });
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.checkbox(&mut st.toa_use_passim, "Use passim");
                    ui.checkbox(&mut st.toa_keep_original_fmt, "Keep original formatting");
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Tab leader:");
                        egui::ComboBox::from_id_salt("bo-subtoa-leader")
                            .selected_text(TAB_LEADERS[st.toa_tab_leader].1)
                            .width(120.0)
                            .show_ui(ui, |ui| {
                                for (i, (_, lbl)) in TAB_LEADERS.iter().enumerate() {
                                    ui.selectable_value(&mut st.toa_tab_leader, i, *lbl);
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        ui.label("Formats:");
                        egui::ComboBox::from_id_salt("bo-subtoa-format")
                            .selected_text(fmt_name)
                            .width(120.0)
                            .show_ui(ui, |ui| {
                                for (i, f) in TOA_FORMATS.iter().enumerate() {
                                    ui.selectable_value(&mut st.toa_format, i, *f);
                                }
                            });
                    });
                });
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Mark Citation…").clicked() {
                    open_mark_citation = true;
                    keep = false;
                }
                if ui.button("Modify…").clicked() {
                    st.toa_modify_open = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                    if accent_button(ui, "OK", pal) {
                        let params = build_toa_params(st);
                        match session.run("references.tableOfAuthorities", &params) {
                            Ok(_) => {
                                let base = format!("Inserted Table of Authorities ({cat_name})");
                                status = Some(match flush_pending_style_mods(
                                    session,
                                    &mut st.pending_style_mods,
                                    &["ListEntry"],
                                ) {
                                    Ok(0) => base,
                                    Ok(n) => format!("{base} (applied {n} queued style update(s))"),
                                    Err(e) => format!("{base} (style warning: {e})"),
                                });
                                changed = true;
                                keep = false;
                            }
                            Err(e) => st.toa_feedback = format!("{e}"),
                        }
                    }
                });
            });
            if !st.toa_feedback.is_empty() {
                ui.label(RichText::new(&st.toa_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    if st.toa_modify_open {
        let mut open = st.toa_modify_open;
        show_style_modify_subdialog(
            ctx,
            pal,
            "bo-submodal-toa-modify",
            "Modify Table of Authorities Style",
            "ListEntry",
            &mut st.toa_modify_style,
            &mut open,
            session,
            &mut st.toa_feedback,
            &mut st.pending_style_mods,
        );
        st.toa_modify_open = open;
    }

    (keep, status, changed, open_mark_citation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_leader_line_formats_all_modes() {
        let dotted = format_leader_line("Figure 1: Chart", "4", 26, true, true, "dot");
        assert!(dotted.starts_with("Figure 1: Chart "));
        assert!(dotted.ends_with(" 4"));
        assert!(dotted.contains("..."));

        let dashed = format_leader_line("Section A", "12", 20, true, true, "hyphen");
        assert!(dashed.contains("---"));

        let no_align = format_leader_line("Section A", "12", 30, true, false, "dot");
        assert_eq!(no_align, "Section A 12");

        let no_page = format_leader_line("Section A", "12", 30, false, true, "dot");
        assert_eq!(no_page, "Section A");

        let none_leader = format_leader_line("Hi", "9", 10, true, true, "none");
        assert_eq!(none_leader, "Hi       9");
    }

    #[test]
    fn param_builders_match_engine_contracts() {
        let mut st = RefSubDialogsState::default();
        st.tof_label = "Table".into();
        st.tof_format = 1; // Classic
        st.tof_include_label = false;
        st.tof_tab_leader = 2; // underscore
        st.tof_use_hyperlinks = false;
        st.tof_build_from_style = true;
        st.tof_selected_style = "Caption".into();
        st.tof_use_table_entry_fields = true;
        st.tof_field_id = "T".into();
        let tof = build_tof_params(&st);
        assert_eq!(tof["label"], "Table");
        assert_eq!(tof["format"], "Classic");
        assert_eq!(tof["includeLabel"], false);
        assert_eq!(tof["pageNumbers"], true);
        assert_eq!(tof["rightAlign"], true);
        assert_eq!(tof["tabLeader"], "underscore");
        assert_eq!(tof["hyperlinks"], false);
        assert_eq!(tof["style"], "Caption");
        assert_eq!(tof["tableEntryFields"], true);
        assert_eq!(tof["fieldId"], "T");

        st.toc_title = "Table of Contents".into();
        st.toc_format = 2; // Distinctive
        st.toc_show_levels = 5;
        st.toc_opt_tc_fields = true;
        st.toc_style_levels.push(("Chapter".into(), 1));
        let toc = build_toc_params(&st);
        assert_eq!(toc["title"], "Table of Contents");
        assert_eq!(toc["format"], "Distinctive");
        assert_eq!(toc["levels"], 5);
        assert_eq!(toc["tcFields"], true);
        assert_eq!(toc["styleLevels"]["Chapter"], 1);

        st.idx_type = 1; // runIn
        st.idx_format = 3; // Modern
        st.idx_columns = 3;
        st.idx_right_align = true;
        st.idx_tab_leader = 1; // hyphen
        let idx = build_index_params(&st);
        assert_eq!(idx["type"], "runIn");
        assert_eq!(idx["format"], "Modern");
        assert_eq!(idx["columns"], 3);
        assert_eq!(idx["rightAlign"], true);
        assert_eq!(idx["tabLeader"], "hyphen");

        st.toa_category = 2; // Statutes
        let toa = build_toa_params(&st);
        assert_eq!(toa["category"], "Statutes");
        assert_eq!(toa["usePassim"], true);

        // Verify engine accepts every extended payload cleanly.
        let mut session = Session::new(wordcraft_doc::Document::from_text("Heading"));
        assert!(session.run("references.tableOfFigures", &tof).is_ok());
        assert!(session.run("references.toc", &toc).is_ok());
        assert!(session.run("references.index", &idx).is_ok());
    }
}
