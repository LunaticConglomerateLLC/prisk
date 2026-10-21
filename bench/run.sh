#!/usr/bin/env bash
#
# PRisk M0 backend benchmark runner (TASK-37).
#
# Fetches, builds and runs the standalone benchmark crate, writing ALL output
# into bench/results/ as files:
#
#   bash bench/run.sh
#
# The gix leg is behind an off-by-default cargo feature, because `cargo fetch`
# is all-or-nothing and an unavailable gix crate otherwise blocks the git2 and
# Tree-sitter measurements too. To include it:
#
#   BENCH_FEATURES=gix-backend bash bench/run.sh
#
# It does NOT modify the product workspace: the benchmark crate is excluded from
# the workspace, and its Cargo.lock stays under bench/harness/.

set -uo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
HARNESS="$HERE/harness"
OUT="$HERE/results"
mkdir -p "$OUT"

# The product repo pins toolchain 1.94.0 in rust-toolchain.toml. If rustup cannot
# reach static.rust-lang.org to download that exact channel, it fails before any
# crate work. The benchmark is a throwaway and only needs *a* 1.94-equivalent
# toolchain, so default to the already-installed one. Override by exporting
# BENCH_TOOLCHAIN (e.g. BENCH_TOOLCHAIN=1.94.0) if your pinned channel is present.
export RUSTUP_TOOLCHAIN="${BENCH_TOOLCHAIN:-stable}"
log_tc() { echo "using toolchain: $RUSTUP_TOOLCHAIN ($(rustc --version 2>&1))"; }

log() { echo "[$(date '+%H:%M:%S')] $*"; }

# Optional extra cargo features, e.g. BENCH_FEATURES=gix-backend
FEATURE_ARGS=()
if [ -n "${BENCH_FEATURES:-}" ]; then
  FEATURE_ARGS=(--features "$BENCH_FEATURES")
fi

{
  echo "# Benchmark run environment"
  echo
  echo "- date: $(date -u '+%Y-%m-%dT%H:%M:%SZ')"
  # Deliberately not `uname -a`: that embeds the machine hostname in a file the
  # author may later paste or commit. OS/kernel/arch is all the benchmark needs.
  echo "- host: $(uname -srm)"
  echo "- rustc: $(rustc --version 2>&1)"
  echo "- cargo: $(cargo --version 2>&1)"
  echo "- git: $(git --version 2>&1)"
} >"$OUT/env.md"
log "wrote env.md"
log_tc

log "fetching dependencies (cargo fetch)..."
( cd "$HARNESS" && cargo fetch ) >"$OUT/fetch.log" 2>&1
FETCH_RC=$?
echo "cargo fetch exit=$FETCH_RC" | tee -a "$OUT/fetch.log"

if [ "$FETCH_RC" -ne 0 ]; then
  log "FETCH FAILED — see bench/results/fetch.log. Is your configured crate source reachable?"
  # Still copy the lock if one was produced.
  [ -f "$HARNESS/Cargo.lock" ] && cp "$HARNESS/Cargo.lock" "$OUT/Cargo.lock.txt"
  exit "$FETCH_RC"
fi

# Capture the resolved dependency versions (safe: versions + checksums only).
[ -f "$HARNESS/Cargo.lock" ] && cp "$HARNESS/Cargo.lock" "$OUT/Cargo.lock.txt"
log "captured resolved Cargo.lock -> results/Cargo.lock.txt"

log "building benchmark (release)..."
BUILD_START=$(date +%s)
( cd "$HARNESS" && cargo build --release "${FEATURE_ARGS[@]}" ) >"$OUT/build.log" 2>&1
BUILD_RC=$?
BUILD_END=$(date +%s)
echo "cargo build exit=$BUILD_RC (wall ${BUILD_START}->${BUILD_END}s elapsed=$((BUILD_END-BUILD_START))s)" | tee -a "$OUT/build.log"

if [ "$BUILD_RC" -ne 0 ]; then
  log "BUILD FAILED — see bench/results/build.log"
  exit "$BUILD_RC"
fi

# Record binary size of the benchmark tool (rough proxy; the real product won't
# link all three backends at once, but it's a useful data point).
BIN="$HARNESS/target/release/prisk-bench"
if [ -f "$BIN" ]; then
  ls -l "$BIN" >"$OUT/binary-size.txt" 2>&1
fi

log "running benchmark..."
"$BIN" >"$OUT/report.md" 2>"$OUT/report.stderr"
RUN_RC=$?
echo "benchmark exit=$RUN_RC" >>"$OUT/report.stderr"

if [ "$RUN_RC" -ne 0 ]; then
  log "RUN FAILED — see bench/results/report.stderr and report.md"
  exit "$RUN_RC"
fi

log "DONE. Results in bench/results/ : report.md, Cargo.lock.txt, build.log, env.md, binary-size.txt"
