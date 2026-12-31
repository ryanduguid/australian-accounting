// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The Python 0.14.2 worksheet contract delegates each kind to the calculator.
use aus_accounting_mcp::handler::AccountingServer;
use serde_json::{Value, json};

fn call(facts: &Value) -> Value {
    AccountingServer.call(
        "calculate_tax_worksheet",
        &json!({"facts":facts, "file_note":true}),
    )
}

#[test]
fn withholding_never_coerces_a_boolean_or_decimal_scale() {
    let mut facts = json!({"kind":"payg_withholding","scope_confirmed":true,"year":"2026-27",
        "earnings":"100","pay_period":"weekly","scale":1});
    assert_eq!(call(&facts)["isError"], false);
    for scale in json!([
        true,
        false,
        null,
        "1",
        0,
        7,
        1.0,
        2.0,
        3.0,
        4.0,
        5.0,
        6.0,
        1.5,
        [],
        {}
    ])
    .as_array()
    .unwrap()
    {
        facts["scale"] = scale.clone();
        assert_eq!(call(&facts)["isError"], true, "{scale}");
    }
    facts["scale"] = json!(4);
    assert_eq!(call(&facts)["isError"], true);
    facts["foreign_resident"] = json!(false);
    assert_eq!(call(&facts)["isError"], false);
    facts["scale"] = json!(4.0);
    assert_eq!(call(&facts)["isError"], true);
    facts["scale"] = serde_json::from_str("4e0").unwrap();
    assert_eq!(call(&facts)["isError"], true);
}

#[test]
fn payroll_group_requires_each_members_interstate_wages() {
    let catalogue = australian_tax_calculators::engine::worksheet_catalogue();
    let entry = &catalogue["payroll_tax_group"];
    let mut facts = entry["example"]["facts"].clone();
    let persons = entry["required_inputs"]["persons"].as_str().unwrap();
    assert!(persons.contains("interstate_wages") && persons.contains("required for each member"));
    let reply = call(&facts);
    assert_eq!(reply["isError"], false);
    assert_eq!(reply["structuredContent"]["engine_version"], "2.3.8");
    for i in [0, 1] {
        let person = &mut facts["persons"][i];
        assert_eq!(person["interstate_wages"], "0.00");
        person.as_object_mut().unwrap().remove("interstate_wages");
        let refused = call(&facts);
        assert_eq!(refused["isError"], true);
        assert!(
            refused["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("interstate_wages is not stated")
        );
        facts["persons"][i]["interstate_wages"] = json!("0.00");
    }
}

#[test]
fn confirmation_is_strict_and_dispatch_only_reaches_catalogue_kinds() {
    for confirmation in json!([0, 1, "true", null, false]).as_array().unwrap() {
        let facts = json!({"kind":"gst","scope_confirmed":confirmation,"year":"2027-28","amount":"110","gst_inclusive":true});
        assert_eq!(call(&facts)["isError"], true);
    }
    for kind in ["periods", "worksheet_catalogue", "derive", "gst-"] {
        let reply = call(&json!({"kind":kind,"scope_confirmed":true}));
        assert!(
            reply["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("is not a worksheet")
        );
    }
}

#[test]
fn notes_retain_supplied_facts_once_in_catalogue_order() {
    let mut facts = json!({"gst_inclusive":true,"amount":" 110.00 ","year":"2027-28","kind":"gst","scope_confirmed":true});
    let result = call(&facts);
    let note = result["structuredContent"]["file_note"].as_str().unwrap();
    assert!(note.contains("- `scope_confirmed`: true\n- `kind`: gst\n- `year`: 2027-28\n- `amount`:  110.00 \n- `gst_inclusive`: true"));
    assert_eq!(note.matches("- `kind`:").count(), 1);
    facts["amount"] = json!([{"amount":"1e2"}]);
    let refused = call(&facts);
    assert!(
        refused["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("amount[0].amount: '1e2' is not a decimal amount")
    );
    facts["z"] = json!(null);
    facts["a"] = json!(false);
    let refused = call(&facts);
    assert!(
        refused["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("gst does not take a, z; calculation_worksheets")
    );
}

#[test]
fn current_periods_require_established_facts() {
    let facts = json!({"kind":"gst","scope_confirmed":true,"year":"2027-28","amount":"1100","gst_inclusive":true});
    for (name, value) in [
        ("year", json!("2028-29")),
        ("amount", json!(1100)),
        ("extra", json!(true)),
    ] {
        let mut bad = facts.clone();
        bad[name] = value;
        assert_eq!(call(&bad)["isError"], true, "{name}");
    }
    let catalogue = australian_tax_calculators::engine::worksheet_catalogue();
    for kind in ["gst", "medicare_levy"] {
        let mut facts = catalogue[kind]["example"]["facts"].clone();
        for year in ["2026-27", "2027-28"] {
            facts["year"] = json!(year);
            assert_eq!(call(&facts)["isError"], false, "{kind} {year}");
        }
        facts["year"] = json!("2099-00");
        assert_eq!(call(&facts)["isError"], true);
    }
}

fn centrelink_cases() -> Vec<(&'static str, &'static str, &'static str, bool)> {
    let mut cases = Vec::new();
    for kind in [
        "age_pension",
        "carer_payment",
        "disability_support_pension",
        "rent_assistance",
        "jobseeker_payment",
    ] {
        for (date, inside) in [
            ("2027-03-19", true),
            ("2027-03-20", false),
            ("2027-04-01", false),
            ("2027-06-30", false),
        ] {
            cases.push((kind, "2026-27", date, inside));
        }
    }
    for kind in ["age_pension", "carer_payment", "disability_support_pension"] {
        for (date, inside) in [("2025-09-19", false), ("2025-09-20", true)] {
            cases.push((kind, "2025-26", date, inside));
        }
    }
    cases
}

#[test]
fn centrelink_freshness_matches_calculator_on_all_26_cases() {
    let catalogue = australian_tax_calculators::engine::worksheet_catalogue();
    let cases = centrelink_cases();
    assert_eq!(cases.len(), 26);
    let (mut inside_count, mut outside_count) = (0, 0);
    for (kind, year, date, expected_inside) in cases {
        let freshness = AccountingServer.call(
            "get_data_freshness",
            &json!({"dataset": format!("tax_worksheet:{kind}"), "as_at": date}),
        );
        assert_eq!(freshness["isError"], false, "{kind} {date}: {freshness}");
        let status = freshness["structuredContent"]["datasets"][0]["as_at_status"]
            .as_str()
            .unwrap();
        let expected_status = if expected_inside {
            inside_count += 1;
            "INSIDE_RECORDED_PERIOD"
        } else {
            outside_count += 1;
            "OUTSIDE_RECORDED_PERIOD"
        };
        assert_eq!(status, expected_status, "{kind} {year} {date}");
        let mut facts = catalogue[kind]["example"]["facts"].clone();
        assert_eq!(catalogue[kind]["example"]["synthetic"], true, "{kind}");
        facts["year"] = json!(year);
        facts["date"] = json!(date);
        let calc = call(&facts);
        assert_eq!(
            calc["isError"],
            json!(!expected_inside),
            "{kind} {year} {date}: {calc}"
        );
        if !expected_inside {
            let text = calc["content"][0]["text"].as_str().unwrap();
            assert!(
                text.contains("date must be a YYYY-MM-DD day"),
                "{kind} {year} {date}: {text}"
            );
        }
    }
    assert_eq!((inside_count, outside_count), (8, 18));
}

fn rate_window_status(kind: &str, as_at: &str) -> String {
    let reply = AccountingServer.call(
        "get_data_freshness",
        &json!({"dataset": format!("tax_worksheet:{kind}"), "as_at": as_at}),
    );
    assert_eq!(reply["isError"], false, "{kind} {as_at}: {reply}");
    reply["structuredContent"]["datasets"][0]["as_at_status"]
        .as_str()
        .unwrap()
        .to_string()
}

fn fuel_lines(a: &str, b: &str) -> Value {
    json!({
        "kind": "fuel_tax_credits",
        "scope_confirmed": true,
        "year": "2026-27",
        "lines": [
            {"fuel": "diesel", "use": "heavy_vehicle_public_road", "acquired": a, "quantity": "10000"},
            {"fuel": "diesel", "use": "other_business", "acquired": b, "quantity": "2000"},
        ]
    })
}

fn alcohol_lines(a: &str, b: &str, reversed: bool) -> Value {
    let packaged = json!({
        "date": a, "product": "beer", "volume_litres": "90",
        "strength_percent": "4.8", "container_litres": "0.375"
    });
    let draught = json!({
        "date": b, "product": "beer", "volume_litres": "50",
        "strength_percent": "4.8", "container_litres": "50"
    });
    let lines = if reversed {
        [draught, packaged]
    } else {
        [packaged, draught]
    };
    json!({"kind": "alcohol_excise", "scope_confirmed": true, "year": "2026-27", "lines": lines})
}

#[test]
fn fuel_tax_credits_freshness_matches_calculator_on_all_8_cases() {
    let cases = [
        ("2026-09-15", "2026-09-15", "2026-09-15", true, true),
        ("2027-01-30", "2027-01-30", "2027-01-30", true, true),
        ("2027-01-31", "2027-01-31", "2027-01-31", true, true),
        ("2027-02-01", "2027-02-01", "2027-02-01", false, false),
        ("2027-02-02", "2027-02-02", "2027-02-02", false, false),
        ("2027-06-30", "2027-06-30", "2027-06-30", false, false),
        ("2027-02-01", "2027-02-01", "2027-01-31", false, false),
        ("2027-02-01", "2027-01-31", "2027-02-01", false, false),
    ];
    for (as_at, a, b, inside, accepted) in cases {
        let want = if inside {
            "INSIDE_RECORDED_PERIOD"
        } else {
            "OUTSIDE_RECORDED_PERIOD"
        };
        assert_eq!(
            rate_window_status("fuel_tax_credits", as_at),
            want,
            "{as_at}"
        );
        let calc = call(&fuel_lines(a, b));
        assert_eq!(calc["isError"], json!(!accepted), "fuel {a}/{b}: {calc}");
    }
}

#[test]
fn alcohol_excise_freshness_and_draught_coverage_hold_in_both_orders() {
    let cases = [
        ("2026-09-15", "2026-09-15", "2026-09-15", true, true),
        ("2027-01-30", "2027-01-30", "2027-01-30", true, true),
        ("2027-01-31", "2027-01-31", "2027-01-31", true, true),
        ("2027-02-01", "2027-02-01", "2027-02-01", false, false),
        ("2027-02-02", "2027-02-02", "2027-02-02", false, false),
        ("2027-06-30", "2027-06-30", "2027-06-30", false, false),
        ("2027-02-01", "2027-02-01", "2027-01-31", false, false),
        ("2027-02-01", "2027-01-31", "2027-02-01", false, true),
    ];
    for (as_at, a, b, inside, accepted) in cases {
        let want = if inside {
            "INSIDE_RECORDED_PERIOD"
        } else {
            "OUTSIDE_RECORDED_PERIOD"
        };
        assert_eq!(rate_window_status("alcohol_excise", as_at), want, "{as_at}");
        for reversed in [false, true] {
            let calc = call(&alcohol_lines(a, b, reversed));
            assert_eq!(
                calc["isError"],
                json!(!accepted),
                "alc {a}/{b} rev={reversed}: {calc}"
            );
        }
    }
}
