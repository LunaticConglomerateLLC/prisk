#!/usr/bin/env bash
#
# Installs the prebuilt prisk binary for this runner and refuses to run
# anything it has not verified. Nothing is built from source.
#
# Order is fixed: download, verify the build-provenance attestation of the
# archive and of SHA256SUMS, check the archive against SHA256SUMS, and only
# then extract. A failure at any step leaves no binary behind.
#
# Environment (set by action.yml):
#   PRISK_ACTION_PATH   directory holding this action's checkout (for Cargo.toml)
#   PRISK_VERSION       release to install; empty means the action's own version
#   PRISK_REPOSITORY    owner/name that publishes the releases
#   RUNNER_OS, RUNNER_ARCH, RUNNER_TEMP, GITHUB_OUTPUT, GH_TOKEN
#   PRISK_GH            gh executable (test seam), default gh
#   PRISK_LOCAL_DIST    directory holding the archive and SHA256SUMS to use
#                       instead of a download; the release workflow's smoke
#                       jobs use it so the pre-publication artifacts take the
#                       same verification path as a published release. Not an
#                       action input.

set -euo pipefail

fail() { echo "prisk install: $*" >&2; exit 1; }

started=$SECONDS
gh_bin="${PRISK_GH:-gh}"
repo="${PRISK_REPOSITORY:-LunaticConglomerateLLC/prisk}"
version="${PRISK_VERSION:-}"

if [ -z "$version" ]; then
    [ -f "${PRISK_ACTION_PATH:-}/Cargo.toml" ] || fail "cannot determine the version: no Cargo.toml in the action checkout; set the version input"
    version="$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' "$PRISK_ACTION_PATH/Cargo.toml" | head -n 1)"
fi
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || fail "not a release version: '$version'"
[[ "$repo" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || fail "not an owner/name repository: '$repo'"

case "${RUNNER_OS:-}/${RUNNER_ARCH:-}" in
    Linux/X64) target=x86_64-unknown-linux-gnu ext=tar.gz ;;
    Linux/ARM64) target=aarch64-unknown-linux-gnu ext=tar.gz ;;
    macOS/ARM64) target=aarch64-apple-darwin ext=tar.gz ;;
    macOS/X64) target=x86_64-apple-darwin ext=tar.gz ;;
    Windows/X64) target=x86_64-pc-windows-msvc ext=zip ;;
    *) fail "no prebuilt binary for ${RUNNER_OS:-unknown}/${RUNNER_ARCH:-unknown}" ;;
esac

root="prisk-$version-$target"
archive="$root.$ext"
exe=prisk
[ "$ext" = zip ] && exe=prisk.exe
work="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/prisk-install.XXXXXX")"
download="$work/download"
mkdir -p "$download"

if [ -n "${PRISK_LOCAL_DIST:-}" ]; then
    cp "$PRISK_LOCAL_DIST/$archive" "$PRISK_LOCAL_DIST/SHA256SUMS" "$download/" \
        || fail "$archive or SHA256SUMS is missing from $PRISK_LOCAL_DIST"
else
    "$gh_bin" release download "v$version" --repo "$repo" \
        --pattern "$archive" --pattern SHA256SUMS --dir "$download" \
        || fail "cannot download $archive and SHA256SUMS from release v$version of $repo"
fi
[ -f "$download/$archive" ] && [ -f "$download/SHA256SUMS" ] \
    || fail "release v$version of $repo has no $archive or no SHA256SUMS"

for file in "$archive" SHA256SUMS; do
    "$gh_bin" attestation verify "$download/$file" \
        --repo "$repo" \
        --signer-workflow "$repo/.github/workflows/release.yml" \
        --source-ref "refs/tags/v$version" \
        --deny-self-hosted-runners >/dev/null \
        || fail "build-provenance attestation of $file did not verify; refusing to use it"
done

sha256() {
    # Read stdin: with a path operand, sha256sum on Windows escapes a backslash into the digest field.
    if command -v sha256sum >/dev/null 2>&1; then sha256sum < "$1" | cut -d' ' -f1; else shasum -a 256 < "$1" | cut -d' ' -f1; fi
}
expected="$(awk -v f="$archive" '$2 == f || $2 == "*" f { print $1 }' "$download/SHA256SUMS")"
[ "$(printf '%s\n' "$expected" | grep -c .)" -eq 1 ] || fail "SHA256SUMS must list $archive exactly once"
actual="$(sha256 "$download/$archive")"
[ "$actual" = "$expected" ] || fail "$archive does not match SHA256SUMS (expected '$expected', computed '$actual')"

extract="$work/extract"
mkdir -p "$extract"
if [ "$ext" = zip ]; then
    if command -v unzip >/dev/null 2>&1; then
        unzip -q "$download/$archive" "$root/$exe" -d "$extract" || fail "cannot extract $archive"
    elif command -v pwsh >/dev/null 2>&1; then
        pwsh -NoProfile -Command Expand-Archive -LiteralPath "$download/$archive" -DestinationPath "$extract" || fail "cannot extract $archive"
    else
        fail "no unzip or pwsh to extract $archive"
    fi
else
    unexpected="$(tar -tzf "$download/$archive" | grep -v -x -E "$root(/(prisk|LICENSE|NOTICE|README\.md))?" || true)"
    [ -z "$unexpected" ] || fail "$archive contains unexpected members"
    tar -xzf "$download/$archive" -C "$extract" "$root/$exe" || fail "cannot extract $archive"
fi

binary="$extract/$root/$exe"
[ -f "$binary" ] || fail "$archive does not contain $root/$exe"
chmod +x "$binary"
reported="$("$binary" --version)" || fail "the installed binary does not run"
case "$reported" in
    "prisk $version"*) ;;
    *) fail "the installed binary reports '$reported', not $version" ;;
esac

{
    echo "binary=$binary"
    echo "version=$version"
    echo "install-seconds=$((SECONDS - started))"
} >> "${GITHUB_OUTPUT:-/dev/null}"
echo "prisk $version ($target) installed from $repo, attestation and checksum verified"
