//! Tricolour-anchored themes, semantic color palettes, and WCAG 2.1 contrast utilities.

use egui::{Color32, CornerRadius, Shadow, Stroke, Vec2};
use serde::{Deserialize, Serialize};

/// Canonical Indian Tricolour brand constants.
pub const SAFFRON: Color32 = Color32::from_rgb(0xFF, 0x99, 0x33);
pub const TRICOLOUR_WHITE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const INDIA_GREEN: Color32 = Color32::from_rgb(0x13, 0x88, 0x08);
pub const ASHOKA_NAVY: Color32 = Color32::from_rgb(0x00, 0x00, 0x80);
pub const DEEP_NAVY: Color32 = Color32::from_rgb(0x0B, 0x25, 0x61);

/// Named themes selectable live across all Bharat Office suite apps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BharatTheme {
    /// Signature Tricolour light edition: Ashoka Navy header + 3px Tricolour top stripe + Saffron active accent.
    BharatTiranga,
    /// Deep royal blue corporate edition with subtle saffron spark.
    AshokaRoyal,
    /// Classic Microsoft Word 365 blue compatibility look.
    OfficeBlue,
    /// Warm saffron-bronze editorial light theme.
    SaffronDusk,
    /// India Green accent theme tailored for spreadsheets / Bharat Calc.
    IndiaGreen,
    /// Balanced steel-blue slate inspired by ONLYOFFICE.
    OnlyOfficeSteel,
    /// Deep midnight navy dark mode with muted saffron & emerald accents (default).
    #[default]
    ObsidianTiranga,
    /// Pure black high-contrast accessibility mode.
    HighContrast,
}

impl BharatTheme {
    pub const ALL: [BharatTheme; 8] = [
        BharatTheme::BharatTiranga,
        BharatTheme::AshokaRoyal,
        BharatTheme::OfficeBlue,
        BharatTheme::SaffronDusk,
        BharatTheme::IndiaGreen,
        BharatTheme::OnlyOfficeSteel,
        BharatTheme::ObsidianTiranga,
        BharatTheme::HighContrast,
    ];

    pub fn code(self) -> &'static str {
        match self {
            BharatTheme::BharatTiranga => "bharat_tiranga",
            BharatTheme::AshokaRoyal => "ashoka_royal",
            BharatTheme::OfficeBlue => "office_blue",
            BharatTheme::SaffronDusk => "saffron_dusk",
            BharatTheme::IndiaGreen => "india_green",
            BharatTheme::OnlyOfficeSteel => "onlyoffice_steel",
            BharatTheme::ObsidianTiranga => "obsidian_tiranga",
            BharatTheme::HighContrast => "high_contrast",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        let norm = s.trim().to_ascii_lowercase().replace('-', "_");
        Self::ALL.into_iter().find(|t| t.code() == norm)
    }

    pub fn label(self) -> &'static str {
        match self {
            BharatTheme::BharatTiranga => "Bharat Tiranga",
            BharatTheme::AshokaRoyal => "Ashoka Royal",
            BharatTheme::OfficeBlue => "Office Blue",
            BharatTheme::SaffronDusk => "Saffron Dusk",
            BharatTheme::IndiaGreen => "India Green",
            BharatTheme::OnlyOfficeSteel => "ONLYOFFICE Steel",
            BharatTheme::ObsidianTiranga => "Obsidian Tiranga",
            BharatTheme::HighContrast => "High Contrast",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            BharatTheme::BharatTiranga => "Ashoka Navy · Tricolour stripe · Saffron focus · Floating white card",
            BharatTheme::AshokaRoyal => "Royal Indigo gradient · Crisp slate desk · Corporate precision",
            BharatTheme::OfficeBlue => "Classic Word 365 blue chrome · Familiar neutral workspace",
            BharatTheme::SaffronDusk => "Warm ivory paper chrome · Terracotta & bronze accents",
            BharatTheme::IndiaGreen => "Deep emerald header · Crisp ledger feel (great for Calc)",
            BharatTheme::OnlyOfficeSteel => "Neutral steel-blue slate inspired by ONLYOFFICE",
            BharatTheme::ObsidianTiranga => "Midnight navy dark studio · Low-glare saffron & green highlights",
            BharatTheme::HighContrast => "Pure black & crisp white borders · Maximum legibility",
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn palette(self) -> Palette {
        match self {
            BharatTheme::BharatTiranga => Palette {
                is_dark: false,
                show_tricolour: true,
                header_top: rgb(0x09, 0x1F, 0x52),
                header_bottom: rgb(0x0F, 0x33, 0x7D),
                header_ink: rgb(0xFF, 0xFF, 0xFF),
                header_muted: rgb(0xD2, 0xDE, 0xF5),
                saffron: SAFFRON,
                green: INDIA_GREEN,
                desk: rgb(0xEA, 0xED, 0xF3),
                card: rgb(0xFF, 0xFF, 0xFF),
                card_alt: rgb(0xF5, 0xF7, 0xFB),
                card_hover: rgb(0xE8, 0xEE, 0xF9),
                border: rgb(0xD0, 0xD8, 0xE6),
                divider: rgb(0xE3, 0xE8, 0xF0),
                ink: rgb(0x13, 0x1C, 0x2E),
                ink_muted: rgb(0x4A, 0x56, 0x6B),
                accent: rgb(0x0F, 0x33, 0x7D),
                accent_soft: rgb(0xE8, 0xEE, 0xFA),
                accent_ink: rgb(0xFF, 0xFF, 0xFF),
                success: INDIA_GREEN,
                on_success: rgb(0xFF, 0xFF, 0xFF),
                warning: rgb(0xA6, 0x4C, 0x00),
                on_warning: rgb(0x1A, 0x12, 0x05),
                saffron_text: rgb(0x9A, 0x4D, 0x00),
                danger: rgb(0xC6, 0x28, 0x28),
                status_bg: rgb(0x0C, 0x27, 0x63),
                status_ink: rgb(0xF5, 0xF8, 0xFD),
                shadow: Color32::from_black_alpha(26),
            },
            BharatTheme::AshokaRoyal => Palette {
                is_dark: false,
                show_tricolour: true,
                header_top: rgb(0x0B, 0x2F, 0x73),
                header_bottom: rgb(0x18, 0x4E, 0xB3),
                header_ink: rgb(0xFF, 0xFF, 0xFF),
                header_muted: rgb(0xD4, 0xE1, 0xF7),
                saffron: SAFFRON,
                green: INDIA_GREEN,
                desk: rgb(0xE5, 0xE9, 0xF1),
                card: rgb(0xFF, 0xFF, 0xFF),
                card_alt: rgb(0xF3, 0xF5, 0xFA),
                card_hover: rgb(0xE6, 0xEC, 0xF7),
                border: rgb(0xCD, 0xD6, 0xE5),
                divider: rgb(0xE0, 0xE6, 0xF0),
                ink: rgb(0x16, 0x1E, 0x2E),
                ink_muted: rgb(0x4E, 0x5B, 0x70),
                accent: rgb(0x18, 0x4E, 0xB3),
                accent_soft: rgb(0xE6, 0xEE, 0xFB),
                accent_ink: rgb(0xFF, 0xFF, 0xFF),
                success: INDIA_GREEN,
                on_success: rgb(0xFF, 0xFF, 0xFF),
                warning: rgb(0x9E, 0x47, 0x06),
                on_warning: rgb(0x1A, 0x12, 0x05),
                saffron_text: rgb(0x9A, 0x4D, 0x00),
                danger: rgb(0xB9, 0x1C, 0x1C),
                status_bg: rgb(0x10, 0x38, 0x82),
                status_ink: rgb(0xF4, 0xF7, 0xFC),
                shadow: Color32::from_black_alpha(26),
            },
            BharatTheme::OfficeBlue => Palette {
                is_dark: false,
                show_tricolour: false,
                header_top: rgb(0x18, 0x5A, 0xBD),
                header_bottom: rgb(0x18, 0x5A, 0xBD),
                header_ink: rgb(0xFF, 0xFF, 0xFF),
                header_muted: rgb(0xD6, 0xE4, 0xFA),
                saffron: rgb(0x60, 0xA5, 0xFA),
                green: rgb(0x10, 0x7C, 0x41),
                desk: rgb(0xE3, 0xE2, 0xE0),
                card: rgb(0xFA, 0xF9, 0xF8),
                card_alt: rgb(0xF3, 0xF2, 0xF1),
                card_hover: rgb(0xE7, 0xE5, 0xE4),
                border: rgb(0xD2, 0xD0, 0xCE),
                divider: rgb(0xE1, 0xDF, 0xDD),
                ink: rgb(0x20, 0x1F, 0x1E),
                ink_muted: rgb(0x52, 0x50, 0x4E),
                accent: rgb(0x18, 0x5A, 0xBD),
                accent_soft: rgb(0xE6, 0xEF, 0xFB),
                accent_ink: rgb(0xFF, 0xFF, 0xFF),
                success: rgb(0x10, 0x7C, 0x41),
                on_success: rgb(0xFF, 0xFF, 0xFF),
                warning: rgb(0x9A, 0x5B, 0x00),
                on_warning: rgb(0x08, 0x11, 0x20),
                saffron_text: rgb(0x18, 0x5A, 0xBD),
                danger: rgb(0xC4, 0x2B, 0x1C),
                status_bg: rgb(0x18, 0x5A, 0xBD),
                status_ink: rgb(0xFF, 0xFF, 0xFF),
                shadow: Color32::from_black_alpha(24),
            },
            BharatTheme::SaffronDusk => Palette {
                is_dark: false,
                show_tricolour: true,
                header_top: rgb(0x6E, 0x33, 0x08),
                header_bottom: rgb(0x99, 0x4B, 0x0E),
                header_ink: rgb(0xFF, 0xFA, 0xF2),
                header_muted: rgb(0xF2, 0xDB, 0xC2),
                saffron: SAFFRON,
                green: INDIA_GREEN,
                desk: rgb(0xF1, 0xEA, 0xE0),
                card: rgb(0xFF, 0xFD, 0xF9),
                card_alt: rgb(0xF8, 0xF2, 0xE8),
                card_hover: rgb(0xEF, 0xE3, 0xD2),
                border: rgb(0xDC, 0xCE, 0xBA),
                divider: rgb(0xE9, 0xDE, 0xCE),
                ink: rgb(0x28, 0x1F, 0x17),
                ink_muted: rgb(0x5E, 0x4E, 0x3E),
                accent: rgb(0x99, 0x4B, 0x0E),
                accent_soft: rgb(0xFA, 0xEB, 0xD7),
                accent_ink: rgb(0xFF, 0xFF, 0xFF),
                success: INDIA_GREEN,
                on_success: rgb(0xFF, 0xFF, 0xFF),
                warning: rgb(0x9E, 0x47, 0x06),
                on_warning: rgb(0x1A, 0x12, 0x05),
                saffron_text: rgb(0x9A, 0x4D, 0x00),
                danger: rgb(0xB9, 0x1C, 0x1C),
                status_bg: rgb(0x5C, 0x2A, 0x07),
                status_ink: rgb(0xFF, 0xFA, 0xF2),
                shadow: Color32::from_black_alpha(22),
            },
            BharatTheme::IndiaGreen => Palette {
                is_dark: false,
                show_tricolour: true,
                header_top: rgb(0x0B, 0x4F, 0x1C),
                header_bottom: rgb(0x13, 0x7A, 0x2C),
                header_ink: rgb(0xFF, 0xFF, 0xFF),
                header_muted: rgb(0xDC, 0xF5, 0xE1),
                saffron: SAFFRON,
                green: rgb(0x22, 0xC5, 0x5E),
                desk: rgb(0xE7, 0xEE, 0xE8),
                card: rgb(0xFF, 0xFF, 0xFF),
                card_alt: rgb(0xF3, 0xF8, 0xF4),
                card_hover: rgb(0xE4, 0xF0, 0xE6),
                border: rgb(0xC6, 0xD8, 0xC9),
                divider: rgb(0xDC, 0xE8, 0xDE),
                ink: rgb(0x14, 0x24, 0x18),
                ink_muted: rgb(0x3F, 0x57, 0x45),
                accent: rgb(0x13, 0x7A, 0x2C),
                accent_soft: rgb(0xE2, 0xF4, 0xE6),
                accent_ink: rgb(0xFF, 0xFF, 0xFF),
                success: INDIA_GREEN,
                on_success: rgb(0xFF, 0xFF, 0xFF),
                warning: rgb(0x9E, 0x47, 0x06),
                on_warning: rgb(0x1A, 0x12, 0x05),
                saffron_text: rgb(0x9A, 0x4D, 0x00),
                danger: rgb(0xB9, 0x1C, 0x1C),
                status_bg: rgb(0x0D, 0x59, 0x20),
                status_ink: rgb(0xF2, 0xFB, 0xF4),
                shadow: Color32::from_black_alpha(24),
            },
            BharatTheme::OnlyOfficeSteel => Palette {
                is_dark: false,
                show_tricolour: false,
                header_top: rgb(0x38, 0x57, 0x7A),
                header_bottom: rgb(0x44, 0x69, 0x95),
                header_ink: rgb(0xFF, 0xFF, 0xFF),
                header_muted: rgb(0xE3, 0xEC, 0xF7),
                saffron: rgb(0xF9, 0x73, 0x16),
                green: rgb(0x16, 0xA3, 0x4A),
                desk: rgb(0xDC, 0xE0, 0xE6),
                card: rgb(0xFF, 0xFF, 0xFF),
                card_alt: rgb(0xF1, 0xF3, 0xF6),
                card_hover: rgb(0xE3, 0xE7, 0xED),
                border: rgb(0xC6, 0xCD, 0xD8),
                divider: rgb(0xDB, 0xE0, 0xE7),
                ink: rgb(0x1E, 0x25, 0x30),
                ink_muted: rgb(0x4F, 0x5B, 0x6C),
                accent: rgb(0x44, 0x69, 0x95),
                accent_soft: rgb(0xE6, 0xED, 0xF5),
                accent_ink: rgb(0xFF, 0xFF, 0xFF),
                success: rgb(0x15, 0x80, 0x3D),
                on_success: rgb(0xFF, 0xFF, 0xFF),
                warning: rgb(0x9E, 0x47, 0x06),
                on_warning: rgb(0x1A, 0x12, 0x05),
                saffron_text: rgb(0xA6, 0x42, 0x07),
                danger: rgb(0xB9, 0x1C, 0x1C),
                status_bg: rgb(0x38, 0x57, 0x7A),
                status_ink: rgb(0xFF, 0xFF, 0xFF),
                shadow: Color32::from_black_alpha(24),
            },
            BharatTheme::ObsidianTiranga => Palette {
                is_dark: true,
                show_tricolour: true,
                header_top: rgb(0x0A, 0x0E, 0x17),
                header_bottom: rgb(0x11, 0x18, 0x27),
                header_ink: rgb(0xF3, 0xF6, 0xFC),
                header_muted: rgb(0xA7, 0xB3, 0xC9),
                saffron: SAFFRON,
                green: rgb(0x2E, 0xC4, 0x5E),
                desk: rgb(0x0D, 0x11, 0x1A),
                card: rgb(0x18, 0x1F, 0x2E),
                card_alt: rgb(0x20, 0x29, 0x3B),
                card_hover: rgb(0x2A, 0x36, 0x4E),
                border: rgb(0x33, 0x41, 0x58),
                divider: rgb(0x28, 0x33, 0x47),
                ink: rgb(0xEF, 0xF3, 0xFA),
                ink_muted: rgb(0xA7, 0xB4, 0xCA),
                accent: rgb(0x4D, 0x8F, 0xFF),
                accent_soft: rgb(0x1B, 0x30, 0x54),
                accent_ink: rgb(0x08, 0x11, 0x20),
                success: rgb(0x2E, 0xC4, 0x5E),
                on_success: rgb(0x08, 0x11, 0x20),
                warning: SAFFRON,
                on_warning: rgb(0x1A, 0x12, 0x05),
                saffron_text: SAFFRON,
                danger: rgb(0xF8, 0x71, 0x71),
                status_bg: rgb(0x11, 0x16, 0x22),
                status_ink: rgb(0xE8, 0xEE, 0xF7),
                shadow: Color32::from_black_alpha(96),
            },
            BharatTheme::HighContrast => Palette {
                is_dark: true,
                show_tricolour: true,
                header_top: rgb(0x00, 0x00, 0x00),
                header_bottom: rgb(0x00, 0x00, 0x00),
                header_ink: rgb(0xFF, 0xFF, 0xFF),
                header_muted: rgb(0xEE, 0xEE, 0xEE),
                saffron: rgb(0xFF, 0xB3, 0x00),
                green: rgb(0x3C, 0xE6, 0x5C),
                desk: rgb(0x00, 0x00, 0x00),
                card: rgb(0x0A, 0x0A, 0x0A),
                card_alt: rgb(0x16, 0x16, 0x16),
                card_hover: rgb(0x28, 0x28, 0x28),
                border: rgb(0xFF, 0xFF, 0xFF),
                divider: rgb(0x9E, 0x9E, 0x9E),
                ink: rgb(0xFF, 0xFF, 0xFF),
                ink_muted: rgb(0xE5, 0xE5, 0xE5),
                accent: rgb(0x60, 0xA5, 0xFA),
                accent_soft: rgb(0x10, 0x2A, 0x54),
                accent_ink: rgb(0x00, 0x00, 0x00),
                success: rgb(0x3C, 0xE6, 0x5C),
                on_success: rgb(0x00, 0x00, 0x00),
                warning: rgb(0xFF, 0xD4, 0x00),
                on_warning: rgb(0x00, 0x00, 0x00),
                saffron_text: rgb(0xFF, 0xB3, 0x00),
                danger: rgb(0xFF, 0x6B, 0x6B),
                status_bg: rgb(0x00, 0x00, 0x00),
                status_ink: rgb(0xFF, 0xFF, 0xFF),
                shadow: Color32::TRANSPARENT,
            },
        }
    }
}

/// Complete semantic color tokens resolved from a [`BharatTheme`].
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub is_dark: bool,
    pub show_tricolour: bool,
    pub header_top: Color32,
    pub header_bottom: Color32,
    pub header_ink: Color32,
    pub header_muted: Color32,
    pub saffron: Color32,
    pub green: Color32,
    pub desk: Color32,
    pub card: Color32,
    pub card_alt: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub divider: Color32,
    pub ink: Color32,
    pub ink_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_ink: Color32,
    pub success: Color32,
    pub on_success: Color32,
    pub warning: Color32,
    pub on_warning: Color32,
    pub saffron_text: Color32,
    pub danger: Color32,
    pub status_bg: Color32,
    pub status_ink: Color32,
    pub shadow: Color32,
}

impl Palette {
    pub fn apply_to_ctx(&self, ctx: &egui::Context) {
        let mut style = (*ctx.global_style()).clone();
        let v = &mut style.visuals;
        *v = if self.is_dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.dark_mode = self.is_dark;
        v.panel_fill = self.desk;
        v.window_fill = self.card;
        v.extreme_bg_color = self.desk;
        v.faint_bg_color = self.card_alt;
        v.override_text_color = Some(self.ink);
        v.window_stroke = Stroke::new(1.0, self.border);
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(10);
        v.selection.bg_fill = self.accent_soft;
        v.selection.stroke = Stroke::new(1.0, self.accent);
        v.widgets.noninteractive.bg_fill = self.card;
        v.widgets.noninteractive.weak_bg_fill = self.card;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.divider);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.ink);
        v.widgets.inactive.bg_fill = self.card_alt;
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, self.ink);
        v.widgets.inactive.corner_radius = CornerRadius::same(7);
        v.widgets.hovered.bg_fill = self.card_hover;
        v.widgets.hovered.weak_bg_fill = self.card_hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, self.border);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, self.ink);
        v.widgets.hovered.corner_radius = CornerRadius::same(7);
        v.widgets.active.bg_fill = self.accent_soft;
        v.widgets.active.weak_bg_fill = self.accent_soft;
        v.widgets.active.bg_stroke = Stroke::new(1.0, self.accent);
        v.widgets.active.fg_stroke = Stroke::new(1.0, self.ink);
        v.widgets.active.corner_radius = CornerRadius::same(7);
        v.widgets.open.bg_fill = self.card_hover;
        v.widgets.open.weak_bg_fill = self.card_hover;
        v.widgets.open.bg_stroke = Stroke::new(1.0, self.accent);
        v.widgets.open.fg_stroke = Stroke::new(1.0, self.ink);
        v.widgets.open.corner_radius = CornerRadius::same(7);
        v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: self.shadow };
        v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: self.shadow };
        style.spacing.item_spacing = Vec2::new(6.0, 5.0);
        style.spacing.button_padding = Vec2::new(9.0, 5.0);
        ctx.set_global_style(style);
    }
}

/// WCAG 2.1 relative luminance.
pub fn relative_luminance(c: Color32) -> f32 {
    let ch = |v: u8| {
        let s = f32::from(v) / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// WCAG 2.1 contrast ratio between two opaque colors (1.0..=21.0).
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_themes_round_trip_and_cycle() {
        for t in BharatTheme::ALL {
            assert_eq!(BharatTheme::from_code(t.code()), Some(t));
        }
        assert_eq!(BharatTheme::from_code("nope"), None);
        let mut cur = BharatTheme::BharatTiranga;
        for _ in 0..BharatTheme::ALL.len() {
            cur = cur.next();
        }
        assert_eq!(cur, BharatTheme::BharatTiranga);
    }

    #[test]
    fn all_themes_pass_wcag_aa_contrast() {
        for t in BharatTheme::ALL {
            let p = t.palette();
            assert!(contrast_ratio(p.ink, p.card) >= 4.5, "{} ink/card", t.label());
            assert!(contrast_ratio(p.ink_muted, p.card) >= 4.5, "{} muted/card", t.label());
            assert!(contrast_ratio(p.header_ink, p.header_top) >= 4.5, "{} header", t.label());
            assert!(contrast_ratio(p.header_muted, p.header_bottom) >= 4.5, "{} header_muted", t.label());
            assert!(contrast_ratio(p.status_ink, p.status_bg) >= 4.5, "{} status", t.label());
            assert!(contrast_ratio(p.accent_ink, p.accent) >= 4.5, "{} accent_ink/accent", t.label());
            assert!(contrast_ratio(p.on_success, p.success) >= 4.5, "{} on_success/success", t.label());
            assert!(contrast_ratio(p.on_warning, p.saffron) >= 4.5, "{} on_warning/saffron", t.label());
            assert!(contrast_ratio(p.saffron_text, p.card) >= 4.5, "{} saffron_text/card", t.label());
            assert!(contrast_ratio(p.success, p.card) >= 4.5, "{} success/card", t.label());
            assert!(contrast_ratio(p.warning, p.card) >= 4.5, "{} warning/card", t.label());
            assert!(contrast_ratio(p.danger, p.card) >= 4.5, "{} danger/card", t.label());
        }
    }
}
