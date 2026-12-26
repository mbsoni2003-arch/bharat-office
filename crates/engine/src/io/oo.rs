//! Optional ONLYOFFICE `x2t` processing-engine integration.
//!
//! Keeps WordCraft's native Rust I/O fast path intact while letting `Auto` or
//! `OnlyOffice` mode delegate legacy/complex formats (`.doc`, `.dot`, `.hwp`,
//! `.hwpx`, `.epub`, `.fb2`, or failed native parses) to the external `x2t`
//! sidecar executable via `wordcraft-oo-bridge`.

use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

/// User-selectable document processing engine mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "String", into = "String")]
pub enum ProcessingEngine {
    /// Native WordCraft fast path with ONLYOFFICE `x2t` for legacy formats and parse fallbacks.
    #[default]
    Auto,
    /// Pure native WordCraft readers only (`x2t` is never invoked).
    Native,
    /// Prefer ONLYOFFICE `x2t` normalization for all supported Office/document formats.
    OnlyOffice,
}

impl ProcessingEngine {
    pub const ALL: [ProcessingEngine; 3] = [ProcessingEngine::Auto, ProcessingEngine::Native, ProcessingEngine::OnlyOffice];

    pub fn code(self) -> &'static str {
        match self {
            ProcessingEngine::Auto => "auto",
            ProcessingEngine::Native => "native",
            ProcessingEngine::OnlyOffice => "onlyoffice",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        let norm = code.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|m| m.code() == norm)
    }

    pub fn label(self) -> &'static str {
        match self {
            ProcessingEngine::Auto => "Auto (Native + ONLYOFFICE)",
            ProcessingEngine::Native => "Native Rust only",
            ProcessingEngine::OnlyOffice => "ONLYOFFICE x2t preferred",
        }
    }

    pub fn next(self) -> Self {
        match self {
            ProcessingEngine::Auto => ProcessingEngine::OnlyOffice,
            ProcessingEngine::OnlyOffice => ProcessingEngine::Native,
            ProcessingEngine::Native => ProcessingEngine::Auto,
        }
    }
}

impl From<String> for ProcessingEngine {
    fn from(s: String) -> Self {
        Self::from_code(&s).unwrap_or_default()
    }
}

impl From<ProcessingEngine> for String {
    fn from(m: ProcessingEngine) -> Self {
        m.code().to_string()
    }
}

/// Which backend loaded the most recent document (surfaced on the status bar).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadedBy {
    #[default]
    Native,
    OnlyOffice,
}

impl LoadedBy {
    pub fn label(self) -> &'static str {
        match self {
            LoadedBy::Native => "Native",
            LoadedBy::OnlyOffice => "ONLYOFFICE",
        }
    }
}

/// Runtime settings for the optional `x2t` sidecar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OoSettings {
    pub mode: ProcessingEngine,
    pub x2t_path: Option<PathBuf>,
    pub font_dir: Option<PathBuf>,
}

/// Snapshot reported to File › Options and `tools.processingEngineStatus`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineStatus {
    pub compiled_in: bool,
    pub available: bool,
    pub binary_path: Option<PathBuf>,
    pub mode: ProcessingEngine,
    pub last_loaded_by: LoadedBy,
}

fn state() -> &'static RwLock<(OoSettings, LoadedBy)> {
    static STATE: OnceLock<RwLock<(OoSettings, LoadedBy)>> = OnceLock::new();
    STATE.get_or_init(|| RwLock::new((OoSettings::default(), LoadedBy::Native)))
}

/// Read the active processing-engine mode.
pub fn mode() -> ProcessingEngine {
    state().read().map(|g| g.0.mode).unwrap_or_default()
}

/// Update the active processing-engine settings.
pub fn configure(settings: OoSettings) {
    if let Ok(mut g) = state().write() {
        g.0 = settings;
    }
}

/// Update only the engine mode, preserving configured paths.
pub fn set_mode(new_mode: ProcessingEngine) {
    if let Ok(mut g) = state().write() {
        g.0.mode = new_mode;
    }
}

/// Record which backend handled the last opened document.
pub fn record_loaded_by(engine: LoadedBy) {
    if let Ok(mut g) = state().write() {
        g.1 = engine;
    }
}

/// Return which backend handled the last opened document.
pub fn last_loaded_by() -> LoadedBy {
    state().read().map(|g| g.1).unwrap_or_default()
}

/// Whether `ext` should attempt ONLYOFFICE `x2t` before native parsing.
pub fn should_try_first(ext: &str, active: ProcessingEngine) -> bool {
    match active {
        ProcessingEngine::Native => false,
        ProcessingEngine::OnlyOffice => matches!(ext, "docx" | "docm" | "dotx" | "dotm" | "doc" | "dot" | "rtf" | "odt" | "ott" | "fodt" | "hwp" | "hwpx" | "epub" | "fb2"),
        ProcessingEngine::Auto => matches!(ext, "doc" | "dot" | "hwp" | "hwpx" | "hwpml" | "epub" | "fb2" | "mobi"),
    }
}

/// Current runtime availability of the `x2t` sidecar.
#[cfg(all(feature = "oo-engine", not(target_arch = "wasm32")))]
pub fn status() -> EngineStatus {
    let (settings, last) = state().read().map(|g| (g.0.clone(), g.1)).unwrap_or_default();
    let binary = wordcraft_oo_bridge::discover_x2t(settings.x2t_path.as_deref());
    EngineStatus {
        compiled_in: true,
        available: binary.is_some(),
        binary_path: binary,
        mode: settings.mode,
        last_loaded_by: last,
    }
}

/// Stub status when `oo-engine` is disabled or on WASM.
#[cfg(not(all(feature = "oo-engine", not(target_arch = "wasm32"))))]
pub fn status() -> EngineStatus {
    let (settings, last) = state().read().map(|g| (g.0.clone(), g.1)).unwrap_or_default();
    EngineStatus {
        compiled_in: false,
        available: false,
        binary_path: None,
        mode: settings.mode,
        last_loaded_by: last,
    }
}

/// Attempt to convert `bytes` (of extension `ext`) into normalized `.docx` bytes using `x2t`.
/// Returns `None` when `x2t` is disabled, unavailable, or doesn't support `ext`.
#[cfg(all(feature = "oo-engine", not(target_arch = "wasm32")))]
pub fn try_convert_to_docx(ext: &str, bytes: &[u8], password: Option<&str>) -> Option<Result<Vec<u8>, String>> {
    let settings = state().read().map(|g| g.0.clone()).unwrap_or_default();
    if settings.mode == ProcessingEngine::Native {
        return None;
    }
    let from = wordcraft_oo_bridge::OoFormat::from_extension(ext)?;
    let mut cfg = wordcraft_oo_bridge::X2tConfig::discover(settings.x2t_path.as_deref())?;
    cfg.font_dir = settings.font_dir;
    let res = wordcraft_oo_bridge::convert(
        &cfg,
        wordcraft_oo_bridge::ConvertRequest {
            input: bytes,
            from,
            to: wordcraft_oo_bridge::OoFormat::Docx,
            password,
        },
    )
    .map_err(|e| match e {
        wordcraft_oo_bridge::EngineError::PasswordRequired => wordcraft_docx::PASSWORD_REQUIRED.to_string(),
        wordcraft_oo_bridge::EngineError::WrongPassword => wordcraft_docx::WRONG_PASSWORD.to_string(),
        other => other.to_string(),
    });
    Some(res)
}

/// No-op when `oo-engine` is disabled or on WASM.
#[cfg(not(all(feature = "oo-engine", not(target_arch = "wasm32"))))]
pub fn try_convert_to_docx(_ext: &str, _bytes: &[u8], _password: Option<&str>) -> Option<Result<Vec<u8>, String>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_mode_round_trips_and_cycles() {
        for m in ProcessingEngine::ALL {
            assert_eq!(ProcessingEngine::from_code(m.code()), Some(m));
        }
        assert_eq!(ProcessingEngine::from_code("unknown"), None);
        assert_eq!(ProcessingEngine::Auto.next(), ProcessingEngine::OnlyOffice);
        assert_eq!(ProcessingEngine::OnlyOffice.next(), ProcessingEngine::Native);
        assert_eq!(ProcessingEngine::Native.next(), ProcessingEngine::Auto);
    }

    #[test]
    fn routing_rules_match_architecture() {
        assert!(!should_try_first("docx", ProcessingEngine::Auto));
        assert!(should_try_first("doc", ProcessingEngine::Auto));
        assert!(should_try_first("hwp", ProcessingEngine::Auto));
        assert!(should_try_first("docx", ProcessingEngine::OnlyOffice));
        assert!(!should_try_first("doc", ProcessingEngine::Native));
    }
}
