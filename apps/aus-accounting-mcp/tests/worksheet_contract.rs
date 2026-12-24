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
    assert_eq!(reply["structuredContent"]["engine_version"], "2.3.6");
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
