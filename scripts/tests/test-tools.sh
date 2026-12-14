#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT

make_good() {
    rm -rf "$root/tools" && mkdir -p "$root/tools/n" "$root/tools/p"
    echo '{"name":"n","dependencies":{"x":"1.2.3"}}' > "$root/tools/n/package.json"
    echo '{"packages":{"":{},"node_modules/x":{"version":"1.2.3","integrity":"sha512-abc"}}}' > "$root/tools/n/package-lock.json"
    echo 'ignore-scripts=true' > "$root/tools/n/.npmrc"
    printf 'foo==1.0 \\\n    --hash=sha256:%064d\n' 0 > "$root/tools/p/requirements.txt"
}
check() { scripts/check-tools.sh "$root/tools" >/dev/null 2>&1; }

make_good
if check; then ok; else bad "a well-formed tools directory was rejected"; fi

make_good; echo '{"name":"n","dependencies":{"x":"^1.2.3"}}' > "$root/tools/n/package.json"
if check; then bad "a ranged dependency was accepted"; else ok; fi

make_good; echo '{"packages":{"node_modules/x":{"version":"1.2.3"}}}' > "$root/tools/n/package-lock.json"
if check; then bad "a package without integrity was accepted"; else ok; fi

make_good; echo '{"packages":{"node_modules/x":{"version":"1","integrity":"sha512-a","resolved":"https://registry.invalid/x.tgz"}}}' > "$root/tools/n/package-lock.json"
if check; then bad "a recorded download location was accepted"; else ok; fi

make_good; : > "$root/tools/n/.npmrc"
if check; then bad "a project that runs lifecycle scripts was accepted"; else ok; fi

make_good; echo 'foo>=1.0' > "$root/tools/p/requirements.txt"
if check; then bad "an unpinned requirement was accepted"; else ok; fi

make_good; echo '--index-url https://example.invalid/simple' >> "$root/tools/p/requirements.txt"
if check; then bad "an index option was accepted"; else ok; fi

finish
