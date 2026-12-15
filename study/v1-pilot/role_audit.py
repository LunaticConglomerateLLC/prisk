#!/usr/bin/env python3
"""Role-accuracy audit (acceptance criterion A4).

Samples files from the pilot, classifies them with the built `prisk`, and scores the classification against an
independent, blind adjudication.

    role_audit.py <population> sample                 # read-only GitHub API; data/role_audit_<population>_sample.json
    role_audit.py <population> classify <prisk-bin>   # data/role_audit_<population>_prisk.json
    role_audit.py <population> blind                  # data/role_audit_<population>_blind.json (paths only, shuffled)
    role_audit.py <population> score                  # compares with data/role_audit_<population>_adjudication.json

Populations:
  tree   files in the default-branch trees of the ten pilot repositories (exploratory; over-represents
         fixture directories because a tree is not weighted by how often files change)
  pilot  files changed by the 300 merged-head pull requests of the pilot (the A4 population)
  holdout  a second, disjoint sample of the same population as `pilot`, drawn with a different seed after the
         rules were revised in response to the `pilot` result. Its labels are produced before the revised
         rules are run on it, and nothing in the rules may be changed in response to it.

The adjudicator never sees prisk's answers. Sampling is deterministic: files are
ranked by sha256("prisk-v1-role-audit/<repo>/<path>") and the first PER_REPO are
taken. Classification is by path only, so every file is added with the same dummy
content; binary files are therefore audited by path, not by content.
"""

import hashlib
import json
import math
import os
import subprocess
import sys
import tempfile

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")
REPOS = [
    "vitejs/vite", "prettier/prettier", "pytest-dev/pytest", "fastapi/fastapi",
    "caddyserver/caddy", "prometheus/prometheus", "astral-sh/ruff",
    "spring-projects/spring-boot", "rails/rails", "laravel/framework",
]
PER_REPO = 30
SAMPLE_SIZE = 300
ROLES = ["vendored", "generated", "lockfile", "ci", "test", "manifest", "docs", "binary", "code", "data", "other"]


def key_of(row):
    return f"{row['repo']}:{row['pr']}:{row['path']}" if "pr" in row else f"{row['repo']}:{row['path']}"


def rank_key(repo, path):
    return hashlib.sha256(f"prisk-v1-role-audit/{repo}/{path}".encode()).hexdigest()


def gh_json(endpoint):
    out = subprocess.run(["gh", "api", endpoint], check=True, capture_output=True)
    return json.loads(out.stdout)


def pilot_rows():
    prs = []
    with open(os.path.join(DATA, "features.jsonl")) as handle:
        for line in handle:
            row = json.loads(line)
            if row["revision"] == "merged_head":
                prs.append((row["repo"], row["number"]))
    rows = []
    for repo, number in sorted(prs):
        files = subprocess.run(
            ["gh", "api", "--paginate", f"repos/{repo}/pulls/{number}/files?per_page=100", "--jq", ".[].filename"],
            check=True, capture_output=True,
        ).stdout.decode().splitlines()
        rows.extend({"repo": repo, "pr": number, "path": p} for p in files)
    return rows, len(prs)


def sample_pilot():
    rows, prs = pilot_rows()
    rows.sort(key=lambda r: rank_key(r["repo"], f"{r['pr']}/{r['path']}"))
    write("role_audit_pilot_sample.json", {"seed": "prisk-v1-role-audit", "population_files": len(rows),
                                           "population_prs": prs, "files": rows[:SAMPLE_SIZE]})


HOLDOUT_SEED = "prisk-v1-role-audit-holdout"


def sample_holdout():
    rows, prs = pilot_rows()
    used = {key_of(r) for r in read("role_audit_pilot_sample.json")["files"]}
    pool = [r for r in rows if key_of(r) not in used]
    pool.sort(key=lambda r: hashlib.sha256(f"{HOLDOUT_SEED}/{r['repo']}/{r['pr']}/{r['path']}".encode()).hexdigest())
    write("role_audit_holdout_sample.json", {"seed": HOLDOUT_SEED, "population_files": len(rows),
                                             "population_prs": prs, "excluded_development_files": len(used),
                                             "files": pool[:SAMPLE_SIZE]})


def sample_tree():
    rows, meta = [], []
    for repo in REPOS:
        info = gh_json(f"repos/{repo}")
        branch = info["default_branch"]
        tree = gh_json(f"repos/{repo}/git/trees/{branch}?recursive=1")
        blobs = sorted(e["path"] for e in tree["tree"] if e["type"] == "blob")
        meta.append({"repo": repo, "commit_tree_sha": tree["sha"], "branch": branch,
                     "blobs": len(blobs), "truncated": tree.get("truncated", False)})
        for path in sorted(blobs, key=lambda p: rank_key(repo, p))[:PER_REPO]:
            rows.append({"repo": repo, "path": path})
    write("role_audit_tree_sample.json", {"seed": "prisk-v1-role-audit", "per_repo": PER_REPO, "repos": meta, "files": rows})


def write(name, value):
    with open(os.path.join(DATA, name), "w") as handle:
        json.dump(value, handle, indent=1, sort_keys=True, ensure_ascii=False)
        handle.write("\n")


def read(name):
    with open(os.path.join(DATA, name)) as handle:
        return json.load(handle)


def classify(name, binary):
    files = read(f"role_audit_{name}_sample.json")["files"]
    env = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_SYSTEM": os.devnull,
           "GIT_AUTHOR_NAME": "a", "GIT_AUTHOR_EMAIL": "a@example.invalid",
           "GIT_COMMITTER_NAME": "a", "GIT_COMMITTER_EMAIL": "a@example.invalid"}
    result = {}
    with tempfile.TemporaryDirectory() as tmp:
        def git(*args):
            subprocess.run(["git", *args], cwd=tmp, env=env, check=True, capture_output=True)
        git("init", "--quiet", "--initial-branch=main")
        git("commit", "--quiet", "--allow-empty", "-m", "base")
        for index, row in enumerate(files):
            # One directory per sampled file keeps same-named files from colliding while
            # preserving the full path the rules see.
            path = os.path.join(tmp, f"r{index}", *row["path"].split("/"))
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w") as handle:
                handle.write("x\n")
        git("add", "-A")
        git("commit", "--quiet", "-m", "head")
        out = subprocess.run([binary, "facts", "--repo", tmp, "--base", "HEAD~1", "--head", "HEAD"],
                             check=True, capture_output=True).stdout
    ledger = {e["path"]: e["role"] for e in json.loads(out)["ledger"]}
    for index, row in enumerate(files):
        result[key_of(row)] = ledger[f"r{index}/{row['path']}"]
    write(f"role_audit_{name}_prisk.json", result)


def blind(name):
    files = read(f"role_audit_{name}_sample.json")["files"]
    ordered = sorted(files, key=lambda r: hashlib.sha256(f"shuffle/{key_of(r)}".encode()).hexdigest())
    write(f"role_audit_{name}_blind.json", [{"id": key_of(r), "repo": r["repo"], "path": r["path"]} for r in ordered])


def wilson(k, n, z=1.96):
    p = k / n
    denom = 1 + z * z / n
    centre = (p + z * z / (2 * n)) / denom
    half = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / denom
    return centre - half, centre + half


def score(name):
    mine = read(f"role_audit_{name}_prisk.json")
    theirs = read(f"role_audit_{name}_adjudication.json")
    assert set(mine) == set(theirs), "adjudication must cover exactly the sampled files"
    bad = sorted(k for k in mine if mine[k] != theirs[k])
    n, k = len(mine), len(mine) - len(bad)
    lo, hi = wilson(k, n)
    print(f"role accuracy: {k}/{n} = {100 * k / n:.1f}% (95% Wilson interval {100 * lo:.1f}-{100 * hi:.1f}%); threshold 95%")
    confusion = {}
    for key in bad:
        confusion.setdefault(f"{mine[key]} -> {theirs[key]}", []).append(key)
    for pair in sorted(confusion):
        print(f"  prisk {pair}: {len(confusion[pair])}")
        for key in confusion[pair]:
            print(f"      {key}")
    write(f"role_audit_{name}_results.json", {"n": n, "correct": k, "accuracy_permille": k * 1000 // n,
                                      "wilson95_lower_permille": int(lo * 1000), "wilson95_upper_permille": int(hi * 1000),
                                      "disagreements": {pair: sorted(v) for pair, v in confusion.items()}})
    return 0 if k * 100 >= 95 * n else 1


if __name__ == "__main__":
    name = sys.argv[1] if len(sys.argv) > 1 else ""
    cmd = sys.argv[2] if len(sys.argv) > 2 else ""
    if name not in ("tree", "pilot", "holdout"):
        sys.exit(__doc__)
    if cmd == "sample":
        {"tree": sample_tree, "pilot": sample_pilot, "holdout": sample_holdout}[name]()
    elif cmd == "classify":
        classify(name, os.path.abspath(sys.argv[3]))
    elif cmd == "blind":
        blind(name)
    elif cmd == "score":
        sys.exit(score(name))
    else:
        sys.exit(__doc__)
