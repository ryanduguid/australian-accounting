# PAYG withholding for Node.js

The `payg-withholding` worksheet of [australian-tax-calculators](../../packages/australian-tax-calculators/README.md),
compiled from its Rust engine to WebAssembly: Schedule 1 withholding for payments
from 1 July 2024 to 30 June 2026 and from 1 July 2026, on scales 1 to 6, with the
Medicare levy adjustment, tax offsets and the extra amount for 53 or 27 pays. It
gives the same JSON as the native command, byte for byte. JavaScript only loads
the WebAssembly and passes input and output through.

## Install and run

Install from npm or run directly with `npx`:

```sh
npm install payg-withholding
npx payg-withholding --earnings 1500 --pay-period weekly --scale 2 --year 2026-27 --scope-confirmed
```

To build from a clone instead, use Rust 1.99 or later, the
`wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.130 (the version
`Cargo.toml` pins):

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cd tools/payg-withholding-npm
npm run build
node bin.mjs --earnings 1500 --pay-period weekly --scale 2 --year 2026-27 --scope-confirmed
```

Each flag sets the input field of its name, as the [`payg-withholding`
command](../../packages/australian-tax-calculators/README.md#payg-withholding) takes it. No field has a default: leave
one out and the worksheet refuses, as it does on the command line.
`--scope-confirmed` states that you have established the worksheet's scope
conditions. With no flags, `bin.mjs` reads the full JSON input from standard
input, optional fields included, exactly as `australian-tax-calculators
payg-withholding` does:

```sh
echo '{"earnings":"1500","pay_period":"weekly","scale":2,"year":"2026-27","scope_confirmed":true,"tax_offsets":"1200"}' | node bin.mjs
```

A refusal prints `error: <message>` on stderr and exits 2; `--refusal-json` also
prints `{"ok": false, "code": "<code>", "message": "<message>"}` on stdout.

## MCP server

Run as a stdio MCP server exposing the `payg_withholding` tool:

```sh
npx -y payg-withholding mcp
```

Or add the stdio command to an MCP client configuration:

```json
{
  "mcpServers": {
    "payg-withholding": {
      "command": "npx",
      "args": ["-y", "payg-withholding", "mcp"]
    }
  }
}
```

The `payg_withholding` tool validates inputs identically to the CLI and returns
`isError: true` with the structured refusal in `structuredContent` when scope
confirmation is missing or any input is refused. To test a local tarball, pass
`--package ./payg-withholding-<version>.tgz` to `npx`.

From code:

```js
import { paygWithholding } from 'payg-withholding'; // or require('payg-withholding')

const result = JSON.parse(paygWithholding(JSON.stringify({
  earnings: '1500', pay_period: 'weekly', scale: 2, year: '2026-27', scope_confirmed: true,
})));
result.amounts.withholding; // '299.00'
```

`paygWithholding` takes the JSON input as a string and returns the result, or the
refusal object, as a JSON string; it never throws for a refused input.
TypeScript types come with the build.

## Checks

`.github/workflows/calculators-npm.yml` runs every row of the ATO's published
PAYG withholding sample files for both schedules (2,160 cases across 2024-25,
2025-26 and 2026-27, scales 1, 2, 3, 5 and 6) through the WebAssembly build and
requires the ATO's figure and the native command's exact output for each. It
also compares `bin.mjs` with the native command on a fixture set of inputs,
refusals and flags, runs `npx` from the packed tarball, and holds the Rust
crate at 100% line coverage.

## Licence

AGPL-3.0-or-later with additional attribution terms under section 7(b); see
[LICENSE](LICENSE) and [NOTICE](NOTICE).
