//! Pure-Rust OOXML `.pptx` writer & reader so **LibreOffice Impress** (and PowerPoint) can
//! open, convert, render, and round-trip `SlideDeck` files faithfully with zero external deps.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::model::{
    AnimTrigger, AnimationKind, ShapeKind, Slide, SlideDeck, SlideElement, SlideLayout, SlideSize,
    TextAlign, TransitionKind,
};

const BHARAT_META_PATH: &str = "ppt/bharatMeta.json";
const MAX_BHARAT_META_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
struct BharatElementMeta {
    kind: ShapeKind,
    animation: AnimationKind,
    anim_trigger: AnimTrigger,
    anim_delay_ms: u32,
    anim_duration_ms: u32,
    group_id: Option<u32>,
    is_footer: bool,
    smart_art_json: Option<String>,
    chart_data: Vec<(String, f32)>,
}

impl Default for BharatElementMeta {
    fn default() -> Self {
        Self {
            kind: ShapeKind::TextBox,
            animation: AnimationKind::None,
            anim_trigger: AnimTrigger::OnClick,
            anim_delay_ms: 0,
            anim_duration_ms: 450,
            group_id: None,
            is_footer: false,
            smart_art_json: None,
            chart_data: Vec::new(),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct BharatSlideMeta {
    layout: SlideLayout,
    bg_hex: String,
    bg_gradient_end_hex: Option<String>,
    accent_hex: String,
    transition: TransitionKind,
    transition_ms: u32,
    auto_advance_ms: Option<u32>,
    rehearse_ms: u32,
    hidden: bool,
    legacy_prefix_count: usize,
    elements: Vec<BharatElementMeta>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct BharatDeckMeta {
    version: u32,
    theme_name: String,
    bg_hex: String,
    accent_hex: String,
    master_footer: String,
    slide_size: SlideSize,
    slides: Vec<BharatSlideMeta>,
}

fn build_bharat_meta(deck: &SlideDeck) -> BharatDeckMeta {
    BharatDeckMeta {
        version: 1,
        theme_name: deck.theme_name.clone(),
        bg_hex: deck.bg_hex.clone(),
        accent_hex: deck.accent_hex.clone(),
        master_footer: deck.master_footer.clone(),
        slide_size: deck.slide_size,
        slides: deck
            .slides
            .iter()
            .map(|s| BharatSlideMeta {
                layout: s.layout,
                bg_hex: s.bg_hex.clone(),
                bg_gradient_end_hex: s.bg_gradient_end_hex.clone(),
                accent_hex: s.accent_hex.clone(),
                transition: s.transition,
                transition_ms: s.transition_ms,
                auto_advance_ms: s.auto_advance_ms,
                rehearse_ms: s.rehearse_ms,
                hidden: s.hidden,
                legacy_prefix_count: usize::from(!s.title.trim().is_empty())
                    + usize::from(!s.subtitle.trim().is_empty())
                    + usize::from(!s.bullets.is_empty()),
                elements: s
                    .elements
                    .iter()
                    .map(|el| BharatElementMeta {
                        kind: el.kind,
                        animation: el.animation,
                        anim_trigger: el.anim_trigger,
                        anim_delay_ms: el.anim_delay_ms,
                        anim_duration_ms: el.anim_duration_ms,
                        group_id: el.group_id,
                        is_footer: el.is_footer,
                        smart_art_json: el.smart_art_json.clone(),
                        chart_data: el.chart_data.clone(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn apply_bharat_meta(deck: &mut SlideDeck, meta: BharatDeckMeta) {
    if !meta.theme_name.is_empty() {
        deck.theme_name = meta.theme_name;
    }
    if !meta.bg_hex.is_empty() {
        deck.bg_hex = meta.bg_hex;
    }
    if !meta.accent_hex.is_empty() {
        deck.accent_hex = meta.accent_hex;
    }
    deck.master_footer = meta.master_footer;
    deck.slide_size = meta.slide_size;

    if deck.slides.len() != meta.slides.len() {
        return;
    }
    for (slide, sm) in deck.slides.iter_mut().zip(meta.slides) {
        slide.layout = sm.layout;
        if !sm.bg_hex.is_empty() {
            slide.bg_hex = sm.bg_hex;
        }
        slide.bg_gradient_end_hex = sm.bg_gradient_end_hex;
        if !sm.accent_hex.is_empty() {
            slide.accent_hex = sm.accent_hex;
        }
        slide.transition = sm.transition;
        slide.transition_ms = sm.transition_ms;
        slide.auto_advance_ms = sm.auto_advance_ms;
        slide.rehearse_ms = sm.rehearse_ms;
        slide.hidden = sm.hidden;

        let offset = sm.legacy_prefix_count;
        if slide.elements.len() == offset + sm.elements.len() {
            for (i, em) in sm.elements.into_iter().enumerate() {
                let el = &mut slide.elements[offset + i];
                el.kind = em.kind;
                el.animation = em.animation;
                el.anim_trigger = em.anim_trigger;
                el.anim_delay_ms = em.anim_delay_ms;
                el.anim_duration_ms = em.anim_duration_ms;
                el.group_id = em.group_id;
                el.is_footer = em.is_footer;
                el.smart_art_json = em.smart_art_json;
                el.chart_data = em.chart_data;
            }
        }
    }
}

fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn resolve_entity(raw: &str) -> Option<String> {
    match raw {
        "amp" => Some("&".into()),
        "lt" => Some("<".into()),
        "gt" => Some(">".into()),
        "quot" => Some("\"".into()),
        "apos" => Some("'".into()),
        s if s.starts_with("#x") || s.starts_with("#X") => u32::from_str_radix(&s[2..], 16)
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string()),
        s if s.starts_with('#') => s[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string()),
        _ => None,
    }
}

fn hex_6(s: &str, fallback: &str) -> String {
    let trimmed = s.trim().trim_start_matches('#');
    if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        trimmed.to_ascii_uppercase()
    } else {
        fallback.to_string()
    }
}

fn prst_geom(kind: ShapeKind) -> &'static str {
    match kind {
        ShapeKind::RoundedRect => "roundRect",
        ShapeKind::Ellipse => "ellipse",
        ShapeKind::Triangle => "triangle",
        ShapeKind::Diamond => "diamond",
        ShapeKind::RightArrow => "rightArrow",
        ShapeKind::LeftArrow => "leftArrow",
        ShapeKind::Callout => "wedgeRectCallout",
        ShapeKind::Star => "star5",
        ShapeKind::Line | ShapeKind::Connector => "line",
        _ => "rect",
    }
}

fn kind_from_prst(prst: &str, is_tx_box: bool) -> ShapeKind {
    if is_tx_box {
        return ShapeKind::TextBox;
    }
    match prst {
        "roundRect" => ShapeKind::RoundedRect,
        "ellipse" => ShapeKind::Ellipse,
        "triangle" | "rtTriangle" => ShapeKind::Triangle,
        "diamond" => ShapeKind::Diamond,
        "rightArrow" => ShapeKind::RightArrow,
        "leftArrow" => ShapeKind::LeftArrow,
        "wedgeRectCallout" | "callout1" | "wedgeRoundRectCallout" => ShapeKind::Callout,
        "star5" | "star4" | "star6" => ShapeKind::Star,
        "line" | "straightConnector1" => ShapeKind::Line,
        _ => ShapeKind::Rect,
    }
}

fn media_content_type(ext: &str) -> &'static str {
    match ext {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        _ => "image/png",
    }
}

fn normalize_image_ext(path: &Path) -> Option<String> {
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())?;
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => Some(ext),
        _ => None,
    }
}

fn alpha_xml(opacity: f32) -> String {
    let op = opacity.clamp(0.0, 1.0);
    if op < 0.999 {
        let amt = (op * 100_000.0).round() as u32;
        format!(r#"<a:alpha val="{amt}"/>"#)
    } else {
        String::new()
    }
}

struct MediaEntry {
    zip_path: String,
    ext: String,
    bytes: Vec<u8>,
}

/// Write a `SlideDeck` as a genuine OOXML `.pptx` byte vector.
pub fn export_pptx_bytes(deck: &SlideDeck) -> Result<Vec<u8>, String> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zw = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        let n = deck.slides.len().max(1);
        let (cx, cy) = deck.slide_size.emu();

        // Pre-collect embedded media across all slides so [Content_Types].xml & slide .rels match.
        let mut media_entries: Vec<MediaEntry> = Vec::new();
        let mut used_media_exts: HashSet<String> = HashSet::new();
        let mut slide_pic_rids: Vec<HashMap<u32, String>> = Vec::with_capacity(deck.slides.len());
        let mut slide_media_rels: Vec<Vec<(String, String)>> = Vec::with_capacity(deck.slides.len());

        for slide in &deck.slides {
            let mut pic_rids = HashMap::new();
            let mut rels_list = Vec::new();
            let mut next_rid = 3u32;
            for el in &slide.elements {
                if el.kind == ShapeKind::Picture
                    && let Some(ref ipath) = el.image_path
                {
                    let p = Path::new(ipath);
                    if let (Some(ext), Ok(bytes)) = (normalize_image_ext(p), fs::read(p))
                        && !bytes.is_empty()
                    {
                        let idx = media_entries.len() + 1;
                        let fname = format!("image{idx}.{ext}");
                        let rid = format!("rId{next_rid}");
                        next_rid += 1;
                        let rel_target = format!("../media/{fname}");
                        used_media_exts.insert(ext.clone());
                        media_entries.push(MediaEntry {
                            zip_path: format!("ppt/media/{fname}"),
                            ext,
                            bytes,
                        });
                        pic_rids.insert(el.id, rid.clone());
                        rels_list.push((rid, rel_target));
                    }
                }
            }
            slide_pic_rids.push(pic_rids);
            slide_media_rels.push(rels_list);
        }

        // Pre-collect comment authors across all slides so `ppt/commentAuthors.xml` & `<p:cm authorId>` match.
        let mut comment_authors: Vec<(u32, String)> = Vec::new();
        let mut comment_author_ids: HashMap<String, u32> = HashMap::new();
        for slide in &deck.slides {
            for c in &slide.comments {
                if !comment_author_ids.contains_key(&c.author) {
                    let aid = comment_authors.len() as u32;
                    comment_author_ids.insert(c.author.clone(), aid);
                    comment_authors.push((aid, c.author.clone()));
                }
            }
        }
        let has_comments = !comment_authors.is_empty();

        // 1. [Content_Types].xml
        let mut ct = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>"#,
        );
        let mut sorted_exts: Vec<String> = used_media_exts.into_iter().collect();
        sorted_exts.sort();
        for ext in &sorted_exts {
            ct.push_str(&format!(
                "\n  <Default Extension=\"{ext}\" ContentType=\"{}\"/>",
                media_content_type(ext)
            ));
        }
        ct.push_str(
            r#"
  <Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>
  <Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>
  <Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>
  <Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>
  <Override PartName="/ppt/bharatMeta.json" ContentType="application/json"/>"#,
        );
        if has_comments {
            ct.push_str(
                "\n  <Override PartName=\"/ppt/commentAuthors.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.commentAuthors+xml\"/>",
            );
        }
        for i in 1..=n {
            ct.push_str(&format!(
                "\n  <Override PartName=\"/ppt/slides/slide{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>"
            ));
            ct.push_str(&format!(
                "\n  <Override PartName=\"/ppt/notesSlides/notesSlide{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml\"/>"
            ));
            if deck.slides.get(i - 1).is_some_and(|s| !s.comments.is_empty()) {
                ct.push_str(&format!(
                    "\n  <Override PartName=\"/ppt/comments/comment{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.comments+xml\"/>"
                ));
            }
        }
        ct.push_str("\n</Types>");
        put_xml(&mut zw, "[Content_Types].xml", &ct, opts)?;

        // 2. _rels/.rels
        let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>
</Relationships>"#;
        put_xml(&mut zw, "_rels/.rels", root_rels, opts)?;

        // 3. ppt/presentation.xml
        let mut pres = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>
  <p:sldIdLst>"#,
        );
        for i in 1..=n {
            pres.push_str(&format!("\n    <p:sldId id=\"{}\" r:id=\"rId{}\"/>", 255 + i, 2 + i));
        }
        pres.push_str(&format!(
            "\n  </p:sldIdLst>\n  <p:sldSz cx=\"{cx}\" cy=\"{cy}\"/>\n  <p:notesSz cx=\"6858000\" cy=\"9144000\"/>\n</p:presentation>"
        ));
        put_xml(&mut zw, "ppt/presentation.xml", &pres, opts)?;

        // 4. ppt/_rels/presentation.xml.rels
        let mut prels = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/>"#,
        );
        for i in 1..=n {
            prels.push_str(&format!(
                "\n  <Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{i}.xml\"/>",
                2 + i
            ));
        }
        if has_comments {
            prels.push_str(&format!(
                "\n  <Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/commentAuthors\" Target=\"commentAuthors.xml\"/>",
                3 + n
            ));
        }
        prels.push_str("\n</Relationships>");
        put_xml(&mut zw, "ppt/_rels/presentation.xml.rels", &prels, opts)?;

        if has_comments {
            let authors_xml = crate::powerpoint2007::build_comment_authors_xml(&comment_authors);
            put_xml(&mut zw, "ppt/commentAuthors.xml", &authors_xml, opts)?;
        }

        // Lossless Bharat Slides metadata sidecar inside the .pptx ZIP
        let meta_json = serde_json::to_string(&build_bharat_meta(deck))
            .map_err(|e| format!("Failed to serialize {BHARAT_META_PATH}: {e}"))?;
        put_xml(&mut zw, BHARAT_META_PATH, &meta_json, opts)?;

        // 5. Minimal valid theme, slideMaster, slideLayout
        let accent = hex_6(&deck.accent_hex, "C43E1C");
        let theme = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="{}">
  <a:themeElements>
    <a:clrScheme name="Bharat">
      <a:dk1><a:srgbClr val="1E293B"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>
      <a:dk2><a:srgbClr val="0F172A"/></a:dk2><a:lt2><a:srgbClr val="F1F5F9"/></a:lt2>
      <a:accent1><a:srgbClr val="{accent}"/></a:accent1><a:accent2><a:srgbClr val="EA580C"/></a:accent2>
      <a:accent3><a:srgbClr val="059669"/></a:accent3><a:accent4><a:srgbClr val="2563EB"/></a:accent4>
      <a:accent5><a:srgbClr val="7C3AED"/></a:accent5><a:accent6><a:srgbClr val="D97706"/></a:accent6>
      <a:hlink><a:srgbClr val="2563EB"/></a:hlink><a:folHlink><a:srgbClr val="7C3AED"/></a:folHlink>
    </a:clrScheme>
    <a:fontScheme name="Bharat"><a:majorFont><a:latin typeface="Liberation Sans"/></a:majorFont><a:minorFont><a:latin typeface="Liberation Sans"/></a:minorFont></a:fontScheme>
    <a:fmtScheme name="Bharat"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme>
  </a:themeElements>
</a:theme>"#,
            xml_esc(&deck.theme_name)
        );
        put_xml(&mut zw, "ppt/theme/theme1.xml", &theme, opts)?;

        let master = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>
  <p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
  <p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst>
</p:sldMaster>"#;
        put_xml(&mut zw, "ppt/slideMasters/slideMaster1.xml", master, opts)?;

        let mrels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>
</Relationships>"#;
        put_xml(&mut zw, "ppt/slideMasters/_rels/slideMaster1.xml.rels", mrels, opts)?;

        let layout = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank">
  <p:cSld name="Blank"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>
</p:sldLayout>"#;
        put_xml(&mut zw, "ppt/slideLayouts/slideLayout1.xml", layout, opts)?;

        let lrels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>
</Relationships>"#;
        put_xml(&mut zw, "ppt/slideLayouts/_rels/slideLayout1.xml.rels", lrels, opts)?;

        // 6. Embedded media files
        for m in &media_entries {
            let mopts = if matches!(m.ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif") {
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored)
            } else {
                opts
            };
            put_bytes(&mut zw, &m.zip_path, &m.bytes, mopts)?;
        }

        // 7. Slides + speaker notes
        for (idx, slide) in deck.slides.iter().enumerate() {
            let i = idx + 1;
            let sxml = build_slide_xml(slide, cx, cy, &slide_pic_rids[idx]);
            put_xml(&mut zw, &format!("ppt/slides/slide{i}.xml"), &sxml, opts)?;

            let mut srels = format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide{i}.xml"/>"#
            );
            if !slide.comments.is_empty() {
                srels.push_str(&format!(
                    "\n  <Relationship Id=\"rIdCmt\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments\" Target=\"../comments/comment{i}.xml\"/>"
                ));
                let cxml = crate::powerpoint2007::build_comments_xml_with_authors(
                    &slide.comments,
                    &comment_author_ids,
                );
                put_xml(&mut zw, &format!("ppt/comments/comment{i}.xml"), &cxml, opts)?;
            }
            for (rid, target) in &slide_media_rels[idx] {
                srels.push_str(&format!(
                    "\n  <Relationship Id=\"{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"{target}\"/>"
                ));
            }
            srels.push_str("\n</Relationships>");
            put_xml(&mut zw, &format!("ppt/slides/_rels/slide{i}.xml.rels"), &srels, opts)?;

            let nxml = build_notes_xml(&slide.notes);
            put_xml(&mut zw, &format!("ppt/notesSlides/notesSlide{i}.xml"), &nxml, opts)?;

            let nrels = format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="../slides/slide{i}.xml"/>
</Relationships>"#
            );
            put_xml(&mut zw, &format!("ppt/notesSlides/_rels/notesSlide{i}.xml.rels"), &nrels, opts)?;
        }

        zw.finish().map_err(|e| format!("ZIP finish failed: {e}"))?;
    }
    Ok(buf.into_inner())
}

fn put_xml<W: Write + std::io::Seek>(
    zw: &mut ZipWriter<W>,
    name: &str,
    content: &str,
    opts: SimpleFileOptions,
) -> Result<(), String> {
    put_bytes(zw, name, content.as_bytes(), opts)
}

fn put_bytes<W: Write + std::io::Seek>(
    zw: &mut ZipWriter<W>,
    name: &str,
    bytes: &[u8],
    opts: SimpleFileOptions,
) -> Result<(), String> {
    zw.start_file(name, opts)
        .map_err(|e| format!("ZIP entry {name}: {e}"))?;
    zw.write_all(bytes)
        .map_err(|e| format!("ZIP write {name}: {e}"))
}

fn build_slide_xml(
    slide: &Slide,
    cx: u64,
    cy: u64,
    pic_rids: &HashMap<u32, String>,
) -> String {
    let bg = hex_6(&slide.bg_hex, "FFFFFF");
    let accent = hex_6(&slide.accent_hex, "C43E1C");
    let hidden_attr = if slide.hidden { r#" show="0""# } else { "" };

    let mut shapes = String::new();
    let mut sid = 2u32;

    // Top accent bar
    shapes.push_str(&format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="AccentBar"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="91440"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{accent}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#
    ));
    sid += 1;

    // Legacy Title / Subtitle / Bullets (if unpromoted)
    if !slide.title.trim().is_empty() {
        let ty = if slide.layout == SlideLayout::Title { cy / 3 } else { 420_000 };
        let th = 900_000;
        let tcolor = if bg.starts_with('0') || bg.starts_with('1') { "F8FAFC" } else { "0F172A" };
        let sz = if slide.layout == SlideLayout::Title { 4000 } else { 2800 };
        shapes.push_str(&format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Title"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="700000" y="{ty}"/><a:ext cx="{}" cy="{th}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr><a:normAutofit/></a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr sz="{sz}" b="1"><a:solidFill><a:srgbClr val="{tcolor}"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>"#,
            cx.saturating_sub(1_400_000),
            xml_esc(&slide.title)
        ));
        sid += 1;
    }

    if !slide.subtitle.trim().is_empty() {
        let sy = if slide.layout == SlideLayout::Title { cy / 3 + 980_000 } else { 1_320_000 };
        let scolor = if bg.starts_with('0') || bg.starts_with('1') { "CBD5E1" } else { "475569" };
        shapes.push_str(&format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Subtitle"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="700000" y="{sy}"/><a:ext cx="{}" cy="600000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr><a:normAutofit/></a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr sz="1800"><a:solidFill><a:srgbClr val="{scolor}"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>"#,
            cx.saturating_sub(1_400_000),
            xml_esc(&slide.subtitle)
        ));
        sid += 1;
    }

    if !slide.bullets.is_empty() {
        let bcolor = if bg.starts_with('0') || bg.starts_with('1') { "E2E8F0" } else { "1E293B" };
        let mut paras = String::new();
        for b in &slide.bullets {
            paras.push_str(&format!(
                r#"<a:p><a:pPr marL="285750"><a:buChar char="•"/></a:pPr><a:r><a:rPr sz="1800"><a:solidFill><a:srgbClr val="{bcolor}"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p>"#,
                xml_esc(b)
            ));
        }
        shapes.push_str(&format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="Content"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="700000" y="1900000"/><a:ext cx="{}" cy="4000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr><a:normAutofit/></a:bodyPr><a:lstStyle/>{paras}</p:txBody></p:sp>"#,
            cx.saturating_sub(1_400_000)
        ));
        sid += 1;
    }

    // Elements (shapes, textboxes, tables, pictures)
    for el in &slide.elements {
        let pic_rid = pic_rids.get(&el.id).map(String::as_str);
        shapes.push_str(&element_to_xml(el, sid, cx, cy, pic_rid));
        sid += 1;
    }

    let trans = match slide.transition {
        TransitionKind::Fade => r#"<p:transition spd="med"><p:fade/></p:transition>"#,
        TransitionKind::Push => r#"<p:transition spd="med"><p:push dir="l"/></p:transition>"#,
        TransitionKind::Wipe => r#"<p:transition spd="med"><p:wipe dir="r"/></p:transition>"#,
        TransitionKind::Split => r#"<p:transition spd="med"><p:split/></p:transition>"#,
        TransitionKind::Cut => r#"<p:transition spd="fast"><p:cut/></p:transition>"#,
        TransitionKind::Reveal => r#"<p:transition spd="med"><p:pull dir="r"/></p:transition>"#,
        TransitionKind::Morph => r#"<p:transition spd="med"><p:fade thruBlk="0"/></p:transition>"#,
        TransitionKind::None => "",
    };
    let timing = crate::powerpoint2007::build_timing_xml(slide);

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"{hidden_attr}>
  <p:cSld>
    <p:bg><p:bgPr><a:solidFill><a:srgbClr val="{bg}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr/>
      {shapes}
    </p:spTree>
  </p:cSld>
  {trans}
  {timing}
</p:sld>"#
    )
}

fn build_xfrm_xml(el: &SlideElement, cx: u64, cy: u64) -> String {
    let x = (el.x.clamp(-1.0, 2.0) * cx as f32).round() as i64;
    let y = (el.y.clamp(-1.0, 2.0) * cy as f32).round() as i64;
    let w = (el.w.max(0.002) * cx as f32).round() as u64;
    let h = (el.h.max(0.002) * cy as f32).round() as u64;
    let rot_attr = if el.rotation_deg.abs() > 0.01 {
        let rot = (el.rotation_deg * 60_000.0).round() as i64;
        format!(r#" rot="{rot}""#)
    } else {
        String::new()
    };
    format!(r#"<a:xfrm{rot_attr}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>"#)
}

fn align_to_xml(align: TextAlign) -> &'static str {
    match align {
        TextAlign::Left => "l",
        TextAlign::Center => "ctr",
        TextAlign::Right => "r",
        TextAlign::Justify => "just",
    }
}

fn align_from_xml(s: &str) -> TextAlign {
    match s {
        "ctr" => TextAlign::Center,
        "r" => TextAlign::Right,
        "just" | "justLow" | "dist" => TextAlign::Justify,
        _ => TextAlign::Left,
    }
}

fn build_tx_body_xml(el: &SlideElement) -> String {
    let tcol = hex_6(el.text_color_hex.as_deref().unwrap_or("#1E293B"), "1E293B");
    let sz = (el.font_size.max(8.0) * 100.0).round() as u32;
    let b_attr = if el.bold { r#" b="1""# } else { "" };
    let i_attr = if el.italic { r#" i="1""# } else { "" };
    let u_attr = if el.underline { r#" u="sng""# } else { "" };
    let s_attr = if el.strike { r#" strike="sngStrike""# } else { "" };
    let base_attr = if el.superscript {
        r#" baseline="30000""#
    } else if el.subscript {
        r#" baseline="-25000""#
    } else {
        ""
    };
    let algn = align_to_xml(el.align);
    let lvl_attr = if el.list_level > 0 {
        format!(r#" lvl="{}""#, el.list_level)
    } else {
        String::new()
    };
    let ppr_with_bullet = if el.list_level > 0 {
        format!(r#"<a:pPr algn="{algn}"{lvl_attr}><a:buChar char="•"/></a:pPr>"#)
    } else {
        format!(r#"<a:pPr algn="{algn}"/>"#)
    };
    let alpha = alpha_xml(el.opacity);
    let anchor = if el.kind == ShapeKind::TextBox { "t" } else { "ctr" };

    let mut paras = String::new();
    for line in el.text.split('\n') {
        if line.is_empty() {
            paras.push_str(&format!(
                r#"<a:p><a:pPr algn="{algn}"{lvl_attr}/><a:endParaRPr lang="en-US" sz="{sz}"/></a:p>"#
            ));
        } else {
            paras.push_str(&format!(
                r#"<a:p>{ppr_with_bullet}<a:r><a:rPr sz="{sz}"{b_attr}{i_attr}{u_attr}{s_attr}{base_attr}><a:solidFill><a:srgbClr val="{tcol}">{alpha}</a:srgbClr></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p>"#,
                xml_esc(line)
            ));
        }
    }
    format!(r#"<p:txBody><a:bodyPr anchor="{anchor}"><a:normAutofit/></a:bodyPr><a:lstStyle/>{paras}</p:txBody>"#)
}

fn element_to_xml(el: &SlideElement, sid: u32, cx: u64, cy: u64, pic_rid: Option<&str>) -> String {
    let xfrm = build_xfrm_xml(el, cx, cy);

    // Embedded picture (`p:pic`)
    if el.kind == ShapeKind::Picture
        && let Some(rid) = pic_rid
    {
        let alpha_mod = if el.opacity.clamp(0.0, 1.0) < 0.999 {
            let amt = (el.opacity.clamp(0.0, 1.0) * 100_000.0).round() as u32;
            format!(r#"<a:alphaModFix amt="{amt}"/>"#)
        } else {
            String::new()
        };
        let blip = if alpha_mod.is_empty() {
            format!(r#"<a:blip r:embed="{rid}"/>"#)
        } else {
            format!(r#"<a:blip r:embed="{rid}">{alpha_mod}</a:blip>"#)
        };
        return format!(
            r#"<p:pic><p:nvPicPr><p:cNvPr id="{sid}" name="Picture"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill>{blip}<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{xfrm}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
        );
    }

    // Real OOXML table (`p:graphicFrame` / `a:tbl`)
    if el.kind == ShapeKind::Table && !el.table_cells.is_empty() {
        let rows = el.table_cells.len();
        let cols = el.table_cells.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let tw = (el.w.max(0.002) * cx as f32).round() as u64;
        let th = (el.h.max(0.002) * cy as f32).round() as u64;
        let col_w = (tw / cols as u64).max(1);
        let row_h = (th / rows as u64).max(1);
        let mut grid = String::new();
        for _ in 0..cols {
            grid.push_str(&format!(r#"<a:gridCol w="{col_w}"/>"#));
        }
        let tcol = hex_6(el.text_color_hex.as_deref().unwrap_or("#1E293B"), "1E293B");
        let sz = (el.font_size.max(8.0) * 100.0).round() as u32;
        let mut trs = String::new();
        for row in &el.table_cells {
            trs.push_str(&format!(r#"<a:tr h="{row_h}">"#));
            for ci in 0..cols {
                let cell = row.get(ci).map(String::as_str).unwrap_or("");
                let mut paras = String::new();
                for line in cell.split('\n') {
                    paras.push_str(&format!(
                        r#"<a:p><a:r><a:rPr sz="{sz}"><a:solidFill><a:srgbClr val="{tcol}"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p>"#,
                        xml_esc(line)
                    ));
                }
                trs.push_str(&format!(
                    r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{paras}</a:txBody><a:tcPr/></a:tc>"#
                ));
            }
            trs.push_str("</a:tr>");
        }
        let gxfrm = xfrm.replace("<a:xfrm", "<p:xfrm").replace("</a:xfrm>", "</p:xfrm>");
        return format!(
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{sid}" name="Table"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>{gxfrm}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr/><a:tblGrid>{grid}</a:tblGrid>{trs}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#
        );
    }

    let alpha = alpha_xml(el.opacity);
    let fill = el
        .fill_hex
        .as_deref()
        .map(|h| {
            format!(
                r#"<a:solidFill><a:srgbClr val="{}">{alpha}</a:srgbClr></a:solidFill>"#,
                hex_6(h, "C43E1C")
            )
        })
        .unwrap_or_else(|| "<a:noFill/>".into());
    let stroke = el
        .stroke_hex
        .as_deref()
        .map(|h| {
            format!(
                r#"<a:ln w="{}"><a:solidFill><a:srgbClr val="{}">{alpha}</a:srgbClr></a:solidFill></a:ln>"#,
                (el.stroke_width * 12700.0).round() as u64,
                hex_6(h, "9A3412")
            )
        })
        .unwrap_or_else(|| "<a:ln><a:noFill/></a:ln>".into());
    let geom = prst_geom(el.kind);
    let cnv_sp = if el.kind == ShapeKind::TextBox {
        r#"<p:cNvSpPr txBox="1"/>"#
    } else {
        "<p:cNvSpPr/>"
    };
    let tx_body = if el.text.is_empty() && matches!(el.kind, ShapeKind::Line | ShapeKind::Connector) {
        String::new()
    } else {
        build_tx_body_xml(el)
    };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="{}"/>{cnv_sp}<p:nvPr/></p:nvSpPr><p:spPr>{xfrm}<a:prstGeom prst="{geom}"><a:avLst/></a:prstGeom>{fill}{stroke}</p:spPr>{tx_body}</p:sp>"#,
        xml_esc(el.kind.label())
    )
}

fn build_notes_xml(notes: &str) -> String {
    let mut paras = String::new();
    for line in notes.split('\n') {
        paras.push_str(&format!(
            r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>{}</a:t></a:r></a:p>"#,
            xml_esc(line)
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:notes xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>
    <p:sp><p:nvSpPr><p:cNvPr id="2" name="Notes"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/>
      <p:txBody><a:bodyPr/><a:lstStyle/>{paras}</p:txBody>
    </p:sp>
  </p:spTree></p:cSld>
</p:notes>"#
    )
}

pub fn write_pptx(deck: &SlideDeck, path: &Path) -> Result<(), String> {
    let bytes = export_pptx_bytes(deck)?;
    fs::write(path, bytes).map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

fn attr_str(e: &BytesStart<'_>, target_local: &[u8]) -> Option<String> {
    for attr in e.attributes().flatten() {
        let key = attr.key.as_ref();
        let local = key.rsplit(|b| *b == b':').next().unwrap_or(key);
        if local == target_local
            && let Ok(val) = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
        {
            return Some(val.into_owned());
        }
    }
    None
}

fn attr_raw_match(e: &BytesStart<'_>, name: &[u8]) -> Option<String> {
    for attr in e.attributes().flatten() {
        if attr.key.as_ref() == name
            && let Ok(val) = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
        {
            return Some(val.into_owned());
        }
    }
    None
}

fn resolve_zip_path(base_xml_path: &str, target: &str) -> String {
    let t = target.replace('\\', "/");
    if let Some(abs) = t.strip_prefix('/') {
        return abs.to_string();
    }
    let base_dir = base_xml_path
        .rsplit_once('/')
        .map(|(d, _)| d)
        .unwrap_or("");
    let mut parts: Vec<&str> = base_dir.split('/').filter(|s| !s.is_empty()).collect();
    for seg in t.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn parse_rels(xml: &str) -> HashMap<String, (String, String)> {
    let mut out = HashMap::new();
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e))
                if e.local_name().as_ref() == b"Relationship" =>
            {
                if let (Some(id), Some(target)) =
                    (attr_str(&e, b"Id"), attr_str(&e, b"Target"))
                {
                    let rtype = attr_str(&e, b"Type").unwrap_or_default();
                    out.insert(id, (rtype, target));
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

fn parse_presentation_xml(xml: &str) -> (u64, u64, Vec<String>) {
    let mut cx = 12_192_000u64;
    let mut cy = 6_858_000u64;
    let mut rids = Vec::new();
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => match e.local_name().as_ref() {
                b"sldSz" => {
                    if let Some(v) = attr_str(&e, b"cx").and_then(|s| s.parse::<u64>().ok()) {
                        cx = v.max(1);
                    }
                    if let Some(v) = attr_str(&e, b"cy").and_then(|s| s.parse::<u64>().ok()) {
                        cy = v.max(1);
                    }
                }
                b"sldId" => {
                    if let Some(rid) = attr_raw_match(&e, b"r:id").or_else(|| attr_str(&e, b"id")) {
                        // Prefer r:id; skip numeric-only sldId id fallback
                        if rid.starts_with("rId") || attr_raw_match(&e, b"r:id").is_some() {
                            rids.push(rid);
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    (cx, cy, rids)
}

fn read_zip_string<R: Read + std::io::Seek>(za: &mut ZipArchive<R>, name: &str) -> Option<String> {
    let mut s = String::new();
    za.by_name(name).ok()?.read_to_string(&mut s).ok()?;
    Some(s)
}

fn read_zip_string_capped<R: Read + std::io::Seek>(
    za: &mut ZipArchive<R>,
    name: &str,
    max_bytes: u64,
) -> Option<String> {
    let f = za.by_name(name).ok()?;
    let mut data = Vec::new();
    f.take(max_bytes.saturating_add(1))
        .read_to_end(&mut data)
        .ok()?;
    if data.len() as u64 > max_bytes {
        return None;
    }
    String::from_utf8(data).ok()
}

fn read_zip_bytes<R: Read + std::io::Seek>(za: &mut ZipArchive<R>, name: &str) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    za.by_name(name).ok()?.read_to_end(&mut data).ok()?;
    Some(data)
}

fn extract_media_to_temp(zip_path: &str, bytes: &[u8]) -> Option<String> {
    let ext = Path::new(zip_path)
        .extension()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| "png".into());
    let stem = Path::new(zip_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "img".into());
    let dir = std::env::temp_dir().join("bharat-slides-media");
    fs::create_dir_all(&dir).ok()?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let safe_stem: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let out_path: PathBuf = dir.join(format!("{safe_stem}-{}-{nanos}.{ext}", std::process::id()));
    fs::write(&out_path, bytes).ok()?;
    Some(out_path.to_string_lossy().into_owned())
}

/// Read an OOXML `.pptx` byte slice into a `SlideDeck`, respecting `.rels` slide order,
/// slide dimensions, `.rels`-mapped speaker notes, XML entities, positioned shapes/textboxes,
/// tables, and embedded media.
pub fn import_pptx_bytes(bytes: &[u8], title: impl Into<String>) -> Result<SlideDeck, String> {
    let mut za =
        ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Invalid .pptx archive: {e}"))?;

    // 1. Parse ppt/presentation.xml + ppt/_rels/presentation.xml.rels
    let (slide_cx, slide_cy, ordered_rids) = read_zip_string(&mut za, "ppt/presentation.xml")
        .map(|xml| parse_presentation_xml(&xml))
        .unwrap_or((12_192_000, 6_858_000, Vec::new()));
    let pres_rels = read_zip_string(&mut za, "ppt/_rels/presentation.xml.rels")
        .map(|xml| parse_rels(&xml))
        .unwrap_or_default();

    let comment_authors_path = pres_rels
        .values()
        .find(|(rtype, _)| rtype.ends_with("/commentAuthors") || rtype.contains("commentAuthors"))
        .map(|(_, target)| resolve_zip_path("ppt/presentation.xml", target))
        .unwrap_or_else(|| "ppt/commentAuthors.xml".to_string());
    let comment_authors: HashMap<u32, String> = read_zip_string(&mut za, &comment_authors_path)
        .map(|xml| crate::powerpoint2007::parse_comment_authors_xml(&xml))
        .unwrap_or_default();

    let mut slide_names: Vec<String> = ordered_rids
        .iter()
        .filter_map(|rid| pres_rels.get(rid))
        .filter(|(rtype, _)| rtype.ends_with("/slide") || rtype.contains("relationships/slide"))
        .map(|(_, target)| resolve_zip_path("ppt/presentation.xml", target))
        .filter(|path| za.by_name(path).is_ok())
        .collect();

    if slide_names.is_empty() {
        slide_names = (0..za.len())
            .filter_map(|i| za.by_index(i).ok().map(|f| f.name().to_string()))
            .filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml"))
            .collect();
        slide_names.sort_by_key(|n| {
            n.trim_start_matches("ppt/slides/slide")
                .trim_end_matches(".xml")
                .parse::<usize>()
                .unwrap_or(9999)
        });
    }

    if slide_names.is_empty() {
        return Err("No slides found inside .pptx".into());
    }

    let slide_size = if (slide_cx as f32 / slide_cy.max(1) as f32) < 1.55 {
        SlideSize::Standard4x3
    } else {
        SlideSize::Widescreen16x9
    };

    let mut deck = SlideDeck {
        title: title.into(),
        theme_name: "PowerPoint Coral".into(),
        bg_hex: "#FFFFFF".into(),
        accent_hex: "#C43E1C".into(),
        slide_size,
        master_footer: String::new(),
        slides: Vec::new(),
        active_slide: 0,
        next_id: 1,
    };

    for sname in &slide_names {
        let sxml = read_zip_string(&mut za, sname).ok_or_else(|| format!("Missing {sname}"))?;

        // Parse slide's .rels file to locate real notesSlide & embedded media paths.
        let (sdir, sfile) = sname.rsplit_once('/').unwrap_or(("", sname.as_str()));
        let rels_path = if sdir.is_empty() {
            format!("_rels/{sfile}.rels")
        } else {
            format!("{sdir}/_rels/{sfile}.rels")
        };
        let srels = read_zip_string(&mut za, &rels_path)
            .map(|xml| parse_rels(&xml))
            .unwrap_or_default();

        let mut notes_path: Option<String> = None;
        let mut comments_path: Option<String> = None;
        let mut image_targets: HashMap<String, String> = HashMap::new();
        for (rid, (rtype, target)) in &srels {
            let resolved = resolve_zip_path(sname, target);
            if rtype.ends_with("/notesSlide") || rtype.contains("notesSlide") {
                notes_path = Some(resolved);
            } else if rtype.ends_with("/comments") || rtype.contains("relationships/comments") {
                comments_path = Some(resolved);
            } else if rtype.ends_with("/image") || rtype.contains("relationships/image") {
                image_targets.insert(rid.clone(), resolved);
            }
        }

        // Pre-read referenced image bytes & extract to temp files so UI can display & re-export.
        let mut image_files: HashMap<String, String> = HashMap::new();
        for (rid, zpath) in &image_targets {
            if let Some(mbytes) = read_zip_bytes(&mut za, zpath)
                && let Some(local) = extract_media_to_temp(zpath, &mbytes)
            {
                image_files.insert(rid.clone(), local);
            }
        }

        let sid = deck.alloc_id();
        let mut slide = Slide::new(sid, SlideLayout::Blank, "");
        parse_slide_xml(&sxml, slide_cx, slide_cy, &image_files, &mut deck, &mut slide);

        if let Some(np) = notes_path
            && let Some(nxml) = read_zip_string(&mut za, &np)
        {
            slide.notes = extract_xml_paragraphs(&nxml).join("\n");
        }
        if let Some(cp) = comments_path
            && let Some(cxml) = read_zip_string(&mut za, &cp)
        {
            slide.comments = crate::powerpoint2007::parse_comments_xml_with_authors(
                &cxml,
                &mut deck.next_id,
                &comment_authors,
            );
        }
        deck.slides.push(slide);
    }

    // Apply lossless Bharat Slides metadata sidecar if present (external .pptx files omit it).
    if let Some(meta_json) = read_zip_string_capped(&mut za, BHARAT_META_PATH, MAX_BHARAT_META_BYTES)
        && let Ok(meta) = serde_json::from_str::<BharatDeckMeta>(&meta_json)
    {
        apply_bharat_meta(&mut deck, meta);
    }

    Ok(deck)
}

#[derive(Default)]
struct ShapeDraft {
    name: String,
    is_tx_box: bool,
    has_xfrm: bool,
    x_emu: i64,
    y_emu: i64,
    w_emu: u64,
    h_emu: u64,
    rot_deg: f32,
    prst: String,
    fill_hex: Option<String>,
    fill_alpha: Option<f32>,
    stroke_hex: Option<String>,
    stroke_width: f32,
    paragraphs: Vec<String>,
    cur_para: String,
    align: TextAlign,
    list_level: u8,
    font_size: f32,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    superscript: bool,
    subscript: bool,
    text_color_hex: Option<String>,
    text_alpha: Option<f32>,
}

impl ShapeDraft {
    fn new() -> Self {
        Self {
            font_size: 16.0,
            stroke_width: 1.5,
            ..Default::default()
        }
    }
}

#[derive(Default)]
struct PicDraft {
    has_xfrm: bool,
    x_emu: i64,
    y_emu: i64,
    w_emu: u64,
    h_emu: u64,
    rot_deg: f32,
    embed_rid: Option<String>,
    opacity: f32,
}

#[derive(Default)]
struct TableDraft {
    has_xfrm: bool,
    x_emu: i64,
    y_emu: i64,
    w_emu: u64,
    h_emu: u64,
    rot_deg: f32,
    rows: Vec<Vec<String>>,
    cur_row: Vec<String>,
    cur_cell_paras: Vec<String>,
    cur_para: String,
    has_tbl: bool,
}

#[allow(clippy::cognitive_complexity)]
fn parse_slide_xml(
    xml: &str,
    slide_cx: u64,
    slide_cy: u64,
    image_files: &HashMap<String, String>,
    deck: &mut SlideDeck,
    slide: &mut Slide,
) {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();

    let mut cur_sp: Option<ShapeDraft> = None;
    let mut cur_pic: Option<PicDraft> = None;
    let mut cur_tbl: Option<TableDraft> = None;
    let mut in_bg = false;
    let mut in_sp_pr = false;
    let mut in_ln = false;
    let mut in_tx_body = false;
    let mut in_p = false;
    let mut in_rpr = false;
    let mut in_t = false;
    let mut in_tbl = false;
    let mut in_tc = false;
    let mut in_transition = false;
    let mut fallback_y = 0usize;

    let fc_x = slide_cx.max(1) as f32;
    let fc_y = slide_cy.max(1) as f32;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let lname = e.local_name();
                match lname.as_ref() {
                    b"sld" => {
                        if attr_str(&e, b"show").as_deref() == Some("0") {
                            slide.hidden = true;
                        }
                    }
                    b"bg" => in_bg = true,
                    b"transition" => in_transition = true,
                    b"sp" if cur_sp.is_none() && cur_pic.is_none() && cur_tbl.is_none() => {
                        cur_sp = Some(ShapeDraft::new());
                    }
                    b"pic" if cur_pic.is_none() => {
                        cur_pic = Some(PicDraft { opacity: 1.0, ..Default::default() });
                    }
                    b"graphicFrame" if cur_tbl.is_none() => {
                        cur_tbl = Some(TableDraft::default());
                    }
                    b"tbl" if cur_tbl.is_some() => {
                        in_tbl = true;
                        if let Some(t) = cur_tbl.as_mut() {
                            t.has_tbl = true;
                        }
                    }
                    b"tr" if in_tbl => {
                        if let Some(t) = cur_tbl.as_mut() {
                            t.cur_row.clear();
                        }
                    }
                    b"tc" if in_tbl => {
                        in_tc = true;
                        if let Some(t) = cur_tbl.as_mut() {
                            t.cur_cell_paras.clear();
                        }
                    }
                    b"spPr" => in_sp_pr = true,
                    b"ln" => {
                        in_ln = true;
                        if in_sp_pr
                            && let Some(sp) = cur_sp.as_mut()
                            && let Some(w) = attr_str(&e, b"w").and_then(|s| s.parse::<f32>().ok())
                        {
                            sp.stroke_width = (w / 12_700.0).max(0.5);
                        }
                    }
                    b"txBody" => in_tx_body = true,
                    b"xfrm" => {
                        let rot = attr_str(&e, b"rot")
                            .and_then(|s| s.parse::<f32>().ok())
                            .map(|v| v / 60_000.0)
                            .unwrap_or(0.0);
                        if let Some(sp) = cur_sp.as_mut() {
                            sp.has_xfrm = true;
                            sp.rot_deg = rot;
                        } else if let Some(pic) = cur_pic.as_mut() {
                            pic.has_xfrm = true;
                            pic.rot_deg = rot;
                        } else if let Some(tbl) = cur_tbl.as_mut() {
                            tbl.has_xfrm = true;
                            tbl.rot_deg = rot;
                        }
                    }
                    b"p" if in_tx_body || in_tc => {
                        in_p = true;
                        if in_tc && let Some(t) = cur_tbl.as_mut() {
                            t.cur_para.clear();
                        } else if let Some(sp) = cur_sp.as_mut() {
                            sp.cur_para.clear();
                        }
                    }
                    b"rPr" if in_p && !in_tc => {
                        in_rpr = true;
                        if let Some(sp) = cur_sp.as_mut() {
                            apply_rpr_attrs(sp, &e);
                        }
                    }
                    b"pPr" if in_p && !in_tc => {
                        if let Some(sp) = cur_sp.as_mut() {
                            apply_ppr_attrs(sp, &e);
                        }
                    }
                    b"t" if in_p => in_t = true,
                    b"cNvPr" => {
                        if let Some(sp) = cur_sp.as_mut()
                            && let Some(n) = attr_str(&e, b"name")
                        {
                            sp.name = n;
                        }
                    }
                    b"cNvSpPr" => {
                        if let Some(sp) = cur_sp.as_mut()
                            && matches!(attr_str(&e, b"txBox").as_deref(), Some("1") | Some("true"))
                        {
                            sp.is_tx_box = true;
                        }
                    }
                    b"blip" => {
                        if let Some(pic) = cur_pic.as_mut()
                            && let Some(rid) = attr_raw_match(&e, b"r:embed").or_else(|| attr_str(&e, b"embed"))
                        {
                            pic.embed_rid = Some(rid);
                        }
                    }
                    b"prstGeom" => {
                        if let Some(sp) = cur_sp.as_mut()
                            && let Some(p) = attr_str(&e, b"prst")
                        {
                            sp.prst = p;
                        }
                    }
                    b"srgbClr" => {
                        if let Some(val) = attr_str(&e, b"val") {
                            let hex = format!("#{}", hex_6(&val, "1E293B"));
                            if in_bg && cur_sp.is_none() {
                                slide.bg_hex = hex;
                            } else if let Some(sp) = cur_sp.as_mut() {
                                if in_rpr {
                                    sp.text_color_hex = Some(hex);
                                } else if in_ln && in_sp_pr {
                                    sp.stroke_hex = Some(hex);
                                } else if in_sp_pr {
                                    sp.fill_hex = Some(hex);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let lname = e.local_name();
                match lname.as_ref() {
                    b"fade" if in_transition => slide.transition = TransitionKind::Fade,
                    b"push" if in_transition => slide.transition = TransitionKind::Push,
                    b"wipe" if in_transition => slide.transition = TransitionKind::Wipe,
                    b"split" if in_transition => slide.transition = TransitionKind::Split,
                    b"cut" if in_transition => slide.transition = TransitionKind::Cut,
                    b"cNvPr" => {
                        if let Some(sp) = cur_sp.as_mut()
                            && let Some(n) = attr_str(&e, b"name")
                        {
                            sp.name = n;
                        }
                    }
                    b"cNvSpPr" => {
                        if let Some(sp) = cur_sp.as_mut()
                            && matches!(attr_str(&e, b"txBox").as_deref(), Some("1") | Some("true"))
                        {
                            sp.is_tx_box = true;
                        }
                    }
                    b"off" => {
                        let x = attr_str(&e, b"x").and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
                        let y = attr_str(&e, b"y").and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
                        if let Some(sp) = cur_sp.as_mut() {
                            sp.x_emu = x;
                            sp.y_emu = y;
                        } else if let Some(pic) = cur_pic.as_mut() {
                            pic.x_emu = x;
                            pic.y_emu = y;
                        } else if let Some(tbl) = cur_tbl.as_mut() {
                            tbl.x_emu = x;
                            tbl.y_emu = y;
                        }
                    }
                    b"ext" => {
                        let w = attr_str(&e, b"cx").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                        let h = attr_str(&e, b"cy").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                        if let Some(sp) = cur_sp.as_mut() {
                            sp.w_emu = w;
                            sp.h_emu = h;
                        } else if let Some(pic) = cur_pic.as_mut() {
                            pic.w_emu = w;
                            pic.h_emu = h;
                        } else if let Some(tbl) = cur_tbl.as_mut() {
                            tbl.w_emu = w;
                            tbl.h_emu = h;
                        }
                    }
                    b"blip" => {
                        if let Some(pic) = cur_pic.as_mut()
                            && let Some(rid) = attr_raw_match(&e, b"r:embed").or_else(|| attr_str(&e, b"embed"))
                        {
                            pic.embed_rid = Some(rid);
                        }
                    }
                    b"prstGeom" => {
                        if let Some(sp) = cur_sp.as_mut()
                            && let Some(p) = attr_str(&e, b"prst")
                        {
                            sp.prst = p;
                        }
                    }
                    b"pPr" if in_p && !in_tc => {
                        if let Some(sp) = cur_sp.as_mut() {
                            apply_ppr_attrs(sp, &e);
                        }
                    }
                    b"rPr" if in_p && !in_tc => {
                        if let Some(sp) = cur_sp.as_mut() {
                            apply_rpr_attrs(sp, &e);
                        }
                    }
                    b"srgbClr" => {
                        if let Some(val) = attr_str(&e, b"val") {
                            let hex = format!("#{}", hex_6(&val, "1E293B"));
                            if in_bg && cur_sp.is_none() {
                                slide.bg_hex = hex;
                            } else if let Some(sp) = cur_sp.as_mut() {
                                if in_rpr {
                                    sp.text_color_hex = Some(hex);
                                } else if in_ln && in_sp_pr {
                                    sp.stroke_hex = Some(hex);
                                } else if in_sp_pr {
                                    sp.fill_hex = Some(hex);
                                }
                            }
                        }
                    }
                    b"alpha" => {
                        if let Some(amt) = attr_str(&e, b"val").and_then(|s| s.parse::<f32>().ok()) {
                            let op = (amt / 100_000.0).clamp(0.0, 1.0);
                            if let Some(sp) = cur_sp.as_mut() {
                                if in_rpr {
                                    sp.text_alpha = Some(op);
                                } else if in_sp_pr && !in_ln {
                                    sp.fill_alpha = Some(op);
                                }
                            }
                        }
                    }
                    b"alphaModFix" => {
                        if let Some(amt) = attr_str(&e, b"amt").and_then(|s| s.parse::<f32>().ok())
                            && let Some(pic) = cur_pic.as_mut()
                        {
                            pic.opacity = (amt / 100_000.0).clamp(0.0, 1.0);
                        }
                    }
                    b"ln" if in_sp_pr => {
                        if let Some(sp) = cur_sp.as_mut()
                            && let Some(w) = attr_str(&e, b"w").and_then(|s| s.parse::<f32>().ok())
                        {
                            sp.stroke_width = (w / 12_700.0).max(0.5);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let lname = e.local_name();
                match lname.as_ref() {
                    b"bg" => in_bg = false,
                    b"transition" => in_transition = false,
                    b"spPr" => in_sp_pr = false,
                    b"ln" => in_ln = false,
                    b"txBody" => in_tx_body = false,
                    b"rPr" => in_rpr = false,
                    b"t" => in_t = false,
                    b"p" if in_p => {
                        in_p = false;
                        if in_tc {
                            if let Some(t) = cur_tbl.as_mut() {
                                let line = std::mem::take(&mut t.cur_para);
                                t.cur_cell_paras.push(line);
                            }
                        } else if let Some(sp) = cur_sp.as_mut() {
                            let line = std::mem::take(&mut sp.cur_para);
                            sp.paragraphs.push(line);
                        }
                    }
                    b"tc" if in_tc => {
                        in_tc = false;
                        if let Some(t) = cur_tbl.as_mut() {
                            let cell_txt = t.cur_cell_paras.join("\n");
                            t.cur_cell_paras.clear();
                            t.cur_row.push(cell_txt);
                        }
                    }
                    b"tr" if in_tbl => {
                        if let Some(t) = cur_tbl.as_mut() {
                            let row = std::mem::take(&mut t.cur_row);
                            if !row.is_empty() {
                                t.rows.push(row);
                            }
                        }
                    }
                    b"tbl" if in_tbl => in_tbl = false,
                    b"sp" => {
                        if let Some(sp) = cur_sp.take() {
                            let text = sp.paragraphs.join("\n");
                            // Skip our synthetic decorative AccentBar so round-trips stay clean.
                            if sp.name == "AccentBar"
                                && text.trim().is_empty()
                                && sp.y_emu == 0
                                && sp.h_emu <= 100_000
                            {
                                buf.clear();
                                continue;
                            }
                            let kind = kind_from_prst(&sp.prst, sp.is_tx_box);
                            let (x, y, w, h) = if sp.has_xfrm && sp.w_emu > 0 && sp.h_emu > 0 {
                                (
                                    sp.x_emu as f32 / fc_x,
                                    sp.y_emu as f32 / fc_y,
                                    (sp.w_emu as f32 / fc_x).max(0.01),
                                    (sp.h_emu as f32 / fc_y).max(0.01),
                                )
                            } else {
                                let y0 = (0.08 + fallback_y as f32 * 0.14).min(0.82);
                                fallback_y += 1;
                                (0.065, y0, 0.87, 0.12)
                            };
                            let id = deck.alloc_id();
                            let mut el = SlideElement::new(id, kind, x, y, w, h, text);
                            el.rotation_deg = sp.rot_deg;
                            el.fill_hex = sp.fill_hex;
                            el.stroke_hex = sp.stroke_hex;
                            el.stroke_width = sp.stroke_width;
                            el.font_size = sp.font_size;
                            el.bold = sp.bold;
                            el.italic = sp.italic;
                            el.underline = sp.underline;
                            el.strike = sp.strike;
                            el.superscript = sp.superscript;
                            el.subscript = sp.subscript;
                            el.align = sp.align;
                            el.list_level = sp.list_level;
                            if let Some(tc) = sp.text_color_hex {
                                el.text_color_hex = Some(tc);
                            }
                            if let Some(op) = sp.fill_alpha.or(sp.text_alpha) {
                                el.opacity = op;
                            }
                            slide.elements.push(el);
                        }
                    }
                    b"pic" => {
                        if let Some(pic) = cur_pic.take() {
                            let (x, y, w, h) = if pic.has_xfrm && pic.w_emu > 0 && pic.h_emu > 0 {
                                (
                                    pic.x_emu as f32 / fc_x,
                                    pic.y_emu as f32 / fc_y,
                                    (pic.w_emu as f32 / fc_x).max(0.02),
                                    (pic.h_emu as f32 / fc_y).max(0.02),
                                )
                            } else {
                                (0.2, 0.2, 0.5, 0.5)
                            };
                            let id = deck.alloc_id();
                            let mut el = SlideElement::new(id, ShapeKind::Picture, x, y, w, h, "");
                            el.rotation_deg = pic.rot_deg;
                            el.opacity = pic.opacity;
                            el.fill_hex = None;
                            el.stroke_hex = None;
                            if let Some(ref rid) = pic.embed_rid
                                && let Some(local) = image_files.get(rid)
                            {
                                el.image_path = Some(local.clone());
                            }
                            slide.elements.push(el);
                        }
                    }
                    b"graphicFrame" => {
                        if let Some(tbl) = cur_tbl.take()
                            && tbl.has_tbl
                            && !tbl.rows.is_empty()
                        {
                            let (x, y, w, h) = if tbl.has_xfrm && tbl.w_emu > 0 && tbl.h_emu > 0 {
                                (
                                    tbl.x_emu as f32 / fc_x,
                                    tbl.y_emu as f32 / fc_y,
                                    (tbl.w_emu as f32 / fc_x).max(0.05),
                                    (tbl.h_emu as f32 / fc_y).max(0.05),
                                )
                            } else {
                                (0.12, 0.28, 0.76, 0.42)
                            };
                            let id = deck.alloc_id();
                            let mut el = SlideElement::new(id, ShapeKind::Table, x, y, w, h, "");
                            el.rotation_deg = tbl.rot_deg;
                            el.table_cells = tbl.rows;
                            slide.elements.push(el);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) if in_t => {
                if let Ok(txt) = e.decode() {
                    if in_tc {
                        if let Some(t) = cur_tbl.as_mut() {
                            t.cur_para.push_str(&txt);
                        }
                    } else if let Some(sp) = cur_sp.as_mut() {
                        sp.cur_para.push_str(&txt);
                    }
                }
            }
            Ok(Event::GeneralRef(e)) if in_t => {
                if let Ok(raw) = e.decode()
                    && let Some(ch) = resolve_entity(&raw)
                {
                    if in_tc {
                        if let Some(t) = cur_tbl.as_mut() {
                            t.cur_para.push_str(&ch);
                        }
                    } else if let Some(sp) = cur_sp.as_mut() {
                        sp.cur_para.push_str(&ch);
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
}

fn apply_ppr_attrs(sp: &mut ShapeDraft, e: &BytesStart<'_>) {
    if let Some(algn) = attr_str(e, b"algn") {
        sp.align = align_from_xml(&algn);
    }
    if let Some(lvl) = attr_str(e, b"lvl").and_then(|s| s.parse::<u8>().ok()) {
        sp.list_level = lvl;
    }
}

fn apply_rpr_attrs(sp: &mut ShapeDraft, e: &BytesStart<'_>) {
    if let Some(sz) = attr_str(e, b"sz").and_then(|s| s.parse::<f32>().ok()) {
        sp.font_size = (sz / 100.0).clamp(8.0, 96.0);
    }
    if let Some(b) = attr_str(e, b"b") {
        sp.bold = b == "1" || b == "true";
    }
    if let Some(i) = attr_str(e, b"i") {
        sp.italic = i == "1" || i == "true";
    }
    if let Some(u) = attr_str(e, b"u") {
        sp.underline = u != "none";
    }
    if let Some(st) = attr_str(e, b"strike") {
        sp.strike = st != "noStrike";
    }
    if let Some(base) = attr_str(e, b"baseline").and_then(|s| s.parse::<i32>().ok()) {
        sp.superscript = base > 0;
        sp.subscript = base < 0;
    }
}

fn extract_xml_paragraphs(xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut out = Vec::new();
    let mut in_p = false;
    let mut in_t = false;
    let mut cur = String::new();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                b"p" => {
                    in_p = true;
                    cur.clear();
                }
                b"t" if in_p => in_t = true,
                _ => {}
            },
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"t" => in_t = false,
                b"p" => {
                    in_p = false;
                    let t = cur.trim();
                    if !t.is_empty() {
                        out.push(t.to_string());
                    }
                }
                _ => {}
            },
            Ok(Event::Text(e)) if in_t => {
                if let Ok(txt) = e.decode() {
                    cur.push_str(&txt);
                }
            }
            Ok(Event::GeneralRef(e)) if in_t => {
                if let Ok(raw) = e.decode()
                    && let Some(ch) = resolve_entity(&raw)
                {
                    cur.push_str(&ch);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

pub fn read_pptx(path: &Path) -> Result<SlideDeck, String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Presentation.pptx".into());
    import_pptx_bytes(&bytes, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pptx_round_trip_entities_multiline_rot_opacity() {
        let mut deck = SlideDeck::blank("Entities.pptx");
        deck.slides[0].elements.clear();
        deck.slides[0].notes = "R&D <notes> \"quoted\" 'ok'".into();
        let id = deck
            .add_element(0, ShapeKind::TextBox, "A & B < C\nD > \"E\" 'F'")
            .unwrap();
        let el = &mut deck.slides[0].elements[0];
        assert_eq!(el.id, id);
        el.rotation_deg = 32.5;
        el.opacity = 0.55;
        el.underline = true;
        el.strike = true;
        el.superscript = true;
        el.align = TextAlign::Center;

        let bytes = export_pptx_bytes(&deck).expect("export pptx");
        let parsed = import_pptx_bytes(&bytes, "Entities.pptx").expect("import pptx");
        let s = &parsed.slides[0];
        assert_eq!(s.notes, "R&D <notes> \"quoted\" 'ok'");
        assert_eq!(s.elements.len(), 1);
        let p = &s.elements[0];
        assert_eq!(p.kind, ShapeKind::TextBox);
        assert_eq!(p.text, "A & B < C\nD > \"E\" 'F'");
        assert!((p.rotation_deg - 32.5).abs() < 0.05);
        assert!((p.opacity - 0.55).abs() < 0.02);
        assert!(p.underline && p.strike && p.superscript);
        assert_eq!(p.align, TextAlign::Center);
    }

    #[test]
    fn pptx_round_trip_table_and_picture_media_bytes() {
        let png_bytes: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];
        let tmp_png = std::env::temp_dir().join(format!(
            "bharat-slides-test-pic-{}.png",
            std::process::id()
        ));
        fs::write(&tmp_png, &png_bytes).expect("write temp png");

        let mut deck = SlideDeck::blank("Rich.pptx");
        deck.slides[0].elements.clear();
        let _tid = deck.add_element(0, ShapeKind::Table, "").unwrap();
        deck.slides[0].elements[0].table_cells = vec![
            vec!["Item & Qty".into(), "Price".into()],
            vec!["Paper".into(), "₹250".into()],
        ];
        let _pid = deck.add_element(0, ShapeKind::Picture, "").unwrap();
        deck.slides[0].elements[1].image_path = Some(tmp_png.to_string_lossy().into_owned());

        let bytes = export_pptx_bytes(&deck).expect("export pptx");
        let _ = fs::remove_file(&tmp_png);

        let parsed = import_pptx_bytes(&bytes, "Rich.pptx").expect("import pptx");
        assert_eq!(parsed.slides[0].elements.len(), 2);
        let tbl = &parsed.slides[0].elements[0];
        assert_eq!(tbl.kind, ShapeKind::Table);
        assert_eq!(
            tbl.table_cells,
            vec![
                vec!["Item & Qty".to_string(), "Price".to_string()],
                vec!["Paper".to_string(), "₹250".to_string()],
            ]
        );
        let pic = &parsed.slides[0].elements[1];
        assert_eq!(pic.kind, ShapeKind::Picture);
        let extracted = pic.image_path.as_deref().expect("extracted image path");
        let got_bytes = fs::read(extracted).expect("read extracted media");
        let _ = fs::remove_file(extracted);
        assert_eq!(got_bytes, png_bytes);
    }

    #[test]
    fn pptx_import_respects_rels_order_and_mismatched_notes() {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zw = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            // Put slide2 FIRST in sldIdLst, slide1 SECOND, with 4:3 sldSz
            put_xml(
                &mut zw,
                "ppt/presentation.xml",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <p:sldIdLst>
    <p:sldId id="256" r:id="rId11"/>
    <p:sldId id="257" r:id="rId10"/>
  </p:sldIdLst>
  <p:sldSz cx="9144000" cy="6858000"/>
</p:presentation>"#,
                opts,
            )
            .unwrap();
            put_xml(
                &mut zw,
                "ppt/_rels/presentation.xml.rels",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId10" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide1.xml"/>
  <Relationship Id="rId11" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide2.xml"/>
</Relationships>"#,
                opts,
            )
            .unwrap();
            put_xml(
                &mut zw,
                "ppt/slides/slide1.xml",
                r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:cSld><p:spTree><p:sp><p:nvSpPr><p:cNvPr id="2" name="T"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:txBody><a:p><a:r><a:t>Second Slide &apos;One&apos;</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#,
                opts,
            )
            .unwrap();
            put_xml(
                &mut zw,
                "ppt/slides/_rels/slide1.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide4.xml"/></Relationships>"#,
                opts,
            )
            .unwrap();
            put_xml(
                &mut zw,
                "ppt/slides/slide2.xml",
                r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:cSld><p:spTree><p:sp><p:nvSpPr><p:cNvPr id="2" name="T"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:txBody><a:p><a:r><a:t>First &amp; &lt;India&gt; &quot;OK&quot;</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#,
                opts,
            )
            .unwrap();
            put_xml(
                &mut zw,
                "ppt/slides/_rels/slide2.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide9.xml"/></Relationships>"#,
                opts,
            )
            .unwrap();
            put_xml(
                &mut zw,
                "ppt/notesSlides/notesSlide4.xml",
                r#"<p:notes xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Notes for slide1 (mapped #4)</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:notes>"#,
                opts,
            )
            .unwrap();
            put_xml(
                &mut zw,
                "ppt/notesSlides/notesSlide9.xml",
                r#"<p:notes xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Notes for slide2 (mapped #9)</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:notes>"#,
                opts,
            )
            .unwrap();
            zw.finish().unwrap();
        }
        let parsed = import_pptx_bytes(&buf.into_inner(), "Order.pptx").expect("import");
        assert_eq!(parsed.slide_size, SlideSize::Standard4x3);
        assert_eq!(parsed.slides.len(), 2);
        assert_eq!(parsed.slides[0].display_title(), "First & <India> \"OK\"");
        assert_eq!(parsed.slides[0].notes, "Notes for slide2 (mapped #9)");
        assert_eq!(parsed.slides[1].display_title(), "Second Slide 'One'");
        assert_eq!(parsed.slides[1].notes, "Notes for slide1 (mapped #4)");
    }

    #[test]
    fn pptx_lossless_round_trip_bharat_meta_comments_timing_bullets_and_html5() {
        let mut deck = SlideDeck::blank("Lossless.pptx");
        deck.theme_name = "Bharat Midnight".into();
        deck.bg_hex = "#0F172A".into();
        deck.accent_hex = "#FF6B00".into();
        deck.master_footer = "Confidential — FY 2026".into();
        deck.slide_size = SlideSize::Standard4x3;

        // Slide 0: Chart, SmartArt, bulleted TextBox, footer box, gradient, Reveal transition, animations, comments
        deck.slides[0].elements.clear();
        deck.slides[0].layout = SlideLayout::TwoContent;
        deck.slides[0].bg_hex = "#1E293B".into();
        deck.slides[0].bg_gradient_end_hex = Some("#0F172A".into());
        deck.slides[0].accent_hex = "#38BDF8".into();
        deck.slides[0].transition = TransitionKind::Reveal;
        deck.slides[0].transition_ms = 650;
        deck.slides[0].auto_advance_ms = Some(5_000);
        deck.slides[0].rehearse_ms = 14_250;

        let chart_id = deck.add_element(0, ShapeKind::Chart, "Revenue").unwrap();
        assert!(chart_id > 0);
        {
            let el = &mut deck.slides[0].elements[0];
            el.chart_data = vec![("FY24".into(), 12.5), ("FY25".into(), 27.0), ("FY26".into(), 44.5)];
            el.animation = AnimationKind::FlyIn;
            el.anim_trigger = AnimTrigger::WithPrevious;
            el.anim_delay_ms = 250;
            el.anim_duration_ms = 800;
            el.group_id = Some(42);
        }

        let _sa_id = deck.add_element(0, ShapeKind::SmartArt, "Roadmap").unwrap();
        let smart_json = r#"{"layout":"Process","nodes":["Design","Build","Ship"]}"#.to_string();
        {
            let el = &mut deck.slides[0].elements[1];
            el.smart_art_json = Some(smart_json.clone());
            el.animation = AnimationKind::Pulse;
            el.anim_trigger = AnimTrigger::AfterPrevious;
            el.anim_delay_ms = 120;
            el.anim_duration_ms = 550;
            el.group_id = Some(42);
        }

        let _b_id = deck.add_element(0, ShapeKind::TextBox, "First bullet\nSecond bullet").unwrap();
        {
            let el = &mut deck.slides[0].elements[2];
            el.list_level = 1;
            el.animation = AnimationKind::FadeOut;
            el.anim_trigger = AnimTrigger::OnClick;
            el.anim_delay_ms = 75;
            el.anim_duration_ms = 300;
        }

        let _f_id = deck.add_element(0, ShapeKind::TextBox, "Slide Footer").unwrap();
        deck.slides[0].elements[3].is_footer = true;

        deck.add_comment(0, "Meera Rao", "Tighten chart label").unwrap();
        deck.add_comment(0, "Arjun", "Approve FY26 target").unwrap();

        // Slide 1: hidden + TransitionKind::None
        let s1 = deck.add_slide(SlideLayout::TitleOnly, "Hidden Slide");
        deck.slides[s1].elements.clear();
        deck.slides[s1].transition = TransitionKind::None;
        deck.slides[s1].transition_ms = 0;
        deck.slides[s1].hidden = true;
        deck.slides[s1].rehearse_ms = 3_000;

        // Slide 2: TransitionKind::Morph
        let s2 = deck.add_slide(SlideLayout::Blank, "Morph Slide");
        deck.slides[s2].elements.clear();
        deck.slides[s2].transition = TransitionKind::Morph;
        deck.slides[s2].transition_ms = 900;
        deck.slides[s2].auto_advance_ms = Some(8_500);
        deck.slides[s2].rehearse_ms = 9_100;
        deck.add_comment(s2, "Meera Rao", "Reuse author ID").unwrap();

        // Round-trip through disk via write_pptx -> read_pptx
        let tmp_pptx = std::env::temp_dir().join(format!(
            "bharat-slides-lossless-{}.pptx",
            std::process::id()
        ));
        write_pptx(&deck, &tmp_pptx).expect("write_pptx");
        let bytes = fs::read(&tmp_pptx).expect("read written bytes");
        let parsed = read_pptx(&tmp_pptx).expect("read_pptx");
        let _ = fs::remove_file(&tmp_pptx);

        // Verify raw OOXML parts inside the ZIP
        let mut za = ZipArchive::new(Cursor::new(&bytes)).expect("open zip");
        let ct = read_zip_string(&mut za, "[Content_Types].xml").expect("content types");
        assert!(ct.contains("/ppt/bharatMeta.json"));
        assert!(ct.contains("application/json"));
        assert!(ct.contains("/ppt/commentAuthors.xml"));
        assert!(ct.contains("presentationml.commentAuthors+xml"));

        let prels = read_zip_string(&mut za, "ppt/_rels/presentation.xml.rels").expect("prels");
        assert!(prels.contains("relationships/commentAuthors"));
        assert!(prels.contains("Target=\"commentAuthors.xml\""));

        let authors_xml = read_zip_string(&mut za, "ppt/commentAuthors.xml").expect("authors xml");
        assert!(authors_xml.contains("name=\"Meera Rao\""));
        assert!(authors_xml.contains("name=\"Arjun\""));

        let cmt1 = read_zip_string(&mut za, "ppt/comments/comment1.xml").expect("comment1 xml");
        assert!(cmt1.contains("authorId=\"0\""));
        assert!(cmt1.contains("authorId=\"1\""));
        assert!(!cmt1.contains(" author=\""));

        let cmt3 = read_zip_string(&mut za, "ppt/comments/comment3.xml").expect("comment3 xml");
        assert!(cmt3.contains("authorId=\"0\""));

        let slide1_xml = read_zip_string(&mut za, "ppt/slides/slide1.xml").expect("slide1 xml");
        assert!(slide1_xml.contains(r#"<a:buChar char="•"/>"#));
        // Element 0 -> spid 3 (entr, delay=250, dur=800)
        assert!(slide1_xml.contains(r#"spid="3""#));
        assert!(slide1_xml.contains(r#"presetClass="entr""#));
        assert!(slide1_xml.contains(r#"delay="250""#));
        assert!(slide1_xml.contains(r#"dur="800""#));
        // Element 1 -> spid 4 (emph, delay=120, dur=550)
        assert!(slide1_xml.contains(r#"spid="4""#));
        assert!(slide1_xml.contains(r#"presetClass="emph""#));
        assert!(slide1_xml.contains(r#"delay="120""#));
        assert!(slide1_xml.contains(r#"dur="550""#));
        // Element 2 -> spid 5 (exit, delay=75, dur=300)
        assert!(slide1_xml.contains(r#"spid="5""#));
        assert!(slide1_xml.contains(r#"presetClass="exit""#));
        assert!(slide1_xml.contains(r#"delay="75""#));
        assert!(slide1_xml.contains(r#"dur="300""#));

        // Verify parsed deck fields match losslessly
        assert_eq!(parsed.theme_name, "Bharat Midnight");
        assert_eq!(parsed.bg_hex, "#0F172A");
        assert_eq!(parsed.accent_hex, "#FF6B00");
        assert_eq!(parsed.master_footer, "Confidential — FY 2026");
        assert_eq!(parsed.slide_size, SlideSize::Standard4x3);
        assert_eq!(parsed.slides.len(), 3);

        let ps0 = &parsed.slides[0];
        assert_eq!(ps0.layout, SlideLayout::TwoContent);
        assert_eq!(ps0.bg_hex, "#1E293B");
        assert_eq!(ps0.bg_gradient_end_hex.as_deref(), Some("#0F172A"));
        assert_eq!(ps0.accent_hex, "#38BDF8");
        assert_eq!(ps0.transition, TransitionKind::Reveal);
        assert_eq!(ps0.transition_ms, 650);
        assert_eq!(ps0.auto_advance_ms, Some(5_000));
        assert_eq!(ps0.rehearse_ms, 14_250);
        assert!(!ps0.hidden);

        assert_eq!(ps0.elements.len(), 4);
        assert_eq!(ps0.elements[0].kind, ShapeKind::Chart);
        assert_eq!(
            ps0.elements[0].chart_data,
            vec![("FY24".into(), 12.5), ("FY25".into(), 27.0), ("FY26".into(), 44.5)]
        );
        assert_eq!(ps0.elements[0].animation, AnimationKind::FlyIn);
        assert_eq!(ps0.elements[0].anim_trigger, AnimTrigger::WithPrevious);
        assert_eq!(ps0.elements[0].anim_delay_ms, 250);
        assert_eq!(ps0.elements[0].anim_duration_ms, 800);
        assert_eq!(ps0.elements[0].group_id, Some(42));
        assert!(!ps0.elements[0].is_footer);

        assert_eq!(ps0.elements[1].kind, ShapeKind::SmartArt);
        assert_eq!(ps0.elements[1].smart_art_json.as_deref(), Some(smart_json.as_str()));
        assert_eq!(ps0.elements[1].animation, AnimationKind::Pulse);
        assert_eq!(ps0.elements[1].anim_trigger, AnimTrigger::AfterPrevious);
        assert_eq!(ps0.elements[1].anim_delay_ms, 120);
        assert_eq!(ps0.elements[1].anim_duration_ms, 550);
        assert_eq!(ps0.elements[1].group_id, Some(42));

        assert_eq!(ps0.elements[2].animation, AnimationKind::FadeOut);
        assert_eq!(ps0.elements[2].anim_trigger, AnimTrigger::OnClick);
        assert_eq!(ps0.elements[2].anim_delay_ms, 75);
        assert_eq!(ps0.elements[2].anim_duration_ms, 300);

        assert!(ps0.elements[3].is_footer);

        assert_eq!(ps0.comments.len(), 2);
        assert_eq!(ps0.comments[0].author, "Meera Rao");
        assert_eq!(ps0.comments[0].text, "Tighten chart label");
        assert_eq!(ps0.comments[1].author, "Arjun");
        assert_eq!(ps0.comments[1].text, "Approve FY26 target");

        let ps1 = &parsed.slides[1];
        assert_eq!(ps1.transition, TransitionKind::None);
        assert_eq!(ps1.transition_ms, 0);
        assert!(ps1.hidden);
        assert_eq!(ps1.rehearse_ms, 3_000);

        let ps2 = &parsed.slides[2];
        assert_eq!(ps2.transition, TransitionKind::Morph);
        assert_eq!(ps2.transition_ms, 900);
        assert_eq!(ps2.auto_advance_ms, Some(8_500));
        assert_eq!(ps2.rehearse_ms, 9_100);
        assert_eq!(ps2.comments.len(), 1);
        assert_eq!(ps2.comments[0].author, "Meera Rao");

        // Legacy comment XML without commentAuthors.xml still parses `author="..."`.
        let mut nid = 10;
        let legacy_cmts = crate::powerpoint2007::parse_comments_xml(
            r#"<p:cmLst><p:cm authorId="9" author="Legacy User"><p:text>Old note</p:text></p:cm></p:cmLst>"#,
            &mut nid,
        );
        assert_eq!(legacy_cmts.len(), 1);
        assert_eq!(legacy_cmts[0].author, "Legacy User");
        assert_eq!(legacy_cmts[0].text, "Old note");

        // Verify HTML5 exporter skips hidden slides, uses 4/3 aspect ratio, and emits gradient CSS.
        let html = crate::powerpoint2007::export_html5_slideshow(&parsed);
        assert!(html.contains("aspect-ratio:4/3;"));
        assert!(html.contains("linear-gradient(180deg, #1E293B, #0F172A)"));
        assert!(html.contains("1 / 2"));
        assert!(!html.contains("Hidden Slide"));
    }
}
