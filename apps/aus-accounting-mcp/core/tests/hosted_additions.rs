// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Inputs and refusals at the boundary shared by the 6 stateless tools.
use aus_accounting_mcp_core::{call, contracts};
use serde_json::{Value, json};

#[test]
fn malformed_or_excessive_holidays_never_reach_the_calendar() {
    let mut input = json!({
        "obligation":"bas","entity_type":"trust","financial_year":"2026-27",
        "channel":"self","reporting_cycle":"quarterly"
    });
    for (holidays, error) in [
        (json!({}), "Input should be a valid list"),
        (json!([{"date":"2027-07-28"}]), "extra_holidays.0.name"),
        (json!([{"date":0,"name":"Test"}]), "extra_holidays.0.date"),
        (Value::Array(vec![Value::Null; 51]), "at most 50 items"),
    ] {
        input["extra_holidays"] = holidays;
        let reply = call("get_lodgment_due_dates", &input);
        assert_eq!(reply["isError"], true, "{reply}");
        assert!(
            reply["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains(error),
            "{reply}"
        );
    }
}

#[test]
fn identifiers_must_be_strings_even_when_the_input_is_a_number() {
    for (tool, args) in [
        ("validate_abn", json!({"abn":42})),
        ("validate_acn", json!({"acn":42})),
    ] {
        let reply = call(tool, &args);
        assert_eq!(reply["isError"], true, "{tool}: {reply}");
        assert!(
            reply["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Input should be a valid string"),
            "{tool}: {reply}"
        );
    }
}

#[test]
fn the_new_inputs_keep_the_native_types_and_private_tools_stay_local() {
    for (tool, args) in [
        (
            "get_reviewed_rate",
            json!({"record_id":"test","as_at":"2026-02-29"}),
        ),
        (
            "get_ato_benchmarks",
            json!({"industry":"Test","turnover":123}),
        ),
        ("list_ato_benchmark_industries", json!({"limit":false})),
    ] {
        assert_eq!(call(tool, &args)["isError"], true, "{tool}");
    }
    for tool in [
        "validate_bsb_format",
        "validate_account_number_format",
        "search_tax_rates",
    ] {
        assert!(contracts::tool(tool).is_none());
    }
}

#[test]
fn each_excluded_example_breaks_the_decimal_output_contract() {
    let engine =
        australian_tax_calculators::api::evaluate("worksheet-catalogue", &json!({})).unwrap();
    let properties =
        &contracts::tool("calculate_tax_worksheet").unwrap()["outputSchema"]["properties"];
    let excluded = include_str!("../data/released-worksheets.txt")
        .lines()
        .filter_map(|line| line.strip_prefix("#   "));
    for kind in excluded {
        let mut facts = engine[kind]["example"]["facts"].clone();
        facts.as_object_mut().unwrap().remove("kind");
        let result =
            australian_tax_calculators::api::evaluate(&kind.replace('_', "-"), &facts).unwrap();
        let mut mismatches = Vec::new();
        for field in ["amounts", "rates"] {
            if let Some(values) = result[field].as_object() {
                let schema = &properties[field]["additionalProperties"];
                for (key, value) in values {
                    if contracts::validate_schema(schema, value).is_err() {
                        mismatches.push(format!("{field}.{key}"));
                    }
                }
            }
        }
        assert!(!mismatches.is_empty(), "review the exclusion of {kind}");
        println!("{kind} {}", mismatches.join(", "));
    }
}
