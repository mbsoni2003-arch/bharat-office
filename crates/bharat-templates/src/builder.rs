//! Fluent A4 document builder for Indian templates producing real styled
//! `wordcraft_doc::Document` trees with `Heading1`/`Heading2` outline levels and `Table` grids.

use std::sync::Arc;

use wordcraft_doc::para::Run;
use wordcraft_doc::props::{
    Align, Border, BorderStyle, Borders, CellProps, CharProps, ParaProps, Rgb, TableProps,
    TextColor,
};
use wordcraft_doc::table::{Cell, Row, Table};
use wordcraft_doc::{Block, Document, Paragraph, para_block};

pub const ASHOKA_NAVY: Rgb = Rgb(0x0B, 0x25, 0x61);
pub const SAFFRON: Rgb = Rgb(0xE0, 0x7B, 0x00);
pub const INDIA_GREEN: Rgb = Rgb(0x13, 0x7A, 0x08);
pub const SLATE_MUTED: Rgb = Rgb(0x4A, 0x56, 0x6B);
pub const ZEBRA_BG: Rgb = Rgb(0xF3, 0xF6, 0xFB);
pub const TOTAL_BG: Rgb = Rgb(0xE8, 0xEE, 0xFA);
pub const BORDER_GRAY: Rgb = Rgb(0xC8, 0xD2, 0xE1);

pub struct DocBuilder {
    blocks: Vec<Arc<Block>>,
}

impl DocBuilder {
    pub fn new() -> Self {
        Self { blocks: Vec::new() }
    }

    pub fn title(&mut self, text: &str, color: Rgb, accent_rule: Rgb, align: Align) {
        let mut p = Paragraph::with_text(
            text,
            CharProps {
                size: Some(17.0),
                bold: Some(true),
                color: Some(TextColor::Rgb(color)),
                ..Default::default()
            },
        );
        p.props = ParaProps {
            align: Some(align),
            style: Some("Heading1".into()),
            outline_level: Some(0),
            space_after: Some(6.0),
            borders: Some(Borders {
                bottom: Some(Border {
                    style: BorderStyle::Thick,
                    width: 1.5,
                    color: Some(accent_rule),
                    space: 4.0,
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        self.blocks.push(para_block(p));
    }

    pub fn subtitle(&mut self, text: &str, align: Align) {
        let mut p = Paragraph::with_text(
            text,
            CharProps {
                size: Some(10.0),
                color: Some(TextColor::Rgb(SLATE_MUTED)),
                ..Default::default()
            },
        );
        p.props = ParaProps { align: Some(align), space_after: Some(8.0), ..Default::default() };
        self.blocks.push(para_block(p));
    }

    pub fn heading(&mut self, level: u8, text: &str, color: Rgb) {
        let style_id = match level {
            1 => "Heading1",
            2 => "Heading2",
            _ => "Heading3",
        };
        let size = match level {
            1 => 14.0,
            2 => 12.0,
            _ => 11.0,
        };
        let mut p = Paragraph::with_text(
            text,
            CharProps {
                size: Some(size),
                bold: Some(true),
                color: Some(TextColor::Rgb(color)),
                ..Default::default()
            },
        );
        p.props = ParaProps {
            style: Some(style_id.into()),
            outline_level: Some(level.saturating_sub(1)),
            space_before: Some(10.0),
            space_after: Some(4.0),
            ..Default::default()
        };
        self.blocks.push(para_block(p));
    }

    pub fn body(&mut self, text: &str) {
        let mut p = Paragraph::with_text(text, CharProps { size: Some(10.5), ..Default::default() });
        p.props = ParaProps { space_after: Some(4.5), ..Default::default() };
        self.blocks.push(para_block(p));
    }

    pub fn body_bold(&mut self, text: &str) {
        let mut p = Paragraph::with_text(
            text,
            CharProps { size: Some(10.5), bold: Some(true), ..Default::default() },
        );
        p.props = ParaProps { space_after: Some(4.0), ..Default::default() };
        self.blocks.push(para_block(p));
    }

    pub fn label_value(&mut self, label: &str, value: &str) {
        let mut p = Paragraph::new();
        let bold = CharProps { size: Some(10.2), bold: Some(true), color: Some(TextColor::Rgb(ASHOKA_NAVY)), ..Default::default() };
        let norm = CharProps { size: Some(10.2), ..Default::default() };
        p.text.push_str(label);
        p.runs.push(Run { len: label.len(), props: bold });
        p.text.push_str(value);
        p.runs.push(Run { len: value.len(), props: norm.clone() });
        p.mark = norm;
        p.props = ParaProps { space_after: Some(3.0), ..Default::default() };
        self.blocks.push(para_block(p));
    }

    pub fn right_line(&mut self, text: &str, bold: bool) {
        let mut p = Paragraph::with_text(
            text,
            CharProps { size: Some(10.2), bold: Some(bold), ..Default::default() },
        );
        p.props = ParaProps { align: Some(Align::Right), space_after: Some(3.0), ..Default::default() };
        self.blocks.push(para_block(p));
    }

    pub fn center_line(&mut self, text: &str, bold: bool) {
        let mut p = Paragraph::with_text(
            text,
            CharProps { size: Some(10.5), bold: Some(bold), ..Default::default() },
        );
        p.props = ParaProps { align: Some(Align::Center), space_after: Some(3.5), ..Default::default() };
        self.blocks.push(para_block(p));
    }

    pub fn bullet(&mut self, text: &str) {
        self.body(&format!("•  {text}"));
    }

    pub fn spacer(&mut self) {
        let mut p = Paragraph::new();
        p.props = ParaProps { space_after: Some(4.0), ..Default::default() };
        self.blocks.push(para_block(p));
    }

    /// Append a styled table with shaded header row, zebra body rows, and crisp thin borders.
    pub fn styled_table(
        &mut self,
        col_widths: &[f32],
        header: &[&str],
        rows: &[Vec<String>],
        header_bg: Rgb,
        highlight_last: bool,
    ) {
        let border = Border {
            style: BorderStyle::Single,
            width: 0.5,
            color: Some(BORDER_GRAY),
            space: 0.0,
        };
        let borders = Borders {
            top: Some(border.clone()),
            left: Some(border.clone()),
            bottom: Some(border.clone()),
            right: Some(border.clone()),
            between: Some(border.clone()),
            inside_v: Some(border),
        };

        let mut table_rows = Vec::with_capacity(rows.len() + 1);
        let head_cells = header
            .iter()
            .enumerate()
            .map(|(i, text)| {
                let p = Paragraph::with_text(
                    text,
                    CharProps {
                        size: Some(9.5),
                        bold: Some(true),
                        color: Some(TextColor::Rgb(Rgb(0xFF, 0xFF, 0xFF))),
                        ..Default::default()
                    },
                );
                Cell {
                    props: CellProps {
                        width: col_widths.get(i).copied(),
                        span: 1,
                        shading: Some(header_bg),
                        margins: Some([5.0, 7.0, 5.0, 7.0]),
                        ..Default::default()
                    },
                    blocks: vec![para_block(p)],
                    ..Default::default()
                }
            })
            .collect();
        table_rows.push(Row { cells: head_cells, ..Default::default() });

        for (r_idx, row_data) in rows.iter().enumerate() {
            let is_last = highlight_last && r_idx + 1 == rows.len();
            let shading = if is_last {
                Some(TOTAL_BG)
            } else if r_idx % 2 == 1 {
                Some(ZEBRA_BG)
            } else {
                None
            };
            let cells = row_data
                .iter()
                .enumerate()
                .map(|(c_idx, text)| {
                    let p = Paragraph::with_text(
                        text,
                        CharProps {
                            size: Some(9.5),
                            bold: Some(is_last),
                            ..Default::default()
                        },
                    );
                    Cell {
                        props: CellProps {
                            width: col_widths.get(c_idx).copied(),
                            span: 1,
                            shading,
                            margins: Some([4.5, 7.0, 4.5, 7.0]),
                            ..Default::default()
                        },
                        blocks: vec![para_block(p)],
                        ..Default::default()
                    }
                })
                .collect();
            table_rows.push(Row { cells, ..Default::default() });
        }

        let total_w: f32 = col_widths.iter().sum();
        let table = Table {
            props: TableProps {
                width: Some(total_w),
                borders: Some(borders),
                cell_margins: Some([4.5, 7.0, 4.5, 7.0]),
                fixed: true,
                ..Default::default()
            },
            grid: col_widths.to_vec(),
            rows: table_rows,
            ..Default::default()
        };
        self.blocks.push(Arc::new(Block::Table(table)));
        self.spacer();
    }

    /// Finalize into an A4 `wordcraft_doc::Document` (`595.28 × 841.89 pt`).
    pub fn build_a4(self) -> Document {
        let mut doc = Document::new();
        doc.body = self.blocks;
        doc.last_section.page_w = 595.28;
        doc.last_section.page_h = 841.89;
        doc.last_section.margin_top = 50.0;
        doc.last_section.margin_bottom = 50.0;
        doc.last_section.margin_left = 52.0;
        doc.last_section.margin_right = 52.0;
        doc
    }
}
