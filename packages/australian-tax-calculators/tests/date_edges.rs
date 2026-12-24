// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Dates at both ends of the range `dates::parse` reads, 1900 to 2100, in every date and
//! blank field of each worksheet's example: an answer or a refusal, never a panic.

use australian_tax_calculators::api;
use serde_json::Value;
use serde_json::json;
use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;

const EDGES: [&str; 5] = [
    "1900-01-01",
    "1900-06-30",
    "2100-06-30",
    "2100-07-01",
    "2100-12-31",
];

/// The JSON pointer of every date and null in `value`.
fn date_fields(value: &Value, at: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                date_fields(field, &format!("{at}/{key}"), out);
            }
        }
        Value::Array(items) => {
            for (k, item) in items.iter().enumerate() {
                date_fields(item, &format!("{at}/{k}"), out);
            }
        }
        Value::Null => out.push(at.into()),
        Value::String(text) if is_date(text) => out.push(at.into()),
        _ => {}
    }
}

fn is_date(text: &str) -> bool {
    text.len() == 10 && text.as_bytes()[4] == b'-' && text.as_bytes()[7] == b'-'
}

fn with(facts: &Value, fields: &[String], date: &str) -> Value {
    let mut facts = facts.clone();
    for field in fields {
        *facts.pointer_mut(field).expect("a field of the example") = json!(date);
    }
    facts
}

#[test]
fn no_worksheet_panics_on_a_date_at_the_edge_of_the_range() {
    let catalogue = api::evaluate("worksheet-catalogue", &json!({})).expect("the catalogue");
    let commands = api::commands();
    let (mut swept, mut panicked) = (0, Vec::new());
    for (kind, entry) in catalogue.as_object().expect("worksheets by kind") {
        let command = kind.replace('_', "-");
        if !commands.contains(&command.as_str()) {
            continue;
        }
        let mut facts = entry["example"]["facts"].clone();
        facts.as_object_mut().expect("facts").remove("kind");
        let mut fields = Vec::new();
        date_fields(&facts, "", &mut fields);
        let every_date: Vec<String> = fields
            .iter()
            .filter(|field| !facts.pointer(field).expect("a field").is_null())
            .cloned()
            .collect();
        let sets = fields.iter().map(std::slice::from_ref);
        for set in sets.chain([every_date.as_slice()]) {
            for date in EDGES {
                let input = with(&facts, set, date);
                let result = catch_unwind(AssertUnwindSafe(|| api::evaluate(&command, &input)));
                if result.is_err() {
                    panicked.push(format!("{command} {set:?} {date}"));
                }
            }
        }
        swept += 1;
    }
    assert!(swept > 100, "only {swept} worksheets were tried");
    assert!(panicked.is_empty(), "{}", panicked.join("\n"));
}
