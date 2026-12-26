//! Backstage (`File`), Tell Me Command Search (`Alt+Q`), Customize Ribbon & QAT,
//! Customize Keyboard Shortcuts, Theme & Engine Studio, and **Indic Language / Rupee Tools**.

use bharat_backstage::{BackstageAction, BackstageContext, BackstagePage, show_backstage as render_backstage};
use bharat_design::{
    BharatTheme, Palette, accent_button, section_header, theme_swatch_card,
};
use bharat_indic::{
    GstBreakdown, SCHEDULED_LANGUAGES, detect_installed_font, financial_year_label,
    format_inr_paise, localize_digits, rupees_in_words, transliterate_hindi,
};
use egui::{Color32, Ui, Vec2};
use serde_json::json;
use wordcraft_doc::StoryRef;
use wordcraft_engine::io::oo;

use crate::state::{ActiveModal, BharatApp};

pub fn show_modals(app: &mut BharatApp, _ui: &mut Ui, ctx: &egui::Context, pal: &Palette) {
    match app.modal {
        ActiveModal::None | ActiveModal::Backstage => {}
        ActiveModal::SearchPalette => show_search_palette(app, ctx, pal),
        ActiveModal::CustomizeRibbon => show_customize_ribbon(app, ctx, pal),
        ActiveModal::CustomizeShortcuts => show_customize_shortcuts(app, ctx, pal),
        ActiveModal::ThemeStudio => show_theme_studio(app, ctx, pal),
        ActiveModal::IndicTools => show_indic_tools(app, ctx, pal),
        ActiveModal::MailMergeStudio => {
            let (keep, msg) = crate::mail_merge::show_mail_merge_modal(
                ctx,
                pal,
                &mut app.session,
                &app.suite.db,
                &mut app.mail_merge,
            );
            if let Some(m) = msg {
                app.status_msg = m;
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::WriterMacros => {
            let (keep, msg, changed) = crate::writer_vba::show_writer_vba_modal(
                ctx,
                pal,
                &mut app.session,
                &mut app.writer_vba,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::CoAuthoring => {
            let (keep, apply_doc) = crate::collab::show_collab_modal(
                ctx,
                pal,
                &mut app.collab,
                &app.session.doc,
                app.revision_hint,
            );
            if let Some(remote_doc) = apply_doc {
                app.session.doc = remote_doc;
                app.session.relayout();
                app.invalidate_proof_cache();
                app.status_msg = "Accepted remote co-authoring document".into();
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::AutoCorrect => {
            let (keep, msg, changed) = crate::writer_dialogs::show_autocorrect_modal(
                ctx,
                pal,
                &mut app.session,
                &mut app.writer_dialogs,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::ManageSources => {
            let (keep, msg, changed) = crate::writer_dialogs::show_manage_sources_modal(
                ctx,
                pal,
                &mut app.session,
                &mut app.writer_dialogs,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::CompareDocs => {
            let (keep, msg, changed) = crate::writer_dialogs::show_compare_modal(
                ctx,
                pal,
                &mut app.session,
                &mut app.writer_dialogs,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::PhoneticGuide => {
            let (keep, msg, changed) = crate::writer_dialogs::show_phonetic_modal(
                ctx,
                pal,
                &mut app.session,
                &mut app.writer_dialogs,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::EncryptDoc => {
            let (keep, msg) = crate::writer_dialogs::show_encrypt_modal(
                ctx,
                pal,
                &mut app.session,
                &mut app.writer_dialogs,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::InsertCaption => {
            let (keep, msg, changed) = crate::ref_dialogs::show_caption_modal(
                ctx,
                pal,
                &mut app.session,
                &mut app.ref_dialogs,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::CrossReference => {
            let (keep, msg, changed) = crate::ref_dialogs::show_cross_ref_modal(
                ctx,
                pal,
                &mut app.session,
                &mut app.ref_dialogs,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::MarkIndexEntry => {
            let (keep, msg, changed) = crate::ref_dialogs::show_mark_entry_modal(
                ctx,
                pal,
                &mut app.session,
                &mut app.ref_dialogs,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::MarkAuthority => {
            let (keep, msg, changed) = crate::ref_dialogs::show_mark_authority_modal(
                ctx,
                pal,
                &mut app.session,
                &mut app.ref_dialogs,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::NotesInspector => {
            let (keep, msg, changed) = crate::ref_dialogs::show_notes_modal(
                ctx,
                pal,
                &mut app.session,
                &mut app.ref_dialogs,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
        ActiveModal::RefSub(kind) => {
            let mut active = kind;
            let res = crate::ref_subdialogs::show_active_ref_submodal(
                ctx,
                pal,
                &mut app.session,
                &mut active,
                &mut app.ref_sub,
            );
            if let Some(m) = res.status {
                app.status_msg = m;
            }
            if res.changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if res.open_mark_entry {
                app.modal = ActiveModal::MarkIndexEntry;
            } else if res.open_mark_citation {
                app.modal = ActiveModal::MarkAuthority;
            } else if active == crate::ref_subdialogs::RefSubModal::None {
                app.modal = ActiveModal::None;
            } else {
                app.modal = ActiveModal::RefSub(active);
            }
        }
        ActiveModal::WriterSub(kind) => {
            let (keep, msg, changed) = crate::writer_subdialogs::show_writer_submodal(
                ctx,
                pal,
                &mut app.session,
                &mut app.writer_sub,
                kind,
            );
            if let Some(m) = msg {
                app.status_msg = m;
            }
            if changed {
                app.revision_hint = app.revision_hint.wrapping_add(1);
            }
            if !keep {
                app.modal = ActiveModal::None;
            }
        }
    }
}

pub fn show_backstage_screen(app: &mut BharatApp, ui: &mut Ui, ctx: &egui::Context, pal: &Palette) {
    let textures = if matches!(app.backstage.page, BackstagePage::Print | BackstagePage::Info) {
        app.ensure_page_textures(ctx)
    } else {
        Vec::new()
    };
    let body_text = app.session.doc.plain_text(StoryRef::Body);
    let words = body_text.split_whitespace().count();
    let chars = body_text.chars().count();
    let paragraphs = app.session.doc.body.len();
    let doc_title = app.document_title();
    let doc_path = app.session.path.as_ref().map(|p| p.to_string_lossy().to_string());

    let actions = {
        let ctx_data = BackstageContext {
            doc_epoch: app.doc_epoch,
            doc_title: &doc_title,
            doc_path: doc_path.as_deref(),
            theme: app.settings.theme,
            language_index: app.settings.language_index,
            x2t_path: app.settings.x2t_path.as_deref(),
            recent: &app.settings.recent,
            pinned: &app.settings.pinned_recent,
            page_textures: &textures,
            words,
            chars,
            paragraphs,
            status_message: Some(app.status_msg.as_str()),
        };
        render_backstage(ui, pal, &ctx_data, &app.session, &mut app.backstage)
    };

    for act in actions {
        match act {
            BackstageAction::Close => app.modal = ActiveModal::None,
            BackstageAction::NewTemplate { id, title } => {
                app.request_file_action(crate::state::PendingFileAction::NewTemplate {
                    id: id.to_string(),
                    title: title.to_string(),
                });
            }
            BackstageAction::OpenDialog => {
                app.request_file_action(crate::state::PendingFileAction::OpenDialog);
            }
            BackstageAction::OpenPath(p) => {
                app.request_file_action(crate::state::PendingFileAction::OpenPath(p));
            }
            BackstageAction::TogglePinRecent(p) => {
                if let Some(pos) = app.settings.pinned_recent.iter().position(|x| x == &p) {
                    app.settings.pinned_recent.remove(pos);
                } else {
                    app.settings.pinned_recent.push(p);
                }
                app.persist_settings();
            }
            BackstageAction::ClearRecent => {
                app.settings.recent.clear();
                app.settings.pinned_recent.clear();
                app.persist_settings();
            }
            BackstageAction::SaveCurrent { force_dialog } => app.save_current(force_dialog),
            BackstageAction::ExportPdf => app.export_pdf_dialog(),
            BackstageAction::SelectTheme(t) => {
                app.settings.theme = t;
                app.status_msg = format!("Theme: {}", t.label());
                app.persist_settings();
            }
            BackstageAction::SetEngineMode(code) => {
                if let Some(m) = oo::ProcessingEngine::from_code(&code) {
                    oo::set_mode(m);
                    app.status_msg = format!("Engine mode: {}", m.label());
                    app.persist_settings();
                }
            }
            BackstageAction::SetX2tPath(path) => {
                app.settings.x2t_path = path.clone();
                oo::configure(oo::OoSettings {
                    mode: oo::mode(),
                    x2t_path: path.as_deref().map(std::path::PathBuf::from),
                    font_dir: None,
                });
                app.status_msg = if oo::status().available {
                    "ONLYOFFICE x2t path configured".into()
                } else {
                    "Updated x2t path (binary not found yet)".into()
                };
                app.persist_settings();
            }
            BackstageAction::SetLanguageIndex(idx) => {
                app.settings.language_index = idx;
                let lang = app.active_language();
                let bcp = lang.bcp47.to_string();
                let name = lang.english.to_string();
                let _ = app.session.run("review.language", &json!({"lang": bcp}));
                app.status_msg = format!("Language: {name}");
                app.persist_settings();
            }
            BackstageAction::ApplyProperties { title, subject, creator, keywords, category } => {
                app.run_cmd(
                    "file.properties",
                    json!({
                        "title": title,
                        "subject": subject,
                        "author": creator,
                        "keywords": keywords,
                        "category": category,
                    }),
                );
            }
            BackstageAction::EnforceProtection { mode, password } => {
                let mut params = json!({"mode": mode});
                if let Some(pw) = password {
                    params["password"] = json!(pw);
                }
                app.run_cmd("review.restrict", params);
            }
            BackstageAction::StopProtection { password } => {
                let mut params = json!({"stop": true});
                if let Some(pw) = password {
                    params["password"] = json!(pw);
                }
                app.run_cmd("review.restrict", params);
            }
            BackstageAction::InspectDocument => match app.session.run("file.inspect", &json!({})) {
                Ok(report) => app.backstage.inspect_report = Some(report),
                Err(e) => app.status_msg = format!("Inspect failed: {e}"),
            },
            BackstageAction::RemoveInspected(items) => {
                let removed_props = items.iter().any(|k| k == "properties");
                match app.session.run("file.inspect", &json!({"remove": items})) {
                    Ok(report) => {
                        app.backstage.inspect_report = Some(report);
                        if removed_props {
                            app.backstage.props_synced_epoch = 0;
                        }
                        app.revision_hint = app.revision_hint.wrapping_add(1);
                    }
                    Err(e) => app.status_msg = format!("Remove failed: {e}"),
                }
            }
            BackstageAction::OpenIndicTools => app.modal = ActiveModal::IndicTools,
            BackstageAction::OpenShortcuts => app.modal = ActiveModal::CustomizeShortcuts,
            BackstageAction::OpenCustomizeRibbon => app.modal = ActiveModal::CustomizeRibbon,
        }
    }
}

fn show_search_palette(app: &mut BharatApp, ctx: &egui::Context, pal: &Palette) {
    let mut open = true;
    let sel_id = egui::Id::unique("bo-search-palette-idx");
    egui::Window::new("Tell me what you want to do")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 96.0))
        .fixed_size(Vec2::new(500.0, 340.0))
        .show(ctx, |ui| {
            let te = ui.add(
                egui::TextEdit::singleline(&mut app.search_query)
                    .hint_text("Type a command (bold, table, indic, theme, save…)…")
                    .desired_width(f32::INFINITY),
            );
            if app.search_focus {
                te.request_focus();
                app.search_focus = false;
                ctx.data_mut(|d| d.insert_temp(sel_id, 0usize));
            }
            if te.changed() {
                ctx.data_mut(|d| d.insert_temp(sel_id, 0usize));
            }
            let q = app.search_query.to_ascii_lowercase();
            let matches: Vec<(&'static str, String)> = app
                .session
                .registry
                .all()
                .iter()
                .filter(|spec| {
                    q.is_empty()
                        || spec.label.to_ascii_lowercase().contains(&q)
                        || spec.id.to_ascii_lowercase().contains(&q)
                })
                .take(40)
                .map(|spec| {
                    let sc = app.shortcut_for(spec.id);
                    let row = if sc.is_empty() {
                        spec.label.to_string()
                    } else {
                        format!("{}   [{sc}]", spec.label)
                    };
                    (spec.id, row)
                })
                .collect();

            let mut active_idx = ctx.data(|d| d.get_temp::<usize>(sel_id)).unwrap_or(0);
            if !matches.is_empty() {
                active_idx = active_idx.min(matches.len() - 1);
                let (down, up, enter) = ctx.input(|i| {
                    (
                        i.key_pressed(egui::Key::ArrowDown),
                        i.key_pressed(egui::Key::ArrowUp),
                        i.key_pressed(egui::Key::Enter),
                    )
                });
                if down {
                    active_idx = (active_idx + 1).min(matches.len() - 1);
                }
                if up {
                    active_idx = active_idx.saturating_sub(1);
                }
                ctx.data_mut(|d| d.insert_temp(sel_id, active_idx));
                if enter {
                    let id = matches[active_idx].0.to_string();
                    app.modal = ActiveModal::None;
                    app.search_query.clear();
                    app.run_cmd(&id, json!({}));
                    return;
                }
            }

            ui.add_space(8.0);
            let mut chosen = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                if matches.is_empty() {
                    ui.label(egui::RichText::new("No matching commands.").color(pal.ink_muted));
                }
                for (idx, (id, row)) in matches.iter().enumerate() {
                    let is_sel = idx == active_idx;
                    let resp = ui.add(
                        egui::Button::new(
                            egui::RichText::new(row)
                                .size(12.5)
                                .color(if is_sel { pal.accent_ink } else { pal.ink }),
                        )
                        .fill(if is_sel { pal.accent } else { Color32::TRANSPARENT })
                        .corner_radius(egui::CornerRadius::same(6))
                        .min_size(Vec2::new(ui.available_width(), 28.0)),
                    );
                    if resp.hovered() {
                        ctx.data_mut(|d| d.insert_temp(sel_id, idx));
                    }
                    if is_sel && (ctx.input(|i| i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::ArrowUp))) {
                        resp.scroll_to_me(Some(egui::Align::Center));
                    }
                    if resp.clicked() {
                        chosen = Some((*id).to_string());
                    }
                }
            });
            if let Some(id) = chosen {
                app.modal = ActiveModal::None;
                app.search_query.clear();
                app.run_cmd(&id, json!({}));
            }
        });
    if !open {
        app.modal = ActiveModal::None;
    }
}

fn show_customize_ribbon(app: &mut BharatApp, ctx: &egui::Context, pal: &Palette) {
    let mut open = true;
    egui::Window::new("Customize Ribbon & Quick Access Toolbar")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size(Vec2::new(560.0, 420.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label(egui::RichText::new("Show, hide, reorder, or add custom tabs & groups.").color(pal.ink_muted));
            ui.add_space(8.0);
            egui::ScrollArea::vertical().max_height(210.0).show(ui, |ui| {
                let tabs = app.ribbon.tabs().into_owned();
                for t in tabs {
                    ui.horizontal(|ui| {
                        let mut shown = !t.hidden;
                        if ui.checkbox(&mut shown, &t.name).changed() {
                            let _ = app.ribbon.set_hidden(&t.name, !shown);
                            app.persist_settings();
                        }
                        if t.custom && ui.small_button("Remove").clicked() {
                            let _ = app.ribbon.remove(&t.name, None, None);
                            app.persist_settings();
                        }
                    });
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("New tab:");
                ui.text_edit_singleline(&mut app.new_tab_name);
                if accent_button(ui, "Add Tab", pal) && !app.new_tab_name.trim().is_empty() {
                    let name = app.new_tab_name.trim().to_string();
                    let _ = app.ribbon.new_tab(Some(&name), None);
                    app.new_tab_name.clear();
                    app.persist_settings();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Group on active tab:");
                ui.text_edit_singleline(&mut app.new_group_name);
                if ui.button("Add Command").clicked() && !app.new_group_name.trim().is_empty() {
                    let g = app.new_group_name.trim().to_string();
                    let _ = app.ribbon.new_group(&app.active_tab, Some(&g));
                    let _ = app.ribbon.add(&app.session.registry, &app.active_tab, &g, &app.selected_cmd_for_ribbon, None);
                    app.persist_settings();
                }
            });
            if ui.button("Reset to Default Ribbon").clicked() {
                app.ribbon.reset_ribbon();
                app.persist_settings();
            }
        });
    if !open {
        app.modal = ActiveModal::None;
    }
}

fn show_customize_shortcuts(app: &mut BharatApp, ctx: &egui::Context, pal: &Palette) {
    let mut open = true;
    egui::Window::new("Customize Keyboard Shortcuts")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size(Vec2::new(620.0, 440.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Filter:");
                ui.text_edit_singleline(&mut app.shortcut_filter);
                if ui.button("Reset All").clicked() {
                    app.settings.shortcut_overrides.clear();
                    app.shortcut_draft.clear();
                    app.persist_settings();
                }
            });
            ui.add_space(6.0);
            let q = app.shortcut_filter.to_ascii_lowercase();
            let specs: Vec<(&'static str, &'static str, String)> = app
                .session
                .registry
                .all()
                .iter()
                .filter(|s| q.is_empty() || s.label.to_ascii_lowercase().contains(&q) || s.id.to_ascii_lowercase().contains(&q))
                .take(80)
                .map(|s| (s.id, s.label, app.shortcut_for(s.id)))
                .collect();

            let mut to_save: Option<(String, String)> = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (id, label, current) in specs {
                    let draft = app.shortcut_draft.entry(id.to_string()).or_insert(current);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(label).strong().color(pal.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Save").clicked() {
                                to_save = Some((id.to_string(), draft.trim().to_string()));
                            }
                            ui.add(egui::TextEdit::singleline(draft).desired_width(130.0));
                        });
                    });
                }
            });
            if let Some((id, val)) = to_save {
                if val.is_empty() {
                    app.settings.shortcut_overrides.remove(&id);
                } else {
                    app.settings.shortcut_overrides.insert(id.clone(), val);
                }
                app.persist_settings();
                app.status_msg = format!("Updated shortcut for {id}");
            }
        });
    if !open {
        app.modal = ActiveModal::None;
    }
}

fn show_theme_studio(app: &mut BharatApp, ctx: &egui::Context, pal: &Palette) {
    let mut open = true;
    egui::Window::new("Bharat Office — Tricolour Theme & Engine Studio")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(580.0, 520.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| render_theme_and_engine_panel(app, ui, pal));
        });
    if !open {
        app.modal = ActiveModal::None;
    }
}

fn show_indic_tools(app: &mut BharatApp, ctx: &egui::Context, pal: &Palette) {
    let mut open = true;
    egui::Window::new("Indic Languages, Rupee (₹), GST & Hindi Transliteration")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size(Vec2::new(640.0, 580.0))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let (_, cur_month, cur_year) = crate::current_ymd();
            section_header(
                ui,
                "Rupee (₹), Lakh-Crore & GST Calculator",
                &format!("For GST invoices, tenders, cheques & legal drafts · {}", financial_year_label(cur_month, cur_year)),
                pal,
            );
            ui.horizontal(|ui| {
                ui.label("Taxable (₹):");
                ui.text_edit_singleline(&mut app.inr_amount_input);
                if accent_button(ui, "Insert ₹", pal) {
                    app.insert_rupee_formatted(false);
                }
                if ui.button("Insert ₹ + Words").clicked() {
                    app.insert_rupee_formatted(true);
                }
            });
            ui.horizontal(|ui| {
                ui.label("GST Rate:");
                for rate in [5u8, 12, 18, 28] {
                    if ui.selectable_label(app.gst_rate_pct == rate, format!("{rate}%")).clicked() {
                        app.gst_rate_pct = rate;
                    }
                }
                ui.separator();
                ui.checkbox(&mut app.gst_inter_state, "Inter-state (IGST)");
                let rupees: i64 = app.inr_amount_input.trim().replace(',', "").parse().unwrap_or(0);
                let gst = GstBreakdown::compute(rupees.saturating_mul(100), app.gst_rate_pct, app.gst_inter_state);
                if ui.button("Insert GST Summary").clicked() {
                    app.run_cmd("text.insert", json!({"text": gst.format_summary()}));
                }
            });
            let preview_num: i64 = app.inr_amount_input.trim().replace(',', "").parse().unwrap_or(0);
            let gst_preview = GstBreakdown::compute(preview_num.saturating_mul(100), app.gst_rate_pct, app.gst_inter_state);
            ui.label(
                egui::RichText::new(format!(
                    "{}  —  {}",
                    format_inr_paise(preview_num.saturating_mul(100)),
                    rupees_in_words(preview_num.max(0) as u64)
                ))
                .size(11.8)
                .color(pal.accent),
            );
            ui.label(
                egui::RichText::new(format!(
                    "With {}% GST: {}  (Total: {})",
                    app.gst_rate_pct,
                    if app.gst_inter_state {
                        format!("IGST {}", format_inr_paise(gst_preview.igst_paise))
                    } else {
                        format!("CGST {} + SGST {}", format_inr_paise(gst_preview.cgst_paise), format_inr_paise(gst_preview.sgst_paise))
                    },
                    format_inr_paise(gst_preview.total_paise)
                ))
                .size(11.5)
                .color(pal.green),
            );

            ui.add_space(10.0);
            ui.separator();
            section_header(
                ui,
                "Phonetic Romanized Hindi → Devanagari",
                "Dictionary + syllable-level engine (try: kamal, prakash, samachar, karyalaya).",
                pal,
            );
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut app.translit_input);
                if accent_button(ui, "Insert Hindi", pal) {
                    app.insert_transliterated_hindi();
                }
            });
            let dev_preview = transliterate_hindi(&app.translit_input);
            ui.label(egui::RichText::new(format!("Preview: {dev_preview}")).size(13.0).color(pal.accent));

            let active_lang = app.active_language();
            let localized_num = localize_digits(&app.inr_amount_input, active_lang.bcp47);
            if localized_num != app.inr_amount_input {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("{} digits: {localized_num}", active_lang.script)).size(11.5).color(pal.ink_muted));
                    if ui.small_button("Insert Localized Digits").clicked() {
                        app.run_cmd("text.insert", json!({"text": localized_num}));
                    }
                });
            }

            ui.add_space(10.0);
            ui.separator();
            section_header(ui, "22 Scheduled Languages of India", "Live system Indic font detection & active language selector.", pal);
            egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                static DETECTED_FONTS: std::sync::OnceLock<Vec<Option<&'static str>>> = std::sync::OnceLock::new();
                let detected = DETECTED_FONTS.get_or_init(|| {
                    SCHEDULED_LANGUAGES
                        .iter()
                        .map(|lang| detect_installed_font(lang.preferred_fonts))
                        .collect()
                });
                for (idx, lang) in SCHEDULED_LANGUAGES.iter().enumerate() {
                    let installed = detected.get(idx).copied().flatten();
                    let font_badge = match installed {
                        Some(f) => format!("✓ {f}"),
                        None => format!("Install {}", lang.preferred_fonts.first().copied().unwrap_or("Noto Sans")),
                    };
                    let label = format!("{}  —  {} ({}, {})   [{font_badge}]", lang.english, lang.native, lang.script, lang.bcp47);
                    if ui.selectable_label(app.settings.language_index == idx, label).clicked() {
                        app.settings.language_index = idx;
                        let _ = app.session.run("review.language", &json!({"lang": lang.bcp47}));
                        app.status_msg = format!("Language: {}", lang.english);
                        app.persist_settings();
                    }
                }
            });
        });
    if !open {
        app.modal = ActiveModal::None;
    }
}

fn render_theme_and_engine_panel(app: &mut BharatApp, ui: &mut Ui, pal: &Palette) {
    section_header(ui, "Tricolour & Studio Themes", "Instant live switch across every chrome card and desk.", pal);
    for preset in BharatTheme::ALL {
        if theme_swatch_card(ui, preset, app.settings.theme == preset, pal) {
            app.settings.theme = preset;
            app.persist_settings();
        }
        ui.add_space(4.0);
    }

    ui.add_space(12.0);
    section_header(
        ui,
        "Office Theme Package (.thmx)",
        "Import or export ECMA-376 themes (colors, accent1–6, heading & body fonts).",
        pal,
    );
    ui.horizontal(|ui| {
        if ui.button("Import .thmx…").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Office Theme", &["thmx"])
                .pick_file()
        {
            match std::fs::read(&path)
                .map_err(|e| format!("Read error: {e}"))
                .and_then(|bytes| crate::office_theme::import_thmx_bytes(&bytes))
            {
                Ok(spec) => app.apply_office_theme(&spec),
                Err(e) => app.status_msg = format!("Couldn't import .thmx: {e}"),
            }
        }
        if ui.button("Export .thmx…").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name("BharatTheme.thmx")
                .add_filter("Office Theme", &["thmx"])
                .save_file()
        {
            let spec = app.current_office_theme();
            match crate::office_theme::export_thmx_bytes(&spec)
                .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| format!("Write error: {e}")))
            {
                Ok(()) => app.status_msg = format!("Exported theme: {}", path.file_name().unwrap_or_default().to_string_lossy()),
                Err(e) => app.status_msg = format!("Couldn't export .thmx: {e}"),
            }
        }
    });

    ui.add_space(12.0);
    section_header(ui, "Document Processing Engine", "Optional ONLYOFFICE x2t sidecar (never linked).", pal);
    let st = oo::status();
    ui.label(
        egui::RichText::new(if st.available {
            format!("ONLYOFFICE x2t ready · {}", st.mode.label())
        } else {
            format!("Running Native Rust (x2t not installed) · {}", st.mode.label())
        })
        .size(12.0)
        .color(pal.ink_muted),
    );
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for m in oo::ProcessingEngine::ALL {
            if ui.selectable_label(oo::mode() == m, m.label()).clicked() {
                oo::set_mode(m);
                app.persist_settings();
            }
        }
    });
}
