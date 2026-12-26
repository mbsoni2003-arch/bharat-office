//! Indian numerals, GST breakdown math, Financial Year helpers, format validators
//! (GSTIN / PAN / IFSC / PIN), and lightweight system Indic font detection.

use std::path::Path;
use std::sync::OnceLock;

use crate::{format_inr_paise, rupees_in_words};

/// Convert ASCII digits `0..=9` to the native digit block starting at `zero_codepoint`.
fn convert_digits(input: &str, zero_cp: u32) -> String {
    input
        .chars()
        .map(|c| {
            if c.is_ascii_digit() {
                char::from_u32(zero_cp + (c as u32 - '0' as u32)).unwrap_or(c)
            } else {
                c
            }
        })
        .collect()
}

pub fn to_devanagari_digits(s: &str) -> String { convert_digits(s, 0x0966) }
pub fn to_bengali_digits(s: &str) -> String { convert_digits(s, 0x09E6) }
pub fn to_gurmukhi_digits(s: &str) -> String { convert_digits(s, 0x0A66) }
pub fn to_gujarati_digits(s: &str) -> String { convert_digits(s, 0x0AE6) }
pub fn to_odia_digits(s: &str) -> String { convert_digits(s, 0x0B66) }
pub fn to_tamil_digits(s: &str) -> String { convert_digits(s, 0x0BE6) }
pub fn to_telugu_digits(s: &str) -> String { convert_digits(s, 0x0C66) }
pub fn to_kannada_digits(s: &str) -> String { convert_digits(s, 0x0CE6) }
pub fn to_malayalam_digits(s: &str) -> String { convert_digits(s, 0x0D66) }

/// Localize ASCII digits into the native numbering system for `bcp47` (returns unchanged for `en-IN` / Latin).
pub fn localize_digits(input: &str, bcp47: &str) -> String {
    match bcp47 {
        "hi-IN" | "mr-IN" | "sa-IN" | "ne-IN" | "kok-IN" | "mai-IN" | "doi-IN" | "brx-IN" => {
            to_devanagari_digits(input)
        }
        "bn-IN" | "as-IN" => to_bengali_digits(input),
        "pa-IN" => to_gurmukhi_digits(input),
        "gu-IN" => to_gujarati_digits(input),
        "or-IN" => to_odia_digits(input),
        "ta-IN" => to_tamil_digits(input),
        "te-IN" => to_telugu_digits(input),
        "kn-IN" => to_kannada_digits(input),
        "ml-IN" => to_malayalam_digits(input),
        _ => input.to_string(),
    }
}

/// Convert any Indic decimal digit back to ASCII `0..=9`.
pub fn to_ascii_digits(input: &str) -> String {
    const BASES: [u32; 9] = [0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66];
    input
        .chars()
        .map(|c| {
            let cp = c as u32;
            for base in BASES {
                if (base..=base + 9).contains(&cp) {
                    return char::from_u32('0' as u32 + (cp - base)).unwrap_or(c);
                }
            }
            c
        })
        .collect()
}

/// Indian Financial Year label (April 1 → March 31), e.g. `(12, 2026)` → `"FY 2026-27"`.
pub fn financial_year_label(month: u8, year: u16) -> String {
    let start = if month >= 4 { year } else { year.saturating_sub(1) };
    let end_short = (start + 1) % 100;
    format!("FY {start}-{end_short:02}")
}

/// Indian Income Tax Assessment Year label, e.g. `(12, 2026)` → `"AY 2027-28"`.
pub fn assessment_year_label(month: u8, year: u16) -> String {
    let fy_start = if month >= 4 { year } else { year.saturating_sub(1) };
    let ay_start = fy_start + 1;
    let end_short = (ay_start + 1) % 100;
    format!("AY {ay_start}-{end_short:02}")
}

/// Paise-accurate GST tax breakdown for Indian invoices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GstBreakdown {
    pub taxable_paise: i64,
    pub rate_pct: u8,
    pub inter_state: bool,
    pub cgst_paise: i64,
    pub sgst_paise: i64,
    pub igst_paise: i64,
    pub total_paise: i64,
}

impl GstBreakdown {
    /// Compute CGST/SGST (intra-state) or IGST (inter-state) from taxable value in paise.
    pub fn compute(taxable_paise: i64, rate_pct: u8, inter_state: bool) -> Self {
        let tax_total = (taxable_paise as i128 * rate_pct as i128 / 100) as i64;
        let (cgst_paise, sgst_paise, igst_paise) = if inter_state {
            (0, 0, tax_total)
        } else {
            let half = tax_total / 2;
            (half, tax_total - half, 0)
        };
        Self {
            taxable_paise,
            rate_pct,
            inter_state,
            cgst_paise,
            sgst_paise,
            igst_paise,
            total_paise: taxable_paise.saturating_add(tax_total),
        }
    }

    /// Format a multi-line invoice summary block ready to insert directly into a document.
    pub fn format_summary(&self) -> String {
        let tax_line = if self.inter_state {
            format!("IGST ({}%): {}", self.rate_pct, format_inr_paise(self.igst_paise))
        } else {
            let half = self.rate_pct as f32 / 2.0;
            format!(
                "CGST ({half:.1}%): {}   |   SGST ({half:.1}%): {}",
                format_inr_paise(self.cgst_paise),
                format_inr_paise(self.sgst_paise)
            )
        };
        let rupees = (self.total_paise.max(0) / 100) as u64;
        format!(
            "Taxable Value: {}\n{tax_line}\nGrand Total: {}\nAmount in Words: {}",
            format_inr_paise(self.taxable_paise),
            format_inr_paise(self.total_paise),
            rupees_in_words(rupees),
        )
    }
}

/// Validate a 10-character Indian PAN (`AAAAA9999A`).
pub fn is_valid_pan(pan: &str) -> bool {
    let b = pan.trim().as_bytes();
    b.len() == 10
        && b[0..5].iter().all(u8::is_ascii_uppercase)
        && b[5..9].iter().all(u8::is_ascii_digit)
        && b[9].is_ascii_uppercase()
}

/// Validate a 15-character Indian GSTIN (`27ABCDE1234F1Z5` structure).
pub fn is_valid_gstin(gstin: &str) -> bool {
    let s = gstin.trim();
    let b = s.as_bytes();
    b.len() == 15
        && b[0..2].iter().all(u8::is_ascii_digit)
        && is_valid_pan(&s[2..12])
        && b[12].is_ascii_alphanumeric()
        && b[13] == b'Z'
        && b[14].is_ascii_alphanumeric()
}

/// Validate an 11-character Indian IFSC code (`SBIN0001234`).
pub fn is_valid_ifsc(ifsc: &str) -> bool {
    let b = ifsc.trim().as_bytes();
    b.len() == 11
        && b[0..4].iter().all(u8::is_ascii_uppercase)
        && b[4] == b'0'
        && b[5..11].iter().all(u8::is_ascii_alphanumeric)
}

/// Validate a 6-digit Indian Postal Index Number (PIN code).
pub fn is_valid_pin_code(pin: &str) -> bool {
    let b = pin.trim().as_bytes();
    b.len() == 6 && matches!(b[0], b'1'..=b'9') && b[1..6].iter().all(u8::is_ascii_digit)
}

/// Look up Indian State/UT name from the first 2 digits of a GSTIN.
pub fn gst_state_name(code: &str) -> Option<&'static str> {
    match code.trim().get(..2)? {
        "01" => Some("Jammu & Kashmir"),
        "02" => Some("Himachal Pradesh"),
        "03" => Some("Punjab"),
        "04" => Some("Chandigarh"),
        "05" => Some("Uttarakhand"),
        "06" => Some("Haryana"),
        "07" => Some("Delhi"),
        "08" => Some("Rajasthan"),
        "09" => Some("Uttar Pradesh"),
        "10" => Some("Bihar"),
        "18" => Some("Assam"),
        "19" => Some("West Bengal"),
        "21" => Some("Odisha"),
        "22" => Some("Chhattisgarh"),
        "23" => Some("Madhya Pradesh"),
        "24" => Some("Gujarat"),
        "27" => Some("Maharashtra"),
        "29" => Some("Karnataka"),
        "30" => Some("Goa"),
        "32" => Some("Kerala"),
        "33" => Some("Tamil Nadu"),
        "36" => Some("Telangana"),
        "37" => Some("Andhra Pradesh"),
        _ => None,
    }
}

/// Scan standard OS font directories once and cache lowercase filenames for fast Indic font checks.
fn cached_font_filenames() -> &'static Vec<String> {
    static CACHE: OnceLock<Vec<String>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut names = Vec::new();
        let mut dirs = vec![
            String::from("/usr/share/fonts"),
            String::from("/usr/local/share/fonts"),
        ];
        if let Some(home) = std::env::var_os("HOME") {
            let h = home.to_string_lossy();
            dirs.push(format!("{h}/.local/share/fonts"));
            dirs.push(format!("{h}/.fonts"));
        }
        for root in dirs {
            collect_font_names(Path::new(&root), 0, &mut names);
        }
        names
    })
}

fn collect_font_names(dir: &Path, depth: u8, out: &mut Vec<String>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_font_names(&path, depth + 1, out);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str())
            && matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc")
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        {
            out.push(stem.to_ascii_lowercase().replace(['-', '_', ' '], ""));
        }
    }
}

/// Check if any of the preferred font family names for a language appear installed on this machine.
pub fn detect_installed_font<'a>(preferred: &[&'a str]) -> Option<&'a str> {
    let files = cached_font_filenames();
    for &fam in preferred {
        let needle = fam.to_ascii_lowercase().replace(['-', '_', ' '], "");
        if files.iter().any(|f| f.contains(&needle)) {
            return Some(fam);
        }
    }
    None
}
