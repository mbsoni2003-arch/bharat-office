//! Dedicated **Microsoft Excel 2007+ / ONLYOFFICE Spreadsheet UI** for **Bharat Calc**.
//!
//! Features:
//! - Virtualized `500 × 26` (`A`–`Z`) clipped viewport (60fps, zero `egui::Grid` lag)
//! - True pinned Freeze Top Row / Freeze First Column
//! - Drag range selection (`A1:D10`), `Shift+Arrow`, `Shift+Click`, `Ctrl+Arrow`, `Ctrl+A`, row/col header select
//! - Direct inline cell typing + `F2` edit + `F4` `$A$1` anchor cycling
//! - Interactive **Fill Handle** drag (relative formula shifting via `shift_formula_refs` + numeric series)
//! - Column border drag resizing + double-click AutoFit (saved to `.xlsx`)
//! - Merged cells rendering, styles (`bold`/`italic`/`underline`/`strike`/`fill`/`text`/`border`/`align`) stored on `Sheet`
//! - Full **Workbook** Undo/Redo + formula rewriting on Insert/Delete Row/Col
//! - Find & Replace bar (`Ctrl+H`), Format Painter, Paste Values, MS Excel right-click context menu
//! - Sheet tab double-click **Rename** + right-click **Duplicate / Move Left / Move Right / Delete**
//! - Cross-sheet native evaluation (`='GST Ledger'!B5`) + pure-Rust `.xlsx` I/O + async LibreOffice `F9`

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use bharat_calc::formula::rewrite_formula_for_axis_on_sheet;
use bharat_calc::{
    CalcChartDef, CalcChartType, CalcHAlign, CellFormat, CellStyle, ChartLegendPos,
    LibreOfficeStatus, PageOrientation, PaperSize, Sheet, SortLevel, ValidationKind, Workbook,
    apply_subtotals, col_label, compute_data_table_1var, compute_data_table_2var, consolidate_ranges,
    cycle_abs_ref, detect_libreoffice, eval_workbook_cell, export_workbook, flash_fill_column,
    forecast_series, import_workbook, parse_cell_ref, parse_delimited_into_sheet,
    parse_json_table_into_sheet, recalculate_workbook_via_lo,
    remove_duplicates as dt_remove_duplicates, shift_formula_refs, split_text_to_columns,
};
use bharat_design::Palette;
use egui::{Align2, Color32, CornerRadius, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::calc_analytics::{
    ChartStudioTab, ColFilterOutcome, ColFilterPopupState, GoalSeekState, MultiSortState,
    NewChartDialogState, PivotPaneState, ValidationDialogState, clear_col_filter_draft,
    draw_sparkline, show_chart_studio_dialog, show_col_filter_popup, show_floating_charts,
    show_goal_seek_dialog, show_multi_sort_dialog, show_pivot_pane, show_slicers,
    show_validation_dialog,
};
use crate::calc_dialogs::{
    CondIcon, CondRuleCache, CondRulesState, ConsolidateState, DataTableState, ForecastSheetState,
    FormatCellsState, FormatCellsTab, FormatTableState, FunctionWizardState, PasteSpecialMode,
    PasteSpecialOp, PasteSpecialState, RemoveDupesState, ScenarioAction, ScenarioManagerState,
    SlicerDialogState, SparklineDialogState, SubtotalDialogState, TextToColumnsState,
    show_cond_rules_dialog, show_consolidate_dialog, show_data_table_dialog,
    show_forecast_sheet_dialog, show_format_cells_dialog, show_format_table_dialog,
    show_function_wizard_dialog, show_paste_special_dialog, show_remove_duplicates_dialog,
    show_scenario_manager_dialog, show_slicer_dialog, show_sparkline_dialog,
    show_subtotal_dialog, show_text_to_columns_dialog,
};
use crate::calc_keytips::{CalcKeyTips, KtAction};
use crate::calc_print::{PrintUiState, show_page_setup_dialog, show_print_preview};
use crate::calc_ribbon::{CalcAction, CalcChartKind, CalcRibbonView, CalcTab, show_calc_ribbon};
use crate::calc_vba::{VbaUiState, show_macros_dialog, show_trust_banner, show_vba_ide};

const EXCEL_GREEN: Color32 = Color32::from_rgb(0x10, 0x7C, 0x41);
const SHEET_BG: Color32 = Color32::WHITE;
const SHEET_GRID: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);
const SHEET_HDR_BG: Color32 = Color32::from_rgb(0xF3, 0xF2, 0xF1);
const SHEET_HDR_ACTIVE: Color32 = Color32::from_rgb(0xE2, 0xEF, 0xE7);
const SHEET_HDR_INK: Color32 = Color32::from_rgb(0x1F, 0x29, 0x37);
const SHEET_INK: Color32 = Color32::from_rgb(0x0A, 0x0A, 0x0A);
const REF_COLORS: [Color32; 4] = [
    Color32::from_rgb(0x25, 0x63, 0xEB),
    Color32::from_rgb(0xEA, 0x58, 0x0C),
    Color32::from_rgb(0x93, 0x33, 0xEA),
    Color32::from_rgb(0x0D, 0x94, 0x88),
];
const ALL_FUNCTIONS: &[(&str, &str)] = &[
    ("SUM", "SUM(range)"), ("SUMIF", "SUMIF(range, crit, [sum_range])"),
    ("SUMPRODUCT", "SUMPRODUCT(a, b)"), ("AVERAGE", "AVERAGE(range)"),
    ("COUNT", "COUNT(range)"), ("COUNTA", "COUNTA(range)"),
    ("COUNTBLANK", "COUNTBLANK(range)"), ("MEDIAN", "MEDIAN(range)"),
    ("MIN", "MIN(range)"), ("MAX", "MAX(range)"),
    ("IF", "IF(cond, yes, no)"), ("IFERROR", "IFERROR(val, fallback)"),
    ("AND", "AND(a, b)"), ("OR", "OR(a, b)"), ("NOT", "NOT(cond)"),
    ("VLOOKUP", "VLOOKUP(key, table, col, [exact])"),
    ("INDEX", "INDEX(range, row)"), ("MATCH", "MATCH(val, range, [0])"),
    ("ROUND", "ROUND(n, digits)"), ("ROUNDUP", "ROUNDUP(n, d)"),
    ("ROUNDDOWN", "ROUNDDOWN(n, d)"), ("INT", "INT(n)"), ("MOD", "MOD(a, b)"),
    ("POWER", "POWER(base, exp)"), ("SQRT", "SQRT(n)"), ("ABS", "ABS(n)"),
    ("PMT", "PMT(rate, nper, pv)"), ("NPV", "NPV(rate, range)"),
    ("GST", "GST(amt, rate%)"), ("CGST", "CGST(amt, rate%)"),
    ("SGST", "SGST(amt, rate%)"), ("IGST", "IGST(amt, rate%)"),
];
const GRID_ROWS: usize = 1_048_576;
const GRID_COLS: usize = 16_384; // A .. XFD (full Microsoft Excel bounds)
const DEFAULT_COL_W: f32 = 112.0;
const DEFAULT_ROW_H: f32 = 25.0;
const ROW_HDR_W: f32 = 54.0;
const COL_HDR_H: f32 = 25.0;

#[derive(Clone, Debug)]
struct CopiedBlock {
    src_r0: usize,
    src_c0: usize,
    rows: usize,
    cols: usize,
    cells: Vec<Vec<String>>,
    values: Vec<Vec<String>>,
    styles: Vec<Vec<CellStyle>>,
    formats: Vec<Vec<CellFormat>>,
}

enum CalcIoResult {
    Opened {
        path: PathBuf,
        res: Result<Workbook, String>,
    },
    Exported {
        start_rev: u64,
        res: Result<PathBuf, String>,
    },
}

fn parse_strict_num(s: &str) -> Option<f64> {
    let cleaned = s.trim().replace([',', '₹', '$', ' '], "");
    if cleaned.is_empty() {
        return None;
    }
    if let Some(pct) = cleaned.strip_suffix('%') {
        pct.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v / 100.0)
    } else {
        cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
    }
}

fn format_math_result(res: f64) -> String {
    if !res.is_finite() {
        return "#NUM!".into();
    }
    if res.fract().abs() < 1e-12 && res.abs() < 1e15 {
        format!("{res:.0}")
    } else {
        let s = format!("{res:.10}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        if trimmed == "-0" { "0".into() } else { trimmed.to_string() }
    }
}

pub struct CalcState {
    pub workbook: Workbook,
    /// Active cell (anchor of selection).
    pub sel: (usize, usize),
    /// Opposite corner of selection range (`sel_end == sel` for single cell).
    pub sel_end: (usize, usize),
    pub formula_draft: String,
    pub focus_formula: bool,
    // Inline editing overlay
    pub editing_inline: bool,
    pub inline_draft: String,
    pub focus_inline: bool,
    // Excel Formula Point Mode (Arrow / Shift+Arrow / Ctrl+Shift+Arrow range picking inside `=SUM(`)
    pub point_active: bool,
    pub point_dragging: bool,
    pub point_anchor: (usize, usize),
    pub point_end: (usize, usize),
    pub point_prefix_len: usize,
    pub move_caret_end: bool,
    // Scroll offsets in unscaled px (`f64` stays sub-pixel sharp all the way to XFD1048576!).
    pub scroll_x: f64,
    pub scroll_y: f64,
    // Drag interactions
    pub dragging_select: bool,
    pub fill_drag_target: Option<(usize, usize)>,
    pub resizing_col: Option<(usize, f32, f32)>, // (col, start_pointer_x, start_width)
    pub resizing_row: Option<(usize, f32, f32)>, // (row, start_pointer_y, start_height)
    // Clipboard & Format Painter
    copied: Option<CopiedBlock>,
    pub format_painter: Option<(CellStyle, CellFormat)>,
    // Full workbook Undo/Redo
    pub undo_stack: Vec<Workbook>,
    pub redo_stack: Vec<Workbook>,
    // Backend & IO
    pub lo_status: LibreOfficeStatus,
    pub last_file: Option<PathBuf>,
    pub recalc_rx: Option<Receiver<Result<Workbook, String>>>,
    recalc_start_rev: u64,
    io_rx: Option<Receiver<CalcIoResult>>,
    pub dirty: bool,
    pub edit_rev: u64,
    // Revision-keyed evaluation & UI caches (avoid per-frame full-sheet recalc)
    eval_cache: RefCell<HashMap<(usize, usize, usize), (u64, String, Option<f64>)>>,
    cached_status_stats: Option<(u64, usize, (usize, usize, usize, usize), f64, usize, f64, f64)>,
    cached_filter_rows: Option<(u64, usize, String, u64, Vec<usize>)>,
    cached_cond_rule: Option<(u64, usize, CondRuleCache)>,
    sheet_views: HashMap<usize, ((usize, usize), (usize, usize), f64, f64)>,
    // Ribbon & view state
    pub active_tab: CalcTab,
    pub show_gridlines: bool,
    pub show_headings: bool,
    pub show_formula_bar: bool,
    pub show_formulas: bool,
    pub trace_formulas: bool,
    pub trace_precedents: bool,
    pub trace_dependents: bool,
    pub freeze_top_row: bool,
    pub freeze_first_col: bool,
    pub frozen_rows_custom: usize,
    pub frozen_cols_custom: usize,
    pub rtl: bool,
    pub page_break_preview: bool,
    pub cond_format: bool,
    pub protected: bool,
    pub chart_kind: CalcChartKind,
    pub zoom_pct: u32,
    pub filter_text: String,
    pub find_text: String,
    pub replace_text: String,
    pub show_find_replace: bool,
    pub focus_find: bool,
    // Go To (`Ctrl+G` / `F5`) & Keyboard Shortcuts Cheat Sheet (`F1` / `Ctrl+/`)
    pub go_to_open: bool,
    pub go_to_draft: String,
    pub go_to_focus: bool,
    pub go_to_err: String,
    pub shortcuts_open: bool,
    pub pending_scroll_sel: bool,
    pub suppress_scroll_sel: bool,
    // Sheet tab rename
    pub renaming_sheet: Option<usize>,
    pub rename_draft: String,
    pub focus_rename: bool,
    pub pending_delete_sheet: Option<usize>,
    // Batch 3 modal dialogs
    pub format_cells: FormatCellsState,
    pub function_wizard: FunctionWizardState,
    pub paste_special: PasteSpecialState,
    pub cond_rules: CondRulesState,
    pub format_table: FormatTableState,
    // Batch 4 analytics & charts
    pub col_filter_popup: ColFilterPopupState,
    pub validation_dlg: ValidationDialogState,
    pub multi_sort: MultiSortState,
    pub goal_seek_dlg: GoalSeekState,
    pub toolpak_dlg: crate::calc_excel2007_ui::ToolPakState,
    pub r1c1_mode: bool,
    pub pivot_pane: PivotPaneState,
    pub new_chart_dlg: NewChartDialogState,
    // Excel Data Tools, Sparklines & Slicers dialogs
    pub ttc_dlg: TextToColumnsState,
    pub remove_dupes_dlg: RemoveDupesState,
    pub consolidate_dlg: ConsolidateState,
    pub scenario_dlg: ScenarioManagerState,
    pub data_table_dlg: DataTableState,
    pub forecast_dlg: ForecastSheetState,
    pub subtotal_dlg: SubtotalDialogState,
    pub sparkline_dlg: SparklineDialogState,
    pub slicer_dlg: SlicerDialogState,
    // Batch 5 Page Setup & Print Preview
    pub print_ui: PrintUiState,
    // VBA Macros (Tiers 1 + 2 + 3: Trust Center, Alt+F11 IDE, Alt+F8, Recorder)
    pub vba_ui: VbaUiState,
    // GridCraft-style sequential Excel Ribbon KeyTips (`Alt` / `F10`: `Alt+H, O, I`, `Alt+H, K`, …)
    pub keytips: CalcKeyTips,
    pub ribbon_collapsed: bool,
}

impl Default for CalcState {
    fn default() -> Self {
        Self {
            workbook: Workbook::blank("Book1"),
            sel: (0, 0),
            sel_end: (0, 0),
            formula_draft: String::new(),
            focus_formula: false,
            editing_inline: false,
            inline_draft: String::new(),
            focus_inline: false,
            point_active: false,
            point_dragging: false,
            point_anchor: (0, 0),
            point_end: (0, 0),
            point_prefix_len: 0,
            move_caret_end: false,
            scroll_x: 0.0,
            scroll_y: 0.0,
            dragging_select: false,
            fill_drag_target: None,
            resizing_col: None,
            resizing_row: None,
            copied: None,
            format_painter: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            lo_status: detect_libreoffice(),
            last_file: None,
            recalc_rx: None,
            recalc_start_rev: 0,
            io_rx: None,
            dirty: false,
            edit_rev: 1,
            eval_cache: RefCell::new(HashMap::new()),
            cached_status_stats: None,
            cached_filter_rows: None,
            cached_cond_rule: None,
            sheet_views: HashMap::new(),
            active_tab: CalcTab::Home,
            show_gridlines: true,
            show_headings: true,
            show_formula_bar: true,
            show_formulas: false,
            trace_formulas: false,
            trace_precedents: false,
            trace_dependents: false,
            freeze_top_row: false,
            freeze_first_col: false,
            frozen_rows_custom: 0,
            frozen_cols_custom: 0,
            rtl: false,
            page_break_preview: false,
            cond_format: false,
            protected: false,
            chart_kind: CalcChartKind::None,
            zoom_pct: 100,
            filter_text: String::new(),
            find_text: String::new(),
            replace_text: String::new(),
            show_find_replace: false,
            focus_find: false,
            go_to_open: false,
            go_to_draft: String::new(),
            go_to_focus: false,
            go_to_err: String::new(),
            shortcuts_open: false,
            pending_scroll_sel: false,
            suppress_scroll_sel: false,
            renaming_sheet: None,
            rename_draft: String::new(),
            focus_rename: false,
            pending_delete_sheet: None,
            format_cells: FormatCellsState::default(),
            function_wizard: FunctionWizardState::default(),
            paste_special: PasteSpecialState::default(),
            cond_rules: CondRulesState::default(),
            format_table: FormatTableState::default(),
            col_filter_popup: ColFilterPopupState::default(),
            validation_dlg: ValidationDialogState::default(),
            multi_sort: MultiSortState::default(),
            goal_seek_dlg: GoalSeekState::default(),
            toolpak_dlg: crate::calc_excel2007_ui::ToolPakState::default(),
            r1c1_mode: false,
            pivot_pane: PivotPaneState::default(),
            new_chart_dlg: NewChartDialogState::default(),
            ttc_dlg: TextToColumnsState::default(),
            remove_dupes_dlg: RemoveDupesState::default(),
            consolidate_dlg: ConsolidateState::default(),
            scenario_dlg: ScenarioManagerState::default(),
            data_table_dlg: DataTableState::default(),
            forecast_dlg: ForecastSheetState::default(),
            subtotal_dlg: SubtotalDialogState::default(),
            sparkline_dlg: SparklineDialogState::default(),
            slicer_dlg: SlicerDialogState::default(),
            print_ui: PrintUiState::default(),
            vba_ui: VbaUiState::default(),
            keytips: CalcKeyTips::default(),
            ribbon_collapsed: false,
        }
    }
}

impl CalcState {
    /// Normalized inclusive selection rectangle `(r0, c0, r1, c1)`.
    pub fn sel_rect(&self) -> (usize, usize, usize, usize) {
        (
            self.sel.0.min(self.sel_end.0),
            self.sel.1.min(self.sel_end.1),
            self.sel.0.max(self.sel_end.0),
            self.sel.1.max(self.sel_end.1),
        )
    }

    pub fn save_quick_xlsx(&mut self) -> Option<String> {
        if self.save_current_or_as() {
            let name = self
                .last_file
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "workbook.xlsx".into());
            Some(format!("Saved {name}"))
        } else {
            None
        }
    }

    /// Save synchronously to `last_file` (or prompt Save As `.xlsx` if unsaved).
    /// Returns `true` only if written to disk successfully; clears `dirty` on success.
    pub fn save_current_or_as(&mut self) -> bool {
        let path = match self.last_file.clone() {
            Some(p) => p,
            None => match rfd::FileDialog::new()
                .set_file_name("bharat-workbook.xlsx")
                .add_filter("Spreadsheet", &["xlsx"])
                .save_file()
            {
                Some(p) => p,
                None => return false,
            },
        };
        match export_workbook(&self.workbook, &path) {
            Ok(out) => {
                self.last_file = Some(out);
                self.dirty = false;
                true
            }
            Err(_) => false,
        }
    }

    /// Discard current workbook changes and reset cleanly to a blank `Book1`.
    pub fn discard_to_new(&mut self) {
        self.workbook = Workbook::blank("Book1");
        self.last_file = None;
        self.dirty = false;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.sel = (0, 0);
        self.sel_end = (0, 0);
        self.scroll_x = 0.0;
        self.scroll_y = 0.0;
        self.editing_inline = false;
        self.point_active = false;
        self.point_dragging = false;
        self.renaming_sheet = None;
        self.focus_rename = false;
        self.pending_delete_sheet = None;
        self.col_filter_popup.open = false;
        self.vba_ui.macros_trusted = false;
        self.vba_ui.selected_sub.clear();
        self.vba_ui.active_module = 0;
        self.edit_rev = self.edit_rev.wrapping_add(1);
        self.eval_cache.borrow_mut().clear();
        self.cached_status_stats = None;
        self.cached_filter_rows = None;
        self.cached_cond_rule = None;
        self.sheet_views.clear();
        self.sync_draft();
    }

    fn bump_rev(&mut self) {
        self.edit_rev = self.edit_rev.wrapping_add(1);
        self.dirty = true;
    }

    pub fn undo_public(&mut self) -> Option<String> {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.workbook.clone());
            self.workbook = prev;
            self.edit_rev = self.edit_rev.wrapping_add(1);
            self.dirty = true;
            self.sync_draft();
            Some("Undid last spreadsheet change".into())
        } else {
            None
        }
    }

    pub fn redo_public(&mut self) -> Option<String> {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.workbook.clone());
            self.workbook = next;
            self.edit_rev = self.edit_rev.wrapping_add(1);
            self.dirty = true;
            self.sync_draft();
            Some("Redid spreadsheet change".into())
        } else {
            None
        }
    }

    fn sel_label(&self) -> String {
        let (r0, c0, r1, c1) = self.sel_rect();
        if self.r1c1_mode {
            if r0 == r1 && c0 == c1 {
                bharat_calc::cell_ref_r1c1(r0, c0)
            } else {
                format!("{}:{}", bharat_calc::cell_ref_r1c1(r0, c0), bharat_calc::cell_ref_r1c1(r1, c1))
            }
        } else if r0 == r1 && c0 == c1 {
            format!("{}{}", col_label(c0), r0 + 1)
        } else {
            format!("{}{}:{}{}", col_label(c0), r0 + 1, col_label(c1), r1 + 1)
        }
    }

    fn push_undo_snapshot(&mut self, prev: Workbook) {
        self.undo_stack.push(prev);
        if self.undo_stack.len() > 50 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.bump_rev();
    }

    fn push_undo(&mut self) {
        let prev = self.workbook.clone();
        self.push_undo_snapshot(prev);
    }

    fn sync_freeze_from_active(&mut self) {
        let sheet = self.workbook.active();
        let fr = sheet.frozen_rows;
        let fc = sheet.frozen_cols;
        self.frozen_rows_custom = fr;
        self.frozen_cols_custom = fc;
        self.freeze_top_row = fr == 1;
        self.freeze_first_col = fc == 1;
    }

    fn sync_draft(&mut self) {
        let (r, c) = self.sel;
        self.formula_draft = self.workbook.active().get_raw(r, c).to_string();
    }

    fn switch_sheet(&mut self, next_idx: usize) {
        let len = self.workbook.sheets.len();
        if len == 0 {
            return;
        }
        let target = next_idx.min(len - 1);
        let cur = self.workbook.active_sheet.min(len - 1);
        if cur != target {
            self.sheet_views
                .insert(cur, (self.sel, self.sel_end, self.scroll_x, self.scroll_y));
            self.workbook.active_sheet = target;
            let (ns, ne, sx, sy) = self
                .sheet_views
                .get(&target)
                .copied()
                .unwrap_or(((0, 0), (0, 0), 0.0, 0.0));
            self.sel = (ns.0.min(GRID_ROWS - 1), ns.1.min(GRID_COLS - 1));
            self.sel_end = (ne.0.min(GRID_ROWS - 1), ne.1.min(GRID_COLS - 1));
            self.scroll_x = sx.max(0.0);
            self.scroll_y = sy.max(0.0);
            self.sync_freeze_from_active();
        }
        self.col_filter_popup.open = false;
        self.col_filter_popup.just_opened = false;
        self.editing_inline = false;
        self.point_active = false;
        self.point_dragging = false;
        self.focus_inline = false;
        self.focus_formula = false;
        self.cached_filter_rows = None;
        self.sync_draft();
    }

    fn move_to(&mut self, r: usize, c: usize, extend: bool) {
        let r = r.min(GRID_ROWS - 1);
        let c = c.min(GRID_COLS - 1);
        if extend {
            self.sel_end = (r, c);
        } else {
            self.sel = (r, c);
            self.sel_end = (r, c);
        }
        self.sync_draft();
    }

    fn set_cell(&mut self, r: usize, c: usize, val: String) -> Option<String> {
        if self.protected {
            return Some("Sheet is protected — uncheck Protect Sheet in Review to edit.".into());
        }
        if let Some(rule) = self.workbook.active().validation_for(r, c)
            && let Err(msg) = rule.check(&val)
        {
            return Some(format!("Validation error: {msg}"));
        }
        self.push_undo();
        let rec_val = val.replace('"', "\"\"");
        self.vba_ui.record(format!("Range(\"{}{}\").Value = \"{rec_val}\"", col_label(c), r + 1));
        self.workbook.active_mut().set_raw(r, c, val);
        self.sync_draft();
        None
    }

    fn modify_sel_style(&mut self, mut f: impl FnMut(&mut CellStyle)) -> Option<String> {
        if self.protected {
            return Some("Sheet is protected".into());
        }
        let (r0, c0, r1, c1) = self.sel_rect();
        self.push_undo();
        let sheet = self.workbook.active_mut();
        let area = (r1 - r0 + 1).saturating_mul(c1 - c0 + 1);
        if area > 10_000 {
            let coords: Vec<(usize, usize)> = sheet
                .cells
                .keys()
                .copied()
                .filter(|&(r, c)| r >= r0 && r <= r1 && c >= c0 && c <= c1)
                .collect();
            for (r, c) in coords {
                let mut st = sheet.get_style(r, c);
                f(&mut st);
                sheet.set_style(r, c, st);
            }
        } else {
            for r in r0..=r1 {
                for c in c0..=c1 {
                    let mut st = sheet.get_style(r, c);
                    f(&mut st);
                    sheet.set_style(r, c, st);
                }
            }
        }
        None
    }

    fn set_sel_format(&mut self, fmt: CellFormat) -> Option<String> {
        if self.protected {
            return Some("Sheet is protected".into());
        }
        let (r0, c0, r1, c1) = self.sel_rect();
        self.push_undo();
        let sheet = self.workbook.active_mut();
        let area = (r1 - r0 + 1).saturating_mul(c1 - c0 + 1);
        if area > 10_000 {
            let coords: Vec<(usize, usize)> = sheet
                .cells
                .keys()
                .copied()
                .filter(|&(r, c)| r >= r0 && r <= r1 && c >= c0 && c <= c1)
                .collect();
            for (r, c) in coords {
                sheet.set_format(r, c, fmt);
            }
        } else {
            for r in r0..=r1 {
                for c in c0..=c1 {
                    sheet.set_format(r, c, fmt);
                }
            }
        }
        None
    }

    fn copy_selection(&mut self, ctx: &egui::Context) -> String {
        let (mut r0, mut c0, mut r1, mut c1) = self.sel_rect();
        // Clamp huge full-sheet/column copies to the non-empty bounding box so Ctrl+A / Ctrl+C stays instant!
        if (r1 - r0 + 1).saturating_mul(c1 - c0 + 1) > 25_000 {
            let max_r = self.workbook.active().cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
            let max_c = self.workbook.active().cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
            r0 = r0.min(max_r);
            c0 = c0.min(max_c);
            r1 = r1.min(max_r).max(r0);
            c1 = c1.min(max_c).max(c0);
        }
        let si = self.workbook.active_sheet;
        let rows = r1 - r0 + 1;
        let cols = c1 - c0 + 1;
        let mut cells = Vec::with_capacity(rows);
        let mut values = Vec::with_capacity(rows);
        let mut styles = Vec::with_capacity(rows);
        let mut formats = Vec::with_capacity(rows);
        let mut tsv = String::new();
        for r in r0..=r1 {
            let mut cr = Vec::with_capacity(cols);
            let mut vr = Vec::with_capacity(cols);
            let mut sr = Vec::with_capacity(cols);
            let mut fr = Vec::with_capacity(cols);
            for c in c0..=c1 {
                if c > c0 {
                    tsv.push('\t');
                }
                let raw = self.workbook.active().get_raw(r, c).to_string();
                let disp = self.workbook.display_value(si, r, c);
                tsv.push_str(&disp);
                cr.push(raw);
                vr.push(disp);
                sr.push(self.workbook.active().get_style(r, c));
                fr.push(self.workbook.active().formats.get(&(r, c)).copied().unwrap_or(CellFormat::General));
            }
            tsv.push('\n');
            cells.push(cr);
            values.push(vr);
            styles.push(sr);
            formats.push(fr);
        }
        ctx.copy_text(tsv.trim_end_matches('\n').to_string());
        self.copied = Some(CopiedBlock {
            src_r0: r0,
            src_c0: c0,
            rows,
            cols,
            cells,
            values,
            styles,
            formats,
        });
        format!("Copied {} ({rows}×{cols})", self.sel_label())
    }

    fn paste_selection(&mut self, values_only: bool) -> Option<String> {
        if self.protected {
            return Some("Sheet is protected".into());
        }
        let block = self.copied.clone()?;
        let (tr, tc) = self.sel;
        let d_row = tr as isize - block.src_r0 as isize;
        let d_col = tc as isize - block.src_c0 as isize;
        self.push_undo();
        let sheet = self.workbook.active_mut();
        for dr in 0..block.rows {
            for dc in 0..block.cols {
                let r = tr + dr;
                let c = tc + dc;
                if r >= GRID_ROWS || c >= GRID_COLS {
                    continue;
                }
                if values_only {
                    sheet.set_raw(r, c, block.values[dr][dc].clone());
                } else {
                    let shifted = shift_formula_refs(&block.cells[dr][dc], d_row, d_col);
                    sheet.set_raw(r, c, shifted);
                    sheet.set_style(r, c, block.styles[dr][dc]);
                    sheet.set_format(r, c, block.formats[dr][dc]);
                }
            }
        }
        self.sel_end = (
            (tr + block.rows - 1).min(GRID_ROWS - 1),
            (tc + block.cols - 1).min(GRID_COLS - 1),
        );
        self.sync_draft();
        Some(if values_only { "Pasted values".into() } else { "Pasted range".into() })
    }

    fn paste_special_apply(&mut self) -> Option<String> {
        if self.protected {
            return Some("Sheet is protected".into());
        }
        let block = self.copied.clone()?;
        let opts = self.paste_special.clone();
        let (tr, tc) = self.sel;
        let out_rows = if opts.transpose { block.cols } else { block.rows };
        let out_cols = if opts.transpose { block.rows } else { block.cols };
        self.push_undo();
        let si = self.workbook.active_sheet;
        for dr in 0..out_rows {
            for dc in 0..out_cols {
                let (sr, sc) = if opts.transpose { (dc, dr) } else { (dr, dc) };
                let r = tr + dr;
                let c = tc + dc;
                if r >= GRID_ROWS || c >= GRID_COLS {
                    continue;
                }
                let raw_src = &block.cells[sr][sc];
                let val_src = &block.values[sr][sc];
                if opts.skip_blanks && raw_src.is_empty() && val_src.is_empty() {
                    continue;
                }
                if opts.mode == PasteSpecialMode::Formats {
                    let s = &mut self.workbook.sheets[si];
                    s.set_style(r, c, block.styles[sr][sc]);
                    s.set_format(r, c, block.formats[sr][sc]);
                    continue;
                }
                let next_text = if opts.op != PasteSpecialOp::None {
                    let Some(rhs) = parse_strict_num(val_src) else {
                        continue;
                    };
                    let dst_raw = self.workbook.sheets[si].get_raw(r, c);
                    if dst_raw.trim().is_empty() || dst_raw.trim_start().starts_with('=') {
                        continue;
                    }
                    let Some(lhs) = parse_strict_num(dst_raw) else {
                        continue;
                    };
                    let res = match opts.op {
                        PasteSpecialOp::None => lhs,
                        PasteSpecialOp::Add => lhs + rhs,
                        PasteSpecialOp::Subtract => lhs - rhs,
                        PasteSpecialOp::Multiply => lhs * rhs,
                        PasteSpecialOp::Divide => {
                            if rhs == 0.0 {
                                continue;
                            }
                            lhs / rhs
                        }
                    };
                    format_math_result(res)
                } else {
                    let d_row = r as isize - (block.src_r0 + sr) as isize;
                    let d_col = c as isize - (block.src_c0 + sc) as isize;
                    match opts.mode {
                        PasteSpecialMode::All => shift_formula_refs(raw_src, d_row, d_col),
                        PasteSpecialMode::Values => val_src.clone(),
                        PasteSpecialMode::Formulas => shift_formula_refs(raw_src, d_row, d_col),
                        PasteSpecialMode::Formats => unreachable!(),
                    }
                };
                let s = &mut self.workbook.sheets[si];
                s.set_raw(r, c, next_text);
                if opts.mode == PasteSpecialMode::All {
                    s.set_style(r, c, block.styles[sr][sc]);
                    s.set_format(r, c, block.formats[sr][sc]);
                }
            }
        }
        self.sel_end = (
            (tr + out_rows - 1).min(GRID_ROWS - 1),
            (tc + out_cols - 1).min(GRID_COLS - 1),
        );
        self.sync_draft();
        Some(if opts.transpose { "Paste Special (transposed)".into() } else { "Paste Special applied".into() })
    }

    fn fill_range_to(&mut self, target_r: usize, target_c: usize) -> Option<String> {
        if self.protected {
            return Some("Sheet is protected".into());
        }
        let (r0, c0, r1, c1) = self.sel_rect();
        if target_r >= r0 && target_r <= r1 && target_c >= c0 && target_c <= c1 {
            return None;
        }
        self.push_undo();
        let sheet = self.workbook.active_mut();
        let src_h = r1 - r0 + 1;
        let src_w = c1 - c0 + 1;
        let format_series_val = |val: f64| -> String {
            if val.fract().abs() < 1e-9 {
                format!("{val:.0}")
            } else {
                format!("{val:.2}")
            }
        };
        let fill_vert = target_r > r1 || target_r < r0;
        if fill_vert && target_r > r1 {
            // Fill downward (relative formula shift or numeric series).
            for r in (r1 + 1)..=target_r.min(GRID_ROWS - 1) {
                for c in c0..=c1 {
                    let src_r = r0 + (r - r0) % src_h;
                    let raw = sheet.get_raw(src_r, c).to_string();
                    let next_val = if raw.starts_with('=') {
                        shift_formula_refs(&raw, (r - src_r) as isize, 0)
                    } else if src_h >= 2
                        && let (Ok(v0), Ok(v1)) = (
                            sheet.get_raw(r0, c).trim().parse::<f64>(),
                            sheet.get_raw(r1, c).trim().parse::<f64>(),
                        )
                    {
                        let step = (v1 - v0) / (r1 - r0) as f64;
                        format_series_val(v0 + step * (r - r0) as f64)
                    } else {
                        raw
                    };
                    sheet.set_raw(r, c, next_val);
                    sheet.set_style(r, c, sheet.get_style(src_r, c));
                    let fmt = sheet.formats.get(&(src_r, c)).copied().unwrap_or(CellFormat::General);
                    sheet.set_format(r, c, fmt);
                }
            }
            self.sel_end = (target_r.min(GRID_ROWS - 1), c1);
        } else if fill_vert && target_r < r0 {
            // Fill upward (negative relative formula shift or reverse numeric series).
            for r in (target_r..r0).rev() {
                for c in c0..=c1 {
                    let src_r = r1 - ((r1 - r) % src_h);
                    let raw = sheet.get_raw(src_r, c).to_string();
                    let next_val = if raw.starts_with('=') {
                        shift_formula_refs(&raw, r as isize - src_r as isize, 0)
                    } else if src_h >= 2
                        && let (Ok(v0), Ok(v1)) = (
                            sheet.get_raw(r0, c).trim().parse::<f64>(),
                            sheet.get_raw(r1, c).trim().parse::<f64>(),
                        )
                    {
                        let step = (v1 - v0) / (r1 - r0) as f64;
                        format_series_val(v0 + step * (r as f64 - r0 as f64))
                    } else {
                        raw
                    };
                    sheet.set_raw(r, c, next_val);
                    sheet.set_style(r, c, sheet.get_style(src_r, c));
                    let fmt = sheet.formats.get(&(src_r, c)).copied().unwrap_or(CellFormat::General);
                    sheet.set_format(r, c, fmt);
                }
            }
            self.sel = (target_r, c0);
            self.sel_end = (r1, c1);
        } else if target_c > c1 {
            // Fill rightward (relative formula shift or numeric series).
            for c in (c1 + 1)..=target_c.min(GRID_COLS - 1) {
                for r in r0..=r1 {
                    let src_c = c0 + (c - c0) % src_w;
                    let raw = sheet.get_raw(r, src_c).to_string();
                    let next_val = if raw.starts_with('=') {
                        shift_formula_refs(&raw, 0, (c - src_c) as isize)
                    } else if src_w >= 2
                        && let (Ok(v0), Ok(v1)) = (
                            sheet.get_raw(r, c0).trim().parse::<f64>(),
                            sheet.get_raw(r, c1).trim().parse::<f64>(),
                        )
                    {
                        let step = (v1 - v0) / (c1 - c0) as f64;
                        format_series_val(v0 + step * (c - c0) as f64)
                    } else {
                        raw
                    };
                    sheet.set_raw(r, c, next_val);
                    sheet.set_style(r, c, sheet.get_style(r, src_c));
                    let fmt = sheet.formats.get(&(r, src_c)).copied().unwrap_or(CellFormat::General);
                    sheet.set_format(r, c, fmt);
                }
            }
            self.sel_end = (r1, target_c.min(GRID_COLS - 1));
        } else if target_c < c0 {
            // Fill leftward (negative relative formula shift or reverse numeric series).
            for c in (target_c..c0).rev() {
                for r in r0..=r1 {
                    let src_c = c1 - ((c1 - c) % src_w);
                    let raw = sheet.get_raw(r, src_c).to_string();
                    let next_val = if raw.starts_with('=') {
                        shift_formula_refs(&raw, 0, c as isize - src_c as isize)
                    } else if src_w >= 2
                        && let (Ok(v0), Ok(v1)) = (
                            sheet.get_raw(r, c0).trim().parse::<f64>(),
                            sheet.get_raw(r, c1).trim().parse::<f64>(),
                        )
                    {
                        let step = (v1 - v0) / (c1 - c0) as f64;
                        format_series_val(v0 + step * (c as f64 - c0 as f64))
                    } else {
                        raw
                    };
                    sheet.set_raw(r, c, next_val);
                    sheet.set_style(r, c, sheet.get_style(r, src_c));
                    let fmt = sheet.formats.get(&(r, src_c)).copied().unwrap_or(CellFormat::General);
                    sheet.set_format(r, c, fmt);
                }
            }
            self.sel = (r0, target_c);
            self.sel_end = (r1, c1);
        }
        self.sync_draft();
        Some("Auto-filled selection".into())
    }

    fn shift_axis(&mut self, is_row: bool, index: usize, delta: isize) -> String {
        if self.protected {
            return "Sheet is protected".into();
        }
        self.push_undo();
        let sheet = self.workbook.active_mut();

        let remap = |k: (usize, usize)| -> Option<(usize, usize)> {
            let (r, c) = k;
            if is_row {
                if delta < 0 && r == index {
                    None
                } else if r >= index {
                    Some(((r as isize + delta) as usize, c))
                } else {
                    Some((r, c))
                }
            } else if delta < 0 && c == index {
                None
            } else if c >= index {
                Some((r, (c as isize + delta) as usize))
            } else {
                Some((r, c))
            }
        };

        let active_name = sheet.name.clone();
        let mut next_cells = BTreeMap::new();
        for (k, v) in std::mem::take(&mut sheet.cells) {
            if let Some(nk) = remap(k) {
                next_cells.insert(
                    nk,
                    rewrite_formula_for_axis_on_sheet(&v, &active_name, is_row, index, delta),
                );
            }
        }
        sheet.cells = next_cells;

        let mut next_styles = BTreeMap::new();
        for (k, v) in std::mem::take(&mut sheet.styles) {
            if let Some(nk) = remap(k) {
                next_styles.insert(nk, v);
            }
        }
        sheet.styles = next_styles;

        let mut next_formats = BTreeMap::new();
        for (k, v) in std::mem::take(&mut sheet.formats) {
            if let Some(nk) = remap(k) {
                next_formats.insert(nk, v);
            }
        }
        sheet.formats = next_formats;

        let mut next_notes = BTreeMap::new();
        for (k, v) in std::mem::take(&mut sheet.notes) {
            if let Some(nk) = remap(k) {
                next_notes.insert(nk, v);
            }
        }
        sheet.notes = next_notes;

        self.sync_draft();
        let kind = if is_row { "row" } else { "column" };
        let verb = if delta > 0 { "Inserted" } else { "Deleted" };
        format!("{verb} {kind} & updated formulas")
    }

    fn sort_by_active_col(&mut self, asc: bool) -> String {
        if self.protected {
            return "Sheet is protected".into();
        }
        let sort_col = self.sel.1;
        let max_r = self.workbook.active().cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
        if max_r <= 1 {
            return "Need at least 2 data rows to sort".into();
        }
        self.push_undo();
        let si = self.workbook.active_sheet;
        Workbook::sort_multi_wb(
            &mut self.workbook,
            si,
            &[SortLevel {
                col: sort_col,
                ascending: asc,
            }],
        );
        self.cached_filter_rows = None;
        self.sync_draft();
        format!("Sorted {} {}", col_label(sort_col), if asc { "A→Z" } else { "Z→A" })
    }

    fn remove_duplicates(&mut self) -> String {
        if self.protected {
            return "Sheet is protected".into();
        }
        self.push_undo();
        let sheet = self.workbook.active_mut();
        let max_r = sheet.cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
        let max_c = sheet.cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
        let mut seen = BTreeSet::new();
        let mut kept = Vec::new();
        let mut removed = 0usize;
        for r in 1..=max_r {
            let row: Vec<String> = (0..=max_c).map(|c| sheet.get_raw(r, c).to_string()).collect();
            if row.iter().all(|s| s.trim().is_empty()) {
                continue;
            }
            if seen.insert(row.clone()) {
                kept.push(row);
            } else {
                removed += 1;
            }
        }
        for r in 1..=max_r {
            for c in 0..=max_c {
                sheet.cells.remove(&(r, c));
            }
        }
        for (i, row) in kept.into_iter().enumerate() {
            for (c, val) in row.into_iter().enumerate() {
                sheet.set_raw(i + 1, c, val);
            }
        }
        self.sync_draft();
        format!("Removed {removed} duplicate row(s)")
    }

    fn replace_all(&mut self) -> String {
        if self.protected {
            return "Sheet is protected".into();
        }
        let find = self.find_text.trim().to_string();
        if find.is_empty() {
            return "Enter text to find first".into();
        }
        let repl = self.replace_text.clone();
        self.push_undo();
        let mut count = 0usize;
        for v in self.workbook.active_mut().cells.values_mut() {
            if v.contains(&find) {
                *v = v.replace(&find, &repl);
                count += 1;
            }
        }
        self.sync_draft();
        format!("Replaced {count} cell(s)")
    }

    fn text_to_columns(&mut self) -> String {
        if self.protected {
            return "Sheet is protected".into();
        }
        let (r, c) = self.sel;
        let raw = self.workbook.active().get_raw(r, c).to_string();
        if !raw.contains(',') {
            return "Active cell has no commas to split".into();
        }
        self.push_undo();
        let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
        for (i, p) in parts.iter().enumerate() {
            if c + i < GRID_COLS {
                self.workbook.active_mut().set_raw(r, c + i, (*p).to_string());
            }
        }
        self.sync_draft();
        format!("Split into {} columns", parts.len())
    }

    fn insert_subtotal_row(&mut self) -> String {
        if self.protected {
            return "Sheet is protected".into();
        }
        self.push_undo();
        let si = self.workbook.active_sheet;
        let max_r = self.workbook.sheets[si].cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
        let max_c = self.workbook.sheets[si].cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
        let sub_r = (max_r + 1).min(GRID_ROWS - 1);
        let mut cols_with_nums = Vec::new();
        for c in 1..=max_c {
            if (1..=max_r).any(|r| eval_workbook_cell(&self.workbook, si, r, c).is_ok()) {
                cols_with_nums.push(c);
            }
        }
        let sheet = self.workbook.active_mut();
        sheet.set_raw(sub_r, 0, "Subtotal");
        sheet.set_style(sub_r, 0, CellStyle { bold: true, ..Default::default() });
        for c in cols_with_nums {
            let col = col_label(c);
            sheet.set_raw(sub_r, c, format!("=SUM({col}2:{col}{})", max_r + 1));
            sheet.set_style(sub_r, c, CellStyle { bold: true, ..Default::default() });
        }
        self.move_to(sub_r, 0, false);
        format!("Inserted Subtotal row at {}", sub_r + 1)
    }

    fn generate_pivot_summary(&mut self) -> String {
        let si = self.workbook.active_sheet;
        let max_r = self.workbook.sheets[si].cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
        let mut totals: BTreeMap<String, f64> = BTreeMap::new();
        for r in 1..=max_r {
            let key = self.workbook.display_value(si, r, 0);
            if key.trim().is_empty() || key.eq_ignore_ascii_case("grand total") || key.eq_ignore_ascii_case("subtotal") {
                continue;
            }
            let val = eval_workbook_cell(&self.workbook, si, r, 1).unwrap_or(0.0);
            *totals.entry(key).or_insert(0.0) += val;
        }
        self.push_undo();
        let mut piv = Sheet::new("Pivot Summary");
        piv.set_raw(0, 0, "Category (Row)");
        piv.set_raw(0, 1, "Sum of Col B");
        piv.set_style(0, 0, CellStyle { bold: true, ..Default::default() });
        piv.set_style(0, 1, CellStyle { bold: true, ..Default::default() });
        let mut r = 1usize;
        for (k, v) in totals {
            piv.set_raw(r, 0, k);
            piv.set_raw(r, 1, format!("{v:.2}"));
            piv.set_format(r, 1, CellFormat::InrCurrency);
            r += 1;
        }
        if r > 1 {
            piv.set_raw(r, 0, "Grand Total");
            piv.set_raw(r, 1, format!("=SUM(B2:B{r})"));
            piv.set_format(r, 1, CellFormat::InrCurrency);
            piv.set_style(r, 0, CellStyle { bold: true, ..Default::default() });
            piv.set_style(r, 1, CellStyle { bold: true, ..Default::default() });
        }
        self.workbook.sheets.push(piv);
        self.workbook.active_sheet = self.workbook.sheets.len() - 1;
        self.move_to(0, 0, false);
        "Created Pivot Summary worksheet".into()
    }

    fn load_salary_template(&mut self) -> String {
        self.push_undo();
        let mut s = Sheet::new("Salary Slip");
        for (c, h) in ["Component", "Earnings (₹)", "Deductions (₹)"].iter().enumerate() {
            s.set_raw(0, c, *h);
            s.set_style(0, c, CellStyle { bold: true, ..Default::default() });
        }
        for (r, (name, earn, ded)) in [
            ("Basic Pay", "45000", "0"),
            ("HRA (40%)", "18000", "0"),
            ("Special Allowance", "12000", "0"),
            ("Provident Fund", "0", "5400"),
            ("Professional Tax", "0", "200"),
            ("TDS", "0", "4500"),
        ]
        .iter()
        .enumerate()
        {
            s.set_raw(r + 1, 0, *name);
            s.set_raw(r + 1, 1, *earn);
            s.set_raw(r + 1, 2, *ded);
            s.set_format(r + 1, 1, CellFormat::InrCurrency);
            s.set_format(r + 1, 2, CellFormat::InrCurrency);
        }
        s.set_raw(7, 0, "Totals");
        s.set_raw(7, 1, "=SUM(B2:B7)");
        s.set_raw(7, 2, "=SUM(C2:C7)");
        s.set_format(7, 1, CellFormat::InrCurrency);
        s.set_format(7, 2, CellFormat::InrCurrency);
        s.set_raw(8, 0, "NET PAY");
        s.set_raw(8, 1, "=B8-C8");
        s.set_format(8, 1, CellFormat::InrCurrency);
        s.set_style(8, 0, CellStyle { bold: true, ..Default::default() });
        s.set_style(8, 1, CellStyle { bold: true, fill_rgb: Some([0x14, 0x53, 0x2D]), text_rgb: Some([0xFF, 0xFF, 0xFF]), ..Default::default() });
        self.workbook.sheets.push(s);
        self.workbook.active_sheet = self.workbook.sheets.len() - 1;
        self.move_to(8, 1, false);
        "Added Salary Slip worksheet".into()
    }

    fn export_markdown_table(&self) -> String {
        let si = self.workbook.active_sheet;
        let sheet = self.workbook.active();
        let max_r = sheet.cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
        let max_c = sheet.cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
        let mut out = String::new();
        for r in 0..=max_r {
            out.push('|');
            for c in 0..=max_c {
                out.push(' ');
                out.push_str(&self.workbook.display_value(si, r, c));
                out.push_str(" |");
            }
            out.push('\n');
            if r == 0 {
                out.push('|');
                for _ in 0..=max_c {
                    out.push_str(" --- |");
                }
                out.push('\n');
            }
        }
        out
    }

    fn auto_sum(&mut self) -> String {
        let (r, c) = self.sel;
        if r == 0 {
            return "Move below a column of numbers for AutoSum".into();
        }
        let mut start = r;
        while start > 0 {
            let v = self.workbook.active().get_raw(start - 1, c);
            if v.trim().is_empty() {
                break;
            }
            if start > 1 || eval_workbook_cell(&self.workbook, self.workbook.active_sheet, start - 1, c).is_ok() {
                start -= 1;
            } else {
                break;
            }
        }
        let col = col_label(c);
        let formula = if start < r {
            format!("=SUM({col}{}:{col}{})", start + 1, r)
        } else {
            format!("=SUM({col}1:{col}{})", r)
        };
        if let Some(err) = self.set_cell(r, c, formula.clone()) {
            return err;
        }
        format!("Inserted AutoSum {formula}")
    }

    fn autofit_col(&mut self, c: usize) {
        let si = self.workbook.active_sheet;
        let max_r = self.workbook.sheets[si].cells.keys().map(|(r, _)| *r).max().unwrap_or(0).min(120);
        let mut max_len = 5usize;
        for r in 0..=max_r {
            max_len = max_len.max(self.workbook.display_value(si, r, c).chars().count());
        }
        let w = (max_len as f32 * 7.8 + 20.0).clamp(58.0, 320.0);
        self.workbook.active_mut().col_widths.insert(c, w);
    }

    fn autofit_row(&mut self, r: usize) {
        let si = self.workbook.active_sheet;
        let cols: Vec<usize> = self.workbook.sheets[si]
            .cells
            .keys()
            .filter_map(|&(rr, cc)| (rr == r).then_some(cc))
            .collect();
        let mut max_lines = 1usize;
        for c in cols {
            let txt = self.workbook.display_value(si, r, c);
            max_lines = max_lines.max(txt.lines().count().max(1));
        }
        let h = (max_lines as f32 * 16.0 + 8.0).clamp(DEFAULT_ROW_H, 160.0);
        self.workbook.active_mut().row_heights.insert(r, h);
    }

    fn clear_formats(&mut self) -> Option<String> {
        if self.protected {
            return Some("Sheet is protected".into());
        }
        let (r0, c0, r1, c1) = self.sel_rect();
        self.push_undo();
        let sheet = self.workbook.active_mut();
        sheet.styles.retain(|&(rr, cc), _| !(rr >= r0 && rr <= r1 && cc >= c0 && cc <= c1));
        sheet.formats.retain(|&(rr, cc), _| !(rr >= r0 && rr <= r1 && cc >= c0 && cc <= c1));
        Some(format!("Cleared formats in {}", self.sel_label()))
    }

    fn clear_all(&mut self) -> Option<String> {
        if self.protected {
            return Some("Sheet is protected".into());
        }
        let (r0, c0, r1, c1) = self.sel_rect();
        self.push_undo();
        let sheet = self.workbook.active_mut();
        sheet.cells.retain(|&(rr, cc), _| !(rr >= r0 && rr <= r1 && cc >= c0 && cc <= c1));
        sheet.styles.retain(|&(rr, cc), _| !(rr >= r0 && rr <= r1 && cc >= c0 && cc <= c1));
        sheet.formats.retain(|&(rr, cc), _| !(rr >= r0 && rr <= r1 && cc >= c0 && cc <= c1));
        sheet.notes.retain(|&(rr, cc), _| !(rr >= r0 && rr <= r1 && cc >= c0 && cc <= c1));
        self.sync_draft();
        Some(format!("Cleared all in {}", self.sel_label()))
    }

    fn fill_left(&mut self) -> Option<String> {
        if self.protected {
            return Some("Sheet is protected".into());
        }
        let (r0, c0, r1, c1) = self.sel_rect();
        if c1 > c0 {
            self.push_undo();
            let sheet = self.workbook.active_mut();
            for rr in r0..=r1 {
                let src = sheet.get_raw(rr, c1).to_string();
                for cc in c0..c1 {
                    let shifted = shift_formula_refs(&src, 0, cc as isize - c1 as isize);
                    sheet.set_raw(rr, cc, shifted);
                }
            }
            self.sync_draft();
            Some("Filled left".into())
        } else if c1 + 1 < GRID_COLS {
            let src = self.workbook.active().get_raw(r0, c1 + 1).to_string();
            let shifted = shift_formula_refs(&src, 0, -1);
            self.set_cell(r0, c0, shifted).or_else(|| Some("Filled left".into()))
        } else {
            None
        }
    }

    fn fill_up(&mut self) -> Option<String> {
        if self.protected {
            return Some("Sheet is protected".into());
        }
        let (r0, c0, r1, c1) = self.sel_rect();
        if r1 > r0 {
            self.push_undo();
            let sheet = self.workbook.active_mut();
            for cc in c0..=c1 {
                let src = sheet.get_raw(r1, cc).to_string();
                for rr in r0..r1 {
                    let shifted = shift_formula_refs(&src, rr as isize - r1 as isize, 0);
                    sheet.set_raw(rr, cc, shifted);
                }
            }
            self.sync_draft();
            Some("Filled up".into())
        } else if r1 + 1 < GRID_ROWS {
            let src = self.workbook.active().get_raw(r1 + 1, c0).to_string();
            let shifted = shift_formula_refs(&src, -1, 0);
            self.set_cell(r0, c0, shifted).or_else(|| Some("Filled up".into()))
        } else {
            None
        }
    }

    fn select_current_region(&mut self) {
        let sheet = self.workbook.active();
        let has = |r: usize, c: usize| !sheet.get_raw(r, c).trim().is_empty();
        let (sr, sc) = self.sel;
        if !has(sr, sc) {
            return;
        }
        let (mut r0, mut r1, mut c0, mut c1) = (sr, sr, sc, sc);
        let mut expanded = true;
        while expanded {
            expanded = false;
            if r0 > 0 && (c0..=c1).any(|c| has(r0 - 1, c)) {
                r0 -= 1;
                expanded = true;
            }
            if r1 + 1 < GRID_ROWS && (c0..=c1).any(|c| has(r1 + 1, c)) {
                r1 += 1;
                expanded = true;
            }
            if c0 > 0 && (r0..=r1).any(|r| has(r, c0 - 1)) {
                c0 -= 1;
                expanded = true;
            }
            if c1 + 1 < GRID_COLS && (r0..=r1).any(|r| has(r, c1 + 1)) {
                c1 += 1;
                expanded = true;
            }
        }
        self.sel = (r0, c0);
        self.sel_end = (r1, c1);
        self.suppress_scroll_sel = true;
    }

    /// Authentic Microsoft Excel `Ctrl+A`:
    /// 1) If the active cell sits inside non-empty data and isn't already selecting that contiguous
    ///    Current Region, select the Current Region.
    /// 2) Otherwise (blank sheet, empty active cell, or region already selected), select the full
    ///    worksheet `A1:XFD1048576` — keeping the viewport right where the user is looking!
    fn select_all_smart(&mut self) {
        let cur_rect = self.sel_rect();
        let sheet = self.workbook.active();
        let has = |r: usize, c: usize| !sheet.get_raw(r, c).trim().is_empty();
        let (sr, sc) = self.sel;
        let region = if has(sr, sc) {
            let (mut r0, mut r1, mut c0, mut c1) = (sr, sr, sc, sc);
            let mut expanded = true;
            while expanded {
                expanded = false;
                if r0 > 0 && (c0..=c1).any(|c| has(r0 - 1, c)) {
                    r0 -= 1;
                    expanded = true;
                }
                if r1 + 1 < GRID_ROWS && (c0..=c1).any(|c| has(r1 + 1, c)) {
                    r1 += 1;
                    expanded = true;
                }
                if c0 > 0 && (r0..=r1).any(|r| has(r, c0 - 1)) {
                    c0 -= 1;
                    expanded = true;
                }
                if c1 + 1 < GRID_COLS && (r0..=r1).any(|r| has(r, c1 + 1)) {
                    c1 += 1;
                    expanded = true;
                }
            }
            Some((r0, c0, r1, c1))
        } else {
            None
        };
        if let Some((r0, c0, r1, c1)) = region
            && (r0 != r1 || c0 != c1)
            && cur_rect != (r0, c0, r1, c1)
        {
            self.sel = (r0, c0);
            self.sel_end = (r1, c1);
        } else {
            self.sel = (0, 0);
            self.sel_end = (GRID_ROWS - 1, GRID_COLS - 1);
        }
        self.suppress_scroll_sel = true;
    }

    fn next_corner(&mut self) {
        let (r0, c0, r1, c1) = self.sel_rect();
        if r0 == r1 && c0 == c1 {
            return;
        }
        let next = if self.sel == (r0, c0) {
            ((r0, c1), (r1, c0))
        } else if self.sel == (r0, c1) {
            ((r1, c1), (r0, c0))
        } else if self.sel == (r1, c1) {
            ((r1, c0), (r0, c1))
        } else {
            ((r0, c0), (r1, c1))
        };
        self.sel = next.0;
        self.sel_end = next.1;
        self.pending_scroll_sel = true;
    }

    fn has_modal_open(&self) -> bool {
        self.format_cells.open
            || self.paste_special.open
            || self.cond_rules.open
            || self.format_table.open
            || self.validation_dlg.open
            || self.multi_sort.open
            || self.goal_seek_dlg.open
            || self.toolpak_dlg.open
            || self.new_chart_dlg.open
            || self.col_filter_popup.open
            || self.print_ui.page_setup_open
            || self.print_ui.preview_open
            || self.vba_ui.ide_open
            || self.vba_ui.macros_open
            || self.ttc_dlg.open
            || self.remove_dupes_dlg.open
            || self.consolidate_dlg.open
            || self.scenario_dlg.open
            || self.data_table_dlg.open
            || self.forecast_dlg.open
            || self.function_wizard.open
            || self.subtotal_dlg.open
            || self.sparkline_dlg.open
            || self.slicer_dlg.open
            || self.go_to_open
            || self.shortcuts_open
            || self.pending_delete_sheet.is_some()
    }

    fn dispatch_keytip(&mut self, act: KtAction, ctx: &egui::Context) -> Option<String> {
        let (r0, c0, r1, c1) = self.sel_rect();
        match act {
            KtAction::Tab(t) => {
                self.active_tab = t;
                None
            }
            KtAction::FileNew => Some(self.reset_blank_workbook()),
            KtAction::FileOpen => self.open_dialog(ctx),
            KtAction::FileSaveXlsx => self.save_as_dialog("xlsx", ctx),
            KtAction::FileExportPdf => self.save_as_dialog("pdf", ctx),
            KtAction::FileCloseSheet => Some(self.close_active_sheet()),
            KtAction::Paste => self.apply_action(CalcAction::Paste, ctx),
            KtAction::PasteValues => self.apply_action(CalcAction::PasteValues, ctx),
            KtAction::PasteSpecial => self.apply_action(CalcAction::OpenPasteSpecial, ctx),
            KtAction::Cut => self.apply_action(CalcAction::Cut, ctx),
            KtAction::Copy => self.apply_action(CalcAction::Copy, ctx),
            KtAction::FormatPainter => self.apply_action(CalcAction::FormatPainter, ctx),
            KtAction::ToggleBold => self.apply_action(CalcAction::ToggleBold, ctx),
            KtAction::ToggleItalic => self.apply_action(CalcAction::ToggleItalic, ctx),
            KtAction::ToggleUnderline => self.apply_action(CalcAction::ToggleUnderline, ctx),
            KtAction::ToggleStrike => self.apply_action(CalcAction::ToggleStrike, ctx),
            KtAction::FormatCellsFont => {
                self.format_cells.tab = FormatCellsTab::Font;
                self.apply_action(CalcAction::OpenFormatCells, ctx)
            }
            KtAction::FormatCellsNumber => {
                self.format_cells.tab = FormatCellsTab::Number;
                self.apply_action(CalcAction::OpenFormatCells, ctx)
            }
            KtAction::FormatCellsBorder => {
                self.format_cells.tab = FormatCellsTab::Border;
                self.apply_action(CalcAction::OpenFormatCells, ctx)
            }
            KtAction::FormatCellsAlignment => {
                self.format_cells.tab = FormatCellsTab::Alignment;
                self.apply_action(CalcAction::OpenFormatCells, ctx)
            }
            KtAction::FormatCellsFill => {
                self.format_cells.tab = FormatCellsTab::Fill;
                self.apply_action(CalcAction::OpenFormatCells, ctx)
            }
            KtAction::FormatCells => self.apply_action(CalcAction::OpenFormatCells, ctx),
            KtAction::AlignLeft => self.apply_action(CalcAction::SetAlign(CalcHAlign::Left), ctx),
            KtAction::AlignCenter => self.apply_action(CalcAction::SetAlign(CalcHAlign::Center), ctx),
            KtAction::AlignRight => self.apply_action(CalcAction::SetAlign(CalcHAlign::Right), ctx),
            KtAction::WrapText => self.apply_action(CalcAction::ToggleWrap, ctx),
            KtAction::MergeCenter => self.apply_action(CalcAction::MergeCenter, ctx),
            KtAction::Unmerge => self.apply_action(CalcAction::Unmerge, ctx),
            KtAction::BorderAll | KtAction::BorderOutside => self.modify_sel_style(|s| s.border = true),
            KtAction::BorderNone => self.modify_sel_style(|s| s.border = false),
            KtAction::FormatGeneral => self.apply_action(CalcAction::SetFormat(CellFormat::General), ctx),
            KtAction::CommaStyle => self.apply_action(CalcAction::SetFormat(CellFormat::Number), ctx),
            KtAction::PercentStyle => self.apply_action(CalcAction::SetFormat(CellFormat::Percent), ctx),
            KtAction::CurrencyInr => self.apply_action(CalcAction::SetFormat(CellFormat::InrCurrency), ctx),
            KtAction::CurrencyUsd => self.apply_action(CalcAction::SetFormat(CellFormat::UsdCurrency), ctx),
            KtAction::ScientificStyle => self.apply_action(CalcAction::SetFormat(CellFormat::Scientific), ctx),
            KtAction::FormatTable => self.apply_action(CalcAction::OpenFormatTable, ctx),
            KtAction::CondRules => self.apply_action(CalcAction::OpenCondRules, ctx),
            KtAction::AutoFitColWidth => {
                let end_c = c1.min(c0 + 64);
                for c in c0..=end_c {
                    self.autofit_col(c);
                }
                if c0 == end_c {
                    Some(format!("AutoFit column {}", col_label(c0)))
                } else {
                    Some(format!("AutoFit columns {}–{}", col_label(c0), col_label(end_c)))
                }
            }
            KtAction::AutoFitRowHeight => {
                let end_r = r1.min(r0 + 128);
                for r in r0..=end_r {
                    self.autofit_row(r);
                }
                if r0 == end_r {
                    Some(format!("AutoFit row {}", r0 + 1))
                } else {
                    Some(format!("AutoFit rows {}–{}", r0 + 1, end_r + 1))
                }
            }
            KtAction::ResetColWidth => {
                for c in c0..=c1.min(c0 + 64) {
                    self.workbook.active_mut().col_widths.remove(&c);
                }
                Some("Reset column width to default".into())
            }
            KtAction::InsertRow => self.apply_action(CalcAction::InsertRow, ctx),
            KtAction::InsertCol => self.apply_action(CalcAction::InsertCol, ctx),
            KtAction::InsertSheet => self.apply_action(CalcAction::NewSheet, ctx),
            KtAction::DeleteRow => self.apply_action(CalcAction::DeleteRow, ctx),
            KtAction::DeleteCol => self.apply_action(CalcAction::DeleteCol, ctx),
            KtAction::DeleteSheet => Some(self.close_active_sheet()),
            KtAction::AutoSum => Some(self.auto_sum()),
            KtAction::FillDown => self.apply_action(CalcAction::FillDown, ctx),
            KtAction::FillRight => self.apply_action(CalcAction::FillRight, ctx),
            KtAction::FillLeft => self.fill_left(),
            KtAction::FillUp => self.fill_up(),
            KtAction::ClearContents => self.apply_action(CalcAction::ClearCell, ctx),
            KtAction::ClearFormats => self.clear_formats(),
            KtAction::ClearAll => self.clear_all(),
            KtAction::SortAsc => self.apply_action(CalcAction::SortAsc, ctx),
            KtAction::SortDesc => self.apply_action(CalcAction::SortDesc, ctx),
            KtAction::MultiSort => self.apply_action(CalcAction::OpenMultiSort, ctx),
            KtAction::ToggleFilter => self.apply_action(CalcAction::ToggleAutoFilter, ctx),
            KtAction::ClearFilter => self.apply_action(CalcAction::ClearAllFilters, ctx),
            KtAction::OpenFind | KtAction::OpenFindReplace => {
                self.show_find_replace = true;
                self.focus_find = true;
                None
            }
            KtAction::OpenGoTo => {
                self.open_go_to();
                None
            }
            KtAction::OpenPivot => self.apply_action(CalcAction::OpenPivotPane, ctx),
            KtAction::OpenNewChart => self.apply_action(CalcAction::OpenNewChart, ctx),
            KtAction::QuickChart => Some(self.quick_insert_column_chart()),
            KtAction::ToggleOrientation => {
                let ps = &mut self.workbook.active_mut().page_setup;
                ps.orientation = if ps.orientation == PageOrientation::Portrait {
                    PageOrientation::Landscape
                } else {
                    PageOrientation::Portrait
                };
                Some(format!("Page orientation: {:?}", ps.orientation))
            }
            KtAction::SetPaperA4 => self.apply_action(CalcAction::SetPageSetup("A4 (India)"), ctx),
            KtAction::SetMarginsNarrow => self.apply_action(CalcAction::SetPageSetup("Narrow margins"), ctx),
            KtAction::OpenPageSetup => self.apply_action(CalcAction::OpenPageSetup, ctx),
            KtAction::OpenPrintPreview => self.apply_action(CalcAction::OpenPrintPreview, ctx),
            KtAction::ToggleShowFormulas => {
                self.show_formulas = !self.show_formulas;
                Some(format!("Show Formulas: {}", if self.show_formulas { "On" } else { "Off" }))
            }
            KtAction::ToggleTraceFormulas => {
                self.trace_formulas = !self.trace_formulas;
                Some(format!("Highlight Formulas: {}", if self.trace_formulas { "On" } else { "Off" }))
            }
            KtAction::RecalcNow => Some(self.recalc_via_lo_async(ctx)),
            KtAction::InsertFunction => {
                self.formula_draft = "=".into();
                self.focus_formula = true;
                self.move_caret_end = true;
                None
            }
            KtAction::RemoveDuplicates => self.apply_action(CalcAction::OpenRemoveDupes, ctx),
            KtAction::TextToColumns => self.apply_action(CalcAction::OpenTextToColumns, ctx),
            KtAction::FlashFill => self.apply_action(CalcAction::FlashFill, ctx),
            KtAction::OpenConsolidate => self.apply_action(CalcAction::OpenConsolidate, ctx),
            KtAction::OpenScenarioManager => self.apply_action(CalcAction::OpenScenarioManager, ctx),
            KtAction::OpenDataTable => self.apply_action(CalcAction::OpenDataTable, ctx),
            KtAction::OpenForecastSheet => self.apply_action(CalcAction::OpenForecastSheet, ctx),
            KtAction::OpenSubtotal => self.apply_action(CalcAction::OpenSubtotal, ctx),
            KtAction::OpenValidation => self.apply_action(CalcAction::OpenValidation, ctx),
            KtAction::OpenGoalSeek => self.apply_action(CalcAction::OpenGoalSeek, ctx),
            KtAction::GetDataCsv => self.apply_action(CalcAction::GetDataCsv, ctx),
            KtAction::GetDataJson => self.apply_action(CalcAction::GetDataJson, ctx),
            KtAction::GroupRows => self.apply_action(CalcAction::GroupRows, ctx),
            KtAction::UngroupRows => self.apply_action(CalcAction::UngroupRows, ctx),
            KtAction::OpenReviewNote => {
                self.active_tab = CalcTab::Review;
                Some("Review tab — edit active cell note".into())
            }
            KtAction::ToggleProtect => {
                self.protected = !self.protected;
                Some(if self.protected { "Sheet protected".into() } else { "Sheet unlocked".into() })
            }
            KtAction::ToggleGridlines => {
                self.show_gridlines = !self.show_gridlines;
                Some(format!("Gridlines: {}", if self.show_gridlines { "Shown" } else { "Hidden" }))
            }
            KtAction::ToggleFormulaBar => {
                self.show_formula_bar = !self.show_formula_bar;
                Some(format!("Formula Bar: {}", if self.show_formula_bar { "Shown" } else { "Hidden" }))
            }
            KtAction::ToggleHeadings => {
                self.show_headings = !self.show_headings;
                Some(format!("Headings: {}", if self.show_headings { "Shown" } else { "Hidden" }))
            }
            KtAction::ToggleFreezeTopRow => {
                self.freeze_top_row = !self.freeze_top_row;
                self.frozen_rows_custom = 0;
                self.workbook.active_mut().frozen_rows = usize::from(self.freeze_top_row);
                self.bump_rev();
                Some(if self.freeze_top_row { "Froze top row".into() } else { "Unfroze top row".into() })
            }
            KtAction::ToggleFreezeFirstCol => {
                self.freeze_first_col = !self.freeze_first_col;
                self.frozen_cols_custom = 0;
                self.workbook.active_mut().frozen_cols = usize::from(self.freeze_first_col);
                self.bump_rev();
                Some(if self.freeze_first_col { "Froze first column".into() } else { "Unfroze first column".into() })
            }
            KtAction::UnfreezePanes => {
                self.freeze_top_row = false;
                self.freeze_first_col = false;
                self.frozen_rows_custom = 0;
                self.frozen_cols_custom = 0;
                let sheet = self.workbook.active_mut();
                sheet.frozen_rows = 0;
                sheet.frozen_cols = 0;
                self.bump_rev();
                Some("Unfroze panes".into())
            }
            KtAction::TogglePageBreakPreview => {
                self.page_break_preview = !self.page_break_preview;
                Some(format!("Page Break Preview: {}", if self.page_break_preview { "On" } else { "Off" }))
            }
            KtAction::ToggleRtl => {
                self.rtl = !self.rtl;
                Some(format!("Sheet RTL: {}", if self.rtl { "On" } else { "Off" }))
            }
            KtAction::Zoom100 => self.apply_action(CalcAction::SetZoom(100), ctx),
            KtAction::ZoomIn => {
                self.zoom_pct = (self.zoom_pct + 10).min(200);
                Some(format!("Zoom: {}%", self.zoom_pct))
            }
            KtAction::ZoomOut => {
                self.zoom_pct = self.zoom_pct.saturating_sub(10).max(60);
                Some(format!("Zoom: {}%", self.zoom_pct))
            }
            KtAction::OpenVbaIde => self.apply_action(CalcAction::OpenVbaIde, ctx),
            KtAction::OpenMacros => self.apply_action(CalcAction::OpenMacrosDialog, ctx),
            KtAction::ToggleRecordMacro => self.apply_action(CalcAction::ToggleRecordMacro, ctx),
        }
    }

    /// Authentic Microsoft Excel `Ctrl+Arrow` / `Ctrl+Shift+Arrow` edge jump starting from `start`.
    fn jump_edge(&self, start: (usize, usize), dr: isize, dc: isize) -> (usize, usize) {
        let (mut r, mut c) = start;
        let sheet = self.workbook.active();
        let has = |rr: usize, cc: usize| !sheet.get_raw(rr, cc).trim().is_empty();
        let step = |rr: usize, cc: usize| -> Option<(usize, usize)> {
            let nr = rr as isize + dr;
            let nc = cc as isize + dc;
            if nr < 0 || nr >= GRID_ROWS as isize || nc < 0 || nc >= GRID_COLS as isize {
                None
            } else {
                Some((nr as usize, nc as usize))
            }
        };

        let Some((nr, nc)) = step(r, c) else {
            return (r, c);
        };
        if has(r, c) && has(nr, nc) {
            // Inside a contiguous filled block -> stop at the LAST filled cell of this block.
            r = nr;
            c = nc;
            while let Some((tr, tc)) = step(r, c) {
                if has(tr, tc) {
                    r = tr;
                    c = tc;
                } else {
                    break;
                }
            }
        } else {
            // Empty cell OR sitting on the edge before empty cells -> jump across empties
            // until the FIRST filled cell of the next block, or the sheet boundary.
            r = nr;
            c = nc;
            while !has(r, c) {
                if let Some((tr, tc)) = step(r, c) {
                    r = tr;
                    c = tc;
                } else {
                    break;
                }
            }
        }
        (r, c)
    }

    fn open_dialog(&mut self, ctx: &egui::Context) -> Option<String> {
        if self.io_rx.is_some() {
            return Some("File operation already in progress…".into());
        }
        let path = rfd::FileDialog::new()
            .add_filter("Spreadsheets", &["xlsx", "xlsm", "ods", "xls", "csv"])
            .pick_file()?;
        let (tx, rx) = mpsc::channel();
        self.io_rx = Some(rx);
        let repaint = ctx.clone();
        let path_bg = path.clone();
        thread::spawn(move || {
            let res = import_workbook(&path_bg);
            let _ = tx.send(CalcIoResult::Opened { path: path_bg, res });
            repaint.request_repaint();
        });
        Some(format!("Opening {}…", path.display()))
    }

    fn save_as_dialog(&mut self, default_ext: &str, ctx: &egui::Context) -> Option<String> {
        if self.io_rx.is_some() {
            return Some("File operation already in progress…".into());
        }
        let path = rfd::FileDialog::new()
            .set_file_name(format!("bharat-workbook.{default_ext}"))
            .add_filter("Spreadsheet", &[default_ext])
            .save_file()?;
        let wb_clone = self.workbook.clone();
        let start_rev = self.edit_rev;
        let (tx, rx) = mpsc::channel();
        self.io_rx = Some(rx);
        let repaint = ctx.clone();
        let path_bg = path.clone();
        thread::spawn(move || {
            let res = export_workbook(&wb_clone, &path_bg);
            let _ = tx.send(CalcIoResult::Exported { start_rev, res });
            repaint.request_repaint();
        });
        Some(format!("Saving {}…", path.display()))
    }

    fn poll_io(&mut self) -> Option<String> {
        let rx = self.io_rx.as_ref()?;
        match rx.try_recv() {
            Ok(CalcIoResult::Opened { path, res }) => {
                self.io_rx = None;
                match res {
                    Ok(wb) => {
                        self.push_undo();
                        let n = wb.sheets.len();
                        self.workbook = wb;
                        self.sync_freeze_from_active();
                        self.last_file = Some(path.clone());
                        self.dirty = false;
                        self.edit_rev = self.edit_rev.wrapping_add(1);
                        self.vba_ui.macros_trusted = false;
                        self.vba_ui.selected_sub.clear();
                        self.vba_ui.active_module = 0;
                        self.move_to(0, 0, false);
                        self.scroll_x = 0.0;
                        self.scroll_y = 0.0;
                        Some(format!("Opened {n} sheet(s): {}", path.display()))
                    }
                    Err(e) => Some(format!("Open failed: {e}")),
                }
            }
            Ok(CalcIoResult::Exported { start_rev, res }) => {
                self.io_rx = None;
                match res {
                    Ok(out) => {
                        let is_editable = out
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| {
                                e.eq_ignore_ascii_case("xlsx")
                                    || e.eq_ignore_ascii_case("xlsm")
                                    || e.eq_ignore_ascii_case("ods")
                            });
                        if is_editable {
                            self.last_file = Some(out.clone());
                            if self.edit_rev == start_rev {
                                self.dirty = false;
                            }
                        }
                        let n = self.workbook.sheets.len();
                        Some(if is_editable {
                            format!("Saved {n} sheet(s): {}", out.display())
                        } else {
                            format!("Exported {n} sheet(s): {}", out.display())
                        })
                    }
                    Err(e) => Some(format!("Save failed: {e}")),
                }
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.io_rx = None;
                Some("File I/O worker ended unexpectedly".into())
            }
        }
    }

    fn recalc_via_lo_async(&mut self, ctx: &egui::Context) -> String {
        if self.recalc_rx.is_some() {
            return "Recalculation already running…".into();
        }
        if !self.lo_status.available {
            return "LibreOffice not installed — native Rust formulas stay active.".into();
        }
        let wb_clone = self.workbook.clone();
        self.recalc_start_rev = self.edit_rev;
        let (tx, rx) = mpsc::channel();
        self.recalc_rx = Some(rx);
        let repaint = ctx.clone();
        thread::spawn(move || {
            let res = recalculate_workbook_via_lo(&wb_clone);
            let _ = tx.send(res);
            repaint.request_repaint();
        });
        "Recalculating all sheets via LibreOffice Calc…".into()
    }

    fn poll_recalc(&mut self) -> Option<String> {
        let rx = self.recalc_rx.as_ref()?;
        match rx.try_recv() {
            Ok(Ok(wb)) => {
                self.recalc_rx = None;
                if self.edit_rev != self.recalc_start_rev {
                    return Some(
                        "Discarded stale LibreOffice recalc — workbook was edited while running (press F9 again)."
                            .into(),
                    );
                }
                self.push_undo();
                self.workbook = wb;
                self.sync_draft();
                Some("Recalculated all sheets via LibreOffice Calc (F9)".into())
            }
            Ok(Err(e)) => {
                self.recalc_rx = None;
                Some(format!("LibreOffice recalc failed: {e}"))
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.recalc_rx = None;
                Some("LibreOffice recalc thread ended unexpectedly".into())
            }
        }
    }

    fn apply_action(&mut self, act: CalcAction, ctx: &egui::Context) -> Option<String> {
        let (r0, c0, r1, c1) = self.sel_rect();
        let (r, c) = self.sel;
        match act {
            CalcAction::OpenFile => self.open_dialog(ctx),
            CalcAction::SaveXlsx => self.save_as_dialog("xlsx", ctx),
            CalcAction::SaveOds => self.save_as_dialog("ods", ctx),
            CalcAction::ExportPdf => self.save_as_dialog("pdf", ctx),
            CalcAction::CopyCsv => {
                ctx.copy_text(self.workbook.active().to_csv());
                Some("Copied sheet as CSV".into())
            }
            CalcAction::CopyMarkdown => {
                ctx.copy_text(self.export_markdown_table());
                Some("Copied sheet as AI Markdown table".into())
            }
            CalcAction::RecalcLo => Some(self.recalc_via_lo_async(ctx)),
            CalcAction::Undo => self.undo_public(),
            CalcAction::Redo => self.redo_public(),
            CalcAction::Cut => {
                let m = self.copy_selection(ctx);
                if !self.protected {
                    self.push_undo();
                    let sheet = self.workbook.active_mut();
                    for rr in r0..=r1 {
                        for cc in c0..=c1 {
                            sheet.cells.remove(&(rr, cc));
                        }
                    }
                    self.sync_draft();
                }
                Some(m.replace("Copied", "Cut"))
            }
            CalcAction::Copy => Some(self.copy_selection(ctx)),
            CalcAction::Paste => self.paste_selection(false),
            CalcAction::PasteValues => self.paste_selection(true),
            CalcAction::OpenPasteSpecial => {
                self.paste_special.open = true;
                None
            }
            CalcAction::OpenFormatCells => {
                let sheet = self.workbook.active();
                self.format_cells.format = sheet.formats.get(&(r, c)).copied().unwrap_or(CellFormat::General);
                self.format_cells.style = sheet.get_style(r, c);
                self.format_cells.open = true;
                None
            }
            CalcAction::OpenFormatCellsTab(tab) => {
                self.format_cells.tab = tab;
                let sheet = self.workbook.active();
                self.format_cells.format = sheet.formats.get(&(r, c)).copied().unwrap_or(CellFormat::General);
                self.format_cells.style = sheet.get_style(r, c);
                self.format_cells.open = true;
                None
            }
            CalcAction::OpenFormatTable => {
                let next_idx = self.workbook.active().tables.len() + 1;
                self.format_table.name = format!("Table{next_idx}");
                self.format_table.open = true;
                None
            }
            CalcAction::OpenCondRules => {
                self.cond_rules.open = true;
                None
            }
            CalcAction::OpenPivotPane => {
                let s = self.workbook.active();
                self.pivot_pane.source_r1 = s.cells.keys().map(|(rr, _)| *rr).max().unwrap_or(3).max(1);
                self.pivot_pane.source_c1 = s.cells.keys().map(|(_, cc)| *cc).max().unwrap_or(5);
                self.pivot_pane.open = !self.pivot_pane.open;
                None
            }
            CalcAction::OpenNewChart => {
                self.new_chart_dlg.tab = ChartStudioTab::AllCharts;
                self.new_chart_dlg.open = true;
                None
            }
            CalcAction::OpenRecommendedCharts => {
                self.new_chart_dlg.tab = ChartStudioTab::Recommended;
                self.new_chart_dlg.open = true;
                None
            }
            CalcAction::InsertChartType(kind) => Some(self.quick_insert_chart(kind)),
            CalcAction::InsertSparkline(kind) => {
                let (sr0, sc0, sr1, sc1) = self.sel_rect();
                self.sparkline_dlg.kind = kind;
                self.sparkline_dlg.data_range = format!(
                    "{}{}:{}{}",
                    col_label(sc0),
                    sr0 + 1,
                    col_label(sc1),
                    sr1 + 1
                );
                let dest_c = (sc1 + 1).min(GRID_COLS - 1);
                self.sparkline_dlg.location_cell = format!("{}{}", col_label(dest_c), sr0 + 1);
                self.sparkline_dlg.open = true;
                None
            }
            CalcAction::ClearSparklines => {
                if self.protected {
                    return Some("Sheet is protected".into());
                }
                let before = self.workbook.active().sparklines.len();
                let in_sel = self
                    .workbook
                    .active()
                    .sparklines
                    .iter()
                    .filter(|sp| sp.dest.0 >= r0 && sp.dest.0 <= r1 && sp.dest.1 >= c0 && sp.dest.1 <= c1)
                    .count();
                if in_sel == 0 {
                    return Some("No sparklines in selection".into());
                }
                self.push_undo();
                self.workbook
                    .active_mut()
                    .sparklines
                    .retain(|sp| !(sp.dest.0 >= r0 && sp.dest.0 <= r1 && sp.dest.1 >= c0 && sp.dest.1 <= c1));
                let n = before - self.workbook.active().sparklines.len();
                Some(format!("Cleared {n} sparkline(s) in selection"))
            }
            CalcAction::InsertSlicer => {
                let s = self.workbook.active();
                let rng = s.auto_filter.unwrap_or_else(|| {
                    let mr = s.cells.keys().map(|(rr, _)| *rr).max().unwrap_or(1);
                    let mc = s.cells.keys().map(|(_, cc)| *cc).max().unwrap_or(1);
                    ((0, 0), (mr, mc))
                });
                let clamped_c = c.clamp(rng.0.1, rng.1.1);
                let hdr = s.get_raw(rng.0.0, clamped_c);
                self.slicer_dlg.col_offset = clamped_c - rng.0.1;
                self.slicer_dlg.title = if hdr.is_empty() {
                    col_label(clamped_c)
                } else {
                    hdr.to_string()
                };
                self.slicer_dlg.title_edited = false;
                self.slicer_dlg.open = true;
                None
            }
            CalcAction::GetDataCsv => self.import_delimited_file(ctx),
            CalcAction::GetDataJson => self.import_json_file(ctx),
            CalcAction::RefreshAll => {
                self.cached_filter_rows = None;
                self.cached_status_stats = None;
                self.cached_cond_rule = None;
                self.eval_cache.borrow_mut().clear();
                self.edit_rev = self.edit_rev.wrapping_add(1);
                Some(self.recalc_via_lo_async(ctx))
            }
            CalcAction::ReapplyFilter => {
                self.cached_filter_rows = None;
                self.bump_rev();
                Some("Reapplied active filters".into())
            }
            CalcAction::OpenTextToColumns => {
                self.ttc_dlg.open = true;
                None
            }
            CalcAction::FlashFill => Some(self.run_flash_fill()),
            CalcAction::OpenRemoveDupes => {
                let ncols = (c1 - c0 + 1).max(1);
                self.remove_dupes_dlg.sync_columns(ncols);
                self.remove_dupes_dlg.open = true;
                None
            }
            CalcAction::OpenConsolidate => {
                let sname = self.workbook.active().name.clone();
                if self.consolidate_dlg.sources.is_empty() {
                    self.consolidate_dlg.sources.push(format!(
                        "{sname}!{}{}:{}{}",
                        col_label(c0),
                        r0 + 1,
                        col_label(c1),
                        r1 + 1
                    ));
                }
                self.consolidate_dlg.open = true;
                None
            }
            CalcAction::OpenScenarioManager => {
                if self.scenario_dlg.changing_cells.is_empty() {
                    self.scenario_dlg.changing_cells = format!("{}{}", col_label(c), r + 1);
                }
                self.scenario_dlg.open = true;
                None
            }
            CalcAction::OpenDataTable => {
                self.data_table_dlg.open = true;
                None
            }
            CalcAction::OpenForecastSheet => {
                self.forecast_dlg.open = true;
                None
            }
            CalcAction::OpenSubtotal => {
                let (_, sc0, _, sc1) = if r0 == r1 && c0 == c1 {
                    let mr = self.workbook.active().cells.keys().map(|(rr, _)| *rr).max().unwrap_or(1);
                    let mc = self.workbook.active().cells.keys().map(|(_, cc)| *cc).max().unwrap_or(1);
                    (0, 0, mr, mc)
                } else {
                    (r0, c0, r1, c1)
                };
                self.subtotal_dlg.sync_columns((sc1 - sc0 + 1).max(1));
                self.subtotal_dlg.open = true;
                None
            }
            CalcAction::GroupRows => {
                if self.protected {
                    return Some("Sheet is protected".into());
                }
                self.push_undo();
                self.workbook.active_mut().group_rows(r0, r1);
                Some(format!("Grouped row(s) {}–{}", r0 + 1, r1 + 1))
            }
            CalcAction::UngroupRows => {
                if self.protected {
                    return Some("Sheet is protected".into());
                }
                self.push_undo();
                self.workbook.active_mut().ungroup_rows(r0, r1);
                Some(format!("Ungrouped row(s) {}–{}", r0 + 1, r1 + 1))
            }
            CalcAction::GroupCols => {
                if self.protected {
                    return Some("Sheet is protected".into());
                }
                self.push_undo();
                self.workbook.active_mut().group_cols(c0, c1);
                Some(format!("Grouped column(s) {}–{}", col_label(c0), col_label(c1)))
            }
            CalcAction::UngroupCols => {
                if self.protected {
                    return Some("Sheet is protected".into());
                }
                self.push_undo();
                self.workbook.active_mut().ungroup_cols(c0, c1);
                Some(format!("Ungrouped column(s) {}–{}", col_label(c0), col_label(c1)))
            }
            CalcAction::ShowAllDetail => {
                self.push_undo();
                self.workbook.active_mut().show_all_detail();
                Some("Expanded all outline groups".into())
            }
            CalcAction::HideAllDetail => {
                self.push_undo();
                self.workbook.active_mut().hide_all_detail();
                Some("Collapsed all outline groups".into())
            }
            CalcAction::ToggleAutoFilter => {
                self.push_undo();
                let s = self.workbook.active_mut();
                if s.auto_filter.is_some() {
                    s.auto_filter = None;
                    s.col_filters.clear();
                    Some("Removed AutoFilter".into())
                } else {
                    let max_r = s.cells.keys().map(|(rr, _)| *rr).max().unwrap_or(1);
                    let max_c = s.cells.keys().map(|(_, cc)| *cc).max().unwrap_or(1);
                    let rng = if r0 == r1 && c0 == c1 { ((0, 0), (max_r, max_c)) } else { ((r0, c0), (r1, c1)) };
                    s.auto_filter = Some(rng);
                    Some("AutoFilter enabled — click header ▼ to filter".into())
                }
            }
            CalcAction::ClearAllFilters => {
                self.filter_text.clear();
                self.workbook.active_mut().col_filters.clear();
                self.col_filter_popup.open = false;
                self.cached_filter_rows = None;
                self.bump_rev();
                Some("Cleared all filters".into())
            }
            CalcAction::OpenMultiSort => {
                self.multi_sort.open = true;
                None
            }
            CalcAction::OpenValidation => {
                self.validation_dlg.open = true;
                None
            }
            CalcAction::OpenGoalSeek => {
                self.goal_seek_dlg.target_ref = format!("{}{}", col_label(c), r + 1);
                self.goal_seek_dlg.feedback.clear();
                self.goal_seek_dlg.open = true;
                None
            }
            CalcAction::FormatPainter => {
                if self.format_painter.is_some() {
                    self.format_painter = None;
                    Some("Format Painter cancelled".into())
                } else {
                    let st = self.workbook.active().get_style(r, c);
                    let fmt = self.workbook.active().formats.get(&(r, c)).copied().unwrap_or(CellFormat::General);
                    self.format_painter = Some((st, fmt));
                    Some("Format Painter active — click target cell".into())
                }
            }
            CalcAction::ClearCell => {
                if self.protected {
                    return Some("Sheet is protected".into());
                }
                self.push_undo();
                let sheet = self.workbook.active_mut();
                sheet.cells.retain(|&(rr, cc), _| !(rr >= r0 && rr <= r1 && cc >= c0 && cc <= c1));
                self.sync_draft();
                Some(format!("Cleared {}", self.sel_label()))
            }
            CalcAction::ToggleBold => {
                let next = !self.workbook.active().get_style(r, c).bold;
                self.vba_ui.record(format!("Selection.Font.Bold = {}", if next { "True" } else { "False" }));
                self.modify_sel_style(|s| s.bold = next)
            }
            CalcAction::ToggleItalic => {
                let next = !self.workbook.active().get_style(r, c).italic;
                self.vba_ui.record(format!("Selection.Font.Italic = {}", if next { "True" } else { "False" }));
                self.modify_sel_style(|s| s.italic = next)
            }
            CalcAction::ToggleUnderline => {
                let next = !self.workbook.active().get_style(r, c).underline;
                self.modify_sel_style(|s| s.underline = next)
            }
            CalcAction::ToggleStrike => {
                let next = !self.workbook.active().get_style(r, c).strike;
                self.modify_sel_style(|s| s.strike = next)
            }
            CalcAction::ToggleWrap => {
                let next = !self.workbook.active().get_style(r, c).wrap;
                self.modify_sel_style(|s| s.wrap = next)
            }
            CalcAction::ToggleBorder => {
                let next = !self.workbook.active().get_style(r, c).border;
                self.modify_sel_style(|s| s.border = next)
            }
            CalcAction::SetFillColor(rgb) => {
                if let Some(c3) = rgb {
                    self.vba_ui.record(format!("Selection.Interior.Color = RGB({}, {}, {})", c3[0], c3[1], c3[2]));
                }
                self.modify_sel_style(|s| s.fill_rgb = rgb)
            }
            CalcAction::SetTextColor(rgb) => self.modify_sel_style(|s| s.text_rgb = rgb),
            CalcAction::SetAlign(a) => self.modify_sel_style(|s| s.align = a),
            CalcAction::MergeCenter => {
                if self.protected {
                    return Some("Sheet is protected".into());
                }
                if let Some(((mr0, mc0), (mr1, mc1))) = self.workbook.active().merge_containing(r0, c0)
                    && ((mr0 == r0 && mc0 == c0 && mr1 == r1 && mc1 == c1) || (r0 == r1 && c0 == c1))
                {
                    self.push_undo();
                    self.workbook.active_mut().unmerge_cells(mr0, mc0, mr1, mc1);
                    self.sync_draft();
                    return Some(format!(
                        "Unmerged {}{}:{}{}",
                        col_label(mc0),
                        mr0 + 1,
                        col_label(mc1),
                        mr1 + 1
                    ));
                }
                if r0 == r1 && c0 == c1 {
                    return Some("Select multiple cells to merge".into());
                }
                self.push_undo();
                let sheet = self.workbook.active_mut();
                sheet.merge_cells(r0, c0, r1, c1);
                for rr in r0..=r1 {
                    for cc in c0..=c1 {
                        if (rr, cc) != (r0, c0) {
                            sheet.cells.remove(&(rr, cc));
                        }
                    }
                }
                let mut st = sheet.get_style(r0, c0);
                st.align = CalcHAlign::Center;
                sheet.set_style(r0, c0, st);
                self.sync_draft();
                Some(format!("Merged {}", self.sel_label()))
            }
            CalcAction::Unmerge => {
                if self.protected {
                    return Some("Sheet is protected".into());
                }
                self.push_undo();
                self.workbook.active_mut().unmerge_cells(r0, c0, r1, c1);
                Some("Unmerged cells".into())
            }
            CalcAction::SetFormat(fmt) => self.set_sel_format(fmt),
            CalcAction::ToggleCondFormat => {
                self.cond_format = !self.cond_format;
                Some(format!(
                    "Numeric Sign Coloring: {}",
                    if self.cond_format { "On" } else { "Off" }
                ))
            }
            CalcAction::InsertRow => Some(self.shift_axis(true, r0, 1)),
            CalcAction::DeleteRow => Some(self.shift_axis(true, r0, -1)),
            CalcAction::InsertCol => Some(self.shift_axis(false, c0, 1)),
            CalcAction::DeleteCol => Some(self.shift_axis(false, c0, -1)),
            CalcAction::AutoSum => Some(self.auto_sum()),
            CalcAction::FillDown => {
                if r0 == r1 && r0 > 0 {
                    let prev = self.workbook.active().get_raw(r0 - 1, c0).to_string();
                    let shifted = shift_formula_refs(&prev, 1, 0);
                    self.set_cell(r0, c0, shifted).or_else(|| Some("Filled down".into()))
                } else if r1 > r0 {
                    let old_end = self.sel_end;
                    self.sel_end = (r0, c1);
                    let m = self.fill_range_to(r1, c1);
                    self.sel_end = old_end;
                    m
                } else {
                    None
                }
            }
            CalcAction::FillRight => {
                if c0 == c1 && c0 > 0 {
                    let left = self.workbook.active().get_raw(r0, c0 - 1).to_string();
                    let shifted = shift_formula_refs(&left, 0, 1);
                    self.set_cell(r0, c0, shifted).or_else(|| Some("Filled right".into()))
                } else if c1 > c0 {
                    let old_end = self.sel_end;
                    self.sel_end = (r1, c0);
                    let m = self.fill_range_to(r1, c1);
                    self.sel_end = old_end;
                    m
                } else {
                    None
                }
            }
            CalcAction::SortAsc => Some(self.sort_by_active_col(true)),
            CalcAction::SortDesc => Some(self.sort_by_active_col(false)),
            CalcAction::RemoveDuplicates => Some(self.remove_duplicates()),
            CalcAction::TextToColumns => Some(self.text_to_columns()),
            CalcAction::InsertSubtotalRow => Some(self.insert_subtotal_row()),
            CalcAction::ToggleFindReplace => {
                self.show_find_replace = !self.show_find_replace;
                None
            }
            CalcAction::OpenFunctionWizard => {
                self.function_wizard.open = true;
                self.function_wizard.focus_search = true;
                None
            }
            CalcAction::InsertFunction(name) => {
                self.formula_draft = format!("={name}(");
                self.focus_formula = true;
                Some(format!("Editing formula ={name}(…)"))
            }
            CalcAction::InsertGstTemplate => {
                self.push_undo();
                let s = Workbook::sample_gst_ledger().sheets.into_iter().next()?;
                self.workbook.sheets.push(s);
                self.workbook.active_sheet = self.workbook.sheets.len() - 1;
                self.move_to(1, 3, false);
                Some("Added GST Ledger sheet".into())
            }
            CalcAction::InsertSalaryTemplate => Some(self.load_salary_template()),
            CalcAction::InsertPivotSummary => Some(self.generate_pivot_summary()),
            CalcAction::InsertDate => {
                let (d, m, y, _, _) = current_ist_datetime();
                let today = bharat_indic::format_indian_date(d as u8, m as u8, y as u16);
                self.set_cell(r, c, today.clone()).or_else(|| Some(format!("Inserted {today}")))
            }
            CalcAction::SetChart(kind) => {
                self.chart_kind = kind;
                Some(format!("Chart: {kind:?}"))
            }
            CalcAction::NewSheet => {
                self.push_undo();
                let n = self.workbook.sheets.len() + 1;
                self.workbook.sheets.push(Sheet::new(format!("Sheet{n}")));
                self.workbook.active_sheet = n - 1;
                self.move_to(0, 0, false);
                Some(format!("Created Sheet{n}"))
            }
            CalcAction::DuplicateSheet => {
                self.push_undo();
                let mut copy = self.workbook.active().clone();
                copy.name = format!("{} (Copy)", copy.name);
                self.workbook.sheets.push(copy);
                self.workbook.active_sheet = self.workbook.sheets.len() - 1;
                self.sync_draft();
                Some("Duplicated worksheet".into())
            }
            CalcAction::ToggleGridlines
            | CalcAction::ToggleHeadings
            | CalcAction::ToggleFormulaBar
            | CalcAction::ToggleShowFormulas
            | CalcAction::ToggleTraceFormulas
            | CalcAction::ToggleRtl
            | CalcAction::TogglePageBreakPreview => None,
            CalcAction::ToggleFreezeTopRow => {
                self.frozen_rows_custom = 0;
                self.workbook.active_mut().frozen_rows = usize::from(self.freeze_top_row);
                self.bump_rev();
                Some(if self.freeze_top_row { "Froze top row".into() } else { "Unfroze top row".into() })
            }
            CalcAction::ToggleFreezeFirstCol => {
                self.frozen_cols_custom = 0;
                self.workbook.active_mut().frozen_cols = usize::from(self.freeze_first_col);
                self.bump_rev();
                Some(if self.freeze_first_col { "Froze first column".into() } else { "Unfroze first column".into() })
            }
            CalcAction::TracePrecedents => {
                self.trace_precedents = !self.trace_precedents;
                Some(if self.trace_precedents { "Showing Trace Precedents arrows".into() } else { "Hid Trace Precedents arrows".into() })
            }
            CalcAction::TraceDependents => {
                self.trace_dependents = !self.trace_dependents;
                Some(if self.trace_dependents { "Showing Trace Dependents arrows".into() } else { "Hid Trace Dependents arrows".into() })
            }
            CalcAction::RemoveArrows => {
                self.trace_precedents = false;
                self.trace_dependents = false;
                Some("Removed formula auditing arrows".into())
            }
            CalcAction::FreezePanesAtActive => {
                self.frozen_rows_custom = self.sel.0;
                self.frozen_cols_custom = self.sel.1;
                self.freeze_top_row = self.sel.0 == 1;
                self.freeze_first_col = self.sel.1 == 1;
                self.workbook.active_mut().frozen_rows = self.sel.0;
                self.workbook.active_mut().frozen_cols = self.sel.1;
                self.bump_rev();
                Some(format!("Froze panes at {}{}", bharat_calc::col_label(self.sel.1), self.sel.0 + 1))
            }
            CalcAction::UnfreezePanes => {
                self.frozen_rows_custom = 0;
                self.frozen_cols_custom = 0;
                self.freeze_top_row = false;
                self.freeze_first_col = false;
                self.workbook.active_mut().frozen_rows = 0;
                self.workbook.active_mut().frozen_cols = 0;
                self.bump_rev();
                Some("Unfroze all panes".into())
            }
            CalcAction::HideRows => {
                let (r0, _, r1, _) = self.sel_rect();
                self.push_undo();
                self.workbook.active_mut().hide_rows(r0, r1);
                Some(format!("Hid row(s) {}–{}", r0 + 1, r1 + 1))
            }
            CalcAction::UnhideRows => {
                let (r0, _, r1, _) = self.sel_rect();
                self.push_undo();
                self.workbook.active_mut().unhide_rows(r0.saturating_sub(1), r1 + 1);
                Some("Unhid row(s)".into())
            }
            CalcAction::HideCols => {
                let (_, c0, _, c1) = self.sel_rect();
                self.push_undo();
                self.workbook.active_mut().hide_cols(c0, c1);
                Some(format!("Hid column(s) {}–{}", bharat_calc::col_label(c0), bharat_calc::col_label(c1)))
            }
            CalcAction::UnhideCols => {
                let (_, c0, _, c1) = self.sel_rect();
                self.push_undo();
                self.workbook.active_mut().unhide_cols(c0.saturating_sub(1), c1 + 1);
                Some("Unhid column(s)".into())
            }
            CalcAction::ToggleProtectSheet => Some(if self.protected { "Sheet protected".into() } else { "Sheet unlocked".into() }),
            CalcAction::SetZoom(z) => {
                self.zoom_pct = z;
                Some(format!("Zoom: {z}%"))
            }
            CalcAction::SetPageSetup(lbl) => {
                let ps = &mut self.workbook.active_mut().page_setup;
                match lbl {
                    "Portrait" => ps.orientation = PageOrientation::Portrait,
                    "Landscape" => ps.orientation = PageOrientation::Landscape,
                    "A4 (India)" => ps.paper = PaperSize::A4,
                    "Narrow margins" => {
                        ps.margin_top = 0.35;
                        ps.margin_bottom = 0.35;
                        ps.margin_left = 0.25;
                        ps.margin_right = 0.25;
                    }
                    _ => {}
                }
                Some(format!("Page Setup updated: {lbl} (saved to .xlsx/PDF)"))
            }
            CalcAction::OpenPageSetup => {
                self.print_ui.page_setup_open = true;
                None
            }
            CalcAction::OpenPrintPreview => {
                self.print_ui.preview_open = true;
                None
            }
            CalcAction::ShowStats => {
                let sheets = self.workbook.sheets.len();
                let cells = self.workbook.active().cells.len();
                let formulas = self.workbook.active().cells.values().filter(|v| v.starts_with('=')).count();
                Some(format!("Workbook: {sheets} sheet(s) • {cells} non-empty cell(s) • {formulas} formula(s)"))
            }
            CalcAction::ScriptAutoFormatInr => {
                let si = self.workbook.active_sheet;
                let keys: Vec<(usize, usize)> = self.workbook.sheets[si].cells.keys().copied().collect();
                let mut n = 0usize;
                for (rr, cc) in keys {
                    if eval_workbook_cell(&self.workbook, si, rr, cc).is_ok() {
                        self.workbook.sheets[si].set_format(rr, cc, CellFormat::InrCurrency);
                        n += 1;
                    }
                }
                if n > 0 {
                    self.bump_rev();
                }
                Some(format!("Script: formatted {n} numeric cell(s) as ₹ INR"))
            }
            CalcAction::ScriptTrimWhitespace => {
                self.push_undo();
                let mut n = 0usize;
                for v in self.workbook.active_mut().cells.values_mut() {
                    let t = v.trim().to_string();
                    if t != *v {
                        *v = t;
                        n += 1;
                    }
                }
                self.sync_draft();
                Some(format!("Script: trimmed whitespace in {n} cell(s)"))
            }
            CalcAction::ScriptHighlightErrors => {
                let si = self.workbook.active_sheet;
                let keys: Vec<(usize, usize)> = self.workbook.sheets[si].cells.keys().copied().collect();
                let mut n = 0usize;
                for (rr, cc) in keys {
                    let d = self.workbook.display_value(si, rr, cc);
                    if d.starts_with('#') {
                        let mut st = self.workbook.sheets[si].get_style(rr, cc);
                        st.fill_rgb = Some([0x7F, 0x1D, 0x1D]);
                        st.text_rgb = Some([0xFF, 0xFF, 0xFF]);
                        self.workbook.sheets[si].set_style(rr, cc, st);
                        n += 1;
                    }
                }
                if n > 0 {
                    self.bump_rev();
                }
                Some(format!("Script: highlighted {n} formula error(s)"))
            }
            CalcAction::ScriptGstCheck => {
                let si = self.workbook.active_sheet;
                let sheet = &self.workbook.sheets[si];
                let formulas = sheet.cells.values().filter(|v| v.starts_with('=')).count();
                let mut err_count = 0usize;
                let mut nums = 0usize;
                for &(rr, cc) in sheet.cells.keys() {
                    if let Ok(v) = eval_workbook_cell(&self.workbook, si, rr, cc) {
                        if v.is_finite() {
                            nums += 1;
                        }
                    } else if sheet.get_raw(rr, cc).starts_with('=') {
                        err_count += 1;
                    }
                }
                if err_count > 0 {
                    Some(format!(
                        "Basic scan: {err_count} formula error(s) found across {formulas} formula(s) / {nums} numeric cell(s) — full GST rule audit not yet implemented"
                    ))
                } else {
                    Some(format!(
                        "Basic scan: 0 formula errors ({formulas} formula(s), {nums} numeric cell(s)) — full GST rule audit not yet implemented"
                    ))
                }
            }
            CalcAction::OpenVbaIde => {
                self.vba_ui.ide_open = true;
                None
            }
            CalcAction::OpenMacrosDialog => {
                self.vba_ui.macros_open = true;
                None
            }
            CalcAction::ToggleRecordMacro => {
                if self.vba_ui.recording {
                    self.push_undo();
                    let msg = self.vba_ui.finish_recording(&mut self.workbook);
                    self.bump_rev();
                    Some(msg)
                } else {
                    self.vba_ui.recording = true;
                    self.vba_ui.recorded_lines.clear();
                    Some("Recording actions into VBA macro… (click Record again to stop)".into())
                }
            }
        }
    }

    /// Format an Excel reference or range (`B2` or `B2:B4`) from normalized `(anchor, end)`.
    fn format_point_ref(a: (usize, usize), b: (usize, usize)) -> String {
        let (r0, c0) = (a.0.min(b.0), a.1.min(b.1));
        let (r1, c1) = (a.0.max(b.0), a.1.max(b.1));
        if r0 == r1 && c0 == c1 {
            format!("{}{}", col_label(c0), r0 + 1)
        } else {
            format!("{}{}:{}{}", col_label(c0), r0 + 1, col_label(c1), r1 + 1)
        }
    }

    /// Auto-close unmatched `(` in formulas on Enter (e.g. `=SUM(B2:B4` -> `=SUM(B2:B4)`).
    fn finalize_formula(raw: String) -> String {
        let trimmed = raw.trim().to_string();
        if !trimmed.starts_with('=') {
            return trimmed;
        }
        let open = trimmed.chars().filter(|&c| c == '(').count();
        let close = trimmed.chars().filter(|&c| c == ')').count();
        if open > close {
            let mut out = trimmed;
            for _ in 0..(open - close) {
                out.push(')');
            }
            out
        } else {
            trimmed
        }
    }

    /// Handle Excel Formula Point Mode arrow step (`dr`, `dc`, `ctrl`, `shift`).
    /// Returns `true` if the draft was updated and the key should be consumed.
    fn point_mode_step(&mut self, dr: isize, dc: isize, ctrl: bool, shift: bool) -> bool {
        let draft = if self.editing_inline { &self.inline_draft } else { &self.formula_draft };
        let can_start = formula_accepts_ref(draft);
        if !self.point_active && !can_start {
            return false;
        }
        if !self.point_active {
            // Start Point Mode right after `=SUM(` or `=A1+`.
            self.point_prefix_len = draft.len();
            let base = self.sel;
            let next = if ctrl {
                self.jump_edge(base, dr, dc)
            } else {
                (
                    (base.0 as isize + dr).clamp(0, (GRID_ROWS - 1) as isize) as usize,
                    (base.1 as isize + dc).clamp(0, (GRID_COLS - 1) as isize) as usize,
                )
            };
            self.point_anchor = next;
            self.point_end = next;
            self.point_active = true;
        } else {
            // Move the active reference end (Shift extends range; no Shift moves single-cell ref!).
            let start = if shift { self.point_end } else { self.point_anchor };
            let next = if ctrl {
                self.jump_edge(start, dr, dc)
            } else {
                (
                    (start.0 as isize + dr).clamp(0, (GRID_ROWS - 1) as isize) as usize,
                    (start.1 as isize + dc).clamp(0, (GRID_COLS - 1) as isize) as usize,
                )
            };
            if shift {
                self.point_end = next;
            } else {
                self.point_anchor = next;
                self.point_end = next;
            }
        }
        let ref_str = Self::format_point_ref(self.point_anchor, self.point_end);
        let target = if self.editing_inline { &mut self.inline_draft } else { &mut self.formula_draft };
        let safe_len = self.point_prefix_len.min(target.len());
        target.truncate(safe_len);
        target.push_str(&ref_str);
        // Mirror live formula bar <-> inline cell draft.
        let mirrored = target.clone();
        if self.editing_inline {
            self.formula_draft = mirrored;
            self.focus_inline = true;
        } else {
            self.inline_draft = mirrored;
            self.focus_formula = true;
        }
        self.move_caret_end = true;
        true
    }

    fn reset_blank_workbook(&mut self) -> String {
        self.push_undo();
        self.workbook = Workbook::blank("Book1");
        self.last_file = None;
        self.sel = (0, 0);
        self.sel_end = (0, 0);
        self.scroll_x = 0.0;
        self.scroll_y = 0.0;
        self.editing_inline = false;
        self.point_active = false;
        self.point_dragging = false;
        self.renaming_sheet = None;
        self.focus_rename = false;
        self.pending_delete_sheet = None;
        self.col_filter_popup.open = false;
        self.sheet_views.clear();
        self.cached_filter_rows = None;
        self.sync_draft();
        "Created new blank workbook (Book1)".into()
    }

    fn close_active_sheet(&mut self) -> String {
        if self.workbook.sheets.len() <= 1 {
            return "Cannot close the only remaining sheet".into();
        }
        self.push_undo();
        let idx = self.workbook.active_sheet.min(self.workbook.sheets.len() - 1);
        let removed = self.workbook.sheets.remove(idx).name;
        self.workbook.active_sheet = self
            .workbook
            .active_sheet
            .min(self.workbook.sheets.len().saturating_sub(1));
        if self.renaming_sheet == Some(idx) {
            self.renaming_sheet = None;
            self.focus_rename = false;
        }
        self.col_filter_popup.open = false;
        self.editing_inline = false;
        self.point_active = false;
        self.point_dragging = false;
        self.sheet_views.clear();
        self.cached_filter_rows = None;
        self.sync_draft();
        format!("Closed sheet \"{removed}\"")
    }

    fn open_go_to(&mut self) {
        self.go_to_draft = self.sel_label();
        self.go_to_err.clear();
        self.go_to_focus = true;
        self.go_to_open = true;
    }

    fn apply_go_to(&mut self) -> Result<String, String> {
        let raw = self.go_to_draft.trim();
        if raw.is_empty() {
            return Err("Enter a cell or range reference (e.g. XFD1048576 or B2:D10)".into());
        }
        let parsed = if let Some((a, b)) = raw.split_once(':') {
            let p0 = parse_cell_ref(a).ok_or_else(|| format!("Invalid start reference: {a}"))?;
            let p1 = parse_cell_ref(b).ok_or_else(|| format!("Invalid end reference: {b}"))?;
            (p0, p1)
        } else {
            let p = parse_cell_ref(raw).ok_or_else(|| format!("Invalid cell reference: {raw}"))?;
            (p, p)
        };
        let clamp = |(r, c): (usize, usize)| (r.min(GRID_ROWS - 1), c.min(GRID_COLS - 1));
        self.sel = clamp(parsed.0);
        self.sel_end = clamp(parsed.1);
        self.pending_scroll_sel = true;
        self.sync_draft();
        Ok(format!("Jumped to {}", self.sel_label()))
    }

    fn fill_selection_value(&mut self, val: String) -> Option<String> {
        if self.protected {
            return Some("Sheet is protected".into());
        }
        let (r0, c0, r1, c1) = self.sel_rect();
        let area = (r1 - r0 + 1).saturating_mul(c1 - c0 + 1);
        if area > 10_000 {
            return Some("Selection too large for Ctrl+Enter fill (max 10,000 cells)".into());
        }
        self.push_undo();
        let base_r = self.sel.0;
        let base_c = self.sel.1;
        let sheet = self.workbook.active_mut();
        for rr in r0..=r1 {
            for cc in c0..=c1 {
                let shifted = if val.starts_with('=') {
                    shift_formula_refs(&val, rr as isize - base_r as isize, cc as isize - base_c as isize)
                } else {
                    val.clone()
                };
                sheet.set_raw(rr, cc, shifted);
            }
        }
        self.sync_draft();
        Some(format!("Filled {} cell(s) with Ctrl+Enter", area))
    }

    fn quick_insert_column_chart(&mut self) -> String {
        self.quick_insert_chart(CalcChartType::Column)
    }

    fn quick_insert_chart(&mut self, kind: CalcChartType) -> String {
        let (r0, c0, r1, c1) = self.sel_rect();
        let range = if r0 == r1 && c0 == c1 {
            let max_r = self.workbook.active().cells.keys().map(|(r, _)| *r).max().unwrap_or(3).min(40);
            let max_c = self.workbook.active().cells.keys().map(|(_, c)| *c).max().unwrap_or(1).min(8);
            ((0, 0), (max_r.max(1), max_c.max(1)))
        } else {
            ((r0, c0), (r1, c1))
        };
        self.push_undo();
        let n = self.workbook.active().charts.len() + 1;
        let title = format!("{} Chart {n}", kind.short_label());
        self.workbook.active_mut().charts.push(CalcChartDef {
            title: title.clone(),
            range,
            kind,
            show_legend: true,
            show_gridlines: true,
            legend_pos: ChartLegendPos::Bottom,
            x_pos: 140.0 + ((n - 1) % 6) as f32 * 28.0,
            y_pos: 160.0 + ((n - 1) % 6) as f32 * 24.0,
            width: 430.0,
            height: 280.0,
            ..Default::default()
        });
        format!("Inserted {title}")
    }

    fn run_flash_fill(&mut self) -> String {
        if self.protected {
            return "Sheet is protected".into();
        }
        let (r0, c0, r1, _) = self.sel_rect();
        let (start_r, end_r) = if r0 == r1 {
            let max_r = self.workbook.active().cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
            (0, max_r)
        } else {
            (r0, r1)
        };
        self.push_undo();
        let filled = flash_fill_column(self.workbook.active_mut(), c0, start_r, end_r);
        self.sync_draft();
        if filled > 0 {
            format!("Flash Fill filled {filled} cell(s) in column {}", col_label(c0))
        } else {
            "Flash Fill: provide 1–2 example values beside data column first".into()
        }
    }

    fn import_delimited_file(&mut self, _ctx: &egui::Context) -> Option<String> {
        let path = rfd::FileDialog::new()
            .add_filter("CSV / TSV", &["csv", "tsv", "txt"])
            .pick_file()?;
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => return Some(format!("Failed to read file: {e}")),
        };
        let delim = if path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("tsv"))
        {
            '\t'
        } else {
            ','
        };
        let rows = parse_delimited_into_sheet(&text, delim);
        if rows.is_empty() {
            return Some("Imported file contained no rows".into());
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported");
        let name = self.unique_sheet_name(stem);
        self.push_undo();
        let mut sheet = Sheet::new(&name);
        for (r, row) in rows.iter().enumerate() {
            for (c, val) in row.iter().enumerate() {
                if !val.is_empty() {
                    sheet.set_raw(r, c, val.clone());
                }
            }
        }
        let max_c = rows.iter().map(|r| r.len()).max().unwrap_or(1).saturating_sub(1);
        sheet.auto_filter = Some(((0, 0), (rows.len().saturating_sub(1), max_c)));
        self.workbook.sheets.push(sheet);
        let idx = self.workbook.sheets.len() - 1;
        self.switch_sheet(idx);
        Some(format!("Imported {} row(s) into \"{name}\"", rows.len()))
    }

    fn import_json_file(&mut self, _ctx: &egui::Context) -> Option<String> {
        let path = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()?;
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => return Some(format!("Failed to read JSON: {e}")),
        };
        let rows = match parse_json_table_into_sheet(&text) {
            Ok(r) => r,
            Err(e) => return Some(format!("JSON import error: {e}")),
        };
        if rows.is_empty() {
            return Some("JSON file contained no records".into());
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("JsonData");
        let name = self.unique_sheet_name(stem);
        self.push_undo();
        let mut sheet = Sheet::new(&name);
        for (r, row) in rows.iter().enumerate() {
            for (c, val) in row.iter().enumerate() {
                if !val.is_empty() {
                    sheet.set_raw(r, c, val.clone());
                }
            }
        }
        let max_c = rows.iter().map(|r| r.len()).max().unwrap_or(1).saturating_sub(1);
        sheet.auto_filter = Some(((0, 0), (rows.len().saturating_sub(1), max_c)));
        self.workbook.sheets.push(sheet);
        let idx = self.workbook.sheets.len() - 1;
        self.switch_sheet(idx);
        Some(format!("Imported {} JSON row(s) into \"{name}\"", rows.len()))
    }

    fn unique_sheet_name(&self, base: &str) -> String {
        let clean: String = base.chars().take(24).collect();
        if !self.workbook.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(&clean)) {
            return clean;
        }
        for i in 2..=99 {
            let cand = format!("{clean}_{i}");
            if !self.workbook.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(&cand)) {
                return cand;
            }
        }
        format!("{clean}_{}", self.workbook.sheets.len() + 1)
    }

    fn handle_shortcuts(&mut self, ui: &Ui, ctx: &egui::Context, text_input_focused: bool) -> Option<String> {
        if self.has_modal_open() {
            return None;
        }
        if text_input_focused {
            if self.renaming_sheet.is_none() && ui.input(|i| i.key_pressed(Key::F4)) {
                if self.editing_inline {
                    self.inline_draft = cycle_abs_ref(&self.inline_draft);
                } else {
                    self.formula_draft = cycle_abs_ref(&self.formula_draft);
                }
            }
            return None;
        }
        let mut msg = None;
        let events = ui.input(|i| i.events.clone());
        for ev in events {
            match ev {
                egui::Event::Text(txt) if !txt.is_empty() && !txt.chars().any(char::is_control) && !ui.input(|i| i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt) => {
                    if !self.protected {
                        self.editing_inline = true;
                        self.inline_draft = txt;
                        self.focus_inline = true;
                    } else {
                        msg = Some("Sheet is protected".into());
                    }
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    let ctrl = modifiers.ctrl || modifiers.command;
                    let shift = modifiers.shift;
                    let alt = modifiers.alt;
                    let (cur_r, cur_c) = if shift { self.sel_end } else { self.sel };
                    match key {
                        // --- Navigation & Scrolling ---
                        Key::ArrowDown if ctrl => {
                            let (nr, nc) = self.jump_edge((cur_r, cur_c), 1, 0);
                            self.move_to(nr, nc, shift);
                        }
                        Key::ArrowUp if ctrl => {
                            let (nr, nc) = self.jump_edge((cur_r, cur_c), -1, 0);
                            self.move_to(nr, nc, shift);
                        }
                        Key::ArrowRight if ctrl => {
                            let (nr, nc) = self.jump_edge((cur_r, cur_c), 0, 1);
                            self.move_to(nr, nc, shift);
                        }
                        Key::ArrowLeft if ctrl => {
                            let (nr, nc) = self.jump_edge((cur_r, cur_c), 0, -1);
                            self.move_to(nr, nc, shift);
                        }
                        Key::ArrowDown => self.move_to(cur_r + 1, cur_c, shift),
                        Key::ArrowUp => self.move_to(cur_r.saturating_sub(1), cur_c, shift),
                        Key::ArrowRight => self.move_to(cur_r, cur_c + 1, shift),
                        Key::ArrowLeft => self.move_to(cur_r, cur_c.saturating_sub(1), shift),
                        Key::Tab if ctrl && shift => {
                            let prev = self.workbook.active_sheet.saturating_sub(1);
                            self.switch_sheet(prev);
                        }
                        Key::Tab if ctrl => {
                            let next = (self.workbook.active_sheet + 1).min(self.workbook.sheets.len().saturating_sub(1));
                            self.switch_sheet(next);
                        }
                        Key::Tab if shift => self.move_to(self.sel.0, self.sel.1.saturating_sub(1), false),
                        Key::Tab => self.move_to(self.sel.0, self.sel.1 + 1, false),
                        Key::Enter if shift => self.move_to(self.sel.0.saturating_sub(1), self.sel.1, false),
                        Key::Enter => self.move_to(self.sel.0 + 1, self.sel.1, false),
                        Key::Home if ctrl => self.move_to(0, 0, shift),
                        Key::Home => self.move_to(cur_r, 0, shift),
                        Key::End if ctrl => {
                            let max_r = self.workbook.active().cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
                            let max_c = self.workbook.active().cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
                            self.move_to(max_r, max_c, shift);
                        }
                        Key::PageDown if alt => self.move_to(cur_r, (cur_c + 10).min(GRID_COLS - 1), false),
                        Key::PageUp if alt => self.move_to(cur_r, cur_c.saturating_sub(10), false),
                        Key::PageDown if ctrl => {
                            let next = (self.workbook.active_sheet + 1).min(self.workbook.sheets.len().saturating_sub(1));
                            self.switch_sheet(next);
                        }
                        Key::PageUp if ctrl => {
                            let prev = self.workbook.active_sheet.saturating_sub(1);
                            self.switch_sheet(prev);
                        }
                        Key::PageDown => self.move_to(cur_r + 15, cur_c, shift),
                        Key::PageUp => self.move_to(cur_r.saturating_sub(15), cur_c, shift),
                        Key::Backspace if ctrl => {
                            self.pending_scroll_sel = true;
                        }

                        // --- Selection ---
                        Key::Space if ctrl => {
                            self.sel = (0, self.sel.1);
                            self.sel_end = (GRID_ROWS - 1, self.sel.1);
                            self.suppress_scroll_sel = true;
                        }
                        Key::Space if shift => {
                            self.sel = (self.sel.0, 0);
                            self.sel_end = (self.sel.0, GRID_COLS - 1);
                            self.suppress_scroll_sel = true;
                        }
                        Key::A if ctrl => {
                            self.select_all_smart();
                        }

                        // --- Function Keys & Dialogs ---
                        Key::F1 if alt && shift => msg = self.apply_action(CalcAction::NewSheet, ctx),
                        Key::F1 if alt => msg = Some(self.quick_insert_column_chart()),
                        Key::F1 if ctrl => {
                            self.ribbon_collapsed = !self.ribbon_collapsed;
                        }
                        Key::F1 => self.shortcuts_open = true,
                        Key::Slash if ctrl => self.shortcuts_open = true,
                        Key::F2 if shift => {
                            self.active_tab = CalcTab::Review;
                            msg = Some("Review tab — edit active cell note".into());
                        }
                        Key::F2 => {
                            if !self.protected {
                                self.editing_inline = true;
                                self.inline_draft = self.workbook.active().get_raw(self.sel.0, self.sel.1).to_string();
                                self.focus_inline = true;
                            }
                        }
                        Key::F3 if shift => {
                            msg = self.apply_action(CalcAction::OpenFunctionWizard, ctx);
                        }
                        Key::F4 if ctrl => msg = Some(self.close_active_sheet()),
                        Key::F5 if shift => {
                            self.show_find_replace = true;
                            self.focus_find = true;
                        }
                        Key::F5 => self.open_go_to(),
                        Key::G if ctrl => self.open_go_to(),
                        Key::F8 if alt => self.vba_ui.macros_open = !self.vba_ui.macros_open,
                        Key::F9 if shift => msg = Some(self.recalc_via_lo_async(ctx)),
                        Key::F9 => msg = Some(self.recalc_via_lo_async(ctx)),
                        Key::F11 if alt => self.vba_ui.ide_open = !self.vba_ui.ide_open,
                        Key::F11 if shift => msg = self.apply_action(CalcAction::NewSheet, ctx),
                        Key::F11 => msg = self.apply_action(CalcAction::OpenNewChart, ctx),
                        Key::F12 => msg = self.save_as_dialog("xlsx", ctx),

                        // --- File & Workbook ---
                        Key::N if ctrl => msg = Some(self.reset_blank_workbook()),
                        Key::W if ctrl => msg = Some(self.close_active_sheet()),
                        Key::O if ctrl => msg = self.open_dialog(ctx),
                        Key::S if ctrl && shift => msg = self.save_as_dialog("xlsx", ctx),
                        Key::S if ctrl => msg = self.save_quick_xlsx(),
                        Key::P if ctrl && shift => {
                            self.format_cells.tab = FormatCellsTab::Font;
                            msg = self.apply_action(CalcAction::OpenFormatCells, ctx);
                        }
                        Key::P if ctrl => msg = self.save_as_dialog("pdf", ctx),

                        // --- Find / Replace / Editing / View Toggles ---
                        Key::F if ctrl && shift => {
                            self.format_cells.tab = FormatCellsTab::Font;
                            msg = self.apply_action(CalcAction::OpenFormatCells, ctx);
                        }
                        Key::F if ctrl => {
                            self.show_find_replace = true;
                            self.focus_find = true;
                        }
                        Key::H if ctrl => {
                            self.show_find_replace = !self.show_find_replace;
                            if self.show_find_replace {
                                self.focus_find = true;
                            }
                        }
                        Key::Escape if self.format_painter.is_some() => {
                            self.format_painter = None;
                            msg = Some("Format Painter cancelled".into());
                        }
                        Key::Delete | Key::Backspace => msg = self.apply_action(CalcAction::ClearCell, ctx),
                        Key::Equals if ctrl && alt => {
                            self.zoom_pct = (self.zoom_pct + 10).min(200);
                            msg = Some(format!("Zoom: {}%", self.zoom_pct));
                        }
                        Key::Equals if alt => msg = Some(self.auto_sum()),
                        Key::Equals if ctrl => msg = self.apply_action(CalcAction::InsertRow, ctx),
                        Key::Plus if ctrl => msg = self.apply_action(CalcAction::InsertRow, ctx),
                        Key::Minus if ctrl && alt => {
                            self.zoom_pct = self.zoom_pct.saturating_sub(10).max(60);
                            msg = Some(format!("Zoom: {}%", self.zoom_pct));
                        }
                        Key::Minus if ctrl && shift => {
                            msg = self.modify_sel_style(|s| s.border = false);
                        }
                        Key::Minus if ctrl => msg = self.apply_action(CalcAction::DeleteRow, ctx),
                        Key::Semicolon if ctrl && shift => {
                            let (_, _, _, hh, mm) = current_ist_datetime();
                            let ts = format!("{hh:02}:{mm:02}");
                            msg = self.set_cell(self.sel.0, self.sel.1, ts.clone()).or_else(|| Some(format!("Inserted {ts}")));
                        }
                        Key::Semicolon if ctrl => msg = self.apply_action(CalcAction::InsertDate, ctx),
                        Key::Quote if ctrl && shift => {
                            if self.sel.0 > 0 {
                                let si = self.workbook.active_sheet;
                                let v = self.workbook.display_value(si, self.sel.0 - 1, self.sel.1);
                                msg = self.set_cell(self.sel.0, self.sel.1, v).or_else(|| Some("Copied value from above".into()));
                            }
                        }
                        Key::Quote if ctrl => {
                            if self.sel.0 > 0 {
                                let raw = self.workbook.active().get_raw(self.sel.0 - 1, self.sel.1).to_string();
                                msg = self.set_cell(self.sel.0, self.sel.1, raw).or_else(|| Some("Copied formula from above".into()));
                            }
                        }
                        Key::D if ctrl => msg = self.apply_action(CalcAction::FillDown, ctx),
                        Key::E if ctrl => msg = Some(self.run_flash_fill()),
                        Key::R if ctrl => msg = self.apply_action(CalcAction::FillRight, ctx),
                        Key::L if ctrl && shift => msg = self.apply_action(CalcAction::ToggleAutoFilter, ctx),
                        Key::U if ctrl && shift => {
                            self.show_formula_bar = !self.show_formula_bar;
                            msg = Some(format!("Formula Bar: {}", if self.show_formula_bar { "Shown" } else { "Hidden" }));
                        }
                        Key::Backtick if ctrl && shift => msg = self.apply_action(CalcAction::SetFormat(CellFormat::General), ctx),
                        Key::Backtick if ctrl => {
                            self.show_formulas = !self.show_formulas;
                            msg = Some(format!("Show Formulas: {}", if self.show_formulas { "On" } else { "Off" }));
                        }

                        // --- Formatting & Number Formats (GridCraft + Excel Windows parity) ---
                        Key::B if ctrl => msg = self.apply_action(CalcAction::ToggleBold, ctx),
                        Key::I if ctrl => msg = self.apply_action(CalcAction::ToggleItalic, ctx),
                        Key::U if ctrl => msg = self.apply_action(CalcAction::ToggleUnderline, ctx),
                        Key::Num2 if ctrl && !shift => msg = self.apply_action(CalcAction::ToggleBold, ctx),
                        Key::Num3 if ctrl && !shift => msg = self.apply_action(CalcAction::ToggleItalic, ctx),
                        Key::Num4 if ctrl && !shift => msg = self.apply_action(CalcAction::ToggleUnderline, ctx),
                        Key::Num5 if ctrl && shift => msg = self.apply_action(CalcAction::SetFormat(CellFormat::Percent), ctx),
                        Key::Num5 if ctrl => msg = self.apply_action(CalcAction::ToggleStrike, ctx),
                        Key::Num9 if ctrl && shift => msg = self.apply_action(CalcAction::UnhideRows, ctx),
                        Key::Num9 if ctrl => msg = self.apply_action(CalcAction::HideRows, ctx),
                        Key::Num0 if ctrl && shift => msg = self.apply_action(CalcAction::UnhideCols, ctx),
                        Key::Num0 if ctrl => msg = self.apply_action(CalcAction::HideCols, ctx),
                        Key::Num1 if ctrl && shift => msg = self.apply_action(CalcAction::SetFormat(CellFormat::Number), ctx),
                        Key::Num1 if ctrl => msg = self.apply_action(CalcAction::OpenFormatCells, ctx),
                        Key::Num4 if ctrl && shift => msg = self.apply_action(CalcAction::SetFormat(CellFormat::InrCurrency), ctx),
                        Key::Num6 if ctrl && shift => msg = self.apply_action(CalcAction::SetFormat(CellFormat::Scientific), ctx),
                        Key::Num7 if ctrl && shift => {
                            msg = self.modify_sel_style(|s| s.border = true);
                        }
                        Key::Num8 if ctrl && shift => self.select_current_region(),
                        Key::Period if ctrl && !shift => self.next_corner(),
                        Key::T if ctrl && shift => msg = Some(self.auto_sum()),
                        Key::T if ctrl => msg = self.apply_action(CalcAction::OpenFormatTable, ctx),
                        // --- Clipboard & Undo/Redo ---
                        Key::C if ctrl && alt => msg = self.apply_action(CalcAction::FormatPainter, ctx),
                        Key::C if ctrl => msg = self.apply_action(CalcAction::Copy, ctx),
                        Key::X if ctrl => msg = self.apply_action(CalcAction::Cut, ctx),
                        Key::V if ctrl && alt => self.paste_special.open = true,
                        Key::V if ctrl && shift => msg = self.apply_action(CalcAction::PasteValues, ctx),
                        Key::V if ctrl => msg = self.apply_action(CalcAction::Paste, ctx),
                        Key::Z if ctrl && shift => msg = self.apply_action(CalcAction::Redo, ctx),
                        Key::Z if ctrl => msg = self.apply_action(CalcAction::Undo, ctx),
                        Key::Y if ctrl => msg = self.apply_action(CalcAction::Redo, ctx),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        msg
    }
}

/// Pure-Rust current IST (`UTC+05:30`) date/time `(day, month, year, hour, minute)` with zero extra deps.
fn current_ist_datetime() -> (u32, u32, i32, u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 19_800; // +05:30 IST
    let days = secs.div_euclid(86_400);
    let day_secs = secs.rem_euclid(86_400);
    let hh = (day_secs / 3600) as u32;
    let mm = ((day_secs % 3600) / 60) as u32;
    // Howard Hinnant `civil_from_days` algorithm (exact Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (y + if m <= 2 { 1 } else { 0 }) as i32;
    (d, m, y, hh, mm)
}

fn show_go_to_dialog(ctx: &egui::Context, state: &mut CalcState) -> Option<String> {
    let mut open = state.go_to_open;
    let mut close_now = false;
    let mut out_msg = None;
    let mut do_jump = false;
    egui::Window::new("Go To  (Ctrl+G / F5)")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(310.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label(egui::RichText::new("Reference (e.g. XFD1048576, Z5000, or B2:D20):").size(11.5));
            ui.add_space(4.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut state.go_to_draft)
                    .desired_width(280.0)
                    .hint_text("A1"),
            );
            if state.go_to_focus {
                resp.request_focus();
                state.go_to_focus = false;
            }
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                do_jump = true;
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                close_now = true;
            }
            if !state.go_to_err.is_empty() {
                ui.add_space(3.0);
                ui.label(egui::RichText::new(&state.go_to_err).size(11.0).color(Color32::from_rgb(0xDC, 0x26, 0x26)));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() {
                    do_jump = true;
                }
                if ui.button("Cancel").clicked() {
                    close_now = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("XFD1048576").clicked() {
                        state.go_to_draft = "XFD1048576".into();
                        do_jump = true;
                    }
                    if ui.small_button("A1").clicked() {
                        state.go_to_draft = "A1".into();
                        do_jump = true;
                    }
                });
            });
        });
    if do_jump {
        match state.apply_go_to() {
            Ok(m) => {
                out_msg = Some(m);
                close_now = true;
            }
            Err(e) => state.go_to_err = e,
        }
    }
    state.go_to_open = open && !close_now;
    out_msg
}

fn show_shortcuts_dialog(ctx: &egui::Context, pal: &Palette, open_flag: &mut bool) {
    let mut open = *open_flag;
    let mut close_now = false;
    let sections: &[(&str, &[(&str, &str)])] = &[
        ("Alt KeyTips (GridCraft Sequences)", &[
            ("Alt  or  F10", "Show / hide Ribbon KeyTip badges"),
            ("Alt+H, O, I  /  O, A", "AutoFit Column Width / Row Height"),
            ("Alt+H, K  /  P  /  A, N", "Comma Style / Percent / ₹ INR"),
            ("Alt+H, B, A  /  O  /  N", "All / Outside / No Border"),
            ("Alt+H, M, C  /  W", "Merge & Center / Wrap Text"),
            ("Alt+H, A, L / C / R", "Align Left / Center / Right"),
            ("Alt+H, I, R / C / S", "Insert Row / Column / Sheet"),
            ("Alt+H, D, R / C / S", "Delete Row / Column / Sheet"),
            ("Alt+H, E, A / C / F", "Clear All / Contents / Formats"),
            ("Alt+A, T  /  A, S, A / D", "Filter / Sort A→Z / Sort Z→A"),
            ("Alt+W, V, G / F / H", "Gridlines / Formula Bar / Headings"),
            ("Alt+W, F, R / C / F", "Freeze Top Row / First Col / Unfreeze"),
            ("Alt+O, C, W  (legacy)", "AutoFit Column Width"),
        ]),
        ("Navigation & Go To", &[
            ("Arrow / Shift+Arrow", "Move / extend selection 1 cell"),
            ("Ctrl+Arrow / Ctrl+Shift+Arrow", "Jump / extend to edge of data region"),
            ("Home / Ctrl+Home / Ctrl+End", "Row start / A1 / last used cell"),
            ("PageUp / PageDown", "Scroll up / down 15 rows (+Shift to extend)"),
            ("Ctrl+G  or  F5", "Go To cell or range (e.g. XFD1048576)"),
            ("Ctrl+Backspace", "Scroll active cell back into view"),
            ("Ctrl+Mouse Wheel", "Zoom worksheet (60% – 200%)"),
        ]),
        ("Selection", &[
            ("Ctrl+Space", "Select entire column"),
            ("Shift+Space", "Select entire row"),
            ("Ctrl+A", "Select used range"),
        ]),
        ("Editing & Formula Point Mode", &[
            ("F2", "Edit active cell inline"),
            ("Enter / Shift+Enter", "Commit & move down / up"),
            ("Ctrl+Enter", "Fill active entry into entire selection"),
            ("Alt+Enter", "Insert newline in cell draft"),
            ("Tab / Shift+Tab", "Commit & move right / left"),
            ("Esc", "Cancel edit or Format Painter"),
            ("Arrow (after =, +, (, ...)", "Formula Point Mode live range picking"),
            ("F4 (while editing)", "Cycle $A$1 → A$1 → $A1 → A1"),
            ("Delete / Backspace", "Clear selected cells"),
            ("Ctrl+D / Ctrl+R", "Fill Down / Fill Right"),
            ("Ctrl+;  /  Ctrl+Shift+:", "Insert today's date / current time (IST)"),
            ("Ctrl+'  /  Ctrl+Shift+\"", "Copy formula / value from cell above"),
            ("Alt+=", "AutoSum"),
            ("F9", "Recalculate via LibreOffice"),
            ("Ctrl+F / Ctrl+H", "Find / Find & Replace"),
            ("Shift+F2", "Open Review tab (Cell Note)"),
        ]),
        ("Formatting & Number Formats", &[
            ("Ctrl+1", "Format Cells dialog"),
            ("Ctrl+Shift+F / Ctrl+Shift+P", "Format Cells — Font tab"),
            ("Ctrl+B / I / U / 5", "Bold / Italic / Underline / Strikethrough"),
            ("Ctrl+T", "Format as Table dialog"),
            ("Ctrl+Shift+~ / !", "General / Number (0.00)"),
            ("Ctrl+Shift+$ / % / ^", "₹ INR / Percent / Scientific"),
            ("Ctrl+Shift+& / _", "Apply borders / Remove borders"),
            ("Ctrl+Alt+C", "Format Painter"),
        ]),
        ("Rows, View & Clipboard", &[
            ("Ctrl+C / X / V", "Copy / Cut / Paste"),
            ("Ctrl+Shift+V / Ctrl+Alt+V", "Paste Values / Paste Special"),
            ("Ctrl+Z / Ctrl+Y", "Undo / Redo"),
            ("Ctrl+= or Ctrl++  /  Ctrl+-", "Insert Row / Delete Row"),
            ("Ctrl+Shift+L", "Toggle AutoFilter"),
            ("Ctrl+`", "Toggle Show Formulas"),
            ("Ctrl+Shift+U", "Toggle Formula Bar"),
        ]),
        ("File, Sheets, Charts & VBA", &[
            ("Ctrl+N / Ctrl+O / Ctrl+S", "New Book1 / Open / Save .xlsx"),
            ("F12", "Save As .xlsx"),
            ("Ctrl+P", "Export / Print PDF"),
            ("Shift+F11  /  Ctrl+W or Ctrl+F4", "New Sheet / Close active Sheet"),
            ("Ctrl+PgDn / Ctrl+Tab", "Next worksheet"),
            ("Ctrl+PgUp / Ctrl+Shift+Tab", "Previous worksheet"),
            ("Alt+F1  /  F11", "Quick Column Chart / New Chart dialog"),
            ("Alt+F8  /  Alt+F11", "Macros dialog / Visual Basic Editor"),
            ("F1  or  Ctrl+/", "Open this Shortcuts Cheat Sheet"),
        ]),
    ];
    egui::Window::new("Excel Keyboard Shortcuts  (F1)")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size(Vec2::new(660.0, 480.0))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                close_now = true;
            }
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                ui.columns(2, |cols| {
                    for (idx, (heading, items)) in sections.iter().enumerate() {
                        let ui = &mut cols[idx % 2];
                        ui.label(egui::RichText::new(*heading).size(12.2).strong().color(EXCEL_GREEN));
                        ui.add_space(2.0);
                        for (keys, desc) in *items {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [148.0, 16.0],
                                    egui::Label::new(
                                        egui::RichText::new(*keys)
                                            .size(10.6)
                                            .strong()
                                            .color(if pal.is_dark { Color32::WHITE } else { SHEET_HDR_INK }),
                                    ),
                                );
                                ui.label(egui::RichText::new(*desc).size(10.6).color(pal.ink_muted));
                            });
                        }
                        ui.add_space(8.0);
                    }
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close (Esc)").clicked() {
                        close_now = true;
                    }
                });
            });
        });
    *open_flag = open && !close_now;
}

fn draw_embedded_chart(ui: &mut Ui, pal: &Palette, wb: &Workbook, si: usize, kind: CalcChartKind) {
    let mut series: Vec<(String, f64)> = Vec::new();
    for r in 1..20 {
        let lbl = wb.display_value(si, r, 0);
        if lbl.trim().is_empty() {
            continue;
        }
        if let Ok(val) = eval_workbook_cell(wb, si, r, 1) {
            series.push((lbl, val.max(0.0)));
        }
    }
    if series.is_empty() {
        return;
    }
    let cols = [
        Color32::from_rgb(0x25, 0x63, 0xEB),
        Color32::from_rgb(0x16, 0xA3, 0x4A),
        Color32::from_rgb(0xEA, 0x58, 0x0C),
        Color32::from_rgb(0x7C, 0x3A, 0xED),
        Color32::from_rgb(0x0D, 0x94, 0x88),
    ];
    egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(format!("Embedded {kind:?} Chart — Col A vs Col B")).size(11.5).strong().color(pal.ink));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().min(620.0), 124.0), Sense::hover());
            let p = ui.painter();
            let max_v = series.iter().map(|(_, v)| *v).fold(1.0f64, f64::max);
            let n = series.len().max(1);
            match kind {
                CalcChartKind::Column => {
                    let bw = (rect.width() / n as f32) * 0.58;
                    let step = rect.width() / n as f32;
                    for (i, (lbl, v)) in series.iter().enumerate() {
                        let h = ((*v / max_v) as f32) * (rect.height() - 26.0);
                        let x = rect.min.x + i as f32 * step + (step - bw) * 0.5;
                        let r = Rect::from_min_max(Pos2::new(x, rect.max.y - 18.0 - h), Pos2::new(x + bw, rect.max.y - 18.0));
                        p.rect_filled(r, CornerRadius::same(3), cols[i % cols.len()]);
                        p.text(Pos2::new(r.center().x, rect.max.y - 8.0), Align2::CENTER_CENTER, lbl, FontId::proportional(9.2), pal.ink_muted);
                    }
                }
                CalcChartKind::Bar => {
                    let bh = (rect.height() / n as f32) * 0.6;
                    let step = rect.height() / n as f32;
                    for (i, (lbl, v)) in series.iter().enumerate() {
                        let w = ((*v / max_v) as f32) * (rect.width() - 100.0);
                        let y = rect.min.y + i as f32 * step + (step - bh) * 0.5;
                        let r = Rect::from_min_size(Pos2::new(rect.min.x + 86.0, y), Vec2::new(w, bh));
                        p.rect_filled(r, CornerRadius::same(3), cols[i % cols.len()]);
                        p.text(Pos2::new(rect.min.x + 80.0, r.center().y), Align2::RIGHT_CENTER, lbl, FontId::proportional(9.2), pal.ink_muted);
                    }
                }
                CalcChartKind::Line => {
                    let step = rect.width() / (n.saturating_sub(1).max(1)) as f32;
                    let pts: Vec<Pos2> = series
                        .iter()
                        .enumerate()
                        .map(|(i, (_, v))| {
                            let h = ((*v / max_v) as f32) * (rect.height() - 26.0);
                            Pos2::new(rect.min.x + i as f32 * step, rect.max.y - 18.0 - h)
                        })
                        .collect();
                    for w in pts.windows(2) {
                        p.line_segment([w[0], w[1]], Stroke::new(2.2, EXCEL_GREEN));
                    }
                    for pt in pts {
                        p.circle_filled(pt, 4.0, pal.saffron);
                    }
                }
                CalcChartKind::Pie => {
                    let total: f64 = series.iter().map(|(_, v)| (*v).max(0.0)).sum::<f64>().max(1e-9);
                    let center = rect.center();
                    let radius = (rect.width().min(rect.height()) * 0.42).max(16.0);
                    let bg = if pal.is_dark { pal.card } else { Color32::WHITE };
                    let mut angle = -std::f32::consts::FRAC_PI_2;
                    for (i, (lbl, v)) in series.iter().enumerate() {
                        let frac = ((*v).max(0.0) / total) as f32;
                        let sweep = frac * std::f32::consts::TAU;
                        if sweep <= 1e-4 {
                            continue;
                        }
                        let color = cols[i % cols.len()];
                        let steps = ((sweep / 0.08).ceil() as usize).max(3);
                        let mut mesh = egui::Mesh::default();
                        mesh.colored_vertex(center, color);
                        for s in 0..=steps {
                            let a = angle + sweep * (s as f32 / steps as f32);
                            mesh.colored_vertex(center + Vec2::new(a.cos() * radius, a.sin() * radius), color);
                        }
                        for s in 1..=steps {
                            mesh.add_triangle(0, s as u32, (s + 1) as u32);
                        }
                        p.add(egui::Shape::mesh(mesh));
                        // Crisp divider stroke & label for large slices.
                        let edge = center + Vec2::new(angle.cos() * radius, angle.sin() * radius);
                        p.line_segment([center, edge], Stroke::new(1.2, bg));
                        if frac >= 0.08 {
                            let mid = angle + sweep * 0.5;
                            let lp = center + Vec2::new(mid.cos() * radius * 0.62, mid.sin() * radius * 0.62);
                            let short = if lbl.chars().count() > 8 { format!("{}…", lbl.chars().take(7).collect::<String>()) } else { lbl.clone() };
                            p.text(lp, Align2::CENTER_CENTER, short, FontId::proportional(9.0), Color32::WHITE);
                        }
                        angle += sweep;
                    }
                    p.circle_stroke(center, radius, Stroke::new(1.0, bg));
                }
                CalcChartKind::None => {}
            }
        });
}

/// Render the full **Bharat Calc** workspace.
fn cell_font_family(bold: bool, italic: bool) -> egui::FontFamily {
    match (bold, italic) {
        (true, true) => egui::FontFamily::Name("bo-bold-italic".into()),
        (true, false) => egui::FontFamily::Name("bo-bold".into()),
        (false, true) => egui::FontFamily::Name("bo-italic".into()),
        (false, false) => egui::FontFamily::Proportional,
    }
}

/// Extract same-sheet `A1` / `B2:B4` cell references from a formula draft for live colored highlighting.
fn extract_formula_refs(formula: &str) -> Vec<((usize, usize), (usize, usize))> {
    let Some(body) = formula.strip_prefix('=') else { return Vec::new() };
    let mut out = Vec::new();
    let mut tok = String::new();
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_ascii_alphanumeric() || ch == '$' || ch == ':' {
            tok.push(ch);
        } else if !tok.is_empty() {
            if let Some((a, b)) = tok.split_once(':') {
                if let (Some(p0), Some(p1)) = (bharat_calc::parse_cell_ref(a), bharat_calc::parse_cell_ref(b)) {
                    out.push(((p0.0.min(p1.0), p0.1.min(p1.1)), (p0.0.max(p1.0), p0.1.max(p1.1))));
                }
            } else if let Some(p0) = bharat_calc::parse_cell_ref(&tok) {
                out.push((p0, p0));
            }
            tok.clear();
        }
        i += 1;
    }
    if !tok.is_empty() {
        if let Some((a, b)) = tok.split_once(':') {
            if let (Some(p0), Some(p1)) = (bharat_calc::parse_cell_ref(a), bharat_calc::parse_cell_ref(b)) {
                out.push(((p0.0.min(p1.0), p0.1.min(p1.1)), (p0.0.max(p1.0), p0.1.max(p1.1))));
            }
        } else if let Some(p0) = bharat_calc::parse_cell_ref(&tok) {
            out.push((p0, p0));
        }
    }
    out
}

/// True when clicking a cell should insert its `A1` ref into an active formula draft.
fn formula_accepts_ref(draft: &str) -> bool {
    if !draft.starts_with('=') {
        return false;
    }
    draft.trim_end().ends_with(['(', ',', '+', '-', '*', '/', ':', '=', '<', '>', '&', '^'])
}

/// Extract trailing identifier prefix inside a formula draft for autocomplete (`=SU` -> `Some("SU")`).
fn formula_fn_prefix(draft: &str) -> Option<&str> {
    let body = draft.strip_prefix('=')?;
    let tail = body.rsplit(['(', ',', '+', '-', '*', '/', '=', '<', '>', ' ', '&', '^']).next()?;
    if tail.len() >= 1 && tail.chars().all(|c| c.is_ascii_alphabetic()) {
        Some(tail)
    } else {
        None
    }
}

/// Exact unscaled coordinate of unfrozen index `idx` relative to `frozen`, using sparse deltas.
/// Runs in `O(custom_entries)` time (typically < 10 iterations even at row 1,048,576!).
fn sparse_offset(idx: usize, frozen: usize, default_sz: f32, custom: &BTreeMap<usize, f32>) -> f64 {
    if idx <= frozen {
        return 0.0;
    }
    let mut pos = (idx - frozen) as f64 * default_sz as f64;
    for (_, &sz) in custom.range(frozen..idx) {
        pos += (sz - default_sz) as f64;
    }
    pos
}

/// Find the first unfrozen index whose trailing edge reaches `scroll`.
fn sparse_first_visible(scroll: f64, frozen: usize, default_sz: f32, max_idx: usize, custom: &BTreeMap<usize, f32>) -> usize {
    if scroll <= 0.0 || frozen >= max_idx {
        return frozen.min(max_idx.saturating_sub(1));
    }
    if custom.is_empty() {
        return (frozen + (scroll / default_sz as f64).floor() as usize).min(max_idx.saturating_sub(1));
    }
    // Walk only custom entries before estimating the remaining uniform jump.
    let mut acc = 0.0f64;
    let mut cur = frozen;
    for (&k, &sz) in custom.range(frozen..max_idx) {
        let gap_len = (k - cur) as f64;
        let gap_px = gap_len * default_sz as f64;
        if acc + gap_px > scroll {
            return (cur + ((scroll - acc) / default_sz as f64).floor() as usize).min(max_idx.saturating_sub(1));
        }
        acc += gap_px;
        let csz = sz as f64;
        if acc + csz > scroll {
            return k;
        }
        acc += csz;
        cur = k + 1;
    }
    (cur + ((scroll - acc) / default_sz as f64).floor() as usize).min(max_idx.saturating_sub(1))
}

pub fn show_calc_app(ui: &mut Ui, ctx: &egui::Context, pal: &Palette, state: &mut CalcState) -> Option<String> {
    let mut status = state.poll_recalc().or_else(|| state.poll_io());

    // Process sequential Excel Ribbon KeyTips (`Alt` / `F10`: `Alt+H, O, I`, `Alt+H, K`, …)
    // BEFORE the Ribbon, Formula Bar, or grid editors see those keystrokes!
    let fx_id_pre = egui::Id::unique("bo-calc-fx");
    let any_text_editing = state.editing_inline
        || state.renaming_sheet.is_some()
        || ctx.memory(|m| m.focused() == Some(fx_id_pre));
    let kt_enabled = !state.has_modal_open() && !any_text_editing;
    let kt_actions = state.keytips.process(ctx, kt_enabled);
    for kt in kt_actions {
        if let Some(m) = state.dispatch_keytip(kt, ctx) {
            status = Some(m);
        }
    }

    // 1. 8-Tab Excel / ONLYOFFICE Ribbon.
    let (sr, sc) = state.sel;
    let cur_style = state.workbook.active().get_style(sr, sc);
    let lo_label = if state.lo_status.available {
        format!("{} • {}", state.lo_status.platform, state.lo_status.version)
    } else {
        format!("{} • Native Rust XLSX", state.lo_status.platform)
    };
    let mut rv = CalcRibbonView {
        active_tab: state.active_tab,
        show_gridlines: state.show_gridlines,
        show_headings: state.show_headings,
        show_formula_bar: state.show_formula_bar,
        show_formulas: state.show_formulas,
        trace_formulas: state.trace_formulas,
        trace_precedents: state.trace_precedents,
        trace_dependents: state.trace_dependents,
        freeze_top_row: state.freeze_top_row,
        freeze_first_col: state.freeze_first_col,
        rtl: state.rtl,
        page_break_preview: state.page_break_preview,
        cond_format: state.cond_format,
        protected: state.protected,
        format_painter_active: state.format_painter.is_some(),
        cell_bold: cur_style.bold,
        cell_italic: cur_style.italic,
        cell_underline: cur_style.underline,
        cell_strike: cur_style.strike,
        cell_wrap: cur_style.wrap,
        lo_available: state.lo_status.available,
        lo_busy: state.recalc_rx.is_some() || state.io_rx.is_some(),
        lo_label,
        filter_text: state.filter_text.clone(),
        find_text: state.find_text.clone(),
        note_draft: state.workbook.active().notes.get(&(sr, sc)).cloned().unwrap_or_default(),
        ribbon_collapsed: state.ribbon_collapsed,
        keytip_prefix: state.keytips.prefix().map(str::to_string),
    };
    let (actions, new_filter, new_find, new_note) = show_calc_ribbon(ui, pal, &mut rv);
    state.active_tab = rv.active_tab;
    state.show_gridlines = rv.show_gridlines;
    state.show_headings = rv.show_headings;
    state.show_formula_bar = rv.show_formula_bar;
    state.show_formulas = rv.show_formulas;
    state.trace_formulas = rv.trace_formulas;
    state.freeze_top_row = rv.freeze_top_row;
    state.freeze_first_col = rv.freeze_first_col;
    state.rtl = rv.rtl;
    state.page_break_preview = rv.page_break_preview;
    state.cond_format = rv.cond_format;
    state.protected = rv.protected;
    if let Some(f) = new_filter {
        state.filter_text = f;
    }
    if let Some(f) = new_find {
        state.find_text = f;
    }
    if let Some(n) = new_note {
        let sheet = state.workbook.active_mut();
        if n.trim().is_empty() {
            sheet.notes.remove(&(sr, sc));
        } else {
            sheet.notes.insert((sr, sc), n);
        }
        state.bump_rev();
    }
    for act in actions {
        if let Some(m) = state.apply_action(act, ctx) {
            status = Some(m);
        }
    }

    ui.add_space(5.0);

    // Trust Center VBA Security Banner (never auto-runs untrusted `.xlsm` macros!).
    show_trust_banner(ui, &mut state.vba_ui, &state.workbook);

    // Intercept Excel Point Mode arrow keys BEFORE `egui::TextEdit` runs focus traversal!
    let mut point_scroll_target: Option<(usize, usize)> = None;
    let fx_id = egui::Id::unique("bo-calc-fx");
    let inline_id = egui::Id::unique("bo-calc-inline-box");
    let fx_was_focused = ctx.memory(|m| m.focused() == Some(fx_id));
    let formula_editing_now = state.editing_inline || fx_was_focused || state.focus_formula;
    if formula_editing_now || state.point_dragging {
        let active_draft_now = if state.editing_inline { &state.inline_draft } else { &state.formula_draft };
        if active_draft_now.starts_with('=') {
            // If user typed any operator/delimiter after a pointed reference, lock that reference.
            if state.point_active && formula_accepts_ref(active_draft_now) {
                state.point_active = false;
            }
            if state.point_active && active_draft_now.ends_with(')') {
                state.point_active = false;
            }
            let pending_arrows: Vec<(isize, isize, egui::Modifiers)> = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Key { key, pressed: true, modifiers, .. } => match key {
                            Key::ArrowUp => Some((-1, 0, *modifiers)),
                            Key::ArrowDown => Some((1, 0, *modifiers)),
                            Key::ArrowLeft => Some((0, -1, *modifiers)),
                            Key::ArrowRight => Some((0, 1, *modifiers)),
                            _ => None,
                        },
                        _ => None,
                    })
                    .collect()
            });
            let mut consumed_any = false;
            for (dr, dc, mods) in pending_arrows {
                let ctrl = mods.ctrl || mods.command;
                let shift = mods.shift;
                if state.point_mode_step(dr, dc, ctrl, shift) {
                    consumed_any = true;
                    point_scroll_target = Some(state.point_end);
                }
            }
            if consumed_any {
                ctx.input_mut(|i| {
                    i.events.retain(|e| {
                        !matches!(
                            e,
                            egui::Event::Key {
                                key: Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight,
                                ..
                            }
                        )
                    });
                });
                // Immediately restore focus to the active editor so user keeps typing seamlessly.
                let focus_target = if state.editing_inline { inline_id } else { fx_id };
                ctx.memory_mut(|m| m.request_focus(focus_target));
            }
        } else {
            state.point_active = false;
        }
    } else {
        state.point_active = false;
    }

    // 2. Authentic MS Excel Name Box + `✕  ✓  fx` + Formula Bar + Autocomplete.
    let mut text_focused = state.editing_inline || state.renaming_sheet.is_some();
    let mut fx_focused = false;
    if state.show_formula_bar {
        let fb_bg = if pal.is_dark { pal.card } else { Color32::WHITE };
        egui::Frame::NONE
            .fill(fb_bg)
            .stroke(Stroke::new(1.0, pal.border))
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    // Excel Name Box (`B2` / `A1:D4`) — click to open Go To (`Ctrl+G / F5`).
                    let (nb, nb_resp) = ui.allocate_exact_size(Vec2::new(72.0, 22.0), Sense::click());
                    let nb_bg = if nb_resp.hovered() {
                        if pal.is_dark { pal.card_hover } else { Color32::from_rgb(0xEC, 0xF7, 0xF0) }
                    } else if pal.is_dark {
                        pal.card_alt
                    } else {
                        Color32::from_rgb(0xFA, 0xF9, 0xF8)
                    };
                    ui.painter().rect_filled(nb, CornerRadius::same(2), nb_bg);
                    ui.painter().rect_stroke(nb, CornerRadius::same(2), Stroke::new(0.8, if nb_resp.hovered() { EXCEL_GREEN } else { pal.divider }), StrokeKind::Inside);
                    ui.painter().text(nb.center(), Align2::CENTER_CENTER, state.sel_label(), FontId::new(12.2, cell_font_family(true, false)), EXCEL_GREEN);
                    if nb_resp.on_hover_text("Go To cell or range (Ctrl+G / F5)").clicked() {
                        state.open_go_to();
                    }

                    // Crisp vector `X` (cancel) & checkmark (commit) buttons — zero tofu glyphs!
                    let (cancel_r, cancel_resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                    if cancel_resp.hovered() {
                        ui.painter().rect_filled(cancel_r, CornerRadius::same(3), Color32::from_rgb(0xFE, 0xE2, 0xE2));
                    }
                    let cc = cancel_r.center();
                    let cst = Stroke::new(1.3, if cancel_resp.hovered() { Color32::from_rgb(0xDC, 0x26, 0x26) } else { pal.ink_muted });
                    ui.painter().line_segment([cc + Vec2::new(-4.0, -4.0), cc + Vec2::new(4.0, 4.0)], cst);
                    ui.painter().line_segment([cc + Vec2::new(4.0, -4.0), cc + Vec2::new(-4.0, 4.0)], cst);
                    if cancel_resp.on_hover_text("Cancel edit (Esc)").clicked() {
                        state.editing_inline = false;
                        state.point_active = false;
                        state.point_dragging = false;
                        state.focus_inline = false;
                        state.focus_formula = false;
                        state.sync_draft();
                        ctx.memory_mut(|m| {
                            m.surrender_focus(fx_id);
                            m.surrender_focus(inline_id);
                        });
                    }

                    let (ok_r, ok_resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                    if ok_resp.hovered() {
                        ui.painter().rect_filled(ok_r, CornerRadius::same(3), Color32::from_rgb(0xDC, 0xFC, 0xE7));
                    }
                    let oc = ok_r.center();
                    let ost = Stroke::new(1.5, if ok_resp.hovered() { EXCEL_GREEN } else { pal.ink_muted });
                    ui.painter().line_segment([oc + Vec2::new(-4.5, 0.5), oc + Vec2::new(-1.2, 3.8)], ost);
                    ui.painter().line_segment([oc + Vec2::new(-1.2, 3.8), oc + Vec2::new(4.8, -3.5)], ost);
                    if ok_resp.on_hover_text("Commit edit (Enter)").clicked() {
                        let raw = if state.editing_inline {
                            state.inline_draft.clone()
                        } else {
                            state.formula_draft.clone()
                        };
                        let v = CalcState::finalize_formula(raw);
                        state.editing_inline = false;
                        state.point_active = false;
                        state.point_dragging = false;
                        state.focus_inline = false;
                        state.focus_formula = false;
                        status = state.set_cell(sr, sc, v).or_else(|| Some("Updated cell".into()));
                        ctx.memory_mut(|m| {
                            m.surrender_focus(fx_id);
                            m.surrender_focus(inline_id);
                        });
                    }
                    ui.separator();
                    let fx_resp = ui.add(
                        egui::Button::new(
                            egui::RichText::new("fx")
                                .size(12.2)
                                .family(egui::FontFamily::Name("bo-italic".into()))
                                .color(EXCEL_GREEN),
                        )
                        .frame(false)
                        .min_size(Vec2::new(22.0, 20.0)),
                    );
                    if fx_resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Insert Function Wizard (Shift+F3)")
                        .clicked()
                    {
                        status = state.apply_action(CalcAction::OpenFunctionWizard, ctx);
                    }

                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.formula_draft)
                            .id(egui::Id::unique("bo-calc-fx"))
                            .frame(egui::Frame::NONE)
                            .font(FontId::proportional(12.4))
                            .text_color(if pal.is_dark { pal.ink } else { SHEET_INK })
                            .desired_width((ui.available_width() - 122.0).max(120.0))
                            .hint_text("Enter value or formula (e.g. =SUM(A1:A10))…"),
                    );
                    if ui
                        .small_button(if state.r1c1_mode { "R1C1 ✓" } else { "A1/R1C1" })
                        .on_hover_text("Toggle A1 / R1C1 reference style")
                        .clicked()
                    {
                        state.r1c1_mode = !state.r1c1_mode;
                        status = Some(if state.r1c1_mode {
                            "Reference style: R1C1".into()
                        } else {
                            "Reference style: A1".into()
                        });
                    }
                    if ui
                        .small_button("Tools")
                        .on_hover_text("Analysis ToolPak, Solver, FX Converter, Pivot V2 & SYLK/HTML")
                        .clicked()
                    {
                        state.toolpak_dlg.open = true;
                    }
                    if state.move_caret_end && !state.editing_inline {
                        let len = state.formula_draft.chars().count();
                        if let Some(mut st) = egui::TextEdit::load_state(ctx, resp.id) {
                            st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(len))));
                            st.store(ctx, resp.id);
                        }
                        state.move_caret_end = false;
                    }
                    if state.focus_formula {
                        resp.request_focus();
                        state.focus_formula = false;
                    }
                    if resp.has_focus() {
                        text_focused = true;
                        fx_focused = true;
                    } else if resp.lost_focus()
                        && ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape))
                    {
                        text_focused = true;
                    }
                    let fx_ctrl_enter = (fx_focused || resp.lost_focus())
                        && ui.input(|i| i.key_pressed(Key::Enter) && (i.modifiers.ctrl || i.modifiers.command));
                    let fx_enter = (fx_focused || resp.lost_focus())
                        && ui.input(|i| i.key_pressed(Key::Enter));
                    let fx_escape = (fx_focused || resp.lost_focus())
                        && ui.input(|i| i.key_pressed(Key::Escape));
                    if fx_ctrl_enter {
                        let v = CalcState::finalize_formula(state.formula_draft.clone());
                        state.point_active = false;
                        state.point_dragging = false;
                        state.focus_formula = false;
                        status = state.fill_selection_value(v);
                        resp.surrender_focus();
                    } else if fx_enter {
                        let v = CalcState::finalize_formula(state.formula_draft.clone());
                        state.point_active = false;
                        state.point_dragging = false;
                        state.focus_formula = false;
                        status = state.set_cell(sr, sc, v).or_else(|| Some("Updated cell".into()));
                        let next_r = if ui.input(|i| i.modifiers.shift) { sr.saturating_sub(1) } else { sr + 1 };
                        state.move_to(next_r, sc, false);
                        resp.surrender_focus();
                    } else if fx_escape {
                        state.point_active = false;
                        state.point_dragging = false;
                        state.focus_formula = false;
                        state.sync_draft();
                        resp.surrender_focus();
                    }

                    // Formula autocomplete popup (`=SU` -> `SUM`, `SUMIF`, `SUMPRODUCT`).
                    if fx_focused && let Some(pref) = formula_fn_prefix(&state.formula_draft) {
                        let pref_len = pref.len();
                        let up = pref.to_ascii_uppercase();
                        let matches: Vec<&(&str, &str)> = ALL_FUNCTIONS.iter().filter(|(n, _)| n.starts_with(&up)).take(7).collect();
                        if !matches.is_empty() {
                            let pop_pos = Pos2::new(resp.rect.min.x, resp.rect.max.y + 3.0);
                            egui::Area::new(egui::Id::unique("bo-calc-fn-ac"))
                                .fixed_pos(pop_pos)
                                .order(egui::Order::Foreground)
                                .show(ctx, |ui| {
                                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                                        for (fname, syntax) in matches {
                                            if ui.button(egui::RichText::new(format!("{fname}   —   {syntax}")).size(10.6)).clicked() {
                                                let cut = state.formula_draft.len() - pref_len;
                                                state.formula_draft.truncate(cut);
                                                state.formula_draft.push_str(fname);
                                                state.formula_draft.push('(');
                                                state.focus_formula = true;
                                            }
                                        }
                                    });
                                });
                        }
                    }

                    // Excel-style in-cell Data Validation dropdown picker when active cell has a List rule.
                    let list_items = state
                        .workbook
                        .active()
                        .validation_for(sr, sc)
                        .and_then(|dv| match &dv.kind {
                            ValidationKind::List(items) => Some(items.clone()),
                            _ => None,
                        });
                    if let Some(items) = list_items {
                        let cur = state.workbook.active().get_raw(sr, sc).to_string();
                        egui::ComboBox::from_id_salt("bo-calc-dv-pick")
                            .selected_text(if cur.is_empty() { "▾ Pick" } else { cur.as_str() })
                            .width(86.0)
                            .show_ui(ui, |ui| {
                                for it in items {
                                    if ui.selectable_label(cur == it, &it).clicked() {
                                        status = state.set_cell(sr, sc, it).or_else(|| Some("Selected list value".into()));
                                    }
                                }
                            });
                    }
                });
            });
        ui.add_space(2.0);
    }

    if state.show_find_replace {
        let find_si = state.workbook.active_sheet;
        let fq = state.find_text.trim().to_lowercase();
        let matches: Vec<(usize, usize)> = if fq.is_empty() {
            Vec::new()
        } else {
            state.workbook.sheets[find_si]
                .cells
                .keys()
                .copied()
                .filter(|&(r, c)| {
                    state
                        .workbook
                        .display_value(find_si, r, c)
                        .to_lowercase()
                        .contains(&fq)
                })
                .collect()
        };
        let cur_match_pos = matches.iter().position(|&p| p == state.sel);
        let mut jump_to: Option<(usize, usize)> = None;
        egui::Frame::NONE
            .fill(pal.card)
            .stroke(Stroke::new(1.0, pal.saffron))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(egui::Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Find:").size(11.0).color(pal.ink_muted));
                    let r1 = ui.add(egui::TextEdit::singleline(&mut state.find_text).desired_width(140.0));
                    if state.focus_find {
                        r1.request_focus();
                        state.focus_find = false;
                    }
                    let count_lbl = if fq.is_empty() {
                        String::new()
                    } else if matches.is_empty() {
                        "0 matches".to_string()
                    } else if let Some(idx) = cur_match_pos {
                        format!("{}/{}", idx + 1, matches.len())
                    } else {
                        format!("{} match(es)", matches.len())
                    };
                    if !count_lbl.is_empty() {
                        ui.label(egui::RichText::new(count_lbl).size(10.5).color(pal.ink_muted));
                    }
                    let has_matches = !matches.is_empty();
                    if ui.add_enabled(has_matches, egui::Button::new("Prev").small()).clicked() {
                        let next_idx = match cur_match_pos {
                            Some(idx) => if idx == 0 { matches.len() - 1 } else { idx - 1 },
                            None => matches.len() - 1,
                        };
                        jump_to = Some(matches[next_idx]);
                    }
                    let find_enter = (r1.has_focus() || r1.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
                    if ui.add_enabled(has_matches, egui::Button::new("Next").small()).clicked() || (has_matches && find_enter) {
                        let shift = ui.input(|i| i.modifiers.shift);
                        let next_idx = match cur_match_pos {
                            Some(idx) if shift => if idx == 0 { matches.len() - 1 } else { idx - 1 },
                            Some(idx) => (idx + 1) % matches.len(),
                            None => 0,
                        };
                        jump_to = Some(matches[next_idx]);
                        if find_enter {
                            r1.request_focus();
                        }
                    }
                    ui.label(egui::RichText::new("Replace:").size(11.0).color(pal.ink_muted));
                    let r2 = ui.add(egui::TextEdit::singleline(&mut state.replace_text).desired_width(130.0));
                    if r1.has_focus() || r2.has_focus() {
                        text_focused = true;
                    }
                    if ui.small_button("Replace All").clicked() {
                        status = Some(state.replace_all());
                    }
                    if ui.small_button("×").clicked() {
                        state.show_find_replace = false;
                    }
                });
            });
        if let Some((mr, mc)) = jump_to {
            state.move_to(mr, mc, false);
            state.pending_scroll_sel = true;
        }
        ui.add_space(4.0);
    }

    let prev_sel_end = state.sel_end;
    let prev_sel = state.sel;
    if let Some(m) = state.handle_shortcuts(ui, ctx, text_focused) {
        status = Some(m);
    }
    let nav_changed = (!state.suppress_scroll_sel && (state.sel_end != prev_sel_end || state.sel != prev_sel))
        || state.pending_scroll_sel;
    state.pending_scroll_sel = false;
    state.suppress_scroll_sel = false;

    // Docked right MS Excel PivotTable Fields side pane (grid reflows smoothly beside it!).
    let si = state.workbook.active_sheet;
    if state.pivot_pane.open
        && let Some(m) = show_pivot_pane(ui, pal, &mut state.pivot_pane, &mut state.workbook, si)
    {
        state.sync_draft();
        status = Some(m);
    }
    let si = state.workbook.active_sheet;

    // 3. Virtualized Crisp White Excel Spreadsheet Viewport (`1,048,576 × 16,384`, `A`–`XFD`) + scrollbars.
    const SB_SIZE: f32 = 14.0;
    let chart_reserve = if state.chart_kind == CalcChartKind::None { 0.0 } else { 168.0 };
    let total_h = (ui.available_height() - 48.0 - chart_reserve).max(180.0);
    let total_w = ui.available_width().max(240.0);
    let grid_h = (total_h - SB_SIZE).max(120.0);
    let grid_w = (total_w - SB_SIZE).max(160.0);
    let scale = state.zoom_pct as f32 / 100.0;
    let hdr_w = if state.show_headings { ROW_HDR_W * scale } else { 0.0 };
    let hdr_h = if state.show_headings { COL_HDR_H * scale } else { 0.0 };
    let col_widths_snap = state.workbook.sheets[si].col_widths.clone();
    let row_heights_snap = state.workbook.sheets[si].row_heights.clone();
    let row_h_scaled = |r: usize| -> f32 { row_heights_snap.get(&r).copied().unwrap_or(DEFAULT_ROW_H) * scale };

    let (outer_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::hover());
    let vp_rect = Rect::from_min_size(outer_rect.min, Vec2::new(grid_w, grid_h));
    let vp_resp = ui.interact(vp_rect, egui::Id::unique("bo-calc-grid-vp"), Sense::click_and_drag());
    ui.painter().rect_filled(vp_rect, CornerRadius::ZERO, SHEET_BG);

    // Keep the moving selection corner (`sel_end`) OR Point Mode formula ref scrolled into view!
    if nav_changed || point_scroll_target.is_some() {
        let frozen_r_cnt = if state.frozen_rows_custom > 0 { state.frozen_rows_custom } else { usize::from(state.freeze_top_row) };
        let frozen_c_cnt = if state.frozen_cols_custom > 0 { state.frozen_cols_custom } else { usize::from(state.freeze_first_col) };
        let sheet_ref = &state.workbook.sheets[si];
        let frozen_h_unscaled: f64 = (0..frozen_r_cnt)
            .filter(|r| !sheet_ref.hidden_rows.contains(r))
            .map(|r| sheet_ref.row_height(r, DEFAULT_ROW_H) as f64)
            .sum();
        let frozen_w_unscaled: f64 = (0..frozen_c_cnt)
            .filter(|c| !sheet_ref.hidden_cols.contains(c))
            .map(|c| sheet_ref.col_width(c, DEFAULT_COL_W) as f64)
            .sum();
        let vis_h_unscaled = (((grid_h - hdr_h) / scale) as f64 - frozen_h_unscaled).max(DEFAULT_ROW_H as f64);
        let vis_w_unscaled = (((vp_rect.width() - hdr_w) / scale) as f64 - frozen_w_unscaled).max(DEFAULT_COL_W as f64);

        let (focus_r, focus_c) = point_scroll_target.unwrap_or(state.sel_end);
        if focus_r >= frozen_r_cnt {
            let ry = sparse_offset(focus_r, frozen_r_cnt, DEFAULT_ROW_H, &sheet_ref.row_heights);
            let rh = sheet_ref.row_height(focus_r, DEFAULT_ROW_H) as f64;
            if ry < state.scroll_y {
                state.scroll_y = ry;
            } else if ry + rh > state.scroll_y + vis_h_unscaled {
                state.scroll_y = (ry + rh - vis_h_unscaled).max(0.0);
            }
        }
        if focus_c >= frozen_c_cnt {
            let cx = sparse_offset(focus_c, frozen_c_cnt, DEFAULT_COL_W, &sheet_ref.col_widths);
            let cw = sheet_ref.col_width(focus_c, DEFAULT_COL_W) as f64;
            if cx < state.scroll_x {
                state.scroll_x = cx;
            } else if cx + cw > state.scroll_x + vis_w_unscaled {
                state.scroll_x = (cx + cw - vis_w_unscaled).max(0.0);
            }
        }
    }

    // Handle mouse wheel scroll (or `Ctrl+Wheel` zoom!) inside grid viewport (`f64` full Excel range!).
    if ui.rect_contains_pointer(vp_rect) {
        let (delta, ctrl_held) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers.ctrl || i.modifiers.command));
        if ctrl_held && delta.y.abs() > 0.1 {
            let step = if delta.y > 0.0 { 10 } else { -10 };
            state.zoom_pct = (state.zoom_pct as i32 + step).clamp(60, 200) as u32;
        } else if delta.x.abs() > 0.1 || delta.y.abs() > 0.1 {
            let max_sy = (GRID_ROWS as f64 * DEFAULT_ROW_H as f64 - 120.0).max(0.0);
            let max_sx = (GRID_COLS as f64 * DEFAULT_COL_W as f64 - 200.0).max(0.0);
            state.scroll_y = (state.scroll_y - delta.y as f64).clamp(0.0, max_sy);
            state.scroll_x = (state.scroll_x - delta.x as f64).clamp(0.0, max_sx);
        }
    }

    let frozen_rows = if state.frozen_rows_custom > 0 { state.frozen_rows_custom } else { usize::from(state.freeze_top_row) };
    let frozen_cols = if state.frozen_cols_custom > 0 { state.frozen_cols_custom } else { usize::from(state.freeze_first_col) };
    let scale64 = scale as f64;
    let scroll_x = state.scroll_x;
    let scroll_y = state.scroll_y;
    let col_w_scaled = |c: usize| -> f32 { col_widths_snap.get(&c).copied().unwrap_or(DEFAULT_COL_W) * scale };
    let hidden_rows_snap = state.workbook.sheets[si].hidden_rows.clone();
    let hidden_cols_snap = state.workbook.sheets[si].hidden_cols.clone();
    let frozen_w: f32 = (0..frozen_cols)
        .filter(|c| !hidden_cols_snap.contains(c))
        .map(col_w_scaled)
        .sum();
    let frozen_h: f32 = (0..frozen_rows)
        .filter(|r| !hidden_rows_snap.contains(r))
        .map(&row_h_scaled)
        .sum();

    // Exact screen X/Y closures computed in `f64` before casting to `f32` (zero jitter at XFD1048576!).
    let col_x = |c: usize| -> f32 {
        if c < frozen_cols {
            let off: f32 = (0..c).filter(|k| !hidden_cols_snap.contains(k)).map(col_w_scaled).sum();
            vp_rect.min.x + hdr_w + off
        } else {
            let rel = (sparse_offset(c, frozen_cols, DEFAULT_COL_W, &col_widths_snap) - scroll_x) * scale64;
            (vp_rect.min.x as f64 + hdr_w as f64 + frozen_w as f64 + rel).clamp(-1e6, 1e6) as f32
        }
    };
    let row_y = |r: usize| -> f32 {
        if r < frozen_rows {
            let off: f32 = (0..r).filter(|k| !hidden_rows_snap.contains(k)).map(&row_h_scaled).sum();
            vp_rect.min.y + hdr_h + off
        } else {
            let rel = (sparse_offset(r, frozen_rows, DEFAULT_ROW_H, &row_heights_snap) - scroll_y) * scale64;
            (vp_rect.min.y as f64 + hdr_h as f64 + frozen_h as f64 + rel).clamp(-1e6, 1e6) as f32
        }
    };

    // Visible column slice (~15-30 columns only, skipping hidden columns!).
    let visible_cols: Vec<usize> = {
        let first_c = sparse_first_visible(scroll_x, frozen_cols, DEFAULT_COL_W, GRID_COLS, &col_widths_snap);
        let mut vc = Vec::with_capacity(32);
        for c in 0..frozen_cols {
            if !hidden_cols_snap.contains(&c) {
                vc.push(c);
            }
        }
        let mut c = first_c.max(frozen_cols);
        let mut x = col_x(c);
        while c < GRID_COLS && x <= vp_rect.max.x + 2.0 {
            if !hidden_cols_snap.contains(&c) {
                let w = col_w_scaled(c);
                vc.push(c);
                x += w;
            }
            c += 1;
        }
        vc
    };

    // Visible row slice (~25-60 rows only, filter-aware & skipping hidden rows!).
    let filter_q = state.filter_text.trim().to_lowercase();
    let find_q = state.find_text.trim().to_lowercase();
    let has_col_filters = !state.workbook.sheets[si].col_filters.is_empty();
    let is_filtered = !filter_q.is_empty() || has_col_filters;
    let visible_rows: Vec<usize> = if !is_filtered {
        let first_r = sparse_first_visible(scroll_y, frozen_rows, DEFAULT_ROW_H, GRID_ROWS, &row_heights_snap);
        let mut v = Vec::with_capacity(64);
        for r in 0..frozen_rows {
            if !hidden_rows_snap.contains(&r) {
                v.push(r);
            }
        }
        let mut r = first_r.max(frozen_rows);
        let mut y = row_y(r);
        while r < GRID_ROWS && y <= vp_rect.max.y + 2.0 {
            if !hidden_rows_snap.contains(&r) {
                let h = row_h_scaled(r);
                v.push(r);
                y += h;
            }
            r += 1;
        }
        v
    } else {
        let rev = state.edit_rev;
        let filter_sig = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            state.workbook.sheets[si].col_filters.hash(&mut h);
            h.finish()
        };
        let cache_hit = state.cached_filter_rows.as_ref().is_some_and(|(cr, csi, cq, cf, _)| {
            *cr == rev && *csi == si && *cq == filter_q && *cf == filter_sig
        });
        if cache_hit {
            state.cached_filter_rows.as_ref().map(|(_, _, _, _, rows)| rows.clone()).unwrap_or_default()
        } else {
            let max_r = state.workbook.sheets[si].cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
            let hdr_row = state.workbook.sheets[si].auto_filter.map(|af| af.0.0).unwrap_or(0);
            let mut v = (0..=hdr_row).filter(|r| !hidden_rows_snap.contains(r)).collect::<Vec<_>>();
            let cols_in_row = state.workbook.sheets[si].cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
            for r in (hdr_row + 1)..=max_r {
                if hidden_rows_snap.contains(&r) {
                    continue;
                }
                let text_ok = filter_q.is_empty()
                    || (0..=cols_in_row).any(|c| state.workbook.display_value(si, r, c).to_lowercase().contains(&filter_q));
                let col_ok = state.workbook.sheets[si].col_filters.iter().all(|(&fc, allowed)| {
                    let d = state.workbook.display_value(si, r, fc).trim().to_string();
                    allowed.contains(&d)
                });
                if text_ok && col_ok {
                    v.push(r);
                }
            }
            state.cached_filter_rows = Some((rev, si, filter_q.clone(), filter_sig, v.clone()));
            v
        }
    };

    // Compact row Y positions when filtering is active so matching rows stack with zero gaps!
    let filtered_row_y: std::collections::HashMap<usize, f32> = if is_filtered {
        let mut map = std::collections::HashMap::with_capacity(visible_rows.len());
        let mut y = (vp_rect.min.y + hdr_h) as f64 - scroll_y * scale64;
        for &r in &visible_rows {
            map.insert(r, y as f32);
            y += row_h_scaled(r) as f64;
        }
        map
    } else {
        std::collections::HashMap::new()
    };
    let row_y = |r: usize| -> f32 {
        if is_filtered {
            if let Some(&fy) = filtered_row_y.get(&r) {
                return fy;
            }
            return -1e6;
        }
        row_y(r)
    };

    let (sr0, sc0, sr1, sc1) = state.sel_rect();
    let grid_stroke = if state.show_gridlines {
        if state.page_break_preview {
            Stroke::new(0.8, Color32::from_rgb(0x3B, 0x82, 0xF6))
        } else {
            Stroke::new(0.65, SHEET_GRID)
        }
    } else {
        Stroke::NONE
    };

    let painter = ui.painter().with_clip_rect(vp_rect);
    let data_clip = Rect::from_min_max(vp_rect.min + Vec2::new(hdr_w, hdr_h), vp_rect.max);
    let data_painter = ui.painter().with_clip_rect(data_clip);

    // Draw visible cells (unfrozen first, then frozen row/col on top so they stay pinned!).
    let mut active_inline_rect: Option<Rect> = None;
    let cur_rev = state.edit_rev;
    if !state.cached_cond_rule.as_ref().is_some_and(|(cr, csi, _)| *cr == cur_rev && *csi == si) {
        let built = CondRuleCache::build(&state.workbook, si);
        state.cached_cond_rule = Some((cur_rev, si, built));
    }
    let cond_cache = &state.cached_cond_rule.as_ref().unwrap().2;
    let eval_cache = &state.eval_cache;
    let auto_filter_range = state.workbook.sheets[si].auto_filter;

    let draw_cell = |p: &egui::Painter, r: usize, c: usize, wb: &Workbook, is_frozen_cell: bool| -> Rect {
        let rect = Rect::from_min_size(Pos2::new(col_x(c), row_y(r)), Vec2::new(col_w_scaled(c), row_h_scaled(r)));
        let sheet = &wb.sheets[si];
        let merge = sheet.merge_containing(r, c);
        let draw_rect = if let Some(((mr0, mc0), (mr1, mc1))) = merge {
            if r != mr0 || c != mc0 {
                return rect;
            }
            let mw: f32 = (mc0..=mc1).map(col_w_scaled).sum();
            let mh: f32 = (mr0..=mr1).map(row_h_scaled).sum();
            Rect::from_min_size(rect.min, Vec2::new(mw, mh))
        } else {
            rect
        };
        let raw = sheet.get_raw(r, c);
        let is_formula = raw.starts_with('=');
        let (cached_disp, cached_num) = if raw.is_empty() {
            (String::new(), None)
        } else {
            let hit = eval_cache.borrow().get(&(si, r, c)).and_then(|(rv, d, nv)| {
                (*rv == cur_rev).then(|| (d.clone(), *nv))
            });
            if let Some(pair) = hit {
                pair
            } else {
                let d = wb.display_value(si, r, c);
                let nv = eval_workbook_cell(wb, si, r, c).ok();
                eval_cache.borrow_mut().insert((si, r, c), (cur_rev, d.clone(), nv));
                (d, nv)
            }
        };
        let display = if state.show_formulas { raw.to_string() } else { cached_disp };
        let st = sheet.get_style(r, c);
        let in_sel = r >= sr0 && r <= sr1 && c >= sc0 && c <= sc1;
        let is_active = r == state.sel.0 && c == state.sel.1;
        let find_hit = !find_q.is_empty() && display.to_lowercase().contains(&find_q);

        let num_val = cached_num;
        let cond_eff = cond_cache.eval_cell(sheet, r, c, &display, num_val);

        let bg = if find_hit {
            Color32::from_rgb(0xFE, 0xF0, 0x8A)
        } else if state.trace_formulas && is_formula {
            Color32::from_rgb(0xDB, 0xEA, 0xFE)
        } else if let Some(cf_bg) = cond_eff.fill {
            cf_bg
        } else if let Some(rgb) = st.fill_rgb {
            Color32::from_rgb(rgb[0], rgb[1], rgb[2])
        } else if is_frozen_cell {
            Color32::from_rgb(0xF8, 0xFA, 0xFC)
        } else {
            SHEET_BG
        };
        p.rect_filled(draw_rect, CornerRadius::ZERO, bg);
        if let Some((frac, bar_col)) = cond_eff.data_bar {
            let bw = ((draw_rect.width() - 4.0) * frac).max(2.0);
            let bar_r = Rect::from_min_size(draw_rect.min + Vec2::new(2.0, 2.0), Vec2::new(bw, (draw_rect.height() - 4.0).max(2.0)));
            p.rect_filled(bar_r, CornerRadius::same(2), bar_col);
        }
        // Authentic MS Excel multi-cell selection: active cell stays crisp white, others tinted green!
        if in_sel && !is_active {
            p.rect_filled(draw_rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0x10, 0x7C, 0x41, 46));
        } else if is_active && (sr0 != sr1 || sc0 != sc1) {
            p.rect_stroke(draw_rect, CornerRadius::ZERO, Stroke::new(1.5, EXCEL_GREEN), StrokeKind::Inside);
        }

        let border_st = if st.border { Stroke::new(1.0, Color32::from_rgb(0x37, 0x41, 0x51)) } else { grid_stroke };
        p.rect_stroke(draw_rect, CornerRadius::ZERO, border_st, StrokeKind::Inside);

        // Note triangle marker.
        if sheet.notes.contains_key(&(r, c)) {
            let tri = vec![
                Pos2::new(draw_rect.max.x - 6.0, draw_rect.min.y),
                Pos2::new(draw_rect.max.x, draw_rect.min.y),
                Pos2::new(draw_rect.max.x, draw_rect.min.y + 6.0),
            ];
            p.add(egui::Shape::convex_polygon(tri, pal.saffron, Stroke::NONE));
        }

        // Vector IconSet3 indicator glyph (left side of cell).
        if let Some(icon) = cond_eff.icon {
            let cx = draw_rect.min.x + 8.0;
            let cy = draw_rect.center().y;
            match icon {
                CondIcon::Up => {
                    let pts = vec![Pos2::new(cx, cy - 4.0), Pos2::new(cx + 4.0, cy + 3.0), Pos2::new(cx - 4.0, cy + 3.0)];
                    p.add(egui::Shape::convex_polygon(pts, Color32::from_rgb(0x16, 0xA3, 0x4A), Stroke::NONE));
                }
                CondIcon::Flat => {
                    p.circle_filled(Pos2::new(cx, cy), 3.2, Color32::from_rgb(0xEA, 0xB3, 0x08));
                }
                CondIcon::Down => {
                    let pts = vec![Pos2::new(cx - 4.0, cy - 3.0), Pos2::new(cx + 4.0, cy - 3.0), Pos2::new(cx, cy + 4.0)];
                    p.add(egui::Shape::convex_polygon(pts, Color32::from_rgb(0xDC, 0x26, 0x26), Stroke::NONE));
                }
            }
        }

        let has_af_btn = auto_filter_range
            .is_some_and(|((a_r0, a_c0), (_, a_c1))| r == a_r0 && c >= a_c0 && c <= a_c1);
        let txt_col = if let Some(cf_txt) = cond_eff.text {
            cf_txt
        } else if state.cond_format && let Some(num) = num_val {
            if num < 0.0 { Color32::from_rgb(0xDC, 0x26, 0x26) } else if num > 0.0 { EXCEL_GREEN } else { SHEET_INK }
        } else if let Some(rgb) = st.text_rgb {
            Color32::from_rgb(rgb[0], rgb[1], rgb[2])
        } else {
            SHEET_INK
        };
        let eff_align = match st.align {
            CalcHAlign::Auto => if num_val.is_some() { CalcHAlign::Right } else { CalcHAlign::Left },
            other => other,
        };
        let left_pad = if cond_eff.icon.is_some() { 16.0 } else { 7.0 };
        let right_pad = if has_af_btn { 22.0 } else { 7.0 };
        let font_sz = 12.0 * scale;
        let font_id = FontId::new(font_sz, cell_font_family(st.bold || is_frozen_cell, st.italic));
        let wrap_w = if st.wrap { (draw_rect.width() - left_pad - right_pad).max(24.0) } else { f32::INFINITY };
        let galley = p.layout(display.clone(), font_id, txt_col, wrap_w);
        let gsz = galley.size();
        // Snap glyph position to integer pixels for razor-sharp ClearType-style clarity!
        let tx = match eff_align {
            CalcHAlign::Left | CalcHAlign::Auto => (draw_rect.min.x + left_pad).round(),
            CalcHAlign::Center => (draw_rect.min.x + (draw_rect.width() - right_pad - gsz.x) * 0.5).max(draw_rect.min.x + left_pad).round(),
            CalcHAlign::Right => (draw_rect.max.x - right_pad - gsz.x).round(),
        };
        let ty = (draw_rect.center().y - gsz.y * 0.5).round();
        let text_clip = Rect::from_min_max(
            draw_rect.min + Vec2::splat(1.0),
            Pos2::new(
                (draw_rect.max.x - if has_af_btn { 20.0 } else { 1.0 }).max(draw_rect.min.x + 2.0),
                draw_rect.max.y - 1.0,
            ),
        );
        let cell_p = p.with_clip_rect(text_clip);
        let spark_def = sheet.sparklines.iter().find(|sp| sp.dest == (r, c));
        if !state.show_formulas && let Some(sp) = spark_def {
            draw_sparkline(&cell_p, draw_rect.shrink2(Vec2::new(3.0, 2.0)), sp, wb, si, pal);
        } else if !state.show_formulas && raw.to_ascii_uppercase().starts_with("=SPARKLINE(") {
            // Render real in-cell vector sparkline (`=SPARKLINE(B2:E2[, "column"|"winloss"])`).
            let refs = extract_formula_refs(raw);
            let mut vals = Vec::new();
            for ((r0, c0), (r1, c1)) in refs {
                for rr in r0..=r1 {
                    for cc in c0..=c1 {
                        if let Ok(v) = eval_workbook_cell(wb, si, rr, cc) {
                            vals.push(v);
                        }
                    }
                }
            }
            if !vals.is_empty() {
                let inner = draw_rect.shrink2(Vec2::new(5.0, 3.5));
                let upper = raw.to_ascii_uppercase();
                let is_col = upper.contains("\"COLUMN\"") || upper.contains("\"BAR\"");
                let is_wl = upper.contains("\"WINLOSS\"");
                let min_v = vals.iter().copied().fold(f64::INFINITY, f64::min);
                let max_v = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let span = (max_v - min_v).max(1e-9);
                let spark_col = Color32::from_rgb(0x10, 0x7C, 0x41);
                let neg_col = Color32::from_rgb(0xDC, 0x26, 0x26);
                if is_wl {
                    let bw = (inner.width() / vals.len() as f32).max(2.0) - 1.5;
                    let mid_y = inner.center().y;
                    for (i, &v) in vals.iter().enumerate() {
                        let bx = inner.min.x + i as f32 * (bw + 1.5);
                        let br = if v >= 0.0 {
                            Rect::from_min_max(Pos2::new(bx, inner.min.y + 1.0), Pos2::new(bx + bw, mid_y - 0.5))
                        } else {
                            Rect::from_min_max(Pos2::new(bx, mid_y + 0.5), Pos2::new(bx + bw, inner.max.y - 1.0))
                        };
                        cell_p.rect_filled(br, CornerRadius::same(1), if v >= 0.0 { spark_col } else { neg_col });
                    }
                } else if is_col {
                    let bw = (inner.width() / vals.len() as f32).max(2.0) - 1.5;
                    for (i, &v) in vals.iter().enumerate() {
                        let t = ((v - min_v.min(0.0)) / (max_v - min_v.min(0.0)).max(1e-9)).clamp(0.05, 1.0) as f32;
                        let bh = inner.height() * t;
                        let bx = inner.min.x + i as f32 * (bw + 1.5);
                        let br = Rect::from_min_max(Pos2::new(bx, inner.max.y - bh), Pos2::new(bx + bw, inner.max.y));
                        cell_p.rect_filled(br, CornerRadius::same(1), if v < 0.0 { neg_col } else { spark_col });
                    }
                } else {
                    let n = vals.len();
                    let pts: Vec<Pos2> = vals
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let fx = if n <= 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
                            let fy = 1.0 - ((v - min_v) / span) as f32;
                            Pos2::new(inner.min.x + fx * inner.width(), inner.min.y + fy * inner.height())
                        })
                        .collect();
                    if pts.len() >= 2 {
                        cell_p.add(egui::Shape::line(pts.clone(), Stroke::new(1.5, spark_col)));
                    }
                    if let Some(&last) = pts.last() {
                        cell_p.circle_filled(last, 2.2, neg_col);
                    }
                }
            }
        } else {
            cell_p.galley(Pos2::new(tx, ty), galley, txt_col);
        }
        if st.underline {
            let uy = ty + gsz.y - 1.0;
            cell_p.line_segment([Pos2::new(tx, uy), Pos2::new(tx + gsz.x, uy)], Stroke::new(1.0, txt_col));
        }
        if st.strike {
            let sy = ty + gsz.y * 0.52;
            cell_p.line_segment([Pos2::new(tx, sy), Pos2::new(tx + gsz.x, sy)], Stroke::new(1.0, txt_col));
        }
        // AutoFilter dropdown indicator drawn on top with adaptive contrast for light & dark fills.
        if has_af_btn {
            let bx = draw_rect.max.x - 10.5;
            let by = draw_rect.center().y;
            let badge = Rect::from_center_size(Pos2::new(bx, by), Vec2::splat(13.0));
            let is_filtered_col = sheet.col_filters.contains_key(&c);
            let bg_lum = 0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32;
            let is_dark_bg = bg_lum < 140.0;
            let (badge_fill, badge_stroke, tri_col) = if is_filtered_col {
                (EXCEL_GREEN, Stroke::new(0.8, Color32::WHITE), Color32::WHITE)
            } else if is_dark_bg {
                (
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 64),
                    Stroke::new(0.6, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)),
                    Color32::WHITE,
                )
            } else {
                (
                    Color32::from_rgb(0xE5, 0xE7, 0xEB),
                    Stroke::new(0.8, Color32::from_rgb(0x9C, 0xA3, 0xAF)),
                    Color32::from_rgb(0x1F, 0x29, 0x37),
                )
            };
            p.rect_filled(badge, CornerRadius::same(2), badge_fill);
            p.rect_stroke(badge, CornerRadius::same(2), badge_stroke, StrokeKind::Inside);
            let tri = vec![
                Pos2::new(bx - 3.2, by - 1.5),
                Pos2::new(bx + 3.2, by - 1.5),
                Pos2::new(bx, by + 2.5),
            ];
            p.add(egui::Shape::convex_polygon(tri, tri_col, Stroke::NONE));
        }
        draw_rect
    };

    for &r in &visible_rows {
        let is_fr = r < frozen_rows;
        for &c in &visible_cols {
            let is_fc = c < frozen_cols;
            if is_fr || is_fc {
                continue;
            }
            let dr = draw_cell(&data_painter, r, c, &state.workbook, false);
            if r == state.sel.0 && c == state.sel.1 {
                active_inline_rect = Some(dr);
            }
        }
    }
    // Draw frozen row & col on top!
    for &r in &visible_rows {
        let is_fr = r < frozen_rows;
        for &c in &visible_cols {
            let is_fc = c < frozen_cols;
            if !(is_fr || is_fc) {
                continue;
            }
            let dr = draw_cell(&data_painter, r, c, &state.workbook, true);
            if r == state.sel.0 && c == state.sel.1 {
                active_inline_rect = Some(dr);
            }
        }
    }

    // Live colored formula reference highlight boxes (`=SUM(B2:B4)+C2`).
    let active_draft = if state.editing_inline { &state.inline_draft } else { &state.formula_draft };
    if (fx_focused || state.editing_inline || state.point_dragging) && active_draft.starts_with('=') {
        for (ri, ((r0, c0), (r1, c1))) in extract_formula_refs(active_draft).into_iter().enumerate() {
            if r0 < GRID_ROWS && r1 < GRID_ROWS && c0 < GRID_COLS && c1 < GRID_COLS {
                let col = REF_COLORS[ri % REF_COLORS.len()];
                let ref_rect = Rect::from_min_max(
                    Pos2::new(col_x(c0), row_y(r0)),
                    Pos2::new(col_x(c1) + col_w_scaled(c1), row_y(r1) + row_h_scaled(r1)),
                );
                data_painter.rect_filled(ref_rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 24));
                data_painter.rect_stroke(ref_rect, CornerRadius::ZERO, Stroke::new(1.8, col), StrokeKind::Inside);
            }
        }
    }

    // Active selection outline clamped to `data_clip` (prevents `f32` overflow on `Ctrl+A` / `Ctrl+Space`
    // / `Shift+Space` across 1,048,576 × 16,384 cells!).
    let raw_min_x = col_x(sc0).min(col_x(sc1));
    let raw_max_x = (col_x(sc0) + col_w_scaled(sc0)).max(col_x(sc1) + col_w_scaled(sc1));
    let raw_min_y = row_y(sr0);
    let raw_max_y = row_y(sr1) + row_h_scaled(sr1);

    let cx0 = raw_min_x.clamp(data_clip.min.x - 1.0, data_clip.max.x + 1.0);
    let cx1 = raw_max_x.clamp(data_clip.min.x - 1.0, data_clip.max.x + 1.0);
    let cy0 = raw_min_y.clamp(data_clip.min.y - 1.0, data_clip.max.y + 1.0);
    let cy1 = raw_max_y.clamp(data_clip.min.y - 1.0, data_clip.max.y + 1.0);
    let sel_st = Stroke::new(2.0, EXCEL_GREEN);
    if raw_min_y >= data_clip.min.y - 1.0 && raw_min_y <= data_clip.max.y + 1.0 {
        data_painter.line_segment([Pos2::new(cx0, raw_min_y + 1.0), Pos2::new(cx1, raw_min_y + 1.0)], sel_st);
    }
    if raw_max_y >= data_clip.min.y - 1.0 && raw_max_y <= data_clip.max.y + 1.0 {
        data_painter.line_segment([Pos2::new(cx0, raw_max_y - 1.0), Pos2::new(cx1, raw_max_y - 1.0)], sel_st);
    }
    if raw_min_x >= data_clip.min.x - 1.0 && raw_min_x <= data_clip.max.x + 1.0 {
        data_painter.line_segment([Pos2::new(raw_min_x + 1.0, cy0), Pos2::new(raw_min_x + 1.0, cy1)], sel_st);
    }
    if raw_max_x >= data_clip.min.x - 1.0 && raw_max_x <= data_clip.max.x + 1.0 {
        data_painter.line_segment([Pos2::new(raw_max_x - 1.0, cy0), Pos2::new(raw_max_x - 1.0, cy1)], sel_st);
    }
    let br_visible = raw_max_x >= data_clip.min.x
        && raw_max_x <= data_clip.max.x + 2.0
        && raw_max_y >= data_clip.min.y
        && raw_max_y <= data_clip.max.y + 2.0;
    let fill_handle_rect = if br_visible {
        let fh = Rect::from_center_size(Pos2::new(raw_max_x - 1.0, raw_max_y - 1.0), Vec2::splat(7.0));
        data_painter.rect_filled(fh, CornerRadius::ZERO, EXCEL_GREEN);
        data_painter.rect_stroke(fh, CornerRadius::ZERO, Stroke::new(1.0, Color32::WHITE), StrokeKind::Outside);
        fh.expand(4.0)
    } else {
        Rect::NOTHING
    };

    // Prominent dark split divider lines for Freeze Panes.
    if frozen_rows > 0 && frozen_h > 0.0 {
        let fy = vp_rect.min.y + hdr_h + frozen_h;
        data_painter.line_segment([Pos2::new(data_clip.min.x, fy), Pos2::new(data_clip.max.x, fy)], Stroke::new(2.0, Color32::from_rgb(0x47, 0x55, 0x69)));
    }
    if frozen_cols > 0 && frozen_w > 0.0 {
        let fx = vp_rect.min.x + hdr_w + frozen_w;
        data_painter.line_segment([Pos2::new(fx, data_clip.min.y), Pos2::new(fx, data_clip.max.y)], Stroke::new(2.0, Color32::from_rgb(0x47, 0x55, 0x69)));
    }

    // Blue vector Formula Auditing arrows (`Trace Precedents` / `Trace Dependents`).
    if state.trace_precedents || state.trace_dependents {
        let arrow_col = Color32::from_rgb(0x1D, 0x4E, 0xD8);
        let draw_audit_arrow = |from_cell: (usize, usize), to_cell: (usize, usize)| {
            let p0 = Pos2::new(col_x(from_cell.1) + col_w_scaled(from_cell.1) * 0.5, row_y(from_cell.0) + row_h_scaled(from_cell.0) * 0.5);
            let p1 = Pos2::new(col_x(to_cell.1) + col_w_scaled(to_cell.1) * 0.5, row_y(to_cell.0) + row_h_scaled(to_cell.0) * 0.5);
            let dir = p1 - p0;
            let len = dir.length();
            if len < 4.0 {
                return;
            }
            let u = dir / len;
            let perp = Vec2::new(-u.y, u.x);
            let tip = p1 - u * 6.0;
            data_painter.circle_filled(p0, 3.6, arrow_col);
            data_painter.line_segment([p0, tip], Stroke::new(1.8, arrow_col));
            let head = vec![tip, tip - u * 8.0 + perp * 4.2, tip - u * 8.0 - perp * 4.2];
            data_painter.add(egui::Shape::convex_polygon(head, arrow_col, Stroke::NONE));
        };
        let active = state.sel;
        let sheet_ref = &state.workbook.sheets[si];
        if state.trace_precedents {
            let raw = sheet_ref.get_raw(active.0, active.1);
            for ((r0, c0), (r1, c1)) in extract_formula_refs(raw) {
                let mut drawn = 0usize;
                for rr in r0..=r1 {
                    for cc in c0..=c1 {
                        if (rr, cc) != active && drawn < 24 {
                            draw_audit_arrow((rr, cc), active);
                            drawn += 1;
                        }
                    }
                }
            }
        }
        if state.trace_dependents {
            let mut drawn = 0usize;
            for (&(rr, cc), raw) in &sheet_ref.cells {
                if !raw.starts_with('=') || (rr, cc) == active || drawn >= 32 {
                    continue;
                }
                let refs = extract_formula_refs(raw);
                let hits = refs.iter().any(|&((r0, c0), (r1, c1))| {
                    active.0 >= r0 && active.0 <= r1 && active.1 >= c0 && active.1 <= c1
                });
                if hits {
                    draw_audit_arrow(active, (rr, cc));
                    drawn += 1;
                }
            }
        }
    }

    // Draw crisp Excel column & row headers on top (with active green accent lines!).
    if state.show_headings {
        // Corner select-all box.
        let corner = Rect::from_min_size(vp_rect.min, Vec2::new(hdr_w, hdr_h));
        painter.rect_filled(corner, CornerRadius::ZERO, SHEET_HDR_BG);
        painter.rect_stroke(corner, CornerRadius::ZERO, Stroke::new(0.7, SHEET_GRID), StrokeKind::Inside);
        let tri = vec![corner.max - Vec2::new(11.0, 3.0), corner.max - Vec2::new(3.0, 3.0), corner.max - Vec2::new(3.0, 11.0)];
        painter.add(egui::Shape::convex_polygon(tri, Color32::from_rgb(0xBF, 0xBF, 0xBF), Stroke::NONE));

        for &c in &visible_cols {
            let cw = col_w_scaled(c);
            let hr = Rect::from_min_size(Pos2::new(col_x(c), vp_rect.min.y), Vec2::new(cw, hdr_h));
            if hr.max.x < vp_rect.min.x + hdr_w || hr.min.x > vp_rect.max.x {
                continue;
            }
            let active = c >= sc0 && c <= sc1;
            painter.rect_filled(hr, CornerRadius::ZERO, if active { SHEET_HDR_ACTIVE } else { SHEET_HDR_BG });
            painter.rect_stroke(hr, CornerRadius::ZERO, Stroke::new(0.6, SHEET_GRID), StrokeKind::Inside);
            if active {
                painter.line_segment([Pos2::new(hr.min.x, hr.max.y - 1.0), Pos2::new(hr.max.x, hr.max.y - 1.0)], Stroke::new(2.0, EXCEL_GREEN));
            }
            if c > 0 && hidden_cols_snap.contains(&(c - 1)) {
                let d_col = Color32::from_rgb(0x33, 0x41, 0x55);
                painter.line_segment([Pos2::new(hr.min.x + 1.0, hr.min.y), Pos2::new(hr.min.x + 1.0, hr.max.y)], Stroke::new(1.0, d_col));
                painter.line_segment([Pos2::new(hr.min.x + 3.0, hr.min.y), Pos2::new(hr.min.x + 3.0, hr.max.y)], Stroke::new(1.0, d_col));
            }
            let col_hdr_txt = if state.r1c1_mode { (c + 1).to_string() } else { col_label(c) };
            painter.text(
                Pos2::new(hr.center().x.round(), hr.center().y.round()),
                Align2::CENTER_CENTER,
                col_hdr_txt,
                FontId::new(11.5 * scale, cell_font_family(active, false)),
                if active { EXCEL_GREEN } else { SHEET_HDR_INK },
            );
        }

        for &r in &visible_rows {
            let rh = row_h_scaled(r);
            let rr = Rect::from_min_size(Pos2::new(vp_rect.min.x, row_y(r)), Vec2::new(hdr_w, rh));
            if rr.max.y < vp_rect.min.y + hdr_h || rr.min.y > vp_rect.max.y {
                continue;
            }
            let active = r >= sr0 && r <= sr1;
            painter.rect_filled(rr, CornerRadius::ZERO, if active { SHEET_HDR_ACTIVE } else { SHEET_HDR_BG });
            painter.rect_stroke(rr, CornerRadius::ZERO, Stroke::new(0.6, SHEET_GRID), StrokeKind::Inside);
            if active {
                painter.line_segment([Pos2::new(rr.max.x - 1.0, rr.min.y), Pos2::new(rr.max.x - 1.0, rr.max.y)], Stroke::new(2.0, EXCEL_GREEN));
            }
            if r > 0 && hidden_rows_snap.contains(&(r - 1)) {
                let d_col = Color32::from_rgb(0x33, 0x41, 0x55);
                painter.line_segment([Pos2::new(rr.min.x, rr.min.y + 1.0), Pos2::new(rr.max.x, rr.min.y + 1.0)], Stroke::new(1.0, d_col));
                painter.line_segment([Pos2::new(rr.min.x, rr.min.y + 3.0), Pos2::new(rr.max.x, rr.min.y + 3.0)], Stroke::new(1.0, d_col));
            }
            painter.text(
                Pos2::new(rr.center().x.round(), rr.center().y.round()),
                Align2::CENTER_CENTER,
                format!("{}", r + 1),
                FontId::new((if r + 1 >= 100_000 { 9.2 } else { 11.0 }) * scale, cell_font_family(active, false)),
                if active { EXCEL_GREEN } else { SHEET_HDR_INK },
            );
        }

        // Sleek compact outline `[-]` / `[+]` toggle badges for grouped rows & columns.
        let mut toggle_rg: Option<usize> = None;
        let row_groups_snap = state.workbook.sheets[si].row_groups.clone();
        for (gi, &(gr0, gr1, collapsed)) in row_groups_snap.iter().enumerate() {
            let anchor_r = gr1.saturating_add(1).min(GRID_ROWS - 1);
            let target_r = if visible_rows.contains(&anchor_r) {
                anchor_r
            } else if visible_rows.contains(&gr0) {
                gr0
            } else {
                continue;
            };
            let ry = row_y(target_r);
            let br = Rect::from_center_size(Pos2::new(vp_rect.min.x + 8.0, ry + row_h_scaled(target_r) * 0.5), Vec2::splat(11.0));
            if br.min.y >= vp_rect.min.y + hdr_h && br.max.y <= vp_rect.max.y {
                let bresp = ui.interact(br, egui::Id::unique(("bo-rg-tog", si, gi)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(if collapsed { "Expand row group" } else { "Collapse row group" });
                painter.rect_filled(br, CornerRadius::same(2), if bresp.hovered() { EXCEL_GREEN } else { Color32::WHITE });
                painter.rect_stroke(br, CornerRadius::same(2), Stroke::new(0.8, if bresp.hovered() { EXCEL_GREEN } else { Color32::from_rgb(0x64, 0x74, 0x8B) }), StrokeKind::Inside);
                let sym = if collapsed { "+" } else { "−" };
                painter.text(br.center(), Align2::CENTER_CENTER, sym, FontId::proportional(9.5), if bresp.hovered() { Color32::WHITE } else { SHEET_HDR_INK });
                if bresp.clicked() {
                    toggle_rg = Some(gi);
                }
            }
        }
        if let Some(gi) = toggle_rg {
            state.push_undo();
            state.workbook.sheets[si].toggle_row_group(gi);
            state.cached_filter_rows = None;
        }

        let mut toggle_cg: Option<usize> = None;
        let col_groups_snap = state.workbook.sheets[si].col_groups.clone();
        for (gi, &(gc0, gc1, collapsed)) in col_groups_snap.iter().enumerate() {
            let anchor_c = gc1.saturating_add(1).min(GRID_COLS - 1);
            let target_c = if visible_cols.contains(&anchor_c) {
                anchor_c
            } else if visible_cols.contains(&gc0) {
                gc0
            } else {
                continue;
            };
            let cx = col_x(target_c);
            let br = Rect::from_center_size(Pos2::new(cx + 8.0, vp_rect.min.y + 8.0), Vec2::splat(11.0));
            if br.min.x >= vp_rect.min.x + hdr_w && br.max.x <= vp_rect.max.x {
                let bresp = ui.interact(br, egui::Id::unique(("bo-cg-tog", si, gi)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(if collapsed { "Expand column group" } else { "Collapse column group" });
                painter.rect_filled(br, CornerRadius::same(2), if bresp.hovered() { EXCEL_GREEN } else { Color32::WHITE });
                painter.rect_stroke(br, CornerRadius::same(2), Stroke::new(0.8, if bresp.hovered() { EXCEL_GREEN } else { Color32::from_rgb(0x64, 0x74, 0x8B) }), StrokeKind::Inside);
                let sym = if collapsed { "+" } else { "−" };
                painter.text(br.center(), Align2::CENTER_CENTER, sym, FontId::proportional(9.5), if bresp.hovered() { Color32::WHITE } else { SHEET_HDR_INK });
                if bresp.clicked() {
                    toggle_cg = Some(gi);
                }
            }
        }
        if let Some(gi) = toggle_cg {
            state.push_undo();
            state.workbook.sheets[si].toggle_col_group(gi);
        }
    }

    // Viewport border.
    painter.rect_stroke(vp_rect, CornerRadius::ZERO, Stroke::new(1.0, SHEET_GRID), StrokeKind::Inside);

    // Authentic MS Excel Vertical & Horizontal Scrollbars (dynamic range scaling up to XFD1048576!).
    {
        let sb_p = ui.painter();
        let sb_bg = if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF3, 0xF2, 0xF1) };
        let sb_border = pal.border;
        let thumb_idle = if pal.is_dark { pal.divider } else { Color32::from_rgb(0xC2, 0xC2, 0xC2) };
        let thumb_hover = pal.ink_muted;
        let arrow_col = pal.ink_muted;

        let used_max_r = state.workbook.sheets[si].cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
        let used_max_c = state.workbook.sheets[si].cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
        let abs_max_sy = (GRID_ROWS as f64 * DEFAULT_ROW_H as f64 - 120.0).max(0.0);
        let abs_max_sx = (GRID_COLS as f64 * DEFAULT_COL_W as f64 - 200.0).max(0.0);

        let dyn_max_r = used_max_r.max(state.sel_end.0).max(120) + 60;
        let dyn_max_c = used_max_c.max(state.sel_end.1).max(30) + 15;
        let v_span = ((dyn_max_r as f64 * DEFAULT_ROW_H as f64).max(state.scroll_y + 400.0)).min(abs_max_sy);
        let h_span = ((dyn_max_c as f64 * DEFAULT_COL_W as f64).max(state.scroll_x + 400.0)).min(abs_max_sx);
        let vis_h_u = ((grid_h - hdr_h) / scale).max(DEFAULT_ROW_H) as f64;
        let vis_w_u = ((grid_w - hdr_w) / scale).max(DEFAULT_COL_W) as f64;

        // Vertical scrollbar (right edge).
        let vsb = Rect::from_min_size(Pos2::new(vp_rect.max.x, vp_rect.min.y), Vec2::new(SB_SIZE, grid_h));
        sb_p.rect_filled(vsb, CornerRadius::ZERO, sb_bg);
        sb_p.rect_stroke(vsb, CornerRadius::ZERO, Stroke::new(0.6, sb_border), StrokeKind::Inside);

        let v_up = Rect::from_min_size(vsb.min, Vec2::splat(SB_SIZE));
        let v_dn = Rect::from_min_size(Pos2::new(vsb.min.x, vsb.max.y - SB_SIZE), Vec2::splat(SB_SIZE));
        let v_track = Rect::from_min_max(Pos2::new(vsb.min.x, v_up.max.y), Pos2::new(vsb.max.x, v_dn.min.y));

        let v_up_r = ui.interact(v_up, egui::Id::unique("bo-vsb-up"), Sense::click());
        let v_dn_r = ui.interact(v_dn, egui::Id::unique("bo-vsb-dn"), Sense::click());
        if v_up_r.clicked() { state.scroll_y = (state.scroll_y - DEFAULT_ROW_H as f64).max(0.0); }
        if v_dn_r.clicked() { state.scroll_y = (state.scroll_y + DEFAULT_ROW_H as f64).min(abs_max_sy); }

        // Vector arrows for vertical scrollbar.
        let uc = v_up.center();
        sb_p.add(egui::Shape::convex_polygon(vec![uc + Vec2::new(0.0, -2.5), uc + Vec2::new(3.2, 2.0), uc + Vec2::new(-3.2, 2.0)], arrow_col, Stroke::NONE));
        let dc = v_dn.center();
        sb_p.add(egui::Shape::convex_polygon(vec![dc + Vec2::new(-3.2, -2.0), dc + Vec2::new(3.2, -2.0), dc + Vec2::new(0.0, 2.5)], arrow_col, Stroke::NONE));

        if v_track.height() > 24.0 {
            let frac = (vis_h_u / (v_span + vis_h_u)).clamp(0.05, 1.0) as f32;
            let th = (v_track.height() * frac).max(24.0);
            let max_off = (v_track.height() - th).max(1.0);
            let t = (state.scroll_y / v_span.max(1.0)).clamp(0.0, 1.0) as f32;
            let thumb = Rect::from_min_size(Pos2::new(v_track.min.x + 2.0, v_track.min.y + t * max_off), Vec2::new(SB_SIZE - 4.0, th));
            let tr_resp = ui.interact(v_track, egui::Id::unique("bo-vsb-track"), Sense::click_and_drag());
            if tr_resp.dragged() {
                let d_frac = tr_resp.drag_delta().y as f64 / max_off as f64;
                state.scroll_y = (state.scroll_y + d_frac * v_span).clamp(0.0, abs_max_sy);
            } else if tr_resp.clicked() && let Some(py) = tr_resp.interact_pointer_pos() {
                if py.y < thumb.min.y {
                    state.scroll_y = (state.scroll_y - vis_h_u * 0.85).max(0.0);
                } else if py.y > thumb.max.y {
                    state.scroll_y = (state.scroll_y + vis_h_u * 0.85).min(abs_max_sy);
                }
            }
            let tcol = if tr_resp.dragged() { EXCEL_GREEN } else if tr_resp.hovered() { thumb_hover } else { thumb_idle };
            sb_p.rect_filled(thumb, CornerRadius::same(3), tcol);
        }

        // Horizontal scrollbar (bottom edge).
        let hsb = Rect::from_min_size(Pos2::new(vp_rect.min.x, vp_rect.max.y), Vec2::new(grid_w, SB_SIZE));
        sb_p.rect_filled(hsb, CornerRadius::ZERO, sb_bg);
        sb_p.rect_stroke(hsb, CornerRadius::ZERO, Stroke::new(0.6, sb_border), StrokeKind::Inside);

        let h_lt = Rect::from_min_size(hsb.min, Vec2::splat(SB_SIZE));
        let h_rt = Rect::from_min_size(Pos2::new(hsb.max.x - SB_SIZE, hsb.min.y), Vec2::splat(SB_SIZE));
        let h_track = Rect::from_min_max(Pos2::new(h_lt.max.x, hsb.min.y), Pos2::new(h_rt.min.x, hsb.max.y));

        let h_lt_r = ui.interact(h_lt, egui::Id::unique("bo-hsb-lt"), Sense::click());
        let h_rt_r = ui.interact(h_rt, egui::Id::unique("bo-hsb-rt"), Sense::click());
        if h_lt_r.clicked() { state.scroll_x = (state.scroll_x - DEFAULT_COL_W as f64).max(0.0); }
        if h_rt_r.clicked() { state.scroll_x = (state.scroll_x + DEFAULT_COL_W as f64).min(abs_max_sx); }

        // Vector arrows for horizontal scrollbar.
        let lc = h_lt.center();
        sb_p.add(egui::Shape::convex_polygon(vec![lc + Vec2::new(-2.5, 0.0), lc + Vec2::new(2.0, -3.2), lc + Vec2::new(2.0, 3.2)], arrow_col, Stroke::NONE));
        let rc = h_rt.center();
        sb_p.add(egui::Shape::convex_polygon(vec![rc + Vec2::new(2.5, 0.0), rc + Vec2::new(-2.0, -3.2), rc + Vec2::new(-2.0, 3.2)], arrow_col, Stroke::NONE));

        if h_track.width() > 24.0 {
            let frac = (vis_w_u / (h_span + vis_w_u)).clamp(0.05, 1.0) as f32;
            let tw = (h_track.width() * frac).max(24.0);
            let max_off = (h_track.width() - tw).max(1.0);
            let t = (state.scroll_x / h_span.max(1.0)).clamp(0.0, 1.0) as f32;
            let thumb = Rect::from_min_size(Pos2::new(h_track.min.x + t * max_off, h_track.min.y + 2.0), Vec2::new(tw, SB_SIZE - 4.0));
            let tr_resp = ui.interact(h_track, egui::Id::unique("bo-hsb-track"), Sense::click_and_drag());
            if tr_resp.dragged() {
                let d_frac = tr_resp.drag_delta().x as f64 / max_off as f64;
                state.scroll_x = (state.scroll_x + d_frac * h_span).clamp(0.0, abs_max_sx);
            } else if tr_resp.clicked() && let Some(px) = tr_resp.interact_pointer_pos() {
                if px.x < thumb.min.x {
                    state.scroll_x = (state.scroll_x - vis_w_u * 0.85).max(0.0);
                } else if px.x > thumb.max.x {
                    state.scroll_x = (state.scroll_x + vis_w_u * 0.85).min(abs_max_sx);
                }
            }
            let tcol = if tr_resp.dragged() { EXCEL_GREEN } else if tr_resp.hovered() { thumb_hover } else { thumb_idle };
            sb_p.rect_filled(thumb, CornerRadius::same(3), tcol);
        }

        // Corner junction box between both scrollbars.
        let junction = Rect::from_min_size(Pos2::new(vp_rect.max.x, vp_rect.max.y), Vec2::splat(SB_SIZE));
        sb_p.rect_filled(junction, CornerRadius::ZERO, sb_bg);
        sb_p.rect_stroke(junction, CornerRadius::ZERO, Stroke::new(0.6, sb_border), StrokeKind::Inside);
    }

    // Hit-test helper for pointer position -> `(row, col)` (respecting variable heights/widths!).
    let hit_cell = |pos: Pos2| -> Option<(usize, usize)> {
        if pos.x < vp_rect.min.x + hdr_w || pos.y < vp_rect.min.y + hdr_h {
            return None;
        }
        let mut found_r = None;
        for &r in &visible_rows {
            let ry = row_y(r);
            if pos.y >= ry && pos.y < ry + row_h_scaled(r) {
                found_r = Some(r);
                break;
            }
        }
        let mut found_c = None;
        for &c in &visible_cols {
            let cx = col_x(c);
            if pos.x >= cx && pos.x < cx + col_w_scaled(c) {
                found_c = Some(c);
                break;
            }
        }
        Some((found_r?, found_c?))
    };

    // Column & row resize drag cursor, visual guide line, live size badge & touchpad-accurate hit testing.
    const RESIZE_HIT: f32 = 7.0;
    let pointer_now = ctx.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));
    let press_origin = ctx.input(|i| i.pointer.press_origin());

    // Hover feedback: highlight header divider & swap cursor to `↔` / `↕` before user presses!
    if state.resizing_col.is_none()
        && state.resizing_row.is_none()
        && state.fill_drag_target.is_none()
        && !state.dragging_select
        && !state.point_dragging
        && state.show_headings
        && let Some(hp) = pointer_now
        && vp_rect.contains(hp)
    {
        if hp.y >= vp_rect.min.y && hp.y <= vp_rect.min.y + hdr_h {
            for &c in &visible_cols {
                let edge_x = col_x(c) + col_w_scaled(c);
                if (hp.x - edge_x).abs() <= RESIZE_HIT && edge_x >= vp_rect.min.x + hdr_w {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    painter.line_segment(
                        [Pos2::new(edge_x, vp_rect.min.y), Pos2::new(edge_x, vp_rect.min.y + hdr_h)],
                        Stroke::new(2.2, EXCEL_GREEN),
                    );
                    break;
                }
            }
        } else if hp.x >= vp_rect.min.x && hp.x <= vp_rect.min.x + hdr_w {
            for &r in &visible_rows {
                let edge_y = row_y(r) + row_h_scaled(r);
                if (hp.y - edge_y).abs() <= RESIZE_HIT && edge_y >= vp_rect.min.y + hdr_h {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
                    painter.line_segment(
                        [Pos2::new(vp_rect.min.x, edge_y), Pos2::new(vp_rect.min.x + hdr_w, edge_y)],
                        Stroke::new(2.2, EXCEL_GREEN),
                    );
                    break;
                }
            }
        }
    }

    if let Some((rc, start_x, start_w)) = state.resizing_col {
        ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        let cur_w = if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
            let new_w = (start_w + (p.x - start_x) / scale).clamp(28.0, 640.0);
            if rc >= sc0 && rc <= sc1 && sr0 == 0 && sr1 == GRID_ROWS - 1 && sc1 > sc0 {
                for cc in sc0..=sc1.min(sc0 + 64) {
                    state.workbook.active_mut().col_widths.insert(cc, new_w);
                }
            } else {
                state.workbook.active_mut().col_widths.insert(rc, new_w);
            }
            new_w
        } else {
            state.workbook.active().col_width(rc, DEFAULT_COL_W)
        };
        let gx = col_x(rc) + cur_w * scale;
        painter.line_segment([Pos2::new(gx, vp_rect.min.y), Pos2::new(gx, vp_rect.max.y)], Stroke::new(1.6, EXCEL_GREEN));
        let tip = Rect::from_min_size(Pos2::new((gx + 6.0).min(vp_rect.max.x - 92.0), vp_rect.min.y + 4.0), Vec2::new(86.0, 18.0));
        painter.rect_filled(tip, CornerRadius::same(3), Color32::from_rgb(0x18, 0x18, 0x1B));
        painter.text(tip.center(), Align2::CENTER_CENTER, format!("Width: {cur_w:.0} px"), FontId::proportional(10.0), Color32::WHITE);
        if ctx.input(|i| i.pointer.primary_released()) {
            state.resizing_col = None;
            status = Some(format!("Column {} width: {cur_w:.0} px", col_label(rc)));
        }
    } else if let Some((rr, start_y, start_h)) = state.resizing_row {
        ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
        let cur_h = if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
            let new_h = (start_h + (p.y - start_y) / scale).clamp(16.0, 360.0);
            if rr >= sr0 && rr <= sr1 && sc0 == 0 && sc1 == GRID_COLS - 1 && sr1 > sr0 {
                for row_i in sr0..=sr1.min(sr0 + 128) {
                    state.workbook.active_mut().row_heights.insert(row_i, new_h);
                }
            } else {
                state.workbook.active_mut().row_heights.insert(rr, new_h);
            }
            new_h
        } else {
            state.workbook.active().row_height(rr, DEFAULT_ROW_H)
        };
        let gy = row_y(rr) + cur_h * scale;
        painter.line_segment([Pos2::new(vp_rect.min.x, gy), Pos2::new(vp_rect.max.x, gy)], Stroke::new(1.6, EXCEL_GREEN));
        let tip = Rect::from_min_size(Pos2::new(vp_rect.min.x + 6.0, (gy + 6.0).min(vp_rect.max.y - 22.0)), Vec2::new(88.0, 18.0));
        painter.rect_filled(tip, CornerRadius::same(3), Color32::from_rgb(0x18, 0x18, 0x1B));
        painter.text(tip.center(), Align2::CENTER_CENTER, format!("Height: {cur_h:.0} px"), FontId::proportional(10.0), Color32::WHITE);
        if ctx.input(|i| i.pointer.primary_released()) {
            state.resizing_row = None;
            status = Some(format!("Row {} height: {cur_h:.0} px", rr + 1));
        }
    } else if vp_resp.drag_started() && let Some(p) = vp_resp.interact_pointer_pos() {
        // Use `press_origin` (where mouse/touchpad went down), NOT drifted `p`, so touchpad drags
        // reliably grab the exact `7px` header border every time!
        let origin = press_origin.unwrap_or(p);
        let mut started_resize = false;
        if state.show_headings && origin.y >= vp_rect.min.y && origin.y <= vp_rect.min.y + hdr_h {
            for &c in &visible_cols {
                let edge_x = col_x(c) + col_w_scaled(c);
                if (origin.x - edge_x).abs() <= RESIZE_HIT && edge_x >= vp_rect.min.x + hdr_w {
                    state.push_undo();
                    state.resizing_col = Some((c, origin.x, state.workbook.active().col_width(c, DEFAULT_COL_W)));
                    started_resize = true;
                    break;
                }
            }
        } else if state.show_headings && origin.x >= vp_rect.min.x && origin.x <= vp_rect.min.x + hdr_w {
            for &r in &visible_rows {
                let edge_y = row_y(r) + row_h_scaled(r);
                if (origin.y - edge_y).abs() <= RESIZE_HIT && edge_y >= vp_rect.min.y + hdr_h {
                    state.push_undo();
                    state.resizing_row = Some((r, origin.y, state.workbook.active().row_height(r, DEFAULT_ROW_H)));
                    started_resize = true;
                    break;
                }
            }
        }
        let point_edit_target = state.editing_inline || fx_focused || fx_was_focused;
        if !started_resize {
            let point_draft = if state.editing_inline { &state.inline_draft } else { &state.formula_draft };
            let can_point = point_edit_target && (state.point_active || formula_accepts_ref(point_draft));
            if fill_handle_rect.contains(origin) {
                state.fill_drag_target = Some(state.sel_end);
            } else if can_point && let Some((r, c)) = hit_cell(origin) {
                if !state.point_active {
                    state.point_prefix_len = point_draft.len();
                }
                state.point_anchor = (r, c);
                state.point_end = (r, c);
                state.point_active = true;
                state.point_dragging = true;
                let ref_str = CalcState::format_point_ref(state.point_anchor, state.point_end);
                let target = if state.editing_inline { &mut state.inline_draft } else { &mut state.formula_draft };
                target.truncate(state.point_prefix_len.min(target.len()));
                target.push_str(&ref_str);
                let mirrored = target.clone();
                if state.editing_inline {
                    state.formula_draft = mirrored;
                } else {
                    state.inline_draft = mirrored;
                }
                state.move_caret_end = true;
            } else if let Some((r, c)) = hit_cell(origin) {
                state.editing_inline = false;
                state.dragging_select = true;
                state.move_to(r, c, false);
            }
        }
    } else if vp_resp.dragged() && let Some(p) = vp_resp.interact_pointer_pos() {
        if state.fill_drag_target.is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            if let Some((r, c)) = hit_cell(p) {
                state.fill_drag_target = Some((r, c));
            }
        } else if state.point_dragging && let Some((r, c)) = hit_cell(p) {
            state.point_end = (r, c);
            let ref_str = CalcState::format_point_ref(state.point_anchor, state.point_end);
            let target = if state.editing_inline { &mut state.inline_draft } else { &mut state.formula_draft };
            target.truncate(state.point_prefix_len.min(target.len()));
            target.push_str(&ref_str);
            let mirrored = target.clone();
            if state.editing_inline {
                state.formula_draft = mirrored;
            } else {
                state.inline_draft = mirrored;
            }
            state.move_caret_end = true;
        } else if state.dragging_select && let Some((r, c)) = hit_cell(p) {
            state.sel_end = (r, c);
        }
    } else if vp_resp.drag_stopped() {
        if let Some((tr, tc)) = state.fill_drag_target.take() {
            status = state.fill_range_to(tr, tc);
        }
        if state.point_dragging {
            state.point_dragging = false;
            if state.editing_inline {
                state.focus_inline = true;
            } else {
                state.focus_formula = true;
            }
            state.move_caret_end = true;
        }
        state.dragging_select = false;
    }

    // Double-click: AutoFit column or row border OR start inline edit.
    if vp_resp.double_clicked() && let Some(p) = vp_resp.interact_pointer_pos() {
        if state.show_headings && p.y >= vp_rect.min.y && p.y <= vp_rect.min.y + hdr_h {
            for &c in &visible_cols {
                if (p.x - (col_x(c) + col_w_scaled(c))).abs() <= RESIZE_HIT {
                    state.push_undo();
                    state.autofit_col(c);
                    status = Some(format!("AutoFit column {}", col_label(c)));
                    break;
                }
            }
        } else if state.show_headings && p.x >= vp_rect.min.x && p.x <= vp_rect.min.x + hdr_w {
            for &r in &visible_rows {
                if (p.y - (row_y(r) + row_h_scaled(r))).abs() <= RESIZE_HIT {
                    state.push_undo();
                    state.autofit_row(r);
                    status = Some(format!("AutoFit row {}", r + 1));
                    break;
                }
            }
        } else if let Some((r, c)) = hit_cell(p) && !state.protected {
            state.move_to(r, c, false);
            state.editing_inline = true;
            state.inline_draft = state.workbook.active().get_raw(r, c).to_string();
            state.focus_inline = true;
        }
    } else if vp_resp.clicked() && let Some(p) = vp_resp.interact_pointer_pos() {
        if state.show_headings && p.x < vp_rect.min.x + hdr_w && p.y < vp_rect.min.y + hdr_h {
            // Select-all corner.
            state.sel = (0, 0);
            state.sel_end = (GRID_ROWS - 1, GRID_COLS - 1);
        } else if state.show_headings && p.y < vp_rect.min.y + hdr_h {
            // Select entire column.
            for &c in &visible_cols {
                let cx = col_x(c);
                if p.x >= cx && p.x < cx + col_w_scaled(c) {
                    state.sel = (0, c);
                    state.sel_end = (GRID_ROWS - 1, c);
                    break;
                }
            }
        } else if state.show_headings && p.x < vp_rect.min.x + hdr_w {
            // Hit-test exact rendered row headers (frozen rows on top, respecting hidden/filtered/custom heights).
            let hit_r = visible_rows
                .iter()
                .copied()
                .find(|&r| {
                    r < frozen_rows && {
                        let ry = row_y(r);
                        p.y >= ry && p.y < ry + row_h_scaled(r)
                    }
                })
                .or_else(|| {
                    visible_rows.iter().copied().find(|&r| {
                        let ry = row_y(r);
                        p.y >= ry && p.y < ry + row_h_scaled(r)
                    })
                });
            if let Some(r) = hit_r {
                state.sel = (r, 0);
                state.sel_end = (r, GRID_COLS - 1);
            }
        } else if let Some((r, c)) = hit_cell(p) {
            // Clicking the AutoFilter `▼` badge on a table header cell opens the per-column filter popup.
            if let Some(((a_r0, a_c0), (_, a_c1))) = auto_filter_range
                && r == a_r0 && c >= a_c0 && c <= a_c1
                && p.x >= col_x(c) + col_w_scaled(c) - 20.0
            {
                if state.col_filter_popup.open && state.col_filter_popup.col != c {
                    clear_col_filter_draft(ctx, si, state.col_filter_popup.col);
                }
                state.editing_inline = false;
                state.col_filter_popup.open = true;
                state.col_filter_popup.just_opened = true;
                state.col_filter_popup.col = c;
                state.col_filter_popup.search.clear();
                state.col_filter_popup.anchor = Pos2::new(col_x(c), row_y(r) + row_h_scaled(r) + 2.0);
            } else if (state.editing_inline || fx_focused || fx_was_focused)
                && (state.point_active || formula_accepts_ref(if state.editing_inline { &state.inline_draft } else { &state.formula_draft }))
            {
                // Authentic Excel click-a-cell (or Shift+click range!) in Formula Point Mode!
                let shift = ctx.input(|i| i.modifiers.shift);
                if !state.point_active {
                    let base_len = if state.editing_inline { state.inline_draft.len() } else { state.formula_draft.len() };
                    state.point_prefix_len = base_len;
                    state.point_anchor = (r, c);
                    state.point_end = (r, c);
                    state.point_active = true;
                } else if shift {
                    state.point_end = (r, c);
                } else {
                    state.point_anchor = (r, c);
                    state.point_end = (r, c);
                }
                let ref_str = CalcState::format_point_ref(state.point_anchor, state.point_end);
                let target = if state.editing_inline { &mut state.inline_draft } else { &mut state.formula_draft };
                target.truncate(state.point_prefix_len.min(target.len()));
                target.push_str(&ref_str);
                let mirrored = target.clone();
                if state.editing_inline {
                    state.formula_draft = mirrored;
                    state.focus_inline = true;
                } else {
                    state.inline_draft = mirrored;
                    state.focus_formula = true;
                }
                state.move_caret_end = true;
            } else {
                state.editing_inline = false;
                if let Some((pst, pfmt)) = state.format_painter.take() && !state.protected {
                    state.push_undo();
                    state.workbook.active_mut().set_style(r, c, pst);
                    state.workbook.active_mut().set_format(r, c, pfmt);
                    status = Some("Applied copied formatting".into());
                }
                let shift = ctx.input(|i| i.modifiers.shift);
                state.move_to(r, c, shift);
            }
        }
    }

    // Inline editor overlay floating right over the active cell!
    if state.editing_inline && let Some(cell_rect) = active_inline_rect {
        egui::Area::new(egui::Id::unique("bo-calc-inline-edit"))
            .fixed_pos(cell_rect.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let prev_inline_draft = state.inline_draft.clone();
                let edit = egui::TextEdit::multiline(&mut state.inline_draft)
                    .id(egui::Id::unique("bo-calc-inline-box"))
                    .desired_rows(1)
                    .desired_width(cell_rect.width().max(110.0))
                    .font(FontId::proportional(11.2 * scale));
                let resp = ui.add(edit);
                if state.move_caret_end {
                    let len = state.inline_draft.chars().count();
                    if let Some(mut st) = egui::TextEdit::load_state(ctx, resp.id) {
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(len))));
                        st.store(ctx, resp.id);
                    }
                    state.move_caret_end = false;
                }
                if state.focus_inline {
                    resp.request_focus();
                    state.focus_inline = false;
                }
                let mods = ui.input(|i| i.modifiers);
                let ctrl = mods.ctrl || mods.command;
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    state.editing_inline = false;
                    state.point_active = false;
                    state.sync_draft();
                } else if ui.input(|i| i.key_pressed(Key::Enter)) && mods.alt {
                    // Multiline `TextEdit` already inserts `\n` on Enter/Alt+Enter; keep focus!
                    state.formula_draft = state.inline_draft.clone();
                    resp.request_focus();
                } else if ui.input(|i| i.key_pressed(Key::Enter)) && ctrl {
                    let val = CalcState::finalize_formula(prev_inline_draft);
                    status = state.fill_selection_value(val);
                    state.editing_inline = false;
                    state.point_active = false;
                } else if ui.input(|i| i.key_pressed(Key::Enter)) {
                    let val = CalcState::finalize_formula(prev_inline_draft);
                    let (r, c) = state.sel;
                    status = state.set_cell(r, c, val);
                    state.editing_inline = false;
                    state.point_active = false;
                    let next_r = if mods.shift { r.saturating_sub(1) } else { r + 1 };
                    state.move_to(next_r, c, false);
                } else if ui.input(|i| i.key_pressed(Key::Tab)) {
                    let val = CalcState::finalize_formula(state.inline_draft.clone());
                    let (r, c) = state.sel;
                    status = state.set_cell(r, c, val);
                    state.editing_inline = false;
                    state.point_active = false;
                    let next_c = if mods.shift { c.saturating_sub(1) } else { c + 1 };
                    state.move_to(r, next_c, false);
                } else if resp.lost_focus() && !state.point_active && !state.point_dragging {
                    let val = CalcState::finalize_formula(state.inline_draft.clone());
                    let (r, c) = state.sel;
                    status = state.set_cell(r, c, val);
                    state.editing_inline = false;
                } else if resp.changed() {
                    state.formula_draft = state.inline_draft.clone();
                }
            });
    }

    // Fill handle preview outline (matches all 4 directions & custom row heights).
    if let Some((tr, tc)) = state.fill_drag_target {
        let fill_vert = tr > sr1 || tr < sr0;
        let pr = if fill_vert && tr > sr1 {
            Rect::from_min_max(
                Pos2::new(col_x(sc0), row_y(sr0)),
                Pos2::new(col_x(sc1) + col_w_scaled(sc1), row_y(tr) + row_h_scaled(tr)),
            )
        } else if fill_vert && tr < sr0 {
            Rect::from_min_max(
                Pos2::new(col_x(sc0), row_y(tr)),
                Pos2::new(col_x(sc1) + col_w_scaled(sc1), row_y(sr1) + row_h_scaled(sr1)),
            )
        } else if tc > sc1 {
            Rect::from_min_max(
                Pos2::new(col_x(sc0), row_y(sr0)),
                Pos2::new(col_x(tc) + col_w_scaled(tc), row_y(sr1) + row_h_scaled(sr1)),
            )
        } else if tc < sc0 {
            Rect::from_min_max(
                Pos2::new(col_x(tc), row_y(sr0)),
                Pos2::new(col_x(sc1) + col_w_scaled(sc1), row_y(sr1) + row_h_scaled(sr1)),
            )
        } else {
            Rect::from_min_max(
                Pos2::new(col_x(sc0), row_y(sr0)),
                Pos2::new(col_x(sc1) + col_w_scaled(sc1), row_y(sr1) + row_h_scaled(sr1)),
            )
        };
        data_painter.rect_stroke(pr, CornerRadius::ZERO, Stroke::new(1.5, pal.saffron), StrokeKind::Inside);
    }

    // Right-click MS Excel–style cell context menu.
    vp_resp.context_menu(|ui| {
        ui.set_min_width(188.0);
        if ui.button("Cut                        Ctrl+X").clicked() { status = state.apply_action(CalcAction::Cut, ctx); ui.close(); }
        if ui.button("Copy                     Ctrl+C").clicked() { status = state.apply_action(CalcAction::Copy, ctx); ui.close(); }
        if ui.button("Paste                    Ctrl+V").clicked() { status = state.apply_action(CalcAction::Paste, ctx); ui.close(); }
        if ui.button("Paste Values   Ctrl+Shift+V").clicked() { status = state.apply_action(CalcAction::PasteValues, ctx); ui.close(); }
        if ui.button("Paste Special… Ctrl+Alt+V").clicked() { status = state.apply_action(CalcAction::OpenPasteSpecial, ctx); ui.close(); }
        ui.separator();
        if ui.button("Format Cells…     Ctrl+1").clicked() { status = state.apply_action(CalcAction::OpenFormatCells, ctx); ui.close(); }
        if ui.button("Format as Table…  Ctrl+T").clicked() { status = state.apply_action(CalcAction::OpenFormatTable, ctx); ui.close(); }
        if ui.button("Conditional Rules…").clicked() { status = state.apply_action(CalcAction::OpenCondRules, ctx); ui.close(); }
        ui.separator();
        if ui.button("Insert Row Above").clicked() { status = state.apply_action(CalcAction::InsertRow, ctx); ui.close(); }
        if ui.button("Delete Row").clicked() { status = state.apply_action(CalcAction::DeleteRow, ctx); ui.close(); }
        if ui.button("Insert Column Left").clicked() { status = state.apply_action(CalcAction::InsertCol, ctx); ui.close(); }
        if ui.button("Delete Column").clicked() { status = state.apply_action(CalcAction::DeleteCol, ctx); ui.close(); }
        ui.separator();
        if ui.button("Merge & Center").clicked() { status = state.apply_action(CalcAction::MergeCenter, ctx); ui.close(); }
        if ui.button("Unmerge Cells").clicked() { status = state.apply_action(CalcAction::Unmerge, ctx); ui.close(); }
        if ui.button("Clear Contents         Del").clicked() { status = state.apply_action(CalcAction::ClearCell, ctx); ui.close(); }
        ui.separator();
        if ui.button("Sort A → Z").clicked() { status = state.apply_action(CalcAction::SortAsc, ctx); ui.close(); }
        if ui.button("Sort Z → A").clicked() { status = state.apply_action(CalcAction::SortDesc, ctx); ui.close(); }
    });

    if state.chart_kind != CalcChartKind::None {
        ui.add_space(6.0);
        draw_embedded_chart(ui, pal, &state.workbook, si, state.chart_kind);
    }

    ui.add_space(5.0);

    // Compute live status stats across the selected range (cached by revision, sheet & selection).
    let stats_key = (state.edit_rev, si, (sr0, sc0, sr1, sc1));
    let (sum, count, min_v, max_v) = match state.cached_status_stats {
        Some((cr, csi, cs, s, cnt, mn, mx)) if (cr, csi, cs) == stats_key => (s, cnt, mn, mx),
        _ => {
            let mut sum = 0.0f64;
            let mut count = 0usize;
            let mut min_v = f64::INFINITY;
            let mut max_v = f64::NEG_INFINITY;
            if sr0 != sr1 || sc0 != sc1 {
                for &(r, c) in state.workbook.sheets[si].cells.keys() {
                    if r >= sr0 && r <= sr1 && c >= sc0 && c <= sc1
                        && let Ok(n) = eval_workbook_cell(&state.workbook, si, r, c)
                    {
                        sum += n;
                        count += 1;
                        min_v = min_v.min(n);
                        max_v = max_v.max(n);
                    }
                }
            }
            state.cached_status_stats = Some((stats_key.0, stats_key.1, stats_key.2, sum, count, min_v, max_v));
            (sum, count, min_v, max_v)
        }
    };

    // 4. Authentic MS Excel Sheet Tab Strip (`#107C41` bottom bar on active tab) + Status Bar with Zoom Slider.
    let tab_strip_bg = if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF3, 0xF2, 0xF1) };
    egui::Frame::NONE
        .fill(tab_strip_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let sheet_count = state.workbook.sheets.len();
                let mut pending_del = None;
                let mut pending_move = None;
                let mut pending_switch = None;
                let tabs_max_w = (ui.available_width() - 440.0).max(160.0);
                egui::ScrollArea::horizontal()
                    .id_salt("bo-calc-sheet-tabs-scroll")
                    .max_width(tabs_max_w)
                    .auto_shrink([true, true])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for i in 0..sheet_count {
                                if state.renaming_sheet == Some(i) {
                                    let r = ui.add(
                                        egui::TextEdit::singleline(&mut state.rename_draft)
                                            .id(egui::Id::unique(("bo-sheet-rename", i)))
                                            .desired_width(96.0),
                                    );
                                    let just_focused = state.focus_rename;
                                    if state.focus_rename {
                                        r.request_focus();
                                        let len = state.rename_draft.chars().count();
                                        if let Some(mut st) = egui::TextEdit::load_state(ctx, r.id) {
                                            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                                egui::text::CCursor::new(0),
                                                egui::text::CCursor::new(len),
                                            )));
                                            st.store(ctx, r.id);
                                        }
                                        state.focus_rename = false;
                                    }
                                    if ui.input(|ip| ip.key_pressed(Key::Escape)) {
                                        state.renaming_sheet = None;
                                        state.rename_draft.clear();
                                        state.focus_rename = false;
                                        r.surrender_focus();
                                    } else if !just_focused && (r.lost_focus() || ui.input(|ip| ip.key_pressed(Key::Enter))) {
                                        let next = state.rename_draft.trim().to_string();
                                        if !next.is_empty() && next != state.workbook.sheets[i].name {
                                            state.push_undo();
                                            state.workbook.sheets[i].name = next;
                                        }
                                        state.renaming_sheet = None;
                                        state.rename_draft.clear();
                                    }
                                    continue;
                                }
                                let name = state.workbook.sheets[i].name.clone();
                                let active = i == state.workbook.active_sheet;
                                let show_close = sheet_count > 1;
                                let close_pad = if show_close { 18.0 } else { 0.0 };
                                let tw = (22.0 + name.len() as f32 * 6.8 + close_pad).max(62.0);
                                let (tr, resp) = ui.allocate_exact_size(Vec2::new(tw, 22.0), Sense::click());
                                let bg = if active {
                                    if pal.is_dark { pal.card } else { Color32::WHITE }
                                } else if resp.hovered() {
                                    pal.card_hover
                                } else {
                                    Color32::TRANSPARENT
                                };
                                ui.painter().rect_filled(tr, CornerRadius::same(2), bg);
                                if active {
                                    ui.painter().line_segment([Pos2::new(tr.min.x + 2.0, tr.max.y - 1.5), Pos2::new(tr.max.x - 2.0, tr.max.y - 1.5)], Stroke::new(2.4, EXCEL_GREEN));
                                }
                                let label_cx = (tr.center().x - close_pad * 0.45).round();
                                ui.painter().text(
                                    Pos2::new(label_cx, tr.center().y.round()),
                                    Align2::CENTER_CENTER,
                                    &name,
                                    FontId::new(11.4, cell_font_family(active, false)),
                                    if active { EXCEL_GREEN } else { pal.ink_muted },
                                );

                                let mut closed_via_x = false;
                                if show_close {
                                    let xr = Rect::from_center_size(Pos2::new(tr.max.x - 10.0, tr.center().y), Vec2::splat(14.0));
                                    let x_resp = ui.interact(xr, egui::Id::unique(("bo-sheet-close", i)), Sense::click());
                                    if x_resp.hovered() {
                                        ui.painter().rect_filled(xr, CornerRadius::same(3), Color32::from_rgb(0xFE, 0xE2, 0xE2));
                                    }
                                    let xc = xr.center();
                                    let xcol = if x_resp.hovered() {
                                        Color32::from_rgb(0xDC, 0x26, 0x26)
                                    } else if active || resp.hovered() {
                                        pal.ink_muted
                                    } else {
                                        Color32::from_rgb(0x9C, 0xA3, 0xAF)
                                    };
                                    let xst = Stroke::new(1.2, xcol);
                                    ui.painter().line_segment([xc + Vec2::new(-3.0, -3.0), xc + Vec2::new(3.0, 3.0)], xst);
                                    ui.painter().line_segment([xc + Vec2::new(3.0, -3.0), xc + Vec2::new(-3.0, 3.0)], xst);
                                    if x_resp.on_hover_text(format!("Delete sheet \"{name}\"")).clicked() {
                                        pending_del = Some(i);
                                        closed_via_x = true;
                                    }
                                }

                                if !closed_via_x && resp.clicked() {
                                    pending_switch = Some(i);
                                }
                                if !closed_via_x && resp.double_clicked() {
                                    state.renaming_sheet = Some(i);
                                    state.rename_draft = name;
                                    state.focus_rename = true;
                                }
                                resp.context_menu(|ui| {
                                    if ui.button("Rename").clicked() {
                                        state.renaming_sheet = Some(i);
                                        state.rename_draft = state.workbook.sheets[i].name.clone();
                                        state.focus_rename = true;
                                        ui.close();
                                    }
                                    if ui.button("Duplicate").clicked() {
                                        state.workbook.active_sheet = i;
                                        status = state.apply_action(CalcAction::DuplicateSheet, ctx);
                                        ui.close();
                                    }
                                    if i > 0 && ui.button("Move Left").clicked() {
                                        pending_move = Some((i, i - 1));
                                        ui.close();
                                    }
                                    if i + 1 < sheet_count && ui.button("Move Right").clicked() {
                                        pending_move = Some((i, i + 1));
                                        ui.close();
                                    }
                                    if sheet_count > 1 && ui.button("Delete").clicked() {
                                        pending_del = Some(i);
                                        ui.close();
                                    }
                                });
                            }
                        });
                    });
                if let Some(target_i) = pending_switch {
                    state.switch_sheet(target_i);
                }
                if let Some((a, b)) = pending_move {
                    state.push_undo();
                    state.workbook.sheets.swap(a, b);
                    state.sheet_views.clear();
                    state.workbook.active_sheet = b;
                    state.cached_filter_rows = None;
                }
                if let Some(idx) = pending_del && state.workbook.sheets.len() > 1 {
                    if !state.workbook.sheets[idx].cells.is_empty() {
                        state.pending_delete_sheet = Some(idx);
                    } else {
                        state.push_undo();
                        let removed = state.workbook.sheets.remove(idx).name;
                        state.workbook.active_sheet = state
                            .workbook
                            .active_sheet
                            .min(state.workbook.sheets.len().saturating_sub(1));
                        if state.renaming_sheet == Some(idx) {
                            state.renaming_sheet = None;
                            state.focus_rename = false;
                        }
                        state.sheet_views.clear();
                        state.col_filter_popup.open = false;
                        state.col_filter_popup.just_opened = false;
                        state.editing_inline = false;
                        state.point_active = false;
                        state.point_dragging = false;
                        state.cached_filter_rows = None;
                        state.sync_draft();
                        status = Some(format!("Deleted sheet \"{removed}\""));
                    }
                }
                let (add_r, add_resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                if add_resp.hovered() {
                    ui.painter().circle_filled(add_r.center(), 9.0, pal.card_hover);
                }
                ui.painter().circle_stroke(add_r.center(), 8.5, Stroke::new(1.0, pal.ink_muted));
                let ac = add_r.center();
                let ast = Stroke::new(1.3, pal.ink);
                ui.painter().line_segment([ac - Vec2::new(4.0, 0.0), ac + Vec2::new(4.0, 0.0)], ast);
                ui.painter().line_segment([ac - Vec2::new(0.0, 4.0), ac + Vec2::new(0.0, 4.0)], ast);
                if add_resp.on_hover_text("Add new sheet").clicked() {
                    status = state.apply_action(CalcAction::NewSheet, ctx);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(format!("{}%", state.zoom_pct)).size(10.0).color(pal.ink_muted));
                    // Sleek custom MS Excel zoom slider (`− ──●── +`).
                    let (zp_r, zp_resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                    ui.painter().line_segment([zp_r.center() - Vec2::new(3.5, 0.0), zp_r.center() + Vec2::new(3.5, 0.0)], Stroke::new(1.2, pal.ink_muted));
                    ui.painter().line_segment([zp_r.center() - Vec2::new(0.0, 3.5), zp_r.center() + Vec2::new(0.0, 3.5)], Stroke::new(1.2, pal.ink_muted));
                    if zp_resp.clicked() { state.zoom_pct = (state.zoom_pct + 10).min(200); }

                    let (track_r, track_resp) = ui.allocate_exact_size(Vec2::new(92.0, 14.0), Sense::click_and_drag());
                    if (track_resp.clicked() || track_resp.dragged()) && let Some(px) = track_resp.interact_pointer_pos() {
                        let t = ((px.x - track_r.min.x) / track_r.width()).clamp(0.0, 1.0);
                        state.zoom_pct = (60.0 + t * 140.0).round() as u32;
                    }
                    let mid_y = track_r.center().y;
                    ui.painter().line_segment([Pos2::new(track_r.min.x, mid_y), Pos2::new(track_r.max.x, mid_y)], Stroke::new(1.6, pal.divider));
                    let frac = (state.zoom_pct.saturating_sub(60) as f32 / 140.0).clamp(0.0, 1.0);
                    let knob_x = track_r.min.x + frac * track_r.width();
                    ui.painter().line_segment([Pos2::new(track_r.min.x, mid_y), Pos2::new(knob_x, mid_y)], Stroke::new(1.6, EXCEL_GREEN));
                    ui.painter().circle_filled(Pos2::new(knob_x, mid_y), 4.5, EXCEL_GREEN);
                    ui.painter().circle_stroke(Pos2::new(knob_x, mid_y), 4.5, Stroke::new(1.0, Color32::WHITE));

                    let (zm_r, zm_resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                    ui.painter().line_segment([zm_r.center() - Vec2::new(3.5, 0.0), zm_r.center() + Vec2::new(3.5, 0.0)], Stroke::new(1.2, pal.ink_muted));
                    if zm_resp.clicked() { state.zoom_pct = state.zoom_pct.saturating_sub(10).max(60); }

                    let lock = if state.protected { "Protected  •  " } else { "" };
                    let stats_text = if count > 0 {
                        let avg = sum / count as f64;
                        format!("{lock}Average: {avg:.2}  •  Count: {count}  •  Sum: {sum:.2}  •  Min: {min_v:.2}  •  Max: {max_v:.2}")
                    } else {
                        format!("{lock}Ready")
                    };
                    ui.label(
                        egui::RichText::new(stats_text)
                            .size(11.0)
                            .color(if pal.is_dark { pal.ink } else { SHEET_HDR_INK }),
                    );
                    ui.add_space(10.0);
                    let sc_col = if pal.is_dark { Color32::from_rgb(0x34, 0xD3, 0x99) } else { EXCEL_GREEN };
                    if ui
                        .small_button(egui::RichText::new("Shortcuts (F1)").size(10.2).color(sc_col))
                        .on_hover_text("Open Excel Keyboard Shortcuts Cheat Sheet (F1 / Ctrl+/)")
                        .clicked()
                    {
                        state.shortcuts_open = true;
                    }
                });
            });
        });

    // Refresh active sheet index after any sheet tab add/delete/reorder above so dialogs never index a stale `si`!
    let si = state.workbook.active_sheet.min(state.workbook.sheets.len().saturating_sub(1));
    state.workbook.active_sheet = si;

    // Batch 3 modal dialogs (`Format Cells`, `Paste Special`, `Conditional Formatting`, `Format as Table`).
    let sel_range = ((sr0, sc0), (sr1, sc1));
    if state.format_cells.open {
        let lbl = state.sel_label();
        if show_format_cells_dialog(ctx, pal, &mut state.format_cells, &lbl) && !state.protected {
            state.push_undo();
            let fmt = state.format_cells.format;
            let st = state.format_cells.style;
            let sheet = state.workbook.active_mut();
            let area = (sr1 - sr0 + 1).saturating_mul(sc1 - sc0 + 1);
            if area > 10_000 {
                let mut coords: BTreeSet<(usize, usize)> = BTreeSet::new();
                for &k in sheet.cells.keys().chain(sheet.styles.keys()).chain(sheet.formats.keys()) {
                    if k.0 >= sr0 && k.0 <= sr1 && k.1 >= sc0 && k.1 <= sc1 {
                        coords.insert(k);
                    }
                }
                let n = coords.len();
                for (rr, cc) in coords {
                    sheet.set_format(rr, cc, fmt);
                    sheet.set_style(rr, cc, st);
                }
                status = Some(format!("Formatted {n} populated cell(s) in large selection {lbl}"));
            } else {
                for rr in sr0..=sr1 {
                    for cc in sc0..=sc1 {
                        sheet.set_format(rr, cc, fmt);
                        sheet.set_style(rr, cc, st);
                    }
                }
                status = Some(format!("Formatted {lbl}"));
            }
        }
    }
    if state.paste_special.open && show_paste_special_dialog(ctx, &mut state.paste_special) {
        status = state.paste_special_apply();
    }
    if state.cond_rules.open {
        let before = state.workbook.sheets[si].cond_rules.clone();
        if let Some(m) = show_cond_rules_dialog(ctx, pal, &mut state.cond_rules, &mut state.workbook.sheets[si], sel_range) {
            let after = state.workbook.sheets[si].cond_rules.clone();
            if after != before {
                let mut snap = state.workbook.clone();
                snap.sheets[si].cond_rules = before;
                state.undo_stack.push(snap);
                state.redo_stack.clear();
                state.bump_rev();
            }
            status = Some(m);
        }
    }
    if state.format_table.open
        && let Some(tbl) = show_format_table_dialog(ctx, pal, &mut state.format_table, sel_range)
        && !state.protected
    {
        state.push_undo();
        let tname = tbl.name.clone();
        state.workbook.active_mut().apply_table(tbl);
        status = Some(format!("Applied table \"{tname}\" with AutoFilter"));
    }

    // Batch 4 overlays: AutoFilter popup, Data Validation, Multi-Sort, Goal Seek, Pivot Pane, Floating Charts.
    if state.col_filter_popup.open
        && let Some(outcome) = show_col_filter_popup(ctx, &mut state.col_filter_popup, &mut state.workbook, si)
    {
        match outcome {
            ColFilterOutcome::Message(m) => {
                state.cached_filter_rows = None;
                state.bump_rev();
                status = Some(m);
            }
            ColFilterOutcome::Sort { col, ascending } => {
                if state.protected {
                    status = Some("Sheet is protected".into());
                } else {
                    state.push_undo();
                    Workbook::sort_multi_wb(&mut state.workbook, si, &[SortLevel { col, ascending }]);
                    state.cached_filter_rows = None;
                    state.sync_draft();
                    status = Some(format!(
                        "Sorted column {} {}",
                        col_label(col),
                        if ascending { "A→Z" } else { "Z→A" }
                    ));
                }
            }
        }
    }
    if state.validation_dlg.open {
        let before = state.workbook.sheets[si].validations.clone();
        if let Some(m) = show_validation_dialog(ctx, pal, &mut state.validation_dlg, &mut state.workbook.sheets[si], sel_range) {
            if state.workbook.sheets[si].validations != before {
                let mut snap = state.workbook.clone();
                snap.sheets[si].validations = before;
                state.undo_stack.push(snap);
                state.redo_stack.clear();
                state.bump_rev();
            }
            status = Some(m);
        }
    }
    if state.multi_sort.open
        && let Some(levels) = show_multi_sort_dialog(ctx, &mut state.multi_sort, &state.workbook.sheets[si])
        && !state.protected
    {
        state.push_undo();
        Workbook::sort_multi_wb(&mut state.workbook, si, &levels);
        status = Some(format!("Sorted by {} level(s)", levels.len()));
    }
    if state.goal_seek_dlg.open {
        let snap = state.workbook.clone();
        if let Some(m) = show_goal_seek_dialog(ctx, pal, &mut state.goal_seek_dlg, &mut state.workbook, si) {
            state.undo_stack.push(snap);
            state.redo_stack.clear();
            state.bump_rev();
            state.sync_draft();
            status = Some(m);
        }
    }
    if state.toolpak_dlg.open {
        let snap = state.workbook.clone();
        if let Some(m) = crate::calc_excel2007_ui::show_toolpak_dialog(
            ctx,
            pal,
            &mut state.toolpak_dlg,
            &mut state.workbook,
            si,
            sel_range,
            state.sel,
        ) {
            state.undo_stack.push(snap);
            state.redo_stack.clear();
            state.bump_rev();
            state.sync_draft();
            status = Some(m);
        }
    }
    if state.new_chart_dlg.open
        && let Some(mut def) = show_chart_studio_dialog(ctx, pal, &mut state.new_chart_dlg, &state.workbook, si, sel_range)
    {
        state.push_undo();
        let n = state.workbook.sheets[si].charts.len();
        def.x_pos = 180.0 + (n % 6) as f32 * 28.0;
        def.y_pos = 160.0 + (n % 6) as f32 * 24.0;
        let t = def.title.clone();
        state.workbook.sheets[si].charts.push(def);
        status = Some(format!("Inserted {} chart \"{t}\" (exports to .xlsx)", state.workbook.sheets[si].charts.last().map(|c| c.kind.short_label()).unwrap_or("")));
    }
    {
        let undo_stack = &mut state.undo_stack;
        let redo_stack = &mut state.redo_stack;
        let edit_rev = &mut state.edit_rev;
        let dirty = &mut state.dirty;
        if let Some(m) = show_floating_charts(ctx, pal, &mut state.workbook, si, |wb| {
            undo_stack.push(wb.clone());
            if undo_stack.len() > 50 {
                undo_stack.remove(0);
            }
            redo_stack.clear();
            *edit_rev = edit_rev.wrapping_add(1);
            *dirty = true;
        }) {
            status = Some(m);
        }
    }
    if let Some(m) = show_slicers(ctx, pal, &mut state.workbook, si) {
        state.cached_filter_rows = None;
        state.bump_rev();
        status = Some(m);
    }

    // Excel Data Tools, Sparklines & Slicers dialogs.
    if state.ttc_dlg.open && show_text_to_columns_dialog(ctx, pal, &mut state.ttc_dlg, &state.workbook.sheets[si], sel_range) {
        if state.protected {
            status = Some("Sheet is protected".into());
        } else {
            state.push_undo();
            let delim = state.ttc_dlg.delimiter_str();
            let fixed = state.ttc_dlg.fixed_widths();
            let consec = state.ttc_dlg.treat_consecutive;
            let cols = split_text_to_columns(
                &mut state.workbook.sheets[si],
                sc0,
                sr0,
                sr1,
                &delim,
                fixed.as_deref(),
                consec,
            );
            state.sync_draft();
            status = Some(format!("Text to Columns split into {cols} column(s)"));
        }
    }
    if state.remove_dupes_dlg.open && show_remove_duplicates_dialog(ctx, pal, &mut state.remove_dupes_dlg, &state.workbook.sheets[si], sel_range) {
        if state.protected {
            status = Some("Sheet is protected".into());
        } else {
            state.push_undo();
            let key_cols = state.remove_dupes_dlg.key_cols(sc0);
            let removed = dt_remove_duplicates(
                &mut state.workbook.sheets[si],
                sel_range,
                &key_cols,
                state.remove_dupes_dlg.has_header,
            );
            state.sync_draft();
            status = Some(format!("Removed {removed} duplicate row(s)"));
        }
    }
    if state.consolidate_dlg.open && show_consolidate_dialog(ctx, pal, &mut state.consolidate_dlg, &state.workbook, si) {
        if state.protected {
            status = Some("Sheet is protected".into());
        } else {
            let sources = state.consolidate_dlg.parsed_sources(&state.workbook, si);
            if sources.is_empty() {
                status = Some("Consolidate: enter at least one valid source range".into());
            } else {
                state.push_undo();
                match consolidate_ranges(
                    &mut state.workbook,
                    &sources,
                    si,
                    sr0,
                    sc0,
                    state.consolidate_dlg.agg,
                    state.consolidate_dlg.use_headers,
                ) {
                    Ok(n) => {
                        state.sync_draft();
                        status = Some(format!("Consolidated {n} row(s) from {} range(s)", sources.len()));
                    }
                    Err(e) => status = Some(format!("Consolidate error: {e}")),
                }
            }
        }
    }
    if state.scenario_dlg.open
        && let Some(act) = show_scenario_manager_dialog(ctx, pal, &mut state.scenario_dlg, &state.workbook.sheets[si])
    {
        if state.protected {
            status = Some("Sheet is protected".into());
        } else {
            state.push_undo();
            match act {
                ScenarioAction::Show(idx) => {
                    if let Some(scn) = state.workbook.sheets[si].scenarios.get(idx).cloned() {
                        let n = bharat_calc::apply_scenario(&mut state.workbook.sheets[si], &scn);
                        state.sync_draft();
                        status = Some(format!("Applied scenario \"{}\" ({n} cell(s))", scn.name));
                    }
                }
                ScenarioAction::Add(scn) => {
                    let name = scn.name.clone();
                    state.workbook.sheets[si].scenarios.push(scn);
                    status = Some(format!("Saved scenario \"{name}\""));
                }
                ScenarioAction::Update(idx, scn) => {
                    if let Some(slot) = state.workbook.sheets[si].scenarios.get_mut(idx) {
                        let name = scn.name.clone();
                        *slot = scn;
                        status = Some(format!("Updated scenario \"{name}\""));
                    }
                }
                ScenarioAction::Delete(idx) => {
                    if idx < state.workbook.sheets[si].scenarios.len() {
                        let name = state.workbook.sheets[si].scenarios.remove(idx).name;
                        status = Some(format!("Deleted scenario \"{name}\""));
                    }
                }
            }
        }
    }
    if state.data_table_dlg.open && show_data_table_dialog(ctx, pal, &mut state.data_table_dlg) {
        if state.protected {
            status = Some("Sheet is protected".into());
        } else {
            let ri = state.data_table_dlg.row_input_ref();
            let ci = state.data_table_dlg.col_input_ref();
            match (ri, ci) {
                (Some(r_in), Some(c_in)) if sr1 > sr0 && sc1 > sc0 => {
                    let row_vals: Vec<f64> = ((sc0 + 1)..=sc1)
                        .filter_map(|cc| eval_workbook_cell(&state.workbook, si, sr0, cc).ok())
                        .collect();
                    let col_vals: Vec<f64> = ((sr0 + 1)..=sr1)
                        .filter_map(|rr| eval_workbook_cell(&state.workbook, si, rr, sc0).ok())
                        .collect();
                    let grid = compute_data_table_2var(&state.workbook, si, (sr0, sc0), r_in, c_in, &row_vals, &col_vals);
                    state.push_undo();
                    for (dr, rvec) in grid.iter().enumerate() {
                        for (dc, cell_res) in rvec.iter().enumerate() {
                            let txt = match cell_res {
                                Ok(v) => format_math_result(*v),
                                Err(e) => e.clone(),
                            };
                            state.workbook.sheets[si].set_raw(sr0 + 1 + dr, sc0 + 1 + dc, txt);
                        }
                    }
                    state.sync_draft();
                    status = Some(format!("Computed 2-variable Data Table ({}×{})", grid.len(), row_vals.len()));
                }
                (None, Some(c_in)) if sr1 > sr0 && sc1 > sc0 => {
                    let col_vals: Vec<f64> = ((sr0 + 1)..=sr1)
                        .map(|rr| eval_workbook_cell(&state.workbook, si, rr, sc0).unwrap_or(0.0))
                        .collect();
                    let res = compute_data_table_1var(&state.workbook, si, (sr0, sc0 + 1), None, Some(c_in), &col_vals);
                    state.push_undo();
                    for (dr, cell_res) in res.iter().enumerate() {
                        let txt = match cell_res {
                            Ok(v) => format_math_result(*v),
                            Err(e) => e.clone(),
                        };
                        state.workbook.sheets[si].set_raw(sr0 + 1 + dr, sc0 + 1, txt);
                    }
                    state.sync_draft();
                    status = Some(format!("Computed 1-variable column Data Table ({} row(s))", res.len()));
                }
                (Some(r_in), None) if sr1 > sr0 && sc1 > sc0 => {
                    let row_vals: Vec<f64> = ((sc0 + 1)..=sc1)
                        .map(|cc| eval_workbook_cell(&state.workbook, si, sr0, cc).unwrap_or(0.0))
                        .collect();
                    let res = compute_data_table_1var(&state.workbook, si, (sr0 + 1, sc0), Some(r_in), None, &row_vals);
                    state.push_undo();
                    for (dc, cell_res) in res.iter().enumerate() {
                        let txt = match cell_res {
                            Ok(v) => format_math_result(*v),
                            Err(e) => e.clone(),
                        };
                        state.workbook.sheets[si].set_raw(sr0 + 1, sc0 + 1 + dc, txt);
                    }
                    state.sync_draft();
                    status = Some(format!("Computed 1-variable row Data Table ({} col(s))", res.len()));
                }
                _ => status = Some("Select a table range with formula & input headers and specify Row/Column input cell".into()),
            }
        }
    }
    if state.forecast_dlg.open && show_forecast_sheet_dialog(ctx, pal, &mut state.forecast_dlg, sel_range) {
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        let val_c = if sc1 > sc0 { sc1 } else { sc0 };
        let start_r = if eval_workbook_cell(&state.workbook, si, sr0, val_c).is_ok() { sr0 } else { sr0 + 1 };
        for rr in start_r..=sr1 {
            if let Ok(y) = eval_workbook_cell(&state.workbook, si, rr, val_c) {
                let x = if sc1 > sc0 {
                    eval_workbook_cell(&state.workbook, si, rr, sc0).unwrap_or((xs.len() + 1) as f64)
                } else {
                    (xs.len() + 1) as f64
                };
                xs.push(x);
                ys.push(y);
            }
        }
        if ys.len() < 2 {
            status = Some("Forecast Sheet requires at least 2 numeric data points in selection".into());
        } else {
            let z = state.forecast_dlg.confidence_z();
            let horizon = state.forecast_dlg.horizon.clamp(1, 30);
            let fc = forecast_series(&xs, &ys, horizon, z);
            if !state.forecast_dlg.insert_rows {
                if let (Some((f0, _, _)), Some((fn_, lo_n, hi_n))) = (fc.first(), fc.last()) {
                    status = Some(format!(
                        "Forecast summary ({horizon} period(s), {}% CI): {} → {} [{}..{}] (no rows inserted)",
                        state.forecast_dlg.confidence_pct,
                        format_math_result(*f0),
                        format_math_result(*fn_),
                        format_math_result(*lo_n),
                        format_math_result(*hi_n),
                    ));
                } else {
                    status = Some("Forecast computed (no rows inserted)".into());
                }
            } else {
                let name = state.unique_sheet_name("Forecast");
                state.push_undo();
                let mut fs = Sheet::new(&name);
                fs.set_raw(0, 0, "Period");
                fs.set_raw(0, 1, "Actual");
                fs.set_raw(0, 2, "Forecast");
                fs.set_raw(0, 3, "Lower Bound");
                fs.set_raw(0, 4, "Upper Bound");
                for cc in 0..5 {
                    fs.set_style(0, cc, CellStyle { bold: true, ..Default::default() });
                }
                for (i, (x, y)) in xs.iter().zip(ys.iter()).enumerate() {
                    fs.set_raw(i + 1, 0, format_math_result(*x));
                    fs.set_raw(i + 1, 1, format_math_result(*y));
                }
                let last_x = *xs.last().unwrap_or(&0.0);
                let step = if xs.len() >= 2 { (xs[xs.len() - 1] - xs[xs.len() - 2]).abs().max(1e-6) } else { 1.0 };
                for (j, (f, lo, hi)) in fc.iter().enumerate() {
                    let rr = ys.len() + 1 + j;
                    fs.set_raw(rr, 0, format_math_result(last_x + step * (j + 1) as f64));
                    fs.set_raw(rr, 2, format_math_result(*f));
                    fs.set_raw(rr, 3, format_math_result(*lo));
                    fs.set_raw(rr, 4, format_math_result(*hi));
                }
                if state.forecast_dlg.insert_chart {
                    fs.charts.push(CalcChartDef {
                        title: "Forecast".into(),
                        range: ((0, 0), (ys.len() + fc.len(), 4)),
                        kind: CalcChartType::Line,
                        show_legend: true,
                        show_gridlines: true,
                        x_pos: 360.0,
                        y_pos: 160.0,
                        width: 440.0,
                        height: 270.0,
                        ..Default::default()
                    });
                }
                state.workbook.sheets.push(fs);
                let idx = state.workbook.sheets.len() - 1;
                state.switch_sheet(idx);
                status = Some(format!("Created Forecast sheet \"{name}\" ({horizon} period(s))"));
            }
        }
    }
    if state.subtotal_dlg.open {
        let sub_rng = if sr0 == sr1 && sc0 == sc1 {
            let mr = state.workbook.sheets[si].cells.keys().map(|(rr, _)| *rr).max().unwrap_or(1);
            let mc = state.workbook.sheets[si].cells.keys().map(|(_, cc)| *cc).max().unwrap_or(1);
            ((0, 0), (mr, mc))
        } else {
            sel_range
        };
        if show_subtotal_dialog(ctx, pal, &mut state.subtotal_dlg, &state.workbook.sheets[si], sub_rng) {
            if state.protected {
                status = Some("Sheet is protected".into());
            } else {
                let vcols = state.subtotal_dlg.selected_value_cols(sub_rng.0.1);
                let group_col = sub_rng.0.1 + state.subtotal_dlg.group_col_offset;
                if vcols.is_empty() {
                    status = Some("Subtotal: select at least one value column".into());
                } else {
                    state.push_undo();
                    let inserted = apply_subtotals(
                        &mut state.workbook.sheets[si],
                        sub_rng,
                        group_col,
                        &vcols,
                        state.subtotal_dlg.agg,
                        state.subtotal_dlg.has_header,
                    );
                    state.cached_filter_rows = None;
                    state.sync_draft();
                    status = Some(format!("Inserted {inserted} subtotal row(s) with outline groups"));
                }
            }
        }
    }
    if state.sparkline_dlg.open && let Some(sp) = show_sparkline_dialog(ctx, pal, &mut state.sparkline_dlg) {
        if state.protected {
            status = Some("Sheet is protected".into());
        } else {
            state.push_undo();
            let dest = sp.dest;
            state.workbook.sheets[si].sparklines.retain(|existing| existing.dest != dest);
            state.workbook.sheets[si].sparklines.push(sp);
            status = Some(format!("Inserted sparkline at {}{}", col_label(dest.1), dest.0 + 1));
        }
    }
    if state.slicer_dlg.open {
        let tbl_rng = state.workbook.sheets[si].auto_filter.unwrap_or_else(|| {
            let mr = state.workbook.sheets[si].cells.keys().map(|(rr, _)| *rr).max().unwrap_or(1);
            let mc = state.workbook.sheets[si].cells.keys().map(|(_, cc)| *cc).max().unwrap_or(1);
            ((0, 0), (mr, mc))
        });
        if let Some(sl) = show_slicer_dialog(ctx, pal, &mut state.slicer_dlg, &state.workbook.sheets[si], tbl_rng) {
            state.push_undo();
            let title = sl.title.clone();
            if state.workbook.sheets[si].auto_filter.is_none() {
                state.workbook.sheets[si].auto_filter = Some(tbl_rng);
            }
            state.workbook.sheets[si].slicers.push(sl);
            status = Some(format!("Inserted slicer \"{title}\""));
        }
    }

    // Insert Function Wizard (`Shift+F3` / Formulas › Insert Function / `fx` button).
    if state.function_wizard.open
        && let Some(fn_name) = show_function_wizard_dialog(ctx, pal, &mut state.function_wizard)
    {
        if state.protected {
            status = Some("Sheet is protected".into());
        } else {
            let expr = format!("={fn_name}(");
            state.formula_draft = expr.clone();
            state.inline_draft = expr;
            state.editing_inline = true;
            state.focus_inline = true;
            state.move_caret_end = true;
            status = Some(format!("Editing formula ={fn_name}(…)"));
        }
    }

    // Batch 5: Page Setup dialog & live Print Preview.
    if state.print_ui.page_setup_open
        && let Some(m) = show_page_setup_dialog(ctx, pal, &mut state.print_ui, &mut state.workbook, si, sel_range)
    {
        status = Some(m);
    }
    if state.print_ui.preview_open && show_print_preview(ctx, pal, &mut state.print_ui, &state.workbook, si) {
        status = state.save_as_dialog("pdf", ctx);
    }

    // VBA Macros: `Alt+F8` Macros Dialog & `Alt+F11` Visual Basic Editor.
    if state.vba_ui.macros_open {
        let mut undo_snap = None;
        let m = show_macros_dialog(ctx, pal, &mut state.vba_ui, &mut state.workbook, sel_range, &mut undo_snap);
        if let Some(prev) = undo_snap {
            state.push_undo_snapshot(prev);
        }
        if let Some(m) = m {
            state.bump_rev();
            state.sync_draft();
            status = Some(m);
        }
    }
    if state.vba_ui.ide_open {
        let mut undo_snap = None;
        let m = show_vba_ide(ctx, pal, &mut state.vba_ui, &mut state.workbook, sel_range, &mut undo_snap);
        if let Some(prev) = undo_snap {
            state.push_undo_snapshot(prev);
        }
        if let Some(m) = m {
            state.bump_rev();
            state.sync_draft();
            status = Some(m);
        }
    }

    // Go To (`Ctrl+G` / `F5`) & Excel Keyboard Shortcuts Cheat Sheet (`F1` / `Ctrl+/`).
    if state.go_to_open
        && let Some(m) = show_go_to_dialog(ctx, state)
    {
        status = Some(m);
    }
    if state.shortcuts_open {
        show_shortcuts_dialog(ctx, pal, &mut state.shortcuts_open);
    }
    if let Some(idx) = state.pending_delete_sheet {
        if idx >= state.workbook.sheets.len() || state.workbook.sheets.len() <= 1 {
            state.pending_delete_sheet = None;
        } else {
            let sname = state.workbook.sheets[idx].name.clone();
            let cell_cnt = state.workbook.sheets[idx].cells.len();
            let mut confirm = false;
            let mut cancel = false;
            let mut open = true;
            egui::Window::new("Delete Worksheet?")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(format!(
                        "Sheet \"{sname}\" contains {cell_cnt} non-empty cell(s). Delete it?"
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(egui::RichText::new("Delete").color(pal.danger)).clicked() {
                            confirm = true;
                        }
                        if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                            cancel = true;
                        }
                    });
                });
            if confirm {
                state.push_undo();
                let removed = state.workbook.sheets.remove(idx).name;
                state.workbook.active_sheet = state
                    .workbook
                    .active_sheet
                    .min(state.workbook.sheets.len().saturating_sub(1));
                if state.renaming_sheet == Some(idx) {
                    state.renaming_sheet = None;
                    state.focus_rename = false;
                }
                state.sheet_views.clear();
                state.col_filter_popup.open = false;
                state.col_filter_popup.just_opened = false;
                state.editing_inline = false;
                state.point_active = false;
                state.point_dragging = false;
                state.cached_filter_rows = None;
                state.pending_delete_sheet = None;
                state.sync_draft();
                status = Some(format!("Deleted sheet \"{removed}\""));
            } else if cancel || !open {
                state.pending_delete_sheet = None;
            }
        }
    }

    status
}

#[cfg(test)]
mod shortcut_tests {
    use super::*;

    #[test]
    fn go_to_parses_max_cell_and_range() {
        let mut st = CalcState::default();
        st.go_to_draft = "XFD1048576".into();
        assert!(st.apply_go_to().is_ok());
        assert_eq!(st.sel, (GRID_ROWS - 1, GRID_COLS - 1));
        assert!(st.pending_scroll_sel);

        st.go_to_draft = "B2:D5".into();
        assert!(st.apply_go_to().is_ok());
        assert_eq!(st.sel, (1, 1));
        assert_eq!(st.sel_end, (4, 3));

        st.go_to_draft = "INVALID!".into();
        assert!(st.apply_go_to().is_err());
    }

    #[test]
    fn ctrl_enter_fills_and_shifts_formulas() {
        let mut st = CalcState::default();
        st.sel = (1, 2);
        st.sel_end = (3, 2);
        let msg = st.fill_selection_value("=A2+B2".into());
        assert!(msg.is_some());
        assert_eq!(st.workbook.active().get_raw(1, 2), "=A2+B2");
        assert_eq!(st.workbook.active().get_raw(2, 2), "=A3+B3");
        assert_eq!(st.workbook.active().get_raw(3, 2), "=A4+B4");
    }

    #[test]
    fn ist_datetime_produces_valid_calendar_date() {
        let (d, m, y, hh, mm) = current_ist_datetime();
        assert!((1..=31).contains(&d));
        assert!((1..=12).contains(&m));
        assert!(y >= 2025);
        assert!(hh < 24 && mm < 60);
    }

    #[test]
    fn ctrl_a_selects_region_then_full_sheet_without_jumping() {
        let mut st = CalcState::default();
        // Empty sheet -> full worksheet immediately, no scroll jump!
        st.select_all_smart();
        assert_eq!(st.sel, (0, 0));
        assert_eq!(st.sel_end, (GRID_ROWS - 1, GRID_COLS - 1));
        assert!(st.suppress_scroll_sel);

        // Populated block A1:B3 -> first Ctrl+A selects block, second selects full sheet!
        st.sel = (0, 0);
        st.sel_end = (0, 0);
        st.workbook.active_mut().set_raw(0, 0, "Item");
        st.workbook.active_mut().set_raw(0, 1, "Qty");
        st.workbook.active_mut().set_raw(1, 0, "Pen");
        st.workbook.active_mut().set_raw(1, 1, "5");
        st.workbook.active_mut().set_raw(2, 0, "Book");
        st.workbook.active_mut().set_raw(2, 1, "2");
        st.suppress_scroll_sel = false;

        st.select_all_smart();
        assert_eq!(st.sel_rect(), (0, 0, 2, 1));
        assert!(st.suppress_scroll_sel);

        st.select_all_smart();
        assert_eq!(st.sel_rect(), (0, 0, GRID_ROWS - 1, GRID_COLS - 1));
        assert!(st.suppress_scroll_sel);
    }
}
