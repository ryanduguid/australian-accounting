// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! PAYG withholding labels W1 to W5 and 4 against supplied payroll totals.

use gst_review::api;
use serde_json::Value;
use serde_json::json;

const Q1: &str = "2026-Q1";

fn request(lodged: &Value, withholding: &Value) -> Value {
    json!({
        "basis": "accruals",
        "periods": [{"label": Q1, "start": "2026-07-01", "end": "2026-09-30"}],
        "lodged": lodged,
        "lines": [],
        "payg_withholding": withholding,
    })
}

fn evaluate(lodged: &Value, withholding: &Value) -> Value {
    api::evaluate("reconcile-bas", &request(lodged, withholding)).expect("a valid request")
}

/// The withholding result for one period with these lodged figures and payroll totals.
fn period(lodged: &Value, payroll: &Value) -> Value {
    let out = evaluate(&json!({Q1: lodged}), &json!({"payroll": {Q1: payroll}}));
    out["periods"][0]["payg_withholding"].clone()
}

fn refusal(lodged: &Value, withholding: &Value) -> String {
    api::evaluate("reconcile-bas", &request(lodged, withholding)).expect_err("a refusal")
}

fn payroll() -> Value {
    json!({"W1": "90000.90", "W2": "18000.90", "W3": "300.90", "W4": "470.90"})
}

fn lodged() -> Value {
    json!({"W1": "90000", "W2": "18000", "W3": "300", "W4": "470", "W5": "18770", "4": "18770"})
}

/// Each label with its total to the cent and the whole dollars the statement takes.
const EXPECTED: [(&str, &str, &str); 6] = [
    ("W1", "90000.90", "90000"),
    ("W2", "18000.90", "18000"),
    ("W3", "300.90", "300"),
    ("W4", "470.90", "470"),
    ("W5", "18772.70", "18770"),
    ("4", "18772.70", "18770"),
];

#[test]
fn every_label_agrees_after_each_total_drops_its_cents() {
    let out = period(&lodged(), &payroll());
    for (label, exact, whole) in EXPECTED {
        assert_eq!(
            out["labels"][label],
            json!({
                "ledger": exact, "ledger_whole_dollars": whole, "lodged": whole,
                "difference": null, "status": "matches"
            }),
            "{label}"
        );
    }
    assert_eq!(
        out["sums"],
        json!([
            {
                "label": "W5", "adds": ["W2", "W4", "W3"], "lodged": "18770", "sum": "18770",
                "difference": null, "left_blank": [], "status": "matches"
            },
            {
                "label": "4", "adds": ["W5"], "lodged": "18770", "sum": "18770",
                "difference": null, "left_blank": [], "status": "matches"
            }
        ])
    );
}

#[test]
fn every_label_reports_a_difference() {
    for (label, _, whole) in EXPECTED {
        let mut figures = lodged();
        let one_over = whole.parse::<i64>().expect("whole dollars") + 1;
        figures[label] = json!(one_over.to_string());
        let out = period(&figures, &payroll());
        assert_eq!(out["labels"][label]["status"], "differs", "{label}");
        assert_eq!(out["labels"][label]["difference"], "-1", "{label}");
    }
}

#[test]
fn a_missing_payroll_total_is_not_supplied_and_never_nil() {
    for missing in ["W1", "W2", "W3", "W4"] {
        for blank in [None, Some(Value::Null)] {
            let mut totals = payroll();
            let fields = totals.as_object_mut().expect("an object");
            fields.remove(missing);
            if let Some(null) = blank {
                fields.insert(missing.into(), null);
            }
            let out = period(&lodged(), &totals);
            let mut unknown = vec![missing];
            if missing != "W1" {
                unknown.extend(["W5", "4"]);
            }
            for (label, _, whole) in EXPECTED {
                let row = &out["labels"][label];
                if unknown.contains(&label) {
                    assert_eq!(row["status"], "not_supplied", "{label} without {missing}");
                    assert_eq!(row["ledger"], Value::Null);
                    assert_eq!(row["ledger_whole_dollars"], Value::Null);
                    assert_eq!(row["lodged"], whole);
                } else {
                    assert_eq!(row["status"], "matches", "{label} without {missing}");
                }
            }
        }
    }
}

#[test]
fn a_blank_lodged_label_is_not_reported() {
    for (label, _, _) in EXPECTED {
        let mut figures = lodged();
        figures.as_object_mut().expect("an object").remove(label);
        let row = &period(&figures, &payroll())["labels"][label];
        assert_eq!(row["status"], "not_reported", "{label}");
        assert_eq!(row["lodged"], Value::Null, "{label}");
    }
}

#[test]
fn a_blank_label_with_nothing_to_report_is_not_required() {
    for nil in ["0.00", "0.99"] {
        let out = period(
            &json!({}),
            &json!({"W1": nil, "W2": nil, "W3": nil, "W4": nil}),
        );
        for (label, _, _) in EXPECTED {
            assert_eq!(out["labels"][label]["status"], "not_required", "{label}");
        }
    }
    let zero = period(&json!({"W3": "0"}), &json!({"W3": "0.00"}));
    assert_eq!(zero["labels"]["W3"]["status"], "matches");
}

#[test]
fn lodged_sums_are_checked_without_payroll() {
    let sums = |figures: Value| period(&figures, &json!({}))["sums"].clone();

    let wrong = sums(json!({"W2": "100", "W4": "20", "W3": "3", "W5": "120", "4": "123"}));
    assert_eq!(wrong[0]["sum"], "123");
    assert_eq!(wrong[0]["difference"], "3");
    assert_eq!(wrong[0]["status"], "differs");
    assert_eq!(wrong[1]["sum"], "120");
    assert_eq!(wrong[1]["difference"], "-3");
    assert_eq!(wrong[1]["status"], "differs");

    // The ATO asks for a blank box where there is nothing to report.
    let blanks = sums(json!({"W2": "100", "W5": "100"}));
    assert_eq!(blanks[0]["left_blank"], json!(["W4", "W3"]));
    assert_eq!(blanks[0]["status"], "matches");
    assert_eq!(blanks.as_array().expect("an array").len(), 1);

    let no_parts = sums(json!({"W5": "100"}));
    assert_eq!(no_parts[0]["status"], "not_supplied");
    assert_eq!(no_parts[0]["sum"], Value::Null);
    assert_eq!(no_parts[0]["difference"], Value::Null);

    assert_eq!(sums(json!({"W1": "100"})), json!([]));
}

#[test]
fn a_large_withholder_completes_only_w1() {
    let run = |figures: Value| {
        let facts = json!({"payroll": {Q1: payroll()}, "large_withholder": true});
        evaluate(&json!({Q1: figures}), &facts)["periods"][0]["payg_withholding"]["labels"].clone()
    };
    let blank = run(json!({"W1": "90000"}));
    let filled = run(lodged());
    assert_eq!(blank["W1"]["status"], "matches");
    assert_eq!(filled["W1"]["status"], "matches");
    for label in ["W2", "W3", "W4", "W5", "4"] {
        assert_eq!(blank[label]["status"], "not_required", "{label}");
        assert_eq!(filled[label]["status"], "should_be_blank", "{label}");
    }
    assert_eq!(run(json!({}))["W1"]["status"], "not_reported");
}

#[test]
fn single_touch_payroll_makes_a_blank_w1_not_required() {
    let run = |figures: Value| {
        let facts = json!({"payroll": {Q1: payroll()}, "single_touch_payroll": true});
        evaluate(&json!({Q1: figures}), &facts)["periods"][0]["payg_withholding"]["labels"].clone()
    };
    let blank = run(json!({"W2": "18000"}));
    assert_eq!(blank["W1"]["status"], "not_required");
    assert_eq!(blank["W2"]["status"], "matches");
    assert_eq!(blank["W5"]["status"], "not_reported");
    assert_eq!(run(json!({"W1": "90001"}))["W1"]["status"], "differs");
}

#[test]
fn facts_limits_and_the_ato_source_are_recorded() {
    let facts = json!({"large_withholder": false, "single_touch_payroll": true});
    let out = evaluate(&json!({}), &facts);
    let used = &out["facts_used"]["payg_withholding"];
    assert_eq!(used["large_withholder"], json!(false));
    assert_eq!(used["single_touch_payroll"], json!(true));
    assert_eq!(used["source_checked"], "2026-12-24");
    let source = out["sources"][3].as_str().expect("a source");
    assert!(source.ends_with("/pay-as-you-go-payg-withholding"));
    let limits = out["not_decided"].to_string();
    assert!(limits.contains("W1 to W5 and 4"));
    assert!(!limits.contains("1A and 1B, adjustments"));

    let unstated = evaluate(&json!({}), &json!({}));
    let used = unstated["facts_used"]["payg_withholding"]
        .as_object()
        .expect("an object");
    assert!(!used.contains_key("large_withholder"));
    assert!(!used.contains_key("single_touch_payroll"));
}

#[test]
fn an_absent_or_null_object_changes_nothing() {
    let mut without = request(&json!({Q1: {"G1": "0"}}), &Value::Null);
    let null = api::evaluate("reconcile-bas", &without).expect("null");
    without
        .as_object_mut()
        .expect("an object")
        .remove("payg_withholding");
    let absent = api::evaluate("reconcile-bas", &without).expect("absent");
    assert_eq!(null, absent);
    assert_eq!(absent["periods"][0].get("payg_withholding"), None);
    assert_eq!(absent["facts_used"].get("payg_withholding"), None);
    assert_eq!(
        refusal(&json!({Q1: {"W1": "1"}}), &Value::Null),
        "Unsupported BAS label 'W1' for '2026-Q1'."
    );
}

#[test]
fn payroll_counts_as_ledger_evidence_for_a_period() {
    let facts = json!({"payroll": {Q1: payroll()}});
    let unlodged = evaluate(&json!({}), &facts);
    assert_eq!(unlodged["not_lodged"], json!([Q1]));

    let withholding_only = evaluate(&json!({Q1: lodged()}), &facts);
    assert_eq!(withholding_only["no_ledger_lines"], json!([]));

    let mut with_gst = lodged();
    with_gst["G1"] = json!("1100");
    let gst = evaluate(&json!({Q1: with_gst}), &facts);
    assert_eq!(gst["no_ledger_lines"], json!([Q1]));

    let no_payroll = evaluate(&json!({Q1: lodged()}), &json!({}));
    assert_eq!(no_payroll["no_ledger_lines"], json!([Q1]));
}

#[test]
fn malformed_withholding_input_is_refused() {
    let money = "Payroll W2 for '2026-Q1' must be a non-negative Decimal, at most 2 decimal \
        places and 1e12.";
    for (facts, message) in [
        (json!([]), "payg_withholding must be an object or null."),
        (
            json!({"payrol": {}}),
            "Unknown payg_withholding field 'payrol'.",
        ),
        (
            json!({"payroll": []}),
            "payg_withholding payroll must be an object keyed by period label.",
        ),
        (
            json!({"payroll": {"2026-Q2": {}}}),
            "Payroll totals for unknown period '2026-Q2'.",
        ),
        (
            json!({"payroll": {Q1: []}}),
            "Payroll totals for '2026-Q1' must be an object.",
        ),
        (
            json!({"payroll": {Q1: {"W5": "1"}}}),
            "Unsupported payroll label 'W5' for '2026-Q1': supply W1, W2, W3 and W4.",
        ),
        (json!({"payroll": {Q1: {"W2": "-0.01"}}}), money),
        (json!({"payroll": {Q1: {"W2": "1.005"}}}), money),
        (json!({"payroll": {Q1: {"W2": 100}}}), money),
        (
            json!({"large_withholder": "yes"}),
            "payg_withholding large_withholder must be a boolean.",
        ),
        (
            json!({"single_touch_payroll": 1}),
            "payg_withholding single_touch_payroll must be a boolean.",
        ),
    ] {
        assert_eq!(refusal(&json!({}), &facts), message);
    }
    assert_eq!(
        refusal(&json!({Q1: {"W1": "1.50"}}), &json!({})),
        "Lodged W1 for '2026-Q1' must be whole non-negative dollars as a Decimal."
    );
}
