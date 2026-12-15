#!/usr/bin/env bash
#
# The consumer side of the non-publishing release rehearsal, on the machine it
# runs on. For the archive of this runner's target:
#
#   1. verifies the rehearsal's build-provenance attestation of the archive and
#      of SHA256SUMS against the rehearsal's own identity (repository, signing
#      workflow, source ref and commit, hosted runner);
#   2. checks the archive against SHA256SUMS, extracts it and assesses a
#      throwaway repository with the binary;
#   3. proves the real consumer refuses these artifacts: scripts/action/install.sh,
#      unmodified and with its real pins (release.yml, refs/tags/v<version>),
#      must reject them, because they were produced by the rehearsal workflow
#      from a pull-request or branch ref and not by the release workflow from a tag.
#
# Step 3 is only meaningful because step 1 shows `gh` and the network work. It
# adds no seam to install.sh and weakens no pin.
#
#   scripts/rehearsal-smoke.sh <dist-dir> <version> <owner/name> <source-ref> <source-sha>
#
# Needs RUNNER_OS, RUNNER_ARCH and GH_TOKEN (set by GitHub Actions) and a `gh`.

set -euo pipefail
dist="${1:?dist directory}"
version="${2:?version}"
repository="${3:?owner/name}"
source_ref="${4:?source ref}"
source_sha="${5:?source commit}"
here="$(cd "$(dirname "$0")" && pwd)"
signer="$repository/.github/workflows/release-rehearsal.yml"

case "${RUNNER_OS:-}/${RUNNER_ARCH:-}" in
    Linux/X64) target=x86_64-unknown-linux-gnu ext=tar.gz ;;
    Linux/ARM64) target=aarch64-unknown-linux-gnu ext=tar.gz ;;
    macOS/ARM64) target=aarch64-apple-darwin ext=tar.gz ;;
    macOS/X64) target=x86_64-apple-darwin ext=tar.gz ;;
    Windows/X64) target=x86_64-pc-windows-msvc ext=zip ;;
    *) echo "rehearsal smoke: unsupported runner ${RUNNER_OS:-?}/${RUNNER_ARCH:-?}" >&2; exit 1 ;;
esac
root="prisk-$version-$target"
archive="$root.$ext"
exe=prisk
[ "$ext" = zip ] && exe=prisk.exe

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

echo "── 1. rehearsal attestation verifies ($archive, SHA256SUMS)"
for file in "$archive" SHA256SUMS; do
    gh attestation verify "$dist/$file" --repo "$repository" \
        --signer-workflow "$signer" --source-ref "$source_ref" --source-digest "$source_sha" \
        --deny-self-hosted-runners >/dev/null \
        || { echo "rehearsal smoke: attestation of $file did not verify" >&2; exit 1; }
    echo "verified $file"
done

echo "── 2. checksum, extract, run"
sha256() { if command -v sha256sum >/dev/null 2>&1; then sha256sum < "$1" | cut -d' ' -f1; else shasum -a 256 < "$1" | cut -d' ' -f1; fi; }
expected="$(awk -v f="$archive" '$2 == f || $2 == "*" f { print $1 }' "$dist/SHA256SUMS")"
[ "$(printf '%s\n' "$expected" | grep -c .)" -eq 1 ] || { echo "rehearsal smoke: SHA256SUMS must list $archive exactly once" >&2; exit 1; }
[ "$(sha256 "$dist/$archive")" = "$expected" ] || { echo "rehearsal smoke: $archive does not match SHA256SUMS" >&2; exit 1; }
mkdir -p "$work/extract"
if [ "$ext" = zip ]; then
    if command -v unzip >/dev/null 2>&1; then
        unzip -q "$dist/$archive" "$root/$exe" -d "$work/extract"
    elif command -v pwsh >/dev/null 2>&1; then
        pwsh -NoProfile -Command Expand-Archive -LiteralPath "$dist/$archive" -DestinationPath "$work/extract"
    else
        echo "rehearsal smoke: no unzip or pwsh to extract $archive" >&2
        exit 1
    fi
else
    tar -xzf "$dist/$archive" -C "$work/extract" "$root/$exe"
fi
chmod +x "$work/extract/$root/$exe"
bash "$here/smoke-assess.sh" "$work/extract/$root/$exe"

echo "── 3. the real installer, with its real pins, refuses these artifacts"
export GITHUB_OUTPUT="$work/output"
: > "$GITHUB_OUTPUT"
set +e
refusal="$(PRISK_LOCAL_DIST="$dist" PRISK_VERSION="$version" PRISK_REPOSITORY="$repository" \
    RUNNER_TEMP="$work" bash "$here/action/install.sh" 2>&1)"
code=$?
set -e
echo "$refusal"
[ "$code" -ne 0 ] || { echo "rehearsal smoke: the real installer ACCEPTED rehearsal artifacts" >&2; exit 1; }
grep -q 'did not verify; refusing to use it' <<<"$refusal" \
    || { echo "rehearsal smoke: the installer failed, but not at attestation verification" >&2; exit 1; }
if grep -q '^binary=' "$GITHUB_OUTPUT"; then
    echo "rehearsal smoke: the installer refused but still produced a binary" >&2
    exit 1
fi
echo "rehearsal smoke passed on $RUNNER_OS/$RUNNER_ARCH"
