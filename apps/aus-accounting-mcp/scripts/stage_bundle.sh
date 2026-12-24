#!/usr/bin/env bash
# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

# usage: stage_bundle.sh ARCHIVES DIRECTORY
# Lay out the MCP Bundle in a new DIRECTORY from the release archives in ARCHIVES:
# the x86-64 Windows and Linux executables, 1 universal macOS executable, the
# licence files and the manifest. The pack and verify jobs each run it.
set -euo pipefail

archives="$1"
directory="$2"
app="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
name=aus-accounting-mcp
stem="$archives/$name-$(cat "$app/VERSION")"
work="$(mktemp -d)"
mkdir -p "$directory"/server/{win32,darwin,linux} "$work"/{x86_64,aarch64}

for arch in x86_64 aarch64; do
    tar --extract --gzip --file "$stem-$arch-apple-darwin.tar.gz" --directory "$work/$arch" "$name"
done
llvm-lipo -create "$work/x86_64/$name" "$work/aarch64/$name" \
    -output "$directory/server/darwin/$name"
tar --extract --gzip --file "$stem-x86_64-unknown-linux-musl.tar.gz" \
    --directory "$directory/server/linux" "$name"
tar --extract --gzip --file "$stem-x86_64-unknown-linux-musl.tar.gz" \
    --directory "$directory" LICENSE NOTICE
unzip -q "$stem-x86_64-pc-windows-msvc.zip" "$name.exe" -d "$directory/server/win32"
# The packer records these modes, and Claude Desktop starts the executable as it unpacks it.
chmod 755 "$directory/server/darwin/$name" "$directory/server/linux/$name"
cp "$app/mcpb/manifest.json" "$directory/"
