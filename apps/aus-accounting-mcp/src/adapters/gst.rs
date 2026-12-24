// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use crate::activity_statement::{WITHHOLDING, summary_labels};
use serde_json::{Map, Value, json};

const DISCLAIMER: &str = "Experimental review aid. Not a BAS, a revised BAS, a lodgement or a GST determination. The operator supplies registration dates, codes, periods, lodged figures and the basis, and none of them is verified. Obtain human review before acting.";
fn date(value: &Value, field: &str) -> Result<(), String> {
    if let Some(day) = value.as_str() {
        super::valid_day(day, field)?;
    }
    Ok(())
}
fn amount(value: &mut Value, field: &str) -> Result<(), String> {
    *value = json!(super::money::amount(value.as_str().unwrap(), field)?.to_sci_string());
    Ok(())
}
/// Read each amount in `figures`, leaving null for one that is not known.
fn amounts(figures: &Map<String, Value>, field: &str) -> Result<Value, String> {
    let mut figures = figures.clone();
    for (key, value) in figures.iter_mut().filter(|(_, value)| !value.is_null()) {
        amount(value, &format!("{field}.{key}"))?;
    }
    Ok(Value::Object(figures))
}
pub fn coding(input: &Value) -> Result<Value, String> {
    let mut input = input.clone();
    let mut registrations = Map::new();
    for item in input["registrations"].as_array().unwrap() {
        let entity = item["entity"].as_str().unwrap();
        if registrations.contains_key(entity) {
            return Err(format!(
                "registrations: entity {} appears more than once",
                div7a_loan_review::raw::Raw::text(entity).py_repr()
            ));
        }
        for key in ["registered_from", "registered_to"] {
            date(&item[key], &format!("registrations[{entity}].{key}"))?;
        }
        registrations.insert(entity.into(),json!({"registered_from":item["registered_from"],"registered_to":item["registered_to"]}));
    }
    input["registrations"] = Value::Object(registrations);
    for line in input["lines"].as_array_mut().unwrap() {
        let id = line["id"].as_str().unwrap().to_string();
        date(&line["date"], &format!("lines[{id}].date"))?;
        amount(&mut line["amount"], &format!("lines[{id}].amount"))?;
    }
    let mut result = gst_review::api::evaluate("review-coding", &input)?;
    result["disclaimer"] = json!(DISCLAIMER);
    Ok(result)
}
/// Move each period's figures to the engine's inputs, which are keyed by period label.
fn lift_period_figures(input: &mut Value) -> Result<(), String> {
    let (mut lodged, mut withholding, mut summary) = (Map::new(), Map::new(), Map::new());
    for period in input["periods"].as_array().unwrap() {
        let label = period["label"].as_str().unwrap();
        let field = |name: &str| format!("periods[{label}].{name}");
        if let Some(figures) = period["lodged"].as_object() {
            lodged.insert(label.into(), amounts(figures, &field("lodged"))?);
        }
        if let Some(facts) = period["payg_withholding"].as_object() {
            let mut facts = Value::Object(facts.clone());
            if let Some(payroll) = facts["payroll"].as_object() {
                facts["payroll"] = amounts(payroll, &field("payg_withholding.payroll"))?;
            }
            withholding.insert(label.into(), facts);
        }
        if let Some(figures) = period["activity_summary"].as_object() {
            summary.insert(label.into(), amounts(figures, &field("activity_summary"))?);
        }
    }
    // A label that is lodged or in the year's ledger turns its check on, so that a missing
    // figure is reported and not refused.
    let ledger = &input["year_to_date"]["ledger"];
    let given = |label: &str| {
        let mut figures = lodged.values().chain([ledger]);
        figures.any(|figures| figures.get(label).is_some())
    };
    let has_withholding = !withholding.is_empty() || WITHHOLDING.into_iter().any(given);
    let has_summary = !summary.is_empty() || summary_labels().any(given);
    if has_withholding {
        input["payg_withholding"] = Value::Object(withholding);
    }
    if has_summary {
        input["activity_summary"] = Value::Object(summary);
    }
    input["lodged"] = Value::Object(lodged);

    let year = &mut input["year_to_date"];
    for name in ["start", "end"] {
        date(&year[name], &format!("year_to_date.{name}"))?;
    }
    if let Some(ledger) = year["ledger"].as_object() {
        year["ledger"] = amounts(ledger, "year_to_date.ledger")?;
    } else if year.is_object() {
        year["ledger"] = json!({});
    }
    Ok(())
}
pub fn bas(input: &Value) -> Result<Value, String> {
    let mut input = input.clone();
    for period in input["periods"].as_array().unwrap() {
        let label = period["label"].as_str().unwrap();
        for field in ["start", "end"] {
            date(&period[field], &format!("periods[{label}].{field}"))?;
        }
    }
    lift_period_figures(&mut input)?;
    for line in input["lines"].as_array_mut().unwrap() {
        let id = line["id"].as_str().unwrap().to_string();
        for field in ["gross", "gst"] {
            amount(&mut line[field], &format!("lines[{id}].{field}"))?;
        }
        for field in ["invoice_date", "payment_date"] {
            date(&line[field], &format!("lines[{id}].{field}"))?;
        }
    }
    let mut result = gst_review::api::evaluate("reconcile-bas", &input)?;
    result["disclaimer"] = json!(DISCLAIMER);
    Ok(result)
}
