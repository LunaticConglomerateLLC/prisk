#!/usr/bin/env python3
"""Recall check for manifest_changed_lockfile_unchanged after manifest rules 3.

Runs a pre-change binary and the current binary over the strata frame of
firing_audit.py and lists every firing that the older rules raised and the
current ones do not, with the head tree's lockfiles, so that each lost firing
can be judged against the repository instead of against the detector.

    pairing_recall.py <clones-dir> <old-bin> <new-bin>   # data/pairing_recall_lost.json
"""

import json
import os
import subprocess
import sys

import firing_audit as fa

KIND = "manifest_changed_lockfile_unchanged"


def facts(binary, repo, base, head):
    done = subprocess.run([binary, "facts", "--repo", repo, "--base", base, "--head", head], capture_output=True)
    if done.returncode != 0:
        return None
    return json.loads(done.stdout)


def main(clones, old_bin, new_bin):
    lost, kept, frame = [], [], []
    for name in fa.REPOS:
        repo = os.path.join(clones, f"{name}.git")
        head = fa.git(repo, "rev-parse", "HEAD").strip()
        listing = fa.git(repo, "log", "--first-parent", f"-{fa.STRATA_COMMITS}", "--format=%H %P", head).strip().splitlines()
        candidates = [tuple(line.split()) for line in listing if len(line.split()) == 2]
        candidates.sort(key=lambda c: fa.rank("strata", name, c[0]))
        analysed = 0
        for commit, parent in candidates:
            if analysed >= fa.STRATA_PER_REPO:
                break
            numstat = fa.git(repo, "diff", "--numstat", parent, commit).splitlines()
            if not 0 < len(numstat) <= fa.MAX_FILES:
                continue
            new = facts(new_bin, repo, parent, commit)
            if new is None:
                continue
            analysed += 1
            old = facts(old_bin, repo, parent, commit)
            if old is None:
                continue
            fresh = {f["id"].split(":", 1)[1] for f in new["facts"] if f["kind"] == KIND}
            for fact in old["facts"]:
                if fact["kind"] != KIND:
                    continue
                row = {"repo": name, "base": parent, "head": commit, "path": fact["path"], "subject": fact["subject"]}
                if fact["id"].split(":", 1)[1] in fresh:
                    kept.append(row)
                else:
                    tree = fa.git(repo, "ls-tree", "-r", "--name-only", commit).splitlines()
                    row["lockfiles_at_head"] = sorted(
                        p for p in tree if p.rsplit("/", 1)[-1].lower() in fa.PAIRING_NAMES)[:60]
                    lost.append(row)
        frame.append({"repo": name, "analysed": analysed})
    fa.write("pairing_recall_lost.json", {"frame": frame, "kept": kept, "lost": lost})
    print(len(kept), len(lost))


if __name__ == "__main__":
    main(*sys.argv[1:4])
