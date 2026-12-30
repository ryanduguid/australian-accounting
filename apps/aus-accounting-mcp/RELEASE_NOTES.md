# Unreleased

## Changed

- Links `australian-tax-calculators` 2.3.8, `payday-super-checker` 1.0.3 and
  `ato-benchmark-compare` 1.0.4 ahead of the next server release.

# v1.0.2

Use `as_at` with `search_tax_legislation` and `read_tax_legislation_section`
to retrieve an earlier compilation in your local corpus. The server now
selects the edition covering the date, even when the same section has the
same row ID in several editions. If no edition covers the date, the server
withholds the text. Overlapping windows and mismatched title IDs are errors.

This patch also refreshes cached searches when a file changes without
changing its size or modification time. It covers the legislation corpus,
ATO rulings and the local Markdown library.

Install the GitHub release or the `aus-accounting-mcp-1.0.2.mcpb` bundle.
The server uses the local files you supply. Check the authorised text
before relying on a passage. The final PyPI release remains 1.0.0.

The linked engines remain `australian-tax-calculators` 2.3.7, `gst-review` 1.3.0,
`payday-super-checker` 1.0.2, `ato-benchmark-compare` 1.0.3, `div7a-loan-review` 1.0.2
and `lodgment-calendar` 1.0.3.

# v1.0.1

This patch, dated 25 December 2026, fixes audit-log handling and long section-list
crashes, links `australian-tax-calculators` 2.3.7 (refusing unknown worksheet fields on
all 181 worksheets) and `gst-review` 1.3.0, adds whole-activity-statement checks to
`reconcile_bas`, shortens server instructions and default freshness replies, and bounds
JSON nesting depth in the linked engine readers.

1.0.0 remains the final release on PyPI. Install 1.0.1 from the Claude Desktop bundle
(`aus-accounting-mcp-1.0.1.mcpb`) or the GitHub Releases installer for
`aus-accounting-mcp/v1.0.1`.

## Fixed

- **Audit log failures are no longer dropped silently (#1247).** Starting with
  `--audit-log` against a path that cannot be written now exits 2 at startup instead of
  running without a log. A later write failure writes 1 warning to stderr per run of
  failures without losing the tool's reply (even if stderr is closed). Each record is
  written whole so concurrent calls do not interleave lines, and unrecognised
  client-supplied tool names are logged as `unknown`.
- **Long section lists no longer crash `find_citing_provisions` (#1247).** The pattern
  matcher in `payday-super-checker` now tracks list state iteratively instead of
  recursing per item, handling lists of 20,000 sections without overflowing the stack.
- **Unknown input fields refused on all 181 worksheets (`australian-tax-calculators`
  2.3.7, #1249).** Previously 14 worksheets ignored unknown fields, so a misspelt
  optional input (such as `july_2026_transitional_contribution` missing its final `s`)
  was dropped silently and returned the wrong answer. All 181 now return
  `input.field_unknown` (including for extra fields such as `kind`): `gst`,
  `resident-tax`, `capital-gains`, `main-residence`, `borrowing-expenses`, `fbt`,
  `fbt-car-statutory`, `fbt-car-operating-cost`, `quarterly-sg`,
  `low-income-tax-offset`, `division-293`, `study-loan-repayment`, `contribution-caps`
  and `pension-minimum`.
- **Dates near 1900 and 2100 (`australian-tax-calculators` 2.3.7, #1244).** Replaces 5
  text round-trip 1 July calculations with `dates::july` across `tofa-accruals`,
  `borrowing-expenses` (and `prepayments`), GST changes in creditable purpose,
  `contract-register` and CGT cost base events.
- **Nil final adjustment display (`australian-tax-calculators` 2.3.7, #1253).**
  `chattel-mortgage-schedule` prints `0.00` instead of `-0.00`.
- **Deeply nested JSON refused instead of overflowing the stack (#1258).** The linked
  workspace copies of `payday-super-checker`, `div7a-loan-review` and
  `ato-benchmark-compare` (`pyjson.rs`) now refuse JSON nested more than 490 levels deep
  with a line and column error.

## Added

- **`reconcile_bas` whole-activity-statement checks (#1248, #1250, `gst-review` 1.3.0).**
  Optional `payg_withholding` (W1 to W5 and 4 against payroll totals),
  `activity_summary` (8A, 8B and 9 against the labels they add), `year_to_date` (lodged
  periods and a draft against year-to-date ledger totals) and `graded_checks` (`PASS`,
  `WARN`, `FAIL` or `INFORM` with blank preparer and reviewer fields). README updated to
  document the new inputs.
- **`get_data_freshness` accepts `dataset` (#1257)**, such as `tax_worksheet:gst`, to
  report 1 dataset in full.
- **July 2026 transitional super relief warning (`australian-tax-calculators` 2.3.7,
  #1251).** `contribution-caps` for 2026-27 warns when concessional contributions (plus
  any proposed contribution) exceed `$32,500` and `july_2026_transitional_contributions`
  is omitted; giving `0` confirms there is none and suppresses the warning.

## Changed

- **Server instructions shortened from 10,669 to 3,374 characters (#1257)**, placing the
  safety rules in the first 512 characters so hosts that truncate at 4,096 characters no
  longer drop them.
- **Default `get_data_freshness` reply shortened from about 440,000 to about 54,000
  characters (#1257)** by summarising the 181 worksheets under `worksheets` instead of
  listing every row. Callers that need a worksheet row ask for it via `dataset`.
- **Reference lists all 33 tools (#1256)**, adding the 5 missing rows and clarifying
  which `reconcile_bas` labels are accepted and refused (T1, T7, F1 and G7 are refused),
  with a test enforcing coverage of every tool in both the README and the reference.
- **Linked engine versions:** `australian-tax-calculators` 2.3.7, `gst-review` 1.3.0,
  `payday-super-checker` 1.0.2, `ato-benchmark-compare` 1.0.3, `div7a-loan-review` 1.0.2
  and `lodgment-calendar` 1.0.3.

# v1.0.0

The server is now 1 native executable for Windows, macOS and Linux, on x86-64 and ARM64.
It holds the 181 tax and super worksheets on every platform and needs no Python
packages. Figures, verdicts, dates and refusals match 0.17.2 run with the same
calculators, apart from the changes below.

## If your configuration names a version

A pinned `uvx` command keeps running the version it names. To move to this release, change
your client's command to:

```sh
uvx aus-accounting-mcp@1.0.0
```

- Remove `--with australian-tax-calculators`, if you added it. The command also works with
  it, but the option does nothing.
- Remove `AUS_TAX_CALCULATORS_BIN` and `AUS_TAX_CALCULATORS_SHA256`. The server does not
  read them.
- `import aus_accounting_mcp` and the `aus-accounting-mcp-demo` command are not in this
  release. Pin `aus-accounting-mcp==0.17.2` if you need either.

This is the last release on PyPI. Later releases are on GitHub. The
[README](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/README.md#install)
gives 3 ways to install: `uvx`, the Claude Desktop bundle, and an installer that verifies
the release and needs neither uv nor Python.

## Added

- `get_bas_preparation_checklist` prepares one monthly or quarterly 2026-27
  BAS for a GST-registered business. It accepts the calendar engine's
  `bas-checklist` request. The response carries preparation steps, labels,
  records, due dates, citations and the date the checklist sources were read.
  Missing date facts can produce `UNKNOWN`. The caller supplies the basis,
  reporting method and obligations. This tool does not determine amounts,
  lodge a statement or make a payment. Read `sources_read` and each item's
  citation for checklist source dates.

- `calculate_business_days` adds or counts Australian business days over the
  half-open interval `(start_date, end_date]` (`start_date` excluded, `end_date`
  included) using `payday-super-checker`'s verified public-holiday calendar.
  `all_australia_payday_super` applies the SGAA 1992 s 6(1) national definition
  (excluding weekends and any state-wide or territory-wide public holiday);
  `single_jurisdiction` filters to state-wide or territory-wide holidays for one
  jurisdiction (`ACT`, `NSW`, `NT`, `QLD`, `SA`, `TAS`, `VIC`, `WA`; regional
  show days excluded). Dates outside the verified holiday coverage window and
  unresolved s 6(1) holidays are refused rather than approximated.

- `calculate_part_ivc_objection_deadline` calculates the ordinary statutory
  Part IVC objection deadline for an original or amended income tax assessment
  under TAA 1953 s 14ZW(1)(aa), (1B) and (1BA) with TAA 1953 Schedule 1
  s 388-52 (ITAA 1997 s 995-1) and Acts Interpretation Act 1901 ss 2G and
  36(2) nationwide weekend and state/territory public-holiday rollover within
  verified calendar coverage, delegating date arithmetic to
  `australian-tax-calculators`'s `objection-deadline` engine.
  `review_period_years` (and `amended_before` for amended assessments under
  s 14ZW(1C)) must be supplied explicitly, unsupported decision types (GST,
  FBT, private rulings, other Part IVC decisions) are refused explicitly,
  `notice_given_date` is never derived from an issue date, definitive
  `OUT_OF_TIME` requires settled nationwide holiday coverage and explicit
  `confirm_no_local_holiday_or_office_closure: true` (AIA 1901 s 36(3)), and
  TAA 1953 s 14ZW(2) extension-of-time requests are distinguished from the
  ordinary deadline.

- `score_pcg_2021_4_risk` scores an individual professional practitioner's
  (IPP's) profit allocation risk zone under ATO PCG 2021/4 (2022-23 to
  2026-27), delegating Table 1 band scoring, Table 2 2-factor vs 3-factor
  thresholds and paragraph 81 full-return handling to
  `australian-tax-calculators`'s `pcg-2021-4` engine. `scope_confirmed`
  (confirming all 4 non-gateway PCG 2021/4 paragraph 28 conditions, which with
  Gateways 1 and 2 form the 6 paragraph 28 criteria: the IPP provides
  professional services to clients of the firm or is actively involved in
  managing the firm; the IPP is an equity holder in the firm, directly or
  through an associated entity, with a legal or beneficial interest and
  entitlement to share in firm profits; the firm's structure is legally
  effective; and the income is not subject to the personal services income
  (PSI) rules under ITAA 1997 Part 2-42, Divisions 85-86) and Gateways 1
  (paragraphs 39-46) and 2 (paragraphs 47-59) must be supplied explicitly as
  booleans (failing any returns
  `OUTSIDE_FRAMEWORK` with no risk zone), paragraph 81 allows omitting Factor
  2 when 100% of profit entitlement is returned to the IPP, omitting Factor 3
  evaluates strictly on the 2-factor scale (never scoring Factor 3 as 0), and
  every response states that Green zone is not a safe harbour.
- Resources: `aus-accounting://rates` and `aus-accounting://worksheets` list the bundled
  rate records and worksheet kinds. `aus-accounting://rates/{id}` returns 1 record and
  `aus-accounting://worksheets/{kind}/schema` the JSON Schema of 1 kind's facts.
- 2 prompts prepare a BAS workpaper and a Division 7A repayment schedule for approval.
- `aus-accounting-mcp --audit-log PATH` appends the time, tool name and outcome of each
  call to a file. It records no arguments or results.

## Changed

- The Claude Desktop bundle holds the executable for x86-64 Windows, x86-64 Linux and macOS
  on Intel or Apple silicon. It no longer needs uv or Python, or downloads anything at its
  first start.
- The MCP Registry entry points at the bundle in place of the PyPI package.
- The 5 search and definition tools refuse a query that looks like it holds a TFN. The
  screen uses a check-digit pattern with no published source, so it can miss a TFN or refuse
  another number.
- `get_lodgment_due_dates` and `get_data_freshness` give 23 December 2026 as the date the
  lodgment program's sources were read. It was 31 October 2026. The due dates are unchanged.
- `counts` in a `review_gst_coding` result gains `supplier_abn_invalid`. It is always 0, as
  the tool takes no supplier ABN.
- An evidence pack with no estimated row says that the superannuation guarantee charge range
  is not assessed or not shown. 0.17.2 showed $0.00 to $0.00.
- Where the law leaves a Payday Super due date open, the verdict stays `UNKNOWN` and
  `possible_dues` holds the same dates. The caveats no longer repeat the earliest date as
  the safe one.
- The tool list no longer repeats each schema's generated title. With the 4 new tools it
  is 216,389 bytes, about 26 KB smaller than with the titles.
- Links `australian-tax-calculators` 2.3.6, `payday-super-checker` 1.0.2,
  `ato-benchmark-compare` 1.0.3, `div7a-loan-review` 1.0.2, `gst-review` 1.2.1 and
  `lodgment-calendar` 1.0.3. Each result names its engine's version. If your 0.17.2 ran
  an earlier calculators release, some worksheet amounts can change; the calculators'
  [2.3.4](https://github.com/ryanduguid/australian-accounting/releases/tag/australian-tax-calculators/v2.3.4)
  and [2.3.6](https://github.com/ryanduguid/australian-accounting/releases/tag/australian-tax-calculators/v2.3.6)
  notes list them.

# v0.17.2

This release follows 0.17.0. Version 0.17.1 was not published.

## Fixed

- `calc_payday_super_deadline`, `review_payday_super_contributions` and
  `build_payday_super_evidence_pack` no longer give a firm `LATE` or `UNPAID`, a due date
  or a charge where the due date turns on 28 September, 3 November, 24 December or
  31 December 2026. SGAA 1992 s 6(1) does not settle whether those days are business days.
  `due` is null and the row adds `status`, `possible_dues`, `due_date_note` and
  `unresolved_days`. This covers paydays from 16 to 27 September, 23 October to 2 November
  and 15 to 30 December 2026. For a first contribution to a fund it covers paydays from
  28 August, 6 October and 26 November.
- Installing the server with 64-bit Python on x86-64 Windows or Linux now installs
  `australian-tax-calculators` as a dependency, so the 181 tax and super worksheets run
  from `uvx`, `uv tool install` and virtual environments with no second program to install.
  On macOS and ARM the server still starts and the worksheets name the missing executable.
  32-bit Python on x86-64 Windows cannot install it, because PyPI holds no 32-bit wheel.
- The server runs the calculators pip or uv installed with it before any on `PATH`, so a
  scripts folder that is not on `PATH` no longer matters.
- Uses calculators 2.3.2 and accepts later 2.3 patches. An executable that pip or uv installed
  is checked against the SHA-256 in its wheel's `RECORD`, so a calculators patch release no
  longer stops every worksheet. Any other executable still needs a listed or named digest.
- `get_data_freshness` reports the version of the calculators executable it read.

## Unchanged

- Retains `payday-super-checker` 0.2.3, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `gst-review` 0.1.0 and `lodgment-calendar` 0.2.0.

# v0.17.0

## Changed

- Pairs all 181 tax and super worksheets with `australian-tax-calculators`
  2.3.0, which extends `personal-tax-estimate` offset composition
  (`beneficiary-tax-offset`, `invalid-carer-tax-offset` and `zone-tax-offset`
  in ITAA 1997 s 63-10(1) order) and updates 23 ATO worksheet citations.
  Install 2.3.0 separately when using `uvx`; the server recognises the
  verified x86_64 Linux and Windows executables without a manual digest.
  Keep calculators 2.2.0 with server 0.16.0.
- Retains `payday-super-checker` 0.2.3, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `gst-review` 0.1.0 and `lodgment-calendar` 0.2.0.

# v0.16.0

## Changed

- Pairs all 181 tax and super worksheets with `australian-tax-calculators`
  2.2.0, which adds `cpi-indexation` and `lease-remeasurement`. Install that
  version separately when using `uvx`. The server recognises the verified
  x86_64 Linux and Windows executables without a manual digest. Keep
  calculators 2.1.3 with server 0.15.1.
- `get_reviewed_rate` gains 8 records, for 83 in all: the CGT improvement
  threshold for 2025-26 and 2026-27, the Commonwealth penalty unit for 2026-27,
  the FBT record-keeping exemption threshold for the 2027 FBT year, the study
  and training loan indexation rate for 2025-26, both 2026-27 luxury car tax
  thresholds and the 2026-27 PAYG instalments GDP adjustment factor.
- Retains `payday-super-checker` 0.2.3, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `gst-review` 0.1.0 and `lodgment-calendar` 0.2.0.

# v0.15.1

## Changed

- Pairs all 179 tax and super worksheets with `australian-tax-calculators`
  2.1.3. Install that version separately when using `uvx`. The server now
  recognises the verified x86_64 Linux and Windows executables without a
  manual digest. Source builds still need an operator-supplied SHA-256.
- Updates the ATO link for a Single Touch Payroll cessation. Keep calculators
  2.1.1 with server 0.15.0 and 2.0.0 with server 0.14.2.
- Retains `payday-super-checker` 0.2.3, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `gst-review` 0.1.0 and `lodgment-calendar` 0.2.0.

# v0.15.0

## Changed

- Pairs all 179 tax and super worksheets with `australian-tax-calculators`
  2.1.1. Install that executable alongside the server when using `uvx`.
  Keep calculators 2.0.0 with server 0.14.2.
- Retains `payday-super-checker` 0.2.3, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `gst-review` 0.1.0 and `lodgment-calendar` 0.2.0.
- Includes the January to March 2027 general interest charge and shortfall
  interest charge rates through that engine. The hire purchase and chattel
  mortgage schedules also accept optional `deposit_date`, `trade_in_date`
  and `tax_invoices` inputs.
- Lists the hosted connector alongside the local package in the MCP Registry
  metadata. The connector offers 8 tools. Local folders stay on your machine.

# v0.14.2

**Correction (26 December 2026):** The published Python wheels for `0.14.2` through
`0.17.2` did not include `--audit-log`, raw-TFN and BSB leak guards or prompt safety
tags. Those controls shipped in the native Rust server from `1.0.0` (with startup
`--audit-log` failure handling fixed in `1.0.1`). Do not rely on any `0.x` Python wheel
for audit logging or query leak blocking.

## Changed

- Retains `payday-super-checker` 0.2.3, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `gst-review` 0.1.0, `lodgment-calendar` 0.2.0 and
  `australian-tax-calculators` 2.0.0 unchanged, with the same 179 worksheet kinds.
- Aligns citation, compatibility, MCP Bundle and MCP Registry metadata with 0.14.2.

# v0.14.1

## Changed

- Records the expected signer for `australian-tax-calculators` 2.0.0 in the tax
  adapter so published executable verification stays pinned whilst the release
  workflow updates to `release-policy` `v0.10.0`.
- Regenerates `docs/quick-proof.webp` in the platinum palette.
- Retains `payday-super-checker` 0.2.3, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `gst-review` 0.1.0, `lodgment-calendar` 0.2.0 and
  `australian-tax-calculators` 2.0.0 unchanged, with the same 179 worksheet kinds.
- Aligns citation, compatibility, MCP Bundle and MCP Registry metadata with 0.14.1.

# v0.14.0

## Changed

- The Python MCP and the Claude Desktop bundle use Australian Tax Calculators
  2.0.0 and serve its 179 worksheet kinds. If you installed the calculator
  separately, install 2.0.0 before running the new MCP. The server verifies
  the exact version and executable digest.
- The franking worksheet returns the actual balance and deferred R&D debit
  to carry into the next year. It accepts a dated
  `prior_year_refund_fdt` when the operator has established additional
  deficit tax on a late refund. See the [calculator release notes](https://github.com/ryanduguid/australian-accounting/releases/tag/australian-tax-calculators/v2.0.0)
  for the required input changes in existing worksheets.
- The server also pins `payday-super-checker` 0.2.3, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `gst-review` 0.1.0 and `lodgment-calendar` 0.2.0.
- `search_ato_rulings` and `read_ato_ruling` no longer return `corpus.non_endorsement`.
  The ATO copyright notice each rulings run carries is still returned in
  `corpus.reuse_notices`, and its condition still governs reuse.

# v0.13.0

## Added

- `find_citing_provisions` lists the provisions in the configured corpus whose text
  cites one section by number, within its own title or by the title's full name.
  An empty list is not proof that nothing cites the section.
- `itr_label` looks up the paper question and label or the myTax heading for domestic
  employee union fees in 2025-26, leaving an unmapped item or year open
  ([#830](https://github.com/ryanduguid/australian-accounting/pull/830)).

## Changed

- `calculate_tax_worksheet` runs the `australian-tax-calculators` 1.4.0 executable
  (released on 25 November 2026) and serves the 148 worksheet kinds in its catalogue,
  where 0.12.0 served 102. The additions span
  [1.3.0](https://github.com/ryanduguid/australian-accounting/releases/tag/australian-tax-calculators/v1.3.0)
  (140 kinds) and
  [1.4.0](https://github.com/ryanduguid/australian-accounting/releases/tag/australian-tax-calculators/v1.4.0)
  (148 kinds, including simplified food-retailer GST methods, GST error correction and
  credit time limits, AML/CTF Tranche 2 due diligence, the residential vacancy fee,
  portable LSL levies, non-resident PAYG withholding and AASB 15 deferred revenue). The
  server accepts only the verified x86_64 Linux or Windows executable from 1.4.0, or a
  source build whose SHA-256 is given in `AUS_TAX_CALCULATORS_SHA256`, so install 1.4.0
  in place of 1.2.0
  ([#895](https://github.com/ryanduguid/australian-accounting/pull/895),
  [#902](https://github.com/ryanduguid/australian-accounting/pull/902)).
- `define_tax_term` says whether the term itself was found: `defined` is false when
  no entry for it was, with `nearest_terms`, the longer defined expressions holding
  every word of it, and `defined_note`, which says false is not a finding that the
  expression is undefined.
- The Claude Desktop bundle carries the 1.4.0 calculator executable for x86-64 Linux
  and Windows.
- The published engine pins are unchanged: `payday-super-checker` 0.2.3,
  `ato-benchmark-compare` 0.2.2, `div7a-loan-review` 0.3.2, `gst-review` 0.1.0 and
  `lodgment-calendar` 0.2.0.

# v0.12.0

## Changed

- `calculate_tax_worksheet` runs the `australian-tax-calculators` 1.2.0 executable
  and serves the 102 worksheet kinds in its catalogue, where 0.11.0 served 66. The
  new kinds include work expenses, rental property, the private health insurance
  rebate, super lump sums, the R&D tax offset, capital works, non-commercial losses
  and the PSI test; the
  [1.2.0 release notes](https://github.com/ryanduguid/australian-accounting/releases/tag/australian-tax-calculators/v1.2.0)
  list them all. The server accepts only the x86_64 Linux or Windows executable from
  that release, or a source build whose SHA-256 is given in `AUS_TAX_CALCULATORS_SHA256`,
  so install 1.2.0 in place of 1.1.0
  ([#820](https://github.com/ryanduguid/australian-accounting/pull/820),
  [#826](https://github.com/ryanduguid/australian-accounting/pull/826)).
- The server is licensed under AGPL-3.0-or-later with section 7(b) attribution terms
  in NOTICE, and `aus-accounting-mcp --help` names them. Earlier versions keep the
  licences they were released with
  ([#779](https://github.com/ryanduguid/australian-accounting/pull/779)).
- The Claude Desktop bundle carries the 1.2.0 calculator executable for x86-64 Linux
  and Windows.
- The published engine pins are unchanged: `payday-super-checker` 0.2.3,
  `ato-benchmark-compare` 0.2.2, `div7a-loan-review` 0.3.2, `gst-review` 0.1.0 and
  `lodgment-calendar` 0.2.0.

# v0.11.0

## Changed

- The MCP server pins `lodgment-calendar` 0.2.0. Its Python 3.15 lock uses
  a published `pydantic-core` wheel.
- The other published engine pins remain `payday-super-checker` 0.2.3,
  `ato-benchmark-compare` 0.2.2, `div7a-loan-review` 0.3.2 and `gst-review` 0.1.0.
- `calculate_tax_worksheet` serves every worksheet in the calculators executable's
  catalogue, 66 kinds in 1.1.0 where 0.10.0 served 14, and the scope resource lists
  each with the engine's own scope, periods, required and optional inputs. A worksheet
  the executable adds is served without a change here. The tool refuses a kind or an
  input the catalogue does not list, and a number in exponent or other non-plain
  notation in any fact; the executable validates and refuses everything else. The
  narrowed scopes for 6 kinds are gone, so for example the 2026-27 Medicare levy and
  quarterly PAYG pays now calculate. `facts` publishes only `kind` and
  `scope_confirmed` in its schema; the catalogue states each kind's inputs.
- The tax worksheets run the `australian-tax-calculators` executable only if its SHA-256
  is that of the x86_64 Linux or Windows executable in the 1.1.0 release, or the one
  given in `AUS_TAX_CALCULATORS_SHA256` for a build from source. It is checked before
  the executable runs, so another program on `PATH` that prints the same version is
  refused, as is a FIFO, device or file over 256 MiB. The version check and
  worksheet command run the same verified private copy. The server account's
  temporary folder must allow it to run executables.
- With no legislation corpus configured, the corpus tools' refusal names PaulGoodman's
  `corpus-2026-11-18` snapshot, which adds each Act's compilations in force on 1 July
  2020 to 2026, in place of `corpus-2026-11-11`.

- The Claude Desktop bundle carries the attested calculator executable for
  x86-64 Linux and Windows. On other platforms, install a matching source
  build. The bundle installs the pinned server from PyPI.
- The native Division 7A adapter applies the same remaining-term boundaries
  as the Python server.

# v0.10.0

## Changed

- The tax worksheets run the `australian-tax-calculators` 1.0.0 executable, published
  as [australian-tax-calculators/v1.0.0](https://github.com/ryanduguid/australian-accounting/releases/tag/australian-tax-calculators/v1.0.0)
  on GitHub Releases, instead of importing the Python `australian-tax-calculators`
  0.2.0, which is no longer a dependency. Install it separately: put it on `PATH`, or
  give its absolute path in `AUS_TAX_CALCULATORS_BIN`. The server accepts only an
  executable whose `--version` prints exactly `australian-tax-calculators 1.0.0`, and
  never one from the working directory. Without it, `calculate_tax_worksheet`, the
  worksheet catalogue and the freshness entry say how to install it, and every other
  tool works as before
  ([#711](https://github.com/ryanduguid/australian-accounting/pull/711),
  [#712](https://github.com/ryanduguid/australian-accounting/pull/712)).
- Some results change. `contribution_caps` reports as `carry_forward_applied` only the
  unused concessional cap that covers contributions over the year's cap, as ITAA 1997
  s 291-20(4) applies it: with a $30,000 cap, $15,000 unused and $40,000 contributed,
  it is $10,000, where 0.9.0 said $15,000. Sources, checked dates and evidence change
  for 7 worksheet kinds, as the calculators' changelog records. The worksheet tool's
  name, inputs, scope statements and refusals are unchanged; inputs the 1.0.0
  executable accepts but this server's schema does not are still refused.

## Fixed

- `search_ato_rulings` serves Law Companion Rulings and GST determinations. Before, it
  refused a rulings run holding either, although the corpus builder's rulings stage
  writes both. A GST determination is accepted under the label earlier runs wrote,
  `GST determination`, and under the Legal Database's name the stage writes next,
  `Goods and Services Tax Determination`. A `family` filter naming either label finds
  both.

## Added

- `validate_bsb_format` tests a BSB against AusPayNet's published 6 digit format,
  XXX-XXX. It holds no BSB directory, so a valid format proves no institution, branch
  or account.
- `validate_account_number_format` tests a bank account number against the account
  number field in AusPayNet's BECS Procedures: up to 9 letters, digits, hyphens or
  spaces, hyphens removed from a longer number, and not all zeros or blanks. A valid
  format proves no account, payee or BSB match.

## Unchanged

- Retains `payday-super-checker` 0.2.3, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `gst-review` 0.1.0 and `lodgment-calendar` 0.1.0.

## Known issues

- The MCP Bundle for Claude Desktop, `aus-accounting-mcp-bundle/v0.10.0`, installs this
  release from PyPI but not the calculators executable: its tax worksheets refuse
  unless the executable is in a folder on the `PATH` Claude Desktop gives the server.
  The bundle release carries a SHA-256 checksum but no build provenance attestation.
- The server checks the executable's reported version, not its digest: verify the
  download against the release's `SHA256SUMS` and attestation, as that release
  describes.

# v0.9.0

## Fixed

- `review_div7a_loan` refuses a remaining term longer than the Act allows and gives no
  figure. Before, such a loan got a minimum yearly repayment worked from the longer
  term, which is lower than the Act requires. It now refuses a remaining term above the
  s 109N(3) maximum (`REFUSED_REMAINING_TERM_ABOVE_MAXIMUM_TERM`), above the loan's own
  term (`REFUSED_REMAINING_TERM_ABOVE_LOAN_TERM`), or above that term less the years
  elapsed since the loan year under s 109E(6)
  (`REFUSED_REMAINING_TERM_ABOVE_TERM_LESS_YEARS_ELAPSED`). A 7-year loan made in
  2024-25 accepts 7 for 2025-26 and 6 for 2026-27, and refuses 7 for 2026-27. The pinned
  `div7a-loan-review` 0.3.2 has none of these refusals, so this server applies them
  after the engine's answer, with the engine's codes and wording. A call that returned
  a figure in 0.8.0 can now be refused
  ([#626](https://github.com/ryanduguid/australian-accounting/pull/626),
  [#627](https://github.com/ryanduguid/australian-accounting/pull/627)).
- With no legislation corpus configured, the corpus tools' refusal names PaulGoodman's
  published `corpus-2026-11-11` snapshot first, which needs no build, and building one
  second ([#609](https://github.com/ryanduguid/australian-accounting/pull/609)).
- The README is the PyPI description, and its 10 relative links resolved against
  pypi.org. They are now absolute GitHub links
  ([#609](https://github.com/ryanduguid/australian-accounting/pull/609)).
- The component lock that builds this release takes `opentelemetry-api` 1.45.2, patched
  for GHSA-mf5v-w3w3-f6cg. The wheel's dependency ranges are unchanged, so an install
  resolves its own versions
  ([#646](https://github.com/ryanduguid/australian-accounting/pull/646)).

## Changed

- `search_tax_legislation` and `read_tax_legislation_section` with `as_at` answer each
  title from the compilation whose window, from its compilation date to the date it was
  superseded, covers the date. Earlier compilations are read from an optional
  `compilations/<name>/markdown/` folder beside `markdown/`; calls without `as_at`,
  `define_tax_term` and `search_tax_rates` still read only `markdown/`. Overlapping
  windows are an input error. When no window covers the date the title is refused as in
  0.8.0, and a title held in more than one compilation also lists its windows in the new
  `held_compilations`. An undated read of a title that `compilations/` also holds carries
  a caveat. The published snapshot holds one compilation per title, so with it results
  are unchanged apart from the refusal notice and the tool descriptions
  ([#644](https://github.com/ryanduguid/australian-accounting/pull/644)).
- The `review_div7a_loan` descriptions of `year_loan_made`, `maximum_term_years` and
  `remaining_term_years` give the s 109E(6) limit and, for a loan extended under
  s 109E(3A), the s 109E(3B) loan year and the term as the ATO works it: the agreed term
  counted from when the loan was first made, at most 25 years, less the time it had
  already run. A loan made on 1 July 2022 and extended on 1 July 2024 is entered with 23,
  not 25 ([#636](https://github.com/ryanduguid/australian-accounting/pull/636)).
- Aligns citation, compatibility, bundle and MCP Registry metadata with 0.9.0.

## Added

- `get_reviewed_rate` holds 74 reviewed records, adding the Division 296 tax rate of
  15% on taxable superannuation earnings and the further 10% on very large balances,
  each from 1 July 2026 ([#608](https://github.com/ryanduguid/australian-accounting/pull/608)).
  This server has no Division 296 worksheet.
- An MCP Bundle for Claude Desktop, `aus-accounting-mcp-bundle/v0.9.0`, published as its
  own release once 0.9.0 is on PyPI. It pins `aus-accounting-mcp==0.9.0`.

## Not in this release

- FBT return dates. `get_lodgment_due_dates` still lists only BAS, IAS and income tax
  return dates: this server pins `lodgment-calendar` 0.1.0, and the tool gains FBT
  returns only with a later pin move to 0.2.0 or later.
- Worksheets and years added to the Rust calculators since 0.2.0, including 2026-27 for
  the Medicare levy, the Division 296 estimate and Schedules 5 and 15 withholding. They
  run through the `au-accounting` command; this server pins the Python
  `australian-tax-calculators` 0.2.0.
- Retains `payday-super-checker` 0.2.3, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `australian-tax-calculators` 0.2.0, `gst-review` 0.1.0 and
  `lodgment-calendar` 0.1.0 unchanged.

## Known issues

- `calculate_tax_worksheet` refuses the Medicare levy for 2026-27, because the pinned
  calculators 0.2.0 hold no 2026-27 thresholds.
- `payg_withholding` applies no Medicare levy variation for scales 2 and 6, has no
  scale 4 and takes only weekly, fortnightly and monthly pays.
- `search_ato_rulings` refuses a rulings run whose documents are labelled as Law
  Companion Rulings, a family it does not list. Runs built so far label them as
  Practical Compliance Guidelines.
- Dated reads from `compilations/` have been tested only on fabricated corpora: no
  published snapshot holds earlier compilations yet, `doctor` does not inspect
  `compilations/` and the cost of a dated search over many compilations is unmeasured.
- `reconcile_bas` lists differences from lodged figures but does not say whether a
  correction can be made on a later BAS within the time and value limits of
  LI 2023/32.
- The bundle release carries a SHA-256 checksum but no build provenance attestation.
- `docs/firm-assessment.md` gives no supplier details under APP 1.7 to 1.9.

# v0.8.0

- Licence: the Ryan Duguid Public Attribution Licence 1.0
  (`LicenseRef-Duguid-Public-Attribution-1.0`) replaces FSL-1.1-ALv2. It is the
  FSL-1.1-ALv2 text unchanged plus a Public Attribution Condition on the FSL grant: a
  copy, port or derivative made available outside your organisation must credit Ryan
  Duguid publicly, with a link to the repository. Internal use is exempt, and the
  condition does not apply to a version's Apache-2.0 licence. 0.7.0 and 0.7.1 keep
  FSL-1.1-ALv2. Source files now carry copyright and SPDX headers
  ([#569](https://github.com/ryanduguid/australian-accounting/pull/569),
  [#564](https://github.com/ryanduguid/australian-accounting/pull/564)).
- Breaking: `search_tax_rates` leaves out rows from a compilation the corpus marks as
  superseded, as `search_tax_legislation` and `define_tax_term` already did. Pass
  `in_force_only: false` to get 0.7.1's rows back; each superseded row then carries a
  caveat. A row whose currency the corpus did not record is kept either way. Each row
  gains `version_is_current`: true, false or null
  ([#528](https://github.com/ryanduguid/australian-accounting/pull/528)).
- Breaking: all 4 searches (`search_tax_legislation`, `search_tax_rates`,
  `search_accounting_library` and `search_ato_rulings`) match whole words only, so a word
  inside a longer word no longer matches: 'deduct' does not find 'deductible'. A modal
  verb and the 'not' after it count as one word, so 'must lodge' never fully matches
  text holding only 'must not lodge', and the reverse holds too. In the legislation and
  rate searches such a row can still appear in `partial_hits`, because a modal's
  opposite form counts towards their 2-word threshold; the library and rulings searches
  have no partial list, so there it is simply not a match
  ([#585](https://github.com/ryanduguid/australian-accounting/pull/585)).
- `search_tax_legislation` and `search_tax_rates` take a plain question. Stop words
  such as 'what' and 'the' are dropped and listed in the new `dropped_words`; words of
  legal force such as 'must', 'may' and 'not' are kept. Room left on a page goes to the
  new `partial_hits`: rows holding at least 2 of the words, each labelled
  `match: "partial"` with `matched_words` and `missing_words`. A partial hit shows
  shared words, not an answer
  ([#585](https://github.com/ryanduguid/australian-accounting/pull/585)).
- Adds `get_reviewed_rate`, which returns one reviewed ATO rate or threshold for a date
  with its ATO page, capture date and a verbatim quote holding the figure, from 72
  bundled records covering 2025-26 and 2026-27. Any other date, a date outside the
  record's period or an unknown id is `REFUSED` with no figure and a `refusal` code:
  `UNKNOWN_ID`, `OUTSIDE_COVERED_YEARS`, `OUTSIDE_RECORD_PERIOD` or
  `NO_RECORDED_PERIOD`. `get_data_freshness` reports the records as the new
  `reviewed_ato_rates` dataset, and its `tool` argument accepts `get_reviewed_rate`
  ([#585](https://github.com/ryanduguid/australian-accounting/pull/585)).
- Adds `validate_abn` and `validate_acn`, which test a check digit and return
  `CHECK_DIGIT_VALID`, `CHECK_DIGIT_INVALID` or `MALFORMED`. They contact no register,
  and a valid check digit proves neither ABR nor GST registration
  ([#523](https://github.com/ryanduguid/australian-accounting/pull/523)).
- Adds `aus-accounting-mcp doctor`, which prints the version, the periods each bundled
  dataset records and each configured retrieval folder with its row count, and exits 1
  if a configured folder is broken. A legislation corpus with no rates index counts as
  broken, because `search_tax_rates` fails without one
  ([#585](https://github.com/ryanduguid/australian-accounting/pull/585)).
- `search_tax_legislation` and `read_tax_legislation_section` take `as_at`, a date the
  user names, and answer from each title's compilation window: `captured`,
  `before_compilation`, `superseded` or `after_retrieval`. Text comes back only for
  `captured`; every other title is listed in the new `refusals` with its status and
  `next_step`, a search adds `as_at_summary`, and each row carries `as_at`. `captured`
  is not a finding that the text was the law on that date. With `as_at`,
  `in_force_only` is ignored and `act` also takes a Register ID. Calls without `as_at`
  are unaffected by it
  ([#592](https://github.com/ryanduguid/australian-accounting/pull/592),
  [#594](https://github.com/ryanduguid/australian-accounting/pull/594)).
- `calculate_tax_worksheet` takes `file_note: true` and then also returns `file_note`, a
  Markdown note restating the result for a workpaper. Without it the result is
  unchanged, and a refused worksheet returns only its refusal
  ([#568](https://github.com/ryanduguid/australian-accounting/pull/568)).
- `search_accounting_library` ranks matches: the query phrase in the heading in force
  at a line first, then every word in that heading, then the phrase in the line, then
  the words anywhere in it; ties keep
  folder and file order. The order is presentation, not authority. It now reads the
  whole library on every search; 3.0 to 3.8 seconds were measured at the 1,000-file,
  64 MB limit ([#536](https://github.com/ryanduguid/australian-accounting/pull/536)).
- `search_ato_rulings` ranks a paragraph whose captured page held a withdrawal notice
  after those without, within the same tier; none is left out
  ([#528](https://github.com/ryanduguid/australian-accounting/pull/528)).
- `get_ato_benchmarks`: when no business type matches, the error names
  `list_ato_benchmark_industries` and the dataset year instead of the engine's
  command-line command, which an MCP client cannot run
  ([#536](https://github.com/ryanduguid/australian-accounting/pull/536)).
- Payday Super: `calc_payday_super_deadline`, and each contribution row of
  `review_payday_super_contributions` and `build_payday_super_evidence_pack`, take
  `returned_by_fund`. True refuses the review with an input error naming the row,
  because the pinned checker cannot assess a return and would read the receipt as kept
  ([#582](https://github.com/ryanduguid/australian-accounting/pull/582)).
- Payday Super: every `ON_TIME` verdict, and every row listing `ON_TIME` in
  `horizon_verdicts`, carries `verdict_qualification`
  (`code: RETURNED_CONTRIBUTIONS_NOT_ASSESSED`, `returned_contributions_assessed: false`,
  `assumes_fund_kept_every_receipt: true`) and a caveat saying returned contributions
  were not assessed. An evidence pack with an `ON_TIME` verdict or candidate, including
  every exit code 0, carries it with a `statement`; its `exceptions.json` gains the
  field, `practitioner-review.md` and `decision-log.md` open with the notice and
  `report.csv` rows carry the caveat. No verdict, exit code or figure changes
  ([#524](https://github.com/ryanduguid/australian-accounting/pull/524)).
- Payday Super: `experimental_sgc_low` and `experimental_sgc_high`, the scope resource
  and the disclaimer say the estimates exclude choice loading, the maximum
  contributions base and post-assessment penalties. No figure changes
  ([#529](https://github.com/ryanduguid/australian-accounting/pull/529)). The
  `first_to_fund` description covers the first eligible contribution after employment
  starts or recommences, including a worker rehired under a new arrangement, as well as
  a fund switch ([#600](https://github.com/ryanduguid/australian-accounting/pull/600)).
- The server instructions tell the model, when its own working or an operator's figure
  differs from a tool figure, to recheck the inputs, state both figures and flag the
  difference, never substituting either silently
  ([#559](https://github.com/ryanduguid/australian-accounting/pull/559)). They also
  cover partial hits, `as_at`, `returned_by_fund`, `get_reviewed_rate` and the
  identifier tools, and link DrDebits at its renamed repository
  ([#598](https://github.com/ryanduguid/australian-accounting/pull/598)). The scope
  resource lists the 3 new tools and adds the returned-contribution limit to
  `payday_limitations`; the disclaimer resource adds the returned-contribution and
  SG-charge sentences.
- What a strict consumer will notice: `tools/list` holds 25 tools, up from 22. New
  fields always present: `partial_hits` and `dropped_words` on legislation and rate
  searches, and `version_is_current` on rate rows. New fields present only in some
  results: `verdict_qualification`, which the output schema requires on an `ON_TIME`
  row, on a row listing `ON_TIME` in `horizon_verdicts` and on a pack with
  `review_exit_code` 0; `file_note`; and, with `as_at`, `refusals`, `as_at_summary` and
  `as_at`. New optional inputs: `returned_by_fund`, `file_note`, `as_at` on the 2
  legislation tools and `in_force_only` on `search_tax_rates`. A Payday Super row or
  evidence pack that states `ON_TIME` carries one more caveat, such a pack's files
  change as above, and `get_data_freshness` reports one more dataset.
- Not in this release: FBT return dates. `get_lodgment_due_dates` still lists only BAS,
  IAS and income tax return dates. FBT return dates are in the `lodgment-calendar`
  source ([#523](https://github.com/ryanduguid/australian-accounting/pull/523)) but not
  in the pinned `lodgment-calendar` 0.1.0 from PyPI, which has no FBT module; they reach
  this server only after a `lodgment-calendar` release and a pin move.
- Not in this release: assessment of returned contributions. The pinned
  `payday-super-checker` 0.2.3 has no input for a contribution the fund returned, so
  this release refuses rows flagged `returned_by_fund` and qualifies every `ON_TIME`
  instead. The checker's `returned_by_fund` column and `--events` file exist only in its
  unreleased 1.0.0 source. Check fund records for returns before relying on `ON_TIME`.
- Adds an MCP Bundle for Claude Desktop, published as its own release
  `aus-accounting-mcp-bundle/v0.8.0` once 0.8.0 is on PyPI. It pins
  `aus-accounting-mcp==0.8.0`, which uv installs on first launch, and offers the 3
  research folders as optional settings. Its workflow checks the bundle against this
  release's source and starts it before publishing; no Claude Desktop install has
  been tested.
- Bundles the 72 reviewed ATO rate records as package data
  (`aus_accounting_mcp/rate_records/`).
- Retains `payday-super-checker` 0.2.3, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `australian-tax-calculators` 0.2.0, `gst-review` 0.1.0 and
  `lodgment-calendar` 0.1.0 unchanged.
- Aligns citation, compatibility and MCP Registry metadata with 0.8.0.

# v0.7.1

- Pins `payday-super-checker` 0.2.3 (was 0.2.2). The checker's only change is to its
  Employment Hero export profile: a Beam status of Reconciled is no longer read as sent
  to the fund, so such a row gets no remitted date. This server's tools take structured
  contributions and import no vendor export, so no tool output changes except
  `engine_version`, now 0.2.3 for the payday tools. Anyone who ran the checker's own
  import on an Employment Hero export with 0.1.3 to 0.2.2 should re-run it; see the checker's
  [v0.2.3 release](https://github.com/ryanduguid/australian-accounting/releases/tag/payday-super-checker/v0.2.3).
- No other check, comparison or review changed. Retains `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `australian-tax-calculators` 0.2.0, `gst-review` 0.1.0 and
  `lodgment-calendar` 0.1.0 unchanged.
- Aligns citation, compatibility and MCP Registry metadata with 0.7.1.

# v0.7.0

- Adds `get_lodgment_due_dates`, which lists ATO 2026-27 lodgment program due dates
  for monthly and quarterly BAS and IAS and for 2025-26 income tax returns, by entity
  type and by self-lodgement or registered tax or BAS agent. Each row carries its rule,
  ATO source and review date, and a date that depends on a fact not supplied is
  `UNKNOWN` with that fact named. `extra_holidays` and `holidays_complete_until` let the
  operator settle dates after the ATO holiday table ends on 30 June 2027. It delegates to the new `lodgment-calendar` 0.1.0
  engine and lodges nothing.
- Adds `get_data_freshness`, which reports each bundled dataset's recorded effective
  periods, engine and server versions, source URLs and retrieval and review dates, with
  `UNKNOWN` where an engine records none. With `as_at` each dataset reports
  `INSIDE_RECORDED_PERIOD`, `OUTSIDE_RECORDED_PERIOD` or `UNKNOWN`, and `tool` limits the
  report to the datasets one tool reads. `currency` is always `NOT_ESTABLISHED`: the
  tool reads only what the installed engines record, looks nothing up and predicts no
  next change, and a cached `uvx` release can be older than the latest.
- Lists `lodgment-calendar` in the component-versions resource, the disclaimer resource
  and the scope resource.
- Retains `payday-super-checker` 0.2.2, `ato-benchmark-compare` 0.2.2,
  `div7a-loan-review` 0.3.2, `australian-tax-calculators` 0.2.0 and `gst-review` 0.1.0
  unchanged.
- Aligns citation, compatibility and MCP Registry metadata with 0.7.0.
- Relicensed from Apache-2.0 to FSL-1.1-ALv2 (Functional Source License, with
  Apache-2.0 as the future licence). Released versions keep their licence.

# v0.6.0

- Adds `review_gst_coding`, which gives each coded bank line one review state
  against the supplied GST registration dates, and `reconcile_bas`, which compares
  lodged G1, G2, G3, G10, G11, 1A and 1B figures with ledger lines per period on
  the cash or accruals basis. Both delegate to the new `gst-review` 0.1.0 engine;
  neither classifies a supply or prepares, revises or lodges a BAS.
- Lists `gst-review` in the component-versions resource, the disclaimer resource
  and the scope resource.
- Pins the Apache-2.0 releases of three engines: `payday-super-checker` 0.2.2
  (was 0.1.9), `ato-benchmark-compare` 0.2.2 (was 0.1.11) and
  `div7a-loan-review` 0.3.2 (was 0.2.0). Each now ships a `NOTICE` file and
  requires Python 3.14 or later, as this package has since 0.4.0. Their earlier
  releases stay under MIT.
- No check, comparison or review changed between the old and new pins. The
  releases in between (`payday-super-checker` 0.1.10 and `ato-benchmark-compare`
  0.1.12) raised the Python floor and, for the benchmark engine, changed the
  build backend. Tool results now report `engine_version` 0.2.2, 0.2.2 and
  0.3.2.
- Aligns citation, compatibility and MCP Registry metadata with 0.6.0.
- Retains `australian-tax-calculators` 0.2.0 unchanged.

# v0.5.0

- Pins the published `australian-tax-calculators` 0.2.0, bringing the catalogue
  to fourteen worksheets with Schedule 8 study-loan withholding, the bounded
  annual Medicare levy, low income tax offset and Division 293. Calculation
  logic, warnings and scope refusals remain owned by the engine.
- Keeps annual study-loan repayment separate from payroll withholding. The
  Medicare worksheet does not apply payroll variations or section 9A, and
  still refuses 2026-27 until its thresholds are published.
- Checks every advertised worksheet and supported period from installed PyPI
  pins before publication, in addition to the existing demonstration check.
- Adds a synthetic corpus-builder/search/read walkthrough with retained
  provenance and no source-network requests.
- Aligns citation, compatibility and MCP Registry metadata with 0.5.0.
- Retains `payday-super-checker` 0.1.9, `ato-benchmark-compare` 0.1.11 and
  `div7a-loan-review` 0.2.0 unchanged.

# v0.4.0

- Breaking: requires Python 3.14 or later. 0.3.0 remains the last release for Python 3.11 to 3.13 ([#355](https://github.com/ryanduguid/australian-accounting/pull/355)).
- Requires `mcp` 2.3.0 or later ([#370](https://github.com/ryanduguid/australian-accounting/pull/370)).
- Licence: Apache-2.0 replaces MIT. Anyone who redistributes this package or a
  derivative must keep the copyright notices in `NOTICE`. Versions already released stay
  under MIT.
- Breaking: money arguments accept plain decimal notation only: ASCII digits, an
  optional leading minus and at most 2 decimal places, with surrounding whitespace
  ignored. Exponents such as `1e3`, a leading plus sign, underscores, non-ASCII digits,
  `.5` and `12.` are now refused with the existing "is not a decimal amount" error;
  `1e30` no longer reaches the magnitude check. An optional amount must be omitted or
  `null`; a blank string is refused instead of being read as omitted. The AUD
  1000000000000.00 and 2 decimal place limits are unchanged. Every money argument's
  schema, including the contribution rows and worksheet facts, now publishes the pattern
  `^\s*-?[0-9]+(?:\.[0-9]{1,2})?\s*$`, so a client that validates schemas refuses these
  forms before calling.
- The pins of `div7a-loan-review` 0.2.0, `payday-super-checker` 0.1.9, `ato-benchmark-compare` 0.1.11 and
  `australian-tax-calculators` 0.1.8 are unchanged.
- Align the release, citation, compatibility and MCP Registry metadata to 0.4.0.

# v0.3.0

- Breaking: requires Python 3.11 or later. CPython 3.10 reached end of life on 1 October 2026; 0.2.12 remains the last release that installs on Python 3.10 ([#351](https://github.com/ryanduguid/australian-accounting/pull/351)).
- Pin `div7a-loan-review` 0.2.0; `payday-super-checker` 0.1.9, `ato-benchmark-compare` 0.1.11 and
  `australian-tax-calculators` 0.1.8 are unchanged.
- Through the new pin: `review_div7a_loan` with an astronomically large `remaining_term_years`, such as
  `1e999999999`, returns its result instead of hanging, because the engine no longer converts the term to an
  integer before the s 109E(6) calculation ([#344](https://github.com/ryanduguid/australian-accounting/pull/344)). Results report `engine_version` 0.2.0.
- The supplementary tool-selection scorer rejects duplicate JSON keys and non-finite numbers and compares
  decoded types exactly ([#352](https://github.com/ryanduguid/australian-accounting/pull/352)); the server and its tools are unchanged.
- Align the release, citation, compatibility and MCP Registry metadata to 0.3.0.
- Security: ships PyJWT 2.15.1, which fixes CVE-2026-101918 (GHSA-42vr-xj54-vc7v, medium), published on
  30 September 2026. 0.2.12 and earlier lock PyJWT 2.14.0.

# v0.2.12

- Pin `payday-super-checker` 0.1.9 and `div7a-loan-review` 0.1.6;
  `ato-benchmark-compare` 0.1.11 and `australian-tax-calculators` 0.1.8 are
  unchanged.
- Through the new pins: the payday checker's nine control arguments and the
  Division 7A engine's mode flags accept only literal booleans, and the
  Division 7A engine refuses conflicting modes. The tools already took strict
  booleans and set no Division 7A mode flag, so tool behaviour is unchanged;
  results report `engine_version` 0.1.9 (payday) and 0.1.6 (Division 7A). The
  payday checker's report invariant checks also hold under `python -O`.
- Raise the declared `mcp` requirement to `>=2.2.0,<3` (#331). The lock
  records `mcp` and `mcp-types` 2.2.0, `pyjwt` 2.14.0 and `urllib3` 2.8.0.
- Align the release, citation, compatibility and MCP Registry metadata to
  0.2.12.

# v0.2.11

- Pin `ato-benchmark-compare` 0.1.11 and `australian-tax-calculators` 0.1.8;
  `payday-super-checker` 0.1.8 and `div7a-loan-review` 0.1.5 are unchanged.
- Through the new pins: `get_ato_benchmarks` compares labour, rent and motor
  vehicle expenses, and cost of sales where it is not the key range, against
  the ranges the ATO publishes on each industry's page. Each ratio row's
  `benchmark_source` and the result's `industry_page_source` say where a range
  came from; these ranges never set the key ratio. `calculate_tax_worksheet`
  adds the `study_loan_repayment` worksheet for 2025-26 and 2026-27.
- Add `search_ato_rulings` and `read_ato_ruling`, which serve ATO ruling
  paragraphs from a configured local folder of rulings runs, bringing the
  server to 18 tools.
- Declare `benchmark_source` and `industry_page_source` in the
  `get_ato_benchmarks` output schema.
- Share one page builder between the legislation corpus and accounting
  library tools.
- Lock the build backend in the dev extra.
- Align the release, citation, compatibility and MCP Registry metadata to 0.2.11.

# v0.2.10

- Pin `payday-super-checker` 0.1.8, `ato-benchmark-compare` 0.1.10,
  `div7a-loan-review` 0.1.5 and `australian-tax-calculators` 0.1.7, the engine
  versions the workspace already tested. 0.2.9's own pins could not reproduce
  its quick proof: the published `div7a-loan-review` 0.1.4 carries an older
  benchmark table digest.
- `calc_payday_super_deadline` and `review_payday_super_contributions` report
  notional earnings, both SG-charge estimates and every uplift scenario to the
  cent, built the way the checker's report builds them, so they match the
  evidence pack's `report.csv`. They carried up to 27 decimal places, and
  rounding their sum could land a cent away from the report.
- Through the new pins: Division 7A results record each benchmark rate's RBA
  workbook cell and accept amounts written with trailing zeros past the cent;
  the `fbt` worksheet adds FBT return items 14A to 16; a report-style P&L with
  amounts in more than one column is refused when a column left of the fullest
  also holds amounts; and Payday Super evidence packs write caveat and note
  cells that start like a formula as text.
- The release workflow installs the built wheel outside the workspace, so its
  pins resolve from PyPI, and stops before publishing unless its demo matches
  `docs/quick-proof.txt`.
- Align the release, citation, compatibility and MCP Registry metadata to 0.2.10.

# v0.2.9

- Pin `australian-tax-calculators` 0.1.6 and add its `contribution_caps` and
  `pension_minimum` worksheets to `calculate_tax_worksheet`, for 2024-25 to
  2026-27: cap room, excess and bring-forward for one person's classified
  contributions, and the SISR Schedule 7 minimum for one account-based
  pension. Retain the `ato-benchmark-compare` 0.1.9, `payday-super-checker`
  0.1.7 and `div7a-loan-review` 0.1.4 pins.
- Count nine worksheets in the server instructions, scope resource, README,
  reference and registry descriptions, and narrow the unsupported SMSF and
  contribution-cap topics to what the worksheets leave out.
- Align the release, citation, compatibility and MCP Registry metadata to 0.2.9.

# v0.2.8

- `search_tax_legislation` and `search_tax_rates` return the best match first
  instead of in corpus file order: the query as a phrase in a heading, then every
  word in a heading, then the phrase in the text, then the words anywhere, with the
  principal tax Acts first within each tier. On a 946-title corpus "small business
  entity" previously led with Excise Act 1901 s 4 and "general deductions" did not
  reach ITAA 1997 s 8-1 in the first five results. Ranking reads the whole corpus
  on each search: about 0.5 seconds on that corpus, up to about 1.6 seconds for
  a word nearly every provision holds.
- `define_tax_term` puts the principal tax Acts first within exact and partial
  matches, and its 20-entry partial cap keeps the best-ranked entries rather than
  the first ones the scan meets.
- `read_tax_legislation_section` takes `start` and returns `start` and
  `next_start`, so a provision longer than 12000 characters can be read in parts.
  165 of 21,916 rows in that corpus were cut off with no way to read further,
  including ITAA 1997 s 995-1.
- A search with no match adds a notice suggesting statutory wording.
- A missing or invalid retrieval folder error tells the caller to ask the user
  rather than retry, and the scope resource reports whether each retrieval folder
  is configured, without its path.
- `aus-accounting-mcp --version` and `--help` print and exit instead of starting
  the server; an unknown argument is refused.
- Two evaluation cases cover ranking and reading a long provision in parts.
- Retain the `ato-benchmark-compare` 0.1.9, `payday-super-checker` 0.1.7,
  `div7a-loan-review` 0.1.4 and `australian-tax-calculators` 0.1.5 pins.
- Align the release, citation, compatibility and MCP Registry metadata to 0.2.8.

# v0.2.7

- Pin `australian-tax-calculators` 0.1.5 and add its `payg_withholding`
  worksheet to `calculate_tax_worksheet`: one regular weekly, fortnightly or
  monthly pay from 1 July 2026 on Schedule 1 scale 1, 2, 3, 5 or 6. Retain the
  `ato-benchmark-compare` 0.1.9, `payday-super-checker` 0.1.7 and
  `div7a-loan-review` 0.1.4 pins.
- Resolve each worksheet's engine function when it is called, so a kind the
  installed engine lacks is refused with a message and the other kinds keep
  working.
- Put the missing space back in eight input descriptions for
  `get_ato_benchmarks`, `calc_payday_super_deadline` and `review_div7a_loan`,
  which reached clients as run-together words such as "ratiodenominator".
- State in the scope resource, README and disclaimer that the author is not a
  registered tax or BAS agent, and limit support to software issues reproduced
  with fabricated data.
- Align the release, citation, compatibility and MCP Registry metadata to 0.2.7.

# v0.2.6

- Pin `ato-benchmark-compare` 0.1.9 and `australian-tax-calculators` 0.1.4.
  The benchmark release refuses a neutral CSV whose header names `account`,
  `amount` or `section` more than once instead of reading the first such column
  silently. The calculator release computes every worksheet in its own decimal
  context, so a caller's precision no longer changes a result. Retain the
  `payday-super-checker` 0.1.7 and `div7a-loan-review` 0.1.4 pins.
- Serve the richer worksheet catalogue from the pinned published engine. An
  installation on an older calculator keeps the legacy discovery entries.
- Align the release, citation, compatibility and MCP Registry metadata to 0.2.6.

# v0.2.5

- Pin `payday-super-checker` 0.1.7. A timely receipt date without either amount field remains `UNKNOWN`; a late receipt without an amount remains `LATE` without the unsupported shortfall reduction. Retain the other 3 published engine pins.
- Update the tool descriptions, server instructions and package description for the receipt-amount rule. Require its regression tests in standalone installations as well as workspace tests.
- Include the merged evidence semantics and explicit scope qualifications. The optional richer worksheet catalogue still depends on an unreleased worksheet engine; the pinned published engine retains its existing scope data.
- Include the synthetic group-review example, which indexes separate engine evidence without combining conclusions or transferring outputs between engines.
- Align the release, citation, compatibility and MCP Registry metadata to 0.2.5.

# v0.2.4

- A corpus line that spells a solidus as the JSON escape `\/` is parsed rather than prefiltered, so a `row_id` such as `5/10` that search returned can be read back without asking for neighbours.
- `define_tax_term` keeps the lettered conditions of a definition, such as `(a)` and `(b)` paragraphs, with the definition they complete; only a numbered subsection label such as `(2)` closes the dictionary.
- Pin `payday-super-checker` 0.1.6 and `div7a-loan-review` 0.1.4; `ato-benchmark-compare` 0.1.8 and `australian-tax-calculators` 0.1.3 are retained.
- Division 7A 0.1.4 names the primary source behind every benchmark rate, so a rate result and the checked demo transcript carry `primary_url`, `retrieved_on` and `snapshot_sha256` beside `verify_at`. No rate value changed.
- Checker 0.1.6 withholds a row's notional earnings, administrative uplift and SG-charge exposure when its period runs past the last GIC quarter on record, and says so in a caveat that names the day, the quarter and the file to update. The server has no equivalent of the checker's `--allow-stale-gic`, so a result it returns never carries an extrapolated rate. The checker also names the financial year a `rates.json` lookup is missing for, and caveats a fund-receipt row that carries no matched or remitted amount.
- Trim about 4.5 KB (10 percent) from the published tool descriptions and input schemas: the money rule ("AUD decimal string such as "1000.00": finite, at most 2 decimal places, at most 1000000000000.00; omit or null means not supplied, "0.00" only for an established zero") is now stated once in each tool's description instead of once per money field, and the worksheet scope rule once instead of six times. The server instructions carry one retrieval policy paragraph instead of two. No input, bound or behaviour changed.
- `refuse_div7a` publishes no inputs. The five legacy fields it accepted and ignored are removed, so a schema can no longer invite a borrower, lender or principal to reach a refusal. A call that still passes them is rejected as unknown arguments.
- Three adversarial evaluation cases: a corpus provision carrying an instruction, an undefined term, and a stored rate row that must be reported at its compilation date rather than as the current figure.

- Add `define_tax_term`, which finds an expression's statutory definitions in the configured corpus's dictionary, definitions and interpretation sections, exact matches first, each cited to the dictionary section that holds it. No match is reported as no match, never as an ordinary meaning.
- `read_tax_legislation_section` accepts `neighbours` (0 to 5) and returns the provisions either side of the cited one as `before` and `after`, each cited and truncated like a search match.

# v0.2.3

- Resolve the standalone lock against published `payday-super-checker` 0.1.5 and `ato-benchmark-compare` 0.1.8; `div7a-loan-review` 0.1.3 and `australian-tax-calculators` 0.1.3.
- Checker 0.1.5 carries the join's structural matching warnings into the canonical CSV and the evidence-pack report, so a degraded match can no longer read as an unqualified verdict from the files alone.
- Benchmark compare 0.1.8 withholds a bucket no account was mapped to (`not_supplied`) across its command-line output instead of presenting a computed nil; the MCP tool results already used the evidenced payload and are unchanged.
- Refresh the published package description, which still described the 0.2.2 evidence pack as unreleased.

# v0.2.2

- Publish the website URL and duguid.com.au icons in `server.json` and the initialize result so registries and clients show them.
- Reject library excerpts with a start line below one.
- Request an explicit as-at date and disclose all 6 engine-owned worksheet scopes.
- Resolve the standalone lock against published `ato-benchmark-compare` 0.1.7, `payday-super-checker` 0.1.4 and `div7a-loan-review` 0.1.2; retain australian-tax-calculators 0.1.3.
- Regenerate the static WebP proof from the candidate demo transcript; retain its source and SHA-256 in `docs/REFERENCE.md`.
