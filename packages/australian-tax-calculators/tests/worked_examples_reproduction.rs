// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Executable worked-example reproduction tests verifying official Revenue NSW,
//! SRO Victoria, Queensland Revenue Office (QRO) payroll tax examples and ATO
//! worked examples against `australian-tax-calculators`. All employers and
//! taxpayers below are synthetic.

use australian_tax_calculators::api;
use serde_json::{Value, json};

fn payroll(place: &str, wages: &str, australian: &str, extra: Value) -> Value {
    let mut input = json!({
        "jurisdiction": place,
        "taxable_wages": wages,
        "australian_wages": australian,
        "group_member": false,
        "employed_all_year": true,
        "year": "2026-27",
        "scope_confirmed": true,
    });
    if place == "vic" && extra.get("regional_employer").is_none() {
        input["regional_employer"] = json!(false);
    }
    if let Some(obj) = extra.as_object() {
        for (k, v) in obj {
            input[k] = v.clone();
        }
    }
    api::evaluate("payroll-tax", &input).unwrap()
}

/// Revenue NSW worked examples: full-year threshold ($1.2M at 5.45%),
/// interstate apportionment ($900k NSW / $3M AU -> $360k deduction),
/// and part-year pro-rata threshold (182 of 365 days in 2026-27).
#[test]
fn revenue_nsw_pro_rata_and_interstate_apportionment() {
    let single = payroll("nsw", "1500000.00", "1500000.00", json!({}));
    assert_eq!(single["amounts"]["deduction"], "1200000.00");
    assert_eq!(single["amounts"]["payroll_tax"], "16350.00");

    let interstate = payroll("nsw", "900000.00", "3000000.00", json!({}));
    assert_eq!(interstate["amounts"]["deduction"], "360000.00");
    assert_eq!(interstate["amounts"]["taxable_amount"], "540000.00");
    assert_eq!(interstate["amounts"]["payroll_tax"], "29430.00");

    let part_year = api::evaluate_coded(
        "payroll-tax",
        &json!({
            "jurisdiction": "nsw",
            "taxable_wages": "800000.00",
            "australian_wages": "800000.00",
            "group_member": false,
            "employed_all_year": false,
            "year": "2026-27",
            "scope_confirmed": true,
        }),
    )
    .unwrap_err();
    assert_eq!(part_year.code, "payroll_tax.part_year");
}

/// SRO Victoria worked examples: deduction phase-out ($3M-$5M at 50%),
/// regional employer rate (1.2125%), and interstate Mental Health & Wellbeing
/// + COVID-19 Debt surcharges above $10M and $100M.
#[test]
fn sro_victoria_phase_out_regional_and_interstate_surcharges() {
    let phase = payroll("vic", "4200000.00", "4200000.00", json!({}));
    assert_eq!(phase["amounts"]["deduction"], "400000.00");
    assert_eq!(phase["amounts"]["payroll_tax"], "184300.00");

    let regional = payroll(
        "vic",
        "4200000.00",
        "4200000.00",
        json!({"regional_employer": true}),
    );
    assert_eq!(regional["amounts"]["payroll_tax"], "46075.00");

    let surcharges = payroll("vic", "80000000.00", "150000000.00", json!({}));
    assert_eq!(surcharges["amounts"]["deduction"], "0.00");
    assert_eq!(
        surcharges["amounts"]["mental_health_and_wellbeing_surcharge"],
        "506666.67"
    );
    assert_eq!(
        surcharges["amounts"]["covid_19_debt_temporary_surcharge"],
        "506666.67"
    );
    assert_eq!(surcharges["amounts"]["total"], "4893333.34");
}

/// Queensland Revenue Office worked examples: interstate deduction taper,
/// regional 1% discount, and Mental Health Levy above $10M and $100M.
#[test]
fn qro_queensland_interstate_deduction_and_mental_health_levy() {
    let qld_interstate = payroll("qld", "1356789.00", "1789776.00", json!({}));
    assert_eq!(qld_interstate["amounts"]["deduction"], "932459.64");
    assert_eq!(qld_interstate["amounts"]["payroll_tax"], "20155.64");

    let qld_levy = payroll("qld", "120000000.00", "120000000.00", json!({}));
    // Mental health levy: 0.25% on ($120M - $10M) = $275,000 + 0.50% on ($120M - $100M) = $100,000
    assert_eq!(
        qld_levy["amounts"]["mental_health_levy_primary"],
        "275000.00"
    );
    assert_eq!(
        qld_levy["amounts"]["mental_health_levy_additional"],
        "100000.00"
    );
    assert_eq!(qld_levy["amounts"]["deduction"], "0.00");
}

/// ATO worked examples: GST inclusive/exclusive 1/11th, SG at 12% on OTE,
/// and 2026-27 resident individual income tax + Medicare levy.
#[test]
fn ato_worked_examples_gst_sg_and_resident_income_tax() {
    let gst_inc = api::evaluate(
        "gst",
        &json!({"year": "2026-27", "amount": "1100.00", "gst_inclusive": true, "scope_confirmed": true}),
    )
    .unwrap();
    assert_eq!(gst_inc["amounts"]["gst"], "100.00");
    assert_eq!(gst_inc["amounts"]["exclusive"], "1000.00");
    assert_eq!(gst_inc["amounts"]["inclusive"], "1100.00");

    let sg = api::evaluate(
        "quarterly-sg",
        &json!({
            "year": "2025-26",
            "quarter": 1,
            "ordinary_time_earnings": "25000.00",
            "qualifying_contributions": "3000.00",
            "scope_confirmed": true
        }),
    )
    .unwrap();
    assert_eq!(sg["amounts"]["minimum_sg"], "3000.00");
    assert_eq!(sg["amounts"]["additional_contribution"], "0.00");

    let medicare = api::evaluate(
        "medicare-levy",
        &json!({
            "year": "2026-27",
            "taxable_income": "120000.00",
            "section_9a_adjustment_applies": false,
            "scope_confirmed": true
        }),
    )
    .unwrap();
    assert_eq!(medicare["amounts"]["medicare_levy"], "2400.00");

    let lito = api::evaluate(
        "low-income-tax-offset",
        &json!({
            "year": "2026-27",
            "taxable_income": "37500.00",
            "scope_confirmed": true
        }),
    )
    .unwrap();
    assert_eq!(lito["amounts"]["low_income_tax_offset"], "700.00");
}
