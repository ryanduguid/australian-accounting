// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Integration tests for `lease-remeasurement` against IFRS 16 Illustrative
//! Example 14A and AASB 16 paras 27(b), 39, 42(b) and 43.

use australian_tax_calculators::api;
use serde_json::Value;
use serde_json::json;

fn base_example_14a() -> Value {
    json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "payment": "50000.00",
        "payments": 10,
        "frequency": "annual",
        "timing": "advance",
        "discount_rate": "0.05",
        "commencement": "2026-07-01",
        "incentives": "5000.00",
        "initial_direct_costs": "20000.00",
        "ownership_transfers": false,
        "review_period": 3,
        "basis": "index_ratio",
        "base_index": "125",
        "current_index": "135",
        "floating_rate_or_modification": false
    })
}

fn with(changes: Value) -> Value {
    let mut base = base_example_14a();
    for (k, v) in changes.as_object().expect("changes object") {
        if v.is_null() {
            base.as_object_mut().expect("base object").remove(k);
        } else {
            base[k] = v.clone();
        }
    }
    base
}

fn eval(changes: Value) -> Value {
    api::evaluate("lease-remeasurement", &with(changes)).expect("valid remeasurement")
}

fn code(changes: Value) -> &'static str {
    api::evaluate_coded("lease-remeasurement", &with(changes))
        .expect_err("expected refusal")
        .code
}

#[test]
fn ifrs_16_example_14a_cpi_remeasurement() {
    let out = eval(json!({}));
    assert_eq!(out["calculation"], "lease_remeasurement");
    assert_eq!(out["remeasurement_date"], "2028-07-01");
    assert_eq!(out["review_period"], 3);
    assert_eq!(out["remaining_payments"], 8);
    assert_eq!(out["amounts"]["original_lease_liability"], "355391.08");
    assert_eq!(out["amounts"]["original_right_of_use_asset"], "420391.08");
    assert_eq!(out["amounts"]["revised_payment"], "54000.00");
    assert_eq!(out["amounts"]["carrying_lease_liability"], "339318.66");
    assert_eq!(out["amounts"]["remeasured_lease_liability"], "366464.16");
    assert_eq!(out["amounts"]["liability_adjustment"], "27145.50");
    assert_eq!(out["amounts"]["carrying_right_of_use_asset"], "336312.86");
    assert_eq!(out["amounts"]["right_of_use_asset_adjustment"], "27145.50");
    assert_eq!(out["amounts"]["remeasured_right_of_use_asset"], "363458.36");
    assert_eq!(out["amounts"]["profit_or_loss_gain"], "0.00");
    assert_eq!(out["rates"]["unchanged_discount_rate"], "0.050000");
    assert_eq!(
        out["journal"],
        json!([
            {"entry": "Debit right-of-use asset", "amount": "27145.50"},
            {"entry": "Credit lease liability", "amount": "27145.50"}
        ])
    );
    let rows = out["revised_schedule"].as_array().expect("schedule");
    assert_eq!(rows.len(), 8);
    assert_eq!(rows[0]["payment"], "3");
    assert_eq!(rows[0]["interest"], "0.00");
    assert_eq!(rows[7]["closing"], "0.00");
}

#[test]
fn arrears_schedule_downward_excess_and_partial_reduction() {
    // High incentives leave carrying ROU below the downward liability reduction (para 39).
    let out = eval(json!({
        "timing": "arrears",
        "frequency": "monthly",
        "payments": 12,
        "payment": "1000.00",
        "discount_rate": "0.06",
        "incentives": "11000.00",
        "initial_direct_costs": "0.00",
        "review_period": 2,
        "basis": "revised_payment",
        "base_index": null,
        "current_index": null,
        "revised_payment": "100.00"
    }));
    assert_eq!(out["amounts"]["remeasured_right_of_use_asset"], "0.00");
    assert_eq!(out["amounts"]["profit_or_loss_gain"], "9041.97");
    let rows = out["revised_schedule"].as_array().expect("arrears rows");
    assert_eq!(rows.len(), 11);
    assert_eq!(rows[0]["payment"], "2");
    assert_eq!(rows[0]["date"], "2026-09-01");
    assert_eq!(rows[10]["closing"], "0.00");
    assert_eq!(
        out["post_review_interest_by_year"],
        json!([{"year": "2026-27", "interest": "32.30"}])
    );

    // Partial downward reduction where carrying ROU absorbs the full decrease (no P&L gain).
    let partial = eval(json!({
        "timing": "arrears",
        "frequency": "annual",
        "payments": 4,
        "payment": "10000.00",
        "discount_rate": "0.05",
        "incentives": "0.00",
        "initial_direct_costs": "0.00",
        "review_period": 2,
        "basis": "revised_payment",
        "base_index": null,
        "current_index": null,
        "revised_payment": "9000.00"
    }));
    assert_eq!(partial["amounts"]["profit_or_loss_gain"], "0.00");
    assert_eq!(partial["journal"].as_array().expect("journal").len(), 2);
}

#[test]
fn percentage_change_zero_rate_and_purchase_option_life() {
    let pct = eval(json!({
        "basis": "percentage_change",
        "base_index": null,
        "current_index": null,
        "change_rate": "0.08"
    }));
    assert_eq!(pct["amounts"]["revised_payment"], "54000.00");
    assert_eq!(pct["amounts"]["liability_adjustment"], "27145.50");

    let nil = eval(json!({
        "basis": "percentage_change",
        "base_index": null,
        "current_index": null,
        "change_rate": "0",
        "discount_rate": "0"
    }));
    assert_eq!(nil["amounts"]["liability_adjustment"], "0.00");
    assert_eq!(
        nil["journal"][0]["entry"],
        "No remeasurement adjustment (liability unchanged)"
    );

    // Weekly with residual in advance, purchase option (ownership_transfers false) + useful life.
    let life = eval(json!({
        "frequency": "weekly",
        "payments": 104,
        "payment": "500.00",
        "timing": "advance",
        "discount_rate": "0.05",
        "commencement": "2026-09-15",
        "residual": "2000.00",
        "prepaid": "250.00",
        "incentives": "0.00",
        "initial_direct_costs": "0.00",
        "restoration": "500.00",
        "ownership_transfers": false,
        "useful_life_months": 36,
        "purchase_option": true,
        "review_period": 27,
        "basis": "revised_payment",
        "base_index": null,
        "current_index": null,
        "revised_payment": "520.00"
    }));
    let rows = life["revised_schedule"].as_array().expect("schedule");
    assert_eq!(rows.last().expect("last")["payment"], "residual");
    assert_eq!(rows.last().expect("last")["closing"], "0.00");
    let years = life["post_review_interest_by_year"]
        .as_array()
        .expect("years");
    assert_eq!(years.len(), 3, "weekly lease spans 3 income years");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn lease_remeasurement_input_and_scope_refusals() {
    let cases = [
        (
            json!({"floating_rate_or_modification": true}),
            "lease_remeasurement.discount_rate_change",
        ),
        (
            json!({"incentives": "500000.00"}),
            "lease_remeasurement.cost_nil",
        ),
        (
            json!({"ownership_transfers": true}),
            "lease_remeasurement.useful_life_needed",
        ),
        (
            json!({"purchase_option": true}),
            "lease_remeasurement.useful_life_needed",
        ),
        (
            json!({"ownership_transfers": true, "useful_life_months": 0}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"ownership_transfers": true, "useful_life_months": 601}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"frequency": "daily"}),
            "lease_remeasurement.fact_invalid",
        ),
        (json!({"payments": 1}), "lease_remeasurement.fact_invalid"),
        (json!({"payments": 51}), "lease_remeasurement.fact_invalid"),
        (
            json!({"review_period": 1}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"review_period": 11}),
            "lease_remeasurement.fact_invalid",
        ),
        (json!({"timing": "mid"}), "lease_remeasurement.fact_invalid"),
        (json!({"payment": "0"}), "lease_remeasurement.fact_invalid"),
        (
            json!({"discount_rate": "1.5"}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"commencement": "2025-07-01"}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"basis": "other"}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"change_rate": "0.05"}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"revised_payment": "54000.00"}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"base_index": null}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"current_index": null}),
            "lease_remeasurement.fact_invalid",
        ),
    ];
    for (changes, expected) in cases {
        assert_eq!(code(changes.clone()), expected, "{changes}");
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn lease_remeasurement_basis_and_rounding_refusals() {
    let cases = [
        (
            json!({"base_index": "1000000", "current_index": "0.0001", "payment": "0.01"}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"base_index": "0.0001", "current_index": "1000000", "payment": "1000000000.00"}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"basis": "percentage_change", "base_index": null, "current_index": null}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({
                "basis": "percentage_change", "base_index": null, "current_index": null,
                "change_rate": "-0.999999", "payment": "0.01"
            }),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({"basis": "revised_payment", "base_index": null, "current_index": null}),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({
                "basis": "revised_payment", "base_index": null, "current_index": null,
                "revised_payment": "0"
            }),
            "lease_remeasurement.fact_invalid",
        ),
        (
            json!({
                "payment": "0.56", "payments": 5, "frequency": "annual",
                "timing": "arrears", "discount_rate": "0.002983",
                "incentives": "0.00", "initial_direct_costs": "0.00",
                "review_period": 2, "basis": "revised_payment",
                "base_index": null, "current_index": null, "revised_payment": "0.56"
            }),
            "lease_remeasurement.rounding_negative",
        ),
        (
            // Tiny revised payment on an advance lease would drive an intermediate balance negative.
            json!({
                "payment": "100.00", "payments": 10, "frequency": "annual",
                "timing": "advance", "discount_rate": "0.075",
                "incentives": "0.00", "initial_direct_costs": "0.00",
                "review_period": 2, "basis": "revised_payment",
                "base_index": null, "current_index": null, "revised_payment": "0.01"
            }),
            "lease_remeasurement.rounding_negative",
        ),
    ];
    for (changes, expected) in cases {
        assert_eq!(code(changes.clone()), expected, "{changes}");
    }

    // Fully depreciated ROU asset before downward review -> 100% P&L gain, 0 asset adjustment.
    let res = eval(json!({
        "useful_life_months": 12,
        "basis": "revised_payment",
        "base_index": null,
        "current_index": null,
        "revised_payment": "40000.00"
    }));
    assert_eq!(res["amounts"]["carrying_right_of_use_asset"], "0.00");
    assert_eq!(res["amounts"]["right_of_use_asset_adjustment"], "0.00");
    assert_ne!(res["amounts"]["profit_or_loss_gain"], "0.00");
}
