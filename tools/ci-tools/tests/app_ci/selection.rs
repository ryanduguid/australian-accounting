// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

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

fn select(paths: &[&str]) -> CrateSelection {
    select_crates(&strings(paths), &repo()).unwrap()
}

#[test]
fn linked_engines_select_each_dependent_and_merge_parity_sets() {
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
}

#[test]
fn standalone_changes_skip_umbrella_parity() {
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
    // Known unrelated paths skip both rust and umbrella-parity.
    let unrelated = select(&[
        "apps/lodgeit-calculator-adapter/src/dial.rs",
        "tests/test_components.py",
        "tools/fixture-screen/src/main.rs",
    ]);
    assert!(!unrelated.run && !unrelated.parity_run && unrelated.crates.is_empty());
}

#[test]
fn umbrella_changes_rebuild_all_linked_engines() {
    let linked_engines = linked(&repo()).unwrap();
    let umbrella = select(&["apps/au-accounting/src/main.rs"]);
    let mut expected = vec!["au-accounting".to_owned()];
    expected.extend(linked_engines.iter().cloned());
    assert_eq!(packages(&umbrella), expected);
    assert!(umbrella.parity_run && umbrella.all_parity);
    assert_eq!(umbrella.parity_engines, linked_engines);
}

#[test]
fn files_no_crate_reads_select_only_the_crates_changed_with_them() {
    let unrelated = [
        "README.md",
        "CONTRIBUTING.md",
        "SECURITY.md",
        "AGENTS.md",
        "IMPORTS.md",
        "llms.txt",
        "server.json",
        "uv.lock",
        ".github/dependabot.yml",
        ".github/assets/demo.svg",
        ".github/mutation-score/Cargo.lock",
        ".github/workflows/release-australian-tax-calculators.yml",
        ".github/workflows/release-aus-accounting-connector.yml",
        ".github/workflows/anneal.yml",
        "verify/anneal/README.md",
        "verify/anneal/solomons-sword-days-in-month/Proof.lean",
    ];
    let crate_file = "packages/solomons-sword/src/lib.rs";
    let alone = select(&[crate_file]);
    assert_eq!(packages(&alone), ["au-accounting", "solomons-sword"]);
    for path in unrelated {
        let none = select(&[path]);
        assert!(!none.run && !none.parity_run, "{path}");
        assert!(none.crates.is_empty(), "{path}");
        assert_eq!(select(&[path, crate_file]), alone, "{path}");
    }
    assert!(!select(&unrelated).run);
}

#[test]
fn shared_or_uncertain_changes_require_every_crate_and_full_parity() {
    let root = repo();
    let all_names: Vec<String> = crates(&root, true)
        .unwrap()
        .iter()
        .map(|row| row[0].1.clone())
        .collect();
    assert_eq!(all_names.len(), 12, "{all_names:?}");
    let linked_engines = linked(&root).unwrap();
    for paths in [
        &[][..],
        &[".github/workflows/ci.yml"],
        &[".github/ci/app_ci.py"],
        &[".github/social-preview.md"],
        &["pyproject.toml"],
        &["justfile"],
        &[".gitignore"],
        &["Cargo.toml"],
        &["Cargo.lock"],
        &["deny.toml"],
        &["docs/new.md"],
        // Only the root files are unrelated, and no path that leaves its folder is.
        &["docs/README.md"],
        &["tools.toml"],
        &[".github/assets"],
        &[".github/assets/../workflows/ci.yml"],
        &[".github/workflows/release-.yml"],
        &[".github/workflows/release-foo/bar.yml"],
        &[".github/workflows/release-foo.yaml"],
        &[".github/workflows/release-a/../ci.yml"],
        &[".github/workflows/release-lodgment-calendar.yml"],
        &["verify/anneal"],
        &["verify/anneal/./Proof.lean"],
        &["verify/anneal-extra/foo"],
        &["verify/Anneal/Proof.lean"],
        &[".github/workflows/anneal.yaml"],
        &[".github/workflows/anneal.yml.bak"],
        &["verify/anneal/../packages/solomons-sword/src/lib.rs"],
        &["README.md", ".github/workflows/ci.yml"],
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
fn release_workflows_skip_adapter_but_still_run_mcp_python_tests() {
    let wf = ".github/workflows/release-gst-review.yml";
    assert!(
        !should_run("lodgeit-calculator-adapter", &strings(&[wf])),
        "unrelated release workflow skips adapter"
    );
    assert!(
        should_run(
            "lodgeit-calculator-adapter",
            &strings(&[".github/workflows/release-lodgment-calendar.yml"])
        ),
        "audit_locks.sh reads release-lodgment-calendar.yml"
    );
    assert!(
        should_run(
            "lodgeit-calculator-adapter",
            &strings(&[wf, ".github/workflows/ci.yml"])
        ),
        "mixed with ci.yml runs adapter"
    );
    assert!(
        should_run(
            "lodgeit-calculator-adapter",
            &strings(&[wf, "apps/lodgeit-calculator-adapter/src/lib.rs"])
        ),
        "mixed with adapter source runs adapter"
    );
    assert!(
        should_run(
            "lodgeit-calculator-adapter",
            &strings(&[".github/workflows/release-a/../ci.yml"])
        ),
        "traversal path fails closed"
    );
    assert!(
        should_run(
            "lodgeit-calculator-adapter",
            &strings(&[".github/workflows/release-.yml"])
        ),
        "empty stem fails closed"
    );
    assert!(
        should_run("lodgeit-calculator-adapter", &[]),
        "empty path list fails closed"
    );
    assert!(
        should_run(app_ci::MCP, &strings(&[wf])),
        "MCP workflow tests still run"
    );
}

#[test]
fn anneal_paths_skip_adapter_and_proof_units_skip_mcp_too() {
    let wf = ".github/workflows/anneal.yml";
    let proof = "verify/anneal/solomons-sword-days-in-month/Proof.lean";
    assert!(
        !should_run("lodgeit-calculator-adapter", &strings(&[wf, proof])),
        "Anneal workflow and proof units skip adapter"
    );
    assert!(
        !should_run(app_ci::MCP, &strings(&[proof])),
        "proof-only edits skip MCP"
    );
    assert!(
        should_run(app_ci::MCP, &strings(&[wf])),
        "Anneal workflow edits still run MCP workflow tests"
    );
    assert!(
        should_run(
            "lodgeit-calculator-adapter",
            &strings(&["verify/anneal/../apps/lodgeit-calculator-adapter/src/lib.rs"])
        ),
        "traversal out of verify/anneal fails closed"
    );
    assert!(
        should_run("lodgeit-calculator-adapter", &strings(&["verify/anneal"])),
        "bare verify/anneal without slash fails closed"
    );
    for fail_closed in [
        "verify/anneal-extra/foo",
        "verify/Anneal/Proof.lean",
        "verify/anneal/./Proof.lean",
        ".github/workflows/anneal.yaml",
        ".github/workflows/anneal.yml.bak",
    ] {
        assert!(
            should_run("lodgeit-calculator-adapter", &strings(&[fail_closed])),
            "non-matching path {fail_closed} fails closed"
        );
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
    assert_eq!(crate_dependencies(root), Ok(None));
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
    let deps = crate_dependencies(root).unwrap().unwrap();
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
    assert_eq!(crate_dependencies(root), Ok(None));
    // A manifest it cannot read stops it.
    write(root, "packages/a/Cargo.toml", "[package]\nname = \"a\"\n");
    write(root, "packages/a/nested/Cargo.toml", "[dependencies\n");
    // The path is the checkout's, also from a root that is not canonical, as the binary's.
    let stop = crate_dependencies(&root.join("packages").join("..")).unwrap_err();
    assert!(
        matches!(&stop, Stop::Failed(why) if why.starts_with("packages/a/nested/Cargo.toml: ")),
        "{stop:?}"
    );
    // Off a pull request nothing changed is known, so the walk is skipped.
    assert_eq!(app(root, &["select", "crates"], &[]).0, 0);
}

fn matrix_repository() -> TempDir {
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
    scratch
}

fn run_merge(root: &Path, rel: &str, content: &str, event: &str) -> BTreeMap<String, String> {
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
}

fn names(matrix: &str) -> Vec<String> {
    let value: Value = serde_json::from_str(matrix).unwrap();
    value["include"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["package"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn pull_request_matrix_tracks_engines_and_mcp_dependents() {
    let scratch = matrix_repository();
    let root = scratch.path();
    let pr_eng = run_merge(
        root,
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
        root,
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
}

#[test]
fn unrelated_change_skips_only_on_pull_requests() {
    let scratch = matrix_repository();
    let root = scratch.path();
    let pr_unrelated = run_merge(root, "tests/test_root.py", "# changed\n", "pull_request");
    assert_eq!(
        (
            pr_unrelated["run"].as_str(),
            pr_unrelated["parity-run"].as_str(),
            pr_unrelated["ci-matrix"].as_str()
        ),
        ("false", "false", "{\"include\":[]}")
    );
    for event in ["push", "workflow_dispatch", "schedule"] {
        let non_pr = run_merge(root, "tests/test_root.py", "# changed\n", event);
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

// These workflows dropped on.pull_request.paths for a changes job, so every
// pull request reports their gate, and CI_PATHS must still select each path
// the trigger filter selected. The first 2 also run the shared lock audit.
const FORMER: [(&str, &[&str]); 5] = [
    (
        "aus-accounting-connector",
        &[
            "apps/aus-accounting-mcp/core/src/lib.rs",
            "apps/aus-accounting-mcp/src/schema/structure.rs",
            "apps/aus-accounting-mcp/src/adapters/worksheet_input.rs",
            "apps/aus-accounting-mcp/conformance/cases.json",
            "packages/div7a-loan-review/src/api.rs",
            "tools/aus-accounting-connector/src/lib.rs",
            ".github/ci/audit_locks.sh",
            ".github/workflows/aus-accounting-connector.yml",
        ],
    ),
    (
        "calculators-npm",
        &[
            "packages/australian-tax-calculators/src/api.rs",
            "tools/payg-withholding-npm/bin.mjs",
            ".github/ci/audit_locks.sh",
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

#[test]
fn gated_workflows_select_their_former_trigger_paths() {
    assert_eq!(FORMER.map(|(name, _)| name), PATH_JOBS);
    for (name, paths) in FORMER {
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
