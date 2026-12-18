// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Schedule, carrying-asset, journal and output builders for `lease-remeasurement`.

use std::collections::BTreeMap;

use serde_json::Value;
use serde_json::json;

use super::KIND;
use super::Terms;
use crate::dates;
use crate::decimal::Decimal;
use crate::engine::Result;
use crate::engine::income_year as label;
use crate::engine::lessee_lease::{
    MONTHLY, dollars, periods_after, present_value_cents, ratio, spread, text,
};
use crate::engine::refuse;
use crate::engine::result;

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

struct Row {
    period: i64,
    date: i64,
    opening: i128,
    payment: i128,
    interest: i128,
}

struct ScheduleSpec {
    from_period: i64,
    payment: i128,
    opening: i128,
    immediate_first_advance: bool,
}

pub(super) fn present_value(t: &Terms, payment: i128, count: i64) -> i128 {
    present_value_cents(payment, count, t.freq.0, t.rate, t.advance, t.residual)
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
    let offset =
        usize::try_from(t.review_period - first_period).expect("non-negative review offset");
    let target_row = &base_rows[offset];
    Ok(target_row.opening + if t.advance { target_row.interest } else { 0 })
}

pub(super) fn compute_remeasurement(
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

fn remeasurement_amounts(t: &Terms, vals: &RemeasurementValues) -> Vec<(&'static str, Decimal)> {
    vec![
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
    ]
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
    let rate_str = format!("{}.{:06}", t.rate / 1_000_000, t.rate % 1_000_000);
    let mut out = result(
        KIND,
        year,
        remeasurement_amounts(t, vals),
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
