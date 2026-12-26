//! Advanced & flagship tabs: **References**, **Mailings**, **Review**, **View**,
//! **Indic ₹**, **Developer**, **Citations**, and **Help**.
//! Exposes every Bharat Office pane, Backstage studio page, Indic v2 utility, and all 12 templates.

use bharat_design::{Palette, ribbon_group};
use bharat_dialogs::DialogKind;
use bharat_icons::IconKind;
use egui::Ui;
use serde_json::json;

use crate::helpers::{
    cmd, cmd_p, insert_text, large_btn, large_btn_tinted, small_btn, small_row, small_row_tinted,
};
use crate::{RibbonAction, RibbonViewState};

pub fn show_references(ui: &mut Ui, pal: &Palette, active_bib_style: &str, actions: &mut Vec<RibbonAction>) {
    // 1. Table of Contents (exact Office 2007 grouping)
    ribbon_group(ui, "Table of Contents", pal, |ui| {
        ui.vertical(|ui| {
            ui.menu_button("Table of Contents ▾", |ui| {
                if ui.button("Automatic Table 1 (Contents)").clicked() {
                    cmd_p(actions, "references.toc", json!({"title": "Contents", "levels": 3, "pageNumbers": true, "rightAlign": true, "tabLeader": "dot", "hyperlinks": true}));
                    ui.close();
                }
                if ui.button("Automatic Table 2 (Table of Contents)").clicked() {
                    cmd_p(actions, "references.toc", json!({"title": "Table of Contents", "levels": 3, "pageNumbers": true, "rightAlign": true, "tabLeader": "dot", "hyperlinks": true}));
                    ui.close();
                }
                if ui.button("Simple / Manual Table (2 Levels)").clicked() {
                    cmd_p(actions, "references.toc", json!({"title": "Contents", "levels": 2, "pageNumbers": true, "rightAlign": true, "tabLeader": "hyphen"}));
                    ui.close();
                }
                ui.separator();
                if ui.button("Custom Table of Contents…").clicked() {
                    cmd_p(actions, "references.toc", json!({"dialog": true}));
                    ui.close();
                }
                if ui.button("Remove Table of Contents").clicked() {
                    cmd(actions, "references.removeToc");
                    ui.close();
                }
            });
            ui.menu_button("Add Text ▾", |ui| {
                for (lvl, lbl) in [(0u64, "Do Not Show in Table of Contents"), (1, "Level 1"), (2, "Level 2"), (3, "Level 3")] {
                    if ui.button(lbl).clicked() {
                        cmd_p(actions, "references.addText", json!({"level": lvl}));
                        ui.close();
                    }
                }
            });
            if small_row_tinted(ui, pal, IconKind::Rotate90, pal.accent, "Update Table", "Update Table of Contents") {
                cmd_p(actions, "references.updateToc", json!({"dialog": true}));
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Rotate90, "Update Fields", "Update all fields (F9)") {
                cmd_p(actions, "references.updateFields", json!({"all": true}));
            }
            if small_row(ui, pal, IconKind::Close, "Remove TOC", "Remove Table of Contents") {
                cmd(actions, "references.removeToc");
            }
            if small_row(ui, pal, IconKind::Search, "Outline", "Open Navigation Headings Pane") {
                actions.push(RibbonAction::ToggleNavPane);
            }
        });
    });

    // 2. Footnotes (exact Office 2007 grouping)
    ribbon_group(ui, "Footnotes", pal, |ui| {
        if large_btn(ui, pal, IconKind::Footnote, "Footnote", "Insert Footnote (Ctrl+Alt+F)") {
            cmd(actions, "references.footnote");
        }
        if large_btn(ui, pal, IconKind::NewDoc, "Endnote", "Insert Endnote (Ctrl+Alt+D)") {
            cmd(actions, "references.endnote");
        }
        ui.vertical(|ui| {
            ui.menu_button("Next Footnote ▾", |ui| {
                if ui.button("Next Footnote").clicked() {
                    cmd_p(actions, "references.nextFootnote", json!({"kind": "footnote", "direction": "next"}));
                    ui.close();
                }
                if ui.button("Previous Footnote").clicked() {
                    cmd_p(actions, "references.nextFootnote", json!({"kind": "footnote", "direction": "prev"}));
                    ui.close();
                }
                ui.separator();
                if ui.button("Next Endnote").clicked() {
                    cmd_p(actions, "references.nextFootnote", json!({"kind": "endnote", "direction": "next"}));
                    ui.close();
                }
                if ui.button("Previous Endnote").clicked() {
                    cmd_p(actions, "references.nextFootnote", json!({"kind": "endnote", "direction": "prev"}));
                    ui.close();
                }
            });
            if small_row(ui, pal, IconKind::Eye, "Show Notes", "Inspect & convert Footnotes/Endnotes") {
                cmd(actions, "references.notes");
            }
            if small_row(ui, pal, IconKind::Footnote, "Options…", "Footnote and Endnote options & converter") {
                cmd(actions, "references.notes");
            }
        });
    });

    // 3. Citations & Bibliography (exact Office 2007 grouping)
    ribbon_group(ui, "Citations & Bibliography", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Footnote, "Insert Citation", "Open Source Manager & insert citation") {
                cmd(actions, "references.sources");
            }
            if small_row(ui, pal, IconKind::Layers, "Manage Sources", "Add, edit, or import Sources.xml") {
                cmd(actions, "references.sources");
            }
            ui.menu_button("Bibliography ▾", |ui| {
                if ui.button("Bibliography").clicked() {
                    cmd_p(actions, "references.bibliography", json!({"title": "Bibliography"}));
                    ui.close();
                }
                if ui.button("Works Cited").clicked() {
                    cmd_p(actions, "references.bibliography", json!({"title": "Works Cited"}));
                    ui.close();
                }
                if ui.button("References").clicked() {
                    cmd_p(actions, "references.bibliography", json!({"title": "References"}));
                    ui.close();
                }
                ui.separator();
                if ui.button("Insert Bibliography (Style Default)").clicked() {
                    cmd(actions, "references.bibliography");
                    ui.close();
                }
            });
        });
        ui.vertical(|ui| {
            ui.label(egui::RichText::new("Style").size(10.0).color(pal.ink_muted));
            let style_label = if active_bib_style.trim().is_empty() {
                "APA".to_string()
            } else {
                active_bib_style.to_string()
            };
            ui.menu_button(format!("{style_label} ▾"), |ui| {
                for style in [
                    "APA", "Chicago", "IEEE", "MLA", "Harvard (Anglia)", "Turabian",
                    "ISO 690 (author-date)", "ISO 690 (numerical)", "GB/T 7714",
                    "GOST (name sort)", "GOST (title sort)", "SIST02",
                ] {
                    let selected = style.eq_ignore_ascii_case(&style_label);
                    if ui.selectable_label(selected, style).clicked() {
                        cmd_p(actions, "references.citationStyle", json!({"style": style}));
                        ui.close();
                    }
                }
            });
        });
    });

    // 4. Captions (separate Office 2007 group)
    ribbon_group(ui, "Captions", pal, |ui| {
        if large_btn(ui, pal, IconKind::TextBox, "Caption", "Insert Caption for Figure/Table/Equation") {
            cmd(actions, "references.caption");
        }
        ui.vertical(|ui| {
            ui.menu_button("Table of Figures ▾", |ui| {
                if ui.button("Insert Table of Figures…").clicked() {
                    cmd_p(actions, "references.tableOfFigures", json!({"dialog": true}));
                    ui.close();
                }
                ui.separator();
                for label in ["Figure", "Table", "Equation"] {
                    if ui.button(format!("Insert Table of {label}s")).clicked() {
                        cmd_p(actions, "references.tableOfFigures", json!({"label": label, "includeLabel": true, "pageNumbers": true, "rightAlign": true, "tabLeader": "dot"}));
                        ui.close();
                    }
                }
            });
            if small_row(ui, pal, IconKind::Rotate90, "Update Table", "Update generated figure/table lists") {
                cmd(actions, "references.updateFigures");
            }
            if small_row(ui, pal, IconKind::CrossRef, "Cross-ref", "Insert cross-reference to heading/figure/table") {
                cmd(actions, "insert.crossReference");
            }
        });
    });

    // 5. Index (separate Office 2007 group)
    ribbon_group(ui, "Index", pal, |ui| {
        if large_btn(ui, pal, IconKind::Bookmark, "Mark Entry", "Mark Index Entry (Alt+Shift+X)") {
            cmd(actions, "references.markEntry");
        }
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Bullets, "Insert Index", "Open Insert Index dialog") {
                cmd_p(actions, "references.index", json!({"dialog": true}));
            }
            if small_row(ui, pal, IconKind::Rotate90, "Update Index", "Update keyword index") {
                cmd(actions, "references.updateIndex");
            }
        });
    });

    // 6. Table of Authorities (separate Office 2007 group)
    ribbon_group(ui, "Table of Authorities", pal, |ui| {
        if large_btn(ui, pal, IconKind::Shield, "Mark Cite", "Mark Legal Citation (Alt+Shift+I)") {
            cmd(actions, "references.markCitation");
        }
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Shield, "Insert TOA", "Open Table of Authorities dialog") {
                cmd_p(actions, "references.tableOfAuthorities", json!({"dialog": true}));
            }
            if small_row(ui, pal, IconKind::Rotate90, "Update Table", "Update Table of Authorities") {
                cmd(actions, "references.updateAuthorities");
            }
        });
    });
}

pub fn show_mailings(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Create", pal, |ui| {
        if large_btn_tinted(ui, pal, IconKind::Envelope, pal.accent, "Envelope", "Create Envelopes") {
            cmd(actions, "mailings.envelopes");
        }
        if large_btn_tinted(ui, pal, IconKind::Grid, pal.green, "Labels", "Create Mailing Labels") {
            cmd(actions, "mailings.labels");
        }
    });
    ribbon_group(ui, "Start Mail Merge", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Open, "Select Recipients", "Load CSV / Recipient List") {
                cmd(actions, "mailings.recipients");
            }
            if small_row(ui, pal, IconKind::Table, "Edit Recipients", "Filter / sort recipient list") {
                cmd(actions, "mailings.editRecipients");
            }
            if small_row_tinted(ui, pal, IconKind::Painter, pal.saffron, "Highlight", "Highlight merge fields") {
                cmd(actions, "mailings.highlightFields");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Envelope, "Address Block", "Insert Address Block") {
                cmd(actions, "mailings.addressBlock");
            }
            if small_row(ui, pal, IconKind::Comment, "Greeting Line", "Insert Greeting Line") {
                cmd(actions, "mailings.greetingLine");
            }
            if small_row(ui, pal, IconKind::CrossRef, "Merge Field", "Insert merge field") {
                cmd(actions, "mailings.insertField");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Customize, "Rules", "Insert merge rule (If-Then-Else)") {
                cmd(actions, "mailings.rules");
            }
            if small_row(ui, pal, IconKind::Columns, "Match Fields", "Map recipient columns") {
                cmd(actions, "mailings.matchFields");
            }
            if small_row_tinted(ui, pal, IconKind::DocCheck, pal.green, "Check Errors", "Simulate merge & report errors") {
                cmd(actions, "mailings.checkErrors");
            }
        });
    });
    ribbon_group(ui, "Preview & Finish", pal, |ui| {
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Eye, pal.accent, "Preview Results", "Toggle Mail Merge Preview") {
                cmd(actions, "mailings.preview");
            }
            ui.horizontal(|ui| {
                if small_btn(ui, pal, "|<", "First record") {
                    cmd(actions, "mailings.first");
                }
                if small_btn(ui, pal, "<", "Previous record") {
                    cmd(actions, "mailings.previous");
                }
                if small_btn(ui, pal, ">", "Next record") {
                    cmd(actions, "mailings.next");
                }
                if small_btn(ui, pal, ">|", "Last record") {
                    cmd(actions, "mailings.last");
                }
            });
            if small_row(ui, pal, IconKind::Search, "Find Recipient", "Search recipient records") {
                cmd(actions, "mailings.findRecipient");
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Check, pal.green, "Finish & Merge", "Generate Merged Documents") {
                cmd(actions, "mailings.finish");
            }
            if small_row(ui, pal, IconKind::Print, "Print Merge", "Print merged documents") {
                cmd(actions, "mailings.printDocuments");
            }
            if small_row_tinted(ui, pal, IconKind::ExportPdf, pal.danger, "Export PDF", "Export Merged Result as PDF") {
                actions.push(RibbonAction::ExportPdf);
            }
        });
    });
}

pub fn show_review(ui: &mut Ui, pal: &Palette, track_on: bool, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Proofing", pal, |ui| {
        if large_btn(ui, pal, IconKind::Search, "Spelling", "Check Spelling & Grammar") {
            cmd(actions, "review.spelling");
        }
        if large_btn(ui, pal, IconKind::Shield, "Check", "Accessibility & Indic Readiness Pane") {
            actions.push(RibbonAction::OpenAccessibilityPane);
        }
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Chart, "Word Count", "Word Count & Document Statistics") {
                actions.push(RibbonAction::OpenDialog(DialogKind::WordCount));
            }
            if small_row(ui, pal, IconKind::Book, "Thesaurus", "Synonyms & Thesaurus (Shift+F7)") {
                cmd(actions, "review.thesaurus");
            }
            if small_row_tinted(ui, pal, IconKind::Globe, pal.saffron, "Language", "Indic Language & Script Tools") {
                actions.push(RibbonAction::OpenIndicTools);
            }
        });
    });
    ribbon_group(ui, "Comments", pal, |ui| {
        if large_btn(ui, pal, IconKind::Comment, "Comment", "Open Comments & Review Pane") {
            actions.push(RibbonAction::OpenReviewPane);
        }
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::ArrowLeft, "Previous", "Previous Comment") {
                cmd(actions, "review.previousComment");
            }
            if small_row(ui, pal, IconKind::ArrowRight, "Next", "Next Comment") {
                cmd(actions, "review.nextComment");
            }
            if small_row_tinted(ui, pal, IconKind::Trash, pal.danger, "Delete", "Delete Comment") {
                cmd(actions, "review.deleteComment");
            }
        });
    });
    ribbon_group(ui, "Tracking & Changes", pal, |ui| {
        let track_col = if track_on { pal.saffron } else { pal.ink_muted };
        let track_lbl = if track_on { "Track ●" } else { "Track" };
        if large_btn_tinted(ui, pal, IconKind::TrackChanges, track_col, track_lbl, "Toggle Track Changes (Ctrl+Shift+E)") {
            cmd(actions, "review.trackChanges");
        }
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Check, pal.green, "Accept", "Accept selected revision") {
                cmd(actions, "review.accept");
            }
            if small_row_tinted(ui, pal, IconKind::DocCheck, pal.green, "Accept All", "Accept all revisions") {
                cmd(actions, "review.acceptAll");
            }
            if small_row(ui, pal, IconKind::Eye, "Markup", "Toggle Markup Display") {
                cmd(actions, "review.markup");
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Close, pal.danger, "Reject", "Reject selected revision") {
                cmd(actions, "review.reject");
            }
            if small_row_tinted(ui, pal, IconKind::Trash, pal.danger, "Reject All", "Reject all revisions") {
                cmd(actions, "review.rejectAll");
            }
            if small_row_tinted(ui, pal, IconKind::Speaker, pal.accent, "Read Aloud", "Read document text aloud") {
                cmd(actions, "review.readAloud");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::ArrowLeft, "Prev Change", "Previous tracked change") {
                cmd(actions, "review.previousChange");
            }
            if small_row(ui, pal, IconKind::ArrowRight, "Next Change", "Next tracked change") {
                cmd(actions, "review.nextChange");
            }
            if small_row_tinted(ui, pal, IconKind::Compare, pal.accent, "Compare", "Compare two documents") {
                cmd(actions, "review.compare");
            }
        });
    });
    ribbon_group(ui, "Protect & Inspect", pal, |ui| {
        if large_btn(ui, pal, IconKind::Shield, "Protect", "Password Protection & Inspect Studio") {
            actions.push(RibbonAction::OpenBackstagePage("info"));
        }
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Compare, "Combine", "Combine revisions from multiple authors") {
                cmd(actions, "review.combine");
            }
            if small_row(ui, pal, IconKind::Eye, "Show Markup", "Toggle markup visibility filters") {
                cmd(actions, "review.showMarkup");
            }
            if small_row_tinted(ui, pal, IconKind::Shield, pal.saffron, "Restrict", "Restrict Editing pane") {
                cmd(actions, "review.restrict");
            }
        });
    });
}

pub fn show_view(ui: &mut Ui, pal: &Palette, state: &RibbonViewState, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Views", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::NewDoc, "Print Layout", "Standard page view") {
                cmd(actions, "view.printLayout");
            }
            if small_row(ui, pal, IconKind::Globe, "Web Layout", "Reflowing web view") {
                cmd(actions, "view.webLayout");
            }
            if small_row(ui, pal, IconKind::Book, "Read Mode", "Focused reading view") {
                cmd(actions, "view.readMode");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::MultilevelList, "Outline", "Document outline view") {
                cmd(actions, "view.outline");
            }
            if small_row(ui, pal, IconKind::AlignLeft, "Draft", "Fast draft view") {
                cmd(actions, "view.draft");
            }
            if small_row_tinted(ui, pal, IconKind::Eye, pal.accent, "Immersive", "Immersive Reader mode") {
                cmd(actions, "view.immersive");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Orientation, "Vertical", "Vertical page scrolling") {
                cmd(actions, "view.vertical");
            }
            if small_row(ui, pal, IconKind::LandscapeIcon, "Side to Side", "Side-to-side page movement") {
                cmd(actions, "view.sideToSide");
            }
            if small_row(ui, pal, IconKind::Print, "Print Preview", "Open Print Preview Studio") {
                actions.push(RibbonAction::OpenBackstagePage("print"));
            }
        });
    });
    ribbon_group(ui, "Show", pal, |ui| {
        ui.vertical(|ui| {
            let mut ruler = state.show_ruler;
            if ui.checkbox(&mut ruler, "Ruler").changed() {
                actions.push(RibbonAction::ToggleRuler);
            }
            let mut margins = state.show_margin_guides;
            if ui.checkbox(&mut margins, "Margin Guides").changed() {
                actions.push(RibbonAction::ToggleMarginGuides);
            }
            let mut nav = state.nav_pane_open;
            if ui.checkbox(&mut nav, "Navigation Pane").changed() {
                actions.push(RibbonAction::ToggleNavPane);
            }
        });
    });
    ribbon_group(ui, "Panes", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Layers, "Styles Pane", "Toggle Styles & Inspector Pane") {
                actions.push(RibbonAction::OpenStylesPane);
            }
            if small_row(ui, pal, IconKind::Paste, "Clipboard", "Toggle Clipboard History Pane") {
                actions.push(RibbonAction::OpenClipboardPane);
            }
            if small_row(ui, pal, IconKind::Comment, "Review Pane", "Toggle Review & Comments Pane") {
                actions.push(RibbonAction::OpenReviewPane);
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::DocCheck, pal.green, "Check Pane", "Toggle Accessibility & Indic Pane") {
                actions.push(RibbonAction::OpenAccessibilityPane);
            }
            if small_row(ui, pal, IconKind::AlignJustify, "Marks", "Toggle Formatting Marks") {
                cmd(actions, "view.marks");
            }
        });
    });
    ribbon_group(ui, "Zoom", pal, |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                for pct in [75u32, 100, 125, 150] {
                    if small_btn(ui, pal, &format!("{pct}%"), "Set page zoom") {
                        actions.push(RibbonAction::SetZoom(pct));
                    }
                }
            });
            ui.horizontal(|ui| {
                if small_row(ui, pal, IconKind::DarkPage, "Dark Page", "Invert paper colors for reading") {
                    cmd(actions, "view.darkMode");
                }
                if small_row(ui, pal, IconKind::Grid, "Gridlines", "Toggle page gridlines") {
                    cmd(actions, "view.gridlines");
                }
                if small_row_tinted(ui, pal, IconKind::Eye, pal.saffron, "Focus", "Distraction-free Focus Mode") {
                    cmd(actions, "view.focus");
                }
            });
        });
    });
    ribbon_group(ui, "Window", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Copy, "New Window", "Open another window of this document") {
                cmd(actions, "view.newWindow");
            }
            if small_row(ui, pal, IconKind::Grid, "Arrange All", "Tile open windows") {
                cmd(actions, "view.arrangeAll");
            }
            if small_row(ui, pal, IconKind::Columns, "Split", "Split current document view") {
                cmd(actions, "view.split");
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Compare, "Side by Side", "View two documents side by side") {
                cmd(actions, "view.sideBySide");
            }
            if small_row(ui, pal, IconKind::Sort, "Sync Scroll", "Synchronous scrolling") {
                cmd(actions, "view.syncScroll");
            }
            if small_row(ui, pal, IconKind::Layers, "Switch Win", "Switch between open windows") {
                cmd(actions, "view.switchWindows");
            }
        });
    });
    ribbon_group(ui, "Appearance & Engine", pal, |ui| {
        if large_btn(ui, pal, IconKind::Palette, "Themes", "Open Tricolour Theme Studio") {
            actions.push(RibbonAction::OpenThemeStudio);
        }
        if large_btn(ui, pal, IconKind::Bolt, "x2t Mode", "Cycle Auto / Native / ONLYOFFICE") {
            cmd(actions, "tools.processingEngine");
        }
        if large_btn(ui, pal, IconKind::Settings, "Options", "Custom x2t path & Indic defaults") {
            actions.push(RibbonAction::OpenBackstagePage("options"));
        }
    });
}

pub fn show_indic(ui: &mut Ui, pal: &Palette, state: &RibbonViewState, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "22 Scheduled Languages", pal, |ui| {
        if large_btn(ui, pal, IconKind::Globe, &state.language_name, "Choose Indian Language & Font Status") {
            actions.push(RibbonAction::OpenIndicTools);
        }
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::DocCheck, pal.green, "Script Check", "Detect Indic scripts & recommended fonts") {
                actions.push(RibbonAction::OpenAccessibilityPane);
            }
            if small_row_tinted(ui, pal, IconKind::Numbering, pal.saffron, "Indic Digits", "Insert localized native digits for active language") {
                actions.push(RibbonAction::InsertLocalizedDigits);
            }
        });
    });
    ribbon_group(ui, "Rupee (₹), GST & Dates", pal, |ui| {
        if large_btn_tinted(ui, pal, IconKind::Rupee, pal.green, "Insert ₹", "Insert Indian Rupee symbol") {
            insert_text(actions, "₹");
        }
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Rupee, pal.green, "Format ₹", "Lakh/Crore formatted ₹ amount") {
                actions.push(RibbonAction::InsertRupee { with_words: false });
            }
            if small_row(ui, pal, IconKind::Book, "₹ + Words", "Formal Indian Rupees in words") {
                actions.push(RibbonAction::InsertRupee { with_words: true });
            }
            if small_row_tinted(ui, pal, IconKind::DocCheck, pal.green, "GST Summary", "Insert live CGST/SGST or IGST breakdown") {
                actions.push(RibbonAction::InsertGstSummary);
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Calendar, pal.saffron, "DD/MM/YYYY", "Insert Indian official date") {
                insert_text(actions, &bharat_indic::format_indian_date(state.today_ymd.0, state.today_ymd.1, state.today_ymd.2));
            }
            let fy_label = bharat_indic::financial_year_label(state.today_ymd.1, state.today_ymd.2);
            if small_row(ui, pal, IconKind::Calendar, &fy_label, "Insert current Indian Financial Year") {
                actions.push(RibbonAction::InsertFyLabel);
            }
        });
    });
    ribbon_group(ui, "Bilingual Typing", pal, |ui| {
        if large_btn_tinted(ui, pal, IconKind::Chakra, pal.saffron, "Hindi Tools", "Phonetic Hindi, GST Calc & Validators") {
            actions.push(RibbonAction::OpenIndicTools);
        }
    });
    ribbon_group(ui, "All 12 Indian Templates", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::NewDoc, "Blank A4", "New Blank A4 Document") {
                actions.push(RibbonAction::NewTemplate { id: "blank", title: "Blank Document" });
            }
            if small_row_tinted(ui, pal, IconKind::Chakra, pal.saffron, "Govt OM", "New Office Memorandum") {
                actions.push(RibbonAction::NewTemplate { id: "govt_om", title: "Office Memorandum" });
            }
            if small_row_tinted(ui, pal, IconKind::Envelope, pal.saffron, "RTI Act", "New RTI Application") {
                actions.push(RibbonAction::NewTemplate { id: "rti", title: "RTI Application" });
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Rupee, pal.green, "GST Invoice", "New GST Tax Invoice (styled table)") {
                actions.push(RibbonAction::NewTemplate { id: "gst_invoice", title: "GST Tax Invoice" });
            }
            if small_row_tinted(ui, pal, IconKind::Table, pal.green, "Salary Slip", "New Monthly Payslip (styled table)") {
                actions.push(RibbonAction::NewTemplate { id: "salary_slip", title: "Salary Slip" });
            }
            if small_row_tinted(ui, pal, IconKind::DocCheck, pal.green, "Board Res.", "New Board Resolution") {
                actions.push(RibbonAction::NewTemplate { id: "board_res", title: "Board Resolution" });
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Shield, pal.danger, "Affidavit", "New Affidavit") {
                actions.push(RibbonAction::NewTemplate { id: "affidavit", title: "Affidavit" });
            }
            if small_row_tinted(ui, pal, IconKind::Bookmark, pal.danger, "Legal Notice", "New Legal Notice") {
                actions.push(RibbonAction::NewTemplate { id: "legal_notice", title: "Legal Notice" });
            }
            if small_row_tinted(ui, pal, IconKind::Grid, pal.saffron, "Tender / NIT", "New Tender Notice (styled table)") {
                actions.push(RibbonAction::NewTemplate { id: "tender", title: "Tender / RFP Notice" });
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Book, pal.accent, "CBSE Paper", "New Exam Question Paper (styled table)") {
                actions.push(RibbonAction::NewTemplate { id: "cbse_paper", title: "Exam Question Paper" });
            }
            if small_row_tinted(ui, pal, IconKind::CoverPage, pal.accent, "Resume (IN)", "New Modern Indian Resume") {
                actions.push(RibbonAction::NewTemplate { id: "resume_in", title: "Modern Indian Resume" });
            }
            if small_row(ui, pal, IconKind::Envelope, "Formal Letter", "New Formal Letter") {
                actions.push(RibbonAction::NewTemplate { id: "letter_in", title: "Formal Letter" });
            }
        });
    });
}

pub fn show_developer(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Content Controls", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::TextBox, "Rich Text", "Insert Rich Text Content Control") {
                cmd(actions, "developer.richText");
            }
            if small_row(ui, pal, IconKind::AlignLeft, "Plain Text", "Insert Plain Text Content Control") {
                cmd(actions, "developer.plainText");
            }
            if small_row(ui, pal, IconKind::Picture, "Picture", "Insert Picture Content Control") {
                cmd(actions, "developer.picture");
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Check, pal.green, "Check Box", "Insert Check Box Control") {
                cmd(actions, "developer.checkBox");
            }
            if small_row(ui, pal, IconKind::Bullets, "Combo Box", "Insert Combo Box Control") {
                cmd(actions, "developer.comboBox");
            }
            if small_row(ui, pal, IconKind::CollapseDown, "Drop Down", "Insert Drop-Down List Control") {
                cmd(actions, "developer.dropDown");
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Calendar, pal.saffron, "Date Picker", "Insert Date Picker Control") {
                cmd(actions, "developer.datePicker");
            }
            if small_row(ui, pal, IconKind::Layers, "Repeating", "Insert Repeating Section Control") {
                cmd(actions, "developer.repeatingSection");
            }
            if small_row(ui, pal, IconKind::GroupIcon, "Building Blk", "Insert Building Block Control") {
                cmd(actions, "developer.buildingBlock");
            }
        });
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Customize, pal.accent, "Design Mode", "Toggle Developer Design Mode") {
                cmd(actions, "developer.designMode");
            }
            if small_row(ui, pal, IconKind::Settings, "Properties", "Content Control Properties") {
                cmd(actions, "developer.properties");
            }
        });
    });
    ribbon_group(ui, "Protect & Inspect", pal, |ui| {
        if large_btn(ui, pal, IconKind::Shield, "Inspect", "Info, Protect & Inspector Studio") {
            actions.push(RibbonAction::OpenBackstagePage("info"));
        }
        if large_btn(ui, pal, IconKind::Bolt, "x2t Status", "Check ONLYOFFICE x2t Sidecar") {
            cmd(actions, "tools.processingEngineStatus");
        }
        if large_btn(ui, pal, IconKind::Settings, "x2t Path", "Configure custom x2t binary path") {
            actions.push(RibbonAction::OpenBackstagePage("options"));
        }
    });
    ribbon_group(ui, "Macros", pal, |ui| {
        ui.vertical(|ui| {
            if small_row_tinted(ui, pal, IconKind::Macro, pal.danger, "Record Macro", "Start / stop recording a macro") {
                cmd(actions, "tools.recordMacro");
            }
            if small_row(ui, pal, IconKind::Macro, "Macros", "Manage saved macros") {
                cmd(actions, "tools.macros");
            }
        });
    });
}

pub fn show_citations(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Zotero & Bibliography", pal, |ui| {
        if large_btn(ui, pal, IconKind::Footnote, "Cite", "Insert Citation") {
            cmd(actions, "references.citation");
        }
        ui.vertical(|ui| {
            for style in ["APA 7", "IEEE", "MLA 9", "Chicago"] {
                if small_btn(ui, pal, style, &format!("Set citation style: {style}")) {
                    cmd_p(actions, "references.citationStyle", json!({"style": style}));
                }
            }
        });
    });
    ribbon_group(ui, "Document Info", pal, |ui| {
        if large_btn(ui, pal, IconKind::Shield, "Properties", "Edit Metadata & Core Properties") {
            actions.push(RibbonAction::OpenBackstagePage("info"));
        }
        if large_btn(ui, pal, IconKind::Search, "Outline", "Open Navigation Headings Pane") {
            actions.push(RibbonAction::ToggleNavPane);
        }
    });
}

pub fn show_help(ui: &mut Ui, pal: &Palette, actions: &mut Vec<RibbonAction>) {
    ribbon_group(ui, "Backstage Studios", pal, |ui| {
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::CoverPage, "Home / New", "Open Template Gallery") {
                actions.push(RibbonAction::OpenBackstagePage("new"));
            }
            if small_row(ui, pal, IconKind::Shield, "Info / Protect", "Open Info & Protect Studio") {
                actions.push(RibbonAction::OpenBackstagePage("info"));
            }
            if small_row(ui, pal, IconKind::Print, "Print Preview", "Open Print Preview Studio") {
                actions.push(RibbonAction::OpenBackstagePage("print"));
            }
        });
        ui.vertical(|ui| {
            if small_row(ui, pal, IconKind::Open, "Open File", "Open Backstage File Browser") {
                actions.push(RibbonAction::OpenBackstagePage("open"));
            }
            if small_row_tinted(ui, pal, IconKind::Save, pal.green, "Save / Export", "Open Save & PDF Export") {
                actions.push(RibbonAction::OpenBackstagePage("save"));
            }
            if small_row(ui, pal, IconKind::Settings, "Options / x2t", "Open Options & Engine") {
                actions.push(RibbonAction::OpenBackstagePage("options"));
            }
        });
    });
    ribbon_group(ui, "Customize", pal, |ui| {
        if large_btn(ui, pal, IconKind::Keyboard, "Shortcuts", "Customize Keyboard Shortcuts") {
            actions.push(RibbonAction::OpenCustomizeShortcuts);
        }
        if large_btn(ui, pal, IconKind::Ribbon, "Ribbon", "Customize Ribbon & QAT") {
            actions.push(RibbonAction::OpenCustomizeRibbon);
        }
        if large_btn(ui, pal, IconKind::Palette, "Themes", "Open Tricolour Theme Studio") {
            actions.push(RibbonAction::OpenThemeStudio);
        }
    });
    ribbon_group(ui, "Commands & Stats", pal, |ui| {
        if large_btn(ui, pal, IconKind::Search, "Tell Me", "Search all commands (Alt+Q)") {
            actions.push(RibbonAction::OpenSearchPalette);
        }
        if large_btn(ui, pal, IconKind::Shield, "Check", "Accessibility & Indic Pane") {
            actions.push(RibbonAction::OpenAccessibilityPane);
        }
        if large_btn(ui, pal, IconKind::Globe, "Stats", "Word Count & Statistics") {
            actions.push(RibbonAction::OpenDialog(DialogKind::WordCount));
        }
    });
    ribbon_group(ui, "Bharat Office", pal, |ui| {
        if large_btn(ui, pal, IconKind::Chakra, "About", "About Bharat Office & Licenses") {
            actions.push(RibbonAction::OpenAbout);
        }
    });
}
