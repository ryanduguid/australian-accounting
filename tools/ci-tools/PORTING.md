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

## `ci-tools release`

Replaces `.github/ci/release.py`; `just release` runs it with `cargo run --locked --quiet -- release` from this directory. It runs the same checks in the same order, runs the same `git` and `gh` commands with the same arguments (each as an argument vector, never through a shell), reads the same PyPI page, polls and waits as often and as long, and prints the same stdout lines and `release: ` refusal lines. Exit codes are unchanged: 0 released (or, with `--dry-run`, would be), 1 a refusal, 2 a usage error. Like the script, it reads every file it checks from `main`'s head commit through `git show`, so the state of the working tree does not matter.

The command line is read as Python 3.14's and 3.15's argparse read it: `--dry-run` before or after the components but not between them, its abbreviations (`--d`, `--dry`), `--` before components that start with `-`, arguments that start with `-` and a digit (or `-.` and a digit) or hold a space as components, `-h`, `--help`, their abbreviations and `-h` followed by other letters as help, and the same refusals (`--dry-run=…`, `-h=…`, `-h-…`, `--=…`, unknown options, components after `--dry-run`), each at the same point in the command line.

The parity run gave both the same scenarios through fake `git` and `gh` on PATH, with PyPI's answer and the clock taken from the scenario, and compared exit code, stdout, stderr and the order of every `git`, `gh`, PyPI and sleep call. Each of 2,103 runs (about 180 scenarios on 4 command lines each, plus argument lists) was compared under Python 3.15 and again under 3.14. Under 3.15, 516 matched exactly, 140 were an exception that became one `release: ` line with the same calls and stdout, 526 were help, 509 were usage errors (both exit 2, nothing run), 401 were argument lists read the same way, and 11 differed in a way listed below (4 `NaN`, 4 TOML date, 3 arguments). Under 3.14 the counts are the same except 508 matched and 19 differed: the 11, and 8 TOML 1.1 cases that 3.14's `tomllib` refuses. Every difference those scenarios found is listed below; a separate review with 763 scenarios of its own found the further cases listed under refusals.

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

## Helpers still in Python

| Helper | Why it stays for now |
|---|---|
| `check_orphan_tests.py` | No constraint; ported after `app_ci.py`, which it imports. |
| `check_gates.py` | No constraint; planned as one shared gate command for this and other repositories, then used here. |
| `rust_crates.py` | An open pull request changes it; ported after that merges. |
| `select_package.py` | An open pull request changes its tests and callers; ported after that merges. |
| `app_ci.py` | An open pull request changes its callers; ported after that merges. |
| `calculators_wheel.py` | Kept as recorded in its docstring: the PyPI publishing job runs only standard-library code. A port changes that job's trust boundary; the owner decides. |

The shell, PowerShell and Node helpers stay in those languages: they test the install steps users run and load the WebAssembly build in Node.
