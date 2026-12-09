// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Part IVC taxation objection deadline calculator for original and amended
//! income tax assessments, delegating statutory date arithmetic directly to
//! `australian-tax-calculators`'s `objection-deadline` engine (TAA 1953 s 14ZW
//! and Acts Interpretation Act 1901 ss 2G and 36).

use australian_tax_calculators::{api, engine};
use serde_json::{Map, Value, json};

const SERVICE_CAVEAT: &str = "notice_given_date is caller-supplied; this tool never derives a service date from a notice issue date.";
const HOLIDAY_CAVEAT: &str = "Acts Interpretation Act 1901 s 36(2) weekend shift to the next weekday is applied. Public holidays at the place of lodgment are not applied automatically; confirm local public holidays if the last day falls on one.";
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

fn resolve_review_period(map: &Map<String, Value>) -> Result<(i64, &'static str), String> {
    let explicit = match map.get("review_period_years") {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_i64() {
            Some(2) => Some(2),
            Some(4) => Some(4),
            _ => return Err("review_period_years must be 2 or 4".into()),
        },
    };
    let classified = match map.get("taxpayer_classification") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => match s.as_str() {
            "individual" | "small_business_entity" | "medium_business_entity" => Some(2),
            "other" => Some(4),
            other => {
                return Err(format!(
                    "taxpayer_classification '{other}' is unsupported; use 'individual', 'small_business_entity', 'medium_business_entity' or 'other'"
                ));
            }
        },
        Some(_) => return Err("taxpayer_classification must be a string or null".into()),
    };
    match (explicit, classified) {
        (Some(y), None) => Ok((y, "caller_supplied_review_period")),
        (None, Some(y)) => Ok((y, "taxpayer_classification_assumption")),
        (Some(e), Some(c)) if e == c => Ok((e, "caller_supplied_review_period")),
        (Some(e), Some(c)) => Err(format!(
            "review_period_years ({e}) conflicts with taxpayer_classification ({c} years); omit taxpayer_classification to override explicitly"
        )),
        (None, None) => {
            Err("supply either review_period_years (2 or 4) or taxpayer_classification".into())
        }
    }
}

fn amended_request(
    map: &Map<String, Value>,
    mut req: Value,
) -> Result<(Value, Option<String>), String> {
    let orig = require_date(map, "original_notice_given_date")?;
    let amended_before = match map.get("amended_before") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("amended_before must be a boolean or null".into()),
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

fn timeliness_value(as_at_date: Option<String>, last_day: &str) -> Option<Value> {
    as_at_date.map(|as_at| {
        let status = if as_at.as_str() <= last_day {
            "WITHIN_TIME"
        } else {
            "OUT_OF_TIME"
        };
        json!({"as_at_date": as_at, "status": status})
    })
}

pub fn evaluate(input: &Value) -> Result<Value, String> {
    let map = input
        .as_object()
        .expect("check_arguments verified JSON object");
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
    let (review_period_years, review_period_basis) = resolve_review_period(map)?;
    let (engine_req, original_notice_given_date) = build_engine_request(
        map,
        assessment_type,
        &notice_given_date,
        review_period_years,
    )?;
    let out = api::evaluate("objection-deadline", &engine_req)?;
    let period_ends = out["period_ends"].as_str().unwrap();
    let last_day = out["last_day"].as_str().unwrap();
    Ok(json!({
        "ok": true,
        "engine": "australian-tax-calculators",
        "engine_version": engine::VERSION,
        "assessment_type": assessment_type,
        "income_year": income_year,
        "notice_given_date": notice_given_date,
        "original_notice_given_date": original_notice_given_date,
        "review_period_years": review_period_years,
        "review_period_basis": review_period_basis,
        "provision": out["provision"],
        "ordinary_period_ends": period_ends,
        "last_day_to_lodge": last_day,
        "weekend_extended": last_day != period_ends,
        "amended_60_day_ends": out.get("amended_notice_period_ends").cloned().unwrap_or(Value::Null),
        "original_period_ends": out.get("original_notice_period_ends").cloned().unwrap_or(Value::Null),
        "timeliness": timeliness_value(as_at_date, last_day),
        "extension_of_time_note": out["late_objection"],
        "caveats": [SERVICE_CAVEAT, HOLIDAY_CAVEAT, SCOPE_CAVEAT],
    }))
}
