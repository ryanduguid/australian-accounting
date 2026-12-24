// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The activity statement's summary: 8A, 8B and 9 and the labels they add.
//!
//! The sums are those printed on the ATO's sample statements, named by
//! `ACTIVITY_SUMMARY` in `constants.json`. Each form prints only the labels it has.

use crate::Result;
use crate::arithmetic;
use crate::bas_withholding::Carried;
use crate::bas_withholding::Expected;
use crate::bas_withholding::PARTS;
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
pub(crate) const SUPPLIED: [&str; 12] = [
    "1C", "1E", "5A", "6A", "7", "7A", "7C", "1D", "1F", "5B", "6B", "7D",
];
const ROUNDING: &str = "Each figure is rounded down to whole dollars, then 8A and 8B add the \
    rounded figures. 9 is the larger of 8A and 8B less the smaller.";
const NOT_DECIDED: [&str; 2] = [
    "Whether the supplied activity_summary figures are right, and which labels the client's own \
     statement prints. Some statements have no 8A, 8B or 9, and some ask for 8A and 8B even \
     with 1 amount to add.",
    "Whether a refund at 9 is paid or offset against another tax debt.",
];

/// What the caller supplied for one period.
#[derive(Default)]
struct Supplied<'a> {
    totals: Totals<'a>,
    /// Labels given as null: the caller has no figure for them.
    null: Vec<&'a str>,
}

pub(crate) struct Summary<'a>(BTreeMap<&'a str, Supplied<'a>>);

/// The figure behind each label. `None` marks a label whose amount is not known, which is
/// not nil. A label with nothing behind it has no entry.
type Figures<'a> = BTreeMap<&'a str, Option<Expected>>;

/// The figures behind 1A, 1B and the withholding total for one period. With no ledger line
/// in the period there is no figure, which is not nil.
pub(crate) struct Behind<'a> {
    pub(crate) sales_gst: Option<&'a Decimal>,
    pub(crate) purchases_gst: Option<&'a Decimal>,
    pub(crate) withheld: Carried,
}

/// A total worked out from the figures behind its labels.
struct Total {
    /// `None` where no label has a figure, or where one is `unknown`.
    sum: Option<Expected>,
    /// Labels with an amount that is not known.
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
        let nulls = value.as_object().into_iter().flatten();
        let nulls = nulls.filter(|(_, amount)| amount.is_null());
        let null = nulls.map(|(label, _)| label.as_str()).collect();
        periods.insert(period.as_str(), Supplied { totals, null });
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

/// `parts` with label 4 replaced by the labels that carry the withholding total.
fn with_withheld(parts: &[&'static str], carriers: &[&'static str]) -> Vec<&'static str> {
    let labels = parts.iter().flat_map(|part| match *part {
        "4" => carriers.to_vec(),
        part => vec![part],
    });
    labels.collect()
}

fn total(
    parts: &[&'static str],
    behind: &Figures<'_>,
    figures: Option<&Map<String, Value>>,
) -> Result<Total> {
    let mut sum = Expected::zero();
    let (mut unknown, mut left_blank) = (Vec::new(), Vec::new());
    for part in parts {
        match behind.get(part) {
            Some(Some(amount)) => sum.add(amount)?,
            None if figure(figures, part).is_none() => left_blank.push(*part),
            _ => unknown.push(*part),
        }
    }
    let known = unknown.is_empty() && left_blank.len() < parts.len();
    Ok(Total {
        sum: known.then_some(sum),
        unknown,
        left_blank,
    })
}

/// 8A or 8B beside the figures behind the labels it adds.
fn total_row(
    parts: &[&'static str],
    total: &Total,
    behind: &Figures<'_>,
    lodged: Option<&Decimal>,
) -> Result<Value> {
    // Most of the ATO's statements ask for 8A or 8B only with more than 1 label to add.
    let above_nil = |part: &&&str| {
        let amount = behind.get(**part).and_then(Option::as_ref);
        amount.is_some_and(|amount| !amount.whole.is_zero())
    };
    let one_label = parts.iter().filter(above_nil).count() < 2;
    let blank = lodged.is_none() && total.unknown.is_empty() && one_label;
    let mut out = row(total.sum.as_ref(), lodged, blank.then_some("not_required"))?;
    out["not_supplied"] = json!(total.unknown);
    out["left_blank"] = json!(total.left_blank);
    Ok(out)
}

/// Whole-dollar 8A and 8B for 9. A side with no figure and nothing lodged is nil, but not both.
fn sides(
    owed: &Total,
    credits: &Total,
    figures: Option<&Map<String, Value>>,
) -> Option<(Decimal, Decimal)> {
    let side = |total: &Total, label: &str| match &total.sum {
        Some(sum) => Some(sum.whole.clone()),
        None if total.unknown.is_empty() && figure(figures, label).is_none() => {
            Some(Decimal::from_int(0))
        }
        None => None,
    };
    if owed.sum.is_none() && credits.sum.is_none() {
        return None;
    }
    side(owed, "8A").zip(side(credits, "8B"))
}

/// 9 beside the net of the figures. `lodged_direction` is the way the statement's own 8A and
/// 8B point: 9 has no sign, so an equal amount the other way still differs.
fn net_row(
    sides: Option<(Decimal, Decimal)>,
    lodged: Option<&Decimal>,
    lodged_direction: Option<&str>,
) -> Result<Value> {
    let mut result = None;
    let mut direction = None;
    if let Some((owed, credits)) = sides {
        result = Some(Expected::rounded(&net(&owed, &credits)?)?);
        direction = Some(payable_or_refundable(&owed, &credits)?);
    }
    let mut out = row(result.as_ref(), lodged, None)?;
    let opposite = matches!(
        (direction, lodged_direction),
        (Some("payable"), Some("refundable")) | (Some("refundable"), Some("payable"))
    );
    if let (Some(result), Some(lodged), true) = (&result, lodged, opposite) {
        let swing = arithmetic(result.whole.add(lodged))?;
        out["difference"] = json!(swing.to_sci_string());
        out["status"] = json!("differs");
    }
    // To the cent, the net can point the other way from the whole dollars that the ATO nets.
    out.as_object_mut().map(|out| out.remove("ledger"));
    out["direction"] = json!(direction);
    out["lodged_direction"] = json!(lodged_direction);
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

/// The lodged 8A, 8B and 9 against the statement's own labels.
fn sum_checks(
    figures: Option<&Map<String, Value>>,
    withheld_label: &'static str,
) -> Result<Vec<Value>> {
    // Some statements that ask only for withholding have no W5 box, and 9 adds its parts.
    let no_total = withheld_label == "W5" && figure(figures, "W5").is_none();
    let carriers = [withheld_label];
    let owed = with_withheld(&OWED, if no_total { &PARTS } else { &carriers });
    let checks = [
        sum_check(figures, "8A", &owed)?,
        sum_check(figures, "8B", &CREDITS)?,
        net_check(figures, &owed, &CREDITS)?,
    ];
    Ok(checks.into_iter().flatten().collect())
}

/// Whether the lodged 8A, 8B and 9 are only the sums of the other lodged labels, so that they
/// hide no amount.
pub(crate) fn adds_up(
    figures: Option<&Map<String, Value>>,
    withheld_label: &'static str,
) -> Result<bool> {
    let checks = sum_checks(figures, withheld_label)?;
    Ok(checks.iter().all(|check| check["status"] == "matches"))
}

impl Summary<'_> {
    /// Whether summary figures were supplied for this period.
    pub(crate) fn covers(&self, period: &str) -> bool {
        self.0.get(period).is_some_and(|s| !s.totals.is_empty())
    }

    /// One period's summary labels beside the figures behind them, and the statement's sums.
    pub(crate) fn evaluate(
        &self,
        period: &str,
        figures: Option<&Map<String, Value>>,
        given: Behind<'_>,
    ) -> Result<Value> {
        let nothing = Supplied::default();
        let supplied = self.0.get(period).unwrap_or(&nothing);
        let withheld_label = given.withheld.label;
        let mut behind: Figures<'_> = supplied.null.iter().map(|label| (*label, None)).collect();
        let mut labels = Map::new();
        for label in SUPPLIED {
            let amount = expected(&supplied.totals, &[label])?;
            let lodged = figure(figures, label);
            labels.insert(label.into(), row(amount.as_ref(), lodged.as_ref(), None)?);
            behind.extend(amount.map(|amount| (label, Some(amount))));
        }
        for (label, ledger) in [("1A", given.sales_gst), ("1B", given.purchases_gst)] {
            let amount = ledger.map(from_ledger).transpose()?;
            behind.extend(amount.map(|amount| (label, amount)));
        }
        if given.withheld.amount.is_some() || given.withheld.unknown {
            behind.insert(withheld_label, given.withheld.amount);
        }

        let owed_labels = with_withheld(&OWED, &[withheld_label]);
        let owed = total(&owed_labels, &behind, figures)?;
        let credits = total(&CREDITS, &behind, figures)?;
        for (label, parts, total) in [
            ("8A", owed_labels.as_slice(), &owed),
            ("8B", CREDITS.as_slice(), &credits),
        ] {
            let lodged = figure(figures, label);
            let out = total_row(parts, total, &behind, lodged.as_ref())?;
            labels.insert(label.into(), out);
        }
        let sums = sum_checks(figures, withheld_label)?;
        let nine = sums.iter().find(|check| check["label"] == "9");
        let lodged_direction = nine.and_then(|check| check["direction"].as_str());
        let lodged = figure(figures, "9");
        let sides = sides(&owed, &credits, figures);
        let nine = net_row(sides, lodged.as_ref(), lodged_direction)?;
        labels.insert("9".into(), nine);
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
