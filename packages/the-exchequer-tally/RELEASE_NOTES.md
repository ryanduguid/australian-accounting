# v1.0.4

For a loss carry back claim, supply `net_exempt_income` for the claim year
and the unused amount for each earlier year. Enter zero where the amount is
nil. The program now rejects missing amounts. Assuming zero could overstate
the loss or refundable offset.

Use the GitHub release for this update. The final PyPI version is 1.0.3.

# v1.0.3

This is the final PyPI release. `pip install the-exchequer-tally==1.0.3` installs
the Rust program's `the-exchequer-tally` command, from wheels that hold this
release's executables for Windows, macOS and Linux on x86-64 and ARM64. Keep the
`==1.0.3`: on any other platform, a plain `pip install the-exchequer-tally` can
install an old Python version without a warning.

Python 0.2.0 and earlier stay on PyPI for exact pins. New versions go to crates.io
and GitHub Releases only.

No calculation, check or option changes since 1.0.2. The Python modules are gone;
for changes from Python 0.2.0, see the earlier entries.

# v1.0.2

This patch replaces the unpublished 1.0.1 build. It refreshes the locked
libraries without changing corporate tax or franking calculations.

# v1.0.1

The calculation code is unchanged from 1.0.0.

Enable a separate crates.io source upload for `the-exchequer-tally`.
The signed tag workflow still builds the GitHub executables.

# v1.0.0

Standalone Rust major release. The package moves from Python (`0.2.0`) to an
attested standalone native executable; Python imports (`edwinnixon`) are
removed and the former API operations are exposed as JSON stdin subcommands
(`--api-help`). `--version` prints `the-exchequer-tally 1.0.0`.

Licensed under `AGPL-3.0-or-later` with section 7(b) attribution terms (see
`LICENSE` and `NOTICE`). Historical Python releases (`<=0.2.0`) keep their own
licences.

GitHub Releases provides attested x86-64 Linux (static musl) and Windows
executables through `.github/workflows/release-the-exchequer-tally.yml`. See
[CHANGELOG.md](CHANGELOG.md) for migration, verification and documented
divergences, and [README.md](README.md) for usage and build instructions.

# v0.2.0

- The package moves from MIT to the Apache-2.0 licence, with a `NOTICE` file whose attribution anyone redistributing the package or a derivative must keep ([#373](https://github.com/ryanduguid/australian-accounting/pull/373)). The package metadata declares Apache-2.0. Releases up to v0.1.8 stay under MIT.
- Requires Python 3.14 or later; Python 3.11 to 3.13 are no longer supported, and 0.1.8 remains the last release that installs on them ([#355](https://github.com/ryanduguid/australian-accounting/pull/355)).
- The build backend moves from hatchling 1.32.4 to setuptools 84.0.0 ([#410](https://github.com/ryanduguid/australian-accounting/pull/410)).

No calculation changed.

# v0.1.8

- Requires Python 3.11 or newer; Python 3.10 is no longer supported ([#351](https://github.com/ryanduguid/australian-accounting/pull/351)).
- The build backend moves from hatchling 1.32.3 to 1.32.4 ([#337](https://github.com/ryanduguid/australian-accounting/pull/337)).

No calculation changed.

# v0.1.7

Breaking: callers must supply the entity's corporate tax rate and establish the
opening franking account balance before relying on the results.

- Pass `corporate_tax_rate` to `BenchmarkRuleValidator` and
  `generate_distribution_statement`, and `--tax-rate` to `dist-statement`.
  A `DistributionEvent` measured outside a validator also requires a stated rate.
- State `FrankingAccount.opening_balance`, including an established nil balance.
  Without it, `closing_balance` and the deficit outcome fields are `None`, and
  `FrankingDeficitResult.unknown_reason` explains why the test could not run.
- A period with no frankable distribution returns `(None, [])` from
  `validate_distributions`. Missing assessable income leaves the passive-income
  test unknown; base rate entity status remains unknown unless turnover alone
  rules it out. `determine_corporate_tax_rate` refuses an unknown status.
- `turnover_threshold_for` refuses years absent from `TURNOVER_THRESHOLDS`
  instead of carrying a threshold forward. `DEFAULT_TURNOVER_THRESHOLD` is
  removed. The supported years, rates and thresholds remain in
  [the corporate tax source](https://github.com/ryanduguid/australian-accounting/blob/d401883ecb27fd0672454bdb5b1ffdbdcf1bb8a4/packages/the-exchequer-tally/edwinnixon/corporate_tax.py).
- Cap stated franking credits at the statutory maximum before comparing them
  with the benchmark credit. An overstated credit no longer creates a false
  benchmark differential. See `validate_distributions` and
  `maximum_franking_credit` in [the benchmark rule source](https://github.com/ryanduguid/australian-accounting/blob/d401883ecb27fd0672454bdb5b1ffdbdcf1bb8a4/packages/the-exchequer-tally/edwinnixon/benchmark_rule.py).

Migration: supply each required fact and treat `None` outcomes as untested.
The franking deficit result's outcome fields are now optional.

Other changes:

- `FrankingAccount` refuses an `opening_balance` that is not a `Decimal` with
  a `ValueError` naming the value, where a value of another type previously
  failed with an `AttributeError`.
- The `bre-test` and `dist-statement` headings print a hyphen where they
  printed an em dash, so the tool's own output is ASCII.
- `README.md` and `DISCLAIMER.md` state that Ryan Duguid is not a registered
  tax agent or BAS agent, and limit project support to software issues
  reproduced with fabricated data.
- The build backend pin moves from hatchling 1.32.0 to 1.32.3.

# v0.1.6

- Require an explicit ISO payment date.
- Reject invalid types and non-finite or negative direct franking entries.
- Correct the release pointer and private-reporting fallback.

## Previous release

### v0.1.5

- Use the checked release workflow reference. The v0.1.4 tag stopped before
  building or publishing because GitHub could not load its historical workflow.
- Include the calculation corrections listed under v0.1.4.

# v0.1.4

- Refuse incomplete prior-year inputs and inconsistent passive-income amounts
  when determining the maximum franking rate.
- Validate ledger entry periods and preserve the full FDT offset when only
  income-tax refunds cause the deficit. A $200 refund-only deficit retains
  a $200 offset.
- Refuse R&D refundable-offset debits that require the unsupported deferral rules.

# v0.1.3

This is the first PyPI release of `the-exchequer-tally`.

- Move the maintained source to `packages/the-exchequer-tally` in the
  `australian-accounting` monorepo.
- Publish through `release-the-exchequer-tally.yml`, using the monorepo's
  namespaced, attested release workflow.
- Preserve the v0.1.2 corporate-tax, franking-ledger and Division 203 behaviour.

# v0.1.2

The repository's [GitHub Releases](https://github.com/ryanduguid/TheExchequerTally/releases) page is the canonical release history. A separate changelog is intentionally not maintained.

Prepared 0.1.2 notes. No PyPI distribution has been published; this source-only
project currently installs from a clone. The statutory corrections below were
found by an adversarially verified audit and checked against the legislation
text on legislation.gov.au:

- The maximum franking rate now applies the CURRENT year's rate scale to the prior year's amounts, per the s 995-1 ITAA 1997 definition of corporate tax rate for imputation purposes. The old code applied the prior year's scale, over-stating the rate by 1.0 to 1.5 percentage points across the 2020-21 and 2021-22 transitions.
- The FY2018 Base Rate Entity turnover threshold is $25 million (Enterprise Tax Plan Act 2017 Sch 1 Pt 2); $50 million applies from FY2019.
- The s 205-70 FDT offset reduction no longer switches off when zero franking credits arose in the year: with zero credits, any deficit exceeds 10% of them.
- The franking ledger's item 3 debit is the UNDER-franking debit (s 203-50(2) shortfall); over-franking tax is a tax liability, not a franking debit. New helpers record the under-franking debit and the s 205-15 FDT-liability credit so multi-year balances reconcile.
- The BREPI 80% test compares exactly instead of on a 2dp-rounded ratio; the franking percentage caps at 100; the benchmark comparison works in dollars at each event's own rate; the stated franking credit rounds down so it never exceeds the s 202-60 maximum; negative and out-of-range inputs are refused.

Also: one version source (pyproject) with `__version__` read from package
metadata, project URLs and classifiers, mypy enforced in CI (was advisory) with
Python 3.13 added, CodeQL and deduplicated Dependabot config. The source project
did not yet have the named publisher and compatibility contract required for a
release workflow; v0.1.3 supplies them from the monorepo.

Not advice. Outputs are review aids for a qualified professional, not determinations.
