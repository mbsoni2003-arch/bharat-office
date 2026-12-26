//! All **7 contextual tabs** matching MS Office & WordCraft:
//! `Table Design`, `Table Layout`, `Picture Format`, `Shape Format`,
//! `Equation`, `Chart Design`, and `SmartArt Design`.

use bharat_design::{Palette, ribbon_group};
use bharat_icons::IconKind;
use egui::{Color32, Ui};
use serde_json::json;

use crate::RibbonAction;
use crate::galleries::quick_symbol_strip;
use crate::helpers::{cmd, cmd_p, large_btn, small_row, small_row_tinted, swatch_btn};
use wordcraft_engine::Session;

const MATH_SYMBOLS: &[(&str, &str)] = &[
    ("α", "Alpha"), ("β", "Beta"), ("γ", "Gamma"), ("θ", "Theta"),
    ("π", "Pi"), ("∑", "Sum"), ("∫", "Integral"), ("√", "Square root"),
    ("∞", "Infinity"), ("≠", "Not equal"), ("≤", "Less/equal"), ("≥", "Greater/equal"),
];

pub fn show_table_design(ui: &mut Ui, pal: &Palette, session: &Session, actions: &mut Vec<RibbonAction>) {
    let look = session
        .sel
        .focus
        .path
        .cell()
        .and_then(|(tp, _, _)| session.doc.table(session.sel.focus.story, &tp))
        .map(|t| t.props.look)
        .unwrap_or_default();
    ribbon_group(ui, "Table Style Options", pal, |ui| {
        ui.vertical(|ui| {
            let mut header_row = look.header_row;
            if ui.checkbox(&mut header_row, "Header Row").on_hover_text("Special formatting for first row").changed() {
                cmd_p(actions, "table.look", json!({"headerRow": header_row}));
            }
            let mut total_row = look.total_row;
            if ui.checkbox(&mut total_row, "Total Row").on_hover_text("Special formatting for last row").changed() {
                cmd_p(actions, "table.look", json!({"totalRow": total_row}));
            }
            let mut banded_rows = look.banded_rows;
            if ui.checkbox(&mut banded_rows, "Banded Rows").on_hover_text("Alternate row shading").changed() {
                cmd_p(actions, "table.look", json!({"bandedRows": banded_rows}));
            }
        });
        ui.vertical(|ui| {
            let mut first_col = look.first_column;
            if ui.checkbox(&mut first_col, "First Column").on_hover_text("Special formatting for first column").changed() {
                cmd_p(actions, "table.look", json!({"firstColumn": first_col}));
            }
            let mut last_col = look.last_column;
            if ui.checkbox(&mut last_col, "Last Column").on_hover_text("Special formatting for last column").changed() {
                cmd_p(actions, "table.look", json!({"lastColumn": last_col}));
            }
            let mut banded_cols = look.banded_columns;
            if ui.checkbox(&mut banded_cols, "Banded Columns").on_hover_text("Alternate column shading").changed() {
                cmd_p(actions, "table.look", json!({"bandedColumns": banded_cols}));
            }
        });
    });
    ribbon_group(ui, "Table Styles", pal, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (style_id, name, hdr_col, band_col, grid_only) in [
                ("PlainTable1", "Plain Table 1", Color32::from_rgb(0xE2, 0xE8, 0xF0), Color32::from_rgb(0xF2, 0xF2, 0xF2), true),
                ("GridTable1Light", "Grid Table 1 Light", Color32::WHITE, Color32::WHITE, true),
                ("GridTable4AccentBlue", "Grid Table 4 – Blue", Color32::from_rgb(0x15, 0x60, 0x82), Color32::from_rgb(0xC1, 0xE4, 0xF5), false),
                ("GridTable4AccentOrange", "Grid Table 4 – Orange", Color32::from_rgb(0xE9, 0x71, 0x32), Color32::from_rgb(0xFB, 0xE2, 0xD5), false),
                ("GridTable4AccentGreen", "Grid Table 4 – Green", Color32::from_rgb(0x19, 0x6B, 0x24), Color32::from_rgb(0xC1, 0xF0, 0xC8), false),
                ("GridTable4AccentPurple", "Grid Table 4 – Purple", Color32::from_rgb(0x71, 0x2E, 0x8D), Color32::from_rgb(0xE5, 0xD2, 0xEE), false),
                ("ListTable3AccentBlue", "List Table 3 – Blue", Color32::from_rgb(0x15, 0x60, 0x82), Color32::WHITE, false),
                ("ListTable3AccentOrange", "List Table 3 – Orange", Color32::from_rgb(0xE9, 0x71, 0x32), Color32::WHITE, false),
            ] {
                let (rect, resp) = ui.allocate_exact_size(egui::Vec2::new(40.0, 44.0), egui::Sense::click());
                ui.painter().rect_filled(rect, egui::CornerRadius::same(4), Color32::WHITE);
                // Header row bar.
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(rect.min, egui::Vec2::new(rect.width(), 11.0)),
                    egui::CornerRadius::same(3),
                    hdr_col,
                );
                // Banded preview stripe.
                if !grid_only {
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(egui::Pos2::new(rect.min.x + 1.0, rect.min.y + 21.0), egui::Vec2::new(rect.width() - 2.0, 9.0)),
                        egui::CornerRadius::ZERO,
                        band_col,
                    );
                }
                for ry in [11.0, 21.0, 31.0] {
                    ui.painter().line_segment(
                        [egui::Pos2::new(rect.min.x + 1.0, rect.min.y + ry), egui::Pos2::new(rect.max.x - 1.0, rect.min.y + ry)],
                        egui::Stroke::new(0.7, Color32::from_black_alpha(50)),
                    );
                }
                if style_id.starts_with("Grid") || style_id == "PlainTable1" {
                    for cx in [14.0, 27.0] {
                        ui.painter().line_segment(
                            [egui::Pos2::new(rect.min.x + cx, rect.min.y + 11.0), egui::Pos2::new(rect.min.x + cx, rect.max.y - 1.0)],
                            egui::Stroke::new(0.6, Color32::from_black_alpha(38)),
                        );
                    }
                }
                let brd = if resp.hovered() {
                    egui::Stroke::new(1.8, pal.saffron)
                } else {
                    egui::Stroke::new(0.9, pal.border)
                };
                ui.painter().rect_stroke(rect, egui::CornerRadius::same(4), brd, egui::StrokeKind::Inside);
                if resp.on_hover_text(format!("Apply {name}")).clicked() {
                    cmd_p(actions, "table.style", json!({"style": style_id}));
                }
            }
        });
    });
    ribbon_group(ui, "Shading", pal, |ui| {
        ui.horizontal(|ui| {
            for (name, hex, [r, g, b]) in [
                ("White", "FFFFFF", [0xFF, 0xFF, 0xFF]),
                ("Navy Tint", "E6EEFA", [0xE6, 0xEE, 0xFA]),
                ("Saffron Tint", "FFF1E0", [0xFF, 0xF1, 0xE0]),
                ("Green Tint", "E3F5E6", [0xE3, 0xF5, 0xE6]),
                ("Slate", "F1F5F9", [0xF1, 0xF5, 0xF9]),
                ("Ashoka Navy", "0F337D", [0x0F, 0x33, 0x7D]),
            ] {
                if swatch_btn(ui, Color32::from_rgb(r, g, b), name, pal) {
                    cmd_p(actions, "table.shading", json!({"color": hex}));
                }
            }
        });
        if ui.small_button("Clear Shading").clicked() {
            cmd_p(actions, "table.shading", json!({"color": serde_json::Value::Null}));
        }
    });
    ribbon_group(ui, "Borders", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Borders, "All Borders", "Apply all cell borders") {
                cmd_p(actions, "table.borders", json!({"kind": "all"}));
            }
            if small_row(ui, pal, IconKind::Borders, "Outside", "Apply outside borders") {
                cmd_p(actions, "table.borders", json!({"kind": "outside"}));
            }
            if small_row(ui, pal, IconKind::Borders, "Inside", "Apply inside grid borders") {
                cmd_p(actions, "table.borders", json!({"kind": "inside"}));
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Close, "No Borders", "Remove cell borders") {
                cmd_p(actions, "table.borders", json!({"kind": "none"}));
            }
            ui.menu_button("Edges ▾", |ui| {
                for (k, lbl) in [
                    ("top", "Top Border"),
                    ("bottom", "Bottom Border"),
                    ("left", "Left Border"),
                    ("right", "Right Border"),
                ] {
                    if ui.button(lbl).clicked() {
                        cmd_p(actions, "table.borders", json!({"kind": k}));
                        ui.close();
                    }
                }
            });
            ui.menu_button("Weight ▾", |ui| {
                for w in [0.5_f32, 1.0, 1.5, 2.25, 3.0] {
                    if ui.button(format!("{w} pt")).clicked() {
                        cmd_p(actions, "table.borders", json!({"kind": "all", "width": w}));
                        ui.close();
                    }
                }
            });
        });
    });
}

pub fn show_table_layout(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Table", pal, |ui| {
        ui.vertical(|ui| {
            ui.menu_button("Select ▾", |ui| {
                for (id, lbl) in [
                    ("table.selectCell", "Select Cell"),
                    ("table.selectColumn", "Select Column"),
                    ("table.selectRow", "Select Row"),
                    ("table.selectTable", "Select Table"),
                ] {
                    if ui.button(lbl).clicked() {
                        cmd(actions, id);
                        ui.close();
                    }
                }
            });
            if small_row(ui, pal, IconKind::AlignRight, "RTL Table", "Toggle Right-to-Left table direction") {
                cmd(actions, "table.rtl");
            }
        });
    });
    ribbon_group(ui, "Rows & Columns", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::ArrowRight, "Insert Above", "Insert row above") {
                cmd(actions, "table.insertRowAbove");
            }
            if small_row(ui, pal, IconKind::ArrowRight, "Insert Below", "Insert row below") {
                cmd(actions, "table.insertRowBelow");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Columns, "Insert Left", "Insert column left") {
                cmd(actions, "table.insertColumnLeft");
            }
            if small_row(ui, pal, IconKind::Columns, "Insert Right", "Insert column right") {
                cmd(actions, "table.insertColumnRight");
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Trash, pal.danger, "Delete Row", "Delete current row") {
                cmd(actions, "table.deleteRow");
            }
            if small_row_tinted(ui, pal, IconKind::Trash, pal.danger, "Delete Col", "Delete current column") {
                cmd(actions, "table.deleteColumn");
            }
            if small_row_tinted(ui, pal, IconKind::Trash, pal.danger, "Delete Table", "Delete entire table") {
                cmd(actions, "table.deleteTable");
            }
        });
    });
    ribbon_group(ui, "Merge", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::GroupIcon, "Merge Cells", "Merge selected cells") {
                cmd(actions, "table.merge");
            }
            if small_row(ui, pal, IconKind::UngroupIcon, "Split Cell", "Split active cell") {
                cmd(actions, "table.split");
            }
            if small_row(ui, pal, IconKind::Borders, "Split Table", "Split table at current row") {
                cmd(actions, "table.splitTable");
            }
        });
    });
    ribbon_group(ui, "Cell Size", pal, |ui| {
        ui.vertical(|ui| {
            ui.menu_button("AutoFit ▾", |ui| {
                for (m, lbl) in [
                    ("contents", "AutoFit Contents"),
                    ("window", "AutoFit Window"),
                    ("fixed", "Fixed Column Width"),
                ] {
                    if ui.button(lbl).clicked() {
                        cmd_p(actions, "table.autofit", json!({"mode": m}));
                        ui.close();
                    }
                }
            });
            if small_row(ui, pal, IconKind::Columns, "Distribute Cols", "Make columns equal width") {
                cmd(actions, "table.distributeColumns");
            }
            if small_row(ui, pal, IconKind::Table, "Distribute Rows", "Make rows equal height") {
                cmd(actions, "table.distributeRows");
            }
        });
    });
    ribbon_group(ui, "Alignment", pal, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::new(2.0, 2.0);
            for row in [
                [("topLeft", "↖"), ("topCenter", "↑"), ("topRight", "↗")],
                [("centerLeft", "←"), ("center", "●"), ("centerRight", "→")],
                [("bottomLeft", "↙"), ("bottomCenter", "↓"), ("bottomRight", "↘")],
            ] {
                ui.horizontal(|ui| {
                    for (val, sym) in row {
                        if ui.add_sized([20.0, 16.0], egui::Button::new(sym)).on_hover_text(val).clicked() {
                            cmd_p(actions, "table.cellAlign", json!({"value": val}));
                        }
                    }
                });
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Rotate90, "Text Dir", "Cycle cell text direction") {
                cmd(actions, "table.textDirection");
            }
        });
    });
    ribbon_group(ui, "Data", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Table, "Repeat Header", "Repeat header row across pages") {
                cmd(actions, "table.repeatHeader");
            }
            if small_row(ui, pal, IconKind::Bullets, "Sort A–Z", "Sort table rows") {
                cmd_p(actions, "table.sort", json!({}));
            }
            if small_row(ui, pal, IconKind::Equation, "Formula Σ", "Insert =SUM(ABOVE) formula") {
                cmd_p(actions, "table.formula", json!({"formula": "=SUM(ABOVE)"}));
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::TextBox, "To Text", "Convert table to tab-separated text") {
                cmd(actions, "table.toText");
            }
        });
    });
}

pub fn show_picture_format(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Adjust", pal, |ui| {
        if large_btn(ui, pal, IconKind::DarkPage, "Reset", "Reset Picture") {
            cmd(actions, "picture.reset");
        }
        ui.menu_button("Crop ▾", |ui| {
            for (lbl, l, t, r, b) in [
                ("Reset Crop (0%)", 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32),
                ("Trim Edges (5%)", 0.05, 0.05, 0.05, 0.05),
                ("Trim Edges (10%)", 0.10, 0.10, 0.10, 0.10),
                ("Trim Top/Bottom (15%)", 0.0, 0.15, 0.0, 0.15),
                ("Trim Left/Right (15%)", 0.15, 0.0, 0.15, 0.0),
            ] {
                if ui.button(lbl).clicked() {
                    cmd_p(actions, "picture.crop", json!({"left": l, "top": t, "right": r, "bottom": b}));
                    ui.close();
                }
            }
        });
    });
    ribbon_group(ui, "Arrange", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::AlignJustify, "Inline", "Inline with text") {
                cmd_p(actions, "arrange.wrap", json!({"wrap": "inline"}));
            }
            if small_row(ui, pal, IconKind::RectShape, "Square Wrap", "Wrap text square") {
                cmd_p(actions, "arrange.wrap", json!({"wrap": "square"}));
            }
        });
    });
}

pub fn show_shape_format(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Shape Fill", pal, |ui| {
        ui.horizontal(|ui| {
            for (name, hex, [r, g, b]) in [
                ("Navy", "0F337D", [0x0F, 0x33, 0x7D]),
                ("Saffron", "FF9933", [0xFF, 0x99, 0x33]),
                ("India Green", "138808", [0x13, 0x88, 0x08]),
                ("Slate", "64748B", [0x64, 0x74, 0x8B]),
            ] {
                if swatch_btn(ui, Color32::from_rgb(r, g, b), name, pal) {
                    cmd_p(actions, "shape.fill", json!({"color": hex}));
                }
            }
        });
    });
    ribbon_group(ui, "Arrange", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::GroupIcon, "Group", "Group selected shapes") {
                cmd(actions, "arrange.group");
            }
            if small_row(ui, pal, IconKind::UngroupIcon, "Ungroup", "Ungroup shapes") {
                cmd(actions, "arrange.ungroup");
            }
        });
    });
}

pub fn show_equation(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Structures", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Equation, "Fraction a/b", "Insert Fraction") {
                cmd_p(actions, "equation.insertStructure", json!({"id": "frac.stacked"}));
            }
            if small_row(ui, pal, IconKind::Equation, "Radical √x", "Insert Square Root") {
                cmd_p(actions, "equation.insertStructure", json!({"id": "rad.sqrt"}));
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Equation, "Sum ∑", "Insert Summation") {
                cmd_p(actions, "equation.insertStructure", json!({"id": "nary.sumLimits"}));
            }
            if small_row(ui, pal, IconKind::Equation, "Integral ∫", "Insert Integral") {
                cmd_p(actions, "equation.insertStructure", json!({"id": "int.limits"}));
            }
        });
    });
    ribbon_group(ui, "Math Symbols", pal, |ui| {
        quick_symbol_strip(ui, pal, MATH_SYMBOLS, actions);
    });
}

pub fn show_chart_design(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Chart Type", pal, |ui| {
        for (lbl, kind) in [("Column", "column"), ("Bar", "bar"), ("Line", "line"), ("Pie", "pie")] {
            if small_row(ui, pal, IconKind::Chart, lbl, &format!("Switch chart to {lbl}")) {
                cmd_p(actions, "chart.type", json!({"type": kind}));
            }
        }
    });
    ribbon_group(ui, "Data & Elements", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Table, "Edit Data", "Open chart data editor") {
                cmd(actions, "chart.editData");
            }
            if small_row(ui, pal, IconKind::TextBox, "Chart Title", "Toggle chart title") {
                cmd(actions, "chart.title");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Bullets, "Legend", "Toggle chart legend") {
                cmd(actions, "chart.legend");
            }
            if small_row(ui, pal, IconKind::Numbering, "Data Labels", "Toggle data labels") {
                cmd(actions, "chart.dataLabels");
            }
        });
    });
}

pub fn show_smart_art_design(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Create Graphic", pal, |ui| {
        ui.vertical(|ui| {
            ui.menu_button("Add Shape ▾", |ui| {
                if ui.button("Add Shape After").clicked() {
                    cmd_p(actions, "smartArt.addShape", json!({"text": "New item"}));
                    ui.close();
                }
                if ui.button("Add Shape Below (Sub-item)").clicked() {
                    cmd_p(actions, "smartArt.addShape", json!({"text": "Sub item", "below": true}));
                    ui.close();
                }
            });
            if small_row(ui, pal, IconKind::ArrowLeft, "Promote", "Promote bullet level") {
                cmd(actions, "smartArt.promote");
            }
            if small_row(ui, pal, IconKind::ArrowRight, "Demote", "Demote bullet level") {
                cmd(actions, "smartArt.demote");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::TextBox, "Text Pane", "Toggle SmartArt Text Pane") {
                cmd(actions, "smartArt.textPane");
            }
            ui.menu_button("Layouts ▾", |ui| {
                for (id, lbl) in [
                    ("basicList", "Basic List"),
                    ("process", "Basic Process"),
                    ("cycle", "Basic Cycle"),
                    ("hierarchy", "Hierarchy / Org Chart"),
                    ("pyramid", "Basic Pyramid"),
                    ("radial", "Basic Radial"),
                    ("matrix", "Basic Matrix"),
                    ("venn", "Basic Venn"),
                ] {
                    if ui.button(lbl).clicked() {
                        cmd_p(actions, "smartArt.layout", json!({"layout": id}));
                        ui.close();
                    }
                }
            });
            ui.menu_button("Colors ▾", |ui| {
                for (var, lbl) in [
                    ("colorful", "Colorful"),
                    ("accent1", "Accent 1 (Navy)"),
                    ("accent2", "Accent 2 (Saffron)"),
                    ("accent3", "Accent 3 (Green)"),
                    ("accent4", "Accent 4 (Teal)"),
                    ("accent5", "Accent 5 (Indigo)"),
                    ("accent6", "Accent 6 (Slate)"),
                ] {
                    if ui.button(lbl).clicked() {
                        cmd_p(actions, "smartArt.colors", json!({"variant": var}));
                        ui.close();
                    }
                }
            });
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Rotate90, "Reset", "Reset SmartArt graphic") {
                cmd(actions, "smartArt.reset");
            }
        });
    });
}

pub fn show_header_footer(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Header & Footer", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::HeaderIcon, "Header", "Edit Header") {
                cmd(actions, "insert.header");
            }
            if small_row(ui, pal, IconKind::FooterIcon, "Footer", "Edit Footer") {
                cmd(actions, "insert.footer");
            }
            if small_row(ui, pal, IconKind::PageNumIcon, "Page #", "Insert Page Number") {
                cmd(actions, "insert.pageNumber");
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Trash, pal.danger, "Remove Header", "Remove header") {
                cmd(actions, "insert.removeHeader");
            }
            if small_row_tinted(ui, pal, IconKind::Trash, pal.danger, "Remove Footer", "Remove footer") {
                cmd(actions, "insert.removeFooter");
            }
        });
    });
    ribbon_group(ui, "Navigation & Options", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::ArrowLeft, "Previous", "Go to previous header/footer") {
                cmd(actions, "hf.previous");
            }
            if small_row(ui, pal, IconKind::ArrowRight, "Next", "Go to next header/footer") {
                cmd(actions, "hf.next");
            }
            if small_row(ui, pal, IconKind::Link, "Link Prev", "Link to previous section") {
                cmd(actions, "layout.linkToPrevious");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::CoverPage, "First Page", "Different First Page") {
                cmd(actions, "layout.differentFirstPage");
            }
            if small_row(ui, pal, IconKind::Compare, "Odd & Even", "Different Odd & Even Pages") {
                cmd(actions, "layout.differentOddEven");
            }
        });
    });
    ribbon_group(ui, "Close", pal, |ui| {
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Close, pal.danger, "Close Header & Footer", "Close Header and Footer") {
                cmd(actions, "insert.closeHeader");
            }
        });
    });
}

pub fn show_outlining(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Outline Tools", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::ArrowLeft, "Promote", "Promote heading level") {
                cmd(actions, "outline.promote");
            }
            if small_row(ui, pal, IconKind::ArrowRight, "Demote", "Demote heading level") {
                cmd(actions, "outline.demote");
            }
            if small_row(ui, pal, IconKind::AlignLeft, "Body Text", "Demote to body text") {
                cmd(actions, "outline.demoteToBody");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::CollapseUp, "Move Up", "Move outline item up") {
                cmd(actions, "outline.moveUp");
            }
            if small_row(ui, pal, IconKind::CollapseDown, "Move Down", "Move outline item down") {
                cmd(actions, "outline.moveDown");
            }
            if small_row(ui, pal, IconKind::CollapseDown, "Expand", "Expand outline subtree") {
                cmd(actions, "outline.expand");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::CollapseUp, "Collapse", "Collapse outline subtree") {
                cmd(actions, "outline.collapse");
            }
            if small_row(ui, pal, IconKind::Numbering, "Show L1", "Show Level 1 headings") {
                cmd(actions, "outline.showLevel1");
            }
            if small_row(ui, pal, IconKind::MultilevelList, "Show All", "Show all outline levels") {
                cmd(actions, "outline.showAll");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::HorizontalRule, "First Line", "Toggle first line only") {
                cmd(actions, "outline.firstLineOnly");
            }
            if small_row_tinted(ui, pal, IconKind::Close, pal.danger, "Close Outline", "Exit Outline View") {
                cmd(actions, "outline.close");
            }
        });
    });
}

pub fn show_print_preview(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Print Preview", pal, |ui| {
        if large_btn(ui, pal, IconKind::Print, "Preview", "Open Print Preview Studio") {
            actions.push(RibbonAction::OpenBackstagePage("print"));
        }
        if large_btn(ui, pal, IconKind::ExportPdf, "PDF", "Export print-ready A4 PDF") {
            actions.push(RibbonAction::ExportPdf);
        }
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Orientation, pal.accent, "Portrait", "Portrait orientation") {
                cmd_p(actions, "layout.orientation", json!({"value": "portrait"}));
            }
            if small_row_tinted(ui, pal, IconKind::LandscapeIcon, pal.saffron, "Landscape", "Landscape orientation") {
                cmd_p(actions, "layout.orientation", json!({"value": "landscape"}));
            }
            if small_row_tinted(ui, pal, IconKind::NewDoc, pal.green, "A4 (India)", "Standard A4 paper") {
                cmd_p(actions, "layout.size", json!({"name": "A4"}));
            }
        });
    });
}
