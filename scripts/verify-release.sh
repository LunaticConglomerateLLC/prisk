#!/usr/bin/env bash
#
# Verifies a release directory: every archive is listed in SHA256SUMS, every
# listed file exists and matches, and every archive holds the binary plus
# LICENSE. Verification is read-only.
#
#   scripts/verify-release.sh <dir>

set -uo pipefail
dir="${1:?release directory}"
cd "$dir" || exit 1
status=0

[ -s SHA256SUMS ] || { echo "✖ SHA256SUMS is missing or empty" >&2; exit 1; }

if command -v sha256sum >/dev/null 2>&1; then
    sha256sum -c --quiet SHA256SUMS || status=1
else
    shasum -a 256 -c --quiet SHA256SUMS || status=1
fi

shopt -s nullglob
for archive in prisk-*.tar.gz prisk-*.zip; do
    grep -qE "  ${archive}\$" SHA256SUMS || { echo "✖ $archive is not listed in SHA256SUMS" >&2; status=1; }
    case "$archive" in
        *.tar.gz) listing="$(tar -tzf "$archive" 2>/dev/null)" ;;
        *.zip) listing="$(python3 -c 'import sys,zipfile;print("\n".join(zipfile.ZipFile(sys.argv[1]).namelist()))' "$archive" 2>/dev/null)" ;;
    esac
    grep -qE '/prisk(\.exe)?$' <<< "$listing" || { echo "✖ $archive holds no prisk binary" >&2; status=1; }
    grep -qE '/LICENSE$' <<< "$listing" || { echo "✖ $archive holds no LICENSE" >&2; status=1; }
done

[ "$status" -eq 0 ] && echo "✔ release directory verified"
exit "$status"
