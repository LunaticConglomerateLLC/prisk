#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# A fake `prisk` so the runner is tested independently of the real binary.
mkdir "$tmp/bin"
cat > "$tmp/bin/prisk" <<'FAKE'
#!/bin/sh
echo "prisk 9.9.9 - prisk-facts/1"
echo "digest: sha256:$(printf 'b%.0s' $(seq 1 64))"
FAKE
chmod +x "$tmp/bin/prisk"
printf 'prisk --version\n' > "$tmp/example.sh"

run() { PATH="$tmp/bin:$PATH" scripts/check-example.sh "$tmp/example.sh" "$tmp/expected.txt" >/dev/null 2>&1; }

# version and digest are normalised, everything else must match exactly
printf 'prisk 0.0.0 - prisk-facts/1\ndigest: sha256:%s\n' "$(printf 'a%.0s' $(seq 1 64))" > "$tmp/expected.txt"
if run; then ok; else bad "matching output (modulo version and digest) fails"; fi

printf 'prisk 0.0.0 - prisk-facts/1\ndigest: sha256:abc\nextra\n' > "$tmp/expected.txt"
if run; then bad "drifted output passes"; else ok; fi

rm "$tmp/expected.txt"
if run; then bad "missing expected file passes"; else ok; fi

printf 'exit 3\n' > "$tmp/example.sh"
printf 'prisk 0.0.0 - prisk-facts/1\n' > "$tmp/expected.txt"
if run; then bad "failing example script passes"; else ok; fi

finish
