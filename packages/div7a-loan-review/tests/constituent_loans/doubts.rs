// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Facts that look settled and are not: interest rates for later years, the
//! company's accounting period, days still to come and repayments that do not
//! fit their loan.

use div7a_loan_review::api::evaluate;
use serde_json::{Value, json};

use crate::{
    ato_loans, groups, input, loan, refusal, review, review_at, review_on, statuses, with,
};

const RATE: &str = "interest_rate_for_years_after_year_loan_made";

fn paid(day: &str, amount: &str) -> Value {
    json!({"repayments": [{"date": day, "amount": amount}]})
}

/// The one reason a loan or amalgamated loan has, checked to have `code`.
fn only_reason<'a>(line: &'a Value, code: &str) -> &'a str {
    assert_eq!(line["reason_codes"], json!([code]), "{line}");
    line["reasons"][0].as_str().expect("a reason")
}

fn caveats(report: &Value) -> String {
    let caveats = report["caveats"].as_array().expect("caveats");
    let caveats: Vec<&str> = caveats.iter().filter_map(Value::as_str).collect();
    caveats.join("\n")
}

/// s 109N(1)(b) speaks of the years after the loan year: 8.37% is below the
/// 2024-25 benchmark, 8.77%, and meets the 2025-26 one.
#[test]
fn a_rate_below_only_the_loan_years_benchmark_does_not_leave_the_loan_out() {
    let second = with(loan("L-2", "50000.00"), json!({RATE: "0.0837"}));
    let report = review("2025-26", vec![loan("L-1", "50000.00"), second.clone()]);
    assert_eq!(statuses(&report), [("L-1", "JOINED"), ("L-2", "UNKNOWN")]);
    let line = &report["constituent_loans"][1];
    let text = only_reason(line, "INTEREST_RATE_FOR_LATER_YEARS_UNKNOWN");
    assert!(
        text.contains("0.0837 is below the benchmark for 2024-25 (0.0877)"),
        "{text}"
    );
    assert!(
        text.contains("the rate payable for each year of income from 2025-26"),
        "{text}"
    );
    let group = &groups(&report)[0];
    assert_eq!(group["verdict"], "UNKNOWN");
    assert_eq!(group["amount_of_amalgamated_loan"], Value::Null);
    assert_eq!(group["myr"], Value::Null);
}

#[test]
fn another_failed_limb_or_a_rate_below_every_year_leaves_the_loan_out() {
    let second = with(loan("L-2", "50000.00"), json!({RATE: "0.0837"}));
    let failed = with(second.clone(), json!({"written_agreement": false}));
    let low = with(loan("low", "50000.00"), json!({RATE: "0.0836"}));
    let report = review_on(&json!("2026-12-27"), "2025-26", vec![failed, low]);
    assert_eq!(
        statuses(&report),
        [("L-2", "LEFT_OUT"), ("low", "LEFT_OUT")]
    );

    // A limb that is only open decides nothing and is named beside the rate.
    let open = with(second, json!({"written_agreement": null}));
    let report = review("2025-26", vec![open]);
    let codes = &report["constituent_loans"][0]["reason_codes"];
    let expected = json!([
        "GATE_WRITTEN_AGREEMENT_UNKNOWN",
        "INTEREST_RATE_FOR_LATER_YEARS_UNKNOWN"
    ]);
    assert_eq!(*codes, expected);
}

/// The opposite error: 8.37% meets the 2025-26 benchmark the gate reads and is
/// below the 2026-27 one, 8.77%.
#[test]
fn a_rate_below_a_later_years_benchmark_does_not_join_the_loan() {
    let made = |rate: &str| {
        with(
            loan("L-1", "50000.00"),
            json!({"year_loan_made": "2025-26", "lodgment_day": "2027-05-15", RATE: rate}),
        )
    };
    let report = review("2026-27", vec![made("0.0837")]);
    let line = &report["constituent_loans"][0];
    assert_eq!(line["gate"]["verdict"], "COMPLYING");
    let text = only_reason(line, "INTEREST_RATE_FOR_LATER_YEARS_UNKNOWN");
    assert!(
        text.contains("0.0837 is below the benchmark for 2026-27 (0.0877)"),
        "{text}"
    );
    assert!(groups(&report).is_empty());
    let report = review("2026-27", vec![made("0.0877")]);
    assert_eq!(statuses(&report), [("L-1", "JOINED")]);

    // A later year counts once `as_at` reaches it, whatever year is reviewed.
    let older = with(
        loan("L-1", "50000.00"),
        json!({"year_loan_made": "2019-20", "lodgment_day": "2021-05-15", RATE: "0.0537"}),
    );
    for (as_at, status) in [("2023-06-30", "JOINED"), ("2023-07-01", "UNKNOWN")] {
        let report = review_on(&json!(as_at), "2020-21", vec![older.clone()]);
        assert_eq!(statuses(&report), [("L-1", status)], "{as_at}");
    }
    // 3 years end in 2022-23, so no 2023-24 rate is payable; 3.5 reach it.
    for (term, status) in [("3", "JOINED"), ("3.5", "UNKNOWN")] {
        let short = with(older.clone(), json!({"maximum_term_years": term}));
        let report = review("2020-21", vec![short]);
        assert_eq!(statuses(&report), [("L-1", status)], "{term}");
    }
}

/// A 1-year loan still unpaid in the year reviewed is tested on that year too,
/// so it cannot join a 7-year loan on a rate below the benchmark.
#[test]
fn a_term_that_has_ended_does_not_hide_the_year_reviewed() {
    let made = json!({"year_loan_made": "2022-23", "lodgment_day": "2024-05-15", RATE: "0.0827"});
    let short = with(
        loan("L-2", "1000.00"),
        with(made.clone(), json!({"maximum_term_years": "1"})),
    );
    let long = with(loan("L-1", "1000.00"), with(made, json!({RATE: "0.0877"})));
    let report = review("2024-25", vec![long, short]);
    assert_eq!(statuses(&report), [("L-1", "JOINED"), ("L-2", "UNKNOWN")]);
    assert_eq!(groups(&report)[0]["verdict"], "UNKNOWN");
}

/// The ATO's worked example with the 2015-16 rate, 5.45%, entered for the
/// second loan. It is below the 2 earlier benchmarks and right for 2015-16, so
/// leaving the loan out would state 5,588.74 in place of the ATO's 10,079.
#[test]
fn a_rate_right_for_a_later_year_does_not_leave_the_loan_out() {
    let rates = [
        ("2013-14", "0.0620"),
        ("2014-15", "0.0595"),
        ("2015-16", "0.0545"),
    ];
    let mut loans = ato_loans(
        "2013-14",
        "2015-05-15",
        "2014-08-31",
        "2015-05-30",
        "0.0620",
    );
    loans[1][RATE] = json!("0.0545");
    let report = review_at("2015-16", loans, "falling", &rates);
    assert_eq!(
        statuses(&report),
        [("50,000", "JOINED"), ("25,000", "UNKNOWN")]
    );
    let line = &report["constituent_loans"][1];
    let text = only_reason(line, "INTEREST_RATE_FOR_LATER_YEARS_UNKNOWN");
    assert!(
        text.contains("2013-14 (0.0620), 2014-15 (0.0595). "),
        "{text}"
    );
    let group = &groups(&report)[0];
    assert_eq!(group["verdict"], "UNKNOWN");
    assert_eq!(group["myr"], Value::Null);
}

/// A loan made in 2022-23 at 8.27% meets that year's benchmark and the next
/// one, and is below the 2024-25 one, 8.77%.
#[test]
fn a_first_year_review_reads_every_benchmark_as_at_has_reached() {
    let made = json!({"year_loan_made": "2022-23", "lodgment_day": "2024-05-15", RATE: "0.0827"});
    let lent = with(loan("L-1", "50000.00"), made);
    for (as_at, status) in [("2024-06-30", "JOINED"), ("2026-12-27", "UNKNOWN")] {
        let report = review_on(&json!(as_at), "2023-24", vec![lent.clone()]);
        assert_eq!(statuses(&report), [("L-1", status)], "{as_at}");
    }
}

/// The table holds no 2027-28 benchmark, and `as_at` has reached that year.
#[test]
fn a_year_with_no_benchmark_is_named_and_leaves_no_loan_out() {
    let low = with(
        loan("L-2", "1000.00"),
        json!({RATE: "0.05", "borrower_reference": "B-2"}),
    );
    let loans = vec![loan("L-1", "1000.00"), low];
    let report = review("2025-26", loans.clone());
    assert_eq!(statuses(&report), [("L-1", "JOINED"), ("L-2", "UNKNOWN")]);
    let said = caveats(&report);
    for id in ["L-1", "L-2"] {
        let expected =
            format!("{id}: the rate was not compared with the benchmark for 2027-28, which");
        assert!(said.contains(&expected), "{said}");
    }
    let remedy = "Supply each with `override`, or check the agreement for each of those years.";
    assert!(said.contains(remedy), "{said}");
    let report = review_on(&json!("2027-06-30"), "2025-26", loans);
    assert_eq!(statuses(&report), [("L-1", "JOINED"), ("L-2", "LEFT_OUT")]);
    assert!(!caveats(&report).contains("was not compared"));
}

/// The company moves away from 30 June in 2025-26. An answer runs from the loan
/// year to the year reviewed, so both are true for 2024-25 and not for 2025-26.
#[test]
fn a_year_end_that_moves_after_the_year_reviewed_contradicts_nothing() {
    let earlier = json!({"year_loan_made": "2023-24", "lodgment_day": "2025-05-15"});
    let later = json!({"year_loan_made": "2025-26", "lodgment_day": "2027-05-15",
        "company_years_end_30_june": false});
    let loans = vec![
        with(loan("A", "50000.00"), earlier),
        with(loan("B", "50000.00"), later),
    ];
    let report = review("2024-25", loans.clone());
    assert_eq!(statuses(&report), [("A", "JOINED"), ("B", "UNKNOWN")]);
    assert_eq!(groups(&report)[0]["myr"]["myr_required"], "9857.98");

    // `refusal` reviews 2025-26, the year B was made.
    let refused = refusal(json!(loans));
    let expected = "is true for 'A', made in 2023-24, so every year from then to the year reviewed";
    assert!(refused.contains(expected), "{refused}");
}

#[test]
fn one_companys_accounting_periods_cannot_contradict() {
    let answer = |id: &str, made: Value, lodged: &str, ends: Value| {
        with(
            loan(id, "1000.00"),
            json!({"year_loan_made": made, "lodgment_day": lodged,
                "company_years_end_30_june": ends, "borrower_reference": id}),
        )
    };
    let earlier = |ends: Value| answer("L-1", json!("2023-24"), "2025-05-15", ends);
    let later = |ends: Value| answer("L-2", json!("2024-25"), "2026-05-15", ends);
    let same = |ends: Value| answer("L-3", json!("2024-25"), "2026-05-15", ends);
    let (yes, no) = (json!(true), json!(false));
    // The earlier loan's `true` covers the later loan's years, in either order.
    for loans in [
        json!([earlier(yes.clone()), later(no.clone())]),
        json!([later(no.clone()), earlier(yes.clone())]),
        json!([later(yes.clone()), same(no.clone())]),
    ] {
        let refused = refusal(loans);
        assert!(
            refused.contains("Which years of income of the company end on 30 June?"),
            "{refused}"
        );
    }
    // A company that moved to 30 June between the 2 loans, a blank answer, an
    // unknown year and another company contradict nothing.
    let other = with(
        later(no.clone()),
        json!({"company_reference": "Other Pty Ltd"}),
    );
    let undated = answer("L-4", json!(null), "2026-05-15", no.clone());
    for (loans, expected) in [
        (vec![earlier(no), later(yes.clone())], ["UNKNOWN", "JOINED"]),
        (
            vec![earlier(yes.clone()), later(json!(null))],
            ["JOINED", "UNKNOWN"],
        ),
        (vec![earlier(yes.clone()), undated], ["JOINED", "UNKNOWN"]),
        (vec![earlier(yes), other], ["JOINED", "UNKNOWN"]),
    ] {
        let report = review("2025-26", loans);
        let found: Vec<&str> = statuses(&report).iter().map(|(_, s)| *s).collect();
        assert_eq!(found, expected);
    }
}

/// The company's 2025-26 year ended on 31 December 2025, so the 1 March 2026
/// repayment fell in the year after the loan year and not in it.
#[test]
fn a_substituted_accounting_period_is_not_worked_out() {
    for (field, code) in [
        (json!(null), "COMPANY_YEARS_END_30_JUNE_UNKNOWN"),
        (json!(false), "SUBSTITUTED_ACCOUNTING_PERIOD_UNKNOWN"),
    ] {
        let lent = |changes: Value, repaid: Value| {
            let lent = with(with(loan("L-1", "50000.00"), changes), repaid);
            with(lent, json!({"company_years_end_30_june": field}))
        };
        let made = json!({"year_loan_made": "2025-26", "lodgment_day": "2026-07-15"});
        let report = review("2026-27", vec![lent(made, paid("2026-03-01", "20000.00"))]);
        only_reason(&report["constituent_loans"][0], code);
        assert!(groups(&report).is_empty());

        // The benchmark for its year may not be the table's, so a low rate
        // does not leave the loan out.
        let low = lent(json!({RATE: "0.05"}), json!({}));
        let report = review("2025-26", vec![low]);
        assert_eq!(statuses(&report), [("L-1", "UNKNOWN")]);

        // Days outside a year that starts on 1 July are not refused.
        let day = json!({"lodgment_day": "2025-06-15"});
        let report = review("2025-26", vec![lent(day, paid("2024-03-01", "1.00"))]);
        only_reason(&report["constituent_loans"][0], code);
    }
}

#[test]
fn a_lodgment_day_to_come_settles_nothing_but_a_loan_already_repaid() {
    let made = json!({"year_loan_made": "2025-26", "lodgment_day": "2027-05-15"});
    let lent = with(loan("L-1", "50000.00"), made);
    let line = |as_at: &str, loan: &Value| {
        let report = review_on(&json!(as_at), "2026-27", vec![loan.clone()]);
        report["constituent_loans"][0].clone()
    };
    for as_at in ["2026-12-27", "2027-05-14"] {
        let line = line(as_at, &lent);
        let text = only_reason(&line, "LODGMENT_DAY_TO_COME_UNKNOWN");
        assert!(
            text.contains(&format!("2027-05-15 is after as_at {as_at}")),
            "{text}"
        );
        assert_eq!(line["amount_unpaid_before_lodgment_day"], Value::Null);
    }
    assert_eq!(line("2027-05-15", &lent)["status"], "JOINED");

    // The agreement can still be put in writing.
    let unwritten = with(lent.clone(), json!({"written_agreement": false}));
    let early = line("2027-05-14", &unwritten);
    only_reason(&early, "LODGMENT_DAY_TO_COME_UNKNOWN");
    assert_eq!(line("2027-05-15", &unwritten)["status"], "LEFT_OUT");

    let repaid = line("2026-12-27", &with(lent, paid("2026-08-01", "50000.00")));
    only_reason(&repaid, "LEFT_OUT_REPAID_BEFORE_LODGMENT_DAY");
}

#[test]
fn a_year_that_has_not_ended_has_no_shortfall_yet() {
    let group = |as_at: &str, year: &str, amount: &str| {
        let lent = with(loan("L-1", "10000.00"), paid("2026-05-20", amount));
        let report = review_on(&json!(as_at), year, vec![lent]);
        let group = groups(&report)[0].clone();
        assert_eq!(group["amount_of_amalgamated_loan"], "10000.00");
        group
    };
    let short = group("2026-06-30", "2025-26", "1945.09");
    assert_eq!(short["verdict"], "UNKNOWN");
    assert_eq!(short["myr"], Value::Null);
    let text = only_reason(&short, "PAYMENTS_TO_END_OF_YEAR_UNKNOWN");
    assert!(
        text.contains("1945.09") && text.contains("1945.10"),
        "{text}"
    );
    let ended = group("2026-07-01", "2025-26", "1945.09");
    assert_eq!(ended["verdict"], "MYR_SHORT");
    // Payments already made are enough whatever follows.
    let met = group("2026-06-01", "2025-26", "1945.10");
    assert_eq!(met["verdict"], "MYR_MET");

    // The balance a year opens with needs the year before it to have ended.
    let early = group("2026-06-30", "2026-27", "1945.10");
    let text = only_reason(&early, "UNPAID_BALANCE_UNKNOWN");
    assert!(
        text.contains("2025-26 has not ended at 2026-06-30"),
        "{text}"
    );
    let opened = group("2026-07-01", "2026-27", "1945.10");
    only_reason(&opened, "PAYMENTS_TO_END_OF_YEAR_UNKNOWN");
}

#[test]
fn as_at_is_asked_for_and_no_repayment_comes_after_it() {
    let repaid = with(loan("L-1", "1000.00"), paid("2025-08-01", "1000.00"));
    for missing in [json!(null), json!(""), json!("unknown")] {
        let report = review_on(&missing, "2025-26", vec![repaid.clone()]);
        let line = &report["constituent_loans"][0];
        only_reason(line, "AS_AT_UNKNOWN");
        assert_eq!(line["amount_unpaid_before_lodgment_day"], Value::Null);
    }
    let mut late = input("2025-26", vec![repaid]);
    for (as_at, start) in [
        (
            "2025-07-31",
            "constituent_loans[0] repayments include 2025-08-01, after as_at 2025-07-31",
        ),
        ("31 July 2025", "as_at '31 July 2025' must be a date"),
    ] {
        late["as_at"] = json!(as_at);
        let refused = evaluate("review-register", &late).expect_err("refused");
        assert!(refused.starts_with(start), "{refused}");
    }
    late["as_at"] = json!("2025-08-01");
    assert!(evaluate("review-register", &late).is_ok());
}

#[test]
fn two_loans_of_unknown_years_can_have_different_lodgment_days() {
    let undated = |id: &str, day: &str| {
        let open = json!({"year_loan_made": null, "lodgment_day": day});
        with(loan(id, "1000.00"), open)
    };
    let loans = vec![undated("L-1", "2026-05-15"), undated("L-2", "2025-05-15")];
    let report = review("2025-26", loans);
    assert_eq!(statuses(&report), [("L-1", "UNKNOWN"), ("L-2", "UNKNOWN")]);
}

/// 10,000 too much on L-1 counts towards L-2 after the lodgment day and
/// towards nothing before it.
#[test]
fn more_repaid_than_lent_is_flagged_by_loan() {
    for (day, amount, payments) in [
        ("2026-05-20", "100000.00", "60000.00"),
        ("2026-05-01", "50000.00", "0.00"),
    ] {
        let over = with(loan("L-1", "50000.00"), paid(day, "60000.00"));
        let report = review("2025-26", vec![over, loan("L-2", "50000.00")]);
        let group = &groups(&report)[0];
        assert_eq!(group["amount_of_amalgamated_loan"], amount);
        assert_eq!(group["myr"]["payments_applied"], payments);
        let said = caveats(&report);
        assert!(
            said.contains("L-1: repayments of 60000.00 are recorded against the 50000.00 lent"),
            "{said}"
        );
        assert!(!said.contains("L-2: repayments"));
    }
    let exact = with(loan("L-1", "50000.00"), paid("2026-05-20", "50000.00"));
    assert!(!caveats(&review("2025-26", vec![exact])).contains("L-1: repayments"));
}

#[test]
fn a_loan_shown_as_repaid_may_have_met_interest() {
    let said = caveats(&review("2025-26", vec![loan("L-1", "1000.00")]));
    let expected = "a loan shown as repaid before the lodgment day may still be a constituent loan";
    assert!(said.contains(expected), "{said}");
}

/// 10,000 repaid in the loan year leaves 90,000 at 1 July 2025: a year's
/// interest at 8.37% is 7,533.00, and 90,000 over 6 years at 8.77% is 19,925.40
/// a year.
#[test]
fn a_repayment_in_the_loan_year_comes_off_before_interest_starts() {
    let lent = with(loan("L-1", "100000.00"), paid("2024-12-01", "10000.00"));
    let report = review("2026-27", vec![lent]);
    let group = &groups(&report)[0];
    assert_eq!(group["rollforward"][0]["interest"], "7533.00");
    assert_eq!(group["myr"]["myr_required"], "19925.40");
}

#[test]
fn a_loan_overpaid_before_the_lodgment_day_is_nil_and_left_out() {
    let over = with(loan("L-1", "1000.00"), paid("2026-05-01", "1500.00"));
    let line = &review("2025-26", vec![over])["constituent_loans"][0];
    only_reason(line, "LEFT_OUT_REPAID_BEFORE_LODGMENT_DAY");
    assert_eq!(line["amount_unpaid_before_lodgment_day"], "0.00");
}

#[test]
fn a_loan_made_late_in_1997_98_is_named() {
    let old = json!({"year_loan_made": "1997-98", "lodgment_day": "1999-05-15"});
    let report = review("2025-26", vec![with(loan("old", "1000.00"), old)]);
    let reasons = report["constituent_loans"][0]["reasons"].to_string();
    let expected = "from that day to 30 June 1998 is under the Division directly";
    assert!(reasons.contains(expected), "{reasons}");
}
