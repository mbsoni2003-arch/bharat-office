//! Isolated sidecar bridge for ONLYOFFICE's `x2t` document converter.
//!
//! Invokes `x2t` as an external subprocess with an XML `<TaskQueueDataConvert>`
//! configuration file inside a private temporary directory, enforcing timeouts,
//! output size caps, magic-byte checks, and automatic cleanup on drop.
//!
//! # Licensing boundary
//! This crate is pure Rust (`MIT OR Apache-2.0`) with zero dependencies.
//! ONLYOFFICE's `x2t` binary (`AGPL-3.0-only`) is never linked into this crate.

pub mod formats;
pub mod xml_config;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub use formats::OoFormat;
use xml_config::{XmlTask, build_task_xml};

/// Default timeout for a single `x2t` conversion.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(45);
/// Default output size limit (128 MiB) to guard against runaway conversions.
pub const DEFAULT_MAX_OUTPUT_BYTES: u64 = 128 * 1024 * 1024;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Configuration for invoking the external `x2t` sidecar binary.
#[derive(Clone, Debug)]
pub struct X2tConfig {
    pub binary_path: PathBuf,
    pub font_dir: Option<PathBuf>,
    pub all_fonts_path: Option<PathBuf>,
    pub timeout: Duration,
    pub max_output_bytes: u64,
}

impl X2tConfig {
    /// Construct a config for an explicit `x2t` executable path with safe defaults.
    pub fn new(binary_path: impl Into<PathBuf>) -> Self {
        Self {
            binary_path: binary_path.into(),
            font_dir: None,
            all_fonts_path: None,
            timeout: DEFAULT_TIMEOUT,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
        }
    }

    /// Discover `x2t` using `configured` (if set), bundled app-dir sidecar paths,
    /// standard Linux install locations, and `PATH`.
    pub fn discover(configured: Option<&Path>) -> Option<Self> {
        discover_x2t(configured).map(Self::new)
    }
}

/// Parameters for converting a single in-memory document buffer.
pub struct ConvertRequest<'a> {
    pub input: &'a [u8],
    pub from: OoFormat,
    pub to: OoFormat,
    pub password: Option<&'a str>,
}

/// Structured error returned by the sidecar bridge.
#[derive(Debug)]
pub enum EngineError {
    NotInstalled,
    Timeout { timeout: Duration },
    ExitFailure { code: Option<i32>, stderr: String },
    PasswordRequired,
    WrongPassword,
    OutputTooLarge { size: u64, limit: u64 },
    InvalidOutput { reason: String },
    Io(std::io::Error),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::NotInstalled => write!(f, "ONLYOFFICE x2t converter binary not found"),
            EngineError::Timeout { timeout } => write!(f, "ONLYOFFICE x2t conversion timed out after {}s", timeout.as_secs()),
            EngineError::ExitFailure { code, stderr } => {
                let code_txt = code.map_or_else(|| "signal".to_string(), |c| c.to_string());
                if stderr.trim().is_empty() {
                    write!(f, "ONLYOFFICE x2t exited with status {code_txt}")
                } else {
                    write!(f, "ONLYOFFICE x2t exited with status {code_txt}: {}", stderr.trim())
                }
            }
            EngineError::PasswordRequired => write!(f, "password required"),
            EngineError::WrongPassword => write!(f, "wrong password"),
            EngineError::OutputTooLarge { size, limit } => {
                write!(f, "ONLYOFFICE x2t output ({size} bytes) exceeded limit ({limit} bytes)")
            }
            EngineError::InvalidOutput { reason } => write!(f, "invalid ONLYOFFICE x2t output: {reason}"),
            EngineError::Io(e) => write!(f, "ONLYOFFICE x2t I/O error: {e}"),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<std::io::Error> for EngineError {
    fn from(err: std::io::Error) -> Self {
        EngineError::Io(err)
    }
}

/// RAII private temporary directory removed automatically on drop.
struct PrivateTempDir(PathBuf);

impl PrivateTempDir {
    fn create() -> Result<Self, std::io::Error> {
        let base = std::env::temp_dir();
        let pid = std::process::id();
        for _ in 0..32 {
            let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = base.join(format!("wordcraft-x2t-{pid}-{n}"));
            match fs::create_dir(&dir) {
                Ok(()) => {
                    restrict_dir_permissions(&dir);
                    return Ok(Self(dir));
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "could not create unique temp dir"))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for PrivateTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn restrict_dir_permissions(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn restrict_dir_permissions(_dir: &Path) {}

/// Locate a usable `x2t` executable path.
pub fn discover_x2t(configured: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = configured.filter(|p| !p.as_os_str().is_empty()) {
        if is_executable_file(p) {
            return Some(p.to_path_buf());
        }
    }
    if let Some(env_bin) = std::env::var_os("WORDCRAFT_X2T_BIN") {
        let p = PathBuf::from(env_bin);
        if is_executable_file(&p) {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for rel in ["x2t", "x2t.exe", "libexec/x2t", "../libexec/x2t"] {
                let candidate = dir.join(rel);
                if is_executable_file(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }
    for sys in ["/usr/bin/x2t", "/usr/local/bin/x2t", "/opt/onlyoffice/documentserver/server/FileConverter/bin/x2t"] {
        let p = Path::new(sys);
        if is_executable_file(p) {
            return Some(p.to_path_buf());
        }
    }
    find_in_path(if cfg!(windows) { "x2t.exe" } else { "x2t" })
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else { return false };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Convert in-memory document bytes using the configured `x2t` executable.
pub fn convert(cfg: &X2tConfig, req: ConvertRequest<'_>) -> Result<Vec<u8>, EngineError> {
    if !is_executable_file(&cfg.binary_path) {
        return Err(EngineError::NotInstalled);
    }
    let tmp = PrivateTempDir::create()?;
    let input_path = tmp.path().join(format!("input.{}", req.from.extension()));
    let output_path = tmp.path().join(format!("output.{}", req.to.extension()));
    let xml_path = tmp.path().join("params.xml");

    fs::write(&input_path, req.input)?;
    let xml = build_task_xml(&XmlTask {
        file_from: &input_path,
        file_to: &output_path,
        format_from: req.from,
        format_to: req.to,
        font_dir: cfg.font_dir.as_deref(),
        all_fonts_path: cfg.all_fonts_path.as_deref(),
        password: req.password,
    });
    fs::write(&xml_path, xml)?;

    run_with_timeout(&cfg.binary_path, &xml_path, cfg.timeout)?;

    let meta = fs::metadata(&output_path).map_err(|_| EngineError::InvalidOutput {
        reason: "converter did not produce an output file".into(),
    })?;
    if meta.len() == 0 {
        return Err(EngineError::InvalidOutput {
            reason: "converter produced an empty output file".into(),
        });
    }
    if meta.len() > cfg.max_output_bytes {
        return Err(EngineError::OutputTooLarge { size: meta.len(), limit: cfg.max_output_bytes });
    }
    let bytes = fs::read(&output_path)?;
    validate_magic(&bytes, req.to)?;
    Ok(bytes)
}

fn run_with_timeout(binary: &Path, xml_path: &Path, timeout: Duration) -> Result<(), EngineError> {
    let mut child = Command::new(binary)
        .arg(xml_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;

    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait()? {
            Some(status) => {
                if status.success() {
                    return Ok(());
                }
                let mut stderr_buf = String::new();
                if let Some(err) = child.stderr.take() {
                    use std::io::Read;
                    let _ = err.take(4096).read_to_string(&mut stderr_buf);
                }
                return Err(classify_failure(status.code(), stderr_buf));
            }
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(EngineError::Timeout { timeout });
            }
            None => thread::sleep(Duration::from_millis(20)),
        }
    }
}

fn classify_failure(code: Option<i32>, stderr: String) -> EngineError {
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("password required") || lower.contains("encrypted") {
        EngineError::PasswordRequired
    } else if lower.contains("wrong password") || lower.contains("invalid password") {
        EngineError::WrongPassword
    } else {
        EngineError::ExitFailure { code, stderr }
    }
}

fn validate_magic(bytes: &[u8], to: OoFormat) -> Result<(), EngineError> {
    let ok = match to {
        OoFormat::Docx | OoFormat::Docm | OoFormat::Dotx | OoFormat::Dotm | OoFormat::Odt | OoFormat::Ott | OoFormat::Epub => {
            bytes.starts_with(b"PK\x03\x04")
        }
        OoFormat::Pdf => bytes.starts_with(b"%PDF-"),
        _ => true,
    };
    if ok {
        Ok(())
    } else {
        Err(EngineError::InvalidOutput {
            reason: format!("unexpected header bytes for .{}", to.extension()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml_config::escape_xml;

    #[test]
    fn format_codes_match_office_file_formats_header() {
        assert_eq!(OoFormat::Docx.code(), 0x0041);
        assert_eq!(OoFormat::Doc.code(), 0x0042);
        assert_eq!(OoFormat::Odt.code(), 0x0043);
        assert_eq!(OoFormat::Rtf.code(), 0x0044);
        assert_eq!(OoFormat::Txt.code(), 0x0045);
        assert_eq!(OoFormat::Html.code(), 0x0046);
        assert_eq!(OoFormat::Hwp.code(), 0x0059);
        assert_eq!(OoFormat::Hwpx.code(), 0x005a);
        assert_eq!(OoFormat::Md.code(), 0x005c);
        assert_eq!(OoFormat::Pdf.code(), 0x0201);
        assert_eq!(OoFormat::from_extension(".DOCX"), Some(OoFormat::Docx));
        assert_eq!(OoFormat::from_extension("doc"), Some(OoFormat::Doc));
        assert!(OoFormat::Doc.prefers_onlyoffice());
        assert!(!OoFormat::Docx.prefers_onlyoffice());
    }

    #[test]
    fn xml_escaping_and_builder_protect_paths_and_passwords() {
        assert_eq!(escape_xml("a&b<c>\"d'"), "a&amp;b&lt;c&gt;&quot;d&apos;");
        let xml = build_task_xml(&XmlTask {
            file_from: Path::new("/tmp/a&b.doc"),
            file_to: Path::new("/tmp/out.docx"),
            format_from: OoFormat::Doc,
            format_to: OoFormat::Docx,
            font_dir: Some(Path::new("/usr/share/fonts")),
            all_fonts_path: None,
            password: Some("p@ss\"word<1>"),
        });
        assert!(xml.contains("<m_sFileFrom>/tmp/a&amp;b.doc</m_sFileFrom>"));
        assert!(xml.contains("<m_nFormatFrom>66</m_nFormatFrom>"));
        assert!(xml.contains("<m_nFormatTo>65</m_nFormatTo>"));
        assert!(xml.contains("<m_sFontDir>/usr/share/fonts</m_sFontDir>"));
        assert!(xml.contains("<m_sJsonParams>"));
        assert!(xml.contains("&lt;1&gt;"));
    }

    #[test]
    fn missing_binary_returns_not_installed() {
        let cfg = X2tConfig::new("/nonexistent/path/to/x2t");
        let err = convert(
            &cfg,
            ConvertRequest { input: b"hello", from: OoFormat::Txt, to: OoFormat::Docx, password: None },
        )
        .unwrap_err();
        assert!(matches!(err, EngineError::NotInstalled));
    }

    #[test]
    fn invalid_zip_magic_rejected() {
        let err = validate_magic(b"not a zip", OoFormat::Docx).unwrap_err();
        assert!(matches!(err, EngineError::InvalidOutput { .. }));
        assert!(validate_magic(b"PK\x03\x04rest", OoFormat::Docx).is_ok());
        assert!(validate_magic(b"%PDF-1.7", OoFormat::Pdf).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn end_to_end_with_mock_x2t_script_and_cleanup() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = PrivateTempDir::create().unwrap();
        let script = tmp.path().join("mock-x2t.sh");
        fs::write(
            &script,
            "#!/bin/sh\nout=$(sed -n 's|.*<m_sFileTo>\\(.*\\)</m_sFileTo>.*|\\1|p' \"$1\")\nprintf 'PK\\003\\004mockdocx' > \"$out\"\n",
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

        let cfg = X2tConfig::new(&script);
        let bytes = convert(
            &cfg,
            ConvertRequest { input: b"legacy doc bytes", from: OoFormat::Doc, to: OoFormat::Docx, password: None },
        )
        .unwrap();
        assert_eq!(bytes, b"PK\x03\x04mockdocx");
    }

    #[cfg(unix)]
    #[test]
    fn timeout_kills_hung_converter() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = PrivateTempDir::create().unwrap();
        let script = tmp.path().join("hang-x2t.sh");
        fs::write(&script, "#!/bin/sh\nsleep 5\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

        let mut cfg = X2tConfig::new(&script);
        cfg.timeout = Duration::from_millis(120);
        let err = convert(
            &cfg,
            ConvertRequest { input: b"hello", from: OoFormat::Txt, to: OoFormat::Docx, password: None },
        )
        .unwrap_err();
        assert!(matches!(err, EngineError::Timeout { .. }));
    }
}
