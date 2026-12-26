// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Reading the constituent loans and the operator's facts about them, for
//! `constituents` to test. A blank fact is kept as unknown.

use serde_json::Value;

use crate::decimal::Decimal;
use crate::facts::{is_unknown, optional_money, parse_tristate, text_cell};
use crate::gate::GateFacts;
use crate::money::d;
use crate::raw::Raw;
use crate::rollforward::{bounds, civil, day_number, parse_date, read_repayments};
use crate::years::{EARLIEST, LATEST, YearOfIncome};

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

/// Refuses 2 answers on one company's years that cannot both hold. An answer
/// covers the loan year to the year reviewed, so `true` for a loan rules out
/// `false` for one made between them. `false` for an earlier loan alone can be
/// a company that moved to 30 June.
fn one_set_of_years(a: &Loan, b: &Loan, year: YearOfIncome) -> Result<(), String> {
    for (yes, no) in [(a, b), (b, a)] {
        if a.company.is_some()
            && a.company == b.company
            && yes.years_end_30_june == Some(true)
            && no.years_end_30_june == Some(false)
            && let (Some(from), Some(later)) = (yes.facts.year_loan_made, no.facts.year_loan_made)
            && from <= later
            && later <= year
        {
            return Err(format!(
                "Which years of income of the company end on 30 June? company_years_end_30_june \
                 is true for {}, made in {}, so every year from then to the year reviewed ends that day, and false \
                 for {}, made in {}. Answer false for each loan where a year in that span ends \
                 on another day.",
                Raw::text(&yes.facts.loan_id).py_repr(),
                from.label(),
                Raw::text(&no.facts.loan_id).py_repr(),
                later.label()
            ));
        }
    }
    Ok(())
}

/// The loans, each named once and each company-year with one lodgment day.
pub(crate) fn read_loans(
    v: &Value,
    year: YearOfIncome,
    as_at: Option<i64>,
) -> Result<Vec<Loan>, String> {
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
            one_set_of_years(earlier, &loan, year)?;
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
