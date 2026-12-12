#!/usr/bin/env bash
#
# Lints GitHub Actions workflows:
#   - actionlint (syntax, expressions, embedded shell via shellcheck)
#   - zizmor in offline mode (injection, permissions, dangerous triggers)
#   - every third-party action pinned by a full commit SHA
#
#   scripts/check-workflows.sh [directory]

set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1
dir="${1:-.github/workflows}"
status=0

shopt -s nullglob
files=("$dir"/*.yml "$dir"/*.yaml)
[ "${#files[@]}" -gt 0 ] || { echo "✖ no workflows in $dir" >&2; exit 1; }

actionlint "${files[@]}" || status=1
if ! zizmor --offline --no-progress --persona auditor "${files[@]}" >/dev/null 2>&1; then
    zizmor --offline --no-progress --persona auditor "${files[@]}" >&2
    status=1
fi

# `uses: owner/repo@<40 hex>` or a local path. Anything else is unpinned.
unpinned="$(grep -nE '^\s*-?\s*uses:' "${files[@]}" \
    | grep -vE 'uses:\s*\./' \
    | grep -vE 'uses:\s*[A-Za-z0-9_.-]+/[A-Za-z0-9_./-]+@[0-9a-f]{40}(\s|$)' || true)"
if [ -n "$unpinned" ]; then
    echo "✖ actions must be pinned by full commit SHA:" >&2
    echo "$unpinned" >&2
    status=1
fi

if grep -nE 'pull_request_target|workflow_run' "${files[@]}" >/dev/null; then
    echo "✖ pull_request_target and workflow_run are not allowed" >&2
    status=1
fi

[ "$status" -eq 0 ] && echo "✔ workflows in $dir passed"
exit "$status"
