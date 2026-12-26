//! **Tier 1 — MS-OVBA Decompressor & Module Extractor** (clean-room from public Microsoft
//! Open Specification `[MS-OVBA] §2.4.1`). Reads compressed VBA source streams out of
//! `.xlsm` `xl/vbaProject.bin` packages without executing untrusted code.

use super::VbaModule;

/// Decompress a single `[MS-OVBA]` compressed container starting with signature byte `0x01`.
pub fn decompress_ovba_container(src: &[u8]) -> Option<Vec<u8>> {
    if src.first() != Some(&0x01) || src.len() < 3 {
        return None;
    }
    let mut pos = 1usize;
    let mut out = Vec::new();
    while pos + 2 <= src.len() {
        let header = u16::from_le_bytes([src[pos], src[pos + 1]]);
        pos += 2;
        // Signature bits 12..=14 must be 0b011.
        if (header & 0x7000) != 0x3000 {
            break;
        }
        let chunk_size = ((header & 0x0FFF) as usize) + 1;
        let is_compressed = (header & 0x8000) != 0;
        let chunk_end = pos.saturating_add(chunk_size).min(src.len());
        if !is_compressed {
            out.extend_from_slice(&src[pos..chunk_end]);
            pos = chunk_end;
            continue;
        }
        let chunk_start_out = out.len();
        while pos < chunk_end {
            let flags = src[pos];
            pos += 1;
            for bit in 0..8 {
                if pos >= chunk_end {
                    break;
                }
                if (flags & (1 << bit)) == 0 {
                    out.push(src[pos]);
                    pos += 1;
                } else {
                    if pos + 2 > chunk_end {
                        return Some(out);
                    }
                    let token = u16::from_le_bytes([src[pos], src[pos + 1]]);
                    pos += 2;
                    let written = out.len() - chunk_start_out;
                    if written == 0 {
                        return None;
                    }
                    let mut bit_count = 4u32;
                    while (1usize << bit_count) < written && bit_count < 12 {
                        bit_count += 1;
                    }
                    let len_mask = 0xFFFFu16 >> bit_count;
                    let offset_mask = !len_mask;
                    let length = ((token & len_mask) as usize) + 3;
                    let offset = (((token & offset_mask) >> (16 - bit_count)) as usize) + 1;
                    if offset == 0 || offset > out.len() {
                        return None;
                    }
                    for _ in 0..length {
                        let b = out[out.len() - offset];
                        out.push(b);
                    }
                }
            }
        }
        pos = chunk_end;
        // Sanity cap to protect against malformed streams (8 MB).
        if out.len() > 8 * 1024 * 1024 {
            break;
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Scan a raw `xl/vbaProject.bin` CFB blob and extract readable `VbaModule`s using
/// MS-OVBA container decompression (`Attribute VB_Name = "..."`).
pub fn extract_vba_modules(vba_bin: &[u8]) -> Vec<VbaModule> {
    let mut modules = Vec::new();
    let mut i = 0usize;
    while i + 4 < vba_bin.len() {
        // Look for MS-OVBA compressed container signature (`0x01`) + valid chunk header (`0b011` in bits 12..14).
        if vba_bin[i] == 0x01 {
            let hdr = u16::from_le_bytes([vba_bin[i + 1], vba_bin[i + 2]]);
            if (hdr & 0x7000) == 0x3000 && (hdr & 0x8000) != 0 {
                let slice_end = (i + 65_536).min(vba_bin.len());
                if let Some(decoded) = decompress_ovba_container(&vba_bin[i..slice_end])
                    && let Ok(text) = std::str::from_utf8(&decoded)
                    && let Some(name) = parse_vb_name(text)
                    && !modules.iter().any(|m: &VbaModule| m.name == name)
                {
                    let cleaned: String = text
                        .lines()
                        .filter(|l| !l.trim_start().starts_with("Attribute VB_"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !cleaned.trim().is_empty() {
                        modules.push(VbaModule {
                            name,
                            code: cleaned.trim().to_string(),
                        });
                    }
                    i += ((hdr & 0x0FFF) as usize) + 3;
                    continue;
                }
            }
        }
        i += 1;
    }
    modules
}

fn parse_vb_name(text: &str) -> Option<String> {
    for line in text.lines().take(20) {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Attribute VB_Name =") {
            let name = rest.trim().trim_matches('"').trim();
            if !name.is_empty() && name.len() <= 64 {
                return Some(name.to_string());
            }
        }
    }
    None
}
