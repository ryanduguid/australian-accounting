// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Every dated worksheet calculates on the day it is released. The release
//! workflow's build runs this suite with `RELEASE_SOURCE_COMMIT` set, and the
//! day tested is then the current date; elsewhere it is [`TESTED`], so an
//! ordinary pull request does not start failing when a published table ends.
//! Before tagging, run the release's check with
//! `RELEASE_SOURCE_COMMIT=check cargo test --locked dated_worksheets`.
//!
//! The weekly `rate-expiry.yml` job sets `RATE_EXPIRY_DAY` to its own date and
//! reads what `every_worksheet_answers_in_28_days` prints: each worksheet that
//! answers on [`TESTED`] and refuses 28 days after that date.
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

/// The other commands whose example cannot take [`TESTED`] when its dates and
/// its year move together, and why. For these and [`ALLOWED`]'s, the weekly job
/// reads the end of the periods the catalogue states instead.
const STATED_END_ONLY: &[(&str, &str)] = &[
    (
        "cgt-cost-base-adjustments",
        "the example's demerger is fixed in 2018 and its parcels must be held by then",
    ),
    (
        "deferred-revenue",
        "the example's performance period runs for a year and must start in it",
    ),
    (
        "foreign-pension-upp",
        "the example's method follows the ATO's 2025-26 instructions only",
    ),
    (
        "invalid-carer-tax-offset",
        "the ATO publishes the year's amount after the year has ended",
    ),
    (
        "lodgment-required",
        "the year's lodgment instrument is made as the year ends",
    ),
    (
        "net-medical-expenses-tax-offset",
        "ITAA 1936 s 159P(1A) ended the offset with 2018-19",
    ),
    (
        "ppsr-timing",
        "the example states a time of day, which does not move, in 2025-26",
    ),
    (
        "private-health-insurance-rebate",
        "the example claims for premiums paid from 1 April, whose rates come out in March",
    ),
    (
        "quarterly-sg",
        "payday super replaced the quarterly charge on 1 July 2026",
    ),
];

/// The commands that refuse the day after their last stated period with a code
/// of their own, not `period.unsupported`.
const OWN_CODE: &[(&str, &str)] = &[
    ("age-pension", "age_pension.date_uncovered"),
    ("alcohol-excise", "alcohol_excise.rate_unpublished"),
    ("carer-payment", "carer_payment.date_uncovered"),
    (
        "disability-support-pension",
        "disability_support_pension.date_uncovered",
    ),
    ("fuel-tax-credits", "fuel_tax_credits.rate_unpublished"),
    (
        "invalid-carer-tax-offset",
        "invalid_carer_tax_offset.rate_unpublished",
    ),
    ("jobseeker-payment", "jobseeker_payment.date_uncovered"),
    ("lodgment-required", "lodgment_required.instrument_not_made"),
    ("rent-assistance", "rent_assistance.date_uncovered"),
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

/// Every catalogued worksheet's command, catalogue entry and example facts.
fn worksheets() -> Vec<(String, Value, Value)> {
    let catalogue = api::evaluate("worksheet-catalogue", &json!({})).unwrap();
    let entries = catalogue.as_object().unwrap().iter();
    let worksheet = |(kind, entry): (&String, &Value)| {
        let mut facts = entry["example"]["facts"].clone();
        facts.as_object_mut().unwrap().remove("kind");
        (kind.replace('_', "-"), entry.clone(), facts)
    };
    entries.map(worksheet).collect()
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

/// `facts` with its income year, calendar year or FBT year the one holding `day`.
fn in_year(mut facts: Value, day: i64) -> Value {
    let (y, m, _) = dates::to_civil(day);
    if facts["year"].as_str().is_some_and(|t| t.len() == 7) {
        let start = if m >= 7 { y } else { y - 1 };
        facts["year"] = json!(format!("{start}-{:02}", (start + 1) % 100));
    }
    if facts["year"].as_str().is_some_and(|t| t.len() == 4) {
        facts["year"] = json!(y.to_string());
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
    let mut checked = 0;
    let mut refused = Vec::new();
    for (command, _, facts) in worksheets() {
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

/// The refusal of `facts` on `day`, moving every date by the same number of days
/// and the year with them. A due date on a weekend is not one: `asic-fees`
/// refuses it whichever fees it holds.
fn strict(command: &str, facts: &Value, day: i64) -> Option<api::Refusal> {
    let mut all = Vec::new();
    dates_in(facts, "", &mut all);
    let mut input = facts.clone();
    if !all.is_empty() {
        let moved = day - latest(&all).1;
        for (at, date) in &all {
            *input.pointer_mut(at).unwrap() = json!(dates::format(date + moved));
        }
    }
    let refusal = api::evaluate_coded(command, &in_year(input, day)).err();
    refusal.filter(|r| r.code != "asic_fees.weekend_undecided")
}

/// Whether the weekly job reads the command's stated end, not its example.
fn stated_end_only(command: &str) -> bool {
    ALLOWED.iter().any(|(name, _, _)| *name == command)
        || STATED_END_ONLY.iter().any(|(name, _)| *name == command)
}

/// The last day of the last period the catalogue states.
fn stated_end(entry: &Value) -> i64 {
    let periods = entry["supported_periods"].as_array().unwrap().iter();
    let ends = periods.map(|p| dates::parse(p["end"].as_str().unwrap()).unwrap());
    ends.max().unwrap()
}

/// `facts`, then a copy with each yes/no input but `scope_confirmed` flipped,
/// each with the words that name the input flipped.
fn copies(facts: &Value) -> Vec<(String, Value)> {
    fn flags(value: &Value, at: &str, out: &mut Vec<String>) {
        match value {
            Value::Bool(_) if at != "/scope_confirmed" => out.push(at.to_owned()),
            Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    flags(item, &format!("{at}/{i}"), out);
                }
            }
            Value::Object(fields) => {
                for (key, item) in fields {
                    flags(item, &format!("{at}/{key}"), out);
                }
            }
            _ => {}
        }
    }
    let mut pointers = Vec::new();
    flags(facts, "", &mut pointers);
    let mut out = vec![(String::new(), facts.clone())];
    for at in pointers {
        let mut copy = facts.clone();
        let flag = copy.pointer_mut(&at).unwrap();
        *flag = json!(!flag.as_bool().unwrap());
        out.push((format!(" with {at} flipped"), copy));
    }
    out
}

/// The days the weekly job tests on `today`: 28 days on, and the next 1 July
/// once it is within 56 days.
fn days_ahead(today: i64) -> Vec<i64> {
    let (y, m, _) = dates::to_civil(today);
    let july = format!("{}-07-01", if m >= 7 { y + 1 } else { y });
    let july = Some(dates::parse(&july).unwrap()).filter(|day| day - today <= 56);
    [Some(today + 28), july].into_iter().flatten().collect()
}

/// A line for each day from which the worksheet, or a copy of its example that
/// answers on [`TESTED`], refuses one of `days`. No line depends on `days`, so an
/// ending reads the same every week.
fn endings(command: &str, entry: &Value, facts: &Value, days: &[i64]) -> Vec<String> {
    let tested = dates::parse(TESTED).unwrap();
    if stated_end_only(command) {
        let end = stated_end(entry);
        let ends = end > tested && days.iter().any(|day| *day > end);
        let line = format!("{command}: stated periods end {}", dates::format(end));
        return ends.then_some(line).into_iter().collect();
    }
    let mut found: Vec<(i64, String)> = Vec::new();
    for (flipped, copy) in copies(facts) {
        if strict(command, &copy, tested).is_some() {
            continue;
        }
        for day in days {
            let refusals = (tested + 1..=*day).rev();
            let refusals = refusals.map_while(|d| Some((d, strict(command, &copy, d)?)));
            let Some((from, why)) = refusals.last() else {
                continue;
            };
            if found.iter().all(|(day, _)| *day != from) {
                let line = format!(
                    "{command}: refuses from {}{flipped}: {}: {}",
                    dates::format(from),
                    why.code,
                    why.message
                );
                found.push((from, line));
            }
        }
    }
    found.into_iter().map(|(_, line)| line).collect()
}

/// Every catalogued worksheet, dated or not, answers on [`TESTED`] in the year
/// holding it, or is named with a reason.
#[test]
fn every_worksheet_answers_in_the_year_tested_or_is_named() {
    let tested = dates::parse(TESTED).unwrap();
    let all = worksheets();
    for name in STATED_END_ONLY.iter().map(|(name, _)| name) {
        assert!(all.iter().any(|(command, _, _)| command == name), "{name}");
    }
    let refused: Vec<String> = all
        .iter()
        .filter(|(command, _, _)| !stated_end_only(command))
        .filter_map(|(command, _, facts)| {
            strict(command, facts, tested).map(|why| format!("{command}: {}", why.message))
        })
        .collect();
    assert_eq!(refused, [""; 0], "of {} worksheets", all.len());
}

/// No worksheet answers for the day after the last period it states.
#[test]
fn the_day_after_the_last_stated_period_is_refused() {
    for (command, entry, facts) in worksheets() {
        let own = OWN_CODE.iter().find(|(name, _)| *name == command);
        let expected = own.map_or("period.unsupported", |(_, code)| code);
        let day = stated_end(&entry) + 1;
        let code = strict(&command, &facts, day).map(|r| r.code);
        assert_eq!(code, Some(expected), "{command} {}", dates::format(day));
    }
}

#[test]
fn the_weekly_job_tests_1_july_from_56_days_before() {
    let ahead = |date: &str| {
        let days = days_ahead(dates::parse(date).unwrap());
        days.into_iter().map(dates::format).collect::<Vec<_>>()
    };
    assert_eq!(ahead("2027-05-05"), ["2027-06-02"]);
    assert_eq!(ahead("2027-05-06"), ["2027-06-03", "2027-07-01"]);
    assert_eq!(ahead("2027-07-01"), ["2027-07-29"]);
}

/// The weekly job names a worksheet whose example ends, by the day it starts to
/// refuse, and a named exception by its stated end only once that is after
/// [`TESTED`].
#[test]
fn an_ending_is_reported_by_the_day_it_starts() {
    let all = worksheets();
    let lines = |name: &str, past_end: i64| {
        let (command, entry, facts) = all.iter().find(|(c, _, _)| c == name).unwrap();
        let end = stated_end(entry);
        let found = endings(command, entry, facts, &[end + past_end, end + 40]);
        (dates::format(end), dates::format(end + 1), found)
    };
    let (_, from, found) = lines("fbt-ev-exemption-check", 28);
    let start = format!("fbt-ev-exemption-check: refuses from {from}: period.unsupported: ");
    assert!(
        found.len() == 1 && found[0].starts_with(&start),
        "{found:?}"
    );
    let (end, _, found) = lines("capital-works", 1);
    assert_eq!(found, [format!("capital-works: stated periods end {end}")]);
    assert_eq!(lines("net-medical-expenses-tax-offset", 1).2, [""; 0]);
}

/// The day the weekly job tests. A day before [`TESTED`] is refused, as
/// [`endings`] would look at fewer than 28 days, or at none, and the run would
/// read as clear.
fn weekly_day(set: &str) -> i64 {
    let day = dates::parse(set).expect("RATE_EXPIRY_DAY is a YYYY-MM-DD date");
    let tested = dates::parse(TESTED).unwrap();
    assert!(day >= tested, "the day tested is before {TESTED}");
    day
}

#[test]
fn the_weekly_job_takes_the_day_tested() {
    assert_eq!(weekly_day(TESTED), dates::parse(TESTED).unwrap());
}

/// January's usual slip, the year just ended, stops the run before its count.
#[test]
#[should_panic(expected = "the day tested is before")]
fn the_weekly_job_refuses_a_day_before_the_one_tested() {
    let before = dates::parse(TESTED).unwrap() - 1;
    weekly_day(&dates::format(before));
}

/// What the weekly job reads: a line for each ending, then the count of
/// worksheets, last so that a run that stops early never reads as clear.
fn weekly_report(found: &[String], checked: usize) -> String {
    let endings: String = found
        .iter()
        .map(|line| format!("ending: {line}\n"))
        .collect();
    format!("\n{endings}checked {checked} worksheets\n")
}

#[test]
fn the_weekly_report_ends_with_its_count() {
    let found = ["a: refuses".to_string(), "b: refuses".to_string()];
    let report = "\nending: a: refuses\nending: b: refuses\nchecked 3 worksheets\n";
    assert_eq!(weekly_report(&found, 3), report);
    assert_eq!(weekly_report(&[], 3), "\nchecked 3 worksheets\n");
}

/// A copy flips 1 yes/no input, in a list as well, and says which.
#[test]
fn a_copy_names_the_input_it_flips() {
    let facts = json!({"scope_confirmed": true, "items": [{"own": true}, false]});
    let flipped: Vec<String> = copies(&facts).into_iter().map(|(name, _)| name).collect();
    let names = ["", " with /items/0/own flipped", " with /items/1 flipped"];
    assert_eq!(flipped, names);
}

/// Reports the endings on `RATE_EXPIRY_DAY` (YYYY-MM-DD) and fails on one. An
/// ordinary run does the same for [`TESTED`] but does not fail, as a rate may
/// end within 28 days of a release.
#[test]
fn every_worksheet_answers_in_28_days() {
    let set = std::env::var("RATE_EXPIRY_DAY").ok();
    let today = weekly_day(set.as_deref().unwrap_or(TESTED));
    let all = worksheets();
    let days = days_ahead(today);
    let found = all.iter().flat_map(|(c, e, f)| endings(c, e, f, &days));
    let found: Vec<String> = found.collect();
    print!("{}", weekly_report(&found, all.len()));
    assert!(set.is_none() || found.is_empty(), "{} endings", found.len());
}
