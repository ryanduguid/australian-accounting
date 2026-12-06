// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The day a deposit is paid or a trade-in credited: the start date, or an
//! earlier day of the same income year (or substituted accounting period)
//! given as `deposit_date` or `trade_in_date`. An earlier day changes no
//! amount: the notional loan principal counts what is paid or credited 'at or
//! before the start' (ITAA 1997 s 240-25(3)), and the first element of cost is
//! worked out when the goods are first held (s 40-180(1)). It can change the
//! tax period an input tax credit is attributable to (GST Act s 29-10), on
//! facts this worksheet is not told, so it is worked only without GST facts
//! or for an entity neither registered nor required to be registered.

use serde_json::{Value, json};

use super::{gst, optional_money};
use crate::dates;
use crate::decimal::Decimal;
use crate::engine::{Arg, Result, date_arg, refuse};

/// A deposit or trade-in: its input name, amount and day.
pub(super) struct Upfront {
    pub item: &'static str,
    pub amount: Decimal,
    pub day: i64,
}

/// The amount `item` paid or credited on `date`, or on `start` without one.
/// A date is refused without an amount above nil, after the start, or before
/// the income year (as `year_of` gives it) the start falls in: this
/// worksheet's limit, as it is scoped to that one year.
fn dated(
    item: &'static str,
    amount: &Decimal,
    date: Option<&Arg>,
    start: i64,
    year_of: &dyn Fn(i64) -> (String, i64),
    hire_purchase: bool,
) -> Result<Upfront> {
    let Some(date) = date else {
        return Ok(Upfront {
            item,
            amount: amount.clone(),
            day: start,
        });
    };
    let key = format!("{item}_date");
    let day = date_arg(date, &key)?;
    if amount.is_zero() {
        return refuse(
            "hire_purchase.upfront_date_without_amount",
            format!("{key} is given without a {item} above nil: give the {item}, or omit {key}."),
        );
    }
    if day > start {
        let why = if hire_purchase {
            "an amount paid or credited after the start is not paid or credited at or before the start of the arrangement (ITAA 1997 s 240-25(3)) but an arrangement payment"
        } else {
            "a deposit or trade-in is paid or credited at or before the purchase, and start_date is the day of the purchase"
        };
        return refuse(
            "hire_purchase.upfront_date_after_start",
            format!("{key} must be on or before start_date: {why}."),
        );
    }
    if year_of(day).0 != year_of(start).0 {
        return refuse(
            "hire_purchase.upfront_date_outside_year",
            format!(
                "{key} must fall in the income year (or accounting period) start_date falls in: this worksheet is scoped to that one year and does not work an amount paid or credited in an earlier one."
            ),
        );
    }
    Ok(Upfront {
        item,
        amount: amount.clone(),
        day,
    })
}

/// The deposit and trade-in, each `(amount, date)` as given, in that order.
pub(super) fn both(
    deposit: (Option<&Arg>, Option<&Arg>),
    trade_in: (Option<&Arg>, Option<&Arg>),
    start: i64,
    year_of: &dyn Fn(i64) -> (String, i64),
    hire_purchase: bool,
) -> Result<[Upfront; 2]> {
    let amount = optional_money(deposit.0)?;
    let deposit = dated("deposit", &amount, deposit.1, start, year_of, hire_purchase)?;
    let amount = optional_money(trade_in.0)?;
    let trade_in = dated(
        "trade_in",
        &amount,
        trade_in.1,
        start,
        year_of,
        hire_purchase,
    )?;
    Ok([deposit, trade_in])
}

/// Refuses a deposit or trade-in dated before `start` beside GST facts other
/// than `registered: false`: the tax period its input tax credit is
/// attributable to turns on a fact this worksheet is not told.
pub(super) fn gst_settled(
    upfront: &[Upfront; 2],
    start: i64,
    facts: &gst::Facts,
    given: bool,
    hire_purchase: bool,
) -> Result<()> {
    if !given || matches!(facts, gst::Facts::NotRegistered) {
        return Ok(());
    }
    // A hirer is treated as not on a cash basis (GST Act s 158-5); a
    // purchaser on one attributes the credit by each payment's tax period.
    let cash = if hire_purchase {
        ""
    } else {
        ", and on a cash basis also on the tax period of each payment (s 29-10(2)(b))"
    };
    match upfront.iter().find(|u| u.day < start).map(|u| u.item) {
        Some("deposit") => refuse(
            "hire_purchase.deposit_date_gst_unsettled",
            format!(
                "A deposit paid before start_date is consideration when paid if it is a part payment of the price, but a deposit held as security for performance is not consideration until it is applied (GST Act s 99-5(1)), so the tax period the input tax credit is attributable to (s 29-10) turns on which it was{cash}. This worksheet is not told, so it works an earlier deposit only without gst or with registered false."
            ),
        ),
        Some(_) => refuse(
            "hire_purchase.trade_in_date_gst_unsettled",
            "A trade-in handed over before start_date is consideration provided that day if it was then applied to the price, but not if it was held until start_date, so the tax period the input tax credit is attributable to (GST Act s 29-10) turns on the terms it was handed over on. This worksheet is not told, so it works an earlier trade-in only without gst or with registered false.",
        ),
        None => Ok(()),
    }
}

/// The deposit and trade-in paid or credited before `start`, in date order,
/// or `None` when neither was.
pub(super) fn paid_before(upfront: &[Upfront; 2], start: i64) -> Option<Value> {
    let mut earlier: Vec<&Upfront> = upfront.iter().filter(|u| u.day < start).collect();
    earlier.sort_by_key(|u| u.day);
    (!earlier.is_empty()).then(|| {
        earlier
            .iter()
            .map(|u| {
                json!({
                    "item": u.item,
                    "date": dates::format(u.day),
                    "amount": u.amount.fixed(2, false),
                })
            })
            .collect()
    })
}
