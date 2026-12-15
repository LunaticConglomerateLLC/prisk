#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

compare() { scripts/compare-determinism.sh "$@" >/dev/null 2>&1; }

for d in a b c; do mkdir "$tmp/$d"; done
printf '{"x":1}' > "$tmp/a/facts.json"; cp "$tmp/a/facts.json" "$tmp/b/facts.json"
printf '{"x":2}' > "$tmp/c/facts.json"

if compare "$tmp/a" "$tmp/b"; then ok; else bad "identical outputs fail"; fi
if compare "$tmp/a" "$tmp/b" "$tmp/c"; then bad "a differing output passes"; else ok; fi
if compare "$tmp/a"; then bad "a single directory passes"; else ok; fi
mkdir "$tmp/empty"
if compare "$tmp/a" "$tmp/empty"; then bad "a missing output passes"; else ok; fi
: > "$tmp/b/facts.json"
if compare "$tmp/a" "$tmp/b"; then bad "an empty output passes"; else ok; fi

# The fixture repository is reproducible: a fake binary that reports the
# commit ids lets the test see that two builds produce the same history.
cat > "$tmp/fake" <<'FAKE'
#!/bin/sh
printf '%s %s\n' "$(git rev-parse main)" "$(git rev-parse feature)"
FAKE
chmod +x "$tmp/fake"
scripts/determinism-fixture.sh "$tmp/fake" "$tmp/f1" >/dev/null 2>&1
scripts/determinism-fixture.sh "$tmp/fake" "$tmp/f2" >/dev/null 2>&1
if [ -s "$tmp/f1/facts.json" ] && cmp -s "$tmp/f1/facts.json" "$tmp/f2/facts.json"; then ok; else bad "fixture history is not reproducible"; fi
if [ -s "$tmp/f1/facts.sha256" ]; then ok; else bad "fixture wrote no checksum"; fi

finish
