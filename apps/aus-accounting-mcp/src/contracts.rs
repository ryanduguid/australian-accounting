// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Frozen discovery is metadata, never a replacement calculation or dataset.
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

const WORKSHEET_COUNT_PLACEHOLDER: &str = "{worksheet_count}";
pub const BAS_GUIDANCE: &str = "\n- get_bas_preparation_checklist prepares a monthly or quarterly 2026-27 BAS checklist. Each result includes the source dates for its checks and due dates.\n";

pub static CATALOGUE: LazyLock<Value> = LazyLock::new(|| {
    let mut catalogue: Value = serde_json::from_str(include_str!("../data/catalogue.v1.json"))
        .expect("reviewed embedded catalogue must be JSON");
    let engine = australian_tax_calculators::api::evaluate("worksheet-catalogue", &json!({}))
        .expect("embedded worksheet catalogue");
    derive_worksheet_counts(&mut catalogue, engine.as_object().expect("catalogue map"));
    let tools = catalogue["tools"].as_array_mut().expect("tools");
    let dates = tools
        .iter()
        .find(|t| t["name"] == "get_lodgment_due_dates")
        .expect("lodgment dates tool");
    tools.push(bas_checklist_tool(dates));
    let instructions = &mut catalogue["initialize"]["instructions"];
    *instructions = json!(format!("{}{BAS_GUIDANCE}", instructions.as_str().unwrap()));
    catalogue
});

/// The native checklist and calendar share their entity, channel and fact vocabulary.
fn bas_checklist_input(input: &Value) -> Value {
    let props = &input["properties"];
    let mut facts = input["$defs"]["LodgmentFactsInput"].clone();
    // The native calendar also recognises this FBT fact. Only BAS facts affect BAS dates.
    facts["properties"]["on_fbt_client_list_by_21_may"] = json!({
        "type":["boolean","null"],"description":"FBT return fact. It has no effect on a BAS date."
    });
    json!({
        "type":"object", "additionalProperties":false,
        "$defs":{"LodgmentFactsInput":facts},
        "properties":{
            "period_end":{"type":"string","format":"date","description":"Last day of the reporting month or quarter in 2026-27.",
                "enum":["2026-07-31","2026-08-31","2026-09-30","2026-10-31","2026-11-30","2026-12-31",
                        "2027-01-31","2027-02-28","2027-03-31","2027-04-30","2027-05-31","2027-06-30"]},
            "reporting_cycle":{"type":"string","enum":["monthly","quarterly"]},
            "accounting_basis":{"type":"string","enum":["cash","accruals"]},
            "gst_reporting_method":{"type":"string","enum":["simpler_bas","full"]},
            "obligations":{"type":"array","uniqueItems":true,"items":{"enum":lodgment_calendar::api::OBLIGATIONS},"description":"Additional obligations supplied by the operator. Use an empty list for GST only."},
            "payg_instalment_method":{"enum":["amount","rate",null],"description":"Required when payg_instalments is selected. Otherwise omit or pass null."},
            "entity_type":props["entity_type"], "channel":props["channel"],
            "facts":{"anyOf":[{"$ref":"#/$defs/LodgmentFactsInput"},{"type":"null"}],
                "description":"Shared calendar facts. Omit unknown facts. Only facts relevant to this BAS can affect its dates."}
        },
        "required":["period_end","reporting_cycle","accounting_basis","gst_reporting_method","obligations","entity_type","channel"],
        "allOf":[
            {
                "if":{"properties":{"obligations":{"contains":{"const":"payg_instalments"}}}},
                "then":{"required":["payg_instalment_method"],"properties":{"payg_instalment_method":{"enum":["amount","rate"]}}},
                "else":{"properties":{"payg_instalment_method":{"type":"null"}}}
            },
            {
                "if":{"properties":{"reporting_cycle":{"const":"quarterly"}}},
                "then":{"properties":{"period_end":{"enum":["2026-09-30","2026-12-31","2027-03-31","2027-06-30"]}}},
                "else":{"properties":{"obligations":{"items":{"not":{"enum":["payg_instalments","fbt_instalments"]}}}}}
            }
        ]

    })
}

fn bas_checklist_tool(dates: &Value) -> Value {
    json!({
        "name": "get_bas_preparation_checklist",
        "title": "Get BAS preparation checklist",
        "description": "Prepare a checklist for one monthly or quarterly 2026-27 BAS for a GST-registered business. Supply the established obligations and reporting choices. Returns checks, records, labels, cited sources and due dates, including UNKNOWN where facts are missing. It does not calculate amounts, choose a method, lodge or pay.",
        "annotations": dates["annotations"],
        "inputSchema": bas_checklist_input(&dates["inputSchema"]),
        "outputSchema": {
            "type":"object",
            "$defs":{
                "LodgmentObligation":dates["outputSchema"]["$defs"]["LodgmentObligation"],
                "Source":{"type":"object","required":["url","section","page_updated","read"],"properties":{
                    "url":{"type":"string"},"section":{"type":"string"},"page_updated":{"type":"string"},"read":{"type":"string","format":"date"}
                }}
            },
            "properties":{
                "ok":{"const":true},"engine":{"const":"lodgment-calendar"},"engine_version":{"type":"string"},
                "calendar":{"const":"bas_preparation_checklist"},"schema":{"const":lodgment_calendar::api::SCHEMA},
                "request":{"type":"object"},"period":{"type":"string"},"facts_used":{"type":"object"},
                "due_dates":{"type":"array","items":{"$ref":"#/$defs/LodgmentObligation"}},
                "weekend_and_holiday_rule":{"type":"object","required":["text","sources"],"properties":{
                    "text":{"type":"string"},"sources":{"type":"array","items":{"$ref":"#/$defs/Source"}}
                }},
                "items":{"type":"array","items":{"type":"object","required":["id","obligation","step","labels","text","source"],"properties":{
                    "id":{"type":"string"},"obligation":{"type":"string"},"step":{"type":"string"},
                    "labels":{"type":"array","items":{"type":"string"}},"text":{"type":"string"},"source":{"$ref":"#/$defs/Source"}
                }}},
                "not_covered":{"type":"array","items":{"type":"string"}},"privacy":{"type":"string"},"warnings":{"type":"array","items":{"type":"string"}},
                "sources_read":{"type":"string","format":"date"}
            },
            "required":["ok","engine","engine_version","calendar","schema","request","period","facts_used","due_dates","weekend_and_holiday_rule","items","not_covered","privacy","warnings","sources_read"]
        }
    })
}

fn derive_worksheet_counts(catalogue: &mut Value, engine_kinds: &serde_json::Map<String, Value>) {
    let tool = catalogue["tools"]
        .as_array_mut()
        .and_then(|tools| {
            tools
                .iter_mut()
                .find(|t| t["name"] == "calculate_tax_worksheet")
        })
        .expect("calculate_tax_worksheet tool");
    let count = tool["inputSchema"]["properties"]["facts"]["discriminator"]["mapping"]
        .as_object()
        .expect("calculate_tax_worksheet discriminator mapping")
        .keys()
        .filter(|kind| engine_kinds.contains_key(*kind))
        .count()
        .to_string();
    substitute_count(&mut tool["description"], &count);
    substitute_count(&mut catalogue["initialize"]["instructions"], &count);
}

fn substitute_count(slot: &mut Value, count: &str) {
    let text = slot.as_str().expect("worksheet count text");
    debug_assert!(text.contains(WORKSHEET_COUNT_PLACEHOLDER));
    *slot = Value::String(text.replace(WORKSHEET_COUNT_PLACEHOLDER, count));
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

/// Validates a JSON value against the reviewed Draft 2020-12 subset used in embedded tool schemas.
pub fn validate_schema(schema: &Value, value: &Value) -> Result<(), String> {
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
    if let Some(ty) = schema.get("type") {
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
    if let Some(branches) = schema.get("anyOf").and_then(Value::as_array)
        && !branches
            .iter()
            .any(|branch| validate_node(root, branch, value, path).is_ok())
    {
        return Err(format!("{path}: value did not match anyOf"));
    }
    if let Some(branches) = schema.get("allOf").and_then(Value::as_array) {
        for branch in branches {
            validate_node(root, branch, value, path)?;
        }
    }
    if let Some(branches) = schema.get("oneOf").and_then(Value::as_array) {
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
    if let Some(forbidden) = schema.get("not")
        && validate_node(root, forbidden, value, path).is_ok()
    {
        return Err(format!("{path}: value matched forbidden not schema"));
    }
    if let Some(condition) = schema.get("if") {
        let branch = if validate_node(root, condition, value, path).is_ok() {
            schema.get("then")
        } else {
            schema.get("else")
        };
        if let Some(target) = branch {
            validate_node(root, target, value, path)?;
        }
    }
    match value {
        Value::String(text) => validate_string(schema, text, path)?,
        Value::Number(number) => validate_number(schema, number, path)?,
        Value::Object(map) => validate_object(root, schema, map, path)?,
        Value::Array(items) => validate_array(root, schema, items, path)?,
        Value::Null | Value::Bool(_) => {}
    }
    Ok(())
}

fn matches_type(name: &str, value: &Value) -> bool {
    match name {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "integer" => is_json_integer(value),
        "number" => value.is_number(),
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
    if let Some(min_len) = schema.get("minLength").and_then(Value::as_u64)
        && (text.chars().count() as u64) < min_len
    {
        return Err(format!("{path}: string shorter than minLength {min_len}"));
    }
    if let Some(max_len) = schema.get("maxLength").and_then(Value::as_u64)
        && (text.chars().count() as u64) > max_len
    {
        return Err(format!("{path}: string longer than maxLength {max_len}"));
    }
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

fn validate_number(schema: &Value, number: &serde_json::Number, path: &str) -> Result<(), String> {
    if let Some(min) = schema.get("minimum").and_then(Value::as_f64)
        && number.as_f64().is_none_or(|v| v < min)
    {
        return Err(format!("{path}: number below minimum {min}"));
    }
    if let Some(max) = schema.get("maximum").and_then(Value::as_f64)
        && number.as_f64().is_none_or(|v| v > max)
    {
        return Err(format!("{path}: number above maximum {max}"));
    }
    Ok(())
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
    if let Some(additional) = schema.get("additionalProperties") {
        for (key, prop_val) in map {
            if properties.is_some_and(|props| props.contains_key(key)) {
                continue;
            }
            if additional == &Value::Bool(false) {
                return Err(format!("{path}: unexpected property {key}"));
            }
            if additional.is_object() {
                validate_node(root, additional, prop_val, &format!("{path}.{key}"))?;
            }
        }
    }
    Ok(())
}

fn validate_array(root: &Value, schema: &Value, items: &[Value], path: &str) -> Result<(), String> {
    if let Some(min_items) = schema.get("minItems").and_then(Value::as_u64)
        && (items.len() as u64) < min_items
    {
        return Err(format!("{path}: fewer than {min_items} items"));
    }
    if let Some(max_items) = schema.get("maxItems").and_then(Value::as_u64)
        && (items.len() as u64) > max_items
    {
        return Err(format!("{path}: more than {max_items} items"));
    }
    if schema.get("uniqueItems").and_then(Value::as_bool) == Some(true) {
        for (i, left) in items.iter().enumerate() {
            if items[i + 1..].contains(left) {
                return Err(format!("{path}: duplicate array item at index {i}"));
            }
        }
    }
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
        let instructions = CATALOGUE["initialize"]["instructions"].as_str().unwrap();
        let description = tool("calculate_tax_worksheet").unwrap()["description"]
            .as_str()
            .unwrap();
        assert!(instructions.contains(&format!("covers {served} bounded worksheets")));
        assert!(description.contains(&format!(
            "Calculate one of {served} bounded tax and super worksheets"
        )));
        assert!(!instructions.contains("fourteen"));
        assert!(!description.contains("fourteen"));
        assert!(!instructions.contains(WORKSHEET_COUNT_PLACEHOLDER));
        assert!(!description.contains(WORKSHEET_COUNT_PLACEHOLDER));
    }

    #[test]
    fn derive_worksheet_counts_tracks_catalogue_changes() {
        let mut mapping = serde_json::Map::new();
        let mut engine_kinds = serde_json::Map::new();
        for i in 0..70 {
            let kind = format!("kind_{i}");
            mapping.insert(kind.clone(), json!(format!("#/$defs/Kind{i}")));
            engine_kinds.insert(kind, json!({}));
        }
        engine_kinds.insert("unadvertised_kind".into(), json!({}));
        let mut catalogue = json!({
            "initialize": {
                "instructions": "covers {worksheet_count} bounded worksheets"
            },
            "tools": [{
                "name": "calculate_tax_worksheet",
                "description": "Calculate one of {worksheet_count} bounded tax and super worksheets.",
                "inputSchema": {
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
            catalogue["initialize"]["instructions"],
            "covers 70 bounded worksheets"
        );
        assert_eq!(
            catalogue["tools"][0]["description"],
            "Calculate one of 70 bounded tax and super worksheets."
        );
    }

    #[test]
    fn validate_schema_covers_all_keywords_and_negative_cases() {
        assert_eq!(
            validate_output("unknown_tool", &json!({})),
            Err("Unknown tool".into())
        );
        assert!(
            validate_output("refuse_div7a", &json!({"ok": "bad"}))
                .unwrap_err()
                .starts_with("Invalid output for refuse_div7a:")
        );
        assert!(validate_schema(&json!({"$ref": "https://example.com/a"}), &json!({})).is_err());
        assert!(validate_schema(&json!({"$ref": "#/$defs/Missing"}), &json!({})).is_err());
        assert!(validate_schema(&json!({"type": "number"}), &json!(1.25)).is_ok());
        assert!(
            validate_schema(
                &json!({"type": "integer"}),
                &serde_json::from_str("18446744073709551616").unwrap()
            )
            .is_ok()
        );
        assert!(validate_schema(&json!({"type": "integer"}), &json!("1")).is_err());
        assert!(validate_schema(&json!({"type": "integer"}), &json!(1.5)).is_err());
        assert!(validate_schema(&json!({"type": "unknown"}), &json!(1)).is_err());
        assert!(validate_schema(&json!({"type": ["string", "null"]}), &json!(true)).is_err());
        assert!(validate_schema(&json!({"const": true}), &json!(false)).is_err());
        assert!(validate_schema(&json!({"enum": ["a", "b"]}), &json!("c")).is_err());
        assert!(
            validate_schema(
                &json!({"anyOf": [{"type": "string"}, {"type": "null"}]}),
                &json!(1)
            )
            .is_err()
        );
        assert!(
            validate_schema(
                &json!({"allOf": [{"type": "string"}, {"minLength": 2}]}),
                &json!("x")
            )
            .is_err()
        );
        assert!(
            validate_schema(
                &json!({"oneOf": [{"type": "integer"}, {"minimum": 0}]}),
                &json!(5)
            )
            .is_err()
        );
        assert!(validate_schema(&json!({"not": {"const": 1}}), &json!(1)).is_err());
        assert!(
            validate_schema(
                &json!({"if": {"type": "integer"}, "then": {"minimum": 10}, "else": {"maxLength": 2}}),
                &json!(5)
            )
            .is_err()
        );
        assert!(
            validate_schema(
                &json!({"if": {"type": "integer"}, "then": {"minimum": 10}, "else": {"maxLength": 2}}),
                &json!("abc")
            )
            .is_err()
        );
        assert!(validate_schema(&json!({"pattern": "[invalid"}), &json!("a")).is_err());
        assert!(validate_schema(&json!({"pattern": "^[0-9]+$"}), &json!("abc")).is_err());
        assert!(validate_schema(&json!({"format": "date"}), &json!("2026-02-30")).is_err());
        assert!(validate_schema(&json!({"format": "date"}), &json!("2026-07-01")).is_ok());
        assert!(validate_schema(&json!({"minimum": 1, "maximum": 5}), &json!(0)).is_err());
        assert!(validate_schema(&json!({"minimum": 1, "maximum": 5}), &json!(6)).is_err());
        assert!(
            validate_schema(
                &json!({"type": "object", "required": ["a"], "properties": {"a": {"type": "string"}}, "additionalProperties": false}),
                &json!({})
            )
            .is_err()
        );
        assert!(
            validate_schema(
                &json!({"type": "object", "properties": {"a": {"type": "string"}}, "additionalProperties": false}),
                &json!({"a": "ok", "extra": 1})
            )
            .is_err()
        );
        assert!(
            validate_schema(
                &json!({"type": "object", "properties": {"a": {"type": "string"}}, "additionalProperties": {"type": "integer"}}),
                &json!({"a": "ok", "extra": "nope"})
            )
            .is_err()
        );
        assert!(validate_schema(&json!({"minItems": 2}), &json!([1])).is_err());
        assert!(validate_schema(&json!({"maxItems": 1}), &json!([1, 2])).is_err());
        assert!(validate_schema(&json!({"uniqueItems": true}), &json!([1, 1])).is_err());
        assert!(validate_schema(&json!({"contains": {"const": "x"}}), &json!(["y"])).is_err());
    }
}
