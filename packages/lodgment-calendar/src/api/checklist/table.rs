// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The checklist's sources and items, each source read on `READ`.
use super::READ;
use serde_json::{Value, json};

pub(super) struct Source {
    pub(super) url: &'static str,
    pub(super) section: &'static str,
    pub(super) updated: &'static str,
}

pub(super) const METHODS: Source = Source {
    url: "https://www.ato.gov.au/businesses-and-organisations/preparing-lodging-and-paying/business-activity-statements-bas/goods-and-services-tax-gst/gst-reporting-methods",
    section: "Simpler BAS; Full reporting method ($10 million or more)",
    updated: "15 April 2021",
};
pub(super) const FULL: Source = Source {
    url: "https://www.ato.gov.au/businesses-and-organisations/gst-excise-and-indirect-taxes/gst/completing-your-bas-for-gst/choose-a-method-to-complete-your-bas",
    section: "Calculation worksheet method; Accounts method",
    updated: "14 September 2026",
};
pub(super) const BASIS: Source = Source {
    url: "https://www.ato.gov.au/businesses-and-organisations/gst-excise-and-indirect-taxes/gst/completing-your-bas-for-gst/identify-your-accounting-basis",
    section: "Accounting on a cash basis; Accounting on a non-cash basis (accruals)",
    updated: "14 September 2026",
};
pub(super) const SUMMARY: Source = Source {
    url: "https://www.ato.gov.au/businesses-and-organisations/gst-excise-and-indirect-taxes/gst/completing-your-bas-for-gst/complete-your-bas/step-5-summary",
    section: "1A GST on sales or GST instalment; 1B GST on purchases",
    updated: "9 September 2026",
};
pub(super) const CHECK: Source = Source {
    url: "https://www.ato.gov.au/businesses-and-organisations/gst-excise-and-indirect-taxes/gst/completing-your-bas-for-gst/complete-your-bas/step-6-check",
    section: "Check your BAS before lodging; Record keeping",
    updated: "9 September 2026",
};
pub(super) const PAYGW: Source = Source {
    url: "https://www.ato.gov.au/businesses-and-organisations/preparing-lodging-and-paying/business-activity-statements-bas/pay-as-you-go-payg-withholding",
    section: "How to complete your activity statement labels",
    updated: "1 May 2025",
};
pub(super) const PAYGI: Source = Source {
    url: "https://www.ato.gov.au/forms-and-instructions/payg-instalments-how-to-complete-your-activity-statement",
    section: "Completing the instalment amount (option 1); Completing the instalment rate (option 2)",
    updated: "9 January 2023",
};
pub(super) const FBT: Source = Source {
    url: "https://www.ato.gov.au/businesses-and-organisations/preparing-lodging-and-paying/business-activity-statements-bas/fringe-benefits-tax-fbt-instalment",
    section: "F1 – ATO instalment amount; F2, F3, F4 – Varying your instalment amount; 6A; 6B",
    updated: "1 May 2025",
};
pub(super) const FUEL: Source = Source {
    url: "https://www.ato.gov.au/businesses-and-organisations/preparing-lodging-and-paying/business-activity-statements-bas/fuel-tax-credits/how-to-complete-your-activity-statement-labels",
    section: "7D – Fuel tax credit",
    updated: "1 May 2025",
};
pub(super) const LCT: Source = Source {
    url: "https://www.ato.gov.au/businesses-and-organisations/preparing-lodging-and-paying/business-activity-statements-bas/luxury-car-tax-lct",
    section: "How to complete your activity statement labels",
    updated: "1 May 2025",
};
pub(super) const WET: Source = Source {
    url: "https://www.ato.gov.au/businesses-and-organisations/preparing-lodging-and-paying/business-activity-statements-bas/wine-equalisation-tax-wet",
    section: "How to complete your activity statement labels",
    updated: "1 May 2025",
};
pub(super) const WEEKEND: Source = Source {
    url: "https://www.ato.gov.au/tax-and-super-professionals/for-tax-professionals/prepare-and-lodge/registered-agent-lodgment-program/lodgment-and-payment-dates-on-weekends-or-public-holidays",
    section: "Approach to weekends and public holidays",
    updated: "1 July 2026",
};
/// The legal database shows no last-updated date for a section.
const LAW_UNDATED: &str = "not shown";
pub(super) const TAX_INVOICE: Source = Source {
    url: "https://www.ato.gov.au/law/view/document?docid=PAC/19990055/29-10",
    section: "A New Tax System (Goods and Services Tax) Act 1999, sections 29-10(3) and 29-80(1)",
    updated: LAW_UNDATED,
};
pub(super) const LODGE_DAY: Source = Source {
    url: "https://www.ato.gov.au/law/view/document?docid=PAC/19530001/Sch1-388-52",
    section: "Taxation Administration Act 1953, Schedule 1, section 388-52",
    updated: LAW_UNDATED,
};
pub(super) const PAY_DAY: Source = Source {
    url: "https://www.ato.gov.au/law/view/document?docid=PAC/19530001/8AAZMB",
    section: "Taxation Administration Act 1953, section 8AAZMB",
    updated: LAW_UNDATED,
};
pub(super) const BUSINESS_DAY: Source = Source {
    url: "https://www.ato.gov.au/law/view/document?docid=PAC/19970038/995-1",
    section: "Income Tax Assessment Act 1997, section 995-1(1), 'business day'",
    updated: LAW_UNDATED,
};

pub(super) fn cite(source: &Source) -> Value {
    json!({"url":source.url,"section":source.section,"page_updated":source.updated,"read":READ})
}

/// One checklist row: id, obligation, step, labels, text and source.
pub(super) type Item = (
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static str,
    &'static Source,
);

pub(super) const SIMPLER: Item = (
    "GST-LABELS-SIMPLER",
    "gst",
    "labels",
    &["G1", "1A", "1B"],
    "Simpler BAS: report G1 total sales, 1A GST on sales and 1B GST on purchases. No GST calculation worksheet is needed.",
    &METHODS,
);
pub(super) const FULL_LABELS: [Item; 2] = [
    (
        "GST-LABELS-FULL",
        "gst",
        "labels",
        &["G1", "G2", "G3", "G10", "G11", "1A", "1B"],
        "Full reporting: report G1 total sales, G2 export sales, G3 other GST-free sales, G10 capital purchases, G11 non-capital purchases, 1A GST on sales and 1B GST on purchases.",
        &METHODS,
    ),
    (
        "GST-FULL-METHOD",
        "gst",
        "labels",
        &["G1"],
        "Use the calculation worksheet method or the accounts method. Mark under G1 whether amounts include GST, and complete every other GST label on that same basis. The calculation worksheet method requires the Yes box (amounts include GST).",
        &FULL,
    ),
];
pub(super) const CASH: Item = (
    "GST-BASIS-CASH",
    "gst",
    "reconcile",
    &["G1", "1A", "1B"],
    "Cash basis: include GST, GST credits, sales, purchases and importations in the period in which payment or part payment was received or made.",
    &BASIS,
);
pub(super) const ACCRUALS: Item = (
    "GST-BASIS-ACCRUALS",
    "gst",
    "reconcile",
    &["G1", "1A", "1B"],
    "Accruals basis: include GST, GST credits, sales, purchases and importations in the earlier of the period in which any payment was received or made and the period in which an invoice was issued or received.",
    &BASIS,
);
pub(super) const GST_CHECKS: [Item; 4] = [
    (
        "GST-RECONCILE-1A",
        "gst",
        "reconcile",
        &["1A"],
        "Agree 1A to the GST on sales, including adjustments, in the records for the period. Enter 0 if there is none.",
        &SUMMARY,
    ),
    (
        "GST-RECONCILE-1B",
        "gst",
        "reconcile",
        &["1B"],
        "Agree 1B to the GST credits, including adjustments, in the records for the period. Leave out GST a purchaser withheld at a property settlement, which goes to the GST property credits account. Enter 0 if there is none.",
        &SUMMARY,
    ),
    (
        "GST-TAX-INVOICE",
        "gst",
        "reconcile",
        &["1B"],
        "Claim at 1B a GST credit on a purchase of more than $82.50 (including GST) only if you hold a tax invoice for it when you lodge. Without one, the credit belongs to the first BAS lodged once you hold it, unless the Commissioner has determined that no tax invoice is needed.",
        &TAX_INVOICE,
    ),
    (
        "GST-CHECK",
        "gst",
        "reconcile",
        &[],
        "Before lodging: fill in the GST labels that apply, check the calculations, check amounts were transferred correctly from the records, mark under G1 whether amounts are GST-exclusive or GST-inclusive, carry every other section's totals to the summary and work out whether a payment is due or a refund is owed.",
        &CHECK,
    ),
];
pub(super) const WITHHOLDING: [Item; 3] = [
    (
        "PAYGW-LABELS",
        "payg_withholding",
        "labels",
        &["W1", "W2", "W3", "W4", "W5"],
        "Report W1 total salary, wages and other payments, W2 amounts withheld from them, W4 amounts withheld where no ABN was quoted, W3 other amounts withheld and W5, their total.",
        &PAYGW,
    ),
    (
        "PAYGW-RECONCILE-W1",
        "payg_withholding",
        "reconcile",
        &["W1", "W2"],
        "Agree W1 to the gross payments subject to withholding in the payroll records, including payments from which nothing was withheld, and W2 to the amounts withheld from them. Leave out of W1 payments from which an amount was withheld because no ABN was quoted; only the amount withheld goes at W4.",
        &PAYGW,
    ),
    (
        "PAYGW-RECONCILE-W5",
        "payg_withholding",
        "reconcile",
        &["W2", "W3", "W4", "W5", "4"],
        "Check that W5 equals W2 + W4 + W3 and leaves out W1, then copy W5 to 4 in the summary.",
        &PAYGW,
    ),
];
pub(super) const INSTALMENT_AMOUNT: Item = (
    "PAYGI-AMOUNT",
    "payg_instalments",
    "labels",
    &["T7", "T8", "T9", "T4", "5A", "5B"],
    "Instalment amount option: T7 shows the ATO instalment amount. To vary it, enter T8 estimated tax for the year, T9 the varied amount (0 if nil or negative) and T4 the reason code. 5A is T7, or T9 when varied; a negative varied amount may be claimed at 5B.",
    &PAYGI,
);
pub(super) const INSTALMENT_RATE: [Item; 2] = [
    (
        "PAYGI-RATE",
        "payg_instalments",
        "labels",
        &["T1", "T2", "T3", "T4", "T11", "5A", "5B"],
        "Instalment rate option: enter T1 instalment income (0 if none); T2 shows the rate. Enter T3 and T4 only to vary the rate. T11 is T1 multiplied by T2, or by T3 when varied, and 5A is T11. A varied rate below T2 may give a credit for earlier instalments of the year, which may be claimed at 5B.",
        &PAYGI,
    ),
    (
        "PAYGI-RECONCILE-T1",
        "payg_instalments",
        "reconcile",
        &["T1"],
        "Agree T1 to the gross business and investment income for the period, excluding GST, in the income accounts.",
        &PAYGI,
    ),
];
pub(super) const FBT_ITEMS: [Item; 2] = [
    (
        "FBT-LABELS",
        "fbt_instalments",
        "labels",
        &["F1", "6A"],
        "Copy the ATO instalment amount at F1 to 6A unless the instalment is varied.",
        &FBT,
    ),
    (
        "FBT-VARY",
        "fbt_instalments",
        "labels",
        &["F2", "F3", "F4", "6A", "6B"],
        "To vary: enter F2 estimated FBT for the year ending 31 March, F3 the varied amount for the quarter (0 if nil or negative) and F4 the reason code, then copy F3 to 6A. A negative amount may be claimed at 6B, without a minus sign. Instalments below 90% of the year's actual liability may attract a penalty.",
        &FBT,
    ),
];
pub(super) const FUEL_LABELS: Item = (
    "FTC-LABELS",
    "fuel_tax_credits",
    "labels",
    &["7D", "7C"],
    "Claim the period's fuel tax credits at 7D, including adjustments that increase the entitlement. Use 7C only to reduce a credit claimed earlier. Enter 0 at 7D and 7C if there is nothing to report.",
    &FUEL,
);
pub(super) const FUEL_CASH: Item = (
    "FTC-TIMING-CASH",
    "fuel_tax_credits",
    "reconcile",
    &["7D"],
    "Cash basis: claim fuel tax credits in the BAS period in which the fuel was paid for.",
    &FUEL,
);
pub(super) const FUEL_ACCRUALS: Item = (
    "FTC-TIMING-ACCRUALS",
    "fuel_tax_credits",
    "reconcile",
    &["7D"],
    "Accruals basis: claim fuel tax credits in the BAS period in which the invoice for the fuel was received.",
    &FUEL,
);
pub(super) const WET_LABELS: Item = (
    "WET-LABELS",
    "wine_equalisation_tax",
    "labels",
    &["1C", "1D"],
    "Enter at 1C all WET payable for the period and at 1D WET refundable. Enter 0 at both if there is none.",
    &WET,
);
pub(super) const LCT_LABELS: Item = (
    "LCT-LABELS",
    "luxury_car_tax",
    "labels",
    &["1E", "1F"],
    "Enter at 1E all LCT payable for the period, including increasing adjustments, and at 1F LCT now refundable after a change of circumstances. Leave a label blank if there is nothing to report.",
    &LCT,
);
pub(super) const CLOSE: [Item; 2] = [
    (
        "RECORDS",
        "all",
        "records",
        &[],
        "Keep a copy of the BAS and the records used to prepare it, including calculation worksheets, for 5 years after they were prepared or obtained or the transactions completed, or the period of review if later. Keep them in writing in English, or readily convertible into English.",
        &CHECK,
    ),
    (
        "LODGE-AND-PAY",
        "all",
        "lodge",
        &[],
        "Lodge the original BAS and pay any amount owing by the due date above.",
        &CHECK,
    ),
];

pub(super) const NOT_COVERED: [&str; 9] = [
    "Figures: it takes, computes and checks no amount.",
    "Whether a registration, obligation, reporting method or accounting basis applies: each is taken as given.",
    "Annual GST reporting, the annual GST return and GST instalments.",
    "Activity statements without GST (instalment activity statements).",
    "PAYG or FBT instalments on a monthly BAS, and deferred BAS payers.",
    "Periods outside the 2026-27 program year and substituted accounting periods.",
    "Deferred GST on imports: the amount pre-filled at 7A and its credit at 1B.",
    "Withholder size and how often a withholder must report, less common GST transactions, and corrections of an earlier BAS.",
    "Lodging or paying.",
];
pub(super) const PRIVACY: &str =
    "It asks for and stores no client name, ABN, TFN or figure, and contacts no service.";
pub(super) const WEEKEND_RULE: &str = "A BAS due on a day that is not a business day may be lodged, and the amount owing paid, on the first business day after. A business day is any day other than a Saturday, a Sunday or a public holiday for the whole of any state, the Australian Capital Territory or the Northern Territory, so such a holiday moves the date for every taxpayer; the due dates above apply the 2026 and 2027 holiday tables.";
