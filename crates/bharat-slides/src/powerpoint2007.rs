//! **PowerPoint 2007 Parity Helpers** for `bharat-slides`:
//! - Multi-slide **Deck Templates Gallery** (`pitch_deck`, `academic_lecture`, `govt_briefing`, `business_review`)
//! - **OOXML Comments** (`ppt/comments/comment*.xml`) XML builder & parser
//! - **OOXML `<p:timing>`** animation sequence XML builder
//! - **Self-Contained HTML5 Slideshow Bundle** exporter (replaces Package for CD / standalone Viewer)

use std::collections::HashMap;

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::model::{
    AnimTrigger, AnimationKind, ShapeKind, Slide, SlideComment, SlideDeck, SlideLayout, SlideSize,
};

// ─────────────────────────────────────────────────────────────────────────────
// 1. Multi-Slide Deck Templates Gallery
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeckTemplateSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
}

pub const DECK_TEMPLATES: &[DeckTemplateSpec] = &[
    DeckTemplateSpec { id: "pitch_deck", title: "Startup Pitch Deck", description: "5-slide investor narrative: Problem, Solution, Market, Traction, Ask" },
    DeckTemplateSpec { id: "business_review", title: "Quarterly Business Review", description: "4-slide executive review with KPIs, roadmap, and risks" },
    DeckTemplateSpec { id: "academic_lecture", title: "Academic Lecture", description: "4-slide structured lesson with objectives, core concepts, and summary" },
    DeckTemplateSpec { id: "govt_briefing", title: "Government Briefing", description: "4-slide formal Ministry/Department presentation (Bharat Tiranga theme)" },
];

pub fn create_deck_from_template(id: &str) -> SlideDeck {
    let mut deck = match id {
        "pitch_deck" => {
            let mut d = SlideDeck::blank("Startup Pitch Deck");
            d.accent_hex = "#1E3A8A".into();
            d.theme_name = "Corporate Navy".into();
            d.slides[0].title = "Your Startup Name".into();
            d.slides[0].subtitle = "One-line value proposition · Seed / Series A".into();
            d.slides[0].accent_hex = "#1E3A8A".into();
            d.slides[0].elements.clear();
            let s2 = d.add_slide(SlideLayout::TitleAndContent, "The Problem");
            d.slides[s2].bullets = vec!["Pain point #1 customers face today".into(), "Cost of current workarounds".into(), "Why now is the right inflection point".into()];
            let s3 = d.add_slide(SlideLayout::TitleAndContent, "Our Solution");
            d.slides[s3].bullets = vec!["Simple, 10× better product experience".into(), "Measurable ROI from week one".into()];
            let s4 = d.add_slide(SlideLayout::TitleAndContent, "Traction & Metrics");
            d.slides[s4].bullets = vec!["Active users & MoM growth".into(), "Revenue & retention milestones".into()];
            let _ = d.add_element(s4, ShapeKind::Chart, "Growth");
            let s5 = d.add_slide(SlideLayout::TitleOnly, "The Ask & Next Steps");
            d.slides[s5].subtitle = "Funding target · 18-month runway · Key hires".into();
            d
        }
        "business_review" => {
            let mut d = SlideDeck::blank("Quarterly Business Review");
            d.accent_hex = "#059669".into();
            d.theme_name = "Emerald Minimal".into();
            d.slides[0].title = "Quarterly Business Review".into();
            d.slides[0].subtitle = "Performance · Highlights · Action Plan".into();
            d.slides[0].accent_hex = "#059669".into();
            d.slides[0].elements.clear();
            let s2 = d.add_slide(SlideLayout::TitleAndContent, "Executive Summary");
            d.slides[s2].bullets = vec!["Revenue vs target".into(), "Gross margin & cost discipline".into(), "Customer NPS & retention".into()];
            let _ = d.add_element(s2, ShapeKind::Table, "KPIs");
            let _s3 = d.add_slide(SlideLayout::TwoContent, "Wins & Challenges");
            let s4 = d.add_slide(SlideLayout::TitleAndContent, "Next Quarter Priorities");
            d.slides[s4].bullets = vec!["Priority 1 — Owner & deadline".into(), "Priority 2 — Owner & deadline".into(), "Priority 3 — Owner & deadline".into()];
            d
        }
        "academic_lecture" => {
            let mut d = SlideDeck::blank("Lecture Presentation");
            d.accent_hex = "#334155".into();
            d.theme_name = "Clean Paper".into();
            d.slides[0].title = "Course Title — Lecture #".into();
            d.slides[0].subtitle = "Instructor Name · Department · Date".into();
            d.slides[0].accent_hex = "#334155".into();
            d.slides[0].elements.clear();
            let s2 = d.add_slide(SlideLayout::TitleAndContent, "Learning Objectives");
            d.slides[s2].bullets = vec!["Understand the core principle".into(), "Apply the method to worked examples".into(), "Evaluate trade-offs and limitations".into()];
            let s3 = d.add_slide(SlideLayout::TitleAndContent, "Key Concept & Proof");
            d.slides[s3].bullets = vec!["Definition & assumptions".into(), "Derivation / diagram".into()];
            let s4 = d.add_slide(SlideLayout::TitleAndContent, "Summary & Reading");
            d.slides[s4].bullets = vec!["Main takeaway #1".into(), "Main takeaway #2".into(), "Assigned reading / problem set".into()];
            d
        }
        _ => {
            let mut d = SlideDeck::blank("Government Briefing");
            d.accent_hex = "#FF6B00".into();
            d.bg_hex = "#FFFDF9".into();
            d.theme_name = "Bharat Tiranga".into();
            d.slides[0].title = "Departmental Briefing".into();
            d.slides[0].subtitle = "Ministry / Office Name · FY 2026–27".into();
            d.slides[0].accent_hex = "#FF6B00".into();
            d.slides[0].bg_hex = "#FFFDF9".into();
            d.slides[0].elements.clear();
            let s2 = d.add_slide(SlideLayout::TitleAndContent, "Mandate & Objectives");
            d.slides[s2].bullets = vec!["Policy objective & scope".into(), "Target beneficiaries & districts".into()];
            let s3 = d.add_slide(SlideLayout::TitleAndContent, "Budget & Utilization");
            d.slides[s3].bullets = vec!["Allocation vs expenditure (₹ Crore)".into(), "Key physical milestones achieved".into()];
            let _ = d.add_element(s3, ShapeKind::Table, "Budget");
            let s4 = d.add_slide(SlideLayout::TitleAndContent, "Way Forward");
            d.slides[s4].bullets = vec!["Inter-departmental coordination".into(), "Timeline for Cabinet / Secretary review".into()];
            d
        }
    };
    deck.promote_all_text_to_boxes();
    deck.active_slide = 0;
    deck
}

// ─────────────────────────────────────────────────────────────────────────────
// 2. OOXML Comments (`ppt/comments/comment*.xml`) Builder & Parser
// ─────────────────────────────────────────────────────────────────────────────

fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn author_initials(name: &str) -> String {
    let init: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if init.is_empty() {
        "R".into()
    } else {
        init
    }
}

/// Build an OOXML `ppt/commentAuthors.xml` part for `(author_id, author_name)` pairs.
pub fn build_comment_authors_xml(authors: &[(u32, String)]) -> String {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:cmAuthorLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">"#,
    );
    for (id, name) in authors {
        let safe_name = xml_esc(name);
        let initials = xml_esc(&author_initials(name));
        xml.push_str(&format!(
            "\n  <p:cmAuthor id=\"{id}\" name=\"{safe_name}\" initials=\"{initials}\" lastIdx=\"1\" clrIdx=\"{}\"/>",
            id % 9
        ));
    }
    xml.push_str("\n</p:cmAuthorLst>");
    xml
}

/// Parse `(author_id -> author_name)` mappings from an OOXML `ppt/commentAuthors.xml` part.
pub fn parse_comment_authors_xml(xml: &str) -> HashMap<u32, String> {
    let mut reader = Reader::from_str(xml);
    let mut out = HashMap::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if name == "cmAuthor" {
                    let mut id: Option<u32> = None;
                    let mut author_name: Option<String> = None;
                    for a in e.attributes().flatten() {
                        let k = String::from_utf8_lossy(a.key.local_name().as_ref()).to_string();
                        if k == "id" {
                            id = String::from_utf8_lossy(a.value.as_ref()).parse::<u32>().ok();
                        } else if k == "name" {
                            let v = String::from_utf8_lossy(a.value.as_ref()).into_owned();
                            if !v.trim().is_empty() {
                                author_name = Some(v);
                            }
                        }
                    }
                    if let (Some(aid), Some(aname)) = (id, author_name) {
                        out.insert(aid, aname);
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

/// Build an OOXML `ppt/comments/comment{n}.xml` part using `author_ids` from `commentAuthors.xml`.
pub fn build_comments_xml_with_authors(
    comments: &[SlideComment],
    author_ids: &HashMap<String, u32>,
) -> String {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:cmLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">"#,
    );
    for (idx, c) in comments.iter().enumerate() {
        let pos_y = 500 + (idx as u32) * 350;
        let author_id = author_ids
            .get(&c.author)
            .copied()
            .unwrap_or(idx as u32);
        xml.push_str(&format!(
            "\n  <p:cm authorId=\"{author_id}\" dt=\"2026-12-27T00:00:00.000\" idx=\"{}\"><p:pos x=\"500\" y=\"{pos_y}\"/><p:text>{}</p:text></p:cm>",
            c.id,
            xml_esc(&c.text)
        ));
    }
    xml.push_str("\n</p:cmLst>");
    xml
}

/// Build an OOXML `ppt/comments/comment{n}.xml` part for `comments`.
pub fn build_comments_xml(comments: &[SlideComment]) -> String {
    let mut author_ids = HashMap::new();
    let mut next_aid = 0u32;
    for c in comments {
        author_ids.entry(c.author.clone()).or_insert_with(|| {
            let id = next_aid;
            next_aid += 1;
            id
        });
    }
    build_comments_xml_with_authors(comments, &author_ids)
}

/// Parse comments from an OOXML `ppt/comments/comment*.xml` part, resolving `authorId` from
/// `authors` (from `ppt/commentAuthors.xml`) and falling back to legacy `author="..."`.
pub fn parse_comments_xml_with_authors(
    xml: &str,
    next_id: &mut u32,
    authors: &HashMap<u32, String>,
) -> Vec<SlideComment> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut out = Vec::new();
    let mut in_text = false;
    let mut cur_author = String::from("Reviewer");
    let mut cur_text = String::new();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if name == "cm" {
                    let mut author_id: Option<u32> = None;
                    let mut legacy_author: Option<String> = None;
                    cur_text.clear();
                    for a in e.attributes().flatten() {
                        let k = String::from_utf8_lossy(a.key.local_name().as_ref()).to_string();
                        if k == "authorId" {
                            author_id = String::from_utf8_lossy(a.value.as_ref()).parse::<u32>().ok();
                        } else if k == "author" {
                            let v = String::from_utf8_lossy(a.value.as_ref());
                            if !v.trim().is_empty() {
                                legacy_author = Some(v.into_owned());
                            }
                        }
                    }
                    cur_author = author_id
                        .and_then(|aid| authors.get(&aid).cloned())
                        .or(legacy_author)
                        .unwrap_or_else(|| "Reviewer".into());
                } else if name == "text" {
                    in_text = true;
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if name == "text" {
                    in_text = false;
                } else if name == "cm" {
                    let id = *next_id;
                    *next_id = next_id.saturating_add(1);
                    if !cur_text.trim().is_empty() {
                        out.push(SlideComment {
                            id,
                            author: cur_author.clone(),
                            text: cur_text.trim().to_string(),
                            resolved: false,
                        });
                    }
                    cur_text.clear();
                }
            }
            Ok(Event::Text(t)) if in_text => {
                cur_text.push_str(&String::from_utf8_lossy(t.as_ref()));
            }
            Ok(Event::GeneralRef(g)) if in_text => {
                let ch = match g.as_ref() {
                    b"amp" => "&",
                    b"lt" => "<",
                    b"gt" => ">",
                    b"quot" => "\"",
                    b"apos" => "'",
                    _ => "",
                };
                cur_text.push_str(ch);
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

/// Parse comments from an OOXML `ppt/comments/comment*.xml` part.
pub fn parse_comments_xml(xml: &str, next_id: &mut u32) -> Vec<SlideComment> {
    parse_comments_xml_with_authors(xml, next_id, &HashMap::new())
}

// ─────────────────────────────────────────────────────────────────────────────
// 3. OOXML `<p:timing>` Animation Sequence Builder
// ─────────────────────────────────────────────────────────────────────────────

/// Emit minimal valid OOXML `<p:timing>` markup for animated elements on a slide.
pub fn build_timing_xml(slide: &Slide) -> String {
    // Match `pptx_io::build_slide_xml` shape ID numbering: AccentBar = 2,
    // optional legacy Title/Subtitle/Bullets follow, then elements start at `base_spid + i`.
    let base_spid = 3u32
        + u32::from(!slide.title.trim().is_empty())
        + u32::from(!slide.subtitle.trim().is_empty())
        + u32::from(!slide.bullets.is_empty());

    let animated: Vec<(u32, AnimationKind, u32, u32, AnimTrigger)> = slide
        .elements
        .iter()
        .enumerate()
        .filter(|(_, el)| el.animation != AnimationKind::None)
        .map(|(i, el)| {
            (
                base_spid + i as u32,
                el.animation,
                el.anim_delay_ms,
                el.anim_duration_ms.max(100),
                el.anim_trigger,
            )
        })
        .collect();
    if animated.is_empty() {
        return String::new();
    }
    let mut seq = String::new();
    let mut cid = 3u32;
    for (spid, kind, delay, dur, trig) in animated {
        let node_type = match trig {
            AnimTrigger::OnClick => "clickEffect",
            AnimTrigger::WithPrevious => "withEffect",
            AnimTrigger::AfterPrevious => "afterEffect",
        };
        let (preset_id, preset_class, target_val) = match kind {
            AnimationKind::FadeIn => (10, "entr", "visible"),
            AnimationKind::FlyIn => (2, "entr", "visible"),
            AnimationKind::ZoomIn => (23, "entr", "visible"),
            AnimationKind::WipeIn => (22, "entr", "visible"),
            AnimationKind::Bounce => (26, "entr", "visible"),
            AnimationKind::Pulse => (26, "emph", "visible"),
            AnimationKind::Spin => (8, "emph", "visible"),
            AnimationKind::FadeOut => (10, "exit", "hidden"),
            AnimationKind::None => (10, "entr", "visible"),
        };
        seq.push_str(&format!(
            r#"<p:par><p:cTn id="{cid}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{}" presetID="{preset_id}" presetClass="{preset_class}" presetSubtype="0" nodeType="{node_type}" fill="hold"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="{}" dur="{dur}" fill="hold"/><p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="{target_val}"/></p:to></p:set></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#,
            cid + 1,
            cid + 2
        ));
        cid += 3;
    }
    format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{seq}</p:childTnLst></p:cTn></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// 4. Self-Contained HTML5 Slideshow Bundle Exporter (replaces Package for CD)
// ─────────────────────────────────────────────────────────────────────────────

fn html_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Export `deck` as a single self-contained HTML5 presentation with keyboard navigation,
/// presenter notes toggle (`N`), fullscreen (`F`), transitions, shapes, tables, and charts.
pub fn export_html5_slideshow(deck: &SlideDeck) -> String {
    let visible_slides: Vec<&Slide> = deck.slides.iter().filter(|s| !s.hidden).collect();
    let total_visible = visible_slides.len();
    let aspect_ratio = match deck.slide_size {
        SlideSize::Standard4x3 => "4/3",
        SlideSize::Widescreen16x9 => "16/9",
    };

    let mut slides_html = String::new();
    for (idx, s) in visible_slides.iter().enumerate() {
        let active = if idx == 0 { " active" } else { "" };
        let bg = html_esc(&s.bg_hex);
        let bg_css = match s
            .bg_gradient_end_hex
            .as_deref()
            .map(str::trim)
            .filter(|g| !g.is_empty())
        {
            Some(end) => format!("linear-gradient(180deg, {bg}, {})", html_esc(end)),
            None => bg,
        };
        let accent = html_esc(&s.accent_hex);
        let notes = html_esc(&s.notes);
        let mut inner = format!(r#"<div class="accent-bar" style="background:{accent}"></div>"#);
        if !s.title.trim().is_empty() {
            inner.push_str(&format!(r#"<h1 class="legacy-title">{}</h1>"#, html_esc(&s.title)));
        }
        if !s.subtitle.trim().is_empty() {
            inner.push_str(&format!(r#"<p class="legacy-sub">{}</p>"#, html_esc(&s.subtitle)));
        }
        for el in &s.elements {
            let style = format!(
                "left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%;opacity:{:.2};",
                el.x * 100.0,
                el.y * 100.0,
                el.w * 100.0,
                el.h * 100.0,
                el.opacity.clamp(0.0, 1.0)
            );
            let txt = html_esc(&el.text).replace('\n', "<br>");
            let tcol = el.text_color_hex.as_deref().unwrap_or("#1E293B");
            let bgc = el.fill_hex.as_deref().unwrap_or("transparent");
            let fw = if el.bold { "700" } else { "400" };
            let fi = if el.italic { "italic" } else { "normal" };
            let fsz = (el.font_size * 0.95).clamp(11.0, 48.0);
            if el.kind == ShapeKind::Table && !el.table_cells.is_empty() {
                let mut tbl = String::from(r#"<table class="slide-tbl">"#);
                for (ri, row) in el.table_cells.iter().enumerate() {
                    let tag = if ri == 0 { "th" } else { "td" };
                    tbl.push_str("<tr>");
                    for c in row {
                        tbl.push_str(&format!("<{tag}>{}</{tag}>", html_esc(c)));
                    }
                    tbl.push_str("</tr>");
                }
                tbl.push_str("</table>");
                inner.push_str(&format!(r#"<div class="el" style="{style}">{tbl}</div>"#));
            } else {
                inner.push_str(&format!(
                    r#"<div class="el" style="{style}color:{tcol};background:{bgc};font-size:{fsz:.1}px;font-weight:{fw};font-style:{fi};border-radius:6px;padding:6px 10px;display:flex;align-items:center;"><div>{txt}</div></div>"#
                ));
            }
        }
        if !deck.master_footer.trim().is_empty() {
            inner.push_str(&format!(
                r#"<div class="footer">{} · {} / {total_visible}</div>"#,
                html_esc(&deck.master_footer),
                idx + 1,
            ));
        }
        slides_html.push_str(&format!(
            r#"<section class="slide{active}" style="background:{bg_css}" data-notes="{notes}">{inner}</section>"#
        ));
    }

    let initial_ctr = if total_visible == 0 {
        "0 / 0".to_string()
    } else {
        format!("1 / {total_visible}")
    };

    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{}</title>
<style>
*{{box-sizing:border-box;margin:0;padding:0}}
body{{background:#0f172a;color:#0f172a;font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;height:100vh;display:flex;flex-direction:column;align-items:center;justify-content:center;overflow:hidden}}
.stage{{position:relative;width:min(96vw,1120px);aspect-ratio:{aspect_ratio};background:#fff;box-shadow:0 24px 60px rgba(0,0,0,.45);border-radius:8px;overflow:hidden}}
.slide{{position:absolute;inset:0;opacity:0;pointer-events:none;transition:opacity .35s ease}}
.slide.active{{opacity:1;pointer-events:auto}}
.accent-bar{{position:absolute;top:0;left:0;right:0;height:6px}}
.el{{position:absolute;overflow:hidden;line-height:1.25}}
.legacy-title{{position:absolute;left:7%;top:12%;font-size:clamp(22px,4vw,44px)}}
.legacy-sub{{position:absolute;left:7%;top:28%;font-size:clamp(14px,2vw,22px);color:#475569}}
.slide-tbl{{width:100%;height:100%;border-collapse:collapse;font-size:13px}}
.slide-tbl th,.slide-tbl td{{border:1px solid #cbd5e1;padding:6px 8px;text-align:left}}
.slide-tbl th{{background:#f1f5f9}}
.footer{{position:absolute;bottom:10px;right:18px;font-size:11px;color:#64748b}}
.hud{{margin-top:12px;color:#cbd5e1;font-size:12px;display:flex;gap:14px;align-items:center}}
.hud button{{background:#1e293b;color:#f8fafc;border:1px solid #334155;border-radius:6px;padding:5px 12px;cursor:pointer}}
#notes{{display:none;max-width:1120px;width:96vw;margin-top:8px;background:#1e293b;color:#e2e8f0;padding:10px 14px;border-radius:6px;font-size:12px}}
#notes.show{{display:block}}
</style></head><body>
<div class="stage">{slides_html}</div>
<div class="hud"><button onclick="go(-1)">← Prev</button><span id="ctr">{initial_ctr}</span><button onclick="go(1)">Next →</button><button onclick="toggleNotes()">Notes (N)</button><button onclick="document.documentElement.requestFullscreen?.()">Fullscreen (F)</button></div>
<div id="notes"></div>
<script>
const slides=[...document.querySelectorAll('.slide')];let i=0;
function show(n){{if(!slides.length){{document.getElementById('ctr').textContent='0 / 0';return;}}i=(n+slides.length)%slides.length;slides.forEach((s,k)=>s.classList.toggle('active',k===i));document.getElementById('ctr').textContent=(i+1)+' / '+slides.length;document.getElementById('notes').textContent=slides[i].dataset.notes||'(No speaker notes)';}}
function go(d){{show(i+d)}}
function toggleNotes(){{document.getElementById('notes').classList.toggle('show')}}
addEventListener('keydown',e=>{{if(e.key==='ArrowRight'||e.key===' '||e.key==='PageDown')go(1);else if(e.key==='ArrowLeft'||e.key==='PageUp')go(-1);else if(e.key==='n'||e.key==='N')toggleNotes();else if(e.key==='f'||e.key==='F')document.documentElement.requestFullscreen?.();}});
show(0);
</script></body></html>"#,
        html_esc(&deck.title),
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// 5. Pure-Rust Multi-Slide Handout SVG Exporter (zero LibreOffice needed)
// ─────────────────────────────────────────────────────────────────────────────

fn svg_color(hex: &str, fallback: &str) -> String {
    let trimmed = hex.trim();
    let raw = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if raw.len() == 6 && raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        format!("#{}", raw.to_ascii_uppercase())
    } else {
        fallback.to_string()
    }
}

fn format_mmss_ms(ms: u32) -> String {
    let total_secs = (ms / 1000) as u64;
    format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
}

/// Export `deck` as a crisp pure-Rust multi-slide handout grid SVG (2 columns per row)
/// with slide thumbnails, elements, tables/charts, timing badges, and speaker notes lines.
pub fn export_handout_svg(deck: &SlideDeck) -> String {
    let cols = 2usize;
    let margin = 36.0f32;
    let gap_x = 24.0f32;
    let gap_y = 26.0f32;
    let header_h = 56.0f32;
    let slide_w = 360.0f32;
    let aspect = deck.slide_size.aspect().max(1.0);
    let slide_h = (slide_w / aspect).round();
    let notes_h = 34.0f32;
    let cell_h = slide_h + notes_h;
    let rows = deck.slides.len().div_ceil(cols);
    let total_w = margin * 2.0 + cols as f32 * slide_w + (cols - 1) as f32 * gap_x;
    let total_h = (margin * 2.0 + header_h + rows as f32 * cell_h + rows.saturating_sub(1) as f32 * gap_y)
        .max(margin * 2.0 + header_h + 60.0);

    let mut out = format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{total_w:.0}" height="{total_h:.0}" viewBox="0 0 {total_w:.0} {total_h:.0}" font-family="system-ui, -apple-system, Segoe UI, Roboto, sans-serif">
  <rect width="100%" height="100%" fill="#FFFFFF"/>
"##
    );

    let total_ms = deck.total_rehearse_ms();
    let meta = if total_ms > 0 {
        format!("{} slides · Total {}", deck.slides.len(), format_mmss_ms(total_ms))
    } else {
        format!("{} slides", deck.slides.len())
    };
    out.push_str(&format!(
        r##"  <text x="{margin:.0}" y="{:.0}" font-size="20" font-weight="700" fill="#0F172A">{}</text>
  <text x="{:.0}" y="{:.0}" font-size="11" fill="#64748B" text-anchor="end">{}</text>
  <line x1="{margin:.0}" y1="{:.0}" x2="{:.0}" y2="{:.0}" stroke="#E2E8F0" stroke-width="1"/>
"##,
        margin + 22.0,
        xml_esc(&deck.title),
        total_w - margin,
        margin + 22.0,
        xml_esc(&meta),
        margin + 36.0,
        total_w - margin,
        margin + 36.0,
    ));

    for (idx, s) in deck.slides.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let sx = margin + col as f32 * (slide_w + gap_x);
        let sy = margin + header_h + row as f32 * (cell_h + gap_y);
        let bg = svg_color(&s.bg_hex, "#FFFFFF");
        let accent = svg_color(&s.accent_hex, "#C43E1C");
        let clip_id = format!("hc-{idx}");

        out.push_str(&format!(
            r##"  <g>
    <clipPath id="{clip_id}"><rect x="{sx:.1}" y="{sy:.1}" width="{slide_w:.1}" height="{slide_h:.1}" rx="4"/></clipPath>
    <rect x="{sx:.1}" y="{sy:.1}" width="{slide_w:.1}" height="{slide_h:.1}" rx="4" fill="{bg}" stroke="#CBD5E1" stroke-width="1"/>
    <g clip-path="url(#{clip_id})">
      <rect x="{sx:.1}" y="{sy:.1}" width="{slide_w:.1}" height="5" fill="{accent}"/>
"##
        ));

        if !s.title.trim().is_empty() {
            out.push_str(&format!(
                r##"      <text x="{:.1}" y="{:.1}" font-size="14" font-weight="700" fill="#0F172A">{}</text>
"##,
                sx + 16.0,
                sy + 30.0,
                xml_esc(&s.title),
            ));
        }

        for el in &s.elements {
            let ex = sx + el.x * slide_w;
            let ey = sy + el.y * slide_h;
            let ew = (el.w * slide_w).max(6.0);
            let eh = (el.h * slide_h).max(6.0);
            let op = el.opacity.clamp(0.0, 1.0);
            let fill = el
                .fill_hex
                .as_deref()
                .map(|h| svg_color(h, &accent))
                .unwrap_or_else(|| "none".to_string());
            let stroke = el
                .stroke_hex
                .as_deref()
                .map(|h| svg_color(h, &accent))
                .unwrap_or_else(|| "none".to_string());
            let tcol = el
                .text_color_hex
                .as_deref()
                .map(|h| svg_color(h, "#1E293B"))
                .unwrap_or_else(|| "#1E293B".to_string());
            let fsz = (el.font_size * (slide_w / 760.0)).clamp(6.5, 22.0);
            let fw = if el.bold { "700" } else { "400" };

            match el.kind {
                ShapeKind::Ellipse => {
                    out.push_str(&format!(
                        r##"      <ellipse cx="{:.1}" cy="{:.1}" rx="{:.1}" ry="{:.1}" fill="{fill}" stroke="{stroke}" stroke-width="1" opacity="{op:.2}"/>
"##,
                        ex + ew * 0.5,
                        ey + eh * 0.5,
                        ew * 0.5,
                        eh * 0.5,
                    ));
                }
                ShapeKind::Line | ShapeKind::Connector => {
                    let lc = if stroke == "none" { &accent } else { &stroke };
                    out.push_str(&format!(
                        r##"      <line x1="{ex:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{lc}" stroke-width="1.5" opacity="{op:.2}"/>
"##,
                        ey + eh * 0.5,
                        ex + ew,
                        ey + eh * 0.5,
                    ));
                }
                ShapeKind::Table if !el.table_cells.is_empty() => {
                    let nrows = el.table_cells.len().max(1);
                    let ncols = el.table_cells.iter().map(Vec::len).max().unwrap_or(1).max(1);
                    let cw = ew / ncols as f32;
                    let rh = eh / nrows as f32;
                    for (ri, r) in el.table_cells.iter().enumerate() {
                        for (ci, val) in r.iter().enumerate() {
                            let cx = ex + ci as f32 * cw;
                            let cy = ey + ri as f32 * rh;
                            let cfill = if ri == 0 { &accent } else { "#FFFFFF" };
                            let ctcol = if ri == 0 { "#FFFFFF" } else { "#0F172A" };
                            out.push_str(&format!(
                                r##"      <rect x="{cx:.1}" y="{cy:.1}" width="{cw:.1}" height="{rh:.1}" fill="{cfill}" stroke="#CBD5E1" stroke-width="0.6"/>
      <text x="{:.1}" y="{:.1}" font-size="6.5" fill="{ctcol}" text-anchor="middle">{}</text>
"##,
                                cx + cw * 0.5,
                                cy + rh * 0.62,
                                xml_esc(&val.chars().take(18).collect::<String>()),
                            ));
                        }
                    }
                }
                ShapeKind::Chart if !el.chart_data.is_empty() => {
                    out.push_str(&format!(
                        r##"      <rect x="{ex:.1}" y="{ey:.1}" width="{ew:.1}" height="{eh:.1}" rx="3" fill="#FFFFFF" stroke="#CBD5E1" stroke-width="0.8"/>
"##
                    ));
                    let max_v = el.chart_data.iter().map(|(_, v)| v.max(0.0)).fold(1.0f32, f32::max);
                    let n = el.chart_data.len().max(1) as f32;
                    let slot = (ew - 16.0).max(10.0) / n;
                    let bar_max_h = (eh - 18.0).max(6.0);
                    for (bi, (_, v)) in el.chart_data.iter().enumerate() {
                        let bh = (v.max(0.0) / max_v) * bar_max_h;
                        let bx = ex + 8.0 + bi as f32 * slot + 2.0;
                        let by = ey + eh - 8.0 - bh;
                        out.push_str(&format!(
                            r##"      <rect x="{bx:.1}" y="{by:.1}" width="{:.1}" height="{bh:.1}" rx="1.5" fill="{accent}"/>
"##,
                            (slot - 4.0).max(3.0),
                        ));
                    }
                }
                _ => {
                    if fill != "none" || stroke != "none" {
                        let rx = if el.kind == ShapeKind::RoundedRect { 5.0 } else { 1.5 };
                        out.push_str(&format!(
                            r##"      <rect x="{ex:.1}" y="{ey:.1}" width="{ew:.1}" height="{eh:.1}" rx="{rx:.1}" fill="{fill}" stroke="{stroke}" stroke-width="0.9" opacity="{op:.2}"/>
"##
                        ));
                    }
                    if !el.text.trim().is_empty() {
                        let lines: Vec<&str> = el.text.lines().take(5).collect();
                        let line_h = fsz * 1.28;
                        let base_y = if el.kind == ShapeKind::TextBox {
                            ey + fsz + 2.0
                        } else {
                            ey + eh * 0.5 + fsz * 0.35 - (lines.len().saturating_sub(1) as f32 * line_h * 0.5)
                        };
                        let (tx, anchor) = if el.kind == ShapeKind::TextBox {
                            (ex + 4.0, "start")
                        } else {
                            (ex + ew * 0.5, "middle")
                        };
                        for (li, line) in lines.iter().enumerate() {
                            let prefix = if el.list_level > 0 && el.kind == ShapeKind::TextBox { "• " } else { "" };
                            let trimmed: String = line.chars().take(64).collect();
                            out.push_str(&format!(
                                r##"      <text x="{tx:.1}" y="{:.1}" font-size="{fsz:.1}" font-weight="{fw}" fill="{tcol}" text-anchor="{anchor}" opacity="{op:.2}">{}{}</text>
"##,
                                base_y + li as f32 * line_h,
                                prefix,
                                xml_esc(&trimmed),
                            ));
                        }
                    }
                }
            }
        }

        if !deck.master_footer.trim().is_empty() {
            out.push_str(&format!(
                r##"      <text x="{:.1}" y="{:.1}" font-size="6.5" fill="#64748B" text-anchor="end">{}</text>
"##,
                sx + slide_w - 8.0,
                sy + slide_h - 6.0,
                xml_esc(&deck.master_footer),
            ));
        }

        out.push_str("    </g>\n");

        // Caption row under each slide card: slide index, optional rehearsed timing badge, speaker notes snippet
        let cap_y = sy + slide_h + 13.0;
        let timing_label = if s.rehearse_ms > 0 {
            format!(" · {}", format_mmss_ms(s.rehearse_ms))
        } else {
            String::new()
        };
        let hidden_label = if s.hidden { " (hidden)" } else { "" };
        out.push_str(&format!(
            r##"    <text x="{sx:.1}" y="{cap_y:.1}" font-size="9.5" font-weight="700" fill="#475569">Slide {}{timing_label}{hidden_label}</text>
"##,
            idx + 1,
        ));
        let note_snip: String = s.notes.lines().next().unwrap_or("").trim().chars().take(58).collect();
        if !note_snip.is_empty() {
            out.push_str(&format!(
                r##"    <text x="{sx:.1}" y="{:.1}" font-size="8.5" fill="#64748B">{}</text>
"##,
                cap_y + 13.0,
                xml_esc(&note_snip),
            ));
        } else {
            out.push_str(&format!(
                r##"    <line x1="{sx:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#E2E8F0" stroke-width="0.9"/>
"##,
                cap_y + 11.0,
                sx + slide_w,
                cap_y + 11.0,
            ));
        }
        out.push_str("  </g>\n");
    }

    out.push_str("</svg>\n");
    out
}
