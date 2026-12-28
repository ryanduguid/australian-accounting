// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The reference `npm test` compares the built Worker with, byte for byte:
//! this crate's own replies, computed natively from the engines in `packages/`,
//! to the 53 conformance cases and the served tools' other calls, in both
//! protocol eras. This test fails when `fixtures/reference.json` differs from
//! the replies at this commit; record it again with
//!   RECORD_REFERENCE=1 cargo test --locked --test reference
use aus_accounting_connector::{COMMIT, GIC_UNTIL, Headers, MODERN, SERVE_UNTIL, respond};
use jiff::civil::Date;
use serde_json::{Value, json};
use std::{collections::HashMap, fs};

const LEGACY: &str = "2025-11-25";
const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/reference.json");
const CASES: [&str; 2] = [
    include_str!("../../../apps/aus-accounting-mcp/conformance/cases.json"),
    include_str!("../../../apps/aus-accounting-mcp/conformance/hosted-stateless.json"),
];

struct Sent(HashMap<&'static str, String>);

impl Headers for Sent {
    fn get(&self, name: &str) -> Option<String> {
        self.0.get(name).cloned()
    }
}

/// The calls compared: the conformance cases, the no-argument tool and the data
/// freshness report for each served tool, for all of them and on a date.
fn requests() -> Vec<Value> {
    let cases = CASES.map(|text| serde_json::from_str::<Value>(text).unwrap());
    let mut calls: Vec<Value> = cases
        .iter()
        .flat_map(|group| group["cases"].as_array().unwrap())
        .map(|case| json!({"name":case["id"],"tool":case["tool"],"arguments":case["arguments"]}))
        .collect();
    calls.push(json!({"name":"refuse_div7a","tool":"refuse_div7a","arguments":{}}));
    calls.push(json!({"name":"upcoming_super_deadlines_fortnightly","tool":"upcoming_super_deadlines","arguments":{"as_of_date":"2026-07-01","frequency":"fortnightly","anchor_date":"2026-07-02","count":2}}));
    freshness_calls(&mut calls);
    worksheet_calls(&mut calls);
    calls
}

fn freshness_calls(calls: &mut Vec<Value>) {
    for tool in [
        "calc_payday_super_deadline",
        "get_div7a_benchmark_rate",
        "review_div7a_loan",
        "calculate_tax_worksheet",
        "get_lodgment_due_dates",
        "get_reviewed_rate",
        "validate_abn",
        "validate_acn",
        "list_ato_benchmark_industries",
        "get_ato_benchmarks",
    ] {
        calls.push(
            json!({"name":format!("freshness_{tool}"),"tool":"get_data_freshness",
            "arguments":{"tool":tool}}),
        );
    }
    calls.push(json!({"name":"freshness_all","tool":"get_data_freshness","arguments":{}}));
    for (label, arguments) in [
        (
            "calendar",
            json!({"tool":"upcoming_super_deadlines","response_detail":"full"}),
        ),
        ("worksheet", json!({"kind":"gst","as_at":"2026-06-30"})),
        ("page", json!({"response_detail":"full","offset":4})),
        ("all_as_at", json!({"as_at":"2026-12-27"})),
        ("unknown_tool", json!({"tool":"search_tax_rates"})),
    ] {
        calls.push(
            json!({"name":format!("freshness_{label}"),"tool":"get_data_freshness",
            "arguments": arguments}),
        );
    }
    calls.push(json!({"name":"freshness_as_at","tool":"get_data_freshness",
        "arguments":{"tool":"get_div7a_benchmark_rate","as_at":"2026-11-14"}}));
}

fn worksheet_calls(calls: &mut Vec<Value>) {
    // Each served kind's catalogue example, so the Worker runs every kind; and the
    // entry of a typed kind, an untyped one and an unknown one.
    let worksheets = aus_accounting_mcp_core::adapters::tax::advertised_worksheets().unwrap();
    for (kind, entry) in worksheets.as_object().unwrap() {
        calls.push(
            json!({"name":format!("example_{kind}"),"tool":"calculate_tax_worksheet",
            "arguments":{"facts":entry["example"]["facts"]}}),
        );
    }
    for kind in ["gst", "age_pension", "not_a_kind"] {
        calls.push(
            json!({"name":format!("describe_{kind}"),"tool":"describe_tax_worksheet",
            "arguments":{"kind":kind}}),
        );
    }
}

/// The text of `result` in the reply to one request, sent as a conforming client
/// sends it in `era`, on a day the release still serves. `serverInfo` names the
/// commit as `reference`, so the file does not depend on the build's commit.
fn result(era: &str, id: usize, method: &str, mut params: Value) -> String {
    let mut sent = HashMap::from([("content-type", "application/json".to_owned())]);
    sent.insert("mcp-protocol-version", era.to_owned());
    if era == MODERN {
        params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion":MODERN,
            "io.modelcontextprotocol/clientCapabilities":{}});
        sent.insert("mcp-method", method.to_owned());
        if let Some(name) = params["name"].as_str() {
            sent.insert("mcp-name", name.to_owned());
        }
    }
    let body = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
    let served = Date::strptime("%Y-%m-%d", SERVE_UNTIL.min(GIC_UNTIL))
        .unwrap()
        .yesterday();
    let reply = respond(
        body.to_string().as_bytes(),
        &Sent(sent),
        &served.unwrap().to_string(),
    );
    assert_eq!(reply.status, 200, "{body}");
    let text = reply.body.unwrap();
    assert!(text.len() <= aus_accounting_connector::REPLY_LIMIT);
    if params["name"] == "get_data_freshness" {
        check_freshness(&params, &text);
    }
    let head = format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":");
    let result = text.strip_prefix(&head).and_then(|t| t.strip_suffix('}'));
    let version = format!("\"version\":\"{}+", env!("CARGO_PKG_VERSION"));
    let release = format!("{version}{COMMIT}\"");
    result
        .unwrap()
        .replace(&release, &format!("{version}reference\""))
}

fn check_freshness(params: &Value, text: &str) {
    let limit = if params["arguments"].get("response_detail").is_some()
        || params["arguments"].get("kind").is_some()
    {
        64 * 1024
    } else {
        6 * 1024
    };
    assert!(
        text.len() <= limit,
        "freshness reply uses {} bytes",
        text.len()
    );
    let body: Value = serde_json::from_str(text).unwrap();
    let result = &body["result"];
    if result["isError"] == false {
        let copy = result["content"][0]["text"].as_str().unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(copy).unwrap(),
            result["structuredContent"]
        );
    }
}

fn same_input_rules(full: &Value, listed: &Value, label: &str) {
    let source = full.as_object().unwrap();
    let compact = listed.as_object().unwrap();
    assert_eq!(
        source.len(),
        compact.len() + usize::from(source.contains_key("title"))
    );
    for (key, value) in source {
        match key.as_str() {
            "title" => {
                let title = value.as_str().unwrap().replace(' ', "_");
                assert!(title.eq_ignore_ascii_case(label), "check removed {title}");
                assert!(!compact.contains_key(key));
            }
            "properties" | "$defs" => {
                let fields = value.as_object().unwrap();
                let advertised = compact[key].as_object().unwrap();
                assert_eq!(fields.len(), advertised.len());
                for (name, schema) in fields {
                    same_input_rules(schema, &advertised[name], name);
                }
            }
            _ => assert_eq!(value, &compact[key], "{key}"),
        }
    }
}

fn assert_tool_guidance(name: &str, description: &str) {
    if matches!(
        name,
        "calc_payday_super_deadline"
            | "get_div7a_benchmark_rate"
            | "review_div7a_loan"
            | "calculate_tax_worksheet"
    ) {
        assert!(description.contains("ok: true means only that the review ran"));
        assert!(description.contains("neither compliance nor a known verdict"));
    }
    if matches!(name, "get_div7a_benchmark_rate" | "review_div7a_loan") {
        assert!(description.contains("Human review is required"));
    }
    for phrase in required_phrases(name) {
        assert!(description.contains(phrase), "{name} is missing {phrase}");
    }
}

fn required_phrases(name: &str) -> &'static [&'static str] {
    match name {
        "calc_payday_super_deadline" => &[
            "verdict_qualification",
            "fund kept every receipt",
            "Null calculated shortfalls",
            "full-remittance convention",
            "choice loading",
            "maximum contributions base",
            "post-assessment penalties",
        ],
        "get_div7a_benchmark_rate" => &["0.08 means 8%", "UNKNOWN"],
        "review_div7a_loan" => &["UNKNOWN", "REFUSED", "assessed dividend"],
        "refuse_div7a" => &["ERR_POLICY_DIV7A_SCOPE_REFUSED"],
        "describe_tax_worksheet" => &["required_inputs", "scope_confirmed", "Calculates nothing."],
        "calculate_tax_worksheet" => &["scope_confirmed", "next_offset", "caveats"],
        "get_data_freshness" => &["NOT_ESTABLISHED", "INSIDE_RECORDED_PERIOD"],
        "upcoming_super_deadlines" => &["1..=26", "unresolved"],
        "get_lodgment_due_dates" => &["UNKNOWN", "holidays_complete_until", "not_decided"],
        "get_reviewed_rate" => &["REFUSED", "nearby year", "after_last_read", "source_url"],
        "validate_abn" | "validate_acn" => &["MALFORMED", "not_established", "public or synthetic"],
        "list_ato_benchmark_industries" => &["next_offset", "benchmark_year", "search"],
        "get_ato_benchmarks" => &["other_income", "not_supplied", "established"],
        _ => panic!("no guidance checks for {name}"),
    }
}

#[test]
fn compact_mcp_list_preserves_inputs_and_safety_notes_in_both_protocols() {
    let manifest = aus_accounting_connector::http_api::tools_manifest();
    let full = manifest["tools"].as_array().unwrap();
    for era in [MODERN, LEGACY, "2025-06-18"] {
        let raw = result(era, 1, "tools/list", json!({}));
        assert!(
            raw.len() <= 57 * 1024,
            "{era} list uses {} bytes",
            raw.len()
        );
        let list: Value = serde_json::from_str(&raw).unwrap();
        let advertised = list["tools"].as_array().unwrap();
        assert_eq!(advertised.len(), 14);
        assert_eq!(advertised.len(), full.len());
        let mut original = list.clone();
        original["tools"].as_array_mut().unwrap().truncate(8);
        assert_eq!(original["tools"][7]["name"], "upcoming_super_deadlines");
        assert!(original.to_string().len() <= 38 * 1024);
        for (source, tool) in full.iter().zip(advertised) {
            for key in ["name", "title", "annotations"] {
                assert_eq!(source[key], tool[key], "{key}");
            }
            let name = tool["name"].as_str().unwrap();
            let label = format!("{name}Arguments");
            same_input_rules(&source["inputSchema"], &tool["inputSchema"], &label);
            assert!(source["outputSchema"].is_object());
            assert!(tool.get("outputSchema").is_none());
            let description = tool["description"].as_str().unwrap();
            assert!(description.starts_with(source["description"].as_str().unwrap().trim_end()));
            assert_tool_guidance(name, description);
        }
    }
}

#[test]
fn longest_schedules_fit_including_text_structured_content_and_file_note() {
    let kinds = aus_accounting_mcp_core::adapters::tax::advertised_worksheets().unwrap();
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/long-schedules.json")).unwrap();
    for case in cases {
        let kind = case["kind"].as_str().unwrap();
        let key = case["key"].as_str().unwrap();
        let count = case["count"].as_u64().unwrap();
        let changes = &case["changes"];
        let mut facts = kinds[kind]["example"]["facts"].clone();
        facts
            .as_object_mut()
            .unwrap()
            .extend(changes.as_object().unwrap().clone());
        let mut args = json!({"facts":facts, "file_note":true});
        for offset in [None, Some(count - 12)] {
            if let Some(start) = offset {
                args["response_detail"] = json!("full");
                args["offset"] = json!(start);
            }
            let params = json!({"name":"calculate_tax_worksheet","arguments":args});
            let era = if offset.is_some() { MODERN } else { LEGACY };
            let raw = result(era, 1, "tools/call", params);
            let reply: Value = serde_json::from_str(&raw).unwrap();
            let data = &reply["structuredContent"];
            eprintln!(
                "{kind} {count} rows, offset {offset:?}: {} bytes",
                raw.len()
            );
            assert_eq!(
                data["ok"],
                true,
                "{kind} {count}: {}",
                raw.chars().take(240).collect::<String>()
            );
            assert_eq!(data["row_count"], count, "{kind}");
            assert_eq!(
                data["next_offset"],
                if offset.is_none() {
                    json!(0)
                } else {
                    Value::Null
                }
            );
            assert_eq!(data[key].as_array().map(Vec::len), offset.map(|_| 12));
            assert_eq!(reply["content"][0]["text"], data.to_string());
        }
    }
}

fn recorded() -> String {
    let mut fixture = json!({"source":{
        "replies":"this crate's handler, run natively with the engines the core links at the same commit",
        "record":"RECORD_REFERENCE=1 cargo test --locked --test reference"}});
    for era in [MODERN, LEGACY] {
        let calls: Vec<Value> = requests()
            .into_iter()
            .enumerate()
            .map(|(id, mut call)| {
                let params = json!({"name":call["tool"],"arguments":call["arguments"]});
                call["result"] = json!(result(era, id, "tools/call", params));
                call
            })
            .collect();
        let tools = result(era, calls.len(), "tools/list", json!({}));
        fixture[era] = json!({"tools":tools,"calls":calls});
    }
    serde_json::to_string_pretty(&fixture).unwrap() + "\n"
}

#[test]
fn the_reference_is_this_commits_replies() {
    let rebuilt = recorded();
    if std::env::var_os("RECORD_REFERENCE").is_some() {
        fs::write(FIXTURE, &rebuilt).unwrap();
    }
    let committed = fs::read_to_string(FIXTURE).unwrap();
    assert!(
        committed == rebuilt,
        "tests/fixtures/reference.json is stale: from tools/aus-accounting-connector, run RECORD_REFERENCE=1 cargo test --locked --test reference"
    );
}
