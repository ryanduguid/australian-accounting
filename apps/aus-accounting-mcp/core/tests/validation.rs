// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Argument checks against the Python server on `main`, recorded in
//! fixtures/python-refusals.json: the hosted tools' refusals in draft PR 599's
//! native fixtures, then inputs for the checks those do not reach.
use serde_json::Value;

#[test]
fn python_refusals_match_except_for_the_extended_worksheet_periods() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/python-refusals.json")).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 80);
    for case in cases {
        let origin = &case["origin"];
        let name = case["name"].as_str().unwrap();
        let reply = aus_accounting_mcp_core::call(name, &case["arguments"]);
        // The Python fixture refused this period before the hosted schema opened it.
        let facts = &case["arguments"]["facts"];
        if facts["kind"] == "medicare_levy" && facts["year"] == "2026-27" {
            assert_eq!(case["isError"], true);
            assert_eq!(reply["isError"], false, "{origin}: {reply}");
            assert_eq!(
                reply["structuredContent"]["amounts"]["medicare_levy"],
                "1000.00"
            );
            continue;
        }
        assert_eq!(reply["isError"], case["isError"], "{origin}: {reply}");
        let Some(expected) = case["text"].as_str() else {
            continue;
        };
        let text = reply["content"][0]["text"].as_str().unwrap();
        if let Some((head, rest)) = expected.split_once("expected tags: ") {
            // The Python server's union has the 14 typed kinds; this core also serves
            // the released kinds without typed facts, so only the tag list differs.
            let tail = &rest[rest.find(" [type=").unwrap()..];
            let listed = text
                .strip_prefix(&format!("{head}expected tags: "))
                .and_then(|listed| listed.strip_suffix(tail))
                .unwrap_or_else(|| panic!("{origin}: {text}"));
            let mut listed: Vec<&str> = listed.split(", ").collect();
            listed.sort_unstable();
            assert_eq!(listed, tags(), "{origin}");
        } else if expected.contains(" validation error") {
            // These earlier and later years still fail with the expanded year list.
            let expected = expected.replace(
                "Input should be '2025-26' [type=literal_error",
                "Input should be '2025-26' or '2026-27' [type=literal_error",
            );
            assert_eq!(text, expected, "{origin}");
        } else {
            // An input the checks admit reaches the adapter, whose wording is the
            // draft's: compare up to its first sentence.
            let first = expected.split(". ").next().unwrap();
            assert!(text.starts_with(first), "{origin}: {text}");
        }
    }
}

/// The kinds the worksheet facts take, each quoted, in sorted order.
fn tags() -> Vec<String> {
    let tool = aus_accounting_mcp_core::contracts::tool("calculate_tax_worksheet").unwrap();
    let schema = &tool["inputSchema"];
    let typed = schema["properties"]["facts"]["discriminator"]["mapping"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str);
    let other = schema["$defs"]["WorksheetFacts"]["properties"]["kind"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|kind| kind.as_str().unwrap());
    let mut quoted: Vec<String> = typed.chain(other).map(|kind| format!("'{kind}'")).collect();
    quoted.sort_unstable();
    quoted
}
