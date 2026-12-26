//! **bharat-notes** — OneNote-style Notebook → Section → Page core for **Bharat Office**.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteTag {
    #[default]
    Todo,
    Important,
    Question,
    Remember,
    Contact,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleLines {
    #[default]
    None,
    Ruled,
    Grid,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotePage {
    pub id: u32,
    pub title: String,
    pub body: String,
    pub tags: Vec<(NoteTag, String, bool)>, // (tag, text, done)
    pub rule_lines: RuleLines,
    pub history: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    pub name: String,
    pub pages: Vec<NotePage>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notebook {
    pub title: String,
    pub sections: Vec<Section>,
    pub recycle_bin: Vec<NotePage>,
    next_id: u32,
}

impl Default for Notebook {
    fn default() -> Self {
        Self::sample()
    }
}

impl Notebook {
    pub fn sample() -> Self {
        let mut nb = Self {
            title: "Bharat Office Notes".into(),
            sections: vec![Section { name: "General".into(), pages: Vec::new() }],
            recycle_bin: Vec::new(),
            next_id: 1,
        };
        let pid = nb.add_page(0, "Meeting Agenda", "Discuss GST Q4 ledger and Bharat Slides rollout.");
        if let Some(p) = nb.page_mut(0, pid) {
            p.tags.push((NoteTag::Todo, "Review PDF export".into(), false));
        }
        nb
    }

    pub fn add_section(&mut self, name: impl Into<String>) -> usize {
        self.sections.push(Section { name: name.into(), pages: Vec::new() });
        self.sections.len() - 1
    }

    pub fn add_page(&mut self, section_idx: usize, title: impl Into<String>, body: impl Into<String>) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        if let Some(sec) = self.sections.get_mut(section_idx) {
            sec.pages.push(NotePage {
                id,
                title: title.into(),
                body: body.into(),
                tags: Vec::new(),
                rule_lines: RuleLines::None,
                history: Vec::new(),
            });
        }
        id
    }

    pub fn page_mut(&mut self, section_idx: usize, page_id: u32) -> Option<&mut NotePage> {
        self.sections.get_mut(section_idx)?.pages.iter_mut().find(|p| p.id == page_id)
    }

    pub fn delete_to_bin(&mut self, section_idx: usize, page_id: u32) -> bool {
        let Some(sec) = self.sections.get_mut(section_idx) else { return false };
        let Some(pos) = sec.pages.iter().position(|p| p.id == page_id) else { return false };
        self.recycle_bin.push(sec.pages.remove(pos));
        true
    }

    pub fn restore_from_bin(&mut self, section_idx: usize, page_id: u32) -> bool {
        let Some(pos) = self.recycle_bin.iter().position(|p| p.id == page_id) else { return false };
        let page = self.recycle_bin.remove(pos);
        if let Some(sec) = self.sections.get_mut(section_idx) {
            sec.pages.push(page);
            true
        } else {
            self.recycle_bin.push(page);
            false
        }
    }

    pub fn find_by_tag(&self, tag: NoteTag) -> Vec<(u32, &str)> {
        let mut out = Vec::new();
        for sec in &self.sections {
            for p in &sec.pages {
                if p.tags.iter().any(|(t, _, _)| *t == tag) {
                    out.push((p.id, p.title.as_str()));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notebook_recycle_bin_and_tag_search() {
        let mut nb = Notebook::sample();
        assert_eq!(nb.find_by_tag(NoteTag::Todo).len(), 1);
        let id = nb.sections[0].pages[0].id;
        assert!(nb.delete_to_bin(0, id));
        assert!(nb.sections[0].pages.is_empty());
        assert_eq!(nb.recycle_bin.len(), 1);
        assert!(nb.restore_from_bin(0, id));
        assert_eq!(nb.sections[0].pages.len(), 1);
    }
}
