#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

# check <expect: ok|reject> <description> <message>
check() {
    local expect="$1" name="$2" message="$3" status=0
    printf '%s' "$message" | scripts/check-commit-message.sh - >/dev/null 2>&1 || status=$?
    if [ "$expect" = ok ] && [ "$status" -eq 0 ]; then ok
    elif [ "$expect" = reject ] && [ "$status" -eq 1 ]; then ok
    else bad "$name (expected $expect, exit $status)"; fi
}

check ok     "plain feat" "feat: add facts command"
check ok     "scope" "fix(git): resolve merge base"
check ok     "scope with dash" "feat(prisk-core): add digest"
check ok     "fix type" "fix: handle empty diff"
check ok     "docs type" "docs: describe ledger"
check ok     "build type" "build: pin toolchain"
check ok     "ci type" "ci: add windows job"
check ok     "chore type" "chore: bump deps"
check ok     "perf type" "perf: avoid copy"
check ok     "refactor type" "refactor: split module"
check ok     "revert type" "revert: undo change"
check ok     "style type" "style: reformat"
check ok     "test type" "test: add golden"
check ok     "body after blank" $'feat: x\n\nbody text'
check ok     "breaking with footer" $'feat!: drop flag\n\nBREAKING CHANGE: --old removed'
check ok     "breaking hyphen footer" $'feat(cli)!: drop flag\n\nBREAKING-CHANGE: --old removed'
check ok     "merge commit exempt" "Merge branch 'a' into b"
check ok     "git revert exempt" 'Revert "feat: x"'
check ok     "comment lines stripped" $'feat: x\n# a comment'
check ok     "72 character header" "feat: $(printf 'a%.0s' $(seq 1 66))"
check reject "uppercase description" "feat: Add thing"
check reject "unknown type" "feature: add thing"
check reject "trailing full stop" "feat: add thing."
check reject "header too long" "feat: $(printf 'a%.0s' $(seq 1 67))"
check reject "missing colon space" "feat:add thing"
check reject "empty message" ""
check reject "no type" "add thing"
check reject "uppercase type" "Feat: add thing"
check reject "uppercase scope" "feat(Core): add thing"
check reject "empty scope" "feat(): add thing"
check reject "empty description" "feat: "
check reject "no blank line before body" $'feat: x\nbody'
check reject "bang without footer" "feat!: drop flag"
check reject "footer without bang" $'feat: drop flag\n\nBREAKING CHANGE: gone'
check reject "space before colon" "feat : add thing"

finish
