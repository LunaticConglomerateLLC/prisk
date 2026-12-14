#!/usr/bin/env bash
#
# Checks the pinned tool projects under tools/: every direct npm dependency is an
# exact version, every locked package carries an integrity hash, no lockfile
# records where a package was fetched from (that is a machine-level setting, not
# something to commit), and every Python requirement is pinned with a hash.
#
#   scripts/check-tools.sh [tools-directory]

set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1
dir="${1:-tools}"
status=0

for lock in "$dir"/*/package-lock.json; do
    [ -e "$lock" ] || continue
    project="$(dirname "$lock")"
    python3 - "$project" <<'PY' || status=1
import json, re, sys
project = sys.argv[1]
errors = []
package = json.load(open(project + "/package.json"))
for name, spec in {**package.get("dependencies", {}), **package.get("devDependencies", {})}.items():
    if not re.fullmatch(r"\d+\.\d+\.\d+", spec):
        errors.append(f"{name} is not pinned to an exact version: {spec}")
lock = json.load(open(project + "/package-lock.json"))
for path, entry in lock["packages"].items():
    if not path:
        continue
    if "resolved" in entry:
        errors.append(f"{path} records a download location")
    if "integrity" not in entry and not entry.get("link"):
        errors.append(f"{path} has no integrity hash")
if not open(project + "/.npmrc").read().count("ignore-scripts=true"):
    errors.append(".npmrc must set ignore-scripts=true")
for error in errors:
    print(f"✖ {project}: {error}", file=sys.stderr)
sys.exit(1 if errors else 0)
PY
done

for req in "$dir"/*/requirements.txt; do
    [ -e "$req" ] || continue
    python3 - "$req" <<'PY' || status=1
import re, sys
text = open(sys.argv[1]).read().replace("\\\n", " ")
errors = []
for line in text.splitlines():
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    if line.startswith("-"):
        errors.append(f"option line: {line[:60]}")
    elif not re.match(r"^[A-Za-z0-9_.-]+==[^\s;]+(\s*;[^#]*)?\s+--hash=sha256:[0-9a-f]{64}", line):
        errors.append(f"not pinned with a hash: {line[:60]}")
for error in errors:
    print(f"✖ {sys.argv[1]}: {error}", file=sys.stderr)
sys.exit(1 if errors else 0)
PY
done

[ "$status" -eq 0 ] && echo "✔ pinned tools in $dir passed"
exit "$status"
