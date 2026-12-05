// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! A substituted accounting period for `chattel_mortgage_schedule`. ITAA 1936
//! s 18 (compilation 193, 1 October 2026; the same in compilation 179A, 1 July
//! 2022) lets a person, with the Commissioner's leave, adopt 'the 12 months
//! ending on some date other than 30 June', each later period ending 'on the
//! corresponding date of that year'; ITAA 1997 s 4-10(2)(b) (compilation 268,
//! 1 October 2026) makes each such period an income year. The ATO's PS LA
//! 2007/21 para 4A (amended to 18 July 2024) puts a period ending from 1 July
//! to 30 November in lieu of the income year ending on the preceding 30 June
//! and one ending from 1 December to 31 May in lieu of the year ending on the
//! succeeding 30 June. All read on 6 December 2026.

use serde_json::{Value, json};

use crate::dates;
use crate::engine::{Arg, Result, refuse};

/// The accounting period `start_date` falls in, and so the day every later one
/// ends on.
pub(super) struct AccountingPeriod {
    start: i64,
    end: i64,
}

/// The period's start and end, refused unless they are its only fields.
fn start_and_end(arg: &Arg) -> Result<(i64, i64)> {
    let fields = match arg {
        Arg::Json(Value::Object(fields)) if fields.len() == 2 => Some(fields),
        _ => None,
    };
    let date = |key| {
        fields
            .and_then(|fields| fields.get(key))
            .and_then(Value::as_str)
            .and_then(dates::parse)
    };
    match (date("start"), date("end")) {
        (Some(start), Some(end)) => Ok((start, end)),
        _ => refuse(
            "chattel_mortgage.accounting_period_invalid",
            "substituted_accounting_period must be an object of start and end, each a YYYY-MM-DD date from 1900 to 2100.",
        ),
    }
}

fn unsupported<T>(why: &str) -> Result<T> {
    refuse(
        "chattel_mortgage.accounting_period_unsupported",
        format!("substituted_accounting_period: {why}"),
    )
}

/// The income year, as `2026-27`, that the accounting period ending on `end`
/// is in lieu of (PS LA 2007/21 para 4A), or `None` for a June end.
fn in_lieu_of(end: i64) -> Option<String> {
    let (y, m, _) = dates::to_civil(end);
    let first = match m {
        6 => return None,
        12 => y,
        _ => y - 1,
    };
    Some(format!("{first}-{:02}", (first + 1) % 100))
}

impl AccountingPeriod {
    /// `substituted_accounting_period` read and checked against the income
    /// year given and `start_date`.
    pub(super) fn read(arg: &Arg, year: &str, start_date: i64) -> Result<Self> {
        let (start, end) = start_and_end(arg)?;
        let (_, month, day) = dates::to_civil(end);
        if month == 2 && day >= 28 {
            return unsupported(
                "a period ending on 28 or 29 February is not taken, as s 18 ends each later period on 'the corresponding date', which a leap year leaves unsettled.",
            );
        }
        let Some(income_year) = in_lieu_of(end) else {
            return unsupported(
                "a period ending in June is not taken: one ending on 30 June is the ordinary income year (omit substituted_accounting_period), and PS LA 2007/21 para 4A relates no other June end to a 30 June year.",
            );
        };
        let twelve_months = dates::add_months(end, -12) + 1;
        if start != twelve_months {
            return unsupported(&format!(
                "ITAA 1936 s 18 takes the 12 months ending on {}, from {}; a transitional period or a 52 or 53 week period is not taken.",
                dates::format(end),
                dates::format(twelve_months)
            ));
        }
        if income_year != year {
            return refuse(
                "chattel_mortgage.accounting_period_year_mismatch",
                format!(
                    "substituted_accounting_period: a period ending on {} is in lieu of the {income_year} income year (PS LA 2007/21 para 4A), not {year}.",
                    dates::format(end)
                ),
            );
        }
        if start_date < start || start_date > end {
            return refuse(
                "hire_purchase.start_outside_year",
                format!(
                    "start_date must fall in the substituted accounting period, {} to {}.",
                    dates::format(start),
                    dates::format(end)
                ),
            );
        }
        Ok(Self { start, end })
    }

    /// The income year the accounting period holding `day` is in lieu of, and
    /// the day after that period ends, on which the next one opens.
    pub(super) fn income_year(&self, day: i64) -> (String, i64) {
        let years = dates::to_civil(day).0 - dates::to_civil(self.end).0;
        let mut end = dates::add_months(self.end, 12 * years);
        if end < day {
            end = dates::add_months(end, 12);
        }
        (in_lieu_of(end).expect("not June"), end + 1)
    }

    pub(super) fn summary(&self, year: &str) -> Value {
        json!({
            "start": dates::format(self.start),
            "end": dates::format(self.end),
            "income_year": year,
        })
    }
}
