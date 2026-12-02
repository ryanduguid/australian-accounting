// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! BAS preparation checklist for one 2026-27 period: the labels, checks and
//! records that apply, each with its source, and the period's due date from
//! `due-dates`. It takes no client name, ABN or figure.
use super::{choice, due_dates, repr};
use crate::holidays::parse_date;
use crate::{VERSION, data};
use jiff::civil::Date;
use serde_json::{Value, json};

/// The date every source below was read.
pub const READ: &str = "2026-11-30";
pub const SCHEMA: &str = "bas-checklist/1";

/// Obligations a BAS can carry besides GST, in checklist order.
pub const OBLIGATIONS: [&str; 6] = [
    "payg_withholding",
    "payg_instalments",
    "fbt_instalments",
    "fuel_tax_credits",
    "wine_equalisation_tax",
    "luxury_car_tax",
];
const FIELDS: [&str; 9] = [
    "period_end",
    "reporting_cycle",
    "accounting_basis",
    "gst_reporting_method",
    "obligations",
    "payg_instalment_method",
    "entity_type",
    "channel",
    "facts",
];

mod table;
mod text;

use table::*;
pub use text::text;

struct Request<'a> {
    cycle: &'a str,
    basis: &'a str,
    method: &'a str,
    obligations: Vec<&'a str>,
    instalment: Option<&'a str>,
}

impl Request<'_> {
    fn has(&self, name: &str) -> bool {
        self.obligations.contains(&name)
    }
}

pub(super) fn bas_checklist(v: &Value) -> Result<Value, String> {
    let request = parse(v)?;
    let period = period(&v["period_end"], request.cycle)?;
    let calendar = due_dates(&json!({"obligation":"bas","financial_year":"2026-27",
        "entity_type":v["entity_type"],"channel":v["channel"],"reporting_cycle":request.cycle,"facts":v["facts"]}))?;
    let due: Vec<&Value> = calendar["obligations"]
        .as_array()
        .expect("due-dates rows")
        .iter()
        .filter(|row| row["period"] == period)
        .collect();
    let ordered: Vec<&str> = OBLIGATIONS
        .into_iter()
        .filter(|&o| request.has(o))
        .collect();
    let items: Vec<Value> = items(&request)
        .into_iter()
        .map(|(id, obligation, step, labels, text, source)| {
            json!({"id":id,"obligation":obligation,"step":step,"labels":labels,"text":text,"source":cite(source)})
        })
        .collect();
    Ok(
        json!({"ok":true,"engine":"lodgment-calendar","engine_version":VERSION,
        "calendar":"bas_preparation_checklist","schema":SCHEMA,
        "request":{"period_end":v["period_end"],"reporting_cycle":request.cycle,"accounting_basis":request.basis,
            "gst_reporting_method":request.method,"obligations":ordered,"payg_instalment_method":request.instalment,
            "entity_type":calendar["request"]["entity_type"],"channel":calendar["request"]["channel"]},
        "period":period,"facts_used":calendar["facts_used"],"due_dates":due,
        "weekend_and_holiday_rule":{"text":WEEKEND_RULE,"sources":[cite(&WEEKEND),cite(&LODGE_DAY),cite(&PAY_DAY),cite(&BUSINESS_DAY)]},
        "items":items,"not_covered":NOT_COVERED,"privacy":PRIVACY,"warnings":data()["warnings"],"sources_read":READ}),
    )
}

fn parse(v: &Value) -> Result<Request<'_>, String> {
    let object = v.as_object().ok_or("request must be one JSON object")?;
    if let Some(key) = object.keys().find(|k| !FIELDS.contains(&k.as_str())) {
        return Err(format!(
            "unknown request field: {}",
            repr(&Value::String(key.clone()))
        ));
    }
    if v["reporting_cycle"] == "annual" {
        return Err("annual GST reporting is not covered: this checklist covers monthly and quarterly BAS only".into());
    }
    let mut request = Request {
        cycle: choice(v, "reporting_cycle", &["monthly", "quarterly"])?,
        basis: choice(v, "accounting_basis", &["cash", "accruals"])?,
        method: choice(v, "gst_reporting_method", &["simpler_bas", "full"])?,
        obligations: obligations(&v["obligations"])?,
        instalment: None,
    };
    if request.has("payg_instalments") {
        request.instalment = Some(choice(v, "payg_instalment_method", &["amount", "rate"])?);
    } else if !v["payg_instalment_method"].is_null() {
        return Err("payg_instalment_method applies only with payg_instalments".into());
    }
    if request.cycle == "monthly"
        && (request.instalment.is_some() || request.has("fbt_instalments"))
    {
        return Err(
            "PAYG and FBT instalments on a monthly BAS are not covered: use a quarterly period"
                .into(),
        );
    }
    Ok(request)
}

/// The items for a request, in checklist order.
fn items(request: &Request<'_>) -> Vec<&'static Item> {
    let cash = request.basis == "cash";
    let mut items: Vec<&Item> = vec![];
    if request.method == "simpler_bas" {
        items.push(&SIMPLER);
    } else {
        items.extend(&FULL_LABELS);
    }
    items.push(if cash { &CASH } else { &ACCRUALS });
    items.extend(&GST_CHECKS);
    if request.has("payg_withholding") {
        items.extend(&WITHHOLDING);
    }
    match request.instalment {
        Some("amount") => items.push(&INSTALMENT_AMOUNT),
        Some(_) => items.extend(&INSTALMENT_RATE),
        None => {}
    }
    if request.has("fbt_instalments") {
        items.extend(&FBT_ITEMS);
    }
    if request.has("fuel_tax_credits") {
        items.push(&FUEL_LABELS);
        items.push(if cash { &FUEL_CASH } else { &FUEL_ACCRUALS });
    }
    if request.has("wine_equalisation_tax") {
        items.push(&WET_LABELS);
    }
    if request.has("luxury_car_tax") {
        items.push(&LCT_LABELS);
    }
    items.extend(&CLOSE);
    items
}

fn obligations(value: &Value) -> Result<Vec<&str>, String> {
    let list = value
        .as_array()
        .ok_or("obligations must be a list of names (an empty list for GST only)")?;
    let mut names: Vec<&str> = vec![];
    for item in list {
        let name = item
            .as_str()
            .filter(|n| OBLIGATIONS.contains(n))
            .ok_or_else(|| {
                format!(
                    "obligations may hold only {}; got {}",
                    OBLIGATIONS.join(", "),
                    repr(item)
                )
            })?;
        if names.contains(&name) {
            return Err(format!("obligations lists {name} twice"));
        }
        names.push(name);
    }
    Ok(names)
}

/// The `due-dates` period id for a period ending on `value`.
fn period(value: &Value, cycle: &str) -> Result<String, String> {
    let end = parse_date(value, "period_end")?;
    let first = Date::new(2026, 7, 31).expect("recorded date");
    let last = Date::new(2027, 6, 30).expect("recorded date");
    let month_end = end == end.last_of_month();
    let refuse = || {
        Err(format!(
            "period_end must be the last day of a {} in the 2026-27 program year, the only year recorded; got {}",
            if cycle == "monthly" {
                "month"
            } else {
                "quarter (30 September, 31 December, 31 March or 30 June)"
            },
            repr(value)
        ))
    };
    if !month_end || end < first || end > last {
        return refuse();
    }
    if cycle == "monthly" {
        return Ok(format!("{}-{:02}", end.year(), end.month()));
    }
    if end.month() % 3 != 0 {
        return refuse();
    }
    let quarter = (end.month() as i32 + 5) / 3 % 4 + 1;
    Ok(format!("2026-27 Q{quarter}"))
}
