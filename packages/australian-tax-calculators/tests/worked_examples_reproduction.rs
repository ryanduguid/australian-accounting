// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Executable worked-example reproduction and statutory-rate verification tests
//! for `australian-tax-calculators`. Official revenue-office examples cite
//! their published source and financial year; synthetic boundary and rate checks
//! are labelled explicitly as synthetic verification cases.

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

/// Revenue NSW published examples ('Payroll tax thresholds and rates', 2026-27,
/// https://www.revenue.nsw.gov.au/taxes-duties-levies-royalties/payroll-tax/thresholds):
/// full-year $1,500,000 ($1,200,000 threshold, $300,000 taxable at 5.45% = $16,350),
/// interstate apportionment $900,000 NSW / $3,000,000 Australian wages ($360,000
/// deduction, $540,000 taxable at 5.45% = $29,430), plus coded refusal for
/// part-year employers (`payroll_tax.part_year`).
#[test]
fn revenue_nsw_published_examples_and_part_year_refusal() {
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

/// SRO Victoria published examples (2026-27,
/// https://www.sro.vic.gov.au/payroll-tax/current-rates and
/// https://www.sro.vic.gov.au/payroll-tax/payroll-tax-surcharges):
/// deduction phase-out at 50% between $3M and $5M ($4.2M -> $400k deduction),
/// regional employer rate (1.2125%, Payroll Tax Act 2007 (Vic) s 3A), and
/// interstate Mental Health & Wellbeing + COVID-19 Debt surcharges example 2
/// ($80M VIC / $150M AU -> $506,666 each once Sch 2 cl 23 drops the cents,
/// $4,893,332 total).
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
        "506666.00"
    );
    assert_eq!(
        surcharges["amounts"]["covid_19_debt_temporary_surcharge"],
        "506666.00"
    );
    assert_eq!(surcharges["amounts"]["total"], "4893332.00");
}

/// Queensland Revenue Office published annual deduction example (2026-27,
/// https://qro.qld.gov.au/payroll-tax/liability/deductions/):
/// $1,356,789 QLD / $1,789,776 AU -> $932,459 deduction (s 95 drops the cents)
/// and $20,155.68 tax;
/// plus synthetic statutory-rate verification of the Mental Health Levy tiers
/// above $10M (0.25% primary = $275,000) and $100M (0.50% additional = $100,000)
/// on $120M QLD wages, and confirmation that `regional_employer` is refused for
/// Queensland (only Victoria's s 3A regional rate is modelled in `payroll-tax`).
#[test]
fn qro_queensland_deduction_mental_health_levy_and_regional_boundary() {
    let qld_interstate = payroll("qld", "1356789.00", "1789776.00", json!({}));
    assert_eq!(qld_interstate["amounts"]["deduction"], "932459.00");
    assert_eq!(qld_interstate["amounts"]["payroll_tax"], "20155.68");

    let qld_levy = payroll("qld", "120000000.00", "120000000.00", json!({}));
    assert_eq!(
        qld_levy["amounts"]["mental_health_levy_primary"],
        "275000.00"
    );
    assert_eq!(
        qld_levy["amounts"]["mental_health_levy_additional"],
        "100000.00"
    );
    assert_eq!(qld_levy["amounts"]["deduction"], "0.00");

    let qld_regional = api::evaluate_coded(
        "payroll-tax",
        &json!({
            "jurisdiction": "qld",
            "taxable_wages": "1500000.00",
            "australian_wages": "1500000.00",
            "group_member": false,
            "employed_all_year": true,
            "regional_employer": true,
            "year": "2026-27",
            "scope_confirmed": true,
        }),
    )
    .unwrap_err();
    assert!(qld_regional.message.contains("Victoria"));
}

/// Synthetic statutory-rate verification cases against ATO published rates:
/// - GST Act s 9-70 / s 9-75(1) 1/11th inclusive calculation (2026-27)
/// - SGAA s 19(2) 12% quarterly SG on $25,000 OTE (2025-26 Q1, prior to Payday Super)
/// - Medicare Levy Act 1986 2% levy on $120,000 taxable income (2026-27)
/// - ITAA 1997 s 61-115(1) maximum $700 low income tax offset at $37,500 (2026-27)
#[test]
fn ato_statutory_rate_verification_gst_sg_medicare_and_lito() {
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
