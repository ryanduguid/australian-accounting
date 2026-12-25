// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

pub(super) fn rejects(case: &str, changes: &[(&str, String)], message: &str) {
    let files = with(changes);
    match check(&files, &[]) {
        Err(Stop::Unreadable(why)) => {
            assert!(Regex::new(message).unwrap().is_match(&why), "{case}: {why}");
        }
        other => panic!("{case}: {other:?}"),
    }
}
#[test]
fn unsupported_yaml_and_conditions() {
    rejects(
        "an anchor",
        &[(
            CI,
            swap(CALLER, "fail-fast: false", "fail-fast: &off false"),
        )],
        "anchor",
    );
    rejects(
        "a literal false",
        &[(
            CI,
            swap(CALLER, "  rust:\n", "  rust:\n    if: ${{ false }}\n"),
        )],
        "'false' is outside the condition grammar",
    );
    rejects(
        "a disjunction beside an input test",
        &[(
            RUST,
            swap(
                CALLED,
                CONDITION,
                "runner.os == 'Linux' || inputs.package == 'covered'",
            ),
        )],
        "outside the condition grammar",
    );
    rejects(
        "a false term beside an input test",
        &[(
            RUST,
            swap(CALLED, CONDITION, "false && inputs.package == 'covered'"),
        )],
        "'false' is outside the condition grammar",
    );
    rejects(
        "a matrix term",
        &[(
            RUST,
            swap(
                &swap(CALLED, LINUX, TIERS),
                CONDITION,
                "runner.os == 'Windows' && matrix.tier == 'full' && (inputs.package == 'covered')",
            ),
        )],
        "outside the condition grammar",
    );
}

#[test]
fn expressions_and_job_outputs() {
    rejects(
        "a github term the job and step set apart",
        &[(
            RUST,
            swap(
                &swap(
                    CALLED,
                    LINUX,
                    &format!("    if: github.ref == 'refs/heads/main'\n{LINUX}"),
                ),
                CONDITION,
                &format!("github.ref != 'refs/heads/main' && {CONDITION}"),
            ),
        )],
        "outside the condition grammar",
    );
    // A step's condition cannot fix an output: its job passes either way.
    rejects(
        "a step output its job leaves open",
        &[(
            RUST,
            swap(
                &swap(
                    CALLED,
                    "  check:\n",
                    &format!("{}  check:\n    needs: setup\n", setup_run()),
                ),
                CONDITION,
                &format!("needs.setup.outputs.run == 'true' && {CONDITION}"),
            ),
        )],
        "leaves open",
    );
    rejects(
        "an output its job does not declare",
        &[(
            RUST,
            swap(
                &swap(
                    CALLED,
                    "  check:\n",
                    &format!("{SETUP}  check:\n    needs: setup\n"),
                ),
                CONDITION,
                &format!("needs.setup.outputs.run == 'true' && {CONDITION}"),
            ),
        )],
        "does not declare",
    );
}

#[test]
fn escapes_and_default_shells() {
    rejects(
        "an escape in a double-quoted condition",
        &[(
            RUST,
            swap(
                CALLED,
                STEP_IF,
                "      - if: \"runner.os != 'Lin\\u0075x'\"\n",
            ),
        )],
        "an escape in a double-quoted scalar",
    );
    rejects(
        "an escape in a double-quoted key",
        &[(
            RUST,
            swap(
                CALLED,
                STEP_IF,
                "      - \"i\\u0066\": runner.os != 'Linux'\n",
            ),
        )],
        "an escape in a double-quoted scalar",
    );
    // Unset, the shell is PowerShell on Windows, where a failing native command fails
    // the step only if it is the last.
    rejects(
        "several lines on Windows without shell: bash",
        &[(
            RUST,
            swap(
                &swap(CALLED, LINUX, TIERS),
                "      - run: cargo test --locked\n",
                "      - run: |\n          cargo test --locked\n          cargo fmt --check\n",
            ),
        )],
        "need shell: bash",
    );
}

#[test]
fn job_requirements() {
    rejects(
        "a needs output of a job it does not need",
        &[(
            RUST,
            swap(
                CALLED,
                CONDITION,
                &format!("needs.setup.outputs.run == 'true' && {CONDITION}"),
            ),
        )],
        "a job it does not need",
    );
    rejects(
        "a needed job's condition outside the grammar",
        &[(
            RUST,
            swap(
                CALLED,
                "  check:\n",
                &format!(
                    "{}  check:\n    needs: setup\n",
                    never("github.ref == 'refs/heads/main'")
                ),
            ),
        )],
        "outside the condition grammar",
    );
    rejects(
        "a needed job that may fail",
        &[(
            RUST,
            swap(
                CALLED,
                "  check:\n",
                &format!(
                    "{}  check:\n    needs: setup\n",
                    swap(
                        SETUP,
                        "    runs-on:",
                        "    continue-on-error: true\n    runs-on:"
                    )
                ),
            ),
        )],
        "job setup: continue-on-error",
    );
}

#[test]
fn missing_jobs_and_ignored_failures() {
    rejects(
        "a test job that may fail",
        &[(
            RUST,
            swap(
                CALLED,
                LINUX,
                &format!("{LINUX}    continue-on-error: true\n"),
            ),
        )],
        "job check: continue-on-error",
    );
    rejects(
        "a needed job that is not there",
        &[(
            RUST,
            swap(CALLED, "  check:\n", "  check:\n    needs: setup\n"),
        )],
        "'setup', which is not a job",
    );
    rejects(
        "a needs list outside the grammar",
        &[(
            RUST,
            swap(
                CALLED,
                "  check:\n",
                &format!(
                    "{}  check:\n    needs:\n      - setup: x\n",
                    never("inputs.package == 'neither'")
                ),
            ),
        )],
        "needs .* is outside the grammar",
    );
    rejects(
        "a test step that may fail",
        &[(
            CI,
            swap(
                CALLER,
                "        working-directory: tools/tool\n",
                "        working-directory: tools/tool\n        continue-on-error: ${{ matrix.experimental }}\n",
            ),
        )],
        "step 1: continue-on-error",
    );
}

#[test]
fn workflow_inputs_and_matrices() {
    rejects(
            "a call from a workflow nothing calls",
            &[(".github/workflows/nested.yml", "name: nested\non:\n  workflow_call:\njobs:\n  rust:\n    uses: ./.github/workflows/rust.yml\n    with:\n      package: unlisted\n".into())],
            "a reusable workflow's call",
        );
    // GitHub compares a boolean with a string as numbers.
    rejects(
        "a boolean input",
        &[
            (
                CI,
                swap(
                    CALLER,
                    "      package: ${{ matrix.crate }}\n",
                    "      package: ${{ matrix.crate }}\n      quick: true\n",
                ),
            ),
            (
                RUST,
                swap(
                    &swap(
                        CALLED,
                        "      root:\n",
                        "      quick:\n        type: boolean\n      root:\n",
                    ),
                    CONDITION,
                    &format!("inputs.quick == 'true' && {CONDITION}"),
                ),
            ),
        ],
        "without a known inputs.quick",
    );
    rejects(
        "a self-hosted runner",
        &[(RUST, swap(CALLED, LINUX, "    runs-on: ubuntu-custom\n"))],
        "without a known runner.os",
    );
    rejects(
        "an excluded row",
        &[(
            RUST,
            swap(
                CALLED,
                LINUX,
                "    runs-on: ${{ matrix.os }}\n    strategy:\n      matrix:\n        os: [ubuntu-latest, windows-latest]\n        exclude: [{os: ubuntu-latest}]\n",
            ),
        )],
        "outside the matrix grammar",
    );
}

/// The called workflow with this matrix, whose nested crate only macOS tests.
fn on_macos(matrix: &str) -> String {
    swap(
        &swap(
            CALLED,
            LINUX,
            &format!(
                "    runs-on: ${{{{ matrix.os }}}}\n    strategy:\n      matrix:\n        {matrix}\n"
            ),
        ),
        CONDITION,
        "runner.os == 'macOS'",
    )
}

#[test]
fn an_event_os_list_is_every_system() {
    for list in [orphans::CHECK_OS, orphans::PARITY_OS] {
        let files = with(&[(RUST, on_macos(&format!("os: {list}")))]);
        let listed = with(&[(
            RUST,
            on_macos("os: [ubuntu-latest, windows-latest, macos-latest]"),
        )]);
        assert_eq!(unrun(&files), unrun(&listed));
        assert!(!unrun(&files).contains("crates/covered/wasm"));
    }
}

#[test]
fn any_other_os_expression_is_refused() {
    let list = orphans::CHECK_OS;
    for matrix in [
        format!("os: {}", swap(list, "==", "!=")),
        format!("os: {}", swap(list, "pull_request", "push")),
        format!("os: {}", swap(list, ", \"macos-latest\"", "")),
        "os: ${{ fromJSON(inputs.systems) }}".to_owned(),
        format!("system: {list}"),
        format!("os: {list}\n        tier: [full]"),
    ] {
        rejects(
            &matrix,
            &[(RUST, on_macos(&matrix))],
            "outside the matrix grammar",
        );
    }
}

#[test]
fn nextest_and_doc_test_commands_fit_the_step_grammar() {
    let files = with(&[(
        RUST,
        swap(
            CALLED,
            "      - run: cargo test --locked\n",
            "      - shell: bash\n        run: |\n          cargo nextest run --locked --all-targets --no-fail-fast\n          cargo nextest run --locked --manifest-path sub/Cargo.toml\n          cargo llvm-cov nextest --locked --all-targets --no-fail-fast --fail-under-lines 90\n          cargo test --locked --doc\n",
        ),
    )]);
    assert_eq!(unrun(&files), unrun(&with(&[])));

    let doc_only = with(&[(
        RUST,
        swap(
            CALLED,
            "      - run: cargo test --locked\n",
            "      - run: cargo test --locked --doc\n",
        ),
    )]);
    assert!(unrun(&doc_only).contains("crates/covered"));
    assert!(unrun(&doc_only).contains("crates/second"));

    for bad in [
        "cargo nextest run --locked --doc",
        "cargo nextest run --locked --test smoke -- --ignored --nocapture",
        "cargo test --locked --all-targets",
    ] {
        rejects(
            bad,
            &[(
                RUST,
                swap(
                    CALLED,
                    "      - run: cargo test --locked\n",
                    &format!("      - run: {bad}\n"),
                ),
            )],
            "outside the step grammar",
        );
    }
}
