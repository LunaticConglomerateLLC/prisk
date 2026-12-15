#!/usr/bin/env bash
#
# Compatibility gate (ADR 0009). Verifies that the frozen baselines in
# compat/v1 are intact and, once a release tag exists, identical to the tagged
# ones, then runs the tests that hold the current build to them.
#
#   scripts/check-compat.sh
#
# PRISK_REFREEZE=1             release process only: allow baselines to differ from the last tag
# PRISK_COMPAT_ONLY_FILES=1    skip the cargo tests (used by the script's own tests)

set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1
dir=compat/v1
status=0

[ -d "$dir" ] || { echo "✖ $dir is missing" >&2; exit 1; }
[ -f "$dir/SHA256SUMS" ] || { echo "✖ $dir/SHA256SUMS is missing" >&2; exit 1; }

(cd "$dir" && shasum -a 256 -c --quiet SHA256SUMS) || { echo "✖ a frozen baseline was edited or is missing" >&2; status=1; }

# Every baseline file must be covered by the checksum list.
for f in "$dir"/*; do
    name="$(basename "$f")"
    [ "$name" = SHA256SUMS ] && continue
    grep -qE "  ${name}\$" "$dir/SHA256SUMS" || { echo "✖ $name is not listed in SHA256SUMS" >&2; status=1; }
done

if [ "${PRISK_REFREEZE:-0}" != 1 ]; then
    last="$(git tag --list 'v[0-9]*' --sort=-version:refname | head -n 1)"
    if [ -n "$last" ] && ! git diff --quiet "$last" -- "$dir"; then
        echo "✖ $dir differs from $last; baselines are re-frozen only by the release process" >&2
        status=1
    fi
fi

if [ "${PRISK_COMPAT_ONLY_FILES:-0}" != 1 ]; then
    cargo test --quiet -p prisk-cli --test compat || status=1
fi

[ "$status" -eq 0 ] && echo "✔ compatibility baselines intact"
exit "$status"
