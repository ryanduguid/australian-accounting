# Contributing

Keep statutory methods in this component. Use independently constructed synthetic
tests and official sources. Preserve scope refusals and source metadata.

Run from this directory:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

Before you tag a release, also run
`RELEASE_SOURCE_COMMIT=check cargo test --locked --lib`. It tests the dated
worksheets and the ACNC register copy on the current date, as the release build
does after the tag exists. If it fails, add the new rates or refresh the copy
first.

`tests/data/python-api.json` is the frozen Python 0.2.0 corpus. Do not edit it
to make a change pass: a deliberate change of result is a documented divergence
in `CHANGELOG.md`, with the corpus entries it changes.

`tests/golden_figures.rs` pins a SHA-256 digest of every file in `tests/data/`.
A change to an expected figure kept there also updates that file's digest in
`tests/snapshots/golden_figures__fixture_digests.snap` (`cargo insta review`),
so the change names each fixture it alters. Figures written inline in the test
targets are not covered.
