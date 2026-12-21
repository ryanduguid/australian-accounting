// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Tests for packages/payday-super-checker/workbooks/payday-super-checker.xlsx.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use chrono::NaiveDate;
use serde_json::Value;

use super::xlsx::{
    Decimal, Workbook, as_date, as_decimal, as_i64, assert_clean_workbook, json_field, opt_str,
    repo, str_or_empty,
};

const WORKBOOK_ENGINE_VERSION: &str = "1.0.0";
const SHEETS: [&str; 9] = [
    "Start Here",
    "Register",
    "Events",
    "Codes",
    "Holidays",
    "GIC",
    "Summary",
    "Review Checks",
    "Sources & Version",
];
const EXPOSED: [&str; 2] = ["LATE", "UNPAID"];

fn root() -> PathBuf {
    repo().join("packages/payday-super-checker")
}

fn open_workbook() -> Workbook {
    Workbook::open(&root().join("workbooks/payday-super-checker.xlsx"))
}

#[test]
fn workbook_is_macro_free_and_carries_no_build_path() {
    let book = open_workbook();
    assert_clean_workbook(
        &book,
        &SHEETS,
        &[
            "Own_due",
            "Final_due",
            "Verdict",
            "NEC",
            "SGC_high",
            "Guard",
            "Row_problem",
        ],
    );
}

#[test]
fn charge_estimate_is_withheld_past_the_gic_table() {
    let book = open_workbook();
    let lines = book.sheet("Register").table("tblLines");
    for column in [
        "NEC",
        "NEC_r",
        "Uplift_best",
        "Uplift_worst",
        "SGC_low",
        "SGC_high",
    ] {
        let formula = lines
            .column(column)
            .and_then(|col| col.calculated_formula.as_deref())
            .unwrap_or_else(|| panic!("missing calculated column {column:?}"));
        assert!(formula.contains(r#"[Past_gic_table]]=1,"","#), "{column}");
    }
    let ws = book.sheet("GIC");
    let last_row = ws.table("tblGic").last_row();
    let bases: BTreeSet<Option<&str>> =
        (2..=last_row).map(|row| opt_str(ws.cell(row, 5))).collect();
    assert_eq!(bases, BTreeSet::from([Some("known")]));
}

#[test]
fn cached_values_were_calculated_by_desktop_excel() {
    let book = open_workbook();
    let sources = book.sheet("Sources & Version");
    assert_eq!(opt_str(sources.at("B2")), Some(WORKBOOK_ENGINE_VERSION));
    assert!(str_or_empty(sources.at("B3")).starts_with("Excel "));
    let summary = book.sheet("Summary");
    assert_eq!(
        as_date(summary.at("B2")),
        NaiveDate::from_ymd_opt(2026, 8, 10)
    );
    assert_eq!(opt_str(summary.at("B4")), Some("N"));
    let checks = book.sheet("Review Checks");
    assert_eq!(opt_str(checks.at("B16")), Some("BLOCKED"));
    assert_eq!(opt_str(checks.at("B4")), Some("BLOCKED"));
    assert_eq!(opt_str(book.sheet("Start Here").at("A11")), Some("BLOCKED"));
}

#[test]
fn summary_does_not_total_withheld_estimates_as_zero() {
    let book = open_workbook();
    let summary = book.sheet("Summary");
    for coord in ["B18", "B19", "B20"] {
        let formula = summary.at(coord).unwrap().formula.as_deref().unwrap();
        assert!(formula.contains("tblLines[Past_gic_table]"), "{coord}");
        assert!(formula.contains(r#""Not assessed""#), "{coord}");
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven payday super workbook contract test"
)]
fn sample_matches_the_engine_line_by_line() {
    let book = open_workbook();
    let engine: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("tests/data/workbook-sample.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(json_field(&engine, "as_at").as_str(), Some("2026-08-10"));
    assert_eq!(
        json_field(&engine, "transition_allocation_confirmed").as_bool(),
        Some(true)
    );

    let rows = book.sheet("Register").named_rows();
    let expected_rows = json_field(&engine, "rows").as_array().unwrap();
    assert_eq!(rows.len(), expected_rows.len());
    for (row_idx, (row, result)) in rows.iter().zip(expected_rows).enumerate() {
        let row_num = row_idx + 2;
        let record_key = json_field(result, "employee_id").as_str().unwrap();
        assert!(
            opt_str(row["employee_id"]) == Some(record_key),
            "row {row_num} id mismatch"
        );
        let verdict = json_field(result, "verdict").as_str().unwrap();
        assert_eq!(opt_str(row["Verdict"]), Some(verdict), "row {row_num}");
        assert_eq!(
            opt_str(row["Pathway"]),
            json_field(result, "pathway").as_str(),
            "row {row_num}"
        );
        let due = json_field(result, "final_due")
            .as_str()
            .map(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap());
        assert_eq!(as_date(row["Final_due"]), due, "row {row_num}");
        assert_eq!(
            str_or_empty(row["Unassessable_between"]),
            json_field(result, "unassessable_between").as_str().unwrap(),
            "row {row_num}"
        );
        if !EXPOSED.contains(&verdict) {
            assert!(opt_str(row["Shortfall_r"]).is_none(), "row {row_num}");
            continue;
        }
        assert_eq!(
            as_i64(row["Days_late"]),
            json_field(result, "days_late").as_i64(),
            "row {row_num}"
        );
        assert_eq!(
            opt_str(row["Lateness_basis"]),
            json_field(result, "lateness_basis").as_str(),
            "row {row_num}"
        );
        for (col_idx, (column, key)) in [
            ("Shortfall_r", "shortfall"),
            ("NEC_r", "nec"),
            ("Uplift_best", "up_low"),
            ("Uplift_worst", "up_high"),
            ("SGC_low", "low"),
            ("SGC_high", "high"),
        ]
        .into_iter()
        .enumerate()
        {
            let want = Decimal::parse(json_field(result, key).as_str().unwrap());
            assert_eq!(
                as_decimal(row[column]),
                Some(want),
                "row {row_num} field {col_idx}"
            );
        }
    }

    let summary = book.sheet("Summary");
    let mut counts = BTreeMap::new();
    for r in 10..16 {
        let key = opt_str(summary.cell(r, 1)).unwrap().to_owned();
        let val = as_i64(summary.cell(r, 2)).unwrap();
        counts.insert(key, val);
    }
    let engine_summary = json_field(&engine, "summary");
    let expected_counts: BTreeMap<String, i64> = json_field(engine_summary, "counts")
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_i64().unwrap()))
        .collect();
    assert_eq!(counts, expected_counts);
    assert_eq!(
        as_i64(summary.at("B16")),
        json_field(engine_summary, "exposed").as_i64()
    );
    assert_eq!(
        as_decimal(summary.at("B19")),
        Some(Decimal::parse(
            json_field(engine_summary, "low").as_str().unwrap()
        ))
    );
    assert_eq!(
        as_decimal(summary.at("B20")),
        Some(Decimal::parse(
            json_field(engine_summary, "high").as_str().unwrap()
        ))
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven payday super workbook edge-case test"
)]
fn holiday_and_gic_tables_match_the_shipped_data() {
    let book = open_workbook();
    let calendar: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("data/business_days.json")).unwrap(),
    )
    .unwrap();
    let mut want: Vec<NaiveDate> = json_field(&calendar, "non_business_days")
        .as_array()
        .unwrap()
        .iter()
        .filter(|h| {
            !json_field(h, "provisional").as_bool().unwrap()
                && json_field(h, "date").as_str().unwrap() >= "2026-01-01"
        })
        .map(|h| {
            NaiveDate::parse_from_str(json_field(h, "date").as_str().unwrap(), "%Y-%m-%d").unwrap()
        })
        .collect();
    want.sort();

    let ws = book.sheet("Holidays");
    let last_row = ws.table("tblHolidays").last_row();
    let mut got: Vec<NaiveDate> = (2..=last_row)
        .map(|row| as_date(ws.cell(row, 1)).unwrap())
        .collect();
    got.sort();
    assert_eq!(got, want);

    assert_eq!(
        as_date(book.sheet("Summary").at("B6")),
        Some(
            NaiveDate::parse_from_str(
                json_field(&calendar, "verified_until").as_str().unwrap(),
                "%Y-%m-%d"
            )
            .unwrap()
        )
    );

    let gic: Value =
        serde_json::from_str(&std::fs::read_to_string(root().join("data/gic_rates.json")).unwrap())
            .unwrap();
    let known: Vec<(NaiveDate, NaiveDate, Decimal)> = json_field(&gic, "quarters")
        .as_array()
        .unwrap()
        .iter()
        .map(|q| {
            (
                NaiveDate::parse_from_str(json_field(q, "from").as_str().unwrap(), "%Y-%m-%d")
                    .unwrap(),
                NaiveDate::parse_from_str(json_field(q, "to").as_str().unwrap(), "%Y-%m-%d")
                    .unwrap(),
                Decimal::parse(json_field(q, "annual_pct").as_str().unwrap()),
            )
        })
        .collect();

    let gic_ws = book.sheet("GIC");
    let mut got_gic = Vec::new();
    for row in 2..=gic_ws.max_row() {
        if opt_str(gic_ws.cell(row, 5)) == Some("known") {
            got_gic.push((
                as_date(gic_ws.cell(row, 1)).unwrap(),
                as_date(gic_ws.cell(row, 2)).unwrap(),
                as_decimal(gic_ws.cell(row, 3)).unwrap(),
            ));
        }
    }
    assert_eq!(got_gic, known);
}

#[test]
fn input_columns_are_formatted_so_pasted_values_stay_inert() {
    let book = open_workbook();
    let ws = book.sheet("Register");
    let emp_col = ws.col_index("employee_id") + 1;
    let pay_col = ws.col_index("payment_date") + 1;
    let guard_col = ws.col_index("Guard") + 1;
    assert_eq!(ws.cell(2, emp_col).unwrap().number_format, "@");
    let date_format = &ws.cell(2, pay_col).unwrap().number_format;
    assert_eq!(date_format.replace('\\', ""), "yyyy-mm-dd");
    let guard = ws.cell(2, guard_col).unwrap().formula.as_deref().unwrap();
    assert!(guard.contains("ISFORMULA("), "{guard}");
    assert!(!ws.is_protected(), "pasting extends the table");

    let events = book.sheet("Events");
    let ev_emp = events.col_index("employee_id") + 1;
    let ev_date = events.col_index("event_date") + 1;
    assert_eq!(events.cell(2, ev_emp).unwrap().number_format, "@");
    let ev_date_fmt = &events.cell(2, ev_date).unwrap().number_format;
    assert_eq!(ev_date_fmt.replace('\\', ""), "yyyy-mm-dd");
    assert!(!events.is_protected(), "pasting extends the table");
    assert!(book.sheet("Summary").is_protected());
    assert!(book.sheet("Review Checks").is_protected());
}
