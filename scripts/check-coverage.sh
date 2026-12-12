#!/usr/bin/env bash
#
# Enforces the coverage rule on integer line counts.
#
#   scripts/check-coverage.sh <llvm-cov-summary.json> <floor-file>
#
# Rule: covered * 100 > 85 * total, and coverage strictly above the recorded
# floor. Exactly 85.00% fails; `--fail-under-lines` is not used because it
# permits equality.

set -uo pipefail

if [ "$#" -ne 2 ]; then
    echo "usage: $0 <summary.json> <floor-file>" >&2
    exit 2
fi
summary="$1"
floor_file="$2"
required_percent=85

fail() { echo "✖ coverage gate: $1" >&2; exit 1; }

[ -f "$summary" ] || fail "summary file not found: $summary"
[ -f "$floor_file" ] || fail "floor file not found: $floor_file"

floor="$(tr -d '[:space:]' < "$floor_file")"
grep -qE '^[0-9]+\.[0-9]{2}$' <<<"$floor" \
    || fail "floor must look like 85.00, found '$floor'"
floor_hundredths="$((10#${floor%.*} * 100 + 10#${floor#*.}))"
[ "$floor_hundredths" -ge $((required_percent * 100)) ] \
    || fail "floor $floor is below the required $required_percent.00"

counts="$(tr -d '\n' < "$summary" \
    | sed -n 's/.*"totals":{.*"lines":{"count":\([0-9][0-9]*\),"covered":\([0-9][0-9]*\).*/\1 \2/p')"
[ -n "$counts" ] || fail "no line totals in $summary"
total="${counts% *}"
covered="${counts#* }"

[ "$total" -gt 0 ] || fail "zero measured lines; nothing was covered by anything"
[ "$covered" -le "$total" ] || fail "covered ($covered) exceeds total ($total)"

percent="$((covered * 10000 / total))"
printf 'line coverage: %s/%s = %d.%02d%% (rule: > %d%%, floor: %s)\n' \
    "$covered" "$total" "$((percent / 100))" "$((percent % 100))" "$required_percent" "$floor"

[ "$((covered * 100))" -gt "$((required_percent * total))" ] \
    || fail "coverage must be strictly greater than $required_percent%"
[ "$((covered * 10000))" -gt "$((floor_hundredths * total))" ] \
    || fail "coverage must be strictly greater than the recorded floor $floor"
echo "✔ coverage gate passed"
