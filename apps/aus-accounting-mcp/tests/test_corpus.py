# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Synthetic checks for cited retrieval from a configured legislation corpus.

Every row here is fabricated. The real corpus is the operator's own folder and never
enters this repository.
"""

import asyncio
import json
import os

import pytest
from jsonschema import Draft202012Validator
from mcp.server.mcpserver.exceptions import ToolError

import synthetic_corpus
from aus_accounting_mcp import corpus as corpus_module
from aus_accounting_mcp.server import mcp

SCHEMAS = {tool.name: tool.output_schema for tool in asyncio.run(mcp.list_tools())}
ATTRIBUTION = synthetic_corpus.ATTRIBUTION


def call(name, **arguments):
    result = asyncio.run(mcp.call_tool(name, arguments))
    payload = result.structured_content
    Draft202012Validator(SCHEMAS[name]).validate(payload)
    return payload


@pytest.fixture
def corpus(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    return synthetic_corpus.build(tmp_path)


@pytest.mark.parametrize("configured", [None, "does-not-exist"])
def test_an_unconfigured_corpus_names_the_snapshot_then_the_build_route(
    tmp_path, monkeypatch, configured
):
    monkeypatch.delenv("AUS_ACCOUNTING_CORPUS_ROOT", raising=False)
    if configured:
        monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path / configured))

    with pytest.raises(ToolError) as caught:
        asyncio.run(mcp.call_tool("search_tax_legislation", {"query": "levy"}))

    message = str(caught.value)
    snapshot = "https://github.com/ryanduguid/PaulGoodman/releases/tag/corpus-2026-11-18"
    # The published snapshot needs no build, so it comes before the build route.
    assert snapshot in message
    assert "python -m fadden quick --out" in message
    assert message.index(snapshot) < message.index("python -m fadden quick --out")
    assert "do not retry" in message


def test_search_returns_a_traceable_citation(corpus):
    result = call("search_tax_legislation", query="synthetic levy rate")
    hit = next(match for match in result["matches"] if match["register_id"] == "C9999A00001")

    assert hit["row_id"] == "C9999A00001:0002:5-10"
    assert hit["act"] == "Synthetic Levy Act 2099"
    assert hit["section"] == "5-10"
    assert hit["compilation_number"] == "12"
    assert hit["compilation_date"] == "2098-07-01"
    assert hit["register_page"] == "https://example.invalid/C9999A00001/latest"
    assert hit["licence"] == "CC BY 4.0"
    assert hit["attribution"] == ATTRIBUTION
    assert "7%" in hit["text"]
    assert result["corpus"]["retrieved"] == "2099-01-01"
    assert "never" in result["notice"]


def test_a_superseded_compilation_is_left_out_unless_asked_for(corpus):
    assert not call("search_tax_legislation", query="not applied here")["matches"]

    result = call("search_tax_legislation", query="not applied here", in_force_only=False)
    hit = result["matches"][0]

    assert hit["version_is_current"] is False
    assert any("not the current version" in caveat for caveat in hit["caveats"])


def test_retrieval_preserves_the_captured_version_window_without_inventing_dates(corpus):
    path = corpus / "markdown" / "C9999A00001" / "sections.jsonl"
    rows = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    rows[1].update(retrieved="2099-01-01", superseded_from="2098-12-01",
                   version_is_current=False)
    synthetic_corpus.write(path, rows)
    hit = call("search_tax_legislation", query="synthetic levy rate",
               in_force_only=False)["matches"][0]
    assert hit["retrieved"] == "2099-01-01"
    assert hit["superseded_from"] == "2098-12-01"
    excerpt = call("read_tax_legislation_section", row_id=hit["row_id"])
    assert excerpt["section"]["retrieved"] == "2099-01-01"


def test_unrecorded_row_dates_remain_unknown(corpus):
    hit = call("search_tax_legislation", query="synthetic levy rate")["matches"][0]
    assert hit["retrieved"] is None
    assert hit["superseded_from"] is None


def test_in_force_only_keeps_a_row_with_unrecorded_currency(corpus):
    path = corpus / "markdown" / "C9999A00001" / "sections.jsonl"
    rows = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    del rows[1]["version_is_current"]
    synthetic_corpus.write(path, rows)

    hit = call("search_tax_legislation", query="synthetic levy rate")["matches"][0]

    assert hit["row_id"] == "C9999A00001:0002:5-10"
    assert hit["version_is_current"] is None


def test_search_matches_every_word_and_filters_by_act(corpus):
    assert not call("search_tax_legislation", query="levy unrelatedword")["matches"]

    filtered = call(
        "search_tax_legislation", query="synthetic levy rate", act="charge act", in_force_only=False
    )

    assert [match["register_id"] for match in filtered["matches"]] == ["C9999A00002"]


def test_a_word_only_in_the_stored_metadata_is_not_a_match(corpus):
    # "attribution" appears in every raw index line as a field name, and the
    # attribution text itself is not searchable content.
    assert not call("search_tax_legislation", query="attribution")["matches"]
    assert not call("search_tax_legislation", query="synthetic register")["matches"]


def test_paging_continues_from_the_returned_offset(corpus):
    first = call("search_tax_legislation", query="synthetic", limit=2)

    assert len(first["matches"]) == 2
    assert first["has_more"] is True
    assert first["next_offset"] == 2

    second = call("search_tax_legislation", query="synthetic", limit=2, offset=first["next_offset"])

    assert [match["row_id"] for match in second["matches"]] != [
        match["row_id"] for match in first["matches"]
    ]


def test_search_truncates_a_long_provision_and_reports_the_whole_length(corpus):
    hit = call("search_tax_legislation", query="filler")["matches"][0]

    assert len(hit["text"]) == 1200
    assert hit["total_chars"] == synthetic_corpus.LONG_TEXT_CHARS
    assert any("truncated" in caveat for caveat in hit["caveats"])


def test_read_returns_the_cited_provision_in_full(corpus):
    result = call("read_tax_legislation_section", row_id="C9999A00001:0003:5-15")

    assert result["section"]["text"] == "A synthetic levy exemption applies to a small entity."
    assert result["section"]["section"] == "5-15"
    assert result["corpus"]["licence"] == "CC BY 4.0"


def test_read_stops_at_the_character_bound(corpus):
    result = call("read_tax_legislation_section", row_id="C9999A00002:0002:3")

    assert len(result["section"]["text"]) == 12000
    assert result["section"]["total_chars"] == synthetic_corpus.LONG_TEXT_CHARS


@pytest.mark.parametrize(
    "row_id",
    ["C9999A00001:0002:9-99", "C9999A00003:0001:1", "../../etc:0001:1", "not-a-row-id"],
)
def test_read_refuses_an_unknown_or_unsafe_row_id(corpus, row_id):
    with pytest.raises(ToolError):
        call("read_tax_legislation_section", row_id=row_id)


def test_rates_keep_the_amounts_years_and_provision(corpus):
    result = call("search_tax_rates", query="cap")
    hit = result["matches"][0]

    assert hit["rate_id"] == "R00002"
    assert hit["amounts"] == ["$30,000"]
    assert hit["years"] == ["2098-99"]
    assert hit["section"] == "9-20"
    assert hit["register_page"] == "https://example.invalid/C9999A00001/latest"


def test_rates_filter_by_stated_year(corpus):
    dated = call("search_tax_rates", query="cap", year="2098-99")["matches"]
    assert [row["rate_id"] for row in dated] == ["R00002"]
    assert not call("search_tax_rates", query="cap", year="2097-98")["matches"]
    # A blank year is no filter, the same as omitting it.
    assert call("search_tax_rates", query="cap", year=" ")["matches"][0]["rate_id"] == "R00002"


def test_rates_filter_by_topic(corpus):
    assert not call("search_tax_rates", query="cap", topic="levies")["matches"]
    assert call("search_tax_rates", query="rate", topic="levies")["matches"][0][
        "rate_id"
    ] == "R00001"


def test_a_superseded_rate_is_left_out_unless_asked_for(corpus):
    path = corpus / "rates" / "rates.jsonl"
    rows = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    rows[1]["version_is_current"] = False
    synthetic_corpus.write(path, rows)

    assert not call("search_tax_rates", query="cap")["matches"]

    hit = call("search_tax_rates", query="cap", in_force_only=False)["matches"][0]
    assert hit["rate_id"] == "R00002"
    assert hit["version_is_current"] is False
    assert any("not the current version" in caveat for caveat in hit["caveats"])

    current = call("search_tax_rates", query="rate", topic="levies")["matches"][0]
    assert current["version_is_current"] is None
    assert not current["caveats"]


def test_unconfigured_corpus_is_an_input_error(monkeypatch):
    monkeypatch.delenv("AUS_ACCOUNTING_CORPUS_ROOT", raising=False)
    with pytest.raises(ToolError):
        call("search_tax_legislation", query="levy")


def test_a_folder_without_title_indexes_is_refused(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    with pytest.raises(ToolError):
        call("search_tax_legislation", query="levy")

    (tmp_path / "markdown").mkdir()
    with pytest.raises(ToolError):
        call("search_tax_legislation", query="levy")


def test_a_corpus_without_rates_refuses_the_rate_search(corpus):
    (corpus / "rates" / "rates.jsonl").unlink()
    with pytest.raises(ToolError):
        call("search_tax_rates", query="cap")


def test_unknown_arguments_are_rejected(corpus):
    with pytest.raises(ToolError):
        call("search_tax_legislation", query="levy", unknown=True)


def test_a_root_that_is_not_a_folder_is_refused(tmp_path, monkeypatch):
    target = tmp_path / "corpus.txt"
    target.write_text("not a folder", encoding="utf-8")
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(target))
    with pytest.raises(ToolError):
        call("search_tax_legislation", query="levy")


def test_a_query_without_a_word_is_refused(corpus):
    with pytest.raises(ToolError):
        call("search_tax_legislation", query="   ")
    with pytest.raises(ToolError):
        call("search_tax_legislation", query="levy", act="  ")


def test_an_unparsable_row_is_skipped_rather_than_failing_the_search(corpus):
    index = corpus / "markdown" / "C9999A00001" / "sections.jsonl"
    index.write_text(
        '{not json at all: synthetic levy rate\n'
        '["synthetic", "levy", "rate"]\n' + index.read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    result = call("search_tax_legislation", query="synthetic levy rate")

    assert result["matches"][0]["row_id"] == "C9999A00001:0002:5-10"


def test_a_title_folder_without_an_index_is_skipped(corpus):
    (corpus / "markdown" / "C9999A00003").mkdir()

    assert call("search_tax_legislation", query="synthetic levy rate")["matches"]


def test_a_corpus_without_a_manifest_still_cites_each_row(corpus):
    (corpus / "sources.json").unlink()

    result = call("search_tax_legislation", query="synthetic levy rate")

    assert result["corpus"] == {}
    assert result["matches"][0]["attribution"] == ATTRIBUTION


def test_an_unreadable_manifest_is_not_fatal(corpus):
    (corpus / "sources.json").write_text("{ broken", encoding="utf-8")

    assert call("search_tax_legislation", query="synthetic levy rate")["corpus"] == {}


def test_a_corpus_past_the_scan_bounds_is_refused(corpus, monkeypatch):
    monkeypatch.setattr(corpus_module, "MAX_CORPUS_BYTES", 10)
    with pytest.raises(ToolError):
        call("search_tax_legislation", query="synthetic levy rate")

    monkeypatch.setattr(corpus_module, "MAX_INDEX_FILES", 1)
    with pytest.raises(ToolError):
        call("search_tax_legislation", query="synthetic levy rate")


def test_the_act_filter_is_not_satisfied_by_body_text(corpus):
    # "exemption" is in one provision's text, not in any Act name, so the filter
    # must reject the row even though the stored line holds both words.
    assert not call("search_tax_legislation", query="exemption", act="levy exemption")["matches"]


def test_the_topic_filter_is_not_satisfied_by_row_content(corpus):
    assert not call("search_tax_rates", query="rate", topic="levies rate")["matches"]


def test_the_offset_boundary_asks_for_a_narrower_query(corpus, monkeypatch):
    monkeypatch.setattr(corpus_module, "MAX_OFFSET", 1)

    page = call("search_tax_legislation", query="synthetic", limit=2)

    assert page["has_more"] is True
    assert page["next_offset"] is None
    assert "narrow the query" in page["notice"]


ACCENTED_ROW_ID = "C9999A00001:0004:5-20\u00e9"


@pytest.mark.parametrize("ensure_ascii", [True, False])
def test_escaped_and_literal_indexes_search_and_read_alike(tmp_path, monkeypatch, ensure_ascii):
    """An index written with ensure_ascii=True hid its accented text from the raw prefilter."""
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    synthetic_corpus.build(tmp_path)
    index = tmp_path / "markdown" / "C9999A00001" / "sections.jsonl"
    rows = [json.loads(line) for line in index.read_text(encoding="utf-8").splitlines()]
    rows.append(synthetic_corpus.section(
        "C9999A00001", "0004", "5-20\u00e9",
        "A synthetic d\u00e9duction applies to the N\u00fa\u00f1ez levy.",
        act=synthetic_corpus.LEVY_ACT,
    ))
    index.write_text(
        "".join(json.dumps(row, ensure_ascii=ensure_ascii) + "\n" for row in rows),
        encoding="utf-8",
    )
    assert ("\\u00e9" in index.read_text(encoding="utf-8")) is ensure_ascii

    result = call("search_tax_legislation", query="d\u00e9duction")
    assert [match["row_id"] for match in result["matches"]] == [ACCENTED_ROW_ID]
    read = call("read_tax_legislation_section", row_id=ACCENTED_ROW_ID)
    assert "N\u00fa\u00f1ez" in read["section"]["text"]


@pytest.mark.parametrize(
    ("section", "escaped"), [("5/10", "5\\/10"), ('5"10', '5\\"10'), ("5\\10", "5\\\\10")]
)
def test_an_escaped_row_id_reads_back_without_neighbours(tmp_path, monkeypatch, section, escaped):
    """JSON may spell "/" as "\\/" and must escape a quote or backslash; search returned such
    a row_id and a default read, which looked for the decoded id in the raw line, lost it."""
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    synthetic_corpus.build(tmp_path)
    index = tmp_path / "markdown" / "C9999A00001" / "sections.jsonl"
    row = synthetic_corpus.section(
        "C9999A00001", "0004", section, "A synthetic apportionment applies.",
        act=synthetic_corpus.LEVY_ACT,
    )
    line = json.dumps(row, ensure_ascii=True).replace("/", "\\/") + "\n"
    assert escaped in line and "\\u" not in line
    with index.open("a", encoding="utf-8") as stream:
        stream.write(line)
    row_id = f"C9999A00001:0004:{section}"

    result = call("search_tax_legislation", query="apportionment")
    assert [match["row_id"] for match in result["matches"]] == [row_id]
    read = call("read_tax_legislation_section", row_id=row_id)
    assert read["section"]["section"] == section
    assert read["before"] == [] and read["after"] == []


def test_a_linked_markdown_directory_is_refused_by_read_as_well_as_search(tmp_path, monkeypatch):
    """A direct read followed a link to markdown that search had already refused."""
    real = synthetic_corpus.build(tmp_path / "real")
    root = tmp_path / "root"
    root.mkdir()
    try:
        os.symlink(real / "markdown", root / "markdown", target_is_directory=True)
    except (OSError, NotImplementedError) as exc:  # pragma: no cover - no symlink privilege
        pytest.skip(f"symbolic links unavailable: {exc}")
    (root / "sources.json").write_bytes((real / "sources.json").read_bytes())
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(root))

    with pytest.raises(ToolError):
        call("read_tax_legislation_section", row_id="C9999A00001:0003:5-15")
    with pytest.raises(ToolError):
        call("search_tax_legislation", query="synthetic levy rate")


def test_read_widens_to_the_provisions_either_side(corpus):
    alone = call("read_tax_legislation_section", row_id="C9999A00001:0002:5-10")

    assert alone["before"] == [] and alone["after"] == []

    widened = call("read_tax_legislation_section", row_id="C9999A00001:0002:5-10", neighbours=1)

    assert [row["row_id"] for row in widened["before"]] == ["C9999A00001:0001:1"]
    assert [row["row_id"] for row in widened["after"]] == ["C9999A00001:0003:5-15"]
    assert widened["after"][0]["text"] == "A synthetic levy exemption applies to a small entity."
    assert widened["after"][0]["attribution"] == ATTRIBUTION
    assert widened["section"]["row_id"] == "C9999A00001:0002:5-10"


def test_neighbours_stop_at_the_edges_of_the_title(corpus):
    result = call("read_tax_legislation_section", row_id="C9999A00001:0001:1", neighbours=5)

    assert result["before"] == []
    assert [row["row_id"] for row in result["after"]] == [
        "C9999A00001:0002:5-10", "C9999A00001:0003:5-15"
    ]


def test_a_neighbour_is_truncated_like_a_search_match(corpus):
    result = call("read_tax_legislation_section", row_id="C9999A00002:0001:2", neighbours=1)
    neighbour = result["after"][0]

    assert len(neighbour["text"]) == 1200
    assert neighbour["total_chars"] == synthetic_corpus.LONG_TEXT_CHARS
    assert any("truncated" in caveat for caveat in neighbour["caveats"])


@pytest.mark.parametrize("neighbours", [-1, 6, "1"])
def test_neighbours_outside_the_bound_are_rejected(corpus, neighbours):
    with pytest.raises(ToolError):
        call("read_tax_legislation_section", row_id="C9999A00001:0002:5-10",
             neighbours=neighbours)


def test_a_definition_carries_its_entry_and_the_dictionary_citation(corpus):
    result = call("define_tax_term", term="small entity")
    first = result["definitions"][0]

    assert first["match"] == "exact"
    assert first["head"] == "small entity"
    assert first["text"] == (
        "small entity: an entity is a small entity for a year if:\n\n"
        "- (a) its *assessable amount for the year is below the cap; and\n\n"
        "- (b) it is not a *large entity."
    )
    assert first["row_id"] == "C9999A00004:0002:2"
    assert first["act"] == "Synthetic Glossary Act 2099"
    assert first["section"] == "2"
    assert first["compilation_date"] == "2098-07-01"
    assert first["register_page"] == "https://example.invalid/C9999A00004/latest"
    assert first["attribution"] == ATTRIBUTION
    assert [(entry["head"], entry["match"]) for entry in result["definitions"]] == [
        ("small entity", "exact"), ("small entity cap, for a year", "partial")
    ]
    assert result["has_more"] is False
    assert "undefined" in result["notice"]
    assert result["corpus"]["licence"] == "CC BY 4.0"


def test_a_note_stays_with_the_definition_it_follows(corpus):
    result = call("define_tax_term", term="assessable amount")

    assert result["definitions"][0]["text"] == (
        "assessable amount means the amount an entity reports for the year.\n\n"
        "Note: The amount is reported on the approved form."
    )
    # "(2) A term used in a note ..." is a subsection, not a definition head.
    assert not call("define_tax_term", term="term used")["definitions"]


def test_lettered_conditions_stay_with_the_definition_they_complete(corpus):
    """"(a)" and "(b)" paragraphs were read as subsection labels and dropped without a caveat."""
    result = call("define_tax_term", term="qualifying receipt")

    assert result["definitions"][0]["text"] == (
        "qualifying receipt means a receipt if:\n\n"
        "(a) it is issued to the entity; and\n\n"
        "(b) it is dated in the year."
    )
    assert not call("define_tax_term", term="term used")["definitions"]


def test_a_qualified_head_and_a_non_breaking_hyphen_still_match_exactly(corpus):
    cap = call("define_tax_term", term="Small Entity Cap")["definitions"][0]
    tagged = call("define_tax_term", term="165-cc tagged asset")["definitions"][0]

    assert cap["match"] == "exact" and cap["head"] == "small entity cap, for a year"
    assert tagged["match"] == "exact" and tagged["head"] == "165\u2011CC tagged asset"


def test_a_superseded_dictionary_is_left_out_unless_asked_for(corpus):
    assert not call("define_tax_term", term="old term")["definitions"]

    hit = call("define_tax_term", term="old term", in_force_only=False)["definitions"][0]

    assert hit["match"] == "exact"
    assert hit["version_is_current"] is False
    assert any("not the current version" in caveat for caveat in hit["caveats"])


def test_definitions_filter_by_act_and_put_the_exact_match_first(corpus):
    assert not call("define_tax_term", term="entity", act="levy act")["definitions"]

    page = call("define_tax_term", term="entity", act="glossary act", limit=1)

    assert [entry["head"] for entry in page["definitions"]] == ["entity"]
    assert page["has_more"] is True


def test_a_word_outside_a_dictionary_section_is_not_a_definition(corpus):
    # Every Levy Act provision mentions the levy; none of them is a dictionary.
    assert not call("define_tax_term", term="levy")["definitions"]
    # An operative section headed "Extended definition of ..." is not a dictionary
    # either, so its opening sentence is not an entry for the words it contains.
    assert not call("define_tax_term", term="covered body")["definitions"]
    assert not call("define_tax_term", term="body")["definitions"]


def test_a_definition_beyond_the_partial_cap_is_reported_not_returned(corpus, monkeypatch):
    monkeypatch.setattr(corpus_module, "MAX_DEFINITIONS", 1)

    result = call("define_tax_term", term="entity", limit=20)

    assert [entry["match"] for entry in result["definitions"]] == ["exact", "partial"]
    assert result["has_more"] is True


def test_a_term_without_a_word_is_refused(corpus):
    with pytest.raises(ToolError):
        call("define_tax_term", term=" ")


def test_a_malformed_line_beside_the_cited_row_costs_no_neighbour_slot(corpus):
    index = corpus / "markdown" / "C9999A00001" / "sections.jsonl"
    rows = index.read_text(encoding="utf-8").splitlines()
    index.write_text(
        "\n".join([rows[0], "{not json", rows[1], '["not", "an", "object"]', rows[2]]) + "\n",
        encoding="utf-8",
    )

    result = call("read_tax_legislation_section", row_id="C9999A00001:0002:5-10", neighbours=1)

    assert [row["row_id"] for row in result["before"]] == ["C9999A00001:0001:1"]
    assert [row["row_id"] for row in result["after"]] == ["C9999A00001:0003:5-15"]


def test_a_definition_lookup_refuses_a_corpus_past_the_scan_bounds(corpus, monkeypatch):
    monkeypatch.setattr(corpus_module, "MAX_CORPUS_BYTES", 10)
    with pytest.raises(ToolError):
        call("define_tax_term", term="small entity")


def test_a_default_read_returns_no_context_even_past_an_escaped_row(corpus):
    # An index written with ensure_ascii=True spells a non-ASCII character as a JSON
    # escape, and such a line is parsed regardless of the row_id prefilter. That must
    # not turn a plain read into one with context nobody asked for.
    index = corpus / "markdown" / "C9999A00001" / "sections.jsonl"
    rows = [json.loads(line) for line in index.read_text(encoding="utf-8").splitlines()]
    rows.insert(2, synthetic_corpus.section("C9999A00001", "0002a", "5-12",
                                            "A r\u00e9sum\u00e9 of the levy.",
                                            act=synthetic_corpus.LEVY_ACT))
    index.write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")

    plain = call("read_tax_legislation_section", row_id="C9999A00001:0002:5-10")
    widened = call("read_tax_legislation_section", row_id="C9999A00001:0002:5-10", neighbours=1)

    assert plain["before"] == [] and plain["after"] == []
    assert [row["row_id"] for row in widened["after"]] == ["C9999A00001:0002a:5-12"]


def _row_ids(result):
    return [match["row_id"] for match in result["matches"]]


def test_a_provision_headed_with_the_phrase_outranks_corpus_order(corpus):
    """Results came back in register-id order, so a provision that only mentioned the
    expression in an earlier title buried the one that gives it its meaning."""
    result = call("search_tax_legislation", query="small entity")

    assert _row_ids(result) == [
        "C9999A00005:0002:8-5",
        "C9999A00001:0003:5-15",
        "C9999A00004:0002:2",
        "C9999A00004:0004:4",
    ]


def test_a_principal_act_comes_first_within_a_tier(corpus, monkeypatch):
    monkeypatch.setattr(corpus_module, "PRINCIPAL_ACTS", ("synthetic glossary act 2099",))

    result = call("search_tax_legislation", query="small entity")

    # The heading match still leads; the principal Act's body matches follow it.
    assert _row_ids(result) == [
        "C9999A00005:0002:8-5",
        "C9999A00004:0002:2",
        "C9999A00004:0004:4",
        "C9999A00001:0003:5-15",
    ]


@pytest.mark.parametrize(
    ("query", "row", "tier"),
    [
        ("small entity", {"heading": "8-5 Meaning of small entity"}, 0),
        ("small entity", {"heading": "9 Entity that is small"}, 1),
        ("small entity", {"heading": "4 Other", "text": "a *small entity for the year"}, 2),
        ("small entity", {"heading": "4 Other", "text": "a small or large entity"}, 3),
        # Statutes print U+2011 in labels; a caller types a plain hyphen.
        ("40-230 car limit", {"heading": "40\u2011230 Car limit"}, 0),
        ("write-off", {"heading": "1 Other", "text": "the write\u2011off applies"}, 2),
        # A heading word that only contains a query word is no heading match.
        ("car limit", {"heading": "9 Scar limitation", "text": "a car limit applies"}, 2),
        ("car limit", {"heading": "9 Scar limitation", "text": "scar limitation"}, 3),
    ],
)
def test_ranking_tiers(query, row, tier):
    rank = corpus_module._ranking(
        corpus_module._terms(query, "query"), ("heading",), ("text",)
    )

    assert rank(row)[0] == tier


def test_ranked_pages_cover_every_match_once(corpus):
    whole = _row_ids(call("search_tax_legislation", query="synthetic", limit=20))
    paged, offset = [], 0
    while offset is not None:
        page = call("search_tax_legislation", query="synthetic", limit=2, offset=offset)
        paged += _row_ids(page)
        offset = page["next_offset"]

    assert paged == whole
    assert len(set(whole)) == len(whole) > 2


def test_a_search_with_no_match_suggests_statutory_wording(corpus):
    empty = call("search_tax_legislation", query="quantum widget")

    assert not empty["matches"]
    assert "word a concept differently" in empty["notice"]
    assert "word a concept differently" not in call(
        "search_tax_legislation", query="small entity"
    )["notice"]


def test_a_long_provision_is_read_in_parts(corpus):
    row_id = "C9999A00002:0002:3"
    first = call("read_tax_legislation_section", row_id=row_id)

    assert first["start"] == 0
    assert first["next_start"] == 12000
    assert len(first["section"]["text"]) == 12000
    assert "characters 0 to 12000 of 20000" in first["section"]["caveats"][0]

    rest = call("read_tax_legislation_section", row_id=row_id, start=first["next_start"])

    assert rest["start"] == 12000
    assert rest["next_start"] is None
    assert len(rest["section"]["text"]) == synthetic_corpus.LONG_TEXT_CHARS - 12000
    assert rest["section"]["total_chars"] == synthetic_corpus.LONG_TEXT_CHARS
    assert "characters 12000 to 20000 of 20000" in rest["section"]["caveats"][0]


def test_a_short_provision_read_whole_carries_no_part_caveat(corpus):
    result = call("read_tax_legislation_section", row_id="C9999A00001:0003:5-15")

    assert result["next_start"] is None
    assert result["section"]["caveats"] == []

    tail = call("read_tax_legislation_section", row_id="C9999A00001:0003:5-15", start=2)

    assert tail["section"]["text"] == "synthetic levy exemption applies to a small entity."
    assert tail["next_start"] is None
    assert "characters 2 to 53 of 53" in tail["section"]["caveats"][0]


@pytest.mark.parametrize("start", [20000, 25000, -1, "0"])
def test_a_start_outside_the_provision_is_refused(corpus, start):
    with pytest.raises(ToolError):
        call("read_tax_legislation_section", row_id="C9999A00002:0002:3", start=start)


def _add_relief_dictionary(corpus):
    index = corpus / "markdown" / "C9999A00005" / "sections.jsonl"
    rows = [json.loads(line) for line in index.read_text(encoding="utf-8").splitlines()]
    rows.append(synthetic_corpus.section(
        "C9999A00005", "0003", "3",
        "small entity has the meaning given by section 8-5.\n\n"
        "small entity turnover means the turnover worked out under section 8-5.",
        act=synthetic_corpus.RELIEF_ACT, heading="3 Definitions",
    ))
    synthetic_corpus.write(index, rows)


def test_definitions_put_a_principal_act_first(corpus, monkeypatch):
    _add_relief_dictionary(corpus)

    def sections():
        return [entry["row_id"] for entry in
                call("define_tax_term", term="small entity")["definitions"]
                if entry["match"] == "exact"]

    assert sections() == ["C9999A00004:0002:2", "C9999A00005:0003:3"]
    monkeypatch.setattr(corpus_module, "PRINCIPAL_ACTS", ("synthetic relief act 2099",))
    assert sections() == ["C9999A00005:0003:3", "C9999A00004:0002:2"]


def test_the_partial_cap_keeps_the_best_ranked_definition(corpus, monkeypatch):
    """The cap kept the first partial matches the scan met, not the best ranked."""
    _add_relief_dictionary(corpus)
    # A partial match in the first title, so the scan meets two before the best one
    # and a cap that stopped taking entries once full would keep the wrong ones.
    index = corpus / "markdown" / "C9999A00001" / "sections.jsonl"
    rows = [json.loads(line) for line in index.read_text(encoding="utf-8").splitlines()]
    rows.append(synthetic_corpus.section(
        "C9999A00001", "0004", "2", "small entity threshold means the amount in section 5-15.",
        act=synthetic_corpus.LEVY_ACT, heading="2 Definitions",
    ))
    synthetic_corpus.write(index, rows)
    monkeypatch.setattr(corpus_module, "MAX_DEFINITIONS", 1)
    monkeypatch.setattr(corpus_module, "PRINCIPAL_ACTS", ("synthetic relief act 2099",))

    result = call("define_tax_term", term="small entity", limit=20)
    partial = [entry for entry in result["definitions"] if entry["match"] == "partial"]

    assert [entry["head"] for entry in partial] == ["small entity turnover"]
    assert result["has_more"] is True


def test_an_unconfigured_corpus_tells_the_caller_not_to_retry(monkeypatch):
    monkeypatch.delenv("AUS_ACCOUNTING_CORPUS_ROOT", raising=False)
    with pytest.raises(ToolError, match="do not retry"):
        call("search_tax_legislation", query="levy")


def test_an_index_that_is_not_utf8_is_an_input_error_while_ranking(corpus):
    index = corpus / "markdown" / "C9999A00005" / "sections.jsonl"
    index.write_bytes(index.read_bytes() + b"\xff\xfe small entity\n")

    with pytest.raises(ToolError, match="UTF-8"):
        call("search_tax_legislation", query="small entity")


def test_a_rate_phrase_is_not_formed_across_heading_and_topic(corpus):
    """Heading and topic were joined before phrase matching, so a heading ending in
    "cap" and a topic starting with "rate" made a tier-0 phrase that neither holds."""
    path = corpus / "rates" / "rates.jsonl"
    rows = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    straddle = synthetic_corpus.rate(
        "R00003", "rate review", "No figure is stated here.",
        amounts=[], years=[], section_label="9-30",
    )
    straddle["heading"] = "9-30 Synthetic cap"
    phrase = synthetic_corpus.rate(
        "R00004", "levies", "The cap rate is 5% of the assessable amount.",
        amounts=["5%"], years=["2098-99"], section_label="9-40",
    )
    phrase["heading"] = "9-40 Other"
    synthetic_corpus.write(path, rows + [straddle, phrase])

    ranked = [row["rate_id"] for row in call("search_tax_rates", query="cap rate")["matches"]]

    assert ranked[0] == "R00004"
    assert set(ranked) == {"R00002", "R00003", "R00004"}


@pytest.mark.parametrize(
    ("row", "tier"),
    [
        ({"heading": "9-30 Synthetic cap", "topic": "rate review"}, 3),
        ({"heading": "9-30 Synthetic cap", "topic": "cap rate review"}, 0),
        ({"heading": "9-30 Rate of the cap", "topic": "levies"}, 1),
    ],
)
def test_rate_heading_fields_rank_separately(row, tier):
    rank = corpus_module._ranking(["cap", "rate"], ("heading", "topic"), ("content",))

    assert rank(row)[0] == tier


def test_hidden_folders_and_stray_files_under_markdown_are_passed_over(corpus):
    (corpus / "markdown" / ".cache").mkdir()
    (corpus / "markdown" / ".cache" / "sections.jsonl").write_text("{}\n", encoding="utf-8")
    (corpus / "markdown" / "README.txt").write_text("Synthetic levy rate notes.", encoding="utf-8")

    result = call("search_tax_legislation", query="synthetic levy rate")

    assert result["matches"][0]["row_id"] == "C9999A00001:0002:5-10"  # nosec B101: pytest outcome assertion


def test_a_manifest_that_is_not_an_object_carries_no_provenance(corpus):
    (corpus / "sources.json").write_text("[]", encoding="utf-8")

    assert call("search_tax_legislation", query="synthetic levy rate")["corpus"] == {}  # nosec B101: pytest outcome assertion


def test_a_manifest_without_attribution_keeps_its_other_facts(corpus):
    (corpus / "sources.json").write_text(
        json.dumps({"corpus": "Synthetic statutes", "retrieved": "2099-01-01"}), encoding="utf-8"
    )

    provenance = call("search_tax_legislation", query="synthetic levy rate")["corpus"]

    assert provenance == {"corpus": "Synthetic statutes", "retrieved": "2099-01-01"}  # nosec B101: pytest outcome assertion


def test_reading_an_index_that_is_not_utf8_is_an_input_error(corpus):
    index = corpus / "markdown" / "C9999A00001" / "sections.jsonl"
    index.write_bytes(b"\xff\xfe" + index.read_bytes())

    with pytest.raises(ToolError, match="Cannot read that UTF-8 JSONL index"):
        call("read_tax_legislation_section", row_id="C9999A00001:0002:5-10")


def test_a_definition_lookup_over_an_index_that_is_not_utf8_is_an_input_error(corpus):
    index = corpus / "markdown" / "C9999A00004" / "sections.jsonl"
    index.write_bytes(index.read_bytes() + b"\xff\xfe small entity\n")

    with pytest.raises(ToolError, match="Cannot read a UTF-8 JSONL index"):
        call("define_tax_term", term="small entity")


def test_the_act_filter_for_definitions_is_not_satisfied_by_the_heading(corpus):
    # "Dictionary" is in the dictionary section's heading, never in its act.
    assert call("define_tax_term", term="entity", act="dictionary")["definitions"] == []  # nosec B101: pytest outcome assertion


def test_a_dictionary_paragraph_before_the_first_definition_is_not_part_of_one():
    text = "This Act uses the following expressions.\n\nlevy means the synthetic levy."

    assert list(corpus_module._definitions(text)) == [("levy", "levy means the synthetic levy.")]  # nosec B101: pytest outcome assertion


def test_fts_index_parity_with_streaming_scan_on_edge_cases(tmp_path, monkeypatch):
    """FTS5 candidate selection matches streaming scan identically across edge cases."""
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    index = tmp_path / "markdown" / "C9999A00099" / "sections.jsonl"
    rows = [
        synthetic_corpus.section(
            "C9999A00099", "0001", "40-880",
            "Write-off for 40-880 foo_bar alpha bravo charlie delta echo foxtrot golf 2026.",
            act="Income Tax Assessment Act 1997", heading="40-880 Write-off",
        ),
        synthetic_corpus.section(
            "C9999A00099", "0002", "2",
            "A trustee must not lodge a return and cannot claim a car.",
            act="Synthetic Levy Act 2099", heading="2 Duties",
        ),
        synthetic_corpus.section(
            "C9999A00099", "0003", "3",
            "A trustee must lodge a return and can claim a car.",
            act="Synthetic Levy Act 2099", heading="3 Positive",
        ),
        synthetic_corpus.section(
            "C9999A00099", "0004", "4",
            "A Stra\u00dfe caf\u00e9 d\u00e9duction for alpha bravo charlie delta echo.",
            act="Synthetic Levy Act 2099", heading="4 Unicode",
        ),
        synthetic_corpus.section(
            "C9999A00099", "0005", "5",
            "NFD cafe\u0301 and \u0130 with tax\u20ba and tax\u2066return boundaries.",
            act="Synthetic Levy Act 2099", heading="5 Combining and symbols",
        ),
    ]
    index.parent.mkdir(parents=True, exist_ok=True)
    raw = (
        "".join(json.dumps(r, ensure_ascii=True) + "\n" for r in rows)
        + "{malformed\n"
        + "[]\n"
    )
    index.write_text(raw, encoding="utf-8")
    # Also include a title index with no valid rows to cover empty batch handling.
    empty = tmp_path / "markdown" / "C9999A00098" / "sections.jsonl"
    empty.parent.mkdir(parents=True, exist_ok=True)
    empty.write_text("\n{not json\n", encoding="utf-8")

    queries = [
        "40-880 write-off",
        "foo_bar",
        "must lodge",
        "must not lodge",
        "can claim",
        "cannot claim",
        "can not claim",
        "strasse",
        "d\u00e9duction",
        "cafe",
        "tax",
        "return",
        "alpha bravo charlie delta echo foxtrot golf 2026",
        "alpha bravo charlie delta echo foxtrot golf",
        "alpha bravo charlie delta echo foxtrot golf 2099",
        "can lodge",
    ]
    for query in queries:
        indexed = corpus_module.search_sections(query, 10, 0)
        monkeypatch.setattr(corpus_module, "_fts_clauses", lambda *_, **__: None)
        streamed = corpus_module.search_sections(query, 10, 0)
        monkeypatch.undo()
        monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
        assert indexed == streamed, f"mismatch for query {query!r}"  # nosec B101
    # Direct single-letter 'i' check for Turkish dotted capital I ('İ'.casefold() -> 'i\u0307').
    assert [
        m["section"] for m in corpus_module.search_sections("i", 10, 0)["matches"]
    ] == ["5"]  # nosec B101


def test_fts_cache_invalidates_on_change_and_bounds_entries(tmp_path, monkeypatch):
    """Modifying an index file invalidates its cache entry; LRU closes evicted DBs cleanly."""
    import gc
    import warnings

    corpus_module._clear_fts_cache()
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    index = tmp_path / "markdown" / "C9999A00077" / "sections.jsonl"
    synthetic_corpus.write(index, [
        synthetic_corpus.section("C9999A00077", "0001", "1", "Initial token zebra.",
                                 act=synthetic_corpus.LEVY_ACT),
    ])
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always", ResourceWarning)
        assert len(corpus_module.search_sections("zebra", 5, 0)["matches"]) == 1  # nosec B101

        synthetic_corpus.write(index, [
            synthetic_corpus.section("C9999A00077", "0001", "1", "Updated token quokka.",
                                     act=synthetic_corpus.LEVY_ACT),
        ])
        stat = index.stat()
        os.utime(index, ns=(stat.st_atime_ns, stat.st_mtime_ns + 1_000_000_000))
        assert corpus_module.search_sections("zebra", 5, 0)["matches"] == []  # nosec B101
        assert len(corpus_module.search_sections("quokka", 5, 0)["matches"]) == 1  # nosec B101

        # Evict older entries once more than _FTS_CACHE_MAX corpora are indexed.
        for i in range(corpus_module._FTS_CACHE_MAX + 2):
            sub = tmp_path / f"evict_{i}"
            sub_idx = sub / "markdown" / "C9999A00001" / "sections.jsonl"
            synthetic_corpus.write(sub_idx, [
                synthetic_corpus.section("C9999A00001", "0001", "1", f"Token evict{i}.",
                                         act=synthetic_corpus.LEVY_ACT),
            ])
            monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(sub))
            corpus_module.search_sections(f"evict{i}", 5, 0)
        assert len(corpus_module._FTS_CACHE) <= corpus_module._FTS_CACHE_MAX  # nosec B101

        # Overwrite of an existing key closes the displaced index without warning.
        sub_last = tmp_path / "evict_0" / "markdown" / "C9999A00001" / "sections.jsonl"
        corpus_module._clear_fts_cache()
        real_new = corpus_module._new_fts_conn

        def insert_then_return():
            return real_new()

        monkeypatch.setattr(corpus_module, "_new_fts_conn", insert_then_return)
        # Closed index returns None cleanly on concurrent eviction fallback.
        closed = corpus_module._corpus_fts_index([sub_last], corpus_module.SECTION_FIELDS)
        # Trigger fallback when query() returns None.
        monkeypatch.setattr(corpus_module, "_fts_clauses", lambda *_, **__: ['"evict0"'])
        closed.close()
        assert closed.query(["evict0"], ['"evict0"'], is_partial=False) is None  # nosec B101
        closed.close()  # idempotent
        monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path / "evict_0"))
        assert len(corpus_module.search_sections("evict0", 5, 0)["matches"]) == 1  # nosec B101

        # Unexpected exception during index build closes the connection before re-raising.
        def fail_decode(_):
            raise RuntimeError("boom")

        corpus_module._clear_fts_cache()
        monkeypatch.setattr(corpus_module, "_decode_row_bytes", fail_decode)
        with pytest.raises(RuntimeError, match="boom"):
            corpus_module._corpus_fts_index([sub_last], corpus_module.SECTION_FIELDS)
        monkeypatch.undo()
        corpus_module._clear_fts_cache()
        gc.collect()
    assert [w for w in caught if issubclass(w.category, ResourceWarning)] == []  # nosec B101


def test_fts_cache_closes_displaced_duplicate_key(tmp_path, monkeypatch):
    """If two builders race on the same key, the displaced index is closed cleanly."""
    import gc
    import warnings

    corpus_module._clear_fts_cache()
    index = tmp_path / "markdown" / "C9999A00078" / "sections.jsonl"
    synthetic_corpus.write(index, [
        synthetic_corpus.section("C9999A00078", "0001", "1", "Race token.",
                                 act=synthetic_corpus.LEVY_ACT),
    ])
    real_decode = corpus_module._decode_row_bytes
    inserted = False

    def race_insert(raw):
        nonlocal inserted
        if not inserted:
            inserted = True
            sig = corpus_module._signature([index])
            key = (corpus_module.SECTION_FIELDS, sig)
            conn = corpus_module._new_fts_conn()
            corpus_module._FTS_CACHE[key] = corpus_module._CorpusIndex(
                conn, corpus_module.array("I"), corpus_module.array("Q"), 0
            )
        return real_decode(raw)

    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always", ResourceWarning)
        monkeypatch.setattr(corpus_module, "_decode_row_bytes", race_insert)
        corpus_module._corpus_fts_index([index], corpus_module.SECTION_FIELDS)
        corpus_module._clear_fts_cache()
        gc.collect()
    assert [w for w in caught if issubclass(w.category, ResourceWarning)] == []  # nosec B101


def test_fts_read_errors_raise_input_error(tmp_path, monkeypatch):
    """Invalid UTF-8 on index build and deleted/bad files on candidate read raise InputError."""
    monkeypatch.setenv("AUS_ACCOUNTING_CORPUS_ROOT", str(tmp_path))
    index = tmp_path / "markdown" / "C9999A00066" / "sections.jsonl"
    index.parent.mkdir(parents=True, exist_ok=True)
    index.write_bytes(b"\xff\xfe invalid\n")
    with pytest.raises(corpus_module.InputError, match="Cannot read a UTF-8 JSONL index"):
        corpus_module.search_sections("invalid", 5, 0)

    # Fallback streaming scan OSError raises InputError.
    synthetic_corpus.write(index, [
        synthetic_corpus.section("C9999A00066", "0001", "1", "Caf\u00e9 levy.",
                                 act=synthetic_corpus.LEVY_ACT),
    ])
    real_rows = corpus_module._rows

    def boom(*args, **kwargs):
        raise OSError("synthetic failure")

    monkeypatch.setattr(corpus_module, "_rows", boom)
    with pytest.raises(corpus_module.InputError, match="Cannot read a UTF-8 JSONL index"):
        corpus_module.search_sections("caf\u00e9", 5, 0)
    monkeypatch.setattr(corpus_module, "_rows", real_rows)

    # Candidate read OSError after index build raises InputError.
    corpus_module.search_sections("levy", 5, 0)
    cached_index = corpus_module._corpus_fts_index([index], corpus_module.SECTION_FIELDS)
    missing = tmp_path / "markdown" / "C9999A00066" / "gone.jsonl"
    with pytest.raises(corpus_module.InputError, match="Cannot read a UTF-8 JSONL index"):
        list(corpus_module._iter_candidates(cached_index, [missing], [0]))

    # Candidate line turned malformed JSON is skipped safely.
    index.write_text("{broken json\n", encoding="utf-8")
    assert list(corpus_module._iter_candidates(cached_index, [index], [0])) == []  # nosec B101
