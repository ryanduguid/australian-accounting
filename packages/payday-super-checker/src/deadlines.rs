// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Deadline engine: SGAA 1992 s 18C pathways.
//!
//! - USUAL_7BD: s 6(1) usual period, the 7th business day after the QE day
//! - EXTENDED_20BD: s 18C(2) item 1, a first eligible contribution to a fund
//! - OUT_OF_CYCLE: s 18C(2) item 2 and F2026L00784, the usual period of the
//!   actual subsequent non-out-of-cycle QE payment
//! - ITEM4_ALIGNED: s 18C(2) item 4, a later QE day inheriting an evidenced
//!   earlier eligible contribution's later end
//! - SKIP_DB: defined-benefit interests, not lateness tested (s 18A(3))
//!
//! Exceptional-circumstances determinations (item 3) are not modelled.

use std::collections::BTreeMap;

use crate::calendar::{BusinessCalendar, UnresolvedDay};
use crate::csv_io::zero;
use crate::decimal::Decimal;
use crate::py::Date;
use crate::{Failure, Result, py, returned};

pub const REGIME_START: Date = Date {
    year: 2026,
    month: 7,
    day: 1,
};

pub const USUAL_7BD: &str = "USUAL_7BD";
pub const EXTENDED_20BD: &str = "EXTENDED_20BD";
pub const OUT_OF_CYCLE: &str = "OUT_OF_CYCLE";
pub const ITEM4_ALIGNED: &str = "ITEM4_ALIGNED";
pub const LATEST_APPLICABLE: &str = "S18C_2_LATEST";
pub const SKIP_DB: &str = "SKIP_DB";

pub const STATUS_SKIPPED: &str = "SKIPPED";
pub const STATUS_SETTLED: &str = "SETTLED";
pub const STATUS_UNRESOLVED: &str = "UNRESOLVED";

const UNRESOLVED_CAVEAT_PREFIX: &str = "this deadline depends on unresolved holiday";

/// Plain-English name for each pathway.
pub fn pathway_words(pathway: &str) -> &str {
    match pathway {
        USUAL_7BD => "strict 7-business-day",
        EXTENDED_20BD => "20-business-day",
        OUT_OF_CYCLE => "out-of-cycle",
        ITEM4_ALIGNED => "item 4 aligned",
        LATEST_APPLICABLE => "latest applicable s 18C(2)",
        other => other,
    }
}

#[derive(Clone, Debug)]
pub struct ContribLine {
    pub employee_id: String,
    pub qe_day: Date,
    pub sg_amount: Decimal,
    pub remitted: Option<Date>,
    pub remitted_amount: Option<Decimal>,
    pub received: Option<Date>,
    pub first_to_fund: bool,
    pub out_of_cycle: bool,
    pub next_standard_qe_day: Option<Date>,
    pub db_interest: bool,
    pub row: i64,
    pub duplicate_note: String,
    pub matched_amount: Option<Decimal>,
    pub join_caveats: Vec<String>,
    /// A fund or clearing house says some of this contribution came back.
    pub returned_by_fund: bool,
    /// Dated, amount-specific receipts, returns and allocations beyond the row's
    /// own columns.
    pub events: Vec<ContribEvent>,
    /// `assess` found a return not shown to be a rejection or a reg 7.07G(3) refund.
    pub return_not_shown: bool,
    /// What the input says stands behind the receipt; never weighed in a verdict.
    pub evidence: crate::evidence::Evidence,
}

/// What happened to some of a line's money.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventKind {
    /// The fund received this amount on the event's date.
    Received,
    /// The fund returned this amount on the event's date. `receipt` names the
    /// receipt it came out of; none says no receipt is on record for it.
    Returned {
        receipt: Option<Date>,
        notified: Option<Date>,
    },
    /// The fund's records show it allocated this amount of `receipt` on the
    /// event's date.
    Allocated { receipt: Date },
}

#[derive(Clone, Debug)]
pub struct ContribEvent {
    pub kind: EventKind,
    pub date: Date,
    pub amount: Decimal,
    /// The event's row in its own file; 0 for one supplied through the API.
    pub row: i64,
}

/// The most a receipt date on this row can evidence.
pub fn receipt_amount_cap(line: &ContribLine) -> &Decimal {
    line.matched_amount
        .as_ref()
        .or(line.remitted_amount.as_ref())
        .unwrap_or(&line.sg_amount)
}

/// Whether the row states an amount its fund-receipt date can evidence.
pub fn receipt_amount_evidenced(line: &ContribLine) -> bool {
    line.matched_amount.is_some() || line.remitted_amount.is_some()
}

#[derive(Clone, Debug)]
pub struct Deadline {
    pub due: Option<Date>,
    pub pathway: String,
    pub notes: Vec<String>,
    pub caveats: Vec<String>,
    pub own_due: Option<Date>,
    pub item2_due: Option<Date>,
    pub possible_item4_due: Option<Date>,
    /// The earliest latest due day an evidenced earlier contribution gives under
    /// item 4, whether or not it moves the row's own deadline.
    pub(crate) item4_floor: Option<Date>,
    /// The latest due day an earlier contribution, evidenced or not, could give
    /// under item 4 on any reading of the unresolved days.
    pub(crate) item4_ceiling: Option<Date>,
    pub possible_dues: Vec<Date>,
    pub unresolved_days: Vec<UnresolvedDay>,
    pub status: String,
    pub due_date_note: Option<String>,
    pub item2_possible_dues: Vec<Date>,
}

impl Deadline {
    pub(crate) fn new(due: Option<Date>, pathway: &str) -> Deadline {
        let (possible_dues, status) = match due {
            Some(d) => (vec![d], STATUS_SETTLED.to_string()),
            None => (
                Vec::new(),
                if pathway == SKIP_DB {
                    STATUS_SKIPPED.to_string()
                } else {
                    STATUS_UNRESOLVED.to_string()
                },
            ),
        };
        Deadline {
            due,
            pathway: pathway.to_string(),
            notes: Vec::new(),
            caveats: Vec::new(),
            own_due: None,
            item2_due: None,
            possible_item4_due: None,
            item4_floor: None,
            item4_ceiling: None,
            possible_dues,
            unresolved_days: Vec::new(),
            status,
            due_date_note: None,
            item2_possible_dues: Vec::new(),
        }
    }

    pub fn earliest_due(&self) -> Option<Date> {
        self.due.or_else(|| self.possible_dues.first().copied())
    }

    pub fn latest_due(&self) -> Option<Date> {
        self.due.or_else(|| self.possible_dues.last().copied())
    }

    pub fn is_unresolved(&self) -> bool {
        self.possible_dues.len() > 1
    }

    pub fn due_display(&self) -> String {
        if let Some(d) = self.due {
            d.isoformat()
        } else if let (Some(first), Some(last)) =
            (self.possible_dues.first(), self.possible_dues.last())
        {
            format!("{} to {}", first.isoformat(), last.isoformat())
        } else {
            "not applicable".to_string()
        }
    }
}

fn format_date_list(dates: &[Date]) -> String {
    dates
        .iter()
        .map(|d| d.isoformat())
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_unresolved_days(unresolved: &[UnresolvedDay]) -> String {
    unresolved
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
        .join("; ")
}

fn unresolved_texts(possible: &[Date], unresolved: &[UnresolvedDay]) -> (String, String) {
    let dates = format_date_list(possible);
    let holidays = format_unresolved_days(unresolved);
    let note = format!(
        "No fixed due date emitted: depends on unresolved s 6(1) holiday(s) {holidays}. \
         Possible due dates: {dates}."
    );
    let caveat = format!(
        "{UNRESOLVED_CAVEAT_PREFIX}(s) {holidays}: SGAA 1992 s 6(1) does not settle whether \
         an evening part-day holiday is 'a day which is a public holiday' or whether a statewide \
         holiday replaced locally in part of a state is a public holiday 'for the whole of' that \
         state. Possible due dates are {dates}; apply --holidays-override if confirmed"
    );
    (note, caveat)
}

#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
pub fn compute_due(line: &ContribLine, cal: &BusinessCalendar) -> Result<Deadline> {
    if line.qe_day < REGIME_START {
        return Err(Failure::Value(format!(
            "row {}: QE day {} is before 1 Jul 2026: \
             the old quarterly SG law applies to it; this tool covers payday super only",
            line.row,
            line.qe_day.isoformat()
        )));
    }
    if line.db_interest {
        let mut dl = Deadline::new(None, SKIP_DB);
        dl.notes.push(
            "defined-benefit interest: notional contribution is treated as received \
             on the QE day (SGAA s 18A(3)); lateness testing skipped"
                .into(),
        );
        return Ok(dl);
    }
    let mut notes = Vec::new();
    let mut caveats = Vec::new();
    let mut valid_next: Option<Date> = None;

    if line.out_of_cycle {
        let Some(next) = line.next_standard_qe_day else {
            return Err(Failure::Value(format!(
                "row {}: out_of_cycle=yes requires next_standard_qe_day. \
                 F2026L00784 s 5 requires a subsequent non-out-of-cycle QE payment \
                 on the next day consistent with the established schedule; a final \
                 or termination payment does not qualify without that subsequent \
                 payment. Supply the next standard payday or set out_of_cycle=no",
                line.row
            )));
        };
        if next <= line.qe_day {
            return Err(Failure::Value(format!(
                "row {}: next_standard_qe_day must be after qe_day",
                line.row
            )));
        }
        valid_next = Some(next);
    } else if let Some(next) = line.next_standard_qe_day {
        if next <= line.qe_day {
            caveats.push(format!(
                "next standard QE day {} is not after the QE day {} and the out-of-cycle flag \
                 is not set, so the column was ignored. Correct it or set out_of_cycle=yes",
                next.isoformat(),
                line.qe_day.isoformat()
            ));
        } else {
            valid_next = Some(next);
        }
    }

    let all_unresolved: Vec<Date> = cal.unresolved_days().map(|u| u.day).collect();
    let mut max_end = line.qe_day;
    if let Some(next) = valid_next {
        max_end = max_end.max(cal.add_business_days_excluding(next, 7, &all_unresolved)?);
    }
    if line.first_to_fund {
        max_end = max_end.max(cal.add_business_days_excluding(line.qe_day, 20, &all_unresolved)?);
    }
    if !line.out_of_cycle && !line.first_to_fund {
        max_end = max_end.max(cal.add_business_days_excluding(line.qe_day, 7, &all_unresolved)?);
    }

    let active = cal.unresolved_in_range(line.qe_day, max_end);
    if active.len() > 16 {
        return Err(Failure::Value(format!(
            "row {}: too many unresolved holidays ({}) in deadline window",
            line.row,
            active.len()
        )));
    }

    let mut scenario_results: Vec<(Date, &'static str, String)> =
        Vec::with_capacity(1usize << active.len());
    let mut possible_dues: Vec<Date> = Vec::new();
    let mut item2_possible_dues: Vec<Date> = Vec::new();

    for mask in 0..(1usize << active.len()) {
        let excluded: Vec<Date> = active
            .iter()
            .enumerate()
            .filter(|(idx, _)| (mask >> idx) & 1 == 1)
            .map(|(_, u)| u.day)
            .collect();
        let mut candidates: Vec<(Date, &'static str, String)> = Vec::new();
        if line.out_of_cycle
            && let Some(next) = valid_next
        {
            candidates.push((
                cal.add_business_days_excluding(next, 7, &excluded)?,
                OUT_OF_CYCLE,
                format!(
                    "out-of-cycle earnings: deadline is the usual period of the next \
                     schedule-consistent day on which the employer actually made a \
                     subsequent non-out-of-cycle QE payment, {} \
                     (s 18C(2) item 2; F2026L00784 s 5)",
                    next.isoformat()
                ),
            ));
        } else if let Some(next) = valid_next {
            let item2 = cal.add_business_days_excluding(next, 7, &excluded)?;
            if !item2_possible_dues.contains(&item2) {
                item2_possible_dues.push(item2);
            }
        }
        if line.first_to_fund {
            candidates.push((
                cal.add_business_days_excluding(line.qe_day, 20, &excluded)?,
                EXTENDED_20BD,
                "first eligible contribution to this fund: extended usual period, \
                 20 business days (s 18C(2) item 1)"
                    .into(),
            ));
        }
        if candidates.is_empty() {
            candidates.push((
                cal.add_business_days_excluding(line.qe_day, 7, &excluded)?,
                USUAL_7BD,
                String::new(),
            ));
        }
        // `max` keeps the first of equal candidates within each scenario.
        let mut best = 0;
        for (i, c) in candidates.iter().enumerate() {
            if c.0 > candidates[best].0 {
                best = i;
            }
        }
        let chosen = candidates.swap_remove(best);
        if !possible_dues.contains(&chosen.0) {
            possible_dues.push(chosen.0);
        }
        scenario_results.push(chosen);
    }

    possible_dues.sort();
    item2_possible_dues.sort();
    let causal_unresolved: Vec<UnresolvedDay> = active
        .into_iter()
        .enumerate()
        .filter(|(idx, _)| {
            let step = 1usize << idx;
            (0..scenario_results.len())
                .filter(|m| m & step == 0)
                .any(|m| scenario_results[m].0 != scenario_results[m | step].0)
        })
        .map(|(_, u)| u)
        .collect();

    let first_pathway = scenario_results[0].1;
    let same_pathway = scenario_results.iter().all(|(_, p, _)| *p == first_pathway);

    if possible_dues.len() == 1 {
        let (due, pathway, note) = scenario_results.swap_remove(0);
        if !note.is_empty() {
            notes.push(note);
        }
        if line.out_of_cycle && line.first_to_fund && line.next_standard_qe_day.is_some() {
            notes.push(
                "both the out-of-cycle and first-contribution rules apply; using the \
                 later deadline"
                    .into(),
            );
        }
        let mut dl = Deadline::new(Some(due), pathway);
        dl.notes = notes;
        dl.caveats = caveats;
        dl.item2_due = if item2_possible_dues.len() == 1 {
            Some(item2_possible_dues[0])
        } else {
            None
        };
        dl.item2_possible_dues = item2_possible_dues;
        Ok(dl)
    } else {
        let pathway = if same_pathway {
            first_pathway
        } else {
            LATEST_APPLICABLE
        };
        if same_pathway && !scenario_results[0].2.is_empty() {
            notes.push(scenario_results[0].2.clone());
        }
        if line.out_of_cycle && line.first_to_fund && line.next_standard_qe_day.is_some() {
            notes.push(
                "both the out-of-cycle and first-contribution rules apply; using the \
                 later deadline"
                    .into(),
            );
        }
        let (note, caveat) = unresolved_texts(&possible_dues, &causal_unresolved);
        caveats.push(caveat);
        let mut dl = Deadline::new(None, pathway);
        dl.notes = notes;
        dl.caveats = caveats;
        dl.possible_dues = possible_dues;
        dl.unresolved_days = causal_unresolved;
        dl.status = STATUS_UNRESOLVED.to_string();
        dl.due_date_note = Some(note);
        dl.item2_due = if item2_possible_dues.len() == 1 {
            Some(item2_possible_dues[0])
        } else {
            None
        };
        dl.item2_possible_dues = item2_possible_dues;
        Ok(dl)
    }
}

/// Caveat rows that supply a next standard QE day without the flag,
/// written against the final deadline.
#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
pub fn annotate_missing_flag(pairs: &mut [(ContribLine, Deadline)]) {
    for (line, dl) in pairs.iter_mut() {
        let Some(next) = line.next_standard_qe_day else {
            continue;
        };
        let Some(due_min) = dl.earliest_due() else {
            continue;
        };
        let due_max = dl.latest_due().expect("earliest implies latest");
        let words = pathway_words(&dl.pathway).to_string();
        if let (Some(item2), Some(due)) = (dl.item2_due, dl.due) {
            if item2 > due {
                dl.caveats.push(format!(
                    "a next standard QE day {} is supplied but the out-of-cycle flag is not set, \
                     so the {words} deadline {} was used. If this payday \
                     is out of cycle, set out_of_cycle=yes and the deadline becomes \
                     {} (s 18C(2) item 2; F2026L00784)",
                    next.isoformat(),
                    due.isoformat(),
                    item2.isoformat()
                ));
            } else {
                dl.caveats.push(format!(
                    "a next standard QE day {} is supplied but the out-of-cycle flag is not set. \
                     The {words} deadline {} was used, and setting out_of_cycle=yes \
                     would not change it: the item 2 deadline is {}, which is no later \
                     (s 18C(2) items 1, 2 and 4)",
                    next.isoformat(),
                    due.isoformat(),
                    item2.isoformat()
                ));
            }
            continue;
        }
        let item2_candidates = if !dl.item2_possible_dues.is_empty() {
            &dl.item2_possible_dues
        } else {
            continue;
        };
        let i2_min = item2_candidates[0];
        let i2_max = *item2_candidates.last().expect("non-empty");
        let i2_label = if i2_min == i2_max {
            i2_min.isoformat()
        } else {
            format!("{} to {}", i2_min.isoformat(), i2_max.isoformat())
        };
        let due_label = dl.due_display();
        if i2_min > due_max {
            dl.caveats.push(format!(
                "a next standard QE day {} is supplied but the out-of-cycle flag is not set, \
                 so the {words} deadline ({due_label}) was used. If this payday \
                 is out of cycle, set out_of_cycle=yes and the deadline becomes \
                 {i2_label} (s 18C(2) item 2; F2026L00784)",
                next.isoformat()
            ));
        } else if i2_max <= due_min {
            dl.caveats.push(format!(
                "a next standard QE day {} is supplied but the out-of-cycle flag is not set. \
                 The {words} deadline ({due_label}) was used, and setting out_of_cycle=yes \
                 would not change it: the item 2 deadline is {i2_label}, which is no later \
                 (s 18C(2) items 1, 2 and 4)",
                next.isoformat()
            ));
        } else {
            dl.caveats.push(format!(
                "a next standard QE day {} is supplied but the out-of-cycle flag is not set. \
                 The {words} deadline ({due_label}) was used; depending on unresolved \
                 holidays, setting out_of_cycle=yes yields {i2_label} \
                 (s 18C(2) items 1, 2 and 4)",
                next.isoformat()
            ));
        }
    }
}

/// The same calendar date a year earlier; 29 February falls back to 28.
fn twelve_months_before(d: Date) -> Result<Date> {
    let year = i64::from(d.year) - 1;
    d.with_year(year)
        .or_else(|| Date::new(year, 2, 28).ok())
        .ok_or_else(|| Failure::Value(format!("year {year} is out of range")))
}

/// First day of the 12-month pre-payment window in s 18C(1)(c)(ii).
pub fn earliest_prepayment_day(qe_day: Date) -> Result<Date> {
    Ok(twelve_months_before(qe_day.add_days(-1)?)?.add_days(1)?)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Evidence {
    Confirmed,
    Possible,
    Impossible,
}

#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
fn item4_evidence(
    line: &ContribLine,
    confirmed_due: Date,
    possible_due: Date,
    as_at: Option<Date>,
) -> Result<Evidence> {
    if line.sg_amount.le(&zero())? || line.db_interest {
        return Ok(Evidence::Impossible);
    }
    let earliest = earliest_prepayment_day(line.qe_day)?;
    let receipt_evidence = |receipt: Date| {
        if as_at.is_none_or(|a| receipt <= a) {
            if receipt < line.qe_day || receipt <= confirmed_due {
                return Evidence::Confirmed;
            }
            if receipt > possible_due {
                return Evidence::Impossible;
            }
            return Evidence::Possible;
        }
        if receipt <= possible_due {
            Evidence::Possible
        } else {
            Evidence::Impossible
        }
    };
    if returned::carries_return_facts(line) {
        // A returned amount is not an eligible contribution, so only what the
        // fund kept can confirm item 4, and not while that is unknown.
        if returned::cannot_reconcile(line) {
            return Ok(Evidence::Possible);
        }
        for r in returned::receipts(line)? {
            if r.date >= earliest && r.eligible()?.gt(&zero())? {
                let evidence = receipt_evidence(r.date);
                // On a line with a return, a receipt confirms nothing until the
                // fund's allocation of it shows it was an eligible contribution.
                let by = as_at.map_or(confirmed_due, |a| a.min(confirmed_due));
                let unproven = returned::has_return_event(line)
                    && r.eligible()?.gt(&returned::allocated(line, r.date, by)?)?;
                return Ok(if unproven && matches!(evidence, Evidence::Confirmed) {
                    Evidence::Possible
                } else {
                    evidence
                });
            }
        }
        return Ok(if as_at.is_none_or(|a| a <= possible_due) {
            Evidence::Possible
        } else {
            Evidence::Impossible
        });
    }
    if receipt_amount_cap(line).le(&zero())? {
        return Ok(Evidence::Impossible);
    }
    if let Some(receipt) = line.received {
        if receipt < earliest {
            return Ok(Evidence::Impossible);
        }
        return Ok(receipt_evidence(receipt));
    }
    if line.remitted.is_some_and(|r| r > possible_due) {
        return Ok(Evidence::Impossible);
    }
    Ok(Evidence::Possible)
}

fn set_item4_unresolved(
    dl: &mut Deadline,
    possible: Vec<Date>,
    extra_unresolved: &[UnresolvedDay],
) {
    dl.possible_dues = possible;
    dl.due = None;
    dl.pathway = ITEM4_ALIGNED.into();
    dl.status = STATUS_UNRESOLVED.into();
    for u in extra_unresolved {
        if !dl.unresolved_days.iter().any(|x| x.day == u.day) {
            dl.unresolved_days.push(u.clone());
        }
    }
    dl.unresolved_days.sort_by_key(|u| u.day);
    let (note, caveat) = unresolved_texts(&dl.possible_dues, &dl.unresolved_days);
    dl.caveats
        .retain(|c| !c.starts_with(UNRESOLVED_CAVEAT_PREFIX));
    dl.due_date_note = Some(note);
    dl.caveats.push(caveat);
}

fn pointwise_max(a: &[Date], b: &[Date]) -> Vec<Date> {
    let mut merged: Vec<Date> = Vec::new();
    for &x in a {
        for &y in b {
            let d = x.max(y);
            if !merged.contains(&d) {
                merged.push(d);
            }
        }
    }
    merged.sort();
    merged
}

fn merge_confirmed_window(
    group_possible: &mut Vec<Date>,
    group_unresolved: &mut Vec<UnresolvedDay>,
    dl: &Deadline,
) {
    if group_possible.is_empty() {
        *group_possible = dl.possible_dues.clone();
        *group_unresolved = dl.unresolved_days.clone();
        return;
    }
    let g_floor = group_possible[0];
    let g_ceil = *group_possible.last().expect("non-empty");
    let r_floor = dl.possible_dues[0];
    let r_ceil = *dl.possible_dues.last().expect("non-empty");
    if g_ceil <= r_floor {
        *group_possible = dl.possible_dues.clone();
        *group_unresolved = dl.unresolved_days.clone();
    } else if r_ceil > g_floor {
        *group_possible = pointwise_max(group_possible, &dl.possible_dues);
        for u in &dl.unresolved_days {
            if !group_unresolved.iter().any(|x| x.day == u.day) {
                group_unresolved.push(u.clone());
            }
        }
    }
}

/// Apply SGAA s 18C(2) item 4 without manufacturing its missing facts.
#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
pub fn apply_item4(pairs: &mut [(ContribLine, Deadline)], as_at: Option<Date>) -> Result<()> {
    // Employees in first-appearance order, each with its pairs' indices.
    let mut grouped: crate::Groups<usize> = crate::Groups::default();
    for (i, (line, dl)) in pairs.iter().enumerate() {
        if dl.pathway != SKIP_DB && !dl.possible_dues.is_empty() {
            grouped.push(line.employee_id.clone(), i);
        }
    }
    let by_employee = grouped.entries;
    let mut folded: crate::Groups<usize> = crate::Groups::default();
    for (k, (id, _)) in by_employee.iter().enumerate() {
        folded.push(py::casefold(id), k);
    }
    let by_casefold = folded.entries;
    for (_, variants) in &by_casefold {
        if variants.len() < 2 {
            continue;
        }
        let mut rows: Vec<i64> = variants
            .iter()
            .flat_map(|&k| by_employee[k].1.iter().map(|&i| pairs[i].0.row))
            .collect();
        rows.sort();
        let listed: Vec<String> = rows.iter().map(i64::to_string).collect();
        let caveat = format!(
            "the employee ids on rows {} differ only by \
             capitalisation and are treated as different people, so no \
             deadline is aligned between them (s 18C(2) item 4). If they \
             are one person, make the ids match",
            listed.join(", ")
        );
        for &k in variants {
            for &i in &by_employee[k].1 {
                pairs[i].1.caveats.push(caveat.clone());
            }
        }
    }

    for (_, indices) in &by_employee {
        let mut items = indices.clone();
        items.sort_by_key(|&i| (pairs[i].0.qe_day, pairs[i].0.row));
        let mut confirmed_possible: Vec<Date> = Vec::new();
        let mut confirmed_unresolved: Vec<UnresolvedDay> = Vec::new();
        let mut possible_latest: Option<Date> = None;
        let mut index = 0;
        while index < items.len() {
            let mut end = index;
            while end < items.len() && pairs[items[end]].0.qe_day == pairs[items[index]].0.qe_day {
                end += 1;
            }
            let mut group_confirmed_possible = confirmed_possible.clone();
            let mut group_confirmed_unresolved = confirmed_unresolved.clone();
            let mut group_possible = possible_latest;
            for &i in &items[index..end] {
                let (line, dl) = &mut pairs[i];
                let row_min = dl
                    .earliest_due()
                    .expect("non-skipped lines have candidates");
                let row_max = dl.latest_due().expect("earliest implies latest");

                dl.item4_floor = confirmed_possible.first().copied();
                dl.item4_ceiling = possible_latest;
                if !confirmed_possible.is_empty() {
                    let c_floor = confirmed_possible[0];
                    let c_ceil = *confirmed_possible.last().expect("non-empty");
                    if confirmed_possible.len() == 1 && c_floor > row_min {
                        dl.own_due = dl.due;
                        if c_floor >= row_max {
                            dl.notes.push(format!(
                                "deadline aligned to an evidenced earlier eligible \
                                 contribution's latest due day {} (s 18C(2) item 4)",
                                c_floor.isoformat()
                            ));
                            dl.possible_dues = vec![c_floor];
                            dl.due = Some(c_floor);
                            dl.pathway = ITEM4_ALIGNED.into();
                            dl.status = STATUS_SETTLED.into();
                            dl.due_date_note = None;
                            dl.unresolved_days.clear();
                            dl.caveats
                                .retain(|c| !c.starts_with(UNRESOLVED_CAVEAT_PREFIX));
                        } else {
                            let mut raised: Vec<Date> =
                                dl.possible_dues.iter().map(|d| (*d).max(c_floor)).collect();
                            raised.sort();
                            raised.dedup();
                            dl.notes.push(format!(
                                "deadline aligned where earlier than evidenced earlier \
                                 eligible contribution's due day {} (s 18C(2) item 4)",
                                c_floor.isoformat()
                            ));
                            set_item4_unresolved(dl, raised, &[]);
                        }
                    } else if confirmed_possible.len() > 1 && c_floor >= row_max {
                        dl.own_due = dl.due;
                        dl.notes.push(format!(
                            "deadline aligned to an evidenced earlier eligible \
                             contribution's later due period {} to {} (s 18C(2) item 4)",
                            c_floor.isoformat(),
                            c_ceil.isoformat()
                        ));
                        set_item4_unresolved(dl, confirmed_possible.clone(), &confirmed_unresolved);
                    } else if confirmed_possible.len() > 1 && c_ceil > row_min {
                        dl.own_due = dl.due;
                        let merged = pointwise_max(&dl.possible_dues, &confirmed_possible);
                        set_item4_unresolved(dl, merged, &confirmed_unresolved);
                    }
                }

                let due_min = dl
                    .earliest_due()
                    .expect("non-skipped lines have candidates");
                let due_max = dl.latest_due().expect("earliest implies latest");
                let mut widest = due_max;
                if let Some(possible) = possible_latest
                    && possible > widest
                {
                    widest = possible;
                    dl.possible_item4_due = Some(possible);
                }
                match item4_evidence(line, due_min, widest, as_at)? {
                    Evidence::Confirmed => {
                        merge_confirmed_window(
                            &mut group_confirmed_possible,
                            &mut group_confirmed_unresolved,
                            dl,
                        );
                        group_possible = Some(group_possible.map_or(widest, |g| g.max(widest)));
                    }
                    Evidence::Possible => {
                        group_possible = Some(group_possible.map_or(widest, |g| g.max(widest)));
                    }
                    Evidence::Impossible => {}
                }
            }
            confirmed_possible = group_confirmed_possible;
            confirmed_unresolved = group_confirmed_unresolved;
            possible_latest = group_possible;
            index = end;
        }
    }
    Ok(())
}

/// What one settled reading of the unresolved days makes of a row's deadline.
struct ReadDue {
    due: Date,
    possible_item4: Option<Date>,
    item4_ceiling: Option<Date>,
    pathway: String,
}

/// Align later paydays under SGAA s 18C(2) item 4 on every settled reading of the
/// unresolved days.
///
/// Item 4 needs an earlier contribution that 'was applied under subsection (1)', so
/// was received in time. Where an unresolved day decides that, it also decides the
/// later deadline, which is then left unresolved instead of unextended.
pub fn align_deadlines(
    pairs: &mut [(ContribLine, Deadline)],
    cal: &BusinessCalendar,
    as_at: Date,
) -> Result<()> {
    let mut grouped: crate::Groups<usize> = crate::Groups::default();
    for (i, (line, dl)) in pairs.iter().enumerate() {
        if !dl.possible_dues.is_empty() {
            grouped.push(line.employee_id.clone(), i);
        }
    }
    let mut calendars = BTreeMap::new();
    let mut read = Vec::new();
    for (_, items) in grouped.entries {
        let linked = linked_rows(pairs, items);
        let days = open_days(pairs, &linked, cal);
        if days.len() > 16 {
            return Err(Failure::Value(format!(
                "row {}: too many unresolved holidays ({}) in linked deadline windows",
                pairs[linked[0]].0.row,
                days.len()
            )));
        }
        if !days.is_empty() {
            let readings = read_deadlines(pairs, &linked, &days, cal, &mut calendars, as_at)?;
            read.push((linked, days, readings));
        }
    }
    apply_item4(pairs, Some(as_at))?;
    for (linked, days, readings) in &read {
        for (k, &i) in linked.iter().enumerate() {
            let row: Vec<&ReadDue> = readings.iter().map(|rows| &rows[k]).collect();
            combine_readings(&mut pairs[i].1, &row, days);
        }
    }
    Ok(())
}

/// One employee's rows whose own deadline can outlast that of a later payday, or of a
/// second receipt for it, and those later paydays, in payday order.
fn linked_rows(pairs: &[(ContribLine, Deadline)], mut items: Vec<usize>) -> Vec<usize> {
    items.sort_by_key(|&i| (pairs[i].0.qe_day, pairs[i].0.row));
    let own = |i: usize| {
        let (line, dl) = &pairs[i];
        // Item 1 extends only the first receipt, so item 4 can extend a second one
        // inside the row's own deadline.
        let earliest = if line.first_to_fund && !line.events.is_empty() {
            Some(line.qe_day)
        } else {
            dl.earliest_due()
        };
        (earliest, dl.latest_due())
    };
    let mut linked = vec![false; items.len()];
    let mut before = None;
    for (k, &i) in items.iter().enumerate() {
        let (earliest, latest) = own(i);
        linked[k] = before > earliest;
        before = before.max(latest);
    }
    let mut after = Some(py::MAX_DATE);
    for (k, &i) in items.iter().enumerate().rev() {
        let (earliest, latest) = own(i);
        linked[k] |= latest > after;
        after = after.min(earliest);
    }
    let mut keep = linked.into_iter();
    items.retain(|_| keep.next() == Some(true));
    items
}

/// The unresolved weekdays that can move these rows' deadlines, or decide whether a
/// return on them is shown to be a rejection.
fn open_days(
    pairs: &[(ContribLine, Deadline)],
    linked: &[usize],
    cal: &BusinessCalendar,
) -> Vec<UnresolvedDay> {
    let mut days = BTreeMap::new();
    for &i in linked {
        let (line, dl) = &pairs[i];
        let mut windows = vec![(line.qe_day, dl.latest_due().unwrap_or(line.qe_day))];
        for event in &line.events {
            if let EventKind::Returned {
                receipt: Some(receipt),
                ..
            } = event.kind
            {
                windows.push((receipt, event.date));
            }
        }
        for (start, end) in windows {
            days.extend(
                cal.unresolved_in_range(start, end)
                    .into_iter()
                    .map(|u| (u.day, u)),
            );
        }
    }
    days.into_values().collect()
}

/// The linked rows' deadlines on each reading. Bit n of a reading's position says
/// that day n is a public holiday.
fn read_deadlines(
    pairs: &[(ContribLine, Deadline)],
    linked: &[usize],
    days: &[UnresolvedDay],
    cal: &BusinessCalendar,
    calendars: &mut BTreeMap<Vec<Date>, BusinessCalendar>,
    as_at: Date,
) -> Result<Vec<Vec<ReadDue>>> {
    let mut readings = Vec::with_capacity(1usize << days.len());
    for mask in 0..(1usize << days.len()) {
        let held: Vec<&UnresolvedDay> = days
            .iter()
            .enumerate()
            .filter(|(n, _)| (mask >> n) & 1 == 1)
            .map(|(_, u)| u)
            .collect();
        let reading = calendars
            .entry(held.iter().map(|u| u.day).collect())
            .or_insert_with(|| cal.settled(&held));
        let mut rows = Vec::with_capacity(linked.len());
        for &i in linked {
            let mut line = pairs[i].0.clone();
            line.return_not_shown = !returned::returns_not_shown(&line, reading)?.is_empty();
            let dl = compute_due(&line, reading)?;
            rows.push((line, dl));
        }
        apply_item4(&mut rows, Some(as_at))?;
        readings.push(
            rows.iter()
                .map(|(_, dl)| ReadDue {
                    due: dl.due.expect("a settled calendar gives 1 due date"),
                    possible_item4: dl.possible_item4_due,
                    item4_ceiling: dl.item4_ceiling,
                    pathway: dl.pathway.clone(),
                })
                .collect(),
        );
    }
    Ok(readings)
}

/// Leave a deadline unresolved where the readings disagree on it.
fn combine_readings(dl: &mut Deadline, readings: &[&ReadDue], days: &[UnresolvedDay]) {
    dl.possible_item4_due = readings.iter().filter_map(|r| r.possible_item4).max();
    dl.item4_ceiling = readings.iter().filter_map(|r| r.item4_ceiling).max();
    let mut dues: Vec<Date> = readings.iter().map(|r| r.due).collect();
    dues.sort();
    dues.dedup();
    if dues.len() == 1 {
        return;
    }
    let causal: Vec<UnresolvedDay> = days
        .iter()
        .enumerate()
        .filter(|(n, _)| (0..readings.len()).any(|m| readings[m].due != readings[m | (1 << n)].due))
        .map(|(_, u)| u.clone())
        .collect();
    if dl.possible_dues != dues || dl.unresolved_days != causal {
        dl.own_due = dl.own_due.or(dl.due);
        dl.unresolved_days.clear();
        set_item4_unresolved(dl, dues, &causal);
    }
    let pathway = &readings[0].pathway;
    if readings.iter().all(|r| r.pathway == *pathway) {
        dl.pathway.clone_from(pathway);
        return;
    }
    dl.pathway = LATEST_APPLICABLE.into();
    if readings.iter().any(|r| r.pathway == ITEM4_ALIGNED) {
        dl.caveats.push(
            "an earlier contribution extends this deadline (s 18C(2) item 4) on some readings \
             of the unresolved holiday(s) and not on others"
                .into(),
        );
    }
}

/// Attach calendar caveats to the final due date.
pub fn annotate_calendar_risk(pairs: &mut [(ContribLine, Deadline)], cal: &BusinessCalendar) {
    for (line, dl) in pairs.iter_mut() {
        let Some(due) = dl.latest_due() else { continue };
        if let Some(horizon) = cal.check_horizon(due) {
            dl.caveats.push(horizon);
        }
        let provisional = cal.provisional_hits(line.qe_day, due);
        if !provisional.is_empty() {
            dl.caveats.push(format!(
                "deadline window contains unconfirmed holiday dates that were not \
                 used to extend the deadline: {}. Confirm \
                 the date against an official whole-of-jurisdiction source and add it \
                 with --holidays-override if it applies",
                provisional.join("; ")
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decimal::Decimal;

    fn day(y: i64, m: i64, d: i64) -> Date {
        Date::new(y, m, d).unwrap()
    }

    fn dec(text: &str) -> Decimal {
        Decimal::parse(text).unwrap()
    }

    fn line() -> ContribLine {
        ContribLine {
            employee_id: "E1".into(),
            qe_day: day(2026, 7, 9),
            sg_amount: dec("600.00"),
            remitted: None,
            remitted_amount: None,
            received: Some(day(2026, 7, 15)),
            first_to_fund: false,
            out_of_cycle: false,
            next_standard_qe_day: None,
            db_interest: false,
            row: 2,
            duplicate_note: String::new(),
            matched_amount: None,
            join_caveats: Vec::new(),
            returned_by_fund: false,
            events: Vec::new(),
            return_not_shown: false,
            evidence: Default::default(),
        }
    }

    #[test]
    fn the_missing_flag_does_not_invent_an_absent_next_qe_day() {
        let mut deadline = Deadline::new(Some(day(2026, 7, 20)), USUAL_7BD);
        deadline.item2_due = Some(day(2026, 7, 30));
        let mut pairs = [(line(), deadline)];
        annotate_missing_flag(&mut pairs);
        assert!(pairs[0].1.caveats.is_empty());
    }

    #[test]
    fn the_receipt_amount_cap_is_an_upper_bound_not_evidence() {
        let blank = ContribLine {
            sg_amount: dec("540.00"),
            received: Some(day(2026, 8, 20)),
            ..line()
        };
        assert_eq!(receipt_amount_cap(&blank).to_sci_string(), "540.00");
        assert!(!receipt_amount_evidenced(&blank));

        let stated = ContribLine {
            matched_amount: Some(dec("540.00")),
            ..blank.clone()
        };
        assert!(receipt_amount_evidenced(&stated));

        let part = ContribLine {
            remitted: Some(day(2026, 8, 18)),
            remitted_amount: Some(dec("200.00")),
            ..blank
        };
        assert!(receipt_amount_evidenced(&part));
        assert_eq!(receipt_amount_cap(&part).to_sci_string(), "200.00");
    }

    #[test]
    fn the_prepayment_window_before_a_leap_day_falls_back_to_28_february() {
        // The window ends on 29 February 2028, which has no date a year earlier.
        assert_eq!(
            earliest_prepayment_day(day(2028, 3, 1)).unwrap(),
            day(2027, 3, 1)
        );
    }

    fn bundled_calendar() -> crate::calendar::BusinessCalendar {
        crate::calendar::load_calendar(None).unwrap()
    }

    /// ATO 'Payment deadlines for Payday Super', Example 1, second QE day:
    /// a 30 July 2026 payday is due 11 August 2026 (7 business days). The ATO
    /// notes both Example 1 periods 'include an additional day because the
    /// Picnic Day holiday in the Northern Territory is not counted as a
    /// business day'. Picnic Day, Monday 3 August 2026, applies to the whole
    /// of the NT (Public Holidays Act 1981 (NT)), so SGAA 1992 s 6(1) stops
    /// the clock on it.
    #[test]
    fn ato_example_1_a_30_july_2026_payday_is_due_11_august_2026() {
        let cal = bundled_calendar();
        assert_eq!(cal.is_business_day(day(2026, 8, 3)), Some(false));
        let payday = ContribLine {
            qe_day: day(2026, 7, 30),
            ..line()
        };
        let dl = compute_due(&payday, &cal).unwrap();
        assert_eq!(dl.due, Some(day(2026, 8, 11)));
        assert_eq!(dl.pathway, USUAL_7BD);
    }

    /// Example 1, first QE day: a first eligible contribution on 9 July 2026
    /// is due 7 August 2026 (20 business days, s 18C(2) item 1), again
    /// including the additional Picnic Day.
    #[test]
    fn ato_example_1_a_first_contribution_9_july_2026_is_due_7_august_2026() {
        let cal = bundled_calendar();
        let first = ContribLine {
            qe_day: day(2026, 7, 9),
            first_to_fund: true,
            ..line()
        };
        let dl = compute_due(&first, &cal).unwrap();
        assert_eq!(dl.due, Some(day(2026, 8, 7)));
        assert_eq!(dl.pathway, EXTENDED_20BD);
    }

    /// Control for the two cases above: with the NT Picnic Day entry removed
    /// through the same override path `--holidays-override` uses, 3 August
    /// 2026 is a business day and the same 7-business-day window from
    /// 30 July 2026 falls on 10 August 2026. The extra day in the bundled
    /// answer comes from the holiday, not the arithmetic.
    #[test]
    fn without_picnic_day_the_same_30_july_window_falls_on_10_august_2026() {
        let bundled = bundled_calendar();
        let doc = crate::raw::Raw::from_json(
            &crate::pyjson::loads("{\"remove\": [\"2026-08-03\"]}").unwrap(),
        );
        let mut holidays: Vec<crate::calendar::Holiday> = bundled.holidays().cloned().collect();
        let mut declared_until = None;
        crate::calendar::apply_override(&mut holidays, &mut declared_until, &doc, "test override")
            .unwrap();
        let cal = crate::calendar::BusinessCalendar::new(
            holidays,
            bundled.verified_from,
            bundled.verified_until,
            declared_until,
        );
        assert_eq!(cal.is_business_day(day(2026, 8, 3)), Some(true));
        let payday = ContribLine {
            qe_day: day(2026, 7, 30),
            ..line()
        };
        let dl = compute_due(&payday, &cal).unwrap();
        assert_eq!(dl.due, Some(day(2026, 8, 10)));
    }

    #[test]
    fn the_year_before_the_first_year_is_out_of_range() {
        let first = Date::new(1, 6, 1).unwrap();
        assert_eq!(
            twelve_months_before(first).unwrap_err().message(),
            "year 0 is out of range"
        );
    }

    #[test]
    fn skip_db_due_display_and_latest_applicable_pathway_words() {
        assert_eq!(Deadline::new(None, SKIP_DB).due_display(), "not applicable");
        assert_eq!(
            pathway_words(LATEST_APPLICABLE),
            "latest applicable s 18C(2)"
        );

        let cal = bundled_calendar();
        let payday = ContribLine {
            qe_day: day(2026, 12, 23),
            first_to_fund: true,
            out_of_cycle: true,
            next_standard_qe_day: Some(day(2027, 1, 15)),
            ..line()
        };
        let dl = compute_due(&payday, &cal).unwrap();
        assert_eq!(dl.due, None);
        assert_eq!(dl.pathway, LATEST_APPLICABLE);
        assert_eq!(dl.possible_dues, vec![day(2027, 1, 27), day(2027, 1, 28)]);
        assert!(
            dl.notes
                .iter()
                .any(|n| n.contains("both the out-of-cycle and first-contribution rules apply")),
            "{:?}",
            dl.notes
        );
    }

    #[test]
    fn rejects_more_than_16_unresolved_holidays_in_deadline_window() {
        let mut unresolved = Vec::new();
        let mut d = day(2026, 7, 2);
        while unresolved.len() < 17 {
            if d.weekday() < 5 {
                unresolved.push(UnresolvedDay {
                    day: d,
                    name: "Unresolved Weekday".into(),
                    jurisdictions: vec!["NSW".into()],
                    reason: "UNRESOLVED".into(),
                });
            }
            d = d.add_days(1).unwrap();
        }
        let cal = crate::calendar::BusinessCalendar::new(
            Vec::new(),
            day(2026, 7, 1),
            day(2027, 6, 30),
            None,
        )
        .with_unresolved(unresolved);
        let payday = ContribLine {
            qe_day: day(2026, 7, 1),
            first_to_fund: true,
            ..line()
        };
        let err = compute_due(&payday, &cal).unwrap_err();
        assert!(
            err.message().contains("too many unresolved holidays"),
            "{}",
            err.message()
        );
    }

    #[test]
    fn annotate_missing_flag_handles_unresolved_item2_comparisons() {
        let cal = bundled_calendar();
        let make_pair = |qe_day: Date, first_to_fund: bool, next: Date| {
            let l = ContribLine {
                qe_day,
                first_to_fund,
                next_standard_qe_day: Some(next),
                ..line()
            };
            let dl = compute_due(&l, &cal).unwrap();
            (l, dl)
        };
        let mut pairs = vec![
            make_pair(day(2026, 9, 21), false, day(2026, 10, 5)),
            make_pair(day(2026, 9, 21), true, day(2026, 9, 22)),
            make_pair(day(2026, 12, 23), true, day(2027, 1, 15)),
        ];
        annotate_missing_flag(&mut pairs);
        assert!(
            pairs[0]
                .1
                .caveats
                .iter()
                .any(|c| c.contains("becomes 2026-10-14")),
            "{:?}",
            pairs[0].1.caveats
        );
        assert!(
            pairs[1]
                .1
                .caveats
                .iter()
                .any(|c| c.contains("would not change it")),
            "{:?}",
            pairs[1].1.caveats
        );
        assert!(
            pairs[2].1.caveats.iter().any(|c| c.contains(
                "depending on unresolved holidays, setting out_of_cycle=yes yields 2027-01-27"
            )),
            "{:?}",
            pairs[2].1.caveats
        );
    }

    fn item4_row(id: &str, qe_day: Date, rec: Option<Date>, row: i64) -> ContribLine {
        ContribLine {
            employee_id: id.into(),
            qe_day,
            received: rec,
            matched_amount: rec.map(|_| dec("600.00")),
            row,
            ..line()
        }
    }

    fn run_item4(rows: Vec<ContribLine>) -> Vec<(ContribLine, Deadline)> {
        let cal = bundled_calendar();
        let mut pairs: Vec<(ContribLine, Deadline)> = rows
            .into_iter()
            .map(|l| {
                let dl = compute_due(&l, &cal).unwrap();
                (l, dl)
            })
            .collect();
        apply_item4(&mut pairs, None).unwrap();
        pairs
    }

    #[test]
    fn apply_item4_raises_and_merges_unresolved_windows() {
        let pairs = run_item4(vec![
            ContribLine {
                out_of_cycle: true,
                next_standard_qe_day: Some(day(2027, 1, 15)),
                ..item4_row("E1", day(2026, 12, 22), Some(day(2026, 12, 22)), 2)
            },
            ContribLine {
                first_to_fund: true,
                ..item4_row("E1", day(2026, 12, 23), None, 3)
            },
            ContribLine {
                first_to_fund: true,
                ..item4_row("E2", day(2026, 12, 18), Some(day(2026, 12, 18)), 4)
            },
            item4_row("E2", day(2026, 12, 23), None, 5),
            ContribLine {
                first_to_fund: true,
                ..item4_row("E3", day(2026, 12, 18), Some(day(2026, 12, 18)), 6)
            },
            ContribLine {
                first_to_fund: true,
                ..item4_row("E3", day(2026, 12, 21), None, 7)
            },
        ]);
        assert_eq!(pairs[1].1.pathway, ITEM4_ALIGNED);
        assert_eq!(pairs[1].1.status, STATUS_UNRESOLVED);
        assert_eq!(
            pairs[1].1.possible_dues,
            vec![day(2027, 1, 27), day(2027, 1, 28)]
        );
        assert_eq!(pairs[3].1.pathway, ITEM4_ALIGNED);
        assert_eq!(pairs[3].1.possible_dues, pairs[2].1.possible_dues);
        assert_eq!(pairs[5].1.pathway, ITEM4_ALIGNED);
        assert_eq!(pairs[5].1.possible_dues[0], day(2027, 1, 21));
        assert!(pairs[5].1.possible_dues.contains(&day(2027, 1, 25)));
    }

    #[test]
    fn apply_item4_expands_same_floor_and_keeps_longer_same_qe_day_ceiling() {
        let pairs = run_item4(vec![
            ContribLine {
                out_of_cycle: true,
                next_standard_qe_day: Some(day(2026, 10, 13)),
                ..item4_row("E4", day(2026, 9, 18), Some(day(2026, 9, 18)), 8)
            },
            ContribLine {
                first_to_fund: true,
                ..item4_row("E4", day(2026, 9, 22), Some(day(2026, 9, 22)), 9)
            },
            item4_row("E4", day(2026, 9, 23), None, 10),
            ContribLine {
                out_of_cycle: true,
                next_standard_qe_day: Some(day(2026, 10, 13)),
                ..item4_row("E5", day(2026, 9, 21), Some(day(2026, 9, 21)), 11)
            },
            item4_row("E5", day(2026, 9, 21), Some(day(2026, 9, 21)), 12),
            item4_row("E5", day(2026, 9, 22), None, 13),
        ]);
        assert_eq!(pairs[2].1.pathway, ITEM4_ALIGNED);
        assert_eq!(
            pairs[2].1.possible_dues,
            vec![day(2026, 10, 22), day(2026, 10, 23)]
        );
        assert!(
            pairs[2]
                .1
                .unresolved_days
                .iter()
                .any(|u| u.day == day(2026, 9, 28))
        );
        assert_eq!(pairs[5].1.pathway, ITEM4_ALIGNED);
        assert_eq!(pairs[5].1.due, Some(day(2026, 10, 22)));
    }

    #[test]
    fn apply_item4_preserves_wider_ceiling_when_later_line_has_higher_floor() {
        for swap in [false, true] {
            let mut row_a = ContribLine {
                first_to_fund: true,
                row: 1,
                ..item4_row("E6", day(2026, 12, 23), Some(day(2026, 12, 23)), 1)
            };
            let mut row_b = ContribLine {
                out_of_cycle: true,
                next_standard_qe_day: Some(day(2027, 1, 15)),
                row: 2,
                ..item4_row("E6", day(2026, 12, 23), Some(day(2026, 12, 23)), 2)
            };
            if swap {
                row_a.row = 2;
                row_b.row = 1;
            }
            let row_c = item4_row("E6", day(2027, 1, 4), None, 3);
            let input = if swap {
                vec![row_b, row_a, row_c]
            } else {
                vec![row_a, row_b, row_c]
            };
            let pairs = run_item4(input);
            assert_eq!(pairs[2].1.due, None, "swap={swap}");
            assert_eq!(pairs[2].1.status, STATUS_UNRESOLVED, "swap={swap}");
            assert_eq!(
                pairs[2].1.possible_dues,
                vec![day(2027, 1, 27), day(2027, 1, 28)],
                "swap={swap}"
            );
            assert!(
                pairs[2]
                    .1
                    .unresolved_days
                    .iter()
                    .any(|u| u.day == day(2026, 12, 24)),
                "swap={swap}"
            );
        }
    }
}
