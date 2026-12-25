// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The merge gates' wiring: each gate runs the pinned released
//! `release-policy check-gates` on its own workflow and needs every job, and
//! the jobs `app-ci` selects keep their guards. The command's own behaviour is
//! tested in ryanduguid/release-policy. Moved from tests/test_ci_gates.py.

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ci_tools::app_ci::{PATH_JOBS, SELECTED_JOBS};
use common::workflow;
use regex::Regex;

/// Each aggregate that branch protection requires or can require, or that a
/// required one needs.
const GATES: [(&str, &str); 11] = [
    (
        "aus-accounting-connector.yml",
        "aus-accounting-connector-gates",
    ),
    ("boundaries.yml", "boundaries-gates"),
    ("calculators-npm.yml", "calculators-npm-gates"),
    ("ci.yml", "tests-gates"),
    ("ci-lodgeit-adapter.yml", "lodgeit-gates"),
    ("ci-package.yml", "gates"),
    ("codeql.yml", "codeql-gates"),
    ("devcontainer.yml", "devcontainer-gates"),
    ("glama-badges.yml", "glama-badges-gates"),
    ("joined-fixtures.yml", "public-fixtures-gates"),
    ("readme-quick-start.yml", "readme-quick-start-gates"),
];
/// Each gate's step before it runs the command: download, verify, then extract.
const DOWNLOAD: [&str; 6] = [
    "set -euo pipefail",
    r#"archive="$RUNNER_TEMP/release-policy-${POLICY_VERSION}-x86_64-unknown-linux-musl.tar.gz""#,
    r#"curl --proto '=https' --proto-redir '=https' -fsSL --retry 3 -o "$archive" \"#,
    r#"  "https://github.com/ryanduguid/release-policy/releases/download/v${POLICY_VERSION}/release-policy-${POLICY_VERSION}-x86_64-unknown-linux-musl.tar.gz""#,
    r#"printf '%s  %s\n' "$POLICY_SHA256" "$archive" | sha256sum --check"#,
    r#"tar -xzf "$archive" -C "$RUNNER_TEMP" release-policy"#,
];
const CALL: &str = r#"          "$RUNNER_TEMP/release-policy" check-gates "#;
/// The one whole-expression name form the command resolves to its 2 literal results.
const CONDITIONAL: &str = r"^\$\{\{\s*matrix\.\w+\s*==\s*'(?:[^']|'')*'\s*&&\s*'(?:[^']|'')+'\s*\|\|\s*'(?:[^']|'')+'\s*\}\}$";

fn workflows() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows")
}

/// Every workflow file, by name, in name order.
fn every_workflow() -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = std::fs::read_dir(workflows())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".yml"))
        .map(|name| {
            let text = workflow(&name);
            (name, text)
        })
        .collect();
    found.sort();
    found
}

fn gate(workflow: &str) -> &'static str {
    GATES.iter().find(|(name, _)| *name == workflow).unwrap().1
}

/// The character at a position, as Python's `line[i:i+1]` reads it.
fn at(line: &str, index: usize) -> Option<char> {
    line.chars().nth(index)
}

/// The job ids of a workflow: two-space keys in its jobs block, comments aside.
fn job_ids(text: &str) -> BTreeSet<String> {
    let jobs = text.split_once("\njobs:\n").expect("a jobs block").1;
    let mut ids = BTreeSet::new();
    for line in jobs.lines() {
        if !matches!(at(line, 0), None | Some(' ' | '#')) {
            break; // the next top-level key ends the jobs block
        }
        if line.starts_with("  ") && !matches!(at(line, 2), None | Some(' ' | '#')) {
            ids.insert(line[2..].split(':').next().unwrap().to_owned());
        }
    }
    ids
}

/// Everything after a gate job's key, to the end of the file.
fn gate_job(name: &str) -> String {
    let text = workflow(name);
    let key = format!("\n  {}:\n", gate(name));
    text.split_once(&key).unwrap().1.to_owned()
}

/// A trailing "# NOSONAR: reason" is a YAML comment, not part of the command.
fn without_nosonar(text: &str) -> String {
    Regex::new(r"[ \t]+# NOSONAR[^\n]*")
        .unwrap()
        .replace_all(text, "")
        .into_owned()
}

/// A job's lines after its key, up to the next two-space key.
fn job_block(text: &str, name: &str) -> String {
    let key = format!("  {name}:\n");
    let next = Regex::new(r"^  [\w-]+:").unwrap();
    let mut lines = text.split_inclusive('\n');
    lines
        .by_ref()
        .find(|line| *line == key)
        .unwrap_or_else(|| panic!("no job {name}"));
    without_nosonar(
        &lines
            .take_while(|line| !next.is_match(line))
            .collect::<String>(),
    )
}

type Jobs = Vec<(String, Vec<String>)>;

/// Each job's lines, refusing a jobs block release-policy check-gates cannot read.
fn readable_jobs(text: &str) -> Result<Jobs, String> {
    let (_, block) = text
        .split_once("\njobs:\n")
        .ok_or("no plain 'jobs:' line")?;
    let key = Regex::new(r"^  ([A-Za-z_][\w-]*):\s*(?:#.*)?$").unwrap();
    let mut jobs: Jobs = Vec::new();
    for line in block.lines() {
        if line.trim().is_empty() || line.trim_start_matches([' ', '\t']).starts_with('#') {
            continue;
        }
        if !line.starts_with(' ') {
            break; // the next top-level key ends the jobs block
        }
        if at(line, 2) != Some(' ') {
            match key.captures(line) {
                Some(id) if !jobs.iter().any(|(name, _)| name == &id[1]) => {
                    jobs.push((id[1].to_owned(), Vec::new()));
                }
                _ => return Err(format!("unreadable or repeated job key {line:?}")),
            }
        } else if let Some((_, lines)) = jobs.last_mut() {
            lines.push(line.to_owned());
        } else {
            return Err(format!("a line before the first job {line:?}"));
        }
    }
    if jobs.is_empty() {
        return Err("no jobs".into());
    }
    Ok(jobs)
}

/// A job's name, if any, refusing properties the command reads as unknown.
#[expect(clippy::too_many_lines, reason = "cohesive workflow job-name parser")]
fn job_names(lines: &[String]) -> Result<Vec<String>, String> {
    let property = Regex::new(r"^    ([\w-]+):(.*)$").unwrap();
    let keys: Vec<_> = lines
        .iter()
        .filter(|line| !matches!(at(line, 4), None | Some(' ')))
        .map(|line| property.captures(line))
        .collect();
    if lines.is_empty()
        || matches!(at(&lines[0], 4), None | Some(' '))
        || keys.iter().any(Option::is_none)
    {
        return Err("unreadable job property".into());
    }
    let keys: Vec<_> = keys.into_iter().flatten().collect();
    let distinct: BTreeSet<&str> = keys
        .iter()
        .map(|key| key.get(1).unwrap().as_str())
        .collect();
    if distinct.len() != keys.len() {
        return Err("repeated job property".into());
    }
    for pair in lines.windows(2) {
        if pair[0].starts_with("    name:") && at(&pair[1], 4) == Some(' ') {
            return Err("a name over more than one line".into());
        }
    }
    let names: Vec<&str> = keys
        .iter()
        .filter(|key| &key[1] == "name")
        .map(|key| {
            key.get(2)
                .unwrap()
                .as_str()
                .split(" #")
                .next()
                .unwrap()
                .trim()
        })
        .collect();
    if names
        .iter()
        .any(|name| name.is_empty() || name.starts_with(['>', '|', '&', '*', '!']))
    {
        return Err(format!("a name the command cannot read: {names:?}"));
    }
    Ok(names
        .iter()
        .map(|name| {
            let quote = name.chars().next().unwrap();
            if matches!(quote, '\'' | '"') && name.len() > 1 && name.ends_with(quote) {
                name[1..name.len() - 1].to_owned()
            } else {
                (*name).to_owned()
            }
        })
        .collect())
}

fn gate_contexts() -> BTreeSet<String> {
    GATES
        .iter()
        .map(|(name, gate)| {
            let jobs = readable_jobs(&workflow(name)).unwrap();
            let lines = &jobs.iter().find(|(id, _)| id == gate).unwrap().1;
            let names = job_names(lines).unwrap();
            names
                .first()
                .map_or_else(|| (*gate).to_owned(), Clone::clone)
        })
        .collect()
}

/// Job names whose literal ends cannot rule out a gate's check name.
fn unresolved_names(text: &str, contexts: &BTreeSet<String>) -> Result<Vec<String>, String> {
    let conditional = Regex::new(CONDITIONAL).unwrap();
    let mut found = Vec::new();
    for (_, lines) in readable_jobs(text)? {
        for name in job_names(&lines)? {
            if !name.contains("${{") || conditional.is_match(&name) {
                continue;
            }
            let prefix = name.split("${{").next().unwrap();
            let suffix = name.rsplit("}}").next().unwrap();
            if contexts.iter().any(|context| {
                context.len() >= prefix.len() + suffix.len()
                    && context.starts_with(prefix)
                    && context.ends_with(suffix)
            }) {
                found.push(name.clone());
            }
        }
    }
    Ok(found)
}

#[test]
fn application_python_matrix_keeps_coverage_and_limits_macos_runs() {
    let text = workflow("ci.yml");
    let selection = job_block(&text, "changes");
    let test = job_block(&text, "test");
    assert!(selection.contains("python-matrix: ${{ steps.python-matrix.outputs.matrix }}"));
    assert!(selection.contains(
        r#"run: tools/ci-tools/target/debug/ci-tools app-ci mcp-python-matrix >> "$GITHUB_OUTPUT""#
    ));
    assert!(test.contains("matrix: ${{ fromJSON(needs.changes.outputs.python-matrix) }}"));
    assert!(selection.contains("CI_APP_SELECTED: ${{ steps.select.outputs.run }}"));
    assert!(test.contains("matrix.python == '3.14' && '--cov-report=xml:coverage-codecov.xml'"));
    let (_, upload) = test
        .split_once("      - name: keep the coverage report")
        .unwrap();
    assert!(upload.contains("if: matrix.os == 'ubuntu-latest' && matrix.python == '3.14'"));
    // tests/app_ci.rs checks the rows the command writes.
}

#[test]
fn unrelated_pull_request_keeps_both_python_coverage_uploads() {
    let package = workflow("ci-package.yml");
    let test = job_block(&package, "test");
    assert!(!test.split("    steps:").next().unwrap().contains("    if:"));
    assert!(job_block(&package, "gates").contains("needs.test.result != 'success'"));
    for name in ["ci.yml", "ci-package.yml"] {
        let upload = job_block(&workflow(name), "codecov");
        assert!(upload.contains("needs: test"), "{name}");
        assert!(
            upload.contains("github.event_name == 'pull_request'"),
            "{name}"
        );
        assert!(upload.contains("fail_ci_if_error: true"), "{name}");
    }
}

#[test]
fn engine_diff_uses_nul_paths_and_root_retains_its_component_suites() {
    let package = workflow("ci-package.yml");
    assert!(package.contains(r#"git diff --name-only --no-renames -z "$BASE" "$HEAD" --"#));
    assert_eq!(package.matches(r#""${ON_MAIN[@]}""#).count(), 2);
    let root = job_block(&workflow("boundaries.yml"), "root-checks");
    assert!(root.contains("run: uv run --locked --group dev pytest\n"));
    assert!(!root.contains("--ignore"));
}

#[test]
fn each_ci_tools_build_installs_the_pinned_toolchain_first() {
    // Left to rustup's implicit install, a runner that stopped installing
    // implicitly would fail every selection and gate at once.
    let build = "      - name: Build ci-tools\n";
    let cache = concat!(
        "      - name: Install the pinned toolchain\n",
        "        working-directory: tools/ci-tools\n",
        "        run: rustup toolchain install\n",
        "      - name: Restore the ci-tools build cache\n",
        "        uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3\n",
        "        with:\n",
        "          workspaces: tools/ci-tools\n",
        "          shared-key: ci-tools\n",
    );
    let save =
        format!("{cache}          save-if: ${{{{ github.ref == 'refs/heads/main' }}}}\n{build}");
    let ro = format!("{cache}          save-if: false\n{build}");
    let mut builds = 0;
    let mut savers = 0;
    for (name, text) in every_workflow() {
        let save_count = text.matches(&save).count();
        let ro_count = text.matches(&ro).count();
        assert_eq!(save_count + ro_count, text.matches(build).count(), "{name}");
        savers += save_count;
        builds += text.matches(build).count();
    }
    assert_eq!(builds, 16);
    assert_eq!(savers, 1);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven workflow gate-wiring integration test"
)]
fn application_selection_wiring_preserves_required_guards() {
    assert_eq!(PATH_JOBS.len(), 5);
    let mut selections = vec![
        ("ci.yml".to_owned(), "aus-accounting-mcp"),
        (
            "ci-lodgeit-adapter.yml".to_owned(),
            "lodgeit-calculator-adapter",
        ),
    ];
    selections.extend(PATH_JOBS.iter().map(|name| (format!("{name}.yml"), *name)));
    for (name, app) in selections {
        let text = workflow(&name);
        let changes = job_block(&text, "changes");
        assert!(changes.contains("fetch-depth: 2"), "{name}");
        assert!(changes.contains("persist-credentials: false"), "{name}");
        assert!(
            changes.contains("run: cargo build --locked --quiet"),
            "{name}"
        );
        assert!(
            changes.contains(&format!(
                r#"run: tools/ci-tools/target/debug/ci-tools app-ci select {app} >> "$GITHUB_OUTPUT""#
            )),
            "{name}"
        );
        assert!(
            changes.contains("run: ${{ steps.select.outputs.run }}"),
            "{name}"
        );
        let jobs = SELECTED_JOBS
            .iter()
            .find(|(selection, _)| *selection == app)
            .unwrap()
            .1;
        for job_name in jobs {
            let job = job_block(&text, job_name);
            assert!(job.contains("needs: changes\n"), "{name} {job_name}");
            let mut condition = "if: needs.changes.result == 'success'".to_owned();
            if (app, *job_name) != ("aus-accounting-mcp", "test") {
                condition += " && needs.changes.outputs.run == 'true'";
            }
            assert!(job.contains(&format!("{condition}\n")), "{name} {job_name}");
            // A job-level continue-on-error would hide a failure from the gate. The
            // tool install steps use a step-level one, with a retry step after it.
            assert!(
                !job.contains("\n    continue-on-error"),
                "{name} {job_name}"
            );
        }
        let gate_text = gate_job(&name);
        let selected = if name == "ci.yml" {
            format!("{app} crates")
        } else {
            app.to_owned()
        };
        assert!(
            gate_text.contains("run: cargo build --locked --quiet"),
            "{name}"
        );
        assert!(
            gate_text.contains(&format!(
                "run: tools/ci-tools/target/debug/ci-tools app-ci gate {selected}\n"
            )),
            "{name}"
        );
        assert!(
            gate_text.contains(&format!(
                "check-gates .github/workflows/{name} {} --no-results",
                gate(&name)
            )),
            "{name}"
        );
        if name == "ci.yml" {
            assert!(!job_block(&text, "packages").contains("needs: changes"));
            let crates = job_block(&text, "crates");
            assert!(crates.contains("fetch-depth: 2"));
            assert!(crates.contains(
                r#"run: tools/ci-tools/target/debug/ci-tools app-ci select crates >> "$GITHUB_OUTPUT""#
            ));
            assert!(crates.contains("run: ${{ steps.select.outputs.run }}"));
            assert!(crates.contains("parity-run: ${{ steps.select.outputs.parity-run }}"));
            assert!(crates.contains("parity-engines: ${{ steps.select.outputs.parity-engines }}"));
            assert!(job_block(&text, "rust").contains(
                "if: needs.crates.result == 'success' && needs.crates.outputs.run == 'true'"
            ));
            let parity = job_block(&text, "umbrella-parity");
            assert!(parity.contains("needs: [crates, rust]"));
            assert!(parity.contains(
                "if: needs.crates.result == 'success' && needs.rust.result == 'success' && needs.crates.outputs.parity-run == 'true'"
            ));
            assert!(parity.contains(
                "AU_ACCOUNTING_PARITY_ENGINES: ${{ needs.crates.outputs.parity-engines }}"
            ));
        }
    }
    let owner = workflow("boundaries.yml");
    assert!(owner.contains("run: uv run --locked --group dev pytest"));
    assert!(owner.contains("needs: [boundaries, root-checks, fixture-screen, ci-tools]"));
    assert!(
        job_block(&owner, "ci-tools")
            .contains("run: cargo llvm-cov --locked --fail-under-lines 100")
    );
    assert!(job_block(&owner, "fixture-screen").contains("run: cargo test --locked --release"));
}

#[test]
fn every_gate_runs_the_check_on_its_own_workflow_and_needs_every_job() {
    let call =
        Regex::new(r#"(?m)^          "\$RUNNER_TEMP/release-policy" check-gates (\S+) (\S+)(.*)$"#)
            .unwrap();
    let needs = Regex::new(r"(?m)^    needs: \[(.*)\]$").unwrap();
    for (name, gate) in GATES {
        let job = gate_job(name);
        assert!(job.contains("if: always()"), "{name}");
        assert!(job.contains("fetch-depth: 2"), "{name}");
        let called = call.captures(&job).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(
            (&called[1], &called[2]),
            (format!(".github/workflows/{name}").as_str(), gate),
            "{name}"
        );
        let listed: BTreeSet<String> = needs.captures(&job).unwrap_or_else(|| panic!("{name}"))[1]
            .split(',')
            .map(|job| job.trim().to_owned())
            .collect();
        // check-gates exempts every argument after --exempt.
        let exempt: BTreeSet<String> = called[3]
            .split_once("--exempt")
            .map_or("", |(_, after)| after)
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let mut ids = job_ids(&workflow(name));
        ids.remove(gate);
        assert_eq!(&ids - &exempt, listed, "{name}");
    }
}

// On a pull request the command reads every base workflow, so a workflow it
// cannot read, or a job name it cannot rule out, passes its own pull request and
// then fails the gates of every later one, including the fix. Refuse both on the
// pull request that adds them.

#[test]
fn every_workflow_is_readable_with_no_name_that_could_be_a_gate() {
    let contexts = gate_contexts();
    for (name, text) in every_workflow() {
        assert_eq!(unresolved_names(&text, &contexts), Ok(Vec::new()), "{name}");
    }
}

#[test]
fn the_guard_refuses_what_locks_the_gates_out() {
    let contexts = gate_contexts();
    let job = "  build:\n    runs-on: ubuntu-latest\n";
    let named = |name: &str| {
        format!("on: push\njobs:\n  build:\n    name: {name}\n    runs-on: ubuntu-latest\n")
    };
    assert_eq!(
        unresolved_names(&named("${{ matrix.name }}"), &contexts),
        Ok(vec!["${{ matrix.name }}".to_owned()])
    );
    assert_eq!(
        unresolved_names(&named("Analyze ${{ matrix.name }}"), &contexts),
        Ok(Vec::new())
    );
    for broken in [
        format!("on: push\njobs: # every job\n{job}"),
        format!("on: push\njobs:\n{job}{job}"),
        format!("on: push\njobs:\n{job}    runs-on: windows-latest\n"),
        "on: push\njobs:\n  build:\n    name: >\n      Build\n".to_owned(),
        "on: push\njobs:\n  build:\n    name: Build\n      it\n".to_owned(),
    ] {
        assert!(unresolved_names(&broken, &contexts).is_err(), "{broken}");
    }
}

#[test]
fn every_gate_verifies_the_same_pinned_archive_before_running_it() {
    let pin = Regex::new(r"(?m)^          (POLICY_VERSION|POLICY_SHA256): (.+)$").unwrap();
    let mut pins = BTreeSet::new();
    for (name, gate) in GATES {
        let job = job_block(&workflow(name), gate);
        assert_eq!(job.matches(CALL).count(), 1, "{name}");
        let before = job.split(CALL).next().unwrap();
        let (_, script) = before.rsplit_once("        run: |\n").unwrap();
        let expected: Vec<String> = DOWNLOAD
            .iter()
            .map(|line| format!("          {line}"))
            .collect();
        assert_eq!(script.lines().collect::<Vec<_>>(), expected, "{name}");
        pins.insert(
            pin.captures_iter(&job)
                .map(|found| (found[1].to_owned(), found[2].to_owned()))
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(pins.len(), 1, "{pins:?}");
    let keys: Vec<&str> = pins
        .first()
        .unwrap()
        .iter()
        .map(|(key, _)| key.as_str())
        .collect();
    assert_eq!(keys, ["POLICY_VERSION", "POLICY_SHA256"]);
    let copies: Vec<String> = every_workflow()
        .into_iter()
        .flat_map(|(name, text)| vec![name; text.matches("POLICY_SHA256: ").count()])
        .collect();
    assert_eq!(copies.len(), GATES.len(), "{copies:?}");
}
