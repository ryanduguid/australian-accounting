# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Require the reviewed component checks before a release can publish."""

import re
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# These are component jobs from successful main-branch runs, plus aggregates that
# require every job in their workflow to succeed; never a skip-tolerant aggregate
# gate. Review the list when a component's CI contract changes.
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
        ".github/workflows/ci.yml: australian-tax-calculators / check (ubuntu-latest)",
        ".github/workflows/ci.yml: australian-tax-calculators / check (windows-latest)",
        ".github/workflows/ci.yml: australian-tax-calculators / check (macos-latest)",
        ".github/workflows/ci.yml: australian-tax-calculators / dependency-audit",
        ".github/workflows/boundaries.yml: boundaries",
        ".github/workflows/codeql.yml: Analyze Rust",
        ".github/workflows/codeql.yml: codeql-gates"
    ],
    "release-lodgment-calendar.yml": [
        ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
        ".github/workflows/ci.yml: lodgment-calendar / build",
        ".github/workflows/ci.yml: lodgment-calendar / dependency-audit",
        ".github/workflows/ci.yml: lodgment-calendar / lint",
        ".github/workflows/ci.yml: lodgment-calendar / test (3.14)",
        ".github/workflows/boundaries.yml: boundaries",
        ".github/workflows/codeql.yml: Analyze Python",
        ".github/workflows/codeql.yml: codeql-gates"
    ],
    "release-solomons-sword.yml": [
        ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
        ".github/workflows/ci.yml: solomons-sword / check (ubuntu-latest)",
        ".github/workflows/ci.yml: solomons-sword / check (windows-latest)",
        ".github/workflows/ci.yml: solomons-sword / check (macos-latest)",
        ".github/workflows/ci.yml: solomons-sword / dependency-audit",
        ".github/workflows/boundaries.yml: boundaries",
        ".github/workflows/codeql.yml: Analyze Rust",
        ".github/workflows/codeql.yml: codeql-gates"
    ],
    "release-the-exchequer-tally.yml": [
        ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
        ".github/workflows/ci.yml: the-exchequer-tally / check (ubuntu-latest)",
        ".github/workflows/ci.yml: the-exchequer-tally / check (windows-latest)",
        ".github/workflows/ci.yml: the-exchequer-tally / check (macos-latest)",
        ".github/workflows/ci.yml: the-exchequer-tally / dependency-audit",
        ".github/workflows/boundaries.yml: boundaries",
        ".github/workflows/codeql.yml: Analyze Rust",
        ".github/workflows/codeql.yml: codeql-gates"
    ],
}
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


class ReleaseChecksTests(unittest.TestCase):
    def test_every_release_caller_requires_its_component_checks(self) -> None:
        workflows = ROOT / ".github" / "workflows"
        callers = sorted(
            path.name for path in workflows.glob("release*") if path.suffix in {".yml", ".yaml"}
        )
        self.assertEqual(callers, sorted([*REQUIRED, CONNECTOR]))
        # The pin is the callers' to set; a re-pin edits the callers and nothing here.
        pins: set[str] = set()
        for filename, expected in REQUIRED.items():
            with self.subTest(workflow=filename):
                text = (workflows / filename).read_text(encoding="utf-8")
                job = text.split("\n  release:\n", 1)[1].split("\n  pypi:", 1)[0]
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

    def test_the_calculators_pypi_job_publishes_only_verified_tagged_assets(self) -> None:
        # The pypi job publishes from a tag only, through trusted publishing, and
        # wraps only assets whose attestations and sums it has verified first.
        text = (
            ROOT / ".github" / "workflows" / "release-australian-tax-calculators.yml"
        ).read_text(encoding="utf-8")
        self.assertNotIn("secrets.", text)
        self.assertNotIn("continue-on-error", text)
        # A comment or a blank line never holds a safeguard, so neither can hide one.
        code = "\n".join(
            line for line in text.splitlines() if line.strip() and not line.lstrip().startswith("#")
        )
        self.assertIn(
            '\non:\n  push:\n    tags: ["australian-tax-calculators/v*"]\n'
            "permissions:\n  contents: read\nconcurrency:\n",
            code,
        )
        jobs = re.findall(r"(?m)^  ([\w-]+):$", code.split("\njobs:\n", 1)[1])
        self.assertEqual(jobs, ["release", "pypi"])
        uses = re.findall(r"(?m)^\s*(?:-\s+)?uses\s*:\s*(\S+)", code)
        self.assertEqual(len(uses), 3)
        for action in uses:
            self.assertRegex(action, r"@[0-9a-f]{40}$")
        job = code.split("\n  pypi:\n", 1)[1]
        self.assertIn("\n    needs: release\n", job)
        self.assertIsNone(re.search(r"(?m)^    if\s*:", job), "the pypi job runs only on success")
        self.assertIn("\n      name: pypi-australian-tax-calculators\n", job)
        block = job.split("\n    permissions:\n", 1)[1].split("\n    steps:\n", 1)[0]
        permissions = dict(
            line.split("#", 1)[0].strip().split(": ", 1) for line in block.splitlines()
        )
        self.assertEqual(
            permissions, {"attestations": "read", "contents": "read", "id-token": "write"}
        )
        # The publish step is its pinned action alone: no inputs, so no password.
        self.assertRegex(
            job,
            r"\n      - name: Publish to PyPI via trusted publishing\n"
            r"        uses: pypa/gh-action-pypi-publish@[0-9a-f]{40} # v\S+\n      - ",
        )
        wrap = job.split("- name: Wrap the attested release executables in wheels\n", 1)[1]
        wrap = wrap.split("\n      - ", 1)[0].split("run: |\n", 1)[1]
        for pin in (
            "--signer-workflow ryanduguid/release-policy/.github/workflows/release-binary.yml",
            '--source-digest "$GITHUB_SHA"',
            '--signer-digest "$policy"',
        ):
            self.assertIn(pin, wrap)
        lines = [line.strip() for line in wrap.splitlines()]
        self.assertEqual(lines[0], "set -euo pipefail")
        # Whole lines, in order: a verification cannot lose its pins or turn non-fatal.
        order = [
            'gh attestation verify SHA256SUMS "${pins[@]}"',
            "sha256sum --check --ignore-missing --strict SHA256SUMS",
            'gh attestation verify "$archive" "${pins[@]}"',
            'python3 -I "$GITHUB_WORKSPACE/.github/ci/calculators_wheel.py" "$archive" '
            '"$GITHUB_WORKSPACE/dist"',
        ]
        for line in order:
            self.assertIn(line, lines)
        positions = [lines.index(line) for line in order]
        self.assertEqual(positions, sorted(positions))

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
