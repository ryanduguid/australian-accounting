// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `charity-check` against the committed copy of the ACNC register, whose date,
//! counts and digest are read from its header.
use australian_tax_calculators::api;
use serde_json::{Value, json};

const DATA: &str = include_str!("../data/acnc-register.jsonl");

fn header() -> Value {
    serde_json::from_str(DATA.lines().next().unwrap()).unwrap()
}

#[test]
fn the_committed_copy_is_the_one_read_and_attributed() {
    let first = header();
    let date = first["snapshot_date"].as_str().unwrap();
    let modified = first["last_modified"].as_str().unwrap();
    assert!(modified.starts_with(&format!("{date}T")), "{modified}");
    let digest = first["csv_sha256"].as_str().unwrap();
    assert!(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "{digest}"
    );
    let count = |field: &str| first[field].as_u64().unwrap();
    let kept = count("charities");
    // The 2026 copies hold over 65,000; far fewer means a truncated download.
    assert!(kept > 60_000, "{kept}");
    assert_eq!(
        kept + count("abn_withheld_dropped") + count("abn_invalid_dropped"),
        count("rows_read")
    );
    assert_eq!(DATA.lines().count() as u64, kept + 1);
    assert_eq!(
        first["licence_url"],
        "https://creativecommons.org/licenses/by/3.0/au/"
    );
    for line in DATA.lines().skip(1) {
        let row: Value = serde_json::from_str(line).unwrap();
        assert_eq!(row.as_array().unwrap().len(), 4, "{line}");
    }
}

#[test]
fn a_registered_charity_reads_as_on_the_copy() {
    // Australian Red Cross Society, registered from 3 December 2012 on the ACNC
    // register as ABN Lookup showed it on 24 November 2026.
    let out = api::evaluate(
        "charity-check",
        &json!({"abns": ["50 169 561 394"], "as_at": header()["snapshot_date"]}),
    )
    .unwrap();
    let result = &out["charities"][0];
    assert_eq!(result["on_register_snapshot"], true);
    assert_eq!(result["legal_name"], "Australian Red Cross Society");
    assert_eq!(result["registration_date"], "2012-12-03");
    assert_eq!(
        result["subtypes"][0]["subtype"],
        "public benevolent institution"
    );
    for field in ["snapshot_date", "csv_sha256", "charities", "attribution"] {
        assert_eq!(out["data"][field], header()[field], "{field}");
    }
}

#[test]
fn the_committed_copy_still_answers_for_its_own_date_once_old() {
    // 2100 is the last year a check date can fall in, so any copy is old by then.
    let out = api::evaluate(
        "charity-check",
        &json!({"abns": ["50169561394"], "as_at": "2100-12-31"}),
    )
    .unwrap();
    let result = &out["charities"][0];
    assert_eq!(result["on_register_snapshot"], true);
    assert_eq!(result["snapshot_date"], header()["snapshot_date"]);
    assert_eq!(result["current_position"], "not assessed");
    assert_eq!(result["register_url"], "https://www.acnc.gov.au/charity");
}
