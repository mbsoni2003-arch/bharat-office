//! Business, GST, Academic, and Everyday Indian templates with real tables and headings.

use bharat_indic::{GstBreakdown, financial_year_label, format_inr_paise, rupees_in_words};
use wordcraft_doc::Document;
use wordcraft_doc::props::Align;

use crate::builder::{ASHOKA_NAVY, DocBuilder, INDIA_GREEN, SAFFRON};

pub fn gst_invoice(today: &str) -> Document {
    let mut b = DocBuilder::new();
    let fy = financial_year_label(12, 2026);
    let gst = GstBreakdown::compute(100_000_00, 18, false);

    b.title("TAX INVOICE (GST)", ASHOKA_NAVY, SAFFRON, Align::Center);
    b.subtitle(&format!("Original for Recipient  ·  {fy}  ·  Invoice Date: {today}"), Align::Center);

    b.styled_table(
        &[245.0, 245.0],
        &["SUPPLIER (BILL FROM)", "RECIPIENT (BILL TO)"],
        &[vec![
            "[Your Company Pvt. Ltd.]\nGSTIN: 27ABCDE1234F1Z5\nState: Maharashtra (27)".into(),
            "[Client Company Name]\nGSTIN: [Client GSTIN]\nInvoice No: INV/2026-27/001".into(),
        ]],
        ASHOKA_NAVY,
        false,
    );

    b.heading(2, "Line Items & GST Calculation", ASHOKA_NAVY);
    b.styled_table(
        &[34.0, 186.0, 74.0, 96.0, 100.0],
        &["#", "Description of Goods / Services", "HSN / SAC", "Qty × Rate", "Amount (₹)"],
        &[
            vec!["1".into(), "Software Consulting & Implementation".into(), "998314".into(), "1 × ₹75,000.00".into(), format_inr_paise(75_000_00)],
            vec!["2".into(), "Annual Support & Training".into(), "998316".into(), "1 × ₹25,000.00".into(), format_inr_paise(25_000_00)],
            vec!["".into(), "Taxable Value".into(), "".into(), "".into(), format_inr_paise(gst.taxable_paise)],
            vec!["".into(), "CGST @ 9.0%".into(), "".into(), "".into(), format_inr_paise(gst.cgst_paise)],
            vec!["".into(), "SGST @ 9.0%".into(), "".into(), "".into(), format_inr_paise(gst.sgst_paise)],
            vec!["".into(), "Grand Total (INR)".into(), "".into(), "".into(), format_inr_paise(gst.total_paise)],
        ],
        ASHOKA_NAVY,
        true,
    );

    b.label_value("Amount in Words: ", &rupees_in_words((gst.total_paise / 100) as u64));
    b.spacer();
    b.heading(2, "Bank & Settlement Details", ASHOKA_NAVY);
    b.label_value("Bank Name: ", "[State Bank of India / HDFC Bank]");
    b.label_value("Account No. / IFSC: ", "[XXXXXXXXXXXX]  ·  IFSC: [SBIN0001234]");
    b.spacer();
    b.right_line("For [Your Company Pvt. Ltd.]", true);
    b.right_line("Authorized Signatory", false);
    b.build_a4()
}

pub fn salary_slip(today: &str) -> Document {
    let mut b = DocBuilder::new();
    b.title("PAYSLIP — DECEMBER 2026", INDIA_GREEN, SAFFRON, Align::Center);
    b.subtitle(&format!("Private & Confidential  ·  Issued: {today}"), Align::Center);

    b.styled_table(
        &[245.0, 245.0],
        &["EMPLOYEE DETAILS", "STATUTORY DETAILS"],
        &[vec![
            "Name: [Full Name]\nEmployee ID: [EMP-001]\nDesignation: [Role]".into(),
            "PAN: [ABCDE1234F]\nUAN (EPF): [100XXXXXXXXX]\nBank A/c: [XXXX-XXXX-1234]".into(),
        ]],
        INDIA_GREEN,
        false,
    );

    b.heading(2, "Earnings & Deductions", INDIA_GREEN);
    b.styled_table(
        &[155.0, 90.0, 155.0, 90.0],
        &["Earnings", "Amount (₹)", "Deductions", "Amount (₹)"],
        &[
            vec!["Basic Pay".into(), format_inr_paise(50_000_00), "EPF (Employee)".into(), format_inr_paise(1_800_00)],
            vec!["House Rent Allowance".into(), format_inr_paise(20_000_00), "Professional Tax".into(), format_inr_paise(200_00)],
            vec!["Special Allowance".into(), format_inr_paise(15_000_00), "Income Tax (TDS)".into(), format_inr_paise(3_000_00)],
            vec!["Gross Earnings".into(), format_inr_paise(85_000_00), "Total Deductions".into(), format_inr_paise(5_000_00)],
        ],
        INDIA_GREEN,
        true,
    );

    b.label_value("Net Pay Transferred: ", &format_inr_paise(80_000_00));
    b.label_value("In Words: ", &rupees_in_words(80_000));
    b.spacer();
    b.subtitle("This is a computer-generated payslip and does not require a physical signature.", Align::Left);
    b.build_a4()
}

pub fn cbse_paper(today: &str) -> Document {
    let mut b = DocBuilder::new();
    b.title("[SCHOOL NAME], [CITY]", ASHOKA_NAVY, SAFFRON, Align::Center);
    b.subtitle(&format!("ANNUAL EXAMINATION 2026-27  ·  Date: {today}"), Align::Center);

    b.styled_table(
        &[164.0, 163.0, 163.0],
        &["Subject & Code", "Time Allowed", "Maximum Marks"],
        &[vec!["[Subject Name (0XX)]".into(), "3 Hours".into(), "80 Marks".into()]],
        ASHOKA_NAVY,
        false,
    );

    b.heading(2, "General Instructions", ASHOKA_NAVY);
    b.bullet("All questions are compulsory. Read each section carefully.");
    b.bullet("The question paper consists of Sections A, B, C, and D.");
    b.heading(2, "Section A — Multiple Choice (1 Mark Each)", ASHOKA_NAVY);
    b.body("Q1. [Write question stem here.]");
    b.body("    (a) Option 1    (b) Option 2    (c) Option 3    (d) Option 4");
    b.heading(2, "Section B — Short Answer (2 Marks Each)", ASHOKA_NAVY);
    b.body("Q2. [Write concise short-answer prompt here.]");
    b.heading(2, "Section C — Long Answer (5 Marks Each)", ASHOKA_NAVY);
    b.body("Q3. [Write analytical long-answer prompt here.]");
    b.build_a4()
}

pub fn resume_in() -> Document {
    let mut b = DocBuilder::new();
    b.title("[FULL NAME]", ASHOKA_NAVY, SAFFRON, Align::Left);
    b.subtitle("[City, State]  ·  +91-98XXXXXXXX  ·  [email@example.com]  ·  [LinkedIn / GitHub]", Align::Left);

    b.heading(2, "Professional Summary", ASHOKA_NAVY);
    b.body("Results-driven professional with [X] years of experience building scalable solutions across [Domain].");
    b.heading(2, "Experience", ASHOKA_NAVY);
    b.body_bold("[Job Title] — [Company Name], [City]  (MM/YYYY – Present)");
    b.bullet("Delivered [measurable impact with metric / % / ₹ saved].");
    b.bullet("Led cross-functional initiative improving [KPI] across [Team/Product].");
    b.heading(2, "Education", ASHOKA_NAVY);
    b.body("[B.Tech / M.Sc / B.Com] — [University / Institute]  (YYYY)  ·  CGPA / %");
    b.heading(2, "Skills & Languages", ASHOKA_NAVY);
    b.label_value("Technical: ", "[Languages, Frameworks, Tools]");
    b.label_value("Languages: ", "English, Hindi, [Regional Language]");
    b.build_a4()
}

pub fn letter_in(today: &str) -> Document {
    let mut b = DocBuilder::new();
    b.title("FORMAL LETTER", ASHOKA_NAVY, SAFFRON, Align::Left);
    b.right_line(&format!("Date: {today}"), false);
    b.spacer();
    b.body("To,");
    b.body("[Name & Designation]");
    b.body("[Organization & Full Postal Address]");
    b.spacer();
    b.label_value("Subject: ", "[Concise subject line]");
    b.spacer();
    b.body("Respected Sir / Madam,");
    b.body("[Write your clear, concise opening paragraph here.]");
    b.body("[Provide supporting details, dates, reference numbers, or requested action.]");
    b.spacer();
    b.body("Thanking you,");
    b.body("Yours sincerely,");
    b.spacer();
    b.body_bold("[Your Name]");
    b.body("[Designation / Contact Number / Email]");
    b.build_a4()
}
