//! Background **auto-save & crash recovery** for Bharat Office.
//!
//! Stores per-document hashed recovery slots under `~/.config/bharat-office/recovery/`:
//! - `<slot>.md` (human-readable Markdown so headings, bold runs, lists, and tables survive)
//! - `<slot>.meta.json` (`{ "slot", "title", "timestamp" }`)
//!
//! Writes are atomic (`tmp` + `fs::rename`) so a crash mid-write never corrupts an existing
//! recovery snapshot. Explicit Save clears only the active document's slot.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use wordcraft_doc::Document;
use wordcraft_formats::markdown;

const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(45);

/// Which core app produced a recovery snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecoveryApp {
    #[default]
    Writer,
    Calc,
    Slides,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecoveryMeta {
    pub slot: String,
    pub title: String,
    pub timestamp: u64,
    #[serde(default)]
    pub app: RecoveryApp,
}

#[derive(Clone, Debug)]
pub struct PendingRecovery {
    pub slot: String,
    pub title: String,
    pub timestamp: u64,
    pub markdown: String,
}

pub struct RecoveryState {
    pub last_saved_rev: u64,
    pub last_check: Instant,
    pub active_slot: String,
    pub pending_restore: Option<String>,
    pub pending_meta: Option<RecoveryMeta>,
    // Calc recovery slot tracking
    pub last_calc_rev: u64,
    pub last_calc_check: Instant,
    pub calc_active_slot: String,
    pub pending_calc: Option<(RecoveryMeta, String)>,
    // Slides recovery slot tracking
    pub last_slides_rev: u64,
    pub last_slides_check: Instant,
    pub slides_active_slot: String,
    pub pending_slides: Option<(RecoveryMeta, String)>,
}

impl Default for RecoveryState {
    fn default() -> Self {
        let pid = std::process::id();
        let active_slot = slot_for_key(&format!("session-{pid}"));
        let calc_active_slot = slot_for_key(&format!("calc-session-{pid}"));
        let slides_active_slot = slot_for_key(&format!("slides-session-{pid}"));
        let dir = recovery_dir();
        let loaded = dir.as_deref().and_then(load_latest_slot);
        let pending_calc = dir.as_deref().and_then(|d| load_latest_json_slot(d, RecoveryApp::Calc));
        let pending_slides = dir.as_deref().and_then(|d| load_latest_json_slot(d, RecoveryApp::Slides));
        let (pending_restore, pending_meta) = match loaded {
            Some(p) => (
                Some(p.markdown),
                Some(RecoveryMeta {
                    slot: p.slot,
                    title: p.title,
                    timestamp: p.timestamp,
                    app: RecoveryApp::Writer,
                }),
            ),
            None => (None, None),
        };
        Self {
            last_saved_rev: 0,
            last_check: Instant::now(),
            active_slot,
            pending_restore,
            pending_meta,
            last_calc_rev: 0,
            last_calc_check: Instant::now(),
            calc_active_slot,
            pending_calc,
            last_slides_rev: 0,
            last_slides_check: Instant::now(),
            slides_active_slot,
            pending_slides,
        }
    }
}

/// Base directory for per-document recovery slots (`~/.config/bharat-office/recovery`).
pub fn recovery_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("bharat-office").join("recovery"))
}

/// Deterministic 64-bit FNV-1a hex slot ID for a document path or session key.
pub fn slot_for_key(key: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Slot key derived from a saved document path (if any) or the active session fallback.
pub fn slot_for_doc(doc_path: Option<&Path>, fallback_slot: &str) -> String {
    match doc_path {
        Some(p) => slot_for_key(&p.to_string_lossy()),
        None => fallback_slot.to_string(),
    }
}

fn slot_md_path(dir: &Path, slot: &str) -> PathBuf {
    dir.join(format!("{slot}.md"))
}

fn slot_meta_path(dir: &Path, slot: &str) -> PathBuf {
    dir.join(format!("{slot}.meta.json"))
}

fn slot_json_path(dir: &Path, slot: &str, app: RecoveryApp) -> PathBuf {
    let ext = match app {
        RecoveryApp::Writer => "md",
        RecoveryApp::Calc => "calc.json",
        RecoveryApp::Slides => "slides.json",
    };
    dir.join(format!("{slot}.{ext}"))
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Atomically write `content` to `dest` via sibling temporary file + rename.
fn write_atomic(dest: &Path, content: &str) -> std::io::Result<()> {
    let parent = dest.parent().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "destination has no parent dir")
    })?;
    fs::create_dir_all(parent)?;
    let file_name = dest
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "snapshot".into());
    let tmp = parent.join(format!(".{file_name}.tmp.{}", std::process::id()));
    fs::write(&tmp, content)?;
    if let Err(e) = fs::rename(&tmp, dest) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// Atomically persist a recovery snapshot and metadata JSON for `slot`.
pub fn write_slot(dir: &Path, slot: &str, title: &str, markdown_text: &str, timestamp: u64) -> std::io::Result<()> {
    let meta = RecoveryMeta {
        slot: slot.to_string(),
        title: title.to_string(),
        timestamp,
        app: RecoveryApp::Writer,
    };
    let meta_json = serde_json::to_string_pretty(&meta)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    write_atomic(&slot_md_path(dir, slot), markdown_text)?;
    write_atomic(&slot_meta_path(dir, slot), &meta_json)?;
    Ok(())
}

/// Atomically persist a JSON recovery snapshot for Calc or Slides.
pub fn write_json_slot(
    dir: &Path,
    app: RecoveryApp,
    slot: &str,
    title: &str,
    payload_json: &str,
    timestamp: u64,
) -> std::io::Result<()> {
    let meta = RecoveryMeta {
        slot: slot.to_string(),
        title: title.to_string(),
        timestamp,
        app,
    };
    let meta_json = serde_json::to_string_pretty(&meta)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    write_atomic(&slot_json_path(dir, slot, app), payload_json)?;
    write_atomic(&slot_meta_path(dir, slot), &meta_json)?;
    Ok(())
}

/// Remove only the specified recovery slot's `.md` and `.meta.json` files.
pub fn clear_slot(dir: &Path, slot: &str) {
    let _ = fs::remove_file(slot_md_path(dir, slot));
    let _ = fs::remove_file(slot_json_path(dir, slot, RecoveryApp::Calc));
    let _ = fs::remove_file(slot_json_path(dir, slot, RecoveryApp::Slides));
    let _ = fs::remove_file(slot_meta_path(dir, slot));
}

/// Load the newest valid JSON recovery snapshot for `app` (Calc or Slides).
pub fn load_latest_json_slot(dir: &Path, app: RecoveryApp) -> Option<(RecoveryMeta, String)> {
    let suffix = match app {
        RecoveryApp::Writer => return None,
        RecoveryApp::Calc => ".calc.json",
        RecoveryApp::Slides => ".slides.json",
    };
    let mut best: Option<(RecoveryMeta, String)> = None;
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str())?;
        let Some(slot) = name.strip_suffix(suffix) else { continue };
        let Ok(payload) = fs::read_to_string(&path) else { continue };
        if payload.trim().len() < 10 {
            continue;
        }
        let meta = fs::read_to_string(slot_meta_path(dir, slot))
            .ok()
            .and_then(|raw| serde_json::from_str::<RecoveryMeta>(&raw).ok())
            .unwrap_or_else(|| RecoveryMeta {
                slot: slot.to_string(),
                title: match app {
                    RecoveryApp::Calc => "Recovered Workbook".into(),
                    RecoveryApp::Slides => "Recovered Presentation".into(),
                    RecoveryApp::Writer => "Recovered Document".into(),
                },
                timestamp: 0,
                app,
            });
        let replace = match &best {
            None => true,
            Some((cur, _)) => meta.timestamp >= cur.timestamp,
        };
        if replace {
            best = Some((meta, payload));
        }
    }
    best
}

/// Load the newest valid recovery snapshot inside `dir` (also migrates legacy `autosave.md` if present).
pub fn load_latest_slot(dir: &Path) -> Option<PendingRecovery> {
    let mut best: Option<PendingRecovery> = None;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }
            let Some(slot) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else {
                continue;
            };
            let Ok(md) = fs::read_to_string(&path) else { continue };
            if md.trim().len() < 12 {
                continue;
            }
            let meta = fs::read_to_string(slot_meta_path(dir, &slot))
                .ok()
                .and_then(|raw| serde_json::from_str::<RecoveryMeta>(&raw).ok());
            let (title, timestamp) = match meta {
                Some(m) => (m.title, m.timestamp),
                None => ("Untitled Document".into(), 0),
            };
            let replace = match &best {
                None => true,
                Some(cur) => timestamp >= cur.timestamp,
            };
            if replace {
                best = Some(PendingRecovery {
                    slot,
                    title,
                    timestamp,
                    markdown: md,
                });
            }
        }
    }
    if best.is_some() {
        return best;
    }
    // Check legacy single-file `~/.config/bharat-office/autosave.md` if it still exists.
    let legacy = dir.parent()?.join("autosave.md");
    let md = fs::read_to_string(&legacy).ok().filter(|s| s.trim().len() >= 12)?;
    Some(PendingRecovery {
        slot: "legacy".into(),
        title: "Recovered Draft".into(),
        timestamp: 0,
        markdown: md,
    })
}

/// Clear a specific recovery slot (or legacy `autosave.md` when `slot == "legacy"`).
pub fn clear_autosave_slot(slot: &str) {
    let Some(dir) = recovery_dir() else { return };
    if slot == "legacy" {
        if let Some(parent) = dir.parent() {
            let _ = fs::remove_file(parent.join("autosave.md"));
        }
    } else {
        clear_slot(&dir, slot);
    }
}

/// Backward-compatible helper that clears the pending/active slot only.
#[allow(dead_code)]
pub fn clear_autosave() {
    if let Some(dir) = recovery_dir()
        && let Some(parent) = dir.parent()
    {
        let _ = fs::remove_file(parent.join("autosave.md"));
    }
}

impl RecoveryState {
    /// Periodically flush unsaved edits to this document's atomic recovery slot.
    /// Returns `true` when a snapshot was written.
    pub fn tick_doc(&mut self, rev: u64, doc: &Document, title: &str, doc_path: Option<&Path>) -> bool {
        if rev == 0 || rev == self.last_saved_rev {
            return false;
        }
        if self.last_check.elapsed() < AUTOSAVE_INTERVAL {
            return false;
        }
        self.last_check = Instant::now();
        let Some(dir) = recovery_dir() else { return false };
        let Ok(md) = markdown::export(doc) else { return false };
        if md.trim().is_empty() {
            return false;
        }
        let slot = slot_for_doc(doc_path, &self.active_slot);
        if write_slot(&dir, &slot, title, &md, now_unix_secs()).is_ok() {
            self.last_saved_rev = rev;
            return true;
        }
        false
    }

    /// Clear the active document's recovery slot (called on explicit Save).
    pub fn clear_active(&mut self, doc_path: Option<&Path>) {
        let slot = slot_for_doc(doc_path, &self.active_slot);
        clear_autosave_slot(&slot);
        if let Some(ref meta) = self.pending_meta
            && meta.slot == slot
        {
            self.pending_meta = None;
            self.pending_restore = None;
        }
    }

    /// Periodically flush unsaved Bharat Calc edits to an atomic JSON recovery slot.
    pub fn tick_calc(
        &mut self,
        dirty: bool,
        rev: u64,
        workbook: &bharat_calc::Workbook,
        title: &str,
        file_path: Option<&Path>,
    ) -> bool {
        if !dirty || rev == 0 || rev == self.last_calc_rev {
            return false;
        }
        if self.last_calc_check.elapsed() < AUTOSAVE_INTERVAL {
            return false;
        }
        self.last_calc_check = Instant::now();
        let Some(dir) = recovery_dir() else { return false };
        let Ok(json) = serde_json::to_string(workbook) else { return false };
        let slot = slot_for_doc(file_path, &self.calc_active_slot);
        if write_json_slot(&dir, RecoveryApp::Calc, &slot, title, &json, now_unix_secs()).is_ok() {
            self.last_calc_rev = rev;
            return true;
        }
        false
    }

    /// Clear the active Calc recovery slot (called on explicit Save).
    pub fn clear_calc(&mut self, file_path: Option<&Path>) {
        let slot = slot_for_doc(file_path, &self.calc_active_slot);
        clear_autosave_slot(&slot);
        if let Some((ref meta, _)) = self.pending_calc
            && meta.slot == slot
        {
            self.pending_calc = None;
        }
    }

    /// Periodically flush unsaved Bharat Slides edits to an atomic JSON recovery slot.
    pub fn tick_slides(
        &mut self,
        dirty: bool,
        rev: u64,
        deck: &bharat_slides::SlideDeck,
        title: &str,
        file_path: Option<&Path>,
    ) -> bool {
        if !dirty || rev == 0 || rev == self.last_slides_rev {
            return false;
        }
        if self.last_slides_check.elapsed() < AUTOSAVE_INTERVAL {
            return false;
        }
        self.last_slides_check = Instant::now();
        let Some(dir) = recovery_dir() else { return false };
        let Ok(json) = serde_json::to_string(deck) else { return false };
        let slot = slot_for_doc(file_path, &self.slides_active_slot);
        if write_json_slot(&dir, RecoveryApp::Slides, &slot, title, &json, now_unix_secs()).is_ok() {
            self.last_slides_rev = rev;
            return true;
        }
        false
    }

    /// Clear the active Slides recovery slot (called on explicit Save).
    pub fn clear_slides(&mut self, file_path: Option<&Path>) {
        let slot = slot_for_doc(file_path, &self.slides_active_slot);
        clear_autosave_slot(&slot);
        if let Some((ref meta, _)) = self.pending_slides
            && meta.slot == slot
        {
            self.pending_slides = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bharat-recovery-test-{name}-{}-{}",
            std::process::id(),
            now_unix_secs()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp recovery dir");
        dir
    }

    #[test]
    fn atomic_multi_slot_write_load_and_clear() {
        let dir = temp_dir("multi-slot");
        let slot_a = slot_for_key("/docs/alpha.docx");
        let slot_b = slot_for_key("/docs/beta.docx");
        assert_ne!(slot_a, slot_b);

        write_slot(&dir, &slot_a, "Alpha Report", "# Alpha\n\nFirst draft content.", 100)
            .expect("write slot A");
        write_slot(&dir, &slot_b, "Beta Memo", "# Beta\n\nNewer draft content.", 200)
            .expect("write slot B");

        // Ensure no leftover .tmp files exist.
        let leftover_tmp = fs::read_dir(&dir)
            .expect("read dir")
            .flatten()
            .any(|e| e.file_name().to_string_lossy().contains(".tmp."));
        assert!(!leftover_tmp, "atomic rename should leave no temp files");

        // Latest snapshot must be Beta (timestamp 200).
        let latest = load_latest_slot(&dir).expect("load latest");
        assert_eq!(latest.slot, slot_b);
        assert_eq!(latest.title, "Beta Memo");
        assert_eq!(latest.timestamp, 200);
        assert!(latest.markdown.contains("Newer draft"));

        // Clearing slot B must leave slot A intact and discoverable.
        clear_slot(&dir, &slot_b);
        assert!(!slot_md_path(&dir, &slot_b).exists());
        assert!(!slot_meta_path(&dir, &slot_b).exists());
        let fallback = load_latest_slot(&dir).expect("fallback to slot A");
        assert_eq!(fallback.slot, slot_a);
        assert_eq!(fallback.title, "Alpha Report");

        clear_slot(&dir, &slot_a);
        assert!(load_latest_slot(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deterministic_slot_hashing() {
        assert_eq!(slot_for_key("untitled-1"), slot_for_key("untitled-1"));
        assert_eq!(slot_for_key("untitled-1").len(), 16);
        assert_ne!(slot_for_key("doc-a"), slot_for_key("doc-b"));
    }

    #[test]
    fn calc_and_slides_json_slots_round_trip() {
        let dir = temp_dir("calc-slides-json");
        let cslot = slot_for_key("/docs/budget.xlsx");
        let sslot = slot_for_key("/docs/deck.pptx");

        write_json_slot(&dir, RecoveryApp::Calc, &cslot, "Budget.xlsx", r#"{"name":"Budget"}"#, 300)
            .expect("write calc slot");
        write_json_slot(&dir, RecoveryApp::Slides, &sslot, "Pitch.pptx", r#"{"title":"Pitch"}"#, 400)
            .expect("write slides slot");

        let (cm, cp) = load_latest_json_slot(&dir, RecoveryApp::Calc).expect("load calc");
        assert_eq!(cm.app, RecoveryApp::Calc);
        assert_eq!(cm.title, "Budget.xlsx");
        assert!(cp.contains("Budget"));

        let (sm, sp) = load_latest_json_slot(&dir, RecoveryApp::Slides).expect("load slides");
        assert_eq!(sm.app, RecoveryApp::Slides);
        assert_eq!(sm.title, "Pitch.pptx");
        assert!(sp.contains("Pitch"));

        clear_slot(&dir, &cslot);
        assert!(load_latest_json_slot(&dir, RecoveryApp::Calc).is_none());
        assert!(load_latest_json_slot(&dir, RecoveryApp::Slides).is_some());

        clear_slot(&dir, &sslot);
        assert!(load_latest_json_slot(&dir, RecoveryApp::Slides).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
