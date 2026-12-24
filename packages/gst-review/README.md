# GST Review

GST coding and BAS reconciliation review aids for bookkeepers and accountants.
The Rust `gst-review` command reads supplied facts, contacts no service, writes
no files and lodges nothing. Version 1.0.0 is the first native release. The former Python import
package `gstreview` is removed from this checkout. Aus Accounting MCP still uses
the published `gst-review==0.1.0` until its separate migration.

With Rust 1.99, build and run locally:

```sh
cargo build --locked --release
target/release/gst-review --api-help
target/release/gst-review review-coding < coding.json
target/release/gst-review reconcile-bas < bas.json
```

The root command also accepts `au-accounting gst-review review-coding` and
`au-accounting gst-review reconcile-bas`. `.github/workflows/release-gst-review.yml`
publishes attested prebuilt binaries on GitHub Releases, in the layout the Cargo
binstall metadata names.
`pip install gst-review==1.2.1` installs this command from
the final PyPI release, which does not have the PAYG withholding, statement total,
year to date and graded checks below. Keep the `==1.2.1`: on a platform without a
wheel, a plain `pip install gst-review` can install an old Python version without a
warning.
Pin `gst-review==0.1.0` for the Python package.

## JSON boundary

Each command takes one JSON object on stdin, up to 8 MiB. Success prints one JSON
result on stdout and exits 0. Invalid inputs print `error: ...` on stderr and exit
2. An output stream failure exits 1. Help and version need no input. Output is
UTF-8 with LF line endings on every platform.

Amounts are decimal strings, parsed exactly with Python Decimal syntax. They must
be finite, have at most 2 decimal places and have magnitude at most `1e12`.
Trailing zeros count: `"1.000"` is refused. Strings are limited to 8,192 bytes per
amount. JSON numbers are refused for money. Calculations use a private 40-digit,
half-even context; the caller's precision is restored afterwards. Signed zero,
scale and scientific formatting are retained in reported amounts.

Dates are canonical `YYYY-MM-DD` strings in years 0001 to 9999. A date field cannot
contain a time. Optional dates may be absent or null. Objects represent the former
dataclasses; arrays retain input order. Flags are JSON booleans, with null allowed
only for `supplier_registered`. `supplier_abn` is a string or null. Unknown
object fields are ignored, like the existing native engine adapters. Code tables
map strings to the categories below; an explicit empty object replaces all
defaults. Null or an omitted table uses the defaults in
[src/constants.json](src/constants.json).

This JSON mapping is new. The former library accepted Python `Decimal`, `date`
and dataclass instances. Python import and packaging identity checks do not apply
to the Rust command. Its reported `engine_version` is `1.0.0`; the frozen oracle
reports `0.1.0`. The `supplier_abn_invalid` state is new. Other review results and
validation messages are preserved.

## Coding review

```json
{
  "lines": [
    {"id":"out","entity":"Alder","date":"2026-08-04","amount":"-5000.00"},
    {"id":"in","entity":"Birch","date":"2026-08-05","amount":"5000.00"}
  ],
  "registrations": {
    "Alder":{"registered_from":"2024-07-01"},
    "Birch":{"registered_from":null}
  },
  "match_window_days":3
}
```

`lines` and `registrations` are required. Each line needs `id`, `entity`, `date`
and `amount`. Optional fields are `description` (default empty), `account`,
`gst_code`, `confirmed` (default false), `suggested_account`,
`suggested_gst_code`, `supplier_registered` and `supplier_abn`. Other optional
values default to null. Each registration needs `registered_from`, which may be
null for never registered, and may supply `registered_to`. Both boundaries are inclusive.
Every line's entity needs registration facts.

Each line receives the first applicable state in this order:

| State | Meaning |
| --- | --- |
| `unknown_gst_code` | The supplied code has no known treatment. |
| `gst_differs_from_registration` | A taxable code conflicts with entity registration or the supplied status of an outgoing payment's supplier. |
| `supplier_abn_invalid` | The supplied supplier ABN fails ABN Lookup's format and check digit test. |
| `between_entities` | An opposite amount in another supplied entity is a likely transfer. |
| `coded` | An account and GST code are confirmed. |
| `suggested` | Coding is proposed but unconfirmed. |
| `nothing_suggested` | No coding is proposed. |

Negative amounts are money out. The actual GST code takes precedence over a
suggested code, including an actual empty string. `gst_codes` maps codes to
`taxable`, `gst_free`, `input_taxed` or `outside_gst`. Defaults cover common Xero
and MYOB AU codes. A confirmed line needs an account and GST code.

A supplied `supplier_abn` must be 11 ASCII digits, optionally separated by spaces,
that pass the modulus 89 test in ABN Lookup's
[Format of the ABN](https://abr.business.gov.au/Help/AbnFormat). An omitted or null
ABN is not checked. When any line supplies one, a warning adds that a valid check
digit proves neither that the number was issued to anyone or is active, nor that
an entity is registered in the Australian Business Register or registered for GST.

Pairing is greedy in line order, one to one across entities, within
`match_window_days` (default 3, integer 0 to 31). It uses numeric Decimal equality,
prefers the nearest date and breaks equal-distance ties by candidate input order.
Zero amounts never pair. Pair discovery precedes state selection, so a registration
conflict can outrank a pair on one side. The example pairs `out` and `in`.

Results include each line's state, reason, counterpart and cited sections, counts
in state order, used registration facts, the code table, `not_decided`, sources,
source-check date and warnings. The review does not establish whether an entity
was required to register, the merits of a GST treatment, the nature of a transfer
or whether suggested coding is correct. Refunds, reversals and creditable
importations are not distinguished from other lines.

## BAS reconciliation

```json
{
  "basis":"cash",
  "lines":[
    {"id":"inv-101","side":"sale","gross":"1100.00","gst":"100.00",
     "gst_code":"GST","invoice_date":"2026-07-14","payment_date":"2026-07-30"},
    {"id":"inv-102","side":"sale","gross":"550.00","gst":"50.00",
     "gst_code":"GST","invoice_date":"2026-09-25","payment_date":"2026-10-06"}
  ],
  "periods":[{"label":"2026-Q1","start":"2026-07-01","end":"2026-09-30"}],
  "lodged":{"2026-Q1":{"G1":"1650","1A":"150"}}
}
```

`basis`, `lines`, `periods` and `lodged` are required. Each line needs `id`, `side`
(`sale` or `purchase`), `gross`, `gst`, `gst_code` and `invoice_date`.
`payment_date` is optional. Gross includes GST; both amounts are negative for a
credit note. GST must share the gross amount's sign and cannot exceed its magnitude.
Periods need unique non-empty labels, start and end dates. Their inclusive date
ranges cannot overlap. Results preserve supplied period order.

On `cash`, attribution follows payment. On `accruals`, it follows the earlier of
invoice and payment. Each period's `timing` lists lines invoiced in it but
attributed elsewhere, or unpaid on cash. Unpaid and outside-period lines are
listed before GST placement, so an unknown code on such a line does not refuse
the reconciliation.

`bas_codes` maps codes to `taxable`, `capital`, `gst_free`, `capital_gst_free`,
`export`, `input_taxed` or `excluded`. Excluded lines still count as attributed
and appear in `kept_out`. Any attributed line that cannot be placed, including
an unknown code, capital sale, export purchase or GST on a GST-free code, refuses
the entire reconciliation with ordered diagnostics.

G labels include GST unless `g1_includes_gst` is false; that choice applies to
every G label. Labels appear in order `G1,G2,G3,G10,G11,1A,1B`. Ledger totals
round towards zero to whole dollars before comparison. Lodged figures must be
whole non-negative dollar amounts. Each label reports:

| Status | Result |
| --- | --- |
| `matches` | Whole-dollar ledger and lodged amounts agree. |
| `differs` | Reports their difference and contributing line IDs. |
| `not_reported` | No lodged amount for this label. |
| `negative_ledger` | Ledger total is negative; reports contributing IDs without a comparison. |

The example reports G1 difference `-550`, 1A difference `-50` and timing line
`inv-102`. Results also list `not_lodged`, `no_ledger_lines`, `outside_periods`
and `unpaid`, facts, limitations, sources and warnings. A present lodged period
`{}` is distinct from an absent period.

Optional inputs extend BAS reconciliation without changing default output when omitted or null:

- `trace_all` (boolean): attach every contributing line ID to every BAS label, including `matches` and `not_reported` labels for pre-lodgement workpaper tracing; records `facts_used.trace_all` when explicitly supplied.
- `bank_reconciled` (boolean) and `unreconciled_bank_lines` (array of unique non-empty bank-feed IDs): emit top-level `hold` and `hold_reasons` (plus `unreconciled_bank_lines` when supplied and `facts_used.bank_reconciled` when supplied). `hold` clears to `false` only when `bank_reconciled` is `true` and no unreconciled bank-feed IDs are supplied. Appends a disclosure to `not_decided` noting that bank feed reconciliation is caller-supplied.
- `gst_group_members` (array of at least 2 unique non-empty entity names): requires a matching `entity` on every supplied line (including unpaid and outside-period lines) and reads optional `counterparty_entity` (absent or `null` is treated as external; both fields are also validated as non-empty strings or `null` if supplied without `gst_group_members`). Attributed lines whose `counterparty_entity` is another group member bypass `bas_codes` placement, are recorded in each period's `intra_group_excluded` list and are excluded from consolidated group labels and external-only `by_member` totals under Division 48 of the *A New Tax System (Goods and Services Tax) Act 1999* (Cth) (ss 48-40, 48-45, 48-55 and 48-60). Records `facts_used.gst_group_members` and `facts_used.gst_group_authority`, and appends Division 48 eligibility, mid-period membership and statutory exception disclosures (ss 48-10, 48-40(2)(a)(i)-(ii), 48-45(3), 48-51, 48-52, 48-60, 84-5) to `not_decided`.
- LI 2023/32 (`F2023L01284`) turnover-banded error-correction limit check (`check_error_correction`, `current_gst_turnover`, `correction_lodgment_date`, optional `holidays` and per-period `due_date`): evaluates whether whole-dollar net GST differences (`1A` minus `1B`) on lodged periods fall within the *A New Tax System (Goods and Services Tax) (Correcting GST Errors) Determination 2023* (LI 2023/32, F2023L01284) s 6(b) period start (`2012-07-01` or later) and s 7 turnover-banded debit error time limits (18 months under `$20,000,000`, 12 months from `$20,000,000`, shifted past weekends and stated `holidays` under *Acts Interpretation Act 1901* ss 2G(2) and 36(1)-(3)) and net debit error value limits (`<$12,500`, `<$25,000`, `<$50,000`, `<$100,000`, `<$560,000`). Refuses whenever LI 2023/32 evaluation is triggered without `current_gst_turnover`, without `correction_lodgment_date` or without `due_date` on any lodged period. Emits top-level `error_correction`, appends the F2023L01284 source URL and records unverified s 4 (definition of 'error', paras (a)-(b)), ss 6(c)-(e), 7(a) and 8 conditions in `not_decided`.
- `payg_withholding` (object): compare labels W1 to W5 and 4 with payroll totals, as described below.
- `activity_summary` (object): compare 8A, 8B, 9 and the other labels they add, as described below.
- `year_to_date` (object): compare the lodged periods with the ledger's totals for the year, as described below.
- `graded_checks` (boolean): list every comparison with a grade, as described below.

### PAYG withholding

Supply `payg_withholding` to check the withholding labels beside the GST labels. `lodged`
then also accepts `W1`, `W2`, `W3`, `W4`, `W5` and `4`:

```json
{
  "basis":"accruals",
  "lines":[],
  "periods":[{"label":"2026-Q1","start":"2026-07-01","end":"2026-09-30"}],
  "lodged":{"2026-Q1":{"W1":"90000","W2":"18000","W4":"470","W5":"18470","4":"18470"}},
  "payg_withholding":{
    "2026-Q1":{"payroll":{"W1":"90000.90","W2":"18000.90","W3":"0.00","W4":"470.90"}}
  }
}
```

Each period in `payg_withholding` has its own `payroll` totals to the cent:

| Label | Total |
| --- | --- |
| `W1` | Salary, wages and other payments. |
| `W2` | Withheld from the payments at W1. |
| `W3` | Other amounts withheld, not in W2 or W4. |
| `W4` | Withheld because no ABN was quoted. |

Supply `"0.00"` where the total is nil: a missing total is reported as `not_supplied`,
never as nil. Each total is rounded down to whole dollars, then W5 and 4 add the rounded
W2, W4 and W3. In the example W1, W2, W4, W5 and 4 match, and W3 is `not_required`: its
total is nil and its box is blank.

Each period gains `payg_withholding.labels`, with these statuses:

| Status | Result |
| --- | --- |
| `matches` | Whole-dollar payroll and lodged amounts agree. |
| `differs` | Reports the difference. |
| `not_supplied` | No payroll total was supplied for this label or for part of its sum. |
| `not_reported` | The whole-dollar payroll total is above 0 and the lodged label is blank. |
| `not_required` | The label is blank, and its whole-dollar total is 0 or a fact below says it can be blank. |
| `should_be_blank` | A large withholder completed a label other than W1. |

`payg_withholding.sums` checks the lodged statement against itself: W5 against W2, W4 and
W3, and 4 against W5. Blank parts add nothing and are named in `left_blank`. If every part
is blank, the sum is `not_supplied`.

A period may also state these facts, which the engine does not work out:

- `large_withholder`: true for a client that completes only W1.
- `single_touch_payroll`: true for a client that no longer needs to report W1.
- `summary_section`: false for a statement that asks only for PAYG withholding. It has no
  label 4 and may have no W5, so either can be blank. Its total goes at 9, which only
  `activity_summary` compares.

A period with payroll totals and nothing lodged is listed in `not_lodged`. A period lodged
with withholding labels only, and no GST in the ledger, is left out of the LI 2023/32 check.
With payroll totals it is also left out of `no_ledger_lines`.

The meanings, rounding and sums come from the ATO's
[PAYG withholding instructions](https://www.ato.gov.au/businesses-and-organisations/preparing-lodging-and-paying/business-activity-statements-bas/pay-as-you-go-payg-withholding),
read on 24 December 2026.

### Statement totals

Supply `activity_summary` to check 8A, 8B and 9 and the labels they add. `lodged` then also
accepts those labels. This quarter has wages, a PAYG instalment, a fuel tax credit and a
refund at 9:

```json
{
  "basis":"accruals",
  "periods":[{"label":"2026-Q1","start":"2026-07-01","end":"2026-09-30"}],
  "lines":[
    {"id":"S1","side":"sale","gst_code":"GST on Income","gross":"22000.00","gst":"2000.00","invoice_date":"2026-08-01"},
    {"id":"P1","side":"purchase","gst_code":"GST on Expenses","gross":"275000.00","gst":"25000.00","invoice_date":"2026-08-02"}
  ],
  "lodged":{"2026-Q1":{
    "G1":"22000","G11":"275000","1A":"2000","1B":"25000",
    "W1":"90000","W2":"18000","W4":"470","W5":"18470","4":"18470",
    "5A":"2500","7D":"310","8A":"22970","8B":"25310","9":"2340"
  }},
  "payg_withholding":{
    "2026-Q1":{"payroll":{"W1":"90000.90","W2":"18000.90","W3":"0.00","W4":"470.90"}}
  },
  "activity_summary":{"2026-Q1":{"5A":"2500.75","7D":"310.40"}}
}
```

The ledger lines give 1A and 1B, and `payg_withholding` gives 4. With deferred GST at 7A,
include the matching credit at 1B as a purchase line. Supply the rest to the cent from the
client's workings:

| 8A adds | 8B adds | Amount |
| --- | --- | --- |
| `1C` | `1D` | Wine equalisation tax, payable or refundable. |
| `1E` | `1F` | Luxury car tax, payable or refundable. |
| `5A` | `5B` | PAYG income tax instalment, or the credit from varying it. |
| `6A` | `6B` | FBT instalment, or the credit from varying it. |
| `7` | | Deferred company or fund instalment. |
| `7A` | | Deferred GST on imports. |
| `7C` | `7D` | Fuel tax credit over claim, or fuel tax credit. |

Each figure is rounded down to whole dollars before it is added. In the example 8A is
2,000 + 18,470 + 2,500 = 22,970, 8B is 25,000 + 310 = 25,310 and 9 is 2,340, `refundable`.

Each period gains `activity_summary.labels`, with the statuses `matches`, `differs`,
`not_supplied`, `not_reported` and `not_required` as above, and:

- 8A and 8B name in `not_supplied` each label whose amount is not known: lodged with no
  figure behind it, supplied as null, a negative ledger total, or 4 when only some of the
  withholding was supplied or lodged. The total is then `not_supplied`, and so is 9.
- 8A and 8B name in `left_blank` each label neither lodged nor supplied, which adds nothing.
  With no figure behind any label, the total is unknown, not nil.
- A blank 8A or 8B is `not_required` with fewer than 2 amounts to add. Some forms ask for it
  even then.
- 9 has a `direction`, `payable`, `refundable` or `nil`, and a `lodged_direction` from the
  statement's own 8A and 8B. If they are opposite, 9 `differs` by the sum of the 2 amounts.
  9 has only a whole-dollar figure, because the ATO nets whole dollars.

`activity_summary.sums` checks the lodged statement against itself: 8A and 8B against their
labels, and 9 against 8A less 8B. If 8A or 8B is blank, 9 is checked against its labels.
`{"2026-Q1":{}}` runs these checks with no figures supplied.

Where `summary_section` is false, W5 takes the place of 4, or W2, W4 and W3 do if W5 is
blank. A period lodged with no GST label stays in the LI 2023/32 check if it has 7A, or an
8A, 8B or 9 that its other labels do not explain, because either may include GST.

The sums come from the ATO's sample statements, listed in `sources`, read on 24 December 2026.
Forms differ in the labels they print, and some have no 9. The engine does not decide which
form a client has.

### Year to date

Supply `year_to_date` to check every lodged period and the current draft against the ledger's
totals for the year. It names each period and label that no longer agrees. Add this to a
request that has `payg_withholding`, and whose `periods` and `lodged` hold both quarters:

```json
"year_to_date":{
  "start":"2026-07-01","end":"2026-12-31","draft":"2026-Q2",
  "ledger":{"1A":"351.20","W1":"11000.00"}
}
```

- `start` and `end`: the periods between them must cover those dates exactly, with no gap.
- `draft` (optional): the period not lodged yet. Put its figures in `lodged` with the others.
  The LI 2023/32 check leaves it out, because it holds no error in an earlier statement. If
  no other period is lodged, that check has no `periods` and has checked nothing.
- `ledger`: the ledger's totals for the year to the cent. It takes the GST labels, W1 to W4 if
  `payg_withholding` is supplied and the labels that `activity_summary` accepts if that is
  supplied. `{}` is enough for either. Leave out a total that is not known or is negative.

W5, 4, 8A, 8B and 9 only add other labels, so they have no row for the year. Check them in each
period's own results. `year_to_date.labels` has a row for each other label that is lodged, has a
total for the year or has a whole dollar in a period's ledger figure:

| `status` | Meaning |
| --- | --- |
| `matches` | The lodged figures add to the ledger total, and every period agrees. |
| `total_only` | They add to the total, but the periods in `no_period_figure` were not checked. |
| `differs` | They do not add to the total, or a period differs. |
| `offsets` | The year agrees only because the differences in `changed` cancel out. |
| `not_supplied` | A ledger total, a lodged period or an amount the ATO does not want is missing. |
| `not_reported` | The ledger has an amount and no period lodged the label. |
| `not_required` | There is nothing to report, or the ATO does not want the label. |

`changed` names each period whose own ledger figure differs from what was lodged, whatever the
status. That includes a negative ledger figure, though no label can be lodged as a negative.
The year does not repeat a period's `should_be_blank`.

Each period is rounded down to whole dollars, so lodged figures can add to less than the
ledger total. The engine works out the cents dropped, and allows up to $0.99 for each period
in `no_period_figure`, which has no ledger figure of its own. `not_in_periods` is the part of
the ledger total that the periods' own figures do not explain. If a label `differs` and
`changed` is empty, that part is the cause, not what was lodged.

If September's GST rose by $50.00 after the first quarter was lodged, 1A is `differs` by
`51.20`, which includes $1.20 of dropped cents, and `changed` names `2026-Q1` with a
difference of `50`. The engine cannot tell a later change from a figure that was wrong when
lodged, and does not decide whether to revise the statement.

### Graded checks

Set `graded_checks` to true for 1 list of every comparison in the output, ready for a
workpaper. It grades the results described above and works out nothing new.

| `grade` | Meaning |
| --- | --- |
| `PASS` | The figures agree, or the bank reconciliation was stated to be complete. |
| `FAIL` | Figures differ, an amount was left blank, a label should be blank, a limit is passed or the bank reconciliation is not complete. |
| `WARN` | Something is missing, unusual or was not compared, so a person needs to look. |
| `INFORM` | A fact to know, which is not a difference. |

This is the check for a quarter whose 1A was lodged as $90:

```json
{
  "check":"gst","period":"2026-Q1","label":"1A",
  "grade":"FAIL","reason":"The lodged figure differs.",
  "figures":{
    "ledger":"100.00","ledger_whole_dollars":"100","lodged":"90",
    "difference":"10","lines":["S1"],"status":"differs"
  },
  "preparer":null,"reviewer":null
}
```

- `check` is `gst`, `payg_withholding`, `activity_summary`, `year_to_date`,
  `error_correction`, `bank_reconciliation` or `lodged`, or names a list of lines or periods:
  `lines_kept_out`, `timing`, `intra_group_excluded`, `outside_periods`, `no_ledger_lines` or
  `unpaid`. The statement's own sums end in `_sum`.
- `figures` holds the result that was graded, with its line IDs where it has them.
- `period` or `label` is null where a check covers more than one.
- A blank G1, G2, G3, G10, G11, 1B, 8A, 8B or 9 with an amount is `WARN`, because some
  statements do not ask for it and the engine is not told which statement the client has.
- An `activity_summary` label that is not known has no check of its own. 8A or 8B is `WARN`
  and names it. A section with nothing supplied or lodged has no checks.
- `error_correction` grades the net GST error of each period. 1A and 1B can both be wrong and
  have no net error, so read their own checks too.
- `counts` has the number of checks with each grade.

`preparer` and `reviewer` are always null, for people to complete. The engine does not sign
off, lodge or say that a statement is ready. A list with no `FAIL` does not show that the
figures agree: read each `WARN`, which can mark a figure that is missing or was not compared.

Without LI 2023/32 error-correction inputs, the engine does not decide whether a difference needs a revised BAS; even with those inputs, it evaluates only the s 6(b) start date and s 7(b)-(c) turnover-banded time and value limits on caller-supplied facts. It does not decide whether a code is right or which basis applies. Cash part payments need one line per payment. Other labels, adjustments and GST on imports are outside scope.

## Sources and checks

The Rust port retains the Python engine's GST Act and ATO links, limitations and
`source_checked` value `2026-10-19` from [src/constants.json](src/constants.json).
Port qualification checks implementation parity, not a fresh legal-source review.
Recheck current authoritative sources before relying on the software.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

The native suite contains every call from all 77 original behavioural cases,
full expected results and refusal messages, plus order, context, tie, malformed
input and physical command checks. Fixture provenance and adaptations are in
[tests/fixtures/README.md](tests/fixtures/README.md). No Python interpreter is
needed to run the native suite. See [RELEASE_NOTES.md](RELEASE_NOTES.md) and
[RELEASING.md](RELEASING.md).

<sub>Experimental review aids, not tax, legal or financial advice or return preparation; obtain human review before relying on an output. Ryan Duguid is not a registered tax agent or BAS agent. Support covers software issues reproduced with fabricated data: do not send taxpayer information or ask for advice, return preparation, tax-treatment confirmation or lodgement. See [DISCLAIMER.md](DISCLAIMER.md).</sub>
