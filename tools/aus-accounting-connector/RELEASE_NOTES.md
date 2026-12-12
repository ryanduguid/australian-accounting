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
