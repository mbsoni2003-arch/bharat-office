//! Rule-based phonetic Romanized Hindi → Devanagari transliteration engine.
//!
//! Combines a curated high-accuracy dictionary for common Indian office/legal terms
//! with a syllable-level consonant + matra + halant parser so arbitrary words
//! transliterate cleanly while preserving punctuation, digits, and URLs.

/// High-frequency dictionary overrides for irregular/preferred Hindi spellings.
const PHRASE_MAP: &[(&str, &str)] = &[
    ("namaste", "नमस्ते"),
    ("namaskar", "नमस्कार"),
    ("bharat", "भारत"),
    ("hindustan", "हिन्दुस्तान"),
    ("dhanyawad", "धन्यवाद"),
    ("dhanyavad", "धन्यवाद"),
    ("swagat", "स्वागत"),
    ("shukriya", "शुक्रिया"),
    ("parichay", "परिचय"),
    ("patra", "पत्र"),
    ("sarkar", "सरकार"),
    ("mahodaya", "महोदया"),
    ("mahoday", "महोदय"),
    ("pranam", "प्रणाम"),
    ("jai", "जय"),
    ("hind", "हिन्द"),
    ("satya", "सत्य"),
    ("shanti", "शांति"),
    ("samachar", "समाचार"),
    ("vidyalaya", "विद्यालय"),
    ("karyalaya", "कार्यालय"),
    ("dinank", "दिनांक"),
    ("vishay", "विषय"),
    ("rupaye", "रुपये"),
    ("rupaya", "रुपया"),
    ("prarthana", "प्रार्थना"),
    ("nivasi", "निवासी"),
    ("desh", "देश"),
    ("seva", "सेवा"),
    ("bhasha", "भाषा"),
    ("mantralaya", "मंत्रालय"),
    ("adhikari", "अधिकारी"),
    ("sachiv", "सचिव"),
    ("adhyaksh", "अध्यक्ष"),
    ("pradhan", "प्रधान"),
    ("niyam", "नियम"),
    ("adesh", "आदेश"),
    ("suchna", "सूचना"),
    ("nivedan", "निवेदन"),
    ("krupa", "कृपा"),
    ("kripya", "कृपया"),
    ("kripa", "कृपा"),
    ("dhyaan", "ध्यान"),
    ("dhyan", "ध्यान"),
    ("sampark", "संपर्क"),
    ("hastakshar", "हस्ताक्षर"),
    ("praman", "प्रमाण"),
    ("yojana", "योजना"),
    ("vibhag", "विभाग"),
    ("jila", "जिला"),
    ("rajya", "राज्य"),
    ("rashtra", "राष्ट्र"),
    ("samvidhan", "संविधान"),
    ("shiksha", "शिक्षा"),
    ("swasthya", "स्वास्थ्य"),
    ("prakash", "प्रकाश"),
    ("vikas", "विकास"),
    ("kisan", "किसान"),
    ("bazaar", "बाज़ार"),
    ("bazar", "बाज़ार"),
];

/// Independent vowels (word-initial or after another vowel), longest match first.
const INDEPENDENT_VOWELS: &[(&str, &str)] = &[
    ("aa", "आ"),
    ("ee", "ई"),
    ("ii", "ई"),
    ("oo", "ऊ"),
    ("uu", "ऊ"),
    ("ai", "ऐ"),
    ("au", "औ"),
    ("ri", "ऋ"),
    ("a", "अ"),
    ("i", "इ"),
    ("u", "उ"),
    ("e", "ए"),
    ("o", "ओ"),
];

/// Dependent vowel signs (matras) attached to a preceding consonant, longest match first.
const MATRAS: &[(&str, &str)] = &[
    ("aa", "ा"),
    ("ee", "ी"),
    ("ii", "ी"),
    ("oo", "ू"),
    ("uu", "ू"),
    ("ai", "ै"),
    ("au", "ौ"),
    ("ri", "ृ"),
    ("a", ""), // inherent vowel
    ("i", "ि"),
    ("u", "ु"),
    ("e", "े"),
    ("o", "ो"),
];

/// Consonants ordered longest-match-first so digraphs/trigraphs win cleanly.
const CONSONANTS: &[(&str, &str)] = &[
    ("ksh", "क्ष"),
    ("gya", "ज्ञ"),
    ("shr", "श्र"),
    ("chh", "छ"),
    ("kh", "ख"),
    ("gh", "घ"),
    ("ng", "ङ"),
    ("ch", "च"),
    ("jh", "झ"),
    ("ny", "ञ"),
    ("th", "थ"),
    ("dh", "ध"),
    ("ph", "फ"),
    ("bh", "भ"),
    ("sh", "श"),
    ("k", "क"),
    ("q", "क़"),
    ("g", "ग"),
    ("c", "क"),
    ("j", "ज"),
    ("z", "ज़"),
    ("t", "त"),
    ("d", "द"),
    ("n", "न"),
    ("p", "प"),
    ("f", "फ़"),
    ("b", "ब"),
    ("m", "म"),
    ("y", "य"),
    ("r", "र"),
    ("l", "ल"),
    ("v", "व"),
    ("w", "व"),
    ("s", "स"),
    ("h", "ह"),
    ("x", "क्स"),
];

const HALANT: &str = "्";
const ANUSVARA: &str = "ं";

fn match_prefix<'a>(s: &str, table: &'a [(&'a str, &'a str)]) -> Option<(&'a str, &'a str)> {
    table.iter().copied().find(|(k, _)| s.starts_with(k))
}

fn is_vowel_start(s: &str) -> bool {
    matches!(s.as_bytes().first(), Some(b'a' | b'e' | b'i' | b'o' | b'u'))
}

/// Convert a single lowercase ASCII alphabetic word into Devanagari phonetically.
pub fn transliterate_word_phonetic(word: &str) -> String {
    let lower = word.to_ascii_lowercase();
    if lower.is_empty() {
        return String::new();
    }
    if let Some((_, dev)) = PHRASE_MAP.iter().find(|(k, _)| *k == lower) {
        return (*dev).to_string();
    }

    let mut out = String::new();
    let mut i = 0usize;
    let bytes = lower.len();

    while i < bytes {
        let rest = &lower[i..];

        // 1. Anusvara shortcut: 'n'/'m' followed by a consonant (not vowel) inside a word.
        if (rest.starts_with('n') || rest.starts_with('m'))
            && i > 0
            && rest.len() > 1
            && !is_vowel_start(&rest[1..])
            && !rest.starts_with("ny")
            && !rest.starts_with("ng")
            && rest[1..].chars().next().is_some_and(|c| c != 'n' && c != 'm')
            && rest.starts_with('n')
            && !rest.starts_with("nh")
            && match_prefix(&rest[1..], CONSONANTS).is_some()
        {
            out.push_str(ANUSVARA);
            i += 1;
            continue;
        }

        // 2. Try consonant cluster.
        if let Some((ckey, cdev)) = match_prefix(rest, CONSONANTS) {
            out.push_str(cdev);
            i += ckey.len();
            let after = &lower[i..];

            if after.is_empty() {
                // Standard Hindi schwa deletion at word end (e.g. kamal → कमल, bharat → भारत).
                continue;
            }
            if let Some((vkey, matra)) = match_prefix(after, MATRAS) {
                // Don't consume `ri` as matra if another consonant follows immediately with vowel? Keeping `ri` simple works well (e.g. `kri` → कृ).
                out.push_str(matra);
                i += vkey.len();
            } else {
                // Followed immediately by another consonant → attach halant for conjunct.
                out.push_str(HALANT);
            }
            continue;
        }

        // 3. Independent vowel.
        if let Some((vkey, vdev)) = match_prefix(rest, INDEPENDENT_VOWELS) {
            out.push_str(vdev);
            i += vkey.len();
            continue;
        }

        // 4. Fallback: preserve unknown character.
        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Transliterate a space-separated Romanized Hindi string into Devanagari.
/// Preserves surrounding punctuation, numbers, URLs, and already-Indic text intact.
pub fn transliterate_hindi(input: &str) -> String {
    input
        .split(' ')
        .map(|token| {
            let trimmed = token.trim_matches(|c: char| !c.is_ascii_alphabetic());
            if trimmed.is_empty()
                || token.contains('@')
                || token.contains("://")
                || token.chars().any(|c| !c.is_ascii() || c.is_ascii_digit())
            {
                return token.to_string();
            }
            let dev = transliterate_word_phonetic(trimmed);
            token.replace(trimmed, &dev)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Return how many curated dictionary entries are loaded in the Hindi engine.
pub fn dictionary_len() -> usize {
    PHRASE_MAP.len()
}
