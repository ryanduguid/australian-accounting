// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The first home owner grant in the 8 states and territories against the
//! 26 cases of the site's grant page (ryanduguid.github.io
//! `_data/calculator_cases.json`, `first-home-owner-grant`, checked 23
//! November 2026, copied to `tests/data/first_home_owner_grant_page_cases.json`)
//! and each First Home Owner Grant Act as read on 23 December 2026
//! (docs/calculation-evidence.md#first-home-owner-grant).
use australian_tax_calculators::api;
use serde_json::{Value, json};

const PAGE: &str = include_str!("data/first_home_owner_grant_page_cases.json");
const ALL: [&str; 4] = ["person", "citizen", "first_home", "residence"];

fn run(input: &Value) -> Value {
    api::evaluate("first-home-owner-grant", input).unwrap()
}

fn code(input: &Value) -> &'static str {
    api::evaluate_coded("first-home-owner-grant", input)
        .unwrap_err()
        .code
}

/// The financial year holding an ISO date.
fn year_of(date: &str) -> String {
    let y: i32 = date[..4].parse().unwrap();
    let start = if &date[5..7] >= "07" { y } else { y - 1 };
    format!("{start}-{:02}", (start + 1) % 100)
}

/// A case with the 4 eligibility facts and the `extra` facts stated.
fn case(place: &str, date: &str, home: &str, value: u64, extra: &[&str]) -> Value {
    let facts: serde_json::Map<String, Value> = ALL
        .iter()
        .chain(extra)
        .map(|f| ((*f).to_owned(), json!(true)))
        .collect();
    json!({
        "jurisdiction": place, "contract_date": date, "home": home,
        "total_value": value.to_string(), "facts": facts,
        "year": year_of(date), "scope_confirmed": true,
    })
}

fn with(mut input: Value, changes: Value) -> Value {
    for (key, value) in changes.as_object().unwrap() {
        if value == "remove" {
            input.as_object_mut().unwrap().remove(key);
        } else {
            input[key] = value.clone();
        }
    }
    input
}

fn grant(input: &Value) -> (String, String) {
    let out = run(input);
    (
        out["amounts"]["grant"].as_str().unwrap().to_owned(),
        out["reason"].as_str().unwrap().to_owned(),
    )
}

/// The page's call as the command's input: the page's `AU-NSW` is `nsw`,
/// and its fact names are the command's shorter ones.
fn from_page(call: &Value) -> Value {
    let names = [
        ("person", "person"),
        ("citizen", "citizen"),
        ("first", "first_home"),
        ("residence", "residence"),
        ("contract", "building_contract"),
        ("nt", "nt_no_replacement"),
        ("tas", "tas_conditions"),
    ];
    let facts: serde_json::Map<String, Value> = names
        .iter()
        .map(|(page, ours)| ((*ours).to_owned(), call["facts"][page].clone()))
        .collect();
    let date = call["date"].as_str().unwrap();
    let mut input = json!({
        "jurisdiction": call["place"].as_str().unwrap()[3..].to_lowercase(),
        "contract_date": date, "home": call["home"], "total_value": call["value"],
        "facts": facts, "year": year_of(date), "scope_confirmed": true,
    });
    if let Some(north) = call.get("north") {
        input["north_of_26th"] = north.clone();
    }
    input
}

#[test]
fn the_page_cases_agree() {
    let page: Value = serde_json::from_str(PAGE).unwrap();
    let rows = page["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 26);
    for row in rows {
        let input = from_page(&row["call"][0]);
        let name = row["case"].as_str().unwrap();
        if name == "A contract after the day the rules were read is not covered" {
            // The page refuses it; the command calculates and may warn.
            assert_eq!(grant(&input).0, "10000.00", "{name}");
        } else if name.starts_with("A value below the grant outside Queensland") {
            // The page refuses it; NSW s 18(4) gives the consideration.
            assert_eq!(grant(&input).0, "5000.00", "{name}");
        } else if row.get("refused").is_some() {
            assert!(
                api::evaluate("first-home-owner-grant", &input).is_err(),
                "{name}"
            );
        } else {
            let (amount, reason) = grant(&input);
            let want = &row["result"];
            assert_eq!(amount, format!("{}.00", want["grant"]), "{name}");
            assert_eq!(reason, want["reason"].as_str().unwrap_or(""), "{name}");
        }
    }
}

#[test]
fn the_page_refusals_have_their_reasons() {
    for (input, want) in [
        (
            case("wa", "2026-08-01", "bought", 500_000, &[]),
            "first_home_owner_grant.location_needed",
        ),
        (
            case("qld", "2025-10-01", "built", 120_000, &[]),
            "first_home_owner_grant.fact_needed",
        ),
        (
            case("nt", "2026-09-01", "bought", 600_000, &[]),
            "first_home_owner_grant.fact_needed",
        ),
        (
            case("nsw", "2025-06-30", "bought", 500_000, &[]),
            "period.unsupported",
        ),
        (
            case("nsw", "2027-07-01", "bought", 500_000, &[]),
            "period.unsupported",
        ),
        (
            with(
                case("nsw", "2026-08-01", "bought", 500_000, &[]),
                json!({"facts": {"person": true, "citizen": true, "first_home": true}}),
            ),
            "first_home_owner_grant.facts_not_stated",
        ),
    ] {
        assert_eq!(code(&input), want, "{input}");
    }
}

#[test]
fn the_messages_follow_the_page() {
    let refused = |input: Value| {
        api::evaluate_coded("first-home-owner-grant", &input)
            .unwrap_err()
            .message
    };
    assert_eq!(
        refused(case("qld", "2025-10-01", "built", 120_000, &[])),
        "Not computed: the Queensland grant for this home needs another fact stated: the building contract price is at least the grant."
    );
    assert_eq!(
        refused(with(
            case("nsw", "2026-08-01", "bought", 500_000, &[]),
            json!({"facts": {"citizen": true, "first_home": true}}),
        )),
        "Not computed: the grant needs every eligibility fact stated; not stated: every applicant is a person aged 18 or over; the residence requirement will be met."
    );
    assert_eq!(
        refused(case(
            "qld",
            "2025-10-01",
            "built",
            20_000,
            &["building_contract"]
        )),
        "Not computed: a total value below the $30,000 grant cannot hold a building contract price of at least the grant."
    );
}

/// A contract made after the last read is calculated, with one more warning
/// that names the day and the jurisdiction's page; on that day there is none.
#[test]
fn a_contract_after_the_last_read_warns_and_calculates() {
    for (place, page) in [
        ("nsw", "Revenue NSW, 'First Home Owner (New Homes) Grant'"),
        (
            "vic",
            "SRO Victoria, 'Understanding the First Home Owner Grant'",
        ),
        (
            "qld",
            "Queensland Revenue Office, 'First home owner grant eligibility'",
        ),
        (
            "wa",
            "Department of Treasury and Finance, 'About the first home owner grant'",
        ),
        ("sa", "RevenueSA, 'Grant details'"),
        ("tas", "SRO Tasmania, 'First Home Owner Grant eligibility'"),
        ("act", "ACT Revenue Office, 'First Home Owner Grant'"),
        ("nt", "NT Government, 'Buy or build a new home'"),
    ] {
        let on = |date: &str| {
            let facts = ["nt_no_replacement", "tas_conditions"];
            let mut input = case(place, date, "bought", 500_000, &facts);
            if place == "wa" {
                input["north_of_26th"] = json!(false);
            }
            run(&input)
        };
        let (read, after) = (on("2026-12-23"), on("2026-12-24"));
        assert_eq!(read["source_checked"], "2026-12-23");
        assert_eq!(read["warnings"], on("2026-08-01")["warnings"], "{place}");
        assert_eq!(after["amounts"], read["amounts"], "{place}");
        let mut warnings = read["warnings"].as_array().unwrap().clone();
        warnings.push(json!(format!(
            "2026-12-24 is after 2026-12-23, when the rules were last read: check {page} for a change since, and do not use this result if a figure or rule it applies has changed."
        )));
        assert_eq!(after["warnings"], json!(warnings), "{place}");
        assert_eq!(on("2027-06-30")["amounts"], read["amounts"], "{place}");
    }
}

/// Each jurisdiction's amount and cap at its edges, with the cap shown.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn caps_and_amounts() {
    let built =
        |place: &str, value| case(place, "2026-08-01", "built", value, &["building_contract"]);
    let wa_south = |date: &str, value| {
        with(
            case("wa", date, "bought", value, &[]),
            json!({"north_of_26th": false}),
        )
    };
    for (input, want, cap) in [
        (built("nsw", 750_000), "10000.00", "up to $750,000"),
        (built("nsw", 750_001), "0.00", "up to $750,000"),
        (built("vic", 750_000), "10000.00", "up to $750,000"),
        (built("qld", 749_999), "30000.00", "under $750,000"),
        (built("qld", 750_000), "0.00", "under $750,000"),
        (
            wa_south("2026-05-06", 750_000),
            "10000.00",
            "up to $750,000",
        ),
        (wa_south("2026-05-06", 750_001), "0.00", "up to $750,000"),
        (
            wa_south("2026-05-07", 800_000),
            "10000.00",
            "up to $800,000",
        ),
        (wa_south("2026-05-07", 800_001), "0.00", "up to $800,000"),
        (
            with(
                wa_south("2026-05-06", 1_000_001),
                json!({"north_of_26th": true}),
            ),
            "0.00",
            "up to $1,000,000",
        ),
        (built("sa", 3_000_000), "15000.00", "none"),
        (
            case(
                "nt",
                "2026-08-01",
                "built",
                900_000,
                &["building_contract", "nt_no_replacement"],
            ),
            "50000.00",
            "none",
        ),
        (
            case("act", "2026-08-01", "built", 600_000, &[]),
            "0.00",
            "none",
        ),
    ] {
        let out = run(&input);
        assert_eq!(out["amounts"]["grant"], want, "{input}");
        assert_eq!(out["cap"], cap, "{input}");
    }
}

#[test]
fn the_result_names_its_rule_and_residence() {
    let out = run(&case("nsw", "2026-08-01", "bought", 600_000, &[]));
    assert_eq!(out["calculation"], "first_home_owner_grant");
    assert_eq!(out["period"], "2026-27");
    assert_eq!(out["jurisdiction"], "New South Wales");
    assert_eq!(out["contract_date"], "2026-08-01");
    assert_eq!(
        out["residence_requirement"],
        "at least one applicant occupies the home as their principal place of residence for a continuous period of at least 12 months, starting within 12 months after completion of the transaction (s 12(1) and (6))"
    );
    let act = "First Home Owner Grant and Shared Equity Act 2000 (NSW)";
    assert!(out["rule"].as_str().unwrap().starts_with(act));
    let quote = &out["source_quotes"][0]["provision"];
    assert!(quote.as_str().unwrap().starts_with(act), "{quote}");
    assert!(!out.to_string().contains("could not be read"), "{out}");
    let act = run(&case("act", "2025-07-01", "bought", 600_000, &[]));
    assert_eq!(
        act["reason"],
        "the Australian Capital Territory has paid none since 1 July 2019"
    );
    assert_eq!(act["residence_requirement"], "none, as no grant is paid");
    let tas = run(&case(
        "tas",
        "2026-07-01",
        "bought",
        400_000,
        &["tas_conditions"],
    ));
    assert!(tas["rule"].as_str().unwrap().contains("s 18M"));
}

/// Where an Act read on 23 December 2026 gives what the page does not.
#[test]
fn the_acts_where_the_page_refuses_or_pays_nil() {
    let nt = |date, home, value| case("nt", date, home, value, &["nt_no_replacement"]);
    // NT s 13(1)(a)(iii) and s 18(3D)(b): an established home from 1 October
    // 2024 to 30 September 2025; s 13(1)(a)(iv): a new home only after.
    assert_eq!(
        grant(&nt("2025-09-30", "established", 500_000)).0,
        "10000.00"
    );
    assert_eq!(
        grant(&nt("2025-10-01", "established", 500_000)),
        ("0.00".into(), "the grant is for a new home only".into())
    );
    assert_eq!(grant(&nt("2025-07-01", "bought", 500_000)).0, "50000.00");
    // The lesser of the consideration and the amount: NSW s 18(4), Vic
    // s 18(1A), WA s 19(2CA), NT s 18(1).
    let lesser = "the grant cannot be more than the consideration";
    for input in [
        case("nsw", "2026-01-01", "bought", 8_000, &[]),
        case("vic", "2026-01-01", "bought", 8_000, &[]),
        with(
            case("wa", "2026-01-01", "bought", 8_000, &[]),
            json!({"north_of_26th": true}),
        ),
        nt("2026-01-01", "bought", 8_000),
        nt("2025-08-01", "established", 8_000),
    ] {
        assert_eq!(grant(&input), ("8000.00".into(), lesser.into()), "{input}");
    }
    // Vic s 13(1A) and (7)(b): the cap is on the building work alone.
    assert_eq!(
        code(&case(
            "vic",
            "2026-01-01",
            "built",
            750_001,
            &["building_contract"]
        )),
        "first_home_owner_grant.value_basis"
    );
    assert_eq!(
        grant(&case("vic", "2026-01-01", "bought", 750_001, &[])),
        ("0.00".into(), "the value is over the Victoria cap".into())
    );
}

/// Qld s 5(6) to (8) and WA s 14AC test a value that can differ from the
/// consideration, which still limits the grant (Qld s 20(1), WA s 19(2CA)).
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn the_cap_value_is_kept_apart_from_the_consideration() {
    let lesser = "the grant cannot be more than the consideration";
    let qld = |home, value, cap: u64| {
        with(
            case("qld", "2026-08-01", home, value, &["building_contract"]),
            json!({"cap_value": cap.to_string()}),
        )
    };
    let wa = |value, cap: u64| {
        with(
            case("wa", "2026-08-01", "bought", value, &[]),
            json!({"north_of_26th": false, "cap_value": cap.to_string()}),
        )
    };
    // A value above the price raises no grant above the consideration.
    assert_eq!(
        grant(&qld("bought", 20_000, 100_000)),
        ("20000.00".into(), lesser.into())
    );
    assert_eq!(
        grant(&wa(5_000, 100_000)),
        ("5000.00".into(), lesser.into())
    );
    // Qld s 5(7): a price under $750,000 on a home and land valued at
    // $750,000 or more.
    assert_eq!(
        grant(&qld("bought", 700_000, 750_000)),
        ("0.00".into(), "the value is $750,000 or more".into())
    );
    assert_eq!(grant(&qld("bought", 700_000, 749_999)).0, "30000.00");
    // A home bought is tested on the greater of the price and the value
    // (Qld s 5(6) and (7); WA s 14AC).
    assert_eq!(grant(&qld("bought", 750_000, 600_000)).0, "0.00");
    assert_eq!(grant(&wa(800_001, 700_000)).0, "0.00");
    assert_eq!(
        grant(&wa(700_000, 800_001)),
        (
            "0.00".into(),
            "the value is over the Western Australia cap".into()
        )
    );
    assert_eq!(grant(&wa(700_000, 800_000)).0, "10000.00");
    // A Queensland home built is tested on the contract and the land's value
    // alone, not its price (s 5(8)).
    assert_eq!(grant(&qld("built", 760_000, 740_000)).0, "30000.00");
    assert_eq!(grant(&qld("built", 700_000, 750_000)).0, "0.00");
    let wa_built = |value, cap: Option<u64>, extra: &[&str]| {
        let mut input = with(
            case("wa", "2026-08-01", "built", value, extra),
            json!({"north_of_26th": false}),
        );
        if let Some(cap) = cap {
            input["cap_value"] = json!(cap.to_string());
        }
        input
    };
    let contract = &["building_contract"];
    // Western Australia counts the land at the greater of the 2 (s 14AC).
    assert_eq!(grant(&wa_built(820_000, Some(800_000), contract)).0, "0.00");
    assert_eq!(grant(&wa_built(700_000, Some(800_001), contract)).0, "0.00");
    // A home built is paid only on the stated fact that the building
    // contract's consideration is at least the grant, so the land in
    // total_value never stands in for it (Qld s 20(1), WA s 19(2CA)).
    assert_eq!(
        code(&wa_built(500_000, None, &[])),
        "first_home_owner_grant.fact_needed"
    );
    assert_eq!(grant(&wa_built(500_000, None, contract)).0, "10000.00");
    // Without it, the value tested is total_value, as on the page.
    assert_eq!(
        grant(&case("qld", "2026-08-01", "bought", 20_000, &[])),
        ("20000.00".into(), lesser.into())
    );
}

/// NSW s 13B(1) and (2): the cap tests the greater of the price and the
/// unencumbered value of a home bought, or of the land for a home built.
#[test]
fn the_nsw_cap_tests_the_greater_of_the_price_and_the_value() {
    let nsw = |home, value, cap: u64| {
        run(&with(
            case("nsw", "2026-12-24", home, value, &["building_contract"]),
            json!({"cap_value": cap.to_string()}),
        ))
    };
    for (home, value, cap, want) in [
        ("bought", 590_000, 650_000, "0.00"),
        ("bought", 590_000, 600_001, "0.00"),
        ("bought", 590_000, 600_000, "10000.00"),
        ("bought", 600_001, 500_000, "0.00"),
        ("bought", 5_000, 100_000, "5000.00"),
        ("built", 700_000, 760_000, "0.00"),
        ("built", 700_000, 750_000, "10000.00"),
        ("built", 750_001, 740_000, "0.00"),
    ] {
        let out = nsw(home, value, cap);
        assert_eq!(out["amounts"]["grant"], want, "{home} {value} {cap}");
        assert!(!out["warnings"].to_string().contains("cap_value"), "{out}");
    }
    assert_eq!(
        nsw("bought", 590_000, 650_000)["reason"],
        "the value is over the New South Wales cap"
    );
}

/// For a home built, the land counts at the greater of its price and its
/// unencumbered value in New South Wales (s 13B(2)) and Western Australia
/// (s 14AC(2), from 22 October 2026 s 14AC(5)), and at its unencumbered value
/// alone in Queensland (s 5(8)).
#[test]
fn a_built_home_is_tested_on_the_value_its_act_gives_the_land() {
    for (place, date, total, cap, want) in [
        ("wa", "2026-08-01", 800_000, 700_000, "10000.00"),
        ("wa", "2026-08-01", 800_001, 700_000, "0.00"),
        ("wa", "2026-08-01", 700_000, 800_000, "10000.00"),
        ("wa", "2026-08-01", 700_000, 800_001, "0.00"),
        ("wa", "2026-10-21", 800_001, 700_000, "0.00"),
        ("wa", "2026-10-22", 800_000, 700_000, "10000.00"),
        ("wa", "2026-10-22", 800_001, 700_000, "0.00"),
        ("wa", "2026-10-22", 700_000, 800_001, "0.00"),
        ("nsw", "2026-08-01", 750_000, 700_000, "10000.00"),
        ("nsw", "2026-08-01", 750_001, 700_000, "0.00"),
        ("nsw", "2026-08-01", 700_000, 750_000, "10000.00"),
        ("nsw", "2026-08-01", 700_000, 750_001, "0.00"),
        ("qld", "2026-08-01", 760_000, 749_999, "30000.00"),
        ("qld", "2026-08-01", 760_000, 750_000, "0.00"),
        ("qld", "2026-08-01", 700_000, 749_999, "30000.00"),
        ("qld", "2026-08-01", 700_000, 750_000, "0.00"),
    ] {
        let mut input = with(
            case(place, date, "built", total, &["building_contract"]),
            json!({"cap_value": cap.to_string()}),
        );
        if place == "wa" {
            input["north_of_26th"] = json!(false);
        }
        assert_eq!(grant(&input).0, want, "{place} {date} {total} {cap}");
    }
}

/// The warning that `input` gives no `cap_value`, if its result has one.
fn unvalued(input: &Value) -> Option<String> {
    let out = run(input);
    let mut warnings = out["warnings"].as_array().unwrap().iter();
    let found = warnings.find_map(|w| w.as_str().filter(|w| w.contains("cap_value")));
    found.map(str::to_owned)
}

/// A New South Wales grant worked without the value its cap tests says so; a
/// nil result and the jurisdictions that test no value do not: Victoria caps
/// the consideration (s 13(1A)), and the others have no cap.
#[test]
fn a_nsw_grant_without_the_value_warns() {
    let warned = |place: &str, home: &str, value| {
        let facts = match place {
            "nt" => &["building_contract", "nt_no_replacement"][..],
            "tas" => &["building_contract", "tas_conditions"],
            _ => &["building_contract"],
        };
        unvalued(&case(place, "2026-08-01", home, value, facts))
    };
    assert_eq!(
        warned("nsw", "bought", 590_000).unwrap(),
        "cap_value was not given, so the cap was tested on total_value alone. It applies to the greater of the price and the property's unencumbered value on the contract date (First Home Owner Grant and Shared Equity Act 2000 (NSW) s 13B(1)(a)): no grant is payable if that value is over $600,000."
    );
    assert_eq!(
        warned("nsw", "built", 700_000).unwrap(),
        "cap_value was not given, so the cap was tested on total_value alone. It applies to the building contract plus the greater of the land's price and its unencumbered value on the contract date (First Home Owner Grant and Shared Equity Act 2000 (NSW) s 13B(1)(b) and (2)): no grant is payable if that total is over $750,000."
    );
    for (place, home, value) in [
        ("nsw", "bought", 600_001),
        ("nsw", "established", 500_000),
        ("vic", "bought", 500_000),
        ("sa", "bought", 500_000),
        ("tas", "bought", 500_000),
        ("act", "bought", 500_000),
        ("nt", "bought", 500_000),
    ] {
        assert_eq!(warned(place, home, value), None, "{place} {home}");
    }
}

/// So does a Queensland grant (s 5(6) to (8)).
#[test]
fn a_qld_grant_without_the_value_warns() {
    let qld = |home, value| case("qld", "2026-08-01", home, value, &["building_contract"]);
    assert_eq!(
        unvalued(&qld("bought", 740_000)).unwrap(),
        "cap_value was not given, so the cap was tested on total_value alone. It applies to the greater of the price and the unencumbered value of the home and land on the contract date (First Home Owner Grant and Other Home Owner Grants Act 2000 (Qld) s 5(6) and (7)): no grant is payable if that value is $750,000 or more."
    );
    assert_eq!(
        unvalued(&qld("built", 740_000)).unwrap(),
        "cap_value was not given, so the cap was tested on total_value alone. It applies to the building contract plus the land's unencumbered value on the contract date (First Home Owner Grant and Other Home Owner Grants Act 2000 (Qld) s 5(8)): no grant is payable if that total is $750,000 or more."
    );
    assert_eq!(unvalued(&qld("bought", 750_000)), None);
    let valued = with(qld("bought", 740_000), json!({"cap_value": "745000"}));
    assert_eq!(unvalued(&valued), None);
}

/// So does a Western Australian grant (s 14AC), at the cap for the contract
/// date and the home's location.
#[test]
fn a_wa_grant_without_the_value_warns() {
    let wa = |date, home, north: bool| {
        let input = case("wa", date, home, 740_000, &["building_contract"]);
        with(input, json!({"north_of_26th": north}))
    };
    let bought = |date, north| unvalued(&wa(date, "bought", north)).unwrap();
    assert_eq!(
        bought("2026-08-01", false),
        "cap_value was not given, so the cap was tested on total_value alone. It applies to the greater of the price and the property's unencumbered value on the contract date (First Home Owner Grant Act 2000 (WA) s 14AC): no grant is payable if that value is over $800,000."
    );
    assert!(bought("2026-05-06", false).ends_with("is over $750,000."));
    assert!(bought("2026-08-01", true).ends_with("is over $1,000,000."));
    assert_eq!(
        unvalued(&wa("2026-08-01", "built", false)).unwrap(),
        "cap_value was not given, so the cap was tested on total_value alone. It applies to the building contract plus the greater of the land's price and its unencumbered value (First Home Owner Grant Act 2000 (WA) s 14AC): no grant is payable if that total is over $800,000."
    );
    let valued = with(
        wa("2026-08-01", "bought", false),
        json!({"cap_value": "745000"}),
    );
    assert_eq!(unvalued(&valued), None);
}

#[test]
fn established_homes_get_nothing_without_their_facts() {
    for place in ["nsw", "vic", "qld", "sa", "tas"] {
        let out = run(&case(place, "2026-01-01", "established", 500_000, &[]));
        assert_eq!(out["amounts"]["grant"], "0.00", "{place}");
        assert_eq!(out["reason"], "the grant is for a new home only", "{place}");
    }
    assert_eq!(
        code(&case("nt", "2025-08-01", "established", 500_000, &[])),
        "first_home_owner_grant.fact_needed"
    );
}

#[test]
fn tasmania_needs_its_conditions_and_changes_on_1_july_2026() {
    assert_eq!(
        code(&case("tas", "2026-01-01", "bought", 400_000, &[])),
        "first_home_owner_grant.fact_needed"
    );
    let tas = |date| case("tas", date, "bought", 400_000, &["tas_conditions"]);
    assert_eq!(grant(&tas("2025-07-01")).0, "30000.00");
    assert_eq!(grant(&tas("2026-06-30")).0, "30000.00");
    assert_eq!(grant(&tas("2026-07-01")).0, "20000.00");
    assert_eq!(grant(&tas("2026-11-22")).0, "20000.00");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn refusals() {
    let base = case("nsw", "2026-08-01", "bought", 600_000, &[]);
    for (changes, want) in [
        (
            json!({"jurisdiction": "AU-NSW"}),
            "first_home_owner_grant.jurisdiction_invalid",
        ),
        (
            json!({"jurisdiction": 1}),
            "first_home_owner_grant.jurisdiction_invalid",
        ),
        (
            json!({"home": "renovated"}),
            "first_home_owner_grant.home_invalid",
        ),
        (
            json!({"contract_date": "2026-8-1"}),
            "first_home_owner_grant.date_invalid",
        ),
        (
            json!({"contract_date": "2026-02-30"}),
            "first_home_owner_grant.date_invalid",
        ),
        (
            json!({"contract_date": "2025-08-01"}),
            "first_home_owner_grant.date_invalid",
        ),
        (
            json!({"contract_date": 20_260_801}),
            "first_home_owner_grant.date_invalid",
        ),
        (json!({"year": "2024-25"}), "period.unsupported"),
        (json!({"scope_confirmed": false}), "scope.not_confirmed"),
        (
            json!({"facts": [true]}),
            "first_home_owner_grant.facts_invalid",
        ),
        (json!({"facts": {"person": "yes"}}), "input.flag_invalid"),
        (json!({"facts": {"spouse": true}}), "input.field_unknown"),
        (
            json!({"total_value": "0"}),
            "first_home_owner_grant.value_invalid",
        ),
        (
            json!({"total_value": "1000000001"}),
            "first_home_owner_grant.value_invalid",
        ),
        (
            json!({"total_value": "600000.50"}),
            "input.amount_not_whole_dollars",
        ),
        (json!({"total_value": "-1"}), "input.amount_invalid"),
        (json!({"north_of_26th": false}), "input.field_unknown"),
        (json!({"total_value": "remove"}), "input.missing_field"),
        (json!({"suburb": "Parramatta"}), "input.field_unknown"),
    ] {
        assert_eq!(
            code(&with(base.clone(), changes.clone())),
            want,
            "{changes}"
        );
    }
    assert_eq!(
        code(&with(
            case("wa", "2026-08-01", "bought", 600_000, &[]),
            json!({"north_of_26th": "north"}),
        )),
        "input.flag_invalid"
    );
    for place in ["vic", "sa", "tas", "act", "nt"] {
        let input = with(
            case(place, "2026-08-01", "bought", 600_000, &[]),
            json!({"cap_value": "700000"}),
        );
        assert_eq!(code(&input), "input.field_unknown", "{place}");
    }
    let qld = case("qld", "2026-08-01", "bought", 600_000, &[]);
    for (cap, want) in [
        ("0", "first_home_owner_grant.value_invalid"),
        ("1000000001", "first_home_owner_grant.value_invalid"),
        ("700000.50", "input.amount_not_whole_dollars"),
        ("-1", "input.amount_invalid"),
    ] {
        assert_eq!(
            code(&with(qld.clone(), json!({"cap_value": cap}))),
            want,
            "{cap}"
        );
    }
    assert_eq!(
        code(&case("nsw", "2026-08-01", "built", 600_000, &[])),
        "first_home_owner_grant.fact_needed"
    );
}

/// The grant by the rules as the spec states them, typed apart from the
/// command's tables, or `None` where the command refuses: every jurisdiction,
/// home and edge date, at each amount and cap and either side of them.
fn oracle(place: &str, date: &str, home: &str, value: u64, north: bool) -> Option<u64> {
    if !("2025-07-01"..="2027-06-30").contains(&date) {
        return None;
    }
    let nt_window = place == "nt" && date <= "2025-09-30";
    if place == "act" || (home == "established" && !nt_window) {
        return Some(0);
    }
    let amount = match place {
        "qld" => 30_000,
        "tas" if date <= "2026-06-30" => 30_000,
        "sa" => 15_000,
        "tas" => 20_000,
        "nt" if home == "established" => 10_000,
        "nt" => 50_000,
        _ => 10_000,
    };
    let cap = match place {
        "nsw" if home == "bought" => Some(600_000),
        "nsw" | "vic" => Some(750_000),
        "qld" => Some(749_999),
        "wa" if north => Some(1_000_000),
        "wa" if date >= "2026-05-07" => Some(800_000),
        "wa" => Some(750_000),
        _ => None,
    };
    if cap.is_some_and(|cap| value > cap) {
        return (place != "vic" || home != "built").then_some(0);
    }
    if value < amount {
        return (home != "built").then_some(value);
    }
    Some(amount)
}

#[test]
fn every_edge_agrees_with_the_oracle() {
    let dates = [
        "2025-06-30",
        "2025-07-01",
        "2025-09-30",
        "2025-10-01",
        "2026-05-06",
        "2026-05-07",
        "2026-06-30",
        "2026-07-01",
        "2027-06-30",
        "2027-07-01",
    ];
    let mut values = vec![1, 1_000_000_000];
    for edge in [
        8_000, 10_000, 15_000, 20_000, 30_000, 50_000, 600_000, 750_000, 800_000, 1_000_000,
    ] {
        values.extend([edge - 1, edge, edge + 1]);
    }
    let mut checked = 0;
    for place in ["nsw", "vic", "qld", "wa", "sa", "tas", "act", "nt"] {
        for home in ["bought", "built", "established"] {
            for date in dates {
                for &value in &values {
                    for north in [false, true] {
                        if north && place != "wa" {
                            continue;
                        }
                        let facts = ["building_contract", "nt_no_replacement", "tas_conditions"];
                        let mut input = case(place, date, home, value, &facts);
                        if place == "wa" {
                            input["north_of_26th"] = json!(north);
                        }
                        let got = api::evaluate("first-home-owner-grant", &input)
                            .ok()
                            .map(|out| out["amounts"]["grant"].as_str().unwrap().to_owned());
                        let want = oracle(place, date, home, value, north)
                            .map(|grant| format!("{grant}.00"));
                        assert_eq!(got, want, "{input}");
                        checked += 1;
                    }
                }
            }
        }
    }
    assert_eq!(checked, 9 * 3 * 10 * 32);
}

/// Each residence requirement as its source states it: principal place of
/// residence, how long and from when.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn residence_requirements_are_stated_in_full() {
    for (place, period, start) in [
        (
            "nsw",
            "a continuous period of at least 12 months",
            "within 12 months after completion",
        ),
        (
            "vic",
            "at least 12 months",
            "within 12 months of settlement or of the build finishing",
        ),
        (
            "qld",
            "a continuous period of at least 6 months",
            "within 1 year after completion",
        ),
        (
            "wa",
            "a continuous period of at least 6 months",
            "within 12 months of completion",
        ),
        (
            "sa",
            "a continuous period of at least 6 months",
            "within 12 months after completion",
        ),
        (
            "tas",
            "a continuous period of at least 6 months",
            "within 12 months of completion",
        ),
        (
            "nt",
            "a continuous period of at least 12 months",
            "within 12 months after completion",
        ),
    ] {
        let mut input = case(
            place,
            "2026-08-01",
            "bought",
            500_000,
            &["nt_no_replacement", "tas_conditions"],
        );
        if place == "wa" {
            input["north_of_26th"] = json!(false);
        }
        let text = run(&input)["residence_requirement"]
            .as_str()
            .unwrap()
            .to_owned();
        for part in ["as their principal place of residence", period, start] {
            assert!(text.contains(part), "{place}: {text}");
        }
    }
}

/// For a home built, every Act makes the consideration the building work
/// alone (Qld schedule 'consideration' (b), WA s 14AB(b), NSW, Vic, SA and Tas
/// s 13(7)(b), ACT s 13(6)(b), NT s 13(8)(b)),
/// so the help must not call the land and contract total the consideration
/// that limits the grant.
#[test]
fn total_value_help_keeps_the_land_out_of_a_built_homes_consideration() {
    let units = australian_tax_calculators::metadata::input_units("first_home_owner_grant");
    let total = units
        .iter()
        .find(|(name, _)| *name == "total_value")
        .unwrap()
        .1;
    assert!(
        !total.contains("the consideration, which limits the grant"),
        "{total}"
    );
    assert!(
        total.contains("the consideration is the building contract alone"),
        "{total}"
    );
}

/// A home built with its contract price stated, and the conditions each
/// jurisdiction needs.
fn built(place: &str, date: &str, total: u64, price: u64) -> Value {
    let extra: &[&str] = match place {
        "nt" => &["nt_no_replacement"],
        "tas" => &["tas_conditions"],
        _ => &[],
    };
    let mut input = case(place, date, "built", total, extra);
    input["contract_price"] = json!(price.to_string());
    if place == "wa" {
        input["north_of_26th"] = json!(false);
    }
    input
}

/// The grant is the lesser of the consideration and the amount, and a home
/// built's consideration is the total payable for the building work: NSW
/// s 18(4) and s 13(7)(b), Qld s 20(1) and schedule 'consideration' (b), Vic s 18(1A) and s 13(7)(b), WA
/// s 19(2CA) and s 14AB(b), SA s 18(1) and s 13(7)(b), Tas s 18(1) and
/// s 13(7)(b), NT s 18(1) and s 13(8)(b). The ACT pays nil (s 18(1)(b)).
#[test]
fn the_contract_price_limits_a_built_homes_grant() {
    let lesser = "the grant cannot be more than the consideration";
    for (place, date, amount) in [
        ("nsw", "2026-08-01", 10_000),
        ("qld", "2026-08-01", 30_000),
        ("vic", "2026-08-01", 10_000),
        ("wa", "2026-08-01", 10_000),
        ("sa", "2026-08-01", 15_000),
        ("tas", "2026-08-01", 20_000),
        ("tas", "2026-06-01", 30_000),
        ("nt", "2026-08-01", 50_000),
    ] {
        for (price, want, why) in [
            (1, 1, lesser),
            (amount - 1, amount - 1, lesser),
            (amount, amount, ""),
            (amount + 1, amount, ""),
        ] {
            let input = built(place, date, 400_000, price);
            assert_eq!(
                grant(&input),
                (format!("{want}.00"), why.to_owned()),
                "{input}"
            );
        }
    }
    for price in [1, 9_999, 10_000, 400_000] {
        assert_eq!(grant(&built("act", "2026-08-01", 400_000, price)).0, "0.00");
    }
}

/// Vic s 13(1A) caps the consideration, which for a home built is the
/// building work alone (s 13(7)(b)): with the contract price stated the cap
/// tests it, not the land and building total.
#[test]
fn the_victorian_cap_tests_the_contract_price() {
    let vic = |total, price| grant(&built("vic", "2026-08-01", total, price));
    assert_eq!(vic(900_000, 600_000), ("10000.00".into(), String::new()));
    assert_eq!(vic(900_000, 750_000), ("10000.00".into(), String::new()));
    assert_eq!(
        vic(900_000, 750_001),
        ("0.00".into(), "the value is over the Victoria cap".into())
    );
}

/// The contract price changes nothing the land and contract total tests:
/// the NSW, Queensland and Western Australian caps.
#[test]
fn the_contract_price_leaves_the_total_value_caps_alone() {
    assert_eq!(
        grant(&built("nsw", "2026-08-01", 750_001, 400_000)).0,
        "0.00"
    );
    assert_eq!(
        grant(&built("qld", "2026-08-01", 750_000, 20_000)).0,
        "0.00"
    );
    assert_eq!(
        grant(&built("qld", "2026-08-01", 749_999, 20_000)).0,
        "20000.00"
    );
    assert_eq!(grant(&built("wa", "2026-08-01", 800_001, 5_000)).0, "0.00");
    let wa = with(
        built("wa", "2026-08-01", 300_000, 5_000),
        json!({"cap_value": "900000"}),
    );
    assert_eq!(grant(&wa).0, "0.00");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn contract_price_refusals() {
    let built_home = built("sa", "2026-08-01", 400_000, 5_000);
    for (changes, want) in [
        (json!({"home": "bought"}), "input.field_unknown"),
        (json!({"home": "established"}), "input.field_unknown"),
        (
            json!({"contract_price": "400001"}),
            "first_home_owner_grant.value_invalid",
        ),
        (
            json!({"contract_price": "0"}),
            "first_home_owner_grant.value_invalid",
        ),
        (
            json!({"contract_price": "5000.50"}),
            "input.amount_not_whole_dollars",
        ),
        (
            json!({"facts": {"person": true, "citizen": true, "first_home": true,
                "residence": true, "building_contract": true}}),
            "first_home_owner_grant.facts_invalid",
        ),
    ] {
        assert_eq!(
            code(&with(built_home.clone(), changes.clone())),
            want,
            "{changes}"
        );
    }
    // Review S2: cap_value includes the contract price, so it cannot be lower.
    let qld = with(
        built("qld", "2026-08-01", 900_000, 750_000),
        json!({"cap_value": "749999"}),
    );
    assert_eq!(code(&qld), "first_home_owner_grant.value_invalid");
    let wa = with(
        built("wa", "2026-08-01", 900_000, 800_001),
        json!({"cap_value": "800000"}),
    );
    assert_eq!(code(&wa), "first_home_owner_grant.value_invalid");
    // Review I1: a total that is all contract price, and the same total
    // without the price.
    assert_eq!(
        grant(&built("sa", "2026-08-01", 5_000, 5_000)),
        (
            "5000.00".into(),
            "the grant cannot be more than the consideration".into()
        )
    );
    assert_eq!(
        code(&case(
            "sa",
            "2026-08-01",
            "built",
            5_000,
            &["building_contract"]
        )),
        "first_home_owner_grant.below_grant"
    );
    // The fact agrees with a contract price at or above the grant.
    let agreed = with(
        built("sa", "2026-08-01", 400_000, 15_000),
        json!({"facts": {"person": true, "citizen": true, "first_home": true,
            "residence": true, "building_contract": true}}),
    );
    assert_eq!(grant(&agreed).0, "15000.00");
}
