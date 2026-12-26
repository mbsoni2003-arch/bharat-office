//! Sequential PowerPoint Ribbon **KeyTips** (`Alt` / `F10`, e.g. `Alt+H, I`, `Alt+N, X`,
//! `Alt+S, B`, `Alt+S, C`, `Alt+W, G`) for **Bharat Slides**.

use std::collections::HashSet;

use bharat_design::Palette;
use egui::{Align2, Color32, Context, CornerRadius, Event, FontId, Key, Modifiers, Stroke, Ui, Vec2};

use crate::slides_ribbon::{PPT_CORAL, SlidesTab};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlidesKtAction {
    Tab(SlidesTab),
    NewDeck,
    OpenDeck,
    SavePptx,
    ExportPdf,
    NewSlide,
    DuplicateSlide,
    DeleteSlide,
    InsertTextBox,
    InsertTable,
    InsertChart,
    InsertRect,
    InsertCircle,
    StartFromStart,
    StartFromCurrent,
    ToggleGridlines,
    ToggleNotes,
    ToggleSorter,
    AddComment,
    SpellCheck,
}

#[derive(Clone, Copy)]
enum Entry {
    Tab(SlidesTab),
    Continue,
    Finish(SlidesKtAction),
}

struct Spec {
    seq: &'static str,
    label: &'static str,
    entry: Entry,
}

const TABLE: &[Spec] = &[
    Spec { seq: "F", label: "File", entry: Entry::Continue },
    Spec { seq: "H", label: "Home", entry: Entry::Tab(SlidesTab::Home) },
    Spec { seq: "N", label: "Insert", entry: Entry::Tab(SlidesTab::Insert) },
    Spec { seq: "G", label: "Design", entry: Entry::Tab(SlidesTab::Design) },
    Spec { seq: "K", label: "Transitions", entry: Entry::Tab(SlidesTab::Transitions) },
    Spec { seq: "A", label: "Animations", entry: Entry::Tab(SlidesTab::Animations) },
    Spec { seq: "S", label: "Slide Show", entry: Entry::Tab(SlidesTab::SlideShow) },
    Spec { seq: "R", label: "Review", entry: Entry::Tab(SlidesTab::Review) },
    Spec { seq: "W", label: "View", entry: Entry::Tab(SlidesTab::View) },
    Spec { seq: "L", label: "Impress", entry: Entry::Tab(SlidesTab::Impress) },
    // File
    Spec { seq: "FN", label: "New Deck", entry: Entry::Finish(SlidesKtAction::NewDeck) },
    Spec { seq: "FO", label: "Open…", entry: Entry::Finish(SlidesKtAction::OpenDeck) },
    Spec { seq: "FS", label: "Save .pptx", entry: Entry::Finish(SlidesKtAction::SavePptx) },
    Spec { seq: "FP", label: "Export PDF", entry: Entry::Finish(SlidesKtAction::ExportPdf) },
    // Home
    Spec { seq: "HI", label: "New Slide", entry: Entry::Finish(SlidesKtAction::NewSlide) },
    Spec { seq: "HD", label: "Duplicate Slide", entry: Entry::Finish(SlidesKtAction::DuplicateSlide) },
    Spec { seq: "HX", label: "Delete Slide", entry: Entry::Finish(SlidesKtAction::DeleteSlide) },
    // Insert
    Spec { seq: "NX", label: "Text Box", entry: Entry::Finish(SlidesKtAction::InsertTextBox) },
    Spec { seq: "NT", label: "Table", entry: Entry::Finish(SlidesKtAction::InsertTable) },
    Spec { seq: "NC", label: "Chart", entry: Entry::Finish(SlidesKtAction::InsertChart) },
    Spec { seq: "NS", label: "Shape…", entry: Entry::Continue },
    Spec { seq: "NSR", label: "Rectangle", entry: Entry::Finish(SlidesKtAction::InsertRect) },
    Spec { seq: "NSO", label: "Oval", entry: Entry::Finish(SlidesKtAction::InsertCircle) },
    // Slide Show
    Spec { seq: "SB", label: "From Beginning (F5)", entry: Entry::Finish(SlidesKtAction::StartFromStart) },
    Spec { seq: "SC", label: "From Current (Shift+F5)", entry: Entry::Finish(SlidesKtAction::StartFromCurrent) },
    // Review
    Spec { seq: "RC", label: "New Comment", entry: Entry::Finish(SlidesKtAction::AddComment) },
    Spec { seq: "RS", label: "Spelling (F7)", entry: Entry::Finish(SlidesKtAction::SpellCheck) },
    // View
    Spec { seq: "WG", label: "Gridlines", entry: Entry::Finish(SlidesKtAction::ToggleGridlines) },
    Spec { seq: "WN", label: "Speaker Notes", entry: Entry::Finish(SlidesKtAction::ToggleNotes) },
    Spec { seq: "WI", label: "Slide Sorter", entry: Entry::Finish(SlidesKtAction::ToggleSorter) },
];

fn lookup(seq: &str) -> Option<Entry> {
    TABLE.iter().find(|s| s.seq == seq).map(|s| s.entry)
}

fn has_deeper(prefix: &str) -> bool {
    TABLE.iter().any(|s| s.seq.len() > prefix.len() && s.seq.starts_with(prefix))
}

fn next_hints(prefix: &str) -> Vec<(&'static str, &'static str)> {
    let plen = prefix.len();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for s in TABLE {
        if s.seq.len() == plen + 1 && s.seq.starts_with(prefix) {
            let k = &s.seq[plen..];
            if seen.insert(k) {
                out.push((k, s.label));
            }
        }
    }
    out
}

fn cmd_mod(m: Modifiers) -> bool {
    m.ctrl || m.command || m.mac_cmd
}

#[derive(Default)]
pub struct SlidesKeyTips {
    prefix: Option<String>,
    alt_armed: bool,
    held: Vec<Key>,
}

impl SlidesKeyTips {
    pub fn prefix(&self) -> Option<&str> {
        self.prefix.as_deref()
    }

    pub fn clear(&mut self) {
        self.prefix = None;
        self.alt_armed = false;
        self.held.clear();
    }

    fn toggle(&mut self) {
        self.prefix = if self.prefix.is_some() { None } else { Some(String::new()) };
        self.alt_armed = false;
    }

    pub fn process(&mut self, ctx: &Context, enabled: bool) -> Vec<SlidesKtAction> {
        if !enabled || !ctx.input(|i| i.focused) {
            self.clear();
            return Vec::new();
        }
        let events = ctx.input_mut(|i| std::mem::take(&mut i.events));
        let mut consumed = HashSet::new();
        let mut actions = Vec::new();

        for (idx, ev) in events.iter().enumerate() {
            let mut handled = false;
            match ev {
                Event::PointerButton { pressed: true, .. } | Event::WindowFocused(false) => self.clear(),
                Event::Key { key: Key::AltLeft | Key::AltRight, pressed, repeat, modifiers, .. }
                    if !cmd_mod(*modifiers) && !modifiers.shift =>
                {
                    if *pressed {
                        if !repeat {
                            self.alt_armed = true;
                        }
                        handled = true;
                    } else if self.alt_armed {
                        self.toggle();
                        handled = true;
                    }
                }
                Event::Key { key, pressed, repeat, modifiers, .. } => {
                    self.alt_armed = false;
                    let alt_letter = modifiers.alt
                        && !modifiers.shift
                        && !cmd_mod(*modifiers)
                        && key.name().len() == 1
                        && {
                            let next = format!("{}{}", self.prefix.as_deref().unwrap_or_default(), key.name().to_ascii_uppercase());
                            lookup(&next).is_some() || has_deeper(&next)
                        };
                    if alt_letter && *pressed && self.prefix.is_none() {
                        self.prefix = Some(String::new());
                    }
                    let alt_rel = !*pressed && self.held.contains(key);
                    if cmd_mod(*modifiers) || (modifiers.alt && !alt_letter && !alt_rel) {
                        self.clear();
                    } else if !pressed {
                        handled = self.held.contains(key);
                        self.held.retain(|h| h != key);
                    } else if *repeat && (self.prefix.is_some() || self.held.contains(key)) {
                        handled = true;
                    } else if *key == Key::F10 && modifiers.is_none() {
                        self.toggle();
                        handled = true;
                    } else if self.prefix.is_some() {
                        handled = true;
                        if *key == Key::Escape {
                            if let Some(p) = self.prefix.as_mut() {
                                if p.is_empty() { self.prefix = None; } else { p.pop(); }
                            }
                        } else if key.name().len() == 1 {
                            let next = format!("{}{}", self.prefix.as_deref().unwrap_or_default(), key.name().to_ascii_uppercase());
                            match lookup(&next) {
                                Some(Entry::Tab(tab)) => {
                                    self.prefix = has_deeper(&next).then_some(next);
                                    actions.push(SlidesKtAction::Tab(tab));
                                }
                                Some(Entry::Continue) => self.prefix = Some(next),
                                Some(Entry::Finish(act)) => {
                                    actions.push(act);
                                    self.prefix = None;
                                }
                                None if has_deeper(&next) => self.prefix = Some(next),
                                None => {}
                            }
                        }
                    }
                    if handled && *pressed && !self.held.contains(key) {
                        self.held.push(*key);
                    }
                }
                Event::Text(_) if self.prefix.is_some() => handled = true,
                _ => {}
            }
            if handled {
                consumed.insert(idx);
            }
        }
        ctx.input_mut(|i| {
            i.events = events.into_iter().enumerate().filter_map(|(i, e)| (!consumed.contains(&i)).then_some(e)).collect();
        });
        actions
    }
}

pub fn show_hint_bar(ui: &mut Ui, pal: &Palette, prefix: &str) {
    let hints = next_hints(prefix);
    let bg = if pal.is_dark { Color32::from_rgb(0x28, 0x1B, 0x18) } else { Color32::from_rgb(0xFE, 0xF2, 0xEE) };
    egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(0.8, PPT_CORAL))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                let crumb = if prefix.is_empty() {
                    "KeyTips: Alt".into()
                } else {
                    format!("Alt → {}", prefix.chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" → "))
                };
                ui.label(egui::RichText::new(crumb).size(10.5).strong().color(PPT_CORAL));
                for (k, lbl) in hints.into_iter().take(14) {
                    let (kr, _) = ui.allocate_exact_size(Vec2::new(14.0 + k.len() as f32 * 4.0, 14.0), egui::Sense::hover());
                    ui.painter().rect_filled(kr, CornerRadius::same(2), Color32::from_rgb(0x18, 0x18, 0x1B));
                    ui.painter().text(kr.center(), Align2::CENTER_CENTER, k, FontId::proportional(9.0), Color32::WHITE);
                    ui.label(egui::RichText::new(lbl).size(10.2).color(pal.ink));
                }
                ui.label(egui::RichText::new(" (Esc back)").size(9.6).color(pal.ink_muted));
            });
        });
}
