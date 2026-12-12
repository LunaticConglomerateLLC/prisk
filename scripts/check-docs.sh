#!/usr/bin/env bash
#
# Documentation gate: strict MkDocs build, offline link check of the built site
# and execution of the documented examples against a freshly built binary.
#
#   scripts/check-docs.sh

set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1
status=0

mkdocs="mkdocs"
[ -x .venv/bin/mkdocs ] && mkdocs=".venv/bin/mkdocs"
command -v "$mkdocs" >/dev/null 2>&1 || { echo "✖ mkdocs not found (run: mise run setup)" >&2; exit 1; }

site="$(mktemp -d)"
trap 'rm -rf "$site"' EXIT

"$mkdocs" build --strict --quiet --site-dir "$site/prisk" || status=1

# Internal links in the rendered site. External links are not fetched: the
# gate must work offline and must not depend on third-party uptime.
if command -v lychee >/dev/null 2>&1; then
    lychee --offline --no-progress --include-fragments --index-files index.html --root-dir "$site" "$site" || status=1
else
    echo "✖ lychee not found (run: mise run setup)" >&2
    status=1
fi

cargo build --quiet --release -p prisk-cli || status=1
bin_dir="$PWD/target/release"
for example in docs/examples/*.sh; do
    expected="${example%.sh}.txt"
    PATH="$bin_dir:$PATH" scripts/check-example.sh "$example" "$expected" || status=1
done

exit "$status"
