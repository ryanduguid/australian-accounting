// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::grammar::rejects;
use super::*;

fn job(steps: &str) -> String {
    format!("on: push\njobs:\n  odd:\n{LINUX}    steps:\n{steps}")
}

#[test]
fn malformed_workflow_structure() {
    rejects(
        "a deeper key after a mapping",
        &[(ODD, "jobs:\n  a: 1\n    b: 2\n".into())],
        "line 3: unexpected indentation",
    );
    rejects(
        "a deeper item after a list",
        &[(ODD, "jobs:\n  a:\n    - x\n      - y\n".into())],
        "line 4: unexpected indentation",
    );
    rejects(
        "a quoted scalar left open",
        &[(ODD, "jobs:\n  a: 'x\n".into())],
        "a quoted scalar over several lines",
    );
    rejects(
        "a block scalar with an indentation indicator",
        &[(ODD, "jobs:\n  a: |2\n    x\n".into())],
        "a block scalar indicator",
    );
    rejects(
        "a line that is not a key",
        &[(ODD, "jobs:\n  a b\n".into())],
        "line 2: not a key",
    );
    rejects(
        "an empty workflow",
        &[(ODD, String::new())],
        "odd.yml: no jobs mapping",
    );
    rejects(
        "a workflow without jobs",
        &[(ODD, "name: odd\njobs: none\n".into())],
        "odd.yml: no jobs mapping",
    );
}

#[test]
fn condition_and_shell_types() {
    rejects(
        "a condition that is a list",
        &[(RUST, swap(CALLED, STEP_IF, "      - if:\n          - a\n"))],
        "\"\\['a'\\]\" is outside the condition grammar",
    );
    rejects(
        "a shell that is a mapping",
        &[(
            ODD,
            job("      - shell:\n          a: b\n        run: cargo test\n"),
        )],
        "shell \\{'a': 'b'\\} is outside",
    );
    rejects(
        "an empty shell for the workflow",
        &[(
            ODD,
            format!(
                "on: push\ndefaults:\n  run:\n    shell: ''\njobs:\n  odd:\n{LINUX}    steps:\n      - run: cargo test\n"
            ),
        )],
        "shell '' is outside",
    );
}

#[test]
fn environment_and_dependencies() {
    rejects(
        "an env that is a list",
        &[(
            ODD,
            job("      - env:\n          - A\n        run: cargo test\n"),
        )],
        "env \\['A'\\] is outside",
    );
    rejects(
        "an env with 2 names outside the list",
        &[(
            ODD,
            job("      - env:\n          B: 1\n          A: 2\n        run: cargo test\n"),
        )],
        "env \\['A', 'B'\\] is outside",
    );
    rejects(
        "an env that is text",
        &[(ODD, job("      - env: A=1\n        run: cargo test\n"))],
        "env 'A=1' is outside",
    );
    rejects(
        "needs as a mapping",
        &[(
            RUST,
            swap(CALLED, "  check:\n", "  check:\n    needs:\n      a: b\n"),
        )],
        "needs \\{'a': 'b'\\} is outside the grammar",
    );
}

#[test]
fn matrix_include_rows() {
    rejects(
        "an include row with a list",
        &[(
            CI,
            swap(
                CALLER,
                "          - crate: second\n",
                "          - crate:\n              - second\n",
            ),
        )],
        "outside the matrix grammar",
    );
    rejects(
        "an include row that is not a mapping",
        &[(
            CI,
            swap(
                CALLER,
                "          - crate: second\n",
                "          - second\n",
            ),
        )],
        "outside the matrix grammar",
    );
}

#[test]
fn matrix_list_types() {
    rejects(
        "an include that is not a list",
        &[(
            CI,
            swap(
                CALLER,
                "        include:\n          - crate: covered\n          - crate: second\n",
                "        include: covered\n",
            ),
        )],
        "outside the matrix grammar",
    );
    rejects(
        "an axis that is not a list",
        &[(
            RUST,
            swap(
                CALLED,
                LINUX,
                "    strategy:\n      matrix:\n        os: ubuntu-latest\n    runs-on: ubuntu-latest\n",
            ),
        )],
        "outside the matrix grammar",
    );
}

#[test]
fn pytest_settings() {
    rejects(
        "pytest without a pyproject",
        &[(
            CI,
            swap(
                CALLER,
                "working-directory: app\n",
                "working-directory: nowhere\n",
            ),
        )],
        "pytest in nowhere must read",
    );
    rejects(
        "PYTEST_ADDOPTS from another expression",
        &[(
            CI,
            swap(
                CALLER,
                "        working-directory: app\n",
                "        working-directory: app\n    env:\n      PYTEST_ADDOPTS: ${{ github.event_name }}\n",
            ),
        )],
        "PYTEST_ADDOPTS '\\$\\{\\{ github.event_name \\}\\}' is outside",
    );
}

#[test]
fn unsupported_runners() {
    rejects(
        "a runner that is a list",
        &[(
            RUST,
            swap(CALLED, LINUX, "    runs-on:\n      - ubuntu-latest\n"),
        )],
        "without a known runner.os",
    );
    rejects(
        "a runner in brackets",
        &[(RUST, swap(CALLED, LINUX, "    runs-on: [ubuntu-latest]\n"))],
        "without a known runner.os",
    );
}

const PACKAGE_FILE: &str = "tools/tool/package.json";

fn fails(case: &str, changes: &[(&str, String)], message: &str) {
    let files = with(changes);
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

#[test]
fn dependency_and_script_cycles() {
    fails(
        "needs in a loop",
        &[(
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
    );
    fails(
        "an npm script that runs itself",
        &[(PACKAGE_FILE, r#"{"scripts": {"test": "npm test"}}"#.into())],
        ".github/workflows/ci.yml job tool step 1: npm script 'test' runs itself",
    );
}

#[test]
fn invalid_pytest_configuration() {
    fails(
        "ini_options that is not a table",
        &[(
            "app/pyproject.toml",
            "[tool.pytest]\nini_options = 1\n".into(),
        )],
        ".github/workflows/ci.yml job python step 2: pytest's ini_options in app is not a table",
    );
    fails(
        "python_files that is not text",
        &[(
            "app/pyproject.toml",
            "[tool.pytest]\npython_files = 1\n".into(),
        )],
        ".github/workflows/ci.yml job python step 2: pytest setting python_files in app is not text",
    );
    fails(
        "a pyproject that is not TOML",
        &[("app/pyproject.toml", "[tool\n".into())],
        "app/pyproject.toml: ",
    );
}

#[test]
fn malformed_files() {
    fails(
        "a package that is not JSON",
        &[(PACKAGE_FILE, "{".into())],
        "tools/tool/package.json: ",
    );
    fails(
        "a package that is not an object",
        &[(PACKAGE_FILE, "[]".into())],
        "tools/tool/package.json: not an object",
    );
    fails(
        "scripts that are not an object",
        &[(PACKAGE_FILE, r#"{"scripts": []}"#.into())],
        "tools/tool/package.json: scripts is not an object",
    );
    fails(
        "a workflow that is not UTF-8",
        &[(ODD, "\u{fffd}".into())],
        ".github/workflows/odd.yml: ",
    );
}
