// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Independently worked examples for every FBT kind and a separate selection
//! of worksheet boundaries. Refusals check the input contract, not tax outcomes.
use std::collections::{BTreeMap, BTreeSet};

use australian_tax_calculators::api;
use australian_tax_calculators::engine::worksheet_catalogue;
use serde_json::{Map, Value};

const MANIFEST: &str = include_str!("data/independent_cases.json");
const BOUNDARIES: &str = include_str!("data/worksheet_boundaries.json");
const ALLOWED_CASE_KEYS: [&str; 9] = [
    "kind",
    "id",
    "origin",
    "provision",
    "source_url",
    "checked",
    "input",
    "expected_amounts",
    "expected_fields",
];

fn load_manifest() -> Value {
    serde_json::from_str(MANIFEST).expect("independent_cases.json must be valid JSON")
}

fn is_valid_host_label(label: &str) -> bool {
    let bytes = label.as_bytes();
    !bytes.is_empty()
        && bytes[0].is_ascii_alphanumeric()
        && bytes[bytes.len() - 1].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
}

fn is_official_gov_au_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    if url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '\\' | '@'))
    {
        return false;
    }
    let Some((raw_host, after_slash)) = rest.split_once('/') else {
        return false;
    };
    if raw_host.contains([':', '?', '#']) {
        return false;
    }
    let path = after_slash.split(['?', '#']).next().unwrap_or("");
    if path.is_empty() {
        return false;
    }
    let host = raw_host.to_ascii_lowercase();
    let Some(prefix) = host.strip_suffix(".gov.au") else {
        return false;
    };
    !prefix.is_empty()
        && !host.contains("duguid.com.au")
        && !host.contains("github.com")
        && host.split('.').all(is_valid_host_label)
}

fn is_iso_date(date: &str) -> bool {
    let b = date.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !b
        .iter()
        .enumerate()
        .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let year: u32 = date[..4].parse().expect("ASCII digits");
    let month: u32 = date[5..7].parse().expect("ASCII digits");
    let day: u32 = date[8..10].parse().expect("ASCII digits");
    let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (2000..=2100).contains(&year) && (1..=max_day).contains(&day)
}

fn check_expected_object(obj: &Map<String, Value>, field: &str, id: &str) -> bool {
    let Some(value) = obj.get(field) else {
        return false;
    };
    let map = value
        .as_object()
        .unwrap_or_else(|| panic!("{id}: {field} must be an object"));
    assert!(!map.is_empty(), "{id}: {field} must not be empty");
    true
}

fn validate_case_provenance(obj: &serde_json::Map<String, Value>, id: &str) {
    let origin = obj
        .get("origin")
        .and_then(Value::as_str)
        .expect("case.origin must be a string");
    assert!(
        matches!(origin, "act" | "regulator"),
        "{id}: invalid origin '{origin}'"
    );

    let provision = obj
        .get("provision")
        .and_then(Value::as_str)
        .expect("case.provision must be a string");
    assert!(!provision.trim().is_empty(), "{id}: empty provision");

    let url = obj
        .get("source_url")
        .and_then(Value::as_str)
        .expect("case.source_url must be a string");
    assert!(
        is_official_gov_au_url(url),
        "{id}: source_url must be an https .gov.au URL with a path: {url}"
    );

    let checked = obj
        .get("checked")
        .and_then(Value::as_str)
        .expect("case.checked must be a string");
    assert!(is_iso_date(checked), "{id}: invalid checked date {checked}");

    let has_amounts = check_expected_object(obj, "expected_amounts", id);
    let has_fields = check_expected_object(obj, "expected_fields", id);
    assert!(
        has_amounts || has_fields,
        "{id}: must specify expected_amounts or expected_fields"
    );
}

fn validate_case_metadata<'a>(
    case: &'a Value,
    covered: &BTreeSet<&str>,
    seen_ids: &mut BTreeSet<String>,
    seen_inputs: &mut BTreeMap<String, Vec<&'a Value>>,
) -> String {
    let obj = case.as_object().expect("each case must be an object");
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .expect("case.id must be a string");
    assert!(
        !id.trim().is_empty() && id == id.trim(),
        "invalid case id: {id:?}"
    );
    let kind = obj
        .get("kind")
        .and_then(Value::as_str)
        .expect("case.kind must be a string");
    let boundary = !kind.starts_with("fbt");
    for key in obj.keys() {
        assert!(
            ALLOWED_CASE_KEYS.contains(&key.as_str()) || (boundary && key == "working"),
            "{id}: unknown case field '{key}'"
        );
    }
    if boundary {
        assert!(
            case["working"]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty()),
            "{id}: missing working"
        );
    }
    assert!(
        covered.contains(kind),
        "{id}: kind '{kind}' is not in covered_kinds"
    );
    assert!(seen_ids.insert(id.to_owned()), "duplicate case id: {id}");

    let input = obj.get("input").expect("case.input is required");
    assert!(input.is_object(), "{id}: input must be an object");
    let kind_inputs = seen_inputs.entry(kind.to_owned()).or_default();
    assert!(
        !kind_inputs.contains(&input),
        "{id}: duplicate input for kind '{kind}'"
    );
    kind_inputs.push(input);
    validate_case_provenance(obj, id);
    kind.to_owned()
}

fn validate_manifest(manifest: &Value, minimum: usize) -> BTreeSet<&str> {
    assert_eq!(
        manifest["schema_version"], 1,
        "manifest schema_version must be 1"
    );

    let catalogue = worksheet_catalogue();
    let cat_map = catalogue.as_object().expect("catalogue object");

    let covered_arr = manifest["covered_kinds"]
        .as_array()
        .expect("covered_kinds must be an array");
    let mut covered = BTreeSet::new();
    for entry in covered_arr {
        let kind = entry.as_str().expect("covered kind must be a string");
        assert!(cat_map.contains_key(kind), "unknown catalogue kind: {kind}");
        assert!(covered.insert(kind), "duplicate covered kind: {kind}");
    }

    let cases = manifest["cases"]
        .as_array()
        .expect("cases must be an array");
    let mut seen_ids = BTreeSet::new();
    let mut seen_inputs = BTreeMap::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for case in cases {
        let kind = validate_case_metadata(case, &covered, &mut seen_ids, &mut seen_inputs);
        *counts.entry(kind).or_default() += 1;
    }
    for &kind in &covered {
        let count = counts.get(kind).copied().unwrap_or(0);
        assert!(
            count >= minimum,
            "{kind}: expected at least {minimum} independent cases, found {count}"
        );
    }
    covered
}

#[test]
fn manifest_covers_every_fbt_kind_with_official_sources() {
    let catalogue = worksheet_catalogue();
    let fbt_kinds: BTreeSet<&str> = catalogue
        .as_object()
        .expect("catalogue object")
        .keys()
        .map(String::as_str)
        .filter(|k| k.starts_with("fbt"))
        .collect();
    assert_eq!(
        validate_manifest(&load_manifest(), 3),
        fbt_kinds,
        "covered_kinds must match every fbt* kind in worksheet_catalogue()"
    );
}

#[test]
fn every_independent_case_matches_api_evaluate() {
    check_answers(&load_manifest());
}

#[test]
fn worksheet_boundaries_have_workings_and_match_the_api() {
    let manifest: Value = serde_json::from_str(BOUNDARIES).expect("worksheet_boundaries.json");
    let covered = validate_manifest(&manifest, 2);
    assert!(covered.iter().all(|kind| !kind.starts_with("fbt")));
    assert!(covered.len() >= 16);
    let cases = manifest["cases"].as_array().expect("worked examples");
    assert!(cases.len() >= 88);
    check_answers(&manifest);

    let mut ids: BTreeSet<_> = cases.iter().map(|c| c["id"].as_str().unwrap()).collect();
    let refusals = manifest["refusals"].as_array().expect("refusals");
    assert!(refusals.len() >= 15);
    for case in refusals {
        let id = case["id"].as_str().expect("refusal id");
        let kind = case["kind"].as_str().expect("refusal kind");
        assert!(
            !id.trim().is_empty() && ids.insert(id),
            "invalid or duplicate id {id}"
        );
        assert!(covered.contains(kind), "{id}: unknown kind {kind}");
        assert!(
            case["reason"]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty()),
            "{id}: missing reason"
        );
        assert!(case["input"].is_object(), "{id}: expected an input object");
        let error = api::evaluate_coded(&kind.replace('_', "-"), &case["input"]).expect_err(id);
        assert_eq!(
            error.code,
            case["expected_code"].as_str().expect("refusal code"),
            "{id}"
        );
    }
}

fn check_answers(manifest: &Value) {
    let cases = manifest["cases"]
        .as_array()
        .expect("cases must be an array");
    for case in cases {
        let id = case["id"].as_str().expect("case.id");
        let kind = case["kind"].as_str().expect("case.kind");
        let command = kind.replace('_', "-");
        let result = api::evaluate(&command, &case["input"])
            .unwrap_or_else(|err| panic!("{id} ({command}) refused: {err}"));
        assert_eq!(result["calculation"], kind, "{id}: calculation mismatch");

        if let Some(expected) = case.get("expected_amounts").and_then(Value::as_object) {
            for (key, value) in expected {
                assert_eq!(
                    result["amounts"].get(key),
                    Some(value),
                    "{id}: amounts.{key} mismatch"
                );
            }
        }
        if let Some(expected) = case.get("expected_fields").and_then(Value::as_object) {
            for (pointer, value) in expected {
                assert_eq!(
                    result.pointer(pointer),
                    Some(value),
                    "{id}: field {pointer} mismatch"
                );
            }
        }
    }
}
