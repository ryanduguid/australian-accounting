// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The summary labels 8A, 8B and 9, and the labels they add, against supplied figures.

use gst_review::api;
use serde_json::Value;
use serde_json::json;

const Q1: &str = "2026-Q1";
/// Labels whose figures the caller supplies.
const SUPPLIED: [&str; 12] = [
    "1C", "1E", "5A", "6A", "7", "7A", "7C", "1D", "1F", "5B", "6B", "7D",
];

/// A quarter with wages, an instalment, a fuel tax credit and a large purchase.
fn request() -> Value {
    json!({
        "basis": "accruals",
        "periods": [{"label": Q1, "start": "2026-07-01", "end": "2026-09-30"}],
        "lodged": {Q1: {
            "G1": "22000", "G11": "275000", "1A": "2000", "1B": "25000",
            "W1": "90000", "W2": "18000", "W4": "470", "W5": "18470", "4": "18470",
            "5A": "2500", "7D": "310", "8A": "22970", "8B": "25310", "9": "2340"
        }},
        "lines": [
            {
                "id": "S1", "side": "sale", "gst_code": "GST on Income",
                "gross": "22000.00", "gst": "2000.00", "invoice_date": "2026-08-01"
            },
            {
                "id": "P1", "side": "purchase", "gst_code": "GST on Expenses",
                "gross": "275000.00", "gst": "25000.00", "invoice_date": "2026-08-02"
            }
        ],
        "payg_withholding": {Q1: {
            "payroll": {"W1": "90000.90", "W2": "18000.90", "W3": "0.00", "W4": "470.90"}
        }},
        "activity_summary": {Q1: {"5A": "2500.75", "7D": "310.40"}},
    })
}

fn evaluate(req: &Value) -> Value {
    api::evaluate("reconcile-bas", req).expect("a valid request")
}

fn summary(req: &Value) -> Value {
    evaluate(req)["periods"][0]["activity_summary"].clone()
}

/// A request with no ledger lines or payroll, only these lodged and supplied figures.
fn only(lodged: &Value, supplied: &Value) -> Value {
    let mut req = request();
    req["lines"] = json!([]);
    req["payg_withholding"] = Value::Null;
    req["lodged"] = json!({Q1: lodged});
    req["activity_summary"] = json!({Q1: supplied});
    req
}

fn remove(req: &mut Value, input: &str, label: &str) {
    let figures = req[input][Q1].as_object_mut().expect("an object");
    figures.remove(label).expect("a figure to remove");
}

fn sum<'a>(out: &'a Value, label: &str) -> Option<&'a Value> {
    let sums = out["sums"].as_array().expect("an array");
    sums.iter().find(|sum| sum["label"] == label)
}

#[test]
fn a_quarter_with_wages_an_instalment_and_a_refund_agrees() {
    let out = summary(&request());
    for (label, exact, whole) in [
        ("5A", "2500.75", "2500"),
        ("7D", "310.40", "310"),
        ("8A", "22972.55", "22970"),
        ("8B", "25310.40", "25310"),
    ] {
        let row = &out["labels"][label];
        assert_eq!(row["ledger"], exact, "{label}");
        assert_eq!(row["ledger_whole_dollars"], whole, "{label}");
        assert_eq!(row["lodged"], whole, "{label}");
        assert_eq!(row["status"], "matches", "{label}");
    }
    let nine = &out["labels"]["9"];
    assert_eq!(nine["ledger_whole_dollars"], "2340");
    assert_eq!(nine["status"], "matches");
    assert_eq!(nine["direction"], "refundable");
    assert_eq!(nine["lodged_direction"], "refundable");
    // 2337.85 to the cent, but the ATO nets whole dollars.
    assert_eq!(nine.get("ledger"), None);
    assert_eq!(
        out["labels"]["8A"]["left_blank"],
        json!(["1C", "1E", "6A", "7", "7A", "7C"])
    );
    assert_eq!(
        out["labels"]["8B"]["left_blank"],
        json!(["1D", "1F", "5B", "6B"])
    );
    for label in ["8A", "8B", "9"] {
        assert_eq!(sum(&out, label).expect("a sum")["status"], "matches");
    }
    let nine = sum(&out, "9").expect("a sum");
    assert_eq!(nine["sum"], "2340");
    assert_eq!(nine["direction"], "refundable");
}

#[test]
fn every_supplied_label_agrees_differs_or_has_no_figure() {
    for label in SUPPLIED {
        let run = |lodged: Value, supplied: Value| {
            summary(&only(&lodged, &supplied))["labels"][label].clone()
        };
        let agrees = run(json!({label: "100"}), json!({label: "100.99"}));
        assert_eq!(agrees["status"], "matches", "{label}");
        assert_eq!(agrees["difference"], Value::Null, "{label}");
        let differs = run(json!({label: "101"}), json!({label: "100.99"}));
        assert_eq!(differs["status"], "differs", "{label}");
        assert_ne!(differs["difference"], Value::Null, "{label}");
        let missing = run(json!({label: "100"}), json!({}));
        assert_eq!(missing["status"], "not_supplied", "{label}");
        assert_eq!(missing["ledger"], Value::Null, "{label}");
        let blank = run(json!({}), json!({label: "100.99"}));
        assert_eq!(blank["status"], "not_reported", "{label}");
        let nothing = run(json!({}), json!({label: "0.99"}));
        assert_eq!(nothing["status"], "not_required", "{label}");
    }
}

#[test]
fn each_label_reaches_its_own_total() {
    for (total, labels) in [
        ("8A", ["1C", "1E", "5A", "6A", "7", "7A", "7C"].as_slice()),
        ("8B", ["1D", "1F", "5B", "6B", "7D"].as_slice()),
    ] {
        for label in labels {
            let out = summary(&only(&json!({}), &json!({*label: "7.50"})));
            for other in ["8A", "8B"] {
                let expected = if other == total {
                    json!("7")
                } else {
                    Value::Null
                };
                let whole = &out["labels"][other]["ledger_whole_dollars"];
                assert_eq!(whole, &expected, "{label} in {other}");
            }
        }
    }
}

#[test]
fn each_total_that_differs_is_reported() {
    for (label, wrong) in [("8A", "22971"), ("8B", "25311"), ("9", "2341")] {
        let mut req = request();
        req["lodged"][Q1][label] = json!(wrong);
        let out = summary(&req);
        assert_eq!(out["labels"][label]["status"], "differs", "{label}");
        let check = sum(&out, label).expect("a sum");
        assert_eq!(check["status"], "differs", "{label}");
    }
}

#[test]
fn a_total_with_a_figure_missing_is_not_supplied() {
    let mut req = request();
    remove(&mut req, "activity_summary", "5A");
    let labels = summary(&req)["labels"].clone();
    assert_eq!(labels["8A"]["status"], "not_supplied");
    assert_eq!(labels["8A"]["not_supplied"], json!(["5A"]));
    assert_eq!(labels["8B"]["status"], "matches");
    assert_eq!(labels["9"]["status"], "not_supplied");
    assert_eq!(labels["9"]["direction"], Value::Null);

    // Without payroll there is no figure behind a lodged 4.
    let mut req = request();
    remove(&mut req, "payg_withholding", "payroll");
    let labels = summary(&req)["labels"].clone();
    assert_eq!(labels["8A"]["not_supplied"], json!(["4"]));

    // Without ledger lines there is none behind a lodged 1A or 1B.
    let mut req = request();
    req["lines"] = json!([]);
    let labels = summary(&req)["labels"].clone();
    assert_eq!(labels["8A"]["not_supplied"], json!(["1A"]));
    assert_eq!(labels["8B"]["not_supplied"], json!(["1B"]));
}

#[test]
fn a_negative_ledger_total_is_no_figure_for_a_label() {
    let mut req = request();
    req["lines"][1]["gross"] = json!("-275000.00");
    req["lines"][1]["gst"] = json!("-25000.00");
    let labels = summary(&req)["labels"].clone();
    assert_eq!(labels["8B"]["status"], "not_supplied");
    assert_eq!(labels["8B"]["not_supplied"], json!(["1B"]));

    // A blank box hides the negative total no better than a lodged one.
    remove(&mut req, "lodged", "1B");
    let labels = summary(&req)["labels"].clone();
    assert_eq!(labels["8B"]["not_supplied"], json!(["1B"]));
    assert_eq!(labels["9"]["status"], "not_supplied");
}

#[test]
fn withholding_shown_elsewhere_keeps_8a_unknown_when_4_is_blank() {
    // W2 and W5 are lodged, 4 is blank and no payroll was supplied.
    let mut req = request();
    remove(&mut req, "lodged", "4");
    req["payg_withholding"] = json!({});
    req["lodged"][Q1]["8A"] = json!("4500");
    let labels = summary(&req)["labels"].clone();
    assert_eq!(labels["8A"]["status"], "not_supplied");
    assert_eq!(labels["8A"]["not_supplied"], json!(["4"]));
    assert_eq!(labels["9"]["status"], "not_supplied");

    // Only part of the payroll was supplied and no withholding label is lodged.
    let mut req = request();
    for label in ["W2", "W4", "W5", "4"] {
        remove(&mut req, "lodged", label);
    }
    req["payg_withholding"] = json!({Q1: {"payroll": {"W2": "18000.90"}}});
    let labels = summary(&req)["labels"].clone();
    assert_eq!(labels["8A"]["not_supplied"], json!(["4"]));
}

#[test]
fn a_null_figure_is_not_supplied_even_where_the_label_is_blank() {
    let supplied = json!({"5A": null, "6A": "20.00"});
    let labels = summary(&only(&json!({"6A": "20", "8A": "20"}), &supplied))["labels"].clone();
    assert_eq!(labels["8A"]["status"], "not_supplied");
    assert_eq!(labels["8A"]["not_supplied"], json!(["5A"]));
}

#[test]
fn totals_with_no_figure_behind_them_are_not_stated_as_nil() {
    let labels = summary(&only(&json!({"8A": "5000", "9": "5000"}), &json!({})))["labels"].clone();
    for label in ["8A", "9"] {
        assert_eq!(labels[label]["status"], "not_supplied", "{label}");
        assert_eq!(
            labels[label]["ledger_whole_dollars"],
            Value::Null,
            "{label}"
        );
    }
    assert_eq!(labels["8B"]["status"], "not_required");
    assert_eq!(labels["9"]["direction"], Value::Null);

    // A lodged 8B with no figure leaves 9 unknown, though 8A has one.
    let one_side = only(&json!({"5A": "500", "8B": "100"}), &json!({"5A": "500.10"}));
    assert_eq!(summary(&one_side)["labels"]["9"]["status"], "not_supplied");
}

#[test]
fn nine_differs_when_the_statement_points_the_other_way() {
    let mut req = request();
    for (label, amount) in [("8A", "25310"), ("8B", "22970")] {
        req["lodged"][Q1][label] = json!(amount);
    }
    let nine = summary(&req)["labels"]["9"].clone();
    assert_eq!(nine["direction"], "refundable");
    assert_eq!(nine["lodged_direction"], "payable");
    assert_eq!(nine["status"], "differs");
    assert_eq!(nine["difference"], "4680");

    // The other way round, from the figures to the statement.
    let supplied = json!({"5A": "300.00", "7D": "100.00"});
    let swapped = only(&json!({"8A": "100", "8B": "300", "9": "200"}), &supplied);
    let nine = summary(&swapped)["labels"]["9"].clone();
    assert_eq!(nine["lodged_direction"], "refundable");
    assert_eq!(nine["difference"], "400");
}

#[test]
fn a_statement_with_no_w5_box_adds_w2_w4_and_w3_at_9() {
    let mut req = request();
    req["lines"] = json!([]);
    req["lodged"] = json!({Q1: {"W1": "90000", "W2": "18000", "W4": "470", "9": "18470"}});
    req["activity_summary"] = json!({Q1: {}});
    req["payg_withholding"][Q1]["summary_section"] = json!(false);
    let out = summary(&req);
    assert_eq!(out["labels"]["9"]["status"], "matches");
    assert_eq!(sum(&out, "9").expect("a sum")["status"], "matches");

    // The statement's own check needs no payroll.
    remove(&mut req, "payg_withholding", "payroll");
    req["lodged"][Q1]["9"] = json!("99999");
    let out = summary(&req);
    assert_eq!(out["labels"]["9"]["status"], "not_supplied");
    assert_eq!(sum(&out, "9").expect("a sum")["status"], "differs");
}

#[test]
fn a_total_that_may_hold_gst_stays_in_the_error_correction_check() {
    let periods = |lodged: Value| {
        let mut req = only(&lodged, &json!({}));
        req["periods"][0]["due_date"] = json!("2026-10-28");
        req["check_error_correction"] = json!(true);
        req["current_gst_turnover"] = json!("1000000");
        req["correction_lodgment_date"] = json!("2027-01-15");
        evaluate(&req)["error_correction"]["periods"].clone()
    };
    for lodged in [
        json!({"8A": "200000", "9": "200000"}),
        json!({"5A": "500", "8A": "200000"}),
        json!({"7A": "2000"}),
    ] {
        let listed = periods(lodged.clone());
        assert_eq!(listed[0]["error_kind"], "indeterminate", "{lodged}");
    }
    let explained = json!({"5A": "500", "6A": "20", "8A": "520", "9": "520"});
    assert_eq!(periods(explained), json!([]));
}

#[test]
fn nine_is_payable_refundable_or_nil() {
    for (owed, credit, whole, direction) in [
        ("500.99", "200.10", "300", "payable"),
        ("200.10", "500.99", "300", "refundable"),
        ("200.10", "200.99", "0", "nil"),
    ] {
        let out = summary(&only(&json!({}), &json!({"5A": owed, "7D": credit})));
        let nine = &out["labels"]["9"];
        assert_eq!(nine["ledger_whole_dollars"], whole, "{direction}");
        assert_eq!(nine["direction"], direction);
        let status = if whole == "0" {
            "not_required"
        } else {
            "not_reported"
        };
        assert_eq!(nine["status"], status, "{direction}");
    }
}

#[test]
fn a_blank_total_with_one_label_to_add_is_not_required() {
    let one = summary(&only(&json!({"5A": "500"}), &json!({"5A": "500.10"})));
    assert_eq!(one["labels"]["8A"]["status"], "not_required");
    assert_eq!(one["labels"]["8B"]["status"], "not_required");
    let supplied = json!({"5A": "500.10", "6A": "20.00"});
    let two = summary(&only(&json!({"5A": "500", "6A": "20"}), &supplied));
    assert_eq!(two["labels"]["8A"]["status"], "not_reported");
}

#[test]
fn the_statement_is_checked_against_itself_without_supplied_figures() {
    let nine = |lodged: Value| {
        let out = summary(&only(&lodged, &json!({})));
        sum(&out, "9").cloned()
    };
    // With no 8A or 8B lodged, their labels are added instead.
    let added = nine(json!({"5A": "500", "6A": "20", "7D": "100", "9": "420"}));
    let added = added.expect("a sum");
    assert_eq!(added["status"], "matches");
    assert_eq!(added["direction"], "payable");
    let one_side = nine(json!({"8B": "100", "9": "90"})).expect("a sum");
    assert_eq!(one_side["status"], "differs");
    assert_eq!(one_side["sum"], "100");
    let alone = nine(json!({"9": "90"})).expect("a sum");
    assert_eq!(alone["status"], "not_supplied");
    assert_eq!(alone["sum"], Value::Null);
    assert_eq!(nine(json!({"8A": "90"})), None);
}

#[test]
fn a_statement_with_no_summary_section_carries_w5_to_9() {
    let mut req = request();
    req["lines"] = json!([]);
    req["lodged"] = json!({Q1: {
        "W1": "90000", "W2": "18000", "W4": "470", "W5": "18470", "9": "18470"
    }});
    req["activity_summary"] = json!({Q1: {}});
    req["payg_withholding"][Q1]["summary_section"] = json!(false);
    let out = summary(&req);
    assert_eq!(out["labels"]["9"]["status"], "matches");
    assert_eq!(out["labels"]["9"]["direction"], "payable");
    assert_eq!(out["labels"]["8A"]["status"], "not_required");
    assert_eq!(sum(&out, "9").expect("a sum")["status"], "matches");
}

#[test]
fn a_large_withholder_carries_no_withholding_total() {
    let mut req = request();
    req["payg_withholding"][Q1]["large_withholder"] = json!(true);
    for label in ["W2", "W4", "W5", "4"] {
        remove(&mut req, "lodged", label);
    }
    let labels = summary(&req)["labels"].clone();
    assert_eq!(labels["8A"]["ledger_whole_dollars"], "4500");
    assert_eq!(labels["8A"]["not_supplied"], json!([]));
}

#[test]
fn a_period_takes_no_figures_from_another() {
    let q2 = "2026-Q2";
    let mut req = request();
    let period = json!({"label": q2, "start": "2026-10-01", "end": "2026-12-31"});
    req["periods"]
        .as_array_mut()
        .expect("an array")
        .push(period);
    req["lodged"][q2] = json!({"5A": "2500", "4": "10"});
    let out = evaluate(&req);
    let labels = &out["periods"][1]["activity_summary"]["labels"];
    assert_eq!(labels["5A"]["status"], "not_supplied");
    assert_eq!(labels["8A"]["not_supplied"], json!(["4", "5A"]));
}

#[test]
fn a_period_with_only_summary_figures_is_listed_correctly() {
    let lodged = evaluate(&only(&json!({"5A": "500"}), &json!({"5A": "500.10"})));
    assert_eq!(lodged["no_ledger_lines"], json!([]));
    assert_eq!(lodged["not_lodged"], json!([]));
    let mut req = only(&json!({}), &json!({"5A": "500.10"}));
    req["lodged"] = json!({});
    assert_eq!(evaluate(&req)["not_lodged"], json!([Q1]));
}

#[test]
fn output_without_the_input_is_unchanged() {
    let mut absent = request();
    absent["lodged"] = json!({Q1: {"1A": "2000", "W1": "90000"}});
    absent
        .as_object_mut()
        .expect("an object")
        .remove("activity_summary");
    let mut null = absent.clone();
    null["activity_summary"] = Value::Null;
    let out = evaluate(&absent);
    assert_eq!(out, evaluate(&null));
    assert_eq!(out["periods"][0].get("activity_summary"), None);
    assert_eq!(out["facts_used"].get("activity_summary"), None);
    absent["lodged"][Q1]["5A"] = json!("1");
    let refusal = api::evaluate("reconcile-bas", &absent).expect_err("a refusal");
    assert_eq!(refusal, "Unsupported BAS label '5A' for '2026-Q1'.");
}

#[test]
fn facts_limits_and_the_ato_sources_are_recorded() {
    let out = evaluate(&request());
    let facts = &out["facts_used"]["activity_summary"];
    assert_eq!(facts["source_checked"], "2026-12-24");
    let sources = out["sources"].as_array().expect("an array");
    assert_eq!(sources.len(), 8);
    let limits = out["not_decided"].to_string();
    assert!(limits.contains("G11, W1 to W5, 8A, 8B, the labels they add and 9"));
    assert_eq!(limits.matches("Labels other than").count(), 1);

    let alone = evaluate(&only(&json!({}), &json!({})));
    let limits = alone["not_decided"].to_string();
    assert!(limits.contains("G11, 8A, 8B, the labels they add and 9"));
}

#[test]
fn malformed_summary_input_is_refused() {
    let money = "activity_summary 5A for '2026-Q1' must be a non-negative Decimal, at most 2 \
        decimal places and 1e12.";
    for (input, message) in [
        (
            json!([]),
            "activity_summary must be an object keyed by period label, or null.",
        ),
        (
            json!({"2026-Q2": {}}),
            "activity_summary for unknown period '2026-Q2'.",
        ),
        (
            json!({Q1: []}),
            "activity_summary for '2026-Q1' must be an object.",
        ),
        (
            json!({Q1: {"8A": "1"}}),
            "Unsupported activity_summary label '8A' for '2026-Q1': supply only 1C, 1E, 5A, 6A, \
             7, 7A, 7C, 1D, 1F, 5B, 6B, 7D.",
        ),
        (json!({Q1: {"5A": "-1"}}), money),
        (json!({Q1: {"5A": "1.005"}}), money),
        (json!({Q1: {"5A": 1}}), money),
    ] {
        let mut req = request();
        req["activity_summary"] = input;
        let refusal = api::evaluate("reconcile-bas", &req).expect_err("a refusal");
        assert_eq!(refusal, message);
    }
}
