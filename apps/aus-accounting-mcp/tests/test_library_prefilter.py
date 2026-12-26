# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Tests for single-pass heading/page tracking and byte prefilters in library search."""

from __future__ import annotations

import asyncio
import hashlib

from aus_accounting_mcp import library
from aus_accounting_mcp.server import mcp


def _call(name, **arguments):
    return asyncio.run(mcp.call_tool(name, arguments)).structured_content


def test_library_single_pass_heading_pdf_page_and_prefilters(tmp_path, monkeypatch):
    """Single-pass heading/page tracking and ASCII/UTF-8 prefilters preserve exact hits."""
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    lines = []
    for i in range(1, 2501):
        if i % 500 == 1:
            lines.append(f"## Heading {i // 500 + 1}")
            lines.append(f"<!-- PDF page {i // 500 + 1} -->")
        if i == 2400:
            lines.append("Cannot claim this special rebate item.")
        else:
            lines.append(f"Ordinary line {i}.")
    big = ("\n".join(lines) + "\n").encode("utf-8")
    (tmp_path / "big.md").write_bytes(big)
    non_ascii = "# Stra\u00dfe\n<!-- PDF page 9 -->\nA caf\u00e9 d\u00e9duction applies.\n".encode()
    (tmp_path / "unicode.md").write_bytes(non_ascii)
    (tmp_path / "no_match.md").write_bytes(b"# Other\nNothing relevant here.\n")
    (tmp_path / "bad.md").write_bytes(b"\xffinvalid")

    found = _call("search_accounting_library", query="can not claim rebate")
    assert len(found["matches"]) == 1  # nosec B101
    hit = found["matches"][0]
    assert hit["path"] == "big.md"  # nosec B101
    assert hit["heading"] == "## Heading 5"  # nosec B101
    assert hit["pdf_page"] == 5  # nosec B101
    assert hit["sha256"] == hashlib.sha256(big).hexdigest()  # nosec B101
    assert found["skipped_files"] == 1  # nosec B101

    assert _call("search_accounting_library", query="can not missing")["matches"] == []  # nosec B101
    assert len(_call("search_accounting_library", query="strasse")["matches"]) == 1  # nosec B101
    assert len(_call("search_accounting_library", query="d\u00e9duction")["matches"]) == 1  # nosec B101
    assert _call("search_accounting_library", query="can not d\u00e9duction")["matches"] == []  # nosec B101
    assert _call("search_accounting_library", query="nonexistentword")["matches"] == []  # nosec B101
    assert library._text_may_match("cannot claim", ["can not"]) is True  # nosec B101
    assert library._text_may_match("can claim", ["can not"]) is False  # nosec B101
    assert library._text_may_match("other text", ["missing"]) is False  # nosec B101

    (tmp_path / "huge.md").write_bytes(b"GST " + b"x" * 20)
    monkeypatch.setattr(library, "MAX_FILE_BYTES", 10)
    skipped = _call("search_accounting_library", query="GST")
    assert skipped["skipped_files"] >= 2  # nosec B101
