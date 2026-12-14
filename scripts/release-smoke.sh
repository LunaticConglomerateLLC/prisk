#!/usr/bin/env bash
#
# Proves a built release archive works on the machine it runs on: the archive
# and SHA256SUMS verify (attestation and checksum), extract, report their
# version and assess a small repository. Runs the same install script the
# GitHub Action uses, against local files instead of a published release.
#
#   scripts/release-smoke.sh <dist-dir> <version> <owner/name>
#
# Needs RUNNER_OS, RUNNER_ARCH and GH_TOKEN (set by GitHub Actions) and a `gh`.

set -euo pipefail
dist="${1:?dist directory}"
version="${2:?version}"
repository="${3:?owner/name}"
here="$(cd "$(dirname "$0")" && pwd)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export GITHUB_OUTPUT="$work/output"
: > "$GITHUB_OUTPUT"

PRISK_LOCAL_DIST="$dist" PRISK_VERSION="$version" PRISK_REPOSITORY="$repository" \
    RUNNER_TEMP="$work" bash "$here/action/install.sh"
binary="$(sed -n 's/^binary=//p' "$GITHUB_OUTPUT")"
[ -x "$binary" ] || { echo "release smoke: no binary was installed" >&2; exit 1; }
"$binary" --version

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
grep -q '"schema":"prisk-facts/1"' "$work/facts.json" || { echo "release smoke: unexpected output" >&2; exit 1; }
text="$("$binary" facts --repo "$repo" --base "$base" --head "$head" --format text --fail-on-gaps)"
grep -q '^files: 1, gaps: 0$' <<<"$text" || { echo "release smoke: unexpected text output" >&2; exit 1; }
echo "release smoke passed: $("$binary" --version)"
