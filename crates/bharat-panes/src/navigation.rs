//! Left docked Navigation Pane: document outline (`Headings`), `Pages` thumbnails grid,
//! and live substring `Results` search.

use bharat_design::{Palette, muted_caption};
use egui::{Color32, CornerRadius, ScrollArea, Stroke, Ui, Vec2};
use wordcraft_doc::{Block, Document, Path, Pos, StoryRef};
use wordcraft_engine::Session;

use crate::{NavSubTab, PaneAction, PaneState, sub_tab_chip};

/// Extracted heading entry from the document outline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadingItem {
    pub level: u8,
    pub text: String,
    pub pos: Pos,
    pub para_index: usize,
}

/// Live substring search hit in the document body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub anchor: Pos,
    pub focus: Pos,
    pub para_index: usize,
    pub snippet_before: String,
    pub matched: String,
    pub snippet_after: String,
}

/// Collect all headings (`outline_level < 9`, resolved through paragraph style chains).
pub fn collect_headings(doc: &Document) -> Vec<HeadingItem> {
    let mut out = Vec::new();
    for (idx, block) in doc.body.iter().enumerate() {
        let Block::Para(p) = block.as_ref() else { continue };
        let resolved = doc.styles.resolve_para(&p.props);
        let Some(level) = resolved.outline_level.filter(|l| *l < 9) else { continue };
        let text = p.plain_text().trim().to_string();
        if text.is_empty() {
            continue;
        }
        out.push(HeadingItem {
            level: level + 1,
            text,
            pos: Pos::new(StoryRef::Body, Path::top(idx), 0),
            para_index: idx,
        });
    }
    out
}

/// Perform case-insensitive search across top-level body paragraphs (capped at 80 results).
pub fn collect_search_matches(doc: &Document, query: &str) -> Vec<SearchHit> {
    let needle = query.trim();
    if needle.is_empty() {
        return Vec::new();
    }
    let needle_low = needle.to_lowercase();
    let mut out = Vec::new();

    for (idx, block) in doc.body.iter().enumerate() {
        let Block::Para(p) = block.as_ref() else { continue };
        let text = p.plain_text();
        let lower = text.to_lowercase();
        let mut start = 0;
        while let Some(rel) = lower.get(start..).and_then(|s| s.find(&needle_low)) {
            let byte_start = start + rel;
            let byte_end = (byte_start + needle_low.len()).min(text.len());
            if !text.is_char_boundary(byte_start) || !text.is_char_boundary(byte_end) {
                break;
            }
            let ctx_start = prev_char_boundary(&text, byte_start.saturating_sub(24));
            let ctx_end = next_char_boundary(&text, (byte_end + 32).min(text.len()));
            let before = text[ctx_start..byte_start].to_string();
            let matched = text[byte_start..byte_end].to_string();
            let after = text[byte_end..ctx_end].to_string();
            out.push(SearchHit {
                anchor: Pos::new(StoryRef::Body, Path::top(idx), byte_start),
                focus: Pos::new(StoryRef::Body, Path::top(idx), byte_end),
                para_index: idx,
                snippet_before: if ctx_start > 0 { format!("…{before}") } else { before },
                matched,
                snippet_after: if ctx_end < text.len() { format!("{after}…") } else { after },
            });
            start = byte_end;
            if out.len() >= 80 {
                return out;
            }
        }
    }
    out
}

fn prev_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn next_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

pub(crate) fn show_navigation_body(
    ui: &mut Ui,
    pal: &Palette,
    session: &Session,
    state: &mut PaneState,
    total_pages: usize,
    actions: &mut Vec<PaneAction>,
) {
    // Search input box.
    let resp = ui.add(
        egui::TextEdit::singleline(&mut state.nav_query)
            .hint_text("Search document…")
            .desired_width(f32::INFINITY),
    );
    if state.focus_nav_search {
        resp.request_focus();
        state.focus_nav_search = false;
    }
    if resp.changed() && !state.nav_query.trim().is_empty() {
        state.nav_tab = NavSubTab::Results;
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if sub_tab_chip(ui, "Headings", state.nav_tab == NavSubTab::Headings, pal) {
            state.nav_tab = NavSubTab::Headings;
        }
        if sub_tab_chip(ui, "Pages", state.nav_tab == NavSubTab::Pages, pal) {
            state.nav_tab = NavSubTab::Pages;
        }
        if sub_tab_chip(ui, "Results", state.nav_tab == NavSubTab::Results, pal) {
            state.nav_tab = NavSubTab::Results;
        }
    });
    ui.add_space(6.0);

    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match state.nav_tab {
        NavSubTab::Headings => show_headings_list(ui, pal, session, actions),
        NavSubTab::Pages => show_pages_grid(ui, pal, session, total_pages, actions),
        NavSubTab::Results => show_search_results(ui, pal, session, &state.nav_query, actions),
    });
}

fn show_headings_list(ui: &mut Ui, pal: &Palette, session: &Session, actions: &mut Vec<PaneAction>) {
    let headings = collect_headings(&session.doc);
    if headings.is_empty() {
        ui.add_space(8.0);
        muted_caption(
            ui,
            "No headings yet.\n\nApply Heading 1, 2, or 3 from Home › Styles to build an automatic outline.",
            pal,
        );
        return;
    }
    let caret_para = session.sel.focus.path.0.first().copied().unwrap_or(0) as usize;
    let active_idx = headings
        .iter()
        .rposition(|h| h.para_index <= caret_para);

    for (i, h) in headings.iter().enumerate() {
        let active = active_idx == Some(i);
        let indent = (h.level.saturating_sub(1) as f32 * 12.0).min(48.0);
        ui.horizontal(|ui| {
            ui.add_space(indent);
            let bg = if active { pal.accent_soft } else { Color32::TRANSPARENT };
            let stroke = if active {
                Stroke::new(1.0, pal.accent)
            } else {
                Stroke::NONE
            };
            let label = format!("H{}  {}", h.level, h.text);
            let btn = egui::Button::new(
                egui::RichText::new(label)
                    .size(if h.level == 1 { 12.0 } else { 11.5 })
                    .strong()
                    .color(if active { pal.accent } else { pal.ink }),
            )
            .fill(bg)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(6))
            .wrap()
            .min_size(Vec2::new((ui.available_width() - 2.0).max(80.0), 24.0));
            if ui.add(btn).clicked() {
                actions.push(PaneAction::JumpTo { pos: h.pos.clone(), page_hint: None });
            }
        });
    }
}

fn show_pages_grid(
    ui: &mut Ui,
    pal: &Palette,
    session: &Session,
    total_pages: usize,
    actions: &mut Vec<PaneAction>,
) {
    let pages = total_pages.max(1);
    muted_caption(ui, &format!("{pages} page{}", if pages == 1 { "" } else { "s" }), pal);
    ui.add_space(6.0);

    let cols = 2;
    let gap = 8.0;
    let card_w = ((ui.available_width() - gap) / cols as f32).max(80.0);
    let card_h = card_w * 1.32;

    egui::Grid::new("bo-nav-pages").spacing([gap, gap]).show(ui, |ui| {
        for idx in 0..pages {
            let active = session.page_hint == idx;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), egui::Sense::click());
            let border_color = if active {
                if pal.show_tricolour { pal.saffron } else { pal.accent }
            } else {
                pal.border
            };
            let thumb_bg = if pal.is_dark { pal.card_alt } else { Color32::WHITE };
            ui.painter().rect_filled(rect, CornerRadius::same(6), thumb_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(if active { 2.0 } else { 1.0 }, border_color),
                egui::StrokeKind::Inside,
            );
            // Tiny mock content lines for visual silhouette.
            for line in 0..5 {
                let y = rect.min.y + 18.0 + line as f32 * 10.0;
                if y + 4.0 > rect.max.y - 24.0 {
                    break;
                }
                let w = if line == 0 { card_w * 0.55 } else { card_w * 0.72 };
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::Pos2::new(rect.min.x + 12.0, y),
                        Vec2::new(w, if line == 0 { 4.0 } else { 2.5 }),
                    ),
                    CornerRadius::same(1),
                    Color32::from_gray(if line == 0 { 165 } else { 210 }),
                );
            }
            ui.painter().text(
                egui::Pos2::new(rect.center().x, rect.max.y - 12.0),
                egui::Align2::CENTER_CENTER,
                format!("Page {}", idx + 1),
                egui::FontId::proportional(11.0),
                if active { pal.accent } else { pal.ink_muted },
            );
            if resp.clicked() {
                actions.push(PaneAction::JumpTo {
                    pos: Pos::new(StoryRef::Body, Path::top(0), 0),
                    page_hint: Some(idx),
                });
            }
            if (idx + 1) % cols == 0 {
                ui.end_row();
            }
        }
    });
}

fn show_search_results(
    ui: &mut Ui,
    pal: &Palette,
    session: &Session,
    query: &str,
    actions: &mut Vec<PaneAction>,
) {
    if query.trim().is_empty() {
        muted_caption(ui, "Type a word or phrase above to jump directly to matches.", pal);
        return;
    }
    let hits = collect_search_matches(&session.doc, query);
    if hits.is_empty() {
        muted_caption(ui, &format!("No matches for \"{query}\"."), pal);
        return;
    }
    muted_caption(ui, &format!("{} match{}", hits.len(), if hits.len() == 1 { "" } else { "es" }), pal);
    ui.add_space(4.0);

    for hit in hits {
        let frame = egui::Frame::NONE
            .fill(pal.card_alt)
            .stroke(Stroke::new(1.0, pal.divider))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(egui::Margin::same(7));
        let resp = frame
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(egui::RichText::new(&hit.snippet_before).size(11.2).color(pal.ink_muted));
                    ui.label(
                        egui::RichText::new(&hit.matched)
                            .size(11.2)
                            .strong()
                            .color(pal.accent)
                            .background_color(pal.accent_soft),
                    );
                    ui.label(egui::RichText::new(&hit.snippet_after).size(11.2).color(pal.ink_muted));
                });
                ui.label(egui::RichText::new(format!("¶ {}", hit.para_index + 1)).size(9.8).color(pal.ink_muted));
            })
            .response
            .interact(egui::Sense::click());
        if resp.clicked() {
            actions.push(PaneAction::SelectRange { anchor: hit.anchor, focus: hit.focus });
        }
        ui.add_space(4.0);
    }
}
