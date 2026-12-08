// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools orphan-tests`, with the cases of the Python check it replaced
//! (tests/test_orphan_tests.py): every test file and crate runs in some
//! workflow step.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use ci_tools::orphans::{self, Stop};
use regex::Regex;
use tempfile::TempDir;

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
type Changes = Vec<(&'static str, String)>;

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

/// The fixture's cases: a name, the files changed and what is left unrun.
fn credit_cases() -> Vec<(&'static str, Files, BTreeSet<String>)> {
    let crates = ["crates/covered", "crates/covered/wasm", "crates/second"];
    let never = |text: &str| {
        swap(
            SETUP,
            "    runs-on:",
            &format!("    if: {text}\n    runs-on:"),
        )
    };
    vec![
        // A job runs only when the jobs it needs succeed.
        (
            "a caller that never runs",
            with(&[(
                CI,
                swap(
                    CALLER,
                    "  rust:\n",
                    &format!(
                        "{SETUP}  rust:\n    needs: setup\n    if: needs.setup.result == 'skipped'\n"
                    ),
                ),
            )]),
            unrun_and(&crates),
        ),
        (
            "a caller whose needed job never runs",
            with(&[(
                CI,
                swap(
                    CALLER,
                    "  rust:\n",
                    &format!(
                        "{SETUP}{}  rust:\n    needs: gate\n",
                        swap(
                            SETUP,
                            "  setup:\n",
                            "  gate:\n    needs: setup\n    if: needs.setup.result == 'skipped'\n"
                        )
                    ),
                ),
            )]),
            unrun_and(&crates),
        ),
        (
            "a needed job that never runs",
            with(&[(
                RUST,
                swap(
                    CALLED,
                    "  check:\n",
                    &format!(
                        "{}  check:\n    needs: setup\n",
                        never("inputs.package == 'neither'")
                    ),
                ),
            )]),
            unrun_and(&crates),
        ),
        (
            "a job needed by a needed job that never runs",
            with(&[(
                RUST,
                swap(
                    CALLED,
                    "  check:\n",
                    &format!(
                        "{}{}  check:\n    needs: middle\n",
                        never("inputs.package == 'neither'"),
                        swap(SETUP, "  setup:\n", "  middle:\n    needs: setup\n")
                    ),
                ),
            )]),
            unrun_and(&crates),
        ),
        (
            "input tests no call can pass",
            with(&[(
                RUST,
                swap(
                    CALLED,
                    CONDITION,
                    "inputs.package == 'covered' && inputs.package == 'second'",
                ),
            )]),
            unrun_and(&["crates/covered/wasm"]),
        ),
        (
            "2 runner systems at once",
            with(&[(
                RUST,
                swap(
                    CALLED,
                    CONDITION,
                    "runner.os == 'Linux' && runner.os == 'Windows' && (inputs.package == 'covered')",
                ),
            )]),
            unrun_and(&["crates/covered/wasm"]),
        ),
        (
            "a runner system the job does not use",
            with(&[(
                RUST,
                swap(
                    CALLED,
                    CONDITION,
                    "runner.os == 'Windows' && (inputs.package == 'covered')",
                ),
            )]),
            unrun_and(&["crates/covered/wasm"]),
        ),
        (
            "a runner system one matrix row uses",
            with(&[(
                RUST,
                swap(
                    &swap(CALLED, LINUX, TIERS),
                    CONDITION,
                    "runner.os == 'Windows' && (inputs.package == 'covered')",
                ),
            )]),
            set(&UNRUN),
        ),
        (
            "a needs output the job and step set apart",
            with(&[(
                RUST,
                swap(
                    &swap(
                        CALLED,
                        "  check:\n",
                        &format!(
                            "{}  check:\n    needs: setup\n    if: needs.setup.outputs.run == 'true'\n",
                            setup_run()
                        ),
                    ),
                    CONDITION,
                    &format!("needs.setup.outputs.run == 'false' && {CONDITION}"),
                ),
            )]),
            unrun_and(&["crates/covered/wasm"]),
        ),
        (
            "a needs output the job sets for the step",
            with(&[(
                RUST,
                swap(
                    &swap(
                        CALLED,
                        "  check:\n",
                        &format!(
                            "{}  check:\n    needs: setup\n    if: needs.setup.outputs.run == 'true'\n",
                            setup_run()
                        ),
                    ),
                    CONDITION,
                    &format!("needs.setup.outputs.run == 'true' && {CONDITION}"),
                ),
            )]),
            set(&UNRUN),
        ),
        // A literal block keeps its final line break, so no call passes 'covered'.
        (
            "an input from a literal block",
            with(&[(
                CI,
                swap(
                    CALLER,
                    "      package: ${{ matrix.crate }}\n",
                    "      package: |\n        covered\n",
                ),
            )]),
            unrun_and(&crates),
        ),
        // An empty keep block is its line breaks, so the input is not ''.
        (
            "an input from an empty keep block",
            with(&[
                (
                    CI,
                    swap(
                        CALLER,
                        "      package: ${{ matrix.crate }}\n",
                        "      package: ${{ matrix.crate }}\n      gate: |+\n\n",
                    ),
                ),
                (
                    RUST,
                    swap(
                        &swap(
                            CALLED,
                            "      root:\n",
                            "      gate:\n        type: string\n      root:\n",
                        ),
                        CONDITION,
                        &format!("inputs.gate == '' && {CONDITION}"),
                    ),
                ),
            ]),
            unrun_and(&["crates/covered/wasm"]),
        ),
        // A block that ends the file without a line break has none to keep.
        (
            "an input from a block at the end of the file",
            with(&[(
                CI,
                swap(
                    CALLER.split("  tool:\n").next().unwrap(),
                    "      package: ${{ matrix.crate }}\n",
                    "      package: |\n        covered",
                ),
            )]),
            unrun_and(&[
                "crates/second",
                "tools/tool",
                "tools/tool/tests/runtime.test.mjs",
            ]),
        ),
        // YAML reads '' between single quotes as one quote.
        (
            "a doubled single quote",
            with(&[(
                RUST,
                swap(CALLED, STEP_IF, "      - if: 'runner.os != ''Linux'''\n"),
            )]),
            unrun_and(&["crates/covered/wasm"]),
        ),
        // GitHub compares strings without regard to case, but keeps their spaces.
        (
            "an input in another case",
            with(&[(
                RUST,
                swap(
                    CALLED,
                    CONDITION,
                    "runner.os == 'Linux' && inputs.package != 'COVERED'",
                ),
            )]),
            set(&UNRUN)
                .difference(&set(&["crates/second/wasm"]))
                .cloned()
                .chain(["crates/covered/wasm".to_owned()])
                .collect(),
        ),
        (
            "an input with other spacing",
            with(&[
                (
                    CI,
                    swap(
                        CALLER,
                        "      package: ${{ matrix.crate }}\n",
                        "      package: ${{ matrix.crate }}\n      label: a b\n",
                    ),
                ),
                (
                    RUST,
                    swap(
                        &swap(
                            CALLED,
                            "      root:\n",
                            "      label:\n        type: string\n      root:\n",
                        ),
                        CONDITION,
                        &format!("inputs.label == 'a  b' && {CONDITION}"),
                    ),
                ),
            ]),
            unrun_and(&["crates/covered/wasm"]),
        ),
        // Bash deletes a backslash-newline.
        (
            "a command split over 2 lines",
            with(&[(
                CI,
                swap(
                    CALLER,
                    TOOL_TEST,
                    "          cargo +1.99 test --lock\\\n          ed\n",
                ),
            )]),
            set(&UNRUN),
        ),
        (
            "a coverage run with a floor",
            with(&[(
                CI,
                swap(
                    CALLER,
                    TOOL_TEST,
                    "          cargo llvm-cov --locked --fail-under-lines 80\n",
                ),
            )]),
            set(&UNRUN),
        ),
        // A report reads the last run and runs no tests.
        (
            "a coverage report alone",
            with(&[(
                CI,
                swap(
                    CALLER,
                    TOOL_TEST,
                    "          cargo llvm-cov report --lcov --output-path lcov.info\n",
                ),
            )]),
            unrun_and(&["tools/tool"]),
        ),
        // pytest skips these directories.
        (
            "a test file under a default norecursedirs name",
            with(&[("app/tests/build/test_built.py", String::new())]),
            unrun_and(&["app/tests/build/test_built.py"]),
        ),
        (
            "a test file in a virtual environment",
            with(&[
                ("app/tests/env/pyvenv.cfg", String::new()),
                ("app/tests/env/test_env.py", String::new()),
            ]),
            unrun_and(&["app/tests/env/test_env.py"]),
        ),
    ]
}

#[test]
fn credits_only_what_a_step_runs() {
    for (case, files, unrun_wanted) in credit_cases() {
        assert_eq!(unrun(&files), unrun_wanted, "{case}");
    }
}

/// The cases outside the grammar: a name, the files changed and a pattern the
/// message must hold.
fn grammar_cases() -> Vec<(&'static str, Files, String)> {
    let never = |text: &str| {
        swap(
            SETUP,
            "    runs-on:",
            &format!("    if: {text}\n    runs-on:"),
        )
    };
    let unused = |steps: &str| {
        format!("name: unused\non:\n  workflow_call:\njobs:\n  check:\n{LINUX}    steps:\n{steps}")
    };
    let cases: Vec<(&str, Changes, String)> = vec![
        ("an anchor", vec![(CI, swap(CALLER, "fail-fast: false", "fail-fast: &off false"))], "anchor".into()),
        (
            "a literal false",
            vec![(CI, swap(CALLER, "  rust:\n", "  rust:\n    if: ${{ false }}\n"))],
            "'false' is outside the condition grammar".into(),
        ),
        (
            "a disjunction beside an input test",
            vec![(RUST, swap(CALLED, CONDITION, "runner.os == 'Linux' || inputs.package == 'covered'"))],
            "outside the condition grammar".into(),
        ),
        (
            "a false term beside an input test",
            vec![(RUST, swap(CALLED, CONDITION, "false && inputs.package == 'covered'"))],
            "'false' is outside the condition grammar".into(),
        ),
        (
            "a matrix term",
            vec![(RUST, swap(&swap(CALLED, LINUX, TIERS), CONDITION, "runner.os == 'Windows' && matrix.tier == 'full' && (inputs.package == 'covered')"))],
            "outside the condition grammar".into(),
        ),
        (
            "a github term the job and step set apart",
            vec![(RUST, swap(
                &swap(CALLED, LINUX, &format!("    if: github.ref == 'refs/heads/main'\n{LINUX}")),
                CONDITION,
                &format!("github.ref != 'refs/heads/main' && {CONDITION}"),
            ))],
            "outside the condition grammar".into(),
        ),
        // A step's condition cannot fix an output: its job passes either way.
        (
            "a step output its job leaves open",
            vec![(RUST, swap(
                &swap(CALLED, "  check:\n", &format!("{}  check:\n    needs: setup\n", setup_run())),
                CONDITION,
                &format!("needs.setup.outputs.run == 'true' && {CONDITION}"),
            ))],
            "leaves open".into(),
        ),
        (
            "an output its job does not declare",
            vec![(RUST, swap(
                &swap(CALLED, "  check:\n", &format!("{SETUP}  check:\n    needs: setup\n")),
                CONDITION,
                &format!("needs.setup.outputs.run == 'true' && {CONDITION}"),
            ))],
            "does not declare".into(),
        ),
        (
            "an escape in a double-quoted condition",
            vec![(RUST, swap(CALLED, STEP_IF, "      - if: \"runner.os != 'Lin\\u0075x'\"\n"))],
            "an escape in a double-quoted scalar".into(),
        ),
        (
            "an escape in a double-quoted key",
            vec![(RUST, swap(CALLED, STEP_IF, "      - \"i\\u0066\": runner.os != 'Linux'\n"))],
            "an escape in a double-quoted scalar".into(),
        ),
        // Unset, the shell is PowerShell on Windows, where a failing native command fails
        // the step only if it is the last.
        (
            "several lines on Windows without shell: bash",
            vec![(RUST, swap(
                &swap(CALLED, LINUX, TIERS),
                "      - run: cargo test --locked\n",
                "      - run: |\n          cargo test --locked\n          cargo fmt --check\n",
            ))],
            "need shell: bash".into(),
        ),
        (
            "a needs output of a job it does not need",
            vec![(RUST, swap(CALLED, CONDITION, &format!("needs.setup.outputs.run == 'true' && {CONDITION}")))],
            "a job it does not need".into(),
        ),
        (
            "a needed job's condition outside the grammar",
            vec![(RUST, swap(CALLED, "  check:\n", &format!("{}  check:\n    needs: setup\n", never("github.ref == 'refs/heads/main'"))))],
            "outside the condition grammar".into(),
        ),
        (
            "a needed job that may fail",
            vec![(RUST, swap(CALLED, "  check:\n", &format!(
                "{}  check:\n    needs: setup\n",
                swap(SETUP, "    runs-on:", "    continue-on-error: true\n    runs-on:")
            )))],
            "job setup: continue-on-error".into(),
        ),
        (
            "a test job that may fail",
            vec![(RUST, swap(CALLED, LINUX, &format!("{LINUX}    continue-on-error: true\n")))],
            "job check: continue-on-error".into(),
        ),
        (
            "a needed job that is not there",
            vec![(RUST, swap(CALLED, "  check:\n", "  check:\n    needs: setup\n"))],
            "'setup', which is not a job".into(),
        ),
        (
            "a needs list outside the grammar",
            vec![(RUST, swap(CALLED, "  check:\n", &format!("{}  check:\n    needs:\n      - setup: x\n", never("inputs.package == 'neither'"))))],
            "needs .* is outside the grammar".into(),
        ),
        (
            "a test step that may fail",
            vec![(CI, swap(
                CALLER,
                "        working-directory: tools/tool\n",
                "        working-directory: tools/tool\n        continue-on-error: ${{ matrix.experimental }}\n",
            ))],
            "step 1: continue-on-error".into(),
        ),
        (
            "a call from a workflow nothing calls",
            vec![(".github/workflows/nested.yml", "name: nested\non:\n  workflow_call:\njobs:\n  rust:\n    uses: ./.github/workflows/rust.yml\n    with:\n      package: unlisted\n".into())],
            "a reusable workflow's call".into(),
        ),
        // GitHub compares a boolean with a string as numbers.
        (
            "a boolean input",
            vec![
                (CI, swap(CALLER, "      package: ${{ matrix.crate }}\n", "      package: ${{ matrix.crate }}\n      quick: true\n")),
                (RUST, swap(
                    &swap(CALLED, "      root:\n", "      quick:\n        type: boolean\n      root:\n"),
                    CONDITION,
                    &format!("inputs.quick == 'true' && {CONDITION}"),
                )),
            ],
            "without a known inputs.quick".into(),
        ),
        (
            "a self-hosted runner",
            vec![(RUST, swap(CALLED, LINUX, "    runs-on: ubuntu-custom\n"))],
            "without a known runner.os".into(),
        ),
        (
            "an excluded row",
            vec![(RUST, swap(
                CALLED,
                LINUX,
                "    runs-on: ${{ matrix.os }}\n    strategy:\n      matrix:\n        os: [ubuntu-latest, windows-latest]\n        exclude: [{os: ubuntu-latest}]\n",
            ))],
            "outside the matrix grammar".into(),
        ),
        (
            "another shell",
            vec![(CI, swap(CALLER, "        working-directory: tools/tool\n", "        working-directory: tools/tool\n        shell: python\n"))],
            "shell 'python' is outside the step grammar".into(),
        ),
        ("a directory change", vec![(CI, swap(CALLER, "          npm test\n", "          cd .. && npm test\n"))], "outside the step grammar".into()),
        (
            "an unresolved directory",
            vec![(CI, swap(CALLER, "working-directory: tools/tool", "working-directory: ${{ matrix.tool }}"))],
            "cannot resolve the working directory".into(),
        ),
        (
            "a heredoc",
            vec![(CI, swap(CALLER, TOOL_TEST, "          cat > notes.txt <<'EOF'\n          cargo test\n          EOF\n"))],
            "outside the step grammar".into(),
        ),
        (
            "a condition in the script",
            vec![(CI, swap(CALLER, TOOL_TEST, "          if false; then cargo +1.99 test --locked; fi\n"))],
            "outside the step grammar".into(),
        ),
        ("a short-circuit", vec![(CI, swap(CALLER, TOOL_TEST, "          false && cargo +1.99 test --locked\n"))], "outside the step grammar".into()),
        (
            "a short-circuit into a subshell",
            vec![(CI, swap(CALLER, TOOL_TEST, "          false&&(cargo +1.99 test --locked)\n"))],
            "outside the step grammar".into(),
        ),
        (
            "a function that is never called",
            vec![(CI, swap(CALLER, TOOL_TEST, "          f ( ) { cargo +1.99 test --locked; }\n"))],
            "outside the step grammar".into(),
        ),
        (
            "quoted shell punctuation",
            vec![(CI, swap(CALLER, TOOL_TEST, &format!("          printf '%s\\n' '()'\n{TOOL_TEST}")))],
            "outside the step grammar".into(),
        ),
        (
            "a substitution that only prints",
            vec![(CI, swap(CALLER, TOOL_TEST, "          echo \"$(echo \"; cargo test; \")\"\n"))],
            "outside the step grammar".into(),
        ),
        (
            "a build without the tests",
            vec![(CI, swap(CALLER, TOOL_TEST, "          cargo +1.99 test --locked --no-run\n"))],
            "outside the step grammar".into(),
        ),
        (
            "a build split over 2 lines",
            vec![(CI, swap(CALLER, TOOL_TEST, "          cargo +1.99 test --locked --no-\\\n          run\n"))],
            regex::escape("'cargo +1.99 test --locked --no-run' is outside the step grammar"),
        ),
        ("another package", vec![(CI, swap(CALLER, TOOL_TEST, "          cargo +1.99 test --locked -p other\n"))], "outside the step grammar".into()),
        // Only cargo llvm-cov takes a coverage floor.
        (
            "a coverage floor on cargo test",
            vec![(CI, swap(CALLER, TOOL_TEST, "          cargo +1.99 test --locked --fail-under-lines 0\n"))],
            "outside the step grammar".into(),
        ),
        (
            "an unreadable script behind a false condition",
            vec![(RUST, swap(
                &swap(CALLED, CONDITION, "runner.os != 'Linux'"),
                "          cargo test\n          --manifest-path wasm/Cargo.toml --locked\n",
                "          false && cargo test\n",
            ))],
            "outside the step grammar".into(),
        ),
        (
            "an unreadable npm script behind a false condition",
            vec![
                (CI, swap(CALLER, "      - name: Test the tool\n", "      - name: Test the tool\n        if: runner.os != 'Linux'\n")),
                ("tools/tool/package.json", swap(PACKAGE, "tests/runtime.test.mjs", "tests/*.test.mjs")),
            ],
            "outside the step grammar".into(),
        ),
        (
            "an unreadable script in a workflow nothing calls",
            vec![(".github/workflows/unused.yml", unused("      - run: false && cargo test\n"))],
            "outside the step grammar".into(),
        ),
        (
            "an npm script in a workflow nothing calls",
            vec![
                (".github/workflows/unused.yml", unused("      - working-directory: tools/unused\n        run: npm test\n")),
                ("tools/unused/package.json", r#"{"scripts": {"test": "false && cargo test"}}"#.into()),
            ],
            "outside the step grammar".into(),
        ),
        (
            "a workflow nothing calls whose steps need inputs",
            vec![(".github/workflows/unused.yml", unused("      - working-directory: ${{ inputs.dir }}\n        run: cargo test --locked\n"))],
            "cannot resolve the working directory".into(),
        ),
        // A folded scalar keeps the line breaks around a deeper line and at an empty one.
        (
            "a deeper line in a folded script",
            vec![(CI, swap(CALLER, TOOL_SCRIPT, "        run: >-\n          npm run\n            test\n"))],
            "'npm run' is outside the step grammar".into(),
        ),
        (
            "an empty line in a folded script",
            vec![(CI, swap(CALLER, TOOL_SCRIPT, "        run: >-\n          cargo +1.99 test\n\n          --locked\n"))],
            "'--locked' is outside the step grammar".into(),
        ),
        // Bash reads one comment line; splitlines() would read a command after it.
        (
            "a line separator YAML does not break at",
            vec![(CI, swap(CALLER, TOOL_SCRIPT, "        run: |\n          # npm test runs package.json's test script.\u{2028}          npm test\n"))],
            "whitespace other than space and tab".into(),
        ),
        // Bash passes a no-break space inside a word; str.split() would split there.
        (
            "a no-break space in a test step",
            vec![(CI, swap(CALLER, "          npm test\n", "          npm\u{a0}test\n"))],
            "whitespace other than space and tab".into(),
        ),
        // YAML keeps a trailing no-break space in a plain scalar, and npm looks up
        // a script named with it.
        (
            "a no-break space ending a plain scalar",
            vec![(CI, swap(CALLER, TOOL_SCRIPT, "        run: npm run test\u{a0}\n"))],
            "whitespace other than space and tab".into(),
        ),
        (
            "a line separator in an npm script",
            vec![("tools/tool/package.json", swap(PACKAGE, "--test-concurrency=1 tests/", "--test-concurrency=1\\u2028tests/"))],
            regex::escape("(one command)"),
        ),
        // npm's shell carries on after a failing command.
        (
            "an npm script of 2 commands",
            vec![("tools/tool/package.json", swap(PACKAGE, "tests/runtime.test.mjs", "tests/runtime.test.mjs\\ncargo fmt"))],
            regex::escape("(one command)"),
        ),
        (
            "an npm pretest script",
            vec![("tools/tool/package.json", swap(PACKAGE, r#"{"scripts": {"#, r#"{"scripts": {"pretest": "exit 0", "#))],
            "pretest".into(),
        ),
        (
            "another fuzz directory",
            vec![(CI, swap(CALLER, TOOL_TEST, "          cargo +1.99 fuzz run --fuzz-dir other\n"))],
            "outside the step grammar".into(),
        ),
        (
            "a unittest filter",
            vec![(CI, swap(CALLER, TOOL_TEST, "          python -m unittest -kx.py tests/test_a.py\n"))],
            "outside the step grammar".into(),
        ),
        ("a keyword filter", vec![(CI, swap(CALLER, PYTEST, "pytest -q -k covered --cov=app"))], "'-k' is outside".into()),
        (
            "a cargo runner in env",
            vec![(CI, swap(
                CALLER,
                "  tool:\n    runs-on: ubuntu-latest\n",
                "  tool:\n    runs-on: ubuntu-latest\n    env:\n      CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER: echo\n",
            ))],
            regex::escape("env ['CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER'] is outside"),
        ),
        (
            "a keyword filter in PYTEST_ADDOPTS",
            vec![(CI, swap(CALLER, "        working-directory: app\n", "        working-directory: app\n    env:\n      PYTEST_ADDOPTS: -k covered\n"))],
            "'-k' is outside".into(),
        ),
        (
            "an ignored path in addopts",
            vec![("app/pyproject.toml", format!("{PYPROJECT}addopts = \"--ignore=tests/test_covered.py\"\n"))],
            "'--ignore=tests/test_covered.py' is outside".into(),
        ),
        ("pytest without its pyproject table", vec![("app/pyproject.toml", "[project]\nname = \"app\"\n".into())], "pytest table".into()),
        // pytest reads pytest.toml first, and a parent directory's settings without a table.
        ("a pytest.toml beside the table", vec![("app/pytest.toml", "[pytest]\n".into())], "pytest table".into()),
        ("an empty pytest table", vec![("app/pyproject.toml", "[tool.pytest]\n".into())], "pytest table".into()),
        (
            "a norecursedirs setting",
            vec![("app/pyproject.toml", format!("{PYPROJECT}norecursedirs = [\"skip\"]\n"))],
            "pytest setting 'norecursedirs'".into(),
        ),
        (
            "a python_files pattern with a directory",
            vec![("app/pyproject.toml", swap(PYPROJECT, "\"test_*.py\"", "\"tests/test_*.py\""))],
            "python_files pattern 'tests/test_\\*.py'".into(),
        ),
        (
            "a recursive glob",
            vec![("tools/tool/package.json", swap(PACKAGE, "tests/runtime.test.mjs", "tests/**/*.test.mjs"))],
            "outside the step grammar".into(),
        ),
    ];
    cases
        .into_iter()
        .map(|(case, changes, message)| (case, with(&changes), message))
        .collect()
}

#[test]
fn stops_outside_the_grammar() {
    for (case, files, message) in grammar_cases() {
        match check(&files, &[]) {
            Err(Stop::Unreadable(why)) => {
                assert!(
                    Regex::new(&message).unwrap().is_match(&why),
                    "{case}: {why}"
                );
            }
            other => panic!("{case}: {other:?}"),
        }
    }
}

fn repository() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_change_runs_the_check() {
    let workflow =
        std::fs::read_to_string(repository().join(".github/workflows/boundaries.yml")).unwrap();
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

// Beyond the Python check's own cases: the rest of the YAML reader, the step
// and condition grammars and the files a step reads.

const ODD: &str = ".github/workflows/odd.yml";

/// More input outside the grammar: a name, the files changed and a pattern the
/// message must hold.
fn more_grammar_cases() -> Vec<(&'static str, Files, String)> {
    let job = |steps: &str| format!("on: push\njobs:\n  odd:\n{LINUX}    steps:\n{steps}");
    let cases: Vec<(&str, Changes, &str)> = vec![
        (
            "a deeper key after a mapping",
            vec![(ODD, "jobs:\n  a: 1\n    b: 2\n".into())],
            "line 3: unexpected indentation",
        ),
        (
            "a deeper item after a list",
            vec![(ODD, "jobs:\n  a:\n    - x\n      - y\n".into())],
            "line 4: unexpected indentation",
        ),
        (
            "a quoted scalar left open",
            vec![(ODD, "jobs:\n  a: 'x\n".into())],
            "a quoted scalar over several lines",
        ),
        (
            "a block scalar with an indentation indicator",
            vec![(ODD, "jobs:\n  a: |2\n    x\n".into())],
            "a block scalar indicator",
        ),
        (
            "a line that is not a key",
            vec![(ODD, "jobs:\n  a b\n".into())],
            "line 2: not a key",
        ),
        (
            "an empty workflow",
            vec![(ODD, String::new())],
            "odd.yml: no jobs mapping",
        ),
        (
            "a workflow without jobs",
            vec![(ODD, "name: odd\njobs: none\n".into())],
            "odd.yml: no jobs mapping",
        ),
        (
            "a condition that is a list",
            vec![(RUST, swap(CALLED, STEP_IF, "      - if:\n          - a\n"))],
            "\"\\['a'\\]\" is outside the condition grammar",
        ),
        (
            "a shell that is a mapping",
            vec![(
                ODD,
                job("      - shell:\n          a: b\n        run: cargo test\n"),
            )],
            "shell \\{'a': 'b'\\} is outside",
        ),
        (
            "an empty shell for the workflow",
            vec![(
                ODD,
                format!(
                    "on: push\ndefaults:\n  run:\n    shell: ''\njobs:\n  odd:\n{LINUX}    steps:\n      - run: cargo test\n"
                ),
            )],
            "shell '' is outside",
        ),
        (
            "an env that is a list",
            vec![(
                ODD,
                job("      - env:\n          - A\n        run: cargo test\n"),
            )],
            "env \\['A'\\] is outside",
        ),
        (
            "an env with 2 names outside the list",
            vec![(
                ODD,
                job("      - env:\n          B: 1\n          A: 2\n        run: cargo test\n"),
            )],
            "env \\['A', 'B'\\] is outside",
        ),
        (
            "an env that is text",
            vec![(ODD, job("      - env: A=1\n        run: cargo test\n"))],
            "env 'A=1' is outside",
        ),
        (
            "needs as a mapping",
            vec![(
                RUST,
                swap(CALLED, "  check:\n", "  check:\n    needs:\n      a: b\n"),
            )],
            "needs \\{'a': 'b'\\} is outside the grammar",
        ),
        (
            "an include row with a list",
            vec![(
                CI,
                swap(
                    CALLER,
                    "          - crate: second\n",
                    "          - crate:\n              - second\n",
                ),
            )],
            "outside the matrix grammar",
        ),
        (
            "an include row that is not a mapping",
            vec![(
                CI,
                swap(
                    CALLER,
                    "          - crate: second\n",
                    "          - second\n",
                ),
            )],
            "outside the matrix grammar",
        ),
        (
            "an include that is not a list",
            vec![(
                CI,
                swap(
                    CALLER,
                    "        include:\n          - crate: covered\n          - crate: second\n",
                    "        include: covered\n",
                ),
            )],
            "outside the matrix grammar",
        ),
        (
            "an axis that is not a list",
            vec![(
                RUST,
                swap(
                    CALLED,
                    LINUX,
                    "    strategy:\n      matrix:\n        os: ubuntu-latest\n    runs-on: ubuntu-latest\n",
                ),
            )],
            "outside the matrix grammar",
        ),
        (
            "pytest without a pyproject",
            vec![(
                CI,
                swap(
                    CALLER,
                    "working-directory: app\n",
                    "working-directory: nowhere\n",
                ),
            )],
            "pytest in nowhere must read",
        ),
        (
            "PYTEST_ADDOPTS from another expression",
            vec![(
                CI,
                swap(
                    CALLER,
                    "        working-directory: app\n",
                    "        working-directory: app\n    env:\n      PYTEST_ADDOPTS: ${{ github.event_name }}\n",
                ),
            )],
            "PYTEST_ADDOPTS '\\$\\{\\{ github.event_name \\}\\}' is outside",
        ),
        (
            "a runner that is a list",
            vec![(
                RUST,
                swap(CALLED, LINUX, "    runs-on:\n      - ubuntu-latest\n"),
            )],
            "without a known runner.os",
        ),
        (
            "a runner in brackets",
            vec![(RUST, swap(CALLED, LINUX, "    runs-on: [ubuntu-latest]\n"))],
            "without a known runner.os",
        ),
    ];
    cases
        .into_iter()
        .map(|(case, changes, message)| (case, with(&changes), message.to_owned()))
        .collect()
}

#[test]
fn stops_on_more_input_outside_the_grammar() {
    for (case, files, message) in more_grammar_cases() {
        match check(&files, &[]) {
            Err(Stop::Unreadable(why)) => {
                assert!(
                    Regex::new(&message).unwrap().is_match(&why),
                    "{case}: {why}"
                );
            }
            other => panic!("{case}: {other:?}"),
        }
    }
}

/// Input the Python check failed on with a traceback (or its recursion
/// limit): a name, the files changed and the start of the one line.
fn failing_cases() -> Vec<(&'static str, Files, &'static str)> {
    let package = "tools/tool/package.json";
    let cases: Vec<(&str, Changes, &str)> = vec![
        (
            "needs in a loop",
            vec![(
                RUST,
                swap(
                    CALLED,
                    "  check:\n",
                    &format!(
                        "{}  check:\n    needs: setup\n",
                        swap(SETUP, "    runs-on:", "    needs: check\n    runs-on:")
                    ),
                ),
            )],
            ".github/workflows/rust.yml job setup: its needs form a loop",
        ),
        (
            "an npm script that runs itself",
            vec![(package, r#"{"scripts": {"test": "npm test"}}"#.into())],
            ".github/workflows/ci.yml job tool step 1: npm script 'test' runs itself",
        ),
        (
            "ini_options that is not a table",
            vec![(
                "app/pyproject.toml",
                "[tool.pytest]\nini_options = 1\n".into(),
            )],
            ".github/workflows/ci.yml job python step 2: pytest's ini_options in app is not a table",
        ),
        (
            "python_files that is not text",
            vec![(
                "app/pyproject.toml",
                "[tool.pytest]\npython_files = 1\n".into(),
            )],
            ".github/workflows/ci.yml job python step 2: pytest setting python_files in app is not text",
        ),
        (
            "a pyproject that is not TOML",
            vec![("app/pyproject.toml", "[tool\n".into())],
            "app/pyproject.toml: ",
        ),
        (
            "a package that is not JSON",
            vec![(package, "{".into())],
            "tools/tool/package.json: ",
        ),
        (
            "a package that is not an object",
            vec![(package, "[]".into())],
            "tools/tool/package.json: not an object",
        ),
        (
            "scripts that are not an object",
            vec![(package, r#"{"scripts": []}"#.into())],
            "tools/tool/package.json: scripts is not an object",
        ),
        (
            "a workflow that is not UTF-8",
            vec![(ODD, "\u{fffd}".into())],
            ".github/workflows/odd.yml: ",
        ),
    ];
    cases
        .into_iter()
        .map(|(case, changes, message)| (case, with(&changes), message))
        .collect()
}

#[test]
fn fails_with_one_line_where_python_failed_with_a_traceback() {
    for (case, files, message) in failing_cases() {
        let scratch = TempDir::new().unwrap();
        write(scratch.path(), &files);
        if case == "a workflow that is not UTF-8" {
            std::fs::write(scratch.path().join(ODD), b"\xff").unwrap();
        }
        let listed: Vec<String> = files.keys().cloned().collect();
        match orphans::problems(scratch.path(), &listed, &BTreeMap::new()) {
            Err(Stop::Other(ci_tools::crates::Stop::Failed(why))) => {
                assert!(why.starts_with(message), "{case}: {why}")
            }
            other => panic!("{case}: {other:?}"),
        }
    }
}

#[test]
fn credits_the_other_forms_main_does_not_use() {
    let unused_on = |on: &str| {
        format!(
            "name: odd\n{on}jobs:\n  odd:\n{LINUX}    steps:\n      - working-directory: crates/unlisted\n        run: cargo test\n"
        )
    };
    let cases: Vec<(&str, Changes, BTreeSet<String>)> = vec![
        (
            "a file beside the workflows",
            vec![(".github/workflows/README.md", "jobs:\n".into())],
            set(&UNRUN),
        ),
        (
            "a workflow without on",
            vec![(ODD, unused_on(""))],
            unrun_and(&[])
                .difference(&set(&["crates/unlisted"]))
                .cloned()
                .collect(),
        ),
        (
            "a workflow on a list",
            vec![(ODD, unused_on("on:\n  - push\n"))],
            unrun_and(&[])
                .difference(&set(&["crates/unlisted"]))
                .cloned()
                .collect(),
        ),
        (
            "a reusable workflow on a list",
            vec![(ODD, unused_on("on:\n  - workflow_call\n"))],
            set(&UNRUN),
        ),
        (
            "needs as a block list",
            vec![(
                RUST,
                swap(
                    CALLED,
                    "  check:\n",
                    &format!("{SETUP}  check:\n    needs:\n      - setup\n"),
                ),
            )],
            set(&UNRUN),
        ),
        (
            "a caller whose with is not a mapping",
            vec![(
                CI,
                swap(
                    CALLER,
                    "    with:\n      package: ${{ matrix.crate }}\n",
                    "    with: none\n",
                ),
            )],
            unrun_and(&["crates/covered", "crates/covered/wasm", "crates/second"]),
        ),
        (
            "a pytest table without ini_options",
            vec![(
                "app/pyproject.toml",
                "[tool.pytest]\ntestpaths = \"tests\"\npython_files = \"test_*.py\"\n".into(),
            )],
            set(&UNRUN),
        ),
        (
            "an npm script with no test runner",
            vec![(
                "tools/tool/package.json",
                r#"{"scripts": {"test": "echo hi"}}"#.into(),
            )],
            unrun_and(&["tools/tool/tests/runtime.test.mjs"]),
        ),
        (
            "a package without scripts",
            vec![("tools/tool/package.json", "{}".into())],
            unrun_and(&["tools/tool/tests/runtime.test.mjs"]),
        ),
        (
            "an npm step without a package",
            vec![(
                CI,
                swap(
                    CALLER,
                    "working-directory: tools/tool",
                    "working-directory: tools/none",
                ),
            )],
            unrun_and(&["tools/tool", "tools/tool/tests/runtime.test.mjs"]),
        ),
        (
            "a fuzz run",
            vec![(
                CI,
                swap(CALLER, TOOL_TEST, "          cargo +1.99 fuzz run target\n"),
            )],
            unrun_and(&["tools/tool"]),
        ),
        (
            "a unittest run",
            vec![(
                CI,
                swap(
                    CALLER,
                    TOOL_TEST,
                    "          python -m unittest -v ../../app/scripts/test_outside.py\n",
                ),
            )],
            unrun_and(&["tools/tool"])
                .difference(&set(&["app/scripts/test_outside.py"]))
                .cloned()
                .collect(),
        ),
        (
            "part of a crate",
            vec![(
                CI,
                swap(
                    CALLER,
                    TOOL_TEST,
                    "          cargo test --test t -- --ignored --nocapture\n",
                ),
            )],
            unrun_and(&["tools/tool"]),
        ),
        (
            "a test file in a conda environment",
            vec![
                ("app/tests/conda/conda-meta/history", String::new()),
                ("app/tests/conda/test_c.py", String::new()),
            ],
            unrun_and(&["app/tests/conda/test_c.py"]),
        ),
    ];
    for (case, changes, wanted) in cases {
        assert_eq!(unrun(&with(&changes)), wanted, "{case}");
    }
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
    assert!(
        err.starts_with("ci-tools: git ls-files: exit status: "),
        "{err}"
    );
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

/// A stream that refuses every write.
struct Closed;

impl std::io::Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("closed"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
