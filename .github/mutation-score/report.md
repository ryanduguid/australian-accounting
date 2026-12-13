# Mutation score (GST going concern)

Measured locally on 2026-12-13 UTC at [ccd5b933823093b90547cede833aac9545d00306](https://github.com/ryanduguid/australian-accounting/commit/ccd5b933823093b90547cede833aac9545d00306) · [packages/australian-tax-calculators/src/engine/gst_adjustments/going_concern.rs](https://github.com/ryanduguid/australian-accounting/blob/ccd5b933823093b90547cede833aac9545d00306/packages/australian-tax-calculators/src/engine/gst_adjustments/going_concern.rs).

**100.0%** from 8 caught, 0 missed and 0 timed out. Excluded for compilation errors in the mutated source · 0.

Selected tests passed in both the clean run and the baseline · 17.

| Mutation | Outcome |
| --- | --- |
| `src/engine/gst_adjustments/going_concern.rs:38:5: replace choice -> Result<&'a str> with Ok("")` | CaughtMutant |
| `src/engine/gst_adjustments/going_concern.rs:38:5: replace choice -> Result<&'a str> with Ok("xyzzy")` | CaughtMutant |
| `src/engine/gst_adjustments/going_concern.rs:39:24: replace match guard allowed.contains(&value) with true in choice` | CaughtMutant |
| `src/engine/gst_adjustments/going_concern.rs:39:24: replace match guard allowed.contains(&value) with false in choice` | CaughtMutant |
| `src/engine/gst_adjustments/going_concern.rs:49:5: replace excluded -> Result<()> with Ok(())` | CaughtMutant |
| `src/engine/gst_adjustments/going_concern.rs:66:5: replace conditions -> Result<Vec<Value>> with Ok(vec![])` | CaughtMutant |
| `src/engine/gst_adjustments/going_concern.rs:66:5: replace conditions -> Result<Vec<Value>> with Ok(vec![Default::default()])` | CaughtMutant |
| `src/engine/gst_adjustments/going_concern.rs:113:5: replace gst_going_concern -> Result<Value> with Ok(Default::default())` | CaughtMutant |

Rust mutation score v1 uses 100 × caught / (caught + missed + timed out), rounded down to one decimal place. No viable mutants gives N/A. Only the named production file is in scope. No extra exclusions.

## Reproduce the measurement

Use a disposable checkout of the measured commit on Linux x86-64 with Rust 1.100.1 and cargo-mutants 27.1.0. The run used default features and offline dependencies.

~~~sh
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_TERM_COLOR=never RUST_TEST_THREADS=1
cd packages/australian-tax-calculators
cargo test --locked -p australian-tax-calculators --test=gst_special_rules
cargo mutants --no-config --no-shuffle --package australian-tax-calculators --file src/engine/gst_adjustments/going_concern.rs --cargo-arg=--locked --cargo-arg=--test=gst_special_rules --jobs 1 --timeout 90
~~~

## Updates

This is the last verified result for the scope above. To refresh it, run the manual mutation workflow on the default branch, check the evidence and submit the report and badge together for review. A failed run leaves the last verified result in place.
