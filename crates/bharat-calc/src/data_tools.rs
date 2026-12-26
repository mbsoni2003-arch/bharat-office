//! Pure-Rust Excel Data Tools models and engines for **Bharat Calc**.
//!
//! Includes:
//! - Sparklines (`SparklineKind`, `SparklineDef`)
//! - Slicers (`SlicerDef`)
//! - What-If Scenarios (`ScenarioDef`, `apply_scenario`)
//! - Text to Columns (`split_text_to_columns`, `preview_split_line`)
//! - Flash Fill (`flash_fill_column`)
//! - Remove Duplicates (`remove_duplicates`)
//! - Consolidate (`consolidate_ranges`)
//! - What-If Data Tables (`compute_data_table_1var`, `compute_data_table_2var`)
//! - Linear Regression Forecast (`forecast_series`)
//! - Subtotals with Outline Row Grouping (`apply_subtotals`)
//! - Get & Transform Data (`parse_delimited_into_sheet`, `parse_json_table_into_sheet`)

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::formula::eval_workbook_cell;
use crate::sheet::{CellFormat, CellStyle, MergeRange, PivotAgg, Sheet, Workbook, col_label};

// ─────────────────────────────────────────────────────────────────────────────
// Models: Sparklines, Slicers, Scenarios
// ─────────────────────────────────────────────────────────────────────────────

/// Visual kind for an in-cell Excel-style sparkline chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SparklineKind {
    #[default]
    Line,
    Column,
    WinLoss,
}

impl SparklineKind {
    pub const ALL: [(SparklineKind, &'static str); 3] = [
        (Self::Line, "Line"),
        (Self::Column, "Column"),
        (Self::WinLoss, "Win/Loss"),
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Line => "Line",
            Self::Column => "Column",
            Self::WinLoss => "Win/Loss",
        }
    }
}

/// In-cell sparkline definition persisted on [`Sheet::sparklines`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SparklineDef {
    pub dest: (usize, usize),
    pub source: MergeRange,
    pub kind: SparklineKind,
    #[serde(default = "default_sparkline_color")]
    pub color_hex: String,
    #[serde(default)]
    pub show_markers: bool,
    #[serde(default)]
    pub show_high_low: bool,
}

fn default_sparkline_color() -> String {
    "#15803D".into()
}

/// Floating interactive column slicer persisted on [`Sheet::slicers`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlicerDef {
    pub title: String,
    pub col: usize,
    pub table_range: MergeRange,
    #[serde(default)]
    pub selected_values: Vec<String>,
    pub x_pos: f32,
    pub y_pos: f32,
    pub width: f32,
    pub height: f32,
}

/// Saved What-If Scenario definition persisted on [`Sheet::scenarios`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioDef {
    pub name: String,
    pub changing_cells: Vec<(usize, usize)>,
    pub values: Vec<String>,
    #[serde(default)]
    pub comment: String,
}

/// Apply a [`ScenarioDef`] to `sheet`, overwriting its changing cells.
/// Returns the number of cells updated.
pub fn apply_scenario(sheet: &mut Sheet, scenario: &ScenarioDef) -> usize {
    let mut updated = 0usize;
    for (&(r, c), val) in scenario.changing_cells.iter().zip(scenario.values.iter()) {
        sheet.set_raw(r, c, val.clone());
        updated += 1;
    }
    updated
}

// ─────────────────────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────────────────────

fn normalize_range(range: MergeRange) -> (usize, usize, usize, usize) {
    let ((r0, c0), (r1, c1)) = range;
    (r0.min(r1), c0.min(c1), r0.max(r1), c0.max(c1))
}

fn aggregate(vals: &[f64], agg: PivotAgg) -> f64 {
    match agg {
        PivotAgg::Sum => vals.iter().sum(),
        PivotAgg::Count => vals.len() as f64,
        PivotAgg::Average => {
            if vals.is_empty() {
                0.0
            } else {
                vals.iter().sum::<f64>() / vals.len() as f64
            }
        }
        PivotAgg::Min => vals.iter().copied().fold(f64::INFINITY, f64::min),
        PivotAgg::Max => vals.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    }
}

fn agg_finite_or_zero(vals: &[f64], agg: PivotAgg) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    let v = aggregate(vals, agg);
    if v.is_finite() { v } else { 0.0 }
}

fn format_num_compact(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    if v.fract().abs() < 1e-9 && v.abs() < 1e14 {
        format!("{v:.0}")
    } else {
        let s = format!("{v:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn agg_fn_name(agg: PivotAgg) -> &'static str {
    match agg {
        PivotAgg::Sum => "SUM",
        PivotAgg::Count => "COUNT",
        PivotAgg::Average => "AVERAGE",
        PivotAgg::Min => "MIN",
        PivotAgg::Max => "MAX",
    }
}

fn agg_label(agg: PivotAgg) -> &'static str {
    match agg {
        PivotAgg::Sum => "Total",
        PivotAgg::Count => "Count",
        PivotAgg::Average => "Average",
        PivotAgg::Min => "Min",
        PivotAgg::Max => "Max",
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 1. Text to Columns
// ─────────────────────────────────────────────────────────────────────────────

/// Split a single line into fields according to `delimiter` or `fixed_widths`
/// (sorted 0-based character cut positions). Never panics.
pub fn preview_split_line(
    line: &str,
    delimiter: &str,
    fixed_widths: Option<&[usize]>,
    treat_consecutive: bool,
) -> Vec<String> {
    if let Some(cuts) = fixed_widths {
        return split_fixed_width(line, cuts);
    }
    if delimiter.is_empty() {
        return vec![line.to_string()];
    }
    let raw_parts: Vec<&str> = line.split(delimiter).collect();
    raw_parts
        .into_iter()
        .filter(|p| !treat_consecutive || !p.is_empty())
        .map(|p| p.trim().to_string())
        .collect()
}

fn split_fixed_width(line: &str, cuts: &[usize]) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    let mut sorted: Vec<usize> = cuts.iter().copied().filter(|&p| p > 0 && p < len).collect();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out = Vec::with_capacity(sorted.len() + 1);
    let mut start = 0usize;
    for cut in sorted {
        let part: String = chars[start..cut].iter().collect();
        out.push(part.trim().to_string());
        start = cut;
    }
    let tail: String = chars[start..].iter().collect();
    out.push(tail.trim().to_string());
    out
}

/// Split text in `col` across rows `r0..=r1` into adjacent columns `col, col+1, ...`.
/// Returns the number of **new extra columns created** (`max_parts.saturating_sub(1)`).
pub fn split_text_to_columns(
    sheet: &mut Sheet,
    col: usize,
    r0: usize,
    r1: usize,
    delimiter: &str,
    fixed_widths: Option<&[usize]>,
    treat_consecutive: bool,
) -> usize {
    let (rlo, rhi) = (r0.min(r1), r0.max(r1));
    let mut max_parts = 0usize;
    let mut updates: Vec<(usize, Vec<String>)> = Vec::new();
    for r in rlo..=rhi {
        let raw = sheet.get_raw(r, col);
        if raw.is_empty() {
            continue;
        }
        let parts = preview_split_line(raw, delimiter, fixed_widths, treat_consecutive);
        max_parts = max_parts.max(parts.len());
        updates.push((r, parts));
    }
    for (r, parts) in updates {
        for (offset, val) in parts.into_iter().enumerate() {
            sheet.set_raw(r, col + offset, val);
        }
    }
    max_parts.saturating_sub(1)
}

// ─────────────────────────────────────────────────────────────────────────────
// 2. Flash Fill (Ctrl+E)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
enum FlashPattern {
    Upper,
    Lower,
    Title,
    FirstWord,
    LastWord,
    DigitsOnly,
    EmailLocal,
    EmailDomain,
    CombineLeftTwo { sep: String },
    Wrap { prefix: String, suffix: String },
}

impl FlashPattern {
    fn apply(&self, left: &str, left2: &str) -> String {
        match self {
            Self::Upper => left.to_uppercase(),
            Self::Lower => left.to_lowercase(),
            Self::Title => to_title_case(left),
            Self::FirstWord => left.split_whitespace().next().unwrap_or("").to_string(),
            Self::LastWord => left.split_whitespace().last().unwrap_or("").to_string(),
            Self::DigitsOnly => left.chars().filter(char::is_ascii_digit).collect(),
            Self::EmailLocal => left.split('@').next().unwrap_or("").trim().to_string(),
            Self::EmailDomain => left.split_once('@').map(|(_, d)| d.trim()).unwrap_or("").to_string(),
            Self::CombineLeftTwo { sep } => format!("{left2}{sep}{left}"),
            Self::Wrap { prefix, suffix } => format!("{prefix}{left}{suffix}"),
        }
    }
}

fn to_title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut new_word = true;
    for ch in s.chars() {
        if ch.is_whitespace() || ch == '-' || ch == '_' {
            new_word = true;
            out.push(ch);
        } else if new_word {
            for up in ch.to_uppercase() {
                out.push(up);
            }
            new_word = false;
        } else {
            for lo in ch.to_lowercase() {
                out.push(lo);
            }
        }
    }
    out
}

fn detect_flash_pattern(examples: &[(String, String, String)]) -> Option<FlashPattern> {
    let (left0, left2_0, ex0) = examples.first()?;
    let mut candidates: Vec<FlashPattern> = vec![
        FlashPattern::FirstWord,
        FlashPattern::LastWord,
        FlashPattern::EmailDomain,
        FlashPattern::EmailLocal,
        FlashPattern::DigitsOnly,
        FlashPattern::Upper,
        FlashPattern::Lower,
        FlashPattern::Title,
    ];
    if !left2_0.is_empty()
        && let Some(after_l2) = ex0.strip_prefix(left2_0.as_str())
        && let Some(sep) = after_l2.strip_suffix(left0.as_str())
    {
        candidates.insert(0, FlashPattern::CombineLeftTwo { sep: sep.to_string() });
    }
    if let Some(pos) = ex0.find(left0.as_str()) {
        let prefix = ex0[..pos].to_string();
        let suffix = ex0[pos + left0.len()..].to_string();
        if !prefix.is_empty() || !suffix.is_empty() {
            candidates.push(FlashPattern::Wrap { prefix, suffix });
        }
    }

    // Prefer exact match across ALL examples (ignore identity transforms).
    candidates.into_iter().find(|pat| {
        if matches!(pat, FlashPattern::Upper | FlashPattern::Lower | FlashPattern::Title)
            && examples.iter().all(|(l, _, e)| l == e)
        {
            return false;
        }
        examples.iter().all(|(l, l2, e)| {
            let pred = pat.apply(l, l2);
            !pred.is_empty() && pred == *e
        })
    })
}

/// Infer a text pattern from 1–2 populated example cells in `col` relative to `col - 1`
/// (and optionally `col - 2`), and fill all remaining empty rows in `r0..=r1`.
/// Returns the count of cells filled.
pub fn flash_fill_column(sheet: &mut Sheet, col: usize, r0: usize, r1: usize) -> usize {
    if col == 0 {
        return 0;
    }
    let (rlo, rhi) = (r0.min(r1), r0.max(r1));
    let mut examples: Vec<(String, String, String)> = Vec::new();
    for r in rlo..=rhi {
        let ex = sheet.get_raw(r, col).trim();
        let left = sheet.get_raw(r, col - 1).trim();
        if !ex.is_empty() && !left.is_empty() {
            let left2 = if col >= 2 { sheet.get_raw(r, col - 2).trim().to_string() } else { String::new() };
            examples.push((left.to_string(), left2, ex.to_string()));
        }
    }
    let Some(pat) = detect_flash_pattern(&examples) else {
        return 0;
    };

    let mut filled = 0usize;
    let mut writes: Vec<(usize, String)> = Vec::new();
    for r in rlo..=rhi {
        if !sheet.get_raw(r, col).trim().is_empty() {
            continue;
        }
        let left = sheet.get_raw(r, col - 1).trim();
        let left2 = if col >= 2 { sheet.get_raw(r, col - 2).trim() } else { "" };
        if left.is_empty() && left2.is_empty() {
            continue;
        }
        let val = pat.apply(left, left2);
        if !val.is_empty() {
            writes.push((r, val));
        }
    }
    for (r, val) in writes {
        sheet.set_raw(r, col, val);
        filled += 1;
    }
    filled
}

// ─────────────────────────────────────────────────────────────────────────────
// 3. Remove Duplicates
// ─────────────────────────────────────────────────────────────────────────────

struct RowSlice {
    cells: Vec<String>,
    formats: Vec<CellFormat>,
    styles: Vec<CellStyle>,
    notes: Vec<Option<String>>,
}

fn capture_row_slice(sheet: &Sheet, r: usize, clo: usize, chi: usize) -> RowSlice {
    let mut slice = RowSlice {
        cells: Vec::with_capacity(chi - clo + 1),
        formats: Vec::with_capacity(chi - clo + 1),
        styles: Vec::with_capacity(chi - clo + 1),
        notes: Vec::with_capacity(chi - clo + 1),
    };
    for c in clo..=chi {
        slice.cells.push(sheet.get_raw(r, c).to_string());
        slice.formats.push(sheet.formats.get(&(r, c)).copied().unwrap_or(CellFormat::General));
        slice.styles.push(sheet.get_style(r, c));
        slice.notes.push(sheet.notes.get(&(r, c)).cloned());
    }
    slice
}

fn write_row_slice(sheet: &mut Sheet, r: usize, clo: usize, slice: RowSlice) {
    for (i, val) in slice.cells.into_iter().enumerate() {
        let c = clo + i;
        sheet.set_raw(r, c, val);
        sheet.set_format(r, c, slice.formats[i]);
        sheet.set_style(r, c, slice.styles[i]);
        if let Some(n) = slice.notes[i].clone() {
            sheet.notes.insert((r, c), n);
        } else {
            sheet.notes.remove(&(r, c));
        }
    }
}

fn clear_row_slice(sheet: &mut Sheet, r: usize, clo: usize, chi: usize) {
    for c in clo..=chi {
        sheet.cells.remove(&(r, c));
        sheet.formats.remove(&(r, c));
        sheet.styles.remove(&(r, c));
        sheet.notes.remove(&(r, c));
    }
}

/// Remove duplicate rows inside `range` comparing `key_cols` (or all columns in `range`
/// when `key_cols` is empty). Preserves the first occurrence and compacts rows upward.
/// Returns the number of duplicate rows removed.
pub fn remove_duplicates(
    sheet: &mut Sheet,
    range: MergeRange,
    key_cols: &[usize],
    has_header: bool,
) -> usize {
    let (rlo, clo, rhi, chi) = normalize_range(range);
    let data_start = if has_header { rlo.saturating_add(1) } else { rlo };
    if data_start > rhi {
        return 0;
    }
    let cols: Vec<usize> = if key_cols.is_empty() {
        (clo..=chi).collect()
    } else {
        key_cols.iter().copied().filter(|&c| c >= clo && c <= chi).collect()
    };
    if cols.is_empty() {
        return 0;
    }

    let mut seen: BTreeSet<Vec<String>> = BTreeSet::new();
    let mut kept: Vec<RowSlice> = Vec::new();
    let mut removed = 0usize;

    for r in data_start..=rhi {
        let key: Vec<String> = cols
            .iter()
            .map(|&c| sheet.display_value(r, c).trim().to_lowercase())
            .collect();
        if seen.insert(key) {
            kept.push(capture_row_slice(sheet, r, clo, chi));
        } else {
            removed += 1;
        }
    }

    if removed == 0 {
        return 0;
    }
    let kept_len = kept.len();
    for (i, slice) in kept.into_iter().enumerate() {
        write_row_slice(sheet, data_start + i, clo, slice);
    }
    for r in (data_start + kept_len)..=rhi {
        clear_row_slice(sheet, r, clo, chi);
    }
    removed
}

// ─────────────────────────────────────────────────────────────────────────────
// 4. Consolidate Ranges
// ─────────────────────────────────────────────────────────────────────────────

/// Consolidate multiple `(sheet_idx, range)` blocks into `dest_sheet` starting at
/// `(dest_r, dest_c)` using `agg`. When `use_headers` is true, matches rows by first-column
/// labels and columns by top-row headers; otherwise consolidates by relative position.
/// Returns the number of output cells written.
pub fn consolidate_ranges(
    wb: &mut Workbook,
    sources: &[(usize, MergeRange)],
    dest_sheet: usize,
    dest_r: usize,
    dest_c: usize,
    agg: PivotAgg,
    use_headers: bool,
) -> Result<usize, String> {
    if sources.is_empty() {
        return Err("Add at least one source range to consolidate.".into());
    }
    if dest_sheet >= wb.sheets.len() {
        return Err("Destination sheet index out of range.".into());
    }
    if use_headers {
        consolidate_by_headers(wb, sources, dest_sheet, dest_r, dest_c, agg)
    } else {
        consolidate_by_position(wb, sources, dest_sheet, dest_r, dest_c, agg)
    }
}

fn consolidate_by_headers(
    wb: &mut Workbook,
    sources: &[(usize, MergeRange)],
    dest_sheet: usize,
    dest_r: usize,
    dest_c: usize,
    agg: PivotAgg,
) -> Result<usize, String> {
    let mut row_order: Vec<String> = Vec::new();
    let mut col_order: Vec<String> = Vec::new();
    let mut buckets: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();
    let mut corner = String::new();

    for &(si, rng) in sources {
        let Some(sheet) = wb.sheets.get(si) else { continue };
        let (rlo, clo, rhi, chi) = normalize_range(rng);
        if corner.is_empty() {
            corner = sheet.get_raw(rlo, clo).to_string();
        }
        let col_headers: Vec<String> = ((clo + 1)..=chi)
            .map(|c| {
                let h = sheet.get_raw(rlo, c).trim();
                if h.is_empty() { col_label(c) } else { h.to_string() }
            })
            .collect();
        for ch in &col_headers {
            if !col_order.contains(ch) {
                col_order.push(ch.clone());
            }
        }
        for r in (rlo + 1)..=rhi {
            let rk = wb.display_value(si, r, clo).trim().to_string();
            if rk.is_empty() {
                continue;
            }
            if !row_order.contains(&rk) {
                row_order.push(rk.clone());
            }
            for (ci, ch) in col_headers.iter().enumerate() {
                let entry = buckets.entry((rk.clone(), ch.clone())).or_default();
                if let Ok(n) = eval_workbook_cell(wb, si, r, clo + 1 + ci) {
                    entry.push(n);
                } else if agg == PivotAgg::Count && !wb.display_value(si, r, clo + 1 + ci).trim().is_empty() {
                    entry.push(1.0);
                }
            }
        }
    }

    let dest = &mut wb.sheets[dest_sheet];
    let mut written = 0usize;
    let hdr_style = CellStyle { bold: true, ..Default::default() };
    dest.set_raw(dest_r, dest_c, if corner.is_empty() { "Label".into() } else { corner });
    dest.set_style(dest_r, dest_c, hdr_style);
    written += 1;

    for (ci, ch) in col_order.iter().enumerate() {
        dest.set_raw(dest_r, dest_c + 1 + ci, ch.clone());
        dest.set_style(dest_r, dest_c + 1 + ci, hdr_style);
        written += 1;
    }
    for (ri, rk) in row_order.iter().enumerate() {
        dest.set_raw(dest_r + 1 + ri, dest_c, rk.clone());
        written += 1;
        for (ci, ch) in col_order.iter().enumerate() {
            if let Some(vals) = buckets.get(&(rk.clone(), ch.clone())) {
                let v = agg_finite_or_zero(vals, agg);
                dest.set_raw(dest_r + 1 + ri, dest_c + 1 + ci, format_num_compact(v));
                written += 1;
            }
        }
    }
    Ok(written)
}

fn consolidate_by_position(
    wb: &mut Workbook,
    sources: &[(usize, MergeRange)],
    dest_sheet: usize,
    dest_r: usize,
    dest_c: usize,
    agg: PivotAgg,
) -> Result<usize, String> {
    let mut buckets: BTreeMap<(usize, usize), Vec<f64>> = BTreeMap::new();
    for &(si, rng) in sources {
        if si >= wb.sheets.len() {
            continue;
        }
        let (rlo, clo, rhi, chi) = normalize_range(rng);
        for r in rlo..=rhi {
            for c in clo..=chi {
                let key = (r - rlo, c - clo);
                if let Ok(n) = eval_workbook_cell(wb, si, r, c) {
                    buckets.entry(key).or_default().push(n);
                } else if agg == PivotAgg::Count && !wb.display_value(si, r, c).trim().is_empty() {
                    buckets.entry(key).or_default().push(1.0);
                }
            }
        }
    }
    let dest = &mut wb.sheets[dest_sheet];
    let mut written = 0usize;
    for ((dr, dc), vals) in buckets {
        let v = agg_finite_or_zero(&vals, agg);
        dest.set_raw(dest_r + dr, dest_c + dc, format_num_compact(v));
        written += 1;
    }
    Ok(written)
}

// ─────────────────────────────────────────────────────────────────────────────
// 5. What-If Data Table (1-variable & 2-variable)
// ─────────────────────────────────────────────────────────────────────────────

/// Evaluate a 1-variable What-If Data Table without mutating `wb`.
/// Substitutes each value in `values` into `col_input.or(row_input)` and evaluates `formula_cell`.
pub fn compute_data_table_1var(
    wb: &Workbook,
    si: usize,
    formula_cell: (usize, usize),
    row_input: Option<(usize, usize)>,
    col_input: Option<(usize, usize)>,
    values: &[f64],
) -> Vec<Result<f64, String>> {
    if si >= wb.sheets.len() {
        return values.iter().map(|_| Err("Invalid sheet index".into())).collect();
    }
    let Some((ir, ic)) = col_input.or(row_input) else {
        return values.iter().map(|_| Err("Specify a row or column input cell".into())).collect();
    };
    let mut scratch = wb.clone();
    values
        .iter()
        .map(|&v| {
            scratch.sheets[si].set_raw(ir, ic, format_num_compact(v));
            eval_workbook_cell(&scratch, si, formula_cell.0, formula_cell.1)
        })
        .collect()
}

/// Evaluate a 2-variable What-If Data Table without mutating `wb`.
/// Matches Excel layout: `result[r][c]` substitutes `col_values[r]` into `col_input`
/// and `row_values[c]` into `row_input`.
pub fn compute_data_table_2var(
    wb: &Workbook,
    si: usize,
    formula_cell: (usize, usize),
    row_input: (usize, usize),
    col_input: (usize, usize),
    row_values: &[f64],
    col_values: &[f64],
) -> Vec<Vec<Result<f64, String>>> {
    if si >= wb.sheets.len() {
        return col_values
            .iter()
            .map(|_| row_values.iter().map(|_| Err("Invalid sheet index".into())).collect())
            .collect();
    }
    let mut scratch = wb.clone();
    col_values
        .iter()
        .map(|&cv| {
            scratch.sheets[si].set_raw(col_input.0, col_input.1, format_num_compact(cv));
            row_values
                .iter()
                .map(|&rv| {
                    scratch.sheets[si].set_raw(row_input.0, row_input.1, format_num_compact(rv));
                    eval_workbook_cell(&scratch, si, formula_cell.0, formula_cell.1)
                })
                .collect()
        })
        .collect()
}

// ─────────────────────────────────────────────────────────────────────────────
// 6. Forecast Series (Linear Regression + Prediction Interval)
// ─────────────────────────────────────────────────────────────────────────────

/// Produce `horizon` forecasted `(forecast, lower_bound, upper_bound)` points using
/// ordinary least squares regression with prediction intervals scaled by `confidence_z`
/// (e.g., `1.96` for 95%, `1.645` for 90%, `2.576` for 99%).
pub fn forecast_series(
    xs: &[f64],
    ys: &[f64],
    horizon: usize,
    confidence_z: f64,
) -> Vec<(f64, f64, f64)> {
    let pairs: Vec<(f64, f64)> = xs
        .iter()
        .zip(ys.iter())
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .map(|(&x, &y)| (x, y))
        .collect();
    let n = pairs.len();
    if n == 0 || horizon == 0 {
        return Vec::new();
    }
    if n == 1 {
        let y0 = pairs[0].1;
        return vec![(y0, y0, y0); horizon];
    }

    let nf = n as f64;
    let mean_x = pairs.iter().map(|(x, _)| x).sum::<f64>() / nf;
    let mean_y = pairs.iter().map(|(_, y)| y).sum::<f64>() / nf;
    let sxx: f64 = pairs.iter().map(|(x, _)| (x - mean_x).powi(2)).sum();
    let sxy: f64 = pairs.iter().map(|(x, y)| (x - mean_x) * (y - mean_y)).sum();
    let (slope, intercept) = if sxx.abs() < 1e-12 {
        (0.0, mean_y)
    } else {
        let b = sxy / sxx;
        (b, mean_y - b * mean_x)
    };
    let sse: f64 = pairs.iter().map(|(x, y)| (y - (intercept + slope * x)).powi(2)).sum();
    let df = (n.saturating_sub(2)).max(1) as f64;
    let s_err = (sse / df).sqrt();

    let diffs: Vec<f64> = pairs.windows(2).map(|w| w[1].0 - w[0].0).filter(|&d| d > 0.0).collect();
    let step = if diffs.is_empty() {
        1.0
    } else {
        diffs.iter().sum::<f64>() / diffs.len() as f64
    };
    let last_x = pairs[n - 1].0;
    let z = confidence_z.max(0.0);

    (1..=horizon)
        .map(|k| {
            let x_new = last_x + k as f64 * step;
            let y_hat = intercept + slope * x_new;
            let lev = if sxx.abs() < 1e-12 { 0.0 } else { (x_new - mean_x).powi(2) / sxx };
            let se_pred = s_err * (1.0 + 1.0 / nf + lev).sqrt();
            let margin = z * se_pred;
            (y_hat, y_hat - margin, y_hat + margin)
        })
        .collect()
}

// ─────────────────────────────────────────────────────────────────────────────
// 7. Subtotals + Outline Row Groups
// ─────────────────────────────────────────────────────────────────────────────

/// Insert group subtotal rows (with real `=SUM`/`=AVERAGE`/`=COUNT`/`=MAX`/`=MIN` formulas),
/// a Grand Total row, and corresponding outline row groups on `sheet`.
/// Returns the total number of inserted subtotal rows (including Grand Total).
pub fn apply_subtotals(
    sheet: &mut Sheet,
    range: MergeRange,
    group_col: usize,
    value_cols: &[usize],
    agg: PivotAgg,
    has_header: bool,
) -> usize {
    let (rlo, clo, rhi, chi) = normalize_range(range);
    let data_start = if has_header { rlo.saturating_add(1) } else { rlo };
    if data_start > rhi || value_cols.is_empty() {
        return 0;
    }

    // Collect contiguous groups of rows sharing the same group_col label.
    let mut groups: Vec<(String, Vec<RowSlice>)> = Vec::new();
    for r in data_start..=rhi {
        let label = sheet.get_raw(r, group_col).trim().to_string();
        let slice = capture_row_slice(sheet, r, clo, chi);
        if let Some((last_lbl, rows)) = groups.last_mut()
            && last_lbl.eq_ignore_ascii_case(&label)
        {
            rows.push(slice);
        } else {
            groups.push((label, vec![slice]));
        }
    }
    if groups.is_empty() {
        return 0;
    }

    let inserted = groups.len() + 1;
    shift_rows_below(sheet, rhi + 1, inserted);

    let fn_name = agg_fn_name(agg);
    let suffix = agg_label(agg);
    let sub_style = CellStyle {
        bold: true,
        fill_rgb: Some([0xF1, 0xF5, 0xF9]),
        border: true,
        ..Default::default()
    };

    let mut cur_r = data_start;
    let mut subtotal_rows: Vec<usize> = Vec::with_capacity(groups.len());

    for (label, rows) in groups {
        let g_start = cur_r;
        for slice in rows {
            write_row_slice(sheet, cur_r, clo, slice);
            cur_r += 1;
        }
        let g_end = cur_r - 1;
        let sub_r = cur_r;
        clear_row_slice(sheet, sub_r, clo, chi);
        sheet.set_raw(sub_r, group_col, format!("{label} {suffix}"));
        for c in clo..=chi {
            sheet.set_style(sub_r, c, sub_style);
        }
        for &vc in value_cols {
            let col_l = col_label(vc);
            sheet.set_raw(sub_r, vc, format!("={fn_name}({col_l}{}:{col_l}{})", g_start + 1, g_end + 1));
        }
        sheet.group_rows(g_start, g_end);
        subtotal_rows.push(sub_r);
        cur_r += 1;
    }

    // Grand Total row summing/combining subtotal cells.
    let gt_r = cur_r;
    clear_row_slice(sheet, gt_r, clo, chi);
    sheet.set_raw(gt_r, group_col, format!("Grand {suffix}"));
    let gt_style = CellStyle {
        bold: true,
        fill_rgb: Some([0xE2, 0xE8, 0xF0]),
        border: true,
        ..Default::default()
    };
    for c in clo..=chi {
        sheet.set_style(gt_r, c, gt_style);
    }
    let grand_fn = if agg == PivotAgg::Count { "SUM" } else { fn_name };
    for &vc in value_cols {
        let col_l = col_label(vc);
        let refs: Vec<String> = subtotal_rows.iter().map(|&r| format!("{col_l}{}", r + 1)).collect();
        sheet.set_raw(gt_r, vc, format!("={grand_fn}({})", refs.join(",")));
    }
    inserted
}

fn shift_rows_below(sheet: &mut Sheet, start_row: usize, shift: usize) {
    if shift == 0 {
        return;
    }
    let max_r = sheet.cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
    if start_row > max_r {
        return;
    }
    let old_cells = std::mem::take(&mut sheet.cells);
    for ((r, c), v) in old_cells {
        sheet.cells.insert((if r >= start_row { r + shift } else { r }, c), v);
    }
    let old_fmt = std::mem::take(&mut sheet.formats);
    for ((r, c), v) in old_fmt {
        sheet.formats.insert((if r >= start_row { r + shift } else { r }, c), v);
    }
    let old_st = std::mem::take(&mut sheet.styles);
    for ((r, c), v) in old_st {
        sheet.styles.insert((if r >= start_row { r + shift } else { r }, c), v);
    }
    let old_notes = std::mem::take(&mut sheet.notes);
    for ((r, c), v) in old_notes {
        sheet.notes.insert((if r >= start_row { r + shift } else { r }, c), v);
    }
    let old_h = std::mem::take(&mut sheet.row_heights);
    for (r, v) in old_h {
        sheet.row_heights.insert(if r >= start_row { r + shift } else { r }, v);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 8. Get & Transform Data (RFC 4180 Delimited & RFC 8259 JSON)
// ─────────────────────────────────────────────────────────────────────────────

/// Parse RFC-4180 delimited text (CSV, TSV, semicolon-separated) into a 2D table.
/// Handles quoted fields, embedded delimiters/newlines, and escaped `""` quotes.
pub fn parse_delimited_into_sheet(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        if ch == '"' && field.is_empty() {
            in_quotes = true;
        } else if ch == delimiter {
            row.push(field.trim().to_string());
            field.clear();
        } else if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(field.trim().to_string());
            field.clear();
            rows.push(std::mem::take(&mut row));
        } else if ch == '\n' {
            row.push(field.trim().to_string());
            field.clear();
            rows.push(std::mem::take(&mut row));
        } else {
            field.push(ch);
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field.trim().to_string());
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|c| !c.is_empty()));
    rows
}

/// Minimal pure-Rust RFC-8259 JSON value for Get & Transform JSON import (zero extra deps).
#[derive(Clone, Debug)]
enum JsonVal {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(Vec<(String, JsonVal)>),
}

impl JsonVal {
    fn to_cell_string(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::Bool(b) => if *b { "TRUE".into() } else { "FALSE".into() },
            Self::Num(n) => n.clone(),
            Self::Str(s) => s.clone(),
            Self::Arr(items) => {
                let inner: Vec<String> = items.iter().map(Self::to_cell_string).collect();
                format!("[{}]", inner.join(", "))
            }
            Self::Obj(pairs) => {
                let inner: Vec<String> = pairs.iter().map(|(k, v)| format!("{k}: {}", v.to_cell_string())).collect();
                format!("{{{}}}", inner.join(", "))
            }
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self { bytes: src.as_bytes(), pos: 0 }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonVal, String> {
        if depth > 64 {
            return Err("JSON nesting too deep".into());
        }
        self.skip_ws();
        match self.peek() {
            Some(b'"') => self.parse_string().map(JsonVal::Str),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b't') => self.expect_kw(b"true", JsonVal::Bool(true)),
            Some(b'f') => self.expect_kw(b"false", JsonVal::Bool(false)),
            Some(b'n') => self.expect_kw(b"null", JsonVal::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonVal::Num),
            Some(b) => Err(format!("Unexpected byte '{}' at position {}", b as char, self.pos)),
            None => Err("Unexpected end of JSON input".into()),
        }
    }

    fn expect_kw(&mut self, kw: &[u8], val: JsonVal) -> Result<JsonVal, String> {
        if self.bytes.get(self.pos..self.pos + kw.len()) == Some(kw) {
            self.pos += kw.len();
            Ok(val)
        } else {
            Err(format!("Invalid JSON token at position {}", self.pos))
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.pos += 1; // opening '"'
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self.bytes.get(self.pos).ok_or("Unterminated JSON escape")?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0c'),
                    b'u' => out.push(self.parse_unicode_escape()?),
                    _ => return Err(format!("Invalid escape \\{} at {}", esc as char, self.pos)),
                }
                continue;
            }
            let slice = std::str::from_utf8(&self.bytes[self.pos..]).map_err(|_| "Invalid UTF-8 in JSON")?;
            let ch = slice.chars().next().ok_or("Unexpected EOF in JSON string")?;
            out.push(ch);
            self.pos += ch.len_utf8();
        }
        Err("Unterminated JSON string".into())
    }

    fn parse_unicode_escape(&mut self) -> Result<char, String> {
        let hex_bytes = self.bytes.get(self.pos..self.pos + 4).ok_or("Short \\u escape")?;
        let hex_str = std::str::from_utf8(hex_bytes).map_err(|_| "Invalid \\u escape")?;
        let code = u32::from_str_radix(hex_str, 16).map_err(|_| "Invalid hex in \\u escape")?;
        self.pos += 4;
        char::from_u32(code).ok_or_else(|| "Invalid Unicode scalar".into())
    }

    fn parse_number(&mut self) -> Result<String, String> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.' | b'e' | b'E') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "Invalid number")?;
        if s.parse::<f64>().is_err() {
            return Err(format!("Invalid JSON number '{s}'"));
        }
        Ok(s.to_string())
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonVal, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonVal::Arr(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonVal::Arr(items));
                }
                _ => return Err(format!("Expected ',' or ']' at position {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonVal, String> {
        self.pos += 1; // '{'
        let mut pairs = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonVal::Obj(pairs));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("Expected object key at position {}", self.pos));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("Expected ':' at position {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            pairs.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonVal::Obj(pairs));
                }
                _ => return Err(format!("Expected ',' or '}}' at position {}", self.pos)),
            }
        }
    }
}

fn json_array_to_rows(items: Vec<JsonVal>) -> Vec<Vec<String>> {
    if items.is_empty() {
        return Vec::new();
    }
    if items.iter().all(|v| matches!(v, JsonVal::Obj(_))) {
        let mut headers: Vec<String> = Vec::new();
        let mut obj_rows: Vec<Vec<(String, JsonVal)>> = Vec::with_capacity(items.len());
        for item in items {
            if let JsonVal::Obj(pairs) = item {
                for (k, _) in &pairs {
                    if !headers.contains(k) {
                        headers.push(k.clone());
                    }
                }
                obj_rows.push(pairs);
            }
        }
        let mut out = Vec::with_capacity(obj_rows.len() + 1);
        out.push(headers.clone());
        for pairs in obj_rows {
            let row = headers
                .iter()
                .map(|h| {
                    pairs
                        .iter()
                        .find(|(k, _)| k == h)
                        .map(|(_, v)| v.to_cell_string())
                        .unwrap_or_default()
                })
                .collect();
            out.push(row);
        }
        return out;
    }
    items
        .into_iter()
        .map(|v| match v {
            JsonVal::Arr(row) => row.iter().map(JsonVal::to_cell_string).collect(),
            other => vec![other.to_cell_string()],
        })
        .collect()
}

/// Parse a JSON array of objects, array of arrays, or root object wrapping an array
/// into a 2D spreadsheet table (header row included for arrays of objects).
pub fn parse_json_table_into_sheet(json_str: &str) -> Result<Vec<Vec<String>>, String> {
    let mut parser = JsonParser::new(json_str);
    let root = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos < parser.bytes.len() {
        return Err(format!("Unexpected trailing content at position {}", parser.pos));
    }
    match root {
        JsonVal::Arr(items) => Ok(json_array_to_rows(items)),
        JsonVal::Obj(pairs) => {
            if let Some((_, JsonVal::Arr(items))) = pairs.iter().find(|(_, v)| matches!(v, JsonVal::Arr(_))) {
                Ok(json_array_to_rows(items.clone()))
            } else {
                let mut headers = Vec::with_capacity(pairs.len());
                let mut vals = Vec::with_capacity(pairs.len());
                for (k, v) in pairs {
                    headers.push(k);
                    vals.push(v.to_cell_string());
                }
                Ok(vec![headers, vals])
            }
        }
        other => Ok(vec![vec![other.to_cell_string()]]),
    }
}
