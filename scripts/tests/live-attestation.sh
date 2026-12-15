#!/usr/bin/env bash
#
# Live check of the attestation flags the Action relies on, against a release
# that is really attested: the GitHub CLI's. Needs network access and a
# GH_TOKEN. Not part of `mise run check`; run it by hand or in CI when the
# verification flags in scripts/action/install.sh change.
#
#   scripts/tests/live-attestation.sh
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

repo=cli/cli
workflow=cli/cli/.github/workflows/deployment.yml
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

tag="$(gh release view --repo "$repo" --json tagName -q .tagName)" || { echo "cannot reach $repo"; exit 1; }
gh release download "$tag" --repo "$repo" --pattern '*linux_amd64.tar.gz' --dir "$tmp" || exit 1
asset="$(find "$tmp" -name '*linux_amd64.tar.gz' | head -n 1)"
[ -f "$asset" ] || { echo "no asset"; exit 1; }

verify() { gh attestation verify "$1" --repo "$repo" --signer-workflow "$workflow" --source-ref "$2" --deny-self-hosted-runners >/dev/null 2>&1; }

if verify "$asset" refs/heads/trunk; then ok; else bad "a genuine release does not verify"; fi
if verify "$asset" "refs/tags/$tag"; then bad "a wrong source ref verifies"; else ok; fi
if gh attestation verify "$asset" --repo "$repo" --signer-workflow "other/repo/.github/workflows/x.yml" --source-ref refs/heads/trunk --deny-self-hosted-runners >/dev/null 2>&1; then bad "a wrong signer workflow verifies"; else ok; fi
if gh attestation verify "$asset" --repo "other/repo" --signer-workflow "$workflow" --source-ref refs/heads/trunk --deny-self-hosted-runners >/dev/null 2>&1; then bad "a wrong repository verifies"; else ok; fi
printf 'x' >> "$asset"
if verify "$asset" refs/heads/trunk; then bad "a tampered artifact verifies"; else ok; fi

finish
