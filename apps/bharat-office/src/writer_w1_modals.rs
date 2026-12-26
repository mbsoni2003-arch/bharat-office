//! Wave 1 Bharat Writer modals and view helpers:
//! - **W2**: Insert › Hyperlink dialog (`insert.link`, `insert.removeLink`, `link.targets`)
//! - **W1**: Chart Design › Edit Data dialog (`chart.editData`) with live mini chart preview
//! - **W6**: View › Window Switch Windows modal, compact Document Switcher bar, Split View peek, and Zoom dialog
//! - **W11**: Layout › Arrange Selection Pane modal (`arrange.selectionPane`, `select.objects`)

use bharat_design::{Palette, accent_button, section_header};
use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Key, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use serde_json::{Value, json};
use wordcraft_doc::StoryRef;
use wordcraft_doc::chart::ChartType;
use wordcraft_engine::Session;

/// Target inside the current document for Hyperlink › Place in This Document.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum LinkPlaceTarget {
    #[default]
    Top,
    Heading(u64),
    Bookmark(String),
}

/// One row parsed from `arrange.selectionPane`.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionPaneEntry {
    pub index: usize,
    pub kind: String,
    pub name: String,
    pub width_pt: f32,
    pub height_pt: f32,
    pub hidden: bool,
}

/// Actions returned from `show_writer_w1_modals` or `show_document_switcher_bar`.
#[derive(Clone, Debug, Default)]
pub struct WriterW1Outcome {
    pub run_cmds: Vec<(String, Value)>,
    pub switch_doc: Option<u64>,
    pub close_doc: Option<u64>,
    pub set_zoom: Option<u32>,
    pub status: Option<String>,
    pub request_new_doc_copy: bool,
    pub revision_bump: bool,
    pub invalidate_proof: bool,
}

/// One row parsed from `review.issues` or `review.spelling`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpellingIssueRow {
    pub word: String,
    pub kind: String,
    pub message: String,
    pub suggestions: Vec<String>,
    pub start: Value,
    pub end: Value,
}

/// Standard Word 2007 Mail Merge address field row for Match Fields dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchFieldRow {
    pub key: &'static str,
    pub label: &'static str,
    pub mapped_header: String,
}

const STANDARD_MATCH_FIELDS: &[(&str, &str)] = &[
    ("title", "Courtesy Title"),
    ("firstName", "First Name"),
    ("lastName", "Last Name"),
    ("company", "Company"),
    ("address", "Address 1"),
    ("city", "City"),
    ("state", "State"),
    ("postal", "Postal Code"),
    ("country", "Country or Region"),
];

/// Persistent UI state for Writer Wave 1 modals and Format Painter drag handling.
#[derive(Clone, Debug)]
pub struct WriterW1State {
    // ── W2: Hyperlink modal ────────────────────────────────────────────────
    pub link_open: bool,
    /// 0 = Web Page / Email / File, 1 = Place in This Document.
    pub link_mode: u8,
    pub link_text: String,
    pub link_url: String,
    pub link_screentip: String,
    pub link_has_existing: bool,
    pub link_place: LinkPlaceTarget,
    pub link_headings: Vec<(u64, u32, String)>,
    pub link_bookmarks: Vec<String>,
    pub link_feedback: String,

    // ── W1: Chart Data Editor modal ────────────────────────────────────────
    pub chart_open: bool,
    pub chart_type: ChartType,
    pub chart_title: String,
    pub chart_categories: Vec<String>,
    pub chart_series: Vec<(String, Vec<String>)>,
    pub chart_feedback: String,

    // ── W4: Format Painter drag-release tracker ────────────────────────────
    pub painter_pending_apply: bool,

    // ── W6: Switch Windows / Split / Zoom ──────────────────────────────────
    pub switch_windows_open: bool,
    pub split_view_active: bool,
    pub split_height: f32,
    pub zoom_open: bool,
    pub zoom_draft: u32,
    pub last_canvas_size: Vec2,

    // ── W11: Selection Pane ────────────────────────────────────────────────
    pub selection_pane_open: bool,
    pub selection_objects: Vec<SelectionPaneEntry>,
    pub selection_feedback: String,

    // ── Wave 3 · W7: Developer › Content Control Properties ────────────────
    pub control_props_open: bool,
    pub control_props_type: String,
    pub control_props_title: String,
    pub control_props_tag: String,
    pub control_props_lock_delete: bool,
    pub control_props_lock_edit: bool,
    pub control_props_feedback: String,

    // ── Wave 3 · W11: Mailings › Match Fields ──────────────────────────────
    pub match_fields_open: bool,
    pub match_fields_headers: Vec<String>,
    pub match_fields_rows: Vec<MatchFieldRow>,
    pub match_fields_overrides: Vec<(String, String)>,

    // ── Wave 3: Insert › Bookmark ──────────────────────────────────────────
    pub bookmark_open: bool,
    pub bookmark_name: String,
    pub bookmark_list: Vec<String>,
    pub bookmark_feedback: String,

    // ── Wave 3: Review › Spelling & Grammar ────────────────────────────────
    pub spelling_open: bool,
    pub spelling_current: Option<SpellingIssueRow>,
    pub spelling_issues: Vec<SpellingIssueRow>,
    pub spelling_replace: String,
    pub spelling_selected_sugg: Option<usize>,
    pub spelling_done: bool,
    pub spelling_feedback: String,

    // ── Wave 3: Review › Thesaurus ─────────────────────────────────────────
    pub thesaurus_open: bool,
    pub thesaurus_query: String,
    pub thesaurus_word: String,
    pub thesaurus_synonyms: Vec<String>,
    pub thesaurus_selected: Option<usize>,
    pub thesaurus_feedback: String,
}

impl Default for WriterW1State {
    fn default() -> Self {
        Self {
            link_open: false,
            link_mode: 0,
            link_text: String::new(),
            link_url: String::new(),
            link_screentip: String::new(),
            link_has_existing: false,
            link_place: LinkPlaceTarget::Top,
            link_headings: Vec::new(),
            link_bookmarks: Vec::new(),
            link_feedback: String::new(),

            chart_open: false,
            chart_type: ChartType::Column,
            chart_title: String::new(),
            chart_categories: Vec::new(),
            chart_series: Vec::new(),
            chart_feedback: String::new(),

            painter_pending_apply: false,

            switch_windows_open: false,
            split_view_active: false,
            split_height: 150.0,
            zoom_open: false,
            zoom_draft: 110,
            last_canvas_size: Vec2::new(820.0, 620.0),

            selection_pane_open: false,
            selection_objects: Vec::new(),
            selection_feedback: String::new(),

            control_props_open: false,
            control_props_type: String::new(),
            control_props_title: String::new(),
            control_props_tag: String::new(),
            control_props_lock_delete: false,
            control_props_lock_edit: false,
            control_props_feedback: String::new(),

            match_fields_open: false,
            match_fields_headers: Vec::new(),
            match_fields_rows: Vec::new(),
            match_fields_overrides: Vec::new(),

            bookmark_open: false,
            bookmark_name: String::new(),
            bookmark_list: Vec::new(),
            bookmark_feedback: String::new(),

            spelling_open: false,
            spelling_current: None,
            spelling_issues: Vec::new(),
            spelling_replace: String::new(),
            spelling_selected_sugg: None,
            spelling_done: false,
            spelling_feedback: String::new(),

            thesaurus_open: false,
            thesaurus_query: String::new(),
            thesaurus_word: String::new(),
            thesaurus_synonyms: Vec::new(),
            thesaurus_selected: None,
            thesaurus_feedback: String::new(),
        }
    }
}

impl WriterW1State {
    /// Open Insert › Hyperlink dialog seeded from current selection, existing link, and `link.targets`.
    pub fn open_hyperlink(&mut self, session: &mut Session) {
        self.link_open = true;
        self.link_feedback.clear();
        self.link_text = session.selected_text();
        self.link_url.clear();
        self.link_screentip.clear();
        self.link_has_existing = false;
        self.link_mode = 0;
        self.link_place = LinkPlaceTarget::Top;

        let (start, _) = session.sel.ordered();
        if let Some(para) = session.doc.para_at(&start) {
            let link_opt = para
                .props_of_char(start.off)
                .link
                .clone()
                .or_else(|| {
                    if start.off > 0 {
                        para.props_of_char(start.off.saturating_sub(1)).link.clone()
                    } else {
                        None
                    }
                });
            if let Some(existing) = link_opt {
                self.link_has_existing = true;
                if existing == "#_top" {
                    self.link_mode = 1;
                    self.link_place = LinkPlaceTarget::Top;
                } else if let Some(anchor) = existing.strip_prefix('#') {
                    self.link_mode = 1;
                    self.link_place = LinkPlaceTarget::Bookmark(anchor.to_string());
                } else {
                    self.link_mode = 0;
                    self.link_url = existing;
                }
            }
        }

        self.link_headings.clear();
        self.link_bookmarks.clear();
        if let Ok(targets) = session.run("link.targets", &json!({})) {
            if let Some(arr) = targets.get("headings").and_then(Value::as_array) {
                for h in arr {
                    let block = h.get("block").and_then(Value::as_u64).unwrap_or(0);
                    let level = h.get("level").and_then(Value::as_u64).unwrap_or(1) as u32;
                    let text = h.get("text").and_then(Value::as_str).unwrap_or("Heading").to_string();
                    self.link_headings.push((block, level, text));
                }
            }
            if let Some(arr) = targets.get("bookmarks").and_then(Value::as_array) {
                for b in arr {
                    if let Some(name) = b.as_str() {
                        self.link_bookmarks.push(name.to_string());
                    }
                }
            }
        }
    }

    /// Open Chart Design › Edit Data seeded from the currently selected chart's `ChartSpec`.
    pub fn open_chart_data(&mut self, session: &Session) -> Result<(), String> {
        let Some(spec) = wordcraft_engine::cmd::chart::selected_chart(session) else {
            return Err("Select an editable chart first to edit its data.".into());
        };
        self.chart_type = spec.kind;
        self.chart_title = spec.title.clone().unwrap_or_default();
        self.chart_categories = if spec.categories.is_empty() {
            vec!["Category 1".into(), "Category 2".into(), "Category 3".into()]
        } else {
            spec.categories.clone()
        };
        let n_cats = self.chart_categories.len();
        self.chart_series = if spec.series.is_empty() {
            vec![("Series 1".into(), vec!["10".into(); n_cats])]
        } else {
            spec.series
                .iter()
                .map(|s| {
                    let mut vals: Vec<String> = (0..n_cats)
                        .map(|i| match s.values.get(i).copied().flatten() {
                            Some(v) if v.fract().abs() < 1e-9 => format!("{v:.0}"),
                            Some(v) => format!("{v}"),
                            None => String::new(),
                        })
                        .collect();
                    vals.resize(n_cats, String::new());
                    (s.name.clone(), vals)
                })
                .collect()
        };
        self.chart_feedback.clear();
        self.chart_open = true;
        Ok(())
    }

    /// Populate Selection Pane entries from the JSON returned by `arrange.selectionPane`.
    pub fn load_selection_pane(&mut self, val: &Value) -> usize {
        self.selection_objects.clear();
        let arr = val
            .as_array()
            .or_else(|| val.get("objects").and_then(Value::as_array));
        if let Some(items) = arr {
            for (fallback_idx, item) in items.iter().enumerate() {
                let index = item
                    .get("index")
                    .and_then(Value::as_u64)
                    .map(|n| n as usize)
                    .unwrap_or(fallback_idx);
                let kind = item
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("object")
                    .to_string();
                let name = item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Object")
                    .to_string();
                let (width_pt, height_pt) = item
                    .get("size")
                    .and_then(Value::as_array)
                    .map(|sz| {
                        let w = sz.first().and_then(Value::as_f64).unwrap_or(0.0) as f32;
                        let h = sz.get(1).and_then(Value::as_f64).unwrap_or(0.0) as f32;
                        (w, h)
                    })
                    .unwrap_or((0.0, 0.0));
                let hidden = item.get("hidden").and_then(Value::as_bool).unwrap_or(false);
                self.selection_objects.push(SelectionPaneEntry {
                    index,
                    kind,
                    name,
                    width_pt,
                    height_pt,
                    hidden,
                });
            }
        }
        self.selection_feedback.clear();
        self.selection_pane_open = true;
        self.selection_objects.len()
    }

    pub fn open_zoom(&mut self, current_zoom: u32) {
        self.zoom_draft = current_zoom.clamp(50, 200);
        self.zoom_open = true;
    }

    // ── Wave 3 openers ─────────────────────────────────────────────────────

    /// Open Developer › Content Control Properties seeded from `developer.control`.
    pub fn open_control_props(&mut self, session: &mut Session) -> Result<(), String> {
        let val = session
            .run("developer.control", &json!({}))
            .map_err(|e| format!("{e}"))?;
        self.control_props_type = val
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("control")
            .to_string();
        self.control_props_title = val
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        self.control_props_tag = val
            .get("tag")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        self.control_props_lock_delete = val
            .get("lockDelete")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.control_props_lock_edit = val
            .get("lockEdit")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.control_props_feedback.clear();
        self.control_props_open = true;
        Ok(())
    }

    /// Open Mailings › Match Fields seeded from `mailings.matchFields`.
    pub fn open_match_fields(&mut self, session: &mut Session) {
        let val = session
            .run("mailings.matchFields", &json!({}))
            .unwrap_or_else(|_| json!({"fields": [], "address": {}}));
        let headers: Vec<String> = val
            .get("fields")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let addr = val.get("address");
        let rows = STANDARD_MATCH_FIELDS
            .iter()
            .map(|&(key, label)| {
                let override_hdr = self
                    .match_fields_overrides
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, h)| h.as_str())
                    .filter(|h| h.is_empty() || headers.iter().any(|x| x == *h));
                let mapped_header = match override_hdr {
                    Some(h) => h.to_string(),
                    None => addr
                        .and_then(|o| o.get(key))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                };
                MatchFieldRow {
                    key,
                    label,
                    mapped_header,
                }
            })
            .collect();
        self.match_fields_headers = headers;
        self.match_fields_rows = rows;
        self.match_fields_open = true;
    }

    /// Refresh visible bookmark names (excluding hidden `_` bookmarks).
    pub fn refresh_bookmarks(&mut self, session: &Session) {
        let mut names = Vec::new();
        for (name, _) in session.doc.bookmarks() {
            if !name.starts_with('_') && !names.contains(&name) {
                names.push(name);
            }
        }
        self.bookmark_list = names;
    }

    /// Open Insert › Bookmark dialog seeded with existing bookmarks.
    pub fn open_bookmark(&mut self, session: &Session) {
        self.refresh_bookmarks(session);
        self.bookmark_feedback.clear();
        self.bookmark_open = true;
    }

    /// Open Review › Spelling & Grammar dialog and select the first proofing issue.
    pub fn open_spelling(&mut self, session: &mut Session) {
        self.spelling_feedback.clear();
        self.spelling_open = true;
        self.advance_spelling(session, true);
    }

    fn reload_spelling_issues(&mut self, session: &mut Session) {
        self.spelling_issues.clear();
        if let Ok(Value::Array(arr)) = session.run("review.issues", &json!({})) {
            for item in arr {
                if let Some(row) = parse_spelling_issue(&item) {
                    self.spelling_issues.push(row);
                }
            }
        }
    }

    fn advance_spelling(&mut self, session: &mut Session, wrap: bool) {
        match session.run("review.spelling", &json!({"wrap": wrap})) {
            Ok(val) => {
                if val.get("done").and_then(Value::as_bool) == Some(true) {
                    self.spelling_current = None;
                    self.spelling_done = true;
                    self.spelling_replace.clear();
                    self.spelling_selected_sugg = None;
                } else if let Some(row) = parse_spelling_issue(&val) {
                    self.spelling_done = false;
                    self.spelling_selected_sugg = if row.suggestions.is_empty() { None } else { Some(0) };
                    self.spelling_replace = row
                        .suggestions
                        .first()
                        .cloned()
                        .unwrap_or_else(|| row.word.clone());
                    self.spelling_current = Some(row);
                } else {
                    self.spelling_current = None;
                    self.spelling_done = true;
                    self.spelling_replace.clear();
                    self.spelling_selected_sugg = None;
                }
            }
            Err(e) => {
                self.spelling_feedback = format!("{e}");
            }
        }
        self.reload_spelling_issues(session);
    }

    /// Open Review › Thesaurus dialog seeded with the word at the caret.
    pub fn open_thesaurus(&mut self, session: &mut Session) {
        self.thesaurus_feedback.clear();
        self.thesaurus_selected = None;
        self.thesaurus_open = true;
        match session.run("review.thesaurus", &json!({})) {
            Ok(val) => self.apply_thesaurus_result(&val),
            Err(_) => {
                self.thesaurus_word.clear();
                self.thesaurus_synonyms.clear();
                self.thesaurus_feedback = "Select a word or type one above to look up synonyms.".into();
            }
        }
    }

    fn lookup_thesaurus(&mut self, session: &mut Session, word: &str) {
        let trimmed = word.trim();
        if trimmed.is_empty() {
            self.thesaurus_feedback = "Enter a word to look up.".into();
            return;
        }
        self.thesaurus_query = trimmed.to_string();
        self.thesaurus_selected = None;
        self.thesaurus_feedback.clear();
        match session.run("review.thesaurus", &json!({"word": trimmed})) {
            Ok(val) => self.apply_thesaurus_result(&val),
            Err(e) => self.thesaurus_feedback = format!("{e}"),
        }
    }

    fn apply_thesaurus_result(&mut self, val: &Value) {
        let word = val
            .get("word")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let synonyms: Vec<String> = val
            .get("synonyms")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        self.thesaurus_query = word.clone();
        self.thesaurus_word = word;
        self.thesaurus_selected = if synonyms.is_empty() { None } else { Some(0) };
        if synonyms.is_empty() && !self.thesaurus_word.is_empty() {
            self.thesaurus_feedback = format!("No synonyms found for \"{}\".", self.thesaurus_word);
        } else {
            self.thesaurus_feedback.clear();
        }
        self.thesaurus_synonyms = synonyms;
    }
}

fn parse_spelling_issue(val: &Value) -> Option<SpellingIssueRow> {
    let word = val.get("text").and_then(Value::as_str)?.to_string();
    let kind = val
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("spelling")
        .to_string();
    let message = val
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let suggestions = val
        .get("suggestions")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default();
    Some(SpellingIssueRow {
        word,
        kind,
        message,
        suggestions,
        start: val.get("start").cloned().unwrap_or(Value::Null),
        end: val.get("end").cloned().unwrap_or(Value::Null),
    })
}

/// Compact Document Switcher bar displayed above the Writer canvas whenever >1 document is open
/// (e.g. after Mail Merge Finish, Envelopes, Labels, Compare/Combine, or New Window).
pub fn show_document_switcher_bar(
    ui: &mut Ui,
    pal: &Palette,
    session: &Session,
    state: &mut WriterW1State,
) -> WriterW1Outcome {
    let mut out = WriterW1Outcome::default();
    let docs = session.documents();
    if docs.len() <= 1 {
        return out;
    }

    let bar_h = 30.0;
    let frame = egui::Frame::NONE
        .fill(pal.card_alt)
        .inner_margin(egui::Margin::symmetric(10, 4))
        .stroke(Stroke::new(1.0, pal.divider));
    frame.show(ui, |ui| {
        ui.set_min_height(bar_h - 8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                RichText::new("Open Docs:")
                    .size(11.0)
                    .strong()
                    .color(pal.ink_muted),
            );
            for doc in &docs {
                let label = if doc.dirty {
                    format!("{} *", doc.title)
                } else {
                    doc.title.clone()
                };
                let fill = if doc.active { pal.accent_soft } else { pal.card };
                let border = if doc.active { pal.accent } else { pal.border };
                let txt_col = if doc.active { pal.accent } else { pal.ink };

                let resp = ui.add(
                    egui::Button::new(RichText::new(&label).size(11.2).strong().color(txt_col))
                        .fill(fill)
                        .stroke(Stroke::new(1.0, border))
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0, 21.0)),
                );
                if resp
                    .on_hover_text(
                        doc.path
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "Unsaved document — click to switch".into()),
                    )
                    .clicked()
                    && !doc.active
                {
                    out.switch_doc = Some(doc.id);
                }

                if !doc.active
                    && ui
                        .add(
                            egui::Button::new(RichText::new("×").size(10.5).color(pal.ink_muted))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(16.0, 20.0)),
                        )
                        .on_hover_text(format!("Close {}", doc.title))
                        .clicked()
                {
                    out.close_doc = Some(doc.id);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Switch Windows…")
                                .size(11.0)
                                .color(pal.ink_muted),
                        )
                        .fill(pal.card)
                        .stroke(Stroke::new(1.0, pal.border))
                        .corner_radius(CornerRadius::same(5))
                        .min_size(Vec2::new(0.0, 21.0)),
                    )
                    .clicked()
                {
                    state.switch_windows_open = true;
                }
            });
        });
    });

    out
}

/// Compact read-only Split View peek pane rendered above the main editor when `view.split` is on.
pub fn show_split_preview(
    ui: &mut Ui,
    pal: &Palette,
    session: &Session,
    state: &mut WriterW1State,
) {
    if !state.split_view_active {
        return;
    }
    let h = state.split_height.clamp(96.0, 260.0);
    egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .inner_margin(egui::Margin::symmetric(14, 8))
        .show(ui, |ui| {
            ui.set_max_height(h);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("SPLIT VIEW — Reference Peek")
                        .size(10.5)
                        .strong()
                        .color(pal.accent),
                );
                ui.label(
                    RichText::new("Scroll independently while editing below")
                        .size(10.5)
                        .color(pal.ink_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Remove Split").size(10.5).color(pal.ink))
                                .fill(pal.card_alt)
                                .stroke(Stroke::new(1.0, pal.border))
                                .corner_radius(CornerRadius::same(5)),
                        )
                        .clicked()
                    {
                        state.split_view_active = false;
                    }
                    if ui.small_button("−").on_hover_text("Shrink split pane").clicked() {
                        state.split_height = (state.split_height - 28.0).max(96.0);
                    }
                    if ui.small_button("+").on_hover_text("Expand split pane").clicked() {
                        state.split_height = (state.split_height + 28.0).min(260.0);
                    }
                });
            });
            ui.add_space(4.0);
            ScrollArea::vertical()
                .id_salt("bo-w1-split-scroll")
                .max_height((h - 38.0).max(48.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let paths = session.doc.para_paths(StoryRef::Body);
                    let mut shown = 0usize;
                    for p in paths.iter().take(120) {
                        if let Some(para) = session.doc.para(StoryRef::Body, p) {
                            let txt = para.text.trim();
                            if !txt.is_empty() {
                                let clean: String = txt
                                    .chars()
                                    .filter(|c| *c != wordcraft_doc::para::OBJ)
                                    .collect();
                                if !clean.trim().is_empty() {
                                    ui.label(
                                        RichText::new(clean)
                                            .size(11.8)
                                            .color(pal.ink),
                                    );
                                    shown += 1;
                                }
                            }
                        }
                    }
                    if shown == 0 {
                        ui.label(
                            RichText::new("(Document is empty — start typing below)")
                                .size(11.2)
                                .italics()
                                .color(pal.ink_muted),
                        );
                    }
                });
        });
    ui.add_space(4.0);
}

/// Render all open Wave 1 Writer modals alongside `modals::show_modals`.
pub fn show_writer_w1_modals(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    state: &mut WriterW1State,
    current_zoom: u32,
) -> WriterW1Outcome {
    let mut out = WriterW1Outcome::default();
    if state.link_open {
        show_hyperlink_modal(ctx, pal, state, &mut out);
    }
    if state.chart_open {
        show_chart_data_modal(ctx, pal, state, &mut out);
    }
    if state.switch_windows_open {
        show_switch_windows_modal(ctx, pal, session, state, &mut out);
    }
    if state.zoom_open {
        show_zoom_modal(ctx, pal, session, state, current_zoom, &mut out);
    }
    if state.selection_pane_open {
        show_selection_pane_modal(ctx, pal, state, &mut out);
    }
    if state.control_props_open {
        show_control_props_modal(ctx, pal, state, &mut out);
    }
    if state.match_fields_open {
        show_match_fields_modal(ctx, pal, state, &mut out);
    }
    if state.bookmark_open {
        show_bookmark_modal(ctx, pal, session, state, &mut out);
    }
    if state.spelling_open {
        show_spelling_modal(ctx, pal, session, state, &mut out);
    }
    if state.thesaurus_open {
        show_thesaurus_modal(ctx, pal, session, state, &mut out);
    }
    out
}

fn modal_frame(pal: &Palette) -> egui::Frame {
    egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(16))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: pal.shadow,
        })
}

fn secondary_button(ui: &mut Ui, label: &str, pal: &Palette) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).size(12.0).color(pal.ink))
            .fill(pal.card_alt)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 28.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

fn danger_button(ui: &mut Ui, label: &str, enabled: bool, pal: &Palette) -> bool {
    let col = if enabled { pal.danger } else { pal.ink_muted };
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).size(12.0).color(col))
            .fill(pal.card_alt)
            .stroke(Stroke::new(
                1.0,
                if enabled {
                    pal.danger.gamma_multiply(0.55)
                } else {
                    pal.divider
                },
            ))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 28.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

// ─────────────────────────────────────────────────────────────────────────────
// W2: Insert › Hyperlink Modal
// ─────────────────────────────────────────────────────────────────────────────

fn show_hyperlink_modal(
    ctx: &egui::Context,
    pal: &Palette,
    state: &mut WriterW1State,
    out: &mut WriterW1Outcome,
) {
    let mut keep_open = true;
    let esc_pressed = ctx.input(|i| i.key_pressed(Key::Escape));
    if esc_pressed {
        state.link_open = false;
        return;
    }

    egui::Window::new(RichText::new("Insert Hyperlink").strong().color(pal.ink))
        .id(Id::unique("bo-w1-hyperlink-modal"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(470.0, 320.0))
        .frame(modal_frame(pal))
        .open(&mut keep_open)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (idx, lbl) in [(0u8, "Web Page / Email / File"), (1u8, "Place in This Document")] {
                    let active = state.link_mode == idx;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(lbl)
                                    .size(11.8)
                                    .strong()
                                    .color(if active { pal.accent } else { pal.ink_muted }),
                            )
                            .fill(if active { pal.accent_soft } else { pal.card_alt })
                            .stroke(Stroke::new(1.0, if active { pal.accent } else { pal.border }))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(0.0, 26.0)),
                        )
                        .clicked()
                    {
                        state.link_mode = idx;
                        state.link_feedback.clear();
                    }
                }
            });

            ui.add_space(10.0);
            section_header(ui, "LINK DETAILS", "", pal);

            egui::Grid::new(Id::unique("bo-w1-link-grid"))
                .num_columns(2)
                .spacing([10.0, 8.0])
                .min_col_width(96.0)
                .show(ui, |ui| {
                    ui.label(RichText::new("Text to display:").size(12.0).color(pal.ink));
                    ui.add(
                        TextEdit::singleline(&mut state.link_text)
                            .desired_width(310.0)
                            .hint_text("Leave blank to use address or selection"),
                    );
                    ui.end_row();

                    if state.link_mode == 0 {
                        ui.label(RichText::new("Address / URL:").size(12.0).color(pal.ink));
                        ui.add(
                            TextEdit::singleline(&mut state.link_url)
                                .desired_width(310.0)
                                .hint_text("https://example.com or mailto:name@domain.in"),
                        );
                        ui.end_row();
                    }

                    ui.label(RichText::new("ScreenTip:").size(12.0).color(pal.ink));
                    ui.add(
                        TextEdit::singleline(&mut state.link_screentip)
                            .desired_width(310.0)
                            .hint_text("Optional hover tooltip (UI note)"),
                    )
                    .on_hover_text("Optional descriptive tip shown in this dialog");
                    ui.end_row();
                });

            if state.link_mode == 1 {
                ui.add_space(8.0);
                section_header(ui, "SELECT A PLACE IN THIS DOCUMENT", "", pal);
                ScrollArea::vertical()
                    .id_salt("bo-w1-link-targets")
                    .max_height(115.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let is_top = state.link_place == LinkPlaceTarget::Top;
                        if ui
                            .selectable_label(is_top, RichText::new("Top of the Document").size(12.0))
                            .clicked()
                        {
                            state.link_place = LinkPlaceTarget::Top;
                        }
                        if !state.link_headings.is_empty() {
                            ui.add_space(4.0);
                            ui.label(RichText::new("Headings").size(10.8).strong().color(pal.ink_muted));
                            for (block, level, text) in &state.link_headings {
                                let indent = "  ".repeat(level.saturating_sub(1) as usize);
                                let sel = state.link_place == LinkPlaceTarget::Heading(*block);
                                if ui
                                    .selectable_label(
                                        sel,
                                        RichText::new(format!("{indent}H{level} · {text}")).size(11.8),
                                    )
                                    .clicked()
                                {
                                    state.link_place = LinkPlaceTarget::Heading(*block);
                                }
                            }
                        }
                        if !state.link_bookmarks.is_empty() {
                            ui.add_space(4.0);
                            ui.label(RichText::new("Bookmarks").size(10.8).strong().color(pal.ink_muted));
                            for bm in &state.link_bookmarks {
                                let sel = state.link_place == LinkPlaceTarget::Bookmark(bm.clone());
                                if ui
                                    .selectable_label(sel, RichText::new(format!("🔖 {bm}")).size(11.8))
                                    .clicked()
                                {
                                    state.link_place = LinkPlaceTarget::Bookmark(bm.clone());
                                }
                            }
                        }
                    });
            } else {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Tip: Enter a web URL (https://…), email (mailto:…), or file path.")
                        .size(10.8)
                        .color(pal.ink_muted),
                );
            }

            if !state.link_feedback.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(&state.link_feedback).size(11.2).color(pal.danger));
            }

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if danger_button(ui, "Remove Link", state.link_has_existing, pal) {
                    out.run_cmds.push(("insert.removeLink".into(), json!({})));
                    out.status = Some("Hyperlink removed".into());
                    state.link_open = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, "Apply Link", pal) {
                        let mut params = serde_json::Map::new();
                        let text_trimmed = state.link_text.trim();
                        if !text_trimmed.is_empty() {
                            params.insert("text".into(), json!(text_trimmed));
                        }
                        if state.link_mode == 0 {
                            let raw_url = state.link_url.trim();
                            if raw_url.is_empty() {
                                state.link_feedback = "Enter a URL or switch to Place in This Document.".into();
                            } else {
                                let url = if raw_url.contains("://")
                                    || raw_url.starts_with("mailto:")
                                    || raw_url.starts_with('#')
                                    || raw_url.starts_with('/')
                                {
                                    raw_url.to_string()
                                } else if raw_url.contains('@') && !raw_url.contains(' ') {
                                    format!("mailto:{raw_url}")
                                } else {
                                    format!("https://{raw_url}")
                                };
                                params.insert("url".into(), json!(url));
                                out.run_cmds.push(("insert.link".into(), Value::Object(params)));
                                let tip_note = if state.link_screentip.trim().is_empty() {
                                    String::new()
                                } else {
                                    format!(" ({})", state.link_screentip.trim())
                                };
                                out.status = Some(format!("Linked to {url}{tip_note}"));
                                state.link_open = false;
                            }
                        } else {
                            match &state.link_place {
                                LinkPlaceTarget::Top => {
                                    params.insert("top".into(), json!(true));
                                }
                                LinkPlaceTarget::Heading(block) => {
                                    params.insert("heading".into(), json!(*block));
                                }
                                LinkPlaceTarget::Bookmark(name) => {
                                    params.insert("bookmark".into(), json!(name));
                                }
                            }
                            out.run_cmds.push(("insert.link".into(), Value::Object(params)));
                            out.status = Some("Internal document link inserted".into());
                            state.link_open = false;
                        }
                    }
                    if secondary_button(ui, "Cancel", pal) {
                        state.link_open = false;
                    }
                });
            });
        });

    if !keep_open {
        state.link_open = false;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// W1: Chart Design › Edit Data Modal + Live Mini Preview
// ─────────────────────────────────────────────────────────────────────────────

const SERIES_COLORS: [Color32; 6] = [
    Color32::from_rgb(0x25, 0x63, 0xEB),
    Color32::from_rgb(0xEA, 0x58, 0x0C),
    Color32::from_rgb(0x16, 0xA3, 0x4A),
    Color32::from_rgb(0x93, 0x33, 0xEA),
    Color32::from_rgb(0x08, 0x91, 0xB2),
    Color32::from_rgb(0xDC, 0x26, 0x26),
];

fn show_chart_data_modal(
    ctx: &egui::Context,
    pal: &Palette,
    state: &mut WriterW1State,
    out: &mut WriterW1Outcome,
) {
    let mut keep_open = true;
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.chart_open = false;
        return;
    }

    egui::Window::new(
        RichText::new(format!("Edit Chart Data — {}", state.chart_type.label()))
            .strong()
            .color(pal.ink),
    )
    .id(Id::unique("bo-w1-chart-data-modal"))
    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
    .collapsible(false)
    .resizable(true)
    .default_size(Vec2::new(660.0, 480.0))
    .frame(modal_frame(pal))
    .open(&mut keep_open)
    .show(ctx, |ui| {
        ui.horizontal(|ui| {
            if secondary_button(ui, "+ Add Row", pal) {
                let next_n = state.chart_categories.len() + 1;
                state.chart_categories.push(format!("Category {next_n}"));
                for (_, vals) in &mut state.chart_series {
                    vals.push("0".into());
                }
            }
            if secondary_button(ui, "+ Add Series", pal) {
                let next_n = state.chart_series.len() + 1;
                let n_cats = state.chart_categories.len();
                state.chart_series.push((format!("Series {next_n}"), vec!["0".into(); n_cats]));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new("Leave a cell blank for a gap (null)")
                        .size(10.8)
                        .color(pal.ink_muted),
                );
            });
        });

        ui.add_space(8.0);
        section_header(ui, "DATA TABLE", "", pal);

        let mut remove_row: Option<usize> = None;
        let mut remove_series: Option<usize> = None;

        ScrollArea::both()
            .id_salt("bo-w1-chart-table-scroll")
            .max_height(210.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new(Id::unique("bo-w1-chart-grid"))
                    .striped(true)
                    .spacing([6.0, 5.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Category").size(11.5).strong().color(pal.ink_muted));
                        let s_len = state.chart_series.len();
                        for (si, (name, _)) in state.chart_series.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                let sw = SERIES_COLORS[si % SERIES_COLORS.len()];
                                let (dot_r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                                ui.painter().circle_filled(dot_r.center(), 4.0, sw);
                                ui.add(TextEdit::singleline(name).desired_width(92.0));
                                if s_len > 1
                                    && ui
                                        .small_button("×")
                                        .on_hover_text("Remove series")
                                        .clicked()
                                {
                                    remove_series = Some(si);
                                }
                            });
                        }
                        ui.label("");
                        ui.end_row();

                        let c_len = state.chart_categories.len();
                        for ri in 0..c_len {
                            ui.add(
                                TextEdit::singleline(&mut state.chart_categories[ri])
                                    .desired_width(120.0),
                            );
                            for (_, vals) in &mut state.chart_series {
                                if vals.len() <= ri {
                                    vals.resize(c_len, String::new());
                                }
                                let invalid = {
                                    let t = vals[ri].trim();
                                    !t.is_empty() && t.parse::<f64>().is_err()
                                };
                                let edit = TextEdit::singleline(&mut vals[ri])
                                    .desired_width(106.0)
                                    .hint_text("—");
                                let edit = if invalid {
                                    edit.text_color(pal.danger)
                                } else {
                                    edit
                                };
                                ui.add(edit);
                            }
                            if c_len > 1
                                && ui
                                    .small_button("×")
                                    .on_hover_text("Remove category row")
                                    .clicked()
                            {
                                remove_row = Some(ri);
                            } else {
                                ui.label("");
                            }
                            ui.end_row();
                        }
                    });
            });

        if let Some(si) = remove_series {
            if state.chart_series.len() > 1 {
                state.chart_series.remove(si);
            }
        }
        if let Some(ri) = remove_row {
            if state.chart_categories.len() > 1 {
                state.chart_categories.remove(ri);
                for (_, vals) in &mut state.chart_series {
                    if ri < vals.len() {
                        vals.remove(ri);
                    }
                }
            }
        }

        ui.add_space(10.0);
        section_header(ui, "LIVE PREVIEW", "", pal);
        let preview_h = 128.0;
        let (preview_rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width().max(240.0), preview_h),
            Sense::hover(),
        );
        paint_chart_mini_preview(ui, preview_rect, pal, state);

        if !state.chart_feedback.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new(&state.chart_feedback).size(11.2).color(pal.danger));
        }

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if accent_button(ui, "Apply Data", pal) {
                    let mut series_json = Vec::with_capacity(state.chart_series.len());
                    let mut bad_cell: Option<String> = None;
                    for (name, vals) in &state.chart_series {
                        let mut parsed = Vec::with_capacity(state.chart_categories.len());
                        for ri in 0..state.chart_categories.len() {
                            let raw = vals.get(ri).map(String::as_str).unwrap_or("").trim();
                            if raw.is_empty() {
                                parsed.push(Value::Null);
                            } else if let Ok(num) = raw.parse::<f64>() {
                                if num.is_finite() {
                                    parsed.push(json!(num));
                                } else {
                                    bad_cell = Some(format!("Non-finite number in '{name}' row {}", ri + 1));
                                    break;
                                }
                            } else {
                                bad_cell = Some(format!("Invalid number '{raw}' in '{name}' row {}", ri + 1));
                                break;
                            }
                        }
                        if bad_cell.is_some() {
                            break;
                        }
                        series_json.push(json!({
                            "name": name.trim(),
                            "values": parsed,
                        }));
                    }
                    if let Some(err) = bad_cell {
                        state.chart_feedback = err;
                    } else {
                        let cats: Vec<String> = state
                            .chart_categories
                            .iter()
                            .map(|c| c.trim().to_string())
                            .collect();
                        out.run_cmds.push((
                            "chart.editData".into(),
                            json!({
                                "data": {
                                    "categories": cats,
                                    "series": series_json,
                                }
                            }),
                        ));
                        out.status = Some("Chart data updated".into());
                        state.chart_open = false;
                    }
                }
                if secondary_button(ui, "Cancel", pal) {
                    state.chart_open = false;
                }
            });
        });
    });

    if !keep_open {
        state.chart_open = false;
    }
}

fn paint_chart_mini_preview(ui: &Ui, rect: Rect, pal: &Palette, state: &WriterW1State) {
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(7), pal.card_alt);
    painter.rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0, pal.divider),
        StrokeKind::Inside,
    );

    let plot = rect.shrink2(Vec2::new(28.0, 18.0));
    if plot.width() < 40.0 || plot.height() < 30.0 {
        return;
    }

    let n_cats = state.chart_categories.len().max(1);
    let n_ser = state.chart_series.len().max(1);
    let parsed: Vec<Vec<Option<f64>>> = state
        .chart_series
        .iter()
        .map(|(_, vals)| {
            (0..n_cats)
                .map(|i| {
                    vals.get(i)
                        .and_then(|s| s.trim().parse::<f64>().ok())
                        .filter(|v| v.is_finite())
                })
                .collect()
        })
        .collect();

    if state.chart_type.is_round() {
        let center = rect.center();
        let radius = (plot.height() * 0.45).min(42.0);
        let first = parsed.first();
        let total: f64 = first
            .map(|row| row.iter().filter_map(|v| *v).filter(|v| *v > 0.0).sum())
            .unwrap_or(0.0);
        if total <= 0.0 {
            painter.circle_stroke(center, radius, Stroke::new(1.5, pal.border));
            painter.text(
                center,
                Align2::CENTER_CENTER,
                "No positive values",
                FontId::proportional(10.5),
                pal.ink_muted,
            );
            return;
        }
        let mut ang = -std::f32::consts::FRAC_PI_2;
        if let Some(row) = first {
            for (ci, val_opt) in row.iter().enumerate() {
                let Some(val) = val_opt.filter(|v| *v > 0.0) else {
                    continue;
                };
                let sweep = (val / total) as f32 * std::f32::consts::TAU;
                let steps = ((sweep / 0.12).ceil() as usize).max(3);
                let color = SERIES_COLORS[ci % SERIES_COLORS.len()];
                for s in 0..steps {
                    let a0 = ang + sweep * (s as f32 / steps as f32);
                    let a1 = ang + sweep * ((s + 1) as f32 / steps as f32);
                    let p0 = Pos2::new(center.x + a0.cos() * radius, center.y + a0.sin() * radius);
                    let p1 = Pos2::new(center.x + a1.cos() * radius, center.y + a1.sin() * radius);
                    painter.add(egui::Shape::convex_polygon(
                        vec![center, p0, p1],
                        color,
                        Stroke::NONE,
                    ));
                }
                painter.line_segment(
                    [center, Pos2::new(center.x + ang.cos() * radius, center.y + ang.sin() * radius)],
                    Stroke::new(1.0, pal.card),
                );
                ang += sweep;
            }
        }
        if state.chart_type == ChartType::Doughnut {
            painter.circle_filled(center, radius * 0.48, pal.card_alt);
        }
        return;
    }

    let mut max_v = 1.0f64;
    let mut min_v = 0.0f64;
    for row in &parsed {
        for v in row.iter().flatten() {
            max_v = max_v.max(*v);
            min_v = min_v.min(*v);
        }
    }
    let span = (max_v - min_v).max(1e-6);
    let y_of = |v: f64| -> f32 {
        let t = ((v - min_v) / span) as f32;
        plot.max.y - t * plot.height()
    };

    // Subtle baseline & gridlines
    for frac in [0.0f32, 0.5, 1.0] {
        let y = plot.max.y - frac * plot.height();
        painter.line_segment(
            [Pos2::new(plot.min.x, y), Pos2::new(plot.max.x, y)],
            Stroke::new(1.0, pal.divider),
        );
    }

    match state.chart_type {
        ChartType::Bar | ChartType::BarStacked => {
            let group_h = plot.height() / n_cats as f32;
            let bar_h = (group_h * 0.72 / n_ser as f32).max(2.0);
            for ci in 0..n_cats {
                let g_top = plot.min.y + ci as f32 * group_h + group_h * 0.14;
                for si in 0..parsed.len() {
                    if let Some(v) = parsed[si].get(ci).copied().flatten() {
                        let w = (((v.max(0.0) - min_v.max(0.0)) / span) as f32 * plot.width()).max(2.0);
                        let y = g_top + si as f32 * bar_h;
                        painter.rect_filled(
                            Rect::from_min_max(Pos2::new(plot.min.x, y), Pos2::new(plot.min.x + w, y + bar_h - 1.0)),
                            CornerRadius::same(2),
                            SERIES_COLORS[si % SERIES_COLORS.len()],
                        );
                    }
                }
            }
        }
        ChartType::Line | ChartType::Area | ChartType::Scatter => {
            for (si, row) in parsed.iter().enumerate() {
                let col = SERIES_COLORS[si % SERIES_COLORS.len()];
                let mut prev: Option<Pos2> = None;
                for (ci, v_opt) in row.iter().enumerate() {
                    let x = if n_cats == 1 {
                        plot.center().x
                    } else {
                        plot.min.x + (ci as f32 / (n_cats - 1) as f32) * plot.width()
                    };
                    if let Some(v) = v_opt {
                        let pt = Pos2::new(x, y_of(*v));
                        if state.chart_type != ChartType::Scatter {
                            if let Some(p0) = prev {
                                painter.line_segment([p0, pt], Stroke::new(2.0, col));
                            }
                        }
                        painter.circle_filled(pt, 3.0, col);
                        prev = Some(pt);
                    } else {
                        prev = None;
                    }
                }
            }
        }
        _ => {
            let group_w = plot.width() / n_cats as f32;
            let bar_w = (group_w * 0.68 / n_ser as f32).max(3.0);
            let zero_y = y_of(0.0);
            for ci in 0..n_cats {
                let gx = plot.min.x + ci as f32 * group_w + group_w * 0.16;
                for si in 0..parsed.len() {
                    if let Some(v) = parsed[si].get(ci).copied().flatten() {
                        let vy = y_of(v);
                        let (top, bot) = if vy <= zero_y { (vy, zero_y) } else { (zero_y, vy) };
                        let x = gx + si as f32 * bar_w;
                        painter.rect_filled(
                            Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + bar_w - 1.5, bot)),
                            CornerRadius::same(2),
                            SERIES_COLORS[si % SERIES_COLORS.len()],
                        );
                    }
                }
            }
        }
    }

    // Category labels along bottom
    let step = (n_cats / 6).max(1);
    for (ci, label) in state.chart_categories.iter().enumerate() {
        if ci % step != 0 && ci != n_cats - 1 {
            continue;
        }
        let x = plot.min.x + (ci as f32 + 0.5) * (plot.width() / n_cats as f32);
        let short: String = label.chars().take(8).collect();
        painter.text(
            Pos2::new(x, rect.max.y - 8.0),
            Align2::CENTER_CENTER,
            short,
            FontId::proportional(9.5),
            pal.ink_muted,
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// W6: View › Window › Switch Windows Modal
// ─────────────────────────────────────────────────────────────────────────────

fn show_switch_windows_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &Session,
    state: &mut WriterW1State,
    out: &mut WriterW1Outcome,
) {
    let mut keep_open = true;
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.switch_windows_open = false;
        return;
    }

    egui::Window::new(RichText::new("Switch Windows").strong().color(pal.ink))
        .id(Id::unique("bo-w1-switch-windows-modal"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(430.0, 290.0))
        .frame(modal_frame(pal))
        .open(&mut keep_open)
        .show(ctx, |ui| {
            let docs = session.documents();
            section_header(ui, &format!("OPEN DOCUMENTS ({})", docs.len()), "", pal);

            ScrollArea::vertical()
                .id_salt("bo-w1-switch-list")
                .max_height(180.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for doc in &docs {
                        egui::Frame::NONE
                            .fill(if doc.active { pal.accent_soft } else { pal.card_alt })
                            .stroke(Stroke::new(1.0, if doc.active { pal.accent } else { pal.divider }))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(egui::Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        let mut title = doc.title.clone();
                                        if doc.dirty {
                                            title.push_str("  • Unsaved");
                                        }
                                        ui.label(
                                            RichText::new(title)
                                                .size(12.2)
                                                .strong()
                                                .color(if doc.active { pal.accent } else { pal.ink }),
                                        );
                                        let sub = doc
                                            .path
                                            .as_ref()
                                            .map(|p| p.display().to_string())
                                            .unwrap_or_else(|| "In-memory document".into());
                                        ui.label(RichText::new(sub).size(10.5).color(pal.ink_muted));
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if doc.active {
                                            ui.label(
                                                RichText::new("Active")
                                                    .size(11.0)
                                                    .strong()
                                                    .color(pal.accent),
                                            );
                                        } else {
                                            if ui.small_button("×").on_hover_text("Close document").clicked() {
                                                out.close_doc = Some(doc.id);
                                            }
                                            if accent_button(ui, "Switch", pal) {
                                                out.switch_doc = Some(doc.id);
                                                state.switch_windows_open = false;
                                            }
                                        }
                                    });
                                });
                            });
                        ui.add_space(5.0);
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if secondary_button(ui, "New Window Copy", pal) {
                    out.request_new_doc_copy = true;
                    state.switch_windows_open = false;
                }
                if secondary_button(
                    ui,
                    if state.split_view_active { "Remove Split" } else { "Split View" },
                    pal,
                ) {
                    state.split_view_active = !state.split_view_active;
                    state.switch_windows_open = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, "Close", pal) {
                        state.switch_windows_open = false;
                    }
                });
            });
        });

    if !keep_open {
        state.switch_windows_open = false;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// W6: View › Zoom Dialog
// ─────────────────────────────────────────────────────────────────────────────

fn show_zoom_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    state: &mut WriterW1State,
    current_zoom: u32,
    out: &mut WriterW1Outcome,
) {
    let mut keep_open = true;
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.zoom_open = false;
        return;
    }

    let (page_w_pt, page_h_pt) = {
        let layout = session.layout();
        layout
            .pages
            .first()
            .map(|p| (p.w.max(100.0), p.h.max(100.0)))
            .unwrap_or((595.28, 841.89))
    };
    let avail_w = state.last_canvas_size.x.max(240.0);
    let avail_h = state.last_canvas_size.y.max(200.0);
    let page_width_pct = (((avail_w - 64.0) / page_w_pt) * 100.0).clamp(50.0, 200.0).round() as u32;
    let whole_page_pct = (((avail_w - 64.0) / page_w_pt).min((avail_h - 48.0) / page_h_pt) * 100.0)
        .clamp(50.0, 200.0)
        .round() as u32;

    egui::Window::new(RichText::new("Zoom").strong().color(pal.ink))
        .id(Id::unique("bo-w1-zoom-modal"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(340.0, 230.0))
        .frame(modal_frame(pal))
        .open(&mut keep_open)
        .show(ctx, |ui| {
            section_header(ui, "ZOOM TO", "", pal);
            ui.horizontal_wrapped(|ui| {
                for pct in [50u32, 75, 100, 125, 150, 200] {
                    let active = state.zoom_draft == pct;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("{pct}%"))
                                    .size(11.8)
                                    .strong()
                                    .color(if active { pal.accent } else { pal.ink }),
                            )
                            .fill(if active { pal.accent_soft } else { pal.card_alt })
                            .stroke(Stroke::new(1.0, if active { pal.accent } else { pal.border }))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(46.0, 26.0)),
                        )
                        .clicked()
                    {
                        state.zoom_draft = pct;
                    }
                }
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if secondary_button(ui, &format!("Page Width ({page_width_pct}%)"), pal) {
                    state.zoom_draft = page_width_pct;
                }
                if secondary_button(ui, &format!("Whole Page ({whole_page_pct}%)"), pal) {
                    state.zoom_draft = whole_page_pct;
                }
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Percent:").size(12.0).color(pal.ink));
                ui.add(egui::Slider::new(&mut state.zoom_draft, 50..=200).suffix("%"));
            });
            ui.label(
                RichText::new(format!("Current zoom: {current_zoom}%"))
                    .size(10.8)
                    .color(pal.ink_muted),
            );

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, "OK", pal) {
                        out.set_zoom = Some(state.zoom_draft.clamp(50, 200));
                        out.status = Some(format!("Zoom set to {}%", state.zoom_draft.clamp(50, 200)));
                        state.zoom_open = false;
                    }
                    if secondary_button(ui, "Cancel", pal) {
                        state.zoom_open = false;
                    }
                });
            });
        });

    if !keep_open {
        state.zoom_open = false;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// W11: Layout › Arrange › Selection Pane Modal
// ─────────────────────────────────────────────────────────────────────────────

fn show_selection_pane_modal(
    ctx: &egui::Context,
    pal: &Palette,
    state: &mut WriterW1State,
    out: &mut WriterW1Outcome,
) {
    let mut keep_open = true;
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.selection_pane_open = false;
        return;
    }

    egui::Window::new(RichText::new("Selection Pane").strong().color(pal.ink))
        .id(Id::unique("bo-w1-selection-pane-modal"))
        .anchor(Align2::RIGHT_TOP, Vec2::new(-24.0, 128.0))
        .collapsible(true)
        .resizable(true)
        .default_size(Vec2::new(320.0, 320.0))
        .frame(modal_frame(pal))
        .open(&mut keep_open)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(
                    ui,
                    &format!("OBJECTS ({})", state.selection_objects.len()),
                    "",
                    pal,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, "Refresh", pal) {
                        out.run_cmds.push(("arrange.selectionPane".into(), json!({})));
                    }
                });
            });
            ui.add_space(4.0);

            if state.selection_objects.is_empty() {
                egui::Frame::NONE
                    .fill(pal.card_alt)
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("No pictures, shapes, charts, or groups found in this document.")
                                .size(11.8)
                                .color(pal.ink_muted),
                        );
                    });
            } else {
                ScrollArea::vertical()
                    .id_salt("bo-w1-selection-objects-scroll")
                    .max_height(210.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for entry in &state.selection_objects {
                            egui::Frame::NONE
                                .fill(pal.card_alt)
                                .stroke(Stroke::new(1.0, pal.divider))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(egui::Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            let title = if entry.hidden {
                                                format!("{} (Hidden)", entry.name)
                                            } else {
                                                entry.name.clone()
                                            };
                                            ui.label(
                                                RichText::new(title)
                                                    .size(11.8)
                                                    .strong()
                                                    .color(if entry.hidden { pal.ink_muted } else { pal.ink }),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} · {:.0} × {:.0} pt",
                                                    entry.kind, entry.width_pt, entry.height_pt
                                                ))
                                                .size(10.3)
                                                .color(pal.ink_muted),
                                            );
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if accent_button(ui, "Select", pal) {
                                                out.run_cmds.push((
                                                    "select.objects".into(),
                                                    json!({"index": entry.index}),
                                                ));
                                                out.status = Some(format!("Selected {}", entry.name));
                                            }
                                        });
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });
            }

            if !state.selection_feedback.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(&state.selection_feedback).size(10.8).color(pal.ink_muted));
            }
        });

    if !keep_open {
        state.selection_pane_open = false;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wave 3 · W7: Developer › Content Control Properties Modal
// ─────────────────────────────────────────────────────────────────────────────

fn control_type_label(kind: &str) -> &str {
    match kind {
        "richText" => "Rich Text",
        "plainText" => "Plain Text",
        "checkBox" => "Check Box",
        "comboBox" => "Combo Box",
        "dropDown" => "Drop-Down List",
        "date" => "Date Picker",
        "picture" => "Picture",
        "repeatingSection" => "Repeating Section",
        other => other,
    }
}

fn show_control_props_modal(
    ctx: &egui::Context,
    pal: &Palette,
    state: &mut WriterW1State,
    out: &mut WriterW1Outcome,
) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.control_props_open = false;
        return;
    }

    let mut keep_open = true;
    let mut apply = false;

    egui::Window::new(RichText::new("Content Control Properties").strong().color(pal.ink))
        .id(Id::unique("bo-w3-control-props-modal"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(410.0, 260.0))
        .frame(modal_frame(pal))
        .open(&mut keep_open)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!("Type: {}", control_type_label(&state.control_props_type)))
                    .size(11.2)
                    .color(pal.ink_muted),
            );
            ui.add_space(10.0);
            section_header(ui, "GENERAL", "", pal);
            egui::Grid::new("bo-w3-control-props-grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Title:").size(12.0).color(pal.ink));
                    let resp = ui.add(
                        TextEdit::singleline(&mut state.control_props_title)
                            .hint_text("Display title")
                            .desired_width(275.0),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        apply = true;
                    }
                    ui.end_row();

                    ui.label(RichText::new("Tag:").size(12.0).color(pal.ink));
                    let resp = ui.add(
                        TextEdit::singleline(&mut state.control_props_tag)
                            .hint_text("Programmatic tag")
                            .desired_width(275.0),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        apply = true;
                    }
                    ui.end_row();
                });

            ui.add_space(12.0);
            section_header(ui, "LOCKING", "", pal);
            ui.checkbox(
                &mut state.control_props_lock_delete,
                RichText::new("Content control cannot be deleted").size(12.0).color(pal.ink),
            );
            ui.checkbox(
                &mut state.control_props_lock_edit,
                RichText::new("Contents cannot be edited").size(12.0).color(pal.ink),
            );

            if !state.control_props_feedback.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&state.control_props_feedback).size(11.0).color(pal.danger));
            }

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, "OK", pal) {
                        apply = true;
                    }
                    if secondary_button(ui, "Cancel", pal) {
                        state.control_props_open = false;
                    }
                });
            });
        });

    if apply {
        out.run_cmds.push((
            "developer.properties".into(),
            json!({
                "title": state.control_props_title.trim(),
                "tag": state.control_props_tag.trim(),
                "lockDelete": state.control_props_lock_delete,
                "lockEdit": state.control_props_lock_edit,
            }),
        ));
        out.status = Some("Updated content control properties".into());
        state.control_props_open = false;
    } else if !keep_open {
        state.control_props_open = false;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wave 3 · W11: Mailings › Match Fields Modal
// ─────────────────────────────────────────────────────────────────────────────

fn show_match_fields_modal(
    ctx: &egui::Context,
    pal: &Palette,
    state: &mut WriterW1State,
    out: &mut WriterW1Outcome,
) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.match_fields_open = false;
        return;
    }

    let mut keep_open = true;
    let mut apply = false;
    let matched_count = state
        .match_fields_rows
        .iter()
        .filter(|r| !r.mapped_header.is_empty())
        .count();

    egui::Window::new(RichText::new("Match Fields").strong().color(pal.ink))
        .id(Id::unique("bo-w3-match-fields-modal"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(460.0, 390.0))
        .frame(modal_frame(pal))
        .open(&mut keep_open)
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Map standard address fields to columns in your recipient list.")
                    .size(11.4)
                    .color(pal.ink_muted),
            );
            if state.match_fields_headers.is_empty() {
                ui.add_space(6.0);
                egui::Frame::NONE
                    .fill(pal.card_alt)
                    .stroke(Stroke::new(1.0, pal.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("No recipient list loaded yet — choose Mailings › Select Recipients first.")
                                .size(11.2)
                                .color(pal.ink_muted),
                        );
                    });
            }
            ui.add_space(10.0);
            section_header(
                ui,
                "ADDRESS COMPONENTS",
                &format!("{matched_count}/{} matched", state.match_fields_rows.len()),
                pal,
            );

            let headers = state.match_fields_headers.clone();
            ScrollArea::vertical()
                .id_salt("bo-w3-match-fields-scroll")
                .max_height(245.0)
                .show(ui, |ui| {
                    egui::Grid::new("bo-w3-match-fields-grid")
                        .num_columns(2)
                        .spacing([14.0, 7.0])
                        .min_col_width(150.0)
                        .show(ui, |ui| {
                            for row in &mut state.match_fields_rows {
                                ui.label(RichText::new(row.label).size(12.0).color(pal.ink));
                                let selected_text = if row.mapped_header.is_empty() {
                                    "(not matched)"
                                } else {
                                    row.mapped_header.as_str()
                                };
                                egui::ComboBox::from_id_salt(("bo-w3-mf-cb", row.key))
                                    .width(220.0)
                                    .selected_text(selected_text)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut row.mapped_header,
                                            String::new(),
                                            "(not matched)",
                                        );
                                        for h in &headers {
                                            ui.selectable_value(
                                                &mut row.mapped_header,
                                                h.clone(),
                                                h.as_str(),
                                            );
                                        }
                                    });
                                ui.end_row();
                            }
                        });
                });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, "OK", pal) {
                        apply = true;
                    }
                    if secondary_button(ui, "Cancel", pal) {
                        state.match_fields_open = false;
                    }
                });
            });
        });

    if apply {
        state.match_fields_overrides = state
            .match_fields_rows
            .iter()
            .map(|r| (r.key.to_string(), r.mapped_header.clone()))
            .collect();
        out.status = Some(format!(
            "Mail Merge: {matched_count}/{} address field(s) matched",
            state.match_fields_rows.len()
        ));
        state.match_fields_open = false;
    } else if !keep_open {
        state.match_fields_open = false;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wave 3: Insert › Bookmark Modal
// ─────────────────────────────────────────────────────────────────────────────

fn show_bookmark_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    state: &mut WriterW1State,
    out: &mut WriterW1Outcome,
) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.bookmark_open = false;
        return;
    }

    let mut keep_open = true;
    let mut do_add = false;
    let mut do_goto = false;
    let mut do_delete = false;

    let name_trimmed = state.bookmark_name.trim().to_string();
    let exists = state.bookmark_list.iter().any(|b| b == &name_trimmed);

    egui::Window::new(RichText::new("Bookmark").strong().color(pal.ink))
        .id(Id::unique("bo-w3-bookmark-modal"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(400.0, 320.0))
        .frame(modal_frame(pal))
        .open(&mut keep_open)
        .show(ctx, |ui| {
            ui.label(RichText::new("Bookmark name:").size(12.0).color(pal.ink));
            ui.add_space(3.0);
            let resp = ui.add(
                TextEdit::singleline(&mut state.bookmark_name)
                    .hint_text("e.g. ExecutiveSummary")
                    .desired_width(ui.available_width()),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !name_trimmed.is_empty() {
                do_add = true;
            }

            ui.add_space(10.0);
            section_header(
                ui,
                "EXISTING BOOKMARKS",
                &format!("{} total", state.bookmark_list.len()),
                pal,
            );

            egui::Frame::NONE
                .fill(pal.card_alt)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("bo-w3-bookmark-scroll")
                        .max_height(145.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if state.bookmark_list.is_empty() {
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("No bookmarks in this document yet.")
                                        .size(11.4)
                                        .italics()
                                        .color(pal.ink_muted),
                                );
                            } else {
                                let items = state.bookmark_list.clone();
                                for bm in items {
                                    let selected = bm == name_trimmed;
                                    let resp = ui.add_sized(
                                        Vec2::new(ui.available_width(), 24.0),
                                        egui::Button::new(
                                            RichText::new(&bm)
                                                .size(11.8)
                                                .color(if selected { pal.accent } else { pal.ink }),
                                        )
                                        .fill(if selected { pal.accent_soft } else { Color32::TRANSPARENT })
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(5)),
                                    );
                                    if resp.clicked() {
                                        state.bookmark_name = bm.clone();
                                        state.bookmark_feedback.clear();
                                    }
                                    if resp.double_clicked() {
                                        state.bookmark_name = bm;
                                        do_goto = true;
                                    }
                                }
                            }
                        });
                });

            if !state.bookmark_feedback.is_empty() {
                ui.add_space(5.0);
                ui.label(RichText::new(&state.bookmark_feedback).size(11.0).color(pal.ink_muted));
            }

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let add_enabled = !name_trimmed.is_empty();
                if ui.add_enabled(
                    add_enabled,
                    egui::Button::new(RichText::new("Add").size(12.0).strong().color(if add_enabled { pal.accent_ink } else { pal.ink_muted }))
                        .fill(if add_enabled { pal.accent } else { pal.card_alt })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(64.0, 28.0)),
                )
                .clicked()
                {
                    do_add = true;
                }
                if ui
                    .add_enabled(
                        exists,
                        egui::Button::new(RichText::new("Go To").size(12.0).color(if exists { pal.ink } else { pal.ink_muted }))
                            .fill(pal.card_alt)
                            .stroke(Stroke::new(1.0, pal.border))
                            .corner_radius(CornerRadius::same(7))
                            .min_size(Vec2::new(64.0, 28.0)),
                    )
                    .clicked()
                {
                    do_goto = true;
                }
                if danger_button(ui, "Delete", exists, pal) {
                    do_delete = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, "Close", pal) {
                        state.bookmark_open = false;
                    }
                });
            });
        });

    let target = state.bookmark_name.trim().to_string();
    if do_add && !target.is_empty() {
        match session.run("insert.bookmark", &json!({"name": target})) {
            Ok(_) => {
                state.refresh_bookmarks(session);
                state.bookmark_feedback = format!("Added bookmark '{target}'.");
                out.revision_bump = true;
                out.status = Some(format!("Added bookmark '{target}'"));
            }
            Err(e) => {
                state.bookmark_feedback = format!("{e}");
            }
        }
    } else if do_goto && !target.is_empty() {
        match session.run("edit.goTo", &json!({"bookmark": target})) {
            Ok(_) => {
                state.bookmark_feedback = format!("Moved to bookmark '{target}'.");
                out.revision_bump = true;
                out.status = Some(format!("Jumped to bookmark '{target}'"));
            }
            Err(e) => {
                state.bookmark_feedback = format!("{e}");
            }
        }
    } else if do_delete && !target.is_empty() {
        match session.run("insert.deleteBookmark", &json!({"name": target})) {
            Ok(_) => {
                state.refresh_bookmarks(session);
                state.bookmark_name.clear();
                state.bookmark_feedback = format!("Deleted bookmark '{target}'.");
                out.revision_bump = true;
                out.status = Some(format!("Deleted bookmark '{target}'"));
            }
            Err(e) => {
                state.bookmark_feedback = format!("{e}");
            }
        }
    }

    if !keep_open {
        state.bookmark_open = false;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wave 3: Review › Spelling & Grammar Modal
// ─────────────────────────────────────────────────────────────────────────────

fn show_spelling_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    state: &mut WriterW1State,
    out: &mut WriterW1Outcome,
) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.spelling_open = false;
        return;
    }

    let mut keep_open = true;
    let mut action_ignore = false;
    let mut action_add = false;
    let mut action_change = false;
    let mut action_next = false;
    let mut action_recheck = false;
    let mut jump_issue: Option<(Value, Value)> = None;

    let count_badge = if state.spelling_issues.is_empty() {
        "Clean".to_string()
    } else {
        format!("{} flagged", state.spelling_issues.len())
    };

    egui::Window::new(RichText::new("Spelling & Grammar").strong().color(pal.ink))
        .id(Id::unique("bo-w3-spelling-modal"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(470.0, 410.0))
        .frame(modal_frame(pal))
        .open(&mut keep_open)
        .show(ctx, |ui| {
            section_header(ui, "PROOFING", &count_badge, pal);

            if state.spelling_done || state.spelling_current.is_none() {
                ui.add_space(28.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No spelling or grammar issues found.")
                            .size(13.5)
                            .strong()
                            .color(pal.ink),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("The proofing check for this document is complete.")
                            .size(11.6)
                            .color(pal.ink_muted),
                    );
                    ui.add_space(16.0);
                    if secondary_button(ui, "Recheck Document", pal) {
                        action_recheck = true;
                    }
                });
                ui.add_space(16.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, "Close", pal) {
                        state.spelling_open = false;
                    }
                });
            } else if let Some(issue) = state.spelling_current.clone() {
                egui::Frame::NONE
                    .fill(pal.card_alt)
                    .stroke(Stroke::new(1.0, pal.border))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let tag = if issue.kind == "grammar" { "GRAMMAR" } else { "SPELLING" };
                            ui.label(RichText::new(tag).size(10.0).strong().color(pal.danger));
                            ui.label(RichText::new(&issue.word).size(14.0).strong().color(pal.ink));
                        });
                        if !issue.message.is_empty() {
                            ui.add_space(2.0);
                            ui.label(RichText::new(&issue.message).size(11.2).color(pal.ink_muted));
                        }
                    });

                ui.add_space(8.0);
                ui.label(RichText::new("Change to:").size(11.8).color(pal.ink));
                ui.add(
                    TextEdit::singleline(&mut state.spelling_replace)
                        .desired_width(ui.available_width()),
                );

                ui.add_space(8.0);
                section_header(ui, "SUGGESTIONS", "", pal);
                egui::Frame::NONE
                    .fill(pal.card_alt)
                    .stroke(Stroke::new(1.0, pal.border))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(egui::Margin::same(5))
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt("bo-w3-spelling-sugg")
                            .max_height(92.0)
                            .show(ui, |ui| {
                                if issue.suggestions.is_empty() {
                                    ui.label(
                                        RichText::new("No suggestions available.")
                                            .size(11.2)
                                            .italics()
                                            .color(pal.ink_muted),
                                    );
                                } else {
                                    for (i, sugg) in issue.suggestions.iter().enumerate() {
                                        let sel = state.spelling_selected_sugg == Some(i);
                                        let resp = ui.add_sized(
                                            Vec2::new(ui.available_width(), 22.0),
                                            egui::Button::new(
                                                RichText::new(sugg)
                                                    .size(11.8)
                                                    .color(if sel { pal.accent } else { pal.ink }),
                                            )
                                            .fill(if sel { pal.accent_soft } else { Color32::TRANSPARENT })
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::same(4)),
                                        );
                                        if resp.clicked() {
                                            state.spelling_selected_sugg = Some(i);
                                            state.spelling_replace = sugg.clone();
                                        }
                                        if resp.double_clicked() {
                                            state.spelling_selected_sugg = Some(i);
                                            state.spelling_replace = sugg.clone();
                                            action_change = true;
                                        }
                                    }
                                }
                            });
                    });

                ui.add_space(8.0);
                section_header(
                    ui,
                    "FLAGGED IN DOCUMENT",
                    &format!("{}", state.spelling_issues.len()),
                    pal,
                );
                ScrollArea::vertical()
                    .id_salt("bo-w3-spelling-queue")
                    .max_height(70.0)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for item in state.spelling_issues.iter().take(40) {
                                let is_cur = item.start == issue.start && item.end == issue.end;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(&item.word)
                                                .size(11.0)
                                                .color(if is_cur { pal.accent } else { pal.danger }),
                                        )
                                        .fill(if is_cur { pal.accent_soft } else { pal.card_alt })
                                        .stroke(Stroke::new(
                                            1.0,
                                            if is_cur { pal.accent } else { pal.divider },
                                        ))
                                        .corner_radius(CornerRadius::same(5)),
                                    )
                                    .clicked()
                                {
                                    jump_issue = Some((item.start.clone(), item.end.clone()));
                                }
                            }
                        });
                    });

                if !state.spelling_feedback.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(&state.spelling_feedback).size(11.0).color(pal.danger));
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if secondary_button(ui, "Ignore", pal) {
                        action_ignore = true;
                    }
                    if secondary_button(ui, "Add", pal) {
                        action_add = true;
                    }
                    if accent_button(ui, "Change", pal) {
                        action_change = true;
                    }
                    if secondary_button(ui, "Next", pal) {
                        action_next = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if secondary_button(ui, "Close", pal) {
                            state.spelling_open = false;
                        }
                    });
                });
            }
        });

    if let Some((start_val, end_val)) = jump_issue
        && let Ok(found) = session.run("review.suggestions", &json!({"pos": start_val}))
        && let Some(row) = parse_spelling_issue(&found)
    {
        if let (Some(a), Some(b)) = (
            wordcraft_engine::cmd::parse_pos(&start_val),
            wordcraft_engine::cmd::parse_pos(&end_val),
        ) {
            session.sel = wordcraft_engine::Selection { anchor: a, focus: b };
        }
        state.spelling_selected_sugg = if row.suggestions.is_empty() { None } else { Some(0) };
        state.spelling_replace = row
            .suggestions
            .first()
            .cloned()
            .unwrap_or_else(|| row.word.clone());
        state.spelling_current = Some(row);
        state.spelling_done = false;
        state.spelling_feedback.clear();
        out.revision_bump = true;
    } else if action_ignore {
        if let Some(cur) = state.spelling_current.clone() {
            match session.run("review.ignoreAll", &json!({"word": cur.word})) {
                Ok(_) => {
                    out.invalidate_proof = true;
                    out.revision_bump = true;
                    out.status = Some(format!("Ignored \"{}\"", cur.word));
                    state.spelling_feedback.clear();
                    state.advance_spelling(session, true);
                }
                Err(e) => state.spelling_feedback = format!("{e}"),
            }
        }
    } else if action_add {
        if let Some(cur) = state.spelling_current.clone() {
            match session.run("review.addToDictionary", &json!({"word": cur.word})) {
                Ok(_) => {
                    out.invalidate_proof = true;
                    out.revision_bump = true;
                    out.status = Some(format!("Added \"{}\" to dictionary", cur.word));
                    state.spelling_feedback.clear();
                    state.advance_spelling(session, true);
                }
                Err(e) => state.spelling_feedback = format!("{e}"),
            }
        }
    } else if action_change {
        let replacement = state.spelling_replace.clone();
        if !replacement.is_empty() {
            match session.run("review.applySuggestion", &json!({"text": replacement})) {
                Ok(_) => {
                    out.invalidate_proof = true;
                    out.revision_bump = true;
                    out.status = Some(format!("Replaced with \"{replacement}\""));
                    state.spelling_feedback.clear();
                    state.advance_spelling(session, true);
                }
                Err(e) => state.spelling_feedback = format!("{e}"),
            }
        }
    } else if action_next {
        state.spelling_feedback.clear();
        state.advance_spelling(session, true);
    } else if action_recheck {
        state.spelling_feedback.clear();
        state.advance_spelling(session, true);
    }

    if !keep_open {
        state.spelling_open = false;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wave 3: Review › Thesaurus Modal
// ─────────────────────────────────────────────────────────────────────────────

fn show_thesaurus_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    state: &mut WriterW1State,
    out: &mut WriterW1Outcome,
) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.thesaurus_open = false;
        return;
    }

    let mut keep_open = true;
    let mut do_lookup: Option<String> = None;
    let mut do_replace = false;

    egui::Window::new(RichText::new("Thesaurus").strong().color(pal.ink))
        .id(Id::unique("bo-w3-thesaurus-modal"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(410.0, 330.0))
        .frame(modal_frame(pal))
        .open(&mut keep_open)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let resp = ui.add(
                    TextEdit::singleline(&mut state.thesaurus_query)
                        .hint_text("Type a word to look up…")
                        .desired_width(275.0),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    do_lookup = Some(state.thesaurus_query.clone());
                }
                if secondary_button(ui, "Look Up", pal) {
                    do_lookup = Some(state.thesaurus_query.clone());
                }
            });

            ui.add_space(10.0);
            let header_right = if state.thesaurus_word.is_empty() {
                String::new()
            } else {
                format!("\"{}\"", state.thesaurus_word)
            };
            section_header(ui, "SYNONYMS", &header_right, pal);

            egui::Frame::NONE
                .fill(pal.card_alt)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("bo-w3-thesaurus-scroll")
                        .max_height(175.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if state.thesaurus_synonyms.is_empty() {
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(if state.thesaurus_word.is_empty() {
                                        "No word selected."
                                    } else {
                                        "No synonyms found for this word."
                                    })
                                    .size(11.4)
                                    .italics()
                                    .color(pal.ink_muted),
                                );
                            } else {
                                let syns = state.thesaurus_synonyms.clone();
                                for (i, syn) in syns.iter().enumerate() {
                                    let sel = state.thesaurus_selected == Some(i);
                                    ui.horizontal(|ui| {
                                        let resp = ui.add_sized(
                                            Vec2::new(ui.available_width() - 56.0, 24.0),
                                            egui::Button::new(
                                                RichText::new(syn)
                                                    .size(12.0)
                                                    .color(if sel { pal.accent } else { pal.ink }),
                                            )
                                            .fill(if sel { pal.accent_soft } else { Color32::TRANSPARENT })
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::same(5)),
                                        );
                                        if resp.clicked() {
                                            state.thesaurus_selected = Some(i);
                                        }
                                        if resp.double_clicked() {
                                            state.thesaurus_selected = Some(i);
                                            do_replace = true;
                                        }
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Explore").size(10.5).color(pal.ink_muted),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE),
                                            )
                                            .clicked()
                                        {
                                            do_lookup = Some(syn.clone());
                                        }
                                    });
                                }
                            }
                        });
                });

            if !state.thesaurus_feedback.is_empty() {
                ui.add_space(5.0);
                ui.label(RichText::new(&state.thesaurus_feedback).size(11.0).color(pal.ink_muted));
            }

            ui.add_space(12.0);
            let can_replace = state
                .thesaurus_selected
                .and_then(|i| state.thesaurus_synonyms.get(i))
                .is_some();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        can_replace,
                        egui::Button::new(
                            RichText::new("Replace")
                                .size(12.0)
                                .strong()
                                .color(if can_replace { pal.accent_ink } else { pal.ink_muted }),
                        )
                        .fill(if can_replace { pal.accent } else { pal.card_alt })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(76.0, 28.0)),
                    )
                    .clicked()
                {
                    do_replace = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, "Close", pal) {
                        state.thesaurus_open = false;
                    }
                });
            });
        });

    if let Some(word) = do_lookup {
        state.lookup_thesaurus(session, &word);
    } else if do_replace
        && let Some(chosen) = state
            .thesaurus_selected
            .and_then(|i| state.thesaurus_synonyms.get(i))
            .cloned()
    {
        if session.selected_text().is_empty()
            && let Some((a, b)) = wordcraft_engine::cmd::review::thesaurus_word(session)
        {
            session.sel = wordcraft_engine::Selection { anchor: a, focus: b };
        }
        out.run_cmds
            .push(("text.insert".into(), json!({"text": chosen})));
        out.status = Some(format!("Replaced with \"{chosen}\""));
        state.thesaurus_open = false;
    }

    if !keep_open {
        state.thesaurus_open = false;
    }
}
