// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The activity statement's summary: 8A, 8B and 9 and the labels they add.
//!
//! The sums are those printed on the ATO's sample statements, named by
//! `ACTIVITY_SUMMARY` in `constants.json`. Each form prints only the labels it has.

use crate::Result;
use crate::arithmetic;
use crate::bas_withholding::Expected;
use crate::bas_withholding::Totals;
use crate::bas_withholding::compare;
use crate::bas_withholding::expected;
use crate::bas_withholding::figure;
use crate::bas_withholding::parse_totals;
use crate::bas_withholding::replace_labels_note;
use crate::bas_withholding::row;
use crate::bas_withholding::sum_check;
use crate::constants;
use crate::decimal::Decimal;
use crate::pytext;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

/// The labels 8A adds: amounts owed to the ATO.
const OWED: [&str; 9] = ["1A", "1C", "1E", "4", "5A", "6A", "7", "7A", "7C"];
/// The labels 8B adds: amounts the ATO owes.
const CREDITS: [&str; 6] = ["1B", "1D", "1F", "5B", "6B", "7D"];
/// The labels whose figures the caller supplies. The ledger gives 1A and 1B, and payroll 4.
const SUPPLIED: [&str; 12] = [
    "1C", "1E", "5A", "6A", "7", "7A", "7C", "1D", "1F", "5B", "6B", "7D",
];
const ROUNDING: &str = "Each figure is rounded down to whole dollars, then 8A and 8B add the \
    rounded figures. 9 is the larger of 8A and 8B less the smaller.";
const NOT_DECIDED: [&str; 2] = [
    "Whether the supplied activity_summary figures are right, and which labels the client's own \
     statement prints. Some statements have no 8A or 8B.",
    "Whether a refund at 9 is paid or offset against another tax debt.",
];

pub(crate) struct Summary<'a>(BTreeMap<&'a str, Totals<'a>>);

/// The figures behind 1A, 1B and the withholding total for one period. With no ledger line
/// in the period there is no figure, which is not nil.
pub(crate) struct Behind<'a> {
    pub(crate) sales_gst: Option<&'a Decimal>,
    pub(crate) purchases_gst: Option<&'a Decimal>,
    pub(crate) withheld: Option<Expected>,
    /// Where the statement carries the withholding total: 4, or W5 with no summary section.
    pub(crate) withheld_label: &'static str,
}

/// A total worked out from the figures behind its labels.
struct Total {
    sum: Expected,
    /// Lodged labels with no usable figure behind them, so the total is not known.
    unknown: Vec<&'static str>,
    /// Labels neither lodged nor supplied, which add nothing.
    left_blank: Vec<&'static str>,
}

pub(crate) fn supports(label: &str) -> bool {
    OWED.contains(&label) || CREDITS.contains(&label) || ["8A", "8B", "9"].contains(&label)
}

/// Read the optional `activity_summary` object; absent or null leaves every output as it was.
pub(crate) fn parse<'a>(input: &'a Value, known: &BTreeSet<&str>) -> Result<Option<Summary<'a>>> {
    let Some(value) = input.get("activity_summary").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let raw = value
        .as_object()
        .ok_or("activity_summary must be an object keyed by period label, or null.")?;
    let mut periods = BTreeMap::new();
    for (period, value) in raw {
        if !known.contains(period.as_str()) {
            return Err(format!(
                "activity_summary for unknown period {}.",
                pytext::repr(period)
            ));
        }
        let totals = parse_totals(period, value, "activity_summary", &SUPPLIED)?;
        periods.insert(period.as_str(), totals);
    }
    Ok(Some(Summary(periods)))
}

/// A ledger total, or `None` where it is negative, which no label can report.
fn from_ledger(total: &Decimal) -> Result<Option<Expected>> {
    if arithmetic(total.lt(&Decimal::from_int(0)))? {
        return Ok(None);
    }
    Expected::rounded(total).map(Some)
}

fn payable_or_refundable(owed: &Decimal, credits: &Decimal) -> Result<&'static str> {
    Ok(if arithmetic(owed.gt(credits))? {
        "payable"
    } else if arithmetic(owed.lt(credits))? {
        "refundable"
    } else {
        "nil"
    })
}

/// The larger of 2 totals less the smaller.
fn net(owed: &Decimal, credits: &Decimal) -> Result<Decimal> {
    arithmetic(owed.sub(credits).and_then(|net| net.abs()))
}

/// `parts` with label 4 replaced by the label that carries the withholding total.
fn boxes(parts: &[&'static str], withheld_label: &'static str) -> Vec<&'static str> {
    let carried = |part: &&'static str| if *part == "4" { withheld_label } else { *part };
    parts.iter().map(carried).collect()
}

fn total(
    parts: &[&'static str],
    behind: &BTreeMap<&str, Expected>,
    figures: Option<&Map<String, Value>>,
) -> Result<Total> {
    let mut out = Total {
        sum: Expected::zero(),
        unknown: Vec::new(),
        left_blank: Vec::new(),
    };
    for part in parts {
        match behind.get(part) {
            Some(amount) => out.sum.add(amount)?,
            None if figure(figures, part).is_some() => out.unknown.push(*part),
            None => out.left_blank.push(*part),
        }
    }
    Ok(out)
}

/// 8A or 8B beside the figures behind the labels it adds.
fn total_row(
    label: &str,
    parts: &[&'static str],
    total: &Total,
    behind: &BTreeMap<&str, Expected>,
    figures: Option<&Map<String, Value>>,
) -> Result<Value> {
    let lodged = figure(figures, label);
    // The ATO's statements print 8A or 8B only where they have more than 1 label to add.
    let above_nil = |part: &&&str| behind.get(**part).is_some_and(|f| !f.whole.is_zero());
    let one_label = parts.iter().filter(above_nil).count() < 2;
    let known = total.unknown.is_empty().then_some(&total.sum);
    let fixed = (known.is_some() && lodged.is_none() && one_label).then_some("not_required");
    let mut out = row(known, lodged.as_ref(), fixed)?;
    out["not_supplied"] = json!(total.unknown);
    out["left_blank"] = json!(total.left_blank);
    Ok(out)
}

/// A lodged 8A or 8B, or the sum of its lodged labels where that box is blank.
fn lodged_total(
    figures: Option<&Map<String, Value>>,
    label: &str,
    parts: &[&str],
) -> Result<Option<Decimal>> {
    let mut total = figure(figures, label);
    if total.is_none() {
        for amount in parts.iter().filter_map(|part| figure(figures, part)) {
            let so_far = total.unwrap_or(Decimal::from_int(0));
            total = Some(arithmetic(so_far.add(&amount))?);
        }
    }
    Ok(total)
}

/// The lodged 9 beside the statement's own 8A and 8B.
fn net_check(
    figures: Option<&Map<String, Value>>,
    owed: &[&str],
    credits: &[&str],
) -> Result<Option<Value>> {
    let Some(lodged) = figure(figures, "9") else {
        return Ok(None);
    };
    let owed = lodged_total(figures, "8A", owed)?;
    let credits = lodged_total(figures, "8B", credits)?;
    let mut out = json!({
        "label": "9",
        "adds": ["8A"],
        "less": ["8B"],
        "lodged": lodged.to_sci_string(),
        "sum": null,
        "difference": null,
        "direction": null,
        "status": "not_supplied",
    });
    if owed.is_some() || credits.is_some() {
        let owed = owed.unwrap_or(Decimal::from_int(0));
        let credits = credits.unwrap_or(Decimal::from_int(0));
        let sum = net(&owed, &credits)?;
        let (difference, status) = compare(&sum, &lodged)?;
        out["sum"] = json!(sum.to_sci_string());
        out["difference"] = difference;
        out["direction"] = json!(payable_or_refundable(&owed, &credits)?);
        out["status"] = json!(status);
    }
    Ok(Some(out))
}

impl Summary<'_> {
    /// Whether summary figures were supplied for this period.
    pub(crate) fn covers(&self, period: &str) -> bool {
        self.0.get(period).is_some_and(|totals| !totals.is_empty())
    }

    /// One period's summary labels beside the figures behind them, and the statement's sums.
    pub(crate) fn evaluate(
        &self,
        period: &str,
        figures: Option<&Map<String, Value>>,
        given: Behind<'_>,
    ) -> Result<Value> {
        let nothing = Totals::new();
        let supplied = self.0.get(period).unwrap_or(&nothing);
        let mut behind = BTreeMap::new();
        let mut labels = Map::new();
        for label in SUPPLIED {
            let amount = expected(supplied, &[label])?;
            let lodged = figure(figures, label);
            labels.insert(label.into(), row(amount.as_ref(), lodged.as_ref(), None)?);
            behind.extend(amount.map(|amount| (label, amount)));
        }
        for (label, ledger) in [("1A", given.sales_gst), ("1B", given.purchases_gst)] {
            let amount = ledger.map(from_ledger).transpose()?.flatten();
            behind.extend(amount.map(|amount| (label, amount)));
        }
        behind.extend(given.withheld.map(|amount| (given.withheld_label, amount)));

        let owed_labels = boxes(&OWED, given.withheld_label);
        let owed = total(&owed_labels, &behind, figures)?;
        let credits = total(&CREDITS, &behind, figures)?;
        for (label, parts, total) in [
            ("8A", owed_labels.as_slice(), &owed),
            ("8B", CREDITS.as_slice(), &credits),
        ] {
            let out = total_row(label, parts, total, &behind, figures)?;
            labels.insert(label.into(), out);
        }
        let known = owed.unknown.is_empty() && credits.unknown.is_empty();
        let result = Expected {
            exact: net(&owed.sum.exact, &credits.sum.exact)?,
            whole: net(&owed.sum.whole, &credits.sum.whole)?,
        };
        let lodged = figure(figures, "9");
        let mut nine = row(known.then_some(&result), lodged.as_ref(), None)?;
        let direction = payable_or_refundable(&owed.sum.whole, &credits.sum.whole)?;
        nine["direction"] = json!(known.then_some(direction));
        labels.insert("9".into(), nine);

        let sums: Vec<Value> = [
            sum_check(figures, "8A", &owed_labels)?,
            sum_check(figures, "8B", &CREDITS)?,
            net_check(figures, &owed_labels, &CREDITS)?,
        ]
        .into_iter()
        .flatten()
        .collect();
        Ok(json!({"labels": labels, "sums": sums}))
    }
}

pub(crate) fn record_facts(
    facts: &mut Map<String, Value>,
    not_decided: &mut Vec<Value>,
    withholding: bool,
) {
    facts.insert(
        "activity_summary".into(),
        json!({
            "rounding": ROUNDING,
            "source_checked": constants()["bas"]["ACTIVITY_SUMMARY_CHECKED"],
        }),
    );
    let withholding = if withholding { "W1 to W5, " } else { "" };
    let note = format!(
        "Labels other than G1, G2, G3, G10, G11, {withholding}8A, 8B, the labels they add and 9, \
         adjustments (GST Act Division 19), and GST on imports in the ledger."
    );
    replace_labels_note(not_decided, &note);
    not_decided.extend(NOT_DECIDED.map(|note| json!(note)));
}
