#!/usr/bin/env bash
#
# Runs an installed prisk binary on a small throwaway repository and checks its
# output: version, JSON schema marker, text summary, no coverage gaps.
#
#   scripts/smoke-assess.sh <binary>
#
# Used by scripts/release-smoke.sh and scripts/rehearsal-smoke.sh.

set -euo pipefail
binary="${1:?binary}"
[ -x "$binary" ] || { echo "smoke: $binary is not executable" >&2; exit 1; }
"$binary" --version

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
repo="$work/repo"
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_CONFIG_NOSYSTEM=1 \
    GIT_AUTHOR_NAME=Smoke GIT_AUTHOR_EMAIL=smoke@example.invalid \
    GIT_COMMITTER_NAME=Smoke GIT_COMMITTER_EMAIL=smoke@example.invalid
git init --quiet "$repo"
printf 'one\n' > "$repo/README.md"
git -C "$repo" add -A
git -C "$repo" commit --quiet -m base
base="$(git -C "$repo" rev-parse HEAD)"
printf 'two\n' >> "$repo/README.md"
git -C "$repo" commit --quiet -am head
head="$(git -C "$repo" rev-parse HEAD)"

"$binary" facts --repo "$repo" --base "$base" --head "$head" --format json --fail-on-gaps > "$work/facts.json"
grep -q '"schema":"prisk-facts/1"' "$work/facts.json" || { echo "smoke: unexpected output" >&2; exit 1; }
text="$("$binary" facts --repo "$repo" --base "$base" --head "$head" --format text --fail-on-gaps)"
grep -q '^files: 1, gaps: 0$' <<<"$text" || { echo "smoke: unexpected text output" >&2; exit 1; }
echo "smoke passed: $("$binary" --version)"
