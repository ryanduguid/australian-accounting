# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Hold the native MCP server to the answers of the published Python one.

usage, in .github/ci:
    NATIVE_CANDIDATE_ROOT=<folder with the executable> python -m unittest -v test_published_server.py

Sends the same calls over stdio to aus-accounting-mcp 0.17.2 from PyPI and to the native
executable. Any figure, verdict, date, refusal or word that differs fails, unless
DIFFERENCES, VARIES or WORDING below lists it with a reason. An entry that no reply needs
fails too.
Where the native server changes an answer on purpose, list the change here. All facts and
retrieval folders are fabricated.
"""

import datetime
import faulthandler
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from collections import Counter
from collections.abc import Iterator
from pathlib import Path
from typing import Any

APP = Path(__file__).resolve().parents[2] / "apps" / "aus-accounting-mcp"
FIXTURES = APP / "tests" / "fixtures" / "native"
#: Wheels only, and nothing uploaded later, so each run compares the same programs.
PUBLISHED = ["uvx", "--no-config", "--no-build", "--python", "3.14",
             "--exclude-newer", "2026-12-24T04:00:00Z", "--from", "aus-accounting-mcp==0.17.2",
             "--with", "australian-tax-calculators==2.3.6", "aus-accounting-mcp"]
#: Bounds both conversations, a cold download included; then prints where they stopped and exits.
SECONDS = 900
#: The published server refuses Division 7A outside its reviewed scope, so has no result to give.
REFUSES = "refuse_div7a"
PAYDAY = r"(calc_payday_super_deadline|review_payday_super_contributions" \
         r"|build_payday_super_evidence_pack)"

ANY = r".*"
#: The native server's last warning on 2026-27 contribution caps over the basic cap.
RELIEF = ("An excess of concessional contributions, or the carried-forward cap used, may be too "
          "high: july_2026_transitional_contributions was not given. IT(TP)A 1997 s 291-25 "
          "disregards certain employer contributions for the June 2026 quarter, not salary "
          "sacrificed, up to the excess over the basic concessional contributions cap. Give the "
          "amount that meets its conditions, or 0 if there is none.")
#: Post-1-July-2026 AASB links appended to worksheet sources: (index, tail_url, new_slug).
ADDED_AASB = (
    (3, "https://www.legislation.gov.au/F2023C00187/latest/text", "aasb-15-dec-2022-0"),
    (2, "https://standards.aasb.gov.au/aasb-136-dec-2022", "aasb-136-jan-2026-0"),
    (5, "https://standards.aasb.gov.au/aasb-101-dec-2022", "aasb-119-dec-2022-0"),
)
#: Tool, place in the reply, the published value, the native one and why they may differ.
#: Values are JSON text, or absent. Nothing else may differ, VARIES and WORDING aside.
DIFFERENCES = (
    (r".*", r".*/engine_version|/server/version", ANY, ANY, "each server reports its own versions"),
    (r".*", r"/error", ANY, ANY, "error wording; whether the call fails must still agree"),
    (r"get_data_freshness", r"/datasets/\d+/provenance/coverage_note", ANY, ANY, "source wording"),
    # Dataset 187 is the lodgment program. Every other dataset's date must agree.
    (r"get_data_freshness|get_lodgment_due_dates",
     r"/datasets/187/source_checked|(/obligations/\d+)?/source_checked",
     r'"2026-10-31"', r'"2026-12-23"',
     "the native lodgment calendar's sources were read again on 23 December 2026"),
    (r"review_gst_coding", r"/counts/supplier_abn_invalid", r"absent", r"0",
     "a count only the native server gives, always 0 as the tool takes no supplier ABN"),
    (r"calculate_tax_worksheet", r"/warnings/2", r"absent", re.escape(f'"{RELIEF}"'),
     "the native server says when the July 2026 relief was not given"),
    *((r"calculate_tax_worksheet|get_data_freshness", rf"(/datasets/\d+)?/sources/{i}", r"absent",
       re.escape(f'"https://standards.aasb.gov.au/{slug}"'), "post-1-July-2026 AASB link")
      for i, _, slug in ADDED_AASB),
)
#: Exact one-occurrence updates applied to the published catalogue after MOVED.
CATALOGUE_UPDATES = (
    ("(Act No. 112 of 2026 Sch 6); omit for none", "(Act No. 112 of 2026 Sch 6); 0 for none"),
    ("which read the same; the ATO's non-commercial loss pages",
     "which read the same but for the defined term real property added by Act No. 86 of 2026 "
     "for income years starting on or after 1 October 2026; the ATO's non-commercial loss pages"),
    *((f'"{tail}"]', f'"{tail}", "https://standards.aasb.gov.au/{slug}"]')
      for _, tail, slug in ADDED_AASB),
)
#: Tool, pattern, replacement and reason, applied to every string in both replies.
VARIES = (
    (PAYDAY, r"payday-super-checker (0\.2\.3|1\.0\.3)\b", "payday-super-checker",
     "each server reports its own versions"),
    (r"calculate_tax_worksheet", r"australian-tax-calculators (2\.3\.6|2\.3\.8)\b",
     "australian-tax-calculators", "each server reports its own versions"),
    (r"build_payday_super_evidence_pack", r"\b[0-9a-f]{64}\b", "digest",
     "the digest of a report that names those versions"),
)
RANGE = r"The displayed experimental SG-charge range across LATE and UNPAID rows is " \
        r"\*\*\$0\.00 to \$0\.00\*\*\. Reconcile it to the source report; it is not an ATO " \
        r"assessment\."
#: Source addresses that the native server names at the page each now opens, read on 28 December 2026.
MOVED = {
    "https://www.ato.gov.au/forms-and-instructions/individual-supplementary-tax-ret"
    "urn-2026-instructions/tax-offset-questions-t3-t9-supplementary-tax-return-2026"
    "/t5-invalid-and-invalid-carer-2026":
        "https://www.ato.gov.au/individuals-and-families/your-tax-return/instructions-t"
        "o-complete-your-tax-return/paper-tax-return-instructions/2026/individual-suppl"
        "ementary-tax-return-2026-instructions/tax-offset-questions-t3-t9-supplementary"
        "-tax-return-2026/t5-invalid-and-invalid-carer-2026",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB16_02-16_COMPnov22_01-24."
    "pdf":
        "https://standards.aasb.gov.au/aasb-16-nov-2022",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB119_08-15_COMPdec22_01-23"
    ".pdf":
        "https://standards.aasb.gov.au/aasb-119-dec-2022",
    "https://www.aasb.gov.au/admin/file/content105/c9/IFRS16_IE_1-22.pdf":
        "https://web.archive.org/web/20230404161405/https://aasb.gov.au/admin/file/cont"
        "ent105/c9/IFRS16_IE_1-22.pdf",
    "https://www.ppsr.gov.au/fees":
        "https://www.ppsr.gov.au/about-us/laws-rules-and-regulations/fees-using-ppsr",
    "https://www.fairwork.gov.au/ending-employment/notice-and-final-pay/dismissal-h"
    "ow-much-notice":
        "https://www.fairwork.gov.au/ending-employment/dismissal",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB112_08-15_COMPmar20_07-21"
    ".pdf":
        "https://standards.aasb.gov.au/aasb-112-mar-2020",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB15_12-14_COMPdec22_01-23."
    "pdf":
        "https://standards.aasb.gov.au/aasb-15-dec-2022",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB3_08-15_COMPdec22_01-23.p"
    "df":
        "https://standards.aasb.gov.au/aasb-3-dec-2022",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB136_08-15_COMPdec22_01-23"
    ".pdf":
        "https://standards.aasb.gov.au/aasb-136-dec-2022",
    "https://aasb.gov.au/admin/file/content105/c9/AASB2022-9_12-22.pdf":
        "https://www.legislation.gov.au/F2023L00015/latest/text",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB101_07-15_COMPdec22_01-24"
    ".pdf":
        "https://standards.aasb.gov.au/aasb-101-dec-2022-0",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB101_07-15_ACOMPdec22_01-2"
    "3.pdf":
        "https://standards.aasb.gov.au/aasb-101-dec-2022",
    "https://www.ato.gov.au/forms-and-instructions/individual-supplementary-tax-ret"
    "urn-2026-instructions/deduction-questions-d11-d15-supplementary-tax-return-202"
    "6/d11-deductible-amount-of-upp-of-a-foreign-pension-or-annuity-2026":
        "https://www.ato.gov.au/individuals-and-families/your-tax-return/instructions-t"
        "o-complete-your-tax-return/paper-tax-return-instructions/2026/individual-suppl"
        "ementary-tax-return-2026-instructions/deduction-questions-d11-d15-supplementar"
        "y-tax-return-2026/d11-deductible-amount-of-upp-of-a-foreign-pension-or-annuity"
        "-2026",
    "https://www.servicesaustralia.gov.au/sites/default/files/2026-07/co029-2607.pd"
    "f":
        "https://www.servicesaustralia.gov.au/sites/default/files/2026-06/co029-2607.pd"
        "f",
}
#: Tool, pattern, replacement and reason. Each turns the published words into the native ones.
#: The native reply is never changed, so any date or number in it must still agree.
WORDING = (
    *(("calculate_tax_worksheet|get_data_freshness", re.escape(f'"{old}"'), f'"{new}"',
       "the source page moved") for old, new in MOVED.items()),
    (r"get_data_freshness|get_reviewed_rate",
     re.escape('"https://www.ato.gov.au/individuals-and-families/income-deductions-offsets-and-rec'
               'ords/tax-offsets/low-income-tax-offset"'),
     '"https://www.ato.gov.au/individuals-and-families/income-deductions-offsets-and-records/'
     'tax-offsets/tax-offsets-a-m/low-income-tax-offset"',
     "the ATO low income tax offset page moved"),
    (r".*", r"(aus_accounting_mcp/payday_|paydaysuper/data/|div7aloan/data/)(?=\w+\.(json|csv))",
     "data/", "the path of a rate table inside each program"),
    (PAYDAY, r"If it is a new starter or a fund switch,",
     "If it is the first after employment starts or recommences (including rehiring a worker "
     "under a new arrangement), or after a fund switch,",
     "which contributions are the first to a fund"),
    (PAYDAY, r"facts or the law do not settle the statutory test",
     "facts do not establish the statutory test", "disclaimer wording"),
    (PAYDAY, r"whether (an evening part-day holiday is 'a day which is a public holiday'"
             r"|a statewide holiday replaced locally in part of a state is a public holiday 'for "
             r"the whole of' that state)",
     "whether an evening part-day holiday is 'a day which is a public holiday' or whether a "
     "statewide holiday replaced locally in part of a state is a public holiday 'for the whole "
     "of' that state", "both servers name each day; the native one gives both readings"),
    (PAYDAY, r"; the fund must receive the contribution by [^|]*? confirm it with the ATO or an "
             r"adviser", "; apply --holidays-override if confirmed",
     "what to do about a due date that the law leaves open; possible_dues must still agree"),
    (PAYDAY, r"UNPAID is also possible: that is the outcome if the fund receipt covers only part "
             r"of the SG amount and the actual deadline falls on or after the receipt date but "
             r"before",
     "because the receipt amount is not evidenced, UNPAID is also possible: that is the outcome "
     "if the receipt covered only part of the SG amount and the actual deadline falls on or after "
     "the receipt date but on or before", "caveat wording"),
    (r"build_payday_super_evidence_pack",
     r"(\| LATE \| 0 \|\\n\| UNPAID \| 0 \|\\n\| UNKNOWN \| ([1-9]\d*) \|\\n\| SKIPPED \| \d+ "
     r"\|\\n\\n)" + RANGE,
     r"\1There are no LATE or UNPAID rows, so no experimental SG-charge range is shown. "
     r"\2 UNKNOWN row(s) remain unresolved.",
     "a pack whose only open rows are UNKNOWN says so, with the count from its own table"),
    (r"build_payday_super_evidence_pack",
     r"(\| LATE \| (?!0 \|\\n\| UNPAID \| 0 \|)\d+ \|\\n\| UNPAID \| \d+ \|\\n\| UNKNOWN \| \d+ "
     r"\|\\n\| SKIPPED \| \d+ \|\\n\\n)" + RANGE,
     r"\1The experimental SG-charge range across LATE and UNPAID rows is **not assessed**: no such "
     r"row carries an estimate. See those rows' notes in the source report.",
     "a pack with no estimated row says so instead of showing $0.00"),
    (r"calculate_tax_worksheet", r'(contribution_caps.*Obtain human review\.\\n)"$',
     rf'\1- {RELIEF}\\n"', "the same warning, in the file note"),
    (r"get_data_freshness", re.escape(CATALOGUE_UPDATES[1][0]), CATALOGUE_UPDATES[1][1], "Div 35"),
)

Call = tuple[str, dict[str, Any]]


def load(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def recorded_calls(value: Any) -> Iterator[Call]:
    """Every tool name with its arguments, wherever a fixture holds them."""
    if isinstance(value, dict):
        if isinstance(value.get("name"), str) and isinstance(value.get("arguments"), dict):
            yield value["name"], value["arguments"]
        value = list(value.values())
    if isinstance(value, list):
        for item in value:
            yield from recorded_calls(item)


def paydays() -> Iterator[Call]:
    """Every payday whose due date can turn on 28 September, 3 November, 24 or 31 December."""
    day = datetime.date(2026, 8, 26)
    while day <= datetime.date(2027, 1, 4):
        rows = [{"qe_day": str(day), "sg_amount": "120.00", "first_to_fund": first,
                 "out_of_cycle": False, "received": received,
                 "remitted": received and str(day)}
                for first in (False, True)
                for received in (None, str(day + datetime.timedelta(days=11)))]
        for row in rows:
            yield "calc_payday_super_deadline", {**row, "as_at": "2027-02-20"}
        if day.weekday() == 2:
            pack = {"as_at": "2027-02-20", "contributions": [
                {**row, "employee_id": f"SYN{number}", "db_interest": False}
                for number, row in enumerate(rows)]}
            yield "review_payday_super_contributions", pack
            yield "build_payday_super_evidence_pack", pack
        day += datetime.timedelta(days=1)


def worksheets(catalogue: dict[str, Any]) -> Iterator[Call]:
    """Each worksheet's own example, then cents and exact half cents in payroll tax."""
    for entry in catalogue.values():
        yield "calculate_tax_worksheet", {"facts": entry["example"]["facts"]}
    for changes in (
        {"jurisdiction": "nsw", "taxable_wages": "204500.00", "australian_wages": "3488000.00"},
        {"jurisdiction": "sa", "taxable_wages": "2000000.99", "australian_wages": "2000000.99"},
        {"jurisdiction": "vic", "taxable_wages": "2000000.99", "australian_wages": "2900000.99",
         "regional_employer": False},
    ):
        yield "calculate_tax_worksheet", {
            "facts": {**catalogue["payroll_tax"]["example"]["facts"], **changes}}


LOOKUPS: tuple[Call, ...] = (
    ("search_accounting_library", {"query": "synthetic credit"}),
    ("read_accounting_library", {"path": "example.md"}),
    ("read_accounting_library", {"path": "../outside.md"}),
    ("search_tax_legislation", {"query": "synthetic levy rate"}),
    ("search_tax_legislation", {"query": "levy exemption small entity", "in_force_only": True}),
    ("read_tax_legislation_section", {"row_id": "C9999A00001:0002:5-10", "neighbours": 1}),
    ("read_tax_legislation_section", {"row_id": "C9999A00001:0009:9-9"}),
    ("define_tax_term", {"term": "small entity"}),
    ("define_tax_term", {"term": "assessable amount"}),
    ("define_tax_term", {"term": "undefined expression"}),
    ("find_citing_provisions", {"row_id": "C9999A00001:0002:5-10"}),
    ("find_citing_provisions", {"row_id": "C9999A00004:0002:2"}),
    ("search_tax_rates", {"query": "levy"}),
    ("search_tax_rates", {"query": "synthetic", "year": "2098-99"}),
    ("search_ato_rulings", {"query": "synthetic reimbursement"}),
    ("search_ato_rulings", {"query": "zone", "family": "Practical Compliance Guideline"}),
    ("read_ato_ruling", {"row_ref": "run-2099-02-01|TXR/TR20991/NAT/ATO/00001|1"}),
)


class Server:
    """One stdio conversation, in an empty folder, with the fabricated retrieval folders."""

    def __init__(self, command: list[str], folder: Path) -> None:
        empty = folder / "empty"
        empty.mkdir(exist_ok=True)
        environment = {name: value for name, value in os.environ.items()
                       if not name.startswith("AUS_")}
        for name, files in load(FIXTURES / "evaluation-files.json")["folders"].items():
            for path, text in files.items():
                (folder / name / path).parent.mkdir(parents=True, exist_ok=True)
                (folder / name / path).write_bytes(text.encode())
            environment[name] = str(folder / name)
        # An argument list and no shell: the pinned command above or this commit's executable.
        self.process = subprocess.Popen(  # NOSONAR nosemgrep
            command, cwd=empty, env=environment, stdin=subprocess.PIPE,  # nosemgrep
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
        self.asked = 0
        self.ask("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                "clientInfo": {"name": "check", "version": "0"}})
        self.send({"method": "notifications/initialized"})

    def send(self, message: dict[str, Any]) -> None:
        assert self.process.stdin
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.process.stdin.flush()

    def ask(self, method: str, params: dict[str, Any]) -> dict[str, Any]:
        assert self.process.stdout
        self.asked += 1
        self.send({"id": self.asked, "method": method, "params": params})
        for line in self.process.stdout:
            if (reply := json.loads(line)).get("id") == self.asked:
                return reply.get("result") or {"isError": True, "protocol": reply["error"]}
        raise AssertionError(f"the server stopped at {method} {json.dumps(params)[:300]}")

    def stop(self) -> None:
        """End the input, on which both servers exit."""
        assert self.process.stdin and self.process.stdout
        self.process.stdin.close()
        self.process.wait(60)
        self.process.stdout.close()


def content(reply: dict[str, Any]) -> Any:
    """What a client reads: the structured result and any text that is not that same result."""
    text = "".join(block.get("text", "") for block in reply.get("content", []))
    if reply.get("isError"):
        return {"error": text or reply.get("protocol")}
    result = reply.get("structuredContent")
    try:
        repeats = result is None or json.loads(text) == result
    except ValueError:
        repeats = False
    if result is None:
        return json.loads(text)
    return result if repeats else {**result, "text beside the result": text}


def with_worksheets(server: Server, arguments: dict[str, Any], reply: dict[str, Any],
                    published: dict[str, Any]) -> dict[str, Any]:
    """The native freshness report with each worksheet it only counts asked for by name."""
    report = reply.get("structuredContent") or {}
    if "worksheets" not in report:
        return reply
    names = [row["dataset"] for row in published["structuredContent"]["datasets"]]
    first = next(at for at, name in enumerate(names) if name.startswith("tax_worksheet:"))
    names = [name for name in names if name.startswith("tax_worksheet:")]
    assert report.pop("worksheets")["count"] == len(names)
    rows = [row for name in names for row in server.ask("tools/call", {
        "name": "get_data_freshness", "arguments": {**arguments, "dataset": name},
    })["structuredContent"]["datasets"]]
    report["datasets"][first:first] = rows
    return {**reply, "content": [{"text": json.dumps(report)}]}


def gave_a_result(reply: dict[str, Any]) -> bool:
    result = reply.get("structuredContent") or {}
    return not reply.get("isError") and False not in (result.get("ok"), result.get("available"))


def leaves(value: Any, path: str = "") -> Iterator[tuple[str, Any]]:
    """Each value with its place. Caveats are 1 value, joined as the evidence pack joins them."""
    if path.endswith("/caveats"):
        value = " | ".join(value)
    items = (value.items() if isinstance(value, dict)
             else enumerate(value) if isinstance(value, list) else ())
    if not items:
        yield path, value
    for key, item in items:
        yield from leaves(item, f"{path}/{key}")


def differences(tool: str, published: dict[str, Any], native: dict[str, Any],
                used: Counter[str]) -> list[str]:
    """Each place where the replies differ and no entry above allows it."""
    if bool(published.get("isError")) != bool(native.get("isError")):
        return [f"isError: published {content(published)}, native {content(native)}"]
    sides = [dict(leaves(content(reply))) for reply in (published, native)]
    found = []
    for path in dict.fromkeys([*sides[0], *sides[1]]):
        # JSON text, so that 1, 1.0, "1" and true stay different.
        old, new = (json.dumps(side[path], ensure_ascii=False) if path in side else "absent"
                    for side in sides)
        for entry in (*VARIES, *WORDING):
            tools, pattern, replacement, _ = entry
            if old != new and re.fullmatch(tools, tool):
                before = old, new
                old = re.sub(pattern, replacement, old)
                if entry in VARIES:
                    new = re.sub(pattern, replacement, new)
                used[pattern] += before != (old, new)
        if old == new:
            continue
        allowed = [place for tools, place, was, now, _ in DIFFERENCES
                   if re.fullmatch(tools, tool) and re.fullmatch(place, path)
                   and re.fullmatch(was, old) and re.fullmatch(now, new)]
        used.update(allowed)
        if not allowed:
            same = next((at for at, (a, b) in enumerate(zip(old, new)) if a != b), 0)
            start = max(same - 80, 0)
            found.append(f"{path}: published {old[start:start + 300]}, "
                         f"native {new[start:start + 300]}")
    return found


def pointed(value: Any, pointer: str) -> Any:
    """The value at a JSON Pointer, or None."""
    for part in pointer.split("/")[1:]:
        part = part.replace("~1", "/").replace("~0", "~")
        try:
            value = value[int(part) if isinstance(value, list) else part]
        except (KeyError, IndexError, ValueError, TypeError):
            return None
    return value


def unmet(case: dict[str, Any], reply: dict[str, Any]) -> list[str]:
    """Where a reply misses what conformance/cases.json expects."""
    if wanted := case.get("expect_error_contains"):
        text = json.dumps(reply.get("content"), ensure_ascii=False)
        return [] if reply.get("isError") and wanted in text else [f"no error with {wanted!r}"]
    result = reply.get("structuredContent")
    return [f"{pointer}: expected {value!r}, got {pointed(result, pointer)!r}"
            for pointer, value in case["expect"].items() if pointed(result, pointer) != value]


class PublishedServer(unittest.TestCase):
    maxDiff = None

    @classmethod
    def setUpClass(cls) -> None:
        executable = "aus-accounting-mcp.exe" if sys.platform == "win32" else "aus-accounting-mcp"
        native = [str(Path(os.environ["NATIVE_CANDIDATE_ROOT"]) / executable)]
        cls.cases = load(APP / "conformance" / "cases.json")["cases"]
        calls = [*recorded_calls(load(FIXTURES / "adapter-contracts.json")),
                 *recorded_calls(load(FIXTURES / "return-and-format.json")),
                 *((case["tool"], case["arguments"]) for case in cls.cases),
                 *LOOKUPS]
        cls.tools, cls.catalogues, cls.replies = [], [], []
        faulthandler.dump_traceback_later(SECONDS, exit=True)
        for command in (PUBLISHED, native):
            with tempfile.TemporaryDirectory() as folder:
                server = Server(command, Path(folder))
                try:
                    cls.tools.append([tool["name"] for tool in
                                      server.ask("tools/list", {})["tools"]])
                    scope = server.ask("resources/read", {"uri": "aus-accounting://scope"})
                    cls.catalogues.append(
                        json.loads(scope["contents"][0]["text"])["calculation_worksheets"])
                    if command is PUBLISHED:
                        cls.examples = [*paydays(), *worksheets(cls.catalogues[0])]
                        calls += cls.examples
                        cls.calls = list({json.dumps(call): call for call in calls}.values())
                    replies = [server.ask("tools/call", {"name": name, "arguments": arguments})
                               for name, arguments in cls.calls]
                    if command is native:
                        replies = [
                            with_worksheets(server, arguments, reply, published)
                            if name == "get_data_freshness" else reply
                            for (name, arguments), reply, published
                            in zip(cls.calls, replies, cls.replies[0], strict=True)]
                    cls.replies.append(replies)
                finally:
                    server.stop()
        faulthandler.cancel_dump_traceback_later()

    def compare(self, used: Counter[str]) -> list[str]:
        return [f"{name} {json.dumps(arguments)[:300]}\n    {place}"
                for (name, arguments), *replies in zip(self.calls, *self.replies, strict=True)
                for place in differences(name, *replies, used)]

    def test_every_reply_agrees(self) -> None:
        used: Counter[str] = Counter()
        found = self.compare(used)
        if found:
            self.fail(f"{len(found)} differences:\n" + "\n".join(found[:40]))
        published = json.dumps(self.catalogues[0])
        for old, new in MOVED.items():
            published = published.replace(json.dumps(old), json.dumps(new))
        for old, new in CATALOGUE_UPDATES:
            self.assertEqual(published.count(old), 1, old)
            published = published.replace(old, new)
        self.assertEqual(json.loads(published), self.catalogues[1])
        listed = [entry[1] for entry in (*DIFFERENCES, *VARIES, *WORDING)]
        self.assertEqual([entry for entry in listed if not used[entry]], [], "unused entries")
        print(f"{len(self.calls)} calls agree")

    def test_every_published_tool_gave_a_result(self) -> None:
        self.assertEqual(set(self.tools[0]) - set(self.tools[1]), set(), "tools dropped")
        for replies in self.replies:
            answered = Counter(name for (name, _), reply in zip(self.calls, replies, strict=True)
                               if gave_a_result(reply))
            self.assertEqual(set(self.tools[0]) - set(answered) - {REFUSES}, set())
            # Otherwise calls that failed on both servers would count as agreement.
            self.assertGreaterEqual(answered.total(), 1791)
        print({name: answered[name] for name in self.tools[0]})

    def test_every_payday_and_worksheet_example_gave_a_result(self) -> None:
        for replies in self.replies:
            by_call = {json.dumps(call): reply
                       for call, reply in zip(self.calls, replies, strict=True)}
            refused = [call for call in self.examples
                       if not gave_a_result(by_call[json.dumps(call)])]
            self.assertEqual(refused, [])

    def test_the_conformance_cases_hold_for_both(self) -> None:
        for replies in self.replies:
            by_call = {json.dumps(call): reply
                       for call, reply in zip(self.calls, replies, strict=True)}
            for case in self.cases:
                with self.subTest(case=case["id"]):
                    reply = by_call[json.dumps((case["tool"], case["arguments"]))]
                    self.assertEqual(unmet(case, reply), [])

    def test_one_changed_figure_verdict_date_or_error_fails(self) -> None:
        case = next(case for case in self.cases if case["id"] == "payday_nothing_received")
        index = self.calls.index((case["tool"], case["arguments"]))
        published, native = (replies[index] for replies in self.replies)
        self.assertEqual(unmet(case, native), [])
        for pointer, value in (("/result/final_shortfall", "120.01"),
                               ("/result/verdict", "LATE"), ("/result/due", "2026-08-18")):
            with self.subTest(pointer=pointer):
                expected = {**case, "expect": {**case["expect"], pointer: value}}
                self.assertEqual(len(unmet(expected, native)), 1)
                changed = json.loads(json.dumps(published))
                changed["structuredContent"]["result"][pointer.rsplit("/", 1)[1]] = value
                changed["content"] = [{"text": json.dumps(changed["structuredContent"])}]
                [found] = differences(case["tool"], changed, native, Counter())
                self.assertTrue(found.startswith(f"{pointer}: published \"{value}\""), found)
        [found] = differences(case["tool"], {**published, "isError": True}, native, Counter())
        self.assertTrue(found.startswith("isError"), found)

    def test_a_change_beside_an_allowed_difference_fails(self) -> None:
        for tool, pattern, replacement in (
            (PAYDAY, r"\(due [-0-9]+ to [-0-9]+, unresolved",
             "(due 2099-01-01 to 2099-01-02, unresolved"),
            (PAYDAY, r"(Possible due dates are )[-0-9]+", r"\g<1>2099-01-01"),
            (r"build_payday_super_evidence_pack", r"\d+( UNKNOWN row)", r"77\1"),
            (r"build_payday_super_evidence_pack",
             r"There are no LATE or UNPAID rows.*?unresolved\.",
             "The experimental SG-charge range across LATE and UNPAID rows is **not assessed**: no "
             "such row carries an estimate. See those rows' notes in the source report."),
            (r"get_data_freshness|get_lodgment_due_dates", r"(source_checked\W+)[-0-9]+",
             r"\g<1>1999-01-01"),
            (r"review_gst_coding", r"(supplier_abn_invalid\W+)0", r"\g<1>99"),
        ):
            with self.subTest(pattern=pattern):
                self.assertGreater(self.changed_replies(tool, pattern, replacement), 0)

    def changed_replies(self, tool: str, pattern: str, replacement: str) -> int:
        """Change each native reply that matches, and require every changed place to be found."""
        changed_replies = 0
        for (name, _), published, native in zip(self.calls, *self.replies, strict=True):
            changed = json.loads(re.sub(pattern, replacement, json.dumps(native)))
            if native.get("isError") or changed == native or not re.fullmatch(tool, name):
                continue
            changed_replies += 1
            before, after = (dict(leaves(content(reply))) for reply in (native, changed))
            found = differences(name, published, changed, Counter())
            self.assertEqual({place.split(": ")[0] for place in found},
                             {path for path in after if after[path] != before[path]})
        return changed_replies


if __name__ == "__main__":
    unittest.main()
