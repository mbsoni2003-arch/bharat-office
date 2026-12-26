//! Batch 5 **Page Setup Dialog** & **Live Print Preview** for **Bharat Calc**.
//!
//! All settings live directly on `Sheet::page_setup` and round-trip into OOXML
//! `<pageSetup>`, `<pageMargins>`, `<printOptions>`, `<headerFooter>`, and
//! `_xlnm.Print_Area` / `_xlnm.Print_Titles` so both Excel and LibreOffice PDF
//! export produce identical printed output.

use bharat_calc::{
    PageOrientation, PaperSize, Workbook, col_label, eval_workbook_cell,
};
use bharat_design::Palette;
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};

#[derive(Clone, Debug, Default)]
pub struct PrintUiState {
    pub page_setup_open: bool,
    pub preview_open: bool,
}

fn current_date_dd_mm_yyyy() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 19_800; // +05:30 IST
    let days = secs.div_euclid(86_400);
    // Howard Hinnant `civil_from_days` algorithm (exact Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (y + if m <= 2 { 1 } else { 0 }) as i32;
    format!("{d:02}/{m:02}/{y:04}")
}

fn expand_hf(text: &str, sheet_name: &str) -> String {
    let today = current_date_dd_mm_yyyy();
    text.replace("&P", "1")
        .replace("&N", "1")
        .replace("&F", sheet_name)
        .replace("&D", &today)
}

/// Modal **Page Setup** dialog editing `wb.sheets[si].page_setup`.
pub fn show_page_setup_dialog(
    ctx: &egui::Context,
    pal: &Palette,
    ui_state: &mut PrintUiState,
    wb: &mut Workbook,
    si: usize,
    sel_range: ((usize, usize), (usize, usize)),
) -> Option<String> {
    let mut msg = None;
    let mut open = ui_state.page_setup_open;
    let mut open_preview = false;
    let ps = &mut wb.sheets[si].page_setup;

    egui::Window::new("Page Setup & Print Options")
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(400.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Orientation:");
                ui.radio_value(&mut ps.orientation, PageOrientation::Portrait, "Portrait");
                ui.radio_value(&mut ps.orientation, PageOrientation::Landscape, "Landscape");
            });
            ui.horizontal(|ui| {
                ui.label("Paper Size:");
                egui::ComboBox::from_id_salt("bo-calc-paper")
                    .selected_text(ps.paper.label())
                    .show_ui(ui, |ui| {
                        for p in [PaperSize::A4, PaperSize::Letter, PaperSize::Legal] {
                            ui.selectable_value(&mut ps.paper, p, p.label());
                        }
                    });
            });

            ui.separator();
            ui.label(egui::RichText::new("Margins (inches)").strong());
            ui.horizontal(|ui| {
                if ui.small_button("Normal").clicked() {
                    ps.margin_top = 0.75; ps.margin_bottom = 0.75; ps.margin_left = 0.5; ps.margin_right = 0.5;
                }
                if ui.small_button("Narrow").clicked() {
                    ps.margin_top = 0.35; ps.margin_bottom = 0.35; ps.margin_left = 0.25; ps.margin_right = 0.25;
                }
                if ui.small_button("Wide").clicked() {
                    ps.margin_top = 1.0; ps.margin_bottom = 1.0; ps.margin_left = 1.0; ps.margin_right = 1.0;
                }
            });
            ui.horizontal(|ui| {
                ui.label("Top"); ui.add(egui::DragValue::new(&mut ps.margin_top).range(0.1..=2.5).speed(0.05));
                ui.label("Bottom"); ui.add(egui::DragValue::new(&mut ps.margin_bottom).range(0.1..=2.5).speed(0.05));
                ui.label("Left"); ui.add(egui::DragValue::new(&mut ps.margin_left).range(0.1..=2.5).speed(0.05));
                ui.label("Right"); ui.add(egui::DragValue::new(&mut ps.margin_right).range(0.1..=2.5).speed(0.05));
            });

            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut ps.fit_to_page, "Fit to 1 page");
                ui.checkbox(&mut ps.center_horiz, "Center horizontally");
                ui.checkbox(&mut ps.center_vert, "Center vertically");
                ui.checkbox(&mut ps.print_gridlines, "Print gridlines");
                ui.checkbox(&mut ps.print_headings, "Print A/1 headings");
                ui.checkbox(&mut ps.repeat_header_row, "Repeat row 1 on every page");
            });

            ui.horizontal(|ui| {
                let area_txt = match ps.print_area {
                    Some(((r0, c0), (r1, c1))) => format!("{}{}:{}{}", col_label(c0), r0 + 1, col_label(c1), r1 + 1),
                    None => "Entire sheet".into(),
                };
                ui.label(egui::RichText::new(format!("Print Area: {area_txt}")).color(pal.ink_muted));
                if ui.small_button("Set to Selection").clicked() {
                    ps.print_area = Some(sel_range);
                    msg = Some("Print Area updated to selection".into());
                }
                if ps.print_area.is_some() && ui.small_button("Clear").clicked() {
                    ps.print_area = None;
                    msg = Some("Print Area cleared".into());
                }
            });

            ui.separator();
            ui.label(egui::RichText::new("Header & Footer  (codes: &P page, &N total, &D date, &F sheet)").strong().size(10.8));
            ui.horizontal(|ui| {
                ui.label("Header:");
                ui.add(egui::TextEdit::singleline(&mut ps.header_text).hint_text("e.g. Bharat Office — GST Report").desired_width(260.0));
            });
            ui.horizontal(|ui| {
                ui.label("Footer:");
                ui.add(egui::TextEdit::singleline(&mut ps.footer_text).hint_text("e.g. Page &P of &N  •  &D").desired_width(260.0));
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Live Print Preview…").clicked() {
                    open_preview = true;
                }
            });
        });

    ui_state.page_setup_open = open && !open_preview;
    if open_preview {
        ui_state.preview_open = true;
    }
    msg
}

/// Live **Print Preview** modal rendering a scaled paper sheet with margins, header/footer,
/// optional gridlines/headings, and a one-click **Export PDF** button.
/// Returns `true` if user clicked **Export PDF**.
pub fn show_print_preview(
    ctx: &egui::Context,
    pal: &Palette,
    ui_state: &mut PrintUiState,
    wb: &Workbook,
    si: usize,
) -> bool {
    let mut export_pdf = false;
    let mut open = ui_state.preview_open;
    let mut close_req = false;
    let sheet = &wb.sheets[si];
    let ps = &sheet.page_setup;

    let (pw, ph) = match ps.orientation {
        PageOrientation::Portrait => ps.paper.inches(),
        PageOrientation::Landscape => {
            let (w, h) = ps.paper.inches();
            (h, w)
        }
    };

    egui::Window::new(format!("Print Preview — {}  ({})", sheet.name, ps.paper.label()))
        .open(&mut open)
        .resizable(true)
        .default_width(680.0)
        .default_height(560.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let orient_lbl = match ps.orientation {
                    PageOrientation::Portrait => "Portrait",
                    PageOrientation::Landscape => "Landscape",
                };
                ui.label(egui::RichText::new(format!("{orient_lbl}  •  {}  •  {}", ps.paper.label(), if ps.fit_to_page { "Fit to 1 page" } else { "Actual size" })).color(pal.ink_muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        close_req = true;
                    }
                    if ui.button("Export PDF (LibreOffice)").clicked() {
                        export_pdf = true;
                    }
                    if ui.small_button("Page Setup…").clicked() {
                        ui_state.page_setup_open = true;
                        close_req = true;
                    }
                });
            });
            ui.separator();

            let ((r0, c0), (r1, c1)) = ps.print_area.unwrap_or_else(|| {
                let mr = sheet.cells.keys().map(|(r, _)| *r).max().unwrap_or(0);
                let mc = sheet.cells.keys().map(|(_, c)| *c).max().unwrap_or(0);
                ((0, 0), (mr, mc))
            });
            let raw_rows = r0.max(r1) - r0.min(r1) + 1;
            let raw_cols = c0.max(c1) - c0.min(c1) + 1;
            if raw_rows > 41 || raw_cols > 13 {
                egui::Frame::NONE
                    .fill(if pal.is_dark { Color32::from_rgb(0x45, 0x1A, 0x03) } else { Color32::from_rgb(0xFE, 0xF3, 0xC7) })
                    .stroke(Stroke::new(0.8, Color32::from_rgb(0xD9, 0x77, 0x06)))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "Preview truncated to first 41 rows × 13 cols (sheet print area: {raw_rows} × {raw_cols}). Export PDF prints the full area."
                            ))
                            .size(10.6)
                            .color(if pal.is_dark { Color32::from_rgb(0xFD, 0xE6, 0x8A) } else { Color32::from_rgb(0x92, 0x40, 0x0E) }),
                        );
                    });
                ui.add_space(4.0);
            }

            let avail = ui.available_size() - Vec2::new(8.0, 8.0);
            let scale = (avail.x / pw).min(avail.y / ph).max(24.0);
            let paper_size = Vec2::new(pw * scale, ph * scale);
            let canvas_size = avail.max(paper_size + Vec2::splat(16.0));

            egui::ScrollArea::both()
                .id_salt("bo-calc-print-preview-scroll")
                .show(ui, |ui| {
            let (canvas, _) = ui.allocate_exact_size(canvas_size, egui::Sense::hover());
            let p = ui.painter().with_clip_rect(canvas);
            p.rect_filled(canvas, CornerRadius::same(4), pal.card_alt);

            let paper_rect = Rect::from_center_size(canvas.center(), paper_size);
            // Soft page shadow + crisp white paper sheet.
            p.rect_filled(paper_rect.translate(Vec2::new(4.0, 5.0)), CornerRadius::same(2), Color32::from_rgba_unmultiplied(0, 0, 0, 65));
            p.rect_filled(paper_rect, CornerRadius::same(2), Color32::WHITE);
            p.rect_stroke(paper_rect, CornerRadius::same(2), Stroke::new(1.0, Color32::from_gray(180)), StrokeKind::Inside);

            let ml = ps.margin_left * scale;
            let mr = ps.margin_right * scale;
            let mt = ps.margin_top * scale;
            let mb = ps.margin_bottom * scale;
            let content = Rect::from_min_max(
                paper_rect.min + Vec2::new(ml, mt),
                paper_rect.max - Vec2::new(mr, mb),
            );
            p.rect_stroke(content, CornerRadius::ZERO, Stroke::new(0.6, Color32::from_rgb(0x93, 0xC5, 0xFD)), StrokeKind::Inside);

            // Header & Footer text with code expansion.
            if !ps.header_text.is_empty() {
                let h = expand_hf(&ps.header_text, &sheet.name);
                p.text(Pos2::new(content.center().x, paper_rect.min.y + mt * 0.5), Align2::CENTER_CENTER, h, FontId::proportional(9.5), Color32::from_gray(80));
            }
            if !ps.footer_text.is_empty() {
                let f = expand_hf(&ps.footer_text, &sheet.name);
                p.text(Pos2::new(content.center().x, paper_rect.max.y - mb * 0.5), Align2::CENTER_CENTER, f, FontId::proportional(9.0), Color32::from_gray(95));
            }

            let (rlo, rhi) = (r0.min(r1), r0.max(r1).min(r0.min(r1) + 40));
            let (clo, chi) = (c0.min(c1), c0.max(c1).min(c0.min(c1) + 12));
            let nrows = (rhi - rlo + 1) + usize::from(ps.print_headings);
            let ncols = (chi - clo + 1) + usize::from(ps.print_headings);
            let cw = (content.width() / ncols.max(1) as f32).min(115.0);
            let ch = (content.height() / nrows.max(1) as f32).min(20.0);

            let table_w = cw * ncols as f32;
            let table_h = ch * nrows as f32;
            let origin = Pos2::new(
                if ps.center_horiz { content.min.x + (content.width() - table_w).max(0.0) * 0.5 } else { content.min.x },
                if ps.center_vert { content.min.y + (content.height() - table_h).max(0.0) * 0.5 } else { content.min.y },
            );

            let cp = p.with_clip_rect(content);
            let grid_stroke = if ps.print_gridlines { Stroke::new(0.5, Color32::from_gray(195)) } else { Stroke::NONE };
            let r_off = usize::from(ps.print_headings);
            let c_off = usize::from(ps.print_headings);

            if ps.print_headings {
                for c in clo..=chi {
                    let hr = Rect::from_min_size(origin + Vec2::new((c - clo + c_off) as f32 * cw, 0.0), Vec2::new(cw, ch));
                    cp.rect_filled(hr, CornerRadius::ZERO, Color32::from_gray(236));
                    cp.rect_stroke(hr, CornerRadius::ZERO, Stroke::new(0.5, Color32::from_gray(170)), StrokeKind::Inside);
                    cp.text(hr.center(), Align2::CENTER_CENTER, col_label(c), FontId::proportional(7.5), Color32::from_gray(60));
                }
            }
            for r in rlo..=rhi {
                if ps.print_headings {
                    let rr = Rect::from_min_size(origin + Vec2::new(0.0, (r - rlo + r_off) as f32 * ch), Vec2::new(cw, ch));
                    cp.rect_filled(rr, CornerRadius::ZERO, Color32::from_gray(236));
                    cp.rect_stroke(rr, CornerRadius::ZERO, Stroke::new(0.5, Color32::from_gray(170)), StrokeKind::Inside);
                    cp.text(rr.center(), Align2::CENTER_CENTER, (r + 1).to_string(), FontId::proportional(7.5), Color32::from_gray(60));
                }
                for c in clo..=chi {
                    let cell_r = Rect::from_min_size(origin + Vec2::new((c - clo + c_off) as f32 * cw, (r - rlo + r_off) as f32 * ch), Vec2::new(cw, ch));
                    let st = sheet.get_style(r, c);
                    if let Some(rgb) = st.fill_rgb {
                        cp.rect_filled(cell_r, CornerRadius::ZERO, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                    }
                    let bs = if st.border { Stroke::new(0.7, Color32::from_gray(90)) } else { grid_stroke };
                    cp.rect_stroke(cell_r, CornerRadius::ZERO, bs, StrokeKind::Inside);
                    let text = wb.display_value(si, r, c);
                    if !text.is_empty() {
                        let is_num = r > 0 && eval_workbook_cell(wb, si, r, c).is_ok();
                        let tcol = st.text_rgb.map_or(Color32::from_gray(28), |rgb| Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        let fsz = (ch * 0.48).clamp(6.0, 9.0);
                        let (tx, a2) = if is_num { (cell_r.max.x - 3.0, Align2::RIGHT_CENTER) } else { (cell_r.min.x + 3.0, Align2::LEFT_CENTER) };
                        cp.with_clip_rect(cell_r.shrink(0.5)).text(Pos2::new(tx, cell_r.center().y), a2, text, FontId::proportional(fsz), tcol);
                    }
                }
            }
            });
        });

    ui_state.preview_open = open && !close_req && !export_pdf;
    export_pdf
}
