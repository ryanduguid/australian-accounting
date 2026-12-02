# LodgeiT calculator adapter

Crate `lodgeit-calculator-adapter`, command `lodgeit-adapter`. A Rust port of
the Python `lodgeitadapter` package, which this repository no longer carries.

**Optional, off by default and never on a fallback path.** This component
calls the [LodgeiT Labs calculator constellation](https://lodgeit.org/calculators.html)
over the network, and it does so only when someone switches it on. Nothing else
in this repository depends on it. The Aus Accounting MCP stays offline, every
engine stays offline and a local calculation that fails does not reach out to
anything.

Unreleased development source. Not on crates.io, not published anywhere.

This application also has an [opt-in Core client catalogue](docs/core-security.md)
through a fixed read-only listing route. The [Core Clients API preview note](docs/core-clients-api-preview.md)
records the broader public documentation inspected on 9 October 2026 and the
boundaries for any additional client or workspace operations.

The [public transform interface note](docs/public-transform-surfaces.md) records
separate document, journal and asset migration interfaces discovered through
LodgeiT's subdomains, including their observed availability and input patterns.

## Three switches, not one

A request is sent only when all 3 are true:

1. remote access is enabled (`enabled: true` in `AdapterConfig`,
   `LODGEIT_ADAPTER_ENABLED=1` or `--enable-network` for one run);
2. a base URL is configured;
3. that base URL's host is on the allowlist.

The CLI asks for `--enable-network` every time it invokes a calculator.

Constructing a config, running discovery with remote access off, and recovering
from an error all send nothing. `tests/no_network_by_default.rs` proves each of
those with a dialler that fails the test on any connection attempt.

The Python package also had an MCP surface, `invoke_calculator` with a per-call
`network_acknowledged` switch. It was never released, had no entry point and
no other component consumed it, so the Rust port omits it. The offline Aus Accounting MCP is a separate application
and is unaffected.

## Build

Install Rust with rustup, then run from this directory:

```bash
cargo build --locked --release
```

The toolchain is pinned in `rust-toolchain.toml`. The executable is
`target/release/lodgeit-adapter` (`.exe` on Windows). It reads the reviewed
snapshots from this directory's `contracts/`, or from a `contracts/` directory
beside the executable when this source tree is not where it was built. No
Python runtime is needed.

## Use it

```bash
cargo run --locked --release -- contract
```

That reads the reviewed contract snapshot and touches no network. To call the
service:

```bash
cargo run --locked --release -- drift \
  --enable-network --base-url https://fbt-calculator-api-qkp3j5bjnq-ts.a.run.app
```

`drift` checks live discovery and the reviewed input schemas in
`/openapi.json`. Changes within a pinned schema fail the check even when its
reference and the API version stay the same. Newly listed calculators outside
the reviewed subset are reported separately. The snapshot remains a reviewed
input to this command.

```bash
cargo run --locked --release -- invoke \
  --enable-network --base-url https://fbt-calculator-api-qkp3j5bjnq-ts.a.run.app \
  --calculator urn:sbrm:calculator:div7a:at \
  --period urn:sbrm:period:div7a:fy2026 \
  --body fixtures/example-div7a-request.json \
  --evidence-out out/div7a-evidence.json
```

Every request you send should carry fabricated figures. The evidence file
records `synthetic_input`, and the flag travels with the file.

The evidence writer takes `synthetic` as a `bool`. Verification checks the
types of `synthetic_input` and `validation.accepted` when present, and reports
a `COMPUTED` record with `validation.accepted=false` as inconsistent. Older
records that omit these fields keep their existing verification behaviour.

A body file is JSON, and the money in it is written as a decimal string. The
snapshot's `request_number_fields` names which fields become JSON numbers on
the wire, and nothing else is converted: a reference of `0012` and an ABN stay
the strings they were written as, because their digits are an identity rather
than a quantity. A field the snapshot names that is not a number makes the
command refuse the body instead of sending a guess.

`--evidence-out` writes a record the monthly-close control plane can read. Its
`--label` is a slug, lower-case letters, digits and single hyphens, at most 120
characters, because that is what the consumer keys a source digest on.

## Outcomes, not results

Every call returns an `Outcome` with a `status`. Only `COMPUTED` carries
figures.

| Status | Means |
| --- | --- |
| `COMPUTED` | A 200 that matched the reviewed contract |
| `UPSTREAM_REFUSED` | The provider returned 400 with its own `refusal_class` |
| `UPSTREAM_REJECTED` | The provider returned 422: our request was malformed |
| `UPSTREAM_NOT_FOUND` | Unknown calculator or period URN |
| `UPSTREAM_THROTTLED` | 429 |
| `UPSTREAM_UNAVAILABLE` | 5xx, a timeout, a connection failure, an oversized body |
| `CONTRACT_FAILURE` | Answered, but not in a shape this adapter accepts |
| `REFUSED_TO_SEND` | Not enabled, or the target was not allowed |

A timeout is not a zero. A missing advisory is not a result. A 400 is the
provider working correctly.

## Money

Requests carry JSON numbers, because that is what the provider's schemas
declare. They are serialised from exact decimals (`src/decimal.rs`, a port of
Python's `decimal`) straight to their own digits, so `55000.10` reaches the
wire as `55000.10` and not as `55000.099999999998`. Responses are decoded with
every number kept as its digits, so the provider's figures survive whether it
sent a string or a number. `tests/wire_precision.rs` asserts against the bytes
the server received, not against a value that has been through a float.

## What is in here

| Path | What |
| --- | --- |
| `src/config.rs` | The 3 switches, the allowlist, the route list |
| `src/transport.rs`, `src/dial.rs`, `src/https.rs` | Bounded HTTP over rustls, no redirects, a byte ceiling, retries only where they are safe |
| `src/contract.rs` | Reviewed snapshots and drift reporting |
| `src/client.rs` | Discovery, invocation and the outcome table above |
| `src/decimal.rs`, `src/wire.rs` | Exact decimals in both directions |
| `src/evidence.rs` | Digest-bound evidence files |
| `src/cli.rs` | The command line |
| `src/core.rs` | The Core client catalogue preview |
| `src/trials/` | Comparison trials against the local engines |
| `examples/live_trials.rs` | One manual pass over the Division 7A and FBT car cases, with a record |
| `src/py*.rs` and the rest | The Python behaviour the port reproduces: JSON, text, paths, URLs, `argparse` |
| `src/bin/vectors.rs` | The differential harness's runner, built only with the `differential` feature |
| `contracts/` | The reviewed snapshots, with provenance |
| `fixtures/` | Fabricated cases with their derivations |

## The trials

`src/trials/` compares this repository's engines with the provider's
overlapping scope. It links the in-tree Rust engines by path:
`packages/div7a-loan-review` and `packages/australian-tax-calculators`.
Neither engine is the oracle: every case carries its own expected figure,
derived from the statute or the standard and written out in the case file,
and a disagreement is traced back to that.

The evaluation outcomes are `MATCH`, `NUMERIC_DIFFERENCE`, `SCOPE_MISMATCH`,
`UNSUPPORTED_PERIOD`, `CONTRACT_FAILURE`, `UPSTREAM_UNAVAILABLE`,
`LOCAL_REFUSED` and `NOT_RUN`. **They are not accounting-review states.** A
`MATCH` says 2 implementations agreed on a number. It does not say a loan
complies, a benefit is reportable or that a reviewer should sign anything.

- **Division 7A** (`src/trials/div7a.rs`): 6 conventions are aligned before
  any figure is compared, and the provider's `is_complying` label is recorded
  and never mapped onto the local engine's verdict. A case whose
  `income_year_start_date` is not 1 July of the mapped year of income is
  refused locally (`LOCAL_REFUSED`) and never sent: the local year runs 1 July
  to 30 June, and a substituted accounting period is outside its scope. A
  repayment dated outside that year is refused the same way, because
  s 109E(1)(c) counts only what is paid during the year of income.
  The comparison covers the minimum yearly repayment under s 109E(6), total
  repayments, shortfall and benchmark rate. It does not calculate or compare
  daily-balance interest under s 109E(7). For example, the provider returned
  `interest_accrued` of $294.80 for the fabricated D7A-1 loan in the
  [recorded trial](docs/live-trials-2026-11-06.json). A `MATCH` leaves that
  figure unverified. The standalone loan engine has separate
  [worked interest examples](../../packages/div7a-loan-review/tests/data/rollforward-anchors.json).
- **FBT** (`src/trials/fbt.rs`): one benefit category, the car statutory
  formula. Only the category taxable value crosses into the local aggregate
  worksheet. The single door that carries it refuses a grossed-up figure by its
  name and by its value, comparing the candidate against the figures the
  provider reported as already grossed up, because a caller that reads the
  wrong field keeps the right name. Both derived figures are then compared, the
  grossed-up amount and the FBT payable; a response carrying neither is a scope
  mismatch, not a match. Type 1 or type 2 is a required reviewed input, never
  the provider's engine-side default. A manual pass also compares the provider's
  taxable value with the local `fbt-car-statutory` worksheet and a separate figure.
- **Accounting depreciation** (`src/trials/depreciation.rs`): every range
  movement must reconcile exactly, where Python allowed a one-cent gap. The
  current snapshot requires cost additions in the range response and refuses
  one without them. Under an earlier snapshot, which did not, separate caller
  evidence of additions can be supplied. When the window starts before and
  reaches the acquisition date, that evidence must be positive and equal to the
  asset cost. A window ending before acquisition may have zero movement without
  additions evidence. Negative or conflicting additions are refused.
  The trial concerns accounting carrying amounts.
- **Fano** (`src/trials/fano.rs`): experimental, opt-in, model in the path. It
  produces suggestions and nothing else. `accepted_fact` is the classifier's
  verdict on its own prediction, not an approval, and a LodgeiT chart code needs
  a reviewed crosswalk before it means anything elsewhere.

A figure the provider repeats under one name is read as its last value, and a
repeated crosswalk code takes its last entry, as Python's `dict` reads them.

## Checks

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features differential -- -D warnings
cargo test --locked
```

The whole suite runs offline. The only sockets it opens are to loopback servers
the tests start themselves. One test, which checks real certificate handling
against the internet, is ignored by default; run it with
`cargo test --locked -- --ignored`.

`tests/BEHAVIOURS.md` maps each of the Python package's 305 tests to its Rust
test, or records why it has none.

A live probe is separate, manual and small: see
[docs/live-probe.md](docs/live-probe.md). Nothing schedules one, and upstream
availability never gates a build.

One was run on 18 September 2026, with the Python package: a drift check and
11 invocations across Division 7A, accounting depreciation and one FBT
category, all with fabricated inputs. The arithmetic agreed everywhere it was
meant to, the provider's own published pre-acquisition limitation was
reproduced and refused, and the probe found that the live advisory block is
shaped differently from the published standard. What it found, and the caveat
that it is a point-in-time reading, are in that document. Fano was not probed
and its live compatibility is unverified.

The Rust port ran fabricated Division 7A and FBT car cases against the live
service on 6 November 2026. [The record](docs/differential-2026-11-06.md) gives
each case, outcome and difference, and corrects the 18 September Division 7A
matches, which were at a remaining term one year short of s 109E(6).

## Core client catalogue preview

The separate `core` module reads one page of non-archived client identities
through a fixed Core API route. It requires explicit enablement and a
host-managed bearer token on each call. It requests no profile expansion,
returns client summaries and makes no automatic pagination or retry. It is
available only through the library, `lodgeit_calculator_adapter::core`.

Read [Core security and usage](docs/core-security.md) before using it. Returned
UUIDs, custom codes, private flags and continuations are sensitive. The public
preview reference was captured on 9 October 2026; offline fabricated tests pass,
and live tenant compatibility remains unverified.

## The Rust port

Differential harnesses ran the Python package and this crate side by side on
Windows and Linux over generated and directed cases, from the command line and
transport to the Core client and the trials, each gate at its own commit. On
those cases the crate matched the Python package's output, exit codes, HTTP
request bytes and evidence bytes, apart from the differences below and cases
the harnesses explained and counted apart (Python's hash order, and the Linux
stack band). The TLS handshake was normalised in those comparisons, not
compared byte for byte. These differences are deliberate:

- **Typed interfaces.** The library takes Rust types, so Python's runtime type
  checks have no counterpart, and a Rust `String` cannot hold a lone surrogate.
  A Division 7A case file's fields are typed when it is read: a list amount is
  refused with `TypeError`, where Python's `Decimal` reads a list as a decimal
  tuple, and repayment amounts are converted when the file is read, where
  Python converts them at first use. A Fano line's code and confidence cannot
  be `None`.
- **Non-Unicode input is refused.** A command-line argument that is not valid
  Unicode exits with status 2, and a `LODGEIT_ADAPTER_*` variable that is not
  valid Unicode is a configuration error. Python carries such bytes as
  surrogates. All 7 recognised variables are checked before any is parsed, so
  this refusal can come before another configuration error Python would
  report first.
- **Output.** Standard output is always UTF-8; `PYTHONIOENCODING` is not
  honoured. A failed write to standard output is reported at exit (status
  120, with Python's flush message), where Python can raise during the write
  once its buffer fills. An uncaught exception prints the traceback's header
  and last line, without frames.
- **TLS and hosts.** HTTPS uses rustls with the platform's certificate
  verifier. TLS and operating system error wording differs from OpenSSL's and
  Python's; the outcomes map them to the same status and do not show the
  wording. A non-ASCII allowlisted host, which Python would encode with IDNA,
  is refused. A socket close cannot fail.
- **Limits.** Nesting limits for JSON and `repr` reproduce Python's
  `RecursionError` points from measured stack costs. On Linux, where the stack
  starts at a different place in each process, a point can move by up to about
  7.6 KB of stack. Text is held as 32-bit code points, so the size at which
  memory runs out differs. A backoff sleep longer than about 292 years sleeps
  on Linux, where CPython refuses it. A lone surrogate in a route reaches the
  request URL as U+FFFD. A body file number beyond the decimal limits, such as
  `1e9999999999999999999999999999`, is refused with status 2, where Python
  raised an uncaught `decimal.InvalidOperation`.
- **Core.** Python clears the token, continuation, request body and response
  from its frame locals so a traceback cannot show them. A Rust `CoreError` holds only the
  category and status, and the token stays the caller's borrowed string.
  `list_clients_via` takes any dialler, which is how the tests stub the socket.
- **Engines.** The trials link the in-tree Rust engines. When the port was
  checked, they matched `div7a-loan-review` 0.3.2 and
  `australian-tax-calculators` 0.2.0. The FBT trial compares the local estimate
  using the full statutory gross-up ratios. A provider using the displayed
  four-decimal ratios can differ by more than the one-cent tolerance. The
  local FBT return labels are outside the comparison.
- **MCP.** The MCP surface is omitted, as described above.

## Boundary

This adapter calls a third-party service that says of itself: 'Response shapes
are not yet versioned and may change; nothing here is stable for production
integration.' Figures it returns are calculated on facts you supplied. They are
not a lodgement and not a review sign-off. The contract snapshots record a reading of the public service on one day.

<sub>Not tax, legal or financial advice. Ryan Duguid is not a registered tax agent or BAS agent. Support covers software issues reproduced with fabricated data: do not send taxpayer information or ask for advice, return preparation, tax-treatment confirmation or lodgement.</sub>
