# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Exercise the merge gates: result rules, job lists and the removed-job tripwire."""

import copy
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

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


def ci_paths(workflow: str) -> str:
    """The CI_PATHS block a workflow's changes job passes to app_ci.py."""
    text = (WORKFLOWS / workflow).read_text(encoding="utf-8")
    match = re.search(r"(?m)^( +)CI_PATHS: \|\n((?:\1  .*\n)+)", text)
    assert match is not None, f"{workflow} declares no CI_PATHS block"
    return match.group(2)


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


def application_ci():
    sys.path.insert(0, str(CHECK.parent))
    try:
        import app_ci
    finally:
        sys.path.pop(0)
    return app_ci


class EngineSelectionTests(unittest.TestCase):
    def setUp(self) -> None:
        application_ci()
        from select_package import parse_changed_paths, should_run

        self.parse = parse_changed_paths
        self.should_run = should_run

    def test_nul_parser_preserves_names_and_rejects_the_whole_malformed_stream(self) -> None:
        names = ["packages/solomons-sword/café.py", "packages/solomons-sword/a\nb\t.py",
                 "packages/solomons-sword/ leading space .py", "packages/solomons-sword/-option.py"]
        self.assertEqual(self.parse("\0".join(names).encode() + b"\0"), names)
        malformed = [b"", b"unterminated", b"bad\xff\0", b"\0", b"a\0\0",
                     b"/absolute/file\0", b"../file\0", b"packages//file\0",
                     b"packages/./file\0", b"packages/solomons-sword/../file\0"]
        streams = malformed + [b"packages/solomons-sword/valid.py\0" + raw
                               for raw in malformed if raw]
        for stream in streams:
            with self.subTest(stream=stream):
                self.assertEqual(self.parse(stream), [])
                for package in application_ci().PACKAGES:
                    self.assertTrue(self.should_run(package, self.parse(stream)))


class EngineGitTests(unittest.TestCase):
    def setUp(self) -> None:
        application_ci()
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.selector = self.root / ".github/ci/select_package.py"
        self.selector.parent.mkdir(parents=True)
        shutil.copyfile(CHECK.parent / "select_package.py", self.selector)
        self.own = "packages/solomons-sword/module.py"
        self.other = "packages/the-wip-tally/module.py"
        for name in (self.own, self.other):
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("synthetic\n", encoding="utf-8")
        (self.root / "packages/solomons-sword/pyproject.toml").write_text(
            '[project]\nname = "solomons-sword"\nversion = "1.2.3"\n', encoding="utf-8",
        )
        git(self.root, "init", "-q")
        git(self.root, "add", "-A")
        git(self.root, "commit", "-q", "-m", "base")

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def select(self, raw: bytes, package: str = "solomons-sword", *args: str) -> str:
        # Fixed fixture arguments run the current interpreter and copied selector without a shell.
        # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
        done = subprocess.run(  # nosec B603
            [sys.executable, str(self.selector), package, *args], cwd=self.root,
            input=raw, capture_output=True, check=False,
        )
        self.assertEqual(done.returncode, 0, done.stderr.decode())
        return done.stdout.decode().strip()

    def diff(self) -> bytes:
        git(self.root, "add", "-A")
        return git(self.root, "-c", "core.quotePath=true", "diff", "--name-only",
                   "--no-renames", "-z", "HEAD", "--")

    def test_unicode_and_ascii_paths_select_only_the_owner(self) -> None:
        for name in ("plain.py", "café.py", " leading space .py", "-option.py"):
            path = self.root / "packages/solomons-sword" / name
            path.write_text("synthetic\n", encoding="utf-8")
            raw = self.diff()
            with self.subTest(name=name):
                self.assertEqual(self.select(raw), "run=true")
                self.assertEqual(self.select(raw, "the-wip-tally"), "run=false")
                from select_package import parse_changed_paths

                self.assertEqual(parse_changed_paths(raw), [f"packages/solomons-sword/{name}"])
            path.unlink()

    def test_cli_refuses_a_package_name_that_is_not_a_directory_name(self) -> None:
        for name in ("--output=x", "-h", "../solomons-sword", "Solomons-Sword", "solomons-sword/"):
            with self.subTest(name=name):
                # Fixed fixture arguments run the current interpreter and copied selector without a shell.
                # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
                done = subprocess.run(  # nosec B603
                    [sys.executable, str(self.selector), name, "--on-main"], cwd=self.root,
                    input=b"", capture_output=True, check=False,
                )
                self.assertEqual(done.returncode, 2, done.stdout.decode())
                self.assertIn(b"usage:", done.stderr)

    def test_cli_selects_an_owner_after_an_unrelated_nul_record(self) -> None:
        raw = b"apps/lodgeit-calculator-adapter/notes.md\0" + self.own.encode() + b"\0"
        self.assertEqual(self.select(raw), "run=true")
        self.assertEqual(self.select(raw, "the-wip-tally"), "run=false")

    @unittest.skipIf(os.name == "nt", "Windows cannot create tab or newline filenames")
    def test_real_git_tab_and_newline_names_are_preserved(self) -> None:
        names = ["packages/solomons-sword/tab\tfile.py", "packages/solomons-sword/line\nfile.py"]
        for name in names:
            (self.root / name).write_text("synthetic\n", encoding="utf-8")
        raw = self.diff()
        from select_package import parse_changed_paths

        self.assertCountEqual(parse_changed_paths(raw), names)
        self.assertEqual(self.select(raw), "run=true")
        self.assertEqual(self.select(raw, "the-wip-tally"), "run=false")

    def test_real_cross_engine_move_selects_both_owners(self) -> None:
        moved = "packages/the-wip-tally/moved.py"
        (self.root / self.own).rename(self.root / moved)
        raw = self.diff()
        from select_package import parse_changed_paths

        self.assertCountEqual(parse_changed_paths(raw), [self.own, moved])
        self.assertEqual(self.select(raw), "run=true")
        self.assertEqual(self.select(raw, "the-wip-tally"), "run=true")

    def test_main_release_pending_and_malformed_input(self) -> None:
        raw = self.other.encode() + b"\0"
        self.assertEqual(self.select(raw), "run=false")
        self.assertEqual(self.select(raw, "solomons-sword", "--on-main"), "run=true")
        git(self.root, "-c", "tag.gpgSign=false", "tag", "solomons-sword/v1.2.3")
        self.assertEqual(self.select(raw, "solomons-sword", "--on-main"), "run=false")
        for malformed in (b"", b"unterminated", b"bad\xff\0", b"valid\0\0"):
            with self.subTest(malformed=malformed):
                self.assertEqual(self.select(malformed), "run=true")
                self.assertEqual(self.select(malformed, "solomons-sword", "--on-main"), "run=true")


class ApplicationSelectionTests(unittest.TestCase):
    def setUp(self) -> None:
        self.ci = application_ci()

    def test_dependencies_match_runtime_and_test_extras(self) -> None:
        packages = {
            tomllib.loads(path.read_text(encoding="utf-8"))["project"]["name"]
            for path in ROOT.glob("packages/*/pyproject.toml")
        }
        rust_packages = {path.parent.name for path in ROOT.glob("packages/*/Cargo.toml")}
        self.assertTrue(self.ci.PACKAGES <= packages | rust_packages)
        for app, expected in self.ci.DEPENDENCIES.items():
            cargo = ROOT / "apps" / app / "Cargo.toml"
            if cargo.is_file():
                links = {name for name, dep in tomllib.loads(cargo.read_text())["dependencies"].items()
                         if isinstance(dep, dict) and "path" in dep}
                self.assertEqual(links & rust_packages, expected, app)
                continue
            project = tomllib.loads((ROOT / "apps" / app / "pyproject.toml").read_text())["project"]
            declared = project.get("dependencies", []) + [
                requirement for extra in project.get("optional-dependencies", {}).values()
                for requirement in extra
            ]
            names = {re.sub(r"[-_.]+", "-", re.split(r"[\s<>=!~\[;@]", dep)[0]).lower()
                     for dep in declared}
            # A crate's executable is no Python requirement; CI builds it for the tests.
            executables = expected & rust_packages
            self.assertEqual(names & packages, expected - executables, app)
            workflow = (ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
            for crate in executables:
                self.assertIn(f"working-directory: packages/{crate}\n        run: |\n"
                              "          cargo build --locked\n", workflow)

    def test_only_known_unrelated_components_can_skip(self) -> None:
        from select_package import SHARED_PATHS

        for app, dependencies in self.ci.DEPENDENCIES.items():
            own = f"apps/{app}/docs/REFERENCE.md"
            relevant = [own, "tests/test_components.py", ".github/workflows/ci.yml", *SHARED_PATHS]
            relevant += [f"packages/{name}/module.py" for name in dependencies]
            unrelated = [f"packages/{name}/docs/notes.md" for name in self.ci.PACKAGES - dependencies]
            unrelated += [f"apps/{name}/docs/notes.md" for name in self.ci.DEPENDENCIES if name != app]
            self.assertFalse(self.ci.should_run(app, unrelated))
            for path in relevant + ["new.py", "docs/new.md", "apps/new/module.py",
                                    "packages/new/module.py", "/absolute/file", "../notes", "",
                                    "packages/solomons-sword/../module.py", "packages//file"]:
                with self.subTest(app=app, path=path):
                    self.assertTrue(self.ci.should_run(app, [*unrelated, path]))
            self.assertTrue(self.ci.should_run(app, []))

    def test_crates_skip_only_for_known_paths_they_do_not_read(self) -> None:
        from select_package import SHARED_PATHS

        matrix = [f"{crate['root']}/{crate['package']}" for crate in self.ci.crates(ci_yml=True)]
        # The native candidates are crates in this matrix, so a change under either
        # directory selects them. The adapter has its own workflow and is not in it.
        unrelated = ["apps/lodgeit-calculator-adapter/src/main.rs",
                     "tests/test_components.py", "tools/fixture-screen/src/main.rs"]
        self.assertFalse(self.ci.crates_should_run(unrelated))
        for path in [*(f"{directory}/README.md" for directory in matrix), ".github/ci/rust_crates.py",
                     *SHARED_PATHS, "Cargo.toml", ".cargo/config.toml", "docs/new.md", "", "../notes",
                     "tests/../packages/gst-review/src/lib.rs"]:
            with self.subTest(path=path):
                self.assertTrue(self.ci.crates_should_run([*unrelated, path]))
        self.assertTrue(self.ci.crates_should_run([]))

    def test_crates_link_only_each_other_by_path(self) -> None:
        # Per-crate selection walks local path dependencies across this set, so a path
        # dependency outside them would change a crate without selecting it.
        matrix = [ROOT / crate["root"] / crate["package"] for crate in self.ci.crates(ci_yml=True)]
        for directory in matrix:
            metadata = json.loads(subprocess.run(
                ["cargo", "metadata", "--no-deps", "--offline", "--format-version", "1"],
                cwd=directory, check=True, capture_output=True, text=True,
            ).stdout)
            for package in metadata["packages"]:
                for dependency in package["dependencies"]:
                    if "path" in dependency:
                        path = Path(dependency["path"]).resolve()
                        with self.subTest(crate=package["name"], dependency=dependency["name"]):
                            self.assertTrue(any(path.is_relative_to(d.resolve()) for d in matrix), path)

    def test_per_crate_selection_resolves_transitive_dependents_and_parity(self) -> None:
        from select_package import SHARED_PATHS

        all_names = [crate["package"] for crate in self.ci.crates(ci_yml=True)]
        linked_engines = self.ci.linked()

        def packages(selection) -> list[str]:
            return [crate["package"] for crate in selection.crates]

        # Single engine linked by both au-accounting and aus-accounting-mcp.
        tax = self.ci.select_crates(["packages/australian-tax-calculators/src/lib.rs"])
        self.assertTrue(tax.run)
        self.assertEqual(packages(tax), ["au-accounting", "aus-accounting-mcp", "australian-tax-calculators"])
        self.assertTrue(tax.parity_run)
        self.assertEqual(tax.parity_engines, ["australian-tax-calculators"])
        self.assertFalse(tax.all_parity)

        # Single engine linked only by au-accounting (not aus-accounting-mcp).
        solomons = self.ci.select_crates(["packages/solomons-sword/src/lib.rs"])
        self.assertEqual(packages(solomons), ["au-accounting", "solomons-sword"])
        self.assertTrue(solomons.parity_run)
        self.assertEqual(solomons.parity_engines, ["solomons-sword"])
        self.assertFalse(solomons.all_parity)

        # Multiple engines combine their parity set cleanly.
        pair = self.ci.select_crates([
            "packages/div7a-loan-review/src/lib.rs",
            "packages/payday-super-checker/src/lib.rs",
        ])
        self.assertEqual(
            packages(pair),
            ["au-accounting", "aus-accounting-mcp", "div7a-loan-review", "payday-super-checker"],
        )
        self.assertTrue(pair.parity_run)
        self.assertEqual(pair.parity_engines, ["div7a-loan-review", "payday-super-checker"])
        self.assertFalse(pair.all_parity)

        # MCP-only change runs only aus-accounting-mcp and skips umbrella-parity.
        mcp = self.ci.select_crates(["apps/aus-accounting-mcp/tests/native_candidate.rs"])
        self.assertTrue(mcp.run)
        self.assertEqual(packages(mcp), ["aus-accounting-mcp"])
        self.assertFalse(mcp.parity_run)
        self.assertEqual(mcp.parity_engines, [])

        # lodgment-calendar feeds aus-accounting-mcp, not au-accounting.
        cal = self.ci.select_crates(["packages/lodgment-calendar/src/lib.rs"])
        self.assertEqual(packages(cal), ["aus-accounting-mcp", "lodgment-calendar"])
        self.assertFalse(cal.parity_run)

        # Standalone rates dataset runs only itself.
        rates = self.ci.select_crates(["packages/au-tax-rates-data/src/main.rs"])
        self.assertEqual(packages(rates), ["au-tax-rates-data"])
        self.assertFalse(rates.parity_run)

        # Direct change to au-accounting rebuilds all linked engines for full parity.
        umbrella = self.ci.select_crates(["apps/au-accounting/src/main.rs"])
        self.assertEqual(packages(umbrella), ["au-accounting", *linked_engines])
        self.assertTrue(umbrella.parity_run)
        self.assertEqual(umbrella.parity_engines, linked_engines)
        self.assertTrue(umbrella.all_parity)

        # Known unrelated paths skip both rust and umbrella-parity.
        unrelated = self.ci.select_crates([
            "apps/lodgeit-calculator-adapter/src/dial.rs",
            "tests/test_components.py",
            "tools/fixture-screen/src/main.rs",
        ])
        self.assertFalse(unrelated.run)
        self.assertFalse(unrelated.parity_run)
        self.assertEqual(unrelated.crates, [])

        # Shared, workflow, root, unknown, invalid or empty paths fail closed to all crates.
        for paths in (
            [],
            [".github/workflows/ci.yml"],
            [".github/ci/app_ci.py"],
            [next(iter(SHARED_PATHS))],
            ["Cargo.toml"],
            ["Cargo.lock"],
            ["deny.toml"],
            ["docs/new.md"],
            ["packages/solomons-sword/../gst-review/src/lib.rs"],
            [""],
        ):
            with self.subTest(paths=paths):
                full = self.ci.select_crates(paths)
                self.assertTrue(full.run)
                self.assertTrue(full.parity_run)
                self.assertTrue(full.all_parity)
                self.assertEqual(packages(full), all_names)
                self.assertEqual(full.parity_engines, linked_engines)

    def test_per_crate_selection_handles_multi_hop_and_escaping_path_deps(self) -> None:
        def write_crate(root: Path, rel: str, name: str, deps: str = "") -> None:
            directory = root / rel
            (directory / "src").mkdir(parents=True, exist_ok=True)
            (directory / "src/main.rs").write_text("fn main() {}\n", encoding="utf-8")
            (directory / "Cargo.toml").write_text(
                f'[package]\nname = "{name}"\nversion = "0.1.0"\n[dependencies]\n{deps}',
                encoding="utf-8",
            )

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_crate(root, "packages/leaf", "leaf")
            write_crate(root, "packages/mid", "mid", 'leaf = { path = "../leaf" }\n')
            write_crate(root, "packages/unrelated", "unrelated")
            write_crate(root, "apps/au-accounting", "au-accounting", 'mid = { path = "../../packages/mid" }\n')

            selected = self.ci.select_crates(["packages/leaf/src/main.rs"], root=root)
            self.assertEqual([c["package"] for c in selected.crates], ["au-accounting", "leaf", "mid"])
            self.assertTrue(selected.parity_run)
            self.assertEqual(selected.parity_engines, ["mid"])
            self.assertTrue(selected.all_parity)

            # A path dependency escaping the ci.yml crate set fails closed to all crates.
            write_crate(root, "tools/shared", "shared")
            write_crate(root, "packages/mid", "mid", 'leaf = { path = "../leaf" }\nshared = { path = "../../tools/shared" }\n')
            self.assertIsNone(self.ci.crate_dependencies(root=root, ci_yml=True))
            fallback = self.ci.select_crates(["packages/leaf/src/main.rs"], root=root)
            self.assertEqual(
                [c["package"] for c in fallback.crates],
                ["au-accounting", "leaf", "mid", "unrelated"],
            )
            self.assertTrue(fallback.all_parity)

    def test_select_crates_cli_outputs_scoped_matrix_and_full_matrix_off_pr(self) -> None:
        def write_crate(root: Path, rel: str, name: str, deps: str = "") -> None:
            directory = root / rel
            (directory / "src").mkdir(parents=True, exist_ok=True)
            (directory / "src/main.rs").write_text("fn main() {}\n", encoding="utf-8")
            (directory / "Cargo.toml").write_text(
                f'[package]\nname = "{name}"\nversion = "0.1.0"\n[dependencies]\n{deps}',
                encoding="utf-8",
            )

        def parse_outputs(text: str) -> dict[str, str]:
            return dict(line.split("=", 1) for line in text.strip().splitlines())

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_crate(root, "packages/eng-a", "eng-a")
            write_crate(root, "packages/eng-b", "eng-b")
            write_crate(root, "apps/mcp", "mcp", 'eng-a = { path = "../../packages/eng-a" }\n')
            write_crate(
                root,
                "apps/au-accounting",
                "au-accounting",
                'eng-a = { path = "../../packages/eng-a" }\neng-b = { path = "../../packages/eng-b" }\n',
            )
            (root / "tests").mkdir()
            (root / "tests/test_root.py").write_text("# ok\n", encoding="utf-8")
            git(root, "init", "-q", "-b", "main")
            git(root, "add", "-A")
            git(root, "commit", "-q", "-m", "base")

            def run_merge(rel: str, content: str, event: str) -> dict[str, str]:
                git(root, "checkout", "-q", "-B", "feature", "main")
                (root / rel).write_text(content, encoding="utf-8")
                git(root, "add", "-A")
                git(root, "commit", "-q", "-m", f"change {rel}")
                git(root, "checkout", "-q", "main")
                git(root, "merge", "-q", "--no-ff", "--no-edit", "feature")
                # The current interpreter runs the repository selector with fixed arguments and no shell.
                # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
                done = subprocess.run(  # nosec B603
                    [sys.executable, str(CHECK.parent / "app_ci.py"), "select", "crates"],
                    cwd=root,
                    env={**os.environ, "GITHUB_EVENT_NAME": event},
                    capture_output=True,
                    text=True,
                    check=True,
                )
                git(root, "reset", "--hard", "-q", "HEAD^1")
                return parse_outputs(done.stdout)

            pr_eng = run_merge("packages/eng-a/src/main.rs", "fn main() { /* a */ }\n", "pull_request")
            self.assertEqual(pr_eng["run"], "true")
            self.assertEqual(pr_eng["parity-run"], "true")
            self.assertEqual(
                [c["package"] for c in json.loads(pr_eng["ci-matrix"])["include"]],
                ["au-accounting", "mcp", "eng-a"],
            )
            self.assertEqual(pr_eng["parity"], "{eng-a,au-accounting}")
            self.assertEqual(pr_eng["parity-count"], "2")
            self.assertEqual(pr_eng["parity-engines"], "eng-a")

            pr_mcp = run_merge("apps/mcp/src/main.rs", "fn main() { /* mcp */ }\n", "pull_request")
            self.assertEqual(pr_mcp["run"], "true")
            self.assertEqual(pr_mcp["parity-run"], "false")
            self.assertEqual([c["package"] for c in json.loads(pr_mcp["ci-matrix"])["include"]], ["mcp"])
            self.assertEqual(pr_mcp["parity"], "")
            self.assertEqual(pr_mcp["parity-count"], "0")
            self.assertEqual(pr_mcp["parity-engines"], "")

            pr_unrelated = run_merge("tests/test_root.py", "# changed\n", "pull_request")
            self.assertEqual(pr_unrelated["run"], "false")
            self.assertEqual(pr_unrelated["parity-run"], "false")
            self.assertEqual(json.loads(pr_unrelated["ci-matrix"]), {"include": []})

            for event in ("push", "workflow_dispatch", "schedule"):
                non_pr = run_merge("tests/test_root.py", "# changed\n", event)
                with self.subTest(event=event):
                    self.assertEqual(non_pr["run"], "true")
                    self.assertEqual(non_pr["parity-run"], "true")
                    self.assertEqual(
                        [c["package"] for c in json.loads(non_pr["ci-matrix"])["include"]],
                        ["au-accounting", "mcp", "eng-a", "eng-b"],
                    )
                    self.assertEqual(non_pr["parity"], "{eng-a,eng-b,au-accounting}")
                    self.assertEqual(non_pr["parity-count"], "3")
                    self.assertEqual(non_pr["parity-engines"], "")

    def test_gated_workflows_select_their_former_trigger_paths(self) -> None:
        # These workflows dropped on.pull_request.paths for a changes job, so every pull
        # request reports their gate, and CI_PATHS must still select each path the
        # trigger filter selected.
        former = {
            "aus-accounting-connector": ("apps/aus-accounting-mcp/core/src/lib.rs",
                                         "apps/aus-accounting-mcp/conformance/cases.json",
                                         "packages/div7a-loan-review/src/api.rs",
                                         "tools/aus-accounting-connector/src/lib.rs",
                                         ".github/workflows/aus-accounting-connector.yml"),
            "calculators-npm": ("packages/australian-tax-calculators/src/api.rs",
                                "tools/payg-withholding-npm/bin.mjs",
                                ".github/workflows/calculators-npm.yml"),
            "devcontainer": (".devcontainer/devcontainer.json", ".github/workflows/devcontainer.yml",
                             "uv.lock"),
            "glama-badges": ("tools/glama-badge-server/src/main.rs",
                             "tools/glama-badge-worker/package.json",
                             ".github/workflows/glama-badges.yml"),
            "readme-quick-start": ("README.md", ".github/workflows/readme-quick-start.yml"),
        }
        self.assertEqual(former.keys(), self.ci.PATH_JOBS.keys())
        for name, paths in former.items():
            workflow = f"{name}.yml"
            with self.subTest(workflow=workflow):
                text = (WORKFLOWS / workflow).read_text(encoding="utf-8")
                self.assertRegex(text, r"(?m)^  pull_request:\n(?!    )")
                with patch.dict(os.environ, {"CI_PATHS": ci_paths(workflow)}):
                    patterns = self.ci.trigger_paths()
                for path in paths:
                    self.assertTrue(self.ci.path_selected([path], patterns), path)
                for path in ("docs/note.md", "apps/aus-accounting-mcp/README.md", "apps/uv.lock"):
                    self.assertFalse(self.ci.path_selected([path], patterns), path)
                self.assertTrue(self.ci.path_selected([], patterns))

    def test_nul_paths_survive_unusual_filenames_and_diff_failure_runs_all(self) -> None:
        names = ["packages/solomons-sword/a\nb\t-é.md", "apps/aus-accounting-mcp/-option.py"]
        header = b"tree t\nparent a\nparent b\n\nmessage"
        for output, expected in (("\0".join(names).encode() + b"\0", names),
                                 (b"bad\xff\0", []), (b"unterminated", []), (b"", [])):
            with self.subTest(output=output), patch.object(self.ci.subprocess, "run", side_effect=[
                SimpleNamespace(stdout=header),
                SimpleNamespace(stdout=output),
            ]):
                self.assertEqual(self.ci.changed_paths(ROOT), expected)
        with patch.object(self.ci.subprocess, "run", side_effect=[
            SimpleNamespace(stdout=header), subprocess.CalledProcessError(128, "git"),
        ]):
            self.assertTrue(self.ci.should_run("aus-accounting-mcp", self.ci.changed_paths(ROOT)))
        for header in (b"tree t\n\nroot", b"tree t\nparent a\n\nsingle",
                       b"tree t\nparent a\nparent b\nparent c\n\noctopus"):
            with patch.object(self.ci.subprocess, "run", return_value=SimpleNamespace(stdout=header)):
                self.assertEqual(self.ci.changed_paths(ROOT), [])


class ApplicationGitTests(unittest.TestCase):
    def setUp(self) -> None:
        self.ci = application_ci()
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.own = "apps/aus-accounting-mcp/module.py"
        self.other = "packages/solomons-sword/notes.md"
        for name in (self.own, self.other):
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("same content\n", encoding="utf-8")
        git(self.root, "init", "-q", "-b", "main")
        git(self.root, "add", "-A")
        git(self.root, "commit", "-q", "-m", "base")

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def merge(self) -> None:
        git(self.root, "add", "-A")
        git(self.root, "commit", "-q", "--allow-empty", "-m", "feature")
        git(self.root, "checkout", "-q", "main")
        git(self.root, "merge", "-q", "--no-ff", "--no-edit", "feature")

    def run_select(self, event: str, name: str, **env: str) -> subprocess.CompletedProcess[str]:
        clean = {key: value for key, value in os.environ.items() if key != "CI_PATHS"}
        # The current interpreter runs the repository selector with fixed arguments and no shell.
        # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
        return subprocess.run(  # nosec B603
            [sys.executable, str(CHECK.parent / "app_ci.py"), "select", name],
            cwd=self.root, env={**clean, "GITHUB_EVENT_NAME": event, **env},
            capture_output=True, text=True, check=False,
        )

    def select(self, event: str, name: str = "aus-accounting-mcp", **env: str) -> str:
        done = self.run_select(event, name, **env)
        self.assertEqual(done.returncode, 0, done.stderr)
        return done.stdout.strip()

    def test_irrelevant_merge_can_skip_but_other_events_and_feature_heads_run(self) -> None:
        git(self.root, "checkout", "-q", "-b", "feature")
        (self.root / self.own).write_text("earlier relevant commit\n")
        git(self.root, "commit", "-q", "-am", "relevant")
        (self.root / self.other).write_text("later unrelated commit\n")
        git(self.root, "commit", "-q", "-am", "unrelated")
        self.assertEqual(self.select("pull_request"), "run=true")
        # Restore the app so this merge differs from main only in the unrelated component.
        (self.root / self.own).write_text("same content\n")
        self.merge()
        self.assertEqual(self.select("pull_request"), "run=false")
        for event in ("push", "workflow_dispatch", "", "schedule"):
            with self.subTest(event=event):
                self.assertEqual(self.select(event), "run=true")
        # The merge object still lists its parents, but a shallow checkout has no base.
        (self.root / ".git/shallow").write_text(
            git(self.root, "rev-parse", "HEAD").decode()
        )
        self.assertEqual(self.select("pull_request"), "run=true")

    def test_renames_include_both_roots_in_each_direction(self) -> None:
        for old, new in ((self.own, self.other + ".moved"),
                         (self.other, self.own + ".moved")):
            with self.subTest(old=old):
                git(self.root, "checkout", "-q", "-b", "feature")
                (self.root / old).rename(self.root / new)
                self.merge()
                self.assertCountEqual(self.ci.changed_paths(self.root), [old, new])
                self.assertEqual(self.select("pull_request"), "run=true")
                self.tearDown()
                self.setUp()

    def test_a_merge_runs_path_jobs_only_when_it_changes_a_former_trigger_path(self) -> None:
        patterns = ci_paths("devcontainer.yml")
        git(self.root, "checkout", "-q", "-b", "feature")
        (self.root / self.other).write_text("unrelated\n")
        self.merge()
        self.assertEqual(self.select("pull_request", "devcontainer", CI_PATHS=patterns), "run=false")
        for event in ("push", "workflow_dispatch", "schedule"):
            with self.subTest(event=event):
                self.assertEqual(self.select(event, "devcontainer", CI_PATHS=patterns), "run=true")
        # A missing or blank CI_PATHS fails the changes job rather than skipping the jobs.
        for event in ("pull_request", "push"):
            for blank in ({}, {"CI_PATHS": " \n"}):
                with self.subTest(event=event, blank=blank):
                    done = self.run_select(event, "devcontainer", **blank)
                    self.assertEqual((done.returncode, done.stdout), (1, ""), done.stderr)
                    self.assertIn("CI_PATHS names no paths", done.stderr)
        git(self.root, "checkout", "-q", "-B", "feature")
        (self.root / ".devcontainer").mkdir()
        (self.root / ".devcontainer/devcontainer.json").write_text("{}\n")
        self.merge()
        self.assertEqual(self.select("pull_request", "devcontainer", CI_PATHS=patterns), "run=true")

    def test_empty_merge_and_non_repository_run_all(self) -> None:
        git(self.root, "checkout", "-q", "-b", "feature")
        self.merge()
        self.assertEqual(self.select("pull_request"), "run=true")
        with tempfile.TemporaryDirectory() as blank:
            self.assertEqual(self.ci.changed_paths(Path(blank)), [])


class ApplicationGateTests(unittest.TestCase):
    def test_gate_truth_table_and_every_malformed_or_unsuccessful_job(self) -> None:
        ci = application_ci()
        for app, app_jobs in ci.SELECTED_JOBS.items():
            selector = ci.SELECTORS.get(app, "changes")
            for selection, result in (("true", "success"), ("false", "skipped")):
                success = {name: {"result": result} for name in app_jobs}
                if app == "aus-accounting-mcp":
                    success["test"] = {"result": "success"}
                outputs = {"run": selection}
                if app == "crates":
                    outputs["parity-run"] = selection
                success.update({selector: {"result": "success", "outputs": outputs}},
                               packages={"result": "success"}, future={"result": "success"})
                ci.check_results(success, "pull_request", app)
                for name in success:
                    for bad in ("failure", "cancelled", "skipped", "success", "unknown", None):
                        expected = success[name]["result"]
                        if bad == expected:
                            continue
                        with self.subTest(selection=selection, name=name, bad=bad):
                            changed = copy.deepcopy(success)
                            changed[name]["result"] = bad
                            with self.assertRaises(ValueError):
                                ci.check_results(changed, "pull_request", app)
                    for malformed in (None, [], "success", {}):
                        with self.subTest(name=name, malformed=malformed):
                            with self.assertRaises(ValueError):
                                ci.check_results({**success, name: malformed}, "pull_request", app)
                    if name in app_jobs | {selector}:
                        with self.assertRaises(ValueError):
                            ci.check_results({k: v for k, v in success.items() if k != name}, "pull_request", app)
                for invalid in (None, True, False, "TRUE", "false ", "", [], {}):
                    changed = copy.deepcopy(success)
                    changed[selector]["outputs"]["run"] = invalid
                    with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                        ci.check_results(changed, "pull_request", app)
                for malformed in (None, [], "true", {}):
                    changed = copy.deepcopy(success)
                    changed[selector]["outputs"] = malformed
                    with self.assertRaises(ValueError):
                        ci.check_results(changed, "pull_request", app)
                if selection == "false":
                    for event in ("push", "workflow_dispatch", ""):
                        with self.assertRaises(ValueError):
                            ci.check_results(success, event, app)
            for malformed in (None, [], "success", {}):
                with self.assertRaises(ValueError):
                    ci.check_results(malformed, "pull_request", app)

    def test_ci_yml_gate_holds_each_selection_to_its_own_jobs(self) -> None:
        ci = application_ci()
        app_jobs = ci.SELECTED_JOBS["aus-accounting-mcp"]
        for app_run, crates_run, parity_run in (
            ("true", "false", "false"),
            ("false", "true", "true"),
            ("false", "true", "false"),
            ("true", "true", "false"),
            ("false", "false", "false"),
        ):
            results = {name: {"result": "success" if app_run == "true" else "skipped"} for name in app_jobs}
            results["test"] = {"result": "success"}
            results |= {
                "rust": {"result": "success" if crates_run == "true" else "skipped"},
                "umbrella-parity": {"result": "success" if parity_run == "true" else "skipped"},
            }
            results |= {"changes": {"result": "success", "outputs": {"run": app_run}},
                        "crates": {"result": "success", "outputs": {"run": crates_run, "parity-run": parity_run}},
                        "packages": {"result": "success"}}
            with self.subTest(app=app_run, crates=crates_run, parity=parity_run):
                ci.check_results(results, "pull_request", "aus-accounting-mcp", "crates")
                # A selection the gate is not told about leaves its skipped jobs failing.
                if crates_run == "false" or parity_run == "false":
                    with self.assertRaises(ValueError):
                        ci.check_results(results, "pull_request", "aus-accounting-mcp")
                if app_run == "false":
                    with self.assertRaises(ValueError):
                        ci.check_results(results, "pull_request", "crates")
                for event in ("push", "workflow_dispatch"):
                    with self.assertRaises(ValueError):
                        ci.check_results(results, event, "aus-accounting-mcp", "crates")
        # Running parity when rust is skipped, or omitting/malforming parity-run, always fails.
        for bad_outputs in (
            {"run": "false", "parity-run": "true"},
            {"run": "true"},
            {"run": "true", "parity-run": "TRUE"},
        ):
            bad = {
                "crates": {"result": "success", "outputs": bad_outputs},
                "rust": {"result": "skipped"},
                "umbrella-parity": {"result": "success"},
            }
            with self.subTest(bad_outputs=bad_outputs), self.assertRaises(ValueError):
                ci.check_results(bad, "pull_request", "crates")

    def test_gate_cli_works_with_sparse_checkout_and_rejects_invalid_json(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            shutil.copytree(CHECK.parent, root / ".github/ci", ignore=shutil.ignore_patterns("__pycache__"))
            for app, app_jobs in application_ci().SELECTED_JOBS.items():
                results = {name: {"result": "skipped"} for name in app_jobs}
                if app == "aus-accounting-mcp":
                    results["test"] = {"result": "success"}
                outputs = {"run": "false"}
                if app == "crates":
                    outputs["parity-run"] = "false"
                results[application_ci().SELECTORS.get(app, "changes")] = {"result": "success", "outputs": outputs}
                for raw, gate, expected in ((json.dumps(results), [app], 0), ("{invalid", [app], 1),
                                            ("null", [app], 1), (json.dumps(results), [], 2),
                                            (json.dumps(results), ["unknown-app"], 2)):
                    # The current interpreter runs the copied repository gate with no shell.
                    # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
                    done = subprocess.run(  # nosec B603
                        [sys.executable, str(root / ".github/ci/app_ci.py"), "gate", *gate], cwd=root,
                        env={**os.environ, "RESULTS": raw, "GITHUB_EVENT_NAME": "pull_request"},
                        capture_output=True, text=True, check=False,
                    )
                    with self.subTest(app=app, raw=raw, gate=gate):
                        self.assertEqual(done.returncode, expected, done.stderr)


class GateWiringTests(unittest.TestCase):
    def test_application_python_matrix_keeps_coverage_and_limits_macos_runs(self) -> None:
        workflow = (WORKFLOWS / "ci.yml").read_text(encoding="utf-8")
        selection = job_block(workflow, "changes")
        test = job_block(workflow, "test")
        self.assertIn("python-matrix: ${{ steps.python-matrix.outputs.matrix }}", selection)
        self.assertIn('run: python3 .github/ci/app_ci.py mcp-python-matrix >> "$GITHUB_OUTPUT"', selection)
        self.assertIn("matrix: ${{ fromJSON(needs.changes.outputs.python-matrix) }}", test)
        self.assertIn("CI_APP_SELECTED: ${{ steps.select.outputs.run }}", selection)
        self.assertIn("matrix.python == '3.14' && '--cov-report=xml:coverage-codecov.xml'", test)
        upload = test.split("      - name: keep the coverage report", 1)[1]
        self.assertIn("if: matrix.os == 'ubuntu-latest' && matrix.python == '3.14'", upload)

        baseline = [
            {"os": "ubuntu-latest", "python": "3.14"},
            {"os": "ubuntu-latest", "python": "3.15"},
            {"os": "windows-latest", "python": "3.14"},
        ]
        for event, ref, macos in (
            ("pull_request", "refs/pull/1/merge", False),
            ("workflow_dispatch", "refs/heads/main", False),
            ("push", "refs/heads/other", False),
            ("push", "refs/heads/main", True),
            ("schedule", "refs/heads/main", True),
        ):
            with self.subTest(event=event, ref=ref):
                expected = baseline + ([{"os": "macos-latest", "python": "3.14"}] if macos else [])
                done = subprocess.run(
                    [sys.executable, str(CHECK.parent / "app_ci.py"), "mcp-python-matrix"],
                    env={**os.environ, "GITHUB_EVENT_NAME": event, "GITHUB_REF": ref},
                    check=True, capture_output=True, text=True,
                )
                self.assertTrue(done.stdout.startswith("matrix="))
                self.assertEqual(json.loads(done.stdout.removeprefix("matrix=")), {"include": expected})

    def test_unrelated_pull_request_keeps_both_python_coverage_uploads(self) -> None:
        done = subprocess.run(
            [sys.executable, str(CHECK.parent / "app_ci.py"), "mcp-python-matrix"],
            env={**os.environ, "GITHUB_EVENT_NAME": "pull_request", "CI_APP_SELECTED": "false"},
            check=True, capture_output=True, text=True,
        )
        self.assertEqual(json.loads(done.stdout.removeprefix("matrix=")), {
            "include": [{"os": "ubuntu-latest", "python": "3.14"}],
        })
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

    def test_application_selection_wiring_preserves_required_guards(self) -> None:
        for workflow, app in (("ci.yml", "aus-accounting-mcp"),
                              ("ci-lodgeit-adapter.yml", "lodgeit-calculator-adapter"),
                              *((f"{name}.yml", name) for name in application_ci().PATH_JOBS)):
            text = (WORKFLOWS / workflow).read_text(encoding="utf-8")
            changes = job_block(text, "changes")
            self.assertIn("fetch-depth: 2", changes)
            self.assertIn("persist-credentials: false", changes)
            self.assertIn(f'run: python3 .github/ci/app_ci.py select {app} >> "$GITHUB_OUTPUT"', changes)
            self.assertIn("run: ${{ steps.select.outputs.run }}", changes)
            for name in application_ci().SELECTED_JOBS[app]:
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
            self.assertIn(f"run: python3 .github/ci/app_ci.py gate {selections}\n", gate)
            self.assertIn(f"check_gates.py .github/workflows/{workflow} {GATES[workflow]} --no-results", gate)
            if workflow == "ci.yml":
                packages = job_block(text, "packages")
                self.assertNotIn("needs: changes", packages)
                crates = job_block(text, "crates")
                self.assertIn("fetch-depth: 2", crates)
                self.assertIn('run: python3 .github/ci/app_ci.py select crates >> "$GITHUB_OUTPUT"', crates)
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
