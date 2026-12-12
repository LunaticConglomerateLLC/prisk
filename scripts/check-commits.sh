#!/usr/bin/env bash
#
# Validates every commit message (and the pull request title, when
# PR_TITLE is set) between a base revision and HEAD.
#
#   PRISK_BASE=origin/main scripts/check-commits.sh

set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

base="${PRISK_BASE:-}"
if [ -z "$base" ]; then
    for candidate in origin/main main; do
        if git rev-parse --verify --quiet "$candidate^{commit}" >/dev/null; then
            base="$candidate"
            break
        fi
    done
fi
[ -n "$base" ] || { echo "✖ no base revision: set PRISK_BASE" >&2; exit 2; }

status=0
if [ -n "${PR_TITLE:-}" ]; then
    printf '%s' "$PR_TITLE" | scripts/check-commit-message.sh - || status=1
fi

count=0
for commit in $(git rev-list --reverse "$base..HEAD"); do
    count=$((count + 1))
    git log -1 --format=%B "$commit" | scripts/check-commit-message.sh - || {
        echo "  commit: $commit" >&2
        status=1
    }
done
echo "checked $count commit(s) in $base..HEAD"
exit "$status"
