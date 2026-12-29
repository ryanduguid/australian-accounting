# Changes

## 1.0.4 - 2026-12-29

- A loss carry back claim requires `net_exempt_income` for the claim year and
  the unused amount for each earlier year, even when nil. Treating a missing
  amount as nil could overstate the loss or refundable offset.

## 1.0.3 - 2026-12-23

This is the final PyPI release. `pip install the-exchequer-tally==1.0.3` installs
the Rust program's `the-exchequer-tally` command, from wheels that hold this
release's executables for Windows, macOS and Linux on x86-64 and ARM64. Keep the
`==1.0.3`: on any other platform, a plain `pip install the-exchequer-tally` can
install an old Python version without a warning.

Python 0.2.0 and earlier stay on PyPI for exact pins. New versions go to crates.io
and GitHub Releases only.

No calculation, check or option changes since 1.0.2. The Python modules are gone;
for changes from Python 0.2.0, see the earlier entries.

## 1.0.2

This patch replaces the unpublished 1.0.1 build. It refreshes the locked
libraries without changing corporate tax or franking calculations.

## 1.0.1 (superseded)

- Enable a separate crates.io source upload.

## 1.0.0

- Added `company-tax-statement`: taxable income after prior-year losses (stated
  continuity outcomes), the calculation statement from gross tax to the amount
  due or refundable, and the Div 160 loss carry back tax offset for 2020-21 to
  2022-23 and 2026-27, for 2020-21 to 2026-27.
- Relicensed Ryan Duguid's code under AGPL-3.0-or-later with section 7(b) attribution terms.

Standalone Rust binary, replacing Python package 0.2.0 (the last Python release;
its engine source is unchanged since 0.1.8, the parity base) and its import API.
The two original commands preserve flags, help, validation, output and exits.
The former API operations are JSON stdin subcommands, documented in README.md.
Apart from the franking periods below, no money calculation, rate table or
statutory text is intentionally changed.

### Documented divergences

- Unhandled Decimal InvalidOperation in an original command prints
  `error: decimal.InvalidOperation` instead of a Python traceback. Exit 1 and
  empty stdout are preserved. This occurs, for example, when an extremely high
  rate makes a franking credit too large to quantize under 28-digit precision.
- Python imports, dataclasses, keyword signatures, exception classes and package
  version lookup are removed. JSON returns decimal strings and null unknowns;
  a refused API operation exits 2. The native version is Cargo 1.0.0.
- New JSON accounting inputs have explicit resource limits: 8 MiB total,
  8,192 bytes per decimal field and exponent/adjusted exponent within +/-10,000.
  `validate-value` mirrors the original CLI's raw-string validator and is exempt
  from the per-decimal limits. JSON uses serde_json's nesting limit and refuses
  lone Unicode surrogate escapes; Python object strings could contain them.
- The JSON boundary checks input types itself, because the Python API took typed
  objects. A malformed decimal string is refused as `<field>: not a decimal
  amount`, a date that is not a calendar-valid canonical `YYYY-MM-DD` (for
  example `20261018`, a week date or `2026-13-01`) as `<field> must be
  YYYY-MM-DD`, and a financial year that is not a JSON integer within the signed
  64-bit range as `<field> must be an integer`. `validate-value` is the
  exception: it keeps the original CLI validator's messages.
- `statement` refuses an unlisted field with Python's
  `generate_distribution_statement() got an unexpected keyword argument '<key>'`,
  without Python's `Did you mean` suggestion for a near miss. With several
  unlisted fields it names the first in sorted key order, not the order given.
- Arithmetic always uses Python's default Decimal context. A caller-selected
  context (for example `decimal.localcontext()` with lower precision) could
  change Python 0.2.0 results and has no equivalent.
- Python formatting/encoding environment overrides are not supported. Output
  is UTF-8 with native text-mode newlines; argparse colour and width environment
  controls remain supported. Interactive terminal behaviour is locally inspected
  but not exhaustively differential-tested across terminal implementations.
- `benchmark` compares each frankable distribution with the first frankable distribution
  in its franking period (ss 203-25, 203-30, 203-40 and 203-45 ITAA 1997).
  Set `frankable: false` for an unfrankable distribution with no franking
  credit. It remains in the output without affecting benchmarks.
  Supply `private_company` when frankable distributions span multiple half-years.
  The result includes period dates when this input is supplied and gives a
  scalar benchmark percentage when one period has a benchmark.
- The Python/PyPI release workflow is removed. Native candidate builds are
  available in CI; a signed native publisher remains a separate release task.

There are no workbook or output-file formats in this engine. Existing command
stdout/stderr bytes, including CRLF on Windows, are checked by the differential
and frozen subprocess corpus, apart from the named traceback adaptation.

### Dependencies and reuse

Python 0.1.8 had no third-party runtime dependencies. Its Decimal dependency is
replaced by the existing BigUint-based Python Decimal compatibility code from
accounting-review-pipeline's elizabeth-anne-alexander port (Apache-2.0), extended
with ROUND_DOWN and fixed display formatting. Rust num-bigint, num-integer and
num-traits implement exact coefficient arithmetic; serde_json provides the new
JSON boundary; libc reads Unix terminal state. Python argparse/text/terminal
compatibility helpers are adapted from the same qualified port. This component
owns its copies and does not depend on another engine or a shared runtime.
