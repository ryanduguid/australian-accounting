# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Exercise the merge gates: result rules, job lists and the removed-job tripwire."""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / ".github/workflows"
CHECK = ROOT / ".github/ci/check_gates.py"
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
SAMPLE = """name: ci
on: [push]
jobs:
  lint:
    runs-on: ubuntu-latest
  test:
    runs-on: ubuntu-latest
    steps:
      - run: |
          echo "  looks: like a key"
  ci-gates:
    needs: [lint, test]
"""
SAMPLE_PATH = ".github/workflows/ci.yml"
OK = {"lint": {"result": "success"}, "test": {"result": "success"}}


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


def git(cwd: Path, *args: str) -> bytes:
    executable = shutil.which("git")
    if executable is None:
        raise FileNotFoundError("Git is required for the repository fixtures")
    identity = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@example.invalid",
                "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.invalid"}
    # Fixed test arguments run the resolved Git executable without a shell.
    # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
    return subprocess.run(  # nosec B603
        [executable, *args], cwd=cwd, check=True, capture_output=True, env={**os.environ, **identity},
    ).stdout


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
            self.assertIn(f"check_gates.py .github/workflows/{workflow} {GATES[workflow]} --no-results", gate)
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
        sys.path.insert(0, str(CHECK.parent))
        try:
            import check_gates
        finally:
            sys.path.pop(0)
        for workflow, gate in GATES.items():
            with self.subTest(workflow=workflow):
                job = gate_job(workflow, gate)
                self.assertIn("if: always()", job)
                self.assertIn("fetch-depth: 2", job)
                call = re.search(r"(?m)^        run: python3 \.github/ci/check_gates\.py (\S+) (\S+)(.*)$", job)
                assert call is not None, workflow
                self.assertEqual(call.group(1, 2), (f".github/workflows/{workflow}", gate))
                needs = re.search(r"(?m)^    needs: \[(.*)\]$", job)
                assert needs is not None, workflow
                listed = {name.strip() for name in needs.group(1).split(",")}
                text = (WORKFLOWS / workflow).read_text(encoding="utf-8")
                # check_gates.py exempts every argument after --exempt.
                exempt = set(call.group(3).partition("--exempt")[2].split())
                self.assertEqual(check_gates.job_ids(text) - {gate} - exempt, listed)


class CheckGatesTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / ".github/workflows").mkdir(parents=True)
        git(self.root, "init", "-q", "-b", "main")

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def write(self, text: str) -> None:
        (self.root / SAMPLE_PATH).write_text(text, encoding="utf-8")

    def check(self, results: dict, *extra: str, event: str = "push", body: str = "") -> tuple[int, str]:
        env = {**os.environ, "RESULTS": json.dumps(results), "GITHUB_EVENT_NAME": event, "PR_BODY": body}
        done = subprocess.run([sys.executable, str(CHECK), SAMPLE_PATH, "ci-gates", *extra], cwd=self.root,
                              env=env, capture_output=True, text=True, check=False)
        return done.returncode, (done.stdout + done.stderr).strip()

    def test_results_and_completeness(self) -> None:
        self.write(SAMPLE)
        self.assertEqual(self.check(OK)[0], 0)
        for bad in ("failure", "cancelled", "skipped"):
            self.assertEqual(self.check({**OK, "test": {"result": bad}}), (1, "Jobs did not succeed: test"))
        self.assertEqual(self.check({**OK, "test": {"result": "skipped"}}, "--no-results")[0], 0)
        self.assertEqual(self.check({"lint": OK["lint"]}), (1, "Add these jobs to needs: test"))
        self.assertEqual(self.check({"lint": OK["lint"]}, "--exempt", "test")[0], 0)

    def test_every_job_key_spelling_is_seen_or_fails_closed(self) -> None:
        for spelling in ("extra:", "'extra':", '"extra":', "extra :", "'extra' :", "extra: # note"):
            with self.subTest(spelling=spelling):
                self.write(SAMPLE + f"  {spelling}\n    runs-on: ubuntu-latest\n")
                self.assertEqual(self.check(OK), (1, "Add these jobs to needs: extra"))
        for unreadable in ("? extra", '"ex\\x74ra":'):
            with self.subTest(unreadable=unreadable):
                self.write(SAMPLE + f"  {unreadable}\n    runs-on: ubuntu-latest\n")
                code, out = self.check(OK)
                self.assertEqual(code, 1)
                self.assertIn("Cannot read the job key", out)
        self.write(SAMPLE.replace("\n  ", "\n    "))
        self.assertIn("Cannot find ci-gates", self.check(OK)[1])
        self.write(SAMPLE + "# note\nenv:\n  FOO: bar\n")
        self.assertEqual(self.check(OK)[0], 0)

    def test_the_workflow_must_be_inside_github_workflows(self) -> None:
        self.write(SAMPLE)
        (self.root / "elsewhere.yml").write_text(SAMPLE, encoding="utf-8")
        for outside in ("elsewhere.yml", ".github/workflows/../../elsewhere.yml"):
            env = {**os.environ, "RESULTS": json.dumps(OK), "GITHUB_EVENT_NAME": "push", "PR_BODY": ""}
            done = subprocess.run([sys.executable, str(CHECK), outside, "ci-gates"], cwd=self.root,
                                  env=env, capture_output=True, text=True, check=False)
            self.assertEqual(done.returncode, 1, outside)
            self.assertIn("is not a file in .github/workflows", done.stderr)

    def test_a_removed_job_needs_a_comment_declaring_it_on_a_pull_request(self) -> None:
        without_test = SAMPLE.replace(
            "  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: |\n"
            '          echo "  looks: like a key"\n',
            "",
        ).replace("[lint, test]", "[lint]")
        lint_only = {"lint": OK["lint"]}
        # A declaration naming a job that still exists (lint) would waive a later removal.
        removed_message = f"These jobs were removed from {SAMPLE_PATH}: test"
        cases = (("", removed_message), ("# removed-jobs: test\n", ""), ("# removed-jobs: tests\n", removed_message),
                 ("# removed-jobs: lint, test\n", "declarations name jobs that still exist: lint"))
        for comment, message in cases:
            expected = 1 if message else 0
            with self.subTest(comment=comment):
                self.tearDown()
                self.setUp()
                self.write(SAMPLE)
                git(self.root, "add", "-A")
                git(self.root, "commit", "-q", "-m", "base")
                git(self.root, "checkout", "-q", "-b", "feature")
                self.write(comment + without_test)
                git(self.root, "commit", "-q", "-am", "drop test")
                git(self.root, "checkout", "-q", "main")
                git(self.root, "merge", "-q", "--no-ff", "--no-edit", "feature")
                code, out = self.check(lint_only, event="pull_request")
                self.assertEqual(code, expected, out)
                if message:
                    self.assertIn(message, out)
                # A push run never compares with a base, but a live-job declaration fails anywhere.
                live = "still exist" in message
                self.assertEqual(self.check(lint_only, event="push")[0], 1 if live else 0)

    def test_a_renamed_workflow_is_compared_with_the_base_workflow_holding_its_gate(self) -> None:
        self.write(SAMPLE)
        git(self.root, "add", "-A")
        git(self.root, "commit", "-q", "-m", "base")
        git(self.root, "checkout", "-q", "-b", "feature")
        (self.root / SAMPLE_PATH).unlink()
        renamed = ".github/workflows/build.yml"
        without_test = SAMPLE.replace("  test:\n    runs-on: ubuntu-latest\n", "  unit:\n    runs-on: ubuntu-latest\n")
        (self.root / renamed).write_text(without_test.replace("[lint, test]", "[lint, unit]"), encoding="utf-8")
        git(self.root, "add", "-A")
        git(self.root, "commit", "-q", "-m", "rename and drop test")
        git(self.root, "checkout", "-q", "main")
        git(self.root, "merge", "-q", "--no-ff", "--no-edit", "feature")
        env = {**os.environ, "RESULTS": json.dumps({"lint": OK["lint"], "unit": OK["test"]}),
               "GITHUB_EVENT_NAME": "pull_request"}
        done = subprocess.run([sys.executable, str(CHECK), renamed, "ci-gates"], cwd=self.root, env=env,
                              capture_output=True, text=True, check=False)
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertIn(f"These jobs were removed from {renamed}: test", done.stderr)

    def test_a_missing_merge_parent_fails_closed(self) -> None:
        self.write(SAMPLE)
        git(self.root, "add", "-A")
        git(self.root, "commit", "-q", "-m", "only")
        self.assertNotEqual(self.check(OK, event="pull_request")[0], 0)


if __name__ == "__main__":
    unittest.main()
