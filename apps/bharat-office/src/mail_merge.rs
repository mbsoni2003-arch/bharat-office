//! **Mail Merge Studio** — real external data sources for Bharat Writer:
//! - Excel `.xlsx` / `.xlsm` workbooks (powered by `bharat-calc`'s pure-Rust reader)
//! - vCard `.vcf` Contacts exports (Outlook / Google / Apple Contacts)
//! - `.csv` / `.tsv` spreadsheets
//! - Live **Bharat Base** database tables

use std::fs;
use std::path::Path;

use bharat_base::Database;
use bharat_calc::read_xlsx;
use bharat_design::{Palette, accent_button, section_header};
use egui::{CornerRadius, RichText, ScrollArea, Stroke, Vec2};
use serde_json::json;
use wordcraft_engine::Session;

/// State for the interactive Mail Merge Studio modal.
#[derive(Clone, Debug, Default)]
pub struct MailMergeStudioState {
    pub source_label: String,
    pub available_sheets: Vec<String>,
    pub active_sheet_idx: usize,
    pub loaded_xlsx_path: Option<String>,
    pub filter_query: String,
    pub last_message: String,
}

/// Parse a vCard (`.vcf`) contacts file into `(headers, rows)` ready for Mail Merge.
pub fn parse_vcard_contacts(text: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let headers = vec![
        "FullName".to_string(),
        "Email".to_string(),
        "Phone".to_string(),
        "Organization".to_string(),
        "Title".to_string(),
        "Address".to_string(),
    ];

    // RFC 6350 line unfolding: continuation lines begin with space or tab.
    let mut unfolded: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if (line.starts_with(' ') || line.starts_with('\t')) && let Some(prev) = unfolded.last_mut() {
            prev.push_str(&line[1..]);
        } else {
            unfolded.push(line.to_string());
        }
    }

    let mut rows = Vec::new();
    let mut in_card = false;
    let mut cur = vec![String::new(); 6];

    for line in unfolded {
        let upper = line.to_ascii_uppercase();
        if upper == "BEGIN:VCARD" {
            in_card = true;
            cur = vec![String::new(); 6];
            continue;
        }
        if upper == "END:VCARD" {
            if in_card && cur.iter().any(|c| !c.is_empty()) {
                rows.push(cur.clone());
            }
            in_card = false;
            continue;
        }
        if !in_card {
            continue;
        }
        let Some((lhs, val)) = line.split_once(':') else { continue };
        let key = lhs.split(';').next().unwrap_or("").trim().to_ascii_uppercase();
        let cleaned = val.trim().replace("\\,", ",").replace("\\;", ";").replace("\\n", ", ");
        match key.as_str() {
            "FN" => cur[0] = cleaned,
            "N" if cur[0].is_empty() => {
                let parts: Vec<&str> = cleaned.split(';').collect();
                let last = parts.first().copied().unwrap_or("").trim();
                let first = parts.get(1).copied().unwrap_or("").trim();
                cur[0] = format!("{first} {last}").trim().to_string();
            }
            "EMAIL" if cur[1].is_empty() => cur[1] = cleaned,
            "TEL" if cur[2].is_empty() => cur[2] = cleaned,
            "ORG" => cur[3] = cleaned.replace(';', " ").trim().to_string(),
            "TITLE" => cur[4] = cleaned,
            "ADR" if cur[5].is_empty() => {
                let joined = cleaned
                    .split(';')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                cur[5] = joined;
            }
            _ => {}
        }
    }

    (headers, rows)
}

/// Extract `(sheet_names, headers, rows)` from an `.xlsx` / `.xlsm` workbook.
pub fn load_xlsx_sheet_records(path: &Path, sheet_idx: usize) -> Result<(Vec<String>, Vec<String>, Vec<Vec<String>>), String> {
    let wb = read_xlsx(path)?;
    if wb.sheets.is_empty() {
        return Err("Workbook has no sheets".into());
    }
    let names: Vec<String> = wb.sheets.iter().map(|s| s.name.clone()).collect();
    let idx = sheet_idx.min(wb.sheets.len() - 1);
    let sheet = &wb.sheets[idx];

    let max_row = sheet.cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
    let max_col = sheet.cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
    if sheet.cells.is_empty() {
        return Err(format!("Sheet '{}' is empty", sheet.name));
    }
    let cap_rows = max_row.min(5_000);
    let cap_cols = max_col.min(64);

    let mut header_row_idx = None;
    for r in 0..=cap_rows {
        let non_empty = (0..=cap_cols).any(|c| !sheet.display_value(r, c).trim().is_empty());
        if non_empty {
            header_row_idx = Some(r);
            break;
        }
    }
    let Some(hr) = header_row_idx else {
        return Err(format!("Sheet '{}' contains no data rows", sheet.name));
    };

    let headers: Vec<String> = (0..=cap_cols)
        .map(|c| {
            let v = sheet.display_value(hr, c).trim().to_string();
            if v.is_empty() { format!("Column_{}", c + 1) } else { v }
        })
        .collect();

    let mut rows = Vec::new();
    for r in (hr + 1)..=cap_rows {
        let row: Vec<String> = (0..=cap_cols).map(|c| sheet.display_value(r, c).trim().to_string()).collect();
        if row.iter().any(|c| !c.is_empty()) {
            rows.push(row);
        }
    }
    Ok((names, headers, rows))
}

/// Apply `(headers, rows)` directly into WordCraft's `mailings.recipients` engine command.
pub fn apply_recipients(session: &mut Session, headers: &[String], rows: &[Vec<String>]) -> Result<usize, String> {
    if headers.is_empty() {
        return Err("No columns found in data source".into());
    }
    session
        .run("mailings.recipients", &json!({ "fields": headers, "rows": rows }))
        .map(|_| rows.len())
        .map_err(|e| e.to_string())
}

/// Import live records from a Bharat Base database table straight into Mail Merge.
pub fn load_from_base(db: &Database, table_idx: usize) -> Result<(String, Vec<String>, Vec<Vec<String>>), String> {
    let table = db.tables.get(table_idx).ok_or_else(|| "No Bharat Base table available".to_string())?;
    let headers: Vec<String> = table.fields.iter().map(|f| f.name.clone()).collect();
    Ok((format!("Bharat Base · {}", table.name), headers, table.rows.clone()))
}

/// Draw the Mail Merge Studio modal window.
pub fn show_mail_merge_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    base_db: &Database,
    state: &mut MailMergeStudioState,
) -> (bool, Option<String>) {
    let mut keep_open = true;
    let mut status_out = None;
    let mut changed = false;

    egui::Window::new("Mail Merge Studio — External Sources")
        .collapsible(false)
        .resizable(true)
        .default_width(720.0)
        .default_height(500.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::NONE
                .fill(pal.card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(16))
                .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: pal.shadow }),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(ui, "Mail Merge Data Sources", ".xlsx · .vcf · .csv · Bharat Base", pal);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep_open = false;
                    }
                });
            });
            ui.add_space(6.0);

            // Source picker action bar.
            ui.horizontal_wrapped(|ui| {
                if accent_button(ui, "Open Excel (.xlsx)…", pal)
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Excel Workbook", &["xlsx", "xlsm"])
                        .pick_file()
                {
                    match load_xlsx_sheet_records(&path, 0) {
                        Ok((sheets, headers, rows)) => match apply_recipients(session, &headers, &rows) {
                            Ok(n) => {
                                state.available_sheets = sheets;
                                state.active_sheet_idx = 0;
                                state.loaded_xlsx_path = Some(path.to_string_lossy().to_string());
                                state.source_label = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                                state.last_message = format!("Loaded {n} recipients from {}", state.source_label);
                                status_out = Some(state.last_message.clone());
                                changed = true;
                            }
                            Err(e) => state.last_message = e,
                        },
                        Err(e) => state.last_message = format!("XLSX error: {e}"),
                    }
                }
                if ui.button("Open Contacts (.vcf)…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("vCard Contacts", &["vcf", "vcard"])
                        .pick_file()
                {
                    match fs::read_to_string(&path) {
                        Ok(raw) => {
                            let (headers, rows) = parse_vcard_contacts(&raw);
                            if rows.is_empty() {
                                state.last_message = "No valid vCard contacts found in file.".into();
                            } else if let Ok(n) = apply_recipients(session, &headers, &rows) {
                                state.available_sheets.clear();
                                state.loaded_xlsx_path = None;
                                state.source_label = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                                state.last_message = format!("Imported {n} contacts from {}", state.source_label);
                                status_out = Some(state.last_message.clone());
                                changed = true;
                            }
                        }
                        Err(e) => state.last_message = format!("Read error: {e}"),
                    }
                }
                if ui.button("Open CSV / TSV…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("CSV / TSV", &["csv", "tsv", "txt"])
                        .pick_file()
                {
                    match session.run("mailings.recipients", &json!({ "path": path.to_string_lossy() })) {
                        Ok(val) => {
                            let n = val.get("records").and_then(serde_json::Value::as_u64).unwrap_or(0);
                            state.available_sheets.clear();
                            state.loaded_xlsx_path = None;
                            state.source_label = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                            state.last_message = format!("Loaded {n} recipients from {}", state.source_label);
                            status_out = Some(state.last_message.clone());
                            changed = true;
                        }
                        Err(e) => state.last_message = format!("CSV error: {e}"),
                    }
                }
                if ui.button("Use Bharat Base Table").clicked() {
                    match load_from_base(base_db, 0) {
                        Ok((label, headers, rows)) => match apply_recipients(session, &headers, &rows) {
                            Ok(n) => {
                                state.available_sheets.clear();
                                state.loaded_xlsx_path = None;
                                state.source_label = label;
                                state.last_message = format!("Connected {n} records from {}", state.source_label);
                                status_out = Some(state.last_message.clone());
                                changed = true;
                            }
                            Err(e) => state.last_message = e,
                        },
                        Err(e) => state.last_message = e,
                    }
                }
            });

            // Sheet selector when an .xlsx workbook has multiple sheets.
            if state.available_sheets.len() > 1
                && let Some(xlsx_path) = state.loaded_xlsx_path.clone()
            {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Sheet:").size(11.5).strong().color(pal.ink_muted));
                    for (si, name) in state.available_sheets.clone().iter().enumerate() {
                        let sel = si == state.active_sheet_idx;
                        if ui.selectable_label(sel, name).clicked() && !sel {
                            if let Ok((_, headers, rows)) = load_xlsx_sheet_records(Path::new(&xlsx_path), si)
                                && let Ok(n) = apply_recipients(session, &headers, &rows)
                            {
                                state.active_sheet_idx = si;
                                state.last_message = format!("Switched to sheet '{name}' ({n} rows)");
                                changed = true;
                            }
                        }
                    }
                });
            }

            if !state.last_message.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(&state.last_message).size(11.0).color(pal.accent));
            }

            ui.separator();

            // Merge Field pills for one-click insertion into the document.
            if !session.merge.headers.is_empty() {
                ui.label(RichText::new("Click a field to insert «MergeField» at caret:").size(11.2).strong().color(pal.ink_muted));
                ui.horizontal_wrapped(|ui| {
                    for h in session.merge.headers.clone() {
                        if ui.small_button(format!("«{h}»")).clicked() {
                            let _ = session.run("mailings.insertField", &json!({ "field": h }));
                            status_out = Some(format!("Inserted merge field «{h}»"));
                            changed = true;
                        }
                    }
                });
                ui.add_space(6.0);

                // Preview & Finish bar.
                ui.horizontal(|ui| {
                    let prev_label = if session.merge.preview { "✓ Previewing Results" } else { "Preview Results" };
                    if ui.selectable_label(session.merge.preview, prev_label).clicked() {
                        let _ = session.run("mailings.preview", &json!({}));
                        changed = true;
                    }
                    if ui.small_button("◄ Prev").clicked() {
                        let _ = session.run("mailings.previous", &json!({}));
                        changed = true;
                    }
                    let rec_total = session.merge.rows.len();
                    let cur = if rec_total == 0 { 0 } else { session.merge.record + 1 };
                    ui.label(RichText::new(format!("Record {cur} of {rec_total}")).size(11.5).color(pal.ink));
                    if ui.small_button("Next ►").clicked() {
                        let _ = session.run("mailings.next", &json!({}));
                        changed = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if accent_button(ui, "Finish & Merge", pal) {
                            match session.run("mailings.finish", &json!({})) {
                                Ok(_) => {
                                    state.last_message = format!("Merged {rec_total} records into document!");
                                    status_out = Some(state.last_message.clone());
                                    changed = true;
                                }
                                Err(e) => state.last_message = format!("Merge error: {e}"),
                            }
                        }
                    });
                });
                ui.add_space(6.0);

                // Search filter + preview table.
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Filter:").size(11.0).color(pal.ink_muted));
                    ui.text_edit_singleline(&mut state.filter_query);
                });
                let q = state.filter_query.trim().to_ascii_lowercase();
                ScrollArea::both().max_height(220.0).show(ui, |ui| {
                    egui::Grid::new("bo-mm-grid").striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                        ui.label(RichText::new("#").size(10.5).strong().color(pal.ink_muted));
                        for h in &session.merge.headers {
                            ui.label(RichText::new(h).size(10.5).strong().color(pal.ink));
                        }
                        ui.end_row();
                        for (ri, row) in session.merge.rows.iter().enumerate() {
                            if !q.is_empty() && !row.iter().any(|c| c.to_ascii_lowercase().contains(&q)) {
                                continue;
                            }
                            let mark = if ri == session.merge.record { format!("▸ {}", ri + 1) } else { format!("{}", ri + 1) };
                            ui.label(RichText::new(mark).size(10.5).color(if ri == session.merge.record { pal.accent } else { pal.ink_muted }));
                            for cell in row {
                                ui.label(RichText::new(cell).size(10.8).color(pal.ink));
                            }
                            ui.end_row();
                        }
                    });
                });
            } else {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Pick an Excel (.xlsx), Outlook/Google Contacts (.vcf), CSV file, or live Bharat Base table to begin merging.")
                            .size(12.0)
                            .color(pal.ink_muted),
                    );
                });
            }
        });

    if changed && status_out.is_none() {
        status_out = Some("Mail Merge updated".into());
    }
    (keep_open, status_out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vcard_contacts_with_unfolding() {
        let vcf = "\
BEGIN:VCARD\r\n\
VERSION:3.0\r\n\
FN:Priya Sharma\r\n\
EMAIL;TYPE=WORK:priya@bharat.in\r\n\
TEL:+91 98765 43210\r\n\
ORG:Bharat Tech;Engineering\r\n\
TITLE:Director\r\n\
ADR:;;12 MG Road;Bengaluru;\r\n KA;560001;India\r\n\
END:VCARD\r\n\
BEGIN:VCARD\r\n\
N:Patel;Rohan;;;\r\n\
EMAIL:rohan@example.in\r\n\
END:VCARD\r\n";
        let (headers, rows) = parse_vcard_contacts(vcf);
        assert_eq!(headers[0], "FullName");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0][0], "Priya Sharma");
        assert_eq!(rows[0][1], "priya@bharat.in");
        assert!(rows[0][5].contains("Bengaluru"));
        assert!(rows[0][5].contains("KA"));
        assert_eq!(rows[1][0], "Rohan Patel");
    }

    #[test]
    fn connects_bharat_base_table_to_mail_merge() {
        let db = Database::sample_gst_customers();
        let (label, headers, rows) = load_from_base(&db, 0).expect("base table");
        assert!(label.contains("Bharat Base"));
        assert!(!headers.is_empty());
        assert!(!rows.is_empty());
    }
}
