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

/// The withholding result for one period with these lodged figures and supplied facts.
fn stated(lodged: &Value, facts: &Value) -> Value {
    let out = evaluate(&json!({Q1: lodged}), &json!({Q1: facts}));
    out["periods"][0]["payg_withholding"].clone()
}

/// The withholding result for one period with these lodged figures and payroll totals.
fn period(lodged: &Value, payroll: &Value) -> Value {
    stated(lodged, &json!({"payroll": payroll}))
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
    let run = |figures: Value, totals: Value| {
        let facts = json!({"payroll": totals, "large_withholder": true});
        stated(&figures, &facts)["labels"].clone()
    };
    let blank = run(json!({"W1": "90000"}), payroll());
    let only_w1 = run(json!({"W1": "90000"}), json!({"W1": "90000.90"}));
    let filled = run(lodged(), payroll());
    for labels in [&blank, &only_w1, &filled] {
        assert_eq!(labels["W1"]["status"], "matches");
    }
    for label in ["W2", "W3", "W4", "W5", "4"] {
        assert_eq!(blank[label]["status"], "not_required", "{label}");
        assert_eq!(only_w1[label]["status"], "not_required", "{label}");
        assert_eq!(filled[label]["status"], "should_be_blank", "{label}");
    }
    assert_eq!(run(json!({}), payroll())["W1"]["status"], "not_reported");
}

#[test]
fn single_touch_payroll_makes_a_blank_w1_not_required() {
    let run = |figures: Value, totals: Value| {
        let facts = json!({"payroll": totals, "single_touch_payroll": true});
        stated(&figures, &facts)["labels"].clone()
    };
    let blank = run(json!({"W2": "18000"}), payroll());
    assert_eq!(blank["W1"]["status"], "not_required");
    assert_eq!(blank["W2"]["status"], "matches");
    assert_eq!(blank["W5"]["status"], "not_reported");
    let no_total = run(json!({}), json!({}));
    assert_eq!(no_total["W1"]["status"], "not_required");
    assert_eq!(no_total["W2"]["status"], "not_supplied");
    let filled = run(json!({"W1": "90001"}), payroll());
    assert_eq!(filled["W1"]["status"], "differs");
}

#[test]
fn a_statement_with_no_summary_section_has_no_label_4() {
    let run = |figures: Value, summary: Value| {
        let facts = json!({"payroll": payroll(), "summary_section": summary});
        stated(&figures, &facts)["labels"].clone()
    };
    let mut no_label_4 = lodged();
    no_label_4.as_object_mut().expect("an object").remove("4");
    let absent = run(no_label_4.clone(), json!(false));
    assert_eq!(absent["W5"]["status"], "matches");
    assert_eq!(absent["4"]["status"], "not_required");
    for summary in [json!(true), Value::Null] {
        let present = run(no_label_4.clone(), summary);
        assert_eq!(present["4"]["status"], "not_reported");
    }
    // The ATO's IAS I has no W5 box: its 9 adds W2, W4 and W3.
    let no_w5 = run(json!({"W1": "90000"}), json!(false));
    assert_eq!(no_w5["W5"]["status"], "not_required");
    let no_w5 = run(json!({"W1": "90000"}), json!(true));
    assert_eq!(no_w5["W5"]["status"], "not_reported");
}

#[test]
fn each_period_keeps_its_own_payroll_and_facts() {
    let q2 = "2026-Q2";
    let mut req = request(
        &json!({Q1: lodged(), q2: {"W1": "50000"}}),
        &json!({
            Q1: {"payroll": payroll(), "large_withholder": false},
            q2: {"payroll": {"W1": "50000.10"}, "large_withholder": true},
        }),
    );
    req["periods"]
        .as_array_mut()
        .expect("an array")
        .push(json!({"label": q2, "start": "2026-10-01", "end": "2026-12-31"}));
    let out = api::evaluate("reconcile-bas", &req).expect("a valid request");
    let label = |period: usize, label: &str| {
        out["periods"][period]["payg_withholding"]["labels"][label].clone()
    };
    assert_eq!(label(0, "W1")["ledger"], "90000.90");
    assert_eq!(label(0, "W2")["status"], "matches");
    assert_eq!(label(1, "W1")["ledger"], "50000.10");
    assert_eq!(label(1, "W1")["status"], "matches");
    assert_eq!(label(1, "W2")["status"], "not_required");

    // A period with no facts of its own takes none from another.
    req["payg_withholding"]
        .as_object_mut()
        .expect("an object")
        .remove(q2);
    let out = api::evaluate("reconcile-bas", &req).expect("a valid request");
    let labels = &out["periods"][1]["payg_withholding"]["labels"];
    assert_eq!(labels["W1"]["status"], "not_supplied");
    assert_eq!(labels["W2"]["status"], "not_supplied");
}

#[test]
fn a_period_with_no_gst_is_left_out_of_the_gst_error_limits() {
    let sale = |date: &str| {
        json!({
            "id": date, "side": "sale", "gst_code": "GST on Income", "gross": "1100.00",
            "gst": "100.00", "invoice_date": date
        })
    };
    let mut req = json!({
        "basis": "accruals",
        "periods": [
            {"label": "A", "start": "2026-01-01", "end": "2026-03-31", "due_date": "2026-04-28"},
            {"label": "B", "start": "2026-04-01", "end": "2026-06-30"}
        ],
        "lodged": {
            "A": {"G1": "1100", "1A": "90", "1B": "0"},
            "B": {"W1": "90000", "W2": "18000", "W5": "18000"}
        },
        "lines": [sale("2026-02-01")],
        "payg_withholding": {"B": {"payroll": payroll(), "summary_section": false}},
        "check_error_correction": true,
        "current_gst_turnover": "1000000",
        "correction_lodgment_date": "2026-10-28",
    });
    let out = api::evaluate("reconcile-bas", &req).expect("a valid request");
    let limits = &out["error_correction"];
    assert_eq!(limits["periods"].as_array().expect("an array").len(), 1);
    assert_eq!(limits["periods"][0]["period"], "A");
    assert_eq!(limits["net_debit_errors"], "10");
    assert_eq!(limits["all_periods_within_limits"], json!(true));

    // GST in the ledger and none lodged is still a period to assess.
    req["lines"]
        .as_array_mut()
        .expect("an array")
        .push(sale("2026-05-01"));
    req["periods"][1]["due_date"] = json!("2026-07-28");
    let out = api::evaluate("reconcile-bas", &req).expect("a valid request");
    let limits = &out["error_correction"];
    assert_eq!(limits["periods"][1]["error_kind"], "indeterminate");
    assert_eq!(limits["all_periods_within_limits"], json!(false));
}

#[test]
fn facts_limits_and_the_ato_source_are_recorded() {
    let facts = json!({"large_withholder": false, "summary_section": true});
    let out = evaluate(&json!({}), &json!({Q1: facts}));
    let used = &out["facts_used"]["payg_withholding"];
    assert_eq!(used["periods"], json!({Q1: facts}));
    assert_eq!(used["source_checked"], "2026-12-24");
    let source = out["sources"][3].as_str().expect("a source");
    assert!(source.ends_with("/pay-as-you-go-payg-withholding"));
    let limits = out["not_decided"].to_string();
    assert!(limits.contains("W1 to W5 and 4"));
    assert!(!limits.contains("1A and 1B, adjustments"));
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
    let facts = json!({Q1: {"payroll": payroll()}});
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
    let money = "payroll W2 for '2026-Q1' must be a non-negative Decimal, at most 2 decimal \
        places and 1e12.";
    for (facts, message) in [
        (
            json!([]),
            "payg_withholding must be an object keyed by period label, or null.",
        ),
        (
            json!({"2026-Q2": {}}),
            "payg_withholding for unknown period '2026-Q2'.",
        ),
        (
            json!({Q1: []}),
            "payg_withholding for '2026-Q1' must be an object.",
        ),
        (
            json!({Q1: {"payrol": {}}}),
            "Unknown payg_withholding field 'payrol' for '2026-Q1'.",
        ),
        (
            json!({Q1: {"payroll": []}}),
            "payroll for '2026-Q1' must be an object.",
        ),
        (
            json!({Q1: {"payroll": {"W5": "1"}}}),
            "Unsupported payroll label 'W5' for '2026-Q1': supply only W1, W2, W3, W4.",
        ),
        (json!({Q1: {"payroll": {"W2": "-0.01"}}}), money),
        (json!({Q1: {"payroll": {"W2": "1.005"}}}), money),
        (json!({Q1: {"payroll": {"W2": 100}}}), money),
        (
            json!({Q1: {"large_withholder": "yes"}}),
            "payg_withholding large_withholder for '2026-Q1' must be a boolean.",
        ),
        (
            json!({Q1: {"single_touch_payroll": 1}}),
            "payg_withholding single_touch_payroll for '2026-Q1' must be a boolean.",
        ),
        (
            json!({Q1: {"summary_section": "no"}}),
            "payg_withholding summary_section for '2026-Q1' must be a boolean.",
        ),
    ] {
        assert_eq!(refusal(&json!({}), &facts), message);
    }
    assert_eq!(
        refusal(&json!({Q1: {"W1": "1.50"}}), &json!({})),
        "Lodged W1 for '2026-Q1' must be whole non-negative dollars as a Decimal."
    );
}
