// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `review-register` with `constituent_loans`: which loans s 109E(3) joins,
//! which it leaves out, and what stops a figure. The ATO's worked example and
//! ATO ID 2010/82 are replayed with their own rates; every other loan is
//! fabricated, with its expected figures worked apart from the engine in exact
//! fractions.

mod doubts;
mod unestablished;

use div7a_loan_review::api::evaluate;
use serde_json::{Value, json};

/// An unsecured 7-year loan made in 2024-25 on s 109N terms, nothing repaid.
fn loan(id: &str, amount: &str) -> Value {
    json!({
        "loan_id": id,
        "company_reference": "Example Pty Ltd",
        "borrower_reference": "B-1",
        "company_years_end_30_june": true,
        "year_loan_made": "2024-25",
        "written_agreement": true,
        "terms_in_place_before_lodgment_day": true,
        "maximum_term_years": "7",
        "secured_by_registered_mortgage_over_real_property": false,
        "security_coverage_at_first_made": null,
        "interest_rate_for_years_after_year_loan_made": "0.0877",
        "dividend_under_s109d_apart_from_s109n": true,
        "refinanced_or_extended": false,
        "amount_of_loan": amount,
        "lodgment_day": "2026-05-15",
        "repayments": [],
    })
}

fn with(mut loan: Value, changes: Value) -> Value {
    for (key, value) in changes.as_object().expect("changes") {
        loan[key] = value.clone();
    }
    loan
}

/// Every year of income the tests review has ended at `as_at`.
fn input(year: &str, loans: Vec<Value>) -> Value {
    json!({"year_of_income": year, "as_at": "2027-07-01", "constituent_loans": loans})
}

fn review(year: &str, loans: Vec<Value>) -> Value {
    evaluate("review-register", &input(year, loans)).expect("reviewed")
}

/// The review with its facts current to `as_at`.
fn review_on(as_at: &Value, year: &str, loans: Vec<Value>) -> Value {
    let mut input = input(year, loans);
    input["as_at"] = as_at.clone();
    evaluate("review-register", &input).expect("reviewed")
}

fn refusal(loans: Value) -> String {
    let input = json!({"year_of_income": "2025-26", "constituent_loans": loans});
    evaluate("review-register", &input).expect_err("refused")
}

/// Reviews with a rate override holding `rates`, written to a file of its own.
fn review_at(year: &str, loans: Vec<Value>, name: &str, rates: &[(&str, &str)]) -> Value {
    let path = std::env::temp_dir().join(format!("div7a-{name}-{}.json", std::process::id()));
    let entries: Vec<Value> = rates
        .iter()
        .map(|(year, rate)| json!({"year_of_income": year, "rate": rate, "rba_month": "test"}))
        .collect();
    let last = rates.last().expect("a rate").0;
    let over = json!({"verified_until": last, "citation": "test", "rates": entries});
    std::fs::write(&path, over.to_string()).expect("override written");
    let mut input = input(year, loans);
    input["override"] = json!(path.to_str().expect("UTF-8 path"));
    let result = evaluate("review-register", &input);
    std::fs::remove_file(&path).expect("override removed");
    result.expect("reviewed")
}

fn statuses(report: &Value) -> Vec<(&str, &str)> {
    let lines = report["constituent_loans"].as_array().expect("lines");
    lines
        .iter()
        .map(|l| {
            (
                l["loan_id"].as_str().unwrap(),
                l["status"].as_str().unwrap(),
            )
        })
        .collect()
}

fn groups(report: &Value) -> &Vec<Value> {
    report["amalgamated_loans"].as_array().expect("groups")
}

/// The ATO's loans: $50,000 and $25,000, unsecured, 7 years, $20,000 repaid on
/// the first before the lodgment day and $8,000 split between them after it.
fn ato_loans(made: &str, lodged: &str, first: &str, second: &str, rate: &str) -> Vec<Value> {
    let terms = json!({
        "year_loan_made": made,
        "lodgment_day": lodged,
        "interest_rate_for_years_after_year_loan_made": rate,
    });
    let share = json!({"date": second, "amount": "4000.00"});
    vec![
        with(
            with(loan("50,000", "50000.00"), terms.clone()),
            json!({"repayments": [{"date": first, "amount": "20000.00"}, share.clone()]}),
        ),
        with(
            with(loan("25,000", "25000.00"), terms),
            json!({"repayments": [share]}),
        ),
    ]
}

/// ATO, 'Loans by private companies' (last updated 2 July 2026, read
/// 27 December 2026), the linked examples from 'amount of amalgamated loan not
/// repaid by the end of the income year when the loan is made' to 'calculate
/// the minimum yearly repayment for the subsequent income year (2016)':
/// https://www.ato.gov.au/businesses-and-organisations/corporate-tax-measures-and-assurance/private-company-benefits-division-7a-dividends/in-detail/division-7a-loans
/// The page gives 5.95% and 5.45%. It does not give the 2013-14 rate; the one
/// here only lets the gate run and moves no figure.
#[test]
fn the_atos_worked_example() {
    let rates = [
        ("2013-14", "0.0620"),
        ("2014-15", "0.0595"),
        ("2015-16", "0.0545"),
    ];
    let loans = || {
        ato_loans(
            "2013-14",
            "2015-05-15",
            "2014-08-31",
            "2015-05-30",
            "0.0620",
        )
    };

    let first = review_at("2014-15", loans(), "ato-2015", &rates);
    let group = &groups(&first)[0];
    assert_eq!(group["constituent_loans"], json!(["50,000", "25,000"]));
    // 'The amount of the amalgamated loan not repaid by the end of the 2014
    // income year is $55,000.'
    assert_eq!(group["amount_of_amalgamated_loan"], "55000.00");
    assert_eq!(group["myr"]["remaining_term_years_used"], "7");
    // '$28,000 exceeds $9,835, there is no shortfall'.
    assert_eq!(group["myr"]["myr_required"], "9834.92");
    assert_eq!(group["myr"]["payments_applied"], "28000.00");
    assert_eq!(group["verdict"], "MYR_MET");

    let second = review_at("2015-16", loans(), "ato-2016", &rates);
    let group = &groups(&second)[0];
    // '$50,430 ($75,000 principal + $3,430 interest - $28,000 repayments)'.
    assert_eq!(group["rollforward"][0]["interest"], "3429.64");
    let myr = &group["myr"];
    assert_eq!(
        myr["amalgamated_loan_unpaid_at_end_of_previous_year"],
        "50429.64"
    );
    assert_eq!(myr["remaining_term_years_used"], "6");
    // 'at least $10,079'.
    assert_eq!(myr["myr_required"], "10078.96");
    assert_eq!(group["verdict"], "MYR_SHORT");
}

/// ATO ID 2010/82, the same loans made in 2008-09, at the 5.75% it gives for
/// 2009-10: 'the amount of the amalgamated loan is $55,000', the repayment
/// $9,765.05 (cents dropped from 9,765.0566; this engine rounds half up) and
/// the payments $28,000, the $20,000 before the lodgment day included.
/// https://www.ato.gov.au/law/view/document?docid=AID/AID201082/00001
#[test]
fn ato_id_2010_82() {
    let loans = ato_loans(
        "2008-09",
        "2010-05-15",
        "2009-08-31",
        "2010-05-30",
        "0.0945",
    );
    let rates = [("2008-09", "0.0945"), ("2009-10", "0.0575")];
    let report = review_at("2009-10", loans, "ato-id", &rates);
    let group = &groups(&report)[0];
    assert_eq!(group["amount_of_amalgamated_loan"], "55000.00");
    assert_eq!(group["myr"]["myr_required"], "9765.06");
    assert_eq!(group["myr"]["payments_applied"], "28000.00");
    assert_eq!(group["verdict"], "MYR_MET");
}

/// One loan is an amalgamated loan of one constituent loan (s 109E(3), 'one or
/// more loans'), with the repayment a register row gives.
#[test]
fn a_single_loan_gives_the_register_rows_repayment() {
    let single = with(
        loan("L-1", "10000.00"),
        json!({"repayments": [{"date": "2026-06-01", "amount": "1945.09"}]}),
    );
    let report = review("2025-26", vec![single.clone()]);
    let mut row = single;
    for key in [
        "dividend_under_s109d_apart_from_s109n",
        "refinanced_or_extended",
        "amount_of_loan",
        "lodgment_day",
        "repayments",
    ] {
        row.as_object_mut().unwrap().remove(key);
    }
    let row = with(
        row,
        json!({
            "amalgamated_loan_unpaid_at_end_of_previous_year": "10000.00",
            "remaining_term_years": "7",
            "payments_applied_during_the_year": "1945.09",
        }),
    );
    let register = evaluate(
        "review-register",
        &json!({"year_of_income": "2025-26", "rows": [row]}),
    )
    .unwrap();
    let line = &register["lines"][0];
    let mut myr = groups(&report)[0]["myr"].clone();
    assert_eq!(myr["loan_id"], "amalgamated loan 1");
    myr["loan_id"] = json!("L-1");
    assert_eq!(myr, line["myr"]);
    assert_eq!(report["constituent_loans"][0]["gate"], line["gate"]);
    // 10,000 at 8.37% over 7 years is 1,945.10: a cent short.
    assert_eq!(myr["shortfall"], "0.01");
}

/// Different agreed terms join, on the longest; a repayment before the
/// lodgment day comes off the amount and still counts in the year it was made.
#[test]
fn loans_of_one_year_join_whatever_term_was_agreed() {
    let loans = || {
        vec![
            with(
                loan("L-1", "60000.00"),
                json!({"repayments": [{"date": "2025-10-01", "amount": "10000.00"}]}),
            ),
            with(loan("L-2", "40000.00"), json!({"maximum_term_years": "5"})),
        ]
    };
    let first = review("2025-26", loans());
    assert_eq!(statuses(&first), [("L-1", "JOINED"), ("L-2", "JOINED")]);
    let line = &first["constituent_loans"][0];
    assert_eq!(line["amount_unpaid_before_lodgment_day"], "50000.00");
    assert_eq!(line["amalgamated_loan"], 1);
    assert_eq!(groups(&first).len(), 1);
    let group = &groups(&first)[0];
    assert_eq!(group["amount_of_amalgamated_loan"], "90000.00");
    assert_eq!(group["longest_constituent_term_years"], "7");
    assert_eq!(group["myr"]["myr_required"], "17505.87");
    assert_eq!(group["myr"]["shortfall"], "7505.87");

    // 100,000 for 92 days and 90,000 for 273 at 8.37% is 7,743.97.
    let second = review("2026-27", loans());
    let group = &groups(&second)[0];
    let myr = &group["myr"];
    assert_eq!(group["rollforward"][0]["interest"], "7743.97");
    assert_eq!(group["rollforward"][0]["benchmark_rate"], "0.0837");
    assert!(group["rollforward"][0]["benchmark_provenance"].is_object());
    assert_eq!(
        myr["amalgamated_loan_unpaid_at_end_of_previous_year"],
        "97743.97"
    );
    assert_eq!(myr["myr_required"], "21639.86");
}

#[test]
fn year_maximum_term_company_and_borrower_each_separate_loans() {
    let secured = json!({
        "maximum_term_years": "25",
        "secured_by_registered_mortgage_over_real_property": true,
        "security_coverage_at_first_made": "1.20",
    });
    let earlier = json!({"year_loan_made": "2023-24", "lodgment_day": "2025-05-15"});
    let report = review(
        "2025-26",
        vec![
            loan("unsecured", "40000.00"),
            with(loan("secured", "200000.00"), secured),
            with(loan("earlier", "1000.00"), earlier),
            with(
                loan("company", "1000.00"),
                json!({"company_reference": "Other Pty Ltd"}),
            ),
            with(
                loan("borrower", "1000.00"),
                json!({"borrower_reference": "B-2"}),
            ),
            loan("unsecured 2", "20000.00"),
        ],
    );
    let found: Vec<(&Value, &str, &str, &str)> = groups(&report)
        .iter()
        .map(|g| {
            (
                &g["constituent_loans"],
                g["maximum_term_years_allowed"].as_str().unwrap(),
                g["myr"]["remaining_term_years_used"].as_str().unwrap(),
                g["myr"]["myr_required"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        found[0],
        (&json!(["unsecured", "unsecured 2"]), "7", "7", "11670.58")
    );
    assert_eq!(found[1], (&json!(["secured"]), "25", "25", "19331.41"));
    // Made a year earlier, so a year less is left (s 109E(6)(b)).
    assert_eq!((found[2].0, found[2].2), (&json!(["earlier"]), "6"));
    assert_eq!(found[3].0, &json!(["company"]));
    assert_eq!(found[4].0, &json!(["borrower"]));
    assert_eq!(found.len(), 5);
}

#[test]
fn a_loan_that_fails_a_condition_is_left_out_and_says_why() {
    let repaid = |day: &str| json!({"repayments": [{"date": day, "amount": "5000.00"}]});
    let report = review_on(
        &json!("2026-12-27"),
        "2025-26",
        vec![
            loan("stays", "30000.00"),
            with(loan("repaid before", "5000.00"), repaid("2026-05-14")),
            with(loan("repaid on the day", "5000.00"), repaid("2026-05-15")),
            with(
                loan("no agreement", "7000.00"),
                json!({"written_agreement": false}),
            ),
            with(
                loan("low rate", "7000.00"),
                json!({"interest_rate_for_years_after_year_loan_made": "0.05",
                    "amount_of_loan": null, "borrower_reference": "unknown"}),
            ),
            with(
                loan("excluded", "7000.00"),
                json!({"dividend_under_s109d_apart_from_s109n": false}),
            ),
        ],
    );
    let lines = report["constituent_loans"].as_array().unwrap();
    let codes: Vec<&Value> = lines.iter().map(|line| &line["reason_codes"]).collect();
    let expected = json!([
        [],
        ["LEFT_OUT_REPAID_BEFORE_LODGMENT_DAY"],
        [],
        ["LEFT_OUT_NOT_ON_S109N_TERMS"],
        ["LEFT_OUT_NOT_ON_S109N_TERMS"],
        ["LEFT_OUT_NO_S109D_DIVIDEND"],
    ]);
    assert_eq!(json!(codes), expected);
    let reason = lines[3]["reasons"][0].as_str().unwrap();
    assert!(
        reason.contains("s 109D(1AA)") && reason.contains("no written agreement"),
        "{reason}"
    );
    assert_eq!(statuses(&report)[3], ("no agreement", "LEFT_OUT"));
    assert_eq!(groups(&report).len(), 1);
    let group = &groups(&report)[0];
    assert_eq!(
        group["constituent_loans"],
        json!(["stays", "repaid on the day"])
    );
    assert_eq!(group["amount_of_amalgamated_loan"], "35000.00");
    // The left-out loans' repayments are not payments on this loan.
    assert_eq!(group["myr"]["payments_applied"], "5000.00");
}

/// 150.00 at 8.37% over one year is 162.555, taken up; 6.5 years less one is
/// 5.5, taken up to 6 (s 109E(6)).
#[test]
fn a_half_cent_and_a_part_year_round_up() {
    let one_year = with(loan("L-1", "150.00"), json!({"maximum_term_years": "1"}));
    let report = review("2025-26", vec![one_year]);
    assert_eq!(groups(&report)[0]["myr"]["myr_required"], "162.56");

    let part = with(
        loan("L-1", "10000.00"),
        json!({"maximum_term_years": "6.5"}),
    );
    let report = review("2026-27", vec![part]);
    let myr = &groups(&report)[0]["myr"];
    assert_eq!(myr["remaining_term_years_used"], "6");
    assert_eq!(myr["myr_required"], "2213.93");
}

/// s 109E(1)(b): a one-year loan of 1,000 repaid on 1 August 2025 with 31
/// days' interest of 7.11 is under the 1,083.70 the formula gives, but it is
/// repaid at the end of the year. A cent less leaves some of it unpaid.
#[test]
fn a_loan_repaid_by_the_end_of_the_year_has_no_shortfall() {
    for (paid, verdict, codes) in [
        (
            "1007.11",
            "REFUSED",
            json!(["REFUSED_LOAN_REPAID_AT_END_OF_YEAR"]),
        ),
        (
            "1010.00",
            "REFUSED",
            json!(["REFUSED_LOAN_REPAID_AT_END_OF_YEAR"]),
        ),
        ("1007.10", "MYR_SHORT", json!([])),
    ] {
        // The lodgment day comes first, so the repayment does not leave it out.
        let early = with(
            loan("L-1", "1000.00"),
            json!({"maximum_term_years": "1", "lodgment_day": "2025-07-31",
                "repayments": [{"date": "2025-08-01", "amount": paid}]}),
        );
        let report = review("2025-26", vec![early]);
        let group = &groups(&report)[0];
        assert_eq!(group["verdict"], verdict, "{paid}");
        assert_eq!(group["reason_codes"], codes, "{paid}");
    }
    // The same in the second year after the loan year, on the rolled balance.
    let later = with(
        loan("L-1", "1000.00"),
        json!({"maximum_term_years": "2",
            "repayments": [{"date": "2026-07-01", "amount": "1000.00"}]}),
    );
    let report = review("2026-27", vec![later]);
    assert_eq!(groups(&report)[0]["verdict"], "REFUSED");
}

/// The README's example command, read from the README.
#[test]
fn the_readme_example_gives_the_figures_it_states() {
    let readme = include_str!("../../README.md");
    let section = readme
        .split("## Amalgamated loans from constituent loans\n")
        .nth(1)
        .expect("the section");
    let example = section.split('\'').nth(1).expect("the quoted input");
    let input: Value = serde_json::from_str(example).expect("JSON");
    let report = evaluate("review-register", &input).expect("reviewed");
    let group = &groups(&report)[0];
    assert_eq!(group["amount_of_amalgamated_loan"], "50000.00");
    assert_eq!(group["myr"]["myr_required"], "9725.48");
    let prose = section.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(prose.contains(
        "an amalgamated loan of 50000.00 and, for 2025-26, a minimum yearly repayment of 9725.48"
    ));
}
