//! Recursive-descent formula evaluator & reference-shifting engine for **Bharat Calc**.
//!
//! Supports:
//! - Full typed [`CellVal`] results (`Number`, `Text`, `Bool`, `Empty`) — text, lookup,
//!   date, and dynamic array formulas render cleanly without `#VALUE!`.
//! - Single-sheet (`A1`, `$A$1`, `A1:B5`) and **cross-sheet** (`Sheet2!A1`, `'GST Ledger'!B5`) refs
//! - Operators: `+ - * / ^`, postfix `%`, unary `+/-`, string concat `&`, parentheses,
//!   comparisons (`=`, `<>`, `!=`, `<`, `<=`, `>`, `>=`)
//! - 100+ Excel-compatible functions across Math, Trig, Statistical, Logical, Lookup & Ref,
//!   Dynamic Arrays, Text, Date & Time (`chrono`), Financial, Information, Sparklines,
//!   plus Indian finance helpers (`GST`, `IGST`, `CGST`, `SGST`, `RUPEES`, `INR`).
//! - Reference rewriting helpers: [`shift_formula_refs`], [`rewrite_formula_for_axis`], [`cycle_abs_ref`]

use chrono::{Datelike, NaiveDate, Timelike};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::sheet::{Sheet, Workbook, col_label, parse_cell_ref};

const MAX_DEPTH: usize = 256;

#[derive(Default)]
struct EvalContext {
    memo: HashMap<(usize, usize, usize), Result<CellVal, String>>,
    visiting: HashSet<(usize, usize, usize)>,
}

/// Typed result of evaluating a spreadsheet cell or formula expression.
#[derive(Clone, Debug, PartialEq)]
pub enum CellVal {
    Number(f64),
    Text(String),
    Bool(bool),
    Empty,
}

impl CellVal {
    /// Convert to `f64` for arithmetic / statistical functions.
    pub fn as_f64(&self) -> Result<f64, String> {
        match self {
            CellVal::Number(n) => Ok(*n),
            CellVal::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
            CellVal::Empty => Ok(0.0),
            CellVal::Text(s) => parse_number_loose(s).ok_or_else(|| "#VALUE!".into()),
        }
    }

    pub fn as_f64_opt(&self) -> Option<f64> {
        self.as_f64().ok()
    }

    pub fn as_bool(&self) -> bool {
        match self {
            CellVal::Bool(b) => *b,
            CellVal::Number(n) => *n != 0.0,
            CellVal::Empty => false,
            CellVal::Text(s) => {
                let t = s.trim();
                !t.is_empty() && !t.eq_ignore_ascii_case("FALSE") && t != "0"
            }
        }
    }

    /// Format as plain string for text operations and default display.
    pub fn to_text(&self) -> String {
        match self {
            CellVal::Empty => String::new(),
            CellVal::Bool(true) => "TRUE".into(),
            CellVal::Bool(false) => "FALSE".into(),
            CellVal::Text(s) => s.clone(),
            CellVal::Number(n) => format_number_plain(*n),
        }
    }

    /// Compare two `CellVal`s using Excel semantics (numbers < text < bool).
    pub fn cmp_excel(&self, other: &CellVal) -> Ordering {
        match (self, other) {
            (CellVal::Empty, CellVal::Empty) => Ordering::Equal,
            (CellVal::Empty, CellVal::Number(n)) => 0.0f64.partial_cmp(n).unwrap_or(Ordering::Equal),
            (CellVal::Number(n), CellVal::Empty) => n.partial_cmp(&0.0).unwrap_or(Ordering::Equal),
            (CellVal::Empty, CellVal::Text(s)) => "".cmp(s.as_str()),
            (CellVal::Text(s), CellVal::Empty) => s.as_str().cmp(""),
            (CellVal::Number(a), CellVal::Number(b)) => {
                if (a - b).abs() <= 1e-12 {
                    Ordering::Equal
                } else {
                    a.partial_cmp(b).unwrap_or(Ordering::Equal)
                }
            }
            (CellVal::Text(a), CellVal::Text(b)) => {
                a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase())
            }
            (CellVal::Bool(a), CellVal::Bool(b)) => a.cmp(b),
            (CellVal::Number(_), CellVal::Text(_)) => Ordering::Less,
            (CellVal::Text(_), CellVal::Number(_)) => Ordering::Greater,
            (CellVal::Bool(_), _) => Ordering::Greater,
            (_, CellVal::Bool(_)) => Ordering::Less,
        }
    }

    /// Excel criteria matcher supporting `">10"`, `"<=5"`, `"<>foo"`, `"=bar"`, wildcards `*`/`?`.
    pub fn matches_criteria(&self, crit: &CellVal) -> bool {
        match crit {
            CellVal::Number(n) => match self.as_f64_opt() {
                Some(v) => (v - n).abs() <= 1e-9,
                None => false,
            },
            CellVal::Bool(b) => self.as_bool() == *b && !matches!(self, CellVal::Empty),
            CellVal::Empty => matches!(self, CellVal::Empty) || self.to_text().is_empty(),
            CellVal::Text(raw) => {
                let s = raw.trim();
                let (op, rest) = if let Some(r) = s.strip_prefix(">=") {
                    (">=", r)
                } else if let Some(r) = s.strip_prefix("<=") {
                    ("<=", r)
                } else if let Some(r) = s.strip_prefix("<>").or_else(|| s.strip_prefix("!=")) {
                    ("<>", r)
                } else if let Some(r) = s.strip_prefix('>') {
                    (">", r)
                } else if let Some(r) = s.strip_prefix('<') {
                    ("<", r)
                } else if let Some(r) = s.strip_prefix('=') {
                    ("=", r)
                } else {
                    ("=", s)
                };
                if let Some(target_num) = parse_number_loose(rest) {
                    if let Some(val_num) = self.as_f64_opt() {
                        if matches!(self, CellVal::Empty) && op == "=" {
                            return false;
                        }
                        return match op {
                            ">=" => val_num >= target_num - 1e-12,
                            "<=" => val_num <= target_num + 1e-12,
                            "<>" => (val_num - target_num).abs() > 1e-9,
                            ">" => val_num > target_num + 1e-12,
                            "<" => val_num < target_num - 1e-12,
                            _ => (val_num - target_num).abs() <= 1e-9,
                        };
                    }
                    return op == "<>";
                }
                let cell_txt = self.to_text();
                let matched = wildcard_eq_ci(&cell_txt, rest.trim());
                if op == "<>" { !matched } else { matched }
            }
        }
    }
}

fn format_number_plain(n: f64) -> String {
    if !n.is_finite() {
        return "#NUM!".into();
    }
    if n.fract().abs() < 1e-9 && n.abs() < 1e12 {
        format!("{:.0}", n)
    } else {
        let s = format!("{:.6}", n);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn wildcard_eq_ci(text: &str, pattern: &str) -> bool {
    let t: Vec<char> = text.to_ascii_lowercase().chars().collect();
    let p: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let (mut ti, mut pi) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            ti += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Evaluate the typed [`CellVal`] of a cell inside a single `sheet`.
pub fn eval_cell_content(sheet: &Sheet, row: usize, col: usize) -> Result<CellVal, String> {
    let ctx = RefCell::new(EvalContext::default());
    prewarm_deps(None, sheet, 0, row, col, &ctx);
    eval_depth_val(None, sheet, 0, row, col, 0, &ctx)
}

/// Evaluate the typed [`CellVal`] of a cell with full **cross-sheet workbook** support.
pub fn eval_workbook_cell_content(
    wb: &Workbook,
    sheet_idx: usize,
    row: usize,
    col: usize,
) -> Result<CellVal, String> {
    let sheet = wb.sheets.get(sheet_idx).ok_or_else(|| "#REF!".to_string())?;
    let ctx = RefCell::new(EvalContext::default());
    prewarm_deps(Some(wb), sheet, sheet_idx, row, col, &ctx);
    eval_depth_val(Some(wb), sheet, sheet_idx, row, col, 0, &ctx)
}

/// Evaluate the numeric value of a cell inside a single `sheet`.
pub fn eval_cell_value(sheet: &Sheet, row: usize, col: usize) -> Result<f64, String> {
    eval_cell_content(sheet, row, col)?.as_f64()
}

/// Evaluate the numeric value of a cell with full **cross-sheet workbook** support.
pub fn eval_workbook_cell(
    wb: &Workbook,
    sheet_idx: usize,
    row: usize,
    col: usize,
) -> Result<f64, String> {
    eval_workbook_cell_content(wb, sheet_idx, row, col)?.as_f64()
}

/// Extract direct single-cell references `(target_sheet_idx, row, col)` from a formula
/// so we can iteratively warm deep DAG chains (e.g. 500+ rows) without overflowing debug stacks.
fn collect_direct_cell_refs(
    wb: Option<&Workbook>,
    sheet: &Sheet,
    sheet_idx: usize,
    formula: &str,
) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::new();
    let chars: Vec<char> = formula.chars().collect();
    let mut i = 0;
    let mut in_double = false;
    let mut last_sheet: Option<(usize, String)> = None;
    while i < chars.len() {
        let ch = chars[i];
        if in_double {
            if ch == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    i += 2;
                    continue;
                }
                in_double = false;
            }
            i += 1;
            continue;
        }
        if ch == '"' {
            in_double = true;
            last_sheet = None;
            i += 1;
            continue;
        }
        if ch == '\'' {
            let start = i + 1;
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            if i < chars.len() {
                i += 1;
            }
            if chars.get(i) == Some(&'!') {
                i += 1;
                if let Some(wb_ref) = wb
                    && let Some(idx) = wb_ref.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(&name))
                {
                    last_sheet = Some((idx, name));
                } else if sheet.name.eq_ignore_ascii_case(&name) {
                    last_sheet = Some((sheet_idx, name));
                } else {
                    last_sheet = None;
                }
            } else {
                last_sheet = None;
            }
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '$' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '$' || chars[i] == '_') {
                i += 1;
            }
            let tok: String = chars[start..i].iter().collect();
            let next = chars.get(i).copied();
            if next == Some('!') {
                i += 1;
                if let Some(wb_ref) = wb
                    && let Some(idx) = wb_ref.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(&tok))
                {
                    last_sheet = Some((idx, tok));
                } else if sheet.name.eq_ignore_ascii_case(&tok) {
                    last_sheet = Some((sheet_idx, tok));
                } else {
                    last_sheet = None;
                }
            } else if next != Some('(') && let Some((_ac, c, _ar, r)) = parse_ref_parts(&tok) {
                let target_si = last_sheet.as_ref().map(|(idx, _)| *idx).unwrap_or(sheet_idx);
                out.push((target_si, r, c));
                if next != Some(':') {
                    last_sheet = None;
                }
            } else {
                last_sheet = None;
            }
            continue;
        }
        if ch != ':' {
            last_sheet = None;
        }
        i += 1;
    }
    out
}

/// Iteratively evaluate acyclic dependencies bottom-up into `ctx.memo` so arbitrarily deep
/// dependency chains (500–5,000+ rows) evaluate with O(1) recursion depth.
fn prewarm_deps(
    wb: Option<&Workbook>,
    root_sheet: &Sheet,
    root_si: usize,
    root_r: usize,
    root_c: usize,
    ctx: &RefCell<EvalContext>,
) {
    let sheet_for = |si: usize| -> Option<&Sheet> {
        if let Some(w) = wb {
            w.sheets.get(si)
        } else if si == root_si {
            Some(root_sheet)
        } else {
            None
        }
    };
    let mut stack: Vec<(usize, usize, usize, bool)> = vec![(root_si, root_r, root_c, false)];
    let mut seen: HashSet<(usize, usize, usize)> = HashSet::new();
    let mut on_stack: HashSet<(usize, usize, usize)> = HashSet::new();
    let mut cyclic: HashSet<(usize, usize, usize)> = HashSet::new();
    let mut post_order: Vec<(usize, usize, usize)> = Vec::new();
    while let Some((si, r, c, expanded)) = stack.pop() {
        let key = (si, r, c);
        if expanded {
            on_stack.remove(&key);
            if !cyclic.contains(&key) {
                post_order.push(key);
            }
            continue;
        }
        if !seen.insert(key) {
            continue;
        }
        let Some(s) = sheet_for(si) else { continue };
        let raw = s.get_raw(r, c).trim();
        let Some(expr) = raw.strip_prefix('=') else { continue };
        on_stack.insert(key);
        stack.push((si, r, c, true));
        let deps = collect_direct_cell_refs(wb, s, si, expr);
        for dep in deps {
            if on_stack.contains(&dep) {
                cyclic.insert(key);
                cyclic.insert(dep);
            } else if !seen.contains(&dep) {
                stack.push((dep.0, dep.1, dep.2, false));
            }
        }
    }
    // Evaluate strict predecessors first (skip root itself and any cyclic node).
    let root_key = (root_si, root_r, root_c);
    for (si, r, c) in post_order {
        if (si, r, c) == root_key {
            continue;
        }
        let Some(s) = sheet_for(si) else { continue };
        let _ = eval_depth_val(wb, s, si, r, c, 0, ctx);
    }
}

fn eval_depth_val(
    wb: Option<&Workbook>,
    sheet: &Sheet,
    sheet_idx: usize,
    row: usize,
    col: usize,
    depth: usize,
    ctx: &RefCell<EvalContext>,
) -> Result<CellVal, String> {
    let key = (sheet_idx, row, col);
    {
        let c = ctx.borrow();
        if let Some(cached) = c.memo.get(&key) {
            return cached.clone();
        }
        if c.visiting.contains(&key) {
            return Err("#CIRC!".into());
        }
    }
    if depth > MAX_DEPTH {
        return Err("#CIRC!".into());
    }
    let raw = sheet.get_raw(row, col).trim();
    let res = if raw.is_empty() {
        Ok(CellVal::Empty)
    } else if let Some(expr) = raw.strip_prefix('=') {
        ctx.borrow_mut().visiting.insert(key);
        let r = eval_formula_wb_content_at(wb, sheet, sheet_idx, row, col, expr, depth + 1, ctx);
        ctx.borrow_mut().visiting.remove(&key);
        r
    } else if raw.eq_ignore_ascii_case("TRUE") {
        Ok(CellVal::Bool(true))
    } else if raw.eq_ignore_ascii_case("FALSE") {
        Ok(CellVal::Bool(false))
    } else if let Some(n) = parse_number_loose(raw) {
        Ok(CellVal::Number(n))
    } else {
        Ok(CellVal::Text(raw.to_string()))
    };
    ctx.borrow_mut().memo.insert(key, res.clone());
    res
}

fn parse_number_loose(raw: &str) -> Option<f64> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if t.eq_ignore_ascii_case("true") {
        return Some(1.0);
    }
    if t.eq_ignore_ascii_case("false") {
        return Some(0.0);
    }
    if let Some(pct) = t.strip_suffix('%') {
        return pct
            .replace([',', '₹', '$', ' '], "")
            .parse::<f64>()
            .ok()
            .map(|v| v / 100.0);
    }
    t.replace([',', '₹', '$'], "").trim().parse::<f64>().ok()
}

/// Evaluate a formula string (without leading `=`) returning a typed [`CellVal`].
pub fn eval_formula_content(sheet: &Sheet, expr: &str, depth: usize) -> Result<CellVal, String> {
    let ctx = RefCell::new(EvalContext::default());
    eval_formula_wb_content_at(None, sheet, 0, 0, 0, expr, depth, &ctx)
}

/// Evaluate a formula string (without leading `=`) in an optional workbook context.
pub fn eval_formula_wb_content(
    wb: Option<&Workbook>,
    sheet: &Sheet,
    sheet_idx: usize,
    expr: &str,
    depth: usize,
) -> Result<CellVal, String> {
    let ctx = RefCell::new(EvalContext::default());
    eval_formula_wb_content_at(wb, sheet, sheet_idx, 0, 0, expr, depth, &ctx)
}

#[allow(clippy::too_many_arguments)]
fn eval_formula_wb_content_at(
    wb: Option<&Workbook>,
    sheet: &Sheet,
    sheet_idx: usize,
    current_row: usize,
    current_col: usize,
    expr: &str,
    depth: usize,
    ctx: &RefCell<EvalContext>,
) -> Result<CellVal, String> {
    let mut p = Parser {
        src: expr.trim(),
        pos: 0,
        wb,
        sheet,
        sheet_idx,
        current_row,
        current_col,
        depth,
        ctx,
    };
    let v = p.parse_comparison()?;
    p.skip_ws();
    if p.pos != p.src.len() {
        return Err("#VALUE!".into());
    }
    Ok(v)
}

/// Evaluate a formula string (without the leading `=`) in a single-sheet context.
pub fn eval_formula(sheet: &Sheet, expr: &str, depth: usize) -> Result<f64, String> {
    eval_formula_content(sheet, expr, depth)?.as_f64()
}

/// Evaluate a formula string (without the leading `=`) in an optional workbook context.
pub fn eval_formula_wb(
    wb: Option<&Workbook>,
    sheet: &Sheet,
    sheet_idx: usize,
    expr: &str,
    depth: usize,
) -> Result<f64, String> {
    eval_formula_wb_content(wb, sheet, sheet_idx, expr, depth)?.as_f64()
}

/// Excel 1900 epoch serial date helpers using `chrono`.
fn excel_epoch() -> NaiveDate {
    NaiveDate::from_ymd_opt(1899, 12, 30).unwrap()
}

fn date_to_serial(d: NaiveDate) -> f64 {
    (d - excel_epoch()).num_days() as f64
}

fn serial_to_date(serial: f64) -> Option<NaiveDate> {
    let days = serial.floor() as i64;
    excel_epoch().checked_add_signed(chrono::Duration::days(days))
}

fn parse_date_loose(s: &str) -> Option<NaiveDate> {
    let t = s.trim();
    if let Ok(d) = NaiveDate::parse_from_str(t, "%Y-%m-%d") {
        return Some(d);
    }
    if let Ok(d) = NaiveDate::parse_from_str(t, "%d/%m/%Y") {
        return Some(d);
    }
    if let Ok(d) = NaiveDate::parse_from_str(t, "%d-%m-%Y") {
        return Some(d);
    }
    if let Ok(d) = NaiveDate::parse_from_str(t, "%m/%d/%Y") {
        return Some(d);
    }
    None
}

fn val_to_date(v: &CellVal) -> Option<NaiveDate> {
    match v {
        CellVal::Number(n) => serial_to_date(*n),
        CellVal::Text(s) => parse_date_loose(s).or_else(|| s.parse::<f64>().ok().and_then(serial_to_date)),
        _ => None,
    }
}

/// A parsed argument: either a typed [`CellVal`] or a 2D cell range on a sheet.
enum Arg<'a> {
    Val(CellVal),
    Range {
        sheet: &'a Sheet,
        sheet_idx: usize,
        r0: usize,
        c0: usize,
        r1: usize,
        c1: usize,
    },
}

struct Parser<'a, 'c> {
    src: &'a str,
    pos: usize,
    wb: Option<&'a Workbook>,
    sheet: &'a Sheet,
    sheet_idx: usize,
    current_row: usize,
    current_col: usize,
    depth: usize,
    ctx: &'c RefCell<EvalContext>,
}

impl<'a, 'c> Parser<'a, 'c> {
    fn skip_ws(&mut self) {
        while let Some(b) = self.src.as_bytes().get(self.pos) {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.skip_ws();
        self.src[self.pos..].chars().next()
    }

    fn consume(&mut self, ch: char) -> bool {
        if self.peek() == Some(ch) {
            self.pos += ch.len_utf8();
            true
        } else {
            false
        }
    }

    fn consume_str(&mut self, s: &str) -> bool {
        self.skip_ws();
        if self.src[self.pos..].starts_with(s) {
            self.pos += s.len();
            true
        } else {
            false
        }
    }

    fn resolve_sheet(&self, name: &str) -> Option<(usize, &'a Sheet)> {
        let target = name.trim().trim_matches('\'');
        if let Some(wb) = self.wb {
            wb.sheets
                .iter()
                .enumerate()
                .find(|(_, s)| s.name.eq_ignore_ascii_case(target))
        } else if self.sheet.name.eq_ignore_ascii_case(target) {
            Some((self.sheet_idx, self.sheet))
        } else {
            None
        }
    }

    fn parse_comparison(&mut self) -> Result<CellVal, String> {
        let mut left = self.parse_concat()?;
        loop {
            if self.consume_str("<=") {
                let r = self.parse_concat()?;
                left = CellVal::Bool(left.cmp_excel(&r) != Ordering::Greater);
            } else if self.consume_str(">=") {
                let r = self.parse_concat()?;
                left = CellVal::Bool(left.cmp_excel(&r) != Ordering::Less);
            } else if self.consume_str("<>") || self.consume_str("!=") {
                let r = self.parse_concat()?;
                left = CellVal::Bool(left.cmp_excel(&r) != Ordering::Equal);
            } else if self.consume('=') {
                let r = self.parse_concat()?;
                left = CellVal::Bool(left.cmp_excel(&r) == Ordering::Equal);
            } else if self.consume('<') {
                let r = self.parse_concat()?;
                left = CellVal::Bool(left.cmp_excel(&r) == Ordering::Less);
            } else if self.consume('>') {
                let r = self.parse_concat()?;
                left = CellVal::Bool(left.cmp_excel(&r) == Ordering::Greater);
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn parse_concat(&mut self) -> Result<CellVal, String> {
        let mut left = self.parse_expr()?;
        while self.consume('&') {
            let right = self.parse_expr()?;
            left = CellVal::Text(format!("{}{}", left.to_text(), right.to_text()));
        }
        Ok(left)
    }

    fn parse_expr(&mut self) -> Result<CellVal, String> {
        let mut left = self.parse_term()?;
        loop {
            if self.consume('+') {
                let r = self.parse_term()?;
                left = CellVal::Number(left.as_f64()? + r.as_f64()?);
            } else if self.consume('-') {
                let r = self.parse_term()?;
                left = CellVal::Number(left.as_f64()? - r.as_f64()?);
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<CellVal, String> {
        let mut left = self.parse_power()?;
        loop {
            if self.consume('*') {
                let r = self.parse_power()?;
                left = CellVal::Number(left.as_f64()? * r.as_f64()?);
            } else if self.consume('/') {
                let r = self.parse_power()?.as_f64()?;
                if r == 0.0 {
                    return Err("#DIV/0!".into());
                }
                let q = left.as_f64()? / r;
                if !q.is_finite() {
                    return Err("#NUM!".into());
                }
                left = CellVal::Number(q);
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn parse_power(&mut self) -> Result<CellVal, String> {
        let base = self.parse_unary()?;
        if self.consume('^') {
            let exp = self.parse_power()?;
            Ok(CellVal::Number(base.as_f64()?.powf(exp.as_f64()?)))
        } else {
            Ok(base)
        }
    }

    fn parse_unary(&mut self) -> Result<CellVal, String> {
        if self.consume('-') {
            return Ok(CellVal::Number(-self.parse_unary()?.as_f64()?));
        }
        if self.consume('+') {
            return self.parse_unary();
        }
        let mut v = self.parse_primary()?;
        while self.consume('%') {
            v = CellVal::Number(v.as_f64()? / 100.0);
        }
        Ok(v)
    }

    /// Try to read a sheet prefix like `'GST Ledger'!` or `Sheet2!` before a cell reference.
    fn try_parse_sheet_prefix(&mut self) -> Option<(usize, &'a Sheet)> {
        self.skip_ws();
        let saved = self.pos;
        if self.src[self.pos..].starts_with('\'') {
            let rest = &self.src[self.pos + 1..];
            if let Some(close) = rest.find('\'') {
                let after = self.pos + 1 + close + 1;
                if self.src[after..].starts_with('!') {
                    let name = &rest[..close];
                    self.pos = after + 1;
                    return self.resolve_sheet(name);
                }
            }
            self.pos = saved;
            return None;
        }
        let mut end = self.pos;
        while let Some(b) = self.src.as_bytes().get(end) {
            if b.is_ascii_alphanumeric() || *b == b'_' {
                end += 1;
            } else {
                break;
            }
        }
        if end > self.pos && self.src.as_bytes().get(end) == Some(&b'!') {
            let name = &self.src[self.pos..end];
            self.pos = end + 1;
            return self.resolve_sheet(name);
        }
        self.pos = saved;
        None
    }

    fn read_ref_token(&mut self) -> Option<String> {
        let start = self.pos;
        while let Some(b) = self.src.as_bytes().get(self.pos) {
            if b.is_ascii_alphanumeric() || *b == b'$' || *b == b'.' || *b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos > start {
            Some(self.src[start..self.pos].to_string())
        } else {
            None
        }
    }

    fn parse_primary(&mut self) -> Result<CellVal, String> {
        self.skip_ws();
        if self.consume('(') {
            let v = self.parse_comparison()?;
            if !self.consume(')') {
                return Err("#VALUE!".into());
            }
            return Ok(v);
        }
        // Quoted string literal preserving full text (supports doubled `""` escapes).
        if self.src[self.pos..].starts_with('"') {
            self.pos += 1;
            let mut buf = String::new();
            while let Some(ch) = self.src[self.pos..].chars().next() {
                self.pos += ch.len_utf8();
                if ch == '"' {
                    if self.src[self.pos..].starts_with('"') {
                        self.pos += 1;
                        buf.push('"');
                    } else {
                        return Ok(CellVal::Text(buf));
                    }
                } else {
                    buf.push(ch);
                }
            }
            return Err("#VALUE!".into());
        }
        let start = self.pos;
        if let Some(c) = self.peek()
            && (c.is_ascii_digit() || c == '.')
        {
            while let Some(b) = self.src.as_bytes().get(self.pos) {
                if b.is_ascii_digit() || *b == b'.' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let num = self.src[start..self.pos]
                .parse::<f64>()
                .map_err(|_| "#VALUE!".to_string())?;
            return Ok(CellVal::Number(num));
        }

        // Cross-sheet reference `'Sheet'!A1` or `Sheet2!A1`.
        let before_sheet = self.pos;
        if let Some((t_idx, t_sheet)) = self.try_parse_sheet_prefix() {
            let tok = self.read_ref_token().ok_or_else(|| "#REF!".to_string())?;
            let (r, c) = parse_cell_ref(&tok).ok_or_else(|| "#REF!".to_string())?;
            return eval_depth_val(self.wb, t_sheet, t_idx, r, c, self.depth, self.ctx);
        }
        self.pos = before_sheet;

        if let Some(c) = self.peek()
            && (c.is_ascii_alphabetic() || c == '$')
        {
            let ident = self.read_ref_token().ok_or_else(|| "#NAME?".to_string())?;
            if !ident.contains('$') && self.consume('(') {
                return self.parse_call(&ident.to_ascii_uppercase());
            }
            if ident.eq_ignore_ascii_case("TRUE") {
                return Ok(CellVal::Bool(true));
            }
            if ident.eq_ignore_ascii_case("FALSE") {
                return Ok(CellVal::Bool(false));
            }
            let (r, c) = parse_cell_ref(&ident).ok_or_else(|| "#NAME?".to_string())?;
            return eval_depth_val(self.wb, self.sheet, self.sheet_idx, r, c, self.depth, self.ctx);
        }
        Err("#VALUE!".into())
    }

    fn parse_args(&mut self) -> Result<Vec<Arg<'a>>, String> {
        let mut args = Vec::new();
        self.skip_ws();
        if self.peek() == Some(')') {
            self.pos += 1;
            return Ok(args);
        }
        loop {
            self.skip_ws();
            let saved = self.pos;
            let target = self
                .try_parse_sheet_prefix()
                .unwrap_or((self.sheet_idx, self.sheet));
            let after_sheet = self.pos;
            if let Some(c) = self.peek()
                && (c.is_ascii_alphabetic() || c == '$')
            {
                let mut end = self.pos;
                while let Some(b) = self.src.as_bytes().get(end) {
                    if b.is_ascii_alphanumeric() || *b == b':' || *b == b'$' {
                        end += 1;
                    } else {
                        break;
                    }
                }
                let slice = &self.src[after_sheet..end];
                if let Some((a, b)) = slice.split_once(':')
                    && let (Some((r0, c0)), Some((r1, c1))) = (parse_cell_ref(a), parse_cell_ref(b))
                {
                    let (rlo, rhi) = (r0.min(r1), r0.max(r1));
                    let (clo, chi) = (c0.min(c1), c0.max(c1));
                    args.push(Arg::Range {
                        sheet: target.1,
                        sheet_idx: target.0,
                        r0: rlo,
                        c0: clo,
                        r1: rhi,
                        c1: chi,
                    });
                    self.pos = end;
                    if self.consume(',') {
                        continue;
                    }
                    if self.consume(')') {
                        return Ok(args);
                    }
                    return Err("#VALUE!".into());
                }
            }
            self.pos = saved;
            args.push(Arg::Val(self.parse_comparison()?));
            if self.consume(',') {
                continue;
            }
            if self.consume(')') {
                return Ok(args);
            }
            return Err("#VALUE!".into());
        }
    }

    fn flatten_vals(&self, args: &[Arg<'a>]) -> Vec<CellVal> {
        let mut out = Vec::new();
        for a in args {
            match a {
                Arg::Val(v) => out.push(v.clone()),
                Arg::Range { sheet, sheet_idx, r0, c0, r1, c1 } => {
                    let area = (r1 - r0 + 1).saturating_mul(c1 - c0 + 1);
                    if area > 10_000 {
                        for (&(r, c), _) in sheet.cells.range((*r0, 0)..=(*r1, usize::MAX)) {
                            if c >= *c0 && c <= *c1
                                && let Ok(v) = eval_depth_val(self.wb, sheet, *sheet_idx, r, c, self.depth, self.ctx)
                            {
                                out.push(v);
                            }
                        }
                    } else {
                        for r in *r0..=*r1 {
                            for c in *c0..=*c1 {
                                if let Ok(v) = eval_depth_val(self.wb, sheet, *sheet_idx, r, c, self.depth, self.ctx) {
                                    out.push(v);
                                }
                            }
                        }
                    }
                }
            }
        }
        out
    }

    fn flatten_nums(&self, args: &[Arg<'a>]) -> Vec<f64> {
        let mut out = Vec::new();
        for a in args {
            match a {
                Arg::Val(v) => {
                    if let Some(n) = v.as_f64_opt() {
                        out.push(n);
                    }
                }
                Arg::Range { sheet, sheet_idx, r0, c0, r1, c1 } => {
                    for (&(r, c), raw) in sheet.cells.range((*r0, 0)..=(*r1, usize::MAX)) {
                        if c >= *c0
                            && c <= *c1
                            && !raw.trim().is_empty()
                            && let Ok(v) = eval_depth_val(self.wb, sheet, *sheet_idx, r, c, self.depth, self.ctx)
                            && let Some(n) = v.as_f64_opt()
                        {
                            out.push(n);
                        }
                    }
                }
            }
        }
        out
    }

    fn flatten_nums_checked(&self, args: &[Arg<'a>]) -> Result<Vec<f64>, String> {
        let mut out = Vec::new();
        for a in args {
            match a {
                Arg::Val(v) => {
                    if let Some(n) = v.as_f64_opt() {
                        out.push(n);
                    }
                }
                Arg::Range { sheet, sheet_idx, r0, c0, r1, c1 } => {
                    for (&(r, c), raw) in sheet.cells.range((*r0, 0)..=(*r1, usize::MAX)) {
                        if c >= *c0 && c <= *c1 && !raw.trim().is_empty() {
                            let v = eval_depth_val(self.wb, sheet, *sheet_idx, r, c, self.depth, self.ctx)?;
                            if let Some(n) = v.as_f64_opt() {
                                out.push(n);
                            }
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    fn val_at_offset(&self, a: &Arg<'a>, i: usize, j: usize) -> CellVal {
        match a {
            Arg::Val(v) => v.clone(),
            Arg::Range { sheet, sheet_idx, r0, c0, r1, c1 } => {
                let rr = *r0 + i;
                let cc = *c0 + j;
                if rr <= *r1 && cc <= *c1 {
                    eval_depth_val(self.wb, sheet, *sheet_idx, rr, cc, self.depth, self.ctx).unwrap_or(CellVal::Empty)
                } else {
                    CellVal::Empty
                }
            }
        }
    }

    /// Skip an unevaluated function argument expression (respecting nested parens and quoted strings).
    fn skip_arg_expr(&mut self) {
        let bytes = self.src.as_bytes();
        let mut depth = 0usize;
        let mut in_double = false;
        let mut in_single = false;
        while self.pos < bytes.len() {
            let b = bytes[self.pos];
            if in_double {
                self.pos += 1;
                if b == b'"' {
                    if bytes.get(self.pos) == Some(&b'"') {
                        self.pos += 1;
                    } else {
                        in_double = false;
                    }
                }
                continue;
            }
            if in_single {
                self.pos += 1;
                if b == b'\'' {
                    in_single = false;
                }
                continue;
            }
            match b {
                b'"' => { in_double = true; self.pos += 1; }
                b'\'' => { in_single = true; self.pos += 1; }
                b'(' => { depth += 1; self.pos += 1; }
                b')' => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                    self.pos += 1;
                }
                b',' if depth == 0 => break,
                _ => self.pos += 1,
            }
        }
    }

    #[allow(clippy::cognitive_complexity)]
    fn parse_call(&mut self, name: &str) -> Result<CellVal, String> {
        // Short-circuit `IFERROR(expr, fallback)` lazily (never evaluates unused fallback!).
        if name == "IFERROR" {
            let primary_res = self.parse_comparison();
            if !self.consume(',') {
                return Err("#VALUE!".into());
            }
            if primary_res.is_ok() {
                self.skip_arg_expr();
                if !self.consume(')') {
                    return Err("#VALUE!".into());
                }
                return primary_res;
            }
            let fallback = self.parse_comparison()?;
            if !self.consume(')') {
                return Err("#VALUE!".into());
            }
            return Ok(fallback);
        }
        if name == "IFNA" {
            let primary_res = self.parse_comparison();
            if !self.consume(',') {
                return Err("#VALUE!".into());
            }
            if !matches!(primary_res, Err(ref e) if e == "#N/A") {
                self.skip_arg_expr();
                if !self.consume(')') {
                    return Err("#VALUE!".into());
                }
                return primary_res;
            }
            let fallback = self.parse_comparison()?;
            if !self.consume(')') {
                return Err("#VALUE!".into());
            }
            return Ok(fallback);
        }
        if name == "ISERROR" || name == "ISERR" || name == "ISNA" {
            let res = self.parse_comparison();
            if !self.consume(')') {
                return Err("#VALUE!".into());
            }
            let b = match name {
                "ISERROR" => res.is_err(),
                "ISERR" => matches!(res, Err(ref e) if e != "#N/A"),
                "ISNA" => matches!(res, Err(ref e) if e == "#N/A"),
                _ => false,
            };
            return Ok(CellVal::Bool(b));
        }
        if name == "ISBLANK" {
            self.skip_ws();
            let saved = self.pos;
            let target = self
                .try_parse_sheet_prefix()
                .unwrap_or((self.sheet_idx, self.sheet));
            if let Some(tok) = self.read_ref_token()
                && let Some((r, c)) = parse_cell_ref(&tok)
                && self.consume(')')
            {
                return Ok(CellVal::Bool(target.1.get_raw(r, c).trim().is_empty()));
            }
            self.pos = saved;
            let v = self.parse_comparison()?;
            if !self.consume(')') {
                return Err("#VALUE!".into());
            }
            return Ok(CellVal::Bool(matches!(v, CellVal::Empty)));
        }
        // `SPARKLINE(...)` renders as a vector mini-chart in the UI grid!
        if name == "SPARKLINE" {
            let _ = self.parse_args()?;
            return Ok(CellVal::Text(String::new()));
        }

        let args = self.parse_args()?;
        let nums_res = match name {
            "SUM" | "AVERAGE" | "AVG" | "MIN" | "MAX" | "PRODUCT" | "SUMSQ" => {
                self.flatten_nums_checked(&args)
            }
            _ => Ok(self.flatten_nums(&args)),
        };
        let nums = nums_res?;
        let n0 = |idx: usize, default: f64| -> f64 { nums.get(idx).copied().unwrap_or(default) };
        let v_arg = |idx: usize| -> CellVal {
            match args.get(idx) {
                Some(Arg::Val(v)) => v.clone(),
                Some(Arg::Range { sheet, sheet_idx, r0, c0, .. }) => {
                    eval_depth_val(self.wb, sheet, *sheet_idx, *r0, *c0, self.depth, self.ctx).unwrap_or(CellVal::Empty)
                }
                None => CellVal::Empty,
            }
        };

        match name {
            // === Logical ===
            "TRUE" => Ok(CellVal::Bool(true)),
            "FALSE" => Ok(CellVal::Bool(false)),
            "IF" => {
                let cond = v_arg(0).as_bool();
                Ok(if cond { v_arg(1) } else { v_arg(2) })
            }
            "IFS" => {
                let mut i = 0;
                while i + 1 < args.len() {
                    if v_arg(i).as_bool() {
                        return Ok(v_arg(i + 1));
                    }
                    i += 2;
                }
                Err("#N/A".into())
            }
            "SWITCH" => {
                if args.len() < 3 {
                    return Err("#VALUE!".into());
                }
                let expr = v_arg(0);
                let mut i = 1;
                while i + 1 < args.len() {
                    if expr.cmp_excel(&v_arg(i)) == Ordering::Equal {
                        return Ok(v_arg(i + 1));
                    }
                    i += 2;
                }
                if args.len() % 2 == 0 {
                    Ok(v_arg(args.len() - 1))
                } else {
                    Err("#N/A".into())
                }
            }
            "AND" => Ok(CellVal::Bool(
                self.flatten_vals(&args).iter().filter(|v| !matches!(v, CellVal::Empty)).all(|v| v.as_bool()),
            )),
            "OR" => Ok(CellVal::Bool(
                self.flatten_vals(&args).iter().filter(|v| !matches!(v, CellVal::Empty)).any(|v| v.as_bool()),
            )),
            "XOR" => {
                let count = self.flatten_vals(&args).iter().filter(|v| !matches!(v, CellVal::Empty) && v.as_bool()).count();
                Ok(CellVal::Bool(count % 2 == 1))
            }
            "NOT" => Ok(CellVal::Bool(!v_arg(0).as_bool())),

            // === Math & Aggregation ===
            "SUM" => Ok(CellVal::Number(nums.into_iter().sum())),
            "PRODUCT" => Ok(CellVal::Number(if nums.is_empty() { 0.0 } else { nums.into_iter().product() })),
            "SUMSQ" => Ok(CellVal::Number(nums.into_iter().map(|x| x * x).sum())),
            "AVERAGE" | "AVG" => {
                if nums.is_empty() {
                    Err("#DIV/0!".into())
                } else {
                    Ok(CellVal::Number(nums.iter().sum::<f64>() / nums.len() as f64))
                }
            }
            "MIN" => Ok(CellVal::Number(if nums.is_empty() { 0.0 } else { nums.into_iter().fold(f64::INFINITY, f64::min) })),
            "MAX" => Ok(CellVal::Number(if nums.is_empty() { 0.0 } else { nums.into_iter().fold(f64::NEG_INFINITY, f64::max) })),
            "COUNT" => Ok(CellVal::Number(nums.len() as f64)),
            "COUNTA" => {
                let mut total = 0usize;
                for a in &args {
                    match a {
                        Arg::Val(CellVal::Empty) => {}
                        Arg::Val(_) => total += 1,
                        Arg::Range { sheet, r0, c0, r1, c1, .. } => {
                            for r in *r0..=*r1 {
                                for c in *c0..=*c1 {
                                    if !sheet.get_raw(r, c).trim().is_empty() {
                                        total += 1;
                                    }
                                }
                            }
                        }
                    }
                }
                Ok(CellVal::Number(total as f64))
            }
            "COUNTBLANK" => {
                let mut blanks = 0usize;
                for a in &args {
                    if let Arg::Range { sheet, r0, c0, r1, c1, .. } = a {
                        for r in *r0..=*r1 {
                            for c in *c0..=*c1 {
                                if sheet.get_raw(r, c).trim().is_empty() {
                                    blanks += 1;
                                }
                            }
                        }
                    }
                }
                Ok(CellVal::Number(blanks as f64))
            }
            "COUNTIF" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let crit = v_arg(1);
                let mut count = 0usize;
                if let Arg::Range { sheet, sheet_idx, r0, c0, r1, c1 } = &args[0] {
                    for r in *r0..=*r1 {
                        for c in *c0..=*c1 {
                            let val = eval_depth_val(self.wb, sheet, *sheet_idx, r, c, self.depth, self.ctx).unwrap_or(CellVal::Empty);
                            if val.matches_criteria(&crit) {
                                count += 1;
                            }
                        }
                    }
                } else if v_arg(0).matches_criteria(&crit) {
                    count = 1;
                }
                Ok(CellVal::Number(count as f64))
            }
            "COUNTIFS" => {
                if args.len() < 2 || args.len() % 2 != 0 {
                    return Err("#VALUE!".into());
                }
                let (h, w) = range_dims(&args[0]);
                let mut count = 0usize;
                for i in 0..h {
                    for j in 0..w {
                        let mut ok = true;
                        for pair in args.chunks_exact(2) {
                            let crit = arg_scalar(self.wb, &pair[1], self.depth, self.ctx);
                            if !self.val_at_offset(&pair[0], i, j).matches_criteria(&crit) {
                                ok = false;
                                break;
                            }
                        }
                        if ok {
                            count += 1;
                        }
                    }
                }
                Ok(CellVal::Number(count as f64))
            }
            "SUMIF" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let crit = v_arg(1);
                let mut total = 0.0;
                if let Arg::Range { sheet, sheet_idx, r0, c0, r1, c1 } = &args[0] {
                    let sum_rng = args.get(2);
                    for (i, r) in (*r0..=*r1).enumerate() {
                        for (j, c) in (*c0..=*c1).enumerate() {
                            let val = eval_depth_val(self.wb, sheet, *sheet_idx, r, c, self.depth, self.ctx).unwrap_or(CellVal::Empty);
                            if val.matches_criteria(&crit) {
                                let sv = if let Some(sr) = sum_rng {
                                    self.val_at_offset(sr, i, j)
                                } else {
                                    val
                                };
                                total += sv.as_f64_opt().unwrap_or(0.0);
                            }
                        }
                    }
                }
                Ok(CellVal::Number(total))
            }
            "SUMIFS" => {
                if args.len() < 3 || args.len() % 2 != 1 {
                    return Err("#VALUE!".into());
                }
                let (h, w) = range_dims(&args[0]);
                let mut total = 0.0;
                for i in 0..h {
                    for j in 0..w {
                        let mut ok = true;
                        for pair in args[1..].chunks_exact(2) {
                            let crit = arg_scalar(self.wb, &pair[1], self.depth, self.ctx);
                            if !self.val_at_offset(&pair[0], i, j).matches_criteria(&crit) {
                                ok = false;
                                break;
                            }
                        }
                        if ok {
                            total += self.val_at_offset(&args[0], i, j).as_f64_opt().unwrap_or(0.0);
                        }
                    }
                }
                Ok(CellVal::Number(total))
            }
            "AVERAGEIF" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let crit = v_arg(1);
                let mut total = 0.0;
                let mut cnt = 0usize;
                if let Arg::Range { sheet, sheet_idx, r0, c0, r1, c1 } = &args[0] {
                    let avg_rng = args.get(2);
                    for (i, r) in (*r0..=*r1).enumerate() {
                        for (j, c) in (*c0..=*c1).enumerate() {
                            let val = eval_depth_val(self.wb, sheet, *sheet_idx, r, c, self.depth, self.ctx).unwrap_or(CellVal::Empty);
                            if val.matches_criteria(&crit) {
                                let sv = if let Some(sr) = avg_rng { self.val_at_offset(sr, i, j) } else { val };
                                if let Some(n) = sv.as_f64_opt() {
                                    total += n;
                                    cnt += 1;
                                }
                            }
                        }
                    }
                }
                if cnt == 0 { Err("#DIV/0!".into()) } else { Ok(CellVal::Number(total / cnt as f64)) }
            }
            "AVERAGEIFS" | "MAXIFS" | "MINIFS" => {
                if args.len() < 3 || args.len() % 2 != 1 {
                    return Err("#VALUE!".into());
                }
                let (h, w) = range_dims(&args[0]);
                let mut vals = Vec::new();
                for i in 0..h {
                    for j in 0..w {
                        let mut ok = true;
                        for pair in args[1..].chunks_exact(2) {
                            let crit = arg_scalar(self.wb, &pair[1], self.depth, self.ctx);
                            if !self.val_at_offset(&pair[0], i, j).matches_criteria(&crit) {
                                ok = false;
                                break;
                            }
                        }
                        if ok && let Some(n) = self.val_at_offset(&args[0], i, j).as_f64_opt() {
                            vals.push(n);
                        }
                    }
                }
                match name {
                    "AVERAGEIFS" => if vals.is_empty() { Err("#DIV/0!".into()) } else { Ok(CellVal::Number(vals.iter().sum::<f64>() / vals.len() as f64)) },
                    "MAXIFS" => Ok(CellVal::Number(vals.into_iter().fold(0.0f64.min(f64::NEG_INFINITY), f64::max))),
                    _ => Ok(CellVal::Number(if vals.is_empty() { 0.0 } else { vals.into_iter().fold(f64::INFINITY, f64::min) })),
                }
            }
            "SUMPRODUCT" => {
                if args.len() < 2 {
                    return Ok(CellVal::Number(nums.into_iter().sum()));
                }
                let a = self.flatten_nums(&args[0..1]);
                let b = self.flatten_nums(&args[1..2]);
                Ok(CellVal::Number(a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()))
            }

            // === Statistical ===
            "MEDIAN" => {
                if nums.is_empty() {
                    return Ok(CellVal::Number(0.0));
                }
                let mut sorted = nums;
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
                let mid = sorted.len() / 2;
                Ok(CellVal::Number(if sorted.len() % 2 == 1 {
                    sorted[mid]
                } else {
                    (sorted[mid - 1] + sorted[mid]) * 0.5
                }))
            }
            "STDEV" | "STDEV.S" | "STDEVP" | "STDEV.P" | "VAR" | "VAR.S" | "VARP" | "VAR.P" => {
                let sample = matches!(name, "STDEV" | "STDEV.S" | "VAR" | "VAR.S");
                let denom = if sample { nums.len().saturating_sub(1) } else { nums.len() };
                if denom == 0 {
                    return Err("#DIV/0!".into());
                }
                let mean = nums.iter().sum::<f64>() / nums.len() as f64;
                let var = nums.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / denom as f64;
                Ok(CellVal::Number(if name.starts_with("STDEV") { var.sqrt() } else { var }))
            }
            "LARGE" | "SMALL" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let mut vals = self.flatten_nums(&args[0..1]);
                let k = v_arg(1).as_f64()?.round() as usize;
                if k == 0 || k > vals.len() {
                    return Err("#NUM!".into());
                }
                vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
                Ok(CellVal::Number(if name == "LARGE" { vals[vals.len() - k] } else { vals[k - 1] }))
            }
            "RANK" | "RANK.EQ" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let target = v_arg(0).as_f64()?;
                let mut vals = self.flatten_nums(&args[1..2]);
                let asc = args.get(2).map(|a| arg_scalar(self.wb, a, self.depth, self.ctx).as_f64_opt().unwrap_or(0.0) != 0.0).unwrap_or(false);
                if asc {
                    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
                } else {
                    vals.sort_by(|a, b| b.partial_cmp(a).unwrap_or(Ordering::Equal));
                }
                vals.iter()
                    .position(|v| (*v - target).abs() <= 1e-9)
                    .map(|i| CellVal::Number((i + 1) as f64))
                    .ok_or_else(|| "#N/A".into())
            }
            "MODE" => {
                if nums.is_empty() {
                    return Err("#N/A".into());
                }
                let mut best = nums[0];
                let mut best_cnt = 0usize;
                for &x in &nums {
                    let c = nums.iter().filter(|&&y| (x - y).abs() <= 1e-9).count();
                    if c > best_cnt {
                        best_cnt = c;
                        best = x;
                    }
                }
                if best_cnt <= 1 { Err("#N/A".into()) } else { Ok(CellVal::Number(best)) }
            }
            "PERCENTILE" | "QUARTILE" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let mut vals = self.flatten_nums(&args[0..1]);
                if vals.is_empty() {
                    return Err("#NUM!".into());
                }
                vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
                let p = if name == "QUARTILE" { v_arg(1).as_f64()? / 4.0 } else { v_arg(1).as_f64()? };
                if !(0.0..=1.0).contains(&p) {
                    return Err("#NUM!".into());
                }
                let idx = p * (vals.len() - 1) as f64;
                let lo = idx.floor() as usize;
                let hi = idx.ceil() as usize;
                let frac = idx - lo as f64;
                Ok(CellVal::Number(vals[lo] + (vals[hi] - vals[lo]) * frac))
            }
            "GEOMEAN" => {
                if nums.is_empty() || nums.iter().any(|&x| x <= 0.0) {
                    return Err("#NUM!".into());
                }
                Ok(CellVal::Number(nums.iter().map(|x| x.ln()).sum::<f64>().div_euclid(nums.len() as f64).exp()))
            }
            "HARMEAN" => {
                if nums.is_empty() || nums.iter().any(|&x| x <= 0.0) {
                    return Err("#NUM!".into());
                }
                Ok(CellVal::Number(nums.len() as f64 / nums.iter().map(|x| 1.0 / x).sum::<f64>()))
            }

            // === Scalar Math & Trig ===
            "ABS" => Ok(CellVal::Number(n0(0, 0.0).abs())),
            "SIGN" => {
                let x = n0(0, 0.0);
                Ok(CellVal::Number(if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { 0.0 }))
            }
            "SQRT" => {
                let x = n0(0, 0.0);
                if x < 0.0 { Err("#NUM!".into()) } else { Ok(CellVal::Number(x.sqrt())) }
            }
            "POWER" => Ok(CellVal::Number(n0(0, 0.0).powf(n0(1, 1.0)))),
            "INT" => Ok(CellVal::Number(n0(0, 0.0).floor())),
            "TRUNC" => {
                let x = n0(0, 0.0);
                let d = n0(1, 0.0) as i32;
                let f = 10f64.powi(d.clamp(0, 8));
                Ok(CellVal::Number((x * f).trunc() / f))
            }
            "MOD" => {
                let a = n0(0, 0.0);
                let b = n0(1, 1.0);
                if b.abs() < 1e-15 { Err("#DIV/0!".into()) } else { Ok(CellVal::Number(a - b * (a / b).floor())) }
            }
            "ROUND" => {
                let x = n0(0, 0.0);
                let d = n0(1, 0.0) as i32;
                let factor = 10f64.powi(d.clamp(-8, 10));
                Ok(CellVal::Number((x * factor).round() / factor))
            }
            "ROUNDUP" => {
                let x = n0(0, 0.0);
                let d = n0(1, 0.0) as i32;
                let factor = 10f64.powi(d.clamp(0, 10));
                Ok(CellVal::Number(if x >= 0.0 { (x * factor).ceil() / factor } else { (x * factor).floor() / factor }))
            }
            "ROUNDDOWN" => {
                let x = n0(0, 0.0);
                let d = n0(1, 0.0) as i32;
                let factor = 10f64.powi(d.clamp(0, 10));
                Ok(CellVal::Number((x * factor).trunc() / factor))
            }
            "CEILING" => {
                let x = n0(0, 0.0);
                let sig = n0(1, 1.0);
                if sig.abs() < 1e-15 { Ok(CellVal::Number(0.0)) } else { Ok(CellVal::Number((x / sig).ceil() * sig)) }
            }
            "FLOOR" => {
                let x = n0(0, 0.0);
                let sig = n0(1, 1.0);
                if sig.abs() < 1e-15 { Err("#DIV/0!".into()) } else { Ok(CellVal::Number((x / sig).floor() * sig)) }
            }
            "EVEN" => {
                let x = n0(0, 0.0);
                let r = (x.abs() / 2.0).ceil() * 2.0;
                Ok(CellVal::Number(if x < 0.0 { -r } else { r }))
            }
            "ODD" => {
                let x = n0(0, 0.0);
                let mut r = x.abs().ceil();
                if r as i64 % 2 == 0 {
                    r += 1.0;
                }
                Ok(CellVal::Number(if x < 0.0 { -r } else { r }))
            }
            "PI" => Ok(CellVal::Number(std::f64::consts::PI)),
            "DEGREES" => Ok(CellVal::Number(n0(0, 0.0).to_degrees())),
            "RADIANS" => Ok(CellVal::Number(n0(0, 0.0).to_radians())),
            "SIN" => Ok(CellVal::Number(n0(0, 0.0).sin())),
            "COS" => Ok(CellVal::Number(n0(0, 0.0).cos())),
            "TAN" => Ok(CellVal::Number(n0(0, 0.0).tan())),
            "ASIN" => Ok(CellVal::Number(n0(0, 0.0).asin())),
            "ACOS" => Ok(CellVal::Number(n0(0, 0.0).acos())),
            "ATAN" => Ok(CellVal::Number(n0(0, 0.0).atan())),
            "LN" => {
                let x = n0(0, 0.0);
                if x <= 0.0 { Err("#NUM!".into()) } else { Ok(CellVal::Number(x.ln())) }
            }
            "LOG10" => {
                let x = n0(0, 0.0);
                if x <= 0.0 { Err("#NUM!".into()) } else { Ok(CellVal::Number(x.log10())) }
            }
            "LOG" => {
                let x = n0(0, 0.0);
                let base = n0(1, 10.0);
                if x <= 0.0 || base <= 0.0 || (base - 1.0).abs() < 1e-12 {
                    Err("#NUM!".into())
                } else {
                    Ok(CellVal::Number(x.log(base)))
                }
            }
            "EXP" => Ok(CellVal::Number(n0(0, 0.0).exp())),
            "FACT" => {
                let n = n0(0, 0.0).floor() as i64;
                if n < 0 {
                    return Err("#NUM!".into());
                }
                let mut f = 1.0f64;
                for i in 2..=n.min(170) {
                    f *= i as f64;
                }
                Ok(CellVal::Number(f))
            }

            // === Lookup & Reference ===
            "VLOOKUP" => {
                if args.len() < 3 {
                    return Err("#VALUE!".into());
                }
                let needle = v_arg(0);
                let col_idx = v_arg(2).as_f64()?.round() as usize;
                if col_idx == 0 {
                    return Err("#VALUE!".into());
                }
                if let Arg::Range { sheet, sheet_idx, r0, c0, r1, .. } = &args[1] {
                    for r in *r0..=*r1 {
                        let key = eval_depth_val(self.wb, sheet, *sheet_idx, r, *c0, self.depth, self.ctx).unwrap_or(CellVal::Empty);
                        if key.cmp_excel(&needle) == Ordering::Equal {
                            return eval_depth_val(self.wb, sheet, *sheet_idx, r, *c0 + col_idx - 1, self.depth, self.ctx);
                        }
                    }
                    Err("#N/A".into())
                } else {
                    Err("#VALUE!".into())
                }
            }
            "HLOOKUP" => {
                if args.len() < 3 {
                    return Err("#VALUE!".into());
                }
                let needle = v_arg(0);
                let row_idx = v_arg(2).as_f64()?.round() as usize;
                if row_idx == 0 {
                    return Err("#VALUE!".into());
                }
                if let Arg::Range { sheet, sheet_idx, r0, c0, c1, .. } = &args[1] {
                    for c in *c0..=*c1 {
                        let key = eval_depth_val(self.wb, sheet, *sheet_idx, *r0, c, self.depth, self.ctx).unwrap_or(CellVal::Empty);
                        if key.cmp_excel(&needle) == Ordering::Equal {
                            return eval_depth_val(self.wb, sheet, *sheet_idx, *r0 + row_idx - 1, c, self.depth, self.ctx);
                        }
                    }
                    Err("#N/A".into())
                } else {
                    Err("#VALUE!".into())
                }
            }
            "XLOOKUP" => {
                if args.len() < 3 {
                    return Err("#VALUE!".into());
                }
                let needle = v_arg(0);
                let lookup_vals = self.flatten_vals(&args[1..2]);
                let return_vals = self.flatten_vals(&args[2..3]);
                let if_not_found = args.get(3).map(|a| arg_scalar(self.wb, a, self.depth, self.ctx));
                if let Some(idx) = lookup_vals.iter().position(|v| v.cmp_excel(&needle) == Ordering::Equal) {
                    Ok(return_vals.get(idx).cloned().unwrap_or(CellVal::Empty))
                } else if let Some(fb) = if_not_found {
                    Ok(fb)
                } else {
                    Err("#N/A".into())
                }
            }
            "XMATCH" | "MATCH" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let needle = v_arg(0);
                let vals = self.flatten_vals(&args[1..2]);
                vals.iter()
                    .position(|v| v.cmp_excel(&needle) == Ordering::Equal)
                    .map(|i| CellVal::Number((i + 1) as f64))
                    .ok_or_else(|| "#N/A".into())
            }
            "INDEX" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let r_off = (v_arg(1).as_f64()?.round() as usize).saturating_sub(1);
                let c_off = args
                    .get(2)
                    .map(|a| (arg_scalar(self.wb, a, self.depth, self.ctx).as_f64_opt().unwrap_or(1.0).round() as usize).saturating_sub(1))
                    .unwrap_or(0);
                if let Arg::Range { sheet, sheet_idx, r0, c0, r1, c1 } = &args[0] {
                    let tr = *r0 + r_off;
                    let tc = *c0 + c_off;
                    if tr > *r1 || tc > *c1 {
                        return Err("#REF!".into());
                    }
                    eval_depth_val(self.wb, sheet, *sheet_idx, tr, tc, self.depth, self.ctx)
                } else {
                    Err("#VALUE!".into())
                }
            }
            "CHOOSE" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let idx = v_arg(0).as_f64()?.round() as usize;
                if idx == 0 || idx >= args.len() {
                    return Err("#VALUE!".into());
                }
                Ok(v_arg(idx))
            }
            "ROW" => match args.first() {
                Some(Arg::Range { r0, .. }) => Ok(CellVal::Number((*r0 + 1) as f64)),
                _ => Ok(CellVal::Number((self.current_row + 1) as f64)),
            },
            "COLUMN" => match args.first() {
                Some(Arg::Range { c0, .. }) => Ok(CellVal::Number((*c0 + 1) as f64)),
                _ => Ok(CellVal::Number((self.current_col + 1) as f64)),
            },
            "ROWS" => match args.first() {
                Some(Arg::Range { r0, r1, .. }) => Ok(CellVal::Number((r1 - r0 + 1) as f64)),
                _ => Ok(CellVal::Number(1.0)),
            },
            "COLUMNS" => match args.first() {
                Some(Arg::Range { c0, c1, .. }) => Ok(CellVal::Number((c1 - c0 + 1) as f64)),
                _ => Ok(CellVal::Number(1.0)),
            },
            "TRANSPOSE" => Ok(v_arg(0)),

            // === Dynamic Arrays (scalar/preview representation for single-cell display) ===
            "UNIQUE" => {
                let vals = self.flatten_vals(&args[..args.len().min(1)]);
                let mut seen = Vec::new();
                for v in vals {
                    let t = v.to_text();
                    if !t.is_empty() && !seen.iter().any(|s: &String| s.eq_ignore_ascii_case(&t)) {
                        seen.push(t);
                    }
                }
                Ok(CellVal::Text(seen.join(", ")))
            }
            "FILTER" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let data = self.flatten_vals(&args[0..1]);
                let inc = self.flatten_vals(&args[1..2]);
                let out: Vec<String> = data
                    .iter()
                    .zip(inc.iter())
                    .filter(|(_, flag)| flag.as_bool())
                    .map(|(v, _)| v.to_text())
                    .collect();
                if out.is_empty() {
                    Ok(args.get(2).map(|a| arg_scalar(self.wb, a, self.depth, self.ctx)).unwrap_or_else(|| CellVal::Text(String::new())))
                } else {
                    Ok(CellVal::Text(out.join(", ")))
                }
            }
            "SORT" => {
                let mut vals = self.flatten_vals(&args[..args.len().min(1)]);
                vals.retain(|v| !matches!(v, CellVal::Empty));
                let desc = args.get(2).map(|a| arg_scalar(self.wb, a, self.depth, self.ctx).as_f64_opt().unwrap_or(1.0) < 0.0).unwrap_or(false);
                vals.sort_by(|a, b| if desc { b.cmp_excel(a) } else { a.cmp_excel(b) });
                Ok(CellVal::Text(vals.into_iter().map(|v| v.to_text()).collect::<Vec<_>>().join(", ")))
            }
            "SEQUENCE" => {
                let rows = n0(0, 1.0).max(1.0) as usize;
                let cols = n0(1, 1.0).max(1.0) as usize;
                let start = n0(2, 1.0);
                let step = n0(3, 1.0);
                let total = (rows * cols).min(20);
                let items: Vec<String> = (0..total)
                    .map(|i| format_number_plain(start + i as f64 * step))
                    .collect();
                Ok(CellVal::Text(items.join(", ")))
            }
            "RAND" => {
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos())
                    .unwrap_or(42);
                Ok(CellVal::Number((nanos % 10000) as f64 / 10000.0))
            }
            "RANDBETWEEN" => {
                let lo = n0(0, 0.0).round() as i64;
                let hi = n0(1, 100.0).round() as i64;
                if lo > hi {
                    return Err("#NUM!".into());
                }
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() as i64)
                    .unwrap_or(1);
                let span = (hi - lo + 1).max(1);
                Ok(CellVal::Number((lo + nanos.rem_euclid(span)) as f64))
            }

            // === Text ===
            "CONCAT" | "CONCATENATE" => {
                let mut out = String::new();
                for v in self.flatten_vals(&args) {
                    out.push_str(&v.to_text());
                }
                Ok(CellVal::Text(out))
            }
            "TEXTJOIN" => {
                if args.len() < 3 {
                    return Err("#VALUE!".into());
                }
                let delim = v_arg(0).to_text();
                let ignore_empty = v_arg(1).as_bool();
                let mut parts = Vec::new();
                for v in self.flatten_vals(&args[2..]) {
                    let t = v.to_text();
                    if ignore_empty && t.is_empty() {
                        continue;
                    }
                    parts.push(t);
                }
                Ok(CellVal::Text(parts.join(&delim)))
            }
            "LEFT" => {
                let s = v_arg(0).to_text();
                let n = args.get(1).map(|a| arg_scalar(self.wb, a, self.depth, self.ctx).as_f64_opt().unwrap_or(1.0).max(0.0) as usize).unwrap_or(1);
                Ok(CellVal::Text(s.chars().take(n).collect()))
            }
            "RIGHT" => {
                let s = v_arg(0).to_text();
                let n = args.get(1).map(|a| arg_scalar(self.wb, a, self.depth, self.ctx).as_f64_opt().unwrap_or(1.0).max(0.0) as usize).unwrap_or(1);
                let chars: Vec<char> = s.chars().collect();
                let start = chars.len().saturating_sub(n);
                Ok(CellVal::Text(chars[start..].iter().collect()))
            }
            "MID" => {
                let s = v_arg(0).to_text();
                let start = (v_arg(1).as_f64()?.round() as usize).saturating_sub(1);
                let len = v_arg(2).as_f64()?.max(0.0) as usize;
                Ok(CellVal::Text(s.chars().skip(start).take(len).collect()))
            }
            "LEN" => Ok(CellVal::Number(v_arg(0).to_text().chars().count() as f64)),
            "TRIM" => {
                let s = v_arg(0).to_text();
                Ok(CellVal::Text(s.split_whitespace().collect::<Vec<_>>().join(" ")))
            }
            "CLEAN" => {
                let s = v_arg(0).to_text();
                Ok(CellVal::Text(s.chars().filter(|c| !c.is_control()).collect()))
            }
            "UPPER" => Ok(CellVal::Text(v_arg(0).to_text().to_uppercase())),
            "LOWER" => Ok(CellVal::Text(v_arg(0).to_text().to_lowercase())),
            "PROPER" => {
                let s = v_arg(0).to_text();
                let mut out = String::with_capacity(s.len());
                let mut cap = true;
                for ch in s.chars() {
                    if ch.is_alphabetic() {
                        if cap {
                            for u in ch.to_uppercase() {
                                out.push(u);
                            }
                            cap = false;
                        } else {
                            for l in ch.to_lowercase() {
                                out.push(l);
                            }
                        }
                    } else {
                        out.push(ch);
                        cap = true;
                    }
                }
                Ok(CellVal::Text(out))
            }
            "FIND" | "SEARCH" => {
                let needle = v_arg(0).to_text();
                let hay = v_arg(1).to_text();
                let start = args.get(2).map(|a| (arg_scalar(self.wb, a, self.depth, self.ctx).as_f64_opt().unwrap_or(1.0) as usize).saturating_sub(1)).unwrap_or(0);
                let sub: String = hay.chars().skip(start).collect();
                let pos = if name == "SEARCH" {
                    sub.to_lowercase().find(&needle.to_lowercase())
                } else {
                    sub.find(&needle)
                };
                match pos {
                    Some(byte_idx) => Ok(CellVal::Number((start + sub[..byte_idx].chars().count() + 1) as f64)),
                    None => Err("#VALUE!".into()),
                }
            }
            "REPLACE" => {
                let old = v_arg(0).to_text();
                let start = (v_arg(1).as_f64()?.round() as usize).saturating_sub(1);
                let count = v_arg(2).as_f64()?.max(0.0) as usize;
                let repl = v_arg(3).to_text();
                let chars: Vec<char> = old.chars().collect();
                let mut out: String = chars.iter().take(start).collect();
                out.push_str(&repl);
                out.extend(chars.iter().skip(start + count));
                Ok(CellVal::Text(out))
            }
            "SUBSTITUTE" => {
                let text = v_arg(0).to_text();
                let old = v_arg(1).to_text();
                let new = v_arg(2).to_text();
                if let Some(inst) = args.get(3).and_then(|a| arg_scalar(self.wb, a, self.depth, self.ctx).as_f64_opt()) {
                    let target_n = inst.round() as usize;
                    let mut out = String::new();
                    let mut seen = 0usize;
                    let mut rest = text.as_str();
                    while let Some(pos) = rest.find(&old) {
                        seen += 1;
                        out.push_str(&rest[..pos]);
                        if seen == target_n {
                            out.push_str(&new);
                        } else {
                            out.push_str(&old);
                        }
                        rest = &rest[pos + old.len()..];
                    }
                    out.push_str(rest);
                    Ok(CellVal::Text(out))
                } else {
                    Ok(CellVal::Text(text.replace(&old, &new)))
                }
            }
            "REPT" => {
                let text = v_arg(0).to_text();
                let times = (v_arg(1).as_f64()?.max(0.0) as usize).min(1000);
                Ok(CellVal::Text(text.repeat(times)))
            }
            "EXACT" => Ok(CellVal::Bool(v_arg(0).to_text() == v_arg(1).to_text())),
            "VALUE" | "NUMBERVALUE" => {
                let s = v_arg(0).to_text();
                parse_number_loose(&s).map(CellVal::Number).ok_or_else(|| "#VALUE!".into())
            }
            "TEXT" => {
                let val = v_arg(0);
                let fmt = v_arg(1).to_text();
                if let Some(num) = val.as_f64_opt() {
                    if fmt.contains('%') {
                        Ok(CellVal::Text(format!("{:.1}%", num * 100.0)))
                    } else if fmt.contains('₹') {
                        Ok(CellVal::Text(bharat_indic::format_inr_paise((num * 100.0).round() as i64)))
                    } else if fmt.contains("0.00") || fmt.contains("#,##0.00") {
                        Ok(CellVal::Text(format!("{num:.2}")))
                    } else if fmt.eq_ignore_ascii_case("yyyy-mm-dd") {
                        Ok(CellVal::Text(serial_to_date(num).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_else(|| format_number_plain(num))))
                    } else if fmt.eq_ignore_ascii_case("dd/mm/yyyy") {
                        Ok(CellVal::Text(serial_to_date(num).map(|d| d.format("%d/%m/%Y").to_string()).unwrap_or_else(|| format_number_plain(num))))
                    } else {
                        Ok(CellVal::Text(format_number_plain(num)))
                    }
                } else {
                    Ok(CellVal::Text(val.to_text()))
                }
            }
            "CHAR" => {
                let code = v_arg(0).as_f64()?.round() as u32;
                Ok(CellVal::Text(char::from_u32(code).map(|c| c.to_string()).unwrap_or_default()))
            }
            "CODE" => Ok(CellVal::Number(v_arg(0).to_text().chars().next().map(|c| c as u32 as f64).unwrap_or(0.0))),
            "T" => match v_arg(0) {
                CellVal::Text(s) => Ok(CellVal::Text(s)),
                _ => Ok(CellVal::Text(String::new())),
            },

            // === Date & Time (via chrono) ===
            "DATE" => {
                let y = n0(0, 2026.0).round() as i32;
                let m = n0(1, 1.0).round() as u32;
                let d = n0(2, 1.0).round() as u32;
                NaiveDate::from_ymd_opt(y, m, d)
                    .map(|nd| CellVal::Number(date_to_serial(nd)))
                    .ok_or_else(|| "#NUM!".into())
            }
            "TODAY" => {
                let today = chrono::DateTime::from_timestamp(
                    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64,
                    0,
                )
                .map(|dt| dt.date_naive())
                .unwrap_or_else(|| NaiveDate::from_ymd_opt(2026, 12, 24).unwrap());
                Ok(CellVal::Number(date_to_serial(today)))
            }
            "NOW" => {
                let secs = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64;
                if let Some(now) = chrono::DateTime::from_timestamp(secs, 0) {
                    let frac = (now.hour() as f64 * 3600.0 + now.minute() as f64 * 60.0 + now.second() as f64) / 86400.0;
                    Ok(CellVal::Number(date_to_serial(now.date_naive()) + frac))
                } else {
                    let fallback = excel_epoch();
                    Ok(CellVal::Number(date_to_serial(fallback)))
                }
            }
            "YEAR" => val_to_date(&v_arg(0)).map(|d| CellVal::Number(d.year() as f64)).ok_or_else(|| "#VALUE!".into()),
            "MONTH" => val_to_date(&v_arg(0)).map(|d| CellVal::Number(d.month() as f64)).ok_or_else(|| "#VALUE!".into()),
            "DAY" => val_to_date(&v_arg(0)).map(|d| CellVal::Number(d.day() as f64)).ok_or_else(|| "#VALUE!".into()),
            "WEEKDAY" => val_to_date(&v_arg(0))
                .map(|d| CellVal::Number((d.weekday().num_days_from_sunday() + 1) as f64))
                .ok_or_else(|| "#VALUE!".into()),
            "DAYS" => {
                let end = val_to_date(&v_arg(0)).ok_or_else(|| "#VALUE!".to_string())?;
                let start = val_to_date(&v_arg(1)).ok_or_else(|| "#VALUE!".to_string())?;
                Ok(CellVal::Number((end - start).num_days() as f64))
            }
            "DATEDIF" => {
                let start = val_to_date(&v_arg(0)).ok_or_else(|| "#VALUE!".to_string())?;
                let end = val_to_date(&v_arg(1)).ok_or_else(|| "#VALUE!".to_string())?;
                let unit = v_arg(2).to_text().to_ascii_uppercase();
                let days = (end - start).num_days();
                Ok(CellVal::Number(match unit.as_str() {
                    "Y" => (end.year() - start.year()) as f64 - if (end.month(), end.day()) < (start.month(), start.day()) { 1.0 } else { 0.0 },
                    "M" => ((end.year() - start.year()) * 12 + end.month() as i32 - start.month() as i32) as f64,
                    _ => days as f64,
                }))
            }
            "EDATE" | "EOMONTH" => {
                let base = val_to_date(&v_arg(0)).ok_or_else(|| "#VALUE!".to_string())?;
                let months = v_arg(1).as_f64()?.round() as i32;
                let total_m = base.year() * 12 + (base.month() as i32 - 1) + months;
                let ny = total_m.div_euclid(12);
                let nm = (total_m.rem_euclid(12) + 1) as u32;
                let last_day = last_day_of_month(ny, nm);
                let nd = if name == "EOMONTH" { last_day } else { base.day().min(last_day) };
                NaiveDate::from_ymd_opt(ny, nm, nd)
                    .map(|d| CellVal::Number(date_to_serial(d)))
                    .ok_or_else(|| "#NUM!".into())
            }
            "DATEVALUE" => {
                parse_date_loose(&v_arg(0).to_text())
                    .map(|d| CellVal::Number(date_to_serial(d)))
                    .ok_or_else(|| "#VALUE!".into())
            }
            "TIME" => {
                let h = n0(0, 0.0);
                let m = n0(1, 0.0);
                let s = n0(2, 0.0);
                Ok(CellVal::Number((h * 3600.0 + m * 60.0 + s) / 86400.0))
            }
            "HOUR" => Ok(CellVal::Number(((n0(0, 0.0).fract() * 86400.0) / 3600.0).floor() % 24.0)),
            "MINUTE" => Ok(CellVal::Number(((n0(0, 0.0).fract() * 86400.0) / 60.0).floor() % 60.0)),
            "SECOND" => Ok(CellVal::Number((n0(0, 0.0).fract() * 86400.0).round() % 60.0)),

            // === Financial ===
            "PMT" => {
                let rate = n0(0, 0.0);
                let nper = n0(1, 1.0);
                let pv = n0(2, 0.0);
                let fv = n0(3, 0.0);
                if rate.abs() < 1e-12 {
                    Ok(CellVal::Number(-(pv + fv) / nper))
                } else {
                    let f = (1.0 + rate).powf(nper);
                    Ok(CellVal::Number(-(pv * f + fv) * rate / (f - 1.0)))
                }
            }
            "FV" => {
                let rate = n0(0, 0.0);
                let nper = n0(1, 1.0);
                let pmt = n0(2, 0.0);
                let pv = n0(3, 0.0);
                if rate.abs() < 1e-12 {
                    Ok(CellVal::Number(-(pv + pmt * nper)))
                } else {
                    let f = (1.0 + rate).powf(nper);
                    Ok(CellVal::Number(-(pv * f + pmt * (f - 1.0) / rate)))
                }
            }
            "PV" => {
                let rate = n0(0, 0.0);
                let nper = n0(1, 1.0);
                let pmt = n0(2, 0.0);
                let fv = n0(3, 0.0);
                if rate.abs() < 1e-12 {
                    Ok(CellVal::Number(-(fv + pmt * nper)))
                } else {
                    let f = (1.0 + rate).powf(nper);
                    Ok(CellVal::Number(-(fv + pmt * (f - 1.0) / rate) / f))
                }
            }
            "NPER" => {
                let rate = n0(0, 0.0);
                let pmt = n0(1, 0.0);
                let pv = n0(2, 0.0);
                if rate.abs() < 1e-12 {
                    if pmt.abs() < 1e-12 { Err("#DIV/0!".into()) } else { Ok(CellVal::Number(-pv / pmt)) }
                } else {
                    let num = pmt / rate;
                    let ratio = num / (pv + num);
                    if ratio <= 0.0 { Err("#NUM!".into()) } else { Ok(CellVal::Number(ratio.ln() / (1.0 + rate).ln())) }
                }
            }
            "NPV" => {
                if nums.len() < 2 {
                    return Ok(CellVal::Number(0.0));
                }
                let rate = nums[0];
                let mut total = 0.0;
                for (i, cf) in nums[1..].iter().enumerate() {
                    total += cf / (1.0 + rate).powi((i + 1) as i32);
                }
                Ok(CellVal::Number(total))
            }
            "SLN" => {
                let cost = n0(0, 0.0);
                let salvage = n0(1, 0.0);
                let life = n0(2, 1.0);
                if life.abs() < 1e-12 { Err("#DIV/0!".into()) } else { Ok(CellVal::Number((cost - salvage) / life)) }
            }
            "DDB" => {
                let cost = n0(0, 0.0);
                let salvage = n0(1, 0.0);
                let life = n0(2, 1.0);
                let period = n0(3, 1.0).max(1.0) as usize;
                let factor = if args.len() >= 4 { n0(4, 2.0) } else { 2.0 };
                if life <= 0.0 {
                    return Err("#NUM!".into());
                }
                let mut book = cost;
                let mut dep = 0.0;
                for _ in 0..period {
                    dep = (book * factor / life).min((book - salvage).max(0.0));
                    book -= dep;
                }
                Ok(CellVal::Number(dep))
            }
            "SYD" => {
                let cost = n0(0, 0.0);
                let salvage = n0(1, 0.0);
                let life = n0(2, 1.0);
                let per = n0(3, 1.0);
                let sum_years = life * (life + 1.0) * 0.5;
                if sum_years.abs() < 1e-12 {
                    Err("#DIV/0!".into())
                } else {
                    Ok(CellVal::Number((cost - salvage) * (life - per + 1.0) / sum_years))
                }
            }
            "EFFECT" => {
                let nominal = n0(0, 0.0);
                let npery = n0(1, 1.0).trunc();
                if nominal <= 0.0 || npery < 1.0 {
                    Err("#NUM!".into())
                } else {
                    Ok(CellVal::Number((1.0 + nominal / npery).powf(npery) - 1.0))
                }
            }
            "NOMINAL" => {
                let eff = n0(0, 0.0);
                let npery = n0(1, 1.0).trunc();
                if eff <= 0.0 || npery < 1.0 {
                    Err("#NUM!".into())
                } else {
                    Ok(CellVal::Number(npery * ((eff + 1.0).powf(1.0 / npery) - 1.0)))
                }
            }
            "IRR" => {
                let cfs = self.flatten_nums(&args[0..args.len().min(1)]);
                if cfs.len() < 2 {
                    return Err("#NUM!".into());
                }
                let mut r = args.get(1).and_then(|a| arg_scalar(self.wb, a, self.depth, self.ctx).as_f64_opt()).unwrap_or(0.1);
                for _ in 0..100 {
                    let mut npv = 0.0;
                    let mut dnpv = 0.0;
                    for (t, &cf) in cfs.iter().enumerate() {
                        let denom = (1.0 + r).powi(t as i32);
                        npv += cf / denom;
                        if t > 0 {
                            dnpv -= (t as f64) * cf / (denom * (1.0 + r));
                        }
                    }
                    if dnpv.abs() < 1e-14 {
                        break;
                    }
                    let next = r - npv / dnpv;
                    if !next.is_finite() || next <= -0.9999 {
                        return Err("#NUM!".into());
                    }
                    if (next - r).abs() < 1e-10 {
                        return Ok(CellVal::Number(next));
                    }
                    r = next;
                }
                Ok(CellVal::Number(r))
            }
            "XNPV" => {
                if args.len() < 3 {
                    return Err("#VALUE!".into());
                }
                let rate = n0(0, 0.0);
                let cfs = self.flatten_nums(&args[1..2]);
                let dates = self.flatten_nums(&args[2..3]);
                let n = cfs.len().min(dates.len());
                if n == 0 || rate <= -1.0 {
                    return Err("#NUM!".into());
                }
                let d0 = dates[0];
                let mut total = 0.0;
                for i in 0..n {
                    total += cfs[i] / (1.0 + rate).powf((dates[i] - d0) / 365.0);
                }
                Ok(CellVal::Number(total))
            }
            "XIRR" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let cfs = self.flatten_nums(&args[0..1]);
                let dates = self.flatten_nums(&args[1..2]);
                let n = cfs.len().min(dates.len());
                if n < 2 {
                    return Err("#NUM!".into());
                }
                let d0 = dates[0];
                let mut r = args.get(2).and_then(|a| arg_scalar(self.wb, a, self.depth, self.ctx).as_f64_opt()).unwrap_or(0.1);
                for _ in 0..100 {
                    let mut f = 0.0;
                    let mut df = 0.0;
                    for i in 0..n {
                        let t = (dates[i] - d0) / 365.0;
                        let denom = (1.0 + r).powf(t);
                        f += cfs[i] / denom;
                        df -= t * cfs[i] / (denom * (1.0 + r));
                    }
                    if df.abs() < 1e-14 {
                        break;
                    }
                    let next = r - f / df;
                    if !next.is_finite() || next <= -0.9999 {
                        return Err("#NUM!".into());
                    }
                    if (next - r).abs() < 1e-10 {
                        return Ok(CellVal::Number(next));
                    }
                    r = next;
                }
                Ok(CellVal::Number(r))
            }
            "RATE" => {
                let nper = n0(0, 1.0);
                let pmt = n0(1, 0.0);
                let pv = n0(2, 0.0);
                let fv = if args.len() > 3 { n0(3, 0.0) } else { 0.0 };
                let ty = if args.len() > 4 { n0(4, 0.0) } else { 0.0 };
                if nper <= 0.0 {
                    return Err("#NUM!".into());
                }
                let mut r = if args.len() > 5 { n0(5, 0.1) } else { 0.1 };
                for _ in 0..100 {
                    let f = if r.abs() < 1e-12 {
                        pv + pmt * nper + fv
                    } else {
                        let a = (1.0 + r).powf(nper);
                        pv * a + pmt * (1.0 + r * ty) * (a - 1.0) / r + fv
                    };
                    let eps = 1e-7;
                    let r2 = r + eps;
                    let a2 = (1.0 + r2).powf(nper);
                    let f2 = pv * a2 + pmt * (1.0 + r2 * ty) * (a2 - 1.0) / r2 + fv;
                    let df = (f2 - f) / eps;
                    if df.abs() < 1e-14 {
                        break;
                    }
                    let next = r - f / df;
                    if !next.is_finite() || next <= -0.9999 {
                        return Err("#NUM!".into());
                    }
                    if (next - r).abs() < 1e-10 {
                        return Ok(CellVal::Number(next));
                    }
                    r = next;
                }
                Ok(CellVal::Number(r))
            }

            // === Excel 2007 Statistical & Regression ===
            "SLOPE" | "INTERCEPT" | "CORREL" | "RSQ" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let ys = self.flatten_nums(&args[0..1]);
                let xs = self.flatten_nums(&args[1..2]);
                let n = xs.len().min(ys.len());
                if n < 2 {
                    return Err("#DIV/0!".into());
                }
                let mx = xs[..n].iter().sum::<f64>() / n as f64;
                let my = ys[..n].iter().sum::<f64>() / n as f64;
                let mut sxx = 0.0;
                let mut syy = 0.0;
                let mut sxy = 0.0;
                for i in 0..n {
                    let a = xs[i] - mx;
                    let b = ys[i] - my;
                    sxx += a * a;
                    syy += b * b;
                    sxy += a * b;
                }
                if name == "CORREL" {
                    let d = (sxx * syy).sqrt();
                    if d.abs() < 1e-15 { Err("#DIV/0!".into()) } else { Ok(CellVal::Number(sxy / d)) }
                } else if name == "RSQ" {
                    let d = sxx * syy;
                    if d.abs() < 1e-15 { Err("#DIV/0!".into()) } else { Ok(CellVal::Number((sxy * sxy) / d)) }
                } else if sxx.abs() < 1e-15 {
                    Err("#DIV/0!".into())
                } else {
                    let slope = sxy / sxx;
                    Ok(CellVal::Number(if name == "SLOPE" { slope } else { my - slope * mx }))
                }
            }
            "PERCENTILE.INC" | "QUARTILE.INC" => {
                if args.len() < 2 {
                    return Err("#VALUE!".into());
                }
                let mut vals = self.flatten_nums(&args[0..1]);
                if vals.is_empty() {
                    return Err("#NUM!".into());
                }
                vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
                let raw_k = v_arg(1).as_f64()?;
                let k = if name.starts_with("QUARTILE") { raw_k / 4.0 } else { raw_k };
                if !(0.0..=1.0).contains(&k) {
                    return Err("#NUM!".into());
                }
                let pos = k * (vals.len() - 1) as f64;
                let lo = pos.floor() as usize;
                let hi = pos.ceil() as usize;
                let frac = pos - lo as f64;
                Ok(CellVal::Number(vals[lo] + frac * (vals[hi] - vals[lo])))
            }
            "NORMSDIST" => Ok(CellVal::Number(norm_cdf(n0(0, 0.0)))),
            "NORMDIST" => {
                let x = n0(0, 0.0);
                let mean = n0(1, 0.0);
                let sd = n0(2, 1.0);
                let cum = if args.len() > 3 { n0(3, 1.0) != 0.0 } else { true };
                if sd <= 0.0 {
                    return Err("#NUM!".into());
                }
                let z = (x - mean) / sd;
                if cum {
                    Ok(CellVal::Number(norm_cdf(z)))
                } else {
                    let pdf = (-0.5 * z * z).exp() / (sd * (2.0 * std::f64::consts::PI).sqrt());
                    Ok(CellVal::Number(pdf))
                }
            }
            "NORMSINV" => {
                let p = n0(0, 0.5);
                norm_inv(p).map(CellVal::Number)
            }
            "NORMINV" => {
                let p = n0(0, 0.5);
                let mean = n0(1, 0.0);
                let sd = n0(2, 1.0);
                if sd <= 0.0 {
                    return Err("#NUM!".into());
                }
                norm_inv(p).map(|z| CellVal::Number(mean + sd * z))
            }
            "BINOMDIST" => {
                let k = n0(0, 0.0).trunc() as i64;
                let n = n0(1, 0.0).trunc() as i64;
                let p = n0(2, 0.0);
                let cum = if args.len() > 3 { n0(3, 0.0) != 0.0 } else { false };
                if k < 0 || n < 0 || k > n || !(0.0..=1.0).contains(&p) {
                    return Err("#NUM!".into());
                }
                let pmf = |i: i64| binom_coeff(n, i) * p.powi(i as i32) * (1.0 - p).powi((n - i) as i32);
                if cum {
                    Ok(CellVal::Number((0..=k).map(pmf).sum()))
                } else {
                    Ok(CellVal::Number(pmf(k)))
                }
            }
            "POISSON" => {
                let x = n0(0, 0.0).trunc() as i64;
                let mean = n0(1, 0.0);
                let cum = if args.len() > 2 { n0(2, 0.0) != 0.0 } else { false };
                if x < 0 || mean <= 0.0 {
                    return Err("#NUM!".into());
                }
                let pmf = |i: i64| {
                    let fact: f64 = (1..=i).map(|j| j as f64).product::<f64>().max(1.0);
                    mean.powi(i as i32) * (-mean).exp() / fact
                };
                if cum {
                    Ok(CellVal::Number((0..=x).map(pmf).sum()))
                } else {
                    Ok(CellVal::Number(pmf(x)))
                }
            }

            // === Excel 2007 Lookup / Reference ===
            "ADDRESS" => {
                let r = n0(0, 1.0).round() as usize;
                let c = n0(1, 1.0).round() as usize;
                let abs_num = if args.len() > 2 { n0(2, 1.0).round() as i32 } else { 1 };
                let a1_style = if args.len() > 3 { n0(3, 1.0) != 0.0 } else { true };
                if r == 0 || c == 0 {
                    return Err("#VALUE!".into());
                }
                if !a1_style {
                    let rs = if matches!(abs_num, 1 | 2) { format!("R{r}") } else { format!("R[{r}]") };
                    let cs = if matches!(abs_num, 1 | 3) { format!("C{c}") } else { format!("C[{c}]") };
                    Ok(CellVal::Text(format!("{rs}{cs}")))
                } else {
                    let col = col_label(c - 1);
                    let txt = match abs_num {
                        1 => format!("${col}${r}"),
                        2 => format!("{col}${r}"),
                        3 => format!("${col}{r}"),
                        _ => format!("{col}{r}"),
                    };
                    Ok(CellVal::Text(txt))
                }
            }
            "INDIRECT" => {
                let ref_str = v_arg(0).to_text();
                if let Some((sn, r_part)) = ref_str.split_once('!') {
                    let wb = self.wb.ok_or_else(|| "#REF!".to_string())?;
                    let clean = sn.trim_matches('\'');
                    let idx = wb
                        .sheets
                        .iter()
                        .position(|s| s.name.eq_ignore_ascii_case(clean))
                        .ok_or_else(|| "#REF!".to_string())?;
                    let (r, c) = parse_cell_ref(r_part).ok_or_else(|| "#REF!".to_string())?;
                    eval_depth_val(self.wb, &wb.sheets[idx], idx, r, c, self.depth + 1, self.ctx)
                } else {
                    let (r, c) = parse_cell_ref(&ref_str).ok_or_else(|| "#REF!".to_string())?;
                    let target_sheet = self.wb.and_then(|wb| wb.sheets.get(self.sheet_idx)).unwrap_or(self.sheet);
                    eval_depth_val(self.wb, target_sheet, self.sheet_idx, r, c, self.depth + 1, self.ctx)
                }
            }
            "OFFSET" => {
                if args.len() < 3 {
                    return Err("#VALUE!".into());
                }
                let (r0, c0, sh_idx) = match &args[0] {
                    Arg::Range { sheet_idx, r0, c0, .. } => (*r0 as isize, *c0 as isize, *sheet_idx),
                    _ => return Err("#VALUE!".into()),
                };
                let dr = n0(1, 0.0).round() as isize;
                let dc = n0(2, 0.0).round() as isize;
                let nr = r0 + dr;
                let nc = c0 + dc;
                if nr < 0 || nc < 0 {
                    return Err("#REF!".into());
                }
                let target_sheet = self.wb.and_then(|wb| wb.sheets.get(sh_idx)).unwrap_or(self.sheet);
                eval_depth_val(self.wb, target_sheet, sh_idx, nr as usize, nc as usize, self.depth + 1, self.ctx)
            }
            "HYPERLINK" => {
                if args.len() >= 2 {
                    Ok(v_arg(1))
                } else {
                    Ok(v_arg(0))
                }
            }
            "AREAS" => Ok(CellVal::Number(1.0)),

            // === Excel 2007 Engineering & Base Conversion ===
            "BIN2DEC" => i64::from_str_radix(v_arg(0).to_text().trim(), 2)
                .map(|n| CellVal::Number(n as f64))
                .map_err(|_| "#NUM!".into()),
            "OCT2DEC" => i64::from_str_radix(v_arg(0).to_text().trim(), 8)
                .map(|n| CellVal::Number(n as f64))
                .map_err(|_| "#NUM!".into()),
            "HEX2DEC" => i64::from_str_radix(v_arg(0).to_text().trim(), 16)
                .map(|n| CellVal::Number(n as f64))
                .map_err(|_| "#NUM!".into()),
            "DEC2BIN" => Ok(CellVal::Text(format!("{:b}", n0(0, 0.0).trunc() as i64))),
            "DEC2OCT" => Ok(CellVal::Text(format!("{:o}", n0(0, 0.0).trunc() as i64))),
            "DEC2HEX" => Ok(CellVal::Text(format!("{:X}", n0(0, 0.0).trunc() as i64))),
            "BIN2HEX" => i64::from_str_radix(v_arg(0).to_text().trim(), 2)
                .map(|n| CellVal::Text(format!("{n:X}")))
                .map_err(|_| "#NUM!".into()),
            "HEX2BIN" => i64::from_str_radix(v_arg(0).to_text().trim(), 16)
                .map(|n| CellVal::Text(format!("{n:b}")))
                .map_err(|_| "#NUM!".into()),
            "ERF" => Ok(CellVal::Number(erf_approx(n0(0, 0.0)))),
            "CONVERT" => {
                let val = n0(0, 0.0);
                let from = v_arg(1).to_text();
                let to = v_arg(2).to_text();
                excel_convert_unit(val, &from, &to).map(CellVal::Number)
            }
            "COMPLEX" => {
                let re = n0(0, 0.0);
                let im = n0(1, 0.0);
                let sfx = if args.len() > 2 { v_arg(2).to_text() } else { "i".into() };
                if im == 0.0 {
                    Ok(CellVal::Text(format!("{re}")))
                } else if re == 0.0 {
                    Ok(CellVal::Text(format!("{im}{sfx}")))
                } else if im > 0.0 {
                    Ok(CellVal::Text(format!("{re}+{im}{sfx}")))
                } else {
                    Ok(CellVal::Text(format!("{re}{im}{sfx}")))
                }
            }
            "IMSUM" => {
                let (mut re, mut im) = (0.0, 0.0);
                for a in args {
                    let s = arg_scalar(self.wb, &a, self.depth, self.ctx).to_text();
                    let (r, i) = parse_complex(&s);
                    re += r;
                    im += i;
                }
                Ok(CellVal::Text(if im >= 0.0 { format!("{re}+{im}i") } else { format!("{re}{im}i") }))
            }

            // === Information ===
            "ISNUMBER" => Ok(CellVal::Bool(matches!(v_arg(0), CellVal::Number(_)))),
            "ISTEXT" => Ok(CellVal::Bool(matches!(v_arg(0), CellVal::Text(_)))),
            "ISLOGICAL" => Ok(CellVal::Bool(matches!(v_arg(0), CellVal::Bool(_)))),
            "ISEVEN" => Ok(CellVal::Bool((v_arg(0).as_f64()?.trunc() as i64) % 2 == 0)),
            "ISODD" => Ok(CellVal::Bool((v_arg(0).as_f64()?.trunc() as i64) % 2 != 0)),
            "TYPE" => Ok(CellVal::Number(match v_arg(0) {
                CellVal::Number(_) | CellVal::Empty => 1.0,
                CellVal::Text(_) => 2.0,
                CellVal::Bool(_) => 4.0,
            })),
            "N" => Ok(CellVal::Number(v_arg(0).as_f64_opt().unwrap_or(0.0))),

            // === Indian Finance Helpers ===
            "GST" | "IGST" => {
                let amt = n0(0, 0.0);
                let rate = n0(1, 18.0);
                Ok(CellVal::Number(amt * rate / 100.0))
            }
            "CGST" | "SGST" => {
                let amt = n0(0, 0.0);
                let rate = n0(1, 18.0);
                Ok(CellVal::Number(amt * (rate * 0.5) / 100.0))
            }
            "RUPEES" | "INR" => {
                let amt = n0(0, 0.0).round();
                let words = if amt < 0.0 {
                    format!("Minus {}", bharat_indic::rupees_in_words(amt.abs() as u64))
                } else {
                    bharat_indic::rupees_in_words(amt as u64)
                };
                Ok(CellVal::Text(words))
            }

            _ => Err("#NAME?".into()),
        }
    }
}

fn last_day_of_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next.and_then(|d| d.pred_opt()).map(|d| d.day()).unwrap_or(28)
}

fn range_dims(a: &Arg<'_>) -> (usize, usize) {
    match a {
        Arg::Range { r0, c0, r1, c1, .. } => (r1 - r0 + 1, c1 - c0 + 1),
        Arg::Val(_) => (1, 1),
    }
}

fn arg_scalar(wb: Option<&Workbook>, a: &Arg<'_>, depth: usize, ctx: &RefCell<EvalContext>) -> CellVal {
    match a {
        Arg::Val(v) => v.clone(),
        Arg::Range { sheet, sheet_idx, r0, c0, .. } => {
            eval_depth_val(wb, sheet, *sheet_idx, *r0, *c0, depth, ctx).unwrap_or(CellVal::Empty)
        }
    }
}

/// Shift relative cell references inside `formula` by `(d_row, d_col)` (honoring `$` anchors).
/// Non-formula strings are returned unchanged.
pub fn shift_formula_refs(formula: &str, d_row: isize, d_col: isize) -> String {
    if !formula.starts_with('=') || (d_row == 0 && d_col == 0) {
        return formula.to_string();
    }
    rewrite_formula_tokens(formula, |_sheet_pref, abs_col, col, abs_row, row| {
        let nc = if abs_col { col as isize } else { col as isize + d_col };
        let nr = if abs_row { row as isize } else { row as isize + d_row };
        if nc < 0 || nr < 0 {
            return "#REF!".into();
        }
        format_ref(abs_col, nc as usize, abs_row, nr as usize)
    })
}

/// Rewrite formula references on `active_sheet` when inserting (`delta > 0`) or deleting (`delta < 0`)
/// a row/column at 0-based `index`. Cross-sheet references to OTHER sheets (e.g. `Sheet2!A5`) are left intact.
pub fn rewrite_formula_for_axis_on_sheet(
    formula: &str,
    active_sheet: &str,
    is_row: bool,
    index: usize,
    delta: isize,
) -> String {
    if !formula.starts_with('=') || delta == 0 {
        return formula.to_string();
    }
    rewrite_formula_tokens(formula, |sheet_pref, abs_col, col, abs_row, row| {
        if let Some(pref) = sheet_pref
            && !pref.eq_ignore_ascii_case(active_sheet)
        {
            return format_ref(abs_col, col, abs_row, row);
        }
        let (mut nr, mut nc) = (row as isize, col as isize);
        if is_row && row >= index {
            if delta < 0 && row == index {
                return "#REF!".into();
            }
            nr += delta;
        } else if !is_row && col >= index {
            if delta < 0 && col == index {
                return "#REF!".into();
            }
            nc += delta;
        }
        if nr < 0 || nc < 0 {
            return "#REF!".into();
        }
        format_ref(abs_col, nc as usize, abs_row, nr as usize)
    })
}

/// Rewrite local (unqualified) formula references when inserting (`delta > 0`) or deleting (`delta < 0`)
/// a row/column at 0-based `index`. Cross-sheet references (e.g. `Sheet2!A5`) are preserved untouched.
pub fn rewrite_formula_for_axis(formula: &str, is_row: bool, index: usize, delta: isize) -> String {
    rewrite_formula_for_axis_on_sheet(formula, "", is_row, index, delta)
}

/// Cycle `$` anchor mode (`A1` → `$A$1` → `A$1` → `$A1` → `A1`) on the last cell ref in `formula` (for `F4`).
pub fn cycle_abs_ref(formula: &str) -> String {
    if !formula.starts_with('=') {
        return formula.to_string();
    }
    let bytes = formula.as_bytes();
    let mut i = bytes.len();
    while i > 1 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'$') {
        i -= 1;
    }
    let tail = &formula[i..];
    if let Some((abs_col, col, abs_row, row)) = parse_ref_parts(tail) {
        let (nac, nar) = match (abs_col, abs_row) {
            (false, false) => (true, true),
            (true, true) => (false, true),
            (false, true) => (true, false),
            (true, false) => (false, false),
        };
        return format!("{}{}", &formula[..i], format_ref(nac, col, nar, row));
    }
    formula.to_string()
}

fn format_ref(abs_col: bool, col: usize, abs_row: bool, row: usize) -> String {
    let cs = if abs_col { "$" } else { "" };
    let rs = if abs_row { "$" } else { "" };
    format!("{cs}{}{rs}{}", col_label(col), row + 1)
}

fn parse_ref_parts(tok: &str) -> Option<(bool, usize, bool, usize)> {
    let mut chars = tok.chars().peekable();
    let abs_col = if chars.peek() == Some(&'$') {
        chars.next();
        true
    } else {
        false
    };
    let mut col_str = String::new();
    while let Some(&ch) = chars.peek() {
        if ch.is_ascii_alphabetic() {
            col_str.push(ch);
            chars.next();
        } else {
            break;
        }
    }
    if col_str.is_empty() {
        return None;
    }
    let abs_row = if chars.peek() == Some(&'$') {
        chars.next();
        true
    } else {
        false
    };
    let row_str: String = chars.collect();
    if row_str.is_empty() || !row_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (r, c) = parse_cell_ref(&format!("{col_str}{row_str}"))?;
    Some((abs_col, c, abs_row, r))
}

fn rewrite_formula_tokens(
    formula: &str,
    mut f: impl FnMut(Option<&str>, bool, usize, bool, usize) -> String,
) -> String {
    let mut out = String::with_capacity(formula.len() + 8);
    let chars: Vec<char> = formula.chars().collect();
    let mut i = 0;
    let mut in_double = false;
    let mut last_sheet: Option<String> = None;
    while i < chars.len() {
        let ch = chars[i];
        if in_double {
            out.push(ch);
            if ch == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    out.push('"');
                    i += 2;
                    continue;
                }
                in_double = false;
            }
            i += 1;
            continue;
        }
        if ch == '"' {
            in_double = true;
            last_sheet = None;
            out.push(ch);
            i += 1;
            continue;
        }
        if ch == '\'' {
            let start = i + 1;
            out.push(ch);
            i += 1;
            while i < chars.len() {
                let c2 = chars[i];
                out.push(c2);
                i += 1;
                if c2 == '\'' {
                    break;
                }
            }
            let name_end = i.saturating_sub(1);
            let name: String = chars[start..name_end].iter().collect();
            if chars.get(i) == Some(&'!') {
                out.push('!');
                i += 1;
                last_sheet = Some(name);
            } else {
                last_sheet = None;
            }
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '$' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '$' || chars[i] == '_') {
                i += 1;
            }
            let tok: String = chars[start..i].iter().collect();
            let next = chars.get(i).copied();
            if next == Some('!') {
                out.push_str(&tok);
                out.push('!');
                i += 1;
                last_sheet = Some(tok);
            } else if next != Some('(') && let Some((ac, c, ar, r)) = parse_ref_parts(&tok) {
                out.push_str(&f(last_sheet.as_deref(), ac, c, ar, r));
                if next != Some(':') {
                    last_sheet = None;
                }
            } else {
                out.push_str(&tok);
                last_sheet = None;
            }
            continue;
        }
        if ch != ':' {
            last_sheet = None;
        }
        out.push(ch);
        i += 1;
    }
    out
}

/// Numerical **Goal Seek** solver (damped secant method) — adjusts `changing_cell` on
/// `sheet_idx` until `target_cell` evaluates to `target_value` (within `1e-5`).
/// Mutates `workbook` in place only on success; returns the solved input value.
pub fn goal_seek(
    workbook: &mut Workbook,
    sheet_idx: usize,
    target_cell: (usize, usize),
    target_value: f64,
    changing_cell: (usize, usize),
) -> Result<f64, String> {
    let mut trial = workbook.clone();
    let x0 = trial
        .sheets
        .get(sheet_idx)
        .and_then(|s| s.get_raw(changing_cell.0, changing_cell.1).trim().parse::<f64>().ok())
        .unwrap_or(1.0);
    let eval_f = |wb: &mut Workbook, x: f64| -> Result<f64, String> {
        let s = wb.sheets.get_mut(sheet_idx).ok_or("Invalid sheet index")?;
        s.set_raw(changing_cell.0, changing_cell.1, format!("{x:.10}"));
        let v = eval_workbook_cell(wb, sheet_idx, target_cell.0, target_cell.1)?;
        if !v.is_finite() {
            return Err("Target formula evaluated to non-finite value".into());
        }
        Ok(v - target_value)
    };

    let mut x = x0;
    let mut fx = eval_f(&mut trial, x)?;
    if fx.abs() < 1e-5 {
        workbook.sheets[sheet_idx].set_raw(changing_cell.0, changing_cell.1, format!("{x:.6}"));
        return Ok(x);
    }

    let mut x_prev = if x0.abs() > 1e-3 { x0 * 1.05 } else { x0 + 1.0 };
    let mut fx_prev = eval_f(&mut trial, x_prev)?;
    std::mem::swap(&mut x, &mut x_prev);
    std::mem::swap(&mut fx, &mut fx_prev);

    for _ in 0..80 {
        let denom = fx - fx_prev;
        if denom.abs() < 1e-12 {
            break;
        }
        let step = (fx * (x - x_prev) / denom).clamp(-1e7, 1e7);
        let x_next = x - step;
        let fx_next = eval_f(&mut trial, x_next)?;
        x_prev = x;
        fx_prev = fx;
        x = x_next;
        fx = fx_next;
        if fx.abs() < 1e-5 {
            workbook.sheets[sheet_idx].set_raw(changing_cell.0, changing_cell.1, format!("{x:.6}"));
            return Ok(x);
        }
    }
    Err(format!("Goal Seek did not converge (best residual: {fx:.4})"))
}

#[cfg(test)]
mod phase2_tests {
    use super::*;
    use crate::sheet::{CellFormat, SortLevel, format_inr_paise_i128};

    #[test]
    fn deep_500_row_chain_has_no_false_circ() {
        let mut s = Sheet::new("Chain");
        s.set_raw(0, 0, "1");
        for r in 1..500 {
            s.set_raw(r, 0, format!("=A{}+1", r));
        }
        let v = eval_cell_value(&s, 499, 0).expect("500-row chain should evaluate cleanly");
        assert!((v - 500.0).abs() < 1e-9);
    }

    #[test]
    fn diamond_dag_memo_is_fast() {
        let mut s = Sheet::new("Diamond");
        s.set_raw(0, 0, "1");
        for r in 1..=28 {
            s.set_raw(r, 0, format!("=A{}+A{}", r, r));
        }
        let v = eval_cell_value(&s, 28, 0).expect("diamond DAG should evaluate via memo");
        assert!((v - (1u64 << 28) as f64).abs() < 1.0);
    }

    #[test]
    fn real_cycle_returns_circ() {
        let mut s = Sheet::new("Cycle");
        s.set_raw(0, 0, "=B1");
        s.set_raw(0, 1, "=A1");
        assert_eq!(eval_cell_value(&s, 0, 0), Err("#CIRC!".into()));
    }

    #[test]
    fn tiny_nonzero_division_succeeds() {
        let mut s = Sheet::new("Div");
        s.set_raw(0, 0, "=1/0.0000000000000001");
        let v = eval_cell_value(&s, 0, 0).expect("1/1e-16 should not return #DIV/0!");
        assert!((v - 1e16).abs() / 1e16 < 1e-9);
        s.set_raw(1, 0, "=1/0");
        assert_eq!(eval_cell_value(&s, 1, 0), Err("#DIV/0!".into()));
    }

    #[test]
    fn iferror_is_lazy_on_success_and_fallback() {
        let mut s = Sheet::new("IfErr");
        s.set_raw(0, 0, "=IFERROR(1, 1/0)");
        s.set_raw(1, 0, "=IFERROR(1/0, 99)");
        s.set_raw(2, 0, "=IFNA(42, 1/0)");
        assert_eq!(eval_cell_value(&s, 0, 0), Ok(1.0));
        assert_eq!(eval_cell_value(&s, 1, 0), Ok(99.0));
        assert_eq!(eval_cell_value(&s, 2, 0), Ok(42.0));
    }

    #[test]
    fn sum_propagates_errors_and_handles_sparse_column() {
        let mut s = Sheet::new("ErrProp");
        s.set_raw(0, 0, "10");
        s.set_raw(1, 0, "=INDEX(A1:A1, 5)");
        s.set_raw(2, 0, "30");
        s.set_raw(3, 0, "=SUM(A1:A3)");
        assert_eq!(eval_cell_value(&s, 3, 0), Err("#REF!".into()));

        let mut sp = Sheet::new("Sparse");
        sp.set_raw(0, 0, "5");
        sp.set_raw(100_000, 0, "7");
        sp.set_raw(0, 1, "=SUM(A1:A1048576)");
        assert_eq!(eval_cell_value(&sp, 0, 1), Ok(12.0));
    }

    #[test]
    fn cross_sheet_axis_rewrite_preserves_other_sheet() {
        assert_eq!(
            rewrite_formula_for_axis_on_sheet("=A5+Sheet2!A5+'GST Ledger'!B5", "Sheet1", true, 1, 1),
            "=A6+Sheet2!A5+'GST Ledger'!B5"
        );
        assert_eq!(
            rewrite_formula_for_axis_on_sheet("=SUM(Sheet2!A5:B8)+SUM(A5:B8)", "Sheet1", true, 1, 1),
            "=SUM(Sheet2!A5:B8)+SUM(A6:B9)"
        );
    }

    #[test]
    fn sort_multi_shifts_relative_formulas() {
        let mut s = Sheet::new("Sort");
        s.set_raw(0, 0, "Name");
        s.set_raw(0, 1, "Val");
        s.set_raw(0, 2, "Double");
        s.set_raw(1, 0, "B");
        s.set_raw(1, 1, "20");
        s.set_raw(1, 2, "=B2*2");
        s.set_raw(2, 0, "A");
        s.set_raw(2, 1, "10");
        s.set_raw(2, 2, "=B3*2");
        s.sort_multi(&[SortLevel { col: 0, ascending: true }]);
        assert_eq!(s.get_raw(1, 0), "A");
        assert_eq!(s.get_raw(1, 2), "=B2*2");
        assert_eq!(eval_cell_value(&s, 1, 2), Ok(20.0));
        assert_eq!(s.get_raw(2, 0), "B");
        assert_eq!(s.get_raw(2, 2), "=B3*2");
        assert_eq!(eval_cell_value(&s, 2, 2), Ok(40.0));
    }

    #[test]
    fn inr_i128_and_commas_and_general_precision() {
        // Larger than i64::MAX paise (~9.22e16 rupees)
        let huge_paise: i128 = (i64::MAX as i128) * 100 + 55;
        let inr = format_inr_paise_i128(huge_paise);
        assert!(inr.starts_with('₹'));
        assert!(inr.ends_with(".55"));
        assert!(inr.contains(','));

        let mut s = Sheet::new("Fmt");
        s.set_raw(0, 0, "1234567.89");
        s.set_format(0, 0, CellFormat::Number);
        assert_eq!(s.display_value(0, 0), "1,234,567.89");
        s.set_raw(1, 0, "1234.5");
        s.set_format(1, 0, CellFormat::UsdCurrency);
        assert_eq!(s.display_value(1, 0), "$1,234.50");
        s.set_raw(2, 0, "3.14159");
        assert_eq!(s.display_value(2, 0), "3.14159");
    }

    #[test]
    fn excel_2007_formulas_evaluate_accurately() {
        let mut s = Sheet::new("E2007");
        // Cash flows for IRR: -100, 30, 40, 50, 20
        for (i, v) in ["-100", "30", "40", "50", "20"].iter().enumerate() {
            s.set_raw(i, 0, *v);
        }
        s.set_raw(0, 1, "=IRR(A1:A5)");
        s.set_raw(1, 1, "=EFFECT(0.12, 12)");
        s.set_raw(2, 1, "=NOMINAL(B2, 12)");
        s.set_raw(3, 1, "=DDB(10000, 1000, 5, 1)");
        s.set_raw(4, 1, "=SYD(10000, 1000, 5, 1)");
        // Regression series y = 2x + 1
        for i in 0..4 {
            s.set_raw(i, 2, (i + 1).to_string());
            s.set_raw(i, 3, (2 * (i + 1) + 1).to_string());
        }
        s.set_raw(0, 4, "=SLOPE(D1:D4, C1:C4)");
        s.set_raw(1, 4, "=INTERCEPT(D1:D4, C1:C4)");
        s.set_raw(2, 4, "=CORREL(D1:D4, C1:C4)");
        s.set_raw(3, 4, "=PERCENTILE(C1:C4, 0.5)");
        s.set_raw(4, 4, "=NORMSDIST(0)");
        s.set_raw(5, 4, "=NORMSINV(0.5)");
        s.set_raw(6, 4, "=BINOMDIST(2, 4, 0.5, 0)");
        s.set_raw(7, 4, "=BIN2DEC(\"1010\")");
        s.set_raw(8, 4, "=HEX2DEC(\"FF\")");
        s.set_raw(9, 4, "=DEC2HEX(255)");
        s.set_raw(10, 4, "=ADDRESS(3, 2, 1)");
        s.set_raw(11, 4, "=INDIRECT(\"C3\")");
        s.set_raw(12, 4, "=OFFSET(C1:C1, 2, 0)");
        s.set_raw(13, 4, "=CONVERT(1, \"km\", \"m\")");
        s.set_raw(14, 4, "=ERF(0)");

        let irr = eval_cell_value(&s, 0, 1).unwrap();
        assert!(irr > 0.14 && irr < 0.17, "IRR={irr}");
        assert!((eval_cell_value(&s, 1, 1).unwrap() - 0.126825).abs() < 1e-4);
        assert!((eval_cell_value(&s, 2, 1).unwrap() - 0.12).abs() < 1e-4);
        assert!((eval_cell_value(&s, 3, 1).unwrap() - 4000.0).abs() < 1e-6);
        assert!((eval_cell_value(&s, 4, 1).unwrap() - 3000.0).abs() < 1e-6);
        assert!((eval_cell_value(&s, 0, 4).unwrap() - 2.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 1, 4).unwrap() - 1.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 2, 4).unwrap() - 1.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 3, 4).unwrap() - 2.5).abs() < 1e-9);
        assert!((eval_cell_value(&s, 4, 4).unwrap() - 0.5).abs() < 1e-6);
        assert!(eval_cell_value(&s, 5, 4).unwrap().abs() < 1e-5);
        assert!((eval_cell_value(&s, 6, 4).unwrap() - 0.375).abs() < 1e-9);
        assert!((eval_cell_value(&s, 7, 4).unwrap() - 10.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 8, 4).unwrap() - 255.0).abs() < 1e-9);
        assert_eq!(eval_cell_content(&s, 9, 4), Ok(CellVal::Text("FF".into())));
        assert_eq!(eval_cell_content(&s, 10, 4), Ok(CellVal::Text("$B$3".into())));
        assert!((eval_cell_value(&s, 11, 4).unwrap() - 3.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 12, 4).unwrap() - 3.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 13, 4).unwrap() - 1000.0).abs() < 1e-6);
        assert!(eval_cell_value(&s, 14, 4).unwrap().abs() < 1e-6);
    }
}

/// Abramowitz & Stegun approximation for error function `erf(x)` (max error ~1.5e-7).
fn erf_approx(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * ax);
    let y = 1.0 - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t + 0.254_829_592) * t * (-ax * ax).exp();
    sign * y
}

/// Standard normal CDF Φ(z).
fn norm_cdf(z: f64) -> f64 {
    0.5 * (1.0 + erf_approx(z / std::f64::consts::SQRT_2))
}

/// Peter Acklam rational approximation for inverse standard normal CDF Φ⁻¹(p).
fn norm_inv(p: f64) -> Result<f64, String> {
    if !(0.0 < p && p < 1.0) {
        return Err("#NUM!".into());
    }
    const A: [f64; 6] = [
        -3.969_683_028_665_376e1, 2.209_460_984_245_205e2, -2.759_285_104_469_687e2,
        1.383_577_518_672_690e2, -3.066_479_806_614_716e1, 2.506_628_277_459_239,
    ];
    const B: [f64; 5] = [
        -5.447_609_879_822_406e1, 1.615_858_368_580_409e2, -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1, -1.328_068_155_288_572e1,
    ];
    const C: [f64; 6] = [
        -7.784_894_002_430_293e-3, -3.223_964_580_411_365e-1, -2.400_758_277_161_838,
        -2.549_732_539_343_734, 4.374_664_141_464_968, 2.938_163_982_698_783,
    ];
    const D: [f64; 4] = [
        7.784_695_709_041_462e-3, 3.224_671_290_700_398e-1, 2.445_134_137_142_996, 3.754_408_661_907_416,
    ];
    const P_LOW: f64 = 0.02425;
    const P_HIGH: f64 = 1.0 - P_LOW;
    let z = if p < P_LOW {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if p <= P_HIGH {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    };
    Ok(z)
}

fn binom_coeff(n: i64, k: i64) -> f64 {
    let k = k.min(n - k);
    let mut res = 1.0;
    for i in 0..k {
        res *= (n - i) as f64 / (i + 1) as f64;
    }
    res
}

fn excel_convert_unit(val: f64, from: &str, to: &str) -> Result<f64, String> {
    let f = from.trim();
    let t = to.trim();
    if f == t {
        return Ok(val);
    }
    // Temperature special cases
    match (f, t) {
        ("C", "F") => return Ok(val * 9.0 / 5.0 + 32.0),
        ("F", "C") => return Ok((val - 32.0) * 5.0 / 9.0),
        ("C", "K") => return Ok(val + 273.15),
        ("K", "C") => return Ok(val - 273.15),
        ("F", "K") => return Ok((val - 32.0) * 5.0 / 9.0 + 273.15),
        ("K", "F") => return Ok((val - 273.15) * 9.0 / 5.0 + 32.0),
        _ => {}
    }
    let linear = |u: &str| -> Option<(&'static str, f64)> {
        Some(match u {
            // Length (base: m)
            "m" => ("len", 1.0), "cm" => ("len", 0.01), "mm" => ("len", 0.001), "km" => ("len", 1000.0),
            "in" => ("len", 0.0254), "ft" => ("len", 0.3048), "yd" => ("len", 0.9144), "mi" => ("len", 1609.344),
            // Mass (base: kg)
            "kg" => ("mass", 1.0), "g" => ("mass", 0.001), "mg" => ("mass", 1e-6),
            "lbm" => ("mass", 0.453_592_37), "ozm" => ("mass", 0.028_349_523_125), "ton" => ("mass", 907.18474),
            // Time (base: sec)
            "sec" => ("time", 1.0), "mn" => ("time", 60.0), "hr" => ("time", 3600.0), "day" => ("time", 86400.0),
            // Volume (base: l)
            "l" | "L" => ("vol", 1.0), "ml" => ("vol", 0.001), "gal" => ("vol", 3.785_411_784), "qt" => ("vol", 0.946_352_946),
            _ => return None,
        })
    };
    let (gf, kf) = linear(f).ok_or_else(|| "#N/A".to_string())?;
    let (gt, kt) = linear(t).ok_or_else(|| "#N/A".to_string())?;
    if gf != gt {
        return Err("#N/A".into());
    }
    Ok(val * kf / kt)
}

fn parse_complex(s: &str) -> (f64, f64) {
    let t = s.trim().trim_end_matches(['i', 'j']);
    if s.trim().ends_with(['i', 'j']) {
        if let Some(pos) = t[1..].rfind(['+', '-']).map(|p| p + 1) {
            let re = t[..pos].parse::<f64>().unwrap_or(0.0);
            let im = t[pos..].parse::<f64>().unwrap_or(1.0);
            (re, im)
        } else {
            let im = if t.is_empty() || t == "+" { 1.0 } else if t == "-" { -1.0 } else { t.parse::<f64>().unwrap_or(0.0) };
            (0.0, im)
        }
    } else {
        (t.parse::<f64>().unwrap_or(0.0), 0.0)
    }
}
