// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Behaviour tests covering tool dispatch, contracts, adapters and error boundaries.
use aus_accounting_mcp_core::{adapters, call, contracts};
use serde_json::json;

#[test]
fn call_rejects_unknown_tool_non_object_and_unsupported_arguments() {
    let unknown = call("unknown_tool", &json!({}));
    assert_eq!(unknown["isError"], true);
    assert_eq!(unknown["content"][0]["text"], "Unknown tool: unknown_tool");
    assert!(contracts::tool("unknown_tool").is_none());

    let non_object = call("refuse_div7a", &json!(123));
    assert_eq!(non_object["isError"], true);
    assert_eq!(
        non_object["content"][0]["text"],
        "arguments must be an object"
    );

    let extra = call("refuse_div7a", &json!({"z": 1, "a": 2}));
    assert_eq!(extra["isError"], true);
    assert_eq!(
        extra["content"][0]["text"],
        "refuse_div7a: unsupported arguments: a, z"
    );
}

#[test]
fn validate_output_rejects_unknown_tool_and_invalid_payload() {
    assert_eq!(
        contracts::validate_output("unknown_tool", &json!({})),
        Err("Unknown tool".into())
    );
    let invalid = contracts::validate_output("refuse_div7a", &json!({"ok": "bad"})).unwrap_err();
    assert!(invalid.starts_with("Invalid output for refuse_div7a:"));
}

#[test]
fn refuse_div7a_and_unmigrated_adapter_dispatch_match_contract() {
    let reply = call("refuse_div7a", &json!({}));
    assert_eq!(reply["isError"], false);
    assert_eq!(reply["structuredContent"]["ok"], false);
    assert_eq!(reply["structuredContent"]["available"], false);
    assert_eq!(reply["structuredContent"]["reviewed_engine"], true);
    assert_eq!(
        reply["structuredContent"]["code"],
        "ERR_POLICY_DIV7A_SCOPE_REFUSED"
    );
    assert!(
        reply["structuredContent"]["reason"]
            .as_str()
            .unwrap()
            .contains("s 109N")
    );

    let err = adapters::evaluate("list_ato_benchmark_industries", &json!({})).unwrap_err();
    assert_eq!(
        err,
        "list_ato_benchmark_industries: native migration is incomplete; use the existing Python server"
    );
}

#[test]
fn data_freshness_evaluates_valid_as_at_and_refuses_invalid_calendar_date() {
    let valid = call(
        "get_data_freshness",
        &json!({"as_at": "2026-08-01", "tool": "review_div7a_loan"}),
    );
    assert_eq!(valid["isError"], false);
    assert_eq!(valid["structuredContent"]["as_at"], "2026-08-01");
    let datasets = valid["structuredContent"]["datasets"].as_array().unwrap();
    assert!(!datasets.is_empty());
    for row in datasets {
        assert!(matches!(
            row["as_at_status"].as_str(),
            Some("INSIDE_RECORDED_PERIOD" | "OUTSIDE_RECORDED_PERIOD")
        ));
    }

    let invalid = call("get_data_freshness", &json!({"as_at": "2026-02-29"}));
    assert_eq!(invalid["isError"], true);
    assert_eq!(
        invalid["content"][0]["text"],
        "Error executing tool get_data_freshness: as_at must be a YYYY-MM-DD date; got '2026-02-29'"
    );
}

#[test]
fn freshness_report_on_propagates_dataset_errors_and_filters_tools() {
    let err =
        adapters::freshness::report_on(&json!({}), || Err("loader failed".into())).unwrap_err();
    assert_eq!(err, "loader failed");

    let out = adapters::freshness::report_on(&json!({"as_at": "2026-08-01", "tool": "t1"}), || {
        Ok(vec![
            json!({"tools": ["t1"], "effective_periods": "UNKNOWN"}),
            json!({"tools": ["t2"], "effective_periods": []}),
        ])
    })
    .unwrap();
    let rows = out["datasets"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["as_at_status"], "UNKNOWN");

    let unfiltered = call("get_data_freshness", &json!({}));
    assert_eq!(unfiltered["isError"], false);
    assert!(unfiltered["structuredContent"]["tool"].is_null());
}

#[test]
fn div7a_benchmark_rate_supports_full_detail_and_rejects_bad_detail() {
    let full = call(
        "get_div7a_benchmark_rate",
        &json!({"year_of_income": "2026-27", "response_detail": "full"}),
    );
    assert_eq!(full["isError"], false);
    assert_eq!(full["structuredContent"]["verdict"], "KNOWN");
    assert_eq!(full["structuredContent"]["benchmark_rate"], "0.0877");
    assert!(full["structuredContent"].get("provenance").is_some());
    assert!(full["structuredContent"].get("response_detail").is_none());

    let err = adapters::evaluate(
        "get_div7a_benchmark_rate",
        &json!({"year_of_income": "2026-27", "response_detail": "brief"}),
    )
    .unwrap_err();
    assert_eq!(err, "response_detail must be 'summary' or 'full'");
}

fn loan() -> serde_json::Value {
    json!({
        "year_of_income": "2026-27",
        "year_loan_made": "2025-26",
        "written_agreement": true,
        "terms_in_place_before_lodgment_day": true,
        "maximum_term_years": "7",
        "secured_by_registered_mortgage_over_real_property": false,
        "interest_rate_for_years_after_year_loan_made": "0.0877",
        "amalgamated_loan_unpaid_at_end_of_previous_year": "100000.00",
        "remaining_term_years": "7",
        "payments_applied_during_the_year": "19715.97"
    })
}

#[test]
fn div7a_loan_defaults_loan_id_and_refuses_invalid_numeric_fields() {
    let loan_args = loan();
    let ok = call("review_div7a_loan", &loan_args);
    assert_eq!(ok["isError"], false);
    assert_eq!(ok["structuredContent"]["gate"]["loan_id"], "mcp-div7a-1");

    let direct = adapters::evaluate("review_div7a_loan", &loan_args).unwrap();
    assert_eq!(direct["gate"]["loan_id"], "mcp-div7a-1");

    for field in [
        "remaining_term_years",
        "amalgamated_loan_unpaid_at_end_of_previous_year",
        "payments_applied_during_the_year",
    ] {
        let mut bad = loan_args.clone();
        bad[field] = json!("bad");
        let reply = call("review_div7a_loan", &bad);
        assert_eq!(reply["isError"], true);
        let text = reply["content"][0]["text"].as_str().unwrap();
        assert!(text.contains(field));
    }
}

#[test]
fn div7a_loan_full_detail_and_missing_gate_provenance_fallback() {
    let mut base = loan();
    base["year_loan_made"] = serde_json::Value::Null;
    let summary = call("review_div7a_loan", &base);
    assert_eq!(summary["isError"], false);
    assert_eq!(summary["structuredContent"]["gate"]["verdict"], "UNKNOWN");
    assert!(summary["structuredContent"]["source"]["verify_at"].is_string());

    let mut full_args = base;
    full_args["response_detail"] = json!("full");
    let full = call("review_div7a_loan", &full_args);
    assert_eq!(full["isError"], false);
    assert!(full["structuredContent"].get("response_detail").is_none());
}

#[test]
fn payday_refuses_ambiguous_unparseable_blank_and_overflow_dates() {
    for (args, expected) in [
        (
            json!({"qe_day": "01/02/2026", "sg_amount": "120.00", "as_at": "2026-08-01"}),
            "is ambiguous",
        ),
        (
            json!({"qe_day": "not-a-date", "sg_amount": "120.00", "as_at": "2026-08-01"}),
            "is not a date this tool reads",
        ),
        (
            json!({"qe_day": "   ", "sg_amount": "120.00", "as_at": "2026-08-01"}),
            "qe_day is required (YYYY-MM-DD)",
        ),
        (
            json!({"qe_day": "2026-08-06", "sg_amount": "120.00", "as_at": ""}),
            "as_at is required (YYYY-MM-DD)",
        ),
        (
            json!({"qe_day": "9999-12-31", "sg_amount": "120.00", "as_at": "9999-12-31"}),
            "too far in the future",
        ),
        (
            json!({"qe_day": "2026-08-06", "sg_amount": "bad", "as_at": "2026-08-20"}),
            "is not a decimal amount",
        ),
        (
            json!({"qe_day": "2026-08-06", "sg_amount": "120.00", "as_at": "2026-08-20", "matched_amount": "bad"}),
            "is not a decimal amount",
        ),
    ] {
        let reply = call("calc_payday_super_deadline", &args);
        assert_eq!(reply["isError"], true);
        let text = reply["content"][0]["text"].as_str().unwrap();
        assert!(text.contains(expected));
    }

    let day_first = call(
        "calc_payday_super_deadline",
        &json!({"qe_day": "20/08/2026", "sg_amount": "120.00", "as_at": "2026-09-01"}),
    );
    assert_eq!(day_first["isError"], false);
    assert_eq!(
        day_first["structuredContent"]["result"]["due"],
        "2026-08-31"
    );
}

#[test]
fn tax_worksheet_refuses_invalid_money_and_depreciation_decimals() {
    let bad_money = call(
        "calculate_tax_worksheet",
        &json!({
            "facts": {
                "kind": "gst",
                "scope_confirmed": true,
                "year": "2025-26",
                "amount": "bad",
                "gst_inclusive": true
            }
        }),
    );
    assert_eq!(bad_money["isError"], true);
    assert!(
        bad_money["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("is not a decimal amount")
    );

    let bad_life = call(
        "calculate_tax_worksheet",
        &json!({
            "facts": {
                "kind": "depreciation",
                "scope_confirmed": true,
                "year": "2025-26",
                "cost": "1000.00",
                "effective_life": "bad",
                "days": 100,
                "taxable_use": "1",
                "method": "prime_cost"
            }
        }),
    );
    assert_eq!(bad_life["isError"], true);
    assert!(
        bad_life["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("ConversionSyntax")
    );
}

#[test]
fn payday_unresolved_holidays_withhold_fixed_due_date_and_sgc() {
    let reply = call(
        "calc_payday_super_deadline",
        &json!({
            "qe_day": "2026-09-21",
            "sg_amount": "120.00",
            "remitted": "2026-10-02",
            "remitted_amount": "120.00",
            "received": "2026-10-02",
            "matched_amount": "120.00",
            "as_at": "2026-10-20"
        }),
    );
    assert_eq!(reply["isError"], false, "{reply}");
    let r = &reply["structuredContent"]["result"];
    assert_eq!(r["verdict"], "UNKNOWN");
    assert!(r["due"].is_null());
    assert_eq!(r["status"], "UNRESOLVED");
    assert_eq!(r["possible_dues"], json!(["2026-10-01", "2026-10-02"]));
    assert!(
        r["due_date_note"]
            .as_str()
            .is_some_and(|s| s.contains("2026-09-28"))
    );
    assert_eq!(r["unresolved_days"][0]["date"], "2026-09-28");
    assert!(r["experimental_sgc_low"].is_null());
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn upcoming_super_deadlines_projects_recurrence_and_explicit_schedules() {
    // Recurrence: weekly with anchor before as_of_date, hitting ATO NT Picnic Day worked example (2026-07-30 -> 2026-08-11).
    let weekly = call(
        "upcoming_super_deadlines",
        &json!({
            "as_of_date": "2026-07-30",
            "frequency": "weekly",
            "anchor_date": "2026-07-16",
            "count": 2
        }),
    );
    assert_eq!(weekly["isError"], false, "{weekly}");
    let sc = &weekly["structuredContent"];
    assert_eq!(sc["schedule_mode"], "recurrence");
    assert_eq!(sc["frequency"], "weekly");
    assert_eq!(sc["forecast_scope"], "standard_pathway_forecast");
    assert_eq!(sc["pathway"], "USUAL_7BD");
    let rows = sc["deadlines"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["pay_date"], "2026-07-30");
    assert_eq!(rows[0]["due_date"], "2026-08-11");
    assert_eq!(rows[0]["status"], "SETTLED");
    assert_eq!(rows[0]["holidays_skipped"][0]["date"], "2026-08-03");
    assert_eq!(rows[1]["pay_date"], "2026-08-06");

    // Fortnightly and four_weekly with anchor >= as_of_date.
    let fortnightly = call(
        "upcoming_super_deadlines",
        &json!({
            "as_of_date": "2026-07-01",
            "frequency": "fortnightly",
            "anchor_date": "2026-07-02",
            "count": 2
        }),
    );
    assert_eq!(fortnightly["isError"], false, "{fortnightly}");
    assert_eq!(
        fortnightly["structuredContent"]["deadlines"][1]["pay_date"],
        "2026-07-16"
    );

    let four_weekly = call(
        "upcoming_super_deadlines",
        &json!({
            "as_of_date": "2026-07-01",
            "frequency": "four_weekly",
            "anchor_date": "2026-07-02",
            "count": 2
        }),
    );
    assert_eq!(four_weekly["isError"], false, "{four_weekly}");
    assert_eq!(
        four_weekly["structuredContent"]["deadlines"][1]["pay_date"],
        "2026-07-30"
    );

    // Explicit pay_dates: filters dates before as_of_date, sorts and deduplicates.
    let explicit = call(
        "upcoming_super_deadlines",
        &json!({
            "as_of_date": "2026-07-15",
            "pay_dates": ["2026-07-30", "2026-07-08", "2026-07-15", "2026-07-30"]
        }),
    );
    assert_eq!(explicit["isError"], false, "{explicit}");
    let sc = &explicit["structuredContent"];
    assert_eq!(sc["schedule_mode"], "explicit_pay_dates");
    assert!(sc["frequency"].is_null());
    assert!(sc["anchor_date"].is_null());
    assert_eq!(sc["excluded_before_as_of_count"], 1);
    let rows = sc["deadlines"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["pay_date"], "2026-07-15");
    assert_eq!(rows[1]["pay_date"], "2026-07-30");
    assert_eq!(rows[1]["due_date"], "2026-08-11");
}

#[test]
fn upcoming_super_deadlines_withholds_due_date_for_unresolved_part_day_holidays() {
    let reply = call(
        "upcoming_super_deadlines",
        &json!({
            "as_of_date": "2026-12-10",
            "pay_dates": ["2026-12-16"]
        }),
    );
    assert_eq!(reply["isError"], false, "{reply}");
    let entry = &reply["structuredContent"]["deadlines"][0];
    assert_eq!(entry["pay_date"], "2026-12-16");
    assert_eq!(entry["status"], "UNRESOLVED");
    assert!(entry["due_date"].is_null());
    assert!(entry["possible_due_dates"].as_array().unwrap().len() >= 2);
    assert_eq!(entry["unresolved_days"][0]["date"], "2026-12-24");
    assert_eq!(entry["unresolved_days"][0]["reason"], "PART_DAY_UNRESOLVED");
    assert!(
        entry["due_date_note"]
            .as_str()
            .is_some_and(|s| s.contains("No fixed due date emitted"))
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn upcoming_super_deadlines_validates_inputs_and_calendar_coverage() {
    let cases = [
        (json!({}), "as_of_date must be a YYYY-MM-DD date string"),
        (
            json!({"as_of_date": "2026-06-30", "pay_dates": ["2026-07-02"]}),
            "OUT_OF_COVERAGE: as_of_date",
        ),
        (
            json!({"as_of_date": "2027-09-01", "pay_dates": ["2027-09-02"]}),
            "OUT_OF_COVERAGE: as_of_date",
        ),
        (
            json!({"as_of_date": "2026-07-01"}),
            "supply either 'pay_dates' or a recurrence schedule",
        ),
        (
            json!({
                "as_of_date": "2026-07-01",
                "frequency": "weekly",
                "anchor_date": "2026-07-02",
                "count": 1,
                "pay_dates": ["2026-07-02"]
            }),
            "not both",
        ),
        (
            json!({
                "as_of_date": "2026-07-01",
                "frequency": "monthly",
                "anchor_date": "2026-07-02",
                "count": 2
            }),
            "frequency must be 'weekly', 'fortnightly' or 'four_weekly'",
        ),
        (
            json!({
                "as_of_date": "2026-07-01",
                "frequency": "weekly",
                "count": 2
            }),
            "anchor_date must be a YYYY-MM-DD date string",
        ),
        (
            json!({
                "as_of_date": "2026-07-01",
                "frequency": "weekly",
                "anchor_date": "2026-07-02",
                "count": 0
            }),
            "count must be an integer between 1 and 26",
        ),
        (
            json!({
                "as_of_date": "2026-07-01",
                "frequency": "weekly",
                "anchor_date": "2026-07-02",
                "count": 27
            }),
            "count must be an integer between 1 and 26",
        ),
        (
            json!({"as_of_date": "2026-07-01", "pay_dates": []}),
            "pay_dates must be an array of 1 to 26",
        ),
        (
            json!({"as_of_date": "2026-07-01", "pay_dates": [123]}),
            "pay_dates[0] must be a YYYY-MM-DD date string",
        ),
        (
            json!({"as_of_date": "2026-07-01", "pay_dates": ["2028-01-15"]}),
            "OUT_OF_COVERAGE: pay_dates[0]",
        ),
        (
            json!({"as_of_date": "2026-07-01", "pay_dates": ["2026-02-29"]}),
            "pay_dates[0]: '2026-02-29' is not a YYYY-MM-DD date",
        ),
        (
            json!({
                "as_of_date": "2026-07-01",
                "frequency": "weekly",
                "anchor_date": "2026-06-24",
                "count": 1
            }),
            "OUT_OF_COVERAGE: anchor_date",
        ),
        (
            json!({
                "as_of_date": "2026-07-01",
                "frequency": "weekly",
                "anchor_date": "2028-01-01",
                "count": 1
            }),
            "OUT_OF_COVERAGE: anchor_date",
        ),
        (
            json!({
                "as_of_date": "2027-08-15",
                "frequency": "four_weekly",
                "anchor_date": "2027-08-15",
                "count": 2
            }),
            "OUT_OF_COVERAGE: pay_date",
        ),
        (
            json!({"as_of_date": "2027-08-25", "pay_dates": ["2027-08-27"]}),
            "OUT_OF_COVERAGE: 7-business-day due date for pay_date (2027-08-27)",
        ),
    ];
    for (args, expected) in cases {
        let reply = call("upcoming_super_deadlines", &args);
        assert_eq!(reply["isError"], true, "{args}: {reply}");
        assert!(
            reply["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains(expected),
            "{args}: expected '{expected}' in {}",
            reply["content"][0]["text"]
        );
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn upcoming_super_deadlines_input_schema_and_runtime_agree_on_schedule_modes() {
    let schema = &contracts::tool("upcoming_super_deadlines").unwrap()["inputSchema"];

    // (a) Neither mode, (b) incomplete recurrence, (c) both modes simultaneously,
    // and non-integral / out-of-range float counts -> both reject.
    let invalid = [
        json!({"as_of_date": "2026-07-01"}),
        json!({"as_of_date": "2026-07-01", "frequency": "weekly", "anchor_date": "2026-07-02"}),
        json!({"as_of_date": "2026-07-01", "frequency": "weekly", "anchor_date": "2026-07-02", "count": null}),
        json!({"as_of_date": "2026-07-01", "frequency": "weekly", "anchor_date": "2026-07-02", "count": 1.5}),
        json!({"as_of_date": "2026-07-01", "frequency": "weekly", "anchor_date": "2026-07-02", "count": 0.0}),
        json!({"as_of_date": "2026-07-01", "frequency": "weekly", "anchor_date": "2026-07-02", "count": 27.0}),
        json!({
            "as_of_date": "2026-07-01",
            "frequency": "weekly",
            "anchor_date": "2026-07-02",
            "count": 1,
            "pay_dates": ["2026-07-02"]
        }),
    ];
    for args in invalid {
        assert!(
            contracts::validate_schema(schema, &args).is_err(),
            "schema should reject {args}"
        );
        assert_eq!(
            call("upcoming_super_deadlines", &args)["isError"],
            true,
            "runtime should reject {args}"
        );
    }

    // (d) Valid recurrence (including integral JSON numbers 1.0 and 1e0) and valid explicit pay_dates
    // with explicit nulls for inactive fields -> both accept.
    let sci_one: serde_json::Value = serde_json::from_str(
        r#"{"as_of_date":"2026-07-01","frequency":"weekly","anchor_date":"2026-07-02","count":1e0}"#,
    )
    .unwrap();
    let valid = [
        json!({
            "as_of_date": "2026-07-01",
            "frequency": "weekly",
            "anchor_date": "2026-07-02",
            "count": 1,
            "pay_dates": null
        }),
        json!({
            "as_of_date": "2026-07-01",
            "frequency": "weekly",
            "anchor_date": "2026-07-02",
            "count": 1.0
        }),
        sci_one,
        json!({
            "as_of_date": "2026-07-01",
            "pay_dates": ["2026-07-02"],
            "frequency": null,
            "anchor_date": null,
            "count": null
        }),
    ];
    for args in valid {
        assert!(
            contracts::validate_schema(schema, &args).is_ok(),
            "schema should accept {args}: {:?}",
            contracts::validate_schema(schema, &args)
        );
        assert_eq!(
            call("upcoming_super_deadlines", &args)["isError"],
            false,
            "runtime should accept {args}"
        );
    }
}

/// 12,350.00 x 1.0477, the 2022-23 benchmark rate over a 1-year term, is
/// 12,939.095. The half cent rounds up.
#[test]
fn a_2022_23_minimum_yearly_repayment_on_a_half_cent_rounds_up() {
    let reply = call(
        "review_div7a_loan",
        &json!({
            "year_of_income": "2022-23",
            "year_loan_made": "2021-22",
            "written_agreement": true,
            "terms_in_place_before_lodgment_day": true,
            "maximum_term_years": "1",
            "secured_by_registered_mortgage_over_real_property": false,
            "interest_rate_for_years_after_year_loan_made": "0.0477",
            "amalgamated_loan_unpaid_at_end_of_previous_year": "12350.00",
            "remaining_term_years": "1",
            "payments_applied_during_the_year": "12939.09",
            "loan_id": "fabricated-half-cent-loan"
        }),
    );
    assert_eq!(reply["isError"], false, "{reply}");
    let repayment = &reply["structuredContent"]["minimum_yearly_repayment"];
    assert_eq!(repayment["myr_required"], "12939.10");
    assert_eq!(repayment["shortfall"], "0.01");
}

/// The July 2026 relief disregards the lesser of the qualifying contributions and
/// the excess over the basic cap of 32,500.00.
#[test]
fn contribution_caps_takes_july_2026_transitional_contributions() {
    let facts = json!({
        "kind": "contribution_caps",
        "year": "2026-27",
        "scope_confirmed": true,
        "total_super_balance": "450000.00",
        "concessional_contributions": "35000.00",
        "july_2026_transitional_contributions": "10000.00",
        "unused_concessional_cap": "15000.00",
        "non_concessional_contributions": "0.00",
        "under_75_in_year": true
    });
    let reply = call("calculate_tax_worksheet", &json!({ "facts": facts }));
    assert_eq!(reply["isError"], false, "{reply}");
    let amounts = &reply["structuredContent"]["amounts"];
    assert_eq!(amounts["payday_super_transitional_disregarded"], "2500.00");
    assert_eq!(amounts["counted_concessional_contributions"], "32500.00");
    assert_eq!(amounts["carry_forward_applied"], "0.00");
}
