# v0.1.1

First public npm release of `payg-withholding` (`tools/payg-withholding-npm`) published via OIDC Trusted Publishing with provenance: the `australian-tax-calculators` PAYG withholding Schedule 1 Rust engine compiled to WebAssembly for Node.js, covering payments from 1 July 2024 to 30 June 2026 (`2024-25` and `2025-26`) and from 1 July 2026 (`2026-27`) across scales 1 to 6, with Medicare levy adjustment, tax offsets and extra pay withholding.

Ships a CLI (`payg-withholding`), Node.js ESM/CJS library with TypeScript declarations (`paygWithholding`, `mcpHandle`) and a stdio MCP server (`payg-withholding mcp`) verified byte-for-byte against the native command across all 2,160 ATO published sample cases.

Licensed under `AGPL-3.0-or-later` with section 7(b) attribution terms (see NOTICE).
