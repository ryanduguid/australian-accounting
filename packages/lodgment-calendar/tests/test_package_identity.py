# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

from importlib.metadata import version
from pathlib import Path

import lodgmentcalendar

ROOT = Path(__file__).resolve().parents[1]


def test_published_distribution_uses_the_project_identity() -> None:
    pyproject = (ROOT / "pyproject.toml").read_text(encoding="utf-8")
    manifest = (ROOT / "MANIFEST.in").read_text(encoding="utf-8")
    lockfile = (ROOT / "uv.lock").read_text(encoding="utf-8")
    citation = (ROOT / "CITATION.cff").read_text(encoding="utf-8")
    llms = (ROOT / "llms.txt").read_text(encoding="utf-8")
    release_notes = (ROOT / "RELEASE_NOTES.md").read_text(encoding="utf-8")
    readme = " ".join((ROOT / "README.md").read_text(encoding="utf-8").split())

    assert version("lodgment-calendar") == lodgmentcalendar.__version__ == "0.2.0"
    assert f'version = "{lodgmentcalendar.__version__}"' in pyproject
    # CITATION.cff cites the current release, which is the Rust program's.
    assert f"version: {(ROOT / 'VERSION').read_text(encoding='utf-8').strip()}\n" in citation
    assert 'name = "lodgment-calendar"' in pyproject
    assert "[project.scripts]" not in pyproject
    assert 'name = "lodgment-calendar"' in lockfile
    for shipped in ("CITATION.cff", "DISCLAIMER.md", "RELEASE_NOTES.md", "RELEASING.md",
                    "llms.txt", "uv.lock", "docs"):
        assert shipped in manifest
    assert "**Package lifecycle:** published." in readme
    assert f"pip install lodgment-calendar=={lodgmentcalendar.__version__}" in readme
    assert "not yet released" not in readme.lower()
    assert "release-lodgment-calendar.yml" in release_notes
    assert f"# v{lodgmentcalendar.__version__}" in release_notes.splitlines()
    assert "first PyPI release" in release_notes
    assert "Not yet released" not in release_notes
    assert "not yet released" not in llms
    assert "date-released:" not in citation
    for text in (pyproject, citation, llms):
        assert "australian-accounting/tree/main/packages/lodgment-calendar" in text
