//! Government of India, RTI, Tender/NIT, Board Resolution, Affidavit, and Legal Notice templates.

use bharat_indic::format_inr_paise;
use wordcraft_doc::Document;
use wordcraft_doc::props::Align;

use crate::builder::{ASHOKA_NAVY, DocBuilder, INDIA_GREEN, SAFFRON};

pub fn govt_om(today: &str) -> Document {
    let mut b = DocBuilder::new();
    b.title("OFFICE MEMORANDUM", ASHOKA_NAVY, SAFFRON, Align::Center);
    b.center_line("Government of [Ministry / State Department]", true);
    b.center_line("Department of [Department Name], New Delhi / [Capital]", false);
    b.spacer();
    b.label_value("No.: ", "F.12/04/2026-Estt.");
    b.right_line(&format!("Dated: {today}"), false);
    b.label_value("Subject: ", "[Concise Subject Line]");
    b.spacer();
    b.heading(2, "Directive", ASHOKA_NAVY);
    b.body("1. The undersigned is directed to refer to the subject cited above and state that [details of order/circular].");
    b.body("2. All concerned divisions are requested to comply and submit an action-taken report by [DD/MM/YYYY].");
    b.body("3. This issues with the approval of the Competent Authority.");
    b.spacer();
    b.right_line("[Signatory Name]", true);
    b.right_line("Under Secretary / Officer-in-Charge", false);
    b.heading(2, "Copy to", ASHOKA_NAVY);
    b.bullet("Notice Board / Official Intranet Portal");
    b.bullet("Guard File");
    b.build_a4()
}

pub fn rti(today: &str) -> Document {
    let mut b = DocBuilder::new();
    b.title("RTI APPLICATION (ACT, 2005)", ASHOKA_NAVY, INDIA_GREEN, Align::Center);
    b.subtitle("Application under Section 6(1) of the Right to Information Act, 2005", Align::Center);
    b.right_line(&format!("Date: {today}"), false);
    b.body("To,");
    b.body("The Public Information Officer (PIO),");
    b.body("[Name of Public Authority / Office]");
    b.body("[Full Postal Address & 6-digit PIN Code]");
    b.spacer();
    b.label_value("Subject: ", "Request for information under the RTI Act, 2005");
    b.heading(2, "Information Sought", ASHOKA_NAVY);
    b.body("1. [Specify exact record, period, file reference, and certified copies requested.]");
    b.body("2. [Additional query, if any.]");
    b.heading(2, "Application Fee", ASHOKA_NAVY);
    b.body("Application fee of ₹10/- is enclosed via [Indian Postal Order / Demand Draft / Online Receipt No.].");
    b.spacer();
    b.body("Yours faithfully,");
    b.body_bold("[Applicant Name]");
    b.body("[Postal Address · Mobile No. · Email]");
    b.build_a4()
}

pub fn tender(today: &str) -> Document {
    let mut b = DocBuilder::new();
    b.title("NOTICE INVITING TENDER (NIT)", ASHOKA_NAVY, SAFFRON, Align::Center);
    b.subtitle(&format!("Tender Ref: [NIT/2026-27/001]  ·  Published: {today}"), Align::Center);
    b.body("[Organization Name] invites sealed / e-procurement bids from eligible bidders for [Scope of Work / Supply].");
    b.heading(2, "Key Tender Schedule", ASHOKA_NAVY);
    b.styled_table(
        &[210.0, 280.0],
        &["Particular", "Details"],
        &[
            vec!["Estimated Cost".into(), format_inr_paise(5_000_000_00)],
            vec!["Earnest Money Deposit (EMD)".into(), format_inr_paise(100_000_00)],
            vec!["Bid Submission Closing".into(), "[DD/MM/YYYY, HH:MM IST]".into()],
            vec!["Technical Bid Opening".into(), "[DD/MM/YYYY, HH:MM IST]".into()],
            vec!["Submission Portal".into(), "[https://eprocure.gov.in / State Portal]".into()],
        ],
        ASHOKA_NAVY,
        false,
    );
    b.heading(2, "Eligibility Summary", ASHOKA_NAVY);
    b.bullet("Valid GSTIN, PAN, and relevant registration certificates.");
    b.bullet("No blacklisting declaration on non-judicial stamp paper.");
    b.build_a4()
}

pub fn board_res(today: &str) -> Document {
    let mut b = DocBuilder::new();
    b.title("BOARD RESOLUTION", ASHOKA_NAVY, SAFFRON, Align::Center);
    b.center_line("CERTIFIED TRUE COPY OF THE RESOLUTION PASSED AT THE MEETING", true);
    b.center_line("OF [COMPANY NAME] PRIVATE LIMITED (CIN: [U12345MH2026PTC000000])", false);
    b.center_line(&format!("Held on {today} at [Registered Office Address]"), false);
    b.spacer();
    b.heading(2, "Resolution", ASHOKA_NAVY);
    b.body("\"RESOLVED THAT pursuant to the provisions of the Companies Act, 2013, and rules framed thereunder, [subject of resolution].\"");
    b.body("\"RESOLVED FURTHER THAT [Director Name], Director (DIN: [00000000]), be and is hereby authorized to sign and file all necessary forms and documents with the Registrar of Companies.\"");
    b.spacer();
    b.right_line("For [Company Name] Private Limited", true);
    b.right_line("[Director Name] — Director", false);
    b.build_a4()
}

pub fn affidavit(today: &str) -> Document {
    let mut b = DocBuilder::new();
    b.title("AFFIDAVIT", ASHOKA_NAVY, SAFFRON, Align::Center);
    b.body("I, [Full Name], S/o or D/o [Parent Name], aged [Age] years, residing at [Full Address], do hereby solemnly affirm and declare as under:");
    b.heading(2, "Declaration", ASHOKA_NAVY);
    b.body("1. That I am a citizen of India and competent to swear this affidavit.");
    b.body("2. That [state factual declaration clearly and accurately].");
    b.body("3. That the statements made above are true and correct to the best of my knowledge and belief.");
    b.spacer();
    b.right_line("DEPONENT", true);
    b.heading(2, "Verification", ASHOKA_NAVY);
    b.body(&format!("Verified at [City] on this {today} that the contents of paragraphs 1 to 3 above are true and correct, and nothing material has been concealed therefrom."));
    b.spacer();
    b.right_line("DEPONENT", true);
    b.build_a4()
}

pub fn legal_notice(today: &str) -> Document {
    let mut b = DocBuilder::new();
    b.title("LEGAL NOTICE", ASHOKA_NAVY, SAFFRON, Align::Center);
    b.subtitle(&format!("BY REGISTERED POST A.D. / EMAIL  ·  Date: {today}"), Align::Center);
    b.body("To,");
    b.body_bold("[Recipient Name & Full Address]");
    b.spacer();
    b.heading(2, "Notice & Demand", ASHOKA_NAVY);
    b.body("Under instructions from and on behalf of my client [Client Name], I hereby serve you with this legal notice:");
    b.body("1. [Facts and timeline giving rise to the claim/dispute.]");
    b.body("2. You are called upon to comply with the aforesaid demand within 15 days of receipt of this notice, failing which my client shall initiate appropriate civil/criminal proceedings at your risk and cost.");
    b.spacer();
    b.right_line("[Advocate Name]", true);
    b.right_line("Advocate · Enrollment No. [Bar Council No.]", false);
    b.build_a4()
}
