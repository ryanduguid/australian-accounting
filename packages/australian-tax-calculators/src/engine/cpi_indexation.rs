// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `cpi-indexation`: Australian statutory CPI indexation under ITAA 1997
//! Subdivision 960-M (ss 960-270, 960-275 and 960-285, compilation 268,
//! 1 October 2026), exact CPI escalation and deflation, ABS index rebasing
//! (including the September 2025 = 100.0 reference base), and exact Fisher
//! real/nominal rate conversion.

use serde_json::Value;
use serde_json::json;

use super::Arg;
use super::Result;
use super::d;
use super::flag;
use super::int;
use super::money;
use super::precise;
use super::refuse;
use super::result;
use super::scope;
use crate::decimal::Decimal;
use crate::decimal::Rounding;

const KIND: &str = "cpi_indexation";
const MAX_SERIES_LEN: usize = 200;

/// Inputs for `cpi-indexation`, covering Subdivision 960-M, escalation,
/// deflation, index rebasing and Fisher rate conversion.
#[non_exhaustive]
pub struct CpiIndexationArgs<'a> {
    /// Calculation mode: `subdivision_960_m`, `escalate`, `deflate`, `rebase` or `fisher`.
    pub mode: &'a Arg,
    /// Income year in `YYYY-YY` form.
    pub year: &'a Arg,
    /// Explicit confirmation that the worksheet's scope applies.
    pub scope_confirmed: &'a Arg,
    /// Numerator CPI index numbers (1 or 4 entries) for `subdivision_960_m`.
    pub current_indices: Option<&'a Arg>,
    /// Denominator CPI index numbers (matching `current_indices` length) for `subdivision_960_m`.
    pub base_indices: Option<&'a Arg>,
    /// Optional base amount in AUD to index under `subdivision_960_m`.
    pub base_amount: Option<&'a Arg>,
    /// Whether factors of 1.000 or less floor at 1.000 (ITAA 1997 s 960-270(2)); default `true`.
    pub floor_at_one: Option<&'a Arg>,
    /// Optional rounding step for `base_amount` (default `0.01`).
    pub rounding_multiple: Option<&'a Arg>,
    /// Rounding direction for `base_amount`: `down` (default, s 960-285(2)) or `half_up`.
    pub rounding_mode: Option<&'a Arg>,
    /// Base amount in AUD for `escalate` or `deflate`.
    pub amount: Option<&'a Arg>,
    /// Starting CPI index for `escalate` or `deflate`.
    pub base_index: Option<&'a Arg>,
    /// Ending CPI index for `escalate` or `deflate`.
    pub target_index: Option<&'a Arg>,
    /// Index series (1 to 200 positive decimal strings) for `rebase`.
    pub series: Option<&'a Arg>,
    /// 1-based position within `series` that becomes `target_base` in `rebase`.
    pub base_position: Option<&'a Arg>,
    /// Target reference base level in `rebase` (default `100.0`).
    pub target_base: Option<&'a Arg>,
    /// Nominal rate fraction in `fisher` mode (exclusive of `real_rate`).
    pub nominal_rate: Option<&'a Arg>,
    /// Real rate fraction in `fisher` mode (exclusive of `nominal_rate`).
    pub real_rate: Option<&'a Arg>,
    /// Inflation rate fraction in `fisher` mode.
    pub inflation_rate: Option<&'a Arg>,
}

struct Sub960Inputs {
    current: Vec<Decimal>,
    base: Vec<Decimal>,
    base_amount: Option<Decimal>,
    floor_one: bool,
    multiple: Decimal,
    rounding_mode: Rounding,
}

fn fact_invalid<T>(message: impl Into<String>) -> Result<T> {
    refuse("cpi_indexation.fact_invalid", message)
}

fn unexpected<T>(field: &str, mode: &str) -> Result<T> {
    refuse(
        "cpi_indexation.unexpected_input",
        format!("{field} is not an input of cpi-indexation in mode {mode}."),
    )
}

fn check_allowed(a: &CpiIndexationArgs, mode: &str, allowed: &[&str]) -> Result<()> {
    let pairs: [(&str, bool); 15] = [
        ("current_indices", a.current_indices.is_some()),
        ("base_indices", a.base_indices.is_some()),
        ("base_amount", a.base_amount.is_some()),
        ("floor_at_one", a.floor_at_one.is_some()),
        ("rounding_multiple", a.rounding_multiple.is_some()),
        ("rounding_mode", a.rounding_mode.is_some()),
        ("amount", a.amount.is_some()),
        ("base_index", a.base_index.is_some()),
        ("target_index", a.target_index.is_some()),
        ("series", a.series.is_some()),
        ("base_position", a.base_position.is_some()),
        ("target_base", a.target_base.is_some()),
        ("nominal_rate", a.nominal_rate.is_some()),
        ("real_rate", a.real_rate.is_some()),
        ("inflation_rate", a.inflation_rate.is_some()),
    ];
    for (name, present) in pairs {
        if present && !allowed.contains(&name) {
            return unexpected(name, mode);
        }
    }
    Ok(())
}

fn positive_decimal(value: Option<&Arg>, name: &str, max_dp: i128, max: &str) -> Result<Decimal> {
    let Some(Arg::Decimal(v)) = value else {
        return fact_invalid(format!("{name} must be a positive decimal."));
    };
    if !v.is_finite() || !v.gt(&int(0))? || v.gt(&d(max))? || v.exponent() < -max_dp {
        return fact_invalid(format!(
            "{name} must be a positive decimal up to {max} with at most {max_dp} decimal places."
        ));
    }
    Ok(v.clone())
}

fn parse_positive_list(
    value: Option<&Arg>,
    name: &str,
    min_len: usize,
    max_len: usize,
) -> Result<Vec<Decimal>> {
    let Some(Arg::Json(Value::Array(items))) = value else {
        return fact_invalid(format!(
            "{name} must be a list of positive decimal strings."
        ));
    };
    if items.len() < min_len || items.len() > max_len {
        return fact_invalid(format!(
            "{name} must hold between {min_len} and {max_len} index numbers."
        ));
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(text) = item.as_str() else {
            return fact_invalid(format!("{name} entries must be decimal strings."));
        };
        let Ok(parsed) = Decimal::parse_input(text) else {
            return fact_invalid(format!("{name} entries must be plain positive decimals."));
        };
        if !parsed.is_finite()
            || !parsed.gt(&int(0))?
            || parsed.gt(&d("1e9"))?
            || parsed.exponent() < -4
        {
            return fact_invalid(format!(
                "{name} entries must be positive decimals up to 1000000000 \
                 with at most 4 decimal places."
            ));
        }
        out.push(parsed);
    }
    Ok(out)
}

fn rate_fraction(value: Option<&Arg>, name: &str) -> Result<Decimal> {
    let Some(Arg::Decimal(v)) = value else {
        return fact_invalid(format!("{name} must be a decimal fraction."));
    };
    if !v.is_finite() || !v.gt(&d("-1"))? || v.gt(&d("10"))? || v.exponent() < -6 {
        return fact_invalid(format!(
            "{name} must be a decimal fraction above -1 and at most 10, \
             with at most 6 decimal places."
        ));
    }
    Ok(v.clone())
}

fn parse_rounding_mode(arg: Option<&Arg>) -> Result<Rounding> {
    match arg {
        None => Ok(Rounding::Down),
        Some(v) => match v.text() {
            Some("down") => Ok(Rounding::Down),
            Some("half_up") => Ok(Rounding::HalfUp),
            _ => fact_invalid("rounding_mode must be down or half_up."),
        },
    }
}

fn round_to_multiple(value: &Decimal, multiple: &Decimal, mode: Rounding) -> Result<Decimal> {
    precise(|| {
        let units = value.div(multiple)?.quantize(0, mode)?;
        Ok(units.mul(multiple)?)
    })
}

fn sum_decimals(values: &[Decimal]) -> Result<Decimal> {
    precise(|| Ok(values.iter().try_fold(int(0), |acc, item| acc.add(item))?))
}

fn parse_sub960_inputs(a: &CpiIndexationArgs) -> Result<Sub960Inputs> {
    check_allowed(
        a,
        "subdivision_960_m",
        &[
            "current_indices",
            "base_indices",
            "base_amount",
            "floor_at_one",
            "rounding_multiple",
            "rounding_mode",
        ],
    )?;
    let current = parse_positive_list(a.current_indices, "current_indices", 1, 4)?;
    let base = parse_positive_list(a.base_indices, "base_indices", 1, 4)?;
    if current.len() != base.len() || !matches!(current.len(), 1 | 4) {
        return fact_invalid(
            "current_indices and base_indices must each hold 1 or 4 index numbers \
             of matching length.",
        );
    }
    let floor_one = match a.floor_at_one {
        Some(v) => flag(v, "floor_at_one")?,
        None => true,
    };
    let rounding_mode = parse_rounding_mode(a.rounding_mode)?;
    let multiple = match a.rounding_multiple {
        Some(v) => positive_decimal(Some(v), "rounding_multiple", 2, "1e9")?,
        None => d("0.01"),
    };
    let base_amount = match a.base_amount {
        Some(v) => Some(money(v)?),
        None => None,
    };
    if base_amount.is_none() && (a.rounding_multiple.is_some() || a.rounding_mode.is_some()) {
        return fact_invalid("rounding_multiple and rounding_mode require base_amount.");
    }
    Ok(Sub960Inputs {
        current,
        base,
        base_amount,
        floor_one,
        multiple,
        rounding_mode,
    })
}

fn subdivision_960_m(a: &CpiIndexationArgs, year: &str) -> Result<Value> {
    let inputs = parse_sub960_inputs(a)?;
    let num_sum = sum_decimals(&inputs.current)?;
    let den_sum = sum_decimals(&inputs.base)?;
    let (raw_factor, factor_3dp) = precise(|| {
        let ratio = num_sum.div(&den_sum)?;
        let rounded = ratio.quantize(-3, Rounding::HalfUp)?;
        Ok((ratio.quantize(-6, Rounding::HalfUp)?, rounded))
    })?;
    let floor_applied = inputs.floor_one && !factor_3dp.gt(&int(1))?;
    let applied = if floor_applied {
        d("1.000")
    } else {
        factor_3dp.clone()
    };
    let mut amounts = Vec::new();
    let mut rates = vec![
        ("numerator_sum".into(), num_sum.to_string()),
        ("denominator_sum".into(), den_sum.to_string()),
        ("unrounded_factor".into(), raw_factor.to_string()),
        ("indexation_factor".into(), factor_3dp.to_string()),
        ("applied_factor".into(), applied.to_string()),
    ];
    if let Some(amount) = inputs.base_amount.as_ref() {
        let exact_indexed = precise(|| Ok(amount.mul(&applied)?))?;
        let indexed = round_to_multiple(&exact_indexed, &inputs.multiple, inputs.rounding_mode)?;
        let change = precise(|| Ok(indexed.sub(amount)?))?;
        rates.push(("unrounded_indexed_amount".into(), exact_indexed.to_string()));
        amounts.push(("base_amount", amount.clone()));
        amounts.push(("indexed_amount", indexed));
        amounts.push(("change_amount", change));
    }
    let mut out = result(KIND, year, amounts, rates)?;
    out["mode"] = json!("subdivision_960_m");
    out["floor_applied"] = json!(floor_applied);
    out["indexed"] = json!(!floor_applied);
    Ok(out)
}

fn escalate_or_deflate(a: &CpiIndexationArgs, year: &str, mode: &str) -> Result<Value> {
    check_allowed(a, mode, &["amount", "base_index", "target_index"])?;
    let Some(amount_arg) = a.amount else {
        return fact_invalid("amount must be supplied.");
    };
    let amount = money(amount_arg)?;
    let base_idx = positive_decimal(a.base_index, "base_index", 4, "1e9")?;
    let target_idx = positive_decimal(a.target_index, "target_index", 4, "1e9")?;
    let (factor, adjusted, change, pct) = precise(|| {
        let (to, from) = if mode == "escalate" {
            (&target_idx, &base_idx)
        } else {
            (&base_idx, &target_idx)
        };
        let ratio = to.div(from)?;
        // Divide last: the ratio is cut at 40 digits, which can take an exact
        // half cent below it.
        let adj = amount.mul(to)?.div(from)?.quantize(-2, Rounding::HalfUp)?;
        let diff = adj.sub(&amount)?;
        let pct_chg = ratio.sub(&int(1))?.quantize(-6, Rounding::HalfUp)?;
        Ok((ratio.quantize(-6, Rounding::HalfUp)?, adj, diff, pct_chg))
    })?;
    let amounts = vec![
        ("input_amount", amount),
        ("adjusted_amount", adjusted),
        ("change_amount", change),
    ];
    let rates = vec![
        ("factor".into(), factor.to_string()),
        ("percentage_change".into(), pct.to_string()),
    ];
    let mut out = result(KIND, year, amounts, rates)?;
    out["mode"] = json!(mode);
    Ok(out)
}

fn parse_base_position(arg: Option<&Arg>, len: usize) -> Result<usize> {
    if let Some(Arg::Int(n)) = arg
        && let Ok(pos) = usize::try_from(*n)
        && (1..=len).contains(&pos)
    {
        return Ok(pos);
    }
    fact_invalid(format!(
        "base_position must be a whole number from 1 to {len}."
    ))
}

fn rebase_series(a: &CpiIndexationArgs, year: &str) -> Result<Value> {
    check_allowed(a, "rebase", &["series", "base_position", "target_base"])?;
    let items = parse_positive_list(a.series, "series", 1, MAX_SERIES_LEN)?;
    let pos = parse_base_position(a.base_position, items.len())?;
    let target = match a.target_base {
        Some(v) => positive_decimal(Some(v), "target_base", 4, "1e9")?,
        None => d("100.0"),
    };
    let base_val = &items[pos - 1];
    let (conv, rebased) = precise(|| {
        let factor = target.div(base_val)?;
        let mut out = Vec::with_capacity(items.len());
        for val in &items {
            out.push(
                val.mul(&target)?
                    .div(base_val)?
                    .quantize(-1, Rounding::HalfUp)?
                    .to_string(),
            );
        }
        Ok((factor.quantize(-6, Rounding::HalfUp)?, out))
    })?;
    let rates = vec![
        ("base_value".into(), base_val.to_string()),
        ("target_base".into(), target.to_string()),
        ("conversion_factor".into(), conv.to_string()),
    ];
    let mut out = result(KIND, year, vec![], rates)?;
    out["mode"] = json!("rebase");
    out["base_position"] = json!(pos);
    out["rebased_series"] = json!(rebased);
    Ok(out)
}

fn fisher_conversion(a: &CpiIndexationArgs, year: &str) -> Result<Value> {
    check_allowed(
        a,
        "fisher",
        &["nominal_rate", "real_rate", "inflation_rate"],
    )?;
    if a.nominal_rate.is_some() && a.real_rate.is_some() {
        return refuse(
            "cpi_indexation.unexpected_input",
            "Supply either nominal_rate or real_rate in fisher mode, not both.",
        );
    }
    let inflation = rate_fraction(a.inflation_rate, "inflation_rate")?;
    let (nominal, real, solved) = if a.nominal_rate.is_some() {
        let nom = rate_fraction(a.nominal_rate, "nominal_rate")?;
        let r = precise(|| {
            Ok(int(1)
                .add(&nom)?
                .div(&int(1).add(&inflation)?)?
                .sub(&int(1))?
                .quantize(-6, Rounding::HalfUp)?)
        })?;
        (nom, r, "real_rate")
    } else if a.real_rate.is_some() {
        let r = rate_fraction(a.real_rate, "real_rate")?;
        let nom = precise(|| {
            Ok(int(1)
                .add(&r)?
                .mul(&int(1).add(&inflation)?)?
                .sub(&int(1))?
                .quantize(-6, Rounding::HalfUp)?)
        })?;
        (nom, r, "nominal_rate")
    } else {
        return fact_invalid("Supply nominal_rate or real_rate in fisher mode.");
    };
    let rates = vec![
        ("nominal_rate".into(), nominal.to_string()),
        ("real_rate".into(), real.to_string()),
        ("inflation_rate".into(), inflation.to_string()),
    ];
    let mut out = result(KIND, year, vec![], rates)?;
    out["mode"] = json!("fisher");
    out["solved"] = json!(solved);
    Ok(out)
}

/// Evaluates `cpi-indexation` across its 5 CPI modes.
pub fn cpi_indexation(a: &CpiIndexationArgs) -> Result<Value> {
    let year = scope(a.scope_confirmed, a.year, KIND)?;
    match a.mode.text() {
        Some("subdivision_960_m") => subdivision_960_m(a, &year),
        Some("escalate") => escalate_or_deflate(a, &year, "escalate"),
        Some("deflate") => escalate_or_deflate(a, &year, "deflate"),
        Some("rebase") => rebase_series(a, &year),
        Some("fisher") => fisher_conversion(a, &year),
        _ => fact_invalid("mode must be subdivision_960_m, escalate, deflate, rebase or fisher."),
    }
}
