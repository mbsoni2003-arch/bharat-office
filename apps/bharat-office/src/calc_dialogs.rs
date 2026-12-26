//! Batch 3 Excel 2007 parity dialogs & conditional-formatting evaluator for **Bharat Calc**:
//! - **Format Cells (`Ctrl+1`)** — Number, Alignment, Font, Border, Fill tabs with live preview
//! - **Paste Special (`Ctrl+Alt+V`)** — All / Values / Formulas / Formats, Transpose, Skip Blanks, Math Op
//! - **Conditional Formatting Rules Manager** — Data Bars, 3-Color Scales, Icon Sets, Highlight Cell Rules
//! - **Format as Table (`Ctrl+T`)** — Theme presets, Header Row, Banded Rows, AutoFilter range

use std::collections::HashMap;

use bharat_calc::{
    CalcHAlign, CalcTable, CellFormat, CellStyle, CondRule, CondRuleKind, MergeRange, PivotAgg,
    ScenarioDef, Sheet, SlicerDef, SparklineDef, SparklineKind, TableTheme, Workbook, col_label,
    eval_workbook_cell, parse_cell_ref, preview_split_line,
};
use bharat_design::Palette;
use egui::{Color32, CornerRadius, Stroke, StrokeKind, Vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FormatCellsTab {
    #[default]
    Number,
    Alignment,
    Font,
    Border,
    Fill,
    Protection,
}

#[derive(Clone, Debug)]
pub struct FormatCellsState {
    pub open: bool,
    pub tab: FormatCellsTab,
    pub format: CellFormat,
    pub style: CellStyle,
    pub decimal_places: u8,
    pub use_thousands_sep: bool,
    pub locked: bool,
    pub hidden: bool,
}

impl Default for FormatCellsState {
    fn default() -> Self {
        Self {
            open: false,
            tab: FormatCellsTab::Number,
            format: CellFormat::General,
            style: CellStyle::default(),
            decimal_places: 2,
            use_thousands_sep: true,
            locked: true,
            hidden: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PasteSpecialMode {
    #[default]
    All,
    Values,
    Formulas,
    Formats,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PasteSpecialOp {
    #[default]
    None,
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Clone, Debug, Default)]
pub struct PasteSpecialState {
    pub open: bool,
    pub mode: PasteSpecialMode,
    pub op: PasteSpecialOp,
    pub transpose: bool,
    pub skip_blanks: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CondDraftKind {
    #[default]
    DataBar,
    ColorScale3,
    IconSet3,
    GreaterThan,
    LessThan,
    Between,
    TextContains,
    DuplicateValues,
}

#[derive(Clone, Debug)]
pub struct CondRulesState {
    pub open: bool,
    pub kind: CondDraftKind,
    pub val1: String,
    pub val2: String,
    pub text: String,
    pub bar_rgb: [u8; 3],
    pub fill_rgb: [u8; 3],
    pub text_rgb: [u8; 3],
}

impl Default for CondRulesState {
    fn default() -> Self {
        Self {
            open: false,
            kind: CondDraftKind::DataBar,
            val1: "10000".into(),
            val2: "50000".into(),
            text: "GST".into(),
            bar_rgb: [0x25, 0x63, 0xEB],
            fill_rgb: [0xDC, 0xFC, 0xE7],
            text_rgb: [0x16, 0x65, 0x34],
        }
    }
}

#[derive(Clone, Debug)]
pub struct FormatTableState {
    pub open: bool,
    pub name: String,
    pub has_header: bool,
    pub banded_rows: bool,
    pub theme: TableTheme,
}

impl Default for FormatTableState {
    fn default() -> Self {
        Self {
            open: false,
            name: "Table1".into(),
            has_header: true,
            banded_rows: true,
            theme: TableTheme::EmeraldGreen,
        }
    }
}

/// Visual icon indicator for 3-symbol [`CondRuleKind::IconSet3`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CondIcon {
    Up,
    Flat,
    Down,
}

/// Per-cell visual override computed from [`Sheet::cond_rules`].
#[derive(Clone, Copy, Debug, Default)]
pub struct CondCellEffect {
    pub fill: Option<Color32>,
    pub text: Option<Color32>,
    pub data_bar: Option<(f32, Color32)>,
    pub icon: Option<CondIcon>,
}

/// Precomputed min/max & duplicate counts for all conditional rules on a sheet (one pass per frame).
pub struct CondRuleCache {
    stats: Vec<Option<(f64, f64)>>,
    dups: Vec<Option<HashMap<String, usize>>>,
}

impl CondRuleCache {
    pub fn build(wb: &Workbook, si: usize) -> Self {
        let sheet = &wb.sheets[si];
        let mut stats = Vec::with_capacity(sheet.cond_rules.len());
        let mut dups = Vec::with_capacity(sheet.cond_rules.len());
        for rule in &sheet.cond_rules {
            let ((r0, c0), (r1, c1)) = rule.range;
            let (rlo, rhi) = (r0.min(r1), r0.max(r1).min(r0.min(r1) + 250));
            let (clo, chi) = (c0.min(c1), c0.max(c1));
            match rule.kind {
                CondRuleKind::DataBar(_) | CondRuleKind::ColorScale3 | CondRuleKind::IconSet3 => {
                    let mut min_v = f64::INFINITY;
                    let mut max_v = f64::NEG_INFINITY;
                    for r in rlo..=rhi {
                        for c in clo..=chi {
                            if let Ok(v) = eval_workbook_cell(wb, si, r, c) {
                                min_v = min_v.min(v);
                                max_v = max_v.max(v);
                            }
                        }
                    }
                    stats.push(if min_v.is_finite() && max_v.is_finite() { Some((min_v, max_v)) } else { None });
                    dups.push(None);
                }
                CondRuleKind::DuplicateValues => {
                    let mut counts: HashMap<String, usize> = HashMap::new();
                    for r in rlo..=rhi {
                        for c in clo..=chi {
                            let d = wb.display_value(si, r, c).trim().to_lowercase();
                            if !d.is_empty() {
                                *counts.entry(d).or_insert(0) += 1;
                            }
                        }
                    }
                    stats.push(None);
                    dups.push(Some(counts));
                }
                _ => {
                    stats.push(None);
                    dups.push(None);
                }
            }
        }
        Self { stats, dups }
    }

    pub fn eval_cell(
        &self,
        sheet: &Sheet,
        r: usize,
        c: usize,
        display: &str,
        num_val: Option<f64>,
    ) -> CondCellEffect {
        let mut eff = CondCellEffect::default();
        for (i, rule) in sheet.cond_rules.iter().enumerate() {
            let ((r0, c0), (r1, c1)) = rule.range;
            if r < r0.min(r1) || r > r0.max(r1) || c < c0.min(c1) || c > c0.max(c1) {
                continue;
            }
            match &rule.kind {
                CondRuleKind::DataBar(rgb) => {
                    if let (Some(v), Some((mn, mx))) = (num_val, self.stats[i]) {
                        let span = (mx - mn).max(1e-9);
                        let frac = if (mx - mn).abs() < 1e-9 {
                            if v > 0.0 { 1.0 } else { 0.0 }
                        } else {
                            ((v - mn.min(0.0)) / span.max(mx.abs())).clamp(0.04, 1.0)
                        };
                        eff.data_bar = Some((frac as f32, Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], 125)));
                    }
                }
                CondRuleKind::ColorScale3 => {
                    if let (Some(v), Some((mn, mx))) = (num_val, self.stats[i]) {
                        let t = if (mx - mn).abs() < 1e-9 { 0.5 } else { ((v - mn) / (mx - mn)).clamp(0.0, 1.0) };
                        let (cr, cg, cb) = if t < 0.5 {
                            let k = t * 2.0;
                            (
                                (0xF8 as f64 + (0xFF - 0xF8) as f64 * k) as u8,
                                (0x69 as f64 + (0xEB - 0x69) as f64 * k) as u8,
                                (0x6B as f64 + (0x84 - 0x6B) as f64 * k) as u8,
                            )
                        } else {
                            let k = (t - 0.5) * 2.0;
                            (
                                (0xFF as f64 + (0x63 as f64 - 0xFF as f64) * k) as u8,
                                (0xEB as f64 + (0xBE as f64 - 0xEB as f64) * k) as u8,
                                (0x84 as f64 + (0x7B as f64 - 0x84 as f64) * k) as u8,
                            )
                        };
                        eff.fill = Some(Color32::from_rgba_unmultiplied(cr, cg, cb, 130));
                    }
                }
                CondRuleKind::IconSet3 => {
                    if let (Some(v), Some((mn, mx))) = (num_val, self.stats[i]) {
                        let t = if (mx - mn).abs() < 1e-9 { 0.5 } else { ((v - mn) / (mx - mn)).clamp(0.0, 1.0) };
                        eff.icon = Some(if t >= 0.67 {
                            CondIcon::Up
                        } else if t >= 0.33 {
                            CondIcon::Flat
                        } else {
                            CondIcon::Down
                        });
                    }
                }
                CondRuleKind::GreaterThan(thr) => {
                    if num_val.is_some_and(|v| v > *thr) {
                        if let Some(rgb) = rule.fill_rgb {
                            eff.fill = Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        }
                        if let Some(rgb) = rule.text_rgb {
                            eff.text = Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        }
                    }
                }
                CondRuleKind::LessThan(thr) => {
                    if num_val.is_some_and(|v| v < *thr) {
                        if let Some(rgb) = rule.fill_rgb {
                            eff.fill = Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        }
                        if let Some(rgb) = rule.text_rgb {
                            eff.text = Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        }
                    }
                }
                CondRuleKind::Between(a, b) => {
                    let (lo, hi) = (a.min(*b), a.max(*b));
                    if num_val.is_some_and(|v| v >= lo && v <= hi) {
                        if let Some(rgb) = rule.fill_rgb {
                            eff.fill = Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        }
                        if let Some(rgb) = rule.text_rgb {
                            eff.text = Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        }
                    }
                }
                CondRuleKind::TextContains(needle) => {
                    if !needle.is_empty() && display.to_lowercase().contains(&needle.to_lowercase()) {
                        if let Some(rgb) = rule.fill_rgb {
                            eff.fill = Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        }
                        if let Some(rgb) = rule.text_rgb {
                            eff.text = Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        }
                    }
                }
                CondRuleKind::DuplicateValues => {
                    let key = display.trim().to_lowercase();
                    if !key.is_empty() && self.dups[i].as_ref().is_some_and(|m| m.get(&key).copied().unwrap_or(0) > 1) {
                        if let Some(rgb) = rule.fill_rgb {
                            eff.fill = Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        }
                        if let Some(rgb) = rule.text_rgb {
                            eff.text = Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        }
                    }
                }
            }
        }
        eff
    }
}

fn color_swatch(ui: &mut egui::Ui, pal: &Palette, rgb: [u8; 3], selected: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
    let stroke = if selected { Stroke::new(2.0, pal.saffron) } else { Stroke::new(0.8, pal.divider) };
    ui.painter().rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    ui.painter().rect_stroke(rect, CornerRadius::same(3), stroke, StrokeKind::Inside);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn range_label(rng: MergeRange) -> String {
    let ((r0, c0), (r1, c1)) = rng;
    format!("{}{}:{}{}", col_label(c0), r0 + 1, col_label(c1), r1 + 1)
}

const SWATCHES: &[[u8; 3]] = &[
    [0xFF, 0xFF, 0xFF], [0xF1, 0xF5, 0xF9], [0xFE, 0xF0, 0x8A], [0xDC, 0xFC, 0xE7],
    [0xDB, 0xEA, 0xFE], [0xFE, 0xE2, 0xE2], [0xFF, 0xED, 0xD5], [0x11, 0x18, 0x27],
    [0x1E, 0x3A, 0x8A], [0x14, 0x53, 0x2D], [0x78, 0x35, 0x0F], [0x7F, 0x1D, 0x1D],
    [0x25, 0x63, 0xEB], [0x16, 0xA3, 0x4A], [0xEA, 0x58, 0x0C], [0xDC, 0x26, 0x26],
];

fn dialog_frame(pal: &Palette) -> egui::Frame {
    egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(14))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: pal.shadow,
        })
}

fn group_thousands_intl(int_part: &str) -> String {
    let bytes = int_part.as_bytes();
    let mut out = String::with_capacity(int_part.len() + int_part.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

fn group_thousands_inr(int_part: &str) -> String {
    if int_part.len() <= 3 {
        return int_part.to_string();
    }
    let (head, tail) = int_part.split_at(int_part.len() - 3);
    let mut parts: Vec<&str> = Vec::new();
    let mut end = head.len();
    while end > 2 {
        parts.push(&head[end - 2..end]);
        end -= 2;
    }
    if end > 0 {
        parts.push(&head[..end]);
    }
    parts.reverse();
    format!("{},{tail}", parts.join(","))
}

fn format_sample_with_opts(fmt: CellFormat, decimals: u8, use_sep: bool) -> (String, &'static str) {
    let d = decimals.min(6) as usize;
    let fmt_grouped = |val: f64, indian: bool| -> String {
        let raw = format!("{val:.d$}");
        if !use_sep {
            return raw;
        }
        match raw.split_once('.') {
            Some((i, f)) => {
                let g = if indian { group_thousands_inr(i) } else { group_thousands_intl(i) };
                format!("{g}.{f}")
            }
            None => {
                if indian { group_thousands_inr(&raw) } else { group_thousands_intl(&raw) }
            }
        }
    };
    match fmt {
        CellFormat::General => ("12345.67".into(), "No specific number format."),
        CellFormat::Number => (fmt_grouped(12345.6789, false), "Standard numeric format with configurable decimals & grouping."),
        CellFormat::InrCurrency => (format!("₹{}", fmt_grouped(123456.789, true)), "Indian Rupee Lakh/Crore grouping."),
        CellFormat::UsdCurrency => (format!("${}", fmt_grouped(12345.6789, false)), "US Dollar currency format."),
        CellFormat::Percent => (format!("{}%", fmt_grouped(18.25, false)), "Multiplies cell value by 100 with % sign."),
        CellFormat::Scientific => (format!("{:.d$E}", 123456.78_f64), "Exponential scientific notation."),
        CellFormat::Text => ("00123".into(), "Treats cell contents literally (keeps leading zeros)."),
    }
}

fn draw_format_preview_box(
    ui: &mut egui::Ui,
    pal: &Palette,
    fmt: CellFormat,
    style: &CellStyle,
    decimals: u8,
    use_sep: bool,
) {
    let (sample, _) = format_sample_with_opts(fmt, decimals, use_sep);
    let bg = style
        .fill_rgb
        .map(|[r, g, b]| Color32::from_rgb(r, g, b))
        .unwrap_or_else(|| if pal.is_dark { pal.card_alt } else { Color32::WHITE });
    let fg = style
        .text_rgb
        .map(|[r, g, b]| Color32::from_rgb(r, g, b))
        .unwrap_or(pal.ink);
    let border_stroke = if style.border {
        Stroke::new(1.8, if pal.is_dark { pal.ink } else { Color32::from_rgb(0x11, 0x18, 0x27) })
    } else {
        Stroke::new(1.0, pal.divider)
    };
    let text_align = match style.align {
        CalcHAlign::Left => egui::Align::Min,
        CalcHAlign::Center => egui::Align::Center,
        CalcHAlign::Right => egui::Align::Max,
        CalcHAlign::Auto => {
            if matches!(fmt, CellFormat::Text) {
                egui::Align::Min
            } else {
                egui::Align::Max
            }
        }
    };
    let display = if style.wrap {
        format!("{sample}\n(wrapped)")
    } else {
        sample.to_string()
    };
    let mut rt = egui::RichText::new(display).size(13.0).color(fg);
    if style.bold {
        rt = rt.strong();
    }
    if style.italic {
        rt = rt.italics();
    }
    if style.underline {
        rt = rt.underline();
    }
    if style.strike {
        rt = rt.strikethrough();
    }
    egui::Frame::NONE
        .fill(bg)
        .stroke(border_stroke)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width().max(180.0));
            ui.with_layout(egui::Layout::top_down(text_align), |ui| {
                ui.label(rt);
            });
        });
}

fn paste_special_summary(st: &PasteSpecialState) -> String {
    let mode = match st.mode {
        PasteSpecialMode::All => "All",
        PasteSpecialMode::Values => "Values",
        PasteSpecialMode::Formulas => "Formulas",
        PasteSpecialMode::Formats => "Formats",
    };
    let mut parts = vec![format!("Paste: {mode}")];
    let op = match st.op {
        PasteSpecialOp::None => None,
        PasteSpecialOp::Add => Some("Add"),
        PasteSpecialOp::Subtract => Some("Subtract"),
        PasteSpecialOp::Multiply => Some("Multiply"),
        PasteSpecialOp::Divide => Some("Divide"),
    };
    if let Some(o) = op {
        parts.push(format!("Op: {o}"));
    }
    if st.skip_blanks {
        parts.push("Skip blanks".into());
    }
    if st.transpose {
        parts.push("Transpose".into());
    }
    parts.join("  ·  ")
}

/// Render the **Format Cells (`Ctrl+1`)** modal dialog. Returns `true` if user clicked Apply/OK.
pub fn show_format_cells_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut FormatCellsState,
    sel_label: &str,
) -> bool {
    let mut apply = false;
    let mut cancel = false;
    let mut open = st.open;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }
    egui::Window::new(format!("Format Cells — {sel_label}  (Ctrl+1)"))
        .id(egui::Id::unique("bo-calc-format-cells"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(450.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (tab, label) in [
                    (FormatCellsTab::Number, "Number"),
                    (FormatCellsTab::Alignment, "Alignment"),
                    (FormatCellsTab::Font, "Font"),
                    (FormatCellsTab::Border, "Border"),
                    (FormatCellsTab::Fill, "Fill"),
                    (FormatCellsTab::Protection, "Protection"),
                ] {
                    ui.selectable_value(&mut st.tab, tab, label);
                }
            });
            ui.separator();
            ui.add_space(4.0);

            match st.tab {
                FormatCellsTab::Number => {
                    let (sample, desc) = format_sample_with_opts(st.format, st.decimal_places, st.use_thousands_sep);
                    egui::Frame::NONE
                        .fill(if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) })
                        .stroke(Stroke::new(1.0, pal.divider))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width().max(260.0));
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("Sample:").size(10.8).color(pal.ink_muted));
                                ui.label(egui::RichText::new(sample).strong().size(12.5).color(accent_green(pal)));
                            });
                            ui.label(egui::RichText::new(desc).size(10.2).color(pal.ink_muted));
                        });
                    ui.add_space(4.0);
                    for (fmt, label) in [
                        (CellFormat::General, "General"),
                        (CellFormat::Number, "Number"),
                        (CellFormat::InrCurrency, "₹ INR (Lakh/Crore)"),
                        (CellFormat::UsdCurrency, "$ USD Currency"),
                        (CellFormat::Percent, "Percentage (%)"),
                        (CellFormat::Scientific, "Scientific"),
                        (CellFormat::Text, "Text (@)"),
                    ] {
                        let (smpl, _) = format_sample_with_opts(fmt, st.decimal_places, st.use_thousands_sep);
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut st.format, fmt, label);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new(smpl).size(10.8).color(pal.ink_muted));
                            });
                        });
                    }
                    ui.add_space(4.0);
                    ui.separator();
                    let decimals_enabled = !matches!(st.format, CellFormat::General | CellFormat::Text);
                    let sep_enabled = matches!(
                        st.format,
                        CellFormat::Number | CellFormat::InrCurrency | CellFormat::UsdCurrency | CellFormat::Percent
                    );
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(decimals_enabled, |ui| {
                            ui.label("Decimal places:");
                            ui.add(egui::DragValue::new(&mut st.decimal_places).range(0..=6).speed(0.15));
                        });
                        ui.add_space(12.0);
                        ui.add_enabled_ui(sep_enabled, |ui| {
                            ui.checkbox(&mut st.use_thousands_sep, "Use 1000 separator (,)");
                        });
                    });
                    if decimals_enabled {
                        ui.label(
                            egui::RichText::new("Preview updates live. Workbook engine applies the base CellFormat preset.")
                                .size(9.8)
                                .color(pal.ink_muted),
                        );
                    }
                }
                FormatCellsTab::Alignment => {
                    ui.label(egui::RichText::new("Horizontal Alignment").strong().color(pal.ink));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut st.style.align, CalcHAlign::Auto, "Auto");
                        ui.radio_value(&mut st.style.align, CalcHAlign::Left, "Left");
                        ui.radio_value(&mut st.style.align, CalcHAlign::Center, "Center");
                        ui.radio_value(&mut st.style.align, CalcHAlign::Right, "Right");
                    });
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Text Control").strong().color(pal.ink));
                    ui.checkbox(&mut st.style.wrap, "Wrap text inside cell");
                    ui.label(
                        egui::RichText::new("Auto aligns numbers right and text left, matching Excel.")
                            .size(10.2)
                            .color(pal.ink_muted),
                    );
                }
                FormatCellsTab::Font => {
                    ui.label(egui::RichText::new("Font Style & Effects").strong().color(pal.ink));
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut st.style.bold, "Bold");
                        ui.checkbox(&mut st.style.italic, "Italic");
                        ui.checkbox(&mut st.style.underline, "Underline");
                        ui.checkbox(&mut st.style.strike, "Strikethrough");
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Text Color:");
                        if ui.small_button("Auto").clicked() {
                            st.style.text_rgb = None;
                        }
                        if let Some(rgb) = st.style.text_rgb {
                            ui.label(egui::RichText::new(rgb_to_hex(rgb)).monospace().size(10.2).color(pal.ink_muted));
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for &rgb in SWATCHES {
                            if color_swatch(ui, pal, rgb, st.style.text_rgb == Some(rgb)) {
                                st.style.text_rgb = Some(rgb);
                            }
                        }
                    });
                }
                FormatCellsTab::Border => {
                    ui.label(egui::RichText::new("Presets").strong().color(pal.ink));
                    ui.horizontal(|ui| {
                        if ui.selectable_label(!st.style.border, "None").clicked() {
                            st.style.border = false;
                        }
                        if ui.selectable_label(st.style.border, "Outline / All").clicked() {
                            st.style.border = true;
                        }
                    });
                    ui.add_space(6.0);
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(140.0, 56.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(3),
                        if pal.is_dark { pal.card_alt } else { Color32::WHITE },
                    );
                    let st_col = if st.style.border {
                        if pal.is_dark { pal.ink } else { Color32::from_rgb(0x11, 0x18, 0x27) }
                    } else {
                        pal.divider
                    };
                    let width = if st.style.border { 2.0 } else { 0.8 };
                    ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(width, st_col), StrokeKind::Inside);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        if st.style.border { "Border ON" } else { "No Border" },
                        egui::FontId::proportional(11.0),
                        pal.ink_muted,
                    );
                    ui.label(
                        egui::RichText::new("Exports crisp thin borders to Excel (.xlsx) and LibreOffice PDF.")
                            .size(10.2)
                            .color(pal.ink_muted),
                    );
                }
                FormatCellsTab::Fill => {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Background Fill:").strong().color(pal.ink));
                        if ui.small_button("No Fill").clicked() {
                            st.style.fill_rgb = None;
                        }
                        if let Some(rgb) = st.style.fill_rgb {
                            ui.label(egui::RichText::new(rgb_to_hex(rgb)).monospace().size(10.2).color(pal.ink_muted));
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for &rgb in SWATCHES {
                            if color_swatch(ui, pal, rgb, st.style.fill_rgb == Some(rgb)) {
                                st.style.fill_rgb = Some(rgb);
                            }
                        }
                    });
                }
                FormatCellsTab::Protection => {
                    ui.label(egui::RichText::new("Cell Protection").strong().color(pal.ink));
                    ui.add_space(4.0);
                    ui.checkbox(&mut st.locked, "Locked");
                    ui.label(
                        egui::RichText::new("Prevents editing, moving, or deleting this cell when sheet protection is active.")
                            .size(10.2)
                            .color(pal.ink_muted),
                    );
                    ui.add_space(6.0);
                    ui.checkbox(&mut st.hidden, "Hidden");
                    ui.label(
                        egui::RichText::new("Hides formulas in the formula bar when sheet protection is active.")
                            .size(10.2)
                            .color(pal.ink_muted),
                    );
                    ui.add_space(8.0);
                    egui::Frame::NONE
                        .fill(if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) })
                        .stroke(Stroke::new(1.0, pal.divider))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("Locking cells or hiding formulas has no effect until you protect the worksheet (Review → Protect Sheet).")
                                    .size(10.2)
                                    .color(pal.ink),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                egui::RichText::new("Note: Per-cell Locked / Hidden flags are not yet persisted on CellStyle in the workbook engine.")
                                    .size(9.8)
                                    .color(pal.ink_muted),
                            );
                        });
                }
            }

            ui.add_space(8.0);
            ui.label(egui::RichText::new("Live Cell Preview").size(10.4).strong().color(pal.ink_muted));
            draw_format_preview_box(ui, pal, st.format, &st.style, st.decimal_places, st.use_thousands_sep);

            ui.add_space(10.0);
            ui.separator();
            ui.horizontal(|ui| {
                if primary_btn(ui, pal, "Apply") {
                    apply = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Reset Style").clicked() {
                        st.format = CellFormat::General;
                        st.style = CellStyle::default();
                        st.decimal_places = 2;
                        st.use_thousands_sep = true;
                        st.locked = true;
                        st.hidden = false;
                    }
                });
            });
        });
    st.open = open && !apply && !cancel;
    apply
}

/// Render the **Paste Special (`Ctrl+Alt+V`)** modal dialog. Returns `true` when user clicks OK.
pub fn show_paste_special_dialog(
    ctx: &egui::Context,
    st: &mut PasteSpecialState,
) -> bool {
    let mut apply = false;
    let mut cancel = false;
    let mut open = st.open;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }
    egui::Window::new("Paste Special  (Ctrl+Alt+V)")
        .id(egui::Id::unique("bo-calc-paste-special"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(320.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label(egui::RichText::new("Paste").strong());
            ui.radio_value(&mut st.mode, PasteSpecialMode::All, "All (formulas, values & formats)");
            ui.radio_value(&mut st.mode, PasteSpecialMode::Values, "Values only");
            ui.radio_value(&mut st.mode, PasteSpecialMode::Formulas, "Formulas only");
            ui.radio_value(&mut st.mode, PasteSpecialMode::Formats, "Formats only");

            ui.add_space(6.0);
            ui.separator();
            ui.label(egui::RichText::new("Operation").strong());
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut st.op, PasteSpecialOp::None, "None");
                ui.radio_value(&mut st.op, PasteSpecialOp::Add, "Add");
                ui.radio_value(&mut st.op, PasteSpecialOp::Subtract, "Subtract");
                ui.radio_value(&mut st.op, PasteSpecialOp::Multiply, "Multiply");
                ui.radio_value(&mut st.op, PasteSpecialOp::Divide, "Divide");
            });

            ui.add_space(6.0);
            ui.separator();
            ui.checkbox(&mut st.skip_blanks, "Skip blanks");
            ui.checkbox(&mut st.transpose, "Transpose (swap rows & columns)");

            ui.add_space(6.0);
            ui.label(egui::RichText::new(paste_special_summary(st)).size(10.5).weak());

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() {
                    apply = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    st.open = open && !apply && !cancel;
    apply
}

/// Render the **Conditional Formatting Rules Manager** dialog.
/// Returns `Some(status)` if a rule was added, reordered, or deleted.
pub fn show_cond_rules_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut CondRulesState,
    sheet: &mut Sheet,
    sel_range: MergeRange,
) -> Option<String> {
    let mut msg = None;
    let mut open = st.open;
    let mut close_req = false;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        close_req = true;
    }
    egui::Window::new(format!("Conditional Formatting — {}", range_label(sel_range)))
        .id(egui::Id::unique("bo-calc-cond-rules"))
        .open(&mut open)
        .resizable(true)
        .collapsible(false)
        .default_width(470.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.label(egui::RichText::new("Add New Rule to Selection").strong().color(pal.ink));
            ui.horizontal_wrapped(|ui| {
                for (k, lbl) in [
                    (CondDraftKind::DataBar, "Data Bar"),
                    (CondDraftKind::ColorScale3, "Color Scale"),
                    (CondDraftKind::IconSet3, "Icon Set"),
                    (CondDraftKind::GreaterThan, "> Value"),
                    (CondDraftKind::LessThan, "< Value"),
                    (CondDraftKind::Between, "Between"),
                    (CondDraftKind::TextContains, "Contains"),
                    (CondDraftKind::DuplicateValues, "Duplicates"),
                ] {
                    ui.selectable_value(&mut st.kind, k, lbl);
                }
            });
            ui.add_space(4.0);

            match st.kind {
                CondDraftKind::DataBar => {
                    ui.horizontal(|ui| {
                        ui.label("Bar Color:");
                        for rgb in [[0x25, 0x63, 0xEB], [0x16, 0xA3, 0x4A], [0xEA, 0x58, 0x0C], [0xDC, 0x26, 0x26]] {
                            if color_swatch(ui, pal, rgb, st.bar_rgb == rgb) {
                                st.bar_rgb = rgb;
                            }
                        }
                    });
                }
                CondDraftKind::ColorScale3 => {
                    ui.label(egui::RichText::new("3-Color Scale: Red (min) → Yellow (mid) → Green (max)").size(10.5).color(pal.ink_muted));
                }
                CondDraftKind::IconSet3 => {
                    ui.label(egui::RichText::new("3-Icon Set: ▲ High (≥67%)  ● Mid (≥33%)  ▼ Low (<33%)").size(10.5).color(pal.ink_muted));
                }
                CondDraftKind::GreaterThan | CondDraftKind::LessThan => {
                    ui.horizontal(|ui| {
                        ui.label("Threshold:");
                        ui.add(egui::TextEdit::singleline(&mut st.val1).desired_width(90.0));
                    });
                }
                CondDraftKind::Between => {
                    ui.horizontal(|ui| {
                        ui.label("Min:");
                        ui.add(egui::TextEdit::singleline(&mut st.val1).desired_width(75.0));
                        ui.label("Max:");
                        ui.add(egui::TextEdit::singleline(&mut st.val2).desired_width(75.0));
                    });
                }
                CondDraftKind::TextContains => {
                    ui.horizontal(|ui| {
                        ui.label("Text:");
                        ui.add(egui::TextEdit::singleline(&mut st.text).desired_width(140.0));
                    });
                }
                CondDraftKind::DuplicateValues => {
                    ui.label(egui::RichText::new("Highlights values appearing more than once in selection.").size(10.5).color(pal.ink_muted));
                }
            }

            if matches!(
                st.kind,
                CondDraftKind::GreaterThan
                    | CondDraftKind::LessThan
                    | CondDraftKind::Between
                    | CondDraftKind::TextContains
                    | CondDraftKind::DuplicateValues
            ) {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Preset:");
                    if ui.small_button("Green").clicked() {
                        st.fill_rgb = [0xDC, 0xFC, 0xE7];
                        st.text_rgb = [0x16, 0x65, 0x34];
                    }
                    if ui.small_button("Yellow").clicked() {
                        st.fill_rgb = [0xFE, 0xF0, 0x8A];
                        st.text_rgb = [0x85, 0x4D, 0x0E];
                    }
                    if ui.small_button("Light Red").clicked() {
                        st.fill_rgb = [0xFE, 0xE2, 0xE2];
                        st.text_rgb = [0x99, 0x1B, 0x1B];
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Fill:");
                    for rgb in [[0xDC, 0xFC, 0xE7], [0xFE, 0xF0, 0x8A], [0xFE, 0xE2, 0xE2], [0xDB, 0xEA, 0xFE], [0xFF, 0xED, 0xD5]] {
                        if color_swatch(ui, pal, rgb, st.fill_rgb == rgb) {
                            st.fill_rgb = rgb;
                        }
                    }
                    ui.add_space(6.0);
                    ui.label("Text:");
                    for rgb in [[0x16, 0x65, 0x34], [0x99, 0x1B, 0x1B], [0x1E, 0x3A, 0x8A], [0x9A, 0x34, 0x12]] {
                        if color_swatch(ui, pal, rgb, st.text_rgb == rgb) {
                            st.text_rgb = rgb;
                        }
                    }
                });
            }

            // Live rule preview strip
            ui.add_space(4.0);
            let (prect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(180.0), 26.0), egui::Sense::hover());
            let pbg = if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) };
            ui.painter().rect_filled(prect, CornerRadius::same(4), pbg);
            match st.kind {
                CondDraftKind::DataBar => {
                    let bar = egui::Rect::from_min_size(
                        prect.min + Vec2::new(3.0, 3.0),
                        Vec2::new((prect.width() - 6.0) * 0.68, prect.height() - 6.0),
                    );
                    ui.painter().rect_filled(
                        bar,
                        CornerRadius::same(3),
                        Color32::from_rgba_unmultiplied(st.bar_rgb[0], st.bar_rgb[1], st.bar_rgb[2], 145),
                    );
                    ui.painter().text(prect.center(), egui::Align2::CENTER_CENTER, "Preview: 68% Data Bar", egui::FontId::proportional(10.8), pal.ink);
                }
                CondDraftKind::ColorScale3 => {
                    let segs = 12usize;
                    let sw = (prect.width() - 6.0) / segs as f32;
                    for i in 0..segs {
                        let t = i as f32 / (segs - 1) as f32;
                        let col = if t < 0.5 {
                            let k = t * 2.0;
                            Color32::from_rgb(
                                (0xF8 as f32 + (0xFF - 0xF8) as f32 * k) as u8,
                                (0x69 as f32 + (0xEB - 0x69) as f32 * k) as u8,
                                (0x6B as f32 + (0x84 - 0x6B) as f32 * k) as u8,
                            )
                        } else {
                            let k = (t - 0.5) * 2.0;
                            Color32::from_rgb(
                                (0xFF as f32 + (0x63 as f32 - 0xFF as f32) * k) as u8,
                                (0xEB as f32 + (0xBE as f32 - 0xEB as f32) * k) as u8,
                                (0x84 as f32 + (0x7B as f32 - 0x84 as f32) * k) as u8,
                            )
                        };
                        let r = egui::Rect::from_min_size(
                            prect.min + Vec2::new(3.0 + i as f32 * sw, 3.0),
                            Vec2::new(sw + 0.5, prect.height() - 6.0),
                        );
                        ui.painter().rect_filled(r, CornerRadius::ZERO, col);
                    }
                    ui.painter().text(prect.center(), egui::Align2::CENTER_CENTER, "Low  →  Mid  →  High", egui::FontId::proportional(10.5), Color32::from_rgb(0x11, 0x18, 0x27));
                }
                CondDraftKind::IconSet3 => {
                    ui.painter().text(
                        prect.center(),
                        egui::Align2::CENTER_CENTER,
                        "▼ Low (<33%)      ● Mid (33–66%)      ▲ High (≥67%)",
                        egui::FontId::proportional(11.0),
                        pal.ink,
                    );
                }
                _ => {
                    ui.painter().rect_filled(
                        prect.shrink(2.0),
                        CornerRadius::same(3),
                        Color32::from_rgb(st.fill_rgb[0], st.fill_rgb[1], st.fill_rgb[2]),
                    );
                    ui.painter().text(
                        prect.center(),
                        egui::Align2::CENTER_CENTER,
                        "AaBbCc 12,500 (Matching Cell Preview)",
                        egui::FontId::proportional(11.0),
                        Color32::from_rgb(st.text_rgb[0], st.text_rgb[1], st.text_rgb[2]),
                    );
                }
            }
            ui.painter().rect_stroke(prect, CornerRadius::same(4), Stroke::new(1.0, pal.divider), StrokeKind::Inside);

            ui.add_space(6.0);
            if primary_btn(ui, pal, "+ Add Rule") {
                let kind = match st.kind {
                    CondDraftKind::DataBar => CondRuleKind::DataBar(st.bar_rgb),
                    CondDraftKind::ColorScale3 => CondRuleKind::ColorScale3,
                    CondDraftKind::IconSet3 => CondRuleKind::IconSet3,
                    CondDraftKind::GreaterThan => CondRuleKind::GreaterThan(st.val1.trim().parse().unwrap_or(0.0)),
                    CondDraftKind::LessThan => CondRuleKind::LessThan(st.val1.trim().parse().unwrap_or(0.0)),
                    CondDraftKind::Between => CondRuleKind::Between(
                        st.val1.trim().parse().unwrap_or(0.0),
                        st.val2.trim().parse().unwrap_or(100.0),
                    ),
                    CondDraftKind::TextContains => CondRuleKind::TextContains(st.text.trim().to_string()),
                    CondDraftKind::DuplicateValues => CondRuleKind::DuplicateValues,
                };
                let (fill_rgb, text_rgb) = match kind {
                    CondRuleKind::DataBar(_) | CondRuleKind::ColorScale3 | CondRuleKind::IconSet3 => (None, None),
                    _ => (Some(st.fill_rgb), Some(st.text_rgb)),
                };
                sheet.cond_rules.push(CondRule {
                    range: sel_range,
                    kind,
                    fill_rgb,
                    text_rgb,
                });
                msg = Some(format!("Added conditional rule on {}", range_label(sel_range)));
            }

            ui.add_space(6.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("Active Rules ({})", sheet.cond_rules.len())).strong().color(pal.ink));
                if !sheet.cond_rules.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Clear All").clicked() {
                            sheet.cond_rules.clear();
                            msg = Some("Cleared all conditional formatting rules".into());
                        }
                    });
                }
            });
            if sheet.cond_rules.is_empty() {
                ui.label(egui::RichText::new("No conditional formatting rules yet.").size(10.5).color(pal.ink_muted));
            } else {
                let mut remove_idx = None;
                let mut swap_pair: Option<(usize, usize)> = None;
                let len = sheet.cond_rules.len();
                egui::ScrollArea::vertical()
                    .id_salt("bo-cond-rules-scroll")
                    .max_height(180.0)
                    .show(ui, |ui| {
                        for (idx, r) in sheet.cond_rules.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let chip_col = match &r.kind {
                                    CondRuleKind::DataBar(rgb) => Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                                    CondRuleKind::ColorScale3 => Color32::from_rgb(0x63, 0xBE, 0x7B),
                                    CondRuleKind::IconSet3 => Color32::from_rgb(0xEA, 0x58, 0x0C),
                                    _ => r.fill_rgb.map(|c| Color32::from_rgb(c[0], c[1], c[2])).unwrap_or(pal.divider),
                                };
                                let (sr, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), egui::Sense::hover());
                                ui.painter().rect_filled(sr, CornerRadius::same(2), chip_col);
                                ui.painter().rect_stroke(sr, CornerRadius::same(2), Stroke::new(0.8, pal.divider), StrokeKind::Inside);

                                let desc = match &r.kind {
                                    CondRuleKind::DataBar(_) => "Data Bar".to_string(),
                                    CondRuleKind::ColorScale3 => "3-Color Scale".to_string(),
                                    CondRuleKind::IconSet3 => "3-Icon Set".to_string(),
                                    CondRuleKind::GreaterThan(v) => format!("> {v}"),
                                    CondRuleKind::LessThan(v) => format!("< {v}"),
                                    CondRuleKind::Between(a, b) => format!("{a} .. {b}"),
                                    CondRuleKind::TextContains(t) => format!("contains \"{t}\""),
                                    CondRuleKind::DuplicateValues => "Duplicates".to_string(),
                                };
                                ui.label(format!("{}  •  {desc}", range_label(r.range)));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Delete").clicked() {
                                        remove_idx = Some(idx);
                                    }
                                    if idx + 1 < len && ui.small_button("▼").on_hover_text("Move lower priority").clicked() {
                                        swap_pair = Some((idx, idx + 1));
                                    }
                                    if idx > 0 && ui.small_button("▲").on_hover_text("Move higher priority").clicked() {
                                        swap_pair = Some((idx, idx - 1));
                                    }
                                });
                            });
                        }
                    });
                if let Some((a, b)) = swap_pair {
                    sheet.cond_rules.swap(a, b);
                    msg = Some("Reordered conditional formatting rule priority".into());
                } else if let Some(i) = remove_idx {
                    sheet.cond_rules.remove(i);
                    msg = Some("Removed conditional formatting rule".into());
                }
            }
            ui.add_space(6.0);
            if ui.button("Close").clicked() {
                close_req = true;
            }
        });
    st.open = open && !close_req;
    msg
}

/// Render the **Format as Table (`Ctrl+T`)** dialog. Returns `Some(CalcTable)` when user clicks OK.
pub fn show_format_table_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut FormatTableState,
    sel_range: MergeRange,
) -> Option<CalcTable> {
    let mut created = None;
    let mut cancel = false;
    let mut open = st.open;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }
    egui::Window::new(format!("Format as Table — {}  (Ctrl+T)", range_label(sel_range)))
        .id(egui::Id::unique("bo-calc-format-table"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(370.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Table Name:");
                ui.add(egui::TextEdit::singleline(&mut st.name).desired_width(170.0));
            });
            ui.checkbox(&mut st.has_header, "My table has headers (adds AutoFilter)");
            ui.checkbox(&mut st.banded_rows, "Banded rows (alternating shading)");
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Table Theme:").strong().color(pal.ink));
            for (theme, label) in TableTheme::ALL {
                let (hf, _, bf) = theme.colors();
                ui.horizontal(|ui| {
                    ui.radio_value(&mut st.theme, theme, label);
                    let (r1, _) = ui.allocate_exact_size(Vec2::new(26.0, 14.0), egui::Sense::hover());
                    ui.painter().rect_filled(r1, CornerRadius::same(2), Color32::from_rgb(hf[0], hf[1], hf[2]));
                    let (r2, _) = ui.allocate_exact_size(Vec2::new(26.0, 14.0), egui::Sense::hover());
                    ui.painter().rect_filled(r2, CornerRadius::same(2), Color32::from_rgb(bf[0], bf[1], bf[2]));
                    ui.painter().rect_stroke(r2, CornerRadius::same(2), Stroke::new(0.8, pal.divider), StrokeKind::Inside);
                });
            }
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Live Table Preview").size(10.3).strong().color(pal.ink_muted));
            let (hf, ht, bf) = st.theme.colors();
            let h_fill = Color32::from_rgb(hf[0], hf[1], hf[2]);
            let h_text = Color32::from_rgb(ht[0], ht[1], ht[2]);
            let b_fill = Color32::from_rgb(bf[0], bf[1], bf[2]);
            let plain_bg = if pal.is_dark { pal.card_alt } else { Color32::WHITE };
            let plain_ink = if pal.is_dark { pal.ink } else { Color32::from_rgb(0x11, 0x18, 0x27) };
            let (trect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(220.0), 76.0), egui::Sense::hover());
            let cw = trect.width() / 3.0;
            let rh = trect.height() / 4.0;
            for r in 0..4 {
                let is_hdr = r == 0 && st.has_header;
                let row_bg = if is_hdr {
                    h_fill
                } else if st.banded_rows && r % 2 == 1 {
                    b_fill
                } else {
                    plain_bg
                };
                let fg = if is_hdr {
                    h_text
                } else if st.banded_rows && r % 2 == 1 {
                    Color32::from_rgb(0x11, 0x18, 0x27)
                } else {
                    plain_ink
                };
                for c in 0..3 {
                    let cell_r = egui::Rect::from_min_size(
                        trect.min + Vec2::new(c as f32 * cw, r as f32 * rh),
                        Vec2::new(cw, rh),
                    );
                    ui.painter().rect_filled(cell_r, CornerRadius::ZERO, row_bg);
                    ui.painter().rect_stroke(cell_r, CornerRadius::ZERO, Stroke::new(0.6, pal.divider), StrokeKind::Inside);
                    let txt = if is_hdr {
                        match c {
                            0 => "Item ▾",
                            1 => "Qty ▾",
                            _ => "Amount ▾",
                        }
                    } else {
                        match (r, c) {
                            (0, 0) | (1, 0) => "Alpha",
                            (2, 0) => "Beta",
                            (3, 0) => "Gamma",
                            (_, 1) => "12",
                            _ => "₹1,200",
                        }
                    };
                    ui.painter().text(
                        cell_r.center(),
                        egui::Align2::CENTER_CENTER,
                        txt,
                        egui::FontId::proportional(10.0),
                        fg,
                    );
                }
            }
            ui.painter().rect_stroke(trect, CornerRadius::same(3), Stroke::new(1.0, pal.border), StrokeKind::Inside);

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if primary_btn(ui, pal, "Apply Table") {
                    created = Some(CalcTable {
                        name: if st.name.trim().is_empty() { "Table1".into() } else { st.name.trim().into() },
                        range: sel_range,
                        has_header: st.has_header,
                        banded_rows: st.banded_rows,
                        theme: st.theme,
                    });
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    st.open = open && !cancel && created.is_none();
    created
}

// ─────────────────────────────────────────────────────────────────────────────
// Excel Data Tools, What-If Forecast, Sparklines & Slicers Dialogs
// ─────────────────────────────────────────────────────────────────────────────

fn accent_green(pal: &Palette) -> Color32 {
    if pal.is_dark {
        Color32::from_rgb(0x34, 0xD3, 0x99)
    } else {
        Color32::from_rgb(0x10, 0x7C, 0x41)
    }
}

fn primary_btn(ui: &mut egui::Ui, pal: &Palette, label: &str) -> bool {
    let bg = accent_green(pal);
    let fg = if pal.is_dark {
        Color32::from_rgb(0x05, 0x2E, 0x16)
    } else {
        Color32::WHITE
    };
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(fg).strong())
            .fill(bg)
            .corner_radius(CornerRadius::same(4)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Parse `"A1:D10"` or `"A1"` into a normalized [`MergeRange`].
pub fn parse_range_ref(text: &str) -> Option<MergeRange> {
    let s = text.trim();
    if s.is_empty() {
        return None;
    }
    let s = s.rsplit_once('!').map(|(_, r)| r).unwrap_or(s);
    if let Some((a, b)) = s.split_once(':') {
        let p0 = parse_cell_ref(a.trim())?;
        let p1 = parse_cell_ref(b.trim())?;
        Some(((p0.0.min(p1.0), p0.1.min(p1.1)), (p0.0.max(p1.0), p0.1.max(p1.1))))
    } else {
        let p = parse_cell_ref(s)?;
        Some((p, p))
    }
}

/// Parse `"SheetName!A1:D10"` or `"A1:D10"` (using `default_si`) into `(sheet_idx, MergeRange)`.
pub fn parse_sheet_and_range_ref(
    wb: &Workbook,
    default_si: usize,
    text: &str,
) -> Option<(usize, MergeRange)> {
    let s = text.trim();
    if s.is_empty() {
        return None;
    }
    if let Some((sheet_part, rng_part)) = s.rsplit_once('!') {
        let clean = sheet_part.trim().trim_matches('\'');
        let si = wb
            .sheets
            .iter()
            .position(|sh| sh.name.eq_ignore_ascii_case(clean))?;
        let rng = parse_range_ref(rng_part)?;
        Some((si, rng))
    } else {
        let si = default_si.min(wb.sheets.len().saturating_sub(1));
        Some((si, parse_range_ref(s)?))
    }
}

/// Parse comma/space-separated cell refs like `"B2, C2, D2"` into `(row, col)` coordinates.
pub fn parse_cell_list(text: &str) -> Vec<(usize, usize)> {
    text.split([',', ';', ' '])
        .filter_map(|tok| {
            let t = tok.trim();
            if t.is_empty() { None } else { parse_cell_ref(t) }
        })
        .collect()
}

fn col_header_label(sheet: &Sheet, r0: usize, col: usize, has_header: bool) -> String {
    let letter = col_label(col);
    if has_header {
        let raw = sheet.get_raw(r0, col).trim();
        if !raw.is_empty() {
            return format!("{letter}: {raw}");
        }
    }
    format!("Column {letter}")
}

// ── 1. Text to Columns ───────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TtcDelimiter {
    Tab,
    Semicolon,
    #[default]
    Comma,
    Space,
    Other,
}

#[derive(Clone, Debug)]
pub struct TextToColumnsState {
    pub open: bool,
    pub delimited: bool,
    pub delimiter: TtcDelimiter,
    pub other_char: String,
    pub treat_consecutive: bool,
    pub fixed_widths_text: String,
}

impl Default for TextToColumnsState {
    fn default() -> Self {
        Self {
            open: false,
            delimited: true,
            delimiter: TtcDelimiter::Comma,
            other_char: "|".into(),
            treat_consecutive: false,
            fixed_widths_text: "5, 10".into(),
        }
    }
}

impl TextToColumnsState {
    pub fn delimiter_str(&self) -> String {
        match self.delimiter {
            TtcDelimiter::Tab => "\t".into(),
            TtcDelimiter::Semicolon => ";".into(),
            TtcDelimiter::Comma => ",".into(),
            TtcDelimiter::Space => " ".into(),
            TtcDelimiter::Other => self.other_char.clone(),
        }
    }

    pub fn fixed_widths(&self) -> Option<Vec<usize>> {
        if self.delimited {
            return None;
        }
        let mut cuts: Vec<usize> = self
            .fixed_widths_text
            .split([',', ';', ' '])
            .filter_map(|t| t.trim().parse::<usize>().ok())
            .filter(|&n| n > 0)
            .collect();
        cuts.sort_unstable();
        cuts.dedup();
        Some(cuts)
    }
}

/// Render the **Text to Columns** modal with live split preview table.
/// Returns `true` when user clicks **Apply** (caller pushes Undo and calls `split_text_to_columns`).
pub fn show_text_to_columns_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut TextToColumnsState,
    sheet: &Sheet,
    sel_range: MergeRange,
) -> bool {
    let mut apply = false;
    let mut cancel = false;
    let mut open = st.open;
    let ((r0, c0), (r1, _)) = sel_range;
    let (rlo, rhi) = (r0.min(r1), r0.max(r1));
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }

    egui::Window::new(format!(
        "Text to Columns — {}{}:{}{}",
        col_label(c0),
        rlo + 1,
        col_label(c0),
        rhi + 1
    ))
    .id(egui::Id::unique("bo-calc-text-to-columns"))
    .open(&mut open)
    .resizable(true)
    .collapsible(false)
    .default_width(480.0)
    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
    .frame(dialog_frame(pal))
    .show(ctx, |ui| {
        ui.label(egui::RichText::new("Original data type").strong().color(pal.ink));
        ui.horizontal(|ui| {
            ui.radio_value(&mut st.delimited, true, "Delimited");
            ui.radio_value(&mut st.delimited, false, "Fixed width");
        });
        ui.add_space(4.0);
        ui.separator();

        if st.delimited {
            ui.label(egui::RichText::new("Delimiter").strong().color(pal.ink));
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut st.delimiter, TtcDelimiter::Tab, "Tab");
                ui.radio_value(&mut st.delimiter, TtcDelimiter::Semicolon, "Semicolon (;)");
                ui.radio_value(&mut st.delimiter, TtcDelimiter::Comma, "Comma (,)");
                ui.radio_value(&mut st.delimiter, TtcDelimiter::Space, "Space");
                ui.radio_value(&mut st.delimiter, TtcDelimiter::Other, "Other:");
                if st.delimiter == TtcDelimiter::Other {
                    ui.add(egui::TextEdit::singleline(&mut st.other_char).desired_width(40.0));
                }
            });
            ui.checkbox(
                &mut st.treat_consecutive,
                "Treat consecutive delimiters as one",
            );
        } else {
            ui.horizontal(|ui| {
                ui.label("Column break positions (chars):");
                ui.add(
                    egui::TextEdit::singleline(&mut st.fixed_widths_text)
                        .hint_text("e.g. 5, 10, 15")
                        .desired_width(140.0),
                );
            });
            ui.label(
                egui::RichText::new("0-based character offsets separated by commas.")
                    .size(10.0)
                    .color(pal.ink_muted),
            );
        }

        ui.add_space(6.0);
        ui.separator();
        ui.label(
            egui::RichText::new("Data preview (first 6 rows)")
                .strong()
                .color(accent_green(pal)),
        );

        let delim = st.delimiter_str();
        let cuts = st.fixed_widths();
        let mut preview_rows: Vec<Vec<String>> = Vec::new();
        let mut max_cols = 1usize;
        for r in rlo..=rhi.min(rlo + 5) {
            let raw = sheet.get_raw(r, c0);
            let parts = preview_split_line(raw, &delim, cuts.as_deref(), st.treat_consecutive);
            max_cols = max_cols.max(parts.len());
            preview_rows.push(parts);
        }

        egui::Frame::NONE
            .fill(if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) })
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                egui::ScrollArea::both()
                    .id_salt("bo-ttc-preview-scroll")
                    .max_height(150.0)
                    .show(ui, |ui| {
                        egui::Grid::new("bo-ttc-preview-grid")
                            .striped(true)
                            .spacing(Vec2::new(12.0, 4.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("Row").strong().size(10.5).color(pal.ink_muted));
                                for i in 0..max_cols {
                                    ui.label(
                                        egui::RichText::new(col_label(c0 + i))
                                            .strong()
                                            .size(10.5)
                                            .color(accent_green(pal)),
                                    );
                                }
                                ui.end_row();
                                for (idx, parts) in preview_rows.iter().enumerate() {
                                    ui.label(
                                        egui::RichText::new(format!("{}", rlo + idx + 1))
                                            .size(10.5)
                                            .color(pal.ink_muted),
                                    );
                                    for i in 0..max_cols {
                                        let txt = parts.get(i).map(String::as_str).unwrap_or("");
                                        ui.label(egui::RichText::new(txt).size(10.8).color(pal.ink));
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if primary_btn(ui, pal, "Apply") {
                apply = true;
            }
            if ui
                .button("Cancel")
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                cancel = true;
            }
        });
    });
    st.open = open && !apply && !cancel;
    apply
}

// ── 2. Remove Duplicates ─────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct RemoveDupesState {
    pub open: bool,
    pub has_header: bool,
    pub selected_cols: Vec<bool>,
}

impl Default for RemoveDupesState {
    fn default() -> Self {
        Self {
            open: false,
            has_header: true,
            selected_cols: Vec::new(),
        }
    }
}

impl RemoveDupesState {
    pub fn sync_columns(&mut self, ncols: usize) {
        if self.selected_cols.len() != ncols {
            self.selected_cols = vec![true; ncols];
        }
    }

    pub fn key_cols(&self, c0: usize) -> Vec<usize> {
        self.selected_cols
            .iter()
            .enumerate()
            .filter_map(|(i, &on)| if on { Some(c0 + i) } else { None })
            .collect()
    }
}

/// Render the **Remove Duplicates** modal dialog. Returns `true` on **Apply**.
pub fn show_remove_duplicates_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut RemoveDupesState,
    sheet: &Sheet,
    sel_range: MergeRange,
) -> bool {
    let mut apply = false;
    let mut cancel = false;
    let mut open = st.open;
    let ((r0, c0), (r1, c1)) = sel_range;
    let (rlo, clo, chi) = (r0.min(r1), c0.min(c1), c0.max(c1));
    let ncols = chi.saturating_sub(clo) + 1;
    st.sync_columns(ncols);
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }

    egui::Window::new(format!("Remove Duplicates — {}", range_label(sel_range)))
        .id(egui::Id::unique("bo-calc-remove-duplicates"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(340.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.checkbox(&mut st.has_header, "My data has headers");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .small_button("Select All")
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    st.selected_cols.fill(true);
                }
                if ui
                    .small_button("Unselect All")
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    st.selected_cols.fill(false);
                }
            });
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Columns to check:").strong().color(pal.ink));
            egui::Frame::NONE
                .fill(if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) })
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("bo-dedup-cols-scroll")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            for i in 0..ncols {
                                let lbl = col_header_label(sheet, rlo, clo + i, st.has_header);
                                ui.checkbox(&mut st.selected_cols[i], lbl);
                            }
                        });
                });

            let any_selected = st.selected_cols.iter().any(|&b| b);
            if !any_selected {
                ui.label(
                    egui::RichText::new("Select at least one column.")
                        .size(10.2)
                        .color(pal.danger),
                );
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(any_selected, |ui| {
                    if primary_btn(ui, pal, "Apply") {
                        apply = true;
                    }
                });
                if ui
                    .button("Cancel")
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    cancel = true;
                }
            });
        });
    st.open = open && !apply && !cancel;
    apply
}

// ── 3. Consolidate ───────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct ConsolidateState {
    pub open: bool,
    pub agg: PivotAgg,
    pub draft_range: String,
    pub sources: Vec<String>,
    pub use_headers: bool,
}

impl Default for ConsolidateState {
    fn default() -> Self {
        Self {
            open: false,
            agg: PivotAgg::Sum,
            draft_range: String::new(),
            sources: Vec::new(),
            use_headers: true,
        }
    }
}

impl ConsolidateState {
    pub fn parsed_sources(&self, wb: &Workbook, default_si: usize) -> Vec<(usize, MergeRange)> {
        self.sources
            .iter()
            .filter_map(|s| parse_sheet_and_range_ref(wb, default_si, s))
            .collect()
    }
}

/// Render the **Consolidate** modal dialog. Returns `true` on **Apply**.
pub fn show_consolidate_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut ConsolidateState,
    wb: &Workbook,
    active_si: usize,
) -> bool {
    let mut apply = false;
    let mut cancel = false;
    let mut open = st.open;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }

    egui::Window::new("Consolidate")
        .id(egui::Id::unique("bo-calc-consolidate"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(390.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Function:");
                egui::ComboBox::from_id_salt("bo-consolidate-agg")
                    .selected_text(
                        PivotAgg::ALL
                            .iter()
                            .find(|(a, _)| *a == st.agg)
                            .map(|(_, l)| *l)
                            .unwrap_or("Sum"),
                    )
                    .show_ui(ui, |ui| {
                        for (a, lbl) in PivotAgg::ALL {
                            ui.selectable_value(&mut st.agg, a, lbl);
                        }
                    });
            });
            ui.add_space(4.0);
            ui.label("Reference (e.g. Sheet1!A1:D10 or A1:D10):");
            ui.horizontal(|ui| {
                let te = ui.add(
                    egui::TextEdit::singleline(&mut st.draft_range)
                        .hint_text("Sheet1!A1:C10")
                        .desired_width(240.0),
                );
                let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui
                    .button("Add")
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                    || enter)
                    && !st.draft_range.trim().is_empty()
                {
                    let trimmed = st.draft_range.trim().to_string();
                    if parse_sheet_and_range_ref(wb, active_si, &trimmed).is_some()
                        && !st.sources.contains(&trimmed)
                    {
                        st.sources.push(trimmed);
                        st.draft_range.clear();
                    }
                }
            });
            if !st.draft_range.trim().is_empty()
                && parse_sheet_and_range_ref(wb, active_si, &st.draft_range).is_none()
            {
                ui.label(
                    egui::RichText::new("Invalid sheet or range reference.")
                        .size(10.0)
                        .color(pal.danger),
                );
            }

            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!("All references ({}):", st.sources.len()))
                    .strong()
                    .color(pal.ink),
            );
            let mut remove_idx = None;
            egui::Frame::NONE
                .fill(if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) })
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    if st.sources.is_empty() {
                        ui.label(
                            egui::RichText::new("No source ranges added yet.")
                                .size(10.4)
                                .color(pal.ink_muted),
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("bo-consolidate-list")
                            .max_height(130.0)
                            .show(ui, |ui| {
                                for (i, src) in st.sources.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(src).color(pal.ink));
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .small_button("Remove")
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                    .clicked()
                                                {
                                                    remove_idx = Some(i);
                                                }
                                            },
                                        );
                                    });
                                }
                            });
                    }
                });
            if let Some(i) = remove_idx {
                st.sources.remove(i);
            }

            ui.add_space(4.0);
            ui.checkbox(&mut st.use_headers, "Use labels in top row & left column");

            let can_apply = !st.parsed_sources(wb, active_si).is_empty();
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(can_apply, |ui| {
                    if primary_btn(ui, pal, "Apply") {
                        apply = true;
                    }
                });
                if ui
                    .button("Cancel")
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    cancel = true;
                }
            });
        });
    st.open = open && !apply && !cancel;
    apply
}

// ── 4. Scenario Manager ──────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum ScenarioAction {
    Show(usize),
    Add(ScenarioDef),
    Update(usize, ScenarioDef),
    Delete(usize),
}

#[derive(Clone, Debug, Default)]
pub struct ScenarioManagerState {
    pub open: bool,
    pub editing_idx: Option<usize>,
    pub name: String,
    pub changing_cells: String,
    pub values: String,
    pub comment: String,
}

impl ScenarioManagerState {
    fn clear_form(&mut self) {
        self.editing_idx = None;
        self.name.clear();
        self.changing_cells.clear();
        self.values.clear();
        self.comment.clear();
    }

    fn load_from(&mut self, idx: usize, sc: &ScenarioDef) {
        self.editing_idx = Some(idx);
        self.name = sc.name.clone();
        self.changing_cells = sc
            .changing_cells
            .iter()
            .map(|&(r, c)| format!("{}{}", col_label(c), r + 1))
            .collect::<Vec<_>>()
            .join(", ");
        self.values = sc.values.join(", ");
        self.comment = sc.comment.clone();
    }
}

/// Render the **Scenario Manager** modal dialog.
/// Returns `Some(ScenarioAction)` when the user adds, updates, deletes, or shows a scenario.
pub fn show_scenario_manager_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut ScenarioManagerState,
    sheet: &Sheet,
) -> Option<ScenarioAction> {
    let mut action = None;
    let mut close_req = false;
    let mut open = st.open;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        close_req = true;
    }

    egui::Window::new("Scenario Manager")
        .id(egui::Id::unique("bo-calc-scenario-manager"))
        .open(&mut open)
        .resizable(true)
        .collapsible(false)
        .default_width(430.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new(format!("Saved Scenarios ({})", sheet.scenarios.len()))
                    .strong()
                    .color(pal.ink),
            );
            egui::Frame::NONE
                .fill(if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) })
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    if sheet.scenarios.is_empty() {
                        ui.label(
                            egui::RichText::new("No scenarios saved yet. Add one below.")
                                .size(10.4)
                                .color(pal.ink_muted),
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("bo-scenarios-scroll")
                            .max_height(150.0)
                            .show(ui, |ui| {
                                for (i, sc) in sheet.scenarios.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        let cells_txt = sc
                                            .changing_cells
                                            .iter()
                                            .map(|&(r, c)| format!("{}{}", col_label(c), r + 1))
                                            .collect::<Vec<_>>()
                                            .join(",");
                                        ui.vertical(|ui| {
                                            ui.label(
                                                egui::RichText::new(&sc.name)
                                                    .strong()
                                                    .color(pal.ink),
                                            );
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{cells_txt}  {}",
                                                    sc.comment
                                                ))
                                                .size(9.8)
                                                .color(pal.ink_muted),
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .small_button("Delete")
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                    .clicked()
                                                {
                                                    action = Some(ScenarioAction::Delete(i));
                                                    if st.editing_idx == Some(i) {
                                                        st.clear_form();
                                                    }
                                                }
                                                if ui
                                                    .small_button("Edit")
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                    .clicked()
                                                {
                                                    st.load_from(i, sc);
                                                }
                                                if ui
                                                    .small_button("Show")
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                    .clicked()
                                                {
                                                    action = Some(ScenarioAction::Show(i));
                                                }
                                            },
                                        );
                                    });
                                    ui.separator();
                                }
                            });
                    }
                });

            ui.add_space(6.0);
            let form_title = if st.editing_idx.is_some() {
                "Edit Scenario"
            } else {
                "Add New Scenario"
            };
            ui.label(
                egui::RichText::new(form_title)
                    .strong()
                    .color(accent_green(pal)),
            );
            egui::Grid::new("bo-scenario-form")
                .num_columns(2)
                .spacing(Vec2::new(8.0, 4.0))
                .show(ui, |ui| {
                    ui.label("Name:");
                    ui.add(
                        egui::TextEdit::singleline(&mut st.name)
                            .hint_text("Best Case")
                            .desired_width(240.0),
                    );
                    ui.end_row();
                    ui.label("Changing cells:");
                    ui.add(
                        egui::TextEdit::singleline(&mut st.changing_cells)
                            .hint_text("B2, C2")
                            .desired_width(240.0),
                    );
                    ui.end_row();
                    ui.label("Values:");
                    ui.add(
                        egui::TextEdit::singleline(&mut st.values)
                            .hint_text("60000, 18")
                            .desired_width(240.0),
                    );
                    ui.end_row();
                    ui.label("Comment:");
                    ui.add(
                        egui::TextEdit::singleline(&mut st.comment)
                            .hint_text("Optional note")
                            .desired_width(240.0),
                    );
                    ui.end_row();
                });

            let cells = parse_cell_list(&st.changing_cells);
            let vals: Vec<String> = st
                .values
                .split(',')
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .collect();
            let valid = !st.name.trim().is_empty() && !cells.is_empty() && !vals.is_empty();

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let save_lbl = if st.editing_idx.is_some() {
                    "Save Changes"
                } else {
                    "+ Add Scenario"
                };
                ui.add_enabled_ui(valid, |ui| {
                    if primary_btn(ui, pal, save_lbl) {
                        let def = ScenarioDef {
                            name: st.name.trim().to_string(),
                            changing_cells: cells,
                            values: vals,
                            comment: st.comment.trim().to_string(),
                        };
                        action = Some(match st.editing_idx {
                            Some(idx) => ScenarioAction::Update(idx, def),
                            None => ScenarioAction::Add(def),
                        });
                        st.clear_form();
                    }
                });
                if st.editing_idx.is_some()
                    && ui
                        .button("Cancel Edit")
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                {
                    st.clear_form();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button("Close")
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        close_req = true;
                    }
                });
            });
        });
    st.open = open && !close_req;
    action
}

// ── 5. Data Table (What-If 1-var & 2-var) ────────────────────────────────────

#[derive(Clone, Debug, Default)]
pub struct DataTableState {
    pub open: bool,
    pub row_input: String,
    pub col_input: String,
}

impl DataTableState {
    pub fn row_input_ref(&self) -> Option<(usize, usize)> {
        let t = self.row_input.trim();
        if t.is_empty() { None } else { parse_cell_ref(t) }
    }

    pub fn col_input_ref(&self) -> Option<(usize, usize)> {
        let t = self.col_input.trim();
        if t.is_empty() { None } else { parse_cell_ref(t) }
    }
}

/// Render the **What-If Data Table** modal dialog (1-variable or 2-variable).
/// Returns `true` on **Apply**.
pub fn show_data_table_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut DataTableState,
) -> bool {
    let mut apply = false;
    let mut cancel = false;
    let mut open = st.open;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }

    egui::Window::new("Data Table (What-If Analysis)")
        .id(egui::Id::unique("bo-calc-data-table"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(320.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new(
                    "Substitutes row and/or column values from the selected range into the formula at the top-left corner.",
                )
                .size(10.4)
                .color(pal.ink_muted),
            );
            ui.add_space(6.0);
            egui::Grid::new("bo-data-table-grid")
                .num_columns(2)
                .spacing(Vec2::new(8.0, 6.0))
                .show(ui, |ui| {
                    ui.label("Row input cell:");
                    ui.add(
                        egui::TextEdit::singleline(&mut st.row_input)
                            .hint_text("e.g. B1")
                            .desired_width(90.0),
                    );
                    ui.end_row();
                    ui.label("Column input cell:");
                    ui.add(
                        egui::TextEdit::singleline(&mut st.col_input)
                            .hint_text("e.g. B2")
                            .desired_width(90.0),
                    );
                    ui.end_row();
                });

            let has_row = !st.row_input.trim().is_empty();
            let has_col = !st.col_input.trim().is_empty();
            let row_ok = !has_row || st.row_input_ref().is_some();
            let col_ok = !has_col || st.col_input_ref().is_some();
            let valid = (has_row || has_col) && row_ok && col_ok;
            if (!row_ok || !col_ok) && (has_row || has_col) {
                ui.label(
                    egui::RichText::new("Enter a valid cell reference such as B1.")
                        .size(10.0)
                        .color(pal.danger),
                );
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(valid, |ui| {
                    if primary_btn(ui, pal, "Apply") {
                        apply = true;
                    }
                });
                if ui
                    .button("Cancel")
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    cancel = true;
                }
            });
        });
    st.open = open && !apply && !cancel;
    apply
}

// ── 6. Forecast Sheet ────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct ForecastSheetState {
    pub open: bool,
    pub horizon: usize,
    pub confidence_pct: u32,
    pub insert_rows: bool,
    pub insert_chart: bool,
}

impl Default for ForecastSheetState {
    fn default() -> Self {
        Self {
            open: false,
            horizon: 6,
            confidence_pct: 95,
            insert_rows: true,
            insert_chart: true,
        }
    }
}

impl ForecastSheetState {
    /// Two-sided normal z-value matching the selected confidence interval.
    pub fn confidence_z(&self) -> f64 {
        match self.confidence_pct {
            80 => 1.2816,
            90 => 1.6449,
            99 => 2.5758,
            _ => 1.96,
        }
    }
}

/// Render the **Create Forecast Sheet** modal dialog. Returns `true` on **Create**.
pub fn show_forecast_sheet_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut ForecastSheetState,
    sel_range: MergeRange,
) -> bool {
    let mut create = false;
    let mut cancel = false;
    let mut open = st.open;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }

    egui::Window::new(format!("Create Forecast Sheet — {}", range_label(sel_range)))
        .id(egui::Id::unique("bo-calc-forecast-sheet"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(360.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Forecast horizon (periods):");
                ui.add(egui::Slider::new(&mut st.horizon, 1..=30));
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Confidence interval:");
                for pct in [80u32, 90, 95, 99] {
                    ui.selectable_value(&mut st.confidence_pct, pct, format!("{pct}%"));
                }
            });
            ui.add_space(6.0);
            ui.checkbox(&mut st.insert_rows, "Insert forecast & lower/upper bound rows");
            ui.checkbox(&mut st.insert_chart, "Insert Line Chart of forecast");
            ui.label(
                egui::RichText::new("Uses linear regression with residual confidence bounds.")
                    .size(10.0)
                    .color(pal.ink_muted),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(st.insert_rows || st.insert_chart, |ui| {
                    if primary_btn(ui, pal, "Create") {
                        create = true;
                    }
                });
                if ui
                    .button("Cancel")
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    cancel = true;
                }
            });
        });
    st.open = open && !create && !cancel;
    create
}

// ── 7. Subtotal Dialog ───────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct SubtotalDialogState {
    pub open: bool,
    pub has_header: bool,
    pub group_col_offset: usize,
    pub agg: PivotAgg,
    pub value_cols: Vec<bool>,
}

impl Default for SubtotalDialogState {
    fn default() -> Self {
        Self {
            open: false,
            has_header: true,
            group_col_offset: 0,
            agg: PivotAgg::Sum,
            value_cols: Vec::new(),
        }
    }
}

impl SubtotalDialogState {
    pub fn sync_columns(&mut self, ncols: usize) {
        if self.value_cols.len() != ncols {
            self.value_cols = (0..ncols).map(|i| i + 1 == ncols).collect();
        }
        if self.group_col_offset >= ncols {
            self.group_col_offset = 0;
        }
    }

    pub fn selected_value_cols(&self, c0: usize) -> Vec<usize> {
        self.value_cols
            .iter()
            .enumerate()
            .filter_map(|(i, &on)| if on { Some(c0 + i) } else { None })
            .collect()
    }
}

/// Render the **Subtotal** modal dialog (inserts subtotal formula rows & outline groups).
/// Returns `true` on **Apply**.
pub fn show_subtotal_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut SubtotalDialogState,
    sheet: &Sheet,
    sel_range: MergeRange,
) -> bool {
    let mut apply = false;
    let mut cancel = false;
    let mut open = st.open;
    let ((r0, c0), (r1, c1)) = sel_range;
    let (rlo, clo, chi) = (r0.min(r1), c0.min(c1), c0.max(c1));
    let ncols = chi.saturating_sub(clo) + 1;
    st.sync_columns(ncols);
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }

    egui::Window::new(format!("Subtotal — {}", range_label(sel_range)))
        .id(egui::Id::unique("bo-calc-subtotal"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(350.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.checkbox(&mut st.has_header, "My data has headers");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("At each change in:");
                let cur_lbl =
                    col_header_label(sheet, rlo, clo + st.group_col_offset, st.has_header);
                egui::ComboBox::from_id_salt("bo-subtotal-group-col")
                    .selected_text(cur_lbl)
                    .show_ui(ui, |ui| {
                        for i in 0..ncols {
                            let lbl = col_header_label(sheet, rlo, clo + i, st.has_header);
                            ui.selectable_value(&mut st.group_col_offset, i, lbl);
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Use function:");
                egui::ComboBox::from_id_salt("bo-subtotal-agg")
                    .selected_text(
                        PivotAgg::ALL
                            .iter()
                            .find(|(a, _)| *a == st.agg)
                            .map(|(_, l)| *l)
                            .unwrap_or("Sum"),
                    )
                    .show_ui(ui, |ui| {
                        for (a, lbl) in PivotAgg::ALL {
                            ui.selectable_value(&mut st.agg, a, lbl);
                        }
                    });
            });
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Add subtotal to:").strong().color(pal.ink));
            egui::Frame::NONE
                .fill(if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) })
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("bo-subtotal-cols-scroll")
                        .max_height(150.0)
                        .show(ui, |ui| {
                            for i in 0..ncols {
                                let lbl = col_header_label(sheet, rlo, clo + i, st.has_header);
                                ui.checkbox(&mut st.value_cols[i], lbl);
                            }
                        });
                });
            ui.label(
                egui::RichText::new("Also creates collapsible row outline groups.")
                    .size(10.0)
                    .color(pal.ink_muted),
            );
            let any_val = st.value_cols.iter().any(|&b| b);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(any_val, |ui| {
                    if primary_btn(ui, pal, "Apply") {
                        apply = true;
                    }
                });
                if ui
                    .button("Cancel")
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    cancel = true;
                }
            });
        });
    st.open = open && !apply && !cancel;
    apply
}

// ── 8. Sparkline Dialog ──────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct SparklineDialogState {
    pub open: bool,
    pub data_range: String,
    pub location_cell: String,
    pub kind: SparklineKind,
    pub show_markers: bool,
    pub show_high_low: bool,
    pub color_rgb: [u8; 3],
}

impl Default for SparklineDialogState {
    fn default() -> Self {
        Self {
            open: false,
            data_range: String::new(),
            location_cell: String::new(),
            kind: SparklineKind::Line,
            show_markers: false,
            show_high_low: true,
            color_rgb: [0x15, 0x80, 0x3D],
        }
    }
}

/// Render the **Create Sparkline** modal dialog. Returns `Some(SparklineDef)` on **Insert**.
pub fn show_sparkline_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut SparklineDialogState,
) -> Option<SparklineDef> {
    let mut created = None;
    let mut cancel = false;
    let mut open = st.open;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }

    egui::Window::new("Create Sparkline")
        .id(egui::Id::unique("bo-calc-sparkline"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(360.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            egui::Grid::new("bo-sparkline-grid")
                .num_columns(2)
                .spacing(Vec2::new(8.0, 6.0))
                .show(ui, |ui| {
                    ui.label("Data range:");
                    ui.add(
                        egui::TextEdit::singleline(&mut st.data_range)
                            .hint_text("e.g. B2:F2")
                            .desired_width(150.0),
                    );
                    ui.end_row();
                    ui.label("Location cell:");
                    ui.add(
                        egui::TextEdit::singleline(&mut st.location_cell)
                            .hint_text("e.g. G2")
                            .desired_width(150.0),
                    );
                    ui.end_row();
                });

            ui.add_space(6.0);
            ui.label(egui::RichText::new("Type:").strong().color(pal.ink));
            ui.horizontal(|ui| {
                for (k, lbl) in SparklineKind::ALL {
                    ui.radio_value(&mut st.kind, k, lbl);
                }
            });

            ui.add_space(4.0);
            ui.checkbox(&mut st.show_markers, "Show markers");
            ui.checkbox(&mut st.show_high_low, "Highlight high & low points");

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Color:");
                for rgb in [
                    [0x15, 0x80, 0x3D],
                    [0x25, 0x63, 0xEB],
                    [0xEA, 0x58, 0x0C],
                    [0xDC, 0x26, 0x26],
                    [0x7C, 0x3A, 0xED],
                    [0x0F, 0x17, 0x2A],
                ] {
                    if color_swatch(ui, pal, rgb, st.color_rgb == rgb) {
                        st.color_rgb = rgb;
                    }
                }
            });

            // Live sparkline style preview
            ui.add_space(6.0);
            let (srect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(180.0), 40.0), egui::Sense::hover());
            let sbg = if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) };
            ui.painter().rect_filled(srect, CornerRadius::same(4), sbg);
            ui.painter().rect_stroke(srect, CornerRadius::same(4), Stroke::new(1.0, pal.divider), StrokeKind::Inside);
            let sample = [2.0_f32, 5.0, 3.0, 8.0, -1.0, 6.0, 4.0];
            let main_col = Color32::from_rgb(st.color_rgb[0], st.color_rgb[1], st.color_rgb[2]);
            let pad = 8.0;
            let sw = (srect.width() - pad * 2.0).max(10.0);
            let sh = (srect.height() - pad * 2.0).max(10.0);
            match st.kind {
                SparklineKind::Line => {
                    let pts: Vec<egui::Pos2> = sample
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let x = srect.left() + pad + sw * (i as f32 / (sample.len() - 1) as f32);
                            let y = srect.bottom() - pad - sh * ((v + 1.0) / 9.0);
                            egui::Pos2::new(x, y)
                        })
                        .collect();
                    for seg in pts.windows(2) {
                        ui.painter().line_segment([seg[0], seg[1]], Stroke::new(1.8, main_col));
                    }
                    for (i, &p) in pts.iter().enumerate() {
                        if st.show_high_low && i == 3 {
                            ui.painter().circle_filled(p, 3.2, Color32::from_rgb(0x16, 0xA3, 0x4A));
                        } else if st.show_high_low && i == 4 {
                            ui.painter().circle_filled(p, 3.2, Color32::from_rgb(0xDC, 0x26, 0x26));
                        } else if st.show_markers {
                            ui.painter().circle_filled(p, 2.5, main_col);
                        }
                    }
                }
                SparklineKind::Column => {
                    let bw = sw / sample.len() as f32;
                    for (i, &v) in sample.iter().enumerate() {
                        let frac = ((v + 1.0) / 9.0).clamp(0.08, 1.0);
                        let col = if st.show_high_low && i == 3 {
                            Color32::from_rgb(0x16, 0xA3, 0x4A)
                        } else if st.show_high_low && i == 4 {
                            Color32::from_rgb(0xDC, 0x26, 0x26)
                        } else {
                            main_col
                        };
                        let bh = sh * frac;
                        let r = egui::Rect::from_min_size(
                            egui::Pos2::new(srect.left() + pad + i as f32 * bw + 3.0, srect.bottom() - pad - bh),
                            Vec2::new((bw - 6.0).max(4.0), bh),
                        );
                        ui.painter().rect_filled(r, CornerRadius::same(1), col);
                    }
                }
                SparklineKind::WinLoss => {
                    let bw = sw / sample.len() as f32;
                    let mid_y = srect.center().y;
                    ui.painter().line_segment(
                        [egui::Pos2::new(srect.left() + pad, mid_y), egui::Pos2::new(srect.right() - pad, mid_y)],
                        Stroke::new(0.8, pal.divider),
                    );
                    for (i, &v) in sample.iter().enumerate() {
                        let (y0, col) = if v >= 0.0 {
                            (mid_y - sh * 0.4, main_col)
                        } else {
                            (mid_y, Color32::from_rgb(0xDC, 0x26, 0x26))
                        };
                        let r = egui::Rect::from_min_size(
                            egui::Pos2::new(srect.left() + pad + i as f32 * bw + 3.0, y0),
                            Vec2::new((bw - 6.0).max(4.0), sh * 0.4),
                        );
                        ui.painter().rect_filled(r, CornerRadius::same(1), col);
                    }
                }
            }

            let src = parse_range_ref(&st.data_range);
            let dst = parse_cell_ref(st.location_cell.trim());
            let valid = src.is_some() && dst.is_some();
            if (!st.data_range.trim().is_empty() || !st.location_cell.trim().is_empty()) && !valid {
                ui.label(
                    egui::RichText::new("Enter a valid data range and destination cell.")
                        .size(10.0)
                        .color(pal.danger),
                );
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(valid, |ui| {
                    if primary_btn(ui, pal, "Insert") {
                        if let (Some(source), Some(dest)) = (src, dst) {
                            created = Some(SparklineDef {
                                dest,
                                source,
                                kind: st.kind,
                                color_hex: rgb_to_hex(st.color_rgb),
                                show_markers: st.show_markers,
                                show_high_low: st.show_high_low,
                            });
                        }
                    }
                });
                if ui
                    .button("Cancel")
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    cancel = true;
                }
            });
        });
    st.open = open && !cancel && created.is_none();
    created
}

// ── 9. Slicer Dialog ─────────────────────────────────────────────────────────

#[derive(Clone, Debug, Default)]
pub struct SlicerDialogState {
    pub open: bool,
    pub col_offset: usize,
    pub title: String,
    pub title_edited: bool,
}

/// Render the **Insert Slicer** modal dialog. Returns `Some(SlicerDef)` on **Insert**.
pub fn show_slicer_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut SlicerDialogState,
    sheet: &Sheet,
    table_range: MergeRange,
) -> Option<SlicerDef> {
    let mut created = None;
    let mut cancel = false;
    let mut open = st.open;
    let ((r0, c0), (r1, c1)) = table_range;
    let (rlo, clo, chi) = (r0.min(r1), c0.min(c1), c0.max(c1));
    let ncols = chi.saturating_sub(clo) + 1;
    if st.col_offset >= ncols {
        st.col_offset = 0;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }

    let raw_col_title = |offset: usize| -> String {
        let h = sheet.get_raw(rlo, clo + offset).trim();
        if !h.is_empty() {
            h.to_string()
        } else {
            format!("Column {}", col_label(clo + offset))
        }
    };
    if !st.title_edited && st.title.trim().is_empty() {
        st.title = raw_col_title(st.col_offset);
    }

    egui::Window::new(format!("Insert Slicer — {}", range_label(table_range)))
        .id(egui::Id::unique("bo-calc-slicer"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(350.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.label(egui::RichText::new("Select column to filter:").strong().color(pal.ink));
            egui::Frame::NONE
                .fill(if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) })
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("bo-slicer-cols-scroll")
                        .max_height(150.0)
                        .show(ui, |ui| {
                            for i in 0..ncols {
                                let lbl = col_header_label(sheet, rlo, clo + i, true);
                                if ui.radio_value(&mut st.col_offset, i, lbl).clicked()
                                    && !st.title_edited
                                {
                                    st.title = raw_col_title(i);
                                }
                            }
                        });
                });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Slicer title:");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut st.title)
                        .hint_text("Filter title")
                        .desired_width(180.0),
                );
                if resp.changed() {
                    st.title_edited = true;
                }
            });

            // Mini preview of slicer buttons from actual sheet values
            let rhi = r0.max(r1);
            let mut uniq = Vec::new();
            for r in (rlo + 1)..=rhi {
                let v = sheet.get_raw(r, clo + st.col_offset).trim().to_string();
                if !v.is_empty() && !uniq.contains(&v) {
                    uniq.push(v);
                    if uniq.len() >= 4 {
                        break;
                    }
                }
            }
            if !uniq.is_empty() {
                ui.add_space(6.0);
                egui::Frame::NONE
                    .fill(if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) })
                    .stroke(Stroke::new(1.0, pal.divider))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(format!("Preview: {}", st.title.trim())).strong().size(10.5).color(accent_green(pal)));
                        ui.horizontal_wrapped(|ui| {
                            for v in &uniq {
                                ui.label(egui::RichText::new(format!("[ {v} ]")).size(10.0).color(pal.ink));
                            }
                        });
                    });
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if primary_btn(ui, pal, "Insert") {
                    let offset = sheet.slicers.len() as f32;
                    let title = if st.title.trim().is_empty() {
                        raw_col_title(st.col_offset)
                    } else {
                        st.title.trim().to_string()
                    };
                    created = Some(SlicerDef {
                        title,
                        col: clo + st.col_offset,
                        table_range,
                        selected_values: Vec::new(),
                        x_pos: 220.0 + (offset % 6.0) * 28.0,
                        y_pos: 140.0 + (offset % 6.0) * 24.0,
                        width: 170.0,
                        height: 210.0,
                    });
                }
                if ui
                    .button("Cancel")
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    cancel = true;
                }
            });
        });
    st.open = open && !cancel && created.is_none();
    created
}

/// Metadata entry for the **Insert Function Wizard (`Shift+F3`)**.
#[derive(Clone, Copy, Debug)]
pub struct FunctionEntry {
    pub name: &'static str,
    pub category: &'static str,
    pub syntax: &'static str,
    pub description: &'static str,
}

pub const FUNCTION_CATEGORIES: &[&str] = &[
    "All",
    "Math & Trig",
    "Statistical",
    "Logical",
    "Lookup & Ref",
    "Financial",
    "Text",
    "Date & Time",
    "GST & India",
];

pub const FUNCTION_CATALOG: &[FunctionEntry] = &[
    // Math & Trig (18)
    FunctionEntry { name: "SUM", category: "Math & Trig", syntax: "SUM(number1, [number2], ...)", description: "Adds all numeric values in the specified ranges." },
    FunctionEntry { name: "SUMIF", category: "Math & Trig", syntax: "SUMIF(range, criteria, [sum_range])", description: "Sums cells that satisfy a single condition." },
    FunctionEntry { name: "SUMIFS", category: "Math & Trig", syntax: "SUMIFS(sum_range, criteria_range1, criteria1, ...)", description: "Sums cells that satisfy multiple conditions." },
    FunctionEntry { name: "SUMPRODUCT", category: "Math & Trig", syntax: "SUMPRODUCT(array1, [array2], ...)", description: "Multiplies corresponding components in arrays and returns their sum." },
    FunctionEntry { name: "ROUND", category: "Math & Trig", syntax: "ROUND(number, num_digits)", description: "Rounds a number to a specified number of digits." },
    FunctionEntry { name: "ROUNDUP", category: "Math & Trig", syntax: "ROUNDUP(number, num_digits)", description: "Rounds a number away from zero." },
    FunctionEntry { name: "ROUNDDOWN", category: "Math & Trig", syntax: "ROUNDDOWN(number, num_digits)", description: "Rounds a number toward zero." },
    FunctionEntry { name: "CEILING", category: "Math & Trig", syntax: "CEILING(number, significance)", description: "Rounds a number up to the nearest multiple of significance." },
    FunctionEntry { name: "FLOOR", category: "Math & Trig", syntax: "FLOOR(number, significance)", description: "Rounds a number down to the nearest multiple of significance." },
    FunctionEntry { name: "INT", category: "Math & Trig", syntax: "INT(number)", description: "Rounds a number down to the nearest integer." },
    FunctionEntry { name: "MOD", category: "Math & Trig", syntax: "MOD(number, divisor)", description: "Returns the remainder after dividing number by divisor." },
    FunctionEntry { name: "POWER", category: "Math & Trig", syntax: "POWER(number, power)", description: "Returns the result of a number raised to a power." },
    FunctionEntry { name: "SQRT", category: "Math & Trig", syntax: "SQRT(number)", description: "Returns the positive square root of a number." },
    FunctionEntry { name: "ABS", category: "Math & Trig", syntax: "ABS(number)", description: "Returns the absolute value of a number." },
    FunctionEntry { name: "EXP", category: "Math & Trig", syntax: "EXP(number)", description: "Returns e raised to the power of a given number." },
    FunctionEntry { name: "LN", category: "Math & Trig", syntax: "LN(number)", description: "Returns the natural logarithm of a number." },
    FunctionEntry { name: "LOG", category: "Math & Trig", syntax: "LOG(number, [base])", description: "Returns the logarithm of a number to the specified base." },
    FunctionEntry { name: "PI", category: "Math & Trig", syntax: "PI()", description: "Returns the mathematical constant pi (3.14159265358979)." },
    // Statistical (15)
    FunctionEntry { name: "AVERAGE", category: "Statistical", syntax: "AVERAGE(number1, [number2], ...)", description: "Returns the arithmetic mean of the arguments." },
    FunctionEntry { name: "AVERAGEIF", category: "Statistical", syntax: "AVERAGEIF(range, criteria, [average_range])", description: "Returns the average of cells that meet a single criterion." },
    FunctionEntry { name: "AVERAGEIFS", category: "Statistical", syntax: "AVERAGEIFS(avg_range, criteria_range1, criteria1, ...)", description: "Returns the average of cells that meet multiple criteria." },
    FunctionEntry { name: "COUNT", category: "Statistical", syntax: "COUNT(value1, [value2], ...)", description: "Counts the number of cells that contain numbers." },
    FunctionEntry { name: "COUNTA", category: "Statistical", syntax: "COUNTA(value1, [value2], ...)", description: "Counts the number of non-empty cells in a range." },
    FunctionEntry { name: "COUNTBLANK", category: "Statistical", syntax: "COUNTBLANK(range)", description: "Counts empty cells in the specified range." },
    FunctionEntry { name: "COUNTIF", category: "Statistical", syntax: "COUNTIF(range, criteria)", description: "Counts cells within a range that meet a single condition." },
    FunctionEntry { name: "COUNTIFS", category: "Statistical", syntax: "COUNTIFS(criteria_range1, criteria1, ...)", description: "Counts cells that meet multiple conditions." },
    FunctionEntry { name: "MEDIAN", category: "Statistical", syntax: "MEDIAN(number1, [number2], ...)", description: "Returns the middle value in a set of numbers." },
    FunctionEntry { name: "STDEV.S", category: "Statistical", syntax: "STDEV.S(number1, [number2], ...)", description: "Estimates standard deviation based on a sample." },
    FunctionEntry { name: "LARGE", category: "Statistical", syntax: "LARGE(array, k)", description: "Returns the k-th largest value in a data set." },
    FunctionEntry { name: "SMALL", category: "Statistical", syntax: "SMALL(array, k)", description: "Returns the k-th smallest value in a data set." },
    FunctionEntry { name: "MIN", category: "Statistical", syntax: "MIN(number1, [number2], ...)", description: "Returns the smallest numeric value in a range." },
    FunctionEntry { name: "MAX", category: "Statistical", syntax: "MAX(number1, [number2], ...)", description: "Returns the largest numeric value in a range." },
    FunctionEntry { name: "SPARKLINE", category: "Statistical", syntax: "SPARKLINE(range, [type])", description: "Renders an in-cell mini vector chart for a series." },
    // Logical (11)
    FunctionEntry { name: "IF", category: "Logical", syntax: "IF(logical_test, value_if_true, [value_if_false])", description: "Returns one value if a condition is true and another if false." },
    FunctionEntry { name: "IFS", category: "Logical", syntax: "IFS(test1, value1, [test2, value2], ...)", description: "Checks multiple conditions and returns the first matching value." },
    FunctionEntry { name: "SWITCH", category: "Logical", syntax: "SWITCH(expr, val1, result1, ..., [default])", description: "Evaluates an expression against a list of values and returns a match." },
    FunctionEntry { name: "AND", category: "Logical", syntax: "AND(logical1, [logical2], ...)", description: "Returns TRUE if all arguments evaluate to TRUE." },
    FunctionEntry { name: "OR", category: "Logical", syntax: "OR(logical1, [logical2], ...)", description: "Returns TRUE if any argument evaluates to TRUE." },
    FunctionEntry { name: "XOR", category: "Logical", syntax: "XOR(logical1, [logical2], ...)", description: "Returns logical exclusive OR of all arguments." },
    FunctionEntry { name: "NOT", category: "Logical", syntax: "NOT(logical)", description: "Reverses the boolean logic of its argument." },
    FunctionEntry { name: "IFERROR", category: "Logical", syntax: "IFERROR(value, value_if_error)", description: "Returns a fallback value if a formula evaluates to an error." },
    FunctionEntry { name: "IFNA", category: "Logical", syntax: "IFNA(value, value_if_na)", description: "Returns a fallback value if an expression evaluates to #N/A." },
    FunctionEntry { name: "ISBLANK", category: "Logical", syntax: "ISBLANK(value)", description: "Returns TRUE if the referenced cell is empty." },
    FunctionEntry { name: "ISNUMBER", category: "Logical", syntax: "ISNUMBER(value)", description: "Returns TRUE if the value is a number." },
    // Lookup & Ref (13)
    FunctionEntry { name: "XLOOKUP", category: "Lookup & Ref", syntax: "XLOOKUP(lookup, lookup_array, return_array, [if_not_found])", description: "Searches a range or array and returns the corresponding item." },
    FunctionEntry { name: "XMATCH", category: "Lookup & Ref", syntax: "XMATCH(lookup_value, lookup_array, [match_mode])", description: "Returns the relative position of an item in an array." },
    FunctionEntry { name: "VLOOKUP", category: "Lookup & Ref", syntax: "VLOOKUP(lookup, table_array, col_index, [range_lookup])", description: "Looks up a value in the first column of a table and returns a row match." },
    FunctionEntry { name: "HLOOKUP", category: "Lookup & Ref", syntax: "HLOOKUP(lookup, table_array, row_index, [range_lookup])", description: "Looks up a value in the top row of a table and returns a column match." },
    FunctionEntry { name: "INDEX", category: "Lookup & Ref", syntax: "INDEX(array, row_num, [column_num])", description: "Returns the value at a given row and column position in a range." },
    FunctionEntry { name: "MATCH", category: "Lookup & Ref", syntax: "MATCH(lookup_value, lookup_array, [match_type])", description: "Searches for an item in a range and returns its relative position." },
    FunctionEntry { name: "CHOOSE", category: "Lookup & Ref", syntax: "CHOOSE(index_num, value1, [value2], ...)", description: "Chooses a value from a list based on an index number." },
    FunctionEntry { name: "FILTER", category: "Lookup & Ref", syntax: "FILTER(array, include, [if_empty])", description: "Filters a range of data based on defined criteria." },
    FunctionEntry { name: "SORT", category: "Lookup & Ref", syntax: "SORT(array, [sort_index], [sort_order])", description: "Sorts the contents of a range or array." },
    FunctionEntry { name: "UNIQUE", category: "Lookup & Ref", syntax: "UNIQUE(array)", description: "Returns the distinct unique values from a range or array." },
    FunctionEntry { name: "SEQUENCE", category: "Lookup & Ref", syntax: "SEQUENCE(rows, [columns], [start], [step])", description: "Generates a list of sequential numbers in an array." },
    FunctionEntry { name: "ROW", category: "Lookup & Ref", syntax: "ROW([reference])", description: "Returns the row number of a reference." },
    FunctionEntry { name: "COLUMN", category: "Lookup & Ref", syntax: "COLUMN([reference])", description: "Returns the column number of a reference." },
    // Financial (8)
    FunctionEntry { name: "PMT", category: "Financial", syntax: "PMT(rate, nper, pv, [fv], [type])", description: "Calculates the constant periodic loan or EMI payment." },
    FunctionEntry { name: "FV", category: "Financial", syntax: "FV(rate, nper, pmt, [pv], [type])", description: "Returns the future value of an investment." },
    FunctionEntry { name: "PV", category: "Financial", syntax: "PV(rate, nper, pmt, [fv], [type])", description: "Returns the present value of a loan or investment." },
    FunctionEntry { name: "RATE", category: "Financial", syntax: "RATE(nper, pmt, pv, [fv], [type])", description: "Returns the interest rate per period of an annuity." },
    FunctionEntry { name: "NPER", category: "Financial", syntax: "NPER(rate, pmt, pv, [fv], [type])", description: "Returns the number of payment periods for an investment." },
    FunctionEntry { name: "NPV", category: "Financial", syntax: "NPV(rate, value1, [value2], ...)", description: "Calculates net present value from a discount rate and cash flows." },
    FunctionEntry { name: "IRR", category: "Financial", syntax: "IRR(values, [guess])", description: "Returns the internal rate of return for a series of cash flows." },
    FunctionEntry { name: "SLN", category: "Financial", syntax: "SLN(cost, salvage, life)", description: "Returns straight-line depreciation of an asset for one period." },
    // Text (10)
    FunctionEntry { name: "CONCAT", category: "Text", syntax: "CONCAT(text1, [text2], ...)", description: "Combines text from multiple ranges or strings." },
    FunctionEntry { name: "TEXTJOIN", category: "Text", syntax: "TEXTJOIN(delimiter, ignore_empty, text1, ...)", description: "Joins text strings separated by a delimiter." },
    FunctionEntry { name: "LEFT", category: "Text", syntax: "LEFT(text, [num_chars])", description: "Returns the leftmost characters from a text string." },
    FunctionEntry { name: "RIGHT", category: "Text", syntax: "RIGHT(text, [num_chars])", description: "Returns the rightmost characters from a text string." },
    FunctionEntry { name: "MID", category: "Text", syntax: "MID(text, start_num, num_chars)", description: "Returns a substring from the middle of a text string." },
    FunctionEntry { name: "LEN", category: "Text", syntax: "LEN(text)", description: "Returns the number of characters in a text string." },
    FunctionEntry { name: "TRIM", category: "Text", syntax: "TRIM(text)", description: "Removes extra leading, trailing, and repeated spaces." },
    FunctionEntry { name: "UPPER", category: "Text", syntax: "UPPER(text)", description: "Converts text to all uppercase letters." },
    FunctionEntry { name: "LOWER", category: "Text", syntax: "LOWER(text)", description: "Converts text to all lowercase letters." },
    FunctionEntry { name: "SUBSTITUTE", category: "Text", syntax: "SUBSTITUTE(text, old_text, new_text, [instance])", description: "Replaces occurrences of old text with new text in a string." },
    // Date & Time (7)
    FunctionEntry { name: "DATE", category: "Date & Time", syntax: "DATE(year, month, day)", description: "Returns the serial number that represents a particular date." },
    FunctionEntry { name: "TODAY", category: "Date & Time", syntax: "TODAY()", description: "Returns the current date serial number." },
    FunctionEntry { name: "NOW", category: "Date & Time", syntax: "NOW()", description: "Returns the current date and time serial number." },
    FunctionEntry { name: "YEAR", category: "Date & Time", syntax: "YEAR(serial_number)", description: "Extracts the year from a date serial number." },
    FunctionEntry { name: "MONTH", category: "Date & Time", syntax: "MONTH(serial_number)", description: "Extracts the month (1-12) from a date serial number." },
    FunctionEntry { name: "EOMONTH", category: "Date & Time", syntax: "EOMONTH(start_date, months)", description: "Returns the last day of the month before or after a number of months." },
    FunctionEntry { name: "DATEDIF", category: "Date & Time", syntax: "DATEDIF(start_date, end_date, unit)", description: "Calculates the days, months, or years between two dates." },
    // GST & India (5)
    FunctionEntry { name: "GST", category: "GST & India", syntax: "GST(amount, rate_percent)", description: "Calculates total GST tax amount for an Indian tax slab." },
    FunctionEntry { name: "CGST", category: "GST & India", syntax: "CGST(amount, rate_percent)", description: "Calculates Central GST (half of the applicable GST rate)." },
    FunctionEntry { name: "SGST", category: "GST & India", syntax: "SGST(amount, rate_percent)", description: "Calculates State GST (half of the applicable GST rate)." },
    FunctionEntry { name: "IGST", category: "GST & India", syntax: "IGST(amount, rate_percent)", description: "Calculates Integrated GST for interstate supply." },
    FunctionEntry { name: "RUPEES", category: "GST & India", syntax: "RUPEES(amount)", description: "Converts a rupee amount into Indian English words (Lakh/Crore)." },
];

#[derive(Clone, Debug)]
pub struct FunctionWizardState {
    pub open: bool,
    pub search: String,
    pub category: &'static str,
    pub selected: usize,
    pub focus_search: bool,
}

impl Default for FunctionWizardState {
    fn default() -> Self {
        Self {
            open: false,
            search: String::new(),
            category: "All",
            selected: 0,
            focus_search: false,
        }
    }
}

fn filter_functions(search: &str, category: &str) -> Vec<&'static FunctionEntry> {
    let q = search.trim().to_ascii_lowercase();
    FUNCTION_CATALOG
        .iter()
        .filter(|e| {
            let cat_ok = category == "All" || e.category == category;
            if !cat_ok {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            e.name.to_ascii_lowercase().contains(&q)
                || e.description.to_ascii_lowercase().contains(&q)
                || e.category.to_ascii_lowercase().contains(&q)
        })
        .collect()
}

/// Render the searchable **Insert Function Wizard (`Shift+F3`)** modal dialog.
/// Returns `Some(function_name)` when the user chooses **Insert** (or double-clicks a row).
pub fn show_function_wizard_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut FunctionWizardState,
) -> Option<&'static str> {
    let mut insert: Option<&'static str> = None;
    let mut cancel = false;
    let mut open = st.open;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }

    let matches = filter_functions(&st.search, st.category);
    if !matches.is_empty() && st.selected >= matches.len() {
        st.selected = matches.len() - 1;
    }
    let enter_pressed = ctx.input(|i| i.key_pressed(egui::Key::Enter)) && open;

    egui::Window::new("Insert Function")
        .id(egui::Id::unique("bo-calc-function-wizard"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(470.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            ui.set_width(442.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Search:").color(pal.ink_muted));
                let sr = ui.add(
                    egui::TextEdit::singleline(&mut st.search)
                        .id(egui::Id::unique("bo-calc-fn-search"))
                        .desired_width(210.0)
                        .hint_text("Type a function name or keyword…"),
                );
                if st.focus_search {
                    sr.request_focus();
                    st.focus_search = false;
                }
                if sr.changed() {
                    st.selected = 0;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {}",
                            matches.len(),
                            if matches.len() == 1 { "function" } else { "functions" }
                        ))
                        .size(10.5)
                        .color(pal.ink_muted),
                    );
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for &cat in FUNCTION_CATEGORIES {
                    let active = st.category == cat;
                    if ui.selectable_label(active, egui::RichText::new(cat).size(10.6)).clicked() {
                        st.category = cat;
                        st.selected = 0;
                    }
                }
            });
            ui.add_space(6.0);

            egui::Frame::NONE
                .fill(pal.card_alt)
                .stroke(Stroke::new(0.8, pal.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::same(4))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("bo-calc-fn-list")
                        .max_height(210.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if matches.is_empty() {
                                ui.add_space(16.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        egui::RichText::new("No matching functions found.")
                                            .size(11.2)
                                            .color(pal.ink_muted),
                                    );
                                });
                            } else {
                                let accent = accent_green(pal);
                                for (idx, entry) in matches.iter().enumerate() {
                                    let is_sel = idx == st.selected;
                                    let (row_r, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 24.0),
                                        egui::Sense::click(),
                                    );
                                    if is_sel {
                                        ui.painter().rect_filled(
                                            row_r,
                                            CornerRadius::same(4),
                                            if pal.is_dark {
                                                Color32::from_rgba_unmultiplied(52, 211, 153, 38)
                                            } else {
                                                Color32::from_rgba_unmultiplied(16, 124, 65, 24)
                                            },
                                        );
                                    } else if resp.hovered() {
                                        ui.painter().rect_filled(row_r, CornerRadius::same(4), pal.card_hover);
                                    }
                                    ui.painter().text(
                                        egui::Pos2::new(row_r.min.x + 8.0, row_r.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        entry.name,
                                        egui::FontId::new(11.6, egui::FontFamily::Proportional),
                                        if is_sel { accent } else { pal.ink },
                                    );
                                    ui.painter().text(
                                        egui::Pos2::new(row_r.max.x - 8.0, row_r.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        entry.category,
                                        egui::FontId::proportional(9.8),
                                        pal.ink_muted,
                                    );
                                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if resp.clicked() {
                                        st.selected = idx;
                                    }
                                    if resp.double_clicked() {
                                        st.selected = idx;
                                        insert = Some(entry.name);
                                    }
                                }
                            }
                        });
                });

            ui.add_space(6.0);
            if let Some(entry) = matches.get(st.selected) {
                egui::Frame::NONE
                    .fill(pal.card_alt)
                    .stroke(Stroke::new(0.8, pal.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            egui::RichText::new(entry.syntax)
                                .monospace()
                                .size(11.2)
                                .color(accent_green(pal))
                                .strong(),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(entry.description)
                                .size(10.8)
                                .color(pal.ink_muted),
                        );
                    });
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!matches.is_empty(), |ui| {
                    if primary_btn(ui, pal, "Insert") || enter_pressed {
                        if let Some(entry) = matches.get(st.selected) {
                            insert = Some(entry.name);
                        }
                    }
                });
                if ui
                    .button("Cancel")
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    cancel = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new("Double-click or press Enter to insert")
                            .size(9.8)
                            .color(pal.ink_muted),
                    );
                });
            });
        });

    st.open = open && !cancel && insert.is_none();
    insert
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_sample_and_paste_summary_work() {
        assert_eq!(format_sample_with_opts(CellFormat::InrCurrency, 2, true).0, "₹1,23,456.79");
        assert_eq!(format_sample_with_opts(CellFormat::Percent, 1, true).0, "18.2%");

        let mut ps = PasteSpecialState::default();
        ps.mode = PasteSpecialMode::Values;
        ps.op = PasteSpecialOp::Multiply;
        ps.skip_blanks = true;
        ps.transpose = true;
        assert_eq!(
            paste_special_summary(&ps),
            "Paste: Values  ·  Op: Multiply  ·  Skip blanks  ·  Transpose"
        );
    }

    #[test]
    fn range_and_cell_list_parsers_handle_sheet_prefix() {
        assert_eq!(parse_range_ref("Sheet1!c3:a1"), Some(((0, 0), (2, 2))));
        assert_eq!(parse_range_ref("B2"), Some(((1, 1), (1, 1))));
        assert_eq!(parse_cell_list("A1, B2; C3"), vec![(0, 0), (1, 1), (2, 2)]);
        assert_eq!(parse_range_ref("  "), None);
    }

    #[test]
    fn text_to_columns_fixed_widths_dedup_sorted() {
        let mut st = TextToColumnsState::default();
        st.delimited = false;
        st.fixed_widths_text = "10, 5, 10, 0, 2".into();
        assert_eq!(st.fixed_widths(), Some(vec![2, 5, 10]));
    }

    #[test]
    fn function_catalog_has_72_plus_and_filters() {
        assert!(FUNCTION_CATALOG.len() >= 72);
        let gst = filter_functions("gst", "GST & India");
        assert!(gst.iter().any(|e| e.name == "GST"));
        assert!(gst.iter().any(|e| e.name == "CGST"));
        let xlk = filter_functions("xlookup", "All");
        assert_eq!(xlk.len(), 1);
        assert_eq!(xlk[0].name, "XLOOKUP");
    }
}
