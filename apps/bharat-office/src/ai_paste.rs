//! **AI Copy-Paste Compatibility** for Bharat Office.
//!
//! Seamlessly bridges **ChatGPT / Gemini / Claude / Perplexity** Markdown output with
//! Bharat Office's real `wordcraft_doc::Document` model using WordCraft's native
//! `wordcraft_formats::markdown` parser/exporter:
//! - **Smart Paste (`Ctrl+V` & Gemini Insert):** automatically detects Markdown
//!   (headings, bold/italic, bullets, numbered lists, tables, blockquotes, code fences)
//!   and inserts real formatted headings, bold runs, lists, and bordered tables.
//! - **Copy as Markdown:** exports the document as clean Markdown ready to paste back
//!   into any AI assistant prompt.

use serde_json::json;
use wordcraft_doc::{Document, Pos};
use wordcraft_engine::Session;
use wordcraft_formats::markdown;

/// Returns `true` when `text` contains common AI-assistant Markdown structure
/// (headings, bold/italic markers, bullet/numbered lists, GFM tables, code fences, blockquotes).
pub fn looks_like_ai_markdown(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.contains("```") || trimmed.contains("**") || trimmed.contains("](") {
        return true;
    }
    let mut list_lines = 0usize;
    let mut table_lines = 0usize;
    for line in trimmed.lines() {
        let l = line.trim_start();
        if l.starts_with("# ")
            || l.starts_with("## ")
            || l.starts_with("### ")
            || l.starts_with("#### ")
            || l.starts_with("> ")
            || l == "---"
            || l == "***"
        {
            return true;
        }
        if l.starts_with("- ") || l.starts_with("* ") {
            list_lines += 1;
        } else if let Some((num, rest)) = l.split_once(". ")
            && !num.is_empty()
            && num.chars().all(|c| c.is_ascii_digit())
            && !rest.is_empty()
        {
            list_lines += 1;
        }
        if l.starts_with('|') && l.ends_with('|') && l.matches('|').count() >= 3 {
            table_lines += 1;
        }
    }
    list_lines >= 2 || table_lines >= 2
}

/// Smartly paste text into `session`.
///
/// If the clipboard text looks like AI Markdown, it parses it into real formatted WordCraft
/// blocks (headings, bold/italic, lists, bordered tables) and splices them at the active
/// paragraph position with undo support. Returns `Ok(true)` when formatted Markdown was inserted,
/// or `Ok(false)` when plain text was inserted.
pub fn paste_ai_smart(session: &mut Session, text: &str) -> Result<bool, String> {
    if !looks_like_ai_markdown(text) {
        session
            .run("text.insert", &json!({"text": text}))
            .map_err(|e| e.to_string())?;
        return Ok(false);
    }

    let parsed = markdown::import_on(text, &session.doc.last_section)?;
    if parsed.body.is_empty() {
        session
            .run("text.insert", &json!({"text": text}))
            .map_err(|e| e.to_string())?;
        return Ok(false);
    }

    // Record a real undo checkpoint before mutating document body directly.
    session.checkpoint("Paste AI Markdown");
    if !session.sel.is_collapsed() {
        let _ = session.run("text.delete", &json!({}));
    }

    // Splice parsed Markdown directly at the caret position (splitting mid-paragraph when needed).
    let cur_idx = session
        .sel
        .focus
        .path
        .0
        .first()
        .map(|&i| i as usize)
        .filter(|&i| i < session.doc.body.len());
    let cur_para_info = cur_idx.and_then(|i| {
        session.doc.body.get(i).and_then(|b| b.as_para()).map(|p| {
            let off = p.clamp(session.sel.focus.off);
            let len = p.text.len();
            (i, off, len)
        })
    });

    let mut trailing_para = None;
    let insert_idx = match cur_para_info {
        Some((i, _, 0)) => {
            session.doc.body.remove(i);
            i
        }
        Some((i, 0, _)) => i,
        Some((i, off, len)) if off < len => {
            if let Some(block) = session.doc.body.get_mut(i)
                && let wordcraft_doc::Block::Para(p) = std::sync::Arc::make_mut(block)
                && let Ok(tail) = p.split_off(off)
            {
                trailing_para = Some(tail);
            }
            (i + 1).min(session.doc.body.len())
        }
        Some((i, _, _)) => (i + 1).min(session.doc.body.len()),
        None => match cur_idx {
            Some(i) => (i + 1).min(session.doc.body.len()),
            None => session.doc.body.len(),
        },
    };

    let count = parsed.body.len();
    for (offset, block) in parsed.body.into_iter().enumerate() {
        session.doc.body.insert(insert_idx + offset, block);
    }
    if let Some(tail) = trailing_para {
        session
            .doc
            .body
            .insert(insert_idx + count, wordcraft_doc::para_block(tail));
    }
    let target_block = (insert_idx + count).saturating_sub(1);
    let end_off = session
        .doc
        .body
        .get(target_block)
        .and_then(|b| b.as_para())
        .map(|p| p.text.len())
        .unwrap_or(0);
    let end_pos = session.doc.clamp(&Pos::body(target_block, end_off));
    session.sel.anchor = end_pos.clone();
    session.sel.focus = end_pos;
    session.dirty = true;
    session.relayout();
    Ok(true)
}

/// Export a document to clean CommonMark/GFM Markdown ready to paste into ChatGPT / Gemini / Claude.
pub fn export_doc_as_markdown(doc: &Document) -> Result<String, String> {
    markdown::export(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_ai_markdown_without_false_positives() {
        assert!(!looks_like_ai_markdown("Hello Bharat Office!"));
        assert!(!looks_like_ai_markdown("The total is Rs. 1,25,400 for FY 2026-27."));
        assert!(looks_like_ai_markdown("## Summary\nThis is a report."));
        assert!(looks_like_ai_markdown("Use **bold** emphasis here."));
        assert!(looks_like_ai_markdown("- First item\n- Second item"));
        assert!(looks_like_ai_markdown("| Item | Cost |\n| --- | --- |\n| Pen | 10 |"));
    }

    #[test]
    fn smart_paste_inserts_real_blocks_for_markdown() {
        let mut s = Session::new(Document::from_text("Intro"));
        let md = "# Heading\n\nSome **bold** text.\n\n| A | B |\n| --- | --- |\n| 1 | 2 |";
        let was_md = paste_ai_smart(&mut s, md).expect("smart paste should succeed");
        assert!(was_md);
        assert!(s.doc.body.len() >= 3, "expected heading + para + table blocks");
        assert!(s.dirty, "smart paste should mark document dirty");
        // Undo must cleanly revert the smart paste back to the original document.
        s.run("edit.undo", &json!({})).expect("undo should revert smart paste");
        assert_eq!(s.doc.body.len(), 1);
    }
}
