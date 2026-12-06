// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools app-ci`, with the application selection, merge and gate cases
//! that exercised `.github/ci/app_ci.py`.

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
use serde_json::{Value, json};
use tempfile::TempDir;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn git(cwd: &Path, args: &[&str]) -> Vec<u8> {
    let done = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .envs([
            ("GIT_AUTHOR_NAME", "t"),
            ("GIT_AUTHOR_EMAIL", "t@example.invalid"),
            ("GIT_COMMITTER_NAME", "t"),
            ("GIT_COMMITTER_EMAIL", "t@example.invalid"),
        ])
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    done.stdout
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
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
                known.insert(data[table]["name"].as_str().unwrap().to_owned());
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

#[test]
fn crates_link_only_each_other_by_path() {
    // Per-crate selection walks local path dependencies across this set, so a
    // path dependency outside them would change a crate without selecting it.
    let root = repo();
    let matrix: Vec<PathBuf> = crates(&root, true)
        .unwrap()
        .iter()
        .map(|row| root.join(&row[1].1).join(&row[0].1).canonicalize().unwrap())
        .collect();
    for directory in &matrix {
        let done = Command::new("cargo")
            .args([
                "metadata",
                "--no-deps",
                "--offline",
                "--format-version",
                "1",
            ])
            .current_dir(directory)
            .output()
            .unwrap();
        assert!(
            done.status.success(),
            "{}",
            String::from_utf8_lossy(&done.stderr)
        );
        let metadata: Value = serde_json::from_slice(&done.stdout).unwrap();
        for package in metadata["packages"].as_array().unwrap() {
            for dependency in package["dependencies"].as_array().unwrap() {
                if let Some(path) = dependency["path"].as_str() {
                    let path = Path::new(path).canonicalize().unwrap();
                    assert!(matrix.iter().any(|dir| path.starts_with(dir)), "{path:?}");
                }
            }
        }
    }
}

#[test]
fn per_crate_selection_resolves_transitive_dependents_and_parity() {
    let root = repo();
    let all_names: Vec<String> = crates(&root, true)
        .unwrap()
        .iter()
        .map(|row| row[0].1.clone())
        .collect();
    let linked_engines = linked(&root).unwrap();
    let select = |paths: &[&str]| select_crates(&strings(paths), &root).unwrap();

    // Single engine linked by both au-accounting and aus-accounting-mcp.
    let tax = select(&["packages/australian-tax-calculators/src/lib.rs"]);
    assert!(tax.run && tax.parity_run && !tax.all_parity);
    assert_eq!(
        packages(&tax),
        [
            "au-accounting",
            "aus-accounting-mcp",
            "australian-tax-calculators"
        ]
    );
    assert_eq!(tax.parity_engines, ["australian-tax-calculators"]);
    // Single engine linked only by au-accounting.
    let solomons = select(&["packages/solomons-sword/src/lib.rs"]);
    assert_eq!(packages(&solomons), ["au-accounting", "solomons-sword"]);
    assert!(solomons.parity_run && !solomons.all_parity);
    assert_eq!(solomons.parity_engines, ["solomons-sword"]);
    // Multiple engines combine their parity set cleanly.
    let pair = select(&[
        "packages/div7a-loan-review/src/lib.rs",
        "packages/payday-super-checker/src/lib.rs",
    ]);
    assert_eq!(
        packages(&pair),
        [
            "au-accounting",
            "aus-accounting-mcp",
            "div7a-loan-review",
            "payday-super-checker"
        ]
    );
    assert!(pair.parity_run && !pair.all_parity);
    assert_eq!(
        pair.parity_engines,
        ["div7a-loan-review", "payday-super-checker"]
    );
    // An MCP-only change runs only aus-accounting-mcp and skips umbrella-parity.
    let mcp = select(&["apps/aus-accounting-mcp/tests/native_candidate.rs"]);
    assert!(mcp.run && !mcp.parity_run);
    assert_eq!(packages(&mcp), ["aus-accounting-mcp"]);
    assert!(mcp.parity_engines.is_empty());
    // lodgment-calendar feeds aus-accounting-mcp, not au-accounting.
    let cal = select(&["packages/lodgment-calendar/src/lib.rs"]);
    assert_eq!(packages(&cal), ["aus-accounting-mcp", "lodgment-calendar"]);
    assert!(!cal.parity_run);
    // The standalone rates dataset runs only itself.
    let rates = select(&["packages/au-tax-rates-data/src/main.rs"]);
    assert_eq!(packages(&rates), ["au-tax-rates-data"]);
    assert!(!rates.parity_run);
    // A direct change to au-accounting rebuilds every linked engine for full parity.
    let umbrella = select(&["apps/au-accounting/src/main.rs"]);
    let mut expected = vec!["au-accounting".to_owned()];
    expected.extend(linked_engines.iter().cloned());
    assert_eq!(packages(&umbrella), expected);
    assert!(umbrella.parity_run && umbrella.all_parity);
    assert_eq!(umbrella.parity_engines, linked_engines);
    // Known unrelated paths skip both rust and umbrella-parity.
    let unrelated = select(&[
        "apps/lodgeit-calculator-adapter/src/dial.rs",
        "tests/test_components.py",
        "tools/fixture-screen/src/main.rs",
    ]);
    assert!(!unrelated.run && !unrelated.parity_run && unrelated.crates.is_empty());
    // Shared, workflow, root, unknown, invalid or empty paths fail closed to all crates.
    for paths in [
        &[][..],
        &[".github/workflows/ci.yml"],
        &[".github/ci/app_ci.py"],
        &[SHARED_PATHS[0]],
        &["Cargo.toml"],
        &["Cargo.lock"],
        &["deny.toml"],
        &["docs/new.md"],
        &["packages/solomons-sword/../gst-review/src/lib.rs"],
        &[""],
    ] {
        let full = select(paths);
        assert!(full.run && full.parity_run && full.all_parity, "{paths:?}");
        assert_eq!(packages(&full), all_names);
        assert_eq!(full.parity_engines, linked_engines);
    }
}

#[test]
fn per_crate_selection_handles_multi_hop_and_escaping_path_deps() {
    let scratch = TempDir::new().unwrap();
    let root = scratch.path();
    crate_at(root, "packages/leaf", "leaf", "");
    crate_at(
        root,
        "packages/mid",
        "mid",
        "leaf = { path = \"../leaf\" }\n",
    );
    crate_at(root, "packages/unrelated", "unrelated", "");
    crate_at(
        root,
        "apps/au-accounting",
        "au-accounting",
        "mid = { path = \"../../packages/mid\" }\n",
    );
    let leaf = strings(&["packages/leaf/src/main.rs"]);
    let selected = select_crates(&leaf, root).unwrap();
    assert_eq!(packages(&selected), ["au-accounting", "leaf", "mid"]);
    assert!(selected.parity_run && selected.all_parity);
    assert_eq!(selected.parity_engines, ["mid"]);
    // A path dependency escaping the ci.yml crate set fails closed to all crates.
    crate_at(root, "tools/shared", "shared", "");
    crate_at(
        root,
        "packages/mid",
        "mid",
        "leaf = { path = \"../leaf\" }\nshared = { path = \"../../tools/shared\" }\n",
    );
    assert_eq!(crate_dependencies(root, true), Ok(None));
    let fallback = select_crates(&leaf, root).unwrap();
    assert_eq!(
        packages(&fallback),
        ["au-accounting", "leaf", "mid", "unrelated"]
    );
    assert!(fallback.all_parity);
}

#[test]
fn dependencies_follow_every_table_and_candidate_file() {
    let scratch = TempDir::new().unwrap();
    let root = scratch.path();
    crate_at(root, "packages/a", "a", "");
    crate_at(root, "packages/b", "b", "");
    crate_at(root, "packages/c", "c", "");
    crate_at(root, "packages/d", "d", "");
    // Target, dev and nested manifests; target folders and other values are skipped.
    write(
        root,
        "apps/au-accounting/Cargo.toml",
        "[package]\nname = \"au-accounting\"\n[package.metadata.ci]\ncandidate-files = [\"packages/d/x\", \"apps/au-accounting/y\"]\n\
         [dependencies]\nserde = \"1\"\nself = { path = \"src\" }\nn = { path = 1 }\n[dev-dependencies]\na = { path = \"../../packages/a\" }\ne = { path = \"./../../packages/missing/../b\" }\n\
         [target.'cfg(unix)'.dependencies]\nb = { path = \"../../packages/b\" }\n[target.x]\ny = 1\n[build-dependencies]\n",
    );
    write(root, "apps/au-accounting/src/main.rs", "");
    write(
        root,
        "apps/au-accounting/fuzz/Cargo.toml",
        "[dependencies]\nc = { path = \"../../../packages/c\" }\n",
    );
    write(
        root,
        "apps/au-accounting/target/Cargo.toml",
        "[dependencies]\nz = { path = \"/nowhere\" }\n",
    );
    let deps = crate_dependencies(root, true).unwrap().unwrap();
    let names = |items: &[&str]| {
        items
            .iter()
            .map(|item| (*item).to_owned())
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(deps["au-accounting"], names(&["a", "b", "c", "d"]));
    assert_eq!(deps["a"], BTreeSet::new());
    // A candidate file outside the crates fails closed.
    write(
        root,
        "packages/a/Cargo.toml",
        "[package]\nname = \"a\"\n[package.metadata.ci]\ncandidate-files = \"docs/x\"\n",
    );
    assert_eq!(crate_dependencies(root, true), Ok(None));
    // A manifest it cannot read stops it.
    write(root, "packages/a/Cargo.toml", "[package]\nname = \"a\"\n");
    write(root, "packages/a/nested/Cargo.toml", "[dependencies\n");
    // The path is the checkout's, also from a root that is not canonical, as the binary's.
    let stop = crate_dependencies(&root.join("packages").join(".."), true).unwrap_err();
    assert!(
        matches!(&stop, Stop::Failed(why) if why.starts_with("packages/a/nested/Cargo.toml: ")),
        "{stop:?}"
    );
    // Off a pull request nothing changed is known, so the walk is skipped.
    assert_eq!(app(root, &["select", "crates"], &[]).0, 0);
}

#[test]
fn select_crates_cli_outputs_scoped_matrix_and_full_matrix_off_pr() {
    let scratch = TempDir::new().unwrap();
    let root = scratch.path();
    crate_at(root, "packages/eng-a", "eng-a", "");
    crate_at(root, "packages/eng-b", "eng-b", "");
    crate_at(
        root,
        "apps/mcp",
        "mcp",
        "eng-a = { path = \"../../packages/eng-a\" }\n",
    );
    crate_at(
        root,
        "apps/au-accounting",
        "au-accounting",
        "eng-a = { path = \"../../packages/eng-a\" }\neng-b = { path = \"../../packages/eng-b\" }\n",
    );
    write(root, "tests/test_root.py", "# ok\n");
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "base"]);
    let run_merge = |rel: &str, content: &str, event: &str| -> BTreeMap<String, String> {
        git(root, &["checkout", "-q", "-B", "feature", "main"]);
        write(root, rel, content);
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "-m", "change"]);
        git(root, &["checkout", "-q", "main"]);
        git(root, &["merge", "-q", "--no-ff", "--no-edit", "feature"]);
        let (code, out, err) = app(root, &["select", "crates"], &[("GITHUB_EVENT_NAME", event)]);
        assert_eq!(code, 0, "{err}");
        git(root, &["reset", "--hard", "-q", "HEAD^1"]);
        out.lines()
            .map(|line| {
                line.split_once('=')
                    .map(|(k, v)| (k.to_owned(), v.to_owned()))
                    .unwrap()
            })
            .collect()
    };
    let names = |matrix: &str| -> Vec<String> {
        let value: Value = serde_json::from_str(matrix).unwrap();
        value["include"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["package"].as_str().unwrap().to_owned())
            .collect()
    };
    let pr_eng = run_merge(
        "packages/eng-a/src/main.rs",
        "fn main() { /* a */ }\n",
        "pull_request",
    );
    assert_eq!(
        (pr_eng["run"].as_str(), pr_eng["parity-run"].as_str()),
        ("true", "true")
    );
    assert_eq!(
        names(&pr_eng["ci-matrix"]),
        ["au-accounting", "mcp", "eng-a"]
    );
    assert_eq!(
        (
            pr_eng["parity"].as_str(),
            pr_eng["parity-count"].as_str(),
            pr_eng["parity-engines"].as_str()
        ),
        ("{eng-a,au-accounting}", "2", "eng-a")
    );
    let pr_mcp = run_merge(
        "apps/mcp/src/main.rs",
        "fn main() { /* mcp */ }\n",
        "pull_request",
    );
    assert_eq!(
        (pr_mcp["run"].as_str(), pr_mcp["parity-run"].as_str()),
        ("true", "false")
    );
    assert_eq!(names(&pr_mcp["ci-matrix"]), ["mcp"]);
    assert_eq!(
        (
            pr_mcp["parity"].as_str(),
            pr_mcp["parity-count"].as_str(),
            pr_mcp["parity-engines"].as_str()
        ),
        ("", "0", "")
    );
    let pr_unrelated = run_merge("tests/test_root.py", "# changed\n", "pull_request");
    assert_eq!(
        (
            pr_unrelated["run"].as_str(),
            pr_unrelated["parity-run"].as_str(),
            pr_unrelated["ci-matrix"].as_str()
        ),
        ("false", "false", "{\"include\":[]}")
    );
    for event in ["push", "workflow_dispatch", "schedule"] {
        let non_pr = run_merge("tests/test_root.py", "# changed\n", event);
        assert_eq!(
            (non_pr["run"].as_str(), non_pr["parity-run"].as_str()),
            ("true", "true")
        );
        assert_eq!(
            names(&non_pr["ci-matrix"]),
            ["au-accounting", "mcp", "eng-a", "eng-b"]
        );
        assert_eq!(
            (
                non_pr["parity"].as_str(),
                non_pr["parity-count"].as_str(),
                non_pr["parity-engines"].as_str()
            ),
            ("{eng-a,eng-b,au-accounting}", "3", "")
        );
    }
}

#[test]
fn gated_workflows_select_their_former_trigger_paths() {
    // These workflows dropped on.pull_request.paths for a changes job, so every
    // pull request reports their gate, and CI_PATHS must still select each path
    // the trigger filter selected.
    let former: [(&str, &[&str]); 5] = [
        (
            "aus-accounting-connector",
            &[
                "apps/aus-accounting-mcp/core/src/lib.rs",
                "apps/aus-accounting-mcp/conformance/cases.json",
                "packages/div7a-loan-review/src/api.rs",
                "tools/aus-accounting-connector/src/lib.rs",
                ".github/workflows/aus-accounting-connector.yml",
            ],
        ),
        (
            "calculators-npm",
            &[
                "packages/australian-tax-calculators/src/api.rs",
                "tools/payg-withholding-npm/bin.mjs",
                ".github/workflows/calculators-npm.yml",
            ],
        ),
        (
            "devcontainer",
            &[
                ".devcontainer/devcontainer.json",
                ".github/workflows/devcontainer.yml",
                "uv.lock",
            ],
        ),
        (
            "glama-badges",
            &[
                "tools/glama-badge-server/src/main.rs",
                "tools/glama-badge-worker/package.json",
                ".github/workflows/glama-badges.yml",
            ],
        ),
        (
            "readme-quick-start",
            &["README.md", ".github/workflows/readme-quick-start.yml"],
        ),
    ];
    assert_eq!(former.map(|(name, _)| name), PATH_JOBS);
    for (name, paths) in former {
        let workflow = format!("{name}.yml");
        let text =
            std::fs::read_to_string(repo().join(".github/workflows").join(&workflow)).unwrap();
        assert!(
            text.contains("\n  pull_request:\n") && !text.contains("\n  pull_request:\n    "),
            "{workflow}"
        );
        let block = ci_paths(&workflow);
        let patterns =
            trigger_paths(&|key: &str| (key == "CI_PATHS").then(|| block.clone())).unwrap();
        for path in paths {
            assert!(path_selected(&strings(&[path]), &patterns), "{path}");
        }
        for path in [
            "docs/note.md",
            "apps/aus-accounting-mcp/README.md",
            "apps/uv.lock",
        ] {
            assert!(!path_selected(&strings(&[path]), &patterns), "{path}");
        }
        assert!(path_selected(&[], &patterns));
    }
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

#[test]
fn gate_truth_table_and_every_malformed_or_unsuccessful_job() {
    for (app, app_jobs) in SELECTED_JOBS {
        let apps = strings(&[app]);
        let select_job = selector(app);
        for (selection, result) in [("true", "success"), ("false", "skipped")] {
            let mut success = serde_json::Map::new();
            for name in app_jobs {
                success.insert((*name).into(), json!({"result": result}));
            }
            if app == app_ci::MCP {
                success.insert("test".into(), json!({"result": "success"}));
            }
            let mut outputs = json!({"run": selection});
            if app == "crates" {
                outputs["parity-run"] = json!(selection);
            }
            success.insert(
                select_job.into(),
                json!({"result": "success", "outputs": outputs}),
            );
            success.insert("packages".into(), json!({"result": "success"}));
            success.insert("future".into(), json!({"result": "success"}));
            let success = Value::Object(success);
            assert_eq!(check_results(&success, "pull_request", &apps), Ok(()));
            for name in success.as_object().unwrap().keys() {
                let expected = success[name]["result"].clone();
                for bad in [
                    json!("failure"),
                    json!("cancelled"),
                    json!("skipped"),
                    json!("success"),
                    json!("unknown"),
                    Value::Null,
                ] {
                    if bad == expected {
                        continue;
                    }
                    let mut changed = success.clone();
                    changed[name]["result"] = bad;
                    assert!(
                        check_results(&changed, "pull_request", &apps).is_err(),
                        "{app} {name}"
                    );
                }
                for malformed in [Value::Null, json!([]), json!("success"), json!({})] {
                    let mut changed = success.clone();
                    changed[name] = malformed;
                    assert!(check_results(&changed, "pull_request", &apps).is_err());
                }
                if app_jobs.contains(&name.as_str()) || name == select_job {
                    let mut changed = success.clone();
                    changed.as_object_mut().unwrap().shift_remove(name);
                    assert!(check_results(&changed, "pull_request", &apps).is_err());
                }
            }
            for invalid in [
                Value::Null,
                json!(true),
                json!(false),
                json!("TRUE"),
                json!("false "),
                json!(""),
                json!([]),
                json!({}),
            ] {
                let mut changed = success.clone();
                changed[select_job]["outputs"]["run"] = invalid;
                assert_eq!(
                    check_results(&changed, "pull_request", &apps),
                    Err(Stop::Exit("Invalid application selection".into()))
                );
            }
            for malformed in [Value::Null, json!([]), json!("true"), json!({})] {
                let mut changed = success.clone();
                changed[select_job]["outputs"] = malformed;
                assert!(check_results(&changed, "pull_request", &apps).is_err());
            }
            if selection == "false" {
                for event in ["push", "workflow_dispatch", ""] {
                    assert!(check_results(&success, event, &apps).is_err());
                }
            }
        }
        for malformed in [Value::Null, json!([]), json!("success"), json!({})] {
            assert!(check_results(&malformed, "pull_request", &apps).is_err());
        }
    }
}

#[test]
fn gate_messages_are_the_scripts() {
    let apps = strings(&[app_ci::MCP]);
    let check = |value: Value| check_results(&value, "pull_request", &apps).unwrap_err();
    assert_eq!(
        check(json!([])),
        Stop::Exit("Job results must be an object".into())
    );
    assert_eq!(
        check(json!({"changes": {"result": "failure"}})),
        Stop::Exit("Application selection did not succeed".into())
    );
    assert_eq!(
        check(json!({"changes": {"result": "success", "outputs": {"run": "true"}}})),
        Stop::Exit("Missing application job results".into())
    );
    // Failing jobs are named in the order the results give them.
    let found = check(json!({
        "zeta": {"result": "failure"}, "changes": {"result": "success", "outputs": {"run": "false"}},
        "test": {"result": "success"}, "lint": {"result": "success"}, "dependency-audit": {"result": "skipped"}, "alpha": 1
    }));
    assert_eq!(
        found,
        Stop::Exit("Jobs did not satisfy application selection: zeta, lint, alpha".into())
    );
}

#[test]
fn ci_yml_gate_holds_each_selection_to_its_own_jobs() {
    let both = strings(&[app_ci::MCP, "crates"]);
    for (app_run, crates_run, parity_run) in [
        ("true", "false", "false"),
        ("false", "true", "true"),
        ("false", "true", "false"),
        ("true", "true", "false"),
        ("false", "false", "false"),
    ] {
        let outcome = |on: &str| if on == "true" { "success" } else { "skipped" };
        let results = json!({
            "dependency-audit": {"result": outcome(app_run)}, "lint": {"result": outcome(app_run)}, "test": {"result": "success"},
            "rust": {"result": outcome(crates_run)}, "umbrella-parity": {"result": outcome(parity_run)},
            "changes": {"result": "success", "outputs": {"run": app_run}},
            "crates": {"result": "success", "outputs": {"run": crates_run, "parity-run": parity_run}},
            "packages": {"result": "success"},
        });
        assert_eq!(check_results(&results, "pull_request", &both), Ok(()));
        // A selection the gate is not told about leaves its skipped jobs failing.
        if crates_run == "false" || parity_run == "false" {
            assert!(check_results(&results, "pull_request", &strings(&[app_ci::MCP])).is_err());
        }
        if app_run == "false" {
            assert!(check_results(&results, "pull_request", &strings(&["crates"])).is_err());
        }
        for event in ["push", "workflow_dispatch"] {
            assert!(check_results(&results, event, &both).is_err());
        }
    }
    // Running parity when rust is skipped, or omitting or malforming parity-run, always fails.
    for bad_outputs in [
        json!({"run": "false", "parity-run": "true"}),
        json!({"run": "true"}),
        json!({"run": "true", "parity-run": "TRUE"}),
    ] {
        let bad = json!({"crates": {"result": "success", "outputs": bad_outputs}, "rust": {"result": "skipped"}, "umbrella-parity": {"result": "success"}});
        assert!(check_results(&bad, "pull_request", &strings(&["crates"])).is_err());
    }
}

#[test]
fn gate_cli_works_without_a_checkout_and_rejects_invalid_json() {
    let blank = TempDir::new().unwrap();
    for (app, app_jobs) in SELECTED_JOBS {
        let mut results = serde_json::Map::new();
        for name in app_jobs {
            results.insert((*name).into(), json!({"result": "skipped"}));
        }
        if app == app_ci::MCP {
            results.insert("test".into(), json!({"result": "success"}));
        }
        let mut outputs = json!({"run": "false"});
        if app == "crates" {
            outputs["parity-run"] = json!("false");
        }
        results.insert(
            selector(app).into(),
            json!({"result": "success", "outputs": outputs}),
        );
        let raw = Value::Object(results).to_string();
        for (raw, gate, expected) in [
            (raw.as_str(), &[app][..], 0),
            ("{invalid", &[app][..], 1),
            ("null", &[app][..], 1),
            ("", &[app][..], 1),
            (raw.as_str(), &[][..], 2),
            (raw.as_str(), &["unknown-app"][..], 2),
            (raw.as_str(), &[app, "unknown-app"][..], 2),
        ] {
            let mut args = vec!["gate"];
            args.extend(gate);
            let (code, out, _) = app_cli(blank.path(), &args, raw);
            assert_eq!((code, out.as_str()), (expected, ""), "{app} {raw} {gate:?}");
        }
    }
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
