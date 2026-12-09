// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! MCP interface tests for `score_pcg_2021_4_risk`.

use aus_accounting_mcp::{contracts, handler::AccountingServer};
use serde_json::{Value, json};

fn call_ok(args: Value) -> Value {
    let reply = AccountingServer.call("score_pcg_2021_4_risk", &args);
    assert_eq!(reply["isError"], false, "unexpected error: {reply}");
    let sc = reply["structuredContent"].clone();
    let schema = &contracts::tool("score_pcg_2021_4_risk").unwrap()["outputSchema"];
    contracts::validate_schema(schema, &sc).expect("output matches outputSchema");
    sc
}

fn call_err(args: Value) -> String {
    let reply = AccountingServer.call("score_pcg_2021_4_risk", &args);
    assert_eq!(reply["isError"], true, "expected error: {reply}");
    reply["content"][0]["text"].as_str().unwrap().to_owned()
}

#[test]
fn gateway_and_scope_failures_return_outside_framework_with_no_risk_zone() {
    // Gateway failures work with or without scoring inputs supplied.
    for (g1, g2, expected_failed) in [
        (false, true, json!(["gateway_1"])),
        (true, false, json!(["gateway_2"])),
        (false, false, json!(["gateway_1", "gateway_2"])),
    ] {
        let out = call_ok(json!({
            "scope_confirmed": true,
            "gateway_1_passed": g1,
            "gateway_2_passed": g2,
            "income_year": "2025-26"
        }));
        assert_eq!(out["status"], "OUTSIDE_FRAMEWORK");
        assert_eq!(out["gateway_outcome"], "GATEWAY_FAILED");
        assert_eq!(out["failed_gateways"], expected_failed);
        assert!(out["risk_zone"].is_null());
        assert!(out["scores"].is_null());
        assert!(out["summary"].as_str().unwrap().contains("Part IVA"));
        assert!(
            out["caveats"][0]
                .as_str()
                .unwrap()
                .contains("NOT a safe harbour")
        );
    }

    // scope_confirmed: false returns OUTSIDE_FRAMEWORK even with otherwise Green-scoring inputs.
    let out_scope = call_ok(json!({
        "scope_confirmed": false,
        "gateway_1_passed": true,
        "gateway_2_passed": true,
        "ipp_profit_share_pct": 95,
        "effective_tax_rate_pct": 45,
        "benchmark_remuneration_pct": 210
    }));
    assert_eq!(out_scope["status"], "OUTSIDE_FRAMEWORK");
    assert_eq!(out_scope["scope_confirmed"], false);
    assert_eq!(out_scope["gateway_outcome"], "SCOPE_NOT_CONFIRMED");
    assert!(out_scope["risk_zone"].is_null());
    assert!(out_scope["scores"].is_null());
    assert!(
        out_scope["summary"]
            .as_str()
            .unwrap()
            .contains("paragraph 28")
    );
    assert!(out_scope["summary"].as_str().unwrap().contains("Part 2-42"));
}

#[test]
fn two_factor_scale_boundaries_never_score_missing_factor_3_as_zero() {
    // 2-factor Green (aggregate = 7: f1=4 at 50%, f2=3 at 30%) with explicit benchmark_remuneration_pct: null.
    let green = call_ok(json!({
        "scope_confirmed": true,
        "gateway_1_passed": true,
        "gateway_2_passed": true,
        "ipp_profit_share_pct": 50,
        "effective_tax_rate_pct": 30,
        "benchmark_remuneration_pct": null,
        "income_year": "2022-23"
    }));
    assert_eq!(green["scoring_scale"], "2_factor");
    assert_eq!(
        green["scores"],
        json!({"factor_1": 4, "factor_2": 3, "factor_3": null, "aggregate": 7})
    );
    assert_eq!(green["risk_zone"], "green");
    assert_eq!(green["risk_level"], "low");

    // 2-factor Amber (aggregate = 8: f1=4 at 50%, f2=4 at 29.99%) -> amber/moderate (not green as on 3-factor scale).
    let amber = call_ok(json!({
        "scope_confirmed": true,
        "gateway_1_passed": true,
        "gateway_2_passed": true,
        "ipp_profit_share_pct": 50,
        "effective_tax_rate_pct": 29.99,
        "benchmark_remuneration_pct": null
    }));
    assert_eq!(amber["scoring_scale"], "2_factor");
    assert_eq!(
        amber["scores"],
        json!({"factor_1": 4, "factor_2": 4, "factor_3": null, "aggregate": 8})
    );
    assert_eq!(amber["risk_zone"], "amber");

    // 2-factor Red (aggregate = 9: f1=5 at 49.99%, f2=4 at 25.01%) -> red/high.
    let red = call_ok(json!({
        "scope_confirmed": true,
        "gateway_1_passed": true,
        "gateway_2_passed": true,
        "ipp_profit_share_pct": 49.99,
        "effective_tax_rate_pct": 25.01
    }));
    assert_eq!(red["scoring_scale"], "2_factor");
    assert_eq!(red["scores"]["aggregate"], 9);
    assert_eq!(red["risk_zone"], "red");
}

#[test]
fn three_factor_scale_thresholds_and_paragraph_81_full_return() {
    for (f1, f2, f3, agg, zone) in [
        (60, 35, 100.01, 10, "green"),
        (60, 35, 100.0, 11, "amber"),
        (60, 35, 90.0, 12, "amber"),
        (60, 35, 70.0, 13, "red"),
    ] {
        let out = call_ok(json!({
            "scope_confirmed": true,
            "gateway_1_passed": true,
            "gateway_2_passed": true,
            "ipp_profit_share_pct": f1,
            "effective_tax_rate_pct": f2,
            "benchmark_remuneration_pct": f3
        }));
        assert_eq!(out["scoring_scale"], "3_factor");
        assert_eq!(out["scores"]["aggregate"], agg);
        assert_eq!(out["risk_zone"], zone);
    }

    // Paragraph 81: 100% returned to IPP is green with effective_tax_rate_pct omitted or explicit null.
    for args in [
        json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 100.0}),
        json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 100.0, "effective_tax_rate_pct": null}),
    ] {
        let full = call_ok(args);
        assert_eq!(full["scoring_scale"], "paragraph_81_full_return");
        assert_eq!(full["risk_zone"], "green");
        assert_eq!(full["scores"]["factor_1"], 1);
        assert!(full["scores"]["factor_2"].is_null());
        assert!(full["scores"]["aggregate"].is_null());
    }
}

#[test]
fn exact_band_boundaries_across_all_three_factors() {
    for (p1, expected) in [
        (90.01, 1),
        (90.0, 2),
        (75.01, 2),
        (75.0, 3),
        (60.01, 3),
        (60.0, 4),
        (50.0, 4),
        (49.99, 5),
        (25.01, 5),
        (25.0, 6),
    ] {
        let out = call_ok(
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": p1, "effective_tax_rate_pct": 40}),
        );
        assert_eq!(out["scores"]["factor_1"], expected, "f1={p1}");
    }
    for (p2, expected) in [
        (40.01, 1),
        (40.0, 2),
        (35.0, 3),
        (30.0, 3),
        (29.99, 4),
        (25.0, 5),
        (20.0, 6),
    ] {
        let out = call_ok(
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": p2}),
        );
        assert_eq!(out["scores"]["factor_2"], expected, "f2={p2}");
    }
    for (p3, expected) in [
        (200.01, 1),
        (200.0, 2),
        (150.0, 3),
        (100.0, 4),
        (90.0, 5),
        (70.0, 6),
    ] {
        let out = call_ok(
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": 35, "benchmark_remuneration_pct": p3}),
        );
        assert_eq!(out["scores"]["factor_3"], expected, "f3={p3}");
    }
}

#[test]
fn invalid_inputs_and_missing_fields_refuse_explicitly() {
    for (args, expected) in [
        (
            json!({"gateway_1_passed": true, "gateway_2_passed": true}),
            "scope_confirmed",
        ),
        (
            json!({"scope_confirmed": "true", "gateway_1_passed": true, "gateway_2_passed": true}),
            "scope_confirmed",
        ),
        (
            json!({"scope_confirmed": null, "gateway_1_passed": true, "gateway_2_passed": true}),
            "scope_confirmed",
        ),
        (
            json!({"scope_confirmed": true, "gateway_2_passed": true}),
            "gateway_1_passed",
        ),
        (
            json!({"scope_confirmed": true, "gateway_1_passed": true}),
            "gateway_2_passed",
        ),
        (
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "effective_tax_rate_pct": 35}),
            "ipp_profit_share_pct",
        ),
        (
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80}),
            "effective_tax_rate_pct",
        ),
        (
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 101, "effective_tax_rate_pct": 35}),
            "ipp_profit_share_pct",
        ),
        (
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": "80", "effective_tax_rate_pct": 35}),
            "ipp_profit_share_pct",
        ),
        (
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80.123, "effective_tax_rate_pct": 35}),
            "2 decimal places",
        ),
    ] {
        assert!(call_err(args).contains(expected), "{expected}");
    }
}

#[test]
fn invalid_income_years_and_extra_fields_refuse_explicitly() {
    for (args, expected) in [
        (
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": 35, "income_year": "1900-01"}),
            "2022-23",
        ),
        (
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": 35, "income_year": "2021-22"}),
            "2022-23",
        ),
        (
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": 35, "income_year": "2027-28"}),
            "2022-23",
        ),
        (
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": 35, "income_year": 2025}),
            "income_year",
        ),
        (
            json!({"scope_confirmed": true, "gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": 35, "extra": 1}),
            "unsupported arguments",
        ),
    ] {
        assert!(call_err(args).contains(expected), "{expected}");
    }
}
