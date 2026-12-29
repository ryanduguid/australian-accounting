# v1.0.4

The console report, notes and errors now display terminal control characters
in account names and column headings as escapes. The JSON output and mapping
CSV are unchanged.

The program rejects a dataset or `canonical-digest` input with JSON nested
more than 490 levels deep. Previously, deep nesting could crash the program.

Use the GitHub release for this update. The final PyPI version is 1.0.3.

# v1.0.3

This is the final PyPI release. `pip install ato-benchmark-compare==1.0.3` installs
the Rust program's `ato-benchmark-compare` command, from wheels that hold this
release's executables for Windows, macOS and Linux on x86-64 and ARM64. Keep the
`==1.0.3`: on any other platform, a plain `pip install ato-benchmark-compare` can
install an old Python version without a warning.

Python 0.2.2 and earlier stay on PyPI for exact pins. New versions go to crates.io
and GitHub Releases only.

No calculation, check or option changes since 1.0.2. The Python modules are gone.

A mapping row that matches no account in the export, or whose account has no
readable amount, leaves its whole bucket out. The ratios that need it are
`not_supplied`, where Python 0.2.2 worked them from the remaining rows, and
`compare` can exit 0 where 0.2.2 exited 2. See the earlier entries for the other
changes from 0.2.2.

# v1.0.2

The Linux tests now check the operating system error on both glibc and musl.
This patch replaces the unpublished 1.0.1 build. Benchmark tables, ratios
and CLI behaviour are unchanged.

# v1.0.1

This patch replaces the unpublished 1.0.0 build. It refreshes the locked
libraries and keeps the benchmark tables and comparison rules unchanged.

# v1.0.0

Standalone Rust major release. Python imports are removed; the
former API functions are JSON stdin subcommands. See [CHANGELOG.md](CHANGELOG.md)
for migration, verification and documented divergences, and
[README.md](README.md) to build it.

Licensed under `AGPL-3.0-or-later` with section 7(b) attribution terms (see
`LICENSE` and `NOTICE`). Historical Python releases (`<=0.2.2`) keep their own
licences.

# v0.2.2

- The package moves from MIT to the Apache-2.0 licence, with a `NOTICE` file whose attribution anyone redistributing the package or a derivative must keep ([#373](https://github.com/ryanduguid/australian-accounting/pull/373)). The package metadata declares Apache-2.0. Releases up to v0.1.12 stay under MIT.
- Requires Python 3.14 or later; Python 3.11 to 3.13 are no longer supported, and 0.1.12 remains the last release that installs on them ([#355](https://github.com/ryanduguid/australian-accounting/pull/355)).
- The build backend moves from hatchling 1.32.4 to setuptools 84.0.0 ([#410](https://github.com/ryanduguid/australian-accounting/pull/410)).

No comparison changed. The Excel workbook is rebuilt to report engine 0.2.2.

Versions 0.2.0 and 0.2.1 were tagged but never published. The 0.2.0 release run stopped at the test gate because the fast-check worker was not installed ([#419](https://github.com/ryanduguid/australian-accounting/pull/419)); the 0.2.1 run stopped at the publish gate because `main` moved while it ran. 0.2.2 is the first release with these changes.

# v0.1.12

- Requires Python 3.11 or newer; Python 3.10 is no longer supported ([#351](https://github.com/ryanduguid/australian-accounting/pull/351)).
- The build backend moves from hatchling 1.32.3 to 1.32.4 ([#337](https://github.com/ryanduguid/australian-accounting/pull/337)).

No comparison changed. The Excel workbook is rebuilt to report engine 0.1.12.

# v0.1.11

- Labour, rent and motor vehicle expenses, and cost of sales where it is not the key range, are now compared against the ranges the ATO publishes on each industry's page (99 of 100 industries for 2023-24, read on 29 September 2026). They are compared like any range but never decide the exit code.
- Each ratio row carries `benchmark_source` (`ato_dataset` or `ato_industry_page`), the JSON payload gains `industry_page_source`, and notes carry the ATO's guide-only caution and say when a page printed a single figure (LIMITATIONS ABC-2).
- `show` lists the page ranges, marked as a guide, with the page address.
- The industry page file binds to the dataset it was checked against; the loader refuses a file for another year, workbook or dataset file, one that replaces a workbook range, or one that does not account for every industry.
- The Excel workbook reads the same merged ranges and adds a Range source column.

# v0.1.10

- Breaking for files 0.1.9 read: a report-style P&L with amounts in more than one column is refused when a column left of the fullest one also holds amounts. One blank, dash, `n/a` or spreadsheet error in a comparative export's current period made last year's column the fuller one, and `map` and `compare` reported last year's turnover and ratios with exit 0. The error names both columns and the `--amount-column` fix. A headed column left of the amounts that holds only blanks or placeholders is refused the same way.
- A code, note, reference, invoice or account-number column is never read as the amounts. Level with the dated column, such a column won the leftmost tie and was read in its place.
- `map` and `compare` print the column they read, with its heading; `compare` prints it to stderr, so `--json -` still writes only JSON.
- `compare` reports rows whose amount does not parse on stderr instead of leaving them out of every total without a word.

# v0.1.9

- Refuse a neutral CSV whose header names `account`, `amount` or `section` more than once, instead of reading the first such column silently.
- Breaking for a direct library caller: `compare()` now withholds the verdict on a ratio built from a bucket the supplied totals did not hold. `compute()` records those buckets on `Figures.supplied_fields`, `compare()` reads that record when no `supplied_fields` argument is passed, and the affected verdicts carry status `not_supplied` instead of `within`, `below` or `above`, so `outside_key_range` is false on a withheld key ratio.
- `route()` returns its totals as `mapping.RoutedTotals`, a dict that carries the buckets a reviewed account reached, so routing a file and comparing it no longer treats the routing zero-fill as evidence. The compare command now passes its own evidenced set into `compare()` as well, which leaves its text, JSON and exit code unchanged.
- Migration: pass `Decimal("0")` for a bucket the operator established as nil, or pass `supplied_fields` to `compare()` to state the set yourself. The command line and the MCP adapter build totals across every bucket and are unchanged, as is any call that passes the argument explicitly.
- LIMITATIONS ABC-1 narrows accordingly: `to_dict()` still prints the computed figure beside the withheld status, and `Comparison.key_ratio` still carries the ATO's nil-triggered fallback that the evidenced serialisers revert.

# v0.1.8

- Withhold, do not nil: the compare command now gates its text output, `--json` payload and exit code on which buckets the mapping actually supplied, using the same presence rules as the exported library API, so a bucket no account was mapped to reads `not supplied`/`not_supplied` instead of a computed zero.
- Revert the key ratio to the ATO's published one where cost of sales was not supplied, so the total-expenses fallback no longer rests on a figure nobody established, and do not exit "outside the key range" on a withheld ratio.
- Add `--confirm-other-income-nil` for the operator step behind the turnover-basis gate.
- `route()` records which buckets received at least one reviewed account (`supplied_buckets`); a suggested-only mapping routes its amount but does not evidence its bucket, and `to_dict()` remains the raw serialiser without presence. The text output filters notes, checks and published ranges by the same presence rules as the JSON payload. The mapping reader now refuses a source value other than the canonical `reviewed` and `suggested` (case-insensitive), so a typo cannot evidence a bucket.

# v0.1.7

- Require non-empty band identities and actual boolean flags in datasets.
- Remove negative zero from numeric display helpers.
- Correct optional-W1 behaviour and remove invented provenance dates from examples.
