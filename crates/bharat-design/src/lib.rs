//! **bharat-design** — Bharat Office's sovereign Tricolour design system.
//!
//! Tasteful palette engineering anchored around India's national identity:
//! - **Ashoka Navy** (`#000080` / `#0B2561`) for authority & header clarity
//! - **Saffron** (`#FF9933`) for active indicators, sparks, and primary focus accents
//! - **Pure White** (`#FFFFFF`) for floating ribbon cards & crisp document paper
//! - **India Green** (`#138808`) for saved/verified states, export actions, and Calc identity

pub mod chrome;
pub mod palette;
pub mod widgets;

pub use chrome::{
    paint_card, paint_chakra_emblem, paint_pill_bg, paint_tricolour_stripe, paint_vertical_gradient,
};
pub use palette::{BharatTheme, Palette, contrast_ratio, relative_luminance};
pub use widgets::{
    BadgeTone, KeytipAnchor, accent_button, format_toggle_chip, group_divider, keytip_badge,
    muted_caption, nav_rail_button, ribbon_group, ribbon_tab_button, section_header, status_pill,
    theme_swatch_card, toast_banner,
};
