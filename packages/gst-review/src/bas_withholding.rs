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
pub(crate) const PARTS: [&str; 3] = ["W2", "W4", "W3"];
pub(crate) const PAYROLL_LABELS: [&str; 4] = ["W1", "W2", "W3", "W4"];
const FIELDS: [&str; 4] = [
    "payroll",
    "large_withholder",
    "single_touch_payroll",
    "summary_section",
];
const ROUNDING: &str = "Each payroll total is rounded down to whole dollars. W5 and 4 add the \
    rounded W2, W4 and W3.";
const LABELS_NOT_DECIDED: &str = "Labels other than G1, G2, G3, G10, G11, 1A, 1B, W1 to W5 and 4, \
    adjustments (GST Act Division 19), and GST on imports.";
const NOT_DECIDED: [&str; 2] = [
    "Whether the payroll totals are right, whether each amount was paid or withheld in the \
     period, and whether each payment belongs at its label. The ATO leaves salary sacrificed \
     amounts, super contributions and payments withheld because no ABN was quoted out of W1.",
    "Whether the client is a large withholder, reports through Single Touch Payroll, has a \
     statement with a summary section or has to report a label at all. Those facts are the \
     caller's.",
];

pub(crate) type Totals<'a> = BTreeMap<&'a str, Decimal>;

/// What the caller supplied for one period. A flag that was not stated is `None`.
#[derive(Default)]
struct Supplied<'a> {
    payroll: Totals<'a>,
    large_withholder: Option<bool>,
    single_touch_payroll: Option<bool>,
    summary_section: Option<bool>,
}

pub(crate) struct Withholding<'a>(BTreeMap<&'a str, Supplied<'a>>);

fn flag(period: &str, input: &Map<String, Value>, key: &str) -> Result<Option<bool>> {
    match input.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_bool().map(Some).ok_or_else(|| {
            format!(
                "payg_withholding {key} for {} must be a boolean.",
                pytext::repr(period)
            )
        }),
    }
}

/// One period's totals by label from the input `name`, which takes only `labels`.
pub(crate) fn parse_totals<'a>(
    period: &str,
    value: &'a Value,
    name: &str,
    labels: &[&str],
) -> Result<Totals<'a>> {
    let raw = value
        .as_object()
        .ok_or_else(|| format!("{name} for {} must be an object.", pytext::repr(period)))?;
    let mut totals = Totals::new();
    for (label, amount) in raw {
        if !labels.contains(&label.as_str()) {
            return Err(format!(
                "Unsupported {name} label {} for {}: supply only {}.",
                pytext::repr(label),
                pytext::repr(period),
                labels.join(", ")
            ));
        }
        if amount.is_null() {
            continue;
        }
        let total = money(amount)
            .filter(|d| d.lt(&Decimal::from_int(0)) == Ok(false))
            .ok_or_else(|| {
                format!(
                    "{name} {label} for {} must be a non-negative Decimal, at most 2 decimal \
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
        .ok_or("payg_withholding must be an object keyed by period label, or null.")?;
    let mut periods = BTreeMap::new();
    for (period, value) in raw {
        if !known.contains(period.as_str()) {
            return Err(format!(
                "payg_withholding for unknown period {}.",
                pytext::repr(period)
            ));
        }
        periods.insert(period.as_str(), parse_period(period, value)?);
    }
    Ok(Some(Withholding(periods)))
}

fn parse_period<'a>(period: &str, value: &'a Value) -> Result<Supplied<'a>> {
    let raw = value.as_object().ok_or_else(|| {
        format!(
            "payg_withholding for {} must be an object.",
            pytext::repr(period)
        )
    })?;
    if let Some(key) = raw.keys().find(|key| !FIELDS.contains(&key.as_str())) {
        return Err(format!(
            "Unknown payg_withholding field {} for {}.",
            pytext::repr(key),
            pytext::repr(period)
        ));
    }
    let payroll = match raw.get("payroll").filter(|v| !v.is_null()) {
        Some(totals) => parse_totals(period, totals, "payroll", &PAYROLL_LABELS)?,
        None => Totals::new(),
    };
    Ok(Supplied {
        payroll,
        large_withholder: flag(period, raw, "large_withholder")?,
        single_touch_payroll: flag(period, raw, "single_touch_payroll")?,
        summary_section: flag(period, raw, "summary_section")?,
    })
}

/// A supplied figure in cents and in the whole dollars the statement takes.
pub(crate) struct Expected {
    pub(crate) exact: Decimal,
    pub(crate) whole: Decimal,
}

impl Expected {
    pub(crate) fn zero() -> Self {
        Self {
            exact: Decimal::from_int(0),
            whole: Decimal::from_int(0),
        }
    }

    pub(crate) fn rounded(exact: &Decimal) -> Result<Self> {
        Ok(Self {
            exact: exact.clone(),
            whole: arithmetic(exact.to_integral_rounded(Rounding::Down))?,
        })
    }

    pub(crate) fn add(&mut self, other: &Self) -> Result<()> {
        self.exact = arithmetic(self.exact.add(&other.exact))?;
        self.whole = arithmetic(self.whole.add(&other.whole))?;
        Ok(())
    }
}

/// The withholding total behind a period's statement.
pub(crate) struct Carried {
    pub(crate) amount: Option<Expected>,
    /// Where the statement carries it: 4, or W5 with no summary section.
    pub(crate) label: &'static str,
    /// Whether payroll or a lodged label shows withholding, but not all of it.
    pub(crate) unknown: bool,
}

/// The sum of `parts`, each rounded first, or `None` where one was not supplied.
pub(crate) fn expected(totals: &Totals<'_>, parts: &[&str]) -> Result<Option<Expected>> {
    let mut sum = Expected::zero();
    for part in parts {
        let Some(amount) = totals.get(part) else {
            return Ok(None);
        };
        sum.add(&Expected::rounded(amount)?)?;
    }
    Ok(Some(sum))
}

/// The difference and status of a lodged figure beside the figure it should equal.
pub(crate) fn compare(expected: &Decimal, lodged: &Decimal) -> Result<(Value, &'static str)> {
    if arithmetic(expected.equals(lodged))? {
        return Ok((Value::Null, "matches"));
    }
    let difference = arithmetic(expected.sub(lodged))?;
    Ok((json!(difference.to_sci_string()), "differs"))
}

pub(crate) fn figure(figures: Option<&Map<String, Value>>, label: &str) -> Option<Decimal> {
    figures.and_then(|f| f.get(label)).and_then(money)
}

/// A label's figure beside the lodged one. `fixed` is a status the caller's facts settle.
pub(crate) fn row(
    ledger: Option<&Expected>,
    lodged: Option<&Decimal>,
    fixed: Option<&'static str>,
) -> Result<Value> {
    let (difference, status) = match (fixed, ledger, lodged) {
        (Some(status), ..) => (Value::Null, status),
        (_, None, _) => (Value::Null, "not_supplied"),
        // The ATO asks for a blank box where there is nothing to report.
        (_, Some(ledger), None) if ledger.whole.is_zero() => (Value::Null, "not_required"),
        (_, Some(_), None) => (Value::Null, "not_reported"),
        (_, Some(ledger), Some(lodged)) => compare(&ledger.whole, lodged)?,
    };
    Ok(json!({
        "ledger": ledger.map(|l| l.exact.to_sci_string()),
        "ledger_whole_dollars": ledger.map(|l| l.whole.to_sci_string()),
        "lodged": lodged.map(Decimal::to_sci_string),
        "difference": difference,
        "status": status,
    }))
}

/// Replace the standing note that names the labels compared.
pub(crate) fn replace_labels_note(not_decided: &mut [Value], text: &str) {
    let names_labels = |note: &&mut Value| {
        note.as_str()
            .is_some_and(|text| text.starts_with("Labels other than"))
    };
    for note in not_decided.iter_mut().filter(names_labels) {
        *note = json!(text);
    }
}

pub(crate) fn sum_check(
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

impl Supplied<'_> {
    fn label_row(&self, label: &str, lodged: Option<&Decimal>) -> Result<Value> {
        let single = [label];
        let parts: &[&str] = if ["W5", "4"].contains(&label) {
            &PARTS
        } else {
            &single
        };
        let ledger = expected(&self.payroll, parts)?;
        let large = self.large_withholder == Some(true) && label != "W1";
        let through_stp = self.single_touch_payroll == Some(true) && label == "W1";
        // Some statements that ask only for withholding have no W5 box either.
        let no_box = self.summary_section == Some(false) && ["W5", "4"].contains(&label);
        let fixed = match lodged {
            None if large || through_stp || no_box => Some("not_required"),
            Some(_) if large => Some("should_be_blank"),
            _ => None,
        };
        row(ledger.as_ref(), lodged, fixed)
    }

    /// The withholding total the statement carries. A large withholder's statement has none.
    fn carried(&self, figures: Option<&Map<String, Value>>) -> Result<Carried> {
        let label = if self.summary_section == Some(false) {
            "W5"
        } else {
            "4"
        };
        let (mut amount, mut unknown) = (None, false);
        if self.large_withholder != Some(true) {
            amount = expected(&self.payroll, &PARTS)?;
            let lodged = |label: &&str| figure(figures, label).is_some();
            let reported = PARTS.iter().chain(&["W5"]).any(lodged);
            unknown = amount.is_none() && (reported || !self.payroll.is_empty());
        }
        Ok(Carried {
            amount,
            label,
            unknown,
        })
    }

    /// The facts the caller stated for this period.
    fn stated(&self) -> Value {
        let flags = [
            ("large_withholder", self.large_withholder),
            ("single_touch_payroll", self.single_touch_payroll),
            ("summary_section", self.summary_section),
        ];
        let stated = flags
            .into_iter()
            .filter_map(|(key, flag)| Some((key.to_owned(), json!(flag?))));
        Value::Object(stated.collect())
    }
}

impl Withholding<'_> {
    /// Whether payroll totals were supplied for this period.
    pub(crate) fn covers(&self, period: &str) -> bool {
        self.0.get(period).is_some_and(|s| !s.payroll.is_empty())
    }

    /// The withholding total behind a period's statement.
    pub(crate) fn carried(
        &self,
        period: &str,
        figures: Option<&Map<String, Value>>,
    ) -> Result<Carried> {
        let nothing = Supplied::default();
        self.0.get(period).unwrap_or(&nothing).carried(figures)
    }

    /// One period's withholding labels beside payroll, and the statement's own sums.
    pub(crate) fn evaluate(
        &self,
        period: &str,
        figures: Option<&Map<String, Value>>,
    ) -> Result<Value> {
        let nothing = Supplied::default();
        let supplied = self.0.get(period).unwrap_or(&nothing);
        let mut labels = Map::new();
        for label in LABELS {
            let lodged = figure(figures, label);
            labels.insert(label.into(), supplied.label_row(label, lodged.as_ref())?);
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
        let stated = self
            .0
            .iter()
            .map(|(period, supplied)| ((*period).to_owned(), supplied.stated()));
        facts.insert(
            "payg_withholding".into(),
            json!({
                "periods": Value::Object(stated.collect()),
                "rounding": ROUNDING,
                "source_checked": constants()["bas"]["PAYG_WITHHOLDING_CHECKED"],
            }),
        );
        replace_labels_note(not_decided, LABELS_NOT_DECIDED);
        not_decided.extend(NOT_DECIDED.map(|note| json!(note)));
    }
}
