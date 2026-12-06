# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Decide whether one engine's CI gates run for a set of changed paths.

`ci-tools select-package` (tools/ci-tools) makes this decision in CI. The root
tests still call these functions on the repository's engines until they move to
tools/ci-tools too.
"""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# A change to any of these runs every engine, because they govern all of them.
SHARED_PATHS = frozenset(
    {
        "AGENTS.md",
        "CONTRIBUTING.md",
        "README.md",
        "SECURITY.md",
        "IMPORTS.md",
        ".editorconfig",
        ".gitignore",
        ".gitattributes",
        ".mailmap",
        # The root workspace files: the root uv.lock is what `uv run --locked`
        # validates from inside every component directory, so a change to it
        # changes what every engine resolves.
        "pyproject.toml",
        "uv.lock",
        "justfile",
    }
)
SHARED_PREFIXES = (".github/",)
PACKAGE_ROOT = "packages/"


def is_shared(path: str) -> bool:
    """True when ``path`` governs every engine rather than one of them."""
    return path in SHARED_PATHS or path.startswith(SHARED_PREFIXES)


def should_run(package: str, changed_paths: list[str]) -> bool:
    """True when ``package`` must run its gates for this set of changed paths."""
    if not changed_paths:
        return True
    prefix = f"{PACKAGE_ROOT}{package}/"
    return any(
        is_shared(path) or path.startswith(prefix) for path in changed_paths
    )


def project_version(package: str, root: Path = ROOT) -> str:
    """The static ``version`` in the package's ``[project]`` table."""
    directory = root / PACKAGE_ROOT / package
    # A staged native candidate can coexist with an unreleased Python engine
    # whilst its existing MCP consumer still imports it. Release routing remains
    # with Python until that interface is retired explicitly.
    cargo = not (directory / "pyproject.toml").is_file() and (directory / "Cargo.toml").is_file()
    section = "package" if cargo else "project"
    text = (directory / ("Cargo.toml" if cargo else "pyproject.toml")).read_text(encoding="utf-8")
    table = re.search(r"(?ms)^\[" + section + r"\]\s*$(.*?)(?=(?:^\[)|\Z)", text)
    # TOML allows a basic ("...") or a literal ('...') string here.
    match = table and re.search(r"""(?m)^version\s*=\s*(["'])([^"'\n]+)\1""", table.group(1))
    if not match:
        raise ValueError(f"{package}: no static package version")
    return match.group(2)


def release_pending(package: str, tags: list[str], root: Path = ROOT) -> bool:
    """True when this commit's version of ``package`` has no release tag yet."""
    return f"{package}/v{project_version(package, root)}" not in tags
