// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Replays every case the differential harness froze: the calls and command
//! runs the Python 0.2.2 tests made, plus generated ones, with the files each
//! names. Results are compared as text, key order included, and every file a
//! run wrote is checked against the fingerprint Python's run left.

use payday_super_checker::{VERSION, api, rates::hex};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The frozen corpus with deliberate post-0.2.2 amendments applied.
fn corpus() -> Vec<Value> {
    let raw: Value =
        serde_json::from_str(include_str!("data/python-cases.json")).expect("corpus parses");
    assert!(raw["strings"].as_array().unwrap().is_empty());
    let mut cases = raw["cases"].as_array().unwrap().clone();
    amend(&mut cases);
    cases
}

/// Applies `data/amendments.json`: the answers that deliberate changes made
/// since Python 0.2.2 replace, kept apart so the frozen record never changes.
/// Each override names its case's test and may replace only an existing
/// `expected` or `written`, once, so a stale index or a typo fails the replay.
fn amend(cases: &mut [Value]) {
    let amendments: Value =
        serde_json::from_str(include_str!("data/amendments.json")).expect("amendments parse");
    let mut seen = std::collections::HashSet::new();
    for change in amendments["changes"].as_array().unwrap() {
        for (index, fields) in change["cases"].as_object().unwrap() {
            let at = index.parse::<usize>().unwrap();
            assert!(seen.insert(at), "case {index} amended twice");
            let case = &mut cases[at];
            assert_eq!(case["test"], fields["test"], "case {index} is another test");
            for (key, value) in fields.as_object().unwrap() {
                match key.as_str() {
                    "test" => {}
                    "expected" | "written" if case.get(key).is_some() => case[key] = value.clone(),
                    _ => panic!("case {index}: cannot amend {key}"),
                }
            }
        }
    }
}

fn fnv(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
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
        out.extend_from_slice(&acc.to_be_bytes()[1..chunk.len()]);
    }
    out
}

/// A frozen file: base64, or run-length segments.
fn file_bytes(value: &Value) -> Vec<u8> {
    match value {
        Value::String(text) => decode_b64(text),
        Value::Object(o) => {
            let mut out = Vec::new();
            for segment in o["segments"].as_array().unwrap() {
                match segment[0].as_str().unwrap() {
                    "bytes" => out.extend(decode_b64(segment[1].as_str().unwrap())),
                    _ => out.extend(std::iter::repeat_n(
                        segment[1].as_u64().unwrap() as u8,
                        segment[2].as_u64().unwrap() as usize,
                    )),
                }
            }
            out
        }
        _ => panic!("file encoding"),
    }
}

/// Windows captured the corpus; a path Python printed with backslashes
/// prints with slashes on Unix. API results are compared as JSON text, where
/// the backslash is itself escaped.
fn native(text: &str) -> String {
    if cfg!(windows) {
        return text.to_string();
    }
    let mut text = text.to_string();
    for dir in ["data", "sub", "missing-dir", "pack"] {
        text = text
            .replace(&format!("{dir}\\\\"), &format!("{dir}/"))
            .replace(&format!("{dir}\\"), &format!("{dir}/"));
    }
    text
}

/// An API case whose path input is written in Windows syntax (`C:\...` or
/// `..\name`). On Unix the backslash is an ordinary character to pathlib, and
/// to the binary, so the Windows answer frozen for it does not apply there.
fn windows_only(case: &Value) -> bool {
    !cfg!(windows)
        && case["kind"] == "api"
        && ["path", "source"].iter().any(|key| {
            case["input"][*key]
                .as_str()
                .is_some_and(|p| p.contains('\\'))
        })
}

fn matches_text(actual: &str, expected: &Value) -> bool {
    if let Some("payday-super-check 1.0.0\n" | "payday-super-check\n1.0.0\n") = expected.as_str() {
        return actual == expected.as_str().unwrap().replace("1.0.0", VERSION);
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

fn replace_bytes(data: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    if from.is_empty() {
        return data.to_vec();
    }
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        if data[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(data[i]);
            i += 1;
        }
    }
    out
}

/// A report names the absolute path of the file it read: the run folder
/// becomes `<run>`, followed by `/` on every platform, as the corpus stores it.
fn localise(data: &[u8], dir: &Path) -> Vec<u8> {
    let mut roots = vec![dir.to_string_lossy().into_owned()];
    if let Ok(real) = std::fs::canonicalize(dir) {
        let real = real.to_string_lossy().into_owned();
        roots.insert(0, real.strip_prefix(r"\\?\").unwrap_or(&real).to_string());
    }
    let mut out = data.to_vec();
    for root in roots {
        for sep in ["\\", "/"] {
            out = replace_bytes(&out, format!("{root}{sep}").as_bytes(), b"<run>/");
        }
        out = replace_bytes(&out, root.as_bytes(), b"<run>");
    }
    out
}

/// `localise` applied to every string inside a JSON result.
fn localise_value(value: &mut Value, dir: &Path) {
    match value {
        Value::String(s) => {
            *s = String::from_utf8(localise(s.as_bytes(), dir)).expect("UTF-8 text");
        }
        Value::Array(items) => items.iter_mut().for_each(|v| localise_value(v, dir)),
        Value::Object(fields) => fields.values_mut().for_each(|v| localise_value(v, dir)),
        _ => {}
    }
}

static SCRATCH: AtomicUsize = AtomicUsize::new(0);

fn scratch(case: &Value) -> PathBuf {
    let n = SCRATCH.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("payday-parity-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, data) in case["files"].as_object().unwrap() {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, file_bytes(data)).unwrap();
    }
    dir
}

/// Every file under `dir`, as `/`-separated relative names.
fn files_under(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path
                    .strip_prefix(dir)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push(rel);
            }
        }
    }
    out.sort();
    out
}

/// Verify the current producer before reconstructing the original report bytes.
fn frozen_report(report: &str) -> String {
    let marker = format!("payday-super-checker {VERSION},");
    assert_eq!(report.matches(&marker).count(), 1, "report producer");
    report.replacen(&marker, "payday-super-checker 1.0.0,", 1)
}

/// Each companion must cite the digest of the actual report, including its BOM.
fn frozen_companion(report: &str, text: &str) -> String {
    let digest = hex(&Sha256::digest(report.as_bytes()));
    assert!(text.contains(&digest), "missing report digest");
    let frozen = hex(&Sha256::digest(frozen_report(report).as_bytes()));
    let text = text.replace(&digest, &frozen);
    if text.contains("Producer NOTE: payday-super-checker ") {
        frozen_report(&text)
    } else {
        text
    }
}

fn freeze_output(command: &str, result: &mut Value) {
    let Some(ok) = result.get_mut("ok") else {
        return;
    };
    match command {
        "render-csv" => *ok = json!(frozen_report(ok.as_str().unwrap())),
        "build-evidence-pack" => {
            let (first, files) = ok.as_array_mut().unwrap().split_first_mut().unwrap();
            assert_eq!(first[0], "report.csv");
            let report = first[1].as_str().unwrap();
            for file in files {
                file[1] = json!(frozen_companion(report, file[1].as_str().unwrap()));
            }
            first[1] = json!(frozen_report(report));
        }
        _ => {}
    }
}

fn frozen_file(dir: &Path, name: &str, written: &Value, data: Vec<u8>) -> Vec<u8> {
    if name.ends_with(".csv")
        && let Ok(csv) = std::str::from_utf8(&data)
        && csv.contains("\"payday-super-checker ")
    {
        return frozen_report(csv).into_bytes();
    }
    if let Some((folder, _)) = name.rsplit_once('/') {
        let report = format!("{folder}/report.csv");
        if written.get(&report).is_some() && name != report {
            let csv = std::fs::read_to_string(dir.join(report)).unwrap();
            return frozen_companion(&csv, std::str::from_utf8(&data).unwrap()).into_bytes();
        }
    }
    data
}

/// The folder after a run: the files it wrote or changed, as the corpus
/// fingerprints them, the inputs it left alone, and nothing else.
fn written_ok(dir: &Path, case: &Value) -> Result<(), String> {
    let mut expected: Vec<String> = case["written"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    for name in case["unchanged"].as_array().unwrap() {
        let name = name.as_str().unwrap();
        let data = std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
        if data != file_bytes(&case["files"][name]) {
            return Err(format!("{name} was changed"));
        }
        expected.push(name.to_string());
    }
    expected.sort();
    let found = files_under(dir);
    if found != expected {
        return Err(format!(
            "files after the run: {found:?}, expected {expected:?}"
        ));
    }
    for (name, want) in case["written"].as_object().unwrap() {
        let data = std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
        let data = frozen_file(dir, name, &case["written"], data);
        let data = localise(&data, dir);
        let ok = want["fnv"].as_str() == Some(fnv(&data).as_str())
            && want["len"].as_u64() == Some(data.len() as u64);
        if !ok {
            return Err(format!(
                "{name} differs: {}",
                String::from_utf8_lossy(&data)
            ));
        }
    }
    Ok(())
}

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_payday-super-check"))
}

fn lf(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec())
        .expect("UTF-8 output")
        .replace("\r\n", "\n")
}

/// Only the missing-date notice follows the clock; every other byte stays frozen.
fn matches_stderr(actual: &str, expected: &Value, before: &str, after: &str) -> bool {
    const PREFIX: &str = "note: --as-at not supplied; assuming ";
    const SUFFIX: &str = " from this machine's clock, which may not be today's date in Australia. Pass --as-at explicitly in scheduled runs.\n";
    let Some((date, rest)) = expected
        .as_str()
        .and_then(|text| text.strip_prefix(PREFIX))
        .and_then(|text| text.split_once(SUFFIX))
    else {
        return matches_text(actual, expected);
    };
    assert!(jiff::civil::Date::strptime("%Y-%m-%d", date).is_ok());
    [before, after]
        .iter()
        .any(|day| actual == format!("{PREFIX}{day}{SUFFIX}{rest}"))
}

#[test]
fn clock_notice_keeps_the_date_and_every_other_byte_checked() {
    let notice = |date| {
        format!(
            "note: --as-at not supplied; assuming {date} from this machine's clock, which may not be today's date in Australia. Pass --as-at explicitly in scheduled runs.\nerror: file not found: -x.csv\n"
        )
    };
    let expected = json!(notice("2026-10-20"));
    for day in ["2032-01-01", "2032-01-02"] {
        assert!(matches_stderr(
            &notice(day),
            &expected,
            "2032-01-01",
            "2032-01-02"
        ));
    }
    for day in ["2026-10-20", "2032-01-03"] {
        assert!(!matches_stderr(
            &notice(day),
            &expected,
            "2032-01-01",
            "2032-01-02"
        ));
    }
    assert!(!matches_stderr(
        &notice("2032-01-01").replace("-x.csv", "other.csv"),
        &expected,
        "2032-01-01",
        "2032-01-02"
    ));
    assert!(!matches_stderr(
        "error: date 2032-01-01\n",
        &json!("error: date 2026-10-20\n"),
        "2032-01-01",
        "2032-01-02"
    ));
}

#[expect(
    clippy::too_many_lines,
    reason = "table-driven parity test preserving end-to-end fixture assertions"
)]
fn check(case: &Value) -> Option<String> {
    if windows_only(case) {
        return None;
    }
    let expected = &case["expected"];
    if case["kind"] == "api" {
        let command = case["command"].as_str().unwrap();
        // A case that names a path runs in its own folder, never this crate's.
        let input = &case["input"];
        let names_a_path = ["path", "mapping_file", "payroll", "super", "output"]
            .iter()
            .any(|key| input[*key].is_string())
            || input["calendar"]["override_path"].is_string();
        let no_files = case["files"].as_object().unwrap().is_empty()
            && case["written"].as_object().unwrap().is_empty()
            && !names_a_path;
        let (mut actual, written) = if no_files {
            let result = api::evaluate(command, &case["input"]);
            (
                match result {
                    Ok(v) => json!({ "ok": v }),
                    Err(m) => json!({ "error": m }),
                },
                Ok(()),
            )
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
            let written = written_ok(&dir, case);
            let mut value = if out.status.code() == Some(0) {
                json!({"ok": serde_json::from_slice::<Value>(&out.stdout).unwrap()})
            } else {
                assert_eq!(out.status.code(), Some(2), "an API refusal exits 2");
                let err = lf(&out.stderr);
                json!({"error": err.strip_prefix("error: ").unwrap().strip_suffix('\n').unwrap()})
            };
            localise_value(&mut value, &dir);
            let _ = std::fs::remove_dir_all(&dir);
            (value, written)
        };
        freeze_output(command, &mut actual);
        let text = native(&actual.to_string());
        let want = native(&expected.to_string());
        let ok = match expected.get("fnv") {
            Some(_) => matches_text(&actual.to_string(), expected),
            None => text == want,
        };
        return match (ok, written) {
            (true, Ok(())) => None,
            (_, written) => Some(format!(
                "{} {command} {}\n  expected {want}\n  actual   {text}\n  files {written:?}",
                case["test"],
                case["input"]
                    .to_string()
                    .chars()
                    .take(300)
                    .collect::<String>()
            )),
        };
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
    let env = case["env"].as_object().unwrap();
    if env.contains_key("FORCE_COLOR") && !env.contains_key("PYTHON_COLORS") {
        command.env_remove("PYTHON_COLORS");
    }
    for (key, value) in env {
        command.env(key, value.as_str().unwrap());
    }
    let before = jiff::ZonedDateTime::now().date().to_string();
    let out = command.output().unwrap();
    let after = jiff::ZonedDateTime::now().date().to_string();
    let written = written_ok(&dir, case);
    let (stdout, stderr) = (
        lf(&localise(&out.stdout, &dir)),
        lf(&localise(&out.stderr, &dir)),
    );
    let _ = std::fs::remove_dir_all(&dir);
    // Only the top-level help acquired a licence notice after the Python capture.
    let help_notice = "\n\
        Copyright 2026 Ryan Duguid. No warranty.\n\
        AGPL-3.0-or-later with additional terms (see NOTICE).\n\
        Licence: https://github.com/ryanduguid/australian-accounting/blob/main/packages/payday-super-checker/LICENSE\n";
    let legacy_stdout = if expected["stdout"].as_str().is_some_and(|text| {
        text.starts_with("usage: payday-super-check [-h]")
            || text.starts_with("\x1b[1;34musage: \x1b[0m\x1b[1;35mpayday-super-check\x1b[0m")
    }) {
        stdout.strip_suffix(help_notice)
    } else {
        Some(stdout.as_str())
    };
    let ok = out.status.code() == expected["code"].as_i64().map(|c| c as i32)
        && legacy_stdout.is_some_and(|text| matches_text(text, &expected["stdout"]))
        && matches_stderr(&stderr, &expected["stderr"], &before, &after)
        && written.is_ok();
    (!ok).then(|| {
        format!(
            "{} {:?}\n  expected {expected}\n  actual   {:?} {stdout:?} {stderr:?}\n  files {written:?}",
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
    for name in ["import", "review-pack", "evidence-pack"] {
        assert!(
            cases
                .iter()
                .any(|c| c["kind"] == "cli" && c["args"][0] == name),
            "{name} has no run"
        );
    }
    assert!(
        cases
            .iter()
            .any(|c| c["kind"] == "cli"
                && c["args"][0].as_str().is_some_and(|a| a.ends_with(".csv"))),
        "the check has no run"
    );
}
