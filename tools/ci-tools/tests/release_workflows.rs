// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The release workflows' reviewed shape: the calendar's 2 release families,
//! the connector's checks, the calculators release as reviewed, the MCP
//! release's pin checks and the registry readback. Moved from
//! tests/test_release_checks.py; tests/release.rs holds each caller's checks.

mod common;

use common::{read, repo, workflow};
use regex::Regex;

const CALENDAR: &str = "release-lodgment-calendar.yml";
const CONNECTOR: &str = "release-aus-accounting-connector.yml";
const CONNECTOR_CHECKS: [&str; 13] = [
    ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
    ".github/workflows/aus-accounting-connector.yml: core",
    ".github/workflows/aus-accounting-connector.yml: dependency-audit (apps/aus-accounting-mcp/core)",
    ".github/workflows/aus-accounting-connector.yml: dependency-audit (tools/aus-accounting-connector)",
    ".github/workflows/aus-accounting-connector.yml: worker",
    ".github/workflows/boundaries.yml: boundaries",
    ".github/workflows/boundaries.yml: ci-tools",
    ".github/workflows/codeql.yml: Analyze Rust",
    ".github/workflows/codeql.yml: codeql-gates",
    ".github/workflows/ci.yml: tests-gates",
    ".github/workflows/boundaries.yml: boundaries-gates",
    ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
    ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
];
const PAYG_NPM: &str = "release-payg-withholding-npm.yml";
const PAYG_NPM_CHECKS: [&str; 11] = [
    ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
    ".github/workflows/calculators-npm.yml: package",
    ".github/workflows/calculators-npm.yml: dependency-audit",
    ".github/workflows/boundaries.yml: boundaries",
    ".github/workflows/boundaries.yml: ci-tools",
    ".github/workflows/codeql.yml: Analyze Rust",
    ".github/workflows/codeql.yml: codeql-gates",
    ".github/workflows/ci.yml: tests-gates",
    ".github/workflows/boundaries.yml: boundaries-gates",
    ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
    ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
];
const MCP_RELEASE: &str = "release-aus-accounting-mcp.yml";
const MCP_BUNDLE: &str = "bundle-aus-accounting-mcp.yml";

// release-australian-tax-calculators.yml as reviewed, whole and exact, except
// that each pin Dependabot maintains reads @<sha> # v<version>.
const CALCULATORS_RELEASE: &str = r#"name: Release australian-tax-calculators

# Binary release for packages/australian-tax-calculators. The namespaced tag
# australian-tax-calculators/vX.Y.Z selects exactly this crate: the reusable
# release-policy workflow binds the tag, the crate directory, VERSION, the
# literal Cargo.toml version, the RELEASE_NOTES.md header, Cargo.lock and the
# main commit before it builds the Linux, macOS and Windows executables, attests
# them and publishes the immutable GitHub release. The wheels job then wraps those 6
# attested executables, byte for byte, in wheels of the PyPI distribution
# australian-tax-calculators, and the pypi job publishes those wheels through
# its trusted publisher without checking out or building anything. Nothing
# goes to crates.io.

on:
  push:
    tags: ["australian-tax-calculators/v*"]
  workflow_dispatch: # A dry run, which publishes nothing.

permissions:
  contents: read

concurrency:
  group: release-australian-tax-calculators-${{ github.ref }}
  cancel-in-progress: false

jobs:
  release:
    permissions:
      actions: read # Read main's runs for the release commit's required checks.
      attestations: write # Record provenance and SBOM attestations for release assets.
      contents: write # Create the draft release, upload assets and publish it.
      id-token: write # Obtain the OIDC identity required to sign attestations.
    uses: ryanduguid/release-policy/.github/workflows/release-binary.yml@3c9de7be918bc9a37b90a9c2a16d028c4402bacf
    with:
      artifact-stem: australian-tax-calculators
      dry-run: ${{ github.event_name == 'workflow_dispatch' }}
      required-checks: |
        .github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner
        .github/workflows/ci.yml: rust australian-tax-calculators / check (ubuntu-latest)
        .github/workflows/ci.yml: rust australian-tax-calculators / check (windows-latest)
        .github/workflows/ci.yml: rust australian-tax-calculators / check (macos-latest)
        .github/workflows/ci.yml: rust australian-tax-calculators / dependency-audit
        .github/workflows/boundaries.yml: boundaries
        .github/workflows/boundaries.yml: ci-tools
        .github/workflows/codeql.yml: Analyze Rust
        .github/workflows/codeql.yml: codeql-gates
        .github/workflows/ci.yml: tests-gates
        .github/workflows/boundaries.yml: boundaries-gates
        .github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates
        .github/workflows/joined-fixtures.yml: public-fixtures-gates
      source-directory: packages/australian-tax-calculators
      tag-prefix: australian-tax-calculators

  wheels:
    name: build the PyPI wheels
    needs: release
    if: github.event_name == 'push' # A dry run releases nothing to wrap.
    runs-on: ubuntu-latest
    timeout-minutes: 15
    outputs:
      sums: ${{ steps.digests.outputs.sums }}
    permissions:
      attestations: read # Verify the release assets' attestations.
      contents: read # Download the published release assets.
    steps:
      - name: Check out the wheel command and the release-policy pin
        uses: actions/checkout@<sha> # v<version>
        with:
          persist-credentials: false
          sparse-checkout: |
            tools/ci-tools/
            .github/workflows/release-australian-tax-calculators.yml
          sparse-checkout-cone-mode: false

      - name: Build the wheel command
        working-directory: tools/ci-tools
        run: |
          rustup toolchain install 1.99 --profile minimal
          cargo build --locked --release --quiet

      - name: Wrap the attested release executables in wheels
        env:
          GH_TOKEN: ${{ github.token }}
        shell: bash
        run: |
          set -euo pipefail
          version="${GITHUB_REF_NAME#australian-tax-calculators/v}"
          policy="$(sed -n 's/.*release-binary\.yml@\([0-9a-f]\{40\}\)$/\1/p' .github/workflows/release-australian-tax-calculators.yml)"
          [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && "$policy" =~ ^[0-9a-f]{40}$ ]]
          archives=("australian-tax-calculators-$version-"{x86_64,aarch64}-{unknown-linux-musl.tar.gz,apple-darwin.tar.gz,pc-windows-msvc.zip})
          pins=(--repo "$GITHUB_REPOSITORY" --source-ref "$GITHUB_REF" --source-digest "$GITHUB_SHA"
                --signer-workflow ryanduguid/release-policy/.github/workflows/release-binary.yml
                --signer-digest "$policy")
          mkdir dist "$RUNNER_TEMP/assets"
          cd "$RUNNER_TEMP/assets"
          gh release download "$GITHUB_REF_NAME" --repo "$GITHUB_REPOSITORY" \
            --pattern SHA256SUMS "${archives[@]/#/--pattern=}"
          gh attestation verify SHA256SUMS "${pins[@]}"
          sha256sum --check --ignore-missing --strict SHA256SUMS
          for archive in "${archives[@]}"; do
            gh attestation verify "$archive" "${pins[@]}"
            "$GITHUB_WORKSPACE/tools/ci-tools/target/release/ci-tools" release-wheel \
              "$archive" SHA256SUMS "$GITHUB_WORKSPACE/dist"
          done

      - name: Record the wheels' digests for the publish job
        id: digests
        shell: bash
        run: |
          set -euo pipefail
          cd dist
          [[ "$(find . -name '*.whl' | wc -l)" -eq 6 ]]
          { echo "sums<<SUMS"; sha256sum -- *.whl; echo SUMS; } >> "$GITHUB_OUTPUT"

      - uses: actions/upload-artifact@<sha> # v<version>
        with:
          name: pypi-wheels
          path: dist/
          if-no-files-found: error
          retention-days: 7

  pypi:
    name: publish to PyPI
    needs: wheels
    runs-on: ubuntu-latest
    timeout-minutes: 15
    environment:
      name: pypi-australian-tax-calculators
      url: https://pypi.org/p/australian-tax-calculators
    permissions:
      id-token: write # Mint the OIDC token PyPI Trusted Publishing verifies.
    steps:
      - uses: actions/download-artifact@<sha> # v<version>
        with:
          name: pypi-wheels
          path: dist

      - name: Check the download holds exactly the wheels built
        env:
          SUMS: ${{ needs.wheels.outputs.sums }}
        shell: bash
        run: |
          set -euo pipefail
          cd dist
          line='^[0-9a-f]{64}  australian_tax_calculators-[0-9A-Za-z_.-]+\.whl$'
          [[ "$(sort -u <<< "$SUMS" | grep -cE "$line")" -eq 6 && "$(find . -mindepth 1 | wc -l)" -eq 6 ]]
          sha256sum --check --strict <<< "$SUMS"

      - name: Publish to PyPI via trusted publishing
        uses: pypa/gh-action-pypi-publish@<sha> # v<version>

      - name: Read the published wheels back from PyPI
        shell: bash
        run: |
          set -euo pipefail
          version="${GITHUB_REF_NAME#australian-tax-calculators/v}"
          (cd dist && sha256sum ./*.whl | sed 's|  \./|  |') | sort > built
          for _ in $(seq 30); do
            if curl -fsS "https://pypi.org/pypi/australian-tax-calculators/$version/json" -o pypi.json \
              && jq -r '.urls[] | "\(.digests.sha256)  \(.filename)"' pypi.json | sort | diff built -; then
              exit 0
            fi
            sleep 10
          done
          echo "PyPI does not list exactly the built wheels for $version" >&2
          exit 1
"#;
/// The projects archived on PyPI, which release on GitHub only.
const ARCHIVED_ON_PYPI: [&str; 8] = [
    "ato-benchmark-compare",
    "div7a-loan-review",
    "gst-review",
    "lodgment-calendar",
    "payday-super-checker",
    "solomons-sword",
    "the-exchequer-tally",
    "the-wip-tally",
];
/// The only form Dependabot rewrites: a full commit SHA and its version comment.
const ACTION_PIN: &str = r"(?m)^( *(?:- )?uses: [^\s@]+)@[0-9a-f]{40} # v[0-9]+(?:\.[0-9]+)*$";

fn toml_at(path: &str) -> toml::Table {
    toml::from_str(&read(path)).unwrap()
}

/// The text between one key line and the next.
fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let after = text
        .split_once(start)
        .unwrap_or_else(|| panic!("no {start:?}"))
        .1;
    after.split(end).next().unwrap()
}

#[test]
fn calendar_tags_select_one_release_family() {
    let text = workflow(CALENDAR);
    for job in [
        "\n  release:\n    if: startsWith(github.ref, 'refs/tags/lodgment-calendar/v0.')\n",
        "\n  native:\n    if: ${{ !startsWith(github.ref, 'refs/tags/lodgment-calendar/v0.') }}\n",
    ] {
        assert!(text.contains(job), "{job}");
    }
    let calendar = "packages/lodgment-calendar";
    let cargo = toml_at(&format!("{calendar}/Cargo.toml"));
    let package = &cargo["package"];
    let version = package["version"].as_str().unwrap();
    // The policy refuses publish = ["crates-io"] unless the native job names
    // that registry; v1.0.0's tag was spent on that refusal.
    let registries: Vec<&str> = package["publish"]
        .as_array()
        .unwrap()
        .iter()
        .map(|registry| registry.as_str().unwrap())
        .collect();
    assert_eq!(registries, ["crates-io"]);
    assert!(
        text.contains("      artifact-stem: lodgment-calendar\n      crate-registry: crates-io\n")
    );
    let python = toml_at(&format!("{calendar}/pyproject.toml"));
    let python_version = python["project"]["version"].as_str().unwrap();
    assert_eq!(read(&format!("{calendar}/VERSION")), format!("{version}\n"));
    let notes = read(&format!("{calendar}/RELEASE_NOTES.md"));
    let headings: Vec<&str> = notes.lines().collect();
    assert!(headings.contains(&format!("# v{version}").as_str()));
    assert!(
        [format!("# v{version}"), format!("# v{python_version}")].contains(&headings[0].to_owned())
    );
    let binstall = &package["metadata"]["binstall"];
    assert_eq!(binstall["bin-dir"].as_str(), Some("{ bin }{ binary-ext }"));
    for target in ["x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"] {
        assert_eq!(
            binstall["overrides"][target]["pkg-fmt"].as_str(),
            Some("zip"),
            "{target}"
        );
    }
}

#[test]
fn the_connector_release_requires_its_checks_and_holds_no_secret() {
    // No reusable release-policy workflow builds a Worker bundle, so this caller
    // runs the policy's gates itself. It never deploys, so it needs no secret.
    let text = workflow(CONNECTOR);
    let block =
        Regex::new(r"(?m)^          REQUIRED_CHECKS: \|\n((?:            [^\n]*\n)+)").unwrap();
    let found = block.captures(&text).expect("a REQUIRED_CHECKS block");
    let actual: Vec<&str> = found[1].lines().map(str::trim).collect();
    assert_eq!(actual, CONNECTOR_CHECKS);
    for selector in actual {
        assert!(
            repo().join(selector.split(": ").next().unwrap()).is_file(),
            "{selector}"
        );
    }
    assert!(!text.contains("secrets."));
    assert!(!text.contains("wrangler deploy"));
    let pinned = Regex::new(r"@[0-9a-f]{40}$").unwrap();
    for used in Regex::new(r"(?m)^\s*(?:- )?uses: (\S+)")
        .unwrap()
        .captures_iter(&text)
    {
        assert!(pinned.is_match(&used[1]), "{}", &used[1]);
    }
    let directory = "tools/aus-accounting-connector";
    let version = toml_at(&format!("{directory}/Cargo.toml"))["package"]["version"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(read(&format!("{directory}/RELEASE_NOTES.md")).starts_with(&format!("# v{version}\n")));
}

#[test]
fn the_payg_npm_release_requires_its_checks_and_holds_no_secret() {
    let text = workflow(PAYG_NPM);
    let block =
        Regex::new(r"(?m)^          REQUIRED_CHECKS: \|\n((?:            [^\n]*\n)+)").unwrap();
    let found = block.captures(&text).expect("a REQUIRED_CHECKS block");
    let actual: Vec<&str> = found[1].lines().map(str::trim).collect();
    assert_eq!(actual, PAYG_NPM_CHECKS);
    for selector in actual {
        assert!(
            repo().join(selector.split(": ").next().unwrap()).is_file(),
            "{selector}"
        );
    }
    assert!(!text.contains("secrets."));
    assert!(!text.contains("NODE_AUTH_TOKEN"));
    assert!(
        text.lines().any(|line| line.trim()
            == r#"run: npm publish --provenance --access public "./dist/$ASSET""#)
    );
    assert!(
        text.as_bytes()
            .iter()
            .all(|byte| (32..127).contains(byte) || matches!(byte, 9 | 10))
    );
    let pinned = Regex::new(r"@[0-9a-f]{40}$").unwrap();
    for used in Regex::new(r"(?m)^\s*(?:- )?uses: (\S+)")
        .unwrap()
        .captures_iter(&text)
    {
        assert!(pinned.is_match(&used[1]), "{}", &used[1]);
    }
    let directory = "tools/payg-withholding-npm";
    let cargo_version = toml_at(&format!("{directory}/Cargo.toml"))["package"]["version"]
        .as_str()
        .unwrap()
        .to_owned();
    let pkg: serde_json::Value =
        serde_json::from_str(&read(&format!("{directory}/package.json"))).unwrap();
    assert_eq!(pkg["name"].as_str(), Some("payg-withholding"));
    assert_eq!(pkg["version"].as_str(), Some(cargo_version.as_str()));
    assert_eq!(pkg["publishConfig"]["access"].as_str(), Some("public"));
    assert_ne!(pkg["private"].as_bool(), Some(true));
    assert!(
        read(&format!("{directory}/RELEASE_NOTES.md"))
            .starts_with(&format!("# v{cargo_version}\n"))
    );
}

#[test]
fn the_calculators_release_workflow_is_the_reviewed_text() {
    // The wheels job wraps only assets whose attestations and sums it has
    // verified first, and the pypi job publishes those wheels from a tag only,
    // through trusted publishing, running nothing from the repository.
    // GitHub reads every byte of the file (a '#' line in a run block is
    // script, and its ${{ }} is expanded), and the triggers, permissions,
    // concurrency and the other job shape the pypi job too, so the whole file
    // must equal the reviewed text. Only a Dependabot pin bump is tolerated.
    // The release-policy pin has no version comment, so it is compared as is.
    // Only printable ASCII, tab and newline: bash splits lines at a newline
    // alone, so a CR, U+2028, NEL, form feed or no-break space could hide a command.
    let data =
        std::fs::read(repo().join(".github/workflows/release-australian-tax-calculators.yml"))
            .unwrap();
    let stray: Vec<u8> = data
        .iter()
        .copied()
        .filter(|byte| !((32..127).contains(byte) || matches!(byte, 9 | 10)))
        .collect();
    assert!(
        stray.is_empty(),
        "the workflow holds bytes other than printable ASCII, tab and newline"
    );
    let text = String::from_utf8(data).unwrap();
    assert!(
        !text.contains("<sha>"),
        "an action must be pinned to a full 40-character commit SHA"
    );
    let pinned = Regex::new(ACTION_PIN)
        .unwrap()
        .replace_all(&text, "${1}@<sha> # v<version>");
    if pinned != CALCULATORS_RELEASE {
        let reviewed: Vec<&str> = CALCULATORS_RELEASE.split('\n').collect();
        let actual: Vec<&str> = pinned.split('\n').collect();
        let line = reviewed
            .iter()
            .zip(&actual)
            .take_while(|(a, b)| a == b)
            .count();
        panic!(
            "release-australian-tax-calculators.yml differs from the reviewed text at line {}: \
             review the change, then update CALCULATORS_RELEASE in this file to match\n\
             reviewed: {:?}\nworkflow: {:?}",
            line + 1,
            reviewed.get(line),
            actual.get(line)
        );
    }
}

#[test]
fn the_archived_projects_releases_ask_nothing_of_pypi() {
    let job = Regex::new(r"(?m)^  ([a-z-]+):$").unwrap();
    for name in ARCHIVED_ON_PYPI {
        let text = workflow(&format!("release-{name}.yml"));
        assert!(!text.to_lowercase().contains("pypi"), "{name}");
        // Only a job that publishes elsewhere takes an environment or the distribution.
        assert!(!text.contains("environment:"), "{name}");
        assert!(!text.contains("upload-dist-artifact"), "{name}");
        let (_, jobs) = text.split_once("\njobs:\n").unwrap();
        let found: Vec<&str> = job
            .captures_iter(jobs)
            .map(|header| header.extract::<1>().1[0])
            .collect();
        let expected: &[&str] = match name {
            "lodgment-calendar" => &["release", "native"],
            _ => &["release"],
        };
        assert_eq!(found, expected, "{name}");
        // Each job calls the release policy, which signs attestations with its token.
        let policy = "\n    uses: ryanduguid/release-policy/";
        assert_eq!(jobs.matches(policy).count(), found.len(), "{name}");
        assert_eq!(text.matches("id-token:").count(), found.len(), "{name}");
    }
}

/// The MCP release's published-pins job.
/// The jobs of `text` named `names`, in that order, each up to the next.
fn jobs<'a>(text: &'a str, names: &[&str]) -> Vec<&'a str> {
    let starts: Vec<usize> = names
        .iter()
        .map(|name| text.find(&format!("\n  {name}:\n")).unwrap())
        .chain([text.len()])
        .collect();
    assert!(starts.is_sorted(), "{names:?}");
    starts
        .windows(2)
        .map(|pair| &text[pair[0]..pair[1]])
        .collect()
}

#[test]
fn the_mcp_release_publishes_only_wheels_it_built_and_started() {
    let text = workflow(MCP_RELEASE);
    let [release, wheels, trial, pypi] = jobs(&text, &["release", "wheels", "trial", "pypi"])[..]
    else {
        panic!("4 jobs");
    };
    let version = read("apps/aus-accounting-mcp/VERSION");
    let tag = format!(
        "github.ref == 'refs/tags/aus-accounting-mcp/v{}'",
        version.trim()
    );
    let last = "# The final PyPI release.\n";
    assert!(wheels.contains(&format!(
        "\n    needs: release\n    if: github.event_name == 'workflow_dispatch' || {tag} {last}"
    )));
    assert!(trial.contains("\n    needs: wheels\n"));
    assert!(trial.contains("os: [ubuntu-latest, windows-latest, macos-latest]"));
    assert!(trial.contains("SERVER_WHEELS: ${{ github.workspace }}/dist"));
    assert!(pypi.contains(&format!(
        "\n    needs: [wheels, trial]\n    if: github.event_name == 'push' && {tag} {last}"
    )));
    // PyPI's trusted publisher names this file and environment. The job that holds
    // the token runs nothing from the repository.
    assert!(pypi.contains("      name: pypi-aus-accounting-mcp\n"));
    assert!(!pypi.contains("actions/checkout@"));
    assert!(
        pypi.find("sha256sum --check --strict").unwrap()
            < pypi.find("gh-action-pypi-publish@").unwrap()
    );
    for job in [wheels, trial] {
        assert!(!job.contains("id-token") && !job.contains(": write"));
    }
    assert!(release.contains("dry-run: ${{ github.event_name == 'workflow_dispatch' }}"));
}

#[test]
fn the_archives_script_verifies_the_release_before_anything_uses_it() {
    let script = read("apps/aus-accounting-mcp/scripts/fetch_release_archives.sh");
    let (dry_run, release) = script.split_once("\n    exit\nfi\n").unwrap();
    // A dry run attests nothing, so it counts only on the commit it ran on.
    assert!(dry_run.contains(".head_sha == $sha and .path == $path"));
    for pin in [
        r#"--source-ref "refs/tags/$tag" --source-digest "$GITHUB_SHA""#,
        "--signer-workflow ryanduguid/release-policy/.github/workflows/release-binary.yml",
        r#"--signer-digest "$policy")"#,
        r#"for file in SHA256SUMS "${archives[@]}"; do"#,
        r#"gh attestation verify "$file" "${pins[@]}""#,
        "sha256sum --check --ignore-missing --strict SHA256SUMS",
    ] {
        assert_eq!(release.matches(pin).count(), 1, "{pin}");
    }
    // The script reads the policy commit from the release workflow's own pin.
    let pin = Regex::new(r"(?m)release-binary\.yml@[0-9a-f]{40}$").unwrap();
    assert_eq!(pin.find_iter(&workflow(MCP_RELEASE)).count(), 1);
    let build = "fetch_release_archives.sh \"$RUNNER_TEMP/archives\"";
    assert_eq!(workflow(MCP_BUNDLE).matches(build).count(), 2);
}

#[test]
fn the_mcp_bundle_starts_on_3_systems_before_its_release() {
    let text = workflow(MCP_BUNDLE);
    let [pack, verify, start, release] = jobs(&text, &["pack", "verify", "start", "release"])[..]
    else {
        panic!("4 jobs");
    };
    for job in [pack, verify] {
        assert!(job.contains("stage_bundle.sh"));
    }
    assert!(text.contains("\nenv:\n  DRY_RUN_ID: ${{ inputs.dry-run-id }}\n"));
    // npm code runs in the pack job alone, whose output the verify job compares.
    assert_eq!(text.matches("npx ").count(), pack.matches("npx ").count());
    assert!(verify.contains(r#".mcpb" "$RUNNER_TEMP/staged""#));
    assert!(verify.contains("    runs-on: ubuntu-latest\n"));
    assert!(start.contains("os: [windows-latest, macos-latest]"));
    assert!(start.contains(r#"check_bundle.py "$file""#));
    assert!(
        release.contains("\n    needs: [verify, start]\n    if: github.event_name == 'push'\n")
    );
    for job in [pack, verify, start] {
        assert!(!job.contains(": write"));
    }
}

#[test]
fn registry_readback_runs_after_publish_with_read_only_permissions() {
    let text = workflow("publish-mcp.yml");
    let (_, readback) = text.split_once("\n  readback:\n").unwrap();
    assert!(readback.contains("    needs: publish\n"));
    assert!(readback.contains("    permissions:\n      contents: read\n    steps:"));
    assert!(!readback.contains("environment:"));
    assert!(!readback.contains("mcp-publisher"));
    assert!(readback.contains("ref: ${{ github.sha }}"));
    // The digest reaches the credentialed job as an output, never as a file.
    let publish = between(&text, "\n  publish:\n", "\n  readback:\n");
    assert!(publish.contains("BUNDLE_SHA256: ${{ needs.preflight.outputs.bundle-sha256 }}"));
    assert!(publish.contains(r#"[[ "$BUNDLE_SHA256" =~ ^[0-9a-f]{64}$ ]]"#));
    assert!(
        readback.contains(r#"registry_preflight.py --readback | tee -a "$GITHUB_STEP_SUMMARY""#)
    );
}

#[test]
fn python_components_pin_their_build_backend() {
    // release-python builds without isolation, so each component's backend must
    // come from its locked dev extra, pinned exactly as [build-system] requires.
    let source = Regex::new(r"(?m)^      source-directory: (\S+)$").unwrap();
    let mut names: Vec<String> = std::fs::read_dir(repo().join(".github/workflows"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("release-") && name.ends_with(".yml"))
        .collect();
    names.sort();
    let mut components = Vec::new();
    for name in names {
        let text = workflow(&name);
        if text.contains("release-python.yml@") {
            let found = source.captures(&text).unwrap_or_else(|| panic!("{name}"));
            components.push(found[1].to_owned());
        }
    }
    assert_eq!(components, ["packages/lodgment-calendar"]);
    for component in components {
        let project = toml_at(&format!("{component}/pyproject.toml"));
        let requires = project["build-system"]["requires"].as_array().unwrap();
        assert!(!requires.is_empty(), "{component}");
        let dev = project["project"]["optional-dependencies"]["dev"]
            .as_array()
            .unwrap();
        for requirement in requires {
            assert!(dev.contains(requirement), "{component}: {requirement:?}");
        }
    }
}

#[test]
fn the_weekly_rehearsal_starts_exactly_the_releases_with_a_dry_run() {
    let mut names: Vec<String> = std::fs::read_dir(repo().join(".github/workflows"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("release-"))
        .filter(|name| workflow(name).contains("\n  workflow_dispatch:"))
        .collect();
    names.sort();
    for name in &names {
        assert!(
            workflow(name)
                .contains("\n      dry-run: ${{ github.event_name == 'workflow_dispatch' }}\n"),
            "{name}"
        );
    }
    let rehearsal = workflow("weekly-release-rehearsal.yml");
    let started: Vec<&str> = rehearsal
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("release-"))
        .collect();
    assert_eq!(started, names);
}
