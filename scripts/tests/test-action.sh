#!/usr/bin/env bash
#
# Tests the GitHub Action's scripts without network access. A fake `gh` models
# what matters about attestations: one verifies only if the file's digest is
# one it was told was attested, so changing an archive after attestation fails.
# The live counterpart against a real attested release is
# scripts/tests/live-attestation.sh.
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

root="$(pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }

mkdir -p "$tmp/bin" "$tmp/src"
cat > "$tmp/bin/gh" <<'FAKE'
#!/usr/bin/env bash
echo "$*" >> "$FAKE_GH_LOG"
case "$1 $2" in
    "release download")
        shift 2
        patterns=()
        dir=
        while [ $# -gt 0 ]; do
            case "$1" in
                --pattern) patterns+=("$2"); shift 2 ;;
                --dir) dir="$2"; shift 2 ;;
                *) shift ;;
            esac
        done
        [ -d "$FAKE_RELEASE_DIR" ] || exit 1
        for p in "${patterns[@]}"; do [ -f "$FAKE_RELEASE_DIR/$p" ] && cp "$FAKE_RELEASE_DIR/$p" "$dir/$p"; done
        exit 0
        ;;
    "attestation verify")
        digest="$(shasum -a 256 "$3" | cut -d' ' -f1)"
        [ -n "$(find "$FAKE_EXTRACT_PROBE" -name prisk -type f 2>/dev/null)" ] && echo "EXTRACTED-BEFORE-VERIFY" >> "$FAKE_GH_LOG"
        grep -qx "$digest" "$FAKE_ATTESTED"
        ;;
esac
FAKE
chmod +x "$tmp/bin/gh"

cat > "$tmp/src/prisk" <<'FAKE'
#!/bin/sh
echo "prisk 1.2.3"
FAKE
chmod +x "$tmp/src/prisk"

target=x86_64-unknown-linux-gnu
archive="prisk-1.2.3-$target.tar.gz"

# release <dir>: a release directory with a packaged archive and SHA256SUMS,
# every file attested.
release() {
    rm -rf "$1"; mkdir -p "$1"
    SOURCE_DATE_EPOCH=1767225600 scripts/package-release.py --version 1.2.3 --target "$target" \
        --binary "$tmp/src/prisk" --out "$1" LICENSE NOTICE README.md >/dev/null 2>&1
    scripts/make-checksums.sh "$1" >/dev/null 2>&1
    : > "$tmp/attested"
    for f in "$1"/*; do sha256 "$f" >> "$tmp/attested"; done
}

# install [VAR=value ...]: runs install.sh and sets $out (combined output) and $code.
install() {
    rm -rf "$tmp/runner"; mkdir -p "$tmp/runner"; : > "$tmp/gh.log"; : > "$tmp/out"
    out="$(env -i PATH="$PATH" HOME="$HOME" \
        PRISK_GH="$tmp/bin/gh" FAKE_GH_LOG="$tmp/gh.log" FAKE_RELEASE_DIR="$tmp/release" \
        FAKE_ATTESTED="$tmp/attested" FAKE_EXTRACT_PROBE="$tmp/runner" \
        RUNNER_OS=Linux RUNNER_ARCH=X64 RUNNER_TEMP="$tmp/runner" GITHUB_OUTPUT="$tmp/out" \
        PRISK_VERSION=1.2.3 PRISK_REPOSITORY=acme/prisk "$@" \
        bash scripts/action/install.sh 2>&1)"
    code=$?
}

expect_ok() { # name
    if [ "$code" -eq 0 ]; then ok; else bad "$1: expected success, got $code: $out"; fi
}
expect_fail() { # name pattern
    if [ "$code" -ne 0 ] && grep -qE -- "$2" <<<"$out"; then ok; else bad "$1: expected failure matching '$2', got $code: $out"; fi
}
no_binary() { # name
    if [ -z "$(find "$tmp/runner" -name prisk -type f 2>/dev/null)" ]; then ok; else bad "$1: a binary was extracted"; fi
}

release "$tmp/release"

install
expect_ok "happy path"
if grep -q '^binary=' "$tmp/out" && grep -q '^version=1.2.3$' "$tmp/out" && grep -q '^install-seconds=' "$tmp/out"; then ok; else bad "outputs missing: $(cat "$tmp/out")"; fi
if grep -qF -- "attestation verify" "$tmp/gh.log" \
    && grep -qF -- "--repo acme/prisk" "$tmp/gh.log" \
    && grep -qF -- "--signer-workflow acme/prisk/.github/workflows/release.yml" "$tmp/gh.log" \
    && grep -qF -- "--source-ref refs/tags/v1.2.3" "$tmp/gh.log" \
    && grep -qF -- "--deny-self-hosted-runners" "$tmp/gh.log"; then ok; else bad "attestation verification is not pinned to repo, workflow, tag and hosted runners: $(cat "$tmp/gh.log")"; fi
if [ "$(grep -c 'attestation verify' "$tmp/gh.log")" -eq 2 ]; then ok; else bad "both the archive and SHA256SUMS must be verified"; fi
if grep -q EXTRACTED-BEFORE-VERIFY "$tmp/gh.log"; then bad "extraction happened before verification"; else ok; fi

# sha256sum on Windows escapes a leading backslash into the digest field when it is given
# a path containing a backslash; the checksum comparison must not see that.
mkdir -p "$tmp/escaping"
cat > "$tmp/escaping/sha256sum" <<'SHIM'
#!/usr/bin/env bash
real="$(PATH="${PATH#*:}" command -v sha256sum || command -v shasum)"
case "$real" in
    *shasum) run() { shasum -a 256 "$@"; } ;;
    *) run() { "$real" "$@"; } ;;
esac
if [ $# -gt 0 ]; then out="$(run "$@")"; printf '\\%s\n' "$out"; else run; fi
SHIM
chmod +x "$tmp/escaping/sha256sum"
install PATH="$tmp/escaping:$PATH"
expect_ok "digest line escaped by a Windows-style sha256sum"

# A tampered archive: attestation no longer matches its digest.
printf 'x' >> "$tmp/release/$archive"
install; expect_fail "tampered archive" "attestation of $archive did not verify"; no_binary "tampered archive"
release "$tmp/release"

# Attested files that disagree with each other: SHA256SUMS lists another hash.
sed -i.bak "s/^[0-9a-f]\{64\}/$(printf '0%.0s' $(seq 64))/" "$tmp/release/SHA256SUMS" && rm "$tmp/release/SHA256SUMS.bak"
sha256 "$tmp/release/SHA256SUMS" >> "$tmp/attested"
install; expect_fail "checksum mismatch" "does not match SHA256SUMS"; no_binary "checksum mismatch"
release "$tmp/release"

# Tampered SHA256SUMS (not attested).
printf '\n' >> "$tmp/release/SHA256SUMS"
install; expect_fail "tampered SHA256SUMS" "attestation of SHA256SUMS did not verify"; no_binary "tampered SHA256SUMS"
release "$tmp/release"

# Nothing attested at all (no provenance).
: > "$tmp/attested"
install; expect_fail "unattested release" "did not verify"; no_binary "unattested release"
release "$tmp/release"

# An attested archive that smuggles a member outside its root is refused.
mkdir -p "$tmp/evil/prisk-1.2.3-$target"
cp "$tmp/src/prisk" "$tmp/evil/prisk-1.2.3-$target/prisk"
echo bad > "$tmp/evil/escape"
tar -czf "$tmp/release/$archive" -C "$tmp/evil" "prisk-1.2.3-$target/prisk" escape
scripts/make-checksums.sh "$tmp/release" >/dev/null 2>&1
: > "$tmp/attested"; for f in "$tmp/release"/*; do sha256 "$f" >> "$tmp/attested"; done
install; expect_fail "unexpected archive member" "unexpected members"; no_binary "unexpected archive member"
release "$tmp/release"

# A binary that is not the requested version is refused.
cat > "$tmp/src/prisk" <<'FAKE'
#!/bin/sh
echo "prisk 9.9.9"
FAKE
release "$tmp/release"
install; expect_fail "wrong binary version" "reports 'prisk 9.9.9'"
printf '#!/bin/sh\necho "prisk 1.2.3"\n' > "$tmp/src/prisk"
release "$tmp/release"

# Missing release, unsupported platform, hostile inputs.
rm -rf "$tmp/release-missing"; mv "$tmp/release" "$tmp/release-missing"
install FAKE_RELEASE_DIR="$tmp/none"; expect_fail "missing release" "cannot download"
mv "$tmp/release-missing" "$tmp/release"
install RUNNER_OS=Linux RUNNER_ARCH=ARM; expect_fail "unsupported architecture" "no prebuilt binary for Linux/ARM"
install RUNNER_OS=Plan9 RUNNER_ARCH=X64; expect_fail "unsupported system" "no prebuilt binary"
install 'PRISK_VERSION=1.2.3; touch /tmp/pwned'; expect_fail "hostile version" "not a release version"
install 'PRISK_VERSION=../1.2.3'; expect_fail "path version" "not a release version"
install 'PRISK_REPOSITORY=acme/prisk --flag'; expect_fail "hostile repository" "not an owner/name"
if grep -qF "release download" "$tmp/gh.log"; then bad "a hostile input reached gh"; else ok; fi

# The version defaults to the action's own checkout.
mkdir -p "$tmp/action"; printf '[workspace.package]\nversion = "1.2.3"\n' > "$tmp/action/Cargo.toml"
install PRISK_VERSION= PRISK_ACTION_PATH="$tmp/action"; expect_ok "version from the action checkout"
install PRISK_VERSION= PRISK_ACTION_PATH="$tmp/nowhere"; expect_fail "no version source" "cannot determine the version"

# The checked-in action never builds from source and passes expressions via env.
if grep -qE 'cargo (build|install)|rustup|mise ' action.yml scripts/action/*.sh; then bad "the action builds or installs toolchains"; else ok; fi
if grep -qE 'run:.*\$\{\{' action.yml; then bad "an expression is interpolated into a shell command"; else ok; fi

# --- run.sh against a real binary -------------------------------------------
bin="${PRISK_TEST_BIN:-$root/target/release/prisk}"
if [ ! -x "$bin" ]; then cargo build --release --locked -q >/dev/null 2>&1; fi

repo="$tmp/repo"
git init -q "$repo"
git -C "$repo" config user.email t@example.com; git -C "$repo" config user.name t
echo base > "$repo/README.md"; git -C "$repo" add -A; git -C "$repo" commit -qm base
base="$(git -C "$repo" rev-parse HEAD)"
echo more >> "$repo/README.md"; git -C "$repo" commit -qam clean
clean="$(git -C "$repo" rev-parse HEAD)"
mkdir -p "$repo/x"
printf '#!/bin/sh\n' > "$repo/x/tool.sh"
printf 'echo ::error::injected\n' > "$repo/x/a\`\`\`\`\`b.sh"
git -C "$repo" add -A; git -C "$repo" commit -qm gaps
gappy="$(git -C "$repo" rev-parse HEAD)"

run() { # base head [VAR=value ...] ; sets $code, $log, summary in $tmp/summary
    local b="$1" h="$2"; shift 2
    : > "$tmp/summary"; : > "$tmp/out"
    log="$(env -i PATH="$PATH" HOME="$HOME" PRISK_BIN="$bin" PRISK_PATH="$repo" PRISK_BASE="$b" PRISK_HEAD="$h" \
        RUNNER_TEMP="$tmp" GITHUB_STEP_SUMMARY="$tmp/summary" GITHUB_OUTPUT="$tmp/out" "$@" \
        bash scripts/action/run.sh 2>&1)"
    code=$?
}

run "$base" "$clean"
if [ "$code" -eq 0 ] && grep -q '^incomplete=false$' "$tmp/out" && grep -q '^exit-code=0$' "$tmp/out" && grep -q 'Analysis complete' "$tmp/summary"; then ok; else bad "complete run: code=$code $(cat "$tmp/out") $log"; fi
if grep -q '^files=1$' "$tmp/out" && grep -q '^gaps=0$' "$tmp/out"; then ok; else bad "complete run outputs: $(cat "$tmp/out")"; fi

# The action assesses a checkout inside the workspace and nothing else, and offers no other release source.
run "$base" "$clean" GITHUB_WORKSPACE="$tmp/repo"; if [ "$code" -eq 0 ]; then ok; else bad "a checkout inside the workspace was refused: $log"; fi
run "$base" "$clean" GITHUB_WORKSPACE="$tmp/elsewhere"; if [ "$code" -eq 2 ] && grep -q 'workspace' <<<"$log"; then ok; else bad "a path outside the workspace was accepted: code=$code $log"; fi
mkdir -p "$tmp/ws"; run "$base" "$clean" GITHUB_WORKSPACE="$tmp/ws" PRISK_PATH="$tmp/ws/../repo"
if [ "$code" -eq 2 ] && grep -q 'inside the workspace' <<<"$log"; then ok; else bad "a .. path escaped the workspace: code=$code $log"; fi
if grep -qE '^  repository:|inputs\.repository' action.yml; then bad "action.yml offers a repository input"; else ok; fi
# shellcheck disable=SC2016 # a literal workflow expression, not a shell variable
if grep -q 'PRISK_REPOSITORY: \${{ github.action_repository }}$' action.yml; then ok; else bad "the release source is not the action's own repository"; fi

run "$base" "$gappy"
if [ "$code" -eq 0 ] && grep -q '^incomplete=true$' "$tmp/out" && grep -q '^exit-code=5$' "$tmp/out" && grep -q 'Analysis INCOMPLETE' "$tmp/summary"; then ok; else bad "incomplete run is not reported as incomplete: code=$code $(cat "$tmp/out")"; fi
if grep -q '^::warning::' <<<"$log"; then ok; else bad "no warning for incomplete analysis"; fi
commands="$(grep -E '^::' <<<"$log" | grep -vE '^::warning::prisk analysis was incomplete' || true)"
if [ -n "$commands" ]; then bad "untrusted text started a workflow command: $commands"; else ok; fi

fence="$(sed -n '/^`\{3,\}$/{p;q;}' "$tmp/summary")"
longest="$(grep -v '^`*$' "$tmp/summary" | grep -o '`*' | awk '{ if (length($0) > m) m = length($0) } END { print m + 0 }')"
if [ "${#fence}" -gt "$longest" ]; then ok; else bad "summary fence (${#fence}) is not longer than the longest backtick run ($longest)"; fi

printf '#!/bin/sh\necho "::error::boom"\necho "::set-output name=x::y"\necho "files: 1, gaps: 0"\n' > "$tmp/hostile"
chmod +x "$tmp/hostile"
run "$base" "$clean" PRISK_BIN="$tmp/hostile"
if [ -n "$(grep -E '^::' <<<"$log" || true)" ]; then bad "binary output started a workflow command: $log"; else ok; fi

run "$base" "$gappy" PRISK_FAIL_ON_GAPS=true
if [ "$code" -eq 1 ] && grep -q '^::error::prisk analysis was incomplete' <<<"$log"; then ok; else bad "fail-on-gaps did not fail: $code"; fi

run "$base" "$gappy" PRISK_MAX_LINES=3
if grep -q 'Showing 3 of' "$tmp/summary"; then ok; else bad "summary was not truncated"; fi

run "$base" "$clean" PRISK_JSON_PATH="$tmp/facts.json"
if [ -s "$tmp/facts.json" ] && grep -q '"schema":"prisk-facts/1"' "$tmp/facts.json"; then ok; else bad "no JSON document written"; fi

run "$base" "deadbeef"
if [ "$code" -eq 1 ] && grep -q '^exit-code=[1-4]$' "$tmp/out" && grep -q '^incomplete=true$' "$tmp/out" && grep -q 'Analysis FAILED' "$tmp/summary"; then ok; else bad "a failed run was not reported as failed: code=$code $(cat "$tmp/out")"; fi

run "" ""
if [ "$code" -eq 2 ] && grep -q 'base and head are required' <<<"$log"; then ok; else bad "missing base/head accepted: $code"; fi
run "$base" "$clean" PRISK_MAX_LINES=abc
if [ "$code" -eq 2 ]; then ok; else bad "invalid max lines accepted"; fi
run "$base" "$clean" PRISK_FAIL_ON_GAPS=maybe
if [ "$code" -eq 2 ]; then ok; else bad "invalid fail-on-gaps accepted"; fi
run "$base" "$clean" PRISK_BIN="$tmp/none"
if [ "$code" -eq 2 ]; then ok; else bad "missing binary accepted"; fi

# --- release-smoke.sh: the pre-publication path through the same installer ---
mkdir -p "$tmp/smoke-bin"
cat > "$tmp/src/prisk" <<FAKE
#!/bin/sh
if [ "\$1" = --version ]; then echo "prisk 1.2.3"; exit 0; fi
exec "$bin" "\$@"
FAKE
chmod +x "$tmp/src/prisk"
release "$tmp/release"
smoke() { out="$(env -i PATH="$tmp/bin:$PATH" HOME="$HOME" PRISK_GH="$tmp/bin/gh" FAKE_GH_LOG="$tmp/gh.log" FAKE_ATTESTED="$tmp/attested" \
    FAKE_EXTRACT_PROBE="$tmp/none" RUNNER_OS=Linux RUNNER_ARCH=X64 "$@" 2>&1)"; code=$?; }
smoke bash scripts/release-smoke.sh "$tmp/release" 1.2.3 acme/prisk
if [ "$code" -eq 0 ] && grep -q 'release smoke passed' <<<"$out"; then ok; else bad "release smoke failed: $out"; fi
printf 'x' >> "$tmp/release/$archive"
smoke bash scripts/release-smoke.sh "$tmp/release" 1.2.3 acme/prisk
if [ "$code" -ne 0 ] && grep -q 'did not verify' <<<"$out"; then ok; else bad "release smoke accepted a tampered archive: $out"; fi

finish
