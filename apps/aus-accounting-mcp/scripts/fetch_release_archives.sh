#!/usr/bin/env bash
# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

# usage: fetch_release_archives.sh DIRECTORY
# Put the 6 release archives of this commit's VERSION and their SHA256SUMS in a new
# DIRECTORY. They come from the published release, with every attestation verified.
# With DRY_RUN_ID set they come from that dry run of the release workflow instead,
# which attests nothing: this requires that it ran on this commit.
set -euo pipefail

directory="$1"
cd "$GITHUB_WORKSPACE"
workflow=.github/workflows/release-aus-accounting-mcp.yml
version="$(cat apps/aus-accounting-mcp/VERSION)"
policy="$(sed -n 's/.*release-binary\.yml@\([0-9a-f]\{40\}\)$/\1/p' "$workflow")"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && "$policy" =~ ^[0-9a-f]{40}$ ]]
archives=("aus-accounting-mcp-$version-"{x86_64,aarch64}-{unknown-linux-musl.tar.gz,apple-darwin.tar.gz,pc-windows-msvc.zip})
mkdir "$directory"
cd "$directory"

if [[ -n "${DRY_RUN_ID:-}" ]]; then
    [[ "$DRY_RUN_ID" =~ ^[1-9][0-9]*$ ]]
    gh api "repos/$GITHUB_REPOSITORY/actions/runs/$DRY_RUN_ID" \
        | jq -e --arg sha "$GITHUB_SHA" --arg path "$workflow" \
            '.head_sha == $sha and .path == $path and .event == "workflow_dispatch"' >/dev/null \
        || { echo "run $DRY_RUN_ID is not a dry run of $workflow on $GITHUB_SHA" >&2; exit 1; }
    admitted="$(mktemp -d)"
    gh run download "$DRY_RUN_ID" --repo "$GITHUB_REPOSITORY" \
        --pattern "admitted-$DRY_RUN_ID-*" --dir "$admitted"
    for archive in "${archives[@]}"; do
        # A rerun leaves an artefact for each attempt, so refuse a second copy.
        find "$admitted" -name "$archive" -exec mv --no-clobber {} . \;
        [[ -f "$archive" && -z "$(find "$admitted" -name "$archive")" ]] \
            || { echo "run $DRY_RUN_ID does not hold exactly 1 $archive" >&2; exit 1; }
    done
    sha256sum "${archives[@]}" > SHA256SUMS
    exit
fi

tag="aus-accounting-mcp/v$version"
pins=(--repo "$GITHUB_REPOSITORY" --source-ref "refs/tags/$tag" --source-digest "$GITHUB_SHA"
      --signer-workflow ryanduguid/release-policy/.github/workflows/release-binary.yml
      --signer-digest "$policy")
gh release download "$tag" --repo "$GITHUB_REPOSITORY" \
    --pattern SHA256SUMS "${archives[@]/#/--pattern=}"
for file in SHA256SUMS "${archives[@]}"; do
    gh attestation verify "$file" "${pins[@]}"
done
sha256sum --check --ignore-missing --strict SHA256SUMS
