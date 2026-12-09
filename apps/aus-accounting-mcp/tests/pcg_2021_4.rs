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
fn gateway_failures_return_outside_framework_with_no_risk_zone() {
    for (g1, g2, expected_failed) in [
        (false, true, json!(["gateway_1"])),
        (true, false, json!(["gateway_2"])),
        (false, false, json!(["gateway_1", "gateway_2"])),
    ] {
        let out = call_ok(json!({
            "gateway_1_passed": g1,
            "gateway_2_passed": g2,
            "ipp_profit_share_pct": 95,
            "effective_tax_rate_pct": 45,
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
}

#[test]
fn two_factor_scale_boundaries_never_score_missing_factor_3_as_zero() {
    // 2-factor Green (aggregate = 7: f1=4 at 50%, f2=3 at 30%) -> green/low.
    let green = call_ok(json!({
        "gateway_1_passed": true,
        "gateway_2_passed": true,
        "ipp_profit_share_pct": 50,
        "effective_tax_rate_pct": 30
    }));
    assert_eq!(green["scoring_scale"], "2_factor");
    assert_eq!(
        green["scores"],
        json!({"factor_1": 4, "factor_2": 3, "factor_3": null, "aggregate": 7})
    );
    assert_eq!(green["risk_zone"], "green");
    assert_eq!(green["risk_level"], "low");

    // 2-factor Amber (aggregate = 8: f1=4 at 50%, f2=4 at 29.99%) -> amber/moderate.
    // Proves omitted Factor 3 is NOT scored as 0 (8 would be green on 3-factor scale!).
    let amber = call_ok(json!({
        "gateway_1_passed": true,
        "gateway_2_passed": true,
        "ipp_profit_share_pct": 50,
        "effective_tax_rate_pct": 29.99
    }));
    assert_eq!(amber["scoring_scale"], "2_factor");
    assert_eq!(
        amber["scores"],
        json!({"factor_1": 4, "factor_2": 4, "factor_3": null, "aggregate": 8})
    );
    assert_eq!(amber["risk_zone"], "amber");
    assert_eq!(amber["risk_level"], "moderate");

    // 2-factor Red (aggregate = 9: f1=5 at 49.99%, f2=4 at 25.01%) -> red/high.
    // Proves omitted Factor 3 is NOT scored as 0 (9 would be green on 3-factor scale!).
    let red = call_ok(json!({
        "gateway_1_passed": true,
        "gateway_2_passed": true,
        "ipp_profit_share_pct": 49.99,
        "effective_tax_rate_pct": 25.01
    }));
    assert_eq!(red["scoring_scale"], "2_factor");
    assert_eq!(red["scores"]["aggregate"], 9);
    assert_eq!(red["risk_zone"], "red");
    assert_eq!(red["risk_level"], "high");
}

#[test]
fn three_factor_scale_thresholds_and_paragraph_81_full_return() {
    for (f1, f2, f3, agg, zone) in [
        (60, 35, 100.01, 10, "green"), // 4 + 3 + 3 = 10 -> Green
        (60, 35, 100.0, 11, "amber"),  // 4 + 3 + 4 = 11 -> Amber
        (60, 35, 90.0, 12, "amber"),   // 4 + 3 + 5 = 12 -> Amber
        (60, 35, 70.0, 13, "red"),     // 4 + 3 + 6 = 13 -> Red
    ] {
        let out = call_ok(json!({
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

    // Paragraph 81: 100% returned to IPP is low risk (green) without scoring Factors 2/3.
    let full = call_ok(json!({
        "gateway_1_passed": true,
        "gateway_2_passed": true,
        "ipp_profit_share_pct": 100,
        "effective_tax_rate_pct": 20
    }));
    assert_eq!(full["scoring_scale"], "paragraph_81_full_return");
    assert_eq!(full["risk_zone"], "green");
    assert_eq!(full["scores"]["factor_1"], 1);
    assert!(full["scores"]["aggregate"].is_null());
}

#[test]
fn exact_band_boundaries_across_all_three_factors() {
    // Factor 1: >90=1, 90=2, >75=2, 75=3, 60=4, 50=4, 49.99=5, 25=6.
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
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": p1, "effective_tax_rate_pct": 40}),
        );
        assert_eq!(out["scores"]["factor_1"], expected, "f1={p1}");
    }
    // Factor 2: >40=1, 40=2, 35.01=2, 35=3, 30=3, 29.99=4, 25=5, 20=6.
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
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": p2}),
        );
        assert_eq!(out["scores"]["factor_2"], expected, "f2={p2}");
    }
    // Factor 3: >200=1, 200=2, 150.01=2, 150=3, 100=4, 90=5, 70=6.
    for (p3, expected) in [
        (200.01, 1),
        (200.0, 2),
        (150.0, 3),
        (100.0, 4),
        (90.0, 5),
        (70.0, 6),
    ] {
        let out = call_ok(
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": 35, "benchmark_remuneration_pct": p3}),
        );
        assert_eq!(out["scores"]["factor_3"], expected, "f3={p3}");
    }
}

#[test]
fn invalid_inputs_and_missing_fields_refuse_explicitly() {
    for (args, expected) in [
        (json!({"gateway_2_passed": true}), "gateway_1_passed"),
        (json!({"gateway_1_passed": true}), "gateway_2_passed"),
        (
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "effective_tax_rate_pct": 35}),
            "ipp_profit_share_pct",
        ),
        (
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80}),
            "effective_tax_rate_pct",
        ),
        (
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 101, "effective_tax_rate_pct": 35}),
            "ipp_profit_share_pct",
        ),
        (
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": "80", "effective_tax_rate_pct": 35}),
            "ipp_profit_share_pct",
        ),
        (
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80.123, "effective_tax_rate_pct": 35}),
            "2 decimal places",
        ),
        (
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": 35, "income_year": "2025-27"}),
            "income_year",
        ),
        (
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": 35, "income_year": "2025"}),
            "income_year",
        ),
        (
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": 35, "income_year": 2025}),
            "income_year",
        ),
        (
            json!({"gateway_1_passed": true, "gateway_2_passed": true, "ipp_profit_share_pct": 80, "effective_tax_rate_pct": 35, "extra": 1}),
            "unsupported arguments",
        ),
    ] {
        assert!(call_err(args).contains(expected), "{expected}");
    }
}
