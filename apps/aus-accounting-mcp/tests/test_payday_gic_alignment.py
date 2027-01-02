# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Payday Super bundled GIC table alignment across reviews, freshness and coverage."""

from __future__ import annotations

import asyncio
import importlib.util
import json
from pathlib import Path

import pytest
from paydaysuper.rates import RatesError

from aus_accounting_mcp import cli, freshness, resources
from aus_accounting_mcp.adapters import payday
from aus_accounting_mcp.errors import InputError
from aus_accounting_mcp.server import mcp

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "check_installed_worksheets.py"
SPEC = importlib.util.spec_from_file_location("check_installed_worksheets_gic", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)

# Eight synthetic cases spanning Q2 FY2026-27 (Dec 2026), five points across
# Q3 FY2026-27 (Jan to Mar 2027, 11.93% p.a.) and 1 to 2 April 2027 (Q4
# unannounced, so estimates must be withheld rather than extrapolated).
SYNTHETIC_GIC_CASES = [
    pytest.param(
        {
            "qe_day": "2026-12-03",
            "sg_amount": "1000.00",
            "received": "2026-12-21",
            "matched_amount": "1000.00",
            "as_at": "2026-12-31",
        },
        True,
        "INSIDE_RECORDED_PERIOD",
        id="dec-2026-late",
    ),
    pytest.param(
        {
            "qe_day": "2027-01-04",
            "sg_amount": "1000.00",
            "received": "2027-01-20",
            "matched_amount": "1000.00",
            "as_at": "2027-01-25",
        },
        True,
        "INSIDE_RECORDED_PERIOD",
        id="jan-2027-late",
    ),
    pytest.param(
        {
            "qe_day": "2027-01-14",
            "sg_amount": "800.00",
            "as_at": "2027-02-05",
        },
        True,
        "INSIDE_RECORDED_PERIOD",
        id="jan-feb-2027-unpaid",
    ),
    pytest.param(
        {
            "qe_day": "2027-02-01",
            "sg_amount": "1200.00",
            "received": "2027-02-18",
            "matched_amount": "1200.00",
            "as_at": "2027-02-28",
        },
        True,
        "INSIDE_RECORDED_PERIOD",
        id="feb-2027-late",
    ),
    pytest.param(
        {
            "qe_day": "2027-03-01",
            "sg_amount": "950.00",
            "received": "2027-03-22",
            "matched_amount": "950.00",
            "as_at": "2027-03-31",
        },
        True,
        "INSIDE_RECORDED_PERIOD",
        id="mar-2027-late",
    ),
    pytest.param(
        {
            "qe_day": "2027-03-11",
            "sg_amount": "1500.00",
            "as_at": "2027-03-31",
        },
        True,
        "INSIDE_RECORDED_PERIOD",
        id="mar-31-2027-boundary-unpaid",
    ),
    pytest.param(
        {
            "qe_day": "2027-03-11",
            "sg_amount": "1500.00",
            "as_at": "2027-04-01",
        },
        False,
        "OUTSIDE_RECORDED_PERIOD",
        id="apr-01-2027-unannounced-q4",
    ),
    pytest.param(
        {
            "qe_day": "2027-03-18",
            "sg_amount": "1500.00",
            "received": "2027-04-02",
            "matched_amount": "1500.00",
            "as_at": "2027-04-02",
        },
        False,
        "OUTSIDE_RECORDED_PERIOD",
        id="apr-02-2027-unannounced-q4",
    ),
]


@pytest.mark.parametrize(("arguments", "expects_estimate", "expected_status"), SYNTHETIC_GIC_CASES)
def test_eight_synthetic_payday_cases_match_gic_table_and_freshness(
    arguments: dict[str, str], expects_estimate: bool, expected_status: str
) -> None:
    payload = asyncio.run(
        mcp.call_tool("calc_payday_super_deadline", arguments)
    ).structured_content
    assert isinstance(payload, dict)
    result = payload["result"]
    assert result["verdict"] in {"LATE", "UNPAID"}

    if expects_estimate:
        assert result["notional_earnings"] is not None
        assert result["experimental_sgc_low"] is not None
        assert result["experimental_sgc_high"] is not None
        assert result["uplift"] is not None
    else:
        for field in (
            "notional_earnings",
            "experimental_sgc_low",
            "experimental_sgc_high",
            "uplift",
        ):
            assert result[field] is None, field
        assert any("2027-03-31" in caveat for caveat in result["caveats"])

    report = freshness.data_freshness(
        as_at=arguments["as_at"], tool="calc_payday_super_deadline"
    )
    gic_dataset = next(d for d in report["datasets"] if d["dataset"] == "payday_gic_rates")
    assert gic_dataset["as_at_status"] == expected_status
    assert gic_dataset["effective_periods"][-1]["end"] == "2027-03-31"
    assert "2026-12-11" in gic_dataset["retrieved"]
    assert gic_dataset["provenance"]["table"]["uri"] == payday.GIC_RATES_URI


def test_payday_coverage_and_doctor_report_q3_2026_27_gic(capsys, monkeypatch) -> None:
    coverage = resources.payday_coverage()
    assert coverage["gic"]["known_until"] == "2027-03-31"
    assert "11.93% p.a., checked 2026-12-11" in coverage["gic"]["provenance"]

    for var in (
        "AUS_ACCOUNTING_LIBRARY_ROOT",
        "AUS_ACCOUNTING_CORPUS_ROOT",
        "AUS_ACCOUNTING_RULINGS_ROOT",
    ):
        monkeypatch.delenv(var, raising=False)
    with pytest.raises(SystemExit) as stopped:
        cli.main(["doctor"])
    assert stopped.value.code == 0
    assert "  payday_gic_rates: 2026-04-01 to 2027-03-31\n" in capsys.readouterr().out


@pytest.mark.parametrize(
    "content",
    [
        "[]",
        '{"quarters": "not-a-list"}',
        '{"quarters": [{"from": "2026-04-01", "to": "2026-06-30"}]}',
        '{"quarters": [{"from": 20300101, "to": "2030-03-31", "annual_pct": "10"}]}',
        '{"quarters": [{"from": "2030-01-01", "to": 20300331, "annual_pct": "10"}]}',
        '{"quarters": [{"from": "bad-date", "to": "2026-06-30", "annual_pct": "10.0"}]}',
        '{"quarters": [{"from": "2026-04-01", "to": "2026-06-30", "annual_pct": "NaN"}]}',
        '{"quarters": [{"from": "2026-04-01", "to": "2026-06-30", "annual_pct": "-1.0"}]}',
        '{"quarters": [{"from": "2026-04-01", "to": "2026-06-30", "annual_pct": "101.0"}]}',
        '{"quarters": [{"from": "2026-04-01", "to": "2026-06-30", "annual_pct": "abc"}]}',
    ],
)
def test_malformed_bundled_gic_table_fails_as_input_error(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, content: str
) -> None:
    bad = tmp_path / "gic_rates.json"
    bad.write_text(content, encoding="utf-8")
    monkeypatch.setattr(payday, "GIC_RATES_FILE", bad)

    with pytest.raises(InputError):
        payday.review_contribution(
            qe_day="2026-08-06", sg_amount="120.00", as_at="2026-08-20"
        )


def test_gic_quarters_must_be_objects(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    bad = tmp_path / "gic.json"
    bad.write_text('{"quarters":[null]}', encoding="utf-8")
    monkeypatch.setattr(payday, "GIC_RATES_FILE", bad)
    with pytest.raises(RatesError, match=r"^file:gic\.json: each quarter must be an object$"):
        payday.load_gic()


def test_non_finite_rate_keeps_single_prefix_and_missing_file_raises_rates_error(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    bad = tmp_path / "gic_rates.json"
    bad.write_text(
        '{"quarters": [{"from": "2026-04-01", "to": "2026-06-30", "annual_pct": "Infinity"}]}',
        encoding="utf-8",
    )
    monkeypatch.setattr(payday, "GIC_RATES_FILE", bad)

    with pytest.raises(RatesError) as rate_exc:
        payday.load_gic()
    message = str(rate_exc.value)
    assert message == "file:gic_rates.json: invalid GIC annual_pct 'Infinity'"
    assert "file:gic_rates.json: file:gic_rates.json:" not in message

    with pytest.raises(InputError, match=r"^file:gic_rates\.json: invalid GIC annual_pct"):
        payday.review_contribution(
            qe_day="2026-08-06", sg_amount="120.00", as_at="2026-08-20"
        )

    missing = tmp_path / "missing-gic.json"
    monkeypatch.setattr(payday, "GIC_RATES_FILE", missing)
    with pytest.raises(RatesError, match=r"^file:missing-gic\.json: "):
        payday.load_gic()
    with pytest.raises(InputError, match=r"^file:missing-gic\.json: "):
        payday.review_contribution(
            qe_day="2026-08-06", sg_amount="120.00", as_at="2026-08-20"
        )


def test_unresolved_days_match_the_canonical_calendar() -> None:
    canonical = CHECK.PAYDAY_GIC_TABLE.with_name("business_days.json")
    entries = json.loads(canonical.read_text(encoding="utf-8"))["unresolved_days"]
    assert [
        {"date": day.day.isoformat(), "name": day.name,
         "jurisdictions": list(day.jurisdictions), "reason": reason}
        for day, reason in payday.UNRESOLVED_DAYS
    ] == [{key: entry[key] for key in ("date", "name", "jurisdictions", "reason")}
          for entry in entries]


def test_installed_check_payday_gic_guard(tmp_path: Path) -> None:
    assert CHECK.check_payday_gic(payday.GIC_RATES_FILE, CHECK.PAYDAY_GIC_TABLE) == "2027-03-31"

    canonical = tmp_path / "canonical.json"
    installed = tmp_path / "installed.json"
    sample = json.dumps({"quarters": [{"from": "2027-01-01", "to": "2027-03-31"}]})
    canonical.write_text(sample, encoding="utf-8")
    installed.write_text(sample, encoding="utf-8")
    assert CHECK.check_payday_gic(installed, canonical) == "2027-03-31"

    installed.write_text('{"quarters": []}', encoding="utf-8")
    with pytest.raises(ValueError, match="differs from"):
        CHECK.check_payday_gic(installed, canonical)

    installed.unlink()
    with pytest.raises(ValueError, match="installed Payday Super GIC table not found"):
        CHECK.check_payday_gic(installed, canonical)

    canonical.unlink()
    with pytest.raises(ValueError, match="canonical Payday Super GIC table not found"):
        CHECK.check_payday_gic(installed, canonical)
