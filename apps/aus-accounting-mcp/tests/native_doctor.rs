// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `aus-accounting-mcp doctor` as the Python server's doctor.py reports it.
use serde_json::Value;
use std::process::{Command, Output, Stdio};

const ROOTS: [&str; 3] = [
    "AUS_ACCOUNTING_LIBRARY_ROOT",
    "AUS_ACCOUNTING_CORPUS_ROOT",
    "AUS_ACCOUNTING_RULINGS_ROOT",
];

fn doctor(roots: [Option<&std::ffi::OsStr>; 3]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_aus-accounting-mcp"));
    command.arg("doctor").stdin(Stdio::null());
    for (variable, root) in ROOTS.iter().zip(roots) {
        match root {
            Some(root) => command.env(variable, root),
            None => command.env_remove(variable),
        };
    }
    command.output().unwrap()
}

/// The original report with the native version and the newer return label period.
fn python_unconfigured() -> (String, i32, String) {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/native/retrieval-contracts.json")).unwrap();
    let expected = &fixture["doctor_unconfigured"];
    let stdout = expected["stdout"].as_str().unwrap().replacen(
        "aus-accounting-mcp 0.7.1\n",
        "aus-accounting-mcp 1.0.2\n",
        1,
    ).replacen(
        "payday_gic_rates: 2026-04-01 to 2026-12-31\n",
        "payday_gic_rates: 2026-04-01 to 2027-03-31\n",
        1,
    ).replace(
        "reviewed_ato_rates: 2025-07-01 to 2027-06-30\n",
        "reviewed_ato_rates: 2025-07-01 to 2027-06-30\n  individual_return_destinations: 2025-07-01 to 2026-06-30\n",
    );
    let (head, rest) = stdout.split_once("  tax_worksheet:").unwrap();
    let (_, tail) = rest.split_once("  lodgment_program:").unwrap();
    let mut stdout = head.to_owned();
    for (kind, entry) in australian_tax_calculators::engine::worksheet_catalogue()
        .as_object()
        .unwrap()
    {
        let periods = entry["supported_periods"].as_array().unwrap();
        let start = periods.first().unwrap()["start"].as_str().unwrap();
        let end = periods.last().unwrap()["end"].as_str().unwrap();
        stdout.push_str(&format!("  tax_worksheet:{kind}: {start} to {end}\n"));
    }
    stdout.push_str("  lodgment_program:");
    stdout.push_str(tail);
    (
        stdout,
        expected["exit"].as_i64().unwrap() as i32,
        expected["help"].as_str().unwrap().to_owned(),
    )
}

#[test]
fn doctor_reports_an_unconfigured_install_as_python_does() {
    let (stdout, code, _) = python_unconfigured();
    let output = doctor([None, None, None]);
    assert_eq!(String::from_utf8(output.stdout).unwrap(), stdout);
    assert_eq!(output.status.code(), Some(code));
    // An empty variable counts as not set.
    let empty = Some(std::ffi::OsStr::new(""));
    let output = doctor([empty, empty, empty]);
    assert_eq!(String::from_utf8(output.stdout).unwrap(), stdout);
    assert_eq!(output.status.code(), Some(code));
}

#[test]
fn doctor_exits_one_and_counts_each_broken_folder() {
    let missing = std::env::temp_dir().join(format!("native-doctor-gone-{}", std::process::id()));
    assert!(!missing.exists());
    let output = doctor([Some(missing.as_os_str()), Some(missing.as_os_str()), None]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1));
    let shown = missing.to_string_lossy();
    assert!(text.contains(&format!(
        "  AUS_ACCOUNTING_LIBRARY_ROOT: BROKEN: {shown}: AUS_ACCOUNTING_LIBRARY_ROOT must name an existing folder.\n"
    )));
    assert!(text.contains(&format!("  AUS_ACCOUNTING_CORPUS_ROOT: BROKEN: {shown}: ")));
    assert!(text.contains("  AUS_ACCOUNTING_RULINGS_ROOT: not set\n"));
    assert!(text.ends_with("\n2 configured folders are broken.\n"));
    // The MCP tools' words to a model read wrongly on a person's terminal.
    assert!(!text.contains("do not retry"));
}

#[test]
fn the_help_names_the_doctor_command() {
    let (_, _, help) = python_unconfigured();
    let output = Command::new(env!("CARGO_BIN_EXE_aus-accounting-mcp"))
        .arg("--help")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("  doctor  ") && text.contains(&help));
    assert!(text.contains("AGPL-3.0-or-later with additional terms (see NOTICE)."));
}

#[test]
fn doctor_names_one_broken_folder_in_the_singular() {
    let missing =
        std::env::temp_dir().join(format!("native-doctor-one-gone-{}", std::process::id()));
    assert!(!missing.exists());
    let output = doctor([None, None, Some(missing.as_os_str())]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(text.contains(&format!(
        "  AUS_ACCOUNTING_RULINGS_ROOT: BROKEN: {}: ",
        missing.to_string_lossy()
    )));
    assert!(
        text.ends_with("\n1 configured folder is broken.\n"),
        "{text}"
    );
}
