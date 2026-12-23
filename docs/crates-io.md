# Crates.io release checks

The Rust source packages install the same commands built by this repository.

| Cargo package | Executable |
| --- | --- |
| `ato-benchmark-compare` | `ato-benchmark-compare` |
| `div7a-loan-review` | `div7a-loan-review` |
| `gst-review` | `gst-review` |
| `lodgment-calendar` | `lodgment-calendar` |
| `payday-super-checker` | `payday-super-check` |
| `solomons-sword` | `solomons-sword` |
| `the-exchequer-tally` | `the-exchequer-tally` |
| `the-wip-tally` | `wip-tally` |

The signed tag for each of these packages also triggers its GitHub binary
release (`.github/workflows/release-<package>.yml`). Obtain approval for both
steps. Check the binary release before the separate Cargo upload. Use a new
version for any changed source.

The one tag that each workflow's `wheels` job names also publishes the project's
final PyPI release, with no approval step after the tag. That page sends readers to
crates.io, so upload the same version there as well. If a final release
stops after its tag is pushed, prepare the next patch version and change that job's
`if` with it. Push each tag in its own command, check that its run has started, and
merge nothing to main until the last run is past its first job.

See the [calendar release requirements](../packages/lodgment-calendar/RELEASING.md)
before creating a native `lodgment-calendar` release tag.

1. On the approved release commit, run the component's documented checks and
   confirm its `<package>/vX.Y.Z` tag points to that commit.
2. From the component directory, run `cargo package --locked --list` to inspect
   the file set. Include the component's licence, attribution notices and
   required runtime data. Run `cargo package --locked` to compile the archive.
3. Unpack the exact archive outside the checkout. Run `cargo test --locked`
   there as well as in the checkout. Tests that need repository fixtures
   stay in the checkout. Install from the unpacked archive with `cargo install --locked --path .` and
   run the component's fabricated example with the installed executable.
4. Obtain the owner's approval for the package name, version, release commit
   and verified archive SHA-256 before the first upload. Run
   `cargo publish --locked --dry-run` from the signed commit. Require the
   resulting archive's SHA-256 to match the approved digest before publishing.
5. After publication, check the registry checksum and install the exact version
   with `cargo install --locked <package> --version <X.Y.Z>`.
