// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Inputs at the edge of what a worksheet reads: a negative zero, NaN, an
//! amount or a count far too large, a value of the wrong type and an unknown
//! field. Each gives a result or the worksheet's own refusal, never a crash or
//! a bare arithmetic signal. Every fact here is made up.
use australian_tax_calculators::api;
use serde_json::{Value, json};

fn with(mut facts: Value, pointer: &str, value: &Value) -> Value {
    *facts.pointer_mut(pointer).expect("a stated fact") = value.clone();
    facts
}

fn code(command: &str, facts: &Value) -> &'static str {
    api::evaluate_coded(command, facts).unwrap_err().code
}

/// `format!("{:.2}", -0.001)` and a spreadsheet both write a nil amount so.
#[test]
fn a_negative_zero_amount_is_nil_interest_and_penalty() {
    let gic = json!({
        "question": "gic", "amount": "0.00", "due_date": "2025-11-21", "to": "2026-06-30",
        "year": "2025-26", "scope_confirmed": true,
    });
    let penalty = json!({
        "question": "statement_penalty", "statement_date": "2026-08-01",
        "significant_global_entity": false, "year": "2026-27", "scope_confirmed": true,
        "parts": [{"shortfall_amount": "0.00", "behaviour": "failure_to_take_reasonable_care"}],
    });
    for (facts, pointer) in [(gic, "/amount"), (penalty, "/parts/0/shortfall_amount")] {
        let nil = api::evaluate("ato-interest-penalties", &facts).map(|r| r["amounts"].clone());
        let signed = with(facts, pointer, &json!("-0.00"));
        let given = api::evaluate("ato-interest-penalties", &signed).map(|r| r["amounts"].clone());
        assert_eq!(given, nil, "{pointer}");
    }
}

#[test]
fn a_medical_threshold_holds_every_count_of_children() {
    for (children, threshold) in [
        (1, "180000"),
        (3, "183000"),
        (i64::MAX, "13835058055282163889000"),
    ] {
        let result = api::evaluate(
            "net-medical-expenses-tax-offset",
            &json!({
                "net_medical_expenses": "10000", "adjusted_taxable_income": "183000",
                "dependent_children": children, "year": "2018-19", "scope_confirmed": true,
            }),
        )
        .unwrap();
        assert_eq!(result["rates"]["threshold"], threshold, "{children}");
        assert_eq!(result["higher_limit_applies"], children == 1, "{children}");
    }
}

#[test]
fn a_bonus_that_is_not_an_object_is_refused() {
    let estimate = json!({
        "year": "2026-27", "scope_confirmed": true, "residency": "full_year_resident",
        "taxable_income": "84300", "medicare-levy": {"section_9a_adjustment_applies": false},
        "medicare-levy-surcharge": {
            "reportable_fringe_benefits": "0", "income_for_surcharge_purposes": "84300",
            "days_without_cover": 0,
        },
        "payg-withholding": {"earnings": "3269.23", "pay_period": "fortnightly", "scale": 2},
        "pays_in_year": 26,
        "schedule-5-method-a": {"additional_payment": "5000", "pay_periods": 26},
    });
    assert!(api::evaluate("personal-tax-estimate", &estimate).is_ok());
    for bonus in [json!(true), json!(5000), json!("5000"), json!([])] {
        let facts = with(estimate.clone(), "/schedule-5-method-a", &bonus);
        let refusal = api::evaluate_coded("personal-tax-estimate", &facts).unwrap_err();
        assert_eq!(refusal.code, "input.not_object", "{bonus}");
        assert_eq!(
            refusal.message,
            "schedule-5-method-a: input must be a JSON object"
        );
    }
}

fn conversion() -> Value {
    json!({
        "year": "2025-26", "scope_confirmed": true,
        "items": [{
            "kind": "cgt_event", "currency": "NZD", "amount": "100", "rate": "2",
            "rate_source": "Fabricated", "basis": "specific", "rate_date": "2025-11-05",
            "event": "2025-11-05",
        }],
    })
}

fn lease() -> Value {
    json!({
        "payment": "50000.00", "payments": 10, "frequency": "annual", "timing": "advance",
        "discount_rate": "0.05", "commencement": "2026-07-01", "incentives": "5000.00",
        "initial_direct_costs": "20000.00", "ownership_transfers": false, "review_period": 3,
        "basis": "percentage_change", "floating_rate_or_modification": false,
        "change_rate": "0.08", "year": "2026-27", "scope_confirmed": true,
    })
}

fn franking() -> Value {
    json!({
        "private_company": false, "benchmark_rule_exempt": false, "corporate_tax_rate": "0.30",
        "opening_balance": "0.00", "rd_deferred_debit_brought_forward": "0.00",
        "last_benchmark": null, "events": [], "distributions": [], "year": "2025-26",
        "scope_confirmed": true,
    })
}

/// Each worksheet names the amount at fault, as it does for any other bad one.
#[test]
fn a_figure_that_is_not_a_number_gets_the_worksheets_refusal() {
    for (command, facts, pointer, expected) in [
        (
            "foreign-income-conversion",
            &conversion(),
            "/items/0/amount",
            "input.amount_invalid",
        ),
        (
            "foreign-income-conversion",
            &conversion(),
            "/items/0/rate",
            "input.amount_invalid",
        ),
        (
            "lease-remeasurement",
            &lease(),
            "/discount_rate",
            "lease_remeasurement.fact_invalid",
        ),
        (
            "lease-remeasurement",
            &lease(),
            "/change_rate",
            "lease_remeasurement.fact_invalid",
        ),
        (
            "franking-account",
            &franking(),
            "/corporate_tax_rate",
            "franking_account.rate_invalid",
        ),
    ] {
        assert!(api::evaluate(command, facts).is_ok(), "{command}");
        for text in ["NaN", "sNaN", "Infinity", "-Infinity"] {
            let facts = with(facts.clone(), pointer, &json!(text));
            assert_eq!(
                code(command, &facts),
                expected,
                "{command} {pointer} {text}"
            );
        }
    }
}

#[test]
fn fbt_instalments_have_the_limit_of_any_other_amount() {
    let facts = |reported: &str| {
        json!({
            "employer": "Fabricated Pty Ltd", "year_ended": 2026, "employer_kind": "taxable",
            "scope_confirmed": true, "instalments_reported": reported,
            "benefits": [{
                "employee": "A", "command": "fbt-expense-payment", "gst_type": "type_2",
                "excluded": false,
                "input": {
                    "method": "external", "recipients_expenditure": "6000.00",
                    "amount_paid": "6000.00", "employee_contribution": "0.00",
                    "income_use": "0", "recipients_portion_deduction": "0.00",
                },
            }],
        })
    };
    assert!(api::evaluate("fbt-return", &facts("1000000000000.00")).is_ok());
    for text in [
        "1000000000000.01",
        "1e30",
        "1E+2",
        "+100",
        ".50",
        "NaN",
        "-0.01",
        "0.001",
    ] {
        assert_eq!(
            code("fbt-return", &facts(text)),
            "input.amount_invalid",
            "{text}"
        );
    }
}

#[test]
fn the_listing_commands_refuse_an_unknown_field() {
    for (command, facts) in [
        ("periods", json!({"kind": "land_tax"})),
        ("worksheet-catalogue", json!({})),
    ] {
        assert!(api::evaluate(command, &facts).is_ok(), "{command}");
        let mut facts = facts;
        facts["yaer"] = json!("2026-27");
        let refusal = api::evaluate_coded(command, &facts).unwrap_err();
        assert_eq!(refusal.code, "input.field_unknown");
        assert_eq!(
            refusal.message,
            format!("yaer is not an input of {command}")
        );
    }
}
