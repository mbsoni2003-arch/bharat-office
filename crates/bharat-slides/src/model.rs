//! Presentation data model for **Bharat Slides**:
//! slides, layouts, themes, shapes, tables, charts, transitions, animations, comments, and notes.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlideLayout {
    #[default]
    TitleAndContent,
    Title,
    TwoContent,
    Comparison,
    TitleOnly,
    SectionHeader,
    PictureWithCaption,
    Blank,
}

impl SlideLayout {
    pub const ALL: [(SlideLayout, &'static str); 8] = [
        (SlideLayout::Title, "Title Slide"),
        (SlideLayout::TitleAndContent, "Title and Content"),
        (SlideLayout::SectionHeader, "Section Header"),
        (SlideLayout::TwoContent, "Two Content"),
        (SlideLayout::Comparison, "Comparison"),
        (SlideLayout::TitleOnly, "Title Only"),
        (SlideLayout::PictureWithCaption, "Picture with Caption"),
        (SlideLayout::Blank, "Blank"),
    ];

    pub fn label(self) -> &'static str {
        match self {
            SlideLayout::Title => "Title Slide",
            SlideLayout::TitleAndContent => "Title and Content",
            SlideLayout::SectionHeader => "Section Header",
            SlideLayout::TwoContent => "Two Content",
            SlideLayout::Comparison => "Comparison",
            SlideLayout::TitleOnly => "Title Only",
            SlideLayout::PictureWithCaption => "Picture with Caption",
            SlideLayout::Blank => "Blank",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlideSize {
    #[default]
    Widescreen16x9,
    Standard4x3,
}

impl SlideSize {
    /// Slide logical width & height in EMU (OOXML English Metric Units).
    pub fn emu(self) -> (u64, u64) {
        match self {
            SlideSize::Widescreen16x9 => (12_192_000, 6_858_000), // 13.333 × 7.5 in
            SlideSize::Standard4x3 => (9_144_000, 6_858_000),     // 10 × 7.5 in
        }
    }

    pub fn aspect(self) -> f32 {
        match self {
            SlideSize::Widescreen16x9 => 16.0 / 9.0,
            SlideSize::Standard4x3 => 4.0 / 3.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransitionKind {
    #[default]
    None,
    Cut,
    Fade,
    Push,
    Wipe,
    Split,
    Reveal,
    Morph,
}

impl TransitionKind {
    pub const ALL: [(TransitionKind, &'static str); 8] = [
        (TransitionKind::None, "None"),
        (TransitionKind::Cut, "Cut"),
        (TransitionKind::Fade, "Fade"),
        (TransitionKind::Push, "Push"),
        (TransitionKind::Wipe, "Wipe"),
        (TransitionKind::Split, "Split"),
        (TransitionKind::Reveal, "Reveal"),
        (TransitionKind::Morph, "Morph"),
    ];
}

/// When an element animation begins relative to previous timeline events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimTrigger {
    #[default]
    OnClick,
    WithPrevious,
    AfterPrevious,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimationKind {
    #[default]
    None,
    FadeIn,
    FlyIn,
    ZoomIn,
    WipeIn,
    Pulse,
    Spin,
    Bounce,
    FadeOut,
}

impl AnimationKind {
    pub const ALL: [(AnimationKind, &'static str); 9] = [
        (AnimationKind::None, "None"),
        (AnimationKind::FadeIn, "Fade In"),
        (AnimationKind::FlyIn, "Fly In"),
        (AnimationKind::ZoomIn, "Zoom In"),
        (AnimationKind::WipeIn, "Wipe"),
        (AnimationKind::Pulse, "Pulse"),
        (AnimationKind::Spin, "Spin"),
        (AnimationKind::Bounce, "Bounce"),
        (AnimationKind::FadeOut, "Fade Out"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShapeKind {
    TextBox,
    Rect,
    RoundedRect,
    Ellipse,
    Triangle,
    Diamond,
    RightArrow,
    LeftArrow,
    Callout,
    Star,
    Line,
    Connector,
    Table,
    Chart,
    SmartArt,
    Picture,
}

impl ShapeKind {
    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::TextBox => "Text Box",
            ShapeKind::Rect => "Rectangle",
            ShapeKind::RoundedRect => "Rounded Rect",
            ShapeKind::Ellipse => "Oval",
            ShapeKind::Triangle => "Triangle",
            ShapeKind::Diamond => "Diamond",
            ShapeKind::RightArrow => "Right Arrow",
            ShapeKind::LeftArrow => "Left Arrow",
            ShapeKind::Callout => "Callout",
            ShapeKind::Star => "Star",
            ShapeKind::Line => "Line",
            ShapeKind::Connector => "Connector",
            ShapeKind::Table => "Table",
            ShapeKind::Chart => "Chart",
            ShapeKind::SmartArt => "SmartArt",
            ShapeKind::Picture => "Picture",
        }
    }
}

/// Slide-canvas object using normalized coordinates (`0.0..=1.0` of slide width & height).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlideElement {
    pub id: u32,
    pub kind: ShapeKind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub rotation_deg: f32,
    pub text: String,
    pub fill_hex: Option<String>,
    #[serde(default)]
    pub stroke_hex: Option<String>,
    #[serde(default = "default_stroke_w")]
    pub stroke_width: f32,
    #[serde(default)]
    pub text_color_hex: Option<String>,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub strike: bool,
    #[serde(default)]
    pub superscript: bool,
    #[serde(default)]
    pub subscript: bool,
    #[serde(default)]
    pub align: TextAlign,
    #[serde(default)]
    pub list_level: u8,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default)]
    pub group_id: Option<u32>,
    pub animation: AnimationKind,
    #[serde(default)]
    pub anim_trigger: AnimTrigger,
    #[serde(default)]
    pub anim_delay_ms: u32,
    #[serde(default = "default_anim_dur")]
    pub anim_duration_ms: u32,
    /// Optional table cell contents (`rows × cols`).
    #[serde(default)]
    pub table_cells: Vec<Vec<String>>,
    /// Optional chart data points (`label, value`).
    #[serde(default)]
    pub chart_data: Vec<(String, f32)>,
    /// Optional embedded/linked image path.
    #[serde(default)]
    pub image_path: Option<String>,
    /// Optional serialized SmartArt graphic spec (`wordcraft_doc::smart_art::SmartArtSpec` JSON).
    #[serde(default)]
    pub smart_art_json: Option<String>,
    /// Marks this element as a Header & Footer auto-managed textbox so repeated Apply updates it cleanly without touching user shapes.
    #[serde(default)]
    pub is_footer: bool,
}

fn default_stroke_w() -> f32 {
    1.5
}
fn default_font_size() -> f32 {
    16.0
}
fn default_opacity() -> f32 {
    1.0
}
fn default_anim_dur() -> u32 {
    450
}

impl SlideElement {
    pub fn new(id: u32, kind: ShapeKind, x: f32, y: f32, w: f32, h: f32, text: impl Into<String>) -> Self {
        let (fill, stroke, text_col) = match kind {
            ShapeKind::TextBox => (None, None, Some("#1E293B".to_string())),
            ShapeKind::Line | ShapeKind::Connector => (None, Some("#C43E1C".to_string()), None),
            ShapeKind::Table => (Some("#FFFFFF".to_string()), Some("#CBD5E1".to_string()), Some("#1E293B".to_string())),
            ShapeKind::Chart => (Some("#FFFFFF".to_string()), Some("#E2E8F0".to_string()), Some("#1E293B".to_string())),
            ShapeKind::SmartArt => (Some("#FFFFFF".to_string()), Some("#E2E8F0".to_string()), Some("#1E293B".to_string())),
            ShapeKind::Picture => (Some("#F1F5F9".to_string()), Some("#94A3B8".to_string()), Some("#475569".to_string())),
            ShapeKind::Callout => (Some("#FFF7ED".to_string()), Some("#EA580C".to_string()), Some("#1E293B".to_string())),
            ShapeKind::Star => (Some("#FEF08A".to_string()), Some("#CA8A04".to_string()), Some("#1E293B".to_string())),
            _ => (Some("#C43E1C".to_string()), Some("#9A3412".to_string()), Some("#FFFFFF".to_string())),
        };
        let table_cells = if kind == ShapeKind::Table {
            vec![
                vec!["Metric".into(), "Q1".into(), "Q2".into()],
                vec!["Revenue".into(), "₹12L".into(), "₹18L".into()],
                vec!["Margin".into(), "22%".into(), "26%".into()],
            ]
        } else {
            Vec::new()
        };
        let chart_data = if kind == ShapeKind::Chart {
            vec![
                ("Q1".into(), 42.0),
                ("Q2".into(), 68.0),
                ("Q3".into(), 55.0),
                ("Q4".into(), 91.0),
            ]
        } else {
            Vec::new()
        };
        Self {
            id,
            kind,
            x,
            y,
            w,
            h,
            rotation_deg: 0.0,
            text: text.into(),
            fill_hex: fill,
            stroke_hex: stroke,
            stroke_width: 1.5,
            text_color_hex: text_col,
            font_size: if kind == ShapeKind::TextBox { 16.0 } else { 14.0 },
            bold: false,
            italic: false,
            underline: false,
            strike: false,
            superscript: false,
            subscript: false,
            align: if kind == ShapeKind::TextBox { TextAlign::Left } else { TextAlign::Center },
            list_level: 0,
            opacity: 1.0,
            group_id: None,
            animation: AnimationKind::None,
            anim_trigger: AnimTrigger::OnClick,
            anim_delay_ms: 0,
            anim_duration_ms: 450,
            table_cells,
            chart_data,
            image_path: None,
            smart_art_json: None,
            is_footer: false,
        }
    }

    pub fn clear_formatting(&mut self) {
        self.bold = false;
        self.italic = false;
        self.underline = false;
        self.strike = false;
        self.superscript = false;
        self.subscript = false;
        self.font_size = 16.0;
        self.align = TextAlign::Left;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlideComment {
    pub id: u32,
    pub author: String,
    pub text: String,
    pub resolved: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    pub id: u32,
    pub title: String,
    pub subtitle: String,
    pub bullets: Vec<String>,
    pub notes: String,
    pub layout: SlideLayout,
    #[serde(default = "default_bg")]
    pub bg_hex: String,
    #[serde(default)]
    pub bg_gradient_end_hex: Option<String>,
    #[serde(default = "default_accent")]
    pub accent_hex: String,
    pub transition: TransitionKind,
    pub transition_ms: u32,
    #[serde(default)]
    pub auto_advance_ms: Option<u32>,
    #[serde(default)]
    pub rehearse_ms: u32,
    pub hidden: bool,
    pub elements: Vec<SlideElement>,
    #[serde(default)]
    pub comments: Vec<SlideComment>,
}

fn default_bg() -> String {
    "#FFFFFF".into()
}
fn default_accent() -> String {
    "#C43E1C".into()
}

impl Slide {
    pub fn new(id: u32, layout: SlideLayout, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            subtitle: String::new(),
            bullets: Vec::new(),
            notes: String::new(),
            layout,
            bg_hex: "#FFFFFF".into(),
            bg_gradient_end_hex: None,
            accent_hex: "#C43E1C".into(),
            transition: TransitionKind::Fade,
            transition_ms: 400,
            auto_advance_ms: None,
            rehearse_ms: 0,
            hidden: false,
            elements: Vec::new(),
            comments: Vec::new(),
        }
    }

    /// Convert any static `title` / `subtitle` / `bullets` fields into real movable, resizable,
    /// formattable, animatable `ShapeKind::TextBox` elements on the slide (clearing the legacy fields).
    pub fn promote_text_to_boxes(&mut self, alloc_id: &mut impl FnMut() -> u32) {
        let is_title = matches!(self.layout, SlideLayout::Title | SlideLayout::SectionHeader);
        let dark_bg = self.bg_hex.starts_with("#0") || self.bg_hex.starts_with("#1");
        let title_col = if dark_bg { "#F8FAFC" } else { "#0F172A" };
        let body_col = if dark_bg { "#CBD5E1" } else { "#334155" };
        let mut inserted = Vec::new();

        if !self.title.trim().is_empty() {
            let mut tb = SlideElement::new(
                alloc_id(),
                ShapeKind::TextBox,
                0.065,
                if is_title { 0.28 } else { 0.08 },
                0.87,
                if is_title { 0.16 } else { 0.12 },
                std::mem::take(&mut self.title),
            );
            tb.font_size = if is_title { 38.0 } else { 26.0 };
            tb.bold = true;
            tb.text_color_hex = Some(title_col.into());
            tb.align = TextAlign::Left;
            inserted.push(tb);
        }

        if !self.subtitle.trim().is_empty() {
            let mut tb = SlideElement::new(
                alloc_id(),
                ShapeKind::TextBox,
                0.065,
                if is_title { 0.46 } else { 0.20 },
                0.87,
                0.10,
                std::mem::take(&mut self.subtitle),
            );
            tb.font_size = if is_title { 17.5 } else { 15.0 };
            tb.text_color_hex = Some(body_col.into());
            tb.align = TextAlign::Left;
            inserted.push(tb);
        }

        if !self.bullets.is_empty() {
            let joined = std::mem::take(&mut self.bullets).join("\n");
            let mut tb = SlideElement::new(
                alloc_id(),
                ShapeKind::TextBox,
                0.065,
                0.28,
                0.87,
                0.56,
                joined,
            );
            tb.font_size = 16.5;
            tb.text_color_hex = Some(title_col.into());
            tb.align = TextAlign::Left;
            tb.list_level = 1;
            inserted.push(tb);
        }

        if !inserted.is_empty() {
            inserted.append(&mut self.elements);
            self.elements = inserted;
        }
    }

    /// Best-effort display title for thumbnails, spellcheck, or outline views.
    pub fn display_title(&self) -> &str {
        if !self.title.trim().is_empty() {
            return &self.title;
        }
        if let Some(el) = self.elements.iter().find(|e| e.kind == ShapeKind::TextBox && !e.text.trim().is_empty()) {
            return el.text.lines().next().unwrap_or("Untitled");
        }
        "Untitled"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlideThemePreset {
    pub name: &'static str,
    pub bg_hex: &'static str,
    pub accent_hex: &'static str,
    pub text_hex: &'static str,
}

pub const THEME_PRESETS: &[SlideThemePreset] = &[
    SlideThemePreset { name: "PowerPoint Coral", bg_hex: "#FFFFFF", accent_hex: "#C43E1C", text_hex: "#1E293B" },
    SlideThemePreset { name: "Bharat Tiranga", bg_hex: "#FFFDF9", accent_hex: "#FF6B00", text_hex: "#0F172A" },
    SlideThemePreset { name: "Obsidian Studio", bg_hex: "#111827", accent_hex: "#F97316", text_hex: "#F8FAFC" },
    SlideThemePreset { name: "Corporate Navy", bg_hex: "#FFFFFF", accent_hex: "#1E3A8A", text_hex: "#0F172A" },
    SlideThemePreset { name: "Emerald Minimal", bg_hex: "#F8FAFC", accent_hex: "#059669", text_hex: "#064E3B" },
    SlideThemePreset { name: "Royal Saffron", bg_hex: "#FFF7ED", accent_hex: "#B45309", text_hex: "#451A03" },
    SlideThemePreset { name: "Slate Modern", bg_hex: "#0F172A", accent_hex: "#38BDF8", text_hex: "#F1F5F9" },
    SlideThemePreset { name: "Clean Paper", bg_hex: "#FFFFFF", accent_hex: "#334155", text_hex: "#0F172A" },
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlideDeck {
    pub title: String,
    pub theme_name: String,
    #[serde(default = "default_bg")]
    pub bg_hex: String,
    #[serde(default = "default_accent")]
    pub accent_hex: String,
    #[serde(default)]
    pub slide_size: SlideSize,
    /// Slide Master footer text stamped across slides (and exported to HTML5 / presenter view).
    #[serde(default)]
    pub master_footer: String,
    pub slides: Vec<Slide>,
    pub active_slide: usize,
    pub(crate) next_id: u32,
}

impl Default for SlideDeck {
    fn default() -> Self {
        Self::blank("Presentation1")
    }
}

impl SlideDeck {
    pub fn blank(title: impl Into<String>) -> Self {
        let mut s = Slide::new(1, SlideLayout::Title, "Click to add title");
        s.subtitle = "Click to add subtitle".into();
        let mut deck = Self {
            title: title.into(),
            theme_name: "PowerPoint Coral".into(),
            bg_hex: "#FFFFFF".into(),
            accent_hex: "#C43E1C".into(),
            slide_size: SlideSize::Widescreen16x9,
            master_footer: String::new(),
            slides: vec![s],
            active_slide: 0,
            next_id: 2,
        };
        deck.promote_all_text_to_boxes();
        deck
    }

    pub fn sample_bharat_deck() -> Self {
        let mut s1 = Slide::new(1, SlideLayout::Title, "Bharat Office Suite");
        s1.subtitle = "PowerPoint-Style UI · LibreOffice Impress Backend · DeckCraft Shortcuts".into();
        s1.notes = "Welcome slide — introduce hybrid LibreOffice Impress architecture.".into();
        s1.accent_hex = "#C43E1C".into();

        let mut s2 = Slide::new(2, SlideLayout::TitleAndContent, "Key Capabilities");
        s2.bullets = vec![
            "Pure LibreOffice Impress backend for .odp / .ppt / .pptx & PDF".into(),
            "DeckCraft keyboard shortcuts: F5, Shift+F5, Ctrl+D, Ctrl+[/], Ctrl+Alt+G".into(),
            "Shapes, tables, charts, transitions (incl. Morph), animations & notes".into(),
        ];
        s2.transition = TransitionKind::Push;

        let mut s3 = Slide::new(3, SlideLayout::SectionHeader, "Live Roadmap");
        s3.subtitle = "Writer · Calc · Slides · Notes · Mail · Base".into();
        s3.transition = TransitionKind::Morph;
        s3.elements.push(SlideElement::new(4, ShapeKind::RoundedRect, 0.12, 0.64, 0.22, 0.14, "Bharat Slides Engine"));
        s3.elements.push(SlideElement::new(5, ShapeKind::RightArrow, 0.37, 0.67, 0.08, 0.08, ""));
        s3.elements.push(SlideElement::new(6, ShapeKind::RoundedRect, 0.48, 0.64, 0.22, 0.14, "Fluent UI"));
        s3.elements.push(SlideElement::new(7, ShapeKind::RightArrow, 0.73, 0.67, 0.08, 0.08, ""));
        s3.elements.push(SlideElement::new(8, ShapeKind::RoundedRect, 0.84, 0.64, 0.12, 0.14, "PPTX"));

        let mut deck = Self {
            title: "Bharat_Office_Overview.pptx".into(),
            theme_name: "PowerPoint Coral".into(),
            bg_hex: "#FFFFFF".into(),
            accent_hex: "#C43E1C".into(),
            slide_size: SlideSize::Widescreen16x9,
            master_footer: String::new(),
            slides: vec![s1, s2, s3],
            active_slide: 0,
            next_id: 9,
        };
        deck.promote_all_text_to_boxes();
        deck
    }

    /// Promote all slides' static text (`title`, `subtitle`, `bullets`) into real editable `TextBox` elements.
    pub fn promote_all_text_to_boxes(&mut self) {
        let mut next = self.next_id;
        let mut alloc = || {
            let id = next;
            next += 1;
            id
        };
        for s in &mut self.slides {
            s.promote_text_to_boxes(&mut alloc);
        }
        self.next_id = next;
    }

    pub fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// True if `bg_hex` is visually dark using standard relative luminance.
    fn is_dark_hex(hex: &str) -> bool {
        let h = hex.trim().trim_start_matches('#');
        if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return false;
        }
        let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(255) as f32;
        let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(255) as f32;
        let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(255) as f32;
        0.2126 * r + 0.7152 * g + 0.0722 * b < 128.0
    }

    fn is_placeholder_text(s: &str) -> bool {
        let t = s.trim();
        t.is_empty()
            || matches!(
                t,
                "New Slide"
                    | "Click to add title"
                    | "Click to add subtitle"
                    | "Click to add text"
                    | "Click to add caption"
                    | "Left column"
                    | "Right column"
                    | "Heading A"
                    | "Heading B"
                    | "Item 1\nItem 2"
                    | "Insert Picture (Insert → Picture)"
            )
    }

    fn make_text_el(
        id: u32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        text: String,
        font_size: f32,
        bold: bool,
        list_level: u8,
        color_hex: &str,
        align: TextAlign,
    ) -> SlideElement {
        let mut el = SlideElement::new(id, ShapeKind::TextBox, x, y, w, h, text);
        el.font_size = font_size;
        el.bold = bold;
        el.list_level = list_level;
        el.text_color_hex = Some(color_hex.into());
        el.align = align;
        el
    }

    /// Build the canonical PowerPoint-grade element set for a given [`SlideLayout`].
    pub fn build_layout_elements(
        layout: SlideLayout,
        bg_hex: &str,
        accent_hex: &str,
        existing_title: Option<String>,
        existing_body: Option<String>,
        alloc_id: &mut impl FnMut() -> u32,
    ) -> Vec<SlideElement> {
        let dark = Self::is_dark_hex(bg_hex);
        let title_col = if dark { "#F8FAFC" } else { "#0F172A" };
        let body_col = if dark { "#CBD5E1" } else { "#334155" };
        let title_txt = existing_title
            .filter(|t| !Self::is_placeholder_text(t))
            .unwrap_or_else(|| "Click to add title".into());
        let body_txt = existing_body.filter(|t| !Self::is_placeholder_text(t));
        let mut out = Vec::new();

        match layout {
            SlideLayout::Title => {
                out.push(Self::make_text_el(
                    alloc_id(), 0.08, 0.28, 0.84, 0.16,
                    title_txt, 38.0, true, 0, title_col, TextAlign::Center,
                ));
                out.push(Self::make_text_el(
                    alloc_id(), 0.12, 0.48, 0.76, 0.11,
                    body_txt.unwrap_or_else(|| "Click to add subtitle".into()),
                    18.0, false, 0, body_col, TextAlign::Center,
                ));
            }
            SlideLayout::SectionHeader => {
                let mut bar = SlideElement::new(alloc_id(), ShapeKind::Rect, 0.065, 0.31, 0.10, 0.015, "");
                bar.fill_hex = Some(accent_hex.into());
                out.push(bar);
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.34, 0.87, 0.15,
                    title_txt, 34.0, true, 0, title_col, TextAlign::Left,
                ));
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.50, 0.72, 0.11,
                    body_txt.unwrap_or_else(|| "Click to add subtitle".into()),
                    16.5, false, 0, body_col, TextAlign::Left,
                ));
            }
            SlideLayout::TitleAndContent => {
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.08, 0.87, 0.12,
                    title_txt, 26.0, true, 0, title_col, TextAlign::Left,
                ));
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.26, 0.87, 0.60,
                    body_txt.unwrap_or_else(|| "Click to add text".into()),
                    16.5, false, 1, title_col, TextAlign::Left,
                ));
            }
            SlideLayout::TwoContent => {
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.08, 0.87, 0.12,
                    title_txt, 26.0, true, 0, title_col, TextAlign::Left,
                ));
                let (left_txt, right_txt) = match body_txt {
                    Some(b) => {
                        let lines: Vec<&str> = b.lines().collect();
                        let mid = lines.len().div_ceil(2);
                        let l = lines[..mid].join("\n");
                        let r = lines[mid..].join("\n");
                        (
                            if l.is_empty() { "Click to add text".into() } else { l },
                            if r.is_empty() { "Click to add text".into() } else { r },
                        )
                    }
                    None => ("Click to add text".into(), "Click to add text".into()),
                };
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.26, 0.415, 0.60,
                    left_txt, 16.0, false, 1, title_col, TextAlign::Left,
                ));
                out.push(Self::make_text_el(
                    alloc_id(), 0.52, 0.26, 0.415, 0.60,
                    right_txt, 16.0, false, 1, title_col, TextAlign::Left,
                ));
            }
            SlideLayout::Comparison => {
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.08, 0.87, 0.11,
                    title_txt, 26.0, true, 0, title_col, TextAlign::Left,
                ));
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.22, 0.415, 0.08,
                    "Heading A".into(), 17.5, true, 0, accent_hex, TextAlign::Left,
                ));
                out.push(Self::make_text_el(
                    alloc_id(), 0.52, 0.22, 0.415, 0.08,
                    "Heading B".into(), 17.5, true, 0, accent_hex, TextAlign::Left,
                ));
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.31, 0.415, 0.55,
                    body_txt.unwrap_or_else(|| "Click to add text".into()),
                    15.5, false, 1, title_col, TextAlign::Left,
                ));
                out.push(Self::make_text_el(
                    alloc_id(), 0.52, 0.31, 0.415, 0.55,
                    "Click to add text".into(), 15.5, false, 1, title_col, TextAlign::Left,
                ));
            }
            SlideLayout::TitleOnly => {
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.08, 0.87, 0.13,
                    title_txt, 28.0, true, 0, title_col, TextAlign::Left,
                ));
            }
            SlideLayout::PictureWithCaption => {
                let mut frame = SlideElement::new(
                    alloc_id(),
                    ShapeKind::RoundedRect,
                    0.40,
                    0.10,
                    0.535,
                    0.74,
                    "Insert Picture (Insert → Picture)",
                );
                frame.fill_hex = Some(if dark { "#1E293B" } else { "#F1F5F9" }.into());
                frame.stroke_hex = Some(accent_hex.into());
                frame.stroke_width = 1.5;
                frame.text_color_hex = Some(body_col.into());
                frame.font_size = 13.0;
                out.push(frame);
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.18, 0.30, 0.16,
                    title_txt, 24.0, true, 0, title_col, TextAlign::Left,
                ));
                out.push(Self::make_text_el(
                    alloc_id(), 0.065, 0.38, 0.30, 0.36,
                    body_txt.unwrap_or_else(|| "Click to add caption".into()),
                    14.5, false, 0, body_col, TextAlign::Left,
                ));
            }
            SlideLayout::Blank => {}
        }
        out
    }

    /// Re-apply a [`SlideLayout`] to an existing slide: rearranges text placeholders while
    /// preserving real user title/body text and keeping custom shapes, images, tables, and charts.
    pub fn apply_layout(&mut self, idx: usize, layout: SlideLayout) -> bool {
        let Some(slide) = self.slides.get(idx) else {
            return false;
        };
        let bg_hex = slide.bg_hex.clone();
        let accent_hex = slide.accent_hex.clone();

        let mut preserved_media = Vec::new();
        let mut preserved_user_texts = Vec::new();
        let mut user_texts: Vec<String> = Vec::new();
        let mut title_fallback: Option<String> = None;

        for el in &slide.elements {
            if el.is_footer {
                preserved_media.push(el.clone());
                continue;
            }
            let is_placeholder_frame = el.kind == ShapeKind::RoundedRect
                && el.text.trim() == "Insert Picture (Insert → Picture)";
            let is_section_bar = el.kind == ShapeKind::Rect
                && el.text.is_empty()
                && el.h <= 0.025
                && el.w <= 0.15;
            if is_placeholder_frame || is_section_bar {
                continue;
            }
            if el.kind == ShapeKind::TextBox {
                if Self::is_placeholder_text(&el.text) {
                    if title_fallback.is_none() && el.text.trim() == "New Slide" {
                        title_fallback = Some(el.text.clone());
                    }
                    continue;
                }
                user_texts.push(el.text.clone());
                preserved_user_texts.push(el.clone());
            } else {
                preserved_media.push(el.clone());
            }
        }

        let existing_title = if !user_texts.is_empty() {
            Some(user_texts.remove(0))
        } else {
            title_fallback
        };
        let existing_body = if !user_texts.is_empty() {
            Some(user_texts.join("\n"))
        } else {
            None
        };

        let mut next = self.next_id;
        let mut alloc = || {
            let eid = next;
            next += 1;
            eid
        };
        let mut next_els = Self::build_layout_elements(
            layout,
            &bg_hex,
            &accent_hex,
            existing_title,
            existing_body,
            &mut alloc,
        );
        self.next_id = next;

        // Switching to Blank drops untouched placeholders while preserving user text boxes & media.
        if layout == SlideLayout::Blank {
            next_els.clear();
            next_els.append(&mut preserved_user_texts);
        }
        next_els.append(&mut preserved_media);

        if let Some(slide) = self.slides.get_mut(idx) {
            slide.layout = layout;
            slide.title.clear();
            slide.subtitle.clear();
            slide.bullets.clear();
            slide.elements = next_els;
            true
        } else {
            false
        }
    }

    pub fn add_slide(&mut self, layout: SlideLayout, title: impl Into<String>) -> usize {
        let id = self.alloc_id();
        let mut s = Slide::new(id, layout, "");
        s.bg_hex = self.bg_hex.clone();
        s.accent_hex = self.accent_hex.clone();
        let t_str = title.into();
        let existing_title = if Self::is_placeholder_text(&t_str) { None } else { Some(t_str) };
        let mut next = self.next_id;
        let mut alloc = || {
            let eid = next;
            next += 1;
            eid
        };
        s.elements = Self::build_layout_elements(
            layout,
            &s.bg_hex,
            &s.accent_hex,
            existing_title,
            None,
            &mut alloc,
        );
        self.next_id = next;
        let insert_at = (self.active_slide + 1).min(self.slides.len());
        self.slides.insert(insert_at, s);
        self.active_slide = insert_at;
        insert_at
    }

    pub fn duplicate_slide(&mut self, idx: usize) -> Option<usize> {
        let mut copy = self.slides.get(idx)?.clone();
        copy.id = self.alloc_id();
        for el in &mut copy.elements {
            el.id = self.alloc_id();
        }
        let insert_at = idx + 1;
        self.slides.insert(insert_at, copy);
        self.active_slide = insert_at;
        Some(insert_at)
    }

    pub fn delete_slide(&mut self, idx: usize) -> bool {
        if self.slides.len() <= 1 || idx >= self.slides.len() {
            return false;
        }
        self.slides.remove(idx);
        if self.active_slide >= self.slides.len() {
            self.active_slide = self.slides.len() - 1;
        }
        true
    }

    pub fn move_slide(&mut self, from: usize, to: usize) -> bool {
        if from >= self.slides.len() || to >= self.slides.len() || from == to {
            return false;
        }
        let s = self.slides.remove(from);
        self.slides.insert(to, s);
        self.active_slide = to;
        true
    }

    /// Apply Slide Master styling across every slide in the deck.
    pub fn apply_master(&mut self, bg_hex: &str, accent_hex: &str, footer: &str) {
        self.bg_hex = bg_hex.to_string();
        self.accent_hex = accent_hex.to_string();
        self.master_footer = footer.to_string();
        for s in &mut self.slides {
            s.bg_hex = bg_hex.to_string();
            s.bg_gradient_end_hex = None;
            s.accent_hex = accent_hex.to_string();
        }
    }

    pub fn apply_theme(&mut self, preset: SlideThemePreset) {
        self.theme_name = preset.name.into();
        self.bg_hex = preset.bg_hex.into();
        self.accent_hex = preset.accent_hex.into();
        for s in &mut self.slides {
            s.bg_hex = preset.bg_hex.into();
            s.bg_gradient_end_hex = None;
            s.accent_hex = preset.accent_hex.into();
            for el in &mut s.elements {
                if el.kind == ShapeKind::TextBox {
                    el.text_color_hex = Some(preset.text_hex.into());
                }
            }
        }
    }

    pub fn add_element(&mut self, slide_idx: usize, kind: ShapeKind, text: impl Into<String>) -> Option<u32> {
        let id = self.alloc_id();
        let s = self.slides.get_mut(slide_idx)?;
        let offset = (s.elements.len() % 5) as f32 * 0.03;
        let (w, h) = match kind {
            ShapeKind::Line | ShapeKind::Connector => (0.28, 0.04),
            ShapeKind::Table => (0.48, 0.28),
            ShapeKind::Chart => (0.46, 0.34),
            ShapeKind::SmartArt => (0.68, 0.44),
            ShapeKind::TextBox => (0.36, 0.14),
            ShapeKind::Picture => (0.34, 0.26),
            _ => (0.22, 0.14),
        };
        let mut el = SlideElement::new(id, kind, 0.14 + offset, 0.34 + offset, w, h, text);
        if !matches!(kind, ShapeKind::TextBox | ShapeKind::Table | ShapeKind::Chart | ShapeKind::SmartArt | ShapeKind::Picture) {
            el.fill_hex = Some(s.accent_hex.clone());
        }
        s.elements.push(el);
        Some(id)
    }

    pub fn add_comment(&mut self, slide_idx: usize, author: impl Into<String>, text: impl Into<String>) -> Option<u32> {
        let id = self.alloc_id();
        let s = self.slides.get_mut(slide_idx)?;
        s.comments.push(SlideComment {
            id,
            author: author.into(),
            text: text.into(),
            resolved: false,
        });
        Some(id)
    }

    pub fn visible_count(&self) -> usize {
        self.slides.iter().filter(|s| !s.hidden).count()
    }

    /// Total rehearsed presentation duration across all slides in milliseconds.
    pub fn total_rehearse_ms(&self) -> u32 {
        self.slides
            .iter()
            .fold(0u32, |acc, s| acc.saturating_add(s.rehearse_ms))
    }

    pub fn next_visible_slide(&self, from: usize) -> Option<usize> {
        self.slides
            .iter()
            .enumerate()
            .skip(from.saturating_add(1))
            .find(|(_, s)| !s.hidden)
            .map(|(i, _)| i)
    }

    pub fn prev_visible_slide(&self, from: usize) -> Option<usize> {
        self.slides
            .iter()
            .enumerate()
            .take(from)
            .rev()
            .find(|(_, s)| !s.hidden)
            .map(|(i, _)| i)
    }

    pub fn first_visible_slide(&self) -> usize {
        self.slides.iter().position(|s| !s.hidden).unwrap_or(0)
    }

    pub fn last_visible_slide(&self) -> usize {
        self.slides
            .iter()
            .rposition(|s| !s.hidden)
            .unwrap_or_else(|| self.slides.len().saturating_sub(1))
    }
}
