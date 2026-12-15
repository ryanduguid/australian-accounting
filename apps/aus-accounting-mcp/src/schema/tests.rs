// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;
use serde_json::json;

fn num(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap()
}

#[test]
fn fail_closed_keywords_and_boolean_schemas() {
    assert!(validate_schema(&json!(true), &json!(1)).is_ok());
    assert!(validate_schema(&json!(false), &json!(1)).is_err());
    assert!(validate_schema(&json!(123), &json!(1)).is_err());
    assert!(validate_schema(&json!({"unknownKeyword": true}), &json!({})).is_err());
    assert!(validate_schema(&json!({"$ref": 123}), &json!({})).is_err());
    assert!(validate_schema(&json!({"$ref": "https://example.com/a"}), &json!({})).is_err());
    assert!(validate_schema(&json!({"$ref": "#/$defs/Missing"}), &json!({})).is_err());
    assert!(validate_schema(&json!({"type": 123}), &json!(1)).is_err());
    assert!(validate_schema(&json!({"type": "unknown"}), &json!(1)).is_err());
    assert!(validate_schema(&json!({"type": [123]}), &json!(1)).is_err());
    assert!(validate_schema(&json!({"enum": "not-array"}), &json!(1)).is_err());
    assert!(validate_schema(&json!({"anyOf": "not-array"}), &json!(1)).is_err());
    assert!(validate_schema(&json!({"allOf": "not-array"}), &json!(1)).is_err());
    assert!(validate_schema(&json!({"oneOf": "not-array"}), &json!(1)).is_err());
    assert!(validate_schema(&json!({"format": "uri"}), &json!("https://a")).is_err());
    assert!(validate_schema(&json!({"minLength": -1}), &json!("a")).is_err());
    assert!(validate_schema(&json!({"maxLength": "x"}), &json!("a")).is_err());
    assert!(validate_schema(&json!({"minimum": "x"}), &json!(1)).is_err());
    assert!(validate_schema(&json!({"properties": []}), &json!({})).is_err());
    assert!(validate_schema(&json!({"additionalProperties": 1}), &json!({})).is_err());
    assert!(validate_schema(&json!({"uniqueItems": "yes"}), &json!([])).is_err());
}

#[test]
fn exact_decimal_integers_bounds_and_equality() {
    for raw in [
        "0",
        "-0.0",
        "1.0",
        "1e2",
        "1.5e1",
        "100e-2",
        "18446744073709551616",
    ] {
        assert!(
            validate_schema(&json!({"type": "integer"}), &num(raw)).is_ok(),
            "{raw}"
        );
    }
    for raw in ["1.5", "1e-1", "1.0001"] {
        assert!(
            validate_schema(&json!({"type": "integer"}), &num(raw)).is_err(),
            "{raw}"
        );
    }
    assert!(validate_schema(&json!({"type": "integer"}), &json!("1")).is_err());
    assert!(validate_schema(&json!({"type": "number"}), &num("1.25")).is_ok());
}

#[test]
fn exact_decimal_arbitrary_precision_bounds() {
    assert!(
        validate_schema(
            &json!({"minimum": num("9007199254740993")}),
            &num("9007199254740992")
        )
        .is_err()
    );
    assert!(
        validate_schema(
            &json!({"maximum": num("0.1")}),
            &num("0.10000000000000000001")
        )
        .is_err()
    );
    assert!(validate_schema(&json!({"exclusiveMinimum": num("0.1")}), &num("0.1")).is_err());
    assert!(validate_schema(&json!({"exclusiveMaximum": num("0.1")}), &num("0.1")).is_err());
    assert!(validate_schema(&json!({"exclusiveMinimum": num("-0.1")}), &num("0")).is_ok());
    assert!(validate_schema(&json!({"exclusiveMaximum": num("0.1")}), &num("0")).is_ok());
    assert!(
        validate_schema(
            &json!({"minimum": num("-0.1")}),
            &num("-0.10000000000000000001")
        )
        .is_err()
    );
    assert!(validate_schema(&json!({"minimum": num("0")}), &num("-1")).is_err());
    assert!(validate_schema(&json!({"maximum": num("0")}), &num("1")).is_err());
    assert!(validate_schema(&json!({"minimum": num("1")}), &num("-1")).is_err());
    assert!(validate_schema(&json!({"maximum": num("-1")}), &num("1")).is_err());
    assert!(JsonDecimal::parse("1e9999999999999999999999999999999999999999").is_err());
}

#[test]
fn mathematical_equality_combinators_strings_objects_and_arrays() {
    assert!(validate_schema(&json!({"const": num("1")}), &num("1.0")).is_ok());
    assert!(validate_schema(&json!({"const": num("1")}), &num("1e0")).is_ok());
    assert!(validate_schema(&json!({"const": num("0")}), &num("-0.0")).is_ok());
    assert!(validate_schema(&json!({"const": true}), &json!(false)).is_err());
    assert!(validate_schema(&json!({"enum": [num("1"), "a"]}), &num("1.0")).is_ok());
    assert!(validate_schema(&json!({"enum": ["a", "b"]}), &json!("c")).is_err());
    assert!(validate_schema(&json!({"const": [num("1")]}), &json!([num("1.0")])).is_ok());
    assert!(validate_schema(&json!({"const": {"a": num("0")}}), &json!({"a": num("-0")})).is_ok());
    assert!(validate_schema(&json!({"const": null}), &json!(null)).is_ok());
    assert!(validate_schema(&json!({"type": ["string", "null"]}), &json!(true)).is_err());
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
    assert!(validate_schema(&json!({"oneOf": [{"type": "string"}]}), &json!(1)).is_err());
    assert!(
        validate_schema(
            &json!({"oneOf": [{"type": "integer"}, {"minimum": 0}]}),
            &json!(5)
        )
        .is_err()
    );
    assert!(validate_schema(&json!({"not": {"const": 1}}), &json!(1)).is_err());
    let cond =
        json!({"if": {"type": "integer"}, "then": {"minimum": 10}, "else": {"maxLength": 2}});
    assert!(validate_schema(&cond, &json!(5)).is_err());
    assert!(validate_schema(&cond, &json!("abc")).is_err());
    assert!(validate_schema(&json!({"if": {"type": "integer"}}), &json!("a")).is_ok());
}

#[test]
fn string_object_and_array_constraints() {
    assert!(validate_schema(&json!({"pattern": "[invalid"}), &json!("a")).is_err());
    assert!(validate_schema(&json!({"pattern": "^[0-9]+$"}), &json!("abc")).is_err());
    assert!(validate_schema(&json!({"format": "date"}), &json!("2026-02-30")).is_err());
    assert!(validate_schema(&json!({"format": "date"}), &json!("2026-07-01")).is_ok());
    let strict = json!({
        "type": "object",
        "required": ["a"],
        "properties": {"a": {"type": "string"}},
        "additionalProperties": false,
        "maxProperties": 1,
        "propertyNames": {"pattern": "^[a-z]+$"}
    });
    assert!(validate_schema(&strict, &json!({})).is_err());
    assert!(validate_schema(&strict, &json!({"a": "ok", "b": "x"})).is_err());
    assert!(validate_schema(&strict, &json!({"BAD": "ok"})).is_err());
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
    assert!(
        validate_schema(
            &json!({"uniqueItems": true}),
            &json!([num("1"), num("1.0")])
        )
        .is_err()
    );
    assert!(validate_schema(&json!({"items": {"type": "integer"}}), &json!(["x"])).is_err());
    assert!(validate_schema(&json!({"contains": {"const": "x"}}), &json!(["y"])).is_err());
}

#[test]
fn open_objects_still_validate_names_and_declared_values() {
    let schema = json!({
        "properties": {"required": {"type": "integer"}},
        "required": ["required"],
        "propertyNames": {"pattern": "^[a-z]+$"},
        "additionalProperties": true
    });
    validate_schema(&schema, &json!({"required": 1, "any": {"nested": [null]}})).unwrap();
    for instance in [
        json!({"any": 1}),
        json!({"required": 1, "BAD": 2}),
        json!({"required": "1"}),
    ] {
        assert!(validate_schema(&schema, &instance).is_err(), "{instance}");
    }
}

#[test]
fn positive_keyword_paths_cover_all_branches() {
    assert!(validate_schema(&json!({"type": ["string", "null"]}), &json!("ok")).is_ok());
    assert!(validate_schema(&json!({"const": num("1")}), &json!("1")).is_err());
    assert!(validate_schema(&json!({"oneOf": [{"type": "string"}]}), &json!("ok")).is_ok());
    assert!(validate_schema(&json!({"minLength": 2, "maxLength": 4}), &json!("ok")).is_ok());
    assert!(validate_schema(&json!({"minimum": num("0")}), &num("-0.0")).is_ok());
    assert!(validate_schema(&json!({"maximum": num("5")}), &num("3")).is_ok());
    assert!(
        validate_schema(
            &json!({"minItems": 1, "maxItems": 2, "uniqueItems": true}),
            &json!([1, 2])
        )
        .is_ok()
    );
}

#[test]
fn schema_structure_fails_closed_independently_of_instance() {
    assert!(validate_schema(&json!({"minimum": "invalid"}), &json!("hello")).is_err());
    assert!(
        validate_schema(
            &json!({"anyOf": [{"type": "string"}, {"unknownKeyword": 1}]}),
            &json!("hello")
        )
        .is_err()
    );
    assert!(validate_schema(&json!({"not": {"minLength": "bad"}}), &json!(123)).is_err());
    assert!(
        validate_schema(
            &json!({"$defs": {"bad": {"unknown": 1}}, "type": "string"}),
            &json!("ok")
        )
        .is_err()
    );
    assert!(validate_schema(&json!({"$defs": []}), &json!({})).is_err());
    assert!(validate_schema(&json!({"required": [123]}), &json!({})).is_err());
}
