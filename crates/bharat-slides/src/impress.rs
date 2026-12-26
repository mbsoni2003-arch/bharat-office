//! External **LibreOffice Impress** headless backend bridge for `bharat-slides`.
//!
//! Designed for **Windows, macOS, and Linux**:
//! - Cross-platform binary discovery (`BHARAT_SOFFICE_BIN`, standard install dirs, `PATH`).
//! - Opens `.pptx`, `.odp`, `.ppt` by converting through headless Impress (`soffice --headless`).
//! - Saves/exports `.pptx`, `.odp`, `.pdf` through LibreOffice Impress.
//! - Optional warm background listener (`ImpressDaemon`) for low-latency repeat conversions.
//! - Graceful fallback to pure-Rust `.pptx` I/O when LibreOffice is not installed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::SlideDeck;
use crate::pptx_io::{read_pptx, write_pptx};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImpressStatus {
    pub available: bool,
    pub binary: Option<PathBuf>,
    pub version: String,
    pub platform: &'static str,
}

/// Optional warm background LibreOffice Impress listener process.
pub struct ImpressDaemon {
    child: Child,
    profile_dir: PathBuf,
    pub port: u16,
}

impl ImpressDaemon {
    pub fn start(port: u16) -> Result<Self, String> {
        let bin = find_soffice().ok_or_else(|| "LibreOffice Impress not found".to_string())?;
        let profile_dir = unique_temp_dir("lo-impress-daemon")?;
        let profile_uri = file_url(&profile_dir);
        let child = Command::new(&bin)
            .arg(format!("-env:UserInstallation={profile_uri}"))
            .arg("--headless")
            .arg("--invisible")
            .arg("--nocrashreport")
            .arg("--nodefault")
            .arg("--nofirststartwizard")
            .arg("--nologo")
            .arg("--norestore")
            .arg(format!("--accept=socket,host=127.0.0.1,port={port};urp;"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to start LibreOffice Impress daemon: {e}"))?;
        Ok(Self { child, profile_dir, port })
    }
}

impl Drop for ImpressDaemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.profile_dir);
    }
}

pub fn find_soffice() -> Option<PathBuf> {
    if let Ok(env_bin) = std::env::var("BHARAT_SOFFICE_BIN") {
        let p = PathBuf::from(env_bin.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "windows")]
    {
        candidates.push(PathBuf::from(r"C:\Program Files\LibreOffice\program\soffice.exe"));
        candidates.push(PathBuf::from(r"C:\Program Files (x86)\LibreOffice\program\soffice.exe"));
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        candidates.push(PathBuf::from("/usr/bin/soffice"));
        candidates.push(PathBuf::from("/usr/bin/libreoffice"));
        candidates.push(PathBuf::from("/usr/local/bin/soffice"));
        candidates.push(PathBuf::from("/snap/bin/libreoffice"));
    }
    for p in candidates {
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        let names: &[&str] = if cfg!(windows) {
            &["soffice.exe", "soffice.com"]
        } else {
            &["soffice", "libreoffice"]
        };
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn detect_impress() -> ImpressStatus {
    let platform = if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    };
    let Some(bin) = find_soffice() else {
        return ImpressStatus {
            available: false,
            binary: None,
            version: "LibreOffice Impress not found".into(),
            platform,
        };
    };
    let version = Command::new(&bin)
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "LibreOffice Impress".into());
    ImpressStatus {
        available: true,
        binary: Some(bin),
        version,
        platform,
    }
}

fn unique_temp_dir(prefix: &str) -> Result<PathBuf, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| format!("temp dir failed: {e}"))?;
    Ok(dir)
}

fn file_url(dir: &Path) -> String {
    let s = dir.to_string_lossy().replace('\\', "/");
    if s.starts_with('/') {
        format!("file://{s}")
    } else {
        format!("file:///{s}")
    }
}

/// Convert any presentation file (`.odp`, `.ppt`, `.pptx`, `.pdf`) through headless LibreOffice Impress.
pub fn convert_presentation(src: &Path, out_format: &str, out_dir: &Path) -> Result<PathBuf, String> {
    let bin = find_soffice().ok_or_else(|| "LibreOffice Impress is not installed".to_string())?;
    let profile_dir = unique_temp_dir("lo-impress-conv")?;
    let status = Command::new(&bin)
        .arg(format!("-env:UserInstallation={}", file_url(&profile_dir)))
        .arg("--headless")
        .arg("--invisible")
        .arg("--nocrashreport")
        .arg("--nofirststartwizard")
        .arg("--nologo")
        .arg("--norestore")
        .arg("--convert-to")
        .arg(out_format)
        .arg("--outdir")
        .arg(out_dir)
        .arg(src)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output();
    let _ = fs::remove_dir_all(&profile_dir);
    let out = status.map_err(|e| format!("Failed to invoke soffice: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("LibreOffice Impress conversion failed: {err}"));
    }
    let stem = src.file_stem().ok_or("Invalid filename")?;
    let target = out_dir.join(format!("{}.{out_format}", stem.to_string_lossy()));
    if !target.is_file() {
        return Err(format!("Expected converted output {} not found", target.display()));
    }
    Ok(target)
}

/// Open `.pptx` directly, OR `.odp`/`.ppt` via LibreOffice Impress headless conversion to `.pptx`.
pub fn import_presentation(path: &Path) -> Result<SlideDeck, String> {
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "pptx" {
        return read_pptx(path);
    }
    if ext == "bslides" || ext == "json" {
        let txt = fs::read_to_string(path).map_err(|e| format!("Read failed: {e}"))?;
        return serde_json::from_str(&txt).map_err(|e| format!("Invalid deck JSON: {e}"));
    }
    let tmp = unique_temp_dir("lo-impress-open")?;
    let converted = convert_presentation(path, "pptx", &tmp)?;
    let res = read_pptx(&converted);
    let _ = fs::remove_dir_all(&tmp);
    res
}

/// Export a `SlideDeck` to `.pptx` (pure Rust), `.bslides` (JSON), OR `.odp`/`.pdf`/`.ppt` via LibreOffice Impress.
pub fn export_presentation(deck: &SlideDeck, path: &Path) -> Result<(), String> {
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| "pptx".into());
    if ext == "pptx" {
        return write_pptx(deck, path);
    }
    if ext == "bslides" || ext == "json" {
        let txt = serde_json::to_string_pretty(deck).map_err(|e| format!("Serialize error: {e}"))?;
        return fs::write(path, txt).map_err(|e| format!("Write failed: {e}"));
    }
    let tmp = unique_temp_dir("lo-impress-exp")?;
    let stage_pptx = tmp.join("deck.pptx");
    write_pptx(deck, &stage_pptx)?;
    let converted = convert_presentation(&stage_pptx, &ext, &tmp)?;
    fs::copy(&converted, path).map_err(|e| format!("Copy failed: {e}"))?;
    let _ = fs::remove_dir_all(&tmp);
    Ok(())
}
