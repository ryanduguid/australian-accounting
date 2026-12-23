#!/usr/bin/env bash
# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

# Audits a lock with the OSV-Scanner release and options that a Python release
# uses, read from release-policy at the commit release-lodgment-calendar.yml
# pins, so CI refuses an advisory before a release does.
#
# usage: bash .github/ci/audit_locks.sh <component directory | Cargo.lock>
#
# A Python component's directory audits the uv.lock its release audits, its own
# uv.lock and release-policy's checker requirements. release-policy's command
# reads no Cargo.lock, so this script runs the scanner on one itself. A crate
# that is only unmaintained passes here: cargo audit fails the weekly run for it.
#
# The installer is for Linux on x86-64. Elsewhere, install the release it names
# and give its path in OSV_SCANNER_BIN.
set -euo pipefail

[ "$#" -eq 1 ] || { echo "usage: $0 <component directory | Cargo.lock>" >&2; exit 2; }
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
policy=$work/policy

fetch_policy() {
  local caller=$root/.github/workflows/release-lodgment-calendar.yml pin
  [ ! -d "$policy" ] || return 0
  pin=$(sed -nE 's|^    uses: ryanduguid/release-policy/\.github/workflows/release-python\.yml@([0-9a-f]{40})$|\1|p' "$caller")
  [[ "$pin" =~ ^[0-9a-f]{40}$ ]] || { echo "$caller does not pin release-python.yml once" >&2; return 1; }
  git init -q "$policy"
  git -C "$policy" fetch -q --depth 1 https://github.com/ryanduguid/release-policy "$pin"
  git -C "$policy" checkout -q "$pin"
}

audit_python() {
  local component rp lock
  fetch_policy
  component=$(git -C "$1" rev-parse --show-prefix)
  unset RELEASE_POLICY_BIN
  # shellcheck source=/dev/null
  . "$policy/scripts/gates.sh"
  rp=$(release_policy_bin)
  lock=$("$rp" audit-python-deps --resolve-uv-lock "$root" "${component%/}")
  "$rp" audit-python-deps "$lock" "$1/uv.lock" "$policy/requirements-python-check.txt"
}

# The options are those release-policy's audit-python-deps gives the scanner.
scan_cargo() {
  local status attempt
  : > "$work/empty.toml"
  for attempt in 1 2 3; do
    status=0
    "$OSV_SCANNER_BIN" scan source --no-resolve --no-call-analysis=all --all-vulns \
      --config "$work/empty.toml" --format json -L "Cargo.lock:$1" > "$work/found.json" || status=$?
    # 0 is clean, 1 found an advisory and 128 found no package; the rest may pass.
    case "$status" in 0 | 1 | 128) break ;; esac
    [ "$attempt" -eq 3 ] || sleep 2
  done
  return "$status"
}

audit_cargo() {
  local status=0
  scan_cargo "$1" || status=$?
  [ "$status" -ne 0 ] || return 0
  [ "$status" -eq 1 ] || { echo "OSV-Scanner exited $status on $1" >&2; return 1; }
  jq -r '.results[].packages[] | .package as $p | .vulnerabilities[]
    | "\($p.name) \($p.version): \(.id) \(.summary)"' "$work/found.json"
  jq -e '[.results[].packages[].vulnerabilities[]] | length > 0 and all(
    .affected | length > 0 and all(.database_specific.informational == "unmaintained"))' \
    "$work/found.json" > /dev/null || { echo "OSV-Scanner refused $1" >&2; return 1; }
}

if [ -z "${OSV_SCANNER_BIN:-}" ]; then
  fetch_policy
  bash "$policy/scripts/install_osv_scanner.sh" "$work/bin"
  export OSV_SCANNER_BIN=$work/bin/osv-scanner
fi
case "$1" in
  Cargo.lock | */Cargo.lock) audit_cargo "$1" ;;
  *) audit_python "$1" ;;
esac
