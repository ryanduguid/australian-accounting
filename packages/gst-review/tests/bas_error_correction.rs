// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Integration tests for LI 2023/32 (F2023L01284) turnover-banded time and
//! value limit checks in `gst-review reconcile-bas`.

use gst_review::api;
use serde_json::Value;
use serde_json::json;

fn single_sale_req(
    start: &str,
    end: &str,
    due_date: Option<&str>,
    ledger_gst: &str,
    lodged_1a: &str,
    lodged_1b: &str,
    extra: Value,
) -> Value {
    let mut period = json!({"label": "P1", "start": start, "end": end});
    if let Some(due) = due_date {
        period["due_date"] = json!(due);
    }
    let gross = format!("{}.00", ledger_gst.parse::<i64>().expect("int") * 11);
    let mut req = json!({
        "basis": "accruals",
        "periods": [period],
        "lodged": {"P1": {"1A": lodged_1a, "1B": lodged_1b}},
        "lines": [{
            "id": "S1",
            "side": "sale",
            "gst_code": "GST",
            "gross": gross,
            "gst": format!("{ledger_gst}.00"),
            "invoice_date": start
        }]
    });
    for (k, v) in extra.as_object().expect("extra object") {
        req[k] = v.clone();
    }
    req
}

fn eval_err(req: &Value) -> String {
    api::evaluate("reconcile-bas", req).expect_err("must refuse")
}

#[test]
fn refuses_without_current_gst_turnover_on_every_trigger() {
    let cases = [
        (
            Some("2025-04-28"),
            json!({"check_error_correction": true, "correction_lodgment_date": "2025-07-28"}),
        ),
        (
            Some("2025-04-28"),
            json!({"correction_lodgment_date": "2025-07-28"}),
        ),
        (Some("2025-04-28"), json!({})),
        (None, json!({"holidays": []})),
    ];
    for (due, extra) in cases {
        let req = single_sale_req("2025-01-01", "2025-03-31", due, "200", "100", "0", extra);
        assert!(eval_err(&req).contains("current_gst_turnover is required"));
    }
}

#[test]
fn refuses_missing_dates_and_contradictory_flag() {
    let no_lodgment = single_sale_req(
        "2025-01-01",
        "2025-03-31",
        Some("2025-04-28"),
        "200",
        "100",
        "0",
        json!({"current_gst_turnover": "5000000"}),
    );
    assert!(eval_err(&no_lodgment).contains("correction_lodgment_date is required"));

    let no_due = single_sale_req(
        "2025-01-01",
        "2025-03-31",
        None,
        "200",
        "100",
        "0",
        json!({"current_gst_turnover": "5000000", "correction_lodgment_date": "2025-07-28"}),
    );
    assert!(eval_err(&no_due).contains("needs due_date"));

    let contradiction = single_sale_req(
        "2025-01-01",
        "2025-03-31",
        Some("2025-04-28"),
        "200",
        "100",
        "0",
        json!({"check_error_correction": false}),
    );
    assert!(eval_err(&contradiction).contains("cannot be false"));

    let off = api::evaluate(
        "reconcile-bas",
        &single_sale_req(
            "2025-01-01",
            "2025-03-31",
            None,
            "100",
            "100",
            "0",
            json!({"check_error_correction": false}),
        ),
    )
    .expect("false without fields succeeds");
    assert!(off.get("error_correction").is_none());
}

#[test]
fn turnover_only_triggers_and_due_date_on_start_succeeds() {
    let turnover_only = single_sale_req(
        "2025-01-01",
        "2025-03-31",
        None,
        "200",
        "100",
        "0",
        json!({"current_gst_turnover": "0"}),
    );
    assert!(eval_err(&turnover_only).contains("correction_lodgment_date is required"));

    let due_on_start = api::evaluate(
        "reconcile-bas",
        &single_sale_req(
            "2025-01-01",
            "2025-03-31",
            Some("2025-01-01"),
            "100",
            "100",
            "0",
            json!({"current_gst_turnover": "0", "correction_lodgment_date": "2025-01-01"}),
        ),
    )
    .expect("due_date equal to start succeeds");
    assert_eq!(
        due_on_start["error_correction"]["periods"][0]["due_date"],
        "2025-01-01"
    );
}

#[test]
fn refuses_malformed_correction_types() {
    let cases = [
        (None, json!({"check_error_correction": "yes"}), "boolean"),
        (
            Some("2025-04-28"),
            json!({"current_gst_turnover": "-1", "correction_lodgment_date": "2025-07-28"}),
            "1000000000000",
        ),
        (
            Some("2025-04-28"),
            json!({"current_gst_turnover": "-0.00", "correction_lodgment_date": "2025-07-28"}),
            "non-negative",
        ),
        (
            Some("2025-04-28"),
            json!({"current_gst_turnover": "1000000000000.01", "correction_lodgment_date": "2025-07-28"}),
            "1000000000000",
        ),
        (
            Some("2025-04-28"),
            json!({"current_gst_turnover": 1000, "correction_lodgment_date": "2025-07-28"}),
            "non-negative",
        ),
        (
            Some("2025-04-28"),
            json!({"current_gst_turnover": "0", "correction_lodgment_date": "bad"}),
            "YYYY-MM-DD",
        ),
        (
            Some("2025-04-28"),
            json!({
                "current_gst_turnover": "0",
                "correction_lodgment_date": "2025-07-28",
                "holidays": "2026-11-02"
            }),
            "holidays",
        ),
    ];
    for (due, extra, needle) in cases {
        let req = single_sale_req("2025-01-01", "2025-03-31", due, "100", "100", "0", extra);
        assert!(eval_err(&req).contains(needle), "{needle}");
    }
}

#[test]
fn refuses_malformed_holidays_and_invalid_date_ordering() {
    let cases = [
        (
            Some("2025-04-28"),
            json!({
                "current_gst_turnover": "0",
                "correction_lodgment_date": "2025-07-28",
                "holidays": ["not-a-date"]
            }),
            "holidays",
        ),
        (
            Some("not-a-date"),
            json!({"current_gst_turnover": "0", "correction_lodgment_date": "2025-07-28"}),
            "due_date must be",
        ),
        (
            Some("2024-12-31"),
            json!({"current_gst_turnover": "0", "correction_lodgment_date": "2025-07-28"}),
            "must not be before its start",
        ),
        (
            Some("2025-04-28"),
            json!({"current_gst_turnover": "0", "correction_lodgment_date": "2025-04-27"}),
            "correction_lodgment_date must not be before",
        ),
    ];
    for (due, extra, needle) in cases {
        let req = single_sale_req("2025-01-01", "2025-03-31", due, "100", "100", "0", extra);
        assert!(eval_err(&req).contains(needle), "{needle}");
    }
}

fn assert_band_case(
    turnover: &str,
    band: &str,
    months: i64,
    limit: &str,
    under: i64,
    at_limit: i64,
) {
    let extra = json!({
        "current_gst_turnover": turnover,
        "correction_lodgment_date": "2025-07-28"
    });
    let under_req = single_sale_req(
        "2025-01-01",
        "2025-03-31",
        Some("2025-04-28"),
        &under.to_string(),
        "0",
        "0",
        extra.clone(),
    );
    let ec = &api::evaluate("reconcile-bas", &under_req).expect("under")["error_correction"];
    assert_eq!(ec["turnover_band"], band, "{turnover}");
    assert_eq!(ec["debit_error_time_limit_months"], months, "{turnover}");
    assert_eq!(ec["debit_error_value_limit"], limit, "{turnover}");
    assert_eq!(ec["within_debit_value_limit"], true, "{turnover}");
    assert_eq!(ec["all_periods_within_limits"], true, "{turnover}");

    let at_req = single_sale_req(
        "2025-01-01",
        "2025-03-31",
        Some("2025-04-28"),
        &at_limit.to_string(),
        "0",
        "0",
        extra,
    );
    let ec_at = &api::evaluate("reconcile-bas", &at_req).expect("at limit")["error_correction"];
    assert_eq!(ec_at["within_debit_value_limit"], false, "{turnover}");
    assert_eq!(ec_at["all_periods_within_limits"], false, "{turnover}");
}

#[test]
fn all_five_turnover_bands_boundaries_and_strict_value_limits() {
    let cases = [
        ("0", "under_20m", 18, "12500", 12_499, 12_500),
        ("19999999.99", "under_20m", 18, "12500", 12_499, 12_500),
        ("20000000", "20m_to_under_100m", 12, "25000", 24_999, 25_000),
        (
            "99999999.99",
            "20m_to_under_100m",
            12,
            "25000",
            24_999,
            25_000,
        ),
        (
            "100000000",
            "100m_to_under_500m",
            12,
            "50000",
            49_999,
            50_000,
        ),
        (
            "499999999.99",
            "100m_to_under_500m",
            12,
            "50000",
            49_999,
            50_000,
        ),
        (
            "500000000.00",
            "500m_to_under_1b",
            12,
            "100000",
            99_999,
            100_000,
        ),
        (
            "999999999.99",
            "500m_to_under_1b",
            12,
            "100000",
            99_999,
            100_000,
        ),
        ("1000000000", "1b_and_over", 12, "560000", 559_999, 560_000),
    ];
    for (turnover, band, months, limit, under, at_limit) in cases {
        assert_band_case(turnover, band, months, limit, under, at_limit);
    }
}

#[test]
fn debit_time_limits_on_and_after_cutoff_and_month_clamping() {
    let run = |start, end, due, lodged| {
        api::evaluate(
            "reconcile-bas",
            &single_sale_req(
                start,
                end,
                Some(due),
                "200",
                "100",
                "0",
                json!({
                    "current_gst_turnover": "1500000",
                    "correction_lodgment_date": lodged
                }),
            ),
        )
        .expect("reconcile")
    };
    let on = run("2025-01-01", "2025-01-31", "2025-02-28", "2026-08-31");
    assert_eq!(
        on["error_correction"]["periods"][0]["debit_error_time_limit"],
        "2026-08-31"
    );
    assert_eq!(
        on["error_correction"]["periods"][0]["within_debit_time_limit"],
        true
    );
    assert_eq!(on["error_correction"]["all_periods_within_limits"], true);

    let late = run("2025-01-01", "2025-01-31", "2025-02-28", "2026-09-01");
    assert_eq!(
        late["error_correction"]["periods"][0]["within_debit_time_limit"],
        false
    );
    assert_eq!(late["error_correction"]["all_periods_within_limits"], false);

    let clamp = run("2025-07-01", "2025-07-31", "2025-08-30", "2027-03-01");
    assert_eq!(
        clamp["error_correction"]["periods"][0]["debit_error_time_limit"],
        "2027-03-01"
    );
    assert_eq!(
        clamp["error_correction"]["periods"][0]["within_debit_time_limit"],
        true
    );
}

#[test]
fn debit_time_limits_shift_weekends_holidays_and_guard_overflow() {
    let holiday = api::evaluate(
        "reconcile-bas",
        &single_sale_req(
            "2025-01-01",
            "2025-03-31",
            Some("2025-04-30"),
            "200",
            "100",
            "0",
            json!({
                "current_gst_turnover": "1500000",
                "correction_lodgment_date": "2026-11-03",
                "holidays": ["2026-11-02"]
            }),
        ),
    )
    .expect("weekend + holiday");
    assert_eq!(
        holiday["error_correction"]["periods"][0]["debit_error_time_limit"],
        "2026-11-03"
    );
    assert_eq!(holiday["facts_used"]["holidays"], json!(["2026-11-02"]));
    assert!(
        holiday["sources"]
            .as_array()
            .expect("sources")
            .iter()
            .any(|v| v.as_str().is_some_and(|s| s.contains("F2023L01284")))
    );
    assert!(
        holiday["not_decided"]
            .as_array()
            .expect("not_decided")
            .iter()
            .any(|v| v.as_str().is_some_and(|s| s.contains("LI 2023/32")))
    );

    let overflow = single_sale_req(
        "9999-01-01",
        "9999-03-31",
        Some("9999-12-31"),
        "200",
        "100",
        "0",
        json!({
            "current_gst_turnover": "1500000",
            "correction_lodgment_date": "9999-12-31"
        }),
    );
    assert!(eval_err(&overflow).contains("out of supported range"));
}

#[test]
fn multi_period_net_sum_credit_offset_and_unlodged() {
    let req = json!({
        "basis": "accruals",
        "current_gst_turnover": "5000000",
        "correction_lodgment_date": "2026-07-28",
        "periods": [
            {"label": "Q1", "start": "2025-07-01", "end": "2025-09-30", "due_date": "2025-10-28"},
            {"label": "Q2", "start": "2025-10-01", "end": "2025-12-31", "due_date": "2026-02-28"},
            {"label": "Q3", "start": "2026-01-01", "end": "2026-03-31"},
            {"label": "Q4", "start": "2026-04-01", "end": "2026-06-30", "due_date": "2026-07-28"}
        ],
        "lodged": {
            "Q1": {"1A": "0", "1B": "0"},
            "Q2": {"1A": "5000", "1B": "0"},
            "Q4": {"1A": "100", "1B": "0"}
        },
        "lines": [
            {"id": "S1", "side": "sale", "gst_code": "GST", "gross": "165000.00", "gst": "15000.00", "invoice_date": "2025-08-01"},
            {"id": "S4", "side": "sale", "gst_code": "GST", "gross": "1100.00", "gst": "100.00", "invoice_date": "2026-05-01"}
        ]
    });
    let out = api::evaluate("reconcile-bas", &req).expect("multi-period offset");
    let ec = &out["error_correction"];
    assert_eq!(ec["total_debit_errors"], "15000");
    assert_eq!(ec["total_credit_errors"], "5000");
    assert_eq!(ec["net_debit_errors"], "10000");
    assert_eq!(ec["within_debit_value_limit"], true);
    assert_eq!(ec["all_periods_within_limits"], true);
    let rows = ec["periods"].as_array().expect("rows");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["error_kind"], "debit");
    assert_eq!(rows[1]["error_kind"], "credit");
    assert_eq!(rows[1]["net_gst_difference"], "-5000");
    assert_eq!(rows[2]["error_kind"], "none");
}

#[test]
fn ineligible_late_debits_and_pre_2012_credits_are_excluded_from_net_totals() {
    let late_req = json!({
        "basis": "accruals",
        "current_gst_turnover": "5000000",
        "correction_lodgment_date": "2026-07-28",
        "periods": [
            {"label": "OLD", "start": "2024-07-01", "end": "2024-09-30", "due_date": "2024-10-28"},
            {"label": "CUR", "start": "2025-07-01", "end": "2025-09-30", "due_date": "2025-10-28"}
        ],
        "lodged": {"OLD": {"1A": "0", "1B": "0"}, "CUR": {"1A": "0", "1B": "0"}},
        "lines": [
            {"id": "S1", "side": "sale", "gst_code": "GST", "gross": "55000.00", "gst": "5000.00", "invoice_date": "2024-08-01"},
            {"id": "S2", "side": "sale", "gst_code": "GST", "gross": "110000.00", "gst": "10000.00", "invoice_date": "2025-08-01"}
        ]
    });
    let late_ec =
        &api::evaluate("reconcile-bas", &late_req).expect("late debit")["error_correction"];
    assert_eq!(late_ec["total_debit_errors"], "10000");
    assert_eq!(late_ec["net_debit_errors"], "10000");
    assert_eq!(late_ec["within_debit_value_limit"], true);
    assert_eq!(late_ec["all_periods_within_limits"], false);

    let pre2012_req = json!({
        "basis": "accruals",
        "current_gst_turnover": "5000000",
        "correction_lodgment_date": "2013-01-28",
        "periods": [
            {"label": "PRE", "start": "2012-04-01", "end": "2012-06-30", "due_date": "2012-07-28"},
            {"label": "ELIG", "start": "2012-07-01", "end": "2012-09-30", "due_date": "2012-10-28"}
        ],
        "lodged": {"PRE": {"1A": "5000", "1B": "0"}, "ELIG": {"1A": "0", "1B": "0"}},
        "lines": [
            {"id": "S1", "side": "sale", "gst_code": "GST", "gross": "165000.00", "gst": "15000.00", "invoice_date": "2012-08-01"}
        ]
    });
    let pre_ec =
        &api::evaluate("reconcile-bas", &pre2012_req).expect("pre-2012 credit")["error_correction"];
    assert_eq!(pre_ec["total_debit_errors"], "15000");
    assert_eq!(pre_ec["total_credit_errors"], "0");
    assert_eq!(pre_ec["net_debit_errors"], "15000");
    assert_eq!(pre_ec["within_debit_value_limit"], false);
    assert_eq!(pre_ec["all_periods_within_limits"], false);
}

#[test]
fn overclaimed_1b_credits_register_as_debit_error() {
    let req = json!({
        "basis": "accruals",
        "current_gst_turnover": "5000000",
        "correction_lodgment_date": "2026-07-28",
        "periods": [{"label": "P1", "start": "2025-07-01", "end": "2025-09-30", "due_date": "2025-10-28"}],
        "lodged": {"P1": {"1A": "0", "1B": "80"}},
        "lines": [{"id": "P1", "side": "purchase", "gst_code": "GST", "gross": "330.00", "gst": "30.00", "invoice_date": "2025-08-01"}]
    });
    let out = api::evaluate("reconcile-bas", &req).expect("overclaimed 1B");
    let p0 = &out["error_correction"]["periods"][0];
    assert_eq!(p0["error_kind"], "debit");
    assert_eq!(p0["net_gst_difference"], "50");
}

#[test]
fn pre_2012_periods_fail_section_6b_and_2012_boundary_passes() {
    let cases = [
        (
            "2012-04-01",
            "2012-06-30",
            "2012-07-28",
            "0",
            "2012-10-28",
            false,
        ),
        (
            "2012-04-01",
            "2012-06-30",
            "2012-07-28",
            "200",
            "2012-10-28",
            false,
        ),
        (
            "2012-07-01",
            "2012-09-30",
            "2012-10-28",
            "0",
            "2013-01-28",
            true,
        ),
    ];
    for (start, end, due, ledger, lodged_on, expected) in cases {
        let req = single_sale_req(
            start,
            end,
            Some(due),
            ledger,
            "100",
            "0",
            json!({
                "current_gst_turnover": "5000000",
                "correction_lodgment_date": lodged_on
            }),
        );
        let ec = &api::evaluate("reconcile-bas", &req).expect("reconcile")["error_correction"];
        assert_eq!(ec["periods"][0]["period_started_from_2012_07_01"], expected);
        assert_eq!(ec["all_periods_within_limits"], expected);
    }
}

#[test]
fn missing_lodged_1b_is_indeterminate_and_fails_closed() {
    let missing_1b = api::evaluate(
        "reconcile-bas",
        &json!({
            "basis": "accruals",
            "current_gst_turnover": "5000000",
            "correction_lodgment_date": "2026-07-28",
            "periods": [{"label": "P1", "start": "2025-07-01", "end": "2025-09-30", "due_date": "2025-10-28"}],
            "lodged": {"P1": {"1A": "100"}},
            "lines": []
        }),
    )
    .expect("missing 1B");
    let p0 = &missing_1b["error_correction"]["periods"][0];
    assert_eq!(p0["error_kind"], "indeterminate");
    assert_eq!(p0["net_gst_difference"], Value::Null);
    assert_eq!(
        missing_1b["error_correction"]["within_debit_value_limit"],
        Value::Null
    );
    assert_eq!(
        missing_1b["error_correction"]["all_periods_within_limits"],
        false
    );
}
