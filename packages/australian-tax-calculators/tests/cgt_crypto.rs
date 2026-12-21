// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Capital gains and losses on crypto assets (ITAA 1997 ss 104-10, 104-20,
//! 104-25, 108-20, 110-25, 116-20 and 118-10, read on the ATO's legal database
//! on 29 November 2026) against the ATO's crypto asset pages read the same day:
//! Katrina's 2 swaps ('Crypto to crypto exchange or swap', last updated
//! 22 June 2026), Alex's chain split ('Crypto chain splits', 22 June 2026),
//! Alex's lost Ethereum ('Loss or theft of crypto assets', 22 June 2026), and
//! Bobbi's and Eloise's airdrops ('Staking rewards and airdrops', 19 August
//! 2026), with hand-worked cases for each rule
//! (docs/calculation-evidence.md#cgt-crypto).
use australian_tax_calculators::api;
use serde_json::{Value, json};

fn run(input: &Value) -> Value {
    let result = api::evaluate("cgt-crypto", input).unwrap();
    // derive gives the same result.
    let envelope = json!({"command": "cgt-crypto", "input": input});
    let doc = api::evaluate("derive", &envelope).unwrap();
    assert_eq!(doc["result"], result, "derive {input}");
    result
}

fn code(input: &Value) -> &'static str {
    api::evaluate_coded("cgt-crypto", input).unwrap_err().code
}

fn amount<'a>(result: &'a Value, key: &str) -> &'a str {
    result["amounts"][key].as_str().unwrap()
}

fn bought(id: &str, asset: &str, acquired: &str, units: &str, cost: &str) -> Value {
    json!({"parcel": id, "asset": asset, "acquired": acquired, "units": units,
           "how": "purchase", "acquisition_cost": cost, "incidental_costs": "0.00"})
}

fn sale(asset: &str, date: &str, units: &str, proceeds: &str) -> Value {
    json!({"event": "sale", "asset": asset, "date": date, "units": units,
           "capital_proceeds": proceeds, "incidental_costs": "0.00"})
}

fn facts(parcels: Value, disposals: Value) -> Value {
    json!({
        "entity": "individual", "identification": "first_in_first_out",
        "parcels": parcels, "disposals": disposals,
        "other_discount_capital_gains": "0.00", "other_capital_gains": "0.00",
        "other_capital_losses": "0.00", "prior_net_capital_losses": "0.00",
        "year": "2025-26", "scope_confirmed": true,
    })
}

/// A swap of `units` of Coin A on 15 November 2025 for 100 of `received`.
fn katrina(received: &str, value: &str) -> Value {
    facts(
        json!([bought("A1", "Coin A", "2025-07-05", "100", "15000.00")]),
        json!([{"event": "swap", "asset": "Coin A", "date": "2025-11-15", "units": "20",
                "capital_proceeds": value, "incidental_costs": "0.00",
                "received": {"parcel": "B1", "asset": received, "units": "100",
                             "acquisition_cost": value, "incidental_costs": "0.00"}}]),
    )
}

/// Katrina swaps 20 of her 100 Coin A, bought for $15,000, for 100 Coin B
/// worth $6,000: her capital proceeds are $6,000, and the 20 Coin A's cost
/// base of $3,000 leaves a $3,000 gain, held under 12 months. Coin B is held
/// from the swap at $6,000.
#[test]
fn katrina_swaps_coin_a_for_coin_b_at_its_market_value() {
    let r = run(&katrina("Coin B", "6000.00"));
    let m = &r["matches"][0];
    assert_eq!(m["capital_proceeds"], "6000.00");
    assert_eq!(m["cost_base"], "3000.00");
    assert_eq!(m["capital_gain"], "3000.00");
    assert!(m["event"].as_str().unwrap().contains("swap"));
    assert_eq!(amount(&r, "parcel_other_gains"), "3000.00");
    assert_eq!(amount(&r, "net_capital_gain"), "3000.00");
    assert_eq!(amount(&r, "ordinary_income"), "0.00");
    assert_eq!(
        r["holdings"],
        json!([
            {"parcel": "A1", "asset": "Coin A", "acquired": "2025-07-05", "units": "80",
             "cost_base": "12000.00", "reduced_cost_base": "12000.00"},
            {"parcel": "B1", "asset": "Coin B", "acquired": "2025-11-15", "units": "100",
             "cost_base": "6000.00", "reduced_cost_base": "6000.00"}
        ])
    );
    // The catalogue's example is this case.
    let catalogue = api::evaluate("worksheet-catalogue", &json!({})).unwrap();
    let mut example = catalogue["cgt_crypto"]["example"]["facts"].clone();
    example.as_object_mut().unwrap().remove("kind");
    example["scope_confirmed"] = json!(true);
    assert_eq!(example, katrina("Coin B", "6000.00"));
}

/// Coin D has no market value, so Katrina uses the $5,000 market value of the
/// 20 Coin A she gives: a $2,000 gain.
#[test]
fn katrina_values_an_unlisted_coin_by_what_she_gives() {
    let r = run(&katrina("Coin D", "5000.00"));
    assert_eq!(r["matches"][0]["capital_gain"], "2000.00");
    assert_eq!(r["holdings"][1]["cost_base"], "5000.00");
}

/// Alex received 10 Bitcoin Cash in the 1 August 2017 split at a nil cost
/// base and sells 2 on 2 March 2026 for $1,260: a discount capital gain of
/// $1,260, $630 after the discount.
#[test]
fn alex_sells_chain_split_coins_at_a_nil_cost_base() {
    let r = run(&facts(
        json!([{"parcel": "BCH", "asset": "Bitcoin Cash", "acquired": "2017-08-01",
                "units": "10", "how": "chain_split"}]),
        json!([sale("Bitcoin Cash", "2026-03-02", "2", "1260.00")]),
    ));
    assert_eq!(amount(&r, "parcel_discount_gains"), "1260.00");
    assert_eq!(amount(&r, "discount"), "630.00");
    assert_eq!(amount(&r, "net_capital_gain"), "630.00");
    assert_eq!(r["holdings"][0]["units"], "8");
    assert_eq!(r["holdings"][0]["cost_base"], "0.00");
}

/// Alex bought 2 Ethereum on 10 January 2025 for $2,672 and found on 21 May
/// 2026 that the private key was lost: a $2,672 capital loss in 2025-26, the
/// reduced cost base.
#[test]
fn alex_loses_a_private_key() {
    let r = run(&facts(
        json!([bought("E", "Ethereum", "2025-01-10", "2", "2672.00")]),
        json!([{"event": "lost_or_stolen", "asset": "Ethereum", "date": "2026-05-21",
                "units": "2", "capital_proceeds": "0.00", "incidental_costs": "0.00"}]),
    ));
    assert_eq!(r["matches"][0]["capital_loss"], "2672.00");
    assert!(
        r["matches"][0]["event"]
            .as_str()
            .unwrap()
            .starts_with("CGT event C1")
    );
    assert_eq!(amount(&r, "net_capital_loss"), "2672.00");
    assert_eq!(amount(&r, "net_capital_losses_carried_forward"), "2672.00");
}

/// Compensation above the cost base of a lost asset makes a capital gain.
#[test]
fn compensation_above_the_cost_base_is_a_gain() {
    let r = run(&facts(
        json!([bought("E", "Ethereum", "2025-01-10", "2", "2672.00")]),
        json!([{"event": "lost_or_stolen", "asset": "Ethereum", "date": "2026-05-21",
                "units": "2", "capital_proceeds": "3000.00", "incidental_costs": "0.00"}]),
    ));
    assert_eq!(r["matches"][0]["capital_gain"], "328.00");
    assert_eq!(amount(&r, "parcel_discount_gains"), "328.00");
}

/// Bobbi's 100,000 cooler coins, worth $0.001 each, are $100 of ordinary
/// income and have a cost base of $0.001 each; selling half (a fabricated
/// sale) uses $50 of it.
#[test]
fn bobbi_airdrop_for_services_is_income_and_sets_the_cost_base() {
    let r = run(&facts(
        json!([{"parcel": "CC", "asset": "cooler coin", "acquired": "2025-08-04",
                "units": "100000", "how": "income", "market_value": "100.00"}]),
        json!([sale("cooler coin", "2026-01-12", "50000", "80.00")]),
    ));
    assert_eq!(amount(&r, "ordinary_income"), "100.00");
    assert_eq!(r["matches"][0]["cost_base"], "50.00");
    assert_eq!(r["matches"][0]["capital_gain"], "30.00");
}

/// Eloise's 10,000 freebie coins at $0.05 are not income but cost $500, with
/// her costs of rectifying her wallet (fabricated at $20) added.
#[test]
fn eloise_airdrop_is_not_income_but_has_a_market_value_cost_base() {
    let r = run(&facts(
        json!([{"parcel": "F", "asset": "freebie coin", "acquired": "2025-09-09",
                "units": "10000", "how": "airdrop", "market_value": "500.00",
                "incidental_costs": "20.00"}]),
        json!([sale("freebie coin", "2026-04-01", "10000", "400.00")]),
    ));
    assert_eq!(amount(&r, "ordinary_income"), "0.00");
    assert_eq!(r["matches"][0]["capital_loss"], "120.00");
}

/// Income received before the year is not the year's ordinary income.
#[test]
fn only_the_years_staking_rewards_are_its_income() {
    let r = run(&facts(
        json!([
            {"parcel": "S1", "asset": "Coin S", "acquired": "2025-06-30", "units": "1",
             "how": "income", "market_value": "40.00", "incidental_costs": "1.00"},
            {"parcel": "S2", "asset": "Coin S", "acquired": "2025-07-01", "units": "1",
             "how": "income", "market_value": "60.00"}
        ]),
        json!([sale("Coin S", "2026-06-30", "2", "200.00")]),
    ));
    assert_eq!(amount(&r, "ordinary_income"), "60.00");
    // Neither is held 12 months, the day acquired and the event's not counted.
    assert_eq!(amount(&r, "parcel_discount_gains"), "0.00");
    assert_eq!(amount(&r, "parcel_other_gains"), "99.00");
    assert_eq!(amount(&r, "net_capital_gain"), "99.00");
}

fn personal(cost: &str, proceeds: &str) -> Value {
    let mut parcel = bought("P", "Coin P", "2025-08-01", "1", cost);
    parcel["personal_use"] = json!(true);
    run(&facts(
        json!([parcel]),
        json!([sale("Coin P", "2025-08-02", "1", proceeds)]),
    ))
}

/// A personal use asset's gain is disregarded where its first element is
/// $10,000 or less (s 118-10(3)), and its loss always (s 108-20(1)).
#[test]
fn personal_use_gains_and_losses_are_disregarded_up_to_the_limit() {
    let r = personal("10000.00", "10500.00");
    assert_eq!(r["matches"][0]["capital_gain"], "0.00");
    assert_eq!(r["matches"][0]["personal_use"]["disregarded"], "500.00");
    assert!(
        r["matches"][0]["personal_use"]["why"]
            .as_str()
            .unwrap()
            .contains("118-10(3)")
    );
    assert_eq!(amount(&r, "total_capital_gains"), "0.00");
    let r = personal("10000.01", "10500.00");
    assert_eq!(r["matches"][0]["capital_gain"], "499.99");
    assert_eq!(r["matches"][0]["personal_use"], Value::Null);
    let r = personal("20000.00", "15000.00");
    assert_eq!(r["matches"][0]["capital_loss"], "0.00");
    assert_eq!(r["matches"][0]["personal_use"]["disregarded"], "5000.00");
    assert_eq!(amount(&r, "capital_losses"), "0.00");
    // Neither gain nor loss: nothing to disregard.
    let r = personal("100.00", "100.00");
    assert_eq!(r["matches"][0]["personal_use"], Value::Null);
}

/// An original asset no chain continues ends in CGT event C2: its whole
/// reduced cost base is a loss, as Ming's $8,300 is (2018-19, out of the
/// years worked, so the figures are his on a 2025-26 day).
#[test]
fn an_abandoned_original_ends_in_c2() {
    let r = run(&facts(
        json!([bought("M", "Bitcoin Cash", "2025-04-06", "10", "8300.00")]),
        json!([{"event": "chain_split_ended", "asset": "Bitcoin Cash", "date": "2025-11-15",
                "units": "10", "capital_proceeds": "0.00", "incidental_costs": "0.00"}]),
    ));
    assert_eq!(r["matches"][0]["capital_loss"], "8300.00");
    assert!(
        r["matches"][0]["event"]
            .as_str()
            .unwrap()
            .starts_with("CGT event C2")
    );
    assert!(r["matches"][0]["event"].as_str().unwrap().len() > 20);
}

/// A swap's received parcel can be sold later the same day when the swap is
/// listed first, and selected identification picks crypto parcels.
#[test]
fn a_swapped_parcel_sells_after_the_swap_and_parcels_can_be_selected() {
    let mut input = katrina("Coin B", "6000.00");
    input["disposals"]
        .as_array_mut()
        .unwrap()
        .push(sale("Coin B", "2025-11-15", "50", "3100.00"));
    let r = run(&input);
    assert_eq!(r["matches"][1]["capital_gain"], "100.00");
    input["identification"] = json!("selected");
    input["disposals"][0]["parcels"] = json!([{"parcel": "A1", "units": "20"}]);
    input["disposals"][1]["parcels"] = json!([{"parcel": "B1", "units": "50"}]);
    assert_eq!(run(&input)["matches"][1]["capital_gain"], "100.00");
}

/// A company makes no discount capital gain on crypto either.
#[test]
fn a_company_gets_no_discount() {
    let mut input = facts(
        json!([{"parcel": "BCH", "asset": "Bitcoin Cash", "acquired": "2017-08-01",
                "units": "10", "how": "chain_split"}]),
        json!([sale("Bitcoin Cash", "2026-03-02", "2", "1260.00")]),
    );
    input["entity"] = json!("company");
    let r = run(&input);
    assert_eq!(amount(&r, "parcel_other_gains"), "1260.00");
    assert_eq!(amount(&r, "net_capital_gain"), "1260.00");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn refuses_bad_facts() {
    let base = katrina("Coin B", "6000.00");
    let with = |path: &[&str], value: Value| {
        let mut input = base.clone();
        let mut at = &mut input;
        for key in &path[..path.len() - 1] {
            at = match key.parse::<usize>() {
                Ok(i) => &mut at[i],
                Err(_) => &mut at[*key],
            };
        }
        at[path[path.len() - 1]] = value;
        code(&input)
    };
    assert_eq!(
        with(&["parcels", "0", "how"], json!("mined")),
        "cgt_parcels.fact_invalid"
    );
    assert_eq!(
        with(&["disposals", "0", "event"], json!("gift")),
        "cgt_parcels.fact_invalid"
    );
    assert_eq!(
        with(&["disposals", "0", "received"], json!([])),
        "cgt_parcels.fact_invalid"
    );
    assert_eq!(
        with(&["parcels", "0", "personal_use"], json!("yes")),
        "cgt_parcels.fact_invalid"
    );
    assert_eq!(
        with(&["disposals", "0", "received", "parcel"], json!("A1")),
        "cgt_parcels.fact_conflict"
    );
    assert_eq!(
        with(
            &["disposals", "0", "received", "acquired"],
            json!("2025-11-15")
        ),
        "input.field_unknown"
    );
    assert_eq!(
        with(&["entity"], json!("partnership")),
        "cgt_parcels.entity_invalid"
    );
    assert_eq!(with(&["parcels"], json!([])), "cgt_parcels.list_invalid");
    assert_eq!(with(&["disposals"], json!({})), "cgt_parcels.list_invalid");
    assert_eq!(
        with(&["disposals", "0", "date"], json!("2026-07-01")),
        "cgt_parcels.fact_conflict"
    );
    assert_eq!(
        with(&["disposals", "0", "units"], json!("101")),
        "cgt_parcels.units_not_held"
    );
    assert_eq!(with(&["year"], json!("2027-28")), "period.unsupported");
    assert_eq!(
        with(&["scope_confirmed"], json!(false)),
        "scope.not_confirmed"
    );
    // A swap with no received parcel, and a chain split with a cost.
    let mut input = base.clone();
    input["disposals"][0]
        .as_object_mut()
        .unwrap()
        .remove("received");
    assert_eq!(code(&input), "cgt_parcels.fact_missing");
    let mut input = facts(
        json!([{"parcel": "C", "asset": "Coin C", "acquired": "2017-08-01", "units": "1",
                "how": "chain_split", "acquisition_cost": "1.00"}]),
        json!([sale("Coin C", "2026-01-05", "1", "1.00")]),
    );
    assert_eq!(code(&input), "input.field_unknown");
    // A sale given a received parcel.
    input["parcels"][0]
        .as_object_mut()
        .unwrap()
        .remove("acquisition_cost");
    input["disposals"][0]["received"] = json!({});
    assert_eq!(code(&input), "input.field_unknown");
}

/// A sale of the received coin listed before the swap on the same day would
/// take units not yet held.
#[test]
fn refuses_a_sale_of_swapped_units_listed_before_the_swap() {
    let mut input = katrina("Coin B", "6000.00");
    input["disposals"]
        .as_array_mut()
        .unwrap()
        .insert(0, sale("Coin B", "2025-11-15", "50", "3100.00"));
    let error = api::evaluate_coded("cgt-crypto", &input).unwrap_err();
    assert_eq!(error.code, "cgt_parcels.fact_conflict");
    assert!(error.message.contains("list the swap first"));
}
