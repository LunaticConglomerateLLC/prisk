#!/usr/bin/env bash
#
# Structural checks that keep the release rehearsal honest: it must exercise the
# same build, package and attestation commands as release.yml, must not be able
# to publish, and must not weaken what the real installer pins.
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

real=.github/workflows/release.yml
rehearsal=.github/workflows/release-rehearsal.yml

check() { local what="$1"; shift; if "$@"; then ok; else bad "$what"; fi; }
job() { awk -v j="  $2:" '$0 == j { on = 1; print; next } on && /^  [a-z][a-z-]*:$/ { exit } on { print }' "$1"; }
has() { [[ "$1" == *"$2"* ]]; }
lacks() { [[ "$1" != *"$2"* ]]; }

# step_run <workflow> <job> <step name>: the run: block of a named step.
step_run() {
    job "$1" "$2" | awk -v n="      - name: $3" '
        $0 == n { on = 1; next }
        on && /^      - / { exit }
        on && /^        run:/ { run = 1; sub(/^        run: *\|?/, ""); if ($0 != "") print; next }
        on && run { print }
    ' | sed 's/^          //'
}

for step in "Build" "Package"; do
    a="$(step_run "$real" build "$step")"
    b="$(step_run "$rehearsal" build "$step")"
    check "release.yml has no '$step' step to compare" test -n "$a"
    # The rehearsal reads the version from the same place under another step id.
    b="${b//steps.version/needs.verify}"
    check "the rehearsal's build '$step' step differs from release.yml" test "$a" = "$b"
done

a="$(step_run "$real" checksums Checksums)"
b="$(step_run "$rehearsal" checksums Checksums)"
check "release.yml has no Checksums step to compare" test -n "$a"
check "the rehearsal's Checksums step differs from release.yml" test "$a" = "$b"

targets() { job "$1" "$2" | grep -o 'target: [a-z0-9_-]*' | sort -u | tr '\n' ' '; }
check "the rehearsal builds different targets than release.yml" test "$(targets "$real" build)" = "$(targets "$rehearsal" build)"
check "the rehearsal smokes different targets than release.yml" test "$(targets "$real" smoke)" = "$(targets "$rehearsal" smoke)"

# Every pinned action in the rehearsal is pinned to the same commit release.yml uses.
while read -r use; do
    action="${use%%@*}"
    grep -q "uses: ${action}@" "$real" || { bad "$action is used by the rehearsal but not by release.yml"; continue; }
    if grep -qF "uses: $use" "$real"; then ok; else bad "$action is pinned differently in the rehearsal and in release.yml"; fi
done < <(grep -oE 'uses: [A-Za-z0-9_./-]+@[0-9a-f]{40}' "$rehearsal" | sed 's/^uses: //' | sort -u)

# It cannot publish.
check "the rehearsal has a publish job" lacks "$(grep -E '^  [a-z-]+:$' "$rehearsal")" "publish:"
check "the rehearsal can write repository contents" lacks "$(grep -v '^ *#' "$rehearsal")" "contents: write"
check "the rehearsal creates a release" lacks "$(grep -v '^ *#' "$rehearsal")" "gh release create"
check "the rehearsal pushes a tag" lacks "$(grep -v '^ *#' "$rehearsal")" "git tag"
check "the rehearsal uses an environment" lacks "$(cat "$rehearsal")" "environment:"
check "the rehearsal runs on pull_request_target" lacks "$(cat "$rehearsal")" "pull_request_target"
check "the rehearsal has workflow-level permissions" grep -qx 'permissions: {}' "$rehearsal"

# Signing privilege lives only in the attest job, and nowhere in the smoke or verify jobs.
for p in 'id-token: write' 'attestations: write' 'artifact-metadata: write'; do
    check "$p must appear exactly once, in the attest job" test "$(grep -c "$p" "$rehearsal")" -eq 1 -a "$(job "$rehearsal" attest | grep -c "$p")" -eq 1
done

# Provenance is verified before anything is run, and the rehearsal never signs from release.yml's identity.
needs() { local l; l="$(job "$rehearsal" "$1" | grep -E '^    needs:' | head -n 1)"; [[ "$l" =~ (\[|,|[[:space:]])$2(\]|,|[[:space:]]|$) ]]; }
check "attest does not need checksums" needs attest checksums
check "verify-attestation does not need attest" needs verify-attestation attest
check "smoke does not need verify-attestation" needs smoke verify-attestation
check "the rehearsal does not pin its own signing workflow" has "$(job "$rehearsal" verify-attestation)" 'release-rehearsal.yml'
check "the rehearsal does not deny self-hosted runners" has "$(job "$rehearsal" verify-attestation)" '--deny-self-hosted-runners'

# The rehearsal must not weaken the real installer: no pin may be a variable.
install=scripts/action/install.sh
# shellcheck disable=SC2016 # literal script text
check "install.sh no longer pins release.yml" has "$(cat "$install")" '--signer-workflow "$repo/.github/workflows/release.yml"'
# shellcheck disable=SC2016 # literal script text
check "install.sh no longer pins the tag ref" has "$(cat "$install")" '--source-ref "refs/tags/v$version"'
check "install.sh no longer denies self-hosted runners" has "$(cat "$install")" '--deny-self-hosted-runners'
check "rehearsal-smoke.sh does not call the real install.sh" has "$(cat scripts/rehearsal-smoke.sh)" 'action/install.sh'
check "rehearsal-smoke.sh passes pin overrides to install.sh" lacks "$(cat scripts/rehearsal-smoke.sh)" 'PRISK_SIGNER'

finish
