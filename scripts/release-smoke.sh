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
bash "$here/smoke-assess.sh" "$binary"
echo "release smoke passed"
