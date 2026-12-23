// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! National business-day calendar for SGAA 1992 s 6(1).
//!
//! "business day means a day other than: (a) a Saturday or a Sunday; or
//! (b) a day which is a public holiday for the whole of: (i) any State; or
//! (ii) the Australian Capital Territory; or (iii) the Northern Territory."
//!
//! One national calendar for every employer, regardless of location. The
//! holiday table ships in data/business_days.json, compiled into the binary.
//! Weekdays with unsettled s 6(1) status (part-day or locally replaced
//! statewide holidays) sit in unresolved_days until confirmed; settled
//! regional holidays never appear in non_business_days.

use std::collections::BTreeMap;

use crate::csv_io;
use crate::py::Date;
use crate::pytext;
use crate::raw::Raw;
use crate::{Failure, Result, repr_list};

pub const BUNDLED: &str = include_str!("../data/business_days.json");
const BUNDLED_PATH: &str = "data/business_days.json";

pub const JURISDICTIONS: [&str; 9] = ["ACT", "NSW", "NT", "QLD", "SA", "TAS", "VIC", "WA", "ALL"];
pub const STATE_JURISDICTIONS: [&str; 8] = ["ACT", "NSW", "NT", "QLD", "SA", "TAS", "VIC", "WA"];

#[derive(Clone, Debug, PartialEq)]
pub struct Holiday {
    pub day: Date,
    pub name: String,
    pub jurisdictions: Vec<String>,
    pub provisional: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedDay {
    pub day: Date,
    pub name: String,
    pub jurisdictions: Vec<String>,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DayStatus {
    BusinessDay,
    NonBusinessDay,
    Unresolved(UnresolvedDay),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusinessDayOutcomes {
    pub possible: Vec<Date>,
    pub active_unresolved: Vec<UnresolvedDay>,
}

fn calendar_error(message: String) -> Failure {
    Failure::Value(message)
}

/// `verified_until` is the last day the bundled table was checked against
/// official jurisdiction sources; `coverage_until` is the last day the table
/// is complete to, which an override raises only by declaring it.
#[derive(Clone, Debug, PartialEq)]
pub struct BusinessCalendar {
    holidays: BTreeMap<Date, Holiday>,
    unresolved: BTreeMap<Date, UnresolvedDay>,
    pub verified_from: Date,
    pub verified_until: Date,
    pub coverage_until: Date,
}

impl BusinessCalendar {
    pub fn new(
        holidays: Vec<Holiday>,
        verified_from: Date,
        verified_until: Date,
        coverage_until: Option<Date>,
    ) -> BusinessCalendar {
        let mut table = BTreeMap::new();
        for h in holidays {
            table.insert(h.day, h);
        }
        let declared = coverage_until.unwrap_or(verified_until);
        BusinessCalendar {
            holidays: table,
            unresolved: BTreeMap::new(),
            verified_from,
            verified_until,
            coverage_until: verified_until.max(declared),
        }
    }

    pub fn with_unresolved(mut self, unresolved: Vec<UnresolvedDay>) -> BusinessCalendar {
        for entry in unresolved {
            if !self
                .holidays
                .get(&entry.day)
                .is_some_and(|h| !h.provisional)
            {
                self.unresolved.insert(entry.day, entry);
            }
        }
        self
    }

    /// This calendar on one reading of its unresolved days: `held` are public
    /// holidays and the rest are business days.
    pub fn settled(&self, held: &[&UnresolvedDay]) -> BusinessCalendar {
        let mut settled = self.clone();
        settled.unresolved.clear();
        for u in held {
            settled.holidays.insert(
                u.day,
                Holiday {
                    day: u.day,
                    name: u.name.clone(),
                    jurisdictions: u.jurisdictions.clone(),
                    provisional: false,
                },
            );
        }
        settled
    }

    pub fn holidays(&self) -> impl Iterator<Item = &Holiday> {
        self.holidays.values()
    }

    pub fn unresolved_days(&self) -> impl Iterator<Item = &UnresolvedDay> {
        self.unresolved.values()
    }

    /// Active unresolved weekdays strictly after `start` up to and including `end`.
    pub fn unresolved_in_range(&self, start: Date, end: Date) -> Vec<UnresolvedDay> {
        self.unresolved
            .values()
            .filter(|u| {
                u.day > start
                    && u.day <= end
                    && u.day.weekday() < 5
                    && !self.holidays.get(&u.day).is_some_and(|h| !h.provisional)
            })
            .cloned()
            .collect()
    }

    pub fn day_status(&self, d: Date) -> DayStatus {
        if d.weekday() >= 5 || self.holidays.get(&d).is_some_and(|h| !h.provisional) {
            DayStatus::NonBusinessDay
        } else if let Some(u) = self.unresolved.get(&d) {
            DayStatus::Unresolved(u.clone())
        } else {
            DayStatus::BusinessDay
        }
    }

    /// `Some(true)` / `Some(false)` when settled under s 6(1), or `None` when unresolved.
    pub fn is_business_day(&self, d: Date) -> Option<bool> {
        match self.day_status(d) {
            DayStatus::BusinessDay => Some(true),
            DayStatus::NonBusinessDay => Some(false),
            DayStatus::Unresolved(_) => None,
        }
    }

    /// The n-th business day after d under an explicit set of unresolved dates treated
    /// as non-business days; d itself is never counted.
    pub fn add_business_days_excluding(&self, d: Date, n: i64, excluded: &[Date]) -> Result<Date> {
        if n < 0 {
            return Err(calendar_error("n must be >= 0".into()));
        }
        let mut cur = d;
        let mut counted = 0;
        while counted < n {
            cur = cur.add_days(1)?;
            let settled_non_business =
                cur.weekday() >= 5 || self.holidays.get(&cur).is_some_and(|h| !h.provisional);
            if !settled_non_business && !excluded.contains(&cur) {
                counted += 1;
            }
        }
        Ok(cur)
    }

    /// All distinct candidate end dates across subsets of active unresolved weekdays.
    pub fn add_business_days_scenarios(&self, d: Date, n: i64) -> Result<BusinessDayOutcomes> {
        if n < 0 {
            return Err(calendar_error("n must be >= 0".into()));
        }
        if n == 0 {
            return Ok(BusinessDayOutcomes {
                possible: vec![d],
                active_unresolved: Vec::new(),
            });
        }
        let earliest = self.add_business_days_excluding(d, n, &[])?;
        let all_unresolved: Vec<Date> = self.unresolved.keys().copied().collect();
        let latest = self.add_business_days_excluding(d, n, &all_unresolved)?;
        if earliest == latest {
            return Ok(BusinessDayOutcomes {
                possible: vec![earliest],
                active_unresolved: Vec::new(),
            });
        }
        let active = self.unresolved_in_range(d, latest);
        if active.len() > 16 {
            return Err(calendar_error(format!(
                "too many unresolved days ({}) between {} and {}",
                active.len(),
                d.isoformat(),
                latest.isoformat()
            )));
        }
        let mut possible = Vec::new();
        for mask in 0..(1usize << active.len()) {
            let excluded: Vec<Date> = active
                .iter()
                .enumerate()
                .filter(|(idx, _)| (mask >> idx) & 1 == 1)
                .map(|(_, u)| u.day)
                .collect();
            let end = self.add_business_days_excluding(d, n, &excluded)?;
            if !possible.contains(&end) {
                possible.push(end);
            }
        }
        possible.sort();
        Ok(BusinessDayOutcomes {
            possible,
            active_unresolved: active,
        })
    }

    /// The n-th business day after d; fails closed when an unresolved holiday affects it.
    pub fn add_business_days(&self, d: Date, n: i64) -> Result<Date> {
        let outcomes = self.add_business_days_scenarios(d, n)?;
        if outcomes.possible.len() == 1 {
            return Ok(outcomes.possible[0]);
        }
        let dates: Vec<String> = outcomes
            .active_unresolved
            .iter()
            .map(|u| format!("{} ({})", u.day.isoformat(), u.name))
            .collect();
        let candidates: Vec<String> = outcomes.possible.iter().map(|p| p.isoformat()).collect();
        Err(calendar_error(format!(
            "cannot settle a single date for {n} business day(s) after {}: \
             unresolved holiday(s) {} leave possible dates {}; confirm and apply \
             --holidays-override",
            d.isoformat(),
            dates.join(", "),
            candidates.join(", ")
        )))
    }

    /// Unconfirmed holidays in [start, end].
    pub fn provisional_hits(&self, start: Date, end: Date) -> Vec<String> {
        self.holidays
            .values()
            .filter(|h| start <= h.day && h.day <= end && h.provisional)
            .map(|h| format!("{} {}", h.day.isoformat(), h.name))
            .collect()
    }

    /// A view of this calendar restricted to state-wide or territory-wide holidays
    /// applying to one Australian jurisdiction (`ACT`, `NSW`, `NT`, `QLD`, `SA`,
    /// `TAS`, `VIC`, `WA`). Regional and local show days remain excluded.
    pub fn for_jurisdiction(&self, jurisdiction: &str) -> Result<BusinessCalendar> {
        if !STATE_JURISDICTIONS.contains(&jurisdiction) {
            return Err(calendar_error(format!(
                "jurisdiction must be one of {}",
                STATE_JURISDICTIONS.join(", ")
            )));
        }
        let matches = |codes: &[String]| codes.iter().any(|c| c == jurisdiction || c == "ALL");
        let holidays: Vec<Holiday> = self
            .holidays
            .values()
            .filter(|h| matches(&h.jurisdictions))
            .cloned()
            .collect();
        let unresolved: Vec<UnresolvedDay> = self
            .unresolved
            .values()
            .filter(|u| matches(&u.jurisdictions))
            .cloned()
            .collect();
        Ok(BusinessCalendar::new(
            holidays,
            self.verified_from,
            self.verified_until,
            Some(self.coverage_until),
        )
        .with_unresolved(unresolved))
    }

    /// Settled non-provisional weekday public holidays strictly after `start` up to
    /// and including `end`, in chronological order.
    pub fn holidays_in_range(&self, start: Date, end: Date) -> Vec<Holiday> {
        self.holidays
            .values()
            .filter(|h| start < h.day && h.day <= end && !h.provisional && h.day.weekday() < 5)
            .cloned()
            .collect()
    }

    /// Count business days strictly after `start` up to and including `end` (`(start, end]`),
    /// the exact inverse of `add_business_days`. Fails closed if `end < start` or if an
    /// unresolved holiday falls on a weekday in `(start, end]`.
    pub fn count_business_days(&self, start: Date, end: Date) -> Result<i64> {
        if end < start {
            return Err(calendar_error(format!(
                "end_date ({}) must be on or after start_date ({})",
                end.isoformat(),
                start.isoformat()
            )));
        }
        let active = self.unresolved_in_range(start, end);
        if !active.is_empty() {
            let dates: Vec<String> = active
                .iter()
                .map(|u| format!("{} ({})", u.day.isoformat(), u.name))
                .collect();
            return Err(calendar_error(format!(
                "cannot settle a single business-day count between {} and {}: \
                 unresolved holiday(s) {}",
                start.isoformat(),
                end.isoformat(),
                dates.join(", ")
            )));
        }
        let mut cur = start;
        let mut counted = 0;
        while cur < end {
            cur = cur.add_days(1)?;
            if self.day_status(cur) == DayStatus::BusinessDay {
                counted += 1;
            }
        }
        Ok(counted)
    }

    pub fn check_horizon(&self, d: Date) -> Option<String> {
        (d > self.coverage_until).then(|| {
            format!(
                "{} is beyond the calendar's coverage ({}, the last day the holiday table \
                 is complete to). Holidays after that date may be missing, so the \
                 real deadline can only be later than the one shown",
                d.isoformat(),
                self.coverage_until.isoformat()
            )
        })
    }
}

/// `date.fromisoformat(raw)` for a str that must also be in canonical form.
fn canonical_date(raw: &Raw) -> Option<Date> {
    let Raw::Str(text) = raw else { return None };
    let day = Date::fromisoformat(text)?;
    (day.isoformat() == *text).then_some(day)
}

#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
fn parse_entry(e: &Raw, at: &str) -> Result<Holiday> {
    let Raw::Dict(_) = e else {
        return Err(calendar_error(format!(
            "{at} must be an object with 'date' and 'name'"
        )));
    };
    for key in ["date", "name", "jurisdictions"] {
        if e.get(key).is_none() {
            return Err(calendar_error(format!("{at} is missing '{key}'")));
        }
    }
    let raw_date = e.get("date").expect("checked");
    let Some(day) = canonical_date(raw_date) else {
        return Err(calendar_error(format!(
            "{at} has date {}; write it as YYYY-MM-DD",
            raw_date.py_repr()
        )));
    };
    let juris = e.get("jurisdictions").expect("checked");
    let Raw::List(items) = juris else {
        return Err(calendar_error(format!(
            "{at} has jurisdictions {}; write it as a list of \
             codes, e.g. [\"NSW\", \"VIC\"] or [\"ALL\"]",
            juris.py_repr()
        )));
    };
    let mut codes = Vec::new();
    for item in items {
        let Raw::Str(code) = item else {
            return Err(calendar_error(format!(
                "{at} has a jurisdiction that is not a string: {}",
                juris.py_repr()
            )));
        };
        codes.push(code.clone());
    }
    let unique: std::collections::BTreeSet<&String> = codes.iter().collect();
    if codes.is_empty()
        || unique.len() != codes.len()
        || !codes.iter().all(|c| JURISDICTIONS.contains(&c.as_str()))
    {
        return Err(calendar_error(format!(
            "{at} has invalid or duplicate jurisdictions {}; use one or more of {}",
            juris.py_repr(),
            repr_list(&crate::sorted_strings(JURISDICTIONS))
        )));
    }
    let name = e.get("name").expect("checked");
    let Raw::Str(name) = name else {
        return Err(calendar_error(format!("{at} has an invalid holiday name")));
    };
    if pytext::strip(name).is_empty() || pytext::code_points(name).any(|cp| cp < 32) {
        return Err(calendar_error(format!("{at} has an invalid holiday name")));
    }
    let provisional = match e.get("provisional") {
        None => false,
        Some(Raw::Bool(b)) => *b,
        Some(_) => {
            return Err(calendar_error(format!(
                "{at} provisional must be true or false"
            )));
        }
    };
    Ok(Holiday {
        day,
        name: pytext::strip(name).to_string(),
        jurisdictions: codes,
        provisional,
    })
}

fn calendar_date(raw: &Raw, key: &str, at: &str) -> Result<Date> {
    canonical_date(raw).ok_or_else(|| {
        calendar_error(format!(
            "{at} has {key} {}; write it as YYYY-MM-DD",
            raw.py_repr()
        ))
    })
}

/// The bundled table: its holidays in file order and the document, whose
/// verified span Python read only after applying any override.
fn bundled(text: &str) -> Result<(Vec<Holiday>, Raw)> {
    let doc = Raw::from_json(
        &crate::pyjson::loads(&crate::py::universal_newlines(text))
            .map_err(|e| calendar_error(format!("{BUNDLED_PATH} is not valid JSON: {e}")))?,
    );
    if !matches!(doc, Raw::Dict(_)) {
        return Err(calendar_error(format!(
            "{BUNDLED_PATH} must be a JSON object with 'non_business_days', \
             'verified_from' and 'verified_until'; it holds a {} instead",
            doc.type_name()
        )));
    }
    for key in ["non_business_days", "verified_from", "verified_until"] {
        if doc.get(key).is_none() {
            return Err(calendar_error(format!(
                "{BUNDLED_PATH} is missing the '{key}' key"
            )));
        }
    }
    let Some(Raw::List(entries)) = doc.get("non_business_days") else {
        return Err(calendar_error(format!(
            "{BUNDLED_PATH}: 'non_business_days' must be a list of holiday entries"
        )));
    };
    let mut holidays: Vec<Holiday> = Vec::new();
    for (n, entry) in entries.iter().enumerate() {
        let holiday = parse_entry(entry, &format!("bundled calendar entry {}", n + 1))?;
        if holidays.iter().any(|h| h.day == holiday.day) {
            return Err(calendar_error(format!(
                "bundled calendar contains duplicate date {}",
                holiday.day.isoformat()
            )));
        }
        holidays.push(holiday);
    }
    Ok((holidays, doc))
}

/// Insert or replace a holiday by day, keeping a replaced day's position.
fn put(holidays: &mut Vec<Holiday>, holiday: Holiday) {
    match holidays.iter_mut().find(|h| h.day == holiday.day) {
        Some(slot) => *slot = holiday,
        None => holidays.push(holiday),
    }
}

/// Load the bundled table, optionally patched by an override file:
/// `{"add": [...], "remove": ["2026-09-25"], "verified_until": "2029-12-31"}`.
pub fn load_calendar(override_path: Option<&str>) -> Result<BusinessCalendar> {
    load_from(BUNDLED, override_path)
}

fn parse_unresolved_entry(e: &Raw, at: &str) -> Result<UnresolvedDay> {
    let holiday = parse_entry(e, at)?;
    let reason = match e.get("reason") {
        None => "UNRESOLVED".to_string(),
        Some(Raw::Str(s)) if !pytext::strip(s).is_empty() => pytext::strip(s).to_string(),
        Some(_) => {
            return Err(calendar_error(format!(
                "{at} has an invalid unresolved reason"
            )));
        }
    };
    Ok(UnresolvedDay {
        day: holiday.day,
        name: holiday.name,
        jurisdictions: holiday.jurisdictions,
        reason,
    })
}

fn parse_unresolved_list(doc: &Raw, holidays: &[Holiday]) -> Result<Vec<UnresolvedDay>> {
    let Some(raw) = doc.get("unresolved_days") else {
        return Ok(Vec::new());
    };
    let Raw::List(entries) = raw else {
        return Err(calendar_error(format!(
            "{BUNDLED_PATH}: 'unresolved_days' must be a list of unresolved entries"
        )));
    };
    let mut out: Vec<UnresolvedDay> = Vec::new();
    for (n, entry) in entries.iter().enumerate() {
        let item = parse_unresolved_entry(entry, &format!("bundled unresolved entry {}", n + 1))?;
        if out.iter().any(|u| u.day == item.day) {
            return Err(calendar_error(format!(
                "bundled calendar contains duplicate unresolved date {}",
                item.day.isoformat()
            )));
        }
        if holidays.iter().any(|h| h.day == item.day && !h.provisional) {
            return Err(calendar_error(format!(
                "bundled calendar marks settled holiday {} as unresolved",
                item.day.isoformat()
            )));
        }
        out.push(item);
    }
    Ok(out)
}

fn load_from(text: &str, override_path: Option<&str>) -> Result<BusinessCalendar> {
    let (mut holidays, doc) = bundled(text)?;
    let mut unresolved = parse_unresolved_list(&doc, &holidays)?;
    let mut declared_until = None;
    if let Some(path) = override_path {
        let doc = csv_io::load_json(path, |e| format!("{path} is not valid JSON: {e}"))?;
        apply_override_with_unresolved(
            &mut holidays,
            &mut unresolved,
            &mut declared_until,
            &doc,
            path,
        )?;
    }
    let verified_from = calendar_date(
        doc.get("verified_from").expect("checked"),
        "verified_from",
        BUNDLED_PATH,
    )?;
    let verified_until = calendar_date(
        doc.get("verified_until").expect("checked"),
        "verified_until",
        BUNDLED_PATH,
    )?;
    Ok(
        BusinessCalendar::new(holidays, verified_from, verified_until, declared_until)
            .with_unresolved(unresolved),
    )
}

/// Apply a parsed override document named `path` in messages.
pub fn apply_override(
    holidays: &mut Vec<Holiday>,
    declared_until: &mut Option<Date>,
    doc: &Raw,
    path: &str,
) -> Result<()> {
    apply_override_with_unresolved(holidays, &mut Vec::new(), declared_until, doc, path)
}

fn apply_override_adds(
    holidays: &mut Vec<Holiday>,
    unresolved: &mut Vec<UnresolvedDay>,
    add: &[Raw],
    path: &str,
) -> Result<()> {
    let mut added: Vec<Date> = Vec::new();
    for (n, e) in add.iter().enumerate() {
        let h = parse_entry(e, &format!("{path} add entry {}", n + 1))?;
        if added.contains(&h.day) {
            return Err(calendar_error(format!(
                "override adds duplicate date {}",
                h.day.isoformat()
            )));
        }
        added.push(h.day);
        if !h.provisional {
            unresolved.retain(|u| u.day != h.day);
        }
        put(holidays, h);
    }
    Ok(())
}

fn apply_override_removes(
    holidays: &mut Vec<Holiday>,
    unresolved: &mut Vec<UnresolvedDay>,
    remove: &[Raw],
    path: &str,
) -> Result<()> {
    for (n, iso) in remove.iter().enumerate() {
        let Some(day) = canonical_date(iso) else {
            return Err(calendar_error(format!(
                "{path} remove entry {} is {}; write it as YYYY-MM-DD",
                n + 1,
                iso.py_repr()
            )));
        };
        if let Some(at) = holidays.iter().position(|h| h.day == day) {
            holidays.remove(at);
        } else if let Some(at) = unresolved.iter().position(|u| u.day == day) {
            unresolved.remove(at);
        } else {
            return Err(calendar_error(format!(
                "override removes {}, which is not in the table",
                iso.py_str()
            )));
        }
    }
    Ok(())
}

fn apply_override_with_unresolved(
    holidays: &mut Vec<Holiday>,
    unresolved: &mut Vec<UnresolvedDay>,
    declared_until: &mut Option<Date>,
    doc: &Raw,
    path: &str,
) -> Result<()> {
    let Raw::Dict(entries) = doc else {
        return Err(calendar_error(format!(
            "{path} must be an object with 'add' and 'remove' lists"
        )));
    };
    // A set, as Python's: a repeated key is named once.
    let unknown: std::collections::BTreeSet<&str> = entries
        .iter()
        .map(|(k, _)| k.as_str())
        .filter(|k| !["add", "remove", "verified_until"].contains(k))
        .collect();
    if !unknown.is_empty() {
        return Err(calendar_error(format!(
            "override file has unknown keys: {}",
            repr_list(&crate::sorted_strings(unknown))
        )));
    }
    if let Some(raw) = doc.get("verified_until") {
        *declared_until = Some(calendar_date(raw, "verified_until", path)?);
    }
    let empty = Raw::List(Vec::new());
    let Raw::List(add) = doc.get("add").unwrap_or(&empty) else {
        return Err(calendar_error(format!(
            "{path}: 'add' must be a list of entries"
        )));
    };
    let Raw::List(remove) = doc.get("remove").unwrap_or(&empty) else {
        return Err(calendar_error(format!(
            "{path}: 'remove' must be a list of dates"
        )));
    };
    apply_override_adds(holidays, unresolved, add, path)?;
    apply_override_removes(holidays, unresolved, remove, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_table_loads() {
        let cal = load_calendar(None).unwrap();
        assert_eq!(cal.verified_until.isoformat(), "2027-08-31");
        assert!(cal.holidays().count() > 10);
    }

    fn day(y: i64, m: i64, d: i64) -> Date {
        Date::new(y, m, d).unwrap()
    }

    #[test]
    fn only_whole_of_state_holidays_and_weekends_stop_the_clock() {
        let cal = load_calendar(None).unwrap();
        // Weekends; the Ekka (Brisbane only); WA Day, NT Picnic Day and the
        // AFL grand final eve holiday; and the four 2026 weekdays left unresolved
        // under s 6(1) (WA King's Birthday, Melbourne Cup Day, Christmas Eve evening
        // and New Year's Eve evening).
        for (date, business) in [
            (day(2026, 8, 8), Some(false)),
            (day(2026, 8, 9), Some(false)),
            (day(2026, 8, 10), Some(true)),
            (day(2026, 8, 12), Some(true)),
            (day(2027, 6, 7), Some(false)),
            (day(2026, 8, 3), Some(false)),
            (day(2026, 9, 25), Some(false)),
            (day(2026, 9, 28), None),
            (day(2026, 11, 3), None),
            (day(2026, 12, 24), None),
            (day(2026, 12, 31), None),
        ] {
            assert_eq!(cal.is_business_day(date), business, "{}", date.isoformat());
        }
    }

    #[test]
    fn no_bank_holiday_reaches_the_shipped_table() {
        let (holidays, _) = bundled(BUNDLED).unwrap();
        assert!(!holidays.is_empty());
        for holiday in holidays {
            assert!(!holiday.name.to_lowercase().contains("bank holiday"));
        }
    }

    // Python's `load_calendar` (CPython 3.14 on the Linux test host) refuses a
    // repeated bundled day with the same message, and its dict assignment
    // replaces an overridden day where it stood.
    const ENTRY: &str = r#"{"date": "2026-01-01", "name": "New Year's Day", "jurisdictions": ["ACT"], "provisional": false}"#;

    #[test]
    fn a_bundled_table_listing_a_day_twice_is_refused() {
        let table = format!(
            r#"{{"non_business_days": [{ENTRY}, {ENTRY}], "verified_from": "2026-01-01", "verified_until": "2026-12-31"}}"#
        );
        assert_eq!(
            bundled(&table).err().unwrap().message(),
            "bundled calendar contains duplicate date 2026-01-01"
        );
    }

    #[test]
    fn an_override_adding_a_listed_day_replaces_it_in_place() {
        let (mut holidays, _) = bundled(BUNDLED).unwrap();
        let count = holidays.len();
        let replaced = ENTRY.replace("New Year's Day", "Replaced");
        let doc =
            Raw::from_json(&crate::pyjson::loads(&format!(r#"{{"add": [{replaced}]}}"#)).unwrap());
        apply_override(&mut holidays, &mut None, &doc, "o.json").unwrap();
        assert_eq!(holidays.len(), count);
        assert_eq!(holidays[0].name, "Replaced");
        assert_eq!(holidays[0].jurisdictions, ["ACT"]);
    }

    #[test]
    fn the_horizon_warns_past_the_calendar_coverage() {
        let cal = load_calendar(None).unwrap();
        assert_eq!(cal.check_horizon(day(2027, 1, 1)), None);
        assert_eq!(cal.check_horizon(day(2027, 8, 31)), None);
        for past in [day(2027, 9, 1), day(2029, 1, 1)] {
            assert!(
                cal.check_horizon(past)
                    .unwrap()
                    .contains("beyond the calendar's coverage")
            );
        }
    }

    #[test]
    fn provisional_hits_flag_grand_final_day() {
        let cal = load_calendar(None).unwrap();
        let hits = cal.provisional_hits(day(2027, 9, 1), day(2027, 10, 1));
        assert!(hits.iter().any(|h| h.contains("Grand Final")));
        assert!(
            cal.provisional_hits(day(2026, 7, 1), day(2026, 7, 31))
                .is_empty()
        );
    }

    /// Python 0.2.2's answers for a hand-edited bundled calendar, its data path
    /// shortened to the crate's, including the verified dates being read only
    /// after any override.
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "table-driven integration test covering statutory and boundary cases"
    )]
    fn a_malformed_bundled_calendar_is_refused_as_python_refused_it() {
        for (text, override_path, expected) in [
            (
                r#"{}"#,
                None,
                r#"data/business_days.json is missing the 'non_business_days' key"#,
            ),
            (
                r#"[{"date": "2026-08-03", "name": "Picnic Day", "jurisdictions": ["NT"]}]"#,
                None,
                r#"data/business_days.json must be a JSON object with 'non_business_days', 'verified_from' and 'verified_until'; it holds a list instead"#,
            ),
            (
                r#""x""#,
                None,
                r#"data/business_days.json must be a JSON object with 'non_business_days', 'verified_from' and 'verified_until'; it holds a str instead"#,
            ),
            (
                r#"{"non_business_days": [{"date": "2026-08-03", "name": "Picnic Day", "jurisdictions": ["NT"]}], "verified_until": "2027-08-31"}"#,
                None,
                r#"data/business_days.json is missing the 'verified_from' key"#,
            ),
            (
                r#"{"non_business_days": [{"date": "2026-08-03", "name": "Picnic Day", "jurisdictions": ["NT"]}], "verified_from": "2026-07-01"}"#,
                None,
                r#"data/business_days.json is missing the 'verified_until' key"#,
            ),
            (
                r#"{"non_business_days": {"a": 1}, "verified_from": "2026-07-01", "verified_until": "2027-08-31"}"#,
                None,
                r#"data/business_days.json: 'non_business_days' must be a list of holiday entries"#,
            ),
            (
                r#"{"non_business_days": [{"date": "2026-08-03", "name": "Picnic Day", "jurisdictions": ["NT"]}], "verified_from": null, "verified_until": "2027-08-31"}"#,
                None,
                r#"data/business_days.json has verified_from None; write it as YYYY-MM-DD"#,
            ),
            (
                r#"{"non_business_days": [{"date": "2026-08-03", "name": "Picnic Day", "jurisdictions": ["NT"]}], "verified_from": "2026-07-01", "verified_until": "31/08/2027"}"#,
                None,
                r#"data/business_days.json has verified_until '31/08/2027'; write it as YYYY-MM-DD"#,
            ),
            (
                r#"{"non_business_days": [{"date": "2026-08-03", "name": "Picnic Day", "jurisdictions": ["NT"]}], "verified_from": "2026-07-01", "verified_until": "31/08/2027"}"#,
                Some(r#"missing-override.json"#),
                r#"[Errno 2] No such file or directory: 'missing-override.json'"#,
            ),
            (
                r#"{"#,
                None,
                r#"data/business_days.json is not valid JSON: Expecting property name enclosed in double quotes: line 1 column 2 (char 1)"#,
            ),
            (
                r#"{"non_business_days": [{"date": "2026-08-03", "name": "Picnic Day", "jurisdictions": ["NT"]}], "verified_from": "2026-07-01", "verified_until": "2027-08-31"}"#,
                None,
                r#"OK"#,
            ),
        ] {
            let got = match load_from(text, override_path) {
                Ok(_) => "OK".to_string(),
                Err(f) => f.message(),
            };
            assert_eq!(got, expected, "{text}");
        }
    }

    #[test]
    fn unresolved_calendar_parsing_rejects_malformed_entries_and_negative_days() {
        let cal = load_calendar(None).unwrap();
        assert_eq!(
            cal.add_business_days_excluding(day(2026, 8, 10), -1, &[])
                .unwrap_err()
                .message(),
            "n must be >= 0"
        );
        for (text, expected) in [
            (
                r#"{"non_business_days": [], "verified_from": "2026-07-01", "verified_until": "2027-08-31", "unresolved_days": {"bad": 1}}"#,
                "data/business_days.json: 'unresolved_days' must be a list of unresolved entries",
            ),
            (
                r#"{"non_business_days": [], "verified_from": "2026-07-01", "verified_until": "2027-08-31", "unresolved_days": [{"date": "2026-09-28", "name": "KB", "jurisdictions": ["WA"], "reason": 5}]}"#,
                "bundled unresolved entry 1 has an invalid unresolved reason",
            ),
            (
                r#"{"non_business_days": [], "verified_from": "2026-07-01", "verified_until": "2027-08-31", "unresolved_days": [{"date": "2026-09-28", "name": "KB", "jurisdictions": ["WA"]}, {"date": "2026-09-28", "name": "KB2", "jurisdictions": ["WA"]}]}"#,
                "bundled calendar contains duplicate unresolved date 2026-09-28",
            ),
            (
                r#"{"non_business_days": [{"date": "2026-09-25", "name": "AFL", "jurisdictions": ["VIC"], "provisional": false}], "verified_from": "2026-07-01", "verified_until": "2027-08-31", "unresolved_days": [{"date": "2026-09-25", "name": "AFL", "jurisdictions": ["VIC"], "reason": "X"}]}"#,
                "bundled calendar marks settled holiday 2026-09-25 as unresolved",
            ),
        ] {
            assert_eq!(
                load_from(text, None).unwrap_err().message(),
                expected,
                "{text}"
            );
        }
    }

    #[test]
    fn with_unresolved_defaults_reason_and_ignores_confirmed_holidays() {
        let minimal = load_from(
            r#"{"non_business_days": [{"date": "2026-08-03", "name": "Picnic", "jurisdictions": ["NT"], "provisional": false}], "verified_from": "2026-07-01", "verified_until": "2027-08-31", "unresolved_days": [{"date": "2026-09-28", "name": "KB", "jurisdictions": ["WA"]}]}"#,
            None,
        )
        .unwrap()
        .with_unresolved(vec![
            UnresolvedDay {
                day: day(2026, 8, 3),
                name: "Ignored".into(),
                jurisdictions: vec!["NT".into()],
                reason: "UNRESOLVED".into(),
            },
            UnresolvedDay {
                day: day(2026, 11, 3),
                name: "Cup".into(),
                jurisdictions: vec!["VIC".into()],
                reason: "UNRESOLVED".into(),
            },
        ]);
        assert_eq!(minimal.is_business_day(day(2026, 8, 3)), Some(false));
        assert_eq!(minimal.is_business_day(day(2026, 9, 28)), None);
        assert_eq!(minimal.is_business_day(day(2026, 11, 3)), None);
    }

    #[test]
    fn apply_override_with_unresolved_handles_provisional_adds_and_removes() {
        let (mut holidays, _) = bundled(BUNDLED).unwrap();
        let make = |d, name, jur: &str, reason: &str| UnresolvedDay {
            day: d,
            name: String::from(name),
            jurisdictions: vec![jur.into()],
            reason: reason.into(),
        };
        let mut unresolved = vec![
            make(day(2026, 9, 28), "King's Birthday", "WA", "LOCAL"),
            make(day(2026, 11, 3), "Melbourne Cup", "VIC", "LOCAL"),
            make(day(2026, 12, 24), "Christmas Eve", "SA", "PART_DAY"),
        ];
        let patch = Raw::from_json(
            &crate::pyjson::loads(
                r#"{"add": [{"date": "2026-09-28", "name": "King's Birthday", "jurisdictions": ["WA"], "provisional": false}, {"date": "2026-12-24", "name": "Christmas Eve", "jurisdictions": ["SA"], "provisional": true}], "remove": ["2026-11-03"]}"#,
            )
            .unwrap(),
        );
        apply_override_with_unresolved(
            &mut holidays,
            &mut unresolved,
            &mut None,
            &patch,
            "ov.json",
        )
        .unwrap();
        assert_eq!(unresolved.len(), 1);
        assert_eq!(unresolved[0].day, day(2026, 12, 24));
    }

    #[test]
    fn add_business_days_scenarios_caps_more_than_16_unresolved_days() {
        let mut many = Vec::new();
        let mut cur = day(2026, 8, 10);
        while many.len() < 17 {
            if cur.weekday() < 5 {
                many.push(UnresolvedDay {
                    day: cur,
                    name: "Unresolved".into(),
                    jurisdictions: vec!["ALL".into()],
                    reason: "TEST".into(),
                });
            }
            cur = cur.add_days(1).unwrap();
        }
        let crowded = BusinessCalendar::new(vec![], day(2026, 7, 1), day(2027, 8, 31), None)
            .with_unresolved(many);
        assert!(
            crowded
                .add_business_days_scenarios(day(2026, 8, 7), 1)
                .unwrap_err()
                .message()
                .contains("too many unresolved days")
        );
    }

    #[test]
    fn national_add_and_count_match_ato_worked_example() {
        let cal = load_calendar(None).unwrap();
        assert_eq!(
            cal.add_business_days(day(2026, 7, 30), 7).unwrap(),
            day(2026, 8, 11)
        );
        assert_eq!(
            cal.count_business_days(day(2026, 7, 30), day(2026, 8, 11))
                .unwrap(),
            7
        );
        assert_eq!(
            cal.count_business_days(day(2026, 7, 30), day(2026, 7, 30))
                .unwrap(),
            0
        );
        assert!(
            cal.count_business_days(day(2026, 8, 11), day(2026, 7, 30))
                .unwrap_err()
                .message()
                .contains("on or after")
        );
        let skipped = cal.holidays_in_range(day(2026, 7, 30), day(2026, 8, 11));
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].day, day(2026, 8, 3));
    }

    #[test]
    fn single_jurisdiction_filters_holidays_and_unresolved_days() {
        let cal = load_calendar(None).unwrap();
        let nsw = cal.for_jurisdiction("NSW").unwrap();
        assert_eq!(
            nsw.add_business_days(day(2026, 7, 30), 7).unwrap(),
            day(2026, 8, 10)
        );
        assert_eq!(
            nsw.count_business_days(day(2026, 7, 30), day(2026, 8, 11))
                .unwrap(),
            8
        );
        let nt = cal.for_jurisdiction("NT").unwrap();
        assert_eq!(
            nt.add_business_days(day(2026, 7, 30), 7).unwrap(),
            day(2026, 8, 11)
        );
        assert!(cal.for_jurisdiction("ALL").is_err());

        // Unresolved WA King's Birthday (2026-09-28) fails closed in national/WA, succeeds in NSW.
        assert!(
            cal.count_business_days(day(2026, 9, 25), day(2026, 9, 29))
                .unwrap_err()
                .message()
                .contains("unresolved holiday")
        );
        assert_eq!(
            nsw.count_business_days(day(2026, 9, 25), day(2026, 9, 29))
                .unwrap(),
            2
        );
    }
}
