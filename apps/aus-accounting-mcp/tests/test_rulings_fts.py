# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Tests for the fail-safe SQLite FTS5 rulings search accelerator."""

from __future__ import annotations

import gc
import os
import sqlite3
import warnings

import synthetic_rulings as fixture
from aus_accounting_mcp import rulings as rulings_module


def test_rulings_fts_fallback_zero_match_empty_run_and_lru_eviction(tmp_path, monkeypatch):
    """Unicode boundaries, fallback, empty runs, overwrite and LRU eviction stay exact."""
    rulings_module._clear_validated()
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path))
    r1 = tmp_path / "run-2099-01-01"
    r2 = tmp_path / "run-2099-01-02"
    r_empty = tmp_path / "run-2099-01-03"
    fixture.write_run(r1, "2099-01-01", [fixture.document(
        fixture.RULING, "Taxation Ruling", "Caf\u00e9 ruling",
        [(
            "1", "View",
            "A caf\u00e9 d\u00e9duction with cafe\u0301 \u0130 tax\u20ba tax\u2066return.",
        )],
        fetched_on="2099-01-01",
    )])
    fixture.write_run(r2, "2099-01-02", [fixture.document(
        fixture.GUIDELINE, "Practical Compliance Guideline", "Alpha guideline",
        [("1", "View", "Alpha guidance text.")],
        fetched_on="2099-01-02",
    )])
    fixture.write_run(r_empty, "2099-01-03", [])

    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always", ResourceWarning)
        assert rulings_module.search_rulings("nonexistentxyzzy", 5, 0)["matches"] == []  # nosec B101
        hits = rulings_module.search_rulings("d\u00e9duction", 5, 0)["matches"]
        assert [h["docid"] for h in hits] == [fixture.RULING]  # nosec B101
        for term in ("cafe", "i", "tax", "return"):
            found = rulings_module.search_rulings(term, 5, 0)["matches"]
            assert [h["docid"] for h in found] == [fixture.RULING], term  # nosec B101

        idx = rulings_module._VALIDATED[r1][1].index
        assert idx is not None  # nosec B101
        idx.close()
        assert [
            h["docid"] for h in rulings_module.search_rulings("cafe", 5, 0)["matches"]
        ] == [fixture.RULING]  # nosec B101

        rulings_module._clear_validated()
        monkeypatch.setattr(rulings_module, "MAX_CORPUS_BYTES", 100)
        rulings_module._load_run(r1, r1 / "manifest.json", r1 / "rulings.jsonl")
        stat = (r1 / "rulings.jsonl").stat()
        os.utime(r1 / "rulings.jsonl", ns=(stat.st_atime_ns, stat.st_mtime_ns + 1_000_000_000))
        rulings_module._load_run(r1, r1 / "manifest.json", r1 / "rulings.jsonl")
        rulings_module._load_run(r2, r2 / "manifest.json", r2 / "rulings.jsonl")
        assert len(rulings_module._VALIDATED) == 1  # nosec B101
        assert r2 in rulings_module._VALIDATED  # nosec B101
        rulings_module._clear_validated()
        gc.collect()
    assert [w for w in caught if issubclass(w.category, ResourceWarning)] == []  # nosec B101


def test_rulings_fts_sqlite_errors_fall_back_to_streaming_scan(tmp_path, monkeypatch):
    """Unexpected sqlite3.Error during rulings FTS5 open, build or query falls back cleanly."""
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path))
    r1 = tmp_path / "run-2099-01-01"
    r2 = tmp_path / "run-2099-01-02"
    fixture.write_run(r1, "2099-01-01", [fixture.document(
        fixture.RULING, "Taxation Ruling", "Fallback ruling",
        [("1", "View", "Fallback rebate guidance.")],
        fetched_on="2099-01-01",
    )])
    fixture.write_run(r2, "2099-01-02", [fixture.document(
        fixture.GUIDELINE, "Practical Compliance Guideline", "Second guideline",
        [("1", "View", "Other guidance.")],
        fetched_on="2099-01-02",
    )])

    real_new = rulings_module._new_fts_conn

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
        rulings_module._clear_validated()
        expected = rulings_module.search_rulings("fallback rebate", 5, 0)

        # Open failure keeps validation intact and falls back to streaming scan.
        rulings_module._clear_validated()

        def fail_open():
            raise sqlite3.OperationalError("open failure")

        monkeypatch.setattr(rulings_module, "_new_fts_conn", fail_open)
        assert rulings_module.search_rulings("fallback rebate", 5, 0) == expected  # nosec B101
        assert rulings_module._VALIDATED[r1][1].index is None  # nosec B101

        # Overwriting and evicting entries with index=None completes cleanly.
        real_max_bytes = rulings_module.MAX_CORPUS_BYTES
        monkeypatch.setattr(rulings_module, "MAX_CORPUS_BYTES", 100)
        stat = (r1 / "rulings.jsonl").stat()
        os.utime(r1 / "rulings.jsonl", ns=(stat.st_atime_ns, stat.st_mtime_ns + 1_000_000_000))
        rulings_module._load_run(r1, r1 / "manifest.json", r1 / "rulings.jsonl")
        rulings_module._load_run(r2, r2 / "manifest.json", r2 / "rulings.jsonl")
        monkeypatch.setattr(rulings_module, "MAX_CORPUS_BYTES", real_max_bytes)

        # Build failure closes connection and still serves exact results.
        rulings_module._clear_validated()
        monkeypatch.setattr(rulings_module, "_new_fts_conn", lambda: _FailingConn(real_new()))
        assert rulings_module.search_rulings("fallback rebate", 5, 0) == expected  # nosec B101
        assert rulings_module._VALIDATED[r1][1].index is None  # nosec B101

        # Query failure closes broken index and falls back cleanly.
        rulings_module._clear_validated()
        monkeypatch.setattr(rulings_module, "_new_fts_conn", real_new)
        from aus_accounting_mcp import corpus as corpus_module

        real_fts_query = corpus_module._fts_query_rowids

        def fail_query(*_, **__):
            raise sqlite3.OperationalError("query failure")

        monkeypatch.setattr(corpus_module, "_fts_query_rowids", fail_query)
        assert rulings_module.search_rulings("fallback rebate", 5, 0) == expected  # nosec B101
        monkeypatch.setattr(corpus_module, "_fts_query_rowids", real_fts_query)

        rulings_module._clear_validated()
        gc.collect()
    assert [w for w in caught if issubclass(w.category, ResourceWarning)] == []  # nosec B101
