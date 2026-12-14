// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Complete output oracles captured from the unchanged Python evaluation tool.
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

mod current_reference;
mod engine;
#[path = "native_evaluation/limits.rs"]
mod limits;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/native/evaluation.json")).unwrap()
}
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "native-evaluation-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aus-accounting-mcp-evaluate"))
        .args(args)
        .stdin(Stdio::null())
        .env_remove("AUS_ACCOUNTING_LIBRARY_ROOT")
        .env_remove("AUS_ACCOUNTING_CORPUS_ROOT")
        .env_remove("AUS_ACCOUNTING_RULINGS_ROOT")
        .output()
        .unwrap()
}
#[test]
fn complete_scoring_matches_original_integrity_and_typed_value_oracles() {
    let fixture = fixture();
    let temp = Temp::new();
    for case in fixture["cases"].as_array().unwrap() {
        fs::write(
            temp.0.join("record.json"),
            case["recording"].as_str().unwrap(),
        )
        .unwrap();
        let record = temp.0.join("record.json");
        let reference = temp.0.join("questions.xml");
        let mut args = Vec::new();
        if let Some(xml) = case["reference"].as_str() {
            fs::write(&reference, xml).unwrap();
            args.extend(["--reference", reference.to_str().unwrap()]);
        }
        args.extend(["score", record.to_str().unwrap()]);
        if let Some(digest) = case["digest"].as_str() {
            args.extend(["--reference-sha256", digest]);
        }
        let output = run(&args);
        let label = case["label"].as_str().unwrap();
        if label == "internal-entity" {
            // Explicit custom-reference limit: native rejects all DTDs before
            // expansion, whereas the original accepts small internal entities.
            assert_eq!(output.status.code(), Some(2));
            assert!(output.stdout.is_empty());
            assert!(String::from_utf8(output.stderr).unwrap().contains("DTD"));
            continue;
        }
        assert_eq!(
            output.status.code().unwrap() as i64,
            case["exit"].as_i64().unwrap(),
            "{label}: {:?}",
            output.stderr
        );
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            case["stdout"].as_str().unwrap(),
            "{label}"
        );
        let error = String::from_utf8(output.stderr).unwrap();
        if let Some(fragment) = case["diagnostic_contains"].as_str() {
            // Parser wording/locations are implementation-specific; refusal and
            // empty stdout must still match. Semantic validation text is exact.
            assert!(error.contains(fragment), "{label}: {error}");
        } else {
            assert_eq!(error, case["stderr"].as_str().unwrap(), "{label}");
        }
    }
}
#[test]
fn questions_and_complete_actual_stdio_context_match_original() {
    let fixture = fixture();
    let questions = run(&["questions"]);
    assert!(questions.status.success());
    assert!(questions.stderr.is_empty());
    assert_eq!(
        String::from_utf8(questions.stdout).unwrap(),
        fixture["questions"].as_str().unwrap()
    );
    let context = run(&["context"]);
    assert!(context.status.success(), "{:?}", context.stderr);
    assert!(context.stderr.is_empty());
    let context = String::from_utf8(context.stdout).unwrap();
    for required in [
        "only for an established zero",
        "1000000000000.00",
        "unsupported_calculations",
    ] {
        assert!(context.contains(required), "{required}");
    }
    let marker = "# Preloaded scope resource\n\naus-accounting://scope\n\n";
    let (definitions, scope) = context.split_once(marker).unwrap();
    let (expected_definitions, expected_scope) = fixture["context"]
        .as_str()
        .unwrap()
        .split_once(marker)
        .unwrap();
    let expected_definitions = engine::current_definitions(expected_definitions);
    assert_eq!(
        engine::original_definitions(definitions),
        expected_definitions,
        "full instructions, tools and schemas"
    );
    // Resource JSON formatting is incidental; every decoded field is compared.
    let actual: Value = serde_json::from_str(scope).unwrap();
    let mut expected: Value = serde_json::from_str(expected_scope).unwrap();
    engine::update_scope(&mut expected);
    assert_eq!(actual, expected);
}

#[test]
fn score_accepts_both_digest_forms_and_help() {
    let fixture = fixture();
    let temp = Temp::new();
    let record = temp.0.join("record.json");
    let case = &fixture["cases"][0];
    fs::write(&record, case["recording"].as_str().unwrap()).unwrap();
    let path = record.to_str().unwrap();
    let digest = fixture["reference_sha256"].as_str().unwrap();
    for args in [
        vec!["score", "--reference-sha256", digest, path],
        vec!["score", path, &format!("--reference-sha256={digest}")],
    ] {
        let output = run(&args);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            case["stdout"].as_str().unwrap()
        );
    }
    for args in [
        vec!["score", path, "--help"],
        vec!["score", "--reference-sha256", digest, "--help"],
    ] {
        let output = run(&args);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert!(
            String::from_utf8_lossy(&output.stdout)
                .contains("AGPL-3.0-or-later with additional terms (see NOTICE).")
        );
    }
}

#[test]
fn lenient_questions_keep_first_position_and_last_duplicate_value() {
    let temp = Temp::new();
    let reference = temp.0.join("questions.xml");
    fs::write(&reference, "<questions><qa_pair id='b'><question>First</question></qa_pair><qa_pair id='a'><question>Middle</question></qa_pair><qa_pair id='b'><question>Last</question></qa_pair></questions>").unwrap();
    let output = run(&["--reference", reference.to_str().unwrap(), "questions"]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "b: Last\na: Middle\n"
    );
}
fn check_configured_scope(exe: &Path, empty: &Path) {
    let output = Command::new(exe)
        .arg("context")
        .current_dir(empty)
        .env("PATH", "")
        .env("AUS_ACCOUNTING_LIBRARY_ROOT", empty)
        .env("AUS_ACCOUNTING_CORPUS_ROOT", empty)
        .env("AUS_ACCOUNTING_RULINGS_ROOT", empty)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    let scope: Value = serde_json::from_str(
        text.split_once("# Preloaded scope resource\n\naus-accounting://scope\n\n")
            .unwrap()
            .1,
    )
    .unwrap();
    for name in [
        "AUS_ACCOUNTING_LIBRARY_ROOT",
        "AUS_ACCOUNTING_CORPUS_ROOT",
        "AUS_ACCOUNTING_RULINGS_ROOT",
    ] {
        assert_eq!(scope["retrieval_folders_configured"][name], true);
    }
}

#[test]
fn embedded_reference_and_sibling_server_work_outside_checkout() {
    let temp = Temp::new();
    let install = |name: &str, source: &str| {
        let path = temp
            .0
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        fs::copy(source, &path).unwrap();
        path
    };
    let exe = install(
        "aus-accounting-mcp-evaluate",
        env!("CARGO_BIN_EXE_aus-accounting-mcp-evaluate"),
    );
    let server = install(
        "aus-accounting-mcp",
        env!("CARGO_BIN_EXE_aus-accounting-mcp"),
    );
    let empty = temp.0.join("empty");
    fs::create_dir(&empty).unwrap();
    for command in ["questions", "context"] {
        let output = Command::new(&exe)
            .arg(command)
            .current_dir(&empty)
            .env("PATH", "")
            .env_remove("AUS_ACCOUNTING_LIBRARY_ROOT")
            .env_remove("AUS_ACCOUNTING_CORPUS_ROOT")
            .env_remove("AUS_ACCOUNTING_RULINGS_ROOT")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output.stderr);
        assert!(output.stderr.is_empty());
        assert!(!output.stdout.is_empty());
        assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
    }
    check_configured_scope(&exe, &empty);
    fs::remove_file(server).unwrap();
    let output = Command::new(&exe)
        .arg("context")
        .current_dir(&empty)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
}

#[test]
fn command_line_forms_and_usage_errors() {
    let help = "Offline supplementary tool-selection evaluation. Recordings are never executed.\n";
    for flag in ["--help", "-h"] {
        let output = run(&[flag]);
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.starts_with(help), "{text}");
        assert!(text.contains("AGPL-3.0-or-later with additional terms (see NOTICE)."));
    }
    let output = run(&["--version"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "aus-accounting-mcp-evaluate {}\n",
            env!("CARGO_PKG_VERSION")
        )
    );
    let output = run(&["--reference"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "--reference requires a path\n"
    );
    // No command at all, a reference with no command, an unknown option, two
    // recordings, an unknown command and extra words after context all print
    // the usage to stderr and exit 2.
    for args in [
        vec![],
        vec!["--reference", "questions.xml"],
        vec!["score", "--unknown", "record.json"],
        vec!["score", "first.json", "second.json"],
        vec!["score"],
        vec!["inspect"],
        vec!["context", "extra"],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(
            String::from_utf8(output.stderr).unwrap().starts_with(help),
            "{args:?}"
        );
    }
}

#[test]
fn double_dash_allows_a_recording_named_with_a_leading_dash() {
    let temp = Temp::new();
    let fixture = fixture();
    let case = &fixture["cases"][0];
    let record = temp.0.join("-record.json");
    fs::write(&record, case["recording"].as_str().unwrap()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_aus-accounting-mcp-evaluate"))
        .args(["score", "--", "-record.json"])
        .current_dir(&temp.0)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        case["stdout"].as_str().unwrap()
    );
}
