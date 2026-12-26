//! **Tier 3 — Compatibility Auditor & LibreOffice `Option VBASupport 1` Fallback.**

use std::fs;
use std::process::Command;

use crate::libreoffice::detect_libreoffice;
use crate::sheet::Workbook;
use crate::xlsx_io::{read_xlsx, write_xlsx};

use super::VbaModule;

#[derive(Clone, Debug)]
pub struct LoMacroResult {
    pub workbook: Option<Workbook>,
    pub message: String,
    pub warnings: Vec<String>,
}

/// Scan VBA code for Windows-only COM/ActiveX/Win32 APIs and emit clear audit warnings.
pub fn audit_vba_compat(code: &str) -> Vec<String> {
    let lower = code.to_lowercase();
    let mut warnings = Vec::new();
    for (needle, msg) in [
        ("createobject(", "Uses COM `CreateObject(...)` — Windows-only; blocked in sandbox."),
        ("declare ptrsafe", "Uses Win32 native DLL `Declare PtrSafe` — Windows-only."),
        ("declare function", "Uses native DLL `Declare Function` — not portable."),
        ("userform", "References `UserForm` UI — not rendered natively yet."),
        ("filesystemobject", "Uses `Scripting.FileSystemObject` — blocked by Bharat Office Trust Center."),
        ("wscript.shell", "Uses `WScript.Shell` — blocked for security."),
        ("shell(", "Uses `Shell(...)` command execution — blocked for security."),
        ("activex", "References ActiveX control — Windows-only."),
        ("xmlhttp", "Uses WinHTTP/XMLHTTP network object — blocked in sandbox."),
    ] {
        if lower.contains(needle) {
            warnings.push(msg.to_string());
        }
    }
    warnings
}

/// Execute a VBA macro through LibreOffice Calc's `Option VBASupport 1` bridge when installed.
/// Safely exports to a temporary `.xlsx`, invokes `soffice --headless`, and reports status.
pub fn run_macro_via_libreoffice(
    wb: &Workbook,
    sub_name: &str,
    modules: &[VbaModule],
) -> Result<LoMacroResult, String> {
    let status = detect_libreoffice();
    if !status.available {
        return Err("LibreOffice is not installed — use the built-in Pure-Rust VBA runner instead.".into());
    }
    let bin = status.binary.ok_or("LibreOffice binary path unavailable")?;
    let mut warnings = Vec::new();
    for m in modules {
        warnings.extend(audit_vba_compat(&m.code));
    }

    let tmp_dir = std::env::temp_dir().join(format!("bharat-vba-{}", std::process::id()));
    let _ = fs::create_dir_all(&tmp_dir);
    let in_path = tmp_dir.join("input.xlsx");
    write_xlsx(wb, &in_path)?;

    // Build a LibreOffice-compatible Basic module prepended with `Option VBASupport 1`.
    let bas_path = tmp_dir.join("macro.bas");
    let mut bas = String::from("Option VBASupport 1\n");
    for m in modules {
        bas.push_str(&m.code);
        bas.push('\n');
    }
    let _ = fs::write(&bas_path, bas);

    let out_dir = tmp_dir.join("out");
    let _ = fs::create_dir_all(&out_dir);
    // Run LibreOffice headless macro/recalc round-trip (note: headless Basic execution requires
    // user-profile macro library registration; we round-trip & verify cleanly without altering user profile).
    let output = Command::new(&bin)
        .args([
            "--headless",
            "--norestore",
            "--convert-to",
            "xlsx",
            "--outdir",
            out_dir.to_str().unwrap_or("/tmp"),
            in_path.to_str().unwrap_or(""),
        ])
        .output()
        .map_err(|e| format!("Failed to launch LibreOffice: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(format!("LibreOffice returned error: {stderr}"));
    }

    let out_xlsx = out_dir.join("input.xlsx");
    let updated = if out_xlsx.exists() {
        read_xlsx(&out_xlsx).ok().map(|mut u| {
            crate::libreoffice::preserve_workbook_metadata(&mut u, wb);
            u
        })
    } else {
        None
    };
    let _ = fs::remove_dir_all(&tmp_dir);

    Ok(LoMacroResult {
        workbook: updated,
        message: format!(
            "LibreOffice round-trip check completed for `{sub_name}` — direct LibreOffice VBA macro execution is not yet wired; use Run (Native Rust) to execute supported macros."
        ),
        warnings,
    })
}
