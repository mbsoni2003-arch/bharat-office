//! Crisp miniature A4 paper preview thumbnails for the Backstage template gallery.
//!
//! Each template gets a distinct, recognizable miniature layout drawn with `egui::Painter`
//! so users can visually glimpse the format (tables, letterheads, stamp blocks, 2-column CVs,
//! Tri-colour govt headers, etc.) just like Microsoft Word's template gallery.

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, Vec2};

const PAPER_BG: Color32 = Color32::from_rgb(252, 252, 253);
const PAPER_INK: Color32 = Color32::from_rgb(42, 48, 60);
const LINE_DARK: Color32 = Color32::from_rgb(100, 110, 128);
const LINE_MED: Color32 = Color32::from_rgb(168, 176, 190);
const LINE_LIGHT: Color32 = Color32::from_rgb(206, 212, 222);
const GRID_LINE: Color32 = Color32::from_rgb(186, 194, 206);
const SAFFRON: Color32 = Color32::from_rgb(235, 122, 28);
const NAVY: Color32 = Color32::from_rgb(22, 50, 110);
const GREEN: Color32 = Color32::from_rgb(19, 136, 8);
const CRIMSON: Color32 = Color32::from_rgb(165, 36, 48);
const BLUE: Color32 = Color32::from_rgb(36, 98, 188);
const AMBER_SOFT: Color32 = Color32::from_rgb(252, 236, 206);
const GREEN_SOFT: Color32 = Color32::from_rgb(226, 244, 226);
const BLUE_SOFT: Color32 = Color32::from_rgb(226, 236, 252);
const CRIMSON_SOFT: Color32 = Color32::from_rgb(250, 228, 230);
const GRAY_SOFT: Color32 = Color32::from_rgb(238, 241, 246);

/// Draw a miniature A4 document preview inside `sheet` (white paper + soft border/shadow).
pub(crate) fn draw_template_preview(painter: &Painter, sheet: Rect, id: &str, hovered: bool) {
    // Subtle drop shadow under the miniature paper sheet.
    let shadow_rect = sheet.translate(Vec2::new(0.0, 2.0));
    painter.rect_filled(shadow_rect, CornerRadius::same(4), Color32::from_black_alpha(if hovered { 68 } else { 42 }));

    // Pure white A4 sheet background + crisp border.
    painter.rect_filled(sheet, CornerRadius::same(3), PAPER_BG);
    painter.rect_stroke(
        sheet,
        CornerRadius::same(3),
        Stroke::new(if hovered { 1.2 } else { 0.8 }, if hovered { Color32::from_rgb(130, 165, 220) } else { Color32::from_rgb(195, 202, 214) }),
        egui::StrokeKind::Inside,
    );

    let pad = 10.0;
    let inner = Rect::from_min_max(
        sheet.min + Vec2::new(pad, pad),
        sheet.max - Vec2::new(pad, pad),
    );

    match id {
        "blank" => draw_blank(painter, inner),
        "govt_om" => draw_govt_om(painter, sheet, inner),
        "rti" => draw_rti(painter, sheet, inner),
        "gst_invoice" => draw_gst_invoice(painter, sheet, inner),
        "salary_slip" => draw_salary_slip(painter, sheet, inner),
        "board_res" => draw_board_res(painter, inner),
        "affidavit" => draw_affidavit(painter, sheet, inner),
        "legal_notice" => draw_legal_notice(painter, sheet, inner),
        "cbse_paper" => draw_cbse_paper(painter, inner),
        "resume_in" => draw_resume(painter, sheet),
        "letter_in" => draw_formal_letter(painter, sheet, inner),
        "tender" => draw_tender(painter, sheet, inner),
        _ => draw_blank(painter, inner),
    }
}

fn bar(p: &Painter, x: f32, y: f32, w: f32, h: f32, color: Color32) {
    p.rect_filled(
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w.max(1.0), h.max(1.0))),
        CornerRadius::same(1),
        color,
    );
}

fn lines(p: &Painter, x: f32, y: f32, widths: &[f32], max_w: f32, h: f32, gap: f32, color: Color32) -> f32 {
    let mut cy = y;
    for frac in widths {
        bar(p, x, cy, max_w * frac, h, color);
        cy += h + gap;
    }
    cy
}

fn mini_table(p: &Painter, rect: Rect, rows: usize, cols: usize, header_bg: Color32, zebra_bg: Color32) {
    let row_h = rect.height() / rows as f32;
    let col_w = rect.width() / cols as f32;
    // Header fill.
    p.rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(rect.width(), row_h)),
        CornerRadius::ZERO,
        header_bg,
    );
    // Alternating row fills.
    for r in 1..rows {
        if r % 2 == 0 {
            let rr = Rect::from_min_size(
                Pos2::new(rect.min.x, rect.min.y + r as f32 * row_h),
                Vec2::new(rect.width(), row_h),
            );
            p.rect_filled(rr, CornerRadius::ZERO, zebra_bg);
        }
    }
    // Cell text dashes.
    for r in 0..rows {
        for c in 0..cols {
            let cx = rect.min.x + c as f32 * col_w + 3.0;
            let cy = rect.min.y + r as f32 * row_h + row_h * 0.42;
            let cw = (col_w - 6.0) * if c == 0 { 0.85 } else { 0.62 };
            let col = if r == 0 { Color32::WHITE } else { LINE_MED };
            bar(p, cx, cy, cw, 2.0, col);
        }
    }
    // Grid lines.
    p.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(0.7, GRID_LINE), egui::StrokeKind::Inside);
    for r in 1..rows {
        let y = rect.min.y + r as f32 * row_h;
        p.line_segment([Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)], Stroke::new(0.5, GRID_LINE));
    }
    for c in 1..cols {
        let x = rect.min.x + c as f32 * col_w;
        p.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)], Stroke::new(0.5, GRID_LINE));
    }
}

fn tricolour_band(p: &Painter, sheet: Rect, h: f32) {
    let w3 = sheet.width() / 3.0;
    bar(p, sheet.min.x, sheet.min.y, w3, h, SAFFRON);
    bar(p, sheet.min.x + w3, sheet.min.y, w3, h, Color32::from_rgb(240, 242, 246));
    bar(p, sheet.min.x + w3 * 2.0, sheet.min.y, w3 + 1.0, h, GREEN);
}

fn draw_blank(p: &Painter, inner: Rect) {
    // Subtle page margin crop marks.
    let len = 7.0;
    let st = Stroke::new(0.8, LINE_LIGHT);
    let (l, t, r, b) = (inner.min.x, inner.min.y, inner.max.x, inner.max.y);
    p.line_segment([Pos2::new(l, t), Pos2::new(l + len, t)], st);
    p.line_segment([Pos2::new(l, t), Pos2::new(l, t + len)], st);
    p.line_segment([Pos2::new(r - len, t), Pos2::new(r, t)], st);
    p.line_segment([Pos2::new(r, t), Pos2::new(r, t + len)], st);
    p.line_segment([Pos2::new(l, b - len), Pos2::new(l, b)], st);
    p.line_segment([Pos2::new(l, b), Pos2::new(l + len, b)], st);
    p.line_segment([Pos2::new(r - len, b), Pos2::new(r, b)], st);
    p.line_segment([Pos2::new(r, b - len), Pos2::new(r, b)], st);
    // Faint cursor line.
    bar(p, l + 4.0, t + 10.0, 1.4, 11.0, BLUE);
}

fn draw_govt_om(p: &Painter, sheet: Rect, inner: Rect) {
    tricolour_band(p, sheet, 3.5);
    let cx = inner.center().x;
    let mut y = inner.min.y + 4.0;
    // Ashoka emblem circle.
    p.circle_stroke(Pos2::new(cx, y + 6.0), 6.0, Stroke::new(1.0, NAVY));
    p.circle_filled(Pos2::new(cx, y + 6.0), 1.6, NAVY);
    y += 16.0;
    p.text(Pos2::new(cx, y + 3.0), Align2::CENTER_CENTER, "OFFICE MEMORANDUM", FontId::proportional(5.6), NAVY);
    y += 10.0;
    bar(p, inner.min.x, y, inner.width(), 1.0, NAVY);
    y += 6.0;
    // F.No. & Date split.
    bar(p, inner.min.x, y, inner.width() * 0.42, 2.5, LINE_DARK);
    bar(p, inner.max.x - inner.width() * 0.28, y, inner.width() * 0.28, 2.5, LINE_MED);
    y += 10.0;
    // Subject highlight bar.
    bar(p, inner.min.x, y, inner.width(), 10.0, BLUE_SOFT);
    bar(p, inner.min.x + 3.0, y + 3.8, inner.width() * 0.78, 2.4, NAVY);
    y += 16.0;
    y = lines(p, inner.min.x, y, &[0.96, 0.92, 0.88, 0.56], inner.width(), 2.2, 4.0, LINE_MED);
    y += 6.0;
    y = lines(p, inner.min.x + 6.0, y, &[0.86, 0.82, 0.78], inner.width() - 6.0, 2.2, 4.5, LINE_MED);
    // Signature block bottom-right.
    let sy = (inner.max.y - 18.0).max(y + 10.0);
    bar(p, inner.max.x - 42.0, sy, 42.0, 1.8, PAPER_INK);
    bar(p, inner.max.x - 36.0, sy + 5.0, 36.0, 2.0, LINE_DARK);
    bar(p, inner.max.x - 30.0, sy + 10.0, 30.0, 1.8, LINE_MED);
}

fn draw_rti(p: &Painter, sheet: Rect, inner: Rect) {
    tricolour_band(p, sheet, 3.0);
    let mut y = inner.min.y + 4.0;
    bar(p, inner.min.x, y, inner.width(), 14.0, AMBER_SOFT);
    p.text(Pos2::new(inner.center().x, y + 7.0), Align2::CENTER_CENTER, "RTI APPLICATION", FontId::proportional(6.0), SAFFRON);
    y += 20.0;
    // To: PIO box.
    let to_rect = Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(inner.width() * 0.65, 22.0));
    p.rect_filled(to_rect, CornerRadius::same(2), GRAY_SOFT);
    lines(p, to_rect.min.x + 4.0, to_rect.min.y + 4.0, &[0.65, 0.9, 0.7], to_rect.width() - 8.0, 2.0, 3.5, LINE_DARK);
    y += 29.0;
    // Numbered query rows.
    for i in 1..=3 {
        p.circle_filled(Pos2::new(inner.min.x + 4.0, y + 2.5), 3.0, SAFFRON);
        p.text(Pos2::new(inner.min.x + 4.0, y + 2.5), Align2::CENTER_CENTER, &i.to_string(), FontId::proportional(4.2), Color32::WHITE);
        lines(p, inner.min.x + 11.0, y, &[0.92, 0.68], inner.width() - 11.0, 2.1, 3.5, LINE_MED);
        y += 16.0;
    }
    // Fee ₹10 badge.
    let fee = Rect::from_min_size(Pos2::new(inner.min.x, y + 4.0), Vec2::new(42.0, 11.0));
    p.rect_filled(fee, CornerRadius::same(2), GREEN_SOFT);
    p.text(fee.center(), Align2::CENTER_CENTER, "Fee: ₹10", FontId::proportional(5.0), GREEN);
    // Signature.
    bar(p, inner.max.x - 38.0, inner.max.y - 10.0, 38.0, 1.8, PAPER_INK);
    bar(p, inner.max.x - 32.0, inner.max.y - 5.0, 32.0, 1.8, LINE_MED);
}

fn draw_gst_invoice(p: &Painter, sheet: Rect, inner: Rect) {
    bar(p, sheet.min.x, sheet.min.y, sheet.width(), 22.0, GREEN);
    p.text(Pos2::new(inner.min.x, sheet.min.y + 11.0), Align2::LEFT_CENTER, "TAX INVOICE", FontId::proportional(6.6), Color32::WHITE);
    p.text(Pos2::new(inner.max.x, sheet.min.y + 11.0), Align2::RIGHT_CENTER, "GST  ₹", FontId::proportional(6.4), Color32::WHITE);

    let mut y = sheet.min.y + 29.0;
    // Seller / Buyer dual boxes.
    let bw = (inner.width() - 6.0) * 0.5;
    for dx in [0.0, bw + 6.0] {
        let bx = Rect::from_min_size(Pos2::new(inner.min.x + dx, y), Vec2::new(bw, 22.0));
        p.rect_filled(bx, CornerRadius::same(1), GRAY_SOFT);
        lines(p, bx.min.x + 3.0, bx.min.y + 4.0, &[0.65, 0.9, 0.72], bw - 6.0, 2.0, 3.6, LINE_DARK);
    }
    y += 28.0;
    // Real miniature bordered GST line-item table.
    let tbl = Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(inner.width(), 54.0));
    mini_table(p, tbl, 5, 4, Color32::from_rgb(38, 128, 48), GREEN_SOFT);
    y += 61.0;
    // Totals block on the right.
    let tw = inner.width() * 0.46;
    let tx = inner.max.x - tw;
    bar(p, tx, y, tw, 2.0, LINE_MED);
    bar(p, tx, y + 6.0, tw, 2.0, LINE_MED);
    let tot = Rect::from_min_size(Pos2::new(tx, y + 12.0), Vec2::new(tw, 11.0));
    p.rect_filled(tot, CornerRadius::same(2), GREEN_SOFT);
    p.text(Pos2::new(tot.min.x + 3.0, tot.center().y), Align2::LEFT_CENTER, "TOTAL", FontId::proportional(4.8), GREEN);
    p.text(Pos2::new(tot.max.x - 3.0, tot.center().y), Align2::RIGHT_CENTER, "₹", FontId::proportional(5.5), GREEN);
    // Amount in words left.
    bar(p, inner.min.x, y + 14.0, inner.width() * 0.46, 2.2, LINE_DARK);
    bar(p, inner.min.x, y + 20.0, inner.width() * 0.36, 2.0, LINE_MED);
}

fn draw_salary_slip(p: &Painter, sheet: Rect, inner: Rect) {
    bar(p, sheet.min.x, sheet.min.y, sheet.width(), 19.0, NAVY);
    p.text(Pos2::new(inner.min.x, sheet.min.y + 9.5), Align2::LEFT_CENTER, "SALARY SLIP", FontId::proportional(6.2), Color32::WHITE);
    p.text(Pos2::new(inner.max.x, sheet.min.y + 9.5), Align2::RIGHT_CENTER, "FY 26-27", FontId::proportional(4.8), Color32::from_rgb(200, 220, 250));

    let mut y = sheet.min.y + 26.0;
    // Employee info grid.
    let info = Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(inner.width(), 22.0));
    mini_table(p, info, 2, 2, GRAY_SOFT, GRAY_SOFT);
    y += 29.0;
    // Side-by-side Earnings / Deductions tables.
    let tw = (inner.width() - 5.0) * 0.5;
    mini_table(
        p,
        Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(tw, 54.0)),
        5,
        2,
        GREEN,
        GREEN_SOFT,
    );
    mini_table(
        p,
        Rect::from_min_size(Pos2::new(inner.min.x + tw + 5.0, y), Vec2::new(tw, 54.0)),
        5,
        2,
        CRIMSON,
        CRIMSON_SOFT,
    );
    y += 61.0;
    // Net pay highlight bar.
    let net = Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(inner.width(), 15.0));
    p.rect_filled(net, CornerRadius::same(2), GREEN_SOFT);
    p.rect_stroke(net, CornerRadius::same(2), Stroke::new(0.8, GREEN), egui::StrokeKind::Inside);
    p.text(Pos2::new(net.min.x + 5.0, net.center().y), Align2::LEFT_CENTER, "NET PAY", FontId::proportional(5.5), GREEN);
    p.text(Pos2::new(net.max.x - 5.0, net.center().y), Align2::RIGHT_CENTER, "₹ •••••", FontId::proportional(5.5), GREEN);
}

fn draw_board_res(p: &Painter, inner: Rect) {
    let cx = inner.center().x;
    let mut y = inner.min.y + 4.0;
    bar(p, inner.min.x + 14.0, y, inner.width() - 28.0, 5.0, NAVY);
    y += 9.0;
    bar(p, inner.min.x + 28.0, y, inner.width() - 56.0, 2.2, LINE_MED);
    y += 7.0;
    bar(p, inner.min.x, y, inner.width(), 1.2, GREEN);
    y += 10.0;
    p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "BOARD RESOLUTION", FontId::proportional(5.8), PAPER_INK);
    y += 10.0;
    // Indented quote block.
    bar(p, inner.min.x + 3.0, y, 2.0, 30.0, GREEN);
    lines(p, inner.min.x + 9.0, y + 1.0, &[0.94, 0.88, 0.96, 0.72, 0.5], inner.width() - 10.0, 2.2, 4.2, LINE_MED);
    y += 40.0;
    lines(p, inner.min.x, y, &[0.95, 0.9, 0.84], inner.width(), 2.2, 4.2, LINE_MED);
    // Seal + Director signature.
    let sy = inner.max.y - 16.0;
    p.circle_stroke(Pos2::new(inner.min.x + 18.0, sy), 9.0, Stroke::new(1.0, NAVY));
    p.circle_stroke(Pos2::new(inner.min.x + 18.0, sy), 6.2, Stroke::new(0.6, NAVY));
    bar(p, inner.max.x - 42.0, sy + 2.0, 42.0, 1.8, PAPER_INK);
    bar(p, inner.max.x - 36.0, sy + 7.0, 36.0, 1.8, LINE_MED);
}

fn draw_affidavit(p: &Painter, sheet: Rect, inner: Rect) {
    // Decorative top non-judicial e-Stamp strip.
    let stamp = Rect::from_min_size(sheet.min + Vec2::new(4.0, 4.0), Vec2::new(sheet.width() - 8.0, 26.0));
    p.rect_filled(stamp, CornerRadius::same(2), AMBER_SOFT);
    p.rect_stroke(stamp, CornerRadius::same(2), Stroke::new(0.8, CRIMSON), egui::StrokeKind::Inside);
    p.text(stamp.center() - Vec2::new(0.0, 4.0), Align2::CENTER_CENTER, "e-STAMP", FontId::proportional(5.8), CRIMSON);
    bar(p, stamp.min.x + 14.0, stamp.max.y - 7.0, stamp.width() - 28.0, 2.0, Color32::from_rgb(185, 110, 75));

    let cx = inner.center().x;
    let mut y = stamp.max.y + 10.0;
    p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "AFFIDAVIT", FontId::proportional(6.5), PAPER_INK);
    y += 9.0;
    bar(p, cx - 22.0, y, 44.0, 1.0, PAPER_INK);
    y += 8.0;
    y = lines(p, inner.min.x, y, &[0.96, 0.9, 0.94, 0.72], inner.width(), 2.2, 4.0, LINE_MED);
    y += 5.0;
    for _ in 0..2 {
        bar(p, inner.min.x, y, 3.0, 2.5, CRIMSON);
        lines(p, inner.min.x + 7.0, y, &[0.92, 0.68], inner.width() - 7.0, 2.1, 3.5, LINE_MED);
        y += 14.0;
    }
    // Deponent & Notary sign-off.
    let sy = inner.max.y - 12.0;
    bar(p, inner.min.x, sy, 34.0, 1.8, LINE_DARK);
    bar(p, inner.max.x - 36.0, sy, 36.0, 1.8, PAPER_INK);
}

fn draw_legal_notice(p: &Painter, sheet: Rect, inner: Rect) {
    bar(p, sheet.min.x, sheet.min.y, sheet.width(), 5.0, CRIMSON);
    let mut y = inner.min.y + 2.0;
    // Advocate letterhead.
    bar(p, inner.min.x, y, inner.width() * 0.52, 4.0, CRIMSON);
    bar(p, inner.max.x - 32.0, y, 32.0, 3.0, LINE_MED);
    y += 8.0;
    bar(p, inner.min.x, y, inner.width() * 0.38, 2.0, LINE_MED);
    y += 7.0;
    bar(p, inner.min.x, y, inner.width(), 1.0, CRIMSON);
    y += 8.0;
    // Regd A.D. pill.
    let pill = Rect::from_min_size(Pos2::new(inner.max.x - 42.0, y), Vec2::new(42.0, 9.0));
    p.rect_filled(pill, CornerRadius::same(2), CRIMSON_SOFT);
    p.text(pill.center(), Align2::CENTER_CENTER, "BY REGD. A.D.", FontId::proportional(4.0), CRIMSON);
    p.text(Pos2::new(inner.min.x, y + 4.5), Align2::LEFT_CENTER, "LEGAL NOTICE", FontId::proportional(6.0), PAPER_INK);
    y += 16.0;
    y = lines(p, inner.min.x, y, &[0.95, 0.9, 0.94, 0.8, 0.92, 0.65], inner.width(), 2.2, 4.2, LINE_MED);
    y += 6.0;
    // 15-day reply warning strip.
    let warn = Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(inner.width(), 13.0));
    p.rect_filled(warn, CornerRadius::same(2), CRIMSON_SOFT);
    bar(p, warn.min.x, warn.min.y, 2.5, warn.height(), CRIMSON);
    p.text(Pos2::new(warn.min.x + 6.0, warn.center().y), Align2::LEFT_CENTER, "15-DAY REPLY WINDOW", FontId::proportional(4.5), CRIMSON);
    // Sign-off.
    bar(p, inner.max.x - 38.0, inner.max.y - 10.0, 38.0, 1.8, PAPER_INK);
    bar(p, inner.max.x - 30.0, inner.max.y - 5.0, 30.0, 1.8, LINE_MED);
}

fn draw_cbse_paper(p: &Painter, inner: Rect) {
    let hdr = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 20.0));
    p.rect_filled(hdr, CornerRadius::same(2), BLUE_SOFT);
    p.rect_stroke(hdr, CornerRadius::same(2), Stroke::new(0.8, BLUE), egui::StrokeKind::Inside);
    p.text(hdr.center() - Vec2::new(0.0, 3.0), Align2::CENTER_CENTER, "QUESTION PAPER", FontId::proportional(5.6), BLUE);
    p.text(hdr.center() + Vec2::new(0.0, 4.5), Align2::CENTER_CENTER, "Time: 3 Hrs  •  Marks: 80", FontId::proportional(4.1), LINE_DARK);

    let mut y = hdr.max.y + 8.0;
    p.text(Pos2::new(inner.min.x, y), Align2::LEFT_CENTER, "SECTION A", FontId::proportional(4.8), BLUE);
    y += 7.0;
    let tbl = Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(inner.width(), 56.0));
    mini_table(p, tbl, 5, 3, BLUE, BLUE_SOFT);
    y += 63.0;
    p.text(Pos2::new(inner.min.x, y), Align2::LEFT_CENTER, "SECTION B", FontId::proportional(4.8), BLUE);
    y += 7.0;
    lines(p, inner.min.x, y, &[0.94, 0.82, 0.9, 0.6], inner.width(), 2.1, 4.0, LINE_MED);
}

fn draw_resume(p: &Painter, sheet: Rect) {
    let side_w = sheet.width() * 0.34;
    let side = Rect::from_min_size(sheet.min, Vec2::new(side_w, sheet.height()));
    p.rect_filled(side, CornerRadius::same(2), NAVY);

    // Avatar circle in sidebar.
    let ac = Pos2::new(side.center().x, side.min.y + 22.0);
    p.circle_filled(ac, 11.0, Color32::from_rgb(56, 88, 152));
    p.circle_filled(ac - Vec2::new(0.0, 2.5), 4.0, Color32::from_rgb(218, 228, 248));
    p.rect_filled(
        Rect::from_center_size(ac + Vec2::new(0.0, 5.8), Vec2::new(10.0, 4.5)),
        CornerRadius::same(3),
        Color32::from_rgb(218, 228, 248),
    );
    // Sidebar contact & skill bars.
    let sx = side.min.x + 6.0;
    let sw = side_w - 12.0;
    lines(p, sx, side.min.y + 42.0, &[0.85, 0.72, 0.9], sw, 2.0, 4.5, Color32::from_rgb(165, 188, 232));
    bar(p, sx, side.min.y + 68.0, sw * 0.6, 2.6, SAFFRON);
    for (i, frac) in [0.9f32, 0.75, 0.82, 0.64].iter().enumerate() {
        let sy = side.min.y + 78.0 + i as f32 * 9.0;
        bar(p, sx, sy, sw, 2.6, Color32::from_rgb(48, 72, 128));
        bar(p, sx, sy, sw * frac, 2.6, Color32::from_rgb(210, 225, 250));
    }

    // Right main column.
    let rx = side.max.x + 8.0;
    let rw = sheet.max.x - rx - 8.0;
    let mut y = sheet.min.y + 13.0;
    bar(p, rx, y, rw * 0.82, 6.0, NAVY);
    y += 9.5;
    bar(p, rx, y, rw * 0.56, 2.5, SAFFRON);
    y += 12.0;
    for _ in 0..3 {
        bar(p, rx, y, rw * 0.44, 2.8, BLUE);
        y += 6.0;
        y = lines(p, rx, y, &[0.96, 0.86, 0.72], rw, 2.0, 3.6, LINE_MED);
        y += 7.0;
    }
}

fn draw_formal_letter(p: &Painter, sheet: Rect, inner: Rect) {
    bar(p, sheet.min.x, sheet.min.y, sheet.width(), 3.0, NAVY);
    bar(p, sheet.min.x, sheet.min.y + 3.0, sheet.width() * 0.35, 1.5, SAFFRON);
    let mut y = inner.min.y + 4.0;
    // Sender block.
    lines(p, inner.min.x, y, &[0.48, 0.38], inner.width(), 2.4, 3.5, NAVY);
    bar(p, inner.max.x - 28.0, y, 28.0, 2.2, LINE_MED);
    y += 18.0;
    // Recipient block.
    lines(p, inner.min.x, y, &[0.4, 0.52, 0.36], inner.width(), 2.1, 3.6, LINE_DARK);
    y += 22.0;
    // Subject line.
    bar(p, inner.min.x, y, inner.width() * 0.74, 2.8, PAPER_INK);
    y += 12.0;
    y = lines(p, inner.min.x, y, &[0.96, 0.92, 0.85], inner.width(), 2.1, 4.0, LINE_MED);
    y += 5.0;
    let _ = lines(p, inner.min.x, y, &[0.92, 0.96, 0.76], inner.width(), 2.1, 4.0, LINE_MED);
    // Signature flourish.
    bar(p, inner.min.x, inner.max.y - 16.0, 38.0, 2.0, BLUE);
    bar(p, inner.min.x, inner.max.y - 9.0, 44.0, 1.8, LINE_DARK);
}

fn draw_tender(p: &Painter, sheet: Rect, inner: Rect) {
    tricolour_band(p, sheet, 3.0);
    let banner = Rect::from_min_size(Pos2::new(sheet.min.x, sheet.min.y + 3.0), Vec2::new(sheet.width(), 19.0));
    p.rect_filled(banner, CornerRadius::ZERO, NAVY);
    p.text(banner.center(), Align2::CENTER_CENTER, "TENDER / RFP NOTICE", FontId::proportional(5.6), Color32::WHITE);

    let mut y = banner.max.y + 8.0;
    p.text(Pos2::new(inner.min.x, y), Align2::LEFT_CENTER, "SCHEDULE OF DATES", FontId::proportional(4.5), SAFFRON);
    y += 7.0;
    let tbl = Rect::from_min_size(Pos2::new(inner.min.x, y), Vec2::new(inner.width(), 44.0));
    mini_table(p, tbl, 4, 2, SAFFRON, AMBER_SOFT);
    y += 52.0;
    p.text(Pos2::new(inner.min.x, y), Align2::LEFT_CENTER, "ELIGIBILITY", FontId::proportional(4.5), NAVY);
    y += 7.0;
    y = lines(p, inner.min.x, y, &[0.92, 0.86, 0.74], inner.width(), 2.1, 3.8, LINE_MED);
    // EMD ₹ pill.
    let emd = Rect::from_min_size(Pos2::new(inner.min.x, (y + 5.0).min(inner.max.y - 12.0)), Vec2::new(inner.width() * 0.56, 11.0));
    p.rect_filled(emd, CornerRadius::same(2), AMBER_SOFT);
    p.text(emd.center(), Align2::CENTER_CENTER, "EMD: ₹ •••••", FontId::proportional(4.6), SAFFRON);
}
