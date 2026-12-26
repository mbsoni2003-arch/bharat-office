//! Customizable Status Bar checklist (right-click any area of the Status Bar).

use bharat_design::Palette;
use egui::Ui;
use serde::{Deserialize, Serialize};

/// User-toggled items visible inside the floating Status Capsule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StatusBarPrefs {
    pub show_page_number: bool,
    pub show_word_count: bool,
    pub show_language: bool,
    pub show_nav_pill: bool,
    pub show_review_pill: bool,
    pub show_engine_badge: bool,
    pub show_zoom_slider: bool,
    pub show_status_message: bool,
}

impl Default for StatusBarPrefs {
    fn default() -> Self {
        Self {
            show_page_number: true,
            show_word_count: true,
            show_language: true,
            show_nav_pill: true,
            show_review_pill: true,
            show_engine_badge: true,
            show_zoom_slider: true,
            show_status_message: true,
        }
    }
}

/// Render the multi-select Customize Status Bar checklist inside a context menu.
pub fn show_status_bar_menu(ui: &mut Ui, prefs: &mut StatusBarPrefs, pal: &Palette) {
    ui.label(egui::RichText::new("Customize Status Bar").size(11.5).strong().color(pal.accent));
    ui.separator();
    ui.checkbox(&mut prefs.show_page_number, "Page Number");
    ui.checkbox(&mut prefs.show_word_count, "Word Count");
    ui.checkbox(&mut prefs.show_language, "Indic Language");
    ui.checkbox(&mut prefs.show_nav_pill, "Navigation Pane Pill");
    ui.checkbox(&mut prefs.show_review_pill, "Review Pane Pill");
    ui.checkbox(&mut prefs.show_status_message, "Status Messages");
    ui.separator();
    ui.checkbox(&mut prefs.show_engine_badge, "Processing Engine Badge");
    ui.checkbox(&mut prefs.show_zoom_slider, "Zoom Slider");
}
