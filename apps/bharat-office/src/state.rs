//! Application state, persistence, ONLYOFFICE `x2t` engine configuration,
//! WordCraft `Session` / `RibbonLayout`, Indic language state, and page texture cache.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::collab::CollabState;
use crate::gemini::GeminiState;
use crate::mail_merge::MailMergeStudioState;
use crate::office_theme::{self, OfficeThemeSpec};
use crate::protected_view::{self, ProtectedViewState};
use crate::recovery::RecoveryState;
use crate::ref_dialogs::RefDialogsState;
use crate::suite::SuiteState;
use crate::writer_dialogs::WriterDialogsState;
use crate::writer_vba::WriterVbaState;
use bharat_backstage::BackstageState;
use bharat_design::BharatTheme;
use bharat_dialogs::DialogState;
use bharat_indic::{SCHEDULED_LANGUAGES, format_inr_paise, rupees_in_words, transliterate_hindi};
use bharat_panes::PaneState;
use bharat_shell::ShellState;
use bharat_templates::create_document;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wordcraft_engine::Session;
use wordcraft_engine::io::{self, oo};
use wordcraft_engine::ribbon::RibbonLayout;
use wordcraft_render::{RenderOptions, render_page};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub settings_version: u32,
    pub theme: BharatTheme,
    pub dark_page: bool,
    pub zoom: u32,
    pub engine_mode: String,
    pub x2t_path: Option<String>,
    pub ribbon_collapsed: bool,
    pub show_ruler: bool,
    pub language_index: usize,
    pub recent: Vec<String>,
    pub pinned_recent: Vec<String>,
    pub shell: ShellState,
    pub shortcut_overrides: BTreeMap<String, String>,
    pub ribbon_layout_json: Option<String>,
    pub gemini_api_key: String,
    pub gemini_model: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            settings_version: 4,
            theme: BharatTheme::ObsidianTiranga,
            dark_page: false,
            zoom: 110,
            engine_mode: "auto".into(),
            x2t_path: None,
            ribbon_collapsed: false,
            show_ruler: false,
            language_index: 0,
            recent: Vec::new(),
            pinned_recent: Vec::new(),
            shell: ShellState::default(),
            shortcut_overrides: BTreeMap::new(),
            ribbon_layout_json: None,
            gemini_api_key: String::new(),
            gemini_model: "gemini-2.5-flash".into(),
        }
    }
}

impl AppSettings {
    pub fn path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("bharat-office").join("settings.json"))
    }

    pub fn load() -> Self {
        let Some(p) = Self::path() else { return Self::default() };
        let mut s: Self = fs::read_to_string(p).ok().and_then(|raw| serde_json::from_str(&raw).ok()).unwrap_or_default();
        if s.settings_version < 4 {
            s.settings_version = 4;
            s.save();
        }
        s
    }

    pub fn save(&self) {
        let Some(p) = Self::path() else { return };
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(p, json);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    Backstage,
    SearchPalette,
    CustomizeRibbon,
    CustomizeShortcuts,
    ThemeStudio,
    IndicTools,
    MailMergeStudio,
    WriterMacros,
    CoAuthoring,
    AutoCorrect,
    ManageSources,
    CompareDocs,
    PhoneticGuide,
    EncryptDoc,
    InsertCaption,
    CrossReference,
    MarkIndexEntry,
    MarkAuthority,
    NotesInspector,
    RefSub(crate::ref_subdialogs::RefSubModal),
    WriterSub(crate::writer_subdialogs::WriterSubModal),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingFileAction {
    NewTemplate { id: String, title: String },
    OpenDialog,
    OpenPath(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageCacheKey {
    pub doc_epoch: u64,
    pub revision_hint: u64,
    pub page_idx: usize,
    pub zoom_key: u32,
    pub dark_page: bool,
    pub marks: bool,
    pub markup: bool,
    pub proofing: bool,
    pub hide_ink: bool,
}

pub struct CachedPage {
    pub key: PageCacheKey,
    pub size_pt: egui::Vec2,
    pub texture: TextureHandle,
}

pub struct BharatApp {
    pub session: Session,
    pub settings: AppSettings,
    pub ribbon: RibbonLayout,
    pub active_tab: String,
    pub modal: ActiveModal,
    pub backstage: BackstageState,
    pub status_msg: String,
    pub search_query: String,
    pub search_focus: bool,
    pub shortcut_filter: String,
    pub shortcut_draft: BTreeMap<String, String>,
    pub new_tab_name: String,
    pub new_group_name: String,
    pub selected_cmd_for_ribbon: String,
    pub keytips_active: bool,
    pub page_cache: Vec<CachedPage>,
    pub visible_page_range: (usize, usize),
    pub canvas_focused: bool,
    pub doc_epoch: u64,
    pub revision_hint: u64,
    // Indic tool scratch fields
    pub translit_input: String,
    pub inr_amount_input: String,
    pub gst_rate_pct: u8,
    pub gst_inter_state: bool,
    pub dialogs: DialogState,
    pub panes: PaneState,
    pub show_margin_guides: bool,
    pub window_maximized: bool,
    pub was_in_table: bool,
    pub last_ctx_tab: Option<&'static str>,
    pub pre_ctx_tab: String,
    pub proof_cache_key: (u64, u64, bool),
    pub proof_cache: Vec<bharat_canvas::ProofSquiggle>,
    pub gemini: GeminiState,
    pub recovery: RecoveryState,
    pub suite: SuiteState,
    pub mail_merge: MailMergeStudioState,
    pub writer_vba: WriterVbaState,
    pub writer_dialogs: WriterDialogsState,
    pub ref_dialogs: RefDialogsState,
    pub ref_sub: crate::ref_subdialogs::RefSubDialogsState,
    pub writer_sub: crate::writer_subdialogs::WriterSubDialogsState,
    pub writer_w1: crate::writer_w1_modals::WriterW1State,
    pub smartart_studio: crate::smartart_ui::SmartArtStudioState,
    pub slides_agent: crate::officecli_bridge::SlidesAgentState,
    pub protected_view: ProtectedViewState,
    pub last_calc_pv_path: Option<PathBuf>,
    pub last_slides_pv_path: Option<PathBuf>,
    pub collab: CollabState,
    pub pending_file_action: Option<PendingFileAction>,
}

impl BharatApp {
    pub fn new(initial_file: Option<PathBuf>) -> Self {
        let settings = AppSettings::load();
        if let Some(mode) = oo::ProcessingEngine::from_code(&settings.engine_mode) {
            oo::configure(oo::OoSettings {
                mode,
                x2t_path: settings.x2t_path.as_deref().filter(|s| !s.is_empty()).map(PathBuf::from),
                font_dir: None,
            });
        }

        let mut ribbon = RibbonLayout::default();
        if let Some(raw) = &settings.ribbon_layout_json
            && let Ok(val) = serde_json::from_str::<Value>(raw)
        {
            ribbon = RibbonLayout::from_value(&val);
        }

        // Open directly to a clean blank A4 page (just like Microsoft Word).
        let doc = create_document("blank");

        let mut session = Session::new(doc);
        ribbon.retain_known(&session.registry);
        session.ribbon = ribbon.clone();

        let mut app = Self {
            session,
            settings,
            ribbon,
            active_tab: "Home".into(),
            modal: ActiveModal::None,
            backstage: BackstageState::default(),
            status_msg: "Ready · Jai Hind".into(),
            search_query: String::new(),
            search_focus: false,
            shortcut_filter: String::new(),
            shortcut_draft: BTreeMap::new(),
            new_tab_name: String::new(),
            new_group_name: "My Tools".into(),
            selected_cmd_for_ribbon: "format.bold".into(),
            keytips_active: false,
            page_cache: Vec::new(),
            visible_page_range: (0, 3),
            canvas_focused: true,
            doc_epoch: 1,
            revision_hint: 0,
            translit_input: "namaste bharat".into(),
            inr_amount_input: "125400".into(),
            gst_rate_pct: 18,
            gst_inter_state: false,
            dialogs: DialogState::default(),
            panes: PaneState::default(),
            show_margin_guides: false,
            window_maximized: false,
            was_in_table: false,
            last_ctx_tab: None,
            pre_ctx_tab: "Home".into(),
            proof_cache_key: (0, 0, false),
            proof_cache: Vec::new(),
            gemini: GeminiState::default(),
            recovery: RecoveryState::default(),
            suite: SuiteState::default(),
            mail_merge: MailMergeStudioState::default(),
            writer_vba: WriterVbaState::default(),
            writer_dialogs: WriterDialogsState::default(),
            ref_dialogs: RefDialogsState::default(),
            ref_sub: crate::ref_subdialogs::RefSubDialogsState::default(),
            writer_sub: crate::writer_subdialogs::WriterSubDialogsState::default(),
            writer_w1: crate::writer_w1_modals::WriterW1State::default(),
            smartart_studio: crate::smartart_ui::SmartArtStudioState::default(),
            slides_agent: crate::officecli_bridge::SlidesAgentState::default(),
            protected_view: ProtectedViewState::default(),
            last_calc_pv_path: None,
            last_slides_pv_path: None,
            collab: CollabState::default(),
            pending_file_action: None,
        };

        if let Some(path) = initial_file {
            app.open_path(&path);
        }
        app
    }

    pub fn active_language(&self) -> &'static bharat_indic::IndicLanguage {
        let idx = self.settings.language_index.min(SCHEDULED_LANGUAGES.len().saturating_sub(1));
        &SCHEDULED_LANGUAGES[idx]
    }

    pub fn persist_settings(&mut self) {
        self.settings.engine_mode = oo::mode().code().to_string();
        if let Ok(json) = serde_json::to_string(&self.ribbon) {
            self.settings.ribbon_layout_json = Some(json);
        }
        self.session.ribbon = self.ribbon.clone();
        self.settings.save();
    }

    pub fn switch_to_doc(&mut self, id: u64) {
        match self.session.switch_document(id) {
            Ok(()) => {
                self.doc_epoch = self.doc_epoch.wrapping_add(1);
                self.revision_hint = self.revision_hint.wrapping_add(1);
                self.page_cache.clear();
                let title = self
                    .session
                    .documents()
                    .into_iter()
                    .find(|d| d.active)
                    .map(|d| d.title)
                    .unwrap_or_else(|| "Document".into());
                self.status_msg = format!("Switched to {title}");
            }
            Err(e) => self.status_msg = format!("{e}"),
        }
    }

    pub fn close_doc(&mut self, id: u64) {
        match self.session.run("file.close", &json!({"id": id})) {
            Ok(_) => {
                self.doc_epoch = self.doc_epoch.wrapping_add(1);
                self.revision_hint = self.revision_hint.wrapping_add(1);
                self.page_cache.clear();
                self.status_msg = "Closed document".into();
            }
            Err(e) => self.status_msg = format!("{e}"),
        }
    }

    pub fn run_cmd(&mut self, id: &str, params: Value) {
        match id {
            "file.new" => {
                self.request_file_action(PendingFileAction::NewTemplate {
                    id: "blank".into(),
                    title: "Blank Document".into(),
                });
                return;
            }
            "file.open" => {
                self.request_file_action(PendingFileAction::OpenDialog);
                return;
            }
            "file.save" => return self.save_current(false),
            "file.saveAs" => return self.save_current(true),
            "file.exportPdf" => return self.export_pdf_dialog(),
            "tools.customizeRibbon" => {
                self.modal = ActiveModal::CustomizeRibbon;
                return;
            }
            "tools.customizeKeyboard" => {
                self.modal = ActiveModal::CustomizeShortcuts;
                return;
            }
            "tools.indic" => {
                self.modal = ActiveModal::IndicTools;
                return;
            }
            "tools.search" => {
                self.modal = ActiveModal::SearchPalette;
                self.search_focus = true;
                return;
            }
            "tools.share" => {
                self.modal = ActiveModal::CoAuthoring;
                return;
            }
            "tools.macros" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::WriterMacros;
                return;
            }
            "tools.autocorrect" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::AutoCorrect;
                return;
            }
            "references.sources" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::ManageSources;
                return;
            }
            "review.compare" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.writer_dialogs.cmp_combine = false;
                self.modal = ActiveModal::CompareDocs;
                return;
            }
            "review.combine" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.writer_dialogs.cmp_combine = true;
                self.modal = ActiveModal::CompareDocs;
                return;
            }
            "file.encrypt" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::EncryptDoc;
                return;
            }
            "design.pageBorders" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.writer_sub.bs_tab = 1;
                self.modal = ActiveModal::WriterSub(crate::writer_subdialogs::WriterSubModal::BordersAndShading);
                return;
            }
            "para.borders" | "para.shading" | "table.borders" | "table.shading"
                if params.as_object().is_none_or(|o| o.is_empty()) =>
            {
                self.writer_sub.bs_tab = if id.ends_with("shading") { 2 } else { 0 };
                self.modal = ActiveModal::WriterSub(crate::writer_subdialogs::WriterSubModal::BordersAndShading);
                return;
            }
            "design.watermark" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::WriterSub(crate::writer_subdialogs::WriterSubModal::CustomWatermark);
                return;
            }
            "insert.dropCap" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::WriterSub(crate::writer_subdialogs::WriterSubModal::DropCap);
                return;
            }
            "layout.columns" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::WriterSub(crate::writer_subdialogs::WriterSubModal::Columns);
                return;
            }
            "mailings.envelopes" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.writer_sub.el_tab = 0;
                self.modal = ActiveModal::WriterSub(crate::writer_subdialogs::WriterSubModal::EnvelopesLabels);
                return;
            }
            "mailings.labels" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.writer_sub.el_tab = 1;
                self.modal = ActiveModal::WriterSub(crate::writer_subdialogs::WriterSubModal::EnvelopesLabels);
                return;
            }
            "references.toc"
                if params.get("dialog").and_then(Value::as_bool) == Some(true) =>
            {
                self.modal = ActiveModal::RefSub(crate::ref_subdialogs::RefSubModal::TableOfContents);
                return;
            }
            "references.updateToc"
                if params.get("dialog").and_then(Value::as_bool) == Some(true) =>
            {
                self.modal = ActiveModal::RefSub(crate::ref_subdialogs::RefSubModal::UpdateTocChoice);
                return;
            }
            "references.tableOfFigures"
                if params.get("dialog").and_then(Value::as_bool) == Some(true)
                    || params.as_object().is_none_or(|o| o.is_empty()) =>
            {
                self.modal = ActiveModal::RefSub(crate::ref_subdialogs::RefSubModal::TableOfFigures);
                return;
            }
            "references.index"
                if params.get("dialog").and_then(Value::as_bool) == Some(true)
                    || params.as_object().is_none_or(|o| o.is_empty()) =>
            {
                self.modal = ActiveModal::RefSub(crate::ref_subdialogs::RefSubModal::InsertIndex);
                return;
            }
            "references.tableOfAuthorities"
                if params.get("dialog").and_then(Value::as_bool) == Some(true)
                    || params.as_object().is_none_or(|o| o.is_empty()) =>
            {
                self.modal = ActiveModal::RefSub(crate::ref_subdialogs::RefSubModal::TableOfAuthorities);
                return;
            }
            "review.translate" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::IndicTools;
                return;
            }
            "references.citation" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::ManageSources;
                return;
            }
            "references.caption" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::InsertCaption;
                return;
            }
            "insert.crossReference" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::CrossReference;
                return;
            }
            "references.markEntry" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::MarkIndexEntry;
                return;
            }
            "references.markCitation" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::MarkAuthority;
                return;
            }
            "references.notes" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::NotesInspector;
                return;
            }
            "mailings.recipients" | "mailings.editRecipients"
                if params.as_object().is_none_or(|o| !o.contains_key("csv") && !o.contains_key("path") && !o.contains_key("rows")) =>
            {
                self.modal = ActiveModal::MailMergeStudio;
                return;
            }
            "ui.theme.next" => {
                self.settings.theme = self.settings.theme.next();
                self.status_msg = format!("Theme: {}", self.settings.theme.label());
                self.persist_settings();
                return;
            }
            "view.darkMode" => {
                self.settings.dark_page = !self.settings.dark_page;
                self.page_cache.clear();
                self.status_msg = if self.settings.dark_page { "Dark page on".into() } else { "Dark page off".into() };
                self.persist_settings();
                return;
            }
            "tools.processingEngine" => {
                let next = oo::mode().next();
                oo::set_mode(next);
                self.status_msg = format!("Engine mode: {}", next.label());
                self.persist_settings();
                return;
            }
            "review.restrict" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::WriterSub(crate::writer_subdialogs::WriterSubModal::RestrictEditing);
                return;
            }
            "mailings.insertField" | "mailings.findRecipient" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.modal = ActiveModal::MailMergeStudio;
                return;
            }
            "insert.smartArt" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.smartart_studio = crate::smartart_ui::SmartArtStudioState {
                    open: true,
                    for_writer: true,
                    editing_slide_el: None,
                    ..Default::default()
                };
                return;
            }
            "insert.link"
                if params.as_object().is_none_or(|o| {
                    !o.contains_key("url")
                        && !o.contains_key("top")
                        && !o.contains_key("bookmark")
                        && !o.contains_key("heading")
                }) =>
            {
                self.writer_w1.open_hyperlink(&mut self.session);
                return;
            }
            "chart.editData" if params.as_object().is_none_or(|o| o.is_empty()) => {
                if let Err(msg) = self.writer_w1.open_chart_data(&self.session) {
                    self.status_msg = msg;
                }
                return;
            }
            "view.switchWindows"
                if params.as_object().is_none_or(|o| !o.contains_key("id") && !o.contains_key("window")) =>
            {
                self.writer_w1.switch_windows_open = true;
                return;
            }
            "view.zoom" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.writer_w1.open_zoom(self.settings.zoom);
                return;
            }
            "view.split" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.writer_w1.split_view_active = !self.writer_w1.split_view_active;
                self.status_msg = if self.writer_w1.split_view_active {
                    "Split View opened".into()
                } else {
                    "Split View removed".into()
                };
                return;
            }
            "insert.bookmark" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.writer_w1.open_bookmark(&self.session);
                return;
            }
            "developer.properties" if params.as_object().is_none_or(|o| o.is_empty()) => {
                if let Err(msg) = self.writer_w1.open_control_props(&mut self.session) {
                    self.status_msg = msg;
                }
                return;
            }
            "mailings.matchFields" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.writer_w1.open_match_fields(&mut self.session);
                return;
            }
            "review.spelling" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.writer_w1.open_spelling(&mut self.session);
                return;
            }
            "review.thesaurus" if params.as_object().is_none_or(|o| o.is_empty()) => {
                self.writer_w1.open_thesaurus(&mut self.session);
                return;
            }
            _ => {}
        }

        match self.session.run(id, &params) {
            Ok(val) => {
                self.revision_hint = self.revision_hint.wrapping_add(1);
                if id == "tools.processingEngineStatus" {
                    let mode = val.get("mode").and_then(Value::as_str).unwrap_or("?");
                    let avail = val.get("available").and_then(Value::as_bool).unwrap_or(false);
                    let by = val.get("lastLoadedBy").and_then(Value::as_str).unwrap_or("native");
                    self.status_msg = format!(
                        "Engine: {mode} · x2t {} · last loaded by {by}",
                        if avail { "available" } else { "missing" }
                    );
                } else if id == "edit.undoHistory" {
                    let depth = val.get("depth").and_then(Value::as_u64).unwrap_or(0);
                    let redo = val.get("redo").and_then(Value::as_u64).unwrap_or(0);
                    self.status_msg = format!("History: {depth} undo step(s), {redo} redo step(s)");
                } else if id == "mailings.checkErrors" {
                    let ok = val.get("ok").and_then(Value::as_bool).unwrap_or(false);
                    let recs = val.get("records").and_then(Value::as_u64).unwrap_or(0);
                    let unk = val.get("unknownFields").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
                    self.status_msg = if ok {
                        format!("Mail Merge OK — {recs} record(s), 0 unknown fields")
                    } else {
                        format!("Mail Merge: {unk} unknown field(s) across {recs} record(s)")
                    };
                } else if id == "mailings.matchFields" {
                    let count = val.get("fields").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
                    self.status_msg = format!("Mail Merge: {count} matched recipient field(s)");
                } else if id == "arrange.selectionPane" {
                    let count = self.writer_w1.load_selection_pane(&val);
                    self.status_msg = format!("Selection Pane: {count} object(s) in document");
                } else if id == "review.spelling" {
                    if val.get("done").and_then(Value::as_bool) == Some(true) {
                        self.status_msg = "Spelling & grammar check is complete — no issues found.".into();
                    } else if let Some(word) = val.get("text").and_then(Value::as_str) {
                        let sugg = val
                            .get("suggestions")
                            .and_then(Value::as_array)
                            .and_then(|a| a.first())
                            .and_then(Value::as_str);
                        self.status_msg = match sugg {
                            Some(s) => format!("Proofing: \"{word}\" → try \"{s}\" (right-click word for more)"),
                            None => format!("Proofing: check \"{word}\" (right-click word for options)"),
                        };
                    } else {
                        self.status_msg = "Spelling & Grammar".into();
                    }
                } else if id == "review.thesaurus" {
                    if let Some(word) = val.get("word").and_then(Value::as_str) {
                        let syns: Vec<&str> = val
                            .get("synonyms")
                            .and_then(Value::as_array)
                            .map(|a| a.iter().filter_map(Value::as_str).take(4).collect())
                            .unwrap_or_default();
                        self.status_msg = if syns.is_empty() {
                            format!("Thesaurus: no synonyms for \"{word}\"")
                        } else {
                            format!("Synonyms for \"{word}\": {}", syns.join(", "))
                        };
                    } else {
                        self.status_msg = "Thesaurus".into();
                    }
                } else if let Some(spec) = self.session.registry.get(id) {
                    self.status_msg = spec.label.to_string();
                }
            }
            Err(e) => self.status_msg = format!("{e}"),
        }
    }

    pub fn insert_rupee_formatted(&mut self, with_words: bool) {
        let rupees: u64 = self.inr_amount_input.trim().replace(',', "").parse().unwrap_or(0);
        let formatted = format_inr_paise((rupees as i64).saturating_mul(100));
        let text = if with_words {
            format!("{formatted} ({})", rupees_in_words(rupees))
        } else {
            formatted
        };
        self.run_cmd("text.insert", json!({"text": text}));
    }

    pub fn insert_transliterated_hindi(&mut self) {
        let out = transliterate_hindi(&self.translit_input);
        self.run_cmd("text.insert", json!({"text": out}));
    }

    /// Queue a Writer file-replacement action behind the unsaved-changes prompt when dirty.
    /// Returns `true` if queued into `self.pending_file_action`, or `false` if executed now.
    pub fn request_file_action(&mut self, action: PendingFileAction) -> bool {
        if self.session.dirty {
            self.pending_file_action = Some(action);
            true
        } else {
            self.execute_file_action(action);
            false
        }
    }

    /// Execute a Writer file-replacement action immediately (after any unsaved-changes prompt).
    pub fn execute_file_action(&mut self, action: PendingFileAction) {
        match action {
            PendingFileAction::NewTemplate { id, title } => self.new_from_template(&id, &title),
            PendingFileAction::OpenDialog => self.open_dialog(),
            PendingFileAction::OpenPath(path) => self.open_path(&path),
        }
    }

    pub fn new_from_template(&mut self, template_id: &str, title: &str) {
        let doc = create_document(template_id);
        let mut session = Session::new(doc);
        session.ribbon = self.ribbon.clone();
        self.session = session;
        self.doc_epoch = self.doc_epoch.wrapping_add(1);
        self.revision_hint = 0;
        self.page_cache.clear();
        self.visible_page_range = (0, 3);
        self.proof_cache_key = (0, 0, false);
        self.proof_cache.clear();
        self.last_ctx_tab = None;
        self.modal = ActiveModal::None;
        self.canvas_focused = true;
        self.status_msg = format!("Created {title}");
    }

    pub fn open_dialog(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("Documents", &["docx", "doc", "odt", "rtf", "md", "txt", "html", "hwp", "hwpx", "json"])
            .pick_file();
        if let Some(path) = picked {
            self.open_path(&path);
        }
    }

    pub fn apply_office_theme(&mut self, spec: &OfficeThemeSpec) {
        if !spec.heading_font.trim().is_empty() {
            let body = if spec.body_font.trim().is_empty() {
                spec.heading_font.as_str()
            } else {
                spec.body_font.as_str()
            };
            self.run_cmd(
                "design.themeFonts",
                json!({"heading": spec.heading_font, "body": body}),
            );
        }
        let bg = spec.bg_hex.trim().trim_start_matches('#');
        if bg.len() == 6 {
            self.run_cmd("design.pageColor", json!({"color": bg}));
        }
        for (i, hex) in spec.accents.iter().enumerate() {
            if let Some(rgb) = wordcraft_doc::Rgb::parse(hex.trim().trim_start_matches('#'))
                && let Some(slot) = self.session.doc.settings.theme_colors.get_mut(4 + i)
            {
                *slot = rgb;
            }
        }
        if let Some(accent) = wordcraft_doc::Rgb::parse(spec.accent_hex.trim().trim_start_matches('#')) {
            if let Some(slot) = self.session.doc.settings.theme_colors.get_mut(4) {
                *slot = accent;
            }
            for st in &mut std::sync::Arc::make_mut(&mut self.session.doc.styles).styles {
                if st.id.starts_with("Heading") && st.id.len() == 8 && st.id.as_bytes().get(7).is_some_and(|d| *d <= b'5')
                    || st.id == "IntenseQuote"
                    || st.id == "IntenseEmphasis"
                    || st.id == "IntenseReference"
                {
                    st.chr.color = Some(wordcraft_doc::TextColor::Rgb(accent));
                    if let Some(b) = st.para.borders.as_mut() {
                        for e in [&mut b.top, &mut b.bottom].into_iter().flatten() {
                            e.color = Some(accent);
                        }
                    }
                }
            }
        }
        self.session.relayout();
        self.revision_hint = self.revision_hint.wrapping_add(1);
        // Also propagate the imported .thmx background & accent to Bharat Slides master.
        let footer = self.suite.slides.deck.master_footer.clone();
        self.suite
            .slides
            .deck
            .apply_master(&spec.bg_hex, &spec.accent_hex, &footer);
        self.suite.slides.dirty = true;
        self.status_msg = format!("Applied Office theme \"{}\" across Writer & Slides", spec.name);
    }

    pub fn current_office_theme(&self) -> OfficeThemeSpec {
        let mut spec = OfficeThemeSpec::default();
        spec.name = self.settings.theme.label().to_string();
        if !self.session.doc.settings.major_font.trim().is_empty() {
            spec.heading_font = self.session.doc.settings.major_font.clone();
        }
        if !self.session.doc.settings.minor_font.trim().is_empty() {
            spec.body_font = self.session.doc.settings.minor_font.clone();
        }
        if let Some(bg) = self.session.doc.settings.page_color {
            spec.bg_hex = format!("#{:02X}{:02X}{:02X}", bg.0, bg.1, bg.2);
        }
        if let Some(c) = self.session.doc.settings.theme_colors.get(4) {
            spec.accent_hex = format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2);
        }
        for i in 0..6 {
            if let Some(c) = self.session.doc.settings.theme_colors.get(4 + i) {
                spec.accents[i] = format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2);
            }
        }
        spec
    }

    pub fn open_path(&mut self, path: &Path) {
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("thmx"))
        {
            match fs::read(path).map_err(|e| format!("Read error: {e}")).and_then(|b| office_theme::import_thmx_bytes(&b)) {
                Ok(spec) => self.apply_office_theme(&spec),
                Err(e) => self.status_msg = format!("Couldn't import theme: {e}"),
            }
            return;
        }
        match fs::read(path) {
            Ok(bytes) => {
                let name = path.to_string_lossy().to_string();
                match io::open_bytes(&name, &bytes) {
                    Ok(doc) => {
                        let mut session = Session::new(doc);
                        session.path = Some(path.to_path_buf());
                        session.ribbon = self.ribbon.clone();
                        self.session = session;
                        self.doc_epoch = self.doc_epoch.wrapping_add(1);
                        self.revision_hint = 0;
                        self.page_cache.clear();
                        self.visible_page_range = (0, 3);
                        self.proof_cache_key = (0, 0, false);
                        self.proof_cache.clear();
                        self.last_ctx_tab = None;
                        self.push_recent(&name);
                        self.modal = ActiveModal::None;
                        self.canvas_focused = true;
                        if let Some(origin) = protected_view::detect_untrusted_source(path) {
                            self.protected_view.enter(path, origin);
                        } else {
                            self.protected_view.clear();
                        }
                        let by = oo::last_loaded_by().label();
                        self.status_msg = format!("Opened {} ({by})", path.file_name().unwrap_or_default().to_string_lossy());
                    }
                    Err(e) => self.status_msg = format!("Couldn't open file: {e}"),
                }
            }
            Err(e) => self.status_msg = format!("Read error: {e}"),
        }
    }

    pub fn save_current(&mut self, force_dialog: bool) {
        let target = if force_dialog || self.session.path.is_none() {
            rfd::FileDialog::new()
                .set_file_name("Document.docx")
                .add_filter("Word Document", &["docx"])
                .add_filter("OpenDocument Text", &["odt"])
                .add_filter("Rich Text Format", &["rtf"])
                .add_filter("Markdown", &["md"])
                .add_filter("Plain Text", &["txt"])
                .save_file()
        } else {
            self.session.path.clone()
        };
        let Some(path) = target else { return };
        let name = path.to_string_lossy().to_string();
        match io::save_bytes(&name, &self.session.doc) {
            Ok(bytes) => match fs::write(&path, bytes) {
                Ok(()) => {
                    self.session.path = Some(path.clone());
                    self.session.dirty = false;
                    self.recovery.clear_active(Some(&path));
                    self.push_recent(&name);
                    self.status_msg = format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy());
                }
                Err(e) => self.status_msg = format!("Save failed: {e}"),
            },
            Err(e) => self.status_msg = format!("Export error: {e}"),
        }
    }

    pub fn export_pdf_dialog(&mut self) {
        let target = rfd::FileDialog::new()
            .set_file_name("Document.pdf")
            .add_filter("PDF Document", &["pdf"])
            .save_file();
        let Some(path) = target else { return };
        let name = path.to_string_lossy().to_string();
        match io::save_bytes(&name, &self.session.doc) {
            Ok(bytes) => match fs::write(&path, bytes) {
                Ok(()) => self.status_msg = format!("Exported PDF: {}", path.file_name().unwrap_or_default().to_string_lossy()),
                Err(e) => self.status_msg = format!("PDF write failed: {e}"),
            },
            Err(e) => self.status_msg = format!("PDF export error: {e}"),
        }
    }

    pub fn push_recent(&mut self, path: &str) {
        self.settings.recent.retain(|r| r != path);
        self.settings.recent.insert(0, path.to_string());
        self.settings.recent.truncate(12);
        self.persist_settings();
    }

    pub fn shortcut_for(&self, cmd_id: &str) -> String {
        if let Some(custom) = self.settings.shortcut_overrides.get(cmd_id) {
            return custom.clone();
        }
        self.session
            .registry
            .get(cmd_id)
            .map(|s| s.shortcut.split(" / ").next().unwrap_or("").replace("Mod", "Ctrl"))
            .unwrap_or_default()
    }

    pub fn document_title(&self) -> String {
        let stem = self
            .session
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Document1".into());
        if self.session.dirty { format!("{stem}  •  Unsaved") } else { stem }
    }

    pub fn invalidate_proof_cache(&mut self) {
        self.proof_cache_key = (0, 0, false);
        self.revision_hint = self.revision_hint.wrapping_add(1);
        self.page_cache.clear();
    }

    pub fn refresh_proof_cache(&mut self) {
        let key = (self.doc_epoch, self.revision_hint, self.session.view.proofing);
        if self.proof_cache_key == key {
            return;
        }
        self.proof_cache_key = key;
        self.proof_cache.clear();
        if !self.session.view.proofing {
            return;
        }
        if let Ok(Value::Array(items)) = self.session.run("review.issues", &json!({})) {
            for item in items {
                let (Some(start_v), Some(end_v)) = (item.get("start"), item.get("end")) else { continue };
                let (Some(start), Some(end)) = (wordcraft_engine::cmd::parse_pos(start_v), wordcraft_engine::cmd::parse_pos(end_v)) else {
                    continue;
                };
                let word = item.get("text").and_then(Value::as_str).unwrap_or("").to_string();
                let is_grammar = item.get("kind").and_then(Value::as_str) == Some("grammar");
                let message = item.get("message").and_then(Value::as_str).unwrap_or("").to_string();
                let suggestions = item
                    .get("suggestions")
                    .and_then(Value::as_array)
                    .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default();
                self.proof_cache.push(bharat_canvas::ProofSquiggle { start, end, word, is_grammar, message, suggestions });
            }
        }
    }

    /// Virtualized page texture loader: computes exact page sizes for all N pages
    /// (including 300+ page books) while rasterizing ONLY pages inside `visible_page_range`
    /// plus keeping an LRU cap of 24 cached textures in GPU memory.
    pub fn ensure_visible_page_textures(&mut self, ctx: &Context) -> Vec<(egui::Vec2, Option<TextureHandle>)> {
        const MAX_CACHE: usize = 24;
        let scale = (self.settings.zoom as f32 / 100.0 * ctx.pixels_per_point()).clamp(0.75, 2.5);
        let zoom_key = (scale * 100.0).round() as u32;
        let layout = self.session.layout();
        let page_count = layout.pages.len();
        let dark_page = self.settings.dark_page;
        let marks = self.session.view.marks;
        let markup = self.session.view.show_markup;
        let proofing = self.session.view.proofing;
        let hide_ink = self.session.view.hide_ink;
        let display = wordcraft_layout::display::DisplayOptions {
            marks,
            markup,
            hide_ink,
            placeholders: true,
            ..Default::default()
        };
        let opts = RenderOptions {
            display,
            paper: wordcraft_doc::Rgb(0xFF, 0xFF, 0xFF),
            dark: dark_page,
            dark_paper: wordcraft_render::DARK_PAPER,
            ..Default::default()
        };

        let (vis_start, vis_end) = self.visible_page_range;
        let mut out = Vec::with_capacity(page_count);
        let mut touched_keys = Vec::new();
        let mut rendered_any = false;

        for (idx, page) in layout.pages.iter().enumerate() {
            let size_pt = egui::vec2(page.w, page.h) * (self.settings.zoom as f32 / 100.0);
            let key = PageCacheKey {
                doc_epoch: self.doc_epoch,
                revision_hint: self.revision_hint,
                page_idx: idx,
                zoom_key,
                dark_page,
                marks,
                markup,
                proofing,
                hide_ink,
            };
            if let Some(hit) = self.page_cache.iter().find(|c| c.key == key) {
                out.push((size_pt, Some(hit.texture.clone())));
                touched_keys.push(key);
                continue;
            }
            if idx < vis_start || idx > vis_end {
                out.push((size_pt, None));
                continue;
            }
            // Limit new rasterizations per frame on huge jumps so UI stays responsive.
            let rendered = render_page(&self.session.doc, page, scale, &opts);
            let rgba = rendered.to_straight();
            let img = ColorImage::from_rgba_unmultiplied([rendered.width as usize, rendered.height as usize], &rgba);
            let tex = ctx.load_texture(format!("bo-page-{idx}-{zoom_key}"), img, TextureOptions::LINEAR);
            out.push((size_pt, Some(tex.clone())));
            self.page_cache.push(CachedPage { key, size_pt, texture: tex });
            touched_keys.push(key);
            rendered_any = true;
        }
        // Keep cache bounded to MAX_CACHE pages while preserving currently visible pages.
        if self.page_cache.len() > MAX_CACHE {
            self.page_cache.retain(|c| touched_keys.contains(&c.key));
            if self.page_cache.len() > MAX_CACHE {
                let drop_n = self.page_cache.len() - MAX_CACHE;
                self.page_cache.drain(0..drop_n);
            }
        }
        if rendered_any {
            ctx.request_repaint();
        }
        out
    }

    pub fn ensure_page_textures(&mut self, ctx: &Context) -> Vec<(egui::Vec2, TextureHandle)> {
        let scale = (self.settings.zoom as f32 / 100.0 * ctx.pixels_per_point()).clamp(0.75, 2.5);
        let zoom_key = (scale * 100.0).round() as u32;
        let layout = self.session.layout();
        let page_count = layout.pages.len().max(1);
        let dark_page = self.settings.dark_page;
        let marks = self.session.view.marks;
        let markup = self.session.view.show_markup;
        let proofing = self.session.view.proofing;
        let hide_ink = self.session.view.hide_ink;
        let display = wordcraft_layout::display::DisplayOptions {
            marks,
            markup,
            hide_ink,
            placeholders: true,
            ..Default::default()
        };
        let opts = RenderOptions {
            display,
            paper: wordcraft_doc::Rgb(0xFF, 0xFF, 0xFF),
            dark: dark_page,
            dark_paper: wordcraft_render::DARK_PAPER,
            ..Default::default()
        };

        let mut out = Vec::with_capacity(page_count);
        for (idx, page) in layout.pages.iter().enumerate() {
            let key = PageCacheKey {
                doc_epoch: self.doc_epoch,
                revision_hint: self.revision_hint,
                page_idx: idx,
                zoom_key,
                dark_page,
                marks,
                markup,
                proofing,
                hide_ink,
            };
            if let Some(hit) = self.page_cache.iter().find(|c| c.key == key) {
                out.push((hit.size_pt, hit.texture.clone()));
                continue;
            }
            let rendered = render_page(&self.session.doc, page, scale, &opts);
            let rgba = rendered.to_straight();
            let img = ColorImage::from_rgba_unmultiplied([rendered.width as usize, rendered.height as usize], &rgba);
            let tex = ctx.load_texture(format!("bo-page-{idx}-{zoom_key}"), img, TextureOptions::LINEAR);
            let size_pt = egui::vec2(page.w, page.h) * (self.settings.zoom as f32 / 100.0);
            out.push((size_pt, tex.clone()));
            self.page_cache.push(CachedPage { key, size_pt, texture: tex });
        }
        out
    }
}
