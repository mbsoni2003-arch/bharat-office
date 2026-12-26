//! Mapping of WordCraft extensions to ONLYOFFICE `AVS_OFFICESTUDIO_FILE_*` format IDs.
//!
//! Numeric values match `onlyoffice/core/Common/OfficeFileFormats.h`:
//! - `AVS_OFFICESTUDIO_FILE_DOCUMENT = 0x0040` (64)
//! - `AVS_OFFICESTUDIO_FILE_DOCUMENT_DOCX = 0x0041` (65)
//! - `AVS_OFFICESTUDIO_FILE_PDF = 0x0201` (513)

/// Document format codes accepted by ONLYOFFICE's `x2t` converter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OoFormat {
    Docx,
    Doc,
    Odt,
    Rtf,
    Txt,
    Html,
    Mht,
    Epub,
    Fb2,
    Mobi,
    Docm,
    Dotx,
    Dotm,
    OdtFlat,
    Ott,
    DocxFlat,
    Hwp,
    Hwpx,
    Hwpml,
    Md,
    Pdf,
}

impl OoFormat {
    /// Numeric `AVS_OFFICESTUDIO_FILE_*` identifier from `Common/OfficeFileFormats.h`.
    pub const fn code(self) -> u32 {
        match self {
            OoFormat::Docx => 0x0040 + 0x0001,
            OoFormat::Doc => 0x0040 + 0x0002,
            OoFormat::Odt => 0x0040 + 0x0003,
            OoFormat::Rtf => 0x0040 + 0x0004,
            OoFormat::Txt => 0x0040 + 0x0005,
            OoFormat::Html => 0x0040 + 0x0006,
            OoFormat::Mht => 0x0040 + 0x0007,
            OoFormat::Epub => 0x0040 + 0x0008,
            OoFormat::Fb2 => 0x0040 + 0x0009,
            OoFormat::Mobi => 0x0040 + 0x000a,
            OoFormat::Docm => 0x0040 + 0x000b,
            OoFormat::Dotx => 0x0040 + 0x000c,
            OoFormat::Dotm => 0x0040 + 0x000d,
            OoFormat::OdtFlat => 0x0040 + 0x000e,
            OoFormat::Ott => 0x0040 + 0x000f,
            OoFormat::DocxFlat => 0x0040 + 0x0011,
            OoFormat::Hwp => 0x0040 + 0x0019,
            OoFormat::Hwpx => 0x0040 + 0x001a,
            OoFormat::Hwpml => 0x0040 + 0x001b,
            OoFormat::Md => 0x0040 + 0x001c,
            OoFormat::Pdf => 0x0200 + 0x0001,
        }
    }

    /// Canonical lowercase file extension (without leading dot).
    pub const fn extension(self) -> &'static str {
        match self {
            OoFormat::Docx => "docx",
            OoFormat::Doc => "doc",
            OoFormat::Odt => "odt",
            OoFormat::Rtf => "rtf",
            OoFormat::Txt => "txt",
            OoFormat::Html => "html",
            OoFormat::Mht => "mht",
            OoFormat::Epub => "epub",
            OoFormat::Fb2 => "fb2",
            OoFormat::Mobi => "mobi",
            OoFormat::Docm => "docm",
            OoFormat::Dotx => "dotx",
            OoFormat::Dotm => "dotm",
            OoFormat::OdtFlat => "fodt",
            OoFormat::Ott => "ott",
            OoFormat::DocxFlat => "xml",
            OoFormat::Hwp => "hwp",
            OoFormat::Hwpx => "hwpx",
            OoFormat::Hwpml => "hwpml",
            OoFormat::Md => "md",
            OoFormat::Pdf => "pdf",
        }
    }

    /// Resolve a file extension (case-insensitive, optional leading dot).
    pub fn from_extension(ext: &str) -> Option<Self> {
        let normalized = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        Some(match normalized.as_str() {
            "docx" => OoFormat::Docx,
            "doc" | "dot" => OoFormat::Doc,
            "odt" => OoFormat::Odt,
            "rtf" => OoFormat::Rtf,
            "txt" | "text" => OoFormat::Txt,
            "html" | "htm" => OoFormat::Html,
            "mht" | "mhtml" => OoFormat::Mht,
            "epub" => OoFormat::Epub,
            "fb2" => OoFormat::Fb2,
            "mobi" => OoFormat::Mobi,
            "docm" => OoFormat::Docm,
            "dotx" => OoFormat::Dotx,
            "dotm" => OoFormat::Dotm,
            "fodt" => OoFormat::OdtFlat,
            "ott" => OoFormat::Ott,
            "hwp" => OoFormat::Hwp,
            "hwpx" => OoFormat::Hwpx,
            "hwpml" => OoFormat::Hwpml,
            "md" | "markdown" => OoFormat::Md,
            "pdf" => OoFormat::Pdf,
            _ => return None,
        })
    }

    /// Formats that are better served by ONLYOFFICE `x2t` in `Auto` mode (legacy/unsupported natively).
    pub const fn prefers_onlyoffice(self) -> bool {
        matches!(
            self,
            OoFormat::Doc | OoFormat::Hwp | OoFormat::Hwpx | OoFormat::Hwpml | OoFormat::Epub | OoFormat::Fb2 | OoFormat::Mobi
        )
    }
}
