// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The year to date: the lodged periods and the current draft against the ledger's totals.
//!
//! It reads the rows that the period comparisons already produced, so it has no label rule
//! of its own.

use crate::Result;
use crate::arithmetic;
use crate::bas::Period;
use crate::bas_withholding::Totals;
use crate::bas_withholding::parse_totals;
use crate::date;
use crate::decimal::Decimal;
use crate::field;
use crate::pytext;
use jiff::civil::Date;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use std::iter::repeat_n;

const ROUNDING: &str = "Each period's ledger figure is rounded down to whole dollars, so the \
    lodged figures can add to less than the year's total. The cents dropped are worked out \
    from each period's figure, and allowed to be at most $0.99 for a period without one.";
const NOT_DECIDED: [&str; 2] = [
    "Whether a period that differs changed after it was lodged or was wrong when lodged, and \
     whether to revise it or correct it on a later statement.",
    "Whether the supplied year-to-date ledger totals are complete and use the same GST basis \
     as the periods.",
];

pub(crate) struct YearToDate<'a> {
    start: String,
    end: String,
    ledger: Totals<'a>,
    /// The periods in the year, in date order, as indexes into the supplied periods.
    periods: Vec<usize>,
    /// The period not lodged yet, as an index into the supplied periods.
    pub(crate) draft: Option<usize>,
}

/// One label's row for one period.
struct Entry<'a> {
    period: &'a Value,
    /// The ledger figure, exact and in whole dollars, where one was supplied.
    ledger: Option<(Decimal, Decimal)>,
    lodged: Option<Decimal>,
    /// Whether the ATO does not want this label from the client, though it has an amount.
    exempt: bool,
    draft: bool,
}

impl<'a> Entry<'a> {
    /// `has_lines` is whether the period has ledger lines, without which GST has no figure.
    fn new(period: &'a Value, label: &str, has_lines: bool, draft: bool) -> Self {
        let gst = period["labels"].get(label);
        let row = gst.unwrap_or_else(|| find_row(period, label));
        let ledger = amount(row, "ledger").zip(amount(row, "ledger_whole_dollars"));
        let ledger = ledger.filter(|_| gst.is_none() || has_lines);
        let nothing = ledger.as_ref().is_some_and(|(_, whole)| whole.is_zero());
        Self {
            period,
            lodged: amount(row, "lodged"),
            exempt: row["status"] == "not_required" && !nothing,
            ledger,
            draft,
        }
    }

    /// Whether the label has a lodged figure or a whole dollar to report.
    fn has_amount(&self) -> bool {
        let ledger = self.ledger.as_ref();
        self.lodged.is_some() || ledger.is_some_and(|(_, whole)| !whole.is_zero())
    }

    fn is_lodged(&self) -> bool {
        self.period["lodged"] == true
    }
}

/// The periods from `start` to `end` in date order, as indexes, if they cover it with no gap.
fn select_periods(periods: &[Period], start: Date, end: Date) -> Result<Vec<usize>> {
    let mut inside: Vec<usize> = (0..periods.len())
        .filter(|i| periods[*i].end >= start && periods[*i].start <= end)
        .collect();
    inside.sort_by_key(|i| periods[*i].start);
    let edges = inside.first().zip(inside.last());
    let whole = edges
        .is_some_and(|(first, last)| periods[*first].start == start && periods[*last].end == end);
    let joined =
        |pair: &[usize]| periods[pair[1]].start.yesterday().ok() == Some(periods[pair[0]].end);
    if !whole || !inside.windows(2).all(joined) {
        return Err(format!(
            "periods must cover year_to_date exactly, from {start} to {end}, with no gap."
        ));
    }
    Ok(inside)
}

/// Read the optional `year_to_date` object; absent or null leaves every output as it was.
pub(crate) fn parse<'a>(
    input: &'a Value,
    periods: &[Period],
    labels: &[&str],
) -> Result<Option<YearToDate<'a>>> {
    let Some(value) = input.get("year_to_date").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let fields = ["start", "end", "draft", "ledger"];
    let mut keys = value.as_object().into_iter().flat_map(Map::keys);
    if let Some(key) = keys.find(|key| !fields.contains(&key.as_str())) {
        let key = pytext::repr(key);
        return Err(format!("Unknown year_to_date field {key}."));
    }
    let dates = date(field(value, "start")).zip(date(field(value, "end")));
    let (start, end) = dates
        .filter(|(start, end)| start <= end)
        .ok_or("year_to_date needs a start on or before its end.")?;
    let inside = select_periods(periods, start, end)?;
    let draft = match field(value, "draft") {
        Value::Null => None,
        name => Some(
            inside
                .iter()
                .copied()
                .find(|i| *name == periods[*i].label.as_str())
                .ok_or("year_to_date draft must be the label of a period in it, or null.")?,
        ),
    };
    let end = end.to_string();
    let ledger = parse_totals(&end, field(value, "ledger"), "year_to_date ledger", labels)?;
    Ok(Some(YearToDate {
        start: start.to_string(),
        end,
        ledger,
        periods: inside,
        draft,
    }))
}

/// The amount at `key` of a row.
fn amount(row: &Value, key: &str) -> Option<Decimal> {
    row[key].as_str().and_then(|text| Decimal::parse(text).ok())
}

/// The row for a label other than GST in a period's output.
fn find_row<'a>(period: &'a Value, label: &str) -> &'a Value {
    let withholding = period["payg_withholding"]["labels"].get(label);
    withholding.unwrap_or(&period["activity_summary"]["labels"][label])
}

fn sum<'a>(amounts: impl Iterator<Item = &'a Decimal>) -> Result<Decimal> {
    let mut total = Decimal::from_int(0);
    for amount in amounts {
        total = arithmetic(total.add(amount))?;
    }
    Ok(total)
}

impl YearToDate<'_> {
    /// Each label's lodged figures beside the ledger's total, naming the periods that differ.
    /// `has_lines` says which periods have ledger lines: without any, GST has no figure.
    pub(crate) fn evaluate(
        &self,
        periods: &[Value],
        has_lines: &[bool],
        labels: &[&str],
    ) -> Result<Value> {
        let mut rows = Map::new();
        for label in labels {
            let entries: Vec<Entry<'_>> = self
                .periods
                .iter()
                .map(|i| Entry::new(&periods[*i], label, has_lines[*i], self.draft == Some(*i)))
                .collect();
            let supplied = self.ledger.get(label);
            if supplied.is_some() || entries.iter().any(Entry::has_amount) {
                rows.insert((*label).into(), build_row(supplied, &entries)?);
            }
        }
        let not_lodged: Vec<&Value> = self
            .periods
            .iter()
            .map(|i| &periods[*i])
            .filter(|period| period["lodged"] == false)
            .map(|period| &period["period"])
            .collect();
        Ok(json!({
            "start": self.start,
            "end": self.end,
            "draft": self.draft.map(|i| &periods[i]["period"]),
            "periods": self.periods.iter().map(|i| &periods[*i]["period"]).collect::<Vec<_>>(),
            "not_lodged": not_lodged,
            "labels": rows,
        }))
    }
}

/// The lodged periods whose own figure differs from the ledger, and the net of those
/// differences.
fn changes(entries: &[Entry<'_>]) -> Result<(Vec<Value>, Decimal)> {
    let zero = Decimal::from_int(0);
    let (mut changed, mut net) = (Vec::new(), zero.clone());
    for entry in entries.iter().filter(|e| e.is_lodged() && !e.exempt) {
        let Some((_, whole)) = &entry.ledger else {
            continue;
        };
        let difference = arithmetic(whole.sub(entry.lodged.as_ref().unwrap_or(&zero)))?;
        if !difference.is_zero() {
            net = arithmetic(net.add(&difference))?;
            changed.push(json!({
                "period": entry.period["period"],
                "draft": entry.draft,
                "ledger_whole_dollars": whole.to_sci_string(),
                "lodged": entry.lodged.as_ref().map(Decimal::to_sci_string),
                "difference": difference.to_sci_string(),
            }));
        }
    }
    Ok((changed, net))
}

/// The year's ledger total against the lodged figures.
struct Gap {
    /// What the lodged figures leave out, with amounts the ATO does not want set aside.
    difference: Decimal,
    /// Whether that is only the cents that rounding drops.
    only_cents: bool,
    /// What the periods' own ledger figures leave out, where every period has one.
    not_in_periods: Option<Decimal>,
}

impl Gap {
    fn new(supplied: &Decimal, lodged: &Decimal, entries: &[Entry<'_>]) -> Result<Self> {
        let known: Vec<_> = entries.iter().filter_map(|e| e.ledger.as_ref()).collect();
        let set_aside = entries.iter().filter(|entry| entry.exempt);
        let set_aside = set_aside.filter_map(|entry| entry.ledger.as_ref());
        let exempt = sum(set_aside.map(|(_, whole)| whole))?;
        let difference = arithmetic(supplied.sub(&exempt).and_then(|left| left.sub(lodged)))?;
        let exact = sum(known.iter().map(|(exact, _)| exact))?;
        let whole = sum(known.iter().map(|(_, whole)| whole))?;
        // The known cents, then at most $0.99 for each period with no figure.
        let rest = arithmetic(difference.add(&whole).and_then(|total| total.sub(&exact)))?;
        let unknown = entries.len() - known.len();
        let most = arithmetic(Decimal::parse("0.99"))?;
        let most = sum(repeat_n(&most, unknown))?;
        let below = arithmetic(rest.lt(&Decimal::from_int(0)))?;
        let above = arithmetic(most.lt(&rest))?;
        let not_in_periods = arithmetic(supplied.sub(&exact))?;
        Ok(Self {
            only_cents: !(below || above),
            difference,
            not_in_periods: (unknown == 0).then_some(not_in_periods),
        })
    }
}

fn build_row(supplied: Option<&Decimal>, entries: &[Entry<'_>]) -> Result<Value> {
    let lodged = sum(entries.iter().filter_map(|entry| entry.lodged.as_ref()))?;
    let any_lodged = entries.iter().any(|entry| entry.lodged.is_some());
    let (changed, net) = changes(entries)?;
    let gap = supplied.map(|total| Gap::new(total, &lodged, entries));
    let gap = gap.transpose()?;
    // A period not lodged, or an amount the ATO does not want that is not known.
    let unknown = |e: &Entry<'_>| !e.is_lodged() || (e.exempt && e.ledger.is_none());
    let under_a_dollar = |total: &Decimal| arithmetic(total.lt(&Decimal::from_int(1)));
    let nil = !any_lodged && supplied.map(under_a_dollar).transpose()? == Some(true);
    let unchecked = !nil && entries.iter().any(|entry| entry.ledger.is_none());
    let status = match &gap {
        _ if entries.iter().all(|entry| entry.exempt) => "not_required",
        None => "not_supplied",
        Some(_) if entries.iter().any(unknown) => "not_supplied",
        Some(gap) if gap.only_cents && changed.is_empty() && unchecked => "total_only",
        Some(gap) if gap.only_cents && changed.is_empty() && any_lodged => "matches",
        Some(gap) if gap.only_cents && changed.is_empty() => "not_required",
        Some(gap) if gap.only_cents && net.is_zero() => "offsets",
        Some(_) if any_lodged => "differs",
        Some(_) => "not_reported",
    };
    let shown = gap
        .as_ref()
        .filter(|_| ["differs", "not_reported"].contains(&status));
    let names = |keep: &dyn Fn(&Entry<'_>) -> bool| -> Vec<Value> {
        let kept = entries.iter().filter(|entry| keep(entry));
        kept.map(|entry| entry.period["period"].clone()).collect()
    };
    let not_in_periods = gap.as_ref().and_then(|gap| gap.not_in_periods.as_ref());
    Ok(json!({
        "ledger": supplied.map(Decimal::to_sci_string),
        "lodged": any_lodged.then(|| lodged.to_sci_string()),
        "difference": shown.map(|gap| gap.difference.to_sci_string()),
        "status": status,
        "changed": changed,
        "no_period_figure": names(&|entry| entry.ledger.is_none()),
        "left_blank": names(&|entry| entry.lodged.is_none() && !entry.exempt),
        "not_in_periods": not_in_periods.map(Decimal::to_sci_string),
    }))
}

pub(crate) fn record_facts(facts: &mut Map<String, Value>, not_decided: &mut Vec<Value>) {
    facts.insert("year_to_date".into(), json!({"rounding": ROUNDING}));
    not_decided.extend(NOT_DECIDED.map(|note| json!(note)));
}
