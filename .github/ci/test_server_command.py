# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Run the README's MCP server command and complete one tax worksheet over stdio.

usage, in .github/ci: python -m unittest -v test_server_command.py

Requires every pinned server command in the root and MCP READMEs to be the same one, and
checks that it:

1. resolves from wheels alone on each of the 6 platforms, to no other package;
2. starts here and answers `payg_withholding`;
3. does so with the `--with australian-tax-calculators` that earlier versions needed.

A README pinned to a version that PyPI does not hold yet is a release being prepared.
SERVER_WHEELS then names a folder with that release's wheels, as the release workflow's
trial job sets it. Without it the command is skipped, and a scheduled or manual run
refuses it.

The Python server's wheel, built from this checkout, must also start through `uvx --from`
and `uv tool install`. Where PyPI has no calculators wheel, it must name the missing
executable.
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
    given = [re.findall(rf"^(?:.* -- )?(uvx {SERVER}@\S+)$",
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


def resolve(requirement: str, label: str, *options: str) -> list[str]:
    """The packages `requirement` resolves to on every platform, without their versions."""
    names: list[str] = []
    for target in PLATFORMS:
        # Without --no-config, uv applies the workspace's exclude-dependencies when this
        # runs in the checkout, which a user's install does not.
        done = subprocess.run(
            ["uv", "pip", "compile", "-", "--no-config", "--quiet", "--no-header", *options,
             "--only-binary", ":all:", "--python-version", "3.14", "--python-platform", target],
            input=requirement, text=True, encoding="utf-8",
            stdout=subprocess.PIPE, check=False)
        if done.returncode:
            raise AssertionError(f"{label} does not resolve on {target}")
        found = re.findall(r"^([\w.-]+)(?:==| @ )", done.stdout, re.M)
        has_calculators = CALCULATORS in found
        names += [name for name in found if name not in names]
        print(f"{label} on {target}: {len(found)} packages")
        if len(found) > 1 and has_calculators != (target in WITH_WHEELS):
            raise AssertionError(f"{label} on {target}: calculators {has_calculators}")
    return names


def call(command: list[str], label: str, environment: dict[str, str], *,
         answers: bool = True) -> None:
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
    if answers:
        amounts = (result.get("structuredContent") or {}).get("amounts") or {}
        if result.get("isError") or WITHHELD not in amounts.values():
            raise AssertionError(f"{label}: expected {WITHHELD}, got {text}")
        print(f"{label}: withheld {WITHHELD}")
    elif not result.get("isError") or f"No {CALCULATORS} executable was found" not in text:
        raise AssertionError(f"{label}: expected the missing executable's name, got {text}")
    else:
        print(f"{label}: started and named the missing executable")


def isolated(work: Path) -> dict[str, str]:
    """This environment with its own tool folders and no calculators setting."""
    environment = {**os.environ, "UV_PYTHON": "3.14",
                   "UV_TOOL_DIR": str(work / "tools"), "UV_TOOL_BIN_DIR": str(work / "bin")}
    for name in ("AUS_TAX_CALCULATORS_BIN", "AUS_TAX_CALCULATORS_SHA256"):
        environment.pop(name, None)
    return environment


class ReadmeCommand(unittest.TestCase):
    def test_it_answers_a_worksheet_with_and_without_the_old_option(self) -> None:
        [uvx, tool] = readme_command()
        version = tool.removeprefix(f"{SERVER}@")
        self.assertEqual(version, (APP / "VERSION").read_text(encoding="utf-8").strip())
        options: list[str] = []
        if wheels := os.environ.get("SERVER_WHEELS"):
            options = ["--no-config", "--find-links", wheels]
        elif not published(version):
            if os.environ.get("GITHUB_EVENT_NAME") in {"schedule", "workflow_dispatch"}:
                raise AssertionError(f"PyPI does not hold the README's {tool}")
            self.skipTest(f"PyPI does not hold {tool} yet: the release's trial job starts it")
        found = resolve(f"{SERVER}=={version}", "the README command", *options[1:])
        self.assertEqual(found, [SERVER])
        with tempfile.TemporaryDirectory() as folder:
            environment = isolated(Path(folder))
            call([uvx, *options, tool], "the README command", environment)
            call([uvx, *options, "--with", CALCULATORS, tool], "with the old option", environment)


@unittest.skipIf(os.environ.get("SERVER_WHEELS"), "the trial starts the release's own wheels")
class PythonServer(unittest.TestCase):
    def test_a_built_wheel_starts(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder)
            subprocess.run(["uv", "build", "--quiet", "--wheel", "--out-dir", str(work / "dist"),
                            str(APP)], check=True)
            [wheel] = (work / "dist").glob("*.whl")
            resolve(f"{SERVER} @ {wheel.as_uri()}", "the Python wheel")
            environment = isolated(work)
            call(["uvx", "--from", str(wheel), SERVER], "uvx --from the Python wheel",
                 environment, answers=HAS_WHEEL)
            subprocess.run(["uv", "tool", "install", "--no-config", "--quiet", str(wheel)],
                           env=environment, check=True)
            call([str(work / "bin" / SERVER)], "uv tool install of the Python wheel",
                 environment, answers=HAS_WHEEL)


if __name__ == "__main__":
    unittest.main()
