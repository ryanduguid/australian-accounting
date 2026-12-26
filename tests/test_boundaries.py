# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Static boundary checks for this repository. Standard library only.

Two properties are proved with the ast module over every production module:

1. no engine production module imports an application package or a sibling engine
   package (engines depend on nothing in this repository);
2. no production module, engine or application, uses a relative import whose level
   climbs out of its own top-level package directory.

A third reads the network: no Python engine module imports a network library, no
Rust engine crate's source names std::net, and no manifest or lockfile lists a
network crate, directly or transitively.

Each property has an in-memory positive control so a scan that silently finds
nothing cannot pass. The workflow side of the CI routing (every engine is called
with the same gates, and the package path filter gets what it needs) is in
tools/ci-tools/tests/boundary_workflows.rs. Run from the repository root:

    python -m unittest -v tests/test_boundaries.py
"""

from __future__ import annotations

import ast
import os
import re
import subprocess
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


# PYTHON_ENGINES, DATASETS and NATIVE_CANDIDATES have Rust copies in
# tools/ci-tools/tests (boundary_workflows.rs and rust_workflows.rs), which
# fail until both sides agree.
PYTHON_ENGINES = {
    "packages/lodgment-calendar": "lodgmentcalendar",
}
# Sourced records with their validator, a standalone Rust crate. Not an engine
# or an application: nothing links it, and it is never released on its own.
DATASETS = {
    "packages/au-tax-rates-data": "rates",
}
# Native candidates beside the Python component that still ships. Rust takes
# over at the MCP cutover, which retires the Python source and this list; until
# then each crate's oracle binds it to the Python results.
NATIVE_CANDIDATES = {"packages/lodgment-calendar", "apps/aus-accounting-mcp"}
# Every other packages/*/Cargo.toml is a standalone Rust engine, named as its
# directory (tools/ci-tools enforces that); the manifests are the list.
RUST_ENGINES = {
    manifest.parent.relative_to(ROOT).as_posix(): manifest.parent.name
    for manifest in sorted(ROOT.glob("packages/*/Cargo.toml"))
    if manifest.parent.relative_to(ROOT).as_posix() not in set(DATASETS) | NATIVE_CANDIDATES
}
ENGINES = PYTHON_ENGINES | RUST_ENGINES
APPLICATIONS = {
    "apps/aus-accounting-mcp": "aus_accounting_mcp",
}
# The optional remote adapter, a standalone Rust crate. An application, not an
# engine: it links 2 engines by path, and no engine may link it.
RUST_APPLICATIONS = {
    "apps/lodgeit-calculator-adapter": "lodgeit-calculator-adapter",
}

FORBIDDEN_FOR_ENGINES = frozenset({*APPLICATIONS.values(), *ENGINES.values()})
# `[^;]*?` reaches `net` through nested braces, up to the end of the `use`.
NETWORK_CODE = re.compile(
    r"\b(?:std|core)::net\b|\b(?:std|core)::\{[^;]*?\bnet\b"
    r"|\b(?:TcpStream|TcpListener|UdpSocket)\b"
)
NETWORK_CRATES = frozenset({
    "attohttpc", "awc", "curl", "h2", "h3", "hyper", "isahc", "mio", "native-tls",
    "quinn", "reqwest", "rustls", "socket2", "surf", "tokio", "ureq",
})
NETWORK_MODULES = frozenset({
    "aiohttp", "http", "httpx", "requests", "socket", "urllib", "urllib3",
})
# Every crate an engine or its fuzz and wasm crates may name directly. NETWORK_CRATES
# cannot list every client, so a new dependency is approved here first. A change to
# what one of these pulls in is what the Cargo.lock scan above reads.
APPROVED_CRATES = frozenset({
    "insta", "jiff", "libc", "libfuzzer-sys", "num-bigint", "num-integer", "num-rational",
    "num-traits", "roxmltree", "rust_xlsxwriter", "serde_json", "sha2", "zip",
})


def imported_top_levels(tree: ast.AST) -> set[str]:
    """Top-level names of every absolute import in the tree."""
    names: set[str] = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            names.update(alias.name.split(".")[0] for alias in node.names)
        elif isinstance(node, ast.ImportFrom) and node.level == 0 and node.module:
            names.add(node.module.split(".")[0])
    return names


def escaping_relative_imports(tree: ast.AST, depth: int) -> list[str]:
    """Relative imports whose level exceeds ``depth``.

    ``depth`` is the number of path components from the top-level package directory
    to the module file, so a module directly inside the package has depth 1 and may
    use ``from . import x`` (level 1) but not ``from .. import x`` (level 2).
    """
    found: list[str] = []
    for node in ast.walk(tree):
        if isinstance(node, ast.ImportFrom) and node.level > depth:
            names = ", ".join(alias.name for alias in node.names)
            found.append(f"level {node.level} import of {node.module or '.'} ({names})")
    return found


def rust_crate_files(crate: Path) -> list[Path]:
    """Every Rust source and manifest in a crate, its fuzz and wasm crates included."""
    found: list[Path] = []
    for directory, subdirectories, names in os.walk(crate):
        subdirectories[:] = [name for name in subdirectories if name != "target"]
        found += [Path(directory) / name for name in names
                  if name in {"Cargo.toml", "Cargo.lock"} or name.endswith(".rs")]
    return found


def dependency_names(table: dict) -> set[str]:
    """Every crate a parsed manifest table depends on, under any target, renames resolved."""
    names: set[str] = set()
    for key, value in table.items():
        if not isinstance(value, dict):
            continue
        if key.endswith("dependencies"):
            names.update(spec.get("package", name) if isinstance(spec, dict) else name
                         for name, spec in value.items())
        else:
            names |= dependency_names(value)
    return names


def unapproved_dependencies(manifest: str) -> set[str]:
    """The crates a Cargo manifest names that are neither approved nor an engine here."""
    return dependency_names(tomllib.loads(manifest)) - APPROVED_CRATES - set(RUST_ENGINES.values())


def network_use(name: str, text: str) -> list[str]:
    """What a Rust source, Cargo manifest or lockfile names that could reach a network."""
    if name == "Cargo.toml":
        return sorted(dependency_names(tomllib.loads(text)) & NETWORK_CRATES)
    if name == "Cargo.lock":
        locked = {package["name"] for package in tomllib.loads(text).get("package", [])}
        return sorted(locked & NETWORK_CRATES)
    return [match.group() for match in NETWORK_CODE.finditer(text)]


def production_modules(component: str, package: str) -> list[tuple[Path, int]]:
    package_dir = ROOT / component / package
    modules = sorted(package_dir.rglob("*.py"))
    return [(path, len(path.relative_to(package_dir).parts)) for path in modules]


def _iter_cargo_dep_tables(manifest: dict[str, object]) -> list[dict[str, object]]:
    tables: list[dict[str, object]] = []
    for section in ("dependencies", "dev-dependencies", "build-dependencies"):
        table = manifest.get(section)
        if isinstance(table, dict):
            tables.append(table)
    targets = manifest.get("target")
    if isinstance(targets, dict):
        for target_cfg in targets.values():
            if not isinstance(target_cfg, dict):
                continue
            for section in ("dependencies", "dev-dependencies", "build-dependencies"):
                table = target_cfg.get(section)
                if isinstance(table, dict):
                    tables.append(table)
    return tables


def cargo_external_path_deps(manifest_text: str, crate_dir: Path) -> list[str]:
    """Return path dependencies that resolve outside ``crate_dir``."""
    data = tomllib.loads(manifest_text)
    crate_root = crate_dir.resolve()
    external: list[str] = []
    for table in _iter_cargo_dep_tables(data):
        for dep_key, spec in table.items():
            if not isinstance(spec, dict) or not isinstance(spec.get("path"), str):
                continue
            target = (crate_root / spec["path"]).resolve()
            if target != crate_root and crate_root not in target.parents:
                external.append(f"{dep_key} -> {spec['path']}")
    return sorted(external)


def validate_root_virtual_workspace(pyproject_text: str) -> list[str]:
    data = tomllib.loads(pyproject_text)
    errors: list[str] = []
    if "project" in data:
        errors.append("root pyproject.toml must not declare [project]")
    if "build-system" in data:
        errors.append("root pyproject.toml must not declare [build-system]")
    uv_cfg = data.get("tool", {}).get("uv", {}) if isinstance(data.get("tool"), dict) else {}
    if not isinstance(uv_cfg, dict) or "workspace" not in uv_cfg:
        errors.append("root pyproject.toml must declare [tool.uv.workspace]")
    return errors


def nested_github_dirs(tracked_paths: list[str]) -> list[str]:
    return sorted(
        rel
        for rel in tracked_paths
        if rel.startswith(("packages/", "apps/")) and ".github" in rel.split("/")[1:]
    )


class BoundaryTests(unittest.TestCase):
    def test_every_engine_configures_the_shared_gate_scope(self) -> None:
        # ruff check ., pyright and pytest --cov take their scope from the engine's
        # pyproject.toml, so each engine has to declare all 3.
        for component, import_name in PYTHON_ENGINES.items():
            pyproject = (ROOT / component / "pyproject.toml").read_text(encoding="utf-8")
            with self.subTest(component=component):
                self.assertIn("[tool.ruff]", pyproject)
                self.assertIn("[tool.pyright]", pyproject)
                self.assertIn(f'include = ["{import_name}"]', pyproject)
                self.assertIn(
                    f'[tool.coverage.run]\n'
                    f'# The source pytest --cov measures; CI adds --cov-branch and the reports.\n'
                    f'source = ["{import_name}"]\n',
                    pyproject,
                )

    def test_mcp_pins_the_published_lodgment_calendar_version(self) -> None:
        with (ROOT / "packages/lodgment-calendar/pyproject.toml").open("rb") as file:
            version = tomllib.load(file)["project"]["version"]
        with (ROOT / "apps/aus-accounting-mcp/pyproject.toml").open("rb") as file:
            dependencies = tomllib.load(file)["project"]["dependencies"]
        self.assertIn(f"lodgment-calendar=={version}", dependencies)

    def test_every_component_has_production_modules(self) -> None:
        for component, package in {**PYTHON_ENGINES, **APPLICATIONS}.items():
            with self.subTest(component=component):
                self.assertTrue((ROOT / component / "pyproject.toml").is_file())
                self.assertGreater(len(production_modules(component, package)), 0)

    def test_engines_do_not_import_the_application_or_each_other(self) -> None:
        for component, package in PYTHON_ENGINES.items():
            forbidden = FORBIDDEN_FOR_ENGINES - {package}
            for path, _depth in production_modules(component, package):
                with self.subTest(module=str(path.relative_to(ROOT))):
                    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
                    self.assertEqual(imported_top_levels(tree) & forbidden, set())

    def test_no_production_module_escapes_its_package_by_relative_import(self) -> None:
        for component, package in {**PYTHON_ENGINES, **APPLICATIONS}.items():
            for path, depth in production_modules(component, package):
                with self.subTest(module=str(path.relative_to(ROOT))):
                    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
                    self.assertEqual(escaping_relative_imports(tree, depth), [])

    def test_no_engine_crate_names_the_network(self) -> None:
        self.assertIn("packages/payday-super-checker", RUST_ENGINES)
        for component in RUST_ENGINES:
            files = rust_crate_files(ROOT / component)
            self.assertIn(ROOT / component / "Cargo.toml", files)
            self.assertIn(ROOT / component / "Cargo.lock", files)
            for path in files:
                with self.subTest(file=str(path.relative_to(ROOT))):
                    text = path.read_text(encoding="utf-8")
                    self.assertEqual(network_use(path.name, text), [])

    def test_engine_crates_depend_only_on_approved_crates(self) -> None:
        for component in RUST_ENGINES:
            for path in rust_crate_files(ROOT / component):
                if path.name == "Cargo.toml":
                    with self.subTest(file=str(path.relative_to(ROOT))):
                        text = path.read_text(encoding="utf-8")
                        self.assertEqual(unapproved_dependencies(text), set())

    def test_positive_control_for_an_unlisted_client(self) -> None:
        manifest = '[dependencies]\nminreq = "2"\nsha2 = "0.11"\n'
        self.assertEqual(network_use("Cargo.toml", manifest), [])
        self.assertEqual(unapproved_dependencies(manifest), {"minreq"})

    def test_no_python_engine_imports_the_network(self) -> None:
        self.assertIn("packages/lodgment-calendar", PYTHON_ENGINES)
        for component, package in PYTHON_ENGINES.items():
            for path, _depth in production_modules(component, package):
                with self.subTest(module=str(path.relative_to(ROOT))):
                    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
                    self.assertEqual(imported_top_levels(tree) & NETWORK_MODULES, set())

    def test_the_rates_dataset_is_the_named_network_exception(self) -> None:
        # Its https.rs fetches official pages for the dataset, and nothing links it.
        self.assertEqual(set(DATASETS), {"packages/au-tax-rates-data"})
        crate = ROOT / "packages" / "au-tax-rates-data"
        https = (crate / "src" / "https.rs").read_text(encoding="utf-8")
        manifest = (crate / "Cargo.toml").read_text(encoding="utf-8")
        self.assertTrue(network_use("https.rs", https))
        self.assertTrue(network_use("Cargo.toml", manifest))
        for other in ROOT.glob("*/*/Cargo.toml"):
            self.assertNotIn("au-tax-rates-data =", other.read_text(encoding="utf-8"), other)

    def test_positive_control_for_network_code(self) -> None:
        for source in (
            "use std::net::TcpStream;",
            "use std::{fs, net::IpAddr};",
            "use std::{fs::{self, File}, net::IpAddr};",
            "use core::net::Ipv4Addr;",
            "let socket = UdpSocket::bind(address);",
        ):
            with self.subTest(source=source):
                self.assertTrue(network_use("lib.rs", source))
        self.assertEqual(network_use("lib.rs", "// no network\nuse std::fs;\n"), [])

    def test_positive_control_for_http_clients(self) -> None:
        for manifest in (
            '[dependencies]\nreqwest = "0.12"\n',
            '[dev-dependencies]\n  ureq = { version = "3" }\n',
            "[target.'cfg(unix)'.dependencies.hyper]\nversion = \"1\"\n",
            '[dependencies]\nfetch = { package = "reqwest", version = "0.12" }\n',
            '[dependencies]\nreqwest.version = "0.12"\n',
            "[dependencies]\nhyper.workspace = true\n",
            '[dependencies]\n"reqwest" = "0.12"\n',
            '[workspace.dependencies]\ntokio = "1"\n',
        ):
            with self.subTest(manifest=manifest):
                self.assertTrue(network_use("Cargo.toml", manifest))
        self.assertEqual(network_use("Cargo.lock", '[[package]]\nname = "mio"\n'), ["mio"])
        self.assertEqual(network_use("Cargo.lock", '[[package]]\nname = "sha2"\n'), [])
        quiet = '[package]\ndescription = "no reqwest here"\n[dependencies]\nsha2 = "0.11"\n'
        self.assertEqual(network_use("Cargo.toml", quiet), [])

    def test_positive_control_for_forbidden_imports(self) -> None:
        tree = ast.parse(
            "import aus_accounting_mcp\n"
            "from lodgmentcalendar.calendar import summarise\n"
            "import json\n"
        )
        self.assertEqual(
            imported_top_levels(tree) & FORBIDDEN_FOR_ENGINES,
            {"aus_accounting_mcp", "lodgmentcalendar"},
        )

    def test_positive_control_for_escaping_relative_imports(self) -> None:
        inside = ast.parse("from . import money\nfrom .money import parse\n")
        escaping = ast.parse("from .. import other_engine\nfrom ...apps import server\n")
        self.assertEqual(escaping_relative_imports(inside, depth=1), [])
        self.assertEqual(
            escaping_relative_imports(escaping, depth=1),
            ["level 2 import of . (other_engine)", "level 3 import of apps (server)"],
        )

    def test_rust_engines_have_no_external_path_dependencies(self) -> None:
        self.assertGreaterEqual(len(RUST_ENGINES), 6)
        for component in sorted(RUST_ENGINES):
            crate_dir = ROOT / component
            with self.subTest(component=component):
                manifest = (crate_dir / "Cargo.toml").read_text(encoding="utf-8")
                self.assertEqual(cargo_external_path_deps(manifest, crate_dir), [])

    def test_root_virtual_workspace_and_no_nested_github(self) -> None:
        self.assertEqual(
            validate_root_virtual_workspace((ROOT / "pyproject.toml").read_text(encoding="utf-8")),
            [],
        )
        tracked = subprocess.run(
            ["git", "-C", str(ROOT), "ls-files"],
            capture_output=True,
            text=True,
            check=True,
        ).stdout.splitlines()
        self.assertEqual(nested_github_dirs(tracked), [])

    def test_controls_for_rust_path_deps_workspace_and_nested_github(self) -> None:
        engine_dir = ROOT / "packages" / "div7a-loan-review"
        bad_path = '[dependencies]\nadapter = { path = "../../apps/lodgeit-calculator-adapter" }\n'
        good_path = '[dependencies]\nlocal = { path = "sub" }\n'
        self.assertEqual(
            cargo_external_path_deps(bad_path, engine_dir),
            ["adapter -> ../../apps/lodgeit-calculator-adapter"],
        )
        self.assertEqual(cargo_external_path_deps(good_path, engine_dir), [])

        self.assertEqual(
            len(validate_root_virtual_workspace('[project]\nname = "x"\n[build-system]\nrequires = []\n')),
            3,
        )
        self.assertEqual(validate_root_virtual_workspace('[tool.uv.workspace]\nmembers = []\n'), [])
        self.assertEqual(
            nested_github_dirs(
                [
                    ".github/workflows/ci.yml",
                    "packages/gst-review/.github/workflows/ci.yml",
                    "apps/aus-accounting-mcp/README.md",
                ]
            ),
            ["packages/gst-review/.github/workflows/ci.yml"],
        )


if __name__ == "__main__":
    unittest.main()
