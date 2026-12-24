// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The inputs that `reconcile_bas` has beyond the Python server's.

use aus_accounting_mcp::{contracts, handler::AccountingServer};
use serde_json::{Value, json};

/// A lodged quarter and a draft in which every figure agrees.
fn request() -> Value {
    let period = |label: &str, start: &str, end: &str| {
        json!({
            "label": label, "start": start, "end": end,
            "lodged": {
                "G1": "1100", "1A": "100", "W1": "5000", "W2": "900", "W5": "900", "4": "900",
                "5A": "250", "8A": "1250", "9": "1250"
            },
            "payg_withholding": {
                "payroll": {"W1": "5000.00", "W2": "900.00", "W3": "0", "W4": "0"},
                "large_withholder": false, "single_touch_payroll": false, "summary_section": true
            },
            "activity_summary": {"5A": "250.00"}
        })
    };
    let sale = |id: &str, date: &str| {
        json!({
            "id": id, "side": "sale", "gst_code": "GST on Income", "gross": "1100.00",
            "gst": "100.00", "invoice_date": date
        })
    };
    json!({
        "basis": "accruals",
        "periods": [
            period("2026-Q1", "2026-07-01", "2026-09-30"),
            period("2026-Q2", "2026-10-01", "2026-12-31")
        ],
        "lines": [sale("S1", "2026-08-01"), sale("S2", "2026-11-01")],
        "year_to_date": {
            "start": "2026-07-01", "end": "2026-12-31", "draft": "2026-Q2",
            "ledger": {"G1": "2200.00", "1A": "200.00", "W1": "10000.00", "W2": "1800.00", "5A": "500.00"}
        },
        "graded_checks": true
    })
}

/// The result, once it has met the published input and output schemas.
fn call(arguments: &Value) -> Value {
    let tool = contracts::tool("reconcile_bas").expect("the tool");
    contracts::validate_schema(&tool["inputSchema"], arguments).expect("the input schema");
    let reply = AccountingServer.call("reconcile_bas", arguments);
    assert_eq!(reply["isError"], false, "{reply}");
    reply["structuredContent"].clone()
}

fn refusal(arguments: &Value) -> String {
    let reply = AccountingServer.call("reconcile_bas", arguments);
    assert_eq!(reply["isError"], true, "{reply}");
    reply["content"][0]["text"].as_str().expect("text").into()
}

fn remove(object: &mut Value, key: &str) {
    object
        .as_object_mut()
        .expect("an object")
        .remove(key)
        .expect(key);
}

#[test]
fn a_whole_statement_is_checked() {
    let out = call(&request());
    let period = &out["periods"][0];
    for (section, label) in [
        ("payg_withholding", "W1"),
        ("payg_withholding", "W2"),
        ("payg_withholding", "W5"),
        ("payg_withholding", "4"),
        ("activity_summary", "8A"),
        ("activity_summary", "9"),
    ] {
        assert_eq!(
            period[section]["labels"][label]["status"], "matches",
            "{label}"
        );
    }
    for label in ["G1", "1A", "W1", "W2", "5A"] {
        let row = &out["year_to_date"]["labels"][label];
        assert_eq!(row["status"], "matches", "{label}: {row}");
    }
    assert_eq!(out["graded_checks"]["counts"]["FAIL"], 0);
    assert_eq!(out["graded_checks"]["checks"][0]["reviewer"], Value::Null);
}

#[test]
fn a_wrong_figure_reaches_the_period_the_year_and_the_grades() {
    let mut req = request();
    req["periods"][0]["payg_withholding"]["payroll"]["W1"] = json!(" 5600.50 ");
    let out = call(&req);
    let row = &out["periods"][0]["payg_withholding"]["labels"]["W1"];
    assert_eq!(row["status"], "differs");
    assert_eq!(row["difference"], "600");
    let row = &out["year_to_date"]["labels"]["W1"];
    assert_eq!(row["changed"][0]["period"], "2026-Q1");
    let checks = out["graded_checks"]["checks"].as_array().expect("checks");
    let failed = checks.iter().filter(|check| check["grade"] == "FAIL");
    let failed: Vec<_> = failed
        .map(|check| (&check["check"], &check["label"]))
        .collect();
    let withholding = (&json!("payg_withholding"), &json!("W1"));
    assert!(failed.contains(&withholding), "{failed:?}");
}

#[test]
fn a_lodged_label_with_nothing_behind_it_is_not_supplied() {
    let mut req = request();
    for input in ["year_to_date", "graded_checks"] {
        remove(&mut req, input);
    }
    for period in req["periods"].as_array_mut().expect("periods") {
        remove(period, "payg_withholding");
        remove(period, "activity_summary");
    }
    // Only the first period lodges the labels.
    req["periods"][1]["lodged"] = json!({"G1": "1100", "1A": "100"});
    let period = call(&req)["periods"][0].clone();
    assert_eq!(
        period["payg_withholding"]["labels"]["W1"]["status"],
        "not_supplied"
    );
    let summary = &period["activity_summary"]["labels"]["8A"];
    assert_eq!(summary["status"], "not_supplied");
    assert_eq!(summary["ledger"], Value::Null);

    // An amount given as not known is never nil either.
    req["periods"][0]["activity_summary"] = json!({"5A": null, "5B": "10"});
    let period = call(&req)["periods"][0].clone();
    assert_eq!(
        period["activity_summary"]["labels"]["8A"]["not_supplied"],
        json!(["4", "5A"])
    );
}

#[test]
fn a_label_only_in_the_years_ledger_is_checked() {
    let mut req = request();
    for period in req["periods"].as_array_mut().expect("periods") {
        remove(period, "payg_withholding");
        remove(period, "activity_summary");
        period["lodged"] = json!({"G1": "1100", "1A": "100"});
    }
    for label in ["W1", "5A"] {
        req["year_to_date"]["ledger"] = json!({label: "10.00"});
        let row = &call(&req)["year_to_date"]["labels"][label];
        assert_eq!(row["status"], "not_reported", "{label}: {row}");
    }
}

#[test]
fn a_null_ledger_or_flag_means_the_same_as_none() {
    let mut without = request();
    remove(&mut without["year_to_date"], "ledger");
    remove(&mut without, "graded_checks");
    let mut nulls = request();
    nulls["year_to_date"]["ledger"] = Value::Null;
    nulls["graded_checks"] = Value::Null;
    assert_eq!(call(&nulls), call(&without));
}

#[test]
fn a_withholding_fact_counts_without_payroll_totals() {
    let mut req = request();
    req["periods"][0]["payg_withholding"] = json!({"large_withholder": true});
    let labels = call(&req)["periods"][0]["payg_withholding"]["labels"].clone();
    assert_eq!(labels["W1"]["status"], "not_supplied");
    assert_eq!(labels["W2"]["status"], "should_be_blank");
}

#[test]
fn a_gst_only_call_has_no_new_results() {
    let mut req = request();
    for input in ["year_to_date", "graded_checks"] {
        remove(&mut req, input);
    }
    for period in req["periods"].as_array_mut().expect("periods") {
        remove(period, "payg_withholding");
        remove(period, "activity_summary");
        period["lodged"] = json!({"G1": "1100", "1A": "100"});
    }
    let out = call(&req);
    let mut nulls = req.clone();
    nulls["year_to_date"] = Value::Null;
    nulls["graded_checks"] = json!(false);
    nulls["periods"][0]["payg_withholding"] = Value::Null;
    nulls["periods"][0]["activity_summary"] = Value::Null;
    assert_eq!(call(&nulls), out);
    for key in ["year_to_date", "graded_checks"] {
        assert_eq!(out.get(key), None, "{key}");
    }
    for key in ["payg_withholding", "activity_summary"] {
        assert_eq!(out["periods"][0].get(key), None, "{key}");
    }
}

/// Assert that each value, put at its place in the request, is refused with the text.
fn assert_refused(cases: &[(&str, Value, &str)]) {
    for (pointer, value, expected) in cases {
        let mut req = request();
        *req.pointer_mut(pointer).expect(pointer) = value.clone();
        let message = refusal(&req);
        assert!(message.contains(expected), "{pointer} {value}: {message}");
    }
}

#[test]
fn malformed_period_figures_are_refused_by_name() {
    assert_refused(&[
        (
            "/periods/0/lodged",
            json!({"W9": "1"}),
            "Input should be 'G1'",
        ),
        (
            "/periods/0/payg_withholding/payroll",
            json!({"W5": "1"}),
            "Input should be 'W1', 'W2', 'W3' or 'W4'",
        ),
        (
            "/periods/0/payg_withholding/payroll",
            json!({"W1": null}),
            "payg_withholding.payroll.W1",
        ),
        (
            "/periods/0/payg_withholding/payroll",
            json!({"W1": "1.234"}),
            "W1 must have no more than 2 decimal places",
        ),
        (
            "/periods/0/payg_withholding",
            json!({"stp": true}),
            "payg_withholding.stp",
        ),
        (
            "/periods/0/activity_summary",
            json!({"8A": "1"}),
            "Input should be '1C'",
        ),
        (
            "/periods/0/activity_summary",
            json!({"5A": 250}),
            "activity_summary.5A",
        ),
        (
            "/periods/0/activity_summary",
            json!({"5A": "x"}),
            "periods[2026-Q1].activity_summary.5A",
        ),
    ]);
}

#[test]
fn a_malformed_year_is_refused_by_name() {
    assert_refused(&[
        (
            "/year_to_date",
            json!({"start": "2026-07-01"}),
            "year_to_date.end",
        ),
        ("/year_to_date/end", json!("2026-12-32"), "year_to_date.end"),
        (
            "/year_to_date/end",
            json!("2026-12-30"),
            "periods must cover year_to_date exactly",
        ),
        (
            "/year_to_date/draft",
            json!("2026-Q3"),
            "year_to_date draft must be the label",
        ),
        (
            "/year_to_date/ledger",
            json!({"8A": "1"}),
            "year_to_date.ledger.8A",
        ),
        (
            "/year_to_date/ledger",
            json!({"1A": "x"}),
            "year_to_date.ledger.1A",
        ),
        ("/graded_checks", json!("yes"), "graded_checks"),
    ]);
}

/// Every label that the schema publishes must be accepted by the rules and the engine.
#[test]
fn every_published_label_is_accepted() {
    let schema = &contracts::tool("reconcile_bas").expect("the tool")["inputSchema"]["$defs"];
    let lodged = &schema["BasPeriodInput"]["properties"]["lodged"]["anyOf"][0]["propertyNames"];
    let summary = &schema["BasPeriodInput"]["properties"]["activity_summary"]["anyOf"][0];
    let payroll = &schema["PaygWithholdingInput"]["properties"]["payroll"]["anyOf"][0];
    let ledger = &schema["YearToDateInput"]["properties"]["ledger"]["anyOf"][0]["propertyNames"];
    for (labels, count, pointer) in [
        (lodged, 28, "/periods/0/lodged"),
        (&summary["propertyNames"], 12, "/periods/0/activity_summary"),
        (
            &payroll["propertyNames"],
            4,
            "/periods/0/payg_withholding/payroll",
        ),
        (ledger, 23, "/year_to_date/ledger"),
    ] {
        let labels = labels["enum"].as_array().expect("labels");
        assert_eq!(labels.len(), count, "{pointer}");
        for label in labels {
            let mut req = request();
            *req.pointer_mut(pointer).expect(pointer) =
                json!({label.as_str().expect("a label"): "1"});
            call(&req);
        }
    }
}

/// The Python server's contract is unchanged beneath the additions.
#[test]
fn the_recorded_contract_is_unchanged_beneath_the_additions() {
    let recorded: Value =
        serde_json::from_str(include_str!("../data/catalogue.v1.json")).expect("the catalogue");
    let tools = recorded["tools"].as_array().expect("tools");
    let named = |tool: &&Value| tool["name"] == "reconcile_bas";
    let mut before = tools.iter().find(named).expect("the tool").clone();
    for schema in ["inputSchema", "outputSchema"] {
        contracts::drop_schema_titles(&mut before[schema]);
    }
    let mut now = contracts::tool("reconcile_bas").expect("the tool").clone();
    let text = before["description"].as_str().expect("text").trim_end();
    assert!(now["description"].as_str().expect("text").starts_with(text));
    now["description"] = before["description"].clone();
    for (parent, keys) in [
        (
            "/inputSchema/$defs",
            ["PaygWithholdingInput", "YearToDateInput"],
        ),
        ("/inputSchema/properties", ["year_to_date", "graded_checks"]),
        (
            "/inputSchema/$defs/BasPeriodInput/properties",
            ["payg_withholding", "activity_summary"],
        ),
        (
            "/outputSchema/properties",
            ["year_to_date", "graded_checks"],
        ),
        (
            "/outputSchema/$defs/BasPeriodReconciliation/properties",
            ["payg_withholding", "activity_summary"],
        ),
    ] {
        for key in keys {
            remove(now.pointer_mut(parent).expect(parent), key);
        }
    }
    let labels = "/inputSchema/$defs/BasPeriodInput/properties/lodged/anyOf/0/propertyNames/enum";
    let labels = now.pointer_mut(labels).and_then(Value::as_array_mut);
    labels.expect("labels").truncate(7);
    assert_eq!(now, before);
}
