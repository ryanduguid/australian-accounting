// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `contribution-caps` with the unused concessional cap worked out from each
//! earlier year's contributions (ITAA 1997 s 291-20(3) to (7)), against the
//! ATO's carry-forward examples (docs/calculation-evidence.md#contribution-caps),
//! hand-worked applications in an earlier year, its refusals, and the supplied
//! total, which still gives exactly what it gave.
use australian_tax_calculators::api;
use serde_json::{Value, json};

/// The ATO's 'Concessional contributions cap' page (last updated 2 July 2026),
/// read on 16 November 2026 at 17:24 AEDT: Sam's concessional contributions,
/// 2019-20 to 2023-24, from table 1.
const SAM: [(&str, &str); 5] = [
    ("2019-20", "11000"),
    ("2020-21", "12000"),
    ("2021-22", "13000"),
    ("2022-23", "14000"),
    ("2023-24", "15000"),
];

/// A hand-worked history to 2024-25. 2022-23's $50,000 is $22,500 over its
/// $27,500 cap with a balance below $500,000, so s 291-20(4) and (5) apply
/// 2018-19's $20,000 and then $2,500 of 2020-21's $10,000.
const DRAWN: [(&str, &str); 7] = [
    ("2018-19", "5000"),
    ("2019-20", "25000"),
    ("2020-21", "15000"),
    ("2021-22", "27500"),
    ("2022-23", "50000"),
    ("2023-24", "7500"),
    ("2024-25", "30000"),
];

fn earlier(rows: &[(&str, &str)]) -> Value {
    let rows = rows.iter().map(|(year, contributions)| {
        let mut row = json!({"year": year, "concessional_contributions": contributions});
        // Only a year over its cap needs its balance.
        if *year == "2022-23" && *contributions == "50000" {
            row["total_super_balance"] = json!("300000");
        }
        row
    });
    Value::Array(rows.collect())
}

fn input(year: &str, balance: &str, concessional: &str, rows: Value) -> Value {
    json!({
        "total_super_balance": balance, "concessional_contributions": concessional,
        "non_concessional_contributions": "0", "under_75_in_year": true,
        "earlier_concessional_contributions": rows, "defined_benefit_interest": false,
        "year": year, "scope_confirmed": true,
    })
}

/// The plain result, which derive gives too, byte for byte.
fn run(facts: &Value) -> Value {
    let result = api::evaluate("contribution-caps", facts).unwrap();
    let envelope = json!({"command": "contribution-caps", "input": facts});
    let doc = api::evaluate("derive", &envelope).unwrap();
    assert_eq!(doc["result"].to_string(), result.to_string(), "{facts}");
    result
}

fn refused(facts: &Value) -> (&'static str, String) {
    let refusal = api::evaluate_coded("contribution-caps", facts).unwrap_err();
    (refusal.code, refusal.message)
}

fn amount<'a>(result: &'a Value, key: &str) -> &'a str {
    result["amounts"][key]
        .as_str()
        .unwrap_or_else(|| panic!("{key} in {result}"))
}

fn with(mut facts: Value, overrides: Value) -> Value {
    for (key, value) in overrides.as_object().unwrap() {
        facts[key] = value.clone();
    }
    facts
}

#[test]
fn sam_carries_his_5_years_unused_cap_into_2024_25() {
    let result = run(&input("2024-25", "450000", "97500", earlier(&SAM)));
    // Table 1: the general cap, unused cap and cumulative unused caps by year.
    let table = [
        ("2019_20", "25000", "14000.00", 14000),
        ("2020_21", "25000", "13000.00", 27000),
        ("2021_22", "27500", "14500.00", 41500),
        ("2022_23", "27500", "13500.00", 55000),
        ("2023_24", "27500", "12500.00", 67500),
    ];
    let mut cumulative = 0;
    for (year, cap, unused, total) in table {
        assert_eq!(result["rates"][format!("concessional_cap_{year}")], cap);
        assert_eq!(amount(&result, &format!("unused_cap_{year}")), unused);
        cumulative += unused.trim_end_matches(".00").parse::<i64>().unwrap();
        assert_eq!(cumulative, total, "{year}");
        // Applied in 2024-25, earliest year first, and nothing left.
        let applied = amount(&result, &format!("applied_{year}_in_2024_25"));
        assert_eq!(applied, unused);
        assert_eq!(amount(&result, &format!("remaining_{year}")), "0.00");
    }
    // 'an individual concessional cap of $97,500 ... used up all his
    // carried-forward caps and has not made excess concessional contributions'
    for (key, value) in [
        ("unused_concessional_cap", "67500.00"),
        ("concessional_available", "97500.00"),
        ("carry_forward_applied", "67500.00"),
        ("concessional_remaining", "0.00"),
        ("excess_concessional", "0.00"),
        ("unused_cap_expiring", "0.00"),
        ("unused_cap_2024_25", "0.00"),
    ] {
        assert_eq!(amount(&result, key), value, "{key}");
    }
}

#[test]
fn a_proposed_contribution_applies_the_earliest_years_first() {
    // Sam with $30,000 contributed: $67,500 still available, then a $40,000
    // proposal applies 2019-20's and 2020-21's amounts and $13,000 of 2021-22's.
    let result = run(&with(
        input("2024-25", "450000", "30000", earlier(&SAM)),
        json!({"proposed_concessional_contribution": "40000"}),
    ));
    assert_eq!(amount(&result, "concessional_remaining"), "67500.00");
    assert_eq!(amount(&result, "contributions_with_proposal"), "70000.00");
    for (year, applied, left) in [
        ("2019_20", Some("14000.00"), "0.00"),
        ("2020_21", Some("13000.00"), "0.00"),
        ("2021_22", Some("13000.00"), "1500.00"),
        ("2022_23", None, "13500.00"),
        ("2023_24", None, "12500.00"),
    ] {
        let key = format!("applied_{year}_in_2024_25");
        assert_eq!(result["amounts"][&key].as_str(), applied, "{key}");
        assert_eq!(amount(&result, &format!("remaining_{year}")), left);
    }
    assert_eq!(amount(&result, "excess_with_proposal"), "0.00");
    // The 2019-20 amount would lapse at the end of 2024-25 (ATO, 'Contributions
    // caps', the unused concessional cap carry forward example).
    assert_eq!(
        result["unused_cap_expiry"],
        json!([
            {"year": "2019-20", "remaining": "0.00", "expires_at_end_of": "2024-25"},
            {"year": "2020-21", "remaining": "0.00", "expires_at_end_of": "2025-26"},
            {"year": "2021-22", "remaining": "1500.00", "expires_at_end_of": "2026-27"},
            {"year": "2022-23", "remaining": "13500.00", "expires_at_end_of": "2027-28"},
            {"year": "2023-24", "remaining": "12500.00", "expires_at_end_of": "2028-29"},
            {"year": "2024-25", "remaining": "0.00", "expires_at_end_of": "2029-30"},
        ])
    );
}

/// The ATO's 'Contributions caps' page (last updated 11 September 2026), read
/// on 16 November 2026 at 17:23 AEDT: Table 2's contributions for 2018-19 to
/// 2021-22, then nil, to 2024-25. Its 2018-19 amount has lapsed by then, and
/// its 2019-20 amount lapses at the end of 2024-25 if unused.
#[test]
fn table_2s_unused_amounts_accrue_and_lapse_after_5_years() {
    let rows = [
        ("2018-19", "3000"),
        ("2019-20", "3000"),
        ("2020-21", "0"),
        ("2021-22", "0"),
        ("2022-23", "0"),
        ("2023-24", "0"),
    ];
    let result = run(&input("2024-25", "450000", "0", earlier(&rows)));
    for (year, cap, unused) in [
        ("2018_19", "25000", "22000.00"),
        ("2019_20", "25000", "22000.00"),
        ("2020_21", "25000", "25000.00"),
        ("2021_22", "27500", "27500.00"),
    ] {
        assert_eq!(result["rates"][format!("concessional_cap_{year}")], cap);
        assert_eq!(amount(&result, &format!("unused_cap_{year}")), unused);
    }
    assert!(result["amounts"]["carried_forward_2018_19"].is_null());
    assert_eq!(amount(&result, "unused_concessional_cap"), "129500.00");
    assert_eq!(amount(&result, "concessional_available"), "159500.00");
    assert_eq!(amount(&result, "unused_cap_expiring"), "22000.00");
    assert_eq!(amount(&result, "unused_cap_2024_25"), "30000.00");
}

#[test]
fn an_earlier_years_increase_uses_the_earliest_unused_cap_first() {
    let result = run(&input("2025-26", "400000", "40000", earlier(&DRAWN)));
    for (key, value) in [
        ("unused_cap_2018_19", "20000.00"),
        ("applied_2018_19_in_2022_23", "20000.00"),
        ("applied_2020_21_in_2022_23", "2500.00"),
        ("unused_cap_2022_23", "0.00"),
        ("carried_forward_2020_21", "7500.00"),
        ("carried_forward_2023_24", "20000.00"),
        ("unused_concessional_cap", "27500.00"),
        ("carry_forward_applied", "10000.00"),
        ("applied_2020_21_in_2025_26", "7500.00"),
        ("applied_2023_24_in_2025_26", "2500.00"),
        ("remaining_2023_24", "17500.00"),
        ("unused_cap_expiring", "0.00"),
    ] {
        assert_eq!(amount(&result, key), value, "{key}");
    }
    assert!(result["amounts"]["applied_2019_20_in_2022_23"].is_null());
    // A $20,000 proposal takes the rest, and $2,500 more is excess.
    let proposed = run(&with(
        input("2025-26", "400000", "40000", earlier(&DRAWN)),
        json!({"proposed_concessional_contribution": "20000"}),
    ));
    assert_eq!(amount(&proposed, "applied_2023_24_in_2025_26"), "20000.00");
    assert_eq!(amount(&proposed, "remaining_2023_24"), "0.00");
    assert_eq!(amount(&proposed, "excess_with_proposal"), "2500.00");
}

/// A hand-worked 6-year chain to 2025-26 under s 291-20(3) to (7). 2021-22 is
/// $12,500 over its cap at a $600,000 balance, so nothing is applied that
/// year (s 291-20(3)(b)); 2023-24 sits exactly at its cap, leaving no unused
/// cap; 2024-25 is $5,000 over below $500,000 and applies 2019-20's amount
/// first, whose other $10,000 lapses unused at the end of 2024-25. In 2025-26,
/// contributions exactly at the cap apply nothing and 2020-21's $5,000 lapses
/// at the year's end.
fn chain() -> Value {
    json!([
        {"year": "2019-20", "concessional_contributions": "10000"},
        {"year": "2020-21", "concessional_contributions": "20000"},
        {"year": "2021-22", "concessional_contributions": "40000", "total_super_balance": "600000"},
        {"year": "2022-23", "concessional_contributions": "20000"},
        {"year": "2023-24", "concessional_contributions": "27500"},
        {"year": "2024-25", "concessional_contributions": "35000", "total_super_balance": "450000"},
    ])
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn a_6_year_chain_lapses_the_oldest_amount_unused() {
    let result = run(&input("2025-26", "450000", "30000", chain()));
    for (key, value) in [
        ("unused_cap_2019_20", "15000.00"),
        ("unused_cap_2020_21", "5000.00"),
        ("unused_cap_2021_22", "0.00"),
        ("unused_cap_2022_23", "7500.00"),
        ("unused_cap_2023_24", "0.00"),
        ("applied_2019_20_in_2024_25", "5000.00"),
        ("unused_cap_2024_25", "0.00"),
        ("carried_forward_2020_21", "5000.00"),
        ("carried_forward_2022_23", "7500.00"),
        ("unused_concessional_cap", "12500.00"),
        ("carry_forward_applied", "0.00"),
        ("concessional_available", "42500.00"),
        ("concessional_remaining", "12500.00"),
        ("excess_concessional", "0.00"),
        ("remaining_2020_21", "5000.00"),
        ("unused_cap_expiring", "5000.00"),
        ("unused_cap_2025_26", "0.00"),
    ] {
        assert_eq!(amount(&result, key), value, "{key}");
    }
    // 2021-22's balance stopped its increase; 2019-20's last $10,000 is gone.
    for absent in [
        "applied_2019_20_in_2021_22",
        "applied_2020_21_in_2024_25",
        "carried_forward_2019_20",
        "applied_2020_21_in_2025_26",
    ] {
        assert!(result["amounts"][absent].is_null(), "{absent}");
    }
    // A $6,000 proposal applies 2020-21's $5,000, skips 2021-22's nil and
    // takes $1,000 of 2022-23's, so nothing lapses this year.
    let proposed = run(&with(
        input("2025-26", "450000", "30000", chain()),
        json!({"proposed_concessional_contribution": "6000"}),
    ));
    for (key, value) in [
        ("applied_2020_21_in_2025_26", "5000.00"),
        ("applied_2022_23_in_2025_26", "1000.00"),
        ("remaining_2022_23", "6500.00"),
        ("unused_cap_expiring", "0.00"),
        ("excess_with_proposal", "0.00"),
    ] {
        assert_eq!(amount(&proposed, key), value, "{key}");
    }
    assert!(proposed["amounts"]["applied_2021_22_in_2025_26"].is_null());
    assert_eq!(
        proposed["unused_cap_expiry"][0],
        json!({"year": "2020-21", "remaining": "0.00", "expires_at_end_of": "2025-26"})
    );
    // A balance on a year within its cap has no effect but is still checked.
    let mut rows = chain();
    rows[0]["total_super_balance"] = json!("-1");
    let (code, _) = refused(&input("2025-26", "450000", "30000", rows));
    assert_eq!(code, "input.amount_invalid");
}

/// A cent below $500,000 is 'less than $500,000' (s 291-20(3)(b)), in an
/// earlier year and in the year: 2021-22's $12,500 excess applies 2019-20's
/// unused cap after 2018-19's nil, and 2024-25's $10,000 excess applies what
/// is left of 2019-20 and then 2020-21. The tests below hold $500,000 itself.
#[test]
fn a_cent_below_500000_applies_the_carry_forward() {
    let mut rows = earlier(&SAM);
    rows[2] = json!({"year": "2021-22", "concessional_contributions": "40000", "total_super_balance": "499999.99"});
    let mut rows = rows.as_array().unwrap().clone();
    rows.insert(
        0,
        json!({"year": "2018-19", "concessional_contributions": "25000"}),
    );
    let result = run(&input("2024-25", "499999.99", "40000", json!(rows)));
    for (key, value) in [
        ("applied_2019_20_in_2021_22", "12500.00"),
        ("carried_forward_2019_20", "1500.00"),
        ("unused_concessional_cap", "40500.00"),
        ("carry_forward_applied", "10000.00"),
        ("applied_2019_20_in_2024_25", "1500.00"),
        ("applied_2020_21_in_2024_25", "8500.00"),
        ("remaining_2020_21", "4500.00"),
        ("excess_concessional", "0.00"),
    ] {
        assert_eq!(amount(&result, key), value, "{key}");
    }
    assert!(result["amounts"]["applied_2018_19_in_2021_22"].is_null());
}

/// At or above $500,000 just before the year there is no increase that year
/// (s 291-20(3)(b)), but the basic cap is reported, the unused amounts still
/// age, and the 5th year's lapses at the year's end.
#[test]
fn no_carry_forward_at_a_500000_balance_but_the_amounts_still_age() {
    let result = run(&input("2024-25", "500000", "40000", earlier(&SAM)));
    assert_eq!(amount(&result, "concessional_available"), "30000.00");
    assert_eq!(amount(&result, "carry_forward_applied"), "0.00");
    assert_eq!(amount(&result, "excess_concessional"), "10000.00");
    assert_eq!(amount(&result, "unused_concessional_cap"), "67500.00");
    assert_eq!(amount(&result, "unused_cap_expiring"), "14000.00");
    assert!(result["amounts"]["applied_2019_20_in_2024_25"].is_null());
    let envelope = json!({"command": "contribution-caps", "input": input("2024-25", "500000", "40000", earlier(&SAM))});
    let doc = api::evaluate("derive", &envelope).unwrap();
    let step = doc["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "carry_forward_applied")
        .unwrap();
    assert!(
        step["authority"]
            .as_str()
            .unwrap()
            .starts_with("ITAA 1997 s 291-20(3)(b)")
    );
}

/// An earlier year over its cap at or above $500,000 had no increase, so the
/// years before it are not needed.
#[test]
fn an_earlier_year_over_its_cap_at_500000_applies_nothing() {
    let mut rows = earlier(&SAM);
    rows[2] = json!({"year": "2021-22", "concessional_contributions": "40000", "total_super_balance": "500000"});
    let result = run(&input("2024-25", "450000", "0", rows));
    assert_eq!(amount(&result, "unused_cap_2021_22"), "0.00");
    assert_eq!(amount(&result, "carried_forward_2019_20"), "14000.00");
    assert_eq!(amount(&result, "unused_concessional_cap"), "53000.00");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn each_refusal_names_what_is_missing() {
    let sam = || input("2024-25", "450000", "30000", earlier(&SAM));
    let code = |facts: Value| refused(&facts).0;
    assert_eq!(
        code(with(sam(), json!({"defined_benefit_interest": true}))),
        "contribution_caps.defined_benefit_interest"
    );
    assert_eq!(
        code(with(sam(), json!({"defined_benefit_interest": "no"}))),
        "input.flag_invalid"
    );
    let mut rows = earlier(&SAM);
    rows.as_array_mut()
        .unwrap()
        .push(json!({"year": "2017-18", "concessional_contributions": "0"}));
    let (code_, message) = refused(&with(
        sam(),
        json!({"earlier_concessional_contributions": rows}),
    ));
    assert_eq!(code_, "contribution_caps.year_before_carry_forward");
    assert!(message.contains("s 291-20(7)"), "{message}");
    // A total across years, as one entry or one amount.
    for total in [
        json!([{"year": "2019-20 to 2023-24", "concessional_contributions": "65000"}]),
        json!("65000"),
        json!([{"year": "2019-20", "concessional_contributions": 11000}]),
        json!([{"year": "2019-20", "concessional_contributions": "11000", "note": "x"}]),
    ] {
        let facts = with(sam(), json!({"earlier_concessional_contributions": total}));
        assert_eq!(code(facts), "contribution_caps.earlier_years_invalid");
    }
    // A missing, repeated or current year.
    for rows in [&SAM[1..], &[SAM[0], SAM[0], SAM[2], SAM[3], SAM[4]][..]] {
        let facts = with(
            sam(),
            json!({"earlier_concessional_contributions": earlier(rows)}),
        );
        assert_eq!(code(facts), "contribution_caps.earlier_years_invalid");
    }
    let mut rows = earlier(&SAM);
    rows.as_array_mut()
        .unwrap()
        .push(json!({"year": "2024-25", "concessional_contributions": "0"}));
    let facts = with(sam(), json!({"earlier_concessional_contributions": rows}));
    assert_eq!(code(facts), "contribution_caps.earlier_years_invalid");
    // Over its cap without its balance, and over it below $500,000 without
    // the years before the first one given.
    let mut rows = earlier(&SAM);
    rows[2] = json!({"year": "2021-22", "concessional_contributions": "40000"});
    let facts = with(sam(), json!({"earlier_concessional_contributions": rows}));
    assert_eq!(code(facts), "contribution_caps.earlier_balance_missing");
    let facts = input("2025-26", "400000", "40000", earlier(&DRAWN[2..]));
    let (code_, message) = refused(&facts);
    assert_eq!(code_, "contribution_caps.earlier_years_short");
    assert!(message.contains("from 2018-19"), "{message}");
    // The supplied total beside the years, a misspelt input, and a proposal
    // without the years.
    for (overrides, field) in [
        (
            json!({"unused_concessional_cap": "67500"}),
            "unused_concessional_cap",
        ),
        (
            json!({"proposed_contribution": "1000"}),
            "proposed_contribution",
        ),
    ] {
        let (code_, message) = refused(&with(sam(), overrides));
        assert_eq!(code_, "input.field_unknown");
        assert!(message.starts_with(field), "{message}");
    }
    let mut facts = with(sam(), json!({"proposed_concessional_contribution": "1000"}));
    facts
        .as_object_mut()
        .unwrap()
        .remove("earlier_concessional_contributions");
    assert_eq!(
        refused(&facts),
        (
            "input.missing_field",
            "earlier_concessional_contributions is required".into()
        )
    );
    // Given earlier years, 2027-28 is refused with main's reason.
    let (code, message) = refused(&with(sam(), json!({"year": "2027-28"})));
    assert_eq!(code, "period.unsupported");
    assert!(
        message.contains("The 2027-28 contribution caps had not been published"),
        "{message}"
    );
}

/// The supplied total gives exactly the amounts and rates it gave before:
/// the frozen corpus in `tests/parity.rs` replays every earlier call, and for
/// Sam's year it agrees with the total worked out by year.
#[test]
fn the_supplied_total_is_unchanged_and_agrees_with_the_years() {
    let total = json!({
        "total_super_balance": "450000", "concessional_contributions": "97500",
        "unused_concessional_cap": "67500", "non_concessional_contributions": "0",
        "under_75_in_year": true, "year": "2024-25", "scope_confirmed": true,
    });
    let plain = run(&total);
    let keys = |v: &Value, part: &str| -> Vec<String> {
        v[part].as_object().unwrap().keys().cloned().collect()
    };
    assert_eq!(
        keys(&plain, "amounts"),
        [
            "carry_forward_applied",
            "concessional_available",
            "concessional_remaining",
            "excess_concessional",
            "non_concessional_available",
            "non_concessional_remaining",
            "excess_non_concessional",
        ]
    );
    assert_eq!(
        keys(&plain, "rates"),
        [
            "concessional_cap",
            "non_concessional_cap",
            "general_transfer_balance_cap",
            "carry_forward_balance_limit",
            "non_concessional_cap_multiple",
            "bring_forward_period_years",
        ]
    );
    assert!(plain.get("unused_cap_expiry").is_none());
    let by_year = run(&input("2024-25", "450000", "97500", earlier(&SAM)));
    for key in keys(&plain, "amounts") {
        assert_eq!(plain["amounts"][&key], by_year["amounts"][&key], "{key}");
    }
    for key in keys(&plain, "rates") {
        assert_eq!(plain["rates"][&key], by_year["rates"][&key], "{key}");
    }
}

/// s 292-85(3)(a): a first year of bring forward needs contributions over the
/// general cap, $120,000 in 2024-25 (the ATO's 'Contributions caps', Table 4);
/// at the cap the multiple is only what the year could take, and the step
/// says so. A balance of $450,000 allows 3 times the cap (s 292-85(5)(b)) and
/// one of $1,700,000, at least $1,900,000 less twice the cap but under it less
/// the cap, twice (s 292-85(5)(a)).
#[test]
fn bring_forward_is_named_only_when_the_contributions_trigger_it() {
    let cases = [("450000", "(5)(b): 3 times"), ("1700000", "(5)(a): twice")];
    for ((balance, multiple), (contributed, triggered)) in cases
        .into_iter()
        .flat_map(|case| [(case, ("120000", false)), (case, ("120000.01", true))])
    {
        let mut facts = input("2024-25", balance, "0", earlier(&SAM));
        facts["non_concessional_contributions"] = json!(contributed);
        run(&facts);
        let envelope = json!({"command": "contribution-caps", "input": facts});
        let doc = api::evaluate("derive", &envelope).unwrap();
        let step = doc["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "non_concessional_available")
            .unwrap();
        let authority = step["authority"].as_str().unwrap();
        let expected = format!("ITAA 1997 s 292-85(3) and {multiple}");
        assert!(authority.starts_with(&expected), "{balance}: {authority}");
        assert_eq!(
            authority.contains("in a first year of bring forward"),
            triggered,
            "{contributed}: {authority}"
        );
        assert_eq!(
            authority.contains("not triggered"),
            !triggered,
            "{contributed}: {authority}"
        );
    }
}

/// Over the basic cap, the July 2026 relief could lower the excess or save carried-forward
/// cap, so a 2026-27 result says when it was not given.
#[test]
fn contributions_over_the_2026_27_cap_say_that_the_july_2026_relief_was_not_given() {
    let warned = |more: Value| {
        let facts = json!({
            "total_super_balance": "450000.00",
            "non_concessional_contributions": "0.00",
            "under_75_in_year": true,
            "year": "2026-27",
            "scope_confirmed": true,
        });
        let out = run(&with(facts, more));
        let last = out["warnings"].as_array().unwrap().last().unwrap();
        let absent = "july_2026_transitional_contributions was not given";
        last.as_str().unwrap().contains(absent)
    };
    let plain = |concessional: &str, unused: &str| json!({"concessional_contributions": concessional, "unused_concessional_cap": unused});
    assert!(!warned(plain("32500.00", "15000.00")), "at the cap");
    assert!(warned(plain("32500.01", "0.00")), "an excess");
    assert!(warned(plain("32500.01", "15000.00")), "carried forward");
    let none = json!({"july_2026_transitional_contributions": "0"});
    assert!(!warned(with(plain("40000.00", "0.00"), none)), "nil");
    let earlier = json!({"year": "2025-26"});
    assert!(!warned(with(plain("40000.00", "0.00"), earlier)), "2025-26");

    let proposing = |proposed: &str| {
        let years = ["2021-22", "2022-23", "2023-24", "2024-25", "2025-26"];
        let earlier = years.map(|y| json!({"year": y, "concessional_contributions": "20000.00"}));
        json!({
            "concessional_contributions": "30000.00",
            "earlier_concessional_contributions": earlier,
            "defined_benefit_interest": false,
            "proposed_concessional_contribution": proposed,
        })
    };
    assert!(!warned(proposing("2500.00")), "proposal to the cap");
    assert!(warned(proposing("2500.01")), "proposal over the cap");
}

/// IT(TP)A 1997 s 291-25 (Act No. 112 of 2026 Sch 6): 2026-27 statutory
/// example ($40,000 concessional, $32,500 basic cap, $10,000 qualifying July
/// 2026 relief -> $7,500 disregarded, $2,500 counted, $32,500 net counted),
/// below-cap floor, carry-forward preservation, by-year proposal interaction
/// and refusals.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn payday_super_transitional_july_2026_relief() {
    // Plain mode: statutory s 291-25(2) example ($40,000 / $10,000 -> $7,500 disregarded).
    let plain = json!({
        "total_super_balance": "450000.00",
        "concessional_contributions": "40000.00",
        "unused_concessional_cap": "15000.00",
        "non_concessional_contributions": "0.00",
        "under_75_in_year": true,
        "year": "2026-27",
        "scope_confirmed": true,
    });
    let base = run(&plain);
    assert!(
        base["amounts"]
            .get("payday_super_transitional_disregarded")
            .is_none()
    );

    let with_relief = with(
        plain.clone(),
        json!({"july_2026_transitional_contributions": "10000.00"}),
    );
    let out = run(&with_relief);
    assert_eq!(
        amount(&out, "payday_super_transitional_disregarded"),
        "7500.00"
    );
    assert_eq!(
        amount(&out, "counted_concessional_contributions"),
        "32500.00"
    );
    assert_eq!(amount(&out, "carry_forward_applied"), "0.00");
    assert_eq!(amount(&out, "concessional_remaining"), "15000.00");
    assert_eq!(amount(&out, "excess_concessional"), "0.00");
    assert!(
        out["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s == "https://www.legislation.gov.au/C2026A00112/latest/text")
    );
    assert!(
        out["scope"]
            .as_str()
            .unwrap()
            .contains("IT(TP)A 1997 s 291-25")
    );
    assert_eq!(
        out["warnings"].as_array().unwrap().len(),
        base["warnings"].as_array().unwrap().len()
    );

    // Below basic cap ($30,000 <= $32,500): $0 disregarded, no extra unused cap created.
    let below = run(&with(
        plain.clone(),
        json!({
            "concessional_contributions": "30000.00",
            "july_2026_transitional_contributions": "10000.00",
        }),
    ));
    assert_eq!(
        amount(&below, "payday_super_transitional_disregarded"),
        "0.00"
    );
    assert_eq!(
        amount(&below, "counted_concessional_contributions"),
        "30000.00"
    );
    assert_eq!(amount(&below, "concessional_remaining"), "17500.00");

    // One-cent cap boundaries ($32,500.00 -> $0.00; $32,500.01 -> $0.01) and zero relief.
    let at_cap = run(&with(
        plain.clone(),
        json!({
            "concessional_contributions": "32500.00",
            "july_2026_transitional_contributions": "5000.00",
        }),
    ));
    assert_eq!(
        amount(&at_cap, "payday_super_transitional_disregarded"),
        "0.00"
    );
    let one_cent_over = run(&with(
        plain.clone(),
        json!({
            "concessional_contributions": "32500.01",
            "july_2026_transitional_contributions": "5000.00",
        }),
    ));
    assert_eq!(
        amount(&one_cent_over, "payday_super_transitional_disregarded"),
        "0.01"
    );
    assert_eq!(
        amount(&one_cent_over, "counted_concessional_contributions"),
        "32500.00"
    );
    let zero_relief = run(&with(
        plain.clone(),
        json!({"july_2026_transitional_contributions": "0.00"}),
    ));
    assert_eq!(
        amount(&zero_relief, "payday_super_transitional_disregarded"),
        "0.00"
    );
    assert_eq!(
        amount(&zero_relief, "counted_concessional_contributions"),
        "40000.00"
    );
    assert_eq!(amount(&zero_relief, "carry_forward_applied"), "7500.00");

    // Exhausted / ineligible carry-forward (balance >= $500,000): relief still cuts excess.
    let high_bal = run(&with(
        plain.clone(),
        json!({
            "total_super_balance": "600000.00",
            "concessional_contributions": "50000.00",
            "july_2026_transitional_contributions": "10000.00",
        }),
    ));
    assert_eq!(
        amount(&high_bal, "payday_super_transitional_disregarded"),
        "10000.00"
    );
    assert_eq!(
        amount(&high_bal, "counted_concessional_contributions"),
        "40000.00"
    );
    assert_eq!(amount(&high_bal, "carry_forward_applied"), "0.00");
    assert_eq!(amount(&high_bal, "excess_concessional"), "7500.00");

    // By-year mode with proposed contribution: $30,000 + $15,000 proposed = $45,000 gross,
    // $10,000 qualifying relief -> $10,000 disregarded with proposal -> $35,000 counted
    // -> draws only $2,500 of 2021-22 carry-forward (preserving $7,500 of 2021-22).
    let rows_2026_27 = earlier(&[
        ("2021-22", "17500"),
        ("2022-23", "27500"),
        ("2023-24", "27500"),
        ("2024-25", "30000"),
        ("2025-26", "30000"),
    ]);
    let by_year_no_prop = run(&with(
        input("2026-27", "300000", "40000", rows_2026_27.clone()),
        json!({"july_2026_transitional_contributions": "10000"}),
    ));
    assert_eq!(
        amount(&by_year_no_prop, "payday_super_transitional_disregarded"),
        "7500.00"
    );
    assert_eq!(amount(&by_year_no_prop, "remaining_2021_22"), "10000.00");
    assert_eq!(amount(&by_year_no_prop, "unused_cap_2026_27"), "0.00");

    let by_year_prop = run(&with(
        input("2026-27", "300000", "30000", rows_2026_27.clone()),
        json!({
            "july_2026_transitional_contributions": "10000",
            "proposed_concessional_contribution": "15000",
        }),
    ));
    assert_eq!(
        amount(&by_year_prop, "payday_super_transitional_disregarded"),
        "0.00"
    );
    assert_eq!(
        amount(
            &by_year_prop,
            "payday_super_transitional_disregarded_with_proposal"
        ),
        "10000.00"
    );
    assert_eq!(
        amount(&by_year_prop, "counted_contributions_with_proposal"),
        "35000.00"
    );
    assert_eq!(
        amount(&by_year_prop, "applied_2021_22_in_2026_27"),
        "2500.00"
    );
    assert_eq!(amount(&by_year_prop, "remaining_2021_22"), "7500.00");
    assert_eq!(amount(&by_year_prop, "excess_with_proposal"), "0.00");

    // By-year mode with non-zero excess_with_proposal ($30k + $25k = $55k gross; $10k relief ->
    // $45k counted vs $42.5k available -> $2,500 excess_with_proposal, $10k carry-forward exhausted).
    let by_year_excess = run(&with(
        input("2026-27", "300000", "30000", rows_2026_27.clone()),
        json!({
            "july_2026_transitional_contributions": "10000",
            "proposed_concessional_contribution": "25000",
        }),
    ));
    assert_eq!(
        amount(&by_year_excess, "counted_contributions_with_proposal"),
        "45000.00"
    );
    assert_eq!(amount(&by_year_excess, "remaining_2021_22"), "0.00");
    assert_eq!(amount(&by_year_excess, "excess_with_proposal"), "2500.00");

    // Refusals in both plain and by-year modes: wrong year and transitional > concessional.
    assert_eq!(
        refused(&with(
            plain.clone(),
            json!({"year": "2025-26", "july_2026_transitional_contributions": "5000.00"}),
        ))
        .0,
        "contribution_caps.transitional_relief_year_invalid"
    );
    assert_eq!(
        refused(&with(
            plain,
            json!({
                "concessional_contributions": "8000.00",
                "july_2026_transitional_contributions": "10000.00",
            }),
        ))
        .0,
        "contribution_caps.transitional_exceeds_concessional"
    );
    assert_eq!(
        refused(&with(
            input("2024-25", "300000", "30000", earlier(&SAM)),
            json!({"july_2026_transitional_contributions": "5000"}),
        ))
        .0,
        "contribution_caps.transitional_relief_year_invalid"
    );
    assert_eq!(
        refused(&with(
            input("2026-27", "300000", "8000", rows_2026_27),
            json!({"july_2026_transitional_contributions": "10000"}),
        ))
        .0,
        "contribution_caps.transitional_exceeds_concessional"
    );
}
