//! **bharat-shell** — shared Fluent UI shell state & widgets for all **Bharat Office** apps.

pub mod qat;
pub mod ribbon_display;
pub mod status_bar;

use serde::{Deserialize, Serialize};

pub use qat::{QatPosition, qat_command_for_alt_digit};
pub use ribbon_display::{RibbonDensity, RibbonDisplayMode, TouchMode};
pub use status_bar::{StatusBarPrefs, show_status_bar_menu};

/// ScreenTip hover tooltip verbosity matching Microsoft 365 Options › General.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenTipStyle {
    #[default]
    WithDescriptions,
    LabelOnly,
    Hidden,
}

impl ScreenTipStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::WithDescriptions => "Show feature descriptions in ScreenTips",
            Self::LabelOnly => "Don't show feature descriptions in ScreenTips",
            Self::Hidden => "Don't show ScreenTips",
        }
    }
}

/// Complete persisted Fluent Shell preferences shared across Writer, Calc, Slides, Mail, Notes, Base.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShellState {
    pub display_mode: RibbonDisplayMode,
    pub density: RibbonDensity,
    pub touch_mode: TouchMode,
    pub qat_position: QatPosition,
    pub screentip_style: ScreenTipStyle,
    pub status_bar: StatusBarPrefs,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ribbon_display_toggle_cycles_cleanly() {
        let m = RibbonDisplayMode::ShowTabsAndCommands;
        assert!(!m.is_collapsed());
        let collapsed = m.toggle_collapsed();
        assert_eq!(collapsed, RibbonDisplayMode::ShowTabs);
        assert!(collapsed.is_collapsed());
        assert_eq!(collapsed.toggle_collapsed(), RibbonDisplayMode::ShowTabsAndCommands);
        assert_eq!(RibbonDisplayMode::AutoHide.toggle_collapsed(), RibbonDisplayMode::ShowTabsAndCommands);
    }

    #[test]
    fn qat_alt_digits_map_one_to_nine() {
        let qat = vec!["file.save".into(), "edit.undo".into(), "edit.redo".into()];
        assert_eq!(qat_command_for_alt_digit(&qat, 1), Some("file.save"));
        assert_eq!(qat_command_for_alt_digit(&qat, 3), Some("edit.redo"));
        assert_eq!(qat_command_for_alt_digit(&qat, 4), None);
        assert_eq!(qat_command_for_alt_digit(&qat, 0), None);
        assert_eq!(qat_command_for_alt_digit(&qat, 10), None);
    }

    #[test]
    fn touch_mode_scales_padding() {
        assert_eq!(TouchMode::Mouse.padding_scale(), 1.0);
        assert!(TouchMode::Touch.padding_scale() > 1.2);
    }
}
