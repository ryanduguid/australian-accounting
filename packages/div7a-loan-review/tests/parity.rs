// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Replays every case the differential harness froze: the calls the Python
//! 0.3.2 tests made, generated API calls and generated command runs, with the
//! files each one names. Results are compared as text, key order included.

use div7a_loan_review::api;
use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

fn corpus() -> Vec<Value> {
    let mut cases: Vec<Value> =
        serde_json::from_str(include_str!("data/python-cases.json")).expect("corpus parses");
    amend(&mut cases);
    cases
}

/// Applies `data/amendments.json`: the answers that deliberate changes made
/// since Python 0.3.2 replace, kept apart so the frozen record never changes.
/// Each override replaces one case's `expected`, once. It names the case's
/// test and, in `was`, the FNV-1a hash of what it replaces: for a command run
/// the frozen exit code and the hashes of the frozen stdout and stderr, and it
/// keeps that stderr and, unless it sets `exit_code_changes` to true, that exit
/// code; for an API call the hash of the frozen answer and, where a hash hides
/// it, that answer's ok or error status. An amended API answer is stored as
/// text and keeps that status unless the override sets `status_changes` to
/// true. A stale index or an override that absorbs another change fails the
/// replay.
fn amend(cases: &mut [Value]) {
    let amendments: Value =
        serde_json::from_str(include_str!("data/amendments.json")).expect("amendments parse");
    amend_with(cases, &amendments);
}

const KEYS: &[&str] = &[
    "test",
    "was",
    "expected",
    "exit_code_changes",
    "status_changes",
];

fn amend_with(cases: &mut [Value], amendments: &Value) {
    let mut seen = std::collections::HashSet::new();
    for change in amendments["changes"].as_array().unwrap() {
        for (index, fields) in change["cases"].as_object().unwrap() {
            let at = index.parse::<usize>().unwrap();
            assert!(seen.insert(at), "case {index} amended twice");
            for key in fields.as_object().unwrap().keys() {
                assert!(
                    KEYS.contains(&key.as_str()),
                    "case {index}: cannot amend {key}"
                );
            }
            let case = &mut cases[at];
            assert_eq!(case["test"], fields["test"], "case {index} is another test");
            if case["kind"] == "api" {
                amend_api(index, case, fields);
            } else {
                assert_eq!(case["kind"], "cli", "case {index}: an unknown kind");
                amend_cli(index, case, fields);
            }
        }
    }
}

/// Whether an amendment sets `key`: absent is false, and anything but true fails.
fn flag(index: &str, fields: &Value, key: &str) -> bool {
    match fields.get(key) {
        None => false,
        Some(Value::Bool(true)) => true,
        Some(other) => panic!("case {index}: {key} is {other}, not true"),
    }
}

/// The status of an API answer stored as text, `{"ok": ..}` or `{"error": ..}`
/// alone; None for one stored as its hash or carrying any other key.
fn api_status(answer: &Value) -> Option<&'static str> {
    let answer = answer.as_object().filter(|o| o.len() == 1)?;
    ["ok", "error"]
        .into_iter()
        .find(|key| answer.contains_key(*key))
}

fn amend_api(index: &str, case: &mut Value, fields: &Value) {
    assert!(
        !flag(index, fields, "exit_code_changes"),
        "case {index}: an API call has no exit code"
    );
    let frozen = &case["expected"];
    let mut was = json!({"answer": match frozen.get("fnv") {
        Some(_) => stored_fnv(frozen),
        None => fnv(frozen.to_string().as_bytes()),
    }});
    // A hash hides the frozen answer's status, so the amendment states it.
    let before = match api_status(frozen) {
        Some(status) => status,
        None => {
            let stated = fields["was"]["status"]
                .as_str()
                .filter(|status| ["ok", "error"].contains(status))
                .unwrap_or_else(|| {
                    panic!(
                        "case {index}: the frozen answer is stored as a hash, so was must give \
                         its status, ok or error"
                    )
                });
            was["status"] = json!(stated);
            stated
        }
    };
    assert_eq!(
        fields["was"], was,
        "case {index}: supersedes another answer"
    );
    let new = &fields["expected"];
    let after = api_status(new).unwrap_or_else(|| {
        panic!("case {index}: the amended answer must be stored as text, ok or error")
    });
    let status_changes = flag(index, fields, "status_changes");
    assert_eq!(
        after != before,
        status_changes,
        "case {index}: {before} answer to {after}, status_changes {status_changes}"
    );
    case["expected"] = new.clone();
}

fn amend_cli(index: &str, case: &mut Value, fields: &Value) {
    assert!(
        !flag(index, fields, "status_changes"),
        "case {index}: a command run has an exit code, not an ok or error status"
    );
    let code_changes = flag(index, fields, "exit_code_changes");
    let frozen = &case["expected"];
    let new = &fields["expected"];
    let was = json!({
        "code": frozen["code"],
        "stdout": stored_fnv(&frozen["stdout"]),
        "stderr": stored_fnv(&frozen["stderr"]),
    });
    assert_eq!(
        fields["was"], was,
        "case {index}: supersedes another answer"
    );
    assert_eq!(
        new["code"] != frozen["code"],
        code_changes,
        "case {index}: exit code {} to {}, exit_code_changes {code_changes}",
        frozen["code"],
        new["code"]
    );
    assert_eq!(
        new["stderr"], frozen["stderr"],
        "case {index}: stderr changed"
    );
    case["expected"] = new.clone();
}

/// The FNV-1a hash of a frozen output, stored as its text or as its hash.
fn stored_fnv(stored: &Value) -> String {
    match stored {
        Value::String(text) => fnv(text.as_bytes()),
        hashed => hashed["fnv"].as_str().expect("a stored output").to_string(),
    }
}

/// FNV-1a 64, as the corpus stores outputs over its size limits.
fn fnv(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// The corpus was captured on Windows, where opening a directory is
/// `[Errno 13] Permission denied`; Python on Unix reports `[Errno 21]`.
fn native(text: &str) -> String {
    if cfg!(windows) {
        text.to_string()
    } else {
        text.replace("[Errno 13] Permission denied", "[Errno 21] Is a directory")
    }
}

fn matches_text(actual: &str, expected: &Value) -> bool {
    if expected == "div7a-loan-review 1.0.0\n" {
        return actual == format!("div7a-loan-review {}\n", div7a_loan_review::VERSION);
    }
    match expected {
        Value::String(text) => actual == native(text),
        Value::Object(o) => {
            o.get("fnv").and_then(Value::as_str) == Some(fnv(actual.as_bytes()).as_str())
                && o.get("len").and_then(Value::as_u64) == Some(actual.len() as u64)
        }
        _ => false,
    }
}

fn decode_b64(text: &str) -> Vec<u8> {
    let value = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => u32::from(c - b'A'),
            b'a'..=b'z' => u32::from(c - b'a') + 26,
            b'0'..=b'9' => u32::from(c - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("base64 digit {c}"),
        }
    };
    let digits: Vec<u8> = text.bytes().filter(|b| *b != b'=').collect();
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        let mut acc = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            acc |= value(*c) << (18 - 6 * i);
        }
        let bytes = acc.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    out
}

static SCRATCH: AtomicUsize = AtomicUsize::new(0);

/// A fresh folder holding the case's files.
fn scratch(case: &Value) -> PathBuf {
    let n = SCRATCH.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("div7a-parity-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, data) in case["files"].as_object().unwrap() {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, decode_b64(data.as_str().unwrap())).unwrap();
    }
    dir
}

fn outcome(result: Result<Value, String>) -> Value {
    match result {
        Ok(v) => json!({ "ok": v }),
        Err(m) => json!({ "error": m }),
    }
}

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_div7a-loan-review"))
}

fn lf(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec())
        .expect("UTF-8 output")
        .replace("\r\n", "\n")
}

/// One case's failure description, or None when it matches.
#[expect(
    clippy::too_many_lines,
    reason = "table-driven parity test preserving end-to-end fixture assertions"
)]
fn check(case: &Value) -> Option<String> {
    let expected = &case["expected"];
    if case["kind"] == "api" {
        let command = case["command"].as_str().unwrap();
        let actual = if case["files"].as_object().unwrap().is_empty() {
            outcome(api::evaluate(command, &case["input"]))
        } else {
            let dir = scratch(case);
            let mut child = binary()
                .arg(command)
                .current_dir(&dir)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(case["input"].to_string().as_bytes())
                .unwrap();
            let out = child.wait_with_output().unwrap();
            let _ = std::fs::remove_dir_all(&dir);
            if out.status.code() == Some(0) {
                json!({"ok": serde_json::from_slice::<Value>(&out.stdout).unwrap()})
            } else {
                let err = lf(&out.stderr);
                json!({"error": err.strip_prefix("error: ").unwrap().strip_suffix('\n').unwrap()})
            }
        };
        let text = actual.to_string();
        // Compared as text: Value equality ignores key order.
        let want = expected.to_string();
        let ok = match expected.get("fnv") {
            Some(_) => matches_text(&text, expected),
            None => text == want,
        };
        return (!ok).then(|| {
            format!(
                "{} {}\n  expected {expected}\n  actual   {text}",
                case["test"], case["input"]
            )
        });
    }
    let dir = scratch(case);
    let mut command = binary();
    command
        .args(
            case["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap()),
        )
        .current_dir(&dir)
        .env_remove("FORCE_COLOR")
        .env_remove("NO_COLOR")
        .env("PYTHON_COLORS", "0")
        .env("COLUMNS", "80");
    for (key, value) in case["env"].as_object().unwrap() {
        command.env(key, value.as_str().unwrap());
        if key == "FORCE_COLOR" {
            command.env_remove("PYTHON_COLORS");
        }
    }
    let out = command.output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let (stdout, stderr) = (lf(&out.stdout), lf(&out.stderr));
    let licence = "\n\
    Copyright 2026 Ryan Duguid. No warranty.\n\
    AGPL-3.0-or-later with additional terms (see NOTICE).\n\
    Licence: https://github.com/ryanduguid/australian-accounting/blob/main/packages/div7a-loan-review/LICENSE\n";
    let stdout = stdout.strip_suffix(licence).unwrap_or(&stdout);
    // Check the producer before comparing the original JSON, including its byte hashes.
    let frozen;
    let stdout = if let Some(tail) =
        stdout.strip_prefix("{\n  \"tool\": \"div7a-loan-review\",\n  \"version\": \"")
    {
        let version = div7a_loan_review::VERSION;
        assert!(tail.starts_with(&format!("{version}\",")));
        frozen = stdout.replacen(version, "1.0.0", 1);
        &frozen
    } else {
        stdout
    };
    let ok = out.status.code() == expected["code"].as_i64().map(|c| c as i32)
        && matches_text(stdout, &expected["stdout"])
        && matches_text(&stderr, &expected["stderr"]);
    (!ok).then(|| {
        format!(
            "{} {:?}\n  expected {expected}\n  actual   {:?} {stdout:?} {stderr:?}",
            case["test"],
            case["args"],
            out.status.code()
        )
    })
}

fn replay(filter: impl Fn(&Value) -> bool) -> usize {
    let cases: Vec<Value> = corpus().into_iter().filter(|c| filter(c)).collect();
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let failures: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = cases
            .chunks(cases.len().div_ceil(workers).max(1))
            .map(|chunk| s.spawn(move || chunk.iter().filter_map(check).collect::<Vec<_>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        cases.len(),
        failures[..failures.len().min(5)].join("\n")
    );
    cases.len()
}

#[test]
fn python_api_calls_match() {
    let n = replay(|c| c["kind"] == "api");
    assert!(n > 2000, "{n}");
}

#[test]
fn python_command_runs_match() {
    let n = replay(|c| c["kind"] == "cli");
    assert!(n > 800, "{n}");
}

#[test]
fn every_command_has_cases() {
    let cases = corpus();
    for command in api::COMMANDS {
        assert!(
            cases.iter().any(|c| c["command"] == command),
            "{command} has no case"
        );
    }
    for name in ["rate", "gate", "myr", "review"] {
        assert!(
            cases
                .iter()
                .any(|c| c["kind"] == "cli" && c["args"][0] == name),
            "{name} has no run"
        );
    }
}

/// The published reason-code vocabulary.
const REASON_CODES: [&str; 26] = [
    "REFUSED_GATE_RESULT_MISSING",
    "REFUSED_GATE_NOT_COMPLYING",
    "REFUSED_GATE_UNKNOWN",
    "REFUSED_GATE_BENCHMARK_YEAR_MISMATCH",
    "REFUSED_YEAR_IS_YEAR_OF_LOAN",
    "REFUSED_YEAR_BEFORE_LOAN",
    "REFUSED_REMAINING_TERM_NOT_POSITIVE",
    "REFUSED_REMAINING_TERM_ABOVE_MAXIMUM_TERM",
    "REFUSED_REMAINING_TERM_ABOVE_LOAN_TERM",
    "REFUSED_REMAINING_TERM_ABOVE_TERM_LESS_YEARS_ELAPSED",
    "REFUSED_BENCHMARK_RATE_NOT_POSITIVE",
    "GATE_NO_BENCHMARK_YEAR",
    "GATE_WRITTEN_AGREEMENT_FAIL",
    "GATE_WRITTEN_AGREEMENT_UNKNOWN",
    "GATE_LODGMENT_DAY_FAIL",
    "GATE_LODGMENT_DAY_UNKNOWN",
    "GATE_INTEREST_FAIL",
    "GATE_INTEREST_UNKNOWN",
    "GATE_TERM_FAIL",
    "GATE_TERM_UNKNOWN",
    "YEAR_OF_INCOME_UNKNOWN",
    "YEAR_LOAN_MADE_UNKNOWN",
    "BENCHMARK_RATE_UNKNOWN",
    "UNPAID_BALANCE_UNKNOWN",
    "PAYMENTS_APPLIED_UNKNOWN",
    "REMAINING_TERM_UNKNOWN",
];

fn collect_codes(value: &Value, out: &mut std::collections::BTreeSet<String>) {
    match value {
        Value::Object(o) => {
            for (key, item) in o {
                if key == "reason_codes" {
                    out.extend(
                        item.as_array()
                            .unwrap()
                            .iter()
                            .map(|c| c.as_str().unwrap().to_string()),
                    );
                } else {
                    collect_codes(item, out);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|i| collect_codes(i, out)),
        _ => {}
    }
}

/// Every published code is emitted by some corpus case, and nothing else is.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven parity test preserving end-to-end fixture assertions"
)]
fn the_reason_code_vocabulary_is_exactly_what_the_engine_emits() {
    let mut emitted = std::collections::BTreeSet::new();
    for case in corpus() {
        if case["kind"] == "api"
            && case["files"].as_object().unwrap().is_empty()
            && let Ok(value) = api::evaluate(case["command"].as_str().unwrap(), &case["input"])
        {
            collect_codes(&value, &mut emitted);
        }
    }
    // A nil benchmark rate needs a reviewed override file saying so.
    let dir = std::env::temp_dir().join(format!("div7a-nil-rate-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let override_path = dir.join("nil.json");
    std::fs::write(
        &override_path,
        r#"{"verified_until": "2027-28", "citation": "test", "rates": [{"year_of_income": "2027-28", "rate": "0"}]}"#,
    )
    .unwrap();
    let nil = api::evaluate(
        "minimum-yearly-repayment",
        &json!({"facts": {"year_of_income": "2027-28", "year_loan_made": "2023-24",
            "amalgamated_loan_unpaid_at_end_of_previous_year": "1000.00", "remaining_term_years": "3",
            "payments_applied_during_the_year": "0.00", "loan_id": "L",
            "gate_result": {"verdict": "COMPLYING", "benchmark_year_used": "2023-24", "reasons": [], "caveats": []}},
            "override": override_path.to_str().unwrap()}),
    )
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    collect_codes(&nil, &mut emitted);
    // Added after the corpus froze: an unsecured loan the gate passes with a
    // remaining term past its 7-year maximum.
    let past = api::evaluate(
        "review-register",
        &json!({"year_of_income": "2025-26", "rows": [{"loan_id": "L",
            "written_agreement": "true", "terms_in_place_before_lodgment_day": "true",
            "maximum_term_years": "7", "secured_by_registered_mortgage_over_real_property": "false",
            "security_coverage_at_first_made": "", "interest_rate_for_years_after_year_loan_made": "0.0877",
            "year_loan_made": "2024-25", "amalgamated_loan_unpaid_at_end_of_previous_year": "1000.00",
            "remaining_term_years": "8", "payments_applied_during_the_year": "0.00"}]}),
    )
    .unwrap();
    collect_codes(&past, &mut emitted);
    // And one whose remaining term is past its own 5-year term.
    let past_term = api::evaluate(
        "review-register",
        &json!({"year_of_income": "2025-26", "rows": [{"loan_id": "L",
            "written_agreement": "true", "terms_in_place_before_lodgment_day": "true",
            "maximum_term_years": "5", "secured_by_registered_mortgage_over_real_property": "false",
            "security_coverage_at_first_made": "", "interest_rate_for_years_after_year_loan_made": "0.0877",
            "year_loan_made": "2024-25", "amalgamated_loan_unpaid_at_end_of_previous_year": "1000.00",
            "remaining_term_years": "7", "payments_applied_during_the_year": "0.00"}]}),
    )
    .unwrap();
    collect_codes(&past_term, &mut emitted);
    // And a 7-year loan made in 2024-25 with all 7 years still remaining in
    // 2026-27, when 1 has passed (s 109E(6)(b)).
    let past_left = api::evaluate(
        "review-register",
        &json!({"year_of_income": "2026-27", "rows": [{"loan_id": "L",
            "written_agreement": "true", "terms_in_place_before_lodgment_day": "true",
            "maximum_term_years": "7", "secured_by_registered_mortgage_over_real_property": "false",
            "security_coverage_at_first_made": "", "interest_rate_for_years_after_year_loan_made": "0.0877",
            "year_loan_made": "2024-25", "amalgamated_loan_unpaid_at_end_of_previous_year": "1000.00",
            "remaining_term_years": "7", "payments_applied_during_the_year": "0.00"}]}),
    )
    .unwrap();
    collect_codes(&past_left, &mut emitted);
    let published: std::collections::BTreeSet<String> =
        REASON_CODES.iter().map(|c| c.to_string()).collect();
    assert_eq!(emitted, published);
}

/// argparse prints the version through the help formatter, so a narrow
/// terminal wraps it (Python 3.15 at COLUMNS=14 and 20 printed these layouts).
#[test]
fn the_version_wraps_like_help_text() {
    for (columns, expected) in [
        ("14", "div7a-loan-\nreview 1.0.1\n"),
        ("20", "div7a-loan-review\n1.0.1\n"),
        ("80", "div7a-loan-review 1.0.1\n"),
    ] {
        let out = binary()
            .arg("--version")
            .env("COLUMNS", columns)
            .output()
            .unwrap();
        assert_eq!(lf(&out.stdout), expected, "COLUMNS={columns}");
    }
}

/// One API case amended as `fields` says, for the amendment guard's own tests.
fn amended(frozen: Value, mut fields: Value) -> Value {
    let mut cases = vec![json!({"kind": "api", "test": "t", "expected": frozen})];
    fields["test"] = json!("t");
    amend_with(
        &mut cases,
        &json!({"changes": [{"change": "c", "cases": {"0": fields}}]}),
    );
    cases[0]["expected"].clone()
}

fn was_of(answer: &Value) -> Value {
    json!({"answer": fnv(answer.to_string().as_bytes())})
}

#[test]
#[should_panic(expected = "case 0: ok answer to error, status_changes false")]
fn an_api_amendment_cannot_turn_an_ok_answer_into_an_error_unannounced() {
    let frozen = json!({"ok": {"verdict": "MYR_MET"}});
    amended(
        frozen.clone(),
        json!({"was": was_of(&frozen), "expected": {"error": "decimal.InvalidOperation"}}),
    );
}

#[test]
#[should_panic(expected = "case 0: error answer to ok, status_changes false")]
fn an_api_amendment_cannot_turn_an_error_into_an_ok_answer_unannounced() {
    let frozen = json!({"error": "facts or mapping is required"});
    amended(
        frozen.clone(),
        json!({"was": was_of(&frozen), "expected": {"ok": {"verdict": "UNKNOWN"}}}),
    );
}

#[test]
fn an_announced_status_change_is_applied() {
    let frozen = json!({"ok": {"verdict": "MYR_MET"}});
    let answer = amended(
        frozen.clone(),
        json!({"was": was_of(&frozen), "expected": {"error": "e"}, "status_changes": true}),
    );
    assert_eq!(answer, json!({"error": "e"}));
}

#[test]
#[should_panic(expected = "case 0: ok answer to ok, status_changes true")]
fn a_status_change_announced_but_not_made_fails() {
    let frozen = json!({"ok": {"verdict": "MYR_MET"}});
    amended(
        frozen.clone(),
        json!({"was": was_of(&frozen), "expected": {"ok": {"verdict": "REFUSED"}},
            "status_changes": true}),
    );
}

#[test]
#[should_panic(
    expected = "case 0: the frozen answer is stored as a hash, so was must give its status"
)]
fn an_answer_frozen_as_a_hash_needs_its_status_stated() {
    let frozen = json!({"fnv": "0123456789abcdef", "len": 5000});
    amended(
        frozen,
        json!({"was": {"answer": "0123456789abcdef"}, "expected": {"ok": {}}}),
    );
}

#[test]
#[should_panic(expected = "case 0: ok answer to error, status_changes false")]
fn the_stated_status_of_a_hashed_answer_is_held() {
    let frozen = json!({"fnv": "0123456789abcdef", "len": 5000});
    amended(
        frozen,
        json!({"was": {"answer": "0123456789abcdef", "status": "ok"}, "expected": {"error": "e"}}),
    );
}

#[test]
#[should_panic(expected = "case 0: the amended answer must be stored as text")]
fn an_amended_answer_must_show_its_status() {
    let frozen = json!({"ok": {}});
    amended(
        frozen.clone(),
        json!({"was": was_of(&frozen), "expected": {"fnv": "0123456789abcdef", "len": 5000}}),
    );
}

#[test]
#[should_panic(expected = "case 0: the amended answer must be stored as text")]
fn an_amended_answer_with_a_hash_beside_its_status_fails() {
    let frozen = json!({"ok": {}});
    amended(
        frozen.clone(),
        json!({"was": was_of(&frozen),
            "expected": {"ok": {}, "fnv": "0123456789abcdef", "len": 5000}}),
    );
}

#[test]
#[should_panic(expected = "case 0: a command run has an exit code, not an ok or error status")]
fn a_command_run_cannot_announce_a_status_change() {
    let mut cases = vec![json!({"kind": "cli", "test": "t",
        "expected": {"code": 0, "stdout": "", "stderr": ""}})];
    amend_with(
        &mut cases,
        &json!({"changes": [{"change": "c", "cases": {"0": {"test": "t", "status_changes": true,
            "was": {}, "expected": {}}}}]}),
    );
}
