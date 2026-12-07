// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Frozen discovery is metadata, never a replacement calculation or dataset.
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

const WORKSHEET_COUNT_PLACEHOLDER: &str = "{worksheet_count}";

pub static CATALOGUE: LazyLock<Value> = LazyLock::new(|| {
    let mut catalogue: Value = serde_json::from_str(include_str!("../data/catalogue.v1.json"))
        .expect("reviewed embedded catalogue must be JSON");
    let worksheets = catalogue["tools"]
        .as_array_mut()
        .and_then(|tools| {
            tools
                .iter_mut()
                .find(|t| t["name"] == "calculate_tax_worksheet")
        })
        .expect("calculate_tax_worksheet tool");
    crate::adapters::tax::open_other_kinds(&mut worksheets["inputSchema"]);
    let kinds: Vec<&str> = crate::adapters::tax::kinds().collect();
    derive_worksheet_counts(&mut catalogue, &kinds);
    catalogue
});

fn derive_worksheet_counts(catalogue: &mut Value, engine_kinds: &[&str]) {
    let tool = catalogue["tools"]
        .as_array_mut()
        .and_then(|tools| {
            tools
                .iter_mut()
                .find(|t| t["name"] == "calculate_tax_worksheet")
        })
        .expect("calculate_tax_worksheet tool");
    let schema = &tool["inputSchema"];
    let typed = schema["properties"]["facts"]["discriminator"]["mapping"]
        .as_object()
        .expect("calculate_tax_worksheet discriminator mapping")
        .keys()
        .map(String::as_str);
    let other = crate::adapters::tax::other_kinds(schema);
    let count = typed
        .chain(other)
        .filter(|kind| engine_kinds.contains(kind))
        .count()
        .to_string();
    let description = tool["description"]
        .as_str()
        .expect("calculate_tax_worksheet description");
    debug_assert!(description.contains(WORKSHEET_COUNT_PLACEHOLDER));
    tool["description"] = Value::String(description.replace(WORKSHEET_COUNT_PLACEHOLDER, &count));
}

pub fn tool(name: &str) -> Option<&'static Value> {
    CATALOGUE["tools"]
        .as_array()?
        .iter()
        .find(|t| t["name"] == name)
}

pub fn check_arguments(name: &str, args: &Value) -> Result<(), String> {
    let spec = tool(name).ok_or_else(|| format!("Unknown tool: {name}"))?;
    let properties = spec["inputSchema"]["properties"].as_object().unwrap();
    let args = args.as_object().ok_or("arguments must be an object")?;
    let mut unknown: Vec<_> = args
        .keys()
        .filter(|k| !properties.contains_key(*k))
        .cloned()
        .collect();
    unknown.sort();
    if !unknown.is_empty() {
        return Err(format!(
            "{name}: unsupported arguments: {}",
            unknown.join(", ")
        ));
    }
    Ok(())
}

/// Output models permit additional engine fields but validate declared values.
pub fn validate_output(name: &str, result: &Value) -> Result<(), String> {
    let spec = tool(name).ok_or("Unknown tool")?;
    validate_schema(&spec["outputSchema"], result)
        .map_err(|e| format!("Invalid output for {name}: {e}"))
}

fn validate_schema(schema: &Value, value: &Value) -> Result<(), String> {
    validate_node(schema, schema, value, "$")
}

fn validate_node(root: &Value, schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    if let Some(target) = schema.get("$ref").and_then(Value::as_str) {
        let def_name = target
            .strip_prefix("#/$defs/")
            .ok_or_else(|| format!("{path}: unsupported $ref {target}"))?;
        let def = root
            .get("$defs")
            .and_then(|defs| defs.get(def_name))
            .ok_or_else(|| format!("{path}: missing $defs entry {def_name}"))?;
        validate_node(root, def, value, path)?;
    }
    if let Some(ty) = schema.get("type").and_then(Value::as_str)
        && !matches_type(ty, value)
    {
        return Err(format!("{path}: expected type {ty}"));
    }
    if let Some(expected) = schema.get("const")
        && value != expected
    {
        return Err(format!("{path}: expected const {expected}"));
    }
    if let Some(options) = schema.get("enum").and_then(Value::as_array)
        && !options.iter().any(|item| item == value)
    {
        return Err(format!("{path}: value not in enum"));
    }
    validate_combinators(root, schema, value, path)?;
    match value {
        Value::String(text) => validate_string(schema, text, path)?,
        Value::Object(map) => validate_object(root, schema, map, path)?,
        Value::Array(items) => validate_array(root, schema, items, path)?,
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
    Ok(())
}

fn validate_combinators(
    root: &Value,
    schema: &Value,
    value: &Value,
    path: &str,
) -> Result<(), String> {
    if let Some(branches) = schema.get("anyOf").and_then(Value::as_array)
        && !branches
            .iter()
            .any(|branch| validate_node(root, branch, value, path).is_ok())
    {
        return Err(format!("{path}: value did not match anyOf"));
    }
    if let Some(forbidden) = schema.get("not")
        && validate_node(root, forbidden, value, path).is_ok()
    {
        return Err(format!("{path}: value matched forbidden not schema"));
    }
    if let Some(condition) = schema.get("if")
        && validate_node(root, condition, value, path).is_ok()
        && let Some(then_schema) = schema.get("then")
    {
        validate_node(root, then_schema, value, path)?;
    }
    Ok(())
}

fn matches_type(name: &str, value: &Value) -> bool {
    match name {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "integer" => is_json_integer(value),
        "string" => value.is_string(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        _ => false,
    }
}

fn is_json_integer(value: &Value) -> bool {
    let Some(number) = value.as_number() else {
        return false;
    };
    if number.as_i64().is_some() || number.as_u64().is_some() {
        return true;
    }
    let raw = number.to_string();
    let digits = raw.strip_prefix('-').unwrap_or(&raw);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

fn validate_string(schema: &Value, text: &str, path: &str) -> Result<(), String> {
    if let Some(pattern) = schema.get("pattern").and_then(Value::as_str)
        && !matches_pattern(pattern, text)?
    {
        return Err(format!("{path}: string did not match pattern {pattern}"));
    }
    if schema.get("format").and_then(Value::as_str) == Some("date")
        && !(text.len() == 10
            && jiff::civil::Date::strptime("%Y-%m-%d", text)
                .is_ok_and(|date| date.to_string() == text))
    {
        return Err(format!("{path}: invalid date format {text:?}"));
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

fn validate_object(
    root: &Value,
    schema: &Value,
    map: &serde_json::Map<String, Value>,
    path: &str,
) -> Result<(), String> {
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for key in required.iter().filter_map(Value::as_str) {
            if !map.contains_key(key) {
                return Err(format!("{path}: missing required property {key}"));
            }
        }
    }
    let properties = schema.get("properties").and_then(Value::as_object);
    if let Some(props) = properties {
        for (key, prop_schema) in props {
            if let Some(prop_val) = map.get(key) {
                validate_node(root, prop_schema, prop_val, &format!("{path}.{key}"))?;
            }
        }
    }
    if let Some(additional) = schema.get("additionalProperties")
        && additional.is_object()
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

fn validate_array(root: &Value, schema: &Value, items: &[Value], path: &str) -> Result<(), String> {
    if let Some(item_schema) = schema.get("items") {
        for (i, item) in items.iter().enumerate() {
            validate_node(root, item_schema, item, &format!("{path}[{i}]"))?;
        }
    }
    if let Some(contains) = schema.get("contains")
        && !items
            .iter()
            .any(|item| validate_node(root, contains, item, path).is_ok())
    {
        return Err(format!("{path}: array did not match contains"));
    }
    Ok(())
}

pub fn success(result: Value) -> Value {
    json!({"content":[{"type":"text","text":serde_json::to_string_pretty(&result).unwrap()}],
           "structuredContent":result,"isError":false,"resultType":"complete"})
}

pub fn error(message: String) -> Value {
    json!({"content":[{"type":"text","text":message}],"isError":true,"resultType":"complete"})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worksheet_count_is_derived_from_advertised_catalogue() {
        let served = crate::adapters::tax::advertised_worksheets()
            .unwrap()
            .as_object()
            .unwrap()
            .len();
        let description = tool("calculate_tax_worksheet").unwrap()["description"]
            .as_str()
            .unwrap();
        assert!(description.contains(&format!(
            "Calculate one of {served} bounded tax and super worksheets"
        )));
        assert!(!description.contains("fourteen"));
        assert!(!description.contains(WORKSHEET_COUNT_PLACEHOLDER));
    }

    #[test]
    fn derive_worksheet_counts_tracks_catalogue_changes() {
        let mut mapping = serde_json::Map::new();
        let names: Vec<String> = (0..70).map(|i| format!("kind_{i}")).collect();
        for (i, kind) in names.iter().enumerate() {
            mapping.insert(kind.clone(), json!(format!("#/$defs/Kind{i}")));
        }
        let mut engine_kinds: Vec<&str> = names.iter().map(String::as_str).collect();
        engine_kinds.extend(["unadvertised_kind", "other_kind"]);
        let mut catalogue = json!({
            "tools": [{
                "name": "calculate_tax_worksheet",
                "description": "Calculate one of {worksheet_count} bounded tax and super worksheets.",
                "inputSchema": {
                    "$defs": {"WorksheetFacts": {"properties": {"kind": {"enum": ["other_kind"]}}}},
                    "properties": {
                        "facts": {
                            "discriminator": {
                                "mapping": mapping
                            }
                        }
                    }
                }
            }]
        });
        derive_worksheet_counts(&mut catalogue, &engine_kinds);
        assert_eq!(
            catalogue["tools"][0]["description"],
            "Calculate one of 71 bounded tax and super worksheets."
        );
    }

    #[test]
    fn validate_schema_covers_all_keywords_and_negative_cases() {
        assert!(validate_schema(&json!({"$ref": "https://example.com/a"}), &json!({})).is_err());
        assert!(validate_schema(&json!({"$ref": "#/$defs/Missing"}), &json!({})).is_err());
        assert!(validate_schema(&json!({"type": "unknown"}), &json!(1)).is_err());
        assert!(
            validate_schema(
                &json!({"type": "integer"}),
                &serde_json::from_str("18446744073709551616").unwrap()
            )
            .is_ok()
        );
        assert!(validate_schema(&json!({"type": "integer"}), &json!("1")).is_err());
        assert!(validate_schema(&json!({"type": "integer"}), &json!(1.5)).is_err());
        assert!(validate_schema(&json!({"const": true}), &json!(false)).is_err());
        assert!(validate_schema(&json!({"enum": ["a", "b"]}), &json!("c")).is_err());
        assert!(
            validate_schema(
                &json!({"anyOf": [{"type": "string"}, {"type": "null"}]}),
                &json!(1)
            )
            .is_err()
        );
        assert!(validate_schema(&json!({"not": {"const": 1}}), &json!(1)).is_err());
        assert!(
            validate_schema(
                &json!({"if": {"type": "object"}, "then": {"required": ["must"]}}),
                &json!({})
            )
            .is_err()
        );
        assert!(validate_schema(&json!({"pattern": "[invalid"}), &json!("a")).is_err());
        assert!(validate_schema(&json!({"pattern": "^[0-9]+$"}), &json!("abc")).is_err());
        assert!(validate_schema(&json!({"format": "date"}), &json!("2026-02-30")).is_err());
        assert!(validate_schema(&json!({"format": "date"}), &json!("2026-07-01")).is_ok());
        assert!(
            validate_schema(&json!({"type": "object", "required": ["a"]}), &json!({})).is_err()
        );
        assert!(
            validate_schema(
                &json!({"type": "object", "properties": {"a": {"type": "string"}}, "additionalProperties": {"type": "string"}}),
                &json!({"a": "ok", "extra": 1})
            )
            .is_err()
        );
        assert!(validate_schema(&json!({"contains": {"const": "x"}}), &json!(["y"])).is_err());
    }
}
