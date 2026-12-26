//! Native themed modals for already-built `wordcraft_engine` Writer features:
//! - **AutoCorrect Options** (`tools.autocorrect`)
//! - **Manage Sources / Citations** (`references.sources`, `references.citation`, `references.citationStyle`)
//! - **Compare & Combine Documents** (`review.compare`, `review.combine`)
//! - **Phonetic Guide / Ruby** (`format.phonetic`)
//! - **Encrypt with Password** (`file.encrypt`)

use bharat_design::{Palette, accent_button, section_header};
use egui::{Align2, Color32, CornerRadius, Key, RichText, ScrollArea, Stroke, TextEdit, Vec2};
use serde_json::{Value, json};
use wordcraft_engine::Session;

const CITATION_STYLES: &[&str] = &[
    "APA",
    "Chicago",
    "GB/T 7714",
    "GOST (name sort)",
    "GOST (title sort)",
    "Harvard (Anglia)",
    "IEEE",
    "ISO 690 (author-date)",
    "ISO 690 (numerical)",
    "MLA",
    "SIST02",
    "Turabian",
];

const SOURCE_KINDS: &[&str] = &[
    "book",
    "bookSection",
    "article",
    "periodical",
    "conference",
    "report",
    "website",
    "film",
    "other",
];

const RUBY_ALIGNS: &[(&str, &str)] = &[
    ("center", "Center"),
    ("distributeLetter", "Distribute (letter)"),
    ("distributeSpace", "Distribute (space)"),
    ("left", "Left"),
    ("right", "Right"),
    ("rightVertical", "Right (vertical)"),
];

/// Persistent scratch state for the Phase 1 & Phase 2 Writer modals.
#[derive(Clone, Debug)]
pub struct WriterDialogsState {
    // AutoCorrect / Options Hub tab (0 = AutoCorrect, 1 = Smart Cut & Paste, 2 = Page Border Art)
    pub options_tab: u8,
    pub ac_from: String,
    pub ac_to: String,
    pub ac_exception: String,
    pub ac_feedback: String,
    // Manage Sources
    pub src_tag: String,
    pub src_kind: usize,
    pub src_author: String,
    pub src_corporate: String,
    pub src_title: String,
    pub src_year: String,
    pub src_publisher: String,
    pub src_city: String,
    pub src_journal: String,
    pub src_pages: String,
    pub src_url: String,
    pub src_cite_pages: String,
    pub src_feedback: String,
    // Compare & Combine
    pub cmp_combine: bool,
    pub cmp_revised_path: String,
    pub cmp_revised_text: String,
    pub cmp_author: String,
    pub cmp_case_changes: bool,
    pub cmp_white_space: bool,
    pub cmp_formatting: bool,
    pub cmp_char_level: bool,
    pub cmp_footnotes: bool,
    pub cmp_show_in: usize,
    pub cmp_feedback: String,
    // Phonetic Guide
    pub ruby_text: String,
    pub ruby_align: usize,
    pub ruby_size: f32,
    pub ruby_offset: f32,
    pub ruby_feedback: String,
    // Encrypt Document
    pub enc_password: String,
    pub enc_confirm: String,
    pub enc_feedback: String,
    // Signature Line & PDF/A
    pub sig_signer: String,
    pub sig_title: String,
    pub sig_feedback: String,
}

impl Default for WriterDialogsState {
    fn default() -> Self {
        Self {
            options_tab: 0,
            ac_from: String::new(),
            ac_to: String::new(),
            ac_exception: String::new(),
            ac_feedback: String::new(),
            src_tag: String::new(),
            src_kind: 0,
            src_author: String::new(),
            src_corporate: String::new(),
            src_title: String::new(),
            src_year: String::new(),
            src_publisher: String::new(),
            src_city: String::new(),
            src_journal: String::new(),
            src_pages: String::new(),
            src_url: String::new(),
            src_cite_pages: String::new(),
            src_feedback: String::new(),
            cmp_combine: false,
            cmp_revised_path: String::new(),
            cmp_revised_text: String::new(),
            cmp_author: "Reviewer".into(),
            cmp_case_changes: false,
            cmp_white_space: false,
            cmp_formatting: true,
            cmp_char_level: false,
            cmp_footnotes: true,
            cmp_show_in: 0,
            cmp_feedback: String::new(),
            ruby_text: String::new(),
            ruby_align: 0,
            ruby_size: 6.0,
            ruby_offset: 0.0,
            ruby_feedback: String::new(),
            enc_password: String::new(),
            enc_confirm: String::new(),
            enc_feedback: String::new(),
            sig_signer: String::new(),
            sig_title: String::new(),
            sig_feedback: String::new(),
        }
    }
}

fn modal_frame(pal: &Palette) -> egui::Frame {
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
        })
}

fn escape_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(Key::Escape))
}

/// Draw the **AutoCorrect Options** modal (`tools.autocorrect`).
pub fn show_autocorrect_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep_open = !escape_pressed(ctx);
    let mut status_out = None;
    let mut changed = false;

    egui::Window::new("AutoCorrect Options")
        .id(egui::Id::unique("bo-modal-autocorrect"))
        .collapsible(false)
        .resizable(true)
        .default_width(580.0)
        .default_height(520.0)
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(ui, "Writer Options & Proofing", "AutoCorrect, Smart Cut & Paste, and Page Border Art", pal);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep_open = false;
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut st.options_tab, 0, "AutoCorrect & AutoFormat");
                ui.selectable_value(&mut st.options_tab, 1, "Smart Cut & Paste");
                ui.selectable_value(&mut st.options_tab, 2, "Page Border Art");
                ui.selectable_value(&mut st.options_tab, 3, "Signature, Find & PDF/A");
            });
            ui.separator();

            ScrollArea::vertical().max_height(390.0).show(ui, |ui| {
                if st.options_tab == 1 {
                    let p = &session.prefs;
                    let mut paste_toggles = vec![
                        ("pasteSmartCutAndPaste", "Use smart cut and paste (master switch)", p.paste_smart_cut_and_paste),
                        ("pasteAdjustsSpacing", "Adjust sentence and word spacing automatically", p.paste_adjusts_spacing),
                        ("pasteAdjustsParagraphSpacing", "Adjust paragraph spacing on paste", p.paste_adjusts_paragraph_spacing),
                        ("pasteAdjustsTableFormatting", "Adjust table formatting and alignment on paste", p.paste_adjusts_table_formatting),
                        ("pasteSmartStyleBehavior", "Smart style behavior on paste", p.paste_smart_style_behavior),
                        ("pasteMergeFormattingOnTable", "Merge formatting when pasting into tables", p.paste_merge_formatting_on_table),
                        ("pasteAdjustsPictureWrap", "Adjust picture wrapping rules on paste", p.paste_adjusts_picture_wrap),
                    ];
                    ui.label(RichText::new("Word 2007 Smart Cut & Paste (All 7 Rules)").size(12.0).strong().color(pal.ink));
                    ui.add_space(4.0);
                    for (key, label, val) in &mut paste_toggles {
                        let prev = *val;
                        ui.checkbox(val, *label);
                        if *val != prev {
                            let _ = session.run("file.options", &json!({ *key: *val }));
                            st.ac_feedback = format!("Updated {label}");
                            status_out = Some(st.ac_feedback.clone());
                            changed = true;
                        }
                    }
                    return;
                }
                if st.options_tab == 2 {
                    ui.label(RichText::new("Page Border Art Presets").size(12.0).strong().color(pal.ink));
                    ui.label(RichText::new("Apply a decorative frame to every page in the document:").size(11.0).color(pal.ink_muted));
                    ui.add_space(6.0);
                    let presets: &[(&str, &str)] = &[
                        ("classic-double", "Classic Double (Slate)"),
                        ("thick-thin", "Thick-Thin Frame (Ink)"),
                        ("ashoka-gold", "Ashoka Gold (Triple)"),
                        ("saffron-wave", "Saffron Wave"),
                        ("temple-emerald", "Temple Emerald"),
                        ("royal-maroon", "Royal Maroon"),
                        ("dot-dash-festive", "Festive Dot-Dash"),
                        ("stars-ink", "Dotted Ribbon"),
                    ];
                    ui.horizontal_wrapped(|ui| {
                        for (id, label) in presets {
                            if ui.button(*label).clicked() {
                                match session.run("design.pageBorders", &json!({ "art": *id, "applyTo": "document" })) {
                                    Ok(_) => {
                                        st.ac_feedback = format!("Applied Page Border Art: {label}");
                                        status_out = Some(st.ac_feedback.clone());
                                        changed = true;
                                    }
                                    Err(e) => st.ac_feedback = format!("{e}"),
                                }
                            }
                        }
                        if ui.button("Remove Page Border").clicked() {
                            let _ = session.run("design.pageBorders", &json!({ "art": "none", "applyTo": "document" }));
                            st.ac_feedback = "Removed page borders.".into();
                            status_out = Some(st.ac_feedback.clone());
                            changed = true;
                        }
                    });
                    return;
                }
                if st.options_tab == 3 {
                    ui.label(RichText::new("Signature Line").size(12.0).strong().color(pal.ink));
                    egui::Grid::new("bo-sig-grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                        ui.label("Signer:");
                        ui.add(TextEdit::singleline(&mut st.sig_signer).desired_width(220.0).hint_text("e.g. A. Sharma"));
                        ui.end_row();
                        ui.label("Title / Role:");
                        ui.add(TextEdit::singleline(&mut st.sig_title).desired_width(220.0).hint_text("e.g. Director"));
                        ui.end_row();
                    });
                    if accent_button(ui, "Insert Signature Line", pal) {
                        match session.run(
                            "insert.signatureLine",
                            &json!({ "signer": st.sig_signer.trim(), "title": st.sig_title.trim() }),
                        ) {
                            Ok(_) => {
                                st.sig_feedback = "Inserted signature line at caret.".into();
                                status_out = Some(st.sig_feedback.clone());
                                changed = true;
                            }
                            Err(e) => st.sig_feedback = format!("{e}"),
                        }
                    }

                    ui.add_space(10.0);
                    ui.separator();
                    ui.label(RichText::new("Archival Export (PDF/A-2b)").size(12.0).strong().color(pal.ink));
                    ui.label(RichText::new("Writes embedded fonts, XMP pdfaid metadata, and archival validation via Krilla.").size(11.0).color(pal.ink_muted));
                    if ui.button("Export PDF/A-2b…").clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .set_file_name("Document-PDFA.pdf")
                            .add_filter("PDF/A-2b Document", &["pdf"])
                            .save_file()
                    {
                        match session.run(
                            "file.save",
                            &json!({ "path": path.to_string_lossy(), "copy": true, "pdfA": true }),
                        ) {
                            Ok(_) => {
                                st.sig_feedback = format!("Exported PDF/A-2b: {}", path.file_name().unwrap_or_default().to_string_lossy());
                                status_out = Some(st.sig_feedback.clone());
                            }
                            Err(e) => st.sig_feedback = format!("PDF/A-2b export failed: {e}"),
                        }
                    }

                    ui.add_space(10.0);
                    ui.separator();
                    ui.label(RichText::new("Find Normalization (Indic / CJK)").size(12.0).strong().color(pal.ink));
                    let mut fi = session.find.fold_indic;
                    let mut fk = session.find.fold_width_kana;
                    if ui.checkbox(&mut fi, "Fold Indic nukta, chandrabindu/anusvara, ZWJ/ZWNJ").changed() {
                        let _ = session.run("edit.find", &json!({ "foldIndic": fi }));
                        st.sig_feedback = "Updated Indic Find normalization.".into();
                    }
                    if ui.checkbox(&mut fk, "Fold full-width/half-width ASCII & Katakana/Hiragana").changed() {
                        let _ = session.run("edit.find", &json!({ "foldWidthKana": fk }));
                        st.sig_feedback = "Updated CJK Find normalization.".into();
                    }
                    if !st.sig_feedback.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new(&st.sig_feedback).size(11.0).color(pal.ink_muted));
                    }
                    return;
                }

                let ac = session.prefs.autocorrect.clone();
                let mut toggles: Vec<(&'static str, &'static str, bool)> = vec![
                    ("enabled", "Enable AutoCorrect & AutoFormat As You Type", ac.enabled),
                    ("replaceText", "Replace text as you type", ac.replace_text),
                    ("twoInitialCaps", "Correct TWo INitial CApitals", ac.two_initial_caps),
                    ("capSentences", "Capitalize first letter of sentences", ac.cap_sentences),
                    ("capCells", "Capitalize first letter of table cells", ac.cap_cells),
                    ("capDays", "Capitalize names of days", ac.cap_days),
                    ("capsLock", "Correct accidental usage of cAPS LOCK", ac.caps_lock),
                    ("smartQuotes", "Replace \"straight quotes\" with “smart quotes”", ac.smart_quotes),
                    ("fractions", "Replace fractions (1/2) with fraction characters (½)", ac.fractions),
                    ("ordinals", "Superscript ordinals (1st, 2nd)", ac.ordinals),
                    ("boldItalic", "*Bold* and _italic_ with real formatting", ac.bold_italic),
                    ("dashes", "Replace hyphens (--) with dashes", ac.dashes),
                    ("links", "Internet and network paths with hyperlinks", ac.links),
                    ("bullets", "Automatic bulleted lists", ac.bullets),
                    ("numbering", "Automatic numbered lists", ac.numbering),
                    ("borderLines", "Border lines", ac.border_lines),
                    ("tabIndent", "Set left- and first-indent with tabs and backspaces", ac.tab_indent),
                    ("headingStyles", "Built-in Heading styles on double Enter", ac.heading_styles),
                    ("doubleSpacePeriod", "Insert period with double-space", ac.double_space_period),
                    ("autoCreateTables", "Auto-create tables from +---+ lines", ac.auto_create_tables),
                    ("listBeginningFormatting", "Repeat formatting from beginning of list item", ac.list_beginning_formatting),
                    ("stylesBasedOnSelections", "Suggest/apply styles based on selection", ac.styles_based_on_selections),
                    ("defineStylesFromFormatting", "Define styles automatically from formatting", ac.define_styles_from_formatting),
                ];

                ui.label(RichText::new("Core AutoCorrect & AutoFormat Rules").size(12.0).strong().color(pal.ink));
                ui.add_space(4.0);
                for (key, label, val) in &mut toggles {
                    let prev = *val;
                    ui.checkbox(val, *label);
                    if *val != prev {
                        let _ = session.run("tools.autocorrect", &json!({ *key: *val }));
                        status_out = Some(format!("Updated AutoCorrect: {label}"));
                        changed = true;
                    }
                }

                ui.add_space(10.0);
                ui.separator();
                ui.label(RichText::new("Custom Replacements").size(12.0).strong().color(pal.ink));
                ui.horizontal(|ui| {
                    ui.label("Replace:");
                    ui.add(TextEdit::singleline(&mut st.ac_from).desired_width(110.0).hint_text("teh"));
                    ui.label("With:");
                    ui.add(TextEdit::singleline(&mut st.ac_to).desired_width(180.0).hint_text("the"));
                    if accent_button(ui, "Add", pal) {
                        match session.run(
                            "tools.autocorrect",
                            &json!({ "add": { "from": st.ac_from.trim(), "to": st.ac_to } }),
                        ) {
                            Ok(_) => {
                                st.ac_feedback = format!("Added '{}' → '{}'", st.ac_from.trim(), st.ac_to);
                                st.ac_from.clear();
                                st.ac_to.clear();
                                changed = true;
                            }
                            Err(e) => st.ac_feedback = format!("{e}"),
                        }
                    }
                });

                let entries = session.prefs.autocorrect.entries.clone();
                if !entries.is_empty() {
                    ui.add_space(4.0);
                    for (from, to) in entries.iter().take(40) {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{from}  →  {to}")).size(11.5).color(pal.ink));
                            if ui.small_button("Delete").clicked() {
                                let _ = session.run("tools.autocorrect", &json!({ "delete": from }));
                                st.ac_feedback = format!("Removed '{from}'");
                                changed = true;
                            }
                        });
                    }
                }

                ui.add_space(10.0);
                ui.separator();
                ui.label(RichText::new("Sentence-End Exceptions").size(12.0).strong().color(pal.ink));
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut st.ac_exception).desired_width(140.0).hint_text("approx."));
                    if ui.button("Add Exception").clicked() {
                        match session.run("tools.autocorrect", &json!({ "addException": st.ac_exception.trim() })) {
                            Ok(_) => {
                                st.ac_feedback = format!("Added exception '{}'", st.ac_exception.trim());
                                st.ac_exception.clear();
                                changed = true;
                            }
                            Err(e) => st.ac_feedback = format!("{e}"),
                        }
                    }
                });
                let exs = session.prefs.autocorrect.exceptions.clone();
                if !exs.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for ex in exs {
                            if ui.small_button(format!("{ex} ×")).clicked() {
                                let _ = session.run("tools.autocorrect", &json!({ "deleteException": ex }));
                                changed = true;
                            }
                        }
                    });
                }
            });

            if !st.ac_feedback.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&st.ac_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    (keep_open, status_out, changed)
}

/// Draw the **Manage Sources / Citations** modal (`references.sources`).
pub fn show_manage_sources_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep_open = !escape_pressed(ctx);
    let mut status_out = None;
    let mut changed = false;

    egui::Window::new("Manage Sources & Citations")
        .id(egui::Id::unique("bo-modal-sources"))
        .collapsible(false)
        .resizable(true)
        .default_width(680.0)
        .default_height(530.0)
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(ui, "Manage Sources", "12 Word citation styles + Sources.xml import", pal);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep_open = false;
                    }
                });
            });
            ui.separator();

            ui.horizontal(|ui| {
                ui.label(RichText::new("Citation Style:").size(11.5).strong().color(pal.ink));
                let cur_style = session.bib_style.clone();
                egui::ComboBox::from_id_salt("bo-bib-style")
                    .selected_text(&cur_style)
                    .show_ui(ui, |ui| {
                        for style_name in CITATION_STYLES {
                            if ui.selectable_label(cur_style == *style_name, *style_name).clicked() {
                                match session.run("references.citationStyle", &json!({ "style": style_name })) {
                                    Ok(_) => {
                                        st.src_feedback = format!("Citation style set to {style_name}");
                                        status_out = Some(st.src_feedback.clone());
                                        changed = true;
                                    }
                                    Err(e) => st.src_feedback = format!("{e}"),
                                }
                            }
                        }
                    });
                if ui.button("Import Sources.xml…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Word Bibliography XML", &["xml"])
                        .pick_file()
                {
                    match session.run("references.sources", &json!({ "import": path.to_string_lossy() })) {
                        Ok(_) => {
                            st.src_feedback = format!("Imported {}", path.file_name().unwrap_or_default().to_string_lossy());
                            changed = true;
                        }
                        Err(e) => st.src_feedback = format!("{e}"),
                    }
                }
                if ui.button("Insert Bibliography").clicked() {
                    match session.run("references.bibliography", &json!({})) {
                        Ok(_) => {
                            st.src_feedback = "Inserted Bibliography at caret".into();
                            changed = true;
                        }
                        Err(e) => st.src_feedback = format!("{e}"),
                    }
                }
            });

            ui.add_space(6.0);
            ui.columns(2, |cols| {
                cols[0].label(RichText::new("Sources in Document").size(12.0).strong().color(pal.ink));
                cols[0].horizontal(|ui| {
                    ui.label("Cite pages:");
                    ui.add(TextEdit::singleline(&mut st.src_cite_pages).desired_width(70.0).hint_text("12-15"));
                });
                let sources = session.doc.sources.clone();
                ScrollArea::vertical().id_salt("bo-sources-list").max_height(310.0).show(&mut cols[0], |ui| {
                    if sources.is_empty() {
                        ui.label(RichText::new("No bibliography sources yet. Add one on the right or import Sources.xml.").size(11.0).color(pal.ink_muted));
                    }
                    for s in sources {
                        egui::Frame::NONE
                            .fill(pal.card_alt)
                            .stroke(Stroke::new(1.0, pal.divider))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                let who = if !s.corporate.is_empty() { &s.corporate } else { &s.author };
                                ui.label(RichText::new(format!("[{}] {}", s.tag, s.title)).strong().size(11.5).color(pal.ink));
                                ui.label(RichText::new(format!("{who} · {} · {}", s.year, s.kind)).size(10.8).color(pal.ink_muted));
                                ui.horizontal(|ui| {
                                    if ui.small_button("Insert Citation").clicked() {
                                        let mut p = json!({ "tag": s.tag });
                                        if !st.src_cite_pages.trim().is_empty() {
                                            p["pages"] = json!(st.src_cite_pages.trim());
                                        }
                                        match session.run("references.citation", &p) {
                                            Ok(_) => {
                                                st.src_feedback = format!("Cited [{}]", s.tag);
                                                changed = true;
                                            }
                                            Err(e) => st.src_feedback = format!("{e}"),
                                        }
                                    }
                                    if ui.small_button("Delete").clicked() {
                                        match session.run("references.sources", &json!({ "remove": s.tag })) {
                                            Ok(_) => {
                                                st.src_feedback = format!("Deleted [{}]", s.tag);
                                                changed = true;
                                            }
                                            Err(e) => st.src_feedback = format!("{e}"),
                                        }
                                    }
                                });
                            });
                        ui.add_space(4.0);
                    }
                });

                cols[1].label(RichText::new("Add Source").size(12.0).strong().color(pal.ink));
                ScrollArea::vertical().id_salt("bo-sources-add").max_height(335.0).show(&mut cols[1], |ui| {
                    egui::Grid::new("bo-source-form").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                        ui.label("Type:");
                        egui::ComboBox::from_id_salt("bo-src-kind")
                            .selected_text(SOURCE_KINDS[st.src_kind])
                            .show_ui(ui, |ui| {
                                for (i, k) in SOURCE_KINDS.iter().enumerate() {
                                    ui.selectable_value(&mut st.src_kind, i, *k);
                                }
                            });
                        ui.end_row();
                        ui.label("Tag:");
                        ui.add(TextEdit::singleline(&mut st.src_tag).hint_text("Smi20"));
                        ui.end_row();
                        ui.label("Author:");
                        ui.add(TextEdit::singleline(&mut st.src_author).hint_text("Last, First; ..."));
                        ui.end_row();
                        ui.label("Corporate:");
                        ui.add(TextEdit::singleline(&mut st.src_corporate).hint_text("Optional org"));
                        ui.end_row();
                        ui.label("Title:");
                        ui.add(TextEdit::singleline(&mut st.src_title));
                        ui.end_row();
                        ui.label("Year:");
                        ui.add(TextEdit::singleline(&mut st.src_year).desired_width(90.0));
                        ui.end_row();
                        ui.label("Publisher:");
                        ui.add(TextEdit::singleline(&mut st.src_publisher));
                        ui.end_row();
                        ui.label("City:");
                        ui.add(TextEdit::singleline(&mut st.src_city));
                        ui.end_row();
                        ui.label("Journal:");
                        ui.add(TextEdit::singleline(&mut st.src_journal));
                        ui.end_row();
                        ui.label("Pages:");
                        ui.add(TextEdit::singleline(&mut st.src_pages).desired_width(90.0));
                        ui.end_row();
                        ui.label("URL:");
                        ui.add(TextEdit::singleline(&mut st.src_url));
                        ui.end_row();
                    });
                    ui.add_space(6.0);
                    if accent_button(ui, "Add Source", pal) {
                        let tag = if st.src_tag.trim().is_empty() {
                            let prefix: String = st
                                .src_author
                                .chars()
                                .filter(|c| c.is_ascii_alphabetic())
                                .take(3)
                                .collect();
                            format!("{}{}", if prefix.is_empty() { "Src" } else { &prefix }, st.src_year.trim())
                        } else {
                            st.src_tag.trim().to_string()
                        };
                        let src = json!({
                            "tag": tag,
                            "kind": SOURCE_KINDS[st.src_kind],
                            "author": st.src_author.trim(),
                            "corporate": st.src_corporate.trim(),
                            "title": st.src_title.trim(),
                            "year": st.src_year.trim(),
                            "publisher": st.src_publisher.trim(),
                            "city": st.src_city.trim(),
                            "journal": st.src_journal.trim(),
                            "pages": st.src_pages.trim(),
                            "url": st.src_url.trim(),
                        });
                        match session.run("references.sources", &json!({ "add": src })) {
                            Ok(_) => {
                                st.src_feedback = format!("Added source [{tag}]");
                                status_out = Some(st.src_feedback.clone());
                                st.src_tag.clear();
                                st.src_title.clear();
                                changed = true;
                            }
                            Err(e) => st.src_feedback = format!("{e}"),
                        }
                    }
                });
            });

            if !st.src_feedback.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&st.src_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    (keep_open, status_out, changed)
}

/// Draw the **Compare & Combine Documents** modal (`review.compare` / `review.combine`).
pub fn show_compare_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep_open = !escape_pressed(ctx);
    let mut status_out = None;
    let mut changed = false;

    egui::Window::new("Compare & Combine Documents")
        .id(egui::Id::unique("bo-modal-compare"))
        .collapsible(false)
        .resizable(true)
        .default_width(560.0)
        .default_height(460.0)
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(ui, "Compare / Combine", "Tracked diff against the current document", pal);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep_open = false;
                    }
                });
            });
            ui.separator();

            ui.horizontal(|ui| {
                ui.selectable_value(&mut st.cmp_combine, false, "Compare");
                ui.selectable_value(&mut st.cmp_combine, true, "Combine");
            });
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label("Revised file:");
                ui.add(TextEdit::singleline(&mut st.cmp_revised_path).desired_width(310.0).hint_text("Pick .docx / .odt / .txt…"));
                if ui.button("Browse…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Documents", &["docx", "odt", "rtf", "txt", "md"])
                        .pick_file()
                {
                    st.cmp_revised_path = path.to_string_lossy().to_string();
                }
            });
            ui.label(RichText::new("Or paste revised text (used when no file path is set):").size(11.0).color(pal.ink_muted));
            ui.add(
                TextEdit::multiline(&mut st.cmp_revised_text)
                    .desired_width(f32::INFINITY)
                    .desired_rows(5)
                    .hint_text("Paste revised document text here…"),
            );

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Label changes as:");
                ui.add(TextEdit::singleline(&mut st.cmp_author).desired_width(140.0));
                ui.label("Show in:");
                let show_opts = ["original", "revised", "new"];
                egui::ComboBox::from_id_salt("bo-cmp-show")
                    .selected_text(show_opts[st.cmp_show_in])
                    .show_ui(ui, |ui| {
                        for (i, o) in show_opts.iter().enumerate() {
                            ui.selectable_value(&mut st.cmp_show_in, i, *o);
                        }
                    });
            });

            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut st.cmp_case_changes, "Case changes");
                ui.checkbox(&mut st.cmp_white_space, "White space");
                ui.checkbox(&mut st.cmp_formatting, "Formatting");
                ui.checkbox(&mut st.cmp_char_level, "Character level");
                ui.checkbox(&mut st.cmp_footnotes, "Footnotes");
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = if st.cmp_combine { "Run Combine" } else { "Run Compare" };
                if accent_button(ui, label, pal) {
                    let show_opts = ["original", "revised", "new"];
                    let mut params = json!({
                        "author": st.cmp_author.trim(),
                        "caseChanges": st.cmp_case_changes,
                        "whiteSpace": st.cmp_white_space,
                        "formatting": st.cmp_formatting,
                        "level": if st.cmp_char_level { "character" } else { "word" },
                        "footnotes": st.cmp_footnotes,
                        "showIn": show_opts[st.cmp_show_in],
                    });
                    if !st.cmp_revised_path.trim().is_empty() {
                        params["path"] = json!(st.cmp_revised_path.trim());
                    } else if !st.cmp_revised_text.is_empty() {
                        params["text"] = json!(st.cmp_revised_text);
                    } else {
                        st.cmp_feedback = "Select a revised file or paste revised text first.".into();
                        return;
                    }
                    let cmd = if st.cmp_combine { "review.combine" } else { "review.compare" };
                    match session.run(cmd, &params) {
                        Ok(res) => {
                            let n = res.get("changes").and_then(Value::as_u64).unwrap_or(0);
                            st.cmp_feedback = format!("Done — {n} tracked change(s) found.");
                            status_out = Some(st.cmp_feedback.clone());
                            changed = true;
                        }
                        Err(e) => st.cmp_feedback = format!("{e}"),
                    }
                }
            });

            if !st.cmp_feedback.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&st.cmp_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    (keep_open, status_out, changed)
}

/// Draw the **Phonetic Guide (Ruby)** modal (`format.phonetic`).
pub fn show_phonetic_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterDialogsState,
) -> (bool, Option<String>, bool) {
    let mut keep_open = !escape_pressed(ctx);
    let mut status_out = None;
    let mut changed = false;

    egui::Window::new("Phonetic Guide")
        .id(egui::Id::unique("bo-modal-phonetic"))
        .collapsible(false)
        .resizable(false)
        .default_width(400.0)
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(ui, "Phonetic Guide", "Add ruby / pronunciation text above selection", pal);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep_open = false;
                    }
                });
            });
            ui.separator();

            let base_preview = session.selected_text();
            ui.label(
                RichText::new(format!(
                    "Base text: {}",
                    if base_preview.trim().is_empty() { "(select text first)" } else { base_preview.trim() }
                ))
                .size(11.5)
                .color(pal.ink),
            );
            ui.add_space(6.0);

            egui::Grid::new("bo-phonetic-grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label("Ruby text:");
                ui.add(TextEdit::singleline(&mut st.ruby_text).desired_width(210.0).hint_text("e.g. かんじ / pīnyīn"));
                ui.end_row();
                ui.label("Alignment:");
                egui::ComboBox::from_id_salt("bo-ruby-align")
                    .selected_text(RUBY_ALIGNS[st.ruby_align].1)
                    .show_ui(ui, |ui| {
                        for (i, (_, lbl)) in RUBY_ALIGNS.iter().enumerate() {
                            ui.selectable_value(&mut st.ruby_align, i, *lbl);
                        }
                    });
                ui.end_row();
                ui.label("Size (pt):");
                ui.add(egui::DragValue::new(&mut st.ruby_size).range(1.0..=72.0).speed(0.5));
                ui.end_row();
                ui.label("Offset (pt):");
                ui.add(egui::DragValue::new(&mut st.ruby_offset).range(-24.0..=24.0).speed(0.5));
                ui.end_row();
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if accent_button(ui, "Apply", pal) {
                    let params = json!({
                        "ruby": st.ruby_text.trim(),
                        "align": RUBY_ALIGNS[st.ruby_align].0,
                        "size": st.ruby_size,
                        "offset": st.ruby_offset,
                    });
                    match session.run("format.phonetic", &params) {
                        Ok(_) => {
                            st.ruby_feedback = "Applied phonetic guide.".into();
                            status_out = Some(st.ruby_feedback.clone());
                            changed = true;
                            keep_open = false;
                        }
                        Err(e) => st.ruby_feedback = format!("{e}"),
                    }
                }
                if ui.button("Remove Ruby").clicked() {
                    match session.run("format.phonetic", &json!({ "ruby": Value::Null })) {
                        Ok(_) => {
                            st.ruby_feedback = "Removed phonetic guide.".into();
                            status_out = Some(st.ruby_feedback.clone());
                            changed = true;
                            keep_open = false;
                        }
                        Err(e) => st.ruby_feedback = format!("{e}"),
                    }
                }
            });

            if !st.ruby_feedback.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&st.ruby_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    (keep_open, status_out, changed)
}

/// Draw the **Encrypt with Password** modal (`file.encrypt`).
pub fn show_encrypt_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    st: &mut WriterDialogsState,
) -> (bool, Option<String>) {
    let mut keep_open = !escape_pressed(ctx);
    let mut status_out = None;

    egui::Window::new("Encrypt with Password")
        .id(egui::Id::unique("bo-modal-encrypt"))
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .constrain(true)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(ui, "Encrypt Document", "Protects saved .docx / .odt files with a password", pal);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep_open = false;
                    }
                });
            });
            ui.separator();

            let encrypted = session.password.is_some();
            ui.label(
                RichText::new(if encrypted {
                    "Status: Password protection is ENABLED for saves."
                } else {
                    "Status: Not password-protected."
                })
                .strong()
                .size(11.5)
                .color(if encrypted { Color32::from_rgb(0x10, 0x7C, 0x41) } else { pal.ink_muted }),
            );
            ui.add_space(6.0);

            egui::Grid::new("bo-encrypt-grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label("Password:");
                ui.add(TextEdit::singleline(&mut st.enc_password).password(true).desired_width(220.0));
                ui.end_row();
                ui.label("Confirm:");
                ui.add(TextEdit::singleline(&mut st.enc_confirm).password(true).desired_width(220.0));
                ui.end_row();
            });
            ui.add_space(4.0);
            ui.label(RichText::new("If you forget this password, the file cannot be recovered.").size(10.8).color(pal.ink_muted));

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if accent_button(ui, "Set Password", pal) {
                    if st.enc_password.is_empty() {
                        st.enc_feedback = "Enter a password (or click Remove Password).".into();
                    } else if st.enc_password != st.enc_confirm {
                        st.enc_feedback = "Passwords do not match.".into();
                    } else {
                        match session.run("file.encrypt", &json!({ "password": st.enc_password })) {
                            Ok(_) => {
                                st.enc_password.clear();
                                st.enc_confirm.clear();
                                st.enc_feedback = "Password set — save the document to write the encrypted file.".into();
                                status_out = Some("Document encryption enabled (save to apply)".into());
                                keep_open = false;
                            }
                            Err(e) => st.enc_feedback = format!("{e}"),
                        }
                    }
                }
                if encrypted && ui.button("Remove Password").clicked() {
                    match session.run("file.encrypt", &json!({ "password": Value::Null })) {
                        Ok(_) => {
                            st.enc_password.clear();
                            st.enc_confirm.clear();
                            st.enc_feedback = "Password removed — save the document to update the file.".into();
                            status_out = Some("Document encryption removed (save to apply)".into());
                            keep_open = false;
                        }
                        Err(e) => st.enc_feedback = format!("{e}"),
                    }
                }
            });

            if !st.enc_feedback.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&st.enc_feedback).size(11.0).color(pal.ink_muted));
            }
        });

    (keep_open, status_out)
}
