# Division 7A loan review

```
+----------------------------------------------------------------------+
|                       Division 7A loan review                        |
+----------------------------------------------------------------------+
|          ITAA 1936 Div 7A: s 109N terms, s 109E repayments           |
+----------------------------------+-----------------------------------+
| DR  what it gives you            | CR  what it needs                 |
+----------------------------------+-----------------------------------+
| s 109N(2) benchmark rate         | loan register CSV                 |
| s 109N(1) verdict, limb by limb  | the year of income to review      |
| s 109E minimum yearly repayment  | operator-asserted statutory facts |
| shortfall and exposure flag      | a reviewed rate for that year     |
| statutory trace to re-perform    | a human to decide the rest        |
+----------------------------------+-----------------------------------+
```

<div align="center">

[![tests](https://github.com/ryanduguid/australian-accounting/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ryanduguid/australian-accounting/actions/workflows/ci.yml)<br>
[![License: AGPL-3.0-or-later](https://img.shields.io/badge/License-AGPL--3.0--or--later-66023C?labelColor=000000&style=flat&color=66023C)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.99-66023C?logo=rust&logoColor=E5E4E2&labelColor=000000&style=flat&color=66023C)](https://www.rust-lang.org/)

</div>

Division 7A Loan Review 1.0.2 is a standalone Rust binary, command `div7a-loan-review`.
It replaces the Python `div7a-loan-review` 0.3.2 package and its `div7aloan` import API.

v1 reviews the s 109N terms of a private-company loan and the s 109E minimum
yearly repayment for an **operator-supplied amalgamated loan**. A register row
does not form amalgamated loans; the `review-register` JSON command does, from a
[list of constituent loans](#amalgamated-loans-from-constituent-loans). It does not
classify payments, does not do unpaid present entitlements and does not apply
s 109RB.

The `australian-accounting` repository contains the maintained source. The
`div7a-loan-review` command name remains; the `div7aloan` import package is
removed, and its functions are JSON stdin subcommands (see [JSON API](#json-api)).

**A rising benchmark rate raises the minimum yearly repayment on existing
complying loans, not just on new ones.** s 109E(6) uses the *current* year's
benchmark rate, not the rate written into the agreement. A 7-year loan
signed in 2021-22 at 4.52% is measured for 2026-27 against 8.77 per
cent, and the repayment that was right when it was written is no longer
enough. Nothing in the process tells you. A loan that has met its repayments
for 4 years can fall short in the fifth on unchanged terms.

No install, just the rates and the reasoning:
<https://duguid.com.au/rates/div7a-benchmark-rate/>

Citation: [`CITATION.cff`](CITATION.cff); last Python release:
[`v0.3.2`](https://github.com/ryanduguid/australian-accounting/releases/tag/div7a-loan-review/v0.3.2).
The Rust 1.0.2 binary ships on GitHub Releases and is the final PyPI release.

---

## What it does

Three questions, one job.

1. **`rate`**: the s 109N(2) benchmark interest rate for a year of income,
   with provenance: RBA table, series, month and the date this repository
   last reviewed the figure.
2. **`gate`**: whether a loan meets every limb of s 109N(1), on facts the
   operator asserts. Written agreement, terms in place before the lodgment
   day, interest rate at or above the benchmark, term within the s 109N(3)
   maximum.
3. **`myr`**: the s 109E(5) minimum yearly repayment for a later year of
   income, the payments applied against it, and any shortfall.

`review` runs the gate and the repayment together over a register.

## What it refuses

These are features. The engine returns `UNKNOWN` or `REFUSED` with a reason
rather than a number it cannot stand behind.

| Refused | Why |
| --- | --- |
| Forming an amalgamated loan while a fact about a constituent loan is missing | s 109E(3). A register row takes the unpaid balance at the end of the previous year from the operator. A [list of constituent loans](#amalgamated-loans-from-constituent-loans) is formed into amalgamated loans, but one that an `UNKNOWN` loan could belong to is `UNKNOWN`. A loan that was refinanced (s 109N(3A) to (3D)) or secured and extended (s 109E(3A)) is always `UNKNOWN` there. |
| A remaining term longer than the maximum term, on a loan the gate passed | In a register review, the row's security facts give the s 109N(3) maximum term, before any s 109N(3A) to (3D) reduction, which can only shorten it. Each constituent loan is one s 109N saves (s 109E(3)(b)), so its term is within that maximum (s 109N(1)(c)), and the constituent loans share one maximum term (s 109E(3)(c)). The s 109E(6) remaining term, the longest constituent term less the years since the loan year, cannot be longer. Where the security facts are unknown, nothing is refused. Enter a loan secured and extended under s 109E(3A) as the new amalgamated loan s 109E(3B) creates, with its 25-year security facts; see the [extended loan](#a-loan-extended-under-s-109e3a) note for its term. |
| A remaining term longer than the loan's own term, on a loan the gate passed | The s 109E(6) remaining term is the longest constituent-loan term less the years since the loan year, so it cannot be longer than that term, and a longer one gives a lower repayment than the Act requires. A register review refuses a row whose remaining term, rounded up, is longer than its `maximum_term_years` rounded up. The `minimum-yearly-repayment` JSON command and `derive` apply this limit and the next one when given `maximum_term_years`; without it a repayment figure carries a caveat that no limit was checked. They take no security facts, so they do not give the maximum-term refusal above; a gate that passed the same term has checked it against that maximum. |
| A remaining term longer than the loan's term less the years since the loan year, on a loan the gate passed | s 109E(6) paragraph (b) takes off 'the number of years between the end of the private company's year of income in which the loan was made and the end of the private company's year of income before the year of income for which the minimum yearly repayment is being worked out'. A register review refuses a row whose remaining term, rounded up, is longer than its `maximum_term_years` less those years, rounded up after the subtraction: a 7-year loan made in 2024-25 has at most 7 years remaining in 2025-26 and 6 in 2026-27. Without `year_loan_made` nothing is refused. Enter a loan secured and extended under s 109E(3A) with the year before the later year of income as `year_loan_made`, because s 109E(3B) treats the new amalgamated loan as made just before that year starts, and with the term the [extended loan](#a-loan-extended-under-s-109e3a) note gives. The count takes each year of income as 12 months (a substituted accounting period is outside v1): where the company's accounting period changed between the loan year and the year reviewed, the years counted can be out by part of a year, so a correct remaining term may be refused or one a year too long accepted. |
| A minimum yearly repayment for the year the loan was made | s 109E(1)(a) reaches a loan made 'in an earlier year of income'; s 109P puts an amalgamated loan outside s 109D in the year it is made. |
| A repayment figure for a loan that is not on s 109N terms | A constituent loan is one that would be a s 109D dividend apart from s 109N (s 109E(3)(b)), so a loan that fails s 109N is not one. Absent another Subdivision D exclusion, s 109D(1) treats it as a dividend in the year it was made (s 109D(1AA)). A schedule does not save it. |
| Whether a payment is a genuine repayment | s 109R turns on what a reasonable person would conclude about intention. The operator asserts the amount applied. Bank credits are not a substitute. |
| Computing the lodgment day | s 109D(6) is the earlier of the return's due date and the date of lodgement. That needs a lodgment-program date this engine does not hold. |
| s 109C payments | This engine is loans, not payments. |
| s 109F forgiven debts | Out of scope. |
| s 109T, s 109W, s 109C(3A) interposed entities | Out of scope. |
| s 109XA unpaid present entitlements, sub-trusts, PCG 2017/13, TD 2022/11 | Out of scope. See [*Bendel*](#unpaid-present-entitlements-after-bendel). |
| s 109RB Commissioner's discretion, s 109Q hardship, s 109RD extensions | Out of scope, and each can change the answer. |
| s 109Y distributable surplus | Not modelled. The shortfall is not the dividend; see below. |
| Loans made before 4 December 1997 | s 109D(5). `SKIPPED`, including the 1997-98 year that straddles the date. |
| Public companies | Outside scope. The operator must establish private-company status before using the gate, or mark the row with `out_of_scope_reason`; the engine does not classify lenders. |
| 'This looks like a dividend, call it s 109C or s 109D for me' | Characterisation is not arithmetic. |
| Interest accrued but not paid, offset accounts, set-off, journal-only repayments | Not payments this engine will count for you. |
| Any rate year not in the frozen table and not in a reviewed override | Fail closed. No extrapolation, no runtime scraping. |

An `UNKNOWN` is never softened into a best-effort guess, and never coerced to
`false`. A limb that has not been established is a different finding from a
limb that has failed, and only one of those is a breach.

### A loan extended under s 109E(3A)

Where a constituent loan of a 7-year amalgamated loan is secured by a mortgage
over real property in a later year of income and its term extended, s 109E(3B)
treats it as a new amalgamated loan made just before that later year starts.
Enter it with:

- `year_loan_made`: the year before the later year of income;
- its 25-year security facts, which give the s 109N(3) maximum term; and
- `maximum_term_years`: the loan's agreed term counted from when it was first
  made, which s 109E(3A)(e) caps at 25 years, less the time it had already run
  before the extension.

The ATO works the term this way: 'The maximum term of the loan becomes 25 years
less the period of the term already expired when the loan was unsecured'
([Loans by private companies](https://www.ato.gov.au/businesses-and-organisations/corporate-tax-measures-and-assurance/private-company-benefits-division-7a-dividends/in-detail/division-7a-loans),
last updated 2 July 2026, read 14 November 2026). s 109E(3A)(e) likewise counts
the period before the extension in the 25 years. A 7-year loan made on 1 July
2022 and extended on 1 July 2024 has run 2 years, so it is entered with
`year_loan_made` 2023-24 and, where the agreed term is the full 25 years, a term
of 23: its remaining term is 23 in 2024-25 and 22 in 2025-26; an agreed term of
20 is entered as 18. On a literal reading, s 109E(3B) and (6) would allow 25 in 2024-25,
a lower repayment than the ATO's working. The ATO does not say how a part year
already run is counted; the engine takes the term as entered and rounds it up.

## Unpaid present entitlements after *Bendel*

Scope note, read at source on 31 October 2026. It adds no calculation and changes no result.

**What the High Court decided.** In
[*Commissioner of Taxation v Bendel* [2026] HCA 18](https://www.hcourt.gov.au/cases-and-judgments/cases/decided/case-m472025),
decided on 10 June 2026, the appeal was dismissed 5 to 2 (Jagot and Beech-Jones JJ
dissenting). The copy read is subject to formal revision before publication in the
Commonwealth Law Reports. The majority held that a private company beneficiary that did not
call for payment of its unpaid present entitlements did not make a s 109D(3) 'loan' to the
trustee: there is no provision of financial accommodation under s 109D(3)(b) 'when a private
company does nothing' ([72]), and 'simply doing nothing, or acquiescing to the retention of
funds' is not a transaction that in substance effects a loan under s 109D(3)(d) ([74]). The
expanded definition still requires some form of obligation to repay ([76]). On that trust
deed and those resolutions, the amounts set aside were held on separate trusts and no
debtor and creditor relationship arose ([6], [57]).

**What it did not decide.** The Commissioner did not rely on Subdivision EA and its application
was not determined. The majority observed that the facts 'broadly correspond' with the
circumstances it addresses ([64]) and that the Commissioner had not suggested he could not
assess Mr Bendel under it ([84]); the ATO reads this as their Honours 'not determining the
issue' (statement, [28]). The reasons do not mention s 100A. The s 6-25 notice of contention
was unnecessary to consider ([86]).

**What the ATO says.** The
[Decision impact statement](https://www.ato.gov.au/law/view/document?DocID=LIT/ICD/M47/2025/00001)
of 26 June 2026 is the Commissioner's view, not the Court's holding. Where the company has
taken no relevant action, the Commissioner will not treat the entitlement as a s 109D loan,
whether or not it is held on a separate trust ([33]). Entitlements simply left outstanding
are not, 'without more', loans; entitlements made subject to complying loan terms are loans
and stay so, and a mistaken understanding of the law does not undo that ([34], [38]).
Subdivision EA and s 100A may still apply ([27], [35], [36]). The statement says TD 2022/11 will be withdrawn and other guidance
reviewed ([43], [44]); on 31 October 2026 the ATO's TD 2022/11 page says the ruling is being
reviewed, not that it has been withdrawn. Later guidance may change this note.

**What this tool still does not decide.** It takes the amalgamated loan's facts from the
operator and does not decide:

- whether an unpaid present entitlement, or any dealing with one, is a loan under s 109D(3);
- whether an amount is held on a separate trust, or a debt is owed, under a trust deed,
  resolutions and accounts;
- whether Subdivision EA, including s 109XA, or s 100A applies; or
- whether an earlier loan agreement over an entitlement should be treated differently, or
  whether an assessment can be amended or objected to.

A `COMPLYING` gate or a repayment figure on a supplied row says nothing about whether that
row should be a loan at all.

## The shortfall is not the dividend

Where the repayment falls short the engine reports an experimental
deemed-dividend exposure equal to the shortfall. Read it as a review aid.

s 109E(2) makes the dividend the shortfall **subject to s 109Y**, which caps
Division 7A dividends at the company's distributable surplus, and s 109E(1)(d)
removes the dividend entirely where s 109Q applies. Neither is modelled here,
and neither is s 109RB. This repository does not write 'the ATO will assess
$X', and neither should anything built on it.

## Next to a commercial Division 7A worksheet

A comparable commercial practice add-on announced on 15 July 2026 includes a
Division 7A worksheet. This engine has not been compared with that worksheet,
and nothing here describes how it calculates.

The 2 overlap on Division 7A loan review but do different jobs. That add-on
sits inside a practice's ledger and compliance workflow, with ATO
pre-population and AI extraction from bank and loan statements. This engine is
licensed under the [AGPL-3.0-or-later](LICENSE), runs
offline on a register you supply, shows the statutory trace
behind each figure and, for the cases listed under
[What it refuses](#what-it-refuses), returns `UNKNOWN`, `REFUSED` or `SKIPPED`
with a reason instead of a figure. A practice that uses a
commercial worksheet can re-perform a loan with it: run `review` over the same
register and year of income, then compare the benchmark rate, each s 109N(1)
limb, the minimum yearly repayment and the shortfall. A difference is a
question for the reviewer, not proof that either side is wrong.

## Next to the ATO calculator

On 7 October 2026 the minimum yearly repayment function of the ATO's
[Division 7A calculator and decision tool](https://www.ato.gov.au/calculators-and-tools/division-7a-calculator-and-decision-tool)
was run in its own web page against this engine on 12,800 fabricated cases:
the years of income 2019-20 to 2026-27, remaining terms of 1 to 25 years and
50 balances from $0.01 to $99,999,999.99. Every figure agreed to the cent. For
those years the calculator holds the same benchmark rates as this engine, and
it rounds its result half up to cents.
[docs/ato-calculator-comparison-2026-10-07.md](docs/ato-calculator-comparison-2026-10-07.md)
records the method, the files compared and what the comparison does not
establish.

On 13 November 2026 the calculator's interest function, from the same
unchanged files, was run the same way against `rollforward` on 2,000 fabricated
loans in their second year after the loan year: 250 for each year of income
from 2019-20 to 2026-27, with up to 6 repayments each, including repayments on
1 July, 30 June, 29 February and the same day. In 1,997 the interest, each
period's days and interest, the principal repaid and the closing balance agreed
to the cent. In the other 3 the repayments passed the opening balance and the
year's interest; the calculator shows a nil balance and this engine refuses.
[docs/ato-calculator-interest-comparison-2026-11-13.md](docs/ato-calculator-interest-comparison-2026-11-13.md)
records the method and its limits.

## Reviewer edge cases

`tests/verdict_cases.rs` runs the edge cases from a practitioner's published
review of another Division 7A calculator, as fabricated loans
([`tests/data/lodgeit-verdict-cases.json`](tests/data/lodgeit-verdict-cases.json),
attributed in [NOTICE](NOTICE)). Each has a case, a stated reason or both. The
reasons mark what stays with the operator. In particular, the balance a year
opens with is the operator's: repayments before the lodgment day for the loan
year reduce the amalgamated amount (s 109E(3)), and a shortfall that gave rise
to a dividend does not reduce the balance ([ATO ID 2013/36](https://www.ato.gov.au/law/view/document?docid=AID/AID201336/00001)).

In the first year after the loan year, the calculator's opening balance can be
lower than the balance at the end of the loan year. The ATO's guidance on
[loans by private companies](https://www.ato.gov.au/businesses-and-organisations/corporate-tax-measures-and-assurance/private-company-benefits-division-7a-dividends/in-detail/division-7a-loans)
and its calculator take the amount not repaid by the end of the loan year as
the original loan less the principal repaid before the company's lodgment day
for that year. Both still count every repayment made in the first year,
including those made before that lodgment day, towards that year's minimum
yearly repayment. A register row takes both figures from you;
[constituent loans](#amalgamated-loans-from-constituent-loans) give the same 2
figures from dated repayments. To reproduce the calculator in a register, put the reduced
balance in `amalgamated_loan_unpaid_at_end_of_previous_year` and include the
earlier repayments in `payments_applied_during_the_year`.

For example, take a $100,000 loan made in 2025-26 on a 7-year term, with
$20,000 repaid on 1 October 2026 and a lodgment day of 15 May 2027. For
2026-27 the calculator works on $80,000 and requires $15,772.78, which this
engine also gives on that balance. On the 30 June 2026 balance of $100,000 it
gives $19,715.97. Which balance applies is for the reviewer to decide.

## Excel workbook

No command line? [`workbooks/div7a-loan-review.xlsx`](workbooks/div7a-loan-review.xlsx)
runs the same review in ordinary worksheet formulas: paste the register, pick
the year of income, read each s 109N(1) limb, the gate verdict, the s 109E(6)
repayment and the shortfall per loan. REFUSED and UNKNOWN stay REFUSED and
UNKNOWN. It is macro-free, needs desktop Excel for Microsoft 365 or Excel
2024, and is held to this engine's answer by the repository's
`tests/test_div7a_workbook.py`. See
[workbooks/README.md](workbooks/README.md).

## Build and check

Install Rust with rustup, then run from this directory:

```sh
cargo build --locked --release
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The toolchain is pinned in `rust-toolchain.toml`. The executable is
`target/release/div7a-loan-review` (`.exe` on Windows); add that directory to
PATH or copy the executable to a directory on PATH. No Python runtime is needed.
`--version` prints `div7a-loan-review 1.0.2`.
`pip install div7a-loan-review==1.0.2` installs this command from
the final PyPI release. Keep the `==1.0.2`: on a platform without a wheel, a plain
`pip install div7a-loan-review` can install an old Python version without a warning.
Pin `div7a-loan-review==0.3.2` for the Python package.

## Use

```bash
div7a-loan-review rate --year 2026-27
```

```bash
div7a-loan-review gate --input examples/sample_loans_myr_met.csv
```

```bash
div7a-loan-review myr --input examples/sample_loans_myr_met.csv --year 2026-27
```

```bash
div7a-loan-review review --input examples/sample_loans_mixed.csv --year 2026-27
```

Add `--format json` for machine-readable output, `--trace` on `review` to
print the statutory trace for every row and `--rates-override FILE` to supply
a reviewed benchmark rate for a year outside the frozen table.

### Which year the gate reads its benchmark from

`gate` without `--year` anchors each row to its own `year_loan_made`.
`gate --year 2026-27` uses the nominated year's benchmark instead.

**The interest-floor interpretation is unresolved.** [ATO guidance](https://www.ato.gov.au/businesses-and-organisations/corporate-tax-measures-and-assurance/private-company-benefits-division-7a-dividends/in-detail/division-7a-loans)
requires the benchmark for each year of the loan. The model compares one
supplied rate with one selected benchmark. Its `COMPLYING` label does not
establish that the agreement satisfies the annual requirement. Review the
agreement and relevant years before relying on it. The [source review](docs/primary-source-review-2026-08-31.md)
preserves the earlier interpretation and records this conflict.

`review` always anchors the gate to `year_loan_made` and works the repayment
for `--year`. Because of the open point,
[constituent loans](#amalgamated-loans-from-constituent-loans) are also compared
with later years' benchmarks.

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Nothing exposed, nothing undecided |
| 2 | A shortfall, an undecided row or a loan not on s 109N terms |
| 1 | The input, the rate table or the override could not be read |

## The register CSV

One amalgamated loan per row. The run is refused if a required column is
absent: reading a missing column as blank would turn every absent fact into
`unknown` and produce a file of `UNKNOWN` verdicts that looks like a
considered review rather than a mis-shaped file.

Booleans are `true`, `false` or `unknown`. A blank cell is `unknown`. Amounts
and rates are decimal strings. Rates are fractions, so 8.77% is
`0.0877`, not `8.77`. Years of income are written `2026-27`.

The file is read as UTF-8, with or without a byte order mark. A register saved
in another encoding, such as UTF-16 or Windows-1252, is refused with exit 1 and
a message naming the first invalid byte; re-save it from Excel as CSV UTF-8
(Comma delimited).

**Required by `gate`, `myr` and `review`:**

| Column | What it asserts |
| --- | --- |
| `loan_id` | Your reference for the loan |
| `year_loan_made` | The year of income the loan was made in. For a loan secured and extended under s 109E(3A), the year before the later year of income, because s 109E(3B) treats the new amalgamated loan as made just before that year starts |
| `written_agreement` | s 109N(1)(a): the agreement is in writing |
| `terms_in_place_before_lodgment_day` | s 109N(1) chapeau, with s 109D(6). You assert this; the engine does not compute the lodgment day |
| `maximum_term_years` | The **term of the loan** under the written agreement, in years; for an amalgamated loan, the longest term of its constituent loans (s 109E(6)). It is tested against the maximum term worked out under s 109N(3). The column name follows the published API surface, not the Act's use of 'maximum term' for the statutory cap |
| `secured_by_registered_mortgage_over_real_property` | s 109N(3)(a)(i) |
| `security_coverage_at_first_made` | s 109N(3)(a)(ii): the property's market value less liabilities secured over it in priority to the loan, as a ratio to the loan, at the time the loan is first made. `1.10` is the 110% the paragraph requires |
| `interest_rate_for_years_after_year_loan_made` | s 109N(1)(b), as a decimal fraction |

**Also required by `myr` and `review`:**

| Column | What it asserts |
| --- | --- |
| `amalgamated_loan_unpaid_at_end_of_previous_year` | The balance the s 109E(6) formula works on |
| `remaining_term_years` | s 109E(6): the longest constituent-loan term, less the years from the end of the loan year to the end of the year before the one being reviewed. Rounded up by the engine if it is not whole. Refused where it is longer than the maximum term the row's security facts give, than `maximum_term_years` or than `maximum_term_years` less the years since `year_loan_made` |
| `payments_applied_during_the_year` | The amount **you** are treating as applied. The engine does not apply s 109R. If you cannot assert it, leave it `unknown` |

**Optional:**

| Column | Effect |
| --- | --- |
| `borrower_reference` | Printed with the row |
| `out_of_scope_reason` | Any non-empty value marks the row `SKIPPED`, unreviewed, with your reason |
| `year_of_income_being_tested` | Nominates the benchmark floor year for that row's s 109N(1)(b) limb. `--year` on `gate` overrides it |

Two samples ship with the repository:

- [`examples/sample_loans_myr_met.csv`](examples/sample_loans_myr_met.csv) -
  3 complying loans that run to a verdict with no confirmation flags.
- [`examples/sample_loans_mixed.csv`](examples/sample_loans_mixed.csv) -
  `UNKNOWN` rows, a loan whose rate is below the benchmark, a 25-year loan
  with 109% cover, a nil remaining term, 4 remaining terms longer than the
  loan allows (one with no loan year and a nominated benchmark year), 2 at
  that limit and 2 skipped rows.

Both are fabricated. Every identifier is synthetic.

## Benchmark rates

s 109N(2) sets the benchmark interest rate as the RBA Indicator Lending
Rates - Bank variable housing loans figure **last published before the start
of the year of income**. A year of income starts on 1 July. The RBA publishes
statistical table F5 in arrears, in the first week of the following month, so
the last figure published before 1 July is the **May** figure.

The June figure is published in early July, after the year has already begun,
and is the usual wrong rate. For 2025-26, May 2025 was 8.37% and June
2025 was 8.27%. **8.37 is the benchmark rate.**

| Year of income | Rate | RBA F5 FILRHLBVS figure |
| --- | --- | --- |
| 2026-27 | 8.77% | May 2026 |
| 2025-26 | 8.37% | May 2025 |
| 2024-25 | 8.77% | May 2024 |
| 2023-24 | 8.27% | May 2023 |
| 2022-23 | 4.77% | May 2022 |
| 2021-22 | 4.52% | May 2021 |
| 2020-21 | 4.52% | May 2020 |
| 2019-20 | 5.37% | May 2019 |

The table lives in
[`data/benchmark_rates.csv`](data/benchmark_rates.csv), compiled into the binary,
with its own `reviewed_until` and `reviewed_on` header, last reviewed
28 August 2026. Nothing in this repository reads the network, in tests or at
runtime.

Every row also names the primary source it was read from, in `primary_url`,
`retrieved_on` and `snapshot_sha256`: the RBA F5 historical workbook, the date
it was downloaded and the digest of that download. `verify_at` stays beside
them as a convenience link for a human, not as the source of the figure. The
read that produced those columns is in
[docs/primary-source-review-2026-09-20.md](docs/primary-source-review-2026-09-20.md),
which checked all 8 reviewed years against the RBA workbook and changed no
rate.

A year outside that coverage is `UNKNOWN`. To review one, supply a reviewed
override:

```json
{
  "verified_until": "2027-28",
  "citation": "RBA table F5 series FILRHLBVS, May 2027 figure, read 2027-07-02",
  "rates": [
    { "year_of_income": "2027-28", "rate": "0.0850", "rba_month": "2027-05" }
  ]
}
```

The file is refused without both `verified_until` and a non-empty `citation`,
and refused if it lists a year past its own `verified_until`. The point of an
override is that a human went and read the figure; a file that does not say
who checked what, and how far, is not a review.

## Which table produced the number

Every JSON result carries a `manifest`, naming the rate tables the answer was
actually computed from and the SHA-256 of what was read:

```json
"manifest": {
  "rate_table_uris": [
    { "uri": "data/benchmark_rates.csv", "sha256": "84264b28..." }
  ]
}
```

The digest is emitted by the lookup that read the file, not attached by hand,
and it is taken over the decoded text so a CRLF checkout and an LF checkout of
the same reviewed table agree. Two outputs with the same digest were computed
from the same table; an output whose digest has moved was not, whatever its
`provenance` fields still say. A reviewed override is listed after the frozen
table as `override:<file name>`: the name and digest identify it without
putting the operator's directory layout into the result.

An `UNKNOWN` rate still names the table it was looked for in, because the
absence of a row in that table is the answer. An empty list means no rate
table was consulted at all.

## Reason codes

`REFUSED` and `UNKNOWN` results carry `reason_codes` beside `reasons`: one
stable token per reason, in the same order. So do constituent loans that did not
join, where `LEFT_OUT_*` is a s 109E(3) condition the loan fails.

```json
"reasons": ["remaining_term_years was not established."],
"reason_codes": ["REMAINING_TERM_UNKNOWN"]
```

The prose is written for a person and changes with the wording of the Act or
the engine. The codes are the half a caller branches on. There are 3
prefixes, one per question:

| Prefix | Means |
| --- | --- |
| `REFUSED_*` | the s 109E question is outside this engine, or 2 supplied facts cannot both hold; adding a fact does not help |
| `GATE_*` | a s 109N(1) limb failed (`_FAIL`) or could not be decided (`_UNKNOWN`) |
| other `*_UNKNOWN` | a fact the operator can still establish was not established |

A gate result carries one `GATE_*` code per limb that did not pass, so a
caller can tell a loan that fails the interest limb from one whose term was
never supplied without reading the prose.

The codes are built beside their reasons in `src/gate.rs` and `src/myr.rs`,
as pairs, so a reason cannot reach a caller without its code; a code is not
removed without a version bump. `tests/parity.rs` holds the other half of that
contract: the frozen corpus reaches every published code from some scenario,
so the vocabulary cannot promise a token no engine emits.

## Arithmetic

Exact decimal arithmetic throughout, a port of Python's `decimal` semantics,
built from strings. No floating point. Intermediate arithmetic in the s 109E(6)
formula runs at 60 significant digits, so a result never depends on any other
precision setting, and is quantised once at the end. The engine evaluates
`P × rate + P × rate / ((1 + rate) ^ term − 1)` to avoid rounding
`1 / (1 + rate)` early. For a one-year term, this keeps an exact half cent
from slipping below the rounding threshold.

Money is quantised to cents with **`ROUND_HALF_UP`**. The Act prescribes no
rounding for the s 109E(6) amount, so this is the engine's documented choice
rather than a statutory rule, and it is not the ATO calculator's rounding
adopted silently. Every result says so, in its statutory trace and in the JSON
`rounding` field. The ATO calculator also rounds half up to cents; see
[Next to the ATO calculator](#next-to-the-ato-calculator).

JSON amounts are quoted decimal strings, never JSON numbers. Dates are
ISO 8601. Verdicts are fixed tokens. The JSON writer has no floating-point
value to write, and the parity tests compare every output with the Python
engine's.

## JSON API

The Python import API is replaced by JSON stdin subcommands, for scripts and
for the MCP server. Each reads one JSON object on stdin and writes the result
the Python function's `to_json_dict()` gave, or one `error:` line on stderr
with exit 2. Decimals are strings, years of income are labels such as
`"2026-27"`, facts are JSON booleans or `null`, and a rate table or override is
a file path.

| Command | Input |
| --- | --- |
| `benchmark-rate` | `year_of_income`; optional `table`, `override` |
| `complying-loan-gate` | `facts` (the `GateFacts` fields) or `mapping` and `where` (a register row); optional `table`, `override` |
| `minimum-yearly-repayment` | `facts` (the `MyrFacts` fields, `gate_result` as its `verdict`, `benchmark_year_used`, `reasons` and `caveats`, and optionally `maximum_term_years`, the loan's own term) or `mapping` (a register row, read with its `maximum_term_years`), `year_of_income`, `gate_result` and `where`; optional `table`, `override` |
| `minimum-yearly-repayment-amount` | `principal`, `rate`, `remaining_term` |
| `review-register`, `review-register-file` | `rows` or `path`, `year_of_income`, `gate_only`, `myr_only`, `gate_benchmark_year`, `table`, `override` |
| `review-register` with `constituent_loans` | `constituent_loans`, `year_of_income`, `as_at`; optional `table`, `override`. See [the section below](#amalgamated-loans-from-constituent-loans) |
| `parse-year`, `parse-money`, `parse-rate`, `parse-ratio`, `parse-tristate` | `raw`, `where` |
| `optional-money`, `optional-rate`, `optional-years`, `optional-year-of-income` | `raw`, `where` |
| `statutory-remaining-term`, `year-of-income` | `supplied`; `start_year` |
| `load-table`, `load-override`, `load-rows`, `require-columns` | `path`; `path`; `path`, `needed`; `fieldnames`, `needed`, `where` |

```sh
echo '{"facts": {"written_agreement": true, "terms_in_place_before_lodgment_day": true,
  "maximum_term_years": "7", "secured_by_registered_mortgage_over_real_property": false,
  "security_coverage_at_first_made": null,
  "interest_rate_for_years_after_year_loan_made": "0.0827",
  "year_of_income_being_tested": null, "year_loan_made": "2023-24", "loan_id": "L-1"}}' \
  | div7a-loan-review complying-loan-gate
```

`gate_only` and `myr_only` must be JSON booleans and cannot both be true; the
command line's `review`, `gate` and `myr` commands select valid modes.
`div7a-loan-review --api-help` lists the commands.

## Amalgamated loans from constituent loans

Give `review-register` a list of `constituent_loans` instead of `rows` and it forms
the amalgamated loans under s 109E(3), then runs the s 109E review on each:

```sh
echo '{"year_of_income": "2025-26", "as_at": "2026-12-27", "constituent_loans": [
  {"loan_id": "L-1", "company_reference": "Example Pty Ltd", "borrower_reference": "B-1",
   "company_years_end_30_june": true, "year_loan_made": "2024-25", "written_agreement": true,
   "terms_in_place_before_lodgment_day": true, "maximum_term_years": "7",
   "secured_by_registered_mortgage_over_real_property": false,
   "security_coverage_at_first_made": null,
   "interest_rate_for_years_after_year_loan_made": "0.0877",
   "dividend_under_s109d_apart_from_s109n": true, "refinanced_or_extended": false,
   "amount_of_loan": "60000.00", "lodgment_day": "2026-05-15",
   "repayments": [{"date": "2025-10-01", "amount": "10000.00"}]}]}' \
  | div7a-loan-review review-register
```

That gives an amalgamated loan of 50000.00 and, for 2025-26, a minimum yearly
repayment of 9725.48.

The fields a register row shares mean the same here, except that
`maximum_term_years` is this one loan's agreed term. The others are:

| Field | What it asserts |
| --- | --- |
| `as_at` | Beside `year_of_income`: the date the facts are current to, because this engine reads no clock. A repayment dated after it is refused |
| `company_years_end_30_june` | Whether every year of income of the company, from the loan year to the year reviewed, ends on 30 June. 2 loans from one company cannot have `true` for one and `false` for one made in the same year or later, up to the year reviewed. A company that moved to 30 June has `false` for the loans made before the move |
| `company_reference`, `borrower_reference` | The one private company and the one entity (s 109E(3)). Matched as exact text |
| `dividend_under_s109d_apart_from_s109n` | s 109E(3)(b): s 109D would treat the loan as a dividend if s 109N did not exist. `false` where the borrower is not a shareholder or associate, or another Subdivision D exclusion applies |
| `refinanced_or_extended` | Whether the loan refinanced another (s 109N(3A) to (3D)) or was secured by a mortgage over real property and extended in a later year (s 109E(3A)) |
| `amount_of_loan` | The amount lent |
| `lodgment_day` | s 109D(6): the earlier of the return's due date and its lodgment, for the year the loan was made. It must fall in the next year |
| `repayments` | Every repayment you are treating as counted under s 109R, with its date. `[]` says there were none; `null` says you do not know |

The rules it applies:

| Question | Rule |
| --- | --- |
| Which loans join | Loans one company makes to one entity in one year of income, each not fully repaid before the lodgment day, each a s 109D dividend apart from s 109N and all with the same maximum term: s 109E(3)(a) to (c) |
| Different terms | The maximum term is the 7 or 25 years s 109N(3) allows, not the agreed term. A 5-year and a 7-year unsecured loan join; a 7-year and a 25-year loan do not, and each group is its own amalgamated loan |
| Amount | The sum of what was not repaid before the lodgment day: s 109E(3), [ATO ID 2010/82](https://www.ato.gov.au/law/view/document?docid=AID/AID201082/00001) |
| Balance for the first year after the loan year | That amount (ATO ID 2010/82) |
| Balance for a later year | Rolled forward a year at a time as [`rollforward`](#rollforward-interest-and-closing-balance) does, at each year's benchmark rate: s 109E(7). The output shows each year |
| Payments | Every repayment on a joined loan dated in the year: s 109E(4). In the first year that includes those made before the lodgment day (ATO ID 2010/82) |
| Remaining term | The longest agreed term of any joined loan less the years since the loan year, rounded up: s 109E(6) |

Each loan comes back as `JOINED`, `LEFT_OUT` or `UNKNOWN`, with reasons. A loan is
left out where it was repaid before the lodgment day, s 109D would not reach it or
it fails s 109N. The last follows the ATO's reading of
s 109E(3)(b) in [Loans by private companies](https://www.ato.gov.au/businesses-and-organisations/corporate-tax-measures-and-assurance/private-company-benefits-division-7a-dividends/in-detail/division-7a-loans):
a loan that 'would be treated as a dividend, except it's under a complying loan
agreement'. A left-out loan can still be a s 109D dividend in the year it was made.

A loan with a fact missing is `UNKNOWN`, its reasons name the fact, and every
amalgamated loan it could belong to is `UNKNOWN` too, with no amount. The same
applies to a refinanced or extended loan and to one made in 1997-98 or earlier.
Work those out by hand and enter the amalgamated loan as a register row.

These are `UNKNOWN` as well, because the facts supplied do not settle them:

- **A rate below one of the benchmarks.** The rate is compared with the benchmark for
  the loan year, the next year, every year up to the one reviewed and, within the loan's
  term, every later year that has begun at `as_at`. s 109N(1)(b) tests 'the
  rate of interest payable on the loan for years of income after the year in which the
  loan is made'; [which benchmark applies](#which-year-the-gate-reads-its-benchmark-from)
  is unresolved. Below any of them, the loan is `UNKNOWN` and the missing fact is the
  rate payable for each later year. A loan is left out for its rate only where the rate
  is below every one of them: a rate that meets one can be right for that year, where
  the agreement's rate changes. A caveat names each year whose benchmark is not held,
  and then the rate alone does not leave a loan out.
- **A substituted accounting period.** Every date is sorted into years that start on
  1 July, so a loan from a company with other year ends is not worked out.
- **A lodgment day after `as_at`.** The loan can still be repaid or put on s 109N
  terms. Only a loan already repaid in full, or one s 109D would not reach, is left out.
- **A year that has not ended at `as_at`.** The amalgamated loan has its amount, but
  payments below the minimum are not called a shortfall. The reason gives what is
  recorded so far and the minimum.

A caveat names each loan with more repaid than was lent.

A loan repaid by the end of the year is `REFUSED` in place of a shortfall, because
s 109E(1)(b) needs a loan that is not repaid.

The tests replay the ATO's linked example of $50,000 and $25,000 loans: $55,000 not
repaid at the end of 2013-14, a 2014-15 repayment of $9,835, $50,430 not repaid
at its end and a 2015-16 repayment of $10,079. The sources and open points are in
[docs/primary-source-review-2026-12-27.md](docs/primary-source-review-2026-12-27.md).

## Derivations and `verify`

`derive` reads the `minimum-yearly-repayment` input on stdin and writes a
derivation: the input, one step per statutory question and the result. Each
step names the provision it applies (`authority`), shows its `working` and
gives its `value`. The 10 steps are the year of income (s 109E(1)), the year
the loan was made (s 109E(1)(a), s 109P), complying terms (s 109N(1),
s 109E(3)(b)), the benchmark rate (s 109N(2)), the opening balance and the
remaining term (s 109E(6)), the repayment (s 109E(5) and (6)), the payments
applied (s 109R, not applied), the shortfall (s 109E(1)(c)) and the outcome
with its reason codes. A step the engine did not reach has a `null` value. The
`result` is exactly what `minimum-yearly-repayment` returns.

```sh
div7a-loan-review derive < facts.json > derivation.json
div7a-loan-review verify derivation.json
```

`verify` rederives a saved derivation from its input, with no network, and
compares it step by step. It prints `verified` and, when something differs,
`differs_at`: the step number and id, the first field that differs, and the
saved and rederived values; `missing`, `saved` or `rederived`, names a side that has no such step or field. A newer rate table, an engine change or an edit to
the saved file all show up as the step they change. Exit codes: 0 when every
step and the result match, 1 when one differs, 2 with an `error:` line when the
input cannot be read. `verify` with no file reads stdin.

A derivation reads only the compiled-in benchmark table: `table` and
`override` are refused, so anyone holding the file can rederive it. A year
outside the table derives to `UNKNOWN`.

Verification compares the saved engine and calculation identity before the working.
`steps_checked` counts the step positions actually compared, including a saved
extra position; a metadata difference checks zero steps. The saved engine version
is descriptive, untrusted metadata. A different historical version can still
verify when its identity, working and result agree with this verifier's engine.

## Rollforward: interest and closing balance

`rollforward` reads one year of an amalgamated loan on stdin and works out the
year's interest and the amount of the loan not repaid at its end, the figure the
next year's `amalgamated_loan_unpaid_at_end_of_previous_year` takes:

```sh
echo '{"year_of_income": "2026-27", "year_loan_made": "2025-26",
  "balance_at_start_of_year": "100000.00",
  "repayments": [{"date": "2026-10-01", "amount": "20000.00"}]}' \
  | div7a-loan-review rollforward
```

That gives interest of 7458.10 (2210.52 on 100,000 for 92 days and 5247.58 on
80,000 for 273 days) and 87458.10 not repaid at the end of 2026-27.

s 109E(7) works out how much of the loan is repaid 'on the basis that interest is
payable on the balance of the loan from time to time in a year of income at a
rate equal to the benchmark interest rate for the year of income'. It sets no
day count. This engine takes the ATO's: in the worked example in
[Loans by private companies](https://www.ato.gov.au/businesses-and-organisations/corporate-tax-measures-and-assurance/private-company-benefits-division-7a-dividends/in-detail/division-7a-loans)
(last updated 2 July 2026, read 13 November 2026), interest 'is calculated
annually in arrears by reference to the daily balance throughout the year', a
repayment reduces the balance from the day it is made, and each period is
charged as rate x balance x days / 365. The output lists each period with its
days, balance and interest, each repayment with the balance after it, the
year's interest, and how much of the repayments met that interest and how much
repaid the loan.

Where the ATO's guidance is silent, the engine follows the ATO's
[Division 7A calculator](https://www.ato.gov.au/calculators-and-tools/division-7a-calculator-and-decision-tool),
whose interest code was read and run on 13 November 2026, and says so in the
output's caveats:

- A year of income holding 29 February divides by 366, so a full year's
  interest is the balance times the benchmark rate. Neither s 109E(7) nor the
  worked example, a 365-day year, states this.
- Each period's interest is rounded to cents half up and the periods are added.
  The Act prescribes no rounding; the worked example rounds its total to the
  dollar.
- Once repayments pass the opening balance there is nothing left to charge, so
  later periods carry a nil balance, and a caveat gives the date from which
  they do.
- Repayments first meet the year's interest. Interest they do not meet is not
  added to the loan.

It refuses, with exit 2 and one `error:` line: the year the loan was made or an
earlier one (the ATO treats no interest as payable for the loan year, and
s 109E(1)(a) reaches only later years); a year with no reviewed benchmark rate
(it reads only the compiled-in table); a repayment dated outside the year of
income, which runs from 1 July to 30 June (a substituted accounting period is
not modelled, and the ATO calculator does not take one either); repayments
totalling more than the opening balance and the year's interest; a repayment of
nil, which repays nothing but would split a period and can move the rounded
interest by a cent; and any input field it does not read.

In the first year after the loan year, enter the balance at 1 July, before any
repayment made before the lodgment day, and list those repayments, as the
worked example does: it charges $75,000 from 1 July 2014 and counts the
31 August 2014 repayment in 2014-15. The paragraph before that example says
payments made before the lodgment day are taken to have been made in the loan
year, so the first year opens at the balance immediately before the lodgment
day. On that reading the example would open at $55,000, count only the
$8,000 repayment and close at $50,230.77, not $50,430. The guidance does not
reconcile the two. The engine follows the example, which gives the higher
closing balance because it charges interest on such a repayment from 1 July to
its date, apart from the rounding of each period's interest to cents, which can
leave it a cent or so lower. A caveat says so. Whether a repayment counts at all
(s 109R) stays with you.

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
RUSTFLAGS="--remap-path-prefix=$(cd .. && pwd)=div7a-loan-review --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo" \
  cargo build --locked --release --target wasm32-unknown-unknown
cargo test --locked
```

The module is `wasm/target/wasm32-unknown-unknown/release/div7a_loan_review_wasm.wasm`.

## Evaluation pack

[`evaluation/div7a_myr/`](evaluation/div7a_myr/) holds fabricated fixtures,
pinned expectations and 3 minimum yearly repayments worked by hand from
the statutory formula with the arithmetic shown. A reviewer who knows s 109N
and s 109E can re-perform every one on paper without running the engine.

It also records where this repository's reading of s 109N(1)(b) differs from
common practice, and why the Act was followed.

## Tests

```sh
cargo test --locked
```

`tests/parity.rs` replays the frozen corpus of the Python 0.3.2 suite's calls
and command runs, plus generated cases, and `tests/BEHAVIOURS.md` maps each
original test to its Rust coverage. The formula properties run as seeded Rust
tests against exact rational arithmetic, beside the ATO's 2 worked repayments and
how the shortfall must move when one fact moves. `tests/evidence_states.rs`
walks every combination of representative values of a register row's gate facts
and payment through one review, with the review year, balance and remaining term
fixed, against the s 109N tables restated there, so each row reaches one gate
verdict, one code per limb that did not pass and one repayment verdict. A new
register column or summary count fails it until the walk covers it.

The tests cover every frozen rate year, every verdict, every refusal, the
2025-26 May-vs-June trap, the formula against exact rational arithmetic and a
check that no amount is ever emitted as a JSON number.

[GATES.md](GATES.md) is the completion ledger: one gate per acceptance
criterion, each naming the command that decides it and carrying the recorded
evidence of its last run.

## Provenance

Written against the
[*Income Tax Assessment Act 1936*](https://www.legislation.gov.au/C1936A00027/2026-07-01/text)
as compiled on the Federal Register of Legislation, `C1936A00027`, in force
1 July 2026, Part III Division 7A. Sections 109D, 109E, 109N, 109P and 109R
were read in full from the compilation, and the s 109E(6) formula from the
formula image in that text. It is not a port of any existing Division 7A
calculator.

Where the compiled Act and a secondary source disagree, this repository
follows the Act, cites the section and records the disagreement.

The full source trail is in
[docs/primary-source-review-2026-08-31.md](docs/primary-source-review-2026-08-31.md):
which sections were read, how the s 109E(6) formula was recovered from the
compilation's own image, the reviewed position on s 109N(1)(b) and what this
engine deliberately does not establish.

## Related

- [SECURITY.md](SECURITY.md)
- Benchmark rate explainer: <https://duguid.com.au/rates/div7a-benchmark-rate/>
- Australian tax AI agents: <https://duguid.com.au/tools/australian-tax-ai-agents/>

From an AI coding agent, the same engine runs through `aus-accounting-mcp`.
The published server installs the last Python release of this engine, 0.3.2.
Its native build in this repository links this crate and is not released yet.

## Author and licence

Written by Ryan Duguid, a provisional member of Chartered Accountants
Australia and New Zealand.

Ryan Duguid's code is licensed under [AGPL-3.0-or-later](LICENSE) with [section 7(b) attribution terms](NOTICE). If you redistribute this work or build on it, keep the copyright notices in [NOTICE](NOTICE).

Versions released before this change keep the licences they were released with, including any future grants under those terms.

<sub>Experimental review aid. Not a Division 7A determination. Not tax, legal or financial advice. Ryan Duguid is not a registered tax agent or BAS agent. Support covers software issues reproduced with fabricated data: do not send taxpayer information or ask for advice, return preparation, tax-treatment confirmation or lodgement. See [DISCLAIMER.md](DISCLAIMER.md).</sub>
