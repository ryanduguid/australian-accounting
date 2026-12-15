# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Verify the installed wheels and calculators executable, outside the source tree."""

from __future__ import annotations

import asyncio
import hashlib
import importlib.metadata
import json
import re
from datetime import date, timedelta
from pathlib import Path

from aus_accounting_mcp import reviewed_rates, server
from aus_accounting_mcp.adapters import payday, tax

ENGINES = ("ato-benchmark-compare", "payday-super-checker", "div7a-loan-review")
REPOSITORY = Path(__file__).resolve().parents[3]
REVIEWED_RECORDS = REPOSITORY / "packages" / "au-tax-rates-data" / "data"
PAYDAY_GIC_TABLE = REPOSITORY / "packages" / "payday-super-checker" / "data" / "gic_rates.json"
#: Each public text that says how many worksheet kinds the server serves, and how many
#: times it says so. The server serves the pinned executable's whole catalogue, so the
#: count follows CALCULATORS_VERSION, not the calculators source on main.
COUNT_STATEMENTS = {
    "README.md": 1,
    "apps/aus-accounting-mcp/README.md": 1,
    "apps/aus-accounting-mcp/docs/DISCOVERY.md": 2,
    "apps/aus-accounting-mcp/docs/firm-assessment.md": 1,
    "apps/aus-accounting-mcp/mcpb/manifest.json": 3,
    "apps/aus-accounting-mcp/pyproject.toml": 1,
    "apps/aus-accounting-mcp/scripts/publish-github-about.sh": 1,
    "apps/aus-accounting-mcp/server.json": 1,
}
COUNT = re.compile(r"\b(\d+) (?:bounded tax and super worksheets|tax and super worksheet kinds"
                   r"|worksheet kinds|worksheets with established scope)")


def stated_counts(root: Path) -> dict[str, list[int]]:
    """Each public text's worksheet counts, refusing a text that states them more or less often."""
    stated = {}
    for name, times in COUNT_STATEMENTS.items():
        found = [int(count) for count in COUNT.findall((root / name).read_text(encoding="utf-8"))]
        if len(found) != times:
            raise ValueError(f"{name} states a worksheet count {len(found)} times, not {times}")
        stated[name] = found
    return stated


def check_counts(stated: dict[str, list[int]], served: int) -> None:
    """Refuse any public text whose count differs from the kinds the executable serves."""
    wrong = sorted(name for name, counts in stated.items() if set(counts) != {served})
    if wrong:
        raise ValueError(f"the executable serves {served} worksheet kinds; {wrong} state otherwise")


def _digests(folder: Path) -> dict[str, str]:
    return {
        path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in folder.glob("*.json")
    }


def check_records(installed: Path, reviewed: Path) -> int:
    """How many records the wheel holds, refusing any difference from the reviewed dataset."""
    held, wanted = _digests(installed), _digests(reviewed)
    if not wanted or held != wanted:
        names = held.keys() | wanted.keys()
        differ = sorted(name for name in names if held.get(name) != wanted.get(name))
        raise ValueError(
            f"the wheel's rate records differ from {reviewed}: {len(wanted)} reviewed, "
            f"{len(held)} installed, differing {differ}"
        )
    return len(held)


def check_payday_gic(installed: Path, canonical: Path) -> str:
    """Verify the wheel's Payday Super GIC table matches the canonical table and return its end."""
    if not canonical.is_file():
        raise ValueError(f"canonical Payday Super GIC table not found: {canonical}")
    if not installed.is_file():
        raise ValueError(f"installed Payday Super GIC table not found: {installed}")
    installed_text = installed.read_text(encoding="utf-8")
    canonical_text = canonical.read_text(encoding="utf-8")
    if (
        hashlib.sha256(installed_text.encode("utf-8")).hexdigest()
        != hashlib.sha256(canonical_text.encode("utf-8")).hexdigest()
    ):
        raise ValueError(f"the wheel's Payday Super GIC table differs from {canonical}")
    quarters = json.loads(canonical_text)["quarters"]
    return str(quarters[-1]["to"])


async def _check_payday_gic() -> str:
    """Verify the installed wheel's Payday Super GIC table, freshness, coverage and bounds."""
    gic_known_until = check_payday_gic(payday.GIC_RATES_FILE, PAYDAY_GIC_TABLE)
    gic_after = (date.fromisoformat(gic_known_until) + timedelta(days=1)).isoformat()
    coverage = json.loads(
        list(await server.mcp.read_resource("aus-accounting://payday-coverage"))[0].content
    )
    if coverage["gic"]["known_until"] != gic_known_until:
        raise ValueError(
            f"payday-coverage known_until {coverage['gic']['known_until']} != {gic_known_until}"
        )
    freshness = (await server.mcp.call_tool(
        "get_data_freshness", {"tool": "calc_payday_super_deadline", "as_at": gic_known_until}
    )).structured_content
    gic_dataset = next(d for d in freshness["datasets"] if d["dataset"] == "payday_gic_rates")
    if (
        gic_dataset["effective_periods"][-1]["end"] != gic_known_until
        or gic_dataset["as_at_status"] != "INSIDE_RECORDED_PERIOD"
    ):
        raise ValueError(
            f"get_data_freshness payday_gic_rates disagrees with {gic_known_until}: {gic_dataset}"
        )
    late_qe = (date.fromisoformat(gic_known_until) - timedelta(days=20)).isoformat()
    inside = (await server.mcp.call_tool(
        "calc_payday_super_deadline",
        {"qe_day": late_qe, "sg_amount": "1500.00", "as_at": gic_known_until},
    )).structured_content
    if not inside or inside["result"]["notional_earnings"] is None:
        raise ValueError(f"expected notional earnings on {gic_known_until}: {inside}")
    outside = (await server.mcp.call_tool(
        "calc_payday_super_deadline",
        {"qe_day": late_qe, "sg_amount": "1500.00", "as_at": gic_after},
    )).structured_content
    if not outside or outside["result"]["notional_earnings"] is not None:
        raise ValueError(f"expected no notional earnings past {gic_known_until}: {outside}")
    return gic_known_until


async def check() -> None:
    if "site-packages" not in Path(server.__file__).resolve().parts:
        raise ValueError("run with non-editable installed wheels outside the source tree")
    if tax.reported_version() != tax.CALCULATORS_VERSION:
        raise ValueError(f"install {tax.CALCULATORS} {tax.CALCULATORS_VERSION}: {tax.INSTALL}")
    requirements = set(importlib.metadata.requires("aus-accounting-mcp") or [])
    versions = {name: importlib.metadata.version(name) for name in ENGINES}
    for name, version in versions.items():
        if f"{name}=={version}" not in requirements:
            raise ValueError(f"installed {name} does not match the facade's exact pin")
    contents = list(await server.mcp.read_resource("aus-accounting://scope"))
    catalogue = json.loads(contents[0].content)["calculation_worksheets"]
    worksheets = {command.replace("-", "_") for command in tax.commands()
                  if command not in tax.NOT_WORKSHEETS}
    if not catalogue or catalogue.keys() != worksheets:
        raise ValueError("candidate does not expose every worksheet the executable offers")
    check_counts(stated_counts(REPOSITORY), len(catalogue))
    for kind, entry in catalogue.items():
        # Each example is dated in one of the kind's periods.
        facts = entry["example"]["facts"]
        result = await server.mcp.call_tool("calculate_tax_worksheet", {"facts": facts})
        if result.is_error or not isinstance(result.structured_content, dict):
            raise ValueError(f"{kind} did not return structured calculation evidence")
        data = result.structured_content
        if data["calculation"] != kind or not data["warnings"]:
            raise ValueError(f"{kind} lost its calculation identity or warnings")
        if data["engine_version"] != tax.CALCULATORS_VERSION:
            raise ValueError(f"{kind} reported another engine's version")
    records = check_records(reviewed_rates.RECORDS, REVIEWED_RECORDS)
    gic_known_until = await _check_payday_gic()
    rate = (await server.mcp.call_tool(
        "get_reviewed_rate", {"record_id": "concessional-cap-2026-27", "as_at": "2027-03-01"}
    )).structured_content
    if not rate or rate["status"] != "FOUND" or not rate["record"]["value"]:
        raise ValueError(f"the wheel returned no reviewed rate figure: {rate}")
    print(json.dumps({
        "facade": importlib.metadata.version("aus-accounting-mcp"),
        "engines": {**versions, tax.CALCULATORS: tax.CALCULATORS_VERSION},
        "worksheet_kinds": len(catalogue),
        "example_calls": len(catalogue),
        "reviewed_rate": rate["record"]["id"],
        "rate_records_equal_to_the_dataset": records,
        "payday_gic_known_until": gic_known_until,
        "scope": "Installed wheels and executable; declared exact pins; synthetic examples, "
                 "not tax validation.",
    }, indent=2))


if __name__ == "__main__":
    asyncio.run(check())
