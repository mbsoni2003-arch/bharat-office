//! Interactive **Microsoft PowerPoint–style Slide Studio** for **Bharat Slides**.
//!
//! Powered by **LibreOffice Impress** headless backend (`.pptx` / `.odp` / `.ppt` / PDF)
//! with **all DeckCraft keyboard shortcuts** ported 1-to-1!

use std::path::PathBuf;

use bharat_design::Palette;
use bharat_slides::{
    AnimTrigger, AnimationKind, ImpressStatus, ShapeKind, Slide, SlideDeck, SlideElement,
    SlideLayout, THEME_PRESETS, TextAlign, TransitionKind, detect_impress, export_presentation,
    import_presentation,
};
use egui::{
    Align2, Color32, CornerRadius, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::slides_keytips::{SlidesKeyTips, SlidesKtAction};
use crate::slides_ribbon::{PPT_CORAL, SlidesAction, SlidesRibbonView, SlidesTab, parse_hex_color, show_slides_ribbon};

#[derive(Clone, Debug)]
struct CopiedFormat {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    font_size: f32,
    fill_hex: Option<String>,
    stroke_hex: Option<String>,
    text_color_hex: Option<String>,
    align: TextAlign,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PresenterBlank {
    None,
    Black,
    White,
}

fn is_ooxml_slides_ext(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|e| matches!(e.to_ascii_lowercase().to_str(), Some("pptx" | "ppsx" | "potx" | "pptm")))
}

fn is_slideshow_autostart_ext(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|e| matches!(e.to_ascii_lowercase().to_str(), Some("ppsx" | "pps")))
}

fn format_mmss_ms(ms: u32) -> String {
    let total_secs = (ms / 1000) as u64;
    format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
}

fn format_mmss_secs(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    format!("{:02}:{:02}", total / 60, total % 60)
}

enum SlidesIoEvent {
    Opened { path: PathBuf, deck: SlideDeck },
    Saved { path: PathBuf, is_pptx: bool, save_rev: u64 },
    Error(String),
}

pub struct SlidesState {
    pub deck: SlideDeck,
    pub dirty: bool,
    edit_rev: u64,
    io_rx: Option<std::sync::mpsc::Receiver<SlidesIoEvent>>,
    pub io_busy: Option<String>,
    pub active_tab: SlidesTab,
    pub ribbon_collapsed: bool,
    pub keytips: SlidesKeyTips,
    pub impress_status: ImpressStatus,
    pub last_file: Option<PathBuf>,
    // Undo / Redo (full deck snapshots)
    undo_stack: Vec<SlideDeck>,
    redo_stack: Vec<SlideDeck>,
    // Selection & clipboard
    pub selected_els: Vec<u32>,
    pub editing_el: Option<u32>,
    pub focus_edit_el: bool,
    clipboard_el: Option<SlideElement>,
    format_painter: Option<CopiedFormat>,
    anim_painter: Option<AnimationKind>,
    group_counter: u32,
    last_group: Option<Vec<u32>>,
    // Canvas drag / resize (`handle`: 0=SE, 1=E, 2=S, 3=NW, 4=N, 5=NE, 6=W, 7=SW)
    drag_el: Option<(u32, Pos2, Vec<(u32, f32, f32)>)>, // (anchor_id, start_ptr, [(id, start_x, start_y)])
    resize_el: Option<(u32, u8, Pos2, Rect)>,        // (id, handle, start_ptr, start_norm_rect)
    // View state
    pub zoom_pct: u32,
    pub show_gridlines: bool,
    pub show_ruler: bool,
    pub show_notes: bool,
    pub sorter_view: bool,
    pub show_format_pane: bool,
    pub show_comments_pane: bool,
    pub show_anim_pane: bool,
    pub new_comment: String,
    // Full-screen Slide Show / Presenter Mode
    pub show_active: bool,
    pub presenter_view: bool,
    pub laser_pointer: bool,
    pub ink_mode: bool,
    pub ink_strokes: Vec<(usize, Vec<Pos2>)>,
    pub rehearse_mode: bool,
    show_timer_start: Option<f64>,
    show_timer_paused: bool,
    show_timer_accum: f64,
    show_slide_t0: f64,
    was_fullscreen: bool,
    show_blank: PresenterBlank,
    show_ended: bool,
    // Real PNG image texture cache (with failure retry cooldown)
    image_cache: std::collections::HashMap<String, egui::TextureHandle>,
    image_failed_at: std::collections::HashMap<String, f64>,
    // Session undo deduplication (push once per edit session, not per keystroke)
    undo_pushed_inline: Option<u32>,
    undo_pushed_notes: Option<usize>,
    undo_pushed_fmt: Option<u32>,
    undo_pushed_comment: Option<u32>,
    // Preview animation timer
    preview_t0: Option<f64>,
    // Help dialog
    pub shortcuts_open: bool,
    // Slide Master editor state
    pub master_open: bool,
    pub master_bg_draft: String,
    pub master_accent_draft: String,
    pub master_footer_draft: String,
    // SmartArt Studio (MS Office 8-layout gallery + outline editor)
    pub smartart_studio: crate::smartart_ui::SmartArtStudioState,
    pub dialogs: crate::slides_dialogs::SlidesDialogState,
}

impl Default for SlidesState {
    fn default() -> Self {
        Self {
            deck: SlideDeck::sample_bharat_deck(),
            dirty: false,
            edit_rev: 0,
            io_rx: None,
            io_busy: None,
            active_tab: SlidesTab::Home,
            ribbon_collapsed: false,
            keytips: SlidesKeyTips::default(),
            impress_status: detect_impress(),
            last_file: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            selected_els: Vec::new(),
            editing_el: None,
            focus_edit_el: false,
            clipboard_el: None,
            format_painter: None,
            anim_painter: None,
            group_counter: 1,
            last_group: None,
            drag_el: None,
            resize_el: None,
            zoom_pct: 100,
            show_gridlines: false,
            show_ruler: false,
            show_notes: true,
            sorter_view: false,
            show_format_pane: false,
            show_comments_pane: false,
            show_anim_pane: false,
            new_comment: String::new(),
            show_active: false,
            presenter_view: false,
            laser_pointer: false,
            ink_mode: false,
            ink_strokes: Vec::new(),
            rehearse_mode: false,
            show_timer_start: None,
            show_timer_paused: false,
            show_timer_accum: 0.0,
            show_slide_t0: 0.0,
            was_fullscreen: false,
            show_blank: PresenterBlank::None,
            show_ended: false,
            image_cache: std::collections::HashMap::new(),
            image_failed_at: std::collections::HashMap::new(),
            undo_pushed_inline: None,
            undo_pushed_notes: None,
            undo_pushed_fmt: None,
            undo_pushed_comment: None,
            preview_t0: None,
            shortcuts_open: false,
            master_open: false,
            master_bg_draft: "#FFFFFF".into(),
            master_accent_draft: "#C43E1C".into(),
            master_footer_draft: String::new(),
            smartart_studio: crate::smartart_ui::SmartArtStudioState::default(),
            dialogs: crate::slides_dialogs::SlidesDialogState::default(),
        }
    }
}

impl SlidesState {
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.edit_rev = self.edit_rev.wrapping_add(1);
    }

    pub fn push_undo(&mut self) {
        self.undo_stack.push(self.deck.clone());
        if self.undo_stack.len() > 60 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.mark_dirty();
    }

    pub fn edit_rev(&self) -> u64 {
        self.edit_rev
    }

    pub fn save_quick_pptx(&mut self) -> Option<String> {
        self.save_dialog("pptx", false)
    }

    /// Synchronous save used by the close/discard confirmation modal.
    /// Returns `true` if saved, `false` if cancelled or failed.
    pub fn save_current_or_as(&mut self) -> bool {
        let path = if let Some(p) = self.last_file.clone()
            && is_ooxml_slides_ext(&p)
        {
            p
        } else {
            let Some(p) = rfd::FileDialog::new()
                .set_file_name("Presentation.pptx")
                .add_filter("PowerPoint Presentation", &["pptx", "ppsx", "potx", "pptm"])
                .save_file()
            else {
                return false;
            };
            p
        };
        let save_res = if is_ooxml_slides_ext(&path) {
            bharat_slides::write_pptx(&self.deck, &path)
        } else {
            export_presentation(&self.deck, &path)
        };
        match save_res {
            Ok(()) => {
                self.last_file = Some(path);
                self.dirty = false;
                true
            }
            Err(_) => false,
        }
    }

    /// Reset to a fresh blank presentation and clear `dirty` (used by discard confirmation).
    pub fn discard_to_new(&mut self) {
        self.deck = SlideDeck::blank("Presentation1");
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.selected_els.clear();
        self.editing_el = None;
        self.drag_el = None;
        self.resize_el = None;
        self.last_file = None;
        self.image_cache.clear();
        self.image_failed_at.clear();
        self.undo_pushed_inline = None;
        self.undo_pushed_notes = None;
        self.undo_pushed_fmt = None;
        self.undo_pushed_comment = None;
        self.ink_mode = false;
        self.ink_strokes.clear();
        self.rehearse_mode = false;
        self.io_rx = None;
        self.io_busy = None;
        self.dirty = false;
        self.edit_rev = self.edit_rev.wrapping_add(1);
    }

    fn poll_io(&mut self, ctx: &egui::Context) -> Option<String> {
        let rx = self.io_rx.as_ref()?;
        match rx.try_recv() {
            Ok(SlidesIoEvent::Opened { path, mut deck }) => {
                deck.promote_all_text_to_boxes();
                self.undo_stack.push(self.deck.clone());
                self.redo_stack.clear();
                let count = deck.slides.len();
                self.deck = deck;
                self.selected_els.clear();
                self.editing_el = None;
                self.drag_el = None;
                self.resize_el = None;
                self.image_cache.clear();
                self.image_failed_at.clear();
                self.undo_pushed_inline = None;
                self.undo_pushed_notes = None;
                self.undo_pushed_fmt = None;
                self.undo_pushed_comment = None;
                self.last_file = Some(path.clone());
                self.ink_mode = false;
                self.ink_strokes.clear();
                self.rehearse_mode = false;
                self.dirty = false;
                self.edit_rev = self.edit_rev.wrapping_add(1);
                self.io_rx = None;
                self.io_busy = None;
                let fname = path.file_name().unwrap_or_default().to_string_lossy();
                if is_slideshow_autostart_ext(&path) {
                    self.deck.active_slide = self.deck.first_visible_slide();
                    self.show_active = true;
                    self.presenter_view = false;
                    self.laser_pointer = false;
                    self.show_blank = PresenterBlank::None;
                    self.show_ended = false;
                    let now = ctx.input(|i| i.time);
                    self.show_timer_start = Some(now);
                    self.show_timer_paused = false;
                    self.show_timer_accum = 0.0;
                    self.show_slide_t0 = now;
                    Some(format!("Opened {fname} — started slide show ({count} slide(s))"))
                } else {
                    Some(format!("Opened {fname} ({count} slide(s))"))
                }
            }
            Ok(SlidesIoEvent::Saved { path, is_pptx, save_rev }) => {
                if is_pptx {
                    self.last_file = Some(path.clone());
                }
                self.dirty = self.edit_rev != save_rev;
                self.io_rx = None;
                self.io_busy = None;
                Some(format!(
                    "Saved {}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ))
            }
            Ok(SlidesIoEvent::Error(e)) => {
                self.io_rx = None;
                self.io_busy = None;
                Some(e)
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.io_rx = None;
                self.io_busy = None;
                Some("Presentation I/O worker stopped unexpectedly".into())
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
                None
            }
        }
    }

    pub fn undo_public(&mut self) -> Option<String> {
        let prev = self.undo_stack.pop()?;
        self.redo_stack.push(self.deck.clone());
        self.deck = prev;
        self.selected_els.clear();
        self.editing_el = None;
        self.drag_el = None;
        self.resize_el = None;
        self.undo_pushed_inline = None;
        self.undo_pushed_notes = None;
        self.undo_pushed_fmt = None;
        self.undo_pushed_comment = None;
        self.mark_dirty();
        Some("Undid last slide change".into())
    }

    pub fn redo_public(&mut self) -> Option<String> {
        let next = self.redo_stack.pop()?;
        self.undo_stack.push(self.deck.clone());
        self.deck = next;
        self.selected_els.clear();
        self.editing_el = None;
        self.drag_el = None;
        self.resize_el = None;
        self.undo_pushed_inline = None;
        self.undo_pushed_notes = None;
        self.undo_pushed_fmt = None;
        self.undo_pushed_comment = None;
        self.mark_dirty();
        Some("Redid slide change".into())
    }

    /// Synchronize native OS fullscreen mode cleanly when entering/exiting Slide Show (`F5`).
    pub fn sync_fullscreen(&mut self, ctx: &egui::Context) -> bool {
        let want_fs = self.show_active
            && self.dialogs.show_type != crate::slides_dialogs::ShowType::IndividualWindow;
        if want_fs != self.was_fullscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(want_fs));
            self.was_fullscreen = want_fs;
            if want_fs {
                self.preview_t0 = Some(ctx.input(|i| i.time));
            }
        }
        self.show_active
    }

    fn active_idx(&self) -> usize {
        self.deck.active_slide.min(self.deck.slides.len().saturating_sub(1))
    }

    fn primary_el(&self) -> Option<u32> {
        self.selected_els.last().copied()
    }

    fn first_selected_mut(&mut self) -> Option<&mut SlideElement> {
        let id = self.primary_el()?;
        let si = self.active_idx();
        self.deck.slides.get_mut(si)?.elements.iter_mut().find(|e| e.id == id)
    }

    fn modify_selected_els(&mut self, mut f: impl FnMut(&mut SlideElement)) -> bool {
        if self.selected_els.is_empty() {
            return false;
        }
        let ids = self.selected_els.clone();
        self.push_undo();
        let si = self.active_idx();
        if let Some(slide) = self.deck.slides.get_mut(si) {
            for el in &mut slide.elements {
                if ids.contains(&el.id) {
                    f(el);
                }
            }
            true
        } else {
            false
        }
    }

    fn move_slide_rel(&mut self, delta: isize) {
        let len = self.deck.slides.len();
        if len == 0 {
            return;
        }
        let cur = self.active_idx() as isize;
        let next = (cur + delta).clamp(0, (len - 1) as isize) as usize;
        if next != self.active_idx() {
            self.deck.active_slide = next;
            self.selected_els.clear();
            self.editing_el = None;
        }
    }

    /// Inclusive 0-based `(lo, hi)` slide range honoring *Set Up Slide Show* range settings.
    fn show_slide_bounds(&self) -> (usize, usize) {
        let len = self.deck.slides.len();
        if len == 0 {
            return (0, 0);
        }
        if self.dialogs.show_all_slides {
            (0, len - 1)
        } else {
            let lo = self.dialogs.slide_from.saturating_sub(1).min(len - 1);
            let hi = self.dialogs.slide_to.saturating_sub(1).clamp(lo, len - 1);
            (lo, hi)
        }
    }

    fn first_show_slide(&self) -> usize {
        let (lo, hi) = self.show_slide_bounds();
        self.deck
            .slides
            .iter()
            .enumerate()
            .skip(lo)
            .take(hi.saturating_sub(lo) + 1)
            .find(|(_, s)| !s.hidden)
            .map(|(i, _)| i)
            .unwrap_or(lo)
    }

    fn last_show_slide(&self) -> usize {
        let (lo, hi) = self.show_slide_bounds();
        self.deck
            .slides
            .iter()
            .enumerate()
            .skip(lo)
            .take(hi.saturating_sub(lo) + 1)
            .rfind(|(_, s)| !s.hidden)
            .map(|(i, _)| i)
            .unwrap_or(hi)
    }

    fn next_show_slide(&self, from: usize) -> Option<usize> {
        let (lo, hi) = self.show_slide_bounds();
        if from >= hi {
            return None;
        }
        let start = from.saturating_add(1).max(lo);
        self.deck
            .slides
            .iter()
            .enumerate()
            .skip(start)
            .take(hi.saturating_sub(start) + 1)
            .find(|(_, s)| !s.hidden)
            .map(|(i, _)| i)
    }

    fn prev_show_slide(&self, from: usize) -> Option<usize> {
        let (lo, hi) = self.show_slide_bounds();
        if from <= lo {
            return None;
        }
        let end = from.min(hi + 1);
        self.deck
            .slides
            .iter()
            .enumerate()
            .skip(lo)
            .take(end.saturating_sub(lo))
            .rfind(|(_, s)| !s.hidden)
            .map(|(i, _)| i)
    }

    fn move_slide_show_rel(&mut self, delta: isize) {
        if self.show_ended {
            if delta >= 0 {
                self.rehearse_mode = false;
                self.ink_mode = false;
                self.presenter_view = false;
                self.laser_pointer = false;
                self.show_active = false;
                self.show_blank = PresenterBlank::None;
                self.show_ended = false;
            } else {
                self.show_ended = false;
            }
            return;
        }
        let cur = self.active_idx();
        let next = if delta >= 0 {
            self.next_show_slide(cur).or_else(|| {
                self.dialogs.loop_until_esc.then(|| self.first_show_slide())
            })
        } else {
            self.prev_show_slide(cur).or_else(|| {
                self.dialogs.loop_until_esc.then(|| self.last_show_slide())
            })
        };
        if let Some(n) = next {
            self.deck.active_slide = n;
            self.selected_els.clear();
            self.editing_el = None;
        } else if delta >= 0 {
            self.show_ended = true;
        }
    }

    fn record_rehearse_timing(&mut self, slide_idx: usize, now: f64) {
        if !self.rehearse_mode {
            return;
        }
        let elapsed_ms = ((now - self.show_slide_t0).max(0.0) * 1000.0)
            .round()
            .min(u32::MAX as f64) as u32;
        if let Some(s) = self.deck.slides.get_mut(slide_idx) {
            s.rehearse_ms = elapsed_ms;
            self.mark_dirty();
        }
    }

    fn open_dialog(&mut self) -> Option<String> {
        if self.io_rx.is_some() {
            return Some("Presentation I/O already in progress…".into());
        }
        let path = rfd::FileDialog::new()
            .add_filter(
                "Presentations",
                &["pptx", "ppsx", "potx", "pptm", "pps", "odp", "ppt", "bslides", "json"],
            )
            .pick_file()?;
        let fname = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.io_rx = Some(rx);
        self.io_busy = Some(format!("Opening {fname}…"));
        std::thread::spawn(move || {
            let res = if is_ooxml_slides_ext(&path) {
                bharat_slides::read_pptx(&path)
            } else {
                import_presentation(&path)
            };
            let ev = match res {
                Ok(deck) => SlidesIoEvent::Opened { path, deck },
                Err(e) => SlidesIoEvent::Error(format!("Open failed: {e}")),
            };
            let _ = tx.send(ev);
        });
        Some(format!("Opening {fname}…"))
    }

    fn save_dialog(&mut self, default_ext: &str, force_as: bool) -> Option<String> {
        if self.io_rx.is_some() {
            return Some("Presentation I/O already in progress…".into());
        }
        let path = if !force_as
            && default_ext == "pptx"
            && let Some(p) = self.last_file.clone()
            && is_ooxml_slides_ext(&p)
        {
            p
        } else {
            let mut dlg = rfd::FileDialog::new()
                .set_file_name(format!("Presentation.{default_ext}"));
            dlg = match default_ext {
                "pdf" => dlg.add_filter("PDF Document", &["pdf"]),
                "odp" => dlg.add_filter("OpenDocument Presentation", &["odp"]),
                _ => dlg.add_filter("PowerPoint Presentation", &["pptx", "ppsx", "potx", "pptm"]),
            };
            dlg.save_file()?
        };
        let fname = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let is_pptx = is_ooxml_slides_ext(&path);
        let save_rev = self.edit_rev;
        let deck_snapshot = self.deck.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.io_rx = Some(rx);
        self.io_busy = Some(format!("Saving {fname}…"));
        std::thread::spawn(move || {
            let res = if is_ooxml_slides_ext(&path) {
                bharat_slides::write_pptx(&deck_snapshot, &path)
            } else {
                export_presentation(&deck_snapshot, &path)
            };
            let ev = match res {
                Ok(()) => SlidesIoEvent::Saved { path, is_pptx, save_rev },
                Err(e) => SlidesIoEvent::Error(format!("Save failed: {e}")),
            };
            let _ = tx.send(ev);
        });
        Some(format!("Saving {fname}…"))
    }

    fn apply_action(&mut self, act: SlidesAction, ctx: &egui::Context) -> Option<String> {
        let si = self.active_idx();
        match act {
            SlidesAction::NewDeck => {
                self.push_undo();
                self.deck = SlideDeck::blank("Presentation1");
                self.selected_els.clear();
                self.editing_el = None;
                self.last_file = None;
                self.dirty = false;
                Some("Created new blank presentation".into())
            }
            SlidesAction::OpenDeck => self.open_dialog(),
            SlidesAction::SavePptx => self.save_dialog("pptx", false),
            SlidesAction::SaveAsOdp => self.save_dialog("odp", true),
            SlidesAction::ExportPdf => self.save_dialog("pdf", true),
            SlidesAction::Undo => {
                let prev = self.undo_stack.pop()?;
                self.redo_stack.push(self.deck.clone());
                self.deck = prev;
                self.selected_els.clear();
                self.editing_el = None;
                self.drag_el = None;
                self.resize_el = None;
                self.undo_pushed_inline = None;
                self.undo_pushed_notes = None;
                self.undo_pushed_fmt = None;
                self.undo_pushed_comment = None;
                self.mark_dirty();
                Some("Undo".into())
            }
            SlidesAction::Redo => {
                let next = self.redo_stack.pop()?;
                self.undo_stack.push(self.deck.clone());
                self.deck = next;
                self.selected_els.clear();
                self.editing_el = None;
                self.drag_el = None;
                self.resize_el = None;
                self.undo_pushed_inline = None;
                self.undo_pushed_notes = None;
                self.undo_pushed_fmt = None;
                self.undo_pushed_comment = None;
                self.mark_dirty();
                Some("Redo".into())
            }
            SlidesAction::Cut => {
                if let Some(id) = self.primary_el() {
                    self.push_undo();
                    if let Some(pos) = self.deck.slides[si].elements.iter().position(|e| e.id == id) {
                        let el = self.deck.slides[si].elements.remove(pos);
                        ctx.copy_text(el.text.clone());
                        self.clipboard_el = Some(el);
                        self.selected_els.clear();
                        return Some("Cut element".into());
                    }
                }
                None
            }
            SlidesAction::Copy => {
                if let Some(id) = self.primary_el()
                    && let Some(el) = self.deck.slides[si].elements.iter().find(|e| e.id == id)
                {
                    ctx.copy_text(el.text.clone());
                    self.clipboard_el = Some(el.clone());
                    return Some("Copied element".into());
                }
                None
            }
            SlidesAction::Paste => {
                if let Some(mut el) = self.clipboard_el.clone() {
                    self.push_undo();
                    el.id = self.deck.alloc_id();
                    el.x = (el.x + 0.03).min(0.85);
                    el.y = (el.y + 0.03).min(0.85);
                    let id = el.id;
                    self.deck.slides[si].elements.push(el);
                    self.selected_els = vec![id];
                    Some("Pasted element".into())
                } else {
                    None
                }
            }
            SlidesAction::Duplicate => {
                if let Some(id) = self.primary_el() {
                    if let Some(mut el) = self.deck.slides[si].elements.iter().find(|e| e.id == id).cloned() {
                        self.push_undo();
                        el.id = self.deck.alloc_id();
                        el.x = (el.x + 0.03).min(0.85);
                        el.y = (el.y + 0.03).min(0.85);
                        let new_id = el.id;
                        self.deck.slides[si].elements.push(el);
                        self.selected_els = vec![new_id];
                        return Some("Duplicated element (Ctrl+D)".into());
                    }
                }
                self.apply_action(SlidesAction::DuplicateSlide, ctx)
            }
            SlidesAction::Delete => {
                if !self.selected_els.is_empty() {
                    self.push_undo();
                    let ids = self.selected_els.clone();
                    self.deck.slides[si].elements.retain(|e| !ids.contains(&e.id));
                    self.selected_els.clear();
                    self.editing_el = None;
                    Some("Deleted selected shape(s)".into())
                } else {
                    Some("Select an object to delete, or click × on the slide thumbnail / right-click → Delete Slide".into())
                }
            }
            SlidesAction::FormatPainter => {
                if let Some(fp) = self.format_painter.take() {
                    if self.modify_selected_els(|e| {
                        e.bold = fp.bold;
                        e.italic = fp.italic;
                        e.underline = fp.underline;
                        e.strike = fp.strike;
                        e.font_size = fp.font_size;
                        e.fill_hex = fp.fill_hex.clone();
                        e.stroke_hex = fp.stroke_hex.clone();
                        e.text_color_hex = fp.text_color_hex.clone();
                        e.align = fp.align;
                    }) {
                        return Some("Applied Format Painter".into());
                    }
                    return Some("Format Painter cancelled".into());
                }
                if let Some(id) = self.primary_el()
                    && let Some(e) = self.deck.slides[si].elements.iter().find(|e| e.id == id)
                {
                    self.format_painter = Some(CopiedFormat {
                        bold: e.bold,
                        italic: e.italic,
                        underline: e.underline,
                        strike: e.strike,
                        font_size: e.font_size,
                        fill_hex: e.fill_hex.clone(),
                        stroke_hex: e.stroke_hex.clone(),
                        text_color_hex: e.text_color_hex.clone(),
                        align: e.align,
                    });
                    return Some("Format Painter copied — select target & press Ctrl+Shift+C".into());
                }
                None
            }
            SlidesAction::NewSlide(layout) => {
                self.push_undo();
                let idx = self.deck.add_slide(layout, "New Slide");
                self.selected_els.clear();
                self.editing_el = None;
                Some(format!("Added Slide {}", idx + 1))
            }
            SlidesAction::SetLayout(lay) => {
                self.push_undo();
                self.deck.apply_layout(si, lay);
                self.selected_els.clear();
                self.editing_el = None;
                Some(format!("Layout: {}", lay.label()))
            }
            SlidesAction::DuplicateSlide => {
                self.push_undo();
                if let Some(idx) = self.deck.duplicate_slide(si) {
                    self.selected_els.clear();
                    return Some(format!("Duplicated to Slide {}", idx + 1));
                }
                None
            }
            SlidesAction::DeleteSlide => {
                if self.deck.slides.len() <= 1 {
                    return Some("Cannot delete the only slide".into());
                }
                self.push_undo();
                self.deck.delete_slide(si);
                self.selected_els.clear();
                self.editing_el = None;
                Some("Deleted slide".into())
            }
            SlidesAction::ToggleHideSlide => {
                self.push_undo();
                self.deck.slides[si].hidden = !self.deck.slides[si].hidden;
                Some(if self.deck.slides[si].hidden { "Slide hidden from show".into() } else { "Slide visible".into() })
            }
            SlidesAction::MoveSlideUp => {
                if si > 0 {
                    self.push_undo();
                    self.deck.move_slide(si, si - 1);
                    return Some("Moved slide up".into());
                }
                None
            }
            SlidesAction::MoveSlideDown => {
                if si + 1 < self.deck.slides.len() {
                    self.push_undo();
                    self.deck.move_slide(si, si + 1);
                    return Some("Moved slide down".into());
                }
                None
            }
            SlidesAction::ToggleBold => {
                let target = !self.first_selected_mut().map(|e| e.bold).unwrap_or(false);
                self.modify_selected_els(|e| e.bold = target);
                None
            }
            SlidesAction::ToggleItalic => {
                let target = !self.first_selected_mut().map(|e| e.italic).unwrap_or(false);
                self.modify_selected_els(|e| e.italic = target);
                None
            }
            SlidesAction::ToggleUnderline => {
                let target = !self.first_selected_mut().map(|e| e.underline).unwrap_or(false);
                self.modify_selected_els(|e| e.underline = target);
                None
            }
            SlidesAction::ToggleStrike => {
                let target = !self.first_selected_mut().map(|e| e.strike).unwrap_or(false);
                self.modify_selected_els(|e| e.strike = target);
                None
            }
            SlidesAction::ToggleSuperscript => {
                self.modify_selected_els(|e| { e.superscript = !e.superscript; if e.superscript { e.subscript = false; } });
                None
            }
            SlidesAction::ToggleSubscript => {
                self.modify_selected_els(|e| { e.subscript = !e.subscript; if e.subscript { e.superscript = false; } });
                None
            }
            SlidesAction::GrowFont => {
                self.modify_selected_els(|e| e.font_size = (e.font_size + 2.0).min(72.0));
                None
            }
            SlidesAction::ShrinkFont => {
                self.modify_selected_els(|e| e.font_size = (e.font_size - 2.0).max(8.0));
                None
            }
            SlidesAction::ClearFormatting => {
                if self.modify_selected_els(SlideElement::clear_formatting) {
                    Some("Cleared formatting".into())
                } else {
                    Some("Select an element first".into())
                }
            }
            SlidesAction::SetAlign(a) => {
                self.modify_selected_els(|e| e.align = a);
                None
            }
            SlidesAction::IndentList => {
                self.modify_selected_els(|e| e.list_level = (e.list_level + 1).min(5));
                None
            }
            SlidesAction::OutdentList => {
                self.modify_selected_els(|e| e.list_level = e.list_level.saturating_sub(1));
                None
            }
            SlidesAction::ToggleBullets => {
                let target = if self.first_selected_mut().is_some_and(|e| e.list_level > 0) { 0 } else { 1 };
                self.modify_selected_els(|e| e.list_level = target);
                None
            }
            SlidesAction::OpenSmartArtStudio => {
                self.smartart_studio = crate::smartart_ui::SmartArtStudioState {
                    open: true,
                    for_writer: false,
                    editing_slide_el: None,
                    ..Default::default()
                };
                None
            }
            SlidesAction::OpenHeaderFooter => {
                let sel = self.selected_els.last().copied();
                self.dialogs.open_dialog(crate::slides_dialogs::SlidesDialogKind::HeaderFooter, &self.deck, sel);
                None
            }
            SlidesAction::OpenActionSettings => {
                let sel = self.selected_els.last().copied();
                self.dialogs.open_dialog(crate::slides_dialogs::SlidesDialogKind::ActionSettings, &self.deck, sel);
                None
            }
            SlidesAction::OpenPageSetup => {
                let sel = self.selected_els.last().copied();
                self.dialogs.open_dialog(crate::slides_dialogs::SlidesDialogKind::PageSetup, &self.deck, sel);
                None
            }
            SlidesAction::OpenFormatBackground => {
                let sel = self.selected_els.last().copied();
                self.dialogs.open_dialog(crate::slides_dialogs::SlidesDialogKind::FormatBackground, &self.deck, sel);
                None
            }
            SlidesAction::OpenEffectOptions => {
                let sel = self.selected_els.last().copied();
                self.dialogs.open_dialog(crate::slides_dialogs::SlidesDialogKind::EffectOptions, &self.deck, sel);
                None
            }
            SlidesAction::OpenSetUpShow => {
                let sel = self.selected_els.last().copied();
                self.dialogs.open_dialog(crate::slides_dialogs::SlidesDialogKind::SetUpShow, &self.deck, sel);
                None
            }
            SlidesAction::OpenMasterEditor => {
                self.master_bg_draft = self.deck.bg_hex.clone();
                self.master_accent_draft = self.deck.accent_hex.clone();
                self.master_footer_draft = self.deck.master_footer.clone();
                self.master_open = true;
                None
            }
            SlidesAction::ApplyDeckTemplate(id) => {
                self.push_undo();
                self.deck = bharat_slides::create_deck_from_template(id);
                self.selected_els.clear();
                self.editing_el = None;
                self.mark_dirty();
                Some(format!("Loaded template: {}", self.deck.title))
            }
            SlidesAction::ExportHtml5Bundle => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("presentation.html")
                    .add_filter("HTML5 Slideshow Bundle", &["html"])
                    .save_file()
                {
                    let html = bharat_slides::export_html5_slideshow(&self.deck);
                    match std::fs::write(&path, html) {
                        Ok(()) => Some(format!("Exported HTML5 bundle: {}", path.file_name().unwrap_or_default().to_string_lossy())),
                        Err(e) => Some(format!("HTML5 export failed: {e}")),
                    }
                } else {
                    None
                }
            }
            SlidesAction::ExportHandoutSvg => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("handout.svg")
                    .add_filter("SVG Handout", &["svg"])
                    .save_file()
                {
                    let svg = bharat_slides::export_handout_svg(&self.deck);
                    match std::fs::write(&path, svg) {
                        Ok(()) => Some(format!("Exported Handout SVG: {}", path.file_name().unwrap_or_default().to_string_lossy())),
                        Err(e) => Some(format!("Handout SVG export failed: {e}")),
                    }
                } else {
                    None
                }
            }
            SlidesAction::SetAnimTrigger(trig) => {
                if self.modify_selected_els(|e| e.anim_trigger = trig) {
                    Some(format!("Animation start: {:?}", trig))
                } else {
                    Some("Select an element first".into())
                }
            }
            SlidesAction::InsertShape(kind) => {
                self.push_undo();
                let default_txt = match kind {
                    ShapeKind::TextBox => "",
                    ShapeKind::Callout => "Callout",
                    ShapeKind::Picture => "Picture Placeholder",
                    ShapeKind::Line | ShapeKind::Connector | ShapeKind::RightArrow | ShapeKind::LeftArrow | ShapeKind::Star => "",
                    _ => kind.label(),
                };
                if let Some(id) = self.deck.add_element(si, kind, default_txt) {
                    self.selected_els = vec![id];
                    if kind == ShapeKind::TextBox {
                        self.editing_el = Some(id);
                        self.focus_edit_el = true;
                        self.show_format_pane = true;
                    } else {
                        self.show_format_pane = matches!(kind, ShapeKind::Rect | ShapeKind::RoundedRect | ShapeKind::Ellipse | ShapeKind::Callout);
                    }
                    return Some(format!("Inserted {}", kind.label()));
                }
                None
            }
            SlidesAction::BringToFront => {
                if let Some(id) = self.primary_el()
                    && let Some(pos) = self.deck.slides[si].elements.iter().position(|e| e.id == id)
                {
                    self.push_undo();
                    let el = self.deck.slides[si].elements.remove(pos);
                    self.deck.slides[si].elements.push(el);
                    return Some("Brought to front".into());
                }
                None
            }
            SlidesAction::BringForward => {
                if let Some(id) = self.primary_el()
                    && let Some(pos) = self.deck.slides[si].elements.iter().position(|e| e.id == id)
                    && pos + 1 < self.deck.slides[si].elements.len()
                {
                    self.push_undo();
                    self.deck.slides[si].elements.swap(pos, pos + 1);
                    return Some("Brought forward".into());
                }
                None
            }
            SlidesAction::SendBackward => {
                if let Some(id) = self.primary_el()
                    && let Some(pos) = self.deck.slides[si].elements.iter().position(|e| e.id == id)
                    && pos > 0
                {
                    self.push_undo();
                    self.deck.slides[si].elements.swap(pos, pos - 1);
                    return Some("Sent backward".into());
                }
                None
            }
            SlidesAction::SendToBack => {
                if let Some(id) = self.primary_el()
                    && let Some(pos) = self.deck.slides[si].elements.iter().position(|e| e.id == id)
                {
                    self.push_undo();
                    let el = self.deck.slides[si].elements.remove(pos);
                    self.deck.slides[si].elements.insert(0, el);
                    return Some("Sent to back".into());
                }
                None
            }
            SlidesAction::Group => {
                if self.selected_els.len() >= 2 {
                    let gid = self.group_counter;
                    self.group_counter += 1;
                    self.modify_selected_els(|e| e.group_id = Some(gid));
                    self.last_group = Some(self.selected_els.clone());
                    Some(format!("Grouped {} shapes", self.selected_els.len()))
                } else {
                    Some("Shift+Click 2+ shapes to group".into())
                }
            }
            SlidesAction::Ungroup => {
                let ungrouped_ids: Vec<u32> = self.deck.slides[si]
                    .elements
                    .iter()
                    .filter(|e| self.selected_els.contains(&e.id) && e.group_id.is_some())
                    .map(|e| e.id)
                    .collect();
                if self.modify_selected_els(|e| e.group_id = None) {
                    if !ungrouped_ids.is_empty() {
                        self.last_group = Some(ungrouped_ids);
                    }
                    Some("Ungrouped".into())
                } else {
                    Some("Select a grouped shape first".into())
                }
            }
            SlidesAction::Regroup => {
                if let Some(prev) = self.last_group.clone() {
                    let valid: Vec<u32> = self.deck.slides[si]
                        .elements
                        .iter()
                        .filter(|e| prev.contains(&e.id))
                        .map(|e| e.id)
                        .collect();
                    if valid.len() >= 2 {
                        let gid = self.group_counter;
                        self.group_counter += 1;
                        self.selected_els = valid.clone();
                        self.modify_selected_els(|e| e.group_id = Some(gid));
                        return Some(format!("Regrouped {} shapes", valid.len()));
                    }
                }
                let gid = self.group_counter.saturating_sub(1).max(1);
                let ids: Vec<u32> = self.deck.slides[si]
                    .elements
                    .iter()
                    .filter(|e| e.group_id == Some(gid))
                    .map(|e| e.id)
                    .collect();
                if !ids.is_empty() {
                    self.selected_els = ids;
                    return Some("Regrouped last group".into());
                }
                Some("Nothing to regroup".into())
            }
            SlidesAction::ApplyTheme(idx) => {
                if let Some(preset) = THEME_PRESETS.get(idx) {
                    self.push_undo();
                    self.deck.apply_theme(*preset);
                    return Some(format!("Applied theme \"{}\"", preset.name));
                }
                None
            }
            SlidesAction::SetSlideSize(sz) => {
                self.push_undo();
                self.deck.slide_size = sz;
                Some(format!("Slide size: {sz:?}"))
            }
            SlidesAction::SetTransition(tr) => {
                self.push_undo();
                self.deck.slides[si].transition = tr;
                self.preview_t0 = Some(ctx.input(|i| i.time));
                Some(format!("Transition: {tr:?}"))
            }
            SlidesAction::ApplyTransitionAll => {
                self.push_undo();
                let tr = self.deck.slides[si].transition;
                for s in &mut self.deck.slides {
                    s.transition = tr;
                }
                Some(format!("Applied {tr:?} to all slides"))
            }
            SlidesAction::SetAnimation(ak) => {
                if self.modify_selected_els(|e| e.animation = ak) {
                    self.anim_painter = Some(ak);
                    self.preview_t0 = Some(ctx.input(|i| i.time));
                    Some(format!("Animation: {ak:?}"))
                } else {
                    Some("Select a shape first to apply animation".into())
                }
            }
            SlidesAction::PreviewAnimation => {
                self.preview_t0 = Some(ctx.input(|i| i.time));
                Some("Previewing slide animation/transition".into())
            }
            SlidesAction::ApplyAnimPainter => {
                if let Some(ak) = self.anim_painter {
                    self.modify_selected_els(|e| e.animation = ak);
                    self.preview_t0 = Some(ctx.input(|i| i.time));
                    Some(format!("Applied animation {ak:?}"))
                } else {
                    Some("Select an animated shape first".into())
                }
            }
            SlidesAction::StartFromBeginning => {
                self.deck.active_slide = self.first_show_slide();
                self.show_active = true;
                self.presenter_view = false;
                self.laser_pointer = false;
                self.ink_mode = false;
                self.rehearse_mode = false;
                self.show_blank = PresenterBlank::None;
                self.show_ended = false;
                let now = ctx.input(|i| i.time);
                self.show_timer_start = Some(now);
                self.show_timer_paused = false;
                self.show_timer_accum = 0.0;
                self.show_slide_t0 = now;
                None
            }
            SlidesAction::StartFromCurrent => {
                self.show_active = true;
                self.presenter_view = false;
                self.laser_pointer = false;
                self.ink_mode = false;
                self.rehearse_mode = false;
                self.show_blank = PresenterBlank::None;
                self.show_ended = false;
                let now = ctx.input(|i| i.time);
                self.show_timer_start = Some(now);
                self.show_timer_paused = false;
                self.show_timer_accum = 0.0;
                self.show_slide_t0 = now;
                None
            }
            SlidesAction::StartPresenterView => {
                self.show_active = true;
                self.presenter_view = true;
                self.laser_pointer = false;
                self.ink_mode = false;
                self.rehearse_mode = false;
                self.show_blank = PresenterBlank::None;
                self.show_ended = false;
                let now = ctx.input(|i| i.time);
                self.show_timer_start = Some(now);
                self.show_timer_paused = false;
                self.show_timer_accum = 0.0;
                self.show_slide_t0 = now;
                None
            }
            SlidesAction::RehearseTimings => {
                self.deck.active_slide = self.deck.first_visible_slide();
                self.show_active = true;
                self.presenter_view = true;
                self.laser_pointer = false;
                self.ink_mode = false;
                self.rehearse_mode = true;
                self.show_blank = PresenterBlank::None;
                self.show_ended = false;
                let now = ctx.input(|i| i.time);
                self.show_timer_start = Some(now);
                self.show_timer_paused = false;
                self.show_timer_accum = 0.0;
                self.show_slide_t0 = now;
                Some("Rehearsing timings — advance slides to record elapsed time per slide".into())
            }
            SlidesAction::ToggleAnimPane => {
                self.show_anim_pane = !self.show_anim_pane;
                if self.show_anim_pane {
                    self.show_format_pane = false;
                    self.show_comments_pane = false;
                }
                None
            }
            SlidesAction::InsertPictureFile => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "gif", "bmp", "webp"])
                    .pick_file()
                {
                    let p_str = path.to_string_lossy().to_string();
                    self.push_undo();
                    if let Some(id) = self.deck.add_element(si, ShapeKind::Picture, "") {
                        if let Some(el) = self.deck.slides[si].elements.iter_mut().find(|e| e.id == id) {
                            el.x = 0.25;
                            el.y = 0.22;
                            el.w = 0.45;
                            el.h = 0.48;
                            el.image_path = Some(p_str.clone());
                            el.fill_hex = None;
                            el.stroke_hex = None;
                        }
                        self.selected_els = vec![id];
                        self.image_cache.remove(&p_str);
                        self.image_failed_at.remove(&p_str);
                        return Some(format!("Inserted image: {}", path.file_name().and_then(|n| n.to_str()).unwrap_or("image.png")));
                    }
                    None
                } else {
                    None
                }
            }
            SlidesAction::AddComment => {
                self.show_comments_pane = true;
                self.push_undo();
                self.deck.add_comment(si, "You", "Review comment");
                Some("Added comment (Ctrl+Alt+M)".into())
            }
            SlidesAction::SpellCheck => {
                let s = &self.deck.slides[si];
                let words: usize = s.title.split_whitespace().count()
                    + s.bullets.iter().map(|b| b.split_whitespace().count()).sum::<usize>()
                    + s.elements.iter().map(|e| e.text.split_whitespace().count()).sum::<usize>();
                Some(format!("Word count: {words} word(s) on Slide {} (spell check not yet available)", si + 1))
            }
            SlidesAction::ToggleGridlines => { self.show_gridlines = !self.show_gridlines; None }
            SlidesAction::ToggleRuler => { self.show_ruler = !self.show_ruler; None }
            SlidesAction::ToggleNotes => { self.show_notes = !self.show_notes; None }
            SlidesAction::ToggleSorter => { self.sorter_view = !self.sorter_view; None }
            SlidesAction::ToggleFormatPane => {
                self.show_format_pane = !self.show_format_pane;
                if self.show_format_pane { self.show_comments_pane = false; self.show_anim_pane = false; }
                None
            }
            SlidesAction::ToggleCommentsPane => {
                self.show_comments_pane = !self.show_comments_pane;
                if self.show_comments_pane { self.show_format_pane = false; self.show_anim_pane = false; }
                None
            }
            SlidesAction::SetZoom(z) => { self.zoom_pct = z.clamp(50, 200); None }
            SlidesAction::OpenShortcuts => { self.shortcuts_open = true; None }
        }
    }

    fn dispatch_keytip(&mut self, kt: SlidesKtAction, ctx: &egui::Context) -> Option<String> {
        let act = match kt {
            SlidesKtAction::Tab(t) => { self.active_tab = t; return None; }
            SlidesKtAction::NewDeck => SlidesAction::NewDeck,
            SlidesKtAction::OpenDeck => SlidesAction::OpenDeck,
            SlidesKtAction::SavePptx => SlidesAction::SavePptx,
            SlidesKtAction::ExportPdf => SlidesAction::ExportPdf,
            SlidesKtAction::NewSlide => SlidesAction::NewSlide(SlideLayout::TitleAndContent),
            SlidesKtAction::DuplicateSlide => SlidesAction::DuplicateSlide,
            SlidesKtAction::DeleteSlide => SlidesAction::DeleteSlide,
            SlidesKtAction::InsertTextBox => SlidesAction::InsertShape(ShapeKind::TextBox),
            SlidesKtAction::InsertTable => SlidesAction::InsertShape(ShapeKind::Table),
            SlidesKtAction::InsertChart => SlidesAction::InsertShape(ShapeKind::Chart),
            SlidesKtAction::InsertRect => SlidesAction::InsertShape(ShapeKind::Rect),
            SlidesKtAction::InsertCircle => SlidesAction::InsertShape(ShapeKind::Ellipse),
            SlidesKtAction::StartFromStart => SlidesAction::StartFromBeginning,
            SlidesKtAction::StartFromCurrent => SlidesAction::StartFromCurrent,
            SlidesKtAction::ToggleGridlines => SlidesAction::ToggleGridlines,
            SlidesKtAction::ToggleNotes => SlidesAction::ToggleNotes,
            SlidesKtAction::ToggleSorter => SlidesAction::ToggleSorter,
            SlidesKtAction::AddComment => SlidesAction::AddComment,
            SlidesKtAction::SpellCheck => SlidesAction::SpellCheck,
        };
        self.apply_action(act, ctx)
    }

    /// Full DeckCraft + PowerPoint keyboard shortcut dispatcher!
    fn handle_shortcuts(&mut self, ui: &Ui, ctx: &egui::Context, text_focused: bool) -> Option<String> {
        if self.shortcuts_open {
            return None;
        }
        let events = ui.input(|i| i.events.clone());
        let mut msg = None;

        // Presenter / Slide Show mode shortcuts (`B`/`.` black, `W`/`,` white, `I` ink, `C` clear ink, arrows/Space, `Esc`).
        if self.show_active {
            let now = ctx.input(|i| i.time);
            for ev in events {
                if let egui::Event::Key { key, pressed: true, .. } = ev {
                    match key {
                        Key::Escape => {
                            let cur = self.active_idx();
                            if !self.show_ended {
                                self.record_rehearse_timing(cur, now);
                            }
                            self.rehearse_mode = false;
                            self.ink_mode = false;
                            self.presenter_view = false;
                            self.laser_pointer = false;
                            self.show_active = false;
                            self.show_blank = PresenterBlank::None;
                            self.show_ended = false;
                        }
                        Key::B | Key::Period => {
                            if !self.show_ended {
                                self.show_blank = if self.show_blank == PresenterBlank::Black { PresenterBlank::None } else { PresenterBlank::Black };
                            }
                        }
                        Key::W | Key::Comma => {
                            if !self.show_ended {
                                self.show_blank = if self.show_blank == PresenterBlank::White { PresenterBlank::None } else { PresenterBlank::White };
                            }
                        }
                        Key::I => {
                            if !self.show_ended {
                                self.ink_mode = !self.ink_mode;
                            }
                        }
                        Key::C => {
                            let cur = self.active_idx();
                            self.ink_strokes.retain(|(idx, _)| *idx != cur);
                        }
                        Key::ArrowRight | Key::ArrowDown | Key::PageDown | Key::Space | Key::Enter => {
                            let cur = self.active_idx();
                            if !self.show_ended {
                                self.record_rehearse_timing(cur, now);
                            }
                            self.show_blank = PresenterBlank::None;
                            self.move_slide_show_rel(1);
                            self.show_slide_t0 = now;
                        }
                        Key::ArrowLeft | Key::ArrowUp | Key::PageUp | Key::Backspace => {
                            let cur = self.active_idx();
                            if !self.show_ended {
                                self.record_rehearse_timing(cur, now);
                            }
                            self.show_blank = PresenterBlank::None;
                            self.move_slide_show_rel(-1);
                            self.show_slide_t0 = now;
                        }
                        Key::Home => {
                            let cur = self.active_idx();
                            if !self.show_ended {
                                self.record_rehearse_timing(cur, now);
                            }
                            self.show_ended = false;
                            self.deck.active_slide = self.deck.first_visible_slide();
                            self.show_slide_t0 = now;
                        }
                        Key::End => {
                            let cur = self.active_idx();
                            if !self.show_ended {
                                self.record_rehearse_timing(cur, now);
                            }
                            self.show_ended = false;
                            self.deck.active_slide = self.deck.last_visible_slide();
                            self.show_slide_t0 = now;
                        }
                        _ => {}
                    }
                }
            }
            return None;
        }

        if text_focused {
            for ev in events {
                if let egui::Event::Key { key, pressed: true, modifiers, .. } = ev {
                    let ctrl = modifiers.ctrl || modifiers.command;
                    let shift = modifiers.shift;
                    match key {
                        Key::Escape => {
                            self.editing_el = None;
                            self.undo_pushed_inline = None;
                            self.undo_pushed_notes = None;
                            self.undo_pushed_comment = None;
                        }
                        Key::S if ctrl && shift => msg = self.save_dialog("pptx", true),
                        Key::S if ctrl => msg = self.save_dialog("pptx", false),
                        Key::F5 if shift => msg = self.apply_action(SlidesAction::StartFromCurrent, ctx),
                        Key::F5 => msg = self.apply_action(SlidesAction::StartFromBeginning, ctx),
                        _ => {}
                    }
                }
            }
            return msg;
        }

        let has_sel = !self.selected_els.is_empty();
        for ev in events {
            if let egui::Event::Key { key, pressed: true, modifiers, .. } = ev {
                let ctrl = modifiers.ctrl || modifiers.command;
                let shift = modifiers.shift;
                let alt = modifiers.alt;
                match key {
                    // Help & ribbon
                    Key::F1 if ctrl => self.ribbon_collapsed = !self.ribbon_collapsed,
                    Key::F1 => self.shortcuts_open = true,
                    Key::Slash if ctrl => self.shortcuts_open = true,
                    // Slide Show (`F5`, `Shift+F5`, DeckCraft `Ctrl+Shift+Enter` / `Ctrl+Enter`)
                    Key::F5 if shift => msg = self.apply_action(SlidesAction::StartFromCurrent, ctx),
                    Key::F5 => msg = self.apply_action(SlidesAction::StartFromBeginning, ctx),
                    Key::Enter if ctrl && shift => msg = self.apply_action(SlidesAction::StartFromBeginning, ctx),
                    Key::Enter if ctrl => msg = self.apply_action(SlidesAction::StartFromCurrent, ctx),
                    // Review / Animation
                    Key::F7 => msg = self.apply_action(SlidesAction::SpellCheck, ctx),
                    Key::P if alt && !ctrl => msg = self.apply_action(SlidesAction::PreviewAnimation, ctx),
                    Key::V if alt && shift && !ctrl => msg = self.apply_action(SlidesAction::ApplyAnimPainter, ctx),
                    // File & Slides
                    Key::N if ctrl => msg = self.apply_action(SlidesAction::NewDeck, ctx),
                    Key::O if ctrl => msg = self.apply_action(SlidesAction::OpenDeck, ctx),
                    Key::S if ctrl && shift => msg = self.save_dialog("pptx", true),
                    Key::S if ctrl => msg = self.save_dialog("pptx", false),
                    Key::M if ctrl && alt => msg = self.apply_action(SlidesAction::AddComment, ctx),
                    Key::M if ctrl => msg = self.apply_action(SlidesAction::NewSlide(SlideLayout::TitleAndContent), ctx),
                    // Undo / Redo / Clipboard / Edit (DeckCraft exact bindings)
                    Key::Z if ctrl && shift => msg = self.apply_action(SlidesAction::Redo, ctx),
                    Key::Z if ctrl => msg = self.apply_action(SlidesAction::Undo, ctx),
                    Key::Y if ctrl => msg = self.apply_action(SlidesAction::Redo, ctx),
                    Key::X if ctrl => msg = self.apply_action(SlidesAction::Cut, ctx),
                    Key::C if ctrl && shift => msg = self.apply_action(SlidesAction::FormatPainter, ctx),
                    Key::C if ctrl => msg = self.apply_action(SlidesAction::Copy, ctx),
                    Key::V if ctrl => msg = self.apply_action(SlidesAction::Paste, ctx),
                    Key::D if ctrl => msg = self.apply_action(SlidesAction::Duplicate, ctx),
                    Key::A if ctrl => {
                        let si = self.active_idx();
                        self.selected_els = self.deck.slides[si].elements.iter().map(|e| e.id).collect();
                        msg = Some(format!("Selected {} shape(s)", self.selected_els.len()));
                    }
                    // Text Formatting (DeckCraft exact bindings)
                    Key::B if ctrl => msg = self.apply_action(SlidesAction::ToggleBold, ctx),
                    Key::I if ctrl => msg = self.apply_action(SlidesAction::ToggleItalic, ctx),
                    Key::U if ctrl => msg = self.apply_action(SlidesAction::ToggleUnderline, ctx),
                    Key::Equals if ctrl && shift => msg = self.apply_action(SlidesAction::ToggleSuperscript, ctx),
                    Key::Equals if ctrl => msg = self.apply_action(SlidesAction::ToggleSubscript, ctx),
                    Key::Period if ctrl && shift => msg = self.apply_action(SlidesAction::GrowFont, ctx),
                    Key::Comma if ctrl && shift => msg = self.apply_action(SlidesAction::ShrinkFont, ctx),
                    Key::Space if ctrl => msg = self.apply_action(SlidesAction::ClearFormatting, ctx),
                    Key::L if ctrl => msg = self.apply_action(SlidesAction::SetAlign(TextAlign::Left), ctx),
                    Key::E if ctrl => msg = self.apply_action(SlidesAction::SetAlign(TextAlign::Center), ctx),
                    Key::R if ctrl => msg = self.apply_action(SlidesAction::SetAlign(TextAlign::Right), ctx),
                    Key::J if ctrl && alt => msg = self.apply_action(SlidesAction::Regroup, ctx),
                    Key::J if ctrl => msg = self.apply_action(SlidesAction::SetAlign(TextAlign::Justify), ctx),
                    // Arrange & Grouping (DeckCraft exact bindings)
                    Key::CloseBracket if ctrl && shift => msg = self.apply_action(SlidesAction::BringToFront, ctx),
                    Key::CloseBracket if ctrl => msg = self.apply_action(SlidesAction::BringForward, ctx),
                    Key::OpenBracket if ctrl && shift => msg = self.apply_action(SlidesAction::SendToBack, ctx),
                    Key::OpenBracket if ctrl => msg = self.apply_action(SlidesAction::SendBackward, ctx),
                    Key::G if ctrl && alt && shift => msg = self.apply_action(SlidesAction::Ungroup, ctx),
                    Key::G if ctrl && alt => msg = self.apply_action(SlidesAction::Group, ctx),
                    // Shape nudge (`6px`, or `Alt+Arrow` fine `1px`) vs Slide navigation!
                    Key::ArrowLeft if !ctrl && has_sel => {
                        let dx = if alt { -0.002 } else { -0.01 };
                        self.modify_selected_els(|e| e.x = (e.x + dx).clamp(0.0, 0.96));
                    }
                    Key::ArrowRight if !ctrl && has_sel => {
                        let dx = if alt { 0.002 } else { 0.01 };
                        self.modify_selected_els(|e| e.x = (e.x + dx).clamp(0.0, 0.96));
                    }
                    Key::ArrowUp if !ctrl && has_sel => {
                        let dy = if alt { -0.002 } else { -0.012 };
                        self.modify_selected_els(|e| e.y = (e.y + dy).clamp(0.0, 0.96));
                    }
                    Key::ArrowDown if !ctrl && has_sel => {
                        let dy = if alt { 0.002 } else { 0.012 };
                        self.modify_selected_els(|e| e.y = (e.y + dy).clamp(0.0, 0.96));
                    }
                    Key::Delete if !ctrl => msg = self.apply_action(SlidesAction::Delete, ctx),
                    Key::Backspace if !ctrl && has_sel => msg = self.apply_action(SlidesAction::Delete, ctx),
                    Key::Escape => {
                        self.selected_els.clear();
                        self.editing_el = None;
                    }
                    Key::F2 | Key::Enter if has_sel && !ctrl => {
                        self.editing_el = self.primary_el();
                        self.focus_edit_el = true;
                    }
                    Key::Tab => {
                        let si = self.active_idx();
                        let els = &self.deck.slides[si].elements;
                        if !els.is_empty() {
                            let cur_pos = self.primary_el().and_then(|id| els.iter().position(|e| e.id == id));
                            let next = match (cur_pos, shift) {
                                (Some(p), false) => (p + 1) % els.len(),
                                (Some(p), true) => (p + els.len() - 1) % els.len(),
                                (None, false) => 0,
                                (None, true) => els.len() - 1,
                            };
                            self.selected_els = vec![els[next].id];
                        }
                    }
                    // Slide Navigation (no shape selected)
                    Key::PageDown | Key::ArrowDown | Key::ArrowRight if !ctrl && !has_sel => self.move_slide_rel(1),
                    Key::PageUp | Key::ArrowUp | Key::ArrowLeft if !ctrl && !has_sel => self.move_slide_rel(-1),
                    Key::Home if !ctrl => { self.deck.active_slide = 0; self.selected_els.clear(); }
                    Key::End if !ctrl => { self.deck.active_slide = self.deck.slides.len().saturating_sub(1); self.selected_els.clear(); }
                    _ => {}
                }
            }
        }
        msg
    }
}

pub fn show_slides_app(ui: &mut Ui, ctx: &egui::Context, pal: &Palette, state: &mut SlidesState) -> Option<String> {
    let mut status = state.poll_io(ctx);

    // 1. KeyTips (`Alt` / `F10`) processed BEFORE ribbon/canvas.
    let any_text_edit = state.editing_el.is_some() || ctx.egui_wants_keyboard_input();
    let kt_acts = state.keytips.process(ctx, !state.show_active && !state.shortcuts_open && !any_text_edit);
    for kt in kt_acts {
        if let Some(m) = state.dispatch_keytip(kt, ctx) {
            status = Some(m);
        }
    }

    // Full-screen Presenter Mode overlay (`F5` / `Shift+F5`).
    if state.show_active {
        show_presenter_overlay(ui, ctx, state);
        let _ = state.handle_shortcuts(ui, ctx, false);
        return status;
    }

    let si = state.active_idx();
    let cur_el = state.primary_el().and_then(|id| state.deck.slides[si].elements.iter().find(|e| e.id == id));
    let lo_label = if state.impress_status.available {
        format!("{} • {}", state.impress_status.platform, state.impress_status.version)
    } else {
        format!("{} • Native PPTX", state.impress_status.platform)
    };
    let mut rv = SlidesRibbonView {
        active_tab: state.active_tab,
        lo_available: state.impress_status.available,
        lo_label,
        ribbon_collapsed: state.ribbon_collapsed,
        keytip_prefix: state.keytips.prefix().map(str::to_string),
        cur_theme: state.deck.theme_name.clone(),
        cur_font_size: cur_el.map(|e| e.font_size).unwrap_or(18.0),
        cur_bold: cur_el.is_some_and(|e| e.bold),
        cur_italic: cur_el.is_some_and(|e| e.italic),
        cur_underline: cur_el.is_some_and(|e| e.underline),
        cur_strike: cur_el.is_some_and(|e| e.strike),
        cur_superscript: cur_el.is_some_and(|e| e.superscript),
        cur_subscript: cur_el.is_some_and(|e| e.subscript),
        cur_align: cur_el.map(|e| e.align).unwrap_or(TextAlign::Left),
        cur_bullets: cur_el.is_some_and(|e| e.list_level > 0),
        cur_transition: state.deck.slides[si].transition,
        cur_animation: cur_el.map(|e| e.animation).unwrap_or(AnimationKind::None),
        cur_layout: state.deck.slides[si].layout,
        cur_size: state.deck.slide_size,
        cur_hidden: state.deck.slides[si].hidden,
        show_gridlines: state.show_gridlines,
        show_ruler: state.show_ruler,
        show_notes: state.show_notes,
        sorter_view: state.sorter_view,
        show_comments_pane: state.show_comments_pane,
        format_painter_active: state.format_painter.is_some(),
        rehearse_active: state.rehearse_mode,
        total_rehearse_ms: state.deck.total_rehearse_ms(),
        zoom_pct: state.zoom_pct,
    };
    let actions = show_slides_ribbon(ui, pal, &mut rv);
    state.active_tab = rv.active_tab;
    for act in actions {
        if let Some(m) = state.apply_action(act, ctx) {
            status = Some(m);
        }
    }

    // 2. Bottom PowerPoint Status Bar (vector play icon + zoom slider + Notes/Sorter/Shortcuts).
    let slide_count = state.deck.slides.len();
    let si = state.active_idx();
    egui::Panel::bottom("bo-slides-statusbar")
        .exact_size(26.0)
        .frame(egui::Frame::NONE.fill(if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF3, 0xF2, 0xF1) }).stroke(Stroke::new(0.8, pal.border)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.add_space(10.0);
                ui.label(egui::RichText::new(format!("Slide {} of {}", si + 1, slide_count)).size(10.8).color(pal.ink));
                ui.separator();
                ui.label(egui::RichText::new(&state.deck.theme_name).size(10.5).color(pal.ink_muted));
                if let Some(ref busy) = state.io_busy {
                    ui.separator();
                    ui.label(egui::RichText::new(busy).size(10.2).color(PPT_CORAL));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(format!("{}%", state.zoom_pct)).size(10.2).color(pal.ink_muted));
                    let (zp_r, zp_resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                    ui.painter().line_segment([zp_r.center() - Vec2::new(3.5, 0.0), zp_r.center() + Vec2::new(3.5, 0.0)], Stroke::new(1.2, pal.ink_muted));
                    ui.painter().line_segment([zp_r.center() - Vec2::new(0.0, 3.5), zp_r.center() + Vec2::new(0.0, 3.5)], Stroke::new(1.2, pal.ink_muted));
                    if zp_resp.clicked() { state.zoom_pct = (state.zoom_pct + 10).min(200); }

                    // Sleek PowerPoint coral zoom slider (`− ──●── +`).
                    let (track_r, track_resp) = ui.allocate_exact_size(Vec2::new(84.0, 14.0), Sense::click_and_drag());
                    if (track_resp.clicked() || track_resp.dragged()) && let Some(px) = track_resp.interact_pointer_pos() {
                        let t = ((px.x - track_r.min.x) / track_r.width()).clamp(0.0, 1.0);
                        state.zoom_pct = (50.0 + t * 150.0).round() as u32;
                    }
                    let mid_y = track_r.center().y;
                    ui.painter().line_segment([Pos2::new(track_r.min.x, mid_y), Pos2::new(track_r.max.x, mid_y)], Stroke::new(1.6, pal.divider));
                    let frac = (state.zoom_pct.saturating_sub(50) as f32 / 150.0).clamp(0.0, 1.0);
                    let knob_x = track_r.min.x + frac * track_r.width();
                    ui.painter().line_segment([Pos2::new(track_r.min.x, mid_y), Pos2::new(knob_x, mid_y)], Stroke::new(1.6, PPT_CORAL));
                    ui.painter().circle_filled(Pos2::new(knob_x, mid_y), 4.2, PPT_CORAL);
                    ui.painter().circle_stroke(Pos2::new(knob_x, mid_y), 4.2, Stroke::new(1.0, Color32::WHITE));

                    let (zm_r, zm_resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                    ui.painter().line_segment([zm_r.center() - Vec2::new(3.5, 0.0), zm_r.center() + Vec2::new(3.5, 0.0)], Stroke::new(1.2, pal.ink_muted));
                    if zm_resp.clicked() { state.zoom_pct = state.zoom_pct.saturating_sub(10).max(50); }

                    ui.add_space(6.0);
                    // Crisp vector Play triangle (`Show (F5)`) — zero tofu box!
                    let (sh_r, sh_resp) = ui.allocate_exact_size(Vec2::new(78.0, 19.0), Sense::click());
                    if sh_resp.hovered() {
                        ui.painter().rect_filled(sh_r, CornerRadius::same(3), Color32::from_rgba_unmultiplied(0xC4, 0x3E, 0x1C, 28));
                    }
                    let tc = Pos2::new(sh_r.min.x + 10.0, sh_r.center().y);
                    let play_pts = vec![tc + Vec2::new(-3.5, -4.5), tc + Vec2::new(4.5, 0.0), tc + Vec2::new(-3.5, 4.5)];
                    ui.painter().add(egui::Shape::convex_polygon(play_pts, PPT_CORAL, Stroke::NONE));
                    ui.painter().text(Pos2::new(sh_r.min.x + 20.0, sh_r.center().y), Align2::LEFT_CENTER, "Show (F5)", FontId::proportional(10.3), PPT_CORAL);
                    if sh_resp.on_hover_text("Start Slide Show from Beginning (F5)").clicked() {
                        status = state.apply_action(SlidesAction::StartFromBeginning, ctx);
                    }

                    if ui.small_button("Sorter").clicked() { state.sorter_view = !state.sorter_view; }
                    if ui.small_button("Notes").clicked() { state.show_notes = !state.show_notes; }
                    if ui.small_button(egui::RichText::new("Shortcuts (F1)").size(10.2).color(pal.ink_muted)).clicked() {
                        state.shortcuts_open = true;
                    }
                });
            });
        });

    // 3. Optional right Format Shape / Comments pane.
    if state.show_format_pane || state.show_comments_pane || state.show_anim_pane {
        egui::Panel::right("bo-slides-side")
            .exact_size(252.0)
            .frame(egui::Frame::NONE.fill(pal.card).stroke(Stroke::new(0.8, pal.border)).inner_margin(egui::Margin::same(10)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.selectable_label(state.show_format_pane, "Format").clicked() {
                        state.show_format_pane = true;
                        state.show_comments_pane = false;
                        state.show_anim_pane = false;
                    }
                    if ui.selectable_label(state.show_anim_pane, "Anim").clicked() {
                        state.show_anim_pane = true;
                        state.show_format_pane = false;
                        state.show_comments_pane = false;
                    }
                    if ui.selectable_label(state.show_comments_pane, "Comments").clicked() {
                        state.show_comments_pane = true;
                        state.show_format_pane = false;
                        state.show_anim_pane = false;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").clicked() {
                            state.show_format_pane = false;
                            state.show_comments_pane = false;
                            state.show_anim_pane = false;
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical().id_salt("bo-slides-side-scroll").show(ui, |ui| {
                if state.show_anim_pane {
                    let si = state.active_idx();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Animation Pane").strong().size(12.0).color(PPT_CORAL));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("▶ Play").clicked() {
                                state.preview_t0 = Some(ctx.input(|i| i.time));
                            }
                        });
                    });
                    ui.add_space(6.0);
                    let mut remove_id = None;
                    let mut move_pair: Option<(usize, usize)> = None;
                    let mut sel_id = None;
                    let mut dur_changed = false;
                    let mut anim_indices: Vec<usize> = state.deck.slides[si]
                        .elements
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| e.animation != AnimationKind::None)
                        .map(|(idx, _)| idx)
                        .collect();
                    anim_indices.sort_by_key(|&idx| (state.deck.slides[si].elements[idx].anim_delay_ms, idx));
                    if anim_indices.is_empty() {
                        ui.label(egui::RichText::new("No animations on this slide.\nSelect an element and pick an effect in the Animations tab.").size(11.0).color(pal.ink_muted));
                    } else {
                        for (order, &ei) in anim_indices.iter().enumerate() {
                            let el = &mut state.deck.slides[si].elements[ei];
                            let el_id = el.id;
                            let is_sel = state.selected_els.contains(&el_id);
                            let card_fill = if is_sel { Color32::from_rgba_unmultiplied(0xC4, 0x3E, 0x1C, 24) } else { pal.card_alt };
                            let badge_col = match el.animation {
                                AnimationKind::FadeOut => Color32::from_rgb(0xDC, 0x26, 0x26),
                                AnimationKind::Pulse | AnimationKind::Spin | AnimationKind::Bounce => Color32::from_rgb(0xD9, 0x77, 0x06),
                                _ => Color32::from_rgb(0x16, 0xA3, 0x4A),
                            };
                            egui::Frame::NONE
                                .fill(card_fill)
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(egui::Margin::symmetric(6, 5))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(format!("{}", order + 1)).strong().size(11.0).color(badge_col));
                                        let name = format!("★ {:?} — {}", el.animation, el.kind.label());
                                        if ui.selectable_label(is_sel, egui::RichText::new(name).size(11.0)).clicked() {
                                            sel_id = Some(el_id);
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        if ui.add(egui::DragValue::new(&mut el.anim_duration_ms).range(150..=3000).speed(25.0).suffix(" ms")).changed() {
                                            dur_changed = true;
                                        }
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui.small_button("×").on_hover_text("Remove animation").clicked() {
                                                remove_id = Some(el_id);
                                            }
                                            if order + 1 < anim_indices.len() && ui.small_button("↓").on_hover_text("Move later").clicked() {
                                                move_pair = Some((ei, anim_indices[order + 1]));
                                            }
                                            if order > 0 && ui.small_button("↑").on_hover_text("Move earlier").clicked() {
                                                move_pair = Some((ei, anim_indices[order - 1]));
                                            }
                                        });
                                    });
                                });
                            ui.add_space(3.0);
                        }
                    }
                    if dur_changed {
                        state.mark_dirty();
                    }
                    if let Some(id) = sel_id { state.selected_els = vec![id]; }
                    if let Some(id) = remove_id {
                        state.push_undo();
                        if let Some(e) = state.deck.slides[si].elements.iter_mut().find(|e| e.id == id) {
                            e.animation = AnimationKind::None;
                        }
                    }
                    if let Some((a, b)) = move_pair {
                        // Reorder animation playback by adjusting `anim_delay_ms` without scrambling canvas z-order!
                        state.push_undo();
                        let da = state.deck.slides[si].elements[a].anim_delay_ms;
                        let db = state.deck.slides[si].elements[b].anim_delay_ms;
                        if da == db {
                            if a < b {
                                state.deck.slides[si].elements[a].anim_delay_ms = db.saturating_add(250);
                            } else {
                                state.deck.slides[si].elements[b].anim_delay_ms = da.saturating_add(250);
                            }
                        } else {
                            state.deck.slides[si].elements[a].anim_delay_ms = db;
                            state.deck.slides[si].elements[b].anim_delay_ms = da;
                        }
                    }
                } else if state.show_comments_pane {
                    let si = state.active_idx();
                    let mut remove_cid = None;
                    let mut comment_changed = false;
                    let mut edited_cid = None;
                    let mut edited_comment_prev: Option<(u32, String, String)> = None;
                    for c in &mut state.deck.slides[si].comments {
                        egui::Frame::NONE.fill(pal.card_alt).corner_radius(CornerRadius::same(4)).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&c.author).strong().size(11.0));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("×").on_hover_text("Delete comment").clicked() { remove_cid = Some(c.id); }
                                });
                            });
                            let prev_txt = (state.undo_pushed_comment != Some(c.id)).then(|| c.text.clone());
                            let c_edit = ui.add(egui::TextEdit::multiline(&mut c.text).desired_rows(2).desired_width(f32::INFINITY));
                            if c_edit.changed() {
                                edited_cid = Some(c.id);
                                if let Some(pt) = prev_txt {
                                    edited_comment_prev = Some((c.id, pt, c.text.clone()));
                                }
                                comment_changed = true;
                            }
                            if c_edit.lost_focus() && state.undo_pushed_comment == Some(c.id) {
                                state.undo_pushed_comment = None;
                            }
                        });
                        ui.add_space(4.0);
                    }
                    if let Some((cid, prev_txt, new_txt)) = edited_comment_prev {
                        if let Some(c) = state.deck.slides[si].comments.iter_mut().find(|c| c.id == cid) {
                            c.text = prev_txt;
                        }
                        state.push_undo();
                        if let Some(c) = state.deck.slides[si].comments.iter_mut().find(|c| c.id == cid) {
                            c.text = new_txt;
                        }
                        state.undo_pushed_comment = Some(cid);
                    } else if let Some(cid) = edited_cid && state.undo_pushed_comment != Some(cid) {
                        state.undo_pushed_comment = Some(cid);
                    }
                    if let Some(id) = remove_cid {
                        state.push_undo();
                        state.deck.slides[si].comments.retain(|c| c.id != id);
                        state.undo_pushed_comment = None;
                        comment_changed = true;
                    }
                    let mut post_comment = false;
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 48.0).max(80.0);
                        let new_c = ui.add(egui::TextEdit::singleline(&mut state.new_comment).hint_text("Add comment…").desired_width(w));
                        if new_c.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            post_comment = true;
                        }
                        if ui.small_button("Post").clicked() {
                            post_comment = true;
                        }
                    });
                    if post_comment && !state.new_comment.trim().is_empty() {
                        state.push_undo();
                        let txt = std::mem::take(&mut state.new_comment);
                        state.deck.add_comment(si, "You", txt);
                        comment_changed = true;
                    }
                    if comment_changed {
                        state.mark_dirty();
                    }
                } else {
                    let primary_id = state.primary_el();
                    if state.undo_pushed_fmt != primary_id {
                        state.undo_pushed_fmt = None;
                    }
                    let mut fmt_changed = false;
                    let mut fmt_snapshot_needed = false;
                    let mut discrete_undo = false;
                    let mut prev_el_snap: Option<SlideElement> = None;
                    let need_fmt_snap = primary_id.is_some() && state.undo_pushed_fmt != primary_id;
                    if let Some(el) = state.first_selected_mut() {
                        if need_fmt_snap || matches!(el.kind, ShapeKind::Table | ShapeKind::Chart) {
                            prev_el_snap = Some(el.clone());
                        }
                        ui.label(egui::RichText::new(format!("{} (#{})", el.kind.label(), el.id)).strong().size(12.0).color(PPT_CORAL));
                        ui.add_space(6.0);
                        match el.kind {
                            ShapeKind::Table => {
                                ui.label(egui::RichText::new("Table Data:").strong().size(11.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if ui.small_button("+ Row").clicked() {
                                        let cols = el.table_cells.first().map(|r| r.len()).unwrap_or(2).max(1);
                                        el.table_cells.push(vec![String::new(); cols]);
                                        fmt_changed = true;
                                        discrete_undo = true;
                                    }
                                    if ui.add_enabled(el.table_cells.len() > 1, egui::Button::new("- Row").small()).clicked() {
                                        el.table_cells.pop();
                                        fmt_changed = true;
                                        discrete_undo = true;
                                    }
                                    if ui.small_button("+ Col").clicked() {
                                        if el.table_cells.is_empty() {
                                            el.table_cells.push(vec!["Col 1".into()]);
                                        } else {
                                            for (ri, row) in el.table_cells.iter_mut().enumerate() {
                                                row.push(if ri == 0 { format!("Col {}", row.len() + 1) } else { String::new() });
                                            }
                                        }
                                        fmt_changed = true;
                                        discrete_undo = true;
                                    }
                                    let can_rm_col = el.table_cells.first().is_some_and(|r| r.len() > 1);
                                    if ui.add_enabled(can_rm_col, egui::Button::new("- Col").small()).clicked() {
                                        for row in &mut el.table_cells {
                                            if row.len() > 1 {
                                                row.pop();
                                            }
                                        }
                                        fmt_changed = true;
                                        discrete_undo = true;
                                    }
                                });
                                ui.add_space(3.0);
                                let cols = el.table_cells.first().map(|r| r.len()).unwrap_or(1).max(1);
                                let cell_w = ((220.0 / cols as f32) - 4.0).clamp(48.0, 108.0);
                                egui::ScrollArea::horizontal()
                                    .id_salt(("bo-tbl-edit", el.id))
                                    .show(ui, |ui| {
                                        for (ri, row) in el.table_cells.iter_mut().enumerate() {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 3.0;
                                                for (ci, cell) in row.iter_mut().enumerate() {
                                                    ui.push_id((el.id, "tbl", ri, ci), |ui| {
                                                        let hint = if ri == 0 { format!("H{}", ci + 1) } else { format!("R{ri}C{}", ci + 1) };
                                                        if ui.add(egui::TextEdit::singleline(cell).hint_text(hint).desired_width(cell_w)).changed() {
                                                            fmt_changed = true;
                                                            fmt_snapshot_needed = true;
                                                        }
                                                    });
                                                }
                                            });
                                        }
                                    });
                            }
                            ShapeKind::Chart => {
                                ui.label(egui::RichText::new("Chart Data:").strong().size(11.0));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if ui.small_button("+ Point").clicked() {
                                        let idx = el.chart_data.len() + 1;
                                        el.chart_data.push((format!("P{idx}"), 10.0));
                                        fmt_changed = true;
                                        discrete_undo = true;
                                    }
                                    if ui.add_enabled(el.chart_data.len() > 1, egui::Button::new("- Point").small()).clicked() {
                                        el.chart_data.pop();
                                        fmt_changed = true;
                                        discrete_undo = true;
                                    }
                                });
                                ui.add_space(3.0);
                                let can_del_pt = el.chart_data.len() > 1;
                                let mut remove_pt: Option<usize> = None;
                                for (pi, (lbl, val)) in el.chart_data.iter_mut().enumerate() {
                                    ui.push_id((el.id, "cht", pi), |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            if ui.add(egui::TextEdit::singleline(lbl).hint_text("Label").desired_width(102.0)).changed() {
                                                fmt_changed = true;
                                                fmt_snapshot_needed = true;
                                            }
                                            if ui.add(egui::DragValue::new(val).range(0.0..=1_000_000.0).speed(1.0)).changed() {
                                                fmt_changed = true;
                                                fmt_snapshot_needed = true;
                                            }
                                            if can_del_pt && ui.small_button("×").on_hover_text("Remove point").clicked() {
                                                remove_pt = Some(pi);
                                            }
                                        });
                                    });
                                }
                                if let Some(pi) = remove_pt {
                                    el.chart_data.remove(pi);
                                    fmt_changed = true;
                                    discrete_undo = true;
                                }
                            }
                            _ => {
                                ui.label("Text:");
                                if ui.add(egui::TextEdit::multiline(&mut el.text).desired_rows(2).desired_width(f32::INFINITY)).changed() {
                                    fmt_changed = true;
                                    fmt_snapshot_needed = true;
                                }
                            }
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Size:");
                            if ui.add(egui::DragValue::new(&mut el.font_size).range(8.0..=72.0).speed(0.5)).changed() {
                                fmt_changed = true;
                                fmt_snapshot_needed = true;
                            }
                            ui.label("Opacity:");
                            if ui.add(egui::DragValue::new(&mut el.opacity).range(0.1..=1.0).speed(0.05)).changed() {
                                fmt_changed = true;
                                fmt_snapshot_needed = true;
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Rotate:");
                            if ui.add(egui::DragValue::new(&mut el.rotation_deg).range(-360.0..=360.0).speed(1.0).suffix("°")).changed() {
                                fmt_changed = true;
                                fmt_snapshot_needed = true;
                            }
                        });
                        ui.add_space(4.0);
                        ui.label("Text Color:");
                        ui.horizontal_wrapped(|ui| {
                            for hex in ["#0F172A", "#475569", "#FFFFFF", "#C43E1C", "#2563EB", "#059669", "#D97706", "#7C3AED"] {
                                let c = parse_hex_color(hex, Color32::BLACK);
                                let (sr, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                                ui.painter().rect_filled(sr, CornerRadius::same(3), c);
                                ui.painter().rect_stroke(sr, CornerRadius::same(3), Stroke::new(0.8, pal.border), StrokeKind::Inside);
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { el.text_color_hex = Some(hex.into()); fmt_changed = true; fmt_snapshot_needed = true; }
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Align:");
                            for (al, lbl) in [(TextAlign::Left, "L"), (TextAlign::Center, "C"), (TextAlign::Right, "R"), (TextAlign::Justify, "J")] {
                                if ui.selectable_label(el.align == al, lbl).clicked() { el.align = al; fmt_changed = true; fmt_snapshot_needed = true; }
                            }
                        });
                        ui.add_space(4.0);
                        ui.label("Fill Color:");
                        ui.horizontal_wrapped(|ui| {
                            for hex in ["#C43E1C", "#2563EB", "#059669", "#D97706", "#7C3AED", "#0F172A", "#FFFFFF", "#FFF7ED"] {
                                let c = parse_hex_color(hex, PPT_CORAL);
                                let (sr, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                                ui.painter().rect_filled(sr, CornerRadius::same(3), c);
                                ui.painter().rect_stroke(sr, CornerRadius::same(3), Stroke::new(0.8, pal.border), StrokeKind::Inside);
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { el.fill_hex = Some(hex.into()); fmt_changed = true; fmt_snapshot_needed = true; }
                            }
                            if ui.small_button("None").clicked() { el.fill_hex = None; fmt_changed = true; fmt_snapshot_needed = true; }
                        });
                        ui.add_space(4.0);
                        ui.label("Border Color:");
                        ui.horizontal_wrapped(|ui| {
                            for hex in ["#9A3412", "#1E3A8A", "#065F46", "#334155", "#000000"] {
                                let c = parse_hex_color(hex, Color32::BLACK);
                                let (sr, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                                ui.painter().rect_filled(sr, CornerRadius::same(3), c);
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { el.stroke_hex = Some(hex.into()); fmt_changed = true; fmt_snapshot_needed = true; }
                            }
                            if ui.small_button("None").clicked() { el.stroke_hex = None; fmt_changed = true; fmt_snapshot_needed = true; }
                        });
                    } else {
                        ui.label(egui::RichText::new("Select a shape, text box, table, or chart to format it.").size(11.0).color(pal.ink_muted));
                    }
                    if discrete_undo {
                        if let Some(prev) = prev_el_snap {
                            let new_el = state.first_selected_mut().cloned();
                            if let Some(el) = state.first_selected_mut() { *el = prev; }
                            state.push_undo();
                            if let (Some(el), Some(ne)) = (state.first_selected_mut(), new_el) { *el = ne; }
                        } else {
                            state.push_undo();
                        }
                        state.undo_pushed_fmt = None;
                    } else if fmt_snapshot_needed && let Some(pid) = primary_id && state.undo_pushed_fmt != Some(pid) {
                        if let Some(prev) = prev_el_snap {
                            let new_el = state.first_selected_mut().cloned();
                            if let Some(el) = state.first_selected_mut() { *el = prev; }
                            state.push_undo();
                            if let (Some(el), Some(ne)) = (state.first_selected_mut(), new_el) { *el = ne; }
                        } else {
                            state.push_undo();
                        }
                        state.undo_pushed_fmt = Some(pid);
                    } else if fmt_changed {
                        state.mark_dirty();
                    }
                }
                });
            });
    }

    // 4. Slide Sorter Grid View OR Normal Editing Workspace.
    if state.sorter_view {
        let text_focused = ctx.egui_wants_keyboard_input() || state.editing_el.is_some();
        if let Some(m) = state.handle_shortcuts(ui, ctx, text_focused) {
            status = Some(m);
        }
        let mut sorter_del = None;
        let slide_len = state.deck.slides.len();
        let si = state.active_idx();
        let sort_h = (210.0 / state.deck.slide_size.aspect()).clamp(118.0, 158.0);
        egui::ScrollArea::vertical().id_salt("bo-slides-sorter").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(14.0, 14.0);
                for (i, slide) in state.deck.slides.iter().enumerate() {
                    let active = i == si;
                    let (r, _) = ui.allocate_exact_size(Vec2::new(210.0, sort_h), Sense::hover());
                    draw_slide_thumb(ui.painter(), r, slide, i, active);
                    // Register card interaction FIRST so the `×` delete button registered AFTER it
                    // wins egui's last-registered-on-top hit-testing!
                    let resp = ui.interact(r, ui.scope_id().with(("sl-sort-card", i)), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    let xr = Rect::from_center_size(Pos2::new(r.max.x - 11.0, r.min.y + 11.0), Vec2::splat(18.0));
                    let pointer_in = ui.rect_contains_pointer(r);
                    let mut x_clicked = false;
                    if slide_len > 1 && (pointer_in || active) {
                        let xresp = ui.interact(xr, ui.scope_id().with(("sl-sort-del", i)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        ui.painter().circle_filled(xr.center(), 8.0, if xresp.hovered() { Color32::from_rgb(0xB9, 0x1C, 0x1C) } else { Color32::from_rgb(0xDC, 0x26, 0x26) });
                        let xc = xr.center();
                        let xst = Stroke::new(1.5, Color32::WHITE);
                        ui.painter().line_segment([xc + Vec2::new(-3.2, -3.2), xc + Vec2::new(3.2, 3.2)], xst);
                        ui.painter().line_segment([xc + Vec2::new(3.2, -3.2), xc + Vec2::new(-3.2, 3.2)], xst);
                        if xresp.on_hover_text("Delete slide").clicked() {
                            sorter_del = Some(i);
                            x_clicked = true;
                        }
                    }
                    if !x_clicked && resp.double_clicked() {
                        state.deck.active_slide = i;
                        state.sorter_view = false;
                    } else if !x_clicked && resp.clicked() {
                        state.deck.active_slide = i;
                    }
                }
            });
        });
        if let Some(di) = sorter_del {
            state.push_undo();
            state.deck.delete_slide(di);
            state.selected_els.clear();
            state.editing_el = None;
            status = Some(format!("Deleted Slide {}", di + 1));
        }
    } else {
        // Left Slide Thumbnails strip.
        egui::Panel::left("bo-slides-thumbs")
            .exact_size(192.0)
            .frame(egui::Frame::NONE.fill(if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF3, 0xF2, 0xF1) }).stroke(Stroke::new(0.8, pal.border)).inner_margin(egui::Margin::same(8)))
            .show(ui, |ui| {
                let mut delete_idx = None;
                let mut dup_idx = None;
                let mut new_after = false;
                let mut toggle_hide_idx = None;
                let mut move_pair: Option<(usize, usize)> = None;
                let slide_len = state.deck.slides.len();
                let thumb_h = (168.0 / state.deck.slide_size.aspect()).clamp(94.0, 126.0);
                egui::ScrollArea::vertical().id_salt("bo-slide-thumbs-v").show(ui, |ui| {
                    for (i, slide) in state.deck.slides.iter().enumerate() {
                        let active = i == state.active_idx();
                        let (r, _) = ui.allocate_exact_size(Vec2::new(168.0, thumb_h), Sense::hover());
                        draw_slide_thumb(ui.painter(), r, slide, i, active);

                        // Register the card interaction FIRST so the `×` delete button registered AFTER it
                        // wins egui's last-registered-on-top hit-testing!
                        let resp = ui.interact(r, ui.scope_id().with(("sl-card", i)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);

                        let xr = Rect::from_center_size(Pos2::new(r.max.x - 11.0, r.min.y + 11.0), Vec2::splat(18.0));
                        let pointer_in = ui.rect_contains_pointer(r);
                        let mut x_clicked = false;
                        if slide_len > 1 && (pointer_in || active) {
                            let xresp = ui.interact(xr, ui.scope_id().with(("sl-del", i)), Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            let xbg = if xresp.hovered() {
                                Color32::from_rgb(0xB9, 0x1C, 0x1C)
                            } else if pointer_in {
                                Color32::from_rgb(0xDC, 0x26, 0x26)
                            } else {
                                Color32::from_rgba_unmultiplied(0xDC, 0x26, 0x26, 175)
                            };
                            ui.painter().circle_filled(xr.center(), 7.8, xbg);
                            let xc = xr.center();
                            let xst = Stroke::new(1.5, Color32::WHITE);
                            ui.painter().line_segment([xc + Vec2::new(-3.0, -3.0), xc + Vec2::new(3.0, 3.0)], xst);
                            ui.painter().line_segment([xc + Vec2::new(3.0, -3.0), xc + Vec2::new(-3.0, 3.0)], xst);
                            if xresp.on_hover_text("Delete slide").clicked() {
                                delete_idx = Some(i);
                                x_clicked = true;
                            }
                        }

                        if !x_clicked && resp.clicked() {
                            state.deck.active_slide = i;
                            state.selected_els.clear();
                            state.editing_el = None;
                        }
                        let is_hidden = slide.hidden;
                        resp.context_menu(|ui| {
                            if ui.button("New Slide  (Ctrl+M)").clicked() {
                                new_after = true;
                                state.deck.active_slide = i;
                                ui.close();
                            }
                            if ui.button("Duplicate Slide").clicked() {
                                dup_idx = Some(i);
                                ui.close();
                            }
                            if ui.button(if is_hidden { "Unhide Slide" } else { "Hide Slide" }).clicked() {
                                toggle_hide_idx = Some(i);
                                ui.close();
                            }
                            if i > 0 && ui.button("Move Slide Up").clicked() {
                                move_pair = Some((i, i - 1));
                                ui.close();
                            }
                            if i + 1 < slide_len && ui.button("Move Slide Down").clicked() {
                                move_pair = Some((i, i + 1));
                                ui.close();
                            }
                            ui.separator();
                            if slide_len > 1 && ui.button(egui::RichText::new("Delete Slide").color(Color32::from_rgb(0xDC, 0x26, 0x26))).clicked() {
                                delete_idx = Some(i);
                                ui.close();
                            }
                        });
                        ui.add_space(6.0);
                    }
                    let (add_r, add_resp) = ui.allocate_exact_size(Vec2::new(168.0, 32.0), Sense::click());
                    let add_bg = if add_resp.hovered() {
                        Color32::from_rgba_unmultiplied(0xC4, 0x3E, 0x1C, 22)
                    } else if pal.is_dark {
                        pal.card
                    } else {
                        Color32::from_black_alpha(6)
                    };
                    ui.painter().rect_filled(add_r, CornerRadius::same(4), add_bg);
                    ui.painter().rect_stroke(add_r, CornerRadius::same(4), Stroke::new(1.0, if add_resp.hovered() { PPT_CORAL } else { pal.divider }), StrokeKind::Inside);
                    ui.painter().text(add_r.center(), Align2::CENTER_CENTER, "+  New Slide  (Ctrl+M)", FontId::proportional(10.5), if add_resp.hovered() { PPT_CORAL } else { pal.ink_muted });
                    if add_resp.clicked() {
                        status = state.apply_action(SlidesAction::NewSlide(SlideLayout::TitleAndContent), ctx);
                    }
                });
                if new_after {
                    status = state.apply_action(SlidesAction::NewSlide(SlideLayout::TitleAndContent), ctx);
                }
                if let Some(di) = dup_idx {
                    state.push_undo();
                    state.deck.duplicate_slide(di);
                    state.selected_els.clear();
                    status = Some(format!("Duplicated Slide {}", di + 1));
                }
                if let Some(hi) = toggle_hide_idx {
                    state.push_undo();
                    state.deck.slides[hi].hidden = !state.deck.slides[hi].hidden;
                }
                if let Some((a, b)) = move_pair {
                    state.push_undo();
                    state.deck.move_slide(a, b);
                }
                if let Some(di) = delete_idx {
                    state.push_undo();
                    state.deck.delete_slide(di);
                    state.selected_els.clear();
                    state.editing_el = None;
                    status = Some(format!("Deleted Slide {}", di + 1));
                }
            });

        // Bottom Speaker Notes pane (with crisp header strip).
        if state.show_notes {
            let si = state.active_idx();
            egui::Panel::bottom("bo-slides-notes")
                .exact_size(76.0)
                .frame(egui::Frame::NONE.fill(if pal.is_dark { pal.card } else { Color32::WHITE }).stroke(Stroke::new(0.8, pal.border)).inner_margin(egui::Margin::symmetric(12, 4)))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("NOTES").size(9.2).strong().color(pal.ink_muted));
                    let prev_notes = (state.undo_pushed_notes != Some(si)).then(|| state.deck.slides[si].notes.clone());
                    let notes_resp = ui.add(
                        egui::TextEdit::multiline(&mut state.deck.slides[si].notes)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .frame(egui::Frame::NONE)
                            .font(FontId::proportional(11.4))
                            .hint_text("Click to add speaker notes (exported to .pptx notesSlides)…"),
                    );
                    if notes_resp.changed() {
                        if state.undo_pushed_notes != Some(si) {
                            if let Some(pn) = prev_notes {
                                let nn = std::mem::replace(&mut state.deck.slides[si].notes, pn);
                                state.push_undo();
                                state.deck.slides[si].notes = nn;
                            } else {
                                state.push_undo();
                            }
                            state.undo_pushed_notes = Some(si);
                        } else {
                            state.mark_dirty();
                        }
                    }
                    if notes_resp.lost_focus() && state.undo_pushed_notes == Some(si) {
                        state.undo_pushed_notes = None;
                    }
                });
        }

        // Center Main Slide Canvas (`16:9` / `4:3` interactive stage).
        let text_focused = ctx.egui_wants_keyboard_input() || state.editing_el.is_some();
        if let Some(m) = state.handle_shortcuts(ui, ctx, text_focused) {
            status = Some(m);
        }

        let si = state.active_idx();
        let canvas_bg = if pal.is_dark { Color32::from_rgb(0x18, 0x1A, 0x1F) } else { Color32::from_rgb(0xDF, 0xDF, 0xDF) };
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(canvas_bg).inner_margin(egui::Margin::same(18)))
            .show(ui, |ui| {
            let avail = ui.available_size();
            let aspect = state.deck.slide_size.aspect();
            let scale = state.zoom_pct as f32 / 100.0;
            let max_w = (avail.x - 16.0).max(320.0);
            let max_h = (avail.y - 16.0).max(180.0);
            let base_w = max_w.min(max_h * aspect);
            let cw = base_w * scale;
            let ch = cw / aspect;

            let render_stage = |ui: &mut Ui, state: &mut SlidesState, status: &mut Option<String>| {
            let _ = status;
            let stage_rect = if state.zoom_pct > 100 {
                let target_size = Vec2::new((cw + 24.0).max(avail.x), (ch + 24.0).max(avail.y));
                let (sr, _) = ui.allocate_exact_size(target_size, Sense::hover());
                sr
            } else {
                ui.available_rect_before_wrap()
            };
            let slide_rect = Rect::from_center_size(stage_rect.center(), Vec2::new(cw, ch));
            let bg_resp = ui.interact(slide_rect, ui.scope_id().with("bo-slide-bg"), Sense::click());
            if bg_resp.clicked() {
                state.selected_els.clear();
                state.editing_el = None;
            }
            {
                let slide_bg = parse_hex_color(&state.deck.slides[si].bg_hex, Color32::WHITE);
                let accent = parse_hex_color(&state.deck.slides[si].accent_hex, PPT_CORAL);
                let is_dark_slide = slide_bg.r() < 40 && slide_bg.g() < 40;
                let _ = is_dark_slide;

                // Live transition/animation preview progress
                let preview_elapsed = state.preview_t0.map(|t0| (ctx.input(|i| i.time) - t0).max(0.0) as f32);
                let tr_secs = (state.deck.slides[si].transition_ms as f32 / 1000.0).clamp(0.25, 2.0);
                let anim_secs = 0.5f32;
                let preview_done_secs = tr_secs.max(anim_secs);
                if preview_elapsed.is_some_and(|e| e < preview_done_secs) {
                    ctx.request_repaint();
                } else if preview_elapsed.is_some() {
                    state.preview_t0 = None;
                }
                let anim_t = preview_elapsed.map(|e| (e / anim_secs).clamp(0.0, 1.0));
                let tr_t = preview_elapsed.map(|e| (e / tr_secs).clamp(0.0, 1.0));
                let tr_ease = tr_t.map(|t| 1.0 - (1.0 - t).powi(3)).unwrap_or(1.0);
                let tr_kind = state.deck.slides[si].transition;
                let tr_active = tr_t.is_some_and(|t| t < 0.999);
                let (tr_dx, tr_clip_rect) = if tr_active {
                    match tr_kind {
                        TransitionKind::Push => ((1.0 - tr_ease) * cw, slide_rect),
                        TransitionKind::Wipe | TransitionKind::Reveal => {
                            (0.0, Rect::from_min_size(slide_rect.min, Vec2::new((cw * tr_ease).max(1.0), ch)))
                        }
                        TransitionKind::Split => {
                            let hw = cw * 0.5 * tr_ease;
                            (0.0, Rect::from_center_size(slide_rect.center(), Vec2::new((hw * 2.0).max(1.0), ch)))
                        }
                        _ => (0.0, slide_rect),
                    }
                } else {
                    (0.0, slide_rect)
                };
                let draw_slide_rect = slide_rect.translate(Vec2::new(tr_dx, 0.0));
                let sp = if tr_active && matches!(tr_kind, TransitionKind::Push | TransitionKind::Wipe | TransitionKind::Reveal | TransitionKind::Split) {
                    ui.painter().with_clip_rect(tr_clip_rect)
                } else {
                    ui.painter().clone()
                };

                // Subtle PowerPoint desk drop shadow + crisp slide surface (solid or smooth vertical gradient)
                ui.painter().rect_filled(slide_rect.translate(Vec2::new(0.0, 4.0)), CornerRadius::same(2), Color32::from_black_alpha(30));
                ui.painter().rect_filled(slide_rect.translate(Vec2::new(0.0, 1.0)), CornerRadius::same(2), Color32::from_black_alpha(18));
                paint_slide_bg(&sp, draw_slide_rect, &state.deck.slides[si]);
                sp.rect_filled(Rect::from_min_size(draw_slide_rect.min, Vec2::new(cw, (ch * 0.018).max(4.0))), CornerRadius::ZERO, accent);

                // Subtle PowerPoint Title Slide accent bar below title box.
                if matches!(state.deck.slides[si].layout, SlideLayout::Title | SlideLayout::SectionHeader) {
                    sp.rect_filled(
                        Rect::from_min_size(Pos2::new(draw_slide_rect.min.x + cw * 0.065, draw_slide_rect.min.y + ch * 0.43), Vec2::new((cw * 0.11).max(48.0), 4.0)),
                        CornerRadius::same(2),
                        accent,
                    );
                }
                paint_master_footer(&sp, draw_slide_rect, &state.deck.slides[si], &state.deck.master_footer);

                if state.show_gridlines {
                    let step = (cw / 16.0).max(20.0);
                    let gs = Stroke::new(0.5, Color32::from_rgba_unmultiplied(120, 130, 145, 70));
                    let mut x = slide_rect.min.x + step;
                    while x < slide_rect.max.x {
                        ui.painter().line_segment([Pos2::new(x, slide_rect.min.y), Pos2::new(x, slide_rect.max.y)], gs);
                        x += step;
                    }
                    let mut y = slide_rect.min.y + step;
                    while y < slide_rect.max.y {
                        ui.painter().line_segment([Pos2::new(slide_rect.min.x, y), Pos2::new(slide_rect.max.x, y)], gs);
                        y += step;
                    }
                }
                if state.show_ruler {
                    let rr = Rect::from_min_size(Pos2::new(slide_rect.min.x, slide_rect.min.y - 14.0), Vec2::new(cw, 13.0));
                    let rr_bg = if pal.is_dark { pal.card_alt } else { Color32::from_rgb(0xF1, 0xF5, 0xF9) };
                    let tick_col = if pal.is_dark { pal.ink_muted } else { Color32::GRAY };
                    ui.painter().rect_filled(rr, CornerRadius::ZERO, rr_bg);
                    for i in 0..=10 {
                        let tx = rr.min.x + (i as f32 / 10.0) * cw;
                        ui.painter().line_segment([Pos2::new(tx, rr.max.y - 5.0), Pos2::new(tx, rr.max.y)], Stroke::new(0.8, tick_col));
                    }
                }

                // All slide content (Title, Subtitle, Bullets, Shapes, Tables, Charts) lives in real editable `elements`!
                // Draw & interact with floating shapes / textboxes / tables / charts!
                let el_count = state.deck.slides[si].elements.len();
                let mut pending_handles: Vec<(u32, Rect, f32, f32, f32, f32)> = Vec::new();
                for ei in 0..el_count {
                    let el = state.deck.slides[si].elements[ei].clone();
                    let er = Rect::from_min_size(
                        Pos2::new(slide_rect.min.x + el.x * cw, slide_rect.min.y + el.y * ch),
                        Vec2::new((el.w * cw).max(24.0), (el.h * ch).max(18.0)),
                    );
                    let mut ex = draw_slide_rect.min.x + el.x * cw;
                    let mut ey = draw_slide_rect.min.y + el.y * ch;
                    let mut ew = (el.w * cw).max(24.0);
                    let mut eh = (el.h * ch).max(18.0);
                    let mut alpha_mul = 1.0f32;
                    let mut extra_rot_deg = 0.0f32;
                    let mut anim_hidden = false;
                    let mut wipe_ee: Option<f32> = None;
                    if let Some(et) = anim_t {
                        let ee = 1.0 - (1.0 - et).powi(3);
                        match el.animation {
                            AnimationKind::FadeIn => { alpha_mul = ee; }
                            AnimationKind::FlyIn => { ex += (1.0 - ee) * -cw * 0.35; }
                            AnimationKind::ZoomIn => {
                                let s = 0.4 + 0.6 * ee;
                                let cx = ex + ew * 0.5;
                                let cy = ey + eh * 0.5;
                                ew *= s;
                                eh *= s;
                                ex = cx - ew * 0.5;
                                ey = cy - eh * 0.5;
                            }
                            AnimationKind::WipeIn if et < 0.99 => {
                                wipe_ee = Some(ee);
                            }
                            AnimationKind::Bounce => {
                                let bounce = (et * std::f32::consts::PI * 2.5).sin().abs() * (1.0 - et) * 28.0;
                                ey -= bounce;
                            }
                            AnimationKind::Pulse => {
                                let pulse = 1.0 + (et * std::f32::consts::PI * 2.0).sin() * 0.08 * (1.0 - et);
                                let cx = ex + ew * 0.5;
                                let cy = ey + eh * 0.5;
                                ew *= pulse;
                                eh *= pulse;
                                ex = cx - ew * 0.5;
                                ey = cy - eh * 0.5;
                            }
                            AnimationKind::Spin => { extra_rot_deg = (1.0 - ee) * -360.0; }
                            AnimationKind::FadeOut => {
                                alpha_mul = 1.0 - ee;
                                if alpha_mul <= 0.01 {
                                    anim_hidden = true;
                                }
                            }
                            _ => {}
                        }
                    }
                    if !anim_hidden {
                        let mut anim_el = el.clone();
                        anim_el.opacity = (anim_el.opacity * alpha_mul).clamp(0.0, 1.0);
                        anim_el.rotation_deg += extra_rot_deg;
                        let draw_er = Rect::from_min_size(Pos2::new(ex, ey), Vec2::new(ew.max(4.0), eh.max(4.0)));
                        let el_painter = wipe_ee.map(|ee| {
                            let wc = Rect::from_min_size(draw_er.min, Vec2::new((draw_er.width() * ee).max(1.0), draw_er.height()));
                            sp.with_clip_rect(wc)
                        });
                        let ep = el_painter.as_ref().unwrap_or(&sp);
                        draw_slide_element(ep, draw_er, &anim_el, accent, cw, false);
                        if el.kind == ShapeKind::Picture && let Some(ref ipath) = el.image_path {
                            let now = ctx.input(|i| i.time);
                            if let Some(tex) = load_picture_texture(ctx, &mut state.image_cache, &mut state.image_failed_at, ipath, now) {
                                let tint = Color32::from_white_alpha((anim_el.opacity.clamp(0.05, 1.0) * 255.0) as u8);
                                ep.image(
                                    tex.id(),
                                    draw_er,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    tint,
                                );
                            }
                        }
                    }

                    let selected = state.selected_els.contains(&el.id);
                    let is_editing = state.editing_el == Some(el.id);
                    if selected || (el.kind == ShapeKind::TextBox && el.text.trim().is_empty()) {
                        let bcol = if selected { PPT_CORAL } else { Color32::from_rgba_unmultiplied(100, 116, 139, 130) };
                        let bw = if is_editing { 1.4 } else if selected { 1.6 } else { 0.9 };
                        if selected && !is_editing {
                            ui.painter().rect_stroke(er.expand(1.5), CornerRadius::ZERO, Stroke::new(bw, bcol), StrokeKind::Outside);
                        } else {
                            draw_dashed_rect(ui.painter(), er.expand(1.5), Stroke::new(bw, bcol), 5.0);
                        }
                    }

                    let eresp = ui.interact(er, ui.scope_id().with(("el-box", el.id)), Sense::click_and_drag());
                    if selected {
                        pending_handles.push((el.id, er, el.x, el.y, el.w, el.h));
                    }
                    if eresp.double_clicked() {
                        state.selected_els = vec![el.id];
                        if el.kind == ShapeKind::SmartArt {
                            let spec: wordcraft_doc::smart_art::SmartArtSpec = el
                                .smart_art_json
                                .as_deref()
                                .and_then(|j| serde_json::from_str(j).ok())
                                .unwrap_or_else(|| crate::smartart_ui::default_spec(wordcraft_doc::smart_art::SmartArtLayout::Process));
                            state.smartart_studio = crate::smartart_ui::SmartArtStudioState {
                                open: true,
                                category: 0,
                                layout: spec.layout,
                                colors: spec.colors,
                                items: spec.items,
                                selected_item: 0,
                                editing_slide_el: Some(el.id),
                                for_writer: false,
                            };
                        } else if matches!(el.kind, ShapeKind::Table | ShapeKind::Chart) {
                            state.show_format_pane = true;
                            state.show_comments_pane = false;
                            state.show_anim_pane = false;
                            state.editing_el = None;
                        } else {
                            state.editing_el = Some(el.id);
                            state.focus_edit_el = true;
                        }
                    } else if eresp.clicked() {
                        let shift = ctx.input(|i| i.modifiers.shift);
                        let target_ids: Vec<u32> = if let Some(gid) = el.group_id {
                            state.deck.slides[si]
                                .elements
                                .iter()
                                .filter(|e| e.group_id == Some(gid))
                                .map(|e| e.id)
                                .collect()
                        } else {
                            vec![el.id]
                        };
                        if shift {
                            let all_selected = target_ids.iter().all(|id| state.selected_els.contains(id));
                            if all_selected {
                                state.selected_els.retain(|id| !target_ids.contains(id));
                            } else {
                                for id in target_ids {
                                    if !state.selected_els.contains(&id) {
                                        state.selected_els.push(id);
                                    }
                                }
                            }
                        } else {
                            state.selected_els = target_ids;
                        }
                        if state.editing_el != Some(el.id) {
                            state.editing_el = None;
                        }
                    } else if eresp.drag_started() && !is_editing && let Some(p) = eresp.interact_pointer_pos() {
                        if !state.selected_els.contains(&el.id) {
                            state.selected_els = if let Some(gid) = el.group_id {
                                state.deck.slides[si]
                                    .elements
                                    .iter()
                                    .filter(|e| e.group_id == Some(gid))
                                    .map(|e| e.id)
                                    .collect()
                            } else {
                                vec![el.id]
                            };
                        }
                        let starts: Vec<(u32, f32, f32)> = state.deck.slides[si]
                            .elements
                            .iter()
                            .filter(|e| state.selected_els.contains(&e.id))
                            .map(|e| (e.id, e.x, e.y))
                            .collect();
                        state.push_undo();
                        state.drag_el = Some((el.id, p, starts));
                    }

                    // Full MS Office inline multi-line Text Box / Shape text editor (`F2` / double-click / Insert TextBox).
                    if state.editing_el == Some(el.id) {
                        let ed_el = &mut state.deck.slides[si].elements[ei];
                        let ed_fsz = (ed_el.font_size * (cw / 760.0)).max(10.0);
                        let ed_tcol = ed_el
                            .text_color_hex
                            .as_deref()
                            .map(|h| parse_hex_color(h, Color32::from_rgb(0x0F, 0x17, 0x2A)))
                            .unwrap_or(Color32::from_rgb(0x0F, 0x17, 0x2A));
                        let ed_fam = element_font_family(ed_el.bold, ed_el.italic);
                        let ed_bg = ed_el
                            .fill_hex
                            .as_deref()
                            .map(|h| parse_hex_color(h, slide_bg))
                            .unwrap_or(Color32::from_rgba_unmultiplied(slide_bg.r(), slide_bg.g(), slide_bg.b(), 235));
                        let prev_ed_text = (state.undo_pushed_inline != Some(el.id)).then(|| ed_el.text.clone());
                        let mut ed_changed = false;
                        egui::Area::new(egui::Id::unique(("sl-inline-el", el.id)))
                            .fixed_pos(er.min)
                            .order(egui::Order::Foreground)
                            .show(ctx, |ui| {
                                egui::Frame::NONE
                                    .fill(ed_bg)
                                    .inner_margin(egui::Margin::symmetric(6, 4))
                                    .show(ui, |ui| {
                                        let te = egui::TextEdit::multiline(&mut ed_el.text)
                                            .frame(egui::Frame::NONE)
                                            .font(FontId::new(ed_fsz, ed_fam))
                                            .text_color(ed_tcol)
                                            .desired_width((er.width() - 12.0).max(90.0))
                                            .desired_rows(((er.height() / (ed_fsz * 1.4)).floor() as usize).max(2))
                                            .hint_text("Type your text here…");
                                        let resp = ui.add(te);
                                        if resp.changed() {
                                            ed_changed = true;
                                        }
                                        if state.focus_edit_el {
                                            resp.request_focus();
                                            state.focus_edit_el = false;
                                        }
                                        if ui.input(|i| i.key_pressed(Key::Escape)) {
                                            state.editing_el = None;
                                        } else if resp.lost_focus() && !ui.input(|i| i.key_pressed(Key::Enter)) {
                                            state.editing_el = None;
                                        }
                                    });
                            });
                        if ed_changed {
                            if state.undo_pushed_inline != Some(el.id) {
                                if let Some(pt) = prev_ed_text {
                                    let nt = std::mem::replace(&mut state.deck.slides[si].elements[ei].text, pt);
                                    state.push_undo();
                                    state.deck.slides[si].elements[ei].text = nt;
                                } else {
                                    state.push_undo();
                                }
                                state.undo_pushed_inline = Some(el.id);
                            } else {
                                state.mark_dirty();
                            }
                        }
                        if state.editing_el != Some(el.id) && state.undo_pushed_inline == Some(el.id) {
                            state.undo_pushed_inline = None;
                        }
                    }
                }

                // Subtle Fade/Morph veil while previewing slide transitions on the editing canvas.
                if tr_t.is_some_and(|t| t < 0.99) && matches!(tr_kind, TransitionKind::Fade | TransitionKind::Morph) {
                    let alpha = ((1.0 - tr_ease) * 180.0) as u8;
                    sp.rect_filled(draw_slide_rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, alpha));
                }

                // Second pass: register & paint 8-point resize handles AFTER all `el-box` widgets
                // so the entire handle hitbox (both inner and outer halves) wins egui hit-testing!
                for (el_id, er, ex, ey, ew, eh) in pending_handles {
                    let handles: [(u8, Pos2, egui::CursorIcon); 8] = [
                        (0, er.max, egui::CursorIcon::ResizeNwSe),
                        (1, Pos2::new(er.max.x, er.center().y), egui::CursorIcon::ResizeHorizontal),
                        (2, Pos2::new(er.center().x, er.max.y), egui::CursorIcon::ResizeVertical),
                        (3, er.min, egui::CursorIcon::ResizeNwSe),
                        (4, Pos2::new(er.center().x, er.min.y), egui::CursorIcon::ResizeVertical),
                        (5, Pos2::new(er.max.x, er.min.y), egui::CursorIcon::ResizeNeSw),
                        (6, Pos2::new(er.min.x, er.center().y), egui::CursorIcon::ResizeHorizontal),
                        (7, Pos2::new(er.min.x, er.max.y), egui::CursorIcon::ResizeNeSw),
                    ];
                    for (hid, hp, cur_ic) in handles {
                        let rh = Rect::from_center_size(hp, Vec2::splat(7.5));
                        ui.painter().rect_filled(rh, CornerRadius::same(1), Color32::WHITE);
                        ui.painter().rect_stroke(rh, CornerRadius::same(1), Stroke::new(1.2, PPT_CORAL), StrokeKind::Inside);
                        let rresp = ui.interact(rh.expand(4.0), ui.scope_id().with(("el-rsz", el_id, hid)), Sense::drag());
                        if rresp.hovered() || rresp.dragged() {
                            ctx.set_cursor_icon(cur_ic);
                        }
                        if rresp.drag_started() && let Some(p) = rresp.interact_pointer_pos() {
                            state.push_undo();
                            let norm = Rect::from_min_size(Pos2::new(ex, ey), Vec2::new(ew, eh));
                            state.resize_el = Some((el_id, hid, p, norm));
                        }
                    }
                }

                // Process active drag / resize with smart snap-to-center alignment guides!
                if let Some((anchor_id, sp, ref starts)) = state.drag_el {
                    if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                        let mut dx = (p.x - sp.x) / cw;
                        let mut dy = (p.y - sp.y) / ch;
                        let mut snap_x = false;
                        let mut snap_y = false;
                        if let Some((_, ax0, ay0)) = starts.iter().find(|(sid, _, _)| *sid == anchor_id)
                            && let Some(ae) = state.deck.slides[si].elements.iter().find(|e| e.id == anchor_id)
                        {
                            let raw_x = ax0 + dx;
                            let raw_y = ay0 + dy;
                            snap_x = ((raw_x + ae.w * 0.5) - 0.5).abs() < 0.018;
                            snap_y = ((raw_y + ae.h * 0.5) - 0.5).abs() < 0.018;
                            if snap_x {
                                dx = (0.5 - ae.w * 0.5) - ax0;
                            }
                            if snap_y {
                                dy = (0.5 - ae.h * 0.5) - ay0;
                            }
                        }
                        // Clamp collective delta so all dragged shapes stay within slide bounds.
                        for (sid, sx, sy) in starts {
                            if let Some(e) = state.deck.slides[si].elements.iter().find(|e| e.id == *sid) {
                                let max_x = (1.0 - e.w).max(0.0);
                                let max_y = (1.0 - e.h).max(0.0);
                                dx = dx.clamp(-sx, max_x - sx);
                                dy = dy.clamp(-sy, max_y - sy);
                            }
                        }
                        for (sid, sx, sy) in starts {
                            if let Some(e) = state.deck.slides[si].elements.iter_mut().find(|e| e.id == *sid) {
                                e.x = (sx + dx).clamp(0.0, (1.0 - e.w).max(0.0));
                                e.y = (sy + dy).clamp(0.0, (1.0 - e.h).max(0.0));
                            }
                        }
                        let guide_st = Stroke::new(1.1, Color32::from_rgba_unmultiplied(0xC4, 0x3E, 0x1C, 210));
                        if snap_x {
                            let gx = slide_rect.center().x;
                            ui.painter().line_segment([Pos2::new(gx, slide_rect.min.y), Pos2::new(gx, slide_rect.max.y)], guide_st);
                        }
                        if snap_y {
                            let gy = slide_rect.center().y;
                            ui.painter().line_segment([Pos2::new(slide_rect.min.x, gy), Pos2::new(slide_rect.max.x, gy)], guide_st);
                        }
                    }
                    if ctx.input(|i| i.pointer.primary_released()) {
                        state.drag_el = None;
                    }
                }
                if let Some((id, hid, sp, sr0)) = state.resize_el {
                    if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                        let dx = (p.x - sp.x) / cw;
                        let dy = (p.y - sp.y) / ch;
                        let mut x0 = sr0.min.x;
                        let mut y0 = sr0.min.y;
                        let mut x1 = sr0.max.x;
                        let mut y1 = sr0.max.y;
                        if matches!(hid, 0 | 1 | 5) { x1 = (x1 + dx).clamp(x0 + 0.05, 0.99); }
                        if matches!(hid, 3 | 6 | 7) { x0 = (x0 + dx).clamp(0.0, x1 - 0.05); }
                        if matches!(hid, 0 | 2 | 7) { y1 = (y1 + dy).clamp(y0 + 0.04, 0.99); }
                        if matches!(hid, 3 | 4 | 5) { y0 = (y0 + dy).clamp(0.0, y1 - 0.04); }
                        if let Some(e) = state.deck.slides[si].elements.iter_mut().find(|e| e.id == id) {
                            e.x = x0;
                            e.y = y0;
                            e.w = x1 - x0;
                            e.h = y1 - y0;
                        }
                    }
                    if ctx.input(|i| i.pointer.primary_released()) {
                        state.resize_el = None;
                    }
                }
            }
            };
            if state.zoom_pct > 100 {
                egui::ScrollArea::both()
                    .id_salt("bo-slides-canvas-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        render_stage(ui, state, &mut status);
                    });
            } else {
                render_stage(ui, state, &mut status);
            }
        });
    }

    if state.shortcuts_open {
        show_slides_shortcuts_dialog(ctx, pal, &mut state.shortcuts_open);
    }

    if state.master_open {
        let mut open = state.master_open;
        let mut apply_master = false;
        egui::Window::new("Slide Master Editor")
            .id(egui::Id::unique("bo-slides-master-editor"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(390.0)
            .constrain(true)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::NONE
                    .fill(pal.card)
                    .stroke(Stroke::new(1.0, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(16))
                    .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: pal.shadow }),
            )
            .show(ctx, |ui| {
                bharat_design::section_header(ui, "Slide Master", "Applies background, accent & footer to all slides", pal);
                ui.separator();
                egui::Grid::new("bo-master-grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label("Background hex:");
                    ui.add(egui::TextEdit::singleline(&mut state.master_bg_draft).desired_width(140.0));
                    ui.end_row();
                    ui.label("Accent hex:");
                    ui.add(egui::TextEdit::singleline(&mut state.master_accent_draft).desired_width(140.0));
                    ui.end_row();
                    ui.label("Footer text:");
                    ui.add(egui::TextEdit::singleline(&mut state.master_footer_draft).desired_width(210.0).hint_text("e.g. Confidential — Q4 FY26"));
                    ui.end_row();
                });
                ui.add_space(8.0);
                if bharat_design::accent_button(ui, "Apply to All Slides", pal) {
                    apply_master = true;
                }
            });
        state.master_open = open;
        if apply_master {
            state.push_undo();
            let bg = state.master_bg_draft.trim().to_string();
            let ac = state.master_accent_draft.trim().to_string();
            let ft = state.master_footer_draft.trim().to_string();
            state.deck.apply_master(&bg, &ac, &ft);
            state.mark_dirty();
            state.master_open = false;
            status = Some("Applied Slide Master to all slides".into());
        }
    }

    if state.smartart_studio.open
        && !state.smartart_studio.for_writer
        && let Some(spec) = crate::smartart_ui::show_smartart_studio(ctx, pal, &mut state.smartart_studio)
    {
        let json_str = serde_json::to_string(&spec).unwrap_or_default();
        if let Some(edit_id) = state.smartart_studio.editing_slide_el.take() {
            state.push_undo();
            if let Some(el) = state.deck.slides[si].elements.iter_mut().find(|e| e.id == edit_id) {
                el.smart_art_json = Some(json_str);
                el.text = spec.layout.label().into();
            }
            state.mark_dirty();
            status = Some(format!("Updated SmartArt ({})", spec.layout.label()));
        } else {
            state.push_undo();
            if let Some(id) = state.deck.add_element(si, ShapeKind::SmartArt, spec.layout.label()) {
                if let Some(el) = state.deck.slides[si].elements.iter_mut().find(|e| e.id == id) {
                    el.smart_art_json = Some(json_str);
                }
                state.selected_els = vec![id];
                state.mark_dirty();
                status = Some(format!("Inserted SmartArt ({})", spec.layout.label()));
            }
        }
    }

    if state.dialogs.open != crate::slides_dialogs::SlidesDialogKind::None {
        let before = state.deck.clone();
        let sel = state.selected_els.last().copied();
        let dlg = crate::slides_dialogs::show_slides_dialog(
            ctx,
            pal,
            &mut state.deck,
            sel,
            &mut state.dialogs,
        );
        if dlg.dirty {
            state.undo_stack.push(before);
            if state.undo_stack.len() > 60 {
                state.undo_stack.remove(0);
            }
            state.redo_stack.clear();
            state.mark_dirty();
        }
        if let Some(msg) = dlg.status {
            status = Some(msg);
        }
        if dlg.start_show {
            let now = ctx.input(|i| i.time);
            state.deck.active_slide = state.first_show_slide();
            state.selected_els.clear();
            state.editing_el = None;
            state.show_active = true;
            state.presenter_view = false;
            state.laser_pointer = false;
            state.ink_mode = false;
            state.rehearse_mode = false;
            state.show_blank = PresenterBlank::None;
            state.show_ended = false;
            state.show_timer_start = Some(now);
            state.show_timer_paused = false;
            state.show_timer_accum = 0.0;
            state.show_slide_t0 = now;
        }
    }

    status
}

fn draw_slide_thumb(p: &egui::Painter, rect: Rect, slide: &Slide, idx: usize, active: bool) {
    let bg = parse_hex_color(&slide.bg_hex, Color32::WHITE);
    let accent = parse_hex_color(&slide.accent_hex, PPT_CORAL);
    p.rect_filled(rect.translate(Vec2::new(0.0, 1.5)), CornerRadius::same(4), Color32::from_black_alpha(18));
    if slide.bg_gradient_end_hex.is_some() {
        paint_slide_bg(p, rect, slide);
    } else {
        p.rect_filled(rect, CornerRadius::same(4), bg);
    }
    let cp = p.with_clip_rect(rect);
    cp.rect_filled(Rect::from_min_size(rect.min, Vec2::new(rect.width(), 4.5)), CornerRadius::same(2), accent);
    let dark = bg.r() < 40;
    let ink = if dark { Color32::WHITE } else { Color32::from_rgb(0x1E, 0x29, 0x3B) };
    let sk = if dark { Color32::from_white_alpha(65) } else { Color32::from_black_alpha(52) };
    let title = slide.display_title();
    let short: String = title.chars().take(24).collect();
    let is_title = slide.layout == SlideLayout::Title || slide.layout == SlideLayout::SectionHeader;
    if is_title {
        cp.text(Pos2::new(rect.min.x + 12.0, rect.min.y + 34.0), Align2::LEFT_CENTER, short, FontId::new(9.6, egui::FontFamily::Name("bo-bold".into())), ink);
        cp.rect_filled(Rect::from_min_size(Pos2::new(rect.min.x + 12.0, rect.min.y + 44.0), Vec2::new(26.0, 2.2)), CornerRadius::same(1), accent);
    } else {
        cp.text(Pos2::new(rect.min.x + 10.0, rect.min.y + 18.0), Align2::LEFT_CENTER, short, FontId::new(8.8, egui::FontFamily::Name("bo-bold".into())), ink);
    }
    // Live miniature shapes & TextBox content preview inside thumbnail!
    let mut bullet_row = 0usize;
    for el in slide.elements.iter().take(10) {
        let mr = Rect::from_min_size(
            Pos2::new(rect.min.x + el.x * rect.width(), rect.min.y + el.y * rect.height()),
            Vec2::new((el.w * rect.width()).max(4.0), (el.h * rect.height()).max(3.0)),
        );
        if el.kind == ShapeKind::TextBox {
            if el.list_level > 0 {
                for _ in el.text.lines().take(3) {
                    let by = rect.min.y + 31.0 + bullet_row as f32 * 9.0;
                    if by > rect.max.y - 14.0 { break; }
                    cp.circle_filled(Pos2::new(rect.min.x + 12.0, by), 1.6, accent);
                    cp.rect_filled(Rect::from_min_size(Pos2::new(rect.min.x + 18.0, by - 1.2), Vec2::new(rect.width() * (0.64 - bullet_row as f32 * 0.08), 2.5)), CornerRadius::same(1), sk);
                    bullet_row += 1;
                }
            } else if el.text.trim() != title.trim() && !el.text.trim().is_empty() {
                cp.rect_filled(Rect::from_min_size(Pos2::new(mr.min.x, mr.min.y + 3.0), Vec2::new(rect.width() * 0.62, 2.5)), CornerRadius::same(1), sk);
            }
        } else {
            let fc = el.fill_hex.as_deref().map(|h| parse_hex_color(h, accent)).unwrap_or(accent);
            if el.kind == ShapeKind::Ellipse {
                cp.add(egui::epaint::EllipseShape::filled(mr.center(), Vec2::new(mr.width() * 0.5, mr.height() * 0.5), fc));
            } else {
                cp.rect_filled(mr, CornerRadius::same(1), fc);
            }
        }
    }
    if slide.hidden {
        cp.rect_filled(rect, CornerRadius::same(4), Color32::from_black_alpha(70));
        let pill = Rect::from_min_size(Pos2::new(rect.min.x + 6.0, rect.min.y + 8.0), Vec2::new(40.0, 13.0));
        cp.rect_filled(pill, CornerRadius::same(3), Color32::from_rgba_unmultiplied(15, 23, 42, 210));
        cp.text(pill.center(), Align2::CENTER_CENTER, "Hidden", FontId::proportional(8.0), Color32::WHITE);
    }
    let num_pill = Rect::from_min_size(Pos2::new(rect.min.x + 5.0, rect.max.y - 16.0), Vec2::new(18.0, 12.0));
    cp.rect_filled(num_pill, CornerRadius::same(2), if dark { Color32::from_black_alpha(140) } else { Color32::from_white_alpha(200) });
    cp.text(
        num_pill.center(),
        Align2::CENTER_CENTER,
        format!("{}", idx + 1),
        FontId::proportional(8.6),
        if active { PPT_CORAL } else { Color32::from_rgb(0x47, 0x55, 0x69) },
    );
    p.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(if active { 2.2 } else { 0.9 }, if active { PPT_CORAL } else { Color32::from_rgb(0xCB, 0xD5, 0xE1) }),
        StrokeKind::Inside,
    );
}

fn element_font_family(bold: bool, italic: bool) -> egui::FontFamily {
    if bold && italic {
        egui::FontFamily::Name("bo-bold-italic".into())
    } else if bold {
        egui::FontFamily::Name("bo-bold".into())
    } else if italic {
        egui::FontFamily::Name("bo-italic".into())
    } else {
        egui::FontFamily::Proportional
    }
}

fn draw_dashed_rect(p: &egui::Painter, r: Rect, stroke: Stroke, dash: f32) {
    let draw_seg = |a: Pos2, b: Pos2| {
        let len = a.distance(b);
        if len <= 0.1 { return; }
        let dir = (b - a) / len;
        let mut t = 0.0;
        while t < len {
            let t2 = (t + dash).min(len);
            p.line_segment([a + dir * t, a + dir * t2], stroke);
            t += dash * 1.8;
        }
    };
    draw_seg(r.min, Pos2::new(r.max.x, r.min.y));
    draw_seg(Pos2::new(r.max.x, r.min.y), r.max);
    draw_seg(r.max, Pos2::new(r.min.x, r.max.y));
    draw_seg(Pos2::new(r.min.x, r.max.y), r.min);
}

#[inline]
fn apply_opacity(c: Color32, op: f32) -> Color32 {
    let a = (c.a() as f32 * op.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

#[inline]
fn rot_pt(pt: Pos2, center: Pos2, rad: f32) -> Pos2 {
    if rad.abs() <= 0.001 {
        return pt;
    }
    let (s, c) = rad.sin_cos();
    let d = pt - center;
    Pos2::new(center.x + d.x * c - d.y * s, center.y + d.x * s + d.y * c)
}

fn draw_slide_element(p: &egui::Painter, r: Rect, el: &SlideElement, accent: Color32, cw: f32, is_slideshow: bool) {
    let op = el.opacity.clamp(0.0, 1.0);
    if op <= 0.01 {
        return;
    }
    let rad = el.rotation_deg.to_radians();
    let rotated = rad.abs() > 0.001;
    let center = r.center();
    let fill = el.fill_hex.as_deref().map(|h| apply_opacity(parse_hex_color(h, accent), op));
    let stroke = el
        .stroke_hex
        .as_deref()
        .map(|h| Stroke::new(el.stroke_width, apply_opacity(parse_hex_color(h, accent), op)))
        .unwrap_or(Stroke::NONE);
    let tcol = apply_opacity(
        el.text_color_hex.as_deref().map(|h| parse_hex_color(h, Color32::WHITE)).unwrap_or(Color32::WHITE),
        op,
    );
    let fsz = (el.font_size * (cw / 760.0)).max(9.0);
    let fam = element_font_family(el.bold, el.italic);
    let accent_op = apply_opacity(accent, op);

    match el.kind {
        ShapeKind::Ellipse => {
            let radii = Vec2::new(r.width() * 0.5, r.height() * 0.5);
            if let Some(f) = fill {
                p.add(egui::epaint::EllipseShape::filled(center, radii, f).with_angle(rad));
            }
            if stroke.width > 0.0 {
                p.add(egui::epaint::EllipseShape::stroke(center, radii, stroke).with_angle(rad));
            }
        }
        ShapeKind::RoundedRect => {
            p.add(
                egui::epaint::RectShape::new(
                    r,
                    CornerRadius::same(10),
                    fill.unwrap_or(Color32::TRANSPARENT),
                    stroke,
                    StrokeKind::Inside,
                )
                .with_angle_and_pivot(rad, center),
            );
        }
        ShapeKind::Triangle => {
            let pts = vec![
                rot_pt(Pos2::new(center.x, r.min.y), center, rad),
                rot_pt(Pos2::new(r.max.x, r.max.y), center, rad),
                rot_pt(Pos2::new(r.min.x, r.max.y), center, rad),
            ];
            p.add(egui::Shape::convex_polygon(pts, fill.unwrap_or(Color32::TRANSPARENT), stroke));
        }
        ShapeKind::Diamond => {
            let pts = vec![
                rot_pt(Pos2::new(center.x, r.min.y), center, rad),
                rot_pt(Pos2::new(r.max.x, center.y), center, rad),
                rot_pt(Pos2::new(center.x, r.max.y), center, rad),
                rot_pt(Pos2::new(r.min.x, center.y), center, rad),
            ];
            p.add(egui::Shape::convex_polygon(pts, fill.unwrap_or(Color32::TRANSPARENT), stroke));
        }
        ShapeKind::RightArrow => {
            let shaft_h = (r.height() * 0.44).clamp(6.0, r.height());
            let head_w = (r.width() * 0.42).clamp(10.0, r.width() * 0.65);
            let split_x = r.max.x - head_w;
            let my = center.y;
            let shaft_pts = vec![
                rot_pt(Pos2::new(r.min.x, my - shaft_h * 0.5), center, rad),
                rot_pt(Pos2::new(split_x + 1.0, my - shaft_h * 0.5), center, rad),
                rot_pt(Pos2::new(split_x + 1.0, my + shaft_h * 0.5), center, rad),
                rot_pt(Pos2::new(r.min.x, my + shaft_h * 0.5), center, rad),
            ];
            let head = vec![
                rot_pt(Pos2::new(split_x, r.min.y), center, rad),
                rot_pt(Pos2::new(r.max.x, my), center, rad),
                rot_pt(Pos2::new(split_x, r.max.y), center, rad),
            ];
            let fc = fill.unwrap_or(accent_op);
            p.add(egui::Shape::convex_polygon(shaft_pts, fc, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(head.clone(), fc, Stroke::NONE));
            if stroke.width > 0.0 {
                let outline = vec![
                    rot_pt(Pos2::new(r.min.x, my - shaft_h * 0.5), center, rad),
                    rot_pt(Pos2::new(split_x, my - shaft_h * 0.5), center, rad),
                    head[0],
                    head[1],
                    head[2],
                    rot_pt(Pos2::new(split_x, my + shaft_h * 0.5), center, rad),
                    rot_pt(Pos2::new(r.min.x, my + shaft_h * 0.5), center, rad),
                ];
                p.add(egui::Shape::closed_line(outline, stroke));
            }
        }
        ShapeKind::LeftArrow => {
            let shaft_h = (r.height() * 0.44).clamp(6.0, r.height());
            let head_w = (r.width() * 0.42).clamp(10.0, r.width() * 0.65);
            let split_x = r.min.x + head_w;
            let my = center.y;
            let shaft_pts = vec![
                rot_pt(Pos2::new(split_x - 1.0, my - shaft_h * 0.5), center, rad),
                rot_pt(Pos2::new(r.max.x, my - shaft_h * 0.5), center, rad),
                rot_pt(Pos2::new(r.max.x, my + shaft_h * 0.5), center, rad),
                rot_pt(Pos2::new(split_x - 1.0, my + shaft_h * 0.5), center, rad),
            ];
            let head = vec![
                rot_pt(Pos2::new(split_x, r.min.y), center, rad),
                rot_pt(Pos2::new(r.min.x, my), center, rad),
                rot_pt(Pos2::new(split_x, r.max.y), center, rad),
            ];
            let fc = fill.unwrap_or(accent_op);
            p.add(egui::Shape::convex_polygon(shaft_pts, fc, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(head.clone(), fc, Stroke::NONE));
            if stroke.width > 0.0 {
                let outline = vec![
                    rot_pt(Pos2::new(r.max.x, my - shaft_h * 0.5), center, rad),
                    rot_pt(Pos2::new(split_x, my - shaft_h * 0.5), center, rad),
                    head[0],
                    head[1],
                    head[2],
                    rot_pt(Pos2::new(split_x, my + shaft_h * 0.5), center, rad),
                    rot_pt(Pos2::new(r.max.x, my + shaft_h * 0.5), center, rad),
                ];
                p.add(egui::Shape::closed_line(outline, stroke));
            }
        }
        ShapeKind::Line | ShapeKind::Connector => {
            let (a, b) = if !rotated && r.height() > r.width() * 0.45 {
                (r.min, r.max)
            } else {
                (
                    rot_pt(Pos2::new(r.min.x, center.y), center, rad),
                    rot_pt(Pos2::new(r.max.x, center.y), center, rad),
                )
            };
            let ls = if stroke.width > 0.0 { stroke } else { Stroke::new(1.5, accent_op) };
            p.line_segment([a, b], ls);
        }
        ShapeKind::Table => {
            p.rect_filled(r, CornerRadius::ZERO, apply_opacity(Color32::WHITE, op));
            let rows = el.table_cells.len().max(1);
            let cols = el.table_cells.first().map(|v| v.len()).unwrap_or(1).max(1);
            let ch = r.height() / rows as f32;
            let ccw = r.width() / cols as f32;
            for (ri, row) in el.table_cells.iter().enumerate() {
                for (ci, val) in row.iter().enumerate() {
                    let cr = Rect::from_min_size(Pos2::new(r.min.x + ci as f32 * ccw, r.min.y + ri as f32 * ch), Vec2::new(ccw, ch));
                    if ri == 0 { p.rect_filled(cr, CornerRadius::ZERO, accent_op); }
                    p.rect_stroke(cr, CornerRadius::ZERO, Stroke::new(0.7, apply_opacity(Color32::from_rgb(0xCB, 0xD5, 0xE1), op)), StrokeKind::Inside);
                    let cell_col = apply_opacity(if ri == 0 { Color32::WHITE } else { Color32::from_rgb(0x0F, 0x17, 0x2A) }, op);
                    p.with_clip_rect(cr.shrink(1.5)).text(cr.center(), Align2::CENTER_CENTER, val, FontId::proportional((fsz * 0.85).max(8.5)), cell_col);
                }
            }
            return;
        }
        ShapeKind::SmartArt => {
            p.rect_filled(r, CornerRadius::same(6), apply_opacity(Color32::WHITE, op * 0.96));
            p.rect_stroke(r, CornerRadius::same(6), Stroke::new(0.9, apply_opacity(Color32::from_rgb(0xCB, 0xD5, 0xE1), op)), StrokeKind::Inside);
            let spec: wordcraft_doc::smart_art::SmartArtSpec = el
                .smart_art_json
                .as_deref()
                .and_then(|j| serde_json::from_str(j).ok())
                .unwrap_or_else(|| crate::smartart_ui::default_spec(wordcraft_doc::smart_art::SmartArtLayout::Process));
            crate::smartart_ui::draw_smartart_vector(p, r, &spec, op, true);
            return;
        }
        ShapeKind::Chart => {
            p.rect_filled(r, CornerRadius::same(4), apply_opacity(Color32::WHITE, op));
            p.rect_stroke(r, CornerRadius::same(4), Stroke::new(0.9, apply_opacity(Color32::from_rgb(0xCB, 0xD5, 0xE1), op)), StrokeKind::Inside);
            let max_v = el.chart_data.iter().map(|(_, v)| v.max(0.0)).fold(1.0f32, f32::max);
            let inner = r.shrink(14.0);
            let bar_area_h = (inner.height() - 16.0).max(0.0);
            let n = el.chart_data.len().max(1) as f32;
            let slot = (inner.width() / n).max(1.0);
            let cp = p.with_clip_rect(r);
            for (i, (lbl, v)) in el.chart_data.iter().enumerate() {
                let bh = ((v.max(0.0) / max_v) * bar_area_h).max(0.0);
                let br = Rect::from_min_max(
                    Pos2::new(inner.min.x + i as f32 * slot + 6.0, inner.max.y - 14.0 - bh),
                    Pos2::new((inner.min.x + (i + 1) as f32 * slot - 6.0).max(inner.min.x + i as f32 * slot + 8.0), inner.max.y - 14.0),
                );
                cp.rect_filled(br, CornerRadius::same(2), accent_op);
                cp.text(Pos2::new(br.center().x, inner.max.y - 5.0), Align2::CENTER_CENTER, lbl, FontId::proportional(9.0), apply_opacity(Color32::from_rgb(0x47, 0x55, 0x69), op));
            }
            return;
        }
        ShapeKind::Callout => {
            let body_h = (r.height() * 0.78).max(16.0);
            let body = Rect::from_min_size(r.min, Vec2::new(r.width(), body_h));
            let fc = fill.unwrap_or(accent_op);
            p.add(egui::epaint::RectShape::filled(body, CornerRadius::same(8), fc).with_angle_and_pivot(rad, center));
            let tail = vec![
                rot_pt(Pos2::new(r.min.x + r.width() * 0.22, body.max.y - 1.0), center, rad),
                rot_pt(Pos2::new(r.min.x + r.width() * 0.36, body.max.y - 1.0), center, rad),
                rot_pt(Pos2::new(r.min.x + r.width() * 0.16, r.max.y), center, rad),
            ];
            p.add(egui::Shape::convex_polygon(tail, fc, Stroke::NONE));
            if stroke.width > 0.0 {
                p.add(egui::epaint::RectShape::stroke(body, CornerRadius::same(8), stroke, StrokeKind::Inside).with_angle_and_pivot(rad, center));
                p.line_segment([rot_pt(Pos2::new(r.min.x + r.width() * 0.22, body.max.y), center, rad), rot_pt(Pos2::new(r.min.x + r.width() * 0.16, r.max.y), center, rad)], stroke);
                p.line_segment([rot_pt(Pos2::new(r.min.x + r.width() * 0.36, body.max.y), center, rad), rot_pt(Pos2::new(r.min.x + r.width() * 0.16, r.max.y), center, rad)], stroke);
            }
        }
        ShapeKind::Star => {
            let outer_r = r.width().min(r.height()) * 0.5;
            let inner_r = outer_r * 0.42;
            let fc = fill.unwrap_or(accent_op);
            let mut ring = Vec::with_capacity(10);
            for i in 0..10 {
                let rad_len = if i % 2 == 0 { outer_r } else { inner_r };
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 10.0 + rad;
                ring.push(center + Vec2::new(a.cos() * rad_len, a.sin() * rad_len));
            }
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(center, fc);
            for pt in &ring {
                mesh.colored_vertex(*pt, fc);
            }
            for i in 0..10u32 {
                mesh.add_triangle(0, 1 + i, 1 + ((i + 1) % 10));
            }
            p.add(egui::Shape::mesh(mesh));
            if stroke.width > 0.0 {
                p.add(egui::Shape::closed_line(ring, stroke));
            }
        }
        _ => {
            p.add(
                egui::epaint::RectShape::new(
                    r,
                    CornerRadius::same(4),
                    fill.unwrap_or(Color32::TRANSPARENT),
                    stroke,
                    StrokeKind::Inside,
                )
                .with_angle_and_pivot(rad, center),
            );
        }
    }
    if !el.text.is_empty() {
        let indent = if el.kind == ShapeKind::TextBox { el.list_level as f32 * 14.0 } else { 0.0 };
        let inner = r.shrink2(Vec2::new(7.0, 5.0));
        let wrap_w = (inner.width() - indent).max(16.0);
        let display_txt = if el.list_level > 0 && el.kind == ShapeKind::TextBox {
            el.text.lines().map(|l| format!("•  {l}")).collect::<Vec<_>>().join("\n")
        } else {
            el.text.clone()
        };
        let target_h = inner.height().max(12.0);
        let base_eff_fsz = if el.superscript || el.subscript { (fsz * 0.68).max(7.0) } else { fsz };
        let min_fsz = (base_eff_fsz * 0.45).max(8.0);
        let build_job = |sz: f32| {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = wrap_w;
            job.halign = match el.align {
                TextAlign::Left | TextAlign::Justify => egui::Align::LEFT,
                TextAlign::Center => egui::Align::Center,
                TextAlign::Right => egui::Align::RIGHT,
            };
            let mut fmt = egui::TextFormat {
                font_id: FontId::new(sz, fam.clone()),
                color: tcol,
                valign: if el.superscript {
                    egui::Align::TOP
                } else {
                    egui::Align::BOTTOM
                },
                ..Default::default()
            };
            if el.underline {
                fmt.underline = Stroke::new(1.0, tcol);
            }
            if el.strike {
                fmt.strikethrough = Stroke::new(1.0, tcol);
            }
            job.append(&display_txt, 0.0, fmt);
            p.layout_job(job)
        };
        let mut eff_fsz = base_eff_fsz;
        let mut galley = build_job(eff_fsz);
        // AutoFit: gently shrink text when it overflows its box height (matching PowerPoint normAutofit).
        while galley.size().y > target_h && eff_fsz > min_fsz + 0.5 {
            eff_fsz = (eff_fsz * 0.90).max(min_fsz);
            galley = build_job(eff_fsz);
        }
        let tx = match el.align {
            TextAlign::Left | TextAlign::Justify => inner.min.x + indent,
            TextAlign::Center => inner.center().x - galley.size().x * 0.5,
            TextAlign::Right => inner.max.x - galley.size().x,
        };
        let base_ty = if el.kind == ShapeKind::TextBox {
            inner.min.y
        } else {
            inner.center().y - galley.size().y * 0.5
        };
        let ty = if el.superscript {
            base_ty - eff_fsz * 0.18
        } else if el.subscript {
            base_ty + eff_fsz * 0.22
        } else {
            base_ty
        };
        if rotated {
            let text_pos = rot_pt(Pos2::new(tx, ty), center, rad);
            p.add(egui::epaint::TextShape::new(text_pos, galley, tcol).with_angle(rad));
        } else {
            p.with_clip_rect(r).galley(Pos2::new(tx, ty), galley, tcol);
        }
    } else if el.kind == ShapeKind::TextBox && !is_slideshow {
        p.text(
            Pos2::new(r.min.x + 8.0, r.min.y + 12.0),
            Align2::LEFT_CENTER,
            "Double-click to type…",
            FontId::new(fsz * 0.9, fam),
            apply_opacity(Color32::from_rgba_unmultiplied(100, 116, 139, 150), op),
        );
    }
}

/// Entry point called by `main.rs` when `show_active` is true — covers 100% of the monitor!
pub fn show_fullscreen_slideshow(ui: &mut Ui, ctx: &egui::Context, state: &mut SlidesState) {
    let prev_si = state.deck.active_slide;
    show_presenter_overlay(ui, ctx, state);
    let _ = state.handle_shortcuts(ui, ctx, false);
    if ctx.input(|i| i.key_pressed(Key::L)) {
        state.laser_pointer = !state.laser_pointer;
    }
    if ctx.input(|i| i.key_pressed(Key::P)) {
        state.presenter_view = !state.presenter_view;
    }
    if state.deck.active_slide != prev_si {
        state.show_slide_t0 = ctx.input(|i| i.time);
    }
}

fn load_picture_texture(
    ctx: &egui::Context,
    cache: &mut std::collections::HashMap<String, egui::TextureHandle>,
    failed_at: &mut std::collections::HashMap<String, f64>,
    path: &str,
    now: f64,
) -> Option<egui::TextureHandle> {
    if let Some(entry) = cache.get(path) {
        return Some(entry.clone());
    }
    if let Some(&ts) = failed_at.get(path) && (now - ts) < 3.0 {
        return None;
    }
    let loaded = std::fs::read(path)
        .ok()
        .and_then(|bytes| image::load_from_memory(&bytes).ok())
        .map(|img| {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            ctx.load_texture(format!("slide-img-{path}"), color_img, egui::TextureOptions::LINEAR)
        });
    if let Some(tex) = loaded {
        failed_at.remove(path);
        cache.insert(path.to_string(), tex.clone());
        Some(tex)
    } else {
        failed_at.insert(path.to_string(), now);
        None
    }
}

/// Paint a slide background as either a solid fill or a smooth vertical gradient mesh.
fn paint_slide_bg(p: &egui::Painter, rect: Rect, slide: &Slide) {
    let c0 = parse_hex_color(&slide.bg_hex, Color32::WHITE);
    if let Some(ref end_hex) = slide.bg_gradient_end_hex {
        let c1 = parse_hex_color(end_hex, c0);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(rect.left_top(), c0);
        mesh.colored_vertex(rect.right_top(), c0);
        mesh.colored_vertex(rect.right_bottom(), c1);
        mesh.colored_vertex(rect.left_bottom(), c1);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
    } else {
        p.rect_filled(rect, CornerRadius::ZERO, c0);
    }
}

/// Render `deck.master_footer` subtly along the bottom center of a slide when non-empty
/// and the slide does not already carry an explicit Header & Footer element.
fn paint_master_footer(p: &egui::Painter, rect: Rect, slide: &Slide, master_footer: &str) {
    let ft = master_footer.trim();
    if ft.is_empty() || slide.elements.iter().any(|e| e.is_footer) {
        return;
    }
    let bottom_col = slide
        .bg_gradient_end_hex
        .as_deref()
        .map(|h| parse_hex_color(h, Color32::WHITE))
        .unwrap_or_else(|| parse_hex_color(&slide.bg_hex, Color32::WHITE));
    let lum = 0.299 * bottom_col.r() as f32 + 0.587 * bottom_col.g() as f32 + 0.114 * bottom_col.b() as f32;
    let ink = if lum < 128.0 {
        Color32::from_rgba_unmultiplied(0xCB, 0xD5, 0xE1, 185)
    } else {
        Color32::from_rgba_unmultiplied(0x64, 0x74, 0x8B, 195)
    };
    let fsz = (9.5 * (rect.width() / 760.0)).clamp(6.5, 18.0);
    let pos = Pos2::new(rect.center().x, rect.max.y - (rect.height() * 0.032).max(9.0));
    p.text(pos, Align2::CENTER_CENTER, ft, FontId::proportional(fsz), ink);
}

/// Compute `(start_delay_secs, duration_secs)` for each element honoring `anim_trigger`,
/// `anim_delay_ms`, and `anim_duration_ms`, plus the overall maximum end timestamp.
fn slide_anim_schedule(slide: &Slide) -> (Vec<(f32, f32)>, f32) {
    let mut sched = Vec::with_capacity(slide.elements.len());
    let mut prev_start = 0.0f32;
    let mut prev_end = 0.0f32;
    let mut max_end = 0.0f32;
    for (idx, el) in slide.elements.iter().enumerate() {
        let dur = (el.anim_duration_ms.max(150) as f32) / 1000.0;
        let own_delay = el.anim_delay_ms as f32 / 1000.0;
        let start = match el.anim_trigger {
            AnimTrigger::WithPrevious => prev_start + own_delay,
            AnimTrigger::AfterPrevious => prev_end + own_delay,
            AnimTrigger::OnClick => own_delay + (idx as f32 * 0.04).min(0.24),
        };
        if el.animation != AnimationKind::None {
            let end = start + dur;
            max_end = max_end.max(end);
            prev_start = start;
            prev_end = end;
        }
        sched.push((start, dur));
    }
    (sched, max_end)
}

#[allow(clippy::too_many_arguments)]
fn draw_slide_contents_animated(
    ctx: &egui::Context,
    p: &egui::Painter,
    sr: Rect,
    slide: &bharat_slides::Slide,
    aspect: f32,
    t_secs: f32,
    now: f64,
    without_animation: bool,
    master_footer: &str,
    image_cache: &mut std::collections::HashMap<String, egui::TextureHandle>,
    image_failed_at: &mut std::collections::HashMap<String, f64>,
) {
    let w = sr.width();
    let h = w / aspect;
    let accent = parse_hex_color(&slide.accent_hex, PPT_CORAL);
    let is_title = slide.layout == SlideLayout::Title || slide.layout == SlideLayout::SectionHeader;

    // Smooth Slide Transition progress using the slide's configured `transition_ms` (0.1s..=5.0s).
    let trans_secs = (slide.transition_ms as f32 / 1000.0).clamp(0.1, 5.0);
    let tr_t = if without_animation { 1.0 } else { (t_secs / trans_secs).clamp(0.0, 1.0) };
    let ease = 1.0 - (1.0 - tr_t).powi(3);
    let (dx_tr, clip_rect) = match slide.transition {
        TransitionKind::Push => ((1.0 - ease) * w, sr),
        TransitionKind::Wipe | TransitionKind::Reveal => {
            (0.0, Rect::from_min_size(sr.min, Vec2::new((w * ease).max(1.0), h)))
        }
        TransitionKind::Split => {
            let hw = w * 0.5 * ease;
            (0.0, Rect::from_center_size(sr.center(), Vec2::new((hw * 2.0).max(1.0), h)))
        }
        _ => (0.0, sr),
    };
    let tr_sr = sr.translate(Vec2::new(dx_tr, 0.0));
    let cp = p.with_clip_rect(clip_rect);
    paint_slide_bg(&cp, tr_sr, slide);
    cp.rect_filled(Rect::from_min_size(tr_sr.min, Vec2::new(w, (h * 0.016).max(6.0))), CornerRadius::ZERO, accent);
    if is_title {
        cp.rect_filled(
            Rect::from_min_size(Pos2::new(tr_sr.min.x + w * 0.065, tr_sr.min.y + h * 0.43), Vec2::new((w * 0.11).max(64.0), 5.0)),
            CornerRadius::same(2),
            accent,
        );
    }
    paint_master_footer(&cp, tr_sr, slide, master_footer);

    let (anim_sched, _) = slide_anim_schedule(slide);
    for (idx, el) in slide.elements.iter().enumerate() {
        let (delay, dur) = anim_sched[idx];
        let et = if without_animation || el.animation == AnimationKind::None {
            1.0
        } else {
            ((t_secs - delay) / dur).clamp(0.0, 1.0)
        };
        let ee = 1.0 - (1.0 - et).powi(3);
        let mut ex = tr_sr.min.x + el.x * w;
        let mut ey = tr_sr.min.y + el.y * h;
        let mut ew = el.w * w;
        let mut eh = el.h * h;
        let mut alpha_mul = 1.0f32;
        let mut extra_rot_deg = 0.0f32;
        match el.animation {
            AnimationKind::FadeIn => { alpha_mul = ee; }
            AnimationKind::FlyIn => { ex += (1.0 - ee) * -w * 0.35; }
            AnimationKind::ZoomIn => {
                let s = 0.4 + 0.6 * ee;
                let cx = ex + ew * 0.5;
                let cy = ey + eh * 0.5;
                ew *= s;
                eh *= s;
                ex = cx - ew * 0.5;
                ey = cy - eh * 0.5;
            }
            AnimationKind::Bounce => {
                let bounce = (et * std::f32::consts::PI * 2.5).sin().abs() * (1.0 - et) * 28.0;
                ey -= bounce;
            }
            AnimationKind::Pulse => {
                let pulse = 1.0 + (et * std::f32::consts::PI * 2.0).sin() * 0.08 * (1.0 - et);
                let cx = ex + ew * 0.5;
                let cy = ey + eh * 0.5;
                ew *= pulse;
                eh *= pulse;
                ex = cx - ew * 0.5;
                ey = cy - eh * 0.5;
            }
            AnimationKind::Spin => { extra_rot_deg = (1.0 - ee) * -360.0; }
            AnimationKind::FadeOut => {
                alpha_mul = 1.0 - ee;
                if alpha_mul <= 0.01 {
                    continue;
                }
            }
            _ => {}
        }
        let mut anim_el = el.clone();
        anim_el.opacity = (anim_el.opacity * alpha_mul).clamp(0.0, 1.0);
        anim_el.rotation_deg += extra_rot_deg;
        let er = Rect::from_min_size(Pos2::new(ex, ey), Vec2::new(ew.max(4.0), eh.max(4.0)));
        let el_painter = (el.animation == AnimationKind::WipeIn && et < 0.99).then(|| {
            let wc = Rect::from_min_size(er.min, Vec2::new((er.width() * ee).max(1.0), er.height()));
            cp.with_clip_rect(wc)
        });
        let ep = el_painter.as_ref().unwrap_or(&cp);
        draw_slide_element(ep, er, &anim_el, accent, w, true);
        if el.kind == ShapeKind::Picture && let Some(ref ipath) = el.image_path {
            if let Some(tex) = load_picture_texture(ctx, image_cache, image_failed_at, ipath, now) {
                let tint = Color32::from_white_alpha((anim_el.opacity * 255.0) as u8);
                ep.image(tex.id(), er, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), tint);
            }
        }
    }

    // Subtle Fade/Morph black veil while transitioning in.
    if matches!(slide.transition, TransitionKind::Fade | TransitionKind::Morph) && ease < 0.99 {
        let alpha = ((1.0 - ease) * 180.0) as u8;
        cp.rect_filled(tr_sr, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, alpha));
    }
}

fn handle_and_draw_ink(
    ui: &mut Ui,
    ctx: &egui::Context,
    sr: Rect,
    slide_idx: usize,
    ink_mode: bool,
    pen_color: Color32,
    ink_strokes: &mut Vec<(usize, Vec<Pos2>)>,
) {
    if ink_mode && sr.width() > 1.0 && sr.height() > 1.0 {
        let resp = ui.interact(sr, ui.scope_id().with("bo-fs-ink"), Sense::drag());
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if resp.drag_started()
            && let Some(p) = resp.interact_pointer_pos()
            && sr.contains(p)
        {
            let norm = Pos2::new((p.x - sr.min.x) / sr.width(), (p.y - sr.min.y) / sr.height());
            ink_strokes.push((slide_idx, vec![norm]));
        } else if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
            && let Some((last_si, pts)) = ink_strokes.last_mut()
            && *last_si == slide_idx
        {
            let norm = Pos2::new(
                ((p.x - sr.min.x) / sr.width()).clamp(0.0, 1.0),
                ((p.y - sr.min.y) / sr.height()).clamp(0.0, 1.0),
            );
            let add = pts
                .last()
                .is_none_or(|prev| prev.distance(norm) > 0.002);
            if add {
                pts.push(norm);
            }
        }
    }
    let cp = ui.painter().with_clip_rect(sr);
    let pen_stroke = Stroke::new(3.0, pen_color);
    for (st_si, pts) in ink_strokes.iter() {
        if *st_si != slide_idx || pts.is_empty() {
            continue;
        }
        if pts.len() == 1 {
            let p0 = Pos2::new(sr.min.x + pts[0].x * sr.width(), sr.min.y + pts[0].y * sr.height());
            cp.circle_filled(p0, 1.8, pen_color);
        } else {
            let screen_pts: Vec<Pos2> = pts
                .iter()
                .map(|pt| Pos2::new(sr.min.x + pt.x * sr.width(), sr.min.y + pt.y * sr.height()))
                .collect();
            cp.add(egui::Shape::line(screen_pts, pen_stroke));
        }
    }
}

fn show_presenter_overlay(ui: &mut Ui, ctx: &egui::Context, state: &mut SlidesState) {
    let si = state.active_idx();
    let slide = state.deck.slides[si].clone();
    let next_idx_opt = state.next_show_slide(si);
    let next_slide = next_idx_opt.and_then(|i| state.deck.slides.get(i)).cloned();
    let slide_len = state.deck.slides.len();
    let aspect = state.deck.slide_size.aspect();
    let now = ctx.input(|i| i.time);
    let t_secs = (now - state.show_slide_t0).max(0.0) as f32;
    let without_anim = state.dialogs.without_animation;
    let pen_color = parse_hex_color(&state.dialogs.pen_color_hex, Color32::from_rgb(0xEF, 0x44, 0x44));
    let master_footer = state.deck.master_footer.clone();

    let trans_secs = if without_anim {
        0.0
    } else {
        (slide.transition_ms as f32 / 1000.0).clamp(0.1, 5.0)
    };
    let max_el_end_secs = if without_anim {
        0.0
    } else {
        slide_anim_schedule(&slide).1
    };
    let anim_done_secs = trans_secs.max(max_el_end_secs) + 0.1;

    // Auto-advance timer honoring `Effect Options` (`auto_advance_ms`) and `Set Up Show` (`use_timings`).
    let auto_ms = if !state.rehearse_mode && !state.show_timer_paused {
        slide.auto_advance_ms.or_else(|| {
            (state.dialogs.use_timings && slide.rehearse_ms > 0).then_some(slide.rehearse_ms)
        })
    } else {
        None
    };
    let mut act_auto_next = false;
    let can_advance = next_idx_opt.is_some() || state.dialogs.loop_until_esc;
    if let Some(ms) = auto_ms
        && can_advance
    {
        let target_secs = ms as f64 / 1000.0;
        let elapsed_slide = (now - state.show_slide_t0).max(0.0);
        if elapsed_slide >= target_secs {
            act_auto_next = true;
        } else {
            let rem = (target_secs - elapsed_slide).clamp(0.05, 0.5);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(rem));
        }
    }

    if t_secs < anim_done_secs {
        ctx.request_repaint();
    } else if state.laser_pointer || state.ink_mode {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    } else if (state.presenter_view || state.rehearse_mode) && !state.show_timer_paused {
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
    let mut act_prev = false;
    let mut act_next = act_auto_next;
    let mut act_black = false;
    let mut act_white = false;
    let mut act_exit = false;
    let mut act_toggle_presenter = false;
    let mut act_toggle_laser = false;
    let mut act_toggle_ink = false;
    let mut act_clear_ink = false;
    let mut act_toggle_pause = false;
    let mut act_reset_timer = false;

    let elapsed_secs = state.show_timer_accum
        + if !state.show_timer_paused && let Some(t0) = state.show_timer_start {
            (now - t0).max(0.0)
        } else {
            0.0
        };
    let slide_elapsed_str = format_mmss_secs((now - state.show_slide_t0).max(0.0));
    let total_elapsed_str = format_mmss_secs(elapsed_secs);
    let has_slide_ink = state.ink_strokes.iter().any(|(idx, _)| *idx == si);

    let bg_fill = if state.show_ended {
        Color32::BLACK
    } else if state.presenter_view {
        Color32::from_rgb(0x18, 0x18, 0x1B)
    } else {
        Color32::BLACK
    };
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(bg_fill)).show(ui, |ui| {
        let screen = ui.available_rect_before_wrap();
        if state.show_ended {
            let resp = ui.interact(screen, ui.scope_id().with("bo-fs-ended"), Sense::click());
            if resp.clicked() {
                act_exit = true;
            }
            ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::BLACK);
            ui.painter().text(
                screen.center(),
                Align2::CENTER_CENTER,
                "End of slide show, click or press Esc to exit.",
                FontId::proportional(19.0),
                Color32::from_rgb(0xD4, 0xD4, 0xD8),
            );
            return;
        }
        if state.presenter_view {
            // Dual-pane Presenter View: large current slide on left, Next Slide + Speaker Notes + Timer on right.
            let left_w = screen.width() * 0.62;
            let left_rect = Rect::from_min_max(screen.min + Vec2::new(18.0, 18.0), Pos2::new(screen.min.x + left_w - 10.0, screen.max.y - 54.0));
            let right_rect = Rect::from_min_max(Pos2::new(screen.min.x + left_w + 10.0, screen.min.y + 18.0), screen.max - Vec2::new(18.0, 54.0));

            let cw = left_rect.width().min(left_rect.height() * aspect);
            let ch = cw / aspect;
            let sr = Rect::from_center_size(left_rect.center(), Vec2::new(cw, ch));
            match state.show_blank {
                PresenterBlank::Black => { ui.painter().rect_filled(sr, CornerRadius::ZERO, Color32::BLACK); }
                PresenterBlank::White => { ui.painter().rect_filled(sr, CornerRadius::ZERO, Color32::WHITE); }
                PresenterBlank::None => {
                    draw_slide_contents_animated(ctx, ui.painter(), sr, &slide, aspect, t_secs, now, without_anim, &master_footer, &mut state.image_cache, &mut state.image_failed_at);
                    handle_and_draw_ink(ui, ctx, sr, si, state.ink_mode, pen_color, &mut state.ink_strokes);
                }
            }

            let mut r_ui = ui.new_child(egui::UiBuilder::new().max_rect(right_rect));
            r_ui.vertical(|ui| {
                // Live Elapsed Timer + Slide Timing + Rehearse badge bar
                egui::Frame::NONE.fill(Color32::from_rgb(0x27, 0x27, 0x2A)).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&total_elapsed_str).size(22.0).strong().color(Color32::WHITE));
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(format!("Slide {slide_elapsed_str}")).size(12.0).color(Color32::from_rgb(0xD4, 0xD4, 0xD8)));
                        if state.rehearse_mode {
                            ui.label(egui::RichText::new("● REHEARSING").size(10.5).strong().color(Color32::from_rgb(0xF8, 0x71, 0x71)));
                        } else if slide.rehearse_ms > 0 {
                            ui.label(egui::RichText::new(format!("Rehearsed {}", format_mmss_ms(slide.rehearse_ms))).size(10.5).color(Color32::from_rgb(0xFD, 0xBA, 0x74)));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Reset").clicked() { act_reset_timer = true; }
                            if ui.small_button(if state.show_timer_paused { "▶ Resume" } else { "⏸ Pause" }).clicked() { act_toggle_pause = true; }
                        });
                    });
                });
                ui.add_space(10.0);
                // Next Slide preview
                ui.label(egui::RichText::new("NEXT SLIDE").size(10.5).strong().color(Color32::from_rgb(0xA1, 0xA1, 0xAA)));
                ui.add_space(4.0);
                let nw = (right_rect.width() - 4.0).max(120.0);
                let nh = (nw / aspect).min(right_rect.height() * 0.34);
                let nw_fit = nh * aspect;
                let (next_r, _) = ui.allocate_exact_size(Vec2::new(nw_fit, nh), Sense::hover());
                if let Some(ns) = &next_slide {
                    draw_slide_contents_animated(ctx, ui.painter(), next_r, ns, aspect, 10.0, now, true, &master_footer, &mut state.image_cache, &mut state.image_failed_at);
                } else {
                    ui.painter().rect_filled(next_r, CornerRadius::same(4), Color32::BLACK);
                    ui.painter().text(next_r.center(), Align2::CENTER_CENTER, "End of slide show", FontId::proportional(13.0), Color32::GRAY);
                }
                ui.add_space(12.0);
                // Speaker Notes
                ui.label(egui::RichText::new("SPEAKER NOTES").size(10.5).strong().color(Color32::from_rgb(0xA1, 0xA1, 0xAA)));
                ui.add_space(4.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let notes_txt = if slide.notes.trim().is_empty() { "No speaker notes for this slide." } else { &slide.notes };
                    ui.label(egui::RichText::new(notes_txt).size(15.0).color(Color32::from_rgb(0xF4, 0xF4, 0xF5)));
                });
            });
        } else {
            let w = screen.width().min(screen.height() * aspect);
            let h = w / aspect;
            let sr = Rect::from_center_size(screen.center(), Vec2::new(w, h));
            if !state.ink_mode {
                let bg_resp = ui.interact(screen, ui.scope_id().with("bo-fs-click"), Sense::click());
                if bg_resp.clicked() && state.show_blank == PresenterBlank::None {
                    act_next = true;
                }
            }
            match state.show_blank {
                PresenterBlank::Black => {}
                PresenterBlank::White => {
                    ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::WHITE);
                }
                PresenterBlank::None => {
                    draw_slide_contents_animated(ctx, ui.painter(), sr, &slide, aspect, t_secs, now, without_anim, &master_footer, &mut state.image_cache, &mut state.image_failed_at);
                    handle_and_draw_ink(ui, ctx, sr, si, state.ink_mode, pen_color, &mut state.ink_strokes);
                }
            }
        }

        // Glowing red Laser Pointer (`L` key during show).
        if state.laser_pointer && let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
            let p = ui.painter();
            p.circle_filled(pos, 11.0, Color32::from_rgba_unmultiplied(239, 68, 68, 70));
            p.circle_filled(pos, 5.5, Color32::from_rgba_unmultiplied(239, 68, 68, 190));
            p.circle_filled(pos, 2.8, Color32::from_rgb(255, 220, 220));
        }

        // Subtle floating bottom-left PowerPoint Presenter Controls bar.
        let bar_w = 590.0f32.min((screen.width() - 36.0).max(260.0));
        let bar_r = Rect::from_min_size(Pos2::new(screen.min.x + 18.0, screen.max.y - 46.0), Vec2::new(bar_w, 30.0));
        let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(bar_r));
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(24, 24, 27, 220))
            .corner_radius(CornerRadius::same(15))
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(&mut bar_ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui.small_button(egui::RichText::new("←").color(Color32::WHITE)).clicked() { act_prev = true; }
                    ui.label(egui::RichText::new(format!("{} / {}", si + 1, slide_len)).size(11.0).color(Color32::WHITE));
                    if ui.small_button(egui::RichText::new("→").color(Color32::WHITE)).clicked() { act_next = true; }
                    let t_col = if state.rehearse_mode { Color32::from_rgb(0xF8, 0x71, 0x71) } else { Color32::LIGHT_GRAY };
                    let t_lbl = if state.rehearse_mode { format!("● {slide_elapsed_str}") } else { slide_elapsed_str.clone() };
                    ui.label(egui::RichText::new(t_lbl).size(10.5).color(t_col));
                    if ui.small_button(egui::RichText::new("B").color(Color32::LIGHT_GRAY)).on_hover_text("Black screen (B)").clicked() { act_black = true; }
                    if ui.small_button(egui::RichText::new("W").color(Color32::WHITE)).on_hover_text("White screen (W)").clicked() { act_white = true; }
                    let l_col = if state.laser_pointer { Color32::from_rgb(0xF8, 0x71, 0x71) } else { Color32::LIGHT_GRAY };
                    if ui.small_button(egui::RichText::new("Laser").color(l_col)).on_hover_text("Toggle Laser Pointer (L)").clicked() { act_toggle_laser = true; }
                    let i_col = if state.ink_mode { Color32::from_rgb(0xF8, 0x71, 0x71) } else { Color32::LIGHT_GRAY };
                    if ui.small_button(egui::RichText::new("Ink").color(i_col)).on_hover_text("Toggle Red Ink Pen (I)").clicked() { act_toggle_ink = true; }
                    if has_slide_ink
                        && ui.small_button(egui::RichText::new("Clear").color(Color32::LIGHT_GRAY)).on_hover_text("Clear Ink on Slide (C)").clicked()
                    {
                        act_clear_ink = true;
                    }
                    let pv_col = if state.presenter_view { Color32::from_rgb(0xFD, 0xBA, 0x74) } else { Color32::LIGHT_GRAY };
                    if ui.small_button(egui::RichText::new("Presenter").color(pv_col)).on_hover_text("Toggle Dual-Pane Presenter View (P)").clicked() { act_toggle_presenter = true; }
                    if ui.small_button(egui::RichText::new("Exit").color(Color32::from_rgb(0xFD, 0xBA, 0x74))).on_hover_text("Exit Show (Esc)").clicked() { act_exit = true; }
                });
            });
    });

    if act_prev {
        state.record_rehearse_timing(si, now);
        state.show_blank = PresenterBlank::None;
        state.move_slide_show_rel(-1);
        state.show_slide_t0 = now;
    }
    if act_next {
        state.record_rehearse_timing(si, now);
        state.show_blank = PresenterBlank::None;
        state.move_slide_show_rel(1);
        state.show_slide_t0 = now;
    }
    if act_black { state.show_blank = if state.show_blank == PresenterBlank::Black { PresenterBlank::None } else { PresenterBlank::Black }; }
    if act_white { state.show_blank = if state.show_blank == PresenterBlank::White { PresenterBlank::None } else { PresenterBlank::White }; }
    if act_toggle_laser { state.laser_pointer = !state.laser_pointer; }
    if act_toggle_ink { state.ink_mode = !state.ink_mode; }
    if act_clear_ink { state.ink_strokes.retain(|(idx, _)| *idx != si); }
    if act_toggle_presenter { state.presenter_view = !state.presenter_view; }
    if act_toggle_pause {
        if state.show_timer_paused {
            state.show_timer_start = Some(now);
            state.show_timer_paused = false;
        } else {
            if let Some(t0) = state.show_timer_start { state.show_timer_accum += (now - t0).max(0.0); }
            state.show_timer_start = None;
            state.show_timer_paused = true;
        }
    }
    if act_reset_timer {
        state.show_timer_accum = 0.0;
        state.show_timer_start = Some(now);
        state.show_timer_paused = false;
    }
    if act_exit {
        if !state.show_ended {
            state.record_rehearse_timing(si, now);
        }
        state.rehearse_mode = false;
        state.ink_mode = false;
        state.show_active = false;
        state.presenter_view = false;
        state.laser_pointer = false;
        state.show_blank = PresenterBlank::None;
        state.show_ended = false;
    }
}

fn show_slides_shortcuts_dialog(ctx: &egui::Context, pal: &Palette, open_flag: &mut bool) {
    let mut open = *open_flag;
    let mut close_now = false;
    let sections: &[(&str, &[(&str, &str)])] = &[
        ("Slide Show (DeckCraft + PowerPoint)", &[
            ("F5  /  Ctrl+Shift+Enter", "Play from Beginning"),
            ("Shift+F5  /  Ctrl+Enter", "Play from Current Slide"),
            ("I / C", "Toggle Red Ink Pen / Clear Ink"),
            ("L / P", "Laser Pointer / Presenter View"),
            ("B / .   |   W / ,", "Black / White screen in show"),
            ("Esc", "Exit Slide Show / deselect"),
        ]),
        ("Slides & File", &[
            ("Ctrl+M", "New Slide"),
            ("Ctrl+D", "Duplicate shape or slide"),
            ("Ctrl+N / Ctrl+O / Ctrl+S", "New / Open / Save .pptx"),
            ("Ctrl+Shift+S", "Save As .pptx"),
            ("PgDn / PgUp / Arrows", "Next / Prev slide (no shape selected)"),
            ("Home / End", "First / Last slide"),
        ]),
        ("Text Formatting (DeckCraft)", &[
            ("Ctrl+B / I / U", "Bold / Italic / Underline"),
            ("Ctrl+Shift+= / Ctrl+=", "Superscript / Subscript"),
            ("Ctrl+Shift+. / ,", "Increase / Decrease Font Size"),
            ("Ctrl+Space", "Clear All Formatting"),
            ("Ctrl+L / E / R / J", "Align Left / Center / Right / Justify"),
            ("F2 / Enter", "Edit selected shape text"),
        ]),
        ("Shapes, Arrange & Review", &[
            ("Arrow / Alt+Arrow", "Nudge shape (6px / fine 1px)"),
            ("Tab / Shift+Tab", "Cycle shapes on slide"),
            ("Ctrl+Shift+] / [", "Bring to Front / Send to Back"),
            ("Ctrl+] / [", "Bring Forward / Send Backward"),
            ("Ctrl+Alt+G / Shift+G / J", "Group / Ungroup / Regroup"),
            ("Ctrl+Shift+C", "Format Painter copy / apply"),
            ("Alt+P / Alt+Shift+V", "Preview / Apply Animation Painter"),
            ("Ctrl+Alt+M / F7", "New Comment / Spelling Check"),
            ("Alt / F10", "PowerPoint Ribbon KeyTips"),
            ("Ctrl+F1", "Collapse / Expand Ribbon"),
        ]),
    ];
    egui::Window::new("PowerPoint + DeckCraft Shortcuts  (F1)")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size(Vec2::new(620.0, 400.0))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            if ui.input(|i| i.key_pressed(Key::Escape)) { close_now = true; }
            egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                ui.columns(2, |cols| {
                    for (idx, (hdr, items)) in sections.iter().enumerate() {
                        let ui = &mut cols[idx % 2];
                        ui.label(egui::RichText::new(*hdr).strong().size(12.0).color(PPT_CORAL));
                        for (k, d) in *items {
                            ui.horizontal(|ui| {
                                ui.add_sized([148.0, 15.0], egui::Label::new(egui::RichText::new(*k).strong().size(10.3)));
                                ui.label(egui::RichText::new(*d).size(10.3).color(pal.ink_muted));
                            });
                        }
                        ui.add_space(6.0);
                    }
                });
            });
            ui.separator();
            if ui.button("Close (Esc)").clicked() { close_now = true; }
        });
    *open_flag = open && !close_now;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_group_arrange_and_format_painter_work() {
        let ctx = egui::Context::default();
        let mut st = SlidesState::default();
        // Default sample deck promotes all titles/subtitles/bullets into real TextBox elements!
        assert!(st.deck.slides.iter().all(|s| s.title.is_empty() && s.subtitle.is_empty() && s.bullets.is_empty()));
        st.deck = SlideDeck::blank("T");
        let base_count = st.deck.slides[0].elements.len();
        assert_eq!(base_count, 2); // Title + Subtitle are real TextBoxes!
        let id1 = st.deck.add_element(0, ShapeKind::Rect, "A").unwrap();
        let id2 = st.deck.add_element(0, ShapeKind::Ellipse, "B").unwrap();
        let is_bold = |d: &SlideDeck, id: u32| d.slides[0].elements.iter().find(|e| e.id == id).unwrap().bold;

        st.selected_els = vec![id1];
        st.apply_action(SlidesAction::ToggleBold, &ctx);
        assert!(is_bold(&st.deck, id1));

        // Format painter copies Bold from id1 -> id2.
        st.apply_action(SlidesAction::FormatPainter, &ctx);
        st.selected_els = vec![id2];
        st.apply_action(SlidesAction::FormatPainter, &ctx);
        assert!(is_bold(&st.deck, id2));

        // Group both shapes.
        st.selected_els = vec![id1, id2];
        st.apply_action(SlidesAction::Group, &ctx);
        let g1 = st.deck.slides[0].elements.iter().find(|e| e.id == id1).unwrap().group_id;
        let g2 = st.deck.slides[0].elements.iter().find(|e| e.id == id2).unwrap().group_id;
        assert_eq!(g1, g2);
        assert!(g1.is_some());

        // Bring id1 to front.
        st.selected_els = vec![id1];
        st.apply_action(SlidesAction::BringToFront, &ctx);
        assert_eq!(st.deck.slides[0].elements.last().unwrap().id, id1);

        // Duplicate creates one more element.
        st.apply_action(SlidesAction::Duplicate, &ctx);
        assert_eq!(st.deck.slides[0].elements.len(), base_count + 3);
    }
}
