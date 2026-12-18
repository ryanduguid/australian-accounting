// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `lease-remeasurement`: AASB 16 lessee remeasurement for a change in a CPI
//! or index (paras 27(b), 39, 42(b) and 43; compilation no. 8 of 31 December
//! 2023, F2024C00049), discounting revised remaining lease payments at the
//! unchanged original discount rate, adjusting the right-of-use asset and
//! recognising any downward excess in profit or loss.

use std::collections::BTreeMap;

use num_bigint::BigInt;
use serde_json::Value;
use serde_json::json;

use super::Arg;
use super::Result;
use super::d;
use super::date_arg;
use super::flag;
use super::income_year as label;
use super::money;
use super::refuse;
use super::result;
use super::scope;
use crate::dates;
use crate::decimal::Decimal;
use crate::decimal::Rounding;

const KIND: &str = "lease_remeasurement";
const MOST_LIFE_MONTHS: i64 = 600;
const MAX_PAYMENT_CENTS: i128 = 100_000_000_000_000;
const FREQUENCIES: [(&str, i64, i64, i64, i64); 5] = [
    ("weekly", 52, 7, 0, 2600),
    ("fortnightly", 26, 14, 0, 1300),
    ("monthly", 12, 0, 1, 600),
    ("quarterly", 4, 0, 3, 200),
    ("annual", 1, 0, 12, 50),
];
const MONTHLY: (i64, i64, i64) = (12, 0, 1);

/// Inputs for `lease-remeasurement` under AASB 16 paras 39, 42(b) and 43.
#[non_exhaustive]
pub struct LeaseRemeasurementArgs<'a> {
    /// Original periodic lease payment in AUD excluding claimable GST.
    pub payment: &'a Arg,
    /// Total number of lease payments over the term.
    pub payments: &'a Arg,
    /// Payment frequency: `weekly`, `fortnightly`, `monthly`, `quarterly` or `annual`.
    pub frequency: &'a Arg,
    /// Payment timing: `arrears` or `advance`.
    pub timing: &'a Arg,
    /// Unchanged original nominal annual discount rate (fraction from 0 to 1, at most 6dp).
    pub discount_rate: &'a Arg,
    /// Lease commencement date (`YYYY-MM-DD`) falling within `year`.
    pub commencement: &'a Arg,
    /// Whether ownership transfers to the lessee by the end of the lease term (para 32).
    pub ownership_transfers: &'a Arg,
    /// First payment number revised by the CPI or index review (from 2 to `payments`).
    pub review_period: &'a Arg,
    /// Escalation basis: `index_ratio`, `percentage_change` or `revised_payment`.
    pub basis: &'a Arg,
    /// Must be `false`; floating rate resets and modifications require a revised discount rate.
    pub floating_rate_or_modification: &'a Arg,
    /// Starting CPI or index value when `basis` is `index_ratio`.
    pub base_index: Option<&'a Arg>,
    /// Current CPI or index value when `basis` is `index_ratio`.
    pub current_index: Option<&'a Arg>,
    /// Fractional rate change when `basis` is `percentage_change`.
    pub change_rate: Option<&'a Arg>,
    /// Direct revised periodic payment in AUD when `basis` is `revised_payment`.
    pub revised_payment: Option<&'a Arg>,
    /// Optional residual value guarantee in AUD at the end of the term.
    pub residual: Option<&'a Arg>,
    /// Optional lease payments made at or before commencement in AUD.
    pub prepaid: Option<&'a Arg>,
    /// Optional lease incentives received at or before commencement in AUD.
    pub incentives: Option<&'a Arg>,
    /// Optional initial direct costs incurred at commencement in AUD.
    pub initial_direct_costs: Option<&'a Arg>,
    /// Optional restoration provision cost in AUD (AASB 16 para 24(d)).
    pub restoration: Option<&'a Arg>,
    /// Underlying asset useful life in months (required when ownership transfers or purchase option).
    pub useful_life_months: Option<&'a Arg>,
    /// Whether a purchase option is reasonably certain to be exercised (para 32); default `false`.
    pub purchase_option: Option<&'a Arg>,
    /// Income year of commencement in `YYYY-YY` form.
    pub year: &'a Arg,
    /// Explicit confirmation that the worksheet's scope applies.
    pub scope_confirmed: &'a Arg,
}

struct Terms {
    payment: i128,
    revised_payment: i128,
    count: i64,
    review_period: i64,
    freq: (i64, i64, i64),
    advance: bool,
    rate: i128,
    start: i64,
    residual: i128,
    prepaid: i128,
    incentives: i128,
    direct: i128,
    restoration: i128,
    ownership: bool,
    life: Option<i64>,
}

struct ScheduleSpec {
    from_period: i64,
    payment: i128,
    opening: i128,
    immediate_first_advance: bool,
}

struct Shape {
    freq: (i64, i64, i64),
    count: i64,
    review_period: i64,
    advance: bool,
}

struct Row {
    period: i64,
    date: i64,
    opening: i128,
    payment: i128,
    interest: i128,
}

struct RemeasurementValues {
    original_liability: i128,
    original_cost: i128,
    carrying_liability: i128,
    remeasured_liability: i128,
    liability_adj: i128,
    carrying_asset: i128,
    asset_adj: i128,
    remeasured_asset: i128,
    pl_gain: i128,
    revised_interest: i128,
}

fn fact_invalid<T>(message: impl Into<String>) -> Result<T> {
    refuse("lease_remeasurement.fact_invalid", message)
}

fn ratio(num: i128, den: i128) -> i128 {
    (2 * num + den) / (2 * den)
}

fn text(cents: i128) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let c = cents.abs();
    format!("{sign}{}.{:02}", c / 100, c % 100)
}

fn dollars(cents: i128) -> Decimal {
    d(&text(cents))
}

fn periods_after(start: i64, count: i64, freq: (i64, i64, i64)) -> i64 {
    let (_, days, months) = freq;
    if days > 0 {
        start + count * days
    } else {
        dates::add_months(start, count * months)
    }
}

fn year_starting(day: i64) -> i64 {
    let (y, m, _) = dates::to_civil(day);
    if m < 7 { y - 1 } else { y }
}

fn july(first: i64) -> i64 {
    dates::parse(&format!("{first}-07-01")).unwrap_or(0)
}

fn cents(value: Option<&Arg>) -> Result<i128> {
    let Some(value) = value else { return Ok(0) };
    let v = money(value)?.quantize(-2, Rounding::HalfUp)?;
    match v.to_string().replace('.', "").parse() {
        Ok(parsed) => Ok(parsed),
        Err(_) => fact_invalid("amount outside supported cent range."),
    }
}

fn scaled_units(
    value: &Arg,
    dp: i128,
    min_exclusive: Option<&str>,
    max: &str,
    name: &str,
) -> Result<i128> {
    let Arg::Decimal(v) = value else {
        return fact_invalid(format!("{name} must be a decimal."));
    };
    let above_min = match min_exclusive {
        Some(low) => v.gt(&d(low))?,
        None => !v.lt(&d("0"))?,
    };
    if !v.is_finite() || !above_min || v.gt(&d(max))? || v.exponent() < -dp {
        return fact_invalid(format!(
            "{name} is outside its supported range or precision."
        ));
    }
    let units = v.quantize(-dp, Rounding::HalfUp)?.to_string();
    match units.replace('.', "").parse() {
        Ok(parsed) => Ok(parsed),
        Err(_) => fact_invalid(format!("{name} outside supported range.")),
    }
}

fn reject_unused(present: bool, field: &str) -> Result<()> {
    if present {
        fact_invalid(format!("{field} does not apply to the chosen basis."))
    } else {
        Ok(())
    }
}

fn check_revised_bounds(next: i128) -> Result<i128> {
    if next <= 0 {
        return fact_invalid("The revised lease payment must be at least $0.01.");
    }
    if next > MAX_PAYMENT_CENTS {
        return fact_invalid("The revised lease payment exceeds the $1,000,000,000,000 limit.");
    }
    Ok(next)
}

fn parse_index_ratio(a: &LeaseRemeasurementArgs, original: i128) -> Result<i128> {
    reject_unused(a.change_rate.is_some(), "change_rate")?;
    reject_unused(a.revised_payment.is_some(), "revised_payment")?;
    let Some(base_arg) = a.base_index else {
        return fact_invalid("base_index is required when basis is index_ratio.");
    };
    let Some(curr_arg) = a.current_index else {
        return fact_invalid("current_index is required when basis is index_ratio.");
    };
    let base = scaled_units(base_arg, 4, Some("0"), "1e9", "base_index")?;
    let curr = scaled_units(curr_arg, 4, Some("0"), "1e9", "current_index")?;
    check_revised_bounds(ratio(original * curr, base))
}

fn parse_pct_change(a: &LeaseRemeasurementArgs, original: i128) -> Result<i128> {
    reject_unused(a.base_index.is_some(), "base_index")?;
    reject_unused(a.current_index.is_some(), "current_index")?;
    reject_unused(a.revised_payment.is_some(), "revised_payment")?;
    let Some(chg_arg) = a.change_rate else {
        return fact_invalid("change_rate is required when basis is percentage_change.");
    };
    let chg = scaled_units(chg_arg, 6, Some("-1"), "10", "change_rate")?;
    check_revised_bounds(ratio(original * (1_000_000 + chg), 1_000_000))
}

fn parse_revised_payment(a: &LeaseRemeasurementArgs, original: i128) -> Result<i128> {
    match a.basis.text() {
        Some("index_ratio") => parse_index_ratio(a, original),
        Some("percentage_change") => parse_pct_change(a, original),
        Some("revised_payment") => {
            reject_unused(a.base_index.is_some(), "base_index")?;
            reject_unused(a.current_index.is_some(), "current_index")?;
            reject_unused(a.change_rate.is_some(), "change_rate")?;
            let Some(rev_arg) = a.revised_payment else {
                return fact_invalid("revised_payment is required when basis is revised_payment.");
            };
            let next = cents(Some(rev_arg))?;
            if next <= 0 {
                return fact_invalid("revised_payment must be above 0.");
            }
            Ok(next)
        }
        _ => fact_invalid("basis must be index_ratio, percentage_change or revised_payment."),
    }
}

fn parse_shape(a: &LeaseRemeasurementArgs) -> Result<Shape> {
    let Some(&(_, per_year, days, months, most)) =
        FREQUENCIES.iter().find(|f| a.frequency.text() == Some(f.0))
    else {
        return fact_invalid(
            "frequency must be one of weekly, fortnightly, monthly, quarterly, annual.",
        );
    };
    let count = match a.payments {
        Arg::Int(n) if (2..=most).contains(n) => *n,
        _ => return fact_invalid(format!("payments must be a whole number from 2 to {most}.")),
    };
    let review_period = match a.review_period {
        Arg::Int(n) if (2..=count).contains(n) => *n,
        _ => {
            return fact_invalid(format!(
                "review_period must be a whole number from 2 to {count}."
            ));
        }
    };
    let advance = match a.timing.text() {
        Some("arrears") => false,
        Some("advance") => true,
        _ => return fact_invalid("timing must be arrears or advance."),
    };
    Ok(Shape {
        freq: (per_year, days, months),
        count,
        review_period,
        advance,
    })
}

fn parse_life(value: Option<&Arg>, ownership: bool) -> Result<Option<i64>> {
    match value {
        None if ownership => refuse(
            "lease_remeasurement.useful_life_needed",
            "With ownership transferring or a purchase option reasonably certain, the asset \
             is depreciated over its useful life (para 32): give useful_life_months.",
        ),
        None => Ok(None),
        Some(Arg::Int(n)) if (1..=MOST_LIFE_MONTHS).contains(n) => Ok(Some(*n)),
        Some(_) => fact_invalid(format!(
            "useful_life_months must be a whole number from 1 to {MOST_LIFE_MONTHS}."
        )),
    }
}

fn parse_terms(a: &LeaseRemeasurementArgs, year: &str) -> Result<Terms> {
    if flag(
        a.floating_rate_or_modification,
        "floating_rate_or_modification",
    )? {
        return refuse(
            "lease_remeasurement.discount_rate_change",
            "Floating interest rate resets, term or option reassessments and lease modifications \
             require a revised discount rate (AASB 16 paras 40, 41, 43 and 45); this worksheet \
             covers CPI or index remeasurements using the unchanged original discount rate \
             (paras 42(b) and 43).",
        );
    }
    let shape = parse_shape(a)?;
    let payment = cents(Some(a.payment))?;
    if payment <= 0 {
        return fact_invalid("payment must be above 0.");
    }
    let revised_payment = parse_revised_payment(a, payment)?;
    let rate = scaled_units(a.discount_rate, 6, None, "1", "discount_rate")?;
    let start = date_arg(a.commencement, "commencement")?;
    let expected_year: i64 = year[..4].parse().unwrap_or(0);
    if year_starting(start) != expected_year {
        return fact_invalid(format!("commencement must fall in {year}."));
    }
    let purchase_option = match a.purchase_option {
        Some(opt) => flag(opt, "purchase_option")?,
        None => false,
    };
    let ownership = flag(a.ownership_transfers, "ownership_transfers")? || purchase_option;
    Ok(Terms {
        payment,
        revised_payment,
        count: shape.count,
        review_period: shape.review_period,
        freq: shape.freq,
        advance: shape.advance,
        rate,
        start,
        residual: cents(a.residual)?,
        prepaid: cents(a.prepaid)?,
        incentives: cents(a.incentives)?,
        direct: cents(a.initial_direct_costs)?,
        restoration: cents(a.restoration)?,
        ownership,
        life: parse_life(a.useful_life_months, ownership)?,
    })
}

fn present_value(t: &Terms, payment: i128, count: i64) -> i128 {
    let n = u32::try_from(count).unwrap_or(0);
    if t.rate == 0 {
        return payment * i128::from(count) + t.residual;
    }
    let den = BigInt::from(t.freq.0) * BigInt::from(1_000_000);
    let num = BigInt::from(t.rate);
    let k = if t.advance { &den + &num } else { den.clone() };
    let growth = (&den + &num).pow(n);
    let scale = den.pow(n);
    let worth =
        BigInt::from(payment) * k * (&growth - &scale) + BigInt::from(t.residual) * &scale * &num;
    let under = num * growth;
    let two = BigInt::from(2);
    let amount: BigInt = (&two * worth + &under) / (two * under);
    i128::try_from(amount).unwrap_or(0)
}

fn build_rows(t: &Terms, spec: &ScheduleSpec) -> Result<Vec<Row>> {
    let den = i128::from(t.freq.0) * 1_000_000;
    let last = if t.advance && t.residual > 0 {
        t.count + 1
    } else {
        t.count
    };
    let mut balance = spec.opening;
    let mut out = Vec::new();
    for period in spec.from_period..=last {
        let regular = if period <= t.count { spec.payment } else { 0 };
        let paid = regular + if period == last { t.residual } else { 0 };
        let interest = if spec.immediate_first_advance && period == spec.from_period {
            0
        } else if period == last {
            paid - balance
        } else {
            ratio(balance * t.rate, den)
        };
        let closing = balance + interest - paid;
        if interest < 0 || closing < 0 {
            return refuse(
                "lease_remeasurement.rounding_negative",
                "Rounding each period's interest to the cent leaves a negative balance or \
                 last-period interest; use a larger payment or fewer remaining payments.",
            );
        }
        let at = if t.advance { period - 1 } else { period };
        out.push(Row {
            period,
            date: periods_after(t.start, at, t.freq),
            opening: balance,
            payment: paid,
            interest,
        });
        balance = closing;
    }
    Ok(out)
}

fn carrying_asset_at(t: &Terms, cost: i128, remeasure_date: i64, end: i64) -> i128 {
    let Some(total_months) = t
        .life
        .filter(|&months| t.ownership || periods_after(t.start, months, MONTHLY) < end)
    else {
        return cost - ratio(cost * i128::from(t.review_period - 1), i128::from(t.count));
    };
    let mut accumulated = 0_i128;
    for m in 1..=total_months {
        let from = periods_after(t.start, m - 1, MONTHLY);
        if from >= remeasure_date {
            break;
        }
        let to = periods_after(t.start, m, MONTHLY);
        let share = ratio(cost * i128::from(m), i128::from(total_months))
            - ratio(cost * i128::from(m - 1), i128::from(total_months));
        accumulated += if to <= remeasure_date {
            share
        } else {
            ratio(
                share * i128::from(remeasure_date - from),
                i128::from(to - from),
            )
        };
    }
    cost - accumulated
}

fn remeasurement_journal(liability_adj: i128, asset_adj: i128, pl_gain: i128) -> Vec<Value> {
    if liability_adj == 0 {
        return vec![json!({
            "entry": "No remeasurement adjustment (liability unchanged)",
            "amount": "0.00"
        })];
    }
    if liability_adj > 0 {
        return vec![
            json!({"entry": "Debit right-of-use asset", "amount": text(asset_adj)}),
            json!({"entry": "Credit lease liability", "amount": text(liability_adj)}),
        ];
    }
    let mut out = vec![json!({
        "entry": "Debit lease liability",
        "amount": text(-liability_adj)
    })];
    if asset_adj < 0 {
        out.push(json!({
            "entry": "Credit right-of-use asset",
            "amount": text(-asset_adj)
        }));
    }
    if pl_gain > 0 {
        out.push(json!({
            "entry": "Credit profit or loss (remeasurement gain, AASB 16 para 39)",
            "amount": text(pl_gain)
        }));
    }
    out
}

fn spread(years: &mut BTreeMap<i64, i128>, from: i64, to: i64, amount: i128) {
    let cut = july(year_starting(to - 1));
    let before = if cut > from && cut < to {
        ratio(amount * i128::from(cut - from), i128::from(to - from))
    } else {
        amount
    };
    *years.entry(year_starting(from)).or_default() += before;
    if before != amount {
        *years.entry(year_starting(cut)).or_default() += amount - before;
    }
}

fn revised_schedule_json(rows: &[Row], count: i64) -> Vec<Value> {
    rows.iter()
        .map(|r| {
            json!({
                "payment": if r.period > count {
                    "residual".into()
                } else {
                    r.period.to_string()
                },
                "date": dates::format(r.date),
                "opening": text(r.opening),
                "paid": text(r.payment),
                "interest": text(r.interest),
                "principal": text(r.payment - r.interest),
                "closing": text(r.opening + r.interest - r.payment)
            })
        })
        .collect()
}

fn post_review_interest_by_year(t: &Terms, rows: &[Row]) -> BTreeMap<i64, i128> {
    let mut years = BTreeMap::new();
    for row in rows.iter().filter(|r| r.interest != 0) {
        let back = if t.advance {
            row.period - 2
        } else {
            row.period - 1
        };
        spread(
            &mut years,
            periods_after(t.start, back, t.freq),
            row.date,
            row.interest,
        );
    }
    years
}

fn carrying_liability_at_review(t: &Terms, original_liability: i128) -> Result<i128> {
    let first_period = if t.advance { 2 } else { 1 };
    let base_rows = build_rows(
        t,
        &ScheduleSpec {
            from_period: first_period,
            payment: t.payment,
            opening: original_liability,
            immediate_first_advance: false,
        },
    )?;
    let Ok(offset) = usize::try_from(t.review_period - first_period) else {
        return fact_invalid("invalid review_period offset.");
    };
    let target_row = &base_rows[offset];
    Ok(target_row.opening + if t.advance { target_row.interest } else { 0 })
}

fn compute_remeasurement(
    year: &str,
    t: &Terms,
    original_liability: i128,
    original_cost: i128,
) -> Result<Value> {
    let carrying_liability = carrying_liability_at_review(t, original_liability)?;
    let remaining = t.count - t.review_period + 1;
    let remeasured_liability = present_value(t, t.revised_payment, remaining);
    let end = periods_after(t.start, t.count, t.freq);
    let remeasure_date = periods_after(t.start, t.review_period - 1, t.freq);
    let carrying_asset = carrying_asset_at(t, original_cost, remeasure_date, end);
    let liability_adj = remeasured_liability - carrying_liability;
    let (asset_adj, pl_gain) = if liability_adj < 0 && -liability_adj > carrying_asset {
        (-carrying_asset, -liability_adj - carrying_asset)
    } else {
        (liability_adj, 0)
    };
    let revised_rows = build_rows(
        t,
        &ScheduleSpec {
            from_period: t.review_period,
            payment: t.revised_payment,
            opening: remeasured_liability,
            immediate_first_advance: t.advance,
        },
    )?;
    let vals = RemeasurementValues {
        original_liability,
        original_cost,
        carrying_liability,
        remeasured_liability,
        liability_adj,
        carrying_asset,
        asset_adj,
        remeasured_asset: carrying_asset + asset_adj,
        pl_gain,
        revised_interest: revised_rows.iter().map(|r| r.interest).sum(),
    };
    let interest_by_year = post_review_interest_by_year(t, &revised_rows);
    build_output(
        year,
        t,
        remeasure_date,
        remaining,
        &vals,
        &revised_rows,
        &interest_by_year,
    )
}

/// Evaluates an AASB 16 CPI or index lease remeasurement at the unchanged
/// original discount rate (paras 27(b), 39, 42(b) and 43).
pub fn lease_remeasurement(a: &LeaseRemeasurementArgs) -> Result<Value> {
    let year = scope(a.scope_confirmed, a.year, KIND)?;
    let t = parse_terms(a, &year)?;
    let at_start_payment = if t.advance { t.payment } else { 0 };
    let original_liability = present_value(&t, t.payment, t.count) - at_start_payment;
    let at_start = t.prepaid + at_start_payment + t.direct - t.incentives;
    let original_cost = original_liability + at_start + t.restoration;
    if original_cost <= 0 {
        return refuse(
            "lease_remeasurement.cost_nil",
            "The incentives received are as much as the rest of the right-of-use asset's cost, \
             which leaves it nothing to depreciate.",
        );
    }
    compute_remeasurement(&year, &t, original_liability, original_cost)
}

fn build_output(
    year: &str,
    t: &Terms,
    remeasure_date: i64,
    remaining: i64,
    vals: &RemeasurementValues,
    revised_rows: &[Row],
    interest_by_year: &BTreeMap<i64, i128>,
) -> Result<Value> {
    let amounts = vec![
        ("original_lease_liability", dollars(vals.original_liability)),
        ("original_right_of_use_asset", dollars(vals.original_cost)),
        ("carrying_lease_liability", dollars(vals.carrying_liability)),
        (
            "remeasured_lease_liability",
            dollars(vals.remeasured_liability),
        ),
        ("liability_adjustment", dollars(vals.liability_adj)),
        ("carrying_right_of_use_asset", dollars(vals.carrying_asset)),
        ("right_of_use_asset_adjustment", dollars(vals.asset_adj)),
        (
            "remeasured_right_of_use_asset",
            dollars(vals.remeasured_asset),
        ),
        ("profit_or_loss_gain", dollars(vals.pl_gain)),
        ("revised_payment", dollars(t.revised_payment)),
        ("remaining_interest", dollars(vals.revised_interest)),
    ];
    let rate_str = format!("{}.{:06}", t.rate / 1_000_000, t.rate % 1_000_000);
    let mut out = result(
        KIND,
        year,
        amounts,
        vec![("unchanged_discount_rate".into(), rate_str)],
    )?;
    out["remeasurement_date"] = json!(dates::format(remeasure_date));
    out["review_period"] = json!(t.review_period);
    out["remaining_payments"] = json!(remaining);
    out["journal"] = Value::Array(remeasurement_journal(
        vals.liability_adj,
        vals.asset_adj,
        vals.pl_gain,
    ));
    out["revised_schedule"] = Value::Array(revised_schedule_json(revised_rows, t.count));
    out["post_review_interest_by_year"] = json!(
        interest_by_year
            .iter()
            .map(|(y, amt)| json!({"year": label(*y), "interest": text(*amt)}))
            .collect::<Vec<_>>()
    );
    Ok(out)
}
