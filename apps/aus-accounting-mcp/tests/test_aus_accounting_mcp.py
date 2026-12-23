# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

import asyncio
import base64
import hashlib
import importlib
import json
import re
import shlex
import tomllib
from decimal import Decimal
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlparse
from xml.etree import ElementTree

import pytest
from atobenchmark.mapping import BUCKETS
from atobenchmark.ratios import compute

from aus_accounting_mcp.server import (
    calc_payday_super_deadline,
    generate_synthetic_sbr_fixture,
    get_ato_benchmarks,
    list_ato_benchmark_industries,
    mcp,
    refuse_div7a,
)
from repository_root import repository_root

CANONICAL_REPOSITORY = "https://github.com/ryanduguid/australian-accounting"
# The release candidate is the version in pyproject.toml. The tests below hold
# every other release surface to it, so a version bump edits no test.
VERSION = tomllib.loads(
    (Path(__file__).resolve().parents[1] / "pyproject.toml").read_text(encoding="utf-8")
)["project"]["version"]


def test_proof_package_surface_is_versioned_and_keeps_stdio_separate() -> None:
    root = Path(__file__).resolve().parents[1]
    project = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))["project"]
    assert project["name"] == "aus-accounting-mcp"
    assert re.fullmatch(r"\d+\.\d+\.\d+", project["version"])
    assert project["scripts"] == {
        "aus-accounting-mcp": "aus_accounting_mcp.cli:main",
        "aus-accounting-mcp-demo": "aus_accounting_mcp.demo:main",
    }


def test_pypi_facets_are_declared_without_contradicting_the_licence_field() -> None:
    root = Path(__file__).resolve().parents[1]
    project = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))["project"]
    classifiers = project["classifiers"]

    # Every Python this package declares support for is a facet a searcher can
    # filter on, so the floor in requires-python has to appear among them.
    assert "Programming Language :: Python :: 3.14" in classifiers
    assert project["requires-python"] == ">=3.14"
    assert "Intended Audience :: Financial and Insurance Industry" in classifiers
    assert "Topic :: Office/Business :: Financial :: Accounting" in classifiers

    # PEP 639: the SPDX license expression replaces the licence classifier, and
    # a distribution carrying both is rejected at build or upload.
    assert project["license"] == "AGPL-3.0-or-later"
    assert not [entry for entry in classifiers if entry.startswith("License ::")]

    # "Typed" is a claim about a shipped py.typed marker, and this distribution
    # ships none. It is a server to run, not a library to import against.
    assert "Typing :: Typed" not in classifiers
    assert not list(root.joinpath("aus_accounting_mcp").glob("py.typed"))


def test_github_about_copy_matches_the_script_that_applies_it() -> None:
    # docs/DISCOVERY.md is the source of truth and the script is what writes it
    # to GitHub, so the 2 drifting apart would leave the documented copy
    # unreachable. The live About is checked by hand and its drift is recorded
    # in DISCOVERY.md; nothing here reads or sets it.
    root = Path(__file__).resolve().parents[1]
    discovery = (root / "docs" / "DISCOVERY.md").read_text(encoding="utf-8")
    script = (root / "scripts" / "publish-github-about.sh").read_text(encoding="utf-8")

    description = re.search(r'^DESCRIPTION="(.+)"$', script, flags=re.MULTILINE)
    assert description is not None
    assert description.group(1) in discovery

    # The one wording rule this copy carries: Division 7A is limited, and saying
    # otherwise claims a scope the engine refuses.
    assert "limited Division 7A loan reviews" in description.group(1)

    topics = re.search(r"^TOPICS=\(\n(.*?)^\)$", script, flags=re.MULTILINE | re.DOTALL)
    assert topics is not None
    for topic in topics.group(1).split():
        assert topic in discovery, topic
    assert "division-7a" in topics.group(1).split()


def test_build_backend_is_exactly_pinned_for_reproducible_wheels() -> None:
    root = Path(__file__).resolve().parents[1]
    build_system = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))[
        "build-system"
    ]

    # An exact pin is what makes the wheel reproducible. Which version it names
    # is reviewed in the pyproject diff of the bump that changes it, so freezing
    # the number here only fails every upgrade against a stale literal.
    assert set(build_system) == {"build-backend", "requires"}
    assert build_system["build-backend"] == "setuptools.build_meta"
    assert len(build_system["requires"]) == 1
    assert re.fullmatch(r"setuptools==\d+(?:\.\d+)+", build_system["requires"][0])


# Root workflows named ci-<component>.yml or release-<component>.yml belong to the
# other components of this repository; every remaining root workflow is this
# application's, so the single-publisher guard below still covers every file that
# could publish this package.
OTHER_COMPONENT_WORKFLOW = re.compile(
    r"(?:ci|release)-(?!aus-accounting-mcp\.ya?ml$)[a-z0-9-]+\.ya?ml"
)


def _workflow_sources(root: Path) -> dict[str, str]:
    workflow_dir = root / ".github" / "workflows"
    return {
        path.name: path.read_text(encoding="utf-8")
        for path in sorted(workflow_dir.iterdir())
        if path.is_file()
        and path.suffix in {".yml", ".yaml"}
        and OTHER_COMPONENT_WORKFLOW.fullmatch(path.name) is None
    }


def _yaml_mapping_lines(source: str) -> list[str]:
    mapping_lines: list[str] = []
    block_scalar_indent: int | None = None
    block_scalar = re.compile(r"^\s*(?:-\s+)?[^:#][^:]*:\s*[|>][+-]?\s*(?:#.*)?$")

    for line in source.splitlines():
        stripped = line.strip()
        indent = len(line) - len(line.lstrip(" "))
        if block_scalar_indent is not None:
            if not stripped or indent > block_scalar_indent:
                continue
            block_scalar_indent = None

        if not stripped or stripped.startswith("#"):
            continue
        mapping_line = line.split(" #", 1)[0].rstrip()
        mapping_lines.append(mapping_line)
        if block_scalar.fullmatch(line):
            block_scalar_indent = indent

    return mapping_lines


def _workflow_jobs(source: str) -> dict[str, str]:
    jobs: dict[str, str] = {}
    current_name: str | None = None
    current_lines: list[str] = []
    in_jobs = False

    for line in source.splitlines():
        if not in_jobs:
            if re.fullmatch(r"jobs:\s*(?:#.*)?", line):
                in_jobs = True
            continue

        stripped = line.strip()
        indent = len(line) - len(line.lstrip(" "))
        if stripped and not stripped.startswith("#") and indent == 0:
            break

        job_header = re.fullmatch(r"  ([A-Za-z0-9_-]+):\s*(?:#.*)?", line)
        if job_header:
            if current_name is not None:
                jobs[current_name] = "\n".join(current_lines)
            current_name = job_header.group(1)
            current_lines = [line]
        elif current_name is not None:
            current_lines.append(line)

    if current_name is not None:
        jobs[current_name] = "\n".join(current_lines)
    return jobs


def _yaml_block(source: str, key: str, indent: int) -> str | None:
    lines = source.splitlines()
    spaces = " " * indent
    header = re.compile(rf"^{spaces}{re.escape(key)}:\s*(?:#.*)?$")
    start = next((index for index, line in enumerate(lines) if header.fullmatch(line)), None)
    if start is None:
        return None

    end = len(lines)
    for index in range(start + 1, len(lines)):
        line = lines[index]
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        line_indent = len(line) - len(line.lstrip(" "))
        if line_indent <= indent:
            end = index
            break
    return "\n".join(lines[start:end])


def _pypi_publisher_uses(workflows: dict[str, str]) -> list[tuple[str, str]]:
    action = re.compile(
        r"^\s*(?:-\s+)?uses:\s*['\"]?"
        r"pypa/gh-action-pypi-publish@[^'\"\s#]+['\"]?$",
        re.IGNORECASE,
    )
    uses: list[tuple[str, str]] = []
    for filename, source in sorted(workflows.items()):
        # _workflow_jobs only reads a job header at exactly 2 spaces, so a workflow
        # indenting its jobs any other way yielded no jobs and its publisher step was
        # invisible to the single-publisher guard. Count the declarations in the file
        # as well, and fail loudly when a job is not parsed.
        declared = [line for line in _yaml_mapping_lines(source) if action.fullmatch(line)]
        before = len(uses)
        for job_name, job in _workflow_jobs(source).items():
            uses.extend(
                (filename, job_name) for line in _yaml_mapping_lines(job) if action.fullmatch(line)
            )
        assert len(uses) - before == len(declared), (
            f"{filename} declares a publisher step outside any parsed job"
        )
    return uses


def _assert_registered_pypi_publisher(workflows: dict[str, str]) -> None:
    release = workflows["release-aus-accounting-mcp.yml"]
    release_jobs = _workflow_jobs(release)

    assert "workflow_dispatch:" not in release
    assert '  push:\n    tags: ["aus-accounting-mcp/v*"]' in release
    release_job = release_jobs.get("release")
    assert release_job is not None
    release_mapping = "\n".join(_yaml_mapping_lines(release_job))
    assert (
        re.search(
            r"(?m)^    uses:\s*"
            r"ryanduguid/release-policy/\.github/workflows/release-python\.yml@",
            release_mapping,
        )
        is not None
    )
    assert re.search(r"(?m)^      upload-dist-artifact:\s*true\s*$", release_mapping), (
        "release job must upload the attested distribution for the pypi job"
    )

    publisher_uses = _pypi_publisher_uses(workflows)
    assert len(publisher_uses) == 1, (
        "expected exactly one pypa/gh-action-pypi-publish use across every workflow, "
        f"found {publisher_uses}"
    )
    publisher_file, publisher_job_name = publisher_uses[0]
    assert (publisher_file, publisher_job_name) == ("release-aus-accounting-mcp.yml", "pypi"), (
        "publishing job must be the release workflow's pypi job"
    )

    publisher_job = release_jobs[publisher_job_name]
    publisher_mapping = "\n".join(_yaml_mapping_lines(publisher_job))
    assert re.search(r"(?m)^    needs:\s*release\s*$", publisher_mapping), (
        "publishing job must run after the attested release"
    )
    environment = _yaml_block(publisher_job, "environment", 4)
    assert environment is not None and re.search(
        r"(?m)^      name:\s*pypi-aus-accounting-mcp\s*$", environment
    ), "publishing job must select the pypi-aus-accounting-mcp environment"

    permissions = _yaml_block(publisher_job, "permissions", 4)
    assert permissions is not None, "publishing job must declare job permissions"
    assert re.search(r"(?m)^      id-token:\s*write\s*(?:#.*)?$", permissions), (
        "publishing job permissions must grant id-token: write"
    )
    assert "artifact-ids: ${{ needs.release.outputs.dist-id }}" in publisher_mapping, (
        "publishing job must download only the distribution the release job attested"
    )
    assert ". policy/scripts/gates.sh" in publisher_job, (
        "publishing job must load the pinned release-policy gate helpers"
    )
    assert '"$RELEASE_POLICY" python-release verify-candidate' in publisher_job, (
        "publishing job must verify the candidate before upload"
    )
    assert "python -m build" not in publisher_job, (
        "publishing job must not rebuild the distribution"
    )


def _valid_pypi_workflow_fixture() -> dict[str, str]:
    return {
        "release-aus-accounting-mcp.yml": """\
name: Release
on:
  push:
    tags: ["aus-accounting-mcp/v*"]
jobs:
  release:
    uses: ryanduguid/release-policy/.github/workflows/release-python.yml@abc123
    with:
      source-directory: apps/aus-accounting-mcp
      upload-dist-artifact: true
  pypi:
    needs: release
    runs-on: ubuntu-latest
    environment:
      name: pypi-aus-accounting-mcp
    permissions:
      id-token: write
    steps:
      - uses: actions/download-artifact@abc123
        with:
          artifact-ids: ${{ needs.release.outputs.dist-id }}
          path: candidate
      - run: |
          . policy/scripts/gates.sh
          RELEASE_POLICY="$(release_policy_bin)"
          "$RELEASE_POLICY" python-release verify-candidate
      - name: Publish
        uses: pypa/gh-action-pypi-publish@abc123
""",
    }


def test_inlined_simulators_are_gone() -> None:
    for name in (
        "aus_accounting_mcp.engines.paydaysuper_sim",
        "aus_accounting_mcp.engines.benchmarks",
        "aus_accounting_mcp.engines.div7a",
    ):
        with pytest.raises(ModuleNotFoundError):
            importlib.import_module(name)


def test_payday_on_time_uses_payday_super_checker() -> None:
    payload = calc_payday_super_deadline(
        qe_day="2026-08-06",
        sg_amount="800.00",
        remitted="2026-08-07",
        received="2026-08-10",
        matched_amount="800.00",
        as_at="2026-08-21",
    )
    assert payload["ok"] is True
    assert payload["engine"] == "payday-super-checker"
    assert payload["law_content_date"] == "2026-08-15"
    assert payload["result"]["verdict"] == "ON_TIME"
    assert payload["result"]["experimental_sgc_high"] is None
    assert "clearing-house latency" in payload["disclaimer"]


def test_payday_without_fund_receipt_is_at_risk() -> None:
    payload = calc_payday_super_deadline(
        qe_day="2026-08-06",
        sg_amount="800.00",
        remitted="2026-08-07",
        as_at="2026-08-21",
    )
    assert payload["result"]["verdict"] == "AT_RISK"
    assert any("receipt by the fund" in c for c in payload["result"]["caveats"])


def test_payday_pre_regime_is_refused() -> None:
    with pytest.raises(ValueError, match="1 Jul 2026"):
        calc_payday_super_deadline(
            qe_day="2026-06-15",
            sg_amount="800.00",
            received="2026-06-20",
            as_at="2026-08-21",
        )


def test_payday_transition_period_cannot_be_confirmed_by_the_mcp() -> None:
    with pytest.raises(ValueError, match="this MCP cannot confirm"):
        calc_payday_super_deadline(
            qe_day="2026-07-09",
            sg_amount="800.00",
            received="2026-07-15",
            as_at="2026-08-10",
        )


def test_payday_rejects_non_decimal_amounts() -> None:
    with pytest.raises(ValueError, match="sg_amount"):
        calc_payday_super_deadline(
            qe_day="2026-08-06",
            sg_amount="nope",
            received="2026-08-10",
            as_at="2026-08-21",
        )


def test_ato_benchmarks_use_shipped_dataset() -> None:
    listed = list_ato_benchmark_industries(search="baker")
    assert listed["ok"] is True
    assert listed["engine"] == "ato-benchmark-compare"
    assert any(item["name"] == "Bakeries and hot bread shops" for item in listed["industries"])

    payload = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        # An explicit zero is evidence, so the ATO turnover rule is settled and
        # the ratios are definite. Omitting it is what makes them not_supplied.
        other_income="0",
        cost_of_sales="270000.00",
        cost_of_sales_labour="0",
        other_expense="437000.00",
        salary_wages="120000.00",
        contractor_commission="0",
        rent="40000.00",
        motor_vehicle="8000.00",
        associated_persons="0",
        w1="120000.00",
    )
    assert payload["ok"] is True
    assert payload["business_type"] == "Bakeries and hot bread shops"
    assert payload["complete_buckets"] is True
    assert payload["source"]["publisher"]
    assert payload["turnover"] == "850000.00"
    assert payload["turnover_basis"] == "sales of goods and services"
    statuses = {row["ratio"]: row["status"] for row in payload["ratios"]}
    assert statuses["cost_of_sales_to_turnover"] == "within"


def test_ato_omitted_buckets_are_not_treated_as_zero() -> None:
    payload = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        other_income="0",
        cost_of_sales="270000.00",
    )
    statuses = {row["ratio"]: row["status"] for row in payload["ratios"]}
    # other_income is supplied as an evidenced zero so that the denominator is
    # settled and this test keeps isolating its own subject: a supplied bucket
    # produces a ratio, an omitted one does not. Withholding every ratio when
    # other_income is omitted is covered by the other_income tests below.
    assert statuses["cost_of_sales_to_turnover"] == "within"
    assert statuses["rent_to_turnover"] == "not_supplied"
    assert statuses["total_expenses_to_turnover"] == "not_supplied"
    assert "rent" in payload["omitted_buckets"]
    assert payload["complete_buckets"] is False
    # An omitted bucket reached the engine as a zero, so its total and the
    # figures asserted below are reported as unknown rather than as amounts.
    assert payload["bucket_totals"]["rent"] is None
    assert payload["figures"]["total_expenses"] is None
    assert payload["figures"]["total_expenses_for_ratio"] is None
    assert payload["figures"]["labour"] is None
    assert payload["figures"]["payments_to_associated_persons"] is None
    # A supplied bucket is still evidenced, and an explicit zero for other income
    # settles the income side, so the denominator and the figures behind it stay
    # definite. Omitting it is covered by the other_income tests below.
    assert payload["bucket_totals"]["cost_of_sales"] == "270000.00"
    assert payload["figures"]["cost_of_sales_for_ratio"] == "270000.00"
    assert payload["figures"]["total_business_income"] == "850000.00"
    assert payload["figures"]["other_business_income"] == "0"


def _bakery_with_other_income(other_income: str | None) -> dict:
    """Sales of $400,000 against other income of $500,000.

    Other income above sales is exactly what moves the ATO denominator off the
    sales label and onto total business income, so this pair of figures sits on
    either side of the fallback an omitted bucket would hide.
    """
    figures = {
        "industry": "Bakeries and hot bread shops",
        "turnover": "400000.00",
        "cost_of_sales": "120000.00",
        "cost_of_sales_labour": "0",
        "salary_wages": "90000.00",
        "contractor_commission": "0",
        "associated_persons": "0",
        "rent": "30000.00",
        "motor_vehicle": "6000.00",
        "other_expense": "100000.00",
    }
    if other_income is not None:
        figures["other_income"] = other_income
    return get_ato_benchmarks(**figures)


def test_ato_other_income_can_move_the_turnover_band() -> None:
    # test_ato_omitted_other_income_withholds_every_ratio shows the denominator
    # moving a ratio within one band. It also moves the band itself, and with it
    # the published ATO range a business is judged against, which is why a
    # withheld row cannot carry a benchmark range either. Here the same expenses
    # sit above the range on one denominator and below it on the other.
    nil = _bakery_with_other_income("0")
    assert nil["turnover"] == "400000.00"
    assert nil["turnover_basis"] == "sales of goods and services"
    assert nil["turnover_band"]["band"] == "low"
    nil_rows = {row["ratio"]: row for row in nil["ratios"]}
    assert nil_rows["cost_of_sales_to_turnover"]["value"] == "0.3000"
    assert nil_rows["total_expenses_to_turnover"]["status"] == "above"

    crossed = _bakery_with_other_income("500000.00")
    assert crossed["turnover"] == "900000.00"
    assert crossed["turnover_basis"] == "total business income"
    assert crossed["turnover_band"]["band"] == "high"
    crossed_rows = {row["ratio"]: row for row in crossed["ratios"]}
    assert crossed_rows["cost_of_sales_to_turnover"]["value"] == "0.1333"
    # Same expenses, opposite finding against the ATO range.
    assert crossed_rows["total_expenses_to_turnover"]["status"] == "below"
    assert (
        crossed_rows["total_expenses_to_turnover"]["benchmark_min"]
        != nil_rows["total_expenses_to_turnover"]["benchmark_min"]
    )


def test_ato_omitted_other_income_withholds_the_turnover_band_and_ranges() -> None:
    # test_ato_omitted_other_income_withholds_every_ratio covers the ratios.
    # This covers everything else the same denominator decides, which would
    # otherwise be published as definite beside those not_supplied rows.
    payload = _bakery_with_other_income(None)
    assert payload["turnover"] is None
    assert payload["turnover_basis"] is None
    assert payload["turnover_band"] is None
    assert payload["figures"]["total_business_income"] is None
    assert payload["figures"]["other_business_income"] is None
    for row in payload["ratios"]:
        assert row["status"] == "not_supplied", row["ratio"]
        assert row["value"] is None
        assert row["percent"] is None
        # The range belongs to a turnover band that was never established.
        assert row["benchmark_min"] is None
        assert row["benchmark_max"] is None
    assert "other_income" in payload["omitted_buckets"]
    assert any("are withheld for the same reason" in note for note in payload["notes"])
    # The buckets the operator did supply are still reported as supplied.
    assert payload["figures"]["sales_of_goods_and_services"] == "400000.00"
    assert payload["bucket_totals"]["cost_of_sales"] == "120000.00"
    assert payload["complete_buckets"] is True


def test_ato_omitted_other_income_withholds_notes_that_quote_turnover() -> None:
    # Sales below the lowest published band make the engine conclude, from a
    # denominator it was handed rather than given, that the ATO benchmarks do
    # not apply to this business at all. Nulling the structured fields while
    # publishing that sentence would leave the same unevidenced denominator in
    # prose, so the note is withheld with them.
    figures = {
        "industry": "Bakeries and hot bread shops",
        "turnover": "50000.00",
        "cost_of_sales": "15000.00",
    }
    omitted = get_ato_benchmarks(**figures)
    assert not any("50,000.00" in note for note in omitted["notes"])
    assert not any("do not apply" in note for note in omitted["notes"])
    assert any("are withheld for the same reason" in note for note in omitted["notes"])

    # It would have been the wrong conclusion. The same expenses with the bucket
    # supplied put this business inside a published band.
    supplied = get_ato_benchmarks(**figures, other_income="500000.00")
    assert supplied["turnover"] == "550000.00"
    assert supplied["turnover_band"]["band"] == "medium"

    # An evidenced nil keeps the engine's note, because there the figure it
    # quotes is one the operator established.
    nil = get_ato_benchmarks(**figures, other_income="0")
    assert nil["turnover_band"] is None
    assert any("below the lowest published range" in note for note in nil["notes"])


def test_ato_w1_without_associated_persons_is_not_supplied() -> None:
    # The engine computes labour as W1 less payments to associated persons plus
    # contractor commission, so an omitted associates bucket taints the ratio.
    payload = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        # Supplied so the labour rule is what decides this ratio, not the
        # separate other_income gate on the denominator.
        other_income="0",
        salary_wages="120000.00",
        contractor_commission="0",
        cost_of_sales_labour="0",
        w1="200000.00",
    )
    statuses = {row["ratio"]: row["status"] for row in payload["ratios"]}
    assert statuses["labour_to_turnover"] == "not_supplied"


def test_ato_w1_does_not_substitute_for_salary_wages() -> None:
    # The engine takes the greater of W1 and the rebuilt salary and wages label,
    # so with salary_wages omitted nobody knows which side wins and the labour it
    # returns is only a lower bound. Publishing that as an amount would contradict
    # the same payload, which reports the salary_wages bucket as unknown.
    payload = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        contractor_commission="0",
        cost_of_sales_labour="0",
        associated_persons="0",
        w1="200000.00",
    )
    assert payload["bucket_totals"]["salary_wages"] is None
    assert payload["figures"]["labour"] is None
    statuses = {row["ratio"]: row["status"] for row in payload["ratios"]}
    assert statuses["labour_to_turnover"] == "not_supplied"


def _bakery_with_w1(**buckets: str) -> dict:
    """W1 of $200,000 against a salary and wages label built from the buckets passed.

    other_income is an evidenced zero so the denominator is settled and these
    tests isolate the labour buckets, which are their subject.
    """
    figures = {
        "industry": "Bakeries and hot bread shops",
        "turnover": "850000.00",
        "other_income": "0",
        "w1": "200000.00",
    }
    figures.update(buckets)
    return get_ato_benchmarks(**figures)


def test_engine_declares_every_fact_its_labour_check_quotes() -> None:
    # The guard the facade rests on. It withholds nothing of its own now: it
    # hands the engine the fields the operator supplied and the engine withholds
    # each note and check whose declared facts are not among them. That is only
    # as good as the declarations, and w1_used_for_labour is the check that
    # carried the known defect. It states the reconstructed salary and wages
    # label as a definite amount and concludes that W1 is the figure used in the
    # labour ratio. The label is the mapped salary and wages plus cost of sales
    # labour plus payments to associates, so a declaration missing any of those
    # 3, or W1 itself, would put that sentence back beside a bucket the same
    # payload reports as unknown. This fails if the engine ever narrows it.
    totals = {bucket: Decimal("0") for bucket in BUCKETS}
    totals.update({"turnover": Decimal("850000"), "salary_wages": Decimal("1")})
    labour_checks = [
        detail
        for detail in compute(totals, Decimal("200000")).warning_details
        if detail.code == "w1_used_for_labour"
    ]

    assert len(labour_checks) == 1
    assert labour_checks[0].required_fields == frozenset(
        {"w1", "salary_wages", "cost_of_sales_labour", "associated_persons"}
    )


def test_ato_omitted_salary_wages_withholds_checks_that_quote_the_label() -> None:
    # The engine's checks quote the figures it was handed. Where W1 beats the
    # rebuilt salary and wages label it states that label as a definite amount
    # and concludes from it that W1 is the figure used in the labour ratio. That
    # is the same unevidenced bucket the payload reports as unknown 2 keys
    # away, carried in prose, so it is withheld with the figures.
    omitted = _bakery_with_w1(
        contractor_commission="0", cost_of_sales_labour="0", associated_persons="0"
    )
    assert omitted["bucket_totals"]["salary_wages"] is None
    assert omitted["figures"]["labour"] is None
    assert not any("salary and wages label" in check for check in omitted["checks_to_make"])
    assert not any("is used in the labour ratio" in check for check in omitted["checks_to_make"])
    # Withheld rather than silently dropped.
    assert any("check(s) to make were withheld" in note for note in omitted["notes"])

    # The omission reverses the check rather than moving the amount it quotes.
    # $500,000 of salary and wages puts the label above W1 and the engine does
    # not raise it at all, so publishing it above was not a shifted figure.
    supplied = _bakery_with_w1(
        contractor_commission="0",
        cost_of_sales_labour="0",
        associated_persons="0",
        salary_wages="500000.00",
    )
    assert supplied["bucket_totals"]["salary_wages"] == "500000.00"
    assert not any("salary and wages label" in check for check in supplied["checks_to_make"])

    # With every bucket behind the label evidenced, the check is the engine's to
    # make and is published. Withholding here would withhold a check the figures
    # support, and the other buckets this payload omits do not bear on it.
    evidenced = _bakery_with_w1(
        contractor_commission="0",
        cost_of_sales_labour="0",
        associated_persons="0",
        salary_wages="0",
    )
    assert evidenced["figures"]["labour"] == "200000.00"
    assert any("is used in the labour ratio" in check for check in evidenced["checks_to_make"])
    assert not any("check(s) to make were withheld" in note for note in evidenced["notes"])


def test_ato_a_check_resting_only_on_supplied_buckets_survives_the_withholding() -> None:
    # Withholding is decided per check, on the facts that check declares, not on
    # there being an omitted bucket somewhere in the payload. Three of the checks
    # here rest only on buckets the operator supplied and are the operator's to
    # read; 2 rest on the omitted salary and wages and are withheld.
    #
    # A sign-flipped export is what separates the 2 rules that could produce
    # this. Every amount in play is -500.00: the rent total, the cost of sales
    # labour total, and the salary and wages label the engine rebuilds from the
    # omitted bucket. Withholding a check because it renders the label's amount
    # would eat the 2 negative-bucket checks as well, and then report a reason
    # that was untrue of either.
    payload = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        other_income="0",
        cost_of_sales_labour="-500.00",
        associated_persons="0",
        contractor_commission="0",
        rent="-500.00",
        w1="0",
    )

    assert payload["bucket_totals"]["salary_wages"] is None
    assert payload["bucket_totals"]["rent"] == "-500.00"
    assert payload["bucket_totals"]["cost_of_sales_labour"] == "-500.00"

    # Published: each rests only on a bucket this payload states.
    assert any(
        "The rent total is negative (-500.00)" in check
        for check in payload["checks_to_make"]
    )
    assert any(
        "The cost_of_sales_labour total is negative (-500.00)" in check
        for check in payload["checks_to_make"]
    )
    assert any(
        "No payments to associated persons were mapped" in check
        for check in payload["checks_to_make"]
    )

    # Withheld: only the label check, which is the one resting on the bucket
    # this payload cannot state.
    assert not any("salary and wages label" in check for check in payload["checks_to_make"])
    assert any("1 check(s) to make were withheld" in note for note in payload["notes"])


def test_ato_withholds_every_check_that_states_an_omitted_bucket_as_a_zero() -> None:
    # The labour check was the one the facade knew about. It was not the only
    # one. Both checks here read an omitted bucket's zero as a mapped nil and
    # tell the operator to act on it: one concludes that no wages sit inside
    # cost of sales, the other that no payments to associates were mapped and
    # that the total expenses ratio is raised as a result. Each is stated from
    # the bucket the same payload reports as unknown.
    payload = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        other_income="0",
        cost_of_sales="1000.00",
    )
    assert payload["bucket_totals"]["cost_of_sales_labour"] is None
    assert payload["bucket_totals"]["associated_persons"] is None
    assert not any(
        "No salary and wages were mapped inside cost of sales" in check
        for check in payload["checks_to_make"]
    )
    assert not any(
        "No payments to associated persons were mapped" in check
        for check in payload["checks_to_make"]
    )
    assert any("check(s) to make were withheld" in note for note in payload["notes"])

    # Establishing both buckets as nil is evidence, and both checks are then the
    # engine's to make.
    evidenced = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        other_income="0",
        cost_of_sales="1000.00",
        cost_of_sales_labour="0",
        associated_persons="0",
    )
    assert any(
        "No salary and wages were mapped inside cost of sales" in check
        for check in evidenced["checks_to_make"]
    )
    assert any(
        "No payments to associated persons were mapped" in check
        for check in evidenced["checks_to_make"]
    )


def test_ato_omitted_cost_of_sales_does_not_pick_the_key_ratio() -> None:
    # The ATO's fallback rule reads a nil cost of sales as a reason to judge the
    # business on total expenses instead. An omitted bucket reaches the engine as
    # that same nil, so the fallback fires on a figure nobody established, moves
    # which published range the business is measured against, and says so in a
    # note. Both are withheld, and the key ratio stays the one the ATO publishes
    # for this industry.
    payload = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        other_income="0",
        rent="40000.00",
    )
    assert payload["bucket_totals"]["cost_of_sales"] is None
    assert payload["key_ratio"] == "cost_of_sales_to_turnover"
    assert not any("no cost of sales was mapped" in note for note in payload["notes"])

    # An established nil is evidence, so the fallback and its note are the
    # engine's to make.
    evidenced = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        other_income="0",
        cost_of_sales="0",
        rent="40000.00",
    )
    assert evidenced["key_ratio"] == "total_expenses_to_turnover"
    assert any("no cost of sales was mapped" in note for note in evidenced["notes"])


def test_ato_labour_gate_declines_a_ratio_the_engine_computes_correctly() -> None:
    # The gate is on W1 being supplied, not on W1 winning. Where W1 loses to the
    # label, associates cancel out of the labour figure exactly as they do with
    # no W1 at all, and the engine returns the same amount either way.
    def labour(associated_persons: str) -> str:
        totals = {bucket: Decimal("0") for bucket in BUCKETS}
        totals.update(
            {
                "turnover": Decimal("850000.00"),
                "salary_wages": Decimal("80000"),
                "cost_of_sales_labour": Decimal("50000"),
                "contractor_commission": Decimal("0"),
                "associated_persons": Decimal(associated_persons),
            }
        )
        return str(compute(totals, Decimal("50000")).labour)

    assert labour("0") == labour("50000") == "130000"

    # So this is a ratio the engine computes correctly without the bucket, and
    # the adapter declines it anyway. Which of the two figures wins is decided by
    # the label, and the label cannot be built without associates, so the
    # harmless case is not distinguishable from the tainted one without it.
    payload = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        other_income="0",
        salary_wages="80000.00",
        cost_of_sales_labour="50000.00",
        contractor_commission="0",
        w1="50000.00",
    )
    statuses = {row["ratio"]: row["status"] for row in payload["ratios"]}
    assert statuses["labour_to_turnover"] == "not_supplied"
    assert payload["figures"]["labour"] is None


def test_ato_partial_labour_picture_is_not_supplied() -> None:
    payload = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        other_income="0",
        salary_wages="120000.00",
    )
    statuses = {row["ratio"]: row["status"] for row in payload["ratios"]}
    assert statuses["labour_to_turnover"] == "not_supplied"


def test_ato_complete_labour_picture_is_evidenced() -> None:
    # other_income is supplied so the denominator is established and this test
    # isolates the labour buckets, which are its subject.
    payload = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="850000.00",
        other_income="0",
        salary_wages="120000.00",
        contractor_commission="0",
        cost_of_sales_labour="0",
    )
    rows = {row["ratio"]: row for row in payload["ratios"]}
    assert rows["labour_to_turnover"]["status"] != "not_supplied"
    assert rows["labour_to_turnover"]["value"] is not None


def test_ato_omitted_other_income_withholds_every_ratio() -> None:
    # The ATO rule divides by sales, or by total business income once other
    # income exceeds sales. An omitted other_income reaches the engine as zero,
    # which picks sales, the smallest denominator the rule can select, so every
    # ratio built on it is an upper bound rather than an amount. These same
    # figures read 35.00% "within" against sales and 8.75% "below" once other
    # income of 300000.00 moves the denominator, so publishing either as
    # definite states a verdict the figures do not support.
    omitted = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="100000.00",
        cost_of_sales="35000.00",
    )
    statuses = {row["ratio"]: row["status"] for row in omitted["ratios"]}
    assert set(statuses.values()) == {"not_supplied"}
    assert any("other_business_income was omitted" in note for note in omitted["notes"])

    # Establishing the figure restores the ratio, and the 2 candidate
    # denominators disagree on the verdict.
    against_sales = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="100000.00",
        cost_of_sales="35000.00",
        other_income="0",
    )
    rows = {row["ratio"]: row for row in against_sales["ratios"]}
    assert rows["cost_of_sales_to_turnover"]["status"] == "within"
    assert rows["cost_of_sales_to_turnover"]["percent"] == "35.00%"

    against_total_income = get_ato_benchmarks(
        industry="Bakeries and hot bread shops",
        turnover="100000.00",
        cost_of_sales="35000.00",
        other_income="300000.00",
    )
    rows = {row["ratio"]: row for row in against_total_income["ratios"]}
    assert rows["cost_of_sales_to_turnover"]["status"] == "below"
    assert rows["cost_of_sales_to_turnover"]["percent"] == "8.75%"


def test_ato_refuses_turnover_only() -> None:
    with pytest.raises(ValueError, match="no expense figures"):
        get_ato_benchmarks(industry="Bakeries and hot bread shops", turnover="850000.00")


def test_ato_unknown_industry_is_refused() -> None:
    with pytest.raises(ValueError, match="no ATO business type") as refused:
        get_ato_benchmarks(
            industry="interstellar freight",
            turnover="100000.00",
            cost_of_sales="0",
        )
    # An MCP client cannot run the engine's command line, so the hint names the tool.
    assert "list_ato_benchmark_industries" in str(refused.value)
    assert "ato-benchmark-compare industries" not in str(refused.value)


def test_ato_ambiguous_industry_keeps_the_engine_candidates() -> None:
    with pytest.raises(ValueError, match="matches more than one business type") as refused:
        get_ato_benchmarks(industry="shops", turnover="100000.00", cost_of_sales="0")
    assert "Bakeries and hot bread shops" in str(refused.value)


@pytest.mark.parametrize(
    ("change", "message"),
    [
        ({"year": "1900-01"}, "no dataset for benchmark year"),
        ({"w1": "-1.00"}, "W1 amount cannot be negative"),
    ],
)
def test_ato_engine_errors_reach_the_caller(change: dict, message: str) -> None:
    arguments = {"industry": "Bakeries and hot bread shops", "turnover": "100000.00",
                 "cost_of_sales": "0", **change}
    with pytest.raises(ValueError, match=message):
        get_ato_benchmarks(**arguments)


def test_div7a_is_refused() -> None:
    payload = refuse_div7a()
    assert payload["ok"] is False
    assert payload["available"] is False
    assert payload["reviewed_engine"] is True
    assert payload["code"] == "ERR_POLICY_DIV7A_SCOPE_REFUSED"
    assert "unpaid present entitlements" in payload["reason"]


def test_div7a_refusal_is_reachable_without_inventing_loan_facts() -> None:
    # A question this server refuses, such as an unpaid present entitlement or
    # a debt forgiveness, usually comes with no loan facts at all. While legacy
    # inputs were accepted, reaching the refusal invited fabricating a borrower,
    # a lender and a principal, which is the one thing every other tool here is
    # built to stop. The refusal publishes no inputs at all now.
    assert refuse_div7a()["code"] == "ERR_POLICY_DIV7A_SCOPE_REFUSED"
    tool = next(t for t in asyncio.run(mcp.list_tools()) if t.name == "refuse_div7a")
    assert tool.input_schema.get("properties", {}) == {}
    with pytest.raises(TypeError):
        refuse_div7a("Alice", "HoldingCo Pty Ltd", "50000.00")  # type: ignore[call-arg]


def test_synthetic_sbr_fixtures_are_labelled() -> None:
    ctr = generate_synthetic_sbr_fixture("CTR", revenue_or_sales="1000000.00")
    assert ctr["synthetic"] is True
    assert ctr["not_a_lodgment"] is True
    assert ctr["form_type"] == "CTR_AU_2025"
    assert ctr["income_statement"]["gross_profit"] == "600000.00"

    bas = generate_synthetic_sbr_fixture("BAS", revenue_or_sales="110000.00")
    assert bas["gst_labels"]["1A_gst_on_sales"] == "10000.00"


def test_every_uvx_command_names_the_version_in_server_json() -> None:
    root = Path(__file__).resolve().parents[1]
    version = json.loads((root / "server.json").read_text(encoding="utf-8"))["version"]
    documents = ("README.md", "docs/REFERENCE.md", "docs/DISCOVERY.md")
    for path in [*(root / name for name in documents), *(root / "clients").glob("*.json")]:
        # The install links hold the same command, percent-encoded twice or in base64.
        text = unquote(unquote(path.read_text(encoding="utf-8")))
        for config in re.findall(r"config=([\w=-]+)", text):
            text += base64.urlsafe_b64decode(config).decode("utf-8")
        pins = re.findall(
            r"\buvx(?:\W|args\b|from\b)+aus-accounting-mcp(?:(?:@|==)([\d.]*\d))?", text
        )
        assert pins and set(pins) == {version}, f"{path.name}: {pins}"


def test_client_snippets_use_uvx_from_pypi() -> None:
    root = Path(__file__).resolve().parents[1]
    expected_args = [f"aus-accounting-mcp@{VERSION}"]
    for name in ("cursor_mcp.json", "claude_desktop_config.json", "antigravity_config.json"):
        payload = json.loads((root / "clients" / name).read_text(encoding="utf-8"))
        server = payload["mcpServers"]["aus-accounting"]
        assert server["command"] == "uvx"
        assert server["args"] == expected_args
    readme = (root / "README.md").read_text(encoding="utf-8")
    disclaimer = (root / "DISCLAIMER.md").read_text(encoding="utf-8")
    # The first code block under Install must be the exact pinned command.
    pin = re.search(
        r"## Install\n(?:(?!```).)*```bash\n"
        r"(uvx --from 'aus-accounting-mcp==[0-9]+\.[0-9]+\.[0-9]+' aus-accounting-mcp)\n```",
        readme,
        re.DOTALL,
    )
    assert pin is not None
    command = pin.group(1)
    readme_args = shlex.split(command)[1:]
    readme_client = re.search(r"```json\n(.*?)\n```", readme, re.DOTALL)
    assert readme_client is not None
    assert json.loads(readme_client.group(1))["mcpServers"]["aus-accounting"] == {
        "command": "uvx", "args": readme_args,
    }
    assert f"claude mcp add --scope user aus-accounting -- {command}" in readme
    assert f"codex mcp add aus-accounting -- {command}" in readme
    assert f"git+{CANONICAL_REPOSITORY}" not in readme
    cursor_link = re.search(r"https://cursor\.com/en/install-mcp\?[^)]+", readme)
    assert cursor_link is not None
    cursor_config = parse_qs(urlparse(cursor_link.group(0)).query)["config"]
    assert len(cursor_config) == 1
    assert json.loads(base64.urlsafe_b64decode(cursor_config[0]).decode("utf-8")) == {
        "command": "uvx",
        "args": readme_args,
    }
    assert "<!-- mcp-name: io.github.ryanduguid/aus-accounting -->" in readme
    assert "DISCLAIMER.md" in readme
    assert "docs/REFERENCE.md" in readme
    assert "does not provide professional advice" in disclaimer.lower()
    assert "outputs can be wrong, incomplete, stale" in disclaimer.lower()
    assert "synthetic: true" in disclaimer
    citation = (root / "CITATION.cff").read_text(encoding="utf-8")
    assert CANONICAL_REPOSITORY in citation
    pyproject = (root / "pyproject.toml").read_text(encoding="utf-8")
    assert "uvx from PyPI" in pyproject
    # The engines stay pinned to an exact version, which is what the commit pins
    # used to buy. They cannot be pinned by URL: PyPI rejects a distribution
    # whose metadata carries a direct reference, so a git pin here would make
    # this package unpublishable and silently undo its own release process.
    for engine in ("payday-super-checker", "ato-benchmark-compare", "div7a-loan-review"):
        assert re.search(rf'"{engine}==\d+\.\d+\.\d+"', pyproject)
    dependencies = pyproject.split("dependencies = [", 1)[1].split("]", 1)[0]
    assert "git+" not in dependencies
    assert "allow-direct-references" not in pyproject


def test_release_metadata_matches_the_candidate_version() -> None:
    root = Path(__file__).resolve().parents[1]
    project = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))["project"]
    citation = (root / "CITATION.cff").read_text(encoding="utf-8")
    release_notes = (root / "RELEASE_NOTES.md").read_text(encoding="utf-8")
    server = json.loads((root / "server.json").read_text(encoding="utf-8"))
    published_version = server["version"]

    assert re.search(rf"(?m)^version: {re.escape(VERSION)}$", citation)
    assert "date-released:" not in citation
    assert re.findall(r"(?m)^# (v\S+)$", release_notes)[0] == f"v{VERSION}"
    # Current pins are recorded in the newest release or in its pending changes.
    unreleased, newest, *_ = re.split(r"(?m)^# v", release_notes)
    candidate_notes = unreleased + newest
    requirements = [entry.split(";")[0] for entry in project["dependencies"]]
    pins = [pin.split("==") for pin in requirements if "==" in pin]
    assert len(pins) == 5
    for name, version in pins:
        assert f"{name}` {version}" in candidate_notes
    assert published_version == server["packages"][0]["version"] == VERSION
    assert project["version"] == published_version


def test_active_repository_metadata_uses_canonical_identity() -> None:
    root = Path(__file__).resolve().parents[1]
    project = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))["project"]
    server = json.loads((root / "server.json").read_text(encoding="utf-8"))
    citation = (root / "CITATION.cff").read_text(encoding="utf-8")
    readme = (root / "README.md").read_text(encoding="utf-8")
    about_helper = (root / "scripts" / "publish-github-about.sh").read_text(
        encoding="utf-8"
    )

    assert project["urls"]["Repository"] == f"{CANONICAL_REPOSITORY}.git"
    assert server["repository"]["url"] == CANONICAL_REPOSITORY
    assert CANONICAL_REPOSITORY in citation
    assert f"{CANONICAL_REPOSITORY}/blob/main/apps/aus-accounting-mcp/" in readme
    assert 'REPO="ryanduguid/australian-accounting"' in about_helper
    assert "ryanduguid/aus-accounting-mcp" not in about_helper


def test_readme_links_resolve_on_pypi() -> None:
    # The README is the PyPI description, where a relative link resolves against
    # pypi.org rather than this repository, so every link must be absolute.
    root = Path(__file__).resolve().parents[1]
    project = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))["project"]
    assert project["readme"] == "README.md"
    readme = (root / "README.md").read_text(encoding="utf-8")
    targets = re.findall(r"\]\(([^)\s]+)\)", readme)
    assert targets
    assert [target for target in targets if not target.startswith("https://")] == []


def test_readme_has_stable_proof_anchor_and_mapping() -> None:
    root = Path(__file__).resolve().parents[1]
    readme = (root / "README.md").read_text(encoding="utf-8")
    reference = (root / "docs" / "REFERENCE.md").read_text(encoding="utf-8")
    assert "## 30-second demonstration\n" in readme
    assert readme.index("## Install") < readme.index("## 30-second demonstration")
    assert "docs/REFERENCE.md#demonstration-and-provenance" in readme
    for text in (
        "![Static terminal proof of synthetic BAS output and Division 7A loan review](https://raw.githubusercontent.com/ryanduguid/australian-accounting/main/apps/aus-accounting-mcp/docs/quick-proof.webp)",
        "uv run --locked aus-accounting-mcp-demo",
        "[checked text transcript](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/docs/quick-proof.txt)",
        "Expected structured success:",
        "synthetic: true",
        "not_a_lodgment: true",
        "Expected structured Division 7A review:",
        "minimum_yearly_repayment.verdict: MYR_MET",
        "not a lodgement",
        "human review",
        "repository australian-accounting",
        "aus-accounting-mcp",
        "aus-accounting-mcp-demo",
        "io.github.ryanduguid/aus-accounting",
        f"https://pypi.org/project/aus-accounting-mcp/{VERSION}/",
        "https://registry.modelcontextprotocol.io/v0.1/servers/io.github.ryanduguid%2Faus-accounting"
        f"/versions/{VERSION}",
        "[compatibility.json](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/compatibility.json)",
    ):
        assert text in readme + reference


def test_committed_binary_assets_have_current_provenance() -> None:
    root = Path(__file__).resolve().parents[1]
    reference = (root / "docs" / "REFERENCE.md").read_text(encoding="utf-8")
    release_notes = (root / "RELEASE_NOTES.md").read_text(encoding="utf-8")
    proof = root / "docs" / "quick-proof.webp"

    assert proof.exists()
    assert hashlib.sha256(proof.read_bytes()).hexdigest() in reference
    assert "scripts/render_demo_image.py" in reference
    assert "docs/quick-proof.txt" in reference
    assert "AGPL-3.0-or-later" in reference
    assert "static WebP proof" in release_notes
    assert "animated GIF" not in release_notes
    assert not (root / "docs" / "quick-proof.gif").exists()


def test_repository_social_preview_has_current_name_dimensions_and_provenance() -> None:
    root = repository_root() / ".github"
    source = ElementTree.parse(root / "social-preview.svg").getroot()
    assert source.findtext("{http://www.w3.org/2000/svg}title") == "australian-accounting"
    assert (source.attrib["width"], source.attrib["height"]) == ("1280", "640")
    preview = root / "social-preview.png"
    header = preview.read_bytes()[:24]
    assert header[:8] == b"\x89PNG\r\n\x1a\n"
    assert (int.from_bytes(header[16:20]), int.from_bytes(header[20:24])) == (1280, 640)
    provenance = (root / "social-preview.md").read_text(encoding="utf-8")
    assert hashlib.sha256(preview.read_bytes()).hexdigest() in provenance


def test_server_metadata_publishes_exact_pypi_release() -> None:
    root = Path(__file__).resolve().parents[1]
    server = json.loads((root / "server.json").read_text(encoding="utf-8"))

    assert server["version"] == VERSION
    # The MCP Registry refuses a description over 100 characters with a 422.
    assert len(server["description"]) <= 100
    assert server["packages"] == [
        {
            "registryType": "pypi",
            "identifier": "aus-accounting-mcp",
            "version": VERSION,
            "transport": {"type": "stdio"},
        }
    ]


def test_pypi_route_rejects_a_second_publisher_workflow() -> None:
    workflows = _valid_pypi_workflow_fixture()
    workflows["backfill.yaml"] = """\
name: Backfill PyPI
jobs:
  backfill:
    runs-on: ubuntu-latest
    steps:
      - uses: pypa/gh-action-pypi-publish@def456
"""

    with pytest.raises(AssertionError, match="exactly one"):
        _assert_registered_pypi_publisher(workflows)


def test_pypi_route_rejects_controls_parked_in_a_dummy_job() -> None:
    workflows = _valid_pypi_workflow_fixture()
    workflows["release-aus-accounting-mcp.yml"] = workflows[
        "release-aus-accounting-mcp.yml"
    ].replace(
        """  pypi:
    needs: release
    runs-on: ubuntu-latest
    environment:
      name: pypi-aus-accounting-mcp
    permissions:
      id-token: write
""",
        """  pypi:
    needs: release
    runs-on: ubuntu-latest
  dummy:
    runs-on: ubuntu-latest
    environment:
      name: pypi-aus-accounting-mcp
    permissions:
      id-token: write
""",
    )

    with pytest.raises(AssertionError, match="publishing job"):
        _assert_registered_pypi_publisher(workflows)


def test_pypi_route_rejects_a_rebuilt_distribution() -> None:
    workflows = _valid_pypi_workflow_fixture()
    workflows["release-aus-accounting-mcp.yml"] = workflows[
        "release-aus-accounting-mcp.yml"
    ].replace(
        "      - name: Publish\n",
        "      - run: python -m build\n      - name: Publish\n",
    )

    with pytest.raises(AssertionError, match="rebuild"):
        _assert_registered_pypi_publisher(workflows)


def test_release_workflow_uses_registered_pypi_publisher() -> None:
    _assert_registered_pypi_publisher(_workflow_sources(repository_root()))


def test_readme_links_to_release_records() -> None:
    root = Path(__file__).resolve().parents[1]
    readme = (root / "README.md").read_text(encoding="utf-8")

    assert (
        "[CITATION.cff](https://github.com/ryanduguid/australian-accounting/blob/"
        "main/apps/aus-accounting-mcp/CITATION.cff)" in readme
    )
    assert (
        f"[v{VERSION} release record]({CANONICAL_REPOSITORY}/releases/tag/"
        f"aus-accounting-mcp/v{VERSION})"
        in readme
    )


def test_release_uses_the_hardened_shared_policy_contract() -> None:
    root = repository_root()
    release = (root / ".github" / "workflows" / "release-aus-accounting-mcp.yml").read_text(
        encoding="utf-8"
    )
    release_job = _workflow_jobs(release)["release"]
    release_mapping = "\n".join(_yaml_mapping_lines(release_job))

    # The pin is the caller's to set; the root release tests hold the callers to one pin.
    assert re.search(
        r"(?m)^\s*uses: ryanduguid/release-policy/\.github/workflows/"
        r"release-python\.yml@[0-9a-f]{40}$",
        release_mapping,
    )
    assert "source-directory: apps/aus-accounting-mcp" in release_mapping
    assert "tag-prefix: aus-accounting-mcp" in release_mapping
    permissions = _yaml_block(release_job, "permissions", 4)
    assert permissions is not None
    assert re.search(r"(?m)^      actions:\s*read\s*(?:#.*)?$", permissions)
    assert "version-command:" not in release_job
    assert "version-parser:" not in release_job
    assert "version-file:" not in release_job


def test_registry_publisher_is_pinned_and_checksum_verified() -> None:
    root = repository_root()
    workflow = (root / ".github" / "workflows" / "publish-mcp.yml").read_text(encoding="utf-8")

    assert "releases/latest" not in workflow
    assert "/download/v1.8.1/mcp-publisher_linux_amd64.tar.gz" in workflow
    assert "a06c9096dcb9727c13555b6be26c7effa707b01f06a4c561ba7a3635443cf2cc" in workflow
    assert "sha256sum --check" in workflow
    assert "workflow_dispatch:" in workflow
    assert not re.search(r"(?m)^  push:\s*$", workflow)
    assert (
        workflow.index("sha256sum --check")
        < workflow.index("tar --extract")
        < workflow.index("./mcp-publisher login")
    )


PAYDAY_FACTS = {"qe_day": "2027-07-01", "sg_amount": "120.00", "as_at": "2027-08-01"}


@pytest.mark.parametrize(
    "supplied,expected",
    [
        ("2027-07-13", "2027-07-13"),
        # The shapes a payroll or clearing-house export actually holds. The
        # engine's own CSV path reads each of these, so the tool does too.
        ("13/07/2027", "2027-07-13"),
        ("13-07-2027", "2027-07-13"),
        ("13 Jul 2027", "2027-07-13"),
        # The law tests whole days, so a zone-less time component is dropped.
        ("2027-07-13T14:30:00", "2027-07-13"),
        ("2027-07-13 14:30", "2027-07-13"),
    ],
)
def test_payday_reads_the_date_shapes_the_engine_reads(supplied, expected) -> None:
    payload = calc_payday_super_deadline(**PAYDAY_FACTS, received=supplied)
    assert payload["result"]["received"] == expected


@pytest.mark.parametrize("supplied", ["01/07/2027", "07/01/2027", "1-7-2027", "11/12/2027"])
def test_payday_refuses_a_numeric_date_that_could_be_read_either_way(supplied) -> None:
    # The engine reads these day first, which is right for the Australian export
    # it was written for. Reaching the same engine through an MCP tool, the text
    # can as easily be a caller writing the month first, and the difference is a
    # month in a date that decides the verdict. It fails closed instead.
    with pytest.raises(ValueError, match="ambiguous"):
        calc_payday_super_deadline(**PAYDAY_FACTS, received=supplied)


@pytest.mark.parametrize(
    "supplied,expected",
    [
        # A component above 12 can only be the day.
        ("13/07/2027", "2027-07-13"),
        ("31/12/2027", "2027-12-31"),
        # Equal components land on the same date whichever way they are read, so
        # there is nothing to be ambiguous about and refusing them would refuse a
        # date nobody could misread.
        ("12/12/2027", "2027-12-12"),
        ("07/07/2027", "2027-07-07"),
        ("1-1-2027", "2027-01-01"),
    ],
)
def test_payday_accepts_a_numeric_date_whose_reading_is_settled(supplied, expected) -> None:
    payload = calc_payday_super_deadline(**PAYDAY_FACTS, received=supplied)
    assert payload["result"]["received"] == expected


def test_payday_refuses_a_zone_bearing_stamp_with_the_engine_reason() -> None:
    # A UTC evening is already the next day in Australia, so keeping the written
    # day could pass a receipt that was really a day later. The engine owns that
    # refusal and its wording; the adapter surfaces it rather than restating it.
    with pytest.raises(ValueError, match="timezone offset marker"):
        calc_payday_super_deadline(**PAYDAY_FACTS, received="2027-07-02T10:00:00Z")
    with pytest.raises(ValueError, match="Australian local"):
        calc_payday_super_deadline(**PAYDAY_FACTS, received="2027-07-02T10:00:00+10:00")


def test_payday_still_names_the_field_that_could_not_be_read() -> None:
    for field in ("qe_day", "as_at", "received", "remitted", "next_standard_qe_day"):
        with pytest.raises(ValueError, match=field):
            calc_payday_super_deadline(**{**PAYDAY_FACTS, field: "not-a-date"})


def test_payday_date_shapes_do_not_change_a_verdict() -> None:
    # The same day written 4 ways is the same day, so the deadline, the
    # pathway and the verdict have to be identical. A shape that quietly moved
    # any of them would be a parsing difference presented as a review outcome.
    outcomes = {
        calc_payday_super_deadline(**PAYDAY_FACTS, received=supplied)["result"]["verdict"]
        for supplied in ("2027-07-13", "13/07/2027", "13 Jul 2027", "2027-07-13T09:00:00")
    }
    assert outcomes == {"LATE"}
