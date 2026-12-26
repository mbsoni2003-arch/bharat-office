//! **bharat-backstage** — full MS Office–style **File / Backstage Studio** for **Bharat Office**.
//!
//! Pages:
//! - **Home** / **New**: category-filtered Indian template gallery & pinned recent files
//! - **Open**: browse computer, search recent docs, pin/unpin, clear list
//! - **Info & Protect**: live document stats, CoreProps editor, `review.restrict` password protection, `file.inspect` cleaner
//! - **Save & Export**: native `.docx`, `.odt`, `.rtf`, `.md`, `.txt`, and vector `.pdf`
//! - **Print Preview**: live rendered page preview with page pager, copies, range, and PDF export CTA
//! - **Options**: 8 Tricolour themes, Processing Engine mode, custom `x2t` binary path picker, default Indic language
//! - **About**: sovereign suite summary & MIT/Apache-2.0 vs AGPL-3.0 subprocess boundary notice

mod info_print;
mod options_about;
mod pages;
mod previews;

use std::path::PathBuf;

use bharat_design::{BharatTheme, Palette, nav_rail_button};
use bharat_templates::TemplateCategory;
use egui::{CornerRadius, Stroke, TextureHandle, Ui, Vec2};
use serde_json::Value;
use wordcraft_engine::Session;

/// Active Backstage studio tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BackstagePage {
    #[default]
    Home,
    New,
    Open,
    Info,
    Save,
    Print,
    Options,
    About,
}

/// Persistent UI state for the Backstage Studio.
#[derive(Clone, Debug)]
pub struct BackstageState {
    pub page: BackstagePage,
    pub template_category: Option<TemplateCategory>,
    pub template_search: String,
    pub recent_filter: String,
    pub prop_title: String,
    pub prop_subject: String,
    pub prop_creator: String,
    pub prop_keywords: String,
    pub prop_category: String,
    pub props_synced_epoch: u64,
    pub protect_mode: String,
    pub protect_password: String,
    pub unlock_password: String,
    pub inspect_report: Option<Value>,
    pub print_page: usize,
    pub print_copies: u32,
    pub print_range: String,
    pub print_all_pages: bool,
    pub x2t_path_draft: String,
    pub x2t_draft_synced: bool,
}

impl Default for BackstageState {
    fn default() -> Self {
        Self {
            page: BackstagePage::Home,
            template_category: None,
            template_search: String::new(),
            recent_filter: String::new(),
            prop_title: String::new(),
            prop_subject: String::new(),
            prop_creator: String::new(),
            prop_keywords: String::new(),
            prop_category: String::new(),
            props_synced_epoch: 0,
            protect_mode: "readOnly".into(),
            protect_password: String::new(),
            unlock_password: String::new(),
            inspect_report: None,
            print_page: 0,
            print_copies: 1,
            print_range: String::new(),
            print_all_pages: true,
            x2t_path_draft: String::new(),
            x2t_draft_synced: false,
        }
    }
}

/// Host state snapshot passed into Backstage each frame.
pub struct BackstageContext<'a> {
    pub doc_epoch: u64,
    pub doc_title: &'a str,
    pub doc_path: Option<&'a str>,
    pub theme: BharatTheme,
    pub language_index: usize,
    pub x2t_path: Option<&'a str>,
    pub recent: &'a [String],
    pub pinned: &'a [String],
    pub page_textures: &'a [(Vec2, TextureHandle)],
    pub words: usize,
    pub chars: usize,
    pub paragraphs: usize,
    pub status_message: Option<&'a str>,
}

/// Actions emitted by clicking controls inside Backstage.
#[derive(Clone, Debug)]
pub enum BackstageAction {
    Close,
    NewTemplate { id: &'static str, title: &'static str },
    OpenDialog,
    OpenPath(PathBuf),
    TogglePinRecent(String),
    ClearRecent,
    SaveCurrent { force_dialog: bool },
    ExportPdf,
    SelectTheme(BharatTheme),
    SetEngineMode(String),
    SetX2tPath(Option<String>),
    SetLanguageIndex(usize),
    ApplyProperties {
        title: String,
        subject: String,
        creator: String,
        keywords: String,
        category: String,
    },
    EnforceProtection { mode: String, password: Option<String> },
    StopProtection { password: Option<String> },
    InspectDocument,
    RemoveInspected(Vec<String>),
    OpenIndicTools,
    OpenShortcuts,
    OpenCustomizeRibbon,
}

/// Parse a user-supplied page range string like `"1-3, 5"` into 1-based page indices (clamped to `max_pages`).
pub fn parse_page_range(range: &str, max_pages: usize) -> Vec<usize> {
    let cap = max_pages.max(1);
    let mut pages = Vec::new();
    for part in range.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if let Some((a, b)) = part.split_once('-') {
            let Ok(start) = a.trim().parse::<usize>() else { continue };
            let Ok(end) = b.trim().parse::<usize>() else { continue };
            let (lo, hi) = if start <= end { (start, end) } else { (end, start) };
            for p in lo..=hi {
                if (1..=cap).contains(&p) && !pages.contains(&p) {
                    pages.push(p);
                }
            }
        } else if let Ok(single) = part.parse::<usize>()
            && (1..=cap).contains(&single)
            && !pages.contains(&single)
        {
            pages.push(single);
        }
    }
    pages.sort_unstable();
    pages
}

/// Render the full-screen MS Office–style Backstage Studio with Ashoka Navy rail.
pub fn show_backstage(
    ui: &mut Ui,
    pal: &Palette,
    ctx_data: &BackstageContext<'_>,
    session: &Session,
    state: &mut BackstageState,
) -> Vec<BackstageAction> {
    let mut actions = Vec::new();

    if state.props_synced_epoch != ctx_data.doc_epoch {
        state.prop_title = session.doc.core.title.clone();
        state.prop_subject = session.doc.core.subject.clone();
        state.prop_creator = session.doc.core.creator.clone();
        state.prop_keywords = session.doc.core.keywords.clone();
        state.prop_category = session.doc.core.category.clone();
        state.props_synced_epoch = ctx_data.doc_epoch;
        state.inspect_report = None;
        state.print_page = 0;
    }
    if !state.x2t_draft_synced {
        state.x2t_path_draft = ctx_data.x2t_path.unwrap_or("").to_string();
        state.x2t_draft_synced = true;
    }

    // Proper two-pane Backstage split: fixed vertical left rail + scrollable content workspace.
    egui::Panel::left("bo-bs-rail")
        .exact_size(236.0)
        .frame(egui::Frame::NONE.fill(pal.header_top).inner_margin(egui::Margin::same(16)))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("bo-bs-rail-scroll").show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    if nav_rail_button(ui, "←  Back to Document", false, pal) {
                        actions.push(BackstageAction::Close);
                    }
                    ui.add_space(10.0);
                    for (page, label) in [
                        (BackstagePage::Home, "Home"),
                        (BackstagePage::New, "New & Templates"),
                        (BackstagePage::Open, "Open"),
                        (BackstagePage::Info, "Info & Protect"),
                        (BackstagePage::Save, "Save & Export"),
                        (BackstagePage::Print, "Print Preview"),
                        (BackstagePage::Options, "Options & Engine"),
                        (BackstagePage::About, "About & Licenses"),
                    ] {
                        if nav_rail_button(ui, label, state.page == page, pal) {
                            state.page = page;
                        }
                    }
                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(6.0);
                    if nav_rail_button(ui, "Indic Languages & ₹", false, pal) {
                        actions.push(BackstageAction::OpenIndicTools);
                    }
                    if nav_rail_button(ui, "Keyboard Shortcuts", false, pal) {
                        actions.push(BackstageAction::OpenShortcuts);
                    }
                    if nav_rail_button(ui, "Customize Ribbon", false, pal) {
                        actions.push(BackstageAction::OpenCustomizeRibbon);
                    }
                });
            });
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(pal.card).inner_margin(egui::Margin::same(22)))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("bo-bs-content-scroll").show(ui, |ui| {
                if let Some(msg) = ctx_data
                    .status_message
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && *s != "Ready · Jai Hind")
                {
                    let lower = msg.to_ascii_lowercase();
                    let is_err = lower.contains("fail")
                        || lower.contains("error")
                        || lower.contains("wrong")
                        || lower.contains("invalid")
                        || lower.contains("couldn't")
                        || lower.contains("not found");
                    let accent = if is_err { pal.danger } else { pal.accent };
                    egui::Frame::NONE
                        .fill(pal.card_alt)
                        .stroke(Stroke::new(1.0, accent))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(12, 7))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width().min(720.0));
                            ui.label(egui::RichText::new(msg).size(12.0).color(if is_err { pal.danger } else { pal.ink }));
                        });
                    ui.add_space(10.0);
                }
                match state.page {
                    BackstagePage::Home | BackstagePage::New => {
                        pages::show_home_or_new(ui, pal, ctx_data, state, &mut actions);
                    }
                    BackstagePage::Open => pages::show_open(ui, pal, ctx_data, state, &mut actions),
                    BackstagePage::Save => pages::show_save_export(ui, pal, ctx_data, &mut actions),
                    BackstagePage::Info => info_print::show_info_protect(ui, pal, ctx_data, session, state, &mut actions),
                    BackstagePage::Print => info_print::show_print_preview(ui, pal, ctx_data, session, state, &mut actions),
                    BackstagePage::Options => options_about::show_options(ui, pal, ctx_data, state, &mut actions),
                    BackstagePage::About => options_about::show_about(ui, pal),
                }
            });
        });

    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_page_ranges_safely() {
        assert_eq!(parse_page_range("1-3, 5", 6), vec![1, 2, 3, 5]);
        assert_eq!(parse_page_range("4-2, 99, 2", 5), vec![2, 3, 4]);
        assert!(parse_page_range("abc", 5).is_empty());
    }

    #[test]
    fn default_backstage_state_is_clean() {
        let st = BackstageState::default();
        assert_eq!(st.page, BackstagePage::Home);
        assert_eq!(st.print_copies, 1);
        assert!(st.print_all_pages);
        assert_eq!(st.protect_mode, "readOnly");
    }
}
