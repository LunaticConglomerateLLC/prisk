"""Post-freeze descriptive tabulation: how many sampled PRs a candidate language set fully covers.

Reads data/features.jsonl (merged-head rows only). Descriptive; no outcomes, no tuning.
A PR touches a programming language when lines_by_language has a non-'other' entry.
"""
import json
from pathlib import Path

DATA = Path(__file__).parent / "data"
SETS = {
    "py": {"python"},
    "ts+js": {"typescript", "javascript"},
    "ts+js+py": {"typescript", "javascript", "python"},
    "ts+js+py+go": {"typescript", "javascript", "python", "go"},
    "ts+js+py+go+rust": {"typescript", "javascript", "python", "go", "rust"},
    "six (ts,js,py,go,rust,java)": {"typescript", "javascript", "python", "go", "rust", "java"},
}


def main():
    rows = [json.loads(l) for l in (DATA / "features.jsonl").read_text().splitlines()]
    rows = [r for r in rows if r["revision"] == "merged_head"]
    n = len(rows)
    code_lines_all = 0
    out = {"n": n, "sets": {}}
    for r in rows:
        code_lines_all += sum(v for k, v in r["lines_by_language"].items() if k != "other")
    touching = [r for r in rows if any(k != "other" for k in r["lines_by_language"])]
    out["prs_touching_any_programming_language"] = len(touching)
    for name, langs in SETS.items():
        full = sum(1 for r in touching if all(k in langs or k == "other" for k in r["lines_by_language"]))
        partial = sum(1 for r in touching if any(k in langs for k in r["lines_by_language"]) and not all(k in langs or k == "other" for k in r["lines_by_language"]))
        none_ = sum(1 for r in touching if not any(k in langs for k in r["lines_by_language"]))
        lines = sum(v for r in rows for k, v in r["lines_by_language"].items() if k in langs)
        out["sets"][name] = {
            "fully_covered_prs": full, "partially_covered_prs": partial, "uncovered_prs": none_,
            "line_share_of_programming_language_lines": round(lines / code_lines_all, 3),
        }
    per_repo = {}
    for r in rows:
        d = per_repo.setdefault(r["repo"], {})
        for k, v in r["lines_by_language"].items():
            if k != "other":
                d[k] = d.get(k, 0) + v
    out["programming_language_lines_by_repo"] = per_repo
    print(json.dumps(out, indent=1, sort_keys=True))


if __name__ == "__main__":
    main()
