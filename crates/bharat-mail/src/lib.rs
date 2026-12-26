//! **bharat-mail** — Outlook-style local mail & workspace core for **Bharat Office**.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MailFolder {
    #[default]
    Inbox,
    Sent,
    Drafts,
    Archive,
    Junk,
    Trash,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadingPanePos {
    #[default]
    Right,
    Bottom,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MailLayoutMode {
    #[default]
    Classic,
    Simplified,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailMessage {
    pub id: u32,
    pub folder: MailFolder,
    pub from: String,
    pub to: Vec<String>,
    pub subject: String,
    pub body: String,
    pub read: bool,
    pub flagged: bool,
    pub category: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailStore {
    pub messages: Vec<MailMessage>,
    pub reading_pane: ReadingPanePos,
    pub layout: MailLayoutMode,
    pub focused_inbox: bool,
    next_id: u32,
}

impl MailStore {
    pub fn sample() -> Self {
        let mut s = Self {
            messages: Vec::new(),
            reading_pane: ReadingPanePos::Right,
            layout: MailLayoutMode::Classic,
            focused_inbox: true,
            next_id: 1,
        };
        s.receive("accounts@example.in", "me@bharatoffice.in", "GST Invoice #001", "Please find attached the FY 2026-27 invoice.");
        s.receive("team@bharatoffice.in", "me@bharatoffice.in", "Release Checklist", "All Bharat Office crates passed unit tests.");
        s
    }

    pub fn receive(&mut self, from: &str, to: &str, subject: &str, body: &str) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.messages.push(MailMessage {
            id,
            folder: MailFolder::Inbox,
            from: from.into(),
            to: vec![to.into()],
            subject: subject.into(),
            body: body.into(),
            read: false,
            flagged: false,
            category: None,
        });
        id
    }

    pub fn move_to(&mut self, id: u32, folder: MailFolder) -> bool {
        if let Some(m) = self.messages.iter_mut().find(|x| x.id == id) {
            m.folder = folder;
            true
        } else {
            false
        }
    }

    pub fn toggle_flag(&mut self, id: u32) -> bool {
        if let Some(m) = self.messages.iter_mut().find(|x| x.id == id) {
            m.flagged = !m.flagged;
            true
        } else {
            false
        }
    }

    pub fn unread_count(&self, folder: MailFolder) -> usize {
        self.messages.iter().filter(|m| m.folder == folder && !m.read).count()
    }

    pub fn search(&self, query: &str) -> Vec<&MailMessage> {
        let q = query.trim().to_lowercase();
        self.messages
            .iter()
            .filter(|m| {
                m.subject.to_lowercase().contains(&q)
                    || m.from.to_lowercase().contains(&q)
                    || m.body.to_lowercase().contains(&q)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_store_folders_flags_and_search() {
        let mut store = MailStore::sample();
        assert_eq!(store.unread_count(MailFolder::Inbox), 2);
        let id = store.messages[0].id;
        assert!(store.toggle_flag(id));
        assert!(store.messages[0].flagged);
        assert!(store.move_to(id, MailFolder::Archive));
        assert_eq!(store.unread_count(MailFolder::Inbox), 1);
        assert_eq!(store.search("gst").len(), 1);
    }
}
