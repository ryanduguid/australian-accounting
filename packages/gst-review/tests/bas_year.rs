// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The year to date: lodged periods and the current draft against the ledger's totals.

use gst_review::api;
use serde_json::Value;
use serde_json::json;

const Q1: &str = "2026-Q1";
const Q2: &str = "2026-Q2";

fn sale(id: &str, gst: &str, gross: &str, date: &str) -> Value {
    json!({
        "id": id, "side": "sale", "gst_code": "GST on Income",
        "gross": gross, "gst": gst, "invoice_date": date
    })
}

/// A lodged quarter and a draft. Each drops 60 cents of GST, so the year drops $1.20.
fn request() -> Value {
    json!({
        "basis": "accruals",
        "periods": [
            {"label": Q1, "start": "2026-07-01", "end": "2026-09-30"},
            {"label": Q2, "start": "2026-10-01", "end": "2026-12-31"}
        ],
        "lodged": {
            Q1: {"G1": "1106", "1A": "100", "W1": "5000", "W2": "900", "5A": "250"},
            Q2: {"G1": "2206", "1A": "200", "W1": "6000", "W2": "1100", "5A": "250"}
        },
        "lines": [
            sale("S1", "100.60", "1106.60", "2026-08-01"),
            sale("S2", "200.60", "2206.60", "2026-11-01")
        ],
        "payg_withholding": {
            Q1: {"payroll": {"W1": "5000.00", "W2": "900.00"}},
            Q2: {"payroll": {"W1": "6000.00", "W2": "1100.00"}}
        },
        "activity_summary": {Q1: {"5A": "250.00"}, Q2: {"5A": "250.00"}},
        "year_to_date": {
            "start": "2026-07-01", "end": "2026-12-31", "draft": Q2,
            "ledger": {
                "G1": "3313.20", "1A": "301.20", "W1": "11000.00", "W2": "2000.00", "5A": "500.00"
            }
        }
    })
}

fn evaluate(req: &Value) -> Value {
    api::evaluate("reconcile-bas", req).expect("a valid request")
}

fn year(req: &Value) -> Value {
    evaluate(req)["year_to_date"].clone()
}

fn remove(object: &mut Value, key: &str) {
    let object = object.as_object_mut().expect("an object");
    object.remove(key).expect("a key to remove");
}

#[test]
fn every_label_agrees_once_dropped_cents_are_allowed_for() {
    let out = year(&request());
    assert_eq!(out["start"], "2026-07-01");
    assert_eq!(out["end"], "2026-12-31");
    assert_eq!(out["draft"], Q2);
    assert_eq!(out["periods"], json!([Q1, Q2]));
    assert_eq!(out["not_lodged"], json!([]));
    for (label, ledger, lodged) in [
        ("G1", "3313.20", "3312"),
        ("1A", "301.20", "300"),
        ("W1", "11000.00", "11000"),
        ("W2", "2000.00", "2000"),
        ("5A", "500.00", "500"),
    ] {
        let row = &out["labels"][label];
        assert_eq!(row["status"], "matches", "{label}");
        assert_eq!(row["ledger"], ledger, "{label}");
        assert_eq!(row["lodged"], lodged, "{label}");
        assert_eq!(row["difference"], Value::Null, "{label}");
        assert_eq!(row["changed"], json!([]), "{label}");
        assert_eq!(row["no_period_figure"], json!([]), "{label}");
        assert_eq!(row["not_in_periods"], "0.00", "{label}");
    }
    // Labels neither lodged nor supplied have no row.
    assert_eq!(out["labels"].get("G11"), None);
    assert_eq!(out["labels"].get("6A"), None);
}

#[test]
fn a_period_changed_since_it_was_lodged_is_named_with_its_label() {
    let mut req = request();
    let late = sale("S3", "50.00", "550.00", "2026-09-15");
    req["lines"].as_array_mut().expect("lines").push(late);
    req["year_to_date"]["ledger"]["1A"] = json!("351.20");
    req["year_to_date"]["ledger"]["G1"] = json!("3863.20");
    let out = year(&req);
    let row = &out["labels"]["1A"];
    assert_eq!(row["status"], "differs");
    assert_eq!(row["difference"], "51.20");
    assert_eq!(
        row["changed"],
        json!([{
            "period": Q1, "draft": false, "ledger_whole_dollars": "150",
            "lodged": "100", "difference": "50"
        }])
    );
    assert_eq!(out["labels"]["W1"]["status"], "matches");
}

#[test]
fn a_draft_that_differs_is_marked_as_the_draft() {
    let mut req = request();
    req["lodged"][Q2]["W2"] = json!("1000");
    let row = year(&req)["labels"]["W2"].clone();
    assert_eq!(row["status"], "differs");
    assert_eq!(row["difference"], "100.00");
    assert_eq!(row["changed"][0]["period"], Q2);
    assert_eq!(row["changed"][0]["draft"], true);
}

#[test]
fn errors_that_cancel_over_the_year_are_reported_as_offsets() {
    let mut req = request();
    req["lodged"][Q1]["W1"] = json!("4000");
    req["lodged"][Q2]["W1"] = json!("7000");
    let row = year(&req)["labels"]["W1"].clone();
    assert_eq!(row["status"], "offsets");
    assert_eq!(row["difference"], Value::Null);
    let changed = row["changed"].as_array().expect("an array");
    assert_eq!(changed.len(), 2);
    assert_eq!(changed[0]["difference"], "1000");
    assert_eq!(changed[1]["difference"], "-1000");
}

#[test]
fn a_ledger_total_that_the_periods_do_not_explain_differs() {
    let mut req = request();
    req["year_to_date"]["ledger"]["W1"] = json!("11500.00");
    let row = year(&req)["labels"]["W1"].clone();
    assert_eq!(row["status"], "differs");
    assert_eq!(row["changed"], json!([]));
    assert_eq!(row["difference"], "500.00");
    assert_eq!(row["not_in_periods"], "500.00");
}

#[test]
fn a_missing_year_total_is_not_supplied() {
    for label in ["G1", "1A", "W1", "W2", "5A"] {
        let mut req = request();
        remove(&mut req["year_to_date"]["ledger"], label);
        let row = year(&req)["labels"][label].clone();
        assert_eq!(row["status"], "not_supplied", "{label}");
        assert_eq!(row["ledger"], Value::Null, "{label}");
        assert_eq!(row["not_in_periods"], Value::Null, "{label}");
        assert_ne!(row["lodged"], Value::Null, "{label}");
    }
}

#[test]
fn a_period_with_no_figures_lodged_leaves_the_year_unknown() {
    let mut req = request();
    remove(&mut req["lodged"], Q2);
    let out = year(&req);
    assert_eq!(out["not_lodged"], json!([Q2]));
    for label in ["1A", "W1", "5A"] {
        assert_eq!(out["labels"][label]["status"], "not_supplied", "{label}");
        assert_eq!(out["labels"][label]["left_blank"], json!([Q2]), "{label}");
        // It was never lodged, so it did not change since.
        assert_eq!(out["labels"][label]["changed"], json!([]), "{label}");
    }
}

#[test]
fn a_period_with_no_figure_of_its_own_is_not_called_a_match() {
    for (total, status) in [
        ("11000.00", "total_only"),
        ("11000.99", "total_only"),
        ("11001.00", "differs"),
        ("10999.99", "differs"),
    ] {
        let mut req = request();
        remove(&mut req["payg_withholding"], Q1);
        req["year_to_date"]["ledger"]["W1"] = json!(total);
        let row = year(&req)["labels"]["W1"].clone();
        assert_eq!(row["status"], status, "{total}");
        assert_eq!(row["no_period_figure"], json!([Q1]), "{total}");
        assert_eq!(row["not_in_periods"], Value::Null, "{total}");
    }

    // The lodged figures are wrong by $1,000 each way, and nothing here can show it.
    let mut req = request();
    req["payg_withholding"] = json!({});
    req["lodged"][Q1]["W1"] = json!("4000");
    req["lodged"][Q2]["W1"] = json!("7000");
    assert_eq!(year(&req)["labels"]["W1"]["status"], "total_only");
}

#[test]
fn periods_without_figures_allow_99_cents_each() {
    for (total, status) in [
        ("0.99", "not_required"),
        ("1.98", "total_only"),
        ("1.99", "not_reported"),
    ] {
        let mut req = request();
        req["year_to_date"]["ledger"]["6A"] = json!(total);
        let row = year(&req)["labels"]["6A"].clone();
        assert_eq!(row["status"], status, "{total}");
        assert_eq!(row["no_period_figure"], json!([Q1, Q2]), "{total}");
    }
}

#[test]
fn a_period_with_no_ledger_lines_has_no_gst_figure() {
    let mut req = request();
    req["lines"].as_array_mut().expect("lines").remove(0);
    let out = evaluate(&req);
    let row = &out["year_to_date"]["labels"]["1A"];
    assert_eq!(out["periods"][0]["labels"]["1A"]["status"], "differs");
    assert_eq!(row["status"], "total_only");
    assert_eq!(row["no_period_figure"], json!([Q1]));
    assert_eq!(row["changed"], json!([]));
}

#[test]
fn a_period_whose_lines_were_all_paid_later_is_named() {
    let mut req = request();
    req["basis"] = json!("cash");
    req["lines"][0]["payment_date"] = json!("2026-10-05");
    req["lines"][1]["payment_date"] = json!("2026-11-05");
    let row = year(&req)["labels"]["1A"].clone();
    // The year agrees, but $100 was lodged a quarter early and Q2 leaves it out.
    assert_eq!(row["changed"][0]["period"], Q1);
    assert_eq!(row["changed"][0]["difference"], "-100");
    assert_eq!(row["changed"][1]["period"], Q2);
    assert_eq!(row["changed"][1]["difference"], "101");
    assert_eq!(row["no_period_figure"], json!([]));
    assert_eq!(row["status"], "differs");
}

#[test]
fn a_label_left_blank_that_now_has_an_amount_is_named_without_a_year_total() {
    let mut req = request();
    req["payg_withholding"][Q1]["payroll"]["W4"] = json!("470.00");
    let mut purchase = sale("P1", "50.00", "550.00", "2026-09-15");
    purchase["side"] = json!("purchase");
    purchase["gst_code"] = json!("GST on Expenses");
    req["lines"].as_array_mut().expect("lines").push(purchase);
    let labels = year(&req)["labels"].clone();
    for (label, difference) in [("W4", "470"), ("1B", "50"), ("G11", "550")] {
        let row = &labels[label];
        assert_eq!(row["status"], "not_supplied", "{label}");
        assert_eq!(row["changed"][0]["period"], Q1, "{label}");
        assert_eq!(row["changed"][0]["difference"], difference, "{label}");
    }
}

#[test]
fn a_period_with_a_negative_ledger_total_is_compared() {
    let mut req = request();
    let credit_note = sale("CN", "-150.60", "-1656.60", "2026-09-15");
    req["lines"]
        .as_array_mut()
        .expect("lines")
        .push(credit_note);
    req["lodged"][Q1]["1A"] = json!("0");
    req["year_to_date"]["ledger"]["1A"] = json!("150.60");
    let row = year(&req)["labels"]["1A"].clone();
    assert_eq!(row["status"], "differs");
    assert_eq!(row["changed"][0]["ledger_whole_dollars"], "-50");
    assert_eq!(row["changed"][0]["difference"], "-50");
}

#[test]
fn gst_alone_can_be_checked_with_a_draft_that_is_not_last() {
    let mut req = request();
    for input in ["payg_withholding", "activity_summary"] {
        remove(&mut req, input);
    }
    for period in [Q1, Q2] {
        for label in ["W1", "W2", "5A"] {
            remove(&mut req["lodged"][period], label);
        }
    }
    req["year_to_date"]["ledger"] = json!({"1A": "301.20"});
    req["year_to_date"]["draft"] = json!(Q1);
    req["lodged"][Q1]["1A"] = json!("99");
    let row = year(&req)["labels"]["1A"].clone();
    assert_eq!(row["changed"][0]["period"], Q1);
    assert_eq!(row["changed"][0]["draft"], true);

    req["year_to_date"]["ledger"]["W1"] = json!("1");
    let refusal = api::evaluate("reconcile-bas", &req).expect_err("a refusal");
    assert!(refusal.starts_with("Unsupported year_to_date ledger label 'W1'"));
}

#[test]
fn an_amount_lodged_nowhere_is_not_reported_or_not_required() {
    for (amount, year_total, status) in [
        ("20.00", "40.00", "not_reported"),
        ("0.40", "0.80", "not_required"),
    ] {
        let mut req = request();
        for period in [Q1, Q2] {
            req["activity_summary"][period]["6A"] = json!(amount);
        }
        req["year_to_date"]["ledger"]["6A"] = json!(year_total);
        let row = year(&req)["labels"]["6A"].clone();
        assert_eq!(row["status"], status, "{amount}");
        assert_eq!(row["lodged"], Value::Null, "{amount}");
        assert_eq!(row["left_blank"], json!([Q1, Q2]), "{amount}");
    }
}

#[test]
fn amounts_the_ato_does_not_want_are_set_aside() {
    // A client that became a large withholder in the second quarter.
    let mut req = request();
    req["payg_withholding"][Q2]["large_withholder"] = json!(true);
    remove(&mut req["lodged"][Q2], "W2");
    let row = year(&req)["labels"]["W2"].clone();
    assert_eq!(row["status"], "matches");
    assert_eq!(row["lodged"], "900");
    assert_eq!(row["left_blank"], json!([]));

    // Its amount is not known, so neither is what the lodged figures should add to.
    remove(&mut req["payg_withholding"][Q2]["payroll"], "W2");
    let row = year(&req)["labels"]["W2"].clone();
    assert_eq!(row["status"], "not_supplied");

    // Large for the whole year.
    let mut req = request();
    for period in [Q1, Q2] {
        req["payg_withholding"][period]["large_withholder"] = json!(true);
        remove(&mut req["lodged"][period], "W2");
    }
    assert_eq!(year(&req)["labels"]["W2"]["status"], "not_required");
}

#[test]
fn periods_outside_the_year_are_left_out_and_order_does_not_matter() {
    let mut req = request();
    let before = json!({"label": "2025-Q4", "start": "2026-04-01", "end": "2026-06-30"});
    let periods = req["periods"].as_array_mut().expect("periods");
    periods.reverse();
    periods.push(before);
    req["lodged"]["2025-Q4"] = json!({"W1": "99999"});
    let out = year(&req);
    assert_eq!(out["periods"], json!([Q1, Q2]));
    assert_eq!(out["draft"], Q2);
    assert_eq!(out["labels"]["W1"]["status"], "matches");
}

#[test]
fn a_draft_is_left_out_of_the_error_correction_check() {
    let mut req = request();
    req["periods"][0]["due_date"] = json!("2026-10-28");
    req["periods"][1]["due_date"] = json!("2027-02-28");
    for period in [Q1, Q2] {
        req["lodged"][period]["1B"] = json!("0");
    }
    req["check_error_correction"] = json!(true);
    req["current_gst_turnover"] = json!("1000000");
    req["correction_lodgment_date"] = json!("2027-02-28");
    let checked = |req: &Value| {
        let out = evaluate(req);
        let rows = out["error_correction"]["periods"].as_array();
        rows.expect("an array").len()
    };
    assert_eq!(checked(&req), 1);
    req["year_to_date"]["draft"] = Value::Null;
    assert_eq!(checked(&req), 2);
}

#[test]
fn output_without_the_input_is_unchanged() {
    let mut absent = request();
    remove(&mut absent, "year_to_date");
    let mut null = absent.clone();
    null["year_to_date"] = Value::Null;
    let out = evaluate(&absent);
    assert_eq!(out, evaluate(&null));
    assert_eq!(out.get("year_to_date"), None);
    assert_eq!(out["facts_used"].get("year_to_date"), None);

    // The input adds to the output and changes nothing else in it.
    let mut with = evaluate(&request());
    remove(&mut with, "year_to_date");
    remove(&mut with["facts_used"], "year_to_date");
    let notes = with["not_decided"].as_array_mut().expect("an array");
    let added = notes.split_off(notes.len() - 2);
    assert!(
        added[0]
            .as_str()
            .is_some_and(|note| note.contains("revise"))
    );
    assert_eq!(with, out);
}

#[test]
fn malformed_year_input_is_refused() {
    let dates = "year_to_date needs a start on or before its end.";
    let draft = "year_to_date draft must be the label of a period in it, or null.";
    let gap =
        "periods must cover year_to_date exactly, from 2026-07-01 to 2027-06-30, with no gap.";
    let money = "year_to_date ledger 1A for '2026-12-31' must be a non-negative Decimal, at most \
        2 decimal places and 1e12.";
    for (key, value, message) in [
        ("start", json!("2027-01-01"), dates),
        ("start", json!("1 July 2026"), dates),
        ("end", Value::Null, dates),
        ("end", json!("2027-06-30"), gap),
        ("draft", json!("2026-Q3"), draft),
        ("draft", json!(2), draft),
        (
            "ledger",
            Value::Null,
            "year_to_date ledger for '2026-12-31' must be an object.",
        ),
        ("ledger", json!({"1A": "-1"}), money),
        ("ledger", json!({"1A": 1}), money),
    ] {
        let mut req = request();
        req["year_to_date"][key] = value;
        let refusal = api::evaluate("reconcile-bas", &req).expect_err("a refusal");
        assert_eq!(refusal, message, "{key}");
    }
    // 8A only adds other labels, so the ledger has no total for it.
    let mut req = request();
    req["year_to_date"]["ledger"]["8A"] = json!("1");
    let refusal = api::evaluate("reconcile-bas", &req).expect_err("a refusal");
    assert!(refusal.starts_with("Unsupported year_to_date ledger label '8A'"));

    let mut req = request();
    req["periods"][0]["end"] = json!("2026-09-29");
    let refusal = api::evaluate("reconcile-bas", &req).expect_err("a refusal");
    assert!(refusal.ends_with("from 2026-07-01 to 2026-12-31, with no gap."));

    let mut req = request();
    req["periods"] = json!([]);
    req["lodged"] = json!({});
    assert!(api::evaluate("reconcile-bas", &req).is_err());
}

#[test]
fn an_unknown_year_field_is_refused() {
    let mut req = request();
    req["year_to_date"]["drafts"] = json!(Q2);
    let refusal = api::evaluate("reconcile-bas", &req).expect_err("a refusal");
    assert_eq!(refusal, "Unknown year_to_date field 'drafts'.");
}
