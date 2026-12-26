//! Native Word 2007 core-tab subfunction modals for Writer:
//! - **Borders and Shading** (`para.borders`, `table.borders`, `design.pageBorders`, `para.shading`, `table.shading`)
//! - **Custom Watermark** (`design.watermark` + `Watermark` font/size/semitransparent settings)
//! - **Drop Cap** (`insert.dropCap`)
//! - **Columns** (`layout.columns`)
//! - **Envelopes and Labels** (`mailings.envelopes`, `mailings.labels`)
//! - **Restrict Formatting and Editing** (`review.restrict`)

use bharat_design::{Palette, accent_button, section_header};
use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Key, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use serde_json::{Map, Value, json};
use wordcraft_engine::Session;

/// Which Word 2007 Writer core-tab subdialog is currently open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WriterSubModal {
    #[default]
    None,
    BordersAndShading,
    CustomWatermark,
    DropCap,
    Columns,
    EnvelopesLabels,
    RestrictEditing,
}

/// Persistent UI state for all six Word 2007 Writer core-tab subdialogs.
#[derive(Clone, Debug)]
pub struct WriterSubDialogsState {
    // ── Borders & Shading ──────────────────────────────────────────────────
    /// Active tab: 0 = Borders, 1 = Page Border, 2 = Shading.
    pub bs_tab: u8,
    /// Setting: 0 = None, 1 = Box, 2 = Shadow, 3 = 3-D, 4 = Custom.
    pub bs_setting: u8,
    /// Index into `BORDER_STYLES`.
    pub bs_style_idx: usize,
    /// Hex colour string without `#` (e.g. `"1E293B"`).
    pub bs_color_hex: String,
    /// Index into `BORDER_WIDTHS_PT`.
    pub bs_width_idx: usize,
    /// Individual side toggles: top, bottom, left, right.
    pub bs_top: bool,
    pub bs_bottom: bool,
    pub bs_left: bool,
    pub bs_right: bool,
    /// Index into `PAGE_BORDER_ART` (0 = None).
    pub bs_art_idx: usize,
    /// Apply-to index for Borders/Shading tabs: 0 = Paragraph, 1 = Table.
    pub bs_apply_elem: usize,
    /// Apply-to index for Page Border tab: 0 = Whole document, 1 = This section.
    pub bs_apply_page: usize,
    /// Shading fill hex colour without `#` (empty when `bs_shading_none`).
    pub bs_shading_hex: String,
    pub bs_shading_none: bool,
    pub bs_feedback: String,

    // ── Custom Watermark ───────────────────────────────────────────────────
    pub wm_enabled: bool,
    /// Index into `WATERMARK_PRESETS`.
    pub wm_preset_idx: usize,
    pub wm_text: String,
    /// Index into `WATERMARK_FONTS`.
    pub wm_font_idx: usize,
    /// Index into `WATERMARK_SIZES` (0 = Auto).
    pub wm_size_idx: usize,
    pub wm_color_hex: String,
    pub wm_semitransparent: bool,
    pub wm_diagonal: bool,
    pub wm_feedback: String,

    // ── Drop Cap ───────────────────────────────────────────────────────────
    /// Position: 0 = None, 1 = Dropped, 2 = In margin.
    pub dc_position: u8,
    /// Index into `DROP_CAP_FONTS` (0 = Document font).
    pub dc_font_idx: usize,
    pub dc_lines: u8,
    pub dc_distance_pt: f32,
    pub dc_feedback: String,

    // ── Columns ────────────────────────────────────────────────────────────
    /// Preset: 0 = One, 1 = Two, 2 = Three, 3 = Left, 4 = Right, 5 = Custom.
    pub col_preset: u8,
    pub col_count: u8,
    pub col_equal_width: bool,
    pub col_spacing_pt: f32,
    pub col_line_between: bool,
    /// Apply-to: 0 = Whole document, 1 = This section, 2 = This point forward.
    pub col_apply_to: usize,
    /// Relative width ratios when unequal columns are configured manually.
    pub col_custom_widths_pt: [f32; 6],
    pub col_feedback: String,

    // ── Envelopes & Labels ─────────────────────────────────────────────────
    /// Active tab: 0 = Envelopes, 1 = Labels.
    pub el_tab: u8,
    pub env_delivery: String,
    pub env_return: String,
    /// Index into `ENVELOPE_PRESETS`.
    pub env_size_idx: usize,
    pub lbl_text: String,
    /// Index into `LABEL_PRESETS`.
    pub lbl_preset_idx: usize,
    pub lbl_from_recipients: bool,
    pub lbl_single_mode: bool,
    pub lbl_single_row: u8,
    pub lbl_single_col: u8,
    pub el_feedback: String,

    // ── Restrict Formatting & Editing ──────────────────────────────────────
    pub restrict_formatting: bool,
    pub restrict_editing_enabled: bool,
    /// Index into `RESTRICT_MODES`.
    pub restrict_mode_idx: usize,
    pub restrict_password: String,
    pub restrict_password_confirm: String,
    pub restrict_stop_password: String,
    pub restrict_feedback: String,
}

impl Default for WriterSubDialogsState {
    fn default() -> Self {
        Self {
            bs_tab: 0,
            bs_setting: 1,
            bs_style_idx: 0,
            bs_color_hex: "1E293B".into(),
            bs_width_idx: 2,
            bs_top: true,
            bs_bottom: true,
            bs_left: true,
            bs_right: true,
            bs_art_idx: 0,
            bs_apply_elem: 0,
            bs_apply_page: 0,
            bs_shading_hex: "FEF3C7".into(),
            bs_shading_none: false,
            bs_feedback: String::new(),

            wm_enabled: true,
            wm_preset_idx: 1,
            wm_text: "DRAFT".into(),
            wm_font_idx: 0,
            wm_size_idx: 0,
            wm_color_hex: "C0C0C0".into(),
            wm_semitransparent: true,
            wm_diagonal: true,
            wm_feedback: String::new(),

            dc_position: 1,
            dc_font_idx: 0,
            dc_lines: 3,
            dc_distance_pt: 0.0,
            dc_feedback: String::new(),

            col_preset: 1,
            col_count: 2,
            col_equal_width: true,
            col_spacing_pt: 36.0,
            col_line_between: false,
            col_apply_to: 0,
            col_custom_widths_pt: [216.0, 216.0, 140.0, 100.0, 80.0, 68.0],
            col_feedback: String::new(),

            el_tab: 0,
            env_delivery: "Recipient Name\n123 MG Road\nBengaluru 560001".into(),
            env_return: "Your Name\n45 Connaught Place\nNew Delhi 110001".into(),
            env_size_idx: 0,
            lbl_text: "Recipient Name\n123 MG Road\nBengaluru 560001".into(),
            lbl_preset_idx: 0,
            lbl_from_recipients: false,
            lbl_single_mode: false,
            lbl_single_row: 1,
            lbl_single_col: 1,
            el_feedback: String::new(),

            restrict_formatting: false,
            restrict_editing_enabled: true,
            restrict_mode_idx: 0,
            restrict_password: String::new(),
            restrict_password_confirm: String::new(),
            restrict_stop_password: String::new(),
            restrict_feedback: String::new(),
        }
    }
}

// ── Static option tables ────────────────────────────────────────────────────

const BORDER_SETTINGS: &[&str] = &["None", "Box", "Shadow", "3-D", "Custom"];

const BORDER_STYLES: &[(&str, &str)] = &[
    ("single", "Single solid"),
    ("double", "Double line"),
    ("dotted", "Dotted"),
    ("dashed", "Dashed"),
    ("thick", "Thick solid"),
    ("triple", "Triple line"),
    ("dotDash", "Dot-dash"),
    ("wave", "Wave"),
];

const BORDER_WIDTHS_PT: &[f32] = &[0.25, 0.5, 0.75, 1.0, 1.5, 2.25, 3.0, 4.5, 6.0];

const PAGE_BORDER_ART: &[(&str, &str, &str, &str)] = &[
    ("none", "(none)", "single", "1E293B"),
    ("classic-double", "Classic Double", "double", "1E293B"),
    ("thick-thin", "Thick-Thin Frame", "thick", "0F172A"),
    ("ashoka-gold", "Ashoka Gold", "triple", "B45309"),
    ("saffron-wave", "Saffron Wave", "wave", "EA580C"),
    ("temple-emerald", "Temple Emerald", "double", "047857"),
    ("royal-maroon", "Royal Maroon", "thick", "881337"),
    ("dot-dash-festive", "Festive Dot-Dash", "dotDash", "4338CA"),
    ("stars-ink", "Dotted Ribbon", "dotted", "1E3A8A"),
];

const COLOR_SWATCHES: &[(&str, &str)] = &[
    ("1E293B", "Slate Ink"),
    ("0F172A", "Charcoal"),
    ("DC2626", "Crimson"),
    ("EA580C", "Saffron"),
    ("B45309", "Gold"),
    ("047857", "Emerald"),
    ("1D4ED8", "Royal Blue"),
    ("4338CA", "Indigo"),
    ("881337", "Maroon"),
    ("64748B", "Steel"),
    ("C0C0C0", "Silver"),
    ("FEF3C7", "Cream"),
    ("DBEAFE", "Sky Tint"),
    ("DCFCE7", "Mint Tint"),
    ("FCE7F3", "Rose Tint"),
    ("F1F5F9", "Soft Grey"),
];

const WATERMARK_PRESETS: &[&str] = &[
    "CONFIDENTIAL",
    "DRAFT",
    "URGENT",
    "DO NOT COPY",
    "SAMPLE",
    "TOP SECRET",
];

const WATERMARK_FONTS: &[&str] = &[
    "Calibri",
    "Georgia",
    "Times New Roman",
    "Arial",
    "Verdana",
    "Noto Sans",
    "Noto Sans Devanagari",
];

const WATERMARK_SIZES: &[(u16, &str)] = &[
    (0, "Auto"),
    (36, "36 pt"),
    (48, "48 pt"),
    (60, "60 pt"),
    (72, "72 pt"),
    (96, "96 pt"),
    (120, "120 pt"),
    (144, "144 pt"),
];

const DROP_CAP_FONTS: &[&str] = &[
    "(Document font)",
    "Georgia",
    "Times New Roman",
    "Calibri",
    "Arial",
    "Noto Serif",
    "Noto Sans Devanagari",
];

const ENVELOPE_PRESETS: &[(&str, &str, f32, f32)] = &[
    ("DL", "DL (220 × 110 mm)", 623.6, 311.8),
    ("C5", "C5 (229 × 162 mm)", 649.1, 459.2),
    ("#10", "#10 (9.5 × 4.125 in)", 684.0, 297.0),
];

const LABEL_PRESETS: &[(&str, &str, u8, u8)] = &[
    ("letter-3x10", "3×10 (Letter Address)", 10, 3),
    ("a4-2x7", "2×7 (A4 Address)", 7, 2),
    ("a4-2x4", "2×4 (A4 Shipping)", 4, 2),
];

const RESTRICT_MODES: &[(&str, &str)] = &[
    ("readOnly", "No changes (Read only)"),
    ("trackedChanges", "Tracked changes"),
    ("comments", "Comments"),
    ("forms", "Filling in forms"),
];

// ── Public entry point ──────────────────────────────────────────────────────

/// Render the active Word 2007 core-tab Writer subdialog.
///
/// Returns `(keep_open, status_msg, doc_changed)`.
pub fn show_writer_submodal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterSubDialogsState,
    modal: WriterSubModal,
) -> (bool, Option<String>, bool) {
    match modal {
        WriterSubModal::None => (false, None, false),
        WriterSubModal::BordersAndShading => show_borders_shading_modal(ctx, pal, session, st),
        WriterSubModal::CustomWatermark => show_watermark_modal(ctx, pal, session, st),
        WriterSubModal::DropCap => show_drop_cap_modal(ctx, pal, session, st),
        WriterSubModal::Columns => show_columns_modal(ctx, pal, session, st),
        WriterSubModal::EnvelopesLabels => show_envelopes_labels_modal(ctx, pal, session, st),
        WriterSubModal::RestrictEditing => show_restrict_editing_modal(ctx, pal, session, st),
    }
}

// ── Shared chrome & colour helpers ──────────────────────────────────────────

fn modal_frame(pal: &Palette) -> egui::Frame {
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

fn esc_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(Key::Escape))
}

fn tab_button(ui: &mut Ui, pal: &Palette, active: bool, label: &str) -> bool {
    let fill = if active { pal.accent_soft } else { pal.card_alt };
    let stroke = Stroke::new(1.0, if active { pal.accent } else { pal.divider });
    let ink = if active { pal.accent } else { pal.ink };
    ui.add(
        egui::Button::new(RichText::new(label).size(12.0).strong().color(ink))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(88.0, 26.0)),
    )
    .clicked()
}

fn normalized_hex(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('#');
    if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        trimmed.to_ascii_uppercase()
    } else {
        fallback.to_string()
    }
}

fn parse_hex_color32(raw: &str, fallback: Color32) -> Color32 {
    let hex = raw.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return fallback;
    }
    let Ok(r) = u8::from_str_radix(&hex[0..2], 16) else { return fallback };
    let Ok(g) = u8::from_str_radix(&hex[2..4], 16) else { return fallback };
    let Ok(b) = u8::from_str_radix(&hex[4..6], 16) else { return fallback };
    Color32::from_rgb(r, g, b)
}

fn color_swatch_strip(ui: &mut Ui, pal: &Palette, hex: &mut String, id_prefix: &'static str) {
    let cur = normalized_hex(hex, "");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        for (idx, (code, label)) in COLOR_SWATCHES.iter().enumerate() {
            let swatch = parse_hex_color32(code, pal.ink);
            let selected = cur.eq_ignore_ascii_case(code);
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            let resp = ui.interact(rect, Id::unique((id_prefix, idx)), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::same(3), swatch);
            let stroke = if selected {
                Stroke::new(2.0, pal.accent)
            } else {
                Stroke::new(1.0, pal.divider)
            };
            ui.painter().rect_stroke(rect, CornerRadius::same(3), stroke, StrokeKind::Inside);
            if resp.on_hover_text(*label).clicked() {
                *hex = (*code).to_string();
            }
        }
    });
}

fn draw_paper_line_stack(painter: &egui::Painter, rect: Rect, rows: usize, color: Color32) {
    if rows == 0 {
        return;
    }
    let step = (rect.height() / rows as f32).max(3.5);
    for i in 0..rows {
        let y = rect.min.y + step * (i as f32 + 0.5);
        if y > rect.max.y - 1.0 {
            break;
        }
        let width_frac = if i + 1 == rows { 0.62 } else { 0.94 - ((i % 3) as f32 * 0.06) };
        let x1 = rect.min.x + rect.width() * width_frac;
        painter.line_segment([Pos2::new(rect.min.x, y), Pos2::new(x1, y)], Stroke::new(1.5, color));
    }
}

fn draw_feedback_bar(ui: &mut Ui, pal: &Palette, text: &str) {
    if text.is_empty() {
        return;
    }
    let is_err = text.to_ascii_lowercase().contains("fail")
        || text.to_ascii_lowercase().contains("error")
        || text.to_ascii_lowercase().contains("incorrect")
        || text.to_ascii_lowercase().contains("mismatch")
        || text.to_ascii_lowercase().contains("can't")
        || text.to_ascii_lowercase().contains("empty");
    let col = if is_err { pal.danger } else { pal.success };
    ui.label(RichText::new(text).size(11.5).color(col));
}

// ── Pure JSON command builders (shared by UI + unit tests) ──────────────────

/// Compute per-side border widths `(top, bottom, left, right)` for Box / Shadow / 3-D presets.
fn border_side_widths(setting: u8, width: f32) -> (f32, f32, f32, f32) {
    match setting {
        // Shadow: heavier bottom and right edges.
        2 => (width, (width * 1.75).min(6.0), width, (width * 1.75).min(6.0)),
        // 3-D: lighter top/left highlight edges vs heavier bottom/right shadow edges.
        3 => (
            (width * 0.65).max(0.25),
            (width * 1.5).min(6.0),
            (width * 0.65).max(0.25),
            (width * 1.5).min(6.0),
        ),
        _ => (width, width, width, width),
    }
}

/// Build the `sides` JSON map used by `para.borders` and `design.pageBorders`.
pub fn build_border_sides_json(st: &WriterSubDialogsState) -> Value {
    let style = BORDER_STYLES.get(st.bs_style_idx).map_or("single", |(id, _)| *id);
    let width = BORDER_WIDTHS_PT.get(st.bs_width_idx).copied().unwrap_or(0.75);
    let color = normalized_hex(&st.bs_color_hex, "1E293B");
    let (top_w, bottom_w, left_w, right_w) = border_side_widths(st.bs_setting, width);
    let mut sides = Map::new();
    for (name, enabled, w) in [
        ("top", st.bs_top, top_w),
        ("bottom", st.bs_bottom, bottom_w),
        ("left", st.bs_left, left_w),
        ("right", st.bs_right, right_w),
    ] {
        sides.insert(
            name.into(),
            if enabled {
                json!({ "style": style, "width": w, "color": color })
            } else {
                Value::Null
            },
        );
    }
    Value::Object(sides)
}

/// Build params for `design.pageBorders`.
pub fn build_page_borders_params(st: &WriterSubDialogsState) -> Value {
    let apply_to = if st.bs_apply_page == 0 { "document" } else { "section" };
    if st.bs_art_idx > 0
        && let Some((art_id, _, _, _)) = PAGE_BORDER_ART.get(st.bs_art_idx)
    {
        return json!({ "art": *art_id, "applyTo": apply_to });
    }
    if st.bs_setting == 0 || (!st.bs_top && !st.bs_bottom && !st.bs_left && !st.bs_right) {
        return json!({ "kind": "none", "applyTo": apply_to });
    }
    json!({
        "sides": build_border_sides_json(st),
        "applyTo": apply_to,
    })
}

/// Build params for `para.borders`.
pub fn build_para_borders_params(st: &WriterSubDialogsState) -> Value {
    if st.bs_setting == 0 || (!st.bs_top && !st.bs_bottom && !st.bs_left && !st.bs_right) {
        return json!({ "kind": "none" });
    }
    json!({ "sides": build_border_sides_json(st) })
}

/// Build params for `design.watermark`.
pub fn build_watermark_params(st: &WriterSubDialogsState) -> Value {
    if !st.wm_enabled || st.wm_text.trim().is_empty() {
        return json!({ "remove": true });
    }
    let font = WATERMARK_FONTS.get(st.wm_font_idx).copied().unwrap_or("Calibri");
    let pt = WATERMARK_SIZES.get(st.wm_size_idx).map_or(0, |(s, _)| *s);
    let mut obj = json!({
        "text": st.wm_text.trim(),
        "diagonal": st.wm_diagonal,
        "color": normalized_hex(&st.wm_color_hex, "C0C0C0"),
        "font": font,
        "semitransparent": st.wm_semitransparent,
    });
    if pt > 0 {
        obj["size"] = json!(pt);
    }
    obj
}

/// Build params for `insert.dropCap`.
pub fn build_drop_cap_params(st: &WriterSubDialogsState) -> Value {
    match st.dc_position {
        0 => json!({ "position": "none" }),
        pos => {
            let mode = if pos == 2 { "margin" } else { "dropped" };
            let mut obj = Map::new();
            obj.insert("position".into(), json!(mode));
            obj.insert("lines".into(), json!(st.dc_lines.clamp(1, 10)));
            obj.insert("distance".into(), json!(st.dc_distance_pt.clamp(0.0, 72.0)));
            if st.dc_font_idx > 0
                && let Some(font) = DROP_CAP_FONTS.get(st.dc_font_idx)
            {
                obj.insert("font".into(), json!(*font));
            }
            Value::Object(obj)
        }
    }
}

/// Build params for `layout.columns`.
pub fn build_columns_params(st: &WriterSubDialogsState, page_text_w: f32) -> Value {
    let apply = match st.col_apply_to {
        0 => "document",
        1 => "section",
        _ => "forward",
    };
    let space = st.col_spacing_pt.clamp(0.0, 144.0);
    let mut obj = Map::new();
    obj.insert("space".into(), json!(space));
    obj.insert("separator".into(), json!(st.col_line_between));
    obj.insert("apply".into(), json!(apply));

    if st.col_preset == 3 && !st.col_equal_width {
        obj.insert("count".into(), json!(2));
        obj.insert("preset".into(), json!("left"));
    } else if st.col_preset == 4 && !st.col_equal_width {
        obj.insert("count".into(), json!(2));
        obj.insert("preset".into(), json!("right"));
    } else if !st.col_equal_width && st.col_count >= 2 {
        let count = st.col_count.clamp(2, 6) as usize;
        let avail = (page_text_w - space * (count.saturating_sub(1) as f32)).max(count as f32 * 36.0);
        let raw_sum: f32 = st.col_custom_widths_pt[..count].iter().map(|w| w.max(18.0)).sum();
        let widths: Vec<Value> = (0..count)
            .map(|i| {
                let w = (st.col_custom_widths_pt[i].max(18.0) / raw_sum.max(1.0)) * avail;
                let gap = if i + 1 < count { space } else { 0.0 };
                json!([((w * 10.0).round() / 10.0), gap])
            })
            .collect();
        obj.insert("count".into(), json!(count));
        obj.insert("widths".into(), Value::Array(widths));
    } else {
        obj.insert("count".into(), json!(st.col_count.clamp(1, 6)));
    }
    Value::Object(obj)
}

/// Build params for `mailings.envelopes`.
pub fn build_envelope_params(st: &WriterSubDialogsState, add_to_doc: bool) -> Value {
    let size = ENVELOPE_PRESETS.get(st.env_size_idx).map_or("DL", |(id, ..)| *id);
    json!({
        "delivery": st.env_delivery,
        "return": st.env_return,
        "size": size,
        "add": add_to_doc,
    })
}

/// Build params for `mailings.labels`.
pub fn build_labels_params(st: &WriterSubDialogsState) -> Value {
    let (product, _, rows, cols) = LABEL_PRESETS.get(st.lbl_preset_idx).copied().unwrap_or(LABEL_PRESETS[0]);
    let mut obj = Map::new();
    obj.insert("product".into(), json!(product));
    if st.lbl_from_recipients {
        obj.insert("fromRecipients".into(), json!(true));
    } else {
        obj.insert("text".into(), json!(st.lbl_text));
    }
    if st.lbl_single_mode {
        obj.insert(
            "single".into(),
            json!({
                "row": st.lbl_single_row.clamp(1, rows),
                "col": st.lbl_single_col.clamp(1, cols),
            }),
        );
    }
    Value::Object(obj)
}

/// Build params for starting protection with `review.restrict`.
pub fn build_restrict_params(st: &WriterSubDialogsState) -> Value {
    let mode = if st.restrict_editing_enabled {
        RESTRICT_MODES.get(st.restrict_mode_idx).map_or("readOnly", |(id, _)| *id)
    } else {
        "none"
    };
    let mut obj = Map::new();
    obj.insert("mode".into(), json!(mode));
    obj.insert("formatting".into(), json!(st.restrict_formatting));
    if !st.restrict_password.is_empty() {
        obj.insert("password".into(), json!(st.restrict_password));
    }
    Value::Object(obj)
}

// ── 1. Borders & Shading ────────────────────────────────────────────────────

fn set_bs_setting(st: &mut WriterSubDialogsState, setting: u8) {
    st.bs_setting = setting;
    match setting {
        0 => {
            st.bs_top = false;
            st.bs_bottom = false;
            st.bs_left = false;
            st.bs_right = false;
        }
        1..=3 => {
            st.bs_top = true;
            st.bs_bottom = true;
            st.bs_left = true;
            st.bs_right = true;
        }
        _ => {}
    }
}

fn draw_styled_edge(painter: &egui::Painter, p0: Pos2, p1: Pos2, style: &str, stroke: Stroke) {
    let horizontal = (p1.y - p0.y).abs() < (p1.x - p0.x).abs();
    let perp = if horizontal { Vec2::new(0.0, 1.0) } else { Vec2::new(1.0, 0.0) };
    match style {
        "double" => {
            let thin = Stroke::new((stroke.width * 0.55).max(1.0), stroke.color);
            painter.line_segment([p0 - perp * 1.6, p1 - perp * 1.6], thin);
            painter.line_segment([p0 + perp * 1.6, p1 + perp * 1.6], thin);
        }
        "triple" => {
            let thin = Stroke::new(1.0, stroke.color);
            painter.line_segment([p0 - perp * 2.4, p1 - perp * 2.4], thin);
            painter.line_segment([p0, p1], thin);
            painter.line_segment([p0 + perp * 2.4, p1 + perp * 2.4], thin);
        }
        "dotted" | "dashed" | "dotDash" => {
            let len = (p1 - p0).length();
            let dir = if len > 0.001 { (p1 - p0) / len } else { Vec2::ZERO };
            let (dash, gap) = match style {
                "dotted" => (2.0_f32, 3.5_f32),
                "dashed" => (7.0_f32, 4.0_f32),
                _ => (7.0_f32, 3.5_f32),
            };
            let mut d = 0.0_f32;
            let mut dot_next = false;
            while d < len {
                let seg = if style == "dotDash" && dot_next { 2.0 } else { dash };
                let end = (d + seg).min(len);
                painter.line_segment([p0 + dir * d, p0 + dir * end], stroke);
                d = end + gap;
                dot_next = !dot_next;
            }
        }
        "wave" => {
            let len = (p1 - p0).length();
            let dir = if len > 0.001 { (p1 - p0) / len } else { Vec2::ZERO };
            let step = 4.0_f32;
            let mut pts = Vec::new();
            let mut d = 0.0_f32;
            let mut idx = 0_i32;
            while d <= len {
                let off = if idx % 2 == 0 { -1.8 } else { 1.8 };
                pts.push(p0 + dir * d + perp * off);
                d += step;
                idx += 1;
            }
            painter.add(egui::Shape::line(pts, stroke));
        }
        "thick" => {
            let thick = Stroke::new((stroke.width + 1.5).max(3.0), stroke.color);
            painter.line_segment([p0, p1], thick);
        }
        _ => {
            painter.line_segment([p0, p1], stroke);
        }
    }
}

fn draw_borders_preview(ui: &mut Ui, pal: &Palette, st: &WriterSubDialogsState) {
    let (outer, _) = ui.allocate_exact_size(Vec2::new(150.0, 120.0), Sense::hover());
    ui.painter().rect_filled(outer, CornerRadius::same(6), pal.card_alt);
    ui.painter().rect_stroke(outer, CornerRadius::same(6), Stroke::new(1.0, pal.divider), StrokeKind::Inside);

    let box_rect = outer.shrink2(Vec2::new(22.0, 20.0));
    let fill = if st.bs_shading_none && st.bs_tab == 2 {
        Color32::WHITE
    } else if st.bs_tab == 2 {
        parse_hex_color32(&st.bs_shading_hex, Color32::WHITE)
    } else {
        Color32::WHITE
    };

    if st.bs_tab != 2 && st.bs_setting == 2 && (st.bs_bottom || st.bs_right) {
        let shadow_rect = box_rect.translate(Vec2::new(4.0, 4.0));
        ui.painter().rect_filled(shadow_rect, CornerRadius::ZERO, Color32::from_rgb(0x64, 0x74, 0x8B));
    }

    ui.painter().rect_filled(box_rect, CornerRadius::ZERO, fill);
    draw_paper_line_stack(ui.painter(), box_rect.shrink(10.0), 4, Color32::from_rgb(0x94, 0xA3, 0xB8));

    let (style_id, color_col, width_px) = if st.bs_tab == 1 && st.bs_art_idx > 0 {
        let (_, _, art_style, art_hex) = PAGE_BORDER_ART[st.bs_art_idx];
        (art_style, parse_hex_color32(art_hex, Color32::BLACK), 2.5_f32)
    } else {
        let sid = BORDER_STYLES.get(st.bs_style_idx).map_or("single", |(id, _)| *id);
        let w = BORDER_WIDTHS_PT.get(st.bs_width_idx).copied().unwrap_or(0.75);
        (sid, parse_hex_color32(&st.bs_color_hex, Color32::from_rgb(0x1E, 0x29, 0x3B)), (w * 1.1).clamp(1.0, 4.5))
    };

    let stroke = Stroke::new(width_px, color_col);
    let draw_all_art = st.bs_tab == 1 && st.bs_art_idx > 0;
    let draw_top = draw_all_art || (st.bs_tab != 2 && st.bs_top);
    let draw_bottom = draw_all_art || (st.bs_tab != 2 && st.bs_bottom);
    let draw_left = draw_all_art || (st.bs_tab != 2 && st.bs_left);
    let draw_right = draw_all_art || (st.bs_tab != 2 && st.bs_right);

    let (tl, tr, bl, br) = (box_rect.left_top(), box_rect.right_top(), box_rect.left_bottom(), box_rect.right_bottom());
    let hi = if st.bs_setting == 3 && !draw_all_art {
        Stroke::new(width_px, color_col.gamma_multiply(0.55))
    } else {
        stroke
    };
    if draw_top {
        draw_styled_edge(ui.painter(), tl, tr, style_id, hi);
    }
    if draw_left {
        draw_styled_edge(ui.painter(), tl, bl, style_id, hi);
    }
    if draw_bottom {
        draw_styled_edge(ui.painter(), bl, br, style_id, stroke);
    }
    if draw_right {
        draw_styled_edge(ui.painter(), tr, br, style_id, stroke);
    }
}

fn draw_border_settings_col(ui: &mut Ui, pal: &Palette, st: &mut WriterSubDialogsState) {
    ui.vertical(|ui| {
        ui.set_min_width(92.0);
        ui.label(RichText::new("Setting").size(11.5).strong().color(pal.ink));
        ui.add_space(4.0);
        for (idx, label) in BORDER_SETTINGS.iter().enumerate() {
            let active = st.bs_setting == idx as u8;
            let fill = if active { pal.accent_soft } else { pal.card_alt };
            let stroke = Stroke::new(1.0, if active { pal.accent } else { pal.divider });
            if ui
                .add(
                    egui::Button::new(RichText::new(*label).size(11.5).color(if active { pal.accent } else { pal.ink }))
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(86.0, 24.0)),
                )
                .clicked()
            {
                st.bs_art_idx = 0;
                set_bs_setting(st, idx as u8);
            }
        }
    });
}

fn draw_border_style_col(ui: &mut Ui, pal: &Palette, st: &mut WriterSubDialogsState) {
    ui.vertical(|ui| {
        ui.set_min_width(185.0);
        ui.label(RichText::new("Style").size(11.5).strong().color(pal.ink));
        egui::ComboBox::from_id_salt(Id::unique("bo-bs-style"))
            .width(175.0)
            .selected_text(BORDER_STYLES.get(st.bs_style_idx).map_or("Single solid", |(_, l)| *l))
            .show_ui(ui, |ui| {
                for (i, (_, label)) in BORDER_STYLES.iter().enumerate() {
                    if ui.selectable_value(&mut st.bs_style_idx, i, *label).clicked() {
                        st.bs_art_idx = 0;
                    }
                }
            });

        ui.add_space(4.0);
        ui.label(RichText::new("Width").size(11.5).strong().color(pal.ink));
        let cur_w = BORDER_WIDTHS_PT.get(st.bs_width_idx).copied().unwrap_or(0.75);
        egui::ComboBox::from_id_salt(Id::unique("bo-bs-width"))
            .width(175.0)
            .selected_text(format!("{cur_w:.2} pt"))
            .show_ui(ui, |ui| {
                for (i, w) in BORDER_WIDTHS_PT.iter().enumerate() {
                    if ui.selectable_value(&mut st.bs_width_idx, i, format!("{w:.2} pt")).clicked() {
                        st.bs_art_idx = 0;
                    }
                }
            });

        ui.add_space(4.0);
        ui.label(RichText::new("Color (hex)").size(11.5).strong().color(pal.ink));
        ui.add(TextEdit::singleline(&mut st.bs_color_hex).desired_width(90.0).hint_text("1E293B"));
        color_swatch_strip(ui, pal, &mut st.bs_color_hex, "bo-bs-swatch");

        if st.bs_tab == 1 {
            ui.add_space(4.0);
            ui.label(RichText::new("Art (Page Border preset)").size(11.5).strong().color(pal.ink));
            let art_label = PAGE_BORDER_ART.get(st.bs_art_idx).map_or("(none)", |(_, l, ..)| *l);
            egui::ComboBox::from_id_salt(Id::unique("bo-bs-art"))
                .width(175.0)
                .selected_text(art_label)
                .show_ui(ui, |ui| {
                    for (i, (_, label, ..)) in PAGE_BORDER_ART.iter().enumerate() {
                        if ui.selectable_value(&mut st.bs_art_idx, i, *label).clicked() && i > 0 {
                            set_bs_setting(st, 1);
                        }
                    }
                });
        }
    });
}

fn draw_border_preview_col(ui: &mut Ui, pal: &Palette, st: &mut WriterSubDialogsState) {
    ui.vertical(|ui| {
        ui.label(RichText::new("Preview").size(11.5).strong().color(pal.ink));
        draw_borders_preview(ui, pal, st);
        if st.bs_tab != 2 {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.selectable_label(st.bs_top, "Top").clicked() {
                    st.bs_top = !st.bs_top;
                    st.bs_art_idx = 0;
                    st.bs_setting = 4;
                }
                if ui.selectable_label(st.bs_bottom, "Bottom").clicked() {
                    st.bs_bottom = !st.bs_bottom;
                    st.bs_art_idx = 0;
                    st.bs_setting = 4;
                }
                if ui.selectable_label(st.bs_left, "Left").clicked() {
                    st.bs_left = !st.bs_left;
                    st.bs_art_idx = 0;
                    st.bs_setting = 4;
                }
                if ui.selectable_label(st.bs_right, "Right").clicked() {
                    st.bs_right = !st.bs_right;
                    st.bs_art_idx = 0;
                    st.bs_setting = 4;
                }
            });
        }
        ui.add_space(4.0);
        ui.label(RichText::new("Apply to").size(11.5).strong().color(pal.ink));
        if st.bs_tab == 1 {
            let label = if st.bs_apply_page == 0 { "Whole document" } else { "This section" };
            egui::ComboBox::from_id_salt(Id::unique("bo-bs-apply-page"))
                .width(145.0)
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.bs_apply_page, 0, "Whole document");
                    ui.selectable_value(&mut st.bs_apply_page, 1, "This section");
                });
        } else {
            let label = if st.bs_apply_elem == 0 { "Paragraph" } else { "Table" };
            egui::ComboBox::from_id_salt(Id::unique("bo-bs-apply-elem"))
                .width(145.0)
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.bs_apply_elem, 0, "Paragraph");
                    ui.selectable_value(&mut st.bs_apply_elem, 1, "Table");
                });
        }
    });
}

fn draw_shading_tab(ui: &mut Ui, pal: &Palette, st: &mut WriterSubDialogsState) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_min_width(275.0);
            ui.label(RichText::new("Fill").size(11.5).strong().color(pal.ink));
            ui.checkbox(&mut st.bs_shading_none, "No Color (clear shading)");
            ui.add_enabled_ui(!st.bs_shading_none, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Hex:");
                    ui.add(TextEdit::singleline(&mut st.bs_shading_hex).desired_width(90.0).hint_text("FEF3C7"));
                });
                color_swatch_strip(ui, pal, &mut st.bs_shading_hex, "bo-sh-swatch");
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Pattern").size(11.5).strong().color(pal.ink));
            ui.label(
                RichText::new(if st.bs_shading_none { "Clear (transparent)" } else { "Solid (100%)" })
                    .size(11.5)
                    .color(pal.ink_muted),
            );
        });
        ui.add_space(12.0);
        draw_border_preview_col(ui, pal, st);
    });
}

fn apply_table_borders(session: &mut Session, st: &WriterSubDialogsState) -> Result<(), String> {
    let style = BORDER_STYLES.get(st.bs_style_idx).map_or("single", |(id, _)| *id);
    let width = BORDER_WIDTHS_PT.get(st.bs_width_idx).copied().unwrap_or(0.75);
    let color = normalized_hex(&st.bs_color_hex, "1E293B");
    let sides = [st.bs_top, st.bs_bottom, st.bs_left, st.bs_right];
    if st.bs_setting == 0 || !sides.iter().any(|b| *b) {
        return session.run("table.borders", &json!({ "kind": "none" })).map(|_| ()).map_err(|e| e.to_string());
    }
    let (top_w, bottom_w, left_w, right_w) = border_side_widths(st.bs_setting, width);
    let uniform = sides.iter().all(|b| *b)
        && (top_w - bottom_w).abs() < f32::EPSILON
        && (top_w - left_w).abs() < f32::EPSILON
        && (top_w - right_w).abs() < f32::EPSILON;
    if uniform {
        session
            .run("table.borders", &json!({ "kind": "outside", "style": style, "width": width, "color": color }))
            .map_err(|e| e.to_string())?;
    } else {
        session.run("table.borders", &json!({ "kind": "none" })).map_err(|e| e.to_string())?;
        for (enabled, kind, w) in [
            (st.bs_top, "top", top_w),
            (st.bs_bottom, "bottom", bottom_w),
            (st.bs_left, "left", left_w),
            (st.bs_right, "right", right_w),
        ] {
            if enabled {
                session
                    .run("table.borders", &json!({ "kind": kind, "style": style, "width": w, "color": color }))
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    // Persist the chosen BorderStyle and differentiated Box/Shadow/3-D widths directly on the
    // table, because `table.borders` currently always writes `BorderStyle::Single`.
    if let Some((table_path, _, _)) = session.sel.focus.path.cell()
        && let Ok(tbl) = session.doc.table_mut(session.sel.focus.story, &table_path)
    {
        let border_style = wordcraft_doc::props::BorderStyle::from_ooxml(style);
        let rgb = wordcraft_doc::props::Rgb::parse(&color);
        let none = wordcraft_doc::props::Border {
            style: wordcraft_doc::props::BorderStyle::None,
            width: 0.0,
            color: None,
            space: 0.0,
        };
        let mk = |enabled: bool, w: f32| {
            if enabled {
                wordcraft_doc::props::Border { style: border_style, width: w, color: rgb, space: 0.0 }
            } else {
                none
            }
        };
        tbl.props.borders = Some(wordcraft_doc::props::Borders {
            top: Some(mk(st.bs_top, top_w)),
            bottom: Some(mk(st.bs_bottom, bottom_w)),
            left: Some(mk(st.bs_left, left_w)),
            right: Some(mk(st.bs_right, right_w)),
            between: Some(none),
            inside_v: Some(none),
        });
    }
    Ok(())
}

fn apply_borders_shading(session: &mut Session, st: &WriterSubDialogsState) -> Result<String, String> {
    match st.bs_tab {
        0 => {
            if st.bs_apply_elem == 1 {
                apply_table_borders(session, st)?;
                Ok("Applied table borders.".into())
            } else {
                let params = build_para_borders_params(st);
                session.run("para.borders", &params).map_err(|e| e.to_string())?;
                Ok("Applied paragraph borders.".into())
            }
        }
        1 => {
            let params = build_page_borders_params(st);
            session.run("design.pageBorders", &params).map_err(|e| e.to_string())?;
            Ok("Applied page border.".into())
        }
        _ => {
            let color = if st.bs_shading_none {
                Value::Null
            } else {
                json!(normalized_hex(&st.bs_shading_hex, "FEF3C7"))
            };
            if st.bs_apply_elem == 1 {
                session.run("table.shading", &json!({ "color": color })).map_err(|e| e.to_string())?;
                Ok("Applied table shading.".into())
            } else {
                session
                    .run("para.shading", &json!({ "color": color, "paragraph": true }))
                    .map_err(|e| e.to_string())?;
                Ok("Applied paragraph shading.".into())
            }
        }
    }
}

fn show_borders_shading_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterSubDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = !esc_pressed(ctx);
    let mut status = None;
    let mut changed = false;

    egui::Window::new("Borders and Shading")
        .id(Id::unique("bo-modal-borders-shading"))
        .collapsible(false)
        .resizable(false)
        .default_width(520.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            section_header(ui, "Borders and Shading", "Paragraph, table, page borders, and shading fill", pal);
            ui.horizontal(|ui| {
                if tab_button(ui, pal, st.bs_tab == 0, "Borders") {
                    st.bs_tab = 0;
                }
                if tab_button(ui, pal, st.bs_tab == 1, "Page Border") {
                    st.bs_tab = 1;
                }
                if tab_button(ui, pal, st.bs_tab == 2, "Shading") {
                    st.bs_tab = 2;
                }
            });
            ui.separator();

            if st.bs_tab == 2 {
                draw_shading_tab(ui, pal, st);
            } else {
                ui.horizontal_top(|ui| {
                    draw_border_settings_col(ui, pal, st);
                    ui.add_space(10.0);
                    draw_border_style_col(ui, pal, st);
                    ui.add_space(10.0);
                    draw_border_preview_col(ui, pal, st);
                });
            }

            ui.add_space(6.0);
            draw_feedback_bar(ui, pal, &st.bs_feedback);
            ui.separator();
            ui.horizontal(|ui| {
                if accent_button(ui, "OK", pal) {
                    match apply_borders_shading(session, st) {
                        Ok(msg) => {
                            st.bs_feedback = msg.clone();
                            status = Some(msg);
                            changed = true;
                            keep = false;
                        }
                        Err(e) => st.bs_feedback = e,
                    }
                }
                if ui.button("Apply").clicked() {
                    match apply_borders_shading(session, st) {
                        Ok(msg) => {
                            st.bs_feedback = msg.clone();
                            status = Some(msg);
                            changed = true;
                        }
                        Err(e) => st.bs_feedback = e,
                    }
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
        });

    (keep, status, changed)
}

// ── 2. Custom Watermark ─────────────────────────────────────────────────────

fn draw_watermark_preview(ui: &mut Ui, st: &WriterSubDialogsState) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(150.0, 195.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(4), Color32::WHITE);
    ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0, Color32::from_rgb(0xCB, 0xD5, 0xE1)), StrokeKind::Inside);

    draw_paper_line_stack(ui.painter(), rect.shrink2(Vec2::new(16.0, 20.0)), 11, Color32::from_rgb(0xE2, 0xE8, 0xF0));

    if !st.wm_enabled || st.wm_text.trim().is_empty() {
        return;
    }

    let base = parse_hex_color32(&st.wm_color_hex, Color32::from_rgb(0xC0, 0xC0, 0xC0));
    let alpha = if st.wm_semitransparent { 115 } else { 235 };
    let col = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha);
    let size_pt = WATERMARK_SIZES.get(st.wm_size_idx).map_or(0, |(s, _)| *s);
    let preview_px = if size_pt == 0 {
        22.0
    } else {
        ((size_pt as f32) * 0.24).clamp(11.0, 32.0)
    };
    let galley = ui.painter().layout_no_wrap(st.wm_text.trim().to_string(), FontId::proportional(preview_px), col);
    let half = galley.size() * 0.5;
    let rad = if st.wm_diagonal { -std::f32::consts::FRAC_PI_4 } else { 0.0 };
    let (sin, cos) = rad.sin_cos();
    let center = rect.center();
    let pos = Pos2::new(center.x - (half.x * cos - half.y * sin), center.y - (half.x * sin + half.y * cos));
    ui.painter()
        .with_clip_rect(rect.shrink(4.0))
        .add(egui::epaint::TextShape::new(pos, galley, col).with_angle(rad));
}

fn apply_watermark(session: &mut Session, st: &WriterSubDialogsState) -> Result<String, String> {
    let params = build_watermark_params(st);
    session.run("design.watermark", &params).map_err(|e| e.to_string())?;
    if st.wm_enabled
        && !st.wm_text.trim().is_empty()
        && let Some(wm) = session.doc.settings.watermark.as_mut()
    {
        wm.font = WATERMARK_FONTS.get(st.wm_font_idx).copied().unwrap_or("Calibri").to_string();
        wm.semitransparent = st.wm_semitransparent;
        let pt = WATERMARK_SIZES.get(st.wm_size_idx).map_or(0, |(s, _)| *s);
        wm.size = (pt > 0).then(|| {
            let chars = wm.text.chars().count().max(1) as f32;
            [(pt as f32 * chars * 0.58).max(72.0), (pt as f32 * 1.2).max(24.0)]
        });
        return Ok(format!("Applied watermark: {}", wm.text));
    }
    Ok("Removed watermark.".into())
}

fn show_watermark_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterSubDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = !esc_pressed(ctx);
    let mut status = None;
    let mut changed = false;

    egui::Window::new("Printed Watermark")
        .id(Id::unique("bo-modal-custom-watermark"))
        .collapsible(false)
        .resizable(false)
        .default_width(500.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            section_header(ui, "Custom Watermark", "Add a diagonal or horizontal text watermark behind every page", pal);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(290.0);
                    ui.radio_value(&mut st.wm_enabled, false, "No watermark");
                    ui.radio_value(&mut st.wm_enabled, true, "Text watermark");
                    ui.add_space(6.0);

                    ui.add_enabled_ui(st.wm_enabled, |ui| {
                        egui::Grid::new(Id::unique("bo-wm-grid")).num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            ui.label("Preset:");
                            let preset = WATERMARK_PRESETS.get(st.wm_preset_idx).copied().unwrap_or("DRAFT");
                            egui::ComboBox::from_id_salt(Id::unique("bo-wm-preset"))
                                .width(185.0)
                                .selected_text(preset)
                                .show_ui(ui, |ui| {
                                    for (i, p) in WATERMARK_PRESETS.iter().enumerate() {
                                        if ui.selectable_value(&mut st.wm_preset_idx, i, *p).clicked() {
                                            st.wm_text = (*p).to_string();
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("Text:");
                            ui.add(TextEdit::singleline(&mut st.wm_text).desired_width(185.0).hint_text("CONFIDENTIAL"));
                            ui.end_row();

                            ui.label("Font:");
                            egui::ComboBox::from_id_salt(Id::unique("bo-wm-font"))
                                .width(185.0)
                                .selected_text(WATERMARK_FONTS.get(st.wm_font_idx).copied().unwrap_or("Calibri"))
                                .show_ui(ui, |ui| {
                                    for (i, f) in WATERMARK_FONTS.iter().enumerate() {
                                        ui.selectable_value(&mut st.wm_font_idx, i, *f);
                                    }
                                });
                            ui.end_row();

                            ui.label("Size:");
                            egui::ComboBox::from_id_salt(Id::unique("bo-wm-size"))
                                .width(185.0)
                                .selected_text(WATERMARK_SIZES.get(st.wm_size_idx).map_or("Auto", |(_, l)| *l))
                                .show_ui(ui, |ui| {
                                    for (i, (_, l)) in WATERMARK_SIZES.iter().enumerate() {
                                        ui.selectable_value(&mut st.wm_size_idx, i, *l);
                                    }
                                });
                            ui.end_row();

                            ui.label("Color:");
                            ui.add(TextEdit::singleline(&mut st.wm_color_hex).desired_width(90.0).hint_text("C0C0C0"));
                            ui.end_row();
                        });
                        color_swatch_strip(ui, pal, &mut st.wm_color_hex, "bo-wm-swatch");
                        ui.add_space(4.0);
                        ui.checkbox(&mut st.wm_semitransparent, "Semitransparent");
                        ui.horizontal(|ui| {
                            ui.label("Layout:");
                            ui.radio_value(&mut st.wm_diagonal, true, "Diagonal");
                            ui.radio_value(&mut st.wm_diagonal, false, "Horizontal");
                        });
                    });
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Preview").size(11.5).strong().color(pal.ink));
                    draw_watermark_preview(ui, st);
                });
            });

            ui.add_space(6.0);
            draw_feedback_bar(ui, pal, &st.wm_feedback);
            ui.separator();
            ui.horizontal(|ui| {
                if accent_button(ui, "OK", pal) {
                    match apply_watermark(session, st) {
                        Ok(msg) => {
                            st.wm_feedback = msg.clone();
                            status = Some(msg);
                            changed = true;
                            keep = false;
                        }
                        Err(e) => st.wm_feedback = e,
                    }
                }
                if ui.button("Apply").clicked() {
                    match apply_watermark(session, st) {
                        Ok(msg) => {
                            st.wm_feedback = msg.clone();
                            status = Some(msg);
                            changed = true;
                        }
                        Err(e) => st.wm_feedback = e,
                    }
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
        });

    (keep, status, changed)
}

// ── 3. Drop Cap ─────────────────────────────────────────────────────────────

fn draw_drop_cap_card(ui: &mut Ui, pal: &Palette, selected: bool, mode: u8, ch: char, label: &str) -> bool {
    let (card, resp) = ui.allocate_exact_size(Vec2::new(88.0, 96.0), Sense::click());
    let fill = if selected { pal.accent_soft } else { pal.card_alt };
    let border = if selected { pal.accent } else { pal.divider };
    ui.painter().rect_filled(card, CornerRadius::same(8), fill);
    ui.painter().rect_stroke(card, CornerRadius::same(8), Stroke::new(if selected { 1.8 } else { 1.0 }, border), StrokeKind::Inside);

    let page = Rect::from_min_size(Pos2::new(card.min.x + 12.0, card.min.y + 10.0), Vec2::new(64.0, 56.0));
    ui.painter().rect_filled(page, CornerRadius::same(2), Color32::WHITE);
    ui.painter().rect_stroke(page, CornerRadius::same(2), Stroke::new(0.8, Color32::from_rgb(0xCB, 0xD5, 0xE1)), StrokeKind::Inside);

    let ink = Color32::from_rgb(0x1E, 0x29, 0x3B);
    let line_col = Color32::from_rgb(0x94, 0xA3, 0xB8);
    let s = ch.to_string();
    match mode {
        0 => {
            draw_paper_line_stack(ui.painter(), page.shrink(8.0), 6, line_col);
        }
        1 => {
            ui.painter().text(Pos2::new(page.min.x + 7.0, page.min.y + 6.0), Align2::LEFT_TOP, s, FontId::proportional(24.0), ink);
            draw_paper_line_stack(ui.painter(), Rect::from_min_max(Pos2::new(page.min.x + 26.0, page.min.y + 8.0), Pos2::new(page.max.x - 6.0, page.min.y + 32.0)), 3, line_col);
            draw_paper_line_stack(ui.painter(), Rect::from_min_max(Pos2::new(page.min.x + 7.0, page.min.y + 33.0), Pos2::new(page.max.x - 6.0, page.max.y - 6.0)), 3, line_col);
        }
        _ => {
            ui.painter().text(Pos2::new(page.min.x + 4.0, page.min.y + 6.0), Align2::LEFT_TOP, s, FontId::proportional(22.0), ink);
            draw_paper_line_stack(ui.painter(), Rect::from_min_max(Pos2::new(page.min.x + 22.0, page.min.y + 8.0), Pos2::new(page.max.x - 6.0, page.max.y - 6.0)), 6, line_col);
        }
    }

    ui.painter().text(
        Pos2::new(card.center().x, card.max.y - 14.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.5),
        if selected { pal.accent } else { pal.ink },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn show_drop_cap_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterSubDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = !esc_pressed(ctx);
    let mut status = None;
    let mut changed = false;

    let lead_char = session
        .doc
        .para_at(&session.sel.focus)
        .and_then(|p| p.text.chars().find(|c| !c.is_whitespace()))
        .unwrap_or('A');

    egui::Window::new("Drop Cap")
        .id(Id::unique("bo-modal-drop-cap"))
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            section_header(ui, "Drop Cap", "Create a large capital letter at the beginning of a paragraph", pal);
            ui.label(RichText::new("Position").size(11.5).strong().color(pal.ink));
            ui.horizontal(|ui| {
                if draw_drop_cap_card(ui, pal, st.dc_position == 0, 0, lead_char, "None") {
                    st.dc_position = 0;
                }
                if draw_drop_cap_card(ui, pal, st.dc_position == 1, 1, lead_char, "Dropped") {
                    st.dc_position = 1;
                }
                if draw_drop_cap_card(ui, pal, st.dc_position == 2, 2, lead_char, "In margin") {
                    st.dc_position = 2;
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Options").size(11.5).strong().color(pal.ink));
            ui.add_enabled_ui(st.dc_position != 0, |ui| {
                egui::Grid::new(Id::unique("bo-dc-grid")).num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Font:");
                    egui::ComboBox::from_id_salt(Id::unique("bo-dc-font"))
                        .width(190.0)
                        .selected_text(DROP_CAP_FONTS.get(st.dc_font_idx).copied().unwrap_or("(Document font)"))
                        .show_ui(ui, |ui| {
                            for (i, f) in DROP_CAP_FONTS.iter().enumerate() {
                                ui.selectable_value(&mut st.dc_font_idx, i, *f);
                            }
                        });
                    ui.end_row();

                    ui.label("Lines to drop:");
                    ui.add(egui::DragValue::new(&mut st.dc_lines).range(1..=10));
                    ui.end_row();

                    ui.label("Distance from text:");
                    ui.add(egui::DragValue::new(&mut st.dc_distance_pt).range(0.0..=72.0).speed(0.5).suffix(" pt"));
                    ui.end_row();
                });
            });

            ui.add_space(6.0);
            draw_feedback_bar(ui, pal, &st.dc_feedback);
            ui.separator();
            ui.horizontal(|ui| {
                if accent_button(ui, "OK", pal) {
                    let params = build_drop_cap_params(st);
                    match session.run("insert.dropCap", &params) {
                        Ok(_) => {
                            let msg = match st.dc_position {
                                0 => "Removed drop cap.".to_string(),
                                2 => format!("Applied In-margin drop cap ({} lines).", st.dc_lines),
                                _ => format!("Applied Dropped cap ({} lines).", st.dc_lines),
                            };
                            st.dc_feedback = msg.clone();
                            status = Some(msg);
                            changed = true;
                            keep = false;
                        }
                        Err(e) => st.dc_feedback = format!("Drop Cap failed: {e}"),
                    }
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
        });

    (keep, status, changed)
}

// ── 4. Columns ──────────────────────────────────────────────────────────────

fn column_ratios_for_state(st: &WriterSubDialogsState) -> Vec<f32> {
    if st.col_preset == 3 {
        return vec![0.33, 0.67];
    }
    if st.col_preset == 4 {
        return vec![0.67, 0.33];
    }
    let n = st.col_count.clamp(1, 6) as usize;
    if st.col_equal_width || n == 1 {
        return vec![1.0 / n as f32; n];
    }
    let sum: f32 = st.col_custom_widths_pt[..n].iter().map(|w| w.max(18.0)).sum();
    st.col_custom_widths_pt[..n].iter().map(|w| w.max(18.0) / sum.max(1.0)).collect()
}

fn draw_column_preview_rect(painter: &egui::Painter, rect: Rect, ratios: &[f32], sep: bool, gap_px: f32) {
    painter.rect_filled(rect, CornerRadius::same(2), Color32::WHITE);
    painter.rect_stroke(rect, CornerRadius::same(2), Stroke::new(0.8, Color32::from_rgb(0xCB, 0xD5, 0xE1)), StrokeKind::Inside);

    let inner = rect.shrink2(Vec2::new(7.0, 8.0));
    let n = ratios.len().max(1);
    let total_gap = gap_px * n.saturating_sub(1) as f32;
    let usable = (inner.width() - total_gap).max(8.0);
    let line_col = Color32::from_rgb(0x94, 0xA3, 0xB8);

    let mut x = inner.min.x;
    for (i, r) in ratios.iter().enumerate() {
        let w = usable * r;
        let col_rect = Rect::from_min_max(Pos2::new(x, inner.min.y), Pos2::new(x + w, inner.max.y));
        draw_paper_line_stack(painter, col_rect, 8, line_col);
        x += w;
        if i + 1 < n {
            if sep {
                let sx = x + gap_px * 0.5;
                painter.line_segment([Pos2::new(sx, inner.min.y), Pos2::new(sx, inner.max.y)], Stroke::new(1.0, Color32::from_rgb(0x47, 0x55, 0x69)));
            }
            x += gap_px;
        }
    }
}

fn draw_column_preset_card(ui: &mut Ui, pal: &Palette, selected: bool, ratios: &[f32], label: &str) -> bool {
    let (card, resp) = ui.allocate_exact_size(Vec2::new(74.0, 88.0), Sense::click());
    let fill = if selected { pal.accent_soft } else { pal.card_alt };
    let border = if selected { pal.accent } else { pal.divider };
    ui.painter().rect_filled(card, CornerRadius::same(7), fill);
    ui.painter().rect_stroke(card, CornerRadius::same(7), Stroke::new(if selected { 1.8 } else { 1.0 }, border), StrokeKind::Inside);

    let mini = Rect::from_min_size(Pos2::new(card.min.x + 12.0, card.min.y + 8.0), Vec2::new(50.0, 56.0));
    draw_column_preview_rect(ui.painter(), mini, ratios, false, 3.0);
    ui.painter().text(
        Pos2::new(card.center().x, card.max.y - 12.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        if selected { pal.accent } else { pal.ink },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn active_section_text_width(session: &Session) -> f32 {
    let idx = session.doc.section_index_of(session.sel.focus.path.0.first().copied().unwrap_or(0) as usize);
    session.doc.sections().get(idx).map(|(_, sp)| sp.text_width()).unwrap_or(468.0)
}

fn show_columns_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterSubDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = !esc_pressed(ctx);
    let mut status = None;
    let mut changed = false;
    let page_tw = active_section_text_width(session);

    egui::Window::new("Columns")
        .id(Id::unique("bo-modal-columns"))
        .collapsible(false)
        .resizable(false)
        .default_width(480.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            section_header(ui, "Columns", "Split text into multiple newspaper-style columns", pal);
            ui.label(RichText::new("Presets").size(11.5).strong().color(pal.ink));
            ui.horizontal(|ui| {
                if draw_column_preset_card(ui, pal, st.col_preset == 0, &[1.0], "One") {
                    st.col_preset = 0;
                    st.col_count = 1;
                    st.col_equal_width = true;
                }
                if draw_column_preset_card(ui, pal, st.col_preset == 1, &[0.5, 0.5], "Two") {
                    st.col_preset = 1;
                    st.col_count = 2;
                    st.col_equal_width = true;
                }
                if draw_column_preset_card(ui, pal, st.col_preset == 2, &[0.33, 0.34, 0.33], "Three") {
                    st.col_preset = 2;
                    st.col_count = 3;
                    st.col_equal_width = true;
                }
                if draw_column_preset_card(ui, pal, st.col_preset == 3, &[0.33, 0.67], "Left") {
                    st.col_preset = 3;
                    st.col_count = 2;
                    st.col_equal_width = false;
                }
                if draw_column_preset_card(ui, pal, st.col_preset == 4, &[0.67, 0.33], "Right") {
                    st.col_preset = 4;
                    st.col_count = 2;
                    st.col_equal_width = false;
                }
            });

            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(245.0);
                    egui::Grid::new(Id::unique("bo-col-grid")).num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                        ui.label("Number of columns:");
                        let prev = st.col_count;
                        ui.add(egui::DragValue::new(&mut st.col_count).range(1..=6));
                        if st.col_count != prev {
                            st.col_preset = match st.col_count {
                                1 => 0,
                                2 => 1,
                                3 => 2,
                                _ => 5,
                            };
                            st.col_equal_width = true;
                        }
                        ui.end_row();

                        ui.label("Spacing:");
                        ui.add(egui::DragValue::new(&mut st.col_spacing_pt).range(0.0..=144.0).speed(1.0).suffix(" pt"));
                        ui.end_row();

                        ui.label("Apply to:");
                        let apply_lbl = match st.col_apply_to {
                            0 => "Whole document",
                            1 => "This section",
                            _ => "This point forward",
                        };
                        egui::ComboBox::from_id_salt(Id::unique("bo-col-apply"))
                            .width(145.0)
                            .selected_text(apply_lbl)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut st.col_apply_to, 0, "Whole document");
                                ui.selectable_value(&mut st.col_apply_to, 1, "This section");
                                ui.selectable_value(&mut st.col_apply_to, 2, "This point forward");
                            });
                        ui.end_row();
                    });
                    ui.checkbox(&mut st.col_equal_width, "Equal column width");
                    ui.checkbox(&mut st.col_line_between, "Line between");
                    if !st.col_equal_width && st.col_preset != 3 && st.col_preset != 4 && st.col_count >= 2 {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            let n = st.col_count.clamp(2, 6) as usize;
                            for i in 0..n {
                                ui.label(format!("C{}:", i + 1));
                                ui.add(egui::DragValue::new(&mut st.col_custom_widths_pt[i]).range(36.0..=500.0).speed(2.0).suffix("pt"));
                            }
                        });
                    }
                });

                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Preview").size(11.5).strong().color(pal.ink));
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(124.0, 148.0), Sense::hover());
                    let ratios = column_ratios_for_state(st);
                    let gap_px = (st.col_spacing_pt * 0.14).clamp(2.0, 14.0);
                    draw_column_preview_rect(ui.painter(), rect, &ratios, st.col_line_between, gap_px);
                });
            });

            ui.add_space(6.0);
            draw_feedback_bar(ui, pal, &st.col_feedback);
            ui.separator();
            ui.horizontal(|ui| {
                if accent_button(ui, "OK", pal) {
                    let params = build_columns_params(st, page_tw);
                    match session.run("layout.columns", &params) {
                        Ok(_) => {
                            let msg = format!("Applied {} column(s).", st.col_count);
                            st.col_feedback = msg.clone();
                            status = Some(msg);
                            changed = true;
                            keep = false;
                        }
                        Err(e) => st.col_feedback = format!("Columns failed: {e}"),
                    }
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
        });

    (keep, status, changed)
}

// ── 5. Envelopes & Labels ───────────────────────────────────────────────────

fn draw_envelope_preview(ui: &mut Ui, st: &WriterSubDialogsState) {
    let (_, _, ew, eh) = ENVELOPE_PRESETS.get(st.env_size_idx).copied().unwrap_or(ENVELOPE_PRESETS[0]);
    let scale = (210.0 / ew).min(120.0 / eh);
    let size = Vec2::new(ew * scale, eh * scale);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(220.0, 126.0), Sense::hover());
    let env = Rect::from_center_size(rect.center(), size);
    ui.painter().rect_filled(env, CornerRadius::same(3), Color32::WHITE);
    ui.painter().rect_stroke(env, CornerRadius::same(3), Stroke::new(1.0, Color32::from_rgb(0x94, 0xA3, 0xB8)), StrokeKind::Inside);

    // Stamp box
    let stamp = Rect::from_min_size(Pos2::new(env.max.x - 24.0, env.min.y + 8.0), Vec2::new(16.0, 18.0));
    ui.painter().rect_stroke(stamp, CornerRadius::same(1), Stroke::new(0.8, Color32::from_rgb(0xCB, 0xD5, 0xE1)), StrokeKind::Inside);

    let ret_first = st.env_return.lines().take(3).collect::<Vec<_>>().join("\n");
    ui.painter().text(
        Pos2::new(env.min.x + 8.0, env.min.y + 8.0),
        Align2::LEFT_TOP,
        ret_first,
        FontId::proportional(7.5),
        Color32::from_rgb(0x47, 0x55, 0x69),
    );
    let del_first = st.env_delivery.lines().take(4).collect::<Vec<_>>().join("\n");
    ui.painter().text(
        Pos2::new(env.min.x + env.width() * 0.42, env.min.y + env.height() * 0.48),
        Align2::LEFT_TOP,
        del_first,
        FontId::proportional(8.5),
        Color32::from_rgb(0x0F, 0x17, 0x2A),
    );
}

fn draw_labels_preview(ui: &mut Ui, pal: &Palette, st: &WriterSubDialogsState) {
    let (_, _, rows, cols) = LABEL_PRESETS.get(st.lbl_preset_idx).copied().unwrap_or(LABEL_PRESETS[0]);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(136.0, 168.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), Color32::WHITE);
    ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0, Color32::from_rgb(0x94, 0xA3, 0xB8)), StrokeKind::Inside);

    let inner = rect.shrink(8.0);
    let gap = 2.0_f32;
    let cw = (inner.width() - gap * cols.saturating_sub(1) as f32) / cols as f32;
    let ch = (inner.height() - gap * rows.saturating_sub(1) as f32) / rows as f32;

    for r in 0..rows {
        for c in 0..cols {
            let cell = Rect::from_min_size(
                Pos2::new(inner.min.x + c as f32 * (cw + gap), inner.min.y + r as f32 * (ch + gap)),
                Vec2::new(cw, ch),
            );
            let filled = !st.lbl_single_mode || (r + 1 == st.lbl_single_row && c + 1 == st.lbl_single_col);
            let fill = if filled {
                pal.accent.gamma_multiply(0.16)
            } else {
                Color32::from_rgb(0xF8, 0xFA, 0xFC)
            };
            ui.painter().rect_filled(cell, CornerRadius::same(1), fill);
            ui.painter().rect_stroke(
                cell,
                CornerRadius::same(1),
                Stroke::new(0.6, if filled { pal.accent } else { Color32::from_rgb(0xCB, 0xD5, 0xE1) }),
                StrokeKind::Inside,
            );
        }
    }
}

fn show_envelopes_tab(
    ui: &mut Ui,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterSubDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = true;
    let mut status = None;
    let mut changed = false;

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_min_width(245.0);
            ui.label(RichText::new("Delivery address").size(11.5).strong().color(pal.ink));
            ui.add(TextEdit::multiline(&mut st.env_delivery).desired_rows(3).desired_width(240.0));
            ui.add_space(4.0);
            ui.label(RichText::new("Return address").size(11.5).strong().color(pal.ink));
            ui.add(TextEdit::multiline(&mut st.env_return).desired_rows(3).desired_width(240.0));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Size:");
                let lbl = ENVELOPE_PRESETS.get(st.env_size_idx).map_or("DL", |(_, l, ..)| *l);
                egui::ComboBox::from_id_salt(Id::unique("bo-env-size"))
                    .width(175.0)
                    .selected_text(lbl)
                    .show_ui(ui, |ui| {
                        for (i, (_, l, ..)) in ENVELOPE_PRESETS.iter().enumerate() {
                            ui.selectable_value(&mut st.env_size_idx, i, *l);
                        }
                    });
            });
        });
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.label(RichText::new("Preview").size(11.5).strong().color(pal.ink));
            draw_envelope_preview(ui, st);
        });
    });

    ui.add_space(6.0);
    draw_feedback_bar(ui, pal, &st.el_feedback);
    ui.separator();
    ui.horizontal(|ui| {
        if accent_button(ui, "Add to Document", pal) {
            match session.run("mailings.envelopes", &build_envelope_params(st, true)) {
                Ok(_) => {
                    let msg = "Inserted envelope section at start of document.".to_string();
                    st.el_feedback = msg.clone();
                    status = Some(msg);
                    changed = true;
                    keep = false;
                }
                Err(e) => st.el_feedback = format!("Envelope failed: {e}"),
            }
        }
        if ui.button("Print").clicked() {
            match session.run("mailings.envelopes", &build_envelope_params(st, false)) {
                Ok(_) => {
                    let _ = session.run("file.print", &json!({}));
                    let msg = "Created envelope and opened Print.".to_string();
                    st.el_feedback = msg.clone();
                    status = Some(msg);
                    changed = true;
                    keep = false;
                }
                Err(e) => st.el_feedback = format!("Envelope failed: {e}"),
            }
        }
        if ui.button("New Document").clicked() {
            match session.run("mailings.envelopes", &build_envelope_params(st, false)) {
                Ok(_) => {
                    let msg = "Created envelope document.".to_string();
                    st.el_feedback = msg.clone();
                    status = Some(msg);
                    changed = true;
                    keep = false;
                }
                Err(e) => st.el_feedback = format!("Envelope failed: {e}"),
            }
        }
        if ui.button("Close").clicked() {
            keep = false;
        }
    });

    (keep, status, changed)
}

fn show_labels_tab(
    ui: &mut Ui,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterSubDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = true;
    let mut status = None;
    let mut changed = false;
    let (_, _, max_rows, max_cols) = LABEL_PRESETS.get(st.lbl_preset_idx).copied().unwrap_or(LABEL_PRESETS[0]);
    let has_recipients = !session.merge.rows.is_empty();

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_min_width(290.0);
            ui.label(RichText::new("Address").size(11.5).strong().color(pal.ink));
            ui.add_enabled_ui(!st.lbl_from_recipients, |ui| {
                ui.add(TextEdit::multiline(&mut st.lbl_text).desired_rows(3).desired_width(280.0));
            });
            ui.add_enabled_ui(has_recipients, |ui| {
                ui.checkbox(&mut st.lbl_from_recipients, "Use mail merge recipients");
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Sheet grid:");
                let lbl = LABEL_PRESETS.get(st.lbl_preset_idx).map_or("3×10", |(_, l, ..)| *l);
                egui::ComboBox::from_id_salt(Id::unique("bo-lbl-grid"))
                    .width(185.0)
                    .selected_text(lbl)
                    .show_ui(ui, |ui| {
                        for (i, (_, l, ..)) in LABEL_PRESETS.iter().enumerate() {
                            if ui.selectable_value(&mut st.lbl_preset_idx, i, *l).clicked() {
                                st.lbl_single_row = 1;
                                st.lbl_single_col = 1;
                            }
                        }
                    });
            });
            ui.radio_value(&mut st.lbl_single_mode, false, "Full page of the same label");
            ui.radio_value(&mut st.lbl_single_mode, true, "Single label");
            ui.add_enabled_ui(st.lbl_single_mode, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Row:");
                    ui.add(egui::DragValue::new(&mut st.lbl_single_row).range(1..=max_rows));
                    ui.label("Column:");
                    ui.add(egui::DragValue::new(&mut st.lbl_single_col).range(1..=max_cols));
                });
            });
        });
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.label(RichText::new("Preview").size(11.5).strong().color(pal.ink));
            draw_labels_preview(ui, pal, st);
        });
    });

    ui.add_space(6.0);
    draw_feedback_bar(ui, pal, &st.el_feedback);
    ui.separator();
    ui.horizontal(|ui| {
        if accent_button(ui, "New Document", pal) {
            match session.run("mailings.labels", &build_labels_params(st)) {
                Ok(_) => {
                    let msg = "Created label sheet document.".to_string();
                    st.el_feedback = msg.clone();
                    status = Some(msg);
                    changed = true;
                    keep = false;
                }
                Err(e) => st.el_feedback = format!("Labels failed: {e}"),
            }
        }
        if ui.button("Print").clicked() {
            match session.run("mailings.labels", &build_labels_params(st)) {
                Ok(_) => {
                    let _ = session.run("file.print", &json!({}));
                    let msg = "Created label sheet and opened Print.".to_string();
                    st.el_feedback = msg.clone();
                    status = Some(msg);
                    changed = true;
                    keep = false;
                }
                Err(e) => st.el_feedback = format!("Labels failed: {e}"),
            }
        }
        if ui.button("Close").clicked() {
            keep = false;
        }
    });

    (keep, status, changed)
}

fn show_envelopes_labels_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterSubDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = !esc_pressed(ctx);
    let mut status = None;
    let mut changed = false;

    egui::Window::new("Envelopes and Labels")
        .id(Id::unique("bo-modal-envelopes-labels"))
        .collapsible(false)
        .resizable(false)
        .default_width(510.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            section_header(ui, "Envelopes and Labels", "Prepare printable envelopes or adhesive label sheets", pal);
            ui.horizontal(|ui| {
                if tab_button(ui, pal, st.el_tab == 0, "Envelopes") {
                    st.el_tab = 0;
                }
                if tab_button(ui, pal, st.el_tab == 1, "Labels") {
                    st.el_tab = 1;
                }
            });
            ui.separator();

            let (k, s, c) = if st.el_tab == 0 {
                show_envelopes_tab(ui, pal, session, st)
            } else {
                show_labels_tab(ui, pal, session, st)
            };
            keep &= k;
            status = s;
            changed = c;
        });

    (keep, status, changed)
}

// ── 6. Restrict Formatting & Editing ────────────────────────────────────────

fn protection_label(mode: &str) -> &'static str {
    match mode {
        "readOnly" => "Read only",
        "trackedChanges" => "Tracked changes",
        "comments" => "Comments only",
        "forms" => "Filling in forms",
        _ => "Formatting only",
    }
}

fn draw_numbered_section(ui: &mut Ui, pal: &Palette, number: &str, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(1.0, pal.divider))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(390.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(number).size(12.5).strong().color(pal.accent));
                ui.label(RichText::new(title).size(12.5).strong().color(pal.ink));
            });
            ui.add_space(4.0);
            body(ui);
        });
}

fn draw_restrict_section_two(
    ui: &mut Ui,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterSubDialogsState,
    enforced: bool,
) -> bool {
    let mut changed = false;
    let exc_count = session.doc.perm_ranges().len();
    draw_numbered_section(ui, pal, "2.", "Editing restrictions", |ui| {
        ui.add_enabled_ui(!enforced, |ui| {
            ui.checkbox(&mut st.restrict_editing_enabled, "Allow only this type of editing in the document:");
            ui.add_enabled_ui(st.restrict_editing_enabled, |ui| {
                let cur = RESTRICT_MODES.get(st.restrict_mode_idx).map_or("No changes (Read only)", |(_, l)| *l);
                egui::ComboBox::from_id_salt(Id::unique("bo-re-mode"))
                    .width(230.0)
                    .selected_text(cur)
                    .show_ui(ui, |ui| {
                        for (i, (_, label)) in RESTRICT_MODES.iter().enumerate() {
                            ui.selectable_value(&mut st.restrict_mode_idx, i, *label);
                        }
                    });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Exceptions ({exc_count}):")).size(11.0).color(pal.ink_muted));
                if ui.small_button("Add").clicked() {
                    match session.run("review.restrict", &json!({ "exception": "add" })) {
                        Ok(_) => {
                            st.restrict_feedback = "Added editable exception for selection.".into();
                            changed = true;
                        }
                        Err(e) => st.restrict_feedback = format!("{e}"),
                    }
                }
                if ui.small_button("Remove").clicked() {
                    let _ = session.run("review.restrict", &json!({ "exception": "remove" }));
                    st.restrict_feedback = "Removed touching exception(s).".into();
                    changed = true;
                }
                if ui.small_button("Clear All").clicked() {
                    let _ = session.run("review.restrict", &json!({ "exception": "removeAll" }));
                    st.restrict_feedback = "Cleared all exceptions.".into();
                    changed = true;
                }
            });
        });
    });
    changed
}

fn draw_restrict_section_three(
    ui: &mut Ui,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterSubDialogsState,
) -> (Option<String>, bool) {
    let mut status = None;
    let mut changed = false;
    let enforced = session.doc.settings.protection.is_some();
    let has_pw = !session.doc.settings.protect_hash.is_empty();

    draw_numbered_section(ui, pal, "3.", "Start enforcement", |ui| {
        if enforced {
            let mode = session.doc.settings.protection.as_deref().unwrap_or("none");
            ui.label(
                RichText::new(format!("Protection is active: {}", protection_label(mode)))
                    .size(12.0)
                    .strong()
                    .color(pal.success),
            );
            if has_pw {
                ui.horizontal(|ui| {
                    ui.label("Password:");
                    ui.add(TextEdit::singleline(&mut st.restrict_stop_password).password(true).desired_width(180.0));
                });
            }
            if accent_button(ui, "Stop Protection", pal) {
                let mut params = json!({ "stop": true });
                if !st.restrict_stop_password.is_empty() {
                    params["password"] = json!(st.restrict_stop_password);
                }
                match session.run("review.restrict", &params) {
                    Ok(_) => {
                        st.restrict_stop_password.clear();
                        let msg = "Stopped document protection.".to_string();
                        st.restrict_feedback = msg.clone();
                        status = Some(msg);
                        changed = true;
                    }
                    Err(e) => st.restrict_feedback = format!("{e}"),
                }
            }
        } else {
            egui::Grid::new(Id::unique("bo-re-pw")).num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                ui.label("Password (optional):");
                ui.add(TextEdit::singleline(&mut st.restrict_password).password(true).desired_width(175.0));
                ui.end_row();
                ui.label("Confirm password:");
                ui.add(TextEdit::singleline(&mut st.restrict_password_confirm).password(true).desired_width(175.0));
                ui.end_row();
            });
            ui.add_space(4.0);
            let can_start = st.restrict_formatting || st.restrict_editing_enabled;
            ui.add_enabled_ui(can_start, |ui| {
                if accent_button(ui, "Yes, Start Enforcing Protection", pal) {
                    if st.restrict_password != st.restrict_password_confirm {
                        st.restrict_feedback = "Passwords mismatch — re-enter matching passwords.".into();
                        return;
                    }
                    match session.run("review.restrict", &build_restrict_params(st)) {
                        Ok(_) => {
                            st.restrict_password.clear();
                            st.restrict_password_confirm.clear();
                            let msg = "Document protection is now enforced.".to_string();
                            st.restrict_feedback = msg.clone();
                            status = Some(msg);
                            changed = true;
                        }
                        Err(e) => st.restrict_feedback = format!("{e}"),
                    }
                }
            });
        }
    });

    (status, changed)
}

fn show_restrict_editing_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterSubDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep = !esc_pressed(ctx);
    let mut status = None;
    let mut changed = false;
    let enforced = session.doc.settings.protection.is_some();
    let locked_count = session.doc.styles.styles.iter().filter(|s| s.locked).count();

    egui::Window::new("Restrict Formatting and Editing")
        .id(Id::unique("bo-modal-restrict-editing"))
        .collapsible(false)
        .resizable(false)
        .default_width(440.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            section_header(ui, "Restrict Formatting and Editing", "Limit style changes and editing rights with optional password", pal);
            ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                draw_numbered_section(ui, pal, "1.", "Formatting restrictions", |ui| {
                    ui.add_enabled_ui(!enforced, |ui| {
                        ui.checkbox(&mut st.restrict_formatting, "Limit formatting to a selection of styles");
                    });
                    ui.label(
                        RichText::new(format!("{locked_count} style(s) currently locked."))
                            .size(11.0)
                            .color(pal.ink_muted),
                    );
                });
                ui.add_space(6.0);

                changed |= draw_restrict_section_two(ui, pal, session, st, enforced);
                ui.add_space(6.0);

                let (s3, c3) = draw_restrict_section_three(ui, pal, session, st);
                if s3.is_some() {
                    status = s3;
                }
                changed |= c3;
            });

            ui.add_space(6.0);
            draw_feedback_bar(ui, pal, &st.restrict_feedback);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Close").clicked() {
                    keep = false;
                }
            });
        });

    (keep, status, changed)
}

// ── Unit tests ──────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use wordcraft_doc::Document;

    #[test]
    fn command_param_builders_match_engine_schemas() {
        let mut st = WriterSubDialogsState::default();
        st.bs_top = true;
        st.bs_bottom = false;
        st.bs_left = false;
        st.bs_right = true;
        st.bs_setting = 4;
        st.bs_style_idx = 1; // double
        st.bs_color_hex = "#b45309".into();
        let pb = build_page_borders_params(&st);
        assert_eq!(pb["applyTo"], "document");
        assert_eq!(pb["sides"]["top"]["style"], "double");
        assert_eq!(pb["sides"]["top"]["color"], "B45309");
        assert!(pb["sides"]["bottom"].is_null());

        st.bs_art_idx = 3; // ashoka-gold
        st.bs_apply_page = 1;
        let pb_art = build_page_borders_params(&st);
        assert_eq!(pb_art, json!({ "art": "ashoka-gold", "applyTo": "section" }));

        st.wm_text = "TOP SECRET".into();
        st.wm_diagonal = false;
        st.wm_color_hex = "dc2626".into();
        st.wm_font_idx = 2; // Times New Roman
        st.wm_size_idx = 2; // 48 pt
        st.wm_semitransparent = false;
        assert_eq!(
            build_watermark_params(&st),
            json!({
                "text": "TOP SECRET",
                "diagonal": false,
                "color": "DC2626",
                "font": "Times New Roman",
                "semitransparent": false,
                "size": 48,
            })
        );

        st.wm_enabled = false;
        assert_eq!(build_watermark_params(&st), json!({ "remove": true }));

        st.dc_position = 2; // margin
        st.dc_lines = 4;
        st.dc_distance_pt = 6.0;
        st.dc_font_idx = 1; // Georgia
        assert_eq!(
            build_drop_cap_params(&st),
            json!({ "position": "margin", "lines": 4, "distance": 6.0, "font": "Georgia" })
        );

        st.col_preset = 3;
        st.col_equal_width = false;
        st.col_line_between = true;
        st.col_apply_to = 2;
        assert_eq!(
            build_columns_params(&st, 468.0),
            json!({ "count": 2, "preset": "left", "space": 36.0, "separator": true, "apply": "forward" })
        );

        st.env_size_idx = 1; // C5
        assert_eq!(build_envelope_params(&st, true)["size"], "C5");
        assert_eq!(build_envelope_params(&st, true)["add"], true);

        st.lbl_preset_idx = 2; // a4-2x4
        st.lbl_single_mode = true;
        st.lbl_single_row = 2;
        st.lbl_single_col = 1;
        let lbl = build_labels_params(&st);
        assert_eq!(lbl["product"], "a4-2x4");
        assert_eq!(lbl["single"], json!({ "row": 2, "col": 1 }));

        st.restrict_formatting = true;
        st.restrict_mode_idx = 2; // comments
        st.restrict_password = "secret".into();
        assert_eq!(
            build_restrict_params(&st),
            json!({ "mode": "comments", "formatting": true, "password": "secret" })
        );
    }

    #[test]
    fn generated_params_execute_cleanly_on_engine_session() {
        let mut session = Session::new(Document::new());
        let _ = session.run("text.insert", &json!({ "text": "Hello Bharat Office" })).unwrap();

        let mut st = WriterSubDialogsState::default();
        // Borders & Shading
        assert!(session.run("para.borders", &build_para_borders_params(&st)).is_ok());
        st.bs_art_idx = 3;
        assert!(session.run("design.pageBorders", &build_page_borders_params(&st)).is_ok());
        assert!(session.doc.section_mut(0).page_borders.is_some());
        assert!(session.run("para.shading", &json!({ "color": "FEF3C7", "paragraph": true })).is_ok());

        // Custom Watermark
        st.wm_font_idx = 1; // Georgia
        st.wm_size_idx = 2; // 48 pt
        st.wm_semitransparent = false;
        assert!(apply_watermark(&mut session, &st).is_ok());
        let wm = session.doc.settings.watermark.as_ref().expect("watermark");
        assert_eq!(wm.text.as_str(), "DRAFT");
        assert_eq!(wm.font.as_str(), "Georgia");
        assert!(!wm.semitransparent);
        assert!(wm.size.is_some());

        // Drop Cap (must run on a normal body paragraph, outside the table cell inserted below)
        assert!(session.run("insert.dropCap", &build_drop_cap_params(&st)).is_ok());

        // Table borders: style + differentiated Shadow / 3-D widths
        session.run("insert.table", &json!({ "rows": 2, "cols": 2 })).unwrap();
        st.bs_style_idx = 1; // double
        st.bs_width_idx = 3; // 1.0 pt
        st.bs_setting = 2; // Shadow
        assert!(apply_table_borders(&mut session, &st).is_ok());
        let (tp, _, _) = session.sel.focus.path.cell().expect("table cell");
        let tb = session.doc.table(session.sel.focus.story, &tp).unwrap().props.borders.unwrap();
        assert_eq!(tb.top.unwrap().style, wordcraft_doc::props::BorderStyle::Double);
        assert!(tb.bottom.unwrap().width > tb.top.unwrap().width);
        st.bs_setting = 3; // 3-D
        assert!(apply_table_borders(&mut session, &st).is_ok());
        let tb3 = session.doc.table(session.sel.focus.story, &tp).unwrap().props.borders.unwrap();
        assert!(tb3.bottom.unwrap().width > tb3.top.unwrap().width);
        assert!(tb3.top.unwrap().width < 1.0);

        // Columns
        st.col_count = 3;
        st.col_line_between = true;
        assert!(session.run("layout.columns", &build_columns_params(&st, 468.0)).is_ok());

        // Envelopes & Labels
        assert!(session.run("mailings.envelopes", &build_envelope_params(&st, true)).is_ok());
        assert!(session.run("mailings.labels", &build_labels_params(&st)).is_ok());

        // Restrict Editing (start + stop)
        st.restrict_password = "pw123".into();
        assert!(session.run("review.restrict", &build_restrict_params(&st)).is_ok());
        assert_eq!(session.doc.settings.protection.as_deref(), Some("readOnly"));
        assert!(session.run("review.restrict", &json!({ "stop": true, "password": "pw123" })).is_ok());
        assert!(session.doc.settings.protection.is_none());
    }

    #[test]
    fn column_ratios_and_hex_normalization_behave_safely() {
        let mut st = WriterSubDialogsState::default();
        assert_eq!(normalized_hex("#ab12cd", "000000"), "AB12CD");
        assert_eq!(normalized_hex("bad", "1E293B"), "1E293B");

        st.col_preset = 4; // Right
        let r = column_ratios_for_state(&st);
        assert_eq!(r.len(), 2);
        assert!(r[0] > r[1]);

        st.col_preset = 1;
        st.col_count = 2;
        st.col_equal_width = false;
        st.col_custom_widths_pt = [120.0, 240.0, 0.0, 0.0, 0.0, 0.0];
        let params = build_columns_params(&st, 468.0);
        let widths = params["widths"].as_array().expect("widths array");
        assert_eq!(widths.len(), 2);
        assert!(widths[1][0].as_f64().unwrap() > widths[0][0].as_f64().unwrap());
    }
}
