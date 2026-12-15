#!/usr/bin/env bash
#
# One long, bounded coverage-guided fuzz run of one target, with a corpus that
# carries over between runs. Used by .github/workflows/fuzz-extended.yml; also
# runnable locally.
#
#   scripts/fuzz-extended.sh <target> <seconds>
#   target: source manifest pairing paths assess gitobjects
#
# Environment:
#   PRISK_FUZZ_TOOLCHAIN     nightly toolchain (default `nightly`; CI pins a dated one)
#   PRISK_FUZZ_PREVIOUS      directory holding a previous run's minimised corpus for
#                            this target (optional; absent on the first run)
#   PRISK_FUZZ_OUT           directory that receives the minimised corpus (optional)
#   PRISK_FUZZ_MAX_CORPUS_MIB  refuse to emit a corpus larger than this (default 32)
#
# Bounds, all explicit: 64 KiB inputs, 2 GiB resident memory, 10 s per input,
# `seconds` of fuzzing, a hard kill at seconds + 600 when `timeout` is available
# (the minimisation step is included), and a cap on the emitted corpus. Any file
# left in fuzz/artifacts/<target>/ is a finding: the script lists it and exits
# non-zero. A run that finds nothing says nothing about inputs it did not try.

set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

target="${1:?target: source manifest pairing paths assess gitobjects}"
seconds="${2:?seconds}"
case "$target" in
    source | manifest | pairing | paths | assess | gitobjects) ;;
    *) echo "✖ unknown target: $target" >&2; exit 2 ;;
esac
case "$seconds" in
    '' | *[!0-9]*) echo "✖ seconds must be a whole number: $seconds" >&2; exit 2 ;;
esac
command -v cargo-fuzz >/dev/null 2>&1 || { echo "✖ cargo-fuzz not found (mise tool cargo:cargo-fuzz, MISE_ENV=fuzz)" >&2; exit 1; }

toolchain="${PRISK_FUZZ_TOOLCHAIN:-nightly}"
max_mib="${PRISK_FUZZ_MAX_CORPUS_MIB:-32}"
corpus="fuzz/corpus"
work="$corpus/$target"
bounds=(-max_len=65536 -rss_limit_mb=2048 -timeout=10)
# The git object target drives libgit2 through error paths it does not free on (see
# docs/architecture/fuzzing.md); LeakSanitizer there reports upstream C leaks, not ours.
# libFuzzer's flag covers its periodic check; the sanitizer's own check at exit needs the env var.
if [ "$target" = gitobjects ]; then
    bounds+=(-detect_leaks=0)
    export ASAN_OPTIONS="detect_leaks=0${ASAN_OPTIONS:+:$ASAN_OPTIONS}"
fi

hard=()
if command -v timeout >/dev/null 2>&1; then
    hard=(timeout --signal=KILL "$((seconds + 600))")
fi

rm -rf "fuzz/artifacts/$target"
cargo run --quiet --locked -p prisk-testkit --example write_seeds -- "$corpus"
cargo run --quiet --locked --manifest-path fuzz/Cargo.toml --example write_git_seeds -- "$corpus"

if [ -n "${PRISK_FUZZ_PREVIOUS:-}" ] && [ -d "$PRISK_FUZZ_PREVIOUS" ]; then
    # Previous inputs are plain bytes fed to the fuzz target; nothing in them is executed.
    find "$PRISK_FUZZ_PREVIOUS" -type f -size -65537c -exec cp -n {} "$work/" \;
    echo "── restored $(find "$PRISK_FUZZ_PREVIOUS" -type f | wc -l | tr -d ' ') corpus inputs for $target"
else
    echo "── no previous corpus for $target: starting from the seeds"
fi

status=0
echo "── fuzz extended: $target (${seconds}s)"
"${hard[@]}" cargo "+$toolchain" fuzz run "$target" "$work" -- \
    "${bounds[@]}" -max_total_time="$seconds" || status=1

if [ -d "fuzz/artifacts/$target" ] && [ -n "$(find "fuzz/artifacts/$target" -type f -print -quit)" ]; then
    echo "✖ the fuzzer left findings for $target:" >&2
    find "fuzz/artifacts/$target" -type f >&2
    status=1
fi

if [ "$status" -eq 0 ] && [ -n "${PRISK_FUZZ_OUT:-}" ]; then
    rm -rf "$PRISK_FUZZ_OUT"
    mkdir -p "$PRISK_FUZZ_OUT"
    # libFuzzer merge keeps only the inputs that add coverage over the current corpus.
    "${hard[@]}" cargo "+$toolchain" fuzz run "$target" "$PRISK_FUZZ_OUT" "$work" -- \
        "${bounds[@]}" -merge=1 || status=1
    kib="$(du -sk "$PRISK_FUZZ_OUT" | cut -f1)"
    echo "── minimised corpus: $(find "$PRISK_FUZZ_OUT" -type f | wc -l | tr -d ' ') inputs, ${kib} KiB"
    if [ "$kib" -gt "$((max_mib * 1024))" ]; then
        echo "✖ corpus is over the ${max_mib} MiB cap; not emitting it" >&2
        rm -rf "$PRISK_FUZZ_OUT"
        status=1
    fi
fi

if [ "$status" -ne 0 ]; then
    echo "✖ extended fuzz failed. Keep each finding as a regression input:" >&2
    echo "  see crates/prisk-testkit/regressions/README.md (gitobjects: crates/prisk-git/tests/malformed_objects.rs)" >&2
fi
exit "$status"
