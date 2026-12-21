// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Integration tests for BAS full-label tracing (`trace_all`), bank
//! reconciliation holds (`bank_reconciled` / `unreconciled_bank_lines`) and
//! Division 48 GST group consolidation (`gst_group_members`).

use gst_review::api;
use serde_json::Value;
use serde_json::json;

fn base_periods() -> Value {
    json!([{"label": "2026-Q1", "start": "2026-07-01", "end": "2026-09-30"}])
}

#[test]
fn trace_all_true_and_false_control_label_line_tracing() {
    let make = |trace: bool| {
        json!({
            "basis": "accruals",
            "trace_all": trace,
            "periods": base_periods(),
            "lodged": {"2026-Q1": {"G1": "1100", "1A": "100"}},
            "lines": [
                {
                    "id": "S1", "side": "sale", "gst_code": "GST on Income",
                    "gross": "1100.00", "gst": "100.00", "invoice_date": "2026-07-15"
                },
                {
                    "id": "P1", "side": "purchase", "gst_code": "GST on Expenses",
                    "gross": "220.00", "gst": "20.00", "invoice_date": "2026-07-20"
                }
            ]
        })
    };
    let on = api::evaluate("reconcile-bas", &make(true)).expect("trace_all true");
    assert_eq!(on["facts_used"]["trace_all"], json!(true));
    assert_eq!(on["periods"][0]["labels"]["G1"]["lines"], json!(["S1"]));
    assert_eq!(on["periods"][0]["labels"]["1A"]["lines"], json!(["S1"]));
    assert_eq!(on["periods"][0]["labels"]["G11"]["lines"], json!(["P1"]));
    assert_eq!(on["periods"][0]["labels"]["1B"]["lines"], json!(["P1"]));

    let off = api::evaluate("reconcile-bas", &make(false)).expect("trace_all false");
    assert_eq!(off["facts_used"]["trace_all"], json!(false));
    assert_eq!(off["periods"][0]["labels"]["G1"]["lines"], json!([]));
    assert_eq!(off["periods"][0]["labels"]["G11"]["lines"], json!([]));

    let bad = json!({
        "basis": "accruals", "trace_all": "yes", "periods": base_periods(),
        "lodged": {}, "lines": []
    });
    assert_eq!(
        api::evaluate("reconcile-bas", &bad).expect_err("bad trace_all"),
        "trace_all must be a boolean."
    );
}

#[test]
fn bank_reconciliation_hold_gate_covers_all_combinations() {
    let run = |extra: Value| {
        let mut req = json!({
            "basis": "accruals", "periods": base_periods(), "lodged": {}, "lines": []
        });
        for (k, v) in extra.as_object().expect("extra obj") {
            req[k] = v.clone();
        }
        api::evaluate("reconcile-bas", &req)
    };

    let clean =
        run(json!({"bank_reconciled": true, "unreconciled_bank_lines": []})).expect("clean");
    assert_eq!(clean["hold"], json!(false));
    assert_eq!(clean["hold_reasons"], json!([]));
    assert_eq!(clean["facts_used"]["bank_reconciled"], json!(true));
    assert!(clean["not_decided"].as_array().expect("arr").len() > 5);

    // Empty unreconciled_bank_lines without bank_reconciled still holds!
    let unconfirmed = run(json!({"unreconciled_bank_lines": []})).expect("unconfirmed");
    assert_eq!(unconfirmed["hold"], json!(true));
    assert!(
        unconfirmed["hold_reasons"][0]
            .as_str()
            .expect("str")
            .contains("not confirmed")
    );

    let flag_only = run(json!({"bank_reconciled": false})).expect("flag only");
    assert_eq!(flag_only["hold"], json!(true));
    assert_eq!(flag_only["hold_reasons"].as_array().expect("arr").len(), 1);

    let both = run(json!({"bank_reconciled": false, "unreconciled_bank_lines": ["B1", "B2"]}))
        .expect("both");
    assert_eq!(both["hold_reasons"].as_array().expect("arr").len(), 2);
    assert_eq!(both["unreconciled_bank_lines"], json!(["B1", "B2"]));

    let conflict =
        run(json!({"bank_reconciled": true, "unreconciled_bank_lines": ["B1"]})).expect("conflict");
    assert_eq!(conflict["hold"], json!(true));
    assert!(
        conflict["hold_reasons"][0]
            .as_str()
            .expect("str")
            .contains("marked complete")
    );

    let lines_only = run(json!({"unreconciled_bank_lines": ["B1"]})).expect("lines only");
    assert_eq!(lines_only["hold_reasons"].as_array().expect("arr").len(), 2);

    assert!(run(json!({"bank_reconciled": "no"})).is_err());
    assert!(run(json!({"unreconciled_bank_lines": "B1"})).is_err());
    assert!(run(json!({"unreconciled_bank_lines": ["B1", "B1"]})).is_err());
    assert!(run(json!({"unreconciled_bank_lines": [""]})).is_err());
}

#[test]
fn gst_group_excludes_division_48_intra_group_supplies_and_reports_members() {
    let input = json!({
        "basis": "accruals", "trace_all": true,
        "gst_group_members": ["HoldCo", "OpCo"],
        "periods": base_periods(),
        "lodged": {"2026-Q1": {"G1": "1100", "G11": "220", "1A": "100", "1B": "20"}},
        "lines": [
            {
                "id": "EXT-S1", "entity": "OpCo", "counterparty_entity": "External",
                "side": "sale", "gst_code": "GST on Income",
                "gross": "1100.00", "gst": "100.00", "invoice_date": "2026-07-10"
            },
            {
                "id": "INTRA-S1", "entity": "HoldCo", "counterparty_entity": "OpCo",
                "side": "sale", "gst_code": "INTERCO",
                "gross": "5500.00", "gst": "500.00", "invoice_date": "2026-07-15"
            },
            {
                "id": "INTRA-P1", "entity": "OpCo", "counterparty_entity": "HoldCo",
                "side": "purchase", "gst_code": "GST on Expenses",
                "gross": "5500.00", "gst": "500.00", "invoice_date": "2026-07-15"
            },
            {
                "id": "EXT-P1", "entity": "HoldCo", "counterparty_entity": null,
                "side": "purchase", "gst_code": "GST on Expenses",
                "gross": "220.00", "gst": "20.00", "invoice_date": "2026-08-01"
            }
        ]
    });
    let out = api::evaluate("reconcile-bas", &input).expect("gst group succeeds");
    assert_eq!(
        out["facts_used"]["gst_group_members"],
        json!(["HoldCo", "OpCo"])
    );
    assert!(
        out["facts_used"]["gst_group_authority"]
            .as_str()
            .expect("auth")
            .contains("Division 48")
    );
    assert!(out["not_decided"].as_array().expect("arr").len() >= 7);
    let p = &out["periods"][0];
    assert_eq!(p["intra_group_excluded"], json!(["INTRA-S1", "INTRA-P1"]));
    assert_eq!(p["labels"]["G1"]["lines"], json!(["EXT-S1"]));
    assert_eq!(p["by_member"]["OpCo"]["G1"]["ledger"], "1100.00");
    assert_eq!(p["by_member"]["HoldCo"]["G11"]["ledger"], "220.00");
}

#[test]
fn gst_group_cash_basis_credit_notes_and_gst_exclusive_g1() {
    let input = json!({
        "basis": "cash", "g1_includes_gst": false, "trace_all": true,
        "gst_group_members": ["HoldCo", "OpCo"],
        "periods": base_periods(),
        "lodged": {},
        "lines": [
            {
                "id": "S1", "entity": "OpCo", "side": "sale", "gst_code": "GST",
                "gross": "110.55", "gst": "10.05",
                "invoice_date": "2026-07-05", "payment_date": "2026-07-10"
            },
            {
                "id": "CR1", "entity": "HoldCo", "side": "sale", "gst_code": "GST",
                "gross": "-55.55", "gst": "-5.05",
                "invoice_date": "2026-07-12", "payment_date": "2026-07-15"
            },
            {
                "id": "UNPAID-IG", "entity": "HoldCo", "counterparty_entity": "OpCo",
                "side": "sale", "gst_code": "GST", "gross": "220.00", "gst": "20.00",
                "invoice_date": "2026-09-20", "payment_date": null
            }
        ]
    });
    let out = api::evaluate("reconcile-bas", &input).expect("cash group");
    let p = &out["periods"][0];
    assert_eq!(p["labels"]["G1"]["ledger"], "50.00");
    assert_eq!(p["labels"]["G1"]["ledger_whole_dollars"], "50");
    assert_eq!(p["by_member"]["OpCo"]["G1"]["ledger_whole_dollars"], "100");
    assert_eq!(
        p["by_member"]["HoldCo"]["G1"]["ledger_whole_dollars"],
        "-50"
    );
    assert_eq!(out["unpaid"], json!(["UNPAID-IG"]));
    assert_eq!(p["timing"], json!(["UNPAID-IG"]));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven GST group validation test"
)]
fn gst_group_rejects_invalid_member_lists_and_line_entities() {
    let eval = |req: Value| api::evaluate("reconcile-bas", &req).expect_err("must fail");
    let line = |extra: Value| {
        let mut base = json!({
            "id": "L1", "side": "sale", "gst_code": "GST",
            "gross": "110", "gst": "10", "invoice_date": "2026-07-10"
        });
        for (k, v) in extra.as_object().expect("obj") {
            base[k] = v.clone();
        }
        base
    };

    assert!(
        eval(json!({
            "basis": "accruals", "gst_group_members": ["OnlyOne"],
            "periods": base_periods(), "lodged": {}, "lines": []
        }))
        .contains("at least 2")
    );
    assert!(
        eval(json!({
            "basis": "accruals", "gst_group_members": ["A", "A"],
            "periods": base_periods(), "lodged": {}, "lines": []
        }))
        .contains("at least 2")
    );
    assert!(
        eval(json!({
            "basis": "accruals", "gst_group_members": ["A", "B"],
            "periods": base_periods(), "lodged": {}, "lines": [line(json!({}))]
        }))
        .contains("needs an entity")
    );
    assert!(
        eval(json!({
            "basis": "accruals", "gst_group_members": ["A", "B"],
            "periods": base_periods(), "lodged": {}, "lines": [line(json!({"entity": "C"}))]
        }))
        .contains("is not in gst_group_members")
    );
    assert!(
        eval(json!({
            "basis": "accruals", "gst_group_members": ["A", "B"],
            "periods": base_periods(), "lodged": {},
            "lines": [line(json!({"entity": "A", "counterparty_entity": "A"}))]
        }))
        .contains("cannot equal its own entity")
    );
    assert!(
        eval(json!({
            "basis": "accruals", "periods": base_periods(), "lodged": {},
            "lines": [line(json!({"entity": ""}))]
        }))
        .contains("entity must be a non-empty string or null")
    );
    assert!(
        eval(json!({
            "basis": "accruals", "periods": base_periods(), "lodged": {},
            "lines": [line(json!({"counterparty_entity": 123}))]
        }))
        .contains("counterparty_entity must be a non-empty string or null")
    );
}
