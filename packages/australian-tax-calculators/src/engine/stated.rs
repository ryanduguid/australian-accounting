// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The stated facts of one item in a list of dealings or lines, read alike by
//! the commands that take such lists. `item` names it in a refusal, such as
//! `dealing 3` or `line 3`.

use serde_json::{Map, Value};

use crate::decimal::Decimal;
use crate::engine::{Arg, Result, money, refuse};

pub(super) fn required<'v>(
    fields: &'v Map<String, Value>,
    item: &str,
    key: &str,
) -> Result<&'v Value> {
    match fields.get(key) {
        Some(value) => Ok(value),
        None => refuse("input.missing_field", format!("{item}: {key} is required")),
    }
}

/// A boolean fact.
pub(super) fn boolean(fields: &Map<String, Value>, item: &str, key: &str) -> Result<bool> {
    match required(fields, item, key)? {
        Value::Bool(b) => Ok(*b),
        _ => refuse(
            "input.flag_invalid",
            format!("{item}: {key} must be a boolean."),
        ),
    }
}

/// An amount in AUD, a decimal string as every money input is.
pub(super) fn amount(fields: &Map<String, Value>, item: &str, key: &str) -> Result<Decimal> {
    let parsed = match required(fields, item, key)? {
        Value::String(text) if text.len() <= 32 => Decimal::parse_input(text).ok(),
        _ => None,
    };
    match parsed.map(|v| money(&Arg::Decimal(v))) {
        Some(Ok(v)) => Ok(v),
        _ => refuse(
            "input.amount_invalid",
            format!(
                "{item}: {key} must be a decimal string, finite and non-negative, at most 2dp and 1e12."
            ),
        ),
    }
}

/// The texts of the first `needed` of `facts` that `fields` does not state
/// true, joined, or `None` when each is; refuses a key outside `facts` or a
/// value that is not a boolean.
pub(super) fn unstated(
    fields: &Map<String, Value>,
    facts: &[(&str, &'static str)],
    needed: usize,
) -> Result<Option<String>> {
    let keys: Vec<&str> = facts.iter().map(|(k, _)| *k).collect();
    known_keys(fields, "facts", "facts", &keys)?;
    let mut missing = Vec::new();
    for (key, text) in &facts[..needed] {
        match fields.get(*key) {
            Some(Value::Bool(true)) => {}
            None | Some(Value::Bool(false)) => missing.push(*text),
            Some(_) => {
                return refuse(
                    "input.flag_invalid",
                    format!("facts: {key} must be a boolean."),
                );
            }
        }
    }
    Ok((!missing.is_empty()).then(|| missing.join("; ")))
}

/// Refuses a key of `fields` outside `allowed`, `what` naming the object.
pub(super) fn known_keys(
    fields: &Map<String, Value>,
    item: &str,
    what: &str,
    allowed: &[&str],
) -> Result<()> {
    match fields.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(key) => refuse(
            "input.field_unknown",
            format!("{item}: {key} is not an input of {what}"),
        ),
        None => Ok(()),
    }
}

/// The optional facts named by `names`: each required where `wanted` says so
/// and refused otherwise.
pub(super) fn optional_facts<'a, const N: usize>(
    names: &[&str; N],
    given: [Option<&'a Arg>; N],
    wanted: [bool; N],
) -> Result<[Option<&'a Arg>; N]> {
    for ((key, value), want) in names.iter().zip(given).zip(wanted) {
        match (want, value) {
            (true, None) => {
                return refuse(
                    "input.missing_field",
                    format!("{key} is required for these facts."),
                );
            }
            (false, Some(_)) => {
                return refuse(
                    "input.field_unknown",
                    format!("{key} is not an input for these facts"),
                );
            }
            _ => {}
        }
    }
    Ok(given)
}

/// The most lines a line-list command reads.
const MAX_LINES: usize = 1000;

/// A list of 1 to `MAX_LINES` line objects, each read by `parse` with its
/// 1-based position; a list of another shape or size is refused with `code`.
pub(super) fn read_lines<T>(
    given: &Arg,
    code: &'static str,
    parse: impl Fn(&Value, usize) -> Result<T>,
) -> Result<Vec<T>> {
    let Arg::Json(Value::Array(items)) = given else {
        return refuse(code, "lines must be a list of line objects.");
    };
    if items.is_empty() || items.len() > MAX_LINES {
        return refuse(
            code,
            format!("lines must hold from 1 to {MAX_LINES} lines."),
        );
    }
    items
        .iter()
        .enumerate()
        .map(|(i, v)| parse(v, i + 1))
        .collect()
}

/// `given`, an object of booleans whose first `needed` facts are all stated
/// true; refused with `invalid` when it is not an object, or with `missing`
/// naming the facts not stated, after `Not computed: {basis}`.
pub(super) fn check_facts(
    given: &Arg,
    facts: &[(&str, &'static str)],
    needed: usize,
    invalid: &'static str,
    missing: &'static str,
    basis: &str,
) -> Result<()> {
    let Arg::Json(Value::Object(fields)) = given else {
        return refuse(invalid, "facts must be an object of booleans.");
    };
    match unstated(fields, facts, needed)? {
        None => Ok(()),
        Some(text) => refuse(
            missing,
            format!("Not computed: {basis}; not stated: {text}."),
        ),
    }
}
