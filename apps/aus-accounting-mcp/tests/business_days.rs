// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! MCP interface tests for `calculate_business_days` (`AccountingServer.call`,
//! schema validation, national vs single-jurisdiction modes, and error refusals).

use aus_accounting_mcp::{contracts, handler::AccountingServer};
use serde_json::{Value, json};

fn call_ok(args: Value) -> Value {
    let reply = AccountingServer.call("calculate_business_days", &args);
    assert_eq!(reply["isError"], false, "unexpected error: {reply}");
    let sc = reply["structuredContent"].clone();
    let schema = &contracts::tool("calculate_business_days").unwrap()["outputSchema"];
    contracts::validate_schema(schema, &sc).expect("output matches outputSchema");
    sc
}

fn call_err(args: Value) -> String {
    let reply = AccountingServer.call("calculate_business_days", &args);
    assert_eq!(reply["isError"], true, "expected error: {reply}");
    reply["content"][0]["text"].as_str().unwrap().to_owned()
}

/// ATO, 'Payment deadlines for Payday Super' (last updated 29 September 2026, read
/// 24 December 2026), Example 1: 'within 7 business days of 30 July 2026, which is
/// 11 August 2026', because the Northern Territory's Picnic Day is not a business day.
/// <https://www.ato.gov.au/businesses-and-organisations/super-for-employers/paying-super-on-payday/payment-deadlines-for-payday-super>
#[test]
fn ato_worked_example_add_and_count_skip_nt_picnic_day() {
    let added = call_ok(json!({
        "operation": "add",
        "mode": "all_australia_payday_super",
        "start_date": "2026-07-30",
        "business_days": 7
    }));
    assert_eq!(added["end_date"], "2026-08-11");
    assert_eq!(added["business_days"], 7);
    assert_eq!(added["jurisdiction"], Value::Null);
    assert_eq!(
        added["interval_semantics"],
        "start_date_excluded_end_date_included"
    );
    assert_eq!(
        added["regional_holiday_policy"],
        "statewide_and_territory_wide_only_regional_excluded"
    );
    assert_eq!(added["holidays_skipped"][0]["date"], "2026-08-03");
    assert_eq!(added["holidays_skipped"][0]["name"], "Picnic Day");
    assert_eq!(added["not_covered"].as_array().unwrap().len(), 3);
    assert!(
        added["caveats"][0]
            .as_str()
            .unwrap()
            .contains("allocation deadlines")
    );

    let counted = call_ok(json!({
        "operation": "count",
        "mode": "all_australia_payday_super",
        "start_date": "2026-07-30",
        "end_date": "2026-08-11"
    }));
    assert_eq!(counted["business_days"], 7);
    assert_eq!(counted["holidays_skipped"], added["holidays_skipped"]);

    let zero = call_ok(json!({
        "operation": "count",
        "mode": "all_australia_payday_super",
        "start_date": "2026-07-30",
        "end_date": "2026-07-30"
    }));
    assert_eq!(zero["business_days"], 0);
}

#[test]
fn single_jurisdiction_and_observed_holidays_behave_deterministically() {
    // NSW does not observe NT Picnic Day; NT does.
    let nsw = call_ok(json!({
        "operation": "add",
        "mode": "single_jurisdiction",
        "jurisdiction": "NSW",
        "start_date": "2026-07-30",
        "business_days": 7
    }));
    assert_eq!(nsw["end_date"], "2026-08-10");
    assert_eq!(nsw["jurisdiction"], "NSW");
    assert_eq!(nsw["holidays_skipped"], json!([]));

    let nt = call_ok(json!({
        "operation": "add",
        "mode": "single_jurisdiction",
        "jurisdiction": "NT",
        "start_date": "2026-07-30",
        "business_days": 7
    }));
    assert_eq!(nt["end_date"], "2026-08-11");
    assert_eq!(nt["holidays_skipped"][0]["date"], "2026-08-03");

    // VIC skips Friday before the AFL Grand Final (2026-09-25); NSW does not.
    let vic = call_ok(json!({
        "operation": "add",
        "mode": "single_jurisdiction",
        "jurisdiction": "VIC",
        "start_date": "2026-09-24",
        "business_days": 1
    }));
    assert_eq!(vic["end_date"], "2026-09-28");
    let nsw_gf = call_ok(json!({
        "operation": "add",
        "mode": "single_jurisdiction",
        "jurisdiction": "NSW",
        "start_date": "2026-09-24",
        "business_days": 1
    }));
    assert_eq!(nsw_gf["end_date"], "2026-09-25");

    // Observed/substituted holiday: Boxing Day observed on Monday 2026-12-28.
    let observed = call_ok(json!({
        "operation": "add",
        "mode": "single_jurisdiction",
        "jurisdiction": "NSW",
        "start_date": "2026-12-24",
        "business_days": 1
    }));
    assert_eq!(observed["end_date"], "2026-12-29");
    let dates: Vec<&str> = observed["holidays_skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["date"].as_str().unwrap())
        .collect();
    assert_eq!(dates, vec!["2026-12-25", "2026-12-28"]);
}

#[test]
fn out_of_coverage_and_unresolved_refuse_explicitly() {
    for args in [
        json!({"operation":"add","mode":"all_australia_payday_super","start_date":"2025-06-30","business_days":1}),
        json!({"operation":"add","mode":"all_australia_payday_super","start_date":"2027-08-30","business_days":5}),
        json!({"operation":"count","mode":"all_australia_payday_super","start_date":"2027-08-30","end_date":"2027-09-01"}),
    ] {
        assert!(call_err(args).contains("OUT_OF_COVERAGE"));
    }
    // Large addition crossing both unresolved holidays and the coverage horizon must
    // refuse with OUT_OF_COVERAGE rather than emitting candidate dates past 2027-08-31.
    let far = call_err(json!({
        "operation": "add",
        "mode": "all_australia_payday_super",
        "start_date": "2026-07-01",
        "business_days": 1000
    }));
    assert!(far.contains("OUT_OF_COVERAGE"), "{far}");
    assert!(!far.contains("unresolved holiday"), "{far}");
    assert!(!far.contains("2030"), "{far}");

    // Unresolved WA King's Birthday (2026-09-28) within coverage still fails closed.
    assert!(
        call_err(json!({
            "operation": "add",
            "mode": "all_australia_payday_super",
            "start_date": "2026-09-25",
            "business_days": 1
        }))
        .contains("unresolved holiday")
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn invalid_arguments_refuse_explicitly() {
    for (args, expected) in [
        (
            json!({"operation":"add","mode":"all_australia_payday_super","start_date":"30/07/2026","business_days":1}),
            "YYYY-MM-DD",
        ),
        (
            json!({"operation":"add","mode":"all_australia_payday_super","start_date":"2026-07-30","business_days":1,"extra":true}),
            "unsupported arguments",
        ),
        (
            json!({"operation":"add","mode":"all_australia_payday_super","jurisdiction":"NSW","start_date":"2026-07-30","business_days":1}),
            "jurisdiction",
        ),
        (
            json!({"operation":"add","mode":"single_jurisdiction","start_date":"2026-07-30","business_days":1}),
            "jurisdiction is required",
        ),
        (
            json!({"operation":"add","mode":"single_jurisdiction","jurisdiction":"XYZ","start_date":"2026-07-30","business_days":1}),
            "jurisdiction must be one of",
        ),
        (
            json!({"operation":"add","mode":"bogus","start_date":"2026-07-30","business_days":1}),
            "unsupported",
        ),
        (
            json!({"operation":"add","mode":"all_australia_payday_super","start_date":"2026-07-30","business_days":1,"end_date":"2026-08-11"}),
            "end_date",
        ),
        (
            json!({"operation":"count","mode":"all_australia_payday_super","start_date":"2026-07-30","end_date":"2026-08-11","business_days":7}),
            "business_days",
        ),
        (
            json!({"operation":"subtract","mode":"all_australia_payday_super","start_date":"2026-07-30","business_days":1}),
            "unsupported",
        ),
        (
            json!({"operation":"add","mode":"all_australia_payday_super","start_date":"2026-07-30","business_days":-1}),
            "business_days",
        ),
        (
            json!({"operation":"add","start_date":"2026-07-30","business_days":1}),
            "mode must be",
        ),
        (
            json!({"mode":"all_australia_payday_super","start_date":"2026-07-30","business_days":1}),
            "operation must be",
        ),
        (
            json!({"operation":"count","mode":"all_australia_payday_super","start_date":"2026-07-30"}),
            "end_date must be",
        ),
        (
            json!({"operation":"count","mode":"all_australia_payday_super","start_date":"2026-08-11","end_date":"2026-07-30"}),
            "on or after",
        ),
        (
            json!({"operation":"list_holidays","mode":"all_australia_payday_super","start_date":"2026-07-30","end_date":"2026-08-11","business_days":1}),
            "business_days",
        ),
        (
            json!({"operation":"list_holidays","mode":"all_australia_payday_super","start_date":"2026-08-11","end_date":"2026-07-30"}),
            "on or after",
        ),
        (
            json!({"operation":"list_holidays","mode":"all_australia_payday_super","start_date":"2027-08-30","end_date":"2027-09-01"}),
            "OUT_OF_COVERAGE",
        ),
    ] {
        assert!(call_err(args).contains(expected), "{expected}");
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn list_holidays_returns_confirmed_weekend_and_unresolved_entries() {
    // National mode over Christmas 2026 includes confirmed weekday holidays,
    // confirmed weekend holiday (2026-12-26, affects_business_days: false)
    // and unresolved part-day holidays (2026-12-24, 2026-12-31).
    let listed = call_ok(json!({
        "operation": "list_holidays",
        "mode": "all_australia_payday_super",
        "start_date": "2026-12-23",
        "end_date": "2026-12-31"
    }));
    assert_eq!(listed["operation"], "list_holidays");
    assert_eq!(listed["jurisdiction"], Value::Null);
    assert_eq!(
        listed["interval_semantics"],
        "start_date_excluded_end_date_included"
    );
    assert_eq!(listed["not_covered"].as_array().unwrap().len(), 3);
    assert!(listed.get("business_days").is_none());

    let holidays = listed["holidays"].as_array().unwrap();
    let christmas = holidays.iter().find(|h| h["date"] == "2026-12-25").unwrap();
    assert_eq!(christmas["status"], "confirmed");
    assert_eq!(christmas["affects_business_days"], true);
    let boxing_sat = holidays.iter().find(|h| h["date"] == "2026-12-26").unwrap();
    assert_eq!(boxing_sat["status"], "confirmed");
    assert_eq!(boxing_sat["affects_business_days"], false);
    let boxing_obs = holidays.iter().find(|h| h["date"] == "2026-12-28").unwrap();
    assert_eq!(boxing_obs["status"], "confirmed");
    assert_eq!(boxing_obs["affects_business_days"], true);

    let unresolved = listed["unresolved_days"].as_array().unwrap();
    let xmas_eve = unresolved
        .iter()
        .find(|u| u["date"] == "2026-12-24")
        .unwrap();
    assert_eq!(xmas_eve["reason"], "PART_DAY_UNRESOLVED");
    assert_eq!(xmas_eve["affects_business_days"], true);
    assert!(unresolved.iter().any(|u| u["date"] == "2026-12-31"));

    // Single-jurisdiction mode filters both holidays and unresolved_days to the state.
    let wa = call_ok(json!({
        "operation": "list_holidays",
        "mode": "single_jurisdiction",
        "jurisdiction": "WA",
        "start_date": "2026-09-24",
        "end_date": "2026-09-29"
    }));
    assert_eq!(wa["jurisdiction"], "WA");
    assert_eq!(wa["holidays"], json!([]));
    assert_eq!(wa["unresolved_days"].as_array().unwrap().len(), 1);
    assert_eq!(wa["unresolved_days"][0]["date"], "2026-09-28");
    assert_eq!(
        wa["unresolved_days"][0]["reason"],
        "LOCAL_SUBSTITUTE_UNRESOLVED"
    );

    // Half-open interval (start_date, end_date]: start_date itself is excluded.
    let excluded = call_ok(json!({
        "operation": "list_holidays",
        "mode": "single_jurisdiction",
        "jurisdiction": "WA",
        "start_date": "2026-09-28",
        "end_date": "2026-09-28"
    }));
    assert_eq!(excluded["holidays"], json!([]));
    assert_eq!(excluded["unresolved_days"], json!([]));
}

#[test]
fn input_and_output_schemas_enforce_conditional_and_closed_contracts() {
    let tool = contracts::tool("calculate_business_days").unwrap();
    let input_schema = &tool["inputSchema"];
    let output_schema = &tool["outputSchema"];

    // Valid inputs pass inputSchema.
    for valid in [
        json!({"operation":"add","mode":"all_australia_payday_super","start_date":"2026-07-30","business_days":7}),
        json!({"operation":"count","mode":"single_jurisdiction","jurisdiction":"NSW","start_date":"2026-07-30","end_date":"2026-08-11"}),
        json!({"operation":"list_holidays","mode":"all_australia_payday_super","start_date":"2026-12-23","end_date":"2026-12-31"}),
    ] {
        contracts::validate_schema(input_schema, &valid).expect("valid input passes schema");
    }

    // Operation-specific and mode-specific input violations fail inputSchema.
    for invalid in [
        json!({"operation":"add","mode":"all_australia_payday_super","start_date":"2026-07-30"}),
        json!({"operation":"add","mode":"all_australia_payday_super","start_date":"2026-07-30","business_days":null}),
        json!({"operation":"add","mode":"all_australia_payday_super","start_date":"2026-07-30","business_days":1,"end_date":"2026-08-01"}),
        json!({"operation":"count","mode":"all_australia_payday_super","start_date":"2026-07-30"}),
        json!({"operation":"count","mode":"all_australia_payday_super","start_date":"2026-07-30","end_date":"2026-08-11","business_days":7}),
        json!({"operation":"list_holidays","mode":"all_australia_payday_super","start_date":"2026-12-23"}),
        json!({"operation":"list_holidays","mode":"all_australia_payday_super","start_date":"2026-12-23","end_date":"2026-12-31","business_days":1}),
        json!({"operation":"count","mode":"single_jurisdiction","start_date":"2026-07-30","end_date":"2026-08-11"}),
        json!({"operation":"count","mode":"all_australia_payday_super","jurisdiction":"NSW","start_date":"2026-07-30","end_date":"2026-08-11"}),
    ] {
        assert!(
            contracts::validate_schema(input_schema, &invalid).is_err(),
            "expected inputSchema rejection for {invalid}"
        );
    }

    // Output schema closes both branches and nested objects (additionalProperties: false).
    let mut added = call_ok(json!({
        "operation": "add",
        "mode": "all_australia_payday_super",
        "start_date": "2026-07-30",
        "business_days": 7
    }));
    added["holidays"] = json!([]);
    assert!(contracts::validate_schema(output_schema, &added).is_err());

    let mut listed = call_ok(json!({
        "operation": "list_holidays",
        "mode": "all_australia_payday_super",
        "start_date": "2026-12-23",
        "end_date": "2026-12-31"
    }));
    listed["business_days"] = json!(0);
    assert!(contracts::validate_schema(output_schema, &listed).is_err());

    let mut nested = call_ok(json!({
        "operation": "list_holidays",
        "mode": "all_australia_payday_super",
        "start_date": "2026-12-23",
        "end_date": "2026-12-31"
    }));
    nested["calendar_coverage"]["unexpected"] = json!(true);
    assert!(contracts::validate_schema(output_schema, &nested).is_err());
}
