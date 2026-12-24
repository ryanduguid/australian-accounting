// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Dates at both ends of the range `dates::parse` reads, 1900 to 2100, and the income years
//! beside it, in every date, income year and blank field of each worksheet's example: an
//! answer or a refusal, never a panic.

use australian_tax_calculators::api;
use serde_json::Value;
use serde_json::json;
use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;

const DATES: [&str; 5] = [
    "1900-01-01",
    "1900-06-30",
    "2100-06-30",
    "2100-07-01",
    "2100-12-31",
];
const INCOME_YEARS: [&str; 4] = ["1899-00", "1900-01", "2099-00", "2100-01"];

/// The JSON pointer of every date, income year and null in `value`.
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
        Value::String(text) if has_shape(text, DATES[0]) || has_shape(text, INCOME_YEARS[0]) => {
            out.push(at.into());
        }
        _ => {}
    }
}

/// Whether `text` has digits and hyphens where `like` has them.
fn has_shape(text: &str, like: &str) -> bool {
    let same = |(a, b): (u8, u8)| a == b || (a.is_ascii_digit() && b.is_ascii_digit());
    text.len() == like.len() && text.bytes().zip(like.bytes()).all(same)
}

fn with(facts: &Value, fields: &[String], text: &str) -> Value {
    let mut facts = facts.clone();
    for field in fields {
        *facts.pointer_mut(field).expect("a field of the example") = json!(text);
    }
    facts
}

/// The fields of `facts` that hold text shaped like `like`.
fn holding(facts: &Value, fields: &[String], like: &str) -> Vec<String> {
    let value = |field: &String| facts.pointer(field).and_then(Value::as_str);
    let shaped = |field: &&String| value(field).is_some_and(|text| has_shape(text, like));
    fields.iter().filter(shaped).cloned().collect()
}

#[test]
fn no_worksheet_example_panics_on_a_date_or_year_at_the_edge_of_the_range() {
    let catalogue = api::evaluate("worksheet-catalogue", &json!({})).expect("the catalogue");
    let mut panicked = Vec::new();
    for (kind, entry) in catalogue.as_object().expect("worksheets by kind") {
        let command = kind.replace('_', "-");
        assert!(api::commands().contains(&command.as_str()), "{command}");
        let mut facts = entry["example"]["facts"].clone();
        facts.as_object_mut().expect("facts").remove("kind");
        let mut fields = Vec::new();
        date_fields(&facts, "", &mut fields);
        let together = [DATES[0], INCOME_YEARS[0]].map(|like| holding(&facts, &fields, like));
        let sets = fields.iter().map(std::slice::from_ref);
        for set in sets.chain(together.iter().map(Vec::as_slice)) {
            for text in DATES.iter().chain(&INCOME_YEARS) {
                let input = with(&facts, set, text);
                let result = catch_unwind(AssertUnwindSafe(|| api::evaluate(&command, &input)));
                if result.is_err() {
                    panicked.push(format!("{command} {set:?} {text}"));
                }
            }
        }
    }
    assert!(panicked.is_empty(), "{}", panicked.join("\n"));
}
