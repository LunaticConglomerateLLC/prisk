#!/usr/bin/env python3
"""v1 public pull-request pilot. See PROTOCOL.md; stages: sample, acquire, features, freeze, outcomes, analyse.

Repository content is data. Nothing is checked out, built or executed; git runs with textconv and external diff disabled.
"""
import argparse
import concurrent.futures as cf
import hashlib
import json
import math
import os
import random
import re
import signal
import subprocess
import sys
import time
from collections import Counter, defaultdict
from pathlib import Path

SEED = "prisk-v1-pilot-2026-12"
WINDOW_START = "2026-01-01T00:00:00Z"
WINDOW_END = "2026-08-31T23:59:59Z"
PER_REPO = 30
HORIZON_DAYS = 60
MAX_BLOB = 1 << 20
FILE_TIMEOUT_S = 5
MAX_FILES_STRUCTURE = 1500
BOOT_SEED = 20261212
REPOS = [
    "vitejs/vite", "prettier/prettier", "pytest-dev/pytest", "fastapi/fastapi", "caddyserver/caddy",
    "prometheus/prometheus", "astral-sh/ruff", "spring-projects/spring-boot", "rails/rails", "laravel/framework",
]
HERE = Path(__file__).resolve().parent
DATA = HERE / "data"
CACHE = Path(os.environ.get("PILOT_CACHE", "/tmp/prisk-pilot-cache"))

LANG_BY_EXT = {
    ".ts": "typescript", ".tsx": "typescript", ".mts": "typescript", ".cts": "typescript",
    ".js": "javascript", ".jsx": "javascript", ".mjs": "javascript", ".cjs": "javascript",
    ".py": "python", ".pyi": "python", ".go": "go", ".rs": "rust", ".java": "java",
    ".rb": "ruby", ".php": "php", ".c": "c", ".h": "c", ".cc": "cpp", ".cpp": "cpp", ".hpp": "cpp",
    ".cs": "csharp", ".kt": "kotlin", ".kts": "kotlin", ".scala": "scala", ".swift": "swift",
    ".sh": "shell", ".bash": "shell", ".vue": "vue", ".svelte": "svelte", ".erb": "erb", ".groovy": "groovy",
}
CANDIDATE_LANGS = {"typescript", "javascript", "python", "go", "rust", "java"}
BINARY_EXTS = {".png", ".jpg", ".jpeg", ".gif", ".ico", ".webp", ".woff", ".woff2", ".ttf", ".eot", ".pdf", ".zip", ".jar",
               ".gz", ".tar", ".wasm", ".class", ".bin", ".mp4", ".svg"}
DATA_EXTS = {".json", ".yaml", ".yml", ".toml", ".ini", ".cfg", ".xml", ".properties", ".csv"}
DOC_EXTS = {".md", ".rst", ".adoc", ".txt", ".mdx"}
LOCKFILES = {"package-lock.json", "yarn.lock", "pnpm-lock.yaml", "cargo.lock", "poetry.lock", "gemfile.lock",
             "composer.lock", "go.sum", "uv.lock", "pipfile.lock", "bun.lock", "bun.lockb"}
MANIFESTS = {"package.json", "cargo.toml", "pyproject.toml", "go.mod", "pom.xml", "build.gradle", "build.gradle.kts",
             "gemfile", "composer.json", "setup.py", "setup.cfg", "tox.ini", "settings.gradle", "gradle.properties"}
TEST_SEGMENTS = {"test", "tests", "__tests__", "spec", "specs", "testing"}
TEST_NAME = re.compile(
    r"(^test_.*\.py$|_test\.(py|go|rb|rs)$|\.(test|spec)\.[a-z]+$|(Test|Tests|IT)\.(java|kt)$|_spec\.rb$|Test\.php$)")
ASSERT_RE = re.compile(r"\b(assert|expect|should|verify|require)\b", re.I)
FOLLOWUP_KW = re.compile(r"\b(fix|fixes|fixed|regression|hotfix|follow[- ]?up)\b", re.I)


def rank_key(repo, number):
    return hashlib.sha256(f"{SEED}/{repo}/{number}".encode()).hexdigest()


def select(repo, prs, n):
    return sorted(prs, key=lambda p: rank_key(repo, p["number"]))[:n]


def eligible(pr, default_branch):
    a = pr.get("author")
    return bool(
        a and a.get("__typename") == "User" and pr.get("baseRefName") == default_branch
        and WINDOW_START <= pr["mergedAt"] <= WINDOW_END)


def classify_role(path):
    p = path.replace("\\", "/")
    segs = p.split("/")
    name = segs[-1]
    low = name.lower()
    ext = os.path.splitext(low)[1]
    segset = {s.lower() for s in segs[:-1]}
    if segset & {"vendor", "node_modules", "dist", "third_party", "generated"} or ".min." in low \
            or low.endswith((".pb.go", "_pb2.py", ".generated.ts")) or ".generated." in low:
        return "generated"
    if low in LOCKFILES:
        return "lockfile"
    if segs[0] in {".github", ".circleci", ".buildkite"} or low in {"dockerfile", ".gitlab-ci.yml", "azure-pipelines.yml"}:
        return "ci"
    if segset & TEST_SEGMENTS or TEST_NAME.search(name):
        return "test"
    if low in MANIFESTS or re.fullmatch(r"requirements.*\.txt", low):
        return "manifest"
    if ext in DOC_EXTS or segset & {"docs", "doc"}:
        return "docs"
    if ext in BINARY_EXTS:
        return "binary"
    if ext in LANG_BY_EXT:
        return "code"
    if ext in DATA_EXTS:
        return "data"
    return "other"


def language_of(path):
    return LANG_BY_EXT.get(os.path.splitext(path.lower())[1], "other")


def in_candidate_set(lang):
    return lang in CANDIDATE_LANGS


HUNK_RE = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@")


def parse_diff(text):
    files, cur = {}, None
    for line in text.split("\n"):
        if line.startswith("+++ "):
            tgt = line[4:]
            cur = None if tgt == "/dev/null" else tgt[2:] if tgt.startswith("b/") else tgt
            if cur is not None:
                files.setdefault(cur, {"ranges": [], "hunks": 0, "added": [], "removed": []})
            continue
        if line.startswith("--- "):
            continue
        m = HUNK_RE.match(line)
        if m and cur is not None:
            start = int(m.group(1))
            count = 1 if m.group(2) is None else int(m.group(2))
            files[cur]["ranges"].append((start, start) if count == 0 else (start, start + count - 1))
            files[cur]["hunks"] += 1
        elif cur is not None and line.startswith("+"):
            files[cur]["added"].append(line[1:])
        elif cur is not None and line.startswith("-"):
            files[cur]["removed"].append(line[1:])
    return files


def parse_new_ranges(text):
    return {k: v["ranges"] for k, v in parse_diff(text).items()}


def count_hunks(text):
    return sum(1 for ln in text.split("\n") if HUNK_RE.match(ln))


def weakened(removed, added):
    return sum(bool(ASSERT_RE.search(x)) for x in removed) > sum(bool(ASSERT_RE.search(x)) for x in added)


def is_revert_of(message, shas):
    for m in re.finditer(r"This reverts commit ([0-9a-f]{7,40})", message):
        s = m.group(1)
        if any(full.startswith(s) or s.startswith(full) for full in shas):
            return True
    return False


def is_followup(number, message):
    return bool(re.search(rf"#{number}(?!\d)", message)) and bool(FOLLOWUP_KW.search(message))


def review_rounds(events):
    return len({e["commit"] for e in events if e.get("commit")})


def quantile(xs, q):
    if not xs:
        return None
    s = sorted(xs)
    pos = (len(s) - 1) * q
    lo, hi = math.floor(pos), math.ceil(pos)
    return s[lo] + (s[hi] - s[lo]) * (pos - lo)


def wilson(k, n, z=1.959964):
    if n == 0:
        return None
    p = k / n
    d = 1 + z * z / n
    c = (p + z * z / (2 * n)) / d
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / d
    return (c - h, c + h)


def _ranks(xs):
    order = sorted(range(len(xs)), key=lambda i: xs[i])
    r = [0.0] * len(xs)
    i = 0
    while i < len(order):
        j = i
        while j + 1 < len(order) and xs[order[j + 1]] == xs[order[i]]:
            j += 1
        for k in range(i, j + 1):
            r[order[k]] = (i + j) / 2 + 1
        i = j + 1
    return r


def auc(scores, labels):
    pos = sum(1 for lb in labels if lb)
    neg = len(labels) - pos
    if pos == 0 or neg == 0:
        return None
    r = _ranks(scores)
    rp = sum(r[i] for i, lb in enumerate(labels) if lb)
    return (rp - pos * (pos + 1) / 2) / (pos * neg)


def spearman(xs, ys):
    if len(xs) < 3:
        return None
    rx, ry = _ranks(xs), _ranks(ys)
    mx, my = sum(rx) / len(rx), sum(ry) / len(ry)
    num = sum((a - mx) * (b - my) for a, b in zip(rx, ry))
    den = math.sqrt(sum((a - mx) ** 2 for a in rx) * sum((b - my) ** 2 for b in ry))
    return None if den == 0 else num / den


def within_repo_auc(rows, key, label):
    """Pooled AUC with pairs formed only inside one repository."""
    num = den = 0.0
    by = defaultdict(list)
    for r in rows:
        by[r["repo"]].append(r)
    for rs in by.values():
        pos = [r[key] for r in rs if r[label]]
        neg = [r[key] for r in rs if not r[label]]
        for p in pos:
            for n in neg:
                den += 1
                num += 1.0 if p > n else 0.5 if p == n else 0.0
    return None if den == 0 else num / den


# ---------------------------------------------------------------- plumbing

def run(cmd, cwd=None, check=True, input_bytes=None, env=None):
    e = dict(os.environ, GIT_TERMINAL_PROMPT="0", GIT_CONFIG_NOSYSTEM="1", LC_ALL="C")
    if env:
        e.update(env)
    p = subprocess.run(cmd, cwd=cwd, capture_output=True, input=input_bytes, env=e)
    if check and p.returncode != 0:
        raise RuntimeError(f"{' '.join(cmd[:4])}: {p.stderr.decode(errors='replace')[:300]}")
    return p


def gh_json(args, retries=4):
    for i in range(retries):
        p = run(["gh"] + args, check=False)
        if p.returncode == 0:
            return json.loads(p.stdout or b"null")
        time.sleep(2 * (i + 1))
    raise RuntimeError(f"gh {' '.join(args)[:120]}: {p.stderr.decode(errors='replace')[:200]}")


def git(repo_dir, *args, check=True, input_bytes=None):
    base = ["git", "-C", str(repo_dir), "-c", "core.hooksPath=/dev/null", "-c", "protocol.ext.allow=never"]
    return run(base + list(args), check=check, input_bytes=input_bytes)


def repo_dir(repo):
    return CACHE / (repo.replace("/", "__") + ".git")


def write_json(path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, indent=1, sort_keys=True) + "\n")


def sha256_file(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


# ---------------------------------------------------------------- stage: sample

GQL = """query($o:String!,$n:String!,$after:String){repository(owner:$o,name:$n){defaultBranchRef{name}
pullRequests(states:MERGED,first:100,after:$after,orderBy:{field:UPDATED_AT,direction:DESC}){pageInfo{hasNextPage endCursor}
nodes{number mergedAt updatedAt baseRefName author{login __typename} mergeCommit{oid}}}}}"""


def sample_repo(repo):
    o, n = repo.split("/")
    after, all_prs, default = None, [], None
    while True:
        args = ["api", "graphql", "-f", f"query={GQL}", "-F", f"o={o}", "-F", f"n={n}"]
        if after:
            args += ["-F", f"after={after}"]
        d = gh_json(args)["data"]["repository"]
        default = d["defaultBranchRef"]["name"]
        pg = d["pullRequests"]
        all_prs += pg["nodes"]
        if not pg["pageInfo"]["hasNextPage"] or pg["nodes"][-1]["updatedAt"] < WINDOW_START:
            break
        after = pg["pageInfo"]["endCursor"]
    in_window = [p for p in all_prs if WINDOW_START <= p["mergedAt"] <= WINDOW_END]
    elig = [p for p in in_window if eligible(p, default)]
    excluded = {"merged_in_window": len(in_window), "not_default_branch": sum(p["baseRefName"] != default for p in in_window),
                "bot_or_deleted_author": sum(not (p.get("author") and p["author"]["__typename"] == "User") for p in in_window)}
    sel = select(repo, elig, PER_REPO)
    return {"repo": repo, "default_branch": default, "eligible": len(elig), "excluded": excluded,
            "selected": [{"repo": repo, "number": p["number"], "rank_key": rank_key(repo, p["number"]),
                          "mergedAt": p["mergedAt"], "merge_commit": (p["mergeCommit"] or {}).get("oid")} for p in sel]}


def cmd_sample(_):
    with cf.ThreadPoolExecutor(5) as ex:
        res = list(ex.map(sample_repo, REPOS))
    write_json(DATA / "sample.json", {"seed": SEED, "window": [WINDOW_START, WINDOW_END], "per_repo": PER_REPO,
                                      "collected": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "repos": res})
    for r in res:
        print(r["repo"], r["default_branch"], "eligible", r["eligible"], r["excluded"], "selected", len(r["selected"]))


# ---------------------------------------------------------------- stage: acquire

def eligible_reviewer(user, author):
    return bool(user) and user.get("type") == "User" and user.get("login") != author


def build_events(pr, reviews, comments):
    author = (pr.get("user") or {}).get("login")
    ev = []
    for r in reviews:
        if r.get("state") in (None, "PENDING") or not r.get("submitted_at"):
            continue
        if eligible_reviewer(r.get("user"), author):
            ev.append({"kind": "review", "state": r["state"], "time": r["submitted_at"], "commit": r.get("commit_id"),
                       "user": r["user"]["login"]})
    for c in comments:
        if eligible_reviewer(c.get("user"), author):
            ev.append({"kind": "inline", "state": None, "time": c["created_at"], "commit": c.get("original_commit_id"),
                       "user": c["user"]["login"]})
    return sorted(ev, key=lambda e: (e["time"], e["kind"]))


def acquire_pr(item):
    repo, n = item["repo"], item["number"]
    pr = gh_json(["api", f"repos/{repo}/pulls/{n}"])
    reviews = gh_json(["api", "--paginate", "--slurp", f"repos/{repo}/pulls/{n}/reviews?per_page=100"])
    comments = gh_json(["api", "--paginate", "--slurp", f"repos/{repo}/pulls/{n}/comments?per_page=100"])
    flat = lambda pages: [x for pg in pages for x in pg]
    ev = build_events(pr, flat(reviews), flat(comments))
    anchor = None
    if ev:
        first = ev[0]
        anchor = {"commit": first["commit"], "time": first["time"], "kind": first["kind"]}
    return {"repo": repo, "number": n, "author": pr["user"]["login"], "created_at": pr["created_at"],
            "merged_at": pr["merged_at"], "base_sha": pr["base"]["sha"], "head_sha": pr["head"]["sha"],
            "merge_commit": pr["merge_commit_sha"], "api_changed_files": pr["changed_files"],
            "api_additions": pr["additions"], "api_deletions": pr["deletions"], "issue_comments": pr["comments"],
            "events": ev, "anchor": anchor, "eligible_reviewers": len({e["user"] for e in ev})}


def prepare_clone(sample_repo_entry):
    repo = sample_repo_entry["repo"]
    d = repo_dir(repo)
    if not d.exists():
        run(["git", "clone", "--bare", "--filter=blob:none", "--no-tags", f"https://github.com/{repo}.git", str(d)])
    nums = [s["number"] for s in sample_repo_entry["selected"]]
    specs = [f"+refs/pull/{n}/head:refs/pr/{n}" for n in nums]
    git(d, "fetch", "--no-tags", "--filter=blob:none", "origin", *specs)
    return repo


def cmd_acquire(_):
    sample = json.loads((DATA / "sample.json").read_text())
    CACHE.mkdir(parents=True, exist_ok=True)
    with cf.ThreadPoolExecutor(5) as ex:
        list(ex.map(prepare_clone, sample["repos"]))
    items = [s for r in sample["repos"] for s in r["selected"]]
    gaps, out = [], []
    with cf.ThreadPoolExecutor(8) as ex:
        futs = {ex.submit(acquire_pr, it): it for it in items}
        for f in cf.as_completed(futs):
            it = futs[f]
            try:
                out.append(f.result())
            except Exception as e:  # recorded, never substituted
                gaps.append({"repo": it["repo"], "number": it["number"], "reason": f"api_error: {e}"[:200]})
    for rec in out:
        d = repo_dir(rec["repo"])
        ref = git(d, "rev-parse", "--verify", f"refs/pr/{rec['number']}", check=False)
        rec["gaps"] = []
        if ref.returncode != 0 or ref.stdout.decode().strip() != rec["head_sha"]:
            rec["gaps"].append("head_ref_mismatch")
        a = rec["anchor"]
        if a:
            if not a["commit"]:
                rec["gaps"].append("anchor_missing_commit")
            elif git(d, "cat-file", "-e", f"{a['commit']}^{{commit}}", check=False).returncode != 0:
                fetched = git(d, "fetch", "--no-tags", "--filter=blob:none", "origin", a["commit"], check=False)
                if fetched.returncode != 0 or git(d, "cat-file", "-e", f"{a['commit']}^{{commit}}", check=False).returncode != 0:
                    rec["gaps"].append("anchor_unavailable")
    out.sort(key=lambda r: (r["repo"], r["number"]))
    write_json(DATA / "acquisition.json", {"prs": out, "api_gaps": gaps})
    print("acquired", len(out), "api_gaps", len(gaps), "anchor_gaps", sum("anchor_unavailable" in r["gaps"] for r in out))


# ---------------------------------------------------------------- stage: features

class Timeout(Exception):
    pass


def _alarm(_s, _f):
    raise Timeout()


def analyse_source(path, code):
    import lizard
    import lizard_languages
    if lizard_languages.get_reader_for(path) is None:
        return None
    signal.signal(signal.SIGALRM, _alarm)
    signal.setitimer(signal.ITIMER_REAL, FILE_TIMEOUT_S)
    try:
        info = lizard.analyze_file.analyze_source_code(path, code)
        return [(f.start_line, f.end_line, f.cyclomatic_complexity) for f in info.function_list]
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)


def parse_z(out, numstat):
    toks = out.split(b"\0")
    i, recs = 0, []
    while i < len(toks) and toks[i]:
        t = toks[i]
        if numstat:
            a, d, p = t.decode(errors="replace").split("\t", 2)
            if p == "":
                old, new = toks[i + 1].decode(errors="replace"), toks[i + 2].decode(errors="replace")
                i += 3
            else:
                old = new = p
                i += 1
            recs.append({"added": None if a == "-" else int(a), "deleted": None if d == "-" else int(d), "old": old, "new": new})
        else:
            meta = t.decode().lstrip(":").split()
            status = meta[4]
            if status[0] in "RC":
                old, new = toks[i + 1].decode(errors="replace"), toks[i + 2].decode(errors="replace")
                i += 3
            else:
                old = new = toks[i + 1].decode(errors="replace")
                i += 2
            recs.append({"mode_old": meta[0], "mode_new": meta[1], "status": status[0], "old": old, "new": new})
    return recs


def read_blob(d, rev, path):
    p = git(d, "cat-file", "blob", f"{rev}:{path}", check=False)
    return p.stdout if p.returncode == 0 else None


def revision_features(repo, number, base_sha, rev):
    d = repo_dir(repo)
    gaps = []
    mb = git(d, "merge-base", base_sha, rev, check=False)
    if mb.returncode != 0:
        return {"revision_sha": rev, "gap": "no_merge_base"}
    mb = mb.stdout.decode().strip()
    flags = ["--no-textconv", "--no-ext-diff", "-M"]
    raw = parse_z(git(d, "diff", "--raw", "-z", *flags, mb, rev).stdout, False)
    num = parse_z(git(d, "diff", "--numstat", "-z", *flags, mb, rev).stdout, True)
    diff_text = git(d, "diff", "-U0", *flags, mb, rev).stdout[: 64 << 20].decode(errors="replace")
    pdiff = parse_diff(diff_text)
    commits = git(d, "rev-list", "--max-count=500", f"{mb}..{rev}").stdout.decode().split()
    files, many = [], len(raw) > MAX_FILES_STRUCTURE
    for rr, nn in zip(raw, num):
        path = rr["new"] if rr["status"] != "D" else rr["old"]
        role, lang = classify_role(path), language_of(path)
        rec = {"ext": os.path.splitext(path.lower())[1], "status": rr["status"], "role": role, "language": lang,
               "added": nn["added"] or 0, "deleted": nn["deleted"] or 0, "ccn_base": 0, "ccn_head": 0, "touched_ccn": 0,
               "functions_head": 0, "weakened": False}
        if "160000" in (rr["mode_old"], rr["mode_new"]):
            rec["disposition"] = "submodule"
        elif nn["added"] is None or role == "binary":
            rec["disposition"] = "binary"
        elif role not in ("code", "test"):
            rec["disposition"] = "non_code_role"
        elif many:
            rec["disposition"] = "too_many_files"
        else:
            rec["disposition"] = "analysed"
            try:
                head = None if rr["status"] == "D" else read_blob(d, rev, rr["new"])
                base = None if rr["status"] == "A" else read_blob(d, mb, rr["old"])
                if any(b is not None and len(b) > MAX_BLOB for b in (head, base)):
                    rec["disposition"] = "too_large"
                else:
                    hf = analyse_source(path, head.decode(errors="replace")) if head is not None else []
                    bf = analyse_source(path, base.decode(errors="replace")) if base is not None else []
                    if hf is None or bf is None:
                        rec["disposition"] = "unsupported_language"
                    else:
                        rec["ccn_head"], rec["ccn_base"] = sum(c for _, _, c in hf), sum(c for _, _, c in bf)
                        rec["functions_head"] = len(hf)
                        rngs = pdiff.get(rr["new"], {}).get("ranges", [])
                        rec["touched_ccn"] = sum(c for s, e, c in hf if any(a <= e and s <= b for a, b in rngs))
            except Timeout:
                rec["disposition"] = "timeout"
            except Exception:
                rec["disposition"] = "parse_error"
        if role == "test":
            pf = pdiff.get(rr["new"])
            if rr["status"] == "D" or (pf and weakened(pf["removed"], pf["added"])):
                rec["weakened"] = True
        files.append(rec)
    lines = lambda f: f["added"] + f["deleted"]
    by_disp, by_role, by_lang = Counter(), Counter(), Counter()
    for f in files:
        by_disp[f["disposition"]] += lines(f)
        by_role[f["role"]] += lines(f)
        by_lang[f["language"]] += lines(f)
    names = {f["role"] for f in files}
    return {
        "revision_sha": rev, "merge_base": mb, "pr_commits": commits, "files_changed": len(files),
        "lines_added": sum(f["added"] for f in files), "lines_deleted": sum(f["deleted"] for f in files),
        "lines_changed": sum(lines(f) for f in files), "hunks": count_hunks(diff_text),
        "code_lines_changed": by_role["code"], "touched_ccn": sum(f["touched_ccn"] for f in files),
        "ccn_delta": sum(f["ccn_head"] - f["ccn_base"] for f in files),
        "functions_touched_files": sum(f["functions_head"] for f in files),
        "lines_by_disposition": dict(by_disp), "lines_by_role": dict(by_role), "lines_by_language": dict(by_lang),
        "files_by_disposition": dict(Counter(f["disposition"] for f in files)),
        "files_by_role": dict(Counter(f["role"] for f in files)),
        "files_by_ext": dict(Counter(f["ext"] for f in files)),
        "test_weakening": any(f["weakened"] for f in files),
        "manifest_touch": "manifest" in names, "ci_touch": "ci" in names,
        "lockfile_without_manifest": "lockfile" in names and "manifest" not in names,
        "ledger_total_files": len(files),
    }


def features_for_pr(rec):
    out = []
    revs = [("merged_head", rec["head_sha"])]
    a = rec["anchor"]
    if a and a["commit"] and "anchor_unavailable" not in rec["gaps"] and "anchor_missing_commit" not in rec["gaps"]:
        revs.append(("anchor", a["commit"]))
    for name, sha in revs:
        try:
            f = revision_features(rec["repo"], rec["number"], rec["base_sha"], sha)
        except Exception as e:
            f = {"revision_sha": sha, "gap": f"error: {e}"[:200]}
        f.update({"repo": rec["repo"], "number": rec["number"], "revision": name})
        out.append(f)
    return out


def cmd_features(_):
    acq = json.loads((DATA / "acquisition.json").read_text())["prs"]
    rows = []
    with cf.ProcessPoolExecutor(6) as ex:
        for res in ex.map(features_for_pr, acq, chunksize=1):
            rows += res
    rows.sort(key=lambda r: (r["repo"], r["number"], r["revision"]))
    with open(DATA / "features.jsonl", "w") as fh:
        for r in rows:
            fh.write(json.dumps(r, sort_keys=True) + "\n")
    print("feature rows", len(rows), "gaps", sum("gap" in r for r in rows))


def cmd_freeze(_):
    import lizard
    write_json(DATA / "freeze.json", {
        "protocol_sha256": sha256_file(HERE / "PROTOCOL.md"), "features_sha256": sha256_file(DATA / "features.jsonl"),
        "script_sha256_at_freeze": sha256_file(__file__), "lizard": lizard.version, "python": sys.version.split()[0],
        "git": run(["git", "--version"]).stdout.decode().strip(),
        "frozen_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())})
    print("frozen")


def check_freeze():
    fz = json.loads((DATA / "freeze.json").read_text())
    if fz["protocol_sha256"] != sha256_file(HERE / "PROTOCOL.md") or fz["features_sha256"] != sha256_file(DATA / "features.jsonl"):
        sys.exit("freeze violated: protocol or features changed after freeze")
    return fz


# ---------------------------------------------------------------- stage: outcomes

def iso_plus_days(ts, days):
    t = time.strptime(ts, "%Y-%m-%dT%H:%M:%SZ")
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.mktime(t) + days * 86400 - time.timezone))


def default_log(repo, default_branch):
    d = repo_dir(repo)
    git(d, "fetch", "--no-tags", "--filter=blob:none", "origin", f"+refs/heads/{default_branch}:refs/heads/{default_branch}")
    out = git(d, "log", f"--since={WINDOW_START}", "--format=%H%x01%cI%x01%B%x02", default_branch).stdout.decode(errors="replace")
    commits = []
    for chunk in out.split("\x02"):
        chunk = chunk.strip("\n")
        if not chunk:
            continue
        h, t, msg = chunk.split("\x01", 2)
        commits.append({"sha": h, "time": t, "message": msg})
    return commits


def to_utc(iso):
    import datetime as dt
    return dt.datetime.fromisoformat(iso.replace("Z", "+00:00")).astimezone(dt.timezone.utc)


def cmd_outcomes(_):
    check_freeze()
    import datetime as dt
    acq = json.loads((DATA / "acquisition.json").read_text())["prs"]
    sample = json.loads((DATA / "sample.json").read_text())
    defaults = {r["repo"]: r["default_branch"] for r in sample["repos"]}
    feats = {}
    for line in (DATA / "features.jsonl").read_text().splitlines():
        r = json.loads(line)
        if r["revision"] == "merged_head" and "gap" not in r:
            feats[(r["repo"], r["number"])] = r
    logs = {repo: default_log(repo, b) for repo, b in defaults.items()}
    rows = []
    for rec in acq:
        key = (rec["repo"], rec["number"])
        merged = to_utc(rec["merged_at"])
        horizon = merged + dt.timedelta(days=HORIZON_DAYS)
        f = feats.get(key)
        shas = set(f["pr_commits"]) if f else set()
        shas.add(rec["merge_commit"] or "")
        shas.discard("")
        revert = followup = None
        if f:
            revert = followup = False
            for c in logs[rec["repo"]]:
                t = to_utc(c["time"])
                if not (merged < t <= horizon) or c["sha"] in shas:
                    continue
                if is_revert_of(c["message"], shas):
                    revert = True
                elif not re.match(r"\s*Revert\b", c["message"]) and is_followup(rec["number"], c["message"]):
                    followup = True
        a = rec["anchor"]
        ev = [e for e in rec["events"] if a and e["time"] >= a["time"]] if a else []
        usable_anchor = bool(a) and not any(g.startswith("anchor") for g in rec["gaps"])
        rows.append({
            "repo": rec["repo"], "number": rec["number"], "has_anchor": usable_anchor,
            "review_rounds": review_rounds(ev) if usable_anchor else None,
            "inline_comments": sum(e["kind"] == "inline" for e in ev) if usable_anchor else None,
            "changes_requested": any(e["state"] == "CHANGES_REQUESTED" for e in ev) if usable_anchor else None,
            "review_unknown": not bool(a), "revert": revert, "followup_fix": followup,
            "time_to_merge_hours": round((merged - to_utc(rec["created_at"])).total_seconds() / 3600, 1),
            "eligible_reviewers": rec["eligible_reviewers"], "issue_comments": rec["issue_comments"],
        })
    with open(DATA / "outcomes.jsonl", "w") as fh:
        for r in rows:
            fh.write(json.dumps(r, sort_keys=True) + "\n")
    print("outcomes", len(rows))


# ---------------------------------------------------------------- stage: analyse

def load_jsonl(p):
    return [json.loads(x) for x in Path(p).read_text().splitlines() if x.strip()]


def boot_diff(rows, cand, base, label, binary, reps=2000):
    rnd = random.Random(BOOT_SEED)
    by = defaultdict(list)
    for r in rows:
        by[r["repo"]].append(r)
    diffs = []
    for _ in range(reps):
        samp = []
        for rs in by.values():
            samp += [rs[rnd.randrange(len(rs))] for _ in rs]
        if binary:
            a, b = auc([r[cand] for r in samp], [r[label] for r in samp]), auc([r[base] for r in samp], [r[label] for r in samp])
        else:
            a, b = spearman([r[cand] for r in samp], [r[label] for r in samp]), spearman([r[base] for r in samp], [r[label] for r in samp])
        if a is not None and b is not None:
            diffs.append(a - b)
    if len(diffs) < reps * 0.9:
        return None
    m = sum(diffs) / len(diffs)
    se = math.sqrt(sum((x - m) ** 2 for x in diffs) / (len(diffs) - 1))
    return {"mean": m, "lo": quantile(diffs, 0.025), "hi": quantile(diffs, 0.975), "se": se}


def cmd_analyse(_):
    fz = check_freeze()
    acq = {(r["repo"], r["number"]): r for r in json.loads((DATA / "acquisition.json").read_text())["prs"]}
    sample = json.loads((DATA / "sample.json").read_text())
    feats = defaultdict(dict)
    for r in load_jsonl(DATA / "features.jsonl"):
        feats[(r["repo"], r["number"])][r["revision"]] = r
    outs = {(r["repo"], r["number"]): r for r in load_jsonl(DATA / "outcomes.jsonl")}
    res = {"freeze": fz, "sample": {r["repo"]: {"eligible": r["eligible"], "excluded": r["excluded"], "selected": len(r["selected"])}
                                      for r in sample["repos"]}}
    sel_n = sum(len(r["selected"]) for r in sample["repos"])
    merged = [(k, v["merged_head"]) for k, v in feats.items() if "merged_head" in v and "gap" not in v["merged_head"]]
    res["acquisition"] = {"selected": sel_n, "acquired": len(acq), "with_merged_head_features": len(merged),
                          "anchor_features": sum(1 for v in feats.values() if "anchor" in v and "gap" not in v["anchor"]),
                          "pr_gaps": dict(Counter(g for r in acq.values() for g in r["gaps"]))}
    # descriptive
    def dist(xs):
        return {"n": len(xs), "median": quantile(xs, .5), "p75": quantile(xs, .75), "p90": quantile(xs, .9),
                "p99": quantile(xs, .99), "max": max(xs) if xs else None}
    res["descriptive"] = {"files_changed": dist([f["files_changed"] for _, f in merged]),
                          "lines_changed": dist([f["lines_changed"] for _, f in merged]),
                          "code_lines_changed": dist([f["code_lines_changed"] for _, f in merged])}
    tot_lines = sum(f["lines_changed"] for _, f in merged) or 1
    def sum_counter(field):
        c = Counter()
        for _, f in merged:
            for k, v in f[field].items():
                c[k] += v
        return c
    res["lines_by_role"] = {k: v / tot_lines for k, v in sum_counter("lines_by_role").most_common()}
    res["lines_by_language"] = {k: v / tot_lines for k, v in sum_counter("lines_by_language").most_common()}
    disp = sum_counter("lines_by_disposition")
    res["lines_by_disposition"] = {k: v / tot_lines for k, v in disp.most_common()}
    files_disp = sum_counter("files_by_disposition")
    res["files_by_disposition"] = dict(files_disp)
    res["top_extensions_by_files"] = dict(sum_counter("files_by_ext").most_common(25))
    code_lines = sum(f["code_lines_changed"] for _, f in merged) or 1
    cand_code = sum(v for k, v in sum_counter("lines_by_language").items() if k in CANDIDATE_LANGS)
    res["candidate_language_share_of_lines"] = cand_code / tot_lines
    analysed = disp.get("analysed", 0)
    res["analysed_share_of_lines"] = analysed / tot_lines
    code_like = disp.get("analysed", 0) + disp.get("unsupported_language", 0) + disp.get("too_large", 0) + disp.get("timeout", 0) \
        + disp.get("parse_error", 0) + disp.get("too_many_files", 0)
    res["analysed_share_of_code_and_test_lines"] = analysed / code_like if code_like else None
    res["prs_with_any_gap"] = sum(1 for _, f in merged if set(f["files_by_disposition"]) -
                                  {"analysed", "non_code_role"}) / len(merged)
    res["prs_with_zero_analysed_code_lines"] = sum(1 for _, f in merged if f["lines_by_disposition"].get("analysed", 0) == 0) / len(merged)
    per_repo = {}
    for repo in REPOS:
        fs = [f for (r, _), f in merged if r == repo]
        if fs:
            per_repo[repo] = {"n": len(fs), "median_files": quantile([f["files_changed"] for f in fs], .5),
                              "median_lines": quantile([f["lines_changed"] for f in fs], .5),
                              "p90_lines": quantile([f["lines_changed"] for f in fs], .9)}
    res["per_repo"] = per_repo
    # facts prevalence
    fp = {}
    for name in ("test_weakening", "manifest_touch", "lockfile_without_manifest", "ci_touch"):
        k = sum(1 for _, f in merged if f[name])
        fp[name] = {"k": k, "n": len(merged), "wilson": wilson(k, len(merged))}
    res["fact_prevalence"] = fp
    # outcomes frequencies
    O = list(outs.values())
    freq = {}
    def bin_freq(name, rows, field):
        k = sum(1 for r in rows if r[field])
        freq[name] = {"k": k, "n": len(rows), "wilson": wilson(k, len(rows))}
    with_anchor = [o for o in O if o["has_anchor"]]
    freq["review_unknown"] = {"k": sum(o["review_unknown"] for o in O), "n": len(O)}
    bin_freq("changes_requested", with_anchor, "changes_requested")
    freq["any_inline_comment"] = {"k": sum(1 for o in with_anchor if o["inline_comments"] > 0), "n": len(with_anchor),
                                  "wilson": wilson(sum(1 for o in with_anchor if o["inline_comments"] > 0), len(with_anchor))}
    freq["review_rounds_ge2"] = {"k": sum(1 for o in with_anchor if o["review_rounds"] >= 2), "n": len(with_anchor),
                                 "wilson": wilson(sum(1 for o in with_anchor if o["review_rounds"] >= 2), len(with_anchor))}
    pm = [o for o in O if o["revert"] is not None]
    bin_freq("revert", pm, "revert")
    bin_freq("followup_fix", pm, "followup_fix")
    res["outcome_frequencies"] = freq
    res["outcome_distributions"] = {"review_rounds": dist([o["review_rounds"] for o in with_anchor]),
                                    "inline_comments": dist([o["inline_comments"] for o in with_anchor]),
                                    "time_to_merge_hours": dist([o["time_to_merge_hours"] for o in O])}
    res["per_repo_outcomes"] = {}
    for repo in REPOS:
        os_ = [o for o in O if o["repo"] == repo]
        wa = [o for o in os_ if o["has_anchor"]]
        pmr = [o for o in os_ if o["revert"] is not None]
        res["per_repo_outcomes"][repo] = {
            "n": len(os_), "reviewed": len(wa), "unknown": sum(o["review_unknown"] for o in os_),
            "changes_requested": sum(bool(o["changes_requested"]) for o in wa),
            "inline_any": sum(1 for o in wa if o["inline_comments"] > 0),
            "revert": sum(bool(o["revert"]) for o in pmr), "followup_fix": sum(bool(o["followup_fix"]) for o in pmr)}
    # associations
    SIGNALS = {"B1_lines": ("lines_changed", lambda f: f["lines_changed"]), "B2_files": ("files_changed", lambda f: f["files_changed"]),
               "S1_code_lines": ("code_lines_changed", lambda f: f["code_lines_changed"]),
               "S2_touched_ccn": ("touched_ccn", lambda f: f["touched_ccn"]),
               "S3_abs_ccn_delta": ("ccn_delta", lambda f: abs(f["ccn_delta"]))}
    def frame(rev, outcome_field, population):
        rows = []
        for o in population:
            f = feats[(o["repo"], o["number"])].get(rev)
            if not f or "gap" in f or o[outcome_field] is None:
                continue
            r = {"repo": o["repo"], "y": o[outcome_field]}
            for sname, (_, fn) in SIGNALS.items():
                r[sname] = fn(f)
            rows.append(r)
        return rows
    assoc = {}
    tests = [("changes_requested", "anchor", with_anchor, True), ("any_inline_comment", "anchor", with_anchor, True),
             ("review_rounds", "anchor", with_anchor, False), ("inline_comments", "anchor", with_anchor, False),
             ("revert", "merged_head", pm, True), ("followup_fix", "merged_head", pm, True)]
    for name, rev, pop, binary in tests:
        pop2 = [dict(o, any_inline_comment=(o["inline_comments"] or 0) > 0) for o in pop]
        field = name
        rows = frame(rev, field, pop2)
        if binary:
            for r in rows:
                r["y"] = bool(r["y"])
            events = sum(r["y"] for r in rows)
        else:
            events = sum(1 for r in rows if r["y"] > 0)
        entry = {"n": len(rows), "events": events, "signals": {}}
        if events >= 10 and len(rows) - events >= 10 if binary else len(rows) >= 30:
            for sname in SIGNALS:
                xs, ys = [r[sname] for r in rows], [r["y"] for r in rows]
                entry["signals"][sname] = {"auc" if binary else "spearman": auc(xs, ys) if binary else spearman(xs, ys),
                                           **({"within_repo_auc": within_repo_auc(rows, sname, "y")} if binary else {})}
            entry["vs_B1"] = {}
            for sname in SIGNALS:
                if sname != "B1_lines":
                    entry["vs_B1"][sname] = boot_diff(rows, sname, "B1_lines", "y", binary)
            if binary:
                n = len(rows)
                for sname, d in entry["vs_B1"].items():
                    if d and d["se"] > 0:
                        d["required_n_delta_0.05"] = math.ceil(n * (d["se"] / (0.05 / 2.8)) ** 2)
        else:
            entry["note"] = "fewer than 10 events (or 10 non-events): frequencies only"
        if binary:
            entry["required_n_for_50_events"] = math.ceil(50 / (events / len(rows))) if events else None
        assoc[name] = entry
    res["associations"] = assoc
    write_json(DATA / "results.json", res)
    print(json.dumps({k: res[k] for k in ("acquisition", "descriptive", "outcome_frequencies")}, indent=1))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("stage", choices=["sample", "acquire", "features", "freeze", "outcomes", "analyse"])
    a = ap.parse_args()
    {"sample": cmd_sample, "acquire": cmd_acquire, "features": cmd_features, "freeze": cmd_freeze,
     "outcomes": cmd_outcomes, "analyse": cmd_analyse}[a.stage](a)


if __name__ == "__main__":
    main()
