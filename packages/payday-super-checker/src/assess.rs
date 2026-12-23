// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Payday-super assessment orchestration, verdicts and exposure figures.

use crate::calendar::BusinessCalendar;
use crate::csv_io::{cents, dmax, dmin, money, remitted_credit, zero};
use crate::deadlines::{
    ContribLine, Deadline, EventKind, ITEM4_ALIGNED, REGIME_START, SKIP_DB, USUAL_7BD,
    align_deadlines, annotate_calendar_risk, annotate_missing_flag, compute_due,
    earliest_prepayment_day, receipt_amount_cap, receipt_amount_evidenced,
};
use crate::decimal::Decimal;
use crate::py::Date;
use crate::rates::GicTable;
use crate::sgc::{Uplift, exposure_range, notional_earnings, uplift_scenarios};
use crate::{Failure, Result, evidence, returned};

pub const TRANSITION_END: Date = Date {
    year: 2026,
    month: 7,
    day: 28,
};

/// The last QE day PCG 2026/1 covers.
pub(crate) const FIRST_YEAR_END: Date = Date {
    year: 2027,
    month: 6,
    day: 30,
};

pub const ON_TIME: &str = "ON_TIME";
pub const LATE: &str = "LATE";
pub const AT_RISK: &str = "AT_RISK";
pub const UNPAID: &str = "UNPAID";
pub const UNKNOWN: &str = "UNKNOWN";
pub const SKIPPED: &str = "SKIPPED";
const NOT_YET_DUE: &str = "NOT_YET_DUE";

pub const VERDICTS: [&str; 6] = [ON_TIME, AT_RISK, LATE, UNPAID, UNKNOWN, SKIPPED];
pub const EXPOSED: [&str; 2] = [LATE, UNPAID];

pub const NO_RECEIPT_CAVEAT: &str = "no fund-receipt date supplied: the statutory test is receipt by the \
     fund (SGAA s 18C(1)), so a remittance date alone cannot show the \
     contribution was on time";

/// Australian financial year label for a date, for example 2026-27.
pub fn financial_year(d: Date) -> String {
    let start = if d.month >= 7 { d.year } else { d.year - 1 };
    let next = (start + 1).to_string();
    format!("{start}-{}", &next[2.min(next.len())..])
}

/// One assessed contribution line (Python's `Result`).
#[derive(Clone, Debug)]
pub struct Assessed {
    pub line: ContribLine,
    pub deadline: Deadline,
    pub verdict: String,
    pub days_late: Option<i64>,
    pub lateness_basis: String,
    pub base_shortfall: Option<Decimal>,
    pub final_shortfall: Option<Decimal>,
    pub offset_s18d: bool,
    pub nec: Option<Decimal>,
    pub sgc_low: Option<Decimal>,
    pub sgc_high: Option<Decimal>,
    pub uplift: Option<Uplift>,
    pub notes: Vec<String>,
    pub caveats: Vec<String>,
    pub horizon_verdicts: Option<(String, String)>,
    pub receipt_established: bool,
}

impl Assessed {
    pub fn is_exposed(&self) -> bool {
        EXPOSED.contains(&self.verdict.as_str())
    }
}

fn date_problem(line: &ContribLine) -> Option<String> {
    match (line.received, line.remitted) {
        (Some(received), Some(remitted)) if received < remitted => Some(format!(
            "row {}: fund receipt date {} is before the \
             remittance date {}, which cannot happen",
            line.row,
            received.isoformat(),
            remitted.isoformat()
        )),
        _ => None,
    }
}

fn received_credit(line: &ContribLine, received_as_at: Option<Date>) -> Result<Decimal> {
    if received_as_at.is_none() {
        return Ok(zero());
    }
    let owed = cents(Some(&line.sg_amount))?;
    dmin(&cents(Some(receipt_amount_cap(line)))?, &owed)
}

fn amount_problem(line: &ContribLine) -> Result<Option<String>> {
    let row = line.row;
    if line.sg_amount.lt(&zero())? {
        return Ok(Some(format!("row {row}: sg_amount cannot be negative")));
    }
    if let Some(r) = &line.remitted_amount {
        if r.lt(&zero())? || r.gt(&line.sg_amount)? {
            return Ok(Some(format!(
                "row {row}: remitted_amount must be between zero and sg_amount"
            )));
        }
        if line.remitted.is_none() {
            return Ok(Some(format!(
                "row {row}: remitted_amount requires remitted_date"
            )));
        }
    }
    if let Some(m) = &line.matched_amount {
        if m.lt(&zero())? || m.gt(&line.sg_amount)? {
            return Ok(Some(format!(
                "row {row}: matched_amount must be between zero and sg_amount"
            )));
        }
        if let Some(r) = &line.remitted_amount
            && r.gt(m)?
        {
            return Ok(Some(format!(
                "row {row}: remitted_amount cannot exceed matched_amount"
            )));
        }
        if m.lt(&line.sg_amount)? && line.remitted.is_some() && line.remitted_amount.is_none() {
            return Ok(Some(format!(
                "row {row}: matched_amount below sg_amount requires \
                 remitted_amount when remitted_date is present"
            )));
        }
    }
    Ok(None)
}

/// The fields two rows must share to be counted as one doubled row.
struct DuplicateKey {
    employee_id: String,
    qe_day: Date,
    sg_amount: Decimal,
    remitted: Option<Date>,
    effective_remitted_amount: Option<Decimal>,
    effective_matched_amount: Decimal,
    received: Option<Date>,
    flags: (bool, bool, Option<Date>, bool),
}

fn same_decimal(a: &Decimal, b: &Decimal) -> Result<bool> {
    Ok(a.equals(b)?)
}

impl DuplicateKey {
    fn same(&self, other: &DuplicateKey) -> Result<bool> {
        // A remitted amount is present exactly when there is a remittance
        // date, and this runs only once the dates are equal, so the two are
        // both present or both absent.
        let remitted = || match (
            &self.effective_remitted_amount,
            &other.effective_remitted_amount,
        ) {
            (Some(a), Some(b)) => same_decimal(a, b),
            _ => Ok(true),
        };
        let matched = (
            &self.effective_matched_amount,
            &other.effective_matched_amount,
        );
        Ok(self.employee_id == other.employee_id
            && self.qe_day == other.qe_day
            && same_decimal(&self.sg_amount, &other.sg_amount)?
            && self.remitted == other.remitted
            && remitted()?
            && same_decimal(matched.0, matched.1)?
            && self.received == other.received
            && self.flags == other.flags)
    }
}

/// The key fields compared exactly; amounts are compared as values within
/// a bucket, as Python's tuple equality compared Decimals.
type Bucket = (
    String,
    Date,
    Option<Date>,
    Option<Date>,
    (bool, bool, Option<Date>, bool),
);

#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
fn flag_duplicates(lines: &mut [ContribLine]) -> Result<()> {
    let mut groups: Vec<(DuplicateKey, Vec<usize>)> = Vec::new();
    let mut buckets: std::collections::HashMap<Bucket, Vec<usize>> =
        std::collections::HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        let key = DuplicateKey {
            employee_id: line.employee_id.clone(),
            qe_day: line.qe_day,
            sg_amount: line.sg_amount.clone(),
            remitted: line.remitted,
            effective_remitted_amount: match line.remitted {
                Some(r) => Some(remitted_credit(line, Some(r))?),
                None => None,
            },
            effective_matched_amount: cents(Some(receipt_amount_cap(line)))?,
            received: line.received,
            flags: (
                line.first_to_fund,
                line.out_of_cycle,
                line.next_standard_qe_day,
                line.db_interest,
            ),
        };
        let bucket = buckets
            .entry((
                key.employee_id.clone(),
                key.qe_day,
                key.remitted,
                key.received,
                key.flags,
            ))
            .or_default();
        let mut found = None;
        for &g in bucket.iter() {
            if groups[g].0.same(&key)? {
                found = Some(g);
                break;
            }
        }
        match found {
            Some(g) => groups[g].1.push(i),
            None => {
                bucket.push(groups.len());
                groups.push((key, vec![i]));
            }
        }
    }
    for (_, members) in groups {
        if members.len() > 1 {
            let rows: Vec<String> = members.iter().map(|&i| lines[i].row.to_string()).collect();
            let note = format!(
                "rows {} are identical, so this payday is counted \
                 {} times. Check the export was not doubled",
                rows.join(", "),
                members.len()
            );
            for &i in &members {
                lines[i].duplicate_note = note.clone();
            }
        }
    }
    Ok(())
}

/// The options an assessment runs under.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Options {
    pub assessment_date: Option<Date>,
    pub transition_allocation_confirmed: bool,
    pub allow_stale_gic: bool,
}

fn rows_listed(lines: &[&ContribLine]) -> String {
    let rows: Vec<String> = lines.iter().take(10).map(|l| l.row.to_string()).collect();
    let more = if lines.len() > 10 {
        format!(" and {} more", lines.len() - 10)
    } else {
        String::new()
    };
    format!("{}{more}", rows.join(", "))
}

/// Every amount and date problem in the lines, refused together.
pub fn check_inputs(lines: &[ContribLine]) -> Result<()> {
    let mut problems = Vec::new();
    for line in lines {
        if let Some(p) = amount_problem(line)? {
            problems.push(p);
        }
        if let Some(p) = date_problem(line) {
            problems.push(p);
        }
        problems.extend(returned::event_problems(line)?);
        problems.extend(evidence::problems(line));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Failure::Value(problems.join("; ")))
    }
}

/// Assess each contribution line.
#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
pub fn assess(
    mut lines: Vec<ContribLine>,
    cal: &BusinessCalendar,
    gic: &GicTable,
    as_at: Date,
    options: Options,
) -> Result<Vec<Assessed>> {
    check_inputs(&lines)?;
    flag_duplicates(&mut lines)?;
    for line in &mut lines {
        line.return_not_shown = !returned::returns_not_shown(line, cal)?.is_empty();
    }

    let pre_regime: Vec<&ContribLine> = lines.iter().filter(|l| l.qe_day < REGIME_START).collect();
    if !pre_regime.is_empty() {
        let earliest = pre_regime
            .iter()
            .map(|l| l.qe_day)
            .min()
            .expect("not empty");
        return Err(Failure::Value(format!(
            "{} row(s) have a QE day before 1 Jul 2026 (rows {}; earliest {}): the old \
             quarterly SG law applies to them and this tool covers payday super only. \
             Remove them and run again.",
            pre_regime.len(),
            rows_listed(&pre_regime),
            earliest.isoformat()
        )));
    }

    let mut transition = vec![false; lines.len()];
    let mut transition_rows: Vec<&ContribLine> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let contribution_date = line.received.or(line.remitted);
        let event_in_transition = line.events.iter().any(|e| e.date <= TRANSITION_END);
        if !line.db_interest
            && line.sg_amount.gt(&zero())?
            && (event_in_transition
                || (receipt_amount_cap(line).gt(&zero())?
                    && contribution_date.is_some_and(|d| d <= TRANSITION_END)))
        {
            transition[i] = true;
            transition_rows.push(line);
        }
    }
    if !transition_rows.is_empty() && !options.transition_allocation_confirmed {
        return Err(Failure::Value(format!(
            "{} row(s) use a contribution dated no later than \
             28 Jul 2026 (rows {}). LCR 2026/1 requires pre-1 July \
             amounts to be unused excess and 1-28 July amounts to reduce any \
             employee June-quarter shortfall first. This file cannot calculate \
             those old-regime balances. Reconcile them for every affected employee, \
             then rerun with --confirm-transition-allocation; no payroll payment, \
             lodgment or accounting decision is made by this tool",
            transition_rows.len(),
            rows_listed(&transition_rows)
        )));
    }

    let mut pairs = Vec::with_capacity(lines.len());
    for line in lines {
        let dl = compute_due(&line, cal)?;
        pairs.push((line, dl));
    }
    align_deadlines(&mut pairs, cal, as_at)?;
    annotate_missing_flag(&mut pairs);
    annotate_calendar_risk(&mut pairs, cal);

    let mut results = Vec::with_capacity(pairs.len());
    for (i, (line, dl)) in pairs.into_iter().enumerate() {
        let mut result = assess_line(line, dl, cal, gic, as_at, options, transition[i])?;
        evidence::annotate(&mut result);
        results.push(result);
    }
    Ok(results)
}

struct Facts {
    settled: Option<Date>,
    remitted: Option<Date>,
    credit: Decimal,
    operational_unremitted: Decimal,
    fully_remitted: bool,
    receipt_credit: Decimal,
    receipt_covers_all: bool,
    past_horizon: bool,
    horizon_unknown: String,
    horizon_figures: String,
    possible_item4_due: Option<Date>,
    item4_uncertain: bool,
    item4_unknown: String,
    item4_partial_unknown: String,
    horizon_partial_unknown: String,
    receipt_amount_unevidenced: bool,
    /// The late credit an event trail counted, which replaces the single
    /// receipt's s 18D test.
    event_late_credit: Option<Decimal>,
    /// The trail keeps more than one receipt, so item 1 would extend only the first.
    several_receipts: bool,
}

fn horizon_unknown_text() -> String {
    "the date recorded here is after that deadline, and a holiday the \
     calendar does not hold could move the deadline past it, so the line is \
     left unassessed rather than called late. Supply the missing holidays \
     with --holidays-override and set its \"verified_until\" to the last date \
     you entered them for, or extend data/business_days.json, \
     to assess it"
        .to_string()
}

fn horizon_figures_text(due: Date, cal: &BusinessCalendar) -> String {
    format!(
        "the deadline {} runs past the calendar's coverage \
         ({}) and can only move later, so days late \
         is left blank and the notional earnings and SG charge figures on this \
         line are a maximum, not a settled amount",
        due.isoformat(),
        cal.coverage_until.isoformat()
    )
}

fn item4_unknown_text(possible: Date) -> String {
    format!(
        "an earlier positive row could extend this deadline to \
         {} under s 18C(2) item 4, but the \
         file does not evidence an eligible contribution received by the fund, \
         applied to that earlier QE day and on time. The deadline shown is the \
         latest one proved by the supplied facts; reconcile the fund receipt and \
         statutory allocation before deciding between the candidate verdicts",
        possible.isoformat()
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
fn assessment_facts(result: &mut Assessed, cal: &BusinessCalendar, as_at: Date) -> Result<Facts> {
    let line = result.line.clone();
    let due_min = result
        .deadline
        .earliest_due()
        .expect("assessed lines have a deadline");
    let due_max = result
        .deadline
        .latest_due()
        .expect("assessed lines have a deadline");
    let settled = line.received.filter(|r| *r <= as_at);
    let remitted = line.remitted.filter(|r| *r <= as_at);
    result.receipt_established = settled.is_some();
    if let Some(received) = line.received
        && received > as_at
    {
        result.caveats.push(format!(
            "fund receipt date {} is after the as-at date \
             {}: it is ignored for this as-at report",
            received.isoformat(),
            as_at.isoformat()
        ));
    }
    if let Some(r) = line.remitted
        && r > as_at
    {
        result.caveats.push(format!(
            "remittance date {} is after the as-at date \
             {}: it is ignored for this as-at report",
            r.isoformat(),
            as_at.isoformat()
        ));
    }
    if settled.is_none() && remitted.is_some() {
        if let Some(received) = line.received {
            result.caveats.push(format!(
                "the only fund-receipt date on record \
                 ({}) is after the as-at date, so as at \
                 {} the statutory test of receipt by the fund \
                 (SGAA s 18C(1)) is not met and a remittance date alone cannot \
                 show the contribution was on time",
                received.isoformat(),
                as_at.isoformat()
            ));
        } else {
            result.caveats.push(NO_RECEIPT_CAVEAT.into());
        }
    }
    let credit = remitted_credit(&line, remitted)?;
    // `remitted_credit` never exceeds the cents of `sg_amount`, so this is never negative.
    let operational_unremitted = cents(Some(&line.sg_amount))?.sub(&credit)?;
    let fully_remitted = operational_unremitted.is_zero();
    let receipt_credit = received_credit(&line, settled)?;
    let receipt_amount_unevidenced =
        settled.is_some() && !receipt_amount_evidenced(&line) && line.sg_amount.gt(&zero())?;
    let receipt_covers_all =
        !receipt_credit.lt(&cents(Some(&line.sg_amount))?)? && !receipt_amount_unevidenced;
    if receipt_amount_unevidenced {
        result.caveats.push(format!(
            "the fund receipt dated {} carries no amount: neither \
             matched_amount nor remitted_amount is on this row, so how much the fund \
             received against the ${} SG amount is unknown. A \
             receipt date alone is not evidence of a full receipt, so the line is not \
             read as ON_TIME. Supply matched_amount (the amount the fund received for \
             this payday) from the fund or clearing-house confirmation and rerun",
            settled
                .expect("unevidenced receipts are settled")
                .isoformat(),
            money(Some(&line.sg_amount))?
        ));
    }
    if credit.gt(&zero())? && operational_unremitted.gt(&zero())? {
        result.notes.push(format!(
            "part-paid: ${} of ${} is evidenced \
             as remitted, leaving ${} unremitted. \
             Remittance does not establish statutory credit until the fund receipt \
             and its timing are evidenced",
            money(Some(&credit))?,
            money(Some(&line.sg_amount))?,
            money(Some(&operational_unremitted))?
        ));
    }
    let past_horizon = due_max > cal.coverage_until;
    let horizon_unknown = horizon_unknown_text();
    let horizon_figures = horizon_figures_text(due_min, cal);
    let possible_item4_due = result.deadline.possible_item4_due;
    let item4_uncertain = possible_item4_due.is_some_and(|p| p > due_max);
    let item4_unknown = match possible_item4_due {
        Some(p) if item4_uncertain => item4_unknown_text(p),
        _ => String::new(),
    };
    Ok(Facts {
        settled,
        remitted,
        credit,
        operational_unremitted,
        fully_remitted,
        receipt_credit,
        receipt_covers_all,
        past_horizon,
        horizon_unknown,
        horizon_figures,
        possible_item4_due,
        item4_uncertain,
        item4_unknown,
        item4_partial_unknown:
            "because the evidenced fund receipt covers only part of the SG amount, \
            the unresolved item 4 deadline also leaves UNPAID possible: that is \
            the outcome if the actual deadline falls on or after the receipt date \
            but on or before the as-at date"
                .into(),
        horizon_partial_unknown:
            "because the evidenced fund receipt covers only part of the SG amount, \
            a missing holiday also leaves UNPAID possible: that is the outcome if \
            the actual deadline falls on or after the receipt date but on or before \
            the as-at date"
                .into(),
        receipt_amount_unevidenced,
        event_late_credit: None,
        several_receipts: false,
    })
}

fn receipt_could_be_timely(
    line: &ContribLine,
    due: Date,
    settled: Date,
    facts: &Facts,
) -> Result<bool> {
    if settled < line.qe_day {
        return Ok(settled >= earliest_prepayment_day(line.qe_day)?);
    }
    if settled <= due || facts.past_horizon {
        return Ok(true);
    }
    Ok(facts.item4_uncertain && facts.possible_item4_due.is_some_and(|p| settled <= p))
}

fn verdicts(worse: &str, better: &str) -> Option<(String, String)> {
    Some((worse.to_string(), better.to_string()))
}

/// Whether a possible item 4 deadline has not yet passed.
fn item4_open(facts: &Facts, as_at: Date) -> bool {
    facts.item4_uncertain && facts.possible_item4_due.is_some_and(|p| as_at <= p)
}

/// The best outcome of a receipt that an unresolved holiday can make late, saying
/// so where only an unproved earlier contribution leaves the payday not yet due.
fn better_outcome(
    result: &mut Assessed,
    as_at: Date,
    facts: &Facts,
    can_be_timely: bool,
) -> &'static str {
    if !can_be_timely {
        return LATE;
    }
    if facts.receipt_covers_all {
        return ON_TIME;
    }
    if result.deadline.latest_due() >= Some(as_at) {
        return NOT_YET_DUE;
    }
    if item4_open(facts, as_at) {
        result.caveats.push(facts.item4_unknown.clone());
        return NOT_YET_DUE;
    }
    UNPAID
}

/// (on-time receipt credit, stale pre-payment, finished).
#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
fn assess_received(
    result: &mut Assessed,
    as_at: Date,
    facts: &Facts,
) -> Result<(Decimal, bool, bool)> {
    let line = result.line.clone();
    let due_min = result
        .deadline
        .earliest_due()
        .expect("assessed lines have a deadline");
    let due_max = result
        .deadline
        .latest_due()
        .expect("assessed lines have a deadline");
    let due_unresolved = result.deadline.is_unresolved();
    let settled = facts.settled.expect("a settled receipt");
    let mut stale_prepayment = false;
    let mut on_time = zero();
    if facts.receipt_amount_unevidenced {
        if receipt_could_be_timely(&line, due_max, settled, facts)? {
            result.verdict = UNKNOWN.into();
            let worse = if settled > due_min {
                LATE
            } else if due_min < as_at {
                UNPAID
            } else {
                NOT_YET_DUE
            };
            result.horizon_verdicts = verdicts(worse, ON_TIME);
            if settled > due_min {
                if facts.item4_uncertain {
                    result.caveats.push(facts.item4_unknown.clone());
                }
                if facts.past_horizon {
                    result.caveats.push(facts.horizon_unknown.clone());
                }
                result.caveats.push(
                    "because the receipt amount is not evidenced, UNPAID is also \
                     possible: that is the outcome if the receipt covered only part \
                     of the SG amount and the actual deadline falls on or after the \
                     receipt date but on or before the as-at date"
                        .into(),
                );
            }
            return Ok((on_time, stale_prepayment, true));
        }
        if due_unresolved {
            result.verdict = UNKNOWN.into();
            result.horizon_verdicts = verdicts(LATE, LATE);
            return Ok((on_time, stale_prepayment, true));
        }
    }
    if settled < line.qe_day {
        let earliest = earliest_prepayment_day(line.qe_day)?;
        if settled >= earliest {
            on_time = facts.receipt_credit.clone();
            result.notes.push(format!(
                "${} received before the QE day: counted \
                 as an on-time pre-payment under s 18C(1)(c)(ii)",
                money(Some(&facts.receipt_credit))?
            ));
            if facts.receipt_covers_all {
                result.verdict = ON_TIME.into();
            } else if due_min >= as_at {
                result.caveats.push(
                    "the eligible pre-payment covers only part of the SG amount, \
                     but the deadline has not passed, so there is nothing to \
                     assess yet"
                        .into(),
                );
                return Ok((on_time, stale_prepayment, true));
            } else if facts.past_horizon
                || item4_open(facts, as_at)
                || (due_unresolved && due_max >= as_at)
            {
                result.verdict = UNKNOWN.into();
                result.horizon_verdicts = verdicts(UNPAID, NOT_YET_DUE);
                if facts.past_horizon {
                    result.caveats.push(
                        "the eligible pre-payment covers only part of the SG \
                         amount, but the deadline runs past the calendar's \
                         coverage and may not have passed. No exposure is \
                         calculated until the missing holiday facts are supplied"
                            .into(),
                    );
                }
                if facts.item4_uncertain {
                    result.caveats.push(facts.item4_unknown.clone());
                }
                return Ok((on_time, stale_prepayment, true));
            } else if due_unresolved {
                result.verdict = UNKNOWN.into();
                result.horizon_verdicts = verdicts(UNPAID, UNPAID);
                return Ok((on_time, stale_prepayment, true));
            } else {
                result.verdict = UNPAID.into();
            }
        } else {
            stale_prepayment = true;
            result.caveats.push(format!(
                "received {}, before the 12-month pre-payment \
                 window in s 18C(1)(c)(ii), so it cannot be applied to this payday. \
                 The payday is treated as unfunded",
                settled.isoformat()
            ));
            if due_min >= as_at {
                result.caveats.push(
                    "the deadline has not passed, so there is nothing to assess \
                     on this payday yet"
                        .into(),
                );
                return Ok((on_time, stale_prepayment, true));
            }
            if facts.past_horizon
                || item4_open(facts, as_at)
                || (due_unresolved && due_max >= as_at)
            {
                result.verdict = UNKNOWN.into();
                result.horizon_verdicts = verdicts(LATE, NOT_YET_DUE);
                if facts.past_horizon {
                    result.caveats.push(
                        "the payday is unfunded, but the deadline runs past the \
                         calendar's coverage and may not have passed. No exposure \
                         is calculated until the missing whole-of-jurisdiction \
                         holiday facts are supplied"
                            .into(),
                    );
                }
                if facts.item4_uncertain {
                    result.caveats.push(facts.item4_unknown.clone());
                }
                return Ok((on_time, stale_prepayment, true));
            }
            if due_unresolved {
                result.verdict = UNKNOWN.into();
                result.horizon_verdicts = verdicts(LATE, LATE);
                return Ok((on_time, stale_prepayment, true));
            }
            result.verdict = LATE.into();
        }
    } else if facts.item4_uncertain
        && let Some(possible) = facts.possible_item4_due
        && due_max < settled
        && settled <= possible
    {
        result.verdict = UNKNOWN.into();
        let partial_better = if as_at <= possible {
            NOT_YET_DUE
        } else {
            UNPAID
        };
        result.horizon_verdicts = verdicts(
            LATE,
            if facts.receipt_covers_all {
                ON_TIME
            } else {
                partial_better
            },
        );
        result.caveats.push(facts.item4_unknown.clone());
        if !facts.receipt_covers_all {
            if partial_better == NOT_YET_DUE {
                result.caveats.push(facts.item4_partial_unknown.clone());
            } else {
                result.caveats.push(
                    "the possible item 4 deadline has now passed. Because \
                     the evidenced fund receipt covers only part of the SG \
                     amount, the later-deadline outcome is UNPAID rather than \
                     NOT_YET_DUE"
                        .into(),
                );
            }
        }
        return Ok((on_time, stale_prepayment, true));
    } else if facts.past_horizon && settled > due_min {
        result.verdict = UNKNOWN.into();
        result.horizon_verdicts = verdicts(
            LATE,
            if facts.receipt_covers_all {
                ON_TIME
            } else {
                NOT_YET_DUE
            },
        );
        result.caveats.push(facts.horizon_unknown.clone());
        if !facts.receipt_covers_all {
            result.caveats.push(facts.horizon_partial_unknown.clone());
        }
        return Ok((on_time, stale_prepayment, true));
    } else if due_unresolved && settled > due_min {
        result.verdict = UNKNOWN.into();
        let better = better_outcome(result, as_at, facts, settled <= due_max);
        result.horizon_verdicts = verdicts(LATE, better);
        return Ok((on_time, stale_prepayment, true));
    } else if settled <= due_min {
        on_time = facts.receipt_credit.clone();
        if facts.receipt_covers_all {
            result.verdict = ON_TIME.into();
        } else if facts.past_horizon
            || item4_open(facts, as_at)
            || (due_unresolved && due_min < as_at && due_max >= as_at)
        {
            result.verdict = UNKNOWN.into();
            result.horizon_verdicts = verdicts(UNPAID, NOT_YET_DUE);
            if facts.past_horizon {
                result.caveats.push(
                    "the fund receipt covers only part of the SG amount, but \
                     the deadline runs past the calendar's coverage and may \
                     not have passed. No exposure is calculated until the \
                     missing holiday facts are supplied"
                        .into(),
                );
            }
            if facts.item4_uncertain {
                result.caveats.push(facts.item4_unknown.clone());
            }
            return Ok((on_time, stale_prepayment, true));
        } else if due_unresolved && due_max < as_at {
            result.verdict = UNKNOWN.into();
            result.horizon_verdicts = verdicts(UNPAID, UNPAID);
            return Ok((on_time, stale_prepayment, true));
        } else if !due_unresolved && due_max < as_at {
            result.verdict = UNPAID.into();
        } else {
            result.caveats.push(
                "the fund receipt covers only part of the SG amount, but the \
                 deadline has not passed, so there is nothing to assess yet"
                    .into(),
            );
            return Ok((on_time, stale_prepayment, true));
        }
    } else {
        result.verdict = LATE.into();
    }
    Ok((on_time, stale_prepayment, false))
}

/// The remittance or receipt dates the as-at filter discarded, in date order.
fn ignored_dates(line: &ContribLine, as_at: Date) -> Vec<Date> {
    let mut dates: Vec<Date> = [line.remitted, line.received]
        .into_iter()
        .flatten()
        .filter(|d| *d > as_at)
        .collect();
    dates.sort();
    dates
}

fn joined_dates(dates: &[Date]) -> String {
    dates
        .iter()
        .map(|d| d.isoformat())
        .collect::<Vec<_>>()
        .join(", ")
}

#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
fn assess_without_receipt(result: &mut Assessed, as_at: Date, facts: &Facts) -> Result<bool> {
    let line = result.line.clone();
    let due_min = result
        .deadline
        .earliest_due()
        .expect("assessed lines have a deadline");
    let due_max = result
        .deadline
        .latest_due()
        .expect("assessed lines have a deadline");
    let due_unresolved = result.deadline.is_unresolved();
    if let (Some(remitted), true) = (facts.remitted, facts.fully_remitted) {
        if facts.item4_uncertain
            && facts
                .possible_item4_due
                .is_some_and(|p| due_max < remitted && remitted <= p)
        {
            result.verdict = UNKNOWN.into();
            result.horizon_verdicts = verdicts(LATE, AT_RISK);
            result.caveats.push(facts.item4_unknown.clone());
            return Ok(true);
        }
        if facts.past_horizon && remitted > due_min {
            result.verdict = UNKNOWN.into();
            result.horizon_verdicts = verdicts(LATE, AT_RISK);
            result.caveats.push(facts.horizon_unknown.clone());
            return Ok(true);
        }
        if due_unresolved && remitted > due_min {
            result.verdict = UNKNOWN.into();
            result.horizon_verdicts =
                verdicts(LATE, if remitted <= due_max { AT_RISK } else { LATE });
            return Ok(true);
        }
        result.verdict = if remitted <= due_min { AT_RISK } else { LATE }.into();
    } else if due_min < as_at {
        if facts.past_horizon || item4_open(facts, as_at) || (due_unresolved && due_max >= as_at) {
            result.verdict = UNKNOWN.into();
            result.horizon_verdicts = verdicts(UNPAID, NOT_YET_DUE);
            if facts.past_horizon {
                result.caveats.push(format!(
                    "no fund receipt is established for this payday, but the \
                     deadline shown ({}) runs past the calendar's \
                     coverage and may not have passed. The row is left unassessed \
                     with no exposure until the missing whole-of-jurisdiction \
                     holiday facts are supplied",
                    due_min.isoformat()
                ));
            }
            if facts.item4_uncertain {
                result.caveats.push(facts.item4_unknown.clone());
            }
            return Ok(true);
        }
        let ignored = ignored_dates(&line, as_at);
        let none_recorded = if facts.credit.gt(&zero())? {
            format!(
                "${} is evidenced as remitted, leaving \
                 ${} unremitted, and no \
                 fund-receipt date is recorded \
                 for the remainder",
                money(Some(&facts.credit))?,
                money(Some(&facts.operational_unremitted))?
            )
        } else if ignored.is_empty() {
            "no remittance or fund-receipt date is recorded".into()
        } else {
            format!(
                "the only remittance or fund-receipt date on record ({}) is after the as-at \
                 date and is ignored here",
                joined_dates(&ignored)
            )
        };
        if due_unresolved {
            result.verdict = UNKNOWN.into();
            result.horizon_verdicts = verdicts(UNPAID, UNPAID);
            result.caveats.push(format!(
                "the possible deadlines ({}) have passed and {none_recorded}, \
                 but SG charge figures are withheld because the exact due date is \
                 unresolved",
                result.deadline.due_display()
            ));
            return Ok(true);
        }
        result.verdict = UNPAID.into();
        result.caveats.push(format!(
            "the deadline passed on {} and {none_recorded}. \
             Figures assume the contribution is \
             still unpaid; if your export has no date columns, supply them \
             before relying on this",
            due_min.isoformat()
        ));
    } else {
        let ignored = ignored_dates(&line, as_at);
        let head = if ignored.is_empty() {
            "no remittance or fund-receipt date supplied".to_string()
        } else {
            format!(
                "the only remittance or fund-receipt date on record ({}) is after the as-at \
                 date and is ignored here",
                joined_dates(&ignored)
            )
        };
        result.caveats.push(format!(
            "{head}, and the deadline has not passed: nothing to assess yet"
        ));
        return Ok(true);
    }
    Ok(false)
}

#[allow(clippy::too_many_arguments)]
#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
fn apply_exposure(
    result: &mut Assessed,
    cal: &BusinessCalendar,
    gic: &GicTable,
    as_at: Date,
    options: Options,
    facts: &Facts,
    on_time: &Decimal,
    stale_prepayment: bool,
) -> Result<()> {
    let line = result.line.clone();
    let due = result.deadline.due.expect("assessed lines have a deadline");
    let settled = facts.settled;
    let owed = cents(Some(&line.sg_amount))?;
    let base_shortfall = dmax(&owed.sub(on_time)?, &zero())?;
    let landed = settled.or(facts.remitted);

    if on_time.gt(&zero())? && base_shortfall.gt(&zero())? {
        result.notes.push(format!(
            "an eligible on-time fund receipt of \
             ${} reduces the base shortfall to \
             ${}; the remaining amount is unfunded",
            money(Some(on_time))?,
            money(Some(&base_shortfall))?
        ));
    }

    let mut offset_credit = zero();
    if let Some(counted) = &facts.event_late_credit {
        offset_credit = dmin(counted, &base_shortfall)?;
    } else if let Some(s) = settled
        && !stale_prepayment
        && s > due
        && options.assessment_date.is_none_or(|a| s < a)
    {
        if facts.receipt_amount_unevidenced {
            result.caveats.push(format!(
                "the late fund receipt dated {} carries no \
                 amount, so the s 18D reduction of the final shortfall is not \
                 applied: the final shortfall shown is the whole base shortfall \
                 and is a maximum until matched_amount is supplied",
                s.isoformat()
            ));
        } else {
            offset_credit = dmin(&facts.receipt_credit, &base_shortfall)?;
        }
    }
    let final_shortfall = dmax(&base_shortfall.sub(&offset_credit)?, &zero())?;
    let offset = offset_credit.gt(&zero())?;

    if offset {
        let s = settled.expect("an offset needs a receipt");
        let assumption = match options.assessment_date {
            Some(a) => format!("before the assessment on {}", a.isoformat()),
            None => "and no SG charge assessment had issued for this payday by then".into(),
        };
        if final_shortfall.is_zero() {
            result.notes.push(format!(
                "contribution received {} {assumption}: \
                 the final shortfall is nil under s 18D, leaving notional \
                 earnings and uplift",
                s.isoformat()
            ));
        } else {
            result.notes.push(format!(
                "contribution received {} {assumption}: \
                 s 18D reduces the final shortfall by \
                 ${} to ${}; it \
                 does not clear the remaining shortfall",
                s.isoformat(),
                money(Some(&offset_credit))?,
                money(Some(&final_shortfall))?
            ));
        }
    }

    let mut nec_end;
    let outstanding_to;
    match settled {
        Some(s) if !stale_prepayment && facts.receipt_covers_all => {
            outstanding_to = s;
            result.lateness_basis = "fund receipt".into();
            nec_end = if final_shortfall.is_zero() { s } else { as_at };
        }
        Some(_) if !stale_prepayment && facts.receipt_amount_unevidenced => {
            nec_end = as_at;
            outstanding_to = as_at;
            result.lateness_basis = "as-at date (fund receipt amount not evidenced)".into();
            result.notes.push(
                "the fund receipt carries no amount: notional earnings are estimated on \
                 the whole base shortfall to the as-at date and are a maximum. They \
                 would end at the receipt date if matched_amount showed it covered the \
                 whole liability"
                    .into(),
            );
        }
        Some(_) if !stale_prepayment => {
            nec_end = as_at;
            outstanding_to = as_at;
            result.lateness_basis = "as-at date (shortfall remains after part receipt)".into();
            result.notes.push(
                "the fund received only part of the liability: notional earnings \
                 continue on the base shortfall while the final shortfall remains \
                 greater than nil"
                    .into(),
            );
        }
        _ if landed.is_some() && !stale_prepayment => {
            nec_end = as_at;
            outstanding_to = as_at;
            result.lateness_basis = "as-at date (no fund receipt recorded)".into();
            result.notes.push(
                "treated as still unpaid at the as-at date: notional earnings keep \
                 accruing until the fund receives the contribution"
                    .into(),
            );
        }
        _ => {
            nec_end = as_at;
            outstanding_to = as_at;
            result.lateness_basis = "as-at date (nothing applied to this payday)".into();
        }
    }

    if let Some(a) = options.assessment_date
        && nec_end >= a
    {
        nec_end = a.add_days(-1)?;
        result.caveats.push(format!(
            "notional earnings stop {}, the day before the \
             assessment. Interest on the unpaid charge after that is general \
             interest charge, which this tool does not estimate",
            nec_end.isoformat()
        ));
    }

    result.days_late = if facts.past_horizon {
        None
    } else {
        Some(outstanding_to.days_since(due).max(0))
    };
    if facts.past_horizon {
        result.caveats.push(facts.horizon_figures.clone());
    }

    result.offset_s18d = offset;
    result.base_shortfall = Some(base_shortfall.clone());
    result.final_shortfall = Some(final_shortfall.clone());
    let nec = if nec_end > due {
        notional_earnings(&base_shortfall, due, nec_end, gic, options.allow_stale_gic)
    } else {
        Ok(zero())
    };
    match nec {
        Err(Failure::StaleGic(message)) => {
            result.caveats.push(format!(
                "notional earnings and the SG charge estimate are not assessed for this \
                 row: {message}"
            ));
        }
        Err(other) => return Err(other),
        Ok(nec) => {
            result.uplift = Some(uplift_scenarios(&final_shortfall, &nec)?);
            let (low, high) = exposure_range(&final_shortfall, &nec)?;
            result.sgc_low = Some(low);
            result.sgc_high = Some(high);
            result.nec = Some(nec);
        }
    }

    if result.deadline.pathway == USUAL_7BD
        && !facts.several_receipts
        && let Some(landed) = landed
        && !stale_prepayment
        && landed >= line.qe_day
    {
        let extended = cal.add_business_days_scenarios(line.qe_day, 20)?;
        let extended_max = *extended.possible.last().expect("at least one candidate");
        if landed <= extended_max {
            let unfunded = cents(Some(&line.sg_amount))?.sub(&facts.receipt_credit)?;
            let becomes = if settled.is_some() && facts.receipt_covers_all {
                "the line becomes on time".to_string()
            } else if settled.is_some() && facts.receipt_amount_unevidenced {
                "the line can become on time only once matched_amount \
                 evidences that the fund received the whole amount"
                    .to_string()
            } else if settled.is_none() && facts.fully_remitted {
                "the line stops being late, though it stays at risk until \
                 you supply a fund-receipt date"
                    .to_string()
            } else {
                format!(
                    "${} of ${} still has \
                     no evidenced fund receipt, so only the deadline moves",
                    money(Some(&unfunded))?,
                    money(Some(&line.sg_amount))?
                )
            };
            let due_hint = if extended.possible.len() == 1 {
                format!("due {}", extended_max.isoformat())
            } else {
                format!(
                    "due {} to {}, unresolved holiday window",
                    extended.possible[0].isoformat(),
                    extended_max.isoformat()
                )
            };
            result.caveats.push(format!(
                "this assumes the contribution is not the first to this fund. If \
                 it is the first after employment starts or recommences \
                 (including rehiring a worker under a new arrangement), or \
                 after a fund switch, set \
                 first_contribution_to_fund=yes and {becomes} \
                 ({due_hint})"
            ));
        }
    }

    if result.nec.is_some()
        && let Some(stale) = gic.staleness(nec_end)
    {
        result.caveats.push(stale);
    }
    Ok(())
}

/// The latest day a contribution other than the first eligible one can be on
/// time. Item 1 extends only the first (LCR 2026/2 paragraph 54); items 2 and 4
/// are not limited to it.
fn later_contribution_due(
    line: &ContribLine,
    deadline: &Deadline,
    cal: &BusinessCalendar,
) -> Result<(Date, Date)> {
    let due_min = deadline
        .earliest_due()
        .expect("assessed lines have a deadline");
    let due_max = deadline
        .latest_due()
        .expect("assessed lines have a deadline");
    if !line.first_to_fund {
        return Ok((due_min, due_max));
    }
    let paid = match (line.out_of_cycle, line.next_standard_qe_day) {
        (true, Some(next)) => next,
        _ => line.qe_day,
    };
    let outcomes = cal.add_business_days_scenarios(paid, 7)?;
    let own_min = outcomes.possible[0];
    let own_max = *outcomes.possible.last().expect("at least one candidate");
    let floor = deadline.item4_floor.unwrap_or(own_min);
    let ceiling = deadline.item4_ceiling.unwrap_or(own_max);
    let (own_min, own_max) = (own_min.max(floor), own_max.max(ceiling));
    Ok(if deadline.pathway == ITEM4_ALIGNED {
        (own_min.max(due_min), own_max.max(due_max))
    } else {
        (own_min, own_max)
    })
}

/// Assess a line that a fund returned money on, or that carries events.
///
/// A rejected amount is not a contribution (SIS reg 7.07G(4); LCR 2026/2
/// paragraphs 24 and 25) and the deadline does not move for a rejection (ATO,
/// 'Getting it right'). The line is decided only when the kept receipts cover
/// the SG amount, every return is shown to be a rejection and, where the line
/// has a return, the fund's allocation of each counted receipt is evidenced;
/// otherwise it is UNKNOWN, carries no exposure and is not LATE.
fn assess_events(
    result: &mut Assessed,
    cal: &BusinessCalendar,
    gic: &GicTable,
    as_at: Date,
    options: Options,
) -> Result<()> {
    let terms = event_terms(result, cal, as_at, options)?;

    let not_shown = returned::returns_not_shown(&terms.line, cal)?;
    push_trail_caveats(result, &terms.line, &not_shown)?;
    push_return_caveats(result, &terms, &not_shown);

    let tally = tally_receipts(result, &terms, &not_shown)?;

    if !tally.unallocated.is_empty() {
        result.caveats.push(format!(
            "this line has a return, and nothing shows the fund allocated all of the receipt \
             dated {} by the as-at date. A receipt does not show the money is able to be \
             allocated (SGAA s 18A(1)(a)(ii); LCR 2026/2 paragraph 20), and it may yet be \
             rejected. Supply an allocated event from the fund's records, with the date, the \
             amount and the receipt_date",
            tally.unallocated.join(", ")
        ));
    }

    if terms.doubtful || tally.remaining.gt(&zero())? {
        mark_unresolved(result, &terms, &tally)?;
        explain_unread_receipt(result, &terms);
        explain_short_amount(result, &terms, &tally)?;
        return Ok(());
    }

    decide_covered(result, cal, gic, &terms, &tally)
}

/// What stays fixed whilst one line's events are assessed.
struct EventTerms {
    line: ContribLine,
    as_at: Date,
    options: Options,
    due_min: Date,
    due_max: Date,
    due_label: String,
    due_unresolved: bool,
    later_min: Date,
    later_max: Date,
    earliest: Date,
    past_horizon: bool,
    possible: Option<Date>,
    doubtful: bool,
    owed: Decimal,
}

fn event_terms(
    result: &Assessed,
    cal: &BusinessCalendar,
    as_at: Date,
    options: Options,
) -> Result<EventTerms> {
    let line = result.line.clone();
    let due_min = result
        .deadline
        .earliest_due()
        .expect("assessed lines have a deadline");
    let due_max = result
        .deadline
        .latest_due()
        .expect("assessed lines have a deadline");
    let due_unresolved = result.deadline.is_unresolved();
    let (later_min, later_max) = later_contribution_due(&line, &result.deadline, cal)?;
    let earliest = earliest_prepayment_day(line.qe_day)?;
    let past_horizon = due_max > cal.coverage_until;
    let possible = result.deadline.possible_item4_due.filter(|p| *p > due_max);
    let doubtful = returned::cannot_reconcile(&line);
    let owed = cents(Some(&line.sg_amount))?;
    Ok(EventTerms {
        line,
        as_at,
        options,
        due_min,
        due_max,
        due_label: result.deadline.due_display(),
        due_unresolved,
        later_min,
        later_max,
        earliest,
        past_horizon,
        possible,
        doubtful,
        owed,
    })
}

/// The trail, then the allocations and returns the events leave in doubt.
fn push_trail_caveats(
    result: &mut Assessed,
    line: &ContribLine,
    not_shown: &[(Date, Date)],
) -> Result<()> {
    if !line.events.is_empty() {
        result.caveats.push(returned::trail(line)?);
    }
    for (receipt, allocated_on) in returned::repeated_allocations(line) {
        result.caveats.push(format!(
            "several allocated entries dated {} for the {} receipt were added together. Check \
             they are separate allocations and not duplicates of one row",
            allocated_on.isoformat(),
            receipt.isoformat()
        ));
    }
    for (receipt, returned_on) in not_shown {
        result.caveats.push(format!(
            "the return dated {} came more than 3 business days after the {} receipt, so it \
             is not shown to be a rejection or a refund under SIS reg 7.07G(3). Reg 7.07G(4) \
             covers such a refund and LCR 2026/2 paragraph 24 a rejected attempt; neither \
             settles a later refund of an amount the fund may have allocated. This checker \
             does not say the credit is gone or that it stands. Confirm with the fund what \
             the return was",
            returned_on.isoformat(),
            receipt.isoformat()
        ));
    }
    Ok(())
}

/// Returns dated after the as-at date, and notice given after the deadline.
fn push_return_caveats(result: &mut Assessed, terms: &EventTerms, not_shown: &[(Date, Date)]) {
    let line = &terms.line;
    let as_at = terms.as_at;
    for event in &line.events {
        let EventKind::Returned { receipt, notified } = event.kind else {
            continue;
        };
        let shown = receipt.is_none_or(|day| !not_shown.contains(&(day, event.date)));
        if event.date > as_at && shown {
            result.caveats.push(format!(
                "the return dated {} is after the as-at date {}, but a returned amount \
                 is not a contribution once it is rejected, so it is not counted here",
                event.date.isoformat(),
                as_at.isoformat()
            ));
        }
        if let Some(told) = notified.filter(|n| *n > terms.due_min) {
            let posture = if line.qe_day <= FIRST_YEAR_END {
                " For this first-year QE day, correcting the error as soon as reasonably \
                 practicable can lower the ATO's compliance risk rating (PCG 2026/1 \
                 paragraphs 17, 26 and 27); that does not change the shortfall"
            } else {
                ""
            };
            result.caveats.push(format!(
                "the employer was told of a return on {}, after the deadline {}. Late \
                 notice does not move the deadline: s 18C has no notice exception and the \
                 ATO says the timeframe does not change.{posture}",
                told.isoformat(),
                terms.due_label
            ));
        }
    }
}

/// What the line's receipts add up to, built in date order.
struct ReceiptTally {
    remaining: Decimal,
    on_time: Decimal,
    late_counted: Decimal,
    any_late: bool,
    undecided: bool,
    first: bool,
    last_credit: Option<Date>,
    last_counted: Option<Date>,
    kept_receipts: u32,
    unsettled_on_time: bool,
    unallocated: Vec<String>,
    allocated_at_assessment: Vec<String>,
}

impl ReceiptTally {
    fn new(owed: Decimal) -> Self {
        Self {
            remaining: owed,
            on_time: zero(),
            late_counted: zero(),
            any_late: false,
            undecided: false,
            first: true,
            last_credit: None,
            last_counted: None,
            kept_receipts: 0,
            unsettled_on_time: false,
            unallocated: Vec::new(),
            allocated_at_assessment: Vec::new(),
        }
    }
}

fn tally_receipts(
    result: &mut Assessed,
    terms: &EventTerms,
    not_shown: &[(Date, Date)],
) -> Result<ReceiptTally> {
    let line = &terms.line;
    let as_at = terms.as_at;
    let mut tally = ReceiptTally::new(terms.owed.clone());
    let needs_allocation = returned::has_return_event(line);
    for r in returned::receipts(line)? {
        if not_shown.iter().any(|(day, _)| *day == r.date)
            && r.date <= as_at
            && (terms.past_horizon || r.date <= terms.possible.unwrap_or(terms.due_max))
        {
            tally.unsettled_on_time = true;
        }
        let eligible = r.eligible()?;
        if !eligible.gt(&zero())? {
            continue;
        }
        if receipt_out_of_reach(result, terms, &r) {
            continue;
        }
        let (window_min, window_max) = if tally.first {
            (terms.due_min, terms.due_max)
        } else {
            (terms.later_min, terms.later_max)
        };
        tally.first = false;
        tally.kept_receipts += 1;
        let credit = dmin(&eligible, &tally.remaining)?;
        tally.remaining = tally.remaining.sub(&credit)?;
        tally.last_credit = Some(r.date);
        if needs_allocation {
            weigh_allocation(result, terms, &mut tally, &r, &credit, window_min)?;
        }
        match place_receipt(result, terms, &mut tally, &r, (window_min, window_max)) {
            Placed::OnTime => tally.on_time = tally.on_time.add(&credit)?,
            Placed::Undecided => {}
            Placed::Late => count_late_receipt(terms, &mut tally, &r, &credit, needs_allocation)?,
        }
    }
    Ok(tally)
}

/// Whether a receipt falls outside the dates it can count for, saying why.
fn receipt_out_of_reach(result: &mut Assessed, terms: &EventTerms, r: &returned::Receipt) -> bool {
    let as_at = terms.as_at;
    if r.date > as_at {
        result.caveats.push(format!(
            "the receipt dated {} is after the as-at date {}: it is ignored for this \
             as-at report",
            r.date.isoformat(),
            as_at.isoformat()
        ));
        return true;
    }
    if r.date < terms.earliest {
        result.caveats.push(format!(
            "received {}, before the 12-month pre-payment window in \
             s 18C(1)(c)(ii), so it cannot be applied to this payday",
            r.date.isoformat()
        ));
        return true;
    }
    false
}

/// What the fund's allocation records say about one kept receipt.
fn weigh_allocation(
    result: &mut Assessed,
    terms: &EventTerms,
    tally: &mut ReceiptTally,
    r: &returned::Receipt,
    credit: &Decimal,
    window: Date,
) -> Result<()> {
    let line = &terms.line;
    let as_at = terms.as_at;
    if credit.gt(&returned::allocated(line, r.date, as_at)?)? {
        tally.unallocated.push(r.date.isoformat());
    } else if r.date <= window
        && credit.gt(&returned::allocated(line, r.date, window.min(as_at))?)?
    {
        tally.undecided = true;
        result.caveats.push(format!(
            "the receipt dated {} is allocated only after {}. A contribution can be \
             able to be allocated before it is allocated (LCR 2026/2 paragraphs 22 and \
             23) or some time after receipt (paragraph 20), so this does not show it \
             was on time. Confirm with the fund when it was able to be allocated",
            r.date.isoformat(),
            window.isoformat()
        ));
    } else if r.date > window && credit.gt(&returned::allocated(line, r.date, r.date)?)? {
        result.caveats.push(format!(
            "lateness for the receipt dated {} is measured to the receipt. It was \
             allocated later, and it may have become able to be allocated after receipt \
             (LCR 2026/2 paragraph 20), which would add days",
            r.date.isoformat()
        ));
    }
    Ok(())
}

enum Placed {
    OnTime,
    Undecided,
    Late,
}

/// Whether one kept receipt is on time, undecided (saying why) or late.
fn place_receipt(
    result: &mut Assessed,
    terms: &EventTerms,
    tally: &mut ReceiptTally,
    r: &returned::Receipt,
    window: (Date, Date),
) -> Placed {
    let (window_min, window_max) = window;
    let possible = terms.possible;
    let past_horizon = terms.past_horizon;
    if r.date <= window_min {
        return Placed::OnTime;
    }
    if r.date <= terms.due_min {
        tally.undecided = true;
        result.caveats.push(format!(
            "the receipt dated {} is not the first eligible contribution, because the \
             fund kept an earlier amount. LCR 2026/2 paragraph 54 gives only the first \
             the 20 business days, so this one was on time only to {}. The s 6(1) late \
             period starts only after {}, so whether it counts as a late contribution \
             is not established here. No exposure is calculated",
            r.date.isoformat(),
            if terms.later_min == terms.later_max {
                terms.later_min.isoformat()
            } else {
                format!(
                    "{} to {}",
                    terms.later_min.isoformat(),
                    terms.later_max.isoformat()
                )
            },
            terms.due_label
        ));
    } else if past_horizon
        || possible.is_some_and(|p| r.date <= p)
        || r.date <= window_max
        || r.date <= terms.due_max
    {
        tally.undecided = true;
        if past_horizon {
            result.caveats.push(horizon_unknown_text());
        }
        if let Some(p) = possible {
            result.caveats.push(item4_unknown_text(p));
        }
    } else {
        return Placed::Late;
    }
    Placed::Undecided
}

/// Count a late receipt towards the shortfall if it came before any assessment.
fn count_late_receipt(
    terms: &EventTerms,
    tally: &mut ReceiptTally,
    r: &returned::Receipt,
    credit: &Decimal,
    needs_allocation: bool,
) -> Result<()> {
    let line = &terms.line;
    let options = terms.options;
    tally.any_late = true;
    if options.assessment_date.is_none_or(|a| r.date < a) {
        tally.late_counted = tally.late_counted.add(credit)?;
        tally.last_counted = Some(r.date);
    }
    if let Some(a) = options.assessment_date.filter(|a| r.date < *a)
        && needs_allocation
        && credit.gt(&returned::allocated(line, r.date, a.add_days(-1)?)?)?
    {
        tally.allocated_at_assessment.push(r.date.isoformat());
    }
    Ok(())
}

/// The verdict for a line whose kept receipts do not settle the SG amount.
fn mark_unresolved(result: &mut Assessed, terms: &EventTerms, tally: &ReceiptTally) -> Result<()> {
    let line = &terms.line;
    let as_at = terms.as_at;
    let due_max = terms.due_max;
    let possible = terms.possible;
    let past_horizon = terms.past_horizon;
    let doubtful = terms.doubtful;
    let row_receipt_late = line
        .received
        .filter(|r| *r <= as_at)
        .is_some_and(|r| r > possible.unwrap_or(due_max) && !past_horizon);
    let settled_any = tally.last_credit.is_some()
        || tally.unsettled_on_time
        || line.received.is_some_and(|r| r <= as_at);
    let window_left = if tally.first {
        possible.unwrap_or(due_max)
    } else {
        possible.unwrap_or(terms.later_max)
    };
    let window_open = past_horizon || as_at <= window_left;
    let on_time_possible = tally.unsettled_on_time
        || (!tally.any_late && !row_receipt_late && (window_open || (doubtful && settled_any)));
    // A return not shown to be a rejection may leave the first receipt in
    // place, so a late replacement covering the amount reads LATE at worst.
    let worst = if tally.unsettled_on_time && tally.any_late && !tally.remaining.gt(&zero())? {
        LATE
    } else {
        UNPAID
    };
    result.verdict = UNKNOWN.into();
    result.horizon_verdicts = verdicts(worst, if on_time_possible { ON_TIME } else { LATE });
    Ok(())
}

/// Why the row's own receipt could not be read as what the fund kept.
fn explain_unread_receipt(result: &mut Assessed, terms: &EventTerms) {
    let line = &terms.line;
    if line.returned_by_fund && !returned::has_return_event(line) {
        result.caveats.push(format!(
            "returned_by_fund=yes: a fund returned some or all of this contribution, and \
             a returned amount is not a contribution (SIS reg 7.07G(4); LCR 2026/2 \
             paragraphs 24 and 25). Nothing says which amount came back, so no receipt on \
             this row is read as eligible. The deadline {} does not restart. No exposure \
             is calculated; reconcile the contribution with the fund or clearing house \
             and supply the dated return with --events",
            terms.due_label
        ));
    } else if line.received.is_some() && !receipt_amount_evidenced(line) {
        result.caveats.push(
            "the fund receipt on this row states no amount, so what the fund kept cannot \
             be reconciled against the events. Supply matched_amount and rerun"
                .into(),
        );
    }
}

/// What the events leave unpaid on an unresolved line, and what that means if
/// they are complete.
fn explain_short_amount(
    result: &mut Assessed,
    terms: &EventTerms,
    tally: &ReceiptTally,
) -> Result<()> {
    let line = &terms.line;
    let owed = &terms.owed;
    let remaining = &tally.remaining;
    if remaining.gt(&zero())? && !line.events.is_empty() && !line.return_not_shown {
        result.caveats.push(format!(
            "the events leave ${} of the ${} SG amount with no eligible fund receipt on \
             or before the as-at date. The deadline {} does not restart on a return. The \
             line stays unresolved, not LATE, and no exposure is calculated, until a fund \
             receipt for that amount is evidenced",
            money(Some(remaining))?,
            money(Some(owed))?,
            terms.due_label
        ));
        if !terms.doubtful
            && !tally.undecided
            && !terms.due_unresolved
            && !terms.past_horizon
            && terms.possible.is_none()
            && terms.as_at > terms.due_max
        {
            result.caveats.push(format!(
                "if these events are complete and the fund allocated what it kept, s 18C \
                 gives a base shortfall of ${} for this \
                 QE day, and s 19A adds notional earnings for each late-period day on which \
                 the final shortfall is above nil. This is a conditional statement, not an \
                 estimate: no SG charge figure is calculated",
                money(Some(&owed.sub(&tally.on_time)?))?
            ));
        }
    }
    Ok(())
}

/// The verdict for a line whose kept receipts settle the SG amount.
fn decide_covered(
    result: &mut Assessed,
    cal: &BusinessCalendar,
    gic: &GicTable,
    terms: &EventTerms,
    tally: &ReceiptTally,
) -> Result<()> {
    result.receipt_established = true;
    if !tally.unallocated.is_empty() {
        result.verdict = UNKNOWN.into();
        result.horizon_verdicts = verdicts(UNPAID, if tally.any_late { LATE } else { ON_TIME });
        return Ok(());
    }
    if !tally.allocated_at_assessment.is_empty() {
        result.caveats.push(format!(
            "nothing shows the fund allocated all of the late receipt dated {} before the \
             assessment. It may have been able to be allocated before that (LCR 2026/2 \
             paragraphs 22 and 23) or only afterwards (paragraph 20), and only an eligible \
             contribution in the late period, which ends the day before the assessment, reduces \
             the final shortfall (s 6(1) and s 18D). The final shortfall and SG charge estimate \
             are withheld. Confirm with the fund when it was able to be \
             allocated",
            tally.allocated_at_assessment.join(", ")
        ));
        result.verdict = UNKNOWN.into();
        result.horizon_verdicts = verdicts(UNPAID, LATE);
        return Ok(());
    }
    if tally.undecided {
        result.verdict = UNKNOWN.into();
        result.horizon_verdicts = verdicts(LATE, if tally.any_late { LATE } else { ON_TIME });
        return Ok(());
    }
    if terms.due_unresolved && tally.any_late {
        result.verdict = UNKNOWN.into();
        result.horizon_verdicts = verdicts(LATE, LATE);
        return Ok(());
    }
    if !tally.any_late {
        result.verdict = ON_TIME.into();
        return Ok(());
    }
    result.verdict = LATE.into();
    let facts = covered_late_facts(cal, terms, tally);
    apply_exposure(
        result,
        cal,
        gic,
        terms.as_at,
        terms.options,
        &facts,
        &tally.on_time,
        false,
    )
}

fn covered_late_facts(cal: &BusinessCalendar, terms: &EventTerms, tally: &ReceiptTally) -> Facts {
    let due = terms.due_min;
    let possible = terms.possible;
    Facts {
        settled: tally.last_counted.or(tally.last_credit),
        remitted: None,
        credit: zero(),
        operational_unremitted: zero(),
        fully_remitted: false,
        receipt_credit: tally.late_counted.clone(),
        receipt_covers_all: true,
        past_horizon: terms.past_horizon,
        horizon_unknown: horizon_unknown_text(),
        horizon_figures: horizon_figures_text(due, cal),
        possible_item4_due: possible,
        item4_uncertain: possible.is_some(),
        item4_unknown: possible.map_or_else(String::new, item4_unknown_text),
        item4_partial_unknown: String::new(),
        horizon_partial_unknown: String::new(),
        receipt_amount_unevidenced: false,
        event_late_credit: Some(tally.late_counted.clone()),
        several_receipts: tally.kept_receipts > 1,
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
fn assess_line(
    line: ContribLine,
    dl: Deadline,
    cal: &BusinessCalendar,
    gic: &GicTable,
    as_at: Date,
    options: Options,
    transition_row: bool,
) -> Result<Assessed> {
    let mut result = Assessed {
        notes: dl.notes.clone(),
        caveats: dl.caveats.clone(),
        line,
        deadline: dl,
        verdict: UNKNOWN.into(),
        days_late: None,
        lateness_basis: String::new(),
        base_shortfall: None,
        final_shortfall: None,
        offset_s18d: false,
        nec: None,
        sgc_low: None,
        sgc_high: None,
        uplift: None,
        horizon_verdicts: None,
        receipt_established: false,
    };
    if transition_row {
        result.notes.push(
            "operator confirmed the LCR 2026/1 transition allocation: any \
             pre-1 July amount is unused excess and any 1-28 July amount remains \
             after the employee's June-quarter shortfall"
                .into(),
        );
    }
    if !result.line.duplicate_note.is_empty() {
        result.caveats.push(result.line.duplicate_note.clone());
    }
    let join_caveats = result.line.join_caveats.clone();
    result.caveats.extend(join_caveats);
    if result.deadline.pathway == SKIP_DB {
        result.verdict = SKIPPED.into();
        return Ok(result);
    }
    let due_min = result
        .deadline
        .earliest_due()
        .expect("non-skipped lines have a candidate deadline");
    let due_max = result
        .deadline
        .latest_due()
        .expect("non-skipped lines have a candidate deadline");
    if result.line.sg_amount.le(&zero())? {
        if due_max < as_at {
            if result.deadline.is_unresolved() {
                result.caveats.push(format!(
                    "the possible deadlines ({}) have passed, but this row records \
                     no SG amount, so there is nothing to assess. Check the amount \
                     column if this payday should have carried super",
                    result.deadline.due_display()
                ));
            } else {
                result.caveats.push(format!(
                    "the deadline passed on {}, but this row records \
                     no SG amount, so there is nothing to assess. Check the amount \
                     column if this payday should have carried super",
                    due_min.isoformat()
                ));
            }
        } else if due_min < as_at {
            result.caveats.push(format!(
                "depending on unresolved holiday status, the deadline ({}) may \
                 already have passed, and this row records no SG amount. Check the \
                 amount column if this payday should have carried super",
                result.deadline.due_display()
            ));
        } else {
            result.caveats.push(
                "this row records no SG amount, so there is nothing to assess. \
                 Check the amount column if this payday should have carried super"
                    .into(),
            );
        }
        return Ok(result);
    }
    if returned::carries_return_facts(&result.line) {
        assess_events(&mut result, cal, gic, as_at, options)?;
        return Ok(result);
    }
    let facts = assessment_facts(&mut result, cal, as_at)?;
    let (on_time, stale_prepayment, finished) = if facts.settled.is_some() {
        assess_received(&mut result, as_at, &facts)?
    } else {
        (
            zero(),
            false,
            assess_without_receipt(&mut result, as_at, &facts)?,
        )
    };
    if finished {
        return Ok(result);
    }
    if result.is_exposed() {
        apply_exposure(
            &mut result,
            cal,
            gic,
            as_at,
            options,
            &facts,
            &on_time,
            stale_prepayment,
        )?;
    }
    Ok(result)
}

#[cfg(test)]
pub(crate) mod tests {
    //! The Python decision-phase tests, which call each phase with chosen facts.

    use super::*;
    use crate::calendar::load_calendar;
    use crate::rates::load_gic;

    pub(crate) fn day(y: i64, m: i64, d: i64) -> Date {
        Date::new(y, m, d).unwrap()
    }

    pub(crate) fn dec(text: &str) -> Decimal {
        Decimal::parse(text).unwrap()
    }

    pub(crate) fn line() -> ContribLine {
        ContribLine {
            employee_id: "E1".into(),
            qe_day: day(2027, 7, 9),
            sg_amount: dec("300"),
            remitted: None,
            remitted_amount: None,
            received: None,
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

    pub(crate) fn result(due: Date, verdict: &str) -> Assessed {
        Assessed {
            line: line(),
            deadline: Deadline::new(Some(due), USUAL_7BD),
            verdict: verdict.into(),
            days_late: None,
            lateness_basis: String::new(),
            base_shortfall: None,
            final_shortfall: None,
            offset_s18d: false,
            nec: None,
            sgc_low: None,
            sgc_high: None,
            uplift: None,
            notes: Vec::new(),
            caveats: Vec::new(),
            horizon_verdicts: None,
            receipt_established: false,
        }
    }

    fn facts() -> Facts {
        Facts {
            settled: Some(day(2026, 7, 10)),
            remitted: None,
            credit: dec("0"),
            operational_unremitted: dec("300"),
            fully_remitted: false,
            receipt_credit: dec("100"),
            receipt_covers_all: false,
            past_horizon: false,
            horizon_unknown: "calendar unknown".into(),
            horizon_figures: "calendar figures".into(),
            possible_item4_due: None,
            item4_uncertain: false,
            item4_unknown: "item 4 unknown".into(),
            item4_partial_unknown: "item 4 partial".into(),
            horizon_partial_unknown: "calendar partial".into(),
            receipt_amount_unevidenced: false,
            event_late_credit: None,
            several_receipts: false,
        }
    }

    fn item4(facts: Facts) -> Facts {
        Facts {
            possible_item4_due: Some(day(2027, 7, 20)),
            item4_uncertain: true,
            ..facts
        }
    }

    fn received(r: &mut Assessed, as_at: Date, f: &Facts) -> (String, bool, bool) {
        let (credit, stale, finished) = assess_received(r, as_at, f).unwrap();
        (credit.to_sci_string(), stale, finished)
    }

    fn pair(a: &str, b: &str) -> Option<(String, String)> {
        Some((a.into(), b.into()))
    }

    fn last(r: &Assessed, back: usize) -> &str {
        &r.caveats[r.caveats.len() - back]
    }

    #[test]
    fn the_received_phase_keeps_partial_prepayment_boundaries() {
        let mut r = result(day(2027, 7, 20), UNKNOWN);
        assert_eq!(
            received(&mut r, day(2027, 7, 12), &facts()),
            ("100".into(), false, true)
        );
        assert!(last(&r, 1).contains("deadline has not passed"));

        let mut r = result(day(2027, 7, 10), UNKNOWN);
        let f = item4(Facts {
            past_horizon: true,
            ..facts()
        });
        assert_eq!(
            received(&mut r, day(2027, 7, 12), &f),
            ("100".into(), false, true)
        );
        assert!(last(&r, 2).contains("calendar's coverage"));
        assert_eq!(last(&r, 1), "item 4 unknown");

        let mut r = result(day(2027, 7, 10), UNKNOWN);
        let f = item4(Facts {
            settled: Some(day(2026, 7, 1)),
            ..facts()
        });
        received(&mut r, day(2027, 7, 12), &f);
        assert_eq!(last(&r, 1), "item 4 unknown");
    }

    #[test]
    fn the_received_phase_keeps_stale_and_partial_receipt_outcomes() {
        let mut r = result(day(2027, 7, 10), UNKNOWN);
        let f = item4(Facts {
            settled: Some(day(2026, 7, 1)),
            past_horizon: true,
            ..facts()
        });
        assert_eq!(
            received(&mut r, day(2027, 7, 12), &f),
            ("0".into(), true, true)
        );
        assert!(last(&r, 2).contains("calendar's coverage"));
        assert_eq!(last(&r, 1), "item 4 unknown");

        let partial = Facts {
            settled: Some(day(2027, 7, 15)),
            ..facts()
        };
        let mut overdue = result(day(2027, 7, 20), UNKNOWN);
        assert!(!received(&mut overdue, day(2027, 8, 1), &partial).2);
        assert_eq!(overdue.verdict, UNPAID);

        let mut pending = result(day(2027, 7, 20), UNKNOWN);
        assert!(received(&mut pending, day(2027, 7, 18), &partial).2);
        assert!(last(&pending, 1).contains("deadline has not passed"));
    }

    #[test]
    fn the_no_receipt_phase_keeps_item4_uncertainty() {
        let mut r = result(day(2027, 7, 10), UNKNOWN);
        let f = item4(Facts {
            settled: None,
            remitted: Some(day(2027, 7, 15)),
            fully_remitted: true,
            ..facts()
        });
        assert!(assess_without_receipt(&mut r, day(2027, 7, 16), &f).unwrap());
        assert_eq!(r.horizon_verdicts, pair(LATE, AT_RISK));
        assert_eq!(r.caveats, ["item 4 unknown"]);
    }

    #[test]
    fn the_exposure_phase_keeps_horizon_and_new_starter_boundaries() {
        let (cal, gic) = (load_calendar(None).unwrap(), load_gic().unwrap());
        // Both as-at dates are past the last published GIC quarter, so
        // neither row carries a charge estimate. The boundaries under test
        // are the horizon and new-starter ones, which do not read a rate.
        let mut r = result(day(2027, 7, 20), LATE);
        let f = Facts {
            settled: None,
            receipt_credit: dec("0"),
            past_horizon: true,
            ..facts()
        };
        apply_exposure(
            &mut r,
            &cal,
            &gic,
            day(2027, 8, 1),
            Options::default(),
            &f,
            &zero(),
            false,
        )
        .unwrap();
        assert_eq!(r.days_late, None);
        assert!(r.caveats.iter().any(|c| c == "calendar figures"));

        let mut r = result(day(2027, 7, 20), LATE);
        let f = Facts {
            settled: Some(day(2027, 8, 20)),
            receipt_credit: dec("300"),
            receipt_covers_all: true,
            ..facts()
        };
        apply_exposure(
            &mut r,
            &cal,
            &gic,
            day(2027, 9, 1),
            Options::default(),
            &f,
            &zero(),
            false,
        )
        .unwrap();
        assert!(
            !r.caveats
                .iter()
                .any(|c| c.contains("first_contribution_to_fund"))
        );
    }

    /// SGAA s 18C(2) item 1 extends the first eligible contribution after an
    /// employee 'commenced (or recommenced) employment', so the hint on a late
    /// line names a rehired worker as well as a new starter and a fund switch.
    #[test]
    fn the_first_contribution_hint_names_recommenced_employment() {
        let (cal, gic) = (load_calendar(None).unwrap(), load_gic().unwrap());
        let mut r = result(day(2027, 7, 20), LATE);
        let f = Facts {
            settled: Some(day(2027, 7, 30)),
            receipt_credit: dec("300"),
            receipt_covers_all: true,
            ..facts()
        };
        apply_exposure(
            &mut r,
            &cal,
            &gic,
            day(2027, 9, 1),
            Options::default(),
            &f,
            &zero(),
            false,
        )
        .unwrap();
        let hints: Vec<&String> = r
            .caveats
            .iter()
            .filter(|c| c.contains("first_contribution_to_fund"))
            .collect();
        assert_eq!(
            hints,
            [
                "this assumes the contribution is not the first to this fund. If it is \
                 the first after employment starts or recommences (including rehiring a \
                 worker under a new arrangement), or after a fund switch, set \
                 first_contribution_to_fund=yes and the line becomes on time (due 2027-08-09)"
            ]
        );
    }

    #[test]
    fn a_partial_prepayment_past_its_deadline_is_unpaid_when_nothing_is_uncertain() {
        let mut r = result(day(2027, 7, 10), UNKNOWN);
        assert_eq!(
            received(&mut r, day(2027, 7, 12), &facts()),
            ("100".into(), false, false)
        );
        assert_eq!(r.verdict, UNPAID);
    }

    #[test]
    fn a_partial_prepayment_names_only_the_uncertainty_that_applies() {
        let mut item4_only = result(day(2027, 7, 10), UNKNOWN);
        received(&mut item4_only, day(2027, 7, 12), &item4(facts()));
        assert_eq!(item4_only.horizon_verdicts, pair(UNPAID, NOT_YET_DUE));
        assert_eq!(item4_only.caveats, ["item 4 unknown"]);

        let mut horizon_only = result(day(2027, 7, 10), UNKNOWN);
        received(
            &mut horizon_only,
            day(2027, 7, 12),
            &Facts {
                past_horizon: true,
                ..facts()
            },
        );
        assert_eq!(horizon_only.caveats.len(), 1);
        assert!(horizon_only.caveats[0].contains("calendar's coverage"));
    }

    #[test]
    fn no_receipt_past_a_deadline_item4_may_extend_is_left_unknown() {
        let mut r = result(day(2027, 7, 10), UNKNOWN);
        let f = item4(Facts {
            settled: None,
            ..facts()
        });
        assert!(assess_without_receipt(&mut r, day(2027, 7, 12), &f).unwrap());
        assert_eq!(r.verdict, UNKNOWN);
        assert_eq!(r.horizon_verdicts, pair(UNPAID, NOT_YET_DUE));
        assert_eq!(r.caveats, ["item 4 unknown"]);
    }
}
