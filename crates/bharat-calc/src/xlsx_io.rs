//! Pure-Rust, **multi-sheet `.xlsx` reader & writer** powered by `craft-xlsx`.
//!
//! Preserves all worksheet tabs, exact sheet names, raw Excel formulas (`<f>`),
//! numeric values, shared strings, **cell styles** (`xl/styles.xml`: bold, italic,
//! underline, strike, text/fill color, borders, alignment, wrap text, number formats),
//! **column widths**, **row heights**, and **merged cells** (`<mergeCells>`) on
//! **Windows, macOS, and Linux** — with zero external LibreOffice dependency.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use craft_xlsx::craft_drawingml::chart::{Chart, ChartType, Series};
use craft_xlsx::{
    Alignment, Border, BorderEdge, BorderStyle, Cell, CellFormula, CellRef, CellValue, CfRule,
    Cfvo, Color, ColorScale, ColorSource, ConditionalFormatting, DataBar, DataValidation,
    DataValidations, DefinedName, Document, Dxf, Fill, Font, FormulaKind, HAlign, HeaderFooter,
    IconSet, Marker, PageMargins, PageSetup, Pane, Pattern, PatternFill, Placement, PrintOptions,
    Range, Row, SheetEntry, SheetKind, SheetPart, SheetView, StringItem, Styles, Underline,
    Visibility, Worksheet, XlsxKind, Xf,
};
use craft_xml::El;
use serde::{Deserialize, Serialize};

use crate::data_tools::{ScenarioDef, SlicerDef, SparklineDef};
use crate::formula::eval_workbook_cell;
use crate::sheet::{
    CalcChartDef, CalcChartType, CalcHAlign, CalcTable, CellFormat, CellStyle, CondRule,
    CondRuleKind, DataValidationRule, PageOrientation, PaperSize, Sheet, SheetPageSetup,
    ValidationKind, Workbook, col_label,
};
use crate::vba::VbaModule;

const BHARAT_META_PART: &str = "xl/bharatMeta.json";
const BHARAT_META_CONTENT_TYPE: &str = "application/json";
/// Safety cap when reading `xl/bharatMeta.json` from untrusted `.xlsx`/`.xlsm` packages.
const BHARAT_META_MAX_BYTES: usize = 4 * 1024 * 1024;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct BharatMeta {
    version: u32,
    active_sheet: usize,
    vba_modules: Vec<VbaModule>,
    sheets: Vec<SheetMeta>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SheetMeta {
    name: String,
    notes: Vec<((usize, usize), String)>,
    sparklines: Vec<SparklineDef>,
    slicers: Vec<SlicerDef>,
    tables: Vec<CalcTable>,
    col_filters: Vec<(usize, Vec<String>)>,
    row_groups: Vec<(usize, usize, bool)>,
    col_groups: Vec<(usize, usize, bool)>,
    hidden_rows: Vec<usize>,
    hidden_cols: Vec<usize>,
    scenarios: Vec<ScenarioDef>,
    charts: Vec<CalcChartDef>,
    frozen_rows: usize,
    frozen_cols: usize,
    page_setup: Option<SheetPageSetup>,
}

fn build_bharat_meta(workbook: &Workbook) -> BharatMeta {
    let sheets = workbook
        .sheets
        .iter()
        .map(|s| SheetMeta {
            name: s.name.clone(),
            notes: s.notes.iter().map(|(&k, v)| (k, v.clone())).collect(),
            sparklines: s.sparklines.clone(),
            slicers: s.slicers.clone(),
            tables: s.tables.clone(),
            col_filters: s
                .col_filters
                .iter()
                .map(|(&c, vals)| (c, vals.iter().cloned().collect()))
                .collect(),
            row_groups: s.row_groups.clone(),
            col_groups: s.col_groups.clone(),
            hidden_rows: s.hidden_rows.iter().copied().collect(),
            hidden_cols: s.hidden_cols.iter().copied().collect(),
            scenarios: s.scenarios.clone(),
            charts: s.charts.clone(),
            frozen_rows: s.frozen_rows,
            frozen_cols: s.frozen_cols,
            page_setup: Some(s.page_setup.clone()),
        })
        .collect();
    BharatMeta {
        version: 1,
        active_sheet: workbook.active_sheet,
        vba_modules: workbook.vba_modules.clone(),
        sheets,
    }
}

fn apply_sheet_meta(sheet: &mut Sheet, sm: SheetMeta) {
    sheet.notes = sm.notes.into_iter().collect();
    sheet.sparklines = sm.sparklines;
    sheet.slicers = sm.slicers;
    sheet.tables = sm.tables;
    sheet.col_filters = sm
        .col_filters
        .into_iter()
        .map(|(c, vals)| (c, vals.into_iter().collect::<BTreeSet<String>>()))
        .collect();
    sheet.row_groups = sm.row_groups;
    sheet.col_groups = sm.col_groups;
    sheet.hidden_rows = sm.hidden_rows.into_iter().collect();
    sheet.hidden_cols = sm.hidden_cols.into_iter().collect();
    sheet.scenarios = sm.scenarios;
    sheet.charts = sm.charts;
    sheet.frozen_rows = sm.frozen_rows;
    sheet.frozen_cols = sm.frozen_cols;
    if let Some(ps) = sm.page_setup {
        sheet.page_setup = ps;
    }
}

fn apply_bharat_meta(
    sheets: &mut [Sheet],
    active_sheet: &mut usize,
    vba_modules: &mut Vec<VbaModule>,
    bytes: &[u8],
) {
    if bytes.len() > BHARAT_META_MAX_BYTES {
        return;
    }
    let Ok(meta) = serde_json::from_slice::<BharatMeta>(bytes) else {
        return;
    };
    if !sheets.is_empty() {
        *active_sheet = meta.active_sheet.min(sheets.len() - 1);
    }
    if !meta.vba_modules.is_empty() {
        *vba_modules = meta.vba_modules;
    }

    // Match metadata sheets by exact name first, then fall back to index for unmatched entries
    // so files edited or renamed externally still merge safely.
    let mut sheet_matched = vec![false; sheets.len()];
    let mut meta_target: Vec<Option<usize>> = vec![None; meta.sheets.len()];
    for (mi, sm) in meta.sheets.iter().enumerate() {
        if let Some(si) = sheets
            .iter()
            .position(|s| s.name == sm.name)
            .filter(|&si| !sheet_matched[si])
        {
            sheet_matched[si] = true;
            meta_target[mi] = Some(si);
        }
    }
    for (mi, slot) in meta_target.iter_mut().enumerate() {
        if slot.is_none() && mi < sheets.len() && !sheet_matched[mi] {
            sheet_matched[mi] = true;
            *slot = Some(mi);
        }
    }
    for (sm, target) in meta.sheets.into_iter().zip(meta_target) {
        if let Some(si) = target {
            apply_sheet_meta(&mut sheets[si], sm);
        }
    }
}

const FMT_INR_ID: u32 = 164;
const FMT_INR_CODE: &str = "[$₹-4009]#,##,##0.00";
const FMT_USD_ID: u32 = 165;
const FMT_USD_CODE: &str = "$#,##0.00";

fn argb_from_rgb(rgb: [u8; 3]) -> Color {
    let val = 0xFF00_0000u32 | ((rgb[0] as u32) << 16) | ((rgb[1] as u32) << 8) | (rgb[2] as u32);
    Color {
        source: ColorSource::Rgb(val),
        tint: 0.0,
    }
}

fn rgb_from_color(color: &Color) -> Option<[u8; 3]> {
    match color.source {
        ColorSource::Rgb(argb) => Some([
            ((argb >> 16) & 0xFF) as u8,
            ((argb >> 8) & 0xFF) as u8,
            (argb & 0xFF) as u8,
        ]),
        _ => None,
    }
}

fn num_fmt_id_for(fmt: CellFormat) -> u32 {
    match fmt {
        CellFormat::General => 0,
        CellFormat::Number => 2, // 0.00
        CellFormat::InrCurrency => FMT_INR_ID,
        CellFormat::UsdCurrency => FMT_USD_ID,
        CellFormat::Percent => 10, // 0.00%
        CellFormat::Scientific => 11, // 0.00E+00
        CellFormat::Text => 49, // @
    }
}

fn format_from_num_fmt(styles: &Styles, xf_idx: u32) -> CellFormat {
    let Some(xf) = styles.cell_xfs.get(xf_idx as usize) else {
        return CellFormat::General;
    };
    let id = xf.num_fmt_id;
    let code = styles.number_format(id).unwrap_or("");
    if id == FMT_INR_ID || code.contains('₹') {
        CellFormat::InrCurrency
    } else if id == FMT_USD_ID || code.contains('$') {
        CellFormat::UsdCurrency
    } else if id == 9 || id == 10 || code.contains('%') {
        CellFormat::Percent
    } else if id == 11 || code.contains("E+") {
        CellFormat::Scientific
    } else if id == 49 || code == "@" {
        CellFormat::Text
    } else if id == 2 || id == 4 {
        CellFormat::Number
    } else {
        CellFormat::General
    }
}

fn style_from_xf(styles: &Styles, xf_idx: u32) -> CellStyle {
    let Some(xf) = styles.cell_xfs.get(xf_idx as usize) else {
        return CellStyle::default();
    };
    let font = styles.fonts.get(xf.font_id as usize);
    let fill = styles.fills.get(xf.fill_id as usize);
    let border = styles.borders.get(xf.border_id as usize);

    let fill_rgb = match fill {
        Some(Fill::Pattern(pf)) if pf.pattern == Some(Pattern::Solid) => {
            pf.fg.as_ref().and_then(rgb_from_color)
        }
        _ => None,
    };
    let has_border = border.is_some_and(|b| {
        b.top.is_some_and(|e| e.style != BorderStyle::None)
            || b.bottom.is_some_and(|e| e.style != BorderStyle::None)
            || b.left.is_some_and(|e| e.style != BorderStyle::None)
            || b.right.is_some_and(|e| e.style != BorderStyle::None)
    });
    let align = match xf.alignment.as_ref().and_then(|a| a.horizontal) {
        Some(HAlign::Left) => CalcHAlign::Left,
        Some(HAlign::Center | HAlign::CenterAcross) => CalcHAlign::Center,
        Some(HAlign::Right) => CalcHAlign::Right,
        _ => CalcHAlign::Auto,
    };
    CellStyle {
        bold: font.and_then(|f| f.bold).unwrap_or(false),
        italic: font.and_then(|f| f.italic).unwrap_or(false),
        underline: font.and_then(|f| f.underline).is_some_and(|u| u != Underline::None),
        strike: font.and_then(|f| f.strike).unwrap_or(false),
        wrap: xf.alignment.as_ref().is_some_and(|a| a.wrap_text),
        border: has_border,
        fill_rgb,
        text_rgb: font.and_then(|f| f.color.as_ref()).and_then(rgb_from_color),
        align,
    }
}

/// Read a multi-sheet `.xlsx` / `.xlsm` workbook directly into `bharat-calc::Workbook`.
pub fn read_xlsx(path: &Path) -> Result<Workbook, String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let mut wb = read_xlsx_bytes(&bytes)?;
    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
        wb.title = stem.to_string();
    }
    Ok(wb)
}

/// Read a multi-sheet `.xlsx` workbook from in-memory bytes.
#[allow(clippy::cognitive_complexity)]
pub fn read_xlsx_bytes(bytes: &[u8]) -> Result<Workbook, String> {
    let doc = Document::read(bytes, &craft_xlsx::Limits::default())
        .map_err(|e| format!("Invalid .xlsx file: {e}"))?;
    let date_1904 = doc.workbook.date_1904;
    let mut sheets = Vec::new();

    for (entry, maybe_ws) in doc.workbook.sheets.iter().zip(doc.worksheets.iter()) {
        let Some(ws) = maybe_ws else { continue };
        let mut sheet = Sheet::new(&entry.name);
        sheet.frozen_rows = 0;

        for col in &ws.part.columns {
            if let Some(w) = col.width {
                let px = (w as f32 * 7.5).clamp(40.0, 480.0);
                for c in col.first..=col.last.min(col.first.saturating_add(64)) {
                    sheet.col_widths.insert(c as usize, px);
                }
            }
        }
        for m in &ws.part.merges {
            sheet.merges.push((
                (m.first.row as usize, m.first.col as usize),
                (m.last.row as usize, m.last.col as usize),
            ));
        }

        // Read frozen panes from `<sheetViews><sheetView><pane .../>`.
        if let Some(view) = ws.part.features.views.first()
            && let Some(pane) = &view.pane
            && pane.state.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("frozen"))
        {
            sheet.frozen_rows = pane.y_split.unwrap_or(0.0).round().max(0.0) as usize;
            sheet.frozen_cols = pane.x_split.unwrap_or(0.0).round().max(0.0) as usize;
        }

        // Read `<autoFilter ref="..."/>`.
        if let Some(af) = ws.part.root.child("autoFilter")
            && let Some(r_str) = af.attr("ref")
            && let Some(rng) = Range::parse(r_str)
        {
            sheet.auto_filter = Some((
                (rng.first.row as usize, rng.first.col as usize),
                (rng.last.row as usize, rng.last.col as usize),
            ));
        }

        // Read `<conditionalFormatting>` rules.
        for cf in &ws.part.features.conditional_formats {
            let Some(rng) = cf.sqref.first() else { continue };
            let range = (
                (rng.first.row as usize, rng.first.col as usize),
                (rng.last.row as usize, rng.last.col as usize),
            );
            for rule in &cf.rules {
                let dxf = rule
                    .dxf_id
                    .and_then(|id| doc.styles.as_ref().and_then(|st| st.dxfs.get(id as usize)));
                let fill_rgb = dxf.and_then(|d| match d.fill.as_ref() {
                    Some(Fill::Pattern(pf)) => pf.bg.as_ref().or(pf.fg.as_ref()).and_then(rgb_from_color),
                    _ => None,
                });
                let text_rgb = dxf
                    .and_then(|d| d.font.as_ref())
                    .and_then(|f| f.color.as_ref())
                    .and_then(rgb_from_color);

                let kind = match rule.kind.as_deref() {
                    Some("dataBar") => {
                        let rgb = rule
                            .data_bar
                            .as_ref()
                            .and_then(|db| db.color.as_ref())
                            .and_then(rgb_from_color)
                            .unwrap_or([0x25, 0x63, 0xEB]);
                        Some(CondRuleKind::DataBar(rgb))
                    }
                    Some("colorScale") => Some(CondRuleKind::ColorScale3),
                    Some("iconSet") => Some(CondRuleKind::IconSet3),
                    Some("duplicateValues") => Some(CondRuleKind::DuplicateValues),
                    Some("containsText") => rule
                        .text
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .map(|t| CondRuleKind::TextContains(t.to_string())),
                    Some("cellIs") => match rule.operator.as_deref() {
                        Some("greaterThan") => rule
                            .formulas
                            .first()
                            .and_then(|s| s.trim().parse::<f64>().ok())
                            .map(CondRuleKind::GreaterThan),
                        Some("lessThan") => rule
                            .formulas
                            .first()
                            .and_then(|s| s.trim().parse::<f64>().ok())
                            .map(CondRuleKind::LessThan),
                        Some("between") if rule.formulas.len() >= 2 => {
                            if let (Ok(a), Ok(b)) = (
                                rule.formulas[0].trim().parse::<f64>(),
                                rule.formulas[1].trim().parse::<f64>(),
                            ) {
                                Some(CondRuleKind::Between(a, b))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(k) = kind {
                    sheet.cond_rules.push(CondRule {
                        range,
                        kind: k,
                        fill_rgb,
                        text_rgb,
                    });
                }
            }
        }

        // Read `<dataValidations>` rules.
        if let Some(dvs) = &ws.part.features.validations {
            for dv in &dvs.items {
                let Some(rng) = dv.sqref.first() else { continue };
                let range = (
                    (rng.first.row as usize, rng.first.col as usize),
                    (rng.last.row as usize, rng.last.col as usize),
                );
                let kind = match dv.kind.as_deref() {
                    Some("list") => dv.formula1.as_deref().map(|f1| {
                        let cleaned = f1.trim().trim_matches('"');
                        let items: Vec<String> = cleaned
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        ValidationKind::List(items)
                    }),
                    Some("whole") => {
                        let a = dv.formula1.as_deref().and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(0);
                        let b = dv.formula2.as_deref().and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(100);
                        Some(ValidationKind::WholeBetween(a, b))
                    }
                    Some("decimal") => {
                        let a = dv.formula1.as_deref().and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(0.0);
                        let b = dv.formula2.as_deref().and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(100.0);
                        Some(ValidationKind::DecimalBetween(a, b))
                    }
                    Some("textLength") => {
                        let max = dv.formula1.as_deref().and_then(|s| s.trim().parse::<usize>().ok()).unwrap_or(255);
                        Some(ValidationKind::TextMaxLen(max))
                    }
                    _ => None,
                };
                if let Some(k) = kind {
                    sheet.validations.push(DataValidationRule {
                        range,
                        kind: k,
                        allow_blank: dv.allow_blank.unwrap_or(true),
                        prompt: dv.prompt.clone(),
                        error_msg: dv.error.clone(),
                        input_title: dv.prompt_title.clone(),
                        input_msg: dv.prompt.clone(),
                        error_title: dv.error_title.clone(),
                    });
                }
            }
        }

        // Read `<pageSetup>`, `<pageMargins>`, `<printOptions>`, `<headerFooter>`.
        let pr = &ws.part.features.print;
        if let Some(ps) = &pr.setup {
            if let Some(code) = ps.paper_size {
                sheet.page_setup.paper = PaperSize::from_ooxml(code);
            }
            if let Some(orient) = &ps.orientation {
                sheet.page_setup.orientation = if orient.eq_ignore_ascii_case("landscape") {
                    PageOrientation::Landscape
                } else {
                    PageOrientation::Portrait
                };
            }
            if ps.fit_to_width.is_some() || ps.fit_to_height.is_some() {
                sheet.page_setup.fit_to_page = ps.fit_to_width.unwrap_or(0) > 0;
            }
        }
        if let Some(m) = &pr.margins {
            if let Some(v) = m.top { sheet.page_setup.margin_top = v as f32; }
            if let Some(v) = m.bottom { sheet.page_setup.margin_bottom = v as f32; }
            if let Some(v) = m.left { sheet.page_setup.margin_left = v as f32; }
            if let Some(v) = m.right { sheet.page_setup.margin_right = v as f32; }
        }
        if let Some(po) = &pr.options {
            sheet.page_setup.center_horiz = po.horizontal_centered.unwrap_or(false);
            sheet.page_setup.center_vert = po.vertical_centered.unwrap_or(false);
            sheet.page_setup.print_gridlines = po.grid_lines.unwrap_or(true);
            sheet.page_setup.print_headings = po.headings.unwrap_or(false);
        }
        if let Some(hf) = &pr.header_footer {
            if let Some(h) = &hf.odd_header { sheet.page_setup.header_text = h.clone(); }
            if let Some(f) = &hf.odd_footer { sheet.page_setup.footer_text = f.clone(); }
        }

        for row in &ws.rows {
            if let Some(ht) = row.height {
                sheet.row_heights.insert(row.index as usize, (ht as f32 * 1.4).clamp(18.0, 200.0));
            }
            for cell in &row.cells {
                let r = cell.at.row as usize;
                let c = cell.at.col as usize;
                if cell.style > 0
                    && let Some(styles) = &doc.styles
                {
                    let fmt = format_from_num_fmt(styles, cell.style);
                    if fmt != CellFormat::General {
                        sheet.set_format(r, c, fmt);
                    }
                    let st = style_from_xf(styles, cell.style);
                    if !st.is_default() {
                        sheet.set_style(r, c, st);
                    }
                }
                if let Some(formula) = &cell.formula
                    && !formula.text.trim().is_empty()
                {
                    let f = formula.text.trim();
                    let with_eq = if f.starts_with('=') { f.to_string() } else { format!("={f}") };
                    sheet.set_raw(r, c, with_eq);
                    continue;
                }
                let resolved = cell.value.resolve(&doc.shared_strings, date_1904);
                let text = match resolved {
                    craft_xlsx::Value::Empty => String::new(),
                    craft_xlsx::Value::Number(n) => {
                        if n.fract().abs() < 1e-9 && n.abs() < 1e12 {
                            format!("{n:.0}")
                        } else {
                            format!("{n}")
                        }
                    }
                    craft_xlsx::Value::Text(t) => t.to_string(),
                    craft_xlsx::Value::Bool(b) => if b { "TRUE".into() } else { "FALSE".into() },
                    craft_xlsx::Value::Error(e) => e.as_str().to_string(),
                };
                if !text.is_empty() {
                    sheet.set_raw(r, c, text);
                }
            }
        }
        sheets.push(sheet);
    }

    if sheets.is_empty() {
        sheets.push(Sheet::new("Sheet1"));
    }
    // Tier 1: preserve `xl/vbaProject.bin` from `.xlsm` and extract readable modules without running them.
    let vba_project_bin = doc
        .parts
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case("xl/vbaProject.bin"))
        .map(|p| p.bytes.clone());
    let mut active_sheet = 0usize;
    let mut vba_modules = vba_project_bin
        .as_deref()
        .map(crate::vba::extract_vba_modules)
        .unwrap_or_default();

    // Restore lossless Bharat Calc metadata when present (bounded to 4 MiB).
    if let Some(meta_part) = doc
        .parts
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(BHARAT_META_PART))
    {
        apply_bharat_meta(&mut sheets, &mut active_sheet, &mut vba_modules, &meta_part.bytes);
    }

    Ok(Workbook {
        title: "Workbook.xlsx".into(),
        sheets,
        active_sheet,
        vba_project_bin,
        vba_modules,
    })
}

/// Write an entire multi-sheet `bharat-calc::Workbook` to `.xlsx`, preserving
/// sheet tabs, raw formulas, styles, number formats, widths, heights, and merges.
pub fn write_xlsx(workbook: &Workbook, path: &Path) -> Result<(), String> {
    let bytes = write_xlsx_bytes(workbook)?;
    fs::write(path, bytes).map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

/// Serialize a multi-sheet `Workbook` into `.xlsx` bytes.
pub fn write_xlsx_bytes(workbook: &Workbook) -> Result<Vec<u8>, String> {
    let mut doc = Document::default();
    doc.kind = XlsxKind::from_path("workbook.xlsx");
    doc.workbook_part = "xl/workbook.xml".into();

    // Build real `xl/styles.xml` tables (Excel requires index 0 defaults + 2 default fills).
    let mut styles = Styles::default();
    let mut dxfs: Vec<Dxf> = Vec::new();
    styles.num_fmts.push((FMT_INR_ID, FMT_INR_CODE.into()));
    styles.num_fmts.push((FMT_USD_ID, FMT_USD_CODE.into()));
    styles.fonts.push(Font::default());
    styles.fills.push(Fill::Pattern(PatternFill { pattern: Some(Pattern::None), fg: None, bg: None }));
    styles.fills.push(Fill::Pattern(PatternFill { pattern: Some(Pattern::Gray125), fg: None, bg: None }));
    styles.borders.push(Border::default());
    styles.cell_style_xfs.push(Xf::default());
    styles.cell_xfs.push(Xf::default());

    let mut xf_cache: BTreeMap<(u8, bool, bool, bool, bool, bool, bool, Option<[u8; 3]>, Option<[u8; 3]>, u8), u32> =
        BTreeMap::new();
    let mut intern_xf = |fmt: CellFormat, st: CellStyle| -> u32 {
        let fmt_key = match fmt {
            CellFormat::General => 0,
            CellFormat::Number => 1,
            CellFormat::InrCurrency => 2,
            CellFormat::UsdCurrency => 3,
            CellFormat::Percent => 4,
            CellFormat::Scientific => 5,
            CellFormat::Text => 6,
        };
        let align_key = match st.align {
            CalcHAlign::Auto => 0,
            CalcHAlign::Left => 1,
            CalcHAlign::Center => 2,
            CalcHAlign::Right => 3,
        };
        let key = (
            fmt_key,
            st.bold,
            st.italic,
            st.underline,
            st.strike,
            st.wrap,
            st.border,
            st.fill_rgb,
            st.text_rgb,
            align_key,
        );
        if fmt == CellFormat::General && st.is_default() {
            return 0;
        }
        if let Some(&idx) = xf_cache.get(&key) {
            return idx;
        }
        let font_id = if st.bold || st.italic || st.underline || st.strike || st.text_rgb.is_some() {
            let f = Font {
                bold: st.bold.then_some(true),
                italic: st.italic.then_some(true),
                strike: st.strike.then_some(true),
                underline: st.underline.then_some(Underline::Single),
                color: st.text_rgb.map(argb_from_rgb),
                ..Default::default()
            };
            let id = styles.fonts.len() as u32;
            styles.fonts.push(f);
            id
        } else {
            0
        };
        let fill_id = if let Some(rgb) = st.fill_rgb {
            let id = styles.fills.len() as u32;
            styles.fills.push(Fill::Pattern(PatternFill {
                pattern: Some(Pattern::Solid),
                fg: Some(argb_from_rgb(rgb)),
                bg: None,
            }));
            id
        } else {
            0
        };
        let border_id = if st.border {
            let thin = Some(BorderEdge {
                style: BorderStyle::Thin,
                color: None,
            });
            let id = styles.borders.len() as u32;
            styles.borders.push(Border {
                left: thin,
                right: thin,
                top: thin,
                bottom: thin,
                ..Default::default()
            });
            id
        } else {
            0
        };
        let alignment = if st.wrap || st.align != CalcHAlign::Auto {
            Some(Alignment {
                horizontal: match st.align {
                    CalcHAlign::Auto => None,
                    CalcHAlign::Left => Some(HAlign::Left),
                    CalcHAlign::Center => Some(HAlign::Center),
                    CalcHAlign::Right => Some(HAlign::Right),
                },
                wrap_text: st.wrap,
                ..Default::default()
            })
        } else {
            None
        };
        let idx = styles.cell_xfs.len() as u32;
        styles.cell_xfs.push(Xf {
            num_fmt_id: num_fmt_id_for(fmt),
            font_id,
            fill_id,
            border_id,
            xf_id: Some(0),
            alignment,
            ..Default::default()
        });
        xf_cache.insert(key, idx);
        idx
    };

    let mut shared_strings: Vec<StringItem> = Vec::new();
    let mut string_index: BTreeMap<String, u32> = BTreeMap::new();
    let intern_str = |s: &str, strings: &mut Vec<StringItem>, idx: &mut BTreeMap<String, u32>| -> u32 {
        if let Some(&i) = idx.get(s) {
            return i;
        }
        let i = strings.len() as u32;
        strings.push(StringItem::plain(s));
        idx.insert(s.to_string(), i);
        i
    };

    for (sheet_pos, sheet) in workbook.sheets.iter().enumerate() {
        let sheet_id = (sheet_pos + 1) as u32;
        let rel_id = format!("rId{sheet_id}");
        doc.workbook.sheets.push(SheetEntry {
            name: sheet.name.clone(),
            sheet_id,
            visibility: Visibility::Visible,
            rel_id,
            kind: SheetKind::Worksheet,
            part: Some(format!("xl/worksheets/sheet{sheet_id}.xml")),
        });

        let mut coords: Vec<(usize, usize)> = sheet.cells.keys().copied().collect();
        for &k in sheet.styles.keys() {
            coords.push(k);
        }
        for &k in sheet.formats.keys() {
            coords.push(k);
        }
        coords.sort_unstable();
        coords.dedup();

        let mut rows_map: BTreeMap<u32, Vec<Cell>> = BTreeMap::new();
        for (r, c) in coords {
            let raw = sheet.get_raw(r, c);
            let fmt = sheet.formats.get(&(r, c)).copied().unwrap_or(CellFormat::General);
            let st = sheet.get_style(r, c);
            let xf_idx = intern_xf(fmt, st);
            let mut cell = Cell {
                at: CellRef { row: r as u32, col: c as u32 },
                style: xf_idx,
                ..Default::default()
            };
            if let Some(formula_body) = raw.strip_prefix('=') {
                cell.formula = Some(CellFormula {
                    kind: FormulaKind::Normal,
                    text: formula_body.to_string(),
                    ..Default::default()
                });
                if let Ok(val) = eval_workbook_cell(workbook, sheet_pos, r, c) {
                    cell.value = CellValue::Number(val);
                }
            } else if !raw.is_empty() {
                if fmt != CellFormat::Text
                    && let Ok(num) = raw.trim().parse::<f64>()
                {
                    cell.value = CellValue::Number(num);
                } else if raw.eq_ignore_ascii_case("true") {
                    cell.value = CellValue::Bool(true);
                } else if raw.eq_ignore_ascii_case("false") {
                    cell.value = CellValue::Bool(false);
                } else {
                    let si = intern_str(raw, &mut shared_strings, &mut string_index);
                    cell.value = CellValue::Shared(si);
                }
            }
            rows_map.entry(r as u32).or_default().push(cell);
        }

        let rows: Vec<Row> = rows_map
            .into_iter()
            .map(|(index, cells)| Row {
                index,
                height: sheet.row_heights.get(&(index as usize)).map(|h| (*h / 1.4) as f64),
                custom_height: sheet.row_heights.contains_key(&(index as usize)),
                cells,
                ..Default::default()
            })
            .collect();

        let columns: Vec<craft_xlsx::Column> = sheet
            .col_widths
            .iter()
            .map(|(&c, &px)| craft_xlsx::Column {
                first: c as u32,
                last: c as u32,
                width: Some((px / 7.5) as f64),
                custom_width: true,
                ..Default::default()
            })
            .collect();

        let merges: Vec<Range> = sheet
            .merges
            .iter()
            .map(|&((r0, c0), (r1, c1))| Range {
                first: CellRef { row: r0 as u32, col: c0 as u32 },
                last: CellRef { row: r1 as u32, col: c1 as u32 },
            })
            .collect();

        // Build `<sheetViews>` for frozen panes.
        let mut features = craft_xlsx::Features::default();
        if sheet.frozen_rows > 0 || sheet.frozen_cols > 0 {
            let active_pane = match (sheet.frozen_rows > 0, sheet.frozen_cols > 0) {
                (true, true) => "bottomRight",
                (true, false) => "bottomLeft",
                (false, true) => "topRight",
                (false, false) => "topLeft",
            };
            let top_left_cell = format!("{}{}", col_label(sheet.frozen_cols), sheet.frozen_rows + 1);
            features.views.push(SheetView {
                pane: Some(Pane {
                    x_split: (sheet.frozen_cols > 0).then_some(sheet.frozen_cols as f64),
                    y_split: (sheet.frozen_rows > 0).then_some(sheet.frozen_rows as f64),
                    top_left_cell: Some(top_left_cell),
                    active_pane: Some(active_pane.to_string()),
                    state: Some("frozen".to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            });
        }

        // Build `<conditionalFormatting>` rules + DXF differential styles.
        for (idx, rule) in sheet.cond_rules.iter().enumerate() {
            let ((r0, c0), (r1, c1)) = rule.range;
            let rng = Range {
                first: CellRef { row: r0.min(r1) as u32, col: c0.min(c1) as u32 },
                last: CellRef { row: r0.max(r1) as u32, col: c0.max(c1) as u32 },
            };
            let push_dxf = |dxfs_ref: &mut Vec<Dxf>, fill: Option<[u8; 3]>, text: Option<[u8; 3]>| -> u32 {
                let id = dxfs_ref.len() as u32;
                dxfs_ref.push(Dxf {
                    font: text.map(|rgb| Font { color: Some(argb_from_rgb(rgb)), ..Default::default() }),
                    fill: fill.map(|rgb| {
                        let col = argb_from_rgb(rgb);
                        Fill::Pattern(PatternFill {
                            pattern: Some(Pattern::Solid),
                            fg: Some(col.clone()),
                            bg: Some(col),
                        })
                    }),
                    ..Default::default()
                });
                id
            };
            let priority = Some((idx + 1) as u32);
            let cf_rule = match &rule.kind {
                CondRuleKind::GreaterThan(v) => CfRule {
                    kind: Some("cellIs".into()),
                    operator: Some("greaterThan".into()),
                    dxf_id: Some(push_dxf(&mut dxfs, rule.fill_rgb, rule.text_rgb)),
                    priority,
                    formulas: vec![format!("{v}")],
                    ..Default::default()
                },
                CondRuleKind::LessThan(v) => CfRule {
                    kind: Some("cellIs".into()),
                    operator: Some("lessThan".into()),
                    dxf_id: Some(push_dxf(&mut dxfs, rule.fill_rgb, rule.text_rgb)),
                    priority,
                    formulas: vec![format!("{v}")],
                    ..Default::default()
                },
                CondRuleKind::Between(a, b) => CfRule {
                    kind: Some("cellIs".into()),
                    operator: Some("between".into()),
                    dxf_id: Some(push_dxf(&mut dxfs, rule.fill_rgb, rule.text_rgb)),
                    priority,
                    formulas: vec![format!("{a}"), format!("{b}")],
                    ..Default::default()
                },
                CondRuleKind::TextContains(t) => CfRule {
                    kind: Some("containsText".into()),
                    operator: Some("containsText".into()),
                    text: Some(t.clone()),
                    dxf_id: Some(push_dxf(&mut dxfs, rule.fill_rgb, rule.text_rgb)),
                    priority,
                    formulas: vec![format!("NOT(ISERROR(SEARCH(\"{}\",{}{})))", t.replace('"', "\"\""), col_label(c0.min(c1)), r0.min(r1) + 1)],
                    ..Default::default()
                },
                CondRuleKind::DuplicateValues => CfRule {
                    kind: Some("duplicateValues".into()),
                    dxf_id: Some(push_dxf(&mut dxfs, rule.fill_rgb, rule.text_rgb)),
                    priority,
                    ..Default::default()
                },
                CondRuleKind::DataBar(rgb) => CfRule {
                    kind: Some("dataBar".into()),
                    priority,
                    data_bar: Some(DataBar {
                        show_value: Some(true),
                        cfvos: vec![
                            Cfvo { kind: Some("min".into()), ..Default::default() },
                            Cfvo { kind: Some("max".into()), ..Default::default() },
                        ],
                        color: Some(argb_from_rgb(*rgb)),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                CondRuleKind::ColorScale3 => CfRule {
                    kind: Some("colorScale".into()),
                    priority,
                    color_scale: Some(ColorScale {
                        cfvos: vec![
                            Cfvo { kind: Some("min".into()), ..Default::default() },
                            Cfvo { kind: Some("percentile".into()), val: Some("50".into()), ..Default::default() },
                            Cfvo { kind: Some("max".into()), ..Default::default() },
                        ],
                        colors: vec![
                            argb_from_rgb([0xF8, 0x69, 0x6B]),
                            argb_from_rgb([0xFF, 0xEB, 0x84]),
                            argb_from_rgb([0x63, 0xBE, 0x7B]),
                        ],
                    }),
                    ..Default::default()
                },
                CondRuleKind::IconSet3 => CfRule {
                    kind: Some("iconSet".into()),
                    priority,
                    icon_set: Some(IconSet {
                        icon_set: Some("3Arrows".into()),
                        show_value: Some(true),
                        cfvos: vec![
                            Cfvo { kind: Some("percent".into()), val: Some("0".into()), ..Default::default() },
                            Cfvo { kind: Some("percent".into()), val: Some("33".into()), ..Default::default() },
                            Cfvo { kind: Some("percent".into()), val: Some("67".into()), ..Default::default() },
                        ],
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            };
            features.conditional_formats.push(ConditionalFormatting {
                sqref: vec![rng],
                rules: vec![cf_rule],
                ..Default::default()
            });
        }

        let mut root = El::new("worksheet");
        if let Some(((r0, c0), (r1, c1))) = sheet.auto_filter {
            let af_ref = format!(
                "{}{}:{}{}",
                col_label(c0.min(c1)),
                r0.min(r1) + 1,
                col_label(c0.max(c1)),
                r0.max(r1) + 1
            );
            root.push(El::new("autoFilter").with_attr("ref", af_ref));
        }

        // Build `<dataValidations>` rules.
        if !sheet.validations.is_empty() {
            let mut items = Vec::with_capacity(sheet.validations.len());
            for v in &sheet.validations {
                let ((r0, c0), (r1, c1)) = v.range;
                let rng = Range {
                    first: CellRef { row: r0.min(r1) as u32, col: c0.min(c1) as u32 },
                    last: CellRef { row: r0.max(r1) as u32, col: c0.max(c1) as u32 },
                };
                let (kind, operator, f1, f2) = match &v.kind {
                    ValidationKind::List(list) => (
                        "list",
                        None,
                        Some(format!("\"{}\"", list.join(","))),
                        None,
                    ),
                    ValidationKind::WholeBetween(lo, hi) => (
                        "whole",
                        Some("between".into()),
                        Some(lo.to_string()),
                        Some(hi.to_string()),
                    ),
                    ValidationKind::DecimalBetween(lo, hi) => (
                        "decimal",
                        Some("between".into()),
                        Some(lo.to_string()),
                        Some(hi.to_string()),
                    ),
                    ValidationKind::TextMaxLen(max) => (
                        "textLength",
                        Some("lessThanOrEqual".into()),
                        Some(max.to_string()),
                        None,
                    ),
                };
                items.push(DataValidation {
                    kind: Some(kind.into()),
                    operator,
                    allow_blank: Some(v.allow_blank),
                    show_drop_down: Some(false),
                    show_input_message: Some(
                        v.prompt.is_some() || v.input_msg.is_some() || v.input_title.is_some(),
                    ),
                    show_error_message: Some(true),
                    prompt_title: v.input_title.clone(),
                    prompt: v.input_msg.clone().or_else(|| v.prompt.clone()),
                    error_title: v.error_title.clone(),
                    error: v.error_msg.clone(),
                    sqref: vec![rng],
                    formula1: f1,
                    formula2: f2,
                    ..Default::default()
                });
            }
            features.validations = Some(DataValidations {
                items,
                ..Default::default()
            });
        }

        // Build `<pageSetup>`, `<pageMargins>`, `<printOptions>`, `<headerFooter>`.
        let ps = &sheet.page_setup;
        features.print.setup = Some(PageSetup {
            paper_size: Some(ps.paper.ooxml_code()),
            orientation: Some(match ps.orientation {
                PageOrientation::Portrait => "portrait".into(),
                PageOrientation::Landscape => "landscape".into(),
            }),
            fit_to_width: ps.fit_to_page.then_some(1),
            fit_to_height: ps.fit_to_page.then_some(1),
            ..Default::default()
        });
        features.print.margins = Some(PageMargins {
            left: Some(ps.margin_left as f64),
            right: Some(ps.margin_right as f64),
            top: Some(ps.margin_top as f64),
            bottom: Some(ps.margin_bottom as f64),
            header: Some(0.3),
            footer: Some(0.3),
            ..Default::default()
        });
        features.print.options = Some(PrintOptions {
            horizontal_centered: Some(ps.center_horiz),
            vertical_centered: Some(ps.center_vert),
            grid_lines: Some(ps.print_gridlines),
            grid_lines_set: Some(true),
            headings: Some(ps.print_headings),
            ..Default::default()
        });
        if !ps.header_text.is_empty() || !ps.footer_text.is_empty() {
            features.print.header_footer = Some(HeaderFooter {
                odd_header: (!ps.header_text.is_empty()).then(|| ps.header_text.clone()),
                odd_footer: (!ps.footer_text.is_empty()).then(|| ps.footer_text.clone()),
                ..Default::default()
            });
        }
        // Write `_xlnm.Print_Area` & `_xlnm.Print_Titles` for Excel & LibreOffice PDF export.
        let escaped_name = sheet.name.replace('\'', "''");
        if let Some(((r0, c0), (r1, c1))) = ps.print_area {
            let area = format!(
                "'{escaped_name}'!${}${}:${}${}",
                col_label(c0.min(c1)),
                r0.min(r1) + 1,
                col_label(c0.max(c1)),
                r0.max(r1) + 1
            );
            doc.workbook.defined_names.push(DefinedName {
                name: "_xlnm.Print_Area".into(),
                local_sheet_id: Some(sheet_pos as u32),
                formula: area,
                comment: String::new(),
                hidden: false,
                attrs: Vec::new(),
            });
        }
        if ps.repeat_header_row {
            doc.workbook.defined_names.push(DefinedName {
                name: "_xlnm.Print_Titles".into(),
                local_sheet_id: Some(sheet_pos as u32),
                formula: format!("'{escaped_name}'!$1:$1"),
                comment: String::new(),
                hidden: false,
                attrs: Vec::new(),
            });
        }

        doc.worksheets.push(Some(Worksheet {
            rows,
            part: SheetPart {
                part: format!("xl/worksheets/sheet{sheet_id}.xml"),
                root,
                columns,
                merges,
                features,
                ..Default::default()
            },
            ..Default::default()
        }));
    }

    doc.shared_strings = shared_strings;
    styles.dxfs = dxfs;
    doc.styles = Some(styles);

    // Tier 1: preserve original `xl/vbaProject.bin` untouched inside `.xlsm` / `.xlsx` packages.
    if let Some(vba_bytes) = &workbook.vba_project_bin {
        doc.parts.push(craft_xlsx::KeptPart {
            name: "xl/vbaProject.bin".into(),
            content_type: Some("application/vnd.ms-office.vbaProject".into()),
            bytes: vba_bytes.clone(),
        });
    }

    // Persist lossless Bharat Calc metadata part (declared as `application/json` in `[Content_Types].xml`).
    if let Ok(meta_bytes) = serde_json::to_vec(&build_bharat_meta(workbook)) {
        doc.parts.push(craft_xlsx::KeptPart {
            name: BHARAT_META_PART.into(),
            content_type: Some(BHARAT_META_CONTENT_TYPE.into()),
            bytes: meta_bytes,
        });
    }

    // Export floating multi-range charts as genuine OOXML `<c:chart>` parts via `Document::add_chart`.
    for (sheet_pos, sheet) in workbook.sheets.iter().enumerate() {
        for (ci, def) in sheet.charts.iter().enumerate() {
            let ((r0, c0), (r1, c1)) = def.range;
            let (rlo, rhi) = (r0.min(r1), r0.max(r1));
            let (clo, chi) = (c0.min(c1), c0.max(c1));
            if rhi <= rlo {
                continue;
            }
            let single_col = chi == clo;
            let categories: Vec<String> = if single_col {
                ((rlo + 1)..=rhi)
                    .map(|r| format!("{}", r - rlo))
                    .collect()
            } else {
                ((rlo + 1)..=rhi)
                    .map(|r| workbook.display_value(sheet_pos, r, clo))
                    .collect()
            };
            let series_start = if single_col { clo } else { clo + 1 };
            let mut series = Vec::new();
            for c in series_start..=chi {
                let name = {
                    let h = sheet.get_raw(rlo, c);
                    if h.is_empty() { col_label(c) } else { h.to_string() }
                };
                let values: Vec<Option<f64>> = ((rlo + 1)..=rhi)
                    .map(|r| eval_workbook_cell(workbook, sheet_pos, r, c).ok())
                    .collect();
                let mut s = Series::default();
                s.name = name;
                s.values = values;
                series.push(s);
            }
            let mut chart = Chart::default();
            chart.kind = match def.kind {
                CalcChartType::Column => ChartType::Column,
                CalcChartType::StackedColumn => ChartType::StackedColumn,
                CalcChartType::StackedColumn100 => ChartType::PercentColumn,
                CalcChartType::Bar => ChartType::Bar,
                CalcChartType::StackedBar => ChartType::StackedBar,
                CalcChartType::StackedBar100 => ChartType::PercentBar,
                CalcChartType::Line => ChartType::Line,
                CalcChartType::LineMarkers => ChartType::LineMarkers,
                CalcChartType::StackedLine => ChartType::StackedLine,
                CalcChartType::Area => ChartType::Area,
                CalcChartType::StackedArea | CalcChartType::StackedArea100 => ChartType::StackedArea,
                CalcChartType::Pie | CalcChartType::ExplodedPie => ChartType::Pie,
                CalcChartType::Doughnut => ChartType::Doughnut,
                CalcChartType::Scatter | CalcChartType::ScatterLines => ChartType::Scatter,
                CalcChartType::Bubble => ChartType::Bubble,
                CalcChartType::Radar => ChartType::Radar,
                CalcChartType::RadarFilled => ChartType::FilledRadar,
                CalcChartType::StockHlc => ChartType::Stock,
                CalcChartType::Histogram => ChartType::Histogram,
                CalcChartType::BoxWhisker => ChartType::BoxWhisker,
                CalcChartType::Treemap => ChartType::Treemap,
                CalcChartType::Sunburst => ChartType::Sunburst,
                CalcChartType::Funnel => ChartType::Funnel,
                CalcChartType::Waterfall => ChartType::Waterfall,
                CalcChartType::Combo => ChartType::Combo,
            };
            chart.title = (!def.title.trim().is_empty()).then(|| def.title.clone());
            chart.categories = categories;
            chart.series = series;
            chart.legend = if def.show_legend {
                def.legend_pos.ooxml_code().map(str::to_string)
            } else {
                None
            };
            chart.gridlines = def.show_gridlines;
            chart.data_labels = def.show_data_labels;
            chart.y_min = def.axis_min;
            chart.y_max = def.axis_max;
            chart.axis_titles = (
                (!def.x_axis_title.trim().is_empty()).then(|| def.x_axis_title.clone()),
                (!def.y_axis_title.trim().is_empty()).then(|| def.y_axis_title.clone()),
            );

            let placement = Placement::TwoCell {
                from: Marker { col: (chi + 2) as u32, col_off: 0, row: (rlo + ci * 14) as u32, row_off: 0 },
                to: Marker { col: (chi + 9) as u32, col_off: 0, row: (rlo + ci * 14 + 13) as u32, row_off: 0 },
                edit_as: Some("oneCell".into()),
            };
            let _ = doc.add_chart(sheet_pos, placement, &chart, &def.title);
        }
    }

    doc.write().map_err(|e| format!("Failed to encode .xlsx: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_tools::SparklineKind;
    use crate::sheet::{ChartLegendPos, TableTheme};

    #[test]
    fn xlsx_round_trip_preserves_charts_notes_sparklines_groups_filters_and_vba() {
        let mut wb = Workbook::blank("RoundTrip");
        wb.sheets.push(Sheet::new("Details"));
        wb.active_sheet = 1;

        let s0 = &mut wb.sheets[0];
        s0.name = "Summary".into();
        s0.set_raw(0, 0, "Quarter");
        s0.set_raw(0, 1, "Revenue");
        s0.set_raw(1, 0, "Q1");
        s0.set_raw(1, 1, "1200");
        s0.set_raw(2, 0, "Q2");
        s0.set_raw(2, 1, "1850");
        s0.set_raw(3, 0, "Q3");
        s0.set_raw(3, 1, "2400");

        // Rich multi-column chart with all extended properties.
        let chart_full = CalcChartDef {
            title: "Quarterly Revenue".into(),
            range: ((0, 0), (3, 1)),
            kind: CalcChartType::LineMarkers,
            show_legend: true,
            show_gridlines: false,
            show_data_labels: true,
            show_trendline: true,
            show_data_table: true,
            show_error_bars: true,
            show_r_squared: true,
            show_secondary_axis: true,
            axis_min: Some(0.0),
            axis_max: Some(3000.0),
            chart_style_idx: 3,
            hidden_series: vec![1],
            chart_sheet: Some("Chart1".into()),
            legend_pos: ChartLegendPos::Right,
            palette_idx: 2,
            x_axis_title: "Quarter".into(),
            y_axis_title: "INR".into(),
            switch_row_col: true,
            x_pos: 120.5,
            y_pos: 88.25,
            width: 540.0,
            height: 310.0,
        };
        // Single-column chart to verify 1-col OOXML export is not dropped.
        let chart_single_col = CalcChartDef {
            title: "Single Series".into(),
            range: ((0, 1), (3, 1)),
            kind: CalcChartType::Column,
            ..Default::default()
        };
        s0.charts.push(chart_full.clone());
        s0.charts.push(chart_single_col.clone());

        s0.notes.insert((0, 1), "Taxable revenue before GST".into());
        s0.sparklines.push(SparklineDef {
            dest: (4, 1),
            source: ((1, 1), (3, 1)),
            kind: SparklineKind::Column,
            color_hex: "#0F766E".into(),
            show_markers: true,
            show_high_low: true,
        });
        s0.slicers.push(SlicerDef {
            title: "Quarter Filter".into(),
            col: 0,
            table_range: ((0, 0), (3, 1)),
            selected_values: vec!["Q1".into(), "Q3".into()],
            x_pos: 40.0,
            y_pos: 200.0,
            width: 180.0,
            height: 150.0,
        });
        s0.tables.push(CalcTable {
            name: "RevenueTbl".into(),
            range: ((0, 0), (3, 1)),
            has_header: true,
            banded_rows: true,
            theme: TableTheme::EmeraldGreen,
        });
        s0.col_filters.insert(0, BTreeSet::from(["Q1".to_string(), "Q3".to_string()]));
        s0.row_groups.push((1, 2, true));
        s0.col_groups.push((0, 1, false));
        s0.hidden_rows.insert(2);
        s0.hidden_cols.insert(0);
        s0.scenarios.push(ScenarioDef {
            name: "Upside".into(),
            changing_cells: vec![(1, 1), (2, 1)],
            values: vec!["1500".into(), "2200".into()],
            comment: "Optimistic FY forecast".into(),
        });
        s0.frozen_rows = 1;
        s0.frozen_cols = 2;
        s0.page_setup = SheetPageSetup {
            orientation: PageOrientation::Landscape,
            paper: PaperSize::Letter,
            margin_top: 0.4,
            margin_bottom: 0.6,
            margin_left: 0.35,
            margin_right: 0.45,
            fit_to_page: false,
            center_horiz: true,
            center_vert: true,
            print_gridlines: false,
            print_headings: true,
            header_text: "Bharat Calc Report".into(),
            footer_text: "Confidential".into(),
            print_area: Some(((0, 0), (3, 1))),
            repeat_header_row: false,
        };

        let expected_vba = vec![VbaModule {
            name: "RecordedMacros".into(),
            code: "Sub HighlightTop()\n    Range(\"B2\").Font.Bold = True\nEnd Sub\n".into(),
        }];
        wb.vba_modules = expected_vba.clone();

        let bytes = write_xlsx_bytes(&wb).expect("write_xlsx_bytes should succeed");

        // Verify metadata part content type & that both charts (including 1-col) were exported as OOXML.
        let doc = Document::read(&bytes, &craft_xlsx::Limits::default())
            .expect("exported xlsx should parse cleanly");
        let meta_part = doc
            .parts
            .iter()
            .find(|p| p.name == BHARAT_META_PART)
            .expect("xl/bharatMeta.json part should exist");
        assert_eq!(meta_part.content_type.as_deref(), Some(BHARAT_META_CONTENT_TYPE));
        let chart_parts = doc
            .parts
            .iter()
            .filter(|p| p.name.contains("charts/chart") && p.name.ends_with(".xml"))
            .count();
        assert_eq!(chart_parts, 2, "both multi-col and 1-col charts should be exported");

        // Read back and verify lossless round-trip.
        let loaded = read_xlsx_bytes(&bytes).expect("read_xlsx_bytes should succeed");
        assert_eq!(loaded.active_sheet, 1);
        assert_eq!(loaded.vba_modules, expected_vba);

        let ls = &loaded.sheets[0];
        assert_eq!(ls.name, "Summary");
        assert_eq!(ls.charts, vec![chart_full, chart_single_col]);
        assert_eq!(ls.notes, wb.sheets[0].notes);
        assert_eq!(ls.sparklines, wb.sheets[0].sparklines);
        assert_eq!(ls.slicers, wb.sheets[0].slicers);
        assert_eq!(ls.tables, wb.sheets[0].tables);
        assert_eq!(ls.col_filters, wb.sheets[0].col_filters);
        assert_eq!(ls.row_groups, wb.sheets[0].row_groups);
        assert_eq!(ls.col_groups, wb.sheets[0].col_groups);
        assert_eq!(ls.hidden_rows, wb.sheets[0].hidden_rows);
        assert_eq!(ls.hidden_cols, wb.sheets[0].hidden_cols);
        assert_eq!(ls.scenarios, wb.sheets[0].scenarios);
        assert_eq!(ls.frozen_rows, 1);
        assert_eq!(ls.frozen_cols, 2);
        assert_eq!(ls.page_setup, wb.sheets[0].page_setup);
    }
}
