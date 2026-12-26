//! **Word VBA Macros Engine** — clean-room `.docm` `word/vbaProject.bin` extractor,
//! sandboxed Word VBA-lite interpreter, Macro Recorder bridge, and `Alt+F8` / `Alt+F11` IDE.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use bharat_calc::{VbaModule, audit_vba_compat, extract_vba_modules};
use bharat_design::{Palette, accent_button, section_header};
use egui::{CornerRadius, FontId, RichText, ScrollArea, Stroke, TextEdit, Vec2};
use serde_json::json;
use wordcraft_engine::Session;

/// Result of executing a Word VBA-lite macro against a live `Session`.
#[derive(Clone, Debug, Default)]
pub struct WriterMacroRun {
    pub steps_executed: usize,
    pub messages: Vec<String>,
    pub log: Vec<String>,
    pub compat_warnings: Vec<String>,
}

/// UI state for the Writer VBA Macros dialog (`Alt+F8` / `Alt+F11`).
#[derive(Clone, Debug)]
pub struct WriterVbaState {
    pub modules: Vec<VbaModule>,
    pub active_idx: usize,
    pub output_log: String,
    pub macro_name: String,
    /// Trust Center: macros loaded from an external `.docm`/`.dotm` start DISABLED until trusted.
    pub loaded_from_file: bool,
    pub macros_trusted: bool,
    pub source_name: Option<String>,
}

impl Default for WriterVbaState {
    fn default() -> Self {
        Self {
            modules: vec![VbaModule {
                name: "BharatWriterMacros".into(),
                code: "\
Sub InsertGstHeader()
    Selection.Font.Bold = True
    Selection.Font.Size = 14
    Selection.ParagraphFormat.Alignment = wdAlignParagraphCenter
    Selection.TypeText \"TAX INVOICE — GST COMPLIANT\"
    Selection.TypeParagraph
    Selection.Font.Bold = False
    Selection.Font.Size = 11
    Selection.ParagraphFormat.Alignment = wdAlignParagraphLeft
    For i = 1 To 2
        Selection.TypeText \"Line item \" & i
        Selection.TypeParagraph
    Next i
    MsgBox \"Inserted GST header & template lines!\"
End Sub
"
                .into(),
            }],
            active_idx: 0,
            output_log: "Ready. Load a .docm file, record a macro, or run VBA-lite code in the sandbox.".into(),
            macro_name: "Macro1".into(),
            loaded_from_file: false,
            macros_trusted: true,
            source_name: None,
        }
    }
}

/// Trust Center warning strip shown in Writer whenever a `.docm`/`.dotm` carries untrusted macros.
pub fn show_writer_trust_banner(
    ui: &mut egui::Ui,
    state: &mut WriterVbaState,
    open_ide: &mut bool,
) {
    if !state.loaded_from_file || state.macros_trusted || state.modules.is_empty() {
        return;
    }
    let src = state.source_name.as_deref().unwrap_or("this document");
    egui::Frame::NONE
        .fill(egui::Color32::from_rgb(0xFE, 0xF3, 0xC7))
        .stroke(Stroke::new(1.0, egui::Color32::from_rgb(0xD9, 0x77, 0x06)))
        .inner_margin(egui::Margin::symmetric(12, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("SECURITY WARNING: Macros in {src} have been disabled."))
                        .strong()
                        .size(11.4)
                        .color(egui::Color32::from_rgb(0x92, 0x40, 0x0E)),
                );
                if ui.small_button("Inspect Code (Alt+F11)").clicked() {
                    *open_ide = true;
                }
                if ui.small_button("Enable Content").clicked() {
                    state.macros_trusted = true;
                    state.output_log = format!("Trust Center: Macros enabled for {src}.");
                }
            });
        });
}

/// Extract real `word/vbaProject.bin` macro modules from a `.docm` (or `.dotm`) OOXML package.
pub fn extract_docm_macros(path: &Path) -> Result<Vec<VbaModule>, String> {
    let file = File::open(path).map_err(|e| format!("Cannot open file: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("Not a valid OOXML package: {e}"))?;
    let mut bin = Vec::new();
    let mut entry = zip
        .by_name("word/vbaProject.bin")
        .map_err(|_| "No word/vbaProject.bin macro stream found in this document.".to_string())?;
    entry.read_to_end(&mut bin).map_err(|e| format!("Failed reading vbaProject.bin: {e}"))?;
    let modules = extract_vba_modules(&bin);
    if modules.is_empty() {
        return Err(format!("Found word/vbaProject.bin ({} bytes), but no readable text modules could be decompressed.", bin.len()));
    }
    Ok(modules)
}

/// Execute a Word VBA-lite script safely inside a bounded sandbox against `session`.
pub fn run_word_vba(session: &mut Session, code: &str) -> Result<WriterMacroRun, String> {
    let mut out = WriterMacroRun {
        compat_warnings: audit_vba_compat(code),
        ..Default::default()
    };
    let lines: Vec<String> = code
        .lines()
        .map(|l| l.split('\'').next().unwrap_or("").trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    let mut vars: BTreeMap<String, String> = BTreeMap::new();
    let mut pc = 0usize;
    let mut loop_stack: Vec<(String, i64, i64, usize)> = Vec::new();
    const MAX_STEPS: usize = 2_000;

    while pc < lines.len() {
        out.steps_executed += 1;
        if out.steps_executed > MAX_STEPS {
            return Err("Macro halted: exceeded 2,000-step safety limit.".into());
        }
        let line = &lines[pc];
        let lower = line.to_ascii_lowercase();

        if lower.starts_with("sub ")
            || lower.starts_with("function ")
            || lower == "end sub"
            || lower == "end function"
            || lower.starts_with("option ")
            || lower.starts_with("dim ")
        {
            pc += 1;
            continue;
        }

        // For i = 1 To 5
        if lower.starts_with("for ")
            && let Some((lhs, rhs)) = line[4..].split_once('=')
            && let Some((start_s, end_s)) = rhs.split_once("To").or_else(|| rhs.split_once("to"))
        {
            let var = lhs.trim().to_ascii_lowercase();
            let s_val = eval_expr(start_s.trim(), &vars, session).parse::<i64>().unwrap_or(1);
            let e_val = eval_expr(end_s.trim(), &vars, session).parse::<i64>().unwrap_or(0);
            vars.insert(var.clone(), s_val.to_string());
            if s_val > e_val {
                // Skip forward past matching Next.
                let mut depth = 1usize;
                pc += 1;
                while pc < lines.len() && depth > 0 {
                    let ll = lines[pc].to_ascii_lowercase();
                    if ll.starts_with("for ") {
                        depth += 1;
                    } else if ll.starts_with("next") {
                        depth -= 1;
                    }
                    pc += 1;
                }
                continue;
            }
            loop_stack.push((var, s_val, e_val, pc + 1));
            pc += 1;
            continue;
        }

        if lower.starts_with("next") {
            if let Some((var, cur, end_v, body_pc)) = loop_stack.pop() {
                let next_v = cur + 1;
                if next_v <= end_v {
                    vars.insert(var.clone(), next_v.to_string());
                    loop_stack.push((var, next_v, end_v, body_pc));
                    pc = body_pc;
                    continue;
                }
            }
            pc += 1;
            continue;
        }

        // Simple single-line or block `If cond Then ... End If`
        if lower.starts_with("if ")
            && let Some(then_idx) = lower.find(" then")
        {
            let cond = line[3..then_idx].trim();
            let cond_true = eval_cond(cond, &vars, session);
            let rest = line[then_idx + 5..].trim();
            if !rest.is_empty() {
                if cond_true {
                    exec_statement(rest, &mut vars, session, &mut out)?;
                }
                pc += 1;
                continue;
            }
            if !cond_true {
                let mut depth = 1usize;
                pc += 1;
                while pc < lines.len() && depth > 0 {
                    let ll = lines[pc].to_ascii_lowercase();
                    if ll.starts_with("if ") && ll.ends_with(" then") {
                        depth += 1;
                    } else if ll == "end if" {
                        depth -= 1;
                    }
                    pc += 1;
                }
                continue;
            }
            pc += 1;
            continue;
        }

        if lower == "end if" {
            pc += 1;
            continue;
        }

        exec_statement(line, &mut vars, session, &mut out)?;
        pc += 1;
    }

    Ok(out)
}

fn exec_statement(stmt: &str, vars: &mut BTreeMap<String, String>, session: &mut Session, out: &mut WriterMacroRun) -> Result<(), String> {
    let lower = stmt.to_ascii_lowercase();

    if lower.starts_with("selection.typetext ") {
        let txt = eval_expr(stmt["selection.typetext ".len()..].trim(), vars, session);
        let _ = session.run("text.insert", &json!({ "text": txt }));
        out.log.push(format!("TypeText: {txt}"));
    } else if lower == "selection.typeparagraph" {
        let _ = session.run("text.newParagraph", &json!({}));
    } else if lower.starts_with("selection.font.bold") && let Some((_, rhs)) = stmt.split_once('=') {
        let want = rhs.trim().eq_ignore_ascii_case("true");
        let _ = session.run("format.bold", &json!({ "value": want }));
    } else if lower.starts_with("selection.font.italic") && let Some((_, rhs)) = stmt.split_once('=') {
        let want = rhs.trim().eq_ignore_ascii_case("true");
        let _ = session.run("format.italic", &json!({ "value": want }));
    } else if lower.starts_with("selection.font.underline") && let Some((_, rhs)) = stmt.split_once('=') {
        let want = !rhs.trim().eq_ignore_ascii_case("false") && rhs.trim() != "0";
        let _ = session.run("format.underline", &json!({ "value": want }));
    } else if lower.starts_with("selection.font.size") && let Some((_, rhs)) = stmt.split_once('=') {
        if let Ok(sz) = eval_expr(rhs.trim(), vars, session).parse::<f32>() {
            let _ = session.run("format.size", &json!({ "size": sz }));
        }
    } else if lower.starts_with("selection.font.name") && let Some((_, rhs)) = stmt.split_once('=') {
        let name = eval_expr(rhs.trim(), vars, session);
        let _ = session.run("format.font", &json!({ "name": name }));
    } else if lower.starts_with("selection.paragraphformat.alignment") && let Some((_, rhs)) = stmt.split_once('=') {
        let r = rhs.trim().to_ascii_lowercase();
        let cmd = if r.contains("center") || r == "1" {
            "para.alignCenter"
        } else if r.contains("right") || r == "2" {
            "para.alignRight"
        } else if r.contains("justify") || r == "3" {
            "para.justify"
        } else {
            "para.alignLeft"
        };
        let _ = session.run(cmd, &json!({}));
    } else if lower.starts_with("application.run ") {
        let cmd = eval_expr(stmt["application.run ".len()..].trim(), vars, session);
        let _ = session.run(&cmd, &json!({}));
        out.log.push(format!("Run: {cmd}"));
    } else if lower.starts_with("msgbox ") {
        let msg = eval_expr(stmt["msgbox ".len()..].trim(), vars, session);
        out.messages.push(msg.clone());
        out.log.push(format!("MsgBox: {msg}"));
    } else if lower == "activedocument.selectall" || lower == "selection.wholestory" {
        let _ = session.run("select.all", &json!({}));
    } else if let Some((lhs, rhs)) = stmt.split_once('=') {
        let k = lhs.trim().to_ascii_lowercase();
        let v = eval_expr(rhs.trim(), vars, session);
        vars.insert(k, v);
    }
    Ok(())
}

fn eval_cond(cond: &str, vars: &BTreeMap<String, String>, session: &Session) -> bool {
    if let Some((a, b)) = cond.split_once('=') {
        return eval_expr(a.trim(), vars, session) == eval_expr(b.trim(), vars, session);
    }
    if let Some((a, b)) = cond.split_once('>') {
        let av: f64 = eval_expr(a.trim(), vars, session).parse().unwrap_or(0.0);
        let bv: f64 = eval_expr(b.trim(), vars, session).parse().unwrap_or(0.0);
        return av > bv;
    }
    if let Some((a, b)) = cond.split_once('<') {
        let av: f64 = eval_expr(a.trim(), vars, session).parse().unwrap_or(0.0);
        let bv: f64 = eval_expr(b.trim(), vars, session).parse().unwrap_or(0.0);
        return av < bv;
    }
    let v = eval_expr(cond, vars, session);
    v.eq_ignore_ascii_case("true") || v == "1"
}

fn eval_expr(expr: &str, vars: &BTreeMap<String, String>, session: &Session) -> String {
    let mut out = String::new();
    for part in split_concat(expr) {
        let p = part.trim();
        if p.starts_with('"') && p.ends_with('"') && p.len() >= 2 {
            out.push_str(&p[1..p.len() - 1].replace("\"\"", "\""));
        } else if p.eq_ignore_ascii_case("activedocument.words.count") {
            let wc = session.doc.plain_text(wordcraft_doc::StoryRef::Body).split_whitespace().count();
            out.push_str(&wc.to_string());
        } else if let Some(v) = vars.get(&p.to_ascii_lowercase()) {
            out.push_str(v);
        } else {
            out.push_str(p);
        }
    }
    out
}

fn split_concat(expr: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut in_str = false;
    let mut start = 0;
    for (i, ch) in expr.char_indices() {
        if ch == '"' {
            in_str = !in_str;
        } else if ch == '&' && !in_str {
            parts.push(&expr[start..i]);
            start = i + 1;
        }
    }
    parts.push(&expr[start..]);
    parts
}

/// Draw the Word VBA Macros & `.docm` IDE modal (`Alt+F8` / `Alt+F11`).
pub fn show_writer_vba_modal(
    ctx: &egui::Context,
    pal: &Palette,
    session: &mut Session,
    state: &mut WriterVbaState,
) -> (bool, Option<String>, bool) {
    let mut keep_open = true;
    let mut status_out = None;
    let mut doc_changed = false;

    egui::Window::new("Word VBA Macros & Recorder (Alt+F8 / Alt+F11)")
        .collapsible(false)
        .resizable(true)
        .default_width(760.0)
        .default_height(520.0)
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
                section_header(ui, "Bharat Writer Macros", ".docm OVBA extractor + sandboxed VBA-lite", pal);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep_open = false;
                    }
                });
            });
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                let blocked = state.loaded_from_file && !state.macros_trusted;
                if blocked {
                    ui.label(
                        RichText::new("⚠ Disabled by Trust Center")
                            .size(11.2)
                            .strong()
                            .color(egui::Color32::from_rgb(0xB4, 0x53, 0x09)),
                    );
                    if ui.small_button("Enable Content").clicked() {
                        state.macros_trusted = true;
                        state.output_log = "Trust Center: Macros enabled for this document.".into();
                    }
                } else if accent_button(ui, "▶ Run Macro", pal) {
                    if let Some(m) = state.modules.get(state.active_idx) {
                        match run_word_vba(session, &m.code.clone()) {
                            Ok(res) => {
                                let mut summary = format!("Executed {} steps.", res.steps_executed);
                                if !res.messages.is_empty() {
                                    summary.push_str(&format!(" MsgBox: {}", res.messages.join(" | ")));
                                }
                                if !res.compat_warnings.is_empty() {
                                    summary.push_str(&format!("\nCompat notes: {}", res.compat_warnings.join(", ")));
                                }
                                state.output_log = summary;
                                status_out = Some(format!("Ran macro '{}'", m.name));
                                doc_changed = true;
                            }
                            Err(e) => {
                                state.output_log = format!("Error: {e}");
                            }
                        }
                    }
                }
                if ui.button("Open .docm…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Macro-Enabled Word Doc", &["docm", "dotm"])
                        .pick_file()
                {
                    match extract_docm_macros(&path) {
                        Ok(mods) => {
                            let n = mods.len();
                            let fname = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                            state.modules = mods;
                            state.active_idx = 0;
                            state.loaded_from_file = true;
                            state.macros_trusted = false;
                            state.source_name = Some(fname.clone());
                            state.output_log = format!("Extracted {n} VBA module(s) from {fname}. Macros disabled until you click Enable Content.");
                        }
                        Err(e) => state.output_log = e,
                    }
                }
                let is_rec = session.recording.is_some();
                let rec_lbl = if is_rec { "■ Stop Recording" } else { "● Record Macro" };
                if ui.button(rec_lbl).clicked() {
                    let _ = session.run("tools.recordMacro", &json!({ "name": state.macro_name }));
                    state.output_log = if is_rec {
                        "Stopped recording. Check Recorded Macros below.".into()
                    } else {
                        format!("Recording '{}' — run formatting/typing commands in Writer.", state.macro_name)
                    };
                }
                if ui.button("+ New Module").clicked() {
                    let idx = state.modules.len() + 1;
                    state.modules.push(VbaModule {
                        name: format!("Module{idx}"),
                        code: "Sub CustomAction()\n    Selection.TypeText \"Hello from Bharat Writer!\"\nEnd Sub\n".into(),
                    });
                    state.active_idx = state.modules.len() - 1;
                }
            });

            // Recorded engine macros list.
            if !session.macros.is_empty() {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Recorded:").size(11.0).strong().color(pal.ink_muted));
                    let names: Vec<String> = session.macros.keys().cloned().collect();
                    for name in names {
                        if ui.small_button(format!("▶ {name}")).clicked() {
                            if session.run("tools.macros", &json!({ "run": name })).is_ok() {
                                state.output_log = format!("Ran recorded macro '{name}'");
                                doc_changed = true;
                            }
                        }
                    }
                });
            }

            ui.separator();

            // Module tabs + code editor.
            ui.horizontal(|ui| {
                for (idx, m) in state.modules.iter().enumerate() {
                    if ui.selectable_label(idx == state.active_idx, &m.name).clicked() {
                        state.active_idx = idx;
                    }
                }
            });
            if let Some(m) = state.modules.get_mut(state.active_idx) {
                ScrollArea::vertical().max_height(265.0).show(ui, |ui| {
                    ui.add(
                        TextEdit::multiline(&mut m.code)
                            .font(FontId::monospace(11.8))
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(14),
                    );
                });
            }

            ui.add_space(6.0);
            egui::Frame::NONE
                .fill(pal.card_alt)
                .stroke(Stroke::new(1.0, pal.divider))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.label(RichText::new(&state.output_log).size(11.0).monospace().color(pal.ink));
                });
        });

    (keep_open, status_out, doc_changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bharat_templates::create_document;

    #[test]
    fn runs_word_vba_loop_typetext_and_msgbox() {
        let mut session = Session::new(create_document("blank"));
        let code = "\
Sub Demo()
    Selection.Font.Bold = True
    For i = 1 To 3
        Selection.TypeText \"Row \" & i
        Selection.TypeParagraph
    Next i
    MsgBox \"Words: \" & ActiveDocument.Words.Count
End Sub
";
        let res = run_word_vba(&mut session, code).expect("vba run");
        let text = session.doc.plain_text(wordcraft_doc::StoryRef::Body);
        assert!(text.contains("Row 1"));
        assert!(text.contains("Row 3"));
        assert_eq!(res.messages.len(), 1);
        assert!(res.messages[0].contains("Words:"));
    }
}
