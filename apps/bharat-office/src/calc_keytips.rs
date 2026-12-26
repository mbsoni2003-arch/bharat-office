//! Authentic Microsoft Excel sequential Ribbon **KeyTips** (`Alt` / `F10`, e.g. `Alt+H, O, I`,
//! `Alt+H, K`, `Alt+H, B, A`, `Alt+A, T`, `Alt+W, V, G`) for **Bharat Calc**.
//!
//! Architecture cleanly follows GridCraft's `crates/ui-egui/src/keytips.rs` (MIT OR Apache-2.0):
//! - Tap **Left Alt** alone (or press **`F10`**) → activates KeyTip root (`prefix = Some("")`),
//!   displaying black badges over `File` (`F`) and every tab (`H`, `N`, `P`, `M`, `A`, `R`, `W`, `L`).
//! - Hold **Alt** + type sequence (e.g. `Alt+H`, `O`, `I`) OR tap **Alt**, then `H`, `O`, `I` — both work!
//! - Press **`Esc`** to pop one level (`HO` → `H` → root → off); clicking, scrolling, or losing focus cancels.
//! - Consumes handled key and paired `Text` events BEFORE the grid or cell editors see them.

use std::collections::HashSet;

use bharat_design::Palette;
use egui::{Align2, Color32, Context, CornerRadius, Event, FontId, Key, Modifiers, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};

use crate::calc_ribbon::CalcTab;

/// Action emitted when a sequential Excel KeyTip resolves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KtAction {
    Tab(CalcTab),
    // File
    FileNew,
    FileOpen,
    FileSaveXlsx,
    FileExportPdf,
    FileCloseSheet,
    // Home: Clipboard
    Paste,
    PasteValues,
    PasteSpecial,
    Cut,
    Copy,
    FormatPainter,
    // Home: Font & Alignment
    ToggleBold,
    ToggleItalic,
    ToggleUnderline,
    ToggleStrike,
    FormatCellsFont,
    FormatCellsNumber,
    FormatCellsBorder,
    FormatCellsAlignment,
    FormatCellsFill,
    FormatCells,
    AlignLeft,
    AlignCenter,
    AlignRight,
    WrapText,
    MergeCenter,
    Unmerge,
    // Home: Borders
    BorderAll,
    BorderOutside,
    BorderNone,
    // Home: Number Styles
    FormatGeneral,
    CommaStyle,
    PercentStyle,
    CurrencyInr,
    CurrencyUsd,
    ScientificStyle,
    // Home: Styles
    FormatTable,
    CondRules,
    // Home: Cells & Format (`Alt+H, O, ...`, `Alt+H, I, ...`, `Alt+H, D, ...`)
    AutoFitColWidth,
    AutoFitRowHeight,
    ResetColWidth,
    InsertRow,
    InsertCol,
    InsertSheet,
    DeleteRow,
    DeleteCol,
    DeleteSheet,
    // Home: Editing
    AutoSum,
    FillDown,
    FillRight,
    FillLeft,
    FillUp,
    ClearContents,
    ClearFormats,
    ClearAll,
    SortAsc,
    SortDesc,
    MultiSort,
    ToggleFilter,
    ClearFilter,
    OpenFind,
    OpenFindReplace,
    OpenGoTo,
    // Insert
    OpenPivot,
    OpenNewChart,
    QuickChart,
    // Page Layout
    ToggleOrientation,
    SetPaperA4,
    SetMarginsNarrow,
    OpenPageSetup,
    OpenPrintPreview,
    // Formulas
    ToggleShowFormulas,
    ToggleTraceFormulas,
    RecalcNow,
    InsertFunction,
    // Data
    RemoveDuplicates,
    TextToColumns,
    FlashFill,
    OpenConsolidate,
    OpenScenarioManager,
    OpenDataTable,
    OpenForecastSheet,
    OpenSubtotal,
    OpenValidation,
    OpenGoalSeek,
    GetDataCsv,
    GetDataJson,
    GroupRows,
    UngroupRows,
    // Review
    OpenReviewNote,
    ToggleProtect,
    // View
    ToggleGridlines,
    ToggleFormulaBar,
    ToggleHeadings,
    ToggleFreezeTopRow,
    ToggleFreezeFirstCol,
    UnfreezePanes,
    TogglePageBreakPreview,
    ToggleRtl,
    Zoom100,
    ZoomIn,
    ZoomOut,
    // Automate / Developer
    OpenVbaIde,
    OpenMacros,
    ToggleRecordMacro,
}

#[derive(Clone, Copy, Debug)]
enum Entry {
    Tab(CalcTab),
    Continue,
    Finish(KtAction),
}

struct KtSpec {
    seq: &'static str,
    label: &'static str,
    entry: Entry,
}

/// Authentic Microsoft Excel sequential Ribbon KeyTips (mirrors GridCraft `keytips.json` + legacy aliases).
const TABLE: &[KtSpec] = &[
    // --- Root Tabs ---
    KtSpec { seq: "F", label: "File", entry: Entry::Continue },
    KtSpec { seq: "H", label: "Home", entry: Entry::Tab(CalcTab::Home) },
    KtSpec { seq: "N", label: "Insert", entry: Entry::Tab(CalcTab::Insert) },
    KtSpec { seq: "P", label: "Page Layout", entry: Entry::Tab(CalcTab::PageLayout) },
    KtSpec { seq: "M", label: "Formulas", entry: Entry::Tab(CalcTab::Formulas) },
    KtSpec { seq: "A", label: "Data", entry: Entry::Tab(CalcTab::Data) },
    KtSpec { seq: "R", label: "Review", entry: Entry::Tab(CalcTab::Review) },
    KtSpec { seq: "W", label: "View", entry: Entry::Tab(CalcTab::View) },
    KtSpec { seq: "L", label: "Automate", entry: Entry::Tab(CalcTab::Automate) },
    // Legacy Excel 2003 prefixes (e.g. Alt+O, C, W / Alt+E, A, A)
    KtSpec { seq: "O", label: "Format (legacy)", entry: Entry::Continue },
    KtSpec { seq: "E", label: "Edit (legacy)", entry: Entry::Continue },
    // --- File (`Alt+F, ...`) ---
    KtSpec { seq: "FN", label: "New Book1", entry: Entry::Finish(KtAction::FileNew) },
    KtSpec { seq: "FO", label: "Open…", entry: Entry::Finish(KtAction::FileOpen) },
    KtSpec { seq: "FS", label: "Save .xlsx", entry: Entry::Finish(KtAction::FileSaveXlsx) },
    KtSpec { seq: "FA", label: "Save As .xlsx", entry: Entry::Finish(KtAction::FileSaveXlsx) },
    KtSpec { seq: "FP", label: "Print / PDF", entry: Entry::Finish(KtAction::FileExportPdf) },
    KtSpec { seq: "FEA", label: "Export PDF", entry: Entry::Finish(KtAction::FileExportPdf) },
    KtSpec { seq: "FC", label: "Close Sheet", entry: Entry::Finish(KtAction::FileCloseSheet) },
    // --- Home: Clipboard (`Alt+H, V / C / X / F P`) ---
    KtSpec { seq: "HV", label: "Paste…", entry: Entry::Continue },
    KtSpec { seq: "HVP", label: "Paste", entry: Entry::Finish(KtAction::Paste) },
    KtSpec { seq: "HVV", label: "Paste Values", entry: Entry::Finish(KtAction::PasteValues) },
    KtSpec { seq: "HVS", label: "Paste Special…", entry: Entry::Finish(KtAction::PasteSpecial) },
    KtSpec { seq: "HC", label: "Copy", entry: Entry::Finish(KtAction::Copy) },
    KtSpec { seq: "HX", label: "Cut", entry: Entry::Finish(KtAction::Cut) },
    KtSpec { seq: "HFP", label: "Format Painter", entry: Entry::Finish(KtAction::FormatPainter) },
    // --- Home: Font (`Alt+H, 1/2/3/F...`) ---
    KtSpec { seq: "H1", label: "Bold", entry: Entry::Finish(KtAction::ToggleBold) },
    KtSpec { seq: "H2", label: "Italic", entry: Entry::Finish(KtAction::ToggleItalic) },
    KtSpec { seq: "H3", label: "Underline", entry: Entry::Finish(KtAction::ToggleUnderline) },
    KtSpec { seq: "H4", label: "Strikethrough", entry: Entry::Finish(KtAction::ToggleStrike) },
    KtSpec { seq: "HF", label: "Font / Fill / Find…", entry: Entry::Continue },
    KtSpec { seq: "HFF", label: "Font…", entry: Entry::Finish(KtAction::FormatCellsFont) },
    KtSpec { seq: "HFS", label: "Font Size…", entry: Entry::Finish(KtAction::FormatCellsFont) },
    KtSpec { seq: "HFN", label: "Format Cells…", entry: Entry::Finish(KtAction::FormatCells) },
    KtSpec { seq: "HFM", label: "Format Cells…", entry: Entry::Finish(KtAction::FormatCells) },
    KtSpec { seq: "HH", label: "Fill Color…", entry: Entry::Finish(KtAction::FormatCellsFill) },
    KtSpec { seq: "HFC", label: "Font Color…", entry: Entry::Finish(KtAction::FormatCellsFont) },
    KtSpec { seq: "HFA", label: "Alignment…", entry: Entry::Finish(KtAction::FormatCellsAlignment) },
    // --- Home: Borders (`Alt+H, B, ...`) ---
    KtSpec { seq: "HB", label: "Borders…", entry: Entry::Continue },
    KtSpec { seq: "HBA", label: "All Borders", entry: Entry::Finish(KtAction::BorderAll) },
    KtSpec { seq: "HBO", label: "Outside Borders", entry: Entry::Finish(KtAction::BorderOutside) },
    KtSpec { seq: "HBS", label: "Outside Borders", entry: Entry::Finish(KtAction::BorderOutside) },
    KtSpec { seq: "HBN", label: "No Border", entry: Entry::Finish(KtAction::BorderNone) },
    KtSpec { seq: "HBM", label: "More Borders…", entry: Entry::Finish(KtAction::FormatCellsBorder) },
    // --- Home: Alignment (`Alt+H, A / W / M`) ---
    KtSpec { seq: "HA", label: "Align / Accounting", entry: Entry::Continue },
    KtSpec { seq: "HAL", label: "Align Left", entry: Entry::Finish(KtAction::AlignLeft) },
    KtSpec { seq: "HAC", label: "Align Center", entry: Entry::Finish(KtAction::AlignCenter) },
    KtSpec { seq: "HAR", label: "Align Right", entry: Entry::Finish(KtAction::AlignRight) },
    KtSpec { seq: "HAN", label: "Accounting ₹ INR", entry: Entry::Finish(KtAction::CurrencyInr) },
    KtSpec { seq: "HW", label: "Wrap Text", entry: Entry::Finish(KtAction::WrapText) },
    KtSpec { seq: "HM", label: "Merge…", entry: Entry::Continue },
    KtSpec { seq: "HMC", label: "Merge & Center", entry: Entry::Finish(KtAction::MergeCenter) },
    KtSpec { seq: "HMU", label: "Unmerge Cells", entry: Entry::Finish(KtAction::Unmerge) },
    // --- Home: Number Format (`Alt+H, K / P / N`) ---
    KtSpec { seq: "HK", label: "Comma Style (0.00)", entry: Entry::Finish(KtAction::CommaStyle) },
    KtSpec { seq: "HP", label: "Percent Style (%)", entry: Entry::Finish(KtAction::PercentStyle) },
    KtSpec { seq: "HN", label: "Number Format…", entry: Entry::Continue },
    KtSpec { seq: "HNM", label: "More Number Formats…", entry: Entry::Finish(KtAction::FormatCellsNumber) },
    KtSpec { seq: "HNG", label: "General Format", entry: Entry::Finish(KtAction::FormatGeneral) },
    KtSpec { seq: "HNC", label: "Currency ₹ INR", entry: Entry::Finish(KtAction::CurrencyInr) },
    KtSpec { seq: "HND", label: "Currency $ USD", entry: Entry::Finish(KtAction::CurrencyUsd) },
    KtSpec { seq: "HNS", label: "Scientific", entry: Entry::Finish(KtAction::ScientificStyle) },
    // --- Home: Styles (`Alt+H, T / L`) ---
    KtSpec { seq: "HT", label: "Format as Table…", entry: Entry::Finish(KtAction::FormatTable) },
    KtSpec { seq: "HL", label: "Conditional Formatting…", entry: Entry::Finish(KtAction::CondRules) },
    // --- Home: Format Cells/Size (`Alt+H, O, ...`) ---
    KtSpec { seq: "HO", label: "Format Size…", entry: Entry::Continue },
    KtSpec { seq: "HOI", label: "AutoFit Column Width", entry: Entry::Finish(KtAction::AutoFitColWidth) },
    KtSpec { seq: "HOA", label: "AutoFit Row Height", entry: Entry::Finish(KtAction::AutoFitRowHeight) },
    KtSpec { seq: "HOW", label: "AutoFit Column Width", entry: Entry::Finish(KtAction::AutoFitColWidth) },
    KtSpec { seq: "HOH", label: "AutoFit Row Height", entry: Entry::Finish(KtAction::AutoFitRowHeight) },
    KtSpec { seq: "HOD", label: "Reset Column Width", entry: Entry::Finish(KtAction::ResetColWidth) },
    KtSpec { seq: "HOE", label: "Format Cells…", entry: Entry::Finish(KtAction::FormatCells) },
    // --- Home: Insert / Delete (`Alt+H, I / D`) ---
    KtSpec { seq: "HI", label: "Insert…", entry: Entry::Continue },
    KtSpec { seq: "HIR", label: "Insert Rows", entry: Entry::Finish(KtAction::InsertRow) },
    KtSpec { seq: "HIC", label: "Insert Columns", entry: Entry::Finish(KtAction::InsertCol) },
    KtSpec { seq: "HIS", label: "Insert Sheet", entry: Entry::Finish(KtAction::InsertSheet) },
    KtSpec { seq: "HD", label: "Delete…", entry: Entry::Continue },
    KtSpec { seq: "HDR", label: "Delete Rows", entry: Entry::Finish(KtAction::DeleteRow) },
    KtSpec { seq: "HDC", label: "Delete Columns", entry: Entry::Finish(KtAction::DeleteCol) },
    KtSpec { seq: "HDS", label: "Delete Sheet", entry: Entry::Finish(KtAction::DeleteSheet) },
    KtSpec { seq: "HDD", label: "Delete Row", entry: Entry::Finish(KtAction::DeleteRow) },
    // --- Home: Editing (`Alt+H, U / E / F I / F D / S`) ---
    KtSpec { seq: "HU", label: "AutoSum…", entry: Entry::Continue },
    KtSpec { seq: "HUS", label: "Sum", entry: Entry::Finish(KtAction::AutoSum) },
    KtSpec { seq: "HUI", label: "AutoSum", entry: Entry::Finish(KtAction::AutoSum) },
    KtSpec { seq: "HUM", label: "AutoSum", entry: Entry::Finish(KtAction::AutoSum) },
    KtSpec { seq: "HE", label: "Clear…", entry: Entry::Continue },
    KtSpec { seq: "HEA", label: "Clear All", entry: Entry::Finish(KtAction::ClearAll) },
    KtSpec { seq: "HEC", label: "Clear Contents", entry: Entry::Finish(KtAction::ClearContents) },
    KtSpec { seq: "HEF", label: "Clear Formats", entry: Entry::Finish(KtAction::ClearFormats) },
    KtSpec { seq: "HFI", label: "Fill…", entry: Entry::Continue },
    KtSpec { seq: "HFID", label: "Fill Down", entry: Entry::Finish(KtAction::FillDown) },
    KtSpec { seq: "HFIR", label: "Fill Right", entry: Entry::Finish(KtAction::FillRight) },
    KtSpec { seq: "HFIL", label: "Fill Left", entry: Entry::Finish(KtAction::FillLeft) },
    KtSpec { seq: "HFIU", label: "Fill Up", entry: Entry::Finish(KtAction::FillUp) },
    KtSpec { seq: "HFD", label: "Find & Select…", entry: Entry::Continue },
    KtSpec { seq: "HFDF", label: "Find…", entry: Entry::Finish(KtAction::OpenFind) },
    KtSpec { seq: "HFDM", label: "Find…", entry: Entry::Finish(KtAction::OpenFind) },
    KtSpec { seq: "HFDR", label: "Replace…", entry: Entry::Finish(KtAction::OpenFindReplace) },
    KtSpec { seq: "HFDG", label: "Go To…", entry: Entry::Finish(KtAction::OpenGoTo) },
    KtSpec { seq: "HS", label: "Sort & Filter…", entry: Entry::Continue },
    KtSpec { seq: "HSS", label: "Sort A to Z", entry: Entry::Finish(KtAction::SortAsc) },
    KtSpec { seq: "HSO", label: "Sort Z to A", entry: Entry::Finish(KtAction::SortDesc) },
    KtSpec { seq: "HSU", label: "Custom Sort…", entry: Entry::Finish(KtAction::MultiSort) },
    KtSpec { seq: "HSF", label: "Toggle Filter", entry: Entry::Finish(KtAction::ToggleFilter) },
    KtSpec { seq: "HSC", label: "Clear Filters", entry: Entry::Finish(KtAction::ClearFilter) },
    // --- Insert (`Alt+N, ...`) ---
    KtSpec { seq: "NV", label: "PivotTable", entry: Entry::Finish(KtAction::OpenPivot) },
    KtSpec { seq: "NT", label: "Table…", entry: Entry::Finish(KtAction::FormatTable) },
    KtSpec { seq: "NC", label: "Chart Studio…", entry: Entry::Finish(KtAction::OpenNewChart) },
    KtSpec { seq: "NK", label: "Quick Chart", entry: Entry::Finish(KtAction::QuickChart) },
    KtSpec { seq: "NR", label: "Recommended Charts", entry: Entry::Finish(KtAction::OpenNewChart) },
    KtSpec { seq: "NCM", label: "Note (Review)", entry: Entry::Finish(KtAction::OpenReviewNote) },
    // --- Page Layout (`Alt+P, ...`) ---
    KtSpec { seq: "PO", label: "Toggle Orientation", entry: Entry::Finish(KtAction::ToggleOrientation) },
    KtSpec { seq: "PM", label: "Narrow Margins", entry: Entry::Finish(KtAction::SetMarginsNarrow) },
    KtSpec { seq: "PP", label: "Print Preview", entry: Entry::Finish(KtAction::OpenPrintPreview) },
    KtSpec { seq: "PS", label: "Page Setup / Size…", entry: Entry::Continue },
    KtSpec { seq: "PSZ", label: "A4 (India)", entry: Entry::Finish(KtAction::SetPaperA4) },
    KtSpec { seq: "PSP", label: "Page Setup…", entry: Entry::Finish(KtAction::OpenPageSetup) },
    // --- Formulas (`Alt+M, ...`) ---
    KtSpec { seq: "MU", label: "AutoSum", entry: Entry::Finish(KtAction::AutoSum) },
    KtSpec { seq: "MF", label: "Insert Function", entry: Entry::Finish(KtAction::InsertFunction) },
    KtSpec { seq: "MH", label: "Show Formulas", entry: Entry::Finish(KtAction::ToggleShowFormulas) },
    KtSpec { seq: "MP", label: "Highlight Formulas", entry: Entry::Finish(KtAction::ToggleTraceFormulas) },
    KtSpec { seq: "MB", label: "Calculate Now (F9)", entry: Entry::Finish(KtAction::RecalcNow) },
    KtSpec { seq: "MJ", label: "Calculate Sheet (F9)", entry: Entry::Finish(KtAction::RecalcNow) },
    // --- Data (`Alt+A, ...`) ---
    KtSpec { seq: "AT", label: "Filter", entry: Entry::Finish(KtAction::ToggleFilter) },
    KtSpec { seq: "AC", label: "Clear Filters", entry: Entry::Finish(KtAction::ClearFilter) },
    KtSpec { seq: "AS", label: "Sort…", entry: Entry::Continue },
    KtSpec { seq: "ASA", label: "Sort A to Z", entry: Entry::Finish(KtAction::SortAsc) },
    KtSpec { seq: "ASD", label: "Sort Z to A", entry: Entry::Finish(KtAction::SortDesc) },
    KtSpec { seq: "ASS", label: "Custom Sort…", entry: Entry::Finish(KtAction::MultiSort) },
    KtSpec { seq: "AM", label: "Remove Duplicates", entry: Entry::Finish(KtAction::RemoveDuplicates) },
    KtSpec { seq: "AE", label: "Text to Columns", entry: Entry::Finish(KtAction::TextToColumns) },
    KtSpec { seq: "AFF", label: "Flash Fill (Ctrl+E)", entry: Entry::Finish(KtAction::FlashFill) },
    KtSpec { seq: "AN", label: "Consolidate…", entry: Entry::Finish(KtAction::OpenConsolidate) },
    KtSpec { seq: "AV", label: "Data Validation…", entry: Entry::Finish(KtAction::OpenValidation) },
    KtSpec { seq: "AW", label: "What-If Analysis…", entry: Entry::Continue },
    KtSpec { seq: "AWS", label: "Scenario Manager…", entry: Entry::Finish(KtAction::OpenScenarioManager) },
    KtSpec { seq: "AWG", label: "Goal Seek…", entry: Entry::Finish(KtAction::OpenGoalSeek) },
    KtSpec { seq: "AWT", label: "Data Table…", entry: Entry::Finish(KtAction::OpenDataTable) },
    KtSpec { seq: "AFC", label: "Forecast Sheet…", entry: Entry::Finish(KtAction::OpenForecastSheet) },
    KtSpec { seq: "AB", label: "Subtotal…", entry: Entry::Finish(KtAction::OpenSubtotal) },
    KtSpec { seq: "AGG", label: "Group Rows", entry: Entry::Finish(KtAction::GroupRows) },
    KtSpec { seq: "AUU", label: "Ungroup Rows", entry: Entry::Finish(KtAction::UngroupRows) },
    KtSpec { seq: "AP", label: "Get Data…", entry: Entry::Continue },
    KtSpec { seq: "APC", label: "From CSV/TSV…", entry: Entry::Finish(KtAction::GetDataCsv) },
    KtSpec { seq: "APJ", label: "From JSON…", entry: Entry::Finish(KtAction::GetDataJson) },
    KtSpec { seq: "ARA", label: "Refresh All (F9)", entry: Entry::Finish(KtAction::RecalcNow) },
    // --- Review (`Alt+R, ...`) ---
    KtSpec { seq: "RC", label: "Cell Note", entry: Entry::Finish(KtAction::OpenReviewNote) },
    KtSpec { seq: "RS", label: "Protect Sheet", entry: Entry::Finish(KtAction::ToggleProtect) },
    KtSpec { seq: "RP", label: "Protect Sheet", entry: Entry::Finish(KtAction::ToggleProtect) },
    // --- View (`Alt+W, ...`) ---
    KtSpec { seq: "WV", label: "Show / Hide…", entry: Entry::Continue },
    KtSpec { seq: "WVG", label: "Gridlines", entry: Entry::Finish(KtAction::ToggleGridlines) },
    KtSpec { seq: "WVF", label: "Formula Bar", entry: Entry::Finish(KtAction::ToggleFormulaBar) },
    KtSpec { seq: "WVH", label: "Headings", entry: Entry::Finish(KtAction::ToggleHeadings) },
    KtSpec { seq: "WF", label: "Freeze Panes…", entry: Entry::Continue },
    KtSpec { seq: "WFR", label: "Freeze Top Row", entry: Entry::Finish(KtAction::ToggleFreezeTopRow) },
    KtSpec { seq: "WFC", label: "Freeze First Col", entry: Entry::Finish(KtAction::ToggleFreezeFirstCol) },
    KtSpec { seq: "WFF", label: "Unfreeze Panes", entry: Entry::Finish(KtAction::UnfreezePanes) },
    KtSpec { seq: "WI", label: "Page Break Preview", entry: Entry::Finish(KtAction::TogglePageBreakPreview) },
    KtSpec { seq: "WQ", label: "Zoom 100%", entry: Entry::Finish(KtAction::Zoom100) },
    KtSpec { seq: "WZ", label: "Zoom…", entry: Entry::Continue },
    KtSpec { seq: "WZI", label: "Zoom In (+10%)", entry: Entry::Finish(KtAction::ZoomIn) },
    KtSpec { seq: "WZO", label: "Zoom Out (-10%)", entry: Entry::Finish(KtAction::ZoomOut) },
    KtSpec { seq: "WL", label: "Sheet RTL", entry: Entry::Finish(KtAction::ToggleRtl) },
    // --- Automate / Developer (`Alt+L, ...`) ---
    KtSpec { seq: "LV", label: "Visual Basic (Alt+F11)", entry: Entry::Finish(KtAction::OpenVbaIde) },
    KtSpec { seq: "LM", label: "Macros (Alt+F8)", entry: Entry::Finish(KtAction::OpenMacros) },
    KtSpec { seq: "LR", label: "Record Macro", entry: Entry::Finish(KtAction::ToggleRecordMacro) },
    // --- Legacy Excel 2003 aliases (`Alt+O, C, W`, `Alt+E, A, A`, `Alt+E, S`) ---
    KtSpec { seq: "OC", label: "Column…", entry: Entry::Continue },
    KtSpec { seq: "OCW", label: "AutoFit Column Width", entry: Entry::Finish(KtAction::AutoFitColWidth) },
    KtSpec { seq: "OCA", label: "AutoFit Column Width", entry: Entry::Finish(KtAction::AutoFitColWidth) },
    KtSpec { seq: "OR", label: "Row…", entry: Entry::Continue },
    KtSpec { seq: "ORA", label: "AutoFit Row Height", entry: Entry::Finish(KtAction::AutoFitRowHeight) },
    KtSpec { seq: "OE", label: "Format Cells…", entry: Entry::Finish(KtAction::FormatCells) },
    KtSpec { seq: "EA", label: "Clear…", entry: Entry::Continue },
    KtSpec { seq: "EAA", label: "Clear All", entry: Entry::Finish(KtAction::ClearAll) },
    KtSpec { seq: "EAC", label: "Clear Contents", entry: Entry::Finish(KtAction::ClearContents) },
    KtSpec { seq: "ES", label: "Paste Special…", entry: Entry::Finish(KtAction::PasteSpecial) },
    KtSpec { seq: "ED", label: "Delete Row", entry: Entry::Finish(KtAction::DeleteRow) },
    KtSpec { seq: "EF", label: "Find…", entry: Entry::Finish(KtAction::OpenFind) },
    KtSpec { seq: "EG", label: "Go To…", entry: Entry::Finish(KtAction::OpenGoTo) },
];

fn lookup(seq: &str) -> Option<Entry> {
    TABLE.iter().find(|s| s.seq == seq).map(|s| s.entry)
}

fn has_deeper(prefix: &str) -> bool {
    TABLE.iter().any(|s| s.seq.len() > prefix.len() && s.seq.starts_with(prefix))
}

fn next_hints(prefix: &str) -> Vec<(&'static str, &'static str)> {
    let plen = prefix.len();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for spec in TABLE {
        if spec.seq.len() == plen + 1 && spec.seq.starts_with(prefix) {
            let ch = &spec.seq[plen..];
            if seen.insert(ch) {
                out.push((ch, spec.label));
            }
        }
    }
    out
}

fn command_modifier(m: Modifiers) -> bool {
    m.ctrl || m.command || m.mac_cmd
}

/// Pair each key press with an immediately adjacent matching `Event::Text` so consuming the key
/// never leaks the letter into cell editing or the formula bar.
fn text_pairs(events: &[Event]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (i, ev) in events.iter().enumerate() {
        let Event::Key { key, pressed: true, .. } = ev else { continue };
        let kname = key.name();
        if kname.len() != 1 {
            continue;
        }
        if let Some(j) = events.iter().enumerate().find_map(|(j, e2)| {
            if j == i || (j as isize - i as isize).abs() > 2 {
                return None;
            }
            if let Event::Text(t) = e2
                && t.eq_ignore_ascii_case(kname)
                && !out.iter().any(|&(_, used)| used == j)
            {
                Some(j)
            } else {
                None
            }
        }) {
            out.push((i, j));
        }
    }
    out
}

/// Sequential Excel Ribbon KeyTips state machine (ported cleanly from GridCraft).
#[derive(Default)]
pub struct CalcKeyTips {
    prefix: Option<String>,
    alt_armed: bool,
    alt_held: bool,
    held: Vec<Key>,
}

impl CalcKeyTips {
    pub fn prefix(&self) -> Option<&str> {
        self.prefix.as_deref()
    }

    pub fn clear(&mut self) {
        self.prefix = None;
        self.alt_armed = false;
        self.alt_held = false;
        self.held.clear();
    }

    fn toggle(&mut self) {
        self.prefix = if self.prefix.is_some() { None } else { Some(String::new()) };
        self.alt_armed = false;
    }

    fn back(&mut self) {
        if let Some(p) = self.prefix.as_mut() {
            if p.is_empty() {
                self.prefix = None;
            } else {
                p.pop();
            }
        }
    }

    /// Consume only KeyTip events BEFORE cell editors or the grid see them.
    pub fn process(&mut self, ctx: &Context, enabled: bool) -> Vec<KtAction> {
        if !enabled || !ctx.input(|i| i.focused) {
            self.clear();
            return Vec::new();
        }
        let events = ctx.input_mut(|i| std::mem::take(&mut i.events));
        let pairs = text_pairs(&events);
        let mut consumed = HashSet::new();
        let mut actions = Vec::new();

        for (index, event) in events.iter().enumerate() {
            let mut handled = false;
            match event {
                Event::PointerButton { pressed: true, .. }
                | Event::MouseWheel { .. }
                | Event::WindowFocused(false)
                | Event::Ime(_)
                | Event::Copy
                | Event::Cut
                | Event::Paste(_) => self.clear(),
                Event::ModifiersChanged(m) => {
                    if !m.alt {
                        self.alt_held = false;
                    }
                    if command_modifier(*m) {
                        self.clear();
                    } else if m.shift {
                        self.alt_armed = false;
                    }
                }
                Event::Key {
                    key: Key::AltLeft,
                    pressed,
                    repeat,
                    modifiers,
                    ..
                } if !command_modifier(*modifiers) && !modifiers.shift => {
                    self.alt_held = *pressed;
                    if *pressed {
                        if !repeat {
                            self.alt_armed = true;
                        }
                        handled = true;
                    } else if self.alt_armed {
                        self.toggle();
                        handled = true;
                    }
                }
                Event::Key { key, pressed, repeat, modifiers, .. } => {
                    self.alt_armed = false;
                    // Excel allows holding Alt while typing the sequence (`Alt+H`, `O`, `I` or `Alt+H`, `K`)!
                    let alt_letter = modifiers.alt
                        && !modifiers.shift
                        && !command_modifier(*modifiers)
                        && key.name().len() == 1
                        && {
                            let next = format!("{}{}", self.prefix.as_deref().unwrap_or_default(), key.name().to_ascii_uppercase());
                            lookup(&next).is_some() || has_deeper(&next)
                        };
                    if alt_letter && *pressed && self.prefix.is_none() {
                        self.prefix = Some(String::new());
                    }
                    let alt_release = !*pressed && self.held.contains(key);
                    if command_modifier(*modifiers)
                        || (modifiers.alt && !alt_letter && !alt_release)
                    {
                        self.clear();
                    } else if !pressed {
                        handled = self.held.contains(key);
                        self.held.retain(|h| h != key);
                    } else if *repeat && (self.prefix.is_some() || self.held.contains(key)) {
                        handled = true;
                    } else if *key == Key::F10 && modifiers.is_none() {
                        self.toggle();
                        handled = true;
                    } else if self.prefix.is_some() {
                        if matches!(
                            *key,
                            Key::ArrowUp
                                | Key::ArrowDown
                                | Key::ArrowLeft
                                | Key::ArrowRight
                                | Key::Home
                                | Key::End
                                | Key::PageUp
                                | Key::PageDown
                                | Key::Enter
                                | Key::Tab
                        ) {
                            self.prefix = None;
                            handled = false;
                        } else {
                            handled = true;
                            if *key == Key::Escape || *key == Key::Backspace {
                                self.back();
                            } else if key.name().len() == 1 {
                                let next = format!(
                                    "{}{}",
                                    self.prefix.as_deref().unwrap_or_default(),
                                    key.name().to_ascii_uppercase()
                                );
                                match lookup(&next) {
                                    Some(Entry::Tab(tab)) => {
                                        self.prefix = has_deeper(&next).then_some(next);
                                        actions.push(KtAction::Tab(tab));
                                    }
                                    Some(Entry::Continue) => self.prefix = Some(next),
                                    Some(Entry::Finish(act)) => {
                                        actions.push(act);
                                        self.prefix = None;
                                    }
                                    None if has_deeper(&next) => self.prefix = Some(next),
                                    None => {}
                                }
                            }
                        }
                    }
                    if handled && *pressed && !self.held.contains(key) {
                        self.held.push(*key);
                    }
                }
                Event::Text(_) => {
                    self.alt_armed = false;
                    handled = self.prefix.is_some() && !pairs.iter().any(|&(_, ti)| ti == index);
                }
                _ => {}
            }
            if handled {
                consumed.insert(index);
                if let Some(&(_, ti)) = pairs.iter().find(|&&(ki, _)| ki == index) {
                    consumed.insert(ti);
                }
            }
        }

        ctx.input_mut(|i| {
            i.events = events
                .into_iter()
                .enumerate()
                .filter_map(|(i, ev)| (!consumed.contains(&i)).then_some(ev))
                .collect();
        });

        actions
    }
}

/// Paint a crisp Microsoft Excel black KeyTip badge (`H`, `O`, `I`, `K`, …) anchored to `rect`.
pub fn draw_keytip_badge(ui: &Ui, rect: Rect, text: &str) {
    let w = (12.0 + text.len() as f32 * 5.0).max(16.0);
    let badge = Rect::from_center_size(Pos2::new(rect.center().x, rect.max.y - 1.0), Vec2::new(w, 14.0));
    let p = ui.painter();
    p.rect_filled(badge, CornerRadius::same(2), Color32::from_rgb(0x18, 0x18, 0x1B));
    p.rect_stroke(badge, CornerRadius::same(2), Stroke::new(0.8, Color32::from_rgb(0xF8, 0xFA, 0xFC)), StrokeKind::Outside);
    p.text(badge.center(), Align2::CENTER_CENTER, text, FontId::proportional(9.5), Color32::WHITE);
}

/// Live compact KeyTip hint bar displayed under the Ribbon tab strip while a sequence is active.
pub fn show_keytip_hint_bar(ui: &mut Ui, pal: &Palette, prefix: &str) {
    let hints = next_hints(prefix);
    let bg = if pal.is_dark { Color32::from_rgb(0x1E, 0x24, 0x20) } else { Color32::from_rgb(0xEF, 0xF6, 0xF1) };
    egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(0.8, Color32::from_rgb(0x10, 0x7C, 0x41)))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                let crumb = if prefix.is_empty() {
                    "KeyTips: Alt".to_string()
                } else {
                    let chars: Vec<String> = prefix.chars().map(|c| c.to_string()).collect();
                    format!("Alt → {}", chars.join(" → "))
                };
                ui.label(egui::RichText::new(crumb).size(10.5).strong().color(Color32::from_rgb(0x10, 0x7C, 0x41)));
                for (k, lbl) in hints {
                    let (kr, _) = ui.allocate_exact_size(Vec2::new(14.0 + k.len() as f32 * 4.0, 14.0), egui::Sense::hover());
                    ui.painter().rect_filled(kr, CornerRadius::same(2), Color32::from_rgb(0x18, 0x18, 0x1B));
                    ui.painter().text(kr.center(), Align2::CENTER_CENTER, k, FontId::proportional(9.0), Color32::WHITE);
                    ui.label(egui::RichText::new(lbl).size(10.2).color(pal.ink));
                }
                ui.label(egui::RichText::new("  (Esc back)").size(9.6).color(pal.ink_muted));
            });
        });
}

/// KeyTip badge letter for each top-level Bharat Calc tab.
pub fn tab_keytip(tab: CalcTab) -> &'static str {
    match tab {
        CalcTab::Home => "H",
        CalcTab::Insert => "N",
        CalcTab::PageLayout => "P",
        CalcTab::Formulas => "M",
        CalcTab::Data => "A",
        CalcTab::Review => "R",
        CalcTab::View => "W",
        CalcTab::Automate => "L",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keytips_table_supports_hoi_hk_hoa_hba_hmc() {
        assert!(matches!(lookup("H"), Some(Entry::Tab(CalcTab::Home))));
        assert!(has_deeper("H"));
        assert!(has_deeper("HO"));
        assert!(matches!(lookup("HOI"), Some(Entry::Finish(KtAction::AutoFitColWidth))));
        assert!(matches!(lookup("HOA"), Some(Entry::Finish(KtAction::AutoFitRowHeight))));
        assert!(matches!(lookup("HK"), Some(Entry::Finish(KtAction::CommaStyle))));
        assert!(matches!(lookup("HBA"), Some(Entry::Finish(KtAction::BorderAll))));
        assert!(matches!(lookup("HMC"), Some(Entry::Finish(KtAction::MergeCenter))));
        assert!(matches!(lookup("AT"), Some(Entry::Finish(KtAction::ToggleFilter))));
        assert!(matches!(lookup("WVG"), Some(Entry::Finish(KtAction::ToggleGridlines))));
        assert!(matches!(lookup("OCW"), Some(Entry::Finish(KtAction::AutoFitColWidth))));
        assert!(matches!(lookup("LV"), Some(Entry::Finish(KtAction::OpenVbaIde))));
    }

    #[test]
    fn alt_hoi_and_alt_hk_consume_events_and_fire() {
        let ctx = Context::default();
        let mut kt = CalcKeyTips::default();
        let send = |kt: &mut CalcKeyTips, events: Vec<Event>| -> Vec<KtAction> {
            let mut raw = egui::RawInput::default();
            raw.focused = true;
            raw.events = events;
            let mut out = Vec::new();
            let mut full = ctx.run_ui(raw, |ui| {
                out = kt.process(ui.ctx(), true);
                assert!(ui.ctx().input(|i| !i.events.iter().any(|e| matches!(e, Event::Text(_)))));
            });
            full.textures_delta.clear();
            out
        };
        let key_ev = |k: Key, m: Modifiers, txt: &str| -> Vec<Event> {
            vec![
                Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: m },
                Event::Text(txt.to_string()),
                Event::Key { key: k, physical_key: Some(k), pressed: false, repeat: false, modifiers: m },
            ]
        };

        // 1. Alt+H, O, I -> Tab(Home), then AutoFitColWidth!
        let alt = Modifiers { alt: true, ..Default::default() };
        let none = Modifiers::default();
        let a1 = send(&mut kt, key_ev(Key::H, alt, "h"));
        assert_eq!(a1, vec![KtAction::Tab(CalcTab::Home)]);
        assert_eq!(kt.prefix(), Some("H"));
        assert!(send(&mut kt, key_ev(Key::O, none, "o")).is_empty());
        assert_eq!(kt.prefix(), Some("HO"));
        assert_eq!(send(&mut kt, key_ev(Key::I, none, "i")), vec![KtAction::AutoFitColWidth]);
        assert_eq!(kt.prefix(), None);

        // 2. Tap Alt alone -> root -> H -> K -> CommaStyle!
        let tap = vec![
            Event::Key { key: Key::AltLeft, physical_key: Some(Key::AltLeft), pressed: true, repeat: false, modifiers: alt },
            Event::Key { key: Key::AltLeft, physical_key: Some(Key::AltLeft), pressed: false, repeat: false, modifiers: none },
        ];
        assert!(send(&mut kt, tap).is_empty());
        assert_eq!(kt.prefix(), Some(""));
        assert_eq!(send(&mut kt, key_ev(Key::H, none, "h")), vec![KtAction::Tab(CalcTab::Home)]);
        assert_eq!(send(&mut kt, key_ev(Key::K, none, "k")), vec![KtAction::CommaStyle]);
        assert_eq!(kt.prefix(), None);
    }
}
