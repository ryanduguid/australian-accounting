// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Upfront fail-closed schema-structure validation (runs independently before instance checks).
use super::compile_pattern;
use super::decimal::JsonDecimal;
use serde_json::{Map, Value};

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

pub(super) fn validate_schema_structure(root: &Value, schema: &Value) -> Result<(), String> {
    validate_node_structure(root, schema, "$")
}

fn validate_node_structure(root: &Value, schema: &Value, path: &str) -> Result<(), String> {
    if schema.is_boolean() {
        return Ok(());
    }
    let obj = schema
        .as_object()
        .ok_or_else(|| format!("{path}: schema must be an object or boolean"))?;
    for key in obj.keys() {
        if !ALLOWED_KEYWORDS.contains(&key.as_str()) {
            return Err(format!("{path}: unsupported schema keyword {key}"));
        }
    }
    if let Some(raw_defs) = obj.get("$defs") {
        let defs = req_object(raw_defs, "$defs", path)?;
        for (name, def) in defs {
            validate_node_structure(root, def, &format!("{path}.$defs.{name}"))?;
        }
    }
    check_core_keywords(root, obj, path)?;
    check_scalar_keywords(obj, path)?;
    check_subschemas(root, obj, path)
}

fn check_core_keywords(root: &Value, obj: &Map<String, Value>, path: &str) -> Result<(), String> {
    if let Some(raw_ref) = obj.get("$ref") {
        let target = req_str(raw_ref, "$ref", path)?;
        let def_name = target
            .strip_prefix("#/$defs/")
            .ok_or_else(|| format!("{path}: unsupported $ref {target}"))?;
        if root
            .get("$defs")
            .and_then(Value::as_object)
            .and_then(|defs| defs.get(def_name))
            .is_none()
        {
            return Err(format!("{path}: missing $defs entry {def_name}"));
        }
    }
    if let Some(ty) = obj.get("type") {
        check_type_keyword(ty, path)?;
    }
    if let Some(raw_enum) = obj.get("enum") {
        req_array(raw_enum, "enum", path)?;
    }
    if let Some(raw_req) = obj.get("required") {
        for item in req_array(raw_req, "required", path)? {
            req_str(item, "required", path)?;
        }
    }
    Ok(())
}

fn check_type_keyword(ty: &Value, path: &str) -> Result<(), String> {
    match ty {
        Value::String(name) => check_type_name(name, path),
        Value::Array(names) => {
            for item in names {
                let name = req_str(item, "type", path)?;
                check_type_name(name, path)?;
            }
            Ok(())
        }
        _ => Err(format!("{path}: type must be string or array")),
    }
}

fn check_type_name(name: &str, path: &str) -> Result<(), String> {
    if !VALID_TYPES.contains(&name) {
        return Err(format!("{path}: unknown schema type {name}"));
    }
    Ok(())
}

fn check_scalar_keywords(obj: &Map<String, Value>, path: &str) -> Result<(), String> {
    for kw in [
        "minLength",
        "maxLength",
        "minItems",
        "maxItems",
        "maxProperties",
    ] {
        if let Some(raw) = obj.get(kw) {
            req_nonneg_int(raw, kw, path)?;
        }
    }
    if let Some(raw) = obj.get("uniqueItems") {
        req_bool(raw, "uniqueItems", path)?;
    }
    if let Some(raw) = obj.get("pattern") {
        let pattern = req_str(raw, "pattern", path)?;
        compile_pattern(pattern)?;
    }
    if let Some(raw) = obj.get("format") {
        let fmt = req_str(raw, "format", path)?;
        if fmt != "date" {
            return Err(format!("{path}: unsupported format {fmt}"));
        }
    }
    for kw in ["minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum"] {
        if let Some(raw) = obj.get(kw) {
            req_decimal(raw, kw, path)?;
        }
    }
    Ok(())
}

fn check_subschemas(root: &Value, obj: &Map<String, Value>, path: &str) -> Result<(), String> {
    for kw in ["anyOf", "allOf", "oneOf"] {
        if let Some(raw) = obj.get(kw) {
            for (i, branch) in req_array(raw, kw, path)?.iter().enumerate() {
                validate_node_structure(root, branch, &format!("{path}.{kw}[{i}]"))?;
            }
        }
    }
    for kw in [
        "not",
        "if",
        "then",
        "else",
        "items",
        "contains",
        "propertyNames",
        "additionalProperties",
    ] {
        if let Some(sub) = obj.get(kw) {
            validate_node_structure(root, sub, &format!("{path}.{kw}"))?;
        }
    }
    if let Some(raw_props) = obj.get("properties") {
        for (key, prop_schema) in req_object(raw_props, "properties", path)? {
            validate_node_structure(root, prop_schema, &format!("{path}.properties.{key}"))?;
        }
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
