# Porting notes: ci-tools

`ci-tools` holds Rust commands that replace the Python helpers in `.github/ci`. Each command keeps its helper's output lines and exit codes.

## `ci-tools rate-expiry`

Replaces `.github/ci/check_rate_expiry.py`; `rate-expiry.yml` runs it weekly with `cargo run --locked --quiet -- rate-expiry` from this directory.

- Same flags (`--today YYYY-MM-DD`, `--table business-days|gic|holidays|alcohol-excise|fuel-tax-credits`, each also as `--today=…` and `--table=…`), same table order (business days, GIC, holidays, alcohol excise, fuel tax credits), same stdout lines word for word, and the same exit codes: 0 when every table checked has 28 days or more left, 1 when one has fewer or a table cannot be read, 2 for a usage error.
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

Replaces `.github/ci/calculators_wheel.py`. `release-australian-tax-calculators.yml` builds this crate in its `wheels` job, which runs `ci-tools calculators-wheel ARCHIVE OUT_DIR` on each attested release archive and hands the wheels to the `pypi` job as an artifact. The `pypi` job, the only one holding the PyPI OIDC token, now checks out and builds nothing: it downloads the wheels, checks that the download holds exactly the 2 wheels the `wheels` job built (their SHA-256, passed as job outputs), publishes them and reads their digests back from PyPI.

- Same arguments, the same wheel file names, the same printed path and exit codes: 0 with the wheel's path on stdout, 1 for anything else. A name refusal prints the same `not a release platform archive: <name>` line.
- The wheel is the Python script's byte for byte: the same entries in the same order, the same metadata, `WHEEL` file (its `Generator` still names `calculators_wheel.py`, so a rebuilt release matches what PyPI holds), `RECORD` hashes, fixed 1980-01-01 timestamps, modes, ZIP headers and deflate output. Deflate runs through the zlib bundled with `libz-sys` (feature `static`), so the bytes no longer depend on the runner: the Python script's output did, as CPython linked to zlib-ng writes other bytes (a CPython 3.14.10 build linked to zlib-ng did).
- Shown on 30 November 2026: from the 2.0.0 release archives this command writes both wheels PyPI holds for 2.0.0 (SHA-256 `4dc7b69c…` and `deb1375c…`), as CPython 3.9.25 and 3.15.0 (zlib 1.3.1 and 1.3.2) do. `tests/calculators_wheel.rs` pins the SHA-256 that CPython 3.15.0 gave for its fixture members. A differential run of 3,000 generated cases (names, versions, tar formats, gzip and zip variants, duplicates, missing members, links, unsafe names, corrupt archives, gzip streams cut short, tars cut short inside a whole gzip stream, 416 deflate members declared smaller than, as large as or larger than their stream's output, some with an invalid or extra tail, existing and missing output directories) against CPython 3.15.0 gave 1,061 with the same exit code, output and wheel bytes, 1,474 that both refused (Python with a traceback) and 465 that Python took and this command refuses, each in a class listed below (extra fields 93, gzip stream 108, names held twice 129, unsafe names 83, links 23, bzip2 or LZMA 26, long-name or PAX headers 3). None was taken by this command and refused by Python, and no wheel differed.

Intended differences, each pinned by a test in `tests/calculators_wheel.rs`. Every one refuses (exit 1) where Python went on, or changes only a message:

- A refusal prints one `ci-tools: <archive>: <reason>` line instead of a traceback; the usage message is one line.
- A version must be ASCII digits; Python's `\d` also took other Unicode decimal digits.
- Tar: long-name, PAX and sparse headers (types `L`, `K`, `S`, `x`, `X`, `g`) are refused anywhere in the archive, and a member that is a link is refused where Python read its target. As in Python, a member whose data or padding runs past the end of the tar is refused, wanted or not. Header numbers must be octal digits or positive base-256 within 64 bits; Python's `int()` also took underscores, `0o` and a sign. As in Python, a bad first header refuses the archive and a bad later one ends it.
- Gzip: the whole stream is decoded and checked first. Python stopped reading at the tar end blocks, so it could pass a stream cut short, a bad checksum or bytes after the archive data.
- Zip: ZIP64, extra fields and bzip2, LZMA or Zstandard members are refused, and so is a member whose directory and local-header names differ in bytes but decode to the same text. Python 3.12's check for overlapping members is kept. A wanted member whose local header another directory record also names is refused, whichever record comes first; Python took it in both orders.
- Either archive: a wanted name held more than once is refused (Python took the last), and so is any member name that is absolute (a leading `/` or `\`, or a drive letter) or holds a `..` part (Python ignored such names; no path is built from one).
- Size: a tar that expands past 256 MiB and a zip member declared or expanding past 256 MiB are refused; a release archive holds about 21 MB. As in Python, a deflate member's whole stream is read and then cut to its declared size, so a fault anywhere in the stream refuses it.
- The wheel is refused where Python would have written a ZIP64 record (a member past about 2 GiB).
- A leading `//` in OUT_DIR prints as `/`, and a file name that is not UTF-8 shows U+FFFD in the refusal, where Python showed surrogate escapes.
- The ZIP entries say they were made on Unix on every platform; Python on Windows said MS-DOS. The release job runs on Linux.

## `ci-tools release`

Replaces `.github/ci/release.py`; `just release` runs it with `cargo run --locked --quiet -- release` from this directory. It runs the same checks in the same order, runs the same `git` and `gh` commands with the same arguments (each as an argument vector, never through a shell), reads the same PyPI page, polls and waits as often and as long, and prints the same stdout lines and `release: ` refusal lines. Exit codes are unchanged: 0 released (or, with `--dry-run`, would be), 1 a refusal, 2 a usage error. Like the script, it reads every file it checks from `main`'s head commit through `git show`, so the state of the working tree does not matter.

The command line is read as Python 3.14's and 3.15's argparse read it: `--dry-run` before or after the components but not between them, its abbreviations (`--d`, `--dry`), `--` before components that start with `-`, arguments that start with `-` and a digit (or `-.` and a digit) or hold a space as components, `-h`, `--help`, their abbreviations and `-h` followed by other letters as help, and the same refusals (`--dry-run=…`, `-h=…`, `-h-…`, `--=…`, unknown options, components after `--dry-run`), each at the same point in the command line.

The parity run gave both the same scenarios through fake `git` and `gh` on PATH, with PyPI's answer and the clock taken from the scenario, and compared exit code, stdout, stderr and the order of every `git`, `gh`, PyPI and sleep call. Each of 2,139 runs (about 180 scenarios on 4 command lines each, plus argument lists) was compared under Python 3.15 and again under 3.14. Under 3.15, 532 matched exactly, 160 were an exception that became one `release: ` line with the same calls and stdout, 526 were help, 509 were usage errors (both exit 2, nothing run), 401 were argument lists read the same way, and 11 differed in a way listed below (4 `NaN`, 4 TOML date, 3 arguments). Under 3.14 the counts are the same except 524 matched and 19 differed: the 11, and 8 TOML 1.1 cases that 3.14's `tomllib` refuses. Every difference those scenarios found is listed below; a separate review with 763 scenarios of its own found the further cases listed under refusals.

Intended differences (a test in `tests/release.rs` pins each, except the refusal, wording and client bullets):

- Where Python raised an exception and printed a traceback, the command prints one `release: ` line; the exit code (1) and the commands run before it are the same. That covers a pyproject that is not TOML or lacks `project`, `name` or `version`, a version that is not a string, a GitHub answer that is not JSON or lacks a key the script read, a value of a type the script could not use, output from `git` or `gh` that is not UTF-8, `git` or `gh` missing, and PyPI unreachable. After a tag is pushed, such a line also names the components left untagged, as every other refusal there does.
- Help and usage errors are worded for `ci-tools release`; their exit codes (0 and 2) and the command lines that reach them are argparse's, and neither runs anything.
- TOML 1.1 syntax in a pyproject (a `\e` escape, a trailing comma in an inline table) is read, as Python 3.15's `tomllib` reads it; under Python 3.14 the script failed on it. `just release` ran the script under the repository's `.python-version`, 3.15.
- A GitHub answer holding `NaN` or `Infinity`, which Python's `json` read and GitHub's API does not send, is refused as not JSON.
- A pyproject `name` that is a TOML date is shown in TOML's form, `{'$__toml_private_datetime': '1979-05-27'}`, where Python showed `datetime.date(1979, 5, 27)`; both refuse it.
- In a refusal, a character outside Latin-1 that Python's `repr` escaped (such as U+2028) is shown as itself, and an argument that is not UTF-8 is shown with U+FFFD where Python showed `\udcff`.
- A component that starts with `-` and a numeric character other than a decimal digit (such as `-²`) is read as a component (exit 1 at the name check) where argparse called it an unknown option (exit 2).
- A pyproject holding a TOML date-time that Python's `datetime` cannot hold (year 0000 or second 60, which TOML allows) is refused with one `release: ` line, as Python's `tomllib` refused it.
- Refusals the port makes where Python read the input, none of them input GitHub or a real pyproject holds: in a pyproject, an integer outside 64 bits, a float that overflows (`1e400`) and nesting past the TOML parser's limit; in a GitHub answer, an integer or exponent out of range (a 400-digit integer, `1e999`), nesting deeper than 128 and a lone surrogate escape. Each prints one `release: ` line and exits 1 before anything is tagged.
- In a refusal message, a float is shown in Rust's form (`0.00001` where Python showed `1e-05`), an integer beyond 64 bits is shown as a float, an object's keys are in alphabetical order rather than insertion order, and a pyproject `name` of `inf` or `nan` is shown as `None`. An exit code, the commands run and stdout are the same.
- A run id beyond 64 bits reaches the jobs endpoint in Rust's float form (`1.18e+21`); `101` and `101.0` in one listing share one jobs read, as they shared a dictionary key in Python.
- The PyPI read uses `ureq`: it honours `ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY` (Python's `urllib` read the `*_proxy` variables and did not apply `ALL_PROXY` to https) and trusts the bundled `webpki` roots rather than the system store or `SSL_CERT_FILE`, so behind a TLS-inspecting proxy PyPI is refused where Python reached it. No other environment value or file is read.
- PyPI's 30-second limit covers the whole request rather than each socket wait.

## `ci-tools app-ci`

Replaces `.github/ci/app_ci.py`: `select <app>`, `gate <app> [<app> ...]` and `mcp-python-matrix`, with the same arguments, environment variables (`GITHUB_EVENT_NAME`, `GITHUB_REF`, `CI_APP_SELECTED`, `CI_PATHS`, `RESULTS`), output lines, messages and exit codes. Each workflow step that ran the script now builds `tools/ci-tools` in a step of its own and runs the binary; a build failure fails the job, and a failed selection or gate fails closed as before. `select crates` lists the crates with module `crates`, the same list `ci-tools orphan-tests` reads, and `orphan-tests` takes the MCP matrix rows from `mcp_python_matrix`, so each has one source. The cases of the script's tests in `tests/test_ci_gates.py` are in `tests/app_ci.rs`, and its workflow wiring tests are in `tests/gate_wiring.rs`.

It replaces the earlier `ci-tools rust-crates` command too, which no workflow called: its `ci-matrix` and `parity` lines are part of `app-ci select crates`. `.github/ci/rust_crates.py` is deleted: the root tests' cases for its `crates()` and `linked()` are in `tests/rust_crates.rs`, and `tests/test_components.py` reads the manifests' `[package.metadata.ci] workflow` keys itself to leave out the crates ci.yml tests.

## `ci-tools select-package`

Replaces `.github/ci/select_package.py` in `ci-package.yml`: the same package name rule, NUL-delimited paths on stdin, `--on-main` tag check and `run=` line. Its CLI cases from `tests/test_ci_gates.py` are in `tests/select_package.rs`. The script is deleted: the cases in `tests/test_boundaries.py` and `tests/test_rust_engine.py` that called its `should_run`, `project_version` and `release_pending` are in `tests/select_package.rs`, and the workflow halves of those cases are in `tests/boundary_workflows.rs` and `tests/rust_workflows.rs`.

Intended differences, for both commands:

- The usage line names `ci-tools app-ci` or `ci-tools select-package` rather than the script's path; the exit code is 2 as before.
- Both read the checkout the binary was built from. `app_ci.py select` read the current folder; every workflow ran it from the checkout's root, which is the same folder.
- Invalid JSON in `RESULTS` is refused with exit 1 as before, with serde_json's message rather than Python's. JSON that Python read and serde_json does not is now refused with exit 1 where Python's gate passed: `NaN`, `Infinity` or `-Infinity`, a lone surrogate escape such as `\ud800`, a number too large for a float such as `1e999`, and arrays or objects nested more than 128 deep. `toJSON(needs)` writes none of them.
- Where Python raised an exception and printed a traceback, the command prints one `ci-tools: <what>: <why>` line and still exits 1: a missing or unreadable pyproject.toml or Cargo.toml, one with no static version, `git tag` failing or listing a tag that is not UTF-8. A manifest that is not TOML is refused with one `ci-tools: <path>: <why>` line, the path relative to the checkout, where `app_ci.py` printed `tomllib`'s message alone; both exit 1.
- A `Cargo.toml` inside a crate that is not a file (a folder of that name, or a link to nothing) is skipped, where `app_ci.py select crates` stopped with a traceback. The crate holding it is still selected.
- A dependency name in `apps/au-accounting/Cargo.toml` holding a control character, such as a line break that would start a new `$GITHUB_OUTPUT` line, is refused with exit 1; `app_ci.py` wrote it out as it was.
- An environment value that is not UTF-8 is read with U+FFFD in place of each bad byte.

The parity run gave both versions 1,536 cases: every command-line case of the scripts' tests in `tests/test_ci_gates.py`, the gate truth table and ci.yml's gate matrix through the command line, the MCP matrix for 45 environment combinations, the usage errors, and every selection and event on the current tree. It compared exit code, stdout and stderr. 1,509 matched byte for byte once the usage line's program name was set aside; the other 27 exit 1 in both with nothing on stdout and differ only in the message (3 `select-package` tracebacks and 24 invalid `RESULTS` values). The harness was a one-off and is not kept. A later run of 601 other cases found the `RESULTS`, nested `Cargo.toml` and manifest path differences above, which those 1,536 cases did not reach.

## `ci-tools orphan-tests`

Replaces `.github/ci/check_orphan_tests.py` and its tests in `tests/test_orphan_tests.py`; the `ci-tools` job in `boundaries.yml` runs it on every change. It reads `orphan_tests_allowed.txt` unchanged, accepts the same workflow grammar, and prints the same problem lines, messages and exit codes. Every case of the Python tests is ported to `tests/orphan_tests.rs` under the same name.

The parity run gave both every fixture of the script's tests (86) and of the crate lister's tests in `tests/test_rust_engine.py` (14, each with and without the umbrella manifest), each as a git checkout, and compared exit code, stdout and stderr byte for byte; on main's tree both also gave the same output. 93 matched exactly; the 7 others were Python tracebacks, listed below.

Intended differences:

- Where Python raised an exception and printed a traceback, the command prints one `ci-tools: <what>: <why>` line and still exits 1. That covers an unreadable or non-UTF-8 file, a missing allow list, workflows folder or umbrella manifest, `git ls-files` failing or listing a path that is not UTF-8, a pyproject that is not TOML, a package.json that is not JSON or whose top level or `scripts` is not an object, pytest settings of another type, and a crate manifest without `[package]` or `name` or with a `[package.metadata.ci]` value of another type (the script wrote a non-string `smoke` into the matrix; the command refuses it).
- Job `needs` that loop, and npm scripts that run themselves, stop after 100 levels with one line, where Python hit its recursion limit.
- `\w` and `\b` follow Rust's Unicode classes, case folding is Rust's lowercase, and a quoted value escapes controls, separators, format and private-use characters but not unassigned code points. Each differs from Python only outside ASCII.
- The MCP matrix rows (`needs.changes.outputs.python-matrix`) are the scheduled rows of `app-ci mcp-python-matrix`, the widest that matrix gets, read from the same function.

## The aggregate gate check

The gate jobs run the released `release-policy check-gates` from `ryanduguid/release-policy`, pinned in each workflow by version and by the SHA-256 of its `x86_64-unknown-linux-musl` archive, in place of the copied `.github/ci/check_gates.py`. The job verifies the archive against the pinned digest before extracting it. `tests/gate_wiring.rs` checks that every gate job runs it on its own workflow, needs every other job and keeps `if: always()`, that every gate verifies the archive with the same commands before running it, and that every workflow copy of the pin agrees. Because the command reads every base workflow on a pull request, a workflow it cannot read, or a job name that is only an expression, would pass its own pull request and then fail the gates of every later one, including the fix, which would then have to merge past the required checks; `tests/gate_wiring.rs` refuses both on the pull request that adds them. The command's own tests live in that repository. Its reader accepts a `# removed-jobs:` declaration only at the start of a line, so the 2 indented declarations in `ci.yml` and `boundaries.yml` moved to the start of their lines; the script had read them with indentation.

## Ported static root tests

`tests/ato_page_builder.rs`, `tests/notice_packaging.rs`, `tests/rate_records_copy.rs`, `tests/root_docs.rs` and `tests/rust_engine.rs` replace `tests/test_ato_page_builder.py`, `tests/test_release_checks.py`, `tests/test_rate_records_copy.py`, `tests/test_root_docs.py` and `tests/test_rust_engine.py`, reusing `ci-tools`'s existing `serde_json`, `sha2`, `toml` and `regex` dependencies with zero new `Cargo.lock` entries. `tests/test_components.py` stays in Python because it dispatches Python component `pytest` suites and is referenced by `app-ci select`.

## Helpers still in other languages

No Python helper is left in `.github/ci`. The shell, PowerShell and Node helpers stay in those languages: they test the install steps users run and load the WebAssembly build in Node.
