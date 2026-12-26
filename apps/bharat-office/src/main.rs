//! **Bharat Office** — sovereign Indian MS Office–style word processor.
//!
//! Powered by:
//! - `bharat-design` (Tricolour stripe, Ashoka Navy header, Chakra emblem, floating cards)
//! - `bharat-icons` (zero-asset crisp vector icons)
//! - `bharat-indic` (22 Scheduled Languages, ₹ Lakh/Crore, Hindi transliteration)
//! - `bharat-templates` (Govt OM, RTI, GST Invoice, Affidavit, CBSE Paper, Resumes)
//! - `wordcraft-engine` / `layout` / `render` + optional ONLYOFFICE `x2t` sidecar.

mod ai_paste;
mod calc_analytics;
mod calc_dialogs;
mod calc_excel2007_ui;
mod calc_keytips;
mod calc_print;
mod calc_ribbon;
mod calc_ui;
mod calc_vba;
mod collab;
mod mail_merge;
mod office_theme;
mod officecli_bridge;
mod protected_view;
mod slides_keytips;
mod slides_ribbon;
mod slides_ui;
mod smartart_ui;
mod gemini;
mod modals;
mod recovery;
mod ref_dialogs;
mod ref_subdialogs;
mod slides_dialogs;
mod state;
mod suite;
mod writer_dialogs;
mod writer_subdialogs;
mod writer_vba;
mod writer_w1_modals;

use std::path::PathBuf;

use bharat_canvas::{CanvasEvent, CanvasFrame, show_canvas, show_ruler};
use bharat_design::{
    BadgeTone, paint_card, paint_chakra_emblem, paint_tricolour_stripe, paint_vertical_gradient,
    status_pill,
};
use bharat_dialogs::{DialogKind, DocStats, show_active_dialog_cmds};
use bharat_icons::{IconKind, icon_button};
use bharat_panes::{PaneAction, RightPaneTab, show_left_pane, show_right_pane};
use bharat_ribbon::{RibbonAction, RibbonViewState, show_ribbon};
use bharat_shell::{qat_command_for_alt_digit, show_status_bar_menu};
use egui::{Color32, CornerRadius, Key, Modifiers, Pos2, Rect, Sense, Stroke, Vec2};
use serde_json::json;
use wordcraft_doc::StoryRef;
use wordcraft_engine::io::oo;

use state::{ActiveModal, BharatApp};

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../../packaging/linux/bharat-office-icon.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

/// Return the current IST `(day, month, year)` without external dependencies.
pub(crate) fn current_ymd() -> (u8, u8, u16) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 19_800; // UTC+05:30 (IST)
    // Howard Hinnant's civil_from_days algorithm (days since 1970-01-01).
    let z = secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }).clamp(1970, u16::MAX as i64) as u16;
    (d as u8, m as u8, year)
}

fn install_office_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let prop = fonts.families.entry(egui::FontFamily::Proportional).or_default();

    // 1. Primary bundled UI font: Inter (crisp geometric sans across all platforms).
    fonts.font_data.insert(
        "inter-regular".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../assets/fonts/Inter-Regular.ttf"
        ))),
    );
    let mut primary_order: Vec<String> = vec!["inter-regular".to_owned()];

    // 2. Keep Liberation Sans / system sans right behind Inter as Latin/₹ fallback.
    for path in [
        "/usr/share/fonts/liberation-sans-fonts/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "bo-regular".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            primary_order.push("bo-regular".to_owned());
            break;
        }
    }

    // Prepend Inter + LiberationSans before egui's built-in fallbacks.
    for name in primary_order.into_iter().rev() {
        prop.insert(0, name);
    }

    // 3. Probe and append system Indic Noto Sans / Lohit fonts so Devanagari, Bengali,
    //    Tamil, Telugu, Gujarati, Kannada, Malayalam, Gurmukhi, and Odia never render as tofu.
    let indic_scripts: &[(&str, &[&str])] = &[
        (
            "indic-devanagari",
            &[
                "/usr/share/fonts/google-noto-vf/NotoSansDevanagari[wght].ttf",
                "/usr/share/fonts/google-noto/NotoSansDevanagari-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf",
                "/usr/share/fonts/noto/NotoSansDevanagari-Regular.ttf",
                "/usr/share/fonts/lohit-devanagari/Lohit-Devanagari.ttf",
            ],
        ),
        (
            "indic-bengali",
            &[
                "/usr/share/fonts/google-noto-vf/NotoSansBengali[wght].ttf",
                "/usr/share/fonts/google-noto/NotoSansBengali-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansBengali-Regular.ttf",
                "/usr/share/fonts/lohit-bengali/Lohit-Bengali.ttf",
            ],
        ),
        (
            "indic-tamil",
            &[
                "/usr/share/fonts/google-noto-vf/NotoSansTamil[wght].ttf",
                "/usr/share/fonts/google-noto/NotoSansTamil-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansTamil-Regular.ttf",
                "/usr/share/fonts/lohit-tamil/Lohit-Tamil.ttf",
            ],
        ),
        (
            "indic-telugu",
            &[
                "/usr/share/fonts/google-noto-vf/NotoSansTelugu[wght].ttf",
                "/usr/share/fonts/google-noto/NotoSansTelugu-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansTelugu-Regular.ttf",
                "/usr/share/fonts/lohit-telugu/Lohit-Telugu.ttf",
            ],
        ),
        (
            "indic-gujarati",
            &[
                "/usr/share/fonts/google-noto-vf/NotoSansGujarati[wght].ttf",
                "/usr/share/fonts/google-noto/NotoSansGujarati-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansGujarati-Regular.ttf",
                "/usr/share/fonts/lohit-gujarati/Lohit-Gujarati.ttf",
            ],
        ),
        (
            "indic-kannada",
            &[
                "/usr/share/fonts/google-noto-vf/NotoSansKannada[wght].ttf",
                "/usr/share/fonts/google-noto/NotoSansKannada-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansKannada-Regular.ttf",
                "/usr/share/fonts/lohit-kannada/Lohit-Kannada.ttf",
            ],
        ),
        (
            "indic-malayalam",
            &[
                "/usr/share/fonts/google-noto-vf/NotoSansMalayalam[wght].ttf",
                "/usr/share/fonts/google-noto/NotoSansMalayalam-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansMalayalam-Regular.ttf",
                "/usr/share/fonts/lohit-malayalam/Lohit-Malayalam.ttf",
            ],
        ),
        (
            "indic-gurmukhi",
            &[
                "/usr/share/fonts/google-noto-vf/NotoSansGurmukhi[wght].ttf",
                "/usr/share/fonts/google-noto/NotoSansGurmukhi-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansGurmukhi-Regular.ttf",
                "/usr/share/fonts/lohit-gurmukhi/Lohit-Gurmukhi.ttf",
            ],
        ),
        (
            "indic-odia",
            &[
                "/usr/share/fonts/google-noto-vf/NotoSansOriya[wght].ttf",
                "/usr/share/fonts/google-noto/NotoSansOriya-Regular.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansOriya-Regular.ttf",
                "/usr/share/fonts/lohit-odia/Lohit-Odia.ttf",
            ],
        ),
    ];
    for (name, paths) in indic_scripts {
        for path in *paths {
            if let Ok(bytes) = std::fs::read(path) {
                fonts
                    .font_data
                    .insert((*name).to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .push((*name).to_owned());
                break;
            }
        }
    }

    let register_face = |fonts: &mut egui::FontDefinitions, name: &str, data: egui::FontData| {
        fonts.font_data.insert(name.to_owned(), std::sync::Arc::new(data));
        let prop_fallback: Vec<String> = fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        let fam = fonts.families.entry(egui::FontFamily::Name(name.into())).or_default();
        fam.insert(0, name.to_owned());
        for f in prop_fallback {
            if f != name {
                fam.push(f);
            }
        }
    };
    register_face(
        &mut fonts,
        "bo-bold",
        egui::FontData::from_static(include_bytes!("../../../assets/fonts/Inter-Bold.ttf")),
    );
    register_face(
        &mut fonts,
        "bo-italic",
        egui::FontData::from_static(include_bytes!("../../../assets/fonts/Inter-Italic.ttf")),
    );
    register_face(
        &mut fonts,
        "bo-bold-italic",
        egui::FontData::from_static(include_bytes!("../../../assets/fonts/Inter-BoldItalic.ttf")),
    );
    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    if let Some(code) = officecli_bridge::maybe_run_cli() {
        std::process::exit(code);
    }
    let initial_file = std::env::args().nth(1).map(PathBuf::from);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Bharat Office")
        .with_app_id("org.bharatoffice.editor")
        .with_decorations(false)
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([860.0, 560.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Bharat Office",
        options,
        Box::new(move |cc| {
            install_office_fonts(&cc.egui_ctx);
            Ok(Box::new(BharatApp::new(initial_file)))
        }),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum PendingDiscardAction {
    CloseApp,
    WriterNew,
    WriterOpen,
    WriterClose,
    WriterFile(state::PendingFileAction),
}

#[derive(Clone, Debug, Default)]
struct MainPhase2State {
    cached_stats: (u64, u64, usize, DocStats), // (doc_epoch, revision_hint, page_count, stats)
    last_collab_rev: u64,
    last_pushed_hint: u64,
    collab_was_connected: bool,
    pending_discard: Option<PendingDiscardAction>,
    allow_close: bool,
    last_seen_status: String,
    status_toast_until: f64,
    scroll_to_page: Option<usize>,
}

fn phase2_id() -> egui::Id {
    egui::Id::unique("bo-main-phase2-state")
}

fn load_p2(ctx: &egui::Context) -> MainPhase2State {
    ctx.data(|d| d.get_temp::<MainPhase2State>(phase2_id()))
        .unwrap_or_default()
}

fn save_p2(ctx: &egui::Context, st: &MainPhase2State) {
    ctx.data_mut(|d| d.insert_temp(phase2_id(), st.clone()));
}

impl eframe::App for BharatApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let pal = self.settings.theme.palette();
        pal.apply_to_ctx(&ctx);

        // Background autosave persistence for Notes, Mail, and Base JSON stores.
        self.suite.tick_persist();

        // Intercept OS window close requests when Writer, Calc, or Slides has unsaved edits.
        let mut p2 = load_p2(&ctx);
        let any_dirty = self.session.dirty || self.suite.calc.dirty || self.suite.slides.dirty || self.suite.has_unsaved();
        if ctx.input(|i| i.viewport().close_requested()) && !p2.allow_close {
            if any_dirty {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                p2.pending_discard = Some(PendingDiscardAction::CloseApp);
                save_p2(&ctx, &p2);
            } else {
                self.suite.flush_persist();
                p2.allow_close = true;
                save_p2(&ctx, &p2);
            }
        }

        if let Some(msg) = self.gemini.poll() {
            self.status_msg = msg;
        }
        if let Some(res) = self.slides_agent.poll() {
            match res {
                Ok(out) => {
                    self.suite.slides.push_undo();
                    self.suite.slides.deck = out.updated_deck;
                    self.suite.slides.selected_els.clear();
                    self.suite.slides.editing_el = None;
                    self.suite.slides.dirty = true;
                    self.slides_agent.logs.push(format!("[{}] {}", out.engine, out.summary));
                    self.slides_agent.logs.extend(out.applied_logs);
                    self.status_msg = format!("Slides AI ({}): {}", out.engine, out.summary);
                }
                Err(err) => {
                    self.slides_agent.logs.push(format!("✗ {err}"));
                    self.status_msg = format!("OfficeCLI AI error: {err}");
                }
            }
        }
        let doc_title = self.document_title();
        if self.recovery.tick_doc(
            self.revision_hint,
            &self.session.doc,
            &doc_title,
            self.session.path.as_deref(),
        ) {
            self.status_msg = "Auto-saved recovery snapshot".into();
        }
        // Background autosave snapshots for Bharat Calc and Bharat Slides too.
        if !self.suite.calc.dirty && self.recovery.last_calc_rev != 0 {
            self.recovery.clear_calc(self.suite.calc.last_file.as_deref());
            self.recovery.last_calc_rev = 0;
        }
        let calc_title = self.suite.calc.last_file
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| self.suite.calc.workbook.title.clone());
        if self.recovery.tick_calc(
            self.suite.calc.dirty,
            self.suite.calc.edit_rev,
            &self.suite.calc.workbook,
            &calc_title,
            self.suite.calc.last_file.as_deref(),
        ) {
            self.status_msg = "Auto-saved Calc recovery snapshot".into();
        }
        if !self.suite.slides.dirty && self.recovery.last_slides_rev != 0 {
            self.recovery.clear_slides(self.suite.slides.last_file.as_deref());
            self.recovery.last_slides_rev = 0;
        }
        let slides_title = self.suite.slides.last_file
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| self.suite.slides.deck.title.clone());
        if self.recovery.tick_slides(
            self.suite.slides.dirty,
            self.suite.slides.edit_rev(),
            &self.suite.slides.deck,
            &slides_title,
            self.suite.slides.last_file.as_deref(),
        ) {
            self.status_msg = "Auto-saved Slides recovery snapshot".into();
        }
        // Drain UI requests pushed by wordcraft_engine commands (open dialogs, pickers, etc.).
        if !self.session.ui_requests.is_empty() {
            let reqs = std::mem::take(&mut self.session.ui_requests);
            for req in reqs {
                if req.get("focus").and_then(|v| v.as_str()) == Some("navSearch") {
                    self.panes.left_open = true;
                }
                if req.get("close").and_then(|v| v.as_bool()) == Some(true) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if req.get("toggle").and_then(|v| v.as_str()) == Some("split") {
                    self.writer_w1.split_view_active = !self.writer_w1.split_view_active;
                    self.status_msg = if self.writer_w1.split_view_active {
                        "Split View opened".into()
                    } else {
                        "Split View removed".into()
                    };
                }
                if req.get("windows").and_then(|v| v.as_str()) == Some("switchWindow") {
                    self.writer_w1.switch_windows_open = true;
                }
                if let Some(open) = req.get("open").and_then(|v| v.as_str()) {
                    match open {
                        "phonetic" => self.modal = ActiveModal::PhoneticGuide,
                        "customizeRibbon" => self.modal = ActiveModal::CustomizeRibbon,
                        "customizeKeyboard" => self.modal = ActiveModal::CustomizeShortcuts,
                        "saveAs" => self.save_current(true),
                        "openFile" => { let _ = self.request_file_action(state::PendingFileAction::OpenDialog); }
                        "exportPdf" => self.export_pdf_dialog(),
                        "insertPicture" => {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
                                .pick_file()
                            {
                                self.run_cmd("insert.picture", json!({"path": path.to_string_lossy()}));
                            }
                        }
                        "insertChart" => {
                            self.run_cmd("insert.chart", json!({"type": "column"}));
                        }
                        "find" | "replace" | "goto" => self.dialogs.kind = DialogKind::FindReplace,
                        "font" => self.dialogs.kind = DialogKind::Font,
                        "paragraph" => self.dialogs.kind = DialogKind::Paragraph,
                        "pageSetup" => self.dialogs.kind = DialogKind::PageSetup,
                        "manageStyles" => {
                            self.gemini.open = false;
                            self.panes.right_open = true;
                            self.panes.right_tab = RightPaneTab::Styles;
                        }
                        "print" => {
                            self.backstage.page = bharat_backstage::BackstagePage::Print;
                            self.modal = ActiveModal::Backstage;
                        }
                        "options" if req.get("pane").and_then(|v| v.as_str()) == Some("proofing") => {
                            self.modal = ActiveModal::AutoCorrect;
                        }
                        "options" => {
                            self.backstage.page = bharat_backstage::BackstagePage::Options;
                            self.modal = ActiveModal::Backstage;
                        }
                        "link" => {
                            self.writer_w1.open_hyperlink(&mut self.session);
                        }
                        "switchWindow" => {
                            self.writer_w1.switch_windows_open = true;
                        }
                        "split" => {
                            self.writer_w1.split_view_active = !self.writer_w1.split_view_active;
                            self.status_msg = if self.writer_w1.split_view_active {
                                "Split View opened".into()
                            } else {
                                "Split View removed".into()
                            };
                        }
                        "zoom" => {
                            self.writer_w1.open_zoom(self.settings.zoom);
                        }
                        "newWindow" => {
                            let dup = self.session.doc.clone();
                            self.session.add_document(dup);
                            self.doc_epoch = self.doc_epoch.wrapping_add(1);
                            self.revision_hint = self.revision_hint.wrapping_add(1);
                            self.page_cache.clear();
                            self.status_msg = "Opened document copy — switch via Open Docs bar".into();
                        }
                        _ => {}
                    }
                }
            }
        }
        if self.collab.is_connected() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        self.handle_shortcuts(&ctx);
        self.handle_resize_edges(&ctx);

        // Drain any dirty-guarded file action requested from Backstage, ribbon, menu, or command palette.
        if let Some(file_act) = self.pending_file_action.take() {
            let mut st = load_p2(&ctx);
            st.pending_discard = Some(PendingDiscardAction::WriterFile(file_act));
            save_p2(&ctx, &st);
        }

        // Show unified Save / Don't Save / Cancel modal whenever triggered.
        self.show_discard_modal(&ctx, &pal);

        // True OS-level Full-Screen Slide Show for Bharat Slides (hides title bar, rail, and ribbon!).
        if self.suite.active == suite::SuiteApp::Slides && self.suite.slides.sync_fullscreen(&ctx) {
            slides_ui::show_fullscreen_slideshow(ui, &ctx, &mut self.suite.slides);
            return;
        }

        // 1. Optional signature 3 px Indian Tricolour band at the very top edge.
        if pal.show_tricolour {
            egui::Panel::top("bo-tricolour").exact_size(3.0).frame(egui::Frame::NONE).show(ui, |ui| {
                let rect = ui.available_rect_before_wrap();
                paint_tricolour_stripe(ui.painter(), rect);
            });
        }

        // 2. Authentic app-colored header bar across all 6 SuiteApps (always crisp white ink on colored bars).
        let active_app = self.suite.active;
        let is_writer = active_app == suite::SuiteApp::Writer;
        let is_calc = active_app == suite::SuiteApp::Calc;
        let is_slides = active_app == suite::SuiteApp::Slides;
        let (hdr_top, hdr_bot, hdr_ink, hdr_muted, badge_bg, badge_glyph, app_label, title_str) = match active_app {
            suite::SuiteApp::Calc => (
                Color32::from_rgb(0x10, 0x7C, 0x41),
                Color32::from_rgb(0x0C, 0x62, 0x33),
                Color32::WHITE,
                Color32::from_rgb(0xD1, 0xFA, 0xE5),
                Color32::from_rgb(0x0B, 0x57, 0x2E),
                "X",
                "Bharat Calc",
                self.suite.calc.workbook.title.clone(),
            ),
            suite::SuiteApp::Slides => (
                Color32::from_rgb(0xC4, 0x3E, 0x1C),
                Color32::from_rgb(0x9E, 0x30, 0x15),
                Color32::WHITE,
                Color32::from_rgb(0xFF, 0xED, 0xD5),
                Color32::from_rgb(0x9A, 0x2E, 0x12),
                "P",
                "Bharat Slides",
                self.suite.slides.deck.title.clone(),
            ),
            suite::SuiteApp::Notes => (
                Color32::from_rgb(0x7C, 0x3A, 0xED),
                Color32::from_rgb(0x5B, 0x21, 0xB6),
                Color32::WHITE,
                Color32::from_rgb(0xED, 0xE9, 0xFE),
                Color32::from_rgb(0x5B, 0x21, 0xB6),
                "N",
                "Bharat Notes",
                "Notes".to_string(),
            ),
            suite::SuiteApp::Mail => (
                Color32::from_rgb(0x0D, 0x94, 0x88),
                Color32::from_rgb(0x0F, 0x76, 0x6E),
                Color32::WHITE,
                Color32::from_rgb(0xCC, 0xFB, 0xF1),
                Color32::from_rgb(0x11, 0x5E, 0x59),
                "M",
                "Bharat Mail",
                "Mail".to_string(),
            ),
            suite::SuiteApp::Base => (
                Color32::from_rgb(0xDC, 0x26, 0x26),
                Color32::from_rgb(0xB9, 0x1C, 0x1C),
                Color32::WHITE,
                Color32::from_rgb(0xFE, 0xE2, 0xE2),
                Color32::from_rgb(0x99, 0x1B, 0x1B),
                "B",
                "Bharat Base",
                "Base".to_string(),
            ),
            suite::SuiteApp::Writer => (
                pal.header_top,
                pal.header_bottom,
                pal.header_ink,
                pal.header_muted,
                Color32::TRANSPARENT,
                "W",
                "Bharat Office",
                self.document_title(),
            ),
        };
        egui::Panel::top("bo-header").exact_size(44.0).frame(egui::Frame::NONE).show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            paint_vertical_gradient(ui.painter(), rect, hdr_top, hdr_bot);
            let drag_rect = Rect::from_min_max(rect.min, Pos2::new((rect.max.x - 130.0).max(rect.min.x + 120.0), rect.max.y));
            let drag_resp = ui.interact(drag_rect, ui.scope_id().with("bo-title-drag"), Sense::click_and_drag());
            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if let Some(m) = ctx.input(|i| i.viewport().maximized) {
                self.window_maximized = m;
            }
            if drag_resp.double_clicked() {
                self.window_maximized = !self.window_maximized;
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(self.window_maximized));
            }
            let inner = Rect::from_min_max(rect.min + Vec2::new(14.0, 0.0), rect.max - Vec2::new(4.0, 0.0));
            let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            bar.horizontal_centered(|ui| {
                let (emblem_r, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                if is_writer {
                    paint_chakra_emblem(ui.painter(), emblem_r.center(), 26.0, &pal);
                } else {
                    ui.painter().rect_filled(emblem_r, CornerRadius::same(4), badge_bg);
                    ui.painter().text(emblem_r.center(), egui::Align2::CENTER_CENTER, badge_glyph, egui::FontId::proportional(14.0), Color32::WHITE);
                }
                ui.label(egui::RichText::new(app_label).size(13.5).strong().color(hdr_ink));
                ui.add_space(10.0);

                // Customizable Quick Access Toolbar scoped to the active SuiteApp.
                for cmd_id in self.ribbon.qat().into_iter().map(str::to_string).collect::<Vec<_>>() {
                    let kind = match cmd_id.as_str() {
                        "file.save" => IconKind::Save,
                        "edit.undo" => IconKind::Undo,
                        "edit.redo" => IconKind::Redo,
                        _ => IconKind::Bolt,
                    };
                    let supported = match cmd_id.as_str() {
                        "file.save" => true,
                        "edit.undo" | "edit.redo" => is_writer || is_calc || is_slides,
                        _ => is_writer,
                    };
                    let base_tip = self.session.registry.get(&cmd_id).map(|s| s.label).unwrap_or(&cmd_id);
                    let tip = if supported {
                        base_tip.to_string()
                    } else {
                        format!("{base_tip} (Writer only)")
                    };
                    let icon_col = if supported { hdr_ink } else { Color32::from_rgba_unmultiplied(hdr_ink.r(), hdr_ink.g(), hdr_ink.b(), 105) };
                    let clicked = ui
                        .add_enabled_ui(supported, |ui| icon_button(ui, kind, 24.0, icon_col, Color32::from_white_alpha(28), &tip))
                        .inner;
                    if clicked {
                        if is_calc {
                            match cmd_id.as_str() {
                                "file.save" => { self.status_msg = self.suite.calc.save_quick_xlsx().unwrap_or_else(|| "Saved".into()); }
                                "edit.undo" => { if let Some(m) = self.suite.calc.undo_public() { self.status_msg = m; } }
                                "edit.redo" => { if let Some(m) = self.suite.calc.redo_public() { self.status_msg = m; } }
                                _ => {}
                            }
                        } else if is_slides {
                            match cmd_id.as_str() {
                                "file.save" => { self.status_msg = self.suite.slides.save_quick_pptx().unwrap_or_else(|| "Saved".into()); }
                                "edit.undo" => { if let Some(m) = self.suite.slides.undo_public() { self.status_msg = m; } }
                                "edit.redo" => { if let Some(m) = self.suite.slides.redo_public() { self.status_msg = m; } }
                                _ => {}
                            }
                        } else if is_writer {
                            self.run_cmd(&cmd_id, json!({}));
                        } else if cmd_id == "file.save" {
                            self.suite.flush_persist();
                            self.status_msg = format!("Saved {title_str}");
                        }
                    }
                }

                ui.add_space(10.0);
                let win_w = ctx.content_rect().width();
                let compact_hdr = win_w < 1120.0;
                let max_title_chars = if win_w < 960.0 { 16 } else if compact_hdr { 26 } else { 48 };
                let display_title = if title_str.chars().count() > max_title_chars {
                    format!("{}…", title_str.chars().take(max_title_chars.saturating_sub(1)).collect::<String>())
                } else {
                    title_str
                };
                ui.label(egui::RichText::new(display_title).size(12.2).color(hdr_muted));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    // ONLYOFFICE-style window control buttons (Close, Maximize/Restore, Minimize).
                    let close_r = ui.allocate_exact_size(Vec2::new(36.0, 34.0), Sense::click());
                    if close_r.1.hovered() {
                        ui.painter().rect_filled(close_r.0, CornerRadius::same(6), Color32::from_rgb(0xE8, 0x11, 0x23));
                    }
                    let cc = close_r.0.center();
                    let cst = Stroke::new(1.5, if close_r.1.hovered() { Color32::WHITE } else { hdr_ink });
                    ui.painter().line_segment([cc + Vec2::new(-5.0, -5.0), cc + Vec2::new(5.0, 5.0)], cst);
                    ui.painter().line_segment([cc + Vec2::new(5.0, -5.0), cc + Vec2::new(-5.0, 5.0)], cst);
                    if close_r.1.on_hover_text("Close").clicked() {
                        if self.session.dirty || self.suite.calc.dirty || self.suite.slides.dirty || self.suite.has_unsaved() {
                            let mut st = load_p2(&ctx);
                            st.pending_discard = Some(PendingDiscardAction::CloseApp);
                            save_p2(&ctx, &st);
                        } else {
                            self.suite.flush_persist();
                            let mut st = load_p2(&ctx);
                            st.allow_close = true;
                            save_p2(&ctx, &st);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }

                    let is_max = self.window_maximized;
                    let max_r = ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::click());
                    if max_r.1.hovered() {
                        ui.painter().rect_filled(max_r.0, CornerRadius::same(6), Color32::from_white_alpha(32));
                    }
                    let mc = max_r.0.center();
                    let mst = Stroke::new(1.3, hdr_ink);
                    if is_max {
                        ui.painter().rect_stroke(Rect::from_center_size(mc + Vec2::new(1.5, -1.5), Vec2::splat(8.0)), CornerRadius::same(1), mst, egui::StrokeKind::Inside);
                        ui.painter().rect_stroke(Rect::from_center_size(mc + Vec2::new(-1.5, 1.5), Vec2::splat(8.0)), CornerRadius::same(1), mst, egui::StrokeKind::Inside);
                    } else {
                        ui.painter().rect_stroke(Rect::from_center_size(mc, Vec2::splat(10.0)), CornerRadius::same(1), mst, egui::StrokeKind::Inside);
                    }
                    if max_r.1.on_hover_text(if is_max { "Restore" } else { "Maximize" }).clicked() {
                        self.window_maximized = !self.window_maximized;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(self.window_maximized));
                    }

                    let min_r = ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::click());
                    if min_r.1.hovered() {
                        ui.painter().rect_filled(min_r.0, CornerRadius::same(6), Color32::from_white_alpha(32));
                    }
                    let nc = min_r.0.center();
                    ui.painter().line_segment([nc + Vec2::new(-5.0, 2.0), nc + Vec2::new(5.0, 2.0)], Stroke::new(1.5, hdr_ink));
                    if min_r.1.on_hover_text("Minimize").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }

                    ui.add_space(6.0);
                    if icon_button(ui, IconKind::Palette, 28.0, hdr_ink, Color32::from_white_alpha(28), "Themes & ONLYOFFICE Engine") {
                        self.modal = ActiveModal::ThemeStudio;
                    }
                    let indic_tip = if is_writer {
                        "Indic Languages & Rupee (₹)"
                    } else {
                        "Indic Languages & Rupee (₹) — inserts into Writer"
                    };
                    if icon_button(ui, IconKind::Globe, 28.0, hdr_ink, Color32::from_white_alpha(28), indic_tip) {
                        self.modal = ActiveModal::IndicTools;
                    }
                    let gem_enabled = is_writer || is_slides;
                    let gem_active = (self.gemini.open && is_writer) || (self.slides_agent.open && is_slides);
                    let gem_fill = if gem_active {
                        pal.accent
                    } else {
                        Color32::from_white_alpha(28)
                    };
                    let gem_tip = if is_writer {
                        "Toggle Google Gemini AI Assistant (Ctrl+Shift+G)"
                    } else if is_slides {
                        "Toggle OfficeCLI + Gemini AI Slides Agent (Ctrl+Shift+G)"
                    } else {
                        "Google Gemini AI Assistant (Writer / Slides)"
                    };
                    let (gem_r, gem_resp) = ui.allocate_exact_size(Vec2::new(78.0, 26.0), if gem_enabled { Sense::click() } else { Sense::hover() });
                    let gem_bg = if gem_enabled && gem_resp.hovered() && !gem_active {
                        Color32::from_white_alpha(44)
                    } else {
                        gem_fill
                    };
                    ui.painter().rect_filled(gem_r, CornerRadius::same(14), gem_bg);
                    ui.painter().rect_stroke(
                        gem_r,
                        CornerRadius::same(14),
                        Stroke::new(1.0, Color32::from_white_alpha(if gem_enabled { 64 } else { 32 })),
                        egui::StrokeKind::Inside,
                    );
                    let gem_ink = if !gem_enabled {
                        Color32::from_rgba_unmultiplied(hdr_ink.r(), hdr_ink.g(), hdr_ink.b(), 125)
                    } else if gem_active {
                        pal.accent_ink
                    } else {
                        hdr_ink
                    };
                    let gem_ir = Rect::from_center_size(Pos2::new(gem_r.min.x + 17.0, gem_r.center().y), Vec2::splat(13.0));
                    bharat_icons::draw_icon(ui.painter(), gem_ir, IconKind::Sparkle, gem_ink);
                    ui.painter().text(
                        Pos2::new(gem_r.min.x + 28.0, gem_r.center().y),
                        egui::Align2::LEFT_CENTER,
                        "Gemini",
                        egui::FontId::proportional(11.5),
                        gem_ink,
                    );
                    if gem_resp.on_hover_text(gem_tip).clicked() {
                        if is_writer {
                            self.gemini.open = !self.gemini.open;
                            if self.gemini.open {
                                self.panes.right_open = false;
                            }
                        } else if is_slides {
                            self.slides_agent.open = !self.slides_agent.open;
                        }
                    }
                    let collab_live = self.collab.is_connected();
                    let collab_label = if collab_live {
                        format!("● {} Live", self.collab.peers.len().max(1))
                    } else {
                        "Share".to_string()
                    };
                    let collab_fill = if collab_live {
                        Color32::from_rgb(0x16, 0xA3, 0x4A)
                    } else {
                        Color32::from_white_alpha(28)
                    };
                    let share_tip = if is_writer {
                        "Live Co-Authoring (LAN / Self-Hosted Sync)"
                    } else {
                        "Live Co-Authoring (Bharat Writer)"
                    };
                    let share_ink = if is_writer || collab_live {
                        hdr_ink
                    } else {
                        Color32::from_rgba_unmultiplied(hdr_ink.r(), hdr_ink.g(), hdr_ink.b(), 125)
                    };
                    let share_btn = egui::Button::new(
                        egui::RichText::new(collab_label).size(11.3).strong().color(share_ink),
                    )
                    .fill(collab_fill)
                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(if is_writer || collab_live { 64 } else { 32 })))
                    .corner_radius(CornerRadius::same(14))
                    .min_size(Vec2::new(66.0, 26.0));
                    if ui.add_enabled(is_writer || collab_live, share_btn).on_hover_text(share_tip).clicked() {
                        self.modal = ActiveModal::CoAuthoring;
                    }
                    let (search_lbl, search_w) = if compact_hdr {
                        ("Search  Alt+Q", 116.0)
                    } else {
                        ("Tell me what you want to do…   Alt+Q", 260.0)
                    };
                    let search_tip = if is_writer {
                        "Search Writer commands (Alt+Q)"
                    } else {
                        "Command Palette (Writer commands) — Alt+Q"
                    };
                    let search_btn = egui::Button::new(
                        egui::RichText::new(search_lbl)
                            .size(11.5)
                            .color(hdr_muted),
                    )
                    .fill(Color32::from_white_alpha(24))
                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(52)))
                    .corner_radius(CornerRadius::same(14))
                    .min_size(Vec2::new(search_w, 26.0));
                    if ui.add(search_btn).on_hover_text(search_tip).clicked() {
                        self.modal = ActiveModal::SearchPalette;
                        self.search_focus = true;
                    }
                });
            });
        });

        // 2b. Sleek Microsoft 365–style left App Switcher Rail (`W` `X` `P` `N` `M` `B`).
        if self.modal != ActiveModal::Backstage {
            suite::show_app_rail(ui, &pal, &mut self.suite);
        }

        // 3. Central workspace: Backstage OR active Suite App OR complete MS Office–parity Writer.
        if self.modal == ActiveModal::Backstage {
            modals::show_backstage_screen(self, ui, &ctx, &pal);
            if self.pending_file_action.is_some() {
                ctx.request_repaint();
            }
            let stats = self.cached_doc_stats(&ctx);
            for cmd in show_active_dialog_cmds(&mut self.dialogs, stats, &ctx, &pal) {
                self.run_cmd(cmd.id, cmd.params);
            }
            return;
        }

        if self.suite.active != suite::SuiteApp::Writer {
            // Docked OfficeCLI + Gemini AI Slides Agent drawer (allocated before CentralPanel).
            if self.suite.active == suite::SuiteApp::Slides && self.slides_agent.open {
                let api_key = gemini::resolve_api_key(&self.settings.gemini_api_key).map(|(k, _)| k);
                egui::Panel::right("bo-slides-officecli-agent")
                    .resizable(true)
                    .default_size(320.0)
                    .min_size(260.0)
                    .frame(
                        egui::Frame::NONE
                            .fill(pal.card)
                            .stroke(Stroke::new(1.0, pal.border))
                            .inner_margin(egui::Margin::same(12)),
                    )
                    .show(ui, |ui| {
                        if let Some(msg) = officecli_bridge::show_slides_agent_drawer(
                            ui,
                            &ctx,
                            &pal,
                            &mut self.slides_agent,
                            &self.suite.slides.deck,
                            api_key,
                            &self.settings.gemini_model,
                        ) {
                            self.status_msg = msg;
                        }
                    });
            }
            // Detect newly opened Calc or Slides files from untrusted origins.
            if self.suite.active == suite::SuiteApp::Calc
                && self.suite.calc.last_file != self.last_calc_pv_path
            {
                self.last_calc_pv_path = self.suite.calc.last_file.clone();
                if let Some(p) = &self.last_calc_pv_path {
                    if let Some(origin) = protected_view::detect_untrusted_source(p) {
                        self.protected_view.enter(p, origin);
                    } else {
                        self.protected_view.clear();
                    }
                }
            }
            if self.suite.active == suite::SuiteApp::Slides
                && self.suite.slides.last_file != self.last_slides_pv_path
            {
                self.last_slides_pv_path = self.suite.slides.last_file.clone();
                if let Some(p) = &self.last_slides_pv_path {
                    if let Some(origin) = protected_view::detect_untrusted_source(p) {
                        self.protected_view.enter(p, origin);
                    } else {
                        self.protected_view.clear();
                    }
                }
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(pal.desk).inner_margin(egui::Margin::same(16)))
                .show(ui, |ui| {
                    if protected_view::show_protected_view_banner(ui, &pal, &mut self.protected_view) {
                        self.status_msg = "Editing enabled — Protected View dismissed".into();
                    }
                    // Crash-recovery banner for unsaved Calc workbook snapshots.
                    if self.suite.active == suite::SuiteApp::Calc
                        && let Some((meta, payload)) = self.recovery.pending_calc.clone()
                    {
                        egui::Frame::NONE
                            .fill(pal.accent_soft)
                            .stroke(Stroke::new(1.0, pal.saffron))
                            .inner_margin(egui::Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("Recovered unsaved workbook: \"{}\".", meta.title))
                                            .size(11.5)
                                            .strong()
                                            .color(pal.ink),
                                    );
                                    if ui.small_button("Restore").clicked() {
                                        match serde_json::from_str::<bharat_calc::Workbook>(&payload) {
                                            Ok(wb) => {
                                                self.suite.calc.workbook = wb;
                                                self.suite.calc.dirty = true;
                                                self.suite.calc.edit_rev = self.suite.calc.edit_rev.wrapping_add(1);
                                                recovery::clear_autosave_slot(&meta.slot);
                                                self.recovery.pending_calc = None;
                                                self.status_msg = format!("Restored workbook \"{}\"", meta.title);
                                            }
                                            Err(e) => self.status_msg = format!("Calc recovery failed: {e}"),
                                        }
                                    }
                                    if ui.small_button("Dismiss").clicked() {
                                        recovery::clear_autosave_slot(&meta.slot);
                                        self.recovery.pending_calc = None;
                                    }
                                });
                            });
                        ui.add_space(6.0);
                    }
                    // Crash-recovery banner for unsaved Slides presentation snapshots.
                    if self.suite.active == suite::SuiteApp::Slides
                        && let Some((meta, payload)) = self.recovery.pending_slides.clone()
                    {
                        egui::Frame::NONE
                            .fill(pal.accent_soft)
                            .stroke(Stroke::new(1.0, pal.saffron))
                            .inner_margin(egui::Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("Recovered unsaved presentation: \"{}\".", meta.title))
                                            .size(11.5)
                                            .strong()
                                            .color(pal.ink),
                                    );
                                    if ui.small_button("Restore").clicked() {
                                        match serde_json::from_str::<bharat_slides::SlideDeck>(&payload) {
                                            Ok(deck) => {
                                                self.suite.slides.deck = deck;
                                                self.suite.slides.dirty = true;
                                                recovery::clear_autosave_slot(&meta.slot);
                                                self.recovery.pending_slides = None;
                                                self.status_msg = format!("Restored presentation \"{}\"", meta.title);
                                            }
                                            Err(e) => self.status_msg = format!("Slides recovery failed: {e}"),
                                        }
                                    }
                                    if ui.small_button("Dismiss").clicked() {
                                        recovery::clear_autosave_slot(&meta.slot);
                                        self.recovery.pending_slides = None;
                                    }
                                });
                            });
                        ui.add_space(6.0);
                    }
                    if let Some(msg) = suite::show_active_suite_app(ui, &ctx, &pal, &mut self.suite) {
                        self.status_msg = msg;
                    }
                });
            // Surface non-empty transient status feedback across Calc, Slides, Notes, Mail, and Base.
            let now = ctx.input(|i| i.time);
            let mut toast_st = load_p2(&ctx);
            if self.status_msg != toast_st.last_seen_status {
                toast_st.last_seen_status = self.status_msg.clone();
                if !self.status_msg.trim().is_empty() && self.status_msg != "Ready · Jai Hind" {
                    toast_st.status_toast_until = now + 4.0;
                } else {
                    toast_st.status_toast_until = 0.0;
                }
                save_p2(&ctx, &toast_st);
            }
            if now < toast_st.status_toast_until && !self.status_msg.trim().is_empty() {
                let text = self.status_msg.clone();
                let approx_w = (text.chars().count() as f32 * 6.8 + 44.0).clamp(180.0, 520.0);
                egui::Area::new(egui::Id::unique("bo-suite-toast"))
                    .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -44.0))
                    .order(egui::Order::Tooltip)
                    .interactable(false)
                    .show(&ctx, |ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(approx_w, 32.0), Sense::hover());
                        bharat_design::toast_banner(ui.painter(), r, &text, BadgeTone::Accent, &pal);
                    });
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
            modals::show_modals(self, ui, &ctx, &pal);
            return;
        }

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(pal.desk)).show(ui, |ui| {
            // Auto-open/close ALL contextual tabs (Table, Picture, Shape, SmartArt, Chart, Equation, Header/Footer, Outlining).
            let ctx_tabs = bharat_ribbon::active_contextual_tabs(&self.session);
            let primary_ctx = ctx_tabs.first().copied();
            if let Some(tab) = primary_ctx {
                if self.last_ctx_tab != Some(tab) {
                    if self.last_ctx_tab.is_none() {
                        self.pre_ctx_tab = self.active_tab.clone();
                    }
                    self.active_tab = tab.into();
                }
            } else if let Some(prev) = self.last_ctx_tab {
                if self.active_tab == prev
                    || matches!(
                        self.active_tab.as_str(),
                        "Table Design"
                            | "Table Layout"
                            | "Picture Format"
                            | "Shape Format"
                            | "SmartArt Design"
                            | "Chart Design"
                            | "Equation"
                            | "Header & Footer"
                            | "Outlining"
                    )
                {
                    self.active_tab = if self.pre_ctx_tab.is_empty() { "Home".into() } else { self.pre_ctx_tab.clone() };
                }
            }
            self.last_ctx_tab = primary_ctx;
            self.was_in_table = ctx_tabs.contains(&"Table Design");

            let rv_state = RibbonViewState {
                active_tab: self.active_tab.clone(),
                collapsed: self.settings.ribbon_collapsed,
                keytips_active: self.keytips_active,
                active_theme: self.settings.theme,
                font_family: self.dialogs.font_family.clone(),
                font_size: self.dialogs.font_size,
                show_ruler: self.settings.show_ruler,
                show_margin_guides: self.show_margin_guides,
                nav_pane_open: self.panes.left_open,
                language_name: self.active_language().english.to_string(),
                today_ymd: current_ymd(),
            };
            let r_actions = show_ribbon(ui, &pal, &self.session, &self.ribbon, &rv_state);
            for act in r_actions {
                self.handle_ribbon_action(&ctx, act);
            }

            // Protected View safety banner for files from untrusted origins.
            if protected_view::show_protected_view_banner(ui, &pal, &mut self.protected_view) {
                self.status_msg = "Editing enabled — Protected View dismissed".into();
            }

            // Trust Center macro warning strip for external .docm/.dotm files in Writer.
            let mut open_vba_ide = false;
            writer_vba::show_writer_trust_banner(ui, &mut self.writer_vba, &mut open_vba_ide);
            if open_vba_ide {
                self.modal = ActiveModal::WriterMacros;
            }

            // Crash-recovery banner when an unsaved autosave snapshot is found on startup.
            if let Some(saved_md) = self.recovery.pending_restore.clone() {
                let rec_slot = self
                    .recovery
                    .pending_meta
                    .as_ref()
                    .map(|m| m.slot.clone())
                    .unwrap_or_else(|| "legacy".into());
                let rec_title = self
                    .recovery
                    .pending_meta
                    .as_ref()
                    .map(|m| m.title.clone())
                    .unwrap_or_else(|| "unsaved document".into());
                egui::Frame::NONE
                    .fill(pal.accent_soft)
                    .stroke(Stroke::new(1.0, pal.saffron))
                    .inner_margin(egui::Margin::symmetric(14, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("Recovered unsaved snapshot: \"{rec_title}\"."))
                                    .size(11.5)
                                    .strong()
                                    .color(pal.ink),
                            );
                            if ui.small_button("Restore").clicked() {
                                match ai_paste::paste_ai_smart(&mut self.session, &saved_md) {
                                    Ok(_) => {
                                        self.revision_hint = self.revision_hint.wrapping_add(1);
                                        self.recovery.pending_restore = None;
                                        self.recovery.pending_meta = None;
                                        recovery::clear_autosave_slot(&rec_slot);
                                        self.status_msg = format!("Restored \"{rec_title}\"");
                                    }
                                    Err(e) => {
                                        self.status_msg = format!("Recovery restore failed (snapshot kept): {e}");
                                    }
                                }
                            }
                            if ui.small_button("Dismiss").clicked() {
                                self.recovery.pending_restore = None;
                                self.recovery.pending_meta = None;
                                recovery::clear_autosave_slot(&rec_slot);
                            }
                        });
                    });
            }

            let status_reserve = 48.0;
            let work_rect = Rect::from_min_max(
                ui.cursor().min,
                Pos2::new(ui.max_rect().max.x, (ui.max_rect().max.y - status_reserve).max(ui.cursor().min.y + 180.0)),
            );
            let pad_x = 12.0;
            let gutter = 10.0;
            let mut center_min_x = work_rect.min.x;
            let mut center_max_x = work_rect.max.x;
            let mut pane_actions = Vec::new();
            let cache_key = (self.doc_epoch, self.revision_hint);
            self.panes.active_language_name = self.active_language().english.to_string();

            // Poll live co-authoring events and broadcast only NEW local edits (prevents rev ping-pong).
            let mut p2_collab = load_p2(&ctx);
            let connected = self.collab.is_connected();
            if connected && !p2_collab.collab_was_connected {
                p2_collab.last_collab_rev = self.collab.synced_rev;
                p2_collab.last_pushed_hint = self.revision_hint;
            }
            p2_collab.collab_was_connected = connected;
            if let Some((sender, rev, remote_doc)) = self.collab.poll() {
                self.session.doc = remote_doc;
                self.session.sel.anchor = self.session.doc.clamp(&self.session.sel.anchor);
                self.session.sel.focus = self.session.doc.clamp(&self.session.sel.focus);
                self.session.relayout();
                self.invalidate_proof_cache();
                p2_collab.last_collab_rev = rev;
                p2_collab.last_pushed_hint = self.revision_hint;
                self.status_msg = format!("Synced live edit from {sender}");
            } else if connected && self.revision_hint != p2_collab.last_pushed_hint {
                let next_rev = p2_collab.last_collab_rev.max(self.collab.synced_rev).wrapping_add(1);
                self.collab.broadcast_doc(&self.session.doc, next_rev);
                p2_collab.last_collab_rev = next_rev;
                p2_collab.last_pushed_hint = self.revision_hint;
            }
            save_p2(&ctx, &p2_collab);

            let textures = self.ensure_visible_page_textures(&ctx);
            let page_total = textures.len().max(1);

            if self.panes.left_open && work_rect.width() > 640.0 {
                let left_rect = Rect::from_min_max(
                    Pos2::new(work_rect.min.x + pad_x, work_rect.min.y),
                    Pos2::new(work_rect.min.x + pad_x + self.panes.left_width, work_rect.max.y),
                );
                center_min_x = left_rect.max.x + gutter;
                pane_actions.extend(show_left_pane(ui, &pal, left_rect, &self.session, &mut self.panes, page_total));
            }

            if self.gemini.open && work_rect.width() > 700.0 {
                let gem_rect = Rect::from_min_max(
                    Pos2::new(work_rect.max.x - pad_x - self.gemini.width, work_rect.min.y),
                    Pos2::new(work_rect.max.x - pad_x, work_rect.max.y),
                );
                center_max_x = gem_rect.min.x - gutter;
                let doc_text = self.session.doc.plain_text(StoryRef::Body);
                let sel_text = self.session.selected_text();
                let g_actions = gemini::show_gemini_drawer(
                    ui,
                    &ctx,
                    &pal,
                    gem_rect,
                    &mut self.gemini,
                    &self.settings.gemini_api_key,
                    &mut self.settings.gemini_model,
                    &doc_text,
                    &sel_text,
                );
                for ga in g_actions {
                    match ga {
                        gemini::GeminiAction::InsertText(text) => {
                            match ai_paste::paste_ai_smart(&mut self.session, &text) {
                                Ok(true) => {
                                    self.revision_hint = self.revision_hint.wrapping_add(1);
                                    self.status_msg = "Inserted formatted Gemini reply".into();
                                }
                                Ok(false) => {
                                    self.revision_hint = self.revision_hint.wrapping_add(1);
                                    self.status_msg = "Inserted Gemini reply".into();
                                }
                                Err(e) => {
                                    self.run_cmd("text.insert", json!({"text": text}));
                                    self.status_msg = format!("Inserted plain text ({e})");
                                }
                            }
                        }
                        gemini::GeminiAction::ReplaceSelection(text) => {
                            self.run_cmd("text.insert", json!({"text": text}));
                            self.revision_hint = self.revision_hint.wrapping_add(1);
                            self.status_msg = "Replaced selection with Gemini reply".into();
                        }
                        gemini::GeminiAction::CopyText(text) => {
                            ctx.copy_text(text);
                            self.status_msg = "Copied Gemini reply".into();
                        }
                        gemini::GeminiAction::SaveSettings { api_key, model } => {
                            self.settings.gemini_api_key = api_key;
                            self.settings.gemini_model = model;
                            self.persist_settings();
                            self.status_msg = "Saved Gemini settings".into();
                        }
                        gemini::GeminiAction::Status(s) => {
                            self.status_msg = s;
                        }
                    }
                }
            } else if self.panes.right_open && work_rect.width() > 700.0 {
                let right_rect = Rect::from_min_max(
                    Pos2::new(work_rect.max.x - pad_x - self.panes.right_width, work_rect.min.y),
                    Pos2::new(work_rect.max.x - pad_x, work_rect.max.y),
                );
                center_max_x = right_rect.min.x - gutter;
                pane_actions.extend(show_right_pane(ui, &pal, right_rect, &mut self.session, &mut self.panes, cache_key));
            }

            let center_rect = Rect::from_min_max(
                Pos2::new(center_min_x, work_rect.min.y),
                Pos2::new(center_max_x.max(center_min_x + 220.0), work_rect.max.y),
            );
            let mut center_ui = ui.new_child(egui::UiBuilder::new().max_rect(center_rect));
            self.writer_w1.last_canvas_size = center_rect.size();
            let doc_bar_out = writer_w1_modals::show_document_switcher_bar(
                &mut center_ui,
                &pal,
                &self.session,
                &mut self.writer_w1,
            );
            if let Some(id) = doc_bar_out.switch_doc {
                self.switch_to_doc(id);
            }
            if let Some(id) = doc_bar_out.close_doc {
                self.close_doc(id);
            }
            writer_w1_modals::show_split_preview(
                &mut center_ui,
                &pal,
                &self.session,
                &mut self.writer_w1,
            );
            if self.settings.show_ruler {
                show_ruler(&mut center_ui, &pal, self.settings.zoom);
            }

            let canvas_h = center_ui.available_height().max(160.0);
            self.refresh_proof_cache();
            let proof_count = self.proof_cache.len();
            let layout = self.session.layout();
            let active_page_num = layout
                .caret_on(&self.session.sel.focus, self.session.page_hint)
                .map(|c| c.page + 1)
                .unwrap_or(1)
                .min(page_total);
            let selected_object = wordcraft_engine::cmd::objects::object_selection(&self.session).and_then(|(pos, _)| {
                layout.object(&pos, self.session.page_hint).map(|hit| bharat_canvas::SelectedObjectFrame {
                    page_idx: hit.page,
                    x: hit.rect.x,
                    y: hit.rect.y,
                    w: hit.rect.w,
                    h: hit.rect.h,
                })
            });
            let mut table_borders = Vec::new();
            for pi in 0..layout.pages.len() {
                for (r, target) in wordcraft_engine::cmd::table_resize::borders(&layout, &self.session.doc, pi, 4.0) {
                    let kind = match target.edge {
                        wordcraft_engine::cmd::table_resize::Edge::Column(_) => bharat_canvas::TableEdgeKind::Column,
                        wordcraft_engine::cmd::table_resize::Edge::Row(_) => bharat_canvas::TableEdgeKind::Row,
                        wordcraft_engine::cmd::table_resize::Edge::Corner => bharat_canvas::TableEdgeKind::Corner,
                    };
                    table_borders.push(bharat_canvas::TableBorderZone { page_idx: pi, x: r.x, y: r.y, w: r.w, h: r.h, kind });
                }
            }
            let scroll_to_page = {
                let mut st = load_p2(&ctx);
                let target = st.scroll_to_page.take();
                if target.is_some() {
                    save_p2(&ctx, &st);
                }
                target
            };
            let canvas_events = show_canvas(
                &mut center_ui,
                &pal,
                &CanvasFrame {
                    doc: &self.session.doc,
                    layout: &layout,
                    textures: &textures,
                    anchor: &self.session.sel.anchor,
                    focus: &self.session.sel.focus,
                    page_hint: self.session.page_hint,
                    zoom_pct: self.settings.zoom,
                    dark_page: self.settings.dark_page,
                    focused: self.canvas_focused && self.modal == ActiveModal::None && self.dialogs.kind == DialogKind::None,
                    show_margin_guides: self.show_margin_guides,
                    max_height: canvas_h,
                    proof_issues: &self.proof_cache,
                    selected_object,
                    table_borders: &table_borders,
                    scroll_to_page,
                },
            );
            drop(layout);
            if scroll_to_page.is_none() {
                self.session.set_page_hint(active_page_num.saturating_sub(1));
            }
            for pa in pane_actions {
                self.handle_pane_action(&ctx, pa);
            }
            for ev in canvas_events {
                match ev {
                    CanvasEvent::FocusCanvas => self.canvas_focused = true,
                    CanvasEvent::SetCaret(pos) => {
                        self.session.sel.anchor = pos.clone();
                        self.session.sel.focus = pos;
                        if self.session.painter.is_some() {
                            self.writer_w1.painter_pending_apply = true;
                        }
                    }
                    CanvasEvent::ExtendSelection(pos) => {
                        self.session.sel.focus = pos;
                        if self.session.painter.is_some() {
                            self.writer_w1.painter_pending_apply = true;
                        }
                    }
                    CanvasEvent::DoubleClickWord(pos) => {
                        self.session.sel.anchor = pos.clone();
                        self.session.sel.focus = pos;
                        self.run_cmd("select.word", json!({}));
                    }
                    CanvasEvent::TripleClickParagraph(pos) => {
                        self.session.sel.anchor = pos.clone();
                        self.session.sel.focus = pos;
                        self.run_cmd("select.paragraph", json!({}));
                    }
                    CanvasEvent::SelectObject { story, path, off, page_idx } => {
                        let end_off = off + wordcraft_doc::para::OBJ.len_utf8();
                        self.session.sel.anchor = wordcraft_doc::Pos { story, path: path.clone(), off };
                        self.session.sel.focus = wordcraft_doc::Pos { story, path, off: end_off };
                        self.session.set_page_hint(page_idx);
                        self.canvas_focused = true;
                    }
                    CanvasEvent::MoveOrResizeObject { page_idx, x, y, width, height } => {
                        self.run_cmd(
                            "arrange.bounds",
                            json!({"page": page_idx, "x": x, "y": y, "width": width, "height": height}),
                        );
                    }
                    CanvasEvent::ResizeTableBorder { page_idx, from_x, from_y, to_x, to_y, shift, ctrl } => {
                        self.run_cmd(
                            "table.resizeDrag",
                            json!({
                                "page": page_idx,
                                "x": from_x,
                                "y": from_y,
                                "toX": to_x,
                                "toY": to_y,
                                "shift": shift,
                                "ctrl": ctrl,
                                "reach": 4.0
                            }),
                        );
                    }
                    CanvasEvent::ReplaceProofIssue { start, end, replacement } => {
                        self.session.sel.anchor = start;
                        self.session.sel.focus = end;
                        self.run_cmd("text.insert", json!({"text": replacement}));
                        self.invalidate_proof_cache();
                        self.status_msg = format!("Replaced with \"{replacement}\"");
                    }
                    CanvasEvent::IgnoreProofWord(word) => {
                        self.run_cmd("review.ignoreAll", json!({"word": word}));
                        self.invalidate_proof_cache();
                        self.status_msg = format!("Ignored \"{word}\"");
                    }
                    CanvasEvent::AddProofWord(word) => {
                        self.run_cmd("review.addToDictionary", json!({"word": word}));
                        self.invalidate_proof_cache();
                        self.status_msg = format!("Added \"{word}\" to dictionary");
                    }
                    CanvasEvent::CheckSpelling => {
                        self.run_cmd("review.spelling", json!({}));
                    }
                    CanvasEvent::VisibleRangeChanged { start, end } => {
                        if self.visible_page_range != (start, end) {
                            self.visible_page_range = (start, end);
                            ctx.request_repaint();
                        }
                    }
                    CanvasEvent::ZoomTo(z) => {
                        self.settings.zoom = z;
                    }
                    CanvasEvent::RunCommand(id) => {
                        self.run_cmd(id, json!({}));
                    }
                    CanvasEvent::ApplyStyle(style_id) => {
                        self.run_cmd("para.style", json!({"style": style_id}));
                    }
                    CanvasEvent::OpenFindDialog => {
                        self.dialogs.kind = DialogKind::FindReplace;
                    }
                    CanvasEvent::OpenFontDialog => {
                        self.dialogs.kind = DialogKind::Font;
                    }
                    CanvasEvent::OpenParagraphDialog => {
                        self.dialogs.kind = DialogKind::Paragraph;
                    }
                    CanvasEvent::OpenCommentPane => {
                        self.gemini.open = false;
                        self.panes.right_open = true;
                        self.panes.right_tab = RightPaneTab::Review;
                    }
                    CanvasEvent::AskGemini => {
                        self.gemini.open = true;
                        self.panes.right_open = false;
                    }
                    CanvasEvent::CopyAsMarkdown => {
                        match ai_paste::export_doc_as_markdown(&self.session.doc) {
                            Ok(md) => {
                                ctx.copy_text(md);
                                self.status_msg = "Copied document as AI Markdown".into();
                            }
                            Err(e) => {
                                self.status_msg = format!("Markdown export failed: {e}");
                            }
                        }
                    }
                }
            }
            if self.writer_w1.painter_pending_apply && !ctx.input(|i| i.pointer.primary_down()) {
                self.writer_w1.painter_pending_apply = false;
                if self.session.painter.is_some() {
                    self.run_cmd("edit.pasteFormat", json!({}));
                }
            }

            // Floating Capsule Status Bar.
            let full_w = ui.available_width();
            let st_rect = Rect::from_min_max(
                Pos2::new(ui.min_rect().min.x + 14.0, ui.max_rect().max.y - 38.0),
                Pos2::new(ui.min_rect().min.x + full_w - 14.0, ui.max_rect().max.y - 8.0),
            );
            paint_card(ui.painter(), st_rect, 15, pal.status_bg, Color32::from_white_alpha(30), pal.shadow);
            // Register right-click Status Capsule menu BEFORE `st_ui` so child pills, toggles,
            // and the zoom slider sit on top in egui's hit-test order and receive clicks cleanly.
            let st_ctx_resp = ui.interact(st_rect, ui.scope_id().with("bo-status-ctx"), Sense::click());
            st_ctx_resp.context_menu(|ui| {
                let before = self.settings.shell.status_bar.clone();
                show_status_bar_menu(ui, &mut self.settings.shell.status_bar, &pal);
                if self.settings.shell.status_bar != before {
                    self.persist_settings();
                }
                if ui.button("Save Layout").clicked() {
                    self.persist_settings();
                    ui.close();
                }
            });
            let mut st_ui = ui.new_child(egui::UiBuilder::new().max_rect(st_rect.shrink2(Vec2::new(16.0, 0.0))));
            let sb = self.settings.shell.status_bar.clone();
            let cached_stats = self.cached_doc_stats(&ctx);
            st_ui.horizontal_centered(|ui| {
                let words = cached_stats.words;
                let lang = self.active_language();
                if sb.show_page_number {
                    ui.label(egui::RichText::new(format!("Page {active_page_num} of {page_total}")).size(11.5).color(pal.status_ink));
                }
                if sb.show_word_count {
                    ui.label(egui::RichText::new("•").color(Color32::from_white_alpha(90)));
                    if status_pill(ui, &format!("{words} words"), BadgeTone::Neutral, &pal).on_hover_text("Click for Word Count & Document Statistics").clicked() {
                        self.dialogs.kind = DialogKind::WordCount;
                    }
                }
                if self.session.view.proofing {
                    let (label, tone) = if proof_count == 0 {
                        ("✓ Proofed".to_string(), BadgeTone::Success)
                    } else {
                        (format!("{proof_count} proofing"), BadgeTone::Warning)
                    };
                    if status_pill(ui, &label, tone, &pal)
                        .on_hover_text("Click to jump to next Spelling & Grammar issue (F7)")
                        .clicked()
                    {
                        self.run_cmd("review.spelling", json!({}));
                    }
                }
                if sb.show_language {
                    ui.label(egui::RichText::new("•").color(Color32::from_white_alpha(90)));
                    if status_pill(ui, lang.native, BadgeTone::Neutral, &pal).on_hover_text("Click for Indic languages & ₹ tools").clicked() {
                        self.modal = ActiveModal::IndicTools;
                    }
                }
                if sb.show_nav_pill && status_pill(ui, "Nav", if self.panes.left_open { BadgeTone::Accent } else { BadgeTone::Neutral }, &pal)
                    .on_hover_text("Toggle Navigation Pane (Ctrl+F)")
                    .clicked()
                {
                    self.panes.toggle_left();
                }
                if sb.show_review_pill && status_pill(ui, "Review", if self.panes.right_open && self.panes.right_tab == RightPaneTab::Review { BadgeTone::Accent } else { BadgeTone::Neutral }, &pal)
                    .on_hover_text("Toggle Review & Comments Pane")
                    .clicked()
                {
                    self.gemini.open = false;
                    self.panes.open_right(RightPaneTab::Review);
                }
                if sb.show_status_message {
                    ui.label(egui::RichText::new(&self.status_msg).size(11.0).color(Color32::from_white_alpha(210)));
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if sb.show_zoom_slider {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(format!("{}%", self.settings.zoom))
                                        .size(11.0)
                                        .color(pal.status_ink),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(34.0, 18.0)),
                            )
                            .on_hover_text("Click to open Zoom dialog")
                            .clicked()
                        {
                            self.writer_w1.open_zoom(self.settings.zoom);
                        }
                        let mut z = self.settings.zoom;
                        if ui.add(egui::Slider::new(&mut z, 50..=250).show_value(false)).changed() {
                            self.settings.zoom = z;
                        }
                    }
                    if sb.show_engine_badge {
                        let engine_st = oo::status();
                        let tone = if engine_st.available { BadgeTone::Success } else { BadgeTone::Neutral };
                        let badge = format!("Engine: {}", engine_st.last_loaded_by.label());
                        if status_pill(ui, &badge, tone, &pal)
                            .on_hover_text(format!("{} — click to cycle Auto / Native / ONLYOFFICE", engine_st.mode.label()))
                            .clicked()
                        {
                            self.run_cmd("tools.processingEngine", json!({}));
                        }
                    }
                });
            });
        });

            modals::show_modals(self, ui, &ctx, &pal);
            let w1_out = writer_w1_modals::show_writer_w1_modals(
                &ctx,
                &pal,
                &mut self.session,
                &mut self.writer_w1,
                self.settings.zoom,
            );
            for (cmd, params) in w1_out.run_cmds {
                self.run_cmd(&cmd, params);
            }
            if let Some(id) = w1_out.switch_doc {
                self.switch_to_doc(id);
            }
            if let Some(id) = w1_out.close_doc {
                self.close_doc(id);
            }
            if let Some(z) = w1_out.set_zoom {
                self.settings.zoom = z.clamp(50, 200);
                self.persist_settings();
            }
            if w1_out.request_new_doc_copy {
                let dup = self.session.doc.clone();
                self.session.add_document(dup);
                self.doc_epoch = self.doc_epoch.wrapping_add(1);
                self.revision_hint = self.revision_hint.wrapping_add(1);
                self.page_cache.clear();
                self.status_msg = "Opened document copy — switch via Open Docs bar".into();
            }
            if w1_out.revision_bump {
                self.revision_hint = self.revision_hint.wrapping_add(1);
            }
            if w1_out.invalidate_proof {
                self.invalidate_proof_cache();
            }
            if let Some(msg) = w1_out.status {
                self.status_msg = msg;
            }
            // Floating Writer SmartArt Studio modal (Insert › SmartArt).
            if self.smartart_studio.open && self.smartart_studio.for_writer
                && let Some(spec) = smartart_ui::show_smartart_studio(&ctx, &pal, &mut self.smartart_studio)
            {
                let items_json: Vec<serde_json::Value> = spec
                    .items
                    .iter()
                    .map(|it| json!({"text": it.text, "level": it.level}))
                    .collect();
                let color_id = match spec.colors {
                    wordcraft_doc::smart_art::SmartArtColors::Colorful => "colorful",
                    wordcraft_doc::smart_art::SmartArtColors::Accent1 => "accent1",
                    wordcraft_doc::smart_art::SmartArtColors::Accent2 => "accent2",
                    wordcraft_doc::smart_art::SmartArtColors::Accent3 => "accent3",
                    wordcraft_doc::smart_art::SmartArtColors::Accent4 => "accent4",
                    wordcraft_doc::smart_art::SmartArtColors::Accent5 => "accent5",
                    wordcraft_doc::smart_art::SmartArtColors::Accent6 => "accent6",
                };
                self.run_cmd(
                    "insert.smartArt",
                    json!({
                        "layout": spec.layout.id(),
                        "colors": color_id,
                        "items": items_json,
                    }),
                );
                self.session.view.smart_art_pane = true;
            }
            // Docked SmartArt Text Pane when toggled via SmartArt Design › Text Pane.
            if self.session.view.smart_art_pane {
                let mut sa_changed = false;
                let mut sa_status = String::new();
                egui::Window::new("SmartArt Text Pane")
                    .id(egui::Id::unique("bo-writer-smartart-pane"))
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(true)
                    .default_width(270.0)
                    .anchor(egui::Align2::LEFT_CENTER, Vec2::new(72.0, 20.0))
                    .frame(egui::Frame::NONE)
                    .show(&ctx, |ui| {
                        smartart_ui::show_writer_smartart_pane(
                            ui,
                            &pal,
                            &mut self.session,
                            &mut sa_changed,
                            &mut sa_status,
                        );
                    });
                if sa_changed {
                    self.revision_hint = self.revision_hint.wrapping_add(1);
                }
                if !sa_status.is_empty() {
                    self.status_msg = sa_status;
                }
            }
        let stats = self.cached_doc_stats(&ctx);
        for cmd in show_active_dialog_cmds(&mut self.dialogs, stats, &ctx, &pal) {
            self.run_cmd(cmd.id, cmd.params);
        }
    }
}

impl BharatApp {
    fn cached_doc_stats(&mut self, ctx: &egui::Context) -> DocStats {
        let page_count = self.session.layout().pages.len().max(1);
        let key = (self.doc_epoch, self.revision_hint, page_count);
        let mut st = load_p2(ctx);
        if (st.cached_stats.0, st.cached_stats.1, st.cached_stats.2) != key {
            let stats = DocStats::from_text(&self.session.doc.plain_text(StoryRef::Body), key.2);
            st.cached_stats = (key.0, key.1, key.2, stats);
            save_p2(ctx, &st);
        }
        st.cached_stats.3
    }

    fn request_guarded_writer_action(&mut self, ctx: &egui::Context, action: PendingDiscardAction) {
        if self.session.dirty {
            let mut st = load_p2(ctx);
            st.pending_discard = Some(action);
            save_p2(ctx, &st);
        } else {
            self.execute_discard_action(ctx, action);
        }
    }

    fn execute_discard_action(&mut self, ctx: &egui::Context, action: PendingDiscardAction) {
        match action {
            PendingDiscardAction::CloseApp => {
                self.suite.flush_persist();
                let mut st = load_p2(ctx);
                st.allow_close = true;
                st.pending_discard = None;
                save_p2(ctx, &st);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            PendingDiscardAction::WriterNew | PendingDiscardAction::WriterClose => {
                self.recovery.clear_active(self.session.path.as_deref());
                self.new_from_template("blank", "Blank Document");
            }
            PendingDiscardAction::WriterOpen => {
                self.open_dialog();
            }
            PendingDiscardAction::WriterFile(file_act) => {
                if matches!(file_act, state::PendingFileAction::NewTemplate { .. }) {
                    self.recovery.clear_active(self.session.path.as_deref());
                }
                self.execute_file_action(file_act);
            }
        }
    }

    fn show_discard_modal(&mut self, ctx: &egui::Context, pal: &bharat_design::Palette) {
        let Some(action) = load_p2(ctx).pending_discard else { return };
        let mut dirty_apps = Vec::new();
        match &action {
            PendingDiscardAction::CloseApp => {
                if self.session.dirty {
                    dirty_apps.push("Bharat Writer");
                }
                if self.suite.calc.dirty {
                    dirty_apps.push("Bharat Calc");
                }
                if self.suite.slides.dirty {
                    dirty_apps.push("Bharat Slides");
                }
                if self.suite.has_unsaved() {
                    dirty_apps.push("Notes / Mail / Base");
                }
            }
            PendingDiscardAction::WriterNew
            | PendingDiscardAction::WriterOpen
            | PendingDiscardAction::WriterClose
            | PendingDiscardAction::WriterFile(_) => {
                if self.session.dirty {
                    dirty_apps.push("Bharat Writer");
                }
            }
        }
        let body = if dirty_apps.is_empty() {
            "Do you want to save your changes before continuing?".to_string()
        } else {
            format!("You have unsaved changes in {}. Save before continuing?", dirty_apps.join(", "))
        };
        let mut choice: Option<&'static str> = None;
        egui::Window::new("Unsaved Changes")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::NONE
                    .fill(pal.card)
                    .stroke(Stroke::new(1.0, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(18))
                    .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: pal.shadow }),
            )
            .show(ctx, |ui| {
                ui.set_min_width(360.0);
                ui.label(egui::RichText::new("Unsaved Changes").size(15.0).strong().color(pal.ink));
                ui.add_space(6.0);
                ui.label(egui::RichText::new(body).size(12.2).color(pal.ink_muted));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let save_btn = egui::Button::new(
                        egui::RichText::new("Save").size(12.0).strong().color(pal.accent_ink),
                    )
                    .fill(pal.accent)
                    .corner_radius(CornerRadius::same(6))
                    .min_size(Vec2::new(76.0, 28.0));
                    if ui.add(save_btn).clicked() {
                        choice = Some("save");
                    }
                    if ui.add(egui::Button::new("Don't Save").min_size(Vec2::new(92.0, 28.0))).clicked() {
                        choice = Some("discard");
                    }
                    if ui.add(egui::Button::new("Cancel").min_size(Vec2::new(74.0, 28.0))).clicked() {
                        choice = Some("cancel");
                    }
                });
            });
        match choice {
            Some("save") => {
                let mut ok = true;
                if matches!(action, PendingDiscardAction::CloseApp) {
                    if self.session.dirty {
                        self.save_current(false);
                        if self.session.dirty {
                            ok = false;
                        } else {
                            self.recovery.clear_active(self.session.path.as_deref());
                        }
                    }
                    if ok && self.suite.calc.dirty {
                        ok = self.suite.calc.save_current_or_as();
                    }
                    if ok && self.suite.slides.dirty {
                        ok = self.suite.slides.save_current_or_as();
                    }
                    if ok && self.suite.has_unsaved() {
                        self.suite.flush_persist();
                    }
                } else if self.session.dirty {
                    self.save_current(false);
                    if self.session.dirty {
                        ok = false;
                    } else {
                        self.recovery.clear_active(self.session.path.as_deref());
                    }
                }
                let mut st = load_p2(ctx);
                st.pending_discard = None;
                save_p2(ctx, &st);
                if ok {
                    self.execute_discard_action(ctx, action);
                } else {
                    self.status_msg = "Save cancelled — changes kept open".into();
                }
            }
            Some("discard") => {
                let mut st = load_p2(ctx);
                st.pending_discard = None;
                save_p2(ctx, &st);
                self.execute_discard_action(ctx, action);
            }
            Some("cancel") => {
                let mut st = load_p2(ctx);
                st.pending_discard = None;
                save_p2(ctx, &st);
            }
            _ => {}
        }
    }
    fn handle_ribbon_action(&mut self, ctx: &egui::Context, act: RibbonAction) {
        match act {
            RibbonAction::SwitchTab(tab) => {
                self.active_tab = tab;
                self.keytips_active = false;
            }
            RibbonAction::ToggleCollapse => {
                self.settings.ribbon_collapsed = !self.settings.ribbon_collapsed;
                self.persist_settings();
            }
            RibbonAction::OpenBackstage => {
                self.modal = ActiveModal::Backstage;
                self.backstage.page = bharat_backstage::BackstagePage::Home;
                self.keytips_active = false;
            }
            RibbonAction::OpenBackstagePage(code) => {
                self.modal = ActiveModal::Backstage;
                self.keytips_active = false;
                self.backstage.page = match code {
                    "new" => bharat_backstage::BackstagePage::New,
                    "open" => bharat_backstage::BackstagePage::Open,
                    "info" => bharat_backstage::BackstagePage::Info,
                    "save" => bharat_backstage::BackstagePage::Save,
                    "print" => bharat_backstage::BackstagePage::Print,
                    "options" => bharat_backstage::BackstagePage::Options,
                    "about" => bharat_backstage::BackstagePage::About,
                    _ => bharat_backstage::BackstagePage::Home,
                };
            }
            RibbonAction::OpenAbout => {
                self.modal = ActiveModal::Backstage;
                self.backstage.page = bharat_backstage::BackstagePage::About;
            }
            RibbonAction::OpenCustomizeRibbon => self.modal = ActiveModal::CustomizeRibbon,
            RibbonAction::OpenCustomizeShortcuts => self.modal = ActiveModal::CustomizeShortcuts,
            RibbonAction::OpenSearchPalette => {
                self.modal = ActiveModal::SearchPalette;
                self.search_focus = true;
            }
            RibbonAction::OpenThemeStudio => self.modal = ActiveModal::ThemeStudio,
            RibbonAction::CycleTheme => {
                self.settings.theme = self.settings.theme.next();
                self.status_msg = format!("Theme: {}", self.settings.theme.label());
                self.persist_settings();
            }
            RibbonAction::OpenIndicTools => self.modal = ActiveModal::IndicTools,
            RibbonAction::OpenDialog(kind) => self.dialogs.kind = kind,
            RibbonAction::SelectTheme(t) => {
                self.settings.theme = t;
                self.status_msg = format!("Theme: {}", t.label());
                self.persist_settings();
            }
            RibbonAction::ExportPdf => self.export_pdf_dialog(),
            RibbonAction::ToggleRuler => {
                self.settings.show_ruler = !self.settings.show_ruler;
                self.persist_settings();
            }
            RibbonAction::ToggleMarginGuides => {
                self.show_margin_guides = !self.show_margin_guides;
            }
            RibbonAction::ToggleNavPane => {
                self.panes.toggle_left();
                if self.panes.left_open {
                    self.gemini.open = false;
                }
            }
            RibbonAction::OpenStylesPane => {
                self.gemini.open = false;
                self.panes.open_right(RightPaneTab::Styles);
            }
            RibbonAction::OpenClipboardPane => {
                self.gemini.open = false;
                self.panes.open_right(RightPaneTab::Clipboard);
            }
            RibbonAction::OpenReviewPane => {
                self.gemini.open = false;
                self.panes.open_right(RightPaneTab::Review);
            }
            RibbonAction::OpenAccessibilityPane => {
                self.gemini.open = false;
                self.panes.open_right(RightPaneTab::Accessibility);
            }
            RibbonAction::SetZoom(z) => {
                self.settings.zoom = z;
                self.persist_settings();
            }
            RibbonAction::InsertRupee { with_words } => self.insert_rupee_formatted(with_words),
            RibbonAction::InsertGstSummary => {
                let rupees: i64 = self.inr_amount_input.trim().replace(',', "").parse().unwrap_or(0);
                let gst = bharat_indic::GstBreakdown::compute(
                    rupees.saturating_mul(100),
                    self.gst_rate_pct,
                    self.gst_inter_state,
                );
                self.run_cmd("text.insert", json!({"text": gst.format_summary()}));
            }
            RibbonAction::InsertFyLabel => {
                let (_, month, year) = current_ymd();
                let fy = bharat_indic::financial_year_label(month, year);
                self.run_cmd("text.insert", json!({"text": fy}));
            }
            RibbonAction::InsertLocalizedDigits => {
                let localized = bharat_indic::localize_digits(
                    &self.inr_amount_input,
                    self.active_language().bcp47,
                );
                self.run_cmd("text.insert", json!({"text": localized}));
            }
            RibbonAction::NewTemplate { id, title } => {
                self.request_file_action(state::PendingFileAction::NewTemplate {
                    id: id.to_string(),
                    title: title.to_string(),
                });
            }
            RibbonAction::Command { id, params } => {
                let is_clip_out = matches!(id.as_str(), "edit.cut" | "edit.copy");
                self.run_cmd(&id, params);
                if is_clip_out && !self.session.clipboard_text.is_empty() {
                    ctx.copy_text(self.session.clipboard_text.clone());
                }
            }
        }
    }

    fn handle_pane_action(&mut self, ctx: &egui::Context, act: PaneAction) {
        match act {
            PaneAction::Command { id, params } => self.run_cmd(&id, params),
            PaneAction::JumpTo { pos, page_hint } => {
                if let Some(pg) = page_hint {
                    let first_block = self.session.layout().pages.get(pg).map(|p| p.first_block);
                    let target_pos = first_block
                        .map(|blk| self.session.doc.clamp(&wordcraft_doc::Pos::body(blk, 0)))
                        .unwrap_or(pos);
                    self.session.sel.anchor = target_pos.clone();
                    self.session.sel.focus = target_pos;
                    self.session.set_page_hint(pg);
                    let mut st = load_p2(ctx);
                    st.scroll_to_page = Some(pg);
                    save_p2(ctx, &st);
                    ctx.request_repaint();
                } else {
                    self.session.sel.anchor = pos.clone();
                    self.session.sel.focus = pos;
                }
                self.canvas_focused = true;
            }
            PaneAction::SelectRange { anchor, focus } => {
                self.session.sel.anchor = anchor;
                self.session.sel.focus = focus;
                self.canvas_focused = true;
            }
            PaneAction::ApplyStyle(style_id) => self.run_cmd("para.style", json!({"style": style_id})),
            PaneAction::PasteClip(idx) => self.run_cmd("edit.pasteClipboardItem", json!({"index": idx})),
            PaneAction::PasteAllClips => self.run_cmd("edit.pasteAllClipboard", json!({})),
            PaneAction::RemoveClip(idx) => self.run_cmd("edit.deleteClipboardItem", json!({"index": idx})),
            PaneAction::ClearClips => self.run_cmd("edit.clearClipboard", json!({})),
            PaneAction::NewComment(text) => self.run_cmd("review.newComment", json!({"text": text})),
            PaneAction::ReplyComment { id, text } => self.run_cmd("review.reply", json!({"id": id, "text": text})),
            PaneAction::ResolveComment { id, resolved } => self.run_cmd("review.resolveComment", json!({"id": id, "value": resolved})),
            PaneAction::DeleteComment(id) => self.run_cmd("review.deleteComment", json!({"id": id})),
            PaneAction::AcceptAllChanges => self.run_cmd("review.acceptAll", json!({})),
            PaneAction::RejectAllChanges => self.run_cmd("review.rejectAll", json!({})),
            PaneAction::ToggleTrackChanges => self.run_cmd("review.trackChanges", json!({})),
            PaneAction::OpenIndicTools => self.modal = ActiveModal::IndicTools,
            PaneAction::CloseLeft => self.panes.left_open = false,
            PaneAction::CloseRight => self.panes.right_open = false,
        }
    }

    fn handle_resize_edges(&self, ctx: &egui::Context) {
        if self.window_maximized || ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
            return;
        }
        // Never steal active drags (e.g. scrollbar thumb, zoom slider, or text selection).
        if ctx.egui_is_using_pointer() {
            return;
        }
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos())) else { return };
        let rect = ctx.content_rect();
        // Keep the resize strip tight so header buttons (inset 4px right, 14px left, y>=5..47)
        // and scrollbar tracks inside the edges remain directly clickable/draggable.
        let edge = 2.5;
        let top_edge = 3.0;
        let in_window_controls = pos.y > rect.min.y + top_edge
            && pos.y <= rect.min.y + 47.0
            && pos.x >= rect.max.x - 116.0
            && pos.x < rect.max.x - edge;
        if in_window_controls {
            return;
        }
        let left = pos.x <= rect.min.x + edge;
        let right = pos.x >= rect.max.x - edge;
        let top = pos.y <= rect.min.y + top_edge;
        let bottom = pos.y >= rect.max.y - edge;
        let (dir, cursor) = match (left, right, top, bottom) {
            (true, _, true, _) => (Some(egui::ResizeDirection::NorthWest), Some(egui::CursorIcon::ResizeNwSe)),
            (_, true, true, _) => (Some(egui::ResizeDirection::NorthEast), Some(egui::CursorIcon::ResizeNeSw)),
            (true, _, _, true) => (Some(egui::ResizeDirection::SouthWest), Some(egui::CursorIcon::ResizeNeSw)),
            (_, true, _, true) => (Some(egui::ResizeDirection::SouthEast), Some(egui::CursorIcon::ResizeNwSe)),
            (true, _, _, _) => (Some(egui::ResizeDirection::West), Some(egui::CursorIcon::ResizeHorizontal)),
            (_, true, _, _) => (Some(egui::ResizeDirection::East), Some(egui::CursorIcon::ResizeHorizontal)),
            (_, _, true, _) => (Some(egui::ResizeDirection::North), Some(egui::CursorIcon::ResizeVertical)),
            (_, _, _, true) => (Some(egui::ResizeDirection::South), Some(egui::CursorIcon::ResizeVertical)),
            _ => (None, None),
        };
        if let Some(c) = cursor {
            ctx.set_cursor_icon(c);
        }
        if let Some(d) = dir
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let events = ctx.input(|i| i.events.clone());
        let mods = ctx.input(|i| i.modifiers);
        let text_input_active = ctx.egui_wants_keyboard_input();

        // When Bharat Calc (or another suite app) is active, handle global Escape (topmost layer),
        // Tell Me (`Alt+Q`), and Gemini (`Ctrl+Shift+G`), leaving all other shortcuts to the app.
        if self.suite.active != suite::SuiteApp::Writer {
            for ev in events {
                if let egui::Event::Key { key, pressed: true, modifiers, .. } = ev {
                    if key == Key::Escape {
                        let mut p2_esc = load_p2(ctx);
                        if p2_esc.pending_discard.is_some() {
                            p2_esc.pending_discard = None;
                            save_p2(ctx, &p2_esc);
                        } else if self.modal != ActiveModal::None {
                            self.modal = ActiveModal::None;
                            self.keytips_active = false;
                        } else if self.dialogs.kind != DialogKind::None {
                            self.dialogs.kind = DialogKind::None;
                        } else if self.keytips_active {
                            self.keytips_active = false;
                        }
                    } else if modifiers.alt && !modifiers.ctrl && !modifiers.command && key == Key::Q {
                        self.modal = ActiveModal::SearchPalette;
                        self.search_focus = true;
                        self.keytips_active = false;
                    } else if (modifiers.command || modifiers.ctrl) && modifiers.shift && key == Key::G {
                        self.gemini.open = !self.gemini.open;
                        if self.gemini.open {
                            self.panes.right_open = false;
                        }
                    }
                }
            }
            return;
        }

        for ev in events {
            let typing_open = self.modal == ActiveModal::None
                && self.dialogs.kind == DialogKind::None
                && self.canvas_focused
                && !text_input_active;
            match ev {
                egui::Event::Text(text) if typing_open && !mods.ctrl && !mods.command && !mods.alt => {
                    self.run_cmd("text.insert", json!({"text": text}));
                }
                egui::Event::Ime(egui::ImeEvent::Commit(text)) if typing_open && !text.is_empty() => {
                    self.run_cmd("text.insert", json!({"text": text}));
                }
                egui::Event::Copy if typing_open => {
                    self.run_cmd("edit.copy", json!({}));
                    if !self.session.clipboard_text.is_empty() {
                        ctx.copy_text(self.session.clipboard_text.clone());
                    }
                }
                egui::Event::Cut if typing_open => {
                    self.run_cmd("edit.cut", json!({}));
                    if !self.session.clipboard_text.is_empty() {
                        ctx.copy_text(self.session.clipboard_text.clone());
                    }
                }
                egui::Event::Paste(text) if typing_open && !text.is_empty() => {
                    match ai_paste::paste_ai_smart(&mut self.session, &text) {
                        Ok(true) => {
                            self.revision_hint = self.revision_hint.wrapping_add(1);
                            self.status_msg = "Smart-pasted formatted AI Markdown".into();
                        }
                        Ok(false) => {
                            self.revision_hint = self.revision_hint.wrapping_add(1);
                        }
                        Err(_) => {
                            self.run_cmd("text.insert", json!({"text": text}));
                        }
                    }
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    if key == Key::Escape {
                        // Pop only the topmost open layer (discard modal → modal → dialog → keytips).
                        let mut p2_esc = load_p2(ctx);
                        if p2_esc.pending_discard.is_some() {
                            p2_esc.pending_discard = None;
                            save_p2(ctx, &p2_esc);
                        } else if self.modal != ActiveModal::None {
                            self.modal = ActiveModal::None;
                            self.keytips_active = false;
                        } else if self.dialogs.kind != DialogKind::None {
                            self.dialogs.kind = DialogKind::None;
                        } else if self.keytips_active {
                            self.keytips_active = false;
                        }
                        continue;
                    }
                    if key == Key::F7 && self.modal == ActiveModal::None {
                        if modifiers.shift {
                            self.run_cmd("review.thesaurus", json!({}));
                        } else {
                            self.run_cmd("review.spelling", json!({}));
                        }
                        continue;
                    }
                    if (key == Key::F8 || key == Key::F11) && modifiers.alt && self.modal == ActiveModal::None {
                        self.modal = ActiveModal::WriterMacros;
                        continue;
                    }
                    if key == Key::F3 && modifiers.shift && self.modal == ActiveModal::None {
                        self.run_cmd("format.changeCase", json!({}));
                        continue;
                    }
                    if key == Key::F10 && self.modal == ActiveModal::None {
                        self.keytips_active = !self.keytips_active;
                        continue;
                    }
                    if key == Key::F12 && self.modal == ActiveModal::None {
                        self.run_cmd("file.saveAs", json!({}));
                        continue;
                    }
                    if (modifiers.command || modifiers.ctrl) && modifiers.shift && key == Key::G {
                        self.gemini.open = !self.gemini.open;
                        if self.gemini.open {
                            self.panes.right_open = false;
                        }
                        continue;
                    }
                    if (modifiers.command || modifiers.ctrl) && key == Key::F1 {
                        self.settings.ribbon_collapsed = !self.settings.ribbon_collapsed;
                        self.settings.shell.display_mode = self.settings.shell.display_mode.toggle_collapsed();
                        self.persist_settings();
                        continue;
                    }
                    if (modifiers.command || modifiers.ctrl) && key == Key::F2 {
                        self.modal = ActiveModal::Backstage;
                        self.backstage.page = bharat_backstage::BackstagePage::Print;
                        continue;
                    }
                    // Alt+1..9 for QAT commands, Alt+F/H/N/G/P/S/M/R/W/L/I/Q for MS Office Tab KeyTips.
                    if modifiers.alt && !modifiers.ctrl && !modifiers.command && (!text_input_active || key == Key::Q) {
                        let digit = match key {
                            Key::Num1 => Some(1),
                            Key::Num2 => Some(2),
                            Key::Num3 => Some(3),
                            Key::Num4 => Some(4),
                            Key::Num5 => Some(5),
                            Key::Num6 => Some(6),
                            Key::Num7 => Some(7),
                            Key::Num8 => Some(8),
                            Key::Num9 => Some(9),
                            _ => None,
                        };
                        if let Some(d) = digit {
                            let qat: Vec<String> = self.ribbon.qat().into_iter().map(str::to_string).collect();
                            if let Some(cmd_id) = qat_command_for_alt_digit(&qat, d) {
                                self.run_cmd(cmd_id, json!({}));
                                continue;
                            }
                        }
                        let jump_tab = match key {
                            Key::F => {
                                self.modal = ActiveModal::Backstage;
                                self.backstage.page = bharat_backstage::BackstagePage::Home;
                                self.keytips_active = false;
                                None
                            }
                            Key::Q => {
                                self.modal = ActiveModal::SearchPalette;
                                self.search_focus = true;
                                self.keytips_active = false;
                                None
                            }
                            Key::H => Some("Home"),
                            Key::N => Some("Insert"),
                            Key::G => Some("Design"),
                            Key::P => Some("Layout"),
                            Key::S => Some("References"),
                            Key::M => Some("Mailings"),
                            Key::R => Some("Review"),
                            Key::W => Some("View"),
                            Key::L => Some("Developer"),
                            Key::I => Some("Indic"),
                            _ => None,
                        };
                        if let Some(tab) = jump_tab {
                            self.modal = ActiveModal::None;
                            self.active_tab = tab.into();
                            self.keytips_active = false;
                            continue;
                        }
                    }
                    // Honor user-remapped shortcuts from Customize Keyboard before built-ins.
                    if !text_input_active && !self.settings.shortcut_overrides.is_empty() && (modifiers.ctrl || modifiers.command || modifiers.alt) {
                        let mut parts = Vec::new();
                        if modifiers.ctrl || modifiers.command {
                            parts.push("Ctrl");
                        }
                        if modifiers.alt {
                            parts.push("Alt");
                        }
                        if modifiers.shift {
                            parts.push("Shift");
                        }
                        parts.push(key.name());
                        let chord = parts.join("+");
                        let matched = self
                            .settings
                            .shortcut_overrides
                            .iter()
                            .find(|(_, v)| v.eq_ignore_ascii_case(&chord))
                            .map(|(k, _)| k.clone());
                        if let Some(cmd_id) = matched {
                            self.run_cmd(&cmd_id, json!({}));
                            continue;
                        }
                    }
                    if (modifiers.command || modifiers.ctrl) && key == Key::H && !text_input_active {
                        self.dialogs.kind = DialogKind::FindReplace;
                        continue;
                    }
                    if (modifiers.command || modifiers.ctrl) && key == Key::D && !modifiers.alt && !text_input_active {
                        self.dialogs.kind = DialogKind::Font;
                        continue;
                    }
                    if (modifiers.command || modifiers.ctrl) && key == Key::P && !text_input_active {
                        self.modal = ActiveModal::Backstage;
                        self.backstage.page = bharat_backstage::BackstagePage::Print;
                        continue;
                    }
                    if (modifiers.command || modifiers.ctrl) && key == Key::F && !modifiers.alt && !text_input_active {
                        self.gemini.open = false;
                        self.panes.left_open = true;
                        self.panes.nav_tab = bharat_panes::NavSubTab::Results;
                        self.panes.focus_nav_search = true;
                        continue;
                    }
                    if (modifiers.command || modifiers.ctrl) && modifiers.alt && key == Key::M && !text_input_active {
                        self.gemini.open = false;
                        self.panes.open_right(RightPaneTab::Review);
                        continue;
                    }
                    if typing_open && (modifiers.command || modifiers.ctrl) && !modifiers.alt && !modifiers.shift {
                        match key {
                            Key::W => {
                                self.request_guarded_writer_action(ctx, PendingDiscardAction::WriterClose);
                                continue;
                            }
                            Key::N => {
                                self.request_guarded_writer_action(ctx, PendingDiscardAction::WriterNew);
                                continue;
                            }
                            Key::O => {
                                self.request_guarded_writer_action(ctx, PendingDiscardAction::WriterOpen);
                                continue;
                            }
                            _ => {}
                        }
                    }
                    if typing_open && (modifiers.command || modifiers.ctrl) && self.dispatch_chord(modifiers, key) {
                        continue;
                    }
                    if typing_open {
                        match key {
                            Key::Enter if modifiers.ctrl || modifiers.command => {
                                self.run_cmd("insert.pageBreak", json!({}))
                            }
                            Key::Enter => self.run_cmd("text.newParagraph", json!({})),
                            Key::Tab if modifiers.shift => self.run_cmd("text.backTab", json!({})),
                            Key::Tab => self.run_cmd("text.insert", json!({"text": "\t"})),
                            Key::Backspace => self.run_cmd("text.backspace", json!({})),
                            Key::Delete => self.run_cmd("text.delete", json!({})),
                            Key::ArrowLeft if modifiers.ctrl || modifiers.command => {
                                self.run_cmd("caret.wordLeft", json!({"extend": modifiers.shift}))
                            }
                            Key::ArrowRight if modifiers.ctrl || modifiers.command => {
                                self.run_cmd("caret.wordRight", json!({"extend": modifiers.shift}))
                            }
                            Key::ArrowLeft => self.run_cmd("caret.left", json!({"extend": modifiers.shift})),
                            Key::ArrowRight => self.run_cmd("caret.right", json!({"extend": modifiers.shift})),
                            Key::ArrowUp => self.run_cmd("caret.up", json!({"extend": modifiers.shift})),
                            Key::ArrowDown => self.run_cmd("caret.down", json!({"extend": modifiers.shift})),
                            Key::Home if modifiers.ctrl || modifiers.command => {
                                self.run_cmd("caret.docStart", json!({"extend": modifiers.shift}))
                            }
                            Key::End if modifiers.ctrl || modifiers.command => {
                                self.run_cmd("caret.docEnd", json!({"extend": modifiers.shift}))
                            }
                            Key::Home => self.run_cmd("caret.home", json!({"extend": modifiers.shift})),
                            Key::End => self.run_cmd("caret.end", json!({"extend": modifiers.shift})),
                            Key::PageUp => self.run_cmd("caret.pageUp", json!({"extend": modifiers.shift})),
                            Key::PageDown => self.run_cmd("caret.pageDown", json!({"extend": modifiers.shift})),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn dispatch_chord(&mut self, m: Modifiers, key: Key) -> bool {
        // Ctrl+Alt+... MS Word academic & heading shortcuts.
        if m.alt {
            let entry: Option<(&'static str, serde_json::Value)> = match key {
                Key::Num1 => Some(("para.style", json!({"style": "Heading 1"}))),
                Key::Num2 => Some(("para.style", json!({"style": "Heading 2"}))),
                Key::Num3 => Some(("para.style", json!({"style": "Heading 3"}))),
                Key::F => Some(("references.footnote", json!({}))),
                Key::D => Some(("references.endnote", json!({}))),
                Key::S => Some(("view.split", json!({}))),
                _ => None,
            };
            if let Some((id, params)) = entry {
                self.run_cmd(id, params);
                return true;
            }
            return false;
        }

        // Standard & Shift MS Word chords.
        let entry: Option<(&'static str, serde_json::Value)> = match (m.shift, key) {
            // File lifecycle (Ctrl+N/W/O handled with dirty-state guard in handle_shortcuts)
            (false, Key::S) => Some(("file.save", json!({}))),
            (true, Key::S) => Some(("file.saveAs", json!({}))),
            // Undo / Redo / Clipboard
            (false, Key::Z) => Some(("edit.undo", json!({}))),
            (false, Key::Y) | (true, Key::Z) => Some(("edit.redo", json!({}))),
            (false, Key::C) => Some(("edit.copy", json!({}))),
            (false, Key::X) => Some(("edit.cut", json!({}))),
            (false, Key::V) => Some(("edit.paste", json!({}))),
            (true, Key::V) => Some(("edit.pasteText", json!({}))),
            (true, Key::C) => Some(("edit.formatPainter", json!({}))),
            // Font formatting
            (false, Key::B) => Some(("format.bold", json!({}))),
            (false, Key::I) => Some(("format.italic", json!({}))),
            (false, Key::U) => Some(("format.underline", json!({}))),
            (false, Key::Space) => Some(("format.resetChar", json!({}))),
            (false, Key::Equals) => Some(("format.subscript", json!({}))),
            (true, Key::Equals) | (false, Key::Plus) => Some(("format.superscript", json!({}))),
            (true, Key::Period) | (false, Key::CloseBracket) => Some(("format.growFont1", json!({}))),
            (true, Key::Comma) | (false, Key::OpenBracket) => Some(("format.shrinkFont1", json!({}))),
            // Paragraph, alignment, lists, spacing & styles
            (false, Key::A) => Some(("select.all", json!({}))),
            (false, Key::L) => Some(("para.alignLeft", json!({}))),
            (false, Key::E) if !m.shift => Some(("para.alignCenter", json!({}))),
            (false, Key::R) => Some(("para.alignRight", json!({}))),
            (false, Key::J) => Some(("para.justify", json!({}))),
            (false, Key::M) => Some(("para.indent", json!({}))),
            (true, Key::M) => Some(("para.outdent", json!({}))),
            (true, Key::L) => Some(("para.bullets", json!({}))),
            (true, Key::Num8) => Some(("view.marks", json!({}))),
            (true, Key::N) => Some(("para.style", json!({"style": "Normal"}))),
            (false, Key::Num1) => Some(("para.lineSpacing", json!({"value": 1.0}))),
            (false, Key::Num2) => Some(("para.lineSpacing", json!({"value": 2.0}))),
            (false, Key::Num5) => Some(("para.lineSpacing", json!({"value": 1.5}))),
            // Insert & Review
            (false, Key::K) => Some(("insert.link", json!({}))),
            (true, Key::E) => Some(("review.trackChanges", json!({}))),
            _ => None,
        };
        if let Some((id, params)) = entry {
            self.run_cmd(id, params);
            true
        } else {
            false
        }
    }
}
