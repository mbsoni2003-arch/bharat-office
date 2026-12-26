//! **OfficeCLI Bridge & AI Slides Agent** for Bharat Office.
//!
//! Integrates `iOfficeAI/OfficeCLI` (Apache 2.0) into Bharat Slides so both
//! external AI agents (via CLI / MCP / `SKILL.md`) and the in-app **Gemini**
//! drawer can inspect, create, edit, validate, and hot-reload `.pptx` decks.
//!
//! Resolution order for the `officecli` binary:
//! 1. `OFFICECLI_PATH` environment variable
//! 2. `~/.local/bin/officecli`
//! 3. `officecli` on `PATH`
//!
//! If no external `officecli` binary is available, commands transparently fall
//! back to a pure-Rust OfficeCLI-compatible engine backed by `bharat-slides`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bharat_slides::{
    AnimationKind, ShapeKind, Slide, SlideDeck, SlideElement, SlideLayout, TextAlign,
    TransitionKind, export_handout_svg, export_html5_slideshow, read_pptx, write_pptx,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAX_OUTPUT_BYTES: usize = 256 * 1024;
const CMD_TIMEOUT: Duration = Duration::from_secs(60);
// Standard widescreen 16:9 slide dimensions in EMU (13.333 in × 7.5 in).
const SLIDE_W_CM: f32 = 33.867;
const SLIDE_H_CM: f32 = 19.05;
const SLIDE_W_IN: f32 = 13.333;
const SLIDE_H_IN: f32 = 7.5;
const SLIDE_W_EMU: f32 = 12_192_000.0;
const SLIDE_H_EMU: f32 = 6_858_000.0;

/// Detected status of the external `officecli` sidecar binary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfficeCliStatus {
    pub binary: Option<PathBuf>,
    pub version: Option<String>,
}

impl OfficeCliStatus {
    pub fn probe() -> Self {
        let binary = resolve_officecli_binary();
        let version = binary.as_deref().and_then(query_binary_version);
        Self { binary, version }
    }

    pub fn label(&self) -> String {
        match (&self.binary, &self.version) {
            (Some(_), Some(v)) => format!("OfficeCLI {v}"),
            (Some(_), None) => "OfficeCLI (external)".into(),
            (None, _) => "Built-in Rust Slides Engine".into(),
        }
    }
}

/// Result returned from executing an OfficeCLI command (external or native fallback).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OfficeCliResult {
    pub ok: bool,
    pub engine: String,
    pub exit_code: i32,
    pub output: String,
}

/// Resolve the `officecli` binary via `OFFICECLI_PATH`, `~/.local/bin/officecli`, or `PATH`.
pub fn resolve_officecli_binary() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("OFFICECLI_PATH") {
        let p = PathBuf::from(custom.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let local = PathBuf::from(home).join(".local/bin/officecli");
        if local.is_file() {
            return Some(local);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(if cfg!(windows) { "officecli.exe" } else { "officecli" });
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn query_binary_version(bin: &Path) -> Option<String> {
    let out = Command::new(bin)
        .arg("--version")
        .env("OFFICECLI_NO_AUTO_RESIDENT", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// Headless CLI entrypoint: returns `Some(exit_code)` when invoked with
/// `bharat-office --officecli <args...>` or `bharat-office --slides-cli <args...>`.
pub fn maybe_run_cli() -> Option<i32> {
    let mut args = std::env::args().skip(1);
    let first = args.next()?;
    let force_native = match first.as_str() {
        "--officecli" => false,
        "--slides-cli" => true,
        _ => return None,
    };
    let rest: Vec<String> = args.collect();
    if rest.is_empty() || matches!(rest[0].as_str(), "--help" | "-h" | "help") {
        println!(
            "Bharat Office — OfficeCLI Slides Bridge\n\n\
             Usage:\n  \
               bharat-office --officecli <command> [args...]\n  \
               bharat-office --slides-cli <command> [args...]   (force built-in Rust engine)\n\n\
             Commands:\n  \
               create <deck.pptx>\n  \
               get <deck.pptx> [/|/slide[N]|/slide[N]/shape[M]|/slide[N]/notes] [--json]\n  \
               add <deck.pptx> <path> --type slide|shape|textbox|notes [--prop k=v ...]\n  \
               set <deck.pptx> <path> [--prop k=v ...]\n  \
               rm <deck.pptx> <path>\n  \
               batch <deck.pptx> --commands \"...\" | --input <file>\n  \
               view <deck.pptx> outline|stats|issues|text|html|svg\n  \
               validate <deck.pptx> [--json]\n  \
               status"
        );
        return Some(0);
    }
    if rest[0] == "status" {
        let st = OfficeCliStatus::probe();
        println!(
            "{}",
            json!({
                "engine": st.label(),
                "external_binary": st.binary.as_ref().map(|p| p.display().to_string()),
                "version": st.version,
                "native_fallback": true
            })
        );
        return Some(0);
    }
    let res = if force_native {
        execute_native_pptx_cli(&rest)
    } else {
        execute_officecli(&rest)
    };
    if res.ok {
        if !res.output.is_empty() {
            println!("{}", res.output);
        }
        Some(0)
    } else {
        eprintln!("{}", res.output);
        Some(res.exit_code.max(1))
    }
}

/// Execute an OfficeCLI command using the external `officecli` binary when
/// available, or fall back to the pure-Rust Bharat Slides engine.
pub fn execute_officecli(args: &[String]) -> OfficeCliResult {
    if let Some(bin) = resolve_officecli_binary() {
        let ext = run_external_officecli(&bin, args);
        if ext.ok {
            return ext;
        }
        // Only fall back when the command is unsupported by the external binary.
        if ext.output.contains("Failed to spawn") {
            let mut fb = execute_native_pptx_cli(args);
            fb.output = format!("(fallback after spawn error) {}", fb.output);
            return fb;
        }
        return ext;
    }
    execute_native_pptx_cli(args)
}

fn run_external_officecli(bin: &Path, args: &[String]) -> OfficeCliResult {
    let mut child = match Command::new(bin)
        .args(args)
        .env("OFFICECLI_NO_AUTO_RESIDENT", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return OfficeCliResult {
                ok: false,
                engine: "officecli".into(),
                exit_code: 127,
                output: format!("Failed to spawn {}: {e}", bin.display()),
            };
        }
    };

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() >= CMD_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return OfficeCliResult {
                    ok: false,
                    engine: "officecli".into(),
                    exit_code: 124,
                    output: format!("officecli timed out after {}s", CMD_TIMEOUT.as_secs()),
                };
            }
            Ok(None) => thread::sleep(Duration::from_millis(25)),
            Err(e) => {
                return OfficeCliResult {
                    ok: false,
                    engine: "officecli".into(),
                    exit_code: 1,
                    output: format!("Error waiting for officecli: {e}"),
                };
            }
        }
    }

    match child.wait_with_output() {
        Ok(out) => {
            let code = out.status.code().unwrap_or(1);
            let stdout = truncate_utf8(&String::from_utf8_lossy(&out.stdout), MAX_OUTPUT_BYTES);
            let stderr = truncate_utf8(&String::from_utf8_lossy(&out.stderr), MAX_OUTPUT_BYTES);
            let combined = if out.status.success() {
                if stdout.trim().is_empty() { stderr } else { stdout }
            } else if stderr.trim().is_empty() {
                stdout
            } else if stdout.trim().is_empty() {
                stderr
            } else {
                format!("{stdout}\n{stderr}")
            };
            OfficeCliResult {
                ok: out.status.success(),
                engine: "officecli".into(),
                exit_code: code,
                output: combined.trim().to_string(),
            }
        }
        Err(e) => OfficeCliResult {
            ok: false,
            engine: "officecli".into(),
            exit_code: 1,
            output: format!("Failed reading officecli output: {e}"),
        },
    }
}

fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n…(truncated)", &s[..end])
}

// ---------------------------------------------------------------------------
// Pure-Rust OfficeCLI-Compatible Engine (backed by `bharat-slides`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum SlidePath {
    Root,
    Slide(usize),            // 0-based
    Shape(usize, usize),     // (slide_idx, element_idx)
    Notes(usize),            // 0-based slide idx
}

fn parse_slide_path(raw: &str) -> Result<SlidePath, String> {
    let trimmed = raw.trim().trim_matches('\'').trim_matches('"');
    if trimmed.is_empty() || trimmed == "/" {
        return Ok(SlidePath::Root);
    }
    let parts: Vec<&str> = trimmed
        .trim_start_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return Ok(SlidePath::Root);
    }
    let slide_idx = parse_indexed_segment(parts[0], "slide")?;
    if parts.len() == 1 {
        return Ok(SlidePath::Slide(slide_idx));
    }
    if parts.len() == 2 {
        if parts[1].eq_ignore_ascii_case("notes") {
            return Ok(SlidePath::Notes(slide_idx));
        }
        let shape_idx = parse_indexed_segment(parts[1], "shape")
            .or_else(|_| parse_indexed_segment(parts[1], "textbox"))?;
        return Ok(SlidePath::Shape(slide_idx, shape_idx));
    }
    Err(format!("Unsupported OfficeCLI path: {raw}"))
}

fn parse_indexed_segment(seg: &str, prefix: &str) -> Result<usize, String> {
    let lower = seg.to_ascii_lowercase();
    let rest = lower
        .strip_prefix(prefix)
        .ok_or_else(|| format!("Expected `{prefix}[N]`, got `{seg}`"))?;
    let num = rest
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| format!("Expected `{prefix}[N]`, got `{seg}`"))?
        .parse::<usize>()
        .map_err(|_| format!("Invalid 1-based index in `{seg}`"))?;
    if num == 0 {
        return Err(format!("OfficeCLI indices are 1-based, got `{seg}`"));
    }
    Ok(num - 1)
}

#[derive(Default)]
struct ParsedFlags {
    positionals: Vec<String>,
    elem_type: Option<String>,
    props: BTreeMap<String, String>,
    json: bool,
    commands: Option<String>,
    input: Option<String>,
}

fn parse_flags(args: &[String]) -> ParsedFlags {
    let mut out = ParsedFlags::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => out.json = true,
            "--type" | "-t" => {
                if let Some(v) = args.get(i + 1) {
                    out.elem_type = Some(v.clone());
                    i += 1;
                }
            }
            "--prop" | "-p" => {
                if let Some(kv) = args.get(i + 1) {
                    if let Some((k, v)) = kv.split_once('=') {
                        out.props.insert(k.trim().to_ascii_lowercase(), v.to_string());
                    }
                    i += 1;
                }
            }
            "--commands" => {
                if let Some(v) = args.get(i + 1) {
                    out.commands = Some(v.clone());
                    i += 1;
                }
            }
            "--input" => {
                if let Some(v) = args.get(i + 1) {
                    out.input = Some(v.clone());
                    i += 1;
                }
            }
            "--depth" => {
                i += 1; // Accepted for compatibility
            }
            s => out.positionals.push(s.to_string()),
        }
        i += 1;
    }
    out
}

/// Split a single shell-like command line (supports single & double quotes and `\"`).
pub fn split_command_line(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    let mut has_token = false;

    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == '\\' && q == '"' {
                    if let Some(next) = chars.next() {
                        match next {
                            'n' => cur.push('\n'),
                            't' => cur.push('\t'),
                            _ => cur.push(next),
                        }
                    }
                } else if ch == q {
                    quote = None;
                } else {
                    cur.push(ch);
                }
            }
            None => {
                if ch.is_whitespace() {
                    if has_token {
                        tokens.push(std::mem::take(&mut cur));
                        has_token = false;
                    }
                } else if ch == '\'' || ch == '"' {
                    quote = Some(ch);
                    has_token = true;
                } else if ch == '\\' {
                    has_token = true;
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                } else {
                    has_token = true;
                    cur.push(ch);
                }
            }
        }
    }
    if has_token {
        tokens.push(cur);
    }
    tokens
}

/// Run an OfficeCLI-compatible command purely in Rust via `bharat-slides`.
pub fn execute_native_pptx_cli(args: &[String]) -> OfficeCliResult {
    match native_pptx_inner(args) {
        Ok(output) => OfficeCliResult {
            ok: true,
            engine: "bharat-slides-native".into(),
            exit_code: 0,
            output,
        },
        Err(err) => OfficeCliResult {
            ok: false,
            engine: "bharat-slides-native".into(),
            exit_code: 1,
            output: err,
        },
    }
}

fn native_pptx_inner(args: &[String]) -> Result<String, String> {
    let verb = args
        .first()
        .map(|s| s.to_ascii_lowercase())
        .ok_or_else(|| "Missing command (expected create, get, add, set, rm, batch, view, validate)".to_string())?;
    let flags = parse_flags(&args[1..]);

    match verb.as_str() {
        "create" => {
            let file = flags
                .positionals
                .first()
                .ok_or_else(|| "Usage: create <deck.pptx>".to_string())?;
            let path = Path::new(file);
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Presentation")
                .to_string();
            let deck = SlideDeck::blank(&title);
            write_pptx(&deck, path).map_err(|e| format!("Failed to create {file}: {e}"))?;
            Ok(if flags.json {
                json!({"ok": true, "path": file, "slides": deck.slides.len()}).to_string()
            } else {
                format!("Created blank deck: {file}")
            })
        }
        "get" => {
            let file = flags
                .positionals
                .first()
                .ok_or_else(|| "Usage: get <deck.pptx> [path] [--json]".to_string())?;
            let raw_path = flags.positionals.get(1).map(String::as_str).unwrap_or("/");
            let deck = read_pptx(Path::new(file)).map_err(|e| format!("Read error: {e}"))?;
            let sp = parse_slide_path(raw_path)?;
            format_get_output(&deck, sp, flags.json)
        }
        "add" => {
            let file = flags
                .positionals
                .first()
                .ok_or_else(|| "Usage: add <deck.pptx> <path> --type <type> [--prop k=v]".to_string())?;
            let raw_path = flags.positionals.get(1).map(String::as_str).unwrap_or("/");
            let path = Path::new(file);
            let mut deck = read_pptx(path).map_err(|e| format!("Read error: {e}"))?;
            let msg = apply_add_to_deck(&mut deck, raw_path, flags.elem_type.as_deref(), &flags.props)?;
            write_pptx(&deck, path).map_err(|e| format!("Write error: {e}"))?;
            Ok(if flags.json {
                json!({"ok": true, "message": msg, "slides": deck.slides.len()}).to_string()
            } else {
                msg
            })
        }
        "set" => {
            let file = flags
                .positionals
                .first()
                .ok_or_else(|| "Usage: set <deck.pptx> <path> [--prop k=v]".to_string())?;
            let raw_path = flags.positionals.get(1).map(String::as_str).unwrap_or("/");
            let path = Path::new(file);
            let mut deck = read_pptx(path).map_err(|e| format!("Read error: {e}"))?;
            let msg = apply_set_to_deck(&mut deck, raw_path, &flags.props)?;
            write_pptx(&deck, path).map_err(|e| format!("Write error: {e}"))?;
            Ok(if flags.json {
                json!({"ok": true, "message": msg}).to_string()
            } else {
                msg
            })
        }
        "rm" | "remove" => {
            let file = flags
                .positionals
                .first()
                .ok_or_else(|| "Usage: rm <deck.pptx> <path>".to_string())?;
            let raw_path = flags
                .positionals
                .get(1)
                .ok_or_else(|| "Usage: rm <deck.pptx> <path>".to_string())?;
            let path = Path::new(file);
            let mut deck = read_pptx(path).map_err(|e| format!("Read error: {e}"))?;
            let msg = apply_rm_to_deck(&mut deck, raw_path)?;
            write_pptx(&deck, path).map_err(|e| format!("Write error: {e}"))?;
            Ok(if flags.json {
                json!({"ok": true, "message": msg, "slides": deck.slides.len()}).to_string()
            } else {
                msg
            })
        }
        "batch" => {
            let file = flags
                .positionals
                .first()
                .ok_or_else(|| "Usage: batch <deck.pptx> --commands \"...\" | --input <file>".to_string())?;
            let path = Path::new(file);
            let script = if let Some(cmd_text) = flags.commands {
                cmd_text
            } else if let Some(in_file) = flags.input {
                fs::read_to_string(&in_file).map_err(|e| format!("Failed reading {in_file}: {e}"))?
            } else {
                return Err("batch requires --commands or --input".into());
            };
            let mut deck = read_pptx(path).map_err(|e| format!("Read error: {e}"))?;
            let mut logs = Vec::new();
            for (idx, line) in script.lines().enumerate() {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                let toks = split_command_line(trimmed);
                if toks.is_empty() {
                    continue;
                }
                let sub = toks[0].to_ascii_lowercase();
                let sf = parse_flags(&toks[1..]);
                let p = sf.positionals.first().map(String::as_str).unwrap_or("/");
                let msg = match sub.as_str() {
                    "add" => apply_add_to_deck(&mut deck, p, sf.elem_type.as_deref(), &sf.props),
                    "set" => apply_set_to_deck(&mut deck, p, &sf.props),
                    "rm" | "remove" => apply_rm_to_deck(&mut deck, p),
                    other => Err(format!("Unsupported batch verb `{other}`")),
                }
                .map_err(|e| format!("Batch line {} failed (rolled back): {e}", idx + 1))?;
                logs.push(msg);
            }
            write_pptx(&deck, path).map_err(|e| format!("Write error: {e}"))?;
            Ok(if flags.json {
                json!({"ok": true, "applied": logs.len(), "slides": deck.slides.len(), "logs": logs})
                    .to_string()
            } else {
                format!("Applied {} batch op(s):\n{}", logs.len(), logs.join("\n"))
            })
        }
        "view" => {
            let file = flags
                .positionals
                .first()
                .ok_or_else(|| "Usage: view <deck.pptx> outline|stats|issues|text|html|svg".to_string())?;
            let mode = flags
                .positionals
                .get(1)
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "outline".into());
            let deck = read_pptx(Path::new(file)).map_err(|e| format!("Read error: {e}"))?;
            match mode.as_str() {
                "outline" => Ok(format_outline(&deck)),
                "stats" => {
                    let shapes: usize = deck.slides.iter().map(|s| s.elements.len()).sum();
                    let notes: usize = deck.slides.iter().filter(|s| !s.notes.trim().is_empty()).count();
                    Ok(json!({
                        "title": deck.title,
                        "slides": deck.slides.len(),
                        "shapes": shapes,
                        "slides_with_notes": notes,
                    })
                    .to_string())
                }
                "text" => {
                    let mut out = String::new();
                    for (i, s) in deck.slides.iter().enumerate() {
                        out.push_str(&format!("--- Slide {} ---\n{}\n", i + 1, s.title));
                        if !s.subtitle.is_empty() {
                            out.push_str(&format!("{}\n", s.subtitle));
                        }
                        for b in &s.bullets {
                            out.push_str(&format!("- {b}\n"));
                        }
                        for e in &s.elements {
                            if !e.text.trim().is_empty() {
                                out.push_str(&format!("{}\n", e.text));
                            }
                        }
                        if !s.notes.trim().is_empty() {
                            out.push_str(&format!("[Notes] {}\n", s.notes));
                        }
                    }
                    Ok(out.trim().to_string())
                }
                "issues" => {
                    let issues = collect_deck_issues(&deck);
                    if issues.is_empty() {
                        Ok("No issues found.".into())
                    } else {
                        Ok(issues.join("\n"))
                    }
                }
                "html" => Ok(export_html5_slideshow(&deck)),
                "svg" => Ok(export_handout_svg(&deck)),
                other => Err(format!("Unknown view mode `{other}` (expected outline|stats|issues|text|html|svg)")),
            }
        }
        "validate" => {
            let file = flags
                .positionals
                .first()
                .ok_or_else(|| "Usage: validate <deck.pptx> [--json]".to_string())?;
            let deck = read_pptx(Path::new(file)).map_err(|e| format!("Invalid PPTX: {e}"))?;
            let issues = collect_deck_issues(&deck);
            if flags.json {
                Ok(json!({
                    "valid": true,
                    "slides": deck.slides.len(),
                    "warnings": issues,
                })
                .to_string())
            } else if issues.is_empty() {
                Ok(format!("VALID ({} slides, 0 warnings)", deck.slides.len()))
            } else {
                Ok(format!(
                    "VALID ({} slides, {} warning(s)):\n{}",
                    deck.slides.len(),
                    issues.len(),
                    issues.join("\n")
                ))
            }
        }
        other => Err(format!("Unsupported command `{other}`")),
    }
}

fn collect_deck_issues(deck: &SlideDeck) -> Vec<String> {
    let mut issues = Vec::new();
    for (i, slide) in deck.slides.iter().enumerate() {
        if slide.title.trim().is_empty() && slide.elements.iter().all(|e| e.text.trim().is_empty()) {
            issues.push(format!("/slide[{}]: empty slide (no title or text)", i + 1));
        }
        for (j, el) in slide.elements.iter().enumerate() {
            if el.x < -0.05 || el.y < -0.05 || el.x + el.w > 1.05 || el.y + el.h > 1.05 {
                issues.push(format!(
                    "/slide[{}]/shape[{}]: extends outside slide bounds (x={:.2}, y={:.2}, w={:.2}, h={:.2})",
                    i + 1,
                    j + 1,
                    el.x,
                    el.y,
                    el.w,
                    el.h
                ));
            }
        }
    }
    issues
}

pub fn format_outline(deck: &SlideDeck) -> String {
    if deck.slides.is_empty() {
        return "Empty presentation (0 slides)".into();
    }
    let mut lines = Vec::new();
    for (i, s) in deck.slides.iter().enumerate() {
        lines.push(format!("Slide {}: {}", i + 1, s.title));
        for (j, el) in s.elements.iter().enumerate() {
            let preview: String = el.text.replace('\n', " ").chars().take(60).collect();
            lines.push(format!(
                "  Shape {} [{}]: {}",
                j + 1,
                el.kind.label(),
                preview
            ));
        }
        if !s.notes.trim().is_empty() {
            let np: String = s.notes.replace('\n', " ").chars().take(60).collect();
            lines.push(format!("  Notes: {np}"));
        }
    }
    lines.join("\n")
}

fn format_get_output(deck: &SlideDeck, path: SlidePath, as_json: bool) -> Result<String, String> {
    match path {
        SlidePath::Root => {
            if as_json {
                let slides: Vec<Value> = deck
                    .slides
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        json!({
                            "path": format!("/slide[{}]", i + 1),
                            "title": s.title,
                            "layout": s.layout.label(),
                            "shapes": s.elements.len(),
                            "has_notes": !s.notes.trim().is_empty(),
                        })
                    })
                    .collect();
                Ok(json!({
                    "path": "/",
                    "title": deck.title,
                    "slide_count": deck.slides.len(),
                    "slides": slides
                })
                .to_string())
            } else {
                Ok(format_outline(deck))
            }
        }
        SlidePath::Slide(idx) => {
            let s = deck
                .slides
                .get(idx)
                .ok_or_else(|| format!("Slide {} not found (deck has {})", idx + 1, deck.slides.len()))?;
            if as_json {
                Ok(json!({
                    "path": format!("/slide[{}]", idx + 1),
                    "title": s.title,
                    "subtitle": s.subtitle,
                    "bullets": s.bullets,
                    "notes": s.notes,
                    "background": s.bg_hex,
                    "accent": s.accent_hex,
                    "elements": s.elements.iter().enumerate().map(|(j, el)| json!({
                        "path": format!("/slide[{}]/shape[{}]", idx + 1, j + 1),
                        "kind": el.kind.label(),
                        "text": el.text,
                        "x": el.x,
                        "y": el.y,
                        "w": el.w,
                        "h": el.h,
                        "font_size": el.font_size,
                        "fill": el.fill_hex,
                        "color": el.text_color_hex,
                    })).collect::<Vec<_>>()
                })
                .to_string())
            } else {
                let mut out = format!("/slide[{}] (slide) \"{}\" bg={}", idx + 1, s.title, s.bg_hex);
                for (j, el) in s.elements.iter().enumerate() {
                    out.push_str(&format!(
                        "\n  /slide[{}]/shape[{}] ({}) \"{}\"",
                        idx + 1,
                        j + 1,
                        el.kind.label(),
                        el.text.replace('\n', " ")
                    ));
                }
                Ok(out)
            }
        }
        SlidePath::Shape(sidx, eidx) => {
            let s = deck
                .slides
                .get(sidx)
                .ok_or_else(|| format!("Slide {} not found", sidx + 1))?;
            let el = s
                .elements
                .get(eidx)
                .ok_or_else(|| format!("Shape {} not found on slide {}", eidx + 1, sidx + 1))?;
            if as_json {
                Ok(json!({
                    "tag": "shape",
                    "path": format!("/slide[{}]/shape[{}]", sidx + 1, eidx + 1),
                    "attributes": {
                        "kind": el.kind.label(),
                        "text": el.text,
                        "x": el.x,
                        "y": el.y,
                        "w": el.w,
                        "h": el.h,
                        "font_size": el.font_size,
                        "bold": el.bold,
                        "italic": el.italic,
                        "fill": el.fill_hex,
                        "color": el.text_color_hex,
                    }
                })
                .to_string())
            } else {
                Ok(format!(
                    "/slide[{}]/shape[{}] ({}) \"{}\"",
                    sidx + 1,
                    eidx + 1,
                    el.kind.label(),
                    el.text
                ))
            }
        }
        SlidePath::Notes(sidx) => {
            let s = deck
                .slides
                .get(sidx)
                .ok_or_else(|| format!("Slide {} not found", sidx + 1))?;
            if as_json {
                Ok(json!({
                    "path": format!("/slide[{}]/notes", sidx + 1),
                    "text": s.notes,
                })
                .to_string())
            } else {
                Ok(s.notes.clone())
            }
        }
    }
}

fn apply_add_to_deck(
    deck: &mut SlideDeck,
    raw_path: &str,
    elem_type: Option<&str>,
    props: &BTreeMap<String, String>,
) -> Result<String, String> {
    let target = parse_slide_path(raw_path)?;
    let ty = elem_type.unwrap_or("shape").to_ascii_lowercase();
    match (target, ty.as_str()) {
        (SlidePath::Root, "slide") | (_, "slide") => {
            let layout = props
                .get("layout")
                .map(|s| parse_layout(s))
                .unwrap_or(SlideLayout::TitleAndContent);
            let title = props.get("title").cloned().unwrap_or_else(|| "New Slide".into());
            let idx = deck.add_slide(layout, title);
            if let Some(slide) = deck.slides.get_mut(idx) {
                apply_slide_props(slide, props);
            }
            Ok(format!("Added /slide[{}]", idx + 1))
        }
        (SlidePath::Slide(sidx), "notes") => {
            let slide = deck
                .slides
                .get_mut(sidx)
                .ok_or_else(|| format!("Slide {} not found", sidx + 1))?;
            slide.notes = props.get("text").cloned().unwrap_or_default();
            Ok(format!("Updated /slide[{}]/notes", sidx + 1))
        }
        (SlidePath::Slide(sidx), shape_ty) => {
            let slide = deck
                .slides
                .get_mut(sidx)
                .ok_or_else(|| format!("Slide {} not found", sidx + 1))?;
            let kind = props
                .get("shape")
                .map(|s| parse_shape_kind(s))
                .unwrap_or_else(|| parse_shape_kind(shape_ty));
            let next_id = slide.elements.iter().map(|e| e.id).max().unwrap_or(0) + 1;
            let mut el = SlideElement::new(next_id, kind, 0.08, 0.28, 0.42, 0.16, "");
            apply_element_props(&mut el, props);
            slide.elements.push(el);
            Ok(format!("Added /slide[{}]/shape[{}]", sidx + 1, slide.elements.len()))
        }
        _ => Err(format!("Cannot add `{ty}` at `{raw_path}`")),
    }
}

fn apply_set_to_deck(
    deck: &mut SlideDeck,
    raw_path: &str,
    props: &BTreeMap<String, String>,
) -> Result<String, String> {
    match parse_slide_path(raw_path)? {
        SlidePath::Root => {
            if let Some(t) = props.get("title") {
                deck.title = t.clone();
            }
            Ok("Updated /".into())
        }
        SlidePath::Slide(sidx) => {
            let slide = deck
                .slides
                .get_mut(sidx)
                .ok_or_else(|| format!("Slide {} not found", sidx + 1))?;
            apply_slide_props(slide, props);
            Ok(format!("Updated /slide[{}]", sidx + 1))
        }
        SlidePath::Notes(sidx) => {
            let slide = deck
                .slides
                .get_mut(sidx)
                .ok_or_else(|| format!("Slide {} not found", sidx + 1))?;
            if let Some(t) = props.get("text") {
                slide.notes = t.clone();
            }
            Ok(format!("Updated /slide[{}]/notes", sidx + 1))
        }
        SlidePath::Shape(sidx, eidx) => {
            let slide = deck
                .slides
                .get_mut(sidx)
                .ok_or_else(|| format!("Slide {} not found", sidx + 1))?;
            let el = slide
                .elements
                .get_mut(eidx)
                .ok_or_else(|| format!("Shape {} not found on slide {}", eidx + 1, sidx + 1))?;
            apply_element_props(el, props);
            Ok(format!("Updated /slide[{}]/shape[{}]", sidx + 1, eidx + 1))
        }
    }
}

fn apply_rm_to_deck(deck: &mut SlideDeck, raw_path: &str) -> Result<String, String> {
    match parse_slide_path(raw_path)? {
        SlidePath::Slide(sidx) => {
            if sidx >= deck.slides.len() {
                return Err(format!("Slide {} not found", sidx + 1));
            }
            deck.slides.remove(sidx);
            if deck.active_slide >= deck.slides.len() {
                deck.active_slide = deck.slides.len().saturating_sub(1);
            }
            Ok(format!("Removed /slide[{}]", sidx + 1))
        }
        SlidePath::Shape(sidx, eidx) => {
            let slide = deck
                .slides
                .get_mut(sidx)
                .ok_or_else(|| format!("Slide {} not found", sidx + 1))?;
            if eidx >= slide.elements.len() {
                return Err(format!("Shape {} not found on slide {}", eidx + 1, sidx + 1));
            }
            slide.elements.remove(eidx);
            Ok(format!("Removed /slide[{}]/shape[{}]", sidx + 1, eidx + 1))
        }
        SlidePath::Notes(sidx) => {
            let slide = deck
                .slides
                .get_mut(sidx)
                .ok_or_else(|| format!("Slide {} not found", sidx + 1))?;
            slide.notes.clear();
            Ok(format!("Cleared /slide[{}]/notes", sidx + 1))
        }
        SlidePath::Root => Err("Cannot remove presentation root `/`".into()),
    }
}

fn apply_slide_props(slide: &mut Slide, props: &BTreeMap<String, String>) {
    if let Some(v) = props.get("title") {
        slide.title = v.clone();
    }
    if let Some(v) = props.get("subtitle") {
        slide.subtitle = v.clone();
    }
    if let Some(v) = props.get("notes") {
        slide.notes = v.clone();
    }
    if let Some(v) = props.get("background").or_else(|| props.get("bg")) {
        slide.bg_hex = normalize_hex(v);
    }
    if let Some(v) = props.get("accent") {
        slide.accent_hex = normalize_hex(v);
    }
    if let Some(v) = props.get("hidden") {
        slide.hidden = parse_bool(v);
    }
    if let Some(v) = props.get("transition") {
        slide.transition = parse_transition(v);
    }
    if let Some(v) = props.get("bullets") {
        slide.bullets = v.split('|').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    }
}

fn apply_element_props(el: &mut SlideElement, props: &BTreeMap<String, String>) {
    if let Some(v) = props.get("text") {
        el.text = v.clone();
    }
    if let Some(v) = props.get("x")
        && let Some(n) = parse_norm_coord(v, true)
    {
        el.x = n;
    }
    if let Some(v) = props.get("y")
        && let Some(n) = parse_norm_coord(v, false)
    {
        el.y = n;
    }
    if let Some(v) = props.get("w").or_else(|| props.get("width"))
        && let Some(n) = parse_norm_coord(v, true)
    {
        el.w = n.max(0.02);
    }
    if let Some(v) = props.get("h").or_else(|| props.get("height"))
        && let Some(n) = parse_norm_coord(v, false)
    {
        el.h = n.max(0.02);
    }
    if let Some(v) = props.get("fill") {
        el.fill_hex = if v.eq_ignore_ascii_case("none") {
            None
        } else {
            Some(normalize_hex(v))
        };
    }
    if let Some(v) = props.get("color").or_else(|| props.get("textcolor")) {
        el.text_color_hex = Some(normalize_hex(v));
    }
    if let Some(v) = props.get("size").or_else(|| props.get("fontsize"))
        && let Ok(sz) = v.trim_end_matches("pt").trim().parse::<f32>()
    {
        el.font_size = sz.clamp(6.0, 144.0);
    }
    if let Some(v) = props.get("bold") {
        el.bold = parse_bool(v);
    }
    if let Some(v) = props.get("italic") {
        el.italic = parse_bool(v);
    }
    if let Some(v) = props.get("underline") {
        el.underline = parse_bool(v);
    }
    if let Some(v) = props.get("align") {
        el.align = match v.to_ascii_lowercase().as_str() {
            "center" | "c" => TextAlign::Center,
            "right" | "r" => TextAlign::Right,
            _ => TextAlign::Left,
        };
    }
    if let Some(v) = props.get("animation") {
        el.animation = parse_animation(v);
    }
}

fn normalize_hex(raw: &str) -> String {
    let t = raw.trim().trim_start_matches('#');
    if t.len() == 6 && t.chars().all(|c| c.is_ascii_hexdigit()) {
        format!("#{}", t.to_ascii_uppercase())
    } else {
        raw.trim().to_string()
    }
}

fn parse_bool(raw: &str) -> bool {
    matches!(raw.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}

/// Convert OfficeCLI measurements (`cm`, `in`, `pt`, `emu`, `%`, or raw `0..1`)
/// to Bharat Slides normalized coordinates (`0.0..=1.0`).
fn parse_norm_coord(raw: &str, horizontal: bool) -> Option<f32> {
    let s = raw.trim().to_ascii_lowercase();
    let max_cm = if horizontal { SLIDE_W_CM } else { SLIDE_H_CM };
    let max_in = if horizontal { SLIDE_W_IN } else { SLIDE_H_IN };
    let max_emu = if horizontal { SLIDE_W_EMU } else { SLIDE_H_EMU };
    if let Some(v) = s.strip_suffix("cm") {
        return v.trim().parse::<f32>().ok().map(|n| (n / max_cm).clamp(-0.5, 1.5));
    }
    if let Some(v) = s.strip_suffix("in") {
        return v.trim().parse::<f32>().ok().map(|n| (n / max_in).clamp(-0.5, 1.5));
    }
    if let Some(v) = s.strip_suffix("pt") {
        return v.trim().parse::<f32>().ok().map(|n| (n / (max_in * 72.0)).clamp(-0.5, 1.5));
    }
    if let Some(v) = s.strip_suffix("emu") {
        return v.trim().parse::<f32>().ok().map(|n| (n / max_emu).clamp(-0.5, 1.5));
    }
    if let Some(v) = s.strip_suffix('%') {
        return v.trim().parse::<f32>().ok().map(|n| (n / 100.0).clamp(-0.5, 1.5));
    }
    let n = s.parse::<f32>().ok()?;
    if n > 1000.0 {
        Some((n / max_emu).clamp(-0.5, 1.5))
    } else if n > 1.5 {
        Some((n / max_cm).clamp(-0.5, 1.5))
    } else {
        Some(n.clamp(-0.5, 1.5))
    }
}

fn parse_layout(s: &str) -> SlideLayout {
    match s.to_ascii_lowercase().replace([' ', '_', '-'], "").as_str() {
        "title" | "titleslide" => SlideLayout::Title,
        "section" | "sectionheader" => SlideLayout::SectionHeader,
        "twocontent" | "two" => SlideLayout::TwoContent,
        "comparison" => SlideLayout::Comparison,
        "titleonly" => SlideLayout::TitleOnly,
        "blank" => SlideLayout::Blank,
        _ => SlideLayout::TitleAndContent,
    }
}

fn parse_shape_kind(s: &str) -> ShapeKind {
    match s.to_ascii_lowercase().replace([' ', '_', '-'], "").as_str() {
        "rect" | "rectangle" => ShapeKind::Rect,
        "roundrect" | "roundedrect" => ShapeKind::RoundedRect,
        "ellipse" | "oval" | "circle" => ShapeKind::Ellipse,
        "triangle" => ShapeKind::Triangle,
        "diamond" => ShapeKind::Diamond,
        "rightarrow" | "arrow" => ShapeKind::RightArrow,
        "leftarrow" => ShapeKind::LeftArrow,
        "callout" => ShapeKind::Callout,
        "star" => ShapeKind::Star,
        "line" => ShapeKind::Line,
        "connector" => ShapeKind::Connector,
        _ => ShapeKind::TextBox,
    }
}

fn parse_transition(s: &str) -> TransitionKind {
    match s.to_ascii_lowercase().as_str() {
        "cut" => TransitionKind::Cut,
        "fade" => TransitionKind::Fade,
        "push" => TransitionKind::Push,
        "wipe" => TransitionKind::Wipe,
        "split" => TransitionKind::Split,
        "reveal" => TransitionKind::Reveal,
        "morph" => TransitionKind::Morph,
        _ => TransitionKind::None,
    }
}

fn parse_animation(s: &str) -> AnimationKind {
    match s.to_ascii_lowercase().replace([' ', '_', '-'], "").as_str() {
        "fadein" | "fade" => AnimationKind::FadeIn,
        "flyin" | "fly" => AnimationKind::FlyIn,
        "zoomin" | "zoom" => AnimationKind::ZoomIn,
        "wipein" | "wipe" => AnimationKind::WipeIn,
        "pulse" => AnimationKind::Pulse,
        "spin" => AnimationKind::Spin,
        "bounce" => AnimationKind::Bounce,
        "fadeout" => AnimationKind::FadeOut,
        _ => AnimationKind::None,
    }
}

// ---------------------------------------------------------------------------
// In-App Gemini Slides Agent (live deck reload via OfficeCLI commands)
// ---------------------------------------------------------------------------

/// Output of a completed Gemini Slides Agent run.
pub struct SlidesAgentOutput {
    pub summary: String,
    pub engine: String,
    pub applied_logs: Vec<String>,
    pub updated_deck: SlideDeck,
}

#[derive(Deserialize)]
struct AgentPlan {
    #[serde(default)]
    summary: String,
    #[serde(default)]
    commands: Vec<Vec<String>>,
}

/// Persistent state for the in-app **Slides AI Agent (OfficeCLI)** drawer.
pub struct SlidesAgentState {
    pub open: bool,
    pub prompt: String,
    pub direct_cmd: String,
    pub logs: Vec<String>,
    pub status: OfficeCliStatus,
    pub inflight: Option<mpsc::Receiver<Result<SlidesAgentOutput, String>>>,
}

impl Default for SlidesAgentState {
    fn default() -> Self {
        Self {
            open: false,
            prompt: String::new(),
            direct_cmd: "add / --type slide --prop title=\"AI Summary\" --prop background=1A1A2E"
                .into(),
            logs: Vec::new(),
            status: OfficeCliStatus::probe(),
            inflight: None,
        }
    }
}

impl SlidesAgentState {
    /// Launch a background AI agent turn against a snapshot of `deck`.
    pub fn run_prompt(
        &mut self,
        ctx: &egui::Context,
        deck: SlideDeck,
        api_key: String,
        model: String,
        user_prompt: String,
    ) {
        if self.inflight.is_some() || user_prompt.trim().is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.inflight = Some(rx);
        let repaint = ctx.clone();
        thread::spawn(move || {
            let res = run_gemini_slides_agent(&deck, &api_key, &model, &user_prompt);
            let _ = tx.send(res);
            repaint.request_repaint();
        });
    }

    /// Run a single manual OfficeCLI command directly on `deck` in the background.
    pub fn run_direct_command(&mut self, ctx: &egui::Context, deck: SlideDeck, cmd_line: String) {
        if self.inflight.is_some() || cmd_line.trim().is_empty() {
            return;
        }
        let toks = split_command_line(cmd_line.trim());
        if toks.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.inflight = Some(rx);
        let repaint = ctx.clone();
        thread::spawn(move || {
            let res = apply_commands_via_temp_pptx(&deck, &[toks], "Ran OfficeCLI command");
            let _ = tx.send(res);
            repaint.request_repaint();
        });
    }

    pub fn poll(&mut self) -> Option<Result<SlidesAgentOutput, String>> {
        let rx = self.inflight.as_ref()?;
        match rx.try_recv() {
            Ok(res) => {
                self.inflight = None;
                Some(res)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.inflight = None;
                Some(Err("Slides AI agent worker stopped unexpectedly.".into()))
            }
        }
    }
}

fn temp_pptx_path() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("bharat-officecli-{}-{nanos}.pptx", std::process::id()))
}

fn apply_commands_via_temp_pptx(
    deck: &SlideDeck,
    commands: &[Vec<String>],
    summary: &str,
) -> Result<SlidesAgentOutput, String> {
    let tmp = temp_pptx_path();
    write_pptx(deck, &tmp).map_err(|e| format!("Failed exporting temp PPTX: {e}"))?;

    let mut applied_logs = Vec::new();
    let mut engine_used = String::new();
    let target = tmp.to_string_lossy().to_string();

    let exec_result = (|| -> Result<(), String> {
        for raw in commands {
            if raw.is_empty() {
                continue;
            }
            let verb = raw[0].to_ascii_lowercase();
            // Inject the temp deck path right after the verb if not already present.
            let mut full = Vec::with_capacity(raw.len() + 1);
            full.push(raw[0].clone());
            let has_pptx_arg = raw.get(1).is_some_and(|s| s.to_ascii_lowercase().ends_with(".pptx"));
            if !has_pptx_arg {
                full.push(target.clone());
                full.extend_from_slice(&raw[1..]);
            } else {
                full.push(target.clone());
                full.extend_from_slice(&raw[2..]);
            }
            if !matches!(verb.as_str(), "add" | "set" | "rm" | "remove" | "get" | "view" | "validate" | "batch") {
                return Err(format!("Blocked disallowed command verb `{verb}`"));
            }
            let res = execute_officecli(&full);
            engine_used = res.engine.clone();
            if !res.ok {
                return Err(format!("`{}` failed: {}", raw.join(" "), res.output));
            }
            applied_logs.push(format!("✓ {} — {}", raw.join(" "), res.output.lines().next().unwrap_or("ok")));
        }
        Ok(())
    })();

    let updated = if exec_result.is_ok() {
        read_pptx(&tmp).map_err(|e| format!("Reloading edited PPTX failed: {e}"))
    } else {
        Err(exec_result.err().unwrap_or_default())
    };
    let _ = fs::remove_file(&tmp);

    Ok(SlidesAgentOutput {
        summary: summary.to_string(),
        engine: if engine_used.is_empty() {
            OfficeCliStatus::probe().label()
        } else {
            engine_used
        },
        applied_logs,
        updated_deck: updated?,
    })
}

fn parse_agent_plan(raw_reply: &str) -> Result<AgentPlan, String> {
    let trimmed = raw_reply.trim();
    let json_slice = if let Some(start) = trimmed.find("```json") {
        let rest = &trimmed[start + 7..];
        rest.split("```").next().unwrap_or(rest).trim()
    } else if let Some(start) = trimmed.find("```") {
        let rest = &trimmed[start + 3..];
        rest.split("```").next().unwrap_or(rest).trim()
    } else if let (Some(s), Some(e)) = (trimmed.find('{'), trimmed.rfind('}')) {
        &trimmed[s..=e]
    } else {
        trimmed
    };
    serde_json::from_str::<AgentPlan>(json_slice)
        .map_err(|e| format!("AI returned invalid OfficeCLI plan JSON: {e}"))
}

fn run_gemini_slides_agent(
    deck: &SlideDeck,
    api_key: &str,
    model: &str,
    user_prompt: &str,
) -> Result<SlidesAgentOutput, String> {
    let outline = format_outline(deck);
    let system_prompt = format!(
        "You are an AI presentation agent inside Bharat Slides powered by OfficeCLI.\n\
         Respond with ONLY valid JSON matching:\n\
         {{\"summary\":\"short explanation\",\"commands\":[[\"add\",\"/\",\"--type\",\"slide\",\"--prop\",\"title=...\"]]}}\n\n\
         Allowed command verbs: add, set, rm, get, view, validate.\n\
         DO NOT include the .pptx filename — Bharat Slides injects it automatically right after the verb.\n\
         1-based paths: `/`, `/slide[1]`, `/slide[1]/shape[1]`, `/slide[1]/notes`.\n\
         Useful slide props: title=..., subtitle=..., background=RRGGBB, accent=RRGGBB, notes=..., transition=fade|push|wipe|morph.\n\
         Useful shape props (cm on 33.867x19.05cm slide): text=..., x=2cm, y=5cm, w=28cm, h=3cm, size=24, fill=RRGGBB, color=RRGGBB, bold=true, align=left|center|right.\n\n\
         CURRENT DECK OUTLINE:\n{outline}\n\n\
         USER REQUEST:\n{user_prompt}"
    );

    let model_id = if model.trim().is_empty() {
        "gemini-2.5-flash"
    } else {
        model.trim()
    };
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model_id}:generateContent"
    );
    let body = json!({
        "contents": [{ "role": "user", "parts": [{ "text": system_prompt }] }],
        "generationConfig": { "responseMimeType": "application/json" }
    });
    let payload = serde_json::to_vec(&body).map_err(|e| format!("Serialize error: {e}"))?;
    let cfg = ureq::config::Config::builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .build();
    let agent = ureq::Agent::new_with_config(cfg);
    let mut resp = agent
        .post(&url)
        .header("Content-Type", "application/json")
        .header("x-goog-api-key", api_key)
        .send(payload.as_slice())
        .map_err(|e| format!("Network error contacting Gemini: {e}"))?;
    let status = resp.status().as_u16();
    let raw = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Read error: {e}"))?;
    let parsed: Value = serde_json::from_str(&raw)
        .map_err(|_| format!("Gemini returned non-JSON (HTTP {status})"))?;
    if status >= 400 {
        let msg = parsed
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("API error");
        return Err(format!("HTTP {status}: {msg}"));
    }
    let text = parsed
        .pointer("/candidates/0/content/parts/0/text")
        .and_then(Value::as_str)
        .unwrap_or("");
    let plan = parse_agent_plan(text)?;
    if plan.commands.is_empty() {
        return Err("AI returned an empty OfficeCLI command plan.".into());
    }
    let summary = if plan.summary.trim().is_empty() {
        format!("Executed {} OfficeCLI command(s)", plan.commands.len())
    } else {
        plan.summary
    };
    apply_commands_via_temp_pptx(deck, &plan.commands, &summary)
}

/// Render the docked **OfficeCLI + Gemini AI Slides Agent** drawer inside Bharat Slides.
pub fn show_slides_agent_drawer(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    pal: &bharat_design::Palette,
    state: &mut SlidesAgentState,
    deck: &SlideDeck,
    api_key: Option<String>,
    model: &str,
) -> Option<String> {
    let mut status_msg = None;
    let busy = state.inflight.is_some();

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("OfficeCLI AI Agent").strong().size(13.5).color(pal.ink));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("✕").clicked() {
                state.open = false;
            }
        });
    });
    ui.label(
        egui::RichText::new(format!("Engine: {}", state.status.label()))
            .size(10.5)
            .color(pal.accent),
    );
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);

    // Quick AI prompt presets
    ui.label(egui::RichText::new("Ask AI to create or edit slides").size(11.0).strong().color(pal.ink));
    ui.horizontal_wrapped(|ui| {
        for (label, prompt) in [
            ("Roadmap (3 slides)", "Add 3 clean slides covering Phase 1 Discovery, Phase 2 Build, and Phase 3 Launch with concise bullet shapes and speaker notes."),
            ("KPI Summary", "Add an executive KPI summary slide with 3 highlighted metric cards and speaker notes."),
            ("Polish Notes", "Add concise presenter speaker notes to every slide that lacks notes."),
        ] {
            if ui.small_button(label).clicked() && !busy {
                state.prompt = prompt.into();
            }
        }
    });
    ui.add(
        egui::TextEdit::multiline(&mut state.prompt)
            .desired_rows(3)
            .desired_width(f32::INFINITY)
            .hint_text("e.g. Create a 4-slide pitch deck for Bharat AI with navy backgrounds…"),
    );
    ui.horizontal(|ui| {
        let can_send = !busy && !state.prompt.trim().is_empty() && api_key.is_some();
        if ui.add_enabled(can_send, egui::Button::new("Run with Gemini")).clicked() {
            if let Some(key) = api_key.clone() {
                let p = state.prompt.clone();
                state.run_prompt(ctx, deck.clone(), key, model.to_string(), p);
                status_msg = Some("Running OfficeCLI AI Slides Agent…".into());
            }
        }
        if busy {
            ui.spinner();
            ui.label(egui::RichText::new("Editing deck…").size(10.5).color(pal.ink_muted));
        }
    });
    if api_key.is_none() {
        ui.label(
            egui::RichText::new("Tip: Set GEMINI_API_KEY (or save a key in Writer Gemini settings) for natural-language prompts.")
                .size(10.0)
                .color(pal.ink_muted),
        );
    }

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);
    ui.label(egui::RichText::new("Direct OfficeCLI Command").size(11.0).strong().color(pal.ink));
    ui.add(
        egui::TextEdit::singleline(&mut state.direct_cmd)
            .desired_width(f32::INFINITY)
            .hint_text("add / --type slide --prop title=\"Hello\""),
    );
    if ui.add_enabled(!busy, egui::Button::new("Execute on Open Deck")).clicked() {
        let cmd = state.direct_cmd.clone();
        state.run_direct_command(ctx, deck.clone(), cmd);
        status_msg = Some("Executing OfficeCLI command…".into());
    }

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(4.0);
    ui.label(egui::RichText::new("Execution Log").size(11.0).strong().color(pal.ink));
    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
        if state.logs.is_empty() {
            ui.label(egui::RichText::new("No OfficeCLI edits run yet.").size(10.5).color(pal.ink_muted));
        } else {
            for line in state.logs.iter().rev().take(40) {
                ui.label(egui::RichText::new(line).size(10.0).color(pal.ink));
            }
        }
    });
    status_msg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_officecli_crud_batch_view_validate_round_trip() {
        let tmp = temp_pptx_path();
        let file = tmp.to_string_lossy().to_string();

        let mk = |parts: &[&str]| parts.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();

        let r = execute_native_pptx_cli(&mk(&["create", &file]));
        assert!(r.ok, "create failed: {}", r.output);

        let r = execute_native_pptx_cli(&mk(&[
            "set", &file, "/slide[1]", "--prop", "title=Q4 Review", "--prop", "background=1A1A2E",
        ]));
        assert!(r.ok, "set slide failed: {}", r.output);

        let r = execute_native_pptx_cli(&mk(&[
            "add", &file, "/slide[1]", "--type", "shape", "--prop", "text=Revenue +25%", "--prop", "x=2cm", "--prop", "y=5cm", "--prop", "size=24", "--prop", "color=FFFFFF",
        ]));
        assert!(r.ok, "add shape failed: {}", r.output);
        let added_shape_path = r.output.strip_prefix("Added ").expect("add shape path").trim().to_string();

        let r = execute_native_pptx_cli(&mk(&[
            "set", &file, "/slide[1]/notes", "--prop", "text=Highlight India growth",
        ]));
        assert!(r.ok, "set notes failed: {}", r.output);

        let r = execute_native_pptx_cli(&mk(&["get", &file, &added_shape_path, "--json"]));
        assert!(r.ok && r.output.contains("Revenue +25%"), "get shape failed: {}", r.output);

        let r = execute_native_pptx_cli(&mk(&[
            "batch", &file, "--commands",
            "add / --type slide --prop title=\"Roadmap\"\nadd /slide[2] --type shape --prop text=\"Phase 1\"\nset /slide[2] --prop accent=138808",
        ]));
        assert!(r.ok && r.output.contains("Applied 3"), "batch failed: {}", r.output);

        let r = execute_native_pptx_cli(&mk(&["view", &file, "outline"]));
        assert!(r.ok && r.output.contains("Q4 Review") && r.output.contains("Roadmap"), "outline failed: {}", r.output);

        let r = execute_native_pptx_cli(&mk(&["validate", &file, "--json"]));
        assert!(r.ok && r.output.contains("\"valid\":true"), "validate failed: {}", r.output);

        let r = execute_native_pptx_cli(&mk(&["rm", &file, "/slide[2]"]));
        assert!(r.ok, "rm failed: {}", r.output);

        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn parses_agent_plan_from_markdown_fence() {
        let raw = "```json\n{\"summary\":\"Add title slide\",\"commands\":[[\"add\",\"/\",\"--type\",\"slide\",\"--prop\",\"title=Hi\"]]}\n```";
        let plan = parse_agent_plan(raw).expect("valid plan");
        assert_eq!(plan.summary, "Add title slide");
        assert_eq!(plan.commands.len(), 1);
    }

    #[test]
    fn detects_installed_officecli_or_reports_fallback() {
        let st = OfficeCliStatus::probe();
        assert!(!st.label().is_empty());
    }
}
