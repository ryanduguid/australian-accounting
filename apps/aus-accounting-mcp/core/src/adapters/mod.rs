// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Translation only. All statutory calculation and provenance belong to engines.
#[path = "../../../src/adapters/benchmarks.rs"]
mod benchmarks;
#[path = "../../../src/business_identifiers.rs"]
mod business;
mod div7a;
pub mod freshness;
#[path = "../../../src/adapters/lodgment.rs"]
mod lodgment;
mod money;
mod payday;
mod payday_upcoming;
#[path = "../../../src/adapters/reviewed_rates.rs"]
mod reviewed_rates;
pub mod tax;

use serde_json::{Value, json};

pub fn evaluate(name: &str, input: &Value) -> Result<Value, String> {
    match name {
        "refuse_div7a" => Ok(json!({"ok":false,"available":false,"reviewed_engine":true,
            "code":"ERR_POLICY_DIV7A_SCOPE_REFUSED",
            "reason":"The reviewed div7a-loan-review engine covers s 109N loan terms, s 109N(2) benchmark rates and s 109E minimum yearly repayments for an operator-supplied amalgamated loan. It does not form amalgamated loans, classify repayments under s 109R, model unpaid present entitlements, distributable surplus, interposed entities, debt forgiveness or the Commissioner's discretion. Those matters remain refused."})),
        "get_div7a_benchmark_rate" => div7a::rate(input),
        "review_div7a_loan" => div7a::loan(input),
        "calculate_tax_worksheet" => tax::calculate(input),
        "describe_tax_worksheet" => tax::describe(input),
        "get_data_freshness" => freshness::report(input),
        "get_lodgment_due_dates" => lodgment::evaluate(input),
        "get_reviewed_rate" => reviewed_rates::lookup(input),
        "validate_abn" => Ok(business::check_abn(input["abn"].as_str().unwrap())),
        "validate_acn" => Ok(business::check_acn(input["acn"].as_str().unwrap())),
        "list_ato_benchmark_industries" => benchmarks::list(input),
        "get_ato_benchmarks" => benchmarks::compare(input),
        "calc_payday_super_deadline" => payday::evaluate(input),
        "upcoming_super_deadlines" => payday_upcoming::evaluate(input),
        _ => Err(format!(
            "{name}: native migration is incomplete; use the existing Python server"
        )),
    }
}

pub(super) fn valid_day(day: &str, field: &str) -> Result<(), String> {
    jiff::civil::Date::strptime("%Y-%m-%d", day)
        .ok()
        // Exactly YYYY-MM-DD: the parser alone also takes signs, spaces and short fields.
        .filter(|date| date.year() > 0 && date.to_string() == day)
        .map(|_| ())
        .ok_or_else(|| {
            format!(
                "{field}: {} is not a YYYY-MM-DD date",
                div7a_loan_review::raw::Raw::text(day).py_repr()
            )
        })
}
