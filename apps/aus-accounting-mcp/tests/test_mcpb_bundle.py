# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""The MCP Bundle manifest must describe the server this source tree releases."""

import json
import re
import tomllib
from pathlib import Path

import pytest

from aus_accounting_mcp import doctor

APP = Path(__file__).resolve().parents[1]
BUNDLE = APP / "mcpb"
MANIFEST = json.loads((BUNDLE / "manifest.json").read_text(encoding="utf-8"))


def test_bundle_names_the_release_version_and_licence() -> None:
    package = tomllib.loads((APP / "Cargo.toml").read_text(encoding="utf-8"))["package"]
    assert MANIFEST["name"] == package["name"]
    assert MANIFEST["version"] == package["version"]
    assert f"{package['version']}\n" == (APP / "VERSION").read_text(encoding="utf-8")
    assert MANIFEST["license"] == package["license"]


def test_bundle_declares_the_33_tools_the_readme_lists() -> None:
    # check_bundle.py holds the same list to the server the bundle starts.
    declared = [tool["name"] for tool in MANIFEST["tools"]]
    readme = (APP / "README.md").read_text(encoding="utf-8")
    table = readme.partition("\n## Tools\n")[2].partition("\n## ")[0]
    listed = re.findall(r"^\| `(\w+)` \|", table, re.M)
    assert len(declared) == 33
    assert sorted(declared) == sorted(listed)


@pytest.mark.parametrize(
    ("platform", "path"),
    [
        ("win32", "server/win32/aus-accounting-mcp.exe"),
        ("darwin", "server/darwin/aus-accounting-mcp"),
        ("linux", "server/linux/aus-accounting-mcp"),
    ],
)
def test_each_platform_starts_its_own_staged_executable(platform: str, path: str) -> None:
    server = MANIFEST["server"]
    config = server["mcp_config"]
    override = config["platform_overrides"].get(platform, {})
    assert {**config, **override}["command"] == f"${{__dirname}}/{path}"
    assert platform in MANIFEST["compatibility"]["platforms"]
    stage = (APP / "scripts" / "stage_bundle.sh").read_text(encoding="utf-8")
    assert f'"$directory/server/{platform}' in stage


def test_every_retrieval_folder_is_an_optional_directory_setting() -> None:
    manifest = MANIFEST
    server = manifest["server"]
    env = server["mcp_config"]["env"]

    assert server["type"] == "binary"
    assert server["mcp_config"]["command"] == f"${{__dirname}}/{server['entry_point']}"
    assert server["mcp_config"]["args"] == []
    assert env == {
        "AUS_ACCOUNTING_LIBRARY_ROOT": "${user_config.library_root}",
        "AUS_ACCOUNTING_CORPUS_ROOT": "${user_config.corpus_root}",
        "AUS_ACCOUNTING_RULINGS_ROOT": "${user_config.rulings_root}",
    }
    assert sorted(env) == sorted(name for name, _, _ in doctor.ROOTS)
    settings = manifest["user_config"]
    assert sorted(settings) == ["corpus_root", "library_root", "rulings_root"]
    for option in settings.values():
        assert option["type"] == "directory"
        assert option["default"] == ""
        assert not option.get("required", False)
