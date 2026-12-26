//! Sparse spreadsheet model (`Workbook` / `Sheet`), A1 helpers, cell styles, notes,
//! column widths, row heights, merged cells, ₹ formatting, and RFC-4180 CSV I/O.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::data_tools::{ScenarioDef, SlicerDef, SparklineDef, apply_scenario};
use crate::formula::{
    CellVal, eval_cell_content, eval_cell_value, eval_workbook_cell, eval_workbook_cell_content,
    shift_formula_refs,
};

/// Number display format for a spreadsheet cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellFormat {
    #[default]
    General,
    Number,
    /// Indian Rupee (`₹12,34,567.89`) Lakh/Crore format.
    InrCurrency,
    /// US Dollar (`$1,234.56`).
    UsdCurrency,
    Percent,
    Scientific,
    Text,
}

/// Horizontal cell alignment stored per cell in [`Sheet`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalcHAlign {
    #[default]
    Auto,
    Left,
    Center,
    Right,
}

/// Visual formatting properties stored directly on [`Sheet`] (survives Undo/Redo,
/// sheet duplication/reordering, and `.xlsx` export).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub wrap: bool,
    pub border: bool,
    pub fill_rgb: Option<[u8; 3]>,
    pub text_rgb: Option<[u8; 3]>,
    pub align: CalcHAlign,
}

impl CellStyle {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Inclusive merged rectangular region `((r0, c0), (r1, c1))`.
pub type MergeRange = ((usize, usize), (usize, usize));

/// Condition type for a [`CondRule`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CondRuleKind {
    GreaterThan(f64),
    LessThan(f64),
    Between(f64, f64),
    TextContains(String),
    DuplicateValues,
    /// Proportional horizontal bar inside the cell (`RGB`).
    DataBar([u8; 3]),
    /// 3-color heatmap (red -> yellow -> green) across the rule's range.
    ColorScale3,
    /// 3-symbol indicator set (up green / flat yellow / down red).
    IconSet3,
}

/// Conditional formatting rule evaluated live on the grid and exported to `.xlsx`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CondRule {
    pub range: MergeRange,
    pub kind: CondRuleKind,
    pub fill_rgb: Option<[u8; 3]>,
    pub text_rgb: Option<[u8; 3]>,
}

/// Visual preset themes for `Format as Table (Ctrl+T)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableTheme {
    #[default]
    OceanBlue,
    SaffronIndia,
    EmeraldGreen,
    SlateDark,
}

impl TableTheme {
    pub const ALL: [(TableTheme, &'static str); 4] = [
        (TableTheme::OceanBlue, "Ocean Blue"),
        (TableTheme::SaffronIndia, "Saffron India"),
        (TableTheme::EmeraldGreen, "Emerald Green"),
        (TableTheme::SlateDark, "Slate Dark"),
    ];

    /// `(header_fill, header_text, band_fill)` RGB palette.
    pub fn colors(self) -> ([u8; 3], [u8; 3], [u8; 3]) {
        match self {
            TableTheme::OceanBlue => ([0x1D, 0x4E, 0xD8], [0xFF, 0xFF, 0xFF], [0xEF, 0xF6, 0xFF]),
            TableTheme::SaffronIndia => ([0xEA, 0x58, 0x0C], [0xFF, 0xFF, 0xFF], [0xFF, 0xF7, 0xED]),
            TableTheme::EmeraldGreen => ([0x15, 0x80, 0x3D], [0xFF, 0xFF, 0xFF], [0xF0, 0xFD, 0xF4]),
            TableTheme::SlateDark => ([0x33, 0x41, 0x55], [0xFF, 0xFF, 0xFF], [0xF1, 0xF5, 0xF9]),
        }
    }
}

/// Structured table metadata created by `Format as Table (Ctrl+T)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalcTable {
    pub name: String,
    pub range: MergeRange,
    pub has_header: bool,
    pub banded_rows: bool,
    pub theme: TableTheme,
}

/// Rule kinds for Excel-compatible Data Validation (`<dataValidations>`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ValidationKind {
    List(Vec<String>),
    WholeBetween(i64, i64),
    DecimalBetween(f64, f64),
    TextMaxLen(usize),
}

/// Data validation rule attached to a cell range on [`Sheet`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataValidationRule {
    pub range: MergeRange,
    pub kind: ValidationKind,
    pub allow_blank: bool,
    pub prompt: Option<String>,
    pub error_msg: Option<String>,
    #[serde(default)]
    pub input_title: Option<String>,
    #[serde(default)]
    pub input_msg: Option<String>,
    #[serde(default)]
    pub error_title: Option<String>,
}

impl DataValidationRule {
    /// Validate a user-entered string against this rule. Returns `Ok(())` or a friendly error message.
    pub fn check(&self, raw: &str) -> Result<(), String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return if self.allow_blank {
                Ok(())
            } else {
                Err(self.error_msg.clone().unwrap_or_else(|| "Blank value not allowed".into()))
            };
        }
        if trimmed.starts_with('=') {
            return Ok(());
        }
        let ok = match &self.kind {
            ValidationKind::List(items) => items.iter().any(|it| it.eq_ignore_ascii_case(trimmed)),
            ValidationKind::WholeBetween(lo, hi) => trimmed.parse::<i64>().is_ok_and(|n| n >= *lo && n <= *hi),
            ValidationKind::DecimalBetween(lo, hi) => trimmed.parse::<f64>().is_ok_and(|n| n >= *lo && n <= *hi),
            ValidationKind::TextMaxLen(max) => trimmed.chars().count() <= *max,
        };
        if ok {
            Ok(())
        } else {
            let fallback = match &self.kind {
                ValidationKind::List(items) => format!("Value must be one of: {}", items.join(", ")),
                ValidationKind::WholeBetween(lo, hi) => format!("Enter a whole number between {lo} and {hi}"),
                ValidationKind::DecimalBetween(lo, hi) => format!("Enter a number between {lo} and {hi}"),
                ValidationKind::TextMaxLen(max) => format!("Maximum length is {max} characters"),
            };
            Err(self.error_msg.clone().unwrap_or(fallback))
        }
    }
}

/// Multi-level sort key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortLevel {
    pub col: usize,
    pub ascending: bool,
}

/// Full Excel 365 chart catalog (28 types/subtypes) exported via `craft-xlsx::Document::add_chart`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalcChartType {
    // Column
    #[default]
    Column,
    StackedColumn,
    StackedColumn100,
    // Bar
    Bar,
    StackedBar,
    StackedBar100,
    // Line
    Line,
    #[serde(alias = "SmoothLine")]
    LineMarkers,
    StackedLine,
    // Area
    Area,
    StackedArea,
    StackedArea100,
    // Pie & Doughnut
    Pie,
    ExplodedPie,
    Doughnut,
    // XY & Bubble
    Scatter,
    ScatterLines,
    Bubble,
    // Radar
    Radar,
    RadarFilled,
    // Stock, Statistical, Hierarchy, Special
    StockHlc,
    Histogram,
    BoxWhisker,
    Treemap,
    Sunburst,
    Funnel,
    Waterfall,
    Combo,
}

impl CalcChartType {
    pub const CATEGORIES: [&'static str; 13] = [
        "Column",
        "Bar",
        "Line",
        "Area",
        "Pie",
        "XY (Scatter)",
        "Stock",
        "Radar",
        "Hierarchy",
        "Statistical",
        "Waterfall",
        "Funnel",
        "Combo",
    ];

    pub const ALL: [(CalcChartType, &'static str); 28] = [
        (CalcChartType::Column, "Clustered Column"),
        (CalcChartType::StackedColumn, "Stacked Column"),
        (CalcChartType::StackedColumn100, "100% Stacked Column"),
        (CalcChartType::Bar, "Clustered Bar"),
        (CalcChartType::StackedBar, "Stacked Bar"),
        (CalcChartType::StackedBar100, "100% Stacked Bar"),
        (CalcChartType::Line, "Line"),
        (CalcChartType::LineMarkers, "Line with Markers"),
        (CalcChartType::StackedLine, "Stacked Line"),
        (CalcChartType::Area, "Area"),
        (CalcChartType::StackedArea, "Stacked Area"),
        (CalcChartType::StackedArea100, "100% Stacked Area"),
        (CalcChartType::Pie, "Pie"),
        (CalcChartType::ExplodedPie, "Exploded Pie"),
        (CalcChartType::Doughnut, "Doughnut"),
        (CalcChartType::Scatter, "XY Scatter"),
        (CalcChartType::ScatterLines, "Scatter w/ Lines"),
        (CalcChartType::Bubble, "Bubble"),
        (CalcChartType::Radar, "Radar"),
        (CalcChartType::RadarFilled, "Filled Radar"),
        (CalcChartType::StockHlc, "Stock (HLC)"),
        (CalcChartType::Histogram, "Histogram"),
        (CalcChartType::BoxWhisker, "Box & Whisker"),
        (CalcChartType::Treemap, "Treemap"),
        (CalcChartType::Sunburst, "Sunburst"),
        (CalcChartType::Funnel, "Funnel"),
        (CalcChartType::Waterfall, "Waterfall"),
        (CalcChartType::Combo, "Combo (Col + Line)"),
    ];

    pub fn category(&self) -> &'static str {
        match self {
            Self::Column | Self::StackedColumn | Self::StackedColumn100 => "Column",
            Self::Bar | Self::StackedBar | Self::StackedBar100 => "Bar",
            Self::Line | Self::LineMarkers | Self::StackedLine => "Line",
            Self::Area | Self::StackedArea | Self::StackedArea100 => "Area",
            Self::Pie | Self::ExplodedPie | Self::Doughnut => "Pie",
            Self::Scatter | Self::ScatterLines | Self::Bubble => "XY (Scatter)",
            Self::StockHlc => "Stock",
            Self::Radar | Self::RadarFilled => "Radar",
            Self::Treemap | Self::Sunburst => "Hierarchy",
            Self::Histogram | Self::BoxWhisker => "Statistical",
            Self::Waterfall => "Waterfall",
            Self::Funnel => "Funnel",
            Self::Combo => "Combo",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Column => "Column",
            Self::StackedColumn => "Stk Col",
            Self::StackedColumn100 => "100% Col",
            Self::Bar => "Bar",
            Self::StackedBar => "Stk Bar",
            Self::StackedBar100 => "100% Bar",
            Self::Line => "Line",
            Self::LineMarkers => "Markers",
            Self::StackedLine => "Stk Line",
            Self::Area => "Area",
            Self::StackedArea => "Stk Area",
            Self::StackedArea100 => "100% Area",
            Self::Pie => "Pie",
            Self::ExplodedPie => "Exp Pie",
            Self::Doughnut => "Donut",
            Self::Scatter => "Scatter",
            Self::ScatterLines => "Scat Line",
            Self::Bubble => "Bubble",
            Self::Radar => "Radar",
            Self::RadarFilled => "Fill Rdr",
            Self::StockHlc => "Stock",
            Self::Histogram => "Histogram",
            Self::BoxWhisker => "BoxPlot",
            Self::Treemap => "Treemap",
            Self::Sunburst => "Sunburst",
            Self::Funnel => "Funnel",
            Self::Waterfall => "Waterfall",
            Self::Combo => "Combo",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Column => "Compare values across categories using vertical bars.",
            Self::StackedColumn => "Show parts of a whole stacked vertically across categories.",
            Self::StackedColumn100 => "Compare percentage contributions vertically per category.",
            Self::Bar => "Compare values across categories using horizontal bars.",
            Self::StackedBar => "Show parts of a whole stacked horizontally.",
            Self::StackedBar100 => "Compare percentage contributions horizontally per category.",
            Self::Line => "Display trends evenly over time or ordered categories.",
            Self::LineMarkers => "Display trends over time with distinct data point markers.",
            Self::StackedLine => "Compare cumulative series contributions as stacked lines.",
            Self::Area => "Emphasize the magnitude of change over time under lines.",
            Self::StackedArea => "Show how parts contribute to a total over time.",
            Self::StackedArea100 => "Show percentage share of each series over time.",
            Self::Pie => "Display proportions of a single whole as radial slices.",
            Self::ExplodedPie => "Highlight slice proportions with separated pie wedges.",
            Self::Doughnut => "Show proportions as a ring supporting multiple series.",
            Self::Scatter => "Show relationships between two numeric variables.",
            Self::ScatterLines => "Plot paired numeric points connected by straight lines.",
            Self::Bubble => "Compare three numeric values with sized bubble markers.",
            Self::Radar => "Compare multiple series across radial category axes.",
            Self::RadarFilled => "Compare multivariate profiles with shaded radar polygons.",
            Self::StockHlc => "Plot High, Low, and Close financial price ranges.",
            Self::Histogram => "Summarize numeric value frequencies into equal bins.",
            Self::BoxWhisker => "Display quartiles, median, whiskers, and outliers.",
            Self::Treemap => "Visualize hierarchical proportions as nested rectangles.",
            Self::Sunburst => "Visualize multi-level hierarchy as concentric rings.",
            Self::Funnel => "Show progressive stage drop-off across a pipeline.",
            Self::Waterfall => "Show cumulative running total of positive & negative deltas.",
            Self::Combo => "Combine column bars with a trend line (and secondary axis).",
        }
    }

    pub fn by_category(cat: &str) -> Vec<CalcChartType> {
        Self::ALL
            .iter()
            .filter_map(|(k, _)| (k.category() == cat).then_some(*k))
            .collect()
    }
}

/// Legend placement for floating charts (matches OOXML `c:legendPos`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartLegendPos {
    #[default]
    Bottom,
    Top,
    Right,
    Left,
    None,
}

impl ChartLegendPos {
    pub const ALL: [(ChartLegendPos, &'static str); 5] = [
        (Self::Bottom, "Bottom"),
        (Self::Top, "Top"),
        (Self::Right, "Right"),
        (Self::Left, "Left"),
        (Self::None, "Hidden"),
    ];

    pub fn ooxml_code(self) -> Option<&'static str> {
        match self {
            Self::Bottom => Some("b"),
            Self::Top => Some("t"),
            Self::Right => Some("r"),
            Self::Left => Some("l"),
            Self::None => None,
        }
    }
}

/// Floating draggable/resizable multi-range chart definition stored on [`Sheet`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalcChartDef {
    pub title: String,
    /// Range where col 0 = category labels and cols 1..=N = numeric series (row 0 = headers).
    pub range: MergeRange,
    pub kind: CalcChartType,
    pub show_legend: bool,
    pub show_gridlines: bool,
    #[serde(default)]
    pub show_data_labels: bool,
    #[serde(default)]
    pub show_trendline: bool,
    #[serde(default)]
    pub show_data_table: bool,
    #[serde(default)]
    pub show_error_bars: bool,
    #[serde(default)]
    pub show_r_squared: bool,
    #[serde(default)]
    pub show_secondary_axis: bool,
    #[serde(default)]
    pub axis_min: Option<f64>,
    #[serde(default)]
    pub axis_max: Option<f64>,
    /// Preset chart style index (`0..=5`: Classic, Dark Slate, Soft Pastel, Monochrome, High-Contrast, Outline).
    #[serde(default)]
    pub chart_style_idx: usize,
    /// Series indices hidden via the Excel-style Chart Filters funnel.
    #[serde(default)]
    pub hidden_series: Vec<usize>,
    /// Optional dedicated chart sheet name when moved via "Move Chart".
    #[serde(default)]
    pub chart_sheet: Option<String>,
    #[serde(default)]
    pub legend_pos: ChartLegendPos,
    #[serde(default)]
    pub palette_idx: usize,
    #[serde(default)]
    pub x_axis_title: String,
    #[serde(default)]
    pub y_axis_title: String,
    #[serde(default)]
    pub switch_row_col: bool,
    pub x_pos: f32,
    pub y_pos: f32,
    pub width: f32,
    pub height: f32,
}

impl Default for CalcChartDef {
    fn default() -> Self {
        Self {
            title: "Chart".into(),
            range: ((0, 0), (4, 1)),
            kind: CalcChartType::Column,
            show_legend: true,
            show_gridlines: true,
            show_data_labels: false,
            show_trendline: false,
            show_data_table: false,
            show_error_bars: false,
            show_r_squared: false,
            show_secondary_axis: false,
            axis_min: None,
            axis_max: None,
            chart_style_idx: 0,
            hidden_series: Vec::new(),
            chart_sheet: None,
            legend_pos: ChartLegendPos::Bottom,
            palette_idx: 0,
            x_axis_title: String::new(),
            y_axis_title: String::new(),
            switch_row_col: false,
            x_pos: 360.0,
            y_pos: 140.0,
            width: 420.0,
            height: 270.0,
        }
    }
}

/// PivotTable aggregation operation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PivotAgg {
    #[default]
    Sum,
    Count,
    Average,
    Min,
    Max,
}

impl PivotAgg {
    pub const ALL: [(PivotAgg, &'static str); 5] = [
        (PivotAgg::Sum, "Sum"),
        (PivotAgg::Count, "Count"),
        (PivotAgg::Average, "Average"),
        (PivotAgg::Min, "Min"),
        (PivotAgg::Max, "Max"),
    ];
}

/// Interactive PivotTable configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PivotSpec {
    pub source: MergeRange,
    pub row_col: usize,
    pub value_col: usize,
    pub agg: PivotAgg,
    pub filter_col: Option<usize>,
    pub filter_value: Option<String>,
}

/// Standard paper sizes mapped to OOXML `paperSize` codes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaperSize {
    #[default]
    A4,
    Letter,
    Legal,
}

impl PaperSize {
    pub fn ooxml_code(self) -> u32 {
        match self {
            PaperSize::A4 => 9,
            PaperSize::Letter => 1,
            PaperSize::Legal => 5,
        }
    }

    pub fn from_ooxml(code: u32) -> Self {
        match code {
            1 => PaperSize::Letter,
            5 => PaperSize::Legal,
            _ => PaperSize::A4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PaperSize::A4 => "A4 (210×297 mm)",
            PaperSize::Letter => "Letter (8.5×11 in)",
            PaperSize::Legal => "Legal (8.5×14 in)",
        }
    }

    /// Portrait `(width_in, height_in)`.
    pub fn inches(self) -> (f32, f32) {
        match self {
            PaperSize::A4 => (8.27, 11.69),
            PaperSize::Letter => (8.5, 11.0),
            PaperSize::Legal => (8.5, 14.0),
        }
    }
}

/// Page orientation for printing and PDF export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageOrientation {
    #[default]
    Portrait,
    Landscape,
}

/// Full Excel-compatible Page Setup persisted to `<pageSetup>`, `<pageMargins>`,
/// `<printOptions>`, `<headerFooter>`, and `_xlnm.Print_Area` / `_xlnm.Print_Titles`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetPageSetup {
    pub orientation: PageOrientation,
    pub paper: PaperSize,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
    pub fit_to_page: bool,
    pub center_horiz: bool,
    pub center_vert: bool,
    pub print_gridlines: bool,
    pub print_headings: bool,
    pub header_text: String,
    pub footer_text: String,
    pub print_area: Option<MergeRange>,
    pub repeat_header_row: bool,
}

impl Default for SheetPageSetup {
    fn default() -> Self {
        Self {
            orientation: PageOrientation::Portrait,
            paper: PaperSize::A4,
            margin_top: 0.75,
            margin_bottom: 0.75,
            margin_left: 0.5,
            margin_right: 0.5,
            fit_to_page: true,
            center_horiz: false,
            center_vert: false,
            print_gridlines: true,
            print_headings: false,
            header_text: String::new(),
            footer_text: "Page &P of &N".into(),
            print_area: None,
            repeat_header_row: true,
        }
    }
}

/// A single spreadsheet worksheet backed by sparse `(row, col)` maps.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    pub name: String,
    pub cells: BTreeMap<(usize, usize), String>,
    pub formats: BTreeMap<(usize, usize), CellFormat>,
    #[serde(default)]
    pub styles: BTreeMap<(usize, usize), CellStyle>,
    #[serde(default)]
    pub notes: BTreeMap<(usize, usize), String>,
    #[serde(default)]
    pub col_widths: BTreeMap<usize, f32>,
    #[serde(default)]
    pub row_heights: BTreeMap<usize, f32>,
    #[serde(default)]
    pub merges: Vec<MergeRange>,
    #[serde(default)]
    pub auto_filter: Option<MergeRange>,
    /// Per-column allowed-value sets for AutoFilter dropdowns (empty/absent = show all).
    #[serde(default)]
    pub col_filters: BTreeMap<usize, BTreeSet<String>>,
    #[serde(default)]
    pub cond_rules: Vec<CondRule>,
    #[serde(default)]
    pub tables: Vec<CalcTable>,
    #[serde(default)]
    pub validations: Vec<DataValidationRule>,
    #[serde(default)]
    pub charts: Vec<CalcChartDef>,
    #[serde(default)]
    pub sparklines: Vec<SparklineDef>,
    #[serde(default)]
    pub slicers: Vec<SlicerDef>,
    #[serde(default)]
    pub row_groups: Vec<(usize, usize, bool)>,
    #[serde(default)]
    pub col_groups: Vec<(usize, usize, bool)>,
    #[serde(default)]
    pub scenarios: Vec<ScenarioDef>,
    #[serde(default)]
    pub page_setup: SheetPageSetup,
    #[serde(default)]
    pub hidden_rows: BTreeSet<usize>,
    #[serde(default)]
    pub hidden_cols: BTreeSet<usize>,
    pub frozen_rows: usize,
    pub frozen_cols: usize,
}

impl Sheet {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            cells: BTreeMap::new(),
            formats: BTreeMap::new(),
            styles: BTreeMap::new(),
            notes: BTreeMap::new(),
            col_widths: BTreeMap::new(),
            row_heights: BTreeMap::new(),
            merges: Vec::new(),
            auto_filter: None,
            col_filters: BTreeMap::new(),
            cond_rules: Vec::new(),
            tables: Vec::new(),
            validations: Vec::new(),
            charts: Vec::new(),
            sparklines: Vec::new(),
            slicers: Vec::new(),
            row_groups: Vec::new(),
            col_groups: Vec::new(),
            scenarios: Vec::new(),
            page_setup: SheetPageSetup::default(),
            hidden_rows: BTreeSet::new(),
            hidden_cols: BTreeSet::new(),
            frozen_rows: 1,
            frozen_cols: 0,
        }
    }

    pub fn hide_rows(&mut self, r0: usize, r1: usize) {
        let (lo, hi) = (r0.min(r1), r0.max(r1));
        for r in lo..=hi {
            self.hidden_rows.insert(r);
        }
    }

    pub fn unhide_rows(&mut self, r0: usize, r1: usize) {
        let (lo, hi) = (r0.min(r1), r0.max(r1));
        for r in lo..=hi {
            self.hidden_rows.remove(&r);
        }
    }

    pub fn hide_cols(&mut self, c0: usize, c1: usize) {
        let (lo, hi) = (c0.min(c1), c0.max(c1));
        for c in lo..=hi {
            self.hidden_cols.insert(c);
        }
    }

    pub fn unhide_cols(&mut self, c0: usize, c1: usize) {
        let (lo, hi) = (c0.min(c1), c0.max(c1));
        for c in lo..=hi {
            self.hidden_cols.remove(&c);
        }
    }

    pub fn group_rows(&mut self, r0: usize, r1: usize) {
        let (lo, hi) = (r0.min(r1), r0.max(r1));
        if !self.row_groups.iter().any(|&(s, e, _)| s == lo && e == hi) {
            self.row_groups.push((lo, hi, false));
        }
    }

    pub fn ungroup_rows(&mut self, r0: usize, r1: usize) {
        let (lo, hi) = (r0.min(r1), r0.max(r1));
        self.row_groups.retain(|&(s, e, _)| !(s >= lo && e <= hi));
        self.sync_hidden_from_row_groups();
    }

    pub fn toggle_row_group(&mut self, idx: usize) {
        if let Some(g) = self.row_groups.get_mut(idx) {
            g.2 = !g.2;
            let (s, e, collapsed) = *g;
            if collapsed {
                self.hide_rows(s, e);
            } else {
                self.unhide_rows(s, e);
                self.sync_hidden_from_row_groups();
            }
        }
    }

    fn sync_hidden_from_row_groups(&mut self) {
        for &(s, e, collapsed) in &self.row_groups {
            if collapsed {
                for r in s..=e {
                    self.hidden_rows.insert(r);
                }
            }
        }
    }

    pub fn group_cols(&mut self, c0: usize, c1: usize) {
        let (lo, hi) = (c0.min(c1), c0.max(c1));
        if !self.col_groups.iter().any(|&(s, e, _)| s == lo && e == hi) {
            self.col_groups.push((lo, hi, false));
        }
    }

    pub fn ungroup_cols(&mut self, c0: usize, c1: usize) {
        let (lo, hi) = (c0.min(c1), c0.max(c1));
        self.col_groups.retain(|&(s, e, _)| !(s >= lo && e <= hi));
        self.sync_hidden_from_col_groups();
    }

    pub fn toggle_col_group(&mut self, idx: usize) {
        if let Some(g) = self.col_groups.get_mut(idx) {
            g.2 = !g.2;
            let (s, e, collapsed) = *g;
            if collapsed {
                self.hide_cols(s, e);
            } else {
                self.unhide_cols(s, e);
                self.sync_hidden_from_col_groups();
            }
        }
    }

    fn sync_hidden_from_col_groups(&mut self) {
        for &(s, e, collapsed) in &self.col_groups {
            if collapsed {
                for c in s..=e {
                    self.hidden_cols.insert(c);
                }
            }
        }
    }

    pub fn show_all_detail(&mut self) {
        for g in &mut self.row_groups {
            if g.2 {
                g.2 = false;
                for r in g.0..=g.1 {
                    self.hidden_rows.remove(&r);
                }
            }
        }
        for g in &mut self.col_groups {
            if g.2 {
                g.2 = false;
                for c in g.0..=g.1 {
                    self.hidden_cols.remove(&c);
                }
            }
        }
    }

    pub fn hide_all_detail(&mut self) {
        let rg = self.row_groups.clone();
        for (i, &(s, e, _)) in rg.iter().enumerate() {
            self.row_groups[i].2 = true;
            self.hide_rows(s, e);
        }
        let cg = self.col_groups.clone();
        for (i, &(s, e, _)) in cg.iter().enumerate() {
            self.col_groups[i].2 = true;
            self.hide_cols(s, e);
        }
    }

    pub fn apply_scenario_by_name(&mut self, name: &str) -> bool {
        let Some(sc) = self.scenarios.iter().find(|s| s.name == name).cloned() else {
            return false;
        };
        apply_scenario(self, &sc);
        true
    }

    pub fn get_raw(&self, row: usize, col: usize) -> &str {
        self.cells.get(&(row, col)).map(String::as_str).unwrap_or("")
    }

    pub fn set_raw(&mut self, row: usize, col: usize, val: impl Into<String>) {
        let v = val.into();
        if v.is_empty() {
            self.cells.remove(&(row, col));
        } else {
            self.cells.insert((row, col), v);
        }
    }

    pub fn set_format(&mut self, row: usize, col: usize, fmt: CellFormat) {
        if fmt == CellFormat::General {
            self.formats.remove(&(row, col));
        } else {
            self.formats.insert((row, col), fmt);
        }
    }

    pub fn get_style(&self, row: usize, col: usize) -> CellStyle {
        self.styles.get(&(row, col)).copied().unwrap_or_default()
    }

    pub fn set_style(&mut self, row: usize, col: usize, style: CellStyle) {
        if style.is_default() {
            self.styles.remove(&(row, col));
        } else {
            self.styles.insert((row, col), style);
        }
    }

    pub fn col_width(&self, col: usize, default_w: f32) -> f32 {
        self.col_widths.get(&col).copied().unwrap_or(default_w)
    }

    pub fn row_height(&self, row: usize, default_h: f32) -> f32 {
        self.row_heights.get(&row).copied().unwrap_or(default_h)
    }

    /// Find the merge range containing `(row, col)`, if any.
    pub fn merge_containing(&self, row: usize, col: usize) -> Option<MergeRange> {
        self.merges
            .iter()
            .copied()
            .find(|&((r0, c0), (r1, c1))| row >= r0 && row <= r1 && col >= c0 && col <= c1)
    }

    /// Merge the inclusive rectangle `(r0, c0)..=(r1, c1)` (removing overlapping merges first).
    pub fn merge_cells(&mut self, r0: usize, c0: usize, r1: usize, c1: usize) {
        let (rlo, rhi) = (r0.min(r1), r0.max(r1));
        let (clo, chi) = (c0.min(c1), c0.max(c1));
        if rlo == rhi && clo == chi {
            return;
        }
        self.merges.retain(|&((a0, b0), (a1, b1))| a1 < rlo || a0 > rhi || b1 < clo || b0 > chi);
        self.merges.push(((rlo, clo), (rhi, chi)));
    }

    /// Remove any merge overlapping `(r0, c0)..=(r1, c1)`.
    pub fn unmerge_cells(&mut self, r0: usize, c0: usize, r1: usize, c1: usize) {
        let (rlo, rhi) = (r0.min(r1), r0.max(r1));
        let (clo, chi) = (c0.min(c1), c0.max(c1));
        self.merges.retain(|&((a0, b0), (a1, b1))| a1 < rlo || a0 > rhi || b1 < clo || b0 > chi);
    }

    /// Style a range as a structured table (`Ctrl+T`), enabling borders, banding, and AutoFilter.
    pub fn apply_table(&mut self, table: CalcTable) {
        let ((r0, c0), (r1, c1)) = table.range;
        let (rlo, rhi) = (r0.min(r1), r0.max(r1));
        let (clo, chi) = (c0.min(c1), c0.max(c1));
        let (hdr_fill, hdr_text, band_fill) = table.theme.colors();

        for r in rlo..=rhi {
            for c in clo..=chi {
                let mut st = self.get_style(r, c);
                st.border = true;
                if table.has_header && r == rlo {
                    st.bold = true;
                    st.fill_rgb = Some(hdr_fill);
                    st.text_rgb = Some(hdr_text);
                } else if table.banded_rows {
                    let body_row = if table.has_header { r - rlo - 1 } else { r - rlo };
                    st.fill_rgb = if body_row % 2 == 1 { Some(band_fill) } else { None };
                    if st.text_rgb == Some(hdr_text) {
                        st.text_rgb = None;
                    }
                }
                self.set_style(r, c, st);
            }
        }
        if table.has_header {
            self.auto_filter = Some(((rlo, clo), (rhi, chi)));
        }
        self.tables.retain(|t| t.range != ((rlo, clo), (rhi, chi)));
        self.tables.push(CalcTable {
            range: ((rlo, clo), (rhi, chi)),
            ..table
        });
    }

    /// Find the first [`DataValidationRule`] covering `(row, col)`.
    pub fn validation_for(&self, row: usize, col: usize) -> Option<&DataValidationRule> {
        self.validations.iter().find(|v| {
            let ((r0, c0), (r1, c1)) = v.range;
            row >= r0.min(r1) && row <= r0.max(r1) && col >= c0.min(c1) && col <= c0.max(c1)
        })
    }

    /// Multi-level sort across data rows `1..=max_data_row` (keeps row 0 header, preserves styles/formats/notes,
    /// and shifts relative formula row references so sorted rows keep pointing to their own data).
    pub fn sort_multi(&mut self, levels: &[SortLevel]) {
        if levels.is_empty() {
            return;
        }
        let max_r = self.cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
        let max_c = self.cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
        if max_r < 2 {
            return;
        }
        let mut keys_by_row: Vec<(usize, Vec<(Option<f64>, String)>)> = Vec::with_capacity(max_r);
        for r in 1..=max_r {
            let first = self.get_raw(r, 0).trim().to_lowercase();
            if r == max_r && (first == "total" || first == "subtotal" || first == "grand total") {
                break;
            }
            let keys: Vec<(Option<f64>, String)> = levels
                .iter()
                .map(|lv| {
                    let n = eval_cell_value(self, r, lv.col).ok();
                    let d = self.display_value(r, lv.col).to_lowercase();
                    (n, d)
                })
                .collect();
            keys_by_row.push((r, keys));
        }
        self.apply_sort_with_keys(max_c, levels, keys_by_row);
    }

    fn apply_sort_with_keys(
        &mut self,
        max_c: usize,
        levels: &[SortLevel],
        keys_by_row: Vec<(usize, Vec<(Option<f64>, String)>)>,
    ) {
        struct RowSnap {
            orig_r: usize,
            cells: Vec<String>,
            formats: Vec<CellFormat>,
            styles: Vec<CellStyle>,
            notes: Vec<Option<String>>,
            keys: Vec<(Option<f64>, String)>,
        }
        let mut rows: Vec<RowSnap> = Vec::with_capacity(keys_by_row.len());
        for (r, keys) in keys_by_row {
            let cells: Vec<String> = (0..=max_c).map(|c| self.get_raw(r, c).to_string()).collect();
            let formats: Vec<CellFormat> = (0..=max_c).map(|c| self.formats.get(&(r, c)).copied().unwrap_or(CellFormat::General)).collect();
            let styles: Vec<CellStyle> = (0..=max_c).map(|c| self.get_style(r, c)).collect();
            let notes: Vec<Option<String>> = (0..=max_c).map(|c| self.notes.get(&(r, c)).cloned()).collect();
            rows.push(RowSnap { orig_r: r, cells, formats, styles, notes, keys });
        }
        rows.sort_by(|a, b| {
            for (i, lv) in levels.iter().enumerate() {
                let ord = match (a.keys[i].0, b.keys[i].0) {
                    (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
                    _ => a.keys[i].1.cmp(&b.keys[i].1),
                };
                if ord != std::cmp::Ordering::Equal {
                    return if lv.ascending { ord } else { ord.reverse() };
                }
            }
            a.orig_r.cmp(&b.orig_r)
        });
        for (idx, row) in rows.into_iter().enumerate() {
            let r = idx + 1;
            let d_row = r as isize - row.orig_r as isize;
            for c in 0..=max_c {
                let raw = shift_formula_refs(&row.cells[c], d_row, 0);
                self.set_raw(r, c, raw);
                self.set_format(r, c, row.formats[c]);
                self.set_style(r, c, row.styles[c]);
                if let Some(n) = row.notes[c].clone() {
                    self.notes.insert((r, c), n);
                } else {
                    self.notes.remove(&(r, c));
                }
            }
        }
    }

    /// Collect sorted unique display values for column `col` across data rows (used by AutoFilter popup).
    pub fn unique_col_values(&self, wb: &Workbook, sheet_idx: usize, col: usize, r_start: usize, r_end: usize) -> Vec<String> {
        let mut set = BTreeSet::new();
        for r in r_start..=r_end {
            let d = wb.display_value(sheet_idx, r, col).trim().to_string();
            set.insert(d);
        }
        set.into_iter().collect()
    }

    /// Format an evaluated cell value according to its [`CellFormat`].
    pub fn format_display(&self, raw: &str, val: Result<f64, String>, row: usize, col: usize) -> String {
        if raw.is_empty() {
            return String::new();
        }
        let fmt = self.formats.get(&(row, col)).copied().unwrap_or(CellFormat::General);
        if fmt == CellFormat::Text {
            return raw.to_string();
        }
        match (val, fmt) {
            (Ok(num), CellFormat::InrCurrency) => {
                if !num.is_finite() {
                    "#NUM!".into()
                } else if num.abs() > 1e30 {
                    format!("₹{num:.2E}")
                } else {
                    let paise = (num * 100.0).round() as i128;
                    format_inr_paise_i128(paise)
                }
            }
            (Ok(num), CellFormat::UsdCurrency) => {
                if !num.is_finite() {
                    "#NUM!".into()
                } else if num < 0.0 {
                    format!("-${}", format_commas_2dp(num.abs()))
                } else {
                    format!("${}", format_commas_2dp(num))
                }
            }
            (Ok(num), CellFormat::Percent) => {
                if !num.is_finite() { "#NUM!".into() } else { format!("{:.1}%", num * 100.0) }
            }
            (Ok(num), CellFormat::Scientific) => {
                if !num.is_finite() { "#NUM!".into() } else { format!("{num:.2E}") }
            }
            (Ok(num), CellFormat::Number) => {
                if !num.is_finite() {
                    "#NUM!".into()
                } else if num < 0.0 {
                    format!("-{}", format_commas_2dp(num.abs()))
                } else {
                    format_commas_2dp(num)
                }
            }
            (Ok(num), CellFormat::General) => format_general_number(num),
            (Err(e), _) if raw.starts_with('=') => {
                if e.starts_with('#') { e } else { "#ERR".into() }
            }
            (Err(_), _) => raw.to_string(),
            (_, CellFormat::Text) => raw.to_string(),
        }
    }

    /// Format a typed [`CellVal`] result according to its [`CellFormat`].
    pub fn format_display_content(&self, raw: &str, val: Result<CellVal, String>, row: usize, col: usize) -> String {
        if raw.is_empty() {
            return String::new();
        }
        let fmt = self.formats.get(&(row, col)).copied().unwrap_or(CellFormat::General);
        if fmt == CellFormat::Text {
            return raw.to_string();
        }
        match val {
            Ok(CellVal::Number(num)) => self.format_display(raw, Ok(num), row, col),
            Ok(CellVal::Text(s)) => s,
            Ok(CellVal::Bool(b)) => if b { "TRUE".into() } else { "FALSE".into() },
            Ok(CellVal::Empty) => String::new(),
            Err(e) if raw.starts_with('=') => {
                if e.starts_with('#') { e } else { "#ERR".into() }
            }
            Err(_) => raw.to_string(),
        }
    }

    /// Evaluate the cell at `(row, col)` using single-sheet context and format it.
    pub fn display_value(&self, row: usize, col: usize) -> String {
        let raw = self.get_raw(row, col);
        if raw.is_empty() {
            return String::new();
        }
        let val = eval_cell_content(self, row, col);
        self.format_display_content(raw, val, row, col)
    }

    /// Export non-empty bounding box as RFC-4180 CSV.
    pub fn to_csv(&self) -> String {
        let max_r = self.cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
        let max_c = self.cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
        if self.cells.is_empty() {
            return String::new();
        }
        let mut out = String::new();
        for r in 0..=max_r {
            let mut row = Vec::with_capacity(max_c + 1);
            for c in 0..=max_c {
                let cell = self.display_value(r, c);
                if cell.contains([',', '"', '\n', '\r']) {
                    row.push(format!("\"{}\"", cell.replace('"', "\"\"")));
                } else {
                    row.push(cell);
                }
            }
            out.push_str(&row.join(","));
            out.push('\n');
        }
        out
    }

    /// Parse RFC-4180 CSV (handles quoted commas like `"₹1,50,000.00"`, escaped `""`, CRLF).
    pub fn from_csv(name: impl Into<String>, csv: &str) -> Self {
        let mut sheet = Self::new(name);
        let mut row = 0usize;
        let mut col = 0usize;
        let mut field = String::new();
        let mut in_quotes = false;
        let mut chars = csv.chars().peekable();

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
            } else {
                match ch {
                    '"' if field.is_empty() => in_quotes = true,
                    ',' => {
                        let trimmed = field.trim();
                        if !trimmed.is_empty() {
                            sheet.set_raw(row, col, trimmed);
                        }
                        field.clear();
                        col += 1;
                    }
                    '\r' => {
                        if chars.peek() == Some(&'\n') {
                            chars.next();
                        }
                        let trimmed = field.trim();
                        if !trimmed.is_empty() {
                            sheet.set_raw(row, col, trimmed);
                        }
                        field.clear();
                        row += 1;
                        col = 0;
                    }
                    '\n' => {
                        let trimmed = field.trim();
                        if !trimmed.is_empty() {
                            sheet.set_raw(row, col, trimmed);
                        }
                        field.clear();
                        row += 1;
                        col = 0;
                    }
                    _ => field.push(ch),
                }
            }
        }
        let trimmed = field.trim();
        if !trimmed.is_empty() {
            sheet.set_raw(row, col, trimmed);
        }
        sheet
    }
}

/// Multi-sheet Bharat Calc workbook.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Workbook {
    pub title: String,
    pub sheets: Vec<Sheet>,
    pub active_sheet: usize,
    /// Raw `xl/vbaProject.bin` preserved from `.xlsm` files (never stripped on save).
    #[serde(default)]
    pub vba_project_bin: Option<Vec<u8>>,
    /// Editable/extracted VBA code modules (Tier 1 MS-OVBA + Tier 2 native engine).
    #[serde(default)]
    pub vba_modules: Vec<crate::vba::VbaModule>,
}

impl Default for Workbook {
    fn default() -> Self {
        Self::blank("Book1")
    }
}

impl Workbook {
    pub fn blank(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            sheets: vec![Sheet::new("Sheet1")],
            active_sheet: 0,
            vba_project_bin: None,
            vba_modules: Vec::new(),
        }
    }

    /// Ready-to-use Indian GST Sales & Tax Ledger starter workbook.
    pub fn sample_gst_ledger() -> Self {
        let mut s = Sheet::new("GST Ledger");
        for (c, h) in ["Item", "Taxable (₹)", "GST %", "CGST (₹)", "SGST (₹)", "Total (₹)"].iter().enumerate() {
            s.set_raw(0, c, *h);
            s.set_style(0, c, CellStyle { bold: true, ..Default::default() });
        }
        let items = [
            ("Cloud Hosting", "50000", "18"),
            ("Consulting", "75000", "18"),
            ("Training", "25000", "12"),
        ];
        for (i, (name, amt, rate)) in items.iter().enumerate() {
            let r = i + 1;
            let row_1 = r + 1;
            s.set_raw(r, 0, *name);
            s.set_raw(r, 1, *amt);
            s.set_format(r, 1, CellFormat::InrCurrency);
            s.set_raw(r, 2, *rate);
            s.set_raw(r, 3, format!("=CGST(B{row_1}, C{row_1})"));
            s.set_format(r, 3, CellFormat::InrCurrency);
            s.set_raw(r, 4, format!("=SGST(B{row_1}, C{row_1})"));
            s.set_format(r, 4, CellFormat::InrCurrency);
            s.set_raw(r, 5, format!("=B{row_1}+D{row_1}+E{row_1}"));
            s.set_format(r, 5, CellFormat::InrCurrency);
        }
        s.set_raw(4, 0, "Grand Total");
        s.set_style(4, 0, CellStyle { bold: true, ..Default::default() });
        for c in [1usize, 3, 4, 5] {
            let col = col_label(c);
            s.set_raw(4, c, format!("=SUM({col}2:{col}4)"));
            s.set_format(4, c, CellFormat::InrCurrency);
            s.set_style(4, c, CellStyle { bold: true, ..Default::default() });
        }

        let mut summary = Sheet::new("Summary");
        summary.set_raw(0, 0, "Metric");
        summary.set_raw(0, 1, "Amount (₹)");
        summary.set_raw(1, 0, "Total Taxable");
        summary.set_raw(1, 1, "='GST Ledger'!B5");
        summary.set_format(1, 1, CellFormat::InrCurrency);
        summary.set_raw(2, 0, "Total Invoice");
        summary.set_raw(2, 1, "='GST Ledger'!F5");
        summary.set_format(2, 1, CellFormat::InrCurrency);

        Self {
            title: "GST_Ledger_FY2026_27.bcalc".into(),
            sheets: vec![s, summary],
            active_sheet: 0,
            vba_project_bin: None,
            vba_modules: Vec::new(),
        }
    }

    pub fn active(&self) -> &Sheet {
        &self.sheets[self.active_sheet.min(self.sheets.len().saturating_sub(1))]
    }

    pub fn active_mut(&mut self) -> &mut Sheet {
        let idx = self.active_sheet.min(self.sheets.len().saturating_sub(1));
        &mut self.sheets[idx]
    }

    /// Compute an interactive PivotTable summary `(headers, rows)` from [`PivotSpec`].
    pub fn compute_pivot(&self, sheet_idx: usize, spec: &PivotSpec) -> (Vec<String>, Vec<Vec<String>>) {
        let Some(sheet) = self.sheets.get(sheet_idx) else {
            return (vec![], vec![]);
        };
        let ((r0, _), (r1, _)) = spec.source;
        let (rlo, rhi) = (r0.min(r1), r0.max(r1));
        let row_hdr = sheet.get_raw(rlo, spec.row_col);
        let val_hdr = sheet.get_raw(rlo, spec.value_col);
        let agg_name = match spec.agg {
            PivotAgg::Sum => "Sum",
            PivotAgg::Count => "Count",
            PivotAgg::Average => "Avg",
            PivotAgg::Min => "Min",
            PivotAgg::Max => "Max",
        };
        let headers = vec![
            if row_hdr.is_empty() { col_label(spec.row_col) } else { row_hdr.to_string() },
            format!("{agg_name} of {}", if val_hdr.is_empty() { col_label(spec.value_col) } else { val_hdr.to_string() }),
        ];

        let mut buckets: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for r in (rlo + 1)..=rhi {
            if let (Some(fc), Some(fv)) = (spec.filter_col, spec.filter_value.as_deref())
                && !fv.is_empty()
                && !fv.eq_ignore_ascii_case("(All)")
                && !self.display_value(sheet_idx, r, fc).eq_ignore_ascii_case(fv)
            {
                continue;
            }
            let key = self.display_value(sheet_idx, r, spec.row_col).trim().to_string();
            if key.is_empty() || key.eq_ignore_ascii_case("total") {
                continue;
            }
            let entry = buckets.entry(key).or_default();
            if let Ok(n) = eval_workbook_cell(self, sheet_idx, r, spec.value_col) {
                entry.push(n);
            } else if spec.agg == PivotAgg::Count {
                entry.push(1.0);
            }
        }

        let mut rows = Vec::with_capacity(buckets.len());
        let mut grand: Vec<f64> = Vec::new();
        for (k, vals) in buckets {
            grand.extend_from_slice(&vals);
            let res = match spec.agg {
                PivotAgg::Sum => vals.iter().sum::<f64>(),
                PivotAgg::Count => vals.len() as f64,
                PivotAgg::Average => if vals.is_empty() { 0.0 } else { vals.iter().sum::<f64>() / vals.len() as f64 },
                PivotAgg::Min => vals.iter().copied().fold(f64::INFINITY, f64::min),
                PivotAgg::Max => vals.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            };
            let disp = if res.is_finite() {
                if spec.agg == PivotAgg::Count { format!("{res:.0}") } else { format!("{res:.2}") }
            } else {
                "0".into()
            };
            rows.push(vec![k, disp]);
        }
        if !rows.is_empty() {
            let g_res = match spec.agg {
                PivotAgg::Sum => grand.iter().sum::<f64>(),
                PivotAgg::Count => grand.len() as f64,
                PivotAgg::Average => if grand.is_empty() { 0.0 } else { grand.iter().sum::<f64>() / grand.len() as f64 },
                PivotAgg::Min => grand.iter().copied().fold(f64::INFINITY, f64::min),
                PivotAgg::Max => grand.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            };
            let g_disp = if g_res.is_finite() {
                if spec.agg == PivotAgg::Count { format!("{g_res:.0}") } else { format!("{g_res:.2}") }
            } else {
                "0".into()
            };
            rows.push(vec!["Grand Total".into(), g_disp]);
        }
        (headers, rows)
    }

    /// Evaluate and format a cell with full cross-sheet support (`Sheet2!A1`, `'GST Ledger'!B5`).
    pub fn display_value(&self, sheet_idx: usize, row: usize, col: usize) -> String {
        let Some(sheet) = self.sheets.get(sheet_idx) else { return String::new() };
        let raw = sheet.get_raw(row, col);
        if raw.is_empty() {
            return String::new();
        }
        let val = eval_workbook_cell_content(self, sheet_idx, row, col);
        sheet.format_display_content(raw, val, row, col)
    }

    /// Multi-level sort with full cross-sheet workbook evaluation for sort keys.
    pub fn sort_multi_wb(&mut self, sheet_idx: usize, levels: &[SortLevel]) {
        if levels.is_empty() || sheet_idx >= self.sheets.len() {
            return;
        }
        let max_r = self.sheets[sheet_idx].cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
        let max_c = self.sheets[sheet_idx].cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
        if max_r < 2 {
            return;
        }
        let mut keys_by_row: Vec<(usize, Vec<(Option<f64>, String)>)> = Vec::with_capacity(max_r);
        for r in 1..=max_r {
            let first = self.sheets[sheet_idx].get_raw(r, 0).trim().to_lowercase();
            if r == max_r && (first == "total" || first == "subtotal" || first == "grand total") {
                break;
            }
            let keys: Vec<(Option<f64>, String)> = levels
                .iter()
                .map(|lv| {
                    let n = eval_workbook_cell(self, sheet_idx, r, lv.col).ok();
                    let d = self.display_value(sheet_idx, r, lv.col).to_lowercase();
                    (n, d)
                })
                .collect();
            keys_by_row.push((r, keys));
        }
        self.sheets[sheet_idx].apply_sort_with_keys(max_c, levels, keys_by_row);
    }
}

/// Format an `i128` paise amount in Indian Lakh/Crore grouping (`₹1,23,456.78`) without `i64` overflow.
pub fn format_inr_paise_i128(paise: i128) -> String {
    let neg = paise < 0;
    let abs = paise.unsigned_abs();
    let rupees = abs / 100;
    let sub = abs % 100;
    let s = rupees.to_string();
    let grouped = if s.len() <= 3 {
        s
    } else {
        let (head, tail) = s.split_at(s.len() - 3);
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
    };
    if neg {
        format!("-₹{grouped}.{sub:02}")
    } else {
        format!("₹{grouped}.{sub:02}")
    }
}

/// Format a non-negative finite number with Western thousands commas and 2 decimals (`1,234.56`).
fn format_commas_2dp(num: f64) -> String {
    let raw = format!("{num:.2}");
    let (int_part, frac_part) = raw.split_once('.').unwrap_or((raw.as_str(), "00"));
    let bytes = int_part.as_bytes();
    let mut out = String::with_capacity(int_part.len() + int_part.len() / 3 + 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out.push('.');
    out.push_str(frac_part);
    out
}

/// Format a `General` cell number preserving significant digits (no silent 2-decimal truncation).
fn format_general_number(num: f64) -> String {
    if !num.is_finite() {
        return "#NUM!".into();
    }
    let abs = num.abs();
    if abs == 0.0 {
        return "0".into();
    }
    if abs < 1e-6 || abs >= 1e15 {
        return format!("{num:.6E}");
    }
    if num.fract().abs() < 1e-12 && abs < 1e15 {
        return format!("{num:.0}");
    }
    let s = format!("{num:.10}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" { "0".into() } else { trimmed.to_string() }
}

/// Convert 0-based column index to Excel letter (`0 → "A"`, `25 → "Z"`, `26 → "AA"`).
pub fn col_label(mut col: usize) -> String {
    let mut out = String::new();
    loop {
        let rem = col % 26;
        out.insert(0, (b'A' + rem as u8) as char);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    out
}

/// Parse an A1 cell reference (ignoring optional `$` anchors: `"$B$12"` → `Some((11, 1))`, 0-based `(row, col)`).
pub fn parse_cell_ref(s: &str) -> Option<(usize, usize)> {
    let cleaned = s.trim().replace('$', "");
    let split = cleaned.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = cleaned.split_at(split);
    if letters.is_empty() || !letters.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let row_1: usize = digits.parse().ok()?;
    if row_1 == 0 {
        return None;
    }
    let mut col = 0usize;
    for b in letters.bytes() {
        col = col.checked_mul(26)?.checked_add((b.to_ascii_uppercase() - b'A') as usize + 1)?;
    }
    Some((row_1 - 1, col - 1))
}

#[cfg(test)]
mod csv_tests {
    use super::*;

    #[test]
    fn rfc4180_csv_preserves_quoted_inr_commas() {
        let csv = "Item,Amount\r\n\"Cloud, Hosting\",\"₹1,50,000.00\"\r\n\"Quote \"\"Test\"\"\",2500\r\n";
        let s = Sheet::from_csv("Test", csv);
        assert_eq!(s.get_raw(1, 0), "Cloud, Hosting");
        assert_eq!(s.get_raw(1, 1), "₹1,50,000.00");
        assert_eq!(s.get_raw(2, 0), "Quote \"Test\"");
        assert_eq!(s.get_raw(2, 1), "2500");
    }

    #[test]
    fn merge_cells_round_trips() {
        let mut s = Sheet::new("M");
        s.merge_cells(1, 2, 0, 1);
        assert_eq!(s.merge_containing(0, 1), Some(((0, 1), (1, 2))));
        assert_eq!(s.merge_containing(2, 2), None);
        s.unmerge_cells(0, 1, 0, 1);
        assert_eq!(s.merges.len(), 0);
    }
}
