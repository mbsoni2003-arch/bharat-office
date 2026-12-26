//! Authentic **Microsoft Excel Fluent Ribbon** for **Bharat Calc**.
//!
//! 8 tabs (`Home` · `Insert` · `Page Layout` · `Formulas` · `Data` · `Review` · `View` · `Automate`)
//! with uniform icon-first Fluent groups, Excel Green `#107C41` active indicators,
//! crisp Dialog Box Launchers (`↘`), and zero raw dev-style text buttons.

use crate::calc_dialogs::FormatCellsTab;
use bharat_calc::{CalcChartType, CalcHAlign, CellFormat, SparklineKind};
use bharat_design::Palette;
use bharat_icons::{IconKind, draw_icon};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

pub const EXCEL_GREEN: Color32 = Color32::from_rgb(0x10, 0x7C, 0x41);
pub const EXCEL_GREEN_SOFT: Color32 = Color32::from_rgba_premultiplied(2, 14, 7, 28);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalcTab {
    #[default]
    Home,
    Insert,
    PageLayout,
    Formulas,
    Data,
    Review,
    View,
    Automate,
}

impl CalcTab {
    pub const ALL: [(CalcTab, &'static str); 8] = [
        (CalcTab::Home, "Home"),
        (CalcTab::Insert, "Insert"),
        (CalcTab::PageLayout, "Page Layout"),
        (CalcTab::Formulas, "Formulas"),
        (CalcTab::Data, "Data"),
        (CalcTab::Review, "Review"),
        (CalcTab::View, "View"),
        (CalcTab::Automate, "Automate"),
    ];
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalcChartKind {
    None,
    Column,
    Bar,
    Line,
    Pie,
}

#[allow(dead_code)]
pub enum CalcAction {
    OpenFile,
    SaveXlsx,
    SaveOds,
    ExportPdf,
    CopyCsv,
    CopyMarkdown,
    RecalcLo,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    PasteValues,
    OpenPasteSpecial,
    FormatPainter,
    OpenFormatCells,
    OpenFormatCellsTab(FormatCellsTab),
    OpenFormatTable,
    OpenCondRules,
    ClearCell,
    ToggleBold,
    ToggleItalic,
    ToggleUnderline,
    ToggleStrike,
    ToggleWrap,
    ToggleBorder,
    SetFillColor(Option<[u8; 3]>),
    SetTextColor(Option<[u8; 3]>),
    SetAlign(CalcHAlign),
    MergeCenter,
    Unmerge,
    SetFormat(CellFormat),
    ToggleCondFormat,
    InsertRow,
    DeleteRow,
    InsertCol,
    DeleteCol,
    AutoSum,
    FillDown,
    FillRight,
    SortAsc,
    SortDesc,
    RemoveDuplicates,
    TextToColumns,
    InsertSubtotalRow,
    ToggleFindReplace,
    OpenFunctionWizard,
    InsertFunction(&'static str),
    InsertGstTemplate,
    InsertSalaryTemplate,
    InsertPivotSummary,
    OpenPivotPane,
    OpenNewChart,
    OpenRecommendedCharts,
    InsertChartType(CalcChartType),
    // Sparklines & Slicers (Insert tab)
    InsertSparkline(SparklineKind),
    ClearSparklines,
    InsertSlicer,
    // Get & Transform Data (Data tab)
    GetDataCsv,
    GetDataJson,
    RefreshAll,
    // Sort & Filter
    ToggleAutoFilter,
    ClearAllFilters,
    ReapplyFilter,
    OpenMultiSort,
    // Data Tools
    OpenTextToColumns,
    FlashFill,
    OpenRemoveDupes,
    OpenValidation,
    OpenConsolidate,
    // Forecast / What-If Analysis
    OpenScenarioManager,
    OpenGoalSeek,
    OpenDataTable,
    OpenForecastSheet,
    // Outline
    GroupRows,
    UngroupRows,
    GroupCols,
    UngroupCols,
    OpenSubtotal,
    ShowAllDetail,
    HideAllDetail,
    InsertDate,
    SetChart(CalcChartKind),
    NewSheet,
    DuplicateSheet,
    ToggleGridlines,
    ToggleHeadings,
    ToggleFormulaBar,
    ToggleShowFormulas,
    ToggleTraceFormulas,
    TracePrecedents,
    TraceDependents,
    RemoveArrows,
    ToggleFreezeTopRow,
    ToggleFreezeFirstCol,
    FreezePanesAtActive,
    UnfreezePanes,
    HideRows,
    UnhideRows,
    HideCols,
    UnhideCols,
    ToggleRtl,
    TogglePageBreakPreview,
    ToggleProtectSheet,
    SetZoom(u32),
    SetPageSetup(&'static str),
    OpenPageSetup,
    OpenPrintPreview,
    ShowStats,
    // Automate / Office Scripts
    ScriptAutoFormatInr,
    ScriptTrimWhitespace,
    ScriptHighlightErrors,
    ScriptGstCheck,
    // VBA Macros (Tiers 1 + 2 + 3)
    OpenVbaIde,
    OpenMacrosDialog,
    ToggleRecordMacro,
}

pub struct CalcRibbonView {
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
    pub rtl: bool,
    pub page_break_preview: bool,
    pub cond_format: bool,
    pub protected: bool,
    pub format_painter_active: bool,
    pub cell_bold: bool,
    pub cell_italic: bool,
    pub cell_underline: bool,
    pub cell_strike: bool,
    pub cell_wrap: bool,
    pub lo_available: bool,
    pub lo_busy: bool,
    pub lo_label: String,
    pub filter_text: String,
    pub find_text: String,
    pub note_draft: String,
    pub ribbon_collapsed: bool,
    pub keytip_prefix: Option<String>,
}

/// Draw a sleek MS Office ribbon group with centered footer label, subtle vertical divider,
/// and optional bottom-right Dialog Box Launcher (`↘`).
fn fluent_group(
    ui: &mut Ui,
    pal: &Palette,
    title: &str,
    launcher_tip: Option<&str>,
    body: impl FnOnce(&mut Ui),
) -> bool {
    let mut launched = false;
    ui.vertical(|ui| {
        ui.set_min_height(74.0);
        ui.set_max_height(74.0);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.horizontal(|ui| {
            ui.set_min_height(56.0);
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
            body(ui);
        });
        ui.add_space(1.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.label(egui::RichText::new(title).size(10.2).color(pal.ink_muted));
            if let Some(tip) = launcher_tip {
                let (lr, resp) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(lr, CornerRadius::same(2), EXCEL_GREEN_SOFT);
                }
                let col = if resp.hovered() { EXCEL_GREEN } else { pal.ink_muted };
                let c = lr.center();
                let st = Stroke::new(1.0, col);
                ui.painter().line_segment([c + Vec2::new(-3.0, -3.0), c + Vec2::new(3.0, 3.0)], st);
                ui.painter().line_segment([c + Vec2::new(3.0, 3.0), c + Vec2::new(0.0, 3.0)], st);
                ui.painter().line_segment([c + Vec2::new(3.0, 3.0), c + Vec2::new(3.0, 0.0)], st);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                    launched = true;
                }
            }
        });
    });
    // Subtle vertical Fluent divider between groups.
    let (div, _) = ui.allocate_exact_size(Vec2::new(1.0, 68.0), Sense::hover());
    ui.painter().rect_filled(div, CornerRadius::ZERO, pal.divider);
    launched
}

/// Large stacked MS Excel ribbon button (icon above centered label).
fn r_large(ui: &mut Ui, pal: &Palette, icon: IconKind, tint: Color32, line1: &str, line2: &str, tip: &str) -> bool {
    let w = 52.0f32.max((line1.len().max(line2.len()) as f32) * 6.0 + 12.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), pal.card_hover);
        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(0.8, pal.divider), StrokeKind::Inside);
    }
    let ir = Rect::from_center_size(Pos2::new(rect.center().x.round(), (rect.min.y + 16.0).round()), Vec2::splat(20.0));
    draw_icon(ui.painter(), ir, icon, tint);
    if line2.is_empty() {
        ui.painter().text(Pos2::new(rect.center().x.round(), (rect.max.y - 12.0).round()), Align2::CENTER_CENTER, line1, FontId::proportional(11.0), pal.ink);
    } else {
        ui.painter().text(Pos2::new(rect.center().x.round(), (rect.max.y - 17.0).round()), Align2::CENTER_CENTER, line1, FontId::proportional(10.5), pal.ink);
        ui.painter().text(Pos2::new(rect.center().x.round(), (rect.max.y - 6.0).round()), Align2::CENTER_CENTER, line2, FontId::proportional(10.5), pal.ink);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

/// Compact horizontal MS Excel ribbon button (14px icon + crisp label, uniform 19px height).
fn r_sm(ui: &mut Ui, pal: &Palette, icon: IconKind, tint: Color32, label: &str, active: bool, tip: &str) -> bool {
    let w = 24.0 + label.len() as f32 * 6.4;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 19.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(3), EXCEL_GREEN_SOFT);
        ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(0.8, EXCEL_GREEN), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(3), pal.card_hover);
    }
    let ir = Rect::from_center_size(Pos2::new((rect.min.x + 10.0).round(), rect.center().y.round()), Vec2::splat(13.0));
    draw_icon(ui.painter(), ir, icon, if active { EXCEL_GREEN } else { tint });
    ui.painter().text(Pos2::new((rect.min.x + 20.0).round(), rect.center().y.round()), Align2::LEFT_CENTER, label, FontId::proportional(11.2), if active { EXCEL_GREEN } else { pal.ink });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

/// Square 22×20 formatting toggle button (`B`, `I`, `U`, `S`, align icons).
fn r_toggle(ui: &mut Ui, pal: &Palette, label: &str, family: egui::FontFamily, active: bool, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(22.0, 20.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(3), EXCEL_GREEN_SOFT);
        ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(0.9, EXCEL_GREEN), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(3), pal.card_hover);
    }
    let fg = if active { EXCEL_GREEN } else { pal.ink };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::new(11.5, family), fg);
    if label == "U" {
        let y = rect.center().y + 5.5;
        ui.painter().line_segment([Pos2::new(rect.center().x - 4.0, y), Pos2::new(rect.center().x + 4.0, y)], Stroke::new(1.1, fg));
    } else if label == "S" {
        let y = rect.center().y;
        ui.painter().line_segment([Pos2::new(rect.center().x - 4.5, y), Pos2::new(rect.center().x + 4.5, y)], Stroke::new(1.1, fg));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

fn r_icon(ui: &mut Ui, pal: &Palette, icon: IconKind, active: bool, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(22.0, 20.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(3), EXCEL_GREEN_SOFT);
        ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(0.8, EXCEL_GREEN), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(3), pal.card_hover);
    }
    draw_icon(ui.painter(), rect.shrink(4.0), icon, if active { EXCEL_GREEN } else { pal.ink });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

fn swatch(ui: &mut Ui, pal: &Palette, rgb: [u8; 3], tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::click());
    let stroke = if resp.hovered() { Stroke::new(1.4, EXCEL_GREEN) } else { Stroke::new(0.6, pal.divider) };
    ui.painter().rect_filled(rect, CornerRadius::same(2), Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    ui.painter().rect_stroke(rect, CornerRadius::same(2), stroke, StrokeKind::Inside);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

/// High-contrast MS Excel light/dark checkbox (explicit border so unchecked boxes are always visible).
fn r_check(ui: &mut Ui, pal: &Palette, val: &mut bool, label: &str) -> bool {
    let w = 22.0 + label.len() as f32 * 6.4;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(3), pal.card_hover);
    }
    let box_r = Rect::from_center_size(Pos2::new((rect.min.x + 9.0).round(), rect.center().y.round()), Vec2::splat(13.0));
    if *val {
        ui.painter().rect_filled(box_r, CornerRadius::same(2), EXCEL_GREEN);
        let c = box_r.center();
        let st = Stroke::new(1.6, Color32::WHITE);
        ui.painter().line_segment([c + Vec2::new(-3.2, 0.2), c + Vec2::new(-0.8, 2.8)], st);
        ui.painter().line_segment([c + Vec2::new(-0.8, 2.8), c + Vec2::new(3.5, -2.5)], st);
    } else {
        ui.painter().rect_filled(box_r, CornerRadius::same(2), if pal.is_dark { pal.card_alt } else { Color32::WHITE });
        ui.painter().rect_stroke(box_r, CornerRadius::same(2), Stroke::new(1.2, Color32::from_rgb(0x8A, 0x88, 0x86)), StrokeKind::Inside);
    }
    ui.painter().text(
        Pos2::new((rect.min.x + 20.0).round(), rect.center().y.round()),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.0),
        pal.ink,
    );
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        *val = !*val;
        true
    } else {
        false
    }
}

/// Compact themed dropdown button for Excel Chart categories (shares single active-menu ID
/// with `r_fn_menu`, uses crisp `pal.*` tokens, viewport clamp, and `CursorIcon::PointingHand`).
fn r_chart_menu(
    ui: &mut Ui,
    pal: &Palette,
    id: &'static str,
    label: &str,
    items: &[CalcChartType],
) -> Option<CalcChartType> {
    let active_green = if pal.is_dark {
        Color32::from_rgb(0x34, 0xD3, 0x99)
    } else {
        EXCEL_GREEN
    };
    let active_bg = if pal.is_dark {
        Color32::from_rgba_unmultiplied(0x34, 0xD3, 0x99, 44)
    } else {
        EXCEL_GREEN_SOFT
    };
    let w = (label.len() as f32 * 5.8 + 20.0).max(74.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::click());
    let active_menu_key = egui::Id::unique("bo-calc-active-fn-menu");
    let pop_id = egui::Id::unique(("bo-chart-menu", id));
    let is_open = ui.memory(|m| m.data.get_temp::<Option<egui::Id>>(active_menu_key).flatten() == Some(pop_id));
    if is_open {
        ui.painter().rect_filled(rect, CornerRadius::same(3), active_bg);
        ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(0.8, active_green), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(3), pal.card_hover);
    }
    ui.painter().text(
        Pos2::new((rect.min.x + 6.0).round(), rect.center().y.round()),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(10.6),
        if is_open { active_green } else { pal.ink },
    );
    let cc = Pos2::new((rect.max.x - 7.0).round(), rect.center().y.round());
    ui.painter().add(egui::Shape::convex_polygon(
        vec![cc + Vec2::new(-3.0, -1.5), cc + Vec2::new(3.0, -1.5), cc + Vec2::new(0.0, 2.0)],
        if is_open { active_green } else { pal.ink_muted },
        Stroke::NONE,
    ));

    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        ui.memory_mut(|m| {
            let next = if is_open { None } else { Some(pop_id) };
            m.data.insert_temp(active_menu_key, next);
        });
    }

    let mut picked = None;
    if is_open {
        let mut close = false;
        let screen = ui.ctx().content_rect();
        let est_w = 270.0;
        let est_h = (items.len() as f32 * 36.0 + 16.0).min(300.0);
        let pop_pos = Pos2::new(
            rect.min.x.clamp(screen.min.x + 4.0, (screen.max.x - est_w - 4.0).max(screen.min.x + 4.0)),
            (rect.max.y + 2.0).clamp(screen.min.y + 4.0, (screen.max.y - est_h - 4.0).max(screen.min.y + 4.0)),
        );
        let area_resp = egui::Area::new(pop_id.with("popup"))
            .fixed_pos(pop_pos)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .fill(if pal.is_dark { pal.card } else { Color32::WHITE })
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_width(248.0);
                        egui::ScrollArea::vertical()
                            .id_salt(("bo-chart-menu-scroll", id))
                            .max_height(280.0)
                            .show(ui, |ui| {
                                for &ct in items {
                                    let btn = egui::Button::new(
                                        egui::RichText::new(ct.short_label())
                                            .size(11.2)
                                            .strong()
                                            .color(active_green),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE);
                                    let row = ui.vertical(|ui| {
                                        let r = ui
                                            .add(btn)
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                        ui.label(
                                            egui::RichText::new(ct.description())
                                                .size(9.8)
                                                .color(pal.ink_muted),
                                        );
                                        ui.add_space(2.0);
                                        r
                                    });
                                    if row.inner.clicked() {
                                        picked = Some(ct);
                                        close = true;
                                    }
                                }
                            });
                    });
            });
        let clicked_outside = ui.input(|i| i.pointer.any_click())
            && !resp.hovered()
            && !area_resp
                .response
                .rect
                .contains(ui.input(|i| i.pointer.interact_pos().unwrap_or(Pos2::ZERO)));
        if close || clicked_outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.memory_mut(|m| {
                if m.data.get_temp::<Option<egui::Id>>(active_menu_key).flatten() == Some(pop_id) {
                    m.data.insert_temp::<Option<egui::Id>>(active_menu_key, None);
                }
            });
        }
    }
    picked
}

/// Large MS Excel Ribbon category dropdown menu (icon + label + crisp `▾` caret) for Function Library.
fn r_fn_menu(
    ui: &mut Ui,
    pal: &Palette,
    id: &'static str,
    icon: IconKind,
    tint: Color32,
    line1: &str,
    line2: &str,
    items: &[(&'static str, &'static str)],
) -> Option<&'static str> {
    let w = 54.0f32.max((line1.len().max(line2.len()) as f32) * 6.0 + 16.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::click());
    let active_green = if pal.is_dark {
        Color32::from_rgb(0x34, 0xD3, 0x99)
    } else {
        EXCEL_GREEN
    };
    let active_bg = if pal.is_dark {
        Color32::from_rgba_unmultiplied(0x34, 0xD3, 0x99, 44)
    } else {
        EXCEL_GREEN_SOFT
    };
    let active_menu_key = egui::Id::unique("bo-calc-active-fn-menu");
    let pop_id = egui::Id::unique(("bo-fn-menu", id));
    let is_open = ui.memory(|m| m.data.get_temp::<Option<egui::Id>>(active_menu_key).flatten() == Some(pop_id));
    if is_open {
        ui.painter().rect_filled(rect, CornerRadius::same(4), active_bg);
        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(0.8, active_green), StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), pal.card_hover);
        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(0.8, pal.divider), StrokeKind::Inside);
    }
    let ir = Rect::from_center_size(Pos2::new(rect.center().x.round(), (rect.min.y + 15.0).round()), Vec2::splat(20.0));
    draw_icon(ui.painter(), ir, icon, tint);
    if line2.is_empty() {
        ui.painter().text(Pos2::new(rect.center().x.round(), (rect.max.y - 16.0).round()), Align2::CENTER_CENTER, line1, FontId::proportional(10.8), pal.ink);
    } else {
        ui.painter().text(Pos2::new(rect.center().x.round(), (rect.max.y - 21.0).round()), Align2::CENTER_CENTER, line1, FontId::proportional(10.2), pal.ink);
        ui.painter().text(Pos2::new(rect.center().x.round(), (rect.max.y - 11.0).round()), Align2::CENTER_CENTER, line2, FontId::proportional(10.2), pal.ink);
    }
    // Tiny vector dropdown caret `▾`.
    let cc = Pos2::new(rect.center().x.round(), (rect.max.y - 4.0).round());
    ui.painter().add(egui::Shape::convex_polygon(
        vec![cc + Vec2::new(-3.0, -1.5), cc + Vec2::new(3.0, -1.5), cc + Vec2::new(0.0, 2.0)],
        pal.ink_muted,
        Stroke::NONE,
    ));

    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        ui.memory_mut(|m| {
            let next = if is_open { None } else { Some(pop_id) };
            m.data.insert_temp(active_menu_key, next);
        });
    }

    let mut picked = None;
    if is_open {
        let mut close = false;
        let screen = ui.ctx().content_rect();
        let est_w = 240.0;
        let est_h = (items.len() as f32 * 26.0 + 16.0).min(296.0);
        let pop_pos = Pos2::new(
            rect.min.x.clamp(screen.min.x + 4.0, (screen.max.x - est_w - 4.0).max(screen.min.x + 4.0)),
            (rect.max.y + 2.0).clamp(screen.min.y + 4.0, (screen.max.y - est_h - 4.0).max(screen.min.y + 4.0)),
        );
        let area_resp = egui::Area::new(pop_id.with("popup"))
            .fixed_pos(pop_pos)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .fill(if pal.is_dark { pal.card } else { Color32::WHITE })
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_width(210.0);
                        egui::ScrollArea::vertical()
                            .id_salt(("bo-fn-menu-scroll", id))
                            .max_height(280.0)
                            .show(ui, |ui| {
                                for &(fname, syntax) in items {
                                    let row = ui.horizontal(|ui| {
                                        let b = ui
                                            .button(
                                                egui::RichText::new(fname)
                                                    .size(11.4)
                                                    .strong()
                                                    .color(active_green),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                        ui.label(egui::RichText::new(syntax).size(10.2).color(pal.ink_muted));
                                        b
                                    });
                                    if row.inner.clicked() {
                                        picked = Some(fname);
                                        close = true;
                                    }
                                }
                            });
                    });
            });
        let clicked_outside = ui.input(|i| i.pointer.any_click())
            && !resp.hovered()
            && !area_resp.response.rect.contains(ui.input(|i| i.pointer.interact_pos().unwrap_or(Pos2::ZERO)));
        if close || clicked_outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.memory_mut(|m| {
                if m.data.get_temp::<Option<egui::Id>>(active_menu_key).flatten() == Some(pop_id) {
                    m.data.insert_temp::<Option<egui::Id>>(active_menu_key, None);
                }
            });
        }
    }
    picked
}

/// Render the sleek MS Excel Fluent Ribbon.
pub fn show_calc_ribbon(
    ui: &mut Ui,
    pal: &Palette,
    view: &mut CalcRibbonView,
) -> (Vec<CalcAction>, Option<String>, Option<String>, Option<String>) {
    let mut actions = Vec::new();
    let mut new_filter = None;
    let mut new_find = None;
    let mut new_note = None;

    let tab_bar_bg = if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF3, 0xF2, 0xF1) };
    let ribbon_bg = if pal.is_dark { pal.card } else { Color32::from_rgb(0xFA, 0xF9, 0xF8) };

    egui::Frame::NONE
        .fill(ribbon_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .show(ui, |ui| {
            // Top Excel tab strip (File pill in Excel Green + clean flat tabs + right engine badge).
            egui::Frame::NONE
                .fill(tab_bar_bg)
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let (file_r, file_resp) = ui.allocate_exact_size(Vec2::new(46.0, 22.0), Sense::click());
                        let fbg = if file_resp.hovered() { Color32::from_rgb(0x0B, 0x5E, 0x30) } else { EXCEL_GREEN };
                        ui.painter().rect_filled(file_r, CornerRadius::same(3), fbg);
                        ui.painter().text(file_r.center(), Align2::CENTER_CENTER, "File", FontId::proportional(11.2), Color32::WHITE);
                        if view.keytip_prefix.as_deref() == Some("") {
                            crate::calc_keytips::draw_keytip_badge(ui, file_r, "F");
                        }
                        if file_resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Open .xlsx / .ods / .xls / .csv (Ctrl+O)").clicked() {
                            actions.push(CalcAction::OpenFile);
                        }
                        ui.add_space(3.0);
                        if r_icon(ui, pal, IconKind::Undo, false, "Undo (Ctrl+Z)") {
                            actions.push(CalcAction::Undo);
                        }
                        if r_icon(ui, pal, IconKind::Redo, false, "Redo (Ctrl+Y)") {
                            actions.push(CalcAction::Redo);
                        }
                        ui.add_space(4.0);

                        for (tab, label) in CalcTab::ALL {
                            let active = view.active_tab == tab;
                            let tw = 18.0 + label.len() as f32 * 6.8;
                            let (tr, resp) = ui.allocate_exact_size(Vec2::new(tw, 24.0), Sense::click());
                            if active {
                                ui.painter().rect_filled(tr, CornerRadius::same(3), ribbon_bg);
                                ui.painter().line_segment(
                                    [Pos2::new(tr.min.x + 6.0, tr.max.y - 1.5), Pos2::new(tr.max.x - 6.0, tr.max.y - 1.5)],
                                    Stroke::new(2.2, EXCEL_GREEN),
                                );
                            } else if resp.hovered() {
                                ui.painter().rect_filled(tr, CornerRadius::same(3), pal.card_hover);
                            }
                            let tcol = if active { EXCEL_GREEN } else { pal.ink };
                            let fam = if active { egui::FontFamily::Name("bo-bold".into()) } else { egui::FontFamily::Proportional };
                            ui.painter().text(Pos2::new(tr.center().x.round(), tr.center().y.round()), Align2::CENTER_CENTER, label, FontId::new(12.0, fam), tcol);
                            if view.keytip_prefix.as_deref() == Some("") {
                                crate::calc_keytips::draw_keytip_badge(ui, tr, crate::calc_keytips::tab_keytip(tab));
                            }
                            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                view.active_tab = tab;
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (dot, txt) = if view.lo_busy {
                                (pal.saffron, "Recalculating…")
                            } else if view.lo_available {
                                (EXCEL_GREEN, view.lo_label.as_str())
                            } else {
                                (pal.accent, "Native + .xlsx")
                            };
                            ui.label(egui::RichText::new(txt).size(9.8).color(pal.ink_muted));
                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.2, dot);
                        });
                    });
                });

            // Live Excel KeyTip guidance bar whenever Alt/F10 sequence is active.
            if let Some(ref kp) = view.keytip_prefix {
                crate::calc_keytips::show_keytip_hint_bar(ui, pal, kp);
            }

            // Command strip body (fixed Excel Fluent height, never wraps vertically).
            if !view.ribbon_collapsed {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    egui::ScrollArea::horizontal()
                        .id_salt("bo-calc-fluent-scroll")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.set_min_height(74.0);
                                ui.spacing_mut().item_spacing.x = 6.0;
                                match view.active_tab {
                                    CalcTab::Home => {
                                        if fluent_group(ui, pal, "Clipboard", Some("Paste Special (Ctrl+Alt+V)"), |ui| {
                                            if r_large(ui, pal, IconKind::Paste, pal.saffron, "Paste", "", "Paste (Ctrl+V)") {
                                                actions.push(CalcAction::Paste);
                                            }
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::Cut, pal.ink, "Cut", false, "Cut (Ctrl+X)") {
                                                    actions.push(CalcAction::Cut);
                                                }
                                                if r_sm(ui, pal, IconKind::Copy, pal.ink, "Copy", false, "Copy (Ctrl+C)") {
                                                    actions.push(CalcAction::Copy);
                                                }
                                                if r_sm(ui, pal, IconKind::Painter, pal.saffron, "Painter", view.format_painter_active, "Copy cell formatting") {
                                                    actions.push(CalcAction::FormatPainter);
                                                }
                                            });
                                        }) {
                                            actions.push(CalcAction::OpenPasteSpecial);
                                        }

                                        if fluent_group(ui, pal, "Font", Some("Format Cells — Font (Ctrl+1)"), |ui| {
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    if r_toggle(ui, pal, "B", egui::FontFamily::Name("bo-bold".into()), view.cell_bold, "Bold (Ctrl+B)") {
                                                        actions.push(CalcAction::ToggleBold);
                                                    }
                                                    if r_toggle(ui, pal, "I", egui::FontFamily::Name("bo-italic".into()), view.cell_italic, "Italic (Ctrl+I)") {
                                                        actions.push(CalcAction::ToggleItalic);
                                                    }
                                                    if r_toggle(ui, pal, "U", egui::FontFamily::Proportional, view.cell_underline, "Underline (Ctrl+U)") {
                                                        actions.push(CalcAction::ToggleUnderline);
                                                    }
                                                    if r_toggle(ui, pal, "S", egui::FontFamily::Proportional, view.cell_strike, "Strikethrough") {
                                                        actions.push(CalcAction::ToggleStrike);
                                                    }
                                                    if r_icon(ui, pal, IconKind::Borders, false, "Toggle cell borders") {
                                                        actions.push(CalcAction::ToggleBorder);
                                                    }
                                                });
                                                ui.horizontal(|ui| {
                                                    ui.label(egui::RichText::new("Fill").size(9.2).color(pal.ink_muted));
                                                    for (rgb, tip) in [
                                                        ([0xFE, 0xF0, 0x8A], "Light Yellow"),
                                                        ([0xDC, 0xFC, 0xE7], "Soft Green"),
                                                        ([0xDB, 0xEA, 0xFE], "Soft Blue"),
                                                        ([0xFE, 0xE2, 0xE2], "Soft Red"),
                                                        ([0x10, 0x7C, 0x41], "Excel Green"),
                                                    ] {
                                                        if swatch(ui, pal, rgb, tip) {
                                                            actions.push(CalcAction::SetFillColor(Some(rgb)));
                                                        }
                                                    }
                                                    if r_icon(ui, pal, IconKind::Close, false, "No Fill") {
                                                        actions.push(CalcAction::SetFillColor(None));
                                                    }
                                                });
                                                ui.horizontal(|ui| {
                                                    ui.label(egui::RichText::new("Ink ").size(9.2).color(pal.ink_muted));
                                                    for (rgb, tip) in [
                                                        ([0x11, 0x18, 0x27], "Black"),
                                                        ([0xDC, 0x26, 0x26], "Red"),
                                                        ([0x10, 0x7C, 0x41], "Green"),
                                                        ([0x1D, 0x4E, 0xD8], "Blue"),
                                                        ([0xFF, 0xFF, 0xFF], "White"),
                                                    ] {
                                                        if swatch(ui, pal, rgb, tip) {
                                                            actions.push(CalcAction::SetTextColor(Some(rgb)));
                                                        }
                                                    }
                                                    if r_icon(ui, pal, IconKind::Close, false, "Auto Ink") {
                                                        actions.push(CalcAction::SetTextColor(None));
                                                    }
                                                });
                                            });
                                        }) {
                                            actions.push(CalcAction::OpenFormatCellsTab(FormatCellsTab::Font));
                                        }

                                        if fluent_group(ui, pal, "Alignment", Some("Format Cells — Alignment (Ctrl+1)"), |ui| {
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    if r_icon(ui, pal, IconKind::AlignLeft, false, "Align Left") {
                                                        actions.push(CalcAction::SetAlign(CalcHAlign::Left));
                                                    }
                                                    if r_icon(ui, pal, IconKind::AlignCenter, false, "Align Center") {
                                                        actions.push(CalcAction::SetAlign(CalcHAlign::Center));
                                                    }
                                                    if r_icon(ui, pal, IconKind::AlignRight, false, "Align Right") {
                                                        actions.push(CalcAction::SetAlign(CalcHAlign::Right));
                                                    }
                                                });
                                                if r_sm(ui, pal, IconKind::TextBox, pal.ink, "Wrap Text", view.cell_wrap, "Wrap long text") {
                                                    actions.push(CalcAction::ToggleWrap);
                                                }
                                                if r_sm(ui, pal, IconKind::Columns, EXCEL_GREEN, "Merge & Ctr", false, "Merge & Center selection") {
                                                    actions.push(CalcAction::MergeCenter);
                                                }
                                            });
                                        }) {
                                            actions.push(CalcAction::OpenFormatCellsTab(FormatCellsTab::Alignment));
                                        }

                                        if fluent_group(ui, pal, "Number", Some("Format Cells — Number (Ctrl+1)"), |ui| {
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    if r_sm(ui, pal, IconKind::Rupee, EXCEL_GREEN, "₹ INR", false, "Indian Rupee Lakh/Crore (Ctrl+Shift+4)") {
                                                        actions.push(CalcAction::SetFormat(CellFormat::InrCurrency));
                                                    }
                                                    if r_sm(ui, pal, IconKind::Chart, pal.ink, "%", false, "Percentage (Ctrl+Shift+5)") {
                                                        actions.push(CalcAction::SetFormat(CellFormat::Percent));
                                                    }
                                                });
                                                ui.horizontal(|ui| {
                                                    if r_sm(ui, pal, IconKind::Numbering, pal.ink, "0.00", false, "Number format (Ctrl+Shift+1)") {
                                                        actions.push(CalcAction::SetFormat(CellFormat::Number));
                                                    }
                                                    if r_sm(ui, pal, IconKind::Equation, pal.ink, "$ USD", false, "US Dollar format") {
                                                        actions.push(CalcAction::SetFormat(CellFormat::UsdCurrency));
                                                    }
                                                });
                                                ui.horizontal(|ui| {
                                                    if r_sm(ui, pal, IconKind::ClearFormat, pal.ink_muted, "General", false, "Reset format (Ctrl+Shift+`)") {
                                                        actions.push(CalcAction::SetFormat(CellFormat::General));
                                                    }
                                                    if r_sm(ui, pal, IconKind::TextBox, pal.ink_muted, "Text", false, "Store as literal text") {
                                                        actions.push(CalcAction::SetFormat(CellFormat::Text));
                                                    }
                                                });
                                            });
                                        }) {
                                            actions.push(CalcAction::OpenFormatCellsTab(FormatCellsTab::Number));
                                        }

                                        fluent_group(ui, pal, "Styles", None, |ui| {
                                            if r_large(ui, pal, IconKind::Palette, pal.saffron, "Cond.", "Format", "Conditional Formatting Rules (Data Bars, Color Scales, Icons)") {
                                                actions.push(CalcAction::OpenCondRules);
                                            }
                                            if r_large(ui, pal, IconKind::Table, EXCEL_GREEN, "Format", "as Table", "Format as Table with AutoFilter (Ctrl+T)") {
                                                actions.push(CalcAction::OpenFormatTable);
                                            }
                                        });

                                        fluent_group(ui, pal, "Cells", None, |ui| {
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::NewDoc, EXCEL_GREEN, "Insert Row", false, "Insert row above (rewrites formulas)") {
                                                    actions.push(CalcAction::InsertRow);
                                                }
                                                if r_sm(ui, pal, IconKind::Close, pal.danger, "Delete Row", false, "Delete active row") {
                                                    actions.push(CalcAction::DeleteRow);
                                                }
                                                if r_sm(ui, pal, IconKind::Columns, pal.ink, "Unmerge", false, "Unmerge cells") {
                                                    actions.push(CalcAction::Unmerge);
                                                }
                                            });
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::NewDoc, EXCEL_GREEN, "Insert Col", false, "Insert column left") {
                                                    actions.push(CalcAction::InsertCol);
                                                }
                                                if r_sm(ui, pal, IconKind::Close, pal.danger, "Delete Col", false, "Delete active column") {
                                                    actions.push(CalcAction::DeleteCol);
                                                }
                                                if r_sm(ui, pal, IconKind::ClearFormat, pal.ink_muted, "Clear", false, "Clear cell contents (Del)") {
                                                    actions.push(CalcAction::ClearCell);
                                                }
                                            });
                                        });

                                        fluent_group(ui, pal, "Editing", None, |ui| {
                                            if r_large(ui, pal, IconKind::Equation, EXCEL_GREEN, "AutoSum", "", "AutoSum (Alt+=)") {
                                                actions.push(CalcAction::AutoSum);
                                            }
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::CollapseDown, pal.ink, "Fill Down", false, "Fill Down (Ctrl+D)") {
                                                    actions.push(CalcAction::FillDown);
                                                }
                                                if r_sm(ui, pal, IconKind::Sort, pal.ink, "Sort A–Z", false, "Sort ascending") {
                                                    actions.push(CalcAction::SortAsc);
                                                }
                                                if r_sm(ui, pal, IconKind::Search, pal.accent, "Find", false, "Find & Replace (Ctrl+H)") {
                                                    actions.push(CalcAction::ToggleFindReplace);
                                                }
                                            });
                                        });

                                        fluent_group(ui, pal, "Save", None, |ui| {
                                            if r_large(ui, pal, IconKind::Save, EXCEL_GREEN, "Save", ".xlsx", "Save multi-sheet .xlsx (Ctrl+S)") {
                                                actions.push(CalcAction::SaveXlsx);
                                            }
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::ExportPdf, pal.danger, "PDF", false, "Export PDF (Ctrl+P)") {
                                                    actions.push(CalcAction::ExportPdf);
                                                }
                                                if r_sm(ui, pal, IconKind::Save, pal.ink_muted, ".ods", false, "Export .ods via LibreOffice") {
                                                    actions.push(CalcAction::SaveOds);
                                                }
                                                if r_sm(ui, pal, IconKind::Copy, pal.ink_muted, "CSV", false, "Copy sheet as CSV") {
                                                    actions.push(CalcAction::CopyCsv);
                                                }
                                            });
                                        });
                                    }
                                    CalcTab::Insert => {
                                        fluent_group(ui, pal, "Tables", None, |ui| {
                                            if r_large(ui, pal, IconKind::Grid, EXCEL_GREEN, "Pivot", "Table", "Open docked PivotTable Field Pane") {
                                                actions.push(CalcAction::OpenPivotPane);
                                            }
                                            if r_large(ui, pal, IconKind::Table, pal.accent, "Table", "", "Format as Table (Ctrl+T)") {
                                                actions.push(CalcAction::OpenFormatTable);
                                            }
                                            if r_large(ui, pal, IconKind::NewDoc, pal.ink, "New", "Sheet", "Add blank worksheet") {
                                                actions.push(CalcAction::NewSheet);
                                            }
                                        });
                                        if fluent_group(ui, pal, "Charts", Some("Full Chart Studio (28 Excel types)"), |ui| {
                                            if r_large(ui, pal, IconKind::Bolt, EXCEL_GREEN, "Recomm.", "Charts", "Recommended Charts based on selected data") {
                                                actions.push(CalcAction::OpenRecommendedCharts);
                                            }
                                            if r_large(ui, pal, IconKind::Chart, pal.accent, "Chart", "Studio…", "Open Chart Studio (28 Excel types, styles, palettes, labels, trendline)") {
                                                actions.push(CalcAction::OpenNewChart);
                                            }
                                            ui.vertical(|ui| {
                                                if let Some(k) = r_chart_menu(ui, pal, "col_bar", "Column / Bar", &[
                                                    CalcChartType::Column,
                                                    CalcChartType::StackedColumn,
                                                    CalcChartType::StackedColumn100,
                                                    CalcChartType::Bar,
                                                    CalcChartType::StackedBar,
                                                    CalcChartType::StackedBar100,
                                                ]) { actions.push(CalcAction::InsertChartType(k)); }
                                                if let Some(k) = r_chart_menu(ui, pal, "line_area", "Line / Area", &[
                                                    CalcChartType::Line,
                                                    CalcChartType::LineMarkers,
                                                    CalcChartType::StackedLine,
                                                    CalcChartType::Area,
                                                    CalcChartType::StackedArea,
                                                    CalcChartType::StackedArea100,
                                                ]) { actions.push(CalcAction::InsertChartType(k)); }
                                                if let Some(k) = r_chart_menu(ui, pal, "pie_donut", "Pie / Donut", &[
                                                    CalcChartType::Pie,
                                                    CalcChartType::ExplodedPie,
                                                    CalcChartType::Doughnut,
                                                ]) { actions.push(CalcAction::InsertChartType(k)); }
                                            });
                                            ui.vertical(|ui| {
                                                if let Some(k) = r_chart_menu(ui, pal, "xy_bubble", "Scatter / Bubble", &[
                                                    CalcChartType::Scatter,
                                                    CalcChartType::ScatterLines,
                                                    CalcChartType::Bubble,
                                                ]) { actions.push(CalcAction::InsertChartType(k)); }
                                                if let Some(k) = r_chart_menu(ui, pal, "stock_radar", "Stock / Radar", &[
                                                    CalcChartType::StockHlc,
                                                    CalcChartType::Radar,
                                                    CalcChartType::RadarFilled,
                                                ]) { actions.push(CalcAction::InsertChartType(k)); }
                                                if let Some(k) = r_chart_menu(ui, pal, "hierarchy", "Hierarchy", &[
                                                    CalcChartType::Treemap,
                                                    CalcChartType::Sunburst,
                                                ]) { actions.push(CalcAction::InsertChartType(k)); }
                                            });
                                            ui.vertical(|ui| {
                                                if let Some(k) = r_chart_menu(ui, pal, "stat", "Statistical", &[
                                                    CalcChartType::Histogram,
                                                    CalcChartType::BoxWhisker,
                                                ]) { actions.push(CalcAction::InsertChartType(k)); }
                                                if let Some(k) = r_chart_menu(ui, pal, "special", "Waterfall / Combo", &[
                                                    CalcChartType::Waterfall,
                                                    CalcChartType::Funnel,
                                                    CalcChartType::Combo,
                                                ]) { actions.push(CalcAction::InsertChartType(k)); }
                                            });
                                        }) {
                                            actions.push(CalcAction::OpenNewChart);
                                        }
                                        fluent_group(ui, pal, "Sparklines", None, |ui| {
                                            if r_large(ui, pal, IconKind::Chart, EXCEL_GREEN, "Line", "", "Insert in-cell Line sparkline") {
                                                actions.push(CalcAction::InsertSparkline(SparklineKind::Line));
                                            }
                                            if r_large(ui, pal, IconKind::Columns, pal.accent, "Column", "", "Insert in-cell Column sparkline") {
                                                actions.push(CalcAction::InsertSparkline(SparklineKind::Column));
                                            }
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::Sort, pal.saffron, "Win/Loss", false, "Insert in-cell Win/Loss sparkline") {
                                                    actions.push(CalcAction::InsertSparkline(SparklineKind::WinLoss));
                                                }
                                                if r_sm(ui, pal, IconKind::Close, pal.ink_muted, "Clear", false, "Clear sparklines in selection") {
                                                    actions.push(CalcAction::ClearSparklines);
                                                }
                                            });
                                        });
                                        fluent_group(ui, pal, "Filters", None, |ui| {
                                            if r_large(ui, pal, IconKind::Search, EXCEL_GREEN, "Slicer", "", "Insert interactive floating Slicer for active table") {
                                                actions.push(CalcAction::InsertSlicer);
                                            }
                                        });
                                        fluent_group(ui, pal, "Indian Templates", None, |ui| {
                                            if r_large(ui, pal, IconKind::Rupee, EXCEL_GREEN, "GST", "Ledger", "Insert GST calculation sheet") {
                                                actions.push(CalcAction::InsertGstTemplate);
                                            }
                                            if r_large(ui, pal, IconKind::Table, pal.saffron, "Salary", "Slip", "Insert payroll template") {
                                                actions.push(CalcAction::InsertSalaryTemplate);
                                            }
                                            if r_large(ui, pal, IconKind::Calendar, pal.accent, "Date", "(IN)", "Insert DD/MM/YYYY (Ctrl+;)") {
                                                actions.push(CalcAction::InsertDate);
                                            }
                                        });
                                    }
                                    CalcTab::PageLayout => {
                                        if fluent_group(ui, pal, "Page Setup", Some("Full Page Setup dialog"), |ui| {
                                            if r_large(ui, pal, IconKind::Orientation, pal.accent, "Portrait", "", "Portrait orientation") {
                                                actions.push(CalcAction::SetPageSetup("Portrait"));
                                            }
                                            if r_large(ui, pal, IconKind::LandscapeIcon, pal.saffron, "Landscape", "", "Landscape orientation") {
                                                actions.push(CalcAction::SetPageSetup("Landscape"));
                                            }
                                            if r_large(ui, pal, IconKind::Margins, EXCEL_GREEN, "A4", "(India)", "A4 paper size") {
                                                actions.push(CalcAction::SetPageSetup("A4 (India)"));
                                            }
                                            if r_large(ui, pal, IconKind::Settings, pal.ink, "Setup…", "", "Margins, Print Area & Headers") {
                                                actions.push(CalcAction::OpenPageSetup);
                                            }
                                        }) {
                                            actions.push(CalcAction::OpenPageSetup);
                                        }
                                        fluent_group(ui, pal, "Print & Preview", None, |ui| {
                                            if r_large(ui, pal, IconKind::Print, EXCEL_GREEN, "Print", "Preview", "Live A4/Letter/Legal Print Preview") {
                                                actions.push(CalcAction::OpenPrintPreview);
                                            }
                                            if r_large(ui, pal, IconKind::ExportPdf, pal.danger, "Export", "PDF", "Export PDF via LibreOffice") {
                                                actions.push(CalcAction::ExportPdf);
                                            }
                                            ui.vertical(|ui| {
                                                if r_check(ui, pal, &mut view.show_gridlines, "Gridlines") { actions.push(CalcAction::ToggleGridlines); }
                                                if r_check(ui, pal, &mut view.show_headings, "Headings") { actions.push(CalcAction::ToggleHeadings); }
                                                if r_check(ui, pal, &mut view.rtl, "RTL Sheet") { actions.push(CalcAction::ToggleRtl); }
                                            });
                                        });
                                    }
                                    CalcTab::Formulas => {
                                        fluent_group(ui, pal, "Insert", None, |ui| {
                                            if r_large(ui, pal, IconKind::Equation, EXCEL_GREEN, "Insert", "Function", "Insert Function Wizard (Shift+F3)") {
                                                actions.push(CalcAction::OpenFunctionWizard);
                                            }
                                        });
                                        fluent_group(ui, pal, "Function Library", None, |ui| {
                                            if let Some(f) = r_fn_menu(ui, pal, "autosum", IconKind::Equation, EXCEL_GREEN, "AutoSum", "", &[
                                                ("SUM", "Add values in a range"),
                                                ("SUMIF", "Conditional sum"),
                                                ("SUMIFS", "Multi-criteria sum"),
                                                ("SUMPRODUCT", "Multiply & sum arrays"),
                                                ("AVERAGE", "Arithmetic mean"),
                                                ("AVERAGEIFS", "Multi-criteria mean"),
                                                ("COUNT", "Count numeric cells"),
                                                ("COUNTIF", "Conditional count"),
                                                ("COUNTIFS", "Multi-criteria count"),
                                                ("COUNTA", "Count non-empty cells"),
                                                ("COUNTBLANK", "Count blank cells"),
                                                ("MEDIAN", "Middle value"),
                                                ("STDEV.S", "Sample std deviation"),
                                                ("LARGE", "K-th largest value"),
                                                ("SMALL", "K-th smallest value"),
                                                ("MIN", "Minimum value"),
                                                ("MAX", "Maximum value"),
                                                ("SPARKLINE", "In-cell mini vector chart"),
                                            ]) {
                                                actions.push(CalcAction::InsertFunction(f));
                                            }
                                            if let Some(f) = r_fn_menu(ui, pal, "logical", IconKind::DocCheck, pal.accent, "Logical", "", &[
                                                ("IF", "IF(cond, yes, no)"),
                                                ("IFS", "Multi-branch IF"),
                                                ("SWITCH", "Match expression cases"),
                                                ("AND", "All conditions true"),
                                                ("OR", "Any condition true"),
                                                ("XOR", "Exclusive OR"),
                                                ("NOT", "Negate boolean"),
                                                ("IFERROR", "Fallback on error"),
                                                ("IFNA", "Fallback on #N/A"),
                                                ("ISBLANK", "Check if cell is empty"),
                                                ("ISNUMBER", "Check if numeric"),
                                            ]) {
                                                actions.push(CalcAction::InsertFunction(f));
                                            }
                                            if let Some(f) = r_fn_menu(ui, pal, "lookup", IconKind::Search, Color32::from_rgb(0x93, 0x33, 0xEA), "Lookup &", "Ref", &[
                                                ("XLOOKUP", "Modern flexible lookup"),
                                                ("XMATCH", "Modern match index"),
                                                ("VLOOKUP", "Vertical table lookup"),
                                                ("HLOOKUP", "Horizontal table lookup"),
                                                ("INDEX", "Value by position"),
                                                ("MATCH", "Find item index"),
                                                ("CHOOSE", "Pick value by index"),
                                                ("FILTER", "Filter range by condition"),
                                                ("SORT", "Sort values"),
                                                ("UNIQUE", "Unique distinct values"),
                                                ("SEQUENCE", "Generate number series"),
                                                ("ROW", "Row number"),
                                                ("COLUMN", "Column number"),
                                            ]) {
                                                actions.push(CalcAction::InsertFunction(f));
                                            }
                                            if let Some(f) = r_fn_menu(ui, pal, "finance", IconKind::Chart, pal.saffron, "Financial", "", &[
                                                ("PMT", "Loan / EMI payment"),
                                                ("FV", "Future value"),
                                                ("PV", "Present value"),
                                                ("NPER", "Number of periods"),
                                                ("NPV", "Net present value"),
                                                ("SLN", "Straight-line depreciation"),
                                            ]) {
                                                actions.push(CalcAction::InsertFunction(f));
                                            }
                                            if let Some(f) = r_fn_menu(ui, pal, "math", IconKind::Numbering, Color32::from_rgb(0x0D, 0x94, 0x88), "Math &", "Text", &[
                                                ("ROUND", "Round to digits"),
                                                ("ROUNDUP", "Round away from zero"),
                                                ("ROUNDDOWN", "Round toward zero"),
                                                ("CEILING", "Round up to multiple"),
                                                ("FLOOR", "Round down to multiple"),
                                                ("INT", "Round down to integer"),
                                                ("MOD", "Remainder"),
                                                ("POWER", "Exponentiation"),
                                                ("SQRT", "Square root"),
                                                ("ABS", "Absolute value"),
                                                ("CONCAT", "Join text strings"),
                                                ("TEXTJOIN", "Join with delimiter"),
                                                ("LEFT", "Left substring"),
                                                ("RIGHT", "Right substring"),
                                                ("MID", "Middle substring"),
                                                ("DATE", "Build date serial"),
                                                ("TODAY", "Current date"),
                                                ("EOMONTH", "End of month"),
                                                ("DATEDIF", "Difference between dates"),
                                            ]) {
                                                actions.push(CalcAction::InsertFunction(f));
                                            }
                                            if let Some(f) = r_fn_menu(ui, pal, "gst", IconKind::Rupee, EXCEL_GREEN, "GST &", "India", &[
                                                ("GST", "GST(amount, rate%)"),
                                                ("CGST", "Central GST (half)"),
                                                ("SGST", "State GST (half)"),
                                                ("IGST", "Integrated GST"),
                                                ("RUPEES", "Amount in Indian words"),
                                            ]) {
                                                actions.push(CalcAction::InsertFunction(f));
                                            }
                                        });
                                        fluent_group(ui, pal, "Formula Auditing", None, |ui| {
                                            ui.vertical(|ui| {
                                                if r_check(ui, pal, &mut view.show_formulas, "Show Formulas") {
                                                    actions.push(CalcAction::ToggleShowFormulas);
                                                }
                                                if r_check(ui, pal, &mut view.trace_formulas, "Highlight Formulas") {
                                                    actions.push(CalcAction::ToggleTraceFormulas);
                                                }
                                            });
                                            ui.vertical(|ui| {
                                                let tp_lbl = if view.trace_precedents { "● Precedents" } else { "Trace Precedents" };
                                                if ui.small_button(tp_lbl).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Draw blue arrows from precedent cells to active cell").clicked() {
                                                    actions.push(CalcAction::TracePrecedents);
                                                }
                                                let td_lbl = if view.trace_dependents { "● Dependents" } else { "Trace Dependents" };
                                                if ui.small_button(td_lbl).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Draw blue arrows from active cell to dependent formulas").clicked() {
                                                    actions.push(CalcAction::TraceDependents);
                                                }
                                                if ui.small_button("Remove Arrows").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Clear formula auditing arrows").clicked() {
                                                    actions.push(CalcAction::RemoveArrows);
                                                }
                                            });
                                        });
                                        fluent_group(ui, pal, "Calculation", None, |ui| {
                                            if r_large(ui, pal, IconKind::Bolt, EXCEL_GREEN, "Calc Now", "(F9)", "Recalculate multi-sheet workbook via LibreOffice") {
                                                actions.push(CalcAction::RecalcLo);
                                            }
                                        });
                                    }
                                    CalcTab::Data => {
                                        fluent_group(ui, pal, "Get & Transform Data", None, |ui| {
                                            if r_large(ui, pal, IconKind::Open, EXCEL_GREEN, "From", "CSV", "Import CSV / TSV file into a new sheet") {
                                                actions.push(CalcAction::GetDataCsv);
                                            }
                                            if r_large(ui, pal, IconKind::Table, pal.accent, "From", "JSON", "Import JSON array into a new sheet") {
                                                actions.push(CalcAction::GetDataJson);
                                            }
                                            if r_large(ui, pal, IconKind::Bolt, pal.saffron, "Refresh", "All", "Recalculate all formulas, pivots & filters") {
                                                actions.push(CalcAction::RefreshAll);
                                            }
                                        });
                                        fluent_group(ui, pal, "Sort & Filter", None, |ui| {
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::Sort, EXCEL_GREEN, "Sort A–Z", false, "Sort ascending") {
                                                    actions.push(CalcAction::SortAsc);
                                                }
                                                if r_sm(ui, pal, IconKind::Sort, pal.ink, "Sort Z–A", false, "Sort descending") {
                                                    actions.push(CalcAction::SortDesc);
                                                }
                                                if r_sm(ui, pal, IconKind::Sort, pal.accent, "Multi-Sort", false, "Up to 4 sort levels") {
                                                    actions.push(CalcAction::OpenMultiSort);
                                                }
                                            });
                                            if r_large(ui, pal, IconKind::Search, EXCEL_GREEN, "Filter", "", "Toggle per-column AutoFilter dropdowns") {
                                                actions.push(CalcAction::ToggleAutoFilter);
                                            }
                                            ui.vertical(|ui| {
                                                let r = ui.add(egui::TextEdit::singleline(&mut view.filter_text).hint_text("Quick filter…").desired_width(116.0));
                                                if r.changed() { new_filter = Some(view.filter_text.clone()); }
                                                if r_sm(ui, pal, IconKind::Close, pal.ink_muted, "Clear Filters", false, "Clear all column filters") {
                                                    actions.push(CalcAction::ClearAllFilters);
                                                }
                                                if r_sm(ui, pal, IconKind::Bolt, pal.accent, "Reapply", false, "Reapply active filters & sort") {
                                                    actions.push(CalcAction::ReapplyFilter);
                                                }
                                            });
                                        });
                                        fluent_group(ui, pal, "Data Tools", None, |ui| {
                                            if r_large(ui, pal, IconKind::Columns, pal.accent, "Text to", "Columns", "Split text into multiple columns") {
                                                actions.push(CalcAction::OpenTextToColumns);
                                            }
                                            if r_large(ui, pal, IconKind::Bolt, EXCEL_GREEN, "Flash", "Fill", "Automatically fill values from example pattern (Ctrl+E)") {
                                                actions.push(CalcAction::FlashFill);
                                            }
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::DocCheck, pal.danger, "Remove Dupes", false, "Remove duplicate rows from selection") {
                                                    actions.push(CalcAction::OpenRemoveDupes);
                                                }
                                                if r_sm(ui, pal, IconKind::DocCheck, EXCEL_GREEN, "Validation", false, "Dropdown lists & number validation rules") {
                                                    actions.push(CalcAction::OpenValidation);
                                                }
                                                if r_sm(ui, pal, IconKind::Grid, pal.saffron, "Consolidate", false, "Combine multiple ranges with Sum/Avg/Count/Min/Max") {
                                                    actions.push(CalcAction::OpenConsolidate);
                                                }
                                            });
                                        });
                                        fluent_group(ui, pal, "Forecast", None, |ui| {
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::Settings, pal.accent, "Scenarios", false, "What-If Scenario Manager") {
                                                    actions.push(CalcAction::OpenScenarioManager);
                                                }
                                                if r_sm(ui, pal, IconKind::Bolt, pal.saffron, "Goal Seek", false, "What-If numerical solver") {
                                                    actions.push(CalcAction::OpenGoalSeek);
                                                }
                                                if r_sm(ui, pal, IconKind::Table, EXCEL_GREEN, "Data Table", false, "1-var & 2-var What-If Data Table") {
                                                    actions.push(CalcAction::OpenDataTable);
                                                }
                                            });
                                            if r_large(ui, pal, IconKind::Chart, pal.accent, "Forecast", "Sheet", "Create linear/exponential forecast with confidence bounds") {
                                                actions.push(CalcAction::OpenForecastSheet);
                                            }
                                        });
                                        fluent_group(ui, pal, "Outline", None, |ui| {
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::CollapseDown, EXCEL_GREEN, "Group R", false, "Group selected rows") {
                                                    actions.push(CalcAction::GroupRows);
                                                }
                                                if r_sm(ui, pal, IconKind::Close, pal.ink_muted, "Ungroup R", false, "Ungroup selected rows") {
                                                    actions.push(CalcAction::UngroupRows);
                                                }
                                                if r_sm(ui, pal, IconKind::Equation, EXCEL_GREEN, "Subtotal", false, "Insert subtotal rows & outline groups") {
                                                    actions.push(CalcAction::OpenSubtotal);
                                                }
                                            });
                                            ui.vertical(|ui| {
                                                if r_sm(ui, pal, IconKind::Columns, pal.accent, "Group C", false, "Group selected columns") {
                                                    actions.push(CalcAction::GroupCols);
                                                }
                                                if r_sm(ui, pal, IconKind::Close, pal.ink_muted, "Ungroup C", false, "Ungroup selected columns") {
                                                    actions.push(CalcAction::UngroupCols);
                                                }
                                                ui.horizontal(|ui| {
                                                    if ui.small_button("Show").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Expand all outline detail").clicked() {
                                                        actions.push(CalcAction::ShowAllDetail);
                                                    }
                                                    if ui.small_button("Hide").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Collapse all outline detail").clicked() {
                                                        actions.push(CalcAction::HideAllDetail);
                                                    }
                                                });
                                            });
                                        });
                                    }
                                    CalcTab::Review => {
                                        fluent_group(ui, pal, "Notes & Comments", None, |ui| {
                                            ui.vertical(|ui| {
                                                ui.label(egui::RichText::new("Active Cell Note").size(9.8).color(pal.ink_muted));
                                                let nr = ui.add(egui::TextEdit::singleline(&mut view.note_draft).hint_text("Attach note to active cell…").desired_width(220.0));
                                                if nr.changed() { new_note = Some(view.note_draft.clone()); }
                                            });
                                        });
                                        fluent_group(ui, pal, "Protect", None, |ui| {
                                            ui.vertical(|ui| {
                                                if r_check(ui, pal, &mut view.protected, "Protect Sheet") { actions.push(CalcAction::ToggleProtectSheet); }
                                                if r_sm(ui, pal, IconKind::DocCheck, EXCEL_GREEN, "Stats", false, "Workbook statistics") {
                                                    actions.push(CalcAction::ShowStats);
                                                }
                                            });
                                        });
                                    }
                                    CalcTab::View => {
                                        fluent_group(ui, pal, "Workbook Views", None, |ui| {
                                            ui.vertical(|ui| {
                                                if r_check(ui, pal, &mut view.page_break_preview, "Page Break Preview") { actions.push(CalcAction::TogglePageBreakPreview); }
                                                if r_check(ui, pal, &mut view.show_formula_bar, "Formula Bar") { actions.push(CalcAction::ToggleFormulaBar); }
                                                if r_check(ui, pal, &mut view.show_gridlines, "Gridlines") { actions.push(CalcAction::ToggleGridlines); }
                                            });
                                        });
                                        fluent_group(ui, pal, "Freeze Panes", None, |ui| {
                                            ui.vertical(|ui| {
                                                if r_check(ui, pal, &mut view.freeze_top_row, "Freeze Top Row") { actions.push(CalcAction::ToggleFreezeTopRow); }
                                                if r_check(ui, pal, &mut view.freeze_first_col, "Freeze First Col") { actions.push(CalcAction::ToggleFreezeFirstCol); }
                                            });
                                            ui.vertical(|ui| {
                                                if ui.small_button("Freeze at Cell").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Freeze all rows above and columns left of the active cell").clicked() {
                                                    actions.push(CalcAction::FreezePanesAtActive);
                                                }
                                                if ui.small_button("Unfreeze Panes").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Unlock all frozen rows and columns").clicked() {
                                                    actions.push(CalcAction::UnfreezePanes);
                                                }
                                                ui.horizontal(|ui| {
                                                    if ui.small_button("Hide R").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Hide selected row(s) (Ctrl+9)").clicked() {
                                                        actions.push(CalcAction::HideRows);
                                                    }
                                                    if ui.small_button("Unhide R").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Unhide rows (Ctrl+Shift+9)").clicked() {
                                                        actions.push(CalcAction::UnhideRows);
                                                    }
                                                });
                                            });
                                            ui.vertical(|ui| {
                                                if ui.small_button("Hide Col").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Hide selected column(s) (Ctrl+0)").clicked() {
                                                    actions.push(CalcAction::HideCols);
                                                }
                                                if ui.small_button("Unhide Col").on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Unhide columns (Ctrl+Shift+0)").clicked() {
                                                    actions.push(CalcAction::UnhideCols);
                                                }
                                            });
                                        });
                                        fluent_group(ui, pal, "Zoom & Search", None, |ui| {
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    for z in [75, 100, 125, 150] {
                                                        if ui.small_button(format!("{z}%")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                                            actions.push(CalcAction::SetZoom(z));
                                                        }
                                                    }
                                                });
                                                let fr = ui.add(egui::TextEdit::singleline(&mut view.find_text).hint_text("Highlight match…").desired_width(140.0));
                                                if fr.changed() { new_find = Some(view.find_text.clone()); }
                                            });
                                        });
                                    }
                                    CalcTab::Automate => {
                                        fluent_group(ui, pal, "VBA Macros (Tiers 1–3)", None, |ui| {
                                            if r_large(ui, pal, IconKind::Bolt, EXCEL_GREEN, "Visual", "Basic", "Open VBA Macro Editor & Source Viewer (Alt+F11)") {
                                                actions.push(CalcAction::OpenVbaIde);
                                            }
                                            if r_large(ui, pal, IconKind::Settings, pal.accent, "Macros", "", "Run / Manage VBA Macros (Alt+F8)") {
                                                actions.push(CalcAction::OpenMacrosDialog);
                                            }
                                            if r_large(ui, pal, IconKind::DocCheck, pal.danger, "Record", "Macro", "Start / Stop recording actions into VBA code") {
                                                actions.push(CalcAction::ToggleRecordMacro);
                                            }
                                        });
                                        fluent_group(ui, pal, "Bharat Scripts (1-Click Macros)", None, |ui| {
                                            if r_large(ui, pal, IconKind::Rupee, EXCEL_GREEN, "Format", "All ₹", "Auto-format all numeric columns as ₹ INR") {
                                                actions.push(CalcAction::ScriptAutoFormatInr);
                                            }
                                            if r_large(ui, pal, IconKind::ClearFormat, pal.accent, "Trim", "Spaces", "Clean leading/trailing whitespace") {
                                                actions.push(CalcAction::ScriptTrimWhitespace);
                                            }
                                            if r_large(ui, pal, IconKind::DocCheck, pal.danger, "Find", "Errors", "Highlight #ERR / #DIV/0! cells") {
                                                actions.push(CalcAction::ScriptHighlightErrors);
                                            }
                                            if r_large(ui, pal, IconKind::Bolt, pal.saffron, "GST", "Scan", "Basic formula-error scan (full GST rule audit not yet implemented)") {
                                                actions.push(CalcAction::ScriptGstCheck);
                                            }
                                        });
                                    }
                                }
                            });
                        });
                });
            }
        });

    (actions, new_filter, new_find, new_note)
}
