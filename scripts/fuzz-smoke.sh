#!/usr/bin/env bash
#
# Bounded coverage-guided fuzz run over all five targets, for CI and for a quick
# local check. It is a smoke test: it finds shallow crashes, hangs and memory
# blow-ups, and says nothing about inputs it did not try. For longer campaigns
# use scripts/fuzz.sh (see docs/architecture/fuzzing.md).
#
#   scripts/fuzz-smoke.sh [seconds-per-target]      default 20
#
# Bounds, all explicit: 64 KiB inputs, 2 GiB resident memory, 10 s per input,
# `seconds` per target, and a hard kill of each run at seconds + 120 when
# `timeout` is available. PRISK_FUZZ_TOOLCHAIN picks the nightly (default
# `nightly`; CI pins a dated one). A finding is any file left in fuzz/artifacts/; the
# script exits non-zero and lists them.

set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

seconds="${1:-20}"
case "$seconds" in
    '' | *[!0-9]*) echo "✖ seconds must be a whole number: $seconds" >&2; exit 2 ;;
esac
command -v cargo-fuzz >/dev/null 2>&1 || { echo "✖ cargo-fuzz not found (mise tool cargo:cargo-fuzz, MISE_ENV=fuzz)" >&2; exit 1; }

hard=()
if command -v timeout >/dev/null 2>&1; then
    hard=(timeout --signal=KILL "$((seconds + 120))")
fi

toolchain="${PRISK_FUZZ_TOOLCHAIN:-nightly}"
corpus="fuzz/corpus"
rm -rf fuzz/artifacts
cargo run --quiet --locked -p prisk-testkit --example write_seeds -- "$corpus"

status=0
for target in source manifest pairing paths assess; do
    echo "── fuzz smoke: $target (${seconds}s)"
    "${hard[@]}" cargo "+$toolchain" fuzz run "$target" "$corpus/$target" -- \
        -max_len=65536 -rss_limit_mb=2048 -timeout=10 -max_total_time="$seconds" \
        || status=1
done

if [ -d fuzz/artifacts ] && [ -n "$(find fuzz/artifacts -type f -print -quit)" ]; then
    echo "✖ the fuzzer left findings:" >&2
    find fuzz/artifacts -type f >&2
    status=1
fi
if [ "$status" -ne 0 ]; then
    echo "✖ fuzz smoke failed. Keep each finding as a regression input:" >&2
    echo "  see crates/prisk-testkit/regressions/README.md" >&2
fi
exit "$status"
