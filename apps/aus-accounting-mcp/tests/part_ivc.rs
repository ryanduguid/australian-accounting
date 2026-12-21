// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! MCP interface tests for `calculate_part_ivc_objection_deadline`.

use aus_accounting_mcp::{contracts, handler::AccountingServer};
use serde_json::{Value, json};

fn call_ok(args: Value) -> Value {
    let reply = AccountingServer.call("calculate_part_ivc_objection_deadline", &args);
    assert_eq!(reply["isError"], false, "unexpected error: {reply}");
    let sc = reply["structuredContent"].clone();
    let schema = &contracts::tool("calculate_part_ivc_objection_deadline").unwrap()["outputSchema"];
    contracts::validate_schema(schema, &sc).expect("output matches outputSchema");
    sc
}

fn call_err(args: Value) -> String {
    let reply = AccountingServer.call("calculate_part_ivc_objection_deadline", &args);
    assert_eq!(reply["isError"], true, "expected error: {reply}");
    reply["content"][0]["text"].as_str().unwrap().to_owned()
}

#[test]
fn original_income_tax_two_and_four_year_deadlines_and_leap_years() {
    // 2-year with explicit review_period_years; leap day 2024-02-29 + 2y -> 2026-02-28 (Sat -> Mon 2026-03-02).
    let two_yr = call_ok(json!({
        "assessment_type": "original_income_tax",
        "income_year": "2023-24",
        "notice_given_date": "2024-02-29",
        "review_period_years": 2,
        "taxpayer_classification": "individual",
        "as_at_date": "2026-03-02"
    }));
    assert_eq!(two_yr["review_period_years"], 2);
    assert_eq!(
        two_yr["review_period_basis"],
        "caller_supplied_review_period"
    );
    assert_eq!(two_yr["provision"], "subparagraph 14ZW(1)(aa)(i)");
    assert_eq!(two_yr["ordinary_period_ends"], "2026-02-28");
    assert_eq!(two_yr["last_day_to_lodge"], "2026-03-02");
    assert_eq!(two_yr["weekend_extended"], true);
    assert_eq!(two_yr["public_holidays_checked"], false);
    assert_eq!(two_yr["timeliness"]["status"], "WITHIN_TIME");

    // 4-year out-of-coverage 2028-02-29 stays conditional even when local_confirmed is true.
    let four_yr = call_ok(json!({
        "assessment_type": "original_income_tax",
        "income_year": "2023-24",
        "notice_given_date": "2024-02-29",
        "review_period_years": 4,
        "taxpayer_classification": "individual",
        "jurisdiction": "NSW",
        "confirm_no_local_holiday_or_office_closure": true,
        "as_at_date": "2028-03-01"
    }));
    assert_eq!(four_yr["provision"], "subparagraph 14ZW(1)(aa)(ii)");
    assert_eq!(four_yr["last_day_to_lodge"], "2028-02-29");
    assert_eq!(four_yr["public_holidays_checked"], false);
    assert_eq!(
        four_yr["timeliness"]["status"],
        "CONDITIONAL_PUBLIC_HOLIDAY_CHECK_REQUIRED"
    );
    assert!(
        four_yr["extension_of_time_note"]
            .as_str()
            .unwrap()
            .contains("14ZW(2)")
    );
    let caveats = four_yr["caveats"].as_array().unwrap();
    let review_note = caveats[1].as_str().unwrap();
    assert!(review_note.contains("s 170(1)"));
    assert!(review_note.contains("pre-2021-22"));
    assert!(review_note.contains("item 3A"));
}

#[test]
fn nationwide_public_holiday_rollover_applies_across_jurisdictions() {
    // Cross-jurisdiction: NSW caller whose deadline lands on VIC AFL Grand Final Friday (2026-09-25)
    // rolls across the weekend to Mon 2026-09-28 under TAA 1953 Sch 1 s 388-52 + ITAA 1997 s 995-1.
    let nsw_on_vic_holiday = call_ok(json!({
        "assessment_type": "original_income_tax",
        "income_year": "2023-24",
        "notice_given_date": "2024-09-25",
        "review_period_years": 2,
        "jurisdiction": "NSW",
        "as_at_date": "2026-09-28"
    }));
    assert_eq!(nsw_on_vic_holiday["last_day_to_lodge"], "2026-09-28");
    assert_eq!(nsw_on_vic_holiday["public_holiday_extended"], true);
    assert_eq!(
        nsw_on_vic_holiday["public_holidays_applied"][0]["date"],
        "2026-09-25"
    );
    assert_eq!(nsw_on_vic_holiday["timeliness"]["status"], "WITHIN_TIME");

    // Cross-jurisdiction settled nationwide rollover: NSW caller on NT Picnic Day (2026-08-03) rolls to Tue 2026-08-04.
    let nsw_on_nt_holiday = call_ok(json!({
        "assessment_type": "original_income_tax",
        "income_year": "2023-24",
        "notice_given_date": "2024-08-03",
        "review_period_years": 2,
        "jurisdiction": "NSW",
        "as_at_date": "2026-08-04"
    }));
    assert_eq!(nsw_on_nt_holiday["last_day_to_lodge"], "2026-08-04");
    assert_eq!(nsw_on_nt_holiday["public_holidays_checked"], true);
    assert_eq!(nsw_on_nt_holiday["public_holiday_extended"], true);
    assert_eq!(
        nsw_on_nt_holiday["public_holidays_applied"][0]["date"],
        "2026-08-03"
    );
    assert_eq!(nsw_on_nt_holiday["timeliness"]["status"], "WITHIN_TIME");
}

#[test]
fn out_of_time_requires_local_confirmation_and_settled_nationwide_coverage() {
    // Settled nationwide rollover (2026-10-05 -> 2026-10-06) with local confirmation omitted -> conditional.
    let unconfirmed = call_ok(json!({
        "assessment_type": "original_income_tax",
        "income_year": "2023-24",
        "notice_given_date": "2024-10-05",
        "review_period_years": 2,
        "as_at_date": "2026-10-07"
    }));
    assert_eq!(unconfirmed["last_day_to_lodge"], "2026-10-06");
    assert_eq!(unconfirmed["public_holidays_checked"], true);
    assert_eq!(
        unconfirmed["local_holidays_and_office_closures_confirmed"],
        false
    );
    assert_eq!(
        unconfirmed["timeliness"]["status"],
        "CONDITIONAL_PUBLIC_HOLIDAY_CHECK_REQUIRED"
    );

    // Same deadline with explicit confirm_no_local_holiday_or_office_closure: true -> definitive OUT_OF_TIME.
    let confirmed = call_ok(json!({
        "assessment_type": "original_income_tax",
        "income_year": "2023-24",
        "notice_given_date": "2024-10-05",
        "review_period_years": 2,
        "confirm_no_local_holiday_or_office_closure": true,
        "as_at_date": "2026-10-07"
    }));
    assert_eq!(
        confirmed["local_holidays_and_office_closures_confirmed"],
        true
    );
    assert_eq!(confirmed["timeliness"]["status"], "OUT_OF_TIME");

    // Unresolved nationwide holiday (2026-09-28 WA King's Birthday) stays conditional even when local confirmation is true.
    let unresolved = call_ok(json!({
        "assessment_type": "original_income_tax",
        "income_year": "2023-24",
        "notice_given_date": "2024-09-28",
        "review_period_years": 2,
        "confirm_no_local_holiday_or_office_closure": true,
        "as_at_date": "2026-09-29"
    }));
    assert_eq!(unresolved["public_holidays_checked"], false);
    assert_eq!(
        unresolved["timeliness"]["status"],
        "CONDITIONAL_PUBLIC_HOLIDAY_CHECK_REQUIRED"
    );
}

#[test]
fn amended_income_tax_requires_amended_before_and_picks_later_deadline() {
    // 60-day rule wins with explicit amended_before: false.
    let sixty_wins = call_ok(json!({
        "assessment_type": "amended_income_tax",
        "income_year": "2024-25",
        "notice_given_date": "2026-10-15",
        "original_notice_given_date": "2024-11-01",
        "amended_before": false,
        "review_period_years": 2
    }));
    assert_eq!(sixty_wins["provision"], "subsection 14ZW(1BA)");
    assert_eq!(sixty_wins["amended_60_day_ends"], "2026-12-14");
    assert_eq!(sixty_wins["original_period_ends"], "2026-11-01");
    assert_eq!(sixty_wins["last_day_to_lodge"], "2026-12-14");

    // Original 4-year deadline wins under s 14ZW(1C) with explicit amended_before: true.
    let orig_wins = call_ok(json!({
        "assessment_type": "amended_income_tax",
        "income_year": "2025-26",
        "notice_given_date": "2026-08-01",
        "original_notice_given_date": "2026-07-15",
        "amended_before": true,
        "first_notice_given_date": "2026-07-01",
        "review_period_years": 4
    }));
    assert_eq!(orig_wins["provision"], "subsection 14ZW(1B)");
    assert_eq!(orig_wins["amended_60_day_ends"], "2026-09-30");
    assert_eq!(orig_wins["original_period_ends"], "2030-07-01");
    assert_eq!(orig_wins["last_day_to_lodge"], "2030-07-01");
}

#[test]
fn unsupported_types_and_dates_refuse_explicitly() {
    for (args, expected) in [
        (
            json!({"assessment_type":"gst_assessment","income_year":"2025-26","notice_given_date":"2026-08-01","review_period_years":4}),
            "UNSUPPORTED_ASSESSMENT_TYPE",
        ),
        (
            json!({"assessment_type":"private_ruling","income_year":"2025-26","notice_given_date":"2026-08-01","review_period_years":4}),
            "UNSUPPORTED_ASSESSMENT_TYPE",
        ),
        (
            json!({"income_year":"2025-26","notice_given_date":"2026-08-01","review_period_years":2}),
            "assessment_type",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-27","notice_given_date":"2026-08-01","review_period_years":2}),
            "income_year",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025","notice_given_date":"2026-08-01","review_period_years":2}),
            "income_year",
        ),
        (
            json!({"assessment_type":"original_income_tax","notice_given_date":"2026-08-01","review_period_years":2}),
            "income_year",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","notice_given_date":"01/08/2026","review_period_years":2}),
            "YYYY-MM-DD",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","review_period_years":2}),
            "notice_given_date",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","as_at_date":123,"review_period_years":2}),
            "as_at_date",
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
fn invalid_review_period_jurisdiction_and_amended_fields_refuse_explicitly() {
    for (args, expected) in [
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","taxpayer_classification":"individual"}),
            "item 3A",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01"}),
            "review_period_years",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","review_period_years":3}),
            "review_period_years",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","review_period_years":2,"taxpayer_classification":"trust"}),
            "taxpayer_classification",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","review_period_years":2,"taxpayer_classification":1}),
            "taxpayer_classification",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","review_period_years":2,"jurisdiction":"XX"}),
            "jurisdiction",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","review_period_years":2,"confirm_no_local_holiday_or_office_closure":"yes"}),
            "confirm_no_local_holiday_or_office_closure",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","review_period_years":2,"original_notice_given_date":"2026-07-01"}),
            "amended_income_tax",
        ),
        (
            json!({"assessment_type":"amended_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","review_period_years":2}),
            "original_notice_given_date",
        ),
        (
            json!({"assessment_type":"amended_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","original_notice_given_date":"2026-07-01","review_period_years":2}),
            "14ZW(1C)",
        ),
        (
            json!({"assessment_type":"amended_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","original_notice_given_date":"2026-07-01","amended_before":"yes","review_period_years":2}),
            "14ZW(1C)",
        ),
        (
            json!({"assessment_type":"original_income_tax","income_year":"2025-26","notice_given_date":"2026-08-01","review_period_years":2,"extra":true}),
            "unsupported arguments",
        ),
    ] {
        assert!(call_err(args).contains(expected), "{expected}");
    }
}
