# Payday Super timing

```
+----------------------------------------------------------------------+
|                         Payday Super timing                          |
+----------------------------------------------------------------------+
|              SG charge and due dates since 1 July 2026               |
+----------------------------------+-----------------------------------+
| DR  what it gives you            | CR  what it needs                 |
+----------------------------------+-----------------------------------+
| due date per payday event        | payroll export CSV                |
| notional earnings and uplift     | fund receipt dates                |
| audit trail per employee         | national holiday calendar         |
+----------------------------------+-----------------------------------+
```

![payday-super-checker, Australian Payday Super](assets/banner.svg)

<div align="center">

[tests](https://github.com/ryanduguid/australian-accounting/actions/workflows/ci.yml)<br>
[License: AGPL-3.0-or-later](LICENSE)
[Rust](https://www.rust-lang.org/)

</div>

Payday Super Checker 1.0.2 is a standalone Rust binary, command `payday-super-check`.
It replaces the Python `payday-super-checker` 0.2.2 package and its `paydaysuper` import API.

Check Australian super contributions against the payday-super deadlines and
produce an experimental SG-charge estimate for lines that the supplied facts
establish as late.

Since 1 July 2026, super is generally due within 7 business days of each payday
instead of quarterly. A missed deadline can create an SG shortfall, notional
earnings and administrative uplift; the ATO makes the assessment. This tool
reviews a CSV from payroll, clearing-house and fund records. Versions 0.1.7 and later refuse or mark `UNKNOWN` where the supported checks
cannot establish the result. Version 0.1.6 assumes full receipt when a
fund-receipt date has neither `matched_amount` nor `remitted_amount`; its caveat
discloses that assumption. Supply and reconcile the receipt amount before relying
on an `ON_TIME` result. See [release status](#release-status-and-examples).

The `australian-accounting` repository contains the maintained source. The Rust
binary keeps the `payday-super-check` command. It replaces the `paydaysuper`
import package with [subcommands that read JSON from stdin](#json-api).
The final PyPI release, 1.0.2, installs the Rust command. Python checker 0.2.3
and earlier stay on PyPI for exact pins.

Built by Ryan Duguid, a provisional member of Chartered Accountants ANZ.

No-install explainer: [When is payday super actually due](https://duguid.com.au/tools/payday-super/). From an AI coding agent, run the same engine through [aus-accounting-mcp](https://duguid.com.au/tools/australian-tax-ai-agents/).

Citation: [`CITATION.cff`](CITATION.cff).

> **Known issues in 0.2.3 (23 December 2026).** For paydays in 3 ranges, Python checker 0.2.3 can
> return `LATE` or `UNPAID` when the law does not settle whether a day is a business day.
> The [hosted connector](https://duguid.com.au/works-with/claude/#quickstart) at
> `https://duguid.com.au/mcp` and Rust checkers from 1.0.1 return `UNKNOWN` instead.
>
> | Unsettled day | Paydays affected | First contribution to a fund (20 business days) |
> |---|---|---|
> | 28 September 2026 | 16 to 27 September | 28 August to 27 September |
> | 3 November 2026 | 23 October to 2 November | 6 October to 2 November |
> | 24 and 31 December 2026 | 15 to 30 December | 26 November to 30 December |
>
> Invented examples: for payday 16 September with fund receipt on 29 September, and payday
> 21 December with fund receipt on 5 January, 0.2.3 says `LATE` and the hosted connector says
> `UNKNOWN`. A contribution received well after the due date 0.2.3 gives can still be late.
>
> - Treat a `LATE` or `UNPAID` verdict for a payday in the table as unresolved. Recheck it
>   with the hosted connector, using an invented amount. Do this too if you have already
>   acted on a verdict for an August to November payday.
> - For paydays from 15 to 30 December (from 26 November for a first contribution), plan for the fund to receive super by the due date
>   0.2.3 gives. It is the earliest possible due date.
>
> The interest table in 0.2.3 ends on 31 December 2026. If a row's interest runs into
> January 2027, it keeps its verdict and days late but gets no charge estimate. Rust checkers
> from 1.0.1 have the January to March 2027 rate. The 0.2.3 row's note says the ATO has
> published no rate. That is out of date: the ATO's
> [rate for January to March 2027](https://www.ato.gov.au/tax-rates-and-codes/general-interest-charge-rates)
> is 11.93%. `--allow-stale-gic` uses the old 11.51% rate instead.

## Release status and examples

This documentation describes Rust checker 1.0.2. The [changelog](CHANGELOG.md)
records where its results differ from Python checker 0.2.2. See the
[release notes](RELEASE_NOTES.md) for the receipt amount migration and workbook
corrections. Check
[PyPI](https://pypi.org/project/payday-super-checker/) and
[GitHub releases](https://github.com/ryanduguid/australian-accounting/releases)
for available distributions.

`aus-accounting-mcp` 0.2.12 pins checker 0.1.9, 0.2.10 and 0.2.11 pin 0.1.8, 0.2.5 to 0.2.9 pin 0.1.7, and 0.2.4 pins 0.1.6,
which assumes full receipt as described above. In this checkout the Rust MCP
server links checker 1.0.2. The Python MCP server pins checker 0.2.3 from PyPI.
Check the installed engine version when comparing CLI and MCP results.

The quick trial below pins release 0.2.3. The historical public evaluation
stays pinned to 0.1.3. Neither is a claim about the latest release.
Evidence packs are available from checker 0.1.4; 0.1.5 adds exported join warnings.
The frozen PyPI 0.1.6 description still links release 0.1.4 and calls evidence
packs unreleased, and the frozen 0.1.7 description still pins this quick trial
to 0.1.4. Editing this README does not change that published metadata.
The [22 September verification](docs/release-parity-review-2026-09-22.md) records
the package, MCP and workbook results separately.

The [receipt amount evaluation](evaluation/receipt_amount/README.md) records what
0.1.7 does when a fund-receipt date has no amount, a part amount or only a
remitted amount, and how it refuses a payday before 1 July 2026.

The [OpenAccountants handoff](docs/openaccountants-handoff.md) runs a fabricated
quarterly remittance through the OpenAccountants Payday Super working paper and 0.1.7,
which agree that all 7 of its 2026-27 paydays are late.

## Try one contribution without cloning

With [uv](https://docs.astral.sh/uv/) installed, [download the synthetic CSV](https://duguid.com.au/assets/examples/payday/timely_remittance_no_receipt.csv) as `timely_remittance_no_receipt.csv`. Open a terminal in that folder and run:

```bash
uvx --from payday-super-checker==0.2.3 payday-super-check timely_remittance_no_receipt.csv --as-at 2026-08-20 --confirm-remittance-only -o payday-report.csv
```

The pinned PyPI package writes `payday-report.csv` in that folder, replacing that file if it exists. Expected result: one `AT_RISK` contribution, due `2026-08-17`, with exit 0. The $120 contribution was remitted on 14 August, but no fund receipt is recorded as at 20 August.

`--confirm-remittance-only` acknowledges that gap; it does not prove timely receipt. Omit the flag to get the same verdict with exit 2 and a request to resolve or acknowledge the missing evidence. Obtain fund receipt evidence before closing the exception.

The [recorded public evaluation](https://duguid.com.au/evaluate/payday-super-evidence/) uses release 0.1.3 and preserves its original commands and expected exit codes. This quick trial uses release 0.2.3.

## Quick proof

[![Fabricated Payday Super review](assets/quick-proof.svg)](assets/quick-proof.md)

The card comes from the fabricated sample and links to the complete console transcript. Re-run the sample and confirm that the committed transcript is current:

```bash
cargo test --locked --test quick_proof
```

`cargo run --example render_quick_proof` rewrites both proof files.

## Excel workbook

No command line? [`workbooks/payday-super-checker.xlsx`](workbooks/payday-super-checker.xlsx)
implements the 0.2.2 review in ordinary worksheet formulas: paste the canonical
contributions register, set the as-at date and read the deadline, verdict,
shortfall, notional earnings and SG charge estimate range per line, with the
0.2.2 checker's UNKNOWN outcomes preserved. The tagged 0.1.6 workbook
still assumes full receipt without an amount and extrapolates beyond its GIC
table, unlike the 0.1.6 CLI default. Use the version-specific limits in
[workbooks/README.md](workbooks/README.md). It is macro-free, needs desktop Excel for
Microsoft 365 or Excel 2024, and is held to this engine's answer by the
repository's `tests/test_payday_workbook.py`. See [workbooks/README.md](workbooks/README.md).

## Build and check

Install Rust with rustup, clone the repository, then run from this directory:

```sh
cargo build --locked --release
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The toolchain is pinned in `rust-toolchain.toml`. The executable is
`target/release/payday-super-check` (`.exe` on Windows); add that directory to
PATH or copy the executable to a directory on PATH. No Python runtime is needed.
The calendar, the GIC and super rate tables and the vendor profiles are compiled
into the binary and nothing is fetched at run time.

**Upgrade notice for the Python package.** `payday-super-checker` 0.1.3 to 0.2.2 treat Employment Hero's Beam status Reconciled as sent to the fund, which writes a remittance date for money Beam has cleared but not yet sent. Version 0.2.3 on PyPI corrects this and changes no other check; it needs Python 3.14 or later. Upgrade, and re-run any review of an Employment Hero export that contains Reconciled rows.

`--version` prints `payday-super-check 1.0.2`.
`pip install payday-super-checker==1.0.2` installs this command from
the final PyPI release. Keep the `==1.0.2`: on a platform without a wheel, a plain
`pip install payday-super-checker` can install an old Python version without a warning.
Pin `payday-super-checker==0.2.3` for the Python package. Use the synthetic CSV
above for a first run before preparing your own input.

## Before you run

Gather these facts first. The 0.2.2 checks can refuse or mark `UNKNOWN`
when required evidence is missing. The published receipt-amount exception is
described under [release status](#release-status-and-examples).

| Fact | Where it comes from | Why |
| --- | --- | --- |
| Payroll export | Your payroll system | The payday (the day you actually paid the wages) and the operator-determined SG amount per employee. Apply regulations 11 and 12 and filter out salary sacrifice before supplying the amount |
| Super payment export | Your payroll or clearing-house portal | The day you sent the money. This is the `remitted` date; on its own it can only give `AT_RISK` |
| Fund receipt dates | Your clearing house's per-contribution settlement or status report, or the fund's own contribution history | The law tests receipt by the fund. The supported export profiles do not establish this date. Add separate receipt evidence before treating any verdict as final |
| Holidays coverage | The bundled calendar, complete through 31 August 2027 | Deadlines past that horizon fail closed until you supply later official dates in a reviewed `--holidays-override` file with `verified_until` |

## Use

Review the remittance-versus-fund-receipt boundary with the
[fabricated Payday Super evidence evaluation](evaluation/payday_super_evidence/README.md).

Start with the sample that has no transition-period contributions. This
command runs to a verdict with no confirmation flags:

```bash
payday-super-check examples/sample_payrun_no_transition.csv --as-at 2026-09-10
```

```
payday-super-checker: 7 contribution lines, as at 2026-09-10

  ON_TIME: 3  AT_RISK: 1  LATE: 1  UNPAID: 1  UNKNOWN: 0  SKIPPED: 1

Lines with exposure (experimental estimates, largest first):
  row 5  QE day 2026-08-06  due 2026-08-17  UNPAID, 24 days late to as-at date (nothing applied to this payday)
      shortfall $780.00  notional earnings $5.88  experimental SG charge estimate $785.88 - $1257.41
  row 3  QE day 2026-08-06  due 2026-08-17  LATE, 17 days late to fund receipt
      super $540.00 (received, so the shortfall is nil)  notional earnings $2.88  experimental SG charge estimate $2.88 - $4.61

  Total across 2 line(s): shortfall $780.00, notional earnings $8.76,
  experimental estimated SG charge $788.76 - $1262.02.
```

The second sample, `examples/sample_payrun.csv`, contains contributions from
the 1 to 28 July 2026 transition period, and running it the same way stops
before writing a verdict:

```bash
payday-super-check examples/sample_payrun.csv --as-at 2026-08-10
```

That stop is the tool working as designed. LCR 2026/1 applies 1 to 28 July 2026
contributions first to any employee shortfall for the quarter ended 30 June
2026, and this file cannot calculate those old-regime balances. The tool asks
for `--confirm-transition-allocation`. Do not copy that flag mechanically:
use it only after you have reconciled every affected employee. The
confirmation is recorded in the report.

```bash
payday-super-check examples/sample_payrun.csv --as-at 2026-08-10 --confirm-transition-allocation
```

```
payday-super-checker: 10 contribution lines, as at 2026-08-10

  ON_TIME: 5  AT_RISK: 1  LATE: 2  UNPAID: 1  UNKNOWN: 0  SKIPPED: 1

Lines with exposure (experimental estimates, largest first):
  row 5  QE day 2026-07-09  due 2026-07-20  UNPAID, 21 days late to as-at date (nothing applied to this payday)
      shortfall $780.00  notional earnings $5.15  experimental SG charge estimate $785.15 - $1256.24
      note: the deadline passed on 2026-07-20 and no remittance or fund-receipt date is recorded...
  row 3  QE day 2026-07-09  due 2026-07-20  LATE, 15 days late to fund receipt
      super $540.00 (received, so the shortfall is nil)  notional earnings $2.54  experimental SG charge estimate $2.54 - $4.07

  Total across 3 line(s): shortfall $780.00, notional earnings $8.07,
  experimental estimated SG charge $788.07 - $1260.92.
```

Both output blocks above are abridged: the real runs list every exposed line and then a page
of assumptions. The console deliberately identifies an exposed record by its input row
rather than its employee identifier, so redirected output does not place payroll
identifiers in process logs. Use that row number to find the full record in
`report.csv`.

Full detail goes to `report.csv`: due date, which deadline rule applied, days late, the final shortfall after any offset, notional earnings, best and worst case uplift, and every warning that applies to that line.

### The remittance-versus-fund-receipt boundary

`examples/sample_remittance_only.csv` isolates the missing fund receipt date
in the supported export profiles. Every line in it was remitted on or before its own
deadline, and every `fund_received_date` is blank, as in the supported
vendor imports. Nothing in the file is late, and nothing in it can
be proved on time:

```bash
payday-super-check examples/sample_remittance_only.csv --as-at 2026-09-10
```

```
payday-super-checker: 4 contribution lines, as at 2026-09-10

  ON_TIME: 0  AT_RISK: 4  LATE: 0  UNPAID: 0  UNKNOWN: 0  SKIPPED: 0

This file cannot produce ON_TIME: no in-scope positive row has a fund-receipt date on or before the as-at date. Fill fund_received_date from the clearing house or fund, then rerun. To accept remittance-only AT_RISK results after that gap is understood, pass --confirm-remittance-only. No payroll payment, lodgment or accounting decision is made by this tool.

4 line(s) remitted by the deadline but with no fund-receipt date. The statutory timing test turns on receipt by the fund, not the day you paid, and clearing-house transit time is the employer's risk.
```

That run exits 2. There is no exposure in the file and no deadline the
calendar could not decide, so the missing receipt date is the only thing
holding the run above zero. Confirming that you accept a remittance-only
review exits 0 and leaves every verdict where it was:

```bash
payday-super-check examples/sample_remittance_only.csv --as-at 2026-09-10 --confirm-remittance-only
```

```
payday-super-checker: 4 contribution lines, as at 2026-09-10

  ON_TIME: 0  AT_RISK: 4  LATE: 0  UNPAID: 0  UNKNOWN: 0  SKIPPED: 0

Operator confirmed remittance-only review: no in-scope positive row has a fund-receipt date on or before the as-at date, so this file cannot produce ON_TIME. The confirmation is recorded; fill fund_received_date from the clearing house or fund before treating a verdict as final.

4 line(s) remitted by the deadline but with no fund-receipt date. The statutory timing test turns on receipt by the fund, not the day you paid, and clearing-house transit time is the employer's risk.
```

Both blocks are abridged in the same way as the 2 above: the real runs also
print the assumptions page. The flag records that you understand the gap. It
does not turn `AT_RISK` into `ON_TIME`, because paying on time is not the
statutory test. Fill `fund_received_date` from your clearing house or fund and
rerun before treating any verdict here as final.

### A contribution the fund returned

A returned amount is not a contribution (SIS Regulations reg 7.07G(4); LCR 2026/2
paragraphs 24 and 25), and the deadline does not restart on a rejection. Two inputs
say so. This Rust checker reads both. The Excel workbook reads `returned_by_fund` and an
Events sheet in the `--events` columns, leaves every line they touch `UNKNOWN` and
sends you here to decide it. Aus Accounting MCP links the published Python package,
which reads neither, so the server refuses a contribution marked `returned_by_fund`
instead of reading its receipt as kept.

**`returned_by_fund=yes` on a row** says some or all of the contribution came back
and nothing yet says what. The line is `UNKNOWN`, exits 2, carries no exposure and
is never `ON_TIME` or `LATE`. `import` writes this column when Employment Hero's
Beam status is 'Sent to fund with refund', which does not say which contributions
came back. The column appears only when a row needs it.

**`--events events.csv`** gives the dated, amount-specific facts, one per row:

```csv
employee_id,payment_date,event,event_date,amount,receipt_date,notified_date
E1,2026-08-06,returned,2026-08-12,40.00,2026-08-10,2026-08-13
E1,2026-08-06,received,2026-08-14,40.00,,
E1,2026-08-06,allocated,2026-08-11,80.00,2026-08-10,
E1,2026-08-06,allocated,2026-08-14,40.00,2026-08-14,
```

| Column | Meaning |
| --- | --- |
| `employee_id`, `payment_date` | The contribution row, matched exactly. An event matching no row, or several, is refused |
| `event` | `returned`; `received` for a fund receipt beyond the row's own `fund_received_date`; or `allocated` for the fund's record that it allocated the amount |
| `event_date` | The day the fund returned, received or allocated the amount |
| `amount` | The amount, more than nil |
| `receipt_date` | On `returned`: the receipt it came out of. Blank only when no receipt is recorded on or before the return. On `allocated`: the receipt it allocates, always required |
| `notified_date` | On `returned`, optional: the day the employer was told, usually from the fund's error message (CTER) |

The checker walks the kept receipts in date order against the original deadline:

| What the events show | Verdict |
| --- | --- |
| Kept receipts cover the SG amount and are allocated, all received and allocated on time | `ON_TIME` |
| Kept receipts cover the SG amount and are allocated, some received after the deadline | `LATE`, with the estimate on the amount not on time |
| A counted receipt on a line with a return has no `allocated` event covering it by the as-at date | `UNKNOWN`, exit 2, no exposure, whatever the as-at date. A caveat names the receipt to evidence |
| A timely receipt is allocated only after its deadline | `UNKNOWN` between `LATE` and `ON_TIME`: the date it became able to be allocated is not shown |
| A late receipt before `--assessment-date` is allocated only on or after that date | `UNKNOWN` between `UNPAID` and `LATE`, with the final shortfall and estimates withheld, because the s 18D reduction is not shown |
| Kept receipts do not cover the SG amount, before or after the deadline | `UNKNOWN`, exit 2, no exposure. After the deadline, a caveat states the s 18C base shortfall that applies if the events are complete |
| A return came more than 3 business days after the receipt it names | `UNKNOWN`, exit 2, no exposure: it is not shown to be a rejection or a refund under reg 7.07G(3), so confirm it with the fund |
| A later receipt falls inside 20 business days, but the fund kept part of the first contribution | `UNKNOWN` between `LATE` and `ON_TIME` |

A receipt shows that money arrived, not that the fund could allocate it, and the
employer may not see when that happens (LCR 2026/2 paragraphs 19 and 20). So on a
line with a return, only the fund's own record of allocation decides it. An
`allocated` event is refused without a matching kept receipt, before that receipt
or above what the fund kept of it. It is also refused as a repeat of an entry with
the same receipt, date and amount: consolidate genuine equal allocations into one row
with their total. Unequal same-day entries add up, with a caveat asking you to check
them.
A line with no return event keeps its existing reading and needs no `allocated` event.

Only the first kept contribution has the 20 business days. A wholly returned attempt
was never made, so its resubmission can be that first contribution, still counted
from the QE day. Late notification changes no date or figure: it adds a caveat and,
for QE days to 30 June 2027, points to the ATO's compliance approach (PCG 2026/1).

To prevent double counting, the check refuses a resubmission without the return it
replaces, kept receipts above `sg_amount`, returns above the receipt they name, a
repeated receipt date and a repeated return. The ordered trail appears in the caveats
of `report.csv`, so `evidence-pack` carries it. A resubmission with no fund receipt
yet has no event: the line stays `UNKNOWN` until the fund receipt is evidenced. See
[LIMITATIONS.md](LIMITATIONS.md#psc-3-returned-contributions-rest-on-the-rows-and-events-you-supply)
and the [source record](docs/primary-source-review-2026-10-31.md).

### What stands behind a receipt

Three optional columns record what you know about a contribution: `receipt_evidence`,
`mvr_status` and `fund_error_ref` (the table under [Input columns](#input-columns)).
They never change a verdict, a figure or the exit code, and the report keeps its 18
columns. The report's `notes` and `caveats` columns list them for the row, so
`evidence-pack` carries them in its `report.csv` and `exceptions.json`;
`practitioner-review.md` repeats the caveats of rows not `ON_TIME`, never notes. The
JSON `assess` subcommand takes and returns them on a line.

- A fund error reference adds a caveat: a fund that rejects a contribution must send
  an error message saying why, and a rejected amount is not a contribution. The
  reference alone does not say an amount came back; if one did, record it with
  `returned_by_fund` or `--events`. Enter only the message's reference: the
  caveat copies it into the report and the evidence pack, so a pasted description
  could carry a member's name or number into them.
- `mvr_status=not_matched` adds a separate caveat: the fund could not match the member
  or accept a contribution. It is not a fund error and is not refused, even on an
  `ON_TIME` row.
- A row is refused when its evidence contradicts it: `fund` or `clearing_house` with
  no fund receipt recorded, `sent` with one, or `sent` with no `remitted_date`. A
  receipt is recorded by `fund_received_date` or by an event that names one: a
  `received` event, an `allocated` event or a `returned` event with a `receipt_date`.
- From 1 July 2026 an employer must send a member verification request before a first
  contribution to a fund, where its software supports it. The checker records the
  answer and does not test whether one was needed.

For QE days to 30 June 2027, an `AT_RISK` row whose `remitted_date` (the day you sent
the money) is the QE day itself, with `fund_error_ref=none`, gets a note quoting the
ATO: if no errors have been received, the employer can assume the fund received the
contribution on time. The checker also leaves the note off a row with a `not_matched`
verification, a return or a `fund_received_date` (one after the as-at date leaves the
row `AT_RISK` and may be late); those are its own conservative additions, not ATO
conditions. A `remitted_date` that is a clearing house's later date withholds the
note. The row stays `AT_RISK`. That is the ATO's first-year compliance approach
(PCG 2026/1), not evidence of receipt, and the ATO still applies the law where it has
definitive information of a shortfall (paragraph 11). Sources are in the
[8 November source record](docs/primary-source-review-2026-11-08.md).

### A receipt date needs an amount

A `fund_received_date` says when the fund received something. It does not
say how much. On a row with neither `matched_amount` nor `remitted_amount`
the checker therefore leaves the line `UNKNOWN` rather than `ON_TIME`,
reports the 2 outcomes it sits between (`ON_TIME` if the receipt covered
the whole amount, otherwise `UNPAID`, `NOT_YET_DUE` or `LATE`), exits 2 and
names the amount it needs:

```text
  row 2  QE day 2026-08-06  due 2026-08-17  super $540.00  UNPAID or ON_TIME
      note: the fund receipt dated 2026-08-12 carries no amount: neither matched_amount nor remitted_amount is on this row, so how much the fund received against the $540.00 SG amount is unknown. A receipt date alone is not evidence of a full receipt, so the line is not read as ON_TIME. Supply matched_amount (the amount the fund received for this payday) from the fund or clearing-house confirmation and rerun
```

A late receipt with no amount is still `LATE`, but the s 18D reduction of
the final shortfall waits for the amount and the notional earnings run to
the as-at date as a maximum. Files written by `import` already carry
`matched_amount`. For a hand-built file, add the `remitted_amount` and
`matched_amount` columns and fill `matched_amount` with the amount the fund
received on each row that has a `fund_received_date`, as the shipped
examples do. Versions 0.1.6 and earlier read such a row as a
receipt of the whole `sg_amount` and say so in a caveat.

### Build an evidence pack in one command

Available from published checker 0.1.4. The command below runs this checkout;
its receipt-amount changes are included in 0.1.7.

From this directory, with the binary on PATH, run:

```bash
payday-super-check evidence-pack evaluation/payday_super_evidence/fixtures/timely_remittance_no_receipt.csv --as-at 2026-08-20 -o evidence-pack
```

This uses the existing checker and practitioner checklist to write 4 files
into a **new** directory:

| File | Purpose |
| --- | --- |
| `report.csv` | Existing report fields with the employee identifier column omitted; source row numbers remain |
| `practitioner-review.md` | Review queue and checklist bound to the exported CSV's SHA-256 |
| `exceptions.json` | Schema version 1; every non-`ON_TIME` row, report hash and run context |
| `decision-log.md` | Blank evidence, decision and practitioner sign-off template |

Record all decisions and practitioner sign-off in `decision-log.md`. The
checklist links to that record. Standalone `review-pack` retains its own
sign-off form.

The fabricated example exits **2** with `AT_RISK`. Remittance does not establish
receipt. Evidence-pack uses the review-pack exit contract: **0** when every row
is `ON_TIME`, **2** when any row needs review, and **1** on input or write failure.
`--confirm-remittance-only` records the acknowledgement but does not remove an
exception or clear exit 2. The existing check, import and review-pack commands
retain their exit meanings and report format.

The exported report has 17 columns and its terminal `NOTE` marker is in `row`.
It is not input to the legacy 18-column `review-pack` command or the accounting
review pipeline's `PaydaySuper.Report` Excel importer; its matching checklist is
already included. Use the ordinary checker report for that existing importer.
No input path or employee identifier is exported in the evidence pack.
Dates, amounts and engine warnings remain, so keep the pack and its original
input in the same approved private workpaper location. Use source row numbers
to reconcile them. The workflow retains missing facts and all review flags;
the human reviewer records evidence and decisions under applicable APES 110 and
TPB obligations. It provides no advice and performs no lodgement or ledger write.

An existing output file, directory or symlink is refused to preserve previous
human decisions. The parent directory must exist. All files are rendered before
the output directory is created exclusively. Consume the pack only after the
command completes; file creation is not a directory-wide atomic transaction.
Write failures leave the partial directory for inspection and return exit 1.
The command never deletes these files, which another process may have edited.
Choose a new directory for the next run. This feature is not in published v0.1.3.

Use an access-controlled parent directory on every platform. On Unix the
directory is created owner-only; on Windows it gets a protected access-control
list for SYSTEM, Administrators and its owner. The command does not otherwise
configure or audit access controls.

### Build a practitioner review pack

Turn the completed checker report into a deterministic Markdown index and
sign-off checklist:

```bash
payday-super-check review-pack report.csv -o practitioner-review.md
```

**The report argument must be a bare `.csv` filename in the current directory.**
Unlike every other path this tool accepts, `review-pack` refuses a directory
part: `sub/report.csv`, `./report.csv` and an absolute path are all rejected
with exit code 1. `cd` to the directory holding the report, or copy it beside
you, and pass the filename alone. The `-o` output path is unrestricted.

The pack binds itself to the exact report bytes with SHA-256, recounts every
verdict, reconciles the displayed experimental range and puts each non-`ON_TIME`
row into a human review queue. It refers to the source CSV's `row` value rather
than copying employee identifiers into Markdown. Keep the source report beside
the pack in the same access-controlled workpaper location: the CSV remains the
row-level evidence.

The consumer fails closed unless the report has the exact current 18-column
contract, valid displayed arithmetic and one final full-width `NOTE` row. Exit
code 2 means the pack contains at least one non-`ON_TIME` row; exit code 1 means
the source or output was invalid. A pack with no exception indicators still
requires practitioner sign-off. The command does not advise, correct, pay,
lodge, disclose or turn the checker output into a compliance determination.

Verdicts are `ON_TIME`, `AT_RISK` (remitted in time but no fund receipt recorded), `LATE`, `UNPAID` (a supported deadline has passed and a full eligible fund receipt is not established, including where there is no receipt or only a partial receipt), `UNKNOWN` (the verdict is not available) and `SKIPPED` (defined-benefit interests). `LATE` and `UNPAID` both carry experimental exposure figures.

For one line on its own, the first row here that fits decides the verdict. Dates after the as-at date are ignored, and past the holiday table's horizon means the deadline runs beyond its complete years.

| Evidence on the line | Verdict |
| --- | --- |
| A defined-benefit interest | `SKIPPED` |
| A return the fund made | `UNKNOWN` |
| Fund receipt before the 12 months ending the day before the QE day (SGAA s 18C(1)(c)(ii)) | `LATE` once the deadline has passed, `UNKNOWN` until then or past the horizon |
| Fund receipt after the deadline | `LATE`, or `UNKNOWN` past the horizon |
| Fund receipt in time, the whole amount evidenced | `ON_TIME` |
| Fund receipt in time, no amount on the row | `UNKNOWN` |
| Fund receipt in time, part of the amount | `UNPAID` once the deadline has passed, `UNKNOWN` until then or past the horizon |
| No fund receipt, remitted in time, in full or with no amount | `AT_RISK` |
| No fund receipt, remitted late, in full or with no amount | `LATE`, or `UNKNOWN` past the horizon |
| No fund receipt, nothing or part remitted | `UNPAID` once the deadline has passed, `UNKNOWN` until then or past the horizon |

Before any of these, the review refuses a line whose amounts or dates conflict: a `remitted_amount` with no remittance date, a part `matched_amount` beside a remittance date with no `remitted_amount` or beside a whole `remitted_amount`, or a fund receipt dated before the remittance.

Some `UNKNOWN` rows are quiet because there is nothing to assess yet: a
supported deadline has not passed, the row carries no SG amount, or a stale
pre-payment is recorded before a supported deadline. Other `UNKNOWN` rows need
attention and drive exit code 2. This happens when a deadline extends past the
holiday table's complete horizon, including an unfunded row whose deadline may
not have passed, or when an earlier positive row could trigger item 4 but does
not evidence an eligible contribution that was received, legally allocated to
that earlier QE day and on time. These rows get their own console block and the
CSV records conservative outer outcomes in `unassessable_between`, such as
`LATE or ON_TIME`, `LATE or UNPAID`, `UNPAID or NOT_YET_DUE`, or `LATE or
AT_RISK`. A caveat may name an intermediate outcome where more than 2 remain
possible. Read that column when parsing the file: `UNKNOWN` alone also covers
nil rows with nothing at risk.

To get a real verdict, enter the missing holidays in a `--holidays-override` file and add `"verified_until": "YYYY-MM-DD"` naming the last date you entered them for. The holidays alone are not enough, and that is deliberate: a file holding one 2029 holiday is not a file that has 2029 covered, and treating it as one would silence the warning across every gap it left. Only you know how far you went.

```json
{
  "verified_until": "2029-12-31",
  "add": [
    {"date": "2029-03-30", "name": "Good Friday", "jurisdictions": ["ALL"]},
    {"date": "2029-04-02", "name": "Easter Monday", "jurisdictions": ["ALL"]}
  ],
  "remove": []
}
```

A date on or before a deadline that runs past the calendar's coverage still gets a verdict. A missing holiday can only push the real deadline later, so paying early is provably on time whatever the calendar is missing.

The exit code is 0 when nothing is exposed, nothing is left undecided and the file can produce an ON_TIME result (or you passed `--confirm-remittance-only` after accepting that it cannot). It is 2 when any of those is untrue, and 1 on a data or file error, so you can run it from a scheduled job. A file where no in-scope positive row carries a `fund_received_date` on or before the as-at date is undecided in that sense: vendor imports never write that column, so the advertised 2-command path is remittance-only `AT_RISK` until you fill the dates. A receipt dated after `--as-at` counts as absent here, because the run discards it as future and says so in that row's own caveat. Argparse also uses 2 for a bad command line, so a wrapper should check stderr before raising an alarm.

### Options

| Option | What it does |
| --- | --- |
| `-o, --output` | Where to write the report CSV (default `report.csv`) |
| `--as-at DATE` | Measures notional earnings on still-unpaid contributions to this date (default: today, read from the host clock and named in a printed notice). Pass it explicitly in scheduled or CI runs: the host clock's calendar day can differ from the Australian date near midnight, and a verdict can turn on that day |
| `--assessment-date DATE` | The day the ATO assessed the charge for these paydays. Only eligible contributions received before it can reduce the final shortfall; a part receipt may not clear it. Omit if no assessment has issued |
| `--map FIELD=COLUMN` | Point one field at your column name; repeatable |
| `--mapping-file FILE` | Same thing as JSON, see `examples/mapping.example.json` |
| `--holidays-override FILE` | Add or remove public holidays from the bundled calendar; its optional `verified_until` declares how far you have entered them |
| `--events EVENTS` | CSV of dated, amount-specific fund receipts and returns. See [A contribution the fund returned](#a-contribution-the-fund-returned) |
| `--confirm-transition-allocation` | Confirm you reconciled LCR 2026/1 for every contribution dated no later than 28 July 2026: pre-1 July amounts are unused excess and 1 to 28 July amounts remain after any June-quarter employee shortfall |
| `--confirm-remittance-only` | Confirm you accept a remittance-only review because no in-scope positive row has a fund-receipt date on or before the as-at date. Without this flag that file exits 2: it cannot produce ON_TIME |

### Input columns

Required: `employee_id`, `payment_date`, `sg_amount`. Everything else is optional but sharpens the answer.

| Field | Column in the sample | Meaning |
| --- | --- | --- |
| `employee_id` | `employee_id` | Anything that identifies the employee consistently |
| `qe_day` | `payment_date` | The day you actually paid the wages, not the period end or payslip date |
| `sg_amount` | `sg_amount` | Super guarantee for that payment |
| `remitted` | `remitted_date` | Day you sent the money |
| `remitted_amount` | `remitted_amount` | Amount covered by `remitted_date`. Blank on a dated row means the whole `sg_amount` was remitted (the operational reading that 9-column files rely on); a value requires `remitted_date` and cannot exceed `sg_amount`. This records operational remittance only. It does not reduce a statutory shortfall without an eligible fund receipt |
| `matched_amount` | `matched_amount` | Total contribution amount associated with this payday, capped at `sg_amount`. The importer writes an explicit amount even when the vendor supplied no payment date: zero for no match, the partial amount for a short match, and the liability for a full or over match. It is not proof of remittance or fund receipt. When you add `fund_received_date`, it is the amount that date can evidence, and a receipt date with neither this column nor `remitted_amount` evidences no amount at all. If it is below `sg_amount` and `remitted_date` is present, `remitted_amount` is required |
| `received` | `fund_received_date` | Day the fund received the eligible contribution associated with this QE day. Receipt is necessary for an on-time result; the row association also asserts the contribution was allocable and applied to this QE day under the statutory ordering. The date fixes timing only. The amount it evidences is `matched_amount`, then `remitted_amount` for older 10-column partial files; a row with neither amount is left `UNKNOWN` rather than `ON_TIME` (versions 0.1.6 and earlier read it as the whole `sg_amount`) |
| `returned_by_fund` | `returned_by_fund` | Optional. Yes when a fund returned some or all of this contribution. A file carrying this column, however it is capitalised, spaced or punctuated, is refused when the mapping does not read it. See [A contribution the fund returned](#a-contribution-the-fund-returned) |
| `receipt_evidence` | `receipt_evidence` | Optional. Where the receipt is known from: `fund` (the fund's own record dates `fund_received_date`), `clearing_house` (a clearing house's record of the fund's receipt dates it) or `sent` (a record shows the contribution sent to the fund, with no receipt confirmed). See [What stands behind a receipt](#what-stands-behind-a-receipt) |
| `mvr_status` | `mvr_status` | Optional. The fund's answer to a member verification request: `matched`, `not_matched` or `not_sent` |
| `fund_error_ref` | `fund_error_ref` | Optional. The reference of a fund error message (CTER) for this contribution, or `none` when you checked and none was received. Enter the reference only, not the message's text |
| `join_caveats` | `join_caveats` | Optional, appended last. The importer writes the join's structural warnings here, joined with `"\|"`, so they travel with the file into the report's caveats column and the evidence pack instead of living only in the console. Blank on a clean join; absent on canonical files from before 0.1.5 |
| `first_to_fund` | `first_contribution_to_fund` | Yes for the first eligible contribution to that fund after employment starts or recommences (including rehiring a worker under a new arrangement), or after a fund switch. See [The rules it applies](#the-rules-it-applies) |
| `out_of_cycle` | `out_of_cycle` | Yes only for an allowance, bonus, commission, loading, payment in advance or back payment made outside an established payment timing, pattern or schedule, where the statutory next-standard-payment conditions are met |
| `next_standard_qe_day` | `next_standard_payday` | The next schedule-consistent day on which the employer actually made a subsequent non-out-of-cycle QE payment. A planned payday or a date after employment ended is not enough |
| `db_interest` | `defined_benefit` | Yes for defined-benefit interests, which are skipped |

Dates read as `YYYY-MM-DD`, day-first `DD/MM/YYYY` or `9 Jul 2026`, and a zone-less time component is ignored. A date-time carrying a `Z` or UTC-offset marker is refused: its as-written day belongs to that zone, and a UTC evening stamp is already the next day in Australia, so keeping the written day could pass a receipt that was actually a day later. Convert it to the Australian local calendar date first. Amounts accept `$` and thousands separators, and are read to the cent (ROUND_HALF_UP) at both the import and check boundaries, so the same figure means the same number whichever door it comes through; a non-zero value under half a cent is refused rather than rounded to nothing. Anything unreadable stops the run and names up to 20 bad cells at once, and so does a truncated row, a duplicated column heading or a mapping that points at a column your file does not have. This experimental review tool refuses facts it cannot safely infer.

**The amount column must hold the operator-determined SG amount only.** Apply
the employee and payment boundaries in regulations 11 and 12, the
qualifying-earnings rules, the maximum contribution base and any other relevant
facts before supplying it. Salary sacrifice and additional contributions have a
different base and deadline, so filter them out. The tool does not classify raw
pay, apply regulations 11 or 12, or decide whether a termination payment is
qualifying earnings. LCR 2026/D1 remains draft, as does SGD 2026/D1 (2 September
2026) on the labour payments under SGAA s 12(3) contracts that s 10A(1)(d)
counts as qualifying earnings, so those decisions stay human.

**Where the fund receipt date comes from.** The supported payroll export profiles provide pay and remittance evidence, which is what `remitted` is for and why those lines come back `AT_RISK`. They do not establish receipt by the fund. Obtain separate receipt evidence from your clearing house's per-contribution settlement or status report, or the fund's own contribution history. Without it the tool tells you what you sent and when, not what the law tests.

### Check fund USIs against your copy of the extract

`usi-check` reads each USI in a CSV against the daily USI extract from
[Super Fund Lookup](https://superfundlookup.gov.au/Tools/DownloadUsiList). Download
`SflUsiExtract.txt` yourself: this tool never downloads, bundles or republishes it.

```bash
payday-super-check usi-check funds.csv --usi-extract SflUsiExtract.txt --as-at 2026-11-05 -o usi-check.csv
```

The CSV needs one `usi` column and at least 1 data row, and every row must have as many fields as the header; otherwise the command exits 1 and writes no report. Other columns are ignored. The report has one line
per row, with a status and a reason:

| Status | Reason | Meaning |
| --- | --- | --- |
| `LISTED` | | The extract shows the USI in date on `--as-at`, with restrictions `N` |
| `UNVERIFIED` | `restricted` | Restrictions `Y`: contact the fund before contributing; this does not say a contribution is prohibited |
| `UNVERIFIED` | `end_dated`, `not_yet_effective` | No row for the USI is in date on `--as-at` |
| `UNVERIFIED` | `not_listed`, `usi_blank` | The extract does not show the USI, or the row has none |
| `UNVERIFIED` | `extract_stale`, `extract_after_as_at` | The extract is more than `--max-extract-age-days` (default 2) older than `--as-at`, or newer than it |
| `UNVERIFIED` | `extract_unreadable`, `extract_undated` | The extract is missing, damaged or has no run date, so every row carries this reason |

Exit 0 means every row is `LISTED`, 2 that a row is `UNVERIFIED`, and 1 that the
extract or the input could not be used. A 2-day limit is this tool's own safeguard:
the source says only that the extract is generated daily.

The reader's column offsets come from the layout published with the extract. The
repository's tests and fuzz seed use fabricated files only, so they cannot show that
the layout still holds: a moved column reads as `extract_unreadable`, and the first run
against a current download is the check of that. The file carries no signature, so
this command cannot tell an edited copy from a genuine one. Use a copy you downloaded.

`LISTED` does not establish that a fund can accept a contribution. The extract covers
APRA funds, so an SMSF is never `LISTED`, and it can differ from the ATO's Fund
Validation Service because of update timing. The command changes no deadline or
verdict in the check.

## Import from your payroll system

Two commands turn a payroll export and a super payments export into a checked report, with no column mapping to write by hand:

```bash
payday-super-check import --payroll "Payroll Activity Details.csv" --super "Superannuation Payments.csv" -o contributions.csv --confirm-statutory-allocation
payday-super-check contributions.csv --confirm-transition-allocation
```

The second command exits 2 until `fund_received_date` is filled in, or until
you pass `--confirm-remittance-only` after accepting remittance-only `AT_RISK`
results. Do not copy that flag mechanically either.

The first command reads both exports and writes the canonical CSV the second
command checks. Where an employee has more than one in-scope positive payday,
it stops without output unless you pass `--confirm-statutory-allocation`. Do not
copy that flag mechanically. LCR 2026/2 paragraphs 31 to 33 apply contributions in
fund-receipt order to the earliest QE day with a base or final shortfall. Vendor
exports provide employer payment dates and pay-period labels, not that receipt
order or the assessment facts that can change it. Use the flag only after you
have reconciled every relevant payday, contribution receipt and assessment and
confirmed that the export's periods plus payment-date/row order reproduce the
statutory allocation. The importer allocates a short shared payment to the
earliest covered shortfall; it no longer treats the vendor period end as an
instruction to pay a later QE day first. The confirmation is printed in the
import record.

Profiles ship for Xero Payroll, MYOB AccountRight, MYOB Business and Employment Hero / KeyPay, one profile each for the payroll-activity report and the super-payments report. The importer picks a profile per file by scoring column headings against what it knows. Force one with `--vendor xero`, `--vendor myob-ar`, `--vendor myob-business` or `--vendor employment-hero` when detection cannot pick, or to skip detection outright.

Each super profile reads only the contribution types it lists as super guarantee. A super row of any other type, such as salary sacrifice, is skipped, not checked: the import names each skipped type with up to 20 of its row numbers in a warning, and stops without output when every row is skipped. The warning does not change the exit code.

**Check the export headings before import.** The profiles remain unverified for live payroll. Compare the headings the importer reports with your source. Selecting a vendor cannot turn a grouped report into flat rows.

**Xero AU.** The December 2026 demo's Superannuation Payments export showed `Super Payment Date` on rows with no `Paid Date`. Superannuation Accruals also showed `Super Payment Date`. Neither establishes that the employer sent money. The importer ignores that column, even when it contains a recent date. It reads `Paid Date` when present and leaves a blank value undated. For layouts without that column it still recognises `Payment Date`, `Date Sent To Fund` and `Sent To Fund`. Verify the selected column against the remittance record. Recheck previous imports that relied on `Super Payment Date`.

The demo's Payroll Activity Details is grouped by pay item. Keep only the employer super guarantee detail for the flat payroll input, confirm the payday from the pay run and reconcile the amounts. Exclude opening balances, salary sacrifice, section headings and totals. Keep the source unchanged. The Xero profile expects `Employee`, `Payment Date` and `Superannuation` in the prepared payroll file.

**The supported export profiles do not establish a fund receipt date.** MYOB gives a Paid Date. Employment Hero gives a Beam status (Created through to Sent to fund). None of these is the date the fund received the money. The legal deadline tests receipt by the fund, and time in transit through a clearing house is the employer's risk, not the fund's, so a vendor date is a remittance date and `fund_received_date` is left blank on every row. Fill that column in from your fund or clearing house before treating any verdict from the checker as final. `remitted_date` is the latest known vendor date for the dated subtotal; an entirely undated match leaves it blank. The Beam status also decides whether the date counts at all: a batch still at Created, Submission accepted or Awaiting payment is money that never left the employer, and one at Awaiting clearance or Reconciled is still with Beam, not yet sent to the fund, so its Payment Date is not written as a remittance date and the payday reads as unfunded, with a warning naming the status. Not actioned, Cancelled, Failed, Refunded and Payment failed are treated the same way because they do not establish remittance, which is not proof that no money moved. So is Sent to fund with refund: a fund rejected and refunded some of that batch without the export saying which, so settle each contribution from the batch history before entering its date by hand. Sent to fund with response (a fund replied with warnings or notes) and a manual batch's Paid (the employer's own assertion) keep their date as a remittance date only. A status outside these stops the import rather than being guessed either way.

**HeroClear statuses are not mapped.** The Employment Hero super profile knows Beam's statuses only. When an employing entity enables HeroClear, Employment Hero turns off its previous clearing house, such as Beam, for that entity and creates no new Beam batches there; Beam batches already at Submitted or Created carry on ([Multi-entity setup in HeroClear](https://help.employmenthero.com/hc/en-au/articles/17426654587535-Multi-entity-setup-in-HeroClear), updated 30 September 2026; [Batch superannuation processing with HeroClear](https://help.employmenthero.com/hc/en-au/articles/17426619221903-Batch-superannuation-processing-with-HeroClear), updated 14 October 2026; both read 4 November 2026). An export from a HeroClear entity can therefore hold statuses the profile does not know, and the import refuses those rows. HeroClear's help pages name batch steps such as 'Awaiting Payment Approval', 'Payment Approved' and 'Payment Rejected'; whether its export uses those words was not checked. A status that matches a Beam name once case and punctuation are ignored, such as HeroClear's 'Awaiting Payment', is read with Beam's meaning, which may not be HeroClear's. Map HeroClear statuses only after a real export shows them.

**A mixed dated/undated match uses the latest known date conservatively.** If 600.00 of a 1000.00 match has a vendor date and 400.00 does not, `remitted_date` is the latest known date for the dated subtotal, `remitted_amount` is 600.00 and `matched_amount` is 1000.00. An as-at report shows none of the dated subtotal as remitted before the date and only 600.00 on or after it; the undated 400.00 stays operationally unremitted. A dated 999.99 part payment writes 999.99 in both amount fields, leaving 0.01 operationally unremitted. That vendor evidence does **not** reduce the statutory base or final shortfall by itself: without `fund_received_date`, the SGC estimate continues to treat the full 1000.00 as unreceived. If an eligible fund receipt is supplied on the row, it can credit at most `matched_amount`; an on-time partial receipt reduces the base shortfall, whilst a late partial receipt can reduce only the final shortfall and not the base used for notional earnings. An entirely undated match leaves both remittance fields blank but still writes its total to `matched_amount`, so adding a later receipt date cannot turn a known partial match into full credit. `sg_amount` is always the amount owed.

The importer still prints `row N: partial: 999.99 of 1000.00 matched` and `row N: 400.00 of 1000.00 matched has no payment date on record; latest known payment date 2026-07-15`. Neither line is ever truncated by the warning cap.

**A full financial-year export needs trimming first.** The check refuses any file holding a payday before 1 July 2026, because the old quarterly law governs those and this tool does not model it. An export that starts at 1 July 2025 therefore imports fine and then fails the check outright. The import names those rows in a warning and writes them anyway; delete them from the canonical file, or re-export from 1 July 2026, before running the second command.

**A bare filename of `import` does not work.** `payday-super-check import`, run against a file that is genuinely named `import` with no extension, is read as the import subcommand and fails on the missing `--payroll`/`--super` arguments instead of checking the file. `payday-super-check import.csv` and `payday-super-check ./import` both check the file as expected; only the exact bare string `import` is swallowed.

The bare names `review-pack` and `evidence-pack` are also reserved subcommands.
For a contribution file with one of those names, use `./review-pack` or
`./evidence-pack` to run the ordinary checker. Qualified paths and `.csv` filenames
remain unambiguous.

## JSON API

The Python import API is replaced by JSON stdin subcommands, for scripts and
for the MCP server. Each reads one JSON object on stdin and writes the result
as JSON, or one `error:` line on stderr with exit 2. Decimals are strings,
dates are `YYYY-MM-DD` strings and paths are file paths. An omitted field
takes the Python function's default and a field it required must be given;
`null` is accepted only where the Python argument was optional. A contribution line
has the canonical field names (`employee_id`, `qe_day`, `sg_amount`,
`remitted`, `remitted_amount`, `received`, `first_to_fund`, `out_of_cycle`,
`next_standard_qe_day`, `db_interest`, `row`, `matched_amount`,
`join_caveats`), and optionally `returned_by_fund`, `events`, `receipt_evidence`,
`mvr_status` and `fund_error_ref`. A `calendar` is the bundled table, `{"override_path": ...}`
for an override file, or explicit `holidays` with `verified_from`,
`verified_until` and `coverage_until`. `quarters` replaces the bundled GIC
table with explicit `from`, `to` and `annual_pct` entries.

| Command | Input |
| --- | --- |
| `parse-date-text` | `text` |
| `parse-amount` | `value`, `field` and `row` (required), `empty_is_error` |
| `csv-safe`, `normalise-header`, `normalise-name` | `text` |
| `money` | `value` |
| `load-mapping` | `mapping_file`, `overrides` |
| `parse-rows` | `path`, and `mapping_file` and `overrides`, or `mapping` and `explicit` |
| `load-calendar` | `calendar` |
| `add-business-days` | `calendar`, `date`, `n` (required) |
| `load-gic` | `quarters` |
| `daily-rate` | `quarters`, `date`, `allow_stale` |
| `notional-earnings` | `shortfall`, `due`, `end`, `quarters`, `allow_stale` |
| `uplift-scenarios`, `exposure-range` | `final_shortfall`, `nec` |
| `compute-due` | `line`, `calendar` |
| `assess`, `needs-attention` | `lines`, `calendar`, `quarters`, `as_at`, `assessment_date`, `transition_allocation_confirmed`, `allow_stale_gic`; `needs-attention` adds `remittance_only_confirmed` |
| `render-csv` | as `assess`, with `law_date` (required), `source`, `gic_provenance`, `include_employee_ids` |
| `console-summary` | as `assess`, with `csv_path` and `law_date` (required), `remittance_only_confirmed` |
| `build-evidence-pack` | as `assess`, with `gic_provenance`, `remittance_only_confirmed`, `rate_tables` |
| `financial-year` | `date` |
| `parse-report-snapshot`, `render-practitioner-pack` | `path`, or `text` or `data_b64` with `source` (required) and `identifiers_omitted`; `render-practitioner-pack` adds `decision_log` |
| `load-profiles` | `role` |
| `detect-profile` | `headers`, `role`, `vendor` |
| `read-payroll`, `read-super` | `path`, `vendor` |
| `join` | `payroll_rows`, `super_rows`, `payroll_has_period_end`, `super_has_period_start`, `super_has_period_end` |
| `import-files` | `payroll`, `super`, `output`, `vendor`, `statutory_allocation_confirmed` |

`assess` returns each line's result with its rounded `figures` (null where a
figure cannot be rounded to cents); `join` returns the outcomes, orphans and the
canonical CSV text `import` would write; `import-files` returns the whole
import report. `read-super` adds `skipped`, each row the contribution-type filter
left out as `row` and `contribution_type`, when there is one.
`build-evidence-pack` names no rate table and no GIC provenance unless
`rate_tables` and `gic_provenance` are given, as Python's defaults did.

```sh
echo '{"text": "9 Jul 2026"}' | payday-super-check parse-date-text
```

`payday-super-check --api-help` lists the commands. A command name given as the
only argument runs that command, so a contribution file named exactly like one
(for example `assess`) is checked as `./assess`. The same holds for `derive` and
`verify` below.

## Derivations and `verify`

`derive` reads one contribution's facts on stdin and writes a derivation of its
due date: the input, one step per statutory question and the result. Each step
names the provision it applies (`authority`), shows its `working` and gives its
`value`. The input takes `qe_day` (required), `first_to_fund`, `out_of_cycle`,
`next_standard_qe_day` and `db_interest`, with the canonical meanings. The
steps are payday super (SGAA 1992 s 18C), defined benefit (s 18A(3)), the usual
period (s 6(1), s 18C(1)(c)), the first contribution to a fund (s 18C(2)
item 1), out-of-cycle earnings (s 18C(2) item 2, F2026L00784 s 5), item 4
(s 18C(2) item 4, not applied to a single contribution), the days not counted
(s 6(1) 'business day', naming each holiday) and the due date. The `result` is
the deadline `compute-due` gives, with the caveats a register check adds for a
next standard QE day without the out-of-cycle flag and for unconfirmed holidays
or a date past the calendar's coverage.

```sh
echo '{"qe_day": "2026-07-09", "first_to_fund": true}' | payday-super-check derive > derivation.json
payday-super-check verify derivation.json
```

`verify` rederives a saved derivation from its input, with no network, and
compares it step by step. It prints `verified` and, when something differs,
`differs_at`: the step number and id, the first field that differs, and the
saved and rederived values; `missing`, `saved` or `rederived`, names a side that has no such step or field. A changed holiday table, an engine change or an
edit to the saved file all show up as the step they change. Exit codes: 0 when
every step and the result match, 1 when one differs, 2 with an `error:` line
when the input cannot be read. `verify` with no file reads stdin.

A derivation reads only the bundled calendar, so anyone holding the file can
rederive it; any other input key, `calendar` included, is refused. Item 4
needs the employee's earlier paydays and fund receipts, so only the register
check applies it.

Verification compares the saved engine and calculation identity before the working.
`steps_checked` counts the step positions actually compared, including a saved
extra position; a metadata difference checks zero steps. The saved engine version
is descriptive, untrusted metadata. A different historical version can still
verify when its identity, working and result agree with this verifier's engine.

## WebAssembly

`wasm/` builds the derivation for `wasm32-unknown-unknown`, for calculators
that run in a browser. It exports `alloc(len)`, `dealloc(ptr, len)`,
`derive(ptr, len)` and `verify(ptr, len)` over UTF-8 JSON in linear memory;
`derive` and `verify` return `(ptr << 32) | len` of `{"ok": ...}` or
`{"error": "..."}`, which the caller frees with `dealloc`. The remapped prefixes
keep local paths out of the panic locations the binary carries:

```sh
rustup target add wasm32-unknown-unknown
cd wasm
RUSTFLAGS="--remap-path-prefix=$(cd .. && pwd)=payday-super-checker --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo" \
  cargo build --locked --release --target wasm32-unknown-unknown
cargo test --locked
```

The module is `wasm/target/wasm32-unknown-unknown/release/payday_super_checker_wasm.wasm`.
An evidence pack needs a private folder, which the WebAssembly build cannot
create, so the library refuses one there.

## Local file boundary

This is a single-user command-line tool. Its positional input, importer input, mapping, calendar override and output arguments designate files the invoking operating-system account has chosen to read or write; they are not a sandbox. The one exception is `review-pack`'s report argument, which must be a bare `.csv` filename in the current directory and is opened there. Do not expose the command as a web endpoint, multi-user service or automation that accepts path values from a less-trusted caller without adding an appropriate safe-root boundary.

Contribution and report outputs must have an explicit `.csv` filename; the
practitioner pack must have an explicit `.md` filename. They are staged in the
selected output directory and atomically replace the selected output name. This
means an existing output symlink is replaced rather than followed, and a failed
write does not leave a partial output at that name. Each command refuses an
output path that resolves to a file it reads: for the check, the contribution
CSV, a `--mapping-file` and a `--holidays-override`; for the import, both
exports; and for `review-pack`, the report CSV. A suffix rule does not cover
this on its own, because an input is free to carry the same suffix.

## The rules it applies

The enacted framework is the *Treasury Laws Amendment (Payday Superannuation) Act 2025* (No 57 of 2025, assent 6 November 2025), the *Superannuation Guarantee Charge Amendment Act 2025* (No 58 of 2025) and the regulations registered as F2026L00133, which amend the *Superannuation Guarantee (Administration) Regulations 2018*; the current 1 July 2026 compilation is F2026C00535. It applies to paydays from 1 July 2026. A primary-source implementation review was completed on **15 August 2026**. [The review](docs/primary-source-review-2026-08-15.md) records the exact legislation, final ruling status, holiday authorities, runtime comparison and residual limits. It does not turn this experimental tool into an ATO compliance determination or authorise a release. The 15 August review is the maintained primary-source record.

ATO LCR 2026/1, LCR 2026/2 and LCR 2026/3 were issued on 5 August 2026. LCR 2026/D1 remains draft pending the appeal from *Department of Education v Commissioner of Taxation* [2026] FCA 898. The tool therefore accepts an operator-provided SG amount and does not decide qualifying-earnings or termination classifications.

**The deadline.** A contribution is on time only if the fund *receives* it, with enough information to allocate it, by the end of the seventh business day after the payday (SGAA 1992 s 6(1) 'usual period', s 18C(1)(c)). Paying a clearing house by the deadline does not count, and the ATO's small business clearing house closed on 30 June 2026, so transit time is now the employer's risk. That is why a line with a remittance date but no fund receipt date comes back `AT_RISK` rather than `ON_TIME`.

**Business days.** SGAA s 6(1) defines a business day as any day that is not a Saturday, a Sunday or a public holiday for the whole of any State, the ACT or the NT. One national calendar applies to every employer: WA Day stops the clock for a Sydney employer. Regional holidays (such as the Brisbane Ekka) and WA's default Show Day date from 2028 do not stop the clock. Four 2026 weekdays remain unresolved under s 6(1) and are listed in `unresolved_days` rather than treated as business days: WA King's Birthday (`2026-09-28`), Melbourne Cup Day (`2026-11-03`), Christmas Eve evening (`2026-12-24`) and New Year's Eve evening (`2026-12-31`). When an unresolved weekday affects the deadline window, fixed single due dates and SG charge estimates are withheld unless overridden (except unaffected rows whose payment precedes the earliest candidate date or whose later period dominates across every scenario). From 2028 WA's King's Birthday is the second Monday in June throughout WA, and Show Day is the holiday regional areas substitute ([WA public holidays](https://www.wa.gov.au/service/employment/workplace-arrangements/public-holidays-western-australia), read on 14 November 2026). The bundled calendar is complete from July 2026 through **31 August 2027**. Business Victoria still lists the exact 2027 grand-final holiday as subject to the AFL schedule, so later deadlines fail closed until that date is officially published or supplied through a reviewed override. Unconfirmed dates do not extend a deadline.

**20 business days instead of 7** for the first eligible contribution to a fund after the employee starts or recommences employment, or after the employer stops contributing to another fund for the employee (s 18C(2) item 1). The ATO's [Payment deadlines for Payday Super](https://www.ato.gov.au/businesses-and-organisations/super-for-employers/paying-super-on-payday/payment-deadlines-for-payday-super) (last updated 29 September 2026, read 10 November 2026) gives the same 20 business days for the first contribution after an employer has 'rehired or recommenced work with someone under a new arrangement', so `first_to_fund=yes` covers that contribution too. Under item 4, a later QE day's deadline can align to an earlier contribution's later end only if that earlier eligible contribution was made and applied under s 18C(1). The checker applies the extension only where the earlier canonical row evidences an on-time fund receipt and thereby asserts the statutory allocation. A positive amount or remittance alone is not enough. If the missing fact could change the verdict, the later row is attention-driving `UNKNOWN`, not treated as extended. Include each employee's earlier paydays and reconcile their LCR 2026/2 allocation; a single pay run cannot establish the rule.

**Out-of-cycle payments** can ride a subsequent standard QE payment's window rather than their own (SGAA s 18C(2) item 2 and s 18C(3); final determination F2026L00784). The earlier review called this 'LI 2026/20', but that shorthand is not shown on the Federal Register's as-made page; this project uses the controlling registered identifier and text instead. The final determination covers 6 kinds of qualifying earnings: allowances, bonuses, commissions, loadings, payments in advance and back payments. The employer must have an established timing, pattern or schedule for qualifying-earnings payments, and the payment must fall outside it. It also requires the employer to actually make a subsequent non-out-of-cycle qualifying-earnings payment on the next day consistent with that schedule. A planned next payday, or a termination/final payment with no later payment, does not establish item 2. `out_of_cycle=yes` without the date of that actual subsequent payment is a hard error. Where both this rule and the first-contribution rule apply, the later deadline governs.

**When it is late,** notional earnings compound daily at the general interest charge rate on the base shortfall for each late-period day on which the final shortfall remains greater than nil (s 19A), and an administrative uplift of up to 60% applies on top. A full late contribution received before the ATO assesses the charge can clear the final shortfall under s 18D, which is why a fully paid-but-late line shows a small experimental estimate rather than the whole contribution. A part late receipt reduces only the final shortfall: it does not retrospectively reduce the base used for notional earnings, and accrual continues whilst a remainder exists. Pass `--assessment-date` if an assessment has already issued; a receipt on or after that date does not reduce the final shortfall in this estimate.

The uplift starts at 60% and falls 20 points where the clean-history test is met, and another 40, 35, 30 or 15 points according to voluntary-disclosure timing. For QE days through 30 June 2028, the transitional clean-history lookback begins on 1 July 2026 rather than reaching back a full 24 months. The report shows both ends of the range because the ATO, not this tool, decides which reductions apply. Read the low figure carefully: it assumes both a clean history and a voluntary disclosure lodged within 30 days of the payday, so for an old payday with no disclosure already lodged the real floor is higher.

## What it does not do

- **Choice loading** (25% of contributions paid in breach of choice of fund, capped at $1,200) is not estimated. You cannot see a choice breach in a pay run.
- **The maximum contributions base** ($270,830 a year per employer for 2026-27) is not applied, because it needs each employee's cumulative earnings for the year. Contributions for people earning above it may show a larger shortfall than the law requires.
- **The late payment penalty** and interest on an unpaid assessment sit after assessment and are out of scope.
- **Exceptional circumstances determinations** under s 18C(2) item 3 are not detected. If one covers you, your deadline is later than what you see here.
- **Paydays before 1 July 2026** stop the run. Those are governed by the old quarterly law and this tool does not model it.
- **Fund deeds, enterprise agreements and awards** can require payment earlier than the SG rules. This tool only tests the SG charge.
- **Qualifying-earnings and termination classifications** are not decided. LCR 2026/D1 remains draft, SGD 2026/D1 (draft, 2 September 2026) covers the labour payments under SGAA s 12(3) contracts that s 10A(1)(d) counts, and the input contains an operator-provided SG amount, not raw pay components.
- **Assessment rounding** is not reproduced. The tool displays report components to cents with `ROUND_HALF_UP`; TAA 1953 s 16B applies a 5-cent down-round only to the Commissioner's final assessed SG charge. Exposure figures are experimental estimates.

The ATO assesses the SG charge; figures here are experimental estimates that exclude the components listed above. LCR 2026/1, 2026/2 and 2026/3 are final, whilst LCR 2026/D1 remains draft and may change after the pending appeal. Check anything material against current ATO guidance and calculators, and get advice for your circumstances.

PCG 2026/1 sets out how the ATO will allocate compliance resources for paydays up to 30 June 2027. Fixing a late contribution quickly lowers the chance of review. It does not remove the liability: the Commissioner has no discretion to waive the charge once a shortfall is known (PCG 2026/1 paragraph 11).

Those are the things the tool never attempts. Separately, [LIMITATIONS.md](https://github.com/ryanduguid/australian-accounting/blob/main/packages/payday-super-checker/LIMITATIONS.md) records the cases where it does produce a figure that you should not read at face value, naming what stays correct in each.

## Which table produced the interest

`exceptions.json` in an evidence pack carries a `manifest` naming the
statutory rate tables the run consumed, each with the SHA-256 of the text that
was read:

```json
"manifest": {
  "rate_table_uris": [
    { "uri": "data/gic_rates.json", "sha256": "243e64b5..." }
  ]
}
```

The table is compiled into the binary. The digest is taken over its decoded
text, so a CRLF checkout and an LF checkout of the same reviewed table agree,
and it matches the digest Python checker 0.2.2 recorded for the same table. The prose provenance line in
the report says which quarters the table covers; the digest says whether it is
the same table, which is the question a reviewer reopening the pack months
later actually has. `rates.json` supplies reference values for the ordinary
CLI console summary. Evidence-pack mode does not use that table, so it is
absent from the manifest.

## Keeping it current

Everything that goes stale lives in `data/` and is compiled into the binary, so rebuild after changing it.

- `gic_rates.json` : the general interest charge rate, which the ATO resets every quarter. Each entry records where the figure came from and when that was checked. Update it each quarter and rebuild. A row whose notional earnings period runs past the last quarter in the file keeps its verdict, its days late and its shortfall, which are decided without a GIC rate, and carries no SG charge estimate: the notional earnings, both uplift figures and both SG charge columns are left empty, and the row's caveat names the last quarter on record. Pass `--allow-stale-gic` to estimate those days at the last known rate instead; the report then says it did, and the estimate compounds a rate the ATO has not published.
- `rates.json` : SG rate, concessional cap, maximum contributions base, per financial year, with the same source and checked-date fields.
- `business_days.json` : national non-business days plus `unresolved_days`, the 8 official jurisdiction URLs and their check date. Regenerate from the repository root with `uv run --locked python packages/payday-super-checker/tools/generate_calendar.py > packages/payday-super-checker/data/business_days.json`, which uses the lock-pinned development environment, then check every line against those official pages before shipping. Raw generator output deliberately sets `verified_until` to 1 July 2026 and `official_sources.checked` to null; a human reviewer must record the check date and raise the horizon only as far as every jurisdiction's official material supports. Regional holidays and WA Show Day from 2028 are excluded, whilst the 4 unresolved 2026 weekdays sit in `unresolved_days`. Unconfirmed dates are reference-only and do not extend a deadline until an official override confirms them.

The 4 `unresolved_days` entries (`2026-09-28` WA King's Birthday, `2026-11-03` Melbourne Cup Day, `2026-12-24` Christmas Eve evening and `2026-12-31` New Year's Eve evening) fail closed whenever they can shift an outcome, withholding fixed due dates and SG charge figures until an official reading or `--holidays-override` resolves them. Regional holidays and WA Show Day from 2028 stay business days because official pages confirm they do not apply throughout their State. The override exists for newly proclaimed or operator-confirmed whole-of-jurisdiction dates and for a later official calendar.

## Tests

```bash
cargo test --locked
```

`tests/parity.rs` replays the Python 0.2.2 tests' engine calls and command runs, and generated ones, from frozen Python results. `tests/BEHAVIOURS.md` maps each Python test to its Rust coverage. The property tests are seeded Rust tests over the fast-check properties' input domains, and they hold how an answer must move when one fact moves. `tests/evidence_states.rs` walks every combination of a single row's evidence, and of a return's dated trail, against the tables here, so each of those states reaches one verdict or a refusal. It sends one line at a time and asserts the verdict alone: item 4 alignment across lines, the transition path and `horizon_verdicts` are outside it and stay with `tests/parity.rs`. `tests/authority.rs` holds the ATO's Payday Super Examples 1 to 4 and 6.

The suite pins the ATO's own worked examples: a first payday of 9 July 2026 falling due 7 August 2026, and notional earnings on a payday whose usual period ends 18 June 2027 starting to accrue on 19 June 2027. It also pins the traps that make this hard, including the Ekka staying a business day, deadlines that must not change when you reorder rows in the CSV, and the leap-year divisor in the interest calculation. Test data is synthetic. Never commit client payroll data to this repository; `.gitignore` blocks the usual formats, case-insensitively.

## Licence

Ryan Duguid's code is licensed under [AGPL-3.0-or-later](LICENSE) with [section 7(b) attribution terms](NOTICE). If you redistribute this work or build on it, keep the copyright notices in [NOTICE](NOTICE).

Versions released before this change keep the licences they were released with, including any future grants under those terms.

<sub>Experimental review aid, not a compliance determination or tax, legal or financial advice; using it creates no professional relationship. Ryan Duguid is not a registered tax agent or BAS agent. Support covers software issues reproduced with fabricated data: do not send taxpayer information or ask for advice, return preparation, tax-treatment confirmation or lodgement. See [DISCLAIMER.md](DISCLAIMER.md).</sub>
