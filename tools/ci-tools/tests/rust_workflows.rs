// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The Rust workflows: ci-rust.yml's gates and archive layout, the cargo
//! audits, the binary release callers and ci.yml's crate matrix. Moved from
//! the former tests/test_rust_engine.py alongside tools/ci-tools/tests/rust_engine.rs.

mod common;

use ci_tools::orphans::{CHECK_OS, PARITY_OS};
use common::{read, repo, workflow};
use regex::Regex;

/// Crates release-policy's release-binary.yml publishes as executables.
const BINARY_RELEASES: [&str; 8] = [
    "ato-benchmark-compare",
    "australian-tax-calculators",
    "div7a-loan-review",
    "gst-review",
    "payday-super-checker",
    "solomons-sword",
    "the-exchequer-tally",
    "the-wip-tally",
];
/// Crates beside a Python component that still ships, which keeps its own CI callers.
const NATIVE_CANDIDATES: [&str; 2] = ["packages/lodgment-calendar", "apps/aus-accounting-mcp"];
/// The sourced rates dataset: a crate, not an engine.
const DATASET: &str = "packages/au-tax-rates-data";
/// The line each audit step ends with: cargo-audit 0.22.2 prints one of these and
/// exits 0 when it cannot fetch, open or read the crates.io index.
const UNCHECKED_YANKED: &str = r#"! grep -qE "couldn't (check if the package is yanked|update crates.io index|open crates.io index)" "$RUNNER_TEMP/audit.log""#;

/// Every `packages/*` and `apps/*` directory with a Cargo.toml, in name order.
fn crate_directories() -> Vec<String> {
    let mut found = Vec::new();
    for parent in ["packages", "apps"] {
        for entry in std::fs::read_dir(repo().join(parent)).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let directory = format!("{parent}/{name}");
            if repo().join(&directory).join("Cargo.toml").is_file() {
                found.push(directory);
            }
        }
    }
    found.sort();
    found
}

/// The standalone Rust engines: every other `packages/*` crate, named as its directory.
fn rust_engines() -> Vec<String> {
    crate_directories()
        .into_iter()
        .filter(|directory| directory.starts_with("packages/"))
        .filter(|directory| {
            directory != DATASET && !NATIVE_CANDIDATES.contains(&directory.as_str())
        })
        .map(|directory| directory["packages/".len()..].to_owned())
        .collect()
}

fn cargo_version(directory: &str) -> String {
    let manifest: toml::Table = toml::from_str(&read(&format!("{directory}/Cargo.toml"))).unwrap();
    manifest["package"]["version"].as_str().unwrap().to_owned()
}

#[test]
fn ci_rust_packages_the_binstall_archive_layout() {
    // ci-rust.yml packages <crate>-<version>-<target>/<bin> as .tgz, or .zip on
    // Windows; tools/ci-tools/tests/rust_engine.rs holds every crate's binstall
    // metadata to that layout.
    let text = workflow("ci-rust.yml");
    for line in [
        r#"base="$CRATE-$version-$target""#,
        r#"7z a -tzip "$base.zip" "$base""#,
        r#"tar -C dist -czf "dist/$base.tgz" "$base""#,
    ] {
        assert_eq!(text.matches(line).count(), 2, "{line}");
    }
}

#[test]
fn cargo_ci_security_and_publisher_boundary() {
    assert!(workflow("ci.yml").contains(
        "needs: [changes, packages, crates, rust, release-preflight, umbrella-parity, dependency-policy, test, dependency-audit, lint]"
    ));
    let text = workflow("ci-rust.yml");
    for gate in [
        "cargo fmt --check",
        "cargo clippy --locked --all-targets -- -D warnings",
        "cargo clippy --locked --all-targets --all-features -- -D warnings",
        "cargo test --locked",
        "cargo build --locked --release",
        "cargo audit",
        "cargo llvm-cov nextest --locked --all-targets --no-fail-fast --fail-under-lines",
    ] {
        assert!(text.contains(gate), "{gate}");
    }
    assert!(!text.contains("contents: write"));
    assert!(!text.contains("id-token: write"));
    assert!(workflow("codeql.yml").contains(r#""language":"rust""#));
    let engines = rust_engines();
    assert_eq!(engines.len(), 8, "{engines:?}");
    for name in engines {
        let release = repo().join(format!(".github/workflows/release-{name}.yml"));
        let binary = BINARY_RELEASES.contains(&name.as_str());
        assert_eq!(release.exists(), binary, "{name}");
        if !binary {
            continue;
        }
        binary_release_is_ready(&name, &format!("packages/{name}"));
    }
    binary_release_is_ready("aus-accounting-mcp", "apps/aus-accounting-mcp");
}

/// Holds a binary release's caller and its crate at `directory` to what the policy asks.
fn binary_release_is_ready(name: &str, directory: &str) {
    let text = workflow(&format!("release-{name}.yml"));
    let pin = Regex::new(
        r"(?m)^    uses: ryanduguid/release-policy/\.github/workflows/release-binary\.yml@[0-9a-f]{40}$",
    )
    .unwrap();
    let patch = Regex::new(r"^\d+\.\d+\.\d+$").unwrap();
    // Only the pinned policy workflow, which holds the write scopes in its
    // publisher job, releases a crate; the crates.io upload is separate.
    assert!(pin.is_match(&text), "{name}");
    assert!(text.contains(&format!("tag-prefix: {name}\n")), "{name}");
    assert!(
        text.contains(&format!("source-directory: {directory}\n")),
        "{name}"
    );
    // The policy refuses a tag unless crate-registry matches Cargo.toml's
    // publish list, VERSION and the release notes agree with the literal
    // Cargo.toml version, and the toolchain names an exact patch.
    let manifest: toml::Table = toml::from_str(&read(&format!("{directory}/Cargo.toml"))).unwrap();
    let crates_io = manifest["package"]
        .get("publish")
        .and_then(toml::Value::as_array)
        .is_some_and(|registries| {
            registries.len() == 1 && registries[0].as_str() == Some("crates-io")
        });
    assert_eq!(
        text.contains("      crate-registry: crates-io\n"),
        crates_io,
        "{name}"
    );
    let version = cargo_version(directory);
    assert_eq!(
        read(&format!("{directory}/VERSION")),
        format!("{version}\n"),
        "{name}"
    );
    // Pending changes can sit above the newest version until its release is prepared.
    let notes = read(&format!("{directory}/RELEASE_NOTES.md"));
    let newest = notes.lines().find(|line| line.starts_with("# v"));
    assert_eq!(newest, Some(format!("# v{version}").as_str()), "{name}");
    let first = notes.lines().next();
    assert!(first == newest || first == Some("# Unreleased"), "{name}");
    let toolchain: toml::Table =
        toml::from_str(&read(&format!("{directory}/rust-toolchain.toml"))).unwrap();
    assert!(
        patch.is_match(toolchain["toolchain"]["channel"].as_str().unwrap()),
        "{name}"
    );
}

#[test]
fn pull_requests_leave_the_slow_systems_to_main() {
    let every = r#"'["ubuntu-latest", "windows-latest", "macos-latest"]'"#;
    for (file, list, pull_request) in [
        (
            "ci-rust.yml",
            CHECK_OS,
            r#"'["ubuntu-latest", "windows-latest"]'"#,
        ),
        ("ci.yml", PARITY_OS, r#"'["ubuntu-latest"]'"#),
    ] {
        assert_eq!(
            list,
            format!(
                "${{{{ fromJSON(github.event_name == 'pull_request' && {pull_request} || {every}) }}}}"
            )
        );
        let text = workflow(file);
        let axes: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix("        os: "))
            .collect();
        assert!(
            !axes.is_empty() && axes.iter().all(|axis| *axis == list),
            "{file}: {axes:?}"
        );
    }
}

#[test]
fn release_preflight_repeats_each_binary_release_callers_inputs() {
    // ci.yml's release-preflight runs the policy's tag-time manifest check on
    // each pull request, so each entry must carry its release caller's inputs.
    let ci = workflow("ci.yml");
    let mut callers = 0;
    for entry in std::fs::read_dir(repo().join(".github/workflows")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let text = workflow(&name);
        let Some((_, call)) = text.split_once("/.github/workflows/release-binary.yml@") else {
            continue;
        };
        let input = |key: &str| {
            let prefix = format!("      {key}: ");
            call.lines()
                .take_while(|line| !line.starts_with("  ") || line.starts_with("    "))
                .find_map(|line| line.strip_prefix(prefix.as_str()).map(str::to_owned))
        };
        let stem = input("artifact-stem").unwrap();
        let source = input("source-directory").unwrap();
        assert!(
            [format!("packages/{stem}"), format!("apps/{stem}")].contains(&source),
            "{name}"
        );
        assert_eq!(input("tag-prefix"), Some(stem.clone()), "{name}");
        let binary = input("binary").unwrap_or_else(|| r#""""#.to_owned());
        let registry = input("crate-registry").unwrap_or_else(|| "none".to_owned());
        let entry = format!(
            "          - artifact-stem: {stem}\n            binary: {binary}\n            crate-registry: {registry}\n            source-directory: {source}\n"
        );
        assert!(ci.contains(&entry), "{name}: {entry}");
        callers += 1;
    }
    assert_eq!(ci.matches("          - artifact-stem: ").count(), callers);
}

#[test]
fn every_cargo_audit_denies_unmaintained_crates_only_on_its_weekly_run() {
    // Ryan, 18 November 2026: a vulnerability, an unsound or a yanked crate fails
    // every run; an unmaintained crate fails only the scheduled run.
    let audit = "cargo audit ${{ github.event_name == 'schedule' && '--deny warnings' || '--deny unsound --deny yanked' }}";
    let mut names: Vec<String> = std::fs::read_dir(repo().join(".github/workflows"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".yml"))
        .collect();
    names.sort();
    let mut audited = 0;
    for name in names {
        let text = workflow(&name);
        if text.contains("cargo audit") {
            audited += 1;
            assert_eq!(
                text.matches("cargo audit").count(),
                text.matches(audit).count(),
                "{name}"
            );
            // cargo-audit exits 0 when its yanked lookup fails; the step must not.
            assert_eq!(
                text.matches(audit).count(),
                text.matches(UNCHECKED_YANKED).count(),
                "{name}"
            );
        }
        if (text.contains("cargo audit") && !text.contains("workflow_call:"))
            || text.contains("uses: ./.github/workflows/ci-rust.yml")
        {
            assert!(text.contains("  schedule:\n"), "{name}");
        }
    }
    assert!(audited > 0);
}

#[test]
fn ci_yml_checks_the_crates_the_manifests_list() {
    // tools/ci-tools lists every crate, or stops; tests/rust_crates.rs checks the rows.
    let caller = workflow("ci.yml");
    assert!(caller.contains("matrix: ${{ fromJSON(needs.crates.outputs.ci-matrix) }}"));
    // A crate with its own caller workflow is checked there, not again in ci.yml.
    assert!(workflow("ci-lodgeit-adapter.yml").contains("package: lodgeit-calculator-adapter\n"));
    assert!(caller.contains(r#"pattern: "${{ needs.crates.outputs.parity }}-${{ matrix.os }}""#));
    let directories = crate_directories();
    assert!(directories.len() > 10, "{directories:?}");
    for directory in directories {
        // A native candidate's Python component keeps its own CI callers.
        if NATIVE_CANDIDATES.contains(&directory.as_str()) {
            continue;
        }
        let name = directory.rsplit('/').next().unwrap();
        assert!(
            !caller.contains(&format!("package: {name}\n")),
            "{directory}"
        );
    }
    assert!(caller.contains("      windows-coverage: ${{ matrix.windows-coverage }}\n"));
}

#[test]
fn ci_yml_passes_the_candidate_archive_inputs() {
    // tests/rust_crates.rs checks the candidate's row.
    let caller = workflow("ci.yml");
    for key in [
        "extra-binaries",
        "extra-examples",
        "candidate-files",
        "candidate-test",
    ] {
        assert!(
            caller.contains(&format!("      {key}: ${{{{ matrix.{key} }}}}")),
            "{key}"
        );
    }
}

#[test]
fn the_python_lists_match_these() {
    // tests/test_boundaries.py keeps its own copies; a change to either side
    // fails here until both agree.
    let python = read("tests/test_boundaries.py");
    let rust_engine = read("tools/ci-tools/tests/rust_engine.rs").replace("\r\n", "\n");
    let binary_entries = BINARY_RELEASES
        .map(|name| format!("    \"{name}\",\n"))
        .concat();
    let expected_block = format!("\nconst BINARY_RELEASES: &[&str] = &[\n{binary_entries}];\n");
    assert!(
        rust_engine.contains(&expected_block),
        "BINARY_RELEASES in tools/ci-tools/tests/rust_engine.rs does not match"
    );
    let natives = NATIVE_CANDIDATES.map(|c| format!("\"{c}\"")).join(", ");
    assert!(python.contains(&format!("\nNATIVE_CANDIDATES = {{{natives}}}\n")));
    assert!(python.contains(&format!(
        "\nDATASETS = {{\n    \"{DATASET}\": \"rates\",\n}}\n"
    )));
}

#[test]
fn virustotal_follows_every_release_workflow() {
    // Each release-*.yml publishes assets; one left out is never scanned.
    let followed = workflow("virustotal.yml");
    let mut releases = 0;
    for entry in std::fs::read_dir(repo().join(".github/workflows")).unwrap() {
        let file = entry.unwrap().file_name().into_string().unwrap();
        if !file.starts_with("release-") {
            continue;
        }
        releases += 1;
        let text = workflow(&file);
        let name = text.lines().next().unwrap().strip_prefix("name: ").unwrap();
        assert!(followed.contains(&format!("\n      - {name}\n")), "{file}");
    }
    assert!(releases > 0);
}

#[test]
fn only_workflows_main_runs_choose_systems_by_event() {
    // The orphan check credits either list with all 3 systems, which a workflow
    // that only pull requests start would never run, so no other file may use one.
    let mut files = Vec::new();
    for entry in std::fs::read_dir(repo().join(".github/workflows")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if workflow(&name).contains("fromJSON(github.event_name") {
            files.push(name);
        }
    }
    files.sort();
    assert_eq!(files, ["ci-rust.yml", "ci.yml"]);
}

#[test]
fn toolchain_pinned_workflows_read_rust_toolchain_toml_and_check_msrv() {
    // Directories with a rust-toolchain.toml must install from that file rather
    // than a hardcoded channel pin, and ci-rust.yml must check each crate's
    // declared rust-version explicitly.
    let hardcoded = Regex::new(r"rustup toolchain install \d").unwrap();
    for file in ["ci-rust.yml", "boundaries.yml", "rate-expiry.yml"] {
        let text = workflow(file);
        assert!(
            !hardcoded.is_match(&text),
            "{file}: hardcodes a toolchain channel instead of reading rust-toolchain.toml"
        );
    }
    let ci_rust = workflow("ci-rust.yml");
    assert_eq!(
        ci_rust.matches("run: rustup toolchain install\n").count(),
        2
    );
    assert!(ci_rust.contains(
        r#"cargo "+$msrv" check --locked --all-targets --all-features --target-dir "$RUNNER_TEMP/msrv-target""#
    ));
    let boundaries = workflow("boundaries.yml");
    assert_eq!(boundaries.matches("rustup toolchain install\n").count(), 2);
    assert!(boundaries.contains("rustup component add llvm-tools\n"));
    let rate_expiry = workflow("rate-expiry.yml");
    assert!(
        rate_expiry
            .contains("(cd packages/australian-tax-calculators && rustup toolchain install)")
    );
    assert!(rate_expiry.contains("(cd tools/ci-tools && rustup toolchain install)"));
    let ci = workflow("ci.yml");
    let (_, after_parity) = ci
        .split_once("\n  umbrella-parity:\n")
        .expect("umbrella-parity job");
    let parity: String = after_parity
        .lines()
        .take_while(|line| line.is_empty() || line.starts_with("   "))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!hardcoded.is_match(&parity));
    assert!(
        parity.contains(
            "working-directory: apps/au-accounting\n        run: rustup toolchain install"
        )
    );
}
