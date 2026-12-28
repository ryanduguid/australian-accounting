# v0.5.0

The hosted connector adds 6 tools. Look up lodgment dates and reviewed
rates, check ABN and ACN digits, list ATO benchmark industries and look
up their benchmarks. A digit check cannot establish registration or
ownership. Use only public or synthetic inputs.

The shorter tool list describes 14 tools. The connector still requires
confirmed scope and serves 159 worksheet kinds. For long TOFA accruals,
use the summary or request up to 12 intervals per page.

GST, depreciation, capital gains and the single Medicare levy now cover
2026-27. FBT covers the year ended 31 March 2027. Excess contributions,
the invalid carer offset and the lodgment requirement still stop at
2025-26. Each worksheet explains which source it needs for the next year.

The production configuration counts tool names, success or failure,
elapsed time and reply size. For a rate limit refusal it counts only the
refusal and the address group. It stores no addresses, arguments, results
or caller identifiers. The limit stays at 60 requests per minute per
address at each location. See the [privacy notice](https://duguid.com.au/privacy/#connector-usage).

# v0.4.3

The hosted connector now gives totals and yearly figures first for hire
purchase, chattel mortgages, loan transactions, lessee leases and lease
remeasurements. For the rows, repeat the same facts with `response_detail`
set to `full` and pass each `next_offset` back as `offset` until it is null.
Each page includes up to 12 rows and their journal entries or statement
lines. The native server and the calculations are unchanged.

Replies are limited to 144 KiB including the protocol envelope. The
production and test Workers require Workers Paid and set a CPU limit of
10,000 ms per invocation. The request rate limit and expiry dates are unchanged.

# v0.4.2

The hosted connector now summarises bundled data by default. In
`get_data_freshness`, pass `kind` for one worksheet or `response_detail: "full"`
for up to 4 complete records at a time. Pass `next_offset` back as `offset`
with the same filters for the next page. The tool filter lists the 8 hosted
tools and includes the business-day calendar for `upcoming_super_deadlines`.

The descriptions now explain where the calculations run and direct callers
to `describe_tax_worksheet` for scope. Replies over 160 KiB return an error
without partial figures. The native server and calculation engines are unchanged.

# v0.4.1

Adds the tool metadata that connector directories check. The 8 tools, their inputs and the
159 served worksheet kinds are unchanged from `0.4.0`.

- **Titles in annotations.** Every tool in `tools/list` now carries its title in
  `annotations.title` as well as `title`.
- **Typed `frequency`.** `upcoming_super_deadlines` declares `frequency` as a string or
  null beside its list of accepted values.

# v0.4.0

Upgrades the linked core to `aus-accounting-mcp-core` `1.0.1` and
`australian-tax-calculators/v2.3.7`, and scopes the General Interest Charge (GIC) table
end date (`2027-03-31`) to `calc_payday_super_deadline` instead of stopping all 8 hosted
tools. The tools and 159 served worksheet kinds are unchanged from `0.3.0`.

- **Unknown inputs refused.** The linked `australian-tax-calculators` engine now
  refuses unknown input fields on all 181 worksheets instead of ignoring them (including
  a missing `s` in `july_2026_transitional_contributions` on the standalone
  `contribution-caps` command). On the hosted connector, `fbt_car_statutory` and
  `fbt_car_operating_cost` previously passed unknown fields through and now refuse
  them; the other 10 served worksheets fixed in `2.3.7` (including `contribution_caps`)
  already rejected unknown fields at the connector layer in `0.3.0`.
- **Scoped GIC expiry.** From `2027-03-31` UTC inclusive (whilst before
  `serve_until=2027-06-30`), only `calc_payday_super_deadline` refuses with a message
  naming the GIC end date and pointing to the local server. The other 7 tools keep
  answering through `2027-06-29` UTC inclusive and stop answering on `2027-06-30` UTC
  (`serve_until=2027-06-30`), whilst the 3 interest-bearing worksheet kinds
  (`ato_interest_penalties`, `transfer_balance` and `excess_contributions`) still fail
  closed against their own compiled-in table and `get_data_freshness` reports
  `OUTSIDE_RECORDED_PERIOD` past `2027-03-31`.
- **Other `2.3.7` fixes.** Removes `-0.00` output in `chattel_mortgage_schedule`, warns
  when `contribution_caps` omits `july_2026_transitional_contributions` and 2026-27
  concessional contributions (plus any proposed contribution) exceed the `$32,500` basic
  cap, and fixes 5 extreme-date crashes near 1900 and 2100.

The [calculators changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.3.7/packages/australian-tax-calculators/CHANGELOG.md)
lists every worksheet change.

# v0.3.0

Upgrades the linked worksheet engine from `australian-tax-calculators/v2.1.1` to
`australian-tax-calculators/v2.3.6`. The tools are the same 8 as in 0.2.0, and tool
calls are still refused from 31 March 2027 UTC (`serve_until=2027-03-31`), the end of
the published General Interest Charge rates.

- **2 more worksheets.** `calculate_tax_worksheet` serves 159 of the 181 worksheet
  kinds, adding `cpi_indexation` and `lease_remeasurement`.
- **July 2026 contributions.** `contribution_caps` takes the optional
  `july_2026_transitional_contributions` for 2026-27: qualifying contributions are
  disregarded up to the excess over the basic concessional cap (IT(TP)A 1997
  s 291-25). Leave it out for none.
- **Division 7A.** `review_div7a_loan` rounds an exact half cent of a minimum yearly
  repayment up. $12,350.00 with 1 year remaining at the 2022-23 benchmark rate of
  4.77% needs $12,939.10, not $12,939.09.
- **Payroll tax.** The payroll tax worksheets drop the cents that the Victorian,
  Queensland and South Australian Acts disregard, so a deduction, threshold or tax can
  change.
- **Rounding.** An exact half cent rounds up in every worksheet. An amount can change
  by 1 cent, and a total of several by more. `tofa_accruals` can change by more over
  a long term at a high rate.
- **Pensions and jobseeker payment.** `age_pension`, `disability_support_pension` and
  `carer_payment` apply the minimum rate near the cut-out. `age_pension` leaves the
  energy supplement out of the fortnightly rate where the person elected quarterly
  payment. `jobseeker_payment` works pharmaceutical allowance from 1 January 2027.
- **Housing.** `first_home_owner_grant` tests the New South Wales cap on the greater
  of price and unencumbered value, and the Western Australian cap for a home built on
  the greater of `total_value` and `cap_value`. It, `help_to_buy` and
  `home_guarantee` calculate to 30 June 2027 and warn after the day their rules were
  last read.
- **2027 land tax.** `land_tax` takes the 2027 year in New South Wales and Victoria,
  and `vic_property_taxes` takes 2027.
- **Stricter inputs.** `scale` for PAYG and study loan withholding must be a JSON
  integer such as `2`. 0.2.0 also took `2.0` and `true`. `aml_cdd_review` in
  `cdd_review` mode needs `service_commencement_date` where
  `acting_representative_foreign_pep` is true.

The [calculators changelog](https://github.com/ryanduguid/australian-accounting/blob/australian-tax-calculators/v2.3.6/packages/australian-tax-calculators/CHANGELOG.md)
lists every worksheet change.

# v0.2.0

Extends the hosted calculators Worker through 30 March 2027 UTC (`serve_until=2027-03-31`;
tool calls are refused from 31 March 2027 UTC) with the ATO's January to March 2027
General Interest Charge (11.93% p.a.) and Shortfall Interest Charge (7.93% p.a.)
rates, and upgrades the linked worksheet engine from `australian-tax-calculators/v2.0.0`
to `australian-tax-calculators/v2.1.1`. `calculate_tax_worksheet` now serves 157 of
the 179 worksheet kinds (adding `payroll_tax_group`, `gst_error_correction` and
`rental_property` now that their fixes are published in 2.1.1).

# v0.1.0

First release of the hosted calculators Worker: a stateless Streamable HTTP MCP
endpoint for 7 Aus Accounting MCP tools, built from this commit to
WebAssembly. `calculate_tax_worksheet` serves 154 of the 179 worksheet kinds of
australian-tax-calculators 2.0.0 (the list and the reasons for the other 25 are
in `apps/aus-accounting-mcp/core/data/released-worksheets.txt`), and `describe_tax_worksheet` returns one
kind's scope, inputs, periods and example. The tarball holds the `worker-build` output,
`wrangler.deploy.toml` for `duguid.com.au/mcp*` and `wrangler.test.toml` for
the test Worker on `duguid.com.au/mcp-test*`. Every tool call is refused from
the `serve_until` date in each reply's `x-connector-release` header.

Licensed under `AGPL-3.0-or-later` with section 7(b) attribution terms (see
NOTICE).
