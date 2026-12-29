// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The car fringe benefit worksheets against the ATO's and the Library's worked
//! examples (docs/calculation-evidence.md#fbt-car-benefits), and their refusals.
use australian_tax_calculators::api;
use serde_json::{Value, json};

fn statutory(overrides: Value) -> Result<Value, String> {
    let mut input = json!({
        "cost_price": "32000.00", "later_accessories": "0.00", "one_third_reduction": false,
        "days_available": 274, "employee_contribution": "0.00", "electric_car_exempt": false,
        "year_ended": 2026, "scope_confirmed": true,
    });
    for (k, v) in overrides.as_object().unwrap() {
        input[k] = v.clone();
    }
    api::evaluate("fbt-car-statutory", &input)
}

fn operating(overrides: Value) -> Result<Value, String> {
    let mut input = json!({
        "running_costs": "5200.00", "lease_charges": "0.00", "depreciated_value": "50000.00",
        "effective_life_years": "8", "days_held": 365, "business_use": "0.3636", "employee_contribution": "1500.00",
        "statutory_formula_taxable_value": "8500.00", "electric_car_exempt": false, "year_ended": 2026, "scope_confirmed": true,
    });
    for (k, v) in overrides.as_object().unwrap() {
        input[k] = v.clone();
    }
    api::evaluate("fbt-car-operating-cost", &input)
}

fn amounts(result: Result<Value, String>) -> Value {
    result.unwrap()["amounts"].clone()
}

#[test]
fn statutory_formula_matches_the_fbt_return_2026_example() {
    // Item 23A example 6: $32,000 base value, 274 of 365 days, no contribution;
    // the ATO writes the result in whole dollars as $4,804.
    let result = statutory(json!({})).unwrap();
    assert_eq!(result["period"], "year ended 31 March 2026");
    assert_eq!(
        result["amounts"],
        json!({"base_value": "32000.00", "gross_taxable_value": "4804.38",
               "employee_contribution_applied": "0.00", "excess_employee_contribution": "0.00",
               "taxable_value_before_exemption": "4804.38", "taxable_value": "4804.38",
               "reportable_taxable_value": "4804.38"})
    );
    assert_eq!(
        result["rates"],
        json!({"statutory_percentage": "0.20", "days_available": "274", "days_in_year": "365"})
    );
}

#[test]
fn statutory_formula_matches_the_library_car_example() {
    // ¶3-020: $50,000 for the full year less Tom's $1,500 fuel contribution.
    let a = amounts(statutory(json!({
        "cost_price": "50000.00", "days_available": 365, "employee_contribution": "1500.00",
    })));
    assert_eq!(a["gross_taxable_value"], "10000.00");
    assert_eq!(a["taxable_value"], "8500.00");
}

#[test]
fn one_third_reduction_leaves_later_accessories_whole() {
    // The employer's guide, example 26: $30,000 reduced by $10,000, plus $1,000.
    let a = amounts(statutory(json!({
        "cost_price": "30000.00", "later_accessories": "1000.00", "one_third_reduction": true,
        "days_available": 365,
    })));
    assert_eq!(a["base_value"], "21000.00");
    assert_eq!(a["gross_taxable_value"], "4200.00");
    // Example 23: $39,000 reduced by $13,000, plus $4,000 of later accessories.
    let a = amounts(statutory(json!({
        "cost_price": "39000.00", "later_accessories": "4000.00", "one_third_reduction": true,
    })));
    assert_eq!(a["base_value"], "30000.00");
    // A cost price that does not divide by 3 is reduced, then rounded to cents.
    let a = amounts(statutory(
        json!({"cost_price": "100.00", "one_third_reduction": true}),
    ));
    assert_eq!(a["base_value"], "66.67");
}

#[test]
fn the_reduced_base_value_stays_unrounded() {
    // 50000.02 x 2/3 = 33333.3466...; x 0.20 x 164 / 365 = 2995.4349..., where a
    // base rounded first to 33333.35 would give 2995.44.
    let a = amounts(statutory(json!({
        "cost_price": "50000.02", "one_third_reduction": true, "days_available": 164,
    })));
    assert_eq!(a["base_value"], "33333.35");
    assert_eq!(a["gross_taxable_value"], "2995.43");
}

#[test]
fn contributions_stop_at_nil_and_the_excess_is_shown() {
    let a = amounts(statutory(json!({"employee_contribution": "5000.00"})));
    assert_eq!(a["employee_contribution_applied"], "4804.38");
    assert_eq!(a["excess_employee_contribution"], "195.62");
    assert_eq!(a["taxable_value"], "0.00");
}

#[test]
fn operating_cost_matches_the_library_car_example() {
    // ¶3-020: $5,200 running costs, $12,500 deemed depreciation, $4,310 deemed
    // interest at 8.62%, 63.64% private use, less the $1,500 contribution. The
    // statutory formula's $8,500 is lower, so s 10(5) makes it the taxable value.
    let result = operating(json!({})).unwrap();
    assert_eq!(
        result["amounts"],
        json!({"deemed_depreciation": "12500.00", "deemed_interest": "4310.00",
               "operating_costs": "22010.00", "gross_taxable_value": "14007.16",
               "employee_contribution_applied": "1500.00", "excess_employee_contribution": "0.00",
               "operating_cost_taxable_value": "12507.16",
               "statutory_formula_taxable_value": "8500.00",
               "taxable_value_before_exemption": "8500.00", "taxable_value": "8500.00",
               "reportable_taxable_value": "8500.00"})
    );
    assert_eq!(result["rates"]["benchmark_interest_rate"], "0.0862");
    assert_eq!(result["rates"]["private_use"], "0.6364");
}

#[test]
fn the_lower_of_the_two_methods_is_the_taxable_value() {
    for (statutory, taxable) in [
        ("20000.00", "12507.16"),
        ("12507.16", "12507.16"),
        ("12507.15", "12507.15"),
        ("0.00", "0.00"),
    ] {
        let a = amounts(operating(
            json!({"statutory_formula_taxable_value": statutory}),
        ));
        assert_eq!(a["operating_cost_taxable_value"], "12507.16");
        assert_eq!(a["taxable_value"], taxable, "{statutory}");
    }
}

#[test]
fn operating_cost_matches_the_fbt_return_2026_example() {
    // Item 23B example 7: $10,000 total operating costs at 30% private use.
    let a = amounts(operating(json!({
        "running_costs": "10000.00", "depreciated_value": "0.00", "business_use": "0.7",
        "employee_contribution": "0.00",
    })));
    assert_eq!(a["operating_costs"], "10000.00");
    assert_eq!(a["taxable_value"], "3000.00");
}

#[test]
fn operating_cost_follows_the_guide_example_at_each_years_rate() {
    // The employer's guide, example 31, used 5.20% for 2020-21; the same car at
    // 8.62% for 2026 and 8.27% for 2027.
    let facts = json!({
        "running_costs": "7500.00", "depreciated_value": "40000.00", "business_use": "0.75",
        "employee_contribution": "2000.00",
    });
    let a = amounts(operating(facts.clone()));
    assert_eq!(a["deemed_interest"], "3448.00");
    assert_eq!(a["operating_costs"], "20948.00");
    assert_eq!(a["taxable_value"], "3237.00");
    let mut later = facts;
    later["year_ended"] = json!(2027);
    let result = operating(later).unwrap();
    assert_eq!(result["period"], "year ended 31 March 2027");
    assert_eq!(result["amounts"]["deemed_interest"], "3308.00");
    assert_eq!(result["amounts"]["taxable_value"], "3202.00");
}

#[test]
fn deemed_amounts_are_apportioned_to_the_days_held() {
    // 40000 x 0.25 x 182 / 365 = 4986.301...; 40000 x 0.0827 x 182 / 365 = 1649.468...
    let a = amounts(operating(json!({
        "running_costs": "0.00", "depreciated_value": "40000.00", "days_held": 182,
        "business_use": "0", "employee_contribution": "0.00", "year_ended": 2027,
    })));
    assert_eq!(a["deemed_depreciation"], "4986.30");
    assert_eq!(a["deemed_interest"], "1649.47");
    assert_eq!(a["operating_costs"], "6635.77");
    assert_eq!(a["taxable_value"], "6635.77");
}

#[test]
fn deemed_depreciation_follows_the_cars_effective_life() {
    // s 11(1AA): 200% over the effective life. Table B gives taxis 4
    // years and rental cars 5, so 40000 x 0.5 and 40000 x 0.4 for the full year.
    for (life, rate, depreciation) in [("4", "0.5", "20000.00"), ("5", "0.4", "16000.00")] {
        let result = operating(json!({
            "running_costs": "0.00", "depreciated_value": "40000.00",
            "effective_life_years": life, "business_use": "0", "employee_contribution": "0.00",
        }))
        .unwrap();
        assert_eq!(result["amounts"]["deemed_depreciation"], depreciation);
        assert_eq!(result["rates"]["depreciation_rate"], rate);
    }
}

#[test]
fn an_owned_car_needs_an_effective_life_and_a_leased_car_takes_none() {
    let message = "effective_life_years must be a finite Decimal from 2 to 1000 years, or 0 for a leased car or an owned car with no depreciated value left.";
    // 0.25, the old rate in the new field, would deem 240000.00 on 30000.00.
    for life in ["0", "0.009", "0.25", "1", "1.99", "1001", "-1", "NaN"] {
        assert_eq!(
            operating(json!({"effective_life_years": life})),
            Err(message.to_string()),
            "{life}"
        );
    }
    let leased = |life: &str| {
        operating(json!({
            "lease_charges": "9000.00", "depreciated_value": "0.00",
            "effective_life_years": life,
        }))
    };
    for life in ["0.01", "1", "1.99", "1001", "NaN"] {
        assert_eq!(leased(life), Err(message.to_string()), "{life}");
    }
    for life in ["0", "2", "8"] {
        let result = leased(life).unwrap();
        assert_eq!(result["amounts"]["deemed_depreciation"], "0.00");
        assert_eq!(result["rates"]["depreciation_rate"], "0");
    }
}

#[test]
fn a_two_year_life_reaches_nil_and_the_car_runs_the_next_year_at_that_life() {
    let year = |value: &str, life: &str| {
        operating(json!({
            "running_costs": "1000.00", "depreciated_value": value,
            "effective_life_years": life, "business_use": "0", "employee_contribution": "0.00",
            "statutory_formula_taxable_value": "99999.00",
        }))
    };
    let first = year("40000.00", "2").unwrap();
    assert_eq!(first["amounts"]["deemed_depreciation"], "40000.00");
    // s 12: 40000.00 less 40000.00 leaves nil for the second year.
    for life in ["2", "0"] {
        let second = year("0.00", life).unwrap();
        assert_eq!(second["amounts"]["deemed_depreciation"], "0.00");
        assert_eq!(second["amounts"]["deemed_interest"], "0.00");
        assert_eq!(second["amounts"]["operating_costs"], "1000.00");
    }
}

#[test]
fn a_life_of_2_a_fractional_life_and_a_non_terminating_rate_work_through() {
    for (life, rate, depreciation) in [
        ("2", "1", "40000.00"),
        ("2.5", "0.8", "32000.00"),
        (
            "3",
            "0.6666666666666666666666666666666666666667",
            "26666.67",
        ),
    ] {
        let result = operating(json!({
            "running_costs": "0.00", "depreciated_value": "40000.00",
            "effective_life_years": life, "business_use": "0", "employee_contribution": "0.00",
        }))
        .unwrap();
        assert_eq!(result["amounts"]["deemed_depreciation"], depreciation);
        assert_eq!(result["rates"]["depreciation_rate"], rate);
    }
}

#[test]
fn a_call_with_no_effective_life_is_refused() {
    let input = json!({
        "running_costs": "5200.00", "lease_charges": "0.00", "depreciated_value": "50000.00",
        "days_held": 365, "business_use": "0.3636", "employee_contribution": "1500.00",
        "statutory_formula_taxable_value": "8500.00", "electric_car_exempt": false,
        "year_ended": 2026, "scope_confirmed": true,
    });
    assert_eq!(
        api::evaluate("fbt-car-operating-cost", &input),
        Err("effective_life_years is required".to_string())
    );
}

#[test]
fn deemed_amounts_stay_unrounded_until_the_gross_value() {
    // 500 + 2739.726... + 944.657... = 4184.383...; x 0.5 = 2092.19, where
    // deemed amounts rounded first would give 4184.39 and 2092.20.
    let a = amounts(operating(json!({
        "running_costs": "500.00", "depreciated_value": "40000.00", "days_held": 100,
        "business_use": "0.5", "employee_contribution": "0.00",
    })));
    assert_eq!(a["deemed_depreciation"], "2739.73");
    assert_eq!(a["deemed_interest"], "944.66");
    assert_eq!(a["operating_costs"], "4184.38");
    assert_eq!(a["gross_taxable_value"], "2092.19");
}

#[test]
fn the_gross_value_is_rounded_to_cents_before_the_contribution() {
    // 10.01 x 0.5 = 5.005, rounded half up to 5.01; the $6 contribution then
    // splits into 5.01 applied and 0.99 excess, which add back to $6.
    let a = amounts(operating(json!({
        "running_costs": "10.01", "depreciated_value": "0.00", "business_use": "0.5",
        "employee_contribution": "6.00",
    })));
    assert_eq!(a["gross_taxable_value"], "5.01");
    assert_eq!(a["employee_contribution_applied"], "5.01");
    assert_eq!(a["excess_employee_contribution"], "0.99");
}

#[test]
fn a_leased_car_uses_its_lease_charges() {
    let a = amounts(operating(json!({
        "running_costs": "3000.00", "lease_charges": "9000.00", "depreciated_value": "0.00",
        "business_use": "0.5", "employee_contribution": "0.00",
    })));
    assert_eq!(a["deemed_depreciation"], "0.00");
    assert_eq!(a["deemed_interest"], "0.00");
    assert_eq!(a["taxable_value"], "6000.00");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn refusals_name_the_fact_to_establish() {
    let cases = [
        (
            statutory(json!({"scope_confirmed": false})),
            "Establish all stated scope conditions before calculating.",
        ),
        (
            statutory(json!({"year_ended": 2028})),
            "Unsupported period 2028; supported: 2026, 2027.",
        ),
        (
            statutory(json!({"year_ended": "2026"})),
            "Unsupported period '2026'; supported: 2026, 2027.",
        ),
        (
            statutory(json!({"days_available": 366})),
            "days_available must be an integer from 0 to 365.",
        ),
        (
            statutory(json!({"days_available": true})),
            "days_available must be an integer from 0 to 365.",
        ),
        (
            statutory(json!({"one_third_reduction": 1})),
            "one_third_reduction must be a boolean.",
        ),
        (
            statutory(json!({"cost_price": "-1.00"})),
            "Amounts must be finite non-negative Decimals, at most 2dp and 1e12.",
        ),
        (
            operating(json!({"lease_charges": "1.00"})),
            "A car is either owned, with a depreciated_value, or leased, with lease_charges; set the other to 0.",
        ),
        (
            operating(json!({"business_use": "1.01"})),
            "business_use must be a finite Decimal fraction from 0 to 1.",
        ),
        (
            operating(json!({"days_held": -1})),
            "days_held must be an integer from 0 to 365.",
        ),
        (
            operating(json!({"statutory_formula_taxable_value": "1.001"})),
            "Amounts must be finite non-negative Decimals, at most 2dp and 1e12.",
        ),
        (
            operating(json!({"electric_car_exempt": "no"})),
            "electric_car_exempt must be a boolean.",
        ),
    ];
    for (result, message) in cases {
        assert_eq!(result, Err(message.to_string()));
    }
}

#[test]
fn the_catalogue_and_periods_describe_both_worksheets() {
    let catalogue = api::evaluate("worksheet-catalogue", &json!({})).unwrap();
    for (kind, command, checked) in [
        ("fbt_car_statutory", "fbt-car-statutory", "2026-10-29"),
        (
            "fbt_car_operating_cost",
            "fbt-car-operating-cost",
            "2026-11-06",
        ),
    ] {
        let entry = &catalogue[kind];
        assert_eq!(entry["required_inputs"]["year_ended"], "integer");
        assert_eq!(entry["supported_periods"][1]["end"], "2027-03-31");
        assert_eq!(entry["source_checked"], checked);
        // The catalogue's own example runs as given.
        let mut facts = entry["example"]["facts"].clone();
        facts.as_object_mut().unwrap().remove("kind");
        let result = api::evaluate(command, &facts).unwrap();
        assert_eq!(result["calculation"], kind);
        assert_eq!(
            api::evaluate("periods", &json!({"kind": kind})).unwrap(),
            json!([
                {"id": "2026", "basis": "FBT year", "start": "2025-04-01", "end": "2026-03-31",
                 "arguments": {"year_ended": 2026}},
                {"id": "2027", "basis": "FBT year", "start": "2026-04-01", "end": "2027-03-31",
                 "arguments": {"year_ended": 2027}},
            ])
        );
    }
    assert_eq!(
        catalogue["fbt_car_statutory"]["example"]["facts"]["days_available"],
        274
    );
}

/// The note every car result carries after the 2 standard warnings.
const REPORTABLE_NOTE: &str = "reportable_taxable_value is this car benefit's taxable value before any exemption, not a reportable fringe benefits amount. The employee's reportable fringe benefits amount is the total reportable taxable value of all their reportable fringe benefits for the FBT year multiplied by the type 2 (lower) gross-up rate, when that total exceeds $2,000. A car benefit from the private use of a pooled or shared car is not reportable. This worksheet determines neither.";

fn check_reportable(result: &Value, reportable: &str, taxable: &str) {
    assert_eq!(result["amounts"]["reportable_taxable_value"], reportable);
    assert_eq!(
        result["amounts"]["taxable_value_before_exemption"],
        reportable
    );
    assert_eq!(result["amounts"]["taxable_value"], taxable);
    // The new figure is the last amount, after every existing one.
    let keys: Vec<&String> = result["amounts"].as_object().unwrap().keys().collect();
    assert_eq!(keys.last().unwrap().as_str(), "reportable_taxable_value");
    let warnings = result["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 3);
    assert_eq!(warnings[2], REPORTABLE_NOTE);
}

#[test]
fn a_taxable_car_reports_its_taxable_value() {
    check_reportable(&statutory(json!({})).unwrap(), "4804.38", "4804.38");
    check_reportable(&operating(json!({})).unwrap(), "8500.00", "8500.00");
}

#[test]
fn an_exempt_electric_car_reports_its_notional_value() {
    // ¶3-045: an exempt electric car's taxable value still goes into the
    // employee's reportable fringe benefits amount.
    let result = statutory(json!({"electric_car_exempt": true})).unwrap();
    check_reportable(&result, "4804.38", "0.00");
    let result = operating(json!({"electric_car_exempt": true})).unwrap();
    check_reportable(&result, "8500.00", "0.00");
}

#[test]
fn the_reportable_value_is_after_the_recipients_payment() {
    // ¶3-020's $10,000 gross value less Tom's $1,500.
    let result = statutory(json!({
        "cost_price": "50000.00", "days_available": 365, "employee_contribution": "1500.00",
    }))
    .unwrap();
    check_reportable(&result, "8500.00", "8500.00");
    let result = statutory(json!({
        "cost_price": "50000.00", "days_available": 365, "employee_contribution": "1500.00",
        "electric_car_exempt": true,
    }))
    .unwrap();
    check_reportable(&result, "8500.00", "0.00");
    // A payment above the gross value leaves nothing to report.
    let result = statutory(json!({"employee_contribution": "5000.00"})).unwrap();
    check_reportable(&result, "0.00", "0.00");
    // Item 23B example 7 less a $500 payment, below the $8,500 statutory value.
    let result = operating(json!({
        "running_costs": "10000.00", "depreciated_value": "0.00", "business_use": "0.7",
        "employee_contribution": "500.00", "electric_car_exempt": true,
    }))
    .unwrap();
    check_reportable(&result, "2500.00", "0.00");
}

/// 2 / 12 recurs, but 30% of the operating costs on it is $5,261.515.
#[test]
fn a_half_cent_after_a_recurring_depreciation_rate_rounds_up() {
    let a = amounts(operating(json!({
        "running_costs": "8346.68", "depreciated_value": "36350.00",
        "effective_life_years": "12", "business_use": "0.7", "employee_contribution": "0.00",
        "statutory_formula_taxable_value": "900000.00",
    })));
    assert_eq!(a["operating_costs"], "17538.38");
    assert_eq!(a["gross_taxable_value"], "5261.52");
    assert_eq!(a["taxable_value"], "5261.52");
    // $146,385.43 x 2 / 2.4 x 219 / 365 is $73,192.715.
    let a = amounts(operating(json!({
        "depreciated_value": "146385.43", "effective_life_years": "2.4", "days_held": 219,
    })));
    assert_eq!(a["deemed_depreciation"], "73192.72");
}

/// $1.00 at a private use of 0.0049999999999999999999999999 is under half a cent.
#[test]
fn a_value_just_under_a_half_cent_rounds_down() {
    let a = amounts(operating(json!({
        "running_costs": "1.00", "depreciated_value": "0.00", "effective_life_years": "0",
        "business_use": "0.9950000000000000000000000001", "employee_contribution": "0.00",
        "statutory_formula_taxable_value": "900000.00",
    })));
    for key in [
        "gross_taxable_value",
        "taxable_value",
        "reportable_taxable_value",
    ] {
        assert_eq!(a[key], "0.00", "{key}");
    }
}

/// FBTAA s 9(1): an optional first_use_date caps days_available and days_held
/// to the days remaining in the FBT year from first use to 31 March inclusive.
#[test]
fn first_use_date_caps_days_in_fbt_year() {
    let stat = |days: i64, first: &str| {
        json!({
            "cost_price": "50000.00", "later_accessories": "0.00",
            "one_third_reduction": false, "days_available": days,
            "employee_contribution": "2000.00", "electric_car_exempt": true,
            "year_ended": 2027, "scope_confirmed": true, "first_use_date": first,
        })
    };
    // 1 October 2026 to 31 March 2027 is 182 days ($2,986.30 reportable).
    let ok = api::evaluate("fbt-car-statutory", &stat(182, "2026-10-01")).unwrap();
    assert_eq!(ok["amounts"]["reportable_taxable_value"], "2986.30");
    assert_eq!(
        api::evaluate_coded("fbt-car-statutory", &stat(183, "2026-10-01"))
            .unwrap_err()
            .code,
        "input.day_count_invalid"
    );
    assert_eq!(
        api::evaluate_coded("fbt-car-statutory", &stat(365, "2027-03-31"))
            .unwrap_err()
            .code,
        "input.day_count_invalid"
    );
    assert!(api::evaluate("fbt-car-statutory", &stat(1, "2027-03-31")).is_ok());
    assert!(api::evaluate("fbt-car-statutory", &stat(365, "2026-01-01")).is_ok());
    assert_eq!(
        api::evaluate_coded("fbt-car-statutory", &stat(0, "2027-04-01"))
            .unwrap_err()
            .code,
        "fbt_car.first_use_after_year"
    );
    let op_bad = json!({
        "running_costs": "5200.00", "lease_charges": "0.00",
        "depreciated_value": "50000.00", "effective_life_years": "8",
        "days_held": 183, "business_use": "0.5", "employee_contribution": "0.00",
        "statutory_formula_taxable_value": "8500.00", "electric_car_exempt": false,
        "year_ended": 2027, "scope_confirmed": true, "first_use_date": "2026-10-01",
    });
    assert_eq!(
        api::evaluate_coded("fbt-car-operating-cost", &op_bad)
            .unwrap_err()
            .code,
        "input.day_count_invalid"
    );
}
