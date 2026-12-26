// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Facts not established, balances that cannot be worked out and input that
//! cannot be read.

use div7a_loan_review::api::evaluate;
use serde_json::{Value, json};

use crate::{groups, input, loan, refusal, review, review_at, with};

/// A field, the JSON value that leaves it open and the code that names it.
const OPEN_FACTS: [(&str, &str, &str); 15] = [
    ("company_reference", r#""""#, "COMPANY_REFERENCE_UNKNOWN"),
    (
        "borrower_reference",
        r#""unknown""#,
        "BORROWER_REFERENCE_UNKNOWN",
    ),
    ("year_loan_made", "null", "YEAR_LOAN_MADE_UNKNOWN"),
    (
        "written_agreement",
        "null",
        "GATE_WRITTEN_AGREEMENT_UNKNOWN",
    ),
    (
        "terms_in_place_before_lodgment_day",
        r#""unknown""#,
        "GATE_LODGMENT_DAY_UNKNOWN",
    ),
    ("maximum_term_years", "null", "GATE_TERM_UNKNOWN"),
    (
        "secured_by_registered_mortgage_over_real_property",
        "null",
        "MAXIMUM_TERM_UNKNOWN",
    ),
    (
        "interest_rate_for_years_after_year_loan_made",
        "null",
        "GATE_INTEREST_UNKNOWN",
    ),
    (
        "dividend_under_s109d_apart_from_s109n",
        "null",
        "S109D_DIVIDEND_UNKNOWN",
    ),
    (
        "refinanced_or_extended",
        "null",
        "REFINANCED_OR_EXTENDED_UNKNOWN",
    ),
    (
        "refinanced_or_extended",
        "true",
        "TERMS_AFTER_REFINANCING_OR_EXTENSION_UNKNOWN",
    ),
    ("amount_of_loan", "null", "AMOUNT_OF_LOAN_UNKNOWN"),
    ("lodgment_day", r#""unknown""#, "LODGMENT_DAY_UNKNOWN"),
    ("repayments", "null", "REPAYMENTS_UNKNOWN"),
    ("repayments", r#""unknown""#, "REPAYMENTS_UNKNOWN"),
];

#[test]
fn a_missing_fact_is_named_and_stops_every_loan_it_could_change() {
    for (field, value, code) in OPEN_FACTS {
        let value: Value = serde_json::from_str(value).expect("JSON");
        let doubtful = with(loan("doubtful", "1000.00"), json!({field: value}));
        let other = with(
            loan("other", "1000.00"),
            json!({"borrower_reference": "B-2", "company_reference": "Other Pty Ltd"}),
        );
        let report = review("2025-26", vec![loan("sound", "1000.00"), doubtful, other]);
        let line = &report["constituent_loans"][1];
        assert_eq!(line["status"], "UNKNOWN", "{field}");
        assert_eq!(line["amalgamated_loan"], Value::Null, "{field}");
        let codes = line["reason_codes"].as_array().unwrap();
        assert!(codes.contains(&json!(code)), "{field}: {codes:?}");
        let group = &groups(&report)[0];
        assert_eq!(
            group["reason_codes"],
            json!(["CONSTITUENT_LOANS_UNKNOWN"]),
            "{field}"
        );
        assert!(group["reasons"][0].as_str().unwrap().contains("doubtful"));
        assert_eq!(group["verdict"], "UNKNOWN", "{field}");
        assert_eq!(group["amount_of_amalgamated_loan"], Value::Null, "{field}");
        assert_eq!(group["myr"], Value::Null, "{field}");
        // Another company's loan to another borrower is not in doubt.
        assert_eq!(groups(&report)[1]["verdict"], "MYR_SHORT", "{field}");
    }
}

#[test]
fn a_loan_made_before_1998_99_is_not_placed() {
    let old = json!({"year_loan_made": "1997-98", "lodgment_day": "1999-05-15"});
    let report = review("2025-26", vec![with(loan("old", "1000.00"), old)]);
    let codes = report["constituent_loans"][0]["reason_codes"]
        .as_array()
        .unwrap();
    assert!(
        codes.contains(&json!("LOAN_BEFORE_1998_99_UNKNOWN")),
        "{codes:?}"
    );
    assert!(groups(&report).is_empty());
}

#[test]
fn the_year_of_the_loan_and_earlier_have_an_amount_but_no_repayment() {
    for (year, code) in [
        ("2024-25", "REFUSED_YEAR_IS_YEAR_OF_LOAN"),
        ("2023-24", "REFUSED_YEAR_BEFORE_LOAN"),
    ] {
        let report = review(year, vec![loan("L-1", "1000.00")]);
        let group = &groups(&report)[0];
        assert_eq!(group["amount_of_amalgamated_loan"], "1000.00");
        assert_eq!(group["verdict"], "REFUSED");
        assert_eq!(group["reason_codes"], json!([code]));
        assert_eq!(group["myr"]["myr_required"], Value::Null);
    }
}

#[test]
fn a_balance_that_cannot_be_rolled_forward_is_unknown() {
    let overpaid = with(
        loan("L-1", "1000.00"),
        json!({"repayments": [{"date": "2026-06-01", "amount": "2000.00"}]}),
    );
    let report = review("2026-27", vec![overpaid]);
    let group = &groups(&report)[0];
    assert_eq!(group["verdict"], "UNKNOWN");
    assert_eq!(group["reason_codes"], json!(["UNPAID_BALANCE_UNKNOWN"]));
    let text = group["reasons"][0].as_str().unwrap();
    assert!(
        text.starts_with("In 2025-26, repayments total 2000.00, more than"),
        "{text}"
    );

    let old = with(
        loan("L-1", "1000.00"),
        json!({"year_loan_made": "2013-14", "lodgment_day": "2015-05-15"}),
    );
    let rates = [("2013-14", "0.0620"), ("2015-16", "0.0545")];
    let report = review_at("2015-16", vec![old], "gap", &rates);
    let group = &groups(&report)[0];
    assert_eq!(group["reason_codes"], json!(["BENCHMARK_RATE_UNKNOWN"]));
    assert!(group["reasons"][0].as_str().unwrap().contains("2014-15"));
}

/// Changes to one sound loan, and how the refusal continues after its place.
const UNREADABLE: [(&str, &str); 9] = [
    (r#"{"loan_id": " "}"#, " loan_id is required"),
    (r#"{"amount_of_loan": "0"}"#, " amount_of_loan is nil"),
    (r#"{"amount_of_loan": "-1"}"#, " amount_of_loan is '-1'"),
    (r#"{"repayments": "none"}"#, " repayments must be a list"),
    (
        r#"{"repayments": [{"date": "2024-06-30", "amount": "1.00"}]}"#,
        " repayments[0].date 2024-06-30 is outside 2024-25, the year the loan was made, or later",
    ),
    (
        r#"{"lodgment_day": "15 May 2026"}"#,
        " lodgment_day '15 May 2026' must be a date",
    ),
    (
        r#"{"lodgment_day": "2025-06-30"}"#,
        " lodgment_day 2025-06-30 is outside 2025-07-01 to 2026-06-30",
    ),
    (
        r#"{"lodgment_day": "2026-07-01"}"#,
        " lodgment_day 2026-07-01 is outside 2025-07-01 to 2026-06-30",
    ),
    (
        r#"{"written_agreement": "ture"}"#,
        " written_agreement is 'ture'",
    ),
];

#[test]
fn a_loan_it_cannot_read_is_refused() {
    for (changes, rest) in UNREADABLE {
        let changes = serde_json::from_str(changes).expect("JSON");
        let refused = refusal(json!([with(loan("L-1", "1000.00"), changes)]));
        let start = format!("constituent_loans[0]{rest}");
        assert!(refused.starts_with(&start), "{refused}");
    }
}

#[test]
fn a_list_it_cannot_read_is_refused() {
    let one = || loan("L-1", "1000.00");
    let cases = [
        (
            json!([]),
            "constituent_loans is empty; supply at least one loan",
        ),
        (json!({}), "constituent_loans must be a list"),
        (json!(["L-1"]), "constituent_loans[0] must be an object"),
        (
            json!([with(one(), json!({"amount": "1"}))]),
            "'amount' is not a field of constituent_loans[0]",
        ),
        (
            json!([one(), one()]),
            "constituent_loans[1] loan_id 'L-1' is already used",
        ),
        (
            json!([
                one(),
                with(loan("L-2", "1.00"), json!({"lodgment_day": "2026-02-28"}))
            ]),
            "constituent_loans[1] lodgment_day 2026-02-28 differs from 2026-05-15",
        ),
    ];
    for (loans, start) in cases {
        let refused = refusal(loans);
        assert!(refused.starts_with(start), "{refused}");
    }
    let mut both = input("2025-26", vec![one()]);
    both["rows"] = json!([]);
    let refused = evaluate("review-register", &both).unwrap_err();
    let start = "'rows' is not a field of a constituent loan review";
    assert!(refused.starts_with(start), "{refused}");
}
