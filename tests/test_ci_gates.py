# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Hold the merge gates' wiring: each gate runs the pinned released
`release-policy check-gates` on its own workflow and needs every job. The
command's own behaviour is tested in ryanduguid/release-policy.
"""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / ".github/workflows"
# Each aggregate that branch protection requires or can require, or that a
# required one needs.
GATES = {
    "aus-accounting-connector.yml": "aus-accounting-connector-gates",
    "boundaries.yml": "boundaries-gates",
    "calculators-npm.yml": "calculators-npm-gates",
    "ci.yml": "tests-gates",
    "ci-lodgeit-adapter.yml": "lodgeit-gates",
    "ci-package.yml": "gates",
    "codeql.yml": "codeql-gates",
    "devcontainer.yml": "devcontainer-gates",
    "glama-badges.yml": "glama-badges-gates",
    "joined-fixtures.yml": "public-fixtures-gates",
    "readme-quick-start.yml": "readme-quick-start-gates",
}
PIN_PATTERNS = {
    "version": r"^\s*POLICY_VERSION: (.+)$",
    "sha256": r"^\s*POLICY_SHA256: (.+)$",
    "archive": r"^\s*archive=(\"\$RUNNER_TEMP/release-policy-.+)$",
    "url": r"^\s*\"(https://github\.com/ryanduguid/release-policy/releases/download/.+)\"\s*\\?$",
}


def job_ids(text: str) -> set[str]:
    """The job ids of a workflow: two-space keys in its jobs block, comments aside."""
    jobs = text.split("\njobs:\n", 1)[1]
    ids: set[str] = set()
    for line in jobs.splitlines():
        if line[:1] not in ("", " ", "#"):
            break  # the next top-level key ends the jobs block
        if line.startswith("  ") and line[2:3] not in ("", " ", "#"):
            ids.add(line[2:].split(":", 1)[0])
    return ids


def gate_job(workflow: str, gate: str) -> str:
    return (WORKFLOWS / workflow).read_text(encoding="utf-8").split(f"\n  {gate}:\n", 1)[1]


def job_block(text: str, name: str) -> str:
    match = re.search(rf"(?ms)^  {re.escape(name)}:\n(.*?)(?=^  [\w-]+:|\Z)", text)
    if match is None:
        raise AssertionError(name)
    # A trailing "# NOSONAR: reason" is a YAML comment, not part of the command.
    return re.sub(r"[ \t]+# NOSONAR[^\n]*", "", match.group(1))


def app_ci_selections() -> tuple[dict[str, set[str]], list[str]]:
    """ci-tools app-ci's selections and their jobs, and its path-selected workflows."""
    source = (ROOT / "tools/ci-tools/src/app_ci/mod.rs").read_text(encoding="utf-8")
    names = {"MCP": "aus-accounting-mcp", "CRATES": "crates"}
    block = source.split("pub const SELECTED_JOBS", 1)[1].split("];", 1)[0]
    jobs = {
        names.get(name, name.strip('"')): set(re.findall(r'"([\w-]+)"', listed))
        for name, listed in re.findall(r'\(\s*(MCP|CRATES|"[\w-]+"),\s*&\[([^\]]*)\]', block)
    }
    paths = source.split("pub const PATH_JOBS", 1)[1].split("];", 1)[0]
    return jobs, re.findall(r'"([\w-]+)"', paths.split("= [", 1)[1])


class GateWiringTests(unittest.TestCase):
    def test_application_python_matrix_keeps_coverage_and_limits_macos_runs(self) -> None:
        workflow = (WORKFLOWS / "ci.yml").read_text(encoding="utf-8")
        selection = job_block(workflow, "changes")
        test = job_block(workflow, "test")
        self.assertIn("python-matrix: ${{ steps.python-matrix.outputs.matrix }}", selection)
        self.assertIn('run: tools/ci-tools/target/debug/ci-tools app-ci mcp-python-matrix >> "$GITHUB_OUTPUT"', selection)
        self.assertIn("matrix: ${{ fromJSON(needs.changes.outputs.python-matrix) }}", test)
        self.assertIn("CI_APP_SELECTED: ${{ steps.select.outputs.run }}", selection)
        self.assertIn("matrix.python == '3.14' && '--cov-report=xml:coverage-codecov.xml'", test)
        upload = test.split("      - name: keep the coverage report", 1)[1]
        self.assertIn("if: matrix.os == 'ubuntu-latest' && matrix.python == '3.14'", upload)

        # tools/ci-tools/tests/app_ci.rs checks the rows the command writes.

    def test_unrelated_pull_request_keeps_both_python_coverage_uploads(self) -> None:
        package = (WORKFLOWS / "ci-package.yml").read_text(encoding="utf-8")
        test = job_block(package, "test")
        self.assertNotIn("    if:", test.split("    steps:", 1)[0])
        self.assertIn("needs.test.result != 'success'", job_block(package, "gates"))
        for name in ("ci.yml", "ci-package.yml"):
            workflow = (WORKFLOWS / name).read_text(encoding="utf-8")
            upload = job_block(workflow, "codecov")
            self.assertIn("needs: test", upload)
            self.assertIn("github.event_name == 'pull_request'", upload)
            self.assertIn("fail_ci_if_error: true", upload)

    def test_engine_diff_uses_nul_paths_and_root_retains_its_component_suites(self) -> None:
        package = (WORKFLOWS / "ci-package.yml").read_text(encoding="utf-8")
        self.assertIn('git diff --name-only --no-renames -z "$BASE" "$HEAD" --', package)
        self.assertEqual(package.count('"${ON_MAIN[@]}"'), 2)
        root = job_block((WORKFLOWS / "boundaries.yml").read_text(encoding="utf-8"), "root-checks")
        self.assertIn("run: uv run --locked --group dev pytest\n", root)
        self.assertNotIn("--ignore", root)

    def test_each_ci_tools_build_installs_the_pinned_toolchain_first(self) -> None:
        # Left to rustup's implicit install, a runner that stopped installing
        # implicitly would fail every selection and gate at once.
        build = "      - name: Build ci-tools\n"
        install = (
            "      - name: Install the pinned toolchain\n"
            "        working-directory: tools/ci-tools\n"
            "        run: rustup toolchain install\n" + build
        )
        builds = 0
        for path in sorted(WORKFLOWS.glob("*.yml")):
            text = path.read_text(encoding="utf-8")
            with self.subTest(workflow=path.name):
                self.assertEqual(text.count(install), text.count(build))
            builds += text.count(build)
        self.assertEqual(builds, 16)

    def test_application_selection_wiring_preserves_required_guards(self) -> None:
        selected_jobs, path_jobs = app_ci_selections()
        self.assertEqual(len(path_jobs), 5)
        for workflow, app in (("ci.yml", "aus-accounting-mcp"),
                              ("ci-lodgeit-adapter.yml", "lodgeit-calculator-adapter"),
                              *((f"{name}.yml", name) for name in path_jobs)):
            text = (WORKFLOWS / workflow).read_text(encoding="utf-8")
            changes = job_block(text, "changes")
            self.assertIn("fetch-depth: 2", changes)
            self.assertIn("persist-credentials: false", changes)
            self.assertIn("run: cargo build --locked --quiet", changes)
            self.assertIn(f'run: tools/ci-tools/target/debug/ci-tools app-ci select {app} >> "$GITHUB_OUTPUT"', changes)
            self.assertIn("run: ${{ steps.select.outputs.run }}", changes)
            for name in selected_jobs[app]:
                job = job_block(text, name)
                self.assertIn("needs: changes\n", job)
                condition = "if: needs.changes.result == 'success'"
                if (app, name) != ("aus-accounting-mcp", "test"):
                    condition += " && needs.changes.outputs.run == 'true'"
                self.assertIn(condition + "\n", job)
                # A job-level continue-on-error would hide a failure from the gate. The
                # tool install steps use a step-level one, with a retry step after it.
                self.assertNotIn("\n    continue-on-error", job)
            gate = gate_job(workflow, GATES[workflow])
            selections = f"{app} crates" if workflow == "ci.yml" else app
            self.assertIn("run: cargo build --locked --quiet", gate)
            self.assertIn(f"run: tools/ci-tools/target/debug/ci-tools app-ci gate {selections}\n", gate)
            self.assertIn(f"check-gates .github/workflows/{workflow} {GATES[workflow]} --no-results", gate)
            if workflow == "ci.yml":
                packages = job_block(text, "packages")
                self.assertNotIn("needs: changes", packages)
                crates = job_block(text, "crates")
                self.assertIn("fetch-depth: 2", crates)
                self.assertIn('run: tools/ci-tools/target/debug/ci-tools app-ci select crates >> "$GITHUB_OUTPUT"', crates)
                self.assertIn("run: ${{ steps.select.outputs.run }}", crates)
                self.assertIn("parity-run: ${{ steps.select.outputs.parity-run }}", crates)
                self.assertIn("parity-engines: ${{ steps.select.outputs.parity-engines }}", crates)
                rust = job_block(text, "rust")
                self.assertIn("if: needs.crates.result == 'success' && needs.crates.outputs.run == 'true'", rust)
                parity = job_block(text, "umbrella-parity")
                self.assertIn("needs: [crates, rust]", parity)
                self.assertIn(
                    "if: needs.crates.result == 'success' && needs.rust.result == 'success'"
                    " && needs.crates.outputs.parity-run == 'true'",
                    parity,
                )
                self.assertIn("AU_ACCOUNTING_PARITY_ENGINES: ${{ needs.crates.outputs.parity-engines }}", parity)
        owner = (WORKFLOWS / "boundaries.yml").read_text(encoding="utf-8")
        self.assertIn("run: uv run --locked --group dev pytest", owner)
        self.assertIn("needs: [boundaries, root-checks, fixture-screen, ci-tools]", owner)
        self.assertIn("run: cargo llvm-cov --locked --fail-under-lines 100", job_block(owner, "ci-tools"))
        self.assertIn("run: cargo test --locked --release", job_block(owner, "fixture-screen"))

    def test_every_gate_runs_the_check_on_its_own_workflow_and_needs_every_job(self) -> None:
        for workflow, gate in GATES.items():
            with self.subTest(workflow=workflow):
                job = gate_job(workflow, gate)
                self.assertIn("if: always()", job)
                self.assertIn("fetch-depth: 2", job)
                call = re.search(r'(?m)^          "\$RUNNER_TEMP/release-policy" check-gates (\S+) (\S+)(.*)$', job)
                assert call is not None, workflow
                self.assertEqual(call.group(1, 2), (f".github/workflows/{workflow}", gate))
                needs = re.search(r"(?m)^    needs: \[(.*)\]$", job)
                assert needs is not None, workflow
                listed = {name.strip() for name in needs.group(1).split(",")}
                text = (WORKFLOWS / workflow).read_text(encoding="utf-8")
                # check-gates exempts every argument after --exempt.
                exempt = set(call.group(3).partition("--exempt")[2].split())
                self.assertEqual(job_ids(text) - {gate} - exempt, listed)


class PinTests(unittest.TestCase):
    """Every workflow copy of the binary's download, version and digest agrees."""

    def test_every_copy_of_the_pin_is_identical(self) -> None:
        found: dict[str, list[tuple[str, str]]] = {name: [] for name in PIN_PATTERNS}
        for workflow in sorted(WORKFLOWS.glob("*.yml")):
            text = workflow.read_text(encoding="utf-8")
            for name, pattern in PIN_PATTERNS.items():
                found[name] += [(workflow.name, value) for value in re.findall(pattern, text, re.MULTILINE)]
        self.assertEqual(len(found["sha256"]), len(GATES))
        for name, entries in found.items():
            self.assertEqual(len(entries), len(GATES), f"{name}: every copy needs one {name} literal")
            self.assertEqual(len({value for _, value in entries}), 1, f"{name} differs between copies: {entries}")


if __name__ == "__main__":
    unittest.main()
