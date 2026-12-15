#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# A throwaway repository with a frozen baseline directory.
mkrepo() {
    rm -rf "$tmp/r" && mkdir -p "$tmp/r/compat/v1"
    (
        cd "$tmp/r" || exit 1
        git init -q -b main . && git config user.email t@example.invalid && git config user.name t
        printf 'a\n' > compat/v1/a.json
        (cd compat/v1 && shasum -a 256 a.json > SHA256SUMS)
        git add . && git commit -q -m "feat: baseline"
    )
}
run() { (cd "$tmp/r" && PRISK_COMPAT_ONLY_FILES=1 "$OLDPWD/scripts/check-compat.sh" >/dev/null 2>&1); }

mkrepo
if run; then ok; else bad "pristine baseline fails"; fi

printf 'b\n' > "$tmp/r/compat/v1/a.json"
if run; then bad "edited baseline file passes"; else ok; fi

mkrepo; printf 'c\n' > "$tmp/r/compat/v1/extra.json"
if run; then bad "unlisted baseline file passes"; else ok; fi

mkrepo; rm "$tmp/r/compat/v1/a.json"
if run; then bad "missing baseline file passes"; else ok; fi

# After a release tag, the baseline may not differ from the tagged one.
mkrepo
git -C "$tmp/r" tag v1.0.0
printf 'b\n' > "$tmp/r/compat/v1/a.json"
(cd "$tmp/r/compat/v1" && shasum -a 256 a.json > SHA256SUMS)
if run; then bad "re-frozen baseline after a release tag passes"; else ok; fi
if (cd "$tmp/r" && PRISK_REFREEZE=1 PRISK_COMPAT_ONLY_FILES=1 "$OLDPWD/scripts/check-compat.sh" >/dev/null 2>&1); then ok; else bad "release process cannot re-freeze"; fi

finish
