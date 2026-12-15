#!/usr/bin/env bash
#
# Coverage-guided fuzzing of the parsers of untrusted input. Needs a nightly
# toolchain and cargo-fuzz; the main build and CI do not.
#
#   scripts/fuzz.sh <target> [seconds]     target: source manifest pairing paths assess
#
# Findings are written to fuzz/artifacts/<target>/. Reproduce one with
#   cargo +nightly fuzz run <target> fuzz/artifacts/<target>/<file>
# A run that finds nothing says nothing about inputs it did not try.

set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

target="${1:?target: source manifest pairing paths assess}"
seconds="${2:-60}"
case "$target" in
    source | manifest | pairing | paths | assess) ;;
    *) echo "✖ unknown target: $target" >&2; exit 2 ;;
esac
command -v cargo-fuzz >/dev/null 2>&1 || { echo "✖ cargo-fuzz not found (cargo install cargo-fuzz --locked)" >&2; exit 1; }

corpus="fuzz/corpus"
cargo run --quiet -p prisk-testkit --example write_seeds -- "$corpus"

# Bounds: 64 KiB inputs, 2 GiB resident memory, 10 s per input, fixed run time.
cargo +nightly fuzz run "$target" "$corpus/$target" -- \
    -max_len=65536 -rss_limit_mb=2048 -timeout=10 -max_total_time="$seconds"
