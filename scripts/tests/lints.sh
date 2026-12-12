#!/usr/bin/env bash
#
# Proves each structural lint rejects a deliberate violation by compiling the
# violation inside a scratch copy of the workspace. A lint that has never been
# seen to fail is not a gate.

set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
export CARGO_TARGET_DIR="${PRISK_LINT_TARGET_DIR:-$scratch/target}"

copy_workspace() {
    mkdir -p "$scratch/ws"
    rsync -a --exclude target --exclude .git ./Cargo.toml ./Cargo.lock ./clippy.toml ./crates "$scratch/ws/"
}

failures=0

# expect_rejected <crate> <expected-lint-text> <rust source appended to lib.rs>
expect_rejected() {
    local crate="$1" expected="$2" source="$3" out
    rm -rf "$scratch/ws"
    copy_workspace
    printf '\n%s\n' "$source" >> "$scratch/ws/crates/$crate/src/lib.rs"
    if out="$(cd "$scratch/ws" && cargo clippy --offline -p "$crate" --all-features --locked -- -D warnings 2>&1)"; then
        echo "FAIL: $crate accepted a violation expected to match '$expected'"
        failures=$((failures + 1))
    elif ! grep -qF -- "$expected" <<<"$out"; then
        echo "FAIL: $crate rejected the violation but not with '$expected'"
        echo "$out" | tail -20
        failures=$((failures + 1))
    else
        echo "ok: $crate rejects '$expected'"
    fi
}

expect_accepted() {
    local crate="$1" source="$2" out
    rm -rf "$scratch/ws"
    copy_workspace
    printf '\n%s\n' "$source" >> "$scratch/ws/crates/$crate/src/lib.rs"
    if out="$(cd "$scratch/ws" && cargo clippy --offline -p "$crate" --all-features --locked -- -D warnings 2>&1)"; then
        echo "ok: $crate accepts a clean item"
    else
        echo "FAIL: $crate rejected clean code"
        echo "$out" | tail -20
        failures=$((failures + 1))
    fi
}

expect_rejected prisk-core "clippy::unwrap-used" \
    'pub fn violation(x: Option<u8>) -> u8 { x.unwrap() }'
expect_rejected prisk-core "clippy::expect-used" \
    'pub fn violation(x: Option<u8>) -> u8 { x.expect("never") }'
expect_rejected prisk-core "clippy::panic" \
    'pub fn violation() { panic!("never"); }'
expect_rejected prisk-core "clippy::indexing-slicing" \
    'pub fn violation(x: &[u8]) -> u8 { x[0] }'
expect_rejected prisk-core "unsafe" \
    'pub fn violation() { unsafe {} }'
expect_rejected prisk-core "iteration order is not deterministic" \
    'pub fn violation() -> std::collections::HashMap<u8, u8> { std::collections::HashMap::new() }'
expect_rejected prisk-core "iteration order is not deterministic" \
    'pub fn violation() -> std::collections::HashSet<u8> { std::collections::HashSet::new() }'
expect_rejected prisk-core "floating point is forbidden" \
    'pub fn violation() -> f64 { 1.5 }'
expect_rejected prisk-git "clippy::unwrap-used" \
    'pub fn violation(x: Option<u8>) -> u8 { x.unwrap() }'
expect_accepted prisk-git \
    'pub fn fine() -> std::collections::HashMap<u8, u8> { std::collections::HashMap::new() }'
expect_accepted prisk-core \
    'pub fn fine(x: &[u8]) -> Option<u8> { x.first().copied() }'

[ "$failures" -eq 0 ]
