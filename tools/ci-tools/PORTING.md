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

## Helpers still in Python

| Helper | Why it stays for now |
|---|---|
| `release.py` | No constraint; next to port, as `ci-tools release`. |
| `check_orphan_tests.py` | No constraint; ported after `app_ci.py`, which it imports. |
| `check_gates.py` | No constraint; planned as one shared gate command for this and other repositories, then used here. |
| `rust_crates.py` | An open pull request changes it; ported after that merges. |
| `select_package.py` | An open pull request changes its tests and callers; ported after that merges. |
| `app_ci.py` | An open pull request changes its callers; ported after that merges. |
| `calculators_wheel.py` | Kept as recorded in its docstring: the PyPI publishing job runs only standard-library code. A port changes that job's trust boundary; the owner decides. |

The shell, PowerShell and Node helpers stay in those languages: they test the install steps users run and load the WebAssembly build in Node.
