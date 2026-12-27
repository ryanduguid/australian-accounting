# Aus Accounting MCP calculators on Cloudflare Workers

A stateless Streamable HTTP MCP endpoint for 8 tools of
the native Aus Accounting MCP server. It serves `calculate_tax_worksheet`,
`describe_tax_worksheet`, `calc_payday_super_deadline`, `upcoming_super_deadlines`,
`get_div7a_benchmark_rate`, `review_div7a_loan`, `refuse_div7a` and
`get_data_freshness`. Each tool call runs
[the core](../../apps/aus-accounting-mcp/core/) compiled to WebAssembly. The
hosted connector pages long schedules without changing the calculations.

### Read a schedule

`calculate_tax_worksheet` returns totals and yearly figures first for
`hire_purchase_schedule`, `chattel_mortgage_schedule`, `loan_transactions`,
`lessee_lease` and `lease_remeasurement`. The summary includes `row_count`.
To get the rows, repeat the same facts with `"response_detail": "full"`
and `"offset": 0` alongside `facts`. Each page adds up to 12 rows. Set
`offset` to the returned `next_offset` until it is null.

Use `schedule` for hire purchase, chattel mortgages and lessee leases,
`statement_rows` for loan transactions and `revised_schedule` for a lease
remeasurement. Each page includes the matching payment and period journals
or statement lines where applicable. Count totals and yearly figures once.

### Check the data behind a result

`get_data_freshness` summarises the bundled datasets. Pass `tool` to narrow
the report to one of the 8 hosted tools. For example, `upcoming_super_deadlines`
uses the business-day calendar. With `as_at` in YYYY-MM-DD form, the summary
counts how many records cover that date. Coverage cannot establish that a rate
is current. Check mutable facts against current official sources.

Pass `{"kind":"gst"}` for the complete GST worksheet record. For a full report,
pass `{"response_detail":"full"}`. This returns up to 4 records with their
periods, sources and provenance. Repeat the same request with `offset` set to
the returned `next_offset` until that field is null. Use `describe_tax_worksheet`
to check the scope of a calculation.

The reply limit is 144 KiB of UTF-8, including the protocol envelope. An
oversized result returns an error without partial figures. The reference tests
also limit freshness summaries to 6 KiB and detailed examples to 64 KiB.

## Build and check

Use Rust 1.99 and Node.js 26.11.1. From this directory:

```sh
rustup target add wasm32-unknown-unknown
cargo install worker-build --version 0.9.0 --locked
npm ci --ignore-scripts
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown --lib -- -D warnings
cargo test --locked
AUS_ACCOUNTING_CONNECTOR_SERVE_UNTIL=2000-01-01 worker-build --release --out-dir build-expired
worker-build --release
npm test
npm run dry-run
```

`npm test` runs both bundles in local workerd through Miniflare, with every
outbound request recorded and refused. It posts the 33 conformance cases, and
the tools without required arguments, each served worksheet kind's
catalogue example and 3 `describe_tax_worksheet` calls, to `/mcp` in both protocol eras and
compares each complete `result` byte for byte with
[`tests/fixtures/reference.json`](tests/fixtures/reference.json): the same
handler's replies, computed natively by `cargo test` from the engines the core
links. So the WebAssembly build in workerd must answer exactly as the
native build does. The one difference allowed is
`_meta["io.modelcontextprotocol/serverInfo"]` on 2026-07-28 results, which
names the build producing them. `npm run measure` prints local wall times for
each case; they are not Cloudflare's CPU accounting.

[`tests/reference.rs`](tests/reference.rs) fails `cargo test` when the fixture
differs from this commit's replies, as it does after an engine change to a
reply it records; replies it does not record, such as a file note, are not
compared. Record it again from this directory with:

```sh
RECORD_REFERENCE=1 cargo test --locked --test reference
```

The fixture was first recorded from the native stdio server of draft PR 599. It
is now recorded from this repository alone, so it no longer compares the
Worker with that server; the core's own tests compare the core with the conformance
cases and the Python server's recorded refusals and Division 7A results.

`worker-build` 0.9.0 uses a source-phase import for WebAssembly.
Miniflare 5 and Wrangler share the workerd runtime in
[`package-lock.json`](package-lock.json).

Do not enable Cargo release stripping: the wasm-bindgen packaging step needs
the target feature metadata.

## HTTP contract

Only `POST /mcp` reaches the handler; a query string is ignored and any other
path gets 404. The test Worker's `MCP_PATH` var, set to exactly `/mcp-test`,
moves that one path to `/mcp-test`; any other value leaves it at `/mcp`. The handler speaks MCP 2026-07-28 (`server/discover`,
`tools/list`, `tools/call`) and, without sessions, the `initialize` handshake of
2025-11-25 and 2025-06-18. It never sends `Mcp-Session-Id` and ignores one it
receives.

| Request | Reply |
| --- | --- |
| GET, DELETE or another method | 405, `Allow: POST` |
| `Origin` other than claude.ai, claude.com, chatgpt.com or duguid.com.au | 403 |
| Body over 16 KiB, by `Content-Length` or as read | 413, before parsing |
| Body not `application/json` | 415 |
| JSON-RPC response, batch or malformed JSON | 400 |
| Notification | 202, no body |
| Protocol header and body version differ, or a missing `Mcp-Method` or `Mcp-Name` | 400, `-32020` |
| Unsupported protocol version | 400, `-32022` with the supported versions |
| Unknown method | 404, `-32601` (200 before 2026-07-28, where 404 ends a session) |
| Over 60 requests a minute from one address in one location | 429, `Retry-After: 60` |
| Rate limiter unavailable | 503 |

Each release refuses every tool call from its `serve_until` date (inclusive),
fixed by [`build.rs`](build.rs) as the earliest of the day before the next
1 July and the business-day calendar's `verified_until`. It refuses
`calc_payday_super_deadline` earlier, from the end of the GIC table's last
quarter (`CONNECTOR_GIC_UNTIL`, inclusive). The release, its commit and
`serve_until` are in the `x-connector-release` header of every reply;
`serverInfo` gives the version and commit.

## Deployment status

Connect to `https://duguid.com.au/mcp` over Streamable HTTP without an API key.
The `x-connector-release` header identifies the deployed version and commit.
[`aus-accounting-connector/v0.4.3`](RELEASE_NOTES.md#v043) serves 159 of
181 worksheet kinds. It refuses tool calls from
30 June 2027 UTC (`serve_until=2027-06-30`), and refuses
`calc_payday_super_deadline` from 31 March 2027 UTC.

A tag `aus-accounting-connector/vX.Y.Z` on main's
head runs
[`release-aus-accounting-connector.yml`](../../.github/workflows/release-aus-accounting-connector.yml):
once main's checks have passed for that commit, it builds the bundle from the
commit's date, runs `npm test`, attests
`aus-accounting-connector-X.Y.Z.tar.gz` and publishes it in an immutable
release. The tarball holds `build/worker/`, `wrangler.deploy.toml` (this
`wrangler.toml`) and [`wrangler.test.toml`](wrangler.test.toml): the test
Worker `aus-accounting-connector-test` on `duguid.com.au/mcp-test*`, with the
same bundle, its own limiter namespace and no storage. Both configurations
limit each invocation to 10,000 ms of CPU on Workers Paid. No workflow
deploys either Worker or holds a Cloudflare token. Deploy from the unpacked tarball with
`npx wrangler@4.177.0 deploy --config wrangler.test.toml` (or
`wrangler.deploy.toml`), without `--no-bundle`: that flag uploads only
`shim.mjs`, 0.16 KiB, and leaves out the WebAssembly.
Deploying needs a separate approval and Ryan's own Cloudflare sign-in;
[SECURITY.md](SECURITY.md) lists what must hold first.
[`live-check.mjs`](live-check.mjs) checks a running endpoint with the
conformance cases; its tests run it only against the local Worker.

Ryan Duguid's code is licensed under [AGPL-3.0-or-later](../../LICENSE) with [section 7(b) attribution terms](../../NOTICE).

Versions released before this change keep the licences they were released with, including any future grants under those terms.
