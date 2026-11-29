# Porting notes: ci-tools

`ci-tools` holds Rust commands that replace the Python helpers in `.github/ci`. Each command keeps its helper's output lines and exit codes.

## `ci-tools rate-expiry`

Replaces `.github/ci/check_rate_expiry.py`; `rate-expiry.yml` runs it weekly with `cargo run --locked --quiet -- rate-expiry` from this directory.

- Same flags (`--today YYYY-MM-DD`, `--table business-days|gic|holidays`), same table order (business days, GIC, holidays), same stdout lines word for word, and the same exit codes: 0 when every table checked has 28 days or more left, 1 when one has fewer or a table cannot be read, 2 for a usage error.
- The repository root is two levels above this crate's manifest, as the Python check took it from its own path.
- The parity run compared both on the repository's tables for every third day from 1 September 2026 to 31 January 2028, each table alone and all 3 together, on edited and broken tables and on usage errors: the same stdout and exit code in every run.

Intended differences:

- A refusal prints one `ci-tools: <table>: <reason>` line on stderr instead of a Python traceback, and a usage error words its own message; the exit codes do not change.
- `--today` takes only `YYYY-MM-DD`. Python's `date.fromisoformat` also took forms such as `20261231`; the workflow passes no date.
- Python parsed `holidays.py` and took the first top-level `COVERS_TO = date(...)` assignment. The Rust command reads lines: the first line that starts with `COVERS_TO =` and calls `date(...)` with positional arguments, followed by nothing, a comment or `;`. A call split over several lines is not found, so the check fails rather than passing. A matching line inside a string at column 0 would be read; the table has none.
- No argument abbreviations (`--tab` for `--table`).
