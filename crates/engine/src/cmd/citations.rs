//! References: citations and bibliography (APA, MLA, Chicago, IEEE, Harvard, ISO 690, Turabian,
//! GB/T 7714, GOST, SIST02), source manager, index, table of figures, cross-references, table
//! of authorities, footnote options.

use serde_json::{Value, json};
use wordcraft_doc::collate::{SortKey, heading_letter, sort_key};
use wordcraft_doc::para::InlineObject;
use wordcraft_doc::props::{CharProps, TabAlign, TabLeader, TabStop};
use wordcraft_doc::{Block, Document, Paragraph, Path, Pos, Source, StoryRef};

use super::references::FieldCode;
use super::{delete_selection, sel_result};
use crate::{CmdError, CmdResult, CommandSpec, Selection, Session, p};

mod cross_refs;
mod generated;
mod render;
mod sources;
mod styles;

use cross_refs::cross_ref;
pub(crate) use cross_refs::leading_breaks;
pub use cross_refs::{caption_labels, ref_targets};
#[cfg(test)]
use generated::ENTRY_STYLE;
pub(crate) use generated::generated_list;
use generated::table_of_figures;
pub use generated::{figures_instr, update_generated};
pub(super) use generated::{is_list_entry, wrapped_list};
pub use render::{cite, entry};
pub use sources::update_citations;
use sources::{citation, sources};
pub use styles::{Cite, CiteStyle, Name, Names, Order, STYLES, find_style, style};

/// Whether `p` is the title/field paragraph of a generated list (bibliography, index, table of
/// authorities or table of figures). The caret after a TOC must not enter one of these.
pub(crate) fn starts_generated_list(p: &Paragraph) -> bool {
    generated::list_kind(p).is_some()
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("references.sources", "Manage Sources", "References › Citations & Bibliography", sources)
            .params(r#"{"add"?: Source, "remove"?: tag, "import"?: path (a Word bibliography file, `b:Sources` / `Sources.xml`)} → list"#),
        CommandSpec::new("references.citation", "Insert Citation", "References › Citations & Bibliography", citation).params(r#"{"tag"?: string, "source"?: Source (added, or edited when its tag exists, and cited when no tag is given), "pages"?: string}"#),
        CommandSpec::new("references.citationStyle", "Style", "References › Citations & Bibliography", |s, v| {
            let st = p::str(v, "style").unwrap_or("APA");
            let st = find_style(st).ok_or_else(|| {
                CmdError::Params(format!("style must be one of {:?}", STYLES.iter().map(|x| x.name).collect::<Vec<_>>()))
            })?;
            s.bib_style = st.name.to_string();
            // Recorded in the document too, so a save keeps it.
            s.doc.settings.bib_style = Some(st.name.to_string());
            update_citations(s)?;
            Ok(json!({"style": s.bib_style}))
        })
        .params(
            r#"{"style": "APA|Chicago|GB/T 7714|GOST (name sort)|GOST (title sort)|Harvard (Anglia)|IEEE|ISO 690 (author-date)|ISO 690 (numerical)|MLA|SIST02|Turabian" (Word's style names work too)}"#,
        ),
        CommandSpec::new("references.bibliography", "Bibliography", "References › Citations & Bibliography", |s, v| {
            let title = p::str(v, "title").unwrap_or(style(&s.bib_style).bib_title).to_string();
            generated_list(s, "BIBLIOGRAPHY", &title)?;
            sel_result(s)
        })
        .params(r#"{"title"?: string}"#),
        CommandSpec::new("references.tableOfFigures", "Insert Table of Figures", "References › Captions", table_of_figures).params(
            r#"{"label"?: "Figure|Table|Equation" or a caption label of your own, "includeLabel"?: bool, "pageNumbers"?: bool, "rightAlign"?: bool, "tabLeader"?: "dot|hyphen|underscore|none"}"#,
        ),
        CommandSpec::new("references.updateFigures", "Update Generated Lists", "References › Captions", |s, _| {
            update_generated(s)?;
            sel_result(s)
        }),
        CommandSpec::new("references.markCitation", "Mark Citation", "References › Table of Authorities", |s, v| {
            let entry = p::str(v, "entry").map(str::to_string).unwrap_or_else(|| s.selected_text().trim().to_string());
            if entry.is_empty() {
                return Err(CmdError::Params("select a citation or give `entry`".into()));
            }
            let short = p::str(v, "shortCitation").map(str::trim).filter(|t| !t.is_empty());
            let category = toa_category(v, false)?;
            let mut instr = format!("TA \\l \"{}\"", entry.replace('"', ""));
            if let Some(sc) = short {
                instr.push_str(&format!(" \\s \"{}\"", sc.replace('"', "")));
            }
            if let Some(cat) = category {
                instr.push_str(&format!(" \\c {cat}"));
            }
            let (_, b) = s.sel.ordered();
            s.doc.insert_object(&b, InlineObject::Field { instr, result: String::new(), locked: false, dirty: false, code: false, form: String::new() }, &CharProps { hidden: Some(true), ..Default::default() })?;
            let mut out = json!({"entry": entry});
            if let Some(sc) = short {
                out["shortCitation"] = json!(sc);
            }
            if let Some(cat) = category {
                out["category"] = json!(cat);
            }
            Ok(out)
        })
        .params(r#"{"entry"?: string, "shortCitation"?: string, "category"?: 1-16 | "Cases|Statutes|Other Authorities|Rules|Treatises|Regulations|Constitutional Provisions"}"#)
        .key(super::non_mac("Alt+Shift+I")),
        CommandSpec::new("references.tableOfAuthorities", "Insert Table of Authorities", "References › Table of Authorities", |s, v| {
            let category = toa_category(v, true)?;
            let use_passim = p::bool(v, "usePassim").unwrap_or(false);
            let keep_formatting = p::bool(v, "keepOriginalFormatting");
            let tab_leader = p::str(v, "tabLeader").map(super::references::leader);
            let format = p::str(v, "format").map(|t| t.chars().filter(|c| !matches!(c, '"' | '\\') && !c.is_control()).collect::<String>()).filter(|t| !t.is_empty());
            let mut instr = String::from("TOA");
            if let Some(cat) = category {
                instr.push_str(&format!(" \\c {cat}"));
            }
            if use_passim {
                instr.push_str(" \\p");
            }
            if keep_formatting == Some(false) {
                instr.push_str(" \\f");
            }
            if let Some(fmt) = &format {
                instr.push_str(&format!(" \\e \"{fmt}\""));
            }
            let insert_at = s.sel.ordered().0.path.last();
            generated_list(s, &instr, "Table of Authorities")?;
            postprocess_toa(s, insert_at, &instr, category, use_passim, tab_leader)?;
            sel_result(s)
        })
        .params(r#"{"category"?: 0 (all) | 1-16 | "Cases|Statutes|Other Authorities|Rules|Treatises|Regulations|Constitutional Provisions", "usePassim"?: bool, "keepOriginalFormatting"?: bool, "tabLeader"?: "dot|hyphen|underscore|none", "format"?: string}"#),
        CommandSpec::new("references.updateAuthorities", "Update Table", "References › Table of Authorities", |s, _| {
            update_generated(s)?;
            sel_result(s)
        }),
        CommandSpec::new("insert.crossReference", "Cross-reference", "Insert › Links", cross_ref)
            .params(r#"{"to": "heading|bookmark|figure|table|equation|label:<Name> (a caption label of your own)", "target": string (text / name / number), "show"?: "text|page|number|aboveBelow"} or {} to list targets"#),
        CommandSpec::new("references.noteOptions", "Footnote and Endnote", "References › Footnotes", super::references::note_options).params(
            r#"{"kind"?: "footnote|endnote", "pos"?: "pageBottom|beneathText" (footnotes) | "sectEnd|docEnd" (endnotes), "numFmt"?: "decimal|lowerRoman|upperRoman|lowerLetter|upperLetter|…", "numStart"?: 1-32767, "numRestart"?: "continuous|eachSect|eachPage" (each page: footnotes only), "scope"?: "document|section", "footnoteFormat"?: …, "endnoteFormat"?: …} — no settings: the options in effect at the caret"#,
        ),
        CommandSpec::new("references.researcher", "Researcher", "References › Research", |s, _| {
            s.status = "Researcher needs an online service; WordCraft keeps your documents offline.".into();
            Ok(json!({"available": false}))
        })
        .pure(),
    ]
}

/// Parse an OOXML Table of Authorities category (`1..=16`, or `0` / `"all"` when `allow_all`).
fn toa_category(v: &Value, allow_all: bool) -> Result<Option<u8>, CmdError> {
    let Some(raw) = v.get("category") else { return Ok(None) };
    if raw.is_null() {
        return Ok(None);
    }
    if let Some(n) = raw.as_u64() {
        if allow_all && n == 0 {
            return Ok(None);
        }
        if (1..=16).contains(&n) {
            return Ok(Some(n as u8));
        }
        return Err(CmdError::Params(format!("`category` must be 1..=16, got {n}")));
    }
    if let Some(name) = raw.as_str() {
        let lower = name.trim().to_ascii_lowercase();
        let mapped = match lower.as_str() {
            "all" if allow_all => return Ok(None),
            "cases" => 1,
            "statutes" => 2,
            "other authorities" | "other" => 3,
            "rules" => 4,
            "treatises" => 5,
            "regulations" => 6,
            "constitutional provisions" | "constitutional" => 7,
            other => match other.parse::<u8>() {
                Ok(0) if allow_all => return Ok(None),
                Ok(n) if (1..=16).contains(&n) => n,
                _ => return Err(CmdError::Params(format!("unknown TOA category {name:?}"))),
            },
        };
        return Ok(Some(mapped));
    }
    Err(CmdError::Params("`category` must be an integer 1..=16 or a Word category name".into()))
}

/// Apply TOA category filter (`\c`), `passim` (`\p`), and tab leader to the newly inserted list.
fn postprocess_toa(
    s: &mut Session,
    insert_at: usize,
    instr: &str,
    category: Option<u8>,
    use_passim: bool,
    tab_leader: Option<TabLeader>,
) -> Result<(), CmdError> {
    if category.is_none() && !use_passim && tab_leader.is_none() {
        return Ok(());
    }
    let allowed: Option<std::collections::BTreeSet<String>> = category.map(|cat| {
        let mut set = std::collections::BTreeSet::new();
        for path in s.doc.para_paths(StoryRef::Body) {
            let Some(p) = s.doc.para(StoryRef::Body, &path) else { continue };
            for o in &p.objects {
                if let InlineObject::Field { instr: f_instr, .. } = o {
                    let f = FieldCode::parse(f_instr);
                    if f.name == "TA" {
                        let c = f.arg('c').and_then(|x| x.parse::<u8>().ok()).unwrap_or(1);
                        if c == cat
                            && let Some(long) = f.arg('l').or_else(|| f_instr.split('"').nth(1))
                        {
                            set.insert(long.to_string());
                        }
                    }
                }
            }
        }
        set
    });
    let has_field = |i: usize| {
        s.doc.body.get(i).and_then(|b| b.as_para()).is_some_and(|p| {
            p.objects.iter().any(|o| matches!(o, InlineObject::Field { instr: fi, .. } if fi.trim_start() == instr))
        })
    };
    let head_idx = (insert_at..s.doc.body.len()).find(|&i| has_field(i)).or_else(|| (0..s.doc.body.len()).find(|&i| has_field(i)));
    let Some(head_idx) = head_idx else { return Ok(()) };
    let mut k = head_idx + 1;
    while s.doc.body.get(k).and_then(|b| b.as_para()).is_some_and(is_list_entry) {
        let text = s.doc.body.get(k).and_then(|b| b.as_para()).map(|p| p.plain_text()).unwrap_or_default();
        let (entry_name, page_part) = match text.rsplit_once('\t') {
            Some((e, p)) => (e, Some(p)),
            None => (text.as_str(), None),
        };
        if let Some(ref set) = allowed
            && !set.contains(entry_name)
        {
            s.doc.remove_block(StoryRef::Body, &Path::top(k))?;
            continue;
        }
        let para = s.doc.para_mut(StoryRef::Body, &Path::top(k))?;
        if use_passim
            && let Some(pages) = page_part
            && pages.split(',').filter(|x| !x.trim().is_empty()).count() >= 5
            && let Some(tab) = para.text.rfind('\t')
        {
            let props = para.props_at(tab).clone();
            let end = para.len();
            para.delete(tab + 1, end)?;
            para.insert_text(tab + 1, "passim", &props)?;
        }
        if let Some(leader) = tab_leader
            && let Some(tabs) = para.props.tabs.as_mut()
            && let Some(last) = tabs.last_mut()
        {
            last.leader = leader;
            para.touch();
        }
        k += 1;
    }
    s.touch();
    Ok(())
}

#[cfg(test)]
mod tests;
