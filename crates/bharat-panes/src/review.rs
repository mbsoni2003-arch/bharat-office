//! Right docked Review & Comments Pane:
//! - Live Track Changes toggle + Accept All / Reject All bar
//! - Threaded comments with inline reply, resolve/reopen, and delete actions
//! - Tracked changes feed cached per `(doc_epoch, revision_hint)`

use bharat_design::{Palette, muted_caption};
use egui::{Color32, CornerRadius, ScrollArea, Stroke, Ui, Vec2};
use serde_json::{Value, json};
use wordcraft_doc::{Block, Document};
use wordcraft_engine::Session;

use crate::{PaneAction, PaneState, ReviewFilter, pill_action_btn};

/// A comment reply row displayed beneath its parent thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentReply {
    pub id: u32,
    pub author: String,
    pub initials: String,
    pub date: String,
    pub text: String,
}

/// A top-level comment thread with nested replies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentThread {
    pub id: u32,
    pub author: String,
    pub initials: String,
    pub date: String,
    pub resolved: bool,
    pub text: String,
    pub replies: Vec<CommentReply>,
}

/// Cached summary of one tracked change returned by `review.changes`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeItem {
    pub kind: String,
    pub author: String,
    pub date: String,
    pub text: String,
    pub description: String,
}

fn part_plain_text(doc: &Document, part_id: u32) -> String {
    let Some(part) = doc.parts.get(&part_id) else {
        return String::new();
    };
    part.blocks
        .iter()
        .filter_map(|b| match b.as_ref() {
            Block::Para(p) => Some(p.plain_text()),
            Block::Table(_) => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Assemble all comments into parent threads with ordered replies.
pub fn collect_comment_threads(doc: &Document) -> Vec<CommentThread> {
    let mut threads: Vec<CommentThread> = Vec::new();
    let mut index_by_id = std::collections::BTreeMap::new();

    for (&id, c) in &doc.comments {
        if c.parent.is_none() {
            let text = part_plain_text(doc, c.part);
            index_by_id.insert(id, threads.len());
            threads.push(CommentThread {
                id,
                author: c.author.clone(),
                initials: if c.initials.is_empty() { "U".into() } else { c.initials.clone() },
                date: c.date.clone(),
                resolved: c.resolved,
                text,
                replies: Vec::new(),
            });
        }
    }

    for (&id, c) in &doc.comments {
        if let Some(parent_id) = c.parent {
            let text = part_plain_text(doc, c.part);
            let reply = CommentReply {
                id,
                author: c.author.clone(),
                initials: if c.initials.is_empty() { "U".into() } else { c.initials.clone() },
                date: c.date.clone(),
                text,
            };
            if let Some(&tidx) = index_by_id.get(&parent_id) {
                threads[tidx].replies.push(reply);
            }
        }
    }
    threads
}

/// Query `review.changes` from the engine and flatten into displayable [`ChangeItem`]s.
pub fn collect_change_items(session: &mut Session) -> Vec<ChangeItem> {
    let Ok(Value::Array(arr)) = session.run("review.changes", &json!({})) else {
        return Vec::new();
    };
    arr.into_iter()
        .map(|v| ChangeItem {
            kind: v.get("kind").and_then(Value::as_str).unwrap_or("change").to_string(),
            author: v.get("author").and_then(Value::as_str).unwrap_or("Reviewer").to_string(),
            date: v.get("date").and_then(Value::as_str).unwrap_or("").to_string(),
            text: v.get("text").and_then(Value::as_str).unwrap_or("").to_string(),
            description: v.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
        })
        .collect()
}

pub(crate) fn show_review_body(
    ui: &mut Ui,
    pal: &Palette,
    session: &mut Session,
    state: &mut PaneState,
    cache_key: (u64, u64),
    actions: &mut Vec<PaneAction>,
) {
    if state.cached_changes_key != cache_key {
        state.cached_changes = collect_change_items(session);
        state.cached_changes_key = cache_key;
    }

    let tracking = session.doc.settings.track_changes;
    let threads = collect_comment_threads(&session.doc);
    let change_count = state.cached_changes.len();

    // 1. Track Changes status & bulk actions header card.
    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(1.0, pal.divider))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let badge_text = if tracking { "Track: ON" } else { "Track: OFF" };
                let badge_bg = if tracking { pal.green } else { pal.divider };
                let badge_fg = if tracking { Color32::WHITE } else { pal.ink };
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new(badge_text).size(11.0).strong().color(badge_fg))
                            .fill(badge_bg)
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(78.0, 22.0)),
                    )
                    .clicked()
                {
                    actions.push(PaneAction::ToggleTrackChanges);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(change_count > 0, |ui| {
                        if pill_action_btn(ui, "Reject All", false, pal) {
                            actions.push(PaneAction::RejectAllChanges);
                        }
                        if pill_action_btn(ui, "Accept All", false, pal) {
                            actions.push(PaneAction::AcceptAllChanges);
                        }
                    });
                });
            });
        });

    ui.add_space(6.0);

    // 2. Filter chips.
    ui.horizontal(|ui| {
        if pill_action_btn(ui, "All", state.review_filter == ReviewFilter::All, pal) {
            state.review_filter = ReviewFilter::All;
        }
        if pill_action_btn(
            ui,
            &format!("Comments ({})", threads.len()),
            state.review_filter == ReviewFilter::Comments,
            pal,
        ) {
            state.review_filter = ReviewFilter::Comments;
        }
        if pill_action_btn(
            ui,
            &format!("Changes ({change_count})"),
            state.review_filter == ReviewFilter::Changes,
            pal,
        ) {
            state.review_filter = ReviewFilter::Changes;
        }
    });

    ui.add_space(6.0);

    // 3. New comment composer.
    if state.review_filter != ReviewFilter::Changes {
        ui.horizontal(|ui| {
            let te_resp = ui.add(
                egui::TextEdit::singleline(&mut state.new_comment_draft)
                    .hint_text("Add comment on selection…")
                    .desired_width((ui.available_width() - 54.0).max(80.0)),
            );
            let enter = te_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if pill_action_btn(ui, "Post", true, pal) || enter {
                let text = state.new_comment_draft.trim().to_string();
                if !text.is_empty() {
                    actions.push(PaneAction::NewComment(text));
                    state.new_comment_draft.clear();
                }
            }
        });
        ui.add_space(6.0);
    }

    // 4. Scrollable feed of comment threads & tracked changes.
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let show_comments = state.review_filter != ReviewFilter::Changes;
        let show_changes = state.review_filter != ReviewFilter::Comments;

        if show_comments {
            if threads.is_empty() && state.review_filter == ReviewFilter::Comments {
                muted_caption(ui, "No comments yet. Select text and post a comment above.", pal);
            }
            for thread in &threads {
                show_comment_card(ui, pal, thread, state, actions);
                ui.add_space(5.0);
            }
        }

        if show_changes {
            if show_comments && !threads.is_empty() && !state.cached_changes.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new("TRACKED CHANGES").size(9.5).strong().color(pal.ink_muted));
                ui.add_space(3.0);
            }
            if state.cached_changes.is_empty() && state.review_filter == ReviewFilter::Changes {
                muted_caption(ui, "No tracked changes in this document.", pal);
            }
            for ch in &state.cached_changes {
                show_change_card(ui, pal, ch);
                ui.add_space(4.0);
            }
        }

        if state.review_filter == ReviewFilter::All && threads.is_empty() && state.cached_changes.is_empty() {
            muted_caption(
                ui,
                "Clean document — no comments or tracked revisions yet.\nTurn on Track Changes above to record edits.",
                pal,
            );
        }
    });
}

fn show_comment_card(
    ui: &mut Ui,
    pal: &Palette,
    thread: &CommentThread,
    state: &mut PaneState,
    actions: &mut Vec<PaneAction>,
) {
    let border = if thread.resolved { pal.green } else { pal.divider };
    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                // Author initials avatar circle.
                let (av_r, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                ui.painter().circle_filled(av_r.center(), 11.0, pal.accent);
                ui.painter().text(
                    av_r.center(),
                    egui::Align2::CENTER_CENTER,
                    &thread.initials,
                    egui::FontId::proportional(9.5),
                    pal.accent_ink,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&thread.author).size(11.5).strong().color(pal.ink));
                        if thread.resolved {
                            ui.label(egui::RichText::new("✓ Resolved").size(10.0).strong().color(pal.green));
                        }
                    });
                    if !thread.date.is_empty() {
                        let short = thread.date.get(..10).unwrap_or(&thread.date);
                        ui.label(egui::RichText::new(short).size(9.5).color(pal.ink_muted));
                    }
                });
            });

            ui.add_space(4.0);
            ui.label(egui::RichText::new(&thread.text).size(11.8).color(pal.ink));

            // Nested replies.
            for r in &thread.replies {
                ui.add_space(4.0);
                egui::Frame::NONE
                    .fill(pal.card)
                    .stroke(Stroke::new(1.0, pal.divider))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(egui::RichText::new(&r.author).size(10.5).strong().color(pal.accent));
                        ui.label(egui::RichText::new(&r.text).size(11.2).color(pal.ink));
                    });
            }

            ui.add_space(5.0);
            ui.horizontal(|ui| {
                let replying = state.active_reply_id == Some(thread.id);
                if pill_action_btn(ui, "Reply", replying, pal) {
                    state.active_reply_id = if replying { None } else { Some(thread.id) };
                }
                let res_lbl = if thread.resolved { "Reopen" } else { "Resolve" };
                if pill_action_btn(ui, res_lbl, false, pal) {
                    actions.push(PaneAction::ResolveComment { id: thread.id, resolved: !thread.resolved });
                }
                if pill_action_btn(ui, "Delete", false, pal) {
                    actions.push(PaneAction::DeleteComment(thread.id));
                }
            });

            if state.active_reply_id == Some(thread.id) {
                ui.add_space(4.0);
                let draft = state.reply_drafts.entry(thread.id).or_default();
                ui.horizontal(|ui| {
                    let reply_resp = ui.add(
                        egui::TextEdit::singleline(draft)
                            .hint_text("Write a reply…")
                            .desired_width((ui.available_width() - 48.0).max(70.0)),
                    );
                    let enter = reply_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if pill_action_btn(ui, "Send", true, pal) || enter {
                        let txt = draft.trim().to_string();
                        if !txt.is_empty() {
                            actions.push(PaneAction::ReplyComment { id: thread.id, text: txt });
                            draft.clear();
                            state.active_reply_id = None;
                        }
                    }
                });
            }
        });
}

fn show_change_card(ui: &mut Ui, pal: &Palette, ch: &ChangeItem) {
    let (label, color) = match ch.kind.as_str() {
        "insert" | "moveTo" => ("Inserted", pal.green),
        "delete" | "moveFrom" => ("Deleted", pal.danger),
        "format" => ("Formatted", pal.saffron),
        _ => (ch.kind.as_str(), pal.accent),
    };
    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(egui::Margin::same(7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(label).size(10.5).strong().color(color));
                ui.label(egui::RichText::new(&ch.author).size(10.5).color(pal.ink_muted));
            });
            let body = if !ch.description.is_empty() {
                &ch.description
            } else {
                &ch.text
            };
            if !body.trim().is_empty() {
                ui.label(egui::RichText::new(body.trim()).size(11.4).color(pal.ink));
            }
        });
}
