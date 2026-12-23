// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Every dated worksheet calculates on the day it is released. The release
//! workflow's build runs this suite with `RELEASE_SOURCE_COMMIT` set, and the
//! day tested is then the current date; elsewhere it is [`TESTED`], so an
//! ordinary pull request does not start failing when a published table ends.
//! Before tagging, run the release's check with
//! `RELEASE_SOURCE_COMMIT=check cargo test --locked dated_worksheets`.
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::{api, dates};

const TESTED: &str = "2026-12-23";

/// The commands whose example cannot take the current date, with the only
/// codes they may refuse it with and why. A refusal because a source was last
/// read before today never belongs here: the worksheet calculates and warns.
/// A published table that has ended does not either: add the new rates.
const ALLOWED: &[(&str, &[&str], &str)] = &[
    (
        "borrowing-expenses-schedule",
        &["borrowing.income_use_invalid"],
        "the example states a loan's income use for each year from 2025-26",
    ),
    (
        "capital-works",
        &["input.day_count_invalid"],
        "the example claims more days than are left in the year",
    ),
    (
        "excess-contributions",
        &["period.unsupported"],
        "the release is worked out after the contributions year has ended",
    ),
    (
        "franking-account",
        &[
            "franking_account.distribution_invalid",
            "franking_account.event_invalid",
        ],
        "the example's events must all stay in one income year",
    ),
    (
        "gst-creditable-purpose-change",
        &["gst_creditable_purpose_change.period_end_invalid"],
        "a tax period ends on the last day of a month",
    ),
    (
        "gst-food-retailer-sam",
        &[
            "gst_food_retailer_sam.sample_invalid",
            "gst_food_retailer_sam.tax_period_invalid",
            "gst_food_retailer_sam.tax_period_spans_halves",
        ],
        "a tax period fits one half-year and the samples set for it",
    ),
    (
        "gst-margin-scheme",
        &["gst_margin_scheme.valuation_day_invalid"],
        "s 75-10(3) fixes the valuation day of the example's supplier at 1 July 2000",
    ),
    (
        "help-indexation",
        &["help_indexation.date_outside_period", "period.unsupported"],
        "the next indexation, on NEXT_INDEXATION, is not published yet",
    ),
    (
        "novated-lease",
        &["input.day_count_invalid", "novated_lease.first_used_late"],
        "the example claims more days than are left in the FBT year",
    ),
    (
        "rental-property",
        &["rental_property.fact_conflict"],
        "the example claims more days than are left in the year",
    ),
    (
        "smsf-member-allocation",
        &["smsf_member_allocation.transaction_invalid"],
        "the example's transactions must all stay in one income year",
    ),
    (
        "super-benefit-tax",
        &["input.field_unknown", "super_benefit_tax.fact_conflict"],
        "the example's inputs fit the member's age in 2021-22",
    ),
    (
        "super-crystallisation",
        &["period.unsupported", "super_crystallisation.dates_invalid"],
        "s 307-225 applies just before 1 July 2007 only",
    ),
    (
        "tofa-accruals",
        &[
            "tofa_accruals.benefit_within_interval",
            "tofa_accruals.term_invalid",
        ],
        "a benefit falls on the last day of an interval",
    ),
    (
        "unused-leave-payment",
        &["leave.accrual_split_invalid"],
        "the example's leave accrued before 16 August 1978",
    ),
];

/// The day `help-indexation` is no longer allowed to refuse: move it on a year
/// when that day's indexation is added.
const NEXT_INDEXATION: &str = "2027-06-01";

/// The dates that end a term the example starts earlier, which stay where they
/// are when the example's latest other date becomes today.
const ENDS: [&str; 3] = ["/loan_term_end", "/service_end", "/last_retirement_day"];

/// The current date where the release's build runs, else `otherwise`. The date
/// is that of UTC + 11 hours, so it has begun wherever the release is used in
/// Australia.
pub(crate) fn release_day(otherwise: &str) -> i64 {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let days = i64::try_from((seconds.as_secs() + 11 * 3_600) / 86_400).unwrap();
    let current = dates::parse("1970-01-01").unwrap() + days;
    let otherwise = dates::parse(otherwise).unwrap();
    std::env::var_os("RELEASE_SOURCE_COMMIT").map_or(otherwise, |_| current)
}

/// The codes `command` may refuse `today` with.
fn allowed(command: &str, today: i64) -> &'static [&'static str] {
    let due = command == "help-indexation" && today >= dates::parse(NEXT_INDEXATION).unwrap();
    let entry = ALLOWED.iter().find(|(name, _, _)| *name == command && !due);
    entry.map_or(&[], |(_, codes, _)| codes)
}

/// The pointer and day of every date in `value`.
fn dates_in(value: &Value, at: &str, out: &mut Vec<(String, i64)>) {
    match value {
        Value::String(text) if text.len() == 10 => {
            out.extend(dates::parse(text).map(|day| (at.to_owned(), day)));
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                dates_in(item, &format!("{at}/{i}"), out);
            }
        }
        Value::Object(fields) => {
            for (key, item) in fields {
                dates_in(item, &format!("{at}/{key}"), out);
            }
        }
        _ => {}
    }
}

/// `facts` with its income year, or FBT year, the one holding `day`.
fn in_year(mut facts: Value, day: i64) -> Value {
    let (y, m, _) = dates::to_civil(day);
    if facts["year"].as_str().is_some_and(|t| t.len() == 7) {
        let start = if m >= 7 { y } else { y - 1 };
        facts["year"] = json!(format!("{start}-{:02}", (start + 1) % 100));
    }
    if facts["year_ended"].is_i64() {
        facts["year_ended"] = json!(if m >= 4 { y + 1 } else { y });
    }
    facts
}

/// The latest date that does not end a term.
fn latest(all: &[(String, i64)]) -> &(String, i64) {
    all.iter()
        .filter(|(at, _)| !ENDS.iter().any(|end| at.ends_with(end)))
        .max_by_key(|(_, day)| *day)
        .unwrap()
}

/// The refusals in today's income year when the latest date of the example that
/// does not end a term is `today`: with its other dates kept, then with every
/// date moved by the same number of days. None where either calculates, or where
/// one does in the example's own year, unless today's year is not supported.
fn refusals(command: &str, facts: &Value, all: &[(String, i64)], today: i64) -> Vec<api::Refusal> {
    let (latest, day) = latest(all);
    let moved = today - day;
    let (mut why, mut earlier) = (Vec::new(), false);
    for together in [false, true] {
        let mut input = facts.clone();
        for (at, day) in all {
            if together || at == latest {
                *input.pointer_mut(at).unwrap() = json!(dates::format(day + moved));
            }
        }
        why.extend(api::evaluate_coded(command, &in_year(input.clone(), today)).err());
        earlier |= api::evaluate(command, &input).is_ok();
    }
    let supported = why.iter().any(|r| r.code != "period.unsupported");
    if why.len() < 2 || (earlier && supported) {
        why.clear();
    }
    why
}

/// How many dated worksheets there are, and each one that refuses `today` for a
/// reason it is not allowed.
fn refused_on(today: i64) -> (usize, Vec<String>) {
    let catalogue = api::evaluate("worksheet-catalogue", &json!({})).unwrap();
    let mut checked = 0;
    let mut refused = Vec::new();
    for (kind, entry) in catalogue.as_object().unwrap() {
        let mut facts = entry["example"]["facts"].clone();
        facts.as_object_mut().unwrap().remove("kind");
        let command = kind.replace('_', "-");
        let mut all = Vec::new();
        dates_in(&facts, "", &mut all);
        if all.is_empty() {
            continue;
        }
        checked += 1;
        let allowed = allowed(&command, today);
        let mut why = refusals(&command, &facts, &all, today).into_iter();
        let why = why.find(|r| !allowed.contains(&r.code));
        refused.extend(why.map(|r| format!("{command}: {}: {}", r.code, r.message)));
    }
    (checked, refused)
}

#[test]
fn every_dated_worksheet_calculates_today() {
    let (checked, refused) = refused_on(release_day(TESTED));
    assert!(checked > 0);
    assert_eq!(refused, [""; 0], "of {checked} dated worksheets");
}

/// The check fails where a worksheet has no rules for the date: in a year none
/// supports, and for study loans from the day an indexation is due.
#[test]
fn a_worksheet_without_rules_for_the_date_is_reported() {
    let on = |date: &str| refused_on(dates::parse(date).unwrap()).1;
    let reports = |refused: &[String], command: &str| {
        let start = format!("{command}: period.unsupported: ");
        refused.iter().any(|r| r.starts_with(&start))
    };
    let far = on("2040-07-01");
    for command in [
        "first-home-owner-grant",
        "help-to-buy",
        "fbt-ev-exemption-check",
    ] {
        assert!(reports(&far, command), "{command}: {far:?}");
    }
    assert!(!reports(&far, "excess-contributions"), "{far:?}");
    assert!(!reports(&on("2027-05-31"), "help-indexation"));
    assert!(reports(&on(NEXT_INDEXATION), "help-indexation"));
}

/// The start of a term is the date moved to today, not the later end.
#[test]
fn the_end_of_a_term_is_not_the_date_tested() {
    let facts = json!({"loan_start": "2024-07-03", "loan_term_end": "2049-07-02"});
    let mut all = Vec::new();
    dates_in(&facts, "", &mut all);
    assert_eq!(latest(&all).0, "/loan_start");
}
