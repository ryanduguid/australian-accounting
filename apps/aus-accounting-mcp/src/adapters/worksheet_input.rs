// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The server and hosted connector both accept catalogue-defined facts.
//! Reject unlisted fields and non-plain decimal strings before engine validation.
use serde_json::{Map, Value};

pub(super) fn check(
    kind: &str,
    entry: &Value,
    object: &mut Map<String, Value>,
    guide: &str,
) -> Result<(), String> {
    let listed = |name: &str| {
        ["required_inputs", "optional_inputs"]
            .iter()
            .any(|inputs| entry[*inputs].get(name).is_some())
    };
    let mut unknown: Vec<&str> = object
        .keys()
        .map(String::as_str)
        .filter(|name| !listed(name))
        .collect();
    if !unknown.is_empty() {
        unknown.sort_unstable();
        return Err(format!(
            "{kind} does not take {}; {guide} lists its required_inputs and optional_inputs.",
            unknown.join(", ")
        ));
    }
    object
        .iter_mut()
        .try_for_each(|(name, value)| plain(value, name))
}

fn plain(value: &mut Value, path: &str) -> Result<(), String> {
    static PLAIN: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^\s*-?[0-9]+(?:\.[0-9]+)?\s*$").unwrap());
    match value {
        Value::Object(items) => items
            .iter_mut()
            .try_for_each(|(key, item)| plain(item, &format!("{path}.{key}"))),
        Value::Array(items) => items
            .iter_mut()
            .enumerate()
            .try_for_each(|(index, item)| plain(item, &format!("{path}[{index}]"))),
        Value::String(text) => match div7a_loan_review::decimal::Decimal::parse(text) {
            Ok(number) if number.is_finite() && !PLAIN.is_match(text) => Err(format!(
                "{path}: {} is not a decimal amount",
                div7a_loan_review::raw::Raw::text(text).py_repr()
            )),
            Ok(_) => {
                *text = text.trim().to_owned();
                Ok(())
            }
            Err(_) => Ok(()),
        },
        _ => Ok(()),
    }
}
