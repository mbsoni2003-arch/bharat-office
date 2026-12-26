//! **bharat-indic** — first-class Indian-audience utilities for **Bharat Office**.
//!
//! Includes:
//! - Metadata for all **22 Scheduled Languages of India** (script, native name, BCP-47, RTL, font hints)
//! - **Indian numbering (`12,34,567.89` — Lakh/Crore)** and **Rupee (`₹`)** formatters
//! - **Amount in words** for GST invoices, cheques, and legal documents
//! - **English → Hindi (Devanagari)** phonetic transliteration engine (dictionary + syllable rules)
//! - **Indic numerals** (Devanagari, Bengali, Tamil, Gujarati, etc.), **GST breakdown**, FY/AY labels,
//!   and **system Indic font detection**

mod indian_utils;
mod translit;

pub use indian_utils::{
    GstBreakdown, assessment_year_label, detect_installed_font, financial_year_label,
    gst_state_name, is_valid_gstin, is_valid_ifsc, is_valid_pan, is_valid_pin_code,
    localize_digits, to_ascii_digits, to_bengali_digits, to_devanagari_digits,
    to_gujarati_digits, to_gurmukhi_digits, to_kannada_digits, to_malayalam_digits,
    to_odia_digits, to_tamil_digits, to_telugu_digits,
};
pub use translit::{dictionary_len, transliterate_hindi, transliterate_word_phonetic};

/// Metadata for one of India's 22 Scheduled Languages (plus English-IN).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndicLanguage {
    pub english: &'static str,
    pub native: &'static str,
    pub bcp47: &'static str,
    pub script: &'static str,
    pub rtl: bool,
    pub preferred_fonts: &'static [&'static str],
}

/// English (India) + all 22 Scheduled Languages of the Constitution of India.
pub const SCHEDULED_LANGUAGES: &[IndicLanguage] = &[
    IndicLanguage { english: "English (India)", native: "English (India)", bcp47: "en-IN", script: "Latin", rtl: false, preferred_fonts: &["Noto Sans", "Inter", "Liberation Sans"] },
    IndicLanguage { english: "Hindi", native: "हिन्दी", bcp47: "hi-IN", script: "Devanagari", rtl: false, preferred_fonts: &["Noto Sans Devanagari", "Lohit Devanagari", "Mangal"] },
    IndicLanguage { english: "Marathi", native: "मराठी", bcp47: "mr-IN", script: "Devanagari", rtl: false, preferred_fonts: &["Noto Sans Devanagari", "Lohit Marathi"] },
    IndicLanguage { english: "Bengali", native: "বাংলা", bcp47: "bn-IN", script: "Bengali", rtl: false, preferred_fonts: &["Noto Sans Bengali", "Lohit Bengali"] },
    IndicLanguage { english: "Tamil", native: "தமிழ்", bcp47: "ta-IN", script: "Tamil", rtl: false, preferred_fonts: &["Noto Sans Tamil", "Lohit Tamil"] },
    IndicLanguage { english: "Telugu", native: "తెలుగు", bcp47: "te-IN", script: "Telugu", rtl: false, preferred_fonts: &["Noto Sans Telugu", "Lohit Telugu"] },
    IndicLanguage { english: "Gujarati", native: "ગુજરાતી", bcp47: "gu-IN", script: "Gujarati", rtl: false, preferred_fonts: &["Noto Sans Gujarati", "Lohit Gujarati"] },
    IndicLanguage { english: "Kannada", native: "ಕನ್ನಡ", bcp47: "kn-IN", script: "Kannada", rtl: false, preferred_fonts: &["Noto Sans Kannada", "Lohit Kannada"] },
    IndicLanguage { english: "Malayalam", native: "മലയാളം", bcp47: "ml-IN", script: "Malayalam", rtl: false, preferred_fonts: &["Noto Sans Malayalam", "Lohit Malayalam"] },
    IndicLanguage { english: "Punjabi", native: "ਪੰਜਾਬੀ", bcp47: "pa-IN", script: "Gurmukhi", rtl: false, preferred_fonts: &["Noto Sans Gurmukhi", "Lohit Gurmukhi"] },
    IndicLanguage { english: "Odia", native: "ଓଡ଼ିଆ", bcp47: "or-IN", script: "Odia", rtl: false, preferred_fonts: &["Noto Sans Oriya", "Lohit Odia"] },
    IndicLanguage { english: "Assamese", native: "অসমীয়া", bcp47: "as-IN", script: "Bengali", rtl: false, preferred_fonts: &["Noto Sans Bengali", "Lohit Assamese"] },
    IndicLanguage { english: "Urdu", native: "اردو", bcp47: "ur-IN", script: "Perso-Arabic", rtl: true, preferred_fonts: &["Noto Nastaliq Urdu", "Noto Naskh Arabic"] },
    IndicLanguage { english: "Sanskrit", native: "संस्कृतम्", bcp47: "sa-IN", script: "Devanagari", rtl: false, preferred_fonts: &["Noto Serif Devanagari", "Noto Sans Devanagari"] },
    IndicLanguage { english: "Konkani", native: "कोंकणी", bcp47: "kok-IN", script: "Devanagari", rtl: false, preferred_fonts: &["Noto Sans Devanagari"] },
    IndicLanguage { english: "Nepali", native: "नेपाली", bcp47: "ne-IN", script: "Devanagari", rtl: false, preferred_fonts: &["Noto Sans Devanagari"] },
    IndicLanguage { english: "Maithili", native: "मैथिली", bcp47: "mai-IN", script: "Devanagari", rtl: false, preferred_fonts: &["Noto Sans Devanagari"] },
    IndicLanguage { english: "Dogri", native: "डोगरी", bcp47: "doi-IN", script: "Devanagari", rtl: false, preferred_fonts: &["Noto Sans Devanagari"] },
    IndicLanguage { english: "Bodo", native: "बड़ो", bcp47: "brx-IN", script: "Devanagari", rtl: false, preferred_fonts: &["Noto Sans Devanagari"] },
    IndicLanguage { english: "Kashmiri", native: "کٲشُر", bcp47: "ks-IN", script: "Perso-Arabic", rtl: true, preferred_fonts: &["Noto Naskh Arabic"] },
    IndicLanguage { english: "Sindhi", native: "सिन्धी / سنڌي", bcp47: "sd-IN", script: "Devanagari/Arabic", rtl: false, preferred_fonts: &["Noto Sans Devanagari"] },
    IndicLanguage { english: "Manipuri", native: "ꯃꯤꯇꯩ ꯂꯣꯟ", bcp47: "mni-IN", script: "Meitei Mayek", rtl: false, preferred_fonts: &["Noto Sans Meetei Mayek"] },
    IndicLanguage { english: "Santali", native: "ᱥᱟᱱᱛᱟᱲᱤ", bcp47: "sat-IN", script: "Ol Chiki", rtl: false, preferred_fonts: &["Noto Sans Ol Chiki"] },
];

/// Format an integer in the Indian Lakh/Crore system (`1234567` → `"12,34,567"`).
pub fn format_indian_integer(value: i64) -> String {
    let neg = value < 0;
    let s = value.unsigned_abs().to_string();
    if s.len() <= 3 {
        return if neg { format!("-{s}") } else { s };
    }
    let (head, tail) = s.split_at(s.len() - 3);
    let mut rev_groups = Vec::new();
    let mut rem = head;
    while rem.len() > 2 {
        let (left, right) = rem.split_at(rem.len() - 2);
        rev_groups.push(right);
        rem = left;
    }
    if !rem.is_empty() {
        rev_groups.push(rem);
    }
    rev_groups.reverse();
    let mut out = if neg { String::from("-") } else { String::new() };
    out.push_str(&rev_groups.join(","));
    out.push(',');
    out.push_str(tail);
    out
}

/// Format paise-accurate INR currency (`123456789` paise → `"₹12,34,567.89"`).
pub fn format_inr_paise(paise: i64) -> String {
    let neg = paise < 0;
    let abs = paise.unsigned_abs();
    let rupees = abs / 100;
    let rem = abs % 100;
    let grouped = format_indian_integer(rupees as i64);
    if neg {
        format!("-₹{grouped}.{rem:02}")
    } else {
        format!("₹{grouped}.{rem:02}")
    }
}

/// Convert a non-negative rupee amount into formal Indian English words
/// (e.g. `125400` → `"One Lakh Twenty-Five Thousand Four Hundred Rupees Only"`).
pub fn rupees_in_words(amount: u64) -> String {
    if amount == 0 {
        return "Zero Rupees Only".into();
    }
    const ONES: [&str; 20] = [
        "", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve",
        "Thirteen", "Fourteen", "Fifteen", "Sixteen", "Seventeen", "Eighteen", "Nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety"];

    fn two_digits(n: u64) -> String {
        if n < 20 {
            ONES[n as usize].to_string()
        } else {
            let t = TENS[(n / 10) as usize];
            let o = n % 10;
            if o == 0 { t.to_string() } else { format!("{t}-{}", ONES[o as usize]) }
        }
    }

    fn three_digits(n: u64) -> String {
        let h = n / 100;
        let r = n % 100;
        match (h, r) {
            (0, r) => two_digits(r),
            (h, 0) => format!("{} Hundred", ONES[h as usize]),
            (h, r) => format!("{} Hundred {}", ONES[h as usize], two_digits(r)),
        }
    }

    let mut parts = Vec::new();
    let crore = amount / 10_000_000;
    let lakh = (amount % 10_000_000) / 100_000;
    let thousand = (amount % 100_000) / 1_000;
    let rest = amount % 1_000;
    if crore > 0 {
        parts.push(format!("{} Crore", three_digits(crore)));
    }
    if lakh > 0 {
        parts.push(format!("{} Lakh", two_digits(lakh)));
    }
    if thousand > 0 {
        parts.push(format!("{} Thousand", two_digits(thousand)));
    }
    if rest > 0 {
        parts.push(three_digits(rest));
    }
    format!("{} Rupees Only", parts.join(" "))
}

/// Format an Indian legal/official date as `DD/MM/YYYY`.
pub fn format_indian_date(day: u8, month: u8, year: u16) -> String {
    format!("{day:02}/{month:02}/{year:04}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indian_currency_and_lakh_crore_formatting() {
        assert_eq!(format_indian_integer(999), "999");
        assert_eq!(format_indian_integer(12_345), "12,345");
        assert_eq!(format_indian_integer(1_234_567), "12,34,567");
        assert_eq!(format_indian_integer(-12_345_678), "-1,23,45,678");
        assert_eq!(format_inr_paise(123_456_789), "₹12,34,567.89");
        assert_eq!(rupees_in_words(125_400), "One Lakh Twenty-Five Thousand Four Hundred Rupees Only");
        assert_eq!(rupees_in_words(10_000_000), "One Crore Rupees Only");
    }

    #[test]
    fn hindi_transliteration_maps_common_office_terms() {
        assert_eq!(transliterate_hindi("namaste bharat"), "नमस्ते भारत");
        assert_eq!(transliterate_hindi("dinank 22/12/2026 vishay:"), "दिनांक 22/12/2026 विषय:");
        assert_eq!(transliterate_hindi("kamal nagar"), "कमल नगर");
        assert_eq!(transliterate_hindi("prakash"), "प्रकाश");
        assert_eq!(transliterate_hindi("prakaash"), "प्रकाश");
        assert_eq!(transliterate_hindi("user@bharatoffice.in"), "user@bharatoffice.in");
        assert!(SCHEDULED_LANGUAGES.len() >= 23);
        assert!(dictionary_len() >= 50);
    }

    #[test]
    fn indic_numerals_round_trip() {
        assert_eq!(to_devanagari_digits("2026"), "२०२६");
        assert_eq!(to_bengali_digits("123"), "১২৩");
        assert_eq!(to_tamil_digits("45"), "௪௫");
        assert_eq!(localize_digits("1234", "gu-IN"), "૧૨૩૪");
        assert_eq!(localize_digits("1234", "en-IN"), "1234");
        assert_eq!(to_ascii_digits("२०२६ १२३"), "2026 123");
    }

    #[test]
    fn gst_fy_and_validators_work() {
        let intra = GstBreakdown::compute(100_000_00, 18, false);
        assert_eq!(intra.cgst_paise, 9_000_00);
        assert_eq!(intra.sgst_paise, 9_000_00);
        assert_eq!(intra.total_paise, 118_000_00);

        let inter = GstBreakdown::compute(100_000_00, 18, true);
        assert_eq!(inter.igst_paise, 18_000_00);
        assert_eq!(inter.cgst_paise, 0);

        assert_eq!(financial_year_label(12, 2026), "FY 2026-27");
        assert_eq!(assessment_year_label(12, 2026), "AY 2027-28");
        assert_eq!(financial_year_label(2, 2027), "FY 2026-27");

        assert!(is_valid_pan("ABCDE1234F"));
        assert!(!is_valid_pan("abcde1234f"));
        assert!(is_valid_gstin("27ABCDE1234F1Z5"));
        assert_eq!(gst_state_name("27ABCDE1234F1Z5"), Some("Maharashtra"));
        assert!(is_valid_ifsc("SBIN0001234"));
        assert!(!is_valid_ifsc("SBIN1001234"));
        assert!(is_valid_pin_code("400001"));
        assert!(!is_valid_pin_code("012345"));
    }
}
