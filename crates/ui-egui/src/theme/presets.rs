//! Bharat Office custom MS Office 365–inspired theme definitions and design tokens.
//!
//! Produces real [`craft::theme::ThemeDef`] objects consumed by `craft-ui`'s `ThemeScope`, so
//! every ribbon tab, button, menu, dialog, Backstage page, title bar, and status bar re-skins
//! natively (not just `egui::Visuals`).
//!
//! Saved values round-trip cleanly in `ui.json`; unknown strings fall back to
//! [`ThemePreset::ClassicLight`] (Bharat Office's signature MS Office Word Blue look).

use std::sync::{Arc, OnceLock};

use egui::Color32;

/// Named interface theme presets available in View › Interface Theme and File › Options › General.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "String", into = "String")]
pub enum ThemePreset {
    System,
    /// Bharat Office default: MS Office / Word Blue title & status bars with crisp white Fluent ribbon.
    #[default]
    ClassicLight,
    Light,
    ModernLight,
    Gray,
    Dark,
    ModernDark,
    ContrastDark,
}

impl ThemePreset {
    /// Menu order (matching View › Interface Theme).
    pub const ALL: [ThemePreset; 8] = [
        ThemePreset::System,
        ThemePreset::ClassicLight,
        ThemePreset::Light,
        ThemePreset::ModernLight,
        ThemePreset::Gray,
        ThemePreset::Dark,
        ThemePreset::ModernDark,
        ThemePreset::ContrastDark,
    ];

    /// Stable identifier used in `ui.json` and `ui.theme.preset`.
    pub fn code(self) -> &'static str {
        match self {
            ThemePreset::System => "system",
            ThemePreset::ClassicLight => "classic_light",
            ThemePreset::Light => "light",
            ThemePreset::ModernLight => "modern_light",
            ThemePreset::Gray => "gray",
            ThemePreset::Dark => "dark",
            ThemePreset::ModernDark => "modern_dark",
            ThemePreset::ContrastDark => "contrast_dark",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        let norm = code.trim().to_ascii_lowercase().replace('-', "_");
        Self::ALL.into_iter().find(|p| p.code() == norm)
    }

    /// Human-readable English label.
    pub fn label(self) -> &'static str {
        match self {
            ThemePreset::System => "Use system setting",
            ThemePreset::ClassicLight => "Office Blue (Classic)",
            ThemePreset::Light => "Colorful Light",
            ThemePreset::ModernLight => "Modern Light",
            ThemePreset::Gray => "Dark Gray",
            ThemePreset::Dark => "Black (Dark)",
            ThemePreset::ModernDark => "Modern Dark",
            ThemePreset::ContrastDark => "Contrast Dark",
        }
    }

    /// Cycle to the next theme preset (for `ui.theme.next`).
    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|p| *p == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    /// Map onto the legacy 3-value [`super::Appearance`] setting for compatibility.
    pub fn to_appearance(self) -> super::Appearance {
        match self {
            ThemePreset::System => super::Appearance::System,
            ThemePreset::ClassicLight | ThemePreset::Light | ThemePreset::ModernLight | ThemePreset::Gray => super::Appearance::Light,
            ThemePreset::Dark | ThemePreset::ModernDark | ThemePreset::ContrastDark => super::Appearance::Dark,
        }
    }

    /// Whether the active preset resolves to a dark workspace surface.
    pub fn resolves_dark(self, system_dark: bool) -> bool {
        match self {
            ThemePreset::System => system_dark,
            other => other.is_dark_variant(),
        }
    }

    /// Resolve concrete [`ThemeTokens`] given whether the OS prefers dark mode and the active accent.
    pub fn tokens(self, system_dark: bool, accent: AccentColor) -> ThemeTokens {
        let resolved = match self {
            ThemePreset::System if system_dark => ThemePreset::Dark,
            ThemePreset::System => ThemePreset::ClassicLight,
            other => other,
        };
        let accent_rgb = accent.rgb();
        let accent_ink = accent.ink(resolved.is_dark_variant());
        match resolved {
            // Signature MS Office 365 / Word Blue chrome: bold blue title & status bar,
            // crisp white ribbon cards, warm neutral Fluent desk backdrop.
            ThemePreset::ClassicLight | ThemePreset::System => ThemeTokens {
                is_dark: false,
                titlebar_bg: accent_rgb,
                ribbon_bg: rgb(0xF3, 0xF2, 0xF1),
                ribbon_card_bg: rgb(0xFF, 0xFF, 0xFF),
                canvas_backdrop: rgb(0xE1, 0xDF, 0xDD),
                surface: rgb(0xFF, 0xFF, 0xFF),
                surface_elevated: rgb(0xED, 0xEB, 0xE9),
                border: rgb(0xD1, 0xD1, 0xD1),
                text_primary: rgb(0x24, 0x24, 0x24),
                text_muted: rgb(0x52, 0x50, 0x4E),
                status_bar_bg: accent_rgb,
                accent: accent_rgb,
                accent_ink,
                selection_bg: mix(rgb(0xFF, 0xFF, 0xFF), accent_rgb, 0.16),
                accent_bars: true,
            },
            ThemePreset::Light => ThemeTokens {
                is_dark: false,
                titlebar_bg: rgb(0xF1, 0xF1, 0xF1),
                ribbon_bg: rgb(0xF8, 0xF8, 0xF8),
                ribbon_card_bg: rgb(0xFF, 0xFF, 0xFF),
                canvas_backdrop: rgb(0xE6, 0xE6, 0xE6),
                surface: rgb(0xFF, 0xFF, 0xFF),
                surface_elevated: rgb(0xF0, 0xF0, 0xF0),
                border: rgb(0xD4, 0xD4, 0xD8),
                text_primary: rgb(0x20, 0x1F, 0x1E),
                text_muted: rgb(0x52, 0x50, 0x4E),
                status_bar_bg: accent_rgb,
                accent: accent_rgb,
                accent_ink,
                selection_bg: mix(rgb(0xFF, 0xFF, 0xFF), accent_rgb, 0.16),
                accent_bars: false,
            },
            ThemePreset::ModernLight => ThemeTokens {
                is_dark: false,
                titlebar_bg: rgb(0xEB, 0xF2, 0xFA),
                ribbon_bg: rgb(0xF5, 0xF7, 0xFA),
                ribbon_card_bg: rgb(0xFF, 0xFF, 0xFF),
                canvas_backdrop: rgb(0xE3, 0xE7, 0xEE),
                surface: rgb(0xFF, 0xFF, 0xFF),
                surface_elevated: rgb(0xEA, 0xEE, 0xF5),
                border: rgb(0xCC, 0xD4, 0xE0),
                text_primary: rgb(0x18, 0x1D, 0x27),
                text_muted: rgb(0x47, 0x54, 0x67),
                status_bar_bg: rgb(0xEB, 0xF2, 0xFA),
                accent: accent_rgb,
                accent_ink,
                selection_bg: mix(rgb(0xFF, 0xFF, 0xFF), accent_rgb, 0.18),
                accent_bars: false,
            },
            ThemePreset::Gray => ThemeTokens {
                is_dark: false,
                titlebar_bg: rgb(0x48, 0x46, 0x44),
                ribbon_bg: rgb(0xD2, 0xD0, 0xCE),
                ribbon_card_bg: rgb(0xE1, 0xDF, 0xDD),
                canvas_backdrop: rgb(0xB3, 0xB0, 0xAD),
                surface: rgb(0xEA, 0xE8, 0xE6),
                surface_elevated: rgb(0xC8, 0xC6, 0xC4),
                border: rgb(0x97, 0x95, 0x93),
                text_primary: rgb(0x1B, 0x1A, 0x19),
                text_muted: rgb(0x3B, 0x3A, 0x39),
                status_bar_bg: rgb(0x48, 0x46, 0x44),
                accent: accent_rgb,
                accent_ink,
                selection_bg: mix(rgb(0xEA, 0xE8, 0xE6), accent_rgb, 0.22),
                accent_bars: true,
            },
            ThemePreset::Dark => ThemeTokens {
                is_dark: true,
                titlebar_bg: rgb(0x1F, 0x1F, 0x1F),
                ribbon_bg: rgb(0x29, 0x29, 0x29),
                ribbon_card_bg: rgb(0x33, 0x33, 0x33),
                canvas_backdrop: rgb(0x14, 0x14, 0x14),
                surface: rgb(0x26, 0x26, 0x26),
                surface_elevated: rgb(0x38, 0x38, 0x38),
                border: rgb(0x4A, 0x4A, 0x4A),
                text_primary: rgb(0xF5, 0xF5, 0xF5),
                text_muted: rgb(0xC2, 0xC2, 0xC2),
                status_bar_bg: rgb(0x1B, 0x1B, 0x1B),
                accent: accent_rgb,
                accent_ink,
                selection_bg: mix(rgb(0x29, 0x29, 0x29), accent_rgb, 0.38),
                accent_bars: true,
            },
            ThemePreset::ModernDark => ThemeTokens {
                is_dark: true,
                titlebar_bg: rgb(0x14, 0x19, 0x23),
                ribbon_bg: rgb(0x1D, 0x22, 0x2D),
                ribbon_card_bg: rgb(0x25, 0x2B, 0x38),
                canvas_backdrop: rgb(0x0F, 0x12, 0x18),
                surface: rgb(0x1B, 0x20, 0x2A),
                surface_elevated: rgb(0x2B, 0x32, 0x42),
                border: rgb(0x3B, 0x44, 0x56),
                text_primary: rgb(0xF3, 0xF4, 0xF6),
                text_muted: rgb(0xB2, 0xBA, 0xC6),
                status_bar_bg: rgb(0x11, 0x16, 0x1F),
                accent: accent_rgb,
                accent_ink,
                selection_bg: mix(rgb(0x1D, 0x22, 0x2D), accent_rgb, 0.40),
                accent_bars: true,
            },
            ThemePreset::ContrastDark => ThemeTokens {
                is_dark: true,
                titlebar_bg: rgb(0x00, 0x00, 0x00),
                ribbon_bg: rgb(0x0A, 0x0A, 0x0A),
                ribbon_card_bg: rgb(0x14, 0x14, 0x14),
                canvas_backdrop: rgb(0x00, 0x00, 0x00),
                surface: rgb(0x0A, 0x0A, 0x0A),
                surface_elevated: rgb(0x1F, 0x1F, 0x1F),
                border: rgb(0xFF, 0xFF, 0xFF),
                text_primary: rgb(0xFF, 0xFF, 0xFF),
                text_muted: rgb(0xE5, 0xE5, 0xE5),
                status_bar_bg: rgb(0x00, 0x00, 0x00),
                accent: accent_rgb,
                accent_ink,
                selection_bg: mix(rgb(0x00, 0x00, 0x00), accent_rgb, 0.45),
                accent_bars: true,
            },
        }
    }

    const fn is_dark_variant(self) -> bool {
        matches!(self, ThemePreset::Dark | ThemePreset::ModernDark | ThemePreset::ContrastDark)
    }

    /// Build a full `craft::theme::ThemeDef` so **every** `craft-ui` widget adopts Bharat Office's
    /// MS Office 365 / Fluent look (surfaces, borders, rounded corners, accent, text).
    pub fn craft_theme_def(self, system_dark: bool, accent: AccentColor) -> Arc<craft::theme::ThemeDef> {
        let t = self.tokens(system_dark, accent);
        build_craft_def("bharat.office.main", "Bharat Office", &t)
    }

    /// Build a dark-ink `craft::theme::ThemeDef` specifically for solid accent/dark title & status
    /// bars so labels, icons, AutoSave, QAT, and zoom controls render crisp white over Word Blue.
    pub fn craft_bar_theme_def(self, system_dark: bool, accent: AccentColor, bar_bg: Color32) -> Arc<craft::theme::ThemeDef> {
        let mut t = self.tokens(system_dark, accent);
        let dark_bar = relative_luminance(bar_bg) < 0.42;
        t.is_dark = dark_bar;
        t.titlebar_bg = bar_bg;
        t.status_bar_bg = bar_bg;
        t.ribbon_bg = bar_bg;
        t.surface = bar_bg;
        t.ribbon_card_bg = if dark_bar { mix(bar_bg, rgb(0xFF, 0xFF, 0xFF), 0.14) } else { mix(bar_bg, rgb(0x00, 0x00, 0x00), 0.06) };
        t.surface_elevated = if dark_bar { mix(bar_bg, rgb(0xFF, 0xFF, 0xFF), 0.22) } else { mix(bar_bg, rgb(0x00, 0x00, 0x00), 0.10) };
        t.border = if dark_bar { mix(bar_bg, rgb(0xFF, 0xFF, 0xFF), 0.28) } else { mix(bar_bg, rgb(0x00, 0x00, 0x00), 0.18) };
        t.text_primary = if dark_bar { rgb(0xFF, 0xFF, 0xFF) } else { rgb(0x1E, 0x1E, 0x1E) };
        t.text_muted = if dark_bar { rgb(0xE8, 0xEE, 0xF7) } else { rgb(0x4A, 0x4A, 0x4A) };
        build_craft_def("bharat.office.bar", "Bharat Office Bar", &t)
    }
}

impl From<String> for ThemePreset {
    fn from(s: String) -> Self {
        Self::from_code(&s).unwrap_or_default()
    }
}

impl From<ThemePreset> for String {
    fn from(p: ThemePreset) -> Self {
        p.code().to_string()
    }
}

/// Accent palette choices layered on top of any [`ThemePreset`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "String", into = "String")]
pub enum AccentColor {
    /// Signature Microsoft Word 365 blue (`#185ABD`).
    #[default]
    WordBlue,
    OnlyOfficeBlue,
    Emerald,
    Burgundy,
    Amber,
    Slate,
    Custom([u8; 3]),
}

impl AccentColor {
    pub const PRESETS: [AccentColor; 6] = [
        AccentColor::WordBlue,
        AccentColor::OnlyOfficeBlue,
        AccentColor::Emerald,
        AccentColor::Burgundy,
        AccentColor::Amber,
        AccentColor::Slate,
    ];

    pub const fn preset_code(self) -> Option<&'static str> {
        match self {
            AccentColor::WordBlue => Some("word_blue"),
            AccentColor::OnlyOfficeBlue => Some("onlyoffice_blue"),
            AccentColor::Emerald => Some("emerald"),
            AccentColor::Burgundy => Some("burgundy"),
            AccentColor::Amber => Some("amber"),
            AccentColor::Slate => Some("slate"),
            AccentColor::Custom(_) => None,
        }
    }

    pub fn code(self) -> String {
        match self.preset_code() {
            Some(s) => s.to_string(),
            None => match self {
                AccentColor::Custom([r, g, b]) => format!("#{r:02X}{g:02X}{b:02X}"),
                _ => "word_blue".into(),
            },
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        let trimmed = code.trim();
        let norm = trimmed.to_ascii_lowercase().replace('-', "_");
        match norm.as_str() {
            "word_blue" => Some(AccentColor::WordBlue),
            "onlyoffice_blue" => Some(AccentColor::OnlyOfficeBlue),
            "emerald" => Some(AccentColor::Emerald),
            "burgundy" => Some(AccentColor::Burgundy),
            "amber" => Some(AccentColor::Amber),
            "slate" => Some(AccentColor::Slate),
            _ => {
                let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
                if hex.len() == 6 && hex.is_ascii() {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    Some(AccentColor::Custom([r, g, b]))
                } else {
                    None
                }
            }
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AccentColor::WordBlue => "Office Word Blue",
            AccentColor::OnlyOfficeBlue => "ONLYOFFICE Blue",
            AccentColor::Emerald => "Excel Emerald",
            AccentColor::Burgundy => "Classic Burgundy",
            AccentColor::Amber => "Warm Amber",
            AccentColor::Slate => "Graphite Slate",
            AccentColor::Custom(_) => "Custom",
        }
    }

    pub fn rgb(self) -> Color32 {
        match self {
            AccentColor::WordBlue => rgb(0x18, 0x5A, 0xBD),
            AccentColor::OnlyOfficeBlue => rgb(0x44, 0x69, 0x95),
            AccentColor::Emerald => rgb(0x10, 0x7C, 0x41),
            AccentColor::Burgundy => rgb(0x8C, 0x2F, 0x48),
            AccentColor::Amber => rgb(0xB4, 0x69, 0x0E),
            AccentColor::Slate => rgb(0x4A, 0x55, 0x68),
            AccentColor::Custom([r, g, b]) => rgb(r, g, b),
        }
    }

    /// Higher-contrast ink variant of the accent for text/icons on light or dark backgrounds.
    pub fn ink(self, dark_surface: bool) -> Color32 {
        let base = self.rgb();
        if dark_surface { mix(base, rgb(0xFF, 0xFF, 0xFF), 0.35) } else { mix(base, rgb(0x00, 0x00, 0x00), 0.18) }
    }
}

impl From<String> for AccentColor {
    fn from(s: String) -> Self {
        Self::from_code(&s).unwrap_or_default()
    }
}

impl From<AccentColor> for String {
    fn from(a: AccentColor) -> Self {
        a.code()
    }
}

/// Complete resolved color palette applied to `craft-ui` tokens, egui visuals, ribbon, and bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeTokens {
    pub is_dark: bool,
    pub titlebar_bg: Color32,
    pub ribbon_bg: Color32,
    pub ribbon_card_bg: Color32,
    pub canvas_backdrop: Color32,
    pub surface: Color32,
    pub surface_elevated: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub status_bar_bg: Color32,
    pub accent: Color32,
    pub accent_ink: Color32,
    pub selection_bg: Color32,
    /// When true, the top title bar and bottom status bar render with solid accent/dark fills & white text.
    pub accent_bars: bool,
}

impl ThemeTokens {
    /// Apply these tokens onto an [`egui::Visuals`] instance for instant live theme switching.
    pub fn apply_to_visuals(&self, visuals: &mut egui::Visuals) {
        visuals.dark_mode = self.is_dark;
        visuals.panel_fill = self.ribbon_bg;
        visuals.window_fill = self.surface;
        visuals.extreme_bg_color = self.canvas_backdrop;
        visuals.faint_bg_color = self.surface_elevated;
        visuals.override_text_color = Some(self.text_primary);
        visuals.window_stroke = egui::Stroke::new(1.0, self.border);
        visuals.selection.bg_fill = self.selection_bg;
        visuals.selection.stroke = egui::Stroke::new(1.0, self.accent_ink);
        visuals.widgets.noninteractive.bg_fill = self.ribbon_bg;
        visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, self.text_primary);
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, self.border);
        visuals.widgets.inactive.bg_fill = self.ribbon_card_bg;
        visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, self.text_primary);
        visuals.widgets.hovered.bg_fill = self.surface_elevated;
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, self.accent);
        visuals.widgets.active.bg_fill = self.selection_bg;
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, self.accent_ink);
    }
}

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn build_craft_def(id: &str, name: &str, t: &ThemeTokens) -> Arc<craft::theme::ThemeDef> {
    let mode_key = if t.is_dark { "dark" } else { "light" };
    let on_accent = if relative_luminance(t.accent) < 0.45 { "#ffffff" } else { "#1b1a19" };
    let json = serde_json::json!({
        "schema": "craft-design-theme",
        "schema_version": 1,
        "id": id,
        "name": name,
        "version": 1,
        "variants": mode_key,
        "contrast_intent": "standard",
        "seeds": {
            "accent": hex(t.accent),
            "neutral": hex(t.ribbon_bg),
            "status": {
                "good": "#107c41",
                "warn": "#c19c00",
                "bad": "#d13438",
                "info": hex(t.accent)
            }
        },
        "shape": {
            "radius": {
                "button": 4.0,
                "control": 4.0,
                "panel": 6.0,
                "pill": 999.0,
                "surface": 6.0,
                "window": 8.0
            }
        },
        mode_key: {
            "accent.solid": hex(t.accent),
            "accent.strong": hex(t.accent),
            "accent.strong_hover": hex(mix(t.accent, if t.is_dark { rgb(0xFF, 0xFF, 0xFF) } else { rgb(0x00, 0x00, 0x00) }, 0.14)),
            "accent.strong_pressed": hex(mix(t.accent, rgb(0x00, 0x00, 0x00), 0.22)),
            "accent.soft": hex(t.selection_bg),
            "caption.close_hover": "#c42b1c",
            "caption.close_text": "#ffffff",
            "line.border": hex(t.border),
            "line.control_edge": hex(t.border),
            "line.divider": hex(t.border),
            "state.hover": hex(t.surface_elevated),
            "state.pressed": hex(t.selection_bg),
            "state.selected": hex(t.selection_bg),
            "state.selected_hover": hex(mix(t.selection_bg, t.accent, 0.20)),
            "surface.background": hex(t.ribbon_bg),
            "surface.canvas": hex(t.canvas_backdrop),
            "surface.chrome": hex(t.titlebar_bg),
            "surface.page": hex(t.surface),
            "surface.panel": hex(t.ribbon_bg),
            "surface.raised": hex(t.ribbon_card_bg),
            "surface.sunken": hex(t.surface),
            "text.normal": hex(t.text_primary),
            "text.muted": hex(t.text_muted),
            "text.on_accent": on_accent,
            "text.on_strong": on_accent,
            "text.on_selected": hex(t.text_primary),
        }
    });
    if let Ok(bytes) = serde_json::to_vec(&json)
        && let Ok(parsed) = craft::theme::format::parse(&bytes)
    {
        return Arc::new(parsed.theme);
    }
    static FALLBACK: OnceLock<Arc<craft::theme::ThemeDef>> = OnceLock::new();
    FALLBACK
        .get_or_init(|| Arc::new(craft::theme::builtins()[0].clone()))
        .clone()
}

/// Relative luminance (WCAG 2.1) for contrast checking.
pub fn relative_luminance(c: Color32) -> f32 {
    let chan = |v: u8| {
        let s = f32::from(v) / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * chan(c.r()) + 0.7152 * chan(c.g()) + 0.0722 * chan(c.b())
}

/// WCAG contrast ratio between two opaque colors (1.0 ..= 21.0).
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let lerp = |x: u8, y: u8| (f32::from(x) * (1.0 - t) + f32::from(y) * t).round().clamp(0.0, 255.0) as u8;
    rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_and_accent_codes_round_trip() {
        for preset in ThemePreset::ALL {
            assert_eq!(ThemePreset::from_code(preset.code()), Some(preset));
        }
        assert_eq!(ThemePreset::from_code("nope"), None);
        for accent in AccentColor::PRESETS {
            assert_eq!(AccentColor::from_code(&accent.code()), Some(accent));
        }
        assert_eq!(AccentColor::from_code("#12AB34"), Some(AccentColor::Custom([0x12, 0xAB, 0x34])));
        assert_eq!(AccentColor::from_code("not-a-color"), None);
    }

    #[test]
    fn every_preset_meets_wcag_aa_primary_and_muted_contrast() {
        for preset in ThemePreset::ALL {
            for system_dark in [false, true] {
                let t = preset.tokens(system_dark, AccentColor::WordBlue);
                assert!(
                    contrast_ratio(t.text_primary, t.ribbon_bg) >= 4.5,
                    "{} primary/ribbon contrast too low",
                    preset.label()
                );
                assert!(
                    contrast_ratio(t.text_primary, t.surface) >= 4.5,
                    "{} primary/surface contrast too low",
                    preset.label()
                );
                assert!(
                    contrast_ratio(t.text_muted, t.ribbon_bg) >= 4.5,
                    "{} muted/ribbon contrast too low",
                    preset.label()
                );
            }
        }
    }

    #[test]
    fn cycling_wraps_through_all_presets() {
        let mut cur = ThemePreset::System;
        for _ in 0..ThemePreset::ALL.len() {
            cur = cur.next();
        }
        assert_eq!(cur, ThemePreset::System);
    }

    #[test]
    fn craft_theme_defs_parse_cleanly_for_office_default() {
        let def = ThemePreset::ClassicLight.craft_theme_def(false, AccentColor::WordBlue);
        assert_eq!(def.id.as_str(), "bharat.office.main");
        let bar = ThemePreset::ClassicLight.craft_bar_theme_def(false, AccentColor::WordBlue, AccentColor::WordBlue.rgb());
        assert_eq!(bar.id.as_str(), "bharat.office.bar");
    }
}
