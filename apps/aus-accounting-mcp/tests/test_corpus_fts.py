# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Tests for the fail-safe SQLite FTS5 corpus search accelerator."""

from __future__ import annotations

import gc
import json
import os
import random
import sqlite3
import warnings

import pytest

import synthetic_corpus
from aus_accounting_mcp import corpus as corpus_module


def _write_edge_corpus(tmp_path):
    index = tmp_path / "markdown" / "C9999A00099" / "sections.jsonl"
    rows = [
        synthetic_corpus.section(
            "C9999A00099", "0001", "40-880",
            "Write-off for 40-880 foo_bar alpha bravo charlie delta echo foxtrot golf 2026.",
            act="Income Tax Assessment Act 1997", heading="40-880 Write-off",
        ),
        synthetic_corpus.section(
            "C9999A00099", "0002", "2",
            "A trustee must not lodge a return and cannot claim a car.",
            act="Synthetic Levy Act 2099", heading="2 Duties",
        ),
        synthetic_corpus.section(
            "C9999A00099", "0003", "3",
            "A trustee must lodge a return and can claim a car.",
            act="Synthetic Levy Act 2099", heading="3 Positive",
        ),
        synthetic_corpus.section(
            "C9999A00099", "0004", "4",
            "A Stra\u00dfe caf\u00e9 d\u00e9duction for alpha bravo charlie delta echo.",
            act="Synthetic Levy Act 2099", heading="4 Unicode",
        ),
        synthetic_corpus.section(
            "C9999A00099", "0005", "5",
            "NFD cafe\u0301 and \u0130 with tax\u20ba and tax\u2066return boundaries.",
            act="Synthetic Levy Act 2099", heading="5 Combining and symbols",
        ),
        synthetic_corpus.section(
            "C9999A00099", "0006", "6",
            "Superseded trustee may lodge a return with levy 2025.",
            act="Synthetic Charge Act 2099", heading="6 Old", current=False,
        ),
    ]
    index.parent.mkdir(parents=True, exist_ok=True)
    raw = (
        "".join(json.dumps(r, ensure_ascii=True) + "\n" for r in rows)
        + "{malformed\n"
        + "[]\n"
    )
    index.write_text(raw, encoding="utf-8")
    empty = tmp_path / "markdown" / "C9999A00098" / "sections.jsonl"
    empty.parent.mkdir(parents=True, exist_ok=True)
    empty.write_text("\n{not json\n", encoding="utf-8")
    return index


def test_fts_index_parity_with_streaming_scan_on_edge_cases(tmp_path, monkeypatch):
    """FTS5 candidate selection matches streaming scan identically across edge cases."""
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    _write_edge_corpus(tmp_path)
    real_clauses = corpus_module._fts_clauses

    queries = [
        "40-880 write-off",
        "foo_bar",
        "must lodge",
        "must not lodge",
        "can claim",
        "cannot claim",
        "can not claim",
        "strasse",
        "d\u00e9duction",
        "cafe",
        "tax",
        "return",
        "alpha bravo charlie delta echo foxtrot golf 2026",
        "alpha bravo charlie delta echo foxtrot golf",
        "alpha bravo charlie delta echo foxtrot golf 2099",
        "can lodge",
    ]
    for query in queries:
        indexed = corpus_module.search_sections(query, 10, 0)
        monkeypatch.setattr(corpus_module, "_fts_clauses", lambda *_, **__: None)
        streamed = corpus_module.search_sections(query, 10, 0)
        monkeypatch.setattr(corpus_module, "_fts_clauses", real_clauses)
        assert indexed == streamed, f"mismatch for query {query!r}"  # nosec B101
    assert [
        m["section"] for m in corpus_module.search_sections("i", 10, 0)["matches"]
    ] == ["5"]  # nosec B101


def test_fts_randomised_differential_parity_500_queries(tmp_path, monkeypatch):
    """500 deterministic queries match streaming scan identically across all options."""
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    _write_edge_corpus(tmp_path)
    corpus_module._clear_fts_cache()
    real_clauses = corpus_module._fts_clauses
    rng = random.Random(20261225)
    vocab = [
        "the", "of", "a", "in", "40-880", "write-off", "foo_bar", "trustee", "must",
        "must not", "may", "may not", "can", "cannot", "can not", "lodge", "return",
        "claim", "car", "strasse", "caf\u00e9", "cafe", "d\u00e9duction", "i", "tax",
        "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "2026", "2025",
        "2099", "missing", "zebra", "levy", "boundaries",
    ]
    acts = [None, "income", "lev", "charge", "nonexistent"]
    for _ in range(500):
        count = rng.choices([1, 2, 3, 4, 5, 7], weights=[15, 25, 25, 15, 10, 10])[0]
        query = " ".join(rng.sample(vocab, count))
        act = rng.choice(acts)
        in_force_only = rng.choice([True, False])
        limit = rng.choice([1, 3, 10])
        offset = rng.choice([0, 1])

        indexed = corpus_module.search_sections(
            query, limit, offset, act=act, in_force_only=in_force_only
        )
        monkeypatch.setattr(corpus_module, "_fts_clauses", lambda *_, **__: None)
        streamed = corpus_module.search_sections(
            query, limit, offset, act=act, in_force_only=in_force_only
        )
        monkeypatch.setattr(corpus_module, "_fts_clauses", real_clauses)
        assert indexed == streamed, f"diff for {query!r} act={act!r}"  # nosec B101


def test_fts_cache_invalidates_on_change_and_bounds_entries(tmp_path, monkeypatch):
    """Modifying an index file invalidates its cache entry; LRU closes evicted DBs cleanly."""
    corpus_module._clear_fts_cache()
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    index = tmp_path / "markdown" / "C9999A00077" / "sections.jsonl"
    synthetic_corpus.write(index, [
        synthetic_corpus.section("C9999A00077", "0001", "1", "Initial token zebra.",
                                 act=synthetic_corpus.LEVY_ACT),
    ])
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always", ResourceWarning)
        assert len(corpus_module.search_sections("zebra", 5, 0)["matches"]) == 1  # nosec B101

        synthetic_corpus.write(index, [
            synthetic_corpus.section("C9999A00077", "0001", "1", "Updated token quokka.",
                                     act=synthetic_corpus.LEVY_ACT),
        ])
        stat = index.stat()
        os.utime(index, ns=(stat.st_atime_ns, stat.st_mtime_ns + 1_000_000_000))
        assert corpus_module.search_sections("zebra", 5, 0)["matches"] == []  # nosec B101
        assert len(corpus_module.search_sections("quokka", 5, 0)["matches"]) == 1  # nosec B101

        for i in range(corpus_module._FTS_CACHE_MAX + 2):
            sub = tmp_path / f"evict_{i}"
            sub_idx = sub / "markdown" / "C9999A00001" / "sections.jsonl"
            synthetic_corpus.write(sub_idx, [
                synthetic_corpus.section("C9999A00001", "0001", "1", f"Token evict{i}.",
                                         act=synthetic_corpus.LEVY_ACT),
            ])
            monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(sub))
            corpus_module.search_sections(f"evict{i}", 5, 0)
        assert len(corpus_module._FTS_CACHE) <= corpus_module._FTS_CACHE_MAX  # nosec B101

        sub_last = tmp_path / "evict_0" / "markdown" / "C9999A00001" / "sections.jsonl"
        corpus_module._clear_fts_cache()
        closed = corpus_module._corpus_fts_index([sub_last], corpus_module.SECTION_FIELDS)
        assert closed is not None  # nosec B101
        monkeypatch.setattr(corpus_module, "_fts_clauses", lambda *_, **__: ['"evict0"'])
        closed.close()
        assert closed.query(["evict0"], ['"evict0"'], is_partial=False) is None  # nosec B101
        closed.close()
        monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path / "evict_0"))
        assert len(corpus_module.search_sections("evict0", 5, 0)["matches"]) == 1  # nosec B101

        def fail_decode(_):
            raise RuntimeError("boom")

        corpus_module._clear_fts_cache()
        monkeypatch.setattr(corpus_module, "_decode_row_bytes", fail_decode)
        with pytest.raises(RuntimeError, match="boom"):
            corpus_module._corpus_fts_index([sub_last], corpus_module.SECTION_FIELDS)
        monkeypatch.undo()
        corpus_module._clear_fts_cache()
        gc.collect()
    assert [w for w in caught if issubclass(w.category, ResourceWarning)] == []  # nosec B101


def test_fts_cache_closes_displaced_duplicate_key(tmp_path, monkeypatch):
    """If two builders race on the same key, the displaced index is closed cleanly."""
    corpus_module._clear_fts_cache()
    index = tmp_path / "markdown" / "C9999A00078" / "sections.jsonl"
    synthetic_corpus.write(index, [
        synthetic_corpus.section("C9999A00078", "0001", "1", "Race token.",
                                 act=synthetic_corpus.LEVY_ACT),
    ])
    real_decode = corpus_module._decode_row_bytes
    inserted = False

    def race_insert(raw):
        nonlocal inserted
        if not inserted:
            inserted = True
            sig = corpus_module._signature([index])
            key = (corpus_module.SECTION_FIELDS, sig)
            conn = corpus_module._new_fts_conn()
            corpus_module._FTS_CACHE[key] = corpus_module._CorpusIndex(
                conn, corpus_module.array("I"), corpus_module.array("Q"), 0
            )
        return real_decode(raw)

    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always", ResourceWarning)
        monkeypatch.setattr(corpus_module, "_decode_row_bytes", race_insert)
        corpus_module._corpus_fts_index([index], corpus_module.SECTION_FIELDS)
        corpus_module._clear_fts_cache()
        gc.collect()
    assert [w for w in caught if issubclass(w.category, ResourceWarning)] == []  # nosec B101


def test_fts_sqlite_errors_fall_back_to_streaming_scan(tmp_path, monkeypatch):
    """Unexpected sqlite3.Error during FTS5 open, build or query falls back cleanly."""
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    index = tmp_path / "markdown" / "C9999A00055" / "sections.jsonl"
    synthetic_corpus.write(index, [
        synthetic_corpus.section("C9999A00055", "0001", "1", "Fallback levy token.",
                                 act=synthetic_corpus.LEVY_ACT),
    ])
    real_clauses = corpus_module._fts_clauses
    monkeypatch.setattr(corpus_module, "_fts_clauses", lambda *_, **__: None)
    expected = corpus_module.search_sections("fallback levy", 5, 0)
    monkeypatch.setattr(corpus_module, "_fts_clauses", real_clauses)

    real_new = corpus_module._new_fts_conn
    real_query = corpus_module._fts_query_rowids

    class _FailingConn:
        def __init__(self, inner):
            self._inner = inner

        def __enter__(self):
            return self

        def __exit__(self, *_):
            return False

        def executemany(self, *_):
            raise sqlite3.DatabaseError("build failure")

        def close(self):
            self._inner.close()

    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always", ResourceWarning)

        # Open failure falls back cleanly.
        corpus_module._clear_fts_cache()

        def fail_open():
            raise sqlite3.OperationalError("open failure")

        monkeypatch.setattr(corpus_module, "_new_fts_conn", fail_open)
        assert corpus_module.search_sections("fallback levy", 5, 0) == expected  # nosec B101

        # CREATE VIRTUAL TABLE failure closes the connection before falling back.
        corpus_module._clear_fts_cache()
        monkeypatch.setattr(corpus_module, "_new_fts_conn", real_new)
        closed_on_create = []
        real_connect = sqlite3.connect

        class _NoFts5Conn:
            def __init__(self, inner):
                self._inner = inner

            def execute(self, *_):
                raise sqlite3.OperationalError("no such module: fts5")

            def close(self):
                closed_on_create.append(True)
                self._inner.close()

        monkeypatch.setattr(
            sqlite3, "connect", lambda *a, **kw: _NoFts5Conn(real_connect(*a, **kw))
        )
        assert corpus_module.search_sections("fallback levy", 5, 0) == expected  # nosec B101
        assert closed_on_create == [True]  # nosec B101
        monkeypatch.setattr(sqlite3, "connect", real_connect)

        # Build failure closes connection and falls back cleanly.
        corpus_module._clear_fts_cache()
        monkeypatch.setattr(corpus_module, "_new_fts_conn", lambda: _FailingConn(real_new()))
        assert corpus_module.search_sections("fallback levy", 5, 0) == expected  # nosec B101

        # Query failure closes broken index and falls back cleanly.
        corpus_module._clear_fts_cache()
        monkeypatch.setattr(corpus_module, "_new_fts_conn", real_new)

        def fail_query(*_, **__):
            raise sqlite3.OperationalError("query failure")

        monkeypatch.setattr(corpus_module, "_fts_query_rowids", fail_query)
        assert corpus_module.search_sections("fallback levy", 5, 0) == expected  # nosec B101
        monkeypatch.setattr(corpus_module, "_fts_query_rowids", real_query)
        corpus_module._clear_fts_cache()
        gc.collect()
    assert [w for w in caught if issubclass(w.category, ResourceWarning)] == []  # nosec B101


def test_fts_read_errors_raise_input_error(tmp_path, monkeypatch):
    """Invalid UTF-8 on index build and deleted/bad files on candidate read raise InputError."""
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    index = tmp_path / "markdown" / "C9999A00066" / "sections.jsonl"
    index.parent.mkdir(parents=True, exist_ok=True)
    index.write_bytes(b"\xff\xfe invalid\n")
    with pytest.raises(corpus_module.InputError, match="Cannot read a UTF-8 JSONL index"):
        corpus_module.search_sections("invalid", 5, 0)

    synthetic_corpus.write(index, [
        synthetic_corpus.section("C9999A00066", "0001", "1", "Caf\u00e9 levy.",
                                 act=synthetic_corpus.LEVY_ACT),
    ])
    real_rows = corpus_module._rows

    def boom(*args, **kwargs):
        raise OSError("synthetic failure")

    monkeypatch.setattr(corpus_module, "_rows", boom)
    with pytest.raises(corpus_module.InputError, match="Cannot read a UTF-8 JSONL index"):
        corpus_module.search_sections("caf\u00e9", 5, 0)
    monkeypatch.setattr(corpus_module, "_rows", real_rows)

    corpus_module.search_sections("levy", 5, 0)
    cached_index = corpus_module._corpus_fts_index([index], corpus_module.SECTION_FIELDS)
    assert cached_index is not None  # nosec B101
    missing = tmp_path / "markdown" / "C9999A00066" / "gone.jsonl"
    with pytest.raises(corpus_module.InputError, match="Cannot read a UTF-8 JSONL index"):
        list(corpus_module._iter_candidates(cached_index, [missing], [0]))

    index.write_text("{broken json\n", encoding="utf-8")
    assert list(corpus_module._iter_candidates(cached_index, [index], [0])) == []  # nosec B101
