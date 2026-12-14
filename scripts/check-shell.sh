#!/usr/bin/env bash
# Lints every shell script in the repository with shellcheck.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1
shellcheck -x scripts/*.sh scripts/action/*.sh scripts/tests/*.sh .githooks/*
