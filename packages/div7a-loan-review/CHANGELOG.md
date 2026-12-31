# Changes

## Unreleased

The `rate` command escapes terminal control sequences in override citations
when printing text. JSON retains the supplied values.

`review-register` takes a list of `constituent_loans`, forms the amalgamated loans
under s 109E(3) and reviews each. It shows which loans joined, which were left out
and which fact is missing. A register row gives the same result as before.
A loan is `UNKNOWN` where its rate is below the benchmark for the loan year or a later
year but not below all of them, where the company's years do not end on 30 June, or
where its lodgment day is after the `as_at` date supplied. A year that has not ended at
`as_at` shows no shortfall.

A `--rates-override` file with JSON nested more than 490 levels deep is now refused
as not valid JSON. Deep enough nesting used to crash the program.

- `review` prints a terminal control character in a loan ID, borrower reference or
  out-of-scope reason as its escape, such as `\u{1b}`. JSON output is unchanged.

## 1.0.2 (unreleased)

This is the final PyPI release. `pip install div7a-loan-review==1.0.2` installs the
Rust program's `div7a-loan-review` command, from wheels that hold this release's
executables for Windows, macOS and Linux on x86-64 and ARM64. Keep the `==1.0.2`: on
any other platform, a plain `pip install div7a-loan-review` can install an old
Python version without a warning.

Python 0.3.2 and earlier stay on PyPI for exact pins. New versions go to crates.io
and GitHub Releases only.

No calculation, check or option changes since 1.0.1. The Python modules are gone;
for changes from Python 0.3.2, see the earlier entries.

## 1.0.1

The minimum yearly repayment now rounds an exact half cent up. The
regression test includes the previous rounding error. This patch replaces
the unpublished 1.0.0 build.

## 1.0.0 (superseded)

Standalone Rust binary, replacing Python package 0.3.2 and its `div7aloan`
import API. The `rate`, `gate`, `myr` and `review` commands keep their flags,
help, validation, text and JSON output, and exit codes. The former API
functions are JSON stdin subcommands, documented in README.md. No benchmark
rate, statutory test, formula, rounding, refusal, reason code or message is
intentionally changed, apart from the 3 refusals added under Documented
divergences.

### Changed

- `rollforward` anchors: 4 cases of a fabricated $70,000 loan at the 2024-25
  and 2025-26 benchmark rates, worked by hand from s 109E(7) and the ATO's
  daily-balance day count (`tests/data/rollforward-anchors.json`). No result
  changed.
- A test that a substituted accounting period cannot be entered: the year of
  income is a label, and its year runs 1 July to 30 June.
- Relicensed Ryan Duguid's code under AGPL-3.0-or-later with section 7(b) attribution terms.

### Added

- A dated scope note on *Commissioner of Taxation v Bendel* [2026] HCA 18 in the README and
  DISCLAIMER. It adds no calculation.
- `derive` writes a minimum yearly repayment derivation: the input, ten steps
  each naming the ITAA 1936 provision it applies, and the
  `minimum-yearly-repayment` result unchanged. `verify` rederives a saved
  derivation offline and names the first step that differs (exit 1), or
  confirms it (exit 0). Both read only the compiled-in benchmark table.
- `rollforward` reads one year of an amalgamated loan on stdin (the year, the
  year the loan was made, the balance at 1 July and dated repayments) and works
  out the year's interest at the benchmark rate and the amount not repaid at
  30 June under s 109E(7), period by period, in the new `rollforward` module.
  The day count is the ATO's worked example's; the 366-day divisor, rounding
  each period to cents and the nil balance once repayments pass the opening
  balance are the ATO calculator's, and the output says so. In the first year
  after the loan year it follows the worked example's opening balance and says
  that the ATO's preceding paragraph points the other way. It refuses the loan
  year, a year without a reviewed rate, a repayment outside the year, a
  repayment of nil and repayments beyond the balance and the year's interest.
- `wasm/` builds the derivation for `wasm32-unknown-unknown`, exporting
  `alloc`, `dealloc`, `derive` and `verify` over JSON.
- `api::myr_facts` is visible inside the crate for the derivation; the public
  library API is unchanged apart from the new `derivation` and `rollforward`
  modules.

- `tests/verdict_cases.rs` turns the edge cases in a published reviewer verdict,
  under CC BY 4.0, the default in the bounty's terms, into fabricated cases, or
  states why one does not apply. The engine needed no change.

### Documented divergences

- Python imports, dataclasses, enums, exception classes and package version
  lookup are removed. `--version` and the JSON envelope's `version` report the
  Cargo version, 1.0.0; Python 0.3.2 reported `0.3.2`.
- The frozen rate table moves from `div7aloan/data/benchmark_rates.csv` to
  `data/benchmark_rates.csv` and is compiled into the binary. Its manifest URI
  is `data/benchmark_rates.csv`; its SHA-256 is unchanged. A table the JSON API
  loads from a path reports `file:<name>`, as Python did for a table outside
  the package.
- An exception the Python engine did not catch, which printed a traceback and
  exited 1, prints one `error:` line with the traceback's last line and exits
  1: `error: decimal.DivisionByZero` for a reviewed rate too small to move
  `1 + rate` at 60 digits, `error: UnicodeDecodeError: ...` for an override
  file that is not UTF-8, and `error: AttributeError: ...` for an override row
  whose optional field is not a string. A trapped decimal signal prints its
  class alone, without the detail Python's traceback added after it.
- Output is UTF-8 with native text-mode newlines, and lone surrogates from the
  command line are escaped, as before. Python's encoding overrides
  (`PYTHONIOENCODING`, `PYTHONUTF8=0`) are not supported; argparse colour
  (`PYTHON_COLORS`, `NO_COLOR`, `FORCE_COLOR`) and width (`COLUMNS`) controls
  are, and are differential-tested.
- On Unix, a stdout or stderr the binary cannot write (a closed pipe, a full
  disk) is reported as Python's interpreter shutdown reported it: `Exception
  ignored while flushing sys.stdout:` and the OSError on stderr, with exit 120.
  The binary writes its output once, at the end, so this is its policy for every
  write failure; Python could instead fail inside a command when output passed
  its 8 KiB buffer, and report that through the command's own error handler. On
  Windows the binary exits 1 without that message.
- The CSV field size limit is fixed at Python's default, 131,072 characters; a
  library caller could lower it in Python. `load-rows` omits a row's extra
  unnamed cells, which `csv.DictReader` gathered under a `None` key.
- The JSON stdin commands call each function as Python would have been called
  with the same keyword arguments: an omitted field takes the function's default
  (`load-table` without a path reads the frozen table) and an explicit `null` is
  passed as `None`; an omitted required argument is refused as `<name> is
  required`, where Python raised `TypeError`. Every JSON integer stays exact, as
  Python's `int` does, up to the 4,300 digits Python's `json.loads` accepted. The
  boundary refuses input over 8 MiB and lone Unicode surrogate escapes; its own
  refusals exit 2.
- The JSON a command reads from standard input or from `verify FILE`, and the
  input of the WebAssembly build, refuse an object that repeats a key, at any
  depth, as `invalid JSON: duplicate key "<key>"` (exit 2 on the command
  line). Python's `json.loads`, and earlier 1.0.0 builds, kept the last value
  without a word. Keys are compared as decoded, so an escaped spelling counts
  as a repeat. `au-accounting div7a` gives the same refusal. A rate override
  file is read as before and still keeps the last value.
- A reason without its code, and comparing a year of income with a bare
  number, can no longer be written: reasons and codes are built as pairs, and
  years are typed.
- A s 109E(6) amount on exactly half a cent now rounds up, as `ROUND_HALF_UP`
  says. The formula as ported from Python 0.3.2 divided by 1 + rate at 60
  digits and could fall just short of the half cent: 527,825.00 at 19.74% over
  one year is 632,017.655, which earlier 1.0.0 builds gave as 632,017.65 and
  now give as 632,017.66. No frozen Python answer changed.
- The Python/PyPI release workflow and the fast-check property bridge are
  removed. The formula properties run as seeded Rust tests against exact
  rational arithmetic. Until the MCP server links this crate, the uv workspace
  installs the 0.3.2 Python release from PyPI for the MCP server and
  `lodgeit-calculator-adapter`. A signed native publisher remains a separate
  release task.
- The workbook builder is the Rust `build_workbook` example
  (`cargo run --example build_workbook`), replacing `tools/build_workbook.py`;
  its formula tests run under `cargo test`, and it imports the engine constants
  it restates instead of copying them (`facts::TRUE` and `facts::FALSE` are
  public for it). The shipped workbook's tests stay at the repository root in
  `tests/test_div7a_workbook.py`, which holds it to the engine's review frozen
  in `tests/data/workbook-sample.json`. The rebuilt workbook records engine
  1.0.0, shows its PASS, REVIEW and BLOCKED status colours, which the
  openpyxl-built workbook's conditional formats never displayed in Excel, and
  names portrait A4 in each sheet's page setup. Every calculated result is
  unchanged.
- A register review (`review`, `myr` and `review-register`) refuses the minimum
  yearly repayment with `REFUSED_REMAINING_TERM_ABOVE_MAXIMUM_TERM` where the
  gate passed the loan, its security facts establish the s 109N(3) maximum term
  (7 or 25 years, before any s 109N(3A) to (3D) reduction, which can only
  shorten it), and `remaining_term_years`, rounded up, is longer. Python
  0.3.2 worked a repayment from those facts. They cannot both hold: each
  constituent loan's term is within its maximum term (s 109E(3)(b),
  s 109N(1)(c)), the constituent loans share one maximum term (s 109E(3)(c)),
  and the s 109E(6) remaining term is at most the longest of their terms. The
  refusal tells the caller to enter a loan secured and extended under
  s 109E(3A) as the new amalgamated loan s 109E(3B) creates. A row
  whose security facts are unknown, a gate that did not pass and the
  `minimum-yearly-repayment` command are unchanged. The replay applies the 17
  changed generated answers from `tests/data/amendments.json`, leaving the
  frozen Python record unchanged.
- A register review also refuses the minimum yearly repayment, with
  `REFUSED_REMAINING_TERM_ABOVE_LOAN_TERM`, where the gate passed the loan and
  `remaining_term_years`, rounded up, is longer than the row's own
  `maximum_term_years`, rounded up. The s 109E(6) remaining term is the longest
  constituent-loan term less the years since the loan year, so it cannot be
  longer than that term. Python 0.3.2 and earlier 1.0.0 builds worked a lower
  repayment from such a row, such as a 5-year unsecured loan entered with 7
  years remaining. For an amalgamated loan, `maximum_term_years` is the longest
  constituent-loan term. Where the remaining term is also past the maximum term,
  only `REFUSED_REMAINING_TERM_ABOVE_MAXIMUM_TERM` is given. The
  `minimum-yearly-repayment` command gives it only when given
  `maximum_term_years` (below).
  The replay applies 26 more changed generated answers and updates 1 from the
  earlier change. In 2 of them the refused row was the register's only
  undecided one, so the run now exits 2 instead of 0; those cases set
  `exit_code_changes`, which the replay now requires for any changed exit code.
- A register review also refuses the minimum yearly repayment, with
  `REFUSED_REMAINING_TERM_ABOVE_TERM_LESS_YEARS_ELAPSED`, where the gate passed
  the loan, `year_loan_made` is earlier than the year reviewed, and
  `remaining_term_years`, rounded up, is longer than `maximum_term_years` less
  the years from the end of the loan year to the end of the year before the one
  reviewed, rounded up after the subtraction (s 109E(6) paragraph (b)). Python
  0.3.2 and earlier 1.0.0 builds worked a lower repayment from such a row, such
  as a 7-year loan made in 2020-21 entered with 7 years remaining in 2025-26,
  when at most 3 remain. In the first repayment year nothing has elapsed, so the
  limit is the loan's term and `REFUSED_REMAINING_TERM_ABOVE_LOAN_TERM` covers
  it; where either earlier refusal applies, only it is given. A row without
  `year_loan_made` and the `minimum-yearly-repayment` command are unchanged. The
  years are counted as 12-month years of income, so the count can be out by part
  of a year for a company whose accounting period changed in between; a
  substituted accounting period stays outside v1. The refusal tells the caller
  that a loan secured and extended under s 109E(3A) has the year before the
  later year of income as its `year_loan_made`, because s 109E(3B) treats the
  new amalgamated loan as made just before that year starts. The replay applies
  5 more changed answers and updates 2 from the earlier changes. One is an API
  call, which the replay can now amend by the hash of its frozen answer. Another
  reviews `examples/sample_loans_myr_met.csv`, whose remaining terms are those
  for 2026-27, for 2027-28: all 3 rows are now refused and the run exits 2
  instead of 0.
- The `minimum-yearly-repayment` command and `derive` take an optional
  `maximum_term_years`, the loan's own term, in `facts` or in the `mapping`
  row, and then give `REFUSED_REMAINING_TERM_ABOVE_LOAN_TERM` and
  `REFUSED_REMAINING_TERM_ABOVE_TERM_LESS_YEARS_ELAPSED` as a register review
  does. Without it, a repayment figure carries a caveat that no remaining-term
  limit was checked, so a derivation saved earlier with a figure no longer
  verifies. A `maximum_term_years` that cannot be read, which was ignored
  before, is now an error: in `facts`, one that is not a decimal; in a
  `mapping` row, one the register would refuse. A saved derivation holding one
  now fails `verify` with that error. The s 109N(3) maximum-term refusal needs
  security facts, which the
  command does not take; a gate that passed the same term has checked it
  against that maximum.
- A loan secured and extended under s 109E(3A) is entered with its agreed term
  counted from when it was first made (at most 25 years, s 109E(3A)(e)) less
  the time it had already run before the extension as its
  `maximum_term_years`, which is how the ATO works its term ('Loans by private
  companies', ato.gov.au, last updated 2 July 2026: 'The maximum term of the
  loan becomes 25 years less the period of the term already expired when the
  loan was unsecured'). On a literal reading, s 109E(3B) and (6) allow a remaining
  term of 25 in the later year of income; the ATO's working gives the higher
  repayment. The reasons for `REFUSED_REMAINING_TERM_ABOVE_MAXIMUM_TERM` and
  `REFUSED_REMAINING_TERM_ABOVE_TERM_LESS_YEARS_ELAPSED` say so. The replay
  applies 33 more changed answers and updates 23 from the earlier changes.
- The Excel workbook gives the same 3 remaining-term refusals, in the same
  order, after a nil remaining term and before a nil rate. Earlier 1.0.0
  workbooks worked a repayment, and could show a shortfall, where the engine
  refused one. A row with no known `year_loan_made` no longer gets the
  benchmark-year mismatch as its reason, which the engine gives only with a
  known loan year. The mixed sample gains a blank `year_of_income_being_tested`
  column and 6 fabricated rows, L-109 to L-114: one for each refusal, one with
  no loan year and a nominated benchmark year, a 7-year loan made in 2024-25
  with 6 years remaining in 2026-27 and a 6.5-year loan made in 2025-26 with 7
  remaining, each the longest it can have, which still get a figure. The
  workbook's frozen engine review and model are regenerated for them, and the
  root workbook test now also holds each refusal's reason to the engine's
  first reason code.

### Verification

A differential harness exported base 83288b0, ran its pytest suite and captured
the calls and command runs 204 test functions made (up to 60 per test), then
compared Python 3.15.0 with the Rust binary on those and on generated API calls
and command runs: registers with odd cells, overrides valid and malformed,
argparse errors, colour and width settings. A deterministic group adds every
counterexample from the final review (special operands in the formula, gate
verdicts, non-mapping rows, argument presence, rate-table read order, argparse
edge cases). All 3,622 results match byte for
byte after 1,230 documented adaptations (the version, table URI and traceback
lines above). They
are frozen in `tests/data/python-cases.json` and replayed by `tests/parity.rs`.
`tests/BEHAVIOURS.md` maps each original test to its Rust coverage.

### Dependencies and reuse

Python 0.3.2 had no third-party runtime dependencies. The Decimal emulation is
The WIP Tally's BigUint port of Python's `decimal`, with Australian Tax
Calculators' per-thread precision, extended here with ROUND_CEILING and
libmpdec's integer power (`_mpd_qpow_uint`, with its power-of-one and
certain-underflow checks). The CSV reader, JSON reader, path and OSError text,
argparse and terminal helpers come from The WIP Tally's port. Rust
num-bigint, num-integer and num-traits implement exact arithmetic; serde_json,
with insertion order preserved, writes the JSON; sha2 digests the rate table;
libc reads Unix terminal state. This component owns its copies and depends on
no other engine.
