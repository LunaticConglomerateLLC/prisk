#!/usr/bin/env bash
#
# Lints GitHub Actions workflows:
#   - actionlint (syntax, expressions, embedded shell via shellcheck)
#   - zizmor in offline mode (injection, permissions, dangerous triggers)
#   - every third-party action pinned by a full commit SHA
#   - no tool fetched and executed in one step (npx, dlx, curl | sh, unpinned
#     pip or cargo installs): tools come from lockfile-pinned projects under tools/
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

# A tool resolved from a registry and run in the same step has no lockfile, no
# integrity check and no way to keep its install away from credentials.
fetched="$(grep -nE '(^|[^[:alnum:]_.-])(npx|bunx)([[:space:]]|$)|(pnpm|yarn)[[:space:]]+dlx|npm[[:space:]]+(install|i|exec|x)([[:space:]]|$)|curl[^|]*\|[[:space:]]*(ba)?sh|cargo[[:space:]]+install|pip[0-9.]*[[:space:]]+install' "${files[@]}" \
    | grep -vE 'pip[0-9.]*[[:space:]]+install.*--require-hashes' || true)"
if [ -n "$fetched" ]; then
    echo "✖ tools must be installed from a lockfile (npm ci --ignore-scripts, pip --require-hashes) in their own step, not fetched and run:" >&2
    echo "$fetched" >&2
    status=1
fi

if grep -nE 'pull_request_target|workflow_run' "${files[@]}" >/dev/null; then
    echo "✖ pull_request_target and workflow_run are not allowed" >&2
    status=1
fi

# A workflow that pull-request code can trigger must hold nothing worth stealing:
# no signing identity, no write access, no environment and no secret. Anyone who
# can open a pull request in the repository can change such a workflow in it.
for f in "${files[@]}"; do
    grep -qE '^[[:space:]]+pull_request:|^on:[[:space:]]*\[?[^#]*pull_request' "$f" || continue
    privileged="$(grep -nE '^[[:space:]]*(id-token|attestations|artifact-metadata|contents|pull-requests|issues|packages|actions|checks|deployments|statuses):[[:space:]]*write|^[[:space:]]*environment:|secrets\.[A-Za-z_]' "$f" | grep -vE '^[0-9]+:[[:space:]]*#' || true)"
    if [ -n "$privileged" ]; then
        echo "✖ $f runs on pull_request and holds privileges; make it workflow_dispatch only:" >&2
        echo "$privileged" >&2
        status=1
    fi
done

[ "$status" -eq 0 ] && echo "✔ workflows in $dir passed"
exit "$status"
