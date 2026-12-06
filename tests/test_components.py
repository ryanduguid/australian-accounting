# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Run each component's existing suite from its own working directory.

ci.yml's rust job runs the same cargo test for every crate whose manifest names
no workflow of its own ([package.metadata.ci] workflow), on Linux, Windows and macOS, so this file leaves those crates out.
"""

import subprocess
import sys
import tomllib

import pytest

from test_boundaries import APPLICATIONS, DATASETS, ENGINES, ROOT, RUST_APPLICATIONS, RUST_ENGINES

CI_YML_CRATES = {
    manifest.parent.relative_to(ROOT).as_posix()
    for manifest in [*ROOT.glob("packages/*/Cargo.toml"), *ROOT.glob("apps/*/Cargo.toml")]
    if "workflow" not in tomllib.loads(manifest.read_text(encoding="utf-8"))["package"]
    .get("metadata", {}).get("ci", {})
}


@pytest.mark.parametrize(
    "component",
    sorted((ENGINES | APPLICATIONS | RUST_APPLICATIONS | DATASETS).keys() - CI_YML_CRATES),
)
def test_component_suite(component: str) -> None:
    rust = component in RUST_ENGINES or component in RUST_APPLICATIONS or component in DATASETS
    command = ["cargo", "test", "--locked"] if rust else [sys.executable, "-m", "pytest"]
    result = subprocess.run(
        command,
        cwd=ROOT / component,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    assert result.returncode == 0, result.stdout + result.stderr
