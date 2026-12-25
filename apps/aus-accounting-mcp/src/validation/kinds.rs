// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::{compare_integer, expected, integer, issue, location, validate};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

fn matches_pattern(pattern: &str, text: &str) -> bool {
    let bytes = text.as_bytes();
    match pattern {
        "^[0-9]{4}-[0-9]{2}$" => {
            bytes.len() == 7
                && bytes[4] == b'-'
                && bytes[..4].iter().chain(&bytes[5..]).all(u8::is_ascii_digit)
        }
        "^[0-9]{4}-[0-9]{2}-[0-9]{2}$" => {
            bytes.len() == 10
                && bytes[4] == b'-'
                && bytes[7] == b'-'
                && bytes[..4]
                    .iter()
                    .chain(&bytes[5..7])
                    .chain(&bytes[8..])
                    .all(u8::is_ascii_digit)
        }
        "^[a-z][a-z0-9_]*$" => {
            bytes.first().is_some_and(u8::is_ascii_lowercase)
                && bytes[1..]
                    .iter()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
        }
        _ => {
            static CACHE: LazyLock<Mutex<HashMap<String, regex::Regex>>> =
                LazyLock::new(|| Mutex::new(HashMap::new()));
            if let Some(regex) = CACHE.lock().expect("pattern cache").get(pattern) {
                return regex.is_match(text);
            }
            let regex = regex::Regex::new(pattern).expect("embedded pattern");
            let matched = regex.is_match(text);
            CACHE
                .lock()
                .expect("pattern cache")
                .entry(pattern.to_owned())
                .or_insert(regex);
            matched
        }
    }
}

pub(super) fn apply(
    kind: &str,
    rule: &Value,
    value: &Value,
    path: &str,
    config: &Value,
    errors: &mut Vec<super::Issue>,
) -> Value {
    match kind {
        "model-field" | "default" => validate(&rule["schema"], Some(value), path, config, errors),
        "nullable" if value.is_null() => Value::Null,
        "nullable" => validate(&rule["schema"], Some(value), path, config, errors),
        "model" => model(rule, value, path, errors),
        "model-fields" => model_fields(rule, value, path, config, errors),
        "str" => string(rule, value, path, config, errors),
        "bool" => super::boolean(rule, value, path, config, errors),
        "int" => integer_value(rule, value, path, errors),
        "literal" => literal(rule, value, path, errors),
        "list" => list(rule, value, path, config, errors),
        "dict" => dictionary(rule, value, path, config, errors),
        _ => panic!("unsupported embedded input descriptor {kind}"),
    }
}

fn model(rule: &Value, value: &Value, path: &str, errors: &mut Vec<super::Issue>) -> Value {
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
    errors: &mut Vec<super::Issue>,
) -> Value {
    let object = value.as_object().unwrap();
    let fields = rule["fields"].as_object().unwrap();
    let mut result = Map::new();
    for (name, field) in fields {
        let at = location(path, name);
        if !object.contains_key(name) && field["schema"]["type"] != "default" {
            issue(errors, &at, "missing", "Field required", value);
        } else {
            result.insert(
                name.clone(),
                validate(field, object.get(name), &at, config, errors),
            );
        }
    }
    if config["extra_fields_behavior"] == "allow" {
        // Preserve JSON types. Each worksheet's engine checks the remaining facts.
        for (name, value) in object {
            if !fields.contains_key(name) {
                result.insert(name.clone(), value.clone());
            }
        }
    } else {
        forbid_extra(config, fields, object, path, errors);
    }
    Value::Object(result)
}

fn forbid_extra(
    config: &Value,
    fields: &Map<String, Value>,
    object: &Map<String, Value>,
    path: &str,
    errors: &mut Vec<super::Issue>,
) {
    if config["extra_fields_behavior"] != "forbid" {
        return;
    }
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

fn string(
    rule: &Value,
    value: &Value,
    path: &str,
    config: &Value,
    errors: &mut Vec<super::Issue>,
) -> Value {
    let Some(text) = value.as_str() else {
        issue(
            errors,
            path,
            "string_type",
            "Input should be a valid string",
            value,
        );
        return value.clone();
    };
    let text = if rule["strip_whitespace"]
        .as_bool()
        .unwrap_or(config["str_strip_whitespace"].as_bool().unwrap_or(false))
    {
        text.trim()
    } else {
        text
    };
    reject_string(rule, value, path, text, errors);
    Value::String(text.into())
}

fn reject_string(
    rule: &Value,
    value: &Value,
    path: &str,
    text: &str,
    errors: &mut Vec<super::Issue>,
) {
    let size = text.chars().count() as u64;
    if let Some(min) = rule["min_length"].as_u64()
        && size < min
    {
        issue(
            errors,
            path,
            "string_too_short",
            format!(
                "String should have at least {min} character{}",
                if min == 1 { "" } else { "s" }
            ),
            value,
        );
    } else if let Some(max) = rule["max_length"].as_u64()
        && size > max
    {
        issue(
            errors,
            path,
            "string_too_long",
            format!(
                "String should have at most {max} character{}",
                if max == 1 { "" } else { "s" }
            ),
            value,
        );
    } else if let Some(pattern) = rule["pattern"].as_str()
        && !matches_pattern(pattern, text)
    {
        issue(
            errors,
            path,
            "string_pattern_mismatch",
            format!("String should match pattern '{pattern}'"),
            value,
        );
    }
}

fn integer_value(rule: &Value, value: &Value, path: &str, errors: &mut Vec<super::Issue>) -> Value {
    let Some(number) = integer(value) else {
        issue(
            errors,
            path,
            "int_type",
            "Input should be a valid integer",
            value,
        );
        return value.clone();
    };
    check_integer_bounds(rule, value, path, &number, errors);
    value.clone()
}

fn check_integer_bounds(
    rule: &Value,
    value: &Value,
    path: &str,
    number: &str,
    errors: &mut Vec<super::Issue>,
) {
    for (key, code, label) in [
        ("ge", "greater_than_equal", "greater than or equal to"),
        ("gt", "greater_than", "greater than"),
        ("le", "less_than_equal", "less than or equal to"),
        ("lt", "less_than", "less than"),
    ] {
        if let Some(bound) = integer(&rule[key]) {
            let order = compare_integer(number, &bound);
            let bad = match key {
                "ge" => order.is_lt(),
                "gt" => order.is_le(),
                "le" => order.is_gt(),
                _ => order.is_ge(),
            };
            if bad {
                issue(
                    errors,
                    path,
                    code,
                    format!("Input should be {label} {}", rule[key]),
                    value,
                );
            }
        }
    }
}

fn literal(rule: &Value, value: &Value, path: &str, errors: &mut Vec<super::Issue>) -> Value {
    let values = rule["expected"].as_array().unwrap();
    if !values.contains(value) {
        issue(
            errors,
            path,
            "literal_error",
            format!("Input should be {}", expected(values)),
            value,
        );
    }
    value.clone()
}

fn list(
    rule: &Value,
    value: &Value,
    path: &str,
    config: &Value,
    errors: &mut Vec<super::Issue>,
) -> Value {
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
    if list_too_long(rule, value, path, items, errors) {
        return value.clone();
    }
    let result = Value::Array(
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
    );
    collection_size("List", rule, value, path, items.len(), errors);
    result
}

fn list_too_long(
    rule: &Value,
    value: &Value,
    path: &str,
    items: &[Value],
    errors: &mut Vec<super::Issue>,
) -> bool {
    let Some(bound) = rule["max_length"].as_u64() else {
        return false;
    };
    if items.len() as u64 <= bound {
        return false;
    }
    issue(
        errors,
        path,
        "too_long",
        format!(
            "List should have at most {bound} item{} after validation, not {}",
            if bound == 1 { "" } else { "s" },
            items.len()
        ),
        value,
    );
    true
}

fn collection_size(
    name: &str,
    rule: &Value,
    value: &Value,
    path: &str,
    length: usize,
    errors: &mut Vec<super::Issue>,
) {
    for (key, code, label) in [
        ("min_length", "too_short", "at least"),
        ("max_length", "too_long", "at most"),
    ] {
        if let Some(bound) = rule[key].as_u64()
            && ((key == "min_length" && (length as u64) < bound)
                || (key == "max_length" && (length as u64) > bound))
        {
            issue(
                errors,
                path,
                code,
                format!(
                    "{name} should have {label} {bound} item{} after validation, not {length}",
                    if bound == 1 { "" } else { "s" }
                ),
                value,
            );
        }
    }
}

fn dictionary(
    rule: &Value,
    value: &Value,
    path: &str,
    config: &Value,
    errors: &mut Vec<super::Issue>,
) -> Value {
    let Some(object) = value.as_object() else {
        issue(
            errors,
            path,
            "dict_type",
            "Input should be a valid dictionary",
            value,
        );
        return value.clone();
    };
    let before = errors.len();
    let result = Value::Object(dict_entries(rule, object, path, config, errors));
    if errors.len() == before {
        collection_size("Dictionary", rule, value, path, object.len(), errors);
    }
    result
}

fn dict_entries(
    rule: &Value,
    object: &Map<String, Value>,
    path: &str,
    config: &Value,
    errors: &mut Vec<super::Issue>,
) -> Map<String, Value> {
    object
        .iter()
        .map(|(key, item)| {
            let at = location(path, key);
            if !rule["keys_schema"].is_null() {
                validate(
                    &rule["keys_schema"],
                    Some(&Value::String(key.clone())),
                    &location(&at, "[key]"),
                    config,
                    errors,
                );
            }
            let item = if rule["values_schema"].is_null() {
                item.clone()
            } else {
                validate(&rule["values_schema"], Some(item), &at, config, errors)
            };
            (key.clone(), item)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn pattern_fast_paths_and_regex_cache_match_regex_semantics() {
        for (pattern, ok, bad) in [
            ("^[0-9]{4}-[0-9]{2}$", "2026-07", "2026-07\n"),
            ("^[0-9]{4}-[0-9]{2}-[0-9]{2}$", "2026-07-01", "2026/07/01"),
            ("^[a-z][a-z0-9_]*$", "tax_26", "Tax_26"),
            ("^[A-Z]{2}$", "AU", "au"),
        ] {
            assert!(super::matches_pattern(pattern, ok), "{pattern}: {ok}");
            assert!(
                super::matches_pattern(pattern, ok),
                "{pattern} cached: {ok}"
            );
            assert!(!super::matches_pattern(pattern, bad), "{pattern}: {bad}");
        }
        assert!(!super::matches_pattern("^[a-z][a-z0-9_]*$", ""));
    }
}
