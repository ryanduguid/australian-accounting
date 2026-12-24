# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""The bundle check: what it must refuse before a bundle reaches a release."""

from __future__ import annotations

import importlib.util
import io
import json
import os
import queue
import sys
import zipfile
from pathlib import Path
from unittest.mock import MagicMock

import pytest

APP = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("check_bundle", APP / "scripts" / "check_bundle.py")
assert SPEC is not None and SPEC.loader is not None
check_bundle = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(check_bundle)

# A stand-in server: answers initialize with FAKE_VERSION, lists one tool and returns
# FAKE_GST from the worksheet.
FAKE_SERVER = """\
import json, os, sys
for line in sys.stdin:
    message = json.loads(line)
    if message.get("method") == "initialize":
        result = {"serverInfo": {"name": "fake", "version": os.environ["FAKE_VERSION"]}}
    elif message.get("method") == "tools/list":
        result = {"tools": [{"name": "get_data_freshness"}]}
    elif message.get("method") == "tools/call":
        result = {"structuredContent": {"amounts": {"gst": os.environ["FAKE_GST"]}}}
    else:
        continue
    print(json.dumps({"jsonrpc": "2.0", "id": message["id"], "result": result}), flush=True)
"""


def bundle(
    tmp_path: Path,
    server_version: str,
    tools: tuple[str, ...] = ("get_data_freshness",),
    gst: str = "100.00",
) -> tuple[Path, Path]:
    source = tmp_path / "source"
    source.mkdir()
    manifest = {
        "version": "1.0.0",
        "server": {"mcp_config": {
            "command": "this-platform-has-an-override",
            "args": ["${__dirname}/fake.py"],
            "env": {"FAKE_VERSION": server_version, "FAKE_GST": gst},
            "platform_overrides": {sys.platform: {"command": sys.executable}},
        }},
        "tools": [{"name": name} for name in tools],
    }
    (source / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
    (source / "fake.py").write_text(FAKE_SERVER, encoding="utf-8")
    packed = tmp_path / "fake.mcpb"
    with zipfile.ZipFile(packed, "w") as archive:
        for name in ("manifest.json", "fake.py"):
            archive.write(source / name, name)
    return packed, source


def test_a_bundle_matching_its_source_and_manifest_passes(tmp_path: Path) -> None:
    lines = check_bundle.check(*bundle(tmp_path, "1.0.0"))
    assert lines[0] == f"fake.mcpb holds exactly the 2 files of {tmp_path / 'source'}"
    assert lines[-2:] == [
        "tools/list returned the manifest's 1 tools",
        "the GST worksheet returned $100.00 on $1,100",
    ]


def test_the_staged_files_are_optional(tmp_path: Path) -> None:
    packed, _ = bundle(tmp_path, "1.0.0")
    assert check_bundle.check(packed)[0].startswith("it started with ")


@pytest.mark.skipif(os.name == "nt", reason="Windows has no executable bit")
def test_an_executable_keeps_the_mode_the_archive_records(tmp_path: Path) -> None:
    program = tmp_path / "program"
    program.write_text("#!/bin/sh\n", encoding="utf-8")
    program.chmod(0o755)
    packed = tmp_path / "modes.mcpb"
    with zipfile.ZipFile(packed, "w") as archive:
        archive.write(program, "server/program")
    check_bundle._unpack(packed, tmp_path / "unpacked")
    assert os.access(tmp_path / "unpacked/server/program", os.X_OK)


@pytest.mark.parametrize(
    "replies, message",
    [
        ([], "no answer to tools/list within 0 s"),
        ([""], "the server exited before answering tools/list"),
        (['{"id": 1}', '{"id": 2, "error": "busy"}'], "tools/list: busy"),
    ],
)
def test_a_server_that_does_not_answer_is_refused(
    replies: list[str], message: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(check_bundle, "READ_TIMEOUT", 0)
    waiting: queue.Queue[str] = queue.Queue()
    for reply in replies:
        waiting.put(reply)
    with pytest.raises(SystemExit, match=f"FAIL {message}"):
        check_bundle._request(io.StringIO(), waiting, {"id": 2, "method": "tools/list"})


def test_a_server_without_stdio_is_refused(monkeypatch: pytest.MonkeyPatch) -> None:
    started = MagicMock()
    started.return_value.__enter__.return_value.stdin = None
    monkeypatch.setattr(check_bundle.subprocess, "Popen", started)
    with pytest.raises(SystemExit, match="stdio could not be opened"):
        check_bundle._exchange(["server"], {})


def test_an_entry_that_records_no_mode_is_unpacked(tmp_path: Path) -> None:
    packed = tmp_path / "plain.mcpb"
    entry = zipfile.ZipInfo("NOTICE")
    entry.external_attr = 0x20  # A Windows attribute alone. zipfile fills in a mode for 0.
    with zipfile.ZipFile(packed, "w") as archive:
        archive.writestr(entry, "text")
    assert check_bundle._unpack(packed, tmp_path / "unpacked") == {"NOTICE": b"text"}


def test_an_archive_holding_1_name_twice_is_refused(tmp_path: Path) -> None:
    packed, source = bundle(tmp_path, "1.0.0")
    with zipfile.ZipFile(packed, "a") as archive, pytest.warns(UserWarning, match="Duplicate"):
        archive.write(source / "fake.py", "fake.py")
    with pytest.raises(SystemExit, match="holds 2 entries with 1 name"):
        check_bundle.check(packed, source)


def test_a_server_returning_another_gst_figure_is_refused(tmp_path: Path) -> None:
    with pytest.raises(SystemExit, match="FAIL GST worksheet"):
        check_bundle.check(*bundle(tmp_path, "1.0.0", gst="99.99"))


def test_a_server_reporting_another_version_is_refused(tmp_path: Path) -> None:
    with pytest.raises(SystemExit, match="reports 9.9.9, the manifest 1.0.0"):
        check_bundle.check(*bundle(tmp_path, "9.9.9"))


def test_a_server_registering_other_tools_is_refused(tmp_path: Path) -> None:
    with pytest.raises(
        SystemExit,
        match=r"FAIL tools differ: registered only \['get_data_freshness'\], "
        r"declared only \['validate_abn'\]",
    ):
        check_bundle.check(*bundle(tmp_path, "1.0.0", tools=("validate_abn",)))


def test_an_archive_that_differs_from_its_source_is_refused(tmp_path: Path) -> None:
    packed, source = bundle(tmp_path, "1.0.0")
    (source / "fake.py").write_text(FAKE_SERVER + "# edited\n", encoding="utf-8")
    (source / "extra.txt").write_text("not packed\n", encoding="utf-8")
    with pytest.raises(SystemExit, match=r"differs from .* in \['extra.txt', 'fake.py'\]"):
        check_bundle.check(packed, source)
