//! Protected View safety banner & untrusted-origin detection for Bharat Office.
//!
//! Flags files downloaded from the internet (Windows Mark-of-the-Web `:Zone.Identifier`
//! sibling stream or Downloads / attachment directory heuristics) so documents can open
//! in read-only Protected View until the user explicitly clicks **Enable Editing**.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use egui::{Color32, Margin, RichText, Stroke};

const MAX_ZONE_ID_BYTES: u64 = 4096;

/// Runtime state for the shared Protected View warning strip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProtectedViewState {
    pub active: bool,
    pub origin: Option<String>,
    pub filename: String,
}

impl ProtectedViewState {
    /// Activate Protected View for `path` with the detected `origin`.
    pub fn enter(&mut self, path: &Path, origin: String) {
        self.active = true;
        self.origin = Some(origin);
        self.filename = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
    }

    /// Exit Protected View and clear the stored origin metadata.
    pub fn clear(&mut self) {
        self.active = false;
        self.origin = None;
        self.filename.clear();
    }
}

/// Returns `true` when `path` has a macro-enabled Office extension (`.docm`, `.xlsm`, `.pptm`, etc.).
pub fn is_macro_enabled_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "docm" | "xlsm" | "pptm" | "dotm" | "xltm" | "potm"
    )
}

/// Inspect `path` for Mark-of-the-Web (`:Zone.Identifier`) or untrusted download/attachment paths.
///
/// Returns a human-readable origin description when the file should open in Protected View,
/// or `None` for normal trusted local paths.
pub fn detect_untrusted_source(path: &Path) -> Option<String> {
    if let Some(motw) = check_zone_identifier(path) {
        return Some(motw);
    }
    check_download_path_heuristic(path)
}

/// Render the Protected View banner styled with `pal`.
///
/// Returns `true` when the user clicks **Enable Editing** (and clears `state.active`).
pub fn show_protected_view_banner(
    ui: &mut egui::Ui,
    pal: &bharat_design::Palette,
    state: &mut ProtectedViewState,
) -> bool {
    if !state.active {
        return false;
    }

    let (fill, stroke_col, ink, badge_bg) = if pal.is_dark {
        (
            Color32::from_rgb(0x3B, 0x28, 0x09),
            Color32::from_rgb(0xD9, 0x77, 0x06),
            Color32::from_rgb(0xFE, 0xF3, 0xC7),
            Color32::from_rgb(0x92, 0x40, 0x0E),
        )
    } else {
        (
            Color32::from_rgb(0xFE, 0xF3, 0xC7),
            Color32::from_rgb(0xD9, 0x77, 0x06),
            Color32::from_rgb(0x78, 0x35, 0x0F),
            Color32::from_rgb(0xB4, 0x53, 0x09),
        )
    };

    let filename = if state.filename.trim().is_empty() {
        "This file"
    } else {
        state.filename.trim()
    };
    let origin = state.origin.as_deref().unwrap_or("an untrusted location");
    let mut enabled_editing = false;

    egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke_col))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(" PROTECTED VIEW ")
                        .strong()
                        .size(10.5)
                        .color(Color32::WHITE)
                        .background_color(badge_bg),
                );
                ui.label(
                    RichText::new(format!(
                        "Be careful — {filename} originated from {origin} and is opened read-only."
                    ))
                    .size(11.5)
                    .color(ink),
                );
                let btn = egui::Button::new(
                    RichText::new("Enable Editing").strong().size(11.5).color(ink),
                )
                .stroke(Stroke::new(1.0, stroke_col));
                if ui.add(btn).clicked() {
                    state.active = false;
                    enabled_editing = true;
                }
            });
        });

    enabled_editing
}

fn zone_identifier_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(":Zone.Identifier");
    PathBuf::from(os)
}

fn check_zone_identifier(path: &Path) -> Option<String> {
    let zi_path = zone_identifier_path(path);
    if !fs::metadata(&zi_path).map(|m| m.is_file()).unwrap_or(false) {
        return None;
    }

    let mut content = String::new();
    if let Ok(file) = File::open(&zi_path) {
        let _ = file.take(MAX_ZONE_ID_BYTES).read_to_string(&mut content);
    }

    if let Some(zone_id) = parse_ini_value(&content, "zoneid") {
        let label = match zone_id.trim() {
            "0" | "1" | "2" => return None,
            "3" => "Internet",
            "4" => "Restricted Sites",
            other => return Some(format!("Zone.Identifier (ZoneId={other})")),
        };
        if let Some(host) = parse_ini_value(&content, "hosturl")
            && !host.trim().is_empty()
        {
            return Some(format!("{label} (Zone.Identifier: {})", host.trim()));
        }
        return Some(format!("{label} (Zone.Identifier)"));
    }

    Some("Internet (Zone.Identifier)".to_string())
}

fn parse_ini_value<'a>(content: &'a str, key_lower: &str) -> Option<&'a str> {
    for line in content.lines() {
        let trimmed = line.trim();
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        if k.trim().eq_ignore_ascii_case(key_lower) {
            return Some(v.trim());
        }
    }
    None
}

fn check_download_path_heuristic(path: &Path) -> Option<String> {
    let normalized = path.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    if normalized.contains("/downloads/") || normalized.starts_with("downloads/") {
        return Some("Downloads folder".to_string());
    }

    let markers = [
        ("temporary internet files", "Temporary Internet Files"),
        ("inetcache", "Browser cache"),
        ("content.outlook", "Email attachment"),
        ("mail_attachments", "Email attachment"),
        ("mail-attachments", "Email attachment"),
        ("thunderbird", "Email attachment"),
        ("whatsapp", "Messaging download"),
    ];
    for (needle, label) in markers {
        if normalized.contains(needle) {
            return Some(label.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{detect_untrusted_source, is_macro_enabled_path, zone_identifier_path};
    use std::fs;
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn detects_downloads_and_zone_identifier() {
        assert_eq!(
            detect_untrusted_source(Path::new("/home/user/Downloads/report.docx")),
            Some("Downloads folder".to_string())
        );
        assert_eq!(
            detect_untrusted_source(Path::new(r"C:\Users\me\Downloads\budget.xlsx")),
            Some("Downloads folder".to_string())
        );
        assert_eq!(
            detect_untrusted_source(Path::new("/home/user/Documents/local.docx")),
            None
        );

        assert!(is_macro_enabled_path(Path::new("report.docm")));
        assert!(is_macro_enabled_path(Path::new("book.XLSM")));
        assert!(is_macro_enabled_path(Path::new("deck.pptm")));
        assert!(!is_macro_enabled_path(Path::new("notes.docx")));

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("bo-pv-test-{stamp}"));
        fs::create_dir_all(&dir).expect("create temp test dir");
        let file = dir.join("invoice.docx");
        let zi = zone_identifier_path(&file);
        fs::write(&file, b"demo").expect("write dummy doc");
        assert_eq!(detect_untrusted_source(&file), None);

        fs::write(
            &zi,
            b"[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.com/invoice.docx\r\n",
        )
        .expect("write Zone.Identifier");
        let detected = detect_untrusted_source(&file).expect("should detect Zone.Identifier");
        assert!(detected.contains("Zone.Identifier"));
        assert!(detected.contains("https://example.com/invoice.docx"));

        let _ = fs::remove_dir_all(&dir);
    }
}
