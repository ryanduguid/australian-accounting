// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Constituent loans under ITAA 1936 s 109E(3). Each loan is tested on the
//! operator's facts and joins the amalgamated loan for its company, borrower,
//! year made and s 109N(3) maximum term, is left out, or stays UNKNOWN.
//! `amalgamated` reviews the loans they form.

use serde_json::{Value, json};

use crate::Failure;
use crate::decimal::{Calc, Decimal};
use crate::facts::{is_unknown, optional_money, parse_tristate, text_cell};
use crate::gate::{GateFacts, GateResult, complying_loan_gate, maximum_term};
use crate::money::{cents_str, d};
use crate::rates::{BenchmarkTable, RateOverride, benchmark_rate};
use crate::raw::Raw;
use crate::register::FIRST_REVIEWABLE_YEAR;
use crate::rollforward::{bounds, civil, day_number, parse_date, read_repayments};
use crate::years::{EARLIEST, LATEST, YearOfIncome};

pub(crate) type Reason = (String, String);
pub(crate) type Repayments = Vec<(i64, Decimal)>;

const INPUT_KEYS: [&str; 5] = [
    "constituent_loans",
    "year_of_income",
    "as_at",
    "table",
    "override",
];

const LOAN_KEYS: [&str; 16] = [
    "loan_id",
    "company_reference",
    "borrower_reference",
    "company_years_end_30_june",
    "year_loan_made",
    "written_agreement",
    "terms_in_place_before_lodgment_day",
    "maximum_term_years",
    "secured_by_registered_mortgage_over_real_property",
    "security_coverage_at_first_made",
    "interest_rate_for_years_after_year_loan_made",
    "dividend_under_s109d_apart_from_s109n",
    "refinanced_or_extended",
    "amount_of_loan",
    "lodgment_day",
    "repayments",
];

/// One loan as supplied. `None` is a fact the operator has not established.
pub(crate) struct Loan {
    pub(crate) facts: GateFacts,
    pub(crate) company: Option<String>,
    pub(crate) borrower: Option<String>,
    pub(crate) years_end_30_june: Option<bool>,
    pub(crate) dividend: Option<bool>,
    pub(crate) refinanced_or_extended: Option<bool>,
    pub(crate) amount: Option<Decimal>,
    pub(crate) lodgment_day: Option<i64>,
    pub(crate) repayments: Option<Repayments>,
}

/// A loan with its gate, its amount for s 109E(3) and why it did not join.
pub(crate) struct Assessed {
    pub(crate) loan: Loan,
    pub(crate) gate: GateResult,
    pub(crate) maximum: Option<Decimal>,
    pub(crate) unpaid: Option<Decimal>,
    pub(crate) left_out: Vec<Reason>,
    pub(crate) unknown: Vec<Reason>,
}

/// What s 109E(3) makes the constituent loans of one amalgamated loan share.
pub(crate) struct Shared {
    pub(crate) company: String,
    pub(crate) borrower: String,
    pub(crate) made: YearOfIncome,
    pub(crate) maximum: Decimal,
}

pub(crate) fn reason(code: &str, text: impl Into<String>) -> Reason {
    (code.to_string(), text.into())
}

fn known_keys(v: &Value, at: &str, keys: &[&str]) -> Result<(), String> {
    let Some(fields) = v.as_object() else {
        return Err(format!("{at} must be an object"));
    };
    match fields.keys().find(|k| !keys.contains(&k.as_str())) {
        None => Ok(()),
        Some(key) => Err(format!(
            "{} is not a field of {at}; it takes {}",
            Raw::text(key).py_repr(),
            keys.join(", ")
        )),
    }
}

/// The days a repayment of a loan made in `made` can fall on. Without the year
/// only a typo guard is left.
fn repayment_days(made: Option<YearOfIncome>) -> ((i64, i64), String) {
    let (first, label) = made.map_or((EARLIEST, "the years allowed".to_string()), |y| {
        (
            y.start_year,
            format!("{}, the year the loan was made, or later", y.label()),
        )
    });
    (
        (day_number(first, 7, 1), day_number(LATEST + 1, 7, 1)),
        label,
    )
}

/// The day the review speaks from. This engine reads no clock.
pub(crate) fn read_as_at(v: &Value) -> Result<Option<i64>, String> {
    let input = Raw::from_value(v);
    let raw = input.get("as_at").filter(|r| !is_unknown(Some(r)));
    raw.map(|r| parse_date(&r.py_str(), "as_at")).transpose()
}

fn read_lodgment_day(
    row: &Raw,
    at: &str,
    made: Option<YearOfIncome>,
) -> Result<Option<i64>, String> {
    let where_ = format!("{at} lodgment_day");
    let Some(raw) = row.get("lodgment_day").filter(|r| !is_unknown(Some(r))) else {
        return Ok(None);
    };
    let day = parse_date(&raw.py_str(), &where_)?;
    if let Some(made) = made {
        let (start, end) = (bounds(made).1, day_number(made.start_year + 2, 7, 1));
        if !(start..end).contains(&day) {
            return Err(format!(
                "{where_} {} is outside {} to {}, the year after the loan was made in {}. A \
                 lodgment day outside that year is not modelled.",
                civil(day),
                civil(start),
                civil(end - 1),
                made.label()
            ));
        }
    }
    Ok(Some(day))
}

/// The repayments listed, none of them after `as_at`.
fn loan_repayments(
    v: &Value,
    at: &str,
    made: Option<YearOfIncome>,
    as_at: Option<i64>,
) -> Result<Option<Repayments>, String> {
    let (days, label) = repayment_days(made);
    let repayments = match v.get("repayments") {
        Some(Value::Array(items)) => Some(read_repayments(
            items,
            &format!("{at} repayments"),
            days,
            &label,
        )?),
        _ if is_unknown(Raw::from_value(v).get("repayments")) => None,
        _ => {
            return Err(format!(
                "{at} repayments must be a list of {{\"date\", \"amount\"}} objects, or null \
                 where they are not established"
            ));
        }
    };
    if let (Some(as_at), Some((last, _))) = (as_at, repayments.iter().flatten().last())
        && *last > as_at
    {
        return Err(format!(
            "{at} repayments include {}, after as_at {}; list only those already made",
            civil(*last),
            civil(as_at)
        ));
    }
    Ok(repayments)
}

fn read_loan(v: &Value, at: &str, as_at: Option<i64>) -> Result<Loan, String> {
    known_keys(v, at, &LOAN_KEYS)?;
    let row = Raw::from_value(v);
    let facts = GateFacts::from_mapping(&row, at)?;
    if facts.loan_id.is_empty() {
        return Err(format!("{at} loan_id is required"));
    }
    let name = |key: &str| (!is_unknown(row.get(key))).then(|| text_cell(row.get(key)));
    let tristate = |key: &str| parse_tristate(row.get(key), &format!("{at} {key}"));
    let amount = optional_money(row.get("amount_of_loan"), &format!("{at} amount_of_loan"))?;
    if let Some(amount) = &amount
        && amount.equals(&d("0")).expect("finite")
    {
        return Err(format!("{at} amount_of_loan is nil; leave the loan out"));
    }
    let years_end_30_june = tristate("company_years_end_30_june")?;
    // The days a year label covers are known only where it ends on 30 June.
    let made = facts
        .year_loan_made
        .filter(|_| years_end_30_june == Some(true));
    Ok(Loan {
        company: name("company_reference"),
        borrower: name("borrower_reference"),
        years_end_30_june,
        dividend: tristate("dividend_under_s109d_apart_from_s109n")?,
        refinanced_or_extended: tristate("refinanced_or_extended")?,
        amount,
        lodgment_day: read_lodgment_day(&row, at, made)?,
        repayments: loan_repayments(v, at, made, as_at)?,
        facts,
    })
}

/// The loans, each named once and each company-year with one lodgment day.
pub(crate) fn read_loans(v: &Value, as_at: Option<i64>) -> Result<Vec<Loan>, String> {
    known_keys(v, "a constituent loan review", &INPUT_KEYS)?;
    let Some(Value::Array(items)) = v.get("constituent_loans") else {
        return Err("constituent_loans must be a list".into());
    };
    if items.is_empty() {
        return Err("constituent_loans is empty; supply at least one loan".into());
    }
    let mut loans: Vec<Loan> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let at = format!("constituent_loans[{i}]");
        let loan = read_loan(item, &at, as_at)?;
        for earlier in &loans {
            if earlier.facts.loan_id == loan.facts.loan_id {
                return Err(format!(
                    "{at} loan_id {} is already used; a loan listed twice would be counted twice",
                    Raw::text(&loan.facts.loan_id).py_repr()
                ));
            }
            if loan.company.is_some()
                && earlier.company == loan.company
                && loan.facts.year_loan_made.is_some()
                && earlier.facts.year_loan_made == loan.facts.year_loan_made
                && let (Some(a), Some(b)) = (earlier.lodgment_day, loan.lodgment_day)
                && a != b
            {
                return Err(format!(
                    "{at} lodgment_day {} differs from {} for the same company and year; a \
                     company has one lodgment day for a year of income (s 109D(6))",
                    civil(b),
                    civil(a)
                ));
            }
        }
        loans.push(loan);
    }
    Ok(loans)
}

pub(crate) fn total(
    repayments: &[(i64, Decimal)],
    days: impl std::ops::RangeBounds<i64>,
) -> Calc<Decimal> {
    repayments
        .iter()
        .filter(|(day, _)| days.contains(day))
        .try_fold(d("0.00"), |sum, (_, amount)| sum.add(amount))
}

/// s 109E(3): the amount of the loan not repaid before the lodgment day.
fn unpaid_before_lodgment(loan: &Loan) -> Calc<Option<Decimal>> {
    let (Some(amount), Some(day), Some(repayments)) =
        (&loan.amount, loan.lodgment_day, &loan.repayments)
    else {
        return Ok(None);
    };
    let left = amount.sub(&total(repayments, ..day)?)?;
    Ok(Some(if left.lt(&d("0"))? { d("0.00") } else { left }))
}

/// The years of income, from the loan year to the one reviewed and at least the
/// next, whose benchmark is above the rate supplied, with that benchmark.
fn years_below_benchmark(
    loan: &Loan,
    year: YearOfIncome,
    table: Option<&BenchmarkTable>,
    over: Option<&RateOverride>,
) -> Calc<Vec<(i64, String)>> {
    let facts = &loan.facts;
    let (Some(made), Some(supplied)) = (
        facts.year_loan_made,
        &facts.interest_rate_for_years_after_year_loan_made,
    ) else {
        return Ok(vec![]);
    };
    let mut below = Vec::new();
    for start_year in made.start_year..=year.start_year.max(made.start_year + 1) {
        let tested = YearOfIncome { start_year };
        let rate = benchmark_rate(tested, table, over);
        if let (true, Some(benchmark)) = (rate.known, &rate.rate)
            && supplied.lt(benchmark)?
        {
            let text = format!("{} ({})", tested.label(), benchmark.to_sci_string());
            below.push((start_year, text));
        }
    }
    Ok(below)
}

/// Whether the loan fails s 109N however the interest limb is read: on another
/// limb, or on a rate below the benchmark for the loan year and the next.
fn fails_s109n(loan: &Loan, gate: &GateResult, below: &[(i64, String)]) -> bool {
    let next = loan.facts.year_loan_made.map(|y| y.start_year + 1);
    // `below` runs in year order from the loan year, so only the loan year can
    // come before the next one.
    let both = below.get(1).is_some_and(|(y, _)| Some(*y) == next);
    let mut codes = gate.reason_codes.iter();
    codes.any(|c| c.ends_with("_FAIL") && c != "GATE_INTEREST_FAIL")
        || (both && loan.years_end_30_june == Some(true))
}

/// Why the loan is not a constituent loan. One reason is enough, whatever else
/// is not established.
fn left_out(
    loan: &Loan,
    gate: &GateResult,
    unpaid: Option<&Decimal>,
    fails_s109n: bool,
) -> Calc<Vec<Reason>> {
    let mut reasons = Vec::new();
    if let Some(unpaid) = unpaid
        && unpaid.equals(&d("0"))?
    {
        reasons.push(reason(
            "LEFT_OUT_REPAID_BEFORE_LODGMENT_DAY",
            "s 109E(3)(a): the repayments dated before the lodgment day fully repay this loan.",
        ));
    }
    if loan.dividend == Some(false) {
        reasons.push(reason(
            "LEFT_OUT_NO_S109D_DIVIDEND",
            "s 109E(3)(b): the operator asserts that s 109D would not treat this loan as a \
             dividend even apart from s 109N.",
        ));
    }
    // A refinanced or extended loan can fail the term limb on terms it did not
    // start with, so its gate does not decide it.
    if loan.refinanced_or_extended == Some(false) && fails_s109n {
        reasons.push(reason(
            "LEFT_OUT_NOT_ON_S109N_TERMS",
            format!(
                "s 109E(3)(b): the s 109N gate returned NOT_COMPLYING, so s 109E produces no \
                 minimum yearly repayment for this loan. Where no other Subdivision D provision \
                 applies, s 109D(1) instead treats it as a dividend in the year it was made, for \
                 the amount unpaid before the lodgment day (s 109D(1AA)). Reasons: {}",
                gate.reasons.join("; ")
            ),
        ));
    }
    Ok(reasons)
}

/// The facts of the loan that were not supplied.
fn missing_facts(loan: &Loan, as_at: Option<i64>) -> Vec<Reason> {
    let made = loan.facts.year_loan_made;
    let missing = [
        (
            loan.company.is_none(),
            "COMPANY_REFERENCE_UNKNOWN",
            "company_reference",
        ),
        (
            loan.borrower.is_none(),
            "BORROWER_REFERENCE_UNKNOWN",
            "borrower_reference",
        ),
        (as_at.is_none(), "AS_AT_UNKNOWN", "as_at"),
        (
            loan.years_end_30_june.is_none(),
            "COMPANY_YEARS_END_30_JUNE_UNKNOWN",
            "company_years_end_30_june",
        ),
        (made.is_none(), "YEAR_LOAN_MADE_UNKNOWN", "year_loan_made"),
        (
            loan.dividend.is_none(),
            "S109D_DIVIDEND_UNKNOWN",
            "dividend_under_s109d_apart_from_s109n",
        ),
        (
            loan.refinanced_or_extended.is_none(),
            "REFINANCED_OR_EXTENDED_UNKNOWN",
            "refinanced_or_extended",
        ),
        (
            loan.amount.is_none(),
            "AMOUNT_OF_LOAN_UNKNOWN",
            "amount_of_loan",
        ),
        (
            loan.lodgment_day.is_none(),
            "LODGMENT_DAY_UNKNOWN",
            "lodgment_day",
        ),
        (
            loan.repayments.is_none(),
            "REPAYMENTS_UNKNOWN",
            "repayments",
        ),
    ];
    missing
        .iter()
        .filter(|(is_missing, _, _)| *is_missing)
        .map(|(_, code, field)| reason(code, format!("{field} was not established.")))
        .collect()
}

/// Every fact still needed to place the loan.
fn unknown_facts(
    loan: &Loan,
    gate: &GateResult,
    maximum: Option<&Decimal>,
    as_at: Option<i64>,
    below: &[(i64, String)],
) -> Vec<Reason> {
    let mut reasons = missing_facts(loan, as_at);
    reasons.extend(timing_doubts(loan, as_at));
    let made = loan.facts.year_loan_made;
    if made.is_some_and(|y| y.start_year < FIRST_REVIEWABLE_YEAR) {
        reasons.push(reason(
            "LOAN_BEFORE_1998_99_UNKNOWN",
            "year_loan_made is 1997-98 or earlier. Division 7A reaches a loan made before \
             4 December 1997 only where its terms were varied on or after that day (s 109D(5)); \
             one made from that day to 30 June 1998 is under the Division directly. This engine \
             does not decide which applies.",
        ));
    }
    if loan.refinanced_or_extended == Some(true) {
        reasons.push(reason(
            "TERMS_AFTER_REFINANCING_OR_EXTENSION_UNKNOWN",
            "The loan refinanced another or was secured and extended. s 109N(3A) to (3D) can \
             reduce its maximum term, and s 109E(3A) and (3B) can make it a new amalgamated loan \
             and reduce the old one. This engine does neither; work out the amalgamated loan and \
             enter it as a register row.",
        ));
    } else if maximum.is_none() {
        reasons.push(reason(
            "MAXIMUM_TERM_UNKNOWN",
            "The security facts do not establish the maximum term under s 109N(3), so it is not \
             established which loans this one shares a maximum term with (s 109E(3)(c)).",
        ));
    }
    let limbs = gate.reason_codes.iter().cloned().zip(gate.reasons.clone());
    reasons.extend(limbs.filter(|(code, _)| !code.ends_with("_FAIL")));
    reasons.extend(interest_doubt(loan, below));
    reasons
}

/// Dates and years this engine cannot place.
fn timing_doubts(loan: &Loan, as_at: Option<i64>) -> Vec<Reason> {
    let mut reasons = Vec::new();
    if loan.years_end_30_june == Some(false) {
        reasons.push(reason(
            "SUBSTITUTED_ACCOUNTING_PERIOD_UNKNOWN",
            "A year of income of the company does not end on 30 June. This engine dates \
             repayments, interest and benchmark rates by years that start on 1 July, so it does \
             not work out this loan. Work it out by hand on the company's own years.",
        ));
    }
    if let (Some(as_at), Some(day)) = (as_at, loan.lodgment_day)
        && as_at < day
    {
        reasons.push(reason(
            "LODGMENT_DAY_TO_COME_UNKNOWN",
            format!(
                "lodgment_day {} is after as_at {}, so what is repaid before it (s 109E(3)(a)) \
                 and whether the loan is on s 109N terms by then are not established. Review the \
                 loan again once that day has come.",
                civil(day),
                civil(as_at)
            ),
        ));
    }
    reasons
}

/// s 109N(1)(b): the one rate supplied is below a benchmark it may have to meet.
fn interest_doubt(loan: &Loan, below: &[(i64, String)]) -> Option<Reason> {
    let facts = &loan.facts;
    let made = facts.year_loan_made?;
    let supplied = facts
        .interest_rate_for_years_after_year_loan_made
        .as_ref()?;
    if below.is_empty() || loan.years_end_30_june == Some(false) {
        return None;
    }
    let years: Vec<&str> = below.iter().map(|(_, text)| text.as_str()).collect();
    let next = YearOfIncome {
        start_year: made.start_year + 1,
    };
    Some(reason(
        "INTEREST_RATE_FOR_LATER_YEARS_UNKNOWN",
        format!(
            "s 109N(1)(b): the supplied rate {} is below the benchmark for {}. The ATO compares \
             the rate for each year after the loan year with that year's benchmark ('Loans by \
             private companies'); whether the loan year's benchmark decides instead is an open \
             point here. Not established: the rate payable for each year of income from {}. One \
             figure cannot show a rate that changes, so check the agreement year by year and, if \
             the loan complies, work out the amalgamated loan by hand.",
            supplied.to_sci_string(),
            years.join(", "),
            next.label()
        ),
    ))
}

pub(crate) fn assess(
    loan: Loan,
    year: YearOfIncome,
    as_at: Option<i64>,
    table: Option<&BenchmarkTable>,
    over: Option<&RateOverride>,
) -> Result<Assessed, Failure> {
    let gate = complying_loan_gate(&loan.facts, table, over)?;
    let maximum = maximum_term(&loan.facts)?
        .0
        .filter(|_| loan.refinanced_or_extended == Some(false));
    let below = years_below_benchmark(&loan, year, table, over)?;
    // Until the lodgment day a loan can be repaid or put on s 109N terms. One
    // already repaid stays repaid.
    let lodged = matches!((as_at, loan.lodgment_day), (Some(at), Some(day)) if day <= at);
    let unpaid = match unpaid_before_lodgment(&loan)? {
        Some(left) if lodged || (as_at.is_some() && left.equals(&d("0"))?) => Some(left),
        _ => None,
    };
    let fails = lodged && fails_s109n(&loan, &gate, &below);
    let left_out = left_out(&loan, &gate, unpaid.as_ref(), fails)?;
    let unknown = if left_out.is_empty() {
        unknown_facts(&loan, &gate, maximum.as_ref(), as_at, &below)
    } else {
        vec![]
    };
    Ok(Assessed {
        loan,
        gate,
        maximum,
        unpaid,
        left_out,
        unknown,
    })
}

impl Assessed {
    /// What the loan shares with its amalgamated loan; None unless it joins one.
    pub(crate) fn shared(&self) -> Option<Shared> {
        if !self.left_out.is_empty() || !self.unknown.is_empty() {
            return None;
        }
        Some(Shared {
            company: self.loan.company.clone()?,
            borrower: self.loan.borrower.clone()?,
            made: self.loan.facts.year_loan_made?,
            maximum: self.maximum.clone()?,
        })
    }

    /// Whether every established fact is consistent with this loan belonging to
    /// the amalgamated loan. For a loan that joins one, that is membership.
    pub(crate) fn may_belong(&self, to: &Shared) -> bool {
        fn agrees<T: PartialEq>(known: Option<&T>, shared: &T) -> bool {
            known.is_none_or(|k| k == shared)
        }
        let maximum = self.maximum.as_ref().map(Decimal::to_sci_string);
        self.left_out.is_empty()
            && agrees(self.loan.company.as_ref(), &to.company)
            && agrees(self.loan.borrower.as_ref(), &to.borrower)
            && agrees(self.loan.facts.year_loan_made.as_ref(), &to.made)
            && agrees(maximum.as_ref(), &to.maximum.to_sci_string())
    }

    /// Repayments that pass the amount lent, which interest may or may not explain.
    pub(crate) fn overpaid(&self) -> Calc<Option<String>> {
        let (Some(lent), Some(repayments)) = (&self.loan.amount, &self.loan.repayments) else {
            return Ok(None);
        };
        let paid = total(repayments, ..)?;
        if !paid.gt(lent)? {
            return Ok(None);
        }
        Ok(Some(format!(
            "{}: repayments of {} are recorded against the {} lent. Check that interest explains \
             the rest and that none of it repaid another loan. An excess paid before the \
             lodgment day is counted nowhere here; one paid later counts towards the whole \
             amalgamated loan (s 109E(4)).",
            self.loan.facts.loan_id,
            cents_str(&paid)?,
            cents_str(lent)?
        )))
    }

    pub(crate) fn to_json(&self, group: Option<usize>) -> Calc<Value> {
        let status = match (self.left_out.is_empty(), self.unknown.is_empty()) {
            (false, _) => "LEFT_OUT",
            (true, false) => "UNKNOWN",
            (true, true) => "JOINED",
        };
        let reasons = [&self.left_out[..], &self.unknown].concat();
        Ok(json!({
            "loan_id": self.loan.facts.loan_id,
            "status": status,
            "amalgamated_loan": group,
            "amount_unpaid_before_lodgment_day": money(self.unpaid.as_ref())?,
            "reasons": reasons.iter().map(|(_, text)| text).collect::<Vec<_>>(),
            "reason_codes": reasons.iter().map(|(code, _)| code).collect::<Vec<_>>(),
            "gate": self.gate.to_json(),
        }))
    }
}

fn money(value: Option<&Decimal>) -> Calc<Option<String>> {
    value.map(cents_str).transpose()
}
