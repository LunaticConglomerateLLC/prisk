#!/usr/bin/env bash
# Runs every shell test under scripts/tests.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
status=0
for t in test-*.sh lints.sh; do
    [ -f "$t" ] || continue
    echo "== $t"
    ./"$t" || status=1
done
exit "$status"
