#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# A stand-in binary that is fast and small passes the gate.
cat > "$tmp/fast" <<'FAKE'
#!/bin/sh
echo '{}'
FAKE
# A stand-in that is too slow fails the time gate.
cat > "$tmp/slow" <<'FAKE'
#!/bin/sh
sleep 0.4
echo '{}'
FAKE
# A stand-in that fails (non-zero exit) fails the gate even if quick.
cat > "$tmp/broken" <<'FAKE'
#!/bin/sh
exit 7
FAKE
chmod +x "$tmp/fast" "$tmp/slow" "$tmp/broken"

bench() { python3 scripts/bench-perf.py --files 5 --lines 100 --runs 3 "$@" >/dev/null 2>&1; }

if bench --bin "$tmp/fast" --max-p95 5 --max-rss-mib 512; then ok; else bad "a fast binary fails the gate"; fi
if bench --bin "$tmp/slow" --max-p95 0.1 --max-rss-mib 512; then bad "a slow binary passes"; else ok; fi
if bench --bin "$tmp/fast" --max-p95 5 --max-rss-mib 0.001; then bad "an over-budget RSS passes"; else ok; fi
if bench --bin "$tmp/broken" --max-p95 5 --max-rss-mib 512; then bad "a failing binary passes"; else ok; fi
if bench --bin "$tmp/missing" --max-p95 5 --max-rss-mib 512; then bad "a missing binary passes"; else ok; fi

finish
