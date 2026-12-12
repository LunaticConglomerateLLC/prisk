#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

# Release Please must bump every place that carries the workspace version, or
# `cargo build --locked` fails on the release commit.
if python3 -c 'import json;json.load(open("release-please-config.json"));json.load(open(".release-please-manifest.json"))' 2>/dev/null; then ok; else bad "release-please JSON is invalid"; fi
if grep -q 'x-release-please-version' Cargo.toml; then ok; else bad "Cargo.toml has no x-release-please-version marker"; fi

for crate in $(grep -A1 '^name = "prisk' Cargo.lock | grep '^name' | cut -d'"' -f2); do
    if grep -q "@.name=='$crate'" release-please-config.json; then ok; else bad "$crate is not bumped in Cargo.lock"; fi
done

manifest="$(python3 -c 'import json;print(json.load(open(".release-please-manifest.json"))["."])')"
declared="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
lock="$(grep -A1 '^name = "prisk-cli"' Cargo.lock | grep version | cut -d'"' -f2)"
if [ "$manifest" = "$declared" ] && [ "$declared" = "$lock" ] && [ "$declared" = "$(tr -d '[:space:]' < version.txt)" ]; then ok; else bad "version sources disagree: manifest=$manifest Cargo.toml=$declared lock=$lock version.txt=$(cat version.txt)"; fi

finish
