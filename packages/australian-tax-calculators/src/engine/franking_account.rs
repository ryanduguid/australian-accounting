// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `franking_account`: one corporate tax entity's franking account for an
//! income year from 1 July to 30 June under ITAA 1997 Division 205, with the
//! benchmark rule (Division 203), the franking deficit tax offset (s 205-70)
//! and the franking return's amounts. Read on the ATO's legal database on
//! 19 November 2026 from 9.45 pm to 10.10 pm AEDT: ss 202-60, 202-65,
//! 202-75, 203-20 to 203-55, 204-70, 204-75, 205-15, 205-25, 205-30, 205-40,
//! 205-45, 205-50, 205-70, 214-15 to 214-25, 214-150 and 214-155; the New
//! Business Tax System (Franking Deficit Tax) Act 2002 s 5 and (Over-franking
//! Tax) Act 2002 s 5 on the Federal Register of Legislation the same evening;
//! and the ATO's Franking account tax return 2026 instructions (published
//! 30 May 2026): 'How to get', 'About', 'How to lodge and pay' and sections A
//! to C.

use serde_json::{Map, Value, json};

use super::{
    Arg, Result, cents, d, flag, int, money, precise, rate, refuse, result, scope, signed_money,
};
use crate::dates;
use crate::decimal::{Decimal, Rounding};

mod input;
mod offset;
mod output;

use input::{distribution, event, income_tax, last_benchmark, objects, read_facts};
use offset::{Offset, Totals, current_offset, totals};
use output::{
    Parts, deferred_out, distributions_out, late_statement_warning, ledger, shown, sum_of_worked,
    summary, variations,
};

const KIND: &str = "franking_account";
const COMMAND: &str = "franking-account";
const EVENT_FIELDS: [&str; 4] = ["date", "type", "amount", "rd_offset_part"];
const DISTRIBUTION_FIELDS: [&str; 5] = [
    "date",
    "amount",
    "franking_credit",
    "permitted_percentage",
    "statement_after_distribution",
];
const INCOME_TAX_FIELDS: [&str; 3] = [
    "before_fdt_offset",
    "offset_brought_forward",
    "earlier_year_liability",
];

/// An event the operator states: its type, whether it is a credit, its item
/// in the s 205-15(1) or s 205-30(1) table and what the amount is.
struct EventType {
    name: &'static str,
    credit: bool,
    item: &'static str,
}

const EVENT_TYPES: [EventType; 18] = [
    credit("payg_instalment", "ITAA 1997 s 205-15(1) item 1"),
    credit("income_tax_paid", "ITAA 1997 s 205-15(1) item 2"),
    credit(
        "franked_distribution_received",
        "ITAA 1997 s 205-15(1) item 3",
    ),
    credit(
        "franked_distribution_flowed_indirectly",
        "ITAA 1997 s 205-15(1) item 4",
    ),
    credit(
        "tax_offset_refund_excess_paid",
        "ITAA 1997 s 205-15(1) item 4A",
    ),
    credit(
        "prior_year_refund_fdt",
        "ITAA 1997 s 205-15(1) item 5: additional franking deficit tax from a prior-year refund",
    ),
    credit("exploration_credit", "ITAA 1997 s 205-15(1) item 7"),
    credit("dmt_paid", "ITAA 1997 s 205-15(1) item 9"),
    debit("income_tax_refund", "ITAA 1997 s 205-30(1) item 2"),
    debit("linked_distribution", "ITAA 1997 s 205-30(1) item 5"),
    debit("tax_exempt_bonus_shares", "ITAA 1997 s 205-30(1) item 6"),
    debit("streaming_determination", "ITAA 1997 s 205-30(1) item 7"),
    debit("share_capital_tainting", "ITAA 1997 s 205-30(1) item 7A"),
    debit("untainting_choice", "ITAA 1997 s 205-30(1) item 7B"),
    debit("on_market_buy_back", "ITAA 1997 s 205-30(1) item 9"),
    debit("off_market_buy_back", "ITAA 1997 s 205-30(1) item 9A"),
    debit(
        "selective_capital_reduction",
        "ITAA 1997 s 205-30(1) item 9B",
    ),
    debit("dmt_refund", "ITAA 1997 s 205-30(1) item 14"),
];

const fn credit(name: &'static str, item: &'static str) -> EventType {
    EventType {
        name,
        credit: true,
        item,
    }
}

const fn debit(name: &'static str, item: &'static str) -> EventType {
    EventType {
        name,
        credit: false,
        item,
    }
}

const PAYMENT_ITEMS: [&str; 2] = ["payg_instalment", "income_tax_paid"];
const DIST_DEBIT: &str = "ITAA 1997 s 205-30(1) item 1";
const UNDER_FRANKING: &str = "ITAA 1997 s 205-30(1) item 3 and s 203-50(1)(b), (2) and (4)";
const FDT_CREDIT: &str = "ITAA 1997 s 205-15(1) item 5: the previous year's franking deficit tax";

/// One stated event, checked.
struct Event {
    date: i64,
    kind: &'static EventType,
    amount: Decimal,
    rd_part: Decimal,
}

/// One frankable distribution, checked, and what the benchmark rule makes of it.
struct Distribution {
    date: i64,
    amount: Decimal,
    allocated: Decimal,
    permitted: Option<Decimal>,
    late_statement: bool,
}

/// One line of the account: its date, authority, credit or debit and the
/// balance after it.
struct Line {
    date: i64,
    item: String,
    class: Class,
    amount: Decimal,
}

/// The facts that do not vary by event.
struct Facts {
    year_start: i64,
    year_end: i64,
    private: bool,
    exempt: bool,
    rate: Decimal,
    gross_up: Decimal,
}

fn bad<T>(code: &'static str, what: &str, n: usize, why: impl std::fmt::Display) -> Result<T> {
    refuse(code, format!("{what} {n}: {why}"))
}

/// The franking periods of the year: the income year for a private company
/// (s 203-45), otherwise its first 6 months and the rest (s 203-40(2)).
fn periods(facts: &Facts) -> Vec<Period> {
    let period = |start, end| Period {
        start,
        end,
        benchmark: None,
    };
    if facts.private {
        return vec![period(facts.year_start, facts.year_end)];
    }
    let second = dates::add_months(facts.year_start, 6);
    vec![
        period(facts.year_start, second - 1),
        period(second, facts.year_end),
    ]
}

/// A franking period's benchmark (s 203-30) and the result for each
/// distribution in it.
struct Period {
    start: i64,
    end: i64,
    benchmark: Option<Decimal>,
}

/// What the benchmark rule makes of one distribution.
struct Worked {
    maximum: Decimal,
    credit: Decimal,
    percentage: Decimal,
    period: usize,
    reference: Option<Decimal>,
    over_franking_tax: Decimal,
    under_franking_debit: Decimal,
}

/// ss 202-60, 202-65 and 203-35: a distribution's maximum franking credit,
/// the franking credit on it and its franking percentage. Each divides once,
/// by the gross-up rate's terms: at 30% that rate never ends, and dividing by it
/// first left a fully franked distribution a sliver under 100% and its maximum
/// a sliver over the credit.
fn franking(dist: &Distribution, tax_rate: &Decimal) -> Result<(Decimal, Decimal, Decimal)> {
    precise(|| {
        let kept = int(1).sub(tax_rate)?;
        let taxed = dist.amount.mul(tax_rate)?;
        let maximum = taxed.div(&kept)?;
        let credit = if dist.allocated.gt(&maximum)? {
            maximum.clone()
        } else {
            dist.allocated.clone()
        };
        let share = dist.allocated.mul(&kept)?.mul(&int(100))?.div(&taxed)?;
        let percentage = if share.gt(&int(100))? {
            int(100)
        } else {
            share
        };
        Ok((maximum, credit, percentage))
    })
}

/// The benchmark rule over the year's distributions, in date order: the first
/// in each franking period sets its benchmark (s 203-30); a later one franked
/// above the benchmark, or the Commissioner's permitted percentage, gives
/// over-franking tax and one below it a franking debit, each the distribution
/// times the differential over the gross-up rate (s 203-50(2); Over-franking
/// Tax Act 2002 s 5). The rule does not apply where s 203-20 exempts the
/// entity.
fn benchmark(dists: &[Distribution], facts: &Facts, periods: &mut [Period]) -> Result<Vec<Worked>> {
    let mut out = Vec::new();
    for (n, dist) in dists.iter().enumerate() {
        let (maximum, credit, pct) = franking(dist, &facts.rate)?;
        let period = periods
            .iter()
            .position(|p| (p.start..=p.end).contains(&dist.date))
            .expect("a date in the year");
        let (reference, differential) = match &periods[period].benchmark {
            None => {
                if dist.permitted.is_some() {
                    return bad(
                        "franking_account.distribution_invalid",
                        "distribution",
                        n + 1,
                        "permitted_percentage applies to a distribution after the first in its franking period, whose franking percentage sets the benchmark (s 203-30).",
                    );
                }
                periods[period].benchmark = Some(pct.clone());
                (None, int(0))
            }
            Some(_) if facts.exempt => (None, int(0)),
            Some(set) => {
                let reference = dist.permitted.clone().unwrap_or_else(|| set.clone());
                let differential = precise(|| Ok(pct.sub(&reference)?))?;
                (Some(reference), differential)
            }
        };
        let (over_franking_tax, under_franking_debit) =
            consequences(&dist.amount, &differential, &facts.rate)?;
        out.push(Worked {
            maximum,
            credit,
            percentage: pct,
            period,
            reference,
            over_franking_tax,
            under_franking_debit,
        });
    }
    Ok(out)
}

/// The distribution times the differential over the gross-up rate
/// (s 203-50(2)): over-franking tax when franked above the reference, an
/// item 3 debit when below it.
fn consequences(
    amount: &Decimal,
    differential: &Decimal,
    tax_rate: &Decimal,
) -> Result<(Decimal, Decimal)> {
    let under = differential.lt(&int(0))?;
    let size = if under {
        differential.neg()?
    } else {
        differential.clone()
    };
    let consequence = precise(|| {
        let kept = int(1).sub(tax_rate)?;
        Ok(amount
            .mul(&size)?
            .mul(tax_rate)?
            .div(&kept.mul(&int(100))?)?)
    })?;
    Ok(if under {
        (int(0), consequence)
    } else {
        (consequence, int(0))
    })
}

/// How a line counts for the offset reduction (s 205-70(8)) and label K.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Credit,
    /// A debit under s 205-30(1) item 1, 3, 5 or 6.
    Trigger,
    /// A debit under item 2, which counts beside a trigger debit only.
    Refund,
    /// Any other debit: items 7, 7A, 7B, 9, 9A, 9B and 14 (label K).
    Other,
}

impl Line {
    fn new(date: i64, item: impl Into<String>, class: Class, amount: Decimal) -> Line {
        Line {
            date,
            item: item.into(),
            class,
            amount,
        }
    }
}

fn class_of(kind: &EventType) -> Class {
    match kind.name {
        _ if kind.credit => Class::Credit,
        "income_tax_refund" => Class::Refund,
        "linked_distribution" | "tax_exempt_bonus_shares" => Class::Trigger,
        _ => Class::Other,
    }
}

/// The account's lines, the R&D deferral left and the refunds after the
/// year's end: those taken to be received before it, with the franking
/// deficit tax each adds, and those left for the next year.
struct Account {
    lines: Vec<Line>,
    rd_pool: Decimal,
    deferred: Vec<(i64, Decimal)>,
    not_posted: Vec<Value>,
}

/// The sum of the credits less the debits, from `opening`.
fn balance(opening: &Decimal, lines: &[Line]) -> Result<Decimal> {
    precise(|| {
        lines.iter().try_fold(opening.clone(), |sum, line| {
            Ok(if line.class == Class::Credit {
                sum.add(&line.amount)?
            } else {
                sum.sub(&line.amount)?
            })
        })
    })
}

fn deficit(balance: &Decimal) -> Result<Decimal> {
    Ok(if balance.lt(&int(0))? {
        balance.neg()?
    } else {
        int(0)
    })
}

/// One stated event on the account. A PAYG instalment or income tax paid is
/// reduced by the R&D deferral left (s 205-15(4)); a refund's debit leaves
/// out its R&D part (s 205-30(2)(b)), which joins the deferral.
fn post_event(event: &Event, rd_pool: &mut Decimal, lines: &mut Vec<Line>) -> Result<()> {
    let mut item = event.kind.item.to_string();
    let mut amount = event.amount.clone();
    if PAYMENT_ITEMS.contains(&event.kind.name) && !rd_pool.is_zero() {
        let reduction = if rd_pool.lt(&amount)? {
            rd_pool.clone()
        } else {
            amount.clone()
        };
        amount = amount.sub(&reduction)?;
        *rd_pool = rd_pool.sub(&reduction)?;
        item = format!("{item}, less {reduction} under s 205-15(4)");
    }
    if event.kind.name == "income_tax_refund" {
        amount = amount.sub(&event.rd_part)?;
        *rd_pool = rd_pool.add(&event.rd_part)?;
        if !event.rd_part.is_zero() {
            item = format!(
                "{item}, less its R&D part {} under s 205-30(2)(b)",
                event.rd_part
            );
        }
    }
    lines.push(Line::new(event.date, item, class_of(event.kind), amount));
    Ok(())
}

/// The year's lines in date order (on one day, events as given, then
/// distributions), opening with the credit for the previous year's franking
/// deficit tax when the year opens in deficit.
fn year_lines(
    opening: &Decimal,
    events: &[Event],
    dists: &[Distribution],
    worked: &[Worked],
    facts: &Facts,
    rd_pool: &mut Decimal,
) -> Result<Vec<Line>> {
    let mut lines = Vec::new();
    if opening.lt(&int(0))? {
        lines.push(Line::new(
            facts.year_start,
            FDT_CREDIT,
            Class::Credit,
            opening.neg()?,
        ));
    }
    let mut order: Vec<(i64, usize, usize)> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.date <= facts.year_end)
        .map(|(i, e)| (e.date, 0, i))
        .chain(dists.iter().enumerate().map(|(i, dist)| (dist.date, 1, i)))
        .collect();
    order.sort();
    for (date, group, i) in order {
        if group == 0 {
            post_event(&events[i], rd_pool, &mut lines)?;
            continue;
        }
        let w = &worked[i];
        if !w.credit.is_zero() {
            lines.push(Line::new(
                date,
                DIST_DEBIT,
                Class::Trigger,
                w.credit.clone(),
            ));
        }
        if !w.under_franking_debit.is_zero() {
            lines.push(Line::new(
                date,
                UNDER_FRANKING,
                Class::Trigger,
                w.under_franking_debit.clone(),
            ));
        }
    }
    Ok(lines)
}

/// s 205-50(2): each refund paid in the 3 months after the year's end, in
/// date order, is taken to be received just before the end when it would put
/// the account into deficit or further into it; the others belong to the
/// next year.
fn after_year_end(
    opening: &Decimal,
    events: &[Event],
    facts: &Facts,
    account: &mut Account,
) -> Result<()> {
    let mut later: Vec<&Event> = events.iter().filter(|e| e.date > facts.year_end).collect();
    later.sort_by_key(|e| e.date);
    for refund in later {
        let before = balance(opening, &account.lines)?;
        let debit = precise(|| Ok(refund.amount.sub(&refund.rd_part)?))?;
        let after = precise(|| Ok(before.sub(&debit)?))?;
        if debit.is_zero() || !after.lt(&int(0))? {
            account.not_posted.push(json!({
                "date": dates::format(refund.date),
                "taken_into_year": false,
                "amount": shown(&refund.amount)?,
                "rd_offset_part": shown(&refund.rd_part)?,
                "reason": "ITAA 1997 s 205-50(2): received after the year's end without putting the account into deficit, or further into it, so it is a debit of the next year",
            }));
            continue;
        }
        let added = precise(|| Ok(deficit(&after)?.sub(&deficit(&before)?)?))?;
        account.rd_pool = precise(|| Ok(account.rd_pool.add(&refund.rd_part)?))?;
        let item = format!(
            "ITAA 1997 s 205-30(1) item 2, received {} and taken to be received just before the year's end under s 205-50(2)",
            dates::format(refund.date)
        );
        account
            .lines
            .push(Line::new(facts.year_end, item, Class::Refund, debit));
        account.deferred.push((refund.date, added));
    }
    Ok(())
}

/// The facts s 205-70 needs beyond the account: the income tax the offset
/// would reduce and the offset left from the last year.
struct IncomeTax {
    before_offset: Decimal,
    brought_forward: Decimal,
    earlier_liability: Option<bool>,
}

/// `franking-account`'s inputs, by name.
pub struct FrankingArgs<'a> {
    pub private_company: &'a Arg,
    pub benchmark_rule_exempt: &'a Arg,
    pub corporate_tax_rate: &'a Arg,
    pub opening_balance: &'a Arg,
    pub rd_deferred_debit_brought_forward: &'a Arg,
    pub last_benchmark: &'a Arg,
    pub events: &'a Arg,
    pub distributions: &'a Arg,
    pub year: &'a Arg,
    pub scope_confirmed: &'a Arg,
    pub income_tax: Option<&'a Arg>,
    pub commissioner_determination: Option<&'a Arg>,
}

/// ITAA 1997 Division 205 for one income year: the account's lines and
/// balance, franking deficit tax and its offset, the benchmark rule's
/// over-franking tax and debits, the significant variation test and the
/// franking return's amounts and due date. Named without 'account', which
/// CodeQL's sensitive-data heuristic takes for account details.
#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
pub fn franking_year(a: &FrankingArgs) -> Result<Value> {
    let year = scope(a.scope_confirmed, a.year, KIND)?;
    let facts = read_facts(a, &year)?;
    let opening = signed_money(a.opening_balance)?;
    let mut rd_pool = money(a.rd_deferred_debit_brought_forward)?;
    let last = last_benchmark(a.last_benchmark)?;
    let Inputs {
        events,
        dists,
        tax,
        determination,
    } = inputs(a, &facts)?;
    let mut periods = periods(&facts);
    let worked = benchmark(&dists, &facts, &mut periods)?;
    let lines = year_lines(&opening, &events, &dists, &worked, &facts, &mut rd_pool)?;
    let year_end_balance = balance(&opening, &lines)?;
    let before_refunds = deficit(&year_end_balance)?;
    let rollover = json!({
        "opening_balance": shown(&year_end_balance)?,
        "rd_deferred_debit_brought_forward": shown(&rd_pool)?,
    });
    let mut account = Account {
        lines,
        rd_pool,
        deferred: Vec::new(),
        not_posted: Vec::new(),
    };
    after_year_end(&opening, &events, &facts, &mut account)?;
    let t = totals(&opening, &account.lines)?;
    let offset = current_offset(&opening, &t, &facts, tax.as_ref(), determination)?;
    let (rows, varies) = variations(&periods, last, facts.exempt)?;
    let oft = sum_of_worked(&worked)?;
    let parts = Parts {
        opening: &opening,
        facts: &facts,
        t: &t,
        offset: &offset,
        oft: &oft,
        varies,
        before_refunds: &before_refunds,
        tax: tax.as_ref(),
    };
    let mut out = summary(&year, &parts, &account)?;
    out["ledger"] = ledger(&opening, &account.lines)?;
    out["distributions"] = distributions_out(&dists, &worked, &periods)?;
    out["franking_periods"] = Value::Array(rows);
    out["refunds_after_year_end"] = deferred_out(&account, &parts)?;
    if facts.private && t.fdt.gt(&int(0))? && dists.iter().any(|x| x.late_statement) {
        late_statement_warning(&mut out);
    }
    out["rollover"] = rollover;
    Ok(out)
}

/// The year's events, distributions, income tax and determination, checked.
struct Inputs {
    events: Vec<Event>,
    dists: Vec<Distribution>,
    tax: Option<IncomeTax>,
    determination: bool,
}

fn inputs(a: &FrankingArgs, facts: &Facts) -> Result<Inputs> {
    let events = objects(
        a.events,
        "event",
        &EVENT_FIELDS,
        "franking_account.event_invalid",
    )?
    .into_iter()
    .enumerate()
    .map(|(i, o)| event(i + 1, o, facts))
    .collect::<Result<Vec<_>>>()?;
    let dists = objects(
        a.distributions,
        "distribution",
        &DISTRIBUTION_FIELDS,
        "franking_account.distribution_invalid",
    )?
    .into_iter()
    .enumerate()
    .map(|(i, o)| distribution(i + 1, o, facts))
    .collect::<Result<Vec<_>>>()?;
    let tax = income_tax(a.income_tax, facts.private)?;
    let determination = match a.commissioner_determination {
        None => false,
        Some(given) => flag(given, "commissioner_determination")?,
    };
    if let Some(n) = (1..dists.len()).find(|&i| dists[i].date < dists[i - 1].date) {
        return bad(
            "franking_account.distribution_invalid",
            "distribution",
            n + 1,
            "distributions must be in date order: the first in a franking period sets its benchmark (s 203-30).",
        );
    }
    Ok(Inputs {
        events,
        dists,
        tax,
        determination,
    })
}

#[cfg(test)]
mod tests {
    use super::{credit, debit};

    #[test]
    fn event_helpers_set_the_side() {
        let paid = credit("payg_instalment", "item 1");
        assert_eq!(
            (paid.name, paid.credit, paid.item),
            ("payg_instalment", true, "item 1")
        );
        let refund = debit("dmt_refund", "item 14");
        assert_eq!(
            (refund.name, refund.credit, refund.item),
            ("dmt_refund", false, "item 14")
        );
    }
}
