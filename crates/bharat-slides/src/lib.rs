//! **bharat-slides** — PowerPoint-style presentation core for **Bharat Office**
//! backed by **LibreOffice Impress** headless conversion & pure-Rust OOXML `.pptx` I/O.

pub mod impress;
pub mod model;
pub mod powerpoint2007;
pub mod pptx_io;

pub use impress::{
    ImpressDaemon, ImpressStatus, convert_presentation, detect_impress, export_presentation,
    find_soffice, import_presentation,
};
pub use model::{
    AnimTrigger, AnimationKind, ShapeKind, Slide, SlideComment, SlideDeck, SlideElement,
    SlideLayout, SlideSize, SlideThemePreset, THEME_PRESETS, TextAlign, TransitionKind,
};
pub use powerpoint2007::{
    DECK_TEMPLATES, DeckTemplateSpec, build_comments_xml, build_timing_xml,
    create_deck_from_template, export_handout_svg, export_html5_slideshow, parse_comments_xml,
};
pub use pptx_io::{export_pptx_bytes, import_pptx_bytes, read_pptx, write_pptx};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_deck_slides_crud() {
        let mut deck = SlideDeck::sample_bharat_deck();
        assert_eq!(deck.slides.len(), 3);
        let idx = deck.add_slide(SlideLayout::Blank, "Blank");
        assert_eq!(idx, 1);
        assert_eq!(deck.slides.len(), 4);
        assert!(deck.duplicate_slide(idx).is_some());
        assert_eq!(deck.slides.len(), 5);
        assert!(deck.delete_slide(0));
        assert_eq!(deck.slides.len(), 4);
        assert!(deck.move_slide(0, 2));
        let json = serde_json::to_string(&deck).unwrap();
        let back: SlideDeck = serde_json::from_str(&json).unwrap();
        assert_eq!(deck, back);
    }

    #[test]
    fn pptx_round_trip_preserves_slides_titles_bullets_and_notes() {
        let deck = SlideDeck::sample_bharat_deck();
        let bytes = export_pptx_bytes(&deck).expect("export pptx");
        assert!(bytes.len() > 1000);
        let parsed = import_pptx_bytes(&bytes, "RoundTrip.pptx").expect("import pptx");
        assert_eq!(parsed.slides.len(), 3);
        assert_eq!(parsed.slides[0].display_title(), "Bharat Office Suite");
        assert!(parsed.slides[0].notes.contains("hybrid LibreOffice Impress"));
        assert_eq!(parsed.slides[1].display_title(), "Key Capabilities");
        assert!(parsed.slides[1].elements.iter().any(|e| e.kind == ShapeKind::TextBox && e.text.contains("DeckCraft")));
        // All imported text lives in real TextBox elements!
        assert!(parsed.slides[0].title.is_empty());
        assert!(parsed.slides[0].elements.iter().all(|e| e.kind == ShapeKind::TextBox));
    }

    #[test]
    fn theme_and_element_helpers_work() {
        let mut deck = SlideDeck::blank("Test");
        let preset = THEME_PRESETS[2]; // Obsidian Studio
        deck.apply_theme(preset);
        assert_eq!(deck.bg_hex, "#111827");
        let id = deck.add_element(0, ShapeKind::RoundedRect, "Hello").unwrap();
        assert!(deck.slides[0].elements.iter().any(|e| e.id == id && e.text == "Hello"));
        let cid = deck.add_comment(0, "Reviewer", "Looks sharp").unwrap();
        assert!(deck.slides[0].comments.iter().any(|c| c.id == cid));
    }

    #[test]
    fn apply_layout_rebuilds_all_eight_layouts_and_preserves_media() {
        let mut deck = SlideDeck::blank("LayoutTest");
        let idx = deck.add_slide(SlideLayout::TitleAndContent, "New Slide");
        assert_eq!(deck.slides[idx].elements.len(), 2); // Title + body bullet box

        // Switching to Title Only removes the untouched bullet placeholder.
        assert!(deck.apply_layout(idx, SlideLayout::TitleOnly));
        assert_eq!(deck.slides[idx].layout, SlideLayout::TitleOnly);
        assert_eq!(deck.slides[idx].elements.len(), 1);
        assert!(!deck.slides[idx].elements[0].text.contains("Click to add text"));

        // Two Content builds title + 2 side-by-side content columns.
        assert!(deck.apply_layout(idx, SlideLayout::TwoContent));
        assert_eq!(deck.slides[idx].elements.len(), 3);
        assert!(deck.slides[idx].elements[1].w < 0.45 && deck.slides[idx].elements[2].x > 0.45);

        // Comparison builds title + 2 headings + 2 columns.
        assert!(deck.apply_layout(idx, SlideLayout::Comparison));
        assert_eq!(deck.slides[idx].elements.len(), 5);

        // Picture with Caption builds picture frame + title + caption.
        assert!(deck.apply_layout(idx, SlideLayout::PictureWithCaption));
        assert_eq!(deck.slides[idx].elements.len(), 3);
        assert!(deck.slides[idx].elements.iter().any(|e| e.kind == ShapeKind::RoundedRect));

        // Blank clears untouched placeholders while keeping custom user shapes/media.
        let shape_id = deck.add_element(idx, ShapeKind::Star, "").unwrap();
        assert!(deck.apply_layout(idx, SlideLayout::Blank));
        assert_eq!(deck.slides[idx].elements.len(), 1);
        assert_eq!(deck.slides[idx].elements[0].id, shape_id);

        // Real user title text AND custom Star shape survive layout switches.
        assert!(deck.apply_layout(idx, SlideLayout::Title));
        deck.slides[idx].elements[0].text = "Q4 Revenue".into();
        assert!(deck.apply_layout(idx, SlideLayout::TitleOnly));
        assert_eq!(deck.slides[idx].elements.len(), 2);
        assert_eq!(deck.slides[idx].elements[0].text, "Q4 Revenue");
        assert!(deck.slides[idx].elements.iter().any(|e| e.id == shape_id));
    }

    #[test]
    fn phase4_comments_timing_templates_master_and_html5_bundle() {
        let mut deck = create_deck_from_template("pitch_deck");
        assert_eq!(deck.slides.len(), 5);
        deck.apply_master("#FFFDF9", "#1E3A8A", "Confidential — Investor Copy");
        assert_eq!(deck.slides[0].bg_hex, "#FFFDF9");
        assert_eq!(deck.master_footer, "Confidential — Investor Copy");

        // Comments + animations round-trip in .pptx
        let cid = deck.add_comment(0, "Meera", "Tighten subtitle").unwrap();
        assert!(cid > 0);
        if let Some(el) = deck.slides[0].elements.first_mut() {
            el.animation = AnimationKind::FadeIn;
            el.anim_trigger = AnimTrigger::AfterPrevious;
        }
        deck.slides[0].transition = TransitionKind::Morph;
        let bytes = export_pptx_bytes(&deck).expect("export pptx with comments+timing");
        let parsed = import_pptx_bytes(&bytes, "Phase4.pptx").expect("import pptx");
        assert_eq!(parsed.slides[0].comments.len(), 1);
        assert_eq!(parsed.slides[0].comments[0].author, "Meera");
        assert_eq!(parsed.slides[0].comments[0].text, "Tighten subtitle");

        // Standalone HTML5 slideshow bundle
        let html = export_html5_slideshow(&deck);
        assert!(html.contains("<!doctype html>") && html.contains("Confidential — Investor Copy"));
        assert!(html.contains("The Problem") && html.contains("toggleNotes"));
    }

    #[test]
    fn rehearse_timings_default_serde_and_handout_svg() {
        let mut deck = SlideDeck::sample_bharat_deck();
        assert_eq!(deck.total_rehearse_ms(), 0);
        deck.slides[0].rehearse_ms = 12_500;
        deck.slides[1].rehearse_ms = 48_000;
        assert_eq!(deck.total_rehearse_ms(), 60_500);

        // Serde round-trip preserves rehearse_ms
        let json = serde_json::to_string(&deck).unwrap();
        let back: SlideDeck = serde_json::from_str(&json).unwrap();
        assert_eq!(back.slides[0].rehearse_ms, 12_500);
        assert_eq!(back.total_rehearse_ms(), 60_500);

        // Legacy JSON missing rehearse_ms defaults to 0
        let legacy = json.replace(r#""rehearse_ms":12500,"#, "");
        let parsed_legacy: SlideDeck = serde_json::from_str(&legacy).unwrap();
        assert_eq!(parsed_legacy.slides[0].rehearse_ms, 0);

        // Pure-Rust Handout SVG exporter renders multi-slide grid with timing badges
        let svg = export_handout_svg(&deck);
        assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(svg.contains("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg.contains("Slide 1 · 00:12"));
        assert!(svg.contains("Slide 2 · 00:48"));
        assert!(svg.contains("Total 01:00"));
        assert!(svg.contains("Bharat Office Suite"));
        assert!(svg.ends_with("</svg>\n"));
    }
}
