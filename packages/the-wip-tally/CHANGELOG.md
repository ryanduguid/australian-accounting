# Changes

## 1.0.3 - 2026-12-29

A `--mapping-file` with JSON nested more than 490 levels deep is now refused as not
JSON. Deep enough nesting used to crash the program.

- A terminal control character in a contract ID is written as its escape, such as `\u{1b}`,
  in the console report, the review pack and error messages. The schedule CSV is
  unchanged.

## 1.0.2 - 2026-12-23

This is the final PyPI release. `pip install the-wip-tally==1.0.2` installs the Rust
program's `wip-tally` command, from wheels that hold this release's executables for
Windows, macOS and Linux on x86-64 and ARM64. Keep the `==1.0.2`: on any other
platform, a plain `pip install the-wip-tally` can install an old Python version
without a warning.

Python 0.2.0 and earlier stay on PyPI for exact pins. New versions go to crates.io
and GitHub Releases only.

No calculation, check or option changes since 1.0.1. The Python modules are gone;
for changes from Python 0.2.0, see the earlier entries.

## 1.0.1

This patch replaces the unpublished 1.0.0 build. The AASB 15 references
were checked against the compilation applying from 1 July 2026. The
schedule and review pack use the same measurement rules.

## 1.0.0 (superseded)

Standalone Rust binary, replacing Python package 0.2.0 and its `wiptally` import
API. The `schedule` and `review-pack` commands preserve their flags, help, exit
codes, stdout and stderr, and the schedule CSV and review pack bytes. The former
public API (`measure`, `parse_money`) becomes JSON stdin subcommands, documented
in README.md. `examples/job_to_cash.rs` replaces `examples/job_to_cash.py` and
writes the same files. No AASB 15 rule, rounding step, flag or message is
intentionally changed.

### Changed

- Relicensed Ryan Duguid's code under AGPL-3.0-or-later with section 7(b) attribution terms.

### Documented divergences

- An undated schedule's live date is today's in the zone `TZ` names, or in
  the system zone when `TZ` is unset. A `TZ` that names no zone gives the UTC
  date, as Python 0.2.0 did. On Windows Python read a zone name such as
  `Australia/Sydney` in `TZ` as UTC; this reads it as that zone.
- Python imports, dataclasses, keyword signatures, exception classes and package
  version lookup are removed. `--version` prints `wip-tally 1.0.0`.
- The JSON boundary takes amounts as decimal strings. A JSON number is refused
  as `<field> must be a string`, where the Python API raised `TypeError` for a
  float ratio. Text that is not a decimal is refused as
  `decimal.InvalidOperation`, as `Decimal(text)` raised it. JSON input is
  limited to 8 MiB and each decimal field to 8,192 bytes; JSON uses serde_json's nesting limit and refuses lone surrogate escapes.
  Other fields follow Python: `parse-money`'s `where` defaults to `amount` when
  omitted and prints as Python's `str()` of any other value (`None` for `null`, Python's float spelling for a number, Python's list form for a list; an object is refused because its key order is not kept), a `null` `raw` is `no amount given`,
  and `line_number` is any JSON integer, printed exactly, up to the 4,300 digits
  Python's `json.loads` accepted. An optional amount
  that is omitted is `None`; the Python dataclass required it explicitly.
- Where Python raised an uncaught decimal signal (an amount beyond 28
  significant digits reaching a quantisation), the command prints
  `error: decimal.<Signal>` instead of a traceback. Exit 1 and the files already
  written are preserved. The job-to-cash example likewise prints its refusals
  (an existing output folder, assumptions that do not reconcile) as one
  `error:` line with exit 1, and does not reproduce the Python script's argparse
  help and usage text.
- Python formatting and encoding environment overrides (`PYTHONIOENCODING`,
  `PYTHONUTF8=0`, a console code page) are not supported. Output is UTF-8 with
  native text-mode newlines, and lone surrogates are escaped as before. argparse
  colour (`PYTHON_COLORS`, `NO_COLOR`, `FORCE_COLOR`) and width (`COLUMNS`)
  controls remain supported and are differential-tested. A command-line path
  that is not valid Unicode is not supported.
- On Unix, a stdout or stderr the binary cannot write (a closed pipe, a full
  disk) is reported as Python's interpreter shutdown reported it: `Exception
  ignored while flushing sys.stdout:` and the OSError on stderr, with exit 120.
  The binary writes its output once, at the end, so this is its policy for every
  write failure; Python could instead fail inside a command when output passed
  its 8 KiB buffer, and report that through the command's own error handler. On
  Windows the binary exits 1 without that message.
- File errors reproduce Python's `[Errno N] ...` and `[WinError N] ...` text for
  the failures the tests and differential exercise (missing files, unreadable
  inputs, an existing folder). Rarer failures, such as an atomic replacement
  failing (Python's message named its random temporary file) or a parent folder
  that is a file several levels up, may be worded differently.
- The Python/PyPI release workflow is removed. Native candidate builds are
  available in CI; a signed native publisher remains a separate release task.

### Consumers

accounting-review-pipeline's monthly-close utility workflows and grant replay
ran this component as a uv Python project (`uv run --project
packages/the-wip-tally ... python examples/job_to_cash.py`). From
accounting-review-pipeline a38eaf0 (#409) they run a checkout without
`pyproject.toml` through `cargo run --locked --example job_to_cash --` with the
same arguments and record `rustc -vV` instead of a Python runtime; earlier WIP
revisions still run as uv projects. This repository's `joined-fixtures.yml`
pins that pipeline commit.

### Dependencies and reuse

Python 0.2.0 had no third-party runtime dependencies. Rust uses num-bigint,
num-integer and num-traits for exact Decimal coefficients, serde_json for the
JSON boundary, sha2 for the review pack's SHA-256, jiff for today's local date
and libc for Unix terminal state. The Decimal, argparse, text and terminal
helpers come from this repository's Exchequer Tally and Solomon's Sword ports;
the Python string, path, OSError, date, UTF-8 and JSON helpers come from
llm-tax-guardrails. The `csv` reader, including the text layer's 8,192-byte
chunked decoding that sets a UTF-8 error's reported byte position, is a port of
CPython's `_csv.c` and `TextIOWrapper`. This component owns its copies and
depends on no other engine.
