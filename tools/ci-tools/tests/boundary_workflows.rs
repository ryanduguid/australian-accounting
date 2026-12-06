// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The workflow side of the engine routing: every Python engine is called
//! with the same gates, the package path filter gets what it needs and the
//! release callers pin the reviewed policy. Moved from tests/test_boundaries.py;
//! tests/select_package.rs holds the selection cases these workflows run.

use std::collections::BTreeSet;
use std::path::Path;

use regex::Regex;

/// Each Python release caller and the directory it releases.
const RELEASE_CALLERS: [(&str, &str); 2] = [
    ("aus-accounting-mcp", "apps/aus-accounting-mcp"),
    ("lodgment-calendar", "packages/lodgment-calendar"),
];
/// The Python engine each ci-package.yml call names, and its import package.
const PYTHON_ENGINES: [(&str, &str); 1] = [("lodgment-calendar", "lodgmentcalendar")];

fn workflow(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.github/workflows")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

/// Path-filter keys in either block or flow-style `on` mappings.
fn trigger_path_filters(workflow: &str) -> Vec<String> {
    let on = Regex::new(r#"^(?:on|"on"|'on')\s*:(.*)$"#).unwrap();
    let key = Regex::new(r#"(?:^|[^\w-])['"]?(paths(?:-ignore)?)['"]?\s*:"#).unwrap();
    let lines: Vec<&str> = workflow.lines().collect();
    let mut trigger = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some(found) = on.captures(line) else {
            continue;
        };
        trigger.push(found.get(1).unwrap().as_str());
        for following in &lines[index + 1..] {
            if !following.is_empty()
                && !following.starts_with(char::is_whitespace)
                && !following.starts_with('#')
            {
                break;
            }
            trigger.push(following);
        }
        break;
    }
    key.captures_iter(&trigger.join("\n"))
        .map(|found| found[1].to_owned())
        .collect()
}

#[test]
fn ci_package_diffs_without_renames() {
    // git reports a detected rename as its destination alone, so a file moved
    // out of one package would leave that package's gates unrun even though it
    // lost source. The diff has to name both sides.
    assert!(workflow("ci-package.yml").contains("git diff --name-only --no-renames"));
}

#[test]
fn the_python_engine_list_matches_this_one() {
    // tests/test_boundaries.py keeps its own copy; a change to either side
    // fails here until both agree.
    let python = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/test_boundaries.py"),
    )
    .unwrap();
    let entries: String = PYTHON_ENGINES
        .iter()
        .map(|(name, module)| format!("    \"packages/{name}\": \"{module}\",\n"))
        .collect();
    assert!(python.contains(&format!("\nPYTHON_ENGINES = {{\n{entries}}}\n")));
}

#[test]
fn ci_package_asks_for_the_tag_on_every_main_push() {
    // The release gate needs the component's own push checks on the tagged
    // commit, so on main the selection also asks whether the version is tagged.
    let reusable = workflow("ci-package.yml");
    assert!(reusable.contains(r#"[ "$REF" = "refs/heads/main" ]"#));
    assert_eq!(reusable.matches(r#""${ON_MAIN[@]}""#).count(), 2);
}

#[test]
fn every_engine_is_called_with_the_same_gates() {
    let caller = workflow("ci.yml");
    // A trailing "# NOSONAR: reason" is a YAML comment, not part of the command.
    let reusable = Regex::new(r"[ \t]+# NOSONAR[^\n]*")
        .unwrap()
        .replace_all(&workflow("ci-package.yml"), "")
        .into_owned();

    assert!(caller.contains("uses: ./.github/workflows/ci-package.yml"));
    let called: BTreeSet<&str> = Regex::new(r"(?m)^          - package: (\S+)$")
        .unwrap()
        .captures_iter(&caller)
        .map(|found| found.get(1).unwrap().as_str())
        .collect();
    assert_eq!(
        called,
        PYTHON_ENGINES.iter().map(|(name, _)| *name).collect()
    );
    for (name, import) in PYTHON_ENGINES {
        assert!(
            caller.contains(&format!(
                "- package: {name}\n            import-name: {import}\n"
            )),
            "{name}"
        );
    }

    // The gate set every engine gets, and the declared Python floor and ceiling.
    // ruff, pyright and coverage read their scope from the engine's own
    // configuration, so the commands are identical for every engine.
    for gate in [
        "uv lock --check",
        "ruff check .\n",
        "uv run --locked --extra dev pyright\n",
        "uv run --locked --extra dev pytest\n",
        "--cov --cov-branch --cov-report=term-missing --cov-report=xml",
        "pip-audit --local --strict",
        "python -m build",
        r#"python: ["3.14", "3.15"]"#,
    ] {
        assert!(reusable.contains(gate), "{gate}");
    }

    // The wheel smoke installs the one built wheel by path, never by name.
    assert!(reusable.contains("wheels=(dist/*.whl)"));
    assert!(reusable.contains(r#"pip" install --no-index "${wheels[0]}""#));
    assert!(!reusable.contains("--find-links"));
}

#[test]
fn imported_diff_coverage_waits_for_a_mainline_baseline() {
    let reusable = workflow("ci-package.yml");
    // The gate is fail-closed on changed lines, and the sentinel it waits for
    // is the first held file of whichever engine is running.
    for line in [
        r#"sentinel="packages/$PACKAGE/${INCLUDE%%,*}""#,
        r#"git cat-file -e "origin/main:$sentinel""#,
        "--compare-branch=origin/main",
        "--branch-coverage",
        "--fail-under=100",
    ] {
        assert!(reusable.contains(line), "{line}");
    }
    // Release callers rely on the Python 3.14 test result to enforce both the
    // suite and its held-file coverage. Keep the check in that job.
    let test_job = reusable
        .split_once("\n  test:\n")
        .unwrap()
        .1
        .split("\n  test-windows:\n")
        .next()
        .unwrap();
    assert!(test_job.contains("matrix.python == '3.14' && inputs.changed-line-coverage != ''"));
    assert!(test_job.contains(r#"coverage xml --include="$INCLUDE" -o coverage.xml"#));
    assert!(test_job.contains("--branch-coverage --fail-under=100"));
    assert!(!reusable.contains("\n  changed-line-coverage:\n"));
}

#[test]
fn anchor_required_checks_are_not_suppressed_by_path_filters() {
    assert_eq!(
        trigger_path_filters(&workflow("ci.yml")),
        Vec::<String>::new()
    );

    let controls = [
        "on:\n  push:\n    paths: [packages/**]\njobs: {}\n",
        "on:\n  pull_request:\n    paths-ignore:\n      - docs/**\njobs: {}\n",
        "on: {push: {paths: [packages/**]}}\njobs: {}\n",
        "on: {pull_request: {paths-ignore: [docs/**]}}\njobs: {}\n",
    ];
    for control in controls {
        for quoted in ["on", "\"on\"", "'on'"] {
            let control = control.replacen("on:", &format!("{quoted}:"), 1);
            assert!(!trigger_path_filters(&control).is_empty(), "{control}");
        }
    }
}

#[test]
fn the_ci_tools_required_check_is_always_reported_under_its_own_name() {
    // The release callers require `boundaries.yml: ci-tools`. A trigger path
    // filter, a job-level `if:` or a `name:` override would leave that check
    // absent, skipped or renamed on a main push, and the release would stop.
    let text = workflow("boundaries.yml");
    assert_eq!(trigger_path_filters(&text), Vec::<String>::new());
    let job: Vec<&str> = text
        .split_once("\n  ci-tools:\n")
        .unwrap()
        .1
        .lines()
        .take_while(|line| line.is_empty() || line.starts_with("   "))
        .collect();
    assert!(job.contains(&"    steps:"));
    for key in ["if", "name"] {
        assert!(
            !job.iter()
                .any(|line| line.starts_with(&format!("    {key}:"))),
            "{key}"
        );
    }
}

#[test]
fn release_callers_pin_the_reviewed_policy_and_matching_identity() {
    let pin = Regex::new(
        r"(?m)^\s*uses: ryanduguid/release-policy/\.github/workflows/release-python\.yml@[0-9a-f]{40}\s*$",
    )
    .unwrap();
    for (component, source_directory) in RELEASE_CALLERS {
        let text = workflow(&format!("release-{component}.yml"));
        // tests/release.rs holds the callers to one pin.
        assert!(pin.is_match(&text), "{component}");
        // Whole lines, not substrings: a substring also accepts
        // `source-directory: packages/example-old` and `tag-prefix:
        // example-preview`, so the check passed while the release workflow
        // named the wrong directory or tag prefix.
        for (key, value) in [
            ("source-directory", source_directory),
            ("tag-prefix", component),
        ] {
            let line =
                Regex::new(&format!(r"(?m)^\s*{key}:\s*{}\s*$", regex::escape(value))).unwrap();
            assert!(line.is_match(&text), "{component} {key}");
        }
    }
}
