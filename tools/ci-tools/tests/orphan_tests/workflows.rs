// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::steps::leaves_unrun;
use super::*;

fn unused_on(on: &str) -> String {
    format!(
        "name: odd\n{on}jobs:\n  odd:\n{LINUX}    steps:\n      - working-directory: crates/unlisted\n        run: cargo test\n"
    )
}

#[test]
fn files_and_workflow_triggers() {
    leaves_unrun(
        "a file beside the workflows",
        &[(".github/workflows/README.md", "jobs:\n".into())],
        set(&UNRUN),
    );
    leaves_unrun(
        "a workflow without on",
        &[(ODD, unused_on(""))],
        unrun_and(&[])
            .difference(&set(&["crates/unlisted"]))
            .cloned()
            .collect(),
    );
    leaves_unrun(
        "a workflow on a list",
        &[(ODD, unused_on("on:\n  - push\n"))],
        unrun_and(&[])
            .difference(&set(&["crates/unlisted"]))
            .cloned()
            .collect(),
    );
    leaves_unrun(
        "a reusable workflow on a list",
        &[(ODD, unused_on("on:\n  - workflow_call\n"))],
        set(&UNRUN),
    );
}

#[test]
fn needs_lists_and_call_inputs() {
    leaves_unrun(
        "needs as a block list",
        &[(
            RUST,
            swap(
                CALLED,
                "  check:\n",
                &format!("{SETUP}  check:\n    needs:\n      - setup\n"),
            ),
        )],
        set(&UNRUN),
    );
    leaves_unrun(
        "a caller whose with is not a mapping",
        &[(
            CI,
            swap(
                CALLER,
                "    with:\n      package: ${{ matrix.crate }}\n",
                "    with: none\n",
            ),
        )],
        unrun_and(&["crates/covered", "crates/covered/wasm", "crates/second"]),
    );
}

#[test]
fn pytest_and_npm_configuration() {
    leaves_unrun(
        "a pytest table without ini_options",
        &[(
            "app/pyproject.toml",
            "[tool.pytest]\ntestpaths = \"tests\"\npython_files = \"test_*.py\"\n".into(),
        )],
        set(&UNRUN),
    );
    leaves_unrun(
        "an npm script with no test runner",
        &[(
            "tools/tool/package.json",
            r#"{"scripts": {"test": "echo hi"}}"#.into(),
        )],
        unrun_and(&["tools/tool/tests/runtime.test.mjs"]),
    );
    leaves_unrun(
        "a package without scripts",
        &[("tools/tool/package.json", "{}".into())],
        unrun_and(&["tools/tool/tests/runtime.test.mjs"]),
    );
    leaves_unrun(
        "an npm step without a package",
        &[(
            CI,
            swap(
                CALLER,
                "working-directory: tools/tool",
                "working-directory: tools/none",
            ),
        )],
        unrun_and(&["tools/tool", "tools/tool/tests/runtime.test.mjs"]),
    );
}

#[test]
fn fuzz_and_unittest_commands() {
    leaves_unrun(
        "a fuzz run",
        &[(
            CI,
            swap(CALLER, TOOL_TEST, "          cargo +1.99 fuzz run target\n"),
        )],
        unrun_and(&["tools/tool"]),
    );
    leaves_unrun(
        "a unittest run",
        &[(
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
    );
}

#[test]
fn partial_crate_runs_and_conda() {
    leaves_unrun(
        "part of a crate",
        &[(
            CI,
            swap(
                CALLER,
                TOOL_TEST,
                "          cargo test --test t -- --ignored --nocapture\n",
            ),
        )],
        unrun_and(&["tools/tool"]),
    );
    leaves_unrun(
        "a test file in a conda environment",
        &[
            ("app/tests/conda/conda-meta/history", String::new()),
            ("app/tests/conda/test_c.py", String::new()),
        ],
        unrun_and(&["app/tests/conda/test_c.py"]),
    );
}
