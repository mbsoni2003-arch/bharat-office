//! **Excel 2007 Power Features** for `bharat-calc`:
//! - **R1C1 reference style** (`R1C1`, `a1_to_r1c1`, `r1c1_to_a1`)
//! - **Multi-dimensional PivotTable V2** (multiple row fields, column cross-tab, multiple measures, drill-down)
//! - **Analysis ToolPak** (Descriptive Statistics, Correlation Matrix, Moving Average, Linear Regression)
//! - **Bounded Solver** (Maximize / Minimize / Target Value)
//! - **FX Currency Converter** (offline reference rates centered on INR/USD/EUR/GBP)
//! - **Pure-Rust HTML & SYLK (`.slk`) Export/Import**

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::formula::eval_workbook_cell;
use crate::sheet::{MergeRange, PivotAgg, Workbook, col_label, parse_cell_ref};

// ─────────────────────────────────────────────────────────────────────────────
// 1. R1C1 Reference Style Helpers
// ─────────────────────────────────────────────────────────────────────────────

/// Format a 0-based `(row, col)` as an absolute `R{row+1}C{col+1}` reference.
pub fn cell_ref_r1c1(row: usize, col: usize) -> String {
    format!("R{}C{}", row + 1, col + 1)
}

/// Convert A1-style cell references inside a formula into relative/absolute R1C1 notation
/// anchored at 0-based `(base_row, base_col)`.
pub fn a1_to_r1c1(formula: &str, base_row: usize, base_col: usize) -> String {
    let bytes = formula.as_bytes();
    let mut out = String::with_capacity(formula.len() + 8);
    let mut i = 0usize;
    let mut in_str = false;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if ch == '"' {
            in_str = !in_str;
            out.push(ch);
            i += 1;
            continue;
        }
        if in_str {
            out.push(ch);
            i += 1;
            continue;
        }
        let start = i;
        let abs_col = i < bytes.len() && bytes[i] == b'$';
        let mut j = i + usize::from(abs_col);
        let col_start = j;
        while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
            j += 1;
        }
        let col_end = j;
        let abs_row = j < bytes.len() && bytes[j] == b'$';
        let mut k = j + usize::from(abs_row);
        let row_start = k;
        while k < bytes.len() && bytes[k].is_ascii_digit() {
            k += 1;
        }
        let row_end = k;
        // Must look like `[($)][A-Z]{1,3}[($)][0-9]+` and not be a function call or identifier tail.
        let prev_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric() && bytes[start - 1] != b'_';
        let next_ok = row_end == bytes.len() || (!bytes[row_end].is_ascii_alphanumeric() && bytes[row_end] != b'_' && bytes[row_end] != b'(');
        if prev_ok && next_ok && col_end > col_start && col_end - col_start <= 3 && row_end > row_start {
            let token = &formula[start..row_end];
            if let Some((r, c)) = parse_cell_ref(token) {
                let r_part = if abs_row {
                    format!("R{}", r + 1)
                } else {
                    let dr = r as isize - base_row as isize;
                    if dr == 0 { "R".into() } else { format!("R[{dr}]") }
                };
                let c_part = if abs_col {
                    format!("C{}", c + 1)
                } else {
                    let dc = c as isize - base_col as isize;
                    if dc == 0 { "C".into() } else { format!("C[{dc}]") }
                };
                out.push_str(&r_part);
                out.push_str(&c_part);
                i = row_end;
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }
    out
}

/// Convert a single R1C1 token (e.g. `R2C3`, `R[-1]C[2]`, `RC`) relative to `(base_row, base_col)`
/// into an A1 reference.
pub fn parse_r1c1_ref(token: &str, base_row: usize, base_col: usize) -> Option<(usize, usize, bool, bool)> {
    let t = token.trim().to_ascii_uppercase();
    let rest = t.strip_prefix('R')?;
    let (r_str, c_str) = rest.split_once('C')?;
    let parse_axis = |s: &str, base: usize| -> Option<(usize, bool)> {
        if s.is_empty() {
            return Some((base, false));
        }
        if let Some(inner) = s.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
            let off: isize = inner.parse().ok()?;
            let idx = (base as isize).checked_add(off)?;
            if idx < 0 { None } else { Some((idx as usize, false)) }
        } else {
            let abs: usize = s.parse().ok()?;
            if abs == 0 { None } else { Some((abs - 1, true)) }
        }
    };
    let (r, abs_r) = parse_axis(r_str, base_row)?;
    let (c, abs_c) = parse_axis(c_str, base_col)?;
    Some((r, c, abs_r, abs_c))
}

// ─────────────────────────────────────────────────────────────────────────────
// 2. Multi-Dimensional PivotTable V2 + Drill-Down
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PivotMeasure {
    pub col: usize,
    pub agg: PivotAgg,
}

/// Extended PivotTable supporting multiple row fields, optional column cross-tab,
/// multiple value measures, and optional report filter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PivotSpecV2 {
    pub source: MergeRange,
    pub row_cols: Vec<usize>,
    #[serde(default)]
    pub col_field: Option<usize>,
    pub measures: Vec<PivotMeasure>,
    #[serde(default)]
    pub filter_col: Option<usize>,
    #[serde(default)]
    pub filter_value: Option<String>,
}

fn agg_values(agg: PivotAgg, vals: &[f64]) -> f64 {
    match agg {
        PivotAgg::Sum => vals.iter().sum(),
        PivotAgg::Count => vals.len() as f64,
        PivotAgg::Average => if vals.is_empty() { 0.0 } else { vals.iter().sum::<f64>() / vals.len() as f64 },
        PivotAgg::Min => vals.iter().copied().fold(f64::INFINITY, f64::min),
        PivotAgg::Max => vals.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    }
}

fn agg_label(agg: PivotAgg) -> &'static str {
    match agg {
        PivotAgg::Sum => "Sum",
        PivotAgg::Count => "Count",
        PivotAgg::Average => "Avg",
        PivotAgg::Min => "Min",
        PivotAgg::Max => "Max",
    }
}

/// Compute a multi-dimensional PivotTable `(headers, rows)` from [`PivotSpecV2`].
pub fn compute_pivot_v2(wb: &Workbook, sheet_idx: usize, spec: &PivotSpecV2) -> (Vec<String>, Vec<Vec<String>>) {
    let Some(sheet) = wb.sheets.get(sheet_idx) else {
        return (vec![], vec![]);
    };
    if spec.row_cols.is_empty() || spec.measures.is_empty() {
        return (vec![], vec![]);
    }
    let ((r0, _), (r1, _)) = spec.source;
    let (rlo, rhi) = (r0.min(r1), r0.max(r1));

    let row_key_of = |r: usize| -> String {
        spec.row_cols
            .iter()
            .map(|&c| wb.display_value(sheet_idx, r, c).trim().to_string())
            .collect::<Vec<_>>()
            .join(" / ")
    };

    let mut col_keys: BTreeSet<String> = BTreeSet::new();
    let mut data: BTreeMap<(String, String, usize), Vec<f64>> = BTreeMap::new();
    let mut row_keys: BTreeSet<String> = BTreeSet::new();

    for r in (rlo + 1)..=rhi {
        if let (Some(fc), Some(fv)) = (spec.filter_col, spec.filter_value.as_deref())
            && !fv.is_empty()
            && !fv.eq_ignore_ascii_case("(All)")
            && !wb.display_value(sheet_idx, r, fc).eq_ignore_ascii_case(fv)
        {
            continue;
        }
        let rk = row_key_of(r);
        if rk.trim().is_empty() || rk.trim().eq_ignore_ascii_case("total") {
            continue;
        }
        let ck = match spec.col_field {
            Some(cf) => {
                let v = wb.display_value(sheet_idx, r, cf).trim().to_string();
                if v.is_empty() { "(blank)".into() } else { v }
            }
            None => String::new(),
        };
        row_keys.insert(rk.clone());
        col_keys.insert(ck.clone());
        for (mi, m) in spec.measures.iter().enumerate() {
            let bucket = data.entry((rk.clone(), ck.clone(), mi)).or_default();
            if let Ok(n) = eval_workbook_cell(wb, sheet_idx, r, m.col) {
                bucket.push(n);
            } else if m.agg == PivotAgg::Count {
                bucket.push(1.0);
            }
        }
    }

    let row_hdr = spec
        .row_cols
        .iter()
        .map(|&c| {
            let h = sheet.get_raw(rlo, c);
            if h.is_empty() { col_label(c) } else { h.to_string() }
        })
        .collect::<Vec<_>>()
        .join(" / ");
    let mut headers = vec![row_hdr];
    let cks: Vec<String> = if col_keys.is_empty() { vec![String::new()] } else { col_keys.into_iter().collect() };
    for ck in &cks {
        for m in &spec.measures {
            let vh = sheet.get_raw(rlo, m.col);
            let name = if vh.is_empty() { col_label(m.col) } else { vh.to_string() };
            if ck.is_empty() {
                headers.push(format!("{} of {name}", agg_label(m.agg)));
            } else {
                headers.push(format!("{ck} · {} of {name}", agg_label(m.agg)));
            }
        }
    }

    let mut rows = Vec::with_capacity(row_keys.len() + 1);
    for rk in &row_keys {
        let mut line = vec![rk.clone()];
        for ck in &cks {
            for (mi, m) in spec.measures.iter().enumerate() {
                let vals = data.get(&(rk.clone(), ck.clone(), mi)).map(Vec::as_slice).unwrap_or(&[]);
                let v = if vals.is_empty() { 0.0 } else { agg_values(m.agg, vals) };
                line.push(if m.agg == PivotAgg::Count { format!("{v:.0}") } else { format!("{v:.2}") });
            }
        }
        rows.push(line);
    }
    if !rows.is_empty() {
        let mut total_row = vec!["Grand Total".into()];
        for ck in &cks {
            for (mi, m) in spec.measures.iter().enumerate() {
                let mut all = Vec::new();
                for rk in &row_keys {
                    if let Some(vs) = data.get(&(rk.clone(), ck.clone(), mi)) {
                        all.extend_from_slice(vs);
                    }
                }
                let v = if all.is_empty() { 0.0 } else { agg_values(m.agg, &all) };
                total_row.push(if m.agg == PivotAgg::Count { format!("{v:.0}") } else { format!("{v:.2}") });
            }
        }
        rows.push(total_row);
    }
    (headers, rows)
}

/// Drill down: return the 0-based source row indices matching `row_key` (and optional `col_key`).
pub fn pivot_drill_down(
    wb: &Workbook,
    sheet_idx: usize,
    spec: &PivotSpecV2,
    row_key: &str,
    col_key: Option<&str>,
) -> Vec<usize> {
    let ((r0, _), (r1, _)) = spec.source;
    let (rlo, rhi) = (r0.min(r1), r0.max(r1));
    let mut out = Vec::new();
    for r in (rlo + 1)..=rhi {
        let rk = spec
            .row_cols
            .iter()
            .map(|&c| wb.display_value(sheet_idx, r, c).trim().to_string())
            .collect::<Vec<_>>()
            .join(" / ");
        if rk != row_key {
            continue;
        }
        if let (Some(cf), Some(want)) = (spec.col_field, col_key)
            && !wb.display_value(sheet_idx, r, cf).trim().eq_ignore_ascii_case(want)
        {
            continue;
        }
        out.push(r);
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────────
// 3. Analysis ToolPak Basics
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct DescriptiveStats {
    pub count: usize,
    pub sum: f64,
    pub mean: f64,
    pub median: f64,
    pub std_dev: f64,
    pub variance: f64,
    pub std_error: f64,
    pub min: f64,
    pub max: f64,
    pub range: f64,
}

pub fn toolpak_descriptive_stats(values: &[f64]) -> Option<DescriptiveStats> {
    if values.is_empty() {
        return None;
    }
    let count = values.len();
    let sum: f64 = values.iter().sum();
    let mean = sum / count as f64;
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = if count % 2 == 1 {
        sorted[count / 2]
    } else {
        (sorted[count / 2 - 1] + sorted[count / 2]) * 0.5
    };
    let variance = if count > 1 {
        values.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (count - 1) as f64
    } else {
        0.0
    };
    let std_dev = variance.sqrt();
    let std_error = std_dev / (count as f64).sqrt();
    let min = sorted[0];
    let max = sorted[count - 1];
    Some(DescriptiveStats {
        count,
        sum,
        mean,
        median,
        std_dev,
        variance,
        std_error,
        min,
        max,
        range: max - min,
    })
}

pub fn pearson_correlation(xs: &[f64], ys: &[f64]) -> Option<f64> {
    let n = xs.len().min(ys.len());
    if n < 2 {
        return None;
    }
    let mx: f64 = xs[..n].iter().sum::<f64>() / n as f64;
    let my: f64 = ys[..n].iter().sum::<f64>() / n as f64;
    let mut num = 0.0;
    let mut dx = 0.0;
    let mut dy = 0.0;
    for i in 0..n {
        let a = xs[i] - mx;
        let b = ys[i] - my;
        num += a * b;
        dx += a * a;
        dy += b * b;
    }
    let denom = (dx * dy).sqrt();
    if denom.abs() < 1e-15 { None } else { Some(num / denom) }
}

pub fn toolpak_correlation_matrix(columns: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let k = columns.len();
    let mut m = vec![vec![0.0; k]; k];
    for i in 0..k {
        for j in 0..k {
            m[i][j] = if i == j {
                1.0
            } else {
                pearson_correlation(&columns[i], &columns[j]).unwrap_or(0.0)
            };
        }
    }
    m
}

pub fn toolpak_moving_average(values: &[f64], window: usize) -> Vec<Option<f64>> {
    let w = window.max(1);
    values
        .iter()
        .enumerate()
        .map(|(i, _)| {
            if i + 1 < w {
                None
            } else {
                Some(values[i + 1 - w..=i].iter().sum::<f64>() / w as f64)
            }
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct RegressionResult {
    pub slope: f64,
    pub intercept: f64,
    pub r_squared: f64,
}

pub fn toolpak_regression(xs: &[f64], ys: &[f64]) -> Option<RegressionResult> {
    let n = xs.len().min(ys.len());
    if n < 2 {
        return None;
    }
    let mx = xs[..n].iter().sum::<f64>() / n as f64;
    let my = ys[..n].iter().sum::<f64>() / n as f64;
    let mut sxx = 0.0;
    let mut sxy = 0.0;
    for i in 0..n {
        let a = xs[i] - mx;
        sxx += a * a;
        sxy += a * (ys[i] - my);
    }
    if sxx.abs() < 1e-15 {
        return None;
    }
    let slope = sxy / sxx;
    let intercept = my - slope * mx;
    let r = pearson_correlation(xs, ys).unwrap_or(0.0);
    Some(RegressionResult {
        slope,
        intercept,
        r_squared: r * r,
    })
}

// ─────────────────────────────────────────────────────────────────────────────
// 4. Bounded Solver (Maximize / Minimize / Target Value)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolverGoal {
    Maximize,
    Minimize,
    TargetValue,
}

/// Bounded 1D Solver extending Goal Seek: searches `[min_bound, max_bound]` using coarse grid +
/// golden-section refinement to Maximize, Minimize, or match a Target Value.
pub fn solver_optimize(
    wb: &mut Workbook,
    sheet_idx: usize,
    target_cell: (usize, usize),
    goal: SolverGoal,
    target_value: f64,
    changing_cell: (usize, usize),
    min_bound: f64,
    max_bound: f64,
) -> Result<(f64, f64), String> {
    if !min_bound.is_finite() || !max_bound.is_finite() || max_bound <= min_bound {
        return Err("Bounds must be finite with max > min.".into());
    }
    let mut trial = wb.clone();
    let score_at = |t: &mut Workbook, x: f64| -> Result<(f64, f64), String> {
        let s = t.sheets.get_mut(sheet_idx).ok_or("Invalid sheet index")?;
        s.set_raw(changing_cell.0, changing_cell.1, format!("{x:.8}"));
        let y = eval_workbook_cell(t, sheet_idx, target_cell.0, target_cell.1)?;
        if !y.is_finite() {
            return Err("Target formula evaluated to non-finite value".into());
        }
        let loss = match goal {
            SolverGoal::Maximize => -y,
            SolverGoal::Minimize => y,
            SolverGoal::TargetValue => (y - target_value).abs(),
        };
        Ok((loss, y))
    };

    const STEPS: usize = 60;
    let mut best_x = min_bound;
    let (mut best_loss, mut best_y) = score_at(&mut trial, min_bound)?;
    let dx = (max_bound - min_bound) / STEPS as f64;
    for i in 1..=STEPS {
        let x = min_bound + dx * i as f64;
        if let Ok((loss, y)) = score_at(&mut trial, x)
            && loss < best_loss
        {
            best_loss = loss;
            best_x = x;
            best_y = y;
        }
    }
    // Golden-section local refinement around best coarse sample.
    let mut a = (best_x - dx).max(min_bound);
    let mut b = (best_x + dx).min(max_bound);
    let phi = 0.618_033_988_749_894_9;
    for _ in 0..32 {
        let c = b - phi * (b - a);
        let d = a + phi * (b - a);
        let fc = score_at(&mut trial, c).map(|v| v.0).unwrap_or(f64::INFINITY);
        let fd = score_at(&mut trial, d).map(|v| v.0).unwrap_or(f64::INFINITY);
        if fc < fd {
            b = d;
        } else {
            a = c;
        }
    }
    let final_x = (a + b) * 0.5;
    let (_, final_y) = score_at(&mut trial, final_x)?;
    if let Ok((l, y)) = score_at(&mut trial, final_x)
        && l <= best_loss
    {
        best_x = final_x;
        best_y = y;
    } else {
        let _ = final_y;
    }
    wb.sheets[sheet_idx].set_raw(changing_cell.0, changing_cell.1, format!("{best_x:.6}"));
    Ok((best_x, best_y))
}

// ─────────────────────────────────────────────────────────────────────────────
// 5. FX Currency Converter (Offline Reference Rates, Base = INR)
// ─────────────────────────────────────────────────────────────────────────────

pub const FX_CURRENCIES: &[(&str, f64)] = &[
    ("INR", 1.0),
    ("USD", 84.5),
    ("EUR", 91.2),
    ("GBP", 107.4),
    ("AED", 23.01),
    ("SGD", 63.1),
    ("JPY", 0.56),
    ("AUD", 54.8),
    ("CAD", 60.9),
    ("CHF", 95.8),
];

pub fn convert_currency(amount: f64, from: &str, to: &str) -> Result<f64, String> {
    let find_rate = |code: &str| {
        FX_CURRENCIES
            .iter()
            .find(|(c, _)| c.eq_ignore_ascii_case(code.trim()))
            .map(|(_, r)| *r)
            .ok_or_else(|| format!("Unsupported currency: {code}"))
    };
    let r_from = find_rate(from)?;
    let r_to = find_rate(to)?;
    Ok(amount * r_from / r_to)
}

// ─────────────────────────────────────────────────────────────────────────────
// 6. Pure-Rust HTML Table & SYLK (.slk) Export / Import
// ─────────────────────────────────────────────────────────────────────────────

fn html_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Export active sheet bounds as a clean standalone HTML table document.
pub fn export_html_table(wb: &Workbook, sheet_idx: usize) -> String {
    let Some(sheet) = wb.sheets.get(sheet_idx) else {
        return String::new();
    };
    let (max_r, max_c) = sheet
        .cells
        .keys()
        .fold((0usize, 0usize), |(mr, mc), &(r, c)| (mr.max(r), mc.max(c)));
    let mut html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title>\
         <style>table{{border-collapse:collapse;font-family:sans-serif;font-size:13px}}\
         td,th{{border:1px solid #cbd5e1;padding:4px 8px}}th{{background:#f1f5f9}}</style></head><body><table>\n",
        html_esc(&sheet.name)
    );
    for r in 0..=max_r {
        html.push_str("<tr>");
        let tag = if r == 0 { "th" } else { "td" };
        for c in 0..=max_c {
            let v = wb.display_value(sheet_idx, r, c);
            html.push_str(&format!("<{tag}>{}</{tag}>", html_esc(&v)));
        }
        html.push_str("</tr>\n");
    }
    html.push_str("</table></body></html>\n");
    html
}

/// Export sheet cells as Excel SYLK (`.slk`) format.
pub fn export_sylk(wb: &Workbook, sheet_idx: usize) -> String {
    let Some(sheet) = wb.sheets.get(sheet_idx) else {
        return "ID;PBHARATCALC\nE\n".into();
    };
    let mut out = String::from("ID;PBHARATCALC\n");
    for (&(r, c), cell) in &sheet.cells {
        let raw = cell.trim();
        if raw.is_empty() {
            continue;
        }
        if let Some(f) = raw.strip_prefix('=') {
            let val = eval_workbook_cell(wb, sheet_idx, r, c).unwrap_or(0.0);
            out.push_str(&format!("C;Y{};X{};K{val};E{f}\n", r + 1, c + 1));
        } else if let Ok(n) = raw.parse::<f64>() {
            out.push_str(&format!("C;Y{};X{};K{n}\n", r + 1, c + 1));
        } else {
            let esc = raw.replace(';', ";;");
            out.push_str(&format!("C;Y{};X{};K\"{esc}\"\n", r + 1, c + 1));
        }
    }
    out.push_str("E\n");
    out
}

/// Import a basic SYLK (`.slk`) file into a 2D map of `(row, col) -> raw`.
pub fn import_sylk(content: &str) -> BTreeMap<(usize, usize), String> {
    let mut out = BTreeMap::new();
    let mut cur_r = 0usize;
    let mut cur_c = 0usize;
    for line in content.lines() {
        let Some(rest) = line.strip_prefix("C;") else { continue };
        let mut expr: Option<String> = None;
        let mut val: Option<String> = None;
        for part in rest.split(';') {
            if let Some(ys) = part.strip_prefix('Y') {
                if let Ok(y) = ys.parse::<usize>()
                    && y > 0
                {
                    cur_r = y - 1;
                }
            } else if let Some(xs) = part.strip_prefix('X') {
                if let Ok(x) = xs.parse::<usize>()
                    && x > 0
                {
                    cur_c = x - 1;
                }
            } else if let Some(es) = part.strip_prefix('E') {
                expr = Some(format!("={es}"));
            } else if let Some(ks) = part.strip_prefix('K') {
                let s = ks.strip_prefix('"').and_then(|q| q.strip_suffix('"')).unwrap_or(ks);
                val = Some(s.to_string());
            }
        }
        if let Some(raw) = expr.or(val) {
            out.insert((cur_r, cur_c), raw);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Sheet;

    #[test]
    fn r1c1_conversion_round_trips() {
        assert_eq!(cell_ref_r1c1(0, 0), "R1C1");
        assert_eq!(a1_to_r1c1("=SUM(A1:A3)+$C$1+B2", 1, 1), "=SUM(R[-1]C[-1]:R[1]C[-1])+R1C3+RC");
        assert_eq!(parse_r1c1_ref("R[-1]C[2]", 3, 1), Some((2, 3, false, false)));
        assert_eq!(parse_r1c1_ref("R5C2", 0, 0), Some((4, 1, true, true)));
    }

    #[test]
    fn pivot_v2_cross_tab_and_drill_down() {
        let mut s = Sheet::new("Sales");
        let rows = [
            ["Region", "Product", "Qty", "Rev"],
            ["North", "A", "2", "100"],
            ["North", "B", "1", "50"],
            ["South", "A", "3", "150"],
            ["North", "A", "4", "200"],
        ];
        for (r, row) in rows.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                s.set_raw(r, c, *v);
            }
        }
        let wb = Workbook { title: "T".into(), sheets: vec![s], active_sheet: 0, vba_project_bin: None, vba_modules: vec![] };
        let spec = PivotSpecV2 {
            source: ((0, 0), (4, 3)),
            row_cols: vec![0],
            col_field: Some(1),
            measures: vec![PivotMeasure { col: 3, agg: PivotAgg::Sum }],
            filter_col: None,
            filter_value: None,
        };
        let (hdr, body) = compute_pivot_v2(&wb, 0, &spec);
        assert_eq!(hdr.len(), 3); // Region, A, B
        assert_eq!(body[0][0], "North");
        assert_eq!(body[0][1], "300.00");
        assert_eq!(body[0][2], "50.00");
        assert_eq!(pivot_drill_down(&wb, 0, &spec, "North", Some("A")), vec![1, 4]);
    }

    #[test]
    fn toolpak_stats_regression_and_solver() {
        let st = toolpak_descriptive_stats(&[10.0, 20.0, 30.0, 40.0]).unwrap();
        assert!((st.mean - 25.0).abs() < 1e-9);
        assert!((st.median - 25.0).abs() < 1e-9);
        assert!((st.range - 30.0).abs() < 1e-9);

        let reg = toolpak_regression(&[1.0, 2.0, 3.0, 4.0], &[3.0, 5.0, 7.0, 9.0]).unwrap();
        assert!((reg.slope - 2.0).abs() < 1e-9);
        assert!((reg.intercept - 1.0).abs() < 1e-9);
        assert!((reg.r_squared - 1.0).abs() < 1e-9);

        let ma = toolpak_moving_average(&[10.0, 20.0, 30.0, 40.0], 2);
        assert_eq!(ma[0], None);
        assert!((ma[1].unwrap() - 15.0).abs() < 1e-9);
        assert!((ma[3].unwrap() - 35.0).abs() < 1e-9);

        // Solver: maximize f(x) = 10 - (x - 4)^2 on [0, 10] -> x=4, y=10
        let mut s = Sheet::new("Opt");
        s.set_raw(0, 0, "0");
        s.set_raw(1, 0, "=10-(A1-4)^2");
        let mut wb = Workbook { title: "S".into(), sheets: vec![s], active_sheet: 0, vba_project_bin: None, vba_modules: vec![] };
        let (x, y) = solver_optimize(&mut wb, 0, (1, 0), SolverGoal::Maximize, 0.0, (0, 0), 0.0, 10.0).unwrap();
        assert!((x - 4.0).abs() < 0.05, "expected x≈4, got {x}");
        assert!((y - 10.0).abs() < 0.05, "expected y≈10, got {y}");
    }

    #[test]
    fn fx_html_and_sylk_round_trip() {
        let usd = convert_currency(845.0, "INR", "USD").unwrap();
        assert!((usd - 10.0).abs() < 1e-6);

        let mut s = Sheet::new("Data");
        s.set_raw(0, 0, "Item");
        s.set_raw(0, 1, "Val");
        s.set_raw(1, 0, "Pen");
        s.set_raw(1, 1, "42");
        let wb = Workbook { title: "D".into(), sheets: vec![s], active_sheet: 0, vba_project_bin: None, vba_modules: vec![] };
        let html = export_html_table(&wb, 0);
        assert!(html.contains("<table>") && html.contains("<th>Item</th>") && html.contains("<td>42</td>"));

        let slk = export_sylk(&wb, 0);
        let parsed = import_sylk(&slk);
        assert_eq!(parsed.get(&(0, 0)).map(String::as_str), Some("Item"));
        assert_eq!(parsed.get(&(1, 1)).map(String::as_str), Some("42"));
    }
}
