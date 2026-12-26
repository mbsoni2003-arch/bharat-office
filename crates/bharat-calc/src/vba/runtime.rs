//! **Tier 2 — Sandboxed Pure-Rust VBA-Lite Runtime** wired directly to `bharat-calc::Workbook`.
//!
//! Supports everyday Excel VBA macros & custom UDFs offline on Windows, macOS, and Linux
//! with zero LibreOffice dependency and a hard iteration cap (safe against infinite loops,
//! zero filesystem/shell/network access).

use std::collections::HashMap;

use crate::formula::eval_workbook_cell;
use crate::sheet::{CellFormat, MergeRange, Workbook, parse_cell_ref};

use super::VbaModule;

const MAX_STEPS: usize = 250_000;

#[derive(Clone, Debug, PartialEq)]
enum Val {
    Num(f64),
    Str(String),
    Bool(bool),
    Empty,
}

impl Val {
    fn as_f64(&self) -> f64 {
        match self {
            Val::Num(n) => *n,
            Val::Str(s) => s.trim().replace([',', '₹', '$'], "").parse::<f64>().unwrap_or(0.0),
            Val::Bool(b) => if *b { 1.0 } else { 0.0 },
            Val::Empty => 0.0,
        }
    }

    fn as_string(&self) -> String {
        match self {
            Val::Num(n) => {
                if n.fract().abs() < 1e-9 && n.abs() < 1e12 {
                    format!("{n:.0}")
                } else {
                    format!("{n}")
                }
            }
            Val::Str(s) => s.clone(),
            Val::Bool(b) => if *b { "TRUE".into() } else { "FALSE".into() },
            Val::Empty => String::new(),
        }
    }

    fn as_bool(&self) -> bool {
        match self {
            Val::Bool(b) => *b,
            Val::Num(n) => *n != 0.0,
            Val::Str(s) => !s.is_empty() && !s.eq_ignore_ascii_case("false") && s != "0",
            Val::Empty => false,
        }
    }
}

#[derive(Clone, Debug)]
struct Proc {
    name: String,
    is_func: bool,
    params: Vec<String>,
    body: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct VbaRunResult {
    pub messages: Vec<String>,
    pub return_value: Option<String>,
    pub steps_executed: usize,
    pub errors: Vec<String>,
}

/// List all `Sub` procedures declared across `modules` (for `Alt+F8` Macros dialog).
pub fn list_vba_subs(modules: &[VbaModule]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for m in modules {
        for p in parse_procs(&m.code) {
            if !p.is_func {
                out.push((m.name.clone(), p.name));
            }
        }
    }
    out
}

/// Execute a named VBA `Sub` against `workbook` using the sandboxed pure-Rust engine.
pub fn run_vba_macro(
    workbook: &mut Workbook,
    modules: &[VbaModule],
    sub_name: &str,
    selection: MergeRange,
) -> Result<VbaRunResult, String> {
    let procs: Vec<Proc> = modules.iter().flat_map(|m| parse_procs(&m.code)).collect();
    let proc = procs
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(sub_name))
        .ok_or_else(|| format!("Macro `{sub_name}` not found"))?
        .clone();

    let mut ctx = ExecCtx {
        wb: workbook,
        procs: &procs,
        vars: HashMap::new(),
        selection,
        messages: Vec::new(),
        errors: Vec::new(),
        steps: 0,
        on_error_resume: false,
        exit_proc: false,
        exit_for: false,
        exit_do: false,
    };
    ctx.exec_block(&proc.body)?;
    Ok(VbaRunResult {
        messages: ctx.messages,
        return_value: ctx.vars.get(&proc.name.to_lowercase()).map(Val::as_string),
        steps_executed: ctx.steps,
        errors: ctx.errors,
    })
}

/// Evaluate a custom VBA `Function` UDF directly (e.g. `GstAmount(50000, 18) -> 9000.0`).
pub fn eval_vba_udf(
    workbook: &mut Workbook,
    modules: &[VbaModule],
    fn_name: &str,
    args: &[f64],
) -> Result<f64, String> {
    let procs: Vec<Proc> = modules.iter().flat_map(|m| parse_procs(&m.code)).collect();
    let proc = procs
        .iter()
        .find(|p| p.is_func && p.name.eq_ignore_ascii_case(fn_name))
        .ok_or_else(|| format!("VBA Function `{fn_name}` not found"))?
        .clone();

    let mut vars = HashMap::new();
    for (i, param) in proc.params.iter().enumerate() {
        let v = args.get(i).copied().map(Val::Num).unwrap_or(Val::Empty);
        vars.insert(param.to_lowercase(), v);
    }
    let mut ctx = ExecCtx {
        wb: workbook,
        procs: &procs,
        vars,
        selection: ((0, 0), (0, 0)),
        messages: Vec::new(),
        errors: Vec::new(),
        steps: 0,
        on_error_resume: false,
        exit_proc: false,
        exit_for: false,
        exit_do: false,
    };
    ctx.exec_block(&proc.body)?;
    Ok(ctx
        .vars
        .get(&proc.name.to_lowercase())
        .map(Val::as_f64)
        .unwrap_or(0.0))
}

fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    for (i, ch) in line.char_indices() {
        if ch == '"' {
            in_str = !in_str;
        } else if ch == '\'' && !in_str {
            return &line[..i];
        }
    }
    line
}

fn parse_procs(code: &str) -> Vec<Proc> {
    let mut out = Vec::new();
    let mut cur: Option<Proc> = None;
    for raw in code.lines() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_lowercase();
        if lower.starts_with("rem ") || lower.starts_with("option ") || lower.starts_with("attribute ") {
            continue;
        }
        if cur.is_none() {
            let trimmed = line
                .strip_prefix("Public ")
                .or_else(|| line.strip_prefix("Private "))
                .unwrap_or(line)
                .trim();
            let tl = trimmed.to_lowercase();
            if let Some(rest) = tl.strip_prefix("sub ").map(|_| &trimmed[4..]) {
                let (name, params) = parse_sig(rest);
                cur = Some(Proc { name, is_func: false, params, body: Vec::new() });
                continue;
            }
            if let Some(rest) = tl.strip_prefix("function ").map(|_| &trimmed[9..]) {
                let (name, params) = parse_sig(rest);
                cur = Some(Proc { name, is_func: true, params, body: Vec::new() });
                continue;
            }
        } else if lower == "end sub" || lower == "end function" {
            if let Some(p) = cur.take() {
                out.push(p);
            }
        } else if let Some(p) = cur.as_mut() {
            p.body.push(line.to_string());
        }
    }
    if let Some(p) = cur {
        out.push(p);
    }
    out
}

fn parse_sig(sig: &str) -> (String, Vec<String>) {
    let (name_part, rest) = match sig.find('(') {
        Some(idx) => (&sig[..idx], &sig[idx + 1..]),
        None => (sig, ""),
    };
    let name = name_part.trim().to_string();
    let mut params = Vec::new();
    if let Some(close) = rest.find(')') {
        for p in rest[..close].split(',') {
            let cleaned = p
                .trim()
                .trim_start_matches("ByVal ")
                .trim_start_matches("ByRef ")
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim();
            if !cleaned.is_empty() {
                params.push(cleaned.to_string());
            }
        }
    }
    (name, params)
}

struct ExecCtx<'a> {
    wb: &'a mut Workbook,
    procs: &'a [Proc],
    vars: HashMap<String, Val>,
    selection: MergeRange,
    messages: Vec<String>,
    errors: Vec<String>,
    steps: usize,
    on_error_resume: bool,
    exit_proc: bool,
    exit_for: bool,
    exit_do: bool,
}

impl<'a> ExecCtx<'a> {
    fn tick(&mut self) -> Result<(), String> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            Err("VBA execution stopped: exceeded sandbox step limit (possible infinite loop)".into())
        } else {
            Ok(())
        }
    }

    #[allow(clippy::cognitive_complexity)]
    fn exec_block(&mut self, lines: &[String]) -> Result<(), String> {
        let mut i = 0;
        while i < lines.len() {
            if self.exit_proc || self.exit_for || self.exit_do {
                break;
            }
            self.tick()?;
            let line = lines[i].trim();
            let lower = line.to_lowercase();

            if lower.starts_with("dim ") {
                for decl in line[4..].split(',') {
                    if let Some(name) = decl.split_whitespace().next() {
                        let k = name.trim().to_lowercase();
                        self.vars.entry(k).or_insert(Val::Empty);
                    }
                }
                i += 1;
                continue;
            }
            if lower == "on error resume next" {
                self.on_error_resume = true;
                i += 1;
                continue;
            }
            if lower == "on error goto 0" {
                self.on_error_resume = false;
                i += 1;
                continue;
            }
            if lower == "exit sub" || lower == "exit function" {
                self.exit_proc = true;
                break;
            }
            if lower == "exit for" {
                self.exit_for = true;
                break;
            }
            if lower == "exit do" {
                self.exit_do = true;
                break;
            }

            // `If ... Then [single-line] | [multi-line ElseIf/Else/End If]`
            if lower.starts_with("if ")
                && let Some(then_pos) = find_kw_outside_str(line, "then")
            {
                let cond_str = line[3..then_pos].trim();
                let after_then = line[then_pos + 4..].trim();
                if !after_then.is_empty() {
                    if self.eval_expr(cond_str).as_bool() {
                        self.exec_stmt(after_then)?;
                    }
                    i += 1;
                    continue;
                }
                // Multi-line If block: collect branches.
                let mut depth = 1usize;
                let mut branches: Vec<(Option<String>, Vec<String>)> = vec![(Some(cond_str.to_string()), Vec::new())];
                let mut j = i + 1;
                while j < lines.len() && depth > 0 {
                    let jl = lines[j].trim();
                    let jlow = jl.to_lowercase();
                    if jlow.starts_with("if ")
                        && let Some(tp) = find_kw_outside_str(jl, "then")
                        && jl[tp + 4..].trim().is_empty()
                    {
                        depth += 1;
                        branches.last_mut().unwrap().1.push(jl.to_string());
                    } else if jlow == "end if" {
                        depth -= 1;
                        if depth > 0 {
                            branches.last_mut().unwrap().1.push(jl.to_string());
                        }
                    } else if depth == 1 && jlow.starts_with("elseif ") && let Some(tp) = find_kw_outside_str(jl, "then") {
                        branches.push((Some(jl[7..tp].trim().to_string()), Vec::new()));
                    } else if depth == 1 && jlow == "else" {
                        branches.push((None, Vec::new()));
                    } else {
                        branches.last_mut().unwrap().1.push(jl.to_string());
                    }
                    j += 1;
                }
                for (cond, body) in branches {
                    let hit = match cond {
                        Some(c) => self.eval_expr(&c).as_bool(),
                        None => true,
                    };
                    if hit {
                        self.exec_block(&body)?;
                        break;
                    }
                }
                i = j;
                continue;
            }

            // `For var = start To end [Step s] ... Next [var]`
            if lower.starts_with("for ") {
                let mut depth = 1usize;
                let mut j = i + 1;
                while j < lines.len() && depth > 0 {
                    let jl = lines[j].trim().to_lowercase();
                    if jl.starts_with("for ") {
                        depth += 1;
                    } else if jl == "next" || jl.starts_with("next ") {
                        depth -= 1;
                    }
                    j += 1;
                }
                let body = &lines[i + 1..j.saturating_sub(1)];
                if let Some((eq_pos, to_pos)) = line.find('=').zip(find_kw_outside_str(line, "to")) {
                    let var_name = line[4..eq_pos].trim().to_lowercase();
                    let start_v = self.eval_expr(line[eq_pos + 1..to_pos].trim()).as_f64();
                    let rest = line[to_pos + 2..].trim();
                    let (end_s, step_v) = if let Some(sp) = find_kw_outside_str(rest, "step") {
                        (rest[..sp].trim(), self.eval_expr(rest[sp + 4..].trim()).as_f64())
                    } else {
                        (rest, 1.0)
                    };
                    let end_v = self.eval_expr(end_s).as_f64();
                    let mut cur = start_v;
                    while (step_v >= 0.0 && cur <= end_v + 1e-9) || (step_v < 0.0 && cur >= end_v - 1e-9) {
                        self.tick()?;
                        self.vars.insert(var_name.clone(), Val::Num(cur));
                        self.exec_block(body)?;
                        if self.exit_proc {
                            break;
                        }
                        if self.exit_for {
                            self.exit_for = false;
                            break;
                        }
                        cur += step_v;
                    }
                }
                i = j;
                continue;
            }

            // `Do While/Until cond ... Loop`
            if lower.starts_with("do while ") || lower.starts_with("do until ") {
                let is_until = lower.starts_with("do until ");
                let cond_s = line[9..].trim().to_string();
                let mut depth = 1usize;
                let mut j = i + 1;
                while j < lines.len() && depth > 0 {
                    let jl = lines[j].trim().to_lowercase();
                    if jl.starts_with("do ") || jl == "do" {
                        depth += 1;
                    } else if jl == "loop" || jl.starts_with("loop ") {
                        depth -= 1;
                    }
                    j += 1;
                }
                let body = &lines[i + 1..j.saturating_sub(1)];
                loop {
                    self.tick()?;
                    let c = self.eval_expr(&cond_s).as_bool();
                    if (!is_until && !c) || (is_until && c) {
                        break;
                    }
                    self.exec_block(body)?;
                    if self.exit_proc {
                        break;
                    }
                    if self.exit_do {
                        self.exit_do = false;
                        break;
                    }
                }
                i = j;
                continue;
            }

            if let Err(e) = self.exec_stmt(line) {
                if self.on_error_resume {
                    self.errors.push(e);
                } else {
                    return Err(e);
                }
            }
            i += 1;
        }
        Ok(())
    }

    fn exec_stmt(&mut self, stmt: &str) -> Result<(), String> {
        let s = stmt.trim();
        let lower = s.to_lowercase();
        if s.is_empty() {
            return Ok(());
        }
        // `MsgBox ...`
        if lower.starts_with("msgbox ") || lower.starts_with("msgbox(") {
            let arg = s[6..].trim().trim_start_matches('(').trim_end_matches(')');
            let first = split_top_args(arg).into_iter().next().unwrap_or_default();
            let txt = self.eval_expr(&first).as_string();
            self.messages.push(txt);
            return Ok(());
        }
        // Method call `...ClearContents`
        if lower.ends_with(".clearcontents") {
            let target = &s[..s.len() - ".clearcontents".len()];
            if let Some((si, rng)) = self.resolve_target_range(target) {
                let ((r0, c0), (r1, c1)) = rng;
                for r in r0..=r1 {
                    for c in c0..=c1 {
                        self.wb.sheets[si].set_raw(r, c, "");
                    }
                }
            }
            return Ok(());
        }
        // Assignment (`lhs = rhs`, skipping `=` inside quotes/parens).
        if let Some(eq_pos) = find_assign_eq(s) {
            let lhs = s[..eq_pos].trim();
            let rhs_val = self.eval_expr(s[eq_pos + 1..].trim());
            self.assign(lhs, rhs_val);
            return Ok(());
        }
        // Calling another Sub (`MySub` or `Call MySub`).
        let call_name = s.strip_prefix("Call ").or_else(|| s.strip_prefix("call ")).unwrap_or(s).trim();
        let (pname, _) = parse_sig(call_name);
        if let Some(p) = self.procs.iter().find(|p| !p.is_func && p.name.eq_ignore_ascii_case(&pname)).cloned() {
            self.exec_block(&p.body)?;
            self.exit_proc = false;
        }
        Ok(())
    }

    fn assign(&mut self, lhs: &str, val: Val) {
        let lower = lhs.to_lowercase();
        if let Some(base) = strip_suffix_ci(lhs, ".font.bold") {
            self.apply_range(base, |st, _| st.bold = val.as_bool());
        } else if let Some(base) = strip_suffix_ci(lhs, ".font.italic") {
            self.apply_range(base, |st, _| st.italic = val.as_bool());
        } else if let Some(base) = strip_suffix_ci(lhs, ".font.underline") {
            self.apply_range(base, |st, _| st.underline = val.as_bool());
        } else if let Some(base) = strip_suffix_ci(lhs, ".font.color") {
            let rgb = unpack_rgb(val.as_f64() as u32);
            self.apply_range(base, |st, _| st.text_rgb = Some(rgb));
        } else if let Some(base) = strip_suffix_ci(lhs, ".interior.color") {
            let rgb = unpack_rgb(val.as_f64() as u32);
            self.apply_range(base, |st, _| st.fill_rgb = Some(rgb));
        } else if let Some(base) = strip_suffix_ci(lhs, ".numberformat") {
            let fmt_s = val.as_string();
            let fmt = if fmt_s.contains('₹') {
                CellFormat::InrCurrency
            } else if fmt_s.contains('$') {
                CellFormat::UsdCurrency
            } else if fmt_s.contains('%') {
                CellFormat::Percent
            } else if fmt_s.contains("0.00") {
                CellFormat::Number
            } else {
                CellFormat::General
            };
            if let Some((si, ((r0, c0), (r1, c1)))) = self.resolve_target_range(base) {
                for r in r0..=r1 {
                    for c in c0..=c1 {
                        self.wb.sheets[si].set_format(r, c, fmt);
                    }
                }
            }
        } else if let Some(base) = strip_suffix_ci(lhs, ".value").or_else(|| strip_suffix_ci(lhs, ".formula")) {
            if let Some((si, ((r0, c0), (r1, c1)))) = self.resolve_target_range(base) {
                let s = val.as_string();
                for r in r0..=r1 {
                    for c in c0..=c1 {
                        self.wb.sheets[si].set_raw(r, c, s.clone());
                    }
                }
            }
        } else if let Some((si, ((r0, c0), (r1, c1)))) = self.resolve_target_range(lhs) {
            let s = val.as_string();
            for r in r0..=r1 {
                for c in c0..=c1 {
                    self.wb.sheets[si].set_raw(r, c, s.clone());
                }
            }
        } else {
            self.vars.insert(lower, val);
        }
    }

    fn apply_range(&mut self, expr: &str, f: impl Fn(&mut crate::sheet::CellStyle, &mut Workbook)) {
        if let Some((si, ((r0, c0), (r1, c1)))) = self.resolve_target_range(expr) {
            for r in r0..=r1 {
                for c in c0..=c1 {
                    let mut st = self.wb.sheets[si].get_style(r, c);
                    f(&mut st, self.wb);
                    self.wb.sheets[si].set_style(r, c, st);
                }
            }
        }
    }

    fn resolve_target_range(&mut self, expr: &str) -> Option<(usize, MergeRange)> {
        let mut s = expr.trim();
        let mut si = self.wb.active_sheet.min(self.wb.sheets.len().saturating_sub(1));
        let low = s.to_lowercase();
        if let Some(rest) = low.strip_prefix("activesheet.") {
            s = &s[s.len() - rest.len()..];
        } else if low.starts_with("worksheets(") || low.starts_with("sheets(") {
            if let Some(close) = s.find(").") {
                let open = s.find('(').unwrap();
                let key_val = self.eval_expr(&s[open + 1..close]);
                match key_val {
                    Val::Num(n) if n >= 1.0 => {
                        let idx = (n.round() as usize).saturating_sub(1);
                        if idx < self.wb.sheets.len() {
                            si = idx;
                        }
                    }
                    other => {
                        let name = other.as_string();
                        if let Some(pos) = self.wb.sheets.iter().position(|sh| sh.name.eq_ignore_ascii_case(&name)) {
                            si = pos;
                        }
                    }
                }
                s = &s[close + 2..];
            }
        }
        let sl = s.trim().to_lowercase();
        if sl == "selection" {
            return Some((si, self.selection));
        }
        if sl.starts_with("range(") && s.trim().ends_with(')') {
            let inner = &s.trim()[6..s.trim().len() - 1];
            let arg = self.eval_expr(inner).as_string();
            let rng = if let Some((a, b)) = arg.split_once(':') {
                let p0 = parse_cell_ref(a.trim())?;
                let p1 = parse_cell_ref(b.trim())?;
                ((p0.0.min(p1.0), p0.1.min(p1.1)), (p0.0.max(p1.0), p0.1.max(p1.1)))
            } else {
                let p0 = parse_cell_ref(arg.trim())?;
                (p0, p0)
            };
            return Some((si, rng));
        }
        if sl.starts_with("cells(") && s.trim().ends_with(')') {
            let inner = &s.trim()[6..s.trim().len() - 1];
            let args = split_top_args(inner);
            if args.len() == 2 {
                let r = (self.eval_expr(&args[0]).as_f64().round() as usize).saturating_sub(1);
                let c = (self.eval_expr(&args[1]).as_f64().round() as usize).saturating_sub(1);
                return Some((si, ((r, c), (r, c))));
            }
        }
        None
    }

    fn eval_expr(&mut self, expr: &str) -> Val {
        let e = expr.trim();
        if e.is_empty() {
            return Val::Empty;
        }
        // Logical OR / AND
        if let Some((l, r)) = split_bin_ci(e, " or ") {
            return Val::Bool(self.eval_expr(l).as_bool() || self.eval_expr(r).as_bool());
        }
        if let Some((l, r)) = split_bin_ci(e, " and ") {
            return Val::Bool(self.eval_expr(l).as_bool() && self.eval_expr(r).as_bool());
        }
        if let Some(rest) = e.strip_prefix("Not ").or_else(|| e.strip_prefix("not ")) {
            return Val::Bool(!self.eval_expr(rest).as_bool());
        }
        // Comparisons
        for op in ["<>", "<=", ">=", "=", "<", ">"] {
            if let Some((l, r)) = split_bin_op(e, op) {
                let lv = self.eval_expr(l);
                let rv = self.eval_expr(r);
                let res = match (op, &lv, &rv) {
                    ("=", Val::Str(a), Val::Str(b)) => a.eq_ignore_ascii_case(b),
                    ("<>", Val::Str(a), Val::Str(b)) => !a.eq_ignore_ascii_case(b),
                    ("=", _, _) => (lv.as_f64() - rv.as_f64()).abs() < 1e-9,
                    ("<>", _, _) => (lv.as_f64() - rv.as_f64()).abs() >= 1e-9,
                    ("<", _, _) => lv.as_f64() < rv.as_f64(),
                    ("<=", _, _) => lv.as_f64() <= rv.as_f64(),
                    (">", _, _) => lv.as_f64() > rv.as_f64(),
                    (">=", _, _) => lv.as_f64() >= rv.as_f64(),
                    _ => false,
                };
                return Val::Bool(res);
            }
        }
        // String concat `&`
        if let Some((l, r)) = split_bin_op(e, "&") {
            return Val::Str(format!("{}{}", self.eval_expr(l).as_string(), self.eval_expr(r).as_string()));
        }
        // + / -
        if let Some((l, r)) = split_bin_op_right(e, &['+', '-']) {
            let op = e.chars().nth(l.len()).unwrap_or('+');
            let lv = self.eval_expr(l).as_f64();
            let rv = self.eval_expr(r).as_f64();
            return Val::Num(if op == '+' { lv + rv } else { lv - rv });
        }
        // * / \ Mod
        if let Some((l, r)) = split_bin_ci(e, " mod ") {
            let rv = self.eval_expr(r).as_f64();
            return Val::Num(if rv.abs() < 1e-12 { 0.0 } else { self.eval_expr(l).as_f64() % rv });
        }
        if let Some((l, r)) = split_bin_op_right(e, &['*', '/', '\\']) {
            let op = e.chars().nth(l.len()).unwrap_or('*');
            let lv = self.eval_expr(l).as_f64();
            let rv = self.eval_expr(r).as_f64();
            return Val::Num(match op {
                '*' => lv * rv,
                '/' => if rv.abs() < 1e-12 { 0.0 } else { lv / rv },
                _ => if rv.abs() < 1e-12 { 0.0 } else { (lv / rv).trunc() },
            });
        }
        if let Some((l, r)) = split_bin_op(e, "^") {
            return Val::Num(self.eval_expr(l).as_f64().powf(self.eval_expr(r).as_f64()));
        }
        if let Some(rest) = e.strip_prefix('-') {
            return Val::Num(-self.eval_expr(rest).as_f64());
        }
        if e.starts_with('(') && e.ends_with(')') && matching_outer_parens(e) {
            return self.eval_expr(&e[1..e.len() - 1]);
        }
        if e.starts_with('"') && e.ends_with('"') && e.len() >= 2 {
            return Val::Str(e[1..e.len() - 1].replace("\"\"", "\""));
        }
        let low = e.to_lowercase();
        if low == "true" { return Val::Bool(true); }
        if low == "false" { return Val::Bool(false); }
        if low == "empty" { return Val::Empty; }
        if low == "activesheet.name" { return Val::Str(self.wb.active().name.clone()); }
        if low == "worksheets.count" || low == "sheets.count" { return Val::Num(self.wb.sheets.len() as f64); }
        if let Ok(n) = e.parse::<f64>() { return Val::Num(n); }

        // Range/Cells `.Value` read.
        if let Some(base) = strip_suffix_ci(e, ".value") {
            if let Some((si, ((r, c), _))) = self.resolve_target_range(base) {
                return match eval_workbook_cell(self.wb, si, r, c) {
                    Ok(n) => Val::Num(n),
                    Err(_) => Val::Str(self.wb.sheets[si].get_raw(r, c).to_string()),
                };
            }
        }
        if let Some((si, ((r, c), _))) = self.resolve_target_range(e) {
            return match eval_workbook_cell(self.wb, si, r, c) {
                Ok(n) => Val::Num(n),
                Err(_) => Val::Str(self.wb.sheets[si].get_raw(r, c).to_string()),
            };
        }

        // Built-in functions & VBA UDFs.
        if let Some(open) = e.find('(') && e.ends_with(')') {
            let fname = e[..open].trim().to_lowercase();
            let args: Vec<Val> = split_top_args(&e[open + 1..e.len() - 1])
                .into_iter()
                .map(|a| self.eval_expr(&a))
                .collect();
            match fname.as_str() {
                "rgb" => {
                    let r = args.first().map(Val::as_f64).unwrap_or(0.0).clamp(0.0, 255.0) as u32;
                    let g = args.get(1).map(Val::as_f64).unwrap_or(0.0).clamp(0.0, 255.0) as u32;
                    let b = args.get(2).map(Val::as_f64).unwrap_or(0.0).clamp(0.0, 255.0) as u32;
                    return Val::Num((r | (g << 8) | (b << 16)) as f64);
                }
                "abs" => return Val::Num(args.first().map(Val::as_f64).unwrap_or(0.0).abs()),
                "int" => return Val::Num(args.first().map(Val::as_f64).unwrap_or(0.0).floor()),
                "sqr" => return Val::Num(args.first().map(Val::as_f64).unwrap_or(0.0).max(0.0).sqrt()),
                "round" => {
                    let v = args.first().map(Val::as_f64).unwrap_or(0.0);
                    let d = args.get(1).map(Val::as_f64).unwrap_or(0.0) as i32;
                    let p = 10f64.powi(d);
                    return Val::Num((v * p).round() / p);
                }
                "len" => return Val::Num(args.first().map(Val::as_string).unwrap_or_default().chars().count() as f64),
                "ucase" => return Val::Str(args.first().map(Val::as_string).unwrap_or_default().to_uppercase()),
                "lcase" => return Val::Str(args.first().map(Val::as_string).unwrap_or_default().to_lowercase()),
                "trim" => return Val::Str(args.first().map(Val::as_string).unwrap_or_default().trim().to_string()),
                "left" => {
                    let s = args.first().map(Val::as_string).unwrap_or_default();
                    let n = args.get(1).map(Val::as_f64).unwrap_or(0.0).max(0.0) as usize;
                    return Val::Str(s.chars().take(n).collect());
                }
                "right" => {
                    let s: Vec<char> = args.first().map(Val::as_string).unwrap_or_default().chars().collect();
                    let n = args.get(1).map(Val::as_f64).unwrap_or(0.0).max(0.0) as usize;
                    return Val::Str(s[s.len().saturating_sub(n)..].iter().collect());
                }
                "mid" => {
                    let s: Vec<char> = args.first().map(Val::as_string).unwrap_or_default().chars().collect();
                    let start = (args.get(1).map(Val::as_f64).unwrap_or(1.0).max(1.0) as usize) - 1;
                    let len = args.get(2).map(Val::as_f64).unwrap_or(s.len() as f64).max(0.0) as usize;
                    return Val::Str(s.iter().skip(start).take(len).collect());
                }
                "val" | "cdbl" | "cint" => return Val::Num(args.first().map(Val::as_f64).unwrap_or(0.0)),
                "cstr" => return Val::Str(args.first().map(Val::as_string).unwrap_or_default()),
                "isnumeric" => {
                    let s = args.first().map(Val::as_string).unwrap_or_default();
                    return Val::Bool(s.trim().parse::<f64>().is_ok());
                }
                _ => {
                    if let Some(p) = self.procs.iter().find(|p| p.is_func && p.name.eq_ignore_ascii_case(&fname)).cloned() {
                        let saved = self.vars.clone();
                        for (i, param) in p.params.iter().enumerate() {
                            self.vars.insert(param.to_lowercase(), args.get(i).cloned().unwrap_or(Val::Empty));
                        }
                        let _ = self.exec_block(&p.body);
                        self.exit_proc = false;
                        let ret = self.vars.get(&p.name.to_lowercase()).cloned().unwrap_or(Val::Empty);
                        self.vars = saved;
                        return ret;
                    }
                }
            }
        }
        self.vars.get(&low).cloned().unwrap_or(Val::Empty)
    }
}

/// Unpack Excel VBA BGR `RGB(r, g, b)` integer into `[r, g, b]`.
fn unpack_rgb(bgr: u32) -> [u8; 3] {
    [(bgr & 0xFF) as u8, ((bgr >> 8) & 0xFF) as u8, ((bgr >> 16) & 0xFF) as u8]
}

fn strip_suffix_ci<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    if s.len() >= suffix.len() && s[s.len() - suffix.len()..].eq_ignore_ascii_case(suffix) {
        Some(s[..s.len() - suffix.len()].trim())
    } else {
        None
    }
}

fn split_top_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut in_str = false;
    let mut start = 0usize;
    for (i, ch) in s.char_indices() {
        if ch == '"' { in_str = !in_str; }
        else if !in_str {
            if ch == '(' { depth += 1; }
            else if ch == ')' { depth = depth.saturating_sub(1); }
            else if ch == ',' && depth == 0 {
                out.push(s[start..i].trim().to_string());
                start = i + 1;
            }
        }
    }
    let last = s[start..].trim();
    if !last.is_empty() || !out.is_empty() {
        out.push(last.to_string());
    }
    out
}

fn find_kw_outside_str(s: &str, kw: &str) -> Option<usize> {
    let low = s.to_lowercase();
    let mut in_str = false;
    let mut depth = 0usize;
    let bytes = low.as_bytes();
    let kb = kw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' { in_str = !in_str; }
        else if !in_str {
            if b == b'(' { depth += 1; }
            else if b == b')' { depth = depth.saturating_sub(1); }
            else if depth == 0 && i + kb.len() <= bytes.len() && &bytes[i..i + kb.len()] == kb {
                let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
                let next_ok = i + kb.len() == bytes.len() || !bytes[i + kb.len()].is_ascii_alphanumeric();
                if prev_ok && next_ok {
                    return Some(i);
                }
            }
        }
        i += 1;
    }
    None
}

fn find_assign_eq(s: &str) -> Option<usize> {
    let mut in_str = false;
    let mut depth = 0usize;
    let bytes = s.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'"' { in_str = !in_str; }
        else if !in_str {
            if b == b'(' { depth += 1; }
            else if b == b')' { depth = depth.saturating_sub(1); }
            else if b == b'=' && depth == 0 {
                let prev = i.checked_sub(1).map(|p| bytes[p]);
                let next = bytes.get(i + 1).copied();
                if !matches!(prev, Some(b'<' | b'>' | b'=')) && next != Some(b'=') {
                    return Some(i);
                }
            }
        }
    }
    None
}

fn split_bin_ci<'a>(s: &'a str, op: &str) -> Option<(&'a str, &'a str)> {
    let low = s.to_lowercase();
    let mut in_str = false;
    let mut depth = 0usize;
    let bytes = low.as_bytes();
    let ob = op.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'"' { in_str = !in_str; }
        else if !in_str {
            if bytes[i] == b'(' { depth += 1; }
            else if bytes[i] == b')' { depth = depth.saturating_sub(1); }
            else if depth == 0 && i + ob.len() <= bytes.len() && &bytes[i..i + ob.len()] == ob {
                return Some((&s[..i], &s[i + ob.len()..]));
            }
        }
    }
    None
}

fn split_bin_op<'a>(s: &'a str, op: &str) -> Option<(&'a str, &'a str)> {
    let mut in_str = false;
    let mut depth = 0usize;
    let bytes = s.as_bytes();
    let ob = op.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'"' { in_str = !in_str; }
        else if !in_str {
            if bytes[i] == b'(' { depth += 1; }
            else if bytes[i] == b')' { depth = depth.saturating_sub(1); }
            else if depth == 0 && i + ob.len() <= bytes.len() && &bytes[i..i + ob.len()] == ob {
                return Some((&s[..i], &s[i + ob.len()..]));
            }
        }
    }
    None
}

fn split_bin_op_right<'a>(s: &'a str, ops: &[char]) -> Option<(&'a str, &'a str)> {
    let mut in_str = false;
    let mut depth = 0usize;
    let bytes = s.as_bytes();
    for i in (1..bytes.len()).rev() {
        let ch = bytes[i] as char;
        if ch == '"' { in_str = !in_str; }
        else if !in_str {
            if ch == ')' { depth += 1; }
            else if ch == '(' { depth = depth.saturating_sub(1); }
            else if depth == 0 && ops.contains(&ch) {
                let prev = bytes[i - 1] as char;
                if matches!(prev, '+' | '-' | '*' | '/' | '(' | ',' | '=' | '<' | '>' | ' ') && ch == '-' {
                    continue;
                }
                return Some((&s[..i], &s[i + 1..]));
            }
        }
    }
    None
}

fn matching_outer_parens(s: &str) -> bool {
    let mut depth = 0usize;
    let mut in_str = false;
    for (i, ch) in s.char_indices() {
        if ch == '"' { in_str = !in_str; }
        else if !in_str {
            if ch == '(' { depth += 1; }
            else if ch == ')' {
                depth = depth.saturating_sub(1);
                if depth == 0 && i + 1 < s.len() {
                    return false;
                }
            }
        }
    }
    depth == 0
}
