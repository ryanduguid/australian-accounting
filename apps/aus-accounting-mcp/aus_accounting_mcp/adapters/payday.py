# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Adapter over payday-super-checker.

This module does not compute deadlines, holidays or SG charge. It translates
MCP arguments into ``paydaysuper.report.assess`` and serialises the result. The
published engine predates the 4 unresolved 2026 holidays, so each review runs on
every reading of them and withholds what they leave open.
Clearing-house latency is never invented. as_at is required. Transition
allocation cannot be confirmed through this facade.
"""

from __future__ import annotations

import hashlib
import json
import re
from collections.abc import Iterator
from dataclasses import dataclass, field, replace
from datetime import date
from decimal import Decimal, InvalidOperation
from pathlib import Path
from typing import Any

# Result and assess come from the package root, whose __all__ exports them;
# paydaysuper.report only re-imports them, so Pyright rejects them there
# against the published wheel.
from paydaysuper import LAW_CONTENT_DATE, Result, __version__ as PAYDAY_VERSION, assess
from paydaysuper.assess import EXPOSED, ON_TIME, UNKNOWN, UNPAID
from paydaysuper.calendar import BusinessCalendar, Holiday, load_calendar
from paydaysuper.csv_io import CsvError, cents, parse_date_text
from paydaysuper.deadlines import ITEM4_ALIGNED, ContribLine, Deadline, PreRegimeError
from paydaysuper.rates import RATE_CEILING, GicQuarter, GicTable, RatesError, TableSource
from paydaysuper.report import rounded_figures
from pydantic import BaseModel, ConfigDict, Field

from aus_accounting_mcp.errors import InputError
from aus_accounting_mcp.money import MONEY_SCHEMA, parse_amount, parse_optional_amount

#: A purely numeric slash or dash date, captured to its first 2 components.
#: The engine reads these day first, as the Australian calendar is written, and
#: the guard below refuses the ones where that reading cannot be checked.
NUMERIC_DATE = re.compile(r"^(\d{1,2})[/-](\d{1,2})[/-]\d{2,4}(?=\s|$)")

DISCLAIMER = (
    "Experimental review aid. Not a compliance determination, an ATO assessment "
    "or professional advice. payday-super-checker refuses or marks UNKNOWN where "
    "the supplied facts or the law do not settle the statutory test (SGAA 1992 s 18C). "
    "This MCP does not model clearing-house latency. Fund receipt must be supplied "
    "before a contribution can be ON_TIME."
)

SINGLE_CONTRIBUTION_CAVEAT = (
    "This review covers one contribution. It does not review related contributions, "
    "allocate receipts across QE days or apply s 18C(2) item 4 deadline alignment. "
    "Those facts can change the deadline or shortfall. Use payday-super-checker's "
    "full contribution review with the related evidence before drawing a conclusion. "
    "The supplied sg_amount is not a calculation of SG entitlement."
)

SINGLE_NOT_COVERED = [
    "Related contributions and s 18C(2) item 4 deadline alignment across paydays "
    "(use review_payday_super_contributions).",
    "Allocation of raw bank or clearing-house receipts across qualifying-earnings days.",
    "Calculation of statutory SG entitlement (sg_amount is operator-supplied).",
    "Returned contributions and LCR 2026/1 transition allocation confirmation.",
]

GROUP_NOT_COVERED = [
    "Allocation of raw bank or clearing-house receipts to individual contribution rows.",
    "Calculation of statutory SG entitlement (sg_amount is operator-supplied).",
    "Confirmation of LCR 2026/1 transition allocation or returned-contribution assessment.",
]

#: Carried by every ON_TIME verdict or horizon candidate, because the linked checker
#: has no input for a contribution the fund returned. This states the limit and
#: applies no rule of its own, so the verdict, exit code and figures stay the
#: engine's. It goes when the MCP links an engine that assesses returns.
RETURNED_CONTRIBUTIONS_CAVEAT = (
    "aus-accounting-mcp: returned contributions were not assessed, so ON_TIME assumes "
    "the fund kept every receipt. Check fund records before relying on it."
)
#: A caller that knows of a return gets a refusal: the linked checker would read the
#: receipt as kept. Only the native checker assesses returns.
RETURNED_CONTRIBUTION_REFUSAL = (
    "row {row}: the fund returned some or all of this contribution, and the "
    "payday-super-checker this server links cannot assess that, so it would read the "
    "receipt as kept. Settle the row from the fund's records and remove it, or review it "
    "with the native payday-super-check command built from the repository source, using "
    "its returned_by_fund column and --events file; no release carries them yet."
)
#: Rows repeat up to 200 times and hold the words in their caveats, so only the
#: pack's response and exceptions.json carry them in the qualification as well.
RETURNED_CONTRIBUTIONS_QUALIFICATION = {
    "code": "RETURNED_CONTRIBUTIONS_NOT_ASSESSED",
    "returned_contributions_assessed": False,
    "assumes_fund_kept_every_receipt": True,
}
PACK_RETURNED_CONTRIBUTIONS_QUALIFICATION = {
    **RETURNED_CONTRIBUTIONS_QUALIFICATION,
    "statement": RETURNED_CONTRIBUTIONS_CAVEAT,
}


def _read_date(text: str, field: str) -> date:
    """Read a date the way the engine reads one from a contributions CSV.

    The dates an operator holds come out of a payroll or clearing-house export,
    and payday-super-checker already accepts the shapes those arrive in: ISO,
    day-first numeric, "9 Jul 2026", and a zone-less date-time whose time
    component the law ignores. Parsing is the engine's, through its own public
    parse_date_text, so this adapter adds no date format of its own and cannot
    drift from what the CSV path accepts.

    Two refusals sit at this boundary rather than in the engine.

    A stamp carrying Z or a UTC offset is the engine's refusal, raised as a
    CsvError and re-raised here: its written day belongs to that zone, and a
    UTC evening is already the next day in Australia, so keeping the written day
    could pass a receipt that was really a day later.

    A purely numeric date is refused here only where the 2 readings give
    different days. The engine reads 01/02/2027 day first, as 1 February, which
    is right for the Australian export it was written for. Through an MCP tool
    the same text can as easily be a caller writing 2 January, and nothing in
    the string says which. That is a month-sized error in a date that decides a
    lateness verdict, so it fails closed and asks for ISO rather than guessing.

    Two things settle the reading and are accepted. A component above 12 can
    only be the day, so 13/07/2027 is the 13th. And equal components mean both
    readings land on the same date, so 12/12/2027 is the 12th of December
    whichever way it is read, and refusing it would be refusing a date nobody
    could misread.
    """
    numeric = NUMERIC_DATE.match(text)
    if numeric:
        first, second = int(numeric.group(1)), int(numeric.group(2))
        if first != second and first <= 12 and second <= 12:
            raise InputError(
                f"{field}: {text!r} is ambiguous. A numeric date like this is read day "
                f"first, so it means day {first} of month {second}, but nothing in the text "
                f"rules out day {second} of month {first}, and the difference decides the "
                "verdict. Supply it as YYYY-MM-DD."
            )
    try:
        parsed = parse_date_text(text)
    except CsvError as exc:
        raise InputError(f"{field}: {exc}") from exc
    if parsed is None:
        raise InputError(
            f"{field}: {text!r} is not a date this tool reads. Use YYYY-MM-DD; "
            "a day-first numeric date, a form like '9 Jul 2026', and a date-time "
            "with no timezone marker are also read."
        )
    return parsed


def _required_date(value: str, field: str) -> date:
    text = str(value).strip()
    if not text:
        raise InputError(f"{field} is required (YYYY-MM-DD)")
    return _read_date(text, field)


def _optional_date(value: str | None, field: str) -> date | None:
    if value is None:
        return None
    text = str(value).strip()
    if not text:
        return None
    return _read_date(text, field)


def _money(value: Decimal | None) -> str | None:
    if value is None:
        return None
    return str(value)


def _relies_on_kept_receipts(result: Result) -> bool:
    """Whether the row states ON_TIME, as its verdict or as a horizon candidate."""
    return result.verdict == ON_TIME or ON_TIME in (result.horizon_verdicts or ())


def _serialise(result: Result, *, single: bool = True) -> dict[str, Any]:
    due = result.deadline.due
    # The checker's own cents, so a review agrees with the evidence pack's
    # report.csv for the same row: the unrounded components carried up to 27
    # places, and rounding their sum could land a cent away from the report.
    figures = rounded_figures(result)
    uplift = None
    if result.uplift is not None:
        uplift = {
            name: {k: str(cents(v)) for k, v in scenario.items()}
            for name, scenario in result.uplift.items()
        }
    serialised: dict[str, Any] = {
        "employee_id": result.line.employee_id,
        "qe_day": result.line.qe_day.isoformat(),
        "sg_amount": str(result.line.sg_amount),
        "remitted_amount": _money(result.line.remitted_amount),
        "matched_amount": _money(result.line.matched_amount),
        "remitted": None if result.line.remitted is None else result.line.remitted.isoformat(),
        "received": None if result.line.received is None else result.line.received.isoformat(),
        "due": None if due is None else due.isoformat(),
        "pathway": result.deadline.pathway,
        "verdict": result.verdict,
        "days_late": result.days_late,
        "lateness_basis": result.lateness_basis or None,
        "base_shortfall": _money(result.base_shortfall),
        "final_shortfall": _money(result.final_shortfall),
        "notional_earnings": _money(figures["nec"]),
        "experimental_sgc_low": _money(figures["low"]),
        "experimental_sgc_high": _money(figures["high"]),
        "uplift": uplift,
        "notes": list(result.notes),
        "caveats": [*result.caveats, *([SINGLE_CONTRIBUTION_CAVEAT] if single else [])],
        "horizon_verdicts": (
            None if result.horizon_verdicts is None else list(result.horizon_verdicts)
        ),
    }
    if _relies_on_kept_receipts(result):
        serialised["verdict_qualification"] = dict(RETURNED_CONTRIBUTIONS_QUALIFICATION)
    if isinstance(result.deadline, UnresolvedDeadline):
        serialised |= {
            "status": "UNRESOLVED",
            "possible_dues": [day.isoformat() for day in result.deadline.possible_dues],
            "due_date_note": result.deadline.due_date_note,
            "unresolved_days": [
                {"date": holiday.day.isoformat(), "name": holiday.name,
                 "jurisdictions": list(holiday.jurisdictions), "reason": reason}
                for holiday, reason in result.deadline.unresolved_days
            ],
        }
    return serialised


def _line(
    *,
    qe_day: str,
    sg_amount: str,
    row: int = 1,
    remitted: str | None = None,
    received: str | None = None,
    employee_id: str = "mcp-1",
    first_to_fund: bool = False,
    out_of_cycle: bool = False,
    next_standard_qe_day: str | None = None,
    db_interest: bool = False,
    remitted_amount: str | None = None,
    matched_amount: str | None = None,
    returned_by_fund: bool = False,
) -> ContribLine:
    """Translate one row using the shared date and money boundary."""
    if returned_by_fund:
        raise InputError(RETURNED_CONTRIBUTION_REFUSAL.format(row=row))
    return ContribLine(
        employee_id=employee_id,
        qe_day=_required_date(qe_day, "qe_day"),
        sg_amount=parse_amount(sg_amount, "sg_amount"),
        remitted=_optional_date(remitted, "remitted"),
        remitted_amount=parse_optional_amount(remitted_amount, "remitted_amount"),
        matched_amount=parse_optional_amount(matched_amount, "matched_amount"),
        received=_optional_date(received, "received"),
        first_to_fund=first_to_fund,
        out_of_cycle=out_of_cycle,
        next_standard_qe_day=_optional_date(next_standard_qe_day, "next_standard_qe_day"),
        db_interest=db_interest,
        row=row,
    )


#: Bundled copy of packages/payday-super-checker/data/gic_rates.json.
#: payday-super-checker moved to a standalone Rust crate after Python 0.2.3, so
#: the PyPI wheel stops at 2026-12-31; tests/test_rate_records_copy.py holds
#: this copy equal to the canonical table.
_BUNDLED_GIC_RATES = Path(__file__).resolve().parents[1] / "payday_gic_rates.json"
GIC_RATES_FILE = _BUNDLED_GIC_RATES
GIC_RATES_URI = "aus_accounting_mcp/payday_gic_rates.json"


def _gic_rate(raw: object, uri: str) -> Decimal:
    value = Decimal(str(raw))
    if not value.is_finite() or value < 0 or value > RATE_CEILING:
        raise RatesError(f"{uri}: invalid GIC annual_pct {raw!r}")
    return value


def _read_gic_table() -> tuple[dict[str, Any], GicTable]:
    """Load and validate the bundled Payday Super GIC table."""
    uri = (
        GIC_RATES_URI
        if GIC_RATES_FILE.resolve() == _BUNDLED_GIC_RATES.resolve()
        else f"file:{GIC_RATES_FILE.name}"
    )
    try:
        text = GIC_RATES_FILE.read_text(encoding="utf-8")
        source = TableSource(
            uri=uri, sha256=hashlib.sha256(text.encode("utf-8")).hexdigest()
        )
        doc = json.loads(text)
        if not isinstance(doc, dict) or not isinstance(doc.get("quarters"), list):
            raise RatesError(f"{uri} must hold a JSON object with a 'quarters' list")
        quarters = [
            GicQuarter(
                start=date.fromisoformat(str(entry["from"])),
                end=date.fromisoformat(str(entry["to"])),
                annual_pct=_gic_rate(entry["annual_pct"], uri),
                seen=str(entry.get("seen", "")),
            )
            for entry in doc["quarters"]
        ]
    except RatesError:
        raise
    except (
        InvalidOperation, json.JSONDecodeError, KeyError, OSError, TypeError, ValueError,
    ) as exc:
        raise RatesError(f"{uri}: {exc}") from exc
    return doc, GicTable(quarters, source=source)


def load_gic() -> GicTable:
    """Return the validated Payday Super GIC table bundled with this server."""
    return _read_gic_table()[1]


def gic_document() -> dict[str, Any]:
    """Return the validated Payday Super GIC JSON document for freshness metadata."""
    return _read_gic_table()[0]


#: Copy of unresolved_days in packages/payday-super-checker/data/business_days.json,
#: which the published 0.2.3 wheel predates: it counts all 4 as business days.
#: tests/test_payday_gic_alignment.py holds this copy equal to the canonical list.
UNRESOLVED_DAYS = (
    (Holiday(date(2026, 9, 28), "King's Birthday", ("WA",), False),
     "LOCAL_SUBSTITUTE_UNRESOLVED"),
    (Holiday(date(2026, 11, 3), "Melbourne Cup Day", ("VIC",), False),
     "LOCAL_SUBSTITUTE_UNRESOLVED"),
    (Holiday(date(2026, 12, 24), "Christmas Eve evening", ("NT", "QLD", "SA"), False),
     "PART_DAY_UNRESOLVED"),
    (Holiday(date(2026, 12, 31), "New Year's Eve evening", ("NT", "SA"), False),
     "PART_DAY_UNRESOLVED"),
)
NOT_YET_DUE = "NOT_YET_DUE"
ISO_DATE = re.compile(r"(\d{4}-\d{2}-\d{2})")
#: Engine texts about the charge, which an open due date withholds.
CHARGE_TEXT = re.compile(r"shortfall|notional earnings|GIC rate table")
#: What s 6(1) leaves open, by the reason each unresolved day carries.
OPEN_QUESTIONS = {
    "PART_DAY_UNRESOLVED": "an evening part-day holiday is 'a day which is a public holiday'",
    "LOCAL_SUBSTITUTE_UNRESOLVED": (
        "a statewide holiday replaced locally in part of a state is a public holiday "
        "'for the whole of' that state"
    ),
}
SAME_ON_EVERY_READING = (
    "on the facts supplied this row is {verdict} on every reading; only the due date, days late "
    "and charge are open"
)
UNPAID_ALSO_POSSIBLE = (
    "UNPAID is also possible: that is the outcome if the fund receipt covers only part of "
    "the SG amount and the actual deadline falls on or after the receipt date but before "
    "the as-at date"
)


@dataclass
class UnresolvedDeadline(Deadline):
    """A deadline that differs between readings of the unresolved days."""

    # Redeclared so that a linter without the engine installed can read the constructor.
    due: date | None
    pathway: str
    possible_dues: list[date] = field(default_factory=list)
    unresolved_days: list[tuple[Holiday, str]] = field(default_factory=list)
    due_date_note: str = ""


def _calendar_readings(calendar: BusinessCalendar) -> Iterator[BusinessCalendar]:
    """The calendar on each reading of the unresolved days.

    Bit i of a reading's position says that UNRESOLVED_DAYS[i] is a public holiday, so
    the first reading has the earliest deadlines and the last has the latest.
    """
    for reading in range(1 << len(UNRESOLVED_DAYS)):
        added = [day for i, (day, _) in enumerate(UNRESOLVED_DAYS) if reading >> i & 1]
        yield BusinessCalendar(
            [*calendar._holidays.values(), *added],
            calendar.verified_from, calendar.verified_until, calendar.coverage_until,
        )


def _deciding_days(values: list[Any]) -> list[tuple[Holiday, str]]:
    """The unresolved days whose reading changes a value, given one value per reading."""
    return [
        unresolved for i, unresolved in enumerate(UNRESOLVED_DAYS)
        if any(value != values[n | 1 << i] for n, value in enumerate(values))
    ]


def _merge_texts(readings: list[list[str]]) -> list[str]:
    """The last reading's texts, qualified where another reading words them differently."""
    if all(texts == readings[-1] for texts in readings):
        return list(readings[-1])
    days = " or ".join(day.day.isoformat() for day, _ in _deciding_days(readings))
    # Splitting on a captured date leaves the wording at even positions, dates at odd.
    split = [[ISO_DATE.split(text) for text in texts] for texts in readings]
    merged = []
    for parts in split[-1]:
        same = [[other for other in texts if other[::2] == parts[::2]] for texts in split]
        alike = [other for others in same for other in others]
        spans = [sorted({min(dates), max(dates)}) for dates in zip(*alike)]
        text = "".join(" to ".join(span) for span in spans)
        text = re.sub(r"(\(due \S+ to [^\s)]+)\)", r"\1, unresolved holiday window)", text)
        merged.append(
            text if all(same) else f"{text} (this depends on whether {days} is a public holiday)"
        )
    return merged


def _open_deadline(
    readings: list[Result], dues: list[date], days: list[tuple[Holiday, str]], holidays: str
) -> UnresolvedDeadline:
    """The deadline to report where the readings give more than one due date."""
    pathways = {result.deadline.pathway for result in readings}
    if len(pathways) == 1:
        pathway = readings[-1].deadline.pathway
    else:
        pathway = ITEM4_ALIGNED if ITEM4_ALIGNED in pathways else "S18C_2_LATEST"
    return UnresolvedDeadline(
        due=None, pathway=pathway, possible_dues=dues, unresolved_days=days,
        due_date_note=(
            f"No fixed due date emitted: depends on unresolved s 6(1) holiday(s) {holidays}. "
            f"Possible due dates: {', '.join(due.isoformat() for due in dues)}."
        ),
    )


def _open_caveat(dues: list[date], days: list[tuple[Holiday, str]], holidays: str) -> str:
    """Why the due date is withheld, the date that is safe and what to do next."""
    questions = " or whether ".join(dict.fromkeys(OPEN_QUESTIONS[reason] for _, reason in days))
    first, last = dues[0].isoformat(), dues[-1].isoformat()
    return (
        f"this deadline depends on unresolved holiday(s) {holidays}: SGAA 1992 s 6(1) does "
        f"not settle whether {questions}. "
        f"Possible due dates are {', '.join(due.isoformat() for due in dues)}; the fund must "
        f"receive the contribution by {first} to be on time on every reading. "
        "aus-accounting-mcp withheld the due date and any charge; payday-super-checker "
        f"{PAYDAY_VERSION} on its own counts each such day as a business day. If the fund "
        f"received the contribution after {first} and by {last}, the verdict turns on that "
        "reading of s 6(1): confirm it with the ATO or an adviser"
    )


def _open_text(text: str, dues: list[date], as_at: date) -> str:
    """An engine caveat, reworded where it takes the due date as settled."""
    span = f"{dues[0].isoformat()} to {dues[-1].isoformat()}"
    if text.startswith("the deadline passed on "):
        text = text.replace(
            f"the deadline passed on {span}", f"the possible deadlines ({span}) have passed"
        )
        return re.sub(
            r"\. Figures assume .*",
            ", but SG charge figures are withheld because the exact due date is unresolved",
            text,
        )
    text = text.replace(
        "The deadline shown is the latest one proved",
        "The possible due dates are the latest ones proved",
    )
    if dues[0] >= as_at:
        return text
    text = re.sub(
        r"the deadline has not passed.*", f"the deadline ({span}) may already have passed", text
    )
    return re.sub(
        r"^this row records no SG amount, so there is nothing to assess\.(.*?)"
        r"(?: \(this depends on [^()]*\))?$",
        f"depending on unresolved holiday status, the deadline ({span}) may already "
        r"have passed, and this row records no SG amount.\1",
        text,
    )


def _out_of_cycle_text(text: str, readings: list[Result], dues: list[date]) -> str:
    """The missing-flag caveat, restated where the readings word it differently."""
    lead, flag, rest = text.partition("the out-of-cycle flag is not set")
    if not flag or "(this depends on" not in rest:
        return text
    # With the flag set, item 2 gives the due date wherever it is the later one.
    flagged = {
        max(day for day in (r.deadline.due, r.deadline.item2_due) if day) for r in readings
    }
    used = f"the deadline ({dues[0].isoformat()} to {dues[-1].isoformat()}) was used"
    if flagged == set(dues):
        effect = ". Setting out_of_cycle=yes would leave the same possible due dates"
    else:
        span = " to ".join(day.isoformat() for day in sorted({min(flagged), max(flagged)}))
        effect = (
            ". If this payday is out of cycle, set out_of_cycle=yes and the deadline "
            f"becomes {span}"
        )
    return f"{lead}{flag}, so {used}{effect} (s 18C(2) items 1, 2 and 4)"


def _open_verdict(readings: list[Result]) -> tuple[str, tuple[str, str] | None, list[str]]:
    """The verdict, its candidates and what the candidates alone do not say."""
    first, last = readings[0], readings[-1]
    verdicts = {result.verdict for result in readings}
    if len(verdicts) == 1 and last.verdict not in {UNKNOWN, *EXPOSED}:
        return last.verdict, None, []
    worse = first.horizon_verdicts[0] if first.horizon_verdicts else first.verdict
    better = last.horizon_verdicts[1] if last.horizon_verdicts else last.verdict
    # The engine words a row that is not yet due as UNKNOWN with no candidates.
    horizon = (
        NOT_YET_DUE if worse == UNKNOWN else worse,
        NOT_YET_DUE if better == UNKNOWN else better,
    )
    if len(verdicts) == 1 and last.verdict in EXPOSED:
        return UNKNOWN, horizon, [SAME_ON_EVERY_READING.format(verdict=last.verdict)]
    candidates = {v for r in readings for v in (r.verdict, *(r.horizon_verdicts or ()))}
    extra = [UNPAID_ALSO_POSSIBLE] if UNPAID in candidates - set(horizon) else []
    return UNKNOWN, None if set(horizon) == {NOT_YET_DUE} else horizon, extra


def _combine(readings: list[Result], as_at: date) -> Result:
    """Combine one row's result on every reading, as the native checker reports it.

    A due date that differs is withheld with the days late and every figure measured
    from it. A verdict survives only where every reading agrees and it carries no charge.
    """
    last = readings[-1]
    notes = _merge_texts([result.notes for result in readings])
    caveats = _merge_texts([result.caveats for result in readings])
    dues = sorted({r.deadline.due for r in readings if r.deadline.due is not None})
    if len(dues) < 2:
        return replace(last, notes=notes, caveats=caveats)

    days = _deciding_days([result.deadline.due for result in readings])
    holidays = "; ".join(
        f"{day.day.isoformat()} ({day.name}, {'/'.join(day.jurisdictions)})" for day, _ in days
    )
    verdict, horizon, extra = _open_verdict(readings)
    return Result(
        last.line,
        _open_deadline(readings, dues, days, holidays),
        verdict,
        notes=[text for text in notes if not CHARGE_TEXT.search(text)],
        caveats=[
            _open_caveat(dues, days, holidays),
            *(
                _open_text(_out_of_cycle_text(text, readings, dues), dues, as_at)
                for text in caveats if not CHARGE_TEXT.search(text)
            ),
            *extra,
        ],
        horizon_verdicts=horizon,
        receipt_established=last.receipt_established,
    )


def _review(lines: list[ContribLine], as_at: str) -> tuple[date, list[Result], GicTable]:
    """Review the lines, and hand back the GIC table the review actually used.

    The table is returned rather than reloaded by the caller so that an
    evidence pack names the table its figures came from, not a second read of
    the same path.
    """
    as_at_day = _required_date(as_at, "as_at")
    try:
        # Inside the try: RatesError is a ValueError, and the handler below is
        # what turns a rate table this engine cannot read into the adapter's
        # own error rather than a raw one from the engine's internals.
        gic = load_gic()
        readings = [
            assess(lines, calendar, gic, as_at_day, transition_allocation_confirmed=False)
            for calendar in _calendar_readings(load_calendar())
        ]
    except OverflowError as exc:
        raise InputError(
            "A date is too far in the future to work with. "
            "Check for placeholder dates such as 9999-12-31."
        ) from exc
    except PreRegimeError as exc:
        raise InputError(str(exc)) from exc
    except ValueError as exc:
        message = str(exc).replace(
            "--confirm-transition-allocation",
            "a human reconciliation of June-quarter balances; this MCP cannot confirm that",
        )
        raise InputError(message) from exc
    results = [_combine(list(row), as_at_day) for row in zip(*readings, strict=True)]
    # On the engine's results, not its output, so report.csv carries the caveat
    # in the row and the pack's hashes bind the report as returned.
    for result in results:
        if _relies_on_kept_receipts(result):
            result.caveats.append(RETURNED_CONTRIBUTIONS_CAVEAT)
    return as_at_day, results, gic


def review_contribution(*, as_at: str, **facts: Any) -> dict[str, Any]:
    """Review one contribution against payday-super-checker."""
    as_at_day, results, _gic = _review([_line(**facts)], as_at)
    return {
        "ok": True,
        "engine": "payday-super-checker",
        "engine_version": PAYDAY_VERSION,
        "law_content_date": LAW_CONTENT_DATE,
        "as_at": as_at_day.isoformat(),
        "assessment_scope": "single_contribution",
        "disclaimer": DISCLAIMER,
        "not_covered": list(SINGLE_NOT_COVERED),
        "result": _serialise(results[0]),
    }


class ContributionInput(BaseModel):
    """One established contribution for a single employer's grouped review."""

    model_config = ConfigDict(extra="forbid", strict=True, str_strip_whitespace=True)
    employee_id: str = Field(min_length=1, max_length=120, description="Stable employee reference.")
    qe_day: str = Field(description="Wage payment date, preferably YYYY-MM-DD.")
    sg_amount: str = Field(description="Established SG liability, AUD decimal string.",
                           json_schema_extra=MONEY_SCHEMA)
    first_to_fund: bool = Field(description="Established first-to-fund eligibility; required.")
    out_of_cycle: bool = Field(description="Established out-of-cycle status; required.")
    db_interest: bool = Field(description="Established defined-benefit status; required.")
    remitted: str | None = Field(default=None, description="Evidenced remittance date.")
    received: str | None = Field(
        default=None,
        description="Evidenced fund-receipt date. Timing only: pair it with matched_amount "
        "(or remitted_amount). Checker 0.1.7 leaves a timely receipt without an amount "
        "UNKNOWN; a late receipt stays LATE without reducing the shortfall. Earlier "
        "checker 0.1.6 assumes full receipt and says so in a caveat.",
    )
    next_standard_qe_day: str | None = Field(default=None, description="Next standard payday.")
    remitted_amount: str | None = Field(default=None, description="AUD remitted for this row.",
                                        json_schema_extra=MONEY_SCHEMA)
    matched_amount: str | None = Field(
        default=None,
        json_schema_extra=MONEY_SCHEMA,
        description="AUD the fund received for this row. Supply it with every received date: "
        "a receipt date alone evidences no amount, and an engine with the receipt-amount "
        "rule will not assess a full receipt as ON_TIME without it.",
    )
    returned_by_fund: bool = Field(
        default=False,
        description="True when the fund returned some or all of this contribution. The "
        "linked checker cannot assess a return, so true refuses the review instead of "
        "reading the receipt as kept.",
    )


def review_contributions(contributions: list[ContributionInput], as_at: str) -> dict[str, Any]:
    """Let the engine assess related rows together, including item 4 alignment."""
    lines = [_line(row=i, **row.model_dump()) for i, row in enumerate(contributions, 1)]
    as_at_day, results, _gic = _review(lines, as_at)
    return {
        "ok": True, "engine": "payday-super-checker", "engine_version": PAYDAY_VERSION,
        "law_content_date": LAW_CONTENT_DATE, "as_at": as_at_day.isoformat(),
        "assessment_scope": "contribution_group", "disclaimer": DISCLAIMER,
        "not_covered": list(GROUP_NOT_COVERED),
        "caveats": [
            "Supply all related contributions for one employer. Employee references are exact.",
            "Receipt amounts must already be allocated to rows without double counting. "
            "This tool does not allocate raw payments or calculate SG entitlement.",
            "No ATO assessment is assumed to have issued. Transition allocation is unconfirmed.",
        ],
        "results": [{"input_row": r.line.row, **_serialise(r, single=False)} for r in results],
    }


def _qualified_pack_files(files: dict[str, str]) -> dict[str, str]:
    """State the limit in the files too, since they are saved without the envelope.

    The Markdown and exceptions.json may change here because they bind to the
    report's hash and nothing binds to theirs. The note goes first so that it
    precedes the engine's status line, whose NO EXCEPTION INDICATORS it qualifies.
    """
    heading = "**Limit on every ON_TIME verdict or candidate.**"
    notice = f"> {heading} {RETURNED_CONTRIBUTIONS_CAVEAT}\n\n"
    queue = json.loads(files["exceptions.json"])
    queue["verdict_qualification"] = dict(PACK_RETURNED_CONTRIBUTIONS_QUALIFICATION)
    return {
        **files,
        "practitioner-review.md": notice + files["practitioner-review.md"],
        "decision-log.md": notice + files["decision-log.md"],
        "exceptions.json": json.dumps(queue, indent=2, ensure_ascii=True) + "\n",
    }


def evidence_pack(contributions: list[ContributionInput], as_at: str) -> dict[str, Any]:
    """Delegate the pack to an engine that provides it; never accept local paths."""
    try:
        from paydaysuper.evidence_pack import build_evidence_pack
    except ModuleNotFoundError as exc:
        if exc.name != "paydaysuper.evidence_pack":
            raise
        raise InputError(
            "Evidence-pack is not available in the installed payday-super-checker. "
            "Use the reviewed source checkout until the engine is released and the "
            "MCP dependency pin is updated. Existing review tools remain available."
        ) from exc
    lines = [_line(row=i, **row.model_dump()) for i, row in enumerate(contributions, 1)]
    as_at_day, results, gic = _review(lines, as_at)
    files = build_evidence_pack(
        results,
        as_at=as_at_day,
        gic_provenance=gic.provenance(),
        rate_tables=(gic.source,) if gic.source else (),
    )
    payload: dict[str, Any] = {
        "ok": True, "engine": "payday-super-checker", "engine_version": PAYDAY_VERSION,
        "law_content_date": LAW_CONTENT_DATE, "as_at": as_at_day.isoformat(),
        "disclaimer": DISCLAIMER,
        "review_exit_code": 2 if json.loads(files["exceptions.json"])["exceptions"] else 0,
        "files": files,
        "caveats": [
            "Private review artefacts. No files are written. Save returned strings as UTF-8 "
            "without altering newlines or the CSV's initial BOM, so the report hash matches.",
            "Source row references are one-based positions in the supplied contribution list.",
            "Supply all related rows for one employer with established receipt allocation. "
            "No ATO assessment is assumed to have issued. Transition allocation is unconfirmed.",
            "Employee identifiers are omitted from the returned pack. The calling host still "
            "receives the input references; use an approved environment and fabricated demos.",
        ],
    }
    if any(_relies_on_kept_receipts(result) for result in results):
        payload["files"] = _qualified_pack_files(files)
        payload["caveats"].append(RETURNED_CONTRIBUTIONS_CAVEAT)
        payload["verdict_qualification"] = dict(PACK_RETURNED_CONTRIBUTIONS_QUALIFICATION)
    return payload
