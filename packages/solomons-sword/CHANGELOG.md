# Changes

## 1.1.2 (unreleased)

This is the final PyPI release. `pip install solomons-sword==1.1.2` installs the
Rust program's `solomons-sword` command, from wheels that hold this release's
executables for Windows, macOS and Linux on x86-64 and ARM64. Keep the `==1.1.2`: on
any other platform, a plain `pip install solomons-sword` can install an old Python
version without a warning.

Python 0.3.2 and earlier stay on PyPI for exact pins. New versions go to crates.io
and GitHub Releases only.

No calculation, check or option changes since 1.1.1. The Python modules are gone;
for changes from Python 0.3.2, see the earlier entries.

## 1.1.1

This patch replaces the unpublished 1.1.0 build. It retains the separate
Medicare levy in the trustee assessment and updates the scope notes.

## 1.1.0 (superseded)

- `trustee-assessment` adds the Medicare levy on the part assessed under s 99A
  (ITAA 1936 s 251S(1)(c); Medicare Levy Act 1986 s 6(3), 2%) as
  `medicare_levy`, `section_99a_medicare_levy` and
  `total_trustee_tax_and_section_99a_levy`; `total_trustee_tax` stays income
  tax alone.
- Enable a separate crates.io source upload.

## 1.0.0

- Added `partnership-net-income` (ITAA 1936 ss 90 to 92), `trustee-assessment`
  (ss 97, 98, 99, 99A with the Income Tax Rates Act 1986 rates) and
  `trust-loss-tests` (Schedule 2F tests for a prior-year tax loss) for 2024-25
  to 2026-27.
- Relicensed Ryan Duguid's code under AGPL-3.0-or-later with section 7(b) attribution terms.

Standalone Rust binary, replacing Python package 0.3.2 and its import API.
The two original commands preserve flags, help, validation, output and exits.
The former API functions are JSON stdin subcommands, documented in README.md.
No allocation, rounding, zoning rule, statutory text or message is
intentionally changed.

### Documented divergences

- Python imports, dataclasses, keyword signatures, exception classes and package
  version lookup are removed. JSON returns decimal strings and `null` unknowns;
  a refused API operation exits 2 with the original `ValueError` text, or
  `decimal.<Signal>` for a trapped decimal signal. The native version is Cargo
  1.0.0.
- The JSON boundary requires amounts as strings, facts as JSON values and dates
  as `YYYY-MM-DD`, and refuses input over 8 MiB or a decimal field over 8,192
  bytes (`validate-amount` is exempt, as the command-line parser it mirrors has
  no limit). Amount fields whose default is `0.00` use that default when omitted or `null`.
  Required amounts still require strings, and optional fixed or percentage
  entitlements stay unset when omitted or `null`. Python's dataclass defaults did
  not replace an explicitly supplied `None`. Unreadable strings in engine-command
  amount fields are refused as `decimal.InvalidOperation`, as `Decimal(text)`
  raised it; `validate-amount` keeps the command-line validator's messages. JSON uses serde_json's nesting limit and refuses lone Unicode surrogate
  escapes. A `financial_year` outside the 64-bit range is refused as not an
  integer; Python's `date()` raised OverflowError beyond the C int range.
- Python formatting and encoding environment overrides (`PYTHONIOENCODING`,
  `PYTHONUTF8=0`, a console code page) are not supported. Output is UTF-8 with
  native text-mode newlines, and lone surrogates are escaped as before.
  argparse colour (`PYTHON_COLORS`, `NO_COLOR`, `FORCE_COLOR`) and width
  (`COLUMNS`) controls remain supported and are differential-tested.
- On Unix, a stdout or stderr the binary cannot write (a closed pipe, a full
  disk) is reported as Python's interpreter shutdown reported it: `Exception
  ignored while flushing sys.stdout:` and the OSError on stderr, with exit 120.
  The binary writes its output once, at the end, so this is its policy for every
  write failure; Python could instead fail inside a command when output passed
  its 8 KiB buffer, and report that through the command's own error handler. On
  Windows the binary exits 1 without that message.
- The Python/PyPI release workflow and the fast-check property bridge are
  removed. The footing property runs as a seeded Rust test over the same input
  domain. Native candidate builds are available in CI; a signed native
  publisher remains a separate release task.

There are no workbook or output-file formats in this engine. Command stdout and
stderr bytes, including CRLF on Windows, are checked by the differential and the
frozen subprocess corpus.

### Dependencies and reuse

Python 0.3.2 had no third-party runtime dependencies. Its Decimal dependency is
replaced by the BigUint-based Python Decimal compatibility code from The
Exchequer Tally's port (itself adapted from accounting-review-pipeline's
elizabeth-anne-alexander port, Apache-2.0), extended here with NaN, Infinity,
Overflow and DivisionByZero semantics and unary negation. Rust num-bigint,
num-integer and num-traits implement exact coefficient arithmetic; serde_json
provides the JSON boundary; libc reads Unix terminal state. The argparse, text
and terminal helpers come from the same port, extended with mutually exclusive
flag pairs. This component owns its copies and depends on no other engine.
