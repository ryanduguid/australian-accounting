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
        "capital-works",
        &["input.day_count_invalid"],
        "the example claims more days than are left in the year",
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
        "s 75-10(3) fixes the valuation day at 1 July 2000",
    ),
    (
        "help-indexation",
        &["help_indexation.date_outside_period", "period.unsupported"],
        "the next indexation, on 1 June, is not published yet",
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

fn today() -> i64 {
    if std::env::var_os("RELEASE_SOURCE_COMMIT").is_none() {
        return dates::parse(TESTED).unwrap();
    }
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    dates::parse("1970-01-01").unwrap() + i64::try_from(seconds.as_secs() / 86_400).unwrap()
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

/// The refusals when the latest date of the example is `today`: with its
/// other dates kept, then with every date moved by the same number of days,
/// each in today's year and in the example's. None where any calculates.
fn refusals(command: &str, facts: &Value, all: &[(String, i64)], today: i64) -> Vec<api::Refusal> {
    let (latest, day) = all.iter().max_by_key(|(_, day)| *day).unwrap();
    let moved = today - day;
    let mut why = Vec::new();
    for together in [false, true] {
        let mut input = facts.clone();
        for (at, day) in all {
            if together || at == latest {
                *input.pointer_mut(at).unwrap() = json!(dates::format(day + moved));
            }
        }
        for input in [in_year(input.clone(), today), input] {
            match api::evaluate_coded(command, &input) {
                Ok(_) => return Vec::new(),
                Err(refused) => why.push(refused),
            }
        }
    }
    why
}

#[test]
fn every_dated_worksheet_calculates_today() {
    let today = today();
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
        let allowed = ALLOWED
            .iter()
            .find(|(allowed, _, _)| *allowed == command)
            .map_or(&[][..], |(_, codes, _)| codes);
        refused.extend(
            refusals(&command, &facts, &all, today)
                .iter()
                .find(|r| !allowed.contains(&r.code))
                .map(|r| format!("{command}: {}: {}", r.code, r.message)),
        );
    }
    assert!(checked > 0);
    assert!(
        refused.is_empty(),
        "{} of {checked} dated worksheets refuse {}:\n{}",
        refused.len(),
        dates::format(today),
        refused.join("\n")
    );
}
