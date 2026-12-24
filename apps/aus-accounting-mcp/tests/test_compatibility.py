# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

from __future__ import annotations

import asyncio
import importlib.metadata
import json
import tomllib
from pathlib import Path

from atobenchmark.dataset import load
from div7aloan import __version__ as DIV7A_VERSION
from paydaysuper import LAW_CONTENT_DATE

from aus_accounting_mcp.adapters import tax
from aus_accounting_mcp.server import mcp

CANONICAL_REPOSITORY = "https://github.com/ryanduguid/australian-accounting"


def _call(name: str, arguments: dict[str, str]) -> dict[str, object]:
    result = asyncio.run(mcp.call_tool(name, arguments))
    assert isinstance(result.structured_content, dict)
    return result.structured_content


def test_compatibility_record_names_the_release_and_the_engines_it_links() -> None:
    root = Path(__file__).resolve().parents[1]
    record = json.loads((root / "compatibility.json").read_text(encoding="utf-8"))
    cargo = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    assert record["schema_version"] == 1
    version = cargo["package"]["version"]
    assert record["server"] == {
        "distribution": "aus-accounting-mcp",
        "version": version,
        "repository": CANONICAL_REPOSITORY,
        "pypi": f"https://pypi.org/project/aus-accounting-mcp/{version}/",
        "registry_identity": "io.github.ryanduguid/aus-accounting",
        "registry": (
            "https://registry.modelcontextprotocol.io/v0.1/servers/"
            f"io.github.ryanduguid%2Faus-accounting/versions/{version}"
        ),
        "release": f"{CANONICAL_REPOSITORY}/releases/tag/aus-accounting-mcp/v{version}",
    }
    assert [engine["distribution"] for engine in record["engines"]] == [
        "ato-benchmark-compare",
        "div7a-loan-review",
        "payday-super-checker",
        "australian-tax-calculators",
        "gst-review",
        "lodgment-calendar",
    ]
    for engine in record["engines"]:
        name, engine_version = engine["distribution"], engine["version"]
        assert cargo["dependencies"][name]["version"] == f"={engine_version}"
        assert engine == {
            "distribution": name,
            "version": engine_version,
            "repository": f"{CANONICAL_REPOSITORY}/tree/main/packages/{name}",
            "release": f"{CANONICAL_REPOSITORY}/releases/tag/{name}/v{engine_version}",
        }
    assert "law_content_date" not in json.dumps(record)
    assert '"source"' not in json.dumps(record)


def test_the_python_server_reports_its_installed_engines() -> None:
    root = Path(__file__).resolve().parents[1]
    distribution = "aus-accounting-mcp"
    project = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))["project"]
    assert importlib.metadata.version(distribution) == project["version"]
    requirements = set(importlib.metadata.requires(distribution) or [])
    major, minor, _patch = tax.CALCULATORS_VERSION.split(".")
    assert (
        f"{tax.CALCULATORS}>={tax.CALCULATORS_VERSION},<{major}.{int(minor) + 1}; "
        "(sys_platform == 'win32' and platform_machine == 'AMD64') or "
        "(sys_platform == 'linux' and platform_machine == 'x86_64')"
    ) in project["dependencies"]
    assert len(tax.RELEASED_DIGESTS) == 2
    for digest in tax.RELEASED_DIGESTS:
        assert len(digest) == 64 and bytes.fromhex(digest).hex() == digest
    version_file = root.parents[1] / "packages" / tax.CALCULATORS / "VERSION"
    assert tax._accepts(version_file.read_text(encoding="utf-8").strip())
    # The workspace can be ahead of the published pins, so hold only the pins themselves.
    pins = [entry for entry in project["dependencies"] if "==" in entry.split(";")[0]]
    assert len(pins) == 5
    assert requirements.issuperset(pins)
    runtime_versions = {
        name: importlib.metadata.version(name) for name in (pin.split("==")[0] for pin in pins)
    }
    benchmark = _call(
        "list_ato_benchmark_industries",
        {"search": "baker"},
    )
    payday = _call(
        "calc_payday_super_deadline",
        {
            "qe_day": "2026-08-06",
            "sg_amount": "800.00",
            "received": "2026-08-10",
            "as_at": "2026-08-21",
        },
    )
    div7a = _call("get_div7a_benchmark_rate", {"year_of_income": "2025-26"})
    assert benchmark["engine"] == "ato-benchmark-compare"
    assert benchmark["engine_version"] == runtime_versions["ato-benchmark-compare"]
    assert benchmark["source"] == dict(load().source)
    assert payday["engine"] == "payday-super-checker"
    assert payday["engine_version"] == runtime_versions["payday-super-checker"]
    assert payday["law_content_date"] == LAW_CONTENT_DATE
    assert div7a["engine"] == "div7a-loan-review"
    assert div7a["engine_version"] == DIV7A_VERSION == runtime_versions["div7a-loan-review"]
