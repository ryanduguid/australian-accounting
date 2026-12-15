# Releasing

`.github/workflows/release-gst-review.yml` releases native version 1.0.0 from the
`gst-review/v1.0.0` tag. `Cargo.toml` and `VERSION` own its version. Keep the citation,
release-note heading and Cargo locks aligned. CI builds and checks Windows, macOS
and Linux archives. Follow the [crates.io release checks](../../docs/crates-io.md)
for the source package and obtain explicit authorisation before publication.

The published Python 0.1.0 remains available for the MCP façade's exact pin.
Removing its source from this checkout does not withdraw or replace that release.
Historical tags and attestations remain unchanged.

Before a future native release, recheck the current GST Act and ATO BAS sources
recorded in `src/constants.json`, then run the checks documented in the README,
both fabricated examples and the root boundary and umbrella parity checks.
A port parity result does not establish that the law or guidance remains current.
