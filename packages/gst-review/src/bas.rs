// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! BAS label attribution and whole-dollar comparison of supplied ledger facts.
use crate::Result;
use crate::VERSION;
use crate::arithmetic;
use crate::array;
use crate::bas_checks;
use crate::bas_correction;
use crate::bas_summary;
use crate::bas_summary::Summary;
use crate::bas_withholding;
use crate::bas_withholding::Carried;
use crate::bas_withholding::Withholding;
use crate::bas_year;
use crate::categories;
use crate::codes;
use crate::constants;
use crate::date;
use crate::decimal::Decimal;
use crate::decimal::Rounding;
use crate::field;
use crate::line_id;
use crate::money;
use crate::optional_date;
use crate::pytext;
use crate::repr;
use jiff::civil::Date;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

const LABELS: [&str; 7] = ["G1", "G2", "G3", "G10", "G11", "1A", "1B"];
const DIV48_AUTHORITY: &str = "A New Tax System (Goods and Services Tax) Act 1999 (Cth) \
    Division 48 (ss 48-40, 48-45, 48-55, 48-60)";
const DIV48_NOT_DECIDED: [&str; 2] = [
    "Division 48 GST group eligibility, registration, 90% ownership or association, matching \
     tax periods and accounting basis (s 48-10), representative member identity (s 48-60), \
     and mid-period joins or exits (ss 48-51, 48-52).",
    "Division 48 exceptions that remain taxable or creditable intra-group, including offshore \
     reverse-charge supplies (ss 48-40(2)(a)(i), 48-45(3), 84-5) and GST joint venture \
     acquisitions (s 48-40(2)(a)(ii)), and whether an omitted or null counterparty_entity \
     is a group member.",
];
const BANK_HOLD_NOT_DECIDED: &str = "Whether bank feeds are actually reconciled; hold reflects \
    only the caller-supplied bank_reconciled flag and unreconciled_bank_lines list.";

/// One inclusive BAS reporting period.
pub struct Period {
    pub label: String,
    pub start: Date,
    pub end: Date,
}
impl Period {
    /// Whether `day` falls within `[self.start, self.end]`.
    pub fn holds(&self, day: Date) -> bool {
        self.start <= day && day <= self.end
    }
}

struct Line<'a> {
    id: &'a str,
    side: &'a str,
    code: &'a str,
    gross: Decimal,
    gst: Decimal,
    invoice: Date,
    payment: Option<Date>,
    entity: Option<&'a str>,
    counterparty_entity: Option<&'a str>,
}

struct Tally {
    totals: [Decimal; 7],
    contributors: [Vec<String>; 7],
    attributed: bool,
    kept_out: Vec<String>,
    timing: Vec<String>,
    intra_group_excluded: Vec<String>,
    by_member: BTreeMap<String, [Decimal; 7]>,
}
impl Tally {
    fn has_lines(&self) -> bool {
        self.attributed || !self.timing.is_empty()
    }

    fn new(members: Option<&[String]>) -> Self {
        let mut by_member = BTreeMap::new();
        if let Some(list) = members {
            for member in list {
                by_member.insert(
                    member.clone(),
                    std::array::from_fn(|_| Decimal::from_int(0)),
                );
            }
        }
        Self {
            totals: std::array::from_fn(|_| Decimal::from_int(0)),
            contributors: std::array::from_fn(|_| Vec::new()),
            attributed: false,
            kept_out: Vec::new(),
            timing: Vec::new(),
            intra_group_excluded: Vec::new(),
            by_member,
        }
    }
}

struct Options {
    trace_all: Option<bool>,
    bank_reconciled: Option<bool>,
    unreconciled_bank_lines: Option<Vec<String>>,
    gst_group_members: Option<Vec<String>>,
}

/// The optional inputs that add labels beyond GST.
struct OtherLabels<'a> {
    withholding: Option<Withholding<'a>>,
    summary: Option<Summary<'a>>,
}

impl<'a> OtherLabels<'a> {
    fn parse(input: &'a Value, known: &BTreeSet<&str>) -> Result<Self> {
        Ok(Self {
            withholding: bas_withholding::parse(input, known)?,
            summary: bas_summary::parse(input, known)?,
        })
    }

    fn supports(&self, label: &str) -> bool {
        (self.withholding.is_some() && bas_withholding::LABELS.contains(&label))
            || (self.summary.is_some() && bas_summary::supports(label))
    }

    /// The labels with a figure of their own, which a ledger can total for the year. The
    /// other labels only add these.
    fn year_labels(&self) -> Vec<&'static str> {
        let mut labels = LABELS.to_vec();
        if self.withholding.is_some() {
            labels.extend(bas_withholding::PAYROLL_LABELS);
        }
        if self.summary.is_some() {
            labels.extend(bas_summary::SUPPLIED);
        }
        labels
    }

    /// Whether any figure was supplied for this period.
    fn covers(&self, period: &str) -> bool {
        self.withholding.as_ref().is_some_and(|w| w.covers(period))
            || self.summary.as_ref().is_some_and(|s| s.covers(period))
    }

    fn carried(&self, period: &str, figures: Option<&Map<String, Value>>) -> Result<Carried> {
        match &self.withholding {
            Some(withholding) => withholding.carried(period, figures),
            None => Ok(Carried {
                amount: None,
                label: "4",
                unknown: false,
            }),
        }
    }

    /// Whether a lodged period reports other labels and no GST. 7A is deferred GST, and a
    /// lodged 8A, 8B or 9 that the other labels do not explain may include GST.
    fn reports_no_gst(&self, period: &str, figures: &Map<String, Value>) -> Result<bool> {
        let gst = |key: &String| key == "7A" || LABELS.contains(&key.as_str());
        if figures.is_empty() || figures.keys().any(gst) {
            return Ok(false);
        }
        let carried = self.carried(period, Some(figures))?;
        bas_summary::adds_up(Some(figures), carried.label)
    }

    /// Add one period's results to `out`.
    fn evaluate(
        &self,
        period: &str,
        row: &Tally,
        figures: Option<&Map<String, Value>>,
        out: &mut Map<String, Value>,
    ) -> Result<()> {
        if let Some(withholding) = &self.withholding {
            let labels = withholding.evaluate(period, figures)?;
            out.insert("payg_withholding".into(), labels);
        }
        if let Some(summary) = &self.summary {
            let [.., sales, purchases] = &row.totals;
            let behind = bas_summary::Behind {
                sales_gst: row.attributed.then_some(sales),
                purchases_gst: row.attributed.then_some(purchases),
                withheld: self.carried(period, figures)?,
            };
            let labels = summary.evaluate(period, figures, behind)?;
            out.insert("activity_summary".into(), labels);
        }
        Ok(())
    }

    fn record_facts(&self, facts: &mut Map<String, Value>, not_decided: &mut Vec<Value>) {
        if let Some(withholding) = &self.withholding {
            withholding.record_facts(facts, not_decided);
        }
        if self.summary.is_some() {
            bas_summary::record_facts(facts, not_decided, self.withholding.is_some());
        }
    }

    fn sources(&self) -> Vec<Value> {
        let bas = &constants()["bas"];
        let withholding = self.withholding.iter().map(|_| &bas["PAYG_WITHHOLDING"]);
        let forms = bas["ACTIVITY_SUMMARY"].as_array().into_iter().flatten();
        let forms = forms.filter(|_| self.summary.is_some());
        withholding.chain(forms).cloned().collect()
    }
}

struct Attributed<'a> {
    tally: Vec<Tally>,
    unpaid: Vec<&'a str>,
    outside: Vec<&'a str>,
}

/// Reconcile supplied ledger lines against lodged BAS figures using exact 40-digit decimals.
pub fn reconcile(input: &Value) -> Result<Value> {
    crate::decimal::with_precision(40, || reconcile_inner(input))
}

fn parse_unique_strings(value: &Value, err: &str) -> Result<Vec<String>> {
    let items = value.as_array().ok_or_else(|| err.to_string())?;
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let text = item
            .as_str()
            .filter(|s| !s.is_empty() && seen.insert(*s))
            .ok_or_else(|| err.to_string())?;
        out.push(text.to_owned());
    }
    Ok(out)
}

fn parse_options(input: &Value) -> Result<Options> {
    let trace_all = match input.get("trace_all") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_bool().ok_or("trace_all must be a boolean.")?),
    };
    let bank_reconciled = match input.get("bank_reconciled") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_bool().ok_or("bank_reconciled must be a boolean.")?),
    };
    let unreconciled_bank_lines = match input.get("unreconciled_bank_lines") {
        None | Some(Value::Null) => None,
        Some(v) => Some(parse_unique_strings(
            v,
            "unreconciled_bank_lines must be an array of unique non-empty strings.",
        )?),
    };
    let gst_group_members = match input.get("gst_group_members") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let err = "gst_group_members must be an array of at least 2 unique non-empty strings.";
            let members = parse_unique_strings(v, err)?;
            if members.len() < 2 {
                return Err(err.into());
            }
            Some(members)
        }
    };
    Ok(Options {
        trace_all,
        bank_reconciled,
        unreconciled_bank_lines,
        gst_group_members,
    })
}

struct ParsedPeriods<'a> {
    periods: Vec<Period>,
    due_dates: Vec<Option<Date>>,
    known: BTreeSet<&'a str>,
}

fn parse_periods(input: &Value) -> Result<ParsedPeriods<'_>> {
    let raw_periods = array(input, "periods")?;
    let mut seen = BTreeSet::new();
    let mut labels = Vec::with_capacity(raw_periods.len());
    for raw in raw_periods {
        let Some(label) = field(raw, "label")
            .as_str()
            .filter(|s| !s.is_empty() && seen.insert(*s))
        else {
            return Err("Period labels must be unique non-empty strings.".into());
        };
        labels.push(label);
    }
    let mut periods = Vec::with_capacity(raw_periods.len());
    let mut due_dates = Vec::with_capacity(raw_periods.len());
    for (raw, label) in raw_periods.iter().zip(labels) {
        let dates = date(field(raw, "start")).zip(date(field(raw, "end")));
        let (start, end) = dates.filter(|(s, e)| s <= e).ok_or_else(|| {
            format!(
                "Period {} needs a start on or before its end.",
                pytext::repr(label)
            )
        })?;
        due_dates.push(bas_correction::parse_due_date(raw, label, start)?);
        periods.push(Period {
            label: label.into(),
            start,
            end,
        });
    }
    let mut ordered: Vec<_> = periods.iter().collect();
    ordered.sort_by_key(|p| p.start);
    for pair in ordered.windows(2) {
        if pair[0].end >= pair[1].start {
            return Err(format!(
                "Period {} overlaps {}.",
                pytext::repr(&pair[1].label),
                pytext::repr(&pair[0].label)
            ));
        }
    }
    Ok(ParsedPeriods {
        periods,
        due_dates,
        known: seen,
    })
}

fn parse_lodged<'a>(
    input: &'a Value,
    known: &BTreeSet<&str>,
    other: &OtherLabels<'_>,
) -> Result<&'a Map<String, Value>> {
    let lodged = input
        .get("lodged")
        .and_then(Value::as_object)
        .ok_or("lodged must be an object")?;
    for (label, figures) in lodged {
        if !known.contains(label.as_str()) {
            return Err(format!(
                "Lodged figures for unknown period {}.",
                pytext::repr(label)
            ));
        }
        let figures = figures
            .as_object()
            .ok_or("lodged period figures must be an object")?;
        for (key, value) in figures {
            if !LABELS.contains(&key.as_str()) && !other.supports(key) {
                return Err(format!(
                    "Unsupported BAS label {} for {}.",
                    pytext::repr(key),
                    pytext::repr(label)
                ));
            }
            if !money(value).is_some_and(|d| {
                !d.lt(&Decimal::from_int(0)).unwrap_or(true)
                    && d.to_integral_value()
                        .and_then(|whole| d.equals(&whole))
                        .unwrap_or(false)
            }) {
                return Err(format!(
                    "Lodged {key} for {} must be whole non-negative dollars as a Decimal.",
                    pytext::repr(label)
                ));
            }
        }
    }
    Ok(lodged)
}

fn parse_line_entities<'a>(
    raw: &'a Value,
    id: &Value,
    members: Option<&BTreeSet<&str>>,
) -> Result<(Option<&'a str>, Option<&'a str>)> {
    let entity = match raw.get("entity") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_str().filter(|s| !s.is_empty()).ok_or_else(|| {
            format!(
                "Line {} entity must be a non-empty string or null.",
                repr(id)
            )
        })?),
    };
    let counterparty = match raw.get("counterparty_entity") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_str().filter(|s| !s.is_empty()).ok_or_else(|| {
            format!(
                "Line {} counterparty_entity must be a non-empty string or null.",
                repr(id)
            )
        })?),
    };
    if let Some(group) = members {
        let Some(member) = entity else {
            return Err(format!(
                "Line {} needs an entity when gst_group_members is supplied.",
                repr(id)
            ));
        };
        if !group.contains(member) {
            return Err(format!(
                "Line {} entity {} is not in gst_group_members.",
                repr(id),
                pytext::repr(member)
            ));
        }
        if counterparty == Some(member) {
            return Err(format!(
                "Line {} counterparty_entity cannot equal its own entity.",
                repr(id)
            ));
        }
    }
    Ok((entity, counterparty))
}

fn parse_line<'a>(
    raw: &'a Value,
    seen: &mut BTreeSet<&'a str>,
    members: Option<&BTreeSet<&str>>,
) -> Result<Line<'a>> {
    let id = field(raw, "id");
    let id_text = line_id(id, seen)?;
    let side = field(raw, "side").as_str();
    let code = field(raw, "gst_code").as_str();
    let (Some(side), Some(code)) = (side.filter(|s| ["sale", "purchase"].contains(s)), code) else {
        return Err(format!(
            "Line {} needs a side of 'sale' or 'purchase' and a GST code.",
            repr(id)
        ));
    };
    let payment = field(raw, "payment_date");
    let Some(invoice) = date(field(raw, "invoice_date")).filter(|_| optional_date(payment)) else {
        return Err(format!(
            "Line {} needs an invoice date and an optional payment date.",
            repr(id)
        ));
    };
    let (Some(gross), Some(gst)) = (money(field(raw, "gross")), money(field(raw, "gst"))) else {
        return Err(format!(
            "Line {} amounts must be finite Decimals, at most 2 decimal places and 1e12.",
            repr(id)
        ));
    };
    if arithmetic(arithmetic(gst.abs())?.gt(&arithmetic(gross.abs())?))?
        || arithmetic(arithmetic(gst.mul(&gross))?.lt(&Decimal::from_int(0)))?
    {
        return Err(format!(
            "Line {} GST must share the sign of the gross and not exceed it.",
            repr(id)
        ));
    }
    let (entity, counterparty_entity) = parse_line_entities(raw, id, members)?;
    Ok(Line {
        id: id_text,
        side,
        code,
        gross,
        gst,
        invoice,
        payment: date(payment),
        entity,
        counterparty_entity,
    })
}

fn parse_lines<'a>(input: &'a Value, members: Option<&BTreeSet<&str>>) -> Result<Vec<Line<'a>>> {
    let mut seen = BTreeSet::new();
    let mut lines = Vec::new();
    for raw in array(input, "lines")? {
        lines.push(parse_line(raw, &mut seen, members)?);
    }
    Ok(lines)
}

fn resolve_line_labels(
    line: &Line<'_>,
    codes: &Map<String, Value>,
    unplaced: &mut Vec<String>,
) -> Option<Vec<usize>> {
    let Some(category) = codes.get(line.code).and_then(Value::as_str) else {
        unplaced.push(format!(
            "{}: GST code {} is not in the code table.",
            pytext::repr(line.id),
            pytext::repr(line.code)
        ));
        return None;
    };
    let Some(mut labels) = reached(line.side, category) else {
        unplaced.push(format!(
            "{}: GST code {} ({category}) cannot be placed on a {}.",
            pytext::repr(line.id),
            pytext::repr(line.code),
            line.side
        ));
        return None;
    };
    let carries_gst = ["taxable", "capital"].contains(&category);
    if !line.gst.is_zero() && !carries_gst {
        unplaced.push(format!(
            "{}: GST of {} on code {}, which carries no GST.",
            pytext::repr(line.id),
            line.gst.to_sci_string(),
            pytext::repr(line.code)
        ));
        return None;
    }
    if carries_gst {
        labels.push(if line.side == "sale" { 5 } else { 6 });
    }
    Some(labels)
}

fn place_line(
    row: &mut Tally,
    line: &Line<'_>,
    codes: &Map<String, Value>,
    includes: bool,
    unplaced: &mut Vec<String>,
) -> Result<()> {
    let Some(labels) = resolve_line_labels(line, codes, unplaced) else {
        return Ok(());
    };
    if labels.is_empty() {
        row.kept_out.push(line.id.into());
    }
    let amount = if includes {
        line.gross.clone()
    } else {
        arithmetic(line.gross.sub(&line.gst))?
    };
    for i in labels {
        let delta = if i >= 5 { &line.gst } else { &amount };
        row.totals[i] = arithmetic(row.totals[i].add(delta))?;
        row.contributors[i].push(line.id.into());
        if let Some(entity) = line.entity
            && let Some(member_totals) = row.by_member.get_mut(entity)
        {
            member_totals[i] = arithmetic(member_totals[i].add(delta))?;
        }
    }
    Ok(())
}

struct AttributionCtx<'a> {
    periods: &'a [Period],
    basis: &'a str,
    codes: &'a Map<String, Value>,
    includes: bool,
    members: Option<&'a BTreeSet<&'a str>>,
}

fn attribute_line<'a>(
    line: &Line<'a>,
    ctx: &AttributionCtx<'_>,
    state: &mut Attributed<'a>,
    unplaced: &mut Vec<String>,
) -> Result<()> {
    let day = if ctx.basis == "cash" {
        line.payment
    } else {
        Some(line.payment.map_or(line.invoice, |p| p.min(line.invoice)))
    };
    let period_of =
        |d: Option<Date>| d.and_then(|day| ctx.periods.iter().position(|p| p.holds(day)));
    let index = period_of(day);
    if let Some(i) = period_of(Some(line.invoice)).filter(|i| Some(*i) != index) {
        state.tally[i].timing.push(line.id.into());
    }
    if day.is_none() {
        state.unpaid.push(line.id);
        return Ok(());
    }
    let Some(index) = index else {
        state.outside.push(line.id);
        return Ok(());
    };
    let row = &mut state.tally[index];
    row.attributed = true;
    if let (Some(group), Some(counterparty)) = (ctx.members, line.counterparty_entity)
        && group.contains(counterparty)
    {
        row.intra_group_excluded.push(line.id.into());
        return Ok(());
    }
    place_line(row, line, ctx.codes, ctx.includes, unplaced)
}

fn attribute_lines<'a>(
    lines: &[Line<'a>],
    periods: &[Period],
    basis: &str,
    codes: &Map<String, Value>,
    includes: bool,
    options: &Options,
    members: Option<&BTreeSet<&str>>,
) -> Result<Attributed<'a>> {
    let ctx = AttributionCtx {
        periods,
        basis,
        codes,
        includes,
        members,
    };
    let mut state = Attributed {
        tally: periods
            .iter()
            .map(|_| Tally::new(options.gst_group_members.as_deref()))
            .collect(),
        unpaid: Vec::new(),
        outside: Vec::new(),
    };
    let mut unplaced = Vec::new();
    for line in lines {
        attribute_line(line, &ctx, &mut state, &mut unplaced)?;
    }
    if !unplaced.is_empty() {
        return Err(format!(
            "Lines that cannot be placed on a BAS label: {}",
            unplaced.join("; ")
        ));
    }
    Ok(state)
}

fn bank_hold(options: &Options) -> Option<(bool, Vec<String>)> {
    if options.bank_reconciled.is_none() && options.unreconciled_bank_lines.is_none() {
        return None;
    }
    let unreconciled = options.unreconciled_bank_lines.as_ref().map_or(0, Vec::len);
    let mut reasons = Vec::new();
    if options.bank_reconciled == Some(false) {
        reasons.push(
            "Bank reconciliation is marked incomplete; reconcile bank feeds before finalising BAS."
                .into(),
        );
    } else if options.bank_reconciled.is_none() {
        reasons.push(
            "Bank reconciliation completion was not confirmed; supply bank_reconciled: true \
             once bank feeds are reconciled."
                .into(),
        );
    }
    if unreconciled > 0 {
        if options.bank_reconciled == Some(true) {
            reasons.push(format!(
                "Bank reconciliation was marked complete, but {unreconciled} unreconciled \
                 bank line(s) were supplied."
            ));
        } else {
            reasons.push(format!(
                "{unreconciled} unreconciled bank line(s) must be reconciled before \
                 finalising BAS."
            ));
        }
    }
    Some((!reasons.is_empty(), reasons))
}

fn member_breakdown(
    by_member: &BTreeMap<String, [Decimal; 7]>,
    members: &[String],
) -> Result<Value> {
    let mut out = Map::new();
    for member in members {
        let totals = &by_member[member];
        let mut labels = Map::new();
        for (i, label) in LABELS.iter().enumerate() {
            let whole = arithmetic(totals[i].to_integral_rounded(Rounding::Down))?;
            labels.insert(
                (*label).into(),
                json!({
                    "ledger": totals[i].to_sci_string(),
                    "ledger_whole_dollars": whole.to_sci_string(),
                }),
            );
        }
        out.insert(member.clone(), Value::Object(labels));
    }
    Ok(Value::Object(out))
}

type GstDiffs = (Option<Decimal>, Option<Decimal>);

struct PeriodOutputs {
    periods: Vec<Value>,
    /// `None` for a period that was not lodged or has no GST to report.
    gst_diffs: Vec<Option<GstDiffs>>,
    /// Whether each period has ledger lines, counting those that fall in another period.
    has_lines: Vec<bool>,
    not_lodged: Vec<String>,
    no_lines: Vec<String>,
}

fn build_period_labels(
    row: &Tally,
    figures: Option<&Map<String, Value>>,
    trace: bool,
) -> Result<(Map<String, Value>, GstDiffs)> {
    let mut labels = Map::new();
    let mut diffs: [Option<Decimal>; 2] = [None, None];
    for (i, label) in LABELS.iter().enumerate() {
        let value = figures.and_then(|f| f.get(*label)).and_then(money);
        let (row_val, diff) = compare(&row.totals[i], value.as_ref(), &row.contributors[i], trace)?;
        if i >= 5 {
            diffs[i - 5] = diff;
        }
        labels.insert((*label).into(), row_val);
    }
    Ok((labels, (diffs[0].take(), diffs[1].take())))
}

fn build_periods(
    periods: &[Period],
    tally: Vec<Tally>,
    lodged: &Map<String, Value>,
    options: &Options,
    other: &OtherLabels<'_>,
) -> Result<PeriodOutputs> {
    let trace = options.trace_all.unwrap_or(false);
    let mut output = Vec::with_capacity(periods.len());
    let mut gst_diffs = Vec::with_capacity(periods.len());
    let has_lines = tally.iter().map(Tally::has_lines).collect();
    let mut not_lodged = Vec::new();
    let mut no_lines = Vec::new();
    for (period, row) in periods.iter().zip(tally) {
        let figures = lodged.get(&period.label).and_then(Value::as_object);
        let covered = other.covers(&period.label);
        if (row.attributed || covered) && figures.is_none() {
            not_lodged.push(period.label.clone());
        }
        let no_gst = match figures {
            Some(figures) if !row.attributed => other.reports_no_gst(&period.label, figures)?,
            _ => false,
        };
        if !row.attributed && figures.is_some() && !(covered && no_gst) {
            no_lines.push(period.label.clone());
        }
        let (labels, period_diffs) = build_period_labels(&row, figures, trace)?;
        gst_diffs.push((figures.is_some() && !no_gst).then_some(period_diffs));
        let mut map = Map::from_iter([
            ("period".into(), json!(period.label)),
            ("start".into(), json!(period.start.to_string())),
            ("end".into(), json!(period.end.to_string())),
            ("lodged".into(), json!(figures.is_some())),
            ("labels".into(), Value::Object(labels)),
            ("kept_out".into(), json!(row.kept_out)),
            ("timing".into(), json!(row.timing)),
        ]);
        other.evaluate(&period.label, &row, figures, &mut map)?;
        if let Some(members) = &options.gst_group_members {
            map.insert(
                "intra_group_excluded".into(),
                json!(row.intra_group_excluded),
            );
            map.insert(
                "by_member".into(),
                member_breakdown(&row.by_member, members)?,
            );
        }
        output.push(Value::Object(map));
    }
    Ok(PeriodOutputs {
        periods: output,
        gst_diffs,
        has_lines,
        not_lodged,
        no_lines,
    })
}

fn build_facts_and_limits(
    basis: &str,
    includes: bool,
    codes: &Map<String, Value>,
    options: &Options,
    has_bank_hold: bool,
    correction: Option<&bas_correction::CorrectionInput>,
    other: &OtherLabels<'_>,
) -> (Map<String, Value>, Vec<Value>) {
    let mut facts = Map::new();
    facts.insert("basis".into(), json!(basis));
    facts.insert("g1_includes_gst".into(), json!(includes));
    facts.insert("bas_codes".into(), json!(codes));
    facts.insert(
        "rounding".into(),
        json!("Ledger totals are rounded down to whole dollars before comparison."),
    );
    if let Some(trace) = options.trace_all {
        facts.insert("trace_all".into(), json!(trace));
    }
    if let Some(reconciled) = options.bank_reconciled {
        facts.insert("bank_reconciled".into(), json!(reconciled));
    }
    let mut not_decided = constants()["bas"]["NOT_DECIDED"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    other.record_facts(&mut facts, &mut not_decided);
    if let Some(members) = &options.gst_group_members {
        facts.insert("gst_group_members".into(), json!(members));
        facts.insert("gst_group_authority".into(), json!(DIV48_AUTHORITY));
        for note in DIV48_NOT_DECIDED {
            not_decided.push(json!(note));
        }
    }
    if has_bank_hold {
        not_decided.push(json!(BANK_HOLD_NOT_DECIDED));
    }
    if let Some(cfg) = correction {
        bas_correction::record_facts(&mut facts, &mut not_decided, cfg);
    }
    (facts, not_decided)
}

#[expect(
    clippy::too_many_lines,
    reason = "cohesive BAS reconciliation orchestrator"
)]
fn reconcile_inner(input: &Value) -> Result<Value> {
    let basis = field(input, "basis")
        .as_str()
        .filter(|s| ["cash", "accruals"].contains(s))
        .ok_or("basis must be 'cash' or 'accruals'.")?;
    let includes = input
        .get("g1_includes_gst")
        .unwrap_or(&Value::Bool(true))
        .as_bool()
        .ok_or("g1_includes_gst must be a boolean.")?;
    let options = parse_options(input)?;
    let member_set: Option<BTreeSet<&str>> = options
        .gst_group_members
        .as_ref()
        .map(|list| list.iter().map(String::as_str).collect());
    let codes = codes(input, "bas_codes", "bas", "DEFAULT_BAS_CODES")?;
    categories(
        codes,
        &[
            "taxable",
            "capital",
            "gst_free",
            "capital_gst_free",
            "export",
            "input_taxed",
            "excluded",
        ],
        "BAS categories",
    )?;
    let parsed_periods = parse_periods(input)?;
    let any_due_date = parsed_periods.due_dates.iter().any(Option::is_some);
    let correction_cfg = bas_correction::parse_input(input, any_due_date)?;
    let other = OtherLabels::parse(input, &parsed_periods.known)?;
    let lodged = parse_lodged(input, &parsed_periods.known, &other)?;
    let year_labels = other.year_labels();
    let year = bas_year::parse(input, &parsed_periods.periods, &year_labels)?;
    let graded = bas_checks::parse(input)?;
    let lines = parse_lines(input, member_set.as_ref())?;
    let attr = attribute_lines(
        &lines,
        &parsed_periods.periods,
        basis,
        codes,
        includes,
        &options,
        member_set.as_ref(),
    )?;
    let mut built = build_periods(
        &parsed_periods.periods,
        attr.tally,
        lodged,
        &options,
        &other,
    )?;
    // A draft is not lodged, so it holds no error in an earlier statement.
    if let Some(draft) = year.as_ref().and_then(|year| year.draft) {
        built.gst_diffs[draft] = None;
    }
    let correction_out = match &correction_cfg {
        Some(cfg) => Some(bas_correction::evaluate(
            &parsed_periods.periods,
            &parsed_periods.due_dates,
            &built.gst_diffs,
            cfg,
        )?),
        None => None,
    };
    let hold_info = bank_hold(&options);
    let (mut facts_used, mut not_decided) = build_facts_and_limits(
        basis,
        includes,
        codes,
        &options,
        hold_info.is_some(),
        correction_cfg.as_ref(),
        &other,
    );
    let year_out = match &year {
        Some(year) => {
            bas_year::record_facts(&mut facts_used, &mut not_decided);
            Some(year.evaluate(&built.periods, &built.has_lines, &year_labels)?)
        }
        None => None,
    };
    if graded {
        bas_checks::record_facts(&mut facts_used, &mut not_decided);
    }
    let mut sources = vec![
        constants()["coding"]["GST_ACT"].clone(),
        constants()["bas"]["ATO_BAS_METHOD"].clone(),
        constants()["bas"]["ATO_BAS_INSTRUCTIONS"].clone(),
    ];
    sources.extend(other.sources());
    if correction_out.is_some() {
        sources.push(constants()["bas"]["LI_2023_32"].clone());
    }
    let mut map = Map::new();
    map.insert("ok".into(), json!(true));
    map.insert("engine".into(), json!("gst-review"));
    map.insert("engine_version".into(), json!(VERSION));
    map.insert("review".into(), json!("bas_reconciliation"));
    map.insert("basis".into(), json!(basis));
    map.insert("periods".into(), Value::Array(built.periods));
    map.insert("not_lodged".into(), json!(built.not_lodged));
    map.insert("no_ledger_lines".into(), json!(built.no_lines));
    map.insert("outside_periods".into(), json!(attr.outside));
    map.insert("unpaid".into(), json!(attr.unpaid));
    map.insert("facts_used".into(), Value::Object(facts_used));
    map.insert("not_decided".into(), Value::Array(not_decided));
    map.insert("sources".into(), Value::Array(sources));
    map.insert(
        "source_checked".into(),
        constants()["coding"]["SOURCE_CHECKED"].clone(),
    );
    map.insert(
        "warnings".into(),
        json!([
            "Ledger lines, codes, periods and lodged figures are the caller's facts \
             and are not independently verified.",
            "Review aid only, not advice, an assessment or a lodgment. Obtain human review.",
        ]),
    );
    if let Some((hold, hold_reasons)) = hold_info {
        map.insert("hold".into(), json!(hold));
        map.insert("hold_reasons".into(), json!(hold_reasons));
        if let Some(unrec) = &options.unreconciled_bank_lines {
            map.insert("unreconciled_bank_lines".into(), json!(unrec));
        }
    }
    if let Some(ec) = correction_out {
        map.insert("error_correction".into(), ec);
    }
    if let Some(year) = year_out {
        map.insert("year_to_date".into(), year);
    }
    if graded {
        let checks = bas_checks::evaluate(&map, &built.attributed);
        map.insert("graded_checks".into(), checks);
    }
    Ok(Value::Object(map))
}

fn reached(side: &str, category: &str) -> Option<Vec<usize>> {
    Some(match (side, category) {
        ("sale", "taxable" | "input_taxed") => vec![0],
        ("sale", "gst_free") => vec![0, 2],
        ("sale", "export") => vec![0, 1],
        ("purchase", "taxable" | "gst_free" | "input_taxed") => vec![4],
        ("purchase", "capital" | "capital_gst_free") => vec![3],
        (_, "excluded") => vec![],
        _ => return None,
    })
}

fn compare(
    ledger: &Decimal,
    lodged: Option<&Decimal>,
    lines: &[String],
    trace_all: bool,
) -> Result<(Value, Option<Decimal>)> {
    let whole = arithmetic(ledger.to_integral_rounded(Rounding::Down))?;
    let mut row = json!({
        "ledger": ledger.to_sci_string(),
        "ledger_whole_dollars": whole.to_sci_string(),
        "lodged": lodged.map(Decimal::to_sci_string),
        "difference": null,
        "lines": [],
    });
    let mut diff_out = None;
    let status = if arithmetic(ledger.lt(&Decimal::from_int(0)))? {
        row["lines"] = json!(lines);
        "negative_ledger"
    } else if let Some(lodged) = lodged {
        if arithmetic(whole.equals(lodged))? {
            if trace_all {
                row["lines"] = json!(lines);
            }
            diff_out = Some(Decimal::from_int(0));
            "matches"
        } else {
            let diff = arithmetic(whole.sub(lodged))?;
            row["lines"] = json!(lines);
            row["difference"] = json!(diff.to_sci_string());
            diff_out = Some(diff);
            "differs"
        }
    } else {
        if trace_all {
            row["lines"] = json!(lines);
        }
        "not_reported"
    };
    row["status"] = json!(status);
    Ok((row, diff_out))
}
