//! **Excel 2007 Power Tools Modal** for Bharat Calc:
//! - **Analysis ToolPak** (Descriptive Statistics, Correlation Matrix, Moving Average, Linear Regression)
//!   with Input Range, real **Output Range** / **New Sheet** workbook writing, and live table/heatmap preview
//! - **Bounded Solver** (Maximize / Minimize / Value Of) with live iteration trace, convergence sparkline,
//!   integer option, **Keep Solver Solution** / **Restore Original Values**
//! - **FX Currency Converter** (10 currencies centered on INR/USD/EUR/GBP) with cross-rate matrix & formula insert
//! - **Multi-Dimensional PivotTable V2** (2 row fields, column cross-tab, report filter, drill-down preview,
//!   **Place on New Sheet** / **Write Summary to Range**) + **HTML / SYLK (.slk) Export & Import**

use std::collections::BTreeSet;

use bharat_calc::{
    FX_CURRENCIES, MergeRange, PivotAgg, PivotMeasure, PivotSpecV2, Sheet, SolverGoal, Workbook,
    col_label, compute_pivot_v2, convert_currency, eval_workbook_cell, export_html_table,
    export_sylk, import_sylk, parse_cell_ref, pivot_drill_down, solver_optimize,
    toolpak_correlation_matrix, toolpak_descriptive_stats, toolpak_moving_average,
    toolpak_regression,
};
use bharat_design::{Palette, accent_button, section_header};
use egui::{
    Align2, Color32, CornerRadius, Key, Pos2, RichText, ScrollArea, Stroke, StrokeKind, TextEdit,
    Vec2,
};

#[derive(Clone, Debug)]
pub struct SolverTraceStep {
    pub iter: usize,
    pub phase: &'static str,
    pub x: f64,
    pub y: f64,
    pub loss: f64,
}

#[derive(Clone, Debug)]
pub struct ToolPakState {
    pub open: bool,
    pub tab: u8, // 0=Stats, 1=Solver, 2=FX, 3=Pivot V2 & Export
    // Stats (Analysis ToolPak)
    pub ma_window: usize,
    pub stats_output: String,
    pub stats_tool: usize, // 0=Descriptive, 1=Correlation Matrix, 2=Moving Average, 3=Regression
    pub stats_input_range: String,
    pub stats_has_headers: bool,
    pub stats_out_mode: usize, // 0=Preview only, 1=Output Range, 2=New Worksheet
    pub stats_out_range: String,
    pub stats_reg_x_offset: usize,
    pub stats_reg_y_offset: usize,
    pub stats_headers: Vec<String>,
    pub stats_rows: Vec<Vec<String>>,
    pub stats_corr_matrix: Vec<Vec<f64>>,
    pub stats_feedback: String,
    // Solver
    pub sol_target: String,
    pub sol_change: String,
    pub sol_goal: usize, // 0=Max, 1=Min, 2=Target
    pub sol_val: String,
    pub sol_min: String,
    pub sol_max: String,
    pub sol_integer: bool,
    pub sol_coarse_steps: usize,
    pub sol_refine_iters: usize,
    pub sol_show_options: bool,
    pub sol_feedback: String,
    pub sol_trace: Vec<SolverTraceStep>,
    pub sol_orig_raw: Option<String>,
    pub sol_orig_y: Option<f64>,
    pub sol_pending: Option<((usize, usize), (usize, usize), f64, f64)>, // (target, change, best_x, best_y)
    // FX
    pub fx_amount: String,
    pub fx_from: usize,
    pub fx_to: usize,
    pub fx_as_formula: bool,
    pub fx_feedback: String,
    // Pivot V2
    pub pv_source_range: String,
    pub pv_row1: usize,
    pub pv_row2_enabled: bool,
    pub pv_row2: usize,
    pub pv_col_enabled: bool,
    pub pv_col: usize,
    pub pv_val_col: usize,
    pub pv_agg: usize,
    pub pv_filter_enabled: bool,
    pub pv_filter_col: usize,
    pub pv_filter_val: String,
    pub pv_dest_mode: usize, // 0=New Sheet, 1=Write Summary to Range
    pub pv_dest_cell: String,
    pub pv_drill_row_key: String,
    pub pv_drill_col_key: String,
    pub pv_feedback: String,
}

impl Default for ToolPakState {
    fn default() -> Self {
        Self {
            open: false,
            tab: 0,
            ma_window: 3,
            stats_output: String::new(),
            stats_tool: 0,
            stats_input_range: String::new(),
            stats_has_headers: true,
            stats_out_mode: 0,
            stats_out_range: String::new(),
            stats_reg_x_offset: 0,
            stats_reg_y_offset: 1,
            stats_headers: Vec::new(),
            stats_rows: Vec::new(),
            stats_corr_matrix: Vec::new(),
            stats_feedback: String::new(),
            sol_target: "B2".into(),
            sol_change: "A2".into(),
            sol_goal: 0,
            sol_val: "0".into(),
            sol_min: "0".into(),
            sol_max: "100".into(),
            sol_integer: false,
            sol_coarse_steps: 60,
            sol_refine_iters: 32,
            sol_show_options: false,
            sol_feedback: String::new(),
            sol_trace: Vec::new(),
            sol_orig_raw: None,
            sol_orig_y: None,
            sol_pending: None,
            fx_amount: "1000".into(),
            fx_from: 1, // USD
            fx_to: 0,   // INR
            fx_as_formula: false,
            fx_feedback: String::new(),
            pv_source_range: String::new(),
            pv_row1: 0,
            pv_row2_enabled: false,
            pv_row2: 1,
            pv_col_enabled: false,
            pv_col: 1,
            pv_val_col: 2,
            pv_agg: 0,
            pv_filter_enabled: false,
            pv_filter_col: 0,
            pv_filter_val: "(All)".into(),
            pv_dest_mode: 0,
            pv_dest_cell: String::new(),
            pv_drill_row_key: String::new(),
            pv_drill_col_key: "(All)".into(),
            pv_feedback: String::new(),
        }
    }
}

fn format_range_a1(range: MergeRange) -> String {
    let ((r0, c0), (r1, c1)) = range;
    format!(
        "{}{}:{}{}",
        col_label(c0.min(c1)),
        r0.min(r1) + 1,
        col_label(c0.max(c1)),
        r0.max(r1) + 1
    )
}

fn parse_range_a1(text: &str) -> Option<MergeRange> {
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

fn accent_green(pal: &Palette) -> Color32 {
    if pal.is_dark {
        Color32::from_rgb(0x34, 0xD3, 0x99)
    } else {
        Color32::from_rgb(0x10, 0x7C, 0x41)
    }
}

fn panel_bg(pal: &Palette) -> Color32 {
    if pal.is_dark {
        pal.card_alt
    } else {
        Color32::from_rgb(0xF8, 0xFA, 0xFC)
    }
}

fn extract_numbers(wb: &Workbook, si: usize, range: MergeRange) -> Vec<f64> {
    let ((r0, c0), (r1, c1)) = range;
    let mut vals = Vec::new();
    for r in r0.min(r1)..=r0.max(r1) {
        for c in c0.min(c1)..=c0.max(c1) {
            if let Ok(n) = eval_workbook_cell(wb, si, r, c)
                && n.is_finite()
            {
                vals.push(n);
            }
        }
    }
    vals
}

fn extract_column_series(
    wb: &Workbook,
    si: usize,
    range: MergeRange,
    has_headers: bool,
) -> (Vec<String>, Vec<Vec<f64>>) {
    let ((r0, c0), (r1, c1)) = range;
    let (rlo, rhi) = (r0.min(r1), r0.max(r1));
    let (clo, chi) = (c0.min(c1), c0.max(c1));
    let data_start = if has_headers && rhi > rlo { rlo + 1 } else { rlo };
    let mut labels = Vec::new();
    let mut cols = Vec::new();
    for c in clo..=chi {
        let lbl = if has_headers {
            let h = wb.sheets[si].get_raw(rlo, c).trim();
            if h.is_empty() { col_label(c) } else { h.to_string() }
        } else {
            col_label(c)
        };
        let mut vals = Vec::new();
        for r in data_start..=rhi {
            if let Ok(n) = eval_workbook_cell(wb, si, r, c)
                && n.is_finite()
            {
                vals.push(n);
            }
        }
        labels.push(lbl);
        cols.push(vals);
    }
    (labels, cols)
}

fn write_table_to_sheet(
    sheet: &mut Sheet,
    start: (usize, usize),
    headers: &[String],
    rows: &[Vec<String>],
) -> usize {
    let (r0, c0) = start;
    let mut written = 0usize;
    for (ci, h) in headers.iter().enumerate() {
        sheet.set_raw(r0, c0 + ci, h);
        written += 1;
    }
    for (ri, row) in rows.iter().enumerate() {
        for (ci, val) in row.iter().enumerate() {
            sheet.set_raw(r0 + 1 + ri, c0 + ci, val);
            written += 1;
        }
    }
    written
}

fn build_toolpak_result(
    wb: &Workbook,
    si: usize,
    range: MergeRange,
    st: &ToolPakState,
) -> Result<(Vec<String>, Vec<Vec<String>>, Vec<Vec<f64>>, String), String> {
    match st.stats_tool {
        0 => {
            let vals = extract_numbers(wb, si, range);
            let d = toolpak_descriptive_stats(&vals)
                .ok_or_else(|| "Select a range containing numeric values.".to_string())?;
            let headers = vec!["Statistic".into(), "Value".into()];
            let rows = vec![
                vec!["Count".into(), format!("{}", d.count)],
                vec!["Sum".into(), format!("{:.4}", d.sum)],
                vec!["Mean".into(), format!("{:.4}", d.mean)],
                vec!["Median".into(), format!("{:.4}", d.median)],
                vec!["Sample Std Dev".into(), format!("{:.4}", d.std_dev)],
                vec!["Sample Variance".into(), format!("{:.4}", d.variance)],
                vec!["Standard Error".into(), format!("{:.4}", d.std_error)],
                vec!["Minimum".into(), format!("{:.4}", d.min)],
                vec!["Maximum".into(), format!("{:.4}", d.max)],
                vec!["Range".into(), format!("{:.4}", d.range)],
            ];
            let text = rows
                .iter()
                .map(|r| format!("{}: {}", r[0], r[1]))
                .collect::<Vec<_>>()
                .join("\n");
            Ok((headers, rows, Vec::new(), text))
        }
        1 => {
            let (labels, cols) = extract_column_series(wb, si, range, st.stats_has_headers);
            let valid_pairs: Vec<(String, Vec<f64>)> = labels
                .into_iter()
                .zip(cols)
                .filter(|(_, v)| v.len() >= 2)
                .collect();
            if valid_pairs.len() < 2 {
                return Err(
                    "Need at least 2 numeric columns with ≥2 values each for a Correlation Matrix."
                        .into(),
                );
            }
            let names: Vec<String> = valid_pairs.iter().map(|(l, _)| l.clone()).collect();
            let series: Vec<Vec<f64>> = valid_pairs.into_iter().map(|(_, v)| v).collect();
            let mat = toolpak_correlation_matrix(&series);
            let mut headers = vec!["Variable".into()];
            headers.extend(names.iter().cloned());
            let mut rows = Vec::with_capacity(names.len());
            let mut lines = vec![headers.join("\t")];
            for (i, name) in names.iter().enumerate() {
                let mut row = vec![name.clone()];
                for &v in &mat[i] {
                    row.push(format!("{v:.4}"));
                }
                lines.push(row.join("\t"));
                rows.push(row);
            }
            Ok((headers, rows, mat, lines.join("\n")))
        }
        2 => {
            let vals = extract_numbers(wb, si, range);
            if vals.is_empty() {
                return Err("Select numeric cells for Moving Average.".into());
            }
            let w = st.ma_window.max(2);
            let ma = toolpak_moving_average(&vals, w);
            let headers = vec![
                "Period".into(),
                "Actual".into(),
                format!("MA({w})"),
                "Residual".into(),
            ];
            let mut rows = Vec::with_capacity(vals.len());
            let mut lines = vec![format!("Moving Average (interval={w}):")];
            for (i, (&actual, avg)) in vals.iter().zip(ma.iter()).enumerate() {
                let (ma_s, res_s) = match avg {
                    Some(n) => (format!("{n:.4}"), format!("{:.4}", actual - n)),
                    None => ("#N/A".into(), "".into()),
                };
                lines.push(format!("#{}: actual={actual:.4} ma={ma_s}", i + 1));
                rows.push(vec![format!("{}", i + 1), format!("{actual:.4}"), ma_s, res_s]);
            }
            Ok((headers, rows, Vec::new(), lines.join("\n")))
        }
        _ => {
            let ((r0, c0), (r1, c1)) = range;
            let (rlo, rhi) = (r0.min(r1), r0.max(r1));
            let (clo, chi) = (c0.min(c1), c0.max(c1));
            let ncols = chi.saturating_sub(clo) + 1;
            if ncols < 2 {
                return Err("Select at least 2 columns for Linear Regression (X and Y).".into());
            }
            let cx = clo + st.stats_reg_x_offset.min(ncols - 1);
            let cy = clo + st.stats_reg_y_offset.min(ncols - 1);
            if cx == cy {
                return Err("X and Y columns must be different.".into());
            }
            let data_start = if st.stats_has_headers && rhi > rlo { rlo + 1 } else { rlo };
            let mut xs = Vec::new();
            let mut ys = Vec::new();
            for r in data_start..=rhi {
                if let (Ok(x), Ok(y)) = (
                    eval_workbook_cell(wb, si, r, cx),
                    eval_workbook_cell(wb, si, r, cy),
                ) && x.is_finite()
                    && y.is_finite()
                {
                    xs.push(x);
                    ys.push(y);
                }
            }
            let reg = toolpak_regression(&xs, &ys)
                .ok_or_else(|| "Need at least 2 valid numeric (X, Y) pairs.".to_string())?;
            let x_name = if st.stats_has_headers && !wb.sheets[si].get_raw(rlo, cx).trim().is_empty() {
                wb.sheets[si].get_raw(rlo, cx).trim().to_string()
            } else {
                col_label(cx)
            };
            let y_name = if st.stats_has_headers && !wb.sheets[si].get_raw(rlo, cy).trim().is_empty() {
                wb.sheets[si].get_raw(rlo, cy).trim().to_string()
            } else {
                col_label(cy)
            };
            let headers = vec!["Metric".into(), "Value".into(), "Notes".into()];
            let mut rows = vec![
                vec!["X Column".into(), x_name.clone(), col_label(cx)],
                vec!["Y Column".into(), y_name.clone(), col_label(cy)],
                vec!["Observations".into(), format!("{}", xs.len()), "Valid pairs".into()],
                vec!["Slope (m)".into(), format!("{:.6}", reg.slope), "Δy / Δx".into()],
                vec!["Intercept (b)".into(), format!("{:.6}", reg.intercept), "Value at X=0".into()],
                vec!["R²".into(), format!("{:.6}", reg.r_squared), "Goodness of fit".into()],
                vec![
                    "Equation".into(),
                    format!("y = {:.4}x + {:.4}", reg.slope, reg.intercept),
                    "OLS fit".into(),
                ],
            ];
            for i in 0..xs.len().min(6) {
                let pred = reg.slope * xs[i] + reg.intercept;
                let resid = ys[i] - pred;
                rows.push(vec![
                    format!("Obs {}", i + 1),
                    format!("x={:.3} → ŷ={:.3}", xs[i], pred),
                    format!("res={resid:+.3}"),
                ]);
            }
            let text = format!(
                "Linear Regression (X={x_name}, Y={y_name}, n={})\nSlope: {:.6}\nIntercept: {:.6}\nR²: {:.6}\nEquation: y = {:.4}x + {:.4}",
                xs.len(),
                reg.slope,
                reg.intercept,
                reg.r_squared,
                reg.slope,
                reg.intercept
            );
            Ok((headers, rows, Vec::new(), text))
        }
    }
}

/// Run bounded 1D Solver on a cloned workbook, recording coarse-grid & golden-section trace steps.
/// Returns `(best_x, best_y, trace)` without mutating `wb`.
pub fn run_solver_with_trace(
    wb: &Workbook,
    sheet_idx: usize,
    target_cell: (usize, usize),
    goal: SolverGoal,
    target_value: f64,
    changing_cell: (usize, usize),
    min_bound: f64,
    max_bound: f64,
    coarse_steps: usize,
    refine_iters: usize,
    integer_only: bool,
) -> Result<(f64, f64, Vec<SolverTraceStep>), String> {
    if !min_bound.is_finite() || !max_bound.is_finite() || max_bound <= min_bound {
        return Err("Bounds must be finite with Max > Min.".into());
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

    let mut trace = Vec::new();
    let mut iter = 0usize;

    if integer_only {
        let lo = min_bound.ceil() as i64;
        let hi = max_bound.floor() as i64;
        if hi < lo {
            return Err("No integers exist inside [Min, Max].".into());
        }
        let span = (hi - lo) as usize;
        let stride = (span / coarse_steps.clamp(10, 250).max(1)).max(1);
        let mut best_x = lo as f64;
        let (mut best_loss, mut best_y) = score_at(&mut trial, best_x)?;
        trace.push(SolverTraceStep { iter, phase: "IntGrid", x: best_x, y: best_y, loss: best_loss });
        let mut cur = lo;
        while cur <= hi {
            let x = cur as f64;
            if let Ok((loss, y)) = score_at(&mut trial, x)
                && loss < best_loss
            {
                best_loss = loss;
                best_x = x;
                best_y = y;
                iter += 1;
                trace.push(SolverTraceStep { iter, phase: "IntGrid", x, y, loss });
            }
            match cur.checked_add(stride as i64) {
                Some(n) => cur = n,
                None => break,
            }
        }
        // Local neighbor search around best integer
        let base = best_x as i64;
        for d in -((stride as i64).min(20))..=((stride as i64).min(20)) {
            let cand = base + d;
            if cand < lo || cand > hi {
                continue;
            }
            let x = cand as f64;
            if let Ok((loss, y)) = score_at(&mut trial, x)
                && loss < best_loss
            {
                best_loss = loss;
                best_x = x;
                best_y = y;
                iter += 1;
                trace.push(SolverTraceStep { iter, phase: "IntLocal", x, y, loss });
            }
        }
        return Ok((best_x, best_y, trace));
    }

    let steps = coarse_steps.clamp(10, 250);
    let mut best_x = min_bound;
    let (mut best_loss, mut best_y) = score_at(&mut trial, min_bound)?;
    trace.push(SolverTraceStep { iter, phase: "Grid", x: best_x, y: best_y, loss: best_loss });
    let dx = (max_bound - min_bound) / steps as f64;
    for i in 1..=steps {
        let x = min_bound + dx * i as f64;
        if let Ok((loss, y)) = score_at(&mut trial, x)
            && loss < best_loss
        {
            best_loss = loss;
            best_x = x;
            best_y = y;
            iter += 1;
            trace.push(SolverTraceStep { iter, phase: "Grid", x, y, loss });
        }
    }

    let mut a = (best_x - dx).max(min_bound);
    let mut b = (best_x + dx).min(max_bound);
    let phi = 0.618_033_988_749_894_9;
    let refine = refine_iters.clamp(8, 80);
    for _ in 0..refine {
        let c = b - phi * (b - a);
        let d = a + phi * (b - a);
        let fc = score_at(&mut trial, c).ok();
        let fd = score_at(&mut trial, d).ok();
        let (lc, ld) = (
            fc.map(|v| v.0).unwrap_or(f64::INFINITY),
            fd.map(|v| v.0).unwrap_or(f64::INFINITY),
        );
        if lc < ld {
            b = d;
            if let Some((loss, y)) = fc
                && loss < best_loss
            {
                best_loss = loss;
                best_x = c;
                best_y = y;
                iter += 1;
                trace.push(SolverTraceStep { iter, phase: "Golden", x: c, y, loss });
            }
        } else {
            a = c;
            if let Some((loss, y)) = fd
                && loss < best_loss
            {
                best_loss = loss;
                best_x = d;
                best_y = y;
                iter += 1;
                trace.push(SolverTraceStep { iter, phase: "Golden", x: d, y, loss });
            }
        }
    }

    // Cross-check against bharat_calc::solver_optimize on an isolated clone for consistency.
    let mut verify_wb = wb.clone();
    if let Ok((vx, vy)) = solver_optimize(
        &mut verify_wb,
        sheet_idx,
        target_cell,
        goal,
        target_value,
        changing_cell,
        min_bound,
        max_bound,
    ) {
        let vloss = match goal {
            SolverGoal::Maximize => -vy,
            SolverGoal::Minimize => vy,
            SolverGoal::TargetValue => (vy - target_value).abs(),
        };
        if vloss < best_loss {
            best_x = vx;
            best_y = vy;
            iter += 1;
            trace.push(SolverTraceStep { iter, phase: "Refine", x: vx, y: vy, loss: vloss });
        }
    }

    Ok((best_x, best_y, trace))
}

fn draw_solver_sparkline(ui: &mut egui::Ui, pal: &Palette, trace: &[SolverTraceStep]) {
    let desired = Vec2::new(ui.available_width().max(180.0), 54.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let bg = panel_bg(pal);
    ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, pal.divider),
        StrokeKind::Inside,
    );
    if trace.len() < 2 {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Convergence curve (need ≥2 steps)",
            egui::FontId::proportional(10.0),
            pal.ink_muted,
        );
        return;
    }
    let min_y = trace.iter().map(|t| t.y).fold(f64::INFINITY, f64::min);
    let max_y = trace.iter().map(|t| t.y).fold(f64::NEG_INFINITY, f64::max);
    let span = (max_y - min_y).max(1e-9);
    let pad = 8.0;
    let w = (rect.width() - pad * 2.0).max(1.0);
    let h = (rect.height() - pad * 2.0).max(1.0);
    let pts: Vec<Pos2> = trace
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let tx = i as f32 / (trace.len() - 1).max(1) as f32;
            let ty = ((s.y - min_y) / span) as f32;
            Pos2::new(rect.left() + pad + tx * w, rect.bottom() - pad - ty * h)
        })
        .collect();
    let line_col = accent_green(pal);
    for seg in pts.windows(2) {
        ui.painter().line_segment([seg[0], seg[1]], Stroke::new(1.8, line_col));
    }
    if let Some(&last) = pts.last() {
        ui.painter().circle_filled(last, 3.5, line_col);
    }
    if let Some(&first) = pts.first() {
        ui.painter().circle_filled(first, 2.5, pal.ink_muted);
    }
}

fn correlation_cell_bg(pal: &Palette, r: f64) -> Color32 {
    let t = r.clamp(-1.0, 1.0) as f32;
    if pal.is_dark {
        if t >= 0.0 {
            Color32::from_rgba_unmultiplied(0x10, 0xB9, 0x81, (30.0 + 135.0 * t) as u8)
        } else {
            Color32::from_rgba_unmultiplied(0xEF, 0x44, 0x44, (30.0 + 135.0 * -t) as u8)
        }
    } else if t >= 0.0 {
        Color32::from_rgba_unmultiplied(0x10, 0x7C, 0x41, (18.0 + 115.0 * t) as u8)
    } else {
        Color32::from_rgba_unmultiplied(0xDC, 0x26, 0x26, (18.0 + 115.0 * -t) as u8)
    }
}

fn unique_column_values(wb: &Workbook, si: usize, range: MergeRange, col: usize) -> Vec<String> {
    let ((r0, _), (r1, _)) = range;
    let (rlo, rhi) = (r0.min(r1), r0.max(r1));
    let mut set = BTreeSet::new();
    for r in (rlo + 1)..=rhi {
        let v = wb.display_value(si, r, col).trim().to_string();
        if !v.is_empty() && !v.eq_ignore_ascii_case("total") {
            set.insert(v);
        }
    }
    set.into_iter().collect()
}

pub fn show_toolpak_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut ToolPakState,
    wb: &mut Workbook,
    si: usize,
    sel_range: MergeRange,
    active_cell: (usize, usize),
) -> Option<String> {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        st.open = false;
        return None;
    }

    // Seed range inputs lazily if blank so opening the dialog feels immediate.
    if st.stats_input_range.trim().is_empty() {
        st.stats_input_range = format_range_a1(sel_range);
    }
    if st.stats_out_range.trim().is_empty() {
        let c_next = (sel_range.0.1.max(sel_range.1.1) + 2).min(25);
        st.stats_out_range = format!("{}{}", col_label(c_next), sel_range.0.0.min(sel_range.1.0) + 1);
    }
    if st.pv_source_range.trim().is_empty() {
        st.pv_source_range = format_range_a1(sel_range);
    }
    if st.pv_dest_cell.trim().is_empty() {
        st.pv_dest_cell = format!("{}{}", col_label(active_cell.1), active_cell.0 + 1);
    }

    let mut status = None;
    let mut open = st.open;

    egui::Window::new("Excel 2007 Analysis Tools")
        .id(egui::Id::unique("bo-calc-toolpak"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(640.0)
        .default_height(510.0)
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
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
                }),
        )
        .show(ctx, |ui| {
            section_header(
                ui,
                "Bharat Calc Analysis Suite",
                "ToolPak · Solver · FX Converter · Pivot V2 · SYLK/HTML",
                pal,
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut st.tab, 0, "Analysis ToolPak");
                ui.selectable_value(&mut st.tab, 1, "Solver");
                ui.selectable_value(&mut st.tab, 2, "FX Converter");
                ui.selectable_value(&mut st.tab, 3, "Pivot V2 & Export");
            });
            ui.separator();

            ScrollArea::vertical()
                .id_salt("bo-toolpak-scroll")
                .max_height(400.0)
                .show(ui, |ui| match st.tab {
                    0 => show_toolpak_tab(ui, pal, st, wb, si, sel_range, &mut status),
                    1 => show_solver_tab(ui, pal, st, wb, si, &mut status),
                    2 => show_fx_tab(ui, pal, st, wb, si, active_cell, &mut status),
                    _ => show_pivot_tab(ui, pal, st, wb, si, sel_range, active_cell, &mut status),
                });
        });

    st.open = open;
    status
}

fn show_toolpak_tab(
    ui: &mut egui::Ui,
    pal: &Palette,
    st: &mut ToolPakState,
    wb: &mut Workbook,
    si: usize,
    sel_range: MergeRange,
    status: &mut Option<String>,
) {
    ui.horizontal_wrapped(|ui| {
        for (idx, lbl) in [
            (0usize, "Descriptive Stats"),
            (1, "Correlation Matrix"),
            (2, "Moving Average"),
            (3, "Linear Regression"),
        ] {
            ui.selectable_value(&mut st.stats_tool, idx, lbl);
        }
    });
    ui.add_space(4.0);

    let parsed_in = parse_range_a1(&st.stats_input_range);
    egui::Grid::new("bo-tp-input-grid")
        .num_columns(2)
        .spacing([8.0, 5.0])
        .show(ui, |ui| {
            ui.label("Input Range:");
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut st.stats_input_range)
                        .hint_text("e.g. A1:D10")
                        .desired_width(130.0),
                );
                if ui.small_button("Use Selection").clicked() {
                    st.stats_input_range = format_range_a1(sel_range);
                }
                ui.checkbox(&mut st.stats_has_headers, "Labels in first row");
            });
            ui.end_row();

            if st.stats_tool == 2 {
                ui.label("Interval (window):");
                ui.add(egui::DragValue::new(&mut st.ma_window).range(2..=30));
                ui.end_row();
            }

            if st.stats_tool == 3
                && let Some(rng) = parsed_in
            {
                let (clo, chi) = (rng.0.1.min(rng.1.1), rng.0.1.max(rng.1.1));
                let rlo = rng.0.0.min(rng.1.0);
                let ncols = chi.saturating_sub(clo) + 1;
                if st.stats_reg_x_offset >= ncols {
                    st.stats_reg_x_offset = 0;
                }
                if st.stats_reg_y_offset >= ncols {
                    st.stats_reg_y_offset = ncols.saturating_sub(1);
                }
                let col_lbl = |off: usize| -> String {
                    let c = clo + off;
                    let h = if st.stats_has_headers {
                        wb.sheets[si].get_raw(rlo, c).trim()
                    } else {
                        ""
                    };
                    if h.is_empty() {
                        col_label(c)
                    } else {
                        format!("{} ({h})", col_label(c))
                    }
                };
                ui.label("Regression columns:");
                ui.horizontal(|ui| {
                    ui.label("X:");
                    egui::ComboBox::from_id_salt("bo-tp-reg-x")
                        .selected_text(col_lbl(st.stats_reg_x_offset))
                        .show_ui(ui, |ui| {
                            for o in 0..ncols {
                                ui.selectable_value(&mut st.stats_reg_x_offset, o, col_lbl(o));
                            }
                        });
                    ui.label("Y:");
                    egui::ComboBox::from_id_salt("bo-tp-reg-y")
                        .selected_text(col_lbl(st.stats_reg_y_offset))
                        .show_ui(ui, |ui| {
                            for o in 0..ncols {
                                ui.selectable_value(&mut st.stats_reg_y_offset, o, col_lbl(o));
                            }
                        });
                });
                ui.end_row();
            }

            ui.label("Output Options:");
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut st.stats_out_mode, 0, "Preview only");
                ui.radio_value(&mut st.stats_out_mode, 1, "Output Range:");
                if st.stats_out_mode == 1 {
                    ui.add(
                        TextEdit::singleline(&mut st.stats_out_range)
                            .hint_text("F1")
                            .desired_width(68.0),
                    );
                }
                ui.radio_value(&mut st.stats_out_mode, 2, "New Worksheet");
            });
            ui.end_row();
        });

    if parsed_in.is_none() {
        ui.label(
            RichText::new("Enter a valid Input Range (e.g. A1:C10).")
                .size(10.5)
                .color(pal.danger),
        );
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if accent_button(ui, "Run Analysis", pal) {
            match parsed_in {
                None => st.stats_feedback = "Invalid Input Range.".into(),
                Some(rng) => match build_toolpak_result(wb, si, rng, st) {
                    Ok((hdrs, rows, mat, text)) => {
                        st.stats_headers = hdrs.clone();
                        st.stats_rows = rows.clone();
                        st.stats_corr_matrix = mat;
                        st.stats_output = text;
                        let tool_name = match st.stats_tool {
                            0 => "Stats",
                            1 => "Corr",
                            2 => "MA",
                            _ => "Regr",
                        };
                        match st.stats_out_mode {
                            1 => match parse_cell_ref(st.stats_out_range.trim()) {
                                Some(dst) => {
                                    let n = write_table_to_sheet(&mut wb.sheets[si], dst, &hdrs, &rows);
                                    let m = format!(
                                        "Wrote {tool_name} results ({n} cells) to {}{}",
                                        col_label(dst.1),
                                        dst.0 + 1
                                    );
                                    st.stats_feedback = m.clone();
                                    *status = Some(m);
                                }
                                None => st.stats_feedback = "Invalid Output Range cell (e.g. F1).".into(),
                            },
                            2 => {
                                let name = format!("{tool_name}_{}", wb.sheets.len() + 1);
                                let mut ns = Sheet::new(name.clone());
                                write_table_to_sheet(&mut ns, (0, 0), &hdrs, &rows);
                                wb.sheets.push(ns);
                                wb.active_sheet = wb.sheets.len() - 1;
                                let m = format!("Created sheet \"{name}\" with {tool_name} output.");
                                st.stats_feedback = m.clone();
                                *status = Some(m);
                            }
                            _ => {
                                st.stats_feedback =
                                    format!("Preview ready ({} row(s)). Choose Output Range or New Worksheet to write.", rows.len());
                            }
                        }
                    }
                    Err(e) => {
                        st.stats_headers.clear();
                        st.stats_rows.clear();
                        st.stats_corr_matrix.clear();
                        st.stats_output.clear();
                        st.stats_feedback = e;
                    }
                },
            }
        }
        if !st.stats_rows.is_empty() && st.stats_out_mode == 0 && ui.button("Write to Output Cell").clicked()
            && let Some(dst) = parse_cell_ref(st.stats_out_range.trim())
        {
            let n = write_table_to_sheet(&mut wb.sheets[si], dst, &st.stats_headers, &st.stats_rows);
            let m = format!("Wrote {n} cell(s) to {}{}", col_label(dst.1), dst.0 + 1);
            st.stats_feedback = m.clone();
            *status = Some(m);
        }
        if !st.stats_output.is_empty() && ui.small_button("Copy Text").clicked() {
            ui.ctx().copy_text(st.stats_output.clone());
            st.stats_feedback = "Copied results to clipboard.".into();
        }
    });

    if !st.stats_feedback.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new(&st.stats_feedback).size(10.8).color(pal.ink_muted));
    }

    if !st.stats_rows.is_empty() {
        ui.add_space(6.0);
        egui::Frame::NONE
            .fill(panel_bg(pal))
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ScrollArea::both()
                    .id_salt("bo-tp-preview-grid")
                    .max_height(195.0)
                    .show(ui, |ui| {
                        egui::Grid::new("bo-tp-table")
                            .striped(true)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                for h in &st.stats_headers {
                                    ui.label(RichText::new(h).strong().size(11.0).color(accent_green(pal)));
                                }
                                ui.end_row();
                                let is_corr = !st.stats_corr_matrix.is_empty();
                                for (ri, row) in st.stats_rows.iter().enumerate() {
                                    for (ci, cell) in row.iter().enumerate() {
                                        if is_corr && ci > 0 && ri < st.stats_corr_matrix.len() && ci - 1 < st.stats_corr_matrix[ri].len() {
                                            let r_val = st.stats_corr_matrix[ri][ci - 1];
                                            let bg = correlation_cell_bg(pal, r_val);
                                            egui::Frame::NONE
                                                .fill(bg)
                                                .corner_radius(CornerRadius::same(3))
                                                .inner_margin(egui::Margin::symmetric(6, 2))
                                                .show(ui, |ui| {
                                                    ui.label(RichText::new(cell).monospace().size(10.8).color(pal.ink));
                                                });
                                        } else {
                                            let rt = if ci == 0 {
                                                RichText::new(cell).strong().size(10.8).color(pal.ink)
                                            } else {
                                                RichText::new(cell).monospace().size(10.8).color(pal.ink)
                                            };
                                            ui.label(rt);
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            });
    }
}

fn show_solver_tab(
    ui: &mut egui::Ui,
    pal: &Palette,
    st: &mut ToolPakState,
    wb: &mut Workbook,
    si: usize,
    status: &mut Option<String>,
) {
    ui.label(
        RichText::new("Bounded 1D Solver (extends Goal Seek)")
            .size(11.5)
            .strong()
            .color(pal.ink),
    );
    let tc_opt = parse_cell_ref(&st.sol_target);
    let cc_opt = parse_cell_ref(&st.sol_change);
    let cur_y = tc_opt.and_then(|(r, c)| eval_workbook_cell(wb, si, r, c).ok());
    let cur_x = cc_opt.and_then(|(r, c)| eval_workbook_cell(wb, si, r, c).ok());

    egui::Grid::new("bo-solver-grid")
        .num_columns(2)
        .spacing([8.0, 5.0])
        .show(ui, |ui| {
            ui.label("Set Target Cell:");
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut st.sol_target).desired_width(90.0));
                if let Some(y) = cur_y {
                    ui.label(RichText::new(format!("current = {y:.4}")).size(10.5).color(pal.ink_muted));
                }
            });
            ui.end_row();

            ui.label("Equal To:");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut st.sol_goal, 0, "Max");
                ui.selectable_value(&mut st.sol_goal, 1, "Min");
                ui.selectable_value(&mut st.sol_goal, 2, "Value Of");
                if st.sol_goal == 2 {
                    ui.add(TextEdit::singleline(&mut st.sol_val).desired_width(90.0));
                }
            });
            ui.end_row();

            ui.label("By Changing Cell:");
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut st.sol_change).desired_width(90.0));
                if let Some(x) = cur_x {
                    ui.label(RichText::new(format!("current = {x:.4}")).size(10.5).color(pal.ink_muted));
                }
            });
            ui.end_row();

            ui.label("Bounds (Lower / Upper):");
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut st.sol_min).desired_width(80.0));
                ui.label("≤ x ≤");
                ui.add(TextEdit::singleline(&mut st.sol_max).desired_width(80.0));
                ui.checkbox(&mut st.sol_integer, "Integer (int)");
            });
            ui.end_row();
        });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui
            .small_button(if st.sol_show_options { "▾ Options…" } else { "▸ Options…" })
            .clicked()
        {
            st.sol_show_options = !st.sol_show_options;
        }
        if st.sol_show_options {
            ui.label("Grid steps:");
            ui.add(egui::DragValue::new(&mut st.sol_coarse_steps).range(10..=250));
            ui.label("Refine iters:");
            ui.add(egui::DragValue::new(&mut st.sol_refine_iters).range(8..=80));
        }
    });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if accent_button(ui, "Solve", pal) {
            let res = (|| -> Result<((usize, usize), (usize, usize), f64, f64, Vec<SolverTraceStep>), String> {
                let tc = parse_cell_ref(&st.sol_target).ok_or("Invalid target cell reference")?;
                let cc = parse_cell_ref(&st.sol_change).ok_or("Invalid changing cell reference")?;
                let lo: f64 = st.sol_min.trim().parse().map_err(|_| "Invalid lower bound")?;
                let hi: f64 = st.sol_max.trim().parse().map_err(|_| "Invalid upper bound")?;
                let goal = match st.sol_goal {
                    0 => SolverGoal::Maximize,
                    1 => SolverGoal::Minimize,
                    _ => SolverGoal::TargetValue,
                };
                let tv: f64 = st.sol_val.trim().parse().unwrap_or(0.0);
                let (bx, by, trace) = run_solver_with_trace(
                    wb,
                    si,
                    tc,
                    goal,
                    tv,
                    cc,
                    lo,
                    hi,
                    st.sol_coarse_steps,
                    st.sol_refine_iters,
                    st.sol_integer,
                )?;
                Ok((tc, cc, bx, by, trace))
            })();
            match res {
                Ok((tc, cc, bx, by, trace)) => {
                    st.sol_orig_raw = Some(wb.sheets[si].get_raw(cc.0, cc.1).to_string());
                    st.sol_orig_y = eval_workbook_cell(wb, si, tc.0, tc.1).ok();
                    st.sol_trace = trace;
                    st.sol_pending = Some((tc, cc, bx, by));
                    st.sol_feedback = format!(
                        "Solution found ({} improvement step(s)): {} = {:.6} → {} = {:.6}. Click Keep Solver Solution or Restore Original Values.",
                        st.sol_trace.len(),
                        st.sol_change.to_uppercase(),
                        bx,
                        st.sol_target.to_uppercase(),
                        by
                    );
                }
                Err(e) => {
                    st.sol_pending = None;
                    st.sol_trace.clear();
                    st.sol_feedback = format!("Error: {e}");
                }
            }
        }

        if let Some((tc, cc, bx, by)) = st.sol_pending {
            if ui.button("Keep Solver Solution").clicked() {
                let fmt_x = if st.sol_integer {
                    format!("{:.0}", bx.round())
                } else {
                    format!("{bx:.6}")
                };
                wb.sheets[si].set_raw(cc.0, cc.1, &fmt_x);
                let m = format!(
                    "Solver kept: {}{} = {fmt_x} → {}{} = {by:.4}",
                    col_label(cc.1),
                    cc.0 + 1,
                    col_label(tc.1),
                    tc.0 + 1
                );
                st.sol_pending = None;
                st.sol_orig_raw = None;
                st.sol_orig_y = None;
                st.sol_feedback = m.clone();
                *status = Some(m);
            }
            if ui.button("Restore Original Values").clicked() {
                if let Some(orig) = st.sol_orig_raw.take() {
                    wb.sheets[si].set_raw(cc.0, cc.1, &orig);
                    st.sol_feedback = format!(
                        "Restored original value \"{orig}\" in {}{}.",
                        col_label(cc.1),
                        cc.0 + 1
                    );
                }
                st.sol_pending = None;
                st.sol_orig_y = None;
            }
        }
    });

    if !st.sol_feedback.is_empty() {
        ui.add_space(5.0);
        egui::Frame::NONE
            .fill(panel_bg(pal))
            .stroke(Stroke::new(1.0, pal.divider))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.label(RichText::new(&st.sol_feedback).size(11.0).color(pal.ink));
                if let Some((_, _, bx, by)) = st.sol_pending {
                    let ox = st.sol_orig_raw.as_deref().unwrap_or("—");
                    let oy = st
                        .sol_orig_y
                        .map(|v| format!("{v:.4}"))
                        .unwrap_or_else(|| "—".into());
                    ui.label(
                        RichText::new(format!(
                            "Original: x={ox}, y={oy}   →   Candidate: x={bx:.6}, y={by:.6}"
                        ))
                        .monospace()
                        .size(10.6)
                        .color(accent_green(pal)),
                    );
                }
            });
    }

    if !st.sol_trace.is_empty() {
        ui.add_space(6.0);
        ui.label(
            RichText::new("Live Iteration Trace")
                .size(11.0)
                .strong()
                .color(pal.ink),
        );
        draw_solver_sparkline(ui, pal, &st.sol_trace);
        ui.add_space(4.0);
        ScrollArea::vertical()
            .id_salt("bo-solver-trace-scroll")
            .max_height(130.0)
            .show(ui, |ui| {
                egui::Grid::new("bo-solver-trace-grid")
                    .striped(true)
                    .spacing([14.0, 2.0])
                    .show(ui, |ui| {
                        for h in ["Step", "Phase", "Changing (x)", "Objective (y)", "Loss"] {
                            ui.label(RichText::new(h).strong().size(10.5).color(pal.ink_muted));
                        }
                        ui.end_row();
                        for s in st.sol_trace.iter().rev() {
                            ui.label(RichText::new(format!("{}", s.iter)).monospace().size(10.5));
                            ui.label(RichText::new(s.phase).size(10.5).color(pal.ink_muted));
                            ui.label(RichText::new(format!("{:.6}", s.x)).monospace().size(10.5));
                            ui.label(RichText::new(format!("{:.6}", s.y)).monospace().size(10.5));
                            ui.label(RichText::new(format!("{:.6}", s.loss)).monospace().size(10.5));
                            ui.end_row();
                        }
                    });
            });
    }
}

fn show_fx_tab(
    ui: &mut egui::Ui,
    pal: &Palette,
    st: &mut ToolPakState,
    wb: &mut Workbook,
    si: usize,
    active_cell: (usize, usize),
    status: &mut Option<String>,
) {
    ui.label(
        RichText::new("Offline FX Currency Converter (reference rates)")
            .size(11.5)
            .strong()
            .color(pal.ink),
    );
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("Amount:");
        ui.add(TextEdit::singleline(&mut st.fx_amount).desired_width(100.0));
        egui::ComboBox::from_id_salt("bo-fx-from")
            .selected_text(FX_CURRENCIES[st.fx_from].0)
            .show_ui(ui, |ui| {
                for (i, (code, _)) in FX_CURRENCIES.iter().enumerate() {
                    ui.selectable_value(&mut st.fx_from, i, *code);
                }
            });
        if ui.small_button("⇄").on_hover_text("Swap currencies").clicked() {
            std::mem::swap(&mut st.fx_from, &mut st.fx_to);
        }
        egui::ComboBox::from_id_salt("bo-fx-to")
            .selected_text(FX_CURRENCIES[st.fx_to].0)
            .show_ui(ui, |ui| {
                for (i, (code, _)) in FX_CURRENCIES.iter().enumerate() {
                    ui.selectable_value(&mut st.fx_to, i, *code);
                }
            });
    });
    ui.checkbox(&mut st.fx_as_formula, "Insert as Excel formula (=ROUND(amount*rate,2))");

    let amt: f64 = st.fx_amount.trim().replace(',', "").parse().unwrap_or(0.0);
    let from_c = FX_CURRENCIES[st.fx_from].0;
    let to_c = FX_CURRENCIES[st.fx_to].0;
    if let (Ok(conv), Ok(unit_rate)) = (
        convert_currency(amt, from_c, to_c),
        convert_currency(1.0, from_c, to_c),
    ) {
        ui.add_space(6.0);
        egui::Frame::NONE
            .fill(panel_bg(pal))
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!("{amt:.2} {from_c}  =  {conv:.2} {to_c}"))
                        .size(16.0)
                        .strong()
                        .color(accent_green(pal)),
                );
                ui.label(
                    RichText::new(format!(
                        "1 {from_c} = {unit_rate:.4} {to_c}   ·   1 {to_c} = {:.4} {from_c}",
                        if unit_rate.abs() > 1e-12 { 1.0 / unit_rate } else { 0.0 }
                    ))
                    .size(10.5)
                    .color(pal.ink_muted),
                );
                ui.add_space(4.0);
                if accent_button(ui, "Insert Result into Active Cell", pal) {
                    let raw = if st.fx_as_formula {
                        format!("=ROUND({amt}*{unit_rate:.6},2)")
                    } else {
                        format!("{conv:.2}")
                    };
                    wb.sheets[si].set_raw(active_cell.0, active_cell.1, &raw);
                    st.fx_feedback = format!(
                        "Inserted {raw} into {}{}",
                        col_label(active_cell.1),
                        active_cell.0 + 1
                    );
                    *status = Some(st.fx_feedback.clone());
                }
            });

        ui.add_space(8.0);
        ui.label(RichText::new(format!("All Conversions from {amt:.2} {from_c}")).strong().size(11.0));
        egui::Grid::new("bo-fx-matrix")
            .striped(true)
            .spacing([14.0, 3.0])
            .show(ui, |ui| {
                for h in ["Currency", "Rate (1→X)", "Converted", ""] {
                    ui.label(RichText::new(h).strong().size(10.5).color(pal.ink_muted));
                }
                ui.end_row();
                for (idx, (code, _)) in FX_CURRENCIES.iter().enumerate() {
                    if let (Ok(r), Ok(v)) = (
                        convert_currency(1.0, from_c, code),
                        convert_currency(amt, from_c, code),
                    ) {
                        ui.label(RichText::new(*code).strong().size(10.8));
                        ui.label(RichText::new(format!("{r:.4}")).monospace().size(10.6));
                        ui.label(RichText::new(format!("{v:.2}")).monospace().size(10.8).color(pal.ink));
                        if ui.small_button("Use").clicked() {
                            st.fx_to = idx;
                        }
                        ui.end_row();
                    }
                }
            });
    }
    if !st.fx_feedback.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new(&st.fx_feedback).size(11.0).color(pal.ink_muted));
    }
}

fn show_pivot_tab(
    ui: &mut egui::Ui,
    pal: &Palette,
    st: &mut ToolPakState,
    wb: &mut Workbook,
    si: usize,
    sel_range: MergeRange,
    active_cell: (usize, usize),
    status: &mut Option<String>,
) {
    ui.label(
        RichText::new("Multi-Dimensional PivotTable V2")
            .size(11.5)
            .strong()
            .color(pal.ink),
    );
    ui.horizontal(|ui| {
        ui.label("Source Range:");
        ui.add(TextEdit::singleline(&mut st.pv_source_range).desired_width(120.0));
        if ui.small_button("Use Selection").clicked() {
            st.pv_source_range = format_range_a1(sel_range);
        }
    });
    let eff_range = parse_range_a1(&st.pv_source_range).unwrap_or(sel_range);
    let ((r0, c0), (r1, c1)) = eff_range;
    let clo = c0.min(c1);
    let chi = c0.max(c1);
    let rlo = r0.min(r1);
    let hdrs: Vec<(usize, String)> = (clo..=chi)
        .map(|c| {
            let h = wb.sheets[si].get_raw(rlo, c);
            (c, if h.is_empty() { col_label(c) } else { h.to_string() })
        })
        .collect();
    if !hdrs.iter().any(|(c, _)| *c == st.pv_row1) {
        st.pv_row1 = clo;
    }
    if !hdrs.iter().any(|(c, _)| *c == st.pv_row2) {
        st.pv_row2 = (clo + 1).min(chi);
    }
    if !hdrs.iter().any(|(c, _)| *c == st.pv_col) {
        st.pv_col = (clo + 1).min(chi);
    }
    if !hdrs.iter().any(|(c, _)| *c == st.pv_val_col) {
        st.pv_val_col = chi;
    }
    if !hdrs.iter().any(|(c, _)| *c == st.pv_filter_col) {
        st.pv_filter_col = clo;
    }

    let label_of = |col: usize| {
        hdrs.iter()
            .find(|(c, _)| *c == col)
            .map(|(_, s)| s.as_str())
            .unwrap_or("?")
    };
    let aggs = [
        (PivotAgg::Sum, "Sum"),
        (PivotAgg::Count, "Count"),
        (PivotAgg::Average, "Average"),
        (PivotAgg::Min, "Min"),
        (PivotAgg::Max, "Max"),
    ];

    egui::Grid::new("bo-pv2-grid")
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            ui.label("Row field 1:");
            egui::ComboBox::from_id_salt("bo-pv2-r1")
                .selected_text(label_of(st.pv_row1))
                .show_ui(ui, |ui| {
                    for (c, lbl) in &hdrs {
                        ui.selectable_value(&mut st.pv_row1, *c, lbl);
                    }
                });
            ui.end_row();
            ui.checkbox(&mut st.pv_row2_enabled, "Row field 2:");
            egui::ComboBox::from_id_salt("bo-pv2-r2")
                .selected_text(label_of(st.pv_row2))
                .show_ui(ui, |ui| {
                    for (c, lbl) in &hdrs {
                        ui.selectable_value(&mut st.pv_row2, *c, lbl);
                    }
                });
            ui.end_row();
            ui.checkbox(&mut st.pv_col_enabled, "Column field:");
            egui::ComboBox::from_id_salt("bo-pv2-cf")
                .selected_text(label_of(st.pv_col))
                .show_ui(ui, |ui| {
                    for (c, lbl) in &hdrs {
                        ui.selectable_value(&mut st.pv_col, *c, lbl);
                    }
                });
            ui.end_row();
            ui.checkbox(&mut st.pv_filter_enabled, "Report filter:");
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("bo-pv2-fc")
                    .selected_text(label_of(st.pv_filter_col))
                    .show_ui(ui, |ui| {
                        for (c, lbl) in &hdrs {
                            ui.selectable_value(&mut st.pv_filter_col, *c, lbl);
                        }
                    });
                let fvals = unique_column_values(wb, si, eff_range, st.pv_filter_col);
                egui::ComboBox::from_id_salt("bo-pv2-fv")
                    .selected_text(&st.pv_filter_val)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut st.pv_filter_val, "(All)".into(), "(All)");
                        for v in &fvals {
                            ui.selectable_value(&mut st.pv_filter_val, v.clone(), v);
                        }
                    });
            });
            ui.end_row();
            ui.label("Value field:");
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("bo-pv2-val")
                    .selected_text(label_of(st.pv_val_col))
                    .show_ui(ui, |ui| {
                        for (c, lbl) in &hdrs {
                            ui.selectable_value(&mut st.pv_val_col, *c, lbl);
                        }
                    });
                egui::ComboBox::from_id_salt("bo-pv2-agg")
                    .selected_text(aggs[st.pv_agg].1)
                    .show_ui(ui, |ui| {
                        for (i, (_, l)) in aggs.iter().enumerate() {
                            ui.selectable_value(&mut st.pv_agg, i, *l);
                        }
                    });
            });
            ui.end_row();
            ui.label("Destination:");
            ui.horizontal(|ui| {
                ui.radio_value(&mut st.pv_dest_mode, 0, "Place on New Sheet");
                ui.radio_value(&mut st.pv_dest_mode, 1, "Write Summary:");
                if st.pv_dest_mode == 1 {
                    ui.add(TextEdit::singleline(&mut st.pv_dest_cell).desired_width(68.0));
                }
            });
            ui.end_row();
        });

    let mut row_cols = vec![st.pv_row1];
    if st.pv_row2_enabled && st.pv_row2 != st.pv_row1 {
        row_cols.push(st.pv_row2);
    }
    let spec = PivotSpecV2 {
        source: eff_range,
        row_cols,
        col_field: st.pv_col_enabled.then_some(st.pv_col),
        measures: vec![PivotMeasure {
            col: st.pv_val_col,
            agg: aggs[st.pv_agg].0,
        }],
        filter_col: st.pv_filter_enabled.then_some(st.pv_filter_col),
        filter_value: st.pv_filter_enabled.then(|| st.pv_filter_val.clone()),
    };

    let (ph, pr) = compute_pivot_v2(wb, si, &spec);

    ui.add_space(4.0);
    let btn_label = if st.pv_dest_mode == 0 {
        "Place on New Sheet"
    } else {
        "Write Summary to Range"
    };
    ui.horizontal(|ui| {
        if accent_button(ui, btn_label, pal) {
            if pr.is_empty() {
                st.pv_feedback = "Select a multi-row table range first.".into();
            } else if st.pv_dest_mode == 0 {
                let name = format!("PivotV2_{}", wb.sheets.len() + 1);
                let mut ns = Sheet::new(name.clone());
                write_table_to_sheet(&mut ns, (0, 0), &ph, &pr);
                wb.sheets.push(ns);
                wb.active_sheet = wb.sheets.len() - 1;
                st.pv_feedback = format!("Created \"{name}\" ({} row(s)).", pr.len());
                *status = Some(st.pv_feedback.clone());
            } else {
                let dst = parse_cell_ref(st.pv_dest_cell.trim()).unwrap_or(active_cell);
                let n = write_table_to_sheet(&mut wb.sheets[si], dst, &ph, &pr);
                st.pv_feedback = format!(
                    "Wrote Pivot summary ({n} cells) to {}{}.",
                    col_label(dst.1),
                    dst.0 + 1
                );
                *status = Some(st.pv_feedback.clone());
            }
        }
    });

    // Live Pivot Preview + click-to-drill-down
    if !pr.is_empty() {
        ui.add_space(5.0);
        ui.label(
            RichText::new("Live Pivot Preview (click a row label to drill down):")
                .size(10.8)
                .strong()
                .color(pal.ink),
        );
        egui::Frame::NONE
            .fill(panel_bg(pal))
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ScrollArea::both()
                    .id_salt("bo-pv2-preview-scroll")
                    .max_height(130.0)
                    .show(ui, |ui| {
                        egui::Grid::new("bo-pv2-preview-grid")
                            .striped(true)
                            .spacing([12.0, 3.0])
                            .show(ui, |ui| {
                                for h in &ph {
                                    ui.label(RichText::new(h).strong().size(10.6).color(accent_green(pal)));
                                }
                                ui.end_row();
                                for row in &pr {
                                    let is_total = row.first().is_some_and(|s| s == "Grand Total");
                                    for (ci, cell) in row.iter().enumerate() {
                                        if ci == 0 && !is_total {
                                            let selected = st.pv_drill_row_key == *cell;
                                            if ui.selectable_label(selected, RichText::new(cell).size(10.6)).clicked() {
                                                st.pv_drill_row_key = cell.clone();
                                            }
                                        } else {
                                            let rt = if is_total {
                                                RichText::new(cell).strong().size(10.6).color(pal.ink)
                                            } else {
                                                RichText::new(cell).monospace().size(10.6).color(pal.ink)
                                            };
                                            ui.label(rt);
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            });

        // Drill-down preview section
        if !st.pv_drill_row_key.is_empty() {
            let col_key = if st.pv_col_enabled && st.pv_drill_col_key != "(All)" {
                Some(st.pv_drill_col_key.as_str())
            } else {
                None
            };
            let matches = pivot_drill_down(wb, si, &spec, &st.pv_drill_row_key, col_key);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Drill-Down for \"{}\" ({} source row(s))",
                        st.pv_drill_row_key,
                        matches.len()
                    ))
                    .size(10.6)
                    .strong()
                    .color(accent_green(pal)),
                );
                if st.pv_col_enabled {
                    let cvals = unique_column_values(wb, si, eff_range, st.pv_col);
                    egui::ComboBox::from_id_salt("bo-pv2-drill-col")
                        .selected_text(&st.pv_drill_col_key)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut st.pv_drill_col_key, "(All)".into(), "(All)");
                            for cv in &cvals {
                                ui.selectable_value(&mut st.pv_drill_col_key, cv.clone(), cv);
                            }
                        });
                }
                if ui.small_button("×").clicked() {
                    st.pv_drill_row_key.clear();
                }
            });
            if !matches.is_empty() {
                egui::Frame::NONE
                    .fill(panel_bg(pal))
                    .stroke(Stroke::new(1.0, pal.divider))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ScrollArea::both()
                            .id_salt("bo-pv2-drill-scroll")
                            .max_height(88.0)
                            .show(ui, |ui| {
                                egui::Grid::new("bo-pv2-drill-grid")
                                    .striped(true)
                                    .spacing([10.0, 2.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Row").strong().size(10.0).color(pal.ink_muted));
                                        for (_, lbl) in &hdrs {
                                            ui.label(RichText::new(lbl).strong().size(10.0).color(pal.ink_muted));
                                        }
                                        ui.end_row();
                                        for &r in matches.iter().take(25) {
                                            ui.label(RichText::new(format!("{}", r + 1)).monospace().size(10.0).color(pal.ink_muted));
                                            for (c, _) in &hdrs {
                                                let v = wb.display_value(si, r, *c);
                                                ui.label(RichText::new(v).size(10.2).color(pal.ink));
                                            }
                                            ui.end_row();
                                        }
                                    });
                            });
                    });
            }
        }
    }

    ui.add_space(8.0);
    ui.separator();
    ui.label(
        RichText::new("Pure-Rust Interop (HTML / SYLK)")
            .size(11.5)
            .strong()
            .color(pal.ink),
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button("Export HTML Table…").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name("sheet.html")
                .add_filter("HTML Table", &["html"])
                .save_file()
        {
            let html = export_html_table(wb, si);
            match std::fs::write(&path, html) {
                Ok(()) => {
                    *status = Some(format!(
                        "Exported HTML: {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ));
                }
                Err(e) => st.pv_feedback = format!("{e}"),
            }
        }
        if ui.button("Export SYLK (.slk)…").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name("sheet.slk")
                .add_filter("SYLK Spreadsheet", &["slk"])
                .save_file()
        {
            let slk = export_sylk(wb, si);
            match std::fs::write(&path, slk) {
                Ok(()) => {
                    *status = Some(format!(
                        "Exported SYLK: {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ));
                }
                Err(e) => st.pv_feedback = format!("{e}"),
            }
        }
        if ui.button("Import SYLK (.slk)…").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("SYLK Spreadsheet", &["slk"])
                .pick_file()
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            let map = import_sylk(&text);
            let n = map.len();
            for ((r, c), v) in map {
                wb.sheets[si].set_raw(r, c, v);
            }
            *status = Some(format!("Imported {n} cell(s) from SYLK"));
        }
    });
    if !st.pv_feedback.is_empty() {
        ui.label(RichText::new(&st.pv_feedback).size(11.0).color(pal.ink_muted));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_wb() -> Workbook {
        let mut wb = Workbook::blank("Test");
        let s = &mut wb.sheets[0];
        s.set_raw(0, 0, "X");
        s.set_raw(0, 1, "Y");
        s.set_raw(0, 2, "Z");
        for (i, (x, y, z)) in [(1, 2, 10), (2, 4, 8), (3, 6, 6), (4, 8, 4), (5, 10, 2)]
            .iter()
            .enumerate()
        {
            s.set_raw(i + 1, 0, x.to_string());
            s.set_raw(i + 1, 1, y.to_string());
            s.set_raw(i + 1, 2, z.to_string());
        }
        wb
    }

    #[test]
    fn toolpak_correlation_and_regression_build() {
        let wb = sample_wb();
        let mut st = ToolPakState::default();
        st.stats_tool = 1; // Correlation
        let (h, rows, mat, _) = build_toolpak_result(&wb, 0, ((0, 0), (5, 2)), &st).unwrap();
        assert_eq!(h.len(), 4);
        assert_eq!(rows.len(), 3);
        assert!((mat[0][1] - 1.0).abs() < 1e-6);
        assert!((mat[0][2] + 1.0).abs() < 1e-6);

        st.stats_tool = 3; // Regression
        st.stats_reg_x_offset = 0;
        st.stats_reg_y_offset = 1;
        let (_, rrows, _, txt) = build_toolpak_result(&wb, 0, ((0, 0), (5, 2)), &st).unwrap();
        assert!(txt.contains("Slope: 2.000000"));
        assert!(rrows.iter().any(|r| r[0] == "R²" && r[1].starts_with("1.0000")));
    }

    #[test]
    fn toolpak_write_output_range_mutates_sheet() {
        let mut wb = sample_wb();
        let st = ToolPakState::default(); // Descriptive Stats
        let (h, rows, _, _) = build_toolpak_result(&wb, 0, ((1, 0), (5, 0)), &st).unwrap();
        let n = write_table_to_sheet(&mut wb.sheets[0], (0, 5), &h, &rows);
        assert!(n >= 22);
        assert_eq!(wb.sheets[0].get_raw(0, 5), "Statistic");
        assert_eq!(wb.sheets[0].get_raw(1, 5), "Count");
        assert_eq!(wb.sheets[0].get_raw(1, 6), "5");
    }

    #[test]
    fn solver_trace_finds_quadratic_max_and_integer() {
        let mut wb = Workbook::blank("Test");
        wb.sheets[0].set_raw(0, 0, "1"); // x in A1
        wb.sheets[0].set_raw(0, 1, "=-(A1-4.3)*(A1-4.3)+10"); // target in B1
        let (bx, by, trace) = run_solver_with_trace(
            &wb,
            0,
            (0, 1),
            SolverGoal::Maximize,
            0.0,
            (0, 0),
            0.0,
            10.0,
            50,
            24,
            false,
        )
        .unwrap();
        assert!((bx - 4.3).abs() < 0.05);
        assert!((by - 10.0).abs() < 0.05);
        assert!(!trace.is_empty());
        // Original workbook must remain untouched until Keep Solver Solution.
        assert_eq!(wb.sheets[0].get_raw(0, 0), "1");

        let (ix, _, itrace) = run_solver_with_trace(
            &wb,
            0,
            (0, 1),
            SolverGoal::Maximize,
            0.0,
            (0, 0),
            0.0,
            10.0,
            20,
            10,
            true,
        )
        .unwrap();
        assert_eq!(ix, 4.0);
        assert!(!itrace.is_empty());
    }
}
