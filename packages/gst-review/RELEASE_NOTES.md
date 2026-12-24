# v1.3.0

`reconcile-bas` can now check PAYG withholding, the statement totals and the year to
date. Every new input is optional, and a request without them gets the same result as
before, apart from the version it names. `lodged` accepts the new labels only when you
supply the matching input.

- `payg_withholding` compares W1 to W5 and 4 with payroll totals.
- `activity_summary` compares 8A, 8B and 9, and the other labels they add, with your
  amounts.
- `year_to_date` compares the lodged periods, and a draft, with the ledger's totals for
  the year. It names each label that differs, and each period whose own ledger figure
  differs from what was lodged.
- `graded_checks` lists every comparison as `PASS`, `FAIL`, `WARN` or `INFORM`, with
  blank places for a preparer and a reviewer.

8A, 8B and 9 add nothing for a label that is neither lodged nor supplied, so they can
match whilst an amount is missing. 8A and 8B name those labels in `left_blank`. The engine
does not sign off or lodge, and a list with no `FAIL` does not show that the statement is
right. The README has an example and the statuses for each check.

New versions go to GitHub Releases and crates.io only. PyPI stays at 1.2.1, which does not
have these checks.

# v1.2.1

This is the final PyPI release. `pip install gst-review==1.2.1` installs the Rust
program's `gst-review` command, from wheels that hold this release's executables for
Windows, macOS and Linux on x86-64 and ARM64. Keep the `==1.2.1`: on any other
platform, a plain `pip install gst-review` can install an old Python version without
a warning.

Python 0.1.0 stays on PyPI for exact pins. New versions go to crates.io and GitHub
Releases only.

No calculation, check or option changes since 1.2.0. The Python modules are gone;
for changes from Python 0.1.0, see the earlier entries.

# v1.2.0

`reconcile-bas` can now check the period start, time and value limits for
correcting GST errors under LI 2023/32. Set `check_error_correction` and supply
`current_gst_turnover`, `correction_lodgment_date` and a `due_date` for each
lodged period. Include relevant public holidays in `holidays`.

The new `error_correction` result compares whole dollar differences in net GST
with the applicable limits. Read `not_decided` for the conditions that still
need human review before correcting a BAS. Existing calls without correction
inputs keep their previous scope.

# v1.1.0

Adds opt-in BAS label line tracing, a bank-reconciliation hold gate and Division 48 GST group consolidation to `gst_review::bas`.

- **Line-level BAS label tracing (`trace_all`)**: when `trace_all: true` is supplied, every populated BAS label emits contributing `line_id` values in `label_lines`. Omitted or `false` preserves the existing output shape.
- **Bank-reconciliation hold gate**: flags unconfirmed bank reconciliations before BAS review sign-off.
- **Division 48 GST groups**: adds opt-in group consolidation for BAS review.

All existing `v1.0.0` callers remain compatible without changes.

Licensed under `AGPL-3.0-or-later` with section 7(b) attribution terms (see
`LICENSE` and `NOTICE`). Historical Python releases (`<=0.1.0`) keep their own
licences.

# v1.0.0

The GST coding and BAS reconciliation engines are now standalone Rust. Both
JSON stdin commands preserve the Python 0.1.0 review results and refusals. Amounts
are decimal strings and dates are canonical ISO strings. The Python import package
is removed from this checkout; the MCP façade still pins the published 0.1.0.
GitHub Releases provides attested executables through
`.github/workflows/release-gst-review.yml`.

The crate's `bas::Period` and `coding::Registration` hold `jiff::civil::Date`
values, not `chrono::NaiveDate`; their `holds` and `covers` take one.

`review-coding` accepts an optional `supplier_abn` on each line. One that fails
ABN Lookup's format and check digit test gives the line the new
`supplier_abn_invalid` state, after `gst_differs_from_registration` in state order.
`counts` gains that state's key, and a supplied ABN adds a warning that a valid
check digit does not show the ABN is active or registered for GST.

Licensed under `AGPL-3.0-or-later` with section 7(b) attribution terms (see
`LICENSE` and `NOTICE`). Historical Python releases (`<=0.1.0`) keep their own
licences.

# v0.1.0

This is the first PyPI release of `gst-review`, published through
`release-gst-review.yml`, the monorepo's namespaced, attested release workflow.

- `review_coding` gives each coded bank line one review state with a reason:
  `unknown_gst_code`, `gst_differs_from_registration`, `between_entities`, `coded`,
  `suggested` or `nothing_suggested`. Registration conflicts cite GST Act ss 9-5 and 11-5.
- `reconcile_bas` compares lodged G1, G2, G3, G10, G11, 1A and 1B figures with the
  ledger for each period on the cash or accruals basis (GST Act ss 29-5 and 29-10),
  rounding ledger totals down to whole dollars and listing the lines behind each
  difference and timing differences. It refuses a period's line that it cannot place
  on a label rather than comparing totals without it.
- Both reviews do their arithmetic in a fixed Decimal context, so a caller's
  precision or rounding setting cannot change a total, a pairing or the amount limit.
