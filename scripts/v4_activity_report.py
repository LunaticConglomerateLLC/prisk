"""Bounded observational assessment shards and matched public-review tables.

No review state is a reviewer-priority label. This module does not tune a risk
threshold, predict defects or calculate a false-positive rate.
"""

import argparse
import hashlib
import json
import re
import sys
from collections import Counter
from pathlib import Path

from scripts import v4_activity, v4_corpus, v4_study


MAX_SAMPLE_BYTES = 4 * 1024 * 1024
MAX_ASSESSMENT_BYTES = 64 * 1024 * 1024
MAX_PATH_MAP_BYTES = 16 * 1024
RISK_TIERS = ("none", "low", "medium", "high")
LOAD_TIERS = ("trivial", "small", "medium", "large", "very_large")
ACTIVITY_STATES = ("APPROVED", "COMMENTED", "CHANGES_REQUESTED")
# These metadata-only gaps do not imply missing text in the native size
# measurement. Unknown or content-analysis gaps must never look like a fully
# measured zero-line comparison (e.g. a blob-filtered Git object store).
NON_FATAL_NATIVE_GAPS = {"unsupported", "binary", "symlink"}
CASE_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,95}\Z")


class ReportError(ValueError):
    """The observational study cannot support a complete, matched report."""


def _digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":"),
                                     ensure_ascii=True).encode("ascii")).hexdigest()


def _read(path, limit, return_bytes=False):
    try:
        with Path(path).open("rb") as source:
            contents = source.read(limit + 1)
    except OSError as error:
        raise ReportError("observational study input is unavailable") from error
    if len(contents) > limit:
        raise ReportError("observational study input exceeds its size bound")

    def unique(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError("duplicate key")
            result[key] = value
        return result

    try:
        value = json.loads(contents, object_pairs_hook=unique,
                           parse_constant=lambda value: (_ for _ in ()).throw(ValueError("nonfinite")))
        return (value, contents) if return_bytes else value
    except (UnicodeError, ValueError, RecursionError) as error:
        raise ReportError("observational input must be UTF-8 JSON with unique keys") from error


def _validate_sample(sample, min_pinned, min_repos):
    if (not isinstance(sample, dict) or type(sample.get("format_version")) is not int
            or sample["format_version"] != 2 or not isinstance(sample.get("cases"), list)
            or type(sample.get("selected_count")) is not int
            or len(sample["cases"]) != sample["selected_count"]
            or type(sample.get("pinned_count")) is not int
            or sample["pinned_count"] < min_pinned
            or not isinstance(sample.get("selection_seed"), str)
            or not isinstance(sample.get("merged_window"), str)
            or not isinstance(sample.get("eligible_counts"), dict)
            or not isinstance(sample.get("gaps"), dict)):
        raise ReportError("public-review sample is incomplete or invalid")
    if min_pinned >= v4_activity.TARGET_PINNED and min_repos >= len(v4_activity.REPOSITORIES):
        if (sample["selection_seed"] != v4_activity.SEED
                or sample["merged_window"] != v4_activity.WINDOW
                or sample.get("per_repository") != v4_activity.PER_REPOSITORY
                or sample["selected_count"] != (len(v4_activity.REPOSITORIES)
                                                * v4_activity.PER_REPOSITORY)
                or set(sample["eligible_counts"]) != set(v4_activity.REPOSITORIES)
                or any(type(count) is not int or count < v4_activity.PER_REPOSITORY
                       or count > 1000 for count in sample["eligible_counts"].values())):
            raise ReportError("public-review sample differs from predeclared selection")
    ids, comparisons, repos, reasons = set(), set(), set(), Counter()
    pinned = []
    for case in sample["cases"]:
        if (not isinstance(case, dict) or not isinstance(case.get("id"), str)
                or not CASE_ID.fullmatch(case["id"]) or case["id"] in ids
                or case.get("repository") not in v4_activity.REPOSITORIES
                or case.get("license") != v4_activity.REPOSITORIES[case["repository"]]
                or type(case.get("pull_request")) is not int or case["pull_request"] <= 0):
            raise ReportError("public-review sample contains invalid or repeated cases")
        ids.add(case["id"])
        repos.add(case["repository"])
        if case.get("status") == "gap":
            if not isinstance(case.get("reason"), str) or not case["reason"]:
                raise ReportError("public-review acquisition gap has no reason")
            reasons[case["reason"]] += 1
            continue
        activity = case.get("activity")
        if (case.get("status") != "pinned" or not isinstance(case.get("base_sha"), str)
                or not v4_activity.SHA.fullmatch(case["base_sha"])
                or not isinstance(case.get("head_sha"), str)
                or not v4_activity.SHA.fullmatch(case["head_sha"])
                or case["base_sha"] == case["head_sha"] or not isinstance(activity, dict)
                or not isinstance(activity.get("submitted_reviews"), dict)
                or set(activity["submitted_reviews"]) != set(ACTIVITY_STATES)
                or any(type(count) is not int or count < 0 for count in activity["submitted_reviews"].values())
                or type(activity.get("inline_comments")) is not int or activity["inline_comments"] < 0
                or type(activity.get("has_submitted_human_review")) is not bool
                or activity["has_submitted_human_review"] != (sum(activity["submitted_reviews"].values()) > 0)):
            raise ReportError("public-review sample lacks verified revisions or activity")
        if (case.get("id") != case["repository"].replace("/", "-") + f"-{case['pull_request']}"
                or case.get("url") != f"https://github.com/{case['repository']}/pull/{case['pull_request']}"
                or not isinstance(case.get("merged_at"), str)
                or not v4_activity.DATE.fullmatch(case["merged_at"])
                or not v4_activity.FIRST_MERGE <= case["merged_at"] < v4_activity.AFTER_LAST_MERGE
                or case.get("anchor_kind") not in (
                    "submitted_review", "inline_review_comment", "no_recorded_human_review"
                ) or (case.get("anchor_at") is not None
                      and (not isinstance(case["anchor_at"], str)
                           or not v4_activity.DATE.fullmatch(case["anchor_at"])
                           or case["anchor_at"] > case["merged_at"]))
                or (case["anchor_kind"] == "submitted_review"
                    and not activity["has_submitted_human_review"])
                or (case["anchor_kind"] == "inline_review_comment"
                    and not activity["inline_comments"]) or
                (case.get("anchor_kind") == "no_recorded_human_review")
                != (case.get("anchor_at") is None)
                or (case["anchor_at"] is None and (activity["has_submitted_human_review"]
                                                   or activity["inline_comments"]))):
            raise ReportError("review-activity chronology or identity is inconsistent")
        comparison = (case["repository"], case["base_sha"], case["head_sha"])
        if comparison in comparisons:
            raise ReportError("public-review sample repeats a Git comparison")
        comparisons.add(comparison)
        pinned.append(case)
    if (len(repos) < min_repos or len({case["repository"] for case in pinned}) < min_repos
            or len(pinned) != sample["pinned_count"]
            or dict(sorted(reasons.items())) != sample["gaps"]):
        raise ReportError("public-review sample counts or repository coverage differ")
    return pinned


def plan(sample, repository_paths, min_pinned=v4_activity.TARGET_PINNED, min_repos=5):
    """Produce <=64-case private, no-checkout manifests for the trusted binary."""
    cases = _validate_sample(sample, min_pinned, min_repos)
    repos = {case["repository"] for case in cases}
    if not isinstance(repository_paths, dict) or set(repository_paths) != repos:
        raise ReportError("private Git object directories must cover every pinned repository")
    paths = {}
    for repo, value in repository_paths.items():
        if not isinstance(value, str) or not Path(value).is_absolute():
            raise ReportError("Git object directory must be an absolute private path")
        path = Path(value).resolve()
        if not path.is_dir():
            raise ReportError("Git object directory unavailable")
        paths[repo] = str(path)
    entries = [{"id": case["id"], "repository": paths[case["repository"]],
                "base_sha": case["base_sha"], "head_sha": case["head_sha"],
                "split": "observational"} for case in sorted(cases, key=lambda value: value["id"])]
    chunks = [entries[index:index + v4_corpus.MAX_CASES]
              for index in range(0, len(entries), v4_corpus.MAX_CASES)]
    if len(chunks) > 1 and len(chunks[-1]) == 1:
        chunks[-1].insert(0, chunks[-2].pop())
    if any(not 2 <= len(chunk) <= v4_corpus.MAX_CASES for chunk in chunks):
        raise ReportError("cannot construct bounded observational shards")
    return [{"format_version": 1, "cases": chunk} for chunk in chunks]


def _snapshot(entry, case):
    snapshot = entry.get("snapshot")
    if not isinstance(snapshot, dict) or snapshot.get("schema_version") != "0.4.0":
        raise ReportError("assessment snapshot has an unexpected schema")
    comparison = snapshot.get("comparison")
    assessment = snapshot.get("assessment")
    coverage = snapshot.get("coverage")
    if (not isinstance(comparison, dict)
            or any(not isinstance(comparison.get(key), dict)
                   or comparison[key].get("resolved_sha") != case[key + "_sha"]
                   for key in ("base", "head"))
            or not isinstance(assessment, dict)
            or assessment.get("risk_severity") not in RISK_TIERS
            or assessment.get("review_load_tier") not in LOAD_TIERS
            or not isinstance(coverage, dict) or not isinstance(coverage.get("gaps"), list)
            or not isinstance(snapshot.get("report_gaps"), list)
            or not isinstance(snapshot.get("reports"), list)
            or any(not isinstance(gap, dict) for gap in coverage["gaps"] + snapshot["report_gaps"])
            or (not snapshot["reports"] and not any(gap.get("reason") == "not_provided"
                                                   for gap in snapshot["report_gaps"]))
            or entry.get("gap_counts") != {"file": len(coverage["gaps"]),
                                            "report": len(snapshot["report_gaps"])}):
        raise ReportError("assessment snapshot contradicts its pinned case or coverage")
    return snapshot


def _validate_results(sample, entries, min_pinned, min_repos):
    pinned = _validate_sample(sample, min_pinned, min_repos)
    selected = {case["id"]: case for case in pinned}
    results = {}
    for row in entries:
        if not isinstance(row, dict) or not isinstance(row.get("id"), str):
            raise ReportError("invalid assessment row")
        case = selected.get(row["id"])
        if (case is None or row["id"] in results or row.get("split") != "observational"
                or row.get("base_sha") != case["base_sha"]
                or row.get("head_sha") != case["head_sha"]):
            raise ReportError("duplicate, unexpected or mismatched assessment")
        if row.get("status") == "assessed":
            _snapshot(row, case)
        elif (row.get("status") != "gap" or "snapshot" in row
              or not isinstance(row.get("reason"), str) or not row["reason"]):
            raise ReportError("an assessment gap needs a reason and no fabricated snapshot")
        results[row["id"]] = row
    if set(results) != set(selected):
        raise ReportError("missing assessment for a selected pinned revision")
    return results


def _lines_bucket(lines):
    if lines < 25:
        return "0-24"
    if lines < 75:
        return "25-74"
    if lines < 200:
        return "75-199"
    return "200+"


def _stratum(rows):
    change = sum(case["activity"]["submitted_reviews"]["CHANGES_REQUESTED"] > 0
                 for case, _, _ in rows)
    inline = sum(case["activity"]["inline_comments"] > 0 for case, _, _ in rows)
    return {"case_count": len(rows),
            "change_request_observed": v4_study._rate(change, len(rows)),
            "inline_comment_observed": v4_study._rate(inline, len(rows))}


def summarize(sample, entries, min_pinned=v4_activity.TARGET_PINNED, min_repos=5):
    """Report observed events only on paired assessed, size-measured cases."""
    results = _validate_results(sample, entries, min_pinned, min_repos)
    selected = sample["cases"]

    def group(cases):
        pinned = [case for case in cases if case["status"] == "pinned"]
        missing = Counter(case["reason"] for case in cases if case["status"] == "gap")
        failures = Counter(results[case["id"]]["reason"] for case in pinned
                           if results[case["id"]]["status"] == "gap")
        measured = []
        absent_size = 0
        native_gap = report_gap = 0
        unreliable_native = 0
        for case in pinned:
            entry = results[case["id"]]
            if entry["status"] != "assessed":
                continue
            snapshot = entry["snapshot"]
            native_gap += bool(snapshot["coverage"]["gaps"])
            report_gap += bool(snapshot["report_gaps"])
            if any(gap.get("reason") not in NON_FATAL_NATIVE_GAPS
                   for gap in snapshot["coverage"]["gaps"]):
                unreliable_native += 1
                continue
            metrics = v4_study._measurements(entry)
            if metrics is None:
                absent_size += 1
                continue
            if (case["activity"]["has_submitted_human_review"]
                    or case["activity"]["inline_comments"] > 0):
                measured.append((case, snapshot["assessment"], metrics[1]))
        return {
            "selected": len(cases), "pinned": len(pinned), "acquisition_gaps": dict(sorted(missing.items())),
            "assessment_gaps": dict(sorted(failures.items())),
            "assessed": len(pinned) - sum(failures.values()),
            "cases_with_native_gaps": native_gap, "cases_with_report_gaps": report_gap,
            "cases_with_unreliable_native_coverage": unreliable_native,
            "missing_size_baseline": absent_size,
            "unreviewed_or_unclassified": sum(not (case["activity"]["has_submitted_human_review"]
                                                   or case["activity"]["inline_comments"] > 0)
                                            for case in pinned),
            "reviewed_and_measured": len(measured),
            **_stratum(measured),
            "risk": {tier: _stratum([row for row in measured if row[1]["risk_severity"] == tier])
                     for tier in RISK_TIERS},
            "review_load": {tier: _stratum([row for row in measured if row[1]["review_load_tier"] == tier])
                            for tier in LOAD_TIERS},
            "baseline_changed_lines": {
                bucket: _stratum([row for row in measured if _lines_bucket(row[2]) == bucket])
                for bucket in ("0-24", "25-74", "75-199", "200+")
            },
        }

    return {"format_version": 2, "metric_definition": "observed subsequent human review activity on pinned revisions",
            "sample_sha256": _digest(sample), "overall": group(selected),
            "by_repository": {repo: group([case for case in selected if case["repository"] == repo])
                              for repo in sorted({case["repository"] for case in selected})},
            "limitations": ["Review states and comments are not independently verified priority or effort labels",
                            "Absence of a submitted human review is unknown, not routine or safe",
                            "Final-base merge ancestor is not a recorded contemporaneous PR base",
                            "Descriptive Wilson intervals do not account for within-project dependence",
                            "Only merged PRs in a fixed window are sampled; no merge or defect prediction"]}


def _manifest_bytes(manifest):
    return (json.dumps(manifest, sort_keys=True, indent=2) + "\n").encode("utf-8")


def load_results(sample, manifest_dir, assessment_dir,
                 min_pinned=v4_activity.TARGET_PINNED, min_repos=5):
    """Verify every original shard and snapshot before producing any statistics."""
    chunks = sorted(manifest_dir.glob("shard-*.json"))
    pinned = _validate_sample(sample, min_pinned, min_repos)
    by_id = {case["id"]: case for case in pinned}
    parsed = [_read(path, MAX_SAMPLE_BYTES, return_bytes=True) for path in chunks]
    objects = [value for value, _ in parsed]
    paths = {}
    for chunk in objects:
        if not isinstance(chunk, dict) or not isinstance(chunk.get("cases"), list):
            raise ReportError("invalid observational manifest shard")
        for row in chunk["cases"]:
            if not isinstance(row, dict) or row.get("id") not in by_id:
                raise ReportError("manifest references an unknown pinned revision")
            repo = by_id[row["id"]]["repository"]
            if not isinstance(row.get("repository"), str):
                raise ReportError("manifest lacks a private Git object directory")
            if repo in paths and paths[repo] != row["repository"]:
                raise ReportError("manifest paths changed between shards")
            paths[repo] = row["repository"]
    if (not chunks or [path.name for path in chunks] != [
        f"shard-{index:03d}.json" for index in range(len(chunks))
    ] or objects != plan(sample, paths, min_pinned, min_repos)):
        raise ReportError("missing, extra or changed observational manifests")
    if {path.name for path in assessment_dir.iterdir()} != {path.name for path in chunks}:
        raise ReportError("missing or extra assessment shards")
    entries = []
    for index, chunk in enumerate(chunks):
        result = _read(assessment_dir / chunk.name, MAX_ASSESSMENT_BYTES)
        if (not isinstance(result, dict) or result.get("format_version") != 1
                or result.get("manifest_sha256") != hashlib.sha256(parsed[index][1]).hexdigest()
                or not isinstance(result.get("cases"), list)
                or len(result["cases"]) != len(objects[index]["cases"])):
            raise ReportError("missing or mismatched assessment shard")
        if (result.get("status") == "collected") != all(
            row.get("status") == "assessed" for row in result["cases"]
        ) or result.get("status") not in ("collected", "incomplete"):
            raise ReportError("assessment shard status contradicts case coverage")
        entries.extend(result["cases"])
    return summarize(sample, entries, min_pinned, min_repos)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("plan", "report"))
    parser.add_argument("--sample", type=Path, required=True)
    parser.add_argument("--repos", type=Path)
    parser.add_argument("--manifest-dir", type=Path, required=True)
    parser.add_argument("--assessment-dir", type=Path)
    args = parser.parse_args(argv)
    try:
        sample = _read(args.sample, MAX_SAMPLE_BYTES)
        if args.mode == "plan":
            if not args.repos or args.assessment_dir:
                raise ReportError("planning needs only --repos")
            paths = _read(args.repos, MAX_PATH_MAP_BYTES)
            chunks = plan(sample, paths)
            if args.manifest_dir.exists() and any(args.manifest_dir.iterdir()):
                raise ReportError("private manifest directory must be empty")
            args.manifest_dir.mkdir(parents=True, exist_ok=True)
            for index, chunk in enumerate(chunks):
                (args.manifest_dir / f"shard-{index:03d}.json").write_bytes(_manifest_bytes(chunk))
            print(f"planned {len(chunks)} bounded observational shards", file=sys.stderr)
        else:
            if args.repos or not args.assessment_dir:
                raise ReportError("reporting needs only --assessment-dir")
            print(json.dumps(load_results(sample, args.manifest_dir, args.assessment_dir),
                             sort_keys=True, indent=2))
    except (ReportError, OSError, TypeError, ValueError) as error:
        print("error: " + str(error), file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
