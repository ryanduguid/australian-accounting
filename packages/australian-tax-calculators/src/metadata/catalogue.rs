// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::Example;
use std::collections::HashMap;
use std::sync::LazyLock;

type Pair = (&'static str, &'static str);
type Fields = &'static [Pair];

enum Periods {
    Fixed(&'static [&'static str]),
    FromTable(fn() -> Vec<&'static str>),
}

pub(crate) struct Worksheet {
    kind: &'static str,
    periods: Periods,
    review: Pair,
    evidence: [&'static str; 4],
    required: &'static [Fields],
    optional: &'static [Fields],
    examples: &'static [(&'static str, Example)],
}

// A field name is also the public JSON key. Source order is part of the API.
macro_rules! fields {
    ($($name:ident: $value:expr),* $(,)?) => {
        &[$((stringify!($name), $value)),*]
    };
}

const NO_EVIDENCE: [&str; 4] = [""; 4];

const YEARS_2020_TO_2027: &[&str] = &[
    "2020-21", "2021-22", "2022-23", "2023-24", "2024-25", "2025-26", "2026-27",
];

const YEARS_2017_TO_2027: &[&str] = &[
    "2017-18", "2018-19", "2019-20", "2020-21", "2021-22", "2022-23", "2023-24", "2024-25",
    "2025-26", "2026-27",
];
const YEARS_2025_TO_2027: &[&str] = &["2025-26", "2026-27"];
const YEARS_2024_TO_2027: &[&str] = &["2024-25", "2025-26", "2026-27"];
const FBT_2026_TO_2027: &[&str] = &["2026", "2027"];
const YEARS_2022_TO_2027: &[&str] = &["2022-23", "2023-24", "2024-25", "2025-26", "2026-27"];

const GROSS_EARNINGS: &str =
    "AUD, gross earnings and allowances subject to withholding for the pay period";
const STANDARD_PAY_PERIOD: &str = "weekly, fortnightly or monthly";
const STANDARD_SCALE: &str = "integer 1, 2, 3, 5 or 6";
const WITHHOLDING_PAY_DATE: &str = "YYYY-MM-DD date the payment is made, within the income year, with study_loan true only; required with it for 2025-26, whose Schedule 8 coefficients apply from 24 September 2025";
const SCALE_FOUR_RESIDENCY: &str = "boolean, scale 4 only and required there: true for a payee who is a foreign resident, false for a resident";
const PAYG_PERIOD: &str = "weekly, fortnightly, monthly or quarterly";
const PAYG_SCALE: &str = "integer 1 to 6; scale 4 also needs foreign_resident";
const PAYG_INPUTS: Fields = fields! {
    earnings: GROSS_EARNINGS,
    pay_period: PAYG_PERIOD,
    scale: PAYG_SCALE,
};
const PAYG_OPTIONS: Fields = fields! {
    foreign_resident: SCALE_FOUR_RESIDENCY,
    tax_offsets: "AUD, scales 2, 5 and 6 only: the yearly total the payee claimed at the tax offsets questions on their Withholding declaration",
    medicare_adjustment_children: "integer from 0, scales 2 and 6 only, when the payee's Medicare levy variation declaration claims the adjustment (yes at question 10, and yes at question 9 or 12): the dependent children shown at question 12, or 0 for a spouse and no children",
    extra_pay_withholding: "boolean, weekly and fortnightly pays only: true when the financial year has 53 weekly or 27 fortnightly pays and the payee asked for the additional amount",
};
const SCHEDULE_FIVE: Fields = fields! {
    pay_period: STANDARD_PAY_PERIOD,
    scale: STANDARD_SCALE,
    study_loan: "boolean, whether the payee declared a study and training support loan debt; true adds the Schedule 8 component for the pay date to each table amount, for 2026-27 and, except in Method B(i), 2025-26 pays made from 24 September 2025",
};
const INCOME_TEST_FIELDS: Fields = fields! {
    taxable_income: "AUD, whole dollars: taxable income, including any assessable FHSS released amount (nil for a loss)",
    assessable_fhss_released_amount: "AUD: the amount ITAA 1997 s 313-20 includes in assessable income for released FHSS amounts",
    family_trust_distribution_amounts: "AUD: amounts on which family trust distribution tax was paid that ITAA 1936 Sch 2F s 271-105(1) kept out of assessable income",
    reportable_fringe_benefits_section_57a: "AUD: reportable fringe benefits amounts from employers exempt from FBT under FBTAA s 57A (return item IT1, label N)",
    reportable_fringe_benefits_other: "AUD: reportable fringe benefits amounts from every other employer (return item IT1, label W)",
    reportable_employer_super_contributions: "AUD: reportable employer superannuation contributions (return item IT2)",
    deductible_personal_super_contributions: "AUD: personal superannuation contributions deducted under ITAA 1997 Subdivision 290-C (return item D12)",
    excess_concessional_contributions: "AUD: excess concessional contributions for the corresponding financial year (ITAA 1997 s 291-20)",
    net_financial_investment_loss: "AUD: deductions attributable to financial investments less the gross income from them, nil if none (return item IT5)",
    net_rental_property_loss: "AUD: deductions attributable to rental property less the gross income from it, nil if none (return item IT6)",
    tax_free_government_pensions: "AUD: tax free pensions or benefits under A New Tax System (Family Assistance) Act 1999 Sch 3 cl 7 as in force for the year (return item IT3)",
    target_foreign_income: "AUD: target foreign income under A New Tax System (Family Assistance) Act 1999 Sch 3 cl 5, including exempt foreign employment income (return item IT4)",
    exempt_foreign_employment_income: "AUD: income exempt under ITAA 1936 s 23AF or 23AG less the losses and outgoings, other than capital ones, incurred in deriving it (HESA s 154-5(4) and (5))",
    child_support_paid: "AUD: deductible child maintenance expenditure under A New Tax System (Family Assistance) Act 1999 Sch 3 cl 8 (return item IT7)",
    assessable_income: "AUD: assessable income, including any assessable FHSS released amount and excess concessional contributions",
    business_deductions: "AUD: deductions the person is entitled to as a result of carrying on a business",
    residency: "full_year_resident; part_year_resident, working_holiday_maker and foreign_resident are refused",
};

mod administration;
mod business_tax;
mod capital_allowances;
mod capital_gains;
mod contributions;
mod cross_border;
mod excise;
mod financial_planning;
mod financial_reporting;
mod fringe_benefits;
mod goods_and_services;
mod lending;
mod other_benefits;
mod other_withholding;
mod payroll;
mod payroll_withholding;
mod personal_income;
mod property;
mod remuneration;
mod retirement;
mod social_security;
mod state_taxes;
mod tax_offsets;

pub(crate) use {
    administration::*, business_tax::*, capital_allowances::*, capital_gains::*, contributions::*,
    cross_border::*, excise::*, financial_planning::*, financial_reporting::*, fringe_benefits::*,
    goods_and_services::*, lending::*, other_benefits::*, other_withholding::*, payroll::*,
    payroll_withholding::*, personal_income::*, property::*, remuneration::*, retirement::*,
    social_security::*, state_taxes::*, tax_offsets::*,
};

impl Worksheet {
    pub(crate) fn accepts(&self, key: &str) -> bool {
        self.required
            .iter()
            .chain(self.optional)
            .any(|group| group.iter().any(|&(name, _)| name == key))
    }
}

fn sheets() -> impl Iterator<Item = &'static Worksheet> {
    crate::api::sheets::ALL.iter().map(|entry| entry.details)
}

fn worksheet(kind: &str) -> Option<&'static Worksheet> {
    static BY_NAME: LazyLock<HashMap<&str, &Worksheet>> =
        LazyLock::new(|| sheets().map(|record| (record.kind, record)).collect());
    BY_NAME.get(kind).copied()
}

/// `SUPPORTED_PERIODS[kind]`.
pub fn supported_periods(kind: &str) -> Vec<&'static str> {
    match worksheet(kind).map(|row| &row.periods) {
        Some(Periods::Fixed(years)) => years.to_vec(),
        Some(Periods::FromTable(periods)) => periods(),
        None => Vec::new(),
    }
}

/// `SOURCE_REVIEWS[kind]`: (checked, passage).
pub fn source_review(kind: &str) -> Pair {
    worksheet(kind).map_or(("", ""), |row| row.review)
}

/// `LIBRARY_EVIDENCE[kind]`: document, paragraphs, reviewed, checked.
pub fn library_evidence(kind: &str) -> [Pair; 4] {
    let [document, paragraphs, reviewed, checked] =
        worksheet(kind).map_or(NO_EVIDENCE, |row| row.evidence);
    [
        ("document", document),
        ("paragraphs", paragraphs),
        ("reviewed", reviewed),
        ("checked", checked),
    ]
}

/// Inputs a worksheet takes but does not require, with their units.
pub fn optional_inputs(kind: &str) -> Vec<Pair> {
    worksheet(kind).map_or_else(Vec::new, |row| row.optional.concat())
}

/// `INPUT_UNITS[kind]`, in the Python dict's order.
pub fn input_units(kind: &str) -> Vec<Pair> {
    worksheet(kind).map_or_else(Vec::new, |row| row.required.concat())
}

/// `EXAMPLES[kind]`, in the Python dict's order.
pub fn examples(kind: &str) -> Vec<(&'static str, Example)> {
    worksheet(kind).map_or_else(Vec::new, |row| row.examples.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_sheet_resolves_to_its_own_record() {
        for sheet in sheets() {
            assert!(
                std::ptr::eq(worksheet(sheet.kind).unwrap(), sheet),
                "{}",
                sheet.kind
            );
        }
    }

    #[test]
    fn unknown_worksheet_has_no_metadata() {
        let unknown = "not_a_worksheet";
        assert!(supported_periods(unknown).is_empty());
        assert_eq!(source_review(unknown), ("", ""));
        assert_eq!(
            library_evidence(unknown),
            [
                ("document", ""),
                ("paragraphs", ""),
                ("reviewed", ""),
                ("checked", "")
            ]
        );
        assert!(input_units(unknown).is_empty());
        assert!(optional_inputs(unknown).is_empty());
        assert!(examples(unknown).is_empty());
    }
}
