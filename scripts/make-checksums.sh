#!/usr/bin/env bash
#
# Writes SHA256SUMS for every release archive in a directory.
#
#   scripts/make-checksums.sh <dir>

set -euo pipefail
dir="${1:?release directory}"
cd "$dir"
shopt -s nullglob
files=(prisk-*.tar.gz prisk-*.zip)
[ "${#files[@]}" -gt 0 ] || { echo "✖ no release archives in $dir" >&2; exit 1; }
if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "${files[@]}" > SHA256SUMS
else
    shasum -a 256 "${files[@]}" > SHA256SUMS
fi
echo "✔ wrote $(wc -l < SHA256SUMS | tr -d ' ') checksums"
