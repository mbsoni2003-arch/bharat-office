//! Excel-grade Analytics, Chart Studio (28 chart types), Sparklines & Interactive Slicers UI for **Bharat Calc**:
//! - Per-column **AutoFilter** dropdown popup (`Select All`, search, checkboxes, Sort A→Z / Z→A)
//! - **Data Validation** rules dialog (Dropdown List, Whole/Decimal range, Max Length)
//! - **Multi-Level Sort** dialog (up to 4 sort keys)
//! - **Goal Seek** What-If solver dialog
//! - Interactive **PivotTable** Field Pane (live preview + Insert as New Sheet)
//! - **Chart Studio** (`Recommended Charts` + `All Charts` w/ live mini-preview, 6 styles, 5 palettes)
//! - Real pure-egui vector renderers for all **28 Excel 365 Chart Types** + right-side floating
//!   Excel toolbar (`+` Elements, Paintbrush Styles, Funnel Filters)
//! - In-cell **Sparkline Renderer** (`Line`, `Column`, `WinLoss` w/ markers & high/low highlights)
//! - Interactive draggable **Floating Slicers** synced directly with `sheet.col_filters`

use std::collections::BTreeSet;

use bharat_calc::{
    CalcChartDef, CalcChartType, CellStyle, ChartLegendPos, DataValidationRule, MergeRange,
    PivotAgg, PivotSpec, Sheet, SortLevel, SparklineDef, SparklineKind, ValidationKind, Workbook,
    col_label, eval_workbook_cell, goal_seek, parse_cell_ref,
};
use bharat_design::{BharatTheme, Palette};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};

// ─────────────────────────────────────────────────────────────────────────────
// Palettes & Visual Chart Styles (6 Styles × 5 Color Palettes)
// ─────────────────────────────────────────────────────────────────────────────

const CHART_PALETTES: [(&str, [Color32; 6]); 5] = [
    ("Office Classic", [
        Color32::from_rgb(0x25, 0x63, 0xEB),
        Color32::from_rgb(0xEA, 0x58, 0x0C),
        Color32::from_rgb(0x16, 0xA3, 0x4A),
        Color32::from_rgb(0x93, 0x33, 0xEA),
        Color32::from_rgb(0xDC, 0x26, 0x26),
        Color32::from_rgb(0x0D, 0x94, 0x88),
    ]),
    ("Bharat Emerald", [
        Color32::from_rgb(0x10, 0x7C, 0x41),
        Color32::from_rgb(0x05, 0x96, 0x69),
        Color32::from_rgb(0x34, 0xD3, 0x99),
        Color32::from_rgb(0xF5, 0x9E, 0x0B),
        Color32::from_rgb(0x0F, 0x76, 0x6E),
        Color32::from_rgb(0x65, 0xA3, 0x0D),
    ]),
    ("Sunset Coral", [
        Color32::from_rgb(0xC4, 0x3E, 0x1C),
        Color32::from_rgb(0xF9, 0x73, 0x16),
        Color32::from_rgb(0xE1, 0x1D, 0x48),
        Color32::from_rgb(0xF5, 0x9E, 0x0B),
        Color32::from_rgb(0x9A, 0x34, 0x12),
        Color32::from_rgb(0xBE, 0x18, 0x5D),
    ]),
    ("Ocean Blue", [
        Color32::from_rgb(0x1D, 0x4E, 0xD8),
        Color32::from_rgb(0x02, 0x84, 0xC7),
        Color32::from_rgb(0x06, 0xB6, 0xD4),
        Color32::from_rgb(0x4F, 0x46, 0xE5),
        Color32::from_rgb(0x0F, 0x17, 0x2A),
        Color32::from_rgb(0x38, 0xBD, 0xF8),
    ]),
    ("Slate Mono", [
        Color32::from_rgb(0x1E, 0x29, 0x3B),
        Color32::from_rgb(0x47, 0x55, 0x69),
        Color32::from_rgb(0x64, 0x74, 0x8B),
        Color32::from_rgb(0x94, 0xA3, 0xB8),
        Color32::from_rgb(0x0F, 0x76, 0x6E),
        Color32::from_rgb(0x33, 0x41, 0x55),
    ]),
];

const CHART_STYLES: [&str; 6] = [
    "Classic",
    "Dark Slate",
    "Soft Pastel",
    "Monochrome",
    "High-Contrast",
    "Outline",
];

#[derive(Clone, Copy)]
struct ChartTheme {
    bg: Color32,
    ink: Color32,
    muted: Color32,
    grid: Color32,
    border: Color32,
    plot_bg: Color32,
    colors: [Color32; 6],
    outline_only: bool,
    stroke_w: f32,
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { ((x as f32) * (1.0 - t) + (y as f32) * t).round().clamp(0.0, 255.0) as u8 };
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn is_light_color(c: Color32) -> bool {
    0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32 > 148.0
}

fn resolve_chart_theme(pal: &Palette, style_idx: usize, palette_idx: usize) -> ChartTheme {
    let base_cols = CHART_PALETTES[palette_idx % CHART_PALETTES.len()].1;
    match style_idx % CHART_STYLES.len() {
        // 1: Dark Slate
        1 => {
            let bright: [Color32; 6] = base_cols.map(|c| lerp_color(c, Color32::WHITE, 0.22));
            ChartTheme {
                bg: Color32::from_rgb(0x0F, 0x17, 0x2A),
                ink: Color32::from_rgb(0xF1, 0xF5, 0xF9),
                muted: Color32::from_rgb(0x94, 0xA3, 0xB8),
                grid: Color32::from_rgb(0x33, 0x41, 0x55),
                border: Color32::from_rgb(0x47, 0x55, 0x69),
                plot_bg: Color32::from_rgb(0x16, 0x20, 0x33),
                colors: bright,
                outline_only: false,
                stroke_w: 2.1,
            }
        }
        // 2: Soft Pastel
        2 => {
            let pastel: [Color32; 6] = base_cols.map(|c| lerp_color(c, Color32::WHITE, 0.42));
            let bg = if pal.is_dark { Color32::from_rgb(0x1F, 0x24, 0x30) } else { Color32::from_rgb(0xFD, 0xFB, 0xF7) };
            ChartTheme {
                bg,
                ink: if pal.is_dark { Color32::from_rgb(0xF3, 0xF4, 0xF6) } else { Color32::from_rgb(0x33, 0x41, 0x55) },
                muted: if pal.is_dark { Color32::from_rgb(0x9C, 0xA3, 0xAF) } else { Color32::from_rgb(0x64, 0x74, 0x8B) },
                grid: if pal.is_dark { Color32::from_rgb(0x37, 0x41, 0x51) } else { Color32::from_rgb(0xE8, 0xE5, 0xDF) },
                border: if pal.is_dark { Color32::from_rgb(0x4B, 0x55, 0x63) } else { Color32::from_rgb(0xE2, 0xDC, 0xD2) },
                plot_bg: bg,
                colors: pastel,
                outline_only: false,
                stroke_w: 2.0,
            }
        }
        // 3: Monochrome luminance ramp derived from primary palette hue
        3 => {
            let seed = base_cols[0];
            let mono = if pal.is_dark {
                [
                    lerp_color(seed, Color32::WHITE, 0.05),
                    lerp_color(seed, Color32::WHITE, 0.25),
                    lerp_color(seed, Color32::WHITE, 0.45),
                    lerp_color(seed, Color32::WHITE, 0.62),
                    lerp_color(seed, Color32::BLACK, 0.18),
                    lerp_color(seed, Color32::WHITE, 0.78),
                ]
            } else {
                [
                    lerp_color(seed, Color32::BLACK, 0.28),
                    seed,
                    lerp_color(seed, Color32::WHITE, 0.25),
                    lerp_color(seed, Color32::WHITE, 0.45),
                    lerp_color(seed, Color32::WHITE, 0.62),
                    lerp_color(seed, Color32::BLACK, 0.50),
                ]
            };
            ChartTheme {
                bg: if pal.is_dark { pal.card } else { Color32::WHITE },
                ink: pal.ink,
                muted: pal.ink_muted,
                grid: pal.divider,
                border: pal.border,
                plot_bg: if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xFA, 0xFB, 0xFC) },
                colors: mono,
                outline_only: false,
                stroke_w: 2.0,
            }
        }
        // 4: High-Contrast
        4 => ChartTheme {
            bg: Color32::BLACK,
            ink: Color32::WHITE,
            muted: Color32::from_rgb(0xE5, 0xE7, 0xEB),
            grid: Color32::from_rgb(0x52, 0x52, 0x5B),
            border: Color32::from_rgb(0xFA, 0xCC, 0x15),
            plot_bg: Color32::from_rgb(0x09, 0x09, 0x0B),
            colors: [
                Color32::from_rgb(0xFA, 0xCC, 0x15),
                Color32::from_rgb(0x38, 0xBD, 0xF8),
                Color32::from_rgb(0x4A, 0xDE, 0x80),
                Color32::from_rgb(0xFB, 0x71, 0x85),
                Color32::from_rgb(0xC0, 0x84, 0xFC),
                Color32::from_rgb(0xFB, 0x92, 0x3C),
            ],
            outline_only: false,
            stroke_w: 2.5,
        },
        // 5: Outline
        5 => ChartTheme {
            bg: if pal.is_dark { pal.card } else { Color32::WHITE },
            ink: pal.ink,
            muted: pal.ink_muted,
            grid: Color32::from_rgba_unmultiplied(pal.ink_muted.r(), pal.ink_muted.g(), pal.ink_muted.b(), 55),
            border: base_cols[0],
            plot_bg: Color32::TRANSPARENT,
            colors: base_cols,
            outline_only: true,
            stroke_w: 1.9,
        },
        // 0: Classic
        _ => ChartTheme {
            bg: if pal.is_dark { pal.card } else { Color32::WHITE },
            ink: pal.ink,
            muted: pal.ink_muted,
            grid: pal.divider,
            border: pal.border,
            plot_bg: if pal.is_dark { pal.card } else { Color32::WHITE },
            colors: base_cols,
            outline_only: false,
            stroke_w: 2.0,
        },
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Formatting, Math & Geometry Helpers
// ─────────────────────────────────────────────────────────────────────────────

fn fmt_short_val(v: f64) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    let a = v.abs();
    if a >= 1_000_000_000.0 {
        format!("{:.1}B", v / 1_000_000_000.0)
    } else if a >= 1_000_000.0 {
        format!("{:.1}M", v / 1_000_000.0)
    } else if a >= 10_000.0 {
        format!("{:.0}k", v / 1_000.0)
    } else if a >= 1_000.0 {
        format!("{:.1}k", v / 1_000.0)
    } else if v.fract().abs() < 1e-6 {
        format!("{v:.0}")
    } else if a < 1.0 {
        format!("{v:.2}")
    } else {
        format!("{v:.1}")
    }
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let keep = max_chars.saturating_sub(1);
        format!("{}…", s.chars().take(keep).collect::<String>())
    }
}

fn range_label(rng: MergeRange) -> String {
    let ((r0, c0), (r1, c1)) = rng;
    format!("{}{}:{}{}", col_label(c0), r0 + 1, col_label(c1), r1 + 1)
}

fn parse_hex_color(hex: &str, fallback: Color32) -> Color32 {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        )
    {
        Color32::from_rgb(r, g, b)
    } else {
        fallback
    }
}

/// Ordinary least-squares linear fit over `(x, y)` pairs.
/// Returns `Some((intercept, slope, r_squared))`.
fn linear_regression_xy(xs: &[f64], ys: &[f64]) -> Option<(f64, f64, f64)> {
    let n = xs.len().min(ys.len());
    if n < 2 {
        return None;
    }
    let nf = n as f64;
    let mean_x = xs[..n].iter().sum::<f64>() / nf;
    let mean_y = ys[..n].iter().sum::<f64>() / nf;
    let mut num = 0.0;
    let mut den = 0.0;
    for i in 0..n {
        let dx = xs[i] - mean_x;
        num += dx * (ys[i] - mean_y);
        den += dx * dx;
    }
    if den.abs() < 1e-12 {
        return None;
    }
    let slope = num / den;
    let intercept = mean_y - slope * mean_x;
    let mut ss_res = 0.0;
    let mut ss_tot = 0.0;
    for i in 0..n {
        let pred = intercept + slope * xs[i];
        ss_res += (ys[i] - pred).powi(2);
        ss_tot += (ys[i] - mean_y).powi(2);
    }
    let r2 = if ss_tot.abs() < 1e-12 { 1.0 } else { (1.0 - ss_res / ss_tot).clamp(0.0, 1.0) };
    Some((intercept, slope, r2))
}

fn linear_regression_seq(vals: &[f64]) -> Option<(f64, f64, f64)> {
    let xs: Vec<f64> = (0..vals.len()).map(|i| i as f64).collect();
    linear_regression_xy(&xs, vals)
}

fn std_dev(vals: &[f64]) -> f64 {
    if vals.len() < 2 {
        return 0.0;
    }
    let mean = vals.iter().sum::<f64>() / vals.len() as f64;
    let var = vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (vals.len() - 1) as f64;
    var.sqrt()
}

fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let idx = p.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = idx.floor() as usize;
    let hi = idx.ceil() as usize;
    let frac = idx - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

fn quartiles(vals: &[f64]) -> Option<(f64, f64, f64, f64, f64, f64)> {
    let mut s: Vec<f64> = vals.iter().copied().filter(|v| v.is_finite()).collect();
    if s.is_empty() {
        return None;
    }
    s.sort_by(|a, b| a.total_cmp(b));
    let mean = s.iter().sum::<f64>() / s.len() as f64;
    Some((
        s[0],
        percentile_sorted(&s, 0.25),
        percentile_sorted(&s, 0.50),
        percentile_sorted(&s, 0.75),
        *s.last().unwrap(),
        mean,
    ))
}

fn histogram_bins(vals: &[f64]) -> Vec<(f64, f64, usize)> {
    let clean: Vec<f64> = vals.iter().copied().filter(|v| v.is_finite()).collect();
    if clean.is_empty() {
        return Vec::new();
    }
    let lo = clean.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = clean.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let n_bins = ((1.0 + (clean.len() as f64).log2()).ceil() as usize).clamp(4, 10);
    let span = if (hi - lo).abs() < 1e-9 { 1.0 } else { hi - lo };
    let width = span / n_bins as f64;
    let mut counts = vec![0usize; n_bins];
    for &v in &clean {
        let mut bi = ((v - lo) / width).floor() as isize;
        if bi < 0 {
            bi = 0;
        }
        if bi as usize >= n_bins {
            bi = (n_bins - 1) as isize;
        }
        counts[bi as usize] += 1;
    }
    counts
        .into_iter()
        .enumerate()
        .map(|(i, c)| (lo + i as f64 * width, lo + (i + 1) as f64 * width, c))
        .collect()
}

fn nice_bounds(lo_raw: f64, hi_raw: f64, axis_min: Option<f64>, axis_max: Option<f64>) -> (f64, f64) {
    let mut lo = if let Some(m) = axis_min.filter(|v| v.is_finite()) { m } else { lo_raw.min(0.0) };
    let mut hi = if let Some(m) = axis_max.filter(|v| v.is_finite()) { m } else { hi_raw.max(0.0) };
    if (hi - lo).abs() < 1e-9 {
        if hi.abs() < 1e-9 {
            lo = 0.0;
            hi = 10.0;
        } else {
            let pad = hi.abs() * 0.25;
            lo -= pad;
            hi += pad;
        }
    } else if axis_max.is_none() && hi > 0.0 {
        hi *= 1.08;
    }
    if axis_min.is_none() && lo < 0.0 {
        lo *= 1.08;
    }
    if lo > hi {
        std::mem::swap(&mut lo, &mut hi);
    }
    (lo, hi)
}

fn draw_dashed_line(p: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke, dash_len: f32) {
    let total = a.distance(b);
    if total < 1.0 {
        return;
    }
    let steps = (total / dash_len).ceil() as usize;
    for s in (0..steps).step_by(2) {
        let t0 = s as f32 / steps as f32;
        let t1 = ((s + 1) as f32 / steps as f32).min(1.0);
        p.line_segment([a.lerp(b, t0), a.lerp(b, t1)], stroke);
    }
}

fn draw_quad_mesh(p: &egui::Painter, pts: [Pos2; 4], fill: Color32) {
    let mut mesh = egui::Mesh::default();
    for pt in pts {
        mesh.colored_vertex(pt, fill);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
}

fn draw_arc_band(
    p: &egui::Painter,
    center: Pos2,
    r_inner: f32,
    r_outer: f32,
    a0: f32,
    a1: f32,
    fill: Color32,
    border: Color32,
    stroke_w: f32,
) {
    let sweep = a1 - a0;
    if sweep <= 1e-4 || r_outer <= r_inner.max(0.0) {
        return;
    }
    let steps = ((sweep / 0.07).ceil() as usize).max(3);
    let mut mesh = egui::Mesh::default();
    if r_inner <= 0.5 {
        mesh.colored_vertex(center, fill);
        for s in 0..=steps {
            let a = a0 + sweep * (s as f32 / steps as f32);
            mesh.colored_vertex(center + Vec2::new(a.cos() * r_outer, a.sin() * r_outer), fill);
        }
        for s in 1..=steps {
            mesh.add_triangle(0, s as u32, (s + 1) as u32);
        }
        p.add(egui::Shape::mesh(mesh));
        if stroke_w > 0.0 {
            let mut outline = Vec::with_capacity(steps + 2);
            outline.push(center);
            for s in 0..=steps {
                let a = a0 + sweep * (s as f32 / steps as f32);
                outline.push(center + Vec2::new(a.cos() * r_outer, a.sin() * r_outer));
            }
            p.add(egui::Shape::closed_line(outline, Stroke::new(stroke_w, border)));
        }
    } else {
        for s in 0..=steps {
            let a = a0 + sweep * (s as f32 / steps as f32);
            let dir = Vec2::new(a.cos(), a.sin());
            mesh.colored_vertex(center + dir * r_inner, fill);
            mesh.colored_vertex(center + dir * r_outer, fill);
        }
        for s in 0..steps {
            let b = (s * 2) as u32;
            mesh.add_triangle(b, b + 1, b + 3);
            mesh.add_triangle(b, b + 3, b + 2);
        }
        p.add(egui::Shape::mesh(mesh));
        if stroke_w > 0.0 {
            let outer_pts: Vec<Pos2> = (0..=steps)
                .map(|s| {
                    let a = a0 + sweep * (s as f32 / steps as f32);
                    center + Vec2::new(a.cos() * r_outer, a.sin() * r_outer)
                })
                .collect();
            let inner_pts: Vec<Pos2> = (0..=steps)
                .rev()
                .map(|s| {
                    let a = a0 + sweep * (s as f32 / steps as f32);
                    center + Vec2::new(a.cos() * r_inner, a.sin() * r_inner)
                })
                .collect();
            let mut ring = outer_pts;
            ring.extend(inner_pts);
            p.add(egui::Shape::closed_line(ring, Stroke::new(stroke_w, border)));
        }
    }
}

fn draw_error_bar(p: &egui::Painter, x: f32, y_lo: f32, y_hi: f32, col: Color32) {
    let st = Stroke::new(1.1, col);
    p.line_segment([Pos2::new(x, y_lo), Pos2::new(x, y_hi)], st);
    p.line_segment([Pos2::new(x - 3.0, y_lo), Pos2::new(x + 3.0, y_lo)], st);
    p.line_segment([Pos2::new(x - 3.0, y_hi), Pos2::new(x + 3.0, y_hi)], st);
}

fn draw_styled_rect(p: &egui::Painter, r: Rect, cr: CornerRadius, col: Color32, theme: &ChartTheme) {
    if theme.outline_only {
        let soft = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 38);
        p.rect_filled(r, cr, soft);
        p.rect_stroke(r, cr, Stroke::new(1.3, col), StrokeKind::Inside);
    } else {
        p.rect_filled(r, cr, col);
    }
}

fn treemap_split(items: &[(String, f64, Color32)], rect: Rect, out: &mut Vec<(Rect, String, f64, Color32)>) {
    if items.is_empty() || rect.width() < 2.0 || rect.height() < 2.0 {
        return;
    }
    if items.len() == 1 {
        let (lbl, val, col) = &items[0];
        out.push((rect, lbl.clone(), *val, *col));
        return;
    }
    let total: f64 = items.iter().map(|(_, v, _)| (*v).abs()).sum();
    if total <= 1e-12 {
        return;
    }
    // Split at the index closest to half the total weight for balanced aspect ratios.
    let half = total * 0.5;
    let mut acc = 0.0;
    let mut split = 1usize;
    let mut best_diff = f64::INFINITY;
    for (i, (_, v, _)) in items.iter().enumerate().take(items.len() - 1) {
        acc += v.abs();
        let diff = (acc - half).abs();
        if diff < best_diff {
            best_diff = diff;
            split = i + 1;
        }
    }
    let left_sum: f64 = items[..split].iter().map(|(_, v, _)| v.abs()).sum();
    let frac = (left_sum / total) as f32;
    let (r_a, r_b) = if rect.width() >= rect.height() {
        let mx = rect.min.x + rect.width() * frac;
        (
            Rect::from_min_max(rect.min, Pos2::new(mx, rect.max.y)),
            Rect::from_min_max(Pos2::new(mx, rect.min.y), rect.max),
        )
    } else {
        let my = rect.min.y + rect.height() * frac;
        (
            Rect::from_min_max(rect.min, Pos2::new(rect.max.x, my)),
            Rect::from_min_max(Pos2::new(rect.min.x, my), rect.max),
        )
    };
    treemap_split(&items[..split], r_a, out);
    treemap_split(&items[split..], r_b, out);
}

// ─────────────────────────────────────────────────────────────────────────────
// Data Extraction & Auto-Recommendation Engine
// ─────────────────────────────────────────────────────────────────────────────

struct ExtractedChartData {
    cats: Vec<String>,
    /// Visible series after applying `hidden_series`: `(orig_idx, name, values)`.
    series: Vec<(usize, String, Vec<f64>)>,
    /// All series before filtering (for the Chart Filters funnel popup).
    all_series_names: Vec<(usize, String)>,
}

fn extract_chart_data(wb: &Workbook, si: usize, range: MergeRange, switch_row_col: bool, hidden_series: &[usize]) -> ExtractedChartData {
    let ((r0, c0), (r1, c1)) = range;
    let (rlo, rhi) = (r0.min(r1), r0.max(r1));
    let (clo, chi) = (c0.min(c1), c0.max(c1));
    let sheet = &wb.sheets[si];

    let (mut cats, mut raw_series): (Vec<String>, Vec<(String, Vec<f64>)>) = if clo == chi {
        // Single-column range: treat numeric rows as values, auto-label categories.
        let header_is_text = eval_workbook_cell(wb, si, rlo, clo).is_err() && !sheet.get_raw(rlo, clo).is_empty();
        let data_start = if header_is_text && rhi > rlo { rlo + 1 } else { rlo };
        let sname = if header_is_text { sheet.get_raw(rlo, clo).to_string() } else { col_label(clo) };
        let mut cs = Vec::new();
        let mut vs = Vec::new();
        for (i, r) in (data_start..=rhi).enumerate() {
            cs.push(format!("{}", i + 1));
            vs.push(eval_workbook_cell(wb, si, r, clo).unwrap_or(0.0));
        }
        (cs, vec![(sname, vs)])
    } else {
        let cs: Vec<String> = ((rlo + 1)..=rhi).map(|r| wb.display_value(si, r, clo)).collect();
        let mut svec = Vec::new();
        for c in (clo + 1)..=chi {
            let sname = {
                let h = sheet.get_raw(rlo, c);
                if h.is_empty() { col_label(c) } else { h.to_string() }
            };
            let vals: Vec<f64> = ((rlo + 1)..=rhi)
                .map(|r| eval_workbook_cell(wb, si, r, c).unwrap_or(0.0))
                .collect();
            svec.push((sname, vals));
        }
        (cs, svec)
    };

    if switch_row_col && !cats.is_empty() && !raw_series.is_empty() {
        let new_cats: Vec<String> = raw_series.iter().map(|(n, _)| n.clone()).collect();
        let new_series: Vec<(String, Vec<f64>)> = cats
            .iter()
            .enumerate()
            .map(|(ri, cname)| {
                let vs = raw_series.iter().map(|(_, v)| v.get(ri).copied().unwrap_or(0.0)).collect();
                (cname.clone(), vs)
            })
            .collect();
        cats = new_cats;
        raw_series = new_series;
    }

    let all_series_names: Vec<(usize, String)> = raw_series
        .iter()
        .enumerate()
        .map(|(i, (n, _))| (i, n.clone()))
        .collect();

    let series: Vec<(usize, String, Vec<f64>)> = raw_series
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !hidden_series.contains(i))
        .map(|(i, (n, v))| (i, n, v))
        .collect();

    ExtractedChartData { cats, series, all_series_names }
}

fn recommend_charts(wb: &Workbook, si: usize, range: MergeRange) -> Vec<(CalcChartType, &'static str)> {
    let data = extract_chart_data(wb, si, range, false, &[]);
    let n_ser = data.series.len();
    let n_cat = data.cats.len();
    let ((r0, c0), (r1, c1)) = range;
    let first_col_numeric = ((r0.min(r1) + 1)..=r0.max(r1))
        .any(|r| eval_workbook_cell(wb, si, r, c0.min(c1)).is_ok());

    if n_ser <= 1 {
        if n_cat >= 8 {
            vec![
                (CalcChartType::Histogram, "Distribution across equal-width value buckets"),
                (CalcChartType::Column, "Clear side-by-side comparison of each item"),
                (CalcChartType::LineMarkers, "Highlight trend & peaks across ordered rows"),
                (CalcChartType::BoxWhisker, "Summary of quartiles, median & spread"),
            ]
        } else {
            vec![
                (CalcChartType::Column, "Clean comparison across discrete categories"),
                (CalcChartType::Pie, "Part-to-whole share of a single data series"),
                (CalcChartType::LineMarkers, "Track change across ordered categories"),
                (CalcChartType::Funnel, "Show progressive stage sizing & % drop-off"),
            ]
        }
    } else if first_col_numeric && n_ser >= 2 {
        vec![
            (CalcChartType::Scatter, "Correlate numeric X/Y columns directly"),
            (CalcChartType::Bubble, "Plot X, Y with 3rd column as bubble magnitude"),
            (CalcChartType::Combo, "Compare primary bars alongside a trend line"),
            (CalcChartType::Column, "Clustered comparison across multiple metrics"),
        ]
    } else if n_ser == 2 {
        vec![
            (CalcChartType::Column, "Side-by-side clustered comparison of 2 series"),
            (CalcChartType::StackedColumn, "Show combined total & share per category"),
            (CalcChartType::Combo, "Column primary + Line overlay (dual axis ready)"),
            (CalcChartType::Radar, "Compare both profiles across radial axes"),
        ]
    } else {
        vec![
            (CalcChartType::Column, "Clustered comparison across all numeric series"),
            (CalcChartType::StackedColumn, "Cumulative stacked totals per category"),
            (CalcChartType::Combo, "Pair bar totals with a secondary trend line"),
            (CalcChartType::RadarFilled, "Multi-series shaded profile comparison"),
        ]
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Existing Dialog State Structs (Public API preserved!)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Default)]
pub struct ColFilterPopupState {
    pub open: bool,
    pub col: usize,
    pub search: String,
    pub anchor: Pos2,
    pub just_opened: bool,
    pub last_draft_key: Option<(usize, usize)>,
}

/// Outcome returned from [`show_col_filter_popup`] so the caller can push Undo before sorting.
pub enum ColFilterOutcome {
    Message(String),
    Sort { col: usize, ascending: bool },
}

/// Clear any cached AutoFilter checkbox draft stored in egui temp data for `(si, col)`.
pub fn clear_col_filter_draft(ctx: &egui::Context, si: usize, col: usize) {
    let draft_id = egui::Id::unique(("bo-calc-af-draft", si, col));
    ctx.data_mut(|d| d.remove::<BTreeSet<String>>(draft_id));
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ValDraftKind {
    #[default]
    List,
    WholeBetween,
    DecimalBetween,
    TextMaxLen,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ValidationTab {
    #[default]
    Settings,
    InputMessage,
    ErrorAlert,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ValidationErrorStyle {
    #[default]
    Stop,
    Warning,
    Information,
}

#[derive(Clone, Debug)]
pub struct ValidationDialogState {
    pub open: bool,
    pub tab: ValidationTab,
    pub kind: ValDraftKind,
    pub list_csv: String,
    pub min_s: String,
    pub max_s: String,
    pub allow_blank: bool,
    pub show_input_msg: bool,
    pub input_title: String,
    pub prompt: String,
    pub show_error_alert: bool,
    pub error_style: ValidationErrorStyle,
    pub error_title: String,
    pub error_msg: String,
}

impl Default for ValidationDialogState {
    fn default() -> Self {
        Self {
            open: false,
            tab: ValidationTab::Settings,
            kind: ValDraftKind::List,
            list_csv: "0, 5, 12, 18, 28".into(),
            min_s: "0".into(),
            max_s: "100".into(),
            allow_blank: true,
            show_input_msg: true,
            input_title: String::new(),
            prompt: String::new(),
            show_error_alert: true,
            error_style: ValidationErrorStyle::Stop,
            error_title: String::new(),
            error_msg: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct MultiSortState {
    pub open: bool,
    pub levels: Vec<SortLevel>,
    pub has_headers: bool,
    pub case_sensitive: bool,
}

impl Default for MultiSortState {
    fn default() -> Self {
        Self {
            open: false,
            levels: vec![SortLevel { col: 0, ascending: true }],
            has_headers: true,
            case_sensitive: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GoalSeekState {
    pub open: bool,
    pub target_ref: String,
    pub target_val: String,
    pub changing_ref: String,
    pub feedback: String,
}

impl Default for GoalSeekState {
    fn default() -> Self {
        Self {
            open: false,
            target_ref: "F2".into(),
            target_val: "118000".into(),
            changing_ref: "B2".into(),
            feedback: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PivotPaneState {
    pub open: bool,
    pub source_r1: usize,
    pub source_c1: usize,
    pub row_col: usize,
    pub value_col: usize,
    pub agg: PivotAgg,
    pub filter_col: Option<usize>,
    pub filter_value: String,
}

impl Default for PivotPaneState {
    fn default() -> Self {
        Self {
            open: false,
            source_r1: 3,
            source_c1: 5,
            row_col: 2,
            value_col: 1,
            agg: PivotAgg::Sum,
            filter_col: None,
            filter_value: "(All)".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartStudioTab {
    #[default]
    Recommended,
    AllCharts,
}

#[derive(Clone, Debug)]
pub struct NewChartDialogState {
    pub open: bool,
    pub title: String,
    pub kind: CalcChartType,
    pub show_legend: bool,
    pub show_gridlines: bool,
    pub show_data_labels: bool,
    pub show_trendline: bool,
    pub show_data_table: bool,
    pub show_error_bars: bool,
    pub show_r_squared: bool,
    pub show_secondary_axis: bool,
    pub axis_min_s: String,
    pub axis_max_s: String,
    pub chart_style_idx: usize,
    pub legend_pos: ChartLegendPos,
    pub palette_idx: usize,
    pub x_axis_title: String,
    pub y_axis_title: String,
    pub switch_row_col: bool,
    pub tab: ChartStudioTab,
    pub selected_category: String,
}

impl Default for NewChartDialogState {
    fn default() -> Self {
        Self {
            open: false,
            title: "Chart".into(),
            kind: CalcChartType::Column,
            show_legend: true,
            show_gridlines: true,
            show_data_labels: false,
            show_trendline: false,
            show_data_table: false,
            show_error_bars: false,
            show_r_squared: false,
            show_secondary_axis: false,
            axis_min_s: String::new(),
            axis_max_s: String::new(),
            chart_style_idx: 0,
            legend_pos: ChartLegendPos::Bottom,
            palette_idx: 0,
            x_axis_title: String::new(),
            y_axis_title: String::new(),
            switch_row_col: false,
            tab: ChartStudioTab::Recommended,
            selected_category: "Column".into(),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// AutoFilter, Validation, Sort, Goal Seek & PivotTable Dialogs
// ─────────────────────────────────────────────────────────────────────────────

/// Per-column **AutoFilter** dropdown popup anchored beneath the header cell.
fn calc_accent_green(pal: &Palette) -> Color32 {
    if pal.is_dark {
        Color32::from_rgb(0x34, 0xD3, 0x99)
    } else {
        Color32::from_rgb(0x10, 0x7C, 0x41)
    }
}

fn calc_dialog_frame(pal: &Palette) -> egui::Frame {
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

fn calc_primary_btn(ui: &mut egui::Ui, pal: &Palette, label: &str) -> bool {
    let bg = calc_accent_green(pal);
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

fn col_looks_numeric(sheet: &Sheet, col: usize, has_headers: bool) -> bool {
    let start_r = usize::from(has_headers);
    let mut non_empty = 0usize;
    let mut numeric = 0usize;
    for r in start_r..start_r + 24 {
        let raw = sheet.get_raw(r, col).trim();
        if raw.is_empty() {
            continue;
        }
        non_empty += 1;
        let cleaned = raw.trim_start_matches(['₹', '$']).replace(',', "");
        if cleaned.parse::<f64>().is_ok() {
            numeric += 1;
        }
    }
    numeric > 0 && numeric * 2 >= non_empty
}

fn sort_col_option_label(sheet: &Sheet, col: usize, has_headers: bool) -> String {
    let cl = col_label(col);
    if has_headers {
        let h = sheet.get_raw(0, col).trim();
        if !h.is_empty() {
            return format!("{cl} ({})", truncate_str(h, 20));
        }
    }
    format!("Col {cl}")
}

pub fn show_col_filter_popup(
    ctx: &egui::Context,
    st: &mut ColFilterPopupState,
    wb: &mut Workbook,
    si: usize,
) -> Option<ColFilterOutcome> {
    let mut outcome: Option<ColFilterOutcome> = None;
    let mut close_now = false;
    let col = st.col;
    let cur_key = (si, col);
    if let Some((prev_si, prev_col)) = st.last_draft_key
        && (prev_si, prev_col) != cur_key
    {
        clear_col_filter_draft(ctx, prev_si, prev_col);
        st.search.clear();
    }
    st.last_draft_key = Some(cur_key);

    let sheet = &wb.sheets[si];
    let Some(((r0, _), (r1, _))) = sheet.auto_filter else {
        clear_col_filter_draft(ctx, si, col);
        st.last_draft_key = None;
        st.just_opened = false;
        st.open = false;
        return None;
    };
    let hdr = {
        let h = sheet.get_raw(r0, col);
        if h.is_empty() { col_label(col) } else { h.to_string() }
    };
    let hdr_short = truncate_str(&hdr, 20);
    let has_active_filter = sheet.col_filters.contains_key(&col);
    let uniques = sheet.unique_col_values(wb, si, col, r0 + 1, r1.max(r0 + 1));

    let visuals = ctx.global_style().visuals.clone();
    let is_dark = visuals.dark_mode;
    let accent = if is_dark { Color32::from_rgb(0x34, 0xD3, 0x99) } else { Color32::from_rgb(0x10, 0x7C, 0x41) };
    let muted = if is_dark { Color32::from_rgb(0x9C, 0xA3, 0xAF) } else { Color32::from_rgb(0x64, 0x74, 0x8B) };
    let card_alt = visuals.faint_bg_color;
    let border = visuals.window_stroke.color;
    let danger = if is_dark { Color32::from_rgb(0xF8, 0x71, 0x71) } else { Color32::from_rgb(0xB9, 0x1C, 0x1C) };

    let screen = ctx.content_rect();
    let est_size = Vec2::new(268.0, 368.0);
    let clamped_pos = Pos2::new(
        st.anchor.x.clamp(screen.min.x + 4.0, (screen.max.x - est_size.x - 4.0).max(screen.min.x + 4.0)),
        st.anchor.y.clamp(screen.min.y + 4.0, (screen.max.y - est_size.y - 4.0).max(screen.min.y + 4.0)),
    );

    let draft_id = egui::Id::unique(("bo-calc-af-draft", si, col));
    let area_resp = egui::Area::new(egui::Id::unique("bo-calc-autofilter-popup"))
        .fixed_pos(clamped_pos)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .corner_radius(CornerRadius::same(8))
                .stroke(Stroke::new(1.0, border))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width(244.0);
                    ui.set_max_width(300.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("Filter: {hdr_short}")).strong());
                        if has_active_filter {
                            egui::Frame::NONE
                                .fill(Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36))
                                .stroke(Stroke::new(1.0, accent))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(egui::Margin::symmetric(5, 1))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new("ACTIVE").size(9.0).strong().color(accent));
                                });
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").on_hover_text("Close").clicked() {
                                close_now = true;
                            }
                        });
                    });
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        if ui.small_button("Sort A→Z").clicked() {
                            outcome = Some(ColFilterOutcome::Sort { col, ascending: true });
                            close_now = true;
                        }
                        if ui.small_button("Sort Z→A").clicked() {
                            outcome = Some(ColFilterOutcome::Sort { col, ascending: false });
                            close_now = true;
                        }
                        if ui.add_enabled(has_active_filter, egui::Button::new("Clear Filter").small()).clicked() {
                            wb.sheets[si].col_filters.remove(&col);
                            outcome = Some(ColFilterOutcome::Message(format!("Cleared filter on {hdr}")));
                            close_now = true;
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let search_w = if st.search.is_empty() { 232.0 } else { 206.0 };
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut st.search)
                                .id(egui::Id::unique(("bo-calc-af-search", si, col)))
                                .hint_text("Search values…")
                                .desired_width(search_w),
                        );
                        if st.just_opened {
                            resp.request_focus();
                        }
                        if !st.search.is_empty() && ui.small_button("×").on_hover_text("Clear search").clicked() {
                            st.search.clear();
                        }
                    });
                    let q = st.search.trim().to_lowercase();

                    let all_set: BTreeSet<String> = uniques.iter().cloned().collect();
                    let mut current: BTreeSet<String> = ctx
                        .data(|d| d.get_temp::<BTreeSet<String>>(draft_id))
                        .unwrap_or_else(|| {
                            wb.sheets[si]
                                .col_filters
                                .get(&col)
                                .cloned()
                                .unwrap_or_else(|| all_set.clone())
                        });

                    let mut changed = false;
                    let matching_vals: Vec<String> = uniques
                        .iter()
                        .filter(|val| q.is_empty() || val.to_lowercase().contains(&q))
                        .cloned()
                        .collect();
                    let matching_selected = matching_vals.iter().filter(|v| current.contains(*v)).count();
                    let total_unique = uniques.len();
                    let count_text = if q.is_empty() {
                        format!("{total_unique} unique  ·  {} selected", current.len())
                    } else {
                        format!("{} of {total_unique} match  ·  {matching_selected} selected", matching_vals.len())
                    };

                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        if ui.small_button("Select All").clicked() {
                            for v in &matching_vals {
                                current.insert(v.clone());
                            }
                            changed = true;
                        }
                        if ui.small_button("Clear All").clicked() {
                            for v in &matching_vals {
                                current.remove(v);
                            }
                            changed = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(count_text).size(10.0).color(muted));
                        });
                    });

                    egui::Frame::NONE
                        .fill(card_alt)
                        .stroke(Stroke::new(1.0, border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(6, 4))
                        .show(ui, |ui| {
                            if matching_vals.is_empty() {
                                ui.label(egui::RichText::new("No matching values.").size(10.5).color(muted));
                            } else {
                                egui::ScrollArea::vertical()
                                    .id_salt(("bo-calc-af-scroll", si, col))
                                    .max_height(180.0)
                                    .show(ui, |ui| {
                                        for val in &matching_vals {
                                            let lbl = if val.is_empty() { "(Blanks)" } else { val.as_str() };
                                            let mut chk = current.contains(val);
                                            if ui.checkbox(&mut chk, lbl).changed() {
                                                if chk {
                                                    current.insert(val.clone());
                                                } else {
                                                    current.remove(val);
                                                }
                                                changed = true;
                                            }
                                        }
                                    });
                            }
                        });
                    if changed {
                        ctx.data_mut(|d| d.insert_temp(draft_id, current.clone()));
                    }
                    if current.is_empty() {
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new("0 values selected — all data rows will be hidden.").size(9.8).color(danger));
                    }
                    ui.add_space(4.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        let apply_fg = if is_dark { Color32::from_rgb(0x05, 0x2E, 0x16) } else { Color32::WHITE };
                        let apply_clicked = ui
                            .add(
                                egui::Button::new(egui::RichText::new("Apply").color(apply_fg).strong())
                                    .fill(accent)
                                    .corner_radius(CornerRadius::same(4)),
                            )
                            .clicked();
                        if apply_clicked || ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                            if !q.is_empty() {
                                let searched: BTreeSet<String> = matching_vals.iter().cloned().collect();
                                current = current.intersection(&searched).cloned().collect();
                            }
                            if current.len() == all_set.len() {
                                wb.sheets[si].col_filters.remove(&col);
                                outcome = Some(ColFilterOutcome::Message(format!("Cleared filter on {hdr}")));
                            } else {
                                let n = current.len();
                                wb.sheets[si].col_filters.insert(col, current.clone());
                                outcome = Some(ColFilterOutcome::Message(format!("Applied filter on {hdr} ({n} value(s))")));
                            }
                            close_now = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close_now = true;
                        }
                    });
                });
        });

    let clicked_outside = !st.just_opened
        && ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| !area_resp.response.rect.contains(p));
    st.just_opened = false;

    if close_now || clicked_outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        clear_col_filter_draft(ctx, si, col);
        st.last_draft_key = None;
        st.just_opened = false;
        st.search.clear();
        st.open = false;
    }
    outcome
}

/// **Data Validation** dialog (Excel 2007 tabs: **Settings** · **Input Message** · **Error Alert**).
pub fn show_validation_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut ValidationDialogState,
    sheet: &mut Sheet,
    sel_range: MergeRange,
) -> Option<String> {
    let mut msg = None;
    let mut open = st.open;
    let mut close_now = false;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        close_now = true;
    }
    let accent = calc_accent_green(pal);
    let sub_bg = if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF8, 0xFA, 0xFC) };

    egui::Window::new(format!("Data Validation — {}", range_label(sel_range)))
        .id(egui::Id::unique("bo-calc-validation-dlg"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(430.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(calc_dialog_frame(pal))
        .show(ctx, |ui| {
            ui.set_min_width(400.0);
            ui.horizontal(|ui| {
                for (tab, label) in [
                    (ValidationTab::Settings, "Settings"),
                    (ValidationTab::InputMessage, "Input Message"),
                    (ValidationTab::ErrorAlert, "Error Alert"),
                ] {
                    ui.selectable_value(&mut st.tab, tab, label);
                }
            });
            ui.separator();
            ui.add_space(4.0);

            match st.tab {
                ValidationTab::Settings => {
                    ui.label(egui::RichText::new("Validation Criteria").strong().color(pal.ink));
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut st.kind, ValDraftKind::List, "Dropdown List");
                        ui.selectable_value(&mut st.kind, ValDraftKind::WholeBetween, "Whole #");
                        ui.selectable_value(&mut st.kind, ValDraftKind::DecimalBetween, "Decimal");
                        ui.selectable_value(&mut st.kind, ValDraftKind::TextMaxLen, "Text Length");
                    });
                    ui.add_space(6.0);
                    match st.kind {
                        ValDraftKind::List => {
                            ui.label("Allowed values (comma-separated):");
                            ui.add(
                                egui::TextEdit::singleline(&mut st.list_csv)
                                    .hint_text("e.g. Yes, No, Pending")
                                    .desired_width(380.0),
                            );
                            let count = st.list_csv.split(',').filter(|s| !s.trim().is_empty()).count();
                            ui.label(
                                egui::RichText::new(format!("{count} dropdown item(s) parsed."))
                                    .size(10.0)
                                    .color(pal.ink_muted),
                            );
                        }
                        ValDraftKind::WholeBetween | ValDraftKind::DecimalBetween => {
                            ui.horizontal(|ui| {
                                ui.label("Minimum:");
                                ui.add(egui::TextEdit::singleline(&mut st.min_s).desired_width(100.0));
                                ui.add_space(10.0);
                                ui.label("Maximum:");
                                ui.add(egui::TextEdit::singleline(&mut st.max_s).desired_width(100.0));
                            });
                        }
                        ValDraftKind::TextMaxLen => {
                            ui.horizontal(|ui| {
                                ui.label("Maximum characters:");
                                ui.add(egui::TextEdit::singleline(&mut st.max_s).desired_width(90.0));
                            });
                        }
                    }
                    ui.add_space(4.0);
                    ui.checkbox(&mut st.allow_blank, "Ignore blank cells");
                }
                ValidationTab::InputMessage => {
                    ui.checkbox(&mut st.show_input_msg, "Show input message when cell is selected");
                    ui.add_space(6.0);
                    ui.add_enabled_ui(st.show_input_msg, |ui| {
                        ui.label("Title:");
                        ui.add(
                            egui::TextEdit::singleline(&mut st.input_title)
                                .hint_text("e.g. GST Rate")
                                .desired_width(380.0),
                        );
                        ui.add_space(4.0);
                        ui.label("Input message:");
                        ui.add(
                            egui::TextEdit::multiline(&mut st.prompt)
                                .hint_text("Optional guidance shown when the cell is selected")
                                .desired_rows(3)
                                .desired_width(380.0),
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Maps directly to DataValidationRule.input_title, input_msg, and prompt (exported to .xlsx).")
                            .size(10.0)
                            .color(pal.ink_muted),
                    );
                }
                ValidationTab::ErrorAlert => {
                    ui.checkbox(&mut st.show_error_alert, "Show error alert after invalid data is entered");
                    ui.add_space(6.0);
                    ui.add_enabled_ui(st.show_error_alert, |ui| {
                        ui.label(egui::RichText::new("Style:").strong());
                        ui.horizontal(|ui| {
                            for (style, badge, label, col) in [
                                (ValidationErrorStyle::Stop, "STOP", "Stop", pal.danger),
                                (ValidationErrorStyle::Warning, "WARN", "Warning", pal.warning),
                                (ValidationErrorStyle::Information, "INFO", "Information", pal.accent),
                            ] {
                                let selected = st.error_style == style;
                                let bg = if selected {
                                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 34)
                                } else {
                                    sub_bg
                                };
                                let stroke = if selected { Stroke::new(1.5, col) } else { Stroke::new(1.0, pal.divider) };
                                let resp = egui::Frame::NONE
                                    .fill(bg)
                                    .stroke(stroke)
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(egui::Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new(badge).size(9.0).strong().color(col));
                                            ui.label(egui::RichText::new(label).size(11.0).color(pal.ink));
                                        });
                                    })
                                    .response
                                    .interact(egui::Sense::click());
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    st.error_style = style;
                                }
                            }
                        });
                        let style_hint = match st.error_style {
                            ValidationErrorStyle::Stop => "Prevents invalid entries completely (Retry / Cancel).",
                            ValidationErrorStyle::Warning => "Warns before accepting an invalid entry (Yes / No / Cancel).",
                            ValidationErrorStyle::Information => "Informs the user while accepting the entered value (OK / Cancel).",
                        };
                        ui.label(egui::RichText::new(style_hint).size(10.0).color(pal.ink_muted));
                        ui.add_space(4.0);
                        ui.label("Title:");
                        ui.add(
                            egui::TextEdit::singleline(&mut st.error_title)
                                .hint_text("e.g. Invalid Entry")
                                .desired_width(380.0),
                        );
                        ui.add_space(4.0);
                        ui.label("Error message:");
                        ui.add(
                            egui::TextEdit::multiline(&mut st.error_msg)
                                .hint_text("Optional custom message shown when validation fails")
                                .desired_rows(3)
                                .desired_width(380.0),
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Note: Title & error message map to DataValidationRule.error_title / error_msg. The workbook engine does not yet store error_style, so Stop blocking behavior is enforced on invalid edits.")
                            .size(9.8)
                            .color(pal.ink_muted),
                    );
                }
            }

            ui.add_space(6.0);
            let draft_summary = match st.kind {
                ValDraftKind::List => {
                    let items: Vec<&str> = st.list_csv.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
                    format!("Allow list [{}]", truncate_str(&items.join(", "), 48))
                }
                ValDraftKind::WholeBetween => format!(
                    "Allow whole number from {} to {}",
                    st.min_s.trim().parse::<i64>().unwrap_or(0),
                    st.max_s.trim().parse::<i64>().unwrap_or(100),
                ),
                ValDraftKind::DecimalBetween => format!(
                    "Allow decimal from {} to {}",
                    st.min_s.trim().parse::<f64>().unwrap_or(0.0),
                    st.max_s.trim().parse::<f64>().unwrap_or(100.0),
                ),
                ValDraftKind::TextMaxLen => {
                    format!("Allow text up to {} character(s)", st.max_s.trim().parse::<usize>().unwrap_or(50))
                }
            };
            let blank_note = if st.allow_blank { "blanks allowed" } else { "blanks disallowed" };
            egui::Frame::NONE
                .fill(sub_bg)
                .stroke(Stroke::new(1.0, pal.divider))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width().max(360.0));
                    ui.label(egui::RichText::new(format!("Rule Preview ({})", range_label(sel_range))).size(10.0).strong().color(accent));
                    ui.label(egui::RichText::new(format!("{draft_summary}  ·  {blank_note}")).size(10.4).color(pal.ink));
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if calc_primary_btn(ui, pal, "Apply Rule") {
                    let kind = match st.kind {
                        ValDraftKind::List => ValidationKind::List(
                            st.list_csv.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
                        ),
                        ValDraftKind::WholeBetween => ValidationKind::WholeBetween(
                            st.min_s.trim().parse().unwrap_or(0),
                            st.max_s.trim().parse().unwrap_or(100),
                        ),
                        ValDraftKind::DecimalBetween => ValidationKind::DecimalBetween(
                            st.min_s.trim().parse().unwrap_or(0.0),
                            st.max_s.trim().parse().unwrap_or(100.0),
                        ),
                        ValDraftKind::TextMaxLen => ValidationKind::TextMaxLen(st.max_s.trim().parse().unwrap_or(50)),
                    };
                    let in_title = (st.show_input_msg && !st.input_title.trim().is_empty())
                        .then(|| st.input_title.trim().to_string());
                    let in_msg = (st.show_input_msg && !st.prompt.trim().is_empty())
                        .then(|| st.prompt.trim().to_string());
                    let err_title = (st.show_error_alert && !st.error_title.trim().is_empty())
                        .then(|| st.error_title.trim().to_string());
                    let err_msg = (st.show_error_alert && !st.error_msg.trim().is_empty())
                        .then(|| st.error_msg.trim().to_string());
                    sheet.validations.retain(|v| v.range != sel_range);
                    sheet.validations.push(DataValidationRule {
                        range: sel_range,
                        kind,
                        allow_blank: st.allow_blank,
                        prompt: in_msg.clone(),
                        error_msg: err_msg,
                        input_title: in_title,
                        input_msg: in_msg,
                        error_title: err_title,
                    });
                    msg = Some(format!("Applied Data Validation on {}", range_label(sel_range)));
                }
                if ui
                    .add_enabled(!sheet.validations.is_empty(), egui::Button::new("Clear All"))
                    .on_hover_text("Remove all Data Validation rules on this sheet")
                    .clicked()
                {
                    sheet.validations.clear();
                    msg = Some("Cleared all Data Validation rules".into());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        close_now = true;
                    }
                });
            });

            ui.separator();
            ui.label(egui::RichText::new(format!("Active Rules ({})", sheet.validations.len())).strong());
            if sheet.validations.is_empty() {
                ui.label(egui::RichText::new("No validation rules on this sheet.").size(10.5).color(pal.ink_muted));
            } else {
                let mut del = None;
                egui::ScrollArea::vertical()
                    .id_salt("bo-calc-val-rules-scroll")
                    .max_height(130.0)
                    .show(ui, |ui| {
                        for (i, v) in sheet.validations.iter().enumerate() {
                            let desc = match &v.kind {
                                ValidationKind::List(items) => format!("List [{}]", truncate_str(&items.join(", "), 28)),
                                ValidationKind::WholeBetween(a, b) => format!("Whole {a}..{b}"),
                                ValidationKind::DecimalBetween(a, b) => format!("Decimal {a}..{b}"),
                                ValidationKind::TextMaxLen(m) => format!("Max len {m}"),
                            };
                            let mut tags = Vec::new();
                            if !v.allow_blank {
                                tags.push("required");
                            }
                            if v.input_msg.is_some() || v.prompt.is_some() || v.input_title.is_some() {
                                tags.push("msg");
                            }
                            if v.error_msg.is_some() || v.error_title.is_some() {
                                tags.push("alert");
                            }
                            let tag_str = if tags.is_empty() {
                                String::new()
                            } else {
                                format!(" ({})", tags.join(", "))
                            };
                            let mut hover = String::new();
                            if let Some(t) = &v.input_title {
                                hover.push_str(&format!("Input: {t}\n"));
                            }
                            if let Some(m) = v.input_msg.as_ref().or(v.prompt.as_ref()) {
                                hover.push_str(&format!("{m}\n"));
                            }
                            if let Some(t) = &v.error_title {
                                hover.push_str(&format!("Error: {t}\n"));
                            }
                            if let Some(m) = &v.error_msg {
                                hover.push_str(m);
                            }
                            ui.horizontal(|ui| {
                                let lbl_resp = ui.label(
                                    egui::RichText::new(format!("{} • {desc}{tag_str}", range_label(v.range)))
                                        .size(10.8)
                                        .color(pal.ink),
                                );
                                if !hover.trim().is_empty() {
                                    lbl_resp.on_hover_text(hover.trim());
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Delete").clicked() {
                                        del = Some(i);
                                    }
                                });
                            });
                        }
                    });
                if let Some(i) = del {
                    sheet.validations.remove(i);
                    msg = Some("Removed Data Validation rule".into());
                }
            }
        });
    st.open = open && !close_now;
    msg
}

/// **Multi-Level Sort** dialog (up to 4 sort levels, columns A–IV). Returns `Some(levels)` when user clicks Sort.
pub fn show_multi_sort_dialog(
    ctx: &egui::Context,
    st: &mut MultiSortState,
    sheet: &Sheet,
) -> Option<Vec<SortLevel>> {
    let mut run = None;
    let mut cancel = false;
    let mut open = st.open;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && open {
        cancel = true;
    }
    let data_max_c = sheet.cells.keys().map(|(_, c)| *c).max().unwrap_or(5);
    let level_max_c = st.levels.iter().map(|l| l.col).max().unwrap_or(0);
    let max_c = data_max_c.max(level_max_c).min(255);
    let max_r = sheet.cells.keys().map(|(r, _)| *r).max().unwrap_or(0);

    let visuals = ctx.global_style().visuals.clone();
    let is_dark = visuals.dark_mode;
    let accent = if is_dark { Color32::from_rgb(0x34, 0xD3, 0x99) } else { Color32::from_rgb(0x10, 0x7C, 0x41) };
    let muted = if is_dark { Color32::from_rgb(0x9C, 0xA3, 0xAF) } else { Color32::from_rgb(0x64, 0x74, 0x8B) };
    let sub_bg = visuals.faint_bg_color;
    let divider = visuals.widgets.noninteractive.bg_stroke.color;

    egui::Window::new("Multi-Level Sort")
        .id(egui::Id::unique("bo-calc-multi-sort-dlg"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(470.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_min_width(440.0);
            ui.horizontal(|ui| {
                ui.checkbox(&mut st.has_headers, "My data has headers");
                ui.add_space(10.0);
                ui.checkbox(&mut st.case_sensitive, "Case sensitive");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("Cols A–{} ({} cols)", col_label(max_c), max_c + 1))
                            .size(10.0)
                            .color(muted),
                    );
                });
            });
            if !st.has_headers || st.case_sensitive {
                let mut notes = Vec::new();
                if !st.has_headers {
                    notes.push("Engine currently keeps row 1 fixed as header");
                }
                if st.case_sensitive {
                    notes.push("Engine sort currently compares text case-insensitively");
                }
                ui.label(egui::RichText::new(format!("Note: {}.", notes.join("; "))).size(9.8).color(muted));
            }
            ui.separator();
            ui.add_space(2.0);

            let mut remove_idx = None;
            let level_count = st.levels.len();
            for (i, lv) in st.levels.iter_mut().enumerate() {
                lv.col = lv.col.min(max_c);
                let is_num = col_looks_numeric(sheet, lv.col, st.has_headers);
                let asc_lbl = if is_num { "Smallest→Largest" } else { "A→Z" };
                let desc_lbl = if is_num { "Largest→Smallest" } else { "Z→A" };
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [56.0, 20.0],
                        egui::Label::new(egui::RichText::new(if i == 0 { "Sort by:" } else { "Then by:" }).strong()),
                    );
                    let cur_lbl = sort_col_option_label(sheet, lv.col, st.has_headers);
                    egui::ComboBox::from_id_salt(("bo-msort-col", i))
                        .width(156.0)
                        .selected_text(cur_lbl)
                        .show_ui(ui, |ui| {
                            for c in 0..=max_c {
                                let lbl = sort_col_option_label(sheet, c, st.has_headers);
                                ui.selectable_value(&mut lv.col, c, lbl);
                            }
                        });
                    ui.selectable_value(&mut lv.ascending, true, asc_lbl);
                    ui.selectable_value(&mut lv.ascending, false, desc_lbl);
                    if level_count > 1 && ui.small_button("×").on_hover_text("Remove level").clicked() {
                        remove_idx = Some(i);
                    }
                });
            }
            if let Some(i) = remove_idx {
                st.levels.remove(i);
            }
            ui.add_space(2.0);
            if st.levels.len() < 4 && ui.small_button("+ Add Level").clicked() {
                let next_c = (st.levels.last().map(|l| l.col + 1).unwrap_or(0)).min(max_c);
                st.levels.push(SortLevel { col: next_c, ascending: true });
            }

            ui.add_space(6.0);
            let mut summary_parts = Vec::with_capacity(st.levels.len());
            for (i, lv) in st.levels.iter().enumerate() {
                let col_name = sort_col_option_label(sheet, lv.col, st.has_headers);
                let is_num = col_looks_numeric(sheet, lv.col, st.has_headers);
                let dir = match (is_num, lv.ascending) {
                    (true, true) => "Smallest→Largest",
                    (true, false) => "Largest→Smallest",
                    (false, true) => "A→Z",
                    (false, false) => "Z→A",
                };
                let prefix = if i == 0 { "Sort by" } else { "then by" };
                summary_parts.push(format!("{prefix} {col_name} (Values, {dir})"));
            }
            let row_info = if max_r < 2 {
                "Not enough data rows to sort (need at least 2 data rows below row 1).".to_string()
            } else if st.has_headers {
                format!("Data rows: 2–{}  (Row 1 treated as headers)", max_r + 1)
            } else {
                format!("Sheet rows: 1–{}  (header row excluded by engine)", max_r + 1)
            };
            egui::Frame::NONE
                .fill(sub_bg)
                .stroke(Stroke::new(1.0, divider))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width().max(410.0));
                    ui.label(egui::RichText::new("Sort Summary").size(10.0).strong().color(accent));
                    ui.label(egui::RichText::new(summary_parts.join(", ")).size(10.6));
                    ui.label(egui::RichText::new(row_info).size(9.8).color(muted));
                });

            ui.add_space(6.0);
            ui.separator();
            ui.horizontal(|ui| {
                let fg = if is_dark { Color32::from_rgb(0x05, 0x2E, 0x16) } else { Color32::WHITE };
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("Sort Now").color(fg).strong())
                            .fill(accent)
                            .corner_radius(CornerRadius::same(4)),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    run = Some(st.levels.clone());
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    st.open = open && !cancel && run.is_none();
    run
}

/// **Goal Seek** What-If Analysis dialog. Returns `Some(status)` on successful solve.
pub fn show_goal_seek_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut GoalSeekState,
    wb: &mut Workbook,
    si: usize,
) -> Option<String> {
    let mut solved_msg = None;
    let mut open = st.open;
    egui::Window::new("Goal Seek — What-If Analysis")
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(320.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Set cell:");
                ui.add(egui::TextEdit::singleline(&mut st.target_ref).desired_width(80.0));
            });
            ui.horizontal(|ui| {
                ui.label("To value:");
                ui.add(egui::TextEdit::singleline(&mut st.target_val).desired_width(110.0));
            });
            ui.horizontal(|ui| {
                ui.label("By changing cell:");
                ui.add(egui::TextEdit::singleline(&mut st.changing_ref).desired_width(80.0));
            });
            ui.add_space(6.0);
            if ui.button("Solve").clicked() {
                match (parse_cell_ref(&st.target_ref), st.target_val.trim().parse::<f64>(), parse_cell_ref(&st.changing_ref)) {
                    (Some(tc), Ok(tv), Some(cc)) => match goal_seek(wb, si, tc, tv, cc) {
                        Ok(x) => {
                            let m = format!("Goal Seek found {} = {x:.2}", st.changing_ref.to_uppercase());
                            st.feedback = m.clone();
                            solved_msg = Some(m);
                        }
                        Err(e) => st.feedback = e,
                    },
                    _ => st.feedback = "Enter valid A1 cell refs and a numeric target value.".into(),
                }
            }
            if !st.feedback.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&st.feedback).size(10.8).color(pal.ink));
            }
        });
    st.open = open;
    solved_msg
}

/// Interactive **PivotTable Fields** right-docked MS Excel Side Pane.
pub fn show_pivot_pane(
    ui: &mut egui::Ui,
    pal: &Palette,
    st: &mut PivotPaneState,
    wb: &mut Workbook,
    si: usize,
) -> Option<String> {
    let mut msg = None;
    let mut close_now = false;
    let max_c = wb.sheets[si].cells.keys().map(|(_, c)| *c).max().unwrap_or(5).min(25);
    let max_r = wb.sheets[si].cells.keys().map(|(r, _)| *r).max().unwrap_or(3).max(1);
    st.source_r1 = st.source_r1.clamp(1, max_r);
    st.source_c1 = st.source_c1.clamp(0, max_c);
    st.row_col = st.row_col.min(max_c);
    st.value_col = st.value_col.min(max_c);

    egui::Panel::right("bo-calc-pivot-pane")
        .exact_size(292.0)
        .frame(
            egui::Frame::NONE
                .fill(if pal.is_dark { pal.card } else { Color32::from_rgb(0xFA, 0xF9, 0xF8) })
                .stroke(Stroke::new(1.0, pal.border))
                .inner_margin(egui::Margin::symmetric(12, 10)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("PivotTable Fields").size(13.5).strong().color(if pal.is_dark { Color32::from_rgb(0x34, 0xD3, 0x99) } else { Color32::from_rgb(0x10, 0x7C, 0x41) }));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("×").on_hover_text("Close pane").clicked() {
                        close_now = true;
                    }
                });
            });
            ui.separator();
            let col_name = |c: usize| -> String {
                let h = wb.sheets[si].get_raw(0, c);
                if h.is_empty() { col_label(c) } else { format!("{} — {h}", col_label(c)) }
            };
            ui.label(egui::RichText::new(format!("Source: A1:{}{}", col_label(st.source_c1), st.source_r1 + 1)).size(10.5).color(pal.ink_muted));
            ui.horizontal(|ui| {
                ui.label("Row Labels:");
                egui::ComboBox::from_id_salt("bo-pivot-row")
                    .selected_text(col_name(st.row_col))
                    .show_ui(ui, |ui| {
                        for c in 0..=max_c {
                            ui.selectable_value(&mut st.row_col, c, col_name(c));
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Values:");
                egui::ComboBox::from_id_salt("bo-pivot-val")
                    .selected_text(col_name(st.value_col))
                    .show_ui(ui, |ui| {
                        for c in 0..=max_c {
                            ui.selectable_value(&mut st.value_col, c, col_name(c));
                        }
                    });
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Summarize by:");
                for (a, lbl) in PivotAgg::ALL {
                    ui.selectable_value(&mut st.agg, a, lbl);
                }
            });

            let spec = PivotSpec {
                source: ((0, 0), (st.source_r1, st.source_c1)),
                row_col: st.row_col,
                value_col: st.value_col,
                agg: st.agg,
                filter_col: st.filter_col,
                filter_value: Some(st.filter_value.clone()),
            };
            let (hdrs, rows) = wb.compute_pivot(si, &spec);

            ui.separator();
            ui.label(egui::RichText::new("Live Preview").strong());
            egui::ScrollArea::both()
                .id_salt("bo-pivot-preview-scroll")
                .max_height(260.0)
                .show(ui, |ui| {
                    egui::Grid::new("bo-pivot-preview").striped(true).show(ui, |ui| {
                        for h in &hdrs {
                            ui.label(egui::RichText::new(h).strong());
                        }
                        ui.end_row();
                        for row in &rows {
                            for cell in row {
                                ui.label(cell);
                            }
                            ui.end_row();
                        }
                    });
                });

            ui.add_space(8.0);
            if ui.button("Insert as Pivot Sheet").clicked() {
                let name = format!("Pivot{}", wb.sheets.len() + 1);
                let mut ps = Sheet::new(&name);
                for (c, h) in hdrs.iter().enumerate() {
                    ps.set_raw(0, c, h.clone());
                    ps.set_style(0, c, CellStyle { bold: true, fill_rgb: Some([0x14, 0x53, 0x2D]), text_rgb: Some([0xFF, 0xFF, 0xFF]), ..Default::default() });
                }
                for (r, row) in rows.iter().enumerate() {
                    let is_gt = r + 1 == rows.len();
                    for (c, val) in row.iter().enumerate() {
                        ps.set_raw(r + 1, c, val.clone());
                        if is_gt {
                            ps.set_style(r + 1, c, CellStyle { bold: true, ..Default::default() });
                        }
                    }
                }
                ps.col_widths.insert(0, 170.0);
                ps.col_widths.insert(1, 140.0);
                wb.sheets.push(ps);
                wb.active_sheet = wb.sheets.len() - 1;
                msg = Some(format!("Inserted PivotTable sheet \"{name}\""));
                close_now = true;
            }
        });
    st.open = !close_now;
    msg
}

// ─────────────────────────────────────────────────────────────────────────────
// Master Pure-egui Vector Renderer for ALL 28 Excel Chart Types
// ─────────────────────────────────────────────────────────────────────────────

fn draw_chart_canvas(
    p: &egui::Painter,
    plot_rect: Rect,
    def: &CalcChartDef,
    data: &ExtractedChartData,
    theme: &ChartTheme,
    is_mini: bool,
) {
    let p = p.with_clip_rect(plot_rect);
    let font_sz = if is_mini { 7.5 } else { 8.4 };

    // Plot area background
    if theme.plot_bg.a() > 0 && theme.plot_bg != theme.bg {
        p.rect_filled(plot_rect, CornerRadius::same(2), theme.plot_bg);
    }

    if data.series.is_empty() {
        p.text(plot_rect.center(), Align2::CENTER_CENTER, "No visible data series", FontId::proportional(10.0), theme.muted);
        return;
    }

    let cats = &data.cats;
    let series_data = &data.series;
    let colors = &theme.colors;
    let is_100 = matches!(def.kind, CalcChartType::StackedColumn100 | CalcChartType::StackedBar100 | CalcChartType::StackedArea100);
    let is_stacked = matches!(
        def.kind,
        CalcChartType::StackedColumn | CalcChartType::StackedColumn100
            | CalcChartType::StackedBar | CalcChartType::StackedBar100
            | CalcChartType::StackedLine
            | CalcChartType::StackedArea | CalcChartType::StackedArea100
    );
    let is_horizontal_bar = matches!(def.kind, CalcChartType::Bar | CalcChartType::StackedBar | CalcChartType::StackedBar100);
    let has_secondary = def.kind == CalcChartType::Combo && def.show_secondary_axis && series_data.len() > 1;

    // Reserve optional Data Table strip beneath the plot area (cartesian charts).
    let show_table = def.show_data_table
        && !is_mini
        && !cats.is_empty()
        && plot_rect.height() > 140.0
        && !matches!(def.kind, CalcChartType::Pie | CalcChartType::ExplodedPie | CalcChartType::Doughnut | CalcChartType::Radar | CalcChartType::RadarFilled | CalcChartType::Sunburst | CalcChartType::Treemap | CalcChartType::Funnel);
    let table_h = if show_table { ((series_data.len() + 1) as f32 * 14.0 + 4.0).min(78.0) } else { 0.0 };
    let chart_rect = Rect::from_min_max(plot_rect.min, Pos2::new(plot_rect.max.x, (plot_rect.max.y - table_h).max(plot_rect.min.y + 40.0)));

    // Compute value bounds across series.
    let (raw_lo, raw_hi) = if is_100 {
        (0.0, 100.0)
    } else if is_stacked {
        let mut lo = 0.0f64;
        let mut hi = 0.0f64;
        for ci in 0..cats.len() {
            let mut pos_sum = 0.0f64;
            let mut neg_sum = 0.0f64;
            for (_, _, vs) in series_data {
                let v = vs.get(ci).copied().unwrap_or(0.0);
                if v >= 0.0 { pos_sum += v; } else { neg_sum += v; }
            }
            hi = hi.max(pos_sum);
            lo = lo.min(neg_sum);
        }
        (lo, hi)
    } else if def.kind == CalcChartType::Waterfall {
        let mut acc = 0.0f64;
        let mut lo = 0.0f64;
        let mut hi = 0.0f64;
        if let Some((_, _, vals)) = series_data.first() {
            for &v in vals {
                acc += v;
                lo = lo.min(acc).min(v);
                hi = hi.max(acc).max(v);
            }
        }
        (lo, hi)
    } else if def.kind == CalcChartType::Histogram {
        let all: Vec<f64> = series_data.iter().flat_map(|(_, _, vs)| vs.iter().copied()).collect();
        let bins = histogram_bins(&all);
        let hi = bins.iter().map(|(_, _, c)| *c as f64).fold(1.0f64, f64::max);
        (0.0, hi)
    } else if def.kind == CalcChartType::Combo && has_secondary {
        let lo = series_data[0].2.iter().copied().fold(0.0f64, f64::min);
        let hi = series_data[0].2.iter().copied().fold(0.0f64, f64::max);
        (lo, hi)
    } else if matches!(def.kind, CalcChartType::Scatter | CalcChartType::ScatterLines | CalcChartType::Bubble) && series_data.len() >= 2 {
        let ys: Vec<f64> = series_data.iter().skip(1).take(if def.kind == CalcChartType::Bubble { 1 } else { usize::MAX }).flat_map(|(_, _, v)| v.iter().copied()).collect();
        (ys.iter().copied().fold(0.0f64, f64::min), ys.iter().copied().fold(0.0f64, f64::max))
    } else {
        let lo = series_data.iter().flat_map(|(_, _, vs)| vs.iter().copied()).fold(0.0f64, f64::min);
        let hi = series_data.iter().flat_map(|(_, _, vs)| vs.iter().copied()).fold(0.0f64, f64::max);
        (lo, hi)
    };

    let (y_min, y_max) = if is_100 { (0.0, 100.0) } else { nice_bounds(raw_lo, raw_hi, def.axis_min, def.axis_max) };
    let y_span = (y_max - y_min).max(1e-9);

    let (sec_min, sec_max) = if has_secondary {
        let s_lo = series_data[1..].iter().flat_map(|(_, _, v)| v.iter().copied()).fold(0.0f64, f64::min);
        let s_hi = series_data[1..].iter().flat_map(|(_, _, v)| v.iter().copied()).fold(0.0f64, f64::max);
        nice_bounds(s_lo, s_hi, None, None)
    } else {
        (y_min, y_max)
    };
    let sec_span = (sec_max - sec_min).max(1e-9);

    let left_pad = if is_horizontal_bar {
        if is_mini { 38.0 } else { 58.0 }
    } else if !def.y_axis_title.is_empty() && !is_mini {
        48.0
    } else if is_mini {
        26.0
    } else {
        36.0
    };
    let right_pad = if has_secondary { if is_mini { 26.0 } else { 36.0 } } else { 10.0 };
    let top_pad = if is_mini { 8.0 } else { 14.0 };
    let bot_pad = if is_mini { 14.0 } else { 20.0 };
    let inner = Rect::from_min_max(
        Pos2::new(chart_rect.min.x + left_pad, chart_rect.min.y + top_pad),
        Pos2::new((chart_rect.max.x - right_pad).max(chart_rect.min.x + left_pad + 30.0), (chart_rect.max.y - bot_pad).max(chart_rect.min.y + top_pad + 26.0)),
    );

    let map_y = |v: f64| -> f32 {
        let t = ((v - y_min) / y_span).clamp(-0.02, 1.02) as f32;
        inner.max.y - t * inner.height()
    };
    let map_y_sec = |v: f64| -> f32 {
        let t = ((v - sec_min) / sec_span).clamp(-0.02, 1.02) as f32;
        inner.max.y - t * inner.height()
    };
    let map_x_val = |v: f64| -> f32 {
        let t = ((v - y_min) / y_span).clamp(-0.02, 1.02) as f32;
        inner.min.x + t * inner.width()
    };
    let zero_y = map_y(0.0f64.clamp(y_min, y_max));
    let zero_x = map_x_val(0.0f64.clamp(y_min, y_max));

    if !def.y_axis_title.is_empty() && !is_mini && !matches!(def.kind, CalcChartType::Pie | CalcChartType::ExplodedPie | CalcChartType::Doughnut | CalcChartType::Radar | CalcChartType::RadarFilled | CalcChartType::Sunburst | CalcChartType::Treemap | CalcChartType::Funnel) {
        p.text(Pos2::new(chart_rect.min.x + 12.0, inner.center().y), Align2::CENTER_CENTER, truncate_str(&def.y_axis_title, 10), FontId::proportional(7.6), theme.muted);
    }

    let is_cartesian = !matches!(
        def.kind,
        CalcChartType::Pie | CalcChartType::ExplodedPie | CalcChartType::Doughnut
            | CalcChartType::Radar | CalcChartType::RadarFilled
            | CalcChartType::Treemap | CalcChartType::Sunburst | CalcChartType::Funnel
    );

    // Gridlines & axis ticks
    if is_cartesian && def.show_gridlines {
        if is_horizontal_bar {
            for g in 0..=4 {
                let f = g as f64 / 4.0;
                let x = inner.min.x + f as f32 * inner.width();
                let val = y_min + y_span * f;
                p.line_segment([Pos2::new(x, inner.min.y), Pos2::new(x, inner.max.y)], Stroke::new(0.6, theme.grid));
                let lbl = if is_100 { format!("{:.0}%", val) } else { fmt_short_val(val) };
                p.text(Pos2::new(x, inner.max.y + 8.0), Align2::CENTER_CENTER, lbl, FontId::proportional(font_sz - 0.6), theme.muted);
            }
            if y_min < 0.0 && y_max > 0.0 {
                p.line_segment([Pos2::new(zero_x, inner.min.y), Pos2::new(zero_x, inner.max.y)], Stroke::new(1.0, theme.muted));
            }
        } else {
            for g in 0..=4 {
                let f = g as f64 / 4.0;
                let y = inner.max.y - f as f32 * inner.height();
                let val = y_min + y_span * f;
                p.line_segment([Pos2::new(inner.min.x, y), Pos2::new(inner.max.x, y)], Stroke::new(0.6, theme.grid));
                let lbl = if is_100 { format!("{:.0}%", val) } else { fmt_short_val(val) };
                p.text(Pos2::new(inner.min.x - 4.0, y), Align2::RIGHT_CENTER, lbl, FontId::proportional(font_sz - 0.6), theme.muted);
                if has_secondary {
                    let sval = sec_min + sec_span * f;
                    let scol = colors[series_data[1].0 % colors.len()];
                    p.text(Pos2::new(inner.max.x + 4.0, y), Align2::LEFT_CENTER, fmt_short_val(sval), FontId::proportional(font_sz - 0.6), scol);
                }
            }
            if y_min < 0.0 && y_max > 0.0 {
                p.line_segment([Pos2::new(inner.min.x, zero_y), Pos2::new(inner.max.x, zero_y)], Stroke::new(1.0, theme.muted));
            }
        }
    }

    let max_cat_lbls = ((inner.width() / 36.0).floor() as usize).max(2);
    let cat_step = if cats.len() > max_cat_lbls { (cats.len() + max_cat_lbls - 1) / max_cat_lbls } else { 1 };

    // Track first series regression info for optional R² badge.
    let mut trend_badge: Option<(String, Color32)> = None;

    match def.kind {
        // ── Column & Combo ───────────────────────────────────────────────────
        CalcChartType::Column | CalcChartType::Combo => {
            let n_cat = cats.len().max(1);
            let bar_series_cnt = if def.kind == CalcChartType::Combo && series_data.len() > 1 { 1 } else { series_data.len().max(1) };
            let group_w = inner.width() / n_cat as f32;
            let bar_w = (group_w * 0.68 / bar_series_cnt as f32).max(3.0);
            for (ci, cat) in cats.iter().enumerate() {
                for si2 in 0..bar_series_cnt {
                    if let Some((orig_i, _, vals)) = series_data.get(si2) {
                        let v = vals.get(ci).copied().unwrap_or(0.0);
                        let yv = map_y(v);
                        let (yt, yb) = (yv.min(zero_y), yv.max(zero_y).max(yv.min(zero_y) + 1.0));
                        let x0 = inner.min.x + ci as f32 * group_w + group_w * 0.16 + si2 as f32 * bar_w;
                        let r = Rect::from_min_max(Pos2::new(x0, yt), Pos2::new((x0 + bar_w - 1.0).max(x0 + 1.5), yb));
                        let col = colors[orig_i % colors.len()];
                        draw_styled_rect(&p, r, CornerRadius::same(1), col, theme);
                        if def.show_error_bars {
                            let sd = std_dev(vals);
                            if sd > 0.0 {
                                draw_error_bar(&p, r.center().x, map_y(v + sd), map_y(v - sd), theme.ink);
                            }
                        }
                        if def.show_data_labels && !is_mini {
                            let ly = if v >= 0.0 { r.min.y - 6.0 } else { r.max.y + 6.0 };
                            p.text(Pos2::new(r.center().x, ly), Align2::CENTER_CENTER, fmt_short_val(v), FontId::proportional(font_sz - 0.6), theme.ink);
                        }
                    }
                }
                if ci % cat_step == 0 {
                    p.text(Pos2::new(inner.min.x + (ci as f32 + 0.5) * group_w, inner.max.y + 9.0), Align2::CENTER_CENTER, truncate_str(cat, 9), FontId::proportional(font_sz), theme.muted);
                }
            }
            if def.kind == CalcChartType::Combo && series_data.len() > 1 {
                for (orig_i, _, vals) in series_data.iter().skip(1) {
                    let col = colors[orig_i % colors.len()];
                    let pts: Vec<Pos2> = vals
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let x = inner.min.x + (i as f32 + 0.5) * group_w;
                            let y = if has_secondary { map_y_sec(v) } else { map_y(v) };
                            Pos2::new(x, y)
                        })
                        .collect();
                    if pts.len() >= 2 {
                        p.add(egui::Shape::line(pts.clone(), Stroke::new(theme.stroke_w + 0.2, col)));
                    }
                    for (i, pt) in pts.iter().enumerate() {
                        p.circle_filled(*pt, 3.2, col);
                        p.circle_stroke(*pt, 3.2, Stroke::new(0.9, theme.bg));
                        if def.show_data_labels && !is_mini {
                            p.text(*pt + Vec2::new(0.0, -8.0), Align2::CENTER_CENTER, fmt_short_val(vals[i]), FontId::proportional(font_sz - 0.6), col);
                        }
                    }
                }
            }
        }

        // ── Stacked Column & 100% Stacked Column ─────────────────────────────
        CalcChartType::StackedColumn | CalcChartType::StackedColumn100 => {
            let n_cat = cats.len().max(1);
            let group_w = inner.width() / n_cat as f32;
            let bar_w = (group_w * 0.62).max(5.0);
            for (ci, cat) in cats.iter().enumerate() {
                let abs_tot: f64 = series_data.iter().map(|(_, _, vs)| vs.get(ci).copied().unwrap_or(0.0).abs()).sum();
                let mut pos_acc = 0.0f64;
                let mut neg_acc = 0.0f64;
                let x0 = inner.min.x + (ci as f32 + 0.5) * group_w - bar_w * 0.5;
                for (orig_i, _, vals) in series_data {
                    let raw = vals.get(ci).copied().unwrap_or(0.0);
                    let v = if is_100 {
                        if abs_tot < 1e-12 { 0.0 } else { raw.abs() / abs_tot * 100.0 }
                    } else {
                        raw
                    };
                    let (start, end) = if v >= 0.0 {
                        let s = pos_acc;
                        pos_acc += v;
                        (s, pos_acc)
                    } else {
                        let s = neg_acc;
                        neg_acc += v;
                        (s, neg_acc)
                    };
                    let y0 = map_y(start);
                    let y1 = map_y(end);
                    let r = Rect::from_min_max(Pos2::new(x0, y0.min(y1)), Pos2::new(x0 + bar_w, y0.max(y1)));
                    draw_styled_rect(&p, r, CornerRadius::ZERO, colors[orig_i % colors.len()], theme);
                    if def.show_data_labels && !is_mini && r.height() >= 11.0 {
                        let txt = if is_100 { format!("{:.0}%", v) } else { fmt_short_val(raw) };
                        let fg = if theme.outline_only { colors[orig_i % colors.len()] } else if is_light_color(colors[orig_i % colors.len()]) { Color32::BLACK } else { Color32::WHITE };
                        p.text(r.center(), Align2::CENTER_CENTER, txt, FontId::proportional(font_sz - 1.0), fg);
                    }
                }
                if def.show_data_labels && !is_mini && !is_100 {
                    p.text(Pos2::new(x0 + bar_w * 0.5, map_y(pos_acc) - 6.0), Align2::CENTER_CENTER, fmt_short_val(pos_acc + neg_acc), FontId::proportional(font_sz - 0.6), theme.ink);
                }
                if ci % cat_step == 0 {
                    p.text(Pos2::new(x0 + bar_w * 0.5, inner.max.y + 9.0), Align2::CENTER_CENTER, truncate_str(cat, 9), FontId::proportional(font_sz), theme.muted);
                }
            }
        }

        // ── Clustered Bar (Horizontal) ───────────────────────────────────────
        CalcChartType::Bar => {
            let n_cat = cats.len().max(1);
            let n_ser = series_data.len().max(1);
            let group_h = inner.height() / n_cat as f32;
            let bar_h = (group_h * 0.7 / n_ser as f32).max(3.0);
            for (ci, cat) in cats.iter().enumerate() {
                for (si2, (orig_i, _, vals)) in series_data.iter().enumerate() {
                    let v = vals.get(ci).copied().unwrap_or(0.0);
                    let xv = map_x_val(v);
                    let (xl, xr) = (xv.min(zero_x), xv.max(zero_x).max(xv.min(zero_x) + 1.5));
                    let y0 = inner.min.y + ci as f32 * group_h + group_h * 0.15 + si2 as f32 * bar_h;
                    let r = Rect::from_min_max(Pos2::new(xl, y0), Pos2::new(xr, (y0 + bar_h - 1.0).max(y0 + 1.5)));
                    draw_styled_rect(&p, r, CornerRadius::same(1), colors[orig_i % colors.len()], theme);
                    if def.show_data_labels && !is_mini {
                        let (lx, al) = if v >= 0.0 { (r.max.x + 3.0, Align2::LEFT_CENTER) } else { (r.min.x - 3.0, Align2::RIGHT_CENTER) };
                        p.text(Pos2::new(lx, r.center().y), al, fmt_short_val(v), FontId::proportional(font_sz - 0.6), theme.ink);
                    }
                }
                p.text(Pos2::new(inner.min.x - 5.0, inner.min.y + (ci as f32 + 0.5) * group_h), Align2::RIGHT_CENTER, truncate_str(cat, 9), FontId::proportional(font_sz), theme.muted);
            }
        }

        // ── Stacked Bar & 100% Stacked Bar ───────────────────────────────────
        CalcChartType::StackedBar | CalcChartType::StackedBar100 => {
            let n_cat = cats.len().max(1);
            let group_h = inner.height() / n_cat as f32;
            let bar_h = (group_h * 0.62).max(5.0);
            for (ci, cat) in cats.iter().enumerate() {
                let abs_tot: f64 = series_data.iter().map(|(_, _, vs)| vs.get(ci).copied().unwrap_or(0.0).abs()).sum();
                let mut pos_acc = 0.0f64;
                let mut neg_acc = 0.0f64;
                let y0 = inner.min.y + (ci as f32 + 0.5) * group_h - bar_h * 0.5;
                for (orig_i, _, vals) in series_data {
                    let raw = vals.get(ci).copied().unwrap_or(0.0);
                    let v = if is_100 {
                        if abs_tot < 1e-12 { 0.0 } else { raw.abs() / abs_tot * 100.0 }
                    } else {
                        raw
                    };
                    let (start, end) = if v >= 0.0 {
                        let s = pos_acc;
                        pos_acc += v;
                        (s, pos_acc)
                    } else {
                        let s = neg_acc;
                        neg_acc += v;
                        (s, neg_acc)
                    };
                    let x0 = map_x_val(start);
                    let x1 = map_x_val(end);
                    let r = Rect::from_min_max(Pos2::new(x0.min(x1), y0), Pos2::new(x0.max(x1), y0 + bar_h));
                    draw_styled_rect(&p, r, CornerRadius::ZERO, colors[orig_i % colors.len()], theme);
                }
                if def.show_data_labels && !is_mini && !is_100 {
                    p.text(Pos2::new(map_x_val(pos_acc) + 4.0, y0 + bar_h * 0.5), Align2::LEFT_CENTER, fmt_short_val(pos_acc + neg_acc), FontId::proportional(font_sz - 0.6), theme.ink);
                }
                p.text(Pos2::new(inner.min.x - 5.0, y0 + bar_h * 0.5), Align2::RIGHT_CENTER, truncate_str(cat, 9), FontId::proportional(font_sz), theme.muted);
            }
        }

        // ── Line, LineMarkers, StackedLine, Area, StackedArea, StackedArea100 ─
        CalcChartType::Line
        | CalcChartType::LineMarkers
        | CalcChartType::StackedLine
        | CalcChartType::Area
        | CalcChartType::StackedArea
        | CalcChartType::StackedArea100 => {
            let n_cat = cats.len().max(2);
            let is_area = matches!(def.kind, CalcChartType::Area | CalcChartType::StackedArea | CalcChartType::StackedArea100);
            let stack_it = matches!(def.kind, CalcChartType::StackedLine | CalcChartType::StackedArea | CalcChartType::StackedArea100);
            let cat_totals: Vec<f64> = (0..cats.len())
                .map(|ci| series_data.iter().map(|(_, _, vs)| vs.get(ci).copied().unwrap_or(0.0).abs()).sum::<f64>().max(1e-12))
                .collect();
            let mut prev_stack = vec![0.0f64; cats.len()];

            for (orig_i, _, vals) in series_data {
                let col = colors[orig_i % colors.len()];
                let y_vals: Vec<f64> = vals
                    .iter()
                    .enumerate()
                    .map(|(i, &raw)| {
                        let v = if is_100 {
                            raw.abs() / cat_totals.get(i).copied().unwrap_or(1.0) * 100.0
                        } else if stack_it {
                            raw.max(0.0)
                        } else {
                            raw
                        };
                        let base = if stack_it { prev_stack.get(i).copied().unwrap_or(0.0) } else { 0.0 };
                        base + v
                    })
                    .collect();
                let pts: Vec<Pos2> = y_vals
                    .iter()
                    .enumerate()
                    .map(|(i, &yv)| {
                        let x = inner.min.x + (i as f32 / (n_cat - 1).max(1) as f32) * inner.width();
                        Pos2::new(x, map_y(yv))
                    })
                    .collect();
                let base_pts: Vec<Pos2> = prev_stack
                    .iter()
                    .enumerate()
                    .map(|(i, &bv)| {
                        let x = inner.min.x + (i as f32 / (n_cat - 1).max(1) as f32) * inner.width();
                        let by = if stack_it { map_y(bv) } else { zero_y };
                        Pos2::new(x, by)
                    })
                    .collect();
                if is_area && pts.len() >= 2 {
                    let alpha = if theme.outline_only { 28 } else if stack_it { 130 } else { 68 };
                    let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha);
                    let mut mesh = egui::Mesh::default();
                    for i in 0..(pts.len() - 1) {
                        let b0 = base_pts.get(i).copied().unwrap_or(Pos2::new(pts[i].x, zero_y));
                        let b1 = base_pts.get(i + 1).copied().unwrap_or(Pos2::new(pts[i + 1].x, zero_y));
                        let base = mesh.vertices.len() as u32;
                        mesh.colored_vertex(pts[i], fill);
                        mesh.colored_vertex(pts[i + 1], fill);
                        mesh.colored_vertex(b1, fill);
                        mesh.colored_vertex(b0, fill);
                        mesh.add_triangle(base, base + 1, base + 2);
                        mesh.add_triangle(base, base + 2, base + 3);
                    }
                    p.add(egui::Shape::mesh(mesh));
                }
                if pts.len() >= 2 {
                    p.add(egui::Shape::line(pts.clone(), Stroke::new(theme.stroke_w, col)));
                }
                let show_dots = matches!(def.kind, CalcChartType::LineMarkers | CalcChartType::StackedLine);
                let sd = if def.show_error_bars { std_dev(vals) } else { 0.0 };
                for (i, &pt) in pts.iter().enumerate() {
                    if show_dots {
                        let rad = if is_mini { 2.8 } else { 3.8 };
                        p.circle_filled(pt, rad, col);
                        p.circle_stroke(pt, rad, Stroke::new(1.0, theme.bg));
                    }
                    if def.show_error_bars && sd > 0.0 && !stack_it {
                        let v = y_vals[i];
                        draw_error_bar(&p, pt.x, map_y(v + sd), map_y(v - sd), col);
                    }
                    if def.show_data_labels && !is_mini && i % cat_step == 0 {
                        let raw = vals.get(i).copied().unwrap_or(0.0);
                        p.text(pt + Vec2::new(0.0, -8.0), Align2::CENTER_CENTER, fmt_short_val(raw), FontId::proportional(font_sz - 0.8), col);
                    }
                }
                if stack_it {
                    prev_stack = y_vals;
                }
            }
            for (ci, cat) in cats.iter().enumerate().step_by(cat_step) {
                let x = inner.min.x + (ci as f32 / (n_cat - 1).max(1) as f32) * inner.width();
                p.text(Pos2::new(x, inner.max.y + 9.0), Align2::CENTER_CENTER, truncate_str(cat, 9), FontId::proportional(font_sz), theme.muted);
            }
        }

        // ── Pie, Exploded Pie & Multi-Ring Doughnut ──────────────────────────
        CalcChartType::Pie | CalcChartType::ExplodedPie | CalcChartType::Doughnut => {
            let center = chart_rect.center();
            let max_r = chart_rect.height().min(chart_rect.width()) * 0.42;
            if def.kind == CalcChartType::Doughnut && series_data.len() > 1 {
                // Multi-ring Doughnut: one concentric ring per visible series!
                let n_rings = series_data.len().min(4);
                let inner_hole = max_r * 0.34;
                let ring_w = ((max_r - inner_hole) / n_rings as f32).max(8.0);
                for (ri, (_, _, vals)) in series_data.iter().take(n_rings).enumerate() {
                    let r_in = inner_hole + ri as f32 * ring_w + 1.5;
                    let r_out = inner_hole + (ri + 1) as f32 * ring_w - 1.0;
                    let total: f64 = vals.iter().map(|v| v.abs()).sum::<f64>().max(1e-12);
                    let mut angle = -std::f32::consts::FRAC_PI_2;
                    for (i, v) in vals.iter().enumerate() {
                        let frac = (v.abs() / total) as f32;
                        let sweep = frac * std::f32::consts::TAU;
                        let col = colors[i % colors.len()];
                        draw_arc_band(&p, center, r_in, r_out, angle, angle + sweep, col, theme.bg, 1.1);
                        if def.show_data_labels && !is_mini && frac >= 0.08 {
                            let mid = angle + sweep * 0.5;
                            let lr = (r_in + r_out) * 0.5;
                            let fg = if is_light_color(col) { Color32::BLACK } else { Color32::WHITE };
                            p.text(center + Vec2::new(mid.cos() * lr, mid.sin() * lr), Align2::CENTER_CENTER, format!("{:.0}%", frac * 100.0), FontId::proportional(font_sz - 1.0), fg);
                        }
                        angle += sweep;
                    }
                }
            } else if let Some((_, _, vals)) = series_data.first() {
                let total: f64 = vals.iter().map(|v| v.abs()).sum::<f64>().max(1e-12);
                let explode = if def.kind == CalcChartType::ExplodedPie { max_r * 0.11 } else { 0.0 };
                let r_outer = if def.kind == CalcChartType::ExplodedPie { max_r * 0.88 } else { max_r };
                let r_inner = if def.kind == CalcChartType::Doughnut { r_outer * 0.50 } else { 0.0 };
                let mut angle = -std::f32::consts::FRAC_PI_2;
                for (i, v) in vals.iter().enumerate() {
                    let frac = (v.abs() / total) as f32;
                    let sweep = frac * std::f32::consts::TAU;
                    if sweep <= 1e-4 {
                        continue;
                    }
                    let mid = angle + sweep * 0.5;
                    let offset = if explode > 0.0 { Vec2::new(mid.cos() * explode, mid.sin() * explode) } else { Vec2::ZERO };
                    let c = center + offset;
                    let col = colors[i % colors.len()];
                    let fill = if theme.outline_only { Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 64) } else { col };
                    let stroke_col = if theme.outline_only { col } else { theme.bg };
                    draw_arc_band(&p, c, r_inner, r_outer, angle, angle + sweep, fill, stroke_col, 1.3);
                    if def.show_data_labels && !is_mini && frac >= 0.05 {
                        let lr = if r_inner > 0.0 { (r_inner + r_outer) * 0.5 } else { r_outer * 0.62 };
                        let fg = if theme.outline_only { col } else if is_light_color(col) { Color32::BLACK } else { Color32::WHITE };
                        p.text(c + Vec2::new(mid.cos() * lr, mid.sin() * lr), Align2::CENTER_CENTER, format!("{:.0}%", frac * 100.0), FontId::proportional(font_sz), fg);
                    }
                    angle += sweep;
                }
            }
        }

        // ── XY Scatter, Scatter w/ Lines & Bubble ────────────────────────────
        CalcChartType::Scatter | CalcChartType::ScatterLines | CalcChartType::Bubble => {
            let (xs, y_series): (Vec<f64>, Vec<(usize, &Vec<f64>)>) = if series_data.len() >= 2 {
                let xs = series_data[0].2.clone();
                let take_n = if def.kind == CalcChartType::Bubble { 1 } else { series_data.len() - 1 };
                let ys = series_data.iter().skip(1).take(take_n).map(|(oi, _, v)| (*oi, v)).collect();
                (xs, ys)
            } else {
                let len = series_data[0].2.len();
                ((1..=len).map(|i| i as f64).collect(), vec![(series_data[0].0, &series_data[0].2)])
            };
            let (x_lo, x_hi) = nice_bounds(
                xs.iter().copied().fold(0.0f64, f64::min),
                xs.iter().copied().fold(1.0f64, f64::max),
                None,
                None,
            );
            let x_span = (x_hi - x_lo).max(1e-9);
            let mx = |xv: f64| inner.min.x + (((xv - x_lo) / x_span).clamp(0.0, 1.0) as f32) * inner.width();

            // X-axis tick labels
            for g in 0..=4 {
                let f = g as f64 / 4.0;
                let tx = inner.min.x + f as f32 * inner.width();
                p.text(Pos2::new(tx, inner.max.y + 9.0), Align2::CENTER_CENTER, fmt_short_val(x_lo + x_span * f), FontId::proportional(font_sz - 0.6), theme.muted);
            }

            // Bubble sizes from 3rd series (index 2), else Y magnitude.
            let sizes: Vec<f64> = if def.kind == CalcChartType::Bubble {
                if series_data.len() >= 3 {
                    series_data[2].2.iter().map(|v| v.abs()).collect()
                } else {
                    y_series[0].1.iter().map(|v| v.abs()).collect()
                }
            } else {
                Vec::new()
            };
            let max_sz = sizes.iter().copied().fold(1.0f64, f64::max);
            let max_rad = (inner.height().min(inner.width()) * 0.12).clamp(8.0, 26.0);

            for (orig_i, yvals) in &y_series {
                let col = colors[orig_i % colors.len()];
                let pts: Vec<Pos2> = xs.iter().zip(yvals.iter()).map(|(&x, &y)| Pos2::new(mx(x), map_y(y))).collect();
                if def.kind == CalcChartType::ScatterLines && pts.len() >= 2 {
                    p.add(egui::Shape::line(pts.clone(), Stroke::new(theme.stroke_w - 0.2, col)));
                }
                let sd = if def.show_error_bars { std_dev(yvals) } else { 0.0 };
                for (i, &pt) in pts.iter().enumerate() {
                    if def.kind == CalcChartType::Bubble {
                        let s = sizes.get(i).copied().unwrap_or(max_sz * 0.3);
                        let rad = (4.5 + (s / max_sz).sqrt() as f32 * (max_rad - 4.5)).max(4.5);
                        let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 125);
                        p.circle_filled(pt, rad, fill);
                        p.circle_stroke(pt, rad, Stroke::new(1.4, col));
                        if def.show_data_labels && !is_mini {
                            p.text(pt, Align2::CENTER_CENTER, fmt_short_val(s), FontId::proportional(font_sz - 1.0), theme.ink);
                        }
                    } else {
                        let rad = if is_mini { 2.8 } else { 4.0 };
                        p.circle_filled(pt, rad, col);
                        p.circle_stroke(pt, rad, Stroke::new(0.8, theme.bg));
                        if def.show_error_bars && sd > 0.0 {
                            let yv = yvals[i];
                            draw_error_bar(&p, pt.x, map_y(yv + sd), map_y(yv - sd), col);
                        }
                        if def.show_data_labels && !is_mini {
                            p.text(pt + Vec2::new(0.0, -8.0), Align2::CENTER_CENTER, fmt_short_val(yvals[i]), FontId::proportional(font_sz - 0.8), col);
                        }
                    }
                }
            }

            // Scatter XY Trendline + R² equation
            if def.show_trendline
                && let Some((_, yvals)) = y_series.first()
                && let Some((intercept, slope, r2)) = linear_regression_xy(&xs, yvals)
            {
                let a = Pos2::new(mx(x_lo), map_y(intercept + slope * x_lo));
                let b = Pos2::new(mx(x_hi), map_y(intercept + slope * x_hi));
                let tcol = colors[y_series[0].0 % colors.len()];
                draw_dashed_line(&p, a, b, Stroke::new(1.6, tcol), 5.0);
                if def.show_r_squared && !is_mini {
                    trend_badge = Some((format!("y = {slope:.2}x {:+.2}  (R² = {r2:.3})", intercept), tcol));
                }
            }
        }

        // ── Radar & Filled Radar ─────────────────────────────────────────────
        CalcChartType::Radar | CalcChartType::RadarFilled => {
            let n = cats.len().max(3);
            let center = chart_rect.center();
            let radius = chart_rect.height().min(chart_rect.width()) * 0.36;
            let max_v = series_data.iter().flat_map(|(_, _, v)| v.iter().copied()).fold(1.0f64, |acc, v| acc.max(v.abs()));
            for ring in 1..=4 {
                let rr = radius * (ring as f32 / 4.0);
                let ring_pts: Vec<Pos2> = (0..n)
                    .map(|i| {
                        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / n as f32;
                        center + Vec2::new(a.cos() * rr, a.sin() * rr)
                    })
                    .collect();
                p.add(egui::Shape::closed_line(ring_pts, Stroke::new(0.7, theme.grid)));
            }
            for (i, cat) in cats.iter().enumerate() {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / n as f32;
                p.line_segment([center, center + Vec2::new(a.cos() * radius, a.sin() * radius)], Stroke::new(0.6, theme.grid));
                if !is_mini {
                    p.text(center + Vec2::new(a.cos() * (radius + 11.0), a.sin() * (radius + 11.0)), Align2::CENTER_CENTER, truncate_str(cat, 8), FontId::proportional(font_sz - 0.6), theme.muted);
                }
            }
            for (orig_i, _, vals) in series_data {
                let col = colors[orig_i % colors.len()];
                let poly: Vec<Pos2> = (0..n)
                    .map(|i| {
                        let v = vals.get(i).copied().unwrap_or(0.0).max(0.0);
                        let rr = (v / max_v) as f32 * radius;
                        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / n as f32;
                        center + Vec2::new(a.cos() * rr, a.sin() * rr)
                    })
                    .collect();
                let alpha = if def.kind == CalcChartType::RadarFilled { 96 } else { 22 };
                let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha);
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(center, fill);
                for pt in &poly {
                    mesh.colored_vertex(*pt, fill);
                }
                for i in 0..poly.len() as u32 {
                    mesh.add_triangle(0, 1 + i, 1 + ((i + 1) % poly.len() as u32));
                }
                p.add(egui::Shape::mesh(mesh));
                p.add(egui::Shape::closed_line(poly.clone(), Stroke::new(theme.stroke_w, col)));
                for pt in poly {
                    p.circle_filled(pt, 2.4, col);
                }
            }
        }

        // ── Stock High-Low-Close (Whisker + Close Tick) ──────────────────────
        CalcChartType::StockHlc => {
            let n_cat = cats.len().max(1);
            let group_w = inner.width() / n_cat as f32;
            let tick_w = (group_w * 0.28).clamp(4.0, 12.0);
            for (ci, cat) in cats.iter().enumerate() {
                let (h, l, c) = match series_data.len() {
                    n if n >= 3 => {
                        let a = series_data[0].2.get(ci).copied().unwrap_or(0.0);
                        let b = series_data[1].2.get(ci).copied().unwrap_or(a);
                        let cl = series_data[2].2.get(ci).copied().unwrap_or((a + b) * 0.5);
                        (a.max(b).max(cl), a.min(b).min(cl), cl)
                    }
                    2 => {
                        let a = series_data[0].2.get(ci).copied().unwrap_or(0.0);
                        let b = series_data[1].2.get(ci).copied().unwrap_or(a);
                        (a.max(b), a.min(b), b)
                    }
                    _ => {
                        let v = series_data[0].2.get(ci).copied().unwrap_or(0.0);
                        let spread = (v.abs() * 0.14).max(1.0);
                        (v + spread, v - spread, v)
                    }
                };
                let cx = inner.min.x + (ci as f32 + 0.5) * group_w;
                let yh = map_y(h);
                let yl = map_y(l);
                let yc = map_y(c);
                let up = ci == 0 || c >= series_data[0].2.get(ci - 1).copied().unwrap_or(c);
                let col = if up { colors[2] } else { colors[4] };
                p.line_segment([Pos2::new(cx, yh), Pos2::new(cx, yl)], Stroke::new(1.8, theme.ink));
                p.line_segment([Pos2::new(cx - tick_w * 0.5, yh), Pos2::new(cx + tick_w * 0.5, yh)], Stroke::new(1.2, theme.muted));
                p.line_segment([Pos2::new(cx - tick_w * 0.5, yl), Pos2::new(cx + tick_w * 0.5, yl)], Stroke::new(1.2, theme.muted));
                p.line_segment([Pos2::new(cx, yc), Pos2::new(cx + tick_w, yc)], Stroke::new(2.6, col));
                p.circle_filled(Pos2::new(cx, yc), 2.8, col);
                if def.show_data_labels && !is_mini {
                    p.text(Pos2::new(cx, yh - 6.0), Align2::CENTER_CENTER, fmt_short_val(c), FontId::proportional(font_sz - 0.8), col);
                }
                if ci % cat_step == 0 {
                    p.text(Pos2::new(cx, inner.max.y + 9.0), Align2::CENTER_CENTER, truncate_str(cat, 8), FontId::proportional(font_sz), theme.muted);
                }
            }
        }

        // ── Histogram (Auto-binned Equal-Width Buckets) ──────────────────────
        CalcChartType::Histogram => {
            let all: Vec<f64> = series_data.iter().flat_map(|(_, _, vs)| vs.iter().copied()).collect();
            let bins = histogram_bins(&all);
            let n_bins = bins.len().max(1);
            let bin_w = inner.width() / n_bins as f32;
            let col = colors[series_data[0].0 % colors.len()];
            for (bi, &(blo, bhi, count)) in bins.iter().enumerate() {
                let x0 = inner.min.x + bi as f32 * bin_w + 1.0;
                let x1 = inner.min.x + (bi + 1) as f32 * bin_w - 1.0;
                let yt = map_y(count as f64);
                let r = Rect::from_min_max(Pos2::new(x0, yt), Pos2::new(x1.max(x0 + 2.0), inner.max.y));
                draw_styled_rect(&p, r, CornerRadius::same(1), col, theme);
                if def.show_data_labels && !is_mini {
                    p.text(Pos2::new(r.center().x, r.min.y - 6.0), Align2::CENTER_CENTER, format!("{count}"), FontId::proportional(font_sz - 0.4), theme.ink);
                }
                if bi % (n_bins / 5).max(1) == 0 {
                    p.text(Pos2::new(r.center().x, inner.max.y + 9.0), Align2::CENTER_CENTER, format!("{}-{}", fmt_short_val(blo), fmt_short_val(bhi)), FontId::proportional(font_sz - 1.0), theme.muted);
                }
            }
        }

        // ── Box & Whisker (Min, Q1, Median, Q3, Max, Mean ×) ────────────────
        CalcChartType::BoxWhisker => {
            let n_ser = series_data.len().max(1);
            let group_w = inner.width() / n_ser as f32;
            let box_w = (group_w * 0.48).clamp(12.0, 46.0);
            for (si2, (orig_i, sname, vals)) in series_data.iter().enumerate() {
                if let Some((vmin, q1, med, q3, vmax, mean)) = quartiles(vals) {
                    let cx = inner.min.x + (si2 as f32 + 0.5) * group_w;
                    let col = colors[orig_i % colors.len()];
                    let y_min_p = map_y(vmin);
                    let y_q1 = map_y(q1);
                    let y_med = map_y(med);
                    let y_q3 = map_y(q3);
                    let y_max_p = map_y(vmax);
                    // Whisker stems & caps
                    p.line_segment([Pos2::new(cx, y_max_p), Pos2::new(cx, y_q3)], Stroke::new(1.3, theme.ink));
                    p.line_segment([Pos2::new(cx, y_q1), Pos2::new(cx, y_min_p)], Stroke::new(1.3, theme.ink));
                    p.line_segment([Pos2::new(cx - box_w * 0.25, y_max_p), Pos2::new(cx + box_w * 0.25, y_max_p)], Stroke::new(1.4, theme.ink));
                    p.line_segment([Pos2::new(cx - box_w * 0.25, y_min_p), Pos2::new(cx + box_w * 0.25, y_min_p)], Stroke::new(1.4, theme.ink));
                    // IQR Box
                    let box_r = Rect::from_min_max(Pos2::new(cx - box_w * 0.5, y_q3.min(y_q1)), Pos2::new(cx + box_w * 0.5, y_q1.max(y_q3).max(y_q3.min(y_q1) + 2.0)));
                    let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), if theme.outline_only { 38 } else { 145 });
                    p.rect_filled(box_r, CornerRadius::same(2), fill);
                    p.rect_stroke(box_r, CornerRadius::same(2), Stroke::new(1.4, col), StrokeKind::Inside);
                    // Median bold line
                    p.line_segment([Pos2::new(box_r.min.x, y_med), Pos2::new(box_r.max.x, y_med)], Stroke::new(2.2, theme.ink));
                    // Mean × marker
                    let ym = map_y(mean);
                    p.line_segment([Pos2::new(cx - 3.5, ym - 3.5), Pos2::new(cx + 3.5, ym + 3.5)], Stroke::new(1.4, theme.bg));
                    p.line_segment([Pos2::new(cx - 3.5, ym + 3.5), Pos2::new(cx + 3.5, ym - 3.5)], Stroke::new(1.4, theme.bg));
                    if def.show_data_labels && !is_mini {
                        p.text(Pos2::new(box_r.max.x + 3.0, y_med), Align2::LEFT_CENTER, fmt_short_val(med), FontId::proportional(font_sz - 0.8), theme.ink);
                    }
                    p.text(Pos2::new(cx, inner.max.y + 9.0), Align2::CENTER_CENTER, truncate_str(sname, 10), FontId::proportional(font_sz), theme.muted);
                }
            }
        }

        // ── Treemap (Balanced Proportional Tiled Rectangles) ─────────────────
        CalcChartType::Treemap => {
            if let Some((_, _, vals)) = series_data.first() {
                let mut items: Vec<(String, f64, Color32)> = cats
                    .iter()
                    .enumerate()
                    .filter_map(|(i, lbl)| {
                        let v = vals.get(i).copied().unwrap_or(0.0).abs();
                        (v > 1e-9).then(|| (lbl.clone(), v, colors[i % colors.len()]))
                    })
                    .collect();
                items.sort_by(|a, b| b.1.total_cmp(&a.1));
                let mut tiles = Vec::new();
                treemap_split(&items, chart_rect.shrink(4.0), &mut tiles);
                for (tr, lbl, val, col) in tiles {
                    let tile = tr.shrink(1.5);
                    if tile.width() < 2.0 || tile.height() < 2.0 {
                        continue;
                    }
                    let tp = p.with_clip_rect(tile);
                    draw_styled_rect(&tp, tile, CornerRadius::same(2), col, theme);
                    let fg = if theme.outline_only { col } else if is_light_color(col) { Color32::BLACK } else { Color32::WHITE };
                    if tile.width() >= 34.0 && tile.height() >= 16.0 {
                        tp.text(tile.center() - Vec2::new(0.0, if tile.height() >= 30.0 { 5.0 } else { 0.0 }), Align2::CENTER_CENTER, truncate_str(&lbl, (tile.width() / 6.5) as usize), FontId::proportional(font_sz), fg);
                        if (def.show_data_labels || tile.height() >= 32.0) && !is_mini {
                            tp.text(tile.center() + Vec2::new(0.0, 6.0), Align2::CENTER_CENTER, fmt_short_val(val), FontId::proportional(font_sz - 0.8), fg);
                        }
                    }
                }
            }
        }

        // ── Sunburst (Concentric Hierarchical Ring Arcs) ─────────────────────
        CalcChartType::Sunburst => {
            let center = chart_rect.center();
            let max_r = chart_rect.height().min(chart_rect.width()) * 0.43;
            let n_cat = cats.len().max(1);
            let cat_totals: Vec<f64> = (0..n_cat)
                .map(|ci| series_data.iter().map(|(_, _, vs)| vs.get(ci).copied().unwrap_or(0.0).abs()).sum::<f64>())
                .collect();
            let grand: f64 = cat_totals.iter().sum::<f64>().max(1e-12);
            let r0 = max_r * 0.24;
            let r1 = if series_data.len() > 1 { max_r * 0.62 } else { max_r * 0.92 };
            let r2 = max_r * 0.96;

            let mut angle = -std::f32::consts::FRAC_PI_2;
            for (ci, cat) in cats.iter().enumerate() {
                let sweep = ((cat_totals[ci] / grand) as f32) * std::f32::consts::TAU;
                if sweep <= 1e-4 {
                    continue;
                }
                let base_col = colors[ci % colors.len()];
                draw_arc_band(&p, center, r0, r1, angle, angle + sweep, base_col, theme.bg, 1.2);
                if !is_mini && sweep >= 0.36 {
                    let mid = angle + sweep * 0.5;
                    let lr = (r0 + r1) * 0.5;
                    let fg = if is_light_color(base_col) { Color32::BLACK } else { Color32::WHITE };
                    p.text(center + Vec2::new(mid.cos() * lr, mid.sin() * lr), Align2::CENTER_CENTER, truncate_str(cat, 6), FontId::proportional(font_sz - 1.0), fg);
                }
                if series_data.len() > 1 {
                    let ctot = cat_totals[ci].max(1e-12);
                    let mut sub_a = angle;
                    for (si2, (_, _, vs)) in series_data.iter().enumerate() {
                        let sv = vs.get(ci).copied().unwrap_or(0.0).abs();
                        let sub_sw = ((sv / ctot) as f32) * sweep;
                        let tint = lerp_color(base_col, Color32::WHITE, 0.14 + si2 as f32 * 0.14);
                        draw_arc_band(&p, center, r1 + 1.5, r2, sub_a, sub_a + sub_sw, tint, theme.bg, 0.9);
                        sub_a += sub_sw;
                    }
                }
                angle += sweep;
            }
        }

        // ── Funnel (Centered Tapering Stages + % Drop-Off) ───────────────────
        CalcChartType::Funnel => {
            if let Some((_, _, vals)) = series_data.first() {
                let n = vals.len().max(1);
                let top_val = vals.iter().map(|v| v.abs()).fold(1.0f64, f64::max);
                let area = chart_rect.shrink2(Vec2::new(10.0, 6.0));
                let stage_h = (area.height() / n as f32).max(12.0);
                let max_w = (area.width() * 0.72).max(40.0);
                let cx = area.min.x + max_w * 0.5 + 4.0;
                for i in 0..n {
                    let v0 = vals[i].abs();
                    let v1 = vals.get(i + 1).map(|v| v.abs()).unwrap_or(v0 * 0.72);
                    let w0 = ((v0 / top_val) as f32 * max_w).max(20.0);
                    let w1 = ((v1 / top_val) as f32 * max_w).max(14.0);
                    let y0 = area.min.y + i as f32 * stage_h + 1.5;
                    let y1 = (area.min.y + (i + 1) as f32 * stage_h - 1.5).max(y0 + 4.0);
                    let col = colors[i % colors.len()];
                    let quad = [
                        Pos2::new(cx - w0 * 0.5, y0),
                        Pos2::new(cx + w0 * 0.5, y0),
                        Pos2::new(cx + w1 * 0.5, y1),
                        Pos2::new(cx - w1 * 0.5, y1),
                    ];
                    let fill = if theme.outline_only { Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 64) } else { col };
                    draw_quad_mesh(&p, quad, fill);
                    if theme.outline_only {
                        p.add(egui::Shape::closed_line(quad.to_vec(), Stroke::new(1.3, col)));
                    }
                    let fg = if theme.outline_only { theme.ink } else if is_light_color(col) { Color32::BLACK } else { Color32::WHITE };
                    let stage_lbl = cats.get(i).map(|s| s.as_str()).unwrap_or("Stage");
                    let inside = if is_mini { fmt_short_val(vals[i]) } else { format!("{} ({})", truncate_str(stage_lbl, 10), fmt_short_val(vals[i])) };
                    p.text(Pos2::new(cx, (y0 + y1) * 0.5), Align2::CENTER_CENTER, inside, FontId::proportional(font_sz - 0.2), fg);
                    if !is_mini {
                        let pct = (v0 / top_val * 100.0).round();
                        let badge = if i == 0 {
                            "100%".to_string()
                        } else {
                            let prev = vals[i - 1].abs().max(1e-9);
                            let drop = (1.0 - v0 / prev) * 100.0;
                            format!("{pct:.0}% (↓{drop:.0}%)")
                        };
                        p.text(Pos2::new(cx + max_w * 0.5 + 8.0, (y0 + y1) * 0.5), Align2::LEFT_CENTER, badge, FontId::proportional(font_sz - 0.6), theme.muted);
                    }
                }
            }
        }

        // ── Waterfall (Running Total Floating Bars + Connectors) ─────────────
        CalcChartType::Waterfall => {
            if let Some((_, _, vals)) = series_data.first() {
                let n_cat = cats.len().max(1);
                let group_w = inner.width() / n_cat as f32;
                let bar_w = (group_w * 0.62).max(5.0);
                let mut running = 0.0f64;
                let mut prev_end: Option<(f32, f32)> = None;
                for (ci, cat) in cats.iter().enumerate() {
                    let v = vals.get(ci).copied().unwrap_or(0.0);
                    let start = running;
                    running += v;
                    let y_a = map_y(start);
                    let y_b = map_y(running);
                    let x0 = inner.min.x + (ci as f32 + 0.5) * group_w - bar_w * 0.5;
                    let bar_col = if v >= 0.0 {
                        Color32::from_rgb(0x16, 0xA3, 0x4A)
                    } else {
                        Color32::from_rgb(0xDC, 0x26, 0x26)
                    };
                    let r = Rect::from_min_max(Pos2::new(x0, y_a.min(y_b)), Pos2::new(x0 + bar_w, y_a.max(y_b).max(y_a.min(y_b) + 2.0)));
                    draw_styled_rect(&p, r, CornerRadius::same(1), bar_col, theme);
                    if let Some((px, py)) = prev_end {
                        draw_dashed_line(&p, Pos2::new(px, py), Pos2::new(x0, py), Stroke::new(0.85, theme.muted), 3.0);
                    }
                    prev_end = Some((x0 + bar_w, map_y(running)));
                    if def.show_data_labels && !is_mini {
                        let ly = if v >= 0.0 { r.min.y - 6.0 } else { r.max.y + 6.0 };
                        p.text(Pos2::new(r.center().x, ly), Align2::CENTER_CENTER, fmt_short_val(v), FontId::proportional(font_sz - 0.6), bar_col);
                    }
                    if ci % cat_step == 0 {
                        p.text(Pos2::new(x0 + bar_w * 0.5, inner.max.y + 9.0), Align2::CENTER_CENTER, truncate_str(cat, 8), FontId::proportional(font_sz), theme.muted);
                    }
                }
            }
        }
    }

    // Linear Regression Trendline + R² overlay for sequential cartesian charts
    if def.show_trendline
        && matches!(
            def.kind,
            CalcChartType::Column | CalcChartType::Line | CalcChartType::LineMarkers | CalcChartType::Area | CalcChartType::Combo
        )
        && let Some((orig_i, _, vals)) = series_data.first()
        && let Some((intercept, slope, r2)) = linear_regression_seq(vals)
    {
        let n = vals.len();
        let x0 = if matches!(def.kind, CalcChartType::Column | CalcChartType::Combo) {
            inner.min.x + 0.5 * (inner.width() / n.max(1) as f32)
        } else {
            inner.min.x
        };
        let x1 = if matches!(def.kind, CalcChartType::Column | CalcChartType::Combo) {
            inner.max.x - 0.5 * (inner.width() / n.max(1) as f32)
        } else {
            inner.max.x
        };
        let a = Pos2::new(x0, map_y(intercept));
        let b = Pos2::new(x1, map_y(intercept + slope * (n.saturating_sub(1) as f64)));
        let tcol = colors[orig_i % colors.len()];
        draw_dashed_line(&p, a, b, Stroke::new(1.7, tcol), 5.0);
        if def.show_r_squared && !is_mini {
            trend_badge = Some((format!("y = {slope:.2}x {:+.2}  (R² = {r2:.3})", intercept), tcol));
        }
    }

    // Optional R² equation badge tucked cleanly at top-right of inner plot
    if let Some((eq_text, tcol)) = trend_badge {
        let b_rect = Rect::from_min_size(Pos2::new(inner.max.x - 144.0, inner.min.y + 2.0), Vec2::new(142.0, 16.0));
        p.rect_filled(b_rect, CornerRadius::same(3), Color32::from_rgba_unmultiplied(theme.bg.r(), theme.bg.g(), theme.bg.b(), 220));
        p.rect_stroke(b_rect, CornerRadius::same(3), Stroke::new(0.8, tcol), StrokeKind::Inside);
        p.text(b_rect.center(), Align2::CENTER_CENTER, eq_text, FontId::proportional(7.4), theme.ink);
    }

    // Optional Data Table beneath plot area
    if show_table {
        let t_rect = Rect::from_min_max(Pos2::new(plot_rect.min.x + 4.0, chart_rect.max.y + 2.0), Pos2::new(plot_rect.max.x - 4.0, plot_rect.max.y - 2.0));
        let rows = series_data.len() + 1;
        let rh = t_rect.height() / rows as f32;
        let lbl_w = 54.0_f32.min(t_rect.width() * 0.25);
        let n_c = cats.len().max(1);
        let cw = (t_rect.width() - lbl_w) / n_c as f32;

        p.rect_stroke(t_rect, CornerRadius::ZERO, Stroke::new(0.7, theme.border), StrokeKind::Inside);
        // Header row
        for (ci, cat) in cats.iter().enumerate() {
            let cx = t_rect.min.x + lbl_w + (ci as f32 + 0.5) * cw;
            p.text(Pos2::new(cx, t_rect.min.y + rh * 0.5), Align2::CENTER_CENTER, truncate_str(cat, 6), FontId::proportional(7.2), theme.muted);
        }
        p.line_segment([Pos2::new(t_rect.min.x, t_rect.min.y + rh), Pos2::new(t_rect.max.x, t_rect.min.y + rh)], Stroke::new(0.6, theme.grid));

        for (ri, (orig_i, sname, vals)) in series_data.iter().enumerate() {
            let ry = t_rect.min.y + (ri + 1) as f32 * rh;
            let col = colors[orig_i % colors.len()];
            p.rect_filled(Rect::from_min_size(Pos2::new(t_rect.min.x + 3.0, ry + rh * 0.5 - 3.0), Vec2::splat(6.0)), CornerRadius::same(1), col);
            p.text(Pos2::new(t_rect.min.x + 12.0, ry + rh * 0.5), Align2::LEFT_CENTER, truncate_str(sname, 6), FontId::proportional(7.1), theme.ink);
            for (ci, v) in vals.iter().enumerate().take(n_c) {
                let cx = t_rect.min.x + lbl_w + (ci as f32 + 0.5) * cw;
                p.text(Pos2::new(cx, ry + rh * 0.5), Align2::CENTER_CENTER, fmt_short_val(*v), FontId::proportional(7.0), theme.ink);
            }
            if ri + 1 < series_data.len() {
                p.line_segment([Pos2::new(t_rect.min.x, ry + rh), Pos2::new(t_rect.max.x, ry + rh)], Stroke::new(0.4, theme.grid));
            }
        }
    }
}

fn draw_legend_block(ui: &mut egui::Ui, data: &ExtractedChartData, theme: &ChartTheme, vertical: bool) {
    if vertical {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (orig_i, sname, _) in &data.series {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (sq, _) = ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                    ui.painter().rect_filled(sq, CornerRadius::same(1), theme.colors[orig_i % theme.colors.len()]);
                    ui.label(egui::RichText::new(truncate_str(sname, 10)).size(8.4).color(theme.muted));
                });
            }
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 2.0);
            for (orig_i, sname, _) in &data.series {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let (sq, _) = ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                    ui.painter().rect_filled(sq, CornerRadius::same(1), theme.colors[orig_i % theme.colors.len()]);
                    ui.label(egui::RichText::new(truncate_str(sname, 14)).size(8.5).color(theme.muted));
                });
            }
        });
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Excel-Grade Chart Studio Dialog (Recommended + All Charts + Live Preview)
// ─────────────────────────────────────────────────────────────────────────────

fn build_chart_def_from_state(st: &NewChartDialogState, sel_range: MergeRange) -> CalcChartDef {
    CalcChartDef {
        title: if st.title.trim().is_empty() { "Chart".into() } else { st.title.trim().into() },
        range: sel_range,
        kind: st.kind,
        show_legend: st.show_legend,
        show_gridlines: st.show_gridlines,
        show_data_labels: st.show_data_labels,
        show_trendline: st.show_trendline,
        show_data_table: st.show_data_table,
        show_error_bars: st.show_error_bars,
        show_r_squared: st.show_r_squared,
        show_secondary_axis: st.show_secondary_axis,
        axis_min: st.axis_min_s.trim().parse::<f64>().ok(),
        axis_max: st.axis_max_s.trim().parse::<f64>().ok(),
        chart_style_idx: st.chart_style_idx,
        hidden_series: Vec::new(),
        chart_sheet: None,
        legend_pos: st.legend_pos,
        palette_idx: st.palette_idx,
        x_axis_title: st.x_axis_title.trim().into(),
        y_axis_title: st.y_axis_title.trim().into(),
        switch_row_col: st.switch_row_col,
        x_pos: 200.0,
        y_pos: 160.0,
        width: 460.0,
        height: 300.0,
    }
}

/// Backwards-compatible wrapper for [`show_chart_studio_dialog`] when no workbook reference is supplied.
pub fn show_new_chart_dialog(
    ctx: &egui::Context,
    st: &mut NewChartDialogState,
    sel_range: MergeRange,
) -> Option<CalcChartDef> {
    let default_pal = BharatTheme::BharatTiranga.palette();
    show_chart_studio_inner(ctx, &default_pal, st, None, sel_range)
}

/// Excel-grade **Chart Studio** with `Recommended Charts`, `All Charts` (13 categories / 28 types),
/// live mini-preview rendered directly from the selected cell range, 6 styles, 5 palettes, and full elements.
pub fn show_chart_studio_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut NewChartDialogState,
    wb: &Workbook,
    si: usize,
    sel_range: MergeRange,
) -> Option<CalcChartDef> {
    show_chart_studio_inner(ctx, pal, st, Some((wb, si)), sel_range)
}

fn show_chart_studio_inner(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut NewChartDialogState,
    wb_ctx: Option<(&Workbook, usize)>,
    sel_range: MergeRange,
) -> Option<CalcChartDef> {
    let mut out = None;
    let mut cancel = false;
    let mut open = st.open;
    let screen = ctx.content_rect();
    let win_w = (screen.width() - 36.0).clamp(520.0, 740.0);
    let win_h = (screen.height() - 56.0).clamp(380.0, 520.0);
    let upper_h = (win_h - 220.0).clamp(160.0, 265.0);
    let left_w = (win_w * 0.49).clamp(260.0, 360.0);
    let prev_w = (win_w - left_w - 50.0).clamp(220.0, 340.0);

    egui::Window::new(format!("Insert Chart Studio — {}", range_label(sel_range)))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .constrain(true)
        .fixed_size(Vec2::new(win_w, win_h))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            // Top mode tabs: Recommended Charts | All Charts
            ui.horizontal(|ui| {
                let rec_active = st.tab == ChartStudioTab::Recommended;
                let all_active = st.tab == ChartStudioTab::AllCharts;
                ui.selectable_value(
                    &mut st.tab,
                    ChartStudioTab::Recommended,
                    egui::RichText::new("Recommended Charts").strong().color(if rec_active { pal.accent } else { pal.ink }),
                );
                ui.selectable_value(
                    &mut st.tab,
                    ChartStudioTab::AllCharts,
                    egui::RichText::new("All Charts (28)").strong().color(if all_active { pal.accent } else { pal.ink }),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(format!("Range: {}", range_label(sel_range))).size(10.5).color(pal.ink_muted));
                });
            });
            ui.separator();

            // Upper split: Picker (left) + Live Preview (right), strictly bounded to `upper_h`
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), upper_h), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                // LEFT PICKER
                ui.allocate_ui_with_layout(Vec2::new(left_w, upper_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                    match st.tab {
                        ChartStudioTab::Recommended => {
                            let recs = if let Some((wb, si)) = wb_ctx {
                                recommend_charts(wb, si, sel_range)
                            } else {
                                vec![
                                    (CalcChartType::Column, "Standard vertical comparison"),
                                    (CalcChartType::LineMarkers, "Trends over ordered categories"),
                                    (CalcChartType::Pie, "Proportions of a single series"),
                                    (CalcChartType::Combo, "Columns with trend line overlay"),
                                ]
                            };
                            ui.label(egui::RichText::new("Suggested for your data:").size(10.4).color(pal.ink_muted));
                            ui.add_space(3.0);
                            egui::ScrollArea::vertical().id_salt("bo-cs-recs").max_height(upper_h - 22.0).show(ui, |ui| {
                                for (k, reason) in recs {
                                    let sel = st.kind == k;
                                    let fill = if sel { pal.accent_soft } else { pal.card_alt };
                                    let stroke = if sel { Stroke::new(1.5, pal.accent) } else { Stroke::new(1.0, pal.border) };
                                    let resp = egui::Frame::NONE
                                        .fill(fill)
                                        .stroke(stroke)
                                        .corner_radius(CornerRadius::same(5))
                                        .inner_margin(egui::Margin::symmetric(9, 5))
                                        .show(ui, |ui| {
                                            ui.set_width((left_w - 28.0).max(160.0));
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new(k.short_label()).size(11.0).strong().color(if sel { pal.accent } else { pal.ink }));
                                                ui.label(egui::RichText::new(format!("• {}", k.category())).size(9.4).color(pal.ink_muted));
                                            });
                                            ui.label(egui::RichText::new(reason).size(9.4).color(pal.ink_muted));
                                        });
                                    if resp.response.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        st.kind = k;
                                        st.selected_category = k.category().into();
                                    }
                                    ui.add_space(3.0);
                                }
                            });
                        }
                        ChartStudioTab::AllCharts => {
                            let cat_w = 112.0;
                            let sub_w = (left_w - cat_w - 14.0).max(130.0);
                            ui.horizontal_top(|ui| {
                                // Left category sidebar matching Excel
                                ui.allocate_ui_with_layout(Vec2::new(cat_w, upper_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                                    egui::ScrollArea::vertical().id_salt("bo-cs-cats").max_height(upper_h).show(ui, |ui| {
                                        for cat in CalcChartType::CATEGORIES {
                                            let active = st.selected_category == cat;
                                            let resp = ui.selectable_label(active, egui::RichText::new(cat).size(10.5));
                                            if resp.clicked() {
                                                st.selected_category = cat.into();
                                                if let Some(first) = CalcChartType::by_category(cat).into_iter().next() {
                                                    st.kind = first;
                                                }
                                            }
                                        }
                                    });
                                });
                                ui.separator();
                                // Right subtype picker (bounded scroll!)
                                ui.allocate_ui_with_layout(Vec2::new(sub_w, upper_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                                    let kinds = CalcChartType::by_category(&st.selected_category);
                                    ui.label(egui::RichText::new(&st.selected_category).size(11.4).strong().color(pal.ink));
                                    ui.add_space(3.0);
                                    egui::ScrollArea::vertical().id_salt("bo-cs-subs").max_height(upper_h - 24.0).show(ui, |ui| {
                                        for k in kinds {
                                            let label = CalcChartType::ALL.iter().find(|(t, _)| *t == k).map(|(_, l)| *l).unwrap_or(k.short_label());
                                            let sel = st.kind == k;
                                            let fill = if sel { pal.accent_soft } else { pal.card_alt };
                                            let stroke = if sel { Stroke::new(1.5, pal.accent) } else { Stroke::new(1.0, pal.border) };
                                            let resp = egui::Frame::NONE
                                                .fill(fill)
                                                .stroke(stroke)
                                                .corner_radius(CornerRadius::same(4))
                                                .inner_margin(egui::Margin::symmetric(8, 5))
                                                .show(ui, |ui| {
                                                    ui.set_width((sub_w - 22.0).max(100.0));
                                                    ui.label(egui::RichText::new(label).size(10.5).strong().color(if sel { pal.accent } else { pal.ink }));
                                                    ui.label(egui::RichText::new(k.description()).size(8.8).color(pal.ink_muted));
                                                });
                                            if resp.response.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                                st.kind = k;
                                            }
                                            ui.add_space(3.0);
                                        }
                                    });
                                });
                            });
                        }
                    }
                });

                ui.separator();

                // RIGHT LIVE MINI-PREVIEW
                ui.allocate_ui_with_layout(Vec2::new(prev_w, upper_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                    let preview_def = build_chart_def_from_state(st, sel_range);
                    let theme = resolve_chart_theme(pal, preview_def.chart_style_idx, preview_def.palette_idx);
                    let extracted = wb_ctx.map(|(wb, si)| extract_chart_data(wb, si, sel_range, preview_def.switch_row_col, &[]));
                    let has_real_data = extracted
                        .as_ref()
                        .is_some_and(|d| d.series.iter().any(|(_, _, vs)| vs.iter().any(|v| v.abs() > 1e-9)));
                    let syn = ExtractedChartData {
                        cats: vec!["Q1".into(), "Q2".into(), "Q3".into(), "Q4".into()],
                        series: vec![
                            (0, "Series 1".into(), vec![42.0, 68.0, 54.0, 86.0]),
                            (1, "Series 2".into(), vec![28.0, 45.0, 60.0, 72.0]),
                            (2, "Series 3".into(), vec![35.0, 52.0, 48.0, 64.0]),
                        ],
                        all_series_names: vec![(0, "Series 1".into()), (1, "Series 2".into()), (2, "Series 3".into())],
                    };
                    let data_ref = if has_real_data {
                        extracted.as_ref().unwrap_or(&syn)
                    } else {
                        &syn
                    };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Live Preview").size(10.5).strong().color(pal.ink_muted));
                        if !has_real_data {
                            ui.label(egui::RichText::new("(sample data)").size(9.2).color(pal.ink_muted));
                        }
                    });
                    ui.add_space(2.0);
                    egui::Frame::NONE
                        .fill(theme.bg)
                        .stroke(Stroke::new(1.0, theme.border))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            let inner_pw = (prev_w - 16.0).max(180.0);
                            let inner_ph = (upper_h - 52.0).max(120.0);
                            ui.set_width(inner_pw);
                            ui.label(egui::RichText::new(&preview_def.title).size(10.5).strong().color(theme.ink));
                            let (pr, _) = ui.allocate_exact_size(Vec2::new(inner_pw, inner_ph), egui::Sense::hover());
                            draw_chart_canvas(ui.painter(), pr, &preview_def, data_ref, &theme, true);
                        });
                });
            });

            ui.separator();

            // Customization Controls in compact bounded scroll so Insert/Cancel never clip
            egui::ScrollArea::vertical().id_salt("bo-cs-opts").max_height(130.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 3.0);
                    ui.label(egui::RichText::new("Title:").size(10.2));
                    ui.add(egui::TextEdit::singleline(&mut st.title).desired_width(140.0));
                    ui.label(egui::RichText::new("X:").size(10.2));
                    ui.add(egui::TextEdit::singleline(&mut st.x_axis_title).hint_text("Axis").desired_width(82.0));
                    ui.label(egui::RichText::new("Y:").size(10.2));
                    ui.add(egui::TextEdit::singleline(&mut st.y_axis_title).hint_text("Axis").desired_width(82.0));
                    ui.label(egui::RichText::new("Min:").size(10.2).color(pal.ink));
                    ui.add(egui::TextEdit::singleline(&mut st.axis_min_s).hint_text("Auto").desired_width(52.0));
                    ui.label(egui::RichText::new("Max:").size(10.2).color(pal.ink));
                    ui.add(egui::TextEdit::singleline(&mut st.axis_max_s).hint_text("Auto").desired_width(52.0));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 2.0);
                    ui.label(egui::RichText::new("Style:").strong().size(10.2).color(pal.ink));
                    let cur_style = st.chart_style_idx;
                    for (si2, sname) in CHART_STYLES.iter().enumerate() {
                        ui.selectable_value(&mut st.chart_style_idx, si2, egui::RichText::new(*sname).size(10.0).color(if cur_style == si2 { pal.accent } else { pal.ink }));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                    ui.label(egui::RichText::new("Palette:").strong().size(10.2).color(pal.ink));
                    for (pi, (pname, cols)) in CHART_PALETTES.iter().enumerate() {
                        let sel = st.palette_idx == pi;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if ui.selectable_label(sel, egui::RichText::new(*pname).size(10.0)).clicked() {
                                st.palette_idx = pi;
                            }
                            for c in cols.iter().take(4) {
                                let (sq, _) = ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                                ui.painter().rect_filled(sq, CornerRadius::same(1), *c);
                            }
                        });
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 2.0);
                    ui.checkbox(&mut st.show_gridlines, egui::RichText::new("Gridlines").size(10.0));
                    ui.checkbox(&mut st.show_data_labels, egui::RichText::new("Data Labels").size(10.0));
                    ui.checkbox(&mut st.show_data_table, egui::RichText::new("Data Table").size(10.0));
                    ui.checkbox(&mut st.show_error_bars, egui::RichText::new("Error Bars").size(10.0));
                    ui.checkbox(&mut st.show_trendline, egui::RichText::new("Trendline").size(10.0));
                    ui.checkbox(&mut st.show_r_squared, egui::RichText::new("R² Eq.").size(10.0));
                    ui.checkbox(&mut st.show_secondary_axis, egui::RichText::new("2nd Axis").size(10.0));
                    ui.checkbox(&mut st.switch_row_col, egui::RichText::new("Switch Row/Col").size(10.0));
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Legend:").strong().size(10.2).color(pal.ink));
                    for (lp, lbl) in ChartLegendPos::ALL {
                        let active = (st.show_legend && st.legend_pos == lp) || (!st.show_legend && lp == ChartLegendPos::None);
                        if ui.selectable_label(active, egui::RichText::new(lbl).size(10.0).color(if active { pal.accent } else { pal.ink })).clicked() {
                            st.legend_pos = lp;
                            st.show_legend = lp != ChartLegendPos::None;
                        }
                    }
                });
            });

            ui.separator();
            ui.horizontal(|ui| {
                let insert_btn = egui::Button::new(egui::RichText::new("  Insert Chart  ").strong().color(pal.accent_ink))
                    .fill(pal.accent)
                    .corner_radius(CornerRadius::same(6));
                if ui.add(insert_btn).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    out = Some(build_chart_def_from_state(st, sel_range));
                }
                if ui.add(egui::Button::new(egui::RichText::new("Cancel").color(pal.ink))).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
                    || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    cancel = true;
                }
            });
        });

    st.open = open && !cancel && out.is_none();
    out
}

// ─────────────────────────────────────────────────────────────────────────────
// Floating Chart Cards + Excel Right-Side Floating Buttons (+, Style, Filter)
// ─────────────────────────────────────────────────────────────────────────────

/// Render all floating, draggable, resizable multi-range charts stored on `wb.sheets[si].charts`.
pub fn show_floating_charts(
    ctx: &egui::Context,
    pal: &Palette,
    wb: &mut Workbook,
    si: usize,
    mut on_before_delete: impl FnMut(&Workbook),
) -> Option<String> {
    let count = wb.sheets[si].charts.len();
    if count == 0 {
        return None;
    }
    let mut msg = None;
    let mut remove_idx = None;
    let screen = ctx.content_rect();

    for idx in 0..count {
        let def = wb.sheets[si].charts[idx].clone();
        if let Some(target_sheet) = def.chart_sheet.as_deref()
            && target_sheet != wb.sheets[si].name
        {
            continue;
        }
        let data = extract_chart_data(wb, si, def.range, def.switch_row_col, &def.hidden_series);
        let mut open = true;
        let mut next_def = def.clone();
        let mut next_pos = Pos2::new(def.x_pos, def.y_pos);
        let mut next_size = Vec2::new(def.width.max(250.0), def.height.max(175.0));
        let theme = resolve_chart_theme(pal, next_def.chart_style_idx, next_def.palette_idx);
        let mut card_rect_out = Rect::NOTHING;

        let pop_id = egui::Id::unique(("bo-chart-side-pop", si, idx));
        let (mut active_pop, mut pop_just_opened) = ctx
            .data(|d| d.get_temp::<(u8, bool)>(pop_id))
            .unwrap_or((0, false));

        egui::Area::new(egui::Id::unique(("bo-calc-chart-card", si, idx)))
            .fixed_pos(next_pos)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let (card_rect, _) = ui.allocate_exact_size(next_size, egui::Sense::hover());
                card_rect_out = card_rect;

                // Soft Office shadow + themed chart card frame.
                ui.painter().rect_filled(card_rect.translate(Vec2::new(2.0, 3.0)), CornerRadius::same(5), Color32::from_rgba_unmultiplied(0, 0, 0, if pal.is_dark { 84 } else { 32 }));
                ui.painter().rect_filled(card_rect, CornerRadius::same(5), theme.bg);
                ui.painter().rect_stroke(card_rect, CornerRadius::same(5), Stroke::new(if theme.outline_only { 1.5 } else { 1.0 }, theme.border), StrokeKind::Inside);

                // Top drag handle bar (leaves right 36px clear so `×` always wins hit-test!)
                let drag_rect = Rect::from_min_max(card_rect.min, Pos2::new((card_rect.max.x - 36.0).max(card_rect.min.x + 20.0), card_rect.min.y + 24.0));
                let drag_resp = ui.interact(drag_rect, egui::Id::unique(("bo-chart-drag", si, idx)), egui::Sense::drag())
                    .on_hover_cursor(egui::CursorIcon::Grab);
                if drag_resp.dragged() {
                    next_pos += drag_resp.drag_delta();
                    next_pos.x = next_pos.x.clamp(screen.min.x + 4.0, (screen.max.x - 80.0).max(screen.min.x + 4.0));
                    next_pos.y = next_pos.y.clamp(screen.min.y + 4.0, (screen.max.y - 40.0).max(screen.min.y + 4.0));
                }

                let inner_rect = card_rect.shrink2(Vec2::new(10.0, 6.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner_rect));

                // Title bar + categorized type selector + delete button
                child.horizontal(|ui| {
                    ui.label(egui::RichText::new(truncate_str(&next_def.title, 26)).size(11.8).strong().color(theme.ink));
                    ui.label(egui::RichText::new(range_label(next_def.range)).size(9.2).color(theme.muted));
                    ui.menu_button(egui::RichText::new(format!("{} ▾", next_def.kind.short_label())).size(9.4).color(theme.muted), |ui| {
                        for cat in CalcChartType::CATEGORIES {
                            let kinds = CalcChartType::by_category(cat);
                            ui.menu_button(cat, |ui| {
                                for k in kinds {
                                    let lbl = CalcChartType::ALL.iter().find(|(t, _)| *t == k).map(|(_, l)| *l).unwrap_or(k.short_label());
                                    if ui.selectable_label(next_def.kind == k, lbl).clicked() {
                                        next_def.kind = k;
                                        ui.close();
                                    }
                                }
                            });
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Delete chart").clicked() {
                            open = false;
                        }
                    });
                });

                let legend_on = next_def.show_legend && next_def.legend_pos != ChartLegendPos::None;
                if legend_on && next_def.legend_pos == ChartLegendPos::Top {
                    draw_legend_block(&mut child, &data, &theme, false);
                }

                let reserve_b: f32 = if legend_on && next_def.legend_pos == ChartLegendPos::Bottom { 18.0 } else { 0.0 }
                    + if !next_def.x_axis_title.is_empty() { 13.0 } else { 0.0 };
                let avail = child.available_size() - Vec2::new(0.0, reserve_b.max(4.0));
                let side_leg = legend_on && matches!(next_def.legend_pos, ChartLegendPos::Left | ChartLegendPos::Right);
                let plot_w = if side_leg { (avail.x - 76.0).max(110.0) } else { avail.x.max(140.0) };
                let plot_h = avail.y.max(88.0);

                if side_leg {
                    child.horizontal(|ui| {
                        if next_def.legend_pos == ChartLegendPos::Left {
                            ui.vertical(|ui| {
                                ui.set_width(70.0);
                                draw_legend_block(ui, &data, &theme, true);
                            });
                        }
                        let (plot, _) = ui.allocate_exact_size(Vec2::new(plot_w, plot_h), egui::Sense::hover());
                        draw_chart_canvas(ui.painter(), plot, &next_def, &data, &theme, false);
                        if next_def.legend_pos == ChartLegendPos::Right {
                            ui.vertical(|ui| {
                                ui.set_width(70.0);
                                draw_legend_block(ui, &data, &theme, true);
                            });
                        }
                    });
                } else {
                    let (plot, _) = child.allocate_exact_size(Vec2::new(plot_w, plot_h), egui::Sense::hover());
                    draw_chart_canvas(child.painter(), plot, &next_def, &data, &theme, false);
                }

                if !next_def.x_axis_title.is_empty() {
                    child.vertical_centered(|ui| {
                        ui.label(egui::RichText::new(&next_def.x_axis_title).size(8.6).color(theme.muted));
                    });
                }
                if legend_on && next_def.legend_pos == ChartLegendPos::Bottom {
                    draw_legend_block(&mut child, &data, &theme, false);
                }

                // Bottom-right resize grip triangle.
                let grip = Rect::from_min_max(card_rect.max - Vec2::splat(14.0), card_rect.max);
                let g_resp = ui.interact(grip, egui::Id::unique(("bo-chart-resize", si, idx)), egui::Sense::drag());
                if g_resp.hovered() || g_resp.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                }
                if g_resp.dragged() {
                    next_size = (next_size + g_resp.drag_delta()).max(Vec2::new(250.0, 175.0));
                }
                let gc = card_rect.max;
                let gs = Stroke::new(1.1, Color32::from_rgb(0x9C, 0xA3, 0xAF));
                ui.painter().line_segment([gc - Vec2::new(10.0, 2.0), gc - Vec2::new(2.0, 10.0)], gs);
                ui.painter().line_segment([gc - Vec2::new(6.0, 2.0), gc - Vec2::new(2.0, 6.0)], gs);
            });

        // ── Excel Right-Side Floating Buttons (+, Paintbrush, Funnel) ────────
        let strip_x = if card_rect_out.max.x + 34.0 <= screen.max.x {
            card_rect_out.max.x + 6.0
        } else {
            card_rect_out.max.x - 30.0
        };
        let strip_pos = Pos2::new(strip_x, card_rect_out.min.y + 4.0);
        egui::Area::new(egui::Id::unique(("bo-chart-side-btns", si, idx)))
            .fixed_pos(strip_pos)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (code, glyph, tip) in [
                        (1u8, "+", "Chart Elements"),
                        (2u8, "◈", "Chart Styles & Colors"),
                        (3u8, "▽", "Chart Filters"),
                    ] {
                        let is_on = active_pop == code;
                        let bg = if is_on { pal.accent } else if pal.is_dark { pal.card } else { Color32::WHITE };
                        let fg = if is_on { pal.accent_ink } else { pal.ink };
                        let btn = egui::Button::new(egui::RichText::new(glyph).size(12.5).strong().color(fg))
                            .fill(bg)
                            .stroke(Stroke::new(1.0, if is_on { pal.accent } else { pal.border }))
                            .corner_radius(CornerRadius::same(4))
                            .min_size(Vec2::splat(24.0));
                        if ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                            if active_pop == code {
                                active_pop = 0;
                            } else {
                                active_pop = code;
                                pop_just_opened = true;
                            }
                        }
                    }
                });
            });

        // ── Right-Side Popup Flyout ──────────────────────────────────────────
        if active_pop != 0 && open {
            let est_w = 236.0;
            let pop_x = if strip_pos.x + 30.0 + est_w <= screen.max.x {
                strip_pos.x + 30.0
            } else {
                (strip_pos.x - est_w - 6.0).max(screen.min.x + 4.0)
            };
            let pop_y = strip_pos.y.clamp(screen.min.y + 4.0, (screen.max.y - 310.0).max(screen.min.y + 4.0));
            let area_resp = egui::Area::new(egui::Id::unique(("bo-chart-side-flyout", si, idx)))
                .fixed_pos(Pos2::new(pop_x, pop_y))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_width(est_w);
                        match active_pop {
                            // + Chart Elements
                            1 => {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Chart Elements").strong());
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("×").clicked() { active_pop = 0; }
                                    });
                                });
                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.label("Title:");
                                    ui.add(egui::TextEdit::singleline(&mut next_def.title).desired_width(155.0));
                                });
                                ui.horizontal(|ui| {
                                    ui.label("X-Axis:");
                                    ui.add(egui::TextEdit::singleline(&mut next_def.x_axis_title).desired_width(148.0));
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Y-Axis:");
                                    ui.add(egui::TextEdit::singleline(&mut next_def.y_axis_title).desired_width(148.0));
                                });
                                ui.separator();
                                ui.checkbox(&mut next_def.show_gridlines, "Gridlines");
                                ui.checkbox(&mut next_def.show_data_labels, "Data Labels");
                                ui.checkbox(&mut next_def.show_data_table, "Data Table");
                                ui.checkbox(&mut next_def.show_error_bars, "Error Bars (±1 SD)");
                                ui.checkbox(&mut next_def.show_trendline, "Linear Trendline");
                                ui.checkbox(&mut next_def.show_r_squared, "Trendline R² Equation");
                                if next_def.kind == CalcChartType::Combo {
                                    ui.checkbox(&mut next_def.show_secondary_axis, "Secondary Axis (Line)");
                                }
                                ui.separator();
                                ui.label(egui::RichText::new("Axis Bounds").size(10.0).strong());
                                ui.horizontal(|ui| {
                                    let min_id = egui::Id::unique(("bo-chart-axmin", si, idx));
                                    let max_id = egui::Id::unique(("bo-chart-axmax", si, idx));
                                    let mut min_s = ctx
                                        .data(|d| d.get_temp::<String>(min_id))
                                        .unwrap_or_else(|| next_def.axis_min.map(|v| format!("{v}")).unwrap_or_default());
                                    let mut max_s = ctx
                                        .data(|d| d.get_temp::<String>(max_id))
                                        .unwrap_or_else(|| next_def.axis_max.map(|v| format!("{v}")).unwrap_or_default());
                                    ui.label("Min:");
                                    if ui.add(egui::TextEdit::singleline(&mut min_s).hint_text("Auto").desired_width(60.0)).changed() {
                                        if min_s.trim().is_empty() {
                                            next_def.axis_min = None;
                                        } else if let Ok(v) = min_s.trim().parse::<f64>() {
                                            next_def.axis_min = Some(v);
                                        }
                                        ctx.data_mut(|d| d.insert_temp(min_id, min_s));
                                    }
                                    ui.label("Max:");
                                    if ui.add(egui::TextEdit::singleline(&mut max_s).hint_text("Auto").desired_width(60.0)).changed() {
                                        if max_s.trim().is_empty() {
                                            next_def.axis_max = None;
                                        } else if let Ok(v) = max_s.trim().parse::<f64>() {
                                            next_def.axis_max = Some(v);
                                        }
                                        ctx.data_mut(|d| d.insert_temp(max_id, max_s));
                                    }
                                });
                                ui.separator();
                                ui.label(egui::RichText::new("Legend Position").size(10.0).strong());
                                ui.horizontal_wrapped(|ui| {
                                    for (lp, lbl) in ChartLegendPos::ALL {
                                        let act = (next_def.show_legend && next_def.legend_pos == lp) || (!next_def.show_legend && lp == ChartLegendPos::None);
                                        if ui.selectable_label(act, lbl).clicked() {
                                            next_def.legend_pos = lp;
                                            next_def.show_legend = lp != ChartLegendPos::None;
                                        }
                                    }
                                });
                            }
                            // ◈ Chart Styles & Colors
                            2 => {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Chart Styles & Colors").strong());
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("×").clicked() { active_pop = 0; }
                                    });
                                });
                                ui.separator();
                                ui.label(egui::RichText::new("Style Presets").size(10.0).strong());
                                egui::Grid::new(("bo-chart-style-grid", si, idx)).spacing(Vec2::new(6.0, 5.0)).show(ui, |ui| {
                                    for (si2, sname) in CHART_STYLES.iter().enumerate() {
                                        let th = resolve_chart_theme(pal, si2, next_def.palette_idx);
                                        let sel = next_def.chart_style_idx == si2;
                                        let resp = egui::Frame::NONE
                                            .fill(th.bg)
                                            .stroke(Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { pal.accent } else { th.border }))
                                            .corner_radius(CornerRadius::same(4))
                                            .inner_margin(egui::Margin::symmetric(6, 4))
                                            .show(ui, |ui| {
                                                ui.set_width(96.0);
                                                ui.label(egui::RichText::new(*sname).size(9.5).color(th.ink));
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.0;
                                                    for c in th.colors.iter().take(4) {
                                                        let (sq, _) = ui.allocate_exact_size(Vec2::new(10.0, 5.0), egui::Sense::hover());
                                                        ui.painter().rect_filled(sq, CornerRadius::same(1), *c);
                                                    }
                                                });
                                            });
                                        if resp.response.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                            next_def.chart_style_idx = si2;
                                        }
                                        if si2 % 2 == 1 { ui.end_row(); }
                                    }
                                });
                                ui.separator();
                                ui.label(egui::RichText::new("Color Palettes").size(10.0).strong());
                                for (pi, (pname, pcols)) in CHART_PALETTES.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        if ui.selectable_label(next_def.palette_idx == pi, *pname).clicked() {
                                            next_def.palette_idx = pi;
                                        }
                                        for c in pcols.iter().take(5) {
                                            let (sq, _) = ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                                            ui.painter().rect_filled(sq, CornerRadius::same(1), *c);
                                        }
                                    });
                                }
                            }
                            // ▽ Chart Filters
                            _ => {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Chart Filters").strong());
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("×").clicked() { active_pop = 0; }
                                    });
                                });
                                ui.separator();
                                ui.label(egui::RichText::new("Visible Series:").size(10.0).strong());
                                for (oi, sname) in &data.all_series_names {
                                    let mut vis = !next_def.hidden_series.contains(oi);
                                    if ui.checkbox(&mut vis, sname).changed() {
                                        if vis {
                                            next_def.hidden_series.retain(|x| x != oi);
                                        } else if !next_def.hidden_series.contains(oi) {
                                            next_def.hidden_series.push(*oi);
                                        }
                                    }
                                }
                                ui.horizontal(|ui| {
                                    if ui.small_button("Show All").clicked() {
                                        next_def.hidden_series.clear();
                                    }
                                    if ui.selectable_label(next_def.switch_row_col, "⇄ Switch Row/Col").clicked() {
                                        next_def.switch_row_col = !next_def.switch_row_col;
                                    }
                                });
                            }
                        }
                    });
                });

            let clicked_outside = !pop_just_opened
                && ctx.input(|i| i.pointer.any_pressed())
                && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| {
                    let btn_zone = Rect::from_min_size(strip_pos, Vec2::new(28.0, 92.0));
                    !area_resp.response.rect.contains(p) && !btn_zone.contains(p)
                });
            pop_just_opened = false;
            if clicked_outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                active_pop = 0;
            }
        }
        ctx.data_mut(|d| {
            if active_pop == 0 {
                d.remove::<(u8, bool)>(pop_id);
            } else {
                d.insert_temp(pop_id, (active_pop, pop_just_opened));
            }
        });

        if !open {
            remove_idx = Some(idx);
        } else {
            next_def.x_pos = next_pos.x;
            next_def.y_pos = next_pos.y;
            next_def.width = next_size.x;
            next_def.height = next_size.y;
            wb.sheets[si].charts[idx] = next_def;
        }
    }

    if let Some(i) = remove_idx {
        on_before_delete(wb);
        wb.sheets[si].charts.remove(i);
        msg = Some("Removed floating chart".into());
    }
    msg
}

// ─────────────────────────────────────────────────────────────────────────────
// In-Cell Sparkline Renderer (`Line`, `Column`, `WinLoss`)
// ─────────────────────────────────────────────────────────────────────────────

/// Draw an Excel-style in-cell sparkline inside `rect` clipped cleanly with optional markers & high/low dots.
pub fn draw_sparkline(
    p: &egui::Painter,
    rect: Rect,
    def: &SparklineDef,
    wb: &Workbook,
    si: usize,
    pal: &Palette,
) {
    let inner = rect.shrink2(Vec2::new(3.0, 3.0));
    if inner.width() < 6.0 || inner.height() < 6.0 {
        return;
    }
    let ((r0, c0), (r1, c1)) = def.source;
    let (rlo, rhi) = (r0.min(r1), r0.max(r1));
    let (clo, chi) = (c0.min(c1), c0.max(c1));
    let mut vals: Vec<Option<f64>> = Vec::new();
    for r in rlo..=rhi {
        for c in clo..=chi {
            let v = eval_workbook_cell(wb, si, r, c).ok().filter(|x| x.is_finite());
            vals.push(v);
        }
    }
    let n = vals.len();
    if n == 0 {
        return;
    }
    let valid: Vec<(usize, f64)> = vals.iter().enumerate().filter_map(|(i, v)| v.map(|x| (i, x))).collect();
    if valid.is_empty() {
        return;
    }
    let lo = valid.iter().map(|(_, v)| *v).fold(f64::INFINITY, f64::min);
    let hi = valid.iter().map(|(_, v)| *v).fold(f64::NEG_INFINITY, f64::max);
    let hi_idx = valid.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| *i);
    let lo_idx = valid.iter().min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| *i);

    let fallback = if pal.is_dark { Color32::from_rgb(0x34, 0xD3, 0x99) } else { Color32::from_rgb(0x15, 0x80, 0x3D) };
    let col = parse_hex_color(&def.color_hex, fallback);
    let neg_col = Color32::from_rgb(0xDC, 0x26, 0x26);
    let hi_col = Color32::from_rgb(0x16, 0xA3, 0x4A);
    let sp = p.with_clip_rect(inner);

    match def.kind {
        SparklineKind::Line => {
            let span = (hi - lo).max(1e-9);
            let fx = |i: usize| if n > 1 { inner.min.x + (i as f32 / (n - 1) as f32) * inner.width() } else { inner.center().x };
            let fy = |v: f64| if (hi - lo).abs() < 1e-9 { inner.center().y } else { inner.max.y - ((v - lo) / span) as f32 * inner.height() };

            // Faint zero axis when crossing negative values
            if lo < 0.0 && hi > 0.0 {
                let zy = fy(0.0);
                sp.line_segment([Pos2::new(inner.min.x, zy), Pos2::new(inner.max.x, zy)], Stroke::new(0.6, pal.divider));
            }
            let mut run = Vec::new();
            for (i, ov) in vals.iter().enumerate() {
                if let Some(v) = ov {
                    run.push(Pos2::new(fx(i), fy(*v)));
                } else {
                    if run.len() >= 2 {
                        sp.add(egui::Shape::line(std::mem::take(&mut run), Stroke::new(1.3, col)));
                    }
                    run.clear();
                }
            }
            if run.len() >= 2 {
                sp.add(egui::Shape::line(run, Stroke::new(1.3, col)));
            }
            for &(i, v) in &valid {
                let pt = Pos2::new(fx(i), fy(v));
                if def.show_high_low && Some(i) == hi_idx {
                    sp.circle_filled(pt, 2.5, hi_col);
                } else if def.show_high_low && Some(i) == lo_idx {
                    sp.circle_filled(pt, 2.5, neg_col);
                } else if def.show_markers || n == 1 {
                    sp.circle_filled(pt, 1.8, col);
                }
            }
        }
        SparklineKind::Column => {
            let slot = inner.width() / n as f32;
            let bw = (slot * 0.76).max(1.5);
            let lo0 = lo.min(0.0);
            let hi0 = hi.max(0.0);
            let span = (hi0 - lo0).max(1e-9);
            let fy = |v: f64| inner.max.y - ((v - lo0) / span) as f32 * inner.height();
            let base = fy(0.0);
            for (i, ov) in vals.iter().enumerate() {
                let Some(v) = *ov else { continue };
                let yt = fy(v);
                let x = inner.min.x + i as f32 * slot + (slot - bw) * 0.5;
                let bar = Rect::from_min_max(Pos2::new(x, yt.min(base)), Pos2::new(x + bw, yt.max(base).max(yt.min(base) + 0.8)));
                let bcol = if def.show_high_low && Some(i) == hi_idx {
                    hi_col
                } else if def.show_high_low && Some(i) == lo_idx {
                    neg_col
                } else if v < 0.0 {
                    neg_col
                } else {
                    col
                };
                sp.rect_filled(bar, CornerRadius::ZERO, bcol);
            }
        }
        SparklineKind::WinLoss => {
            let slot = inner.width() / n as f32;
            let bw = (slot * 0.76).max(1.5);
            let mid = inner.center().y;
            let half = inner.height() * 0.44;
            sp.line_segment([Pos2::new(inner.min.x, mid), Pos2::new(inner.max.x, mid)], Stroke::new(0.6, pal.divider));
            for (i, ov) in vals.iter().enumerate() {
                let Some(v) = *ov else { continue };
                if v.abs() < 1e-12 {
                    continue;
                }
                let x = inner.min.x + i as f32 * slot + (slot - bw) * 0.5;
                let (bar, bcol) = if v > 0.0 {
                    (Rect::from_min_max(Pos2::new(x, mid - half), Pos2::new(x + bw, mid - 0.5)), col)
                } else {
                    (Rect::from_min_max(Pos2::new(x, mid + 0.5), Pos2::new(x + bw, mid + half)), neg_col)
                };
                sp.rect_filled(bar, CornerRadius::ZERO, bcol);
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Interactive Floating Slicers (Synced directly with `sheet.col_filters`)
// ─────────────────────────────────────────────────────────────────────────────

/// Render draggable interactive floating filter slicer cards synced directly with `sheet.col_filters`.
/// Returns `Some(status_message)` whenever a slicer updates filters or is removed.
pub fn show_slicers(
    ctx: &egui::Context,
    pal: &Palette,
    wb: &mut Workbook,
    si: usize,
) -> Option<String> {
    let count = wb.sheets[si].slicers.len();
    if count == 0 {
        return None;
    }
    let mut msg = None;
    let mut remove_idx = None;
    let screen = ctx.content_rect();
    let multi_mod = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);

    for idx in 0..count {
        let mut slicer = wb.sheets[si].slicers[idx].clone();
        let ((r0, _), (r1, _)) = slicer.table_range;
        let (rlo, rhi) = (r0.min(r1), r0.max(r1));
        let uniques = wb.sheets[si].unique_col_values(wb, si, slicer.col, rlo + 1, rhi.max(rlo + 1));

        // Keep slicer's selected_values mirrored from active col_filter if changed externally via AutoFilter popup.
        let active_filter = wb.sheets[si].col_filters.get(&slicer.col).cloned();
        let selected_set: BTreeSet<String> = active_filter.unwrap_or_else(|| slicer.selected_values.iter().cloned().collect());
        let filter_is_active = !selected_set.is_empty() && selected_set.len() < uniques.len();

        let mut next_pos = Pos2::new(slicer.x_pos, slicer.y_pos);
        let mut next_size = Vec2::new(slicer.width.max(175.0), slicer.height.max(150.0));
        let mut open = true;
        let mut new_selection: Option<BTreeSet<String>> = None;
        let mut cleared = false;

        let multi_id = egui::Id::unique(("bo-slicer-multi", si, idx));
        let mut multi_mode = ctx.data(|d| d.get_temp::<bool>(multi_id)).unwrap_or(false);

        egui::Area::new(egui::Id::unique(("bo-calc-slicer-card", si, idx)))
            .fixed_pos(next_pos)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let (card_rect, _) = ui.allocate_exact_size(next_size, egui::Sense::hover());
                ui.painter().rect_filled(card_rect.translate(Vec2::new(2.0, 3.0)), CornerRadius::same(6), Color32::from_rgba_unmultiplied(0, 0, 0, if pal.is_dark { 80 } else { 28 }));
                ui.painter().rect_filled(card_rect, CornerRadius::same(6), pal.card);
                ui.painter().rect_stroke(card_rect, CornerRadius::same(6), Stroke::new(1.0, pal.border), StrokeKind::Inside);

                // Drag handle (leaves right 36px clear so `×` always wins hit-test!)
                let drag_rect = Rect::from_min_max(card_rect.min, Pos2::new((card_rect.max.x - 36.0).max(card_rect.min.x + 20.0), card_rect.min.y + 26.0));
                let drag_resp = ui.interact(drag_rect, egui::Id::unique(("bo-slicer-drag", si, idx)), egui::Sense::drag())
                    .on_hover_cursor(egui::CursorIcon::Grab);
                if drag_resp.dragged() {
                    next_pos += drag_resp.drag_delta();
                    next_pos.x = next_pos.x.clamp(screen.min.x + 4.0, (screen.max.x - 80.0).max(screen.min.x + 4.0));
                    next_pos.y = next_pos.y.clamp(screen.min.y + 4.0, (screen.max.y - 40.0).max(screen.min.y + 4.0));
                }

                let inner = card_rect.shrink2(Vec2::new(8.0, 6.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));

                child.horizontal(|ui| {
                    ui.label(egui::RichText::new(truncate_str(&slicer.title, 18)).size(11.5).strong().color(pal.ink));
                    if filter_is_active {
                        ui.label(egui::RichText::new(format!("({})", selected_set.len())).size(9.5).color(pal.accent));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Remove slicer").clicked() {
                            open = false;
                        }
                        if filter_is_active
                            && ui.small_button("Clear").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Clear filter").clicked()
                        {
                            cleared = true;
                        }
                    });
                });
                child.horizontal(|ui| {
                    ui.checkbox(&mut multi_mode, egui::RichText::new("Multi-select").size(9.6).color(pal.ink_muted));
                });
                child.separator();

                let use_multi = multi_mode || multi_mod;
                egui::ScrollArea::vertical()
                    .id_salt(("bo-slicer-pills", si, idx))
                    .max_height((next_size.y - 68.0).max(60.0))
                    .show(&mut child, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            for val in &uniques {
                                let label = if val.is_empty() { "(Blanks)" } else { val.as_str() };
                                let is_sel = selected_set.contains(val);
                                let fill = if is_sel {
                                    pal.accent
                                } else if filter_is_active {
                                    pal.card_alt
                                } else {
                                    pal.accent_soft
                                };
                                let fg = if is_sel {
                                    pal.accent_ink
                                } else if filter_is_active {
                                    pal.ink_muted
                                } else {
                                    pal.ink
                                };
                                let btn = egui::Button::new(egui::RichText::new(label).size(10.5).color(fg))
                                    .fill(fill)
                                    .stroke(Stroke::new(1.0, if is_sel { pal.accent } else { pal.border }))
                                    .corner_radius(CornerRadius::same(4))
                                    .min_size(Vec2::new((next_size.x - 24.0).max(90.0), 22.0));
                                if ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    let mut next = if use_multi { selected_set.clone() } else { BTreeSet::new() };
                                    if use_multi {
                                        if is_sel {
                                            next.remove(val);
                                        } else {
                                            next.insert(val.clone());
                                        }
                                    } else if is_sel && selected_set.len() == 1 {
                                        next.clear();
                                    } else {
                                        next.insert(val.clone());
                                    }
                                    new_selection = Some(next);
                                }
                            }
                        });
                    });

                // Resize grip
                let grip = Rect::from_min_max(card_rect.max - Vec2::splat(13.0), card_rect.max);
                let g_resp = ui.interact(grip, egui::Id::unique(("bo-slicer-resize", si, idx)), egui::Sense::drag());
                if g_resp.hovered() || g_resp.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                }
                if g_resp.dragged() {
                    next_size = (next_size + g_resp.drag_delta()).max(Vec2::new(175.0, 150.0));
                }
                let gc = card_rect.max;
                let gs = Stroke::new(1.0, Color32::from_rgb(0x9C, 0xA3, 0xAF));
                ui.painter().line_segment([gc - Vec2::new(9.0, 2.0), gc - Vec2::new(2.0, 9.0)], gs);
                ui.painter().line_segment([gc - Vec2::new(5.0, 2.0), gc - Vec2::new(2.0, 5.0)], gs);
            });

        ctx.data_mut(|d| d.insert_temp(multi_id, multi_mode));

        if !open {
            remove_idx = Some((idx, slicer.col, slicer.title));
        } else {
            slicer.x_pos = next_pos.x;
            slicer.y_pos = next_pos.y;
            slicer.width = next_size.x;
            slicer.height = next_size.y;

            if cleared {
                slicer.selected_values.clear();
                wb.sheets[si].col_filters.remove(&slicer.col);
                msg = Some(format!("Cleared slicer filter \"{}\"", slicer.title));
            } else if let Some(next_set) = new_selection {
                if next_set.is_empty() || next_set.len() == uniques.len() {
                    slicer.selected_values.clear();
                    wb.sheets[si].col_filters.remove(&slicer.col);
                    msg = Some(format!("Showing all values for \"{}\"", slicer.title));
                } else {
                    if wb.sheets[si].auto_filter.is_none() {
                        wb.sheets[si].auto_filter = Some(slicer.table_range);
                    }
                    let n = next_set.len();
                    slicer.selected_values = next_set.iter().cloned().collect();
                    wb.sheets[si].col_filters.insert(slicer.col, next_set);
                    msg = Some(format!("Filtered \"{}\" ({n} value(s))", slicer.title));
                }
            }
            wb.sheets[si].slicers[idx] = slicer;
        }
    }

    if let Some((i, col, title)) = remove_idx {
        wb.sheets[si].col_filters.remove(&col);
        wb.sheets[si].slicers.remove(i);
        msg = Some(format!("Removed slicer \"{title}\""));
    }
    msg
}
