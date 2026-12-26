// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Narrowly scoped, fail-closed JSON Schema Draft 2020-12 validator for embedded tool schemas.
mod decimal;
mod structure;
#[cfg(test)]
mod tests;

use decimal::{JsonDecimal, json_equal};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use structure::validate_schema_structure;

/// Validates a JSON value against the reviewed Draft 2020-12 subset used in embedded tool schemas.
pub fn validate_schema(schema: &Value, value: &Value) -> Result<(), String> {
    validate_schema_structure(schema, schema)?;
    validate_node(schema, schema, value, "$")
}

/// Validates schema structure and pre-compiles all embedded regex patterns once.
pub(crate) fn validate_structure(schema: &Value) -> Result<(), String> {
    validate_schema_structure(schema, schema)
}

/// Validates a value against a schema already checked by `validate_structure`.
pub(crate) fn validate_checked_schema(schema: &Value, value: &Value) -> Result<(), String> {
    validate_node(schema, schema, value, "$")
}

fn validate_node(root: &Value, schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    if let Some(allowed) = schema.as_bool() {
        return if allowed {
            Ok(())
        } else {
            Err(format!("{path}: schema is false"))
        };
    }
    let obj = schema.as_object().expect("validated schema object");
    validate_ref_and_type(root, obj, value, path)?;
    validate_combinators(root, obj, value, path)?;
    match value {
        Value::String(text) => validate_string(obj, text, path)?,
        Value::Number(number) => validate_number(obj, number, path)?,
        Value::Object(map) => validate_object(root, obj, map, path)?,
        Value::Array(items) => validate_array(root, obj, items, path)?,
        Value::Null | Value::Bool(_) => {}
    }
    Ok(())
}

fn validate_ref_and_type(
    root: &Value,
    obj: &Map<String, Value>,
    value: &Value,
    path: &str,
) -> Result<(), String> {
    if let Some(target) = obj.get("$ref").and_then(Value::as_str) {
        let def_name = target.strip_prefix("#/$defs/").expect("validated $ref");
        let def = &root["$defs"][def_name];
        validate_node(root, def, value, path)?;
    }
    if let Some(ty) = obj.get("type") {
        let matched = ty.as_str().is_some_and(|name| matches_type(name, value))
            || ty.as_array().is_some_and(|names| {
                names
                    .iter()
                    .filter_map(Value::as_str)
                    .any(|name| matches_type(name, value))
            });
        if !matched {
            return Err(format!("{path}: expected type {ty}"));
        }
    }
    if let Some(expected) = obj.get("const")
        && !json_equal(value, expected)
    {
        return Err(format!("{path}: expected const {expected}"));
    }
    if let Some(options) = obj.get("enum").and_then(Value::as_array)
        && !options.iter().any(|item| json_equal(item, value))
    {
        return Err(format!("{path}: value not in enum"));
    }
    Ok(())
}

fn matches_type(name: &str, value: &Value) -> bool {
    match name {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "integer" => value
            .as_number()
            .and_then(|n| JsonDecimal::parse(&n.to_string()).ok())
            .is_some_and(|d| d.is_integer()),
        "number" => value.is_number(),
        "string" => value.is_string(),
        "array" => value.is_array(),
        _ => value.is_object(),
    }
}

fn validate_combinators(
    root: &Value,
    obj: &Map<String, Value>,
    value: &Value,
    path: &str,
) -> Result<(), String> {
    if let Some(branches) = obj.get("anyOf").and_then(Value::as_array)
        && !branches
            .iter()
            .any(|branch| validate_node(root, branch, value, path).is_ok())
    {
        return Err(format!("{path}: value did not match anyOf"));
    }
    if let Some(branches) = obj.get("allOf").and_then(Value::as_array) {
        for branch in branches {
            validate_node(root, branch, value, path)?;
        }
    }
    if let Some(branches) = obj.get("oneOf").and_then(Value::as_array) {
        let matched = branches
            .iter()
            .filter(|branch| validate_node(root, branch, value, path).is_ok())
            .count();
        if matched != 1 {
            return Err(format!(
                "{path}: expected exactly 1 oneOf match, got {matched}"
            ));
        }
    }
    if let Some(forbidden) = obj.get("not")
        && validate_node(root, forbidden, value, path).is_ok()
    {
        return Err(format!("{path}: value matched forbidden not schema"));
    }
    if let Some(condition) = obj.get("if") {
        let branch = if validate_node(root, condition, value, path).is_ok() {
            obj.get("then")
        } else {
            obj.get("else")
        };
        if let Some(target) = branch {
            validate_node(root, target, value, path)?;
        }
    }
    Ok(())
}

fn validate_string(obj: &Map<String, Value>, text: &str, path: &str) -> Result<(), String> {
    if let Some(min_len) = obj.get("minLength").and_then(Value::as_u64)
        && (text.chars().count() as u64) < min_len
    {
        return Err(format!("{path}: string shorter than minLength {min_len}"));
    }
    if let Some(max_len) = obj.get("maxLength").and_then(Value::as_u64)
        && (text.chars().count() as u64) > max_len
    {
        return Err(format!("{path}: string longer than maxLength {max_len}"));
    }
    if let Some(pattern) = obj.get("pattern").and_then(Value::as_str)
        && !matches_pattern(pattern, text)
    {
        return Err(format!("{path}: string did not match pattern {pattern}"));
    }
    if obj.get("format").is_some()
        && !(text.len() == 10
            && jiff::civil::Date::strptime("%Y-%m-%d", text)
                .is_ok_and(|date| date.to_string() == text))
    {
        return Err(format!("{path}: invalid date format {text:?}"));
    }
    Ok(())
}

static REGEX_CACHE: LazyLock<Mutex<HashMap<String, regex::Regex>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) fn compile_pattern(pattern: &str) -> Result<(), String> {
    let mut cache = REGEX_CACHE.lock().expect("regex cache");
    if !cache.contains_key(pattern) {
        let re =
            regex::Regex::new(pattern).map_err(|e| format!("invalid pattern {pattern}: {e}"))?;
        cache.insert(pattern.to_owned(), re);
    }
    Ok(())
}

fn matches_pattern(pattern: &str, text: &str) -> bool {
    let cache = REGEX_CACHE.lock().expect("regex cache");
    cache[pattern].is_match(text)
}

fn validate_number(
    obj: &Map<String, Value>,
    number: &serde_json::Number,
    path: &str,
) -> Result<(), String> {
    let val = JsonDecimal::parse(&number.to_string())?;
    if let Some(raw) = obj.get("minimum")
        && val < JsonDecimal::parse(&raw.to_string())?
    {
        return Err(format!("{path}: number below minimum {raw}"));
    }
    if let Some(raw) = obj.get("maximum")
        && val > JsonDecimal::parse(&raw.to_string())?
    {
        return Err(format!("{path}: number above maximum {raw}"));
    }
    if let Some(raw) = obj.get("exclusiveMinimum")
        && val <= JsonDecimal::parse(&raw.to_string())?
    {
        return Err(format!("{path}: number not above exclusiveMinimum {raw}"));
    }
    if let Some(raw) = obj.get("exclusiveMaximum")
        && val >= JsonDecimal::parse(&raw.to_string())?
    {
        return Err(format!("{path}: number not below exclusiveMaximum {raw}"));
    }
    Ok(())
}

fn validate_object_keys(
    root: &Value,
    obj: &Map<String, Value>,
    map: &Map<String, Value>,
    path: &str,
) -> Result<(), String> {
    if let Some(max_props) = obj.get("maxProperties").and_then(Value::as_u64)
        && (map.len() as u64) > max_props
    {
        return Err(format!("{path}: more than {max_props} properties"));
    }
    if let Some(prop_names) = obj.get("propertyNames") {
        for key in map.keys() {
            validate_node(
                root,
                prop_names,
                &Value::String(key.clone()),
                &format!("{path}.{key}"),
            )?;
        }
    }
    if let Some(required) = obj.get("required").and_then(Value::as_array) {
        for key in required.iter().filter_map(Value::as_str) {
            if !map.contains_key(key) {
                return Err(format!("{path}: missing required property {key}"));
            }
        }
    }
    Ok(())
}

fn validate_object(
    root: &Value,
    obj: &Map<String, Value>,
    map: &Map<String, Value>,
    path: &str,
) -> Result<(), String> {
    validate_object_keys(root, obj, map, path)?;
    let properties = obj.get("properties").and_then(Value::as_object);
    if let Some(props) = properties {
        for (key, prop_schema) in props {
            if let Some(prop_val) = map.get(key) {
                validate_node(root, prop_schema, prop_val, &format!("{path}.{key}"))?;
            }
        }
    }
    if let Some(additional) = obj.get("additionalProperties")
        && additional != true
    {
        for (key, prop_val) in map {
            if properties.is_some_and(|props| props.contains_key(key)) {
                continue;
            }
            validate_node(root, additional, prop_val, &format!("{path}.{key}"))?;
        }
    }
    Ok(())
}

fn validate_array(
    root: &Value,
    obj: &Map<String, Value>,
    items: &[Value],
    path: &str,
) -> Result<(), String> {
    if let Some(min_items) = obj.get("minItems").and_then(Value::as_u64)
        && (items.len() as u64) < min_items
    {
        return Err(format!("{path}: fewer than {min_items} items"));
    }
    if let Some(max_items) = obj.get("maxItems").and_then(Value::as_u64)
        && (items.len() as u64) > max_items
    {
        return Err(format!("{path}: more than {max_items} items"));
    }
    if obj.get("uniqueItems").and_then(Value::as_bool) == Some(true) {
        for (i, left) in items.iter().enumerate() {
            if items[i + 1..].iter().any(|right| json_equal(left, right)) {
                return Err(format!("{path}: duplicate array item at index {i}"));
            }
        }
    }
    if let Some(item_schema) = obj.get("items") {
        for (i, item) in items.iter().enumerate() {
            validate_node(root, item_schema, item, &format!("{path}[{i}]"))?;
        }
    }
    if let Some(contains) = obj.get("contains")
        && !items
            .iter()
            .any(|item| validate_node(root, contains, item, path).is_ok())
    {
        return Err(format!("{path}: array did not match contains"));
    }
    Ok(())
}
