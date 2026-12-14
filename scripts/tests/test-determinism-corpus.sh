#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# Deterministic stand-in: output depends only on the requested revisions.
cat > "$tmp/stable" <<'FAKE'
#!/bin/sh
base=""; head=""
while [ $# -gt 0 ]; do
    case "$1" in
        --base) base="$2"; shift ;;
        --head) head="$2"; shift ;;
    esac
    shift
done
printf '{"base":"%s","head":"%s","files":%s}\n' "$base" "$head" "$(git diff --name-only "$base" "$head" | wc -l | tr -d ' ')"
FAKE
# Injected nondeterminism: output differs between runs.
cat > "$tmp/flaky" <<'FAKE'
#!/bin/sh
echo "{\"nonce\":\"$$-$(date +%s%N 2>/dev/null)-$RANDOM\"}"
FAKE
cat > "$tmp/broken" <<'FAKE'
#!/bin/sh
exit 9
FAKE
chmod +x "$tmp/stable" "$tmp/flaky" "$tmp/broken"

if python3 scripts/determinism-corpus.py --bin "$tmp/stable" --out "$tmp/a" >/dev/null 2>&1; then ok; else bad "a deterministic binary fails"; fi
python3 scripts/determinism-corpus.py --bin "$tmp/stable" --out "$tmp/b" >/dev/null 2>&1
if [ -s "$tmp/a/corpus.ndjson" ] && cmp -s "$tmp/a/corpus.ndjson" "$tmp/b/corpus.ndjson"; then ok; else bad "the corpus is not reproducible across invocations"; fi
count="$(wc -l < "$tmp/a/corpus.ndjson" 2>/dev/null | tr -d ' ')"
if [ "${count:-0}" -ge 100 ]; then ok; else bad "corpus has ${count:-0} changesets, need at least 100"; fi
# A Windows console encodes stdout as a legacy code page that cannot print the status marks.
if PYTHONIOENCODING=cp1252 python3 scripts/determinism-corpus.py --bin "$tmp/stable" --out "$tmp/e" >/dev/null 2>&1; then ok; else bad "the status mark cannot be printed under a legacy code page"; fi
if python3 scripts/determinism-corpus.py --bin "$tmp/flaky" --out "$tmp/c" >/dev/null 2>&1; then bad "injected nondeterminism passes"; else ok; fi
if python3 scripts/determinism-corpus.py --bin "$tmp/broken" --out "$tmp/d" >/dev/null 2>&1; then bad "a failing binary passes"; else ok; fi

# compare-determinism also compares the corpus when it is present.
for d in x y; do mkdir "$tmp/$d"; printf '{}' > "$tmp/$d/facts.json"; printf 'one\n' > "$tmp/$d/corpus.ndjson"; done
if scripts/compare-determinism.sh "$tmp/x" "$tmp/y" >/dev/null 2>&1; then ok; else bad "identical corpora fail"; fi
printf 'two\n' > "$tmp/y/corpus.ndjson"
if scripts/compare-determinism.sh "$tmp/x" "$tmp/y" >/dev/null 2>&1; then bad "differing corpora pass"; else ok; fi
rm "$tmp/y/corpus.ndjson"
if scripts/compare-determinism.sh "$tmp/x" "$tmp/y" >/dev/null 2>&1; then bad "a missing corpus passes"; else ok; fi

finish
