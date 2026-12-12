#!/usr/bin/env bash
#
# Measures production-code line coverage, including code run by the built
# binary under functional tests, then applies the coverage rule.

set -euo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

exclude="$(grep -v '^[[:space:]]*\(#\|$\)' coverage-exclude.txt | paste -sd'|' -)"
mkdir -p coverage

cargo llvm-cov nextest --workspace --all-features --locked \
    --json --summary-only --output-path coverage/summary.json \
    --ignore-filename-regex "$exclude"

scripts/check-coverage.sh coverage/summary.json coverage-floor.txt
