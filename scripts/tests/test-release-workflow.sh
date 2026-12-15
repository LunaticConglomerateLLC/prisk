#!/usr/bin/env bash
#
# Structural checks on the release workflow that actionlint and zizmor cannot
# make: the order of the provenance chain and where its privileges live.
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

wf=.github/workflows/release.yml

# job <name>: the text of one top-level job.
job() { awk -v j="  $1:" '$0 == j { on = 1; print; next } on && /^  [a-z][a-z-]*:$/ { exit } on { print }' "$wf"; }

attest="$(job attest)"
verify="$(job verify)"
verify_attestation="$(job verify-attestation)"
publish="$(job publish)"

# has <text> <fixed string>: true when the text contains the string.
has() { [[ "$1" == *"$2"* ]]; }

# check <description> <command...>: ok when the command succeeds.
check() { local what="$1"; shift; if "$@"; then ok; else bad "$what"; fi; }

only_in_attest() {
    [ "$(grep -c "$1" "$wf")" -eq 1 ] && has "$attest" "$1"
}
check "id-token: write must exist only in the attest job" only_in_attest 'id-token: write'
check "attestations: write must exist only in the attest job" only_in_attest 'attestations: write'
check "attest does not use a pinned actions/attest" grep -q 'actions/attest@[0-9a-f]\{40\}' <<<"$attest"
check "attest must cover every file in dist, including SHA256SUMS" has "$attest" 'subject-path: dist/*'

# needs <job> <dependency>: the job's needs line names the dependency.
needs() {
    local line
    line="$(job "$1" | grep -E '^    needs:' | head -n 1)"
    [[ "$line" =~ (\[|,|[[:space:]])$2(\]|,|[[:space:]]|$) ]]
}
check "attest does not need checksums" needs attest checksums
check "verify-attestation does not need attest" needs verify-attestation attest
check "smoke does not need verify-attestation" needs smoke verify-attestation
for dep in attest verify-attestation smoke checksums; do
    check "publish does not need $dep" needs publish "$dep"
done

# shellcheck disable=SC2016 # the strings are literal workflow text
check "the workflow does not require dispatch from the tag" has "$verify" 'GITHUB_REF" = "refs/tags/$TAG'
# shellcheck disable=SC2016
check "verify-attestation is not pinned to the tag" has "$verify_attestation" '--source-ref "refs/tags/$TAG"'
check "verify-attestation does not deny self-hosted runners" has "$verify_attestation" '--deny-self-hosted-runners'
check "verify-attestation does not pin the signing workflow" has "$verify_attestation" '--signer-workflow'
check "the attestation bundle is not published" has "$publish" 'release-attestation'

targets() { job "$1" | grep -o 'target: [a-z0-9_-]*' | sort -u | tr '\n' ' '; }
built="$(targets build)"
smoked="$(targets smoke)"
check "smoke does not run every built target: build=[$built] smoke=[$smoked]" test -n "$built" -a "$built" = "$smoked"

# The Action's target table must match what the release builds.
for t in ${built//target: /}; do
    check "the Action cannot install $t" grep -q "target=$t " scripts/action/install.sh
done

# docs.yml holds the Cloudflare credentials: it must run only from the tag, build and deploy alike.
docs=.github/workflows/docs.yml
# shellcheck disable=SC2016 # a literal shell fragment searched for in the workflow
check "docs.yml does not require dispatch from the tag in both jobs" test "$(grep -c 'GITHUB_REF" = "refs/tags/$TAG' "$docs")" -eq 2
check "docs.yml is triggered by anything but workflow_dispatch" test "$(grep -cE '^  (push|pull_request|schedule|workflow_run|release):' "$docs")" -eq 0
check "the Cloudflare secrets are used outside the deploy step" test "$(grep -c 'secrets\.' "$docs")" -eq 2

finish
