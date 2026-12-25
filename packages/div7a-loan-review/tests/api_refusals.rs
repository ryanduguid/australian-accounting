// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! What `api::evaluate` refuses: input of the wrong shape or type, named by
//! the field at fault, before any rule runs.

use div7a_loan_review::api::evaluate;
use serde_json::{Value, json};

fn refusal(command: &str, input: Value) -> String {
    evaluate(command, &input).expect_err(command)
}

#[test]
fn input_that_is_not_an_object_is_refused() {
    for input in [json!([1]), json!("x"), json!(null)] {
        assert_eq!(
            refusal("parse-year", input.clone()),
            "input must be a JSON object",
            "{input}"
        );
    }
}

#[test]
fn an_unknown_command_is_named() {
    assert_eq!(
        refusal("no-such-command", json!({})),
        "unknown command no-such-command"
    );
}

#[test]
fn gate_facts_of_the_wrong_type_name_their_field() {
    let gate = |facts: Value| refusal("complying-loan-gate", json!({ "facts": facts }));
    assert_eq!(
        gate(json!({ "secured_by_registered_mortgage_over_real_property": "yes" })),
        "secured_by_registered_mortgage_over_real_property must be a boolean or null"
    );
    assert_eq!(
        gate(json!({ "interest_rate_for_years_after_year_loan_made": 8.77 })),
        "interest_rate_for_years_after_year_loan_made must be a string or null"
    );
}

#[test]
fn repayment_facts_of_the_wrong_type_name_their_field() {
    let myr = |facts: Value| refusal("minimum-yearly-repayment", json!({ "facts": facts }));
    assert_eq!(
        myr(json!({ "amalgamated_loan_unpaid_at_end_of_previous_year": 1000 })),
        "amalgamated_loan_unpaid_at_end_of_previous_year must be a string or null"
    );
    assert_eq!(
        myr(json!({ "gate_result": { "verdict": "COMPLYING", "reasons": "none" } })),
        "reasons must be a list of strings"
    );
}

#[test]
fn register_input_of_the_wrong_shape_is_refused() {
    assert_eq!(
        refusal(
            "review-register",
            json!({ "year_of_income": "2024-25", "rows": { "loan_id": "L1" } })
        ),
        "rows must be a list"
    );
    assert_eq!(
        refusal("load-rows", json!({ "path": "register.csv" })),
        "needed is required"
    );
}

#[test]
fn a_register_row_with_a_bad_year_loan_made_names_the_row_and_column() {
    let refused = refusal(
        "minimum-yearly-repayment",
        json!({ "year_of_income": "2026-27", "mapping": { "year_loan_made": "soon" } }),
    );
    assert!(refused.starts_with("row year_loan_made"), "{refused}");
}

#[test]
fn a_command_that_reads_a_file_needs_its_path() {
    assert_eq!(refusal("load-override", json!({})), "path must be a string");
}

#[test]
fn a_signalling_nan_term_is_refused_as_a_decimal_signal() {
    let refused = refusal("statutory-remaining-term", json!({ "supplied": "sNaN" }));
    assert!(refused.starts_with("decimal."), "{refused}");
}

#[test]
fn myr_amount_refuses_missing_and_invalid_decimal_text() {
    assert_eq!(
        refusal("minimum-yearly-repayment-amount", json!({})),
        "principal is required"
    );
    assert_eq!(
        refusal(
            "minimum-yearly-repayment-amount",
            json!({ "principal": "not-a-number", "rate": "0.0877", "remaining_term": "5" })
        ),
        "decimal.InvalidOperation"
    );
}

#[test]
fn a_balance_above_the_money_ceiling_is_refused() {
    let refused = refusal(
        "minimum-yearly-repayment",
        json!({ "facts": {
            "year_of_income": "2026-27",
            "year_loan_made": "2023-24",
            "amalgamated_loan_unpaid_at_end_of_previous_year": "9E+999999",
            "remaining_term_years": "0",
            "payments_applied_during_the_year": "0",
            "gate_result": { "verdict": "COMPLYING", "benchmark_year_used": "2023-24",
                             "reasons": [], "caveats": [] },
        } }),
    );
    assert!(
        refused.contains("amounts cannot exceed 1000000000000.00 AUD"),
        "{refused}"
    );
}

#[test]
fn gate_facts_validate_rate_term_and_coverage() {
    let base = |override_key: &str, value: Value| {
        let mut facts = json!({
            "written_agreement": true,
            "terms_in_place_before_lodgment_day": true,
            "maximum_term_years": "7",
            "secured_by_registered_mortgage_over_real_property": false,
            "security_coverage_at_first_made": null,
            "interest_rate_for_years_after_year_loan_made": "0.0877",
            "year_loan_made": "2026-27",
        });
        facts[override_key] = value;
        json!({ "facts": facts })
    };
    let ok = evaluate(
        "complying-loan-gate",
        &base(
            "interest_rate_for_years_after_year_loan_made",
            json!("0.0877"),
        ),
    )
    .expect("valid gate facts");
    assert_eq!(ok["verdict"], "COMPLYING");

    for (key, value, needle) in [
        (
            "interest_rate_for_years_after_year_loan_made",
            json!("7.5"),
            "above 1",
        ),
        (
            "interest_rate_for_years_after_year_loan_made",
            json!("-0.01"),
            "cannot be negative",
        ),
        (
            "interest_rate_for_years_after_year_loan_made",
            json!("NaN"),
            "nan and infinity",
        ),
        ("maximum_term_years", json!("-1"), "cannot be negative"),
        (
            "security_coverage_at_first_made",
            json!("-0.5"),
            "cannot be negative",
        ),
    ] {
        let err = refusal("complying-loan-gate", base(key, value));
        assert!(err.contains(needle), "{key}: {err}");
    }
}

#[test]
fn myr_facts_validate_money_and_term_bounds() {
    let base = |key: &str, value: Value| {
        let mut facts = json!({
            "year_of_income": "2026-27", "year_loan_made": "2023-24",
            "amalgamated_loan_unpaid_at_end_of_previous_year": "100000.00",
            "remaining_term_years": "5", "payments_applied_during_the_year": "100000.00",
            "gate_result": { "verdict": "COMPLYING", "benchmark_year_used": "2023-24",
                             "reasons": [], "caveats": [] },
        });
        facts[key] = value;
        json!({ "facts": facts })
    };
    let bal = "amalgamated_loan_unpaid_at_end_of_previous_year";
    let pay = "payments_applied_during_the_year";
    assert_eq!(
        evaluate("minimum-yearly-repayment", &base(bal, json!("100000.00")))
            .expect("valid myr facts")["verdict"],
        "MYR_MET"
    );
    for (key, value, needle) in [
        (bal, json!("-100.00"), "negative amount"),
        (pay, json!("-1.00"), "negative amount"),
        (bal, json!("1000000000000.01"), "cannot exceed"),
        (pay, json!("1000000000000.01"), "cannot exceed"),
        (bal, json!("100.001"), "2 decimal places"),
        (pay, json!("10.005"), "2 decimal places"),
        ("remaining_term_years", json!("-1"), "cannot be negative"),
        ("maximum_term_years", json!("-1"), "cannot be negative"),
    ] {
        let err = refusal("minimum-yearly-repayment", base(key, value));
        assert!(err.contains(needle), "{key}: {err}");
    }
}
