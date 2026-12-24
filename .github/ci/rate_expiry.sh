#!/usr/bin/env bash
# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

# rate-expiry.yml's check, run from the repository root: the calculators' end-date
# test, then ci-tools rate-expiry. RATE_EXPIRY_DAY (YYYY-MM-DD) replaces today.
# Prints both reports and writes 2 step outputs: 'ending', a line for each item
# that ends, worded the same every week, and 'complete', true only where both
# checks reached their end. It is a file, not a step, because ci-tools
# orphan-tests holds every step that runs Cargo tests to its own short forms.
set -euo pipefail

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export RATE_EXPIRY_DAY="${RATE_EXPIRY_DAY:-$(TZ=Australia/Sydney date +%F)}"
complete=true

status=0
(cd packages/australian-tax-calculators &&
  cargo test --locked --lib every_worksheet_answers_in_28_days -- --nocapture) \
  > "$work/worksheets.txt" 2>&1 || status=$?
cat "$work/worksheets.txt"
sed -n 's/^ending: /- /p' "$work/worksheets.txt" | cut -c1-300 > "$work/ending.txt"
grep -Eq '^checked [1-9][0-9]* worksheets$' "$work/worksheets.txt" || complete=false
# The test fails when it names a worksheet, and for no other reason.
[ "$status" -eq 0 ] || [ -s "$work/ending.txt" ] || complete=false

status=0
(cd tools/ci-tools &&
  cargo run --locked --quiet -- rate-expiry --today "$RATE_EXPIRY_DAY") \
  > "$work/tables.txt" 2> "$work/errors.txt" || status=$?
cat "$work/tables.txt" "$work/errors.txt"
# Drop the file and the days left, which change every week.
sed -nE 's/^::error file=[^:]*::(.*), -?[0-9]+ day\(s\) after [0-9-]+\. (.*)$/- \1. \2/p' \
  "$work/tables.txt" > "$work/tables-ending.txt"
cat "$work/tables-ending.txt" >> "$work/ending.txt"
# Exit 1 is a table that ends or one that cannot be read; the second says why
# on standard error and stops there.
if grep -q '^ci-tools: ' "$work/errors.txt"; then complete=false; fi
[ "$status" -eq 0 ] || [ -s "$work/tables-ending.txt" ] || complete=false

{
  echo "complete=$complete"
  echo 'ending<<END_OF_ENDING'
  cat "$work/ending.txt"
  echo END_OF_ENDING
} >> "$GITHUB_OUTPUT"
