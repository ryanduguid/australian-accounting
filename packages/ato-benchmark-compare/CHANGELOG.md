# Changes

## 1.0.4 - 2026-12-29

A dataset, or text given to `canonical-digest`, with JSON nested more than 490 levels
deep is now refused as not valid JSON. Deep enough nesting used to crash the program.

- `map` and `compare` print a terminal control character in an account name or column
  heading as its escape, such as `\u{1b}`, in the console report, notes and error
  messages. JSON output and the mapping CSV are unchanged.

## 1.0.3 - 2026-12-23

This is the final PyPI release. `pip install ato-benchmark-compare==1.0.3` installs
the Rust program's `ato-benchmark-compare` command, from wheels that hold this
release's executables for Windows, macOS and Linux on x86-64 and ARM64. Keep the
`==1.0.3`: on any other platform, a plain `pip install ato-benchmark-compare` can
install an old Python version without a warning.

Python 0.2.2 and earlier stay on PyPI for exact pins. New versions go to crates.io
and GitHub Releases only.

No calculation, check or option changes since 1.0.2. The Python modules are gone.
The main change from Python 0.2.2 is that a mapping row that matches no account, or
whose account has no readable amount, leaves its whole bucket out. The earlier
entries have the others.

## 1.0.2

The Linux tests now check the operating system error on both glibc and musl.
This patch replaces the unpublished 1.0.1 build. Benchmark tables, ratios
and CLI behaviour are unchanged.

## 1.0.1 (superseded)

This patch replaces the unpublished 1.0.0 build. It refreshes the locked
libraries and keeps the benchmark tables and comparison rules unchanged.

## 1.0.0 (superseded)

Standalone Rust binary, replacing Python package 0.2.2 and its `atobenchmark`
import API. The `industries`, `show`, `buckets`, `map` and `compare` commands
keep their flags, help, validation, text and JSON output, written files and exit
codes. The former API functions are JSON stdin subcommands, documented in
README.md. No benchmark figure, ratio rule, rounding, refusal or message is
intentionally changed, apart from the incomplete buckets and the nil confirmation
under Documented divergences.

### Changed

- The dataset and industry-page builders are Rust examples, `cargo run --example build_dataset` and `cargo run --example build_other_benchmarks`, replacing `tools/build_dataset.py` and `tools/build_other_benchmarks.py`. Their tests replay answers recorded from the Python scripts; see PORTING.md.
- Relicensed Ryan Duguid's code under AGPL-3.0-or-later with section 7(b) attribution terms.

### Added

- `compare-figures` takes `"output": "gaps"`: for each ratio the comparison
  reports `above` or `below` its range, the nearest edge, the figure behind the
  ratio, that edge times turnover and the exact difference, with a note that
  each gap is a working, not an ATO figure, adjustment or finding. It refuses an
  edge with more than 4 decimal places, the precision ratios are compared at, so
  a gap never contradicts its verdict. No other output and no command-line
  behaviour changes. `tests/gaps.rs` covers it.

### Migration

- `atobenchmark` imports become JSON stdin subcommands. The Python `compare()`
  is `compare-figures`, because `compare` remains the command-line comparison.
  `to_dict`, `to_evidenced_dict`, `render_text` and `evidenced_ratio` are its
  `output` choices.
- `route()`'s `RoutedTotals` becomes `route`'s `totals` and `supplied_buckets`;
  pass `supplied_buckets` as `totals_supplied` to `compute` or
  `compare-figures` to keep the routed presence record.
- `examples/benchmark_history.py` is `examples/benchmark_history.rs`, run with
  `cargo run --release --example benchmark_history -- ...`; its flags and JSON
  output are unchanged.
- The data build tools stay in Python. `build_other_benchmarks.py` carries its
  own copies of `normalise` and `canonical_digest`; its tests moved to the
  repository root, as `tests/test_ato_page_builder.py`.
- The workbook builder is the Rust `build_workbook` example
  (`cargo run --example build_workbook`), replacing `tools/build_workbook.py`;
  its tests run under `cargo test`, and it reads the bands through the engine's
  dataset loader and imports the bucket wording and ratio labels instead of
  copying them. The shipped workbook's tests stay at the repository root in
  `tests/test_ato_workbook.py`, which holds it to the engine's comparison frozen
  in `tests/data/workbook-sample.json`. The rebuilt workbook records engine
  1.0.0, shows its PASS, REVIEW and BLOCKED status colours, which the
  openpyxl-built workbook's conditional formats never displayed in Excel, and
  names portrait A4 in each sheet's page setup. Every calculated result is
  unchanged.

### Verification

`tests/parity.rs` replays 3,818 frozen cases: every top-level engine call and
command run the Python 0.2.2 tests made, and generated calls and runs, each with
the files it read, compared byte for byte with key order kept, and every file a
run wrote checked against Python's. `tests/properties.rs` keeps the Python
property tests' seeds, examples and input domains at 500 runs each, and
`tests/workbook.rs` holds the frozen bakery comparison the workbook test reads.
The Python tests not replayed by the corpus tested Python packaging, imports, the
fast-check bridge, module layout and release workflows, which no longer exist, or
the Python build tools, which moved to the repository root.

### Documented divergences

- A mapping row that matches no account in the export, or whose account has no
  readable amount, now leaves its whole bucket out. The ratios that need it are
  `not_supplied`, where 0.2.2 worked them from the remaining rows, and `compare`
  can exit 0 where 0.2.2 exited 2.
- `--confirm-other-income-nil` no longer establishes other income when an account
  mapped to it has no readable amount.
- Python imports, dataclasses, exception classes and package version lookup are
  removed. `--version` reports the Cargo version, 1.0.0; Python 0.2.2 reported
  `0.2.2`.
- The data files move from `atobenchmark/data/` to `data/` and are compiled into
  the binary; their contents and digests are unchanged. An error about a shipped
  file names it as `data/<file>` rather than the installed package path. Such an
  error needs malformed embedded data, so no release can show it.
- An exception the Python engine did not catch, which printed a traceback and
  exited 1, prints one `error:` line with the traceback's last line and exits 1:
  for example `error: _csv.Error: field larger than field limit (131072)` for
  an oversized CSV field, and `error: ValueError: invalid literal for int() with
  base 10: '²'` for an `--amount-column` of a digit `int()` cannot read. A
  trapped decimal signal prints its class alone, `error: decimal.Overflow`,
  without the detail Python's traceback added after it.
- The JSON stdin commands call each function as Python would have been called
  with the same keyword arguments: an omitted field takes the function's default,
  and an explicit `null` is passed as `None`. The JSON API's own refusals exit 2.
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
  library caller could lower it in Python.
- The JSON boundary keeps every JSON integer exact, as Python's `int` does, and
  refuses input over 8 MiB and lone Unicode surrogate escapes. An integer of more
  than 4,300 digits is refused as Python's `json.loads` refused it. A non-finite
  number (`NaN`, `Infinity`, or a float too large for a double) that a JSON
  result carries, from a custom dataset's metadata or a passed-through
  `unreviewed` count, is written as `null`, because JSON has no spelling for it;
  Python's `json.dumps` wrote `NaN` or `Infinity`. The text report prints such a
  value as Python's `str()` did.
- Name matching uses Unicode 17.0.0 case folding and decomposition tables, the
  version Python 3.15.0 ships; Python on another version used its own tables.
