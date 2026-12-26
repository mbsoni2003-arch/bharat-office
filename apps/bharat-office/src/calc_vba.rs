//! Complete **VBA Macros UI (`Alt+F11` IDE · `Alt+F8` Macros · Trust Center · Recorder)**
//! for **Bharat Calc** (Tiers 1 + 2 + 3).

use bharat_calc::{
    MergeRange, VbaModule, Workbook, audit_vba_compat, list_vba_subs, run_macro_via_libreoffice,
    run_vba_macro, sample_vba_module,
};
use bharat_design::Palette;
use egui::{Align2, Color32, CornerRadius, FontId, Stroke, Vec2};

const EXCEL_GREEN: Color32 = Color32::from_rgb(0x10, 0x7C, 0x41);

#[derive(Clone, Debug, Default)]
pub struct VbaUiState {
    pub ide_open: bool,
    pub macros_open: bool,
    /// Trust Center: macros loaded from `.xlsm` start DISABLED until user clicks Enable Content.
    pub macros_trusted: bool,
    pub active_module: usize,
    pub selected_sub: String,
    pub console_log: Vec<String>,
    pub recording: bool,
    pub recorded_lines: Vec<String>,
    pub new_mod_name: String,
    pub confirm_delete_mod: Option<usize>,
}

/// Find the next unused `RecordedMacro<N>` name by scanning all VBA module sources.
fn next_recorded_macro_name(wb: &Workbook) -> String {
    let mut used = std::collections::BTreeSet::new();
    for m in &wb.vba_modules {
        let lower = m.code.to_ascii_lowercase();
        let mut rest = lower.as_str();
        while let Some(pos) = rest.find("sub ") {
            let after_sub = rest[pos + 4..].trim_start();
            if let Some(after_prefix) = after_sub.strip_prefix("recordedmacro") {
                let digits_len = after_prefix.bytes().take_while(|b| b.is_ascii_digit()).count();
                if digits_len > 0 {
                    let after_digits = after_prefix[digits_len..].trim_start();
                    if after_digits.starts_with('(')
                        && let Ok(n) = after_prefix[..digits_len].parse::<usize>()
                    {
                        used.insert(n);
                    }
                }
            }
            rest = &rest[pos + 4..];
        }
    }
    let mut n = 1usize;
    while used.contains(&n) {
        n += 1;
    }
    format!("RecordedMacro{n}")
}

/// Restore sheet & workbook fields that `read_xlsx` drops across LibreOffice `.xlsm` export checks.
fn restore_workbook_metadata(updated: &mut Workbook, original: &Workbook) {
    for (i, s) in updated.sheets.iter_mut().enumerate() {
        if let Some(old) = original.sheets.get(i) {
            if s.formats.is_empty() {
                s.formats = old.formats.clone();
            }
            if s.styles.is_empty() {
                s.styles = old.styles.clone();
            }
            s.notes = old.notes.clone();
            if s.col_widths.is_empty() {
                s.col_widths = old.col_widths.clone();
            }
            if s.row_heights.is_empty() {
                s.row_heights = old.row_heights.clone();
            }
            if s.merges.is_empty() {
                s.merges = old.merges.clone();
            }
            if s.auto_filter.is_none() {
                s.auto_filter = old.auto_filter;
            }
            if s.cond_rules.is_empty() {
                s.cond_rules = old.cond_rules.clone();
            }
            s.tables = old.tables.clone();
            if s.validations.is_empty() {
                s.validations = old.validations.clone();
            }
            s.charts = old.charts.clone();
            s.col_filters = old.col_filters.clone();
            s.sparklines = old.sparklines.clone();
            s.slicers = old.slicers.clone();
            s.row_groups = old.row_groups.clone();
            s.col_groups = old.col_groups.clone();
            s.hidden_rows = old.hidden_rows.clone();
            s.hidden_cols = old.hidden_cols.clone();
            s.scenarios = old.scenarios.clone();
            s.page_setup = old.page_setup.clone();
            s.frozen_rows = old.frozen_rows;
            s.frozen_cols = old.frozen_cols;
        }
    }
    updated.active_sheet = original
        .active_sheet
        .min(updated.sheets.len().saturating_sub(1));
    if updated.vba_project_bin.is_none() {
        updated.vba_project_bin = original.vba_project_bin.clone();
    }
    if updated.vba_modules.is_empty() {
        updated.vba_modules = original.vba_modules.clone();
    }
}

impl VbaUiState {
    /// Append a VBA line while Macro Recorder is active (ignores noise if not recording).
    pub fn record(&mut self, line: impl Into<String>) {
        if self.recording {
            self.recorded_lines.push(line.into());
        }
    }

    /// Finish recording and save the captured lines into a runnable `RecordedMacro` Sub.
    pub fn finish_recording(&mut self, wb: &mut Workbook) -> String {
        self.recording = false;
        let lines = std::mem::take(&mut self.recorded_lines);
        let sub_name = next_recorded_macro_name(wb);
        let mut code = format!("' Recorded by Bharat Calc Macro Recorder\nSub {sub_name}()\n");
        if lines.is_empty() {
            code.push_str("    ' (No actions recorded)\n");
        } else {
            for l in lines {
                code.push_str("    ");
                code.push_str(&l);
                code.push('\n');
            }
        }
        code.push_str("End Sub\n");
        if let Some(m) = wb.vba_modules.iter_mut().find(|m| m.name == "RecordedMacros") {
            m.code.push('\n');
            m.code.push_str(&code);
        } else {
            wb.vba_modules.push(VbaModule {
                name: "RecordedMacros".into(),
                code,
            });
        }
        self.macros_trusted = true;
        self.selected_sub = sub_name.clone();
        self.console_log.push(format!("Saved recorded macro `{sub_name}`."));
        format!("Saved macro `{sub_name}` (Alt+F8 to run)")
    }
}

/// Trust Center warning strip shown whenever an `.xlsm` contains VBA modules not yet trusted.
pub fn show_trust_banner(
    ui: &mut egui::Ui,
    st: &mut VbaUiState,
    wb: &Workbook,
) {
    if st.macros_trusted || (wb.vba_modules.is_empty() && wb.vba_project_bin.is_none()) {
        return;
    }
    egui::Frame::NONE
        .fill(Color32::from_rgb(0xFE, 0xF3, 0xC7))
        .stroke(Stroke::new(1.0, Color32::from_rgb(0xD9, 0x77, 0x06)))
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("SECURITY WARNING: Macros have been disabled.")
                        .strong()
                        .size(11.4)
                        .color(Color32::from_rgb(0x92, 0x40, 0x0E)),
                );
                if ui.small_button("Inspect Code (Alt+F11)").clicked() {
                    st.ide_open = true;
                }
                if ui.small_button("Enable Content").clicked() {
                    st.macros_trusted = true;
                    st.console_log.push("Trust Center: Macros enabled for this workbook.".into());
                }
            });
        });
}

/// **`Alt+F8` Macros Dialog** — list, run (Native Rust or LibreOffice), edit, record, or delete.
pub fn show_macros_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut VbaUiState,
    wb: &mut Workbook,
    sel_range: MergeRange,
    undo_snapshot: &mut Option<Workbook>,
) -> Option<String> {
    let mut msg = None;
    let mut open = st.macros_open;
    let mut close_req = false;
    let subs = list_vba_subs(&wb.vba_modules);
    if st.selected_sub.is_empty()
        && let Some((_, first)) = subs.first()
    {
        st.selected_sub = first.clone();
    }

    egui::Window::new("Macros  (Alt+F8)")
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(420.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Macro name:").strong());
                if subs.is_empty() {
                    ui.label(egui::RichText::new("(No macros yet — insert sample or record)").color(pal.ink_muted));
                }
            });
            egui::Frame::NONE
                .fill(if pal.is_dark { pal.card_alt } else { Color32::WHITE })
                .stroke(Stroke::new(1.0, pal.divider))
                .corner_radius(CornerRadius::same(3))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_min_height(110.0);
                    egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                        for (mod_name, sub_name) in &subs {
                            let label = format!("{mod_name}!{sub_name}");
                            if ui.selectable_label(st.selected_sub == *sub_name, label).clicked() {
                                st.selected_sub = sub_name.clone();
                            }
                        }
                    });
                });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let can_run = !st.selected_sub.is_empty();
                if ui.add_enabled(can_run, egui::Button::new("Run (Native Rust)")).clicked() {
                    st.macros_trusted = true;
                    let sub = st.selected_sub.clone();
                    let snapshot = wb.clone();
                    match run_vba_macro(wb, &wb.vba_modules.clone(), &sub, sel_range) {
                        Ok(res) => {
                            *undo_snapshot = Some(snapshot);
                            for m in &res.messages {
                                st.console_log.push(format!("MsgBox: {m}"));
                            }
                            let summary = format!("Ran `{sub}` in {} step(s){}", res.steps_executed, if res.messages.is_empty() { String::new() } else { format!(" — {}", res.messages.join(" | ")) });
                            st.console_log.push(summary.clone());
                            msg = Some(summary);
                        }
                        Err(e) => {
                            st.console_log.push(format!("Error: {e}"));
                            msg = Some(format!("Macro error: {e}"));
                        }
                    }
                }
                if ui.add_enabled(can_run, egui::Button::new("Export & Audit (.xlsm)")).clicked() {
                    let sub = st.selected_sub.clone();
                    match run_macro_via_libreoffice(wb, &sub, &wb.vba_modules.clone()) {
                        Ok(lo) => {
                            if let Some(mut updated) = lo.workbook {
                                *undo_snapshot = Some(wb.clone());
                                restore_workbook_metadata(&mut updated, wb);
                                *wb = updated;
                            }
                            for w in &lo.warnings {
                                st.console_log.push(format!("Audit warning: {w}"));
                            }
                            st.console_log.push(lo.message.clone());
                            msg = Some(lo.message);
                        }
                        Err(e) => {
                            st.console_log.push(format!("LibreOffice fallback: {e}"));
                            msg = Some(e);
                        }
                    }
                }
                if ui.button("Edit (Alt+F11)").clicked() {
                    st.ide_open = true;
                    close_req = true;
                }
                if ui.button(if st.recording { "Stop Recording" } else { "Record Macro" }).clicked() {
                    if st.recording {
                        *undo_snapshot = Some(wb.clone());
                        msg = Some(st.finish_recording(wb));
                    } else {
                        st.recording = true;
                        st.recorded_lines.clear();
                        msg = Some("Recording actions into VBA macro…".into());
                    }
                }
                if wb.vba_modules.is_empty() && ui.button("Insert Sample GST Macro").clicked() {
                    *undo_snapshot = Some(wb.clone());
                    wb.vba_modules.push(sample_vba_module());
                    st.selected_sub = "FormatHeaderAndTotal".into();
                    st.macros_trusted = true;
                    msg = Some("Inserted sample VBA module `Module1`".into());
                }
            });
        });

    st.macros_open = open && !close_req;
    msg
}

/// **`Alt+F11` Visual Basic Editor (VBE)** — modules sidebar, code editor, runner, auditor & console.
pub fn show_vba_ide(
    ctx: &egui::Context,
    pal: &Palette,
    st: &mut VbaUiState,
    wb: &mut Workbook,
    sel_range: MergeRange,
    undo_snapshot: &mut Option<Workbook>,
) -> Option<String> {
    let mut msg = None;
    let mut open = st.ide_open;

    egui::Window::new("Bharat Visual Basic Editor  (Alt+F11)")
        .open(&mut open)
        .resizable(true)
        .default_width(780.0)
        .default_height(490.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("▶ Run Macro").clicked() {
                    st.macros_trusted = true;
                    let subs = list_vba_subs(&wb.vba_modules);
                    let target = if subs.iter().any(|(_, s)| s == &st.selected_sub) {
                        st.selected_sub.clone()
                    } else {
                        subs.first().map(|(_, s)| s.clone()).unwrap_or_default()
                    };
                    if target.is_empty() {
                        st.console_log.push("No `Sub` found in current modules.".into());
                    } else {
                        let snapshot = wb.clone();
                        match run_vba_macro(wb, &wb.vba_modules.clone(), &target, sel_range) {
                            Ok(res) => {
                                *undo_snapshot = Some(snapshot);
                                for m in &res.messages {
                                    st.console_log.push(format!("MsgBox: {m}"));
                                }
                                let s = format!("OK: `{target}` finished ({} steps).", res.steps_executed);
                                st.console_log.push(s.clone());
                                msg = Some(s);
                            }
                            Err(e) => {
                                st.console_log.push(format!("ERR: {e}"));
                                msg = Some(format!("VBA error: {e}"));
                            }
                        }
                    }
                }
                if ui.button("Audit Compat").clicked() {
                    let mut total = 0usize;
                    for m in &wb.vba_modules {
                        for w in audit_vba_compat(&m.code) {
                            st.console_log.push(format!("[{}] {w}", m.name));
                            total += 1;
                        }
                    }
                    if total == 0 {
                        st.console_log.push("Audit OK: 0 Windows-only COM/ActiveX incompatibilities found.".into());
                    }
                }
                if ui.button("+ Sample Module").clicked() {
                    *undo_snapshot = Some(wb.clone());
                    wb.vba_modules.push(sample_vba_module());
                    st.active_module = wb.vba_modules.len() - 1;
                    st.selected_sub = "FormatHeaderAndTotal".into();
                }
                if ui.button(if st.recording { "■ Stop Rec" } else { "● Record" }).clicked() {
                    if st.recording {
                        *undo_snapshot = Some(wb.clone());
                        msg = Some(st.finish_recording(wb));
                    } else {
                        st.recording = true;
                        st.recorded_lines.clear();
                        msg = Some("Recording actions into VBA…".into());
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let badge = if wb.vba_project_bin.is_some() {
                        "vbaProject.bin preserved"
                    } else {
                        "Sandboxed Pure-Rust VBA"
                    };
                    ui.label(egui::RichText::new(badge).size(10.4).color(EXCEL_GREEN));
                });
            });
            ui.separator();

            ui.horizontal(|ui| {
                // Left module explorer sidebar.
                ui.vertical(|ui| {
                    ui.set_width(170.0);
                    ui.label(egui::RichText::new("Project Modules").strong());
                    egui::ScrollArea::vertical()
                        .id_salt("bo-vba-mods-scroll")
                        .max_height(260.0)
                        .show(ui, |ui| {
                            for (i, m) in wb.vba_modules.iter().enumerate() {
                                if ui.selectable_label(st.active_module == i, &m.name).clicked() {
                                    st.active_module = i;
                                    st.confirm_delete_mod = None;
                                }
                            }
                        });
                    ui.add_space(6.0);
                    ui.add(egui::TextEdit::singleline(&mut st.new_mod_name).hint_text("Module2").desired_width(150.0));
                    if ui.small_button("+ Add Module").clicked() {
                        *undo_snapshot = Some(wb.clone());
                        let name = if st.new_mod_name.trim().is_empty() {
                            format!("Module{}", wb.vba_modules.len() + 1)
                        } else {
                            st.new_mod_name.trim().to_string()
                        };
                        wb.vba_modules.push(VbaModule {
                            name: name.clone(),
                            code: format!("Sub NewMacro()\n    Range(\"A1\").Value = \"Hello from {name}\"\nEnd Sub\n"),
                        });
                        st.active_module = wb.vba_modules.len() - 1;
                        st.confirm_delete_mod = None;
                        st.new_mod_name.clear();
                    }
                    if !wb.vba_modules.is_empty() && st.active_module < wb.vba_modules.len() {
                        if st.confirm_delete_mod == Some(st.active_module) {
                            let del_name = wb.vba_modules[st.active_module].name.clone();
                            ui.label(egui::RichText::new(format!("Delete \"{del_name}\"?")).size(10.5).color(pal.danger));
                            ui.horizontal(|ui| {
                                if ui.small_button("Confirm").clicked() {
                                    *undo_snapshot = Some(wb.clone());
                                    wb.vba_modules.remove(st.active_module);
                                    st.active_module = st.active_module.min(wb.vba_modules.len().saturating_sub(1));
                                    st.confirm_delete_mod = None;
                                    let remaining = list_vba_subs(&wb.vba_modules);
                                    if !remaining.iter().any(|(_, s)| s == &st.selected_sub) {
                                        st.selected_sub = remaining.first().map(|(_, s)| s.clone()).unwrap_or_default();
                                    }
                                    msg = Some(format!("Deleted VBA module \"{del_name}\""));
                                }
                                if ui.small_button("Cancel").clicked() {
                                    st.confirm_delete_mod = None;
                                }
                            });
                        } else if ui.small_button("Delete Module").clicked() {
                            st.confirm_delete_mod = Some(st.active_module);
                        }
                    }
                });

                ui.separator();

                // Right monospace code editor + output console.
                ui.vertical(|ui| {
                    if let Some(m) = wb.vba_modules.get_mut(st.active_module) {
                        egui::ScrollArea::vertical().id_salt("bo-vba-code-scroll").max_height(280.0).show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut m.code)
                                    .font(FontId::monospace(12.0))
                                    .code_editor()
                                    .desired_rows(16)
                                    .desired_width(f32::INFINITY),
                            );
                        });
                    } else {
                        ui.label(egui::RichText::new("No VBA module selected. Click `+ Sample Module` or `+ Add Module`.").color(pal.ink_muted));
                    }

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Immediate / Output Console").size(10.8).strong());
                        if ui.small_button("Clear").clicked() {
                            st.console_log.clear();
                        }
                    });
                    egui::ScrollArea::vertical().id_salt("bo-vba-console").max_height(90.0).show(ui, |ui| {
                        for line in st.console_log.iter().rev().take(25).rev() {
                            ui.label(egui::RichText::new(line).font(FontId::monospace(10.8)).color(pal.ink_muted));
                        }
                    });
                });
            });
        });

    st.ide_open = open;
    msg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finish_recording_avoids_sub_name_collisions() {
        let mut wb = Workbook::blank("Macros");
        let mut st = VbaUiState::default();

        st.recording = true;
        st.record("Range(\"A1\").Value = 1");
        let m1 = st.finish_recording(&mut wb);
        assert!(m1.contains("RecordedMacro1"), "got: {m1}");

        st.recording = true;
        st.record("Range(\"A2\").Value = 2");
        let m2 = st.finish_recording(&mut wb);
        assert!(m2.contains("RecordedMacro2"), "got: {m2}");

        // Even with a case-variant existing Sub in another module, skip it cleanly.
        wb.vba_modules.push(VbaModule {
            name: "Other".into(),
            code: "sub recordedmacro3()\nEnd Sub\n".into(),
        });
        st.recording = true;
        st.record("Range(\"A3\").Value = 3");
        let m4 = st.finish_recording(&mut wb);
        assert!(m4.contains("RecordedMacro4"), "got: {m4}");
    }
}
