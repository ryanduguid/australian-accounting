// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Unresolved 2026 public holidays under SGAA 1992 s 6(1): WA King's Birthday
//! (2026-09-28), Melbourne Cup Day (2026-11-03), Christmas Eve evening
//! (2026-12-24) and New Year's Eve evening (2026-12-31). All facts fabricated.

use std::process::Command;

use payday_super_checker::api;
use serde_json::{Value, json};

fn payday(qe_day: &str) -> Value {
    json!({"employee_id": "E1", "qe_day": qe_day, "sg_amount": "120.00"})
}

fn received(mut line: Value, day: &str) -> Value {
    line["remitted"] = json!(day);
    line["remitted_amount"] = json!("120.00");
    line["received"] = json!(day);
    line["matched_amount"] = json!("120.00");
    line
}

fn compute_due(line: Value) -> Value {
    api::evaluate("compute-due", &json!({"line": line})).unwrap()
}

fn assess(lines: Value, as_at: &str) -> Vec<Value> {
    let input = json!({
        "lines": lines,
        "as_at": as_at,
        "allow_stale_gic": true,
        "transition_allocation_confirmed": true,
    });
    api::evaluate("assess", &input)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn bundled_calendar_records_all_four_unresolved_2026_weekdays_separately() {
    let doc: Value = serde_json::from_str(payday_super_checker::calendar::BUNDLED).unwrap();
    let unresolved = doc["unresolved_days"]
        .as_array()
        .expect("unresolved_days array must exist in data/business_days.json");
    let dates: Vec<&str> = unresolved
        .iter()
        .map(|entry| entry["date"].as_str().unwrap())
        .collect();
    assert_eq!(
        dates,
        vec!["2026-09-28", "2026-11-03", "2026-12-24", "2026-12-31"]
    );
    assert!(
        doc["unresolved_note"]
            .as_str()
            .is_some_and(|s| s.contains("Section 6(1)"))
    );
    assert!(
        doc["unresolved_sources"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
}

#[test]
fn add_business_days_fails_closed_when_an_unresolved_day_falls_in_the_window() {
    for (start, n, expected_date) in [
        ("2026-09-21", 7, "2026-09-28"),
        ("2026-10-26", 7, "2026-11-03"),
        ("2026-12-17", 7, "2026-12-24"),
        ("2026-12-24", 7, "2026-12-31"),
    ] {
        let err = api::evaluate("add-business-days", &json!({"date": start, "n": n}))
            .expect_err(&format!("{start} + {n} bd should refuse unresolved window"));
        assert!(err.contains(expected_date), "{start} + {n}: {err}");
    }
}

#[test]
fn compute_due_refuses_single_fixed_due_date_across_all_four_unresolved_days() {
    for (qe_day, expected_possible, unresolved_token) in [
        ("2026-09-16", vec!["2026-09-28", "2026-09-29"], "2026-09-28"),
        ("2026-09-21", vec!["2026-10-01", "2026-10-02"], "2026-09-28"),
        ("2026-10-23", vec!["2026-11-03", "2026-11-04"], "2026-11-03"),
        (
            "2026-12-17",
            vec!["2026-12-30", "2026-12-31", "2027-01-04"],
            "2026-12-24",
        ),
        ("2026-12-24", vec!["2027-01-07", "2027-01-08"], "2026-12-31"),
    ] {
        let dl = compute_due(payday(qe_day));
        assert!(
            dl["due"].is_null(),
            "{qe_day} must not emit fixed due: {dl}"
        );
        assert_eq!(dl["status"], "UNRESOLVED", "{qe_day}: {dl}");
        let got_possible: Vec<&str> = dl["possible_dues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(got_possible, expected_possible, "{qe_day}: {dl}");
        assert!(
            dl["due_date_note"]
                .as_str()
                .is_some_and(|s| s.contains(unresolved_token)),
            "{qe_day}: {dl}"
        );
        let caveats = dl["caveats"].to_string();
        assert!(caveats.contains(unresolved_token), "{qe_day}: {caveats}");
    }
}

#[test]
fn section_18c2_extended_period_dominance_distinguishes_affected_and_unaffected() {
    // 10 business days after 2026-09-21 (2026-10-06 + 7bd = 2026-10-15) is strictly
    // earlier than the 20-business-day item 1 period (2026-10-21 or 2026-10-22), so
    // item 1 dominates and 2026-09-28 leaves the deadline unresolved.
    let mut dominated_by_item1 = payday("2026-09-21");
    dominated_by_item1["first_to_fund"] = json!(true);
    dominated_by_item1["out_of_cycle"] = json!(true);
    dominated_by_item1["next_standard_qe_day"] = json!("2026-10-06");
    let dl1 = compute_due(dominated_by_item1);
    assert!(dl1["due"].is_null(), "{dl1}");
    assert_eq!(dl1["status"], "UNRESOLVED");
    assert_eq!(dl1["possible_dues"], json!(["2026-10-21", "2026-10-22"]));

    // 2026-10-14 + 7bd = 2026-10-23, strictly later than both candidate 20bd dates
    // (2026-10-21 and 2026-10-22), so item 2 dominates and the row is unaffected.
    let mut dominated_by_item2 = payday("2026-09-21");
    dominated_by_item2["first_to_fund"] = json!(true);
    dominated_by_item2["out_of_cycle"] = json!(true);
    dominated_by_item2["next_standard_qe_day"] = json!("2026-10-14");
    let dl2 = compute_due(dominated_by_item2);
    assert_eq!(dl2["due"], "2026-10-23", "{dl2}");
    assert_eq!(dl2["pathway"], "OUT_OF_CYCLE");
    assert!(dl2.get("status").is_none());
    assert!(dl2.get("due_date_note").is_none());

    // Boundary tie-or-later: 2026-10-13 + 7bd = 2026-10-22 matches or exceeds both
    // candidate 20bd dates (2026-10-21, 2026-10-22), settling at 2026-10-22.
    let mut tie_to_item2 = payday("2026-09-21");
    tie_to_item2["first_to_fund"] = json!(true);
    tie_to_item2["out_of_cycle"] = json!(true);
    tie_to_item2["next_standard_qe_day"] = json!("2026-10-13");
    let dl3 = compute_due(tie_to_item2);
    assert_eq!(dl3["due"], "2026-10-22", "{dl3}");
    assert_eq!(dl3["pathway"], "OUT_OF_CYCLE");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn assess_fails_closed_and_withholds_sgc_when_unresolved_day_affects_outcome() {
    // 1. Received in the unresolved window (2026-10-02 between 10-01 and 10-02): UNKNOWN.
    let boundary = &assess(
        json!([received(payday("2026-09-21"), "2026-10-02")]),
        "2026-10-20",
    )[0];
    assert_eq!(boundary["verdict"], "UNKNOWN", "{boundary}");
    assert_eq!(boundary["horizon_verdicts"], json!(["LATE", "ON_TIME"]));
    assert!(boundary["deadline"]["due"].is_null());
    assert!(boundary["days_late"].is_null());
    assert!(boundary["final_shortfall"].is_null());
    assert!(boundary["sgc_low"].is_null());
    assert!(boundary["sgc_high"].is_null());

    // 2. Received after both candidates (2026-10-15 > 10-02): days_late and SGC depend
    // on the unresolved day, so SGC is withheld and verdict stays UNKNOWN.
    let late_but_ambiguous = &assess(
        json!([received(payday("2026-09-21"), "2026-10-15")]),
        "2026-10-20",
    )[0];
    assert_eq!(
        late_but_ambiguous["verdict"], "UNKNOWN",
        "{late_but_ambiguous}"
    );
    assert!(late_but_ambiguous["deadline"]["due"].is_null());
    assert!(late_but_ambiguous["days_late"].is_null());
    assert!(late_but_ambiguous["base_shortfall"].is_null());
    assert!(late_but_ambiguous["final_shortfall"].is_null());
    assert!(late_but_ambiguous["nec"].is_null());
    assert!(late_but_ambiguous["sgc_low"].is_null());
    assert!(late_but_ambiguous["sgc_high"].is_null());

    // 3. Unaffected ON_TIME: received on or before earliest candidate (2026-09-30 <= 10-01).
    let on_time = &assess(
        json!([received(payday("2026-09-21"), "2026-09-30")]),
        "2026-10-20",
    )[0];
    assert_eq!(on_time["verdict"], "ON_TIME", "{on_time}");
    assert!(on_time["deadline"]["due"].is_null());
    assert!(on_time["sgc_low"].is_null());

    // 4. Unfunded past earliest candidate or past all candidates (Melbourne Cup window):
    // fails closed with SGC withheld.
    let open_window = &assess(json!([payday("2026-10-26")]), "2026-11-05")[0];
    assert_eq!(open_window["verdict"], "UNKNOWN", "{open_window}");
    assert_eq!(
        open_window["horizon_verdicts"],
        json!(["UNPAID", "NOT_YET_DUE"])
    );
    assert!(open_window["final_shortfall"].is_null());

    let past_both = &assess(json!([payday("2026-10-26")]), "2026-11-10")[0];
    assert_eq!(past_both["verdict"], "UNKNOWN", "{past_both}");
    assert!(past_both["final_shortfall"].is_null());
    assert!(past_both["sgc_high"].is_null());

    // 5. Remitted on 2026-11-05 inside [2026-11-04, 2026-11-05] -> LATE or AT_RISK.
    let mut remitted = payday("2026-10-26");
    remitted["remitted"] = json!("2026-11-05");
    remitted["remitted_amount"] = json!("120.00");
    let rem_row = &assess(json!([remitted]), "2026-11-10")[0];
    assert_eq!(rem_row["verdict"], "UNKNOWN", "{rem_row}");
    assert_eq!(rem_row["horizon_verdicts"], json!(["LATE", "AT_RISK"]));
    assert!(rem_row["sgc_low"].is_null());
}

#[test]
fn item4_alignment_from_a_settled_later_deadline_resolves_an_earlier_unresolved_row() {
    let mut anchor = payday("2026-10-06");
    anchor["out_of_cycle"] = json!(true);
    anchor["next_standard_qe_day"] = json!("2026-11-04");
    anchor = received(anchor, "2026-11-10");

    let follower = received(payday("2026-10-23"), "2026-11-04");
    let rows = assess(json!([anchor, follower]), "2026-11-20");
    assert_eq!(rows[0]["verdict"], "ON_TIME");
    assert_eq!(rows[0]["deadline"]["due"], "2026-11-13");
    assert_eq!(rows[1]["verdict"], "ON_TIME");
    assert_eq!(rows[1]["deadline"]["pathway"], "ITEM4_ALIGNED");
    assert_eq!(rows[1]["deadline"]["due"], "2026-11-13");
    assert!(rows[1]["deadline"].get("status").is_none());
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn cli_exits_two_and_withholds_sgc_for_unresolved_rows_until_overridden() {
    let dir = std::env::temp_dir().join(format!("payday-unres-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let csv = dir.join("pay.csv");
    let report = dir.join("report.csv");
    std::fs::write(
        &csv,
        "employee_id,payment_date,sg_amount,remitted_date,fund_received_date,first_contribution_to_fund,out_of_cycle,next_standard_payday,defined_benefit,remitted_amount,matched_amount\n\
         E1,2026-09-21,120.00,2026-10-15,2026-10-15,no,no,,no,120.00,120.00\n",
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_payday-super-check"))
        .args([
            csv.to_str().unwrap(),
            "--as-at",
            "2026-10-20",
            "--confirm-transition-allocation",
            "-o",
            report.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report_text = std::fs::read_to_string(&report).unwrap();
    assert!(report_text.contains("UNKNOWN"), "{report_text}");
    assert!(report_text.contains("2026-09-28"), "{report_text}");

    let ov = dir.join("override.json");
    std::fs::write(
        &ov,
        r#"{"add": [{"date": "2026-09-28", "name": "King's Birthday", "jurisdictions": ["WA"], "provisional": false}]}"#,
    )
    .unwrap();
    let out_ov = Command::new(env!("CARGO_BIN_EXE_payday-super-check"))
        .args([
            csv.to_str().unwrap(),
            "--as-at",
            "2026-10-20",
            "--confirm-transition-allocation",
            "--holidays-override",
            ov.to_str().unwrap(),
            "-o",
            report.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        out_ov.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&out_ov.stderr)
    );
    let settled_report = std::fs::read_to_string(&report).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        settled_report.contains(",2026-10-02,LATE,13,"),
        "{settled_report}"
    );
}

#[test]
fn api_evaluate_accepts_custom_calendar_unresolved_days() {
    let dl = api::evaluate(
        "compute-due",
        &json!({
            "line": payday("2026-08-03"),
            "calendar": {
                "verified_from": "2026-07-01",
                "verified_until": "2027-06-30",
                "holidays": [],
                "unresolved_days": [
                    {
                        "day": "2026-08-05",
                        "name": "Custom Unresolved Day",
                        "jurisdictions": ["NSW"],
                    }
                ],
            },
        }),
    )
    .unwrap();
    assert_eq!(dl["status"], "UNRESOLVED", "{dl}");
    assert_eq!(
        dl["possible_dues"],
        json!(["2026-08-12", "2026-08-13"]),
        "{dl}"
    );
}

#[test]
fn unresolved_stale_prepayment_partial_receipt_and_zero_sg_cases_withhold_verdict() {
    // 1. Stale pre-payment (< earliest_prepayment_day) on unresolved window.
    let stale = &assess(
        json!([received(payday("2026-09-21"), "2025-09-01")]),
        "2026-10-20",
    )[0];
    assert_eq!(stale["verdict"], "UNKNOWN", "{stale}");
    assert_eq!(
        stale["horizon_verdicts"],
        json!(["LATE", "LATE"]),
        "{stale}"
    );

    // 2. Partial and full receipts inside unresolved due window (2026-10-02 in [10-01, 10-02]).
    let mut part = payday("2026-09-21");
    part["remitted"] = json!("2026-10-02");
    part["remitted_amount"] = json!("60.00");
    part["received"] = json!("2026-10-02");
    part["matched_amount"] = json!("60.00");

    let part_open = &assess(json!([part.clone()]), "2026-10-02")[0];
    assert_eq!(part_open["verdict"], "UNKNOWN", "{part_open}");
    assert_eq!(
        part_open["horizon_verdicts"],
        json!(["LATE", "NOT_YET_DUE"]),
        "{part_open}"
    );

    let part_closed = &assess(json!([part]), "2026-10-05")[0];
    assert_eq!(part_closed["verdict"], "UNKNOWN", "{part_closed}");
    assert_eq!(
        part_closed["horizon_verdicts"],
        json!(["LATE", "UNPAID"]),
        "{part_closed}"
    );

    let full = &assess(
        json!([received(payday("2026-09-21"), "2026-10-02")]),
        "2026-10-05",
    )[0];
    assert_eq!(full["verdict"], "UNKNOWN", "{full}");
    assert_eq!(
        full["horizon_verdicts"],
        json!(["LATE", "ON_TIME"]),
        "{full}"
    );

    // 3. Zero SG row checked inside (due_min, due_max] notes ambiguity.
    let mut zero_sg = payday("2026-09-21");
    zero_sg["sg_amount"] = json!("0.00");
    let zero_row = &assess(json!([zero_sg]), "2026-10-02")[0];
    let caveats = zero_row["caveats"].as_array().unwrap();
    assert!(
        caveats.iter().any(|c| c
            .as_str()
            .unwrap()
            .contains("may already have passed, and this row records no SG amount")),
        "{zero_row}"
    );
}

#[test]
fn unresolved_returned_receipt_cases_cover_second_receipt_and_covered_late_replacement() {
    // Second receipt on a first_to_fund row with unresolved later window [2026-10-01, 2026-10-02].
    let mut two_receipts = payday("2026-09-21");
    two_receipts["first_to_fund"] = json!(true);
    two_receipts["events"] = json!([
        {"event": "received", "event_date": "2026-09-29", "amount": "60.00"},
        {"event": "received", "event_date": "2026-10-10", "amount": "60.00"},
    ]);
    let split = &assess(json!([two_receipts]), "2026-10-25")[0];
    assert_eq!(split["verdict"], "UNKNOWN", "{split}");
    assert!(
        split["caveats"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c.as_str().unwrap().contains("2026-10-01 to 2026-10-02")),
        "{split}"
    );

    // Rejected receipt replaced cleanly by an allocated late receipt across unresolved window.
    let mut replaced = payday("2026-09-21");
    replaced["events"] = json!([
        {"event": "received", "event_date": "2026-09-25", "amount": "120.00"},
        {"event": "returned", "event_date": "2026-09-26", "amount": "120.00", "receipt_date": "2026-09-25"},
        {"event": "received", "event_date": "2026-10-05", "amount": "120.00"},
        {"event": "allocated", "event_date": "2026-10-05", "amount": "120.00", "receipt_date": "2026-10-05"},
    ]);
    let late_rep = &assess(json!([replaced]), "2026-10-20")[0];
    assert_eq!(late_rep["verdict"], "UNKNOWN", "{late_rep}");
    assert_eq!(
        late_rep["horizon_verdicts"],
        json!(["LATE", "LATE"]),
        "{late_rep}"
    );
    assert!(late_rep["sgc_low"].is_null());
}

#[test]
fn unresolved_late_replacement_allocated_at_assessment_emits_unpaid_late() {
    let mut alloc_at_assess = payday("2026-09-21");
    alloc_at_assess["events"] = json!([
        {"event": "received", "event_date": "2026-09-25", "amount": "120.00"},
        {"event": "returned", "event_date": "2026-09-26", "amount": "120.00", "receipt_date": "2026-09-25"},
        {"event": "received", "event_date": "2026-10-05", "amount": "120.00"},
        {"event": "allocated", "event_date": "2026-10-15", "amount": "120.00", "receipt_date": "2026-10-05"},
    ]);
    let late_assess = api::evaluate(
        "assess",
        &json!({
            "lines": [alloc_at_assess],
            "as_at": "2026-10-20",
            "assessment_date": "2026-10-15",
            "allow_stale_gic": true,
            "transition_allocation_confirmed": true,
        }),
    )
    .unwrap();
    let row = &late_assess.as_array().unwrap()[0];
    assert_eq!(row["verdict"], "UNKNOWN", "{row}");
    assert_eq!(row["horizon_verdicts"], json!(["UNPAID", "LATE"]), "{row}");
    assert!(
        row["caveats"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c.as_str().unwrap().contains("before the assessment")),
        "{row}"
    );
    assert!(row["days_late"].is_null());
    assert!(row["sgc_low"].is_null());
}

#[test]
fn derive_explains_unresolved_out_of_cycle_deadline() {
    let derived = payday_super_checker::derivation::derive(&json!({
        "qe_day": "2026-10-01",
        "out_of_cycle": true,
        "next_standard_qe_day": "2026-10-26",
    }))
    .unwrap();
    assert_eq!(derived["result"]["status"], "UNRESOLVED", "{derived}");
    assert_eq!(
        derived["result"]["possible_dues"],
        json!(["2026-11-04", "2026-11-05"]),
        "{derived}"
    );
    let steps = derived["steps"].as_array().unwrap();
    let ooc = steps
        .iter()
        .find(|s| s["id"] == "out-of-cycle")
        .expect("out-of-cycle step");
    assert!(
        ooc["working"]
            .as_str()
            .unwrap()
            .contains("2026-11-04 to 2026-11-05 (unresolved holiday window)"),
        "{ooc}"
    );

    let latest = payday_super_checker::derivation::derive(&json!({
        "qe_day": "2026-12-23",
        "first_to_fund": true,
        "out_of_cycle": true,
        "next_standard_qe_day": "2027-01-15",
    }))
    .unwrap();
    assert_eq!(latest["result"]["pathway"], "S18C_2_LATEST", "{latest}");
    let due_step = latest["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "due-date")
        .expect("due-date step");
    assert_eq!(
        due_step["authority"], "SGAA 1992 s 18C(2); F2026L00784 s 5",
        "{due_step}"
    );
}

#[test]
fn dec_21_payday_with_jan_5_receipt_withholds_fixed_due_date_days_late_and_sgc() {
    let rows = assess(
        json!([received(payday("2026-12-21"), "2027-01-05")]),
        "2027-02-01",
    );
    let row = &rows[0];
    assert_eq!(row["verdict"], "UNKNOWN", "{row}");
    assert_eq!(row["horizon_verdicts"], json!(["LATE", "ON_TIME"]), "{row}");
    assert!(row["deadline"]["due"].is_null(), "{row}");
    assert_eq!(row["deadline"]["status"], "UNRESOLVED", "{row}");
    assert_eq!(
        row["deadline"]["possible_dues"],
        json!(["2027-01-04", "2027-01-05", "2027-01-06"]),
        "{row}"
    );
    assert!(row["days_late"].is_null(), "{row}");
    assert!(row["sgc_low"].is_null(), "{row}");
    assert!(row["sgc_high"].is_null(), "{row}");
}

#[test]
fn item4_preserves_wider_confirmed_ceiling_when_second_same_day_row_has_higher_floor() {
    let mut row_a = received(payday("2026-12-23"), "2026-12-23");
    row_a["first_to_fund"] = json!(true);
    let mut row_b = received(payday("2026-12-23"), "2026-12-23");
    row_b["out_of_cycle"] = json!(true);
    row_b["next_standard_qe_day"] = json!("2027-01-15");
    let row_c = received(payday("2027-01-04"), "2027-01-28");

    let rows = assess(json!([row_a, row_b, row_c]), "2027-02-15");
    assert_eq!(rows[2]["verdict"], "UNKNOWN", "{}", rows[2]);
    assert_eq!(
        rows[2]["horizon_verdicts"],
        json!(["LATE", "ON_TIME"]),
        "{}",
        rows[2]
    );
    assert!(rows[2]["deadline"]["due"].is_null(), "{}", rows[2]);
    assert_eq!(rows[2]["deadline"]["status"], "UNRESOLVED", "{}", rows[2]);
    assert_eq!(
        rows[2]["deadline"]["possible_dues"],
        json!(["2027-01-27", "2027-01-28"]),
        "{}",
        rows[2]
    );
    assert!(rows[2]["days_late"].is_null(), "{}", rows[2]);
    assert!(rows[2]["sgc_low"].is_null(), "{}", rows[2]);
}

#[test]
fn worked_2026_payday_calendar_settled_dates_across_public_holidays() {
    for (qe_day, expected_due) in [
        ("2026-07-30", "2026-08-11"),
        ("2026-09-15", "2026-09-24"),
        ("2026-09-28", "2026-10-08"),
        ("2026-10-01", "2026-10-13"),
        ("2026-10-02", "2026-10-14"),
        ("2026-10-05", "2026-10-14"),
        ("2026-10-22", "2026-11-02"),
        ("2026-11-03", "2026-11-12"),
    ] {
        let dl = compute_due(payday(qe_day));
        assert_eq!(dl["due"], expected_due, "{qe_day}: {dl}");
        assert_eq!(dl["pathway"], "USUAL_7BD", "{qe_day}: {dl}");
        assert!(dl.get("status").is_none(), "{qe_day}: {dl}");
    }
}

fn bundled_holidays_for_calendar(extra: &[(&str, &str, &str)]) -> Value {
    let doc: Value = serde_json::from_str(payday_super_checker::calendar::BUNDLED).unwrap();
    let mut holidays: Vec<Value> = doc["non_business_days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| {
            json!({
                "day": h["date"],
                "name": h["name"],
                "jurisdictions": h["jurisdictions"],
                "provisional": h["provisional"],
            })
        })
        .collect();
    for (day, name, jurisdiction) in extra {
        holidays.push(json!({
            "day": day,
            "name": name,
            "jurisdictions": [jurisdiction],
            "provisional": false,
        }));
    }
    json!({
        "verified_from": doc["verified_from"],
        "verified_until": doc["verified_until"],
        "holidays": holidays,
        "unresolved_days": [],
    })
}

#[test]
fn worked_2026_payday_calendar_cross_checks_28_sep_and_3_nov_readings() {
    let narrow_calendar = bundled_holidays_for_calendar(&[]);
    let ato_table_calendar = bundled_holidays_for_calendar(&[
        ("2026-09-28", "King's Birthday", "WA"),
        ("2026-11-03", "Melbourne Cup Day", "VIC"),
    ]);
    for (qe_day, narrow_due, ato_table_due) in [
        ("2026-09-16", "2026-09-28", "2026-09-29"),
        ("2026-09-17", "2026-09-29", "2026-09-30"),
        ("2026-09-21", "2026-10-01", "2026-10-02"),
        ("2026-09-24", "2026-10-07", "2026-10-08"),
        ("2026-10-23", "2026-11-03", "2026-11-04"),
        ("2026-10-26", "2026-11-04", "2026-11-05"),
        ("2026-10-29", "2026-11-09", "2026-11-10"),
        ("2026-11-02", "2026-11-11", "2026-11-12"),
    ] {
        let default_dl = compute_due(payday(qe_day));
        assert_eq!(default_dl["status"], "UNRESOLVED", "{qe_day}: {default_dl}");
        assert!(default_dl["due"].is_null(), "{qe_day}: {default_dl}");
        assert_eq!(
            default_dl["possible_dues"],
            json!([narrow_due, ato_table_due]),
            "{qe_day}: {default_dl}"
        );

        let narrow_dl = api::evaluate(
            "compute-due",
            &json!({"line": payday(qe_day), "calendar": &narrow_calendar}),
        )
        .unwrap();
        assert_eq!(narrow_dl["due"], narrow_due, "narrow {qe_day}: {narrow_dl}");

        let ato_dl = api::evaluate(
            "compute-due",
            &json!({"line": payday(qe_day), "calendar": &ato_table_calendar}),
        )
        .unwrap();
        assert_eq!(ato_dl["due"], ato_table_due, "ato-table {qe_day}: {ato_dl}");
    }
}

/// Assess with 28 September 2026 settled by an override: a holiday, or a business day.
fn assess_settled(lines: &Value, as_at: &str, holiday: bool) -> Vec<Value> {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("settled-{as_at}-{holiday}.json"));
    let day = "2026-09-28";
    let entry = json!([{"date": day, "name": "King's Birthday", "jurisdictions": ["WA"]}]);
    let settled = if holiday {
        json!({"add": entry})
    } else {
        json!({"remove": [day]})
    };
    std::fs::write(&path, settled.to_string()).unwrap();
    let input = json!({"lines": lines, "as_at": as_at, "allow_stale_gic": true,
        "calendar": {"override_path": path.to_str().unwrap()}});
    api::evaluate("assess", &input)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn first_payday(received: &str) -> Value {
    json!({"employee_id": "E1", "qe_day": "2026-08-28", "sg_amount": "1000.00",
        "received": received, "matched_amount": "1000.00", "first_to_fund": true, "row": 2})
}

fn later_payday(qe_day: &str, row: i64) -> Value {
    json!({"employee_id": "E1", "qe_day": qe_day, "sg_amount": "1000.00", "row": row})
}

/// SGAA 1992 s 18C(2) item 4 extends a later payday only to the latest day for an
/// earlier contribution that 'was applied under subsection (1)', so was on time.
/// Whether one received on 29 September was on time turns on 28 September.
#[test]
fn a_receipt_whose_timeliness_is_open_leaves_the_linked_payday_unresolved() {
    let lines = json!([
        first_payday("2026-09-29"),
        later_payday("2026-08-31", 3),
        later_payday("2026-09-01", 4),
    ]);
    let rows = assess(lines, "2026-11-28");
    for (row, own) in [(&rows[1], "2026-09-09"), (&rows[2], "2026-09-10")] {
        assert_eq!(row["verdict"], "UNKNOWN", "{row}");
        assert_eq!(row["horizon_verdicts"], json!(["UNPAID", "UNPAID"]));
        assert_eq!(row["deadline"]["possible_dues"], json!([own, "2026-09-29"]));
        assert_eq!(row["deadline"]["pathway"], "S18C_2_LATEST");
        for key in ["days_late", "final_shortfall", "sgc_low", "sgc_high"] {
            assert!(row[key].is_null(), "{key}: {row}");
        }
        assert!(row["deadline"]["due"].is_null(), "{row}");
        assert!(row["caveats"].to_string().contains("on some readings"));
    }
    assert_eq!(rows[0]["deadline"]["pathway"], "EXTENDED_20BD");
}

#[test]
fn a_receipt_on_time_or_late_on_every_reading_keeps_a_firm_result() {
    // Late whether or not 28 September is a holiday: the later payday is not extended.
    let rows = assess(
        json!([first_payday("2026-09-30"), later_payday("2026-08-31", 3)]),
        "2026-11-28",
    );
    assert_eq!(rows[1]["verdict"], "UNPAID", "{}", rows[1]);
    assert_eq!(rows[1]["deadline"]["due"], "2026-09-09");
    assert_eq!(rows[1]["days_late"], 80);

    // On time on both, with a due date that does not turn on 28 September.
    let mut early = first_payday("2026-09-21");
    early["qe_day"] = json!("2026-08-24");
    let rows = assess(json!([early, later_payday("2026-08-31", 3)]), "2026-11-28");
    assert_eq!(rows[1]["verdict"], "UNPAID", "{}", rows[1]);
    assert_eq!(rows[1]["deadline"]["due"], "2026-09-21");
    assert_eq!(rows[1]["deadline"]["pathway"], "ITEM4_ALIGNED");
    assert_eq!(rows[1]["days_late"], 68);
}

/// A return on 1 October of a 24 September receipt is inside the fund's 3 business
/// days only if 28 September is a holiday, so only then does the kept amount count.
#[test]
fn a_return_whose_3_business_days_are_open_leaves_the_linked_payday_unresolved() {
    // The payday of 27 August is due on 24 September, before the open day.
    for (first_day, later_day) in [("2026-08-31", "2026-09-01"), ("2026-08-27", "2026-08-31")] {
        let mut first = later_payday(first_day, 2);
        first["first_to_fund"] = json!(true);
        first["events"] = json!([
            {"event": "received", "event_date": "2026-09-24", "amount": "1000.00"},
            {"event": "returned", "event_date": "2026-10-01", "amount": "400.00",
             "receipt_date": "2026-09-24"},
            {"event": "allocated", "event_date": "2026-09-24", "amount": "600.00",
             "receipt_date": "2026-09-24"},
        ]);
        let lines = json!([first, later_payday(later_day, 3)]);
        let row = &assess(lines.clone(), "2026-11-28")[1];
        let [business, holiday] = [false, true]
            .map(|day| assess_settled(&lines, "2026-11-28", day)[1]["deadline"]["due"].clone());
        assert_ne!(business, holiday);
        assert_eq!(row["verdict"], "UNKNOWN", "{row}");
        assert_eq!(row["deadline"]["possible_dues"], json!([business, holiday]));
    }
}

/// The open days move both deadlines alike, so item 4 extends neither.
#[test]
fn a_deadline_item_4_extends_on_no_reading_is_not_said_to_be_extended() {
    for (first_day, on, later_day, possible) in [
        (
            "2026-12-22",
            "2026-12-29",
            "2026-12-23",
            json!(["2027-01-06", "2027-01-07", "2027-01-08"]),
        ),
        (
            "2026-09-18",
            "2026-09-22",
            "2026-09-19",
            json!(["2026-09-30", "2026-10-01"]),
        ),
    ] {
        let lines = json!([received(payday(first_day), on), payday(later_day)]);
        let row = &assess(lines, "2027-01-20")[1];
        assert_eq!(row["verdict"], "UNKNOWN", "{row}");
        assert_eq!(row["deadline"]["possible_dues"], possible, "{row}");
        assert_eq!(row["deadline"]["pathway"], "USUAL_7BD", "{row}");
        assert!(!row["caveats"].to_string().contains("item 4"), "{row}");
    }

    // Item 1 or 2 decides this earlier deadline, depending on the reading.
    let mut earlier = payday("2026-12-23");
    earlier["first_to_fund"] = json!(true);
    earlier["out_of_cycle"] = json!(true);
    earlier["next_standard_qe_day"] = json!("2027-01-15");
    let row = &assess(json!([earlier, payday("2026-12-24")]), "2027-02-15")[0];
    assert_eq!(row["deadline"]["pathway"], "S18C_2_LATEST", "{row}");
    assert!(!row["caveats"].to_string().contains("item 4"), "{row}");
}

/// The first receipt, on 15 January, is on time only if both evenings are holidays.
/// The later payday is due on 5 or 6 January otherwise, and never on 7 January.
#[test]
fn an_unresolved_linked_payday_lists_only_dates_a_reading_gives() {
    let mut first = received(payday("2026-12-13"), "2027-01-15");
    first["first_to_fund"] = json!(true);
    let row = &assess(json!([first, payday("2026-12-22")]), "2027-02-01")[1];
    assert_eq!(
        row["deadline"]["possible_dues"],
        json!(["2027-01-05", "2027-01-06", "2027-01-15"]),
        "{row}"
    );
}

/// If 28 September is a business day the first payday was due on 8 October, as the
/// later one is. If it is a holiday the return is a rejection, so nothing is left to
/// extend the later payday. Neither reading extends it to 9 October.
#[test]
fn a_possible_extension_that_no_reading_gives_is_dropped() {
    let mut first = later_payday("2026-09-08", 2);
    first["first_to_fund"] = json!(true);
    first["events"] = json!([
        {"event": "received", "event_date": "2026-09-24", "amount": "1000.00"},
        {"event": "returned", "event_date": "2026-10-01", "amount": "1000.00",
         "receipt_date": "2026-09-24"},
    ]);
    let row = &assess(json!([first, later_payday("2026-09-28", 3)]), "2026-11-28")[1];
    assert_eq!(row["verdict"], "UNPAID", "{row}");
    assert_eq!(row["deadline"]["due"], "2026-10-08", "{row}");
    assert!(row["deadline"]["possible_item4_due"].is_null(), "{row}");
}

/// A first contribution for 31 August with 400.00 received on 5 September, after one
/// for 28 August received on 29 September. Item 4 allows the rest until 29 September,
/// but only if 28 September is a holiday.
fn second_receipt_open(rest: Option<&str>) -> Value {
    let mut later = later_payday("2026-08-31", 3);
    later["first_to_fund"] = json!(true);
    let mut events =
        vec![json!({"event": "received", "event_date": "2026-09-05", "amount": "400.00"})];
    events.extend(
        rest.map(|day| json!({"event": "received", "event_date": day, "amount": "600.00"})),
    );
    later["events"] = json!(events);
    json!([first_payday("2026-09-29"), later])
}

#[test]
fn a_second_receipt_names_the_latest_day_item_4_can_give() {
    let row = &assess(second_receipt_open(Some("2026-09-29")), "2026-11-28")[1];
    assert_eq!(row["verdict"], "UNKNOWN", "{row}");
    let caveats = row["caveats"].to_string();
    assert!(
        caveats.contains("was on time only to 2026-09-09 to 2026-09-29."),
        "{row}"
    );
}

/// The first deadline ends before the second starts, so it can extend only the
/// receipt on 6 January, and the third payday does not hide it.
#[test]
fn a_second_receipt_counts_an_earlier_deadline_that_ends_before_its_own() {
    let mut first = received(payday("2026-12-03"), "2027-01-05");
    first["first_to_fund"] = json!(true);
    let mut second = later_payday("2026-12-17", 3);
    second["first_to_fund"] = json!(true);
    second["events"] = json!([
        {"event": "received", "event_date": "2027-01-05", "amount": "400.00"},
        {"event": "received", "event_date": "2027-01-06", "amount": "600.00"},
    ]);
    let mut third = payday("2026-12-18");
    third["first_to_fund"] = json!(true);
    let row = &assess(json!([first, second, third]), "2027-06-30")[1];
    assert_eq!(row["verdict"], "UNKNOWN", "{row}");
    let caveats = row["caveats"].to_string();
    assert!(
        caveats.contains("was on time only to 2027-01-05 to 2027-01-07."),
        "{row}"
    );
}

#[test]
fn a_part_paid_row_can_be_on_time_until_the_latest_day_item_4_can_give() {
    for (as_at, better) in [("2026-09-29", "ON_TIME"), ("2026-09-30", "LATE")] {
        let row = &assess(second_receipt_open(None), as_at)[1];
        assert_eq!(row["verdict"], "UNKNOWN", "{row}");
        assert_eq!(row["horizon_verdicts"], json!(["UNPAID", better]), "{row}");
    }
}

/// The open days decide whether the receipt on 3 January is on time. The one on
/// 6 January is late on every reading.
#[test]
fn a_late_second_receipt_leaves_no_on_time_outcome() {
    let mut later = later_payday("2026-12-20", 3);
    later["events"] = json!([
        {"event": "received", "event_date": "2027-01-03", "amount": "400.00"},
        {"event": "received", "event_date": "2027-01-06", "amount": "600.00"},
    ]);
    let lines = json!([received(payday("2026-12-17"), "2026-12-30"), later]);
    let row = &assess(lines, "2027-06-30")[1];
    assert_eq!(row["verdict"], "UNKNOWN", "{row}");
    assert_eq!(row["horizon_verdicts"], json!(["LATE", "LATE"]), "{row}");
}

/// 24 December moves every deadline in the chain alike, so only 31 December decides
/// the last one.
#[test]
fn a_linked_payday_names_only_the_days_that_move_its_deadline() {
    let mut first = received(payday("2026-12-06"), "2026-12-15");
    first["first_to_fund"] = json!(true);
    let second = received(payday("2026-12-13"), "2027-01-04");
    let row = &assess(json!([first, second, payday("2026-12-27")]), "2027-06-30")[2];
    let days: Vec<&Value> = row["deadline"]["unresolved_days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|day| &day["date"])
        .collect();
    assert_eq!(days, ["2026-12-31"], "{row}");
    assert!(!row["caveats"].to_string().contains("2026-12-24"), "{row}");
    assert!(
        !row["deadline"]["due_date_note"]
            .to_string()
            .contains("2026-12-24")
    );
}

/// The receipt is on time only if 28 September is a holiday. The payday is then due
/// on 6 October, or 21 October if the first contribution, not evidenced, was on time.
#[test]
fn a_part_paid_row_is_not_yet_due_whilst_an_unproved_contribution_could_extend_it() {
    let mut first = payday("2026-09-20");
    first["first_to_fund"] = json!(true);
    let mut later = payday("2026-09-22");
    later["received"] = json!("2026-10-06");
    later["matched_amount"] = json!("40.00");
    let lines = json!([first, later]);
    let extended = "an earlier positive row could extend this deadline to 2026-10-21";
    for (as_at, better) in [
        ("2026-10-06", "NOT_YET_DUE"),
        ("2026-10-09", "NOT_YET_DUE"),
        ("2026-10-22", "UNPAID"),
    ] {
        let row = &assess(lines.clone(), as_at)[1];
        assert_eq!(row["verdict"], "UNKNOWN", "{row}");
        assert_eq!(row["horizon_verdicts"], json!(["LATE", better]), "{row}");
        let explained = row["caveats"].to_string().contains(extended);
        assert_eq!(explained, as_at == "2026-10-09", "{row}");
    }
}

/// Chains of 4 linked paydays: out of cycle, part paid, no amount and 2 receipts.
fn linked_lines() -> Value {
    let mut lines = Vec::new();
    for (n, day) in (20..30).chain(31..36).enumerate() {
        let date = |day: usize| match day {
            ..=30 => format!("2026-09-{day}"),
            _ => format!("2026-10-{:02}", day - 30),
        };
        for shape in 0..4 {
            let mut chain = [
                first_payday(&date(day)),
                later_payday("2026-08-31", 3),
                later_payday("2026-09-01", 4),
                later_payday("2026-09-18", 5),
            ];
            match shape {
                0 => chain[1]["received"] = json!(date(day)),
                1 => chain[0]["matched_amount"] = json!("400.00"),
                2 => {
                    chain[0]["first_to_fund"] = json!(false);
                    chain[0]["out_of_cycle"] = json!(true);
                    chain[0]["next_standard_qe_day"] = json!("2026-09-17");
                }
                _ => {
                    chain[1]["first_to_fund"] = json!(true);
                    chain[1]["events"] = json!([
                        {"event": "received", "event_date": date(day), "amount": "400.00"},
                        {"event": "received", "event_date": date(day + 2), "amount": "600.00"},
                    ]);
                }
            }
            for mut line in chain {
                line["employee_id"] = json!(format!("E{n}-{shape}"));
                lines.push(line);
            }
        }
    }
    json!(lines)
}

#[test]
fn linked_rows_are_firm_exactly_where_every_settled_reading_agrees() {
    let lines = linked_lines();
    for as_at in ["2026-09-28", "2026-09-30", "2026-11-28"] {
        let read = [false, true].map(|holiday| assess_settled(&lines, as_at, holiday));
        for (k, row) in assess(lines.clone(), as_at).iter().enumerate() {
            let [business, holiday] = [&read[0][k], &read[1][k]];
            let keys = [
                "verdict",
                "days_late",
                "final_shortfall",
                "sgc_low",
                "sgc_high",
            ];
            let mut agreed = business["deadline"]["due"] == holiday["deadline"]["due"];
            assert_eq!(agreed, !row["deadline"]["due"].is_null(), "{row}");
            for key in keys {
                agreed &= business[key] == holiday[key];
                let firm = !row[key].is_null() && row[key] != "UNKNOWN";
                assert!(!firm || (row[key] == business[key] && row[key] == holiday[key]));
            }
            assert!(!agreed || row["verdict"] == business["verdict"], "{row}");
        }
    }
}

/// 16 open days can move the first deadline and 4 the second, 17 in all.
#[test]
fn too_many_unresolved_days_across_linked_windows_are_refused() {
    let august = (3..=7).chain(10..=14).chain(17..=19);
    let days = august
        .map(|day| format!("2026-08-{day:02}"))
        .chain([10, 11, 14, 22].map(|day| format!("2026-09-{day}")));
    let unresolved: Vec<Value> = days
        .map(|day| json!({"day": day, "name": "Open", "jurisdictions": ["WA"]}))
        .collect();
    let mut first = later_payday("2026-07-31", 2);
    first["first_to_fund"] = json!(true);
    let input = json!({
        "lines": [first, later_payday("2026-09-09", 3)],
        "as_at": "2026-11-28",
        "calendar": {"holidays": [], "unresolved_days": unresolved,
            "verified_from": "2026-07-01", "verified_until": "2027-06-30"},
    });
    let error = api::evaluate("assess", &input).unwrap_err();
    assert_eq!(
        error,
        "row 2: too many unresolved holidays (17) in linked deadline windows"
    );
}
