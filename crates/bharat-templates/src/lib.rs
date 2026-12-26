//! **bharat-templates** — offline-first Indian document templates producing real styled,
//! A4 `wordcraft_doc::Document` trees with `Heading1`/`Heading2` outlines and `Table` grids.

mod builder;
mod business_edu;
mod govt_legal;

use bharat_indic::format_indian_date;
use wordcraft_doc::Document;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateCategory {
    Everyday,
    Business,
    Government,
    Legal,
    Education,
}

impl TemplateCategory {
    pub fn label(self) -> &'static str {
        match self {
            TemplateCategory::Everyday => "Everyday",
            TemplateCategory::Business => "Business & GST",
            TemplateCategory::Government => "Government",
            TemplateCategory::Legal => "Legal",
            TemplateCategory::Education => "Education",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemplateSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub category: TemplateCategory,
}

pub const TEMPLATES: &[TemplateSpec] = &[
    TemplateSpec { id: "blank", title: "Blank Document", description: "Clean A4 page ready to write", category: TemplateCategory::Everyday },
    TemplateSpec { id: "govt_om", title: "Office Memorandum", description: "Government of India / State OM with outline", category: TemplateCategory::Government },
    TemplateSpec { id: "rti", title: "RTI Application", description: "Right to Information Act, 2005 request", category: TemplateCategory::Government },
    TemplateSpec { id: "gst_invoice", title: "GST Tax Invoice", description: "Styled CGST/SGST table with ₹ & words", category: TemplateCategory::Business },
    TemplateSpec { id: "salary_slip", title: "Salary Slip", description: "Structured earnings & deductions table", category: TemplateCategory::Business },
    TemplateSpec { id: "board_res", title: "Board Resolution", description: "Certified true copy for Companies Act", category: TemplateCategory::Business },
    TemplateSpec { id: "affidavit", title: "Affidavit", description: "Sworn declaration & verification block", category: TemplateCategory::Legal },
    TemplateSpec { id: "legal_notice", title: "Legal Notice", description: "Advocate notice with 15-day reply window", category: TemplateCategory::Legal },
    TemplateSpec { id: "cbse_paper", title: "Exam Question Paper", description: "CBSE/ICSE style paper with marks table", category: TemplateCategory::Education },
    TemplateSpec { id: "resume_in", title: "Modern Indian Resume", description: "Clean ATS-friendly fresher/pro CV", category: TemplateCategory::Everyday },
    TemplateSpec { id: "letter_in", title: "Formal Letter", description: "Standard official/business correspondence", category: TemplateCategory::Everyday },
    TemplateSpec { id: "tender", title: "Tender / RFP Notice", description: "NIT schedule table & eligibility summary", category: TemplateCategory::Government },
];

/// Generate an editable, styled A4 `Document` for the requested template ID.
pub fn create_document(id: &str) -> Document {
    let today = format_indian_date(23, 12, 2026);
    match id {
        "govt_om" => govt_legal::govt_om(&today),
        "rti" => govt_legal::rti(&today),
        "tender" => govt_legal::tender(&today),
        "board_res" => govt_legal::board_res(&today),
        "affidavit" => govt_legal::affidavit(&today),
        "legal_notice" => govt_legal::legal_notice(&today),
        "gst_invoice" => business_edu::gst_invoice(&today),
        "salary_slip" => business_edu::salary_slip(&today),
        "cbse_paper" => business_edu::cbse_paper(&today),
        "resume_in" => business_edu::resume_in(),
        "letter_in" => business_edu::letter_in(&today),
        _ => {
            let mut doc = Document::new();
            doc.last_section.page_w = 595.28;
            doc.last_section.page_h = 841.89;
            doc
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordcraft_doc::Block;

    #[test]
    fn every_template_generates_a4_editable_document() {
        for spec in TEMPLATES {
            let doc = create_document(spec.id);
            assert!((doc.last_section.page_w - 595.28).abs() < 0.1, "template {} not A4", spec.id);
            if spec.id != "blank" {
                let txt = doc.plain_text(wordcraft_doc::StoryRef::Body);
                assert!(!txt.trim().is_empty(), "template {} was empty", spec.id);
                let has_heading = doc.body.iter().any(|b| match b.as_ref() {
                    Block::Para(p) => p.props.outline_level.is_some(),
                    Block::Table(_) => false,
                });
                assert!(has_heading, "template {} missing outline heading", spec.id);
            }
        }
    }

    #[test]
    fn business_and_tender_templates_include_real_tables() {
        for id in ["gst_invoice", "salary_slip", "cbse_paper", "tender"] {
            let doc = create_document(id);
            let tables = doc.body.iter().filter(|b| matches!(b.as_ref(), Block::Table(_))).count();
            assert!(tables >= 1, "template {id} should contain styled table(s)");
        }
    }
}
