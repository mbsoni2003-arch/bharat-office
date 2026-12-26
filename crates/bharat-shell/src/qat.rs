//! Quick Access Toolbar (QAT) positioning and `Alt+1..9` keyboard shortcut mapping.

use serde::{Deserialize, Serialize};

/// Whether the QAT sits inside the Title Bar (Above) or beneath the Ribbon (Below).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum QatPosition {
    #[default]
    AboveRibbon,
    BelowRibbon,
}

impl QatPosition {
    pub fn label(self) -> &'static str {
        match self {
            Self::AboveRibbon => "Show Above the Ribbon",
            Self::BelowRibbon => "Show Below the Ribbon",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::AboveRibbon => Self::BelowRibbon,
            Self::BelowRibbon => Self::AboveRibbon,
        }
    }
}

/// Resolve an `Alt+1` .. `Alt+9` digit (1-based) to the corresponding command ID in `qat`.
pub fn qat_command_for_alt_digit(qat: &[String], digit: u8) -> Option<&str> {
    if !(1..=9).contains(&digit) {
        return None;
    }
    qat.get((digit - 1) as usize).map(String::as_str)
}
