//! **bharat-panes** — MS Office–parity docked side panes for **Bharat Office**.
//!
//! Includes:
//! - **Left docked Navigation Pane** (`Headings` outline, `Pages` grid, live `Results` search)
//! - **Right docked Styles & Inspector Pane** (live typography previews, inspector card, quick creator)
//! - **Right docked Clipboard History Pane** (session copy/cut items, Paste All, Clear All)
//! - **Right docked Review & Comments Pane** (threaded comments, replies, resolve, tracked changes, Track Changes toggle)
//! - **Right docked Accessibility & Indic Readiness Pane** (live `file.accessibility` findings + detected Indian scripts & Noto/Lohit font hints)

mod accessibility;
mod clipboard;
mod navigation;
mod review;
mod styles;

use std::collections::BTreeMap;

use bharat_design::{Palette, paint_card};
use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Ui, Vec2};
use serde_json::Value;
use wordcraft_doc::Pos;
use wordcraft_engine::Session;

pub use accessibility::{ScriptReport, detect_indian_scripts};
pub use navigation::{HeadingItem, SearchHit, collect_headings, collect_search_matches};
pub use review::{CommentThread, ChangeItem, collect_comment_threads, collect_change_items};

/// Active sub-view inside the left Navigation Pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NavSubTab {
    #[default]
    Headings,
    Pages,
    Results,
}

/// Active pane tab inside the right docked Inspector rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RightPaneTab {
    #[default]
    Styles,
    Clipboard,
    Review,
    Accessibility,
}

impl RightPaneTab {
    pub const ALL: [RightPaneTab; 4] = [
        RightPaneTab::Styles,
        RightPaneTab::Clipboard,
        RightPaneTab::Review,
        RightPaneTab::Accessibility,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Styles => "Styles",
            Self::Clipboard => "Clipboard",
            Self::Review => "Review",
            Self::Accessibility => "Check",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Styles => "Styles & Inspector",
            Self::Clipboard => "Clipboard History",
            Self::Review => "Review & Comments",
            Self::Accessibility => "Accessibility & Indic",
        }
    }
}

/// Filter chips inside the Review pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ReviewFilter {
    #[default]
    All,
    Comments,
    Changes,
}

/// Persistent UI state for all Bharat Office docked side panes.
#[derive(Clone, Debug)]
pub struct PaneState {
    pub left_open: bool,
    pub right_open: bool,
    pub left_width: f32,
    pub right_width: f32,
    pub nav_tab: NavSubTab,
    pub nav_query: String,
    pub focus_nav_search: bool,
    pub right_tab: RightPaneTab,
    pub style_filter: String,
    pub style_quick_only: bool,
    pub new_style_name: String,
    pub review_filter: ReviewFilter,
    pub new_comment_draft: String,
    pub reply_drafts: BTreeMap<u32, String>,
    pub active_reply_id: Option<u32>,
    pub active_language_name: String,
    pub cached_changes_key: (u64, u64),
    pub cached_changes: Vec<ChangeItem>,
    pub cached_access_key: (u64, u64),
    pub cached_access: Vec<Value>,
}

impl Default for PaneState {
    fn default() -> Self {
        Self {
            left_open: false,
            right_open: false,
            left_width: 264.0,
            right_width: 304.0,
            nav_tab: NavSubTab::Headings,
            nav_query: String::new(),
            focus_nav_search: false,
            right_tab: RightPaneTab::Styles,
            style_filter: String::new(),
            style_quick_only: false,
            new_style_name: String::new(),
            review_filter: ReviewFilter::All,
            new_comment_draft: String::new(),
            reply_drafts: BTreeMap::new(),
            active_reply_id: None,
            active_language_name: "English (India)".into(),
            cached_changes_key: (u64::MAX, u64::MAX),
            cached_changes: Vec::new(),
            cached_access_key: (u64::MAX, u64::MAX),
            cached_access: Vec::new(),
        }
    }
}

impl PaneState {
    pub fn toggle_left(&mut self) {
        self.left_open = !self.left_open;
    }

    pub fn open_right(&mut self, tab: RightPaneTab) {
        if self.right_open && self.right_tab == tab {
            self.right_open = false;
        } else {
            self.right_open = true;
            self.right_tab = tab;
        }
    }
}

/// Actions emitted by interacting with any docked side pane.
#[derive(Clone, Debug)]
pub enum PaneAction {
    Command { id: String, params: Value },
    JumpTo { pos: Pos, page_hint: Option<usize> },
    SelectRange { anchor: Pos, focus: Pos },
    ApplyStyle(String),
    PasteClip(usize),
    PasteAllClips,
    RemoveClip(usize),
    ClearClips,
    NewComment(String),
    ReplyComment { id: u32, text: String },
    ResolveComment { id: u32, resolved: bool },
    DeleteComment(u32),
    AcceptAllChanges,
    RejectAllChanges,
    ToggleTrackChanges,
    OpenIndicTools,
    CloseLeft,
    CloseRight,
}

/// Shared floating card shell for left and right side panes.
fn paint_pane_shell<R>(
    ui: &mut Ui,
    pal: &Palette,
    rect: Rect,
    title: &str,
    close_tip: &str,
    mut body: impl FnMut(&mut Ui) -> R,
) -> (bool, R) {
    paint_card(ui.painter(), rect, 12, pal.card, pal.border, pal.shadow);

    // Subtle top accent bar matching Bharat Tricolour / active theme.
    let strip = Rect::from_min_max(
        rect.min + Vec2::new(12.0, 0.0),
        Pos2::new(rect.max.x - 12.0, rect.min.y + 3.0),
    );
    let accent = if pal.show_tricolour { pal.saffron } else { pal.accent };
    ui.painter().rect_filled(strip, CornerRadius::same(2), accent);

    let mut closed = false;
    let header_rect = Rect::from_min_max(
        rect.min + Vec2::new(12.0, 8.0),
        Pos2::new(rect.max.x - 8.0, rect.min.y + 36.0),
    );
    let mut head_ui = ui.new_child(egui::UiBuilder::new().max_rect(header_rect));
    head_ui.horizontal_centered(|ui| {
        ui.label(egui::RichText::new(title).size(13.0).strong().color(pal.ink));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let btn = ui
                .add(
                    egui::Button::new(egui::RichText::new("×").size(15.0).color(pal.ink_muted))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::splat(22.0)),
                )
                .on_hover_text(close_tip);
            if btn.clicked() {
                closed = true;
            }
        });
    });

    ui.painter().line_segment(
        [
            Pos2::new(rect.min.x + 10.0, rect.min.y + 38.0),
            Pos2::new(rect.max.x - 10.0, rect.min.y + 38.0),
        ],
        Stroke::new(1.0, pal.divider),
    );

    let body_rect = Rect::from_min_max(
        rect.min + Vec2::new(10.0, 44.0),
        rect.max - Vec2::new(10.0, 10.0),
    );
    let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));
    let out = body(&mut body_ui);
    (closed, out)
}

/// Render a small rounded tab chip with optional saffron underline when active.
pub(crate) fn sub_tab_chip(ui: &mut Ui, label: &str, active: bool, pal: &Palette) -> bool {
    let fg = if active { pal.accent } else { pal.ink_muted };
    let bg = if active { pal.accent_soft } else { Color32::TRANSPARENT };
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(label).size(11.5).strong().color(fg))
            .fill(bg)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 24.0)),
    );
    if active {
        let bar_color = if pal.show_tricolour { pal.saffron } else { pal.accent };
        let bar = Rect::from_min_max(
            Pos2::new(resp.rect.min.x + 6.0, resp.rect.max.y - 2.0),
            Pos2::new(resp.rect.max.x - 6.0, resp.rect.max.y),
        );
        ui.painter().rect_filled(bar, CornerRadius::same(1), bar_color);
    }
    resp.clicked()
}

/// Compact pill button used for filter chips and inline actions.
pub(crate) fn pill_action_btn(ui: &mut Ui, label: &str, active: bool, pal: &Palette) -> bool {
    let fg = if active { pal.accent_ink } else { pal.ink };
    let bg = if active { pal.accent } else { pal.card_alt };
    let stroke = if active { Stroke::NONE } else { Stroke::new(1.0, pal.divider) };
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(11.0).color(fg))
            .fill(bg)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 22.0)),
    )
    .clicked()
}

/// Render the left docked **Navigation Pane**.
pub fn show_left_pane(
    ui: &mut Ui,
    pal: &Palette,
    rect: Rect,
    session: &Session,
    state: &mut PaneState,
    total_pages: usize,
) -> Vec<PaneAction> {
    let mut actions = Vec::new();
    let (closed, ()) = paint_pane_shell(ui, pal, rect, "Navigation", "Close Navigation Pane", |ui| {
        navigation::show_navigation_body(ui, pal, session, state, total_pages, &mut actions);
    });
    if closed {
        actions.push(PaneAction::CloseLeft);
    }
    actions
}

/// Render the right docked **Inspector Pane** (Styles, Clipboard, Review, Accessibility & Indic).
pub fn show_right_pane(
    ui: &mut Ui,
    pal: &Palette,
    rect: Rect,
    session: &mut Session,
    state: &mut PaneState,
    cache_key: (u64, u64),
) -> Vec<PaneAction> {
    let mut actions = Vec::new();
    let title = state.right_tab.title();
    let (closed, ()) = paint_pane_shell(ui, pal, rect, title, "Close Side Pane", |ui| {
        // Tab switcher strip across the 4 right-side panes.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for tab in RightPaneTab::ALL {
                let active = state.right_tab == tab;
                if sub_tab_chip(ui, tab.label(), active, pal) {
                    state.right_tab = tab;
                }
            }
        });
        ui.add_space(4.0);

        match state.right_tab {
            RightPaneTab::Styles => styles::show_styles_body(ui, pal, session, state, &mut actions),
            RightPaneTab::Clipboard => clipboard::show_clipboard_body(ui, pal, session, &mut actions),
            RightPaneTab::Review => review::show_review_body(ui, pal, session, state, cache_key, &mut actions),
            RightPaneTab::Accessibility => {
                accessibility::show_accessibility_body(ui, pal, session, state, cache_key, &mut actions);
            }
        }
    });
    if closed {
        actions.push(PaneAction::CloseRight);
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordcraft_doc::{Document, Paragraph, StoryRef, para_block};

    #[test]
    fn collects_headings_and_search_matches() {
        let mut h1 = Paragraph::with_text("Annual Budget 2026", Default::default());
        h1.props.style = Some("Heading1".into());
        h1.props.outline_level = Some(0);
        let body = Paragraph::with_text("Total allocation is ₹12,34,567 for education.", Default::default());
        let mut h2 = Paragraph::with_text("Education Breakdown", Default::default());
        h2.props.style = Some("Heading2".into());
        h2.props.outline_level = Some(1);

        let mut doc = Document::new();
        doc.body = vec![para_block(h1), para_block(body), para_block(h2)];
        let headings = collect_headings(&doc);
        assert_eq!(headings.len(), 2);
        assert_eq!(headings[0].level, 1);
        assert_eq!(headings[0].text, "Annual Budget 2026");
        assert_eq!(headings[1].level, 2);

        let hits = collect_search_matches(&doc, "education");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].anchor.story, StoryRef::Body);
    }

    #[test]
    fn detects_multiple_indian_scripts() {
        let sample = "Welcome नमस्ते भारत · தமிழ் வணக்கம் · বাংলা স্বাগতম";
        let scripts = detect_indian_scripts(sample);
        let names: Vec<&str> = scripts.iter().map(|s| s.script).collect();
        assert!(names.contains(&"Devanagari"));
        assert!(names.contains(&"Tamil"));
        assert!(names.contains(&"Bengali"));
    }

    #[test]
    fn builds_threaded_comments() {
        let mut doc = Document::from_text("Review this clause.");
        let mut session = Session::new(doc);
        session.run("review.newComment", &serde_json::json!({"text": "Clarify GST rate"})).unwrap();
        let threads = collect_comment_threads(&session.doc);
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].text, "Clarify GST rate");
        let cid = threads[0].id;
        session.run("review.reply", &serde_json::json!({"id": cid, "text": "Updated to 18%"})).unwrap();
        let threads = collect_comment_threads(&session.doc);
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].replies.len(), 1);
        assert_eq!(threads[0].replies[0].text, "Updated to 18%");
        doc = session.doc;
        assert_eq!(doc.comments.len(), 2);
    }

    #[test]
    fn pane_state_toggles_cleanly() {
        let mut st = PaneState::default();
        assert!(!st.left_open && !st.right_open);
        st.toggle_left();
        assert!(st.left_open);
        st.open_right(RightPaneTab::Review);
        assert!(st.right_open && st.right_tab == RightPaneTab::Review);
        st.open_right(RightPaneTab::Clipboard);
        assert!(st.right_open && st.right_tab == RightPaneTab::Clipboard);
        st.open_right(RightPaneTab::Clipboard);
        assert!(!st.right_open);
    }
}
