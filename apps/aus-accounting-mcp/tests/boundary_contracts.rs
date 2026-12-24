// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Negative schema and CLI contracts from the original application's tests.
use aus_accounting_mcp::{contracts, handler::AccountingServer};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

fn loan() -> Value {
    json!({"year_of_income":"2026-27","year_loan_made":"2025-26","written_agreement":true,
        "terms_in_place_before_lodgment_day":true,"maximum_term_years":"7",
        "secured_by_registered_mortgage_over_real_property":false,
        "interest_rate_for_years_after_year_loan_made":"0.0837",
        "amalgamated_loan_unpaid_at_end_of_previous_year":"100000.00",
        "remaining_term_years":"1","payments_applied_during_the_year":"108770.00",
        "loan_id":"synthetic-schema-loan"})
}
fn payday() -> Value {
    json!({"qe_day":"2027-07-01","sg_amount":"120.00","as_at":"2027-08-01"})
}
fn payload(name: &str, arguments: &Value) -> Value {
    let response = AccountingServer.call(name, arguments);
    assert_eq!(response["isError"], false, "{name}: {response}");
    response["structuredContent"].clone()
}
fn rejects(name: &str, arguments: &Value, pointer: &str, replacement: Option<Value>) {
    let mut result = payload(name, arguments);
    if let Some(replacement) = replacement {
        *result
            .pointer_mut(pointer)
            .expect("original declared output field") = replacement;
    } else {
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        assert!(
            result
                .pointer_mut(parent)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key)
                .is_some()
        );
    }
    assert!(
        contracts::validate_output(name, &result).is_err(),
        "accepted misleading {name} {pointer}: {result}"
    );
}
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn declared_outputs_reject_misleading_money_dates_and_safety_markers() {
    rejects(
        "get_div7a_benchmark_rate",
        &json!({"year_of_income":"2027-28"}),
        "/benchmark_rate",
        Some(json!(0)),
    );
    rejects(
        "review_div7a_loan",
        &loan(),
        "/minimum_yearly_repayment/myr_required",
        Some(json!(108770)),
    );
    rejects(
        "calc_payday_super_deadline",
        &payday(),
        "/result/sg_amount",
        Some(json!(120)),
    );
    rejects(
        "generate_synthetic_sbr_fixture",
        &json!({"form_type":"BAS"}),
        "/synthetic",
        Some(json!(false)),
    );
    rejects("refuse_div7a", &json!({}), "/ok", Some(json!(true)));
    for amount in ["abc", "NaN"] {
        rejects(
            "calc_payday_super_deadline",
            &payday(),
            "/result/sg_amount",
            Some(json!(amount)),
        );
    }
    for date in ["not-a-date", "2027-13-01", "2027-02-30"] {
        rejects(
            "calc_payday_super_deadline",
            &payday(),
            "/as_at",
            Some(json!(date)),
        );
    }
    rejects(
        "calc_payday_super_deadline",
        &payday(),
        "/result/received",
        Some(json!("not-a-date")),
    );
    rejects(
        "get_div7a_benchmark_rate",
        &json!({"year_of_income":"2025-26"}),
        "/year_of_income",
        Some(json!("2027")),
    );
    for detail in ["summary", "full"] {
        rejects(
            "review_div7a_loan",
            &json!({"year_of_income":"2025-26","response_detail":detail}),
            "/gate/benchmark_year_used",
            Some(json!("not-a-year")),
        );
    }
}
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn published_schemas_require_the_returned_contribution_and_registration_limits() {
    let base = json!({"employee_id":"SYN001","qe_day":"2026-08-06","sg_amount":"800.00","as_at":"2026-09-30"});
    let with = |facts: Value| {
        let mut arguments = base.clone();
        arguments
            .as_object_mut()
            .unwrap()
            .extend(facts.as_object().unwrap().clone());
        arguments
    };
    let on_time = with(json!({"received":"2026-08-10","matched_amount":"800.00"}));
    let candidate = with(json!({"received":"2026-08-10"}));
    let single = "calc_payday_super_deadline";
    assert_eq!(
        payload(single, &candidate)["result"]["horizon_verdicts"],
        json!(["UNPAID", "ON_TIME"])
    );
    for arguments in [&on_time, &candidate] {
        rejects(single, arguments, "/result/verdict_qualification", None);
    }
    rejects(
        single,
        &on_time,
        "/result/verdict_qualification/returned_contributions_assessed",
        Some(json!(true)),
    );
    let row = |facts: Value| {
        let mut row = with(facts);
        row.as_object_mut().unwrap().remove("as_at");
        row.as_object_mut().unwrap().extend(
            json!({"first_to_fund":false,"out_of_cycle":false,"db_interest":false})
                .as_object()
                .unwrap()
                .clone(),
        );
        row
    };
    let rows = json!({"contributions":[row(json!({"received":"2026-08-10","matched_amount":"800.00"}))],"as_at":"2026-09-30"});
    rejects(
        "review_payday_super_contributions",
        &rows,
        "/results/0/verdict_qualification",
        None,
    );
    let pack = "build_payday_super_evidence_pack";
    assert_eq!(payload(pack, &rows)["review_exit_code"], 0);
    rejects(pack, &rows, "/verdict_qualification", None);
    // An UNKNOWN row with no ON_TIME candidate needs no qualification.
    let unknown = json!({"employee_id":"SYN001","qe_day":"2031-07-01","sg_amount":"800.00","received":"2031-07-02","matched_amount":"400.00","as_at":"2032-01-01"});
    let result = payload(single, &unknown);
    assert_eq!(result["result"]["verdict"], "UNKNOWN");
    assert!(result["result"].get("verdict_qualification").is_none());
    for (name, argument, value) in [
        ("validate_abn", "abn", "51 824 753 556"),
        ("validate_acn", "acn", "004 085 616"),
    ] {
        let arguments = json!({argument: value});
        assert_eq!(payload(name, &arguments)["result"], "CHECK_DIGIT_VALID");
        for marker in [
            "/abr_registration_established",
            "/gst_registration_established",
        ] {
            rejects(name, &arguments, marker, Some(json!(true)));
        }
        rejects(name, &arguments, "/result", Some(json!("REGISTERED")));
    }
}
#[test]
fn a_remaining_term_over_its_limit_refuses_in_both_response_formats() {
    // The ordinary limit, the agreed term and the years left are different bounds.
    for (made, term, remaining, code) in [
        (
            "2025-26",
            "7",
            "8",
            "REFUSED_REMAINING_TERM_ABOVE_MAXIMUM_TERM",
        ),
        (
            "2025-26",
            "5",
            "6",
            "REFUSED_REMAINING_TERM_ABOVE_LOAN_TERM",
        ),
        (
            "2024-25",
            "7",
            "6.5",
            "REFUSED_REMAINING_TERM_ABOVE_TERM_LESS_YEARS_ELAPSED",
        ),
    ] {
        for detail in ["summary", "full"] {
            let mut args = loan();
            args["year_loan_made"] = json!(made);
            args["maximum_term_years"] = json!(term);
            args["remaining_term_years"] = json!(remaining);
            args["interest_rate_for_years_after_year_loan_made"] = json!("0.0900");
            args["response_detail"] = json!(detail);
            let result = payload("review_div7a_loan", &args);
            let repayment = &result["minimum_yearly_repayment"];
            assert_eq!(repayment["verdict"], "REFUSED", "{repayment}");
            assert_eq!(repayment["reason_codes"], json!([code]), "{repayment}");
            for amount in [
                "myr_required",
                "shortfall",
                "experimental_deemed_dividend_exposure",
            ] {
                assert_eq!(repayment[amount], Value::Null);
            }
        }
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn variants_require_audit_sections_and_preserve_engine_extensions() {
    let mut full = loan();
    full["response_detail"] = json!("full");
    for (name, arguments, pointer) in [
        (
            "generate_synthetic_sbr_fixture",
            json!({"form_type":"CTR"}),
            "/income_statement",
        ),
        (
            "generate_synthetic_sbr_fixture",
            json!({"form_type":"BAS"}),
            "/gst_labels",
        ),
        (
            "get_div7a_benchmark_rate",
            json!({"year_of_income":"2025-26"}),
            "/source",
        ),
        (
            "get_div7a_benchmark_rate",
            json!({"year_of_income":"2025-26","response_detail":"full"}),
            "/provenance",
        ),
        (
            "get_div7a_benchmark_rate",
            json!({"year_of_income":"2025-26","response_detail":"full"}),
            "/statutory_trace",
        ),
        ("review_div7a_loan", loan(), "/source"),
        ("review_div7a_loan", full.clone(), "/gate/limbs"),
        (
            "review_div7a_loan",
            full.clone(),
            "/minimum_yearly_repayment/statutory_trace",
        ),
    ] {
        rejects(name, &arguments, pointer, None);
    }
    for (form, wrong) in [("CTR", "gst_labels"), ("BAS", "reconciliation")] {
        let mut result = payload("generate_synthetic_sbr_fixture", &json!({"form_type":form}));
        result[wrong] = json!({});
        assert!(contracts::validate_output("generate_synthetic_sbr_fixture", &result).is_err());
    }
    for (name, arguments) in [
        (
            "get_div7a_benchmark_rate",
            json!({"year_of_income":"2025-26","response_detail":"full"}),
        ),
        ("review_div7a_loan", full),
        ("generate_synthetic_sbr_fixture", json!({"form_type":"CTR"})),
        ("generate_synthetic_sbr_fixture", json!({"form_type":"BAS"})),
    ] {
        let mut result = payload(name, &arguments);
        result["future_engine_audit"] = json!({"reference":"synthetic","missing":null});
        contracts::validate_output(name, &result).unwrap();
        let response = contracts::success(result.clone());
        assert_eq!(response["structuredContent"], result);
        assert_eq!(
            serde_json::from_str::<Value>(response["content"][0]["text"].as_str().unwrap())
                .unwrap(),
            result
        );
    }
}
#[test]
fn command_help_version_and_unknown_arguments_do_not_start_stdio() {
    for argument in ["--help", "-h", "--version", "--bogus"] {
        let output = Command::new(env!("CARGO_BIN_EXE_aus-accounting-mcp"))
            .arg(argument)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        if argument == "--bogus" {
            assert_eq!(output.status.code(), Some(2));
        } else {
            assert!(output.status.success());
            if argument == "--version" {
                assert_eq!(text.trim(), "aus-accounting-mcp 1.0.0");
            } else {
                assert!(
                    text.contains("AUS_ACCOUNTING_LIBRARY_ROOT")
                        && text.contains("AUS_ACCOUNTING_CORPUS_ROOT")
                );
            }
        }
    }
}

#[test]
fn audit_log_flag_and_leak_guard_work_at_boundary() {
    let audit_path =
        std::env::temp_dir().join(format!("aus-mcp-cli-audit-{}.jsonl", std::process::id()));
    let _ = std::fs::remove_file(&audit_path);
    let output = Command::new(env!("CARGO_BIN_EXE_aus-accounting-mcp"))
        .args(["--audit-log", audit_path.to_str().unwrap()])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success());
    let _ = std::fs::remove_file(&audit_path);

    let synthetic_tfn = ["123", "456", "782"].join(" ");
    let refused = AccountingServer.call(
        "search_tax_legislation",
        &json!({"query": format!("client {synthetic_tfn}")}),
    );
    assert_eq!(refused["isError"], true);
    assert!(
        refused["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Tax File Number")
    );
}

#[test]
fn a_server_that_cannot_write_its_audit_log_does_not_start() {
    let output = Command::new(env!("CARGO_BIN_EXE_aus-accounting-mcp"))
        .arg("--audit-log")
        .arg(std::env::temp_dir())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(message.contains("cannot write the audit log"), "{message}");
}

/// Send `messages` together to the server, after `prepare` has run on it and its new audit
/// log. Wait for every reply, then return what the server wrote on stderr.
fn audited_session(
    path: &std::path::Path,
    messages: &[Value],
    prepare: fn(&std::path::Path, &mut Child),
) -> String {
    let _ = std::fs::remove_file(path);
    let mut server = Command::new(env!("CARGO_BIN_EXE_aus-accounting-mcp"))
        .arg("--audit-log")
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = server.stdin.take().unwrap();
    let output = BufReader::new(server.stdout.take().unwrap());
    let (send, replies) = mpsc::channel();
    std::thread::spawn(move || output.lines().try_for_each(|line| send.send(line)));
    let reply = || {
        replies
            .recv_timeout(Duration::from_secs(60))
            .expect("a reply")
    };
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "test", "version": "1"}
        }})
    )
    .unwrap();
    reply().unwrap();
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    )
    .unwrap();
    prepare(path, &mut server);
    for message in messages {
        writeln!(input, "{message}").unwrap();
    }
    for _ in messages {
        reply().unwrap();
    }
    drop(input);
    let output = server.wait_with_output().unwrap();
    String::from_utf8(output.stderr).unwrap()
}

fn tool_call(id: u32, name: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": name, "arguments": {}}})
}

/// Put a folder where the log was, so that it cannot be written.
fn lose_log(path: &std::path::Path) {
    std::fs::remove_file(path).unwrap();
    std::fs::create_dir(path).unwrap();
}

#[test]
fn a_tool_answers_when_neither_the_audit_log_nor_stderr_can_be_written() {
    let path = std::env::temp_dir().join(format!("aus-mcp-audit-shut-{}", std::process::id()));
    audited_session(&path, &[tool_call(1, "refuse_div7a")], |path, server| {
        lose_log(path);
        drop(server.stderr.take());
    });
    std::fs::remove_dir(&path).unwrap();
}

#[test]
fn calls_made_together_each_add_a_whole_line_to_the_audit_log() {
    let path = std::env::temp_dir().join(format!("aus-mcp-audit-many-{}", std::process::id()));
    let calls: Vec<Value> = (1..=200).map(|id| tool_call(id, "refuse_div7a")).collect();
    audited_session(&path, &calls, |_, _| {});
    let log = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let whole = |line: &str| serde_json::from_str::<Value>(line).is_ok();
    assert_eq!(log.lines().filter(|line| whole(line)).count(), 200);
    assert_eq!(log.lines().count(), 200);
}

#[test]
fn a_failed_audit_log_write_is_reported_once() {
    let path = std::env::temp_dir().join(format!("aus-mcp-audit-lost-{}", std::process::id()));
    let calls = [tool_call(1, "refuse_div7a"), tool_call(2, "refuse_div7a")];
    let stderr = audited_session(&path, &calls, |path, _| lose_log(path));
    std::fs::remove_dir(&path).unwrap();
    let reports = stderr
        .matches("calls are missing from the audit log")
        .count();
    assert_eq!(reports, 1, "{stderr}");
}

#[test]
fn the_audit_log_does_not_hold_a_name_that_is_not_a_tool() {
    let path = std::env::temp_dir().join(format!("aus-mcp-audit-name-{}", std::process::id()));
    let calls = [tool_call(1, "Jane Citizen"), tool_call(2, "refuse_div7a")];
    let stderr = audited_session(&path, &calls, |_, _| {});
    let log = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let mut tools: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap()["tool"].clone())
        .collect();
    // The calls run together, so either can be recorded first.
    tools.sort_by_key(|tool| tool != "unknown");
    assert_eq!(tools, ["unknown", "refuse_div7a"], "{stderr}");
}

#[test]
fn payday_super_not_covered_boundaries_match_exact_contract_strings() {
    let expected_single = json!([
        "Related contributions and s 18C(2) item 4 deadline alignment across paydays (use review_payday_super_contributions).",
        "Allocation of raw bank or clearing-house receipts across qualifying-earnings days.",
        "Calculation of statutory SG entitlement (sg_amount is operator-supplied).",
        "Returned contributions and LCR 2026/1 transition allocation confirmation.",
    ]);
    let expected_group = json!([
        "Allocation of raw bank or clearing-house receipts to individual contribution rows.",
        "Calculation of statutory SG entitlement (sg_amount is operator-supplied).",
        "Confirmation of LCR 2026/1 transition allocation or returned-contribution assessment.",
    ]);

    let single = payload("calc_payday_super_deadline", &payday());
    assert_eq!(single["not_covered"], expected_single);

    let group = payload(
        "review_payday_super_contributions",
        &json!({
            "contributions": [{
                "employee_id": "SYN001",
                "qe_day": "2027-07-01",
                "sg_amount": "120.00",
                "first_to_fund": false,
                "out_of_cycle": false,
                "db_interest": false,
            }],
            "as_at": "2027-08-01",
        }),
    );
    assert_eq!(group["not_covered"], expected_group);
}

#[test]
fn both_guides_list_every_tool() {
    for guide in ["README.md", "docs/REFERENCE.md"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(guide);
        let text = std::fs::read_to_string(path).unwrap();
        let tools = aus_accounting_mcp::contracts::CATALOGUE["tools"]
            .as_array()
            .unwrap();
        for tool in tools {
            let row = format!(
                "
| `{}` |",
                tool["name"].as_str().unwrap()
            );
            assert!(text.contains(&row), "{guide} has no row for{row}");
        }
    }
}
