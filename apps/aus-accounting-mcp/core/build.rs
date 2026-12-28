// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The released worksheets of the linked engine's catalogue, worked out once at build
//! time, so no request builds all of it: each pinned kind's entry as JSON text, and the
//! fields of it the data freshness report reads.
#[path = "../src/rate_records_build.rs"]
mod rate_records_build;
use serde_json::{Value, json};
use std::{env, fs, path::Path};

const FRESHNESS: [&str; 5] = [
    "source",
    "sources",
    "source_checked",
    "source_passage",
    "supported_periods",
];
const RELEASED: &str = "data/released-worksheets.txt";

// Only the named native contracts ship. Adding a local tool never exposes it.
const STATELESS: [&str; 6] = [
    "get_lodgment_due_dates",
    "get_reviewed_rate",
    "validate_abn",
    "validate_acn",
    "list_ato_benchmark_industries",
    "get_ato_benchmarks",
];

fn native_contracts() {
    let read = |file: &str| -> Value {
        println!("cargo::rerun-if-changed=../data/{file}");
        let text = fs::read_to_string(format!("../data/{file}")).expect("native contract");
        serde_json::from_str(&text).expect("native JSON")
    };
    let catalogue = read("catalogue.v1.json");
    let tools = catalogue["tools"].as_array().expect("native tools");
    let rules = read("effective-inputs.v1.json");
    let mut inputs = serde_json::Map::new();
    let mut selected = Vec::new();
    for name in STATELESS {
        let tool = tools.iter().find(|t| t["name"] == name).expect(name);
        selected.push(tool);
        inputs.insert(name.to_owned(), rules.get(name).expect(name).clone());
    }
    let out = env::var("OUT_DIR").unwrap();
    fs::write(
        Path::new(&out).join("tools.json"),
        json!(selected).to_string(),
    )
    .unwrap();
    fs::write(
        Path::new(&out).join("inputs.json"),
        Value::Object(inputs).to_string(),
    )
    .unwrap();
}

fn main() {
    native_contracts();
    rate_records_build::embed(Path::new("../aus_accounting_mcp/rate_records"));
    println!("cargo::rerun-if-changed={RELEASED}");
    let released = fs::read_to_string(RELEASED).expect("the released worksheet list");
    let released: Vec<&str> = released
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let catalogue = australian_tax_calculators::api::evaluate("worksheet-catalogue", &json!({}))
        .expect("the engine's worksheet catalogue");
    let missing: Vec<_> = released
        .iter()
        .filter(|kind| catalogue.get(**kind).is_none())
        .collect();
    assert!(
        missing.is_empty(),
        "the engine lacks released kinds {missing:?}"
    );
    let mut out = String::from("pub(crate) static WORKSHEETS: &[(&str, &str, &str)] = &[\n");
    for (kind, entry) in catalogue.as_object().expect("a catalogue object") {
        if !released.contains(&kind.as_str()) {
            continue;
        }
        let fields = FRESHNESS
            .iter()
            .filter_map(|&field| Some((field.to_owned(), entry.get(field)?.clone())));
        let freshness = Value::Object(fields.collect());
        out += &format!(
            "    ({kind:?}, {:?}, {:?}),\n",
            entry.to_string(),
            freshness.to_string()
        );
    }
    out += "];\n";
    let path = Path::new(&env::var("OUT_DIR").unwrap()).join("worksheets.rs");
    fs::write(path, out).unwrap();
}
