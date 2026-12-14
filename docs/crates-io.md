# Crates.io release checks

The Rust source packages install the same commands built by this repository.

| Cargo package | Executable |
| --- | --- |
| `ato-benchmark-compare` | `ato-benchmark-compare` |
| `div7a-loan-review` | `div7a-loan-review` |
| `gst-review` | `gst-review` |
| `lodgment-calendar` | `lodgment-calendar` |
| `payday-super-checker` | `payday-super-check` |
| `the-wip-tally` | `wip-tally` |

See the [calendar release requirements](../packages/lodgment-calendar/RELEASING.md)
before creating a native `lodgment-calendar` release tag.

1. On the approved release commit, run the component's documented checks and
   confirm its `<package>/vX.Y.Z` tag points to that commit.
2. From the component directory, run `cargo package --locked --list` to inspect
   the file set. Include the component's licence, attribution notices and
   required runtime data. Run `cargo package --locked` to compile the archive.
3. Install from the unpacked archive with `cargo install --locked --path .` and
   run the component's fabricated example with the installed executable.
4. Obtain the owner's approval for the name, version and release commit before
   the first upload. Check the registry entry and install the exact version with
   `cargo install --locked <package> --version <X.Y.Z>` after publication.
