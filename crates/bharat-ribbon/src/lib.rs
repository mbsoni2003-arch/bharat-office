//! **bharat-ribbon** — complete MS Office–parity floating Ribbon Card for **Bharat Office**.
//!
//! Includes all **13 WordCraft primary tabs** + **`Indic ₹`** flagship tab, all
//! **7 contextual tabs** (`Table Design`, `Table Layout`, `Picture Format`, `Shape Format`,
//! `Equation`, `Chart Design`, `SmartArt Design`), visual galleries, KeyTip badges, and
//! full rendering of user-created custom groups from `wordcraft_engine::ribbon::RibbonLayout`.

mod advanced_tabs;
mod contextual_tabs;
mod core_tabs;
mod galleries;
mod helpers;

use bharat_design::{
    BharatTheme, KeytipAnchor, Palette, keytip_badge, paint_card, ribbon_group, ribbon_tab_button,
};
use bharat_dialogs::DialogKind;
use bharat_icons::{IconKind, icon_button};
use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Ui, Vec2};
use serde_json::{Value, json};
use wordcraft_engine::Session;
use wordcraft_engine::ribbon::{CustomGroup, RibbonLayout};

pub use helpers::{CONTEXTUAL_KEYTIPS, PRIMARY_KEYTIPS, tab_keytip};

/// Snapshot of host UI state passed into the Ribbon each frame.
pub struct RibbonViewState {
    pub active_tab: String,
    pub collapsed: bool,
    pub keytips_active: bool,
    pub active_theme: BharatTheme,
    pub font_family: String,
    pub font_size: f32,
    pub show_ruler: bool,
    pub show_margin_guides: bool,
    pub nav_pane_open: bool,
    pub language_name: String,
    pub today_ymd: (u8, u8, u16),
}

/// Actions emitted by clicking any Ribbon tab or control.
#[derive(Clone, Debug)]
pub enum RibbonAction {
    SwitchTab(String),
    ToggleCollapse,
    OpenBackstage,
    OpenBackstagePage(&'static str),
    OpenAbout,
    OpenCustomizeRibbon,
    OpenCustomizeShortcuts,
    OpenSearchPalette,
    OpenThemeStudio,
    CycleTheme,
    OpenIndicTools,
    OpenDialog(DialogKind),
    SelectTheme(BharatTheme),
    ExportPdf,
    ToggleRuler,
    ToggleMarginGuides,
    ToggleNavPane,
    OpenStylesPane,
    OpenClipboardPane,
    OpenReviewPane,
    OpenAccessibilityPane,
    SetZoom(u32),
    InsertRupee { with_words: bool },
    InsertGstSummary,
    InsertFyLabel,
    InsertLocalizedDigits,
    NewTemplate { id: &'static str, title: &'static str },
    Command { id: String, params: Value },
}

/// Detect which contextual tabs apply to the active caret/selection inside `session`.
pub fn active_contextual_tabs(session: &Session) -> Vec<&'static str> {
    let mut tabs = Vec::new();
    if session.sel.focus.path.cell().is_some() {
        tabs.push("Table Design");
        tabs.push("Table Layout");
    }
    if wordcraft_engine::cmd::objects::has_picture_format_target(session) {
        tabs.push("Picture Format");
    }
    if matches!(
        wordcraft_engine::cmd::objects::selected_or_text_box(session),
        Some((_, wordcraft_doc::para::InlineObject::Shape { .. } | wordcraft_doc::para::InlineObject::Group { .. }))
    ) {
        tabs.push("Shape Format");
    }
    if wordcraft_engine::cmd::smart_art::selected_smart_art(session).is_some() {
        tabs.push("SmartArt Design");
    }
    if wordcraft_engine::cmd::chart::selected_chart(session).is_some() {
        tabs.push("Chart Design");
    }
    if session.math.is_some() {
        tabs.push("Equation");
    }
    if matches!(
        session.sel.focus.story,
        wordcraft_doc::StoryRef::Part(id)
            if session.doc.parts.get(&id).is_some_and(|p| matches!(p.kind, wordcraft_doc::PartKind::Header | wordcraft_doc::PartKind::Footer))
    ) {
        tabs.push("Header & Footer");
    }
    if format!("{:?}", session.view.mode) == "Outline" {
        tabs.push("Outlining");
    }
    tabs
}

/// Draw the floating rounded Bharat Office Ribbon Card and return all triggered [`RibbonAction`]s.
pub fn show_ribbon(
    ui: &mut Ui,
    pal: &Palette,
    session: &Session,
    layout: &RibbonLayout,
    state: &RibbonViewState,
) -> Vec<RibbonAction> {
    let mut actions = Vec::new();
    let outer = ui.available_rect_before_wrap();
    let pad_x = 12.0;
    let card_h = if state.collapsed { 42.0 } else { bharat_design::widgets::RIBBON_CARD_H };
    let card_rect = Rect::from_min_max(
        Pos2::new(outer.min.x + pad_x, outer.min.y + 8.0),
        Pos2::new(outer.max.x - pad_x, outer.min.y + 8.0 + card_h),
    );
    ui.allocate_space(Vec2::new(outer.width(), card_h + 14.0));
    paint_card(ui.painter(), card_rect, 12, pal.card, pal.border, pal.shadow);

    let contextual = active_contextual_tabs(session);
    let tab_bar_rect = Rect::from_min_max(
        card_rect.min + Vec2::new(10.0, 5.0),
        Pos2::new(card_rect.max.x - 10.0, card_rect.min.y + 36.0),
    );

    let mut tab_ui = ui.new_child(egui::UiBuilder::new().max_rect(tab_bar_rect));
    tab_ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;

        // Bold rounded `File` pill button.
        let file_resp = ui.add(
            egui::Button::new(egui::RichText::new("File").size(12.5).strong().color(pal.accent_ink))
                .fill(pal.accent)
                .corner_radius(CornerRadius::same(7))
                .min_size(Vec2::new(50.0, 24.0)),
        );
        if state.keytips_active {
            keytip_badge(ui.painter(), KeytipAnchor { pos: file_resp.rect.center_bottom() + Vec2::new(0.0, 2.0), code: "F" }, pal);
        }
        if file_resp.clicked() {
            actions.push(RibbonAction::OpenBackstage);
        }

        ui.add_space(4.0);

        // Reserve right-side controls first so narrow windows scroll tabs instead of overlapping!
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let icon = if state.collapsed { IconKind::CollapseDown } else { IconKind::CollapseUp };
            if icon_button(ui, icon, 24.0, pal.ink_muted, pal.card_hover, "Collapse / Expand Ribbon") {
                actions.push(RibbonAction::ToggleCollapse);
            }
            if ui
                .add(
                    egui::Button::new(egui::RichText::new("Customize").size(11.0).color(pal.ink_muted))
                        .fill(pal.card_alt)
                        .stroke(Stroke::new(1.0, pal.divider))
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0, 22.0)),
                )
                .on_hover_text("Customize Ribbon & Quick Access Toolbar")
                .clicked()
            {
                actions.push(RibbonAction::OpenCustomizeRibbon);
            }

            let tabs_w = (ui.available_width() - 6.0).max(80.0);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("bo-ribbon-tab-scroll")
                    .max_width(tabs_w)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            for entry in layout.tabs().iter() {
                                if entry.hidden {
                                    continue;
                                }
                                let active = state.active_tab == entry.name;
                                let resp = ribbon_tab_button(ui, &entry.name, active, pal);
                                if state.keytips_active
                                    && let Some(code) = tab_keytip(&entry.name)
                                {
                                    keytip_badge(ui.painter(), KeytipAnchor { pos: resp.rect.center_bottom() + Vec2::new(0.0, 2.0), code }, pal);
                                }
                                if resp.clicked() {
                                    actions.push(RibbonAction::SwitchTab(entry.name.clone()));
                                }
                            }

                            // First-class flagship **Indic ₹** tab.
                            let indic_resp = ribbon_tab_button(ui, "Indic ₹", state.active_tab == "Indic", pal);
                            if state.keytips_active {
                                keytip_badge(ui.painter(), KeytipAnchor { pos: indic_resp.rect.center_bottom() + Vec2::new(0.0, 2.0), code: "I" }, pal);
                            }
                            if indic_resp.clicked() {
                                actions.push(RibbonAction::SwitchTab("Indic".into()));
                            }

                            // Contextual tabs (auto-shown when inside Table, Picture, Shape, Chart, SmartArt, Equation).
                            if !contextual.is_empty() {
                                ui.add_space(4.0);
                                let sep_rect = ui.allocate_exact_size(Vec2::new(2.0, 20.0), egui::Sense::hover()).0;
                                ui.painter().rect_filled(sep_rect, CornerRadius::same(1), pal.saffron);
                                ui.add_space(2.0);
                            }
                            for ctx_tab in &contextual {
                                let active = state.active_tab == *ctx_tab;
                                let resp = ui.add(
                                    egui::Button::new(
                                        egui::RichText::new(*ctx_tab)
                                            .size(11.5)
                                            .strong()
                                            .color(if active { Color32::WHITE } else { pal.saffron }),
                                    )
                                    .fill(if active { pal.saffron } else { Color32::from_rgba_unmultiplied(pal.saffron.r(), pal.saffron.g(), pal.saffron.b(), 34) })
                                    .stroke(Stroke::new(1.0, if active { pal.saffron } else { Color32::from_rgba_unmultiplied(pal.saffron.r(), pal.saffron.g(), pal.saffron.b(), 120) }))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(0.0, 23.0)),
                                );
                                if state.keytips_active
                                    && let Some(code) = tab_keytip(ctx_tab)
                                {
                                    keytip_badge(ui.painter(), KeytipAnchor { pos: resp.rect.center_bottom() + Vec2::new(0.0, 2.0), code }, pal);
                                }
                                if resp.clicked() {
                                    actions.push(RibbonAction::SwitchTab((*ctx_tab).to_string()));
                                }
                            }
                        });
                    });
            });
        });
    });

    if state.collapsed {
        return actions;
    }

    ui.painter().line_segment(
        [Pos2::new(card_rect.min.x + 12.0, card_rect.min.y + 40.0), Pos2::new(card_rect.max.x - 12.0, card_rect.min.y + 40.0)],
        Stroke::new(1.0, pal.divider),
    );

    let body_rect = Rect::from_min_max(
        Pos2::new(card_rect.min.x + 12.0, card_rect.min.y + 45.0),
        Pos2::new(card_rect.max.x - 12.0, card_rect.max.y - 6.0),
    );
    let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));
    let custom_groups: Vec<CustomGroup> = layout
        .tabs()
        .iter()
        .find(|t| t.name == state.active_tab)
        .map(|t| t.groups.clone())
        .unwrap_or_default();

    egui::ScrollArea::horizontal()
        .id_salt("bo-ribbon-scroll")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(&mut body_ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            match state.active_tab.as_str() {
                "Home" => core_tabs::show_home(ui, pal, session, state, &mut actions),
                "Insert" => core_tabs::show_insert(ui, pal, state, &mut actions),
                "Draw" => core_tabs::show_draw(ui, pal, &mut actions),
                "Design" => core_tabs::show_design(ui, pal, state, &mut actions),
                "Layout" => core_tabs::show_layout(ui, pal, &mut actions),
                "References" => advanced_tabs::show_references(ui, pal, &session.bib_style, &mut actions),
                "Mailings" => advanced_tabs::show_mailings(ui, pal, &mut actions),
                "Review" => advanced_tabs::show_review(ui, pal, session.doc.settings.track_changes, &mut actions),
                "View" => advanced_tabs::show_view(ui, pal, state, &mut actions),
                "Indic" => advanced_tabs::show_indic(ui, pal, state, &mut actions),
                "Developer" => advanced_tabs::show_developer(ui, pal, &mut actions),
                "Citations" => advanced_tabs::show_citations(ui, pal, &mut actions),
                "Help" => advanced_tabs::show_help(ui, pal, &mut actions),
                "Table Design" => contextual_tabs::show_table_design(ui, pal, session, &mut actions),
                "Table Layout" => contextual_tabs::show_table_layout(ui, pal, &mut actions),
                "Picture Format" => contextual_tabs::show_picture_format(ui, pal, &mut actions),
                "Shape Format" => contextual_tabs::show_shape_format(ui, pal, &mut actions),
                "Equation" => contextual_tabs::show_equation(ui, pal, &mut actions),
                "Chart Design" => contextual_tabs::show_chart_design(ui, pal, &mut actions),
                "SmartArt Design" => contextual_tabs::show_smart_art_design(ui, pal, &mut actions),
                "Header & Footer" => contextual_tabs::show_header_footer(ui, pal, &mut actions),
                "Outlining" => contextual_tabs::show_outlining(ui, pal, &mut actions),
                "Print Preview" => contextual_tabs::show_print_preview(ui, pal, &mut actions),
                _ => {
                    if custom_groups.is_empty() {
                        ribbon_group(ui, &state.active_tab, pal, |ui| {
                            if helpers::large_btn(ui, pal, IconKind::Customize, "Customize", "Add commands to this custom tab") {
                                actions.push(RibbonAction::OpenCustomizeRibbon);
                            }
                        });
                    }
                }
            }

            // Append any user-created custom groups from WordCraft's `RibbonLayout`.
            for g in &custom_groups {
                ribbon_group(ui, &g.name, pal, |ui| {
                    ui.horizontal(|ui| {
                        for cmd_id in &g.commands {
                            let label = session.registry.get(cmd_id).map(|s| s.label).unwrap_or(cmd_id.as_str());
                            if helpers::small_btn(ui, pal, label, cmd_id) {
                                actions.push(RibbonAction::Command { id: cmd_id.clone(), params: json!({}) });
                            }
                        }
                    });
                });
            }
        });
    });

    actions
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn every_primary_and_contextual_keytip_is_unique() {
        let mut seen = BTreeSet::new();
        for (tab, code) in PRIMARY_KEYTIPS.iter().chain(CONTEXTUAL_KEYTIPS.iter()) {
            assert!(seen.insert(*code), "duplicate keytip `{code}` on tab `{tab}`");
            assert_eq!(tab_keytip(tab), Some(*code));
        }
    }

    #[test]
    fn default_blank_document_has_no_contextual_tabs() {
        let s = Session::new(wordcraft_doc::Document::new());
        assert!(active_contextual_tabs(&s).is_empty());
    }

    #[test]
    fn header_footer_tab_only_activates_for_headers_and_footers() {
        let mut doc = wordcraft_doc::Document::new();
        let fn_id = doc.add_part(wordcraft_doc::PartKind::Footnote, vec![wordcraft_doc::para_block(wordcraft_doc::Paragraph::new())]);
        let en_id = doc.add_part(wordcraft_doc::PartKind::Endnote, vec![wordcraft_doc::para_block(wordcraft_doc::Paragraph::new())]);
        let hd_id = doc.add_part(wordcraft_doc::PartKind::Header, vec![wordcraft_doc::para_block(wordcraft_doc::Paragraph::new())]);
        let ft_id = doc.add_part(wordcraft_doc::PartKind::Footer, vec![wordcraft_doc::para_block(wordcraft_doc::Paragraph::new())]);
        let mut s = Session::new(doc);
        for (id, expect) in [(fn_id, false), (en_id, false), (hd_id, true), (ft_id, true)] {
            s.sel = wordcraft_engine::Selection::caret(wordcraft_doc::Pos {
                story: wordcraft_doc::StoryRef::Part(id),
                path: wordcraft_doc::Path::top(0),
                off: 0,
            });
            assert_eq!(active_contextual_tabs(&s).contains(&"Header & Footer"), expect, "part id={id}");
        }
    }

    #[test]
    fn all_contextual_tab_names_match_engine_registry() {
        assert_eq!(CONTEXTUAL_KEYTIPS.len(), wordcraft_engine::ribbon::CONTEXTUAL_TABS.len());
        for tab in wordcraft_engine::ribbon::CONTEXTUAL_TABS {
            assert!(tab_keytip(tab).is_some(), "missing keytip for contextual tab `{tab}`");
        }
    }

    #[test]
    fn all_ribbon_command_ids_exist_in_engine_registry() {
        let s = Session::new(wordcraft_doc::Document::new());
        let files = [
            include_str!("core_tabs.rs"),
            include_str!("advanced_tabs.rs"),
            include_str!("contextual_tabs.rs"),
            include_str!("galleries.rs"),
        ];
        let mut missing = Vec::new();
        for src in files {
            for marker in ["cmd(actions, \"", "cmd_p(actions, \""] {
                let mut rest = src;
                while let Some(idx) = rest.find(marker) {
                    let after = &rest[idx + marker.len()..];
                    if let Some(end) = after.find('"') {
                        let id = &after[..end];
                        if s.registry.get(id).is_none() && !missing.contains(&id) {
                            missing.push(id);
                        }
                        rest = &after[end..];
                    } else {
                        break;
                    }
                }
            }
        }
        assert!(missing.is_empty(), "unknown command IDs in bharat-ribbon: {missing:?}");
    }

    #[test]
    fn ribbon_command_param_schemas_match_engine() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Schema check"));
        // Verify every fixed ribbon command executes cleanly with its exact engine param schema.
        s.run("format.font", &json!({"name": "Noto Sans"})).expect("format.font expects `name`");
        s.run("layout.size", &json!({"name": "A4"})).expect("layout.size expects `name: A4`");
        s.run("layout.size", &json!({"name": "Letter"})).expect("layout.size expects `name: Letter`");
        s.run("insert.shape", &json!({"kind": "rectangle"})).expect("insert.shape expects `kind: rectangle`");

        // Equation structures (all distinct valid gallery IDs).
        for id in ["frac.stacked", "rad.sqrt", "nary.sumLimits", "int.limits"] {
            let mut es = Session::new(wordcraft_doc::Document::new());
            es.run("equation.insertStructure", &json!({"id": id}))
                .unwrap_or_else(|e| panic!("equation.insertStructure failed for id={id}: {e}"));
        }

        // Table borders & look toggle inside a real table.
        s.run("insert.table", &json!({"rows": 2, "cols": 2})).expect("insert.table");
        s.run("table.borders", &json!({"kind": "all"})).expect("table.borders kind=all");
        s.run("table.borders", &json!({"kind": "outside"})).expect("table.borders kind=outside");
        s.run("table.borders", &json!({"kind": "inside"})).expect("table.borders kind=inside");
        s.run("table.borders", &json!({"kind": "none"})).expect("table.borders kind=none");
        for style_id in [
            "PlainTable1", "GridTable1Light", "GridTable4AccentBlue", "GridTable4AccentOrange",
            "GridTable4AccentGreen", "GridTable4AccentPurple", "ListTable3AccentBlue", "ListTable3AccentOrange",
        ] {
            s.run("table.style", &json!({"style": style_id})).unwrap_or_else(|e| panic!("table.style {style_id}: {e}"));
        }
        s.run("table.autofit", &json!({"mode": "window"})).expect("table.autofit");
        s.run("table.cellAlign", &json!({"value": "center"})).expect("table.cellAlign");
        s.run("table.distributeColumns", &json!({})).expect("table.distributeColumns");
        s.run("table.distributeRows", &json!({})).expect("table.distributeRows");
        s.run("table.repeatHeader", &json!({})).expect("table.repeatHeader");
        s.run("table.rtl", &json!({})).expect("table.rtl");
        for (k, v) in [("headerRow", false), ("bandedRows", false), ("totalRow", true), ("headerRow", true)] {
            s.run("table.look", &json!({k: v})).unwrap_or_else(|e| panic!("table.look {k}={v}: {e}"));
        }

        // Chart types.
        let mut cs = Session::new(wordcraft_doc::Document::new());
        cs.run("insert.chart", &json!({"type": "column"})).expect("insert.chart");
        for kind in ["column", "bar", "line", "pie"] {
            cs.run("chart.type", &json!({"type": kind}))
                .unwrap_or_else(|e| panic!("chart.type failed for type={kind}: {e}"));
        }

        // Static guard: ensure no stale mismatched param keys creep back into ribbon sources.
        let sources = [
            ("core_tabs.rs", include_str!("core_tabs.rs")),
            ("contextual_tabs.rs", include_str!("contextual_tabs.rs")),
            ("advanced_tabs.rs", include_str!("advanced_tabs.rs")),
            ("galleries.rs", include_str!("galleries.rs")),
        ];
        for (name, src) in sources {
            assert!(!src.contains(r#""format.font", json!({"family""#), "{name}: stale format.font `family` key");
            assert!(!src.contains(r#""layout.size", json!({"preset""#), "{name}: stale layout.size `preset` key");
            assert!(!src.contains(r#""table.borders", json!({"preset""#), "{name}: stale table.borders `preset` key");
            assert!(!src.contains(r#""chart.type", json!({"kind""#), "{name}: stale chart.type `kind` key");
            assert!(!src.contains(r#""equation.insertStructure", json!({"kind""#), "{name}: stale equation `kind` key");
            assert!(!src.contains(r#""insert.shape", json!({"kind": "rect""#), "{name}: stale shape `rect` kind");
        }
    }
}
