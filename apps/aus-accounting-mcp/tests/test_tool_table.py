# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""The README tool table must name the Python server's tools and the 4 native ones.

``scripts/check_bundle.py`` holds the bundle manifest, which lists the same tools, to the
native server.
"""

import asyncio
import re
from pathlib import Path

from aus_accounting_mcp.server import mcp

NATIVE_TOOLS = {
    "calculate_business_days",
    "calculate_part_ivc_objection_deadline",
    "get_bas_preparation_checklist",
    "score_pcg_2021_4_risk",
}
README = Path(__file__).resolve().parents[1] / "README.md"


def test_readme_tool_table_matches_the_registered_tools() -> None:
    section = README.read_text(encoding="utf-8").split("\n## Tools\n", 1)[1].split("\n## ", 1)[0]
    documented = set(re.findall(r"^\| `([a-z0-9_]+)` \|", section, re.MULTILINE))
    registered = {tool.name for tool in asyncio.run(mcp.list_tools())}
    assert documented == registered | NATIVE_TOOLS
