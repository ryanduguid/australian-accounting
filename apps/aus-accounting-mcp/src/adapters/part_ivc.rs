// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Part IVC taxation objection deadline calculator for original and amended
//! income tax assessments, delegating statutory date arithmetic directly to
//! `australian-tax-calculators`'s `objection-deadline` engine (TAA 1953 s 14ZW
//! and Acts Interpretation Act 1901 ss 2G and 36).

use australian_tax_calculators::{api, engine};
use payday_super_checker::{
    calendar::{self, DayStatus, Holiday, STATE_JURISDICTIONS},
    py::Date,
};
use serde_json::{Map, Value, json};

const SERVICE_CAVEAT: &str = "notice_given_date is caller-supplied; this tool never derives a service date from a notice issue date.";
const REVIEW_PERIOD_CAVEAT: &str = "review_period_years is caller-confirmed; confirm ITAA 1936 s 170(1) exceptions, pre-2021-22 medium-business 4-year periods, and that ITAA 1936 s 170(1) item 3A's 4-year amendment window does not extend a 2-year objection period under TAA 1953 s 14ZW(1)(aa).";
const HOLIDAY_CAVEAT: &str = "TAA 1953 Schedule 1 s 388-52 (with ITAA 1997 s 995-1) and Acts Interpretation Act 1901 s 36(2) nationwide weekend and state/territory-wide public-holiday rollover is applied within verified calendar coverage regardless of jurisdiction. Regional/local public holidays and qualifying office closures under AIA 1901 s 36(3) are not in the bundled table; definitive OUT_OF_TIME requires settled nationwide coverage and confirm_no_local_holiday_or_office_closure: true.";
const SCOPE_CAVEAT: &str = "Covers original and amended income tax assessments under TAA 1953 s 14ZW(1)(aa), (1B) and (1BA) only (not GST, FBT, private rulings or other Part IVC decisions), assuming no special review-period exclusion (such as fraud or evasion) applies.";

fn valid_income_year(raw: &str) -> Result<String, String> {
    let bytes = raw.as_bytes();
    if bytes.len() == 7
        && bytes[4] == b'-'
        && bytes[..4].iter().chain(&bytes[5..]).all(u8::is_ascii_digit)
    {
        let start: u32 = raw[..4].parse().unwrap();
        let end: u32 = raw[5..].parse().unwrap();
        if start >= 1900 && end == (start + 1) % 100 {
            return Ok(raw.to_owned());
        }
    }
    Err(format!(
        "income_year '{raw}' must be consecutive calendar years like '2025-26'"
    ))
}

fn require_date(map: &Map<String, Value>, field: &str) -> Result<String, String> {
    let raw = map
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{field} must be a YYYY-MM-DD date string"))?;
    super::valid_day(raw, field)?;
    Ok(raw.to_owned())
}

fn optional_date(map: &Map<String, Value>, field: &str) -> Result<Option<String>, String> {
    match map.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => {
            super::valid_day(raw, field)?;
            Ok(Some(raw.clone()))
        }
        Some(_) => Err(format!("{field} must be a YYYY-MM-DD date string or null")),
    }
}

fn resolve_review_period(map: &Map<String, Value>) -> Result<i64, String> {
    match map.get("taxpayer_classification") {
        None | Some(Value::Null) => {}
        Some(Value::String(s))
            if matches!(
                s.as_str(),
                "individual" | "small_business_entity" | "medium_business_entity" | "other"
            ) => {}
        Some(Value::String(other)) => {
            return Err(format!(
                "taxpayer_classification '{other}' is unsupported; use 'individual', 'small_business_entity', 'medium_business_entity' or 'other'"
            ));
        }
        Some(_) => return Err("taxpayer_classification must be a string or null".into()),
    }
    match map.get("review_period_years") {
        None | Some(Value::Null) => Err(
            "review_period_years (2 or 4) is required; confirm the applicable objection period under TAA 1953 s 14ZW(1)(aa) and ITAA 1936 s 170(1) — taxpayer_classification never substitutes for review_period_years because s 170(1) exceptions, pre-2021-22 medium-business 4-year periods and s 170(1) item 3A (whose 4-year amendment window does not extend the 2-year objection period) can change the statutory period"
                .into(),
        ),
        Some(v) if v.as_i64() == Some(2) => Ok(2),
        Some(v) if v.as_i64() == Some(4) => Ok(4),
        Some(_) => Err("review_period_years must be 2 or 4".into()),
    }
}

fn amended_request(
    map: &Map<String, Value>,
    mut req: Value,
) -> Result<(Value, Option<String>), String> {
    let orig = require_date(map, "original_notice_given_date")?;
    let amended_before = match map.get("amended_before") {
        Some(Value::Bool(b)) => *b,
        _ => {
            return Err(
                "amended_before (boolean) is required for 'amended_income_tax' under TAA 1953 s 14ZW(1C) to avoid silently misapplying a 4-year review period to a repeat amendment"
                    .into(),
            );
        }
    };
    req["decision"] = json!("amended_assessment");
    req["original_notice_date"] = json!(orig);
    req["amended_before"] = json!(amended_before);
    if let Some(first) = optional_date(map, "first_notice_given_date")? {
        req["first_notice_date"] = json!(first);
    }
    Ok((req, Some(orig)))
}

fn build_engine_request(
    map: &Map<String, Value>,
    assessment_type: &str,
    notice_given_date: &str,
    review_period_years: i64,
) -> Result<(Value, Option<String>), String> {
    let s170_item = if review_period_years == 2 {
        "1"
    } else {
        "none"
    };
    let mut req = json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "notice_date": notice_given_date,
        "s170_item": s170_item,
    });
    match assessment_type {
        "original_income_tax" => {
            if optional_date(map, "original_notice_given_date")?.is_some()
                || optional_date(map, "first_notice_given_date")?.is_some()
                || map.get("amended_before").is_some_and(|v| !v.is_null())
            {
                return Err(
                    "original_notice_given_date, amended_before and first_notice_given_date apply only to 'amended_income_tax'"
                        .into(),
                );
            }
            req["decision"] = json!("assessment");
            Ok((req, None))
        }
        "amended_income_tax" => amended_request(map, req),
        other => Err(format!(
            "UNSUPPORTED_ASSESSMENT_TYPE: assessment_type '{other}' is outside scope; this tool covers 'original_income_tax' and 'amended_income_tax' under TAA 1953 s 14ZW(1)(aa), (1B) and (1BA) only (GST, FBT, private rulings and other Part IVC decisions have distinct timing rules)"
        )),
    }
}

fn holiday_json(h: &Holiday) -> Value {
    json!({"date": h.day.isoformat(), "name": h.name, "jurisdictions": h.jurisdictions})
}

struct Rollover {
    jurisdiction: Option<String>,
    last_day: String,
    checked: bool,
    extended: bool,
    applied: Vec<Value>,
}

fn optional_jurisdiction(map: &Map<String, Value>) -> Result<Option<String>, String> {
    match map.get("jurisdiction") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if STATE_JURISDICTIONS.contains(&s.as_str()) => Ok(Some(s.clone())),
        Some(_) => Err(format!(
            "jurisdiction must be one of {} or null",
            STATE_JURISDICTIONS.join(", ")
        )),
    }
}

fn optional_bool(map: &Map<String, Value>, field: &str) -> Result<bool, String> {
    match map.get(field) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("{field} must be a boolean or null")),
    }
}

fn public_holiday_rollover(
    map: &Map<String, Value>,
    weekend_last_day: &str,
) -> Result<Rollover, String> {
    let jurisdiction = optional_jurisdiction(map)?;
    let cal = calendar::load_calendar(None).map_err(|e| e.message())?;
    let start = Date::fromisoformat(weekend_last_day).expect("engine returned YYYY-MM-DD");
    let mut cur = start;
    let mut applied = Vec::new();
    let checked = loop {
        if !(cal.verified_from..=cal.coverage_until).contains(&cur) {
            break false;
        }
        match cal.day_status(cur) {
            DayStatus::BusinessDay => break true,
            DayStatus::Unresolved(_) => break false,
            DayStatus::NonBusinessDay => {
                if cur.weekday() < 5
                    && let Some(h) = cal.holidays().find(|h| h.day == cur && !h.provisional)
                {
                    applied.push(holiday_json(h));
                }
                cur = cur.add_days(1).expect("valid date within coverage");
            }
        }
    };
    Ok(Rollover {
        jurisdiction,
        last_day: cur.isoformat(),
        checked,
        extended: cur > start,
        applied,
    })
}

fn timeliness_value(as_at_date: Option<String>, last_day: &str, definitive: bool) -> Option<Value> {
    as_at_date.map(|as_at| {
        let status = if as_at.as_str() <= last_day {
            "WITHIN_TIME"
        } else if definitive {
            "OUT_OF_TIME"
        } else {
            "CONDITIONAL_PUBLIC_HOLIDAY_CHECK_REQUIRED"
        };
        json!({"as_at_date": as_at, "status": status})
    })
}

pub fn evaluate(input: &Value) -> Result<Value, String> {
    let map = input.as_object().expect("check_arguments verified object");
    let assessment_type = map
        .get("assessment_type")
        .and_then(Value::as_str)
        .ok_or("assessment_type must be 'original_income_tax' or 'amended_income_tax'")?;
    let income_year = valid_income_year(
        map.get("income_year")
            .and_then(Value::as_str)
            .ok_or("income_year must be a string like '2025-26'")?,
    )?;
    let notice_given_date = require_date(map, "notice_given_date")?;
    let as_at_date = optional_date(map, "as_at_date")?;
    let local_confirmed = optional_bool(map, "confirm_no_local_holiday_or_office_closure")?;
    let review_period_years = resolve_review_period(map)?;
    let (req, orig) = build_engine_request(
        map,
        assessment_type,
        &notice_given_date,
        review_period_years,
    )?;
    let out = api::evaluate("objection-deadline", &req)?;
    let period_ends = out["period_ends"].as_str().unwrap();
    let weekend_last = out["last_day"].as_str().unwrap();
    let r = public_holiday_rollover(map, weekend_last)?;
    Ok(json!({
        "ok": true, "engine": "australian-tax-calculators", "engine_version": engine::VERSION,
        "assessment_type": assessment_type, "income_year": income_year,
        "notice_given_date": notice_given_date, "original_notice_given_date": orig,
        "review_period_years": review_period_years, "review_period_basis": "caller_supplied_review_period",
        "jurisdiction": r.jurisdiction, "provision": out["provision"],
        "ordinary_period_ends": period_ends, "last_day_to_lodge": r.last_day,
        "weekend_extended": weekend_last != period_ends,
        "public_holidays_checked": r.checked, "public_holiday_extended": r.extended,
        "public_holidays_applied": r.applied,
        "local_holidays_and_office_closures_confirmed": local_confirmed,
        "amended_60_day_ends": out.get("amended_notice_period_ends").cloned().unwrap_or(Value::Null),
        "original_period_ends": out.get("original_notice_period_ends").cloned().unwrap_or(Value::Null),
        "timeliness": timeliness_value(as_at_date, &r.last_day, r.checked && local_confirmed),
        "extension_of_time_note": out["late_objection"],
        "caveats": [SERVICE_CAVEAT, REVIEW_PERIOD_CAVEAT, HOLIDAY_CAVEAT, SCOPE_CAVEAT],
    }))
}
