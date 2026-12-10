// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Standard-pathway 7-business-day Payday Super deadline forecasts backed by
//! `payday-super-checker`'s verified statutory holiday calendar.

use payday_super_checker::{
    self as engine,
    calendar::{self, BusinessCalendar, UnresolvedDay},
    deadlines::{STATUS_SETTLED, STATUS_UNRESOLVED, USUAL_7BD},
    py::Date,
};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

const MAX_COUNT: usize = 26;
const STANDARD_BUSINESS_DAYS: i64 = 7;
const FORECAST_KIND: &str = "standard_pathway_forecast";

const DISCLAIMER: &str = "Standard-pathway forecast aid only, not a compliance determination, an ATO assessment or professional advice. Forecasts apply the usual 7-business-day Payday Super rule (SGAA 1992 s 18C) and do not model exception pathways or clearing-house latency.";
const CAVEATS: [&str; 2] = [
    "Standard-pathway forecast only (SGAA 1992 s 18C usual 7-business-day period). Does not model exception pathways such as new employees or fund switches (20 business days), out-of-cycle payments, s 18C(2) item 4 alignment, defined-benefit interests or clearing-house transitional exceptions.",
    "Fund receipt by the due date is required under SGAA 1992 s 18C; clearing-house processing latency is not modelled. Use calc_payday_super_deadline for individual contribution compliance reviews.",
];

enum Schedule {
    Recurrence {
        frequency: &'static str,
        anchor_date: Date,
        pay_dates: Vec<Date>,
    },
    Explicit {
        pay_dates: Vec<Date>,
        excluded_before_as_of: usize,
    },
}

fn parse_iso_date(raw: &str, field: &str) -> Result<Date, String> {
    super::valid_day(raw, field)?;
    Ok(Date::fromisoformat(raw).expect("valid_day verified YYYY-MM-DD"))
}

fn require_date_field(map: &Map<String, Value>, field: &str) -> Result<Date, String> {
    let raw = map
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{field} must be a YYYY-MM-DD date string"))?;
    parse_iso_date(raw, field)
}

fn check_in_coverage(cal: &BusinessCalendar, d: Date, field: &str) -> Result<(), String> {
    if d < cal.verified_from || d > cal.coverage_until {
        return Err(format!(
            "OUT_OF_COVERAGE: {field} ({}) is outside the verified holiday calendar ({} to {}); refusing to extrapolate beyond supported calendar years",
            d.isoformat(),
            cal.verified_from.isoformat(),
            cal.coverage_until.isoformat()
        ));
    }
    Ok(())
}

fn parse_frequency(raw: Option<&str>) -> Result<(&'static str, i64), String> {
    match raw {
        Some("weekly") => Ok(("weekly", 7)),
        Some("fortnightly") => Ok(("fortnightly", 14)),
        Some("four_weekly") => Ok(("four_weekly", 28)),
        _ => Err("frequency must be 'weekly', 'fortnightly' or 'four_weekly'".into()),
    }
}

fn resolve_explicit(
    cal: &BusinessCalendar,
    as_of: Date,
    raw_dates: &Value,
) -> Result<Schedule, String> {
    let items = raw_dates
        .as_array()
        .filter(|items| !items.is_empty() && items.len() <= MAX_COUNT)
        .ok_or_else(|| {
            format!("pay_dates must be an array of 1 to {MAX_COUNT} YYYY-MM-DD dates")
        })?;
    let mut qualifying = BTreeSet::new();
    let mut excluded_before_as_of = 0usize;
    for (idx, item) in items.iter().enumerate() {
        let raw = item
            .as_str()
            .ok_or_else(|| format!("pay_dates[{idx}] must be a YYYY-MM-DD date string"))?;
        let d = parse_iso_date(raw, &format!("pay_dates[{idx}]"))?;
        check_in_coverage(cal, d, &format!("pay_dates[{idx}]"))?;
        if d < as_of {
            excluded_before_as_of += 1;
        } else {
            qualifying.insert(d);
        }
    }
    Ok(Schedule::Explicit {
        pay_dates: qualifying.into_iter().collect(),
        excluded_before_as_of,
    })
}

fn parse_count(value: Option<&Value>) -> Result<usize, String> {
    let err = || format!("count must be an integer between 1 and {MAX_COUNT}");
    let raw = value.ok_or_else(err)?;
    let n = raw
        .as_u64()
        .and_then(|v| usize::try_from(v).ok())
        .or_else(|| {
            raw.as_f64()
                .filter(|x| {
                    x.is_finite() && x.fract() == 0.0 && (1.0..=MAX_COUNT as f64).contains(x)
                })
                .map(|x| x as usize)
        })
        .ok_or_else(err)?;
    (1..=MAX_COUNT).contains(&n).then_some(n).ok_or_else(err)
}

fn resolve_recurrence(
    cal: &BusinessCalendar,
    as_of: Date,
    map: &Map<String, Value>,
) -> Result<Schedule, String> {
    let (frequency, step) = parse_frequency(map.get("frequency").and_then(Value::as_str))?;
    let anchor = require_date_field(map, "anchor_date")?;
    check_in_coverage(cal, anchor, "anchor_date")?;
    let count = parse_count(map.get("count"))?;
    let first_ordinal = if anchor >= as_of {
        anchor.ordinal()
    } else {
        let diff = as_of.ordinal() - anchor.ordinal();
        let steps = (diff + step - 1) / step;
        anchor.ordinal() + steps * step
    };
    let mut pay_dates = Vec::with_capacity(count);
    for i in 0..count {
        let ordinal = first_ordinal + (i as i64) * step;
        let d = Date::from_ordinal(ordinal).expect("recurring date within Gregorian range");
        check_in_coverage(cal, d, "pay_date")?;
        pay_dates.push(d);
    }
    Ok(Schedule::Recurrence {
        frequency,
        anchor_date: anchor,
        pay_dates,
    })
}

fn format_unresolved_note(possible: &[Date], unresolved: &[UnresolvedDay]) -> String {
    let holidays = unresolved
        .iter()
        .map(|u| {
            format!(
                "{} ({}, {})",
                u.day.isoformat(),
                u.name,
                u.jurisdictions.join("/")
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let dates = possible
        .iter()
        .map(Date::isoformat)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "No fixed due date emitted: depends on unresolved s 6(1) holiday(s) {holidays}. Possible due dates: {dates}."
    )
}

fn settle_deadline_status(
    outcomes: &calendar::BusinessDayOutcomes,
) -> (&'static str, Option<String>, Vec<Value>, Option<String>) {
    if outcomes.possible.len() == 1 {
        return (
            STATUS_SETTLED,
            Some(outcomes.possible[0].isoformat()),
            Vec::new(),
            None,
        );
    }
    let unresolved = outcomes
        .active_unresolved
        .iter()
        .map(|u| {
            json!({
                "date": u.day.isoformat(),
                "name": u.name,
                "jurisdictions": u.jurisdictions,
                "reason": u.reason,
            })
        })
        .collect();
    let note = format_unresolved_note(&outcomes.possible, &outcomes.active_unresolved);
    (STATUS_UNRESOLVED, None, unresolved, Some(note))
}

fn build_deadline_entry(cal: &BusinessCalendar, pay_date: Date) -> Result<Value, String> {
    let outcomes = cal
        .add_business_days_scenarios(pay_date, STANDARD_BUSINESS_DAYS)
        .expect("7 business days within bundled unresolved cap");
    if outcomes.possible.iter().any(|&d| d > cal.coverage_until) {
        return Err(format!(
            "OUT_OF_COVERAGE: 7-business-day due date for pay_date ({}) exceeds the verified holiday calendar ({} to {}); refusing to extrapolate beyond supported calendar years",
            pay_date.isoformat(),
            cal.verified_from.isoformat(),
            cal.coverage_until.isoformat()
        ));
    }
    let latest = *outcomes.possible.last().expect("at least 1 candidate due");
    let holidays_skipped: Vec<Value> = cal
        .holidays_in_range(pay_date, latest)
        .into_iter()
        .map(|h| json!({"date": h.day.isoformat(), "name": h.name, "jurisdictions": h.jurisdictions}))
        .collect();
    let possible_due_dates: Vec<String> = outcomes.possible.iter().map(Date::isoformat).collect();
    let (status, due_date, unresolved_days, due_date_note) = settle_deadline_status(&outcomes);
    Ok(json!({
        "pay_date": pay_date.isoformat(),
        "due_date": due_date,
        "status": status,
        "pathway": USUAL_7BD,
        "forecast_kind": FORECAST_KIND,
        "possible_due_dates": possible_due_dates,
        "holidays_skipped": holidays_skipped,
        "unresolved_days": unresolved_days,
        "due_date_note": due_date_note,
    }))
}

fn resolve_schedule(
    cal: &BusinessCalendar,
    as_of: Date,
    map: &Map<String, Value>,
) -> Result<Schedule, String> {
    let has_pay_dates = map.get("pay_dates").is_some_and(|v| !v.is_null());
    let has_recurrence = ["frequency", "anchor_date", "count"]
        .iter()
        .any(|k| map.get(*k).is_some_and(|v| !v.is_null()));
    if has_pay_dates == has_recurrence {
        return Err(
            "supply either 'pay_dates' or a recurrence schedule ('frequency', 'anchor_date', 'count'), not both"
                .into(),
        );
    }
    if has_pay_dates {
        resolve_explicit(cal, as_of, &map["pay_dates"])
    } else {
        resolve_recurrence(cal, as_of, map)
    }
}

type ScheduleParts = (
    &'static str,
    Option<&'static str>,
    Option<String>,
    Vec<Date>,
    usize,
);

fn schedule_parts(schedule: Schedule) -> ScheduleParts {
    match schedule {
        Schedule::Recurrence {
            frequency,
            anchor_date,
            pay_dates,
        } => (
            "recurrence",
            Some(frequency),
            Some(anchor_date.isoformat()),
            pay_dates,
            0usize,
        ),
        Schedule::Explicit {
            pay_dates,
            excluded_before_as_of,
        } => (
            "explicit_pay_dates",
            None,
            None,
            pay_dates,
            excluded_before_as_of,
        ),
    }
}

pub fn evaluate(input: &Value) -> Result<Value, String> {
    let map = input
        .as_object()
        .expect("check_arguments verified JSON object");
    let cal = calendar::load_calendar(None).expect("bundled holiday calendar is valid");
    let as_of = require_date_field(map, "as_of_date")?;
    check_in_coverage(&cal, as_of, "as_of_date")?;

    let (schedule_mode, frequency, anchor_date, pay_dates, excluded_before_as_of) =
        schedule_parts(resolve_schedule(&cal, as_of, map)?);
    let deadlines: Vec<Value> = pay_dates
        .into_iter()
        .map(|pay_date| build_deadline_entry(&cal, pay_date))
        .collect::<Result<_, _>>()?;
    Ok(json!({
        "ok": true,
        "engine": "payday-super-checker",
        "engine_version": engine::VERSION,
        "law_content_date": engine::LAW_CONTENT_DATE,
        "as_of_date": as_of.isoformat(),
        "schedule_mode": schedule_mode,
        "frequency": frequency,
        "anchor_date": anchor_date,
        "forecast_scope": FORECAST_KIND,
        "pathway": USUAL_7BD,
        "calendar_coverage": {
            "verified_from": cal.verified_from.isoformat(),
            "verified_until": cal.verified_until.isoformat(),
            "coverage_until": cal.coverage_until.isoformat(),
        },
        "deadlines": deadlines,
        "excluded_before_as_of_count": excluded_before_as_of,
        "disclaimer": DISCLAIMER,
        "caveats": CAVEATS,
    }))
}
