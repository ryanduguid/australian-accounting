// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `lease-remeasurement`: AASB 16 lessee remeasurement for a change in a CPI
//! or index (paras 27(b), 39, 42(b) and 43; compilation no. 8 of 31 December
//! 2023, F2024C00049), discounting revised remaining lease payments at the
//! unchanged original discount rate, adjusting the right-of-use asset and
//! recognising any downward excess in profit or loss.

use serde_json::Value;

use super::Arg;
use super::Result;
use super::d;
use super::date_arg;
use super::flag;
use super::lessee_lease::{FREQUENCIES, MOST_LIFE_MONTHS, cents, ratio, year_starting};
use super::refuse;
use super::scope;
use crate::decimal::Rounding;

pub(super) const KIND: &str = "lease_remeasurement";
const MAX_PAYMENT_CENTS: i128 = 100_000_000_000_000;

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

pub(super) struct Terms {
    pub(super) payment: i128,
    pub(super) revised_payment: i128,
    pub(super) count: i64,
    pub(super) review_period: i64,
    pub(super) freq: (i64, i64, i64),
    pub(super) advance: bool,
    pub(super) rate: i128,
    pub(super) start: i64,
    pub(super) residual: i128,
    pub(super) prepaid: i128,
    pub(super) incentives: i128,
    pub(super) direct: i128,
    pub(super) restoration: i128,
    pub(super) ownership: bool,
    pub(super) life: Option<i64>,
}

struct Shape {
    freq: (i64, i64, i64),
    count: i64,
    review_period: i64,
    advance: bool,
}

fn fact_invalid<T>(message: impl Into<String>) -> Result<T> {
    refuse("lease_remeasurement.fact_invalid", message)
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
    let above_min = v.is_finite()
        && match min_exclusive {
            Some(low) => v.gt(&d(low))?,
            None => !v.lt(&d("0"))?,
        };
    if !above_min || v.gt(&d(max))? || v.exponent() < -dp {
        return fact_invalid(format!(
            "{name} is outside its supported range or precision."
        ));
    }
    let units = v.quantize(-dp, Rounding::HalfUp)?.to_string();
    Ok(units.replace('.', "").parse().expect("scaled units"))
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

#[path = "lease_remeasurement_calc.rs"]
mod calc;

/// Evaluates an AASB 16 CPI or index lease remeasurement at the unchanged
/// original discount rate (paras 27(b), 39, 42(b) and 43).
pub fn lease_remeasurement(a: &LeaseRemeasurementArgs) -> Result<Value> {
    let year = scope(a.scope_confirmed, a.year, KIND)?;
    let t = parse_terms(a, &year)?;
    let at_start_payment = if t.advance { t.payment } else { 0 };
    let original_liability = calc::present_value(&t, t.payment, t.count) - at_start_payment;
    let at_start = t.prepaid + at_start_payment + t.direct - t.incentives;
    let original_cost = original_liability + at_start + t.restoration;
    if original_cost <= 0 {
        return refuse(
            "lease_remeasurement.cost_nil",
            "The incentives received are as much as the rest of the right-of-use asset's cost, \
             which leaves it nothing to depreciate.",
        );
    }
    calc::compute_remeasurement(&year, &t, original_liability, original_cost)
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn scaled_units_rejects_non_decimal() {
        assert!(scaled_units(&Arg::Int(1), 6, None, "1", "discount_rate").is_err());
    }
}
