// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::grammar::rejects;
use super::*;

fn unused(steps: &str) -> String {
    format!("name: unused\non:\n  workflow_call:\njobs:\n  check:\n{LINUX}    steps:\n{steps}")
}

fn rejects_step(case: &str, from: &str, to: &str, message: &str) {
    rejects(case, &[(CI, swap(CALLER, from, to))], message);
}

#[test]
fn shell_and_working_directory() {
    rejects_step(
        "another shell",
        "        working-directory: tools/tool\n",
        "        working-directory: tools/tool\n        shell: python\n",
        "shell 'python' is outside the step grammar",
    );
    rejects_step(
        "a directory change",
        "          npm test\n",
        "          cd .. && npm test\n",
        "outside the step grammar",
    );
    rejects_step(
        "an unresolved directory",
        "working-directory: tools/tool",
        "working-directory: ${{ matrix.tool }}",
        "cannot resolve the working directory",
    );
}
#[test]
fn conditional_shell_commands() {
    rejects_step(
        "a heredoc",
        TOOL_TEST,
        "          cat > notes.txt <<'EOF'\n          cargo test\n          EOF\n",
        "outside the step grammar",
    );
    rejects_step(
        "a condition in the script",
        TOOL_TEST,
        "          if false; then cargo +1.99 test --locked; fi\n",
        "outside the step grammar",
    );
    rejects_step(
        "a short-circuit",
        TOOL_TEST,
        "          false && cargo +1.99 test --locked\n",
        "outside the step grammar",
    );
    rejects_step(
        "a short-circuit into a subshell",
        TOOL_TEST,
        "          false&&(cargo +1.99 test --locked)\n",
        "outside the step grammar",
    );
}

#[test]
fn non_test_commands() {
    rejects_step(
        "a function that is never called",
        TOOL_TEST,
        "          f ( ) { cargo +1.99 test --locked; }\n",
        "outside the step grammar",
    );
    rejects_step(
        "quoted shell punctuation",
        TOOL_TEST,
        &format!("          printf '%s\\n' '()'\n{TOOL_TEST}"),
        "outside the step grammar",
    );
    rejects_step(
        "a substitution that only prints",
        TOOL_TEST,
        "          echo \"$(echo \"; cargo test; \")\"\n",
        "outside the step grammar",
    );
}
#[test]
fn cargo_builds_filters_and_coverage() {
    rejects_step(
        "a build without the tests",
        TOOL_TEST,
        "          cargo +1.99 test --locked --no-run\n",
        "outside the step grammar",
    );
    rejects_step(
        "a build split over 2 lines",
        TOOL_TEST,
        "          cargo +1.99 test --locked --no-\\\n          run\n",
        &regex::escape("'cargo +1.99 test --locked --no-run' is outside the step grammar"),
    );
    rejects_step(
        "another package",
        TOOL_TEST,
        "          cargo +1.99 test --locked -p other\n",
        "outside the step grammar",
    );
    // Only cargo llvm-cov takes a coverage floor.
    rejects_step(
        "a coverage floor on cargo test",
        TOOL_TEST,
        "          cargo +1.99 test --locked --fail-under-lines 0\n",
        "outside the step grammar",
    );
}

#[test]
fn unreachable_steps() {
    rejects(
        "an unreadable script behind a false condition",
        &[(
            RUST,
            swap(
                &swap(CALLED, CONDITION, "runner.os != 'Linux'"),
                "          cargo test\n          --manifest-path wasm/Cargo.toml --locked\n",
                "          false && cargo test\n",
            ),
        )],
        "outside the step grammar",
    );
    rejects(
        "an unreadable npm script behind a false condition",
        &[
            (
                CI,
                swap(
                    CALLER,
                    "      - name: Test the tool\n",
                    "      - name: Test the tool\n        if: runner.os != 'Linux'\n",
                ),
            ),
            (
                "tools/tool/package.json",
                swap(PACKAGE, "tests/runtime.test.mjs", "tests/*.test.mjs"),
            ),
        ],
        "outside the step grammar",
    );
}
#[test]
fn unused_workflows() {
    rejects(
        "an unreadable script in a workflow nothing calls",
        &[(
            ".github/workflows/unused.yml",
            unused("      - run: false && cargo test\n"),
        )],
        "outside the step grammar",
    );
    rejects(
        "an npm script in a workflow nothing calls",
        &[
            (
                ".github/workflows/unused.yml",
                unused("      - working-directory: tools/unused\n        run: npm test\n"),
            ),
            (
                "tools/unused/package.json",
                r#"{"scripts": {"test": "false && cargo test"}}"#.into(),
            ),
        ],
        "outside the step grammar",
    );
    rejects(
        "a workflow nothing calls whose steps need inputs",
        &[(
            ".github/workflows/unused.yml",
            unused(
                "      - working-directory: ${{ inputs.dir }}\n        run: cargo test --locked\n",
            ),
        )],
        "cannot resolve the working directory",
    );
}

#[test]
fn folding_and_whitespace() {
    // A folded scalar keeps the line breaks around a deeper line and at an empty one.
    rejects_step(
        "a deeper line in a folded script",
        TOOL_SCRIPT,
        "        run: >-\n          npm run\n            test\n",
        "'npm run' is outside the step grammar",
    );
    rejects_step(
        "an empty line in a folded script",
        TOOL_SCRIPT,
        "        run: >-\n          cargo +1.99 test\n\n          --locked\n",
        "'--locked' is outside the step grammar",
    );
    // Bash reads one comment line; splitlines() would read a command after it.
    rejects_step(
        "a line separator YAML does not break at",
        TOOL_SCRIPT,
        "        run: |\n          # npm test runs package.json's test script.\u{2028}          npm test\n",
        "whitespace other than space and tab",
    );
    // Bash passes a no-break space inside a word; str.split() would split there.
    rejects_step(
        "a no-break space in a test step",
        "          npm test\n",
        "          npm\u{a0}test\n",
        "whitespace other than space and tab",
    );
    // YAML keeps a trailing no-break space in a plain scalar, and npm looks up
    // a script named with it.
    rejects_step(
        "a no-break space ending a plain scalar",
        TOOL_SCRIPT,
        "        run: npm run test\u{a0}\n",
        "whitespace other than space and tab",
    );
}

#[test]
fn npm_scripts_and_hooks() {
    rejects(
        "a line separator in an npm script",
        &[(
            "tools/tool/package.json",
            swap(
                PACKAGE,
                "--test-concurrency=1 tests/",
                "--test-concurrency=1\\u2028tests/",
            ),
        )],
        &regex::escape("(one command)"),
    );
    // npm's shell carries on after a failing command.
    rejects(
        "an npm script of 2 commands",
        &[(
            "tools/tool/package.json",
            swap(
                PACKAGE,
                "tests/runtime.test.mjs",
                "tests/runtime.test.mjs\\ncargo fmt",
            ),
        )],
        &regex::escape("(one command)"),
    );
    rejects(
        "an npm pretest script",
        &[(
            "tools/tool/package.json",
            swap(
                PACKAGE,
                r#"{"scripts": {"#,
                r#"{"scripts": {"pretest": "exit 0", "#,
            ),
        )],
        "pretest",
    );
}
#[test]
fn fuzz_paths_and_test_filters() {
    rejects_step(
        "another fuzz directory",
        TOOL_TEST,
        "          cargo +1.99 fuzz run --fuzz-dir other\n",
        "outside the step grammar",
    );
    rejects_step(
        "a unittest filter",
        TOOL_TEST,
        "          python -m unittest -kx.py tests/test_a.py\n",
        "outside the step grammar",
    );
    rejects_step(
        "a keyword filter",
        PYTEST,
        "pytest -q -k covered --cov=app",
        "'-k' is outside",
    );
}

#[test]
fn environment_and_pytest_options() {
    rejects_step(
        "a cargo runner in env",
        "  tool:\n    runs-on: ubuntu-latest\n",
        "  tool:\n    runs-on: ubuntu-latest\n    env:\n      CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER: echo\n",
        &regex::escape("env ['CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER'] is outside"),
    );
    rejects_step(
        "a keyword filter in PYTEST_ADDOPTS",
        "        working-directory: app\n",
        "        working-directory: app\n    env:\n      PYTEST_ADDOPTS: -k covered\n",
        "'-k' is outside",
    );
    rejects(
        "an ignored path in addopts",
        &[(
            "app/pyproject.toml",
            format!("{PYPROJECT}addopts = \"--ignore=tests/test_covered.py\"\n"),
        )],
        "'--ignore=tests/test_covered.py' is outside",
    );
    for option in [
        "--numprocesses=auto",
        "--numprocesses=logical",
        "--numprocesses=4",
        "--dist=loadscope",
    ] {
        let files = with(&[(
            CI,
            swap(CALLER, PYTEST, &format!("pytest -q {option} --cov=app")),
        )]);
        assert!(check(&files, &[]).is_ok(), "{option}");
    }
    rejects_step(
        "zero xdist workers",
        PYTEST,
        "pytest -q --numprocesses=0 --cov=app",
        "'--numprocesses=0' is outside",
    );
    rejects_step(
        "invalid xdist worker spec",
        PYTEST,
        "pytest -q --numprocesses=bad --cov=app",
        "'--numprocesses=bad' is outside",
    );
    rejects_step(
        "invalid xdist dist mode",
        PYTEST,
        "pytest -q --dist=bad --cov=app",
        "'--dist=bad' is outside",
    );
}

#[test]
fn test_discovery_and_globs() {
    rejects(
        "pytest without its pyproject table",
        &[("app/pyproject.toml", "[project]\nname = \"app\"\n".into())],
        "pytest table",
    );
    // pytest reads pytest.toml first, and a parent directory's settings without a table.
    rejects(
        "a pytest.toml beside the table",
        &[("app/pytest.toml", "[pytest]\n".into())],
        "pytest table",
    );
    rejects(
        "an empty pytest table",
        &[("app/pyproject.toml", "[tool.pytest]\n".into())],
        "pytest table",
    );
    rejects(
        "a norecursedirs setting",
        &[(
            "app/pyproject.toml",
            format!("{PYPROJECT}norecursedirs = [\"skip\"]\n"),
        )],
        "pytest setting 'norecursedirs'",
    );
    rejects(
        "a python_files pattern with a directory",
        &[(
            "app/pyproject.toml",
            swap(PYPROJECT, "\"test_*.py\"", "\"tests/test_*.py\""),
        )],
        "python_files pattern 'tests/test_\\*.py'",
    );
    rejects(
        "a recursive glob",
        &[(
            "tools/tool/package.json",
            swap(PACKAGE, "tests/runtime.test.mjs", "tests/**/*.test.mjs"),
        )],
        "outside the step grammar",
    );
}
