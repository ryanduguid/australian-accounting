// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Bundled MCP rate records and Payday Super GIC table equality checks.
//!
//! Replaces `tests/test_rate_records_copy.py`.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::Value;

const HOW: &str = concat!(
    "Copy packages/au-tax-rates-data/data/*.json over ",
    "apps/aus-accounting-mcp/aus_accounting_mcp/rate_records/, ",
    "removing any file it no longer holds.",
);
const PAYDAY_GIC_HOW: &str = concat!(
    "Copy packages/payday-super-checker/data/gic_rates.json over ",
    "apps/aus-accounting-mcp/aus_accounting_mcp/payday_gic_rates.json.",
);

fn load_records(folder: &Path) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(folder).expect("read rate records folder") {
        let path = entry.expect("rate record dir entry").path();
        let name = path
            .file_name()
            .expect("rate record file name")
            .to_string_lossy()
            .into_owned();
        let text = fs::read_to_string(&path).expect("read rate record JSON");
        let value: Value = serde_json::from_str(&text).expect("parse rate record JSON");
        out.insert(name, value);
    }
    out
}

#[test]
fn bundled_records_equal_the_reviewed_dataset() {
    let root = common::repo();
    let dataset = load_records(&root.join("packages/au-tax-rates-data/data"));
    let copy = load_records(&root.join("apps/aus-accounting-mcp/aus_accounting_mcp/rate_records"));
    let dataset_keys: Vec<&String> = dataset.keys().collect();
    let copy_keys: Vec<&String> = copy.keys().collect();
    assert_eq!(copy_keys, dataset_keys, "{HOW}");
    for (name, record) in &dataset {
        assert_eq!(&copy[name], record, "{name} differs. {HOW}");
    }
}

#[test]
fn bundled_payday_gic_table_equals_the_engine_table() {
    let canonical = common::read("packages/payday-super-checker/data/gic_rates.json");
    let copied = common::read("apps/aus-accounting-mcp/aus_accounting_mcp/payday_gic_rates.json");
    let canonical_json: Value = serde_json::from_str(&canonical).expect("parse canonical GIC JSON");
    let copied_json: Value = serde_json::from_str(&copied).expect("parse bundled GIC JSON");
    assert_eq!(copied_json, canonical_json, "{PAYDAY_GIC_HOW}");
    assert_eq!(copied, canonical, "{PAYDAY_GIC_HOW}");
}
