# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Run the README's MCP server command and complete one tax worksheet over stdio.

usage, in .github/ci: python -m unittest -v test_server_command.py

Requires every pinned server command in the root and MCP READMEs to be the same one, and
checks that:

1. it resolves from wheels alone on each of the 6 platforms;
2. it starts here and answers `payg_withholding`;
3. a wheel built from this checkout does the same through `uvx --from` and
   `uv tool install`.

A README pinned to a version that PyPI does not hold yet is a release being prepared: the
built wheel stands in for that pin. A scheduled or manual run refuses it instead. Where
PyPI has no calculators wheel, the server must start and name the missing executable.
"""

import json
import os
import platform
import re
import shlex
import subprocess
import sys
import tempfile
import threading
import tomllib
import unittest
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "apps" / "aus-accounting-mcp"
SERVER = "aus-accounting-mcp"
CALCULATORS = "australian-tax-calculators"
PLATFORMS = (
    "x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu",
    "x86_64-apple-darwin", "aarch64-apple-darwin",
)
WITH_WHEELS = {"x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"}
HAS_WHEEL = (sys.platform, platform.machine()) in {("win32", "AMD64"), ("linux", "x86_64")}
#: Bounds one server conversation, a cold download included.
SECONDS = 300
#: The MCP README's fabricated example: scale 2, $1,000 a week in 2026-27.
FACTS = {"kind": "payg_withholding", "scope_confirmed": True, "year": "2026-27",
         "earnings": "1000", "pay_period": "weekly", "scale": 2}
WITHHELD = "138.00"


def readme_command() -> list[str]:
    """The server command both READMEs give, on its own line or after a client's ` -- `."""
    given = [re.findall(rf"^(?:.* -- )?(uvx --from '{SERVER}==.*)$",
                        path.read_text(encoding="utf-8"), re.M)
             for path in (ROOT / "README.md", APP / "README.md")]
    commands = {command for found in given for command in found}
    if not all(given) or len(commands) != 1:
        raise AssertionError(f"the READMEs must give one and the same server command: {commands}")
    return shlex.split(commands.pop())


def published(version: str) -> bool:
    try:
        with urllib.request.urlopen(
                f"https://pypi.org/pypi/{SERVER}/{version}/json", timeout=60):
            return True
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return False
        raise


def resolve(requirements: list[str], label: str) -> None:
    for target in PLATFORMS:
        # Without --no-config, uv applies the workspace's exclude-dependencies when this
        # runs in the checkout, which a user's install does not.
        done = subprocess.run(
            ["uv", "pip", "compile", "-", "--no-config", "--quiet", "--no-header",
             "--only-binary", ":all:", "--python-version", "3.14", "--python-platform", target],
            input="\n".join(requirements), text=True, encoding="utf-8",
            stdout=subprocess.PIPE, check=False)
        if done.returncode:
            raise AssertionError(f"{label} does not resolve on {target}")
        found = re.search(rf"^{CALCULATORS}==\S+", done.stdout, re.M)
        if (found is not None) != (target in WITH_WHEELS):
            raise AssertionError(f"{label} on {target} resolved {found and found[0]}")
        print(f"{label} on {target}: {found[0] if found else f'no {CALCULATORS}'}")


def call(command: list[str], label: str, environment: dict[str, str]) -> None:
    """Start the server in an empty folder and ask it for the example worksheet."""
    messages = [
        {"id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "check", "version": "0"}}},
        {"method": "notifications/initialized"},
        {"id": 2, "method": "tools/call", "params": {
            "name": "calculate_tax_worksheet", "arguments": {"facts": FACTS}}},
    ]
    # An argument list and no shell: the README's own command or the wheel built here.
    with tempfile.TemporaryDirectory() as empty, subprocess.Popen(  # NOSONAR nosemgrep
            command, cwd=empty, env=environment, stdin=subprocess.PIPE,  # nosemgrep
            stdout=subprocess.PIPE, text=True, encoding="utf-8") as server:
        assert server.stdin and server.stdout
        timer = threading.Timer(SECONDS, server.kill)
        timer.start()
        reply = None
        try:
            for message in messages:
                server.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
            server.stdin.flush()
            # The input stays open: a server whose input closes first can exit unanswered.
            for line in server.stdout:
                if (answer := json.loads(line)).get("id") == 2:
                    reply = answer
                    break
            server.stdin.close()
            server.wait(30)
        finally:
            timer.cancel()
            server.kill()
    if reply is None:
        raise AssertionError(f"{label}: the server gave no answer")
    result = reply.get("result", {})
    text = json.dumps(result)
    if HAS_WHEEL:
        amounts = (result.get("structuredContent") or {}).get("amounts") or {}
        if result.get("isError") or WITHHELD not in amounts.values():
            raise AssertionError(f"{label}: expected {WITHHELD}, got {text}")
        print(f"{label}: withheld {WITHHELD}")
    elif not result.get("isError") or f"No {CALCULATORS} executable was found" not in text:
        raise AssertionError(f"{label}: expected the missing executable's name, got {text}")
    else:
        print(f"{label}: started and named the missing executable")


class ServerCommand(unittest.TestCase):
    def test_the_readme_command_and_a_built_wheel_answer_a_worksheet(self) -> None:
        command = readme_command()
        pin = command[command.index("--from") + 1]
        version = pin.removeprefix(f"{SERVER}==")
        source = tomllib.loads((APP / "pyproject.toml").read_text(encoding="utf-8"))["project"]
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder)
            subprocess.run(["uv", "build", "--quiet", "--wheel", "--out-dir", str(work / "dist"),
                            str(APP)], check=True)
            [wheel] = (work / "dist").glob("*.whl")
            if not published(version):
                by_hand = os.environ.get("GITHUB_EVENT_NAME") in {"schedule", "workflow_dispatch"}
                if version != source["version"] or by_hand:
                    raise AssertionError(f"PyPI does not hold the README's {pin}")
                print(f"PyPI does not hold {pin} yet: the wheel built here stands in for it")
                command = [str(wheel) if part == pin else part for part in command]
            requirements = [command[index + 1] for index, part in enumerate(command)
                            if part in ("--from", "--with")]
            resolve([f"{SERVER} @ {Path(part).as_uri()}" if part == str(wheel) else part
                     for part in requirements], "the README command")
            resolve([f"{SERVER} @ {wheel.as_uri()}"], "the built wheel")

            environment = {**os.environ, "UV_PYTHON": "3.14",
                           "UV_TOOL_DIR": str(work / "tools"), "UV_TOOL_BIN_DIR": str(work / "bin")}
            for name in ("AUS_TAX_CALCULATORS_BIN", "AUS_TAX_CALCULATORS_SHA256"):
                environment.pop(name, None)
            call(command, "the README command", environment)
            call(["uvx", "--from", str(wheel), SERVER], "uvx --from the built wheel", environment)
            subprocess.run(["uv", "tool", "install", "--no-config", "--quiet", str(wheel)],
                           env=environment, check=True)
            call([str(work / "bin" / SERVER)], "uv tool install of the built wheel", environment)


if __name__ == "__main__":
    unittest.main()
