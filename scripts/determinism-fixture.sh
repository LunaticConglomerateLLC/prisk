#!/usr/bin/env bash
#
# Builds a fixed repository (fixed identity, dates and content, no line-ending
# conversion) and writes the canonical facts for it to <outdir>/facts.json and
# <outdir>/facts.sha256. Every supported platform must produce identical bytes.
#
#   scripts/determinism-fixture.sh <prisk-binary> <outdir>

set -euo pipefail
bin="${1:?prisk binary}"
out="${2:?output directory}"
bin="$(cd "$(dirname "$bin")" && pwd)/$(basename "$bin")"
mkdir -p "$out"
out="$(cd "$out" && pwd)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_CONFIG_NOSYSTEM=1 \
    GIT_AUTHOR_NAME=Fixture GIT_AUTHOR_EMAIL=fixture@example.invalid \
    GIT_COMMITTER_NAME=Fixture GIT_COMMITTER_EMAIL=fixture@example.invalid \
    GIT_AUTHOR_DATE="2026-01-01T00:00:00Z" GIT_COMMITTER_DATE="2026-01-01T00:00:00Z"

cd "$work"
git init --quiet --initial-branch=main repo
cd repo
git config core.autocrlf false
git config core.filemode false
mkdir -p src tests docs .github/workflows

printf '{"dependencies":{"left-pad":"1.0.0"}}\n' > package.json
printf 'export function add(a, b) { return a + b; }\nexport class Box {}\n' > src/app.ts
printf 'expect(add(1, 2)).toBe(3);\nexpect(add(2, 2)).toBe(4);\n' > tests/app.test.ts
printf '# Notes\n\nOriginal text of the notes file, long enough to be detected as a rename.\nSecond line.\nThird line.\n' > docs/notes.md
printf 'obsolete\n' > old.txt
printf 'def grüße(name):\n    return name\n' > "ünï.py"
printf 'name: ci\non: push\n' > .github/workflows/ci.yml
printf 'package main\n' > main.go
printf '\000\001\002binary' > logo.png
git add . && git commit --quiet -m "base"

git switch --quiet -c feature
printf '{"dependencies":{"left-pad":"1.3.0"},"scripts":{"postinstall":"node setup.js"}}\n' > package.json
printf 'export function add(a, b, c = 0) { return a + b + c; }\n' > src/app.ts
printf 'expect(add(1, 2)).toBe(3);\n' > tests/app.test.ts
git mv docs/notes.md docs/notes-renamed.md
printf 'Appended line.\n' >> docs/notes-renamed.md
git rm --quiet old.txt
printf 'def grüße(name, polite=True):\n    return name\n' > "ünï.py"
printf 'name: ci\non: [push, pull_request]\n' > .github/workflows/ci.yml
printf 'package main\nfunc main() {}\n' > main.go
printf '\000\001\003binary' > logo.png
git add -A && git commit --quiet -m "change"

"$bin" facts --repo . --base main --head feature --format json > "$out/facts.json"
if command -v sha256sum >/dev/null 2>&1; then
    (cd "$out" && sha256sum facts.json > facts.sha256)
else
    (cd "$out" && shasum -a 256 facts.json > facts.sha256)
fi
