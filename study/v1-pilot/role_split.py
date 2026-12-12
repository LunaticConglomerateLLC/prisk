"""Post-freeze descriptive tabulation: how much of a PR's changed lines is production code.

Reads data/features.jsonl (merged-head rows). Descriptive only; no outcomes involved.
"""
import json
from pathlib import Path

DATA = Path(__file__).parent / "data"


def quantile(xs, q):
    xs = sorted(xs)
    if not xs:
        return None
    i = (len(xs) - 1) * q
    lo, hi = int(i), min(int(i) + 1, len(xs) - 1)
    return xs[lo] + (xs[hi] - xs[lo]) * (i - lo)


def main():
    rows = [json.loads(line) for line in (DATA / "features.jsonl").read_text().splitlines()]
    rows = [r for r in rows if r["revision"] == "merged_head" and r["lines_changed"] > 0]
    shares = [r["code_lines_changed"] / r["lines_changed"] for r in rows]
    non_code_only = sum(1 for r in rows if r["code_lines_changed"] == 0)
    mostly_non_code = sum(1 for s in shares if s < 0.5)
    ratio = [r["lines_changed"] / r["code_lines_changed"] for r in rows if r["code_lines_changed"] > 0]
    nonprod = sum(r["lines_by_role"].get(k, 0) for r in rows for k in ("docs", "lockfile", "manifest", "ci", "data", "other"))
    total = sum(r["lines_changed"] for r in rows)
    out = {
        "n_prs": len(rows),
        "prs_with_zero_code_lines": non_code_only,
        "prs_where_code_is_under_half_of_changed_lines": mostly_non_code,
        "code_share_per_pr": {"p25": quantile(shares, 0.25), "median": quantile(shares, 0.5), "p75": quantile(shares, 0.75)},
        "raw_to_code_line_ratio_among_prs_with_code": {"median": quantile(ratio, 0.5), "p75": quantile(ratio, 0.75), "p90": quantile(ratio, 0.9)},
        "line_share_by_role_pooled": {
            k: round(sum(r["lines_by_role"].get(k, 0) for r in rows) / total, 3)
            for k in ("code", "test", "docs", "lockfile", "manifest", "ci", "data", "other", "binary")
        },
        "non_production_role_line_share": round(nonprod / total, 3),
    }
    print(json.dumps(out, indent=1, sort_keys=True))


if __name__ == "__main__":
    main()
