// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Graded checks: every comparison in the output, with a grade, a reason and its figures.

use gst_review::api;
use serde_json::Value;
use serde_json::json;

const Q1: &str = "2026-Q1";

/// A quarter in which every supplied figure agrees.
fn request() -> Value {
    json!({
        "basis": "accruals",
        "periods": [{"label": Q1, "start": "2026-07-01", "end": "2026-09-30"}],
        "lodged": {Q1: {
            "G1": "1100", "1A": "100", "W1": "5000", "W2": "900", "W5": "900", "4": "900",
            "5A": "250", "8A": "1250", "9": "1250"
        }},
        "lines": [{
            "id": "S1", "side": "sale", "gst_code": "GST on Income",
            "gross": "1100.00", "gst": "100.00", "invoice_date": "2026-08-01"
        }],
        "payg_withholding": {Q1: {"payroll": {
            "W1": "5000.00", "W2": "900.00", "W3": "0.00", "W4": "0.00"
        }}},
        "activity_summary": {Q1: {"5A": "250.00"}},
        "graded_checks": true
    })
}

fn evaluate(req: &Value) -> Value {
    api::evaluate("reconcile-bas", req).expect("a valid request")
}

fn checks(req: &Value) -> Vec<Value> {
    let out = evaluate(req);
    let list = out["graded_checks"]["checks"].as_array();
    list.expect("an array").clone()
}

/// The checks named `check` for `label`, or for no label.
fn find(req: &Value, check: &str, label: Option<&str>) -> Vec<Value> {
    let mut found = checks(req);
    found.retain(|c| c["check"] == check && c["label"].as_str() == label);
    found
}

/// The grade of the only such check.
fn grade(req: &Value, check: &str, label: Option<&str>) -> String {
    let found = find(req, check, label);
    assert_eq!(found.len(), 1, "{check} {label:?}: {found:?}");
    found[0]["grade"].as_str().expect("a grade").into()
}

fn remove(object: &mut Value, key: &str) {
    let object = object.as_object_mut().expect("an object");
    object.remove(key).expect("a key to remove");
}

#[test]
fn agreeing_figures_pass_and_leave_people_their_fields() {
    let out = evaluate(&request());
    let graded = &out["graded_checks"];
    assert_eq!(graded["counts"]["FAIL"], 0);
    assert_eq!(graded["counts"]["WARN"], 0);
    let list = graded["checks"].as_array().expect("an array");
    for (check, label) in [
        ("gst", "G1"),
        ("gst", "1A"),
        ("payg_withholding", "W1"),
        ("payg_withholding", "4"),
        ("payg_withholding_sum", "4"),
        ("activity_summary", "5A"),
        ("activity_summary", "8A"),
        ("activity_summary", "9"),
        ("activity_summary_sum", "9"),
    ] {
        assert_eq!(
            grade(&request(), check, Some(label)),
            "PASS",
            "{check} {label}"
        );
    }
    // Nothing to report at G11, and it was left blank.
    assert_eq!(grade(&request(), "gst", Some("G11")), "INFORM");
    for check in list {
        assert_eq!(check["preparer"], Value::Null);
        assert_eq!(check["reviewer"], Value::Null);
        assert_eq!(check["period"], Q1);
        assert!(check["reason"].as_str().is_some_and(|r| r.ends_with('.')));
    }
    let counted: u64 = ["PASS", "WARN", "FAIL", "INFORM"]
        .iter()
        .filter_map(|grade| graded["counts"][grade].as_u64())
        .sum();
    assert_eq!(usize::try_from(counted).expect("a count"), list.len());
}

#[test]
fn a_check_carries_the_figures_it_graded() {
    let mut req = request();
    req["lodged"][Q1]["1A"] = json!("90");
    let out = evaluate(&req);
    let check = find(&req, "gst", Some("1A")).remove(0);
    assert_eq!(check["grade"], "FAIL");
    assert_eq!(check["reason"], "The lodged figure differs.");
    assert_eq!(check["figures"], out["periods"][0]["labels"]["1A"]);
    assert_eq!(check["figures"]["difference"], "10");
}

#[test]
fn amounts_left_blank_fail_and_simpler_bas_labels_warn() {
    let mut req = request();
    for label in ["1A", "W2", "5A"] {
        remove(&mut req["lodged"][Q1], label);
    }
    assert_eq!(grade(&req, "gst", Some("1A")), "FAIL");
    assert_eq!(grade(&req, "payg_withholding", Some("W2")), "FAIL");
    assert_eq!(grade(&req, "activity_summary", Some("5A")), "FAIL");

    let mut req = request();
    req["lines"][0]["gst_code"] = json!("GST Free Income");
    req["lines"][0]["gst"] = json!("0.00");
    assert_eq!(grade(&req, "gst", Some("G3")), "WARN");
}

#[test]
fn missing_figures_warn_and_labels_never_given_have_no_check() {
    let mut req = request();
    remove(&mut req["payg_withholding"][Q1]["payroll"], "W1");
    remove(&mut req["activity_summary"][Q1], "5A");
    assert_eq!(grade(&req, "payg_withholding", Some("W1")), "WARN");
    assert_eq!(grade(&req, "activity_summary", Some("5A")), "WARN");
    assert_eq!(
        find(&req, "activity_summary", Some("6A")),
        Vec::<Value>::new()
    );
}

#[test]
fn a_label_the_ato_does_not_want_fails_if_completed() {
    let mut req = request();
    req["payg_withholding"][Q1]["large_withholder"] = json!(true);
    assert_eq!(grade(&req, "payg_withholding", Some("W2")), "FAIL");
    remove(&mut req["lodged"][Q1], "W2");
    assert_eq!(grade(&req, "payg_withholding", Some("W2")), "INFORM");
}

#[test]
fn periods_without_figures_or_ledger_lines_warn() {
    let mut req = request();
    req["lodged"] = json!({});
    assert_eq!(grade(&req, "lodged", None), "WARN");
    assert_eq!(checks(&req).len(), 1);

    // Nothing at all is known about this period.
    req["lines"] = json!([]);
    req["payg_withholding"] = json!({});
    req["activity_summary"] = json!({});
    assert_eq!(checks(&req), Vec::<Value>::new());

    // GST was lodged and no ledger line supports it.
    let mut req = request();
    req["lines"] = json!([]);
    assert_eq!(grade(&req, "gst", Some("1A")), "WARN");
    assert_eq!(find(&req, "gst", Some("G11")), Vec::<Value>::new());
}

#[test]
fn a_negative_ledger_total_warns() {
    let mut req = request();
    req["lines"][0]["gross"] = json!("-1100.00");
    req["lines"][0]["gst"] = json!("-100.00");
    assert_eq!(grade(&req, "gst", Some("1A")), "WARN");
}

#[test]
fn a_blank_total_with_an_unknown_part_warns() {
    let mut req = request();
    remove(&mut req["payg_withholding"][Q1]["payroll"], "W4");
    for label in ["W5", "4", "8A", "9"] {
        remove(&mut req["lodged"][Q1], label);
    }
    for (check, label) in [
        ("payg_withholding", "4"),
        ("activity_summary", "8A"),
        ("activity_summary", "9"),
    ] {
        assert_eq!(grade(&req, check, Some(label)), "WARN", "{label}");
    }
    // W4 itself was neither lodged nor supplied.
    assert_eq!(
        find(&req, "payg_withholding", Some("W4")),
        Vec::<Value>::new()
    );

    // Nothing was given for withholding, so its totals have no check either.
    req["payg_withholding"] = json!({});
    for label in ["W1", "W2"] {
        remove(&mut req["lodged"][Q1], label);
    }
    assert_eq!(
        find(&req, "payg_withholding", Some("4")),
        Vec::<Value>::new()
    );
}

#[test]
fn lines_left_out_of_a_label_are_listed() {
    let line = |id: &str, code: &str, gst: &str, date: &str| {
        json!({
            "id": id, "side": "sale", "gst_code": code, "gross": "11.00", "gst": gst,
            "invoice_date": date
        })
    };
    let mut req = request();
    let lines = req["lines"].as_array_mut().expect("lines");
    lines.push(line("LATE", "GST on Income", "1.00", "2027-02-01"));
    lines.push(line("LOAN", "BAS Excluded", "0.00", "2026-08-02"));
    let kept = find(&req, "lines_kept_out", None).remove(0);
    assert_eq!(kept["grade"], "INFORM");
    assert_eq!(kept["period"], Q1);
    assert_eq!(kept["figures"]["items"], json!(["LOAN"]));
    let outside = find(&req, "outside_periods", None).remove(0);
    assert_eq!(outside["grade"], "WARN");
    assert_eq!(outside["period"], Value::Null);
    assert_eq!(outside["figures"]["items"], json!(["LATE"]));
    assert_eq!(find(&req, "unpaid", None), Vec::<Value>::new());
}

#[test]
fn cash_basis_lists_unpaid_lines_and_timing() {
    let mut req = request();
    req["basis"] = json!("cash");
    req["periods"] = json!([
        {"label": Q1, "start": "2026-07-01", "end": "2026-09-30"},
        {"label": "2026-Q2", "start": "2026-10-01", "end": "2026-12-31"}
    ]);
    let mut open = req["lines"][0].clone();
    open["id"] = json!("OPEN");
    req["lines"][0]["payment_date"] = json!("2026-10-05");
    req["lines"].as_array_mut().expect("lines").push(open);
    let unpaid = find(&req, "unpaid", None).remove(0);
    assert_eq!(unpaid["grade"], "INFORM");
    assert_eq!(unpaid["figures"]["items"], json!(["OPEN"]));
    let timing = find(&req, "timing", None).remove(0);
    assert_eq!(timing["grade"], "INFORM");
    assert_eq!(timing["figures"]["items"], json!(["S1", "OPEN"]));
    // Every line of the first quarter falls elsewhere, so its lodged 1A has no support.
    let mut first = find(&req, "gst", Some("1A"));
    first.retain(|check| check["period"] == Q1);
    assert_eq!(first[0]["grade"], "FAIL");
}

#[test]
fn the_bank_reconciliation_is_graded_when_stated() {
    assert_eq!(
        find(&request(), "bank_reconciliation", None),
        Vec::<Value>::new()
    );
    for (reconciled, expected) in [(true, "PASS"), (false, "FAIL")] {
        let mut req = request();
        req["bank_reconciled"] = json!(reconciled);
        assert_eq!(grade(&req, "bank_reconciliation", None), expected);
    }
}

#[test]
fn the_year_to_date_is_graded() {
    let year = |total: &str| {
        let mut req = request();
        req["year_to_date"] = json!({
            "start": "2026-07-01", "end": "2026-09-30", "ledger": {"1A": "100.00", "W1": total}
        });
        req
    };
    assert_eq!(grade(&year("5000.00"), "year_to_date", Some("1A")), "PASS");
    assert_eq!(grade(&year("5000.00"), "year_to_date", Some("W1")), "PASS");
    assert_eq!(grade(&year("6000.00"), "year_to_date", Some("W1")), "FAIL");
    // The ledger's total for W2 was not supplied.
    assert_eq!(grade(&year("5000.00"), "year_to_date", Some("W2")), "WARN");

    // The year agrees, but there is no payroll figure to show the period does.
    let mut req = year("5000.00");
    remove(&mut req["payg_withholding"][Q1]["payroll"], "W1");
    assert_eq!(grade(&req, "year_to_date", Some("W1")), "WARN");

    // Errors that cancel out still fail.
    let mut req = year("10000.00");
    req["periods"] = json!([
        {"label": Q1, "start": "2026-07-01", "end": "2026-09-30"},
        {"label": "2026-Q2", "start": "2026-10-01", "end": "2026-12-31"}
    ]);
    req["year_to_date"]["end"] = json!("2026-12-31");
    req["payg_withholding"]["2026-Q2"] = json!({"payroll": {"W1": "5000.00"}});
    req["lodged"][Q1]["W1"] = json!("4000");
    req["lodged"]["2026-Q2"] = json!({"W1": "6000"});
    let check = find(&req, "year_to_date", Some("W1")).remove(0);
    assert_eq!(check["figures"]["status"], "offsets");
    assert_eq!(check["grade"], "FAIL");
}

#[test]
fn the_error_correction_limits_are_graded() {
    let correct = |lodged_1a: &str, date: &str| {
        let mut req = request();
        req["periods"][0]["due_date"] = json!("2026-10-28");
        req["lodged"][Q1]["1A"] = json!(lodged_1a);
        req["lodged"][Q1]["1B"] = json!("0");
        req["check_error_correction"] = json!(true);
        req["current_gst_turnover"] = json!("1000000");
        req["correction_lodgment_date"] = json!(date);
        req
    };
    let soon = "2027-01-15";
    assert_eq!(
        grade(&correct("100", soon), "error_correction", None),
        "PASS"
    );
    assert_eq!(
        grade(&correct("90", soon), "error_correction", None),
        "INFORM"
    );
    let late = correct("90", "2029-01-15");
    assert_eq!(grade(&late, "error_correction", None), "FAIL");

    let mut unknown = correct("100", soon);
    remove(&mut unknown["lodged"][Q1], "1B");
    let check = find(&unknown, "error_correction", None).remove(0);
    assert_eq!(check["grade"], "WARN");
    assert_eq!(check["figures"].get("authority"), None);

    // The only period is the draft, so there is no lodged statement to hold an error.
    let mut draft = correct("90", soon);
    draft["year_to_date"] = json!({
        "start": "2026-07-01", "end": "2026-09-30", "draft": Q1, "ledger": {}
    });
    assert_eq!(grade(&draft, "error_correction", None), "INFORM");
}

#[test]
fn output_without_the_flag_is_unchanged() {
    let mut absent = request();
    remove(&mut absent, "graded_checks");
    let out = evaluate(&absent);
    for off in [Value::Null, json!(false)] {
        let mut req = request();
        req["graded_checks"] = off;
        assert_eq!(evaluate(&req), out);
    }
    let mut with = evaluate(&request());
    remove(&mut with, "graded_checks");
    remove(&mut with["facts_used"], "graded_checks");
    let notes = with["not_decided"].as_array_mut().expect("an array");
    let note = notes.pop().expect("a note");
    assert!(note.as_str().is_some_and(|n| n.contains("ready to lodge")));
    assert_eq!(with, out);

    let mut req = request();
    req["graded_checks"] = json!("yes");
    let refusal = api::evaluate("reconcile-bas", &req).expect_err("a refusal");
    assert_eq!(refusal, "graded_checks must be a boolean.");
}
