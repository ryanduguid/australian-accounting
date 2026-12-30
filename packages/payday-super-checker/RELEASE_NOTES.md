# v1.0.3

The checker now rejects JSON nested more than 490 levels deep in a mapping
file or holiday override. Previously, deep nesting could crash the checker.

Use the GitHub release for this update. The final PyPI version is 1.0.2.

# v1.0.2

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
rows the range leaves out.

Compared with Python 0.2.3:

- Paydays that turn on 28 September, 3 November, 24 December or 31 December 2026
  are now `UNKNOWN`, where 0.2.3 could say `LATE` or `UNPAID`.
- `import` no longer takes a remittance date from Xero's Super Payment Date
  column, and exits 2 when that leaves the date blank.
- The interest table runs to 31 March 2027 (0.2.3's ends on 31 December 2026).
  Later rates come only with newer versions on crates.io and GitHub Releases.
- The Python modules are gone. The earlier entries give the other changes.

# v1.0.1

This patch replaces the unpublished 1.0.0 build. Tests now check the
2026-27 worked dates against a separate calendar. It retains the checks for
returned contributions and updates the version in exported evidence.

# v1.0.0

Standalone Rust major release. Python imports are removed; the
former API functions are JSON stdin subcommands. See [CHANGELOG.md](CHANGELOG.md)
for migration, verification and documented divergences, and
[README.md](README.md) to build it.

A contribution a fund returned can no longer stay `ON_TIME`: see `returned_by_fund`
and `--events` in [README.md](README.md). The workbook reads `returned_by_fund`
and an Events sheet as well, leaving those lines `UNKNOWN`. The Python package reads
neither, and the MCP server refuses a contribution marked `returned_by_fund`.
Optional receipt evidence columns record what stands behind a receipt without
changing any verdict.

Licensed under `AGPL-3.0-or-later` with section 7(b) attribution terms (see
`LICENSE` and `NOTICE`). Historical Python releases (`<=0.2.3`) keep their own
licences.

# v0.2.2

- The package moves from MIT to the Apache-2.0 licence, with a `NOTICE` file whose attribution anyone redistributing the package or a derivative must keep ([#373](https://github.com/ryanduguid/australian-accounting/pull/373)). The package metadata declares Apache-2.0. Releases up to v0.1.10 stay under MIT.
- Requires Python 3.14 or later; Python 3.11 to 3.13 are no longer supported, and 0.1.10 remains the last release that installs on them ([#355](https://github.com/ryanduguid/australian-accounting/pull/355)).

No check changed. The Excel workbook is rebuilt to report engine 0.2.2.

Versions 0.2.0 and 0.2.1 were tagged but never published. The 0.2.0 release run stopped at the test gate because the fast-check worker was not installed ([#419](https://github.com/ryanduguid/australian-accounting/pull/419)); the 0.2.1 run stopped at the publish gate because `main` moved while it ran. 0.2.2 is the first release with these changes.

# v0.1.10

- Requires Python 3.11 or newer; Python 3.10 is no longer supported ([#351](https://github.com/ryanduguid/australian-accounting/pull/351)).

No check changed. The Excel workbook is rebuilt to report engine 0.1.10.

# v0.1.9

- The nine public control arguments (the confirmation, stale-rate and identifier-output options) accept only literal booleans. Version 0.1.8 treated a string such as `"false"` as permission, which could suppress review warnings or include identifiers. Strings, numbers, `None` and containers now raise an error naming the argument; valid booleans, defaults and command line switches behave as before ([#328](https://github.com/ryanduguid/australian-accounting/pull/328)).
- Three report invariant checks also hold under `python -O`: missing exposure data raises the same `AssertionError` instead of producing monetary output or a different exception ([#330](https://github.com/ryanduguid/australian-accounting/pull/330)).

# v0.1.8

- `report.csv` and the evidence pack guard the caveats and notes cells against spreadsheet formulas, as they already guarded the employee id: a cell starting with `=`, `+`, `-` or `@` is written as text.
- An evidence pack no longer fails on a missing or malformed `rates.json`: the reference rates load only for ordinary console output, while GIC validation and the GIC-only evidence manifest are unchanged.
- Vendor imports read amounts through the same CSV amount parser as the canonical file, with the same cent rounding and empty-field diagnostics.
- A timestamp in the Payday Super ISO shape must carry minutes, so one file cannot parse on one Python version and fail on another, and each entry point reconfigures stderr as well as stdout so a name outside the console code page no longer ends the run.
- The business-day definition cites the ATO page *Payment deadlines for Payday Super*; the newsroom article cited before has moved.
- `paydaysuper.report.rounded_figures` is public, so the MCP server reports the same cents as the checker's own report.
- New documentation: a [receipt-amount evaluation](evaluation/receipt_amount/README.md) and a [quarterly SG working paper example](examples/quarterly_remittance_2026_27.csv) run through the checker.

# v0.1.7

Version 0.1.7 corrects receipt-amount handling and incomplete workbook estimates.
The changes below are not present in 0.1.6.

- The Excel Summary displays `Not assessed` for total notional earnings and both charge estimates when any line extends past the GIC table. It no longer sums withheld row estimates as zero or presents the assessed subset as a complete total. The final shortfall total remains available.
- **Breaking for hand-built files.** A `fund_received_date` on a row with neither `matched_amount` nor `remitted_amount` no longer reads as a receipt of the whole `sg_amount`. The date evidences timing only, so where it could be on time the row is left `UNKNOWN` between `ON_TIME` and the partial-receipt outcome (`UNPAID`, `NOT_YET_DUE` or `LATE`), the run exits 2, and the caveat names the amount the row needs. A late receipt with no amount stays `LATE`, but the s 18D reduction of the final shortfall is not applied and the notional earnings run to the as-at date as a maximum. Files written by `import` already carry `matched_amount` and are unaffected.
- Migration: add `remitted_amount` and `matched_amount` columns and fill `matched_amount` with the amount the fund received for each row that has a `fund_received_date`; a full receipt states the whole `sg_amount`. The shipped examples and evaluation fixtures now do so. Older report CSVs, exit codes, column names and the canonical column order are unchanged.
- The Excel workbook now withholds notional earnings and charge estimates beyond the shipped [GIC table](https://github.com/ryanduguid/australian-accounting/blob/payday-super-checker/v0.1.7/packages/payday-super-checker/paydaysuper/data/gic_rates.json), whilst retaining verdicts, days late and shortfalls. The formula changes are in [the workbook source](https://github.com/ryanduguid/australian-accounting/blob/payday-super-checker/v0.1.7/packages/payday-super-checker/tools/build_workbook.py); the workbook has no stale-rate opt-in.
- The Excel workbook applies the same rule (branch codes `U1` to `U3`, lateness basis "as-at date (fund receipt amount not evidenced)") and was rebuilt through desktop Excel.

# v0.1.6

- Withhold the notional earnings, administrative uplift and SG-charge exposure for a row whose period runs past the last quarter in `gic_rates.json`, and say so in a caveat naming the day, the last quarter on record and the file to update. The verdict, days late and shortfall are still reported. `--allow-stale-gic` restores the estimate at the last known rate, and the report then says it did.
- Name the financial year a `rates.json` lookup is missing or unreadable for, so a stale rates file is told apart from a run that never needed the year.
- Carry a caveat on a row that has a fund-receipt date but no matched or remitted amount, naming the whole-liability reading the checker applies to it.

# v0.1.5

- Carry the join's structural matching warnings into the canonical CSV's new `join_caveats` column, so they travel through the checker into the report's caveats column and the evidence pack instead of being console-only.
- Keep genuine ambiguous joins refused: identical competing paydays still stop the import with no file written.
- The canonical format gains one optional trailing column; files from earlier releases parse unchanged.

# v0.1.4

- Keep payments awaiting clearance pending, with a warning and no remitted or received date.
- Match duplicate payroll rows only when the payment covers all competing unmet balances.
- Retain refusal for insufficient payments and align evidence-pack documentation.
