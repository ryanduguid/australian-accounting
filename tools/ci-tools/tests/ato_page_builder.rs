// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Shipped industry-page data checks for `ato-benchmark-compare`.
//!
//! Replaces `tests/test_ato_page_builder.py`.

mod common;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;
use sha2::Digest;
use sha2::Sha256;

fn data_dir() -> PathBuf {
    common::repo().join("packages/ato-benchmark-compare/data")
}

fn read_json(name: &str) -> Value {
    let path = data_dir().join(name);
    let text =
        fs::read_to_string(&path).unwrap_or_else(|err| panic!("reading {}: {err}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|err| panic!("parsing {}: {err}", path.display()))
}

fn field<'a>(obj: &'a Value, key: &str) -> &'a Value {
    obj.get(key)
        .unwrap_or_else(|| panic!("missing JSON key {key:?}"))
}

fn write_canonical_json(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(num) => out.push_str(&num.to_string()),
        Value::String(text) => write_ascii_escaped(text, out),
        Value::Array(items) => {
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_canonical_json(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            for (idx, key) in keys.into_iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_ascii_escaped(key, out);
                out.push(':');
                write_canonical_json(&map[key], out);
            }
            out.push('}');
        }
    }
}

fn write_ascii_escaped(text: &str, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (' '..='~').contains(&c) => out.push(c),
            c => {
                for unit in c.encode_utf16(&mut [0u16; 2]) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
        }
    }
    out.push('"');
}

fn canonical_digest(text: &str) -> String {
    let value: Value = serde_json::from_str(text).expect("valid JSON");
    let mut canonical = String::new();
    write_canonical_json(&value, &mut canonical);
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(canonical.as_bytes()) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

fn names_set<'a>(value: &'a Value, key: &str) -> BTreeSet<&'a str> {
    field(value, key)
        .as_array()
        .expect("array of entries")
        .iter()
        .map(|entry| field(entry, "name").as_str().expect("entry name string"))
        .collect()
}

#[test]
fn shipped_page_file_matches_shipped_workbook() {
    let pages = read_json("other-benchmarks-2023-24.json");
    let workbook = read_json("benchmarks-2023-24.json");
    assert_eq!(
        field(&pages, "benchmark_year"),
        field(&workbook, "benchmark_year")
    );
    assert_eq!(
        field(field(&pages, "source"), "dataset_sha256"),
        field(field(&workbook, "source"), "sha256")
    );
    let names = names_set(&pages, "business_types");
    let excluded = names_set(&pages, "excluded_pages");
    assert!(names.is_disjoint(&excluded));
    let combined: BTreeSet<&str> = names.union(&excluded).copied().collect();
    let expected = names_set(&workbook, "business_types");
    assert_eq!(combined, expected);
    assert_eq!(
        excluded,
        BTreeSet::from(["Hardware and building supplies retailing"])
    );
}

#[test]
fn shipped_page_file_counts() {
    let pages = read_json("other-benchmarks-2023-24.json");
    let types = field(&pages, "business_types")
        .as_array()
        .expect("business_types array");
    assert_eq!(types.len(), 99);
    let mut ranges = Vec::new();
    for entry in types {
        let bands = field(entry, "turnover_bands")
            .as_array()
            .expect("turnover_bands array");
        for band in bands {
            for (key, value) in band.as_object().expect("band object") {
                if key != "band" && !value.is_null() {
                    ranges.push(value);
                }
            }
        }
    }
    assert_eq!(ranges.len(), 708);
    let equal_bounds = ranges
        .iter()
        .filter(|v| field(v, "min") == field(v, "max"))
        .count();
    assert_eq!(equal_bounds, 35);
}

#[test]
fn builder_digest_is_the_one_the_engine_checks() {
    let mut paths: Vec<PathBuf> = fs::read_dir(data_dir())
        .expect("read ato-benchmark-compare data dir")
        .map(|entry| entry.expect("dir entry").path())
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("other-benchmarks-") && n.ends_with(".json"))
        })
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    for pages_path in paths {
        let name = pages_path
            .file_name()
            .expect("file name")
            .to_str()
            .expect("utf-8 file name");
        let pages = read_json(name);
        let dataset_name = name
            .strip_prefix("other-")
            .expect("other-benchmarks prefix");
        let dataset_text =
            fs::read_to_string(data_dir().join(dataset_name)).expect("read dataset JSON");
        assert_eq!(
            canonical_digest(&dataset_text),
            field(field(&pages, "source"), "dataset_json_sha256")
                .as_str()
                .expect("dataset_json_sha256 string")
        );
    }
}
