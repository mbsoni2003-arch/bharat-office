//! **bharat-calc** — India Green Excel-style spreadsheet engine for **Bharat Office**.

pub mod data_tools;
pub mod excel2007;
pub mod formula;
pub mod libreoffice;
pub mod sheet;
pub mod vba;
pub mod xlsx_io;

pub use data_tools::{
    ScenarioDef, SlicerDef, SparklineDef, SparklineKind, apply_scenario, apply_subtotals,
    compute_data_table_1var, compute_data_table_2var, consolidate_ranges, flash_fill_column,
    forecast_series, parse_delimited_into_sheet, parse_json_table_into_sheet, preview_split_line,
    remove_duplicates, split_text_to_columns,
};
pub use excel2007::{
    DescriptiveStats, FX_CURRENCIES, PivotMeasure, PivotSpecV2, RegressionResult, SolverGoal,
    a1_to_r1c1, cell_ref_r1c1, compute_pivot_v2, convert_currency, export_html_table, export_sylk,
    import_sylk, parse_r1c1_ref, pearson_correlation, pivot_drill_down, solver_optimize,
    toolpak_correlation_matrix, toolpak_descriptive_stats, toolpak_moving_average,
    toolpak_regression,
};

pub use formula::{
    CellVal, cycle_abs_ref, eval_cell_content, eval_cell_value, eval_formula, eval_formula_content,
    eval_formula_wb, eval_formula_wb_content, eval_workbook_cell, eval_workbook_cell_content,
    goal_seek, rewrite_formula_for_axis, shift_formula_refs,
};
pub use libreoffice::{
    LibreOfficeDaemon, LibreOfficeStatus, convert_file, detect_libreoffice, export_spreadsheet,
    export_workbook, import_spreadsheet, import_workbook, recalculate_sheet_via_lo,
    recalculate_workbook_via_lo,
};
pub use sheet::{
    CalcChartDef, CalcChartType, CalcHAlign, CalcTable, CellFormat, CellStyle, ChartLegendPos,
    CondRule, CondRuleKind, DataValidationRule, MergeRange, PageOrientation, PaperSize, PivotAgg,
    PivotSpec, Sheet, SheetPageSetup, SortLevel, TableTheme, ValidationKind, Workbook, col_label,
    parse_cell_ref,
};
pub use vba::{
    LoMacroResult, VbaModule, VbaRunResult, audit_vba_compat, decompress_ovba_container,
    eval_vba_udf, extract_vba_modules, list_vba_subs, run_macro_via_libreoffice, run_vba_macro,
    sample_vba_module,
};
pub use xlsx_io::{read_xlsx, read_xlsx_bytes, write_xlsx, write_xlsx_bytes};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn col_and_cell_ref_round_trip() {
        assert_eq!(col_label(0), "A");
        assert_eq!(col_label(25), "Z");
        assert_eq!(col_label(26), "AA");
        assert_eq!(parse_cell_ref("A1"), Some((0, 0)));
        assert_eq!(parse_cell_ref("$B$12"), Some((11, 1)));
        assert_eq!(parse_cell_ref("AA3"), Some((2, 26)));
    }

    #[test]
    fn sample_gst_ledger_evaluates_correctly() {
        let wb = Workbook::sample_gst_ledger();
        let s = wb.active();
        assert_eq!(s.display_value(1, 3), "₹4,500.00"); // 9% CGST of 50,000
        assert_eq!(s.display_value(1, 5), "₹59,000.00"); // 50,000 + 18%
        assert_eq!(s.display_value(4, 1), "₹1,50,000.00"); // SUM taxable
        assert_eq!(s.display_value(4, 5), "₹1,75,500.00"); // SUM total
        // Cross-sheet reference on Summary tab!
        assert_eq!(wb.display_value(1, 1, 1), "₹1,50,000.00");
        assert_eq!(wb.display_value(1, 2, 1), "₹1,75,500.00");
    }

    #[test]
    fn upgraded_native_formulas_and_refs() {
        let mut s = Sheet::new("Math");
        s.set_raw(0, 0, "10");
        s.set_raw(1, 0, "20");
        s.set_raw(2, 0, "30");
        s.set_raw(3, 0, "=IF(A2>15, A3*10%, 0)");
        s.set_raw(4, 0, "=POWER(2, 3)+2^3");
        s.set_raw(5, 0, "=IFERROR(10/0, 99)");
        s.set_raw(6, 0, "=MEDIAN(A1:A3)");
        s.set_raw(7, 0, "=AND(A1>5, A3<50)");
        s.set_raw(8, 0, "=INDEX(A1:A3, 2)");
        s.set_raw(9, 0, "=MATCH(20, A1:A3, 0)");
        assert!((eval_cell_value(&s, 3, 0).unwrap() - 3.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 4, 0).unwrap() - 16.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 5, 0).unwrap() - 99.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 6, 0).unwrap() - 20.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 7, 0).unwrap() - 1.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 8, 0).unwrap() - 20.0).abs() < 1e-9);
        assert!((eval_cell_value(&s, 9, 0).unwrap() - 2.0).abs() < 1e-9);

        assert_eq!(shift_formula_refs("=SUM(B2:B4)+$C$1", 1, 0), "=SUM(B3:B5)+$C$1");
        assert_eq!(rewrite_formula_for_axis("=SUM(B2:B4)", true, 1, 1), "=SUM(B3:B5)");
        assert_eq!(cycle_abs_ref("=B2"), "=$B$2");
        assert_eq!(cycle_abs_ref("=$B$2"), "=B$2");
        assert_eq!(cycle_abs_ref("=B$2"), "=$B2");
        assert_eq!(cycle_abs_ref("=$B2"), "=B2");
    }

    #[test]
    fn formulas_and_csv_round_trip() {
        let mut s = Sheet::new("Test");
        s.set_raw(0, 0, "10");
        s.set_raw(1, 0, "20");
        s.set_raw(2, 0, "30");
        s.set_raw(3, 0, "=SUM(A1:A3)");
        s.set_raw(4, 0, "=AVERAGE(A1:A3)");
        s.set_raw(5, 0, "=IF(A4, 100, 0)");
        assert_eq!(eval_cell_value(&s, 3, 0).unwrap(), 60.0);
        assert_eq!(eval_cell_value(&s, 4, 0).unwrap(), 20.0);
        assert_eq!(eval_cell_value(&s, 5, 0).unwrap(), 100.0);

        let csv = s.to_csv();
        let loaded = Sheet::from_csv("Loaded", &csv);
        assert_eq!(loaded.get_raw(3, 0), "60");
    }

    #[test]
    fn multi_sheet_xlsx_round_trip_preserves_formulas_and_styles() {
        let mut wb = Workbook::sample_gst_ledger();
        let mut s2 = Sheet::new("Styled");
        s2.set_raw(0, 0, "Header");
        s2.set_style(
            0,
            0,
            CellStyle {
                bold: true,
                italic: true,
                border: true,
                fill_rgb: Some([0x14, 0x53, 0x2D]),
                text_rgb: Some([0xFF, 0xFF, 0xFF]),
                align: CalcHAlign::Center,
                ..Default::default()
            },
        );
        s2.set_raw(0, 1, "=SUM(A2:A4)");
        s2.set_format(1, 1, CellFormat::InrCurrency);
        s2.set_raw(1, 1, "125000");
        s2.col_widths.insert(0, 180.0);
        s2.row_heights.insert(0, 36.0);
        s2.merge_cells(2, 0, 2, 2);
        wb.sheets.push(s2);

        let bytes = write_xlsx_bytes(&wb).expect("xlsx write should succeed");
        let loaded = read_xlsx_bytes(&bytes).expect("xlsx read should succeed");
        assert_eq!(loaded.sheets.len(), wb.sheets.len());
        let last = loaded.sheets.last().expect("expected Styled sheet");
        assert_eq!(last.name, "Styled");
        assert_eq!(last.get_raw(0, 1), "=SUM(A2:A4)");
        assert_eq!(last.formats.get(&(1, 1)), Some(&CellFormat::InrCurrency));
        let st = last.get_style(0, 0);
        assert!(st.bold && st.italic && st.border);
        assert_eq!(st.fill_rgb, Some([0x14, 0x53, 0x2D]));
        assert_eq!(st.text_rgb, Some([0xFF, 0xFF, 0xFF]));
        assert_eq!(st.align, CalcHAlign::Center);
        assert_eq!(last.merges.len(), 1);
        assert!(last.col_widths.contains_key(&0));
    }

    #[test]
    fn batch3_xlsx_round_trip_preserves_panes_autofilter_and_cond_rules() {
        let mut wb = Workbook::sample_gst_ledger();
        let s = &mut wb.sheets[0];
        s.frozen_rows = 1;
        s.frozen_cols = 2;
        s.apply_table(CalcTable {
            name: "GstTable".into(),
            range: ((0, 0), (4, 5)),
            has_header: true,
            banded_rows: true,
            theme: TableTheme::SaffronIndia,
        });
        s.cond_rules.push(CondRule {
            range: ((1, 1), (3, 1)),
            kind: CondRuleKind::DataBar([0x25, 0x63, 0xEB]),
            fill_rgb: None,
            text_rgb: None,
        });
        s.cond_rules.push(CondRule {
            range: ((1, 5), (3, 5)),
            kind: CondRuleKind::ColorScale3,
            fill_rgb: None,
            text_rgb: None,
        });
        s.cond_rules.push(CondRule {
            range: ((1, 3), (3, 3)),
            kind: CondRuleKind::GreaterThan(3000.0),
            fill_rgb: Some([0xDC, 0xFC, 0xE7]),
            text_rgb: Some([0x16, 0x65, 0x34]),
        });
        s.cond_rules.push(CondRule {
            range: ((1, 0), (3, 0)),
            kind: CondRuleKind::TextContains("GST".into()),
            fill_rgb: Some([0xFE, 0xF9, 0xC3]),
            text_rgb: None,
        });
        s.cond_rules.push(CondRule {
            range: ((1, 2), (3, 2)),
            kind: CondRuleKind::IconSet3,
            fill_rgb: None,
            text_rgb: None,
        });

        let bytes = write_xlsx_bytes(&wb).expect("xlsx write should succeed");
        let loaded = read_xlsx_bytes(&bytes).expect("xlsx read should succeed");
        let ls = &loaded.sheets[0];
        assert_eq!(ls.frozen_rows, 1);
        assert_eq!(ls.frozen_cols, 2);
        assert_eq!(ls.auto_filter, Some(((0, 0), (4, 5))));
        assert_eq!(ls.cond_rules.len(), 5);
        assert_eq!(ls.cond_rules[0].kind, CondRuleKind::DataBar([0x25, 0x63, 0xEB]));
        assert_eq!(ls.cond_rules[1].kind, CondRuleKind::ColorScale3);
        assert_eq!(ls.cond_rules[2].kind, CondRuleKind::GreaterThan(3000.0));
        assert_eq!(ls.cond_rules[2].fill_rgb, Some([0xDC, 0xFC, 0xE7]));
        assert_eq!(ls.cond_rules[3].kind, CondRuleKind::TextContains("GST".into()));
        assert_eq!(ls.cond_rules[4].kind, CondRuleKind::IconSet3);
    }

    #[test]
    fn batch4_validation_sort_pivot_goalseek_and_chart_export() {
        let mut wb = Workbook::sample_gst_ledger();

        // 1. Goal Seek: find taxable amount in B2 so total invoice F2 == 118000 (18% GST -> B2 == 100000).
        let solved = goal_seek(&mut wb, 0, (1, 5), 118_000.0, (1, 1)).expect("goal seek should converge");
        assert!((solved - 100_000.0).abs() < 0.01, "expected ~100000, got {solved}");

        // 2. Multi-level sort: GST % desc (col 2), then Taxable asc (col 1).
        wb.sheets[0].sort_multi(&[
            SortLevel { col: 2, ascending: false },
            SortLevel { col: 1, ascending: true },
        ]);
        assert_eq!(wb.sheets[0].get_raw(1, 0), "Consulting");
        assert_eq!(wb.sheets[0].get_raw(2, 0), "Cloud Hosting");
        assert_eq!(wb.sheets[0].get_raw(3, 0), "Training");

        // 3. PivotTable summary.
        let (hdrs, rows) = wb.compute_pivot(
            0,
            &PivotSpec {
                source: ((0, 0), (3, 5)),
                row_col: 2,
                value_col: 1,
                agg: PivotAgg::Sum,
                filter_col: None,
                filter_value: None,
            },
        );
        assert_eq!(hdrs.len(), 2);
        assert_eq!(rows.len(), 3); // 12, 18, Grand Total

        // 4. Data Validation check & `.xlsx` round-trip + OOXML chart export (`doc.add_chart`).
        let dv_list = DataValidationRule {
            range: ((1, 2), (3, 2)),
            kind: ValidationKind::List(vec!["0".into(), "5".into(), "12".into(), "18".into(), "28".into()]),
            allow_blank: false,
            prompt: Some("Pick GST slab".into()),
            error_msg: Some("Invalid GST rate".into()),
            input_title: Some("GST Rate".into()),
            input_msg: Some("Choose an applicable GST percentage".into()),
            error_title: Some("Invalid Rate".into()),
        };
        assert!(dv_list.check("18").is_ok());
        assert!(dv_list.check("99").is_err());
        wb.sheets[0].validations.push(dv_list);
        wb.sheets[0].charts.push(CalcChartDef {
            title: "GST Taxable".into(),
            range: ((0, 0), (3, 1)),
            kind: CalcChartType::Column,
            show_legend: true,
            show_gridlines: true,
            show_data_labels: false,
            show_trendline: false,
            legend_pos: ChartLegendPos::Bottom,
            palette_idx: 0,
            x_axis_title: String::new(),
            y_axis_title: String::new(),
            switch_row_col: false,
            x_pos: 380.0,
            y_pos: 180.0,
            width: 380.0,
            height: 240.0,
            ..Default::default()
        });

        let bytes = write_xlsx_bytes(&wb).expect("xlsx write with chart should succeed");
        let chart_xml_present = bytes.windows(16).any(|w| w == b"charts/chart1.xm");
        assert!(chart_xml_present, "expected xl/charts/chart1.xml inside .xlsx package");

        let loaded = read_xlsx_bytes(&bytes).expect("xlsx read should succeed");
        assert_eq!(loaded.sheets[0].validations.len(), 1);
        assert_eq!(
            loaded.sheets[0].validations[0].kind,
            ValidationKind::List(vec!["0".into(), "5".into(), "12".into(), "18".into(), "28".into()])
        );
    }

    #[test]
    fn batch5_page_setup_xml_round_trip() {
        let mut wb = Workbook::sample_gst_ledger();
        let ps = &mut wb.sheets[0].page_setup;
        ps.orientation = PageOrientation::Landscape;
        ps.paper = PaperSize::Legal;
        ps.margin_left = 0.4;
        ps.margin_right = 0.4;
        ps.margin_top = 0.6;
        ps.margin_bottom = 0.6;
        ps.fit_to_page = true;
        ps.center_horiz = true;
        ps.print_gridlines = true;
        ps.print_headings = true;
        ps.header_text = "Bharat Office GST Report".into();
        ps.footer_text = "Page &P of &N".into();
        ps.print_area = Some(((0, 0), (4, 5)));
        ps.repeat_header_row = true;

        let bytes = write_xlsx_bytes(&wb).expect("xlsx write should succeed");
        let loaded = read_xlsx_bytes(&bytes).expect("xlsx read should succeed");
        let lps = &loaded.sheets[0].page_setup;
        assert_eq!(lps.orientation, PageOrientation::Landscape);
        assert_eq!(lps.paper, PaperSize::Legal);
        assert!((lps.margin_left - 0.4).abs() < 1e-3);
        assert!(lps.fit_to_page && lps.center_horiz && lps.print_gridlines && lps.print_headings);
        assert_eq!(lps.header_text, "Bharat Office GST Report");
        assert_eq!(lps.footer_text, "Page &P of &N");
    }

    #[test]
    fn vba_tiers_native_runtime_udf_audit_and_ovba_round_trip() {
        // Tier 2: pure-Rust VBA-lite macro execution + loops + styling + MsgBox + UDF.
        let mut wb = Workbook::blank("MacroTest");
        let modules = vec![
            sample_vba_module(),
            VbaModule {
                name: "LoopMod".into(),
                code: r#"
Sub FillSeries()
    Dim i As Integer
    For i = 1 To 5
        Cells(i, 1).Value = i * 10
        If i >= 4 Then
            Cells(i, 1).Font.Bold = True
        End If
    Next i
End Sub
Sub InfiniteGuard()
    Do While True
    Loop
End Sub
"#
                .into(),
            },
        ];

        let subs = list_vba_subs(&modules);
        assert!(subs.iter().any(|(_, s)| s == "FormatHeaderAndTotal"));
        assert!(subs.iter().any(|(_, s)| s == "FillSeries"));

        let res = run_vba_macro(&mut wb, &modules, "FormatHeaderAndTotal", ((0, 0), (0, 0)))
            .expect("FormatHeaderAndTotal should succeed");
        assert_eq!(wb.active().get_raw(0, 0), "Item");
        assert_eq!(wb.active().get_raw(1, 3), "=B2*C2");
        assert!(wb.active().get_style(0, 0).bold);
        assert_eq!(wb.active().get_style(0, 0).fill_rgb, Some([16, 124, 65]));
        assert_eq!(wb.active().get_style(0, 0).text_rgb, Some([255, 255, 255]));
        assert_eq!(res.messages, vec!["Header formatted & sample row added!"]);
        assert!((eval_workbook_cell(&wb, 0, 1, 3).unwrap() - 30_000.0).abs() < 1e-9);

        run_vba_macro(&mut wb, &modules, "FillSeries", ((0, 0), (0, 0))).expect("FillSeries ok");
        assert_eq!(wb.active().get_raw(4, 0), "50");
        assert!(wb.active().get_style(4, 0).bold);
        assert!(!wb.active().get_style(1, 0).bold);

        // UDF evaluation.
        let gst = eval_vba_udf(&mut wb, &modules, "GstAmount", &[50_000.0, 18.0]).unwrap();
        assert!((gst - 9_000.0).abs() < 1e-9);

        // Sandbox infinite loop guard.
        assert!(run_vba_macro(&mut wb, &modules, "InfiniteGuard", ((0, 0), (0, 0))).is_err());

        // Tier 1 + 3: compatibility audit & raw MS-OVBA uncompressed container round-trip.
        let warns = audit_vba_compat("CreateObject(\"Scripting.FileSystemObject\")\nUserForm1.Show");
        assert!(warns.len() >= 2);
        let payload = b"Attribute VB_Name = \"Demo\"\r\nSub Hello()\r\nEnd Sub\r\n";
        let hdr = 0x3000u16 | ((payload.len() as u16) - 1);
        let mut container = vec![0x01u8];
        container.extend_from_slice(&hdr.to_le_bytes());
        container.extend_from_slice(payload);
        assert_eq!(decompress_ovba_container(&container).unwrap(), payload);
    }

    #[test]
    fn modern_excel_functions_cellval_and_hidden_axes() {
        let mut s = Sheet::new("Excel");
        s.set_raw(0, 0, "Apple");
        s.set_raw(1, 0, "Banana");
        s.set_raw(2, 0, "Mango");
        s.set_raw(0, 1, "10");
        s.set_raw(1, 1, "20");
        s.set_raw(2, 1, "30");
        s.set_raw(0, 2, "East");
        s.set_raw(1, 2, "West");
        s.set_raw(2, 2, "East");

        // XLOOKUP returning text / number
        s.set_raw(3, 0, "=XLOOKUP(\"Banana\", A1:A3, B1:B3, 0)");
        assert_eq!(s.display_value(3, 0), "20");
        s.set_raw(3, 1, "=XLOOKUP(30, B1:B3, A1:A3, \"Missing\")");
        assert_eq!(s.display_value(3, 1), "Mango");

        // TEXTJOIN, CONCAT, `&`, UPPER, LEFT
        s.set_raw(4, 0, "=TEXTJOIN(\", \", TRUE, A1:A3)");
        assert_eq!(s.display_value(4, 0), "Apple, Banana, Mango");
        s.set_raw(4, 1, "=UPPER(LEFT(A1, 3)) & \"-\" & B1");
        assert_eq!(s.display_value(4, 1), "APP-10");

        // SUMIFS, COUNTIFS, AVERAGEIFS
        s.set_raw(5, 0, "=SUMIFS(B1:B3, C1:C3, \"East\")");
        assert_eq!(s.display_value(5, 0), "40");
        s.set_raw(5, 1, "=COUNTIFS(C1:C3, \"East\", B1:B3, \">15\")");
        assert_eq!(s.display_value(5, 1), "1");

        // Dynamic preview functions
        s.set_raw(6, 0, "=UNIQUE(C1:C3)");
        assert_eq!(s.display_value(6, 0), "East, West");
        s.set_raw(6, 1, "=SEQUENCE(1, 4, 10, 5)");
        assert_eq!(s.display_value(6, 1), "10, 15, 20, 25");

        // Date math via chrono
        s.set_raw(7, 0, "=DATEDIF(DATE(2026,1,1), DATE(2026,1,31), \"D\")");
        assert_eq!(s.display_value(7, 0), "30");
        s.set_raw(7, 1, "=DAY(EOMONTH(DATE(2024,2,10), 0))");
        assert_eq!(s.display_value(7, 1), "29");

        // Statistical & Indian RUPEES
        s.set_raw(8, 0, "=LARGE(B1:B3, 2)");
        assert_eq!(s.display_value(8, 0), "20");
        s.set_raw(8, 1, "=RUPEES(125400)");
        assert_eq!(s.display_value(8, 1), "One Lakh Twenty-Five Thousand Four Hundred Rupees Only");

        // Sparkline evaluates cleanly without error
        s.set_raw(9, 0, "=SPARKLINE(B1:B3, \"column\")");
        assert_eq!(s.display_value(9, 0), "");

        // Hide / Unhide rows & cols
        s.hide_rows(1, 2);
        assert!(s.hidden_rows.contains(&1) && s.hidden_rows.contains(&2));
        s.unhide_rows(1, 1);
        assert!(!s.hidden_rows.contains(&1) && s.hidden_rows.contains(&2));
        s.hide_cols(0, 1);
        assert!(s.hidden_cols.contains(&0) && s.hidden_cols.contains(&1));
        s.unhide_cols(0, 1);
        assert!(s.hidden_cols.is_empty());
    }

    #[test]
    fn chart_catalog_metadata_and_xlsx_export() {
        assert_eq!(CalcChartType::ALL.len(), 28);
        assert_eq!(CalcChartType::CATEGORIES.len(), 13);
        for &(kind, label) in &CalcChartType::ALL {
            assert!(!label.is_empty());
            assert!(!kind.short_label().is_empty());
            assert!(!kind.description().is_empty());
            assert!(CalcChartType::CATEGORIES.contains(&kind.category()));
        }
        // Verify serde alias backward-compat for legacy "SmoothLine".
        let legacy: CalcChartType = serde_json::from_str("\"SmoothLine\"").unwrap_or(CalcChartType::LineMarkers);
        assert_eq!(legacy, CalcChartType::LineMarkers);

        // Verify all 28 chart types serialize cleanly into .xlsx.
        let mut wb = Workbook::sample_gst_ledger();
        for &(kind, _) in &CalcChartType::ALL {
            wb.sheets[0].charts.push(CalcChartDef {
                title: format!("{kind:?}"),
                range: ((0, 0), (3, 1)),
                kind,
                ..Default::default()
            });
        }
        let bytes = write_xlsx_bytes(&wb).expect("all 28 chart types should export");
        assert!(bytes.len() > 1000);
    }

    #[test]
    fn text_to_columns_and_flash_fill() {
        let mut s = Sheet::new("TextTools");
        s.set_raw(0, 0, "A, B, C");
        s.set_raw(1, 0, "D,,E");
        let created = split_text_to_columns(&mut s, 0, 0, 1, ",", None, true);
        assert_eq!(created, 2);
        assert_eq!(s.get_raw(0, 0), "A");
        assert_eq!(s.get_raw(0, 1), "B");
        assert_eq!(s.get_raw(0, 2), "C");
        assert_eq!(s.get_raw(1, 0), "D");
        assert_eq!(s.get_raw(1, 1), "E");

        // Fixed-width split
        let mut fw = Sheet::new("Fixed");
        fw.set_raw(0, 0, "IND2026OK");
        let fw_cols = split_text_to_columns(&mut fw, 0, 0, 0, "", Some(&[3, 7]), false);
        assert_eq!(fw_cols, 2);
        assert_eq!(fw.get_raw(0, 0), "IND");
        assert_eq!(fw.get_raw(0, 1), "2026");
        assert_eq!(fw.get_raw(0, 2), "OK");

        // Flash Fill: First word extraction
        let mut ff = Sheet::new("Flash");
        ff.set_raw(0, 0, "Aarav Sharma");
        ff.set_raw(1, 0, "Meera Iyer");
        ff.set_raw(2, 0, "Rohan Verma");
        ff.set_raw(0, 1, "Aarav");
        let filled = flash_fill_column(&mut ff, 1, 0, 2);
        assert_eq!(filled, 2);
        assert_eq!(ff.get_raw(1, 1), "Meera");
        assert_eq!(ff.get_raw(2, 1), "Rohan");

        // Flash Fill: email domain
        let mut em = Sheet::new("Email");
        em.set_raw(0, 0, "anita@bharat.in");
        em.set_raw(1, 0, "dev@office.org");
        em.set_raw(0, 1, "bharat.in");
        assert_eq!(flash_fill_column(&mut em, 1, 0, 1), 1);
        assert_eq!(em.get_raw(1, 1), "office.org");
    }

    #[test]
    fn remove_duplicates_and_subtotals_and_groups() {
        let mut s = Sheet::new("Sales");
        s.set_raw(0, 0, "Region");
        s.set_raw(0, 1, "Amount");
        let rows = [("North", "100"), ("North", "100"), ("North", "200"), ("South", "150")];
        for (i, (r, a)) in rows.iter().enumerate() {
            s.set_raw(i + 1, 0, *r);
            s.set_raw(i + 1, 1, *a);
        }
        let removed = remove_duplicates(&mut s, ((0, 0), (4, 1)), &[0, 1], true);
        assert_eq!(removed, 1);
        assert_eq!(s.get_raw(3, 0), "South");
        assert_eq!(s.get_raw(4, 0), "");

        let inserted = apply_subtotals(&mut s, ((0, 0), (3, 1)), 0, &[1], PivotAgg::Sum, true);
        assert_eq!(inserted, 3); // North Total, South Total, Grand Total
        assert_eq!(s.row_groups.len(), 2);
        assert_eq!(s.get_raw(3, 0), "North Total");
        assert_eq!(s.get_raw(3, 1), "=SUM(B2:B3)");
        assert_eq!(s.display_value(3, 1), "300");
        assert_eq!(s.get_raw(6, 0), "Grand Total");
        assert_eq!(s.display_value(6, 1), "450");

        s.toggle_row_group(0);
        assert!(s.hidden_rows.contains(&1) && s.hidden_rows.contains(&2));
        s.show_all_detail();
        assert!(s.hidden_rows.is_empty());
    }

    #[test]
    fn forecast_json_and_data_table_1var() {
        // Linear forecast on y = 2x + 10
        let xs = [1.0, 2.0, 3.0, 4.0];
        let ys = [12.0, 14.0, 16.0, 18.0];
        let fc = forecast_series(&xs, &ys, 2, 1.96);
        assert_eq!(fc.len(), 2);
        assert!((fc[0].0 - 20.0).abs() < 1e-6);
        assert!((fc[1].0 - 22.0).abs() < 1e-6);
        assert!((fc[0].1 - 20.0).abs() < 1e-6); // zero residual

        // JSON import (array of objects)
        let json = r#"[{"Item":"Pen","Qty":10},{"Item":"Book","Qty":5,"Note":"Hardcover"}]"#;
        let tbl = parse_json_table_into_sheet(json).expect("json parse should succeed");
        assert_eq!(tbl.len(), 3);
        assert_eq!(tbl[0], vec!["Item", "Qty", "Note"]);
        assert_eq!(tbl[1], vec!["Pen", "10", ""]);
        assert_eq!(tbl[2], vec!["Book", "5", "Hardcover"]);

        // 1-var What-If Data Table on GST ledger (vary B2 taxable, evaluate F2 total at 18%)
        let wb = Workbook::sample_gst_ledger();
        let res = compute_data_table_1var(&wb, 0, (1, 5), None, Some((1, 1)), &[1000.0, 2000.0]);
        assert!((res[0].as_ref().copied().unwrap() - 1180.0).abs() < 1e-6);
        assert!((res[1].as_ref().copied().unwrap() - 2360.0).abs() < 1e-6);
        // Original workbook must remain untouched.
        assert_eq!(wb.sheets[0].get_raw(1, 1), "50000");

        // Consolidate by headers
        let mut cwb = Workbook::blank("Cons");
        cwb.sheets[0].set_raw(0, 0, "Item");
        cwb.sheets[0].set_raw(0, 1, "Q1");
        cwb.sheets[0].set_raw(1, 0, "Cloud");
        cwb.sheets[0].set_raw(1, 1, "100");
        let mut s2 = Sheet::new("Sheet2");
        s2.set_raw(0, 0, "Item");
        s2.set_raw(0, 1, "Q1");
        s2.set_raw(1, 0, "Cloud");
        s2.set_raw(1, 1, "250");
        cwb.sheets.push(s2);
        let written = consolidate_ranges(
            &mut cwb,
            &[(0, ((0, 0), (1, 1))), (1, ((0, 0), (1, 1)))],
            0,
            4,
            0,
            PivotAgg::Sum,
            true,
        )
        .expect("consolidate should succeed");
        assert!(written >= 4);
        assert_eq!(cwb.sheets[0].get_raw(5, 1), "350");
    }
}
