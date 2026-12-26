//! Shared OOXML Office Theme (`.thmx`) import/export for Bharat Office.
//!
//! Exports valid ECMA-376 `.thmx` ZIP packages (`[Content_Types].xml`, `_rels/.rels`,
//! `theme/theme/theme1.xml`) and imports theme metadata (name, background, accent1–accent6,
//! heading/body fonts) from `.thmx` or Office XML archives containing `*theme*.xml`.

use std::io::{Cursor, Read, Write};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const DEFAULT_THEME_NAME: &str = "Bharat Tiranga";
const DEFAULT_BG_HEX: &str = "#FFFDF9";
const DEFAULT_ACCENT_HEX: &str = "#C43E1C";
const DEFAULT_HEADING_FONT: &str = "Noto Sans";
const DEFAULT_BODY_FONT: &str = "Noto Sans";
const MAX_THEME_XML_BYTES: u64 = 2 * 1024 * 1024;

const DEFAULT_ACCENTS: [&str; 6] = [
    "#C43E1C", // Coral
    "#FF9933", // Saffron
    "#138808", // India Green
    "#0F337D", // Ashoka Navy
    "#D97706", // Amber Gold
    "#0284C7", // Sky Teal
];

/// Portable Office Theme definition mapped to OOXML `a:theme` (`theme1.xml`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfficeThemeSpec {
    pub name: String,
    pub bg_hex: String,
    pub accent_hex: String,
    pub accents: [String; 6],
    pub heading_font: String,
    pub body_font: String,
}

impl Default for OfficeThemeSpec {
    fn default() -> Self {
        Self {
            name: DEFAULT_THEME_NAME.to_string(),
            bg_hex: DEFAULT_BG_HEX.to_string(),
            accent_hex: DEFAULT_ACCENT_HEX.to_string(),
            accents: DEFAULT_ACCENTS.map(str::to_string),
            heading_font: DEFAULT_HEADING_FONT.to_string(),
            body_font: DEFAULT_BODY_FONT.to_string(),
        }
    }
}

/// Export an [`OfficeThemeSpec`] as valid OOXML `.thmx` archive bytes.
pub fn export_thmx_bytes(spec: &OfficeThemeSpec) -> Result<Vec<u8>, String> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(6));

    let entries = [
        ("[Content_Types].xml", content_types_xml()),
        ("_rels/.rels", root_rels_xml()),
        ("theme/theme/theme1.xml", build_theme1_xml(spec)),
    ];

    for (path, xml) in entries {
        writer
            .start_file(path, opts)
            .map_err(|e| format!("Failed to write {path} header: {e}"))?;
        writer
            .write_all(xml.as_bytes())
            .map_err(|e| format!("Failed to write {path} contents: {e}"))?;
    }

    let cursor = writer
        .finish()
        .map_err(|e| format!("Failed to finalize .thmx archive: {e}"))?;
    Ok(cursor.into_inner())
}

/// Import an [`OfficeThemeSpec`] from `.thmx` (or any OOXML ZIP containing `*theme*.xml`).
pub fn import_thmx_bytes(bytes: &[u8]) -> Result<OfficeThemeSpec, String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| format!("Invalid .thmx ZIP archive: {e}"))?;

    let theme_entry = find_theme_entry_name(&mut archive)
        .ok_or_else(|| "No theme XML entry (theme/theme/theme1.xml or *theme*.xml) found.".to_string())?;

    let xml = read_entry_bounded(&mut archive, &theme_entry)?;
    parse_theme_xml(&xml)
}

fn content_types_xml() -> String {
    concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
        "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
        "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>",
        "<Default Extension=\"xml\" ContentType=\"application/xml\"/>",
        "<Override PartName=\"/theme/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>",
        "</Types>\n"
    )
    .to_string()
}

fn root_rels_xml() -> String {
    concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
        "<Relationship Id=\"rId1\" ",
        "Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" ",
        "Target=\"theme/theme/theme1.xml\"/>",
        "</Relationships>\n"
    )
    .to_string()
}

fn resolved_accents(spec: &OfficeThemeSpec) -> [String; 6] {
    let primary = resolve_primary_accent(spec);
    [
        primary,
        normalize_hex_bare(&spec.accents[1], DEFAULT_ACCENTS[1]),
        normalize_hex_bare(&spec.accents[2], DEFAULT_ACCENTS[2]),
        normalize_hex_bare(&spec.accents[3], DEFAULT_ACCENTS[3]),
        normalize_hex_bare(&spec.accents[4], DEFAULT_ACCENTS[4]),
        normalize_hex_bare(&spec.accents[5], DEFAULT_ACCENTS[5]),
    ]
}

fn resolve_primary_accent(spec: &OfficeThemeSpec) -> String {
    let a0 = normalize_hex_opt(&spec.accents[0]);
    let ac = normalize_hex_opt(&spec.accent_hex);
    let default_bare = &DEFAULT_ACCENT_HEX[1..];
    match (ac, a0) {
        (Some(accent), Some(first)) if accent != default_bare && first == default_bare => accent,
        (_, Some(first)) => first,
        (Some(accent), None) => accent,
        (None, None) => default_bare.to_string(),
    }
}

fn build_theme1_xml(spec: &OfficeThemeSpec) -> String {
    let name = if spec.name.trim().is_empty() { DEFAULT_THEME_NAME } else { spec.name.trim() };
    let esc_name = xml_escape(name);
    let bg = normalize_hex_bare(&spec.bg_hex, DEFAULT_BG_HEX);
    let fg = contrast_text_hex(&bg);
    let lt2 = if is_dark_hex(&bg) { "1E293B" } else { "F1F5F9" };
    let dk2 = if is_dark_hex(&bg) { "E2E8F0" } else { "334155" };
    let acc = resolved_accents(spec);
    let heading = non_empty_or(&spec.heading_font, DEFAULT_HEADING_FONT);
    let body = non_empty_or(&spec.body_font, DEFAULT_BODY_FONT);
    let esc_head = xml_escape(heading);
    let esc_body = xml_escape(body);

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"{esc_name}\">\
<a:themeElements>\
<a:clrScheme name=\"{esc_name}\">\
<a:dk1><a:srgbClr val=\"{fg}\"/></a:dk1>\
<a:lt1><a:srgbClr val=\"{bg}\"/></a:lt1>\
<a:dk2><a:srgbClr val=\"{dk2}\"/></a:dk2>\
<a:lt2><a:srgbClr val=\"{lt2}\"/></a:lt2>\
<a:accent1><a:srgbClr val=\"{a1}\"/></a:accent1>\
<a:accent2><a:srgbClr val=\"{a2}\"/></a:accent2>\
<a:accent3><a:srgbClr val=\"{a3}\"/></a:accent3>\
<a:accent4><a:srgbClr val=\"{a4}\"/></a:accent4>\
<a:accent5><a:srgbClr val=\"{a5}\"/></a:accent5>\
<a:accent6><a:srgbClr val=\"{a6}\"/></a:accent6>\
<a:hlink><a:srgbClr val=\"{a4}\"/></a:hlink>\
<a:folHlink><a:srgbClr val=\"6B21A8\"/></a:folHlink>\
</a:clrScheme>\
<a:fontScheme name=\"{esc_name}\">\
<a:majorFont><a:latin typeface=\"{esc_head}\"/><a:ea typeface=\"\"/><a:cs typeface=\"{esc_head}\"/></a:majorFont>\
<a:minorFont><a:latin typeface=\"{esc_body}\"/><a:ea typeface=\"\"/><a:cs typeface=\"{esc_body}\"/></a:minorFont>\
</a:fontScheme>\
<a:fmtScheme name=\"{esc_name}\">\
<a:fillStyleLst>\
<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>\
<a:solidFill><a:schemeClr val=\"accent1\"/></a:solidFill>\
<a:solidFill><a:schemeClr val=\"accent2\"/></a:solidFill>\
</a:fillStyleLst>\
<a:lnStyleLst>\
<a:ln w=\"9525\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>\
<a:ln w=\"19050\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>\
<a:ln w=\"25400\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>\
</a:lnStyleLst>\
<a:effectStyleLst>\
<a:effectStyle><a:effectLst/></a:effectStyle>\
<a:effectStyle><a:effectLst/></a:effectStyle>\
<a:effectStyle><a:effectLst/></a:effectStyle>\
</a:effectStyleLst>\
<a:bgFillStyleLst>\
<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>\
<a:solidFill><a:schemeClr val=\"lt1\"/></a:solidFill>\
<a:solidFill><a:schemeClr val=\"lt2\"/></a:solidFill>\
</a:bgFillStyleLst>\
</a:fmtScheme>\
</a:themeElements>\
</a:theme>\n",
        a1 = acc[0],
        a2 = acc[1],
        a3 = acc[2],
        a4 = acc[3],
        a5 = acc[4],
        a6 = acc[5],
    )
}

fn find_theme_entry_name(archive: &mut ZipArchive<Cursor<&[u8]>>) -> Option<String> {
    let mut fallback_theme1: Option<String> = None;
    let mut fallback_any: Option<String> = None;

    for idx in 0..archive.len() {
        let Ok(file) = archive.by_index(idx) else {
            continue;
        };
        let name = file.name().to_string();
        if name == "theme/theme/theme1.xml" {
            return Some(name);
        }
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".xml") || !lower.contains("theme") {
            continue;
        }
        if lower.ends_with("theme1.xml") && fallback_theme1.is_none() {
            fallback_theme1 = Some(name);
        } else if fallback_any.is_none() {
            fallback_any = Some(name);
        }
    }
    fallback_theme1.or(fallback_any)
}

fn read_entry_bounded(archive: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<String, String> {
    let entry = archive
        .by_name(name)
        .map_err(|e| format!("Failed to open {name}: {e}"))?;
    let mut buf = Vec::new();
    entry
        .take(MAX_THEME_XML_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("Failed to read {name}: {e}"))?;
    if buf.len() as u64 > MAX_THEME_XML_BYTES {
        return Err(format!("Theme entry {name} exceeds 2 MiB safety limit."));
    }
    String::from_utf8(buf).map_err(|e| format!("Theme entry {name} is not valid UTF-8: {e}"))
}

fn parse_theme_xml(xml: &str) -> Result<OfficeThemeSpec, String> {
    if !xml.contains("theme") {
        return Err("Theme XML does not contain an OOXML theme root element.".to_string());
    }
    let mut spec = OfficeThemeSpec::default();
    if let Some(name) = extract_theme_name(xml) {
        spec.name = name;
    }

    if let Some(clr_xml) = extract_element_inner(xml, "clrScheme") {
        apply_color_scheme(clr_xml, &mut spec);
    }

    if let Some(major) = extract_element_inner(xml, "majorFont")
        && let Some(font) = extract_font_typeface(major)
    {
        spec.heading_font = font;
    }
    if let Some(minor) = extract_element_inner(xml, "minorFont")
        && let Some(font) = extract_font_typeface(minor)
    {
        spec.body_font = font;
    }

    Ok(spec)
}

fn extract_theme_name(xml: &str) -> Option<String> {
    for tag in ["theme", "clrScheme"] {
        if let Some(open) = find_opening_tag(xml, tag)
            && let Some(val) = extract_attr(open, "name")
        {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn apply_color_scheme(clr_xml: &str, spec: &mut OfficeThemeSpec) {
    if let Some(bg) = extract_scheme_color(clr_xml, "lt1")
        .or_else(|| extract_scheme_color(clr_xml, "bg1"))
    {
        spec.bg_hex = bg;
    }

    let names = ["accent1", "accent2", "accent3", "accent4", "accent5", "accent6"];
    for (idx, tag) in names.iter().enumerate() {
        if let Some(hex) = extract_scheme_color(clr_xml, tag) {
            spec.accents[idx] = hex;
        }
    }
    spec.accent_hex = spec.accents[0].clone();
}

fn extract_scheme_color(clr_xml: &str, local_name: &str) -> Option<String> {
    let inner = extract_element_inner(clr_xml, local_name)?;
    if let Some(srgb) = find_opening_tag(inner, "srgbClr")
        && let Some(val) = extract_attr(srgb, "val")
        && let Some(norm) = normalize_hex_opt(&val)
    {
        return Some(format!("#{norm}"));
    }
    if let Some(sys) = find_opening_tag(inner, "sysClr")
        && let Some(val) = extract_attr(sys, "lastClr")
        && let Some(norm) = normalize_hex_opt(&val)
    {
        return Some(format!("#{norm}"));
    }
    None
}

fn extract_font_typeface(font_xml: &str) -> Option<String> {
    for tag in ["latin", "cs", "ea"] {
        if let Some(open) = find_opening_tag(font_xml, tag)
            && let Some(val) = extract_attr(open, "typeface")
        {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// Find the first opening tag matching `local_name` (with or without an XML prefix like `a:`).
fn find_opening_tag<'a>(xml: &'a str, local_name: &str) -> Option<&'a str> {
    let mut cursor = 0usize;
    while let Some(rel_lt) = xml[cursor..].find('<') {
        let lt = cursor + rel_lt;
        let rest = &xml[lt + 1..];
        let Some(rel_gt) = rest.find('>') else {
            return None;
        };
        let header = &rest[..rel_gt];
        if tag_matches(header, local_name) {
            return Some(&xml[lt..=lt + 1 + rel_gt]);
        }
        cursor = lt + 1 + rel_gt + 1;
    }
    None
}

/// Extract inner XML slice between `<[prefix:]local_name ...>` and `</[prefix:]local_name>`.
fn extract_element_inner<'a>(xml: &'a str, local_name: &str) -> Option<&'a str> {
    let mut cursor = 0usize;
    while let Some(rel_lt) = xml[cursor..].find('<') {
        let lt = cursor + rel_lt;
        let rest = &xml[lt + 1..];
        let Some(rel_gt) = rest.find('>') else {
            return None;
        };
        let header = &rest[..rel_gt];
        let after_open = lt + 1 + rel_gt + 1;
        if tag_matches(header, local_name) {
            if header.trim_end().ends_with('/') {
                return Some("");
            }
            let close_len = find_closing_tag_start(&xml[after_open..], local_name)?;
            return Some(&xml[after_open..after_open + close_len]);
        }
        cursor = after_open;
    }
    None
}

fn find_closing_tag_start(xml: &str, local_name: &str) -> Option<usize> {
    let mut cursor = 0usize;
    while let Some(rel_lt) = xml[cursor..].find("</") {
        let lt = cursor + rel_lt;
        let rest = &xml[lt + 2..];
        let Some(rel_gt) = rest.find('>') else {
            return None;
        };
        if tag_matches(rest[..rel_gt].trim(), local_name) {
            return Some(lt);
        }
        cursor = lt + 2 + rel_gt + 1;
    }
    None
}

fn tag_matches(header: &str, local_name: &str) -> bool {
    if header.starts_with('/') || header.starts_with('?') || header.starts_with('!') {
        return false;
    }
    let name_end = header
        .find(|c: char| c.is_ascii_whitespace() || c == '/')
        .unwrap_or(header.len());
    let qname = &header[..name_end];
    let local = qname.rsplit_once(':').map_or(qname, |(_, l)| l);
    local == local_name
}

fn extract_attr(open_tag: &str, attr_name: &str) -> Option<String> {
    let bytes = open_tag.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(rel) = open_tag[i..].find(attr_name) else {
            return None;
        };
        let pos = i + rel;
        let before_ok = pos > 0 && bytes[pos - 1].is_ascii_whitespace();
        let after = pos + attr_name.len();
        if before_ok && after < bytes.len() {
            let tail = open_tag[after..].trim_start();
            if let Some(after_eq) = tail.strip_prefix('=') {
                let val_start = after_eq.trim_start();
                let quote = val_start.chars().next()?;
                if quote == '"' || quote == '\'' {
                    let inner = &val_start[quote.len_utf8()..];
                    let end = inner.find(quote)?;
                    return Some(xml_unescape(&inner[..end]));
                }
            }
        }
        i = after;
    }
    None
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

fn xml_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        let Some(semi) = after_amp.find(';') else {
            out.push_str(&rest[amp..]);
            return out;
        };
        let entity = &after_amp[..semi];
        if let Some(ch) = decode_entity(entity) {
            out.push(ch);
        } else {
            out.push('&');
            out.push_str(entity);
            out.push(';');
        }
        rest = &after_amp[semi + 1..];
    }
    out.push_str(rest);
    out
}

fn decode_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            if let Some(hex) = entity.strip_prefix("#x").or_else(|| entity.strip_prefix("#X")) {
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
            } else if let Some(dec) = entity.strip_prefix('#') {
                dec.parse::<u32>().ok().and_then(char::from_u32)
            } else {
                None
            }
        }
    }
}

fn normalize_hex_opt(raw: &str) -> Option<String> {
    let h = raw.trim().trim_start_matches('#');
    if h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(h.to_ascii_uppercase())
    } else {
        None
    }
}

fn normalize_hex_bare(raw: &str, fallback: &str) -> String {
    normalize_hex_opt(raw)
        .or_else(|| normalize_hex_opt(fallback))
        .unwrap_or_else(|| "FFFFFF".to_string())
}

fn non_empty_or<'a>(raw: &'a str, fallback: &'a str) -> &'a str {
    let trimmed = raw.trim();
    if trimmed.is_empty() { fallback } else { trimmed }
}

fn is_dark_hex(bare_hex: &str) -> bool {
    let r = u8::from_str_radix(&bare_hex[0..2], 16).unwrap_or(255) as f32;
    let g = u8::from_str_radix(&bare_hex[2..4], 16).unwrap_or(255) as f32;
    let b = u8::from_str_radix(&bare_hex[4..6], 16).unwrap_or(255) as f32;
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    luma < 128.0
}

fn contrast_text_hex(bg_bare_hex: &str) -> &'static str {
    if is_dark_hex(bg_bare_hex) { "F8FAFC" } else { "1E293B" }
}

#[cfg(test)]
mod tests {
    use super::{OfficeThemeSpec, export_thmx_bytes, import_thmx_bytes};

    #[test]
    fn thmx_round_trip_preserves_name_colors_and_fonts() {
        let spec = OfficeThemeSpec {
            name: "Deccan Dusk & Saffron".to_string(),
            bg_hex: "#FAF6F0".to_string(),
            accent_hex: "#C43E1C".to_string(),
            accents: [
                "#C43E1C".to_string(),
                "#FF9933".to_string(),
                "#138808".to_string(),
                "#0F337D".to_string(),
                "#7C3AED".to_string(),
                "#0D9488".to_string(),
            ],
            heading_font: "Noto Serif Devanagari".to_string(),
            body_font: "Inter".to_string(),
        };

        let bytes = export_thmx_bytes(&spec).expect("export .thmx succeeds");
        let imported = import_thmx_bytes(&bytes).expect("import .thmx succeeds");
        assert_eq!(imported, spec);
    }
}
