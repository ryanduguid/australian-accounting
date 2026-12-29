# v2.3.8

This patch corrects 2 rounding errors. At the 30% rate, a fully franked
distribution could show a spurious debit or deficit. The calculation now
divides each quotient once. When vendors have equal remainders, the first
receives the odd cent of foreign resident withholding. The total is unchanged.

The patch also fixes the family threshold for very large child counts and
handles negative zero in interest and member allocations. Several worksheets
now reject malformed inputs without crashing. `periods` and
`worksheet-catalogue` reject unknown fields.

See [the changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.3.8/packages/australian-tax-calculators/CHANGELOG.md)
for worked examples, validation changes and updated source links.

# v2.3.7

This patch, dated 25 December 2026, refuses unknown input fields on all 181
worksheets, stops crashes on dates near 1900 and 2100, warns when July 2026
transitional super relief may be missing and removes `-0.00` from
`chattel-mortgage-schedule`.

- **Unknown input fields refused on all 181 worksheets.** Previously 14
  worksheets ignored unknown fields, so a misspelt optional input was dropped
  silently and could produce a wrong answer: `gst`, `resident-tax`,
  `capital-gains`, `main-residence`, `borrowing-expenses`, `fbt`,
  `fbt-car-statutory`, `fbt-car-operating-cost`, `quarterly-sg`,
  `low-income-tax-offset`, `division-293`, `study-loan-repayment`,
  `contribution-caps` and `pension-minimum`. For example, `contribution-caps`
  for 2026-27 with `$40,000` concessional and `$10,000` under
  `july_2026_transitional_contribution` (missing its final `s`) previously
  exited 0 with an excess of `$7,500.00`; it now exits 2 with
  `error: july_2026_transitional_contribution is not an input of
  contribution-caps`. Callers sending any extra field to those 14 worksheets
  now receive `input.field_unknown`, including the catalogue's own `kind`
  field (which the other 167 worksheets already refused).
- **Dates near 1900 and 2100.** Five places derived 1 July by writing and
  re-parsing text, crashing outside years 1900 to 2100: `tofa-accruals`,
  `borrowing-expenses` (and `prepayments`), GST changes in creditable purpose,
  `contract-register` and CGT cost base events given as an income year. They now
  share `dates::july` with hire purchase and return an answer or a normal
  refusal such as `period.unsupported`.
- **July 2026 transitional super relief warning.** For 2026-27,
  `contribution-caps` now warns when concessional contributions (plus any
  proposed contribution) exceed `$32,500` and
  `july_2026_transitional_contributions` is omitted. Passing `0` states there is
  none and stops the warning. No amount, rate, source or scope changes.
- **No `-0.00` final adjustment.** `chattel-mortgage-schedule` displays a nil
  `final_adjustment` as `0.00` instead of `-0.00`, and the README notes that an
  exact half-cent adjustment rounds away from nil.

`aus-accounting-mcp` 0.17.2 accepts this version. Server 0.17.0 needs
calculators 2.3.0. `aus-accounting-mcp` 1.0.1 will pin this release.

See the [changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.3.7/packages/australian-tax-calculators/CHANGELOG.md).
The PyPI wheels wrap the 6 attested executables from this release.

# v2.3.6

This patch, dated 24 December 2026, rounds an exact half cent up in every
worksheet. 2.3.4 did so in 12 of them.

- **Which amounts move.** Each rounded amount can move by 1 cent, and a total of
  several by more, in `chattel-mortgage-schedule`, `loan-transactions`,
  `leave-provisions` and `tofa-accruals`. On $1,530.00 at 7%, the first month's
  interest is $8.93, not $8.92.
- **Day counts.** `wip-lockup` rounds an exact half in the fourth decimal place
  up: $0.03 of work in progress on fees of $14,600.00 is 0.0008 days, not 0.0007.
- **Long TOFA terms.** `tofa-accruals` keeps its precision over a long term at a
  high rate, where an amount can change by more than 1 cent and some terms it
  refused are now answered. $900.00 that earns $300.00 a month and is repaid
  after 360 months accrues $300.00 in every month, the last included.

No tax rate or period changes. `aus-accounting-mcp` 0.17.2 accepts this version.
Server 0.17.0 needs calculators 2.3.0.

See the [changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.3.6/packages/australian-tax-calculators/CHANGELOG.md).
The PyPI wheels wrap the 6 attested executables from this release.

# v2.3.5

This patch, dated 24 December 2026, lets `charity-check` answer when its copy of
the ACNC Charity Register is more than 31 days old. No amount changes in any
worksheet.

- **Older copies answer.** Past 31 days, each result says what the copy showed on
  its date. It adds `copy_age_days`, `current_position`, always 'not assessed',
  and `register_url`, the ACNC Charity Register. Results up to 31 days are
  unchanged, and a check date before the copy is still refused.
- **If your program relied on the refusal.** The code
  `charity_check.snapshot_stale` is removed and those check dates return
  `ok: true`. Stop where `current_position` is present instead.

`aus-accounting-mcp` 0.17.2 accepts this version. Server 0.17.0 needs
calculators 2.3.0.

See the [changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.3.5/packages/australian-tax-calculators/CHANGELOG.md).
The PyPI wheels wrap the 6 attested executables from this release.

# v2.3.4

This patch, dated 24 December 2026, works payroll tax in Victoria, Queensland and
South Australia without the cents their Acts disregard, and rounds an exact half
cent up where it follows a share, rate or ratio that recurs, such as a third or a
seventh.

**Payroll tax in Victoria, Queensland and South Australia.** `payroll-tax`,
`payroll-tax-group` and `payroll-tax-monthly` drop the cents of wages, and of the
deductions, surcharges and levies a formula gives, as Victoria's Sch 2 cl 23,
Queensland's s 95 and South Australia's Sch 2 cl 21 direct:

- South Australian wages of $2,000,000.99 are taxed $69,300.00, not $69,300.05.
- An answer can change on whole dollar wages: $1,356,789 of $1,789,776 in
  Queensland is taxed $20,155.68, not $20,155.64.
- Where wages have cents, a `whole_` amount and step shows each figure without
  them.
- The payroll tax itself keeps its cents. The other 5 jurisdictions' answers do
  not change under this rule.

**Half cents.** An amount can change by 1 cent:

- **Payroll tax.** `payroll-tax` and `payroll-tax-monthly`: the deduction, the
  taxable amount and the tax.
- **Thin capitalisation.** `thin-capitalisation`: the worldwide gearing debt
  amount, the excess debt and the amount disallowed. The allowed and disallowed
  amounts add to the debt deductions, so the allowed amount can be 1 cent lower.
- **Victorian first home duty.** `transfer-duty`: the duty and the concession
  between $600,000 and $750,000. They add to the general duty, so the concession
  can be 1 cent lower.
- **Franking.** `franking-account`: over-franking tax, the debit for
  under-franking and the balances after it. The franking and benchmark
  percentages can change by 0.01. The result says that a balance can differ by
  1 cent from the rounded figures it follows from.
- **Car fringe benefits.** `fbt-car-operating-cost`: the deemed depreciation and
  the taxable value.
- **Foreign resident withholding.** `foreign-resident-withholding`: each vendor's
  amount.
- **SMSF allocation.** `smsf-member-allocation`: each account's earnings and
  earnings tax.
- **Impairment.** `impairment-test`: value in use and each asset's loss.
- **Trade-ins.** `trade-in`: the termination value and the balancing adjustment
  worked from it.
- **GST bad debts.** `gst-bad-debt`: the adjustment.
- **CPI indexation.** `cpi-indexation`: escalated and deflated amounts. An index
  number in a rebased series can change by 0.1.
- **Work expenses.** `work-expenses`: the year's business kilometres from a log
  book, which can change by 0.01.
- **Workings.** `derive` prints a number that comes out exact after such a share
  as that number, so each step rounds to its own value.

`aus-accounting-mcp` 0.17.2 accepts this version. Server 0.17.0 needs
calculators 2.3.0.

See the [changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.3.4/packages/australian-tax-calculators/CHANGELOG.md)
for a worked figure. The PyPI wheels wrap the 6 attested executables from this
release.

# v2.3.3

This patch adds PyPI wheels for macOS and ARM64, so each of the 6 platforms has
one, and corrects the Western Australian first home owner grant for a home
built.

- **PyPI on 6 platforms.** The wheels cover Windows, macOS and Linux, each on
  x86-64 and ARM64. `uvx australian-tax-calculators==2.3.3` runs this version
  and `pip install australian-tax-calculators==2.3.3` installs it.
- **Western Australian first home owner grant.** For a home built,
  `first-home-owner-grant` tests the cap on the greater of `total_value` and
  `cap_value`, as the First Home Owner Grant Act 2000 (WA) s 14AC counts the
  land at the greater of its price and its unencumbered value. A home built
  south of the 26th parallel for $820,000 in total gets no grant, even where the
  land's unencumbered value brings the total to $800,000.

`aus-accounting-mcp` 0.17.2 accepts this version. Server 0.17.0 needs
calculators 2.3.0.

See the [changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.3.3/packages/australian-tax-calculators/CHANGELOG.md)
for the legislation. The PyPI wheels wrap the 6 attested executables from this
release.

# v2.3.2

This patch corrects the New South Wales first home owner grant, brings
`charity-check` up to date and adds the rates that start in January and
February 2027.

- **New South Wales first home owner grant.** `first-home-owner-grant` tests the
  cap on the greater of the price and the home's unencumbered value, as s 13B of
  the First Home Owner Grant and Shared Equity Act 2000 (NSW) requires. A new
  home bought for $590,000 and worth $650,000 gets no grant. `cap_value` takes
  the value. A grant worked without it there, in Queensland or in Western
  Australia has a warning.
- **Charity register.** `charity-check` holds the ACNC register of 21 December
  2026 and answers for check dates to 21 January 2027.
- **Home buyer dates.** `first-home-owner-grant`, `help-to-buy` and
  `home-guarantee` calculate for dates to 30 June 2027. A date after the rules
  were last read, on 23 December 2026, has a warning that names the page to
  check.
- **Rates for 2027.** `land-tax` and `vic-property-taxes` take the 2027 tax year
  in New South Wales and Victoria. `jobseeker-payment` holds pharmaceutical
  allowance from 1 January 2027, and `alcohol-excise` holds draught beer rates to
  30 June 2027.
- **Pensions.** `age-pension`, `disability-support-pension` and `carer-payment`
  apply the minimum rate to a part pension near the cut-out, and
  `jobseeker-payment` the minimum where pharmaceutical allowance is in the rate.
  `age-pension` leaves a quarterly energy supplement out of the fortnightly rate.

See the [changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.3.2/packages/australian-tax-calculators/CHANGELOG.md)
for the legislation, figures and refusal codes. The PyPI wheels wrap the attested
x86-64 Linux and Windows executables from this release.

# v2.3.1

This patch corrects cumulative allocations in thin capitalisation, rounding
of CGT discounts on odd cent gains and the simplified accounting method
eligibility window for restaurants. It also clarifies how the consolidation
worksheets treat non-controlling interests.

See the [changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.3.1/packages/australian-tax-calculators/CHANGELOG.md)
for the affected worksheets. The PyPI wheels wrap the attested x86-64 Linux
and Windows executables from this release.

# v2.3.0

Extends `personal-tax-estimate` offset composition and refreshes ATO worksheet citations.

- **Personal tax estimate offsets.** `personal-tax-estimate` composes
  `beneficiary-tax-offset`, `invalid-carer-tax-offset` (as a single dependant
  or a list of dependants under ITAA 1997 s 61-10(5)) and `zone-tax-offset` in
  the order of ITAA 1997 s 63-10(1), never below nil. Existing calls without
  these inputs return the same result.
- **ATO source links.** Restores the seniors and pensioners tax offset link to
  the ATO's 2025 lodgement instructions and updates 22 redirected ATO links to
  their direct pages. Calculations and source review dates are unchanged.

See the [changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.3.0/packages/australian-tax-calculators/CHANGELOG.md)
for the legislation, calculation order and refusal codes.

The PyPI wheels wrap the attested x86-64 Linux and Windows executables from
the GitHub release.

# v2.2.0

Adds 2 worksheets, bringing the calculator to 181.

- **CPI indexation.** `cpi-indexation` covers Subdivision 960-M (ITAA 1997
  ss 960-270(2), 960-275(1A), 960-275(5) and 960-285(2)): a CPI factor rounded
  half up to 3 decimal places across 1 or 4 quarters, optional rounding of the
  base amount and related statutory indexation modes.
- **Lease remeasurement.** `lease-remeasurement` remeasures a lease from
  established contract facts.
- **Invalid and carer tax offset.** The 2026-27 refusal now gives the FTB
  Part B income limit and says the indexed offset amount is not yet published.

See the [changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.2.0/packages/australian-tax-calculators/CHANGELOG.md)
for the legislation, calculation order and refusal codes.

The PyPI wheels wrap the attested x86-64 Linux and Windows executables from
the GitHub release.

# v2.1.3

This release includes the guidance fixes from the unpublished 2.1.2 tag.

- **Customer due diligence.** In `cdd_review` mode of `aml-cdd-review`, when
  `acting_representative_foreign_pep` is true, supply `service_commencement_date` as
  `YYYY-MM-DD`. The worksheet needs the date to apply the change to s 32(c)
  for services beginning on or after 27 November 2026. It also updates the
  ongoing review prompt under s 30(2)(c)(i).
- **Super contributions.** For 2026-27, `contribution-caps` accepts
  `july_2026_transitional_contributions` for qualifying July contributions.
  The relief commences on 1 January 2027. Omit this input to keep the
  previous calculation.
- **Worksheet guidance.** The interest rate guidance now covers the quarter
  ending 31 March 2027. The charity check distinguishes registration from
  founding dates. The unused leave worksheet links to the current ATO
  guidance on reporting through Single Touch Payroll. The `acnc_register`
  example rejects duplicate required CSV headers.

See the [changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.1.3/packages/australian-tax-calculators/CHANGELOG.md)
for the legislation, calculation order and refusal codes.

The PyPI wheels wrap the attested x86-64 Linux and Windows executables from
the GitHub release.

# v2.1.2

Worksheet guidance now matches the published GIC and SIC rates through
31 March 2027. The `fhss` scope, `determination_date` description and refusal,
and the `ato-interest-penalties` `assumed_annual_rate` description said
31 December 2026; the calculations already used the March 2027 quarter. The
`charity-check` note on the ACNC registration date now says it can differ from
the date the charity was founded.

GitHub Releases provides attested x86-64 Linux and Windows executables, and
PyPI wheels wrap those same executables.

# v2.1.1

`v2.1.0` was not published after GitHub's `windows-latest` runner image removed
`unzip` during binary packaging. `v2.1.1` pins `ryanduguid/release-policy`
`v0.12.1` (`c86cd151`) and ships all `v2.1.0` changes: January to March 2027
ATO GIC (11.93% annual) and SIC (7.93% annual) rates through 31 March 2027,
plus optional `deposit_date`, `trade_in_date` and `tax_invoices` inputs for
`hire-purchase-schedule` and `chattel-mortgage-schedule`.

GitHub Releases provides attested x86-64 Linux and Windows executables, and
PyPI wheels wrap those same executables.

# v2.1.0

`ato-interest-penalties` and `fhss` add the ATO's published January to March
2027 General Interest Charge (11.93% annual) and Shortfall Interest Charge
(7.93% annual) rates (ATO tables last updated 7 December 2026), extending
published rate coverage through 31 March 2027.

`hire-purchase-schedule` and `chattel-mortgage-schedule` also accept optional
`deposit_date`, `trade_in_date` and `tax_invoices` inputs whilst preserving
existing results when omitted. See [CHANGELOG.md](CHANGELOG.md#210---2026-12-12)
for full details and refusal codes.

GitHub Releases provides attested x86-64 Linux and Windows executables, and
PyPI wheels wrap those same executables.

# v2.0.0

Update existing worksheet inputs before upgrading.

- In `age-pension`, supply true or false for `underage_de_facto`,
  `advance_deduction`, `armed_services_payment`, `remote_area`,
  `pension_supplement_election` and `quarterly_energy_supplement`.
- In `luxury-car-tax`, supply `supplied_in` on each refund line.
- For a New South Wales `payroll-tax` annual reconciliation, supply
  `other_refunds` alongside `periodic_tax`.
- In `psi-test`, supply established `client` labels when grouping payers with
  the same source could change the unrelated clients test result.

`franking-account` returns the actual balance and deferred R&D debit in
`rollover`. Use those values to open the next year. Supply a
`prior_year_refund_fdt` dated event for additional franking deficit tax arising
from a late refund. The prior year's tax return calculation includes the
deemed refund.

The standalone calculator now serves 179 worksheets, up from 148 in 1.4.0.
New coverage includes crypto capital gains, payroll tax grouping and monthly
returns, financial forecasts, thin capitalisation and accounting schedules.
See [CHANGELOG.md](CHANGELOG.md#200) for the full list, source changes and
refusal codes.

GitHub Releases provides attested x86-64 Linux and Windows executables. The
PyPI wheels use those same executables. The published `aus-accounting-mcp`
0.13.0 pairs with calculator 1.4.0. Check the MCP release's calculator pin
before upgrading that installation.

# v1.4.0

The standalone calculator now serves 148 worksheet kinds, up from 140 in
1.3.0. New commands cover food retailers' simplified GST accounting
methods (`gst-food-retailer-sam`), GST error correction and input tax
credit time limits (`gst-error-correction` and `gst-credit-time-limit`),
AML/CTF Tranche 2 customer due diligence (`aml-cdd-review`), the federal
annual vacancy fee (`residential-vacancy-fee`), portable long service leave
levies across Coal LSL and state and territory schemes
(`portable-lsl-levy`), non-resident PAYG withholding under Subdivisions
12-F, 12-H and 12-FB (`non-resident-withholding`) and AASB 15 deferred
revenue schedules (`deferred-revenue`).

`motor-vehicle-duty`, `insurance-duty` and `vic-property-taxes` now attach
quoted primary-source passages (`source_quotes`). `vic-property-taxes`
ends the 10-year commercial and industrial property tax transition period on
the entry date's corresponding tenth anniversary, and `long-service-leave`
narrows the Tasmanian transition refusal to leave taken with 15 years of
service complete before 1 July 2012 alongside updated site parity fixtures.

See [CHANGELOG.md](CHANGELOG.md) for each command's scope, sources and
refusal codes.

GitHub Releases provides attested x86-64 Linux (static musl) and Windows
executables. Other platforms can build from source. The command
`australian-tax-calculators --version` prints
`australian-tax-calculators 1.4.0`. See [README.md](README.md) for
installation and verification.

# v1.3.0

The standalone calculator now serves 140 worksheet kinds, up from 102 in
1.2.0. New commands and extensions cover payroll tax grouping, charity
registration checks (`charity-check`), the tourist refund scheme,
foreign purchaser and land tax surcharges, early stage investor tax
offsets, downsizer contributions and transition-to-retirement maximums,
superannuation income stream withholding, land tax, Victorian property
taxes, PCG 2021/4 risk zones, ASIC fees, the instant asset write-off
and earlier depreciation years, part-year residency for resident tax and
the Medicare levy, workers compensation premiums, defined benefit income
caps, foreign pension UPP, scholarship exemptions, super crystallisation,
endorsement reviews, motor vehicle and insurance duties, first home owner
grants, long service leave, transfer duty, record-based work expenses,
notice periods, trading stock, prepayments, minors' income, foreign
income conversion and foreign income tax offsets, SMSF income tax,
alcohol excise, transfer balance accounts and excess contributions, FBT
instalments and rebatable employer returns, ESS discounts, foreign
resident CGT withholding, HELP indexation, quarterly PAYG instalments,
WIP lock-up and AASB 136 impairment tests.

See [CHANGELOG.md](CHANGELOG.md) for each command's scope, sources and
refusal codes.

GitHub Releases provides attested x86-64 Linux (static musl) and Windows
executables. Other platforms can build from source. The command
`australian-tax-calculators --version` prints
`australian-tax-calculators 1.3.0`. See [README.md](README.md) for
installation and verification.

# v1.2.0

The standalone calculator now serves 102 worksheet kinds, up from 66 in
1.1.0. New commands cover work expenses, rental property, the private
health insurance rebate, superannuation lump sums and their withholding,
the R&D tax offset, deferred tax under AASB 112, CGT cost base
adjustments, low-value and small business pools, capital works, GST going
concerns, second-hand goods, bad debts and apportionment, further PAYG
withholding schedules, individual tax offsets, government super amounts,
non-commercial losses, the PSI test, ATO interest and penalties, residency
and whether an individual must lodge.

Worksheet amounts and ratios must now be plain decimal strings, such as
`"1000.00"` rather than `"1e3"`. `fuel-tax-credits` uses each acquisition
date under Method 2 when the applicable rates stay flat. The calculator is
now licensed under AGPL-3.0-or-later with section 7(b) attribution terms.
See [CHANGELOG.md](CHANGELOG.md) for each command's scope, sources and
refusal codes.

GitHub Releases provides attested x86-64 Linux (static musl) and Windows
executables. Other platforms can build from source. The command
`australian-tax-calculators --version` prints `australian-tax-calculators 1.2.0`.
See [README.md](README.md) for installation and verification.

# v1.1.0

The standalone calculator now serves 66 worksheet kinds. Additions since
1.0.0 include First Home Super Saver, CGT parcels and small business CGT
concessions, a franking account, fuel tax credits, 2026-27 payroll tax,
luxury car tax, wine equalisation tax, GST under the margin scheme and
several FBT and employment termination checks. The hire purchase and
chattel mortgage worksheets include loan schedules and bounded GST
calculations. The contract register accepts CSV through its own CLI command.

The FBT estimate uses the statutory gross-up ratios at full precision. The
return uses rounded amounts for items 14A and 14B. Car parking contributions
above an individual benefit's taxable value cannot reduce another benefit.
The capital gains worksheet identifies the 2027-28 transition and states
the discount holding period for the applicable years. See [CHANGELOG.md](CHANGELOG.md)
for the affected outputs, scope and refusal codes.

GitHub Releases provides attested x86-64 Linux (static musl) and Windows
executables. Other platforms can build from source. The command
`australian-tax-calculators --version` prints `australian-tax-calculators 1.1.0`.
See [README.md](README.md) for installation and verification.

# v1.0.0

Standalone Rust major version, published on GitHub Releases only, with
executables for x86_64 Linux (static, musl) and x86_64 Windows, their SBOMs and
signed provenance; other platforms build it from source. Python imports are
removed; the former functions are JSON stdin subcommands, and `--version`
prints the version. See [CHANGELOG.md](CHANGELOG.md) for migration,
verification and documented divergences, and [README.md](README.md) to build
or download it.

Some results differ from 0.2.0's. `contribution-caps` now reports as
`carry_forward_applied` only the unused concessional cap that covers
contributions over the year's cap, as ITAA 1997 s 291-20(4) applies it: with a
$30,000 cap, $15,000 unused and $40,000 contributed, it is $10,000, not
$15,000. CHANGELOG.md lists every other change to results, scope statements,
sources and refusals.

Relicensed from Apache-2.0 to FSL-1.1-ALv2 (Functional Source License, with
Apache-2.0 as the future licence). Released versions keep their licence.

# v0.2.0

- Adds the four already merged worksheets for Schedule 8 study-loan withholding,
  the bounded annual Medicare levy, low income tax offset and Division 293,
  bringing the catalogue to fourteen worksheets. Existing warnings and scope
  refusals remain in force.
- Requires Python 3.14 or later, matching the existing source requirement.

# v0.1.9

- Requires Python 3.11 or newer; Python 3.10 is no longer supported ([#351](https://github.com/ryanduguid/australian-accounting/pull/351)).
- The build backend moves from hatchling 1.32.3 to 1.32.4 ([#337](https://github.com/ryanduguid/australian-accounting/pull/337)).
- Seeded property tests cover GST, resident tax, PAYG withholding across each bracket edge, study loan repayment, pension minimum, capital losses and contribution cap room ([#350](https://github.com/ryanduguid/australian-accounting/pull/350)).

No calculation changed.

# v0.1.8

- Add a tenth worksheet, `study_loan_repayment`: the compulsory study and
  training support loan repayment for 2025-26 and 2026-27, the lesser of the
  marginal amount and 10% of repayment income, with the thresholds, the 17%
  band base and the figures as the ATO prints them. `worksheet_catalogue()`
  lists it.
- Lock the build backend in the dev extra.

# v0.1.7

- Add the FBT return figures to `fbt` results, following the FBT return 2026
  instructions: `return_item_14a` and `return_item_14b`, the type 1 and type 2
  grossed-up amounts rounded to the nearest dollar as the ATO's worked example
  does, `return_item_15`, their sum, and `return_item_16`, item 15 at 47%. The
  unrounded `fbt_estimate` and grossed-up amounts are unchanged.
- List the FBT return 2026 instructions after the per-rule source in `fbt`
  results, and give every worksheet in `worksheet_catalogue()` a `sources` list
  beside its `source`.
- Build with hatchling 1.32.3.

# v0.1.6

- Add `contribution_caps` for 2024-25 to 2026-27. It tests one year's
  classified contributions against the concessional cap, with unused cap
  carried forward below a $500,000 total super balance at the previous
  30 June, and the non-concessional cap: 4 times the concessional cap, nil at
  or above the general transfer balance cap, otherwise 1, 2 or 3 annual caps
  by the ITAA 1997 s 292-85(5) balance bands. Bring-forward needs the person
  to be under 75 at any time in the year. A period started in an earlier year
  is out of scope.
- Add `pension_minimum` for the same years. It applies SISR Schedule 7 to one
  account-based pension: the age factor on the 1 July or commencement-day
  balance, pro-rated in the first year, nil from 1 June, and rounded once to
  the nearest $10 with an exact $5 rounding up.
- Check every bring-forward band a cent either side of the ATO's published
  tables, and freeze Library example 7-278 as evidence.

# v0.1.5

- Add `payg_withholding`, a Schedule 1 (NAT 1004) worksheet for one regular
  weekly, fortnightly or monthly pay from 1 July 2026 on scales 1, 2, 3, 5 or
  6. It applies the published coefficients to the whole-dollar weekly
  equivalent plus 99 cents and rounds to the dollar as the schedule directs.
  It reproduces all 720 amounts in the ATO's sample data published on
  17 June 2026. Scale 4, tax offsets, Medicare levy adjustments, study and
  training support loans, 53 and 27 pay years and quarterly pays are refused
  or out of scope.
- State in the README and disclaimer that the author is not a registered tax
  or BAS agent, and limit support to software issues reproduced with
  fabricated data.

# v0.1.4

- Compute every worksheet in its own decimal context. A caller's context no
  longer changes a result: at precision 4, resident tax on $200,000 returned
  $56,140.00 rather than $56,138.00, and the $16,500 type 1 FBT example
  returned $21,450.00 rather than $21,452.73. The caller's own context is
  left as it was found.
- Add `austaxcalc.calculations.worksheet_catalogue()`. It returns the supported
  periods with inclusive dates, required inputs and units, available methods,
  scope exclusions and a fabricated example for each worksheet, with money as
  decimal strings. The example's `scope_confirmed` value is fabricated with the
  rest of the example; for real facts it is the operator's own confirmation of
  the scope conditions.
- Hold the resident tax scale as dated data. `metadata.RESIDENT_TAX_SCALES`
  carries one scale per income year and `SUPPORTED_PERIODS["resident_tax"]` is
  derived from its keys, so an unlisted year is refused rather than borrowing
  another year's first-bracket rate. `resident_tax` reports the marginal rates
  it applied in its `rates` field, which was previously empty.
- Cite Library document ids in the calculation evidence, so the citations
  survive the Library chapter reorganisation of 19 September 2026.

# v0.1.3

- Calculate FBT using the ATO's prescribed gross-up factors. A $1,000 type 1
  taxable value produces $977.69 FBT.

# v0.1.2

- Bind the release workflow to the checked current Release Policy main commit.
  Both historical pins are rejected by GitHub Actions despite remaining readable
  through the commit API. Versions 0.1.0 and 0.1.1 produced no release artefacts.
  Calculation behaviour is unchanged.

# v0.1.1

- Use the Release Policy commit already verified by the MCP release workflow.
  GitHub could not resolve the earlier policy reference, so 0.1.0 never built or
  published. Calculation behaviour is unchanged.

# v0.1.0

- Add 6 bounded calculation worksheets with official sources, explicit periods
  and scope confirmation.
- Refuse unsupported periods and malformed amounts. Keep reference retrieval and
  MCP transport outside the calculation engine.
