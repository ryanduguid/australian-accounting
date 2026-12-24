// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! PAYG withholding labels W1 to W5 and 4 against supplied payroll totals.
//!
//! Meanings, rounding and sums follow the ATO's activity statement
//! instructions named by `PAYG_WITHHOLDING` in `constants.json`.

use crate::Result;
use crate::arithmetic;
use crate::constants;
use crate::decimal::Decimal;
use crate::decimal::Rounding;
use crate::money;
use crate::pytext;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

/// The labels in the order the activity statement prints them.
pub(crate) const LABELS: [&str; 6] = ["W1", "W2", "W4", "W3", "W5", "4"];
/// The labels W5 adds, in the statement's own order.
const PARTS: [&str; 3] = ["W2", "W4", "W3"];
const PAYROLL_LABELS: [&str; 4] = ["W1", "W2", "W3", "W4"];
const FIELDS: [&str; 3] = ["payroll", "large_withholder", "single_touch_payroll"];
const ROUNDING: &str = "Each payroll total is rounded down to whole dollars. W5 and 4 add the \
    rounded W2, W4 and W3.";
const LABELS_NOT_DECIDED: &str = "Labels other than G1, G2, G3, G10, G11, 1A, 1B, W1 to W5 and 4, \
    adjustments (GST Act Division 19), and GST on imports.";
const NOT_DECIDED: [&str; 2] = [
    "Whether the payroll totals are right, whether each amount was paid or withheld in the \
     period, and whether each payment belongs at its label. The ATO leaves salary sacrificed \
     amounts, super contributions and payments withheld because no ABN was quoted out of W1.",
    "Whether the client is a large withholder, reports through Single Touch Payroll or has to \
     report a label at all. Those facts are the caller's.",
];

type Totals<'a> = BTreeMap<&'a str, Decimal>;

pub(crate) struct Withholding<'a> {
    payroll: BTreeMap<&'a str, Totals<'a>>,
    large_withholder: Option<bool>,
    single_touch_payroll: Option<bool>,
}

fn flag(input: &Map<String, Value>, key: &str) -> Result<Option<bool>> {
    match input.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_bool()
            .map(Some)
            .ok_or_else(|| format!("payg_withholding {key} must be a boolean.")),
    }
}

fn parse_totals<'a>(period: &str, value: &'a Value) -> Result<Totals<'a>> {
    let raw = value.as_object().ok_or_else(|| {
        format!(
            "Payroll totals for {} must be an object.",
            pytext::repr(period)
        )
    })?;
    let mut totals = Totals::new();
    for (label, amount) in raw {
        if !PAYROLL_LABELS.contains(&label.as_str()) {
            return Err(format!(
                "Unsupported payroll label {} for {}: supply W1, W2, W3 and W4.",
                pytext::repr(label),
                pytext::repr(period)
            ));
        }
        if amount.is_null() {
            continue;
        }
        let total = money(amount)
            .filter(|d| d.lt(&Decimal::from_int(0)) == Ok(false))
            .ok_or_else(|| {
                format!(
                    "Payroll {label} for {} must be a non-negative Decimal, at most 2 decimal \
                     places and 1e12.",
                    pytext::repr(period)
                )
            })?;
        totals.insert(label.as_str(), total);
    }
    Ok(totals)
}

/// Read the optional `payg_withholding` object; absent or null leaves every output as it was.
pub(crate) fn parse<'a>(
    input: &'a Value,
    known: &BTreeSet<&str>,
) -> Result<Option<Withholding<'a>>> {
    let Some(value) = input.get("payg_withholding").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let raw = value
        .as_object()
        .ok_or("payg_withholding must be an object or null.")?;
    if let Some(key) = raw.keys().find(|key| !FIELDS.contains(&key.as_str())) {
        return Err(format!(
            "Unknown payg_withholding field {}.",
            pytext::repr(key)
        ));
    }
    let mut payroll = BTreeMap::new();
    if let Some(value) = raw.get("payroll").filter(|v| !v.is_null()) {
        let periods = value
            .as_object()
            .ok_or("payg_withholding payroll must be an object keyed by period label.")?;
        for (period, totals) in periods {
            if !known.contains(period.as_str()) {
                return Err(format!(
                    "Payroll totals for unknown period {}.",
                    pytext::repr(period)
                ));
            }
            payroll.insert(period.as_str(), parse_totals(period, totals)?);
        }
    }
    Ok(Some(Withholding {
        payroll,
        large_withholder: flag(raw, "large_withholder")?,
        single_touch_payroll: flag(raw, "single_touch_payroll")?,
    }))
}

/// A supplied figure in cents and in the whole dollars the statement takes.
struct Expected {
    exact: Decimal,
    whole: Decimal,
}

fn expected(totals: Option<&Totals<'_>>, parts: &[&str]) -> Result<Option<Expected>> {
    let mut sum = Expected {
        exact: Decimal::from_int(0),
        whole: Decimal::from_int(0),
    };
    for part in parts {
        let Some(amount) = totals.and_then(|t| t.get(part)) else {
            return Ok(None);
        };
        sum.exact = arithmetic(sum.exact.add(amount))?;
        let whole = arithmetic(amount.to_integral_rounded(Rounding::Down))?;
        sum.whole = arithmetic(sum.whole.add(&whole))?;
    }
    Ok(Some(sum))
}

/// The difference and status of a lodged figure beside the figure it should equal.
fn compare(expected: &Decimal, lodged: &Decimal) -> Result<(Value, &'static str)> {
    if arithmetic(expected.equals(lodged))? {
        return Ok((Value::Null, "matches"));
    }
    let difference = arithmetic(expected.sub(lodged))?;
    Ok((json!(difference.to_sci_string()), "differs"))
}

fn figure(figures: Option<&Map<String, Value>>, label: &str) -> Option<Decimal> {
    figures.and_then(|f| f.get(label)).and_then(money)
}

fn sum_check(
    figures: Option<&Map<String, Value>>,
    label: &str,
    parts: &[&str],
) -> Result<Option<Value>> {
    let Some(lodged) = figure(figures, label) else {
        return Ok(None);
    };
    let mut sum = Decimal::from_int(0);
    let mut blank = Vec::new();
    for part in parts {
        match figure(figures, part) {
            Some(amount) => sum = arithmetic(sum.add(&amount))?,
            None => blank.push(*part),
        }
    }
    let (difference, status) = if blank.len() == parts.len() {
        (Value::Null, "not_supplied")
    } else {
        compare(&sum, &lodged)?
    };
    Ok(Some(json!({
        "label": label,
        "adds": parts,
        "lodged": lodged.to_sci_string(),
        "sum": if status == "not_supplied" { Value::Null } else { json!(sum.to_sci_string()) },
        "difference": difference,
        "left_blank": blank,
        "status": status,
    })))
}

impl Withholding<'_> {
    /// Whether payroll totals were supplied for this period.
    pub(crate) fn covers(&self, period: &str) -> bool {
        self.payroll.get(period).is_some_and(|t| !t.is_empty())
    }

    fn label_row(&self, label: &str, period: &str, lodged: Option<&Decimal>) -> Result<Value> {
        let single = [label];
        let parts: &[&str] = if ["W5", "4"].contains(&label) {
            &PARTS
        } else {
            &single
        };
        let ledger = expected(self.payroll.get(period), parts)?;
        let large = self.large_withholder == Some(true) && label != "W1";
        let through_stp = self.single_touch_payroll == Some(true) && label == "W1";
        let (difference, status) = match (&ledger, lodged) {
            (_, None) if large || through_stp => (Value::Null, "not_required"),
            (_, Some(_)) if large => (Value::Null, "should_be_blank"),
            (None, _) => (Value::Null, "not_supplied"),
            // The ATO asks for a blank box where there is nothing to report.
            (Some(ledger), None) if ledger.whole.is_zero() => (Value::Null, "not_required"),
            (Some(_), None) => (Value::Null, "not_reported"),
            (Some(ledger), Some(lodged)) => compare(&ledger.whole, lodged)?,
        };
        Ok(json!({
            "ledger": ledger.as_ref().map(|l| l.exact.to_sci_string()),
            "ledger_whole_dollars": ledger.as_ref().map(|l| l.whole.to_sci_string()),
            "lodged": lodged.map(Decimal::to_sci_string),
            "difference": difference,
            "status": status,
        }))
    }

    /// One period's withholding labels beside payroll, and the statement's own sums.
    pub(crate) fn evaluate(
        &self,
        period: &str,
        figures: Option<&Map<String, Value>>,
    ) -> Result<Value> {
        let mut labels = Map::new();
        for label in LABELS {
            let lodged = figure(figures, label);
            labels.insert(
                label.into(),
                self.label_row(label, period, lodged.as_ref())?,
            );
        }
        let sums: Vec<Value> = [
            sum_check(figures, "W5", &PARTS)?,
            sum_check(figures, "4", &["W5"])?,
        ]
        .into_iter()
        .flatten()
        .collect();
        Ok(json!({"labels": labels, "sums": sums}))
    }

    pub(crate) fn record_facts(
        &self,
        facts: &mut Map<String, Value>,
        not_decided: &mut Vec<Value>,
    ) {
        let mut used = Map::new();
        for (key, flag) in [
            ("large_withholder", self.large_withholder),
            ("single_touch_payroll", self.single_touch_payroll),
        ] {
            if let Some(flag) = flag {
                used.insert(key.into(), json!(flag));
            }
        }
        used.insert("rounding".into(), json!(ROUNDING));
        used.insert(
            "source_checked".into(),
            constants()["bas"]["PAYG_WITHHOLDING_CHECKED"].clone(),
        );
        facts.insert("payg_withholding".into(), Value::Object(used));
        // The last standing limit lists the labels compared, which now include these.
        not_decided.pop();
        not_decided.push(json!(LABELS_NOT_DECIDED));
        not_decided.extend(NOT_DECIDED.map(|note| json!(note)));
    }
}
