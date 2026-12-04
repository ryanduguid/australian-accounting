// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The JSON commands refuse input of the wrong shape with a message naming
//! the key, and decode base64 with its whole alphabet.

use payday_super_checker::api::evaluate;
use serde_json::{Value, json};

fn refused(command: &str, input: Value) -> String {
    evaluate(command, &input).expect_err(command)
}

#[test]
fn input_that_is_not_an_object_or_a_known_command_is_refused() {
    assert_eq!(
        refused("parse-amount", json!([])),
        "the JSON input must be an object"
    );
    assert_eq!(
        refused("no-such-command", json!({})),
        "unknown command no-such-command"
    );
}

#[test]
fn keys_of_the_wrong_type_are_named() {
    let cases = [
        (
            "load-profiles",
            json!({"role": 5}),
            "role must be a string or null",
        ),
        (
            "detect-profile",
            json!({"headers": "a", "role": "payroll"}),
            "headers must be a list of strings",
        ),
        (
            "detect-profile",
            json!({"headers": [1], "role": "payroll"}),
            "headers must be a list of strings",
        ),
        (
            "render-csv",
            json!({"lines": 5}),
            "lines must be a list of contribution lines",
        ),
        (
            "compute-due",
            json!({"line": 5}),
            "a contribution line must be an object",
        ),
        (
            "join",
            json!({"payroll_rows": 5, "super_rows": []}),
            "payroll_rows must be a list",
        ),
        (
            "parse-report-snapshot",
            json!({"data_b64": "@@@@"}),
            "data_b64 must be base64",
        ),
    ];
    for (command, input, message) in cases {
        assert_eq!(refused(command, input), message, "{command}");
    }
}

#[test]
fn a_line_with_events_that_are_not_a_list_is_refused() {
    let line = json!({
        "employee_id": "E1",
        "qe_day": "2026-07-28",
        "sg_amount": "100.00",
        "events": 5,
    });
    assert_eq!(
        refused("compute-due", json!({"line": line})),
        "events must be a list of events"
    );
}

#[test]
fn a_holiday_whose_provisional_flag_is_not_a_boolean_is_refused() {
    let holiday = json!({
        "day": "2026-01-01",
        "name": "New Year's Day",
        "jurisdictions": ["NAT"],
        "provisional": "no",
    });
    let input = json!({"calendar": {"holidays": [holiday]}});
    assert_eq!(
        refused("load-calendar", input),
        "provisional must be a boolean"
    );
}

#[test]
fn base64_with_plus_and_slash_decodes_like_the_text_it_encodes() {
    // "fn5+Pz8/" is base64 for "~~~???".
    let decoded = evaluate("parse-report-snapshot", &json!({"data_b64": "fn5+Pz8/"}));
    let direct = evaluate("parse-report-snapshot", &json!({"text": "~~~???"}));
    assert_eq!(decoded, direct);
}

#[test]
fn a_file_that_cannot_be_opened_reports_the_os_error() {
    let message = refused("read-payroll", json!({"path": "no-such-payroll.csv"}));
    assert!(message.contains("no-such-payroll.csv"), "{message}");
}

#[test]
fn a_mapping_pair_that_is_not_two_strings_is_refused() {
    for pair in [json!([1, "Pay Date"]), json!(["payment_date"])] {
        let input = json!({"mapping": [pair]});
        assert_eq!(
            refused("load-mapping", input),
            "mapping must be a list of [field, column] pairs"
        );
    }
}

#[test]
fn overrides_that_are_not_a_list_are_refused() {
    assert_eq!(
        refused("load-mapping", json!({"overrides": 5})),
        "overrides must be a list of strings"
    );
}

#[test]
fn an_orphan_super_row_keeps_its_unreconciled_refund_flag() {
    let row = json!({"employee_id": "E9", "paid_date": "2026-07-20", "amount": "10.00", "row": 2, "refund_unreconciled": true});
    let joined = evaluate("join", &json!({"payroll_rows": [], "super_rows": [row]})).unwrap();
    assert_eq!(joined["orphans"][0]["refund_unreconciled"], json!(true));
    assert_eq!(joined["orphans"][0]["employee_id"], json!("E9"));
}

fn join_with_sg_amount(sg_amount: &str) -> Result<Value, String> {
    // With no super rows the join keys on the name, so the row carries one.
    let payroll =
        json!({"employee_name": "Ann", "payday": "2026-07-10", "sg_amount": sg_amount, "row": 2});
    evaluate(
        "join",
        &json!({"payroll_rows": [payroll], "super_rows": []}),
    )
}

/// The canonical CSV caps `matched_amount` at `sg_amount` itself, as Python's did, so
/// JSON input with a negative guarantee keeps that figure.
#[test]
fn a_negative_sg_amount_caps_the_matched_amount_in_the_canonical_csv() {
    let joined = join_with_sg_amount("-5.00").unwrap();
    let csv = joined["canonical_csv"].as_str().unwrap();
    let mut lines = csv.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    let row: Vec<&str> = lines.next().unwrap().split(',').collect();
    let column = header.iter().position(|h| *h == "matched_amount").unwrap();
    // A leading minus is quoted against formula injection, as for every money cell.
    assert_eq!(row[column], "'-5.00", "{csv}");
}

/// Comparing with a NaN `sg_amount` raises InvalidOperation, so the join fails.
#[test]
fn a_nan_sg_amount_fails_the_join() {
    let error = join_with_sg_amount("NaN").unwrap_err();
    assert!(error.contains("InvalidOperation"), "{error}");
}

#[test]
fn a_date_not_in_iso_form_is_refused_by_its_key() {
    assert_eq!(
        refused("financial-year", json!({ "date": "20240701" })),
        "date must be a date in YYYY-MM-DD form"
    );
}

#[test]
fn a_signalling_nan_shortfall_is_refused_as_a_decimal_signal() {
    let message = refused(
        "notional-earnings",
        json!({ "shortfall": "sNaN", "due": "2024-07-28", "paid": "2024-08-28" }),
    );
    assert!(message.contains("InvalidOperation"), "{message}");
}

#[test]
fn rate_tables_that_are_not_a_list_are_refused() {
    let line = json!({"employee_id": "E1", "qe_day": "2026-09-30", "sg_amount": "120.00"});
    let input = json!({"lines": [line], "as_at": "2026-12-04", "allow_stale_gic": true,
                       "transition_allocation_confirmed": true, "rate_tables": 5});
    assert_eq!(
        refused("build-evidence-pack", input.clone()),
        "rate_tables must be a list"
    );
    let mut table = input;
    table["rate_tables"] = json!([{}]);
    assert!(refused("build-evidence-pack", table).contains("uri"));
}

#[test]
fn payrolls_alike_in_every_key_but_amount_are_both_credited_in_order() {
    let pay = |amount: &str| json!({"employee_id": "E1", "payday": "2026-07-10", "sg_amount": amount, "row": 2});
    let paid =
        json!({"employee_id": "E1", "paid_date": "2026-07-20", "amount": "200.00", "row": 3});
    let joined = evaluate(
        "join",
        &json!({"payroll_rows": [pay("100.00"), pay("50.00")], "super_rows": [paid]}),
    )
    .unwrap();
    assert_eq!(joined["orphans"], json!([]));
}
