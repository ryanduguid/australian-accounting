// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Deterministic Australian business-day calculator backed by `payday-super-checker`'s
//! bundled holiday table (`data/business_days.json`).

use payday_super_checker::{
    self as engine,
    calendar::{self, BusinessCalendar, STATE_JURISDICTIONS},
    py::Date,
};
use serde_json::{Map, Value, json};

const MAX_BUSINESS_DAYS: i64 = 1000;
const INTERVAL_SEMANTICS: &str = "start_date_excluded_end_date_included";
const REGIONAL_POLICY: &str = "statewide_and_territory_wide_only_regional_excluded";

const PAYDAY_CAVEAT: &str = "National SGAA 1992 s 6(1) business days govern employer Payday Super contribution receipt deadlines, not super fund allocation deadlines. Special Payday Super deadline extensions (such as first-to-fund 20 business days, out-of-cycle payments and item 4 alignment) are outside this generic date primitive; use calc_payday_super_deadline or review_payday_super_contributions for statutory deadline reviews.";
const JURISDICTION_CAVEAT: &str = "Single-jurisdiction mode excludes weekends and public holidays applying throughout the selected state or territory only; regional and local show days are excluded. Employer Payday Super contribution deadlines use the national all_australia_payday_super calendar instead.";
const NOT_COVERED: [&str; 3] = [
    "Regional, municipal and local show public holidays (only state-wide and territory-wide holidays are modelled).",
    "Employer-specific, bank or office closures outside statutory state-wide or territory-wide public holidays.",
    "Public holidays outside the verified calendar coverage window.",
];

fn parse_iso_date(map: &Map<String, Value>, field: &str) -> Result<Date, String> {
    let raw = map
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{field} must be a YYYY-MM-DD date string"))?;
    super::valid_day(raw, field)?;
    Ok(Date::fromisoformat(raw).expect("valid_day verified YYYY-MM-DD"))
}

fn check_in_coverage(cal: &BusinessCalendar, d: Date, field: &str) -> Result<(), String> {
    if d < cal.verified_from || d > cal.coverage_until {
        return Err(format!(
            "OUT_OF_COVERAGE: {field} ({}) is outside the verified holiday calendar ({} to {}); refusing to approximate with weekdays only",
            d.isoformat(),
            cal.verified_from.isoformat(),
            cal.coverage_until.isoformat()
        ));
    }
    Ok(())
}

fn select_calendar(
    base: &BusinessCalendar,
    map: &Map<String, Value>,
) -> Result<(String, Option<String>, BusinessCalendar), String> {
    let mode = map
        .get("mode")
        .and_then(Value::as_str)
        .ok_or("mode must be 'all_australia_payday_super' or 'single_jurisdiction'")?;
    let raw_jur = map.get("jurisdiction").filter(|v| !v.is_null());
    match mode {
        "all_australia_payday_super" => {
            if raw_jur.is_some() {
                return Err(
                    "jurisdiction must be omitted or null when mode is 'all_australia_payday_super'"
                        .into(),
                );
            }
            Ok((mode.into(), None, base.clone()))
        }
        "single_jurisdiction" => {
            let jur = raw_jur.and_then(Value::as_str).ok_or_else(|| {
                format!(
                    "jurisdiction is required for single_jurisdiction and must be one of {}",
                    STATE_JURISDICTIONS.join(", ")
                )
            })?;
            let filtered = base.for_jurisdiction(jur).map_err(|e| e.message())?;
            Ok((mode.into(), Some(jur.into()), filtered))
        }
        other => Err(format!(
            "mode '{other}' is unsupported; use 'all_australia_payday_super' or 'single_jurisdiction'"
        )),
    }
}

fn run_add(
    cal: &BusinessCalendar,
    map: &Map<String, Value>,
    start: Date,
) -> Result<(&'static str, Date, i64), String> {
    if map.get("end_date").is_some_and(|v| !v.is_null()) {
        return Err("end_date must be omitted or null when operation is 'add'".into());
    }
    let days = map
        .get("business_days")
        .and_then(Value::as_i64)
        .filter(|&n| (0..=MAX_BUSINESS_DAYS).contains(&n))
        .ok_or_else(|| {
            format!("business_days must be an integer between 0 and {MAX_BUSINESS_DAYS}")
        })?;
    let outcomes = cal
        .add_business_days_scenarios(start, days)
        .expect("non-negative days within bundled unresolved cap");
    if outcomes.possible.iter().any(|&d| d > cal.coverage_until) {
        return Err(format!(
            "OUT_OF_COVERAGE: adding {days} business day(s) from {} exceeds the verified holiday calendar ({} to {}); refusing to approximate with weekdays only",
            start.isoformat(),
            cal.verified_from.isoformat(),
            cal.coverage_until.isoformat()
        ));
    }
    let end = if outcomes.possible.len() == 1 {
        outcomes.possible[0]
    } else {
        return Err(cal.add_business_days(start, days).unwrap_err().message());
    };
    Ok(("add", end, days))
}

fn run_count(
    cal: &BusinessCalendar,
    map: &Map<String, Value>,
    start: Date,
) -> Result<(&'static str, Date, i64), String> {
    if map.get("business_days").is_some_and(|v| !v.is_null()) {
        return Err("business_days must be omitted or null when operation is 'count'".into());
    }
    let end = parse_iso_date(map, "end_date")?;
    check_in_coverage(cal, end, "end_date")?;
    let count = cal
        .count_business_days(start, end)
        .map_err(|e| e.message())?;
    Ok(("count", end, count))
}

fn collect_holidays(cal: &BusinessCalendar, start: Date, end: Date) -> Vec<Value> {
    cal.holidays()
        .filter(|h| start < h.day && h.day <= end)
        .map(|h| {
            json!({
                "date": h.day.isoformat(),
                "name": h.name,
                "jurisdictions": h.jurisdictions,
                "status": if h.provisional { "provisional" } else { "confirmed" },
                "affects_business_days": !h.provisional && h.day.weekday() < 5,
            })
        })
        .collect()
}

fn collect_unresolved_days(cal: &BusinessCalendar, start: Date, end: Date) -> Vec<Value> {
    cal.unresolved_days()
        .filter(|u| start < u.day && u.day <= end)
        .map(|u| {
            json!({
                "date": u.day.isoformat(),
                "name": u.name,
                "jurisdictions": u.jurisdictions,
                "reason": u.reason,
                "affects_business_days": u.day.weekday() < 5,
            })
        })
        .collect()
}

fn run_list_holidays(
    cal: &BusinessCalendar,
    map: &Map<String, Value>,
    start: Date,
) -> Result<(Date, Vec<Value>, Vec<Value>), String> {
    if map.get("business_days").is_some_and(|v| !v.is_null()) {
        return Err(
            "business_days must be omitted or null when operation is 'list_holidays'".into(),
        );
    }
    let end = parse_iso_date(map, "end_date")?;
    check_in_coverage(cal, end, "end_date")?;
    if end < start {
        return Err(format!(
            "end_date ({}) must be on or after start_date ({})",
            end.isoformat(),
            start.isoformat()
        ));
    }
    Ok((
        end,
        collect_holidays(cal, start, end),
        collect_unresolved_days(cal, start, end),
    ))
}

fn calendar_coverage(cal: &BusinessCalendar) -> Value {
    json!({
        "verified_from": cal.verified_from.isoformat(),
        "verified_until": cal.verified_until.isoformat(),
        "coverage_until": cal.coverage_until.isoformat(),
    })
}

fn list_holidays_response(
    cal: &BusinessCalendar,
    mode: String,
    jurisdiction: Option<String>,
    start: Date,
    map: &Map<String, Value>,
    caveats: Vec<&'static str>,
) -> Result<Value, String> {
    let (end, holidays, unresolved_days) = run_list_holidays(cal, map, start)?;
    Ok(json!({
        "ok": true,
        "engine": "payday-super-checker",
        "engine_version": engine::VERSION,
        "law_content_date": engine::LAW_CONTENT_DATE,
        "operation": "list_holidays",
        "mode": mode,
        "jurisdiction": jurisdiction,
        "start_date": start.isoformat(),
        "end_date": end.isoformat(),
        "interval_semantics": INTERVAL_SEMANTICS,
        "regional_holiday_policy": REGIONAL_POLICY,
        "holidays": holidays,
        "unresolved_days": unresolved_days,
        "calendar_coverage": calendar_coverage(cal),
        "not_covered": NOT_COVERED,
        "caveats": caveats,
    }))
}

fn arithmetic_response(
    cal: &BusinessCalendar,
    op: &str,
    mode: String,
    jurisdiction: Option<String>,
    start: Date,
    map: &Map<String, Value>,
    caveats: Vec<&'static str>,
) -> Result<Value, String> {
    let (operation, end, business_days) = match op {
        "add" => run_add(cal, map, start)?,
        "count" => run_count(cal, map, start)?,
        other => {
            return Err(format!(
                "operation '{other}' is unsupported; use 'add', 'count' or 'list_holidays'"
            ));
        }
    };
    let holidays_skipped: Vec<Value> = cal
        .holidays_in_range(start, end)
        .into_iter()
        .map(|h| {
            json!({
                "date": h.day.isoformat(),
                "name": h.name,
                "jurisdictions": h.jurisdictions,
            })
        })
        .collect();
    Ok(json!({
        "ok": true,
        "engine": "payday-super-checker",
        "engine_version": engine::VERSION,
        "law_content_date": engine::LAW_CONTENT_DATE,
        "operation": operation,
        "mode": mode,
        "jurisdiction": jurisdiction,
        "start_date": start.isoformat(),
        "end_date": end.isoformat(),
        "business_days": business_days,
        "interval_semantics": INTERVAL_SEMANTICS,
        "regional_holiday_policy": REGIONAL_POLICY,
        "holidays_skipped": holidays_skipped,
        "calendar_coverage": calendar_coverage(cal),
        "not_covered": NOT_COVERED,
        "caveats": caveats,
    }))
}

pub fn evaluate(input: &Value) -> Result<Value, String> {
    let map = input
        .as_object()
        .expect("check_arguments verified JSON object");
    let base = calendar::load_calendar(None).map_err(|e| e.message())?;
    let (mode, jurisdiction, cal) = select_calendar(&base, map)?;
    let start = parse_iso_date(map, "start_date")?;
    check_in_coverage(&cal, start, "start_date")?;
    let caveats = if mode == "all_australia_payday_super" {
        vec![PAYDAY_CAVEAT]
    } else {
        vec![JURISDICTION_CAVEAT]
    };
    let op = map
        .get("operation")
        .and_then(Value::as_str)
        .ok_or("operation must be 'add', 'count' or 'list_holidays'")?;

    if op == "list_holidays" {
        list_holidays_response(&cal, mode, jurisdiction, start, map, caveats)
    } else {
        arithmetic_response(&cal, op, mode, jurisdiction, start, map, caveats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use payday_super_checker::calendar::{Holiday, UnresolvedDay};

    #[test]
    fn list_holidays_helpers_distinguish_confirmed_provisional_weekend_and_unresolved() {
        let cal = BusinessCalendar::new(
            vec![
                Holiday {
                    day: Date::fromisoformat("2026-12-25").unwrap(),
                    name: "Christmas Day".into(),
                    jurisdictions: vec!["ALL".into()],
                    provisional: false,
                },
                Holiday {
                    day: Date::fromisoformat("2026-12-26").unwrap(),
                    name: "Boxing Day".into(),
                    jurisdictions: vec!["NSW".into()],
                    provisional: false,
                },
                Holiday {
                    day: Date::fromisoformat("2026-12-29").unwrap(),
                    name: "Provisional Day".into(),
                    jurisdictions: vec!["VIC".into()],
                    provisional: true,
                },
            ],
            Date::fromisoformat("2026-07-01").unwrap(),
            Date::fromisoformat("2026-12-31").unwrap(),
            None,
        )
        .with_unresolved(vec![UnresolvedDay {
            day: Date::fromisoformat("2026-12-24").unwrap(),
            name: "Christmas Eve evening".into(),
            jurisdictions: vec!["SA".into()],
            reason: "PART_DAY_UNRESOLVED".into(),
        }]);

        let start = Date::fromisoformat("2026-12-23").unwrap();
        let end = Date::fromisoformat("2026-12-30").unwrap();
        let holidays = collect_holidays(&cal, start, end);
        assert_eq!(holidays.len(), 3);
        assert_eq!(holidays[0]["status"], "confirmed");
        assert_eq!(holidays[0]["affects_business_days"], true);
        assert_eq!(holidays[1]["status"], "confirmed");
        assert_eq!(holidays[1]["affects_business_days"], false);
        assert_eq!(holidays[2]["status"], "provisional");
        assert_eq!(holidays[2]["affects_business_days"], false);

        let unresolved = collect_unresolved_days(&cal, start, end);
        assert_eq!(unresolved.len(), 1);
        assert_eq!(unresolved[0]["date"], "2026-12-24");
        assert_eq!(unresolved[0]["reason"], "PART_DAY_UNRESOLVED");
        assert_eq!(unresolved[0]["affects_business_days"], true);
    }
}
