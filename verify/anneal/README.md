# Anneal formal verification units (`verify/anneal`)

Machine-checked Lean 4 / MIR formal verification proofs run by
[`cargo-anneal`](https://github.com/google/anneal) against unmodified Rust
source files in this repository.

## Verified units

| Unit | Target Rust function | MIR profile | Specification |
| --- | --- | --- | --- |
| `australian-tax-calculators-is-leap` | `packages/australian-tax-calculators/src/dates.rs::is_leap` | v1 | Exact proleptic Gregorian leap-year predicate `(y % 4 == 0) && ((y % 100 != 0) \|\| (y % 400 == 0))`, total and panic-free over all `y: i64` |
| `solomons-sword-days-in-month` | `packages/solomons-sword/src/date.rs::days_in_month` | v2 | Exact proleptic Gregorian calendar month lengths (`31`, `30`, `29` on leap-year February, `28` on non-leap February, `0` out of range), total and panic-free over all `(year: i64, month: u32)` with frame-preserving caller memory |

## Running locally (x86-64 Linux)

```bash
cargo install cargo-anneal --version 0.2.0-alpha.19 --locked
cargo-anneal setup

./verify/anneal/run-anneal.sh
```

`run-anneal.sh` discovers every `verify/anneal/*/request.json` automatically and
fails closed unless every Receipt Schema v3 (`schema_version == 3`) reports
`status == "selected_unit_verified"`, `taint_reasons == []`, `spec_warnings == []`,
empty `excluded_items` and `configuration.assumed_stubs`, complete kernel replay
(`audit.replay == true`, `audit.exactType == true`, `audit.sorryDeclarations == []`,
non-empty string entries in `audit.kernelsPassed`, positive integer
`audit.replayedDeclarations`) and a sandboxed `elaboration_sandbox`
(`linux_bwrap` or `linux_landlock_seccomp`).

## Scope and limits

- `cargo-anneal 0.2.0-alpha.19` is Stage 0 alpha software; receipts are
  contract-checking evidence alongside tests, differential parity checks and
  independent accounting review, not a standalone tax or soundness guarantee.
- Request-mode capture compiles only files that build with `core`/`std` alone
  (no external crates), so proofs target pure scalar calculation kernels.
