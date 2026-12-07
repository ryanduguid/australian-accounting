// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Narrowly scoped, fail-closed JSON Schema Draft 2020-12 validator for embedded tool schemas.
mod decimal;
#[cfg(test)]
mod tests;

use decimal::{JsonDecimal, json_equal};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

const ALLOWED_KEYWORDS: &[&str] = &[
    "$schema",
    "$id",
    "$comment",
    "$defs",
    "title",
    "description",
    "default",
    "examples",
    "discriminator",
    "$ref",
    "type",
    "const",
    "enum",
    "anyOf",
    "allOf",
    "oneOf",
    "not",
    "if",
    "then",
    "else",
    "minLength",
    "maxLength",
    "pattern",
    "format",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "required",
    "properties",
    "additionalProperties",
    "maxProperties",
    "propertyNames",
    "minItems",
    "maxItems",
    "uniqueItems",
    "items",
    "contains",
];

const VALID_TYPES: &[&str] = &[
    "null", "boolean", "integer", "number", "string", "array", "object",
];

/// Validates a JSON value against the reviewed Draft 2020-12 subset used in embedded tool schemas.
pub fn validate_schema(schema: &Value, value: &Value) -> Result<(), String> {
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
    let obj = schema
        .as_object()
        .ok_or_else(|| format!("{path}: schema must be an object or boolean"))?;
    for key in obj.keys() {
        if !ALLOWED_KEYWORDS.contains(&key.as_str()) {
            return Err(format!("{path}: unsupported schema keyword {key}"));
        }
    }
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
    if let Some(raw_ref) = obj.get("$ref") {
        let target = req_str(raw_ref, "$ref", path)?;
        let def_name = target
            .strip_prefix("#/$defs/")
            .ok_or_else(|| format!("{path}: unsupported $ref {target}"))?;
        let def = root
            .get("$defs")
            .and_then(|defs| defs.get(def_name))
            .ok_or_else(|| format!("{path}: missing $defs entry {def_name}"))?;
        validate_node(root, def, value, path)?;
    }
    if let Some(ty) = obj.get("type") {
        validate_type(ty, value, path)?;
    }
    if let Some(expected) = obj.get("const")
        && !json_equal(value, expected)
    {
        return Err(format!("{path}: expected const {expected}"));
    }
    if let Some(raw_enum) = obj.get("enum") {
        let options = req_array(raw_enum, "enum", path)?;
        if !options.iter().any(|item| json_equal(item, value)) {
            return Err(format!("{path}: value not in enum"));
        }
    }
    Ok(())
}

fn validate_type(ty: &Value, value: &Value, path: &str) -> Result<(), String> {
    let matched = match ty {
        Value::String(name) => {
            check_type_name(name, path)?;
            matches_type(name, value)
        }
        Value::Array(names) => {
            let mut hit = false;
            for item in names {
                let name = req_str(item, "type", path)?;
                check_type_name(name, path)?;
                if matches_type(name, value) {
                    hit = true;
                }
            }
            hit
        }
        _ => return Err(format!("{path}: type must be string or array")),
    };
    if !matched {
        return Err(format!("{path}: expected type {ty}"));
    }
    Ok(())
}

fn check_type_name(name: &str, path: &str) -> Result<(), String> {
    if !VALID_TYPES.contains(&name) {
        return Err(format!("{path}: unknown schema type {name}"));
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
    if let Some(raw) = obj.get("anyOf") {
        let branches = req_array(raw, "anyOf", path)?;
        if !branches
            .iter()
            .any(|branch| validate_node(root, branch, value, path).is_ok())
        {
            return Err(format!("{path}: value did not match anyOf"));
        }
    }
    if let Some(raw) = obj.get("allOf") {
        for branch in req_array(raw, "allOf", path)? {
            validate_node(root, branch, value, path)?;
        }
    }
    if let Some(raw) = obj.get("oneOf") {
        let matched = req_array(raw, "oneOf", path)?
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
    if let Some(raw) = obj.get("minLength") {
        let min_len = req_nonneg_int(raw, "minLength", path)?;
        if (text.chars().count() as u64) < min_len {
            return Err(format!("{path}: string shorter than minLength {min_len}"));
        }
    }
    if let Some(raw) = obj.get("maxLength") {
        let max_len = req_nonneg_int(raw, "maxLength", path)?;
        if (text.chars().count() as u64) > max_len {
            return Err(format!("{path}: string longer than maxLength {max_len}"));
        }
    }
    if let Some(raw) = obj.get("pattern") {
        let pattern = req_str(raw, "pattern", path)?;
        if !matches_pattern(pattern, text)? {
            return Err(format!("{path}: string did not match pattern {pattern}"));
        }
    }
    if let Some(raw) = obj.get("format") {
        let fmt = req_str(raw, "format", path)?;
        if fmt != "date" {
            return Err(format!("{path}: unsupported format {fmt}"));
        }
        if !(text.len() == 10
            && jiff::civil::Date::strptime("%Y-%m-%d", text)
                .is_ok_and(|date| date.to_string() == text))
        {
            return Err(format!("{path}: invalid date format {text:?}"));
        }
    }
    Ok(())
}

fn matches_pattern(pattern: &str, text: &str) -> Result<bool, String> {
    static CACHE: LazyLock<Mutex<HashMap<String, regex::Regex>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let mut cache = CACHE.lock().expect("regex cache");
    if let Some(re) = cache.get(pattern) {
        return Ok(re.is_match(text));
    }
    let re = regex::Regex::new(pattern).map_err(|e| format!("invalid pattern {pattern}: {e}"))?;
    let matched = re.is_match(text);
    cache.insert(pattern.to_owned(), re);
    Ok(matched)
}

fn validate_number(
    obj: &Map<String, Value>,
    number: &serde_json::Number,
    path: &str,
) -> Result<(), String> {
    let val = JsonDecimal::parse(&number.to_string())?;
    if let Some(raw) = obj.get("minimum") {
        let min = req_decimal(raw, "minimum", path)?;
        if val < min {
            return Err(format!("{path}: number below minimum {raw}"));
        }
    }
    if let Some(raw) = obj.get("maximum") {
        let max = req_decimal(raw, "maximum", path)?;
        if val > max {
            return Err(format!("{path}: number above maximum {raw}"));
        }
    }
    if let Some(raw) = obj.get("exclusiveMinimum") {
        let min = req_decimal(raw, "exclusiveMinimum", path)?;
        if val <= min {
            return Err(format!("{path}: number not above exclusiveMinimum {raw}"));
        }
    }
    if let Some(raw) = obj.get("exclusiveMaximum") {
        let max = req_decimal(raw, "exclusiveMaximum", path)?;
        if val >= max {
            return Err(format!("{path}: number not below exclusiveMaximum {raw}"));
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
    if let Some(raw) = obj.get("maxProperties") {
        let max_props = req_nonneg_int(raw, "maxProperties", path)?;
        if (map.len() as u64) > max_props {
            return Err(format!("{path}: more than {max_props} properties"));
        }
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
    if let Some(raw) = obj.get("required") {
        for item in req_array(raw, "required", path)? {
            let key = req_str(item, "required", path)?;
            if !map.contains_key(key) {
                return Err(format!("{path}: missing required property {key}"));
            }
        }
    }
    let properties = match obj.get("properties") {
        Some(raw) => Some(req_object(raw, "properties", path)?),
        None => None,
    };
    if let Some(props) = properties {
        for (key, prop_schema) in props {
            if let Some(prop_val) = map.get(key) {
                validate_node(root, prop_schema, prop_val, &format!("{path}.{key}"))?;
            }
        }
    }
    if let Some(additional) = obj.get("additionalProperties") {
        validate_additional_properties(root, additional, properties, map, path)?;
    }
    Ok(())
}

fn validate_additional_properties(
    root: &Value,
    additional: &Value,
    properties: Option<&Map<String, Value>>,
    map: &Map<String, Value>,
    path: &str,
) -> Result<(), String> {
    if !additional.is_boolean() && !additional.is_object() {
        return Err(format!(
            "{path}: additionalProperties must be boolean or object"
        ));
    }
    for (key, prop_val) in map {
        if properties.is_some_and(|props| props.contains_key(key)) {
            continue;
        }
        validate_node(root, additional, prop_val, &format!("{path}.{key}"))?;
    }
    Ok(())
}

fn validate_array(
    root: &Value,
    obj: &Map<String, Value>,
    items: &[Value],
    path: &str,
) -> Result<(), String> {
    if let Some(raw) = obj.get("minItems") {
        let min_items = req_nonneg_int(raw, "minItems", path)?;
        if (items.len() as u64) < min_items {
            return Err(format!("{path}: fewer than {min_items} items"));
        }
    }
    if let Some(raw) = obj.get("maxItems") {
        let max_items = req_nonneg_int(raw, "maxItems", path)?;
        if (items.len() as u64) > max_items {
            return Err(format!("{path}: more than {max_items} items"));
        }
    }
    if let Some(raw) = obj.get("uniqueItems")
        && req_bool(raw, "uniqueItems", path)?
    {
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

fn req_str<'a>(val: &'a Value, kw: &str, path: &str) -> Result<&'a str, String> {
    val.as_str()
        .ok_or_else(|| format!("{path}: {kw} must be a string"))
}

fn req_array<'a>(val: &'a Value, kw: &str, path: &str) -> Result<&'a [Value], String> {
    val.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("{path}: {kw} must be an array"))
}

fn req_object<'a>(val: &'a Value, kw: &str, path: &str) -> Result<&'a Map<String, Value>, String> {
    val.as_object()
        .ok_or_else(|| format!("{path}: {kw} must be an object"))
}

fn req_bool(val: &Value, kw: &str, path: &str) -> Result<bool, String> {
    val.as_bool()
        .ok_or_else(|| format!("{path}: {kw} must be a boolean"))
}

fn req_nonneg_int(val: &Value, kw: &str, path: &str) -> Result<u64, String> {
    val.as_u64()
        .ok_or_else(|| format!("{path}: {kw} must be a non-negative integer"))
}

fn req_decimal(val: &Value, kw: &str, path: &str) -> Result<JsonDecimal, String> {
    let number = val
        .as_number()
        .ok_or_else(|| format!("{path}: {kw} must be a number"))?;
    JsonDecimal::parse(&number.to_string())
}
