// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Tests for packages/div7a-loan-review/workbooks/div7a-loan-review.xlsx.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;

use super::xlsx::{
    Cell, Decimal, Workbook, as_decimal, as_i64, assert_clean_workbook, json_field, opt_str,
    parse_csv, repo, str_or_empty,
};

const WORKBOOK_ENGINE_VERSION: &str = "1.0.0";
const SHEETS: [&str; 6] = [
    "Start Here",
    "Register",
    "Rates",
    "Summary",
    "Review Checks",
    "Sources & Version",
];
const YEAR: &str = "2026-27";
const YEAR_HELPERS: [&str; 2] = ["Year_made_text", "Year_tested_text"];

fn root() -> PathBuf {
    repo().join("packages/div7a-loan-review")
}

fn open_workbook() -> Workbook {
    Workbook::open(&root().join("workbooks/div7a-loan-review.xlsx"))
}

fn refusal_reason(code: &str) -> &'static str {
    match code {
        "REFUSED_GATE_NOT_COMPLYING" => {
            "s 109N gate is NOT_COMPLYING, so s 109E produces no repayment figure"
        }
        "REFUSED_GATE_UNKNOWN" => "s 109N gate is UNKNOWN, so s 109E produces no repayment figure",
        "REFUSED_GATE_BENCHMARK_YEAR_MISMATCH" => "gate benchmark year differs from year_loan_made",
        "REFUSED_YEAR_IS_YEAR_OF_LOAN" => {
            "year of income is the year the loan was made (s 109E(1)(a), s 109P)"
        }
        "REFUSED_YEAR_BEFORE_LOAN" => "loan made after the year of income",
        "REFUSED_REMAINING_TERM_NOT_POSITIVE" => "nil remaining term under s 109E(6)",
        "REFUSED_REMAINING_TERM_ABOVE_MAXIMUM_TERM" => {
            "remaining term longer than the s 109N(3) maximum term"
        }
        "REFUSED_REMAINING_TERM_ABOVE_LOAN_TERM" => "remaining term longer than maximum_term_years",
        "REFUSED_REMAINING_TERM_ABOVE_TERM_LESS_YEARS_ELAPSED" => {
            "remaining term longer than maximum_term_years less the years since the loan year (s 109E(6))"
        }
        "REFUSED_BENCHMARK_RATE_NOT_POSITIVE" => "nil benchmark rate",
        other => panic!("unmapped refusal reason code: {other}"),
    }
}

#[test]
fn workbook_is_macro_free_and_carries_no_build_path() {
    let book = open_workbook();
    assert_clean_workbook(
        &book,
        &SHEETS,
        &[
            "Status",
            "Gate_verdict",
            "MYR_verdict",
            "Shortfall",
            "Guard",
            "Input_problem",
        ],
    );
}

#[test]
fn cached_values_were_calculated_by_desktop_excel() {
    let book = open_workbook();
    let sources = book.sheet("Sources & Version");
    assert_eq!(opt_str(sources.at("B2")), Some(WORKBOOK_ENGINE_VERSION));
    assert!(str_or_empty(sources.at("B3")).starts_with("Excel "));
    assert_eq!(opt_str(book.sheet("Summary").at("B2")), Some(YEAR));
    let checks = book.sheet("Review Checks");
    assert_eq!(
        opt_str(checks.at("B9")),
        Some("REVIEW"),
        "shipped sample loans are flagged"
    );
    assert_eq!(as_i64(checks.at("C9")), Some(14));
    assert_eq!(opt_str(checks.at("B10")), Some("REVIEW"));
    assert_eq!(opt_str(book.sheet("Start Here").at("A11")), Some("REVIEW"));
    let caveat = str_or_empty(checks.at("A13"));
    assert!(caveat.contains("Interest-floor interpretation unresolved"));
    assert!(caveat.contains("COMPLYING does not establish"));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven Division 7A workbook contract test"
)]
fn mixed_sample_matches_the_engine_line_by_line() {
    let book = open_workbook();
    let csv_text = std::fs::read_to_string(root().join("examples/sample_loans_mixed.csv")).unwrap();
    let sample_rows = parse_csv(&csv_text, false);
    let report: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("tests/data/workbook-sample.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(json_field(&report, "year_of_income").as_str(), Some(YEAR));

    let reg_rows = book.sheet("Register").named_rows();
    let got_ids: Vec<&str> = reg_rows
        .iter()
        .map(|row| opt_str(row["loan_id"]).unwrap())
        .collect();
    let expected_ids: Vec<&str> = sample_rows
        .iter()
        .map(|row| row["loan_id"].as_str())
        .collect();
    assert_eq!(got_ids, expected_ids);

    let got: BTreeMap<&str, _> = reg_rows
        .iter()
        .map(|row| (opt_str(row["loan_id"]).unwrap(), row))
        .collect();

    for line in json_field(&report, "lines").as_array().unwrap() {
        let loan_id = json_field(line, "loan_id").as_str().unwrap();
        let row = got[loan_id];
        assert_eq!(
            opt_str(row["Status"]),
            json_field(line, "status").as_str(),
            "{loan_id}"
        );
        let gate = json_field(line, "gate");
        let myr = json_field(line, "myr");
        assert_eq!(
            opt_str(row["Gate_verdict"]),
            if gate.is_null() {
                None
            } else {
                json_field(gate, "verdict").as_str()
            }
        );
        assert_eq!(
            as_decimal(row["Max_term_allowed"]),
            if gate.is_null() {
                None
            } else {
                json_field(gate, "maximum_term_years_allowed")
                    .as_str()
                    .map(Decimal::parse)
            },
            "{loan_id}"
        );
        assert_eq!(
            opt_str(row["MYR_verdict"]),
            if myr.is_null() {
                None
            } else {
                json_field(myr, "verdict").as_str()
            }
        );
        if myr.is_null() {
            continue;
        }
        if json_field(myr, "verdict").as_str() == Some("REFUSED") {
            let reason = refusal_reason(
                json_field(myr, "reason_codes").as_array().unwrap()[0]
                    .as_str()
                    .unwrap(),
            );
            assert_eq!(opt_str(row["MYR_reason"]), Some(reason), "{loan_id}");
        }
        for (column, key) in [
            ("Term_used", "remaining_term_years_used"),
            ("MYR_required", "myr_required"),
            ("Shortfall", "shortfall"),
            ("Exposure", "experimental_deemed_dividend_exposure"),
        ] {
            let expected = json_field(myr, key).as_str().map(Decimal::parse);
            assert_eq!(as_decimal(row[column]), expected, "{loan_id} {column}");
        }
    }

    let summary = book.sheet("Summary");
    let mut got_summary: BTreeMap<&str, Option<&Cell>> = BTreeMap::new();
    for r in 7..16 {
        let key = opt_str(summary.cell(r, 1)).unwrap();
        got_summary.insert(key, summary.cell(r, 2));
    }
    assert_eq!(
        as_i64(got_summary.remove("rows_reviewed").unwrap()),
        json_field(&report, "rows_reviewed").as_i64()
    );
    assert_eq!(
        as_decimal(got_summary.remove("experimental_total_exposure").unwrap()),
        json_field(&report, "experimental_total_exposure")
            .as_str()
            .map(Decimal::parse)
    );
    let report_summary = json_field(&report, "summary").as_object().unwrap();
    assert_eq!(got_summary.len(), report_summary.len());
    for (key, value) in report_summary {
        assert_eq!(
            as_i64(got_summary[key.as_str()]),
            value.as_i64(),
            "summary {key}"
        );
    }
}

#[test]
fn rates_sheet_matches_the_frozen_table() {
    let book = open_workbook();
    let csv_text = std::fs::read_to_string(root().join("data/benchmark_rates.csv")).unwrap();
    let table = parse_csv(&csv_text, true);
    let want: BTreeMap<String, Decimal> = table
        .into_iter()
        .map(|row| (row["year_of_income"].clone(), Decimal::parse(&row["rate"])))
        .collect();

    let ws = book.sheet("Rates");
    let last_row = ws.table("tblRates").last_row();
    let mut got = BTreeMap::new();
    for row in 2..=last_row {
        let year = opt_str(ws.cell(row, 1)).unwrap().to_owned();
        let rate = as_decimal(ws.cell(row, 2)).unwrap();
        got.insert(year, rate);
    }
    assert_eq!(got, want);
}

#[test]
fn the_summary_year_selector_grows_with_the_rates_table() {
    let book = open_workbook();
    assert_eq!(
        book.defined_name("RateYears"),
        Some("tblRates[year_of_income]")
    );
    let formulas: Vec<&str> = book
        .sheet("Summary")
        .data_validations()
        .iter()
        .filter(|(sqref, _)| sqref.split_whitespace().any(|part| part == "B2"))
        .flat_map(|(_, formulas)| formulas.iter().map(String::as_str))
        .collect();
    assert_eq!(formulas, vec!["RateYears"]);
}

#[test]
fn input_columns_are_text_or_validated_so_pasted_values_stay_inert() {
    let book = open_workbook();
    let ws = book.sheet("Register");
    for column in ["loan_id", "year_loan_made", "out_of_scope_reason"] {
        let col = ws.col_index(column) + 1;
        assert_eq!(ws.cell(2, col).unwrap().number_format, "@", "{column}");
    }
    let guard_col = ws.col_index("Guard") + 1;
    let guard = ws.cell(2, guard_col).unwrap().formula.as_deref().unwrap();
    assert!(guard.contains("ISFORMULA("), "{guard}");
    assert!(!ws.is_protected(), "pasting extends the table");
    assert!(book.sheet("Summary").is_protected());
    assert!(book.sheet("Review Checks").is_protected());
}

#[test]
fn year_helpers_extend_the_table_without_moving_public_columns() {
    let book = open_workbook();
    let ws = book.sheet("Register");
    let titles = ws.titles();
    assert!(titles.len() >= 2);
    assert_eq!(&titles[titles.len() - 2..], &YEAR_HELPERS);
    assert_eq!(ws.col_index("Status"), 14);
    assert_eq!(ws.col_index("Gate_verdict"), 23);
    assert_eq!(ws.col_index("Max_term_allowed"), 24);
    assert_eq!(ws.col_index("Input_problem"), 34);

    let table = ws.table("tblLoans");
    let hidden = ws.hidden_col_ranges();
    for helper in YEAR_HELPERS {
        let column = ws.col_index(helper) + 1;
        assert!(
            hidden
                .iter()
                .any(|&(min, max)| min <= column && column <= max),
            "{helper}"
        );
        assert!(
            table.columns[column - 1].calculated_formula.is_some(),
            "{helper}"
        );
        for row in 2..=ws.max_row() {
            let cell = ws.cell(row, column).unwrap();
            assert!(cell.formula.is_some(), "{helper} row {row}");
        }
    }
}
