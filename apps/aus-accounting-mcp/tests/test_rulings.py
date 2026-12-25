# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Synthetic checks for cited retrieval from configured ATO rulings runs.

Every run here is fabricated in the shape the corpus builder's rulings stage writes.
The real runs are the operator's own folder and never enter this repository.
"""

import asyncio
import json
import os
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator
from mcp.server.mcpserver.exceptions import ToolError

import synthetic_rulings as fixture
from aus_accounting_mcp import rulings as rulings_module
from aus_accounting_mcp.errors import InputError
from aus_accounting_mcp.server import mcp

SCHEMAS = {tool.name: tool.output_schema for tool in asyncio.run(mcp.list_tools())}


def call(name, **arguments):
    result = asyncio.run(mcp.call_tool(name, arguments))
    payload = result.structured_content
    Draft202012Validator(SCHEMAS[name]).validate(payload)
    return payload


@pytest.fixture
def runs(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path))
    return fixture.build(tmp_path)


def _rewrite_manifest(run: Path, change) -> None:
    path = run / "manifest.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    change(manifest)
    path.write_text(json.dumps(manifest), encoding="utf-8")


def _rewrite_rows(run: Path, change) -> None:
    path = run / "rulings.jsonl"
    rows = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    rows = change(rows)
    path.write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")


def test_search_returns_a_citable_paragraph_from_the_serving_run(runs):
    result = call("search_ato_rulings", query="synthetic reimbursement agreement")
    top = result["matches"][0]

    assert top["row_ref"] == f"{fixture.NEWER_RUN}|{fixture.RULING}|2"
    assert top["paragraph"] == "2"
    assert top["family"] == "Taxation Ruling"
    assert top["serving"] is True
    assert top["fetched_on"] == "2099-02-01"
    assert top["withdrawal_status"] == "UNKNOWN"
    assert top["withdrawal_notice"] == ""
    assert top["source_url"].endswith(fixture.RULING)
    assert "OLDER COPY" not in json.dumps(result["matches"])
    corpus = result["corpus"]
    assert corpus["runs_configured"] == 2
    assert corpus["documents_serving"] == 4
    assert corpus["documents_withheld"] == 1
    assert corpus["reuse_notices"][0]["notice"] == fixture.NOTICE
    assert "non_endorsement" not in corpus
    assert "not been assessed" in result["notice"]


def test_a_later_exclusion_withholds_the_earlier_copy(runs):
    assert not call("search_ato_rulings", query="synthetic withheld expense")["matches"]

    # The older run holds the ruling (lines 1-3), the guideline (4-5), then this.
    # A row_ref kept from before the exclusion must not reach the withheld text.
    older = f"{fixture.OLDER_RUN}|{fixture.EDITED_OLD}|6"
    with pytest.raises(ToolError, match="excluded that document"):
        call("read_ato_ruling", row_ref=older)


def _withdrawal_run(runs, notice):
    record, rows = fixture.ruling("2099-03-01", second="synthetic withdrawal evidence")
    metadata = {"withdrawal_status": "NOTICE_PRESENT", "withdrawal_notice": notice}
    record.update(metadata)
    for row in rows:
        row.update(metadata)
    return fixture.write_run(runs / "run-2099-03-01", "2099-03-01", [(record, rows)])


def test_captured_withdrawal_notice_is_citable_and_never_live_status(runs):
    notice = "This fabricated ruling is withdrawn from the stated date; earlier facts differ."
    _withdrawal_run(runs, notice)
    match = call("search_ato_rulings", query="synthetic withdrawal evidence")["matches"][0]
    assert match["withdrawal_status"] == "NOTICE_PRESENT"
    assert match["withdrawal_notice"] == notice
    assert match["fetched_on"] == "2099-03-01"
    assert any("applicable period" in caveat for caveat in match["caveats"])
    read = call("read_ato_ruling", row_ref=match["row_ref"])["paragraph"]
    assert read["withdrawal_status"] == "NOTICE_PRESENT"
    assert read["withdrawal_notice"] == notice


def test_a_withdrawal_notice_ranks_later_within_its_tier_and_is_kept(runs):
    withdrawn, withdrawn_rows = fixture.ruling("2099-03-01", second="synthetic tie evidence")
    metadata = {"withdrawal_status": "NOTICE_PRESENT", "withdrawal_notice": "Withdrawn."}
    withdrawn.update(metadata)
    for row in withdrawn_rows:
        row.update(metadata)
    # Same family and tier, written after the withdrawn ruling in the same run.
    current = fixture.document(
        "TXR/TR20992/NAT/ATO/00001", "Taxation Ruling", "TR 2099/2 - Income tax: synthetic tie",
        [("1", "Ruling", "synthetic tie evidence")], fetched_on="2099-03-01",
    )
    fixture.write_run(runs / "run-2099-03-01", "2099-03-01", [(withdrawn, withdrawn_rows), current])

    result = call("search_ato_rulings", query="synthetic tie evidence")
    assert [match["withdrawal_status"] for match in result["matches"]] == [
        "UNKNOWN", "NOTICE_PRESENT"
    ]
    assert "withdrawal notice" in result["corpus"]["ranking"]


def test_long_withdrawal_notice_reports_truncation(runs):
    notice = "withdrawal evidence " * 800
    _withdrawal_run(runs, notice)
    match = call("search_ato_rulings", query="synthetic withdrawal evidence")["matches"][0]
    assert match["withdrawal_notice"] == notice[:rulings_module.SEARCH_TEXT_CHARS]
    assert any("Withdrawal notice is truncated" in caveat for caveat in match["caveats"])


@pytest.mark.parametrize("metadata", [
    {"withdrawal_status": None},
    {"withdrawal_status": "CURRENT"},
    {"withdrawal_status": "NOTICE_PRESENT", "withdrawal_notice": ""},
    {"withdrawal_status": "UNKNOWN", "withdrawal_notice": "withdrawn"},
    {"withdrawal_notice": False},
])
def test_invalid_withdrawal_metadata_is_refused(runs, metadata):
    _rewrite_manifest(_older(runs), lambda m: m["documents"][0].update(metadata))
    with pytest.raises(InputError, match="withdrawal metadata"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_withdrawal_metadata_must_agree_with_the_manifest(runs):
    _rewrite_rows(_older(runs), lambda rows: [dict(
        rows[0], withdrawal_status="NOTICE_PRESENT", withdrawal_notice="A notice."), *rows[1:]])
    with pytest.raises(InputError, match="disagrees with its manifest"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_replaced_copy_stays_readable_and_says_so(runs):
    excerpt = call("read_ato_ruling", row_ref=f"{fixture.OLDER_RUN}|{fixture.RULING}|2")

    assert excerpt["paragraph"]["text"].startswith("OLDER COPY")
    assert excerpt["paragraph"]["serving"] is False
    assert any("newer copy" in caveat for caveat in excerpt["paragraph"]["caveats"])


def test_edited_private_advice_always_carries_the_reliance_caveat(runs):
    result = call("search_ato_rulings", query="synthetic boat")
    assert result["matches"]
    for match in result["matches"]:
        assert match["family"] == "Edited version of private advice"
        assert any("cannot be relied on by anyone" in caveat for caveat in match["caveats"])
        assert any("not an ATO pinpoint" in caveat for caveat in match["caveats"])

    read = call("read_ato_ruling", row_ref=result["matches"][0]["row_ref"], neighbours=1)
    for paragraph in [read["paragraph"], *read["before"], *read["after"]]:
        assert any("cannot be relied on by anyone" in caveat for caveat in paragraph["caveats"])


def test_family_filter_and_display_order(runs):
    both = call("search_ato_rulings", query="synthetic reimbursement")
    families = [match["family"] for match in both["matches"]]
    assert "Practical Compliance Guideline" in families
    assert families.index("Taxation Ruling") < families.index("Practical Compliance Guideline")
    assert "not a statement of legal authority" in both["corpus"]["ranking"]

    only = call(
        "search_ato_rulings", query="synthetic reimbursement", family="compliance guideline"
    )
    assert {match["family"] for match in only["matches"]} == {"Practical Compliance Guideline"}


@pytest.mark.parametrize(
    "docid, family, citation",
    [
        ("COG/LCR20991/NAT/ATO/00001", "Law Companion Ruling", "LCR 2099/1"),
        ("GSD/GSTD20991/NAT/ATO/00001", "GST determination", "GSTD 2099/1"),
        (
            "GSD/GSTD20991/NAT/ATO/00001",
            "Goods and Services Tax Determination",
            "GSTD 2099/1",
        ),
    ],
)
def test_every_family_the_rulings_stage_writes_is_served(
    tmp_path, monkeypatch, docid, family, citation
):
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path))
    fixture.write_run(
        tmp_path / "run-2099-03-01", "2099-03-01",
        [fixture.document(
            docid, family, f"{citation} - Synthetic supply of fabricated goods",
            [("1", "Ruling", "A fabricated supply is synthetic.")],
            fetched_on="2099-03-01",
        )],
    )
    [match] = call("search_ato_rulings", query=citation)["matches"]
    assert (match["docid"], match["family"]) == (docid, family)


@pytest.mark.parametrize(
    "family", ["GST determination", "Goods and Services Tax Determination", "gst determination"]
)
def test_either_label_of_a_gst_determination_filters_to_both(tmp_path, monkeypatch, family):
    # Runs before 16 November 2026 wrote the short label; the stage now writes the
    # Legal Database's name. Neither label holds the other's words.
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path))
    fixture.write_run(
        tmp_path / "run-2099-03-01", "2099-03-01",
        [fixture.document(
            f"GSD/GSTD2099{n}/NAT/ATO/00001", label, f"GSTD 2099/{n} - Synthetic supply",
            [("1", "Ruling", "A fabricated supply is synthetic.")],
            fetched_on="2099-03-01",
        ) for n, label in [
            (1, "GST determination"), (2, "Goods and Services Tax Determination"),
        ]] + [fixture.document(
            "TXD/TD20991/NAT/ATO/00001", "Taxation Determination",
            "TD 2099/1 - Synthetic supply",
            [("1", "Ruling", "A fabricated supply is synthetic.")],
            fetched_on="2099-03-01",
        )],
    )
    matches = call("search_ato_rulings", query="synthetic supply", family=family)["matches"]
    assert sorted(match["docid"] for match in matches) == [
        "GSD/GSTD20991/NAT/ATO/00001", "GSD/GSTD20992/NAT/ATO/00001",
    ]


def test_a_word_only_in_the_address_does_not_match(runs):
    # Every row's source_url holds "docid", and the prefilter reads the raw line.
    result = call("search_ato_rulings", query="docid")
    assert result["matches"] == []
    assert "No match is not evidence" in result["notice"]


def test_paging_is_stable(runs):
    first = call("search_ato_rulings", query="synthetic", limit=2)
    assert first["has_more"] is True
    second = call("search_ato_rulings", query="synthetic", limit=2, offset=first["next_offset"])
    refs = [match["row_ref"] for match in first["matches"] + second["matches"]]
    assert len(refs) == len(set(refs)) == 4


def test_neighbours_come_only_from_the_cited_document(runs):
    # The statement's first paragraph follows the ruling's last in the same run.
    read = call(
        "read_ato_ruling", row_ref=f"{fixture.NEWER_RUN}|{fixture.STATEMENT}|4", neighbours=2
    )
    assert read["before"] == []
    assert [paragraph["paragraph"] for paragraph in read["after"]] == ["2"]
    assert read["after"][0]["docid"] == fixture.STATEMENT

    ruling = call(
        "read_ato_ruling", row_ref=f"{fixture.NEWER_RUN}|{fixture.RULING}|3", neighbours=5
    )
    assert [paragraph["paragraph"] for paragraph in ruling["before"]] == ["1", "2"]
    assert ruling["after"] == []


def test_a_long_paragraph_is_read_in_parts(runs):
    row_ref = f"{fixture.NEWER_RUN}|{fixture.STATEMENT}|5"
    first = call("read_ato_ruling", row_ref=row_ref)
    assert first["next_start"] == 12000
    assert len(first["paragraph"]["text"]) == 12000
    assert first["paragraph"]["total_chars"] == fixture.LONG_TEXT_CHARS
    rest = call("read_ato_ruling", row_ref=row_ref, start=first["next_start"])
    assert rest["next_start"] is None
    assert len(rest["paragraph"]["text"]) == fixture.LONG_TEXT_CHARS - 12000
    with pytest.raises(ToolError, match="past the end"):
        call("read_ato_ruling", row_ref=row_ref, start=fixture.LONG_TEXT_CHARS)

    search = call("search_ato_rulings", query="ATO view")
    hit = next(match for match in search["matches"] if match["row_ref"] == row_ref)
    assert len(hit["text"]) == rulings_module.SEARCH_TEXT_CHARS
    assert any("truncated" in caveat for caveat in hit["caveats"])


@pytest.mark.parametrize(
    "row_ref, message",
    [
        ("not a ref", "row_ref returned by search"),
        (f"missing-run|{fixture.RULING}|1", "No rulings run with that name"),
        (f"{fixture.NEWER_RUN}|{fixture.GUIDELINE}|1", "holds no document with that docid"),
        (f"{fixture.NEWER_RUN}|{fixture.RULING}|4", "belongs to another document"),
        (f"{fixture.NEWER_RUN}|{fixture.RULING}|999", "No paragraph at that row_ref"),
        (f"{fixture.NEWER_RUN}|../../etc|1", "row_ref returned by search"),
    ],
)
def test_bad_row_refs_are_refused(runs, row_ref, message):
    with pytest.raises(ToolError, match=message):
        call("read_ato_ruling", row_ref=row_ref)


def test_a_single_run_can_be_configured_directly(runs, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(runs / fixture.OLDER_RUN))
    result = call("search_ato_rulings", query="OLDER COPY")
    assert result["matches"][0]["serving"] is True
    assert result["corpus"]["runs_configured"] == 1


def test_a_same_day_tie_goes_to_the_later_folder_name(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path))
    for name, text in (("run-b", "second fetch wording"), ("run-a", "first fetch wording")):
        fixture.write_run(
            tmp_path / name, "2099-03-01", [fixture.ruling("2099-03-01", second=text)]
        )
    [match] = call("search_ato_rulings", query="fetch wording")["matches"]
    assert match["run"] == "run-b"


def test_an_unconfigured_folder_is_an_input_error(monkeypatch):
    monkeypatch.delenv("AUS_ACCOUNTING_RULINGS_ROOT", raising=False)
    with pytest.raises(InputError, match="AUS_ACCOUNTING_RULINGS_ROOT"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_folder_without_runs_is_refused(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path))
    (tmp_path / "notes").mkdir()
    with pytest.raises(InputError, match="No rulings runs"):
        rulings_module.search_rulings("synthetic", 5, 0)


def _older(runs: Path) -> Path:
    return runs / fixture.OLDER_RUN


def _append_case_variant(manifest) -> None:
    """A second record for the first document, spelled in lower case with a slash."""
    first = manifest["documents"][0]
    manifest["documents"].append(dict(first, docid=first["docid"].lower() + "/"))


@pytest.mark.parametrize(
    "change, message",
    [
        (lambda m: m.update(stage="other"), "stage must be 'rulings'"),
        (lambda m: m.update(fetched_on="01/01/2099"), "fetched_on must be"),
        (lambda m: m.update(fetched_on="2099-13-01"), "fetched_on must be"),
        (lambda m: m.update(rows=m["rows"] + 1), "rows does not equal"),
        (lambda m: m["documents"][0].update(fetched_on="2099-01-02"), "different date"),
        (lambda m: m["documents"][0].update(family="Opinion"), "unsupported family"),
        (_append_case_variant, "repeats an earlier docid"),
        (lambda m: m["excluded"].append({"docid": m["documents"][0]["docid"], "reason": "x"}),
         "also accepted"),
    ],
)
def test_an_inconsistent_manifest_is_refused(runs, change, message):
    _rewrite_manifest(_older(runs), change)
    with pytest.raises(InputError, match=message):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_rows_must_agree_with_their_manifest(runs):
    def undeclared(rows):
        return rows + [dict(rows[0], docid="TXR/TR20999/NAT/ATO/00001")]

    _rewrite_rows(_older(runs), undeclared)
    with pytest.raises(InputError, match="does not list"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_row_with_another_hash_is_refused(runs):
    _rewrite_rows(_older(runs), lambda rows: [dict(rows[0], source_sha256="0" * 64), *rows[1:]])
    with pytest.raises(InputError, match="disagrees with its manifest"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_missing_row_is_refused(runs):
    _rewrite_rows(_older(runs), lambda rows: rows[:-1])
    with pytest.raises(InputError, match="holds 0 rows"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_duplicate_manifest_key_is_refused(runs):
    path = _older(runs) / "manifest.json"
    text = path.read_text(encoding="utf-8")
    path.write_text(text.replace('"stage": "rulings"', '"stage": "rulings", "stage": "rulings"', 1),
                    encoding="utf-8")
    with pytest.raises(InputError, match="duplicate keys"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_run_missing_its_rows_is_refused(runs):
    (_older(runs) / "rulings.jsonl").unlink()
    with pytest.raises(InputError, match="must hold rulings.jsonl"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_an_oversized_folder_is_refused_before_anything_is_parsed(runs, monkeypatch):
    def parsed(*_):
        raise AssertionError("a manifest was parsed before the size check")

    monkeypatch.setattr(rulings_module, "MAX_CORPUS_BYTES", 10)
    monkeypatch.setattr(rulings_module, "_manifest", parsed)
    with pytest.raises(InputError, match="MB of rows; configure a smaller folder"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_an_oversized_manifest_is_refused(runs, monkeypatch):
    monkeypatch.setattr(rulings_module, "MAX_MANIFEST_BYTES", 10)
    with pytest.raises(InputError, match="manifest over 10 bytes"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_linked_run_is_not_followed(runs, tmp_path_factory):
    outside = fixture.write_run(
        tmp_path_factory.mktemp("outside") / "run-2099-09-01", "2099-09-01",
        [fixture.ruling("2099-09-01", second="linked outside wording")],
    )
    try:
        os.symlink(outside, runs / "run-2099-09-01", target_is_directory=True)
    except (OSError, NotImplementedError) as exc:  # pragma: no cover - platform dependent
        pytest.skip(f"cannot create a directory link here: {exc}")
    assert not rulings_module.search_rulings("linked outside wording", 5, 0)["matches"]


def test_a_changed_run_is_validated_again(runs):
    rulings_module.search_rulings("synthetic", 5, 0)
    _rewrite_manifest(_older(runs), lambda m: m.update(stage="other"))
    with pytest.raises(InputError, match="stage must be"):
        rulings_module.search_rulings("synthetic", 5, 0)


@pytest.mark.parametrize(
    "change, message",
    [
        (lambda m: m.update(reuse_notice_url="http://www.ato.gov.au/notice"),
         "reuse notice and its https address"),
        (lambda m: m.update(documents={}), "documents must be a list of at most"),
        (lambda m: m.update(excluded={}), "excluded must be a list"),
        (lambda m: m.update(rows=-1), "rows must be a non-negative integer"),
        (lambda m: m["documents"][0].update(docid="not a docid"),
         "document 1 has no supported docid"),
        (lambda m: m["documents"][0].update(paragraphs=0),
         "document 1 must count at least one paragraph"),
        (lambda m: m["documents"][0].update(sha256="abc"),
         "document 1 needs the SHA-256 of its page"),
        (lambda m: m["documents"][0].update(licence_basis="fair dealing"),
         "document 1 records no supported reuse basis"),
        (lambda m: m["documents"][0].pop("title"), "document 1 needs a title and a source_url"),
        (lambda m: m["excluded"].append({"reason": "x"}), "excluded entry 1 needs a docid"),
    ],
)
def test_a_manifest_missing_a_required_fact_is_refused(runs, change, message):
    _rewrite_manifest(_older(runs), change)
    with pytest.raises(InputError, match=message):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_root_that_is_not_a_folder_is_refused(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path / "absent"))
    with pytest.raises(InputError, match="must name an existing folder"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_folder_with_too_many_runs_is_refused(runs, monkeypatch):
    monkeypatch.setattr(rulings_module, "MAX_RUNS", 1)
    with pytest.raises(InputError, match="holds more than 1 runs"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_run_folder_name_outside_the_safe_characters_is_refused(runs):
    _older(runs).rename(runs / "run 2099-01-01")
    with pytest.raises(InputError, match="may use only letters, digits"):
        rulings_module.search_rulings("synthetic", 5, 0)


@pytest.mark.parametrize(
    "rows_text, message",
    [
        ("{not json\n", "has a malformed row at line 1"),
        ("[]\n", "row 1 lacks a required field"),
    ],
)
def test_an_unparsable_row_is_refused(runs, rows_text, message):
    (_older(runs) / "rulings.jsonl").write_text(rows_text, encoding="utf-8")
    with pytest.raises(InputError, match=message):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_rows_that_are_not_utf8_are_refused(runs):
    rows = _older(runs) / "rulings.jsonl"
    rows.write_bytes(b"\xff\xfe" + rows.read_bytes())
    with pytest.raises(InputError, match="as UTF-8 JSONL"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_family_word_only_in_the_title_does_not_satisfy_the_family_filter(runs):
    # "approach" is in the guideline's title, never in a family name.
    assert call("search_ato_rulings", query="synthetic", family="approach")["matches"] == []  # nosec B101: pytest outcome assertion


def _run_removed_after_validation(monkeypatch, runs, replacement):
    real_catalogue = rulings_module._catalogue

    def catalogue_then_change():
        catalogue = real_catalogue()
        replacement(runs / fixture.NEWER_RUN / "rulings.jsonl")
        return catalogue

    monkeypatch.setattr(rulings_module, "_catalogue", catalogue_then_change)


def test_a_run_removed_during_a_search_is_an_input_error(runs, monkeypatch):
    _run_removed_after_validation(monkeypatch, runs, lambda rows: rows.unlink())
    with pytest.raises(InputError, match="Cannot read a UTF-8 rulings run"):
        rulings_module.search_rulings("synthetic", 5, 0)


def test_a_run_rewritten_during_a_read_is_an_input_error(runs, monkeypatch):
    _run_removed_after_validation(
        monkeypatch, runs, lambda rows: rows.write_text("{not json\n" * 3, encoding="utf-8")
    )
    with pytest.raises(InputError, match="Cannot read that rulings run as UTF-8 JSONL"):
        rulings_module.read_ruling(f"{fixture.NEWER_RUN}|{fixture.RULING}|2")


MODAL_PARAGRAPHS = {
    "1": "A partner must lodge a statement.",
    "2": "A trustee must\nnot lodge a statement.",
    "3": "A partner can claim a car.",
    "4": "A trustee cannot claim a scar.",
    "5": "A trustee can not claim a loan.",
    "6": "A partner may lodge a statement but need not pay.",
}


def _modal_run(root: Path) -> None:
    fixture.write_run(root / fixture.NEWER_RUN, "2099-02-01", [fixture.document(
        fixture.GUIDELINE, "Practical Compliance Guideline", "Modal wording",
        [(label, "Wording", text) for label, text in MODAL_PARAGRAPHS.items()],
        fetched_on="2099-02-01",
    )])


@pytest.mark.parametrize(("query", "found"), [
    ("must lodge", {"1"}),
    ("MUST NOT lodge", {"2"}),
    ("can claim", {"3"}),
    ("cannot claim", {"4", "5"}),
    ("can not claim", {"4", "5"}),
    ("car", {"3"}),
    ("may lodge", {"6"}),
    ("may not lodge", set()),
    ("the car", set()),
])
def test_search_compares_whole_words_and_keeps_a_modal_with_its_not(
    query, found, tmp_path, monkeypatch
):
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path))
    _modal_run(tmp_path)
    result = call("search_ato_rulings", query=query)
    assert {match["paragraph"] for match in result["matches"]} == found  # nosec B101


def test_search_finds_a_modal_with_its_not_through_a_json_escape(tmp_path, monkeypatch):
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path))
    _modal_run(tmp_path)
    path = tmp_path / fixture.NEWER_RUN / "rulings.jsonl"
    path.write_text(path.read_text(encoding="utf-8").replace("lodge", "lodg\\u0065"),
                    encoding="utf-8")
    [match] = call("search_ato_rulings", query="must not lodge")["matches"]
    assert match["paragraph"] == "2"  # nosec B101


@pytest.mark.parametrize(("query", "paragraphs", "cited"), [
    ("must lodge",
     [("1", "Other", "you must lodge"), ("2", "Must not lodge", "you must lodge")], ["1", "2"]),
    ("must not lodge",
     [("1", "Other", "you must not lodge"), ("2", "Lodge, you must not", "you must not lodge")],
     ["2", "1"]),
    ("cannot claim",
     [("1", "Other", "cannot, as a rule, claim"), ("2", "Other", "cannot claim")], ["2", "1"]),
])
def test_search_ranks_on_the_words_as_it_matches_them(
    query, paragraphs, cited, tmp_path, monkeypatch
):
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path))
    fixture.write_run(tmp_path / fixture.NEWER_RUN, "2099-02-01", [fixture.document(
        fixture.GUIDELINE, "Practical Compliance Guideline", "Modal wording", paragraphs,
        fetched_on="2099-02-01",
    )])
    result = call("search_ato_rulings", query=query)
    assert [match["paragraph"] for match in result["matches"]] == cited  # nosec B101


def test_rulings_fts_fallback_zero_match_empty_run_and_lru_eviction(tmp_path, monkeypatch):
    """Unicode boundaries, fallback, empty runs, overwrite and LRU eviction stay exact."""
    import gc
    import warnings

    rulings_module._clear_validated()
    monkeypatch.setenv("AUS_ACCOUNTING_RULINGS_ROOT", str(tmp_path))
    r1 = tmp_path / "run-2099-01-01"
    r2 = tmp_path / "run-2099-01-02"
    r_empty = tmp_path / "run-2099-01-03"
    fixture.write_run(r1, "2099-01-01", [fixture.document(
        fixture.RULING, "Taxation Ruling", "Caf\u00e9 ruling",
        [(
            "1", "View",
            "A caf\u00e9 d\u00e9duction with cafe\u0301 \u0130 tax\u20ba tax\u2066return.",
        )],
        fetched_on="2099-01-01",
    )])
    fixture.write_run(r2, "2099-01-02", [fixture.document(
        fixture.GUIDELINE, "Practical Compliance Guideline", "Alpha guideline",
        [("1", "View", "Alpha guidance text.")],
        fetched_on="2099-01-02",
    )])
    fixture.write_run(r_empty, "2099-01-03", [])

    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always", ResourceWarning)
        # Zero-match FTS5 query returns empty matches cleanly.
        assert rulings_module.search_rulings("nonexistentxyzzy", 5, 0)["matches"] == []  # nosec B101
        # Non-ASCII fallback finds accented row and skips nothing valid.
        hits = rulings_module.search_rulings("d\u00e9duction", 5, 0)["matches"]
        assert [h["docid"] for h in hits] == [fixture.RULING]  # nosec B101
        # NFD combining mark, Turkish dotted I, currency symbol and isolate control match.
        for term in ("cafe", "i", "tax", "return"):
            found = rulings_module.search_rulings(term, 5, 0)["matches"]
            assert [h["docid"] for h in found] == [fixture.RULING], term  # nosec B101

        # Concurrent eviction (closed index) falls back to streaming scan cleanly.
        rulings_module._VALIDATED[r1][1].index.close()
        assert [
            h["docid"] for h in rulings_module.search_rulings("cafe", 5, 0)["matches"]
        ] == [fixture.RULING]  # nosec B101

        # Cache overwrite and eviction close displaced DBs with zero ResourceWarning.
        rulings_module._clear_validated()
        monkeypatch.setattr(rulings_module, "MAX_CORPUS_BYTES", 100)
        rulings_module._load_run(r1, r1 / "manifest.json", r1 / "rulings.jsonl")
        stat = (r1 / "rulings.jsonl").stat()
        os.utime(r1 / "rulings.jsonl", ns=(stat.st_atime_ns, stat.st_mtime_ns + 1_000_000_000))
        rulings_module._load_run(r1, r1 / "manifest.json", r1 / "rulings.jsonl")
        rulings_module._load_run(r2, r2 / "manifest.json", r2 / "rulings.jsonl")
        assert len(rulings_module._VALIDATED) == 1  # nosec B101
        assert r2 in rulings_module._VALIDATED  # nosec B101
        rulings_module._clear_validated()
        gc.collect()
    assert [w for w in caught if issubclass(w.category, ResourceWarning)] == []  # nosec B101
