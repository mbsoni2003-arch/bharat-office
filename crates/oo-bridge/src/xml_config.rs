//! XML `<TaskQueueDataConvert>` builder for ONLYOFFICE's `x2t` CLI.
//!
//! Matches the schema in `onlyoffice/core/X2tConverter/README.md`.

use std::path::Path;

use crate::formats::OoFormat;

/// Escape XML text content safely.
pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() && c != '\n' && c != '\r' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// Escape a string for embedding inside a minimal JSON string literal.
fn escape_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Parameters serialized into `params.xml` for a single `x2t` invocation.
pub struct XmlTask<'a> {
    pub file_from: &'a Path,
    pub file_to: &'a Path,
    pub format_from: OoFormat,
    pub format_to: OoFormat,
    pub font_dir: Option<&'a Path>,
    pub all_fonts_path: Option<&'a Path>,
    pub password: Option<&'a str>,
}

/// Build the complete UTF-8 XML configuration for `x2t`.
pub fn build_task_xml(task: &XmlTask<'_>) -> String {
    let from = escape_xml(&task.file_from.to_string_lossy());
    let to = escape_xml(&task.file_to.to_string_lossy());
    let mut xml = String::with_capacity(512);
    xml.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    xml.push_str("<TaskQueueDataConvert>\n");
    xml.push_str(&format!("  <m_sFileFrom>{from}</m_sFileFrom>\n"));
    xml.push_str(&format!("  <m_sFileTo>{to}</m_sFileTo>\n"));
    xml.push_str(&format!("  <m_nFormatFrom>{}</m_nFormatFrom>\n", task.format_from.code()));
    xml.push_str(&format!("  <m_nFormatTo>{}</m_nFormatTo>\n", task.format_to.code()));
    if let Some(dir) = task.font_dir {
        xml.push_str(&format!("  <m_sFontDir>{}</m_sFontDir>\n", escape_xml(&dir.to_string_lossy())));
    }
    if let Some(all_fonts) = task.all_fonts_path {
        xml.push_str(&format!("  <m_sAllFontsPath>{}</m_sAllFontsPath>\n", escape_xml(&all_fonts.to_string_lossy())));
    }
    if let Some(pw) = task.password {
        let json = format!("{{\"password\":\"{}\"}}", escape_json(pw));
        xml.push_str(&format!("  <m_sJsonParams>{}</m_sJsonParams>\n", escape_xml(&json)));
    }
    xml.push_str("</TaskQueueDataConvert>\n");
    xml
}
