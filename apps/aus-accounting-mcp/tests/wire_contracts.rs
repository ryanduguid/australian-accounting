// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Frozen original JSON-RPC exchanges, replayed through the actual stdio binary.
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

mod engine;

#[path = "wire_contracts/answers.rs"]
mod answers;
#[path = "wire_contracts/checklist.rs"]
mod checklist;
#[path = "wire_contracts/expected.rs"]
mod expected;
#[path = "wire_contracts/resources.rs"]
mod resources;
#[path = "wire_contracts/session.rs"]
mod session;

/// The linked calculators crate, whose version its replies report.
const CALCULATORS: &str = australian_tax_calculators::engine::VERSION;
struct SessionDirectory(PathBuf);
impl SessionDirectory {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "native-mcp-wire-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).expect("new owned session directory");
        Self(path)
    }
}
impl Drop for SessionDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

static SESSIONS: std::sync::LazyLock<Vec<Value>> = std::sync::LazyLock::new(|| {
    serde_json::from_str(include_str!("fixtures/native/wire-sessions.json")).unwrap()
});

fn opening() -> Vec<Value> {
    SESSIONS[0]["exchanges"].as_array().unwrap()[..2].to_vec()
}

fn replay(sessions: &[Value]) -> usize {
    session::replay_observed(sessions, |_, _| {})
}

#[test]
fn original_protocol_sessions_over_stdio() {
    assert_eq!(SESSIONS.len(), 8);
    assert_eq!(replay(&SESSIONS), 84);
}
#[test]
fn original_lifecycle_sessions_over_stdio() {
    let sessions: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/native/lifecycle-sessions.json")).unwrap();
    assert_eq!(sessions.len(), 6);
    assert_eq!(replay(&sessions), 18);
}
#[test]
fn original_lifecycle_boundaries_over_stdio() {
    let sessions: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/native/lifecycle-edges.json")).unwrap();
    assert_eq!(sessions.len(), 7);
    assert_eq!(replay(&sessions), 1044);
}
#[test]
fn original_legacy_openers_over_stdio() {
    let sessions: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/native/legacy-openers.json")).unwrap();
    assert_eq!(sessions.len(), 9);
    assert_eq!(replay(&sessions), 18);
}
/// Recorded from the Python server under pydantic 2.13.5: capabilities that are
/// present but not an object, and a legacy discover whatever its _meta holds.
#[test]
fn original_malformed_envelopes_over_stdio() {
    let sessions: Vec<Value> = serde_json::from_str(include_str!(
        "fixtures/native/lifecycle-malformed-envelopes.json"
    ))
    .unwrap();
    assert_eq!(sessions.len(), 4);
    assert_eq!(replay(&sessions), 35);
}
#[test]
fn original_large_pack_pagination_and_scope_over_stdio() {
    let sessions: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/native/wire-coverage.json")).unwrap();
    assert_eq!(sessions.len(), 4);
    assert_eq!(replay(&sessions), 11);
}

type BoundaryCase = (&'static str, Value, Value, Option<&'static str>);

fn unknown_argument_cases(payday: &Value) -> Vec<BoundaryCase> {
    let mut cases = Vec::new();
    for tool in aus_accounting_mcp::contracts::CATALOGUE["tools"]
        .as_array()
        .unwrap()
    {
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
        let name = tool["name"].as_str().unwrap();
        let mut arguments = match name {
            "get_ato_benchmarks" => {
                json!({"industry":"Bakeries and hot bread shops","turnover":"850000.00","cost_of_sales":"270000.00"})
            }
            "calc_payday_super_deadline" => payday.clone(),
            "get_div7a_benchmark_rate" | "review_div7a_loan" => json!({"year_of_income":"2027-28"}),
            _ => json!({}),
        };
        arguments["misspelled_fact"] = json!("50.00");
        cases.push((
            name,
            arguments,
            json!({"/result/isError":true}),
            Some("misspelled_fact"),
        ));
    }
    assert_eq!(cases.len(), 33);
    cases
}

fn add_evidence_pack_refusals(cases: &mut Vec<BoundaryCase>) {
    let row = json!({"employee_id":"SYN001","qe_day":"2026-08-06","sg_amount":"120.00","remitted":"2026-08-14","received":null,"first_to_fund":false,"out_of_cycle":false,"db_interest":false});
    let mut numeric = row.clone();
    numeric["sg_amount"] = json!(120);
    let mut boolean = row.clone();
    boolean["first_to_fund"] = json!("false");
    let mut path = row.clone();
    path["path"] = json!("../outside.csv");
    for changes in [
        json!({"output_dir":"../outside"}),
        json!({"csv_path":"C:\\outside.csv"}),
        json!({"fixture_id":"../../outside"}),
        json!({"as_at":"01/02/2027"}),
        json!({"contributions":[]}),
        json!({"contributions":vec![row.clone();201]}),
        json!({"contributions":[numeric]}),
        json!({"contributions":[boolean]}),
        json!({"contributions":[path]}),
        json!({"response_detail":"summary"}),
        json!({"response_detail":true}),
    ] {
        let mut arguments = json!({"contributions":[row],"as_at":"2026-08-20"});
        arguments
            .as_object_mut()
            .unwrap()
            .extend(changes.as_object().unwrap().clone());
        cases.push((
            "build_payday_super_evidence_pack",
            arguments,
            json!({"/result/isError":true}),
            None,
        ));
    }
}

#[test]
fn unknown_arguments_and_expected_input_errors_leave_the_session_usable() {
    let mut exchanges = opening();
    let payday = json!({"qe_day":"2027-07-01","sg_amount":"120.00","as_at":"2027-08-01","received":"2027-07-02"});
    let mut cases = unknown_argument_cases(&payday);
    let mut partial = payday.clone();
    partial["matched_amount"] = json!("50.00");
    cases.push((
        "calc_payday_super_deadline",
        partial,
        json!({"/result/isError":false,"/result/structuredContent/result/base_shortfall":"70.00"}),
        None,
    ));
    let mut ambiguous = payday;
    ambiguous["received"] = json!("02/07/2027 00:00");
    cases.push((
        "calc_payday_super_deadline",
        ambiguous,
        json!({"/result/isError":true}),
        None,
    ));
    cases.extend([
        ("get_ato_benchmarks",json!({"industry":"Bakeries and hot bread shops","turnover":"0.00","cost_of_sales":"35000.00"}),json!({"/result/isError":true}),Some("turnover")),
        ("calc_payday_super_deadline",json!({"qe_day":"2026-06-15","sg_amount":"120.00","as_at":"2027-08-01"}),json!({"/result/isError":true}),Some("1 Jul 2026")),
        ("generate_synthetic_sbr_fixture",json!({"form_type":"INVALID"}),json!({"/result/isError":true}),Some("Supported: CTR, BAS")),
        ("refuse_div7a",json!({}),json!({"/result/isError":false,"/result/structuredContent/available":false}),None),
    ]);
    add_evidence_pack_refusals(&mut cases);
    for (index, (name, arguments, assertions, message)) in cases.into_iter().enumerate() {
        let error = assertions["/result/isError"] == true;
        exchanges.push(json!({"request":{"jsonrpc":"2.0","id":index+2,"method":"tools/call","params":{"name":name,"arguments":arguments}},"assertions":assertions,"message_contains":message,"absent":if error {vec!["/result/structuredContent"]} else {vec![]}}));
    }
    assert_eq!(
        replay(&[json!({"label":"original-boundary-errors-and-recovery","exchanges":exchanges})]),
        51
    );
}

#[test]
fn current_evaluation_answers_follow_actual_reference_calls_and_dependent_facts() {
    let xml = roxmltree::Document::parse(include_str!("../evaluation/questions.xml")).unwrap();
    let (questions, exchanges) = answers::requests(&xml);
    let results = answers::results(exchanges);
    for (id, (expected, reference)) in questions {
        let answer = answers::answer(id, &reference, &results[id]);
        assert_eq!(answer, expected, "{id}");
    }
}

#[test]
fn numbers_beyond_u64_keep_their_digits_in_both_channels() {
    let directory = SessionDirectory::new();
    let digits = format!("1{}", "0".repeat(80));
    let input = format!(
        concat!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-11-25","capabilities":{{}},"clientInfo":{{"name":"t","version":"1"}}}}}}"#,
            "\n",
            r#"{{"jsonrpc":"2.0","method":"notifications/initialized","params":{{}}}}"#,
            "\n",
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"list_ato_benchmark_industries","arguments":{{"offset":{}}}}}}}"#,
            "\n"
        ),
        digits
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_aus-accounting-mcp"))
        .current_dir(&directory.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    lines.next().unwrap().unwrap();
    let reply = lines.next().unwrap().unwrap();
    drop(stdin);
    child.wait().unwrap();
    let structured = reply.split(r#""structuredContent":"#).nth(1).unwrap();
    assert!(
        structured.contains(&format!(r#""offset":{digits}"#)),
        "{structured}"
    );
    assert!(
        reply.contains(&format!(r#"\"offset\": {digits}"#)),
        "{reply}"
    );
}

#[test]
fn non_string_prompt_arguments_are_refused_on_the_wire() {
    let directory = SessionDirectory::new();
    let mut child = Command::new(env!("CARGO_BIN_EXE_aus-accounting-mcp"))
        .current_dir(&directory.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    writeln!(
        stdin,
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-11-25","capabilities":{{}},"clientInfo":{{"name":"t","version":"1"}}}}}}"#
    )
    .unwrap();
    lines.next().unwrap().unwrap();
    writeln!(
        stdin,
        r#"{{"jsonrpc":"2.0","method":"notifications/initialized","params":{{}}}}"#
    )
    .unwrap();
    for (id, value) in ["null", "1", "true", "[]"].iter().enumerate() {
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":{},"method":"prompts/get","params":{{"name":"review_div7a_loan_terms","arguments":{{"year_of_income":{value}}}}}}}"#,
            id + 2
        )
        .unwrap();
        let reply: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        assert_eq!(reply["error"]["code"], -32602, "{value}: {reply}");
        assert_eq!(
            reply["error"]["message"], "Invalid request parameters",
            "{value}"
        );
    }
    drop(stdin);
    child.wait().unwrap();
}

#[test]
fn demo_calls_reproduce_complete_proof_over_stdio() {
    let mut exchanges = opening();
    let (_, body) = include_str!("../docs/quick-proof.txt")
        .split_once('\n')
        .unwrap();
    let proof: Value = serde_json::from_str(body).unwrap();
    for (index, call) in proof["calls"].as_array().unwrap().iter().enumerate() {
        let mut result = call["result"].clone();
        if call["tool"] == "review_div7a_loan" {
            result["engine_version"] = serde_json::json!(div7a_loan_review::VERSION);
            result["source"]["rate_table_uris"][0]["uri"] =
                serde_json::json!("data/benchmark_rates.csv");
        }
        let id = index + 2;
        exchanges.push(serde_json::json!({
            "request": {"jsonrpc": "2.0", "id": id, "method": "tools/call",
                "params": {"name": call["tool"], "arguments": call["arguments"]}},
            "expected": {"jsonrpc": "2.0", "id": id, "result": {
                "isError": false, "content": [{"type": "text", "text": result}],
                "structuredContent": result}}
        }));
    }
    assert_eq!(
        replay(&[serde_json::json!({"label": "native-demo", "exchanges": exchanges})]),
        3
    );
}
