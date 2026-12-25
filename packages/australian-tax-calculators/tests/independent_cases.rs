// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Independent statutory and regulator worked-example corpus across every
//! `fbt*` worksheet kind (`tests/data/independent_cases.json`).
use std::collections::{BTreeMap, BTreeSet};

use australian_tax_calculators::{api, engine::worksheet_catalogue};
use serde_json::Value;

const MANIFEST: &str = include_str!("data/independent_cases.json");

fn load_manifest() -> Value {
    serde_json::from_str(MANIFEST).expect("independent_cases.json must be valid JSON")
}

fn is_official_gov_au_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    !host.is_empty()
        && !host.contains('@')
        && !host.contains(':')
        && !host.contains("duguid.com.au")
        && !host.contains("github.com")
        && host.ends_with(".gov.au")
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

fn non_empty_object(value: Option<&Value>) -> Option<&serde_json::Map<String, Value>> {
    value.and_then(Value::as_object).filter(|m| !m.is_empty())
}

fn validate_case_metadata(
    case: &Value,
    covered: &BTreeSet<&str>,
    seen_ids: &mut BTreeSet<String>,
) -> String {
    let id = case["id"].as_str().expect("case.id must be a string");
    let kind = case["kind"].as_str().expect("case.kind must be a string");
    assert!(
        covered.contains(kind),
        "{id}: kind '{kind}' is not in covered_kinds"
    );
    assert!(seen_ids.insert(id.to_owned()), "duplicate case id: {id}");

    let origin = case["origin"]
        .as_str()
        .expect("case.origin must be a string");
    assert!(
        matches!(origin, "act" | "regulator"),
        "{id}: invalid origin '{origin}'"
    );

    let provision = case["provision"]
        .as_str()
        .expect("case.provision must be a string");
    assert!(!provision.trim().is_empty(), "{id}: empty provision");

    let url = case["source_url"]
        .as_str()
        .expect("case.source_url must be a string");
    assert!(
        is_official_gov_au_url(url),
        "{id}: source_url must be an https .gov.au URL: {url}"
    );

    let checked = case["checked"]
        .as_str()
        .expect("case.checked must be a string");
    assert!(is_iso_date(checked), "{id}: invalid checked date {checked}");

    let has_amounts = non_empty_object(case.get("expected_amounts")).is_some();
    let has_fields = non_empty_object(case.get("expected_fields")).is_some();
    assert!(
        has_amounts || has_fields,
        "{id}: must specify expected_amounts or expected_fields"
    );
    kind.to_owned()
}

#[test]
fn manifest_covers_every_fbt_kind_with_official_sources() {
    let manifest = load_manifest();
    assert_eq!(manifest["schema_version"], 1);

    let catalogue = worksheet_catalogue();
    let cat_map = catalogue.as_object().expect("catalogue object");
    let fbt_kinds: BTreeSet<&str> = cat_map
        .keys()
        .map(String::as_str)
        .filter(|k| k.starts_with("fbt"))
        .collect();

    let covered_arr = manifest["covered_kinds"]
        .as_array()
        .expect("covered_kinds must be an array");
    let mut covered = BTreeSet::new();
    for entry in covered_arr {
        let kind = entry.as_str().expect("covered kind must be a string");
        assert!(cat_map.contains_key(kind), "unknown catalogue kind: {kind}");
        assert!(covered.insert(kind), "duplicate covered kind: {kind}");
    }
    assert_eq!(
        covered, fbt_kinds,
        "covered_kinds must match every fbt* kind in worksheet_catalogue()"
    );

    let cases = manifest["cases"]
        .as_array()
        .expect("cases must be an array");
    let mut seen_ids = BTreeSet::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for case in cases {
        let kind = validate_case_metadata(case, &covered, &mut seen_ids);
        *counts.entry(kind).or_default() += 1;
    }
    for kind in covered {
        let count = counts.get(kind).copied().unwrap_or(0);
        assert!(
            count >= 3,
            "{kind}: expected at least 3 independent cases, found {count}"
        );
    }
}

#[test]
fn every_independent_case_matches_api_evaluate() {
    let manifest = load_manifest();
    let cases = manifest["cases"]
        .as_array()
        .expect("cases must be an array");
    for case in cases {
        let id = case["id"].as_str().expect("case.id");
        let kind = case["kind"].as_str().expect("case.kind");
        let command = kind.replace('_', "-");
        let result = api::evaluate(&command, &case["input"])
            .unwrap_or_else(|err| panic!("{id} ({command}) refused: {err}"));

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
