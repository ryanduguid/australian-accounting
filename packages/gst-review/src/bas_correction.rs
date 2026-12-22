// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! LI 2023/32 (F2023L01284) turnover-banded time and value limit checks for
//! GST errors surfaced by BAS reconciliation.

use crate::Result;
use crate::arithmetic;
use crate::bas::Period;
use crate::decimal::Decimal;
use crate::pytext;
use jiff::civil::Date;
use jiff::civil::Weekday;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use std::collections::BTreeSet;

pub(crate) const AUTHORITY: &str = "A New Tax System (Goods and Services Tax) \
    (Correcting GST Errors) Determination 2023 (LI 2023/32, F2023L01284) ss 4, 6 and 7";

pub(crate) const NOT_DECIDED: [&str; 2] = [
    "LI 2023/32 s 4 (definition of 'error', paras (a)-(b)), ss 6(c)-(e), 7(a) and 8: the 4-year \
     period of review from notice of assessment (TAA 1953 Sch 1 s 155-35(2)), \
     compliance-activity exclusions or written Commissioner permission, whether the error was \
     already corrected, recklessness or intentional disregard, Division 93 ceased credits, \
     s 105-65 overpaid GST restrictions and the prohibition on correcting via a later-period \
     amendment request.",
    "Whether the caller-supplied current_gst_turnover satisfies GST Act s 188-15 (including \
     s 188-15(2) for GST groups), whether caller-supplied due_date and place-based holidays \
     reflect Acts Interpretation Act 1901 s 36(3), and any BAS labels, Division 19 adjustments \
     or other GST errors outside labels 1A and 1B.",
];

const FIRST_ELIGIBLE_START: Date = Date::constant(2012, 7, 1);

#[derive(Clone, Copy)]
struct Band {
    name: &'static str,
    months: i32,
    value_limit: i64,
}

const BANDS: [(i64, Band); 4] = [
    (
        20_000_000,
        Band {
            name: "under_20m",
            months: 18,
            value_limit: 12_500,
        },
    ),
    (
        100_000_000,
        Band {
            name: "20m_to_under_100m",
            months: 12,
            value_limit: 25_000,
        },
    ),
    (
        500_000_000,
        Band {
            name: "100m_to_under_500m",
            months: 12,
            value_limit: 50_000,
        },
    ),
    (
        1_000_000_000,
        Band {
            name: "500m_to_under_1b",
            months: 12,
            value_limit: 100_000,
        },
    ),
];

const TOP_BAND: Band = Band {
    name: "1b_and_over",
    months: 12,
    value_limit: 560_000,
};

pub(crate) struct CorrectionInput {
    pub(crate) current_gst_turnover: Decimal,
    pub(crate) correction_lodgment_date: Date,
    pub(crate) holidays: BTreeSet<Date>,
    pub(crate) holidays_supplied: bool,
}

pub(crate) fn parse_due_date(raw: &Value, label: &str, start: Date) -> Result<Option<Date>> {
    let Some(value) = raw.get("due_date").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let due = crate::date(value).ok_or_else(|| {
        format!(
            "Period {} due_date must be a YYYY-MM-DD date string or null.",
            pytext::repr(label)
        )
    })?;
    if due < start {
        return Err(format!(
            "Period {} due_date must not be before its start.",
            pytext::repr(label)
        ));
    }
    Ok(Some(due))
}

fn parse_holidays(input: &Value) -> Result<(BTreeSet<Date>, bool)> {
    let Some(value) = input.get("holidays").filter(|v| !v.is_null()) else {
        return Ok((BTreeSet::new(), false));
    };
    let items = value
        .as_array()
        .ok_or("holidays must be an array of YYYY-MM-DD date strings.")?;
    let mut set = BTreeSet::new();
    for item in items {
        let day =
            crate::date(item).ok_or("holidays must be an array of YYYY-MM-DD date strings.")?;
        set.insert(day);
    }
    Ok((set, true))
}

const TURNOVER_ERR: &str = "current_gst_turnover must be a non-negative finite Decimal \
    up to 1000000000000 with at most 2 decimal places.";

fn parse_turnover(input: &Value) -> Result<Option<Decimal>> {
    let Some(value) = input.get("current_gst_turnover").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let amount = crate::money(value).ok_or(TURNOVER_ERR)?;
    if amount.to_sci_string().starts_with('-') {
        return Err(TURNOVER_ERR.into());
    }
    Ok(Some(amount))
}

fn parse_lodgment_date(input: &Value) -> Result<Option<Date>> {
    let Some(value) = input
        .get("correction_lodgment_date")
        .filter(|v| !v.is_null())
    else {
        return Ok(None);
    };
    crate::date(value)
        .map(Some)
        .ok_or_else(|| "correction_lodgment_date must be a YYYY-MM-DD date string.".into())
}

pub(crate) fn parse_input(input: &Value, any_due_date: bool) -> Result<Option<CorrectionInput>> {
    let flag = match input.get("check_error_correction") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_bool()
                .ok_or("check_error_correction must be a boolean.")?,
        ),
    };
    let turnover = parse_turnover(input)?;
    let lodgment_date = parse_lodgment_date(input)?;
    let (holidays, holidays_supplied) = parse_holidays(input)?;
    let any_field =
        turnover.is_some() || lodgment_date.is_some() || holidays_supplied || any_due_date;
    if flag == Some(false) {
        if any_field {
            return Err(
                "check_error_correction cannot be false when error-correction fields are supplied."
                    .into(),
            );
        }
        return Ok(None);
    }
    if flag.is_none() && !any_field {
        return Ok(None);
    }
    let current_gst_turnover = turnover
        .ok_or("current_gst_turnover is required to assess LI 2023/32 error-correction limits.")?;
    let correction_lodgment_date = lodgment_date
        .ok_or("correction_lodgment_date is required to assess LI 2023/32 time limits.")?;
    Ok(Some(CorrectionInput {
        current_gst_turnover,
        correction_lodgment_date,
        holidays,
        holidays_supplied,
    }))
}

fn select_band(turnover: &Decimal) -> Result<Band> {
    for (ceiling, band) in BANDS {
        if arithmetic(turnover.lt(&Decimal::from_int(ceiling)))? {
            return Ok(band);
        }
    }
    Ok(TOP_BAND)
}

fn date_out_of_range<E>(_: E) -> String {
    "LI 2023/32 time limit date is out of supported range.".to_string()
}

fn add_months(day: Date, months: i32) -> Result<Date> {
    let total = i32::from(day.year()) * 12 + (i32::from(day.month()) - 1) + months;
    let year = i16::try_from(total.div_euclid(12)).map_err(date_out_of_range)?;
    let month = i8::try_from(total.rem_euclid(12) + 1).map_err(date_out_of_range)?;
    let first = Date::new(year, month, 1).map_err(date_out_of_range)?;
    let clamped = day.day().min(first.days_in_month());
    Date::new(year, month, clamped).map_err(date_out_of_range)
}

/// Last day of a debit error time limit under LI 2023/32 s 7(b) and
/// Acts Interpretation Act 1901 ss 36(1) item 6, 2G(2) and 36(2)-(3).
fn debit_time_limit(due: Date, months: i32, holidays: &BTreeSet<Date>) -> Result<Date> {
    let start = due.tomorrow().map_err(date_out_of_range)?;
    let same_day = add_months(start, months)?;
    let mut end = if same_day.day() == start.day() {
        same_day.yesterday().map_err(date_out_of_range)?
    } else {
        same_day
    };
    while matches!(end.weekday(), Weekday::Saturday | Weekday::Sunday) || holidays.contains(&end) {
        end = end.tomorrow().map_err(date_out_of_range)?;
    }
    Ok(end)
}

struct Totals {
    debit: Decimal,
    credit: Decimal,
    all_ok: bool,
    has_indeterminate: bool,
}

pub(crate) fn record_facts(
    facts: &mut Map<String, Value>,
    not_decided: &mut Vec<Value>,
    cfg: &CorrectionInput,
) {
    facts.insert(
        "current_gst_turnover".into(),
        json!(cfg.current_gst_turnover.to_sci_string()),
    );
    facts.insert(
        "correction_lodgment_date".into(),
        json!(cfg.correction_lodgment_date.to_string()),
    );
    facts.insert("error_correction_authority".into(), json!(AUTHORITY));
    if cfg.holidays_supplied {
        let days: Vec<String> = cfg.holidays.iter().map(Date::to_string).collect();
        facts.insert("holidays".into(), json!(days));
    }
    for note in NOT_DECIDED {
        not_decided.push(json!(note));
    }
}

fn assess_debit(
    period: &Period,
    due: Date,
    net_diff: &Decimal,
    started_ok: bool,
    cfg: &CorrectionInput,
    band: Band,
    totals: &mut Totals,
) -> Result<Value> {
    let limit_date = debit_time_limit(due, band.months, &cfg.holidays)?;
    let within_time = cfg.correction_lodgment_date <= limit_date;
    if started_ok && within_time {
        totals.debit = arithmetic(totals.debit.add(net_diff))?;
    } else {
        totals.all_ok = false;
    }
    Ok(json!({
        "period": period.label,
        "due_date": due.to_string(),
        "error_kind": "debit",
        "net_gst_difference": net_diff.to_sci_string(),
        "period_started_from_2012_07_01": started_ok,
        "debit_error_time_limit": limit_date.to_string(),
        "within_debit_time_limit": within_time,
    }))
}

fn assess_period(
    period: &Period,
    due: Date,
    gst_diffs: &(Option<Decimal>, Option<Decimal>),
    cfg: &CorrectionInput,
    band: Band,
    totals: &mut Totals,
) -> Result<Value> {
    let started_ok = period.start >= FIRST_ELIGIBLE_START;
    let (Some(diff_1a), Some(diff_1b)) = gst_diffs else {
        totals.all_ok = false;
        totals.has_indeterminate = true;
        return Ok(json!({
            "period": period.label,
            "due_date": due.to_string(),
            "error_kind": "indeterminate",
            "net_gst_difference": null,
            "period_started_from_2012_07_01": started_ok,
            "reason": "Both lodged 1A and 1B with non-negative ledger totals are required to determine the net GST error under LI 2023/32.",
        }));
    };
    let net_diff = arithmetic(diff_1a.sub(diff_1b))?;
    if net_diff.is_zero() {
        return Ok(json!({
            "period": period.label,
            "due_date": due.to_string(),
            "error_kind": "none",
            "net_gst_difference": "0",
            "period_started_from_2012_07_01": started_ok,
        }));
    }
    if arithmetic(net_diff.gt(&Decimal::from_int(0)))? {
        return assess_debit(period, due, &net_diff, started_ok, cfg, band, totals);
    }
    let credit_mag = arithmetic(net_diff.abs())?;
    if started_ok {
        totals.credit = arithmetic(totals.credit.add(&credit_mag))?;
    } else {
        totals.all_ok = false;
    }
    Ok(json!({
        "period": period.label,
        "due_date": due.to_string(),
        "error_kind": "credit",
        "net_gst_difference": net_diff.to_sci_string(),
        "period_started_from_2012_07_01": started_ok,
    }))
}

fn collect_period_rows(
    periods: &[Period],
    due_dates: &[Option<Date>],
    gst_diffs: &[(Option<Decimal>, Option<Decimal>)],
    lodged: &Map<String, Value>,
    cfg: &CorrectionInput,
    band: Band,
) -> Result<(Vec<Value>, Totals)> {
    let mut totals = Totals {
        debit: Decimal::from_int(0),
        credit: Decimal::from_int(0),
        all_ok: true,
        has_indeterminate: false,
    };
    let mut rows = Vec::new();
    for ((period, due_opt), diffs) in periods.iter().zip(due_dates).zip(gst_diffs) {
        if !lodged.contains_key(&period.label) {
            continue;
        }
        let due = due_opt.ok_or_else(|| {
            format!(
                "Period {} needs due_date to assess LI 2023/32 time limits.",
                pytext::repr(&period.label)
            )
        })?;
        if cfg.correction_lodgment_date < due {
            return Err(format!(
                "correction_lodgment_date must not be before Period {} due_date.",
                pytext::repr(&period.label)
            ));
        }
        rows.push(assess_period(period, due, diffs, cfg, band, &mut totals)?);
    }
    Ok((rows, totals))
}

pub(crate) fn evaluate(
    periods: &[Period],
    due_dates: &[Option<Date>],
    gst_diffs: &[(Option<Decimal>, Option<Decimal>)],
    lodged: &Map<String, Value>,
    cfg: &CorrectionInput,
) -> Result<Value> {
    let band = select_band(&cfg.current_gst_turnover)?;
    let (rows, totals) = collect_period_rows(periods, due_dates, gst_diffs, lodged, cfg, band)?;
    let net_debit = arithmetic(totals.debit.sub(&totals.credit))?;
    let (within_value, all_within) = if totals.has_indeterminate {
        (Value::Null, false)
    } else {
        let under = arithmetic(net_debit.lt(&Decimal::from_int(band.value_limit)))?;
        (Value::Bool(under), totals.all_ok && under)
    };
    Ok(json!({
        "authority": AUTHORITY,
        "current_gst_turnover": cfg.current_gst_turnover.to_sci_string(),
        "turnover_band": band.name,
        "correction_lodgment_date": cfg.correction_lodgment_date.to_string(),
        "debit_error_time_limit_months": band.months,
        "debit_error_value_limit": band.value_limit.to_string(),
        "total_debit_errors": totals.debit.to_sci_string(),
        "total_credit_errors": totals.credit.to_sci_string(),
        "net_debit_errors": net_debit.to_sci_string(),
        "within_debit_value_limit": within_value,
        "all_periods_within_limits": all_within,
        "periods": rows,
    }))
}
