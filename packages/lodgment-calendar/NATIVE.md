# Native calendar command

The Rust engine provides the recorded 2026-27 lodgment program through JSON. It
preserves missing facts, source wording, separate payment rows, uncertain concessions
and incomplete holiday coverage. It contacts no service and performs no lodgment.
Confirm each client's dates with the ATO and obtain human review.

This is the 1.0.3 native release and the final one on PyPI. Python 0.2.0 remains available for the existing
MCP consumer until its native replacement is qualified. The native command and library
do not start Python. Published compatibility records and Python release routing still
describe the Python interface. The native MCP candidate links this crate. Rust owns the
rules from MCP cutover; until then the Python source stays for the supported release and
rollback, and the oracle below binds this crate to its results.

## Release

The `lodgment-calendar/v1.0.3` tag selects the native workflow. Its version
must match `VERSION`, `Cargo.toml`, `Cargo.lock` and the first heading in
`RELEASE_NOTES.md`. Check the live ATO sources before preparing the release.
[Source checks](RELEASING.md)

On the approved release commit at the head of `main`, confirm that release
immutability is enabled, the tag and GitHub release names are unused, and every
required check in the workflow's `native` job has passed for that commit.
Push the annotated tag after approval. Release Policy builds, tests and
attests the native archives before publishing them. The `just release`
recipe serves the Python release.

## Build and call

From this directory:

```sh
cargo build --locked --release
./target/release/lodgment-calendar due-dates < request.json
```

The request is one JSON object, for example:

```json
{
  "obligation": "bas",
  "entity_type": "company",
  "financial_year": "2026-27",
  "channel": "bas_agent",
  "reporting_cycle": "quarterly",
  "facts": {
    "consolidated_head_company": false,
    "lodges_electronically": true,
    "previous_statement_lodged_electronically": true,
    "includes_monthly_payg_obligation": false
  }
}
```

Use the obligation, entity, year, channel, cycle and 20 fact names documented in
[README.md](README.md). `facts` is an object of booleans or null; omitted facts and a
null or omitted `facts` object remain unknown. Unknown request or fact fields are
refused. Dates must be real dates written exactly as `YYYY-MM-DD`, within years
0001 to 9999. `extra_holidays` is an object mapping up to 50 date strings to printable
holiday names of at most 120 Unicode characters. `holidays_complete_until` is a date
string or null. Adding holidays alone does not extend coverage.

The command accepts at most 8 MiB of UTF-8 JSON on stdin and refuses duplicate object
keys. Success writes one result
to stdout and exits 0. Invalid input writes an error to stderr and exits 2. Help,
version and API help are available through `--help`, `--version` and `--api-help`.

Rust callers use `lodgment_calendar::api::evaluate("due-dates", &request)`, which
returns `Result<serde_json::Value, String>`. `holidays::roll` provides the JSON
equivalent of the original holiday helper for callers that need its skipped days
and unresolved reason. It takes `day`, optional replacement `holidays` and optional
`covers_to`; the replacement mapping does not imply complete coverage.

The output retains every field documented in README.md. `engine_version` identifies
the native crate. The rule data and [23 December 2026 source check](docs/primary-source-review-2026-10-20.md#source-check-23-december-2026)
match the Python source in this repository.

## Export an iCalendar file

Pass the complete `due-dates` result to `lodgment_calendar::api::to_ics(&result, "H1")`.
The returned `CalendarExport` owns the optional calendar text in `ics` and
borrows unresolved rows from the result in `unknown`. Use an empty string for
the default scope. The exporter formats the dates already in the result.
It does not recalculate them or check their source.

The `to-ics` command takes an object with a `result` field and an optional text
`uid_scope`. With `jq` installed, the following example keeps the export for review
and writes a calendar only if at least one date is known.

```sh
(
    set -eu
    dir=$(mktemp -d ./calendar.XXXXXXXX)
    echo "Review the files in $dir"
    command=./target/release/lodgment-calendar
    "$command" due-dates < request.json > "$dir/dates.json"
    jq '{result: ., uid_scope: "H1"}' "$dir/dates.json" | "$command" to-ics > "$dir/export.json"
    jq '.unknown' "$dir/export.json"
    if jq -e '.ics != null' "$dir/export.json" >/dev/null; then
        jq -bj '.ics' "$dir/export.json" > "$dir/due-dates.ics"
    fi
)
```

Each determined date gets an all-day event. Check `unknown` for every unresolved
row, including those with a nominal date. If all rows are unresolved, `ics` is
`null`. Save the decoded text as UTF-8 without adding or converting line endings.

Choose a stable, distinct scope for each calendar owner. The scope affects the
event identifier and stays out of the calendar text. An event keeps its identifier
when the date moves. Check for stale or duplicate events after importing a revision
because calendar programs handle updates differently.

## BAS preparation checklist

`bas-checklist` lists what to prepare for one monthly or quarterly BAS in the 2026-27
program year: the labels that apply, the checks to make against the records before
lodging, the records to keep and the period's due date from `due-dates`. Each item cites
the ATO page or Act section it comes from, that page's last-updated date and the date it
was read (30 November 2026). It is native only; the Python library has no equivalent.

```sh
./target/release/lodgment-calendar bas-checklist < request.json
./target/release/lodgment-calendar bas-checklist --text < request.json
```

```json
{
  "period_end": "2026-12-31",
  "reporting_cycle": "quarterly",
  "accounting_basis": "accruals",
  "gst_reporting_method": "full",
  "obligations": ["payg_withholding", "payg_instalments", "fuel_tax_credits"],
  "payg_instalment_method": "rate",
  "entity_type": "trust",
  "channel": "tax_agent",
  "facts": {"lodges_electronically": true, "previous_statement_lodged_electronically": true,
            "includes_monthly_payg_obligation": false}
}
```

| Field | Values |
| --- | --- |
| `period_end` | The last day of a month (monthly) or of a quarter (quarterly), 31 July 2026 to 30 June 2027 |
| `reporting_cycle` | `monthly` or `quarterly` |
| `accounting_basis` | `cash` or `accruals` |
| `gst_reporting_method` | `simpler_bas` or `full` |
| `obligations` | Any of `payg_withholding`, `payg_instalments`, `fbt_instalments`, `fuel_tax_credits`, `wine_equalisation_tax` and `luxury_car_tax`; `[]` for GST alone |
| `payg_instalment_method` | `amount` or `rate`, with `payg_instalments` only |
| `entity_type`, `channel`, `facts` | As for `due-dates`; they settle the due date |

GST registration is assumed: an activity statement without GST is an instalment
activity statement, which this command does not cover. The output (schema
`bas-checklist/1`) holds the normalised `request`, the `due-dates` `period` id, the
period's `due_dates` rows, the `weekend_and_holiday_rule` with its sources, the ordered
`items` (`id`, `obligation`, `step`, `labels`, `text`, `source`), `not_covered`,
`privacy` and `warnings`. Obligations come out in the order above whatever order they
are given in.

It refuses, naming the reason: annual GST reporting and GST instalments; PAYG or FBT
instalments on a monthly BAS; a `period_end` that is not a month or quarter end in the
2026-27 program year; an obligation listed twice or not in the list; an instalment
method without instalments; and any field it does not know. It asks for and stores no
client name, ABN, TFN or figure, and it takes, computes and checks no amount.

| Items | Source (page updated) |
| --- | --- |
| Simpler BAS and full reporting labels | ATO, GST reporting methods (15 April 2021) |
| Calculation worksheet or accounts method | ATO, Choose a method to complete your full BAS (14 September 2026) |
| Cash and accruals timing | ATO, Identify your accounting basis (14 September 2026) |
| 1A and 1B checks | ATO, Step 5: Summary (9 September 2026) |
| Checks before lodging, record keeping | ATO, Step 6: Check (9 September 2026) |
| W1 to W5, 4 | ATO, Pay as you go (PAYG) withholding (1 May 2025) |
| T1 to T11, 5A, 5B | ATO, PAYG instalments – how to complete your activity statement (9 January 2023) |
| F1 to F4, 6A, 6B | ATO, Fringe benefits tax (FBT) instalment (1 May 2025) |
| 7C, 7D and their timing | ATO, How to complete your activity statement labels, fuel tax credits (1 May 2025) |
| 1C, 1D | ATO, Wine equalisation tax (WET) (1 May 2025) |
| 1E, 1F | ATO, Luxury car tax (LCT) (1 May 2025) |
| Tax invoice held before claiming 1B, for purchases over $82.50 including GST | A New Tax System (Goods and Services Tax) Act 1999 sections 29-10(3) and 29-80(1) (the $75 regulation amount is $82.50 including GST: ATO, When you can claim a GST credit, 14 September 2026) |
| Weekend and public holiday rule | ATO, Lodgment and payment dates on weekends or public holidays (1 July 2026); Taxation Administration Act 1953 Schedule 1 section 388-52 (lodging) and section 8AAZMB (paying), with 'business day' as defined in section 8AAZMB(2) and Income Tax Assessment Act 1997 section 995-1(1) |

## Verification

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

The original 150 Python tests passed before capture. Native tests compare 65 targeted
results or refusals, 13 additional refusal cases and SHA-256 digests of 17,006 complete results over the original
seeded fact samples, targeted fact/calendar combinations and FBT returns. The tests verify
the current engine version and source check date before restoring the recorded values
for comparison. See [oracle provenance](tests/fixtures/README.md) for
representation adaptations and source bindings. Additional native checks cover JSON
types, field names, real dates, Unicode holiday names, input bounds and process output.

The Rust crate CI matrix includes this crate. The existing Python checks continue to cover the current MCP dependency. CI builds
short-lived test executables on Linux, Windows and macOS. The release workflow publishes the release.
