// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

/// The inputs of the 3 commands Pension Rate Calculator A works out.
const PENSION_ARGS: &[(&str, Kind)] = &[
    ("date", Raw),
    ("relationship", Raw),
    ("homeowner", Raw),
    ("ordinary_income", Dec),
    ("financial_assets", Dec),
    ("assets", Dec),
    ("facts", Json),
    ("year", Raw),
    ("scope_confirmed", Raw),
];

pub(super) const HELP_TO_BUY: Worksheet = worksheet! {
    annual "help-to-buy" => help_to_buy(HelpToBuyArgs) {
        area, property, purchase_price: Dec, agreed_percentage: Dec, deposit: Dec,
        lender_valuation: Dec, applicants, taxable_income: Dec, application_date, facts: Json,
    }
};

pub(super) const HELP_TO_BUY_REVIEW: Worksheet = worksheet! {
    annual "help-to-buy-review" => help_to_buy_review(HelpToBuyReviewArgs) {
        applicants, taxable_income: Dec, previous_taxable_income: Dec, share_percentage: Dec,
        property_value: Dec, capacity_to_repay, repayment_triggers_lmi,
    }
};

pub(super) const HOME_GUARANTEE: Worksheet = worksheet! {
    annual "home-guarantee" => home_guarantee(HomeGuaranteeArgs) {
        stream, area, issue_date, property_value: Dec, loan_amount: Dec, borrowers,
        facts: Json,
    }
};

pub(super) const AGE_PENSION: Worksheet = Worksheet {
    name: "age-pension",
    params: PENSION_ARGS,
    run: pension,
};

pub(super) const FTB_PART_A: Worksheet = worksheet! {
    annual "ftb-part-a" => ftb_part_a(FtbPartAArgs) {
        children_under_13, children_13_plus, adjusted_taxable_income: Dec, income_support,
        energy_supplement, facts: Json,
    }
};

pub(super) const FTB_PART_B: Worksheet = worksheet! {
    annual "ftb-part-b" => ftb_part_b(FtbPartBArgs) {
        relationship, youngest_child_age, adjusted_taxable_income: Dec,
        partner_adjusted_taxable_income: Dec, income_support, grandparent, energy_supplement,
        facts: Json,
    }
};

pub(super) const RENT_ASSISTANCE: Worksheet = worksheet! {
    annual "rent-assistance" => rent_assistance(RentAssistanceArgs) {
        date, situation, fortnightly_rent: Dec, facts: Json,
    }
};

pub(super) const JOBSEEKER_PAYMENT: Worksheet = worksheet! {
    annual "jobseeker-payment" => jobseeker_payment(JobseekerPaymentArgs) {
        date, situation, pharmaceutical_allowance, ordinary_income: Dec, partner,
        partner_income: Dec, facts: Json,
    }
};

pub(super) const DISABILITY_SUPPORT_PENSION: Worksheet = Worksheet {
    name: "disability-support-pension",
    params: PENSION_ARGS,
    run: pension,
};

pub(super) const CARER_PAYMENT: Worksheet = Worksheet {
    name: "carer-payment",
    params: PENSION_ARGS,
    run: pension,
};

pub(super) const SALARY_DIVIDEND: Worksheet = worksheet! {
    annual "salary-dividend" => owner_pay_split(SalaryDividendArgs) {
        profit: Dec, base_rate_entity, salary: Dec, other_taxable_income: Dec,
    }
};

fn pension(sheet: &Worksheet, v: &Value) -> Result<Value> {
    let a = sheet.arguments(v)?;
    let command = sheet.name;
    let args = engine::AgePensionArgs {
        date: &a[0],
        relationship: &a[1],
        homeowner: &a[2],
        ordinary_income: &a[3],
        financial_assets: &a[4],
        assets: &a[5],
        facts: &a[6],
        year: &a[7],
        scope_confirmed: &a[8],
    };
    match command {
        "age-pension" => engine::age_pension(&args),
        "carer-payment" => engine::carer_payment(&args),
        _ => engine::disability_support_pension(&args),
    }
    .map_err(engine_error)
}
