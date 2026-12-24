# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Check a packed MCP Bundle against its staged files, then start it as a host would.

usage: python -I scripts/check_bundle.py BUNDLE.mcpb [STAGED_DIR]

With STAGED_DIR, the archive must hold exactly that folder's files, byte for byte.
The check then unpacks the archive into a temporary folder with the file modes it
records and runs ``server.mcp_config``, with this platform's override, as an install
with no folders chosen would: ``${__dirname}`` is that folder and each
``${user_config.KEY}`` is the manifest's default. Over stdio it sends an MCP
``initialize``, ``tools/list`` and 1 GST worksheet: the server must report the
manifest's version, register exactly the tools the manifest declares and return
$100.00 on $1,100. Exit 0 prints what it checked; any mismatch or silence exits 1.
"""

from __future__ import annotations

import json
import os
import queue
import re
import subprocess
import sys
import tempfile
import threading
import zipfile
from pathlib import Path
from typing import IO, Any

PROTOCOL_VERSION = "2025-06-18"
# The first start of a new executable can wait for a malware scan.
READ_TIMEOUT = 60


def _files(folder: Path) -> dict[str, bytes]:
    return {
        path.relative_to(folder).as_posix(): path.read_bytes()
        for path in folder.rglob("*")
        if path.is_file()
    }


def _read(stdout: IO[str], replies: queue.Queue[str]) -> None:
    for line in stdout:
        replies.put(line)
    replies.put("")


def _request(stdin: IO[str], replies: queue.Queue[str], message: dict[str, Any]) -> Any:
    stdin.write(json.dumps(message) + "\n")
    stdin.flush()
    if "id" not in message:
        return {}
    while True:
        try:
            line = replies.get(timeout=READ_TIMEOUT)
        except queue.Empty:
            raise SystemExit(
                f"FAIL no answer to {message['method']} within {READ_TIMEOUT} s"
            ) from None
        if not line:
            raise SystemExit(f"FAIL the server exited before answering {message['method']}")
        reply = json.loads(line)
        if reply.get("id") == message["id"]:
            if "error" in reply:
                raise SystemExit(f"FAIL {message['method']}: {reply['error']}")
            return reply["result"]


def _exchange(command: list[str], environment: dict[str, str]) -> tuple[Any, Any]:
    """Start the server, run a worksheet and return its ``initialize`` and ``tools/list``."""
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf-8", env=environment) as process:
        stdin, stdout = process.stdin, process.stdout
        if stdin is None or stdout is None:
            raise SystemExit("FAIL the server's stdio could not be opened")
        replies: queue.Queue[str] = queue.Queue()
        threading.Thread(target=_read, args=(stdout, replies), daemon=True).start()
        try:
            started = _request(stdin, replies, {
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocolVersion": PROTOCOL_VERSION, "capabilities": {},
                           "clientInfo": {"name": "check_bundle", "version": "1"}},
            })
            _request(stdin, replies, {"jsonrpc": "2.0", "method": "notifications/initialized"})
            listed = _request(stdin, replies, {"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
            _check_worksheet(stdin, replies)
            stdin.close()
            process.wait(timeout=30)
        finally:
            if process.poll() is None:
                process.kill()
    return started, listed


def _check_worksheet(stdin: IO[str], replies: queue.Queue[str]) -> None:
    result = _request(stdin, replies, {
        "jsonrpc": "2.0", "id": 3, "method": "tools/call",
        "params": {"name": "calculate_tax_worksheet", "arguments": {"facts": {
            "kind": "gst", "year": "2025-26", "scope_confirmed": True,
            "amount": "1100", "gst_inclusive": True,
        }}},
    })
    gst = (result.get("structuredContent") or {}).get("amounts", {}).get("gst")
    if result.get("isError") or gst != "100.00":
        raise SystemExit(f"FAIL GST worksheet: {result}")


def _unpack(bundle: Path, folder: Path) -> dict[str, bytes]:
    with zipfile.ZipFile(bundle) as archive:
        # Unpackers differ on which of 2 entries with 1 name they keep.
        if len(set(archive.namelist())) != len(archive.namelist()):
            raise SystemExit(f"FAIL {bundle} holds 2 entries with 1 name")
        for entry in archive.infolist():
            path = Path(archive.extract(entry, folder))
            # extract leaves out the mode, without which macOS and Linux start nothing.
            mode = (entry.external_attr >> 16) & 0o777
            if mode and path.is_file():
                path.chmod(mode)
    return _files(folder)


def _require_same_files(bundle: Path, packed: dict[str, bytes], staged: Path) -> None:
    expected = _files(staged)
    differ = sorted(
        path for path in packed.keys() | expected.keys() if packed.get(path) != expected.get(path)
    )
    if differ:
        raise SystemExit(f"FAIL {bundle.name} differs from {staged} in {differ}")


def _launch(manifest: dict[str, Any], folder: str) -> tuple[list[str], dict[str, str]]:
    """The command and environment a host builds for this platform from ``mcp_config``."""
    config = manifest["server"]["mcp_config"]
    config = {**config, **config.get("platform_overrides", {}).get(sys.platform, {})}
    defaults = {
        key: str(option.get("default", ""))
        for key, option in manifest.get("user_config", {}).items()
    }

    def resolve(value: str) -> str:
        value = value.replace("${__dirname}", folder)
        return re.sub(r"\$\{user_config\.([^}]+)\}", lambda m: defaults[m.group(1)], value)

    command = [resolve(part) for part in (config["command"], *config.get("args", []))]
    settings = {key: resolve(value) for key, value in config.get("env", {}).items()}
    return command, {**os.environ, **settings}


def check(bundle: Path, staged: Path | None = None) -> list[str]:
    with tempfile.TemporaryDirectory() as folder:
        packed = _unpack(bundle, Path(folder))
        if staged is not None:
            _require_same_files(bundle, packed, staged)
        manifest = json.loads(packed["manifest.json"])
        command, environment = _launch(manifest, folder)
        started, listed = _exchange(command, environment)

    version = started["serverInfo"]["version"]
    if version != manifest["version"]:
        raise SystemExit(f"FAIL the server reports {version}, the manifest {manifest['version']}")
    registered = sorted(tool["name"] for tool in listed["tools"])
    declared = sorted(tool["name"] for tool in manifest["tools"])
    if registered != declared:
        raise SystemExit(
            f"FAIL tools differ: registered only {sorted(set(registered) - set(declared))}, "
            f"declared only {sorted(set(declared) - set(registered))}"
        )
    report = [f"{bundle.name} holds exactly the {len(packed)} files of {staged}"] if staged else []
    return [
        *report,
        f"it started with {' '.join(command)} and reports version {version}",
        f"tools/list returned the manifest's {len(declared)} tools",
        "the GST worksheet returned $100.00 on $1,100",
    ]


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        raise SystemExit(__doc__)
    for line in check(*map(Path, sys.argv[1:])):
        print(line)
