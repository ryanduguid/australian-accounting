# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Unresolved 2026 holidays under SGAA 1992 s 6(1) leave a deadline open.

The cases follow packages/payday-super-checker/tests/unresolved_days.rs. This file
uses only the installed server and pytest, so a release can run a copy of it against
the built wheel. All facts are fabricated.
"""

import asyncio
import csv
import io
import json
from datetime import date, timedelta
from unittest.mock import patch

import pytest

from aus_accounting_mcp.adapters import payday as adapter
from aus_accounting_mcp.errors import InputError
from aus_accounting_mcp.server import mcp

SINGLE = "calc_payday_super_deadline"
GROUP = "review_payday_super_contributions"
PACK = "build_payday_super_evidence_pack"
FLAGS = dict(first_to_fund=False, out_of_cycle=False, db_interest=False)
FIGURES = ("days_late", "lateness_basis", "base_shortfall", "final_shortfall",
           "notional_earnings", "experimental_sgc_low", "experimental_sgc_high", "uplift")
REPORT_FIGURES = ("days_late", "lateness_measured_to", "final_shortfall", "notional_earnings",
                  "uplift_best_case", "uplift_worst_case", "sgc_estimate_low",
                  "sgc_estimate_high")

#: Paydays whose 7-business-day period can hold an unresolved day, with the due date
#: if none of the 4 days is a public holiday.
STANDARD = {
    "2026-09-16": "2026-09-28", "2026-09-17": "2026-09-29", "2026-09-18": "2026-09-30",
    "2026-09-19": "2026-09-30", "2026-09-20": "2026-09-30", "2026-09-21": "2026-10-01",
    "2026-09-22": "2026-10-02", "2026-09-23": "2026-10-06", "2026-09-24": "2026-10-07",
    "2026-09-25": "2026-10-07", "2026-09-26": "2026-10-07", "2026-09-27": "2026-10-07",
    "2026-10-23": "2026-11-03", "2026-10-24": "2026-11-03", "2026-10-25": "2026-11-03",
    "2026-10-26": "2026-11-04", "2026-10-27": "2026-11-05", "2026-10-28": "2026-11-06",
    "2026-10-29": "2026-11-09", "2026-10-30": "2026-11-10", "2026-10-31": "2026-11-10",
    "2026-11-01": "2026-11-10", "2026-11-02": "2026-11-11",
    "2026-12-15": "2026-12-24", "2026-12-16": "2026-12-29", "2026-12-17": "2026-12-30",
    "2026-12-18": "2026-12-31", "2026-12-19": "2026-12-31", "2026-12-20": "2026-12-31",
    "2026-12-21": "2027-01-04", "2026-12-22": "2027-01-05", "2026-12-23": "2027-01-06",
    "2026-12-24": "2027-01-07", "2026-12-25": "2027-01-07", "2026-12-26": "2027-01-07",
    "2026-12-27": "2027-01-07", "2026-12-28": "2027-01-07", "2026-12-29": "2027-01-08",
    "2026-12-30": "2027-01-11",
}
#: The paydays either side of each range, whose due date is settled.
STANDARD_SETTLED = {
    "2026-09-14": "2026-09-23", "2026-09-15": "2026-09-24", "2026-09-28": "2026-10-08",
    "2026-09-29": "2026-10-09", "2026-10-21": "2026-10-30", "2026-10-22": "2026-11-02",
    "2026-11-03": "2026-11-12", "2026-11-04": "2026-11-13", "2026-12-13": "2026-12-22",
    "2026-12-14": "2026-12-23", "2026-12-31": "2027-01-12",
}
#: The same for a first contribution's 20 business days, by first and last payday.
FIRST_RANGES = [
    ("2026-08-28", "2026-09-27"), ("2026-10-06", "2026-11-02"), ("2026-11-26", "2026-12-30"),
]
FIRST = {
    "2026-08-28": "2026-09-28", "2026-08-29": "2026-09-28", "2026-08-30": "2026-09-28",
    "2026-08-31": "2026-09-29", "2026-09-25": "2026-10-26", "2026-09-26": "2026-10-26",
    "2026-09-27": "2026-10-26", "2026-10-06": "2026-11-03", "2026-10-07": "2026-11-04",
    "2026-10-08": "2026-11-05", "2026-11-01": "2026-11-27", "2026-11-02": "2026-11-30",
    "2026-11-26": "2026-12-24", "2026-11-27": "2026-12-29", "2026-11-28": "2026-12-29",
    "2026-12-29": "2027-01-28", "2026-12-30": "2027-01-29",
}
FIRST_SETTLED = {
    "2026-08-26": "2026-09-23", "2026-08-27": "2026-09-24", "2026-09-28": "2026-10-27",
    "2026-09-29": "2026-10-28", "2026-10-04": "2026-11-02", "2026-10-05": "2026-11-02",
    "2026-11-03": "2026-12-01", "2026-11-04": "2026-12-02", "2026-11-24": "2026-12-22",
    "2026-11-25": "2026-12-23", "2026-12-31": "2027-02-01",
}
AFTER_ALL = "2027-03-01"


def payday(qe_day: str, **facts) -> dict:
    return {"employee_id": "SYN001", "qe_day": qe_day, "sg_amount": "120.00", **FLAGS, **facts}


def received(day: str, **facts) -> dict:
    return dict(remitted=day, remitted_amount="120.00", received=day,
                matched_amount="120.00", **facts)


def day_after(day: str) -> str:
    return (date.fromisoformat(day) + timedelta(days=1)).isoformat()


def call(name: str, arguments: dict) -> dict:
    result = asyncio.run(mcp.call_tool(name, arguments))
    assert not result.is_error
    return result.structured_content


def review(rows: list[dict], as_at: str) -> list[dict]:
    """Every row from the grouped tool, checked against the evidence pack's files."""
    arguments = {"contributions": rows, "as_at": as_at}
    results = call(GROUP, arguments)["results"]
    pack = call(PACK, arguments)
    files = pack["files"]
    report = [row for row in csv.DictReader(io.StringIO(files["report.csv"].lstrip("\ufeff")))
              if row["row"] != "NOTE"]
    queue = {row["source_row"]: row
             for row in json.loads(files["exceptions.json"])["exceptions"]}
    for result, row in zip(results, report, strict=True):
        assert row["verdict"] == result["verdict"]
        assert row["pathway"] == result["pathway"]
        assert row["due_date"] == (result["due"] or "")
        assert row["caveats"] == " | ".join(result["caveats"])
        assert row["unassessable_between"] == " or ".join(result["horizon_verdicts"] or [])
        assert (result["input_row"] in queue) == (result["verdict"] != "ON_TIME")
        if result["verdict"] == "UNKNOWN":
            assert [row[name] for name in REPORT_FIGURES] == [""] * len(REPORT_FIGURES)
            assert queue[result["input_row"]]["due_date"] == (result["due"] or None)
            assert pack["review_exit_code"] == 2
    return results


def assess(row: dict, as_at: str) -> dict:
    """One row, which the single tool must report as the grouped tool does."""
    grouped = review([row], as_at)[0]
    single = call(SINGLE, {**row, "as_at": as_at})["result"]
    assert single["caveats"][:-1] == grouped["caveats"]
    drop = ("caveats", "input_row")
    assert {k: v for k, v in single.items() if k not in drop} == {
        k: v for k, v in grouped.items() if k not in drop}
    return grouped


def assert_unresolved(result: dict, *days: str) -> None:
    dues = result["possible_dues"]
    assert result["due"] is None
    assert result["status"] == "UNRESOLVED"
    assert len(dues) > 1 and dues == sorted(set(dues))
    assert "earliest_possible_due" not in result
    assert [result[name] for name in FIGURES] == [None] * len(FIGURES)
    if days:
        assert [day["date"] for day in result["unresolved_days"]] == list(days)
    listed = ", ".join(dues)
    assert result["due_date_note"].endswith(f"Possible due dates: {listed}.")
    caveat = result["caveats"][0]
    assert caveat.startswith("this deadline depends on unresolved holiday(s) ")
    assert f"Possible due dates are {listed}; the fund must receive the contribution by " \
           f"{dues[0]} to be on time on every reading" in caveat
    for day in result["unresolved_days"]:
        assert day["date"] in result["due_date_note"] and day["date"] in caveat
    withheld = " ".join([*result["notes"], *result["caveats"][1:]])
    for text in ("shortfall", "notional earnings", "Figures assume", "deadline passed on"):
        assert text not in withheld


@pytest.mark.parametrize(("qe_day", "due"), STANDARD.items())
def test_every_affected_payday_is_unknown_in_all_three_tools(qe_day, due):
    late = assess(payday(qe_day, **received(day_after(due))), AFTER_ALL)
    assert late["verdict"] == "UNKNOWN"
    assert late["horizon_verdicts"][0] == "LATE"
    assert late["possible_dues"][0] == due
    assert_unresolved(late)

    unpaid = assess(payday(qe_day), AFTER_ALL)
    assert (unpaid["verdict"], unpaid["horizon_verdicts"]) == ("UNKNOWN", ["UNPAID", "UNPAID"])
    assert_unresolved(unpaid)


@pytest.mark.parametrize(("qe_day", "due"), STANDARD_SETTLED.items())
def test_paydays_either_side_of_each_range_are_unchanged(qe_day, due):
    late = assess(payday(qe_day, **received(day_after(due))), AFTER_ALL)
    assert (late["verdict"], late["due"], late["days_late"]) == ("LATE", due, 1)
    assert late["experimental_sgc_low"] is not None
    assert "status" not in late and "possible_dues" not in late
    unpaid = assess(payday(qe_day), AFTER_ALL)
    assert (unpaid["verdict"], unpaid["due"]) == ("UNPAID", due)


@pytest.mark.parametrize(("start", "end"), FIRST_RANGES)
def test_every_affected_first_contribution_is_unknown(start, end):
    first, last = date.fromisoformat(start), date.fromisoformat(end)
    paydays = [(first + timedelta(days=n)).isoformat() for n in range((last - first).days + 1)]
    # One employee each, so that s 18C(2) item 4 aligns nothing between the rows.
    rows = [payday(day, first_to_fund=True) | {"employee_id": day} for day in paydays]
    for result in review(rows, AFTER_ALL):
        assert result["verdict"] == "UNKNOWN", result["qe_day"]
        assert result["pathway"] == "EXTENDED_20BD"
        assert_unresolved(result)


@pytest.mark.parametrize(("qe_day", "due"), FIRST.items())
def test_a_first_contribution_a_day_after_the_earliest_date_is_unknown(qe_day, due):
    result = assess(payday(qe_day, **received(day_after(due)) | {"first_to_fund": True}),
                    AFTER_ALL)
    assert (result["verdict"], result["possible_dues"][0]) == ("UNKNOWN", due)
    assert_unresolved(result)


@pytest.mark.parametrize(("qe_day", "due"), FIRST_SETTLED.items())
def test_first_contributions_either_side_of_each_range_are_unchanged(qe_day, due):
    result = assess(payday(qe_day, **received(day_after(due)) | {"first_to_fund": True}),
                    AFTER_ALL)
    assert (result["verdict"], result["due"], result["days_late"]) == ("LATE", due, 1)
    assert "status" not in result


@pytest.mark.parametrize(("qe_day", "possible", "days"), [
    ("2026-09-16", ["2026-09-28", "2026-09-29"], ["2026-09-28"]),
    ("2026-09-21", ["2026-10-01", "2026-10-02"], ["2026-09-28"]),
    ("2026-10-23", ["2026-11-03", "2026-11-04"], ["2026-11-03"]),
    ("2026-12-17", ["2026-12-30", "2026-12-31", "2027-01-04"], ["2026-12-24", "2026-12-31"]),
    ("2026-12-24", ["2027-01-07", "2027-01-08"], ["2026-12-31"]),
    ("2026-09-17", ["2026-09-29", "2026-09-30"], ["2026-09-28"]),
    ("2026-09-24", ["2026-10-07", "2026-10-08"], ["2026-09-28"]),
    ("2026-10-26", ["2026-11-04", "2026-11-05"], ["2026-11-03"]),
    ("2026-10-29", ["2026-11-09", "2026-11-10"], ["2026-11-03"]),
    ("2026-11-02", ["2026-11-11", "2026-11-12"], ["2026-11-03"]),
])
def test_possible_due_dates_and_the_days_they_turn_on(qe_day, possible, days):
    result = assess(payday(qe_day), qe_day)
    assert (result["verdict"], result["horizon_verdicts"]) == ("UNKNOWN", None)
    assert result["possible_dues"] == possible
    assert_unresolved(result, *days)
    assert any("the deadline has not passed: nothing to assess yet" in caveat
               for caveat in result["caveats"])


@pytest.mark.parametrize(
    ("qe_day", "checks"), [("2026-08-04", 1), ("2026-09-24", 2), ("2026-12-22", 4)]
)
def test_only_consulted_holidays_need_another_assessment(qe_day: str, checks: int) -> None:
    with patch.object(adapter, "assess", wraps=adapter.assess) as engine:
        adapter.review_contribution(**payday(qe_day), as_at=AFTER_ALL)
    assert engine.call_count == checks


def test_incomplete_evidence_pack_is_refused() -> None:
    row = adapter.ContributionInput(**payday("2026-09-24"))
    with (patch("paydaysuper.evidence_pack.build_evidence_pack", return_value={}),
          pytest.raises(InputError, match="incomplete evidence pack")):
        adapter.evidence_pack([row], AFTER_ALL)


def test_the_unresolved_days_use_the_native_fields_and_wording():
    result = assess(payday("2026-12-17"), AFTER_ALL)
    assert result["unresolved_days"] == [
        {"date": "2026-12-24", "name": "Christmas Eve evening",
         "jurisdictions": ["NT", "QLD", "SA"], "reason": "PART_DAY_UNRESOLVED"},
        {"date": "2026-12-31", "name": "New Year's Eve evening",
         "jurisdictions": ["NT", "SA"], "reason": "PART_DAY_UNRESOLVED"},
    ]
    assert result["due_date_note"] == (
        "No fixed due date emitted: depends on unresolved s 6(1) holiday(s) "
        "2026-12-24 (Christmas Eve evening, NT/QLD/SA); "
        "2026-12-31 (New Year's Eve evening, NT/SA). "
        "Possible due dates: 2026-12-30, 2026-12-31, 2027-01-04.")
    assert (
        "the possible deadlines (2026-12-30 to 2027-01-04) have passed and no remittance or "
        "fund-receipt date is recorded, but SG charge figures are withheld because the exact "
        "due date is unresolved") in result["caveats"]


@pytest.mark.parametrize(("next_day", "expected"), [
    # Item 2 falls before the 20 business days, so item 1 decides and stays open.
    ("2026-10-06", ["2026-10-21", "2026-10-22"]),
    # Item 2 falls on or after both 20-business-day dates, so the row is settled.
    ("2026-10-14", "2026-10-23"),
    ("2026-10-13", "2026-10-22"),
])
def test_the_later_of_items_1_and_2_decides_whether_the_day_matters(next_day, expected):
    result = assess(payday("2026-09-21", first_to_fund=True, out_of_cycle=True)
                    | {"next_standard_qe_day": next_day}, "2026-09-30")
    if isinstance(expected, list):
        assert result["possible_dues"] == expected
        assert result["pathway"] == "EXTENDED_20BD"
        assert_unresolved(result)
    else:
        assert (result["due"], result["pathway"]) == (expected, "OUT_OF_CYCLE")
        assert "status" not in result


def test_a_deadline_that_can_come_from_either_item_names_the_latest_rule():
    # 20 business days end on 27 or 28 January; item 2 ends on 28 January on any reading.
    result = assess(payday("2026-12-23", first_to_fund=True, out_of_cycle=True)
                    | {"next_standard_qe_day": "2027-01-15"}, "2027-01-04")
    assert result["pathway"] == "S18C_2_LATEST"
    assert_unresolved(result)


@pytest.mark.parametrize(("facts", "as_at", "verdict", "horizon"), [
    (received("2026-10-02"), "2026-10-20", "UNKNOWN", ["LATE", "ON_TIME"]),
    (received("2026-10-15"), "2026-10-20", "UNKNOWN", ["LATE", "LATE"]),
    # On time on every reading, so the verdict stands and only the date is withheld.
    (received("2026-09-30"), "2026-10-20", "ON_TIME", None),
    (dict(remitted="2026-09-30"), "2026-10-20", "AT_RISK", None),
    (dict(remitted="2026-10-02"), "2026-10-20", "UNKNOWN", ["LATE", "AT_RISK"]),
    ({}, "2026-10-02", "UNKNOWN", ["UNPAID", "NOT_YET_DUE"]),
    ({}, "2026-10-05", "UNKNOWN", ["UNPAID", "UNPAID"]),
    # Half received before the payday.
    (received("2026-09-01") | dict(remitted_amount="60.00", matched_amount="60.00"),
     "2026-10-05", "UNKNOWN", ["UNPAID", "UNPAID"]),
    # Half received, whilst the later date is open and after it has passed.
    (received("2026-10-02") | dict(remitted_amount="60.00", matched_amount="60.00"),
     "2026-10-02", "UNKNOWN", ["LATE", "NOT_YET_DUE"]),
    (received("2026-10-02") | dict(remitted_amount="60.00", matched_amount="60.00"),
     "2026-10-05", "UNKNOWN", ["LATE", "UNPAID"]),
    (received("2026-09-30") | dict(remitted_amount="60.00", matched_amount="60.00"),
     "2026-10-05", "UNKNOWN", ["UNPAID", "UNPAID"]),
    # A receipt date without an amount.
    (dict(received="2026-10-02"), "2026-10-20", "UNKNOWN", ["LATE", "ON_TIME"]),
    (dict(received="2026-09-30"), "2026-10-20", "UNKNOWN", ["UNPAID", "ON_TIME"]),
    (dict(received="2026-10-15"), "2026-10-20", "UNKNOWN", ["LATE", "LATE"]),
    (dict(received="2026-09-30"), "2026-10-01", "UNKNOWN", ["NOT_YET_DUE", "ON_TIME"]),
])
def test_verdicts_on_a_payday_due_1_or_2_october(facts, as_at, verdict, horizon):
    result = assess(payday("2026-09-21", **facts), as_at)
    assert (result["verdict"], result["horizon_verdicts"]) == (verdict, horizon)
    assert result["possible_dues"] == ["2026-10-01", "2026-10-02"]
    assert_unresolved(result, "2026-09-28")


def test_a_payday_on_21_december_received_on_5_january_withholds_the_charge():
    result = assess(payday("2026-12-21", **received("2027-01-05")), "2027-02-01")
    assert (result["verdict"], result["horizon_verdicts"]) == ("UNKNOWN", ["LATE", "ON_TIME"])
    assert result["possible_dues"] == ["2027-01-04", "2027-01-05", "2027-01-06"]
    assert_unresolved(result, "2026-12-24", "2026-12-31")


@pytest.mark.parametrize(("as_at", "text"), [
    ("2026-10-01", "this row records no SG amount, so there is nothing to assess."),
    ("2026-10-02", "depending on unresolved holiday status, the deadline (2026-10-01 to "
                   "2026-10-02) may already have passed, and this row records no SG amount."),
    ("2026-10-03", "the possible deadlines (2026-10-01 to 2026-10-02) have passed, but this "
                   "row records no SG amount, so there is nothing to assess."),
])
def test_a_row_with_no_sg_amount_says_whether_the_deadline_may_have_passed(as_at, text):
    result = assess(payday("2026-09-21") | {"sg_amount": "0.00"}, as_at)
    assert (result["verdict"], result["horizon_verdicts"]) == ("UNKNOWN", None)
    assert_unresolved(result)
    assert any(caveat.startswith(text) for caveat in result["caveats"])


def test_item_4_alignment_to_a_settled_later_deadline_settles_the_row():
    anchor = payday("2026-10-06", **received("2026-11-10")) | {
        "out_of_cycle": True, "next_standard_qe_day": "2026-11-04"}
    follower = payday("2026-10-23", **received("2026-11-04"))
    rows = review([anchor, follower], "2026-11-20")
    assert [(row["verdict"], row["due"]) for row in rows] == [("ON_TIME", "2026-11-13")] * 2
    assert rows[1]["pathway"] == "ITEM4_ALIGNED"
    assert "status" not in rows[1]


def test_item_4_carries_an_open_deadline_to_a_later_payday():
    rows = review([
        payday("2026-12-23", **received("2026-12-23") | {"first_to_fund": True}),
        payday("2026-12-23", **received("2026-12-23") | {
            "out_of_cycle": True, "next_standard_qe_day": "2027-01-15"}),
        payday("2027-01-04", **received("2027-01-28")),
    ], "2027-02-15")
    assert (rows[2]["verdict"], rows[2]["horizon_verdicts"]) == ("UNKNOWN", ["LATE", "ON_TIME"])
    assert rows[2]["possible_dues"] == ["2027-01-27", "2027-01-28"]
    assert rows[2]["pathway"] == "ITEM4_ALIGNED"
    assert_unresolved(rows[2])


def test_a_settled_row_names_both_dates_where_a_caveat_turns_on_the_holiday():
    # Due 21 September on every reading; 20 business days end on 12 or 13 October.
    result = assess(payday("2026-09-10", **received("2026-09-25")), "2026-10-20")
    assert (result["verdict"], result["due"], result["days_late"]) == ("LATE", "2026-09-21", 4)
    assert any(caveat.endswith("(due 2026-10-12 to 2026-10-13, unresolved holiday window)")
               for caveat in result["caveats"])

    # Only the later date reaches this receipt, so the caveat says what it rests on.
    result = assess(payday("2026-09-10", **received("2026-10-13")), "2026-10-20")
    assert (result["verdict"], result["due"], result["days_late"]) == ("LATE", "2026-09-21", 22)
    assert any(caveat.endswith("(due 2026-10-13) "
                               "(this depends on whether 2026-09-28 is a public holiday)")
               for caveat in result["caveats"])


def test_a_settled_date_that_item_4_might_extend_past_an_unresolved_day_is_unknown():
    # The later payday is due 8 December on any reading. The earlier one, which has no
    # receipt on record, could carry it to 24 December or, past Christmas Eve, to 29 December.
    rows = review([
        payday("2026-11-26", first_to_fund=True),
        payday("2026-11-29", **received("2026-12-29")),
    ], "2027-01-20")
    assert (rows[1]["verdict"], rows[1]["horizon_verdicts"]) == ("UNKNOWN", ["LATE", "ON_TIME"])
    assert rows[1]["due"] == "2026-12-08"
    assert [rows[1][name] for name in FIGURES] == [None] * len(FIGURES)
    assert any("extend this deadline to 2026-12-29" in caveat
               and caveat.endswith("(this depends on whether 2026-12-24 is a public holiday)")
               for caveat in rows[1]["caveats"])


def test_a_row_late_on_every_reading_says_so_and_keeps_the_first_contribution_hint():
    late_anyway = "on the facts supplied this row is LATE on every reading"
    result = assess(payday("2026-12-21", **received("2027-01-15")), "2027-02-01")
    assert (result["verdict"], result["horizon_verdicts"]) == ("UNKNOWN", ["LATE", "LATE"])
    assert_unresolved(result)
    assert any(caveat.startswith(late_anyway) for caveat in result["caveats"])
    assert any("set first_contribution_to_fund=yes and the line becomes on time "
               "(due 2027-01-21 to 2027-01-25, unresolved holiday window)" in caveat
               for caveat in result["caveats"])

    between = assess(payday("2026-12-21", **received("2027-01-05")), "2027-02-01")
    unpaid = assess(payday("2026-12-21"), "2027-02-01")
    for row in (between, unpaid):
        assert not any(late_anyway in caveat for caveat in row["caveats"])


HALF = dict(remitted_amount="60.00", matched_amount="60.00")


@pytest.mark.parametrize("facts", [{}, received("2026-09-30") | HALF])
def test_a_row_unpaid_on_every_reading_says_so(facts):
    row = payday("2026-09-21", **facts)
    after, between = assess(row, "2026-11-01"), assess(row, "2026-10-02")
    unpaid_anyway = "on the facts supplied this row is UNPAID on every reading"
    assert after["horizon_verdicts"] == ["UNPAID", "UNPAID"]
    assert any(caveat.startswith(unpaid_anyway) for caveat in after["caveats"])
    assert not any(unpaid_anyway in caveat for caveat in between["caveats"])


@pytest.mark.parametrize(("qe_day", "facts", "due", "flagged", "claim"), [
    # The flag settles the row.
    ("2026-09-08", {"first_to_fund": True, "next_standard_qe_day": "2026-09-29"},
     "2026-10-08 to 2026-10-09", ["2026-10-09"], "the deadline becomes 2026-10-09 "),
    # The flag moves the deadline on every reading.
    ("2026-09-21", {"next_standard_qe_day": "2026-10-20"},
     "2026-10-01 to 2026-10-02", ["2026-10-29"], "the deadline becomes 2026-10-29 "),
    # The flag moves it on no reading.
    ("2026-09-18", {"first_to_fund": True, "next_standard_qe_day": "2026-09-21"},
     "2026-10-20 to 2026-10-21", ["2026-10-20", "2026-10-21"], "would not change it"),
])
def test_the_out_of_cycle_caveat_says_what_the_flag_does(qe_day, facts, due, flagged, claim):
    row = payday(qe_day, **received("2026-10-09")) | facts
    [caveat] = [caveat for caveat in assess(row, "2026-11-01")["caveats"]
                if "out-of-cycle flag is not set" in caveat]
    assert due in caveat and claim in caveat
    result = assess(row | {"out_of_cycle": True}, "2026-11-01")
    assert (result.get("possible_dues") or [result["due"]]) == flagged


def test_the_out_of_cycle_caveat_covers_a_flag_that_leaves_the_same_dates():
    # Each date comes from item 4 on some readings and from item 2 on others.
    first = payday("2026-12-09", **received("2027-01-08") | HALF) | {"first_to_fund": True}
    second = payday("2026-12-31", next_standard_qe_day="2027-01-03")
    for flag in (False, True):
        row = review([first, second | {"out_of_cycle": flag}], "2027-01-17")[1]
        assert row["possible_dues"] == ["2027-01-12", "2027-01-13"]
        assert flag is not any("the deadline (2027-01-12 to 2027-01-13) was used. Setting "
                               "out_of_cycle=yes would leave the same possible due dates" in caveat
                               for caveat in row["caveats"])


def test_an_open_row_that_item_4_might_extend_does_not_claim_to_show_a_deadline():
    rows = review([
        payday("2026-09-24", first_to_fund=True), payday("2026-09-26"),
    ], "2026-10-24")
    assert_unresolved(rows[1])
    text = " ".join(rows[1]["caveats"])
    assert "could extend this deadline" in text and "deadline shown" not in text
    assert "The possible due dates are the latest ones proved by the supplied facts" in text


@pytest.mark.parametrize("facts", [
    {}, received("2027-01-04") | HALF, received("2026-12-10") | HALF, received("2027-01-08"),
])
def test_a_deadline_that_may_have_passed_is_not_called_open(facts):
    row = payday("2026-12-21", **facts)
    open_text = "the deadline has not passed"
    may_have_passed = "the deadline (2027-01-04 to 2027-01-06) may already have passed"
    for as_at in ("2027-01-05", "2027-01-06"):
        between = assess(row, as_at)
        assert between["horizon_verdicts"] == ["UNPAID", "NOT_YET_DUE"]
        assert any(caveat.endswith(may_have_passed) for caveat in between["caveats"])
        assert open_text not in " ".join(between["caveats"])

    on_the_first_date = " ".join(assess(row, "2027-01-04")["caveats"])
    assert open_text in on_the_first_date and may_have_passed not in on_the_first_date


@pytest.mark.parametrize(("as_at", "possible"), [("2026-10-08", True), ("2026-10-07", False)])
def test_unpaid_is_named_where_a_receipt_between_the_dates_has_no_amount(as_at, possible):
    row = payday("2026-09-04", received="2026-10-07") | {"first_to_fund": True}
    result = assess(row, as_at)
    assert (result["verdict"], result["horizon_verdicts"]) == ("UNKNOWN", ["LATE", "ON_TIME"])
    assert result["possible_dues"] == ["2026-10-06", "2026-10-07"]
    assert possible is any(
        caveat.startswith("UNPAID is also possible") for caveat in result["caveats"])


def test_a_part_paid_row_not_yet_due_on_any_reading_lists_no_candidates():
    rows = review([
        payday("2026-12-01", received="2027-01-05") | {"first_to_fund": True},
        payday("2026-12-16", received="2026-12-17", matched_amount="60.00"),
    ], "2026-12-21")
    assert (rows[1]["verdict"], rows[1]["horizon_verdicts"]) == ("UNKNOWN", None)
    assert rows[1]["possible_dues"] == ["2026-12-29", "2026-12-30"]


@pytest.mark.parametrize(("qe_day", "asked", "not_asked"), [
    ("2026-09-21", "a statewide holiday replaced locally", "an evening part-day holiday"),
    ("2026-12-21", "an evening part-day holiday", "a statewide holiday replaced locally"),
])
def test_the_first_caveat_gives_only_the_question_the_row_turns_on(qe_day, asked, not_asked):
    result = assess(payday(qe_day), qe_day)
    caveat, dues = result["caveats"][0], result["possible_dues"]
    assert asked in caveat and not_asked not in caveat
    assert "aus-accounting-mcp withheld the due date and any charge" in caveat
    assert "on its own counts each such day as a business day" in caveat
    assert f"after {dues[0]} and by {dues[-1]}, the verdict turns on that reading" in caveat


def test_the_schema_prompt_and_coverage_explain_an_open_due_date():
    schemas = {tool.name: tool.output_schema for tool in asyncio.run(mcp.list_tools())}
    for name in (SINGLE, GROUP):
        text = json.dumps(schemas[name])
        for added in ("status", "possible_dues", "due_date_note", "unresolved_days"):
            assert f'"{added}": {{' in text
        assert "or when status is UNRESOLVED (read possible_dues)" in text
    prompt = asyncio.run(mcp.get_prompt("review_payday_super_contribution", {}))
    assert "If due is null and status is UNRESOLVED, report possible_dues" in str(prompt)
    coverage = asyncio.run(mcp.read_resource("aus-accounting://payday-coverage"))
    assert "2026-09-28, 2026-11-03, 2026-12-24, 2026-12-31" in str(coverage)
