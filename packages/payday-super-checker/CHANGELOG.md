# Changes

## 1.0.3 - 2026-12-29

A `--mapping-file` or `--holidays-override` file with JSON nested more than 490
levels deep is now refused as not valid JSON. Deep enough nesting used to crash the
program.

## 1.0.2 - 2026-12-23

This is the final PyPI release. `pip install payday-super-checker==1.0.2` installs
the Rust program's `payday-super-check` command, from wheels that hold this
release's executables for Windows, macOS and Linux on x86-64 and ARM64. Keep the
`==1.0.2`: on any other platform, a plain `pip install payday-super-checker` can
install an old Python version without a warning.

Python 0.2.3 and earlier stay on PyPI for exact pins. New versions go to crates.io
and GitHub Releases only.

When no late or unpaid line has a published interest rate, the summary's total and
the range in `review-pack` and `evidence-pack` now say that the SG charge is not
assessed. They showed $0.00. When only some lack a rate, the packs say how many
rows the range leaves out. With no `LATE` or `UNPAID` row, the packs give the
number of `UNKNOWN` rows, if any, instead of a $0.00 range.

Compared with Python 0.2.3:

- Paydays that turn on 28 September, 3 November, 24 December or 31 December 2026
  are now `UNKNOWN`, where 0.2.3 could say `LATE` or `UNPAID`.
- `import` no longer takes a remittance date from Xero's Super Payment Date
  column, and exits 2 when that leaves the date blank.
- The interest table runs to 31 March 2027 (0.2.3's ends on 31 December 2026).
  Later rates come only with newer versions on crates.io and GitHub Releases.
- The Python modules are gone. The earlier entries give the other changes.

Compared with Rust 1.0.1:

- A payday linked to an earlier contribution is now `UNKNOWN`, with each possible
  due date and no days late or charge, where an unresolved holiday decides whether
  that contribution was on time (SGAA 1992 s 18C(2) item 4). The exceptions are a
  payday received in time on every reading, and one remitted in time on every reading
  with no receipt recorded. 1.0.1 could give a firm `UNPAID` or `LATE`, due date and
  charge. For example, with a first contribution for 28 August 2026 received on 29
  September, the 31 August payday is now due on 9 or 29 September. The possible due
  dates of linked paydays are also exact where they combine 2 deadlines that depend
  on the same holiday.
- Item 4 now also extends a second receipt on a first-contribution row. Where an
  earlier on-time contribution had a later due day than the row's usual period, a
  second receipt by that day is `ON_TIME`. 1.0.1 gave `UNKNOWN` unless the due day
  was also later than the row's own 20 business days.
- A second receipt that is on time on only some readings of an unresolved holiday is
  now `UNKNOWN`, where 1.0.1 could say `ON_TIME`. An example is a first contribution
  for 22 December 2026 received on 8 January 2027, then one for 23 December received
  on 20 and 25 January.
- Where the reason for an undecided second receipt gives the earliest day item 4 could
  allow, it now gives the latest day too. A part-paid row can still be `ON_TIME` until
  that day.
- An `UNKNOWN` row with no returns, whose receipts cover the whole amount but whose
  second receipt is late on every reading, gives `LATE` as its only possible result.
- A linked payday names only the unresolved holidays that change its due date.
- A part-paid row can still be `NOT_YET_DUE` where an earlier contribution without
  evidence could extend its deadline beyond the as-at date.

## 1.0.1

This patch replaces the unpublished 1.0.0 build. Tests now check the
2026-27 worked dates against a separate calendar. It retains the checks for
returned contributions and updates the version in exported evidence.

## 1.0.0 (superseded)

Standalone Rust binary, replacing Python package 0.2.2 and its `paydaysuper`
import API. The check, `import`, `review-pack` and `evidence-pack` commands keep
their flags, help, validation, console output, written files and exit codes.
The former API functions are JSON stdin subcommands, documented in README.md.
No deadline, business-day, GIC, notional-earnings, uplift, rounding, refusal or
message rule is intentionally changed, except the Employment Hero Beam
status, the returned contributions and the receipt evidence columns below (their
refusals, and 3 more fields in every printed list of valid fields), the
wording of the first-contribution hint on a late line, and the import's notice
of skipped super rows.

### Changed

- Relicensed Ryan Duguid's code under AGPL-3.0-or-later with section 7(b) attribution terms.

### Added

- `import` names every super row it skips because the profile does not read its
  contribution type as super guarantee: one warning gives the count and each
  type with up to 20 of its row numbers. Python 0.2.2 dropped those rows
  silently unless every row was skipped. Which rows are skipped, every figure
  and the exit code are unchanged. The JSON `read-super` adds `skipped` when it
  left a row out, and `import-files` carries the warning.

- `usi-check` reads the USIs in a CSV against your local copy of the daily USI
  extract from Super Fund Lookup. `LISTED` means only that the extract shows the
  USI in date with no contribution restrictions; anything else is `UNVERIFIED`
  with a reason. It is a separate command, so no deadline, verdict or report
  column of the check changes. The extract is never downloaded, bundled or
  republished.
- A contribution a fund returned can no longer stay `ON_TIME`. The optional
  `returned_by_fund` column leaves a row `UNKNOWN`, attention-driving and with no
  exposure. `--events`, on the check and `evidence-pack` commands, takes dated,
  amount-specific returns and fund receipts: partial returns, no double counting,
  late notification and the first eligible contribution, against the unchanged
  deadline. On a line with a return, a kept receipt is `UNKNOWN` until an `allocated`
  event shows the fund allocated it, a late receipt allocated only on or after the
  assessment date has its figures withheld, and a return more than 3 business days after
  its receipt stays `UNKNOWN`. A file whose return column the mapping cannot read is
  refused. The JSON `assess` subcommand takes the same facts as `returned_by_fund`
  and `events` on a line. Sources are in
  `docs/primary-source-review-2026-10-31.md`; limits are PSC-3 in `LIMITATIONS.md`.
- The Excel workbook has a `returned_by_fund` column with the same meaning: the row
  is `UNKNOWN`, with no exposure, between `UNPAID` and `ON_TIME` or `LATE`, and such a
  row with no SG amount to test is `BLOCKED`. An Events sheet takes the `--events`
  columns: a line an event names is `UNKNOWN` between `UNPAID` and `ON_TIME` with no
  exposure, because the workbook does not weigh events, and an event that names no
  line, names several or cannot be read is `BLOCKED`.
- Optional `receipt_evidence`, `mvr_status` and `fund_error_ref` columns, also on
  the JSON `assess` line, record where a receipt is known from, the fund's member
  verification answer and any fund error. They change no verdict, figure or exit
  code: the row's notes list them, a fund error or failed verification adds a caveat,
  and a row they contradict is refused. An `AT_RISK` row for a QE day to 30 June 2027,
  remitted on the QE day and with no fund error received, gets a note quoting
  the ATO's first-year approach and stays `AT_RISK`. Sources are in
  `docs/primary-source-review-2026-11-08.md`; limits are PSC-4 in `LIMITATIONS.md`.
- `import` writes `returned_by_fund=yes` for Beam's 'Sent to fund with refund', in
  a column that appears only when a row needs it. It says no supported export
  carries a fund receipt date, because only the shipped profiles were inspected.
  Profiles may list `refund_unreconciled` values under `remitted_status`.
- `derive` writes a due-date derivation for one contribution: the input, eight
  steps each naming the SGAA 1992 provision or instrument it applies, and the
  deadline. `verify` rederives a saved derivation offline and names the first
  step that differs (exit 1), or confirms it (exit 0). Both read only the
  bundled calendar.
- `wasm/` builds the derivation for `wasm32-unknown-unknown`, exporting
  `alloc`, `dealloc`, `derive` and `verify` over JSON. Writing an evidence pack
  is refused on targets other than Unix and Windows, which cannot create its
  private folder.
- The public library API is unchanged apart from the new `derivation` module.

### Migration

- `paydaysuper` imports become JSON stdin subcommands named after the function
  with hyphens: `assess`, `render-csv`, `console-summary`, `import-files` and so
  on. `load_report_snapshot` and `parse_report_snapshot` share
  `parse-report-snapshot`, which takes a `path` or the report `text`;
  `profiles.detect` is `detect-profile`. The functions that write files
  (`write_csv`, `write_canonical`, `write_practitioner_pack`,
  `write_evidence_pack`) are reached through the commands that called them.
- Dataclass results become JSON objects with the same field names; decimals are
  strings and dates are `YYYY-MM-DD` strings. `import-files` returns the whole
  import report, its profiles and each orphan's super row included. `assess`
  adds each line's rounded `figures`, the figures the report prints. The whole
  `figures` object is null if any component cannot be rounded to cents (for
  example under an astronomical custom GIC rate), and the raw fields are kept,
  since Python's `assess()` did no rounding.
- The bundled data moves from `paydaysuper/data/` to `data/` and is compiled
  into the binary; its contents and digests are unchanged. Rebuild after editing
  it.
- The calendar generator stays in Python under `tools/`. Its tests moved to
  the repository root, as `tests/test_payday_generate_calendar.py`.
- The quick-proof renderer is the Rust `render_quick_proof` example
  (`cargo run --example render_quick_proof`), replacing
  `tools/render_quick_proof.py`.
- The workbook builder is the Rust `build_workbook` example
  (`cargo run --example build_workbook`), replacing `tools/build_workbook.py`;
  its formula tests run under `cargo test`. The shipped workbook's tests stay
  at the repository root in `tests/test_payday_workbook.py`, which reads the
  engine figures frozen in `tests/data/workbook-sample.json`. The rebuilt
  workbook records engine 1.0.0, shows its PASS, REVIEW and BLOCKED status
  colours, which the openpyxl-built workbook's conditional formats never
  displayed in Excel, and names portrait A4 in each sheet's page setup.
  Every calculated result is unchanged.
- The fuzz target is a cargo-fuzz target over the CSV readers, in `fuzz/`.

### Verification

`tests/parity.rs` replays 4,883 frozen cases, each with the files it read: up
to 60 distinct top-level engine calls and command runs from each Python 0.2.2
test (those the harness could encode as JSON or command-line input), the final
reviews' counterexamples and generated calls and runs. Results are compared byte
for byte with key order kept, and every file a run wrote is checked against
Python's. `tests/properties.rs` keeps the
fast-check properties' input domains as seeded Rust tests, `tests/evaluation.rs`
reruns the evaluation packs and `tests/workbook.rs` holds the frozen workbook
sample. Python tests that frozen inputs cannot replay run natively: unit tests
for those that called a decision phase or built a result by hand, `tests/cli.rs`
for runs that read the machine's clock or name a directory or symlink, and a
`src/rates.rs`, `src/calendar.rs` and `src/profiles.rs` tests that hold every
malformed bundled-data message to Python's. The
rest tested Python packaging, imports, the fast-check bridge and module layout,
which no longer exist, or the Python tools, whose tests moved to the repository
root.
`tests/BEHAVIOURS.md` maps each Python test to its coverage.

### Documented divergences

- Without `--as-at`, the date assumed is today's in the zone `TZ` names, or
  in the system zone when `TZ` is unset. A `TZ` that names no zone gives the
  UTC date, as Python 0.2.2 did. On Windows Python read a zone name such as
  `Australia/Sydney` in `TZ` as UTC; this reads it as that zone. Before 10:00
  in Sydney (11:00 in daylight time) the UTC date is the day before, which can
  change a verdict, so the notice names the date assumed.
- The Employment Hero profile treats Beam's Reconciled status as not yet sent
  to the fund, as does Python maintenance release 0.2.3. Python 0.2.2 counted it as sent, but Beam's status order puts
  Reconciled (employer money cleared by Beam) before Sent to fund. A Reconciled
  row now gets no remitted date and its payday reads as unfunded, with a
  warning naming the status. The profile also classifies every other status
  the vendor lists, which Python 0.2.2 refused. Sent to fund with response and
  a manual batch's Paid keep their date as a remittance date. Sent to fund with
  refund, Cancelled, Failed, Refunded, Not actioned and Payment failed do not
  establish remittance, so they get no remitted date and the same warning. Any
  other status is still refused. The
  replay applies the changed answers from `tests/data/amendments.json`, leaving
  the frozen Python record unchanged.
- The hint on a line that is late under 7 business days, but whose payment
  landed within the 20 a first contribution gets, names recommenced
  employment. Python 0.2.2 said 'If it is a new starter or a fund
  switch'. The hint now says 'If it is the first after employment starts or
  recommences (including rehiring a worker under a new arrangement), or after a
  fund switch'. SGAA s 18C(2) item 1 covers the first eligible contribution
  after an employee 'commenced (or recommenced) employment', and the ATO's
  [Payment deadlines for Payday Super](https://www.ato.gov.au/businesses-and-organisations/super-for-employers/paying-super-on-payday/payment-deadlines-for-payday-super)
  (last updated 29 September 2026, read 10 November 2026) gives the same 20
  business days where an employer has 'rehired or recommenced work with someone
  under a new arrangement'. No deadline, verdict or figure changes. Output
  that carries the hint differs (the console summary, the report and JSON
  results), and so does the digest an evidence pack records over its report.
  The replay's changed answers are in `tests/data/amendments.json`.
- Python imports, dataclasses, exception classes and package version lookup are
  removed. `--version` reports the Cargo version, 1.0.0; Python 0.2.2 reported
  `0.2.2`. The report CSV's NOTE row records the version too, in a written
  report and in the evidence pack's `report.csv`, so those files and the
  digests over them differ from 0.2.2's for the same input.
- The data files are named `data/<file>` in messages and in the evidence pack's
  rate-table manifest (`data/gic_rates.json`), rather than the installed package
  path `paydaysuper/data/<file>`. The manifest digest is unchanged.
- An exception the Python engine did not catch, which printed a traceback and
  exited 1, prints one `error:` line with the traceback's last line and exits 1.
  A trapped decimal signal prints its class alone, without the detail Python's
  traceback added after it.
- The JSON stdin commands take typed fields. An omitted field takes the
  Python function's or dataclass's default, and a field Python required must be
  given. `null` is accepted only where the Python parameter or field was
  optional, and means `None` there. A `null` anywhere else, a field of another
  JSON type, and an integer outside the signed 64-bit range are refused with the
  field's name and exit 2, where Python's dataclasses carried such a value
  through or failed later with their own error. A nullable argument Python
  required, such as `money`'s `value`, must still be given. The `calendar`,
  `quarters` and `mapping` selectors take the bundled table or the default
  mapping when absent or null, and are refused when of another type. Python's
  literal-boolean checks are kept, and `join` still reads its column flags by
  truthiness.
- A command name given as the only argument runs that JSON command, so a
  contribution file named exactly like one (for example `assess`) must be
  checked as `./assess`.
- Paths must be valid Unicode. Python accepted any bytes on Unix through
  surrogate escapes.
- Output is UTF-8 with native text-mode newlines, and lone surrogates from the
  command line are escaped, as before. Python's encoding overrides
  (`PYTHONIOENCODING`, `PYTHONUTF8=0`) are not supported; argparse colour
  (`PYTHON_COLORS`, `NO_COLOR`, `FORCE_COLOR`) and width (`COLUMNS`) controls
  are, and are differential-tested.
- On Unix, a stdout or stderr the binary cannot write (a closed pipe, a full
  disk) is reported as Python's interpreter shutdown reported it: `Exception
  ignored while flushing sys.stdout:` and the OSError on stderr, with exit 120.
  The binary writes its output once, at the end, so this is its policy for every
  write failure. On Windows the binary exits 1 without that message.
- The CSV field size limit is fixed at Python's default, 131,072 characters; a
  library caller could lower it in Python.
- The JSON boundary keeps every JSON integer exact, as Python's `int` does, and
  refuses input over 8 MiB and lone Unicode surrogate escapes. An integer of
  more than 4,300 digits is refused as Python's `json.loads` refused it. Deeply
  nested JSON in a file crashed the program, where Python raised
  `RecursionError`; later versions refuse more than 490 levels.
- Date parsing follows the `strptime` patterns and `fromisoformat` shapes of
  Python 3.15.0, and name and header normalisation use Unicode 17.0.0 tables,
  the version Python 3.15.0 ships; Python on another version used its own.
