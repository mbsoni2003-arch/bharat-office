//! Clean-room 3-tier **VBA Macro Engine** for **Bharat Calc** (`MIT OR Apache-2.0`):
//! - **Tier 1 (`ovba.rs`)**: MS-OVBA RLE decompressor + `.xlsm` `xl/vbaProject.bin` module extractor
//!   & compatibility auditor (detects Windows-only COM/ActiveX APIs).
//! - **Tier 2 (`runtime.rs`)**: Sandboxed pure-Rust VBA-lite interpreter wired directly to
//!   `Workbook` / `Sheet` / `Range` / `Cells` / `ActiveSheet` / `Selection` / `Font` / `Interior`
//!   plus custom `Function` UDF evaluation (zero LibreOffice dependency, instant, safe).
//! - **Tier 3 (`lo_runner.rs`)**: Optional LibreOffice `Option VBASupport 1` external runner
//!   bridge when installed on Linux/Windows/macOS.

pub mod lo_runner;
pub mod ovba;
pub mod runtime;

use serde::{Deserialize, Serialize};

/// A single VBA code module (e.g. `Module1`, `Sheet1`, `ThisWorkbook`, `RecordedMacros`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VbaModule {
    pub name: String,
    pub code: String,
}

pub use lo_runner::{LoMacroResult, audit_vba_compat, run_macro_via_libreoffice};
pub use ovba::{decompress_ovba_container, extract_vba_modules};
pub use runtime::{
    VbaRunResult, eval_vba_udf, list_vba_subs, run_vba_macro,
};

/// Default starter GST & formatting VBA module offered inside the `Alt+F11` editor.
pub fn sample_vba_module() -> VbaModule {
    VbaModule {
        name: "Module1".into(),
        code: r#"' Bharat Calc VBA Macro Sample (Alt+F8 to run, Alt+F11 to edit)
Sub FormatHeaderAndTotal()
    Range("A1:D1").Font.Bold = True
    Range("A1:D1").Interior.Color = RGB(16, 124, 65)
    Range("A1:D1").Font.Color = RGB(255, 255, 255)
    Range("A1").Value = "Item"
    Range("B1").Value = "Qty"
    Range("C1").Value = "Rate"
    Range("D1").Value = "Total"
    Range("A2").Value = "Cloud Hosting"
    Range("B2").Value = 2
    Range("C2").Value = 15000
    Range("D2").Formula = "=B2*C2"
    MsgBox "Header formatted & sample row added!"
End Sub

Function GstAmount(taxable, ratePct)
    GstAmount = taxable * ratePct / 100
End Function
"#
        .into(),
    }
}
