#!/usr/bin/env python3
"""Natural-precision audit of detector firings (acceptance criterion A3, part 2).

Runs the built `prisk` over single-parent commits of three public repositories and
audits a random sample of the facts that fire, against the diff, by independent
blind adjudication.

    firing_audit.py sample <clones-dir> <prisk-bin>   # data/firing_audit_sheet.json
    firing_audit.py score                              # needs data/firing_audit_adjudication.json
    firing_audit.py strata <clones-dir> <prisk-bin>    # data/firing_audit_strata_sheet.json
    firing_audit.py strata-score                       # needs data/firing_audit_strata_adjudication.json

`strata` is the supplement to the uniform sample: the uniform sample drew no firing of four detector groups
(export_added, execution_surface_touched, dependency pairing and install scripts, test weakening) because they
are rare. `strata` draws from a larger frame (the last STRATA_COMMITS first-parent commits of each repository,
every single-parent commit that changes at most MAX_FILES files, ranked by hash, first STRATA_PER_REPO
analysed) and samples STRATUM_SAMPLE firings per group by seeded hash rank, plus every firing of a kind that
fired at most RARE_KIND times. The groups are audited
separately; the results are not pooled with the uniform sample.

<clones-dir> holds bare clones `pytest.git`, `fastapi.git`, `vite.git`, made with
`git clone --bare`. Candidate commits are the last COMMITS first-parent commits of
the default branch that have exactly one parent and change at most 40 files; they are
ranked by sha256("prisk-v1-firing-audit/<repo>/<commit>") and the first PER_REPO are
analysed. Firings are ranked by sha256("prisk-v1-firing-audit/<repo>/<commit>/<fact id>");
the first SAMPLE are audited. Pure `*_touched` and `*_unchanged` facts are excluded
because they restate the ledger and cannot be wrong independently.
"""

import hashlib
import json
import math
import os
import subprocess
import sys

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")
REPOS = ["pytest", "fastapi", "vite"]
COMMITS = 600
PER_REPO = 40
SAMPLE = 50
MAX_FILES = 40
DIFF_LINES = 4000
SNIPPET_LINES = 60


def rank(*parts):
    return hashlib.sha256(("prisk-v1-firing-audit/" + "/".join(parts)).encode()).hexdigest()


def git(repo, *args):
    return subprocess.run(["git", "--git-dir", repo, *args], check=True, capture_output=True).stdout.decode(errors="replace")


def write(name, value):
    with open(os.path.join(DATA, name), "w") as handle:
        json.dump(value, handle, indent=1, sort_keys=True, ensure_ascii=False)
        handle.write("\n")


def read(name):
    with open(os.path.join(DATA, name)) as handle:
        return json.load(handle)


def sample(clones, binary):
    firings, provenance = [], []
    for name in REPOS:
        repo = os.path.join(clones, f"{name}.git")
        head = git(repo, "rev-parse", "HEAD").strip()
        listing = git(repo, "log", "--first-parent", f"-{COMMITS}", "--format=%H %P", head).strip().splitlines()
        candidates = []
        for line in listing:
            parts = line.split()
            if len(parts) == 2:
                candidates.append((parts[0], parts[1]))
        candidates.sort(key=lambda c: rank(name, c[0]))
        analysed = 0
        for commit, parent in candidates:
            if analysed >= PER_REPO:
                break
            numstat = git(repo, "diff", "--numstat", parent, commit).splitlines()
            if not 0 < len(numstat) <= MAX_FILES:
                continue
            done = subprocess.run([binary, "facts", "--repo", repo, "--base", parent, "--head", commit],
                                  capture_output=True)
            if done.returncode != 0:
                continue
            analysed += 1
            document = json.loads(done.stdout)
            old_paths = {row["path"]: row["old_path"] for row in document["ledger"] if row.get("old_path")}
            for fact in document["facts"]:
                fact_old_path = old_paths.get(fact["path"])
                if fact["kind"].endswith(("_touched", "_unchanged")):
                    continue
                firings.append({"repo": name, "base": parent, "head": commit, "fact": fact, "old_path": fact_old_path,
                                "rank": rank(name, commit, fact["id"])})
        provenance.append({"repo": name, "tip": head, "candidates": len(candidates), "analysed": analysed})
    firings.sort(key=lambda f: f["rank"])
    chosen = firings[:SAMPLE]
    sheet = []
    for f in chosen:
        repo = os.path.join(clones, f"{f['repo']}.git")
        paths = [f["fact"]["path"]] + ([f["old_path"]] if f["old_path"] else [])
        diff = git(repo, "diff", "-U3", "-M50%", "-C", f["base"], f["head"], "--", *paths).splitlines()
        item = {"id": f["rank"][:16], "repo": f["repo"], "base": f["base"], "head": f["head"],
                "fact": f["fact"], "compared_against": f["old_path"] or f["fact"]["path"],
                "diff": "\n".join(diff[:DIFF_LINES]), "diff_truncated": len(diff) > DIFF_LINES}
        for side, commit, path, span in (("base_definition", f["base"], f["old_path"] or f["fact"]["path"], f["fact"]["base_span"]),
                                         ("head_definition", f["head"], f["fact"]["path"], f["fact"]["head_span"])):
            if span:
                text = git(repo, "show", f"{commit}:{path}").splitlines()
                item[side] = {"path": path, "lines": span, "text": "\n".join(text[span[0] - 1:min(span[1], span[0] - 1 + SNIPPET_LINES)])}
        sheet.append(item)
    kinds = {}
    for f in firings:
        kinds[f["fact"]["kind"]] = kinds.get(f["fact"]["kind"], 0) + 1
    write("firing_audit_sheet.json", {"seed": "prisk-v1-firing-audit", "repos": provenance,
                                     "firings_total": len(firings), "kinds_total": kinds, "sheet": sheet})


STRATA = {
    "export_added": {"export_added"},
    "execution_surface": {"execution_surface_touched"},
    "dependency_pairing": {"manifest_changed_lockfile_unchanged", "lockfile_changed_manifest_unchanged",
                           "dependency_removed", "install_script_added", "install_script_changed",
                           "install_script_removed"},
    "test_weakening": {"assertions_removed", "expectation_loosened", "skip_marker_added", "skip_marker_in_new_file",
                       "focus_marker_added",
                       "test_file_deleted"},
}
STRATA_COMMITS = 3000
STRATA_PER_REPO = 400
STRATUM_SAMPLE = 20
RARE_KIND = 11  # every firing of a kind seen at most this often is audited in addition


PAIRING_NAMES = {"package-lock.json", "npm-shrinkwrap.json", "yarn.lock", "pnpm-lock.yaml", "bun.lock",
                 "bun.lockb", "poetry.lock", "uv.lock", "pipfile.lock", "pdm.lock", "cargo.lock", "gemfile.lock",
                 "composer.lock", "go.sum"}


def build_item(clones, f):
    repo = os.path.join(clones, f"{f['repo']}.git")
    paths = [f["fact"]["path"]] + ([f["old_path"]] if f["old_path"] else [])
    diff = git(repo, "diff", "-U3", "-M50%", "-C", f["base"], f["head"], "--", *paths).splitlines()
    item = {"id": f["rank"][:16], "repo": f["repo"], "base": f["base"], "head": f["head"],
            "fact": f["fact"], "compared_against": f["old_path"] or f["fact"]["path"],
            "diff": "\n".join(diff[:DIFF_LINES]), "diff_truncated": len(diff) > DIFF_LINES}
    for side, commit, path, span in (("base_definition", f["base"], f["old_path"] or f["fact"]["path"], f["fact"]["base_span"]),
                                     ("head_definition", f["head"], f["fact"]["path"], f["fact"]["head_span"])):
        if span:
            text = git(repo, "show", f"{commit}:{path}").splitlines()
            item[side] = {"path": path, "lines": span, "text": "\n".join(text[span[0] - 1:min(span[1], span[0] - 1 + SNIPPET_LINES)])}
    return item


def strata(clones, binary):
    group_of = {kind: name for name, kinds in STRATA.items() for kind in kinds}
    firings, provenance = [], []
    for name in REPOS:
        repo = os.path.join(clones, f"{name}.git")
        head = git(repo, "rev-parse", "HEAD").strip()
        listing = git(repo, "log", "--first-parent", f"-{STRATA_COMMITS}", "--format=%H %P", head).strip().splitlines()
        candidates = [tuple(line.split()) for line in listing if len(line.split()) == 2]
        candidates.sort(key=lambda c: rank("strata", name, c[0]))
        analysed = 0
        for commit, parent in candidates:
            if analysed >= STRATA_PER_REPO:
                break
            numstat = git(repo, "diff", "--numstat", parent, commit).splitlines()
            if not 0 < len(numstat) <= MAX_FILES:
                continue
            done = subprocess.run([binary, "facts", "--repo", repo, "--base", parent, "--head", commit], capture_output=True)
            if done.returncode != 0:
                continue
            analysed += 1
            document = json.loads(done.stdout)
            old_paths = {row["path"]: row["old_path"] for row in document["ledger"] if row.get("old_path")}
            for fact in document["facts"]:
                if fact["kind"] in group_of:
                    firings.append({"repo": name, "base": parent, "head": commit, "fact": fact,
                                    "old_path": old_paths.get(fact["path"]), "group": group_of[fact["kind"]],
                                    "rank": rank("strata", name, commit, fact["id"])})
        provenance.append({"repo": name, "tip": head, "candidates": len(candidates), "analysed": analysed})
    sheet, population = [], {}
    for group in STRATA:
        members = sorted((f for f in firings if f["group"] == group), key=lambda f: f["rank"])
        counts = {}
        for f in members:
            counts[f["fact"]["kind"]] = counts.get(f["fact"]["kind"], 0) + 1
        population[group] = {"firings": len(members), "kinds": counts}
        chosen = members[:STRATUM_SAMPLE]
        chosen += [f for f in members[STRATUM_SAMPLE:] if counts[f["fact"]["kind"]] <= RARE_KIND]
        for f in chosen:
            item = build_item(clones, f)
            item["group"] = group
            repo = os.path.join(clones, f"{f['repo']}.git")
            files = git(repo, "diff", "--name-status", "-M50%", "-C", f["base"], f["head"]).splitlines()
            item["commit_files"] = files[:200]
            item["commit_files_truncated"] = len(files) > 200
            if group == "dependency_pairing":
                tree = git(repo, "ls-tree", "-r", "--name-only", f["head"]).splitlines()
                item["lockfiles_at_head"] = sorted(
                    p for p in tree if p.rsplit("/", 1)[-1].lower() in PAIRING_NAMES)[:100]
            sheet.append(item)
    write("firing_audit_strata_sheet.json", {"seed": "prisk-v1-firing-audit/strata", "repos": provenance,
                                             "population": population, "sheet": sheet})


def strata_score():
    sheet = read("firing_audit_strata_sheet.json")["sheet"]
    verdicts = read("firing_audit_strata_adjudication.json")
    assert set(verdicts) == {s["id"] for s in sheet}, "adjudication must cover exactly the sampled firings"
    reverified = read("firing_audit_strata_reverification.json")
    rows = {}
    for s in sheet:
        row = rows.setdefault(s["group"], {"n": 0, "correct": 0, "ambiguous_correct": 0, "incorrect": 0,
                                           "incorrect_after_reverification": 0, "kinds": {}, "incorrect_items": []})
        verdict = verdicts[s["id"]]
        row["n"] += 1
        kind = row["kinds"].setdefault(s["fact"]["kind"], [0, 0])
        kind[1] += 1
        if verdict["correct"] is True:
            row["correct"] += 1
            row["ambiguous_correct"] += 1 if verdict.get("ambiguous") else 0
            kind[0] += 1
            continue
        row["incorrect"] += 1
        again = reverified.get(s["id"], {}).get("verdict", "")
        row["incorrect_after_reverification"] += 0 if again.startswith("correct") else 1
        row["incorrect_items"].append({"id": s["id"], "kind": s["fact"]["kind"], "path": s["fact"]["path"],
                                       "model_note": verdict.get("note", ""), "reverified": reverified.get(s["id"])})
    for group, row in sorted(rows.items()):
        lo, hi = wilson(row["correct"], row["n"])
        row["wilson95_model_verdict"] = [round(100 * lo, 1), round(100 * hi, 1)]
        print(f"{group}: model verdict {row['correct']}/{row['n']} correct ({row['ambiguous_correct']} flagged ambiguous), "
              f"{row['incorrect']} marked incorrect, {row['incorrect_after_reverification']} still incorrect after re-verification; "
              f"Wilson 95% {row['wilson95_model_verdict'][0]}-{row['wilson95_model_verdict'][1]}%; {row['kinds']}")
        for bad in row["incorrect_items"]:
            print("  MARKED INCORRECT", bad["id"], bad["kind"], bad["path"])
    write("firing_audit_strata_results.json", rows)
    return 0


def wilson(k, n, z=1.96):
    p = k / n
    d = 1 + z * z / n
    c = (p + z * z / (2 * n)) / d
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / d
    return c - h, c + h


def score():
    sheet = read("firing_audit_sheet.json")["sheet"]
    verdicts = read("firing_audit_adjudication.json")
    assert set(verdicts) == {s["id"] for s in sheet}, "adjudication must cover exactly the sampled firings"
    n = len(sheet)
    k = sum(1 for s in sheet if verdicts[s["id"]]["correct"] is True)
    lo, hi = wilson(k, n)
    per_kind = {}
    for s in sheet:
        row = per_kind.setdefault(s["fact"]["kind"], [0, 0])
        row[1] += 1
        row[0] += 1 if verdicts[s["id"]]["correct"] is True else 0
    print(f"natural precision: {k}/{n} = {100 * k / n:.1f}% (95% Wilson {100 * lo:.1f}-{100 * hi:.1f}%); threshold 48/50")
    for kind in sorted(per_kind):
        print(f"  {kind}: {per_kind[kind][0]}/{per_kind[kind][1]}")
    wrong = [{"id": s["id"], "kind": s["fact"]["kind"], "path": s["fact"]["path"], "note": verdicts[s["id"]].get("note", "")}
             for s in sheet if verdicts[s["id"]]["correct"] is not True]
    for w in wrong:
        print("  INCORRECT", w)
    write("firing_audit_results.json", {"n": n, "correct": k, "per_kind": per_kind, "incorrect": wrong,
                                        "wilson95_lower_permille": int(lo * 1000), "wilson95_upper_permille": int(hi * 1000)})
    return 0 if k * 50 >= 48 * n else 1


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "sample":
        sample(sys.argv[2], os.path.abspath(sys.argv[3]))
    elif cmd == "score":
        sys.exit(score())
    elif cmd == "strata":
        strata(sys.argv[2], os.path.abspath(sys.argv[3]))
    elif cmd == "strata-score":
        sys.exit(strata_score())
    else:
        sys.exit(__doc__)
