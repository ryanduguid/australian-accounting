// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `age-pension` under Social Security Act 1991 s 1064(4) to (7), Pension
//! Rate Calculator A step 12, Modules BA4, C2 and H (compilation 234). Each
//! expected amount is worked by hand from the Act and the Social Security
//! Guide's amounts from 20 September 2026: MBR $29,520.40 single and
//! $22,253.40 partnered, pension supplement $2,293.20 and $1,729.00, energy
//! supplement $366.60 and $275.60, minimum pension supplement amount
//! $1,235.00 and $930.80 (5.1.9.10), remote area allowance $473.20 and $405.60
//! (Table H) and the $3,247.40 limit, each a year and divided by 26. The
//! minimum daily rate is s 43(5AA) and (5AB) of the Social Security
//! (Administration) Act 1999, with the minimum pension supplement amounts of
//! 5.2.8.10 for the earlier periods.

use australian_tax_calculators::api;
use serde_json::{Value, json};

const CIRCUMSTANCES: [&str; 6] = [
    "underage_de_facto",
    "advance_deduction",
    "armed_services_payment",
    "remote_area",
    "pension_supplement_election",
    "quarterly_energy_supplement",
];

/// The input before the circumstances: what `age-pension` took until they
/// were added.
fn before(date: &str, year: &str, relationship: &str, homeowner: bool, means: [&str; 3]) -> Value {
    let mut facts = json!({"in_australia": true, "not_blind": true, "not_transitional": true,
                           "no_rent_assistance": true});
    if relationship == "couple" {
        facts["partner_pensioner"] = json!(true);
    }
    json!({"date": date, "relationship": relationship, "homeowner": homeowner,
           "ordinary_income": means[0], "financial_assets": means[1], "assets": means[2],
           "facts": facts, "year": year, "scope_confirmed": true})
}

/// `base` with every circumstance stated false, then `stated` over them.
fn stating(mut base: Value, stated: Value) -> Value {
    for key in CIRCUMSTANCES {
        base["facts"][key] = json!(false);
    }
    for (key, value) in stated.as_object().unwrap() {
        base["facts"][key] = value.clone();
    }
    base
}

/// A single homeowner or a couple on 1 October 2026 with `income` a
/// fortnight and no assets, the circumstances `stated`.
fn case(relationship: &str, income: &str, stated: Value) -> Value {
    let base = before(
        "2026-10-01",
        "2026-27",
        relationship,
        true,
        [income, "0", "0"],
    );
    stating(base, stated)
}

fn amounts(input: &Value) -> Value {
    api::evaluate("age-pension", input).unwrap_or_else(|e| panic!("{e:?}"))["amounts"].clone()
}

fn rate(input: &Value) -> String {
    amounts(input)["rate"].as_str().unwrap().to_owned()
}

fn code(input: &Value) -> &'static str {
    api::evaluate_coded("age-pension", input).unwrap_err().code
}

#[test]
fn the_armed_services_limit_caps_the_rate() {
    let limited = json!({"armed_services_payment": true, "rate_before_november_1986": false});
    // Full rate (29,520.40 + 2,293.20 + 366.60) / 26 = 1,237.70 is above the
    // limit of 3,247.40 / 26 = 124.90 (s 1064(5)(d), (6) and (7)).
    let out = amounts(&case("single", "0", limited.clone()));
    assert_eq!(out["provisional_rate"], "1237.70");
    assert_eq!(out["rate"], "124.90");
    assert_eq!(rate(&case("couple", "0", limited.clone())), "124.90");
    // Income of 2,501.40: (2,501.40 - 5,876 / 26) x 0.5 = 1,137.70 off
    // 1,237.70 leaves 100.00, under the limit.
    assert_eq!(rate(&case("single", "2501.40", limited.clone())), "100.00");
    // At the limit and a cent over it: 1,112.80 off leaves 124.90 exactly;
    // 1,112.75 off leaves 124.95, held to 124.90.
    assert_eq!(rate(&case("single", "2451.60", limited.clone())), "124.90");
    assert_eq!(rate(&case("single", "2451.50", limited)), "124.90");
}

#[test]
fn the_remote_area_allowance_is_added_after_the_provisional_rate() {
    let remote = json!({"remote_area": true, "remote_area_child": false});
    // 473.20 / 26 = 18.20 single; 405.60 / 26 = 15.60 each of a couple.
    let out = amounts(&case("single", "0", remote.clone()));
    assert_eq!(out["remote_area_allowance"], "18.20");
    assert_eq!(out["rate"], "1255.90");
    assert_eq!(rate(&case("couple", "0", remote.clone())), "948.60");
    // A part rate of 87.70 (income 2,526: 1,150 off 1,237.70) takes it too.
    assert_eq!(rate(&case("single", "2526.00", remote.clone())), "105.90");
    // The minimum of 61.60 is tested against the whole instalment: 37.70 +
    // 18.20 = 55.90 is raised to it, and 47.70 + 18.20 = 65.90 is not.
    let raised = amounts(&case("single", "2626.00", remote.clone()));
    assert_eq!(raised["provisional_rate"], "37.70");
    assert_eq!(raised["remote_area_allowance"], "18.20");
    assert_eq!(raised["rate_before_minimum"], "55.90");
    assert_eq!(raised["rate"], "61.60");
    assert_eq!(rate(&case("single", "2606.00", remote.clone())), "65.90");
    // Income of 2,701.40 takes the rate to nil, and H1(aa) then adds none.
    let nil = amounts(&case("single", "2701.40", remote.clone()));
    assert_eq!(nil["remote_area_allowance"], "0.00");
    assert_eq!(nil["rate"], "0.00");
    // With the limit: 110.00 + 18.20 = 128.20 is held to 124.90.
    let both = json!({"remote_area": true, "remote_area_child": false,
                      "armed_services_payment": true, "rate_before_november_1986": false});
    assert_eq!(rate(&case("single", "2481.40", both)), "124.90");
}

#[test]
fn an_election_takes_the_minimum_pension_supplement_amount_out() {
    let elected = json!({"pension_supplement_election": true});
    // It makes the energy supplement quarterly too (s 915), so neither is in
    // the rate: (29,520.40 + 2,293.20 - 1,235.00) / 26 = 1,176.10.
    let out = amounts(&case("single", "0", elected.clone()));
    assert_eq!(out["max_rate"], "1176.10");
    assert_eq!(out["rate"], "1176.10");
    // (22,253.40 + 1,729.00 - 930.80) / 26 = 886.60.
    assert_eq!(rate(&case("couple", "0", elected.clone())), "886.60");
    // On 1 July 2026 (28,607.80 + 2,249.00 - 1,211.60) / 26 = 1,140.20; on
    // 20 September 2025 (21,161.40 + 1,664.00 - 894.40) / 26 = 843.50 each of
    // a couple.
    for (date, year, relationship, expected) in [
        ("2026-07-01", "2026-27", "single", "1140.20"),
        ("2025-09-20", "2025-26", "couple", "843.50"),
    ] {
        let base = before(date, year, relationship, true, ["0", "0", "0"]);
        assert_eq!(rate(&stating(base, elected.clone())), expected, "{date}");
    }
    // H1(aa)(ii): income of 2,626 takes 1,200, leaving nil only because of
    // the election (1,237.70 without it), so the allowance is still added.
    let remote = json!({"pension_supplement_election": true, "remote_area": true,
                        "remote_area_child": false});
    let out = amounts(&case("single", "2626.00", remote.clone()));
    assert_eq!(out["provisional_rate"], "0.00");
    assert_eq!(out["rate"], "18.20");
    // That rate without the election includes the energy supplement: 2,701.30
    // takes 1,237.65 of the 1,237.70, and 2,701.40 takes all of it.
    assert_eq!(rate(&case("single", "2701.30", remote.clone())), "18.20");
    assert_eq!(rate(&case("single", "2701.40", remote)), "0.00");
    // Without the remote area the election's rate is nil from 1,176.10 off
    // (income 2,578.20), and 10 cents less income leaves 0.05.
    let elected = json!({"pension_supplement_election": true});
    assert_eq!(rate(&case("single", "2578.20", elected.clone())), "0.00");
    assert_eq!(rate(&case("single", "2578.10", elected)), "0.05");
}

/// Quarterly energy supplement is payable for each day an s 1061VA(1) election
/// is in force (s 915), so stating it false changes nothing.
#[test]
fn an_election_makes_the_energy_supplement_quarterly_whatever_is_stated() {
    let whole = |relationship: &str, income: &str, stated: Value| {
        api::evaluate("age-pension", &case(relationship, income, stated)).unwrap()
    };
    for relationship in ["single", "couple"] {
        for income in ["0", "2526.00", "2680.00", "4200.00"] {
            for remote in [
                json!({}),
                json!({"remote_area": true, "remote_area_child": false}),
            ] {
                let elected = |quarterly: bool| {
                    let mut stated = remote.clone();
                    stated["pension_supplement_election"] = json!(true);
                    stated["quarterly_energy_supplement"] = json!(quarterly);
                    whole(relationship, income, stated)
                };
                assert_eq!(elected(false), elected(true), "{relationship} {income}");
            }
        }
    }
    let out = whole("single", "0", json!({"pension_supplement_election": true}));
    assert!(out["rates"].get("energy_supplement").is_none());
    let noted = |out: &Value| out["warnings"].to_string().contains("s 915");
    assert!(noted(&out));
    let quarterly = json!({"quarterly_energy_supplement": true});
    assert!(!noted(&whole("single", "0", quarterly)));
}

/// A single homeowner or couple on `date` with `assets` and no income.
fn with_assets(date: &str, year: &str, relationship: &str, assets: &str) -> Value {
    stating(
        before(date, year, relationship, true, ["0", "0", assets]),
        json!({}),
    )
}

#[test]
fn a_rate_above_nil_is_at_least_the_minimum_daily_rate() {
    // $745,750 and $1,121,000 are the cut-off points from 20 September 2026.
    for (relationship, assets, expected) in [
        ("single", "740000", "61.60"),
        ("single", "745500", "61.60"),
        ("single", "745749.99", "61.60"),
        ("single", "745750", "0.00"),
        ("couple", "1120500", "46.40"),
        ("couple", "1121000", "0.00"),
    ] {
        let input = with_assets("2026-10-01", "2026-27", relationship, assets);
        assert_eq!(rate(&input), expected, "{relationship} {assets}");
    }
    let out = api::evaluate(
        "age-pension",
        &with_assets("2026-10-01", "2026-27", "single", "740000"),
    )
    .unwrap();
    // 407,000 / 250 = 1,628 blocks: 1,237.70 - 1,628 x 19.50 / 26 = 16.70.
    assert_eq!(out["amounts"]["rate_before_minimum"], "16.70");
    assert_eq!(out["amounts"]["minimum_rate"], "61.60");
    assert_eq!(out["rates"]["minimum_pension_supplement"], "1235.00");
    // At and above the minimum nothing changes: 1,237.70 - 61.60 = 1,176.10
    // is income of 2,578.20, and 10 cents less income leaves 61.65.
    for (income, expected) in [("2578.20", "61.60"), ("2578.10", "61.65")] {
        let input = case("single", income, json!({}));
        let out = api::evaluate("age-pension", &input).unwrap();
        assert_eq!(out["amounts"]["rate"], expected);
        assert!(out["amounts"].get("minimum_rate").is_none(), "{income}");
        assert!(out["rates"].get("minimum_pension_supplement").is_none());
    }
    // 10 cents more income leaves 61.55, and the smallest rate above nil is
    // raised too.
    assert_eq!(rate(&case("single", "2578.30", json!({}))), "61.60");
    assert_eq!(rate(&case("single", "2701.39", json!({}))), "61.60");
}

#[test]
fn each_period_has_its_own_minimum_daily_rate() {
    // (1,185.60 + 366.60) / 26 and (894.40 + 275.60) / 26; then with 1,211.60
    // and 912.60; then with 1,235.00 and 930.80. The assets leave the last
    // $250 step above nil: 1,178.70 / 0.75 = 1,571.6 blocks over 321,500 and
    // 1,200.90 / 0.75 = 1,601.2 over it or over 333,000; for a couple each,
    // 888.50, 905.20 and 933.00 / 0.75 = 1,184.67, 1,206.93 and 1,244 blocks.
    for (date, relationship, assets, expected) in [
        ("2025-09-20", "single", 714_250, "59.70"),
        ("2026-03-19", "single", 714_250, "59.70"),
        ("2026-03-20", "single", 721_750, "60.70"),
        ("2026-09-19", "single", 733_250, "60.70"),
        ("2026-09-20", "single", 745_500, "61.60"),
        ("2027-03-19", "single", 745_500, "61.60"),
        ("2025-09-20", "couple", 1_073_500, "45.00"),
        ("2026-03-19", "couple", 1_073_500, "45.00"),
        ("2026-03-20", "couple", 1_084_500, "45.70"),
        ("2026-09-19", "couple", 1_102_000, "45.70"),
        ("2026-09-20", "couple", 1_120_500, "46.40"),
        ("2027-03-19", "couple", 1_120_500, "46.40"),
    ] {
        let year = if date < "2026-07-01" {
            "2025-26"
        } else {
            "2026-27"
        };
        let at = |assets: i32| rate(&with_assets(date, year, relationship, &assets.to_string()));
        assert_eq!(at(assets), expected, "{date} {relationship}");
        let block = if relationship == "couple" { 500 } else { 250 };
        assert_eq!(at(assets + block), "0.00", "{date} {relationship}");
    }
}

/// s 43(5AA)(c): no minimum on a day an election for a quarterly supplement
/// is in force, and quarterly energy supplement is payable only under one
/// (Social Security Act 1991 s 915).
#[test]
fn a_quarterly_election_leaves_the_minimum_daily_rate_out() {
    // (29,520.40 + 2,293.20) / 26 = 1,223.60 less (2,626 - 226) x 0.5.
    let quarterly = json!({"quarterly_energy_supplement": true});
    assert_eq!(rate(&case("single", "2626.00", quarterly)), "23.60");
    // 1,176.10 less (2,566 - 226) x 0.5.
    let elected = json!({"pension_supplement_election": true});
    assert_eq!(rate(&case("single", "2566.00", elected)), "6.10");
}

#[test]
fn the_armed_services_limit_is_above_the_minimum_daily_rate() {
    let limited = json!({"armed_services_payment": true, "rate_before_november_1986": false});
    assert_eq!(rate(&case("single", "2626.00", limited)), "61.60");
}

#[test]
fn quarterly_energy_supplement_leaves_module_c_out() {
    let quarterly = json!({"quarterly_energy_supplement": true});
    // (29,520.40 + 2,293.20) / 26 = 1,223.60; (22,253.40 + 1,729.00) / 26 = 922.40.
    assert_eq!(rate(&case("single", "0", quarterly.clone())), "1223.60");
    assert_eq!(rate(&case("couple", "0", quarterly)), "922.40");
    let both = json!({"quarterly_energy_supplement": true, "pension_supplement_election": true});
    // (29,520.40 + 2,293.20 - 1,235.00) / 26 = 1,176.10.
    assert_eq!(rate(&case("single", "0", both)), "1176.10");
}

#[test]
fn what_it_does_not_work_is_refused() {
    let refused = |stated: Value| code(&case("single", "0", stated));
    for stated in [
        json!({"underage_de_facto": true}),
        json!({"advance_deduction": true}),
        json!({"armed_services_payment": true, "rate_before_november_1986": true}),
        json!({"remote_area": true, "remote_area_child": true}),
        json!({"pension_supplement_election": true, "armed_services_payment": true,
               "rate_before_november_1986": false}),
    ] {
        assert_eq!(
            refused(stated.clone()),
            "age_pension.case_not_built",
            "{stated}"
        );
    }
    // A call that does not state the circumstances, or a needed one.
    let old = before("2026-10-01", "2026-27", "single", true, ["0", "0", "0"]);
    assert_eq!(code(&old), "age_pension.facts_not_stated");
    let mut unstated = case("single", "0", json!({"armed_services_payment": true}));
    assert_eq!(code(&unstated), "age_pension.facts_not_stated");
    unstated["facts"]["armed_services_payment"] = json!(false);
    unstated["facts"]
        .as_object_mut()
        .unwrap()
        .remove("remote_area");
    assert_eq!(code(&unstated), "age_pension.facts_not_stated");
    assert_eq!(refused(json!({"remote_area": "yes"})), "input.flag_invalid");
}

/// A child circumstance is read only under its parent; stated without it, it
/// is refused, true or false.
#[test]
fn a_child_circumstance_without_its_parent_is_refused() {
    for (stated, key, parent) in [
        (
            json!({"rate_before_november_1986": true}),
            "rate_before_november_1986",
            "armed_services_payment",
        ),
        (
            json!({"remote_area_child": false}),
            "remote_area_child",
            "remote_area",
        ),
    ] {
        let err =
            api::evaluate_coded("age-pension", &case("single", "0", stated.clone())).unwrap_err();
        assert_eq!(err.code, "input.field_unknown", "{stated}");
        assert_eq!(
            err.message,
            format!("facts: {key} is an input only where {parent} is true.")
        );
    }
}

/// The inputs whose results before the circumstances are kept in
/// `tests/data/age_pension_golden.jsonl`.
fn golden_inputs() -> Vec<Value> {
    let means = [
        ["0", "0", "0"],
        ["150.00", "120000.00", "400000.00"],
        ["900.00", "300000.00", "900000.00"],
        ["2626.00", "0", "0"],
        ["40.00", "80000.00", "520000.00"],
        ["0", "600000.00", "1200000.00"],
    ];
    let mut inputs = Vec::new();
    for (date, year) in [
        ("2025-09-20", "2025-26"),
        ("2026-03-20", "2025-26"),
        ("2026-07-01", "2026-27"),
        ("2026-10-01", "2026-27"),
    ] {
        for relationship in ["single", "couple"] {
            for homeowner in [true, false] {
                for m in means {
                    inputs.push(before(date, year, relationship, homeowner, m));
                }
            }
        }
    }
    inputs
}

/// The fields that describe the command rather than the result.
const DESCRIBED: [&str; 4] = ["engine_version", "scope", "sources", "source_checked"];

/// A result without the fields of [`DESCRIBED`].
fn result(input: &Value) -> Value {
    let mut out = api::evaluate("age-pension", input).unwrap();
    for described in DESCRIBED {
        assert!(out.as_object_mut().unwrap().remove(described).is_some());
    }
    out
}

/// Every result for an input outside the new rules is what it was before
/// them, but for the 4 the minimum daily rate has raised since.
/// `AA_GOLDEN_WRITE=<path>` writes the file.
#[test]
fn results_outside_the_new_rules_are_unchanged() {
    let inputs = golden_inputs();
    if let Ok(path) = std::env::var("AA_GOLDEN_WRITE") {
        let lines: Vec<String> = inputs
            .iter()
            .map(|i| result(&stating(i.clone(), json!({}))).to_string())
            .collect();
        std::fs::write(path, lines.join("\n") + "\n").unwrap();
        return;
    }
    let golden = include_str!("data/age_pension_golden.jsonl");
    let expected: Vec<Value> = golden
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(expected.len(), 96);
    for (input, expected) in inputs.into_iter().zip(&expected) {
        let now = result(&stating(input.clone(), json!({})));
        assert_eq!(&now, expected, "{input}");
    }
}
