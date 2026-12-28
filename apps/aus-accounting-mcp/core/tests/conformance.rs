// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use aus_accounting_mcp_core::{call, contracts};
use serde_json::Value;
use std::collections::BTreeSet;

#[test]
fn current_language_neutral_conformance_cases_execute_through_the_dispatcher() {
    let mut ids = BTreeSet::new();
    for (file, count) in [
        (include_str!("../../conformance/cases.json"), 33),
        (include_str!("../../conformance/hosted-stateless.json"), 20),
    ] {
        let contract: Value = serde_json::from_str(file).unwrap();
        assert_eq!(contract["schema_version"], 2);
        let cases = contract["cases"].as_array().unwrap();
        assert_eq!(cases.len(), count);
        check_cases(cases, &mut ids);
    }
}

fn check_cases(cases: &[Value], ids: &mut BTreeSet<String>) {
    for case in cases {
        assert!(ids.insert(case["id"].as_str().unwrap().to_owned()));
        let name = case["tool"].as_str().unwrap();
        assert!(contracts::tool(name).is_some());
        assert_ne!(
            case.get("expect").is_some(),
            case.get("expect_error_contains").is_some()
        );
        let reply = call(name, &case["arguments"]);
        if let Some(message) = case["expect_error_contains"].as_str() {
            assert_eq!(reply["isError"], true, "{}: {reply}", case["id"]);
            assert!(
                reply["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains(message),
                "{}: {reply}",
                case["id"]
            );
        } else {
            assert_eq!(reply["isError"], false, "{}: {reply}", case["id"]);
            for (pointer, expected) in case["expect"].as_object().unwrap() {
                assert!(pointer.starts_with('/'));
                assert_eq!(
                    reply["structuredContent"].pointer(pointer),
                    Some(expected),
                    "{} {pointer}",
                    case["id"]
                );
            }
        }
    }
}
