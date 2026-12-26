//! External **LibreOffice Calc** headless backend bridge for `bharat-calc`.
//!
//! Designed for **Windows, macOS, and Linux**:
//! - Cross-platform binary discovery (`BHARAT_SOFFICE_BIN`, standard Windows/macOS/Linux paths, `PATH`).
//! - Graceful fallback to pure-Rust `craft-xlsx` multi-sheet I/O + native formula engine
//!   when LibreOffice is not installed on a user's machine.
//! - Optional warm background listener (`LibreOfficeDaemon`) running
//!   `soffice --headless --accept=socket,host=127.0.0.1,port=2002;urp;` with clean shutdown on drop.
//! - Multi-sheet `.xlsx` round-trip recalculation (no lossy CSV conversion!).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::sheet::{Sheet, Workbook};
use crate::xlsx_io::{read_xlsx, write_xlsx};

/// Runtime detection status for the external LibreOffice Calc engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibreOfficeStatus {
    pub available: bool,
    pub binary: Option<PathBuf>,
    pub version: String,
    pub platform: &'static str,
}

/// Optional warm background LibreOffice headless listener process.
/// Terminates cleanly when dropped.
pub struct LibreOfficeDaemon {
    child: Child,
    profile_dir: PathBuf,
    pub port: u16,
}

impl LibreOfficeDaemon {
    /// Start a warm background LibreOffice listener on `127.0.0.1:<port>`.
    pub fn start(port: u16) -> Result<Self, String> {
        let bin = find_soffice().ok_or_else(|| "LibreOffice not found".to_string())?;
        let profile_dir = unique_temp_dir("lo-daemon")?;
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
            .map_err(|e| format!("Failed to start LibreOffice daemon: {e}"))?;
        Ok(Self {
            child,
            profile_dir,
            port,
        })
    }
}

impl Drop for LibreOfficeDaemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.profile_dir);
    }
}

/// Locate the `soffice` / `libreoffice` binary across **Windows, macOS, and Linux**.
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
        if let Ok(pf) = std::env::var("ProgramFiles") {
            candidates.push(PathBuf::from(pf).join("LibreOffice").join("program").join("soffice.exe"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice"));
        if let Ok(home) = std::env::var("HOME") {
            candidates.push(
                PathBuf::from(home)
                    .join("Applications")
                    .join("LibreOffice.app/Contents/MacOS/soffice"),
            );
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        candidates.push(PathBuf::from("/usr/bin/soffice"));
        candidates.push(PathBuf::from("/usr/bin/libreoffice"));
        candidates.push(PathBuf::from("/usr/local/bin/soffice"));
        candidates.push(PathBuf::from("/snap/bin/libreoffice"));
        if let Ok(home) = std::env::var("HOME") {
            candidates.push(PathBuf::from(home).join(".local/bin/soffice"));
        }
    }

    for p in candidates {
        if p.is_file() {
            return Some(p);
        }
    }

    // Fallback: search PATH.
    if let Ok(path_var) = std::env::var("PATH") {
        let sep = if cfg!(windows) { ';' } else { ':' };
        let exe_names: &[&str] = if cfg!(windows) {
            &["soffice.exe", "libreoffice.exe"]
        } else {
            &["soffice", "libreoffice"]
        };
        for dir in path_var.split(sep) {
            for name in exe_names {
                let p = Path::new(dir).join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn current_platform() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    }
}

fn file_url(path: &Path) -> String {
    let s = path.display().to_string().replace('\\', "/");
    if s.starts_with('/') {
        format!("file://{s}")
    } else {
        format!("file:///{s}")
    }
}

/// Probe LibreOffice Calc availability and version string.
pub fn detect_libreoffice() -> LibreOfficeStatus {
    let Some(bin) = find_soffice() else {
        return LibreOfficeStatus {
            available: false,
            binary: None,
            version: "Not installed (using native Rust engine)".into(),
            platform: current_platform(),
        };
    };
    let version = Command::new(&bin)
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Detected".into());
    LibreOfficeStatus {
        available: true,
        binary: Some(bin),
        version,
        platform: current_platform(),
    }
}

fn unique_temp_dir(tag: &str) -> Result<PathBuf, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("bharat-calc-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create temp dir: {e}"))?;
    Ok(dir)
}

/// Invoke `soffice --headless --convert-to <target_fmt>` using an isolated user profile
/// so it never conflicts with an open desktop LibreOffice session.
pub fn convert_file(input: &Path, out_dir: &Path, target_fmt: &str) -> Result<PathBuf, String> {
    let bin = find_soffice().ok_or_else(|| {
        "LibreOffice (`soffice`) not found on this machine. Using native Rust .xlsx engine.".to_string()
    })?;
    let profile_dir = unique_temp_dir("lo-profile")?;
    let profile_arg = format!("-env:UserInstallation={}", file_url(&profile_dir));

    let output = Command::new(&bin)
        .arg(&profile_arg)
        .arg("--headless")
        .arg("--nologo")
        .arg("--norestore")
        .arg("--convert-to")
        .arg(target_fmt)
        .arg("--outdir")
        .arg(out_dir)
        .arg(input)
        .output()
        .map_err(|e| format!("Failed to run LibreOffice: {e}"))?;

    let _ = fs::remove_dir_all(&profile_dir);

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("LibreOffice conversion failed: {}", stderr.trim()));
    }

    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("sheet");
    let ext = target_fmt.split(':').next().unwrap_or(target_fmt);
    let out_path = out_dir.join(format!("{stem}.{ext}"));
    if !out_path.is_file() {
        return Err(format!("Expected converted output not found: {}", out_path.display()));
    }
    Ok(out_path)
}

/// Import a full multi-sheet workbook:
/// - **`.xlsx` / `.xlsm`:** direct pure-Rust `craft-xlsx` (multi-sheet + raw formulas, zero LibreOffice needed!)
/// - **`.csv`:** direct pure-Rust CSV parser
/// - **`.ods` / `.xls`:** converts to `.xlsx` via LibreOffice Calc, then reads all sheets via `craft-xlsx`
pub fn import_workbook(path: &Path) -> Result<Workbook, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Sheet1");

    match ext.as_str() {
        "xlsx" | "xlsm" => read_xlsx(path),
        "csv" => {
            let raw = fs::read_to_string(path).map_err(|e| format!("Failed to read CSV: {e}"))?;
            Ok(Workbook {
                title: title.into(),
                sheets: vec![Sheet::from_csv(title, &raw)],
                active_sheet: 0,
                vba_project_bin: None,
                vba_modules: Vec::new(),
            })
        }
        _ => {
            let tmp = unique_temp_dir("import-xlsx")?;
            let xlsx_path = convert_file(path, &tmp, "xlsx")?;
            let wb = read_xlsx(&xlsx_path);
            let _ = fs::remove_dir_all(&tmp);
            wb
        }
    }
}

/// Export a full multi-sheet workbook:
/// - **`.xlsx`:** direct pure-Rust `craft-xlsx` (multi-sheet + raw formulas, works without LibreOffice!)
/// - **`.csv`:** active sheet CSV export
/// - **`.ods` / `.xls` / `.pdf`:** stages real multi-sheet `.xlsx` and converts via LibreOffice Calc headless
pub fn export_workbook(wb: &Workbook, output_path: &Path) -> Result<PathBuf, String> {
    let ext = output_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("xlsx")
        .to_ascii_lowercase();

    match ext.as_str() {
        "xlsx" => {
            write_xlsx(wb, output_path)?;
            Ok(output_path.to_path_buf())
        }
        "csv" => {
            fs::write(output_path, wb.active().to_csv())
                .map_err(|e| format!("Failed to write CSV: {e}"))?;
            Ok(output_path.to_path_buf())
        }
        other => {
            let tmp = unique_temp_dir("export-xlsx")?;
            let stem = output_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("workbook");
            let staged_xlsx = tmp.join(format!("{stem}.xlsx"));
            write_xlsx(wb, &staged_xlsx)?;
            let converted = convert_file(&staged_xlsx, &tmp, other)?;
            fs::copy(&converted, output_path)
                .map_err(|e| format!("Failed to save {}: {e}", output_path.display()))?;
            let _ = fs::remove_dir_all(&tmp);
            Ok(output_path.to_path_buf())
        }
    }
}

/// Preserve all sheet & workbook metadata that external `.xlsx` round-trips (LibreOffice recalc /
/// macro check) may drop or leave empty.
pub(crate) fn preserve_workbook_metadata(updated: &mut Workbook, original: &Workbook) {
    for (i, s) in updated.sheets.iter_mut().enumerate() {
        if let Some(old) = original.sheets.get(i) {
            if s.formats.is_empty() {
                s.formats = old.formats.clone();
            }
            if s.styles.is_empty() {
                s.styles = old.styles.clone();
            }
            s.notes = old.notes.clone();
            if s.col_widths.is_empty() {
                s.col_widths = old.col_widths.clone();
            }
            if s.row_heights.is_empty() {
                s.row_heights = old.row_heights.clone();
            }
            if s.merges.is_empty() {
                s.merges = old.merges.clone();
            }
            if s.auto_filter.is_none() {
                s.auto_filter = old.auto_filter;
            }
            if s.cond_rules.is_empty() {
                s.cond_rules = old.cond_rules.clone();
            }
            s.tables = old.tables.clone();
            if s.validations.is_empty() {
                s.validations = old.validations.clone();
            }
            s.charts = old.charts.clone();
            s.col_filters = old.col_filters.clone();
            s.sparklines = old.sparklines.clone();
            s.slicers = old.slicers.clone();
            s.row_groups = old.row_groups.clone();
            s.col_groups = old.col_groups.clone();
            s.hidden_rows = old.hidden_rows.clone();
            s.hidden_cols = old.hidden_cols.clone();
            s.scenarios = old.scenarios.clone();
            s.page_setup = old.page_setup.clone();
            s.frozen_rows = old.frozen_rows;
            s.frozen_cols = old.frozen_cols;
        }
    }
    updated.active_sheet = original
        .active_sheet
        .min(updated.sheets.len().saturating_sub(1));
    if updated.vba_project_bin.is_none() {
        updated.vba_project_bin = original.vba_project_bin.clone();
    }
    if updated.vba_modules.is_empty() {
        updated.vba_modules = original.vba_modules.clone();
    }
}

/// Round-trip the **entire multi-sheet `.xlsx` workbook** through **LibreOffice Calc** headless
/// so all formulas across all sheets (`VLOOKUP`, `XLOOKUP`, `SUMIFS`, `PMT`, `NPV`, etc.) recalculate
/// while keeping every sheet tab and raw formula intact (zero CSV loss!).
pub fn recalculate_workbook_via_lo(wb: &Workbook) -> Result<Workbook, String> {
    let tmp = unique_temp_dir("recalc-wb")?;
    let src_xlsx = tmp.join("input.xlsx");
    write_xlsx(wb, &src_xlsx)?;
    let out_dir = tmp.join("out");
    fs::create_dir_all(&out_dir).map_err(|e| format!("Failed to create output dir: {e}"))?;
    let recalc_xlsx = convert_file(&src_xlsx, &out_dir, "xlsx")?;
    let mut updated = read_xlsx(&recalc_xlsx)?;
    let _ = fs::remove_dir_all(&tmp);

    preserve_workbook_metadata(&mut updated, wb);
    Ok(updated)
}

/// Convenience wrappers kept for single-sheet callers.
pub fn import_spreadsheet(path: &Path) -> Result<Sheet, String> {
    Ok(import_workbook(path)?.active().clone())
}

pub fn export_spreadsheet(sheet: &Sheet, output_path: &Path) -> Result<PathBuf, String> {
    let wb = Workbook {
        title: sheet.name.clone(),
        sheets: vec![sheet.clone()],
        active_sheet: 0,
        vba_project_bin: None,
        vba_modules: Vec::new(),
    };
    export_workbook(&wb, output_path)
}

pub fn recalculate_sheet_via_lo(sheet: &Sheet) -> Result<Sheet, String> {
    let wb = Workbook {
        title: sheet.name.clone(),
        sheets: vec![sheet.clone()],
        active_sheet: 0,
        vba_project_bin: None,
        vba_modules: Vec::new(),
    };
    Ok(recalculate_workbook_via_lo(&wb)?.active().clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_tools::{ScenarioDef, SlicerDef, SparklineDef, SparklineKind};
    use crate::vba::VbaModule;

    #[test]
    fn preserve_workbook_metadata_retains_all_sheet_and_vba_fields() {
        let mut original = Workbook::blank("Meta");
        let s = original.active_mut();
        s.notes.insert((0, 0), "Note".into());
        s.sparklines.push(SparklineDef {
            dest: (1, 3),
            source: ((1, 0), (1, 2)),
            kind: SparklineKind::Line,
            color_hex: "#15803D".into(),
            show_markers: true,
            show_high_low: false,
        });
        s.slicers.push(SlicerDef {
            title: "Region".into(),
            col: 0,
            table_range: ((0, 0), (5, 2)),
            selected_values: vec!["West".into()],
            x_pos: 10.0,
            y_pos: 20.0,
            width: 140.0,
            height: 180.0,
        });
        s.row_groups.push((1, 3, false));
        s.col_groups.push((0, 1, true));
        s.hidden_rows.insert(2);
        s.hidden_cols.insert(4);
        s.scenarios.push(ScenarioDef {
            name: "Best Case".into(),
            changing_cells: vec![(1, 1)],
            values: vec!["150".into()],
            comment: "Upside".into(),
        });
        s.frozen_rows = 2;
        s.frozen_cols = 1;
        original.vba_project_bin = Some(vec![1, 2, 3]);
        original.vba_modules.push(VbaModule {
            name: "Module1".into(),
            code: "Sub Test()\nEnd Sub\n".into(),
        });

        let mut updated = Workbook::blank("Meta");
        preserve_workbook_metadata(&mut updated, &original);

        let us = updated.active();
        let os = original.active();
        assert_eq!(us.notes, os.notes);
        assert_eq!(us.sparklines, os.sparklines);
        assert_eq!(us.slicers, os.slicers);
        assert_eq!(us.row_groups, os.row_groups);
        assert_eq!(us.col_groups, os.col_groups);
        assert_eq!(us.hidden_rows, os.hidden_rows);
        assert_eq!(us.hidden_cols, os.hidden_cols);
        assert_eq!(us.scenarios, os.scenarios);
        assert_eq!(us.frozen_rows, 2);
        assert_eq!(us.frozen_cols, 1);
        assert_eq!(updated.vba_project_bin, original.vba_project_bin);
        assert_eq!(updated.vba_modules, original.vba_modules);
    }
}
