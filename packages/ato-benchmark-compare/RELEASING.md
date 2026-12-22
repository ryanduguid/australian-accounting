# Releasing

`.github/workflows/release-ato-benchmark-compare.yml` releases the Rust 1.0.2
binary on GitHub Releases. Use the
[crates.io release checks](../../docs/crates-io.md) for its source package.
Before a native release, run
`cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and
`cargo test --locked` from this directory. The rest of this file describes the
Python releases through v0.2.2 and how to verify them.

## Python releases

The monorepo's [GitHub Releases](https://github.com/ryanduguid/australian-accounting/releases) page is the canonical release history from v0.1.6 onward. Releases through v0.1.5 were published from the standalone `ato-benchmark-compare` repository, which was retired in September 2026; v0.1.1 and v0.1.3 to v0.1.5 remain on [PyPI](https://pypi.org/project/ato-benchmark-compare/#history). A separate changelog is intentionally not maintained.

Releases are built by GitHub Actions from an annotated tag on the exact `main` commit. Do not build or upload wheel and source-distribution assets by hand.

Before tagging:

1. Merge the release pull request and require every `main` check to pass.
2. Enable release immutability in the repository settings.
3. From an operator session authenticated with repository Administration read access, run:

    ```bash
    gh api -H "X-GitHub-Api-Version: 2026-03-10" repos/ryanduguid/australian-accounting/immutable-releases --jq .enabled
    ```

    Do not push the tag unless the output is exactly `true`. The Actions `GITHUB_TOKEN` cannot be granted repository Administration read access, so the tag workflow cannot perform this preflight itself.
4. Bump `[project].version` in `pyproject.toml`, the version source of truth. Keep `__version__` in `atobenchmark/__init__.py` aligned with it; the version test checks both copies. Update the release-note heading and lockfiles in the same commit. The release gate reads `pyproject.toml` and rejects a tag that disagrees.
5. From the repository root, run `just release ato-benchmark-compare`. It creates the namespaced annotated tag on current remote `main` (signed when `tag.gpgSign` is configured), pushes only that tag and waits for its release run; see Releases in `CONTRIBUTING.md`.

The workflow runs the locked tests, builds the wheel and source distribution once, generates an SPDX 2.3 SBOM for the wheel and `SHA256SUMS`, records GitHub provenance and an SBOM attestation, then publishes the completed draft. An existing release is never overwritten.

Verify the downloaded release with the checks below. `signer` is the release-policy commit the release workflow pinned when `tag` was cut: `a601f1d8b143f92b0517f709216993660d21f480` up to and including `v0.2.2`, and `0f7ca4ce0ba2e7ea52fc611149a42cd5d0a26f6c` for later releases.

```bash
tag=ato-benchmark-compare/v0.2.2
signer=a601f1d8b143f92b0517f709216993660d21f480
repo=ryanduguid/australian-accounting
version="${tag#ato-benchmark-compare/v}"
wheel="ato_benchmark_compare-${version}-py3-none-any.whl"
release_commit="$(git ls-remote "https://github.com/$repo.git" "refs/tags/$tag^{}" | cut -f1)"
test -n "$release_commit"
release_dir="release-${tag//\//-}"
gh release download "$tag" -R "$repo" --dir "$release_dir"
cd "$release_dir"
sha256sum --check SHA256SUMS
gh attestation verify "$wheel" -R "$repo" \
  --source-digest "$release_commit" \
  --source-ref "refs/tags/$tag" \
  --signer-workflow ryanduguid/release-policy/.github/workflows/release-python.yml \
  --signer-digest "$signer"
gh attestation verify "$wheel" -R "$repo" \
  --predicate-type https://spdx.dev/Document/v2.3 \
  --source-digest "$release_commit" \
  --source-ref "refs/tags/$tag" \
  --signer-workflow ryanduguid/release-policy/.github/workflows/release-python.yml \
  --signer-digest "$signer"
gh release view "$tag" -R "$repo" --json isImmutable
gh release verify "$tag" -R "$repo"
gh release verify-asset "$tag" "$wheel" -R "$repo"
```

Earlier monorepo releases carry the digest pinned when they were cut. Set `signer` to:

- `3ff09b654a17b9a3b55548e25e6108ee582b00c4` for v0.1.6
- `c24612618f177f6dccb7ed9ee2a8648959b87e2e` for v0.1.7
- `2adf9e19b7c73970a1dd6703afb3f9c27b7972d7` for v0.1.8 and v0.1.9
- `87767ec809dc7f77bcd45808219adaf67841ae7b` for v0.1.10
- `ec6b0ee76446f11aefb7fa0c203f2e01b4c9a711` for v0.1.11 and v0.1.12

If any gate fails, inspect it before touching the tag or draft. Never move a published tag.
