//! Authentic **Microsoft PowerPoint 2007** subfunction dialogs for **Bharat Slides**:
//! - **Set Up Slide Show** (`SlidesDialogKind::SetUpShow`)
//! - **Header and Footer** (`SlidesDialogKind::HeaderFooter`) — 2 tabs: *Slide* & *Notes and Handouts*
//! - **Format Background** (`SlidesDialogKind::FormatBackground`) — Solid fills + gradient presets
//! - **Page Setup / Slide Size** (`SlidesDialogKind::PageSetup`) — Presets, orientation & numbering
//! - **Effect Options** (`SlidesDialogKind::EffectOptions`) — Custom animation & transition timing
//! - **Action Settings / Hyperlink** (`SlidesDialogKind::ActionSettings`) — Click actions & URLs
//!
//! All dialogs honor the active [`bharat_design::Palette`] (light & dark themes), use PowerPoint
//! Coral (`#C43E1C`) accents, and mutate [`SlideDeck`] cleanly with zero `unsafe`.

use bharat_design::{Palette, section_header};
use bharat_slides::{AnimTrigger, AnimationKind, Slide, SlideDeck, SlideLayout, SlideSize, TransitionKind};
use egui::{
    Align2, Color32, ComboBox, CornerRadius, DragValue, FontId, Key, Pos2, Rect, RichText,
    ScrollArea, Sense, Slider, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

use crate::slides_ribbon::{PPT_CORAL, PPT_CORAL_DARK, PPT_CORAL_SOFT, parse_hex_color};

/// Which PowerPoint 2007 subfunction dialog is currently open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlidesDialogKind {
    #[default]
    None,
    SetUpShow,
    HeaderFooter,
    FormatBackground,
    PageSetup,
    EffectOptions,
    ActionSettings,
}

/// PowerPoint 2007 *Set Up Show → Show type* modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShowType {
    #[default]
    Speaker,
    IndividualWindow,
    Kiosk,
}

impl ShowType {
    pub fn label(self) -> &'static str {
        match self {
            ShowType::Speaker => "Presented by a speaker (full screen)",
            ShowType::IndividualWindow => "Browsed by an individual (window)",
            ShowType::Kiosk => "Browsed at a kiosk (full screen)",
        }
    }
}

/// Slide paper/aspect presets in *Page Setup*.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageSetupPreset {
    #[default]
    Widescreen16x9,
    Standard4x3,
    A4Paper,
    Letter,
}

impl PageSetupPreset {
    pub const ALL: [(PageSetupPreset, &'static str); 4] = [
        (PageSetupPreset::Widescreen16x9, "On-screen Show (16:9)"),
        (PageSetupPreset::Standard4x3, "On-screen Show (4:3)"),
        (PageSetupPreset::A4Paper, "A4 Paper (297 × 210 mm)"),
        (PageSetupPreset::Letter, "Letter Paper (10 × 7.5 in)"),
    ];

    /// `(width_in, height_in)` in landscape orientation.
    pub fn inches_landscape(self) -> (f32, f32) {
        match self {
            PageSetupPreset::Widescreen16x9 => (13.333, 7.5),
            PageSetupPreset::Standard4x3 => (10.0, 7.5),
            PageSetupPreset::A4Paper => (11.69, 8.27),
            PageSetupPreset::Letter => (10.0, 7.5),
        }
    }

    pub fn to_slide_size(self) -> SlideSize {
        match self {
            PageSetupPreset::Widescreen16x9 => SlideSize::Widescreen16x9,
            PageSetupPreset::Standard4x3 | PageSetupPreset::A4Paper | PageSetupPreset::Letter => {
                SlideSize::Standard4x3
            }
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PageSetupPreset::Widescreen16x9 => "Widescreen 16:9",
            PageSetupPreset::Standard4x3 => "Standard 4:3",
            PageSetupPreset::A4Paper => "A4 Paper",
            PageSetupPreset::Letter => "Letter",
        }
    }
}

/// *Action Settings → Hyperlink to* target kinds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionTarget {
    #[default]
    None,
    FirstSlide,
    PreviousSlide,
    NextSlide,
    LastSlide,
    SlideNumber,
    EndShow,
    Url,
}

impl ActionTarget {
    pub const HYPERLINK_CHOICES: [(ActionTarget, &'static str); 7] = [
        (ActionTarget::FirstSlide, "First Slide"),
        (ActionTarget::PreviousSlide, "Previous Slide"),
        (ActionTarget::NextSlide, "Next Slide"),
        (ActionTarget::LastSlide, "Last Slide"),
        (ActionTarget::SlideNumber, "Slide…"),
        (ActionTarget::EndShow, "End Show"),
        (ActionTarget::Url, "URL…"),
    ];

    fn code(self) -> &'static str {
        match self {
            ActionTarget::None => "none",
            ActionTarget::FirstSlide => "first_slide",
            ActionTarget::PreviousSlide => "previous_slide",
            ActionTarget::NextSlide => "next_slide",
            ActionTarget::LastSlide => "last_slide",
            ActionTarget::SlideNumber => "slide",
            ActionTarget::EndShow => "end_show",
            ActionTarget::Url => "url",
        }
    }
}

/// Named background gradient preset for *Format Background*.
#[derive(Clone, Copy, Debug)]
struct GradientPreset {
    name: &'static str,
    start_hex: &'static str,
    end_hex: &'static str,
    accent_hex: &'static str,
}

const GRADIENT_PRESETS: &[GradientPreset] = &[
    GradientPreset {
        name: "Executive Navy",
        start_hex: "#0B1F3A",
        end_hex: "#1E3A8A",
        accent_hex: "#38BDF8",
    },
    GradientPreset {
        name: "Bharat Sunset",
        start_hex: "#FFF7ED",
        end_hex: "#FED7AA",
        accent_hex: "#C43E1C",
    },
    GradientPreset {
        name: "Emerald Horizon",
        start_hex: "#ECFDF5",
        end_hex: "#A7F3D0",
        accent_hex: "#059669",
    },
    GradientPreset {
        name: "Minimal Slate",
        start_hex: "#F8FAFC",
        end_hex: "#E2E8F0",
        accent_hex: "#334155",
    },
    GradientPreset {
        name: "Midnight Coral",
        start_hex: "#111827",
        end_hex: "#1F2937",
        accent_hex: "#F97316",
    },
    GradientPreset {
        name: "Royal Saffron",
        start_hex: "#7C2D12",
        end_hex: "#C2410C",
        accent_hex: "#FDE047",
    },
];

const SOLID_SWATCHES: &[(&str, &str)] = &[
    ("#FFFFFF", "Pure White"),
    ("#FFFDF9", "Warm Ivory"),
    ("#F8FAFC", "Soft Mist"),
    ("#E2E8F0", "Cool Gray"),
    ("#334155", "Slate"),
    ("#111827", "Obsidian"),
    ("#0B2561", "Ashoka Navy"),
    ("#1E3A8A", "Royal Blue"),
    ("#FF9933", "Saffron"),
    ("#C43E1C", "PPT Coral"),
    ("#138808", "India Green"),
    ("#581C87", "Deep Plum"),
];

const PEN_COLORS: &[(&str, &str)] = &[
    ("#DC2626", "Red"),
    ("#C43E1C", "Coral"),
    ("#2563EB", "Blue"),
    ("#16A34A", "Green"),
    ("#CA8A04", "Gold"),
    ("#0F172A", "Black"),
    ("#FFFFFF", "White"),
];

const DATE_FORMAT_COUNT: usize = 4;

/// Format the real IST system date using the selected Header & Footer date format index.
fn format_system_date(idx: usize) -> String {
    let (d, m, y) = crate::current_ymd();
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun",
        "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mon = MONTHS.get((m.saturating_sub(1)) as usize).copied().unwrap_or("Jan");
    match idx {
        1 => format!("{y:04}-{m:02}-{d:02}"),
        2 => format!("{mon} {y}"),
        3 => format!("{d:02}/{m:02}/{y:04}"),
        _ => format!("{d:02} {mon} {y}"),
    }
}

/// Persistent state for all **Bharat Slides** PowerPoint 2007 subfunction dialogs.
#[derive(Clone, Debug)]
pub struct SlidesDialogState {
    pub open: SlidesDialogKind,

    // Set Up Slide Show
    pub show_type: ShowType,
    pub loop_until_esc: bool,
    pub without_narration: bool,
    pub without_animation: bool,
    pub show_all_slides: bool,
    pub slide_from: usize,
    pub slide_to: usize,
    pub use_timings: bool,
    pub pen_color_hex: String,

    // Header and Footer
    pub hf_tab: u8, // 0 = Slide, 1 = Notes and Handouts
    pub hf_show_date: bool,
    pub hf_date_auto: bool,
    pub hf_date_format_idx: usize,
    pub hf_date_fixed: String,
    pub hf_show_slide_number: bool,
    pub hf_show_footer: bool,
    pub hf_footer_text: String,
    pub hf_dont_show_on_title: bool,
    // Notes and Handouts tab
    pub hf_notes_show_date: bool,
    pub hf_notes_date_auto: bool,
    pub hf_notes_date_fixed: String,
    pub hf_notes_show_header: bool,
    pub hf_notes_header_text: String,
    pub hf_notes_show_page_num: bool,
    pub hf_notes_show_footer: bool,
    pub hf_notes_footer_text: String,

    // Format Background
    pub bg_fill_mode: u8, // 0 = Solid fill, 1 = Gradient preset
    pub bg_hex_draft: String,
    pub bg_accent_draft: String,
    pub bg_gradient_idx: usize,

    // Page Setup / Slide Size
    pub page_preset: PageSetupPreset,
    pub page_landscape: bool,
    pub page_number_from: usize,

    // Effect Options (Custom Animation & Transition)
    pub eff_anim_kind: AnimationKind,
    pub eff_anim_trigger: AnimTrigger,
    pub eff_anim_duration_ms: u32,
    pub eff_anim_delay_ms: u32,
    pub eff_transition: TransitionKind,
    pub eff_transition_ms: u32,
    pub eff_auto_advance: bool,
    pub eff_auto_advance_secs: f32,

    // Action Settings / Hyperlink
    pub action_enabled: bool,
    pub action_target: ActionTarget,
    pub action_slide_num: usize,
    pub action_url: String,
    pub action_highlight_click: bool,
}

impl Default for SlidesDialogState {
    fn default() -> Self {
        Self {
            open: SlidesDialogKind::None,
            show_type: ShowType::Speaker,
            loop_until_esc: false,
            without_narration: false,
            without_animation: false,
            show_all_slides: true,
            slide_from: 1,
            slide_to: 1,
            use_timings: true,
            pen_color_hex: "#DC2626".into(),

            hf_tab: 0,
            hf_show_date: false,
            hf_date_auto: true,
            hf_date_format_idx: 0,
            hf_date_fixed: String::new(),
            hf_show_slide_number: true,
            hf_show_footer: false,
            hf_footer_text: String::new(),
            hf_dont_show_on_title: true,
            hf_notes_show_date: true,
            hf_notes_date_auto: true,
            hf_notes_date_fixed: String::new(),
            hf_notes_show_header: false,
            hf_notes_header_text: String::new(),
            hf_notes_show_page_num: true,
            hf_notes_show_footer: false,
            hf_notes_footer_text: String::new(),

            bg_fill_mode: 0,
            bg_hex_draft: "#FFFFFF".into(),
            bg_accent_draft: "#C43E1C".into(),
            bg_gradient_idx: 0,

            page_preset: PageSetupPreset::Widescreen16x9,
            page_landscape: true,
            page_number_from: 1,

            eff_anim_kind: AnimationKind::FadeIn,
            eff_anim_trigger: AnimTrigger::OnClick,
            eff_anim_duration_ms: 450,
            eff_anim_delay_ms: 0,
            eff_transition: TransitionKind::Fade,
            eff_transition_ms: 400,
            eff_auto_advance: false,
            eff_auto_advance_secs: 5.0,

            action_enabled: false,
            action_target: ActionTarget::NextSlide,
            action_slide_num: 1,
            action_url: "https://".into(),
            action_highlight_click: true,
        }
    }
}

impl SlidesDialogState {
    /// Open `kind` and seed its draft fields from the active slide, deck, and selected element.
    pub fn open_dialog(&mut self, kind: SlidesDialogKind, deck: &SlideDeck, selected_el: Option<u32>) {
        self.open = kind;
        let slide_count = deck.slides.len().max(1);
        match kind {
            SlidesDialogKind::None => {}
            SlidesDialogKind::SetUpShow => {
                self.slide_from = self.slide_from.clamp(1, slide_count);
                if self.slide_to < self.slide_from || self.slide_to > slide_count {
                    self.slide_to = slide_count;
                }
            }
            SlidesDialogKind::HeaderFooter => {
                if self.hf_footer_text.is_empty() && !deck.master_footer.is_empty() {
                    self.hf_footer_text = deck.master_footer.clone();
                    self.hf_show_footer = true;
                }
            }
            SlidesDialogKind::FormatBackground => {
                if let Some(slide) = deck.slides.get(deck.active_slide) {
                    self.bg_hex_draft = slide.bg_hex.clone();
                    self.bg_accent_draft = slide.accent_hex.clone();
                    if let Some(ref end_hex) = slide.bg_gradient_end_hex {
                        if let Some(i) = GRADIENT_PRESETS.iter().position(|gp| {
                            gp.start_hex.eq_ignore_ascii_case(&slide.bg_hex)
                                && gp.end_hex.eq_ignore_ascii_case(end_hex)
                        }) {
                            self.bg_gradient_idx = i;
                            self.bg_fill_mode = 1;
                        } else {
                            self.bg_fill_mode = 0;
                        }
                    } else {
                        self.bg_fill_mode = 0;
                    }
                } else {
                    self.bg_hex_draft = deck.bg_hex.clone();
                    self.bg_accent_draft = deck.accent_hex.clone();
                    self.bg_fill_mode = 0;
                }
            }
            SlidesDialogKind::PageSetup => {
                self.page_preset = match deck.slide_size {
                    SlideSize::Widescreen16x9 => PageSetupPreset::Widescreen16x9,
                    SlideSize::Standard4x3 => {
                        if matches!(self.page_preset, PageSetupPreset::A4Paper | PageSetupPreset::Letter) {
                            self.page_preset
                        } else {
                            PageSetupPreset::Standard4x3
                        }
                    }
                };
            }
            SlidesDialogKind::EffectOptions => {
                if let Some(slide) = deck.slides.get(deck.active_slide) {
                    self.eff_transition = slide.transition;
                    self.eff_transition_ms = slide.transition_ms.clamp(100, 3000);
                    if let Some(ms) = slide.auto_advance_ms {
                        self.eff_auto_advance = true;
                        self.eff_auto_advance_secs = (ms as f32 / 1000.0).clamp(0.5, 120.0);
                    } else {
                        self.eff_auto_advance = false;
                    }
                    if let Some(eid) = selected_el
                        && let Some(el) = slide.elements.iter().find(|e| e.id == eid)
                    {
                        self.eff_anim_kind = el.animation;
                        self.eff_anim_trigger = el.anim_trigger;
                        self.eff_anim_duration_ms = el.anim_duration_ms.clamp(100, 3000);
                        self.eff_anim_delay_ms = el.anim_delay_ms.clamp(0, 3000);
                    }
                }
            }
            SlidesDialogKind::ActionSettings => {
                self.action_slide_num = self.action_slide_num.clamp(1, slide_count);
                if let Some(slide) = deck.slides.get(deck.active_slide) {
                    self.load_action_from_notes(&slide.notes, selected_el);
                }
            }
        }
    }

    fn load_action_from_notes(&mut self, notes: &str, selected_el: Option<u32>) {
        let prefix = action_tag_prefix(selected_el);
        for line in notes.lines() {
            if let Some(rest) = line.trim().strip_prefix(&prefix) {
                self.action_enabled = true;
                self.action_highlight_click = rest.contains("highlight=true");
                let target_part = rest
                    .split_whitespace()
                    .find(|tok| tok.starts_with("to="))
                    .and_then(|tok| tok.strip_prefix("to="))
                    .unwrap_or("next_slide");
                if let Some(n) = target_part.strip_prefix("slide:") {
                    self.action_target = ActionTarget::SlideNumber;
                    self.action_slide_num = n.parse::<usize>().unwrap_or(1).max(1);
                } else if let Some(url) = target_part.strip_prefix("url:") {
                    self.action_target = ActionTarget::Url;
                    self.action_url = url.to_string();
                } else {
                    self.action_target = match target_part {
                        "first_slide" => ActionTarget::FirstSlide,
                        "previous_slide" => ActionTarget::PreviousSlide,
                        "next_slide" => ActionTarget::NextSlide,
                        "last_slide" => ActionTarget::LastSlide,
                        "end_show" => ActionTarget::EndShow,
                        _ => ActionTarget::NextSlide,
                    };
                }
                return;
            }
        }
        self.action_enabled = false;
    }
}

/// Outcome returned every frame by [`show_slides_dialog`].
#[derive(Clone, Debug, Default)]
pub struct SlidesDialogResult {
    pub dirty: bool,
    pub status: Option<String>,
    pub start_show: bool,
}

/// Render whichever **Bharat Slides** PowerPoint 2007 dialog is open in `st.open`.
pub fn show_slides_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    deck: &mut SlideDeck,
    selected_el: Option<u32>,
    st: &mut SlidesDialogState,
) -> SlidesDialogResult {
    let mut res = SlidesDialogResult::default();
    if st.open == SlidesDialogKind::None {
        return res;
    }
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        st.open = SlidesDialogKind::None;
        return res;
    }

    match st.open {
        SlidesDialogKind::None => {}
        SlidesDialogKind::SetUpShow => show_setup_show_dialog(ctx, pal, deck, st, &mut res),
        SlidesDialogKind::HeaderFooter => show_header_footer_dialog(ctx, pal, deck, st, &mut res),
        SlidesDialogKind::FormatBackground => show_format_bg_dialog(ctx, pal, deck, st, &mut res),
        SlidesDialogKind::PageSetup => show_page_setup_dialog(ctx, pal, deck, st, &mut res),
        SlidesDialogKind::EffectOptions => show_effect_options_dialog(ctx, pal, deck, selected_el, st, &mut res),
        SlidesDialogKind::ActionSettings => show_action_settings_dialog(ctx, pal, deck, selected_el, st, &mut res),
    }
    res
}

// ---------------------------------------------------------------------------
// Shared chrome helpers (Palette-aware, PPT Coral accents)
// ---------------------------------------------------------------------------

fn dialog_frame(pal: &Palette) -> egui::Frame {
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

fn coral_button(ui: &mut Ui, label: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new((label.len() as f32 * 6.8 + 26.0).max(78.0), 27.0),
        Sense::click(),
    );
    let fill = if resp.hovered() { PPT_CORAL_DARK } else { PPT_CORAL };
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.5),
        Color32::WHITE,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn sub_card(ui: &mut Ui, pal: &Palette, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(pal.card_alt)
        .stroke(Stroke::new(0.8, pal.divider))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(title).size(11.0).strong().color(pal.ink));
            ui.add_space(4.0);
            body(ui);
        });
}

fn dialog_header(ui: &mut Ui, pal: &Palette, title: &str, subtitle: &str) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        section_header(ui, title, subtitle, pal);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("✕").on_hover_text("Close (Esc)").clicked() {
                close = true;
            }
        });
    });
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(4.0);
    close
}

fn is_valid_hex(hex: &str) -> bool {
    let h = hex.trim().trim_start_matches('#');
    h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit())
}

fn normalize_hex(hex: &str, fallback: &str) -> String {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()) {
        format!("#{}", h.to_ascii_uppercase())
    } else {
        fallback.to_string()
    }
}

fn is_dark_color(c: Color32) -> bool {
    0.2126 * f32::from(c.r()) + 0.7152 * f32::from(c.g()) + 0.0722 * f32::from(c.b()) < 128.0
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

// ---------------------------------------------------------------------------
// 1. Set Up Slide Show (PowerPoint 2007)
// ---------------------------------------------------------------------------

fn show_setup_show_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    deck: &mut SlideDeck,
    st: &mut SlidesDialogState,
    res: &mut SlidesDialogResult,
) {
    let slide_count = deck.slides.len().max(1);
    st.slide_from = st.slide_from.clamp(1, slide_count);
    st.slide_to = st.slide_to.clamp(st.slide_from, slide_count);

    let mut close = false;
    egui::Window::new("Set Up Show")
        .id(egui::Id::unique("bo-slides-dlg-setup-show"))
        .collapsible(false)
        .resizable(false)
        .default_width(540.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            if dialog_header(
                ui,
                pal,
                "Set Up Slide Show",
                "Delivery mode, looping, slide range, advance timings & pen color",
            ) {
                close = true;
            }

            ui.columns(2, |cols| {
                sub_card(&mut cols[0], pal, "Show type", |ui| {
                    for mode in [ShowType::Speaker, ShowType::IndividualWindow, ShowType::Kiosk] {
                        if ui.radio_value(&mut st.show_type, mode, mode.label()).clicked()
                            && mode == ShowType::Kiosk
                        {
                            st.loop_until_esc = true;
                        }
                    }
                });
                cols[0].add_space(6.0);
                sub_card(&mut cols[0], pal, "Show options", |ui| {
                    let is_kiosk = st.show_type == ShowType::Kiosk;
                    let mut loop_val = if is_kiosk { true } else { st.loop_until_esc };
                    ui.add_enabled_ui(!is_kiosk, |ui| {
                        if ui.checkbox(&mut loop_val, "Loop continuously until 'Esc'").changed() {
                            st.loop_until_esc = loop_val;
                        }
                    });
                    ui.checkbox(&mut st.without_narration, "Show without narration");
                    ui.checkbox(&mut st.without_animation, "Show without animation");
                    ui.add_space(4.0);
                    ui.label(RichText::new("Pen color:").size(10.8).color(pal.ink_muted));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                        for (hex, name) in PEN_COLORS {
                            let c = parse_hex_color(hex, Color32::RED);
                            let active = st.pen_color_hex.eq_ignore_ascii_case(hex);
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                            ui.painter().circle_filled(r.center(), 8.0, c);
                            ui.painter().circle_stroke(
                                r.center(),
                                if active { 9.5 } else { 8.0 },
                                Stroke::new(
                                    if active { 2.0 } else { 0.8 },
                                    if active { PPT_CORAL } else { pal.border },
                                ),
                            );
                            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(*name).clicked() {
                                st.pen_color_hex = (*hex).to_string();
                            }
                        }
                    });
                });

                sub_card(&mut cols[1], pal, "Show slides", |ui| {
                    ui.radio_value(&mut st.show_all_slides, true, format!("All ({slide_count} slides)"));
                    ui.radio_value(&mut st.show_all_slides, false, "From:");
                    ui.add_enabled_ui(!st.show_all_slides, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(DragValue::new(&mut st.slide_from).range(1..=slide_count));
                            ui.label("to:");
                            ui.add(DragValue::new(&mut st.slide_to).range(st.slide_from..=slide_count));
                        });
                    });
                });
                cols[1].add_space(6.0);
                sub_card(&mut cols[1], pal, "Advance slides", |ui| {
                    ui.radio_value(&mut st.use_timings, false, "Manually");
                    ui.radio_value(&mut st.use_timings, true, "Using timings, if present");
                    let total_ms = deck.total_rehearse_ms();
                    ui.add_space(2.0);
                    let hint = if total_ms > 0 {
                        let s = total_ms / 1000;
                        format!("Rehearsed total: {:02}:{:02}", s / 60, s % 60)
                    } else {
                        "No rehearsed timings recorded yet".into()
                    };
                    ui.label(RichText::new(hint).size(10.0).color(pal.ink_muted));
                });
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if coral_button(ui, "OK") {
                        let range = if st.show_all_slides {
                            "All".to_string()
                        } else {
                            format!("{}–{}", st.slide_from, st.slide_to)
                        };
                        res.status = Some(format!(
                            "Slide Show configured: {} · Slides {range} · {}",
                            st.show_type.label(),
                            if st.use_timings { "Using timings" } else { "Manual" }
                        ));
                        close = true;
                    }
                    if ui.button("Start Show").clicked() {
                        res.start_show = true;
                        res.status = Some("Starting Slide Show with configured settings…".into());
                        close = true;
                    }
                });
            });
        });

    if close {
        st.open = SlidesDialogKind::None;
    }
}

// ---------------------------------------------------------------------------
// 2. Header and Footer (2 tabs: Slide / Notes and Handouts)
// ---------------------------------------------------------------------------

/// Build the combined slide footer line from the current *Header and Footer* state.
pub fn format_slide_footer_text(st: &SlidesDialogState, slide_num: usize) -> String {
    let mut parts = Vec::new();
    if st.hf_show_date {
        let date = if st.hf_date_auto {
            format_system_date(st.hf_date_format_idx)
        } else {
            st.hf_date_fixed.trim().to_string()
        };
        if !date.is_empty() {
            parts.push(date);
        }
    }
    if st.hf_show_footer && !st.hf_footer_text.trim().is_empty() {
        parts.push(st.hf_footer_text.trim().to_string());
    }
    if st.hf_show_slide_number {
        parts.push(format!("{slide_num}"));
    }
    parts.join("  ·  ")
}

/// Apply the *Slide* tab Header & Footer settings to either the active slide or all slides.
pub fn apply_slide_header_footer(deck: &mut SlideDeck, st: &SlidesDialogState, apply_all: bool) -> String {
    if apply_all {
        let master_label = if st.hf_show_footer {
            st.hf_footer_text.trim().to_string()
        } else {
            String::new()
        };
        // Update only the deck master footer — do NOT overwrite per-slide custom backgrounds/accents.
        deck.master_footer = master_label;
    }

    let indices: Vec<usize> = if apply_all {
        (0..deck.slides.len()).collect()
    } else if deck.active_slide < deck.slides.len() {
        vec![deck.active_slide]
    } else {
        Vec::new()
    };

    let mut updated = 0usize;
    let mut skipped_title = 0usize;
    for idx in indices {
        let is_title = deck.slides[idx].layout == SlideLayout::Title;
        let skip = st.hf_dont_show_on_title && is_title;
        let footer_text = if skip {
            skipped_title += 1;
            String::new()
        } else {
            format_slide_footer_text(st, st.page_number_from.saturating_add(idx))
        };

        // Remove only previously stamped Header & Footer elements (never delete user-created small textboxes).
        deck.slides[idx].elements.retain(|el| !el.is_footer);

        if !footer_text.is_empty() {
            let id = deck.alloc_id();
            let dark = is_dark_color(parse_hex_color(&deck.slides[idx].bg_hex, Color32::WHITE));
            let mut el = bharat_slides::SlideElement::new(
                id,
                bharat_slides::ShapeKind::TextBox,
                0.06,
                0.92,
                0.88,
                0.055,
                footer_text,
            );
            el.font_size = 9.5;
            el.align = bharat_slides::TextAlign::Center;
            el.text_color_hex = Some(if dark { "#94A3B8" } else { "#64748B" }.into());
            el.is_footer = true;
            deck.slides[idx].elements.push(el);
            updated += 1;
        }
    }

    if apply_all {
        if skipped_title > 0 {
            format!("Header & Footer applied to {updated} slide(s) ({skipped_title} title slide skipped)")
        } else {
            format!("Header & Footer applied to all {updated} slide(s)")
        }
    } else if skipped_title > 0 {
        "Skipped title slide (\"Don't show on title slide\" is enabled)".into()
    } else {
        "Header & Footer applied to current slide".into()
    }
}

fn apply_notes_header_footer(deck: &mut SlideDeck, st: &SlidesDialogState, apply_all: bool) -> String {
    let mut parts = Vec::new();
    if st.hf_notes_show_header && !st.hf_notes_header_text.trim().is_empty() {
        parts.push(format!("Header: {}", st.hf_notes_header_text.trim()));
    }
    if st.hf_notes_show_date {
        let d = if st.hf_notes_date_auto {
            format_system_date(st.hf_date_format_idx)
        } else {
            st.hf_notes_date_fixed.trim().to_string()
        };
        if !d.is_empty() {
            parts.push(format!("Date: {d}"));
        }
    }
    if st.hf_notes_show_footer && !st.hf_notes_footer_text.trim().is_empty() {
        parts.push(format!("Footer: {}", st.hf_notes_footer_text.trim()));
    }
    if st.hf_notes_show_page_num {
        parts.push("Page #".to_string());
    }
    let tag = if parts.is_empty() {
        String::new()
    } else {
        format!("[Notes H/F] {}", parts.join(" | "))
    };

    let indices: Vec<usize> = if apply_all {
        (0..deck.slides.len()).collect()
    } else if deck.active_slide < deck.slides.len() {
        vec![deck.active_slide]
    } else {
        Vec::new()
    };
    for idx in indices {
        let kept: Vec<&str> = deck.slides[idx]
            .notes
            .lines()
            .filter(|l| !l.trim_start().starts_with("[Notes H/F]"))
            .collect();
        let mut next = kept.join("\n").trim_end().to_string();
        if !tag.is_empty() {
            if !next.is_empty() {
                next.push('\n');
            }
            next.push_str(&tag);
        }
        deck.slides[idx].notes = next;
    }

    if apply_all {
        "Notes & Handouts header/footer updated on all slides".into()
    } else {
        "Notes & Handouts header/footer updated on current slide".into()
    }
}

fn draw_hf_preview(ui: &mut Ui, pal: &Palette, deck: &SlideDeck, st: &SlidesDialogState) {
    let slide = deck.slides.get(deck.active_slide);
    let bg = slide
        .map(|s| parse_hex_color(&s.bg_hex, Color32::WHITE))
        .unwrap_or(Color32::WHITE);
    let accent = slide
        .map(|s| parse_hex_color(&s.accent_hex, PPT_CORAL))
        .unwrap_or(PPT_CORAL);

    ui.vertical(|ui| {
        ui.label(RichText::new("Preview").size(10.8).strong().color(pal.ink_muted));
        ui.add_space(4.0);
        let size = if st.hf_tab == 0 {
            Vec2::new(152.0, 96.0)
        } else {
            Vec2::new(112.0, 148.0)
        };
        let (card, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter();
        p.rect_filled(card, CornerRadius::same(4), bg);
        p.rect_stroke(card, CornerRadius::same(4), Stroke::new(1.0, pal.border), StrokeKind::Inside);

        let muted = if is_dark_color(bg) {
            Color32::from_rgba_unmultiplied(226, 232, 240, 110)
        } else {
            Color32::from_rgba_unmultiplied(100, 116, 139, 100)
        };
        let zone_on = PPT_CORAL;
        let zone_off = Color32::from_rgba_unmultiplied(148, 163, 184, 70);

        if st.hf_tab == 0 {
            p.rect_filled(
                Rect::from_min_size(card.min, Vec2::new(card.width(), 5.0)),
                CornerRadius::same(2),
                accent,
            );
            p.rect_filled(
                Rect::from_min_size(card.min + Vec2::new(16.0, 18.0), Vec2::new(card.width() - 32.0, 10.0)),
                CornerRadius::same(2),
                muted,
            );
            p.rect_filled(
                Rect::from_min_size(card.min + Vec2::new(16.0, 36.0), Vec2::new(card.width() - 48.0, 34.0)),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(muted.r(), muted.g(), muted.b(), 55),
            );
            let y = card.max.y - 13.0;
            let zones = [
                (Rect::from_min_size(Pos2::new(card.min.x + 8.0, y), Vec2::new(36.0, 7.0)), st.hf_show_date),
                (Rect::from_min_size(Pos2::new(card.center().x - 24.0, y), Vec2::new(48.0, 7.0)), st.hf_show_footer),
                (Rect::from_min_size(Pos2::new(card.max.x - 24.0, y), Vec2::new(16.0, 7.0)), st.hf_show_slide_number),
            ];
            for (zr, on) in zones {
                p.rect_filled(zr, CornerRadius::same(1), if on { zone_on } else { zone_off });
            }
        } else {
            // Portrait handout page with header, date, slide wireframe, footer & page number
            let top_y = card.min.y + 8.0;
            let bot_y = card.max.y - 14.0;
            let zones = [
                (Rect::from_min_size(Pos2::new(card.min.x + 8.0, top_y), Vec2::new(38.0, 6.0)), st.hf_notes_show_header),
                (Rect::from_min_size(Pos2::new(card.max.x - 42.0, top_y), Vec2::new(34.0, 6.0)), st.hf_notes_show_date),
                (Rect::from_min_size(Pos2::new(card.min.x + 8.0, bot_y), Vec2::new(42.0, 6.0)), st.hf_notes_show_footer),
                (Rect::from_min_size(Pos2::new(card.max.x - 24.0, bot_y), Vec2::new(16.0, 6.0)), st.hf_notes_show_page_num),
            ];
            for (zr, on) in zones {
                p.rect_filled(zr, CornerRadius::same(1), if on { zone_on } else { zone_off });
            }
            let thumb = Rect::from_min_size(Pos2::new(card.min.x + 14.0, card.min.y + 24.0), Vec2::new(card.width() - 28.0, 52.0));
            p.rect_stroke(thumb, CornerRadius::same(2), Stroke::new(0.8, muted), StrokeKind::Inside);
            for line in 0..4 {
                let ly = thumb.max.y + 12.0 + line as f32 * 10.0;
                p.line_segment(
                    [Pos2::new(card.min.x + 14.0, ly), Pos2::new(card.max.x - 14.0, ly)],
                    Stroke::new(1.0, muted),
                );
            }
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new("Highlighted bars show active zones")
                .size(9.5)
                .color(pal.ink_muted),
        );
    });
}

fn show_header_footer_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    deck: &mut SlideDeck,
    st: &mut SlidesDialogState,
    res: &mut SlidesDialogResult,
) {
    let mut close = false;
    egui::Window::new("Header and Footer")
        .id(egui::Id::unique("bo-slides-dlg-header-footer"))
        .collapsible(false)
        .resizable(false)
        .default_width(540.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            if dialog_header(
                ui,
                pal,
                "Header and Footer",
                "Include date, slide numbers, headers, and footers with live preview",
            ) {
                close = true;
            }

            ui.horizontal(|ui| {
                ui.selectable_value(&mut st.hf_tab, 0, "Slide");
                ui.selectable_value(&mut st.hf_tab, 1, "Notes and Handouts");
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(330.0);
                    if st.hf_tab == 0 {
                        sub_card(ui, pal, "Include on slide", |ui| {
                            ui.checkbox(&mut st.hf_show_date, "Date and time");
                            ui.add_enabled_ui(st.hf_show_date, |ui| {
                                ui.indent("hf-date-opts", |ui| {
                                    ui.radio_value(&mut st.hf_date_auto, true, "Update automatically:");
                                    ui.add_enabled_ui(st.hf_date_auto, |ui| {
                                        let cur = format_system_date(st.hf_date_format_idx);
                                        ComboBox::from_id_salt("bo-hf-date-fmt")
                                            .selected_text(cur)
                                            .width(190.0)
                                            .show_ui(ui, |ui| {
                                                for i in 0..DATE_FORMAT_COUNT {
                                                    ui.selectable_value(&mut st.hf_date_format_idx, i, format_system_date(i));
                                                }
                                            });
                                    });
                                    ui.radio_value(&mut st.hf_date_auto, false, "Fixed:");
                                    ui.add_enabled_ui(!st.hf_date_auto, |ui| {
                                        ui.add(
                                            TextEdit::singleline(&mut st.hf_date_fixed)
                                                .desired_width(210.0)
                                                .hint_text("e.g. Q4 FY26 Review"),
                                        );
                                    });
                                });
                            });
                            ui.add_space(4.0);
                            ui.checkbox(&mut st.hf_show_slide_number, "Slide number");
                            ui.checkbox(&mut st.hf_show_footer, "Footer");
                            ui.add_enabled_ui(st.hf_show_footer, |ui| {
                                ui.indent("hf-footer-txt", |ui| {
                                    ui.add(
                                        TextEdit::singleline(&mut st.hf_footer_text)
                                            .desired_width(240.0)
                                            .hint_text("e.g. Confidential — Bharat Office"),
                                    );
                                });
                            });
                            ui.add_space(4.0);
                            ui.checkbox(&mut st.hf_dont_show_on_title, "Don't show on title slide");
                        });
                    } else {
                        sub_card(ui, pal, "Include on page (Notes & Handouts)", |ui| {
                            ui.checkbox(&mut st.hf_notes_show_date, "Date and time");
                            ui.add_enabled_ui(st.hf_notes_show_date, |ui| {
                                ui.indent("hf-notes-date", |ui| {
                                    ui.radio_value(&mut st.hf_notes_date_auto, true, "Update automatically");
                                    ui.radio_value(&mut st.hf_notes_date_auto, false, "Fixed:");
                                    ui.add_enabled_ui(!st.hf_notes_date_auto, |ui| {
                                        ui.add(
                                            TextEdit::singleline(&mut st.hf_notes_date_fixed)
                                                .desired_width(210.0)
                                                .hint_text("e.g. Handout Copy"),
                                        );
                                    });
                                });
                            });
                            ui.checkbox(&mut st.hf_notes_show_header, "Header");
                            ui.add_enabled_ui(st.hf_notes_show_header, |ui| {
                                ui.indent("hf-notes-hdr", |ui| {
                                    ui.add(
                                        TextEdit::singleline(&mut st.hf_notes_header_text)
                                            .desired_width(240.0)
                                            .hint_text("e.g. Board Deck — Internal"),
                                    );
                                });
                            });
                            ui.checkbox(&mut st.hf_notes_show_page_num, "Page number");
                            ui.checkbox(&mut st.hf_notes_show_footer, "Footer");
                            ui.add_enabled_ui(st.hf_notes_show_footer, |ui| {
                                ui.indent("hf-notes-ftr", |ui| {
                                    ui.add(
                                        TextEdit::singleline(&mut st.hf_notes_footer_text)
                                            .desired_width(240.0)
                                            .hint_text("e.g. © 2026 Bharat Office"),
                                    );
                                });
                            });
                        });
                    }
                });
                ui.add_space(12.0);
                draw_hf_preview(ui, pal, deck, st);
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if coral_button(ui, "Apply to All") {
                        let msg = if st.hf_tab == 0 {
                            apply_slide_header_footer(deck, st, true)
                        } else {
                            apply_notes_header_footer(deck, st, true)
                        };
                        res.dirty = true;
                        res.status = Some(msg);
                        close = true;
                    }
                    if ui.button("Apply").clicked() {
                        let msg = if st.hf_tab == 0 {
                            apply_slide_header_footer(deck, st, false)
                        } else {
                            apply_notes_header_footer(deck, st, false)
                        };
                        res.dirty = true;
                        res.status = Some(msg);
                        close = true;
                    }
                });
            });
        });

    if close {
        st.open = SlidesDialogKind::None;
    }
}

// ---------------------------------------------------------------------------
// 3. Format Background
// ---------------------------------------------------------------------------

/// Apply background styling (hex + optional gradient end + optional accent) to either the active slide or all slides.
pub fn apply_background_with_gradient(
    deck: &mut SlideDeck,
    bg_hex: &str,
    end_hex: Option<&str>,
    accent_hex: Option<&str>,
    apply_all: bool,
) -> String {
    let norm_bg = normalize_hex(bg_hex, "#FFFFFF");
    let norm_end = end_hex.map(|e| normalize_hex(e, &norm_bg));
    let norm_ac = accent_hex.map(|a| normalize_hex(a, &deck.accent_hex));
    if apply_all {
        let ac = norm_ac.unwrap_or_else(|| deck.accent_hex.clone());
        deck.bg_hex = norm_bg.clone();
        deck.accent_hex = ac.clone();
        for s in &mut deck.slides {
            s.bg_hex = norm_bg.clone();
            s.bg_gradient_end_hex = norm_end.clone();
            s.accent_hex = ac.clone();
        }
        if let Some(ref e) = norm_end {
            format!("Applied gradient {norm_bg} → {e} to all {} slide(s)", deck.slides.len())
        } else {
            format!("Applied background {norm_bg} to all {} slide(s)", deck.slides.len())
        }
    } else if let Some(slide) = deck.slides.get_mut(deck.active_slide) {
        slide.bg_hex = norm_bg.clone();
        slide.bg_gradient_end_hex = norm_end.clone();
        if let Some(ac) = norm_ac {
            slide.accent_hex = ac;
        }
        if let Some(ref e) = norm_end {
            format!("Applied gradient {norm_bg} → {e} to slide {}", deck.active_slide + 1)
        } else {
            format!("Applied background {norm_bg} to slide {}", deck.active_slide + 1)
        }
    } else {
        "No active slide".into()
    }
}

/// Apply solid background styling (hex + optional accent) to either the active slide or all slides.
pub fn apply_background(
    deck: &mut SlideDeck,
    bg_hex: &str,
    accent_hex: Option<&str>,
    apply_all: bool,
) -> String {
    apply_background_with_gradient(deck, bg_hex, None, accent_hex, apply_all)
}

fn paint_bg_preview_card(
    ui: &mut Ui,
    pal: &Palette,
    bg_hex: &str,
    end_hex: Option<&str>,
    accent_hex: &str,
) {
    let size = Vec2::new(196.0, 114.0);
    let (card, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    let c0 = parse_hex_color(bg_hex, Color32::WHITE);
    let ac = parse_hex_color(accent_hex, PPT_CORAL);

    if let Some(eh) = end_hex {
        let c1 = parse_hex_color(eh, c0);
        let bands = 16;
        let bh = card.height() / bands as f32;
        for i in 0..bands {
            let t = i as f32 / (bands - 1) as f32;
            let band = Rect::from_min_size(
                Pos2::new(card.min.x, card.min.y + i as f32 * bh),
                Vec2::new(card.width(), bh + 0.8),
            );
            p.rect_filled(band, CornerRadius::ZERO, lerp_color(c0, c1, t));
        }
    } else {
        p.rect_filled(card, CornerRadius::same(5), c0);
    }
    p.rect_stroke(card, CornerRadius::same(5), Stroke::new(1.1, pal.border), StrokeKind::Inside);
    p.rect_filled(
        Rect::from_min_size(card.min, Vec2::new(card.width(), 7.0)),
        CornerRadius::same(2),
        ac,
    );
    let dark = is_dark_color(c0);
    let title_col = if dark { Color32::from_rgb(0xF8, 0xFA, 0xFC) } else { Color32::from_rgb(0x0F, 0x17, 0x2A) };
    let body_col = if dark { Color32::from_white_alpha(150) } else { Color32::from_black_alpha(95) };
    p.text(
        Pos2::new(card.min.x + 14.0, card.min.y + 30.0),
        Align2::LEFT_CENTER,
        "Slide Title",
        FontId::proportional(14.5),
        title_col,
    );
    for row in 0..3 {
        let y = card.min.y + 52.0 + row as f32 * 12.0;
        let w = if row == 2 { 92.0 } else { 142.0 };
        p.rect_filled(Rect::from_min_size(Pos2::new(card.min.x + 14.0, y), Vec2::new(w, 4.0)), CornerRadius::same(2), body_col);
    }
}

fn show_format_bg_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    deck: &mut SlideDeck,
    st: &mut SlidesDialogState,
    res: &mut SlidesDialogResult,
) {
    let mut close = false;
    egui::Window::new("Format Background")
        .id(egui::Id::unique("bo-slides-dlg-format-bg"))
        .collapsible(false)
        .resizable(false)
        .default_width(540.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            if dialog_header(
                ui,
                pal,
                "Format Background",
                "Solid color fills, curated gradient presets & live slide preview",
            ) {
                close = true;
            }

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(305.0);
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut st.bg_fill_mode, 0, "Solid fill");
                        ui.radio_value(&mut st.bg_fill_mode, 1, "Gradient presets");
                    });
                    ui.add_space(6.0);

                    if st.bg_fill_mode == 0 {
                        sub_card(ui, pal, "Theme & standard swatches", |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                for (hex, name) in SOLID_SWATCHES {
                                    let c = parse_hex_color(hex, Color32::WHITE);
                                    let active = st.bg_hex_draft.eq_ignore_ascii_case(hex);
                                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                                    ui.painter().rect_filled(r, CornerRadius::same(4), c);
                                    ui.painter().rect_stroke(
                                        r,
                                        CornerRadius::same(4),
                                        Stroke::new(
                                            if active { 2.2 } else { 0.9 },
                                            if active { PPT_CORAL } else { pal.border },
                                        ),
                                        StrokeKind::Inside,
                                    );
                                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(*name).clicked() {
                                        st.bg_hex_draft = (*hex).to_string();
                                    }
                                }
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label("Hex color:");
                                ui.add(
                                    TextEdit::singleline(&mut st.bg_hex_draft)
                                        .desired_width(96.0)
                                        .hint_text("#FFFFFF"),
                                );
                                let ok = is_valid_hex(&st.bg_hex_draft);
                                ui.label(
                                    RichText::new(if ok { "Valid" } else { "Use #RRGGBB" })
                                        .size(10.0)
                                        .color(if ok { pal.success } else { pal.danger }),
                                );
                            });
                        });
                    } else {
                        sub_card(ui, pal, "Curated gradients", |ui| {
                            for (i, preset) in GRADIENT_PRESETS.iter().enumerate() {
                                let selected = st.bg_gradient_idx == i;
                                let (row_r, resp) = ui.allocate_exact_size(Vec2::new(275.0, 26.0), Sense::click());
                                if selected {
                                    ui.painter().rect_filled(row_r, CornerRadius::same(4), PPT_CORAL_SOFT);
                                    ui.painter().rect_stroke(row_r, CornerRadius::same(4), Stroke::new(1.2, PPT_CORAL), StrokeKind::Inside);
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(row_r, CornerRadius::same(4), pal.card_hover);
                                }
                                let sw = Rect::from_min_size(row_r.min + Vec2::new(5.0, 4.0), Vec2::new(42.0, 18.0));
                                let c0 = parse_hex_color(preset.start_hex, Color32::WHITE);
                                let c1 = parse_hex_color(preset.end_hex, c0);
                                for b in 0..8 {
                                    let t = b as f32 / 7.0;
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(
                                            Pos2::new(sw.min.x + b as f32 * (sw.width() / 8.0), sw.min.y),
                                            Vec2::new(sw.width() / 8.0 + 0.5, sw.height()),
                                        ),
                                        CornerRadius::ZERO,
                                        lerp_color(c0, c1, t),
                                    );
                                }
                                ui.painter().rect_stroke(sw, CornerRadius::same(2), Stroke::new(0.7, pal.border), StrokeKind::Inside);
                                ui.painter().text(
                                    Pos2::new(sw.max.x + 10.0, row_r.center().y),
                                    Align2::LEFT_CENTER,
                                    preset.name,
                                    FontId::proportional(11.0),
                                    pal.ink,
                                );
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    st.bg_gradient_idx = i;
                                    st.bg_hex_draft = preset.start_hex.to_string();
                                    st.bg_accent_draft = preset.accent_hex.to_string();
                                }
                            }
                        });
                    }
                });

                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Live Preview").size(10.8).strong().color(pal.ink_muted));
                    ui.add_space(4.0);
                    if st.bg_fill_mode == 1 {
                        let gp = GRADIENT_PRESETS.get(st.bg_gradient_idx).copied().unwrap_or(GRADIENT_PRESETS[0]);
                        paint_bg_preview_card(ui, pal, gp.start_hex, Some(gp.end_hex), gp.accent_hex);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("{} → {} · Accent {}", gp.start_hex, gp.end_hex, gp.accent_hex))
                                .size(9.8)
                                .color(pal.ink_muted),
                        );
                    } else {
                        let hex = normalize_hex(&st.bg_hex_draft, "#FFFFFF");
                        paint_bg_preview_card(ui, pal, &hex, None, &st.bg_accent_draft);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("Solid {hex}"))
                                .size(9.8)
                                .color(pal.ink_muted),
                        );
                    }
                });
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Reset Background").clicked() {
                    let reset_bg = deck.bg_hex.clone();
                    let reset_ac = deck.accent_hex.clone();
                    st.bg_fill_mode = 0;
                    st.bg_hex_draft = reset_bg.clone();
                    st.bg_accent_draft = reset_ac.clone();
                    let msg = apply_background_with_gradient(deck, &reset_bg, None, Some(&reset_ac), false);
                    res.dirty = true;
                    res.status = Some(format!("Reset: {msg}"));
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if coral_button(ui, "Apply to All") {
                        let (bg, end, ac) = if st.bg_fill_mode == 1 {
                            let gp = GRADIENT_PRESETS[st.bg_gradient_idx.min(GRADIENT_PRESETS.len() - 1)];
                            (gp.start_hex.to_string(), Some(gp.end_hex), Some(gp.accent_hex))
                        } else {
                            (st.bg_hex_draft.clone(), None, None)
                        };
                        let msg = apply_background_with_gradient(deck, &bg, end, ac, true);
                        res.dirty = true;
                        res.status = Some(msg);
                        close = true;
                    }
                    if ui.button("Apply").clicked() {
                        let (bg, end, ac) = if st.bg_fill_mode == 1 {
                            let gp = GRADIENT_PRESETS[st.bg_gradient_idx.min(GRADIENT_PRESETS.len() - 1)];
                            (gp.start_hex.to_string(), Some(gp.end_hex), Some(gp.accent_hex))
                        } else {
                            (st.bg_hex_draft.clone(), None, None)
                        };
                        let msg = apply_background_with_gradient(deck, &bg, end, ac, false);
                        res.dirty = true;
                        res.status = Some(msg);
                        close = true;
                    }
                });
            });
        });

    if close {
        st.open = SlidesDialogKind::None;
    }
}

// ---------------------------------------------------------------------------
// 4. Page Setup / Slide Size
// ---------------------------------------------------------------------------

fn show_page_setup_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    deck: &mut SlideDeck,
    st: &mut SlidesDialogState,
    res: &mut SlidesDialogResult,
) {
    let mut close = false;
    egui::Window::new("Page Setup")
        .id(egui::Id::unique("bo-slides-dlg-page-setup"))
        .collapsible(false)
        .resizable(false)
        .default_width(470.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            if dialog_header(
                ui,
                pal,
                "Page Setup & Slide Size",
                "Aspect ratio, paper preset, slide orientation & starting number",
            ) {
                close = true;
            }

            let (lw, lh) = st.page_preset.inches_landscape();
            let (pw, ph) = if st.page_landscape { (lw, lh) } else { (lh, lw) };

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(250.0);
                    sub_card(ui, pal, "Slides sized for", |ui| {
                        ComboBox::from_id_salt("bo-page-setup-preset")
                            .selected_text(st.page_preset.label())
                            .width(215.0)
                            .show_ui(ui, |ui| {
                                for (preset, lbl) in PageSetupPreset::ALL {
                                    ui.selectable_value(&mut st.page_preset, preset, lbl);
                                }
                            });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!("Dimensions: {pw:.2}\" × {ph:.2}\""))
                                .size(10.5)
                                .color(pal.ink_muted),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("Number slides from:");
                            ui.add(DragValue::new(&mut st.page_number_from).range(1..=999));
                        });
                    });
                    ui.add_space(6.0);
                    sub_card(ui, pal, "Orientation", |ui| {
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut st.page_landscape, true, "Landscape");
                            ui.radio_value(&mut st.page_landscape, false, "Portrait");
                        });
                    });
                });

                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Aspect Preview").size(10.8).strong().color(pal.ink_muted));
                    ui.add_space(4.0);
                    let box_size = Vec2::new(160.0, 140.0);
                    let (wrap, _) = ui.allocate_exact_size(box_size, Sense::hover());
                    let aspect = pw / ph;
                    let (dw, dh) = if aspect >= 1.0 {
                        (134.0, (134.0 / aspect).min(114.0))
                    } else {
                        ((114.0 * aspect).min(134.0), 114.0)
                    };
                    let slide_r = Rect::from_center_size(wrap.center(), Vec2::new(dw, dh));
                    let p = ui.painter();
                    p.rect_filled(wrap, CornerRadius::same(6), pal.card_alt);
                    p.rect_filled(slide_r, CornerRadius::same(3), Color32::WHITE);
                    p.rect_stroke(slide_r, CornerRadius::same(3), Stroke::new(1.5, PPT_CORAL), StrokeKind::Inside);
                    p.text(
                        slide_r.center(),
                        Align2::CENTER_CENTER,
                        format!("{}\n#{}\n{pw:.1}×{ph:.1}\"", st.page_preset.label(), st.page_number_from),
                        FontId::proportional(10.2),
                        Color32::from_rgb(0x1E, 0x29, 0x3B),
                    );
                });
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if coral_button(ui, "OK") {
                        deck.slide_size = st.page_preset.to_slide_size();
                        res.dirty = true;
                        res.status = Some(format!(
                            "Page Setup: {} ({}, numbering from {})",
                            st.page_preset.label(),
                            if st.page_landscape { "Landscape" } else { "Portrait" },
                            st.page_number_from
                        ));
                        close = true;
                    }
                });
            });
        });

    if close {
        st.open = SlidesDialogKind::None;
    }
}

// ---------------------------------------------------------------------------
// 5. Effect Options (Custom Animation + Slide Transition Timing)
// ---------------------------------------------------------------------------

fn anim_category_badge(kind: AnimationKind) -> (&'static str, Color32) {
    match kind {
        AnimationKind::None => ("None", Color32::from_rgb(0x64, 0x74, 0x8B)),
        AnimationKind::FadeIn | AnimationKind::FlyIn | AnimationKind::ZoomIn | AnimationKind::WipeIn => {
            ("Entrance", Color32::from_rgb(0x16, 0xA3, 0x4A))
        }
        AnimationKind::Pulse | AnimationKind::Spin | AnimationKind::Bounce => {
            ("Emphasis", Color32::from_rgb(0xD9, 0x77, 0x06))
        }
        AnimationKind::FadeOut => ("Exit", Color32::from_rgb(0xDC, 0x26, 0x26)),
    }
}

fn trigger_label(t: AnimTrigger) -> &'static str {
    match t {
        AnimTrigger::OnClick => "On Click",
        AnimTrigger::WithPrevious => "With Previous",
        AnimTrigger::AfterPrevious => "After Previous",
    }
}

fn show_effect_options_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    deck: &mut SlideDeck,
    selected_el: Option<u32>,
    st: &mut SlidesDialogState,
    res: &mut SlidesDialogResult,
) {
    let mut close = false;
    let target_label = deck
        .slides
        .get(deck.active_slide)
        .and_then(|s| selected_el.and_then(|id| s.elements.iter().find(|e| e.id == id)))
        .map(|el| {
            let txt: String = el.text.lines().next().unwrap_or("").chars().take(28).collect();
            if txt.is_empty() {
                format!("{} (#{})", el.kind.label(), el.id)
            } else {
                format!("{} — \"{}\"", el.kind.label(), txt)
            }
        });

    egui::Window::new("Effect Options")
        .id(egui::Id::unique("bo-slides-dlg-effect-options"))
        .collapsible(false)
        .resizable(false)
        .default_width(510.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            if dialog_header(
                ui,
                pal,
                "Effect Options",
                "Custom animation trigger & duration plus slide transition timing",
            ) {
                close = true;
            }

            sub_card(ui, pal, "Custom Animation (selected object)", |ui| {
                if let Some(ref lbl) = target_label {
                    ui.label(RichText::new(format!("Target: {lbl}")).size(10.6).strong().color(PPT_CORAL));
                } else {
                    ui.label(
                        RichText::new("No object selected — transition controls below still apply to the slide.")
                            .size(10.4)
                            .color(pal.ink_muted),
                    );
                }
                ui.add_space(4.0);
                ui.add_enabled_ui(target_label.is_some(), |ui| {
                    let (cat, cat_col) = anim_category_badge(st.eff_anim_kind);
                    ui.horizontal(|ui| {
                        ui.label("Effect:");
                        let cur_name = AnimationKind::ALL
                            .iter()
                            .find(|(k, _)| *k == st.eff_anim_kind)
                            .map(|(_, l)| *l)
                            .unwrap_or("None");
                        ComboBox::from_id_salt("bo-eff-anim-kind")
                            .selected_text(cur_name)
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for (k, lbl) in AnimationKind::ALL {
                                    ui.selectable_value(&mut st.eff_anim_kind, k, lbl);
                                }
                            });
                        ui.label(RichText::new(cat).size(10.2).strong().color(cat_col));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Start:");
                        for trig in [AnimTrigger::OnClick, AnimTrigger::WithPrevious, AnimTrigger::AfterPrevious] {
                            ui.selectable_value(&mut st.eff_anim_trigger, trig, trigger_label(trig));
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Duration (ms):");
                        ui.add(Slider::new(&mut st.eff_anim_duration_ms, 100..=3000).step_by(50.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Delay (ms):");
                        ui.add(Slider::new(&mut st.eff_anim_delay_ms, 0..=3000).step_by(50.0));
                    });
                });
            });

            ui.add_space(8.0);
            sub_card(ui, pal, "Slide Transition & Timing", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Transition:");
                    let cur_tr = TransitionKind::ALL
                        .iter()
                        .find(|(k, _)| *k == st.eff_transition)
                        .map(|(_, l)| *l)
                        .unwrap_or("None");
                    ComboBox::from_id_salt("bo-eff-tr-kind")
                        .selected_text(cur_tr)
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            for (k, lbl) in TransitionKind::ALL {
                                ui.selectable_value(&mut st.eff_transition, k, lbl);
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label("Duration (ms):");
                    ui.add(Slider::new(&mut st.eff_transition_ms, 100..=3000).step_by(50.0));
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut st.eff_auto_advance, "Advance slide after");
                    ui.add_enabled_ui(st.eff_auto_advance, |ui| {
                        ui.add(DragValue::new(&mut st.eff_auto_advance_secs).range(0.5..=120.0).speed(0.2).suffix(" s"));
                    });
                });

                // Visual timeline bar
                ui.add_space(4.0);
                let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(180.0), 18.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(bar, CornerRadius::same(3), pal.card);
                p.rect_stroke(bar, CornerRadius::same(3), Stroke::new(0.6, pal.divider), StrokeKind::Inside);
                let max_ms = 6000.0_f32;
                let tr_w = ((st.eff_transition_ms as f32 / max_ms) * bar.width()).clamp(6.0, bar.width());
                p.rect_filled(
                    Rect::from_min_size(bar.min + Vec2::new(1.0, 2.0), Vec2::new(tr_w - 1.0, bar.height() - 4.0)),
                    CornerRadius::same(2),
                    PPT_CORAL,
                );
                if target_label.is_some() && st.eff_anim_kind != AnimationKind::None {
                    let (_, col) = anim_category_badge(st.eff_anim_kind);
                    let start_x = bar.min.x + ((st.eff_anim_delay_ms as f32 / max_ms) * bar.width()).min(bar.width() - 10.0);
                    let aw = ((st.eff_anim_duration_ms as f32 / max_ms) * bar.width()).clamp(8.0, (bar.max.x - start_x).max(8.0));
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(start_x, bar.min.y + 4.0), Vec2::new(aw, bar.height() - 8.0)),
                        CornerRadius::same(2),
                        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 200),
                    );
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if coral_button(ui, "Apply") {
                        if let Some(slide) = deck.slides.get_mut(deck.active_slide) {
                            slide.transition = st.eff_transition;
                            slide.transition_ms = st.eff_transition_ms;
                            slide.auto_advance_ms = if st.eff_auto_advance {
                                Some((st.eff_auto_advance_secs * 1000.0).round() as u32)
                            } else {
                                None
                            };
                            if let Some(eid) = selected_el
                                && let Some(el) = slide.elements.iter_mut().find(|e| e.id == eid)
                            {
                                el.animation = st.eff_anim_kind;
                                el.anim_trigger = st.eff_anim_trigger;
                                el.anim_duration_ms = st.eff_anim_duration_ms;
                                el.anim_delay_ms = st.eff_anim_delay_ms;
                            }
                        }
                        res.dirty = true;
                        res.status = Some(format!(
                            "Updated effect options ({:?}, {} ms)",
                            st.eff_transition, st.eff_transition_ms
                        ));
                        close = true;
                    }
                    if ui.button("Apply Transition to All").clicked() {
                        let auto_ms = if st.eff_auto_advance {
                            Some((st.eff_auto_advance_secs * 1000.0).round() as u32)
                        } else {
                            None
                        };
                        for slide in &mut deck.slides {
                            slide.transition = st.eff_transition;
                            slide.transition_ms = st.eff_transition_ms;
                            slide.auto_advance_ms = auto_ms;
                        }
                        res.dirty = true;
                        res.status = Some(format!(
                            "Applied {:?} transition ({} ms) to all {} slide(s)",
                            st.eff_transition,
                            st.eff_transition_ms,
                            deck.slides.len()
                        ));
                        close = true;
                    }
                });
            });
        });

    if close {
        st.open = SlidesDialogKind::None;
    }
}

// ---------------------------------------------------------------------------
// 6. Action Settings / Hyperlink
// ---------------------------------------------------------------------------

fn action_tag_prefix(selected_el: Option<u32>) -> String {
    match selected_el {
        Some(id) => format!("[Action el={id}] "),
        None => "[Action slide] ".to_string(),
    }
}

/// Persist or clear the click-action metadata line on `slide.notes`.
pub fn apply_action_to_slide(
    slide: &mut Slide,
    selected_el: Option<u32>,
    enabled: bool,
    target: ActionTarget,
    slide_num: usize,
    url: &str,
    highlight_click: bool,
) -> String {
    let prefix = action_tag_prefix(selected_el);
    let mut lines: Vec<String> = slide
        .notes
        .lines()
        .filter(|l| !l.trim_start().starts_with(&prefix))
        .map(ToString::to_string)
        .collect();

    let status = if !enabled || target == ActionTarget::None {
        match selected_el {
            Some(id) => format!("Cleared action settings for element #{id}"),
            None => "Cleared action settings for current slide".into(),
        }
    } else {
        let dest = match target {
            ActionTarget::SlideNumber => format!("slide:{slide_num}"),
            ActionTarget::Url => format!("url:{}", url.trim()),
            other => other.code().to_string(),
        };
        let tag = format!("{prefix}to={dest} highlight={highlight_click}");
        lines.push(tag);
        format!("Action set: hyperlink to {dest}")
    };

    slide.notes = lines.join("\n").trim_matches('\n').to_string();
    status
}

fn show_action_settings_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    deck: &mut SlideDeck,
    selected_el: Option<u32>,
    st: &mut SlidesDialogState,
    res: &mut SlidesDialogResult,
) {
    let slide_count = deck.slides.len().max(1);
    st.action_slide_num = st.action_slide_num.clamp(1, slide_count);
    let mut close = false;

    egui::Window::new("Action Settings")
        .id(egui::Id::unique("bo-slides-dlg-action-settings"))
        .collapsible(false)
        .resizable(false)
        .default_width(450.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(dialog_frame(pal))
        .show(ctx, |ui| {
            let sub = match selected_el {
                Some(id) => format!("Mouse Click action for selected object #{id}"),
                None => format!("Mouse Click action for Slide {}", deck.active_slide + 1),
            };
            if dialog_header(ui, pal, "Action Settings", &sub) {
                close = true;
            }

            ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                sub_card(ui, pal, "Action on click", |ui| {
                    ui.radio_value(&mut st.action_enabled, false, "None");
                    ui.radio_value(&mut st.action_enabled, true, "Hyperlink to:");
                    ui.add_enabled_ui(st.action_enabled, |ui| {
                        ui.indent("act-target-opts", |ui| {
                            let cur_label = ActionTarget::HYPERLINK_CHOICES
                                .iter()
                                .find(|(t, _)| *t == st.action_target)
                                .map(|(_, l)| *l)
                                .unwrap_or("Next Slide");
                            ComboBox::from_id_salt("bo-action-target-cb")
                                .selected_text(cur_label)
                                .width(220.0)
                                .show_ui(ui, |ui| {
                                    for (t, lbl) in ActionTarget::HYPERLINK_CHOICES {
                                        ui.selectable_value(&mut st.action_target, t, lbl);
                                    }
                                });
                            ui.add_space(4.0);
                            if st.action_target == ActionTarget::SlideNumber {
                                ui.horizontal(|ui| {
                                    ui.label("Target slide:");
                                    ui.add(DragValue::new(&mut st.action_slide_num).range(1..=slide_count));
                                    ui.label(RichText::new(format!("of {slide_count}")).size(10.0).color(pal.ink_muted));
                                });
                            } else if st.action_target == ActionTarget::Url {
                                ui.add(
                                    TextEdit::singleline(&mut st.action_url)
                                        .desired_width(290.0)
                                        .hint_text("https://bharatoffice.in"),
                                );
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.add_enabled_ui(st.action_enabled, |ui| {
                        ui.checkbox(&mut st.action_highlight_click, "Highlight click");
                    });
                });
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if coral_button(ui, "OK") {
                        if let Some(slide) = deck.slides.get_mut(deck.active_slide) {
                            let msg = apply_action_to_slide(
                                slide,
                                selected_el,
                                st.action_enabled,
                                st.action_target,
                                st.action_slide_num,
                                &st.action_url,
                                st.action_highlight_click,
                            );
                            res.dirty = true;
                            res.status = Some(msg);
                        }
                        close = true;
                    }
                });
            });
        });

    if close {
        st.open = SlidesDialogKind::None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_footer_applies_and_skips_title_slide_without_duplicating() {
        let mut deck = SlideDeck::sample_bharat_deck();
        assert!(deck.slides.len() >= 2);
        let mut st = SlidesDialogState::default();
        st.hf_show_footer = true;
        st.hf_footer_text = "Confidential — FY26".into();
        st.hf_show_slide_number = true;
        st.hf_dont_show_on_title = true;

        let msg1 = apply_slide_header_footer(&mut deck, &st, true);
        assert!(msg1.contains("title slide skipped"));
        assert_eq!(deck.master_footer, "Confidential — FY26");
        // Slide 0 is Title slide — should have no stamped footer box.
        assert!(!deck.slides[0].elements.iter().any(|e| e.y >= 0.90));
        // Slide 1 should have exactly one footer box.
        let count_s1 = deck.slides[1].elements.iter().filter(|e| e.y >= 0.90).count();
        assert_eq!(count_s1, 1);

        // Re-applying updates in place instead of stacking duplicates.
        st.hf_footer_text = "Public Draft".into();
        apply_slide_header_footer(&mut deck, &st, true);
        let footers: Vec<_> = deck.slides[1].elements.iter().filter(|e| e.y >= 0.90).collect();
        assert_eq!(footers.len(), 1);
        assert!(footers[0].text.contains("Public Draft"));
    }

    #[test]
    fn format_background_and_action_settings_mutate_deck_cleanly() {
        let mut deck = SlideDeck::sample_bharat_deck();
        deck.active_slide = 1;

        let msg = apply_background(&mut deck, "#0b2561", Some("#ff9933"), false);
        assert!(msg.contains("#0B2561"));
        assert_eq!(deck.slides[1].bg_hex, "#0B2561");
        assert_eq!(deck.slides[1].accent_hex, "#FF9933");
        // Slide 0 remains unchanged for single-slide Apply.
        assert_ne!(deck.slides[0].bg_hex, "#0B2561");

        apply_background(&mut deck, "not-a-hex", None, true);
        assert_eq!(deck.slides[0].bg_hex, "#FFFFFF");
        assert_eq!(deck.slides[1].bg_hex, "#FFFFFF");

        let mut st = SlidesDialogState::default();
        apply_action_to_slide(
            &mut deck.slides[1],
            Some(42),
            true,
            ActionTarget::Url,
            1,
            "https://bharatoffice.in",
            true,
        );
        st.load_action_from_notes(&deck.slides[1].notes, Some(42));
        assert!(st.action_enabled);
        assert_eq!(st.action_target, ActionTarget::Url);
        assert_eq!(st.action_url, "https://bharatoffice.in");
        assert!(st.action_highlight_click);

        apply_action_to_slide(&mut deck.slides[1], Some(42), false, ActionTarget::None, 1, "", false);
        assert!(!deck.slides[1].notes.contains("[Action el=42]"));
    }
}
