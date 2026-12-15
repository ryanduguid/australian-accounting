// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

const CRATES: [&str; 3] = ["crates/covered", "crates/covered/wasm", "crates/second"];

pub(super) fn leaves_unrun(case: &str, changes: &[(&str, String)], wanted: BTreeSet<String>) {
    let files = with(changes);
    assert_eq!(unrun(&files), wanted, "{case}");
}

#[test]
fn skipped_callers() {
    // A job runs only when the jobs it needs succeed.
    leaves_unrun(
        "a caller that never runs",
        &[(
            CI,
            swap(
                CALLER,
                "  rust:\n",
                &format!(
                    "{SETUP}  rust:\n    needs: setup\n    if: needs.setup.result == 'skipped'\n"
                ),
            ),
        )],
        unrun_and(&CRATES),
    );
    leaves_unrun(
        "a caller whose needed job never runs",
        &[(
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
        )],
        unrun_and(&CRATES),
    );
}

#[test]
fn skipped_dependencies() {
    leaves_unrun(
        "a needed job that never runs",
        &[(
            RUST,
            swap(
                CALLED,
                "  check:\n",
                &format!(
                    "{}  check:\n    needs: setup\n",
                    never("inputs.package == 'neither'")
                ),
            ),
        )],
        unrun_and(&CRATES),
    );
    leaves_unrun(
        "a job needed by a needed job that never runs",
        &[(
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
        )],
        unrun_and(&CRATES),
    );
}

#[test]
fn inputs_and_runner_conditions() {
    leaves_unrun(
        "input tests no call can pass",
        &[(
            RUST,
            swap(
                CALLED,
                CONDITION,
                "inputs.package == 'covered' && inputs.package == 'second'",
            ),
        )],
        unrun_and(&["crates/covered/wasm"]),
    );
    leaves_unrun(
        "2 runner systems at once",
        &[(
            RUST,
            swap(
                CALLED,
                CONDITION,
                "runner.os == 'Linux' && runner.os == 'Windows' && (inputs.package == 'covered')",
            ),
        )],
        unrun_and(&["crates/covered/wasm"]),
    );
    leaves_unrun(
        "a runner system the job does not use",
        &[(
            RUST,
            swap(
                CALLED,
                CONDITION,
                "runner.os == 'Windows' && (inputs.package == 'covered')",
            ),
        )],
        unrun_and(&["crates/covered/wasm"]),
    );
    leaves_unrun(
        "a runner system one matrix row uses",
        &[(
            RUST,
            swap(
                &swap(CALLED, LINUX, TIERS),
                CONDITION,
                "runner.os == 'Windows' && (inputs.package == 'covered')",
            ),
        )],
        set(&UNRUN),
    );
}

#[test]
fn job_and_step_outputs() {
    leaves_unrun(
        "a needs output the job and step set apart",
        &[(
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
        )],
        unrun_and(&["crates/covered/wasm"]),
    );
    leaves_unrun(
        "a needs output the job sets for the step",
        &[(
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
        )],
        set(&UNRUN),
    );
}

#[test]
fn literal_block_line_breaks() {
    // A literal block keeps its final line break, so no call passes 'covered'.
    leaves_unrun(
        "an input from a literal block",
        &[(
            CI,
            swap(
                CALLER,
                "      package: ${{ matrix.crate }}\n",
                "      package: |\n        covered\n",
            ),
        )],
        unrun_and(&CRATES),
    );
    // An empty keep block is its line breaks, so the input is not ''.
    leaves_unrun(
        "an input from an empty keep block",
        &[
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
        ],
        unrun_and(&["crates/covered/wasm"]),
    );
}

#[test]
fn final_blocks_and_single_quotes() {
    // A block that ends the file without a line break has none to keep.
    leaves_unrun(
        "an input from a block at the end of the file",
        &[(
            CI,
            swap(
                CALLER.split("  tool:\n").next().unwrap(),
                "      package: ${{ matrix.crate }}\n",
                "      package: |\n        covered",
            ),
        )],
        unrun_and(&[
            "crates/second",
            "tools/tool",
            "tools/tool/tests/runtime.test.mjs",
        ]),
    );
    // YAML reads '' between single quotes as one quote.
    leaves_unrun(
        "a doubled single quote",
        &[(
            RUST,
            swap(CALLED, STEP_IF, "      - if: 'runner.os != ''Linux'''\n"),
        )],
        unrun_and(&["crates/covered/wasm"]),
    );
}

#[test]
fn input_case_and_spacing() {
    // GitHub compares strings without regard to case, but keeps their spaces.
    leaves_unrun(
        "an input in another case",
        &[(
            RUST,
            swap(
                CALLED,
                CONDITION,
                "runner.os == 'Linux' && inputs.package != 'COVERED'",
            ),
        )],
        set(&UNRUN)
            .difference(&set(&["crates/second/wasm"]))
            .cloned()
            .chain(["crates/covered/wasm".to_owned()])
            .collect(),
    );
    leaves_unrun(
        "an input with other spacing",
        &[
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
        ],
        unrun_and(&["crates/covered/wasm"]),
    );
}

#[test]
fn split_commands_and_coverage_reports() {
    // Bash deletes a backslash-newline.
    leaves_unrun(
        "a command split over 2 lines",
        &[(
            CI,
            swap(
                CALLER,
                TOOL_TEST,
                "          cargo +1.99 test --lock\\\n          ed\n",
            ),
        )],
        set(&UNRUN),
    );
    leaves_unrun(
        "a coverage run with a floor",
        &[(
            CI,
            swap(
                CALLER,
                TOOL_TEST,
                "          cargo llvm-cov --locked --fail-under-lines 80\n",
            ),
        )],
        set(&UNRUN),
    );
    // A report reads the last run and runs no tests.
    leaves_unrun(
        "a coverage report alone",
        &[(
            CI,
            swap(
                CALLER,
                TOOL_TEST,
                "          cargo llvm-cov report --lcov --output-path lcov.info\n",
            ),
        )],
        unrun_and(&["tools/tool"]),
    );
}

#[test]
fn pytest_ignored_directories() {
    // pytest skips these directories.
    leaves_unrun(
        "a test file under a default norecursedirs name",
        &[("app/tests/build/test_built.py", String::new())],
        unrun_and(&["app/tests/build/test_built.py"]),
    );
    leaves_unrun(
        "a test file in a virtual environment",
        &[
            ("app/tests/env/pyvenv.cfg", String::new()),
            ("app/tests/env/test_env.py", String::new()),
        ],
        unrun_and(&["app/tests/env/test_env.py"]),
    );
}
