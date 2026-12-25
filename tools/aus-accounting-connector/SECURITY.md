# Security boundary

This Worker answers tool calls with public tax tables and the inputs in each
request. It has no secret binding, no storage binding (KV, R2, D1, Durable
Objects, Cache API or Queues), no outbound `fetch` and no logging: observability
is off in `wrangler.toml` and the code writes nothing to the console. A request
body is held in memory only for the request that carries it. The harness checks
that the Worker makes no outbound request and that workerd's output never holds
a request body.

There is no sign-in and no session. Anyone who can reach the route can call the
[hosted tools](README.md). The following limits apply to each request.

- Cloudflare Workers Free applies a 10 ms CPU allowance per invocation. Free
  deployments omit custom CPU limits.
- 60 requests a minute per caller address in each Cloudflare location, through
  the Workers rate-limit binding `LIMITER` in its own namespace. Its counters
  are approximate and per location. If the binding is missing or fails, the
  Worker refuses with 503.
- Request bodies over 16 KiB are refused before parsing, whether or not
  `Content-Length` is sent.
- Browser requests are accepted only from the listed origins. A request without
  `Origin` is accepted, as MCP clients outside a browser send none.

The account's daily request allowance is shared by every Worker in the account.
Before any deployment, confirm the account, set the route to fail closed when
that allowance is spent, keep preview URLs and `workers.dev` off, and run
[`live-check.mjs`](live-check.mjs) against the deployed endpoint.

Each release stops answering tool calls on its `serve_until` date (inclusive),
and stops answering `calc_payday_super_deadline` earlier on its
`CONNECTOR_GIC_UNTIL` date (inclusive), so a release built with one year's
tables or GIC quarter cannot keep serving after they may have changed. An
engine refuses periods it holds no table for.

Report suspected security issues through the repository's private vulnerability
reporting process.
