// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Reviewing each amalgamated loan s 109E(3) forms: its amount, the balance
//! rolled forward to the year reviewed and the s 109E(6) repayment. An UNKNOWN
//! loan stops every amalgamated loan it may belong to, because its amount
//! would change that loan.

use serde_json::{Value, json};

use crate::Failure;
use crate::api::{failure, signal};
use crate::constituent_facts::{Repayments, read_as_at, read_loans};
use crate::constituents::{Assessed, Reason, Shared, assess, reason, total};
use crate::decimal::{Calc, Decimal};
use crate::money::{cents_str, d};
use crate::myr::{GateSummary, MyrFacts, MyrResult, repayment_within};
use crate::rates::{BenchmarkTable, RateOverride, benchmark_rate};
use crate::rollforward::{bounds, civil, work_year};
use crate::years::YearOfIncome;

const CAVEATS: [&str; 6] = [
    "Forming an amalgamated loan here is a review aid on the facts supplied, not a determination. \
     References are matched as exact text, so write each company and each borrower one way: \
     s 109E(3) joins loans one private company makes to a single entity.",
    "s 109E(3)(b) covers a loan that s 109D would treat as a dividend 'apart from section 109N'. \
     This engine follows the ATO's guidance in 'Loans by private companies', which reads that as \
     a loan that 'would be treated as a dividend, except it's under a complying loan agreement', \
     so it leaves out a loan that fails s 109N.",
    "s 109E(3)(c) joins only loans with the same maximum term, which is the 7 or 25 years \
     s 109N(3) allows and not the term agreed. Loans made in one year with different maximum \
     terms are reviewed as separate amalgamated loans. The ATO's guidance says each amalgamated \
     loan is considered separately; it gives no worked example of 2 made in the same year.",
    "A repayment dated before the lodgment day reduces the amount of the amalgamated loan in \
     full, as in ATO ID 2010/82. If part of it met interest, only the principal reduces the loan \
     (ATO, 'Loans by private companies'), and the amount here is too low; \
     a loan shown as repaid before the lodgment day may still be a constituent loan.",
    "Only the year of income requested is reviewed. A shortfall in an earlier year can be a \
     dividend for that year; it does not reduce the loan (ATO ID 2013/36).",
    "The operator asserts which repayments count: s 109R is not applied. Debt forgiveness \
     (s 109F) is not modelled.",
];

const TRACE: [&str; 4] = [
    "ITAA 1936 s 109E(3): loans a private company makes to a single entity during a year \
     of income form an amalgamated loan where each is not fully repaid before the \
     lodgment day, would be a s 109D dividend apart from s 109N and has the same maximum \
     term. Its amount is the sum of what was not repaid before the lodgment day.",
    "s 109E(4): a payment on a constituent loan in a later year is a payment on the \
     amalgamated loan.",
    "s 109E(6): the remaining term is the longest term of any constituent loan less the \
     years since the loan year, rounded up.",
    "s 109E(7): how much is repaid by the end of a year is worked out with interest at \
     that year's benchmark rate.",
];

/// The s 109E(6) opening balance and the later years' workings behind it, or
/// why it could not be worked out.
type Balance = Result<(Option<Decimal>, Vec<Value>), Reason>;

fn sum<'a>(mut amounts: impl Iterator<Item = &'a Decimal>) -> Calc<Decimal> {
    amounts.try_fold(d("0.00"), |sum, amount| sum.add(amount))
}

/// The members' repayments, in date order: s 109E(4) treats a payment on a
/// constituent loan as one on the amalgamated loan.
fn all_repayments(members: &[&Assessed]) -> Repayments {
    let mut all: Repayments = members
        .iter()
        .flat_map(|m| m.loan.repayments.iter().flatten().cloned())
        .collect();
    all.sort_by_key(|(day, _)| *day);
    all
}

/// One year of the amalgamated loan under s 109E(7), as `rollforward` works it.
fn roll_year(
    year: YearOfIncome,
    made: YearOfIncome,
    opening: Decimal,
    repayments: &[(i64, Decimal)],
    table: Option<&BenchmarkTable>,
    over: Option<&RateOverride>,
) -> Calc<Result<Value, Reason>> {
    let rate = benchmark_rate(year, table, over);
    let Some(benchmark) = rate.rate.as_ref().filter(|_| rate.known) else {
        let text = format!(
            "No reviewed benchmark rate for {}, which s 109E(7) needs to work out how much of \
             the loan was repaid by the end of that year.",
            year.label()
        );
        return Ok(Err(reason("BENCHMARK_RATE_UNKNOWN", text)));
    };
    let (start, end) = bounds(year);
    let in_year: Repayments = repayments
        .iter()
        .filter(|(day, _)| (start..end).contains(day))
        .cloned()
        .collect();
    let worked = work_year(year, made, (&rate, benchmark), opening, &in_year)?;
    Ok(worked.map_err(|text| {
        let text = format!("In {}, {text}", year.label());
        reason("UNPAID_BALANCE_UNKNOWN", text)
    }))
}

/// The balance at the 1 July after the loan year: the loans less what was
/// repaid in the loan year. The ATO's worked example starts the first year's
/// interest there and charges a repayment made before the lodgment day to its
/// own date.
fn first_july(members: &[&Assessed], made: YearOfIncome) -> Calc<Decimal> {
    let lent = sum(members.iter().filter_map(|m| m.loan.amount.as_ref()))?;
    lent.sub(&total(&all_repayments(members), ..bounds(made).1)?)
}

/// The amount not repaid by the end of the year before `year` (s 109E(6)). For
/// the first year after the loan year it is the s 109E(3) amount (ATO ID
/// 2010/82); after that the loan is rolled forward a year at a time.
fn opening_balance(
    members: &[&Assessed],
    amount: &Decimal,
    made: YearOfIncome,
    year: YearOfIncome,
    table: Option<&BenchmarkTable>,
    over: Option<&RateOverride>,
) -> Calc<Balance> {
    if year <= made {
        return Ok(Ok((None, vec![])));
    }
    if year.start_year == made.start_year + 1 {
        return Ok(Ok((Some(amount.clone()), vec![])));
    }
    let repayments = all_repayments(members);
    let mut balance = first_july(members, made)?;
    let mut workings = Vec::new();
    for start_year in made.start_year + 1..year.start_year {
        let rolled = YearOfIncome { start_year };
        match roll_year(rolled, made, balance, &repayments, table, over)? {
            Err(why) => return Ok(Err(why)),
            Ok(worked) => {
                balance = closing(&worked);
                workings.push(worked);
            }
        }
    }
    Ok(Ok((Some(balance), workings)))
}

fn closing(worked: &Value) -> Decimal {
    let key = "amalgamated_loan_unpaid_at_end_of_year";
    d(worked[key].as_str().expect("a worked year has an amount"))
}

/// s 109E(1)(b): whether the loan is repaid at the end of `year`.
fn repaid_at_end(
    members: &[&Assessed],
    opening: Option<&Decimal>,
    made: YearOfIncome,
    year: YearOfIncome,
    table: Option<&BenchmarkTable>,
    over: Option<&RateOverride>,
) -> Calc<bool> {
    let opening = match opening {
        Some(opening) if year.start_year > made.start_year + 1 => opening.clone(),
        _ => first_july(members, made)?,
    };
    let repayments = all_repayments(members);
    match roll_year(year, made, opening, &repayments, table, over)? {
        Ok(worked) => closing(&worked).equals(&d("0")),
        // The rate is known here, so the repayments pass the balance and interest.
        Err(_) => Ok(true),
    }
}

/// The members' gates as the one gate result the s 109E review reads. Every
/// member passed its own gate against the year they share.
fn shared_gate(members: &[&Assessed], made: YearOfIncome) -> GateSummary {
    let mut caveats: Vec<String> = Vec::new();
    for caveat in members.iter().flat_map(|m| &m.gate.caveats) {
        if !caveats.contains(caveat) {
            caveats.push(caveat.clone());
        }
    }
    GateSummary {
        verdict: "COMPLYING".into(),
        benchmark_year_used: made.label(),
        reasons: vec![],
        caveats,
    }
}

fn longest_term(members: &[&Assessed]) -> Calc<Decimal> {
    members
        .iter()
        .filter_map(|m| m.loan.facts.maximum_term_years.as_ref())
        .try_fold(d("0"), |longest, term| {
            Ok(if term.gt(&longest)? {
                term.clone()
            } else {
                longest
            })
        })
}

fn group_json(number: usize, shared: &Shared, members: &[&Assessed]) -> Value {
    json!({
        "amalgamated_loan": number,
        "company_reference": shared.company,
        "borrower_reference": shared.borrower,
        "year_loan_made": shared.made.label(),
        "maximum_term_years_allowed": shared.maximum.to_sci_string(),
        "constituent_loans": members.iter().map(|m| &m.loan.facts.loan_id).collect::<Vec<_>>(),
        "amount_of_amalgamated_loan": Value::Null,
        "longest_constituent_term_years": Value::Null,
        "rollforward": [],
        "verdict": "UNKNOWN",
        "reasons": [],
        "reason_codes": [],
        "myr": Value::Null,
    })
}

fn undecided(mut group: Value, verdict: &str, (code, text): Reason) -> Value {
    group["verdict"] = json!(verdict);
    group["reasons"] = json!([text]);
    group["reason_codes"] = json!([code]);
    group
}

/// An amalgamated loan that an UNKNOWN loan may belong to has no amount.
fn blocked(group: Value, doubtful: &[&Assessed]) -> Value {
    let ids: Vec<&str> = doubtful
        .iter()
        .map(|loan| loan.loan.facts.loan_id.as_str())
        .collect();
    let text = format!(
        "It is not established whether these loans belong to this amalgamated loan, or for how \
         much: {}. Establish the facts listed against each.",
        ids.join(", ")
    );
    undecided(group, "UNKNOWN", reason("CONSTITUENT_LOANS_UNKNOWN", text))
}

fn day(as_at: Option<i64>) -> String {
    as_at.map_or("an unknown day".into(), civil)
}

/// s 109E(6) works on the balance at the end of the year before `year`.
fn previous_year_open(year: YearOfIncome, as_at: Option<i64>) -> Reason {
    let before = YearOfIncome {
        start_year: year.start_year - 1,
    };
    let text = format!(
        "{} has not ended at {}, so the amount not repaid by its end, which s 109E(6) works on, \
         is not established.",
        before.label(),
        day(as_at)
    );
    reason("UNPAID_BALANCE_UNKNOWN", text)
}

/// s 109E(1)(c) counts what is paid during the whole of the year.
fn year_open(myr: &MyrResult, year: YearOfIncome, as_at: Option<i64>) -> Calc<Reason> {
    let amount = |v: &Option<Decimal>| v.as_ref().map_or(Ok(String::new()), cents_str);
    let text = format!(
        "{} has not ended at {}, so what is paid by its end is not established. So far {} is \
         recorded against a minimum yearly repayment of {}.",
        year.label(),
        day(as_at),
        amount(&myr.payments_applied)?,
        amount(&myr.myr_required)?
    );
    Ok(reason("PAYMENTS_TO_END_OF_YEAR_UNKNOWN", text))
}

fn repaid_by_end(year: YearOfIncome) -> Reason {
    let text = format!(
        "The repayments repay the loan by the end of {}. s 109E(1)(b) applies only where the \
         amalgamated loan is not repaid at the end of the year, so no shortfall is reported \
         although the repayments are less than the s 109E(6) amount.",
        year.label()
    );
    reason("REFUSED_LOAN_REPAID_AT_END_OF_YEAR", text)
}

/// Review one amalgamated loan whose constituent loans are all established.
fn review_group(
    mut group: Value,
    shared: &Shared,
    members: &[&Assessed],
    year: YearOfIncome,
    as_at: Option<i64>,
    table: Option<&BenchmarkTable>,
    over: Option<&RateOverride>,
) -> Result<Value, Failure> {
    let made = shared.made;
    let amount = sum(members.iter().filter_map(|m| m.unpaid.as_ref()))?;
    let longest = longest_term(members)?;
    group["amount_of_amalgamated_loan"] = json!(cents_str(&amount)?);
    group["longest_constituent_term_years"] = json!(longest.to_sci_string());
    let (start, end) = bounds(year);
    if year.start_year > made.start_year + 1 && as_at < Some(start) {
        return Ok(undecided(group, "UNKNOWN", previous_year_open(year, as_at)));
    }
    let (opening, workings) = match opening_balance(members, &amount, made, year, table, over)? {
        Err(why) => return Ok(undecided(group, "UNKNOWN", why)),
        Ok(found) => found,
    };
    group["rollforward"] = json!(workings);
    let elapsed = (year.start_year - made.start_year - 1).max(0);
    let facts = MyrFacts {
        year_of_income: Some(year),
        amalgamated_loan_unpaid_at_end_of_previous_year: opening.clone(),
        remaining_term_years: Some(longest.sub(&Decimal::from_int(elapsed))?),
        payments_applied_during_the_year: Some(total(&all_repayments(members), start..end)?),
        gate_result: Some(shared_gate(members, made)),
        year_loan_made: Some(made),
        loan_id: format!("amalgamated loan {}", group["amalgamated_loan"]),
    };
    let myr = repayment_within(&facts, Some(&shared.maximum), Some(&longest), table, over)?;
    if myr.verdict == "MYR_SHORT"
        && repaid_at_end(members, opening.as_ref(), made, year, table, over)?
    {
        return Ok(undecided(group, "REFUSED", repaid_by_end(year)));
    }
    if myr.verdict == "MYR_SHORT" && as_at < Some(end) {
        return Ok(undecided(group, "UNKNOWN", year_open(&myr, year, as_at)?));
    }
    group["verdict"] = json!(myr.verdict);
    group["reasons"] = json!(myr.reasons);
    group["reason_codes"] = json!(myr.reason_codes);
    group["myr"] = myr.to_json()?;
    Ok(group)
}

/// Form the amalgamated loans and review each for one year of income.
pub(crate) fn review(
    v: &Value,
    year: YearOfIncome,
    table: Option<&BenchmarkTable>,
    over: Option<&RateOverride>,
) -> Result<Value, String> {
    let as_at = read_as_at(v)?;
    let loans = read_loans(v, year, as_at)?
        .into_iter()
        .map(|loan| assess(loan, year, as_at, table, over))
        .collect::<Result<Vec<_>, _>>()
        .map_err(failure)?;
    let mut groups: Vec<Shared> = Vec::new();
    let mut lines = Vec::new();
    let mut caveats = CAVEATS.map(String::from).to_vec();
    for loan in &loans {
        caveats.extend(loan.untested());
        caveats.extend(loan.overpaid().map_err(signal)?);
        let number = loan.shared().map(|shared| {
            let known = groups.iter().position(|g| loan.may_belong(g));
            known.unwrap_or_else(|| {
                groups.push(shared);
                groups.len() - 1
            }) + 1
        });
        lines.push(loan.to_json(number).map_err(signal)?);
    }
    let mut reviewed = Vec::new();
    for (i, shared) in groups.iter().enumerate() {
        let (members, doubtful): (Vec<&Assessed>, Vec<&Assessed>) = loans
            .iter()
            .filter(|loan| loan.may_belong(shared))
            .partition(|loan| loan.unknown.is_empty());
        let group = group_json(i + 1, shared, &members);
        reviewed.push(if doubtful.is_empty() {
            review_group(group, shared, &members, year, as_at, table, over).map_err(failure)?
        } else {
            blocked(group, &doubtful)
        });
    }
    Ok(json!({
        "year_of_income": year.label(),
        "constituent_loans": lines,
        "amalgamated_loans": reviewed,
        "caveats": caveats,
        "statutory_trace": TRACE,
    }))
}
