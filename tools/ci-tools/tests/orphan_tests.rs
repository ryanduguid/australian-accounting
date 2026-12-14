// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools orphan-tests`, with the cases of the Python check it replaced
//! (tests/test_orphan_tests.py): every test file and crate runs in some
//! workflow step.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use ci_tools::orphans::{self, Stop};
use common::{Closed, repo};
use regex::Regex;
use tempfile::TempDir;

#[path = "orphan_tests/commands.rs"]
mod commands;
#[path = "orphan_tests/failures.rs"]
mod failures;
#[path = "orphan_tests/grammar.rs"]
mod grammar;
#[path = "orphan_tests/steps.rs"]
mod steps;
#[path = "orphan_tests/workflows.rs"]
mod workflows;

const CALLER: &str = r#"name: ci
on:
  pull_request:
jobs:
  python:
    runs-on: ubuntu-latest
    defaults:
      run:
        working-directory: app
    steps:
      - uses: actions/checkout@0000000000000000000000000000000000000000 # v1
      - run: uv run --locked --extra dev pytest -q --cov=app  # NOSONAR: a trailing comment
  rust:
    strategy:
      fail-fast: false
      matrix:
        include:
          - crate: covered
          - crate: second
    uses: ./.github/workflows/rust.yml
    with:
      package: ${{ matrix.crate }}
  tool:
    runs-on: ubuntu-latest
    steps:
      - name: Test the tool
        working-directory: tools/tool
        run: |
          # npm test runs package.json's test script.
          cargo +1.99 test --locked
          npm test
"#;
const CALLED: &str = r#"name: rust
on:
  workflow_call:
    inputs:
      package:
        description: >-
          The crate directory under root.
        type: string
        required: true
      root:
        type: string
        default: crates
jobs:
  check:
    runs-on: ubuntu-latest
    defaults:
      run:
        working-directory: ${{ inputs.root }}/${{ inputs.package }}
    steps:
      - run: cargo test --locked
      - if: runner.os == 'Linux' && (inputs.package == 'covered' || inputs.package == 'elsewhere')
        run: >-
          cargo test
          --manifest-path wasm/Cargo.toml --locked
"#;
const CI: &str = ".github/workflows/ci.yml";
const RUST: &str = ".github/workflows/rust.yml";
const PACKAGE: &str =
    r#"{"scripts": {"test": "node --test --test-concurrency=1 tests/runtime.test.mjs"}}"#;
const PYPROJECT: &str =
    "[tool.pytest.ini_options]\ntestpaths = [\"tests\"]\npython_files = [\"test_*.py\"]\n";
/// What the fixture leaves unrun, each for the reason the first test gives.
const UNRUN: [&str; 4] = [
    "app/scripts/test_outside.py",
    "app/tests/helper_test.py",
    "crates/second/wasm",
    "crates/unlisted",
];
const TOOL_TEST: &str = "          cargo +1.99 test --locked\n";
const CONDITION: &str =
    "runner.os == 'Linux' && (inputs.package == 'covered' || inputs.package == 'elsewhere')";
const PYTEST: &str = "pytest -q --cov=app";
const LINUX: &str = "    runs-on: ubuntu-latest\n";
/// A job for others to need.
const SETUP: &str = "  setup:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ready\n";
const STEP_IF: &str = "      - if: runner.os == 'Linux' && (inputs.package == 'covered' || inputs.package == 'elsewhere')\n";
/// The called job on 2 runners, each with its own tier.
const TIERS: &str = "    runs-on: ${{ matrix.os }}\n    strategy:\n      matrix:\n        include:\n          - os: ubuntu-latest\n            tier: full\n          - os: windows-latest\n            tier: quick\n";
const TOOL_SCRIPT: &str = "        run: |\n          # npm test runs package.json's test script.\n          cargo +1.99 test --locked\n          npm test\n";

type Files = BTreeMap<String, String>;

fn fixture() -> Files {
    [
        (CI, CALLER),
        (RUST, CALLED),
        ("app/pyproject.toml", PYPROJECT),
        ("app/tests/test_covered.py", ""),
        ("app/tests/helper_test.py", ""),
        ("app/scripts/test_outside.py", ""),
        ("crates/covered/Cargo.toml", ""),
        ("crates/covered/wasm/Cargo.toml", ""),
        ("crates/second/Cargo.toml", ""),
        ("crates/second/wasm/Cargo.toml", ""),
        ("crates/unlisted/Cargo.toml", ""),
        ("tools/tool/Cargo.toml", ""),
        ("tools/tool/package.json", PACKAGE),
        ("tools/tool/tests/runtime.test.mjs", ""),
        ("tools/kept/Cargo.toml", ""),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_owned(), text.to_owned()))
    .collect()
}

fn setup_run() -> String {
    SETUP.replace(
        "    runs-on:",
        "    outputs:\n      run: ${{ steps.select.outputs.run }}\n    runs-on:",
    )
}

/// `text` with `from` replaced, which must be there.
fn swap(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from:?} is not in the fixture");
    text.replace(from, to)
}

fn with(changes: &[(&str, String)]) -> Files {
    let mut files = fixture();
    files.extend(
        changes
            .iter()
            .map(|(path, text)| ((*path).to_owned(), text.clone())),
    );
    files
}

fn write(root: &Path, files: &Files) {
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

fn check(files: &Files, allowed: &[(&str, &str)]) -> Result<Vec<String>, Stop> {
    let scratch = TempDir::new().unwrap();
    write(scratch.path(), files);
    let listed: Vec<String> = files.keys().cloned().collect();
    let allowed = allowed
        .iter()
        .map(|(path, reason)| ((*path).to_owned(), (*reason).to_owned()))
        .collect();
    orphans::problems(scratch.path(), &listed, &allowed)
}

fn kept() -> [(&'static str, &'static str); 1] {
    [("tools/kept", "a fixture crate, built by hand")]
}

fn unrun(files: &Files) -> BTreeSet<String> {
    check(files, &kept())
        .unwrap()
        .iter()
        .map(|problem| {
            problem
                .split(": no workflow step runs")
                .next()
                .unwrap()
                .to_owned()
        })
        .collect()
}

fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

fn unrun_and(extra: &[&str]) -> BTreeSet<String> {
    set(&UNRUN).union(&set(extra)).cloned().collect()
}

#[test]
fn names_each_orphan_and_nothing_a_step_runs() {
    assert_eq!(
        check(&fixture(), &kept()).unwrap(),
        [
            // python_files leaves it out, although it is under testpaths.
            "app/scripts/test_outside.py: no workflow step runs this test file",
            "app/tests/helper_test.py: no workflow step runs this test file",
            // The step's condition names only the covered crate.
            "crates/second/wasm: no workflow step runs this crate",
            "crates/unlisted: no workflow step runs this crate",
        ]
    );
}

#[test]
fn a_crate_at_the_root_is_named_as_the_current_folder() {
    let files = with(&[("Cargo.toml", "[package]\nname = \"root\"\n".into())]);
    assert_eq!(unrun(&files), unrun_and(&["."]));
}

#[test]
fn blanks_after_a_key_read_as_no_value() {
    let spaced = swap(
        &swap(
            &swap(CALLER, "  pull_request:\n", "  pull_request:  \t\n"),
            "  python:\n",
            "  python:   \n",
        ),
        "    steps:\n",
        "    steps: \t \n",
    );
    assert_ne!(spaced, CALLER);
    assert_eq!(unrun(&with(&[(CI, spaced)])), unrun(&fixture()));
}

#[test]
fn allow_list_entries_must_still_apply() {
    let allowed = [
        ("crates/unlisted", ""),
        ("app/tests/test_gone.py", "removed"),
        ("app/tests/test_covered.py", "slow"),
        ("tools/kept", "a fixture crate"),
    ];
    let problems = check(&fixture(), &allowed).unwrap();
    for wanted in [
        "orphan_tests_allowed.txt: give crates/unlisted a reason",
        "orphan_tests_allowed.txt: app/tests/test_gone.py is not a test file or crate",
        "orphan_tests_allowed.txt: a workflow step runs app/tests/test_covered.py now; remove its entry",
    ] {
        assert!(problems.iter().any(|problem| problem == wanted), "{wanted}");
    }
    assert!(
        !problems
            .iter()
            .any(|problem| problem == "crates/unlisted: no workflow step runs this crate")
    );
}

const ODD: &str = ".github/workflows/odd.yml";

fn never(text: &str) -> String {
    swap(
        SETUP,
        "    runs-on:",
        &format!("    if: {text}\n    runs-on:"),
    )
}

#[test]
fn every_change_runs_the_check() {
    let workflow =
        std::fs::read_to_string(repo().join(".github/workflows/boundaries.yml")).unwrap();
    let job = Regex::new(r"(?ms)^  ci-tools:\n(.*?)^  \S").unwrap();
    let job = &job.captures(&workflow).unwrap()[1];
    assert!(job.contains("        working-directory: tools/ci-tools\n"));
    assert!(job.contains("run: cargo run --locked --quiet -- orphan-tests\n"));
    assert!(
        !workflow
            .split("\njobs:\n")
            .next()
            .unwrap()
            .contains("paths")
    );
}

#[test]
fn the_repository_passes_through_the_command() {
    let out = Command::new(env!("CARGO_BIN_EXE_ci-tools"))
        .arg("orphan-tests")
        .output()
        .unwrap();
    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).as_ref(),
            String::from_utf8_lossy(&out.stderr).as_ref()
        ),
        (
            Some(0),
            "Every test file and crate runs in a workflow step.\n",
            ""
        )
    );
}

#[test]
fn the_computed_matrices_are_read() {
    let crates = "name: crates\non: push\njobs:\n  rust:\n    runs-on: ubuntu-latest\n    strategy:\n      matrix: ${{ fromJSON(needs.crates.outputs.ci-matrix) }}\n    steps:\n      - working-directory: crates/unlisted\n        run: cargo test\n";
    let mut files = with(&[(ODD, crates.into())]);
    assert_eq!(
        check(&files, &[]),
        Err(Stop::Other(ci_tools::crates::Stop::Exit(
            "No Rust crates found; run from a checkout with packages/ and apps/".into()
        )))
    );
    files.insert(
        "packages/engine/Cargo.toml".into(),
        "[package]\nname = \"engine\"\n".into(),
    );
    files.insert("packages/engine/src/main.rs".into(), String::new());
    let found = check(&files, &kept()).unwrap();
    assert!(
        !found
            .iter()
            .any(|problem| problem.starts_with("crates/unlisted:")),
        "{found:?}"
    );
    assert!(found.contains(&"packages/engine: no workflow step runs this crate".to_owned()));
}

/// A git checkout of the fixture with this allow list, as the command reads one.
fn repository_of(files: &Files, allowed: &str) -> TempDir {
    let scratch = TempDir::new().unwrap();
    write(scratch.path(), files);
    write(
        scratch.path(),
        &[(orphans::ALLOWED.to_owned(), allowed.to_owned())].into(),
    );
    let git = |args: &[&str]| {
        assert!(
            Command::new("git")
                .args(args)
                .current_dir(scratch.path())
                .status()
                .unwrap()
                .success()
        );
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    scratch
}

fn run_on(root: &Path) -> (u8, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = orphans::run(root, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn the_command_prints_what_the_script_printed() {
    let allowed = "# A comment.\n\ncrates/unlisted\n  tools/kept   a fixture crate  \n";
    let checkout = repository_of(&fixture(), allowed);
    assert_eq!(
        run_on(checkout.path()),
        (
            1,
            String::new(),
            "app/scripts/test_outside.py: no workflow step runs this test file\n\
             app/tests/helper_test.py: no workflow step runs this test file\n\
             crates/second/wasm: no workflow step runs this crate\n\
             orphan_tests_allowed.txt: give crates/unlisted a reason\n\
             Run each in a workflow step, or list it in .github/ci/orphan_tests_allowed.txt with a reason.\n"
                .into()
        )
    );
    let clean = with(&[
        ("app/scripts/test_outside.py", String::new()),
        ("app/tests/helper_test.py", String::new()),
    ]);
    let allowed = "app/scripts/test_outside.py a script\napp/tests/helper_test.py a helper\n\
                   crates/second/wasm built by covered\ncrates/unlisted a fixture\ntools/kept a fixture\n";
    let checkout = repository_of(&clean, allowed);
    assert_eq!(
        run_on(checkout.path()),
        (
            0,
            "Every test file and crate runs in a workflow step.\n".into(),
            String::new()
        )
    );
    let mut err = Vec::new();
    assert_eq!(orphans::run(checkout.path(), &mut Closed, &mut err), 1);
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "ci-tools: stdout: closed\n"
    );
    let odd = repository_of(&with(&[(ODD, "jobs:\n  a: 'x\n".into())]), "");
    assert_eq!(
        run_on(odd.path()),
        (1, String::new(), ".github/workflows/odd.yml: line 3: a quoted scalar over several lines; the orphan test check needs updating\n".into())
    );
}

#[test]
fn the_command_needs_a_git_checkout() {
    let plain = TempDir::new().unwrap();
    let (code, out, err) = run_on(plain.path());
    assert_eq!((code, out.as_str()), (1, ""));
    // ExitStatus uses the host's wording for a non-zero exit.
    let status = Command::new("git")
        .arg("ls-files")
        .current_dir(plain.path())
        .output()
        .unwrap()
        .status;
    assert_eq!(status.code(), Some(128));
    assert_eq!(err, format!("ci-tools: git ls-files: {status}\n"));
    let (code, _, err) = run_on(&plain.path().join("missing"));
    assert_eq!(code, 1);
    assert!(err.starts_with("ci-tools: git ls-files: "), "{err}");
    let checkout = repository_of(&fixture(), "");
    std::fs::remove_file(checkout.path().join(orphans::ALLOWED)).unwrap();
    let (code, _, err) = run_on(checkout.path());
    assert_eq!(code, 1);
    assert!(
        err.starts_with("ci-tools: .github/ci/orphan_tests_allowed.txt: "),
        "{err}"
    );
    std::fs::remove_dir_all(checkout.path().join(".github/workflows")).unwrap();
    write(
        checkout.path(),
        &[(orphans::ALLOWED.to_owned(), String::new())].into(),
    );
    let (_, _, err) = run_on(checkout.path());
    assert!(err.starts_with("ci-tools: .github/workflows: "), "{err}");
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_utf8_fails() {
    use std::os::unix::ffi::OsStrExt;
    let checkout = repository_of(&fixture(), "");
    std::fs::write(
        checkout
            .path()
            .join(std::ffi::OsStr::from_bytes(b"\xff.txt")),
        "",
    )
    .unwrap();
    assert!(
        Command::new("git")
            .args(["add", "-A"])
            .current_dir(checkout.path())
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(
        run_on(checkout.path()),
        (
            1,
            String::new(),
            "ci-tools: git ls-files: a path is not UTF-8\n".into()
        )
    );
}
