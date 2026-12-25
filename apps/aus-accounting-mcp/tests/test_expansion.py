# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Synthetic checks for grouped assessment and local reference access."""

import asyncio
import hashlib

import pytest
from mcp.server.mcpserver.exceptions import ToolError

from aus_accounting_mcp.server import mcp


def call(name, **arguments):
    return asyncio.run(mcp.call_tool(name, arguments)).structured_content


def contribution(day, received, first=False, employee="synthetic"):
    return dict(employee_id=employee, qe_day=day, received=received, sg_amount="120.00",
                first_to_fund=first, out_of_cycle=False, db_interest=False)


def test_group_alignment_and_employee_separation():
    first = contribution("2027-07-01", "2027-07-05", True)
    second = contribution("2027-07-08", "2027-07-20")
    result = call("review_payday_super_contributions", contributions=[first, second],
                  as_at="2027-08-01")
    assert result["assessment_scope"] == "contribution_group"
    assert result["results"][1]["due"] == "2027-07-29"
    assert result["results"][1]["pathway"] == "ITEM4_ALIGNED"
    assert result["results"][1]["input_row"] == 2
    assert not any("covers one contribution" in c for c in result["results"][1]["caveats"])
    second["employee_id"] = "different"
    result = call("review_payday_super_contributions", contributions=[first, second],
                  as_at="2027-08-01")
    assert result["results"][1]["verdict"] == "LATE"


@pytest.mark.parametrize("change", [dict(first_to_fund="false"), dict(sg_amount=120),
                                    dict(unknown=True), dict(employee_id=" ")])
def test_group_nested_validation(change):
    row = contribution("2027-07-08", None)
    row.update(change)
    with pytest.raises(ToolError):
        call("review_payday_super_contributions", contributions=[row], as_at="2027-08-01")


def test_group_preserves_partial_and_missing_receipt():
    partial = contribution("2027-07-08", "2027-07-09")
    partial["matched_amount"] = "20.00"
    missing = contribution("2027-07-08", None, employee="different")
    result = call("review_payday_super_contributions", contributions=[partial, missing],
                  as_at="2027-08-01")
    assert result["results"][0]["base_shortfall"] == "100.00"
    assert result["results"][1]["verdict"] != "ON_TIME"


def test_library_search_and_bounded_citation(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    raw = b"# Synthetic reference\n<!-- PDF page 3 -->\n## GST\nInput tax credits example.\n"
    (tmp_path / "example.md").write_bytes(raw)
    result = call("search_accounting_library", query="input tax credits")
    hit = result["matches"][0]
    assert hit["path"] == "example.md"
    assert hit["sha256"] == hashlib.sha256(raw).hexdigest()
    assert hit["pdf_page"] == 3
    assert "Input tax credits" in hit["text"]
    read = call("read_accounting_library", path=hit["path"], start_line=4, line_count=1)
    assert read["start_line"] == read["end_line"] == 4
    assert read["text"] == "Input tax credits example."
    with pytest.raises(ToolError):
        call("read_accounting_library", path="../outside.md")
    with pytest.raises(ToolError):
        call("read_accounting_library", path=".env.md")


def test_library_is_opt_in_and_does_not_read_links(tmp_path, monkeypatch):
    monkeypatch.delenv("AUS_ACCOUNTING_LIBRARY_ROOT", raising=False)
    with pytest.raises(ToolError, match="AUS_ACCOUNTING_LIBRARY_ROOT"):
        call("search_accounting_library", query="GST")
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    (tmp_path / "safe.md").write_text("# Safe\nGST example", encoding="utf-8")
    (tmp_path / ".hidden.md").write_text("GST secret", encoding="utf-8")
    assert len(call("search_accounting_library", query="GST")["matches"]) == 1


@pytest.mark.parametrize("facts,key,expected", [
    ({"kind": "gst", "amount": "1100", "gst_inclusive": True}, "gst", "100.00"),
    ({"kind": "resident_tax", "taxable_income": "45000"}, "basic_income_tax", "4288.00"),
    ({"kind": "capital_gains", "other_gains": "100", "discount_gains": "1000",
      "current_losses": "200", "prior_losses": "300"}, "net_capital_gain", "300.00"),
    ({"kind": "fbt", "year_ended": 2026, "type_one_value": "16500",
      "type_two_value": "6000"}, "fbt_estimate", "21452.83"),
    ({"kind": "depreciation", "cost": "3000", "effective_life": "4", "days": 146,
      "taxable_use": "0.4", "method": "prime_cost"}, "deduction", "120.00"),
    ({"kind": "quarterly_sg", "quarter": 1, "ordinary_time_earnings": "80000",
      "qualifying_contributions": "2000"}, "additional_contribution", "5500.00"),
])
def test_calculator_transport(facts, key, expected):
    facts = {"scope_confirmed": True, **facts}
    if facts["kind"] != "fbt":
        facts["year"] = "2025-26"
    r = call("calculate_tax_worksheet", facts=facts)
    assert r["amounts"][key] == expected
    assert r["sources"] and r["scope"] and r["warnings"]


@pytest.mark.parametrize("change", [{"scope_confirmed": "true"}, {"scope_confirmed": 1},
    {"scope_confirmed": False}, {"amount": 1100}, {"year": "2028-29"}, {"extra": True}])
def test_calculators_refuse_unestablished_or_malformed_facts(change):
    facts = dict(kind="gst", amount="1100", gst_inclusive=True, scope_confirmed=True,
                 year="2025-26")
    facts.update(change)
    with pytest.raises(ToolError):
        call("calculate_tax_worksheet", facts=facts)


def test_library_pagination_unicode_and_external_link(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    (tmp_path / "example.md").write_text("GST one\nGST two\nGST three", encoding="utf-8")
    first = call("search_accounting_library", query="GST", limit=2)
    second = call("search_accounting_library", query="GST", limit=2, offset=first["next_offset"])
    assert first["has_more"] and not second["has_more"]
    assert [r["start_line"] for r in first["matches"] + second["matches"]] == [1, 2, 3]
    (tmp_path / "invalid.md").write_bytes(b"\xff")
    assert call("search_accounting_library", query="GST")["skipped_files"] == 1
    try:
        (tmp_path / "link.md").symlink_to(tmp_path / "example.md")
    except OSError:
        pytest.skip("Creating symlinks requires OS permission; path guards remain tested.")
    with pytest.raises(ToolError, match="links"):
        call("read_accounting_library", path="link.md")


def test_library_search_ranks_by_where_the_words_sit(tmp_path, monkeypatch):
    """A heading phrase outranks a passing mention, whatever the file order."""
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    (tmp_path / "a.md").write_text(
        "# Other\nentity that is a small business here\n"
        "a small business entity mentioned in passing\n", encoding="utf-8")
    (tmp_path / "b.md").write_text(
        "# Business entity rules for the small end\nsmall business entity limits\n"
        "<!-- PDF page 7 -->\n## Meaning of small business entity\n"
        "A small business entity carries on a business.\n", encoding="utf-8")
    result = call("search_accounting_library", query="small business entity", limit=20)
    cited = [(match["path"], match["start_line"]) for match in result["matches"]]
    # Phrase in the heading (file order within the tier), every word in the
    # heading, the phrase in the line, then the words anywhere in the line.
    assert cited == [("b.md", 4), ("b.md", 5), ("b.md", 1), ("b.md", 2), ("a.md", 3),
                     ("a.md", 2)]
    assert result["matches"][0]["heading"] == "## Meaning of small business entity"
    assert result["matches"][0]["pdf_page"] == 7
    first = call("search_accounting_library", query="small business entity", limit=2)
    rest = call("search_accounting_library", query="small business entity", limit=20,
                offset=first["next_offset"])
    assert [(m["path"], m["start_line"]) for m in first["matches"] + rest["matches"]] == cited
    assert first["has_more"] and not rest["has_more"]


@pytest.mark.parametrize(("query", "found"), [
    ("must lodge", {"must lodge a return"}),
    ("MUST NOT lodge", {"Must  not lodge a return"}),
    ("may lodge", {"may lodge a return but need not pay"}),
    ("may not lodge", set()),
    ("can claim", {"can claim a car"}),
    ("cannot claim", {"cannot claim a scar", "can not claim a loan"}),
    ("can not claim", {"cannot claim a scar", "can not claim a loan"}),
    ("car", {"can claim a car"}),
    ("the car", set()),
])
def test_library_compares_whole_words_and_keeps_a_modal_with_its_not(
        query, found, tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    (tmp_path / "a.md").write_text(
        "must lodge a return\nMust  not lodge a return\nmay lodge a return but need not pay\n"
        "can claim a car\ncannot claim a scar\ncan not claim a loan\n", encoding="utf-8")
    result = call("search_accounting_library", query=query, limit=20)
    assert {match["text"].splitlines()[0] for match in result["matches"]} == found


@pytest.mark.parametrize(("query", "first", "second", "cited"), [
    ("must lodge", "you must lodge\n", "# Must not lodge\nyou must lodge\n", ["a.md", "b.md"]),
    ("must not lodge", "you must not lodge\n", "# Lodge, you must not\nyou must not lodge\n",
     ["b.md", "b.md", "a.md"]),
    ("cannot claim", "cannot, as a rule, claim\n", "cannot claim\n", ["b.md", "a.md"]),
])
def test_library_ranks_on_the_words_as_it_matches_them(
        query, first, second, cited, tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    (tmp_path / "a.md").write_text(first, encoding="utf-8")
    (tmp_path / "b.md").write_text(second, encoding="utf-8")
    result = call("search_accounting_library", query=query)
    assert [match["path"] for match in result["matches"]] == cited


def test_library_ranks_on_the_whole_heading_but_returns_it_truncated(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    long_heading = "# " + "x" * 300 + " car limit"
    (tmp_path / "a.md").write_text("the car limit applies\n", encoding="utf-8")
    (tmp_path / "b.md").write_text(long_heading + "\ncar limit in this section\n",
                                   encoding="utf-8")
    result = call("search_accounting_library", query="car limit")
    assert [(m["path"], m["start_line"]) for m in result["matches"]] == [
        ("b.md", 1), ("b.md", 2), ("a.md", 1)]
    assert result["matches"][1]["heading"] == long_heading[:300]


def test_library_pagination_does_not_repeat_around_an_oversized_line(tmp_path, monkeypatch):
    """An eligible line too long to excerpt is consumed once, not skipped then repeated."""
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    oversized = "GST " + "x" * 12_001
    (tmp_path / "example.md").write_text(
        "\n".join(["GST one", oversized, "GST three", "GST four"]), encoding="utf-8")
    cited = []
    offset = 0
    for _ in range(4):
        page = call("search_accounting_library", query="GST", limit=1, offset=offset)
        cited.extend(match["start_line"] for match in page["matches"])
        if not page["has_more"]:
            break
        assert page["next_offset"] is not None and page["next_offset"] > offset
        offset = page["next_offset"]
    assert cited == [1, 3, 4]


def test_library_pagination_stops_at_the_offset_bound_instead_of_stranding_the_caller(
        tmp_path, monkeypatch):
    """Past the accepted offset the page asks for a narrower query, not an unusable offset."""
    from aus_accounting_mcp import library

    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    monkeypatch.setattr(library, "MAX_OFFSET", 4)
    (tmp_path / "example.md").write_text("\n".join(["GST"] * 8), encoding="utf-8")
    page = call("search_accounting_library", query="GST", limit=2, offset=3)
    assert page["has_more"] and page["next_offset"] is None
    assert "narrow the query" in page["notice"]
    control = call("search_accounting_library", query="GST", limit=2, offset=1)
    assert control["has_more"] and control["next_offset"] == 3


def test_library_scan_budget_counts_invalid_utf8(tmp_path, monkeypatch):
    from aus_accounting_mcp import library

    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    monkeypatch.setattr(library, "MAX_LIBRARY_BYTES", 6)
    for name in ("a.md", "b.md"):
        (tmp_path / name).write_bytes(b"\xffabc")
    with pytest.raises(ToolError, match="64 MB"):
        call("search_accounting_library", query="GST")


def test_library_internal_excerpt_rejects_non_positive_start():
    from aus_accounting_mcp.errors import InputError
    from aus_accounting_mcp.library import _excerpt

    for start in (0, -1):
        with pytest.raises(InputError, match="at least 1"):
            _excerpt("fixture.md", ["first", "second"], "digest", start, 1)


def test_library_root_must_be_an_existing_folder(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path / "absent"))
    with pytest.raises(ToolError, match="must name an existing folder"):
        call("search_accounting_library", query="GST")


def test_library_search_needs_a_word(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    with pytest.raises(ToolError, match="Supply at least one word to search for"):
        call("search_accounting_library", query="!!!")


def test_library_read_refuses_a_start_past_the_end_and_an_oversized_file(tmp_path, monkeypatch):
    from aus_accounting_mcp import library

    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    (tmp_path / "example.md").write_text("# One\nGST two\n", encoding="utf-8")
    with pytest.raises(ToolError, match="start_line is beyond the end of the document"):
        call("read_accounting_library", path="example.md", start_line=3, line_count=1)
    monkeypatch.setattr(library, "MAX_FILE_BYTES", 5)
    with pytest.raises(ToolError, match="exceeds the 8 MB retrieval limit"):
        call("read_accounting_library", path="example.md", start_line=1, line_count=1)


def test_library_read_of_a_file_that_is_not_utf8_is_an_input_error(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    (tmp_path / "invalid.md").write_bytes(b"\xffGST")
    with pytest.raises(ToolError, match="Cannot read that UTF-8 Markdown file"):
        call("read_accounting_library", path="invalid.md", start_line=1, line_count=1)


def test_library_with_too_many_files_is_refused(tmp_path, monkeypatch):
    from aus_accounting_mcp import library

    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    monkeypatch.setattr(library, "MAX_FILES", 1)
    for name in ("a.md", "b.md"):
        (tmp_path / name).write_text("GST", encoding="utf-8")
    with pytest.raises(ToolError, match="Library exceeds 1000 Markdown files"):
        call("search_accounting_library", query="GST")


def test_library_search_counts_a_file_it_cannot_open_as_skipped(tmp_path, monkeypatch):
    from aus_accounting_mcp import library

    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    (tmp_path / "locked.md").write_text("GST locked", encoding="utf-8")
    (tmp_path / "open.md").write_text("GST open", encoding="utf-8")
    real_document = library._document

    def locked(path, *args):
        if path.name == "locked.md":
            raise PermissionError(13, "Permission denied", str(path))
        return real_document(path, *args)

    monkeypatch.setattr(library, "_document", locked)
    result = call("search_accounting_library", query="GST")
    assert result["skipped_files"] == 1  # nosec B101: pytest outcome assertion
    assert [match["path"] for match in result["matches"]] == ["open.md"]  # nosec B101: pytest outcome assertion


def test_library_single_pass_heading_pdf_page_and_prefilters(tmp_path, monkeypatch):
    """Single-pass heading/page tracking and ASCII/UTF-8 prefilters preserve exact hits."""
    from aus_accounting_mcp import library

    monkeypatch.setenv("AUS_ACCOUNTING_LIBRARY_ROOT", str(tmp_path))
    lines = []
    for i in range(1, 2501):
        if i % 500 == 1:
            lines.append(f"## Heading {i // 500 + 1}")
            lines.append(f"<!-- PDF page {i // 500 + 1} -->")
        if i == 2400:
            lines.append("Cannot claim this special rebate item.")
        else:
            lines.append(f"Ordinary line {i}.")
    big = ("\n".join(lines) + "\n").encode("utf-8")
    (tmp_path / "big.md").write_bytes(big)
    non_ascii = "# Stra\u00dfe\n<!-- PDF page 9 -->\nA caf\u00e9 d\u00e9duction applies.\n".encode()
    (tmp_path / "unicode.md").write_bytes(non_ascii)
    (tmp_path / "no_match.md").write_bytes(b"# Other\nNothing relevant here.\n")
    (tmp_path / "bad.md").write_bytes(b"\xffinvalid")

    found = call("search_accounting_library", query="can not claim rebate")
    assert len(found["matches"]) == 1  # nosec B101
    hit = found["matches"][0]
    assert hit["path"] == "big.md"  # nosec B101
    assert hit["heading"] == "## Heading 5"  # nosec B101
    assert hit["pdf_page"] == 5  # nosec B101
    assert hit["sha256"] == hashlib.sha256(big).hexdigest()  # nosec B101
    assert found["skipped_files"] == 1  # nosec B101

    assert call("search_accounting_library", query="can not missing")["matches"] == []  # nosec B101
    assert len(call("search_accounting_library", query="strasse")["matches"]) == 1  # nosec B101
    assert len(call("search_accounting_library", query="d\u00e9duction")["matches"]) == 1  # nosec B101
    assert call("search_accounting_library", query="can not d\u00e9duction")["matches"] == []  # nosec B101
    assert call("search_accounting_library", query="nonexistentword")["matches"] == []  # nosec B101
    assert library._text_may_match("cannot claim", ["can not"]) is True  # nosec B101
    assert library._text_may_match("can claim", ["can not"]) is False  # nosec B101
    assert library._text_may_match("other text", ["missing"]) is False  # nosec B101

    # Oversized file is skipped during search_references.
    (tmp_path / "huge.md").write_bytes(b"GST " + b"x" * 20)
    monkeypatch.setattr(library, "MAX_FILE_BYTES", 10)
    skipped = call("search_accounting_library", query="GST")
    assert skipped["skipped_files"] >= 2  # nosec B101
