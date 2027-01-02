# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Regression cases for bounded search and cited reads."""

from pathlib import Path

import pytest
from mcp.server.mcpserver.exceptions import ToolError

import synthetic_corpus as law
import synthetic_rulings as fixture
import test_as_at as sections
import test_rulings as ruling_cases
from aus_accounting_mcp import corpus, rulings
from aus_accounting_mcp.errors import InputError

dated = sections.dated
runs = ruling_cases.runs


@pytest.mark.parametrize("query", ["levy", "levy dated zebra", "zebra"])
def test_an_exhausted_page_keeps_refusals_without_repeating_the_search(dated, monkeypatch, query):
    current = dated / "markdown" / sections.CURRENT / "sections.jsonl"
    opened = 0
    original = Path.open

    def counted(path, *args, **kwargs):
        nonlocal opened
        if path == current:
            opened += 1
        return original(path, *args, **kwargs)

    monkeypatch.setattr(Path, "open", counted)
    first = corpus.search_sections(query, 10, 0, as_at="2098-08-01")
    first_reads, opened = opened, 0
    last = corpus.search_sections(query, 10, 50, as_at="2098-08-01")

    assert not sections.rows_returned(last)
    assert first["refusals"] == last["refusals"]
    assert 0 < opened == first_reads


def test_a_title_emptied_after_read_cannot_supply_a_dated_section(dated, monkeypatch):
    monkeypatch.setattr(corpus, "_first_row", lambda *_: None)
    with pytest.raises(ToolError, match="disagree"):
        sections.call(sections.READ, row_id=f"{sections.CURRENT}:0001:1", as_at="2098-08-01")


def test_library_counts_newlines_and_keeps_a_whole_line_at_the_limit(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    excerpt = "é" * 11_998 + "\nα"
    (tmp_path / "a.md").write_text("title\n" + excerpt + "\n\nlast", encoding="utf-8")
    result = sections.call("read_accounting_library", path="a.md", start_line=2, line_count=4)
    assert result["text"] == excerpt
    assert result["end_line"] == 3


def test_library_limits_a_document_that_grows_during_a_read(tmp_path, monkeypatch):
    from types import SimpleNamespace

    from aus_accounting_mcp import library

    path = tmp_path / "growing.md"
    path.write_bytes(b"abcdefgh")
    monkeypatch.setattr(library, "os", SimpleNamespace(fstat=lambda _: SimpleNamespace(st_size=2)))
    assert library._document(path, 5) == b"abcdef"
    assert library._document(path, 9) == b"abcdefgh"


@pytest.mark.parametrize("raw", ["[]", "{}", '{"docid": 4}'])
def test_rewritten_run_must_still_identify_the_document(runs, monkeypatch, raw):
    ruling_cases._run_removed_after_validation(
        monkeypatch, runs, lambda rows: rows.write_text(raw, encoding="utf-8")
    )
    with pytest.raises(InputError, match="run changed"):
        rulings.read_ruling(f"{fixture.NEWER_RUN}|{fixture.RULING}|1")


@pytest.mark.parametrize("neighbours", [0, 1])
def test_read_stops_at_the_last_requested_neighbour(runs, monkeypatch, neighbours):
    def shorten(rows):
        lines = rows.read_text(encoding="utf-8").splitlines(keepends=True)
        rows.write_text("".join(lines[:2 + neighbours]) + "{not json\n", encoding="utf-8")

    ruling_cases._run_removed_after_validation(monkeypatch, runs, shorten)
    result = rulings.read_ruling(f"{fixture.NEWER_RUN}|{fixture.RULING}|2", neighbours)
    assert len(result["before"]) == len(result["after"]) == neighbours


@pytest.mark.parametrize("raw", [
    '{"text": "levy"}', '{"text": "levy", "docid": 4}', '{"text": "levy", "docid": "UNLISTED"}',
])
@pytest.mark.parametrize("read", [rulings.census, lambda: rulings.search_rulings("levy", 5, 0)])
def test_search_and_census_refuse_unlisted_documents(runs, monkeypatch, raw, read):
    ruling_cases._run_removed_after_validation(
        monkeypatch, runs, lambda rows: rows.write_text(raw, encoding="utf-8")
    )
    with pytest.raises(InputError, match="run changed"):
        read()


def test_repeated_citations_keep_the_first_paragraph_and_each_distinct_label(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    title = "C9999A00001"
    first = "See section 5-10."
    text = f"Intro.\n\n{first}\n\n" + (first + " ") * 200 + "subsection 5-10(2) and section 5‑10."
    law.write(tmp_path / "markdown" / title / "sections.jsonl", [
        law.section(title, "0002", "5-10", "Target.", act=law.LEVY_ACT),
        law.section(title, "0003", "5-15", text, act=law.LEVY_ACT),
    ])
    (entry,) = corpus.cited_by(f"{title}:0002:5-10", 1)["cited_by"]
    assert entry["text"] == first
    assert entry["citations"] == ["section 5-10", "subsection 5-10(2)", "section 5‑10"]
