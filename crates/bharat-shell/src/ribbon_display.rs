//! Ribbon Display Options, Classic vs. Simplified density, and Touch/Mouse mode.

use serde::{Deserialize, Serialize};

/// Top-right Microsoft 365 Ribbon Display Options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RibbonDisplayMode {
    /// Hide tabs and commands for full-screen focus.
    AutoHide,
    /// Show the tab strip only; expand commands on click.
    ShowTabs,
    /// Default pinned state showing tabs and commands.
    #[default]
    ShowTabsAndCommands,
}

impl RibbonDisplayMode {
    pub const ALL: [RibbonDisplayMode; 3] = [
        RibbonDisplayMode::AutoHide,
        RibbonDisplayMode::ShowTabs,
        RibbonDisplayMode::ShowTabsAndCommands,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::AutoHide => "Auto-hide Ribbon",
            Self::ShowTabs => "Show Tabs",
            Self::ShowTabsAndCommands => "Show Tabs and Commands",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::AutoHide => "Full-screen canvas. Press Alt or click the top bar to reveal.",
            Self::ShowTabs => "Show only the Ribbon tab strip for more vertical space.",
            Self::ShowTabsAndCommands => "Keep tabs and all commands visible at all times.",
        }
    }

    /// Toggle between `ShowTabs` and `ShowTabsAndCommands` (mirrors `Ctrl+F1`).
    pub fn toggle_collapsed(self) -> Self {
        match self {
            Self::ShowTabsAndCommands => Self::ShowTabs,
            Self::ShowTabs | Self::AutoHide => Self::ShowTabsAndCommands,
        }
    }

    pub fn is_collapsed(self) -> bool {
        self != Self::ShowTabsAndCommands
    }
}

/// Classic multi-row Ribbon vs. Simplified single-row Ribbon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RibbonDensity {
    #[default]
    Classic,
    Simplified,
}

impl RibbonDensity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic Ribbon",
            Self::Simplified => "Simplified Ribbon",
        }
    }
}

/// Touch vs. Mouse spacing mode (adjusts button padding globally).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TouchMode {
    #[default]
    Mouse,
    Touch,
}

impl TouchMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mouse => "Mouse",
            Self::Touch => "Touch",
        }
    }

    /// Extra horizontal/vertical padding multiplier for controls.
    pub fn padding_scale(self) -> f32 {
        match self {
            Self::Mouse => 1.0,
            Self::Touch => 1.35,
        }
    }
}
