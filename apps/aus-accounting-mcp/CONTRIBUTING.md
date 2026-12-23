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

Releases after 0.17.0 install the calculators as a dependency. The workspace leaves that
wheel out, so a checkout runs the executable you supply. The suite builds it from
`packages/australian-tax-calculators` when you supply none. To run the server from a
checkout with a released executable, install 2.3.3 as below and give the executable's
SHA-256 in `AUS_TAX_CALCULATORS_SHA256`: the checkout records digests for its oldest
accepted release only. The published 0.17.0 server refuses 2.3.3: keep calculators 2.3.0
with server 0.17.0, 2.2.0 with 0.16.0, 2.1.3 with 0.15.1, 2.1.1 with 0.15.0 and 2.0.0 with 0.14.2.

On x86_64 Linux, the installer downloads the
[australian-tax-calculators/v2.3.3 release](https://github.com/ryanduguid/australian-accounting/releases/tag/australian-tax-calculators/v2.3.3),
verifies it and adds its folder to `PATH`:

```sh
curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/ryanduguid/release-policy/d7039efe6d8c441f1f213c674902909e80535599/scripts/install.sh | sh -s -- ryanduguid/australian-accounting australian-tax-calculators/v2.3.3 --modify-path
```

In PowerShell on x86_64 Windows:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/ryanduguid/release-policy/d7039efe6d8c441f1f213c674902909e80535599/scripts/install.ps1))) ryanduguid/australian-accounting australian-tax-calculators/v2.3.3 -ModifyPath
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

Engine dependency pins live in `pyproject.toml` and `uv.lock`. `compatibility.json`
records the last verified published server version and the matching engine releases;
`server.json` records the published MCP Registry package. An unreleased source version
may therefore be ahead of both files. Change compatibility metadata only as part of a
release handoff, and keep repository, PyPI, release, Registry and engine versions
consistent with the artefacts that actually exist.

## Demo evidence

The demo must call real registered MCP tools with fabricated inputs and show both the
synthetic BAS result and Division 7A loan-review outcome. `docs/quick-proof.txt` is the accessible
source of truth; `docs/quick-proof.webp` is derived media. Regenerate and review both when
demo output changes, then run the supplementary demo and media checks in `AGENTS.md`.

## Release handoff

Do not publish from a contribution branch. In the release commit, set every README install
pin and the release link beside the first one to the new version. The first release after
0.17.0 also removes `--with` and its explanation from both READMEs' commands and from the
Cursor link. The README is also the PyPI description. The release workflow checks the
install pins before building the wheel.
After the CI gates and relevant supplementary checks pass, hand the reviewed
commit to the existing release workflow. A version tag
creates the attested GitHub release, and the same workflow's **Publish to PyPI** job then
publishes that exact distribution through the `pypi-aus-accounting-mcp` environment. Verify
the published package, then dispatch **Publish to MCP Registry** from `main` for the exact
version in `server.json`. That workflow refuses any other ref, and its unprivileged
`preflight` job runs `scripts/registry_preflight.py` first: `server.json` must name this
package at the version in `pyproject.toml`, PyPI must hold that exact version as one wheel
and one source distribution whose README carries the `mcp-name` marker, and PyPI's
provenance for both files must name `release-aus-accounting-mcp.yml` and the
`pypi-aus-accounting-mcp` environment. Only then does the `publish` job, through the
`mcp-registry` environment, publish the byte-identical `server.json` the preflight
verified. The environment's required reviewer and `main`-only deployment branch rule are
repository settings; the workflow cannot prove they are configured, so check them before
relying on the approval boundary. Run the preflight locally with
`uv run --locked python scripts/registry_preflight.py`; it makes public reads only.

The release commit also sets the version in `mcpb/manifest.json` and in
`mcpb/pyproject.toml`, both its own version and its `aus-accounting-mcp==` pin;
`tests/test_mcpb_bundle.py` refuses a mismatch. Once PyPI holds the release, push
`aus-accounting-mcp-bundle/vX.Y.Z` on the same commit as `aus-accounting-mcp/vX.Y.Z`.
The **Bundle aus-accounting-mcp** workflow refuses any other commit, packs the Claude
Desktop bundle, starts it against the PyPI release and publishes it as its own release.

After publication, the read-only `readback` job requires one exact-name active latest
Registry entry matching the package, version, repository and stdio transport, and the
published stable GitHub release. Its summary links to the exact Registry record. If a
public read fails after publication, rerun the failed job. To verify locally from the
published version's source, run `python scripts/registry_preflight.py --readback`.
