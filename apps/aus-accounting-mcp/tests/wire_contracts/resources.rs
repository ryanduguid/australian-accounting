// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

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
        "aus-accounting://evil.example/rates".into(),
        "aus-accounting://other/foo".into(),
        "aus-accounting://scope/extra".into(),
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

#[test]
fn rate_and_worksheet_schema_resources_and_templates_work_over_stdio_legacy_2025_11_25() {
    let mut exchanges = opening();
    let mut next_id = 2usize;

    exchanges.push(json!({
        "request": {"jsonrpc": "2.0", "id": next_id, "method": "resources/list"},
        "assertions": {"/jsonrpc": "2.0"},
        "absent": ["/error"],
        "tag": "list-resources"
    }));
    next_id += 1;

    exchanges.push(json!({
        "request": {"jsonrpc": "2.0", "id": next_id, "method": "resources/templates/list"},
        "assertions": {"/jsonrpc": "2.0"},
        "absent": ["/error"],
        "tag": "list-templates"
    }));
    next_id += 1;

    for (tag, uri, mime) in [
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
    ] {
        exchanges.push(json!({
            "request": {"jsonrpc": "2.0", "id": next_id, "method": "resources/read", "params": {"uri": uri}},
            "assertions": {
                "/result/contents/0/uri": uri,
                "/result/contents/0/mimeType": mime
            },
            "absent": ["/error"],
            "tag": tag
        }));
        next_id += 1;
    }

    for missing in [
        "aus-accounting://unknown",
        "aus-accounting://rates/no-such-rate",
        "aus-accounting://worksheets/no_such_kind/schema",
    ] {
        exchanges.push(json!({
            "request": {"jsonrpc": "2.0", "id": next_id, "method": "resources/read", "params": {"uri": missing}},
            "assertions": {
                "/error/code": -32602,
                "/error/message": format!("Unknown resource: {missing}"),
                "/error/data/uri": missing
            },
            "absent": ["/result"],
            "tag": "missing"
        }));
        next_id += 1;
    }

    for bad_uri in malicious_uris() {
        exchanges.push(json!({
            "request": {"jsonrpc": "2.0", "id": next_id, "method": "resources/read", "params": {"uri": bad_uri}},
            "assertions": {"/error/code": -32602},
            "absent": ["/result", "/error/data"],
            "tag": "invalid"
        }));
        next_id += 1;
    }

    // Confirm the session remains usable after all rejections.
    exchanges.push(json!({
        "request": {"jsonrpc": "2.0", "id": next_id, "method": "resources/read", "params": {"uri": "aus-accounting://rates"}},
        "assertions": {"/result/contents/0/uri": "aus-accounting://rates"},
        "absent": ["/error"],
        "tag": "recovery"
    }));

    let mut observed = 0usize;
    let total = session::replay_observed(
        &[json!({"label": "legacy-2025-11-25-resources", "exchanges": exchanges})],
        |exchange, actual| {
            let Some(tag) = exchange["tag"].as_str() else {
                return;
            };
            observed += 1;
            match tag {
                "list-resources" => {
                    let uris: Vec<&str> = actual["result"]["resources"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|r| r["uri"].as_str().unwrap())
                        .collect();
                    assert_eq!(uris.len(), 8);
                    assert!(uris.contains(&"aus-accounting://scope"));
                    assert!(uris.contains(&"aus-accounting://rates"));
                    assert!(uris.contains(&"aus-accounting://worksheets"));
                }
                "list-templates" => {
                    let templates = actual["result"]["resourceTemplates"].as_array().unwrap();
                    assert_eq!(templates.len(), 2);
                    assert_eq!(templates[0]["uriTemplate"], "aus-accounting://rates/{id}");
                    assert_eq!(templates[0]["mimeType"], "application/json");
                    assert_eq!(
                        templates[1]["uriTemplate"],
                        "aus-accounting://worksheets/{kind}/schema"
                    );
                    assert_eq!(templates[1]["mimeType"], "application/schema+json");
                }
                "read-rates-index" => {
                    let body: Value = serde_json::from_str(
                        actual["result"]["contents"][0]["text"].as_str().unwrap(),
                    )
                    .unwrap();
                    assert_eq!(body["bundled_data"], true);
                    assert_eq!(body["live_lookup"], false);
                    assert_eq!(body["currency"], "NOT_ESTABLISHED");
                    assert_eq!(body["count"], 75);
                    assert_eq!(body["rates"].as_array().unwrap().len(), 75);
                }
                "read-worksheets-index" => {
                    let body: Value = serde_json::from_str(
                        actual["result"]["contents"][0]["text"].as_str().unwrap(),
                    )
                    .unwrap();
                    assert_eq!(body["engine"], "australian-tax-calculators");
                    assert_eq!(body["engine_version"], CALCULATORS);
                    assert_eq!(body["count"], 179);
                    assert_eq!(body["worksheets"].as_array().unwrap().len(), 179);
                }
                "read-rate-record" => {
                    let body: Value = serde_json::from_str(
                        actual["result"]["contents"][0]["text"].as_str().unwrap(),
                    )
                    .unwrap();
                    assert_eq!(body["record"]["id"], "concessional-cap-2026-27");
                    assert_eq!(body["record"]["value"], 32500);
                    assert_eq!(body["record"]["unit"], "AUD");
                    assert_eq!(body["record"]["period"]["income_year"], "2026-27");
                    assert!(
                        body["record"]["source_url"]
                            .as_str()
                            .unwrap()
                            .starts_with("https://")
                    );
                    assert!(
                        body["statement"]
                            .as_str()
                            .unwrap()
                            .contains("point-in-time")
                    );
                }
                "read-worksheet-gst" | "read-worksheet-fbt" | "read-worksheet-depreciation" => {
                    let text = actual["result"]["contents"][0]["text"].as_str().unwrap();
                    assert!(!text.contains("\"$ref\""));
                    let schema: Value = serde_json::from_str(text).unwrap();
                    assert_eq!(
                        schema["$schema"],
                        "https://json-schema.org/draft/2020-12/schema"
                    );
                    assert_eq!(schema["additionalProperties"], false);
                    let example = &schema["examples"][0];
                    aus_accounting_mcp::contracts::validate_schema(&schema, example).unwrap();
                    if tag == "read-worksheet-depreciation" {
                        assert_eq!(
                            schema["properties"]["method"]["enum"],
                            json!(["prime_cost", "diminishing_value"])
                        );
                    }
                    if tag == "read-worksheet-fbt" {
                        assert_eq!(schema["properties"]["year_ended"]["type"], "integer");
                    }
                }
                _ => {}
            }
        },
    );
    assert_eq!(observed, 32);
    assert_eq!(total, 33);
}

#[test]
fn rate_and_worksheet_schema_resources_preserve_2026_07_28_envelope_and_error_codes_over_stdio() {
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
        json!({
            "request": {"jsonrpc": "2.0", "id": 4, "method": "resources/read", "params": {"_meta": meta, "uri": "aus-accounting://rates/div7a-benchmark-rate-2026-27"}},
            "assertions": {
                "/result/resultType": "complete",
                "/result/_meta/io.modelcontextprotocol~1serverInfo/name": "aus-accounting-mcp",
                "/result/contents/0/uri": "aus-accounting://rates/div7a-benchmark-rate-2026-27",
                "/result/contents/0/mimeType": "application/json"
            },
            "absent": ["/error"]
        }),
        json!({
            "request": {"jsonrpc": "2.0", "id": 5, "method": "resources/read", "params": {"_meta": meta, "uri": "aus-accounting://worksheets/resident_tax/schema"}},
            "assertions": {
                "/result/resultType": "complete",
                "/result/_meta/io.modelcontextprotocol~1serverInfo/name": "aus-accounting-mcp",
                "/result/contents/0/uri": "aus-accounting://worksheets/resident_tax/schema",
                "/result/contents/0/mimeType": "application/schema+json"
            },
            "absent": ["/error"]
        }),
    ];

    let mut id = 6usize;
    for missing in [
        "aus-accounting://unknown",
        "aus-accounting://rates/no-such-rate",
        "aus-accounting://worksheets/no_such_kind/schema",
    ] {
        exchanges.push(json!({
            "request": {"jsonrpc": "2.0", "id": id, "method": "resources/read", "params": {"_meta": meta, "uri": missing}},
            "assertions": {
                "/error/code": -32602,
                "/error/message": format!("Unknown resource: {missing}"),
                "/error/data/uri": missing
            },
            "absent": ["/result"]
        }));
        id += 1;
    }

    for bad in [
        "http://example.com/rates",
        "aus-accounting://rates/%2e%2e/scope",
        &format!("aus-accounting://rates/{}", "x".repeat(300)),
    ] {
        exchanges.push(json!({
            "request": {"jsonrpc": "2.0", "id": id, "method": "resources/read", "params": {"_meta": meta, "uri": bad}},
            "assertions": {"/error/code": -32602},
            "absent": ["/result", "/error/data"]
        }));
        id += 1;
    }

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
    assert_eq!(total, 11);
}
