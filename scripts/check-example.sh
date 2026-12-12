#!/usr/bin/env bash
#
# Runs a documentation example in a scratch directory with a fixed Git
# identity and dates, then compares its output with the committed expectation.
# The version in the banner and the digest vary by release and are normalised;
# everything else must match exactly.
#
#   scripts/check-example.sh <example.sh> <expected.txt>

set -uo pipefail
script="${1:?example script}"
expected="${2:?expected output}"
[ -f "$script" ] || { echo "✖ missing $script" >&2; exit 1; }
[ -f "$expected" ] || { echo "✖ missing $expected" >&2; exit 1; }
script="$(cd "$(dirname "$script")" && pwd)/$(basename "$script")"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

normalise() {
    sed -E -e 's/^prisk [0-9A-Za-z.+-]+ - /prisk X.Y.Z - /' \
           -e 's/^digest: sha256:[0-9a-f]{64}$/digest: sha256:DIGEST/'
}

actual="$(
    cd "$tmp" || exit 1
    export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null \
        GIT_AUTHOR_NAME=Example GIT_AUTHOR_EMAIL=example@example.invalid \
        GIT_COMMITTER_NAME=Example GIT_COMMITTER_EMAIL=example@example.invalid \
        GIT_AUTHOR_DATE="2026-01-01T00:00:00Z" GIT_COMMITTER_DATE="2026-01-01T00:00:00Z"
    sh -e "$script" 2>&1
)" || { echo "✖ example script failed:" >&2; echo "$actual" >&2; exit 1; }

if diff <(printf '%s\n' "$actual" | normalise) <(normalise < "$expected") >&2; then
    echo "✔ $(basename "$script") output matches $(basename "$expected")"
else
    echo "✖ $(basename "$script") output drifted from $expected" >&2
    exit 1
fi
