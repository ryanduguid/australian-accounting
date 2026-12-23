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
/// The jobs that publish a retiring project's final PyPI release, with
/// `<name>`, `<dist>` and `<version>` for its own, and the calendar's job names
/// written as the others'.
const FINAL_PYPI_JOBS: &str = r#"
  wheels:
    needs: release
    if: github.event_name == 'push' && github.ref == 'refs/tags/<name>/v<version>' # The final PyPI release.
    permissions:
      attestations: read # Verify the release assets' attestations.
      contents: read # Download the published release assets.
    uses: ./.github/workflows/native-wheels.yml
    with:
      component: <name>

  pypi:
    name: publish the wheels to PyPI
    needs: wheels
    runs-on: ubuntu-latest
    timeout-minutes: 15
    environment:
      name: pypi-<name>
      url: https://pypi.org/p/<name>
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
          line='^[0-9a-f]{64}  <dist>-[0-9A-Za-z_.-]+\.whl$'
          [[ "$(sort -u <<< "$SUMS" | grep -cE "$line")" -eq 6 && "$(find . -mindepth 1 | wc -l)" -eq 6 ]]
          sha256sum --check --strict <<< "$SUMS"

      - name: Publish to PyPI via trusted publishing
        uses: pypa/gh-action-pypi-publish@<sha> # v<version>

      - name: Read the published wheels back from PyPI
        shell: bash
        run: |
          set -euo pipefail
          version="${GITHUB_REF_NAME#<name>/v}"
          (cd dist && sha256sum -- *.whl) | sort > built
          for _ in $(seq 30); do
            if curl -fsS "https://pypi.org/pypi/<name>/$version/json" -o pypi.json \
              && jq -r '.urls[] | "\(.digests.sha256)  \(.filename)"' pypi.json | sort | diff built -; then
              exit 0
            fi
            sleep 10
          done
          echo "PyPI does not list exactly the built wheels for $version" >&2
          exit 1
"#;
/// Each project whose final PyPI release wraps its Rust executables.
const FINAL_PYPI: [&str; 8] = [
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
        "\n  pypi:\n    name: publish to PyPI\n    needs: release\n",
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
fn the_final_pypi_releases_publish_only_the_verified_wheels() {
    // As above, each job is the reviewed text: the wheels come from the shared
    // workflow, and the job with the PyPI token runs nothing from the repository.
    let tag = Regex::new(r"(?m)^    if: github\.event_name == 'push' && github\.ref == 'refs/tags/([a-z0-9-]+)/v([0-9]+\.[0-9]+\.[0-9]+)' # The final PyPI release\.$").unwrap();
    let pin = Regex::new(ACTION_PIN).unwrap();
    for name in FINAL_PYPI {
        let text = workflow(&format!("release-{name}.yml"));
        let at = text.find("\n  wheels:\n").unwrap();
        let mut jobs = text[at..].to_owned();
        if name == "lodgment-calendar" {
            jobs = jobs
                .replacen("    needs: native\n", "    needs: release\n", 1)
                .replacen("\n  pypi-wheels:\n", "\n  pypi:\n", 1);
        }
        let found = tag
            .captures(&jobs)
            .unwrap_or_else(|| panic!("{name}: no final tag"));
        assert_eq!(&found[1], name);
        // A tag for any other version is a green run that skips PyPI. Drop this for a
        // project once its final PyPI release is out.
        let version = read(&format!("packages/{name}/VERSION"));
        assert_eq!(&found[2], version.trim(), "{name}: the final tag's version");
        let reviewed = FINAL_PYPI_JOBS
            .replace("<name>", name)
            .replace("<dist>", &name.replace('-', "_"))
            .replacen("/v<version>'", &format!("/v{}'", &found[2]), 1);
        let pinned = pin.replace_all(&jobs, "${1}@<sha> # v<version>");
        assert_eq!(pinned, reviewed, "{name}");
    }
}

#[test]
fn the_shared_wheels_job_verifies_each_archive_before_it_wraps_it() {
    // PyPI trusts no reusable workflow, so this one never holds an OIDC token.
    let text = workflow("native-wheels.yml");
    assert!(!text.contains("id-token") && !text.contains("write"));
    let mut from = 0;
    for step in [
        r#"gh attestation verify SHA256SUMS "${pins[@]}""#,
        "sha256sum --check --ignore-missing --strict SHA256SUMS",
        r#"gh attestation verify "$archive" "${pins[@]}""#,
        "ci-tools\" release-wheel",
        r#""$archive" SHA256SUMS "$GITHUB_WORKSPACE/dist""#,
    ] {
        from += text[from..].find(step).unwrap_or_else(|| panic!("{step}"));
    }
    // The calculators release keeps its own copy of these commands.
    let commands = between(&text, "          pins=(", "      - uses: ");
    assert!(CALCULATORS_RELEASE.contains(commands));
    // Long enough to rerun a publish job that stopped part way.
    assert!(text.contains("          retention-days: 7\n"));
}

/// The MCP release's published-pins job.
fn published_pins(text: &str) -> &str {
    between(text, "\n  published-pins:\n", "\n  release:\n")
}

#[test]
fn the_mcp_release_runs_its_demo_against_the_pypi_pins() {
    // The workspace runs the checked-out engines, so only an install outside
    // it proves the engines the published wheel pins. 0.2.9 shipped a quick
    // proof its own pins could not reproduce.
    let text = workflow(MCP_RELEASE);
    let job = published_pins(&text);
    assert!(job.contains(r#"uv venv --python 3.14 "$RUNNER_TEMP/pins""#));
    assert_eq!(
        job.matches("working-directory: ${{ runner.temp }}").count(),
        3
    );
    assert!(
        job.contains("uv pip install --python pins/bin/python --only-binary ':all:' dist/*.whl")
    );
    assert!(job.contains(
        r#"diff -u "$GITHUB_WORKSPACE/apps/aus-accounting-mcp/docs/quick-proof.txt" demo.txt"#
    ));
    assert!(job.contains(
        r#"pins/bin/python -I "$GITHUB_WORKSPACE/apps/aus-accounting-mcp/scripts/check_installed_worksheets.py""#
    ));
    assert!(
        read("apps/aus-accounting-mcp/scripts/check_installed_worksheets.py")
            .contains(r#""get_reviewed_rate""#)
    );
    let release = between(&text, "\n  release:\n", "\n  pypi:");
    assert!(
        Regex::new(r"(?m)^    needs: published-pins$")
            .unwrap()
            .is_match(release)
    );
}

#[test]
fn mcp_release_checks_readme_pins_before_the_wheel_build() {
    let text = workflow(MCP_RELEASE);
    let job = published_pins(&text);
    assert!(job.find("readme_pins(Path").unwrap() < job.find("uv build --wheel").unwrap());
}

#[test]
fn calculators_consumers_verify_the_adapters_signer() {
    // Both run only on tags, so a broken read would first show at a release.
    let adapter = read("apps/aus-accounting-mcp/aus_accounting_mcp/adapters/tax.py");
    let signer = Regex::new(r#"(?m)^CALCULATORS_SIGNER = "[0-9a-f]{40}"$"#).unwrap();
    assert_eq!(signer.find_iter(&adapter).count(), 1);
    let reading =
        r#"policy="$(sed -n 's/^CALCULATORS_SIGNER = "\([0-9a-f]\{40\}\)"$/\1/p' "$adapter")""#;
    for consumer in [
        ".github/workflows/release-aus-accounting-mcp.yml",
        "apps/aus-accounting-mcp/scripts/stage_bundle_calculators.sh",
    ] {
        let text = read(consumer);
        for line in [
            reading,
            r#"[[ "$commit" =~ ^[0-9a-f]{40}$ ]]"#,
            r#"--signer-digest "$policy")"#,
        ] {
            assert_eq!(text.matches(line).count(), 1, "{consumer}: {line}");
        }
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
    assert_eq!(
        components,
        ["apps/aus-accounting-mcp", "packages/lodgment-calendar"]
    );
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
