# Aus Accounting MCP calculators on Cloudflare Workers

Version 0.5.0 provides a stateless Streamable HTTP MCP endpoint for 14 tools of
the native Aus Accounting MCP server. It serves `calculate_tax_worksheet`,
`describe_tax_worksheet`, `calc_payday_super_deadline`, `upcoming_super_deadlines`,
`get_div7a_benchmark_rate`, `review_div7a_loan`, `refuse_div7a`,
`get_data_freshness`, `get_lodgment_due_dates`, `get_reviewed_rate`,
`validate_abn`, `validate_acn`, `list_ato_benchmark_industries` and
`get_ato_benchmarks`. Each tool call runs
[the core](../../apps/aus-accounting-mcp/core/) compiled to WebAssembly. The
hosted connector pages long schedules without changing the calculations.

Send only public or synthetic inputs. The ABN and ACN checks test the
digits. They cannot establish registration or ownership. The rate lookup
uses a dated copy and refuses unsupported periods. Confirm lodgment dates
with the ATO and keep any unknowns. For benchmark comparisons, omit missing
expenses and use zero only for an amount established as zero.

### Read a schedule

`calculate_tax_worksheet` returns totals and yearly figures first for
`hire_purchase_schedule`, `chattel_mortgage_schedule`, `loan_transactions`,
`lessee_lease`, `lease_remeasurement` and `tofa_accruals`. The summary
includes `row_count`.
To get the rows, repeat the same facts with `"response_detail": "full"`
and `"offset": 0` alongside `facts`. Each page adds up to 12 rows. Set
`offset` to the returned `next_offset` until it is null.

Use `schedule` for hire purchase, chattel mortgages and lessee leases,
`statement_rows` for loan transactions, `revised_schedule` for a lease
remeasurement and `intervals` for TOFA accruals. Each page includes the
matching payment and period journals or statement lines where applicable.
Count totals and yearly figures once.

### Check the data behind a result

`get_data_freshness` summarises the bundled datasets. Pass `tool` to narrow
the report to one of the 14 hosted tools. For example, `upcoming_super_deadlines`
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

Use Rust 1.101.0 and Node.js 26.11.1. From this directory:

```sh
rustup target add wasm32-unknown-unknown
cargo install worker-build --version 0.10.0 --locked
npm ci --ignore-scripts
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown --lib -- -D warnings
cargo test --locked
AUS_ACCOUNTING_CONNECTOR_SERVE_UNTIL=2000-01-01 worker-build --release --out-dir build-expired
worker-build --release
npm test
node --test tests/stress-check.test.mjs
npm run dry-run
```

`npm test` runs both bundles in local workerd through Miniflare, with every
outbound request recorded and refused. It posts the 53 conformance cases,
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

`worker-build` 0.10.0 uses a source-phase import for WebAssembly.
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

MCP `tools/list` keeps each tool's title, annotations, input rules and safety
guidance. It omits generated input field titles and optional output schemas.
The HTTP manifest and OpenAPI document retain the full schemas. The JSON
result for all 14 tools fits in 57 KiB before the JSON-RPC envelope.
The original 8 retain their 38 KiB limit.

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
[Version 0.4.3](RELEASE_NOTES.md#v043) has 8 tools and
[version 0.5.0](RELEASE_NOTES.md#v050) has 14. Both serve 159 of
181 worksheet kinds and refuse tool calls from
30 June 2027 UTC (`serve_until=2027-06-30`) and refuse
`calc_payday_super_deadline` from 31 March 2027 UTC.

Do not deploy this change to either Worker until the
[live privacy notice](https://duguid.com.au/privacy/) describes the counters
below. This applies even if the analytics binding is absent.

## Anonymous usage counts

Only the 0.5.0 production configuration has the `USAGE` binding.
Each hosted tool call that
reaches the calculator or validation step contributes one event. Errors,
refusals and oversized results count as failures. A completed review
can still have an unknown verdict. Discovery and pings do not count as
tool calls. The rate limiter runs before the Worker reads the body, so
a 429 records only the refusal and address group.

The private [entry point](entry.mjs) measures elapsed milliseconds from
receipt to the local recorder, including dispatch. The deployed
[clock](https://developers.cloudflare.com/workers/runtime-apis/performance/)
stops during CPU work. Use the staging trace to measure CPU time.
Reply bytes count the body before compression. Failed counter writes
do not affect tool replies.

Use [sampling weights](https://developers.cloudflare.com/analytics/analytics-engine/sampling/)
to estimate counts and means. Analytics Engine
[keeps events for 3 months](https://developers.cloudflare.com/analytics/analytics-engine/limits/).

```sql
SELECT index1 AS tool, blob1 AS outcome,
       sum(_sample_interval) AS requests,
       sum(double1 * _sample_interval) / sum(_sample_interval) AS mean_ms,
       sum(double2 * _sample_interval) / sum(_sample_interval) AS mean_bytes
FROM aus_accounting_usage
WHERE index1 != 'rate_limited'
GROUP BY index1, blob1
```

Count rate limit refusals separately.

```sql
SELECT blob1 AS address_group, sum(_sample_interval) AS refusals
FROM aus_accounting_usage
WHERE index1 = 'rate_limited'
GROUP BY blob1
```

For `rate_limited`, the group is `published`, `other` or `unknown` for
an absent or invalid address. A match with the
[published outbound ranges](https://platform.claude.com/docs/en/api/ip-addresses)
cannot identify a customer. Tool calls omit the address group.
See [SECURITY.md](SECURITY.md) for the data boundary.

## Before tagging a release

Check [SECURITY.md](SECURITY.md) and get deployment approval. Use a clean
checkout of main's head and the pinned tools above. Set
`AUS_ACCOUNTING_CONNECTOR_COMMIT` to the full commit ID and
`SOURCE_DATE_EPOCH` to its Unix commit time (`git log -1 --format=%ct`).
Build with `worker-build --release`. From this directory, use the pinned
Wrangler to upload that bundle with `versions upload --config wrangler.test.toml`
and switch the existing test Worker to that version at 100% with
`versions deploy <version-id>@100% --config wrangler.test.toml`.
Check the deployment and the release header on `/mcp-test`.

Run `node stress-check.mjs <commit> <version-id>` with the same sign-in.
It calls only `/mcp-test`, using synthetic examples of every released
worksheet and the first and last pages of every maximum schedule. It checks
the required fields, amounts, decisions and complete ordered answer against
[`tests/fixtures/stress-results.json`](tests/fixtures/stress-results.json).
Each SHA-256 digest covers both the arguments and the structured answer,
including every row on that page. To inspect an intentional change, run
`node tests/snapshot-stress.mjs` on the local build. Check changed answers
against the native engine before replacing any digests. The release job
never updates them.

The check also compares lodgment dates, reviewed rates, ABN and ACN checks,
both benchmark tools and a full page of data freshness with the native replies
in [reference.json](tests/fixtures/reference.json). It checks the tool list
and GST description and repeats the heaviest calls. Allow about 5 minutes.
The script waits at least 1.25 seconds between requests. It matches each
reply to a filtered Wrangler trace and writes the case name, CPU time in
milliseconds, reply bytes, SHA-256 digest and outcome to standard error.
Missing evidence, a failed call, 10,000 ms of CPU or a reply over
144 KiB blocks release.

Save standard output alone as the tag message. Check the exit status
before signing. On failure, fix the cause and rerun the whole check.
On success use `git tag -s -F <message-file> aus-accounting-connector/vX.Y.Z <commit>`.
The [release workflow](../../.github/workflows/release-aus-accounting-connector.yml)
requires the repository owner to sign and push the tag. It checks the
measurements against that exact version, commit and case list. The
measurements must be less than 24 hours old. The test Worker returns its
Cloudflare version ID on each call. It must match the traced version.
CI replays every case on `/mcp-test` and then on the bundle it packs,
checking the release header, result, byte count and SHA-256 digest of
every reply. Only the staging trace supplies CPU time. Allow another
5 minutes for the staging replay.
When extending the data, update the accepted stop date in `stress-check.mjs`
and the [monitor](health/README.md) together.

The workflow requires main's checks to pass, builds the bundle from the
commit's date, runs `npm test`, attests
`aus-accounting-connector-X.Y.Z.tar.gz` and publishes it in an immutable
release. The tarball holds `entry.mjs`, `build/`, `wrangler.deploy.toml` (this
`wrangler.toml`) and [`wrangler.test.toml`](wrangler.test.toml): the test
Worker `aus-accounting-connector-test` on `duguid.com.au/mcp-test*`, with the
same bundle, its own limiter namespace and no storage. Both configurations
limit each invocation to 10,000 ms of CPU on Workers Paid. No workflow
deploys either Worker or holds a Cloudflare token. Deploy from the unpacked tarball with
`npx wrangler@4.177.0 deploy --config wrangler.test.toml` (or
`wrangler.deploy.toml`), with bundling enabled so the upload
includes the imported WebAssembly and its JavaScript bindings.
Deploying requires separate approval and Ryan’s Cloudflare sign-in.
[`live-check.mjs`](live-check.mjs) checks a running endpoint with the
conformance cases; its tests run it only against the local Worker.

Ryan Duguid's code is licensed under [AGPL-3.0-or-later](../../LICENSE) with [section 7(b) attribution terms](../../NOTICE).

Versions released before this change keep the licences they were released with, including any future grants under those terms.
