// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `personal-tax-estimate`: the ATO's worked figures for tax with the Medicare
//! levy (foreign income tax offset guides 2025 and 2026, examples 16 and 17),
//! the surcharge (Tom) and SAPTO (José), read on 15 November 2026; the order
//! and limit of the offsets (ITAA 1997 s 63-10(1)); taxable income worked out
//! from labour income with the standard deduction and compared with the tax
//! withheld, by hand; and every refusal
//! (docs/calculation-evidence.md#personal-tax-estimate).
use australian_tax_calculators::api;
use serde_json::{Value, json};

const COMMAND: &str = "personal-tax-estimate";

/// A single full-year resident with hospital cover all year, no study loan,
/// SAPTO or Division 293, with `extra` replacing or adding top-level inputs.
fn input(year: &str, taxable: &str, extra: Value) -> Value {
    let mut facts = json!({
        "year": year, "scope_confirmed": true, "residency": "full_year_resident",
        "taxable_income": taxable,
        "medicare-levy": {"section_9a_adjustment_applies": false},
        "medicare-levy-surcharge": {"reportable_fringe_benefits": "0",
            "income_for_surcharge_purposes": taxable, "days_without_cover": 0},
    });
    for (k, v) in extra.as_object().unwrap() {
        facts[k] = v.clone();
    }
    facts
}

fn amounts(year: &str, taxable: &str, extra: Value) -> Value {
    api::evaluate(COMMAND, &input(year, taxable, extra)).unwrap()["amounts"].clone()
}

fn refusal(facts: Value) -> api::Refusal {
    api::evaluate_coded(COMMAND, &facts).unwrap_err()
}

fn cents(value: &Value) -> i64 {
    let text = value.as_str().unwrap().replace('.', "");
    text.parse().unwrap()
}

/// The ATO's 'tax on taxable income (includes Medicare levy)', disregarding
/// offsets, from the foreign income tax offset rules guides for 2025 (2024-25)
/// and 2026 (2025-26): Karen's $80,000 and $60,000 and Anna's $19,830. The
/// estimate gives the same basic tax and levy, then applies the low income
/// tax offset, which the guide disregards.
#[test]
fn tax_and_medicare_levy_match_the_ato_foreign_income_tax_offset_examples() {
    // (taxable income, ATO tax with levy, LITO applied, total before credits)
    let cases = [
        ("80000", 1_638_800, 0, 1_638_800),
        ("60000", 998_800, 10_000, 988_800),
        // LITO is $700 but reduces tax only to nil (ATO, Low income tax offset).
        ("19830", 26_080, 26_080, 0),
    ];
    for year in ["2024-25", "2025-26"] {
        for (income, ato, offset, total) in cases {
            let a = amounts(year, income, json!({}));
            let with_levy = cents(&a["basic_income_tax"]) + cents(&a["medicare_levy"]);
            assert_eq!(with_levy, ato, "{year} {income}");
            assert_eq!(
                cents(&a["low_income_tax_offset_applied"]),
                offset,
                "{year} {income}"
            );
            assert_eq!(cents(&a["total_before_credits"]), total, "{year} {income}");
        }
    }
}

/// Anna's $31,130 for 2025-26: the guide's $2,459.60 is $2,068.80 tax and a
/// levy of 10% over $27,222, the 2024-25 low-income threshold. 2025-26's is
/// $28,011, so the levy is $311.90 and the sum $2,380.70.
#[test]
fn the_2025_26_guide_applies_the_2024_25_medicare_threshold_to_anna() {
    let a = amounts("2025-26", "31130", json!({}));
    assert_eq!(a["basic_income_tax"], "2068.80");
    assert_eq!(a["medicare_levy"], "311.90");
    // The guide's levy, in cents: $2,459.60 less $2,068.80 is 10% of $31,130 less $27,222.
    assert_eq!(245_960 - 206_880, (31_130 - 27_222) * 10);
}

/// Tom (ATO, Medicare levy surcharge income, thresholds and rates, 2026-27):
/// $90,000 taxable income, $27,000 reportable fringe benefits, no cover all
/// year: a $1,170 surcharge, beside $17,520 tax and a $1,800 levy.
#[test]
fn tom_pays_the_ato_surcharge_beside_tax_and_the_levy() {
    let surcharge = json!({"reportable_fringe_benefits": "27000",
        "income_for_surcharge_purposes": "117000", "days_without_cover": 365});
    let a = amounts(
        "2026-27",
        "90000",
        json!({"medicare-levy-surcharge": surcharge}),
    );
    assert_eq!(a["basic_income_tax"], "17520.00");
    assert_eq!(a["medicare_levy"], "1800.00");
    assert_eq!(a["medicare_levy_surcharge"], "1170.00");
    assert_eq!(a["total_before_credits"], "20490.00");
}

/// José (ATO, Seniors and pensioners tax offset, 2025-26): single, $39,000
/// rebate income, a $1,720 offset. Taken here as his taxable income too, SAPTO
/// applies before LITO ($625) and his levy is worked out at the SAPTO
/// thresholds, under which he pays none.
#[test]
fn jose_applies_sapto_first_and_takes_the_sapto_medicare_thresholds() {
    let sapto = json!({"rebate_income": "39000", "status": "single"});
    let a = amounts(
        "2025-26",
        "39000",
        json!({"seniors-pensioners-tax-offset": sapto}),
    );
    assert_eq!(a["basic_income_tax"], "3328.00");
    assert_eq!(a["seniors_pensioners_tax_offset_applied"], "1720.00");
    assert_eq!(a["low_income_tax_offset_applied"], "625.00");
    assert_eq!(a["income_tax_after_offsets"], "983.00");
    assert_eq!(a["medicare_levy"], "0.00");
    assert_eq!(a["total_before_credits"], "983.00");
    // Without SAPTO the same income pays the full 2% levy.
    assert_eq!(
        amounts("2025-26", "39000", json!({}))["medicare_levy"],
        "780.00"
    );
}

/// Each amount names the worksheet it came from, each part's own result is
/// kept whole, and the parts not given are listed.
#[test]
fn each_line_names_its_worksheet_and_each_part_keeps_its_sources() {
    let loan = json!({"repayment_income": "86380"});
    let facts = input("2026-27", "86380", json!({"study-loan-repayment": loan}));
    let out = api::evaluate(COMMAND, &facts).unwrap();
    assert_eq!(
        out["working"]["basic_income_tax"],
        "resident-tax: basic_income_tax"
    );
    assert_eq!(
        out["working"]["income_tax_after_offsets"],
        "basic_income_tax - seniors_pensioners_tax_offset_applied - low_income_tax_offset_applied"
    );
    let keys: Vec<&String> = out["amounts"].as_object().unwrap().keys().collect();
    let working: Vec<&String> = out["working"].as_object().unwrap().keys().collect();
    assert_eq!(keys, working);
    assert_eq!(
        out["not_composed"],
        json!(["seniors-pensioners-tax-offset", "division-293"])
    );
    let alone = json!({"repayment_income": "86380", "year": "2026-27", "scope_confirmed": true});
    let part = api::evaluate("study-loan-repayment", &alone).unwrap();
    assert_eq!(out["components"]["study-loan-repayment"], part);
    assert_eq!(
        out["amounts"]["study_loan_repayment"],
        part["amounts"]["compulsory_repayment"]
    );
    for (_, result) in out["components"].as_object().unwrap() {
        assert!(!result["sources"].as_array().unwrap().is_empty());
    }
}

/// Division 293 tax is shown but kept out of the total: its own notice assesses it.
#[test]
fn division_293_is_shown_outside_the_total() {
    let div293 = json!({"division_293_income": "240000.00", "low_tax_contributions": "30000.00"});
    let with = amounts("2025-26", "240000", json!({"division-293": div293}));
    let without = amounts("2025-26", "240000", json!({}));
    assert_eq!(with["division_293_tax"], "3000.00");
    assert_eq!(without["division_293_tax"], "0.00");
    assert_eq!(
        with["total_before_credits"],
        without["total_before_credits"]
    );
}

#[test]
fn a_working_holiday_maker_is_refused() {
    // A part-year resident is composed: tests/part_year_estimate.rs.
    let r = refusal(input(
        "2025-26",
        "50000",
        json!({"residency": "working_holiday_maker"}),
    ));
    assert_eq!(r.code, "estimate.residency_unsupported");
    let r = refusal(input("2025-26", "50000", json!({"residency": "resident"})));
    assert_eq!(r.code, "input.residency_invalid");
    let mut facts = input("2025-26", "50000", json!({}));
    facts.as_object_mut().unwrap().remove("residency");
    assert_eq!(refusal(facts).code, "input.missing_field");
}

/// A full-year foreign resident's inputs: the shared ones, with `extra` added.
fn foreign(year: &str, taxable: &str, extra: Value) -> Value {
    let mut facts = json!({"year": year, "scope_confirmed": true,
        "residency": "foreign_resident", "taxable_income": taxable});
    for (k, v) in extra.as_object().unwrap() {
        facts[k] = v.clone();
    }
    facts
}

/// A foreign resident for the full year (ATO, Tax rates - foreign resident,
/// last updated 1 June 2026, read on 15 November 2026: 30c for each $1 to
/// $135,000, $60,850 plus 45c for each $1 over $190,000 for 2024-25 and
/// 2025-26) pays basic tax on the foreign resident scale, has no low income
/// tax offset (ITAA 1997 s 61-110(1)(a)) and pays no Medicare levy or
/// surcharge (ITAA 1936 s 251S(1)(a)). Division 293 tax still applies, outside
/// the total: 15% of the lesser of $30,000 and the $30,000 over $250,000.
#[test]
fn a_foreign_resident_pays_the_foreign_resident_scale_without_lito_or_levies() {
    for (year, income, tax) in [
        ("2025-26", "60000", "18000.00"),
        ("2024-25", "19830", "5949.00"),
        ("2025-26", "250000", "87850.00"),
    ] {
        let out = api::evaluate(COMMAND, &foreign(year, income, json!({}))).unwrap();
        let a = &out["amounts"];
        assert_eq!(a["basic_income_tax"], tax, "{year} {income}");
        for key in [
            "low_income_tax_offset_applied",
            "medicare_levy",
            "medicare_levy_surcharge",
        ] {
            assert_eq!(a[key], "0.00", "{key}");
        }
        assert_eq!(a["total_before_credits"], tax, "{year} {income}");
        assert_eq!(out["residency"], "foreign_resident");
        let alone = json!({"taxable_income": income, "year": year, "scope_confirmed": true});
        assert_eq!(
            out["components"]["foreign-resident-tax"],
            api::evaluate("foreign-resident-tax", &alone).unwrap()
        );
        assert_eq!(
            out["working"]["basic_income_tax"],
            "foreign-resident-tax: basic_income_tax"
        );
    }
    let div293 = json!({"division-293": {"division_293_income": "250000",
        "low_tax_contributions": "30000"}});
    let a = &api::evaluate(COMMAND, &foreign("2025-26", "250000", div293)).unwrap()["amounts"];
    assert_eq!(a["division_293_tax"], "4500.00");
    assert_eq!(a["total_before_credits"], "87850.00");
}

/// A foreign resident gives no Medicare levy or surcharge input, which do not
/// apply, and no SAPTO or study loan, which the estimate composes for a
/// resident only: a foreign resident's study loan repayment includes the
/// overseas levy on worldwide income, which study-loan-repayment excludes.
#[test]
fn a_foreign_resident_part_that_does_not_apply_is_refused() {
    let surcharge = json!({"reportable_fringe_benefits": "0",
        "income_for_surcharge_purposes": "60000", "days_without_cover": 0});
    for (part, given, code) in [
        (
            "medicare-levy",
            json!({"section_9a_adjustment_applies": false}),
            "input.field_unknown",
        ),
        ("medicare-levy-surcharge", surcharge, "input.field_unknown"),
        (
            "seniors-pensioners-tax-offset",
            json!({"rebate_income": "60000", "status": "single"}),
            "estimate.residency_unsupported",
        ),
        (
            "study-loan-repayment",
            json!({"repayment_income": "60000"}),
            "estimate.residency_unsupported",
        ),
    ] {
        let mut facts = foreign("2025-26", "60000", json!({}));
        facts[part] = given;
        let r = refusal(facts);
        assert_eq!(r.code, code, "{part}");
        assert!(r.message.starts_with(part), "{}", r.message);
    }
}

/// A part's refusal is the part's own code under its name, never a partial total.
#[test]
fn a_part_refusal_keeps_its_code_and_names_the_part() {
    // A sole parent: the surcharge worksheet refuses s 8C (R2980).
    let sole_parent = json!({"reportable_fringe_benefits": "0",
        "income_for_surcharge_purposes": "50000", "days_without_cover": 0,
        "dependent_children": 1});
    let r = refusal(input(
        "2025-26",
        "50000",
        json!({"medicare-levy-surcharge": sole_parent}),
    ));
    assert_eq!(r.code, "input.field_unknown");
    assert!(
        r.message
            .starts_with("medicare-levy-surcharge: dependent_children"),
        "{}",
        r.message
    );
    // Study loan repayment has no 2024-25 rates.
    let loan = json!({"study-loan-repayment": {"repayment_income": "50000"}});
    let r = refusal(input("2024-25", "50000", loan));
    assert_eq!(r.code, "period.unsupported");
    assert!(
        r.message.starts_with("study-loan-repayment: "),
        "{}",
        r.message
    );
    let r = refusal(input("2025-26", "50000", json!({"scope_confirmed": false})));
    assert_eq!(r.code, "scope.not_confirmed");
    assert!(r.message.starts_with("resident-tax: "), "{}", r.message);
}

#[test]
fn a_missing_or_repeated_input_is_refused() {
    let mut facts = input("2025-26", "50000", json!({}));
    facts
        .as_object_mut()
        .unwrap()
        .remove("medicare-levy-surcharge");
    let r = refusal(facts);
    assert_eq!(
        (r.code, r.message.as_str()),
        ("input.missing_field", "medicare-levy-surcharge is required")
    );
    let r = refusal(input(
        "2025-26",
        "50000",
        json!({"low-income-tax-offset": {}}),
    ));
    assert_eq!(r.code, "input.field_unknown");
    // Shared inputs are given once, and SAPTO entitlement comes from the offset.
    for (key, value) in [("year", json!("2025-26")), ("sapto_entitled", json!(true))] {
        let mut levy = json!({"section_9a_adjustment_applies": false});
        levy[key] = value;
        let r = refusal(input("2025-26", "50000", json!({"medicare-levy": levy})));
        assert_eq!(r.code, "input.field_unknown", "{key}");
    }
    // A field a part does not take is refused, also by a part that alone
    // ignores one, so a contradictory residency cannot hide inside a part.
    for (part, given) in [
        (
            "study-loan-repayment",
            json!({"repayment_income": "50000", "residency": "foreign_resident"}),
        ),
        (
            "division-293",
            json!({"division_293_income": "50000", "low_tax_contributions": "0",
                "low_tax_contribution": "9000"}),
        ),
    ] {
        let mut facts = input("2025-26", "50000", json!({}));
        facts[part] = given;
        let r = refusal(facts);
        assert_eq!(r.code, "input.field_unknown", "{part}");
        assert!(
            r.message.ends_with(&format!("is not an input of {part}")),
            "{}",
            r.message
        );
    }
}

/// The parts describe one family: a spouse in each or in none, one spouse
/// taxable income, and no dependants without a spouse, whom the surcharge
/// worksheet excludes (Medicare Levy Act 1986 s 8C).
#[test]
fn parts_that_describe_different_families_are_refused() {
    let levy = json!({"section_9a_adjustment_applies": false,
        "spouse_taxable_income": "20000", "spouse_sapto_entitled": true});
    let surcharge = json!({"reportable_fringe_benefits": "0",
        "income_for_surcharge_purposes": "30000", "days_without_cover": 0,
        "spouse_income_for_surcharge_purposes": "20000"});
    let sapto = json!({"rebate_income": "30000", "status": "couple",
        "spouse_rebate_income": "20000"});
    let mut other_spouse = sapto.clone();
    other_spouse["spouse_taxable_income"] = json!("25000");
    for extra in [
        json!({"medicare-levy": levy}),
        json!({"medicare-levy-surcharge": surcharge}),
        json!({"seniors-pensioners-tax-offset": sapto}),
        json!({"medicare-levy": {"section_9a_adjustment_applies": false,
            "dependant_offset_entitled": true}}),
        json!({"medicare-levy": {"section_9a_adjustment_applies": false,
            "dependent_children": 2}}),
        json!({"medicare-levy": levy, "medicare-levy-surcharge": surcharge,
            "seniors-pensioners-tax-offset": other_spouse}),
    ] {
        let r = refusal(input("2025-26", "30000", extra.clone()));
        assert_eq!(r.code, "estimate.family_mismatch", "{extra}");
    }
    let mut same_spouse = sapto.clone();
    same_spouse["spouse_taxable_income"] = json!("20000.00");
    same_spouse["spouse_sapto_eligible"] = json!(true);
    let couple = json!({"medicare-levy": levy, "medicare-levy-surcharge": surcharge,
        "seniors-pensioners-tax-offset": same_spouse});
    let out = api::evaluate(COMMAND, &input("2025-26", "30000", couple)).unwrap();
    assert_eq!(out["ok"], true);
}

/// The surcharge worksheet's scope excludes anyone in an exemption category.
#[test]
fn exemption_days_beside_the_surcharge_are_refused() {
    let levy = json!({"section_9a_adjustment_applies": false,
        "medicare_levy_exemption_full_days": 10});
    let r = refusal(input("2025-26", "50000", json!({"medicare-levy": levy})));
    assert_eq!(r.code, "estimate.surcharge_with_exemption");
}

/// A single full-year resident with hospital cover all year, whose taxable
/// income is worked out from `income`: the labour income and the inputs beside
/// it, and `tax_withheld` when given.
fn from_income(year: &str, surcharge_income: &str, income: Value) -> Value {
    let mut facts = input(year, "0", income);
    facts.as_object_mut().unwrap().remove("taxable_income");
    facts["medicare-levy-surcharge"]["income_for_surcharge_purposes"] = json!(surcharge_income);
    facts
}

/// Taxable income from salary, read on 16 November 2026: ITAA 1997 s 4-15(1)
/// (assessable income less deductions, nil where they equal or exceed it),
/// s 25-130 as Act No. 49 of 2026 Sch 4 inserted it for 2026-27 and later
/// years (the lesser of $1,000 and assessable labour income, reduced by the
/// work-related deductions it lists), and TAA 1953 Sch 1 s 18-15(1) (a credit
/// for the amounts withheld). Worked by hand: $85,000 salary, $300 of work
/// expenses, $500 interest and $200 of union fees in 2026-27. The standard
/// deduction is $1,000 - $300 = $700, so taxable income is $85,500 - $1,200 =
/// $84,300. Tax is 15% of $26,800 plus 30% of $39,300, $15,810; there is no
/// low income tax offset above $66,667; the levy is 2%, $1,686; the total is
/// $17,496, and $16,000 withheld leaves $1,496 to pay.
#[test]
fn salary_works_out_taxable_income_with_the_2026_27_standard_deduction() {
    let income = json!({"assessable_labour_income": "85000", "other_assessable_income": "500",
        "work_related_deductions": "300", "other_deductions": "200", "tax_withheld": "16000"});
    let out = api::evaluate(COMMAND, &from_income("2026-27", "84300", income)).unwrap();
    let a = &out["amounts"];
    for (key, expected) in [
        ("total_assessable_income", "85500.00"),
        ("standard_deduction", "700.00"),
        ("total_deductions", "1200.00"),
        ("taxable_income", "84300.00"),
        ("basic_income_tax", "15810.00"),
        ("low_income_tax_offset_applied", "0.00"),
        ("medicare_levy", "1686.00"),
        ("medicare_levy_surcharge", "0.00"),
        ("total_before_credits", "17496.00"),
        ("tax_withheld", "16000.00"),
        ("refund", "0.00"),
        ("amount_payable", "1496.00"),
    ] {
        assert_eq!(a[key], expected, "{key}");
    }
    let keys: Vec<&String> = a.as_object().unwrap().keys().collect();
    let working: Vec<&String> = out["working"].as_object().unwrap().keys().collect();
    assert_eq!(keys, working);
    assert_eq!(
        keys[..4],
        [
            "total_assessable_income",
            "standard_deduction",
            "total_deductions",
            "taxable_income"
        ]
    );
    // The parts run on the taxable income worked out, as if it were given.
    let given = api::evaluate(COMMAND, &input("2026-27", "84300", json!({}))).unwrap();
    assert_eq!(out["components"], given["components"]);
    let sources = out["sources"].as_array().unwrap();
    for section in [
        "19970038/4-15",
        "19970038/25-130",
        "C2026A00049",
        "19530001/Sch1-18-15",
    ] {
        assert!(
            sources
                .iter()
                .any(|s| s.as_str().unwrap().contains(section)),
            "{section}"
        );
    }
}

/// s 25-130(2): the lesser of $1,000 and assessable labour income, reduced,
/// but not below zero, by the work-related deductions; other deductions do
/// not reduce it.
#[test]
fn the_standard_deduction_is_limited_by_labour_income_and_work_deductions() {
    for (labour, other_income, work, other, standard, taxable) in [
        ("85000", "0", "0", "0", "1000.00", "84000.00"),
        ("85000", "0", "1000", "0", "0.00", "84000.00"),
        ("85000", "0", "1500", "0", "0.00", "83500.00"),
        ("85000", "0", "0", "5000", "1000.00", "79000.00"),
        ("600", "30000", "0", "0", "600.00", "30000.00"),
    ] {
        let income = json!({"assessable_labour_income": labour,
            "other_assessable_income": other_income,
            "work_related_deductions": work, "other_deductions": other});
        let out = api::evaluate(COMMAND, &from_income("2026-27", taxable, income)).unwrap();
        assert_eq!(
            out["amounts"]["standard_deduction"], standard,
            "{labour} {work}"
        );
        assert_eq!(out["amounts"]["taxable_income"], taxable, "{labour} {work}");
    }
}

/// Before 2026-27 there is no standard deduction (Act No. 49 of 2026 Sch 4
/// item 17(1)). $60,000 salary and $300 of work expenses in 2025-26 give
/// $59,700: tax 16% of $26,800 plus 30% of $14,700, $8,698; the low income tax
/// offset $325 - 1.5% of $14,700, $104.50; the levy $1,194; a total of
/// $9,787.50, so $10,000 withheld gives a $212.50 refund. A foreign resident
/// is not resident at any time in the year (s 25-130(1)(b)), so has none either.
#[test]
fn no_standard_deduction_before_2026_27_or_for_a_foreign_resident() {
    let income = json!({"assessable_labour_income": "60000",
        "work_related_deductions": "300", "tax_withheld": "10000"});
    let out = api::evaluate(COMMAND, &from_income("2025-26", "59700", income)).unwrap();
    let a = &out["amounts"];
    for (key, expected) in [
        ("standard_deduction", "0.00"),
        ("taxable_income", "59700.00"),
        ("basic_income_tax", "8698.00"),
        ("low_income_tax_offset_applied", "104.50"),
        ("medicare_levy", "1194.00"),
        ("total_before_credits", "9787.50"),
        ("refund", "212.50"),
        ("amount_payable", "0.00"),
    ] {
        assert_eq!(a[key], expected, "{key}");
    }
    let foreign = json!({"year": "2026-27", "scope_confirmed": true,
        "residency": "foreign_resident", "assessable_labour_income": "60000"});
    let out = api::evaluate(COMMAND, &foreign).unwrap();
    assert_eq!(out["amounts"]["standard_deduction"], "0.00");
    assert_eq!(out["amounts"]["taxable_income"], "60000.00");
}

/// s 4-15(1) step 3: deductions that equal or exceed assessable income leave
/// no taxable income. $500 of salary gives a $500 standard deduction, and
/// $2,000 of gifts leaves $2,500 of deductions against $500.
#[test]
fn deductions_at_or_above_income_leave_no_taxable_income() {
    let income = json!({"assessable_labour_income": "500", "other_deductions": "2000",
        "tax_withheld": "0"});
    let out = api::evaluate(COMMAND, &from_income("2026-27", "0", income)).unwrap();
    let a = &out["amounts"];
    assert_eq!(a["standard_deduction"], "500.00");
    assert_eq!(a["total_deductions"], "2500.00");
    assert_eq!(a["taxable_income"], "0.00");
    assert_eq!(a["total_before_credits"], "0.00");
    assert_eq!(
        (&a["refund"], &a["amount_payable"]),
        (&json!("0.00"), &json!("0.00"))
    );
}

#[test]
fn tax_withheld_also_compares_with_an_established_taxable_income() {
    let out = api::evaluate(
        COMMAND,
        &input("2025-26", "60000", json!({"tax_withheld": "10000.50"})),
    )
    .unwrap();
    // $8,788 tax less a $100 offset plus a $1,200 levy is $9,888.
    assert_eq!(out["amounts"]["total_before_credits"], "9888.00");
    assert_eq!(out["amounts"]["refund"], "112.50");
    assert!(out["amounts"].get("taxable_income").is_none());
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn income_inputs_that_conflict_or_are_malformed_are_refused() {
    let salary = |extra: Value| {
        let mut income = json!({"assessable_labour_income": "85000"});
        for (k, v) in extra.as_object().unwrap() {
            income[k] = v.clone();
        }
        from_income("2026-27", "85000", income)
    };
    let mut both = salary(json!({}));
    both["taxable_income"] = json!("85000");
    let r = refusal(both);
    assert_eq!(r.code, "input.field_unknown");
    assert!(
        r.message
            .starts_with("assessable_labour_income is not an input"),
        "{}",
        r.message
    );
    let mut alone = input("2026-27", "85000", json!({"other_deductions": "200"}));
    alone.as_object_mut().unwrap().remove("taxable_income");
    let r = refusal(alone.clone());
    assert_eq!(
        (r.code, r.message.as_str()),
        (
            "input.missing_field",
            "assessable_labour_income is required with other_deductions"
        )
    );
    alone.as_object_mut().unwrap().remove("other_deductions");
    let r = refusal(alone);
    assert_eq!(
        (r.code, r.message.as_str()),
        (
            "input.missing_field",
            "taxable_income or assessable_labour_income is required"
        )
    );
    for (extra, code) in [
        (
            json!({"assessable_labour_income": "85000.50"}),
            "input.amount_not_whole_dollars",
        ),
        (
            json!({"work_related_deductions": "-1"}),
            "input.amount_invalid",
        ),
        (
            json!({"other_assessable_income": 500}),
            "input.amount_invalid",
        ),
        (json!({"tax_withheld": "1.234"}), "input.amount_invalid"),
        (json!({"tax_withheld": "ten"}), "input.decimal_unreadable"),
    ] {
        assert_eq!(refusal(salary(extra.clone())).code, code, "{extra}");
    }
}

/// A fortnightly pay of $3,269.23 on scale 2, as `payg-withholding` takes it.
fn fortnightly(scale: i64) -> Value {
    json!({"earnings": "3269.23", "pay_period": "fortnightly", "scale": scale})
}

/// The tax withheld from one employer's regular pays, worked by hand from
/// Schedule 1 for payments from 1 July 2026 (scale 2: a = 0.3200 and
/// b = 181.7319 below $2,596 a week) and Schedule 5 Method A, read on
/// 16 November 2026, and credited under TAA 1953 Sch 1 s 18-15(1). The salary
/// is that of `salary_works_out_taxable_income_with_the_2026_27_standard_deduction`,
/// whose total before credits is $17,496. Weekly earnings are
/// floor($3,269.23 / 2) + 0.99 = $1,634.99, so $341 a week (0.32 x 1,634.99,
/// less 181.7319, is 341.4649, to the dollar) and $682 a fortnight; 26 pays
/// withhold $17,732, a refund of $236.
#[test]
fn the_tax_withheld_is_worked_out_from_one_employers_regular_pay() {
    let income = json!({"assessable_labour_income": "85000", "other_assessable_income": "500",
        "work_related_deductions": "300", "other_deductions": "200",
        "payg-withholding": fortnightly(2), "pays_in_year": 26});
    let out = api::evaluate(COMMAND, &from_income("2026-27", "84300", income)).unwrap();
    let a = &out["amounts"];
    for (key, expected) in [
        ("total_before_credits", "17496.00"),
        ("withholding_per_pay", "682.00"),
        ("tax_withheld", "17732.00"),
        ("refund", "236.00"),
        ("amount_payable", "0.00"),
    ] {
        assert_eq!(a[key], expected, "{key}");
    }
    let keys: Vec<&String> = a.as_object().unwrap().keys().collect();
    let working: Vec<&String> = out["working"].as_object().unwrap().keys().collect();
    assert_eq!(keys, working);
    assert_eq!(
        keys[keys.len() - 4..],
        [
            "withholding_per_pay",
            "tax_withheld",
            "refund",
            "amount_payable"
        ]
    );
    assert!(
        out["working"]["tax_withheld"]
            .as_str()
            .unwrap()
            .starts_with("pays_in_year x withholding_per_pay: "),
    );
    // The pay's part keeps its own result, as when called alone.
    let mut alone = fortnightly(2);
    alone["year"] = json!("2026-27");
    alone["scope_confirmed"] = json!(true);
    let pay = api::evaluate("payg-withholding", &alone).unwrap();
    assert_eq!(out["components"]["payg-withholding"], pay);
    let sources = out["sources"].as_array().unwrap();
    assert!(
        sources
            .iter()
            .any(|s| s.as_str().unwrap().contains("19530001/Sch1-12-35"))
    );
}

/// A $5,000 bonus paid with one of the 26 pays, by Schedule 5 Method A: $192
/// a pay (floor($5,000 / 26)) lifts a fortnight's earnings to $3,461, whose
/// weekly $1,730.99 withholds $372 (0.32 x 1,730.99 - 181.7319 = 372.1849),
/// $744 a fortnight; ($744 - $682) x 26 = $1,612, under the 47% limit of
/// $2,350. The year withholds $17,732 + $1,612 = $19,344. The bonus raises
/// labour income to $90,000 and taxable income to $89,300: tax is $4,020 plus
/// 30% of $44,300, $17,310, and the levy $1,786, a total of $19,096 and a
/// refund of $248.
#[test]
fn a_bonus_paid_with_a_regular_pay_adds_method_a_withholding() {
    let income = json!({"assessable_labour_income": "90000", "other_assessable_income": "500",
        "work_related_deductions": "300", "other_deductions": "200",
        "payg-withholding": fortnightly(2), "pays_in_year": 26,
        "schedule-5-method-a": {"additional_payment": "5000", "pay_periods": 26}});
    let out = api::evaluate(COMMAND, &from_income("2026-27", "89300", income)).unwrap();
    let a = &out["amounts"];
    for (key, expected) in [
        ("total_before_credits", "19096.00"),
        ("withholding_per_pay", "682.00"),
        ("additional_payment_withholding", "1612.00"),
        ("tax_withheld", "19344.00"),
        ("refund", "248.00"),
    ] {
        assert_eq!(a[key], expected, "{key}");
    }
    // Method A takes the regular pay's earnings, period and scale.
    let method_a = json!({"earnings": "3269.23", "additional_payment": "5000",
        "pay_periods": 26, "pay_period": "fortnightly", "scale": 2, "study_loan": false,
        "year": "2026-27", "scope_confirmed": true});
    let alone = api::evaluate("schedule-5-method-a", &method_a).unwrap();
    assert_eq!(out["components"]["schedule-5-method-a"], alone);
}

/// A foreign resident on scale 3 (30% a week to $2,596, less 30 cents):
/// $1,634.99 withholds $490 a week (490.197 to the dollar), $980 a fortnight
/// and $25,480 over 26 pays, against basic tax of 30% of $85,000, $25,500.
#[test]
fn a_foreign_resident_on_scale_3_has_the_tax_withheld_worked_out() {
    let mut facts = foreign(
        "2026-27",
        "85000",
        json!({"payg-withholding": fortnightly(3), "pays_in_year": 26}),
    );
    facts.as_object_mut().unwrap().remove("taxable_income");
    facts["assessable_labour_income"] = json!("85000");
    let a = &api::evaluate(COMMAND, &facts).unwrap()["amounts"];
    assert_eq!(a["basic_income_tax"], "25500.00");
    assert_eq!(a["tax_withheld"], "25480.00");
    assert_eq!(a["amount_payable"], "20.00");
}

/// A study loan or a senior's pay is the withholding its own command gives,
/// times the pays: the estimate adds no rate of its own.
#[test]
fn a_study_loan_or_seniors_pay_is_its_own_commands_withholding_times_the_pays() {
    let loan = json!({"repayment_income": "84300"});
    let senior = json!({"earnings": "5000", "pay_period": "monthly", "status": "single",
        "medicare_levy_exemption": "none"});
    for (command, part, pays) in [
        ("study-loan-withholding", fortnightly(2), 27),
        ("seniors-pensioners-withholding", senior, 12),
    ] {
        let facts = input(
            "2026-27",
            "84300",
            json!({command: part, "pays_in_year": pays, "study-loan-repayment": loan}),
        );
        let out = api::evaluate(COMMAND, &facts).unwrap();
        let mut alone = part.clone();
        alone["year"] = json!("2026-27");
        alone["scope_confirmed"] = json!(true);
        let pay = api::evaluate(command, &alone).unwrap();
        let per_pay = cents(&pay["amounts"]["withholding"]);
        assert!(per_pay > 0, "{command}");
        assert_eq!(
            cents(&out["amounts"]["tax_withheld"]),
            per_pay * pays,
            "{command}"
        );
        assert_eq!(out["components"][command], pay);
    }
}

/// At most 53 weekly, 27 fortnightly, 12 monthly or 4 quarterly pays fall in
/// an income year (Schedule 1, 'When there are 53 pays in a financial year'
/// and 'When there are 27 pays in a financial year').
#[test]
fn pays_in_year_is_limited_by_the_pay_period() {
    for (period, most) in [
        ("weekly", 53),
        ("fortnightly", 27),
        ("monthly", 12),
        ("quarterly", 4),
    ] {
        let pay = json!({"earnings": "1000", "pay_period": period, "scale": 2});
        let facts = |pays: Value| {
            input(
                "2026-27",
                "50000",
                json!({"payg-withholding": pay, "pays_in_year": pays}),
            )
        };
        assert!(
            api::evaluate(COMMAND, &facts(json!(most))).is_ok(),
            "{period}"
        );
        assert!(api::evaluate(COMMAND, &facts(json!(1))).is_ok(), "{period}");
        for pays in [
            json!(most + 1),
            json!(0),
            json!("26"),
            json!(1.5),
            json!(true),
        ] {
            let r = refusal(facts(pays.clone()));
            assert_eq!(r.code, "input.pay_periods_invalid", "{period} {pays}");
            assert_eq!(
                r.message,
                format!("pays_in_year must be an integer from 1 to {most} for {period} pays.")
            );
        }
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn withholding_inputs_that_conflict_or_are_missing_are_refused() {
    let pay = || json!({"payg-withholding": fortnightly(2), "pays_in_year": 26});
    let with = |extra: Value| {
        let mut facts = input("2026-27", "84300", pay());
        for (k, v) in extra.as_object().unwrap() {
            facts[k] = v.clone();
        }
        facts
    };
    let without = |key: &str| {
        let mut facts = with(json!({}));
        facts.as_object_mut().unwrap().remove(key);
        facts
    };
    let loan = json!({"repayment_income": "84300"});
    let senior = json!({"earnings": "2000", "pay_period": "monthly", "status": "single",
        "medicare_levy_exemption": "none"});
    let bonus = json!({"additional_payment": "5000", "pay_periods": 26});
    for (facts, code, message) in [
        (
            with(json!({"tax_withheld": "17000"})),
            "input.field_unknown",
            "payg-withholding is not an input of personal-tax-estimate beside tax_withheld: give tax_withheld, or a regular pay to work it out",
        ),
        (
            with(json!({"study-loan-withholding": fortnightly(2), "study-loan-repayment": loan})),
            "input.field_unknown",
            "study-loan-withholding is not an input of personal-tax-estimate beside payg-withholding: give the one regular pay",
        ),
        (
            without("payg-withholding"),
            "input.missing_field",
            "payg-withholding, study-loan-withholding or seniors-pensioners-withholding is required with pays_in_year",
        ),
        (
            input("2026-27", "84300", json!({"schedule-5-method-a": bonus})),
            "input.missing_field",
            "payg-withholding, study-loan-withholding or seniors-pensioners-withholding is required with schedule-5-method-a",
        ),
        (
            without("pays_in_year"),
            "input.missing_field",
            "pays_in_year is required with payg-withholding",
        ),
        (
            input(
                "2026-27",
                "84300",
                json!({"study-loan-withholding": fortnightly(2), "pays_in_year": 26}),
            ),
            "input.missing_field",
            "study-loan-repayment is required with study-loan-withholding: the withholding includes a study and training support loan component",
        ),
        (
            input(
                "2026-27",
                "84300",
                json!({"seniors-pensioners-withholding": senior, "pays_in_year": 12,
                    "schedule-5-method-a": {"additional_payment": "5000", "pay_periods": 12,
                        "status": "single"}}),
            ),
            "input.field_unknown",
            "status is not an input of schedule-5-method-a within personal-tax-estimate: it comes from the regular pay's part",
        ),
        (
            with(json!({"schedule-5-method-a": {"additional_payment": "5000",
                "pay_periods": 26, "scale": 2}})),
            "input.field_unknown",
            "scale is not an input of schedule-5-method-a within personal-tax-estimate: it comes from the regular pay's part",
        ),
        (
            with(json!({"payg-withholding": fortnightly(3)})),
            "estimate.scale_mismatch",
            "payg-withholding scale 3 is for a foreign resident payee, and residency is full_year_resident",
        ),
        (
            foreign(
                "2026-27",
                "85000",
                json!({"payg-withholding": fortnightly(2), "pays_in_year": 26}),
            ),
            "estimate.scale_mismatch",
            "payg-withholding scale 2 is for an Australian resident payee, and residency is foreign_resident",
        ),
        (
            foreign(
                "2026-27",
                "85000",
                json!({"seniors-pensioners-withholding": senior, "pays_in_year": 12}),
            ),
            "estimate.residency_unsupported",
            "seniors-pensioners-withholding is not composed for a foreign resident: Schedule 9 is for payees who declare that they are Australian residents for tax purposes",
        ),
        (
            with(json!({"payg-withholding": {"earnings": "3269.23",
                "pay_period": "daily", "scale": 2}})),
            "input.pay_period_invalid",
            "payg-withholding: pay_period must be weekly, fortnightly, monthly or quarterly.",
        ),
    ] {
        let r = refusal(facts);
        assert_eq!((r.code, r.message.as_str()), (code, message));
    }
    // Scale 4 is a foreign resident's with foreign_resident true.
    let no_tfn = json!({"earnings": "3269.23", "pay_period": "fortnightly", "scale": 4,
        "foreign_resident": true});
    let r = refusal(with(json!({"payg-withholding": no_tfn.clone()})));
    assert_eq!(r.code, "estimate.scale_mismatch");
    let matching = foreign(
        "2026-27",
        "85000",
        json!({"payg-withholding": no_tfn, "pays_in_year": 26}),
    );
    assert!(api::evaluate(COMMAND, &matching).is_ok());
    let study = foreign(
        "2026-27",
        "85000",
        json!({"study-loan-withholding": fortnightly(3), "pays_in_year": 26}),
    );
    assert_eq!(refusal(study).code, "estimate.residency_unsupported");
}

/// One pay stands for the year's pays only when the year's Schedule 8
/// coefficients applied from 1 July: 2025-26's changed on 24 September 2025,
/// so a study loan pay in 2025-26 is refused rather than multiplied out.
#[test]
fn a_study_loan_pay_in_a_year_whose_schedule_8_changed_is_refused() {
    let loan = json!({"repayment_income": "84300"});
    let senior = json!({"earnings": "5000", "pay_period": "monthly", "status": "single",
        "medicare_levy_exemption": "none", "study_loan": true, "pay_date": "2025-10-15"});
    let mut study = fortnightly(2);
    study["pay_date"] = json!("2025-10-15");
    for (command, part, pays) in [
        ("study-loan-withholding", study.clone(), 26),
        ("study-loan-withholding", study, 1),
        ("seniors-pensioners-withholding", senior, 12),
    ] {
        let facts = input(
            "2025-26",
            "84300",
            json!({command: part, "pays_in_year": pays, "study-loan-repayment": loan}),
        );
        let r = refusal(facts);
        assert_eq!(r.code, "period.unsupported", "{command}");
        assert_eq!(
            r.message,
            format!(
                "{command} with a study loan does not give the tax withheld for 2025-26: its Schedule 8 coefficients changed on 2025-09-24, and this estimate takes no year whose coefficients changed after 1 July; give tax_withheld"
            )
        );
    }
}

/// Schedule 1's additional amount for 53 weekly or 27 fortnightly pays is
/// asked for only in such a year, so it needs that many pays.
#[test]
fn the_extra_pay_amount_needs_a_year_of_53_or_27_pays() {
    for (period, most) in [("weekly", 53), ("fortnightly", 27)] {
        let pay = json!({"earnings": "2000", "pay_period": period, "scale": 2,
            "extra_pay_withholding": true});
        let facts = |pays: i64| {
            input(
                "2026-27",
                "100000",
                json!({"payg-withholding": pay, "pays_in_year": pays}),
            )
        };
        let r = refusal(facts(most - 1));
        assert_eq!(r.code, "input.pay_periods_invalid", "{period}");
        assert_eq!(
            r.message,
            format!(
                "pays_in_year must be {most} with extra_pay_withholding, the additional amount for a year of {most} {period} pays."
            )
        );
        let out = api::evaluate(COMMAND, &facts(most)).unwrap();
        let per_pay = cents(&out["amounts"]["withholding_per_pay"]);
        assert_eq!(cents(&out["amounts"]["tax_withheld"]), per_pay * most);
    }
}

/// Method A here takes none of the regular pay's declared tax offsets,
/// Medicare levy adjustment or extra pay amount, so its steps 2 and 5 would
/// not use the regular pay's amounts: a bonus beside any of them is refused,
/// and one declared false is not a declaration.
#[test]
fn a_bonus_beside_a_declared_adjustment_is_refused() {
    let bonus = json!({"additional_payment": "5000", "pay_periods": 26});
    let with = |key: &str, value: Value, pays: i64| {
        let mut pay = fortnightly(2);
        pay[key] = value;
        input(
            "2026-27",
            "84300",
            json!({"payg-withholding": pay, "pays_in_year": pays,
                "schedule-5-method-a": bonus}),
        )
    };
    for (key, value, pays) in [
        ("tax_offsets", json!("1445"), 26),
        ("medicare_adjustment_children", json!(1), 26),
        ("extra_pay_withholding", json!(true), 27),
    ] {
        let r = refusal(with(key, value, pays));
        assert_eq!(r.code, "input.field_unknown", "{key}");
        assert_eq!(
            r.message,
            format!(
                "schedule-5-method-a is not an input of personal-tax-estimate beside payg-withholding with {key}: Method A here works the bonus out without the tax offsets, Medicare levy adjustment and extra pay amount a payee declares"
            )
        );
    }
    assert!(api::evaluate(COMMAND, &with("extra_pay_withholding", json!(false), 26)).is_ok());
    // false is no amount or count: the pay's own part refuses it.
    for key in ["tax_offsets", "medicare_adjustment_children"] {
        let r = refusal(with(key, json!(false), 26));
        assert!(
            r.message.starts_with("payg-withholding: "),
            "{key}: {}",
            r.message
        );
    }
}

/// R3511: a senior or pensioner paid under Schedule 9 composes cleanly with
/// Schedule 5 Method A for a bonus (both without and with a study loan).
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn a_senior_bonus_composes_with_schedule_9_in_personal_tax_estimate() {
    let senior = json!({
        "earnings": "4000", "pay_period": "monthly",
        "status": "single", "medicare_levy_exemption": "none",
    });
    let bonus = json!({"additional_payment": "6000", "pay_periods": 12});
    let out = api::evaluate(
        COMMAND,
        &input(
            "2026-27",
            "54000",
            json!({
                "seniors-pensioners-withholding": senior,
                "pays_in_year": 12,
                "schedule-5-method-a": bonus,
            }),
        ),
    )
    .unwrap();
    let alone = api::evaluate(
        "schedule-5-method-a",
        &json!({
            "earnings": "4000", "additional_payment": "6000",
            "pay_periods": 12, "pay_period": "monthly",
            "status": "single", "medicare_levy_exemption": "none",
            "schedule_9_declaration_confirmed": true,
            "study_loan": false, "year": "2026-27", "scope_confirmed": true,
        }),
    )
    .unwrap();
    assert_eq!(out["components"]["schedule-5-method-a"], alone);
    let per_pay = cents(&out["amounts"]["withholding_per_pay"]);
    let extra = cents(&out["amounts"]["additional_payment_withholding"]);
    assert_eq!(cents(&out["amounts"]["tax_withheld"]), per_pay * 12 + extra);

    // With a study loan declared on seniors-pensioners-withholding:
    let senior_loan = json!({
        "earnings": "6000", "pay_period": "monthly",
        "status": "couple", "medicare_levy_exemption": "half",
        "study_loan": true,
    });
    let out_loan = api::evaluate(
        COMMAND,
        &input(
            "2026-27",
            "78000",
            json!({
                "seniors-pensioners-withholding": senior_loan,
                "pays_in_year": 12,
                "schedule-5-method-a": bonus,
                "study-loan-repayment": {"repayment_income": "78000"},
            }),
        ),
    )
    .unwrap();
    assert_eq!(
        out_loan["components"]["schedule-5-method-a"]["rates"]["study_loan"],
        "true"
    );
    assert_eq!(
        out_loan["components"]["schedule-5-method-a"]["rates"]["table"],
        "schedule_9"
    );
}

/// R3511: Medicare levy SAPTO concession requires an actual final SAPTO amount
/// of at least $1 (not merely passing the s 160AAAA joint income test).
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn medicare_levy_sapto_concession_requires_actual_offset_of_at_least_one_dollar() {
    // Couple (2025-26): taxpayer $50,000, spouse $0. Half of $50,000 is $25,000
    // (< $43,810 cut-out), so the taxpayer passes the s 160AAAA joint income
    // test, yet own offset is $0.00 ($50,000 > $43,810). Without a transfer,
    // Medicare levy must NOT apply the SAPTO family threshold ($50,000 exceeds
    // the standard family lower threshold, so Medicare levy is non-zero).
    let no_transfer = api::evaluate(
        COMMAND,
        &input(
            "2025-26",
            "50000",
            json!({
                "seniors-pensioners-tax-offset": {
                    "rebate_income": "50000",
                    "status": "couple",
                    "spouse_rebate_income": "0",
                },
                "medicare-levy": {
                    "section_9a_adjustment_applies": false,
                    "spouse_taxable_income": "0",
                    "spouse_sapto_entitled": false,
                },
                "medicare-levy-surcharge": {
                    "reportable_fringe_benefits": "0",
                    "income_for_surcharge_purposes": "50000",
                    "spouse_income_for_surcharge_purposes": "0",
                    "days_without_cover": 0,
                },
            }),
        ),
    )
    .unwrap();
    assert_eq!(
        no_transfer["components"]["seniors-pensioners-tax-offset"]["amounts"]["seniors_pensioners_tax_offset"],
        "0.00"
    );
    assert_eq!(
        no_transfer["components"]["medicare-levy"]["rates"]["family_income_threshold"],
        "47238"
    );
    assert_ne!(no_transfer["amounts"]["medicare_levy"], "0.00");

    // Same couple with a valid spouse transfer (spouse_sapto_eligible: true):
    // unused $1,602 transfers, raising final SAPTO above $1 ($1,834.00). Now
    // the Medicare levy SAPTO family threshold applies and Medicare levy is $0.00.
    let with_transfer = api::evaluate(
        COMMAND,
        &input(
            "2025-26",
            "50000",
            json!({
                "seniors-pensioners-tax-offset": {
                    "rebate_income": "50000",
                    "status": "couple",
                    "spouse_rebate_income": "0",
                    "spouse_taxable_income": "0",
                    "spouse_sapto_eligible": true,
                },
                "medicare-levy": {
                    "section_9a_adjustment_applies": false,
                    "spouse_taxable_income": "0",
                    "spouse_sapto_entitled": true,
                },
                "medicare-levy-surcharge": {
                    "reportable_fringe_benefits": "0",
                    "income_for_surcharge_purposes": "50000",
                    "spouse_income_for_surcharge_purposes": "0",
                    "days_without_cover": 0,
                },
            }),
        ),
    )
    .unwrap();
    assert_eq!(
        with_transfer["components"]["seniors-pensioners-tax-offset"]["amounts"]["seniors_pensioners_tax_offset"],
        "1834.00"
    );
    assert_eq!(
        with_transfer["components"]["medicare-levy"]["rates"]["family_income_threshold"],
        "61623"
    );
    assert_eq!(with_transfer["amounts"]["medicare_levy"], "0.00");

    // Exact $0 vs $1 SAPTO boundary (single 2025-26: cut-out $52,759 -> $0.00; $52,758 -> $1.00).
    let at_zero = api::evaluate(
        COMMAND,
        &input(
            "2025-26",
            "52759",
            json!({"seniors-pensioners-tax-offset": {"rebate_income": "52759", "status": "single"}}),
        ),
    )
    .unwrap();
    assert_eq!(
        at_zero["components"]["seniors-pensioners-tax-offset"]["amounts"]["seniors_pensioners_tax_offset"],
        "0.00"
    );
    assert_eq!(
        at_zero["components"]["medicare-levy"]["rates"]["threshold_amount"],
        "28011"
    );

    let at_one = api::evaluate(
        COMMAND,
        &input(
            "2025-26",
            "52758",
            json!({"seniors-pensioners-tax-offset": {"rebate_income": "52758", "status": "single"}}),
        ),
    )
    .unwrap();
    assert_eq!(
        at_one["components"]["seniors-pensioners-tax-offset"]["amounts"]["seniors_pensioners_tax_offset"],
        "1.00"
    );
    assert_eq!(
        at_one["components"]["medicare-levy"]["rates"]["threshold_amount"],
        "44268"
    );
}

/// Fabricated: $20,000 of a rebatable benefit gives a $2,100 beneficiary tax
/// offset (15% of the amount over $6,000), applied after SAPTO and before the
/// low income tax offset (ITAA 1997 s 63-10(1) items 15 and 20). On $40,000 in
/// 2025-26: $3,488 tax less $2,100 and LITO's $575 leaves $813, plus an $800
/// levy. On $20,000 the offset takes all $288 of the tax and LITO none.
#[test]
fn the_beneficiary_tax_offset_applies_before_lito_and_not_below_nil() {
    let bto = json!({"beneficiary-tax-offset": {"rebatable_benefit": "20000"}});
    let a = amounts("2025-26", "40000", bto.clone());
    let keys: Vec<&str> = a
        .as_object()
        .expect("estimate amounts")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys[..5],
        [
            "basic_income_tax",
            "seniors_pensioners_tax_offset_applied",
            "beneficiary_tax_offset_applied",
            "low_income_tax_offset_applied",
            "income_tax_after_offsets",
        ]
    );
    assert_eq!(a["basic_income_tax"], "3488.00");
    assert_eq!(a["beneficiary_tax_offset_applied"], "2100.00");
    assert_eq!(a["low_income_tax_offset_applied"], "575.00");
    assert_eq!(a["income_tax_after_offsets"], "813.00");
    assert_eq!(a["total_before_credits"], "1613.00");

    let a = amounts("2025-26", "20000", bto);
    assert_eq!(a["beneficiary_tax_offset_applied"], "288.00");
    assert_eq!(a["low_income_tax_offset_applied"], "0.00");
    assert_eq!(a["income_tax_after_offsets"], "0.00");
}

/// Fabricated: a parent on a disability support pension with $4,282 of
/// adjusted taxable income gives a 2025-26 invalid carer tax offset of $3,396
/// less $1,000 (s 61-45), applied after LITO (item 20) up to the tax left: on
/// $30,000, $1,888 tax less LITO's $700 leaves $1,188 for it.
#[test]
fn the_invalid_carer_tax_offset_applies_after_lito_and_not_below_nil() {
    let carer = json!({"dependant": "other", "adjusted_taxable_income": "30000",
        "dependant_adjusted_taxable_income": "4282"});
    let result = api::evaluate(
        COMMAND,
        &input(
            "2025-26",
            "30000",
            json!({"invalid-carer-tax-offset": carer}),
        ),
    )
    .expect("estimate with a parent as dependant");
    let a = &result["amounts"];
    assert_eq!(
        result["components"]["invalid-carer-tax-offset"]["amounts"]["invalid_carer_tax_offset"],
        "2396.00"
    );
    assert_eq!(a["low_income_tax_offset_applied"], "700.00");
    assert_eq!(a["invalid_carer_tax_offset_applied"], "1188.00");
    assert_eq!(a["income_tax_after_offsets"], "0.00");
    assert!(
        result["scope"]
            .as_str()
            .is_some_and(|s| s.contains("s 160AAA(4)"))
    );
}

/// Both offsets on $60,000 in 2025-26: $8,788 tax less $2,100, LITO's $100
/// and $2,396 leaves $4,192; the working names each.
#[test]
fn both_offsets_reduce_income_tax_and_are_named_in_the_working() {
    let extra = json!({
        "beneficiary-tax-offset": {"rebatable_benefit": "20000"},
        "invalid-carer-tax-offset": {"dependant": "other", "adjusted_taxable_income": "80000",
            "dependant_adjusted_taxable_income": "4282"},
    });
    let result = api::evaluate(COMMAND, &input("2025-26", "60000", extra))
        .expect("estimate with both offsets");
    let (a, w) = (&result["amounts"], &result["working"]);
    assert_eq!(a["low_income_tax_offset_applied"], "100.00");
    assert_eq!(a["invalid_carer_tax_offset_applied"], "2396.00");
    assert_eq!(a["income_tax_after_offsets"], "4192.00");
    assert_eq!(
        w["income_tax_after_offsets"],
        "basic_income_tax - seniors_pensioners_tax_offset_applied - beneficiary_tax_offset_applied - low_income_tax_offset_applied - invalid_carer_tax_offset_applied"
    );
    assert!(
        w["low_income_tax_offset_applied"]
            .as_str()
            .expect("LITO working")
            .ends_with("seniors_pensioners_tax_offset_applied - beneficiary_tax_offset_applied (ITAA 1997 s 63-10(1) item 20)")
    );
}

/// The beneficiary tax offset beside SAPTO (ITAA 1936 s 160AAA(4)), a year an
/// offset's worksheet refuses, and an input the part does not take.
#[test]
fn optional_offsets_are_refused_where_their_worksheets_or_the_law_refuse_them() {
    let bto = json!({"rebatable_benefit": "20000"});
    let sapto = json!({"rebate_income": "39000", "status": "single"});
    let both = json!({"beneficiary-tax-offset": bto, "seniors-pensioners-tax-offset": sapto});
    assert_eq!(
        refusal(input("2025-26", "39000", both)).code,
        "estimate.offsets_exclusive"
    );

    let r = refusal(foreign(
        "2027-28",
        "60000",
        json!({"beneficiary-tax-offset": bto}),
    ));
    assert_eq!(r.code, "period.unsupported");
    assert!(
        r.message
            .starts_with("beneficiary-tax-offset: Unsupported period")
    );

    let carer = json!({"dependant": "other", "adjusted_taxable_income": "30000",
        "dependant_adjusted_taxable_income": "0"});
    let r = refusal(input(
        "2026-27",
        "30000",
        json!({"invalid-carer-tax-offset": carer}),
    ));
    assert_eq!(r.code, "invalid_carer_tax_offset.rate_unpublished");
    assert!(r.message.starts_with("invalid-carer-tax-offset: "));

    let repeated = json!({"beneficiary-tax-offset": {"rebatable_benefit": "1", "year": "2025-26"}});
    assert_eq!(
        refusal(input("2025-26", "30000", repeated)).code,
        "input.field_unknown"
    );
}

/// Fabricated, 2025-26: a full year in Zone A gives the $338 fixed amount
/// (ITAA 1936 s 79A(2)(b)), applied after LITO (ITAA 1997 s 63-10(1) item 20):
/// on $40,000, $3,488 tax less LITO's $575 and $338 leaves $2,575. A special
/// area's $1,173 on $25,000 takes only the $388 that $1,088 tax less LITO's
/// $700 leaves.
#[test]
fn the_zone_tax_offset_applies_after_lito_and_not_below_nil() {
    let zone = |area: &str| json!({"zone-tax-offset": {"area": area, "days": 365}});
    let result = api::evaluate(COMMAND, &input("2025-26", "40000", zone("zone_a")))
        .expect("estimate with the zone offset");
    let (a, w) = (&result["amounts"], &result["working"]);
    let keys: Vec<&str> = a
        .as_object()
        .expect("estimate amounts")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys[2..5],
        [
            "low_income_tax_offset_applied",
            "zone_tax_offset_applied",
            "income_tax_after_offsets"
        ]
    );
    assert_eq!(a["low_income_tax_offset_applied"], "575.00");
    assert_eq!(a["zone_tax_offset_applied"], "338.00");
    assert_eq!(a["income_tax_after_offsets"], "2575.00");
    assert_eq!(
        w["income_tax_after_offsets"],
        "basic_income_tax - seniors_pensioners_tax_offset_applied - low_income_tax_offset_applied - zone_tax_offset_applied"
    );
    let scope = result["scope"].as_str().expect("scope");
    assert!(scope.ends_with("never below nil.") && scope.contains("ss 79A and 79B"));
    assert!(!scope.contains("s 160AAA(4)"));

    let a = amounts("2025-26", "25000", zone("special_area"));
    assert_eq!(a["zone_tax_offset_applied"], "388.00");
    assert_eq!(a["income_tax_after_offsets"], "0.00");
}

/// Fabricated, 2025-26: the $2,396 invalid carer tax offset (dependant's
/// adjusted taxable income $4,282) is the full relevant rebate amount here
/// (ITAA 1936 s 79A(4)). A special area gives $1,173 + $1,198 = $2,371
/// and Zone A $338 + $1,198 = $1,536. On $30,000 the invalid carer offset takes
/// the $1,188 LITO leaves and the zone offset none; on $60,000, $8,788 tax less
/// LITO's $100, $2,396 and $1,536 leaves $4,756.
#[test]
fn the_zone_tax_offset_counts_the_invalid_carer_offset_and_follows_it() {
    let extra = |area: &str, income: &str| {
        json!({
            "invalid-carer-tax-offset": {"dependant": "other", "adjusted_taxable_income": income,
                "dependant_adjusted_taxable_income": "4282"},
            "zone-tax-offset": {"area": area, "days": 365},
        })
    };
    let result = api::evaluate(
        COMMAND,
        &input("2025-26", "30000", extra("special_area", "30000")),
    )
    .expect("estimate with both offsets");
    let zone = &result["components"]["zone-tax-offset"]["amounts"];
    assert_eq!(zone["invalid_carer_tax_offset"], "2396.00");
    assert_eq!(zone["tax_offset"], "2371.00");
    let a = &result["amounts"];
    assert_eq!(a["invalid_carer_tax_offset_applied"], "1188.00");
    assert_eq!(a["zone_tax_offset_applied"], "0.00");
    assert_eq!(a["income_tax_after_offsets"], "0.00");

    let a = amounts("2025-26", "60000", extra("zone_a", "80000"));
    assert_eq!(a["invalid_carer_tax_offset_applied"], "2396.00");
    assert_eq!(a["zone_tax_offset_applied"], "1536.00");
    assert_eq!(a["income_tax_after_offsets"], "4756.00");
}

/// Fabricated, 2025-26: 100 days in Zone B is not more than one-half of the
/// year, so no offset; with 100 days in 2024-25, not more than one-half of it,
/// the 200 days exceed 182 and the person is a resident of Zone B (ITAA 1936
/// s 79A(3B)(d)), for $57 (s 79A(2)(c)).
#[test]
fn zone_days_carried_from_the_preceding_year_count_towards_residence() {
    let zone = |carried: Value| {
        let mut part = json!({"area": "zone_b", "days": 100});
        for (k, v) in carried.as_object().expect("carried days") {
            part[k] = v.clone();
        }
        json!({ "zone-tax-offset": part })
    };
    let a = amounts("2025-26", "40000", zone(json!({})));
    assert_eq!(a["zone_tax_offset_applied"], "0.00");
    let carried = zone(json!({"prior_year": "2024-25", "prior_days": 100}));
    assert_eq!(
        amounts("2025-26", "40000", carried)["zone_tax_offset_applied"],
        "57.00"
    );
}

/// A year the zone worksheet refuses, and the invalid carer amount given to the
/// zone part, which takes it from the invalid carer part.
#[test]
fn the_zone_tax_offset_is_refused_where_its_worksheet_or_the_estimate_refuse_it() {
    let zone = json!({"area": "zone_a", "days": 365});
    let r = refusal(foreign(
        "2027-28",
        "60000",
        json!({"zone-tax-offset": zone}),
    ));
    assert_eq!(r.code, "period.unsupported");
    assert!(r.message.starts_with("zone-tax-offset: Unsupported period"));

    let given = json!({"zone-tax-offset": {"area": "zone_a", "days": 365,
        "invalid_carer_tax_offset": "2396"}});
    let r = refusal(input("2025-26", "30000", given));
    assert_eq!(r.code, "input.field_unknown");
    assert!(
        r.message
            .ends_with("it comes from invalid-carer-tax-offset")
    );
}

/// Area residence (s 79A(3B)) and eligible service (s 79B) are separate from
/// Australian tax residence. Only a resident can claim the dependant addition
/// (ITAA 1997 s 961-5(1)(b)). Zone A and overseas forces both start at $338.
#[test]
fn zone_and_forces_dependants_require_australian_residence() {
    for area in ["zone_a", "overseas_forces"] {
        let mut facts = foreign(
            "2025-26",
            "60000",
            json!({"zone-tax-offset": {"area": area, "days": 183, "dependants": []}}),
        );
        let out = api::evaluate(COMMAND, &facts).unwrap();
        assert_eq!(out["amounts"]["zone_tax_offset_applied"], "338.00");
        facts["zone-tax-offset"]["dependants"] =
            json!([{"kind": "child", "adjusted_taxable_income": "0"}]);
        assert_eq!(refusal(facts).code, "estimate.residency_unsupported");
    }
}

/// The levy counts both spouses' qualifying dependants (Medicare Levy Act
/// s 8(5)). One student gives $376, another with $1,786 ATI gives nil, so
/// Zone A gives $338 + $188. The surcharge has a separate dependant test.
#[test]
fn the_levy_count_includes_each_spouses_positive_zone_dependant_offsets() {
    let mut facts = input(
        "2025-26",
        "60000",
        json!({
            "medicare-levy": {"section_9a_adjustment_applies": false,
                "spouse_taxable_income": "20000", "spouse_sapto_entitled": false},
            "medicare-levy-surcharge": {"reportable_fringe_benefits": "0",
                "income_for_surcharge_purposes": "60000", "days_without_cover": 0,
                "spouse_income_for_surcharge_purposes": "20000"},
            "zone-tax-offset": {"area": "zone_a", "days": 365, "dependants": [
                {"kind": "student", "adjusted_taxable_income": "0"},
                {"kind": "student", "adjusted_taxable_income": "1786"}
            ]}
        }),
    );
    assert_eq!(refusal(facts.clone()).code, "estimate.family_mismatch");
    for count in [1, 2] {
        facts["medicare-levy"]["dependent_children"] = json!(count);
        let out = api::evaluate(COMMAND, &facts).unwrap();
        assert_eq!(out["amounts"]["zone_tax_offset_applied"], "526.00");
    }
    facts["zone-tax-offset"]["sole_parent_days"] = json!(1);
    assert_eq!(refusal(facts).code, "estimate.family_mismatch");
}

/// A sole parent is entitled to the s 8 family test, outside this estimate's
/// single-person scope. Zero days does not claim the sole parent addition.
#[test]
fn zone_sole_care_cannot_bypass_the_estimates_family_limit() {
    let mut facts = input(
        "2025-26",
        "60000",
        json!({"zone-tax-offset": {"area": "zone_b", "days": 365, "sole_parent_days": 0,
            "dependants": [{"kind": "student", "adjusted_taxable_income": "0"}]}}),
    );
    let out = api::evaluate(COMMAND, &facts).unwrap();
    assert_eq!(out["amounts"]["zone_tax_offset_applied"], "132.00");
    facts["zone-tax-offset"]["sole_parent_days"] = json!(365);
    assert_eq!(refusal(facts).code, "estimate.family_mismatch");
}

/// Fabricated, 2025-26, single, $60,000: a parent with $4,282 of adjusted
/// taxable income gives $3,396 - $1,000 = $2,396 and a sister with $282 gives
/// $3,396 (ITAA 1997 ss 61-30 and 61-45), $5,792 in all (s 61-10(5)). $8,788
/// tax less LITO's $100 and $5,792 leaves $2,896. Zone A counts the $5,792
/// (ITAA 1936 s 79A(4)): $338 + $2,896 = $3,234, of which the $2,896 left
/// applies.
#[test]
fn each_listed_invalid_carer_dependant_adds_its_own_offset() {
    let parent = json!({"dependant": "other", "adjusted_taxable_income": "60000",
        "dependant_adjusted_taxable_income": "4282"});
    let sister = json!({"dependant": "other", "adjusted_taxable_income": "60000",
        "dependant_adjusted_taxable_income": "282"});
    let listed = json!({"invalid-carer-tax-offset": [parent, sister]});
    let result = api::evaluate(COMMAND, &input("2025-26", "60000", listed)).unwrap();
    let (a, w) = (&result["amounts"], &result["working"]);
    let carer = &result["components"]["invalid-carer-tax-offset"];
    assert_eq!(carer[0]["amounts"]["invalid_carer_tax_offset"], "2396.00");
    assert_eq!(carer[1]["amounts"]["invalid_carer_tax_offset"], "3396.00");
    assert_eq!(a["low_income_tax_offset_applied"], "100.00");
    assert_eq!(a["invalid_carer_tax_offset_applied"], "5792.00");
    assert_eq!(a["income_tax_after_offsets"], "2896.00");
    assert!(
        w["invalid_carer_tax_offset_applied"]
            .as_str()
            .unwrap()
            .starts_with("invalid-carer-tax-offset: the sum of each dependant's invalid_carer_tax_offset, up to")
    );
    let scope = result["scope"].as_str().unwrap();
    assert!(scope.contains("for each dependant listed") && !scope.contains("for one dependant"));

    let one = |carer: Value| {
        amounts(
            "2025-26",
            "60000",
            json!({"invalid-carer-tax-offset": carer}),
        )
    };
    assert_eq!(one(json!([parent])), one(parent.clone()));

    let zoned = json!({"invalid-carer-tax-offset": [parent, sister],
        "zone-tax-offset": {"area": "zone_a", "days": 365}});
    let result = api::evaluate(COMMAND, &input("2025-26", "60000", zoned)).unwrap();
    let zone = &result["components"]["zone-tax-offset"]["amounts"];
    assert_eq!(zone["invalid_carer_tax_offset"], "5792.00");
    assert_eq!(zone["tax_offset"], "3234.00");
    assert_eq!(result["amounts"]["zone_tax_offset_applied"], "2896.00");
    assert_eq!(result["amounts"]["income_tax_after_offsets"], "0.00");
}

/// A couple with the claimant's $119,000 and the spouse's $2,282 adjusted
/// taxable income, 2025-26, with `extra`'s parts.
fn couple(extra: Value) -> Value {
    let mut facts = input(
        "2025-26",
        "119000",
        json!({
            "medicare-levy": {"section_9a_adjustment_applies": false,
                "spouse_taxable_income": "2282", "spouse_sapto_entitled": false},
            "medicare-levy-surcharge": {"reportable_fringe_benefits": "0",
                "income_for_surcharge_purposes": "119000", "days_without_cover": 0,
                "spouse_income_for_surcharge_purposes": "2282"},
        }),
    );
    for (k, v) in extra.as_object().unwrap() {
        facts[k] = v.clone();
    }
    facts
}

/// Fabricated, 2025-26: the spouse as dependant is tested on the claimant's
/// $119,000 alone, within the $120,007 limit, for $3,396 - $500 = $2,896; a
/// parent is tested on $119,000 + the spouse's $2,282 = $121,282, over it, for
/// nil (ITAA 1997 s 61-20(1)). $26,488 tax less $2,896 leaves $23,592.
#[test]
fn each_invalid_carer_dependant_meets_the_income_limit_on_its_own() {
    let spouse = json!({"dependant": "spouse", "adjusted_taxable_income": "119000",
        "dependant_adjusted_taxable_income": "2282"});
    let parent = json!({"dependant": "other", "adjusted_taxable_income": "119000",
        "dependant_adjusted_taxable_income": "282", "spouse_adjusted_taxable_income": "2282"});
    let facts = couple(json!({"invalid-carer-tax-offset": [spouse, parent]}));
    let result = api::evaluate(COMMAND, &facts).unwrap();
    let carer = &result["components"]["invalid-carer-tax-offset"];
    assert_eq!(carer[0]["eligible"], true);
    assert_eq!(carer[1]["eligible"], false);
    assert_eq!(carer[1]["amounts"]["income_tested"], "121282.00");
    let a = &result["amounts"];
    assert_eq!(a["basic_income_tax"], "26488.00");
    assert_eq!(a["invalid_carer_tax_offset_applied"], "2896.00");
    assert_eq!(a["income_tax_after_offsets"], "23592.00");
}

/// More than one spouse or none listed, dependants that describe different
/// people or spouses, a field a dependant does not take, and a dependant's own
/// refusal, which names it.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn invalid_carer_dependant_lists_the_estimate_cannot_compose_are_refused() {
    let carer = |list: Value| refusal(couple(json!({"invalid-carer-tax-offset": list})));
    let spouse = json!({"dependant": "spouse", "adjusted_taxable_income": "119000",
        "dependant_adjusted_taxable_income": "2282"});
    let other = |spouse_income: &str| {
        json!({"dependant": "other", "adjusted_taxable_income": "119000",
            "dependant_adjusted_taxable_income": "0", "spouse_adjusted_taxable_income": spouse_income})
    };
    for list in [json!([]), json!([spouse, spouse])] {
        assert_eq!(carer(list).code, "estimate.carer_dependants_invalid");
    }
    let mut richer = other("2282");
    richer["adjusted_taxable_income"] = json!("119001");
    let mut part_year = other("2282");
    part_year["spouse_days"] = json!(100);
    let mut no_spouse_income = other("2282");
    no_spouse_income
        .as_object_mut()
        .unwrap()
        .remove("spouse_adjusted_taxable_income");
    let mut part_year_spouse = spouse.clone();
    part_year_spouse["days"] = json!(200);
    let mut full_year_spouse = spouse.clone();
    full_year_spouse["days"] = json!(365);
    for list in [
        json!([other("2282"), richer]),
        json!([other("2282"), other("3000")]),
        json!([other("2282"), part_year]),
        json!([spouse, no_spouse_income]),
        json!([part_year_spouse, no_spouse_income]),
        json!([spouse, other("3000")]),
        json!([other("3000"), full_year_spouse]),
        json!([part_year_spouse, part_year]),
    ] {
        assert_eq!(carer(list).code, "estimate.family_mismatch");
    }
    let facts = couple(json!({"invalid-carer-tax-offset": [part_year_spouse, other("3000")]}));
    assert!(api::evaluate(COMMAND, &facts).is_ok());
    let mut full_year = other("2282");
    full_year["spouse_days"] = json!(365);
    full_year["adjusted_taxable_income"] = json!("119000.00");
    full_year["spouse_adjusted_taxable_income"] = json!("2282.0");
    full_year["dependant_adjusted_taxable_income"] = json!("282");
    let facts = couple(json!({"invalid-carer-tax-offset": [spouse, full_year, other("2282")]}));
    api::evaluate(COMMAND, &facts).unwrap();

    for key in ["relationship", "year"] {
        let mut extra = other("2282");
        extra[key] = json!("2025-26");
        assert_eq!(
            carer(json!([other("2282"), extra])).code,
            "input.field_unknown"
        );
    }
    let mut cousin = other("2282");
    cousin["dependant"] = json!("cousin");
    let r = carer(json!([spouse, cousin]));
    assert_eq!(r.code, "invalid_carer_tax_offset.dependant_invalid");
    assert!(
        r.message
            .starts_with("invalid-carer-tax-offset dependant 2: ")
    );
    assert_eq!(carer(json!([spouse, 5])).code, "input.not_object");
}
