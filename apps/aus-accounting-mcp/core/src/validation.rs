// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The original Pydantic core descriptors preserve effective input behaviour.
//! They contain no executable Python and no statutory calculation.
mod scalars;

use div7a_loan_review::raw::Raw;
use serde_json::{Map, Value};
use std::sync::LazyLock;

static RULES: LazyLock<Value> = LazyLock::new(|| {
    let mut rules: Value =
        serde_json::from_str(include_str!("../data/effective-inputs.v1.json")).unwrap();
    let inputs: Map<String, Value> =
        serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/inputs.json"))).unwrap();
    rules.as_object_mut().unwrap().extend(inputs);
    // The local server's TaxFacts for each kind without typed facts: a strict
    // confirmation and kind, and the kind's other inputs as given.
    let other = serde_json::json!({"type":"model","name":"WorksheetFacts","schema":{
        "type":"model-fields","fields":{
            "scope_confirmed":{"type":"model-field","schema":{"type":"bool"}},
            "kind":{"type":"model-field","schema":{"type":"str","max_length":80}}}},
        "config":{"title":"WorksheetFacts","extra_fields_behavior":"allow","strict":true}});
    let facts = &mut rules["calculate_tax_worksheet"]["schema"]["fields"]["facts"];
    let choices = facts["schema"]["choices"].as_object_mut().unwrap();
    let schema = &crate::contracts::tool("calculate_tax_worksheet").unwrap()["inputSchema"];
    for kind in crate::adapters::tax::other_kinds(schema) {
        choices.insert(kind.to_owned(), other.clone());
    }
    rules
});

struct Issue {
    path: String,
    code: &'static str,
    message: String,
    input: Value,
}
fn issue(
    errors: &mut Vec<Issue>,
    path: &str,
    code: &'static str,
    message: impl Into<String>,
    input: &Value,
) {
    errors.push(Issue {
        path: path.into(),
        code,
        message: message.into(),
        input: input.clone(),
    });
}
fn location(path: &str, key: &str) -> String {
    let key = if key.contains('.') {
        format!("`{key}`")
    } else {
        key.to_owned()
    };
    if path.is_empty() {
        key
    } else {
        format!("{path}.{key}")
    }
}
fn python(value: &Value) -> String {
    Raw::from_value(value).py_repr()
}
fn displayed(value: &Value) -> String {
    let repr = python(value);
    let chars: Vec<_> = repr.chars().collect();
    if chars.len() > 50 {
        format!(
            "{}...{}",
            chars[..25].iter().collect::<String>(),
            chars[chars.len() - 24..].iter().collect::<String>()
        )
    } else {
        repr
    }
}

fn validate(
    rule: &Value,
    value: Option<&Value>,
    path: &str,
    config: &Value,
    errors: &mut Vec<Issue>,
) -> Value {
    let kind = rule["type"].as_str().unwrap();
    if kind == "model-field" {
        return validate(&rule["schema"], value, path, config, errors);
    }
    if kind == "default" && value.is_none() {
        return rule["default"].clone();
    }
    let value = value.expect("missing fields are handled at their model boundary");
    match kind {
        "model-field" | "default" => validate(&rule["schema"], Some(value), path, config, errors),
        "nullable" if value.is_null() => Value::Null,
        "nullable" => validate(&rule["schema"], Some(value), path, config, errors),
        "model" => model(rule, value, path, errors),
        "model-fields" => model_fields(rule, value, path, config, errors),
        "str" => scalars::string(rule, value, path, config, errors),
        // A field's own strict setting overrides its model's.
        "bool" => scalars::boolean(rule, value, path, config, errors),
        "int" => scalars::int(rule, value, path, errors),
        "literal" => scalars::literal(rule, value, path, errors),
        "list" => list(rule, value, path, config, errors),
        "tagged-union" => tagged_union(rule, value, path, config, errors),
        _ => panic!("unsupported embedded input descriptor {kind}"),
    }
}

fn list(rule: &Value, value: &Value, path: &str, config: &Value, errors: &mut Vec<Issue>) -> Value {
    let Some(items) = value.as_array() else {
        issue(
            errors,
            path,
            "list_type",
            "Input should be a valid list",
            value,
        );
        return value.clone();
    };
    // Enforce the holiday limit before reporting errors for individual items.
    if let Some(limit) = rule["max_length"].as_u64()
        && items.len() as u64 > limit
    {
        issue(
            errors,
            path,
            "too_long",
            format!(
                "List should have at most {limit} items after validation, not {}",
                items.len()
            ),
            value,
        );
        return value.clone();
    }
    Value::Array(
        items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                validate(
                    &rule["items_schema"],
                    Some(item),
                    &location(path, &i.to_string()),
                    config,
                    errors,
                )
            })
            .collect(),
    )
}

fn model(rule: &Value, value: &Value, path: &str, errors: &mut Vec<Issue>) -> Value {
    if !value.is_object() {
        issue(
            errors,
            path,
            "model_type",
            format!(
                "Input should be a valid dictionary or instance of {}",
                rule["name"].as_str().unwrap()
            ),
            value,
        );
        return value.clone();
    }
    validate(&rule["schema"], Some(value), path, &rule["config"], errors)
}

fn model_fields(
    rule: &Value,
    value: &Value,
    path: &str,
    config: &Value,
    errors: &mut Vec<Issue>,
) -> Value {
    let object = value.as_object().unwrap();
    let fields = rule["fields"].as_object().unwrap();
    let mut result = Map::new();
    for (name, field) in fields {
        let at = location(path, name);
        if !object.contains_key(name) && field["required"] == false {
            // Left out of the arguments, so the engine sees no input.
        } else if !object.contains_key(name) && field["schema"]["type"] != "default" {
            issue(errors, &at, "missing", "Field required", value);
        } else {
            result.insert(
                name.clone(),
                validate(field, object.get(name), &at, config, errors),
            );
        }
    }
    if config["extra_fields_behavior"] == "allow" {
        for (name, item) in object {
            if !fields.contains_key(name) {
                result.insert(name.clone(), item.clone());
            }
        }
    }
    if config["extra_fields_behavior"] == "forbid" {
        for (name, item) in object {
            if !fields.contains_key(name) {
                issue(
                    errors,
                    &location(path, name),
                    "extra_forbidden",
                    "Extra inputs are not permitted",
                    item,
                );
            }
        }
    }
    Value::Object(result)
}

fn tagged_union(
    rule: &Value,
    value: &Value,
    path: &str,
    config: &Value,
    errors: &mut Vec<Issue>,
) -> Value {
    if !value.is_object() {
        issue(
            errors,
            path,
            "model_attributes_type",
            "Input should be a valid dictionary or object to extract fields from",
            value,
        );
        return value.clone();
    }
    let key = rule["discriminator"].as_str().unwrap();
    let choices = rule["choices"].as_object().unwrap();
    let Some(tag) = value.get(key) else {
        let message = format!("Unable to extract tag using discriminator '{key}'");
        issue(errors, path, "union_tag_not_found", message, value);
        return value.clone();
    };
    if let Some(choice) = tag.as_str().and_then(|s| choices.get(s)) {
        let at = location(path, tag.as_str().unwrap());
        return validate(choice, Some(value), &at, config, errors);
    }
    let tags = choices
        .keys()
        .map(|s| format!("'{s}'"))
        .collect::<Vec<_>>()
        .join(", ");
    let message = format!(
        "Input tag '{}' found using '{key}' does not match any of the expected tags: {tags}",
        Raw::from_value(tag).py_str()
    );
    issue(errors, path, "union_tag_invalid", message, value);
    value.clone()
}

pub fn arguments(name: &str, input: &Value) -> Result<Value, String> {
    if name == "upcoming_super_deadlines" {
        return Ok(input.clone());
    }
    let rule = &RULES[name];
    let mut errors = vec![];
    let result = validate(rule, Some(input), "", &Value::Null, &mut errors);
    if errors.is_empty() {
        return Ok(result);
    }
    let mut message = format!(
        "{} validation error{} for {}",
        errors.len(),
        if errors.len() == 1 { "" } else { "s" },
        rule["name"].as_str().unwrap()
    );
    for error in errors {
        message += &format!(
            "\n{}\n  {} [type={}, input_value={}, input_type={}]\n    For further information visit https://errors.pydantic.dev/2.13/v/{}",
            error.path,
            error.message,
            error.code,
            displayed(&error.input),
            Raw::from_value(&error.input).type_name(),
            error.code
        );
    }
    Err(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(rule: &Value, value: Option<&Value>) -> (Value, Vec<Issue>) {
        let mut errors = vec![];
        let out = validate(rule, value, "p", &Value::Null, &mut errors);
        (out, errors)
    }

    #[test]
    fn model_and_default_descriptors_cover_non_object_and_dotted_keys() {
        let model_rule = json!({
            "type": "model", "name": "Demo", "config": {},
            "schema": {"type": "model-fields", "fields": {"a.b": {"type": "model-field", "schema": {"type": "str"}}}}
        });
        assert_eq!(run(&model_rule, Some(&json!(1))).1[0].code, "model_type");
        assert_eq!(run(&model_rule, Some(&json!({}))).1[0].path, "p.`a.b`");
        let def = json!({"type": "default", "default": "x", "schema": {"type": "str"}});
        assert_eq!(run(&def, None).0, json!("x"));
    }

    #[test]
    #[should_panic(expected = "unsupported embedded input descriptor")]
    fn unsupported_descriptor_type_panics() {
        run(&json!({"type": "tuple"}), Some(&json!(1)));
    }
}
