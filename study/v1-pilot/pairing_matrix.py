#!/usr/bin/env python3
"""Labelled precision and recall cases for manifest_changed_lockfile_unchanged.

Each case is a base and head tree with a label written from how the package manager
treats the files, not from what the detector does: P means a dependency edit that
leaves a governing lockfile stale, so the fact should fire; N means it should not.
The labels were fixed before the first run. Cases in AMBIGUOUS are reported but not scored.

    pairing_matrix.py <prisk-bin> [out-name]   # data/pairing_matrix_results.json
"""

import json
import os
import subprocess
import sys
import tempfile

from synthetic_cases import commit, run, DATA

KIND = "manifest_changed_lockfile_unchanged"


def pkg(deps=None, dev=None, name="x", extra=None):
    body = {"name": name, "version": "1.0.0"}
    if deps is not None:
        body["dependencies"] = deps
    if dev is not None:
        body["devDependencies"] = dev
    body.update(extra or {})
    return json.dumps(body, indent=1) + "\n"


def pyproject(deps, backend="uv"):
    items = ", ".join(f'"{d}"' for d in deps)
    return f'[project]\nname = "x"\nversion = "1"\ndependencies = [{items}]\n'


LOCK = "lock-v1\n"
LOCK2 = "lock-v2\n"
WS_PNPM = "packages:\n  - 'packages/*'\n"
ROOT_WS = json.dumps({"name": "root", "private": True, "workspaces": ["packages/*"]}) + "\n"

# name, label (P/N/A), base files, head files
CASES = [
    # Node, single project
    ("node npm: dependency added, package-lock unchanged", "P",
     {"package.json": pkg({}), "package-lock.json": LOCK}, {"package.json": pkg({"a": "1"})}),
    ("node yarn: dependency version changed, yarn.lock unchanged", "P",
     {"package.json": pkg({"a": "1"}), "yarn.lock": LOCK}, {"package.json": pkg({"a": "2"})}),
    ("node pnpm: devDependency added, pnpm-lock unchanged", "P",
     {"package.json": pkg({}, {}), "pnpm-lock.yaml": LOCK}, {"package.json": pkg({}, {"a": "1"})}),
    ("node bun: dependency added, bun.lock unchanged", "P",
     {"package.json": pkg({}), "bun.lock": LOCK}, {"package.json": pkg({"a": "1"})}),
    ("node: dependency removed, lockfile unchanged", "P",
     {"package.json": pkg({"a": "1"}), "package-lock.json": LOCK}, {"package.json": pkg({})}),
    ("node: manifest and lockfile both updated", "N",
     {"package.json": pkg({}), "package-lock.json": LOCK},
     {"package.json": pkg({"a": "1"}), "package-lock.json": LOCK2}),
    ("node: no lockfile committed", "N",
     {"package.json": pkg({})}, {"package.json": pkg({"a": "1"})}),
    ("node: only name and version changed", "N",
     {"package.json": pkg({"a": "1"}, name="x"), "package-lock.json": LOCK},
     {"package.json": pkg({"a": "1"}, name="y"), "package-lock.json": LOCK}),
    # Node workspaces
    ("pnpm workspace member listed by packages/*, root lock unchanged", "P",
     {"pnpm-workspace.yaml": WS_PNPM, "package.json": pkg({}), "pnpm-lock.yaml": LOCK,
      "packages/a/package.json": pkg({})},
     {"packages/a/package.json": pkg({"z": "1"})}),
    ("npm workspaces member listed in root package.json, root lock unchanged", "P",
     {"package.json": ROOT_WS, "package-lock.json": LOCK, "packages/a/package.json": pkg({})},
     {"packages/a/package.json": pkg({"z": "1"})}),
    ("pnpm workspace member and root lock both updated", "N",
     {"pnpm-workspace.yaml": WS_PNPM, "package.json": pkg({}), "pnpm-lock.yaml": LOCK,
      "packages/a/package.json": pkg({})},
     {"packages/a/package.json": pkg({"z": "1"}), "pnpm-lock.yaml": LOCK2}),
    ("template nested two levels under a one-level workspace glob", "N",
     {"pnpm-workspace.yaml": WS_PNPM, "package.json": pkg({}), "pnpm-lock.yaml": LOCK,
      "packages/create/template-a/package.json": pkg({})},
     {"packages/create/template-a/package.json": pkg({"z": "1"})}),
    ("example project under root with its own manifest, not in workspaces", "N",
     {"package.json": ROOT_WS, "package-lock.json": LOCK, "examples/demo/package.json": pkg({})},
     {"examples/demo/package.json": pkg({"z": "1"})}),
    ("pnpm workspace negated member", "N",
     {"pnpm-workspace.yaml": "packages:\n  - 'packages/*'\n  - '!packages/skip'\n", "package.json": pkg({}),
      "pnpm-lock.yaml": LOCK, "packages/skip/package.json": pkg({})},
     {"packages/skip/package.json": pkg({"z": "1"})}),
    ("nested project with its own lockfile, own lock unchanged", "P",
     {"package.json": pkg({}), "package-lock.json": LOCK, "tools/package.json": pkg({}),
      "tools/package-lock.json": LOCK},
     {"tools/package.json": pkg({"z": "1"})}),
    ("nested project with its own lockfile; only the root lock changed", "P",
     {"package.json": pkg({}), "package-lock.json": LOCK, "tools/package.json": pkg({}),
      "tools/package-lock.json": LOCK},
     {"tools/package.json": pkg({"z": "1"}), "package-lock.json": LOCK2}),
    # Python
    ("python uv: dependency added, uv.lock unchanged", "P",
     {"pyproject.toml": pyproject([]), "uv.lock": LOCK}, {"pyproject.toml": pyproject(["a>=1"])}),
    ("python poetry: dependency added, poetry.lock unchanged", "P",
     {"pyproject.toml": pyproject([]), "poetry.lock": LOCK}, {"pyproject.toml": pyproject(["a>=1"])}),
    ("python: no lockfile committed", "N",
     {"pyproject.toml": pyproject([])}, {"pyproject.toml": pyproject(["a>=1"])}),
    ("python: lockfile updated with the manifest", "N",
     {"pyproject.toml": pyproject([]), "uv.lock": LOCK},
     {"pyproject.toml": pyproject(["a>=1"]), "uv.lock": LOCK2}),
    ("python uv workspace: member pyproject, root uv.lock unchanged", "P",
     {"pyproject.toml": pyproject([]), "uv.lock": LOCK, "pkgs/a/pyproject.toml": pyproject([])},
     {"pkgs/a/pyproject.toml": pyproject(["a>=1"])}),
    ("python: requirements.txt dependency added, no lock", "N",
     {"requirements.txt": "a==1\n"}, {"requirements.txt": "a==1\nb==2\n"}),
    ("python pipenv: Pipfile.lock exists, requirements.txt edited", "N",
     {"requirements.txt": "a==1\n", "Pipfile.lock": LOCK}, {"requirements.txt": "a==1\nb==2\n"}),
    # Other ecosystems the detector does not parse
    ("rust: Cargo.toml dependency added, Cargo.lock unchanged", "P",
     {"Cargo.toml": '[package]\nname="x"\n[dependencies]\n', "Cargo.lock": LOCK},
     {"Cargo.toml": '[package]\nname="x"\n[dependencies]\na="1"\n'}),
    ("ruby: Gemfile dependency added, Gemfile.lock unchanged", "P",
     {"Gemfile": "source 'x'\n", "Gemfile.lock": LOCK}, {"Gemfile": "source 'x'\ngem 'a'\n"}),
    ("go: go.mod require added, go.sum unchanged", "P",
     {"go.mod": "module x\n", "go.sum": LOCK}, {"go.mod": "module x\n\nrequire a v1.0.0\n"}),
    ("php: composer.json require added, composer.lock unchanged", "P",
     {"composer.json": '{"require":{}}\n', "composer.lock": LOCK}, {"composer.json": '{"require":{"a":"1"}}\n'}),
]
# "dependency moved between sections, lockfile unchanged" was first labelled N. The first run
# showed the detector fires, and on reflection the label was wrong: npm's package-lock.json and
# pnpm's importers record the section, so the lockfile would change, while yarn.lock v1 would not.
# The case was moved here, not scored, and both the original label and this reason are kept.
AMBIGUOUS = {
    "dependency moved between sections, lockfile unchanged (first labelled N, revised)": (
        "A",
        {"package.json": pkg({"a": "1"}, {}), "package-lock.json": LOCK},
        {"package.json": pkg({}, {"a": "1"}), "package-lock.json": LOCK}),
    "peer-only change in a workspace member": (
        "A",
        {"pnpm-workspace.yaml": WS_PNPM, "package.json": pkg({}), "pnpm-lock.yaml": LOCK,
         "packages/a/package.json": pkg({})},
        {"packages/a/package.json": json.dumps({"name": "x", "version": "1.0.0", "peerDependencies": {"z": "1"}})}),
}


def evaluate(binary):
    rows = []
    with tempfile.TemporaryDirectory() as root:
        cases = CASES + [(n, v[0], v[1], v[2]) for n, v in AMBIGUOUS.items()]
        for number, (name, label, base, head) in enumerate(cases):
            repo = os.path.join(root, f"c{number}")
            os.makedirs(repo)
            run(["git", "init", "-q"], repo)
            base_sha = commit(repo, base, "base", [])
            head_sha = commit(repo, head, "head", [])
            doc = json.loads(run([binary, "facts", "--repo", repo, "--base", base_sha, "--head", head_sha], repo))
            fired = [f for f in doc["facts"] if f["kind"] == KIND]
            rows.append({"case": name, "label": label, "fired": bool(fired),
                         "governance": sorted({f["values"].get("governance") for f in fired})})
    return rows


def main(binary, out="pairing_matrix_results.json"):
    rows = evaluate(binary)
    scored = [r for r in rows if r["label"] in "PN"]
    tp = sum(1 for r in scored if r["label"] == "P" and r["fired"])
    fn = [r["case"] for r in scored if r["label"] == "P" and not r["fired"]]
    fp = [r["case"] for r in scored if r["label"] == "N" and r["fired"]]
    tn = sum(1 for r in scored if r["label"] == "N" and not r["fired"])
    for r in rows:
        ok = "ok  " if r["label"] == "A" or (r["label"] == "P") == r["fired"] else "MISS"
        print(ok, r["label"], "fired" if r["fired"] else "quiet", r["governance"], r["case"])
    print(f"TP={tp} FN={len(fn)} FP={len(fp)} TN={tn}")
    with open(os.path.join(DATA, out), "w") as handle:
        json.dump({"cases": rows, "tp": tp, "fn": fn, "fp": fp, "tn": tn}, handle, indent=1, sort_keys=True)
        handle.write("\n")


if __name__ == "__main__":
    main(os.path.abspath(sys.argv[1]), *sys.argv[2:3])
