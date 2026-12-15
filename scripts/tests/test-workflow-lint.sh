#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

fixtures=scripts/tests/fixtures/workflows

run() { scripts/check-workflows.sh "$fixtures/$1" >/dev/null 2>&1; }

if run good; then ok; else bad "the good workflow was rejected"; fi
for bad_case in unpinned target-trigger broad-permissions unquoted-shell injection fetched-tool privileged-pr; do
    if run "$bad_case"; then bad "$bad_case was accepted"; else ok; fi
done

finish
