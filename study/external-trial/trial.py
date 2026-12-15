#!/usr/bin/env python3
"""External trial: run the prisk CLI over real changesets of public repositories.

Read-only: the repositories are cloned once, never checked out differently,
never built, and a marker file proves nothing inside them was modified. Every
changeset is analysed twice and the outputs compared byte for byte.

    python trial.py --prisk PATH --repo NAME=DIR [--repo ...] --out results.json

Standard library only; Python 3.12.
"""

import argparse
import hashlib
import json
import os
import statistics
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

TIMING_RUNS = 3
RANGES = (10, 25, 50, 100, 250, 1000)
COMMITS = 50


def git(repo, *args):
    out = subprocess.run(
        ["git", "-C", str(repo), *args], check=True, capture_output=True, text=True
    )
    return out.stdout.strip()


def run_prisk(prisk, repo, base, head, fmt="json"):
    start = time.perf_counter()
    proc = subprocess.run(
        [str(prisk), "facts", "--repo", str(repo), "--base", base, "--head", head, "--format", fmt],
        capture_output=True,
    )
    return proc, time.perf_counter() - start


def changesets(repo, head):
    first_parent = git(repo, "rev-list", "--first-parent", f"--max-count={COMMITS}", head).split()
    # A first-parent commit is what one pull request added to the mainline,
    # whether it landed as a squash or as a merge commit (`^1` is the mainline).
    commits = [
        {"label": f"commit {c[:10]}", "kind": "commit", "base": f"{c}^1", "head": c}
        for c in first_parent
    ]
    total = int(git(repo, "rev-list", "--count", head))
    ranges = [
        {"label": f"last {n} first-parent commits", "kind": "range", "base": f"{head}~{n}", "head": head}
        for n in RANGES
        if n < total
    ]
    return commits + ranges


def analyse(prisk, repo, cs):
    first, t0 = run_prisk(prisk, repo, cs["base"], cs["head"])
    second, _ = run_prisk(prisk, repo, cs["base"], cs["head"])
    text, _ = run_prisk(prisk, repo, cs["base"], cs["head"], "text")
    times = [t0] + [run_prisk(prisk, repo, cs["base"], cs["head"])[1] for _ in range(TIMING_RUNS - 1)]
    row = {
        **cs,
        "exit_code": first.returncode,
        "deterministic": first.stdout == second.stdout and first.returncode == second.returncode,
        "text_exit_code": text.returncode,
        "stdout_sha256": hashlib.sha256(first.stdout).hexdigest(),
        "stdout_bytes": len(first.stdout),
        "stderr": first.stderr.decode(errors="replace")[:500],
        "seconds_median": round(statistics.median(times), 3),
        "seconds_max": round(max(times), 3),
    }
    if first.returncode != 0:
        return row, []
    doc = json.loads(first.stdout)
    ledger = doc["ledger"]
    summary = doc["summary"]
    row.update(
        files=summary["files"],
        gaps=summary["gaps"],
        dispositions={k: v for k, v in summary["dispositions"].items() if v},
        lines_by_role={k: v for k, v in summary["lines_by_role"].items() if v},
        production_code_permille=summary["production_code_permille"],
        facts=len(doc["facts"]),
        facts_by_detector=dict(Counter(f["detector"] for f in doc["facts"])),
        facts_by_kind=dict(Counter(f["kind"] for f in doc["facts"])),
        gap_reasons=dict(Counter(f"{e['disposition']}:{e['reason']}" for e in ledger if e["disposition"] not in ("analysed", "role_excluded", "inventory_only"))),
        text_lists_gaps=(b"not analysed (" in text.stdout) == (summary["gaps"] > 0),
    )
    paths = [
        {"path": e["path"], "role": e["role"], "language": e["language"], "disposition": e["disposition"], "status": e["status"]}
        for e in ledger
    ]
    return row, paths


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--prisk", required=True)
    ap.add_argument("--repo", action="append", required=True, help="NAME=DIR")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    results = {"prisk": subprocess.run([args.prisk, "--version"], capture_output=True, text=True).stdout.strip(), "repos": {}}
    marker = Path(args.out).with_suffix(".marker")
    marker.write_text("marker")
    time.sleep(1.1)

    for spec in args.repo:
        name, directory = spec.split("=", 1)
        repo = Path(directory)
        head = git(repo, "rev-parse", "HEAD")
        rows, seen = [], {}
        for cs in changesets(repo, head):
            row, paths = analyse(args.prisk, repo, cs)
            rows.append(row)
            for p in paths:
                seen.setdefault((p["path"], p["role"], p["language"], p["disposition"]), 0)
                seen[(p["path"], p["role"], p["language"], p["disposition"])] += 1
        modified = subprocess.run(
            ["find", str(repo), "-newer", str(marker), "-type", "f"], capture_output=True, text=True
        ).stdout.split()
        results["repos"][name] = {
            "head": head,
            "commits_in_history": int(git(repo, "rev-list", "--count", head)),
            "status_porcelain_empty": git(repo, "status", "--porcelain") == "",
            "files_modified_during_trial": len(modified),
            "changesets": rows,
            "distinct_paths": [
                {"path": k[0], "role": k[1], "language": k[2], "disposition": k[3], "changesets": v}
                for k, v in sorted(seen.items())
            ],
        }
    marker.unlink()
    Path(args.out).write_text(json.dumps(results, indent=1, sort_keys=True) + "\n")
    bad = [r for repo in results["repos"].values() for r in repo["changesets"] if r["exit_code"] not in (0, 5) or not r["deterministic"]]
    print(f"{sum(len(r['changesets']) for r in results['repos'].values())} changesets, {len(bad)} failures")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
