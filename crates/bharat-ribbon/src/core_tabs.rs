//! Core MS Office tabs: **Home**, **Insert**, **Draw**, **Design**, and **Layout**.
//! Every Bharat Office tool and WordCraft engine feature is directly reachable from the Ribbon.

use bharat_design::{Palette, format_toggle_chip, ribbon_group};
use bharat_dialogs::DialogKind;
use bharat_icons::{IconKind, icon_button};
use egui::{Color32, Ui};
use serde_json::json;

use crate::galleries::{
    QUICK_FONTS, QUICK_SIZES, font_color_strip, highlight_strip, quick_symbol_strip,
    styles_gallery, theme_swatch_strip,
};
use crate::helpers::{
    cmd, cmd_p, icon_toggle_button, insert_text, large_btn, large_btn_tinted, launcher_btn,
    small_row, small_row_tinted, swatch_btn,
};
use crate::{RibbonAction, RibbonViewState};
use wordcraft_engine::Session;

const OFFICE_SYMBOLS: &[(&str, &str)] = &[
    ("₹", "Indian Rupee"),
    ("©", "Copyright"),
    ("®", "Registered"),
    ("™", "Trademark"),
    ("§", "Section"),
    ("¶", "Pilcrow"),
    ("°", "Degree"),
    ("±", "Plus-Minus"),
    ("×", "Multiply"),
    ("÷", "Divide"),
    ("€", "Euro"),
    ("—", "Em Dash"),
    ("•", "Bullet"),
    ("£", "Pound"),
];

pub fn show_home(ui: &mut Ui, pal: &Palette, session: &Session, state: &RibbonViewState, actions: &mut Vec<RibbonAction>) {
    // Live formatting state at the active cursor position.
    let cp = session.caret_props();
    let is_bold = cp.bold == Some(true);
    let is_italic = cp.italic == Some(true);
    let is_underline = cp.underline.is_some() && !format!("{:?}", cp.underline).contains("None");
    let is_strike = cp.strike == Some(true);
    let para_props = session.doc.para_at(&session.sel.focus).map(|p| &p.props);
    let align_dbg = para_props.and_then(|p| p.align).map(|a| format!("{a:?}")).unwrap_or_default();
    let is_left = align_dbg.is_empty() || align_dbg.contains("Left");
    let is_center = align_dbg.contains("Center");
    let is_right = align_dbg.contains("Right");
    let is_justify = align_dbg.contains("Both") || align_dbg.contains("Justify");
    let is_list = para_props.is_some_and(|p| p.numbering.is_some());

    ribbon_group(ui, "Undo", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Undo, "Undo", "Undo (Ctrl+Z)") {
                cmd(actions, "edit.undo");
            }
            if small_row(ui, pal, IconKind::Redo, "Redo", "Redo (Ctrl+Y)") {
                cmd(actions, "edit.redo");
            }
            if small_row(ui, pal, IconKind::History, "Undo Hist.", "Inspect Undo History (up to 100 actions)") {
                cmd(actions, "edit.undoHistory");
            }
        });
    });

    ribbon_group(ui, "Clipboard", pal, |ui| {
        if large_btn(ui, pal, IconKind::Paste, "Paste", "Paste (Ctrl+V)") {
            cmd(actions, "edit.paste");
        }
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Cut, "Cut", "Cut (Ctrl+X)") {
                cmd(actions, "edit.cut");
            }
            if small_row(ui, pal, IconKind::Copy, "Copy", "Copy (Ctrl+C)") {
                cmd(actions, "edit.copy");
            }
            if small_row(ui, pal, IconKind::History, "Clip Hist.", "Open Clipboard History Pane") {
                actions.push(RibbonAction::OpenClipboardPane);
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Painter, pal.saffron, "Painter", "Format Painter") {
                cmd(actions, "edit.formatPainter");
            }
            if small_row_tinted(ui, pal, IconKind::PasteText, pal.accent, "Text Only", "Paste: Keep Text Only") {
                cmd(actions, "edit.pasteText");
            }
            if small_row(ui, pal, IconKind::PasteMerge, "Merge Fmt", "Paste: Merge Formatting") {
                cmd(actions, "edit.pasteMerge");
            }
            if small_row_tinted(ui, pal, IconKind::PasteAll, pal.accent, "Paste All", "Paste all Clipboard History items") {
                cmd(actions, "edit.pasteAllClipboard");
            }
        });
    });

    ribbon_group(ui, "Font", pal, |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("br-font-family")
                    .selected_text(&state.font_family)
                    .width(118.0)
                    .show_ui(ui, |ui| {
                        for f in QUICK_FONTS {
                            if ui.selectable_label(state.font_family == *f, *f).clicked() {
                                cmd_p(actions, "format.font", json!({"name": f}));
                            }
                        }
                    });
                egui::ComboBox::from_id_salt("br-font-size")
                    .selected_text(format!("{:.0}", state.font_size))
                    .width(42.0)
                    .show_ui(ui, |ui| {
                        for sz in QUICK_SIZES {
                            if ui.selectable_label((state.font_size - sz).abs() < 0.1, format!("{sz:.0}")).clicked() {
                                cmd_p(actions, "format.size", json!({"size": sz}));
                            }
                        }
                    });
                if icon_button(ui, IconKind::GrowFont, 21.0, pal.ink, pal.card_hover, "Increase Font Size") {
                    cmd(actions, "format.growFont");
                }
                if icon_button(ui, IconKind::ShrinkFont, 21.0, pal.ink, pal.card_hover, "Decrease Font Size") {
                    cmd(actions, "format.shrinkFont");
                }
                if icon_button(ui, IconKind::ClearFormat, 21.0, pal.ink, pal.card_hover, "Clear All Formatting") {
                    cmd(actions, "format.clear");
                }
            });
            ui.horizontal(|ui| {
                if format_toggle_chip(ui, "B", is_bold, true, false, "Bold (Ctrl+B)", pal) {
                    cmd(actions, "format.bold");
                }
                if format_toggle_chip(ui, "I", is_italic, false, true, "Italic (Ctrl+I)", pal) {
                    cmd(actions, "format.italic");
                }
                if format_toggle_chip(ui, "U", is_underline, false, false, "Underline (Ctrl+U)", pal) {
                    cmd(actions, "format.underline");
                }
                if format_toggle_chip(ui, "S", is_strike, false, false, "Strikethrough", pal) {
                    cmd(actions, "format.strikethrough");
                }
                if format_toggle_chip(ui, "x₂", false, false, false, "Subscript", pal) {
                    cmd(actions, "format.subscript");
                }
                if format_toggle_chip(ui, "x²", false, false, false, "Superscript", pal) {
                    cmd(actions, "format.superscript");
                }
                if format_toggle_chip(ui, "Aa", false, false, false, "Toggle Uppercase / Change Case", pal) {
                    cmd(actions, "format.changeCase");
                }
                if format_toggle_chip(ui, "文A", false, false, false, "Phonetic Guide", pal) {
                    cmd(actions, "format.phonetic");
                }
                if format_toggle_chip(ui, "₹", false, true, false, "Insert Rupee symbol", pal) {
                    insert_text(actions, "₹");
                }
                if launcher_btn(ui, pal, "Open Font & Indic typography dialog") {
                    actions.push(RibbonAction::OpenDialog(DialogKind::Font));
                }
            });
        });
    });

    ribbon_group(ui, "Color", pal, |ui| {
        ui.vertical(|ui| {
            font_color_strip(ui, pal, actions);
            ui.add_space(3.0);
            highlight_strip(ui, pal, actions);
        });
    });

    ribbon_group(ui, "Paragraph", pal, |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                if icon_toggle_button(ui, IconKind::Bullets, 21.0, is_list, pal, "Bullets") {
                    cmd(actions, "para.bullets");
                }
                if icon_button(ui, IconKind::Numbering, 21.0, pal.ink, pal.card_hover, "Numbering") {
                    cmd(actions, "para.numbering");
                }
                if icon_button(ui, IconKind::MultilevelList, 21.0, pal.ink, pal.card_hover, "Multilevel List") {
                    cmd(actions, "para.multilevel");
                }
                if icon_button(ui, IconKind::Outdent, 21.0, pal.ink, pal.card_hover, "Decrease Indent") {
                    cmd(actions, "para.outdent");
                }
                if icon_button(ui, IconKind::Indent, 21.0, pal.ink, pal.card_hover, "Increase Indent") {
                    cmd(actions, "para.indent");
                }
                if format_toggle_chip(ui, "¶", false, false, false, "Show/Hide Formatting Marks", pal) {
                    cmd(actions, "view.marks");
                }
            });
            ui.horizontal(|ui| {
                if icon_toggle_button(ui, IconKind::AlignLeft, 21.0, is_left, pal, "Align Left (Ctrl+L)") {
                    cmd(actions, "para.alignLeft");
                }
                if icon_toggle_button(ui, IconKind::AlignCenter, 21.0, is_center, pal, "Center (Ctrl+E)") {
                    cmd(actions, "para.alignCenter");
                }
                if icon_toggle_button(ui, IconKind::AlignRight, 21.0, is_right, pal, "Align Right (Ctrl+R)") {
                    cmd(actions, "para.alignRight");
                }
                if icon_toggle_button(ui, IconKind::AlignJustify, 21.0, is_justify, pal, "Justify (Ctrl+J)") {
                    cmd(actions, "para.justify");
                }
                if launcher_btn(ui, pal, "Open Paragraph & Spacing Dialog") {
                    actions.push(RibbonAction::OpenDialog(DialogKind::Paragraph));
                }
            });
        });
        ui.vertical(|ui| {
            egui::ComboBox::from_id_salt("br-line-spacing")
                .selected_text("Spacing")
                .width(64.0)
                .show_ui(ui, |ui| {
                    for sp in [1.0f32, 1.15, 1.5, 2.0, 2.5, 3.0] {
                        if ui.selectable_label(false, format!("{sp:.2}")).clicked() {
                            cmd_p(actions, "para.lineSpacing", json!({"value": sp}));
                        }
                    }
                });
            ui.horizontal(|ui| {
                if small_row(ui, pal, IconKind::Sort, "Sort", "Sort selected paragraphs or table") {
                    cmd(actions, "para.sort");
                }
                if small_row(ui, pal, IconKind::Borders, "Border", "Borders and shading") {
                    cmd(actions, "para.borders");
                }
                if small_row_tinted(ui, pal, IconKind::Palette, pal.saffron, "Effects", "Text Effects & Typography") {
                    cmd(actions, "format.textEffects");
                }
            });
        });
    });

    ribbon_group(ui, "Styles", pal, |ui| {
        styles_gallery(ui, pal, actions);
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Layers, "Pane", "Open Styles & Inspector Pane") {
                actions.push(RibbonAction::OpenStylesPane);
            }
            if small_row(ui, pal, IconKind::Check, "Match", "Update Style to Match Selection") {
                cmd(actions, "styles.updateToMatch");
            }
        });
    });

    ribbon_group(ui, "Editing", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Search, "Find / Nav", "Open Navigation Pane (Ctrl+F)") {
                actions.push(RibbonAction::ToggleNavPane);
            }
            if small_row(ui, pal, IconKind::Replace, "Replace…", "Find and Replace (Ctrl+H)") {
                actions.push(RibbonAction::OpenDialog(DialogKind::FindReplace));
            }
            if small_row(ui, pal, IconKind::SelectAll, "Select All", "Select All (Ctrl+A)") {
                cmd(actions, "select.all");
            }
        });
    });

    ribbon_group(ui, "Quick File", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Print, "Print Preview", "Open Print Preview Studio") {
                actions.push(RibbonAction::OpenBackstagePage("print"));
            }
            if small_row_tinted(ui, pal, IconKind::ExportPdf, pal.green, "Export PDF", "Export print-ready A4 PDF") {
                actions.push(RibbonAction::ExportPdf);
            }
            if small_row_tinted(ui, pal, IconKind::Shield, pal.accent, "Info / Protect", "Open Info & Protect Studio") {
                actions.push(RibbonAction::OpenBackstagePage("info"));
            }
        });
    });

    ribbon_group(ui, "Voice & Editor", pal, |ui| {
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::DocCheck, pal.green, "Editor", "Open Editor / Accessibility & Proofing Pane") {
                actions.push(RibbonAction::OpenAccessibilityPane);
            }
            if small_row_tinted(ui, pal, IconKind::Speaker, pal.accent, "Read Aloud", "Read document text aloud") {
                cmd(actions, "review.readAloud");
            }
        });
    });
}

pub fn show_insert(ui: &mut Ui, pal: &Palette, state: &RibbonViewState, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Pages", pal, |ui| {
        if large_btn(ui, pal, IconKind::CoverPage, "Cover", "Insert Cover Page") {
            cmd(actions, "insert.coverPage");
        }
        if large_btn(ui, pal, IconKind::PageBreak, "Break", "Insert Page Break") {
            cmd(actions, "insert.pageBreak");
        }
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::NewDoc, "Blank Page", "Insert Blank Page") {
                cmd(actions, "insert.blankPage");
            }
            if small_row(ui, pal, IconKind::Columns, "Section", "Insert Next-Page Section Break") {
                cmd_p(actions, "layout.break", json!({"kind": "nextPage"}));
            }
        });
    });
    ribbon_group(ui, "Tables", pal, |ui| {
        if large_btn(ui, pal, IconKind::Table, "Table…", "Interactive 8×8 Table Picker") {
            actions.push(RibbonAction::OpenDialog(DialogKind::InsertTable));
        }
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Pen, "Draw Table", "Insert or customize a table") {
                actions.push(RibbonAction::OpenDialog(DialogKind::InsertTable));
            }
            if small_row(ui, pal, IconKind::Grid, "Text to Table", "Convert selected text to table") {
                cmd(actions, "table.fromText");
            }
        });
    });
    ribbon_group(ui, "Illustrations", pal, |ui| {
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Picture, pal.green, "Picture…", "Insert Picture") {
                cmd(actions, "insert.picture");
            }
            if small_row_tinted(ui, pal, IconKind::RectShape, pal.accent, "Rect", "Insert Rectangle Shape") {
                cmd_p(actions, "insert.shape", json!({"kind": "rectangle"}));
            }
            if small_row_tinted(ui, pal, IconKind::EllipseShape, pal.saffron, "Ellipse", "Insert Circle / Ellipse Shape") {
                cmd_p(actions, "insert.shape", json!({"kind": "ellipse"}));
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Chart, pal.accent, "Chart", "Insert Bar/Column Chart") {
                cmd(actions, "insert.chart");
            }
            if small_row_tinted(ui, pal, IconKind::SmartArt, pal.green, "SmartArt", "Insert SmartArt Graphic") {
                cmd(actions, "insert.smartArt");
            }
            if small_row(ui, pal, IconKind::Equation, "Equation", "Insert Math Equation") {
                cmd(actions, "insert.equation");
            }
        });
    });
    ribbon_group(ui, "Links & Comments", pal, |ui| {
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Link, pal.accent, "Hyperlink", "Insert Hyperlink") {
                cmd(actions, "insert.link");
            }
            if small_row_tinted(ui, pal, IconKind::Bookmark, pal.saffron, "Bookmark", "Insert Bookmark") {
                cmd(actions, "insert.bookmark");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::CrossRef, "Cross-ref", "Insert Cross-Reference") {
                cmd(actions, "insert.crossReference");
            }
            if small_row(ui, pal, IconKind::Comment, "Comment", "Open Review & Comments Pane") {
                actions.push(RibbonAction::OpenReviewPane);
            }
        });
    });
    ribbon_group(ui, "Header & Footer", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::HeaderIcon, "Header", "Insert Header") {
                cmd(actions, "insert.header");
            }
            if small_row(ui, pal, IconKind::FooterIcon, "Footer", "Insert Footer") {
                cmd(actions, "insert.footer");
            }
            if small_row(ui, pal, IconKind::PageNumIcon, "Page #", "Insert Page Number") {
                cmd(actions, "insert.pageNumber");
            }
        });
    });
    ribbon_group(ui, "Text & Date", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::TextBox, "Text Box", "Insert Text Box") {
                cmd(actions, "insert.textBox");
            }
            if small_row(ui, pal, IconKind::HorizontalRule, "Line", "Insert Horizontal Line") {
                cmd(actions, "insert.horizontalLine");
            }
            if small_row(ui, pal, IconKind::CoverPage, "Drop Cap", "Drop Cap Options") {
                cmd(actions, "insert.dropCap");
            }
            if small_row_tinted(ui, pal, IconKind::Calendar, pal.saffron, "Date (IN)", "Insert DD/MM/YYYY") {
                insert_text(actions, &bharat_indic::format_indian_date(state.today_ymd.0, state.today_ymd.1, state.today_ymd.2));
            }
        });
    });
    ribbon_group(ui, "Symbols & ₹", pal, |ui| {
        if large_btn_tinted(ui, pal, IconKind::Rupee, pal.green, "Rupee", "Insert ₹") {
            insert_text(actions, "₹");
        }
        ui.vertical(|ui| {
            quick_symbol_strip(ui, pal, &OFFICE_SYMBOLS[..7], actions);
            quick_symbol_strip(ui, pal, &OFFICE_SYMBOLS[7..], actions);
        });
        if small_row_tinted(ui, pal, IconKind::Rupee, pal.green, "GST / ₹", "Open GST & Indic Tools") {
            actions.push(RibbonAction::OpenIndicTools);
        }
    });
}

pub fn show_draw(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Drawing Tools", pal, |ui| {
        if large_btn(ui, pal, IconKind::Customize, "Select", "Select Ink / Objects") {
            cmd(actions, "draw.select");
        }
        if large_btn(ui, pal, IconKind::ClearFormat, "Eraser", "Erase Ink Strokes") {
            cmd(actions, "draw.eraser");
        }
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Eye, "Hide Ink", "Toggle Ink Visibility") {
                cmd(actions, "review.hideInk");
            }
            if small_row(ui, pal, IconKind::SelectAll, "Lasso", "Lasso Select Ink Strokes") {
                cmd(actions, "draw.lasso");
            }
            if small_row_tinted(ui, pal, IconKind::Pen, pal.saffron, "Pencil", "Switch to Pencil") {
                cmd(actions, "draw.pencil");
            }
        });
    });
    ribbon_group(ui, "Pens (Tricolour Ready)", pal, |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                for (name, hex, [r, g, b]) in [
                    ("Ink Black", "111827", [0x11, 0x18, 0x27]),
                    ("Ashoka Navy", "000080", [0x00, 0x00, 0x80]),
                    ("Saffron Pen", "FF9933", [0xFF, 0x99, 0x33]),
                    ("India Green", "138808", [0x13, 0x88, 0x08]),
                    ("Crimson", "DC2626", [0xDC, 0x26, 0x26]),
                ] {
                    if swatch_btn(ui, Color32::from_rgb(r, g, b), name, pal) {
                        cmd_p(actions, "draw.pen", json!({"color": hex, "width": 2.0}));
                    }
                }
            });
            ui.horizontal(|ui| {
                if small_row_tinted(ui, pal, IconKind::Painter, pal.saffron, "Highlighter", "Yellow Highlighter Pen") {
                    cmd(actions, "draw.highlighter");
                }
                if small_row(ui, pal, IconKind::RectShape, "Canvas", "Insert Drawing Canvas") {
                    cmd(actions, "insert.canvas");
                }
                if small_row(ui, pal, IconKind::HorizontalRule, "Fine 1pt", "Thin Ink Stroke") {
                    cmd_p(actions, "draw.pen", json!({"width": 1.0}));
                }
                if small_row(ui, pal, IconKind::Bold, "Bold 4pt", "Thick Ink Stroke") {
                    cmd_p(actions, "draw.pen", json!({"width": 4.0}));
                }
            });
        });
    });
    ribbon_group(ui, "Stencils & Convert", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Ruler, "Ruler", "Toggle page ruler straightedge") {
                actions.push(RibbonAction::ToggleRuler);
            }
            if small_row(ui, pal, IconKind::Pen, "Ink to Text", "Convert ink strokes to text") {
                cmd(actions, "draw.convertInk");
            }
            if small_row(ui, pal, IconKind::Equation, "Ink to Math", "Insert Equation Editor") {
                cmd(actions, "insert.equation");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Shape, "Ink to Shape", "Convert ink to geometric shape") {
                cmd(actions, "draw.inkToShape");
            }
            if small_row_tinted(ui, pal, IconKind::Replay, pal.green, "Ink Replay", "Replay visible ink strokes") {
                cmd(actions, "draw.replay");
            }
        });
    });
}

pub fn show_design(ui: &mut Ui, pal: &Palette, state: &RibbonViewState, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Document Themes", pal, |ui| {
        theme_swatch_strip(ui, state.active_theme, pal, actions);
    });
    ribbon_group(ui, "Theme Studio", pal, |ui| {
        if large_btn(ui, pal, IconKind::Palette, "All 8", "Open Full Tricolour Theme Studio") {
            actions.push(RibbonAction::OpenThemeStudio);
        }
        if large_btn(ui, pal, IconKind::DarkPage, "Dark Page", "Toggle dark paper view") {
            cmd(actions, "view.darkMode");
        }
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Palette, pal.saffron, "Next Theme", "Cycle to the next Tricolour/Studio theme") {
                actions.push(RibbonAction::CycleTheme);
            }
            if small_row(ui, pal, IconKind::Settings, "Options", "Open Options & Engine Studio") {
                actions.push(RibbonAction::OpenBackstagePage("options"));
            }
        });
    });
    ribbon_group(ui, "Page Background", pal, |ui| {
        ui.vertical(|ui| {
            ui.menu_button("Watermark ▾", |ui| {
                for txt in ["CONFIDENTIAL", "DRAFT", "DO NOT COPY", "URGENT", "SAMPLE"] {
                    if ui.button(txt).clicked() {
                        cmd_p(actions, "design.watermark", json!({"text": txt}));
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button("Custom Watermark…").clicked() {
                    cmd(actions, "design.watermark");
                    ui.close();
                }
                if ui.button("Remove Watermark").clicked() {
                    cmd_p(actions, "design.watermark", json!({"remove": true}));
                    ui.close();
                }
            });
            ui.menu_button("Page Color ▾", |ui| {
                for (lbl, hex) in [
                    ("White (Default)", serde_json::Value::Null),
                    ("Warm Ivory", json!("FFFCF5")),
                    ("Soft Cream", json!("FEF9E7")),
                    ("Sky Tint", json!("F0F7FF")),
                    ("Mint Tint", json!("F0FDF4")),
                    ("Slate Light", json!("F1F5F9")),
                ] {
                    if ui.button(lbl).clicked() {
                        cmd_p(actions, "design.pageColor", json!({"color": hex}));
                        ui.close();
                    }
                }
            });
            if small_row(ui, pal, IconKind::Borders, "Page Borders", "Open Page Border Art") {
                cmd(actions, "design.pageBorders");
            }
        });
        ui.vertical(|ui| {
            ui.menu_button("Style Set ▾", |ui| {
                for (id, lbl) in [
                    ("default", "Default"),
                    ("basic", "Basic"),
                    ("lines", "Lines"),
                    ("shaded", "Shaded"),
                    ("casual", "Casual"),
                    ("centered", "Centered"),
                    ("minimalist", "Minimalist"),
                    ("title", "Title"),
                ] {
                    if ui.button(lbl).clicked() {
                        cmd_p(actions, "design.styleSet", json!({"name": id}));
                        ui.close();
                    }
                }
            });
            ui.menu_button("Para Space ▾", |ui| {
                for (id, lbl) in [
                    ("default", "Default"),
                    ("none", "No Paragraph Space"),
                    ("compact", "Compact"),
                    ("tight", "Tight"),
                    ("open", "Open"),
                    ("relaxed", "Relaxed"),
                    ("double", "Double"),
                ] {
                    if ui.button(lbl).clicked() {
                        cmd_p(actions, "design.paragraphSpacing", json!({"value": id}));
                        ui.close();
                    }
                }
            });
            ui.menu_button("Effects ▾", |ui| {
                for name in ["Subtle", "Moderate", "Glossy", "Crisp"] {
                    if ui.button(name).clicked() {
                        cmd_p(actions, "design.effects", json!({"name": name}));
                        ui.close();
                    }
                }
            });
        });
    });
    ribbon_group(ui, "Document Info", pal, |ui| {
        if large_btn(ui, pal, IconKind::Shield, "Info", "Properties, Protect & Inspect Studio") {
            actions.push(RibbonAction::OpenBackstagePage("info"));
        }
        if large_btn(ui, pal, IconKind::Print, "Preview", "Print Preview Studio") {
            actions.push(RibbonAction::OpenBackstagePage("print"));
        }
    });
}

pub fn show_layout(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Page Setup", pal, |ui| {
        if large_btn(ui, pal, IconKind::Margins, "Setup…", "A4 India default, margins & orientation") {
            actions.push(RibbonAction::OpenDialog(DialogKind::PageSetup));
        }
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Margins, "Normal", "1 inch margins") {
                cmd_p(actions, "layout.margins", json!({"preset": "normal"}));
            }
            if small_row(ui, pal, IconKind::Borders, "Narrow", "0.5 inch margins") {
                cmd_p(actions, "layout.margins", json!({"preset": "narrow"}));
            }
            if small_row(ui, pal, IconKind::Grid, "Wide", "Wide margins") {
                cmd_p(actions, "layout.margins", json!({"preset": "wide"}));
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Orientation, pal.accent, "Portrait", "Portrait orientation") {
                cmd_p(actions, "layout.orientation", json!({"value": "portrait"}));
            }
            if small_row_tinted(ui, pal, IconKind::LandscapeIcon, pal.saffron, "Landscape", "Landscape orientation") {
                cmd_p(actions, "layout.orientation", json!({"value": "landscape"}));
            }
            if small_row_tinted(ui, pal, IconKind::NewDoc, pal.green, "A4 (India)", "Standard A4 paper (210 × 297 mm)") {
                cmd_p(actions, "layout.size", json!({"name": "A4"}));
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Numbering, "Line #", "Toggle line numbers") {
                cmd(actions, "layout.lineNumbers");
            }
            if small_row(ui, pal, IconKind::HorizontalRule, "Hyphenate", "Toggle automatic hyphenation") {
                cmd(actions, "layout.hyphenation");
            }
        });
    });
    ribbon_group(ui, "Columns & Breaks", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::NewDoc, "1 Column", "Single column") {
                cmd_p(actions, "layout.columns", json!({"count": 1}));
            }
            if small_row(ui, pal, IconKind::Columns, "2 Columns", "Two columns") {
                cmd_p(actions, "layout.columns", json!({"count": 2}));
            }
            if small_row(ui, pal, IconKind::Grid, "3 Columns", "Three columns") {
                cmd_p(actions, "layout.columns", json!({"count": 3}));
            }
            if small_row(ui, pal, IconKind::Columns, "More Columns…", "Customize columns") {
                cmd(actions, "layout.columns");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::PageBreak, "Page Break", "Insert page break") {
                cmd(actions, "insert.pageBreak");
            }
            if small_row(ui, pal, IconKind::CoverPage, "Section Break", "Next page section break") {
                cmd_p(actions, "layout.break", json!({"kind": "nextPage"}));
            }
            if small_row(ui, pal, IconKind::NewDoc, "Letter", "US Letter paper size") {
                cmd_p(actions, "layout.size", json!({"name": "Letter"}));
            }
        });
    });
    ribbon_group(ui, "Arrange & Guides", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::BringFront, "Bring Front", "Bring object forward") {
                cmd(actions, "arrange.bringForward");
            }
            if small_row(ui, pal, IconKind::SendBack, "Send Back", "Send object backward") {
                cmd(actions, "arrange.sendBackward");
            }
            if small_row(ui, pal, IconKind::AlignJustify, "Wrap Inline", "In line with text") {
                cmd_p(actions, "arrange.wrap", json!({"wrap": "inline"}));
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Ruler, "Ruler", "Toggle page ruler") {
                actions.push(RibbonAction::ToggleRuler);
            }
            if small_row(ui, pal, IconKind::Margins, "Margins", "Toggle margin crop guides") {
                actions.push(RibbonAction::ToggleMarginGuides);
            }
            if small_row(ui, pal, IconKind::Layers, "Sel. Pane", "Toggle Selection Pane") {
                cmd(actions, "arrange.selectionPane");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::GroupIcon, "Group", "Group selected objects") {
                cmd(actions, "arrange.group");
            }
            if small_row(ui, pal, IconKind::UngroupIcon, "Ungroup", "Ungroup selected objects") {
                cmd(actions, "arrange.ungroup");
            }
            ui.menu_button("Rotate ▾", |ui| {
                for (dir, lbl) in [
                    ("right", "Rotate Right 90°"),
                    ("left", "Rotate Left 90°"),
                    ("flipVertical", "Flip Vertical"),
                    ("flipHorizontal", "Flip Horizontal"),
                ] {
                    if ui.button(lbl).clicked() {
                        cmd_p(actions, "arrange.rotate", json!({"direction": dir}));
                        ui.close();
                    }
                }
            });
        });
    });
}
