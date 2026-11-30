# Porting notes: ci-tools

`ci-tools` holds Rust commands that replace the Python helpers in `.github/ci`. Each command keeps its helper's output lines and exit codes.

## `ci-tools rate-expiry`

Replaces `.github/ci/check_rate_expiry.py`; `rate-expiry.yml` runs it weekly with `cargo run --locked --quiet -- rate-expiry` from this directory.

- Same flags (`--today YYYY-MM-DD`, `--table business-days|gic|holidays`, each also as `--today=…` and `--table=…`), same table order (business days, GIC, holidays), same stdout lines word for word, and the same exit codes: 0 when every table checked has 28 days or more left, 1 when one has fewer or a table cannot be read, 2 for a usage error.
- The repository root is two levels above this crate's manifest, as the Python check took it from its own path.
- The parity run compared both on the repository's tables for every third day from 1 September 2026 to 31 January 2028, each table alone and all 3 together, on edited and broken tables, on the date and `COVERS_TO` forms below and on usage errors. Every difference it found is one listed here.

Intended differences, each pinned by a test in `tests/rate_expiry.rs`:

- A refusal prints one `ci-tools: <table>: <reason>` line on stderr instead of a Python traceback, and a usage error words its own message; the exit codes do not change.
- Dates, in `--today` and in the tables (`to`, `verified_until`), must be exactly 4 digits, '-', 2 digits, '-', 2 digits. Python's `date.fromisoformat` also took `20301231` and `2030-W13-7`: with this command `--today` in those forms exits 2 and a table date in those forms exits 1. The workflow passes no date and every table date is written in the strict form.
- Python parsed `holidays.py` and took the first top-level `COVERS_TO = date(...)` assignment without keyword arguments. This command reads lines: the first line that starts with `COVERS_TO =`, calls `date(...)` without a top-level keyword argument and has only a comment or `;` after the closing bracket. Its arguments must be 3 decimal integer literals (underscores and a trailing comma allowed, as Python allowed them). The table's line is `COVERS_TO = date(2027, 6, 30)`. What differs:
  - A number in another base or with a sign fails the check (exit 1) where Python read it.
  - A call split over several lines and a parenthesised call (`(date(2030, 12, 31))`) are not read: the next matching line is taken, and with none the check fails (exit 1) where Python read the call.
  - A syntax error elsewhere in `holidays.py` is not seen: Python failed the check, this command passes it on the `COVERS_TO` line. Such a file cannot reach `main`: the root `ruff check .` in `boundaries.yml` (required gate `boundaries-gates`) reports every syntax error, and lodgment-calendar's tests import the module.
  - A matching line inside a string at column 0 would be read, and a bracket inside a string in the call can end the call early, so the line is skipped. The table has neither.
- No argument abbreviations (`--tab` for `--table`).

## `ci-tools calculators-wheel`

Replaces `.github/ci/calculators_wheel.py`. `release-australian-tax-calculators.yml` builds this crate in its `wheels` job, which runs `ci-tools calculators-wheel ARCHIVE OUT_DIR` on each attested release archive and hands the wheels to the `pypi` job as an artifact. The `pypi` job, the only one holding the PyPI OIDC token, now checks out and builds nothing: it downloads the wheels, publishes them and reads their digests back from PyPI.

- Same arguments, the same wheel file names, the same printed path and exit codes: 0 with the wheel's path on stdout, 1 for anything else. A name refusal prints the same `not a release platform archive: <name>` line.
- The wheel is the Python script's byte for byte: the same entries in the same order, the same metadata, `WHEEL` file (its `Generator` still names `calculators_wheel.py`, so a rebuilt release matches what PyPI holds), `RECORD` hashes, fixed 1980-01-01 timestamps, modes, ZIP headers and deflate output. Deflate runs through the zlib bundled with `libz-sys` (feature `static`), so the bytes no longer depend on the runner: the Python script's output did, as CPython linked to zlib-ng writes other bytes (CPython 3.14.10 on the laptop did).
- Shown on 30 November 2026: from the 2.0.0 release archives this command writes both wheels PyPI holds for 2.0.0 (SHA-256 `4dc7b69c…` and `deb1375c…`), as CPython 3.9.25 and 3.15.0 (zlib 1.3.1 and 1.3.2) do. `tests/calculators_wheel.rs` pins the SHA-256 that CPython 3.15.0 gave for its fixture members. A differential run of 3,000 generated cases (names, versions, tar formats, gzip and zip variants, duplicates, missing members, links, corrupt and truncated archives, existing and missing output directories) against CPython 3.15.0 gave 1,364 with the same exit code, output and wheel bytes, 1,332 that both refused (Python with a traceback) and 304 that Python took and this command refuses, each in a class listed below (extra fields 119, gzip stream 126, links 22, bzip2 or LZMA 33, long-name or PAX headers 4). None was taken by this command and refused by Python, and no wheel differed.

Intended differences, each pinned by a test in `tests/calculators_wheel.rs`. Every one refuses (exit 1) where Python went on, or changes only a message:

- A refusal prints one `ci-tools: <archive>: <reason>` line instead of a traceback; the usage message is one line.
- A version must be ASCII digits; Python's `\d` also took other Unicode decimal digits.
- Tar: long-name, PAX and sparse headers (types `L`, `K`, `S`, `x`, `X`, `g`) are refused anywhere in the archive, and a member that is a link is refused where Python read its target. Header numbers must be octal digits or positive base-256 within 64 bits; Python's `int()` also took underscores, `0o` and a sign. As in Python, a bad first header refuses the archive and a bad later one ends it.
- Gzip: the whole stream is decoded and checked first. Python stopped reading at the tar end blocks, so it could pass a stream cut short, a bad checksum or bytes after the archive data.
- Zip: ZIP64, extra fields and bzip2 or LZMA members are refused, and so is a member whose directory and local-header names differ in bytes but decode to the same text. Python 3.12's check for overlapping members is kept.
- The wheel is refused where Python would have written a ZIP64 record (a member past about 2 GiB).
- A leading `//` in OUT_DIR prints as `/`, and a file name that is not UTF-8 shows U+FFFD in the refusal, where Python showed surrogate escapes.
- The ZIP entries say they were made on Unix on every platform; Python on Windows said MS-DOS. The release job runs on Linux.

## Helpers still in Python

| Helper | Why it stays for now |
|---|---|
| `release.py` | No constraint; next to port, as `ci-tools release`. |
| `check_orphan_tests.py` | No constraint; ported after `app_ci.py`, which it imports. |
| `check_gates.py` | No constraint; planned as one shared gate command for this and other repositories, then used here. |
| `rust_crates.py` | An open pull request changes it; ported after that merges. |
| `select_package.py` | An open pull request changes its tests and callers; ported after that merges. |
| `app_ci.py` | An open pull request changes its callers; ported after that merges. |

The shell, PowerShell and Node helpers stay in those languages: they test the install steps users run and load the WebAssembly build in Node.
