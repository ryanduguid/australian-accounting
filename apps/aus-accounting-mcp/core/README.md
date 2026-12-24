# Aus Accounting MCP core

The core runs the [8 hosted tools](../../../tools/aus-accounting-connector/README.md)
of the native Aus Accounting MCP server without a transport.
`call(name, arguments)` checks the
arguments, applies the effective input models, runs the linked engine and
validates the result against the tool's declared output schema, returning the
complete `tools/call` result. It reads no clock, file or network and has no MCP
SDK, so it builds for `wasm32-unknown-unknown` as well as natively.

The hosted connector keeps a smaller catalogue than the local native server.
For PAYG and study loan withholding, use a JSON integer token such as `2`.
The connector rejects `2.0` and `2e0` even if a JSON Schema validator accepts
them. It also refuses strings and booleans. See the [worksheet migration
notes](../NATIVE.md#moving-from-calculators-200-to-211) for group payroll inputs.

`calculate_tax_worksheet` serves 159 of the 181 worksheet kinds of the released
australian-tax-calculators 2.3.6, pinned in
[`data/released-worksheets.txt`](data/released-worksheets.txt): 14 with typed
facts, and the rest through `WorksheetFacts`, which takes the inputs the kind's
catalogue entry lists, as the local server does. `build.rs` works out each
pinned kind's catalogue entry once at build time and fails if the linked engine
lacks one; kinds added on `main` join when the list moves to the next release.
No request builds the whole catalogue. `describe_tax_worksheet` returns one
kind's entry (scope, inputs, periods and example), since a hosted client has
no scope resource to read it from. The other 22 return a date, label,
provision or flag in `amounts` or `rates`, which the published output model
refuses; the list names them all.

`contribution_caps` has typed facts. Its schema also takes the engine's optional
`july_2026_transitional_contributions`; the engine's other optional inputs for that
kind stay outside the published schema.

The code and data come from the draft native server (pull request 599, branch
`ryan/b1-rust-mcp-2026-11-08`, head `caff9b7`): `AccountingServer::call`, the
adapters for these tools, `contracts.rs`, `validation.rs`, and those tools'
entries in `catalogue.v1.json` and `effective-inputs.v1.json`. The draft's other
tools, its retrieval modules and its stdio server are not here. Its
`get_data_freshness` also reports engines this core does not link (benchmarks,
lodgment program, GST rules and reviewed rates), so here it reports only the
datasets of the tools above; `freshness::report_on` takes the extra rows.
The draft's `validate`, `file_note` and freshness `row` are restructured here
without a change in behaviour, so that no function passes 50 lines or 8
parameters: `validate` is split across `validation.rs` and
`validation/scalars.rs`.

`div7a-loan-review` and `payday-super-checker` are linked by path, so their
results follow `packages/` at this commit. `australian-tax-calculators` is
linked at its release tag, `australian-tax-calculators/v2.3.6`, so worksheet
results are the released 2.3.6 code whatever `packages/australian-tax-calculators`
holds on `main`; a test fails if the list and the linked version disagree.

One change from the draft: `review_div7a_loan` refuses a remaining term that
cannot hold on a loan the gate passed, as the Python server on `main` does
(`_remaining_term_refusal`, `_term_left_refusal` and `_refuse` in
`aus_accounting_mcp/adapters/div7a.py`). The engine's
`minimum_yearly_repayment` takes no loan term and checks no remaining-term
limit, so the draft's adapter worked out a lower repayment for, say, a remaining
term of 8 years on a loan whose maximum term is 7. `adapters/div7a.rs` now calls
the engine's `repayment_within` with the maximum term the security facts give
and `maximum_term_years`, so the engine refuses with
`REFUSED_REMAINING_TERM_ABOVE_MAXIMUM_TERM`,
`REFUSED_REMAINING_TERM_ABOVE_LOAN_TERM` or
`REFUSED_REMAINING_TERM_ABOVE_TERM_LESS_YEARS_ELAPSED` and leaves out its caveat
that `maximum_term_years` was not supplied.
[`tests/div7a_python.rs`](tests/div7a_python.rs) compares the verdicts, codes,
reasons and figures with the Python server's results, recorded in
`tests/fixtures/python-div7a.json`. The draft server needs this adapter, or
these refusals, before it replaces the Python server.

`main` at 149f98ad widened the engine's PAYG withholding scope to quarterly
pays, scale 4, tax offsets, the Medicare levy adjustment and 53 or 27 pays. The
published input schema still admits none of them, so `adapters/tax.rs` now
narrows the whole new scope to the published 0.2.0 words; without that,
`every_year_a_scope_names_is_an_advertised_period` fails. The draft's
`NARROWED_SCOPE` holds the same entry with the old wording, so it needs the
same change. `main` at 0be34fb0 likewise widened study loan withholding to
2025-26 pays from 24 September 2025, which the schema's fixed 2026-27 year does
not admit, so that scope is narrowed to the engine's words before that change.
`main` at 17188fa6 added quarterly pays to it, which the schema's pay periods do
not admit; the same entry narrows that text too. `main` at 87a3f76d added
Medicare levy exemption days, which the published Medicare levy facts cannot
give. Those facts also take no SAPTO, spouse or dependant inputs, so that scope
describes only the single full-year resident without SAPTO, offsets or exemption
that they state.

## Check

Use Rust 1.99. From this directory:

```sh
rustup target add wasm32-unknown-unknown
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown --lib -- -D warnings
cargo test --locked
cargo build --locked --release --target wasm32-unknown-unknown
```

`cargo test` replays the 33 cases in [`../conformance/cases.json`](../conformance/cases.json)
through `call`, and [`tests/validation.rs`](tests/validation.rs) compares the
argument refusals with the Python server's, recorded in
`tests/fixtures/python-refusals.json`.

Ryan Duguid's code is licensed under [AGPL-3.0-or-later](../../../LICENSE) with [section 7(b) attribution terms](../../../NOTICE).

Versions released before this change keep the licences they were released with, including any future grants under those terms.
