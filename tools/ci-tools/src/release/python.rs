// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Python's reading of values and text, which the script's messages depend on.

use serde_json::Value;

use super::TRUSTED_EVENTS;

/// Python's truth value of a decoded JSON value.
pub(super) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// Python's `runs and runs[0]` for `listing.get("workflow_runs", [])`.
pub(super) fn first(value: Option<&Value>) -> Result<Option<&Value>, String> {
    match value {
        Some(Value::Array(items)) => Ok(items.first()),
        Some(other) if truthy(other) => {
            Err(format!("an answer has {other} where a list was expected"))
        }
        _ => Ok(None),
    }
}

pub(super) fn json(endpoint: &str, body: &str) -> Result<Value, String> {
    serde_json::from_str(body)
        .map_err(|error| format!("gh api {endpoint} answered something that is not JSON: {error}"))
}

/// Python's `value[key]` on a decoded JSON object.
pub(super) fn item<'v>(value: &'v Value, key: &str) -> Result<&'v Value, String> {
    get(value, key)?.ok_or_else(|| format!("an answer has no {}", repr(key)))
}

/// Python's `value.get(key)` on a decoded JSON object.
pub(super) fn get<'v>(value: &'v Value, key: &str) -> Result<Option<&'v Value>, String> {
    match value {
        Value::Object(map) => Ok(map.get(key)),
        _ => Err(format!(
            "an answer is not an object where {} was expected",
            repr(key)
        )),
    }
}

/// The items Python iterated for `value.get(key, [])`; an empty string or
/// object iterates nothing, and anything else that is not a list failed there.
pub(super) fn list(value: Option<&Value>) -> Result<Vec<&Value>, String> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) => Ok(items.iter().collect()),
        Some(Value::String(text)) if text.is_empty() => Ok(Vec::new()),
        Some(Value::Object(map)) if map.is_empty() => Ok(Vec::new()),
        Some(other) => Err(format!("an answer has {other} where a list was expected")),
    }
}

/// Python's `value > limit` for `listing.get("total_count", 0)`.
pub(super) fn above(value: Option<&Value>, limit: u64) -> Result<bool, String> {
    match value {
        None => Ok(false),
        Some(Value::Number(number)) => Ok(number.as_f64().is_some_and(|n| n > limit as f64)),
        Some(Value::Bool(_)) => Ok(false),
        Some(other) => Err(format!("an answer has {other} where a count was expected")),
    }
}

/// Python's `event in TRUSTED_EVENTS`: a list or object cannot be looked up.
pub(super) fn trusted(event: &Value) -> Result<bool, String> {
    match event {
        Value::String(name) => Ok(TRUSTED_EVENTS.contains(&name.as_str())),
        Value::Array(_) | Value::Object(_) => {
            Err(format!("an answer has {event} where an event was expected"))
        }
        _ => Ok(false),
    }
}

/// A run id as a dictionary key; a list or object cannot be one.
pub(super) fn hashable(id: &Value) -> Result<String, String> {
    match id {
        Value::Array(_) | Value::Object(_) => {
            Err(format!("an answer has {id} where a run id was expected"))
        }
        // Python's dictionary reads `101` and `101.0` as one key.
        Value::Number(number) => Ok(number
            .as_f64()
            .map_or_else(|| number.to_string(), |float| float.to_string())),
        _ => Ok(id.to_string()),
    }
}

/// Python's `str()` of a decoded JSON value.
pub(super) fn display(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => python(other),
    }
}

/// Python's `repr()` of a decoded JSON value.
pub(super) fn python(value: &Value) -> String {
    match value {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => repr(text),
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(python).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(map) => format!(
            "{{{}}}",
            map.iter()
                .map(|(key, value)| format!("{}: {}", repr(key), python(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Python's `repr()` of a string, for the characters an ASCII or Latin-1 name holds.
pub(super) fn repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            '\0'..='\x1f' | '\x7f'..='\u{a0}' | '\u{ad}' => {
                out.push_str(&format!("\\x{:02x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Python's `str.isspace()`.
pub(super) fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// Python's `str.strip()`.
pub(super) fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// The width of a line's leading whitespace in characters, as Python counted it.
pub(super) fn indent(line: &str) -> usize {
    line.chars().count() - line.trim_start_matches(is_space).chars().count()
}

/// Python's `str.splitlines()`.
pub(super) fn splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if matches!(
            c,
            '\n' | '\r'
                | '\x0b'
                | '\x0c'
                | '\x1c'
                | '\x1d'
                | '\x1e'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        ) {
            lines.push(&text[start..at]);
            start = at + c.len_utf8();
            if c == '\r' && chars.next_if(|&(_, next)| next == '\n').is_some() {
                start += 1;
            }
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}
