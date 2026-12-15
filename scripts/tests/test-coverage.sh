#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

summary() { # count covered
    printf '{"data":[{"files":[],"totals":{"branches":{"count":0,"covered":0,"percent":0},"functions":{"count":1,"covered":1,"percent":100},"lines":{"count":%s,"covered":%s,"percent":0}}}],"type":"llvm.coverage.json.export","version":"2.0.1"}' "$1" "$2" > "$tmp/summary.json"
}

# check <expect: pass|fail> <name> <floor>
check() {
    local expect="$1" name="$2" floor="$3" status=0
    printf '%s\n' "$floor" > "$tmp/floor.txt"
    scripts/check-coverage.sh "$tmp/summary.json" "$tmp/floor.txt" >/dev/null 2>&1 || status=$?
    if [ "$expect" = pass ] && [ "$status" -eq 0 ]; then ok
    elif [ "$expect" = fail ] && [ "$status" -ne 0 ]; then ok
    else bad "$name (expected $expect, exit $status)"; fi
}

summary 10000 8499; check fail "84.99% fails" 85.00
summary 10000 8500; check fail "exactly 85.00% fails" 85.00
summary 10000 8501; check pass "85.01% passes" 85.00
summary 100 100;    check pass "100% passes" 85.00
summary 10000 9000; check fail "90.00% fails when the floor is 90.00" 90.00
summary 10000 9001; check pass "90.01% passes when the floor is 90.00" 90.00
summary 10000 9001; check fail "a malformed floor fails" "ninety"
summary 0 0;        check fail "zero lines fails (nothing measured)" 85.00
summary 7 9;        check fail "covered greater than count is malformed" 85.00

printf '{"data":[]}' > "$tmp/summary.json"; check fail "missing totals fails" 85.00
printf 'not json' > "$tmp/summary.json";    check fail "garbage fails" 85.00
rm "$tmp/summary.json";                      check fail "missing summary fails" 85.00

status=0
scripts/check-coverage.sh "$tmp/none.json" "$tmp/missing-floor.txt" >/dev/null 2>&1 || status=$?
if [ "$status" -ne 0 ]; then ok; else bad "missing floor file passes"; fi

# No in-source exclusion escape hatches anywhere in the workspace.
if grep -rnE 'coverage\(off\)|coverage:ignore|LCOV_EXCL|no_coverage' crates --include='*.rs' >/dev/null; then
    bad "in-source coverage exclusion found"
else
    ok
fi

finish
