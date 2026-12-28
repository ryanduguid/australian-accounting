# Security boundary

This Worker answers tool calls with public tax tables and the inputs in each
request. It keeps the body in memory only for that request. It makes no
outbound fetch. Observability is off and the code writes nothing to the
console. The local harness checks both the network and the logs.

The 0.5.0 production configuration sends [anonymous counts](README.md#anonymous-usage-counts)
to Workers Analytics Engine. For tool calls it sends the catalogue name,
outcome, elapsed time and reply size. For 429 responses it sends only
the refusal and address group. It never records arguments, results,
request identifiers, addresses, user agents or other caller details.
The private recorder runs inside the same Worker. The test deployment
has no analytics binding.

There is no sign-in and no session. Anyone who can reach the route can call the
[hosted tools](README.md). The following limits apply to each request.

- Both Workers require Workers Paid. Each invocation has a CPU limit of
  10,000 ms. Deploy a new version after a plan change.
- 60 requests a minute per caller address in each Cloudflare location, through
  the Workers rate-limit binding `LIMITER` in its own namespace. Its counters
  are approximate and per location. If the binding is missing or fails, the
  Worker refuses with 503.
- Request bodies over 16 KiB are refused before parsing, whether or not
  `Content-Length` is sent.
- Browser requests are accepted only from the listed origins. A request without
  `Origin` is accepted, as MCP clients outside a browser send none.

Before deploying to staging or production, verify the usage notice on the
[live privacy page](https://duguid.com.au/privacy/) and recheck the
[published outbound ranges](https://platform.claude.com/docs/en/api/ip-addresses).
If the notice is missing, stop. Confirm the account and plan, check that the route
fails closed and keep preview URLs and `workers.dev` off. Then run
[`live-check.mjs`](live-check.mjs) against the deployed endpoint.

Each release stops answering tool calls on its `serve_until` date (inclusive),
and stops answering `calc_payday_super_deadline` earlier on its
`CONNECTOR_GIC_UNTIL` date (inclusive), so a release built with one year's
tables or GIC quarter cannot keep serving after they may have changed. An
engine refuses periods it holds no table for.

Report suspected security issues through the repository's private vulnerability
reporting process.
