#!/usr/bin/env bash
# Run from the selected component of a clean checkout. No publication rights.
set -euo pipefail
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_TERM_COLOR=never RUST_TEST_THREADS=1
export PACKAGE='australian-tax-calculators' SOURCE='src/engine/gst_adjustments/going_concern.rs'
export SCOPE='GST going concern'
export WITNESS='each_going_concern_condition_can_fail'
tool=$(cd "$(dirname "$0")" && pwd)
out=$1
[[ $out == /* && ! -e $out ]]
if [[ ${GITHUB_ACTIONS:-} == true ]]; then
  [[ $GITHUB_SHA == "$(git rev-parse HEAD)" && $GITHUB_REPOSITORY == 'ryanduguid/australian-accounting' ]]
  git diff --quiet HEAD -- :/
  revision="[$GITHUB_SHA](https://github.com/ryanduguid/australian-accounting/commit/$GITHUB_SHA)"
else
  revision="Local source SHA-256 $(sha256sum "$SOURCE" | cut -d ' ' -f 1)"
fi
mkdir -m 700 "$out"
[[ $(cargo mutants --version) == "cargo-mutants 27.1.0" ]]
[[ $(rustc --version) == "rustc 1.100.1 "* ]]
start=$SECONDS
export MEASURED
MEASURED=$(date -u +%F)
test_args=(--locked -p "$PACKAGE" --test=gst_special_rules)
scope=(--no-config --no-shuffle --package "$PACKAGE" --file "$SOURCE")
args=("--cargo-arg=--locked" "--cargo-arg=--test=gst_special_rules")
cargo test "${test_args[@]}" 2>&1 | tee "$out/clean.log"
cargo mutants "${scope[@]}" --list --json > "$out/plan.json"
code=0
timeout -k 30s 25m cargo mutants "${scope[@]}" "${args[@]}" --jobs 1 \
  --timeout 90 --output "$out" || code=$?
case $code in 0|2|3) ;; *) echo "No score, cargo-mutants exited $code" >&2; exit "$code" ;; esac
elapsed=$((SECONDS - start))
cd "$out"
MUTANT_EXIT=$code cargo run --quiet --locked --manifest-path "$tool/Cargo.toml" > counts.md
{
  echo "# Mutation score ($SCOPE)"
  echo
  echo "$revision · $MEASURED UTC · $elapsed seconds"
  echo
  cat counts.md
  echo
  echo "Source · packages/australian-tax-calculators/$SOURCE"
  echo
  echo "Linux $(uname -m) · $(rustc --version) · cargo-mutants 27.1.0 · default features"
  echo
  echo '~~~sh'
  echo "cd packages/australian-tax-calculators"
  echo "cargo test ${test_args[*]}"
  echo "cargo mutants ${scope[*]} ${args[*]} --jobs 1 --timeout 90"
  echo '~~~'
  echo
  if [[ ${GITHUB_ACTIONS:-} == true ]]; then
    echo "[Run $GITHUB_RUN_ID, attempt $GITHUB_RUN_ATTEMPT]($GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT)"
  else
    echo "Local run, no hosted workflow. Review the scenario logs before using this result."
  fi
} > report.md
mkdir public-summary
mv badge.json report.md public-summary/
cat public-summary/report.md
