// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Draft 2020-12 JSON Schema generation for linked `australian-tax-calculators` worksheets.
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub(super) fn period_argument_enums(entry: &Value) -> BTreeMap<String, Vec<Value>> {
    let mut enums: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for period in entry["supported_periods"].as_array().unwrap() {
        for (key, val) in period["arguments"].as_object().unwrap() {
            let values = enums.entry(key.clone()).or_default();
            if !values.contains(val) {
                values.push(val.clone());
            }
        }
    }
    enums
}

fn parse_bound(token: &str) -> Option<i64> {
    let trimmed = token.trim_end_matches([',', ':', ';', '.', ')']);
    trimmed.replace(',', "").parse::<i64>().ok()
}

fn apply_integer_constraints(desc: &str, prop: &mut Map<String, Value>) {
    if desc.starts_with("integer 1, 2, 3, 5 or 6") {
        let values = if desc.contains("or 4 when no TFN") {
            json!([1, 2, 3, 4, 5, 6])
        } else {
            json!([1, 2, 3, 5, 6])
        };
        prop.insert("enum".into(), values);
        return;
    }
    let after_prefix = desc
        .strip_prefix("integer from ")
        .or_else(|| desc.strip_prefix("JSON integer from "))
        .or_else(|| desc.strip_prefix("whole number from "))
        .or_else(|| desc.strip_prefix("integer "));
    let Some(rest) = after_prefix else {
        return;
    };
    let mut words = rest.split_whitespace();
    let Some(lo) = words.next().and_then(parse_bound) else {
        return;
    };
    prop.insert("minimum".into(), json!(lo));
    if words.next() == Some("to")
        && !desc.contains(", or to ")
        && let Some(hi_token) = words.next()
        && let Some(hi) = parse_bound(hi_token)
        && (hi_token.ends_with([',', ':', ';', '.']) || words.next().is_none())
    {
        prop.insert("maximum".into(), json!(hi));
    }
}

fn apply_string_constraints(desc: &str, prop: &mut Map<String, Value>) {
    if desc.starts_with("YYYY-MM-DD, or not_held") {
        prop.insert(
            "anyOf".into(),
            json!([
                {"type": "string", "format": "date"},
                {"type": "string", "const": "not_held"},
            ]),
        );
        return;
    }
    let is_date = (desc.starts_with("YYYY-MM-DD") && !desc.starts_with("YYYY-MM-DDTHH"))
        || desc.starts_with("date, YYYY-MM-DD")
        || desc.contains("(YYYY-MM-DD)");
    if is_date {
        prop.insert("format".into(), json!("date"));
    } else if desc.starts_with("weekly, fortnightly, monthly or quarterly") {
        prop.insert(
            "enum".into(),
            json!(["weekly", "fortnightly", "monthly", "quarterly"]),
        );
    } else if desc.starts_with("weekly, fortnightly or monthly") {
        prop.insert("enum".into(), json!(["weekly", "fortnightly", "monthly"]));
    } else if desc.starts_with("nsw, vic, qld, wa, sa, tas, act or nt") {
        prop.insert(
            "enum".into(),
            json!(["nsw", "vic", "qld", "wa", "sa", "tas", "act", "nt"]),
        );
    } else if desc.starts_with("resident or foreign_resident") {
        prop.insert("enum".into(), json!(["resident", "foreign_resident"]));
    }
}

fn type_source<'a>(name: &str, desc: &'a str) -> &'a str {
    if desc.contains("as for balancing_adjustment") && !desc.starts_with("AUD") {
        let base = &crate::adapters::tax::WORKSHEETS["balancing_adjustment"];
        base["required_inputs"][name]
            .as_str()
            .or_else(|| base["optional_inputs"][name].as_str())
            .unwrap()
    } else {
        desc
    }
}

fn is_nullable_description(source: &str) -> bool {
    source.contains(" or null")
        || source.contains(", or null")
        || source.starts_with("null, or ")
        || source.starts_with("null or ")
        || source.starts_with("null when ")
        || source.contains(": null when ")
}

fn infer_property_schema(name: &str, desc: &str) -> Map<String, Value> {
    let source = type_source(name, desc);
    let mut prop = Map::new();
    let mut types: Vec<&str> = if source.starts_with("list")
        || source.starts_with("JSON list")
        || source.contains("optional list of")
    {
        vec!["array"]
    } else if source.contains("give an object with ") {
        vec!["string", "object"]
    } else if source.starts_with("object")
        || source.contains("or an object")
        || (source.starts_with("null, or ") && source.contains('{'))
    {
        vec!["object"]
    } else if source.starts_with("boolean") {
        vec!["boolean"]
    } else if source.starts_with("integer")
        || source.starts_with("JSON integer")
        || source.starts_with("whole number")
    {
        apply_integer_constraints(source, &mut prop);
        vec!["integer"]
    } else {
        apply_string_constraints(source, &mut prop);
        vec!["string"]
    };
    if types != ["array"] && is_nullable_description(source) {
        types.push("null");
    }
    let ty = if types.len() == 1 {
        json!(types[0])
    } else {
        json!(types)
    };
    prop.insert("type".into(), ty);
    prop.insert("description".into(), json!(desc));
    prop
}

fn property_schema(
    kind: &str,
    name: &str,
    desc: &str,
    period_enums: &BTreeMap<String, Vec<Value>>,
    methods: &[Value],
) -> Value {
    if name == "kind" {
        return json!({
            "type": "string",
            "const": kind,
            "description": format!("Worksheet kind identifier ({kind})."),
        });
    }
    if name == "scope_confirmed" {
        return json!({
            "type": "boolean",
            "const": true,
            "description": desc,
        });
    }
    if let Some(values) = period_enums.get(name) {
        let ty = if values[0].is_i64() {
            "integer"
        } else {
            "string"
        };
        return json!({"type": ty, "enum": values, "description": desc});
    }
    if name == "method" && !methods.is_empty() {
        return json!({"type": "string", "enum": methods, "description": desc});
    }
    Value::Object(infer_property_schema(name, desc))
}

fn apply_conditional_requirements(
    kind: &str,
    required: &mut Vec<Value>,
    schema: &mut Map<String, Value>,
) {
    if kind == "contribution_caps" {
        required.retain(|key| key != "unused_concessional_cap");
        schema.insert(
            "oneOf".into(),
            json!([
                {
                    "required": ["unused_concessional_cap"],
                    "not": {
                        "anyOf": [
                            {"required": ["earlier_concessional_contributions"]},
                            {"required": ["defined_benefit_interest"]},
                            {"required": ["proposed_concessional_contribution"]},
                        ]
                    },
                },
                {
                    "required": [
                        "earlier_concessional_contributions",
                        "defined_benefit_interest",
                    ],
                    "not": {"required": ["unused_concessional_cap"]},
                },
            ]),
        );
    } else if kind == "fbt_car_parking" {
        apply_car_parking_requirements(required, schema);
    }
}

fn apply_car_parking_requirements(required: &mut Vec<Value>, schema: &mut Map<String, Value>) {
    required.retain(|key| key != "first_business_day_fee");
    schema.insert(
        "if".into(),
        json!({
            "properties": {"method": {"const": "spaces"}},
            "required": ["method"],
        }),
    );
    schema.insert(
        "then".into(),
        json!({
            "required": [
                "space_groups",
                "employees_at_start",
                "employees_at_end",
                "eligible_spaces_at_start",
                "eligible_spaces_at_end",
                "employee_contribution",
            ],
            "not": {"required": ["first_business_day_fee"]},
        }),
    );
    schema.insert(
        "else".into(),
        json!({
            "required": ["first_business_day_fee"],
            "not": {
                "anyOf": [
                    {"required": ["space_groups"]},
                    {"required": ["employees_at_start"]},
                    {"required": ["employees_at_end"]},
                    {"required": ["eligible_spaces_at_start"]},
                    {"required": ["eligible_spaces_at_end"]},
                ]
            },
        }),
    );
}

pub(super) fn build(kind: &str, uri: &str, entry: &Value) -> Value {
    let period_enums = period_argument_enums(entry);
    let methods = entry["methods"].as_array().unwrap();
    let required_inputs = entry["required_inputs"].as_object().unwrap();
    let mut required: Vec<Value> = required_inputs.keys().map(|k| json!(k)).collect();
    let mut properties = Map::new();
    for (name, desc) in required_inputs {
        properties.insert(
            name.clone(),
            property_schema(kind, name, desc.as_str().unwrap(), &period_enums, methods),
        );
    }
    if let Some(optional_inputs) = entry.get("optional_inputs").and_then(Value::as_object) {
        for (name, desc) in optional_inputs {
            properties.insert(
                name.clone(),
                property_schema(kind, name, desc.as_str().unwrap(), &period_enums, methods),
            );
        }
    }
    let mut schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": uri,
        "title": format!("{kind} worksheet facts"),
        "description": entry["scope"],
        "$comment": format!(
            "Facts schema for calculate_tax_worksheet (kind={kind}, australian-tax-calculators {}). Money format: {} Source checked: {}.",
            australian_tax_calculators::engine::VERSION,
            entry["money_format"].as_str().unwrap(),
            entry["source_checked"].as_str().unwrap(),
        ),
        "type": "object",
        "additionalProperties": false,
        "properties": Value::Object(properties),
        "examples": [entry["example"]["facts"].clone()],
    })
    .as_object()
    .unwrap()
    .clone();
    apply_conditional_requirements(kind, &mut required, &mut schema);
    schema.insert("required".into(), Value::Array(required));
    Value::Object(schema)
}
