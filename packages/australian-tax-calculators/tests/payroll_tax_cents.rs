// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The cents that the Victorian (Payroll Tax Act 2007 Sch 2 cl 23), Queensland
//! (Payroll Tax Act 1971 s 95) and South Australian (Payroll Tax Act 2009 Sch 2
//! cl 21) formulas disregard, each clause read on 24 December 2026. Every
//! amount was worked from the Acts in exact fractions, apart from the crate
//! (docs/calculation-evidence.md#payroll-tax). `payroll_tax_cents_kept.json`
//! holds the 5 other jurisdictions' results as release 2.3.4 gives them. Every
//! employer here is fabricated.
use australian_tax_calculators::api;
use serde_json::{Value, json};

const SURCHARGE: &str = "mental_health_and_wellbeing_surcharge";
const LEVY: &str = "mental_health_levy_primary";
const MORE_LEVY: &str = "mental_health_levy_additional";
const LEVIED_ABOVE: &str = "primary_periodic_threshold";

fn annual(place: &str, taxable: &str, australian: &str) -> Value {
    let mut v = json!({
        "jurisdiction": place, "taxable_wages": taxable, "australian_wages": australian,
        "group_member": false, "employed_all_year": true,
        "year": "2026-27", "scope_confirmed": true,
    });
    if place == "vic" {
        v["regional_employer"] = json!(false);
    }
    v
}

/// August 2026, on the month's taxable and interstate wages and the year's
/// estimates of each.
fn monthly(place: &str, [tw, iw, etw, eiw]: [&str; 4]) -> Value {
    let mut v = json!({
        "jurisdiction": place, "month": "2026-08",
        "taxable_wages": tw, "interstate_wages": iw,
        "estimated_taxable_wages": etw, "estimated_interstate_wages": eiw,
        "group_member": false, "employed_all_year": true,
        "year": "2026-27", "scope_confirmed": true,
    });
    if place != "sa" {
        v["regional_employer"] = json!(false);
    }
    if place == "qld" && iw == "0.00" {
        v["previous_interstate_wage_payer"] = json!(false);
    }
    v
}

/// A pays $2,000,000.99 of taxable and $1,000,000.99 of interstate wages, and
/// B `other` of taxable wages; A is the designated group employer.
fn group(place: &str, other: &str) -> Value {
    json!({
        "jurisdiction": place, "employer": "A",
        "persons": [
            {"id": "A", "taxable_wages": "2000000.99", "interstate_wages": "1000000.99"},
            {"id": "B", "taxable_wages": other, "interstate_wages": "0.00"},
        ],
        "related_bodies_corporate": [["A", "B"]], "designated_group_employers": ["A"],
        "employed_all_year": true, "year": "2026-27", "scope_confirmed": true,
    })
}

fn run(command: &str, input: &Value) -> Value {
    api::evaluate(command, input).unwrap()
}

#[track_caller]
fn check(command: &str, input: &Value, want: &[(&str, &str)]) {
    let result = run(command, input);
    for (key, amount) in want {
        assert_eq!(result["amounts"][key], *amount, "{key} of {input}");
    }
}

/// The step `id` of the printed working.
fn step(command: &str, input: &Value, id: &str) -> Value {
    let doc = run("derive", &json!({"command": command, "input": input}));
    let steps = doc["steps"].as_array().unwrap();
    steps.iter().find(|s| s["id"] == id).unwrap().clone()
}

/// Each annual formula takes the taxable and the interstate wages in whole
/// dollars, so wages above a threshold by cents only are at the threshold.
#[test]
fn south_australian_formulas_take_whole_dollars() {
    for (taxable, australian, want) in [
        (
            "2000000.99",
            "2000000.99",
            [("deduction", "600000.00"), ("payroll_tax", "69300.00")],
        ),
        (
            "1600000.99",
            "1600000.99",
            [("deduction", "600000.00"), ("payroll_tax", "24750.00")],
        ),
        (
            "1500000.99",
            "1500000.99",
            [("deduction", "600000.00"), ("payroll_tax", "0.00")],
        ),
        (
            "2000000.99",
            "3000000.99",
            [("deduction", "400000.00"), ("payroll_tax", "79200.00")],
        ),
    ] {
        check("payroll-tax", &annual("sa", taxable, australian), &want);
    }
}

/// Victoria's deduction and surcharges are in whole dollars too.
#[test]
fn victorian_formulas_take_and_give_whole_dollars() {
    for (taxable, australian, want) in [
        (
            "2000000.99",
            "2900000.99",
            [("deduction", "689655.00"), ("payroll_tax", "63551.73")],
        ),
        (
            "1000000.99",
            "1000000.99",
            [("deduction", "1000000.00"), ("payroll_tax", "0.00")],
        ),
        (
            "10000000.99",
            "10000000.99",
            [(SURCHARGE, "0.00"), ("total", "485000.00")],
        ),
        (
            "100000100.99",
            "100000100.99",
            [(SURCHARGE, "450001.00"), ("total", "5750006.85")],
        ),
    ] {
        check("payroll-tax", &annual("vic", taxable, australian), &want);
    }
}

/// Section 29(1) applies Queensland's rate to the wages less the deduction in
/// words, so the wages above the deduction and the tax keep their cents. The
/// rate turns on the wages as paid (s 10(2)), and the levies' formula takes
/// the total wages (s 43I), $149,999,999.98 here, as 1 amount.
#[test]
fn queensland_taxes_the_cents_above_a_whole_deduction() {
    for (taxable, australian, want) in [
        (
            "2000000.99",
            "2000000.99",
            [("deduction", "1200000.00"), ("payroll_tax", "38000.05")],
        ),
        (
            "1300000.99",
            "1300000.99",
            [("deduction", "1300000.00"), ("payroll_tax", "0.05")],
        ),
        (
            "6500000.99",
            "6500000.99",
            [("deduction", "557142.00"), ("payroll_tax", "294171.52")],
        ),
        // $1,089,775 5/7 x 1,940,099 / 2,771,570 is exactly $762,843.
        (
            "1940099.00",
            "2771570.00",
            [("deduction", "762843.00"), ("payroll_tax", "55919.66")],
        ),
        // A deduction above the wages covers them, cents and all.
        (
            "500000.99",
            "500000.99",
            [("deduction", "500000.99"), ("payroll_tax", "0.00")],
        ),
        (
            "80000000.99",
            "149999999.98",
            [(LEVY, "186666.00"), (MORE_LEVY, "133333.00")],
        ),
    ] {
        check("payroll-tax", &annual("qld", taxable, australian), &want);
    }
}

/// A formula takes the cents of each amount in it, so $1.98 of Australian
/// wages paid as 99 cents in each place is nil.
#[test]
fn wages_of_cents_alone_are_nil() {
    for place in ["vic", "qld", "sa"] {
        let r = run("payroll-tax", &annual(place, "0.99", "1.98"));
        assert_eq!(r["amounts"]["whole_australian_wages"], "0.00", "{place}");
        assert_eq!(r["amounts"]["total"], "0.00", "{place}");
        let month = monthly(place, ["1.00", "1.00", "0.99", "0.99"]);
        let refusal = api::evaluate_coded("payroll-tax-monthly", &month).unwrap_err();
        assert_eq!(refusal.code, "payroll_tax_monthly.estimate_invalid");
    }
    let act = monthly("act", ["1.00", "1.00", "0.99", "0.99"]);
    let mut act = act.as_object().unwrap().clone();
    act.remove("regional_employer");
    check(
        "payroll-tax-monthly",
        &Value::Object(act),
        &[("total", "0.00")],
    );
}

/// The year settles against the tax worked on whole dollars; the stated
/// periodic tax keeps its cents, as s 83 takes a difference, not a formula.
#[test]
fn the_reconciliation_keeps_the_cents_of_the_tax_paid() {
    for (place, extra, payable) in [
        ("vic", ("other_refunds", "0.00"), "13551.18"),
        ("sa", ("other_refunds", "0.00"), "28516.69"),
        ("qld", ("periodic_levy", "0.00"), "9900.99"),
    ] {
        let mut v = annual(place, "2000000.99", "2900000.99");
        v["periodic_tax"] = json!("50000.55");
        v[extra.0] = json!(extra.1);
        check("payroll-tax", &v, &[("adjustment_payable", payable)]);
    }
}

/// The month's wages, the year's estimates and what each formula gives are in
/// whole dollars; the tax keeps its cents.
#[test]
fn monthly_formulas_take_and_give_whole_dollars() {
    for (place, wages, want) in [
        (
            "sa",
            ["200000.99", "100000.00", "2000000.00", "1000000.00"],
            [("deduction", "33333.00"), ("payroll_tax", "8250.02")],
        ),
        (
            "sa",
            ["140000.99", "0.00", "1500000.99", "0.00"],
            [("deduction", "50000.00"), ("payroll_tax", "0.00")],
        ),
        (
            "qld",
            ["200000.99", "0.00", "2400000.00", "0.00"],
            [("deduction", "95237.00"), ("payroll_tax", "4976.29")],
        ),
        // $541,666 of wages keeps 4.75%; the wages as paid are more (s 10).
        (
            "qld",
            ["541666.99", "0.00", "6500000.99", "0.00"],
            [("deduction", "46428.00"), ("payroll_tax", "24514.33")],
        ),
        // Section 17 takes the 2 estimates as 1 total, $3,000,001.98.
        (
            "qld",
            ["300000.99", "100000.99", "1000000.99", "2000000.99"],
            [("deduction", "29364.00"), (LEVIED_ABOVE, "277777.00")],
        ),
    ] {
        check("payroll-tax-monthly", &monthly(place, wages), &want);
    }
}

/// Victoria's monthly deduction and surcharges, S and T (Sch 2 cll 4 to 6).
#[test]
fn victorian_monthly_formulas_take_and_give_whole_dollars() {
    for (place, wages, want) in [
        (
            "vic",
            ["200000.99", "0.00", "2400000.00", "0.00"],
            [("deduction", "83333.00"), ("payroll_tax", "5658.35")],
        ),
        // Clause 5(1): $83,333 - $25,000 / 12 x 50% is $82,291.33.
        (
            "vic",
            ["200000.00", "0.00", "3025000.00", "0.00"],
            [("deduction", "82291.00"), ("payroll_tax", "5708.89")],
        ),
        (
            "vic",
            ["833333.99", "0.00", "9999999.99", "0.00"],
            [(SURCHARGE, "0.00"), ("total", "40416.65")],
        ),
        (
            "vic",
            ["8333333.99", "0.00", "99999999.99", "0.00"],
            [(SURCHARGE, "37500.00"), ("total", "479166.65")],
        ),
        // Clause 4(4) turns on the estimated wages, here $10,000,000.50,
        // before any formula: 0.5% x ($1,000,000 - 0.6 x $833,333).
        (
            "vic",
            ["1000000.99", "1.00", "6000000.50", "4000000.00"],
            [(SURCHARGE, "2500.00"), ("total", "53500.00")],
        ),
        (
            "vic",
            ["20000000.99", "1.00", "60000000.99", "60000000.99"],
            [(SURCHARGE, "177083.00"), ("total", "1324166.00")],
        ),
        // Half of $833,333 is above the wages by 50 cents, then by $199.50:
        // 0.5% of each is below nil by cents alone.
        (
            "vic",
            ["416666.99", "1.00", "10000000.00", "10000000.00"],
            [(SURCHARGE, "0.00"), ("total", "20208.30")],
        ),
        (
            "vic",
            ["416467.00", "1.00", "10000000.00", "10000000.00"],
            [(SURCHARGE, "0.00"), ("total", "20198.65")],
        ),
    ] {
        check("payroll-tax-monthly", &monthly(place, wages), &want);
    }
}

/// 0.5% of $200.50 is $1.0025 below nil, more than cents.
#[test]
fn a_victorian_surcharge_a_dollar_below_nil_is_refused() {
    let wages = ["416466.00", "1.00", "10000000.00", "10000000.00"];
    let refusal = api::evaluate_coded("payroll-tax-monthly", &monthly("vic", wages)).unwrap_err();
    assert_eq!(refusal.code, "payroll_tax_monthly.surcharge_negative");
}

/// Victoria's cl 6(4) holds a stated deduction to the cl 5(1) amount, here
/// $82,291.33, each in whole dollars.
#[test]
fn a_victorian_stated_deduction_is_held_to_the_cap_in_whole_dollars() {
    let mut v = monthly("vic", ["500000.00", "1.00", "3025000.00", "10000.00"]);
    v["stated_deduction"] = json!("82291.33");
    let want = [("deduction", "82291.00"), ("payroll_tax", "20258.89")];
    check("payroll-tax-monthly", &v, &want);
    v["stated_deduction"] = json!("82292.00");
    let refusal = api::evaluate_coded("payroll-tax-monthly", &v).unwrap_err();
    assert_eq!(refusal.code, "payroll_tax_monthly.deduction_above_cap");
}

/// An amount stated for a formula loses its cents there; Queensland's s 20(1)
/// takes a stated deduction from the wages in words, so it keeps them.
#[test]
fn stated_amounts_lose_their_cents_only_in_a_formula() {
    for (place, deduction, tax) in [
        ("vic", "20000.00", "8730.00"),
        ("sa", "20000.00", "8910.00"),
        ("qld", "20000.99", "8550.00"),
    ] {
        let mut v = monthly(place, ["200000.99", "1.00", "2000000.00", "2000000.00"]);
        v["stated_deduction"] = json!("20000.99");
        if place == "qld" {
            v["stated_primary_threshold"] = json!("100000.99");
        }
        let want = [("deduction", deduction), ("payroll_tax", tax)];
        check("payroll-tax-monthly", &v, &want);
        if place == "qld" {
            let want = [(LEVIED_ABOVE, "100000.00"), (LEVY, "250.00")];
            check("payroll-tax-monthly", &v, &want);
        }
    }
}

/// The group's wages, $2,500,001.98 and $1,000,000.99, are shown as paid and
/// lose their cents once totalled. Victoria's and Queensland's group deductions
/// are amounts a formula gives; South Australia's is a term of cl 9(2)'s
/// formula, so its own cents stay.
#[test]
fn the_groups_totals_lose_their_cents() {
    for (place, deduction) in [
        ("sa", "428571.48"),
        ("vic", "535713.00"),
        ("qld", "704081.00"),
    ] {
        let want = [
            ("taxable_wages", "2500001.98"),
            ("interstate_wages", "1000000.99"),
            ("australian_wages", "3500002.97"),
            ("whole_taxable_wages", "2500001.00"),
            ("whole_australian_wages", "3500001.00"),
            ("group_deduction", deduction),
        ];
        check("payroll-tax-group", &group(place, "500000.99"), &want);
    }
}

/// The designated group employer's wages lose their cents before the group
/// deduction, $428,571.48 here, comes off them (SA Sch 1 cl 9(2)).
#[test]
fn the_designated_employers_wages_lose_their_cents() {
    let mut v = group("sa", "2071430.38");
    v["persons"][0]["taxable_wages"] = json!("428571.60");
    let refusal = api::evaluate_coded("payroll-tax-group", &v).unwrap_err();
    assert_eq!(refusal.code, "payroll_tax_group.dge_wages_below_deduction");
    v["persons"][0]["taxable_wages"] = json!("428572.00");
    v["persons"][1]["taxable_wages"] = json!("2071429.98");
    check("payroll-tax-group", &v, &[("group_deduction", "428571.48")]);
}

/// Queensland's group deduction is no more than the group's wages, whose cents
/// its members deduct too (ss 45 and 48(2)).
#[test]
fn a_queensland_group_shares_the_cents_of_its_wages() {
    let mut v = group("qld", "500000.99");
    v["persons"][0]["taxable_wages"] = json!("200000.99");
    v["persons"][0]["interstate_wages"] = json!("0.00");
    v["excess_deduction_order"] = json!(["B"]);
    let want = [
        ("taxable_wages", "700001.98"),
        ("whole_taxable_wages", "700001.00"),
        ("group_deduction", "700001.98"),
        ("dge_deduction", "200000.99"),
        ("excess_deduction", "500000.99"),
        ("excess_unshared", "0.00"),
    ];
    check("payroll-tax-group", &v, &want);
}

/// Whether a group is over the threshold is no formula (Vic and SA Sch 1 cl 8),
/// so a cent over it leaves Victoria's members liable, at the threshold's
/// deduction. South Australia's cl 9(4) and (5) set no rate until the group's
/// wages are over it in whole dollars.
#[test]
fn a_group_a_cent_over_the_threshold() {
    for (place, wages, liable, deduction) in [
        ("vic", "1000000.01", true, "1000000.00"),
        ("sa", "1500000.99", false, "0.00"),
        ("sa", "1500001.00", true, "600000.00"),
    ] {
        let mut v = group(place, "0.00");
        v["persons"][0]["taxable_wages"] = json!(wages);
        v["persons"][0]["interstate_wages"] = json!("0.00");
        let r = run("payroll-tax-group", &v);
        assert_eq!(r["members_liable"], liable, "{place}");
        assert_eq!(r["amounts"]["group_deduction"], deduction, "{place}");
    }
}

/// The printed working shows the cents dropped and cites the provision.
#[test]
fn the_working_cites_the_provision_that_drops_the_cents() {
    let year = annual("sa", "2000000.99", "3000000.99");
    let month = monthly("vic", ["1.99", "1.99", "2.99", "2.99"]);
    let levy_month = monthly("qld", ["1.99", "1.99", "2.99", "2.99"]);
    let members = group("vic", "500000.99");
    let [sa, vic, qld] = [
        "Payroll Tax Act 2009 (SA) Sch 2 cl 21",
        "Payroll Tax Act 2007 (Vic) Sch 2 cl 23",
        "Payroll Tax Act 1971 (Qld) s 95",
    ];
    let estimated = "whole_estimated_interstate_wages";
    for (command, input, id, clause, working) in [
        (
            "payroll-tax",
            &year,
            "whole_australian_wages",
            sa,
            "floor(2000000.99) + floor(3000000.99 - 2000000.99)",
        ),
        ("payroll-tax-monthly", &month, estimated, vic, "floor(2.99)"),
        (
            "payroll-tax-monthly",
            &levy_month,
            estimated,
            qld,
            "floor(2.99 + 2.99) - floor(2.99)",
        ),
        (
            "payroll-tax-group",
            &members,
            "whole_taxable_wages",
            vic,
            "floor(2500001.98)",
        ),
    ] {
        let step = step(command, input, id);
        let text = step.to_string();
        assert!(text.contains(clause), "{id}: {text}");
        assert!(text.contains(working), "{id}: {text}");
    }
}

/// State Revenue Office Victoria, 'Interstate wages and nexus provisions'
/// (updated 22 October 2026), examples 1 and 2, and the Queensland Revenue
/// Office, 'Calculating the mental health levy': $2,500,000 / 12 = $208,333,
/// $6,979 and $4,583. The SRO's tax keeps its cents, $404.17 and $592.78, but
/// so do its deductions, $41,666.50 and $27,777.67; cl 23 drops those, so the
/// tax is 3 and 4 cents more.
#[test]
fn the_revenue_offices_examples() {
    let half = monthly("vic", ["50000.00", "50000.00", "600000.00", "600000.00"]);
    let want = [("deduction", "41666.00"), ("payroll_tax", "404.20")];
    check("payroll-tax-monthly", &half, &want);
    let third = monthly("vic", ["40000.00", "80000.00", "500000.00", "1000000.00"]);
    let want = [("deduction", "27777.00"), ("payroll_tax", "592.82")];
    check("payroll-tax-monthly", &third, &want);
    let levied = monthly("qld", ["3000000.00", "1.00", "20000000.00", "60000000.00"]);
    let want = [
        (LEVIED_ABOVE, "208333.00"),
        ("additional_periodic_threshold", "2083333.00"),
        (LEVY, "6979.00"),
        (MORE_LEVY, "4583.00"),
    ];
    check("payroll-tax-monthly", &levied, &want);
}

/// New South Wales, Western Australia, Tasmania, the ACT and the Northern
/// Territory have no whole-dollar formula rule, so wages with cents keep their
/// cents (with Northern Territory liabilities rounded down to a multiple of
/// 5 cents under Taxation Administration Act 2007 (NT) s 27).
#[test]
fn the_other_jurisdictions_keep_the_cents() {
    let text = include_str!("data/payroll_tax_cents_kept.json");
    let cases: Vec<Value> = serde_json::from_str(text).unwrap();
    assert_eq!(cases.len(), 33);
    for case in &cases {
        let got = run(case["command"].as_str().unwrap(), &case["input"]);
        for field in ["amounts", "rates"] {
            assert_eq!(got[field], case["expected"][field], "{}", case["input"]);
        }
    }
}
