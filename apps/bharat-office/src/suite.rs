//! **Unified Bharat Office 6-App Suite** (`Writer` · `Calc` · `Slides` · `Notes` · `Mail` · `Base`).
//!
//! Connects all tested Bharat suite library cores to live, interactive `egui` desktop views
//! accessible from a sleek Microsoft 365–style left vertical App Switcher Rail.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::calc_ui::{CalcState, show_calc_app};
use crate::slides_ui::{SlidesState, show_slides_app};
use bharat_base::{Database, DbTable};
use bharat_design::{Palette, accent_button, muted_caption};
use bharat_mail::{MailFolder, MailStore};
use bharat_notes::Notebook;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, ScrollArea, Stroke, Ui, Vec2};
use serde::de::DeserializeOwned;

const PERSIST_DEBOUNCE: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SuiteApp {
    #[default]
    Writer,
    Calc,
    Slides,
    Notes,
    Mail,
    Base,
}

impl SuiteApp {
    pub const ALL: [SuiteApp; 6] = [
        SuiteApp::Writer,
        SuiteApp::Calc,
        SuiteApp::Slides,
        SuiteApp::Notes,
        SuiteApp::Mail,
        SuiteApp::Base,
    ];

    pub fn glyph(self) -> &'static str {
        match self {
            SuiteApp::Writer => "W",
            SuiteApp::Calc => "X",
            SuiteApp::Slides => "P",
            SuiteApp::Notes => "N",
            SuiteApp::Mail => "M",
            SuiteApp::Base => "B",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SuiteApp::Writer => "Writer (Word)",
            SuiteApp::Calc => "Calc (Excel)",
            SuiteApp::Slides => "Slides (PowerPoint)",
            SuiteApp::Notes => "Notes (OneNote)",
            SuiteApp::Mail => "Mail (Outlook)",
            SuiteApp::Base => "Base (Access)",
        }
    }

    pub fn brand_color(self) -> Color32 {
        match self {
            SuiteApp::Writer => Color32::from_rgb(0x25, 0x63, 0xEB),
            SuiteApp::Calc => Color32::from_rgb(0x16, 0xA3, 0x4A),
            SuiteApp::Slides => Color32::from_rgb(0xEA, 0x58, 0x0C),
            SuiteApp::Notes => Color32::from_rgb(0x7C, 0x3A, 0xED),
            SuiteApp::Mail => Color32::from_rgb(0x0D, 0x94, 0x88),
            SuiteApp::Base => Color32::from_rgb(0xDC, 0x26, 0x26),
        }
    }

    pub fn heading_color(self, pal: &Palette) -> Color32 {
        match (self, pal.is_dark) {
            (SuiteApp::Writer, true) => Color32::from_rgb(0x93, 0xC5, 0xFD),
            (SuiteApp::Writer, false) => Color32::from_rgb(0x1D, 0x4E, 0xD8),
            (SuiteApp::Calc, true) => Color32::from_rgb(0x86, 0xEF, 0xAC),
            (SuiteApp::Calc, false) => Color32::from_rgb(0x15, 0x80, 0x3D),
            (SuiteApp::Slides, true) => Color32::from_rgb(0xFD, 0xBA, 0x74),
            (SuiteApp::Slides, false) => Color32::from_rgb(0xC2, 0x41, 0x0C),
            (SuiteApp::Notes, true) => Color32::from_rgb(0xC4, 0xB5, 0xFD),
            (SuiteApp::Notes, false) => Color32::from_rgb(0x6D, 0x28, 0xD9),
            (SuiteApp::Mail, true) => Color32::from_rgb(0x5E, 0xEA, 0xD4),
            (SuiteApp::Mail, false) => Color32::from_rgb(0x0F, 0x76, 0x6E),
            (SuiteApp::Base, true) => Color32::from_rgb(0xFC, 0xA5, 0xA5),
            (SuiteApp::Base, false) => Color32::from_rgb(0xB9, 0x1C, 0x1C),
        }
    }
}

pub struct SuiteState {
    pub active: SuiteApp,
    // Calc (MS Excel shortcuts + LibreOffice Calc backend)
    pub calc: CalcState,
    // Slides (PowerPoint UI + LibreOffice Impress backend + DeckCraft shortcuts)
    pub slides: SlidesState,
    // Notes
    pub notebook: Notebook,
    pub note_sec: usize,
    pub note_page_id: u32,
    pub new_note_title: String,
    pub new_section_name: String,
    pub new_note_tag: String,
    pub note_show_bin: bool,
    // Mail
    pub mail: MailStore,
    pub mail_folder: MailFolder,
    pub mail_selected: Option<u32>,
    pub mail_search: String,
    pub mail_compose: bool,
    pub mail_compose_to: String,
    pub mail_compose_subject: String,
    pub mail_compose_body: String,
    pub mail_confirm_delete: Option<u32>,
    // Base
    pub db: Database,
    pub db_table_idx: usize,
    pub db_filter: String,
    pub db_new_row: Vec<String>,
    pub db_edit_row: Option<usize>,
    pub db_edit_buf: Vec<String>,
    pub db_confirm_delete: Option<usize>,
    pub db_error: Option<String>,
    // Local persistence
    pub notes_dirty: bool,
    pub mail_dirty: bool,
    pub base_dirty: bool,
    pub persist_error: Option<String>,
    last_persist: Instant,
}

fn config_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("bharat-office"))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("store");
    let tmp = path.with_file_name(format!("{file_name}.tmp.{}", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

fn load_json_or_sample<T: DeserializeOwned>(path: &Path, sample: impl FnOnce() -> T) -> T {
    let Ok(raw) = fs::read(path) else {
        return sample();
    };
    match serde_json::from_slice::<T>(&raw) {
        Ok(val) => val,
        Err(_) => {
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("store.json");
            let bak = path.with_file_name(format!("{file_name}.bak"));
            let _ = fs::rename(path, bak);
            sample()
        }
    }
}

/// Escape a single CSV cell per RFC 4180 (quote if it contains `,`, `"`, `\n`, or `\r`).
pub fn csv_escape_field(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_string()
    }
}

/// Export a `DbTable` as RFC 4180–compliant CSV.
pub fn table_to_csv_rfc4180(tbl: &DbTable) -> String {
    let mut out = String::new();
    let header: Vec<String> = tbl.fields.iter().map(|f| csv_escape_field(&f.name)).collect();
    out.push_str(&header.join(","));
    out.push('\n');
    for row in &tbl.rows {
        let cells: Vec<String> = row.iter().map(|c| csv_escape_field(c)).collect();
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    out
}

impl SuiteState {
    fn load_from_dir(dir: &Path) -> Self {
        let notebook = load_json_or_sample(&dir.join("notes.json"), Notebook::sample);
        let first_page_id = notebook
            .sections
            .first()
            .and_then(|s| s.pages.first())
            .map(|p| p.id)
            .unwrap_or(1);
        let mail = load_json_or_sample(&dir.join("mail.json"), MailStore::sample);
        let first_mail = mail
            .messages
            .iter()
            .find(|m| m.folder == MailFolder::Inbox)
            .map(|m| m.id);
        let db = load_json_or_sample(&dir.join("base.json"), Database::sample_gst_customers);
        let col_count = db.tables.first().map(|t| t.fields.len()).unwrap_or(0);
        Self {
            active: SuiteApp::Writer,
            calc: CalcState::default(),
            slides: SlidesState::default(),
            notebook,
            note_sec: 0,
            note_page_id: first_page_id,
            new_note_title: String::new(),
            new_section_name: String::new(),
            new_note_tag: String::new(),
            note_show_bin: false,
            mail,
            mail_folder: MailFolder::Inbox,
            mail_selected: first_mail,
            mail_search: String::new(),
            mail_compose: false,
            mail_compose_to: String::new(),
            mail_compose_subject: String::new(),
            mail_compose_body: String::new(),
            mail_confirm_delete: None,
            db,
            db_table_idx: 0,
            db_filter: String::new(),
            db_new_row: vec![String::new(); col_count],
            db_edit_row: None,
            db_edit_buf: Vec::new(),
            db_confirm_delete: None,
            db_error: None,
            notes_dirty: false,
            mail_dirty: false,
            base_dirty: false,
            persist_error: None,
            last_persist: Instant::now(),
        }
    }

    fn save_store_to_dir(&mut self, dir: &Path) {
        let mut errors = Vec::new();
        if self.notes_dirty {
            match serde_json::to_vec_pretty(&self.notebook) {
                Ok(bytes) => match atomic_write(&dir.join("notes.json"), &bytes) {
                    Ok(()) => self.notes_dirty = false,
                    Err(e) => errors.push(format!("Notes: {e}")),
                },
                Err(e) => errors.push(format!("Notes serialize: {e}")),
            }
        }
        if self.mail_dirty {
            match serde_json::to_vec_pretty(&self.mail) {
                Ok(bytes) => match atomic_write(&dir.join("mail.json"), &bytes) {
                    Ok(()) => self.mail_dirty = false,
                    Err(e) => errors.push(format!("Mail: {e}")),
                },
                Err(e) => errors.push(format!("Mail serialize: {e}")),
            }
        }
        if self.base_dirty {
            match serde_json::to_vec_pretty(&self.db) {
                Ok(bytes) => match atomic_write(&dir.join("base.json"), &bytes) {
                    Ok(()) => self.base_dirty = false,
                    Err(e) => errors.push(format!("Base: {e}")),
                },
                Err(e) => errors.push(format!("Base serialize: {e}")),
            }
        }
        self.persist_error = if errors.is_empty() {
            None
        } else {
            Some(errors.join(" · "))
        };
        self.last_persist = Instant::now();
    }

    /// Debounced background persistence (~1.5s) for Notes, Mail, and Base stores.
    pub fn tick_persist(&mut self) {
        if !self.notes_dirty && !self.mail_dirty && !self.base_dirty {
            return;
        }
        if self.last_persist.elapsed() < PERSIST_DEBOUNCE {
            return;
        }
        self.flush_persist();
    }

    /// Immediately write any dirty Notes, Mail, or Base stores atomically to disk.
    pub fn flush_persist(&mut self) {
        if !self.notes_dirty && !self.mail_dirty && !self.base_dirty {
            return;
        }
        if let Some(dir) = config_dir() {
            self.save_store_to_dir(&dir);
        }
    }

    /// Whether Notes, Mail, or Base has unsaved changes not yet written to disk.
    pub fn has_unsaved(&self) -> bool {
        self.notes_dirty || self.mail_dirty || self.base_dirty
    }
}

fn select_first_in_folder(state: &mut SuiteState) {
    state.mail_selected = state
        .mail
        .messages
        .iter()
        .find(|m| m.folder == state.mail_folder)
        .map(|m| m.id);
}

impl Default for SuiteState {
    fn default() -> Self {
        if let Some(dir) = config_dir() {
            return Self::load_from_dir(&dir);
        }
        let notebook = Notebook::sample();
        let first_page_id = notebook
            .sections
            .first()
            .and_then(|s| s.pages.first())
            .map(|p| p.id)
            .unwrap_or(1);
        let mail = MailStore::sample();
        let first_mail = mail
            .messages
            .iter()
            .find(|m| m.folder == MailFolder::Inbox)
            .map(|m| m.id);
        let db = Database::sample_gst_customers();
        let col_count = db.tables.first().map(|t| t.fields.len()).unwrap_or(0);
        Self {
            active: SuiteApp::Writer,
            calc: CalcState::default(),
            slides: SlidesState::default(),
            notebook,
            note_sec: 0,
            note_page_id: first_page_id,
            new_note_title: String::new(),
            new_section_name: String::new(),
            new_note_tag: String::new(),
            note_show_bin: false,
            mail,
            mail_folder: MailFolder::Inbox,
            mail_selected: first_mail,
            mail_search: String::new(),
            mail_compose: false,
            mail_compose_to: String::new(),
            mail_compose_subject: String::new(),
            mail_compose_body: String::new(),
            mail_confirm_delete: None,
            db,
            db_table_idx: 0,
            db_filter: String::new(),
            db_new_row: vec![String::new(); col_count],
            db_edit_row: None,
            db_edit_buf: Vec::new(),
            db_confirm_delete: None,
            db_error: None,
            notes_dirty: false,
            mail_dirty: false,
            base_dirty: false,
            persist_error: None,
            last_persist: Instant::now(),
        }
    }
}

/// Sleek left vertical Microsoft 365–style App Switcher Rail.
pub fn show_app_rail(ui: &mut Ui, pal: &Palette, state: &mut SuiteState) {
    let rail_bg = if pal.header_top == Color32::BLACK {
        pal.header_top
    } else if state.active == SuiteApp::Calc {
        Color32::from_rgb(0x0C, 0x62, 0x33)
    } else if state.active == SuiteApp::Slides {
        Color32::from_rgb(0x9E, 0x30, 0x15)
    } else {
        pal.header_top
    };
    egui::Panel::left("bo-suite-rail")
        .exact_size(48.0)
        .frame(egui::Frame::NONE.fill(rail_bg).inner_margin(egui::Margin::symmetric(6, 10)))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for app in SuiteApp::ALL {
                    let active = state.active == app;
                    let col = app.brand_color();
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), egui::Sense::click());
                    let bg = if active {
                        col
                    } else if resp.hovered() {
                        Color32::from_white_alpha(28)
                    } else {
                        Color32::from_white_alpha(12)
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
                    if active {
                        ui.painter().rect_filled(
                            Rect::from_min_size(Pos2::new(rect.min.x - 4.0, rect.min.y + 7.0), Vec2::new(3.0, rect.height() - 14.0)),
                            CornerRadius::same(2),
                            pal.saffron,
                        );
                    }
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        app.glyph(),
                        FontId::proportional(15.0),
                        if active { Color32::WHITE } else { pal.header_ink },
                    );
                    if resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(app.label())
                        .clicked()
                    {
                        state.active = app;
                    }
                }
            });
        });
}

/// Render the active non-Writer suite app (`Calc`, `Slides`, `Notes`, `Mail`, or `Base`).
pub fn show_active_suite_app(ui: &mut Ui, ctx: &egui::Context, pal: &Palette, state: &mut SuiteState) -> Option<String> {
    if matches!(state.active, SuiteApp::Notes | SuiteApp::Mail | SuiteApp::Base)
        && let Some(err) = state.persist_error.clone()
    {
        egui::Frame::NONE
            .fill(pal.card_alt)
            .stroke(Stroke::new(1.0, pal.danger))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(format!("Save failed: {err}")).size(11.5).color(pal.danger));
                    if ui.small_button("Retry Save").clicked() {
                        state.flush_persist();
                    }
                });
            });
        ui.add_space(6.0);
    }
    match state.active {
        SuiteApp::Writer => None,
        SuiteApp::Calc => show_calc_app(ui, ctx, pal, &mut state.calc),
        SuiteApp::Slides => show_slides_app(ui, ctx, pal, &mut state.slides),
        SuiteApp::Notes => show_notes(ui, pal, state),
        SuiteApp::Mail => show_mail(ui, pal, state),
        SuiteApp::Base => show_base(ui, ctx, pal, state),
    }
}

fn is_bool_true(s: &str) -> bool {
    matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes" | "y")
}

fn show_notes(ui: &mut Ui, pal: &Palette, state: &mut SuiteState) -> Option<String> {
    let mut status = None;
    if state.note_sec >= state.notebook.sections.len() && !state.notebook.sections.is_empty() {
        state.note_sec = 0;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Bharat Notes").size(15.0).strong().color(SuiteApp::Notes.heading_color(pal)));
        ui.separator();
        let title_resp = ui.add(
            egui::TextEdit::singleline(&mut state.new_note_title)
                .hint_text("New page title…")
                .desired_width(180.0),
        );
        let add_page_enter = title_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if accent_button(ui, "+ Page", pal) || add_page_enter {
            let title = if state.new_note_title.trim().is_empty() {
                "Untitled Note".into()
            } else {
                std::mem::take(&mut state.new_note_title)
            };
            state.note_page_id = state.notebook.add_page(state.note_sec, title, "");
            state.note_show_bin = false;
            state.notes_dirty = true;
            status = Some("Created note page".into());
        }
        ui.separator();
        let sec_resp = ui.add(
            egui::TextEdit::singleline(&mut state.new_section_name)
                .hint_text("New section…")
                .desired_width(130.0),
        );
        let add_sec_enter = sec_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.small_button("+ Section").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() || add_sec_enter)
            && !state.new_section_name.trim().is_empty()
        {
            let name = state.new_section_name.trim().to_string();
            state.new_section_name.clear();
            state.note_sec = state.notebook.add_section(name);
            state.note_page_id = 0;
            state.note_show_bin = false;
            state.notes_dirty = true;
            status = Some("Created section".into());
        }
        let bin_label = format!("Bin ({})", state.notebook.recycle_bin.len());
        if ui
            .selectable_label(state.note_show_bin, bin_label)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            state.note_show_bin = !state.note_show_bin;
        }
    });
    ui.add_space(10.0);
    let body_h = (ui.available_height() - 12.0).max(200.0);
    ui.horizontal_top(|ui| {
        // Sections + Pages list (or Recycle Bin)
        egui::Frame::NONE
            .fill(pal.card)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_min_width(190.0);
                ui.set_max_width(250.0);
                ui.set_height(body_h);
                ScrollArea::vertical().id_salt("bo-notes-pages").show(ui, |ui| {
                    if state.note_show_bin {
                        ui.label(egui::RichText::new("Recycle Bin").size(12.0).strong().color(pal.ink));
                        ui.add_space(4.0);
                        if state.notebook.recycle_bin.is_empty() {
                            muted_caption(ui, "Recycle Bin is empty.", pal);
                        } else {
                            let mut restore_id = None;
                            let items: Vec<(u32, String)> = state
                                .notebook
                                .recycle_bin
                                .iter()
                                .map(|p| (p.id, p.title.clone()))
                                .collect();
                            for (pid, ptitle) in items {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(ptitle).size(12.0).color(pal.ink_muted));
                                    if ui.small_button("Restore").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        restore_id = Some(pid);
                                    }
                                });
                            }
                            if let Some(pid) = restore_id
                                && state.notebook.restore_from_bin(state.note_sec, pid)
                            {
                                state.note_page_id = pid;
                                state.note_show_bin = false;
                                state.notes_dirty = true;
                                status = Some("Restored note from Recycle Bin".into());
                            }
                        }
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            for idx in 0..state.notebook.sections.len() {
                                let name = state.notebook.sections[idx].name.clone();
                                if ui
                                    .selectable_label(state.note_sec == idx, name)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    state.note_sec = idx;
                                    state.note_page_id = state
                                        .notebook
                                        .sections
                                        .get(idx)
                                        .and_then(|s| s.pages.first())
                                        .map(|p| p.id)
                                        .unwrap_or(0);
                                }
                            }
                        });
                        ui.separator();
                        if let Some(sec) = state.notebook.sections.get(state.note_sec) {
                            if sec.pages.is_empty() {
                                muted_caption(ui, "No pages yet.", pal);
                            }
                            for p in &sec.pages {
                                if ui
                                    .selectable_label(state.note_page_id == p.id, &p.title)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    state.note_page_id = p.id;
                                }
                            }
                        }
                    }
                });
            });
        ui.add_space(12.0);
        // Active page editor
        let mut delete_active = false;
        if let Some(page) = state.notebook.page_mut(state.note_sec, state.note_page_id) {
            let mut changed = false;
            let mut remove_tag_idx: Option<usize> = None;
            egui::Frame::NONE
                .fill(pal.card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 8.0).max(260.0));
                    ui.set_height(body_h);
                    ScrollArea::vertical().id_salt("bo-notes-editor").show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let title_w = (ui.available_width() - 78.0).max(120.0);
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut page.title)
                                        .desired_width(title_w)
                                        .font(FontId::proportional(18.0)),
                                )
                                .changed();
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new("Delete").size(11.5).color(pal.danger))
                                        .stroke(Stroke::new(1.0, pal.danger)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Move note page to Recycle Bin")
                                .clicked()
                            {
                                delete_active = true;
                            }
                        });
                        ui.add_space(6.0);
                        changed |= ui
                            .add(egui::TextEdit::multiline(&mut page.body).desired_rows(12).desired_width(f32::INFINITY))
                            .changed();
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Tags & To-Dos").size(12.0).strong().color(pal.ink));
                        ui.add_space(4.0);
                        for (idx, (_, text, done)) in page.tags.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                changed |= ui.checkbox(done, "").changed();
                                changed |= ui.add(egui::TextEdit::singleline(text).desired_width((ui.available_width() - 36.0).max(120.0))).changed();
                                if ui
                                    .small_button("×")
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text("Remove tag")
                                    .clicked()
                                {
                                    remove_tag_idx = Some(idx);
                                }
                            });
                        }
                        if let Some(idx) = remove_tag_idx {
                            page.tags.remove(idx);
                            changed = true;
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let tag_resp = ui.add(
                                egui::TextEdit::singleline(&mut state.new_note_tag)
                                    .hint_text("Add tag or to-do…")
                                    .desired_width(200.0),
                            );
                            let tag_enter = tag_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if (ui.small_button("+ Tag").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() || tag_enter)
                                && !state.new_note_tag.trim().is_empty()
                            {
                                page.tags.push((bharat_notes::NoteTag::Todo, state.new_note_tag.trim().to_string(), false));
                                state.new_note_tag.clear();
                                changed = true;
                            }
                        });
                    });
                });
            if delete_active {
                let del_id = state.note_page_id;
                if state.notebook.delete_to_bin(state.note_sec, del_id) {
                    state.note_page_id = state
                        .notebook
                        .sections
                        .get(state.note_sec)
                        .and_then(|s| s.pages.first())
                        .map(|p| p.id)
                        .unwrap_or(0);
                    state.notes_dirty = true;
                    status = Some("Moved note to Recycle Bin".into());
                }
            } else if changed {
                state.notes_dirty = true;
            }
        } else {
            egui::Frame::NONE
                .fill(pal.card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 8.0).max(260.0));
                    ui.set_height(body_h);
                    muted_caption(ui, "No note page selected. Choose a page on the left or click + Page above.", pal);
                });
        }
    });
    status
}

fn show_mail(ui: &mut Ui, pal: &Palette, state: &mut SuiteState) -> Option<String> {
    let mut status = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Bharat Mail").size(15.0).strong().color(SuiteApp::Mail.heading_color(pal)));
        ui.separator();
        if accent_button(ui, "Compose", pal) {
            state.mail_compose = true;
            state.mail_compose_to.clear();
            state.mail_compose_subject.clear();
            state.mail_compose_body.clear();
            state.mail_confirm_delete = None;
        }
        ui.add(egui::TextEdit::singleline(&mut state.mail_search).hint_text("Search mail…").desired_width(220.0));
        if !state.mail_search.is_empty() && ui.small_button("×").on_hover_text("Clear search").clicked() {
            state.mail_search.clear();
        }
    });
    ui.add_space(10.0);
    let body_h = (ui.available_height() - 12.0).max(200.0);
    ui.horizontal_top(|ui| {
        // Folders column
        egui::Frame::NONE
            .fill(pal.card)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_min_width(132.0);
                ui.set_max_width(170.0);
                ui.set_height(body_h);
                ScrollArea::vertical().id_salt("bo-mail-folders").show(ui, |ui| {
                    for (lbl, folder) in [
                        ("Inbox", MailFolder::Inbox),
                        ("Sent", MailFolder::Sent),
                        ("Drafts", MailFolder::Drafts),
                        ("Archive", MailFolder::Archive),
                        ("Junk", MailFolder::Junk),
                        ("Trash", MailFolder::Trash),
                    ] {
                        let unread = state.mail.unread_count(folder);
                        let text = if unread > 0 { format!("{lbl} ({unread})") } else { lbl.into() };
                        if ui
                            .selectable_label(state.mail_folder == folder, text)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            state.mail_folder = folder;
                            state.mail_compose = false;
                            state.mail_confirm_delete = None;
                            select_first_in_folder(state);
                        }
                    }
                });
            });
        ui.add_space(10.0);
        // Message list
        let q = state.mail_search.trim().to_lowercase();
        let ids: Vec<(u32, String, String, bool, bool)> = state
            .mail
            .messages
            .iter()
            .filter(|m| m.folder == state.mail_folder)
            .filter(|m| {
                q.is_empty()
                    || m.subject.to_lowercase().contains(&q)
                    || m.from.to_lowercase().contains(&q)
                    || m.body.to_lowercase().contains(&q)
            })
            .map(|m| (m.id, m.subject.clone(), m.from.clone(), m.flagged, m.read))
            .collect();
        egui::Frame::NONE
            .fill(pal.card)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_min_width(220.0);
                ui.set_max_width(300.0);
                ui.set_height(body_h);
                ScrollArea::vertical().id_salt("bo-mail-list").show(ui, |ui| {
                    if ids.is_empty() {
                        muted_caption(
                            ui,
                            if q.is_empty() {
                                "No messages in this folder."
                            } else {
                                "No messages match your search."
                            },
                            pal,
                        );
                    }
                    for (id, subj, from, flagged, read) in &ids {
                        let active = state.mail_selected == Some(*id) && !state.mail_compose;
                        let dot = if !*read { "● " } else { "" };
                        let star = if *flagged { "★ " } else { "" };
                        let mut label = egui::RichText::new(format!("{dot}{star}{subj}\n{from}"));
                        if !*read {
                            label = label.strong();
                        }
                        if ui
                            .selectable_label(active, label)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            state.mail_selected = Some(*id);
                            state.mail_compose = false;
                            state.mail_confirm_delete = None;
                            if let Some(m) = state.mail.messages.iter_mut().find(|x| x.id == *id)
                                && !m.read
                            {
                                m.read = true;
                                state.mail_dirty = true;
                            }
                        }
                        ui.add_space(4.0);
                    }
                });
            });
        ui.add_space(10.0);
        // Compose pane OR reading pane
        if state.mail_compose {
            egui::Frame::NONE
                .fill(pal.card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 8.0).max(260.0));
                    ui.set_height(body_h);
                    ScrollArea::vertical().id_salt("bo-mail-compose").show(ui, |ui| {
                        ui.label(egui::RichText::new("Compose Message").size(15.0).strong().color(pal.ink));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("To:");
                            ui.add(egui::TextEdit::singleline(&mut state.mail_compose_to).hint_text("recipient@example.in").desired_width(f32::INFINITY));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Subject:");
                            ui.add(egui::TextEdit::singleline(&mut state.mail_compose_subject).hint_text("Subject…").desired_width(f32::INFINITY));
                        });
                        ui.add_space(6.0);
                        ui.add(egui::TextEdit::multiline(&mut state.mail_compose_body).desired_rows(12).desired_width(f32::INFINITY));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if accent_button(ui, "Send", pal) {
                                let to = state.mail_compose_to.trim().to_string();
                                let subj = if state.mail_compose_subject.trim().is_empty() {
                                    "(No Subject)".to_string()
                                } else {
                                    state.mail_compose_subject.trim().to_string()
                                };
                                let body = state.mail_compose_body.clone();
                                let id = state.mail.receive("me@bharatoffice.in", if to.is_empty() { "undisclosed" } else { &to }, &subj, &body);
                                state.mail.move_to(id, MailFolder::Sent);
                                if let Some(m) = state.mail.messages.iter_mut().find(|x| x.id == id) {
                                    m.read = true;
                                }
                                state.mail_folder = MailFolder::Sent;
                                state.mail_selected = Some(id);
                                state.mail_compose = false;
                                state.mail_dirty = true;
                                status = Some("Message sent".into());
                            }
                            if ui.button("Save Draft").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                let to = state.mail_compose_to.trim().to_string();
                                let subj = if state.mail_compose_subject.trim().is_empty() {
                                    "(Draft)".to_string()
                                } else {
                                    state.mail_compose_subject.trim().to_string()
                                };
                                let body = state.mail_compose_body.clone();
                                let id = state.mail.receive("me@bharatoffice.in", &to, &subj, &body);
                                state.mail.move_to(id, MailFolder::Drafts);
                                if let Some(m) = state.mail.messages.iter_mut().find(|x| x.id == id) {
                                    m.read = true;
                                }
                                state.mail_folder = MailFolder::Drafts;
                                state.mail_selected = Some(id);
                                state.mail_compose = false;
                                state.mail_dirty = true;
                                status = Some("Saved draft".into());
                            }
                            if ui.button("Cancel").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                state.mail_compose = false;
                            }
                        });
                    });
                });
        } else {
        // Reading pane (only show if selected message matches current folder and search filter)
        let selected_msg = state.mail_selected.and_then(|sel_id| {
            ids.iter()
                .any(|(id, _, _, _, _)| *id == sel_id)
                .then(|| state.mail.messages.iter().find(|m| m.id == sel_id && m.folder == state.mail_folder))
                .flatten()
                .cloned()
        });
        if let Some(msg) = selected_msg {
            let sel_id = msg.id;
            egui::Frame::NONE
                .fill(pal.card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 8.0).max(260.0));
                    ui.set_height(body_h);
                    ScrollArea::vertical().id_salt("bo-mail-body").show(ui, |ui| {
                        ui.label(egui::RichText::new(&msg.subject).size(16.0).strong().color(pal.ink));
                        muted_caption(ui, &format!("From: {}", msg.from), pal);
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button("Reply").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                state.mail_compose = true;
                                state.mail_compose_to = msg.from.clone();
                                state.mail_compose_subject = if msg.subject.starts_with("Re: ") {
                                    msg.subject.clone()
                                } else {
                                    format!("Re: {}", msg.subject)
                                };
                                state.mail_compose_body = format!("\n\n--- On {}, wrote: ---\n{}", msg.from, msg.body);
                            }
                            if ui.small_button("Forward").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                state.mail_compose = true;
                                state.mail_compose_to.clear();
                                state.mail_compose_subject = if msg.subject.starts_with("Fwd: ") {
                                    msg.subject.clone()
                                } else {
                                    format!("Fwd: {}", msg.subject)
                                };
                                state.mail_compose_body = format!("\n\n--- Forwarded from {} ---\n{}", msg.from, msg.body);
                            }
                            if ui.small_button(if msg.flagged { "Unflag" } else { "Flag" }).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                state.mail.toggle_flag(sel_id);
                                state.mail_dirty = true;
                            }
                            if ui.small_button("Mark Unread").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                if let Some(m) = state.mail.messages.iter_mut().find(|x| x.id == sel_id) {
                                    m.read = false;
                                    state.mail_dirty = true;
                                    status = Some("Marked unread".into());
                                }
                            }
                            if msg.folder != MailFolder::Archive && ui.small_button("Archive").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                state.mail.move_to(sel_id, MailFolder::Archive);
                                state.mail_dirty = true;
                                select_first_in_folder(state);
                                status = Some("Moved to Archive".into());
                            }
                            if matches!(msg.folder, MailFolder::Trash | MailFolder::Junk)
                                && ui.small_button("Restore to Inbox").on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
                            {
                                state.mail.move_to(sel_id, MailFolder::Inbox);
                                state.mail_dirty = true;
                                select_first_in_folder(state);
                                status = Some("Restored to Inbox".into());
                            }
                            if msg.folder == MailFolder::Trash {
                                if state.mail_confirm_delete == Some(sel_id) {
                                    ui.label(egui::RichText::new("Delete permanently?").size(11.0).color(pal.danger));
                                    if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new("Confirm").size(11.0).color(Color32::WHITE))
                                                .fill(pal.danger)
                                                .corner_radius(CornerRadius::same(5)),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        state.mail.messages.retain(|m| m.id != sel_id);
                                        state.mail_confirm_delete = None;
                                        state.mail_dirty = true;
                                        select_first_in_folder(state);
                                        status = Some("Message deleted permanently".into());
                                    }
                                    if ui.small_button("Cancel").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        state.mail_confirm_delete = None;
                                    }
                                } else if ui.small_button("Delete Forever").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    state.mail_confirm_delete = Some(sel_id);
                                }
                            } else if ui.small_button("Delete").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                state.mail.move_to(sel_id, MailFolder::Trash);
                                state.mail_confirm_delete = None;
                                state.mail_dirty = true;
                                select_first_in_folder(state);
                                status = Some("Moved to Trash".into());
                            }
                        });
                        ui.separator();
                        ui.label(egui::RichText::new(&msg.body).size(12.5).color(pal.ink));
                    });
                });
        } else {
            egui::Frame::NONE
                .fill(pal.card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 8.0).max(200.0));
                    ui.set_height(body_h);
                    muted_caption(
                        ui,
                        if ids.is_empty() {
                            "No message to display."
                        } else {
                            "Select a message to read."
                        },
                        pal,
                    );
                });
        }
        }
    });
    status
}

fn show_base(ui: &mut Ui, ctx: &egui::Context, pal: &Palette, state: &mut SuiteState) -> Option<String> {
    let mut status = None;
    if state.db.tables.is_empty() {
        egui::Frame::NONE
            .fill(pal.card)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(18))
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Bharat Base").size(15.0).strong().color(SuiteApp::Base.heading_color(pal)));
                ui.add_space(6.0);
                muted_caption(ui, "No tables available in this database.", pal);
            });
        return None;
    }
    if state.db_table_idx >= state.db.tables.len() {
        state.db_table_idx = 0;
    }
    let table_names: Vec<String> = state.db.tables.iter().map(|t| t.name.clone()).collect();
    let mut switched_table = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Bharat Base").size(15.0).strong().color(SuiteApp::Base.heading_color(pal)));
        ui.separator();
        ui.label(egui::RichText::new(&state.db.title).size(12.0).color(pal.ink_muted));
        if table_names.len() > 1 {
            let cur_name = table_names.get(state.db_table_idx).map(String::as_str).unwrap_or("Table");
            egui::ComboBox::from_id_salt("bo-base-table-sel")
                .selected_text(cur_name)
                .show_ui(ui, |ui| {
                    for (idx, name) in table_names.iter().enumerate() {
                        if ui.selectable_label(state.db_table_idx == idx, name).clicked() {
                            switched_table = Some(idx);
                        }
                    }
                });
        }
        ui.add(egui::TextEdit::singleline(&mut state.db_filter).hint_text("Filter records…").desired_width(200.0));
        if ui.small_button("Copy CSV").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            ctx.copy_text(table_to_csv_rfc4180(&state.db.tables[state.db_table_idx]));
            status = Some("Copied table as CSV".into());
        }
    });
    if let Some(idx) = switched_table {
        state.db_table_idx = idx;
        state.db_edit_row = None;
        state.db_edit_buf.clear();
        state.db_confirm_delete = None;
        state.db_error = None;
    }
    let tbl = &mut state.db.tables[state.db_table_idx];
    if state.db_new_row.len() != tbl.fields.len() {
        state.db_new_row.resize(tbl.fields.len(), String::new());
    }
    ui.add_space(10.0);
    let mut dirty = false;
    let mut pending_edit: Option<(usize, Vec<String>)> = None;
    let mut pending_delete: Option<usize> = None;
    let q = state.db_filter.trim().to_lowercase();
    egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            let reserve_h = if state.db_edit_row.is_some() { 130.0 } else { 88.0 };
            let max_grid_h = (ui.available_height() - reserve_h).max(150.0);
            ScrollArea::both().id_salt("bo-base-scroll").max_height(max_grid_h).show(ui, |ui| {
                let matching: Vec<(usize, &Vec<String>)> = tbl
                    .rows
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| q.is_empty() || r.iter().any(|cell| cell.to_lowercase().contains(&q)))
                    .collect();
                egui::Grid::new("bo-base-grid").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
                    for f in &tbl.fields {
                        ui.label(egui::RichText::new(&f.name).strong().color(pal.ink));
                    }
                    ui.label(egui::RichText::new("Actions").strong().color(pal.ink));
                    ui.end_row();
                    for (orig_idx, r) in &matching {
                        for cell in *r {
                            ui.label(egui::RichText::new(cell).color(pal.ink_muted));
                        }
                        ui.horizontal(|ui| {
                            if state.db_confirm_delete == Some(*orig_idx) {
                                if ui
                                    .add(
                                        egui::Button::new(egui::RichText::new("Confirm").size(11.0).color(Color32::WHITE))
                                            .fill(pal.danger)
                                            .corner_radius(CornerRadius::same(5)),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    pending_delete = Some(*orig_idx);
                                }
                                if ui.small_button("Cancel").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    state.db_confirm_delete = None;
                                }
                            } else {
                                if ui.small_button("Edit").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    pending_edit = Some((*orig_idx, (*r).clone()));
                                }
                                if ui
                                    .small_button("Delete")
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    state.db_confirm_delete = Some(*orig_idx);
                                }
                            }
                        });
                        ui.end_row();
                    }
                });
                if matching.is_empty() {
                    ui.add_space(8.0);
                    muted_caption(
                        ui,
                        if q.is_empty() {
                            "No records yet. Use the form below to insert a row."
                        } else {
                            "No matching records found."
                        },
                        pal,
                    );
                }
            });
            if let Some((idx, buf)) = pending_edit {
                state.db_edit_row = Some(idx);
                state.db_edit_buf = buf;
                state.db_confirm_delete = None;
                state.db_error = None;
            }
            if let Some(del_idx) = pending_delete && del_idx < tbl.rows.len() {
                tbl.rows.remove(del_idx);
                if state.db_edit_row == Some(del_idx) {
                    state.db_edit_row = None;
                    state.db_edit_buf.clear();
                } else if let Some(ed) = state.db_edit_row && ed > del_idx {
                    state.db_edit_row = Some(ed - 1);
                }
                state.db_confirm_delete = None;
                dirty = true;
                status = Some("Deleted record".into());
            }
            if let Some(edit_idx) = state.db_edit_row && edit_idx < tbl.rows.len() {
                if state.db_edit_buf.len() != tbl.fields.len() {
                    state.db_edit_buf.resize(tbl.fields.len(), String::new());
                }
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Edit row:").size(11.5).strong().color(pal.accent));
                    for (idx, field) in tbl.fields.iter().enumerate() {
                        if matches!(field.kind, bharat_base::FieldType::Boolean) {
                            let mut checked = is_bool_true(&state.db_edit_buf[idx]);
                            if ui.checkbox(&mut checked, &field.name).changed() {
                                state.db_edit_buf[idx] = if checked { "true".into() } else { "false".into() };
                            }
                        } else {
                            let w = match field.kind {
                                bharat_base::FieldType::Number => 76.0,
                                _ => 150.0,
                            };
                            ui.add(egui::TextEdit::singleline(&mut state.db_edit_buf[idx]).hint_text(&field.name).desired_width(w));
                        }
                    }
                    if accent_button(ui, "Save", pal) {
                        let candidate: Vec<String> = state.db_edit_buf.iter().map(|s| s.trim().to_string()).collect();
                        let dup_pk = tbl.fields.iter().position(|f| f.primary_key).and_then(|pk_idx| {
                            let val = &candidate[pk_idx];
                            tbl.rows.iter().enumerate().any(|(ri, r)| ri != edit_idx && r.get(pk_idx) == Some(val)).then(|| val.clone())
                        });
                        if let Some(pk) = dup_pk {
                            state.db_error = Some(format!("duplicate primary key `{pk}`"));
                        } else {
                            tbl.rows[edit_idx] = candidate;
                            state.db_edit_row = None;
                            state.db_edit_buf.clear();
                            state.db_error = None;
                            dirty = true;
                            status = Some("Updated record".into());
                        }
                    }
                    if ui.button("Cancel").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        state.db_edit_row = None;
                        state.db_edit_buf.clear();
                    }
                });
            }
            ui.add_space(10.0);
            let mut submit_new = false;
            ui.horizontal_wrapped(|ui| {
                for (idx, field) in tbl.fields.iter().enumerate() {
                    if matches!(field.kind, bharat_base::FieldType::Boolean) {
                        let mut checked = is_bool_true(&state.db_new_row[idx]);
                        if ui.checkbox(&mut checked, &field.name).changed() {
                            state.db_new_row[idx] = if checked { "true".into() } else { "false".into() };
                            state.db_error = None;
                        }
                    } else {
                        let w = match field.kind {
                            bharat_base::FieldType::Number => 76.0,
                            _ => 160.0,
                        };
                        let resp = ui.add(egui::TextEdit::singleline(&mut state.db_new_row[idx]).hint_text(&field.name).desired_width(w));
                        if resp.changed() {
                            state.db_error = None;
                        }
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            submit_new = true;
                        }
                    }
                }
                if accent_button(ui, "+ Add Record", pal) || submit_new {
                    let new_row: Vec<String> = state
                        .db_new_row
                        .iter()
                        .enumerate()
                        .map(|(idx, s)| {
                            if matches!(tbl.fields[idx].kind, bharat_base::FieldType::Boolean) {
                                if is_bool_true(s) { "true".into() } else { "false".into() }
                            } else {
                                s.trim().to_string()
                            }
                        })
                        .collect();
                    match tbl.insert_row(new_row) {
                        Ok(()) => {
                            for cell in &mut state.db_new_row {
                                cell.clear();
                            }
                            state.db_error = None;
                            dirty = true;
                            status = Some("Inserted record".into());
                        }
                        Err(e) => state.db_error = Some(e),
                    }
                }
            });
            if let Some(err) = &state.db_error {
                ui.label(egui::RichText::new(err).size(11.0).color(pal.danger));
            }
        });
    if dirty {
        state.base_dirty = true;
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;
    use bharat_base::{FieldDef, FieldType};

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bharat-office-suite-test-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rfc4180_csv_quotes_commas_quotes_and_newlines() {
        let mut tbl = DbTable::new(
            "Vendors",
            vec![
                FieldDef { name: "Name, Legal".into(), kind: FieldType::Text, primary_key: false },
                FieldDef { name: "Note".into(), kind: FieldType::Text, primary_key: false },
                FieldDef { name: "Code".into(), kind: FieldType::Text, primary_key: false },
            ],
        );
        tbl.insert_row(vec![
            "ACME, \"India\"".into(),
            "Line1\nLine2\rEnd".into(),
            "GST18".into(),
        ])
        .unwrap();

        let csv = table_to_csv_rfc4180(&tbl);
        assert_eq!(
            csv,
            "\"Name, Legal\",Note,Code\n\"ACME, \"\"India\"\"\",\"Line1\nLine2\rEnd\",GST18\n"
        );
    }

    #[test]
    fn suite_json_round_trip_and_corrupt_backup() {
        let dir = unique_temp_dir("roundtrip");
        let mut state = SuiteState::load_from_dir(&dir);

        let pid = state.notebook.add_page(0, "Persisted Note", "Saved body");
        state.notes_dirty = true;
        let mid = state.mail.receive("a@b.in", "me@b.in", "Hello", "World");
        state.mail_dirty = true;
        state.db.tables[0]
            .insert_row(vec!["99".into(), "ACME, \"India\"".into(), "27ZZZZZ9999Z1Z9".into()])
            .unwrap();
        state.base_dirty = true;
        assert!(state.has_unsaved());

        state.save_store_to_dir(&dir);
        assert!(!state.has_unsaved());
        assert!(!state.notes_dirty && !state.mail_dirty && !state.base_dirty);

        let reloaded = SuiteState::load_from_dir(&dir);
        assert!(reloaded.notebook.sections[0].pages.iter().any(|p| p.id == pid && p.title == "Persisted Note"));
        assert!(reloaded.mail.messages.iter().any(|m| m.id == mid && m.subject == "Hello"));
        assert!(reloaded.db.tables[0].rows.iter().any(|r| r[0] == "99" && r[1] == "ACME, \"India\""));

        // Corrupt notes.json -> renamed to notes.json.bak and sample restored.
        fs::write(dir.join("notes.json"), "{bad json").unwrap();
        let recovered = SuiteState::load_from_dir(&dir);
        assert_eq!(recovered.notebook, Notebook::sample());
        assert_eq!(fs::read_to_string(dir.join("notes.json.bak")).unwrap(), "{bad json");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mail_folder_switch_reselects_valid_message() {
        let dir = unique_temp_dir("mail");
        let mut state = SuiteState::load_from_dir(&dir);
        let first_id = state.mail_selected.unwrap();
        state.mail.move_to(first_id, MailFolder::Archive);

        state.mail_folder = MailFolder::Archive;
        select_first_in_folder(&mut state);
        assert_eq!(state.mail_selected, Some(first_id));

        state.mail_folder = MailFolder::Trash;
        select_first_in_folder(&mut state);
        assert_eq!(state.mail_selected, None);

        let _ = fs::remove_dir_all(&dir);
    }
}
