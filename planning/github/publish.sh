#!/usr/bin/env bash
#
# Publishes the milestones, labels and issues rendered by generate.py to the
# configured GitHub repository. NOT part of the local build and never run by CI.
#
# Default is a dry run that only prints what would be created. A real run needs
# both --apply and PRISK_PUBLISH_AUTHORISED=yes, i.e. explicit maintainer
# authorisation for the first remote publication.
#
#   planning/github/publish.sh [--apply] [owner/repo]

set -euo pipefail
cd "$(dirname "$0")"
apply=0
[ "${1:-}" = "--apply" ] && { apply=1; shift; }
repo="${1:-}"

python3 generate.py >/dev/null

if [ "$apply" -eq 1 ]; then
    [ "${PRISK_PUBLISH_AUTHORISED:-}" = "yes" ] || { echo "✖ refusing: set PRISK_PUBLISH_AUTHORISED=yes after explicit approval" >&2; exit 1; }
    [ -n "$repo" ] || { echo "✖ pass owner/repo" >&2; exit 1; }
fi

run() {
    if [ "$apply" -eq 1 ]; then "$@"; else printf 'DRY RUN:'; printf ' %q' "$@"; echo; fi
}

for label in semver:none semver:patch semver:minor semver:major; do
    run gh label create "$label" --repo "${repo:-OWNER/REPO}" --force --color ededed
done

python3 - "$repo" <<'PY' | while IFS= read -r -d '' title && IFS= read -r -d '' desc; do
import json, sys
for m in json.load(open("out/milestones.json")):
    sys.stdout.write(m["title"] + "\0" + m["description"] + "\0")
PY
    run gh api "repos/${repo:-OWNER/REPO}/milestones" -f title="$title" -f description="$desc"
done

python3 - <<'PY' | while IFS= read -r -d '' title && IFS= read -r -d '' milestone && IFS= read -r -d '' labels && IFS= read -r -d '' body; do
import json, sys
for i in json.load(open("out/issues.json")):
    sys.stdout.write("\0".join([i["title"], i["milestone"], ",".join(i["labels"]), i["body"]]) + "\0")
PY
    run gh issue create --repo "${repo:-OWNER/REPO}" --title "$title" --milestone "$milestone" --label "$labels" --body "$body"
done
