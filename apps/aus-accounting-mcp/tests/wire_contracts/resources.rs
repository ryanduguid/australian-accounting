// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

const MISSING_URIS: [&str; 3] = [
    "aus-accounting://unknown",
    "aus-accounting://rates/no-such-rate",
    "aus-accounting://worksheets/no_such_kind/schema",
];

fn modern_meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "wire-resources-test", "version": "1.0.0"},
        "io.modelcontextprotocol/clientCapabilities": {}
    })
}

fn malicious_uris() -> Vec<String> {
    vec![
        format!("aus-accounting://rates/{}", "a".repeat(300)),
        "http://example.com/rates".into(),
        "https://duguid.com.au/mcp".into(),
        "file:///etc/passwd".into(),
        "aus-accounting://evil-authority".into(),
        "aus-accounting://evil.example/rates".into(),
        "aus-accounting://other/foo".into(),
        "aus-accounting://scope/extra".into(),
        "aus-accounting://rates/--".into(),
        "aus-accounting://rates/..".into(),
        "aus-accounting://rates/../scope".into(),
        "aus-accounting://rates/%2e%2e/scope".into(),
        "aus-accounting://rates/concessional-cap-2026-27%00".into(),
        "aus-accounting://rates\\concessional-cap-2026-27".into(),
        "aus-accounting://user@rates/concessional-cap-2026-27".into(),
        "aus-accounting://rates:443/concessional-cap-2026-27".into(),
        "aus-accounting://rates/concessional-cap-2026-27#frag".into(),
        "aus-accounting://rates/concessional-cap-2026-27?as_at=2026-07-01".into(),
        "aus-accounting://rates/concessional-cap-2026-27/extra".into(),
        "aus-accounting://worksheets/gst/schema/extra".into(),
        "aus-accounting://worksheets/gst/other".into(),
    ]
}

fn push_read(exchanges: &mut Vec<Value>, next_id: &mut usize, tag: &str, uri: &str, mime: &str) {
    exchanges.push(json!({
        "request": {"jsonrpc": "2.0", "id": *next_id, "method": "resources/read", "params": {"uri": uri}},
        "assertions": {"/result/contents/0/uri": uri, "/result/contents/0/mimeType": mime},
        "absent": ["/error"],
        "tag": tag
    }));
    *next_id += 1;
}

fn push_legacy_reads(exchanges: &mut Vec<Value>, next_id: &mut usize) {
    let cases = [
        (
            "read-rates-index",
            "aus-accounting://rates",
            "application/json",
        ),
        (
            "read-worksheets-index",
            "aus-accounting://worksheets",
            "application/json",
        ),
        (
            "read-rate-record",
            "aus-accounting://rates/concessional-cap-2026-27",
            "application/json",
        ),
        (
            "read-rate-open-ended",
            "aus-accounting://rates/base-rate-entity-turnover-threshold",
            "application/json",
        ),
        (
            "read-worksheet-gst",
            "aus-accounting://worksheets/gst/schema",
            "application/schema+json",
        ),
        (
            "read-worksheet-fbt",
            "aus-accounting://worksheets/fbt/schema",
            "application/schema+json",
        ),
        (
            "read-worksheet-depreciation",
            "aus-accounting://worksheets/depreciation/schema",
            "application/schema+json",
        ),
        (
            "read-worksheet-cpi-indexation",
            "aus-accounting://worksheets/cpi_indexation/schema",
            "application/schema+json",
        ),
    ];
    for (tag, uri, mime) in cases {
        push_read(exchanges, next_id, tag, uri, mime);
    }
}

fn push_legacy_errors(exchanges: &mut Vec<Value>, next_id: &mut usize) {
    for missing in MISSING_URIS {
        exchanges.push(json!({
            "request": {"jsonrpc": "2.0", "id": *next_id, "method": "resources/read", "params": {"uri": missing}},
            "assertions": {
                "/error/code": -32602,
                "/error/message": format!("Unknown resource: {missing}"),
                "/error/data/uri": missing
            },
            "absent": ["/result"],
            "tag": "missing"
        }));
        *next_id += 1;
    }
    for bad_uri in malicious_uris() {
        exchanges.push(json!({
            "request": {"jsonrpc": "2.0", "id": *next_id, "method": "resources/read", "params": {"uri": bad_uri}},
            "assertions": {"/error/code": -32602},
            "absent": ["/result", "/error/data"],
            "tag": "invalid"
        }));
        *next_id += 1;
    }
}

fn build_legacy_exchanges() -> Vec<Value> {
    let mut exchanges = opening();
    let mut next_id = 2usize;
    for (tag, method) in [
        ("list-resources", "resources/list"),
        ("list-templates", "resources/templates/list"),
    ] {
        exchanges.push(json!({
            "request": {"jsonrpc": "2.0", "id": next_id, "method": method},
            "assertions": {"/jsonrpc": "2.0"},
            "absent": ["/error"],
            "tag": tag
        }));
        next_id += 1;
    }
    push_legacy_reads(&mut exchanges, &mut next_id);
    push_legacy_errors(&mut exchanges, &mut next_id);
    push_read(
        &mut exchanges,
        &mut next_id,
        "recovery",
        "aus-accounting://rates",
        "application/json",
    );
    exchanges
}

fn check_legacy_reply(tag: &str, actual: &Value) {
    match tag {
        "list-resources" => {
            let uris: Vec<&str> = actual["result"]["resources"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r["uri"].as_str().unwrap())
                .collect();
            assert_eq!(uris.len(), 8);
            assert!(uris.contains(&"aus-accounting://rates"));
            assert!(uris.contains(&"aus-accounting://worksheets"));
        }
        "list-templates" => {
            let templates = actual["result"]["resourceTemplates"].as_array().unwrap();
            assert_eq!(templates.len(), 2);
            assert_eq!(templates[0]["uriTemplate"], "aus-accounting://rates/{id}");
            assert_eq!(
                templates[1]["uriTemplate"],
                "aus-accounting://worksheets/{kind}/schema"
            );
            assert_eq!(templates[1]["mimeType"], "application/schema+json");
        }
        "read-rates-index" | "read-worksheets-index" | "read-rate-record" => {
            check_legacy_json_body(tag, actual);
        }
        "read-worksheet-gst" | "read-worksheet-fbt" | "read-worksheet-depreciation" => {
            check_legacy_schema_body(tag, actual);
        }
        _ => {}
    }
}

fn check_legacy_json_body(tag: &str, actual: &Value) {
    let body: Value =
        serde_json::from_str(actual["result"]["contents"][0]["text"].as_str().unwrap()).unwrap();
    if tag == "read-rates-index" {
        assert_eq!(body["bundled_data"], true);
        assert_eq!(body["live_lookup"], false);
        assert_eq!(body["currency"], "NOT_ESTABLISHED");
        assert_eq!(body["count"], 75);
    } else if tag == "read-worksheets-index" {
        assert_eq!(body["engine"], "australian-tax-calculators");
        assert_eq!(body["engine_version"], CALCULATORS);
        assert_eq!(body["count"], 181);
    } else {
        assert_eq!(body["record"]["id"], "concessional-cap-2026-27");
        assert_eq!(body["record"]["value"], 32500);
        assert_eq!(body["record"]["unit"], "AUD");
        assert!(
            body["statement"]
                .as_str()
                .unwrap()
                .contains("point-in-time")
        );
    }
}

fn check_legacy_schema_body(tag: &str, actual: &Value) {
    let text = actual["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(!text.contains("\"$ref\""));
    let schema: Value = serde_json::from_str(text).unwrap();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert_eq!(schema["additionalProperties"], false);
    aus_accounting_mcp::contracts::validate_schema(&schema, &schema["examples"][0]).unwrap();
    if tag == "read-worksheet-depreciation" {
        assert_eq!(
            schema["properties"]["method"]["enum"],
            json!(["prime_cost", "diminishing_value"])
        );
    }
    if tag == "read-worksheet-fbt" {
        assert_eq!(schema["properties"]["year_ended"]["type"], "integer");
    }
    if tag == "read-worksheet-cpi-indexation" {
        assert_eq!(schema["properties"]["base_position"]["type"], "integer");
        let rebase = json!({
            "year": "2026-27",
            "scope_confirmed": true,
            "mode": "rebase",
            "series": ["137.4", "143.0"],
            "base_position": 2,
            "target_base": "100.0"
        });
        aus_accounting_mcp::contracts::validate_schema(&schema, &rebase).unwrap();
    }
}

#[test]
fn rate_and_worksheet_schema_resources_and_templates_work_over_stdio_legacy_2025_11_25() {
    let exchanges = build_legacy_exchanges();
    let mut observed = 0usize;
    let total = session::replay_observed(
        &[json!({"label": "legacy-2025-11-25-resources", "exchanges": exchanges})],
        |exchange, actual| {
            if let Some(tag) = exchange["tag"].as_str() {
                observed += 1;
                check_legacy_reply(tag, actual);
            }
        },
    );
    assert_eq!(observed, 35);
    assert_eq!(total, 36);
}

fn push_modern_reads(exchanges: &mut Vec<Value>, meta: &Value, id: &mut usize) {
    for (uri, mime) in [
        (
            "aus-accounting://rates/div7a-benchmark-rate-2026-27",
            "application/json",
        ),
        (
            "aus-accounting://worksheets/resident_tax/schema",
            "application/schema+json",
        ),
    ] {
        exchanges.push(json!({
            "request": {"jsonrpc": "2.0", "id": *id, "method": "resources/read", "params": {"_meta": meta, "uri": uri}},
            "assertions": {
                "/result/resultType": "complete",
                "/result/_meta/io.modelcontextprotocol~1serverInfo/name": "aus-accounting-mcp",
                "/result/contents/0/uri": uri,
                "/result/contents/0/mimeType": mime
            },
            "absent": ["/error"]
        }));
        *id += 1;
    }
}

fn push_modern_errors(exchanges: &mut Vec<Value>, meta: &Value, id: &mut usize) {
    for missing in MISSING_URIS {
        exchanges.push(json!({
            "request": {"jsonrpc": "2.0", "id": *id, "method": "resources/read", "params": {"_meta": meta, "uri": missing}},
            "assertions": {
                "/error/code": -32602,
                "/error/message": format!("Unknown resource: {missing}"),
                "/error/data/uri": missing
            },
            "absent": ["/result"]
        }));
        *id += 1;
    }
    let oversized = format!("aus-accounting://rates/{}", "x".repeat(300));
    for bad in [
        "http://example.com/rates",
        "aus-accounting://evil-authority",
        "aus-accounting://rates/--",
        "aus-accounting://rates/%2e%2e/scope",
        oversized.as_str(),
    ] {
        exchanges.push(json!({
            "request": {"jsonrpc": "2.0", "id": *id, "method": "resources/read", "params": {"_meta": meta, "uri": bad}},
            "assertions": {"/error/code": -32602},
            "absent": ["/result", "/error/data"]
        }));
        *id += 1;
    }
}

fn build_modern_exchanges() -> Vec<Value> {
    let meta = modern_meta();
    let mut exchanges = vec![
        json!({
            "request": {"jsonrpc": "2.0", "id": 1, "method": "server/discover", "params": {"_meta": meta}},
            "assertions": {"/result/resultType": "complete"},
            "absent": ["/error"]
        }),
        json!({
            "request": {"jsonrpc": "2.0", "id": 2, "method": "resources/list", "params": {"_meta": meta}},
            "assertions": {
                "/result/resultType": "complete",
                "/result/_meta/io.modelcontextprotocol~1serverInfo/name": "aus-accounting-mcp"
            },
            "absent": ["/error"],
            "tag": "modern-list"
        }),
        json!({
            "request": {"jsonrpc": "2.0", "id": 3, "method": "resources/templates/list", "params": {"_meta": meta}},
            "assertions": {
                "/result/resultType": "complete",
                "/result/_meta/io.modelcontextprotocol~1serverInfo/name": "aus-accounting-mcp"
            },
            "absent": ["/error"],
            "tag": "modern-templates"
        }),
    ];
    let mut id = 4usize;
    push_modern_reads(&mut exchanges, &meta, &mut id);
    push_modern_errors(&mut exchanges, &meta, &mut id);
    exchanges
}

#[test]
fn rate_and_worksheet_schema_resources_preserve_2026_07_28_envelope_and_error_codes_over_stdio() {
    let exchanges = build_modern_exchanges();
    let mut checked = 0usize;
    let total = session::replay_observed(
        &[json!({"label": "modern-2026-07-28-resources", "exchanges": exchanges})],
        |exchange, actual| match exchange["tag"].as_str() {
            Some("modern-list") => {
                assert_eq!(actual["result"]["resources"].as_array().unwrap().len(), 8);
                checked += 1;
            }
            Some("modern-templates") => {
                assert_eq!(
                    actual["result"]["resourceTemplates"]
                        .as_array()
                        .unwrap()
                        .len(),
                    2
                );
                checked += 1;
            }
            _ => {}
        },
    );
    assert_eq!(checked, 2);
    assert_eq!(total, 13);
}
