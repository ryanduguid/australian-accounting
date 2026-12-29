# Contributing

## Adapter boundary

Keep MCP registration and policy refusals in `aus_accounting_mcp/server.py`. The
`aus_accounting_mcp/adapters/` modules validate and translate inputs for the delegated
engines and serialise their results; they do not copy statutory calculations, datasets,
rates or dates into this facade. Shared monetary validation belongs in
`aus_accounting_mcp/money.py`. `aus_accounting_mcp/identifiers.py` holds the ABN and ACN
check digit arithmetic, because no published engine holds it and it carries no rate, date or
dataset. `aus_accounting_mcp/rate_records/` is a copy of `packages/au-tax-rates-data/data`,
because no published engine holds those reviewed records either; `reviewed_rates.py` only
looks one up, and the root `tests/test_rate_records_copy.py` fails when the 2 differ, so change
a figure in the dataset and copy it here. Tests and examples must use fabricated, synthetic data; the one exception is a
worked example a source publishes to define a format, attributed where it is used.

## Calculators for a source checkout

From 0.17.2 the server installs the calculators as a dependency. The workspace leaves that
wheel out, so a checkout runs the executable you supply. The suite builds it from
`packages/australian-tax-calculators` when you supply none. To run the server from a
checkout with a released executable, install 2.3.8 as below and give the executable's
SHA-256 in `AUS_TAX_CALCULATORS_SHA256`: the checkout records digests for its oldest
accepted release only. The published 0.17.0 server refuses 2.3.8: keep calculators 2.3.0
with server 0.17.0, 2.2.0 with 0.16.0, 2.1.3 with 0.15.1, 2.1.1 with 0.15.0 and 2.0.0 with 0.14.2.

On x86_64 Linux, the installer downloads the
[australian-tax-calculators/v2.3.8 release](https://github.com/ryanduguid/australian-accounting/releases/tag/australian-tax-calculators/v2.3.8),
verifies it and adds its folder to `PATH`:

```sh
curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/ryanduguid/release-policy/d7039efe6d8c441f1f213c674902909e80535599/scripts/install.sh | sh -s -- ryanduguid/australian-accounting australian-tax-calculators/v2.3.8 --modify-path
```

In PowerShell on x86_64 Windows:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/ryanduguid/release-policy/d7039efe6d8c441f1f213c674902909e80535599/scripts/install.ps1))) ryanduguid/australian-accounting australian-tax-calculators/v2.3.8 -ModifyPath
```

Both need the [GitHub CLI](https://cli.github.com/), with no sign-in, and install nothing
unless the release's provenance and `SHA256SUMS` check out; the
[calculators README](https://github.com/ryanduguid/australian-accounting/tree/main/packages/australian-tax-calculators#install) says
what they check and where the executable goes. Restart your MCP client afterwards so it
sees the new `PATH`. On Linux, a client started from a desktop menu does not read the
shell startup file that sets it: give that client `AUS_TAX_CALCULATORS_BIN`, the
executable's path in the folder the installer names. Other platforms build it from
[source](../../packages/australian-tax-calculators).

## Calculators releases

`CALCULATORS_VERSION`, `CALCULATORS_SIGNER` and `RELEASED_DIGESTS` in
`aus_accounting_mcp/adapters/tax.py` name the oldest calculators release the server accepts.
The requirement in `pyproject.toml` starts at the same version and ends before the next minor
release. pip and uv give users a later patch without a server release, and the server checks
that executable against the digest its wheel's `RECORD` lists. To raise the floor, change
those constants and the requirement, then regenerate both lockfiles once PyPI holds the
version. A new minor release needs a server release.

## Compatibility metadata

The Rust server links the engines in its `Cargo.toml`. The Python server uses
`pyproject.toml` and `uv.lock`. In `compatibility.json`, the engine versions follow
the Rust dependencies in that checkout. To check which engines a published
server contains, read the file at its release tag. A standalone engine can
move ahead on `main` before the next server release. `server.json` records the
published MCP Registry package. Change these records only as part of a
release and verify each link against the published artefact.

## Demo evidence

The demo must call real registered MCP tools with fabricated inputs and show both the
synthetic BAS result and Division 7A loan-review outcome. `docs/quick-proof.txt` is the accessible
source of truth; `docs/quick-proof.webp` is derived media. Regenerate and review both when
demo output changes, then run the supplementary demo and media checks in `AGENTS.md`.

## Release handoff

Do not publish from a contribution branch. The release commit sets one version in
`VERSION`, `Cargo.toml`, `Cargo.lock`, `CITATION.cff`, `compatibility.json`, both
`server.json` files, `mcpb/manifest.json`, the first `RELEASE_NOTES.md` heading and every
README, `docs/` and `clients/` install command. The tests refuse a mismatch. The Python
server keeps its own version in `pyproject.toml` and is not released again.

The release workflow, `release-aus-accounting-mcp.yml`, builds and tests the executable for
6 targets. Rehearse the release in this order, once the commit is `main`'s head:

1. Start the release workflow by hand. This dry run publishes nothing. It wraps its
   executables in wheels and starts them through `uvx` on Linux, Windows and macOS, with and
   without the `--with` option that earlier versions needed.
2. Start **Bundle aus-accounting-mcp** by hand with that run's ID. It packs the Claude
   Desktop bundle from the same executables and starts it on all 3 systems.
3. Open that bundle in Claude Desktop on Windows and on macOS.

To release, push each tag after the previous step succeeds:

1. `aus-accounting-mcp/vX.Y.Z` creates the attested GitHub release. For 1.0.0 only, the
   **Publish to PyPI** step then publishes the wheels through the
   `pypi-aus-accounting-mcp` environment. It is the last PyPI release.
2. `aus-accounting-mcp-bundle-vX.Y.Z`, on the same commit, publishes the bundle as its own
   release. The workflow refuses any other commit. This tag has no slash, because the MCP
   Registry refuses a release URL whose tag has one.
3. Dispatch **Publish to MCP Registry** from `main`. Its unprivileged `preflight` job runs
   `scripts/registry_preflight.py`: `server.json` and the README must name `VERSION`, and
   both GitHub releases must be published. It reads the bundle's SHA-256 from the release,
   downloads the bundle, and verifies that digest and the attestation. The `publish` job then
   adds the digest to the reviewed `server.json` and publishes it through the `mcp-registry`
   environment.

The environment's required reviewer and `main`-only deployment branch rule are repository
settings; the workflow cannot prove they are configured, so check them before relying on
the approval boundary. Run the preflight locally with
`python scripts/registry_preflight.py`; it makes public reads only.

After publication, the read-only `readback` job requires one exact-name active latest
Registry entry matching the bundle, its SHA-256, the version, repository and stdio
transport. Its summary links to the exact Registry record. If a public read fails after
publication, rerun the failed job. To verify locally from the published version's source,
run `python scripts/registry_preflight.py --readback`.
