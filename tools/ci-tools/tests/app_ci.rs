// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools app-ci`, with the application selection, merge and gate cases
//! that exercised `.github/ci/app_ci.py`.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use ci_tools::app_ci::{
    self, CrateSelection, DEPENDENCIES, PACKAGES, PATH_JOBS, SELECTED_JOBS, changed_paths,
    check_results, crate_dependencies, path_selected, select_crates, selector, should_run,
    trigger_paths,
};
use ci_tools::crates::{Stop, crates, linked};
use ci_tools::package::SHARED_PATHS;
use common::{git, repo, write};
use serde_json::{Value, json};
use tempfile::TempDir;

#[path = "app_ci/gates.rs"]
mod gates;
#[path = "app_ci/selection.rs"]
mod selection;

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

/// Exit code, stdout and stderr of `app-ci <args>` on `root` with `env`.
fn app(root: &Path, args: &[&str], env: &[(&str, &str)]) -> (u8, String, String) {
    let lookup = |name: &str| {
        env.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = app_ci::run(root, &strings(args), &lookup, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn packages(selection: &CrateSelection) -> Vec<String> {
    selection
        .crates
        .iter()
        .map(|row| row[0].1.clone())
        .collect()
}

/// The CI_PATHS block a workflow's changes job passes to `app-ci select`.
fn ci_paths(workflow: &str) -> String {
    let text = std::fs::read_to_string(repo().join(".github/workflows").join(workflow)).unwrap();
    let (_, block) = text.split_once("CI_PATHS: |\n").expect("a CI_PATHS block");
    block
        .lines()
        .take_while(|line| line.starts_with("            "))
        .map(|line| format!("{line}\n"))
        .collect()
}

fn crate_at(root: &Path, rel: &str, name: &str, deps: &str) {
    write(root, &format!("{rel}/src/main.rs"), "fn main() {}\n");
    write(
        root,
        &format!("{rel}/Cargo.toml"),
        &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n[dependencies]\n{deps}"),
    );
}

#[test]
fn dependencies_match_the_manifests() {
    let root = repo();
    let mut known = BTreeSet::new();
    let mut cargo_pins = BTreeMap::new();
    for entry in std::fs::read_dir(root.join("packages")).unwrap().flatten() {
        let dir = entry.path();
        for file in ["pyproject.toml", "Cargo.toml"] {
            if let Ok(text) = std::fs::read_to_string(dir.join(file)) {
                let data: toml::Table = toml::from_str(&text).unwrap();
                let table = if file == "Cargo.toml" {
                    "package"
                } else {
                    "project"
                };
                let name = data[table]["name"].as_str().unwrap();
                known.insert(name.to_owned());
                if table == "package" {
                    let version = data[table]["version"].as_str().unwrap();
                    cargo_pins.insert(name.to_owned(), format!("={version}"));
                }
            }
        }
    }
    assert!(
        PACKAGES.iter().all(|name| known.contains(*name)),
        "{known:?}"
    );
    for (app, expected) in DEPENDENCIES {
        let text = std::fs::read_to_string(root.join("apps").join(app).join("Cargo.toml")).unwrap();
        let data: toml::Table = toml::from_str(&text).unwrap();
        let links: BTreeSet<&str> = data["dependencies"]
            .as_table()
            .unwrap()
            .iter()
            .filter(|(name, spec)| spec.get("path").is_some() && known.contains(name.as_str()))
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(links, expected.iter().copied().collect(), "{app}");
        // Cargo strips local paths when packaging the server. Its registry
        // dependencies must select the exact engines tested in this checkout.
        if app == app_ci::MCP {
            for name in links {
                let pin = data["dependencies"][name]
                    .get("version")
                    .and_then(toml::Value::as_str);
                assert_eq!(pin, Some(cargo_pins[name].as_str()), "{app} pins {name}");
            }
        }
    }
}

#[test]
fn only_known_unrelated_components_can_skip() {
    for (app, dependencies) in DEPENDENCIES {
        let mut unrelated: Vec<String> = PACKAGES
            .iter()
            .filter(|name| !dependencies.contains(name))
            .map(|name| format!("packages/{name}/docs/notes.md"))
            .collect();
        unrelated.extend(
            DEPENDENCIES
                .iter()
                .filter(|(name, _)| *name != app)
                .map(|(name, _)| format!("apps/{name}/docs/notes.md")),
        );
        assert!(!should_run(app, &unrelated));
        let mut relevant = strings(&[
            &format!("apps/{app}/docs/REFERENCE.md"),
            "tests/test_components.py",
            ".github/workflows/ci.yml",
        ]);
        relevant.extend(SHARED_PATHS.iter().map(|path| (*path).to_owned()));
        relevant.extend(
            dependencies
                .iter()
                .map(|name| format!("packages/{name}/module.py")),
        );
        relevant.extend(strings(&[
            "new.py",
            "docs/new.md",
            "apps/new/module.py",
            "packages/new/module.py",
            "/absolute/file",
            "../notes",
            "",
            "packages/solomons-sword/../module.py",
            "packages//file",
        ]));
        for path in relevant {
            let mut paths = unrelated.clone();
            paths.push(path.clone());
            assert!(should_run(app, &paths), "{app} {path}");
        }
        assert!(should_run(app, &[]));
    }
}

#[test]
fn crates_skip_only_for_known_paths_they_do_not_read() {
    let root = repo();
    let runs = |paths: &[String]| select_crates(paths, &root).unwrap().run;
    let unrelated = strings(&[
        "apps/lodgeit-calculator-adapter/src/main.rs",
        "tests/test_components.py",
        "tools/fixture-screen/src/main.rs",
    ]);
    assert!(!runs(&unrelated));
    let mut paths: Vec<String> = crates(&root, true)
        .unwrap()
        .iter()
        .map(|row| format!("{}/{}/README.md", row[1].1, row[0].1))
        .collect();
    paths.extend(SHARED_PATHS.iter().map(|path| (*path).to_owned()));
    paths.extend(strings(&[
        ".github/ci/app_ci.py",
        "Cargo.toml",
        ".cargo/config.toml",
        "docs/new.md",
        "",
        "../notes",
        "tests/../packages/gst-review/src/lib.rs",
    ]));
    for path in paths {
        let mut changed = unrelated.clone();
        changed.push(path.clone());
        assert!(runs(&changed), "{path}");
    }
    assert!(runs(&[]));
}

/// A repository on main with one application file and one unrelated file.
fn application() -> TempDir {
    let scratch = TempDir::new().unwrap();
    let root = scratch.path();
    write(root, OWN, "same content\n");
    write(root, OTHER, "same content\n");
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "base"]);
    scratch
}

const OWN: &str = "apps/aus-accounting-mcp/module.py";
const OTHER: &str = "packages/solomons-sword/notes.md";

fn merge(root: &Path) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "--allow-empty", "-m", "feature"]);
    git(root, &["checkout", "-q", "main"]);
    git(root, &["merge", "-q", "--no-ff", "--no-edit", "feature"]);
}

fn select(root: &Path, event: &str, name: &str, env: &[(&str, &str)]) -> String {
    let mut env = env.to_vec();
    env.push(("GITHUB_EVENT_NAME", event));
    let (code, out, err) = app(root, &["select", name], &env);
    assert_eq!(code, 0, "{err}");
    let reason = if out == "run=true\n" {
        "relevant or unknown change"
    } else {
        "only known unrelated paths"
    };
    assert_eq!(err, format!("Application checks: {reason}\n"));
    out.trim().to_owned()
}

#[test]
fn irrelevant_merge_can_skip_but_other_events_and_feature_heads_run() {
    let scratch = application();
    let root = scratch.path();
    git(root, &["checkout", "-q", "-b", "feature"]);
    write(root, OWN, "earlier relevant commit\n");
    git(root, &["commit", "-q", "-am", "relevant"]);
    write(root, OTHER, "later unrelated commit\n");
    git(root, &["commit", "-q", "-am", "unrelated"]);
    assert_eq!(select(root, "pull_request", app_ci::MCP, &[]), "run=true");
    // Restore the app so this merge differs from main only in the unrelated component.
    write(root, OWN, "same content\n");
    merge(root);
    assert_eq!(select(root, "pull_request", app_ci::MCP, &[]), "run=false");
    for event in ["push", "workflow_dispatch", "", "schedule"] {
        assert_eq!(select(root, event, app_ci::MCP, &[]), "run=true", "{event}");
    }
    // The merge object still lists its parents, but a shallow checkout has no base.
    let head = git(root, &["rev-parse", "HEAD"]);
    std::fs::write(root.join(".git/shallow"), head).unwrap();
    assert_eq!(select(root, "pull_request", app_ci::MCP, &[]), "run=true");
}

#[test]
fn renames_include_both_roots_in_each_direction() {
    for (old, new) in [
        (OWN, format!("{OTHER}.moved")),
        (OTHER, format!("{OWN}.moved")),
    ] {
        let scratch = application();
        let root = scratch.path();
        git(root, &["checkout", "-q", "-b", "feature"]);
        std::fs::rename(root.join(old), root.join(&new)).unwrap();
        merge(root);
        let mut found = changed_paths(root);
        found.sort();
        let mut expected = vec![old.to_owned(), new];
        expected.sort();
        assert_eq!(found, expected);
        assert_eq!(select(root, "pull_request", app_ci::MCP, &[]), "run=true");
    }
}

#[test]
fn a_merge_runs_path_jobs_only_when_it_changes_a_former_trigger_path() {
    let patterns = ci_paths("devcontainer.yml");
    let paths = [("CI_PATHS", patterns.as_str())];
    let scratch = application();
    let root = scratch.path();
    git(root, &["checkout", "-q", "-b", "feature"]);
    write(root, OTHER, "unrelated\n");
    merge(root);
    assert_eq!(
        select(root, "pull_request", "devcontainer", &paths),
        "run=false"
    );
    for event in ["push", "workflow_dispatch", "schedule"] {
        assert_eq!(select(root, event, "devcontainer", &paths), "run=true");
    }
    // A missing or blank CI_PATHS fails the changes job rather than skipping the jobs.
    for event in ["pull_request", "push"] {
        for blank in [&[][..], &[("CI_PATHS", " \n")][..]] {
            let mut env = blank.to_vec();
            env.push(("GITHUB_EVENT_NAME", event));
            assert_eq!(
                app(root, &["select", "devcontainer"], &env),
                (1, String::new(), "CI_PATHS names no paths\n".into())
            );
        }
    }
    git(root, &["checkout", "-q", "-B", "feature"]);
    write(root, ".devcontainer/devcontainer.json", "{}\n");
    merge(root);
    assert_eq!(
        select(root, "pull_request", "devcontainer", &paths),
        "run=true"
    );
}

#[test]
fn empty_merge_and_non_repository_run_all() {
    let scratch = application();
    let root = scratch.path();
    git(root, &["checkout", "-q", "-b", "feature"]);
    merge(root);
    assert_eq!(select(root, "pull_request", app_ci::MCP, &[]), "run=true");
    let blank = TempDir::new().unwrap();
    assert!(changed_paths(blank.path()).is_empty());
}

#[test]
fn nul_paths_survive_unusual_filenames_and_root_or_single_parents_run_all() {
    let scratch = application();
    let root = scratch.path();
    // A root commit and a commit with one parent have no merge to compare.
    assert!(changed_paths(root).is_empty());
    write(root, OTHER, "next\n");
    git(root, &["commit", "-q", "-am", "single"]);
    assert!(changed_paths(root).is_empty());
    git(root, &["checkout", "-q", "-b", "feature"]);
    let unusual = if cfg!(unix) {
        "packages/solomons-sword/a\nb\t-é.md"
    } else {
        "packages/solomons-sword/b -é.md"
    };
    write(root, unusual, "x\n");
    write(root, "apps/aus-accounting-mcp/-option.py", "x\n");
    merge(root);
    let mut found = changed_paths(root);
    found.sort();
    assert_eq!(found, ["apps/aus-accounting-mcp/-option.py", unusual]);
    // An octopus merge has 3 parents.
    for branch in ["one", "two"] {
        git(root, &["checkout", "-q", "-b", branch, "main~1"]);
        write(root, &format!("{branch}.md"), "x\n");
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "-m", branch]);
    }
    git(root, &["checkout", "-q", "main"]);
    git(root, &["merge", "-q", "--no-edit", "one", "two"]);
    assert!(changed_paths(root).is_empty());
}

fn app_cli(root: &Path, args: &[&str], raw: &str) -> (u8, String, String) {
    app(
        root,
        args,
        &[("RESULTS", raw), ("GITHUB_EVENT_NAME", "pull_request")],
    )
}

#[test]
fn the_mcp_matrix_keeps_coverage_and_limits_macos_runs() {
    let blank = TempDir::new().unwrap();
    let baseline = "{\"os\":\"ubuntu-latest\",\"python\":\"3.14\"},{\"os\":\"ubuntu-latest\",\"python\":\"3.15\"},{\"os\":\"windows-latest\",\"python\":\"3.14\"}";
    for (event, git_ref, macos) in [
        ("pull_request", "refs/pull/1/merge", false),
        ("workflow_dispatch", "refs/heads/main", false),
        ("push", "refs/heads/other", false),
        ("push", "refs/heads/main", true),
        ("schedule", "refs/heads/main", true),
    ] {
        let extra = if macos {
            ",{\"os\":\"macos-latest\",\"python\":\"3.14\"}"
        } else {
            ""
        };
        let found = app(
            blank.path(),
            &["mcp-python-matrix"],
            &[("GITHUB_EVENT_NAME", event), ("GITHUB_REF", git_ref)],
        );
        assert_eq!(
            found,
            (
                0,
                format!("matrix={{\"include\":[{baseline}{extra}]}}\n"),
                String::new()
            )
        );
    }
    // An unrelated pull request keeps the Linux 3.14 row and its coverage upload.
    let found = app(
        blank.path(),
        &["mcp-python-matrix"],
        &[
            ("GITHUB_EVENT_NAME", "pull_request"),
            ("CI_APP_SELECTED", "false"),
        ],
    );
    assert_eq!(
        found.1,
        "matrix={\"include\":[{\"os\":\"ubuntu-latest\",\"python\":\"3.14\"}]}\n"
    );
}

#[test]
fn anything_else_is_a_usage_error() {
    let blank = TempDir::new().unwrap();
    let usage =
        "usage: ci-tools app-ci select <app> | gate <app> [<app> ...] | mcp-python-matrix\n";
    for args in [
        &[][..],
        &["select"],
        &["select", "unknown"],
        &["select", "crates", "x"],
        &["mcp-python-matrix", "x"],
        &["other"],
    ] {
        assert_eq!(
            app(blank.path(), args, &[]),
            (2, String::new(), usage.into()),
            "{args:?}"
        );
    }
}

#[test]
fn the_repository_selects_through_the_command() {
    let done = Command::new(env!("CARGO_BIN_EXE_ci-tools"))
        .args(["app-ci", "select", app_ci::MCP])
        .env_remove("GITHUB_EVENT_NAME")
        .output()
        .unwrap();
    assert_eq!(
        (done.status.code(), done.stdout.as_slice()),
        (Some(0), &b"run=true\n"[..])
    );
    assert_eq!(
        done.stderr,
        b"Application checks: relevant or unknown change\n"
    );
    // The process environment reaches the command.
    let done = Command::new(env!("CARGO_BIN_EXE_ci-tools"))
        .args(["app-ci", "mcp-python-matrix"])
        .env("GITHUB_EVENT_NAME", "pull_request")
        .env("CI_APP_SELECTED", "false")
        .output()
        .unwrap();
    assert_eq!(
        (done.status.code(), done.stdout.as_slice()),
        (
            Some(0),
            &b"matrix={\"include\":[{\"os\":\"ubuntu-latest\",\"python\":\"3.14\"}]}\n"[..]
        )
    );
    // A byte that is not UTF-8 arrives as U+FFFD.
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let results = b"{\"x\xff\": {\"result\": \"failure\"}, \"changes\": {\"result\": \"success\", \"outputs\": {\"run\": \"false\"}}, \
            \"test\": {\"result\": \"success\"}, \"lint\": {\"result\": \"skipped\"}, \"dependency-audit\": {\"result\": \"skipped\"}}";
        let done = Command::new(env!("CARGO_BIN_EXE_ci-tools"))
            .args(["app-ci", "gate", app_ci::MCP])
            .env("GITHUB_EVENT_NAME", "pull_request")
            .env("RESULTS", std::ffi::OsStr::from_bytes(results))
            .output()
            .unwrap();
        let err = String::from_utf8(done.stderr).unwrap();
        assert_eq!(done.status.code(), Some(1));
        assert!(err.ends_with(": x\u{FFFD}\n"), "{err}");
    }
}
