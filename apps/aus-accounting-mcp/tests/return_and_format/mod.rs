// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::{AccountingServer, engine};
use serde_json::{Value, json};

#[test]
fn python_0142_return_and_format_replies() {
    let fixture: Value =
        serde_json::from_str(include_str!("../fixtures/native/return-and-format.json")).unwrap();
    let examples = fixture["examples"].as_array().unwrap();
    assert_eq!(examples.len(), 7);
    for case in examples {
        let name = case["name"].as_str().unwrap();
        let reply = AccountingServer.call(name, &case["arguments"]);
        assert_eq!(reply["isError"], false, "{name} {reply}");
        assert_eq!(reply["structuredContent"], case["expected"], "{name}");
        let text: Value =
            serde_json::from_str(reply["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text, case["expected"], "{name}");
    }
    let refusals = fixture["refusals"].as_array().unwrap();
    assert_eq!(refusals.len(), 3);
    for case in refusals {
        let request = &case["request"];
        let name = request["name"].as_str().unwrap();
        let reply = AccountingServer.call(name, &request["arguments"]);
        // The internal handler also marks completed calls before wire encoding.
        let mut expected = case["result"].clone();
        expected["resultType"] = json!("complete");
        assert_eq!(reply, expected, "{name}");
    }
}

#[test]
fn return_label_freshness_uses_the_recorded_period_and_sources() {
    for (day, status) in [
        ("2025-06-30", "OUTSIDE_RECORDED_PERIOD"),
        ("2025-07-01", "INSIDE_RECORDED_PERIOD"),
        ("2026-06-30", "INSIDE_RECORDED_PERIOD"),
        ("2026-07-01", "OUTSIDE_RECORDED_PERIOD"),
    ] {
        let reply = AccountingServer.call(
            "get_data_freshness",
            &json!({"tool":"itr_label","as_at":day}),
        );
        let mut row = engine::label_dataset();
        row["as_at_status"] = json!(status);
        assert_eq!(
            reply["structuredContent"]["datasets"],
            json!([row]),
            "{reply}"
        );
    }
    // A date applied to one reply must not change the bundled records.
    let plain = AccountingServer.call("get_data_freshness", &json!({"tool":"itr_label"}));
    assert_eq!(
        plain["structuredContent"]["datasets"],
        json!([engine::label_dataset()])
    );
}

#[test]
fn format_checks_retain_only_permitted_separators() {
    let check = |name: &str, args: Value, expected: Option<&str>| {
        let reply = AccountingServer.call(name, &args);
        assert_eq!(reply["isError"], false, "{reply}");
        let fields = &reply["structuredContent"];
        assert_eq!(fields.get("formatted"), Some(&json!(expected)), "{args}");
        let status = if expected.is_some() {
            "FORMAT_VALID"
        } else {
            "MALFORMED"
        };
        assert_eq!(fields["result"], status, "{args}");
    };
    for (bsb, expected) in [
        ("000000", Some("000-000")),
        ("０00000", None),
        ("00-0000", None),
        ("000\t000", None),
    ] {
        check("validate_bsb_format", json!({"bsb":bsb}), expected);
    }
    for (number, expected) in [
        (" A0 0-z ", Some("A0 0-z")),
        ("ABC-DEF-G", Some("ABC-DEF-G")),
        ("ABC-DEF-GH", Some("ABCDEFGH")),
        ("ABCDEFGHIJ", None),
        (" 0- 00 ", None),
        ("Ａ", None),
    ] {
        check(
            "validate_account_number_format",
            json!({"account_number":number}),
            expected,
        );
    }
}

#[test]
fn return_label_rejects_invalid_fields_before_lookup() {
    for args in [
        json!({"year":"2025", "channel":"paper", "item":"employee_union_fees"}),
        json!({"year":"2025-26", "channel":"paper", "item":"invalid item"}),
        json!({"year":"2025-26", "channel":"paper", "item":"employee_union_fees", "amount":1}),
    ] {
        let reply = AccountingServer.call("itr_label", &args);
        assert_eq!(reply["isError"], true, "{reply}");
        assert!(reply.get("structuredContent").is_none());
    }
}
