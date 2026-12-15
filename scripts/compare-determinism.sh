#!/usr/bin/env bash
#
# Fails unless every directory contains a byte-identical facts.json and, when
# the first directory has one, a byte-identical corpus.ndjson.
#
#   scripts/compare-determinism.sh <dir> <dir> [<dir>...]

set -uo pipefail
[ "$#" -ge 2 ] || { echo "usage: $0 <dir> <dir> [<dir>...]" >&2; exit 2; }
first="$1"
status=0
[ -s "$first/facts.json" ] || { echo "✖ $first/facts.json is missing or empty" >&2; exit 1; }
for d in "${@:2}"; do
    if [ ! -s "$d/facts.json" ]; then
        echo "✖ $d/facts.json is missing or empty" >&2
        status=1
    elif ! cmp -s "$first/facts.json" "$d/facts.json"; then
        echo "✖ $d/facts.json differs from $first/facts.json" >&2
        diff <(head -c 4000 "$first/facts.json") <(head -c 4000 "$d/facts.json") | head -20 >&2
        status=1
    fi
done
if [ -e "$first/corpus.ndjson" ]; then
    for d in "${@:2}"; do
        if [ ! -s "$d/corpus.ndjson" ]; then
            echo "✖ $d/corpus.ndjson is missing or empty" >&2
            status=1
        elif ! cmp -s "$first/corpus.ndjson" "$d/corpus.ndjson"; then
            echo "✖ $d/corpus.ndjson differs from $first/corpus.ndjson" >&2
            status=1
        fi
    done
fi
[ "$status" -eq 0 ] && echo "✔ $# outputs are byte-identical"
exit "$status"
