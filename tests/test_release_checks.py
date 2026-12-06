# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Require the reviewed component checks before a release can publish."""

import difflib
import re
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CALENDAR = "release-lodgment-calendar.yml"
# These are component jobs from successful main-branch runs, plus aggregates that
# require every job in their workflow to succeed; never a skip-tolerant aggregate
# gate. Review the list when a component's CI contract changes.
# The Rust selector tests read the workflow names as string literals.
REQUIRED = {
    "release-aus-accounting-mcp.yml": [
        ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
        ".github/workflows/ci.yml: dependency-audit",
        ".github/workflows/ci.yml: lint",
        ".github/workflows/ci.yml: test (ubuntu-latest, 3.14)",
        ".github/workflows/ci.yml: test (windows-latest, 3.14)",
        ".github/workflows/boundaries.yml: boundaries",
        ".github/workflows/codeql.yml: Analyze Python",
        ".github/workflows/codeql.yml: codeql-gates"
    ],
    "release-australian-tax-calculators.yml": [
        ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
        ".github/workflows/ci.yml: rust australian-tax-calculators / check (ubuntu-latest)",
        ".github/workflows/ci.yml: rust australian-tax-calculators / check (windows-latest)",
        ".github/workflows/ci.yml: rust australian-tax-calculators / check (macos-latest)",
        ".github/workflows/ci.yml: rust australian-tax-calculators / dependency-audit",
        ".github/workflows/boundaries.yml: boundaries",
        ".github/workflows/codeql.yml: Analyze Rust",
        ".github/workflows/codeql.yml: codeql-gates"
    ],
    "release-lodgment-calendar.yml": [
        ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
        ".github/workflows/ci.yml: package lodgment-calendar / build",
        ".github/workflows/ci.yml: package lodgment-calendar / dependency-audit",
        ".github/workflows/ci.yml: package lodgment-calendar / lint",
        ".github/workflows/ci.yml: package lodgment-calendar / test (3.14)",
        ".github/workflows/boundaries.yml: boundaries",
        ".github/workflows/codeql.yml: Analyze Python",
        ".github/workflows/codeql.yml: codeql-gates"
    ],
    "release-solomons-sword.yml": [
        ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
        ".github/workflows/ci.yml: rust solomons-sword / check (ubuntu-latest)",
        ".github/workflows/ci.yml: rust solomons-sword / check (windows-latest)",
        ".github/workflows/ci.yml: rust solomons-sword / check (macos-latest)",
        ".github/workflows/ci.yml: rust solomons-sword / dependency-audit",
        ".github/workflows/boundaries.yml: boundaries",
        ".github/workflows/codeql.yml: Analyze Rust",
        ".github/workflows/codeql.yml: codeql-gates"
    ],
    "release-the-exchequer-tally.yml": [
        ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
        ".github/workflows/ci.yml: rust the-exchequer-tally / check (ubuntu-latest)",
        ".github/workflows/ci.yml: rust the-exchequer-tally / check (windows-latest)",
        ".github/workflows/ci.yml: rust the-exchequer-tally / check (macos-latest)",
        ".github/workflows/ci.yml: rust the-exchequer-tally / dependency-audit",
        ".github/workflows/boundaries.yml: boundaries",
        ".github/workflows/codeql.yml: Analyze Rust",
        ".github/workflows/codeql.yml: codeql-gates"
    ],
}
CALENDAR_NATIVE_CHECKS = [
    ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
    ".github/workflows/ci.yml: rust lodgment-calendar / check (ubuntu-latest)",
    ".github/workflows/ci.yml: rust lodgment-calendar / check (windows-latest)",
    ".github/workflows/ci.yml: rust lodgment-calendar / check (macos-latest)",
    ".github/workflows/ci.yml: rust lodgment-calendar / Rust dependency-audit",
    ".github/workflows/boundaries.yml: boundaries",
    ".github/workflows/codeql.yml: Analyze Rust",
    ".github/workflows/codeql.yml: codeql-gates",
]
CONNECTOR = "release-aus-accounting-connector.yml"
CONNECTOR_CHECKS = [
    ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
    ".github/workflows/aus-accounting-connector.yml: core",
    ".github/workflows/aus-accounting-connector.yml: dependency-audit (apps/aus-accounting-mcp/core)",
    ".github/workflows/aus-accounting-connector.yml: dependency-audit (tools/aus-accounting-connector)",
    ".github/workflows/aus-accounting-connector.yml: worker",
    ".github/workflows/boundaries.yml: boundaries",
    ".github/workflows/codeql.yml: Analyze Rust",
    ".github/workflows/codeql.yml: codeql-gates",
]


# release-australian-tax-calculators.yml as reviewed, whole and exact, except
# that each pin Dependabot maintains reads @<sha> # v<version>.
CALCULATORS_RELEASE = r"""name: Release australian-tax-calculators

# Binary release for packages/australian-tax-calculators. The namespaced tag
# australian-tax-calculators/vX.Y.Z selects exactly this crate: the reusable
# release-policy workflow binds the tag, the crate directory, VERSION, the
# literal Cargo.toml version, the RELEASE_NOTES.md header, Cargo.lock and the
# main commit before it builds the Linux and Windows executables, attests them
# and publishes the immutable GitHub release. The wheels job then wraps those 2
# attested executables, byte for byte, in wheels of the PyPI distribution
# australian-tax-calculators, and the pypi job publishes those wheels through
# its trusted publisher without checking out or building anything. Nothing
# goes to crates.io.

on:
  push:
    tags: ["australian-tax-calculators/v*"]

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
    uses: ryanduguid/release-policy/.github/workflows/release-binary.yml@c804e3f9ddfbb9ca86963680ea52d1f97ce6c4be
    with:
      artifact-stem: australian-tax-calculators
      required-checks: |
        .github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner
        .github/workflows/ci.yml: rust australian-tax-calculators / check (ubuntu-latest)
        .github/workflows/ci.yml: rust australian-tax-calculators / check (windows-latest)
        .github/workflows/ci.yml: rust australian-tax-calculators / check (macos-latest)
        .github/workflows/ci.yml: rust australian-tax-calculators / dependency-audit
        .github/workflows/boundaries.yml: boundaries
        .github/workflows/codeql.yml: Analyze Rust
        .github/workflows/codeql.yml: codeql-gates
      source-directory: packages/australian-tax-calculators
      tag-prefix: australian-tax-calculators

  wheels:
    name: build the PyPI wheels
    needs: release
    runs-on: ubuntu-latest
    timeout-minutes: 15
    outputs:
      sum-1: ${{ steps.digests.outputs.sum-1 }}
      sum-2: ${{ steps.digests.outputs.sum-2 }}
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
          archives=("australian-tax-calculators-$version-x86_64-unknown-linux-musl.tar.gz"
                    "australian-tax-calculators-$version-x86_64-pc-windows-msvc.zip")
          pins=(--repo "$GITHUB_REPOSITORY" --source-ref "$GITHUB_REF" --source-digest "$GITHUB_SHA"
                --signer-workflow ryanduguid/release-policy/.github/workflows/release-binary.yml
                --signer-digest "$policy")
          mkdir dist "$RUNNER_TEMP/assets"
          cd "$RUNNER_TEMP/assets"
          gh release download "$GITHUB_REF_NAME" --repo "$GITHUB_REPOSITORY" \
            --pattern SHA256SUMS --pattern "${archives[0]}" --pattern "${archives[1]}"
          gh attestation verify SHA256SUMS "${pins[@]}"
          sha256sum --check --ignore-missing --strict SHA256SUMS
          for archive in "${archives[@]}"; do
            gh attestation verify "$archive" "${pins[@]}"
            "$GITHUB_WORKSPACE/tools/ci-tools/target/release/ci-tools" calculators-wheel \
              "$archive" "$GITHUB_WORKSPACE/dist"
          done

      - name: Record the wheels' digests for the publish job
        id: digests
        shell: bash
        run: |
          set -euo pipefail
          cd dist
          mapfile -t sums < <(sha256sum -- *.whl | sort)
          [[ ${#sums[@]} -eq 2 ]]
          { echo "sum-1=${sums[0]}"; echo "sum-2=${sums[1]}"; } >> "$GITHUB_OUTPUT"

      - uses: actions/upload-artifact@<sha> # v<version>
        with:
          name: pypi-wheels
          path: dist/
          if-no-files-found: error
          retention-days: 1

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
          SUM_1: ${{ needs.wheels.outputs.sum-1 }}
          SUM_2: ${{ needs.wheels.outputs.sum-2 }}
        shell: bash
        run: |
          set -euo pipefail
          line='^[0-9a-f]{64}  australian_tax_calculators-[0-9A-Za-z_.-]+\.whl$'
          [[ "$SUM_1" =~ $line && "$SUM_2" =~ $line && "$SUM_1" != "$SUM_2" ]]
          cd dist
          [[ "$(find . -mindepth 1 | wc -l)" -eq 2 ]]
          { echo "$SUM_1"; echo "$SUM_2"; } | sha256sum --check --strict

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
"""
# The only form Dependabot rewrites: a full commit SHA and its version comment.
ACTION_PIN = re.compile(
    r"^( *(?:- )?uses: [^\s@]+)@[0-9a-f]{40} # v[0-9]+(?:\.[0-9]+)*$", re.MULTILINE
)


class ReleaseChecksTests(unittest.TestCase):
    def test_every_release_caller_requires_its_component_checks(self) -> None:
        workflows = ROOT / ".github" / "workflows"
        callers = sorted(
            path.name for path in workflows.glob("release*") if path.suffix in {".yml", ".yaml"}
        )
        self.assertEqual(callers, sorted([*REQUIRED, CONNECTOR]))
        # The pin is the callers' to set; a re-pin edits the callers and nothing here.
        pins: set[str] = set()
        jobs = [(filename, "release", checks) for filename, checks in REQUIRED.items()]
        jobs.append((CALENDAR, "native", CALENDAR_NATIVE_CHECKS))
        for filename, name, expected in jobs:
            with self.subTest(workflow=filename, job=name):
                text = (workflows / filename).read_text(encoding="utf-8")
                following = text.split(f"\n  {name}:\n", 1)[1]
                job = re.split(r"\n  [a-z][a-z-]*:\n", following, maxsplit=1)[0]
                pin = re.search(
                    r"(?m)^    uses: ryanduguid/release-policy/\.github/workflows/"
                    r"release-(?:python|archive|skills|binary)\.yml@([0-9a-f]{40})$",
                    job,
                )
                self.assertIsNotNone(pin, "release-policy is not pinned by full commit")
                assert pin is not None
                pins.add(pin.group(1))
                permissions = job.split("    permissions:\n", 1)[1].split("    uses:", 1)[0]
                self.assertRegex(permissions, r"(?m)^      actions: read(?: #.*)?$")
                match = re.search(
                    r"^      required-checks: \|\n((?:        [^\n]*\n)+)", job, re.MULTILINE,
                )
                self.assertIsNotNone(match, "missing explicit component checks")
                assert match is not None
                actual = [line.strip() for line in match.group(1).splitlines()]
                self.assertCountEqual(actual, expected)
                self.assertEqual(len(actual), len(set(actual)), "duplicate check selector")
                for selector in actual:
                    path, name = selector.split(": ", 1)
                    self.assertTrue((ROOT / path).is_file(), path)
                    self.assertFalse(name.endswith(" / gates"), name)
        self.assertEqual(len(pins), 1, f"release callers pin different policies: {pins}")
        connector = (workflows / CONNECTOR).read_text(encoding="utf-8")
        self.assertEqual(connector.count(f"          ref: {pins.pop()}\n"), 2)

    def test_calendar_tags_select_one_release_family(self) -> None:
        text = (ROOT / ".github" / "workflows" / CALENDAR).read_text(encoding="utf-8")
        self.assertIn("\n  release:\n    if: startsWith(github.ref, 'refs/tags/lodgment-calendar/v0.')\n", text)
        self.assertIn("\n  native:\n    if: ${{ !startsWith(github.ref, 'refs/tags/lodgment-calendar/v0.') }}\n", text)
        self.assertIn("\n  pypi:\n    name: publish to PyPI\n    needs: release\n", text)
        calendar = ROOT / "packages" / "lodgment-calendar"
        package = tomllib.loads((calendar / "Cargo.toml").read_text(encoding="utf-8"))["package"]
        version = package["version"]
        python_version = tomllib.loads((calendar / "pyproject.toml").read_text(encoding="utf-8"))["project"]["version"]
        self.assertEqual((calendar / "VERSION").read_text(encoding="utf-8"), f"{version}\n")
        headings = (calendar / "RELEASE_NOTES.md").read_text(encoding="utf-8").splitlines()
        self.assertIn(f"# v{version}", headings)
        self.assertIn(headings[0], {f"# v{version}", f"# v{python_version}"})
        binstall = package["metadata"]["binstall"]
        self.assertEqual(binstall["bin-dir"], "{ bin }{ binary-ext }")
        for target in ("x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"):
            self.assertEqual(binstall["overrides"][target]["pkg-fmt"], "zip")

    def test_the_connector_release_requires_its_checks_and_holds_no_secret(self) -> None:
        # No reusable release-policy workflow builds a Worker bundle, so this caller
        # runs the policy's gates itself. It never deploys, so it needs no secret.
        text = (ROOT / ".github" / "workflows" / CONNECTOR).read_text(encoding="utf-8")
        match = re.search(r"^          REQUIRED_CHECKS: \|\n((?:            [^\n]*\n)+)", text, re.MULTILINE)
        assert match is not None
        actual = [line.strip() for line in match.group(1).splitlines()]
        self.assertEqual(actual, CONNECTOR_CHECKS)
        for selector in actual:
            self.assertTrue((ROOT / selector.split(": ", 1)[0]).is_file(), selector)
        self.assertNotIn("secrets.", text)
        self.assertNotIn("wrangler deploy", text)
        for line in re.findall(r"(?m)^\s*(?:- )?uses: (\S+)", text):
            self.assertRegex(line, r"@[0-9a-f]{40}$")
        directory = ROOT / "tools" / "aus-accounting-connector"
        version = tomllib.loads((directory / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
        notes = (directory / "RELEASE_NOTES.md").read_text(encoding="utf-8")
        self.assertTrue(notes.startswith(f"# v{version}\n"))

    def test_the_calculators_release_workflow_is_the_reviewed_text(self) -> None:
        # The wheels job wraps only assets whose attestations and sums it has
        # verified first, and the pypi job publishes those wheels from a tag only,
        # through trusted publishing, running nothing from the repository.
        # GitHub reads every byte of the file (a '#' line in a run block is
        # script, and its ${{ }} is expanded), and the triggers, permissions,
        # concurrency and the other job shape the pypi job too, so the whole file
        # must equal the reviewed text. Only a Dependabot pin bump is tolerated.
        # The release-policy pin has no version comment, so it is compared as is.
        # Only printable ASCII, tab and newline: bash splits lines at a newline
        # alone, so a CR, U+2028, NEL, form feed or no-break space could hide a command.
        data = (
            ROOT / ".github" / "workflows" / "release-australian-tax-calculators.yml"
        ).read_bytes()
        stray = sorted({byte for byte in data if not (32 <= byte < 127 or byte in (9, 10))})
        self.assertEqual(stray, [], "the workflow holds bytes other than printable ASCII, tab and newline")
        text = data.decode("ascii")
        self.assertNotIn("<sha>", text, "an action must be pinned to a full 40-character commit SHA")
        pinned = ACTION_PIN.sub(r"\1@<sha> # v<version>", text)
        if pinned != CALCULATORS_RELEASE:
            diff = difflib.unified_diff(
                CALCULATORS_RELEASE.split("\n"), pinned.split("\n"), "reviewed", "workflow", lineterm=""
            )
            self.fail(
                "release-australian-tax-calculators.yml differs from the reviewed text: "
                "review the change, then update CALCULATORS_RELEASE in this file to match\n"
                + "\n".join(diff)
            )

    def test_the_mcp_release_runs_its_demo_against_the_pypi_pins(self) -> None:
        # The workspace runs the checked-out engines, so only an install outside
        # it proves the engines the published wheel pins. 0.2.9 shipped a quick
        # proof its own pins could not reproduce.
        text = (ROOT / ".github" / "workflows" / "release-aus-accounting-mcp.yml").read_text(
            encoding="utf-8"
        )
        job = text.split("\n  published-pins:\n", 1)[1].split("\n  release:\n", 1)[0]
        self.assertIn('uv venv --python 3.14 "$RUNNER_TEMP/pins"', job)
        self.assertEqual(job.count("working-directory: ${{ runner.temp }}"), 3)
        self.assertIn("uv pip install --python pins/bin/python --only-binary ':all:' dist/*.whl", job)
        self.assertIn(
            'diff -u "$GITHUB_WORKSPACE/apps/aus-accounting-mcp/docs/quick-proof.txt" demo.txt', job
        )
        self.assertIn(
            'pins/bin/python -I "$GITHUB_WORKSPACE/apps/aus-accounting-mcp/scripts/check_installed_worksheets.py"',
            job,
        )
        check = ROOT / "apps" / "aus-accounting-mcp" / "scripts" / "check_installed_worksheets.py"
        self.assertIn('"get_reviewed_rate"', check.read_text(encoding="utf-8"))
        release = text.split("\n  release:\n", 1)[1].split("\n  pypi:", 1)[0]
        self.assertRegex(release, r"(?m)^    needs: published-pins$")

    def test_mcp_release_checks_readme_pins_before_the_wheel_build(self) -> None:
        text = (ROOT / ".github" / "workflows" / "release-aus-accounting-mcp.yml").read_text(
            encoding="utf-8"
        )
        job = text.split("\n  published-pins:\n", 1)[1].split("\n  release:\n", 1)[0]
        self.assertLess(job.index("readme_pins(Path"), job.index("uv build --wheel"))

    def test_calculators_consumers_verify_the_adapters_signer(self) -> None:
        # Both run only on tags, so a broken read would first show at a release.
        adapter = ROOT / "apps" / "aus-accounting-mcp" / "aus_accounting_mcp" / "adapters" / "tax.py"
        self.assertEqual(
            len(re.findall(r'(?m)^CALCULATORS_SIGNER = "[0-9a-f]{40}"$', adapter.read_text(encoding="utf-8"))),
            1,
        )
        read = """policy="$(sed -n 's/^CALCULATORS_SIGNER = "\\([0-9a-f]\\{40\\}\\)"$/\\1/p' "$adapter")\""""
        for consumer in (
            ".github/workflows/release-aus-accounting-mcp.yml",
            "apps/aus-accounting-mcp/scripts/stage_bundle_calculators.sh",
        ):
            with self.subTest(consumer=consumer):
                text = (ROOT / consumer).read_text(encoding="utf-8")
                for line in (read, '[[ "$commit" =~ ^[0-9a-f]{40}$ ]]', '--signer-digest "$policy")'):
                    self.assertEqual(text.count(line), 1, line)

    def test_registry_readback_runs_after_publish_with_read_only_permissions(self) -> None:
        text = (ROOT / ".github" / "workflows" / "publish-mcp.yml").read_text(encoding="utf-8")
        _, readback = text.split("\n  readback:\n", 1)
        self.assertIn("    needs: publish\n", readback)
        self.assertIn("    permissions:\n      contents: read\n    steps:", readback)
        self.assertNotIn("environment:", readback)
        self.assertNotIn("mcp-publisher", readback)
        self.assertIn("ref: ${{ github.sha }}", readback)
        self.assertIn('registry_preflight.py --readback | tee -a "$GITHUB_STEP_SUMMARY"', readback)

    def test_python_components_pin_their_build_backend(self) -> None:
        # release-python builds without isolation, so each component's backend must
        # come from its locked dev extra, pinned exactly as [build-system] requires.
        components = []
        for path in sorted((ROOT / ".github" / "workflows").glob("release-*.yml")):
            text = path.read_text(encoding="utf-8")
            if "release-python.yml@" in text:
                match = re.search(r"(?m)^      source-directory: (\S+)$", text)
                assert match is not None, path.name
                components.append(match.group(1))
        self.assertEqual(components, ["apps/aus-accounting-mcp", "packages/lodgment-calendar"])
        for component in components:
            with self.subTest(component=component):
                project = tomllib.loads((ROOT / component / "pyproject.toml").read_text(encoding="utf-8"))
                requires = project["build-system"]["requires"]
                self.assertTrue(requires)
                for requirement in requires:
                    self.assertIn(requirement, project["project"]["optional-dependencies"]["dev"])


if __name__ == "__main__":
    unittest.main()


class NoticePackagingTests(unittest.TestCase):
    """Every distribution ships its licence, and a component that carries a
    NOTICE for third-party data ships that too. The declaration in
    pyproject.toml is what setuptools packages into .dist-info/licenses, so
    a missing entry means a wheel without the notice."""

    def component_dirs(self) -> list[Path]:
        return sorted(
            path.parent
            for pattern in ("packages/*/pyproject.toml", "apps/*/pyproject.toml")
            for path in ROOT.glob(pattern)
        )

    def test_every_component_declares_its_licence_files(self) -> None:
        for component in self.component_dirs():
            text = (component / "pyproject.toml").read_text(encoding="utf-8")
            match = re.search(r'^license-files\s*=\s*\[(.*?)\]', text, re.M)
            self.assertIsNotNone(match, f"{component.name}: no license-files")
            declared = re.findall(r'"([^"]+)"', match.group(1))
            self.assertIn("LICENSE", declared, component.name)
            for name in declared:
                self.assertTrue((component / name).is_file(), f"{component.name}: {name}")
            if (component / "NOTICE").is_file():
                self.assertIn("NOTICE", declared, f"{component.name}: NOTICE not packaged")
                manifest = component / "MANIFEST.in"
                if manifest.is_file():
                    self.assertIn("include NOTICE", manifest.read_text(encoding="utf-8"),
                                  f"{component.name}: NOTICE missing from sdist")
