#!/usr/bin/env bash
#
# Validates the Cloudflare Workers deployment configuration without deploying:
# builds the site and runs `wrangler deploy --dry-run`, then asserts the built
# site is what wrangler.jsonc expects. Performs no network writes and needs no
# credentials.
#
#   scripts/check-docs-deploy.sh

set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

version="$(tr -d '[:space:]' < docs/wrangler-version.txt)"
[ -n "$version" ] || { echo "✖ docs/wrangler-version.txt is empty" >&2; exit 1; }

mkdocs="mkdocs"
[ -x .venv/bin/mkdocs ] && mkdocs=".venv/bin/mkdocs"

rm -rf site
"$mkdocs" build --strict --quiet --site-dir site || exit 1

for required in site/index.html site/404.html site/sitemap.xml; do
    [ -s "$required" ] || { echo "✖ $required is missing from the built site" >&2; exit 1; }
done
if [ -e site/requirements.txt ] || [ -d site/examples ]; then
    echo "✖ non-documentation files were published into the site" >&2
    exit 1
fi

outdir="$(mktemp -d)"
trap 'rm -rf "$outdir"' EXIT
WRANGLER_SEND_METRICS=false WRANGLER_HIDE_BANNER=true \
    npx --yes "wrangler@$version" deploy --dry-run --outdir "$outdir" || exit 1

echo "✔ wrangler $version accepts wrangler.jsonc (dry run, nothing deployed)"
