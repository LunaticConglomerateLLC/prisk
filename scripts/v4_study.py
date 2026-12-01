"""Blind reviewer packet and held-out review-priority calibration pilot.

No reviewer labels or assessment snapshots are shipped with this module. The
coordinator supplies private input files; only aggregate statistics are emitted.
Review priority is not a defect or merge-readiness prediction.
"""

import argparse
import hashlib
import json
import math
import re
import sys
from pathlib import Path


SHA = re.compile(r"[0-9a-f]{40}\Z")
REVIEWER_CODE = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,47}\Z")
PRIORITIES = {"yes", "no", "unrateable"}
LOADS = {"trivial", "small", "medium", "large", "unrateable"}
ENGINE_LOADS = {"trivial", "small", "medium", "large", "very_large"}
REASONS = {"insufficient_context", "time_limit", "inaccessible_diff", "other"}
RISK_TIERS = {"none": 0, "low": 1, "medium": 2, "high": 3}
RISK_THRESHOLDS = ("high", "medium")
BASELINE_THRESHOLDS = tuple((lines, files) for lines in (25, 75, 200) for files in (2, 5, 10))
FPR_CAP = 0.25
MAX_SAMPLE_BYTES = 1024 * 1024
MAX_ASSESSMENTS_BYTES = 16 * 1024 * 1024
MAX_RATINGS_BYTES = 1024 * 1024
MAX_FROZEN_BYTES = 64 * 1024


class StudyError(ValueError):
    """The study has incomplete, incompatible or unverified inputs."""


def _digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":"),
                                     ensure_ascii=True).encode("ascii")).hexdigest()


def _case_map(sample):
    if (not isinstance(sample, dict) or type(sample.get("format_version")) is not int
            or sample["format_version"] != 1):
        raise StudyError("invalid frozen public sample")
    cases = sample.get("cases")
    if not isinstance(cases, list) or not 2 <= len(cases) <= 64:
        raise StudyError("the sample needs 2 to 64 pinned cases")
    selected = {}
    comparisons = set()
    splits = set()
    for case in cases:
        if not isinstance(case, dict):
            raise StudyError("invalid public case")
        case_id, repo = case.get("id"), case.get("repository")
        base, head, split = case.get("base_sha"), case.get("head_sha"), case.get("split")
        if (not isinstance(case_id, str) or not REVIEWER_CODE.fullmatch(case_id)
                or case_id in selected or not isinstance(repo, str)
                or not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo)
                or any(component in (".", "..") for component in repo.split("/"))
                or not isinstance(base, str) or not SHA.fullmatch(base)
                or not isinstance(head, str) or not SHA.fullmatch(head) or base == head
                or split not in ("development", "holdout")
                or (repo, base, head) in comparisons):
            raise StudyError("case IDs, repositories, Git revisions and splits must be unique and pinned")
        selected[case_id] = case
        comparisons.add((repo, base, head))
        splits.add(split)
    if splits != {"development", "holdout"}:
        raise StudyError("both study splits are required")
    return selected


def _validate_frozen(sample, frozen):
    expected = {"format_version", "sample_sha256", "assessments_sha256",
                "development_labels_sha256", "risk_threshold", "baseline_threshold",
                "development_fpr_cap"}
    if (not isinstance(frozen, dict) or set(frozen) != expected
            or type(frozen["format_version"]) is not int or frozen["format_version"] != 1
            or frozen["development_fpr_cap"] != FPR_CAP
            or frozen["risk_threshold"] not in (*RISK_THRESHOLDS, None)
            or (frozen["baseline_threshold"] is not None
                and frozen["baseline_threshold"] not in (
                    {"lines": lines, "files": files} for lines, files in BASELINE_THRESHOLDS
                ))
            or any(not isinstance(frozen[name], str) or not re.fullmatch(r"[0-9a-f]{64}", frozen[name])
                   for name in ("sample_sha256", "assessments_sha256", "development_labels_sha256"))
            or frozen["sample_sha256"] != _digest(sample)):
        raise StudyError("invalid frozen development calibration")


def review_packet(sample, split, frozen=None):
    """Make a diff-only packet; withhold the holdout until thresholds freeze."""
    cases = _case_map(sample)
    if split == "holdout":
        _validate_frozen(sample, frozen)
    elif split != "development":
        raise StudyError("unknown study split")
    packet = [{"case_id": case_id,
               "diff_url": f'https://github.com/{case["repository"]}/compare/'
                           f'{case["base_sha"]}...{case["head_sha"]}'}
              for case_id, case in cases.items() if case["split"] == split]
    packet.sort(key=lambda case: hashlib.sha256(
        ("prisk-v4-blind-packet-v1/" + case["case_id"]).encode("ascii")
    ).hexdigest())
    return {"format_version": 1, "cases": packet}


def _assessment_map(sample, assessments):
    cases = _case_map(sample)
    if (not isinstance(assessments, dict) or type(assessments.get("format_version")) is not int
            or assessments["format_version"] != 1
            or assessments.get("status") not in ("collected", "incomplete")
            or not isinstance(assessments.get("cases"), list)
            or len(assessments["cases"]) != len(cases)):
        raise StudyError("assessment collection does not cover the frozen sample")
    matched = {}
    for entry in assessments["cases"]:
        if not isinstance(entry, dict) or not isinstance(entry.get("id"), str):
            raise StudyError("invalid assessment case")
        case_id = entry["id"]
        if case_id not in cases or case_id in matched:
            raise StudyError("assessment case does not match the sample")
        case = cases[case_id]
        if any(entry.get(key) != case.get(key) for key in ("base_sha", "head_sha", "split")):
            raise StudyError("assessment revision or split differs from the frozen sample")
        if entry.get("status") == "assessed":
            snapshot = entry.get("snapshot")
            gap_counts = entry.get("gap_counts")
            if (not isinstance(gap_counts, dict) or set(gap_counts) != {"file", "report"}
                    or any(type(value) is not int or value < 0 for value in gap_counts.values())):
                raise StudyError("invalid assessment gap counts")
            if not isinstance(snapshot, dict) or not isinstance(snapshot.get("assessment"), dict):
                raise StudyError("invalid assessment snapshot")
            if (not isinstance(snapshot["assessment"].get("risk_severity"), str)
                    or snapshot["assessment"]["risk_severity"] not in RISK_TIERS):
                raise StudyError("invalid assessment risk severity")
            if (not isinstance(snapshot["assessment"].get("review_load_tier"), str)
                    or snapshot["assessment"]["review_load_tier"] not in ENGINE_LOADS):
                raise StudyError("invalid assessment review load tier")
            coverage = snapshot.get("coverage")
            native_gaps = coverage.get("gaps") if isinstance(coverage, dict) else None
            report_gaps = snapshot.get("report_gaps")
            reports = snapshot.get("reports")
            if (not isinstance(native_gaps, list) or not isinstance(report_gaps, list)
                    or not isinstance(reports, list)
                    or any(not isinstance(gap, dict) for gap in native_gaps + report_gaps)):
                raise StudyError("assessment snapshot lacks explicit native or report coverage")
            if not reports and not any(gap.get("reason") == "not_provided" for gap in report_gaps):
                raise StudyError("missing external reports require an explicit report gap")
            if gap_counts != {"file": len(native_gaps), "report": len(report_gaps)}:
                raise StudyError("assessment gap counts contradict snapshot coverage")
            comparison = snapshot.get("comparison", {})
            if (not isinstance(comparison, dict)
                    or not isinstance(comparison.get("base"), dict)
                    or not isinstance(comparison.get("head"), dict)
                    or comparison["base"].get("resolved_sha") != case["base_sha"]
                    or comparison["head"].get("resolved_sha") != case["head_sha"]):
                raise StudyError("assessment snapshot has mismatched Git revisions")
        elif (entry.get("status") != "gap" or "snapshot" in entry
              or not isinstance(entry.get("reason"), str) or not entry["reason"]):
            raise StudyError("failed assessment cases must remain explicit gaps")
        matched[case_id] = entry
    all_assessed = all(entry["status"] == "assessed" for entry in matched.values())
    if (assessments["status"] == "collected") != all_assessed:
        raise StudyError("assessment collection status contradicts case coverage")
    return matched


def _ratings_map(sample, split, reviewers):
    cases = _case_map(sample)
    expected = {case_id for case_id, case in cases.items() if case["split"] == split}
    if not isinstance(reviewers, list) or len(reviewers) != 2:
        raise StudyError("exactly two independent reviewer files are required per split")
    codes = set()
    matched = {}
    for reviewer in reviewers:
        if (not isinstance(reviewer, dict)
                or set(reviewer) != {"format_version", "reviewer_code", "consent_to_publish_aggregates", "ratings"}
                or type(reviewer["format_version"]) is not int or reviewer["format_version"] != 1
                or reviewer["consent_to_publish_aggregates"] is not True
                or not isinstance(reviewer["reviewer_code"], str)
                or not REVIEWER_CODE.fullmatch(reviewer["reviewer_code"])
                or reviewer["reviewer_code"] in codes
                or not isinstance(reviewer["ratings"], list)):
            raise StudyError("reviewers must be distinct, consented and use the rating schema")
        codes.add(reviewer["reviewer_code"])
        rows = {}
        for rating in reviewer["ratings"]:
            if not isinstance(rating, dict):
                raise StudyError("invalid review rating")
            case_id = rating.get("case_id")
            priority = rating.get("priority")
            load = rating.get("review_load")
            needs_reason = priority == "unrateable" or load == "unrateable"
            fields = {"case_id", "priority", "review_load", "reason"} if needs_reason else {
                "case_id", "priority", "review_load"
            }
            if (not isinstance(case_id, str) or case_id not in expected or case_id in rows
                    or not isinstance(priority, str) or priority not in PRIORITIES
                    or not isinstance(load, str) or load not in LOADS or set(rating) != fields
                    or (needs_reason and (not isinstance(rating["reason"], str)
                                          or rating["reason"] not in REASONS))):
                raise StudyError("rating is missing, duplicated, outside the split or invalid")
            rows[case_id] = rating
        if set(rows) != expected:
            raise StudyError("each reviewer must rate or explicitly abstain on every case in this split")
        matched[reviewer["reviewer_code"]] = rows
    return matched


def _consensus(cases, reviewers):
    first, second = reviewers.values()
    labels = {}
    for case_id in cases:
        left, right = first[case_id], second[case_id]
        priorities = (left["priority"], right["priority"])
        loads = (left["review_load"], right["review_load"])
        labels[case_id] = {
            "priority": priorities[0] == "yes" if priorities[0] == priorities[1]
            and priorities[0] != "unrateable" else None,
            "priority_disagreement": all(value != "unrateable" for value in priorities)
            and priorities[0] != priorities[1],
            "priority_unrateable": "unrateable" in priorities,
            "load": loads[0] if loads[0] == loads[1] and loads[0] != "unrateable" else None,
            "load_disagreement": all(value != "unrateable" for value in loads) and loads[0] != loads[1],
        }
    return labels


def _measurements(entry):
    if entry["status"] != "assessed":
        return None
    snapshot = entry["snapshot"]
    risk = snapshot["assessment"].get("risk_severity")
    if not isinstance(risk, str) or risk not in RISK_TIERS or not isinstance(snapshot.get("evidence"), list):
        return None
    measured = {}
    for item in snapshot["evidence"]:
        if not isinstance(item, dict) or item.get("metric") not in ("total_lines_changed", "files_changed"):
            continue
        metric = item["metric"]
        raw = item.get("after")
        if (metric in measured or item.get("trust") != "native"
                or item.get("reliability") != "measured" or not isinstance(raw, str)
                or not re.fullmatch(r"[0-9]{1,10}", raw)):
            return None
        measured[metric] = int(raw)
    if set(measured) != {"total_lines_changed", "files_changed"}:
        return None
    return risk, measured["total_lines_changed"], measured["files_changed"]


def _confusion(cases, labels, assessments, predict):
    counts = {"true_positive": 0, "true_negative": 0, "false_positive": 0, "false_negative": 0}
    for case_id in cases:
        label = labels[case_id]["priority"]
        measurements = _measurements(assessments[case_id])
        if label is None or measurements is None:
            continue
        positive = predict(*measurements)
        counts[("true_" if positive == label else "false_") + ("positive" if positive else "negative")] += 1
    return counts


def _rate(numerator, denominator):
    if denominator == 0:
        return {"numerator": numerator, "denominator": 0, "rate": None, "wilson_95": None}
    proportion = numerator / denominator
    z = 1.959963984540054
    factor = 1 + z * z / denominator
    center = (proportion + z * z / (2 * denominator)) / factor
    margin = z * math.sqrt(proportion * (1 - proportion) / denominator + z * z / (4 * denominator ** 2)) / factor
    return {"numerator": numerator, "denominator": denominator, "rate": proportion,
            "wilson_95": [max(0.0, center - margin), min(1.0, center + margin)]}


def _statistics(cases, labels, assessments, predict):
    counts = _confusion(cases, labels, assessments, predict)
    negative = counts["false_positive"] + counts["true_negative"]
    positive = counts["true_positive"] + counts["false_negative"]
    return {"confusion": counts, "false_positive_rate": _rate(counts["false_positive"], negative),
            "missed_priority_rate": _rate(counts["false_negative"], positive)}


def _method_statistics(cases, labels, assessments, predict):
    if predict is None:
        return {"status": "not_calibrated", "reason": "no qualifying development threshold"}
    return _statistics(cases, labels, assessments, predict)


def _coverage_stratum(entry):
    if entry["status"] != "assessed":
        return "assessment_unavailable"
    native = bool(entry["snapshot"]["coverage"]["gaps"])
    report = bool(entry["snapshot"]["report_gaps"])
    if native and report:
        return "native_and_report_gaps"
    if native:
        return "native_gaps_only"
    if report:
        return "report_gaps_only"
    return "no_reported_gaps"


def _select(candidates, cases, labels, assessments):
    choices = []
    for index, (candidate, predict) in enumerate(candidates):
        stats = _statistics(cases, labels, assessments, predict)
        fpr = stats["false_positive_rate"]
        missed = stats["missed_priority_rate"]
        if (fpr["rate"] is not None and missed["rate"] is not None
                and fpr["rate"] <= FPR_CAP):
            # Maximize sensitivity, then minimize FPR, then fixed candidate order.
            choices.append((missed["rate"], fpr["rate"], index, candidate))
    return min(choices)[-1] if choices else None


def _candidates():
    risks = [(tier, lambda risk, lines, files, tier=tier: RISK_TIERS[risk] >= RISK_TIERS[tier])
             for tier in RISK_THRESHOLDS]
    baselines = [({"lines": lines, "files": files},
                  lambda risk, changed, count, lines=lines, files=files:
                  changed >= lines or count >= files)
                 for lines, files in BASELINE_THRESHOLDS]
    return risks, baselines


def freeze(sample, assessments, development_ratings):
    """Choose predeclared candidates using development-only consensus."""
    cases = _case_map(sample)
    results = _assessment_map(sample, assessments)
    reviewer_rows = _ratings_map(sample, "development", development_ratings)
    development = [case_id for case_id, case in cases.items() if case["split"] == "development"]
    labels = _consensus(development, reviewer_rows)
    risks, baselines = _candidates()
    return {"format_version": 1, "sample_sha256": _digest(sample),
            "assessments_sha256": _digest(assessments),
            "development_labels_sha256": _digest(development_ratings),
            "risk_threshold": _select(risks, development, labels, results),
            "baseline_threshold": _select(baselines, development, labels, results),
            "development_fpr_cap": FPR_CAP}


def _split_report(sample, split, reviewers, assessments, frozen):
    cases = _case_map(sample)
    selected = [case_id for case_id, case in cases.items() if case["split"] == split]
    labels = _consensus(selected, _ratings_map(sample, split, reviewers))
    risks, baselines = _candidates()
    risk_predict = dict(risks).get(frozen["risk_threshold"])
    baseline_predict = next((predict for choice, predict in baselines
                             if choice == frozen["baseline_threshold"]), None)
    if (frozen["risk_threshold"] is not None and risk_predict is None
            or frozen["baseline_threshold"] is not None and baseline_predict is None):
        raise StudyError("frozen thresholds do not match preregistered candidates")
    eligible_load = [case_id for case_id in selected if labels[case_id]["load"] is not None
                     and assessments[case_id]["status"] == "assessed"
                     and isinstance(assessments[case_id]["snapshot"]["assessment"].get("review_load_tier"), str)
                     and assessments[case_id]["snapshot"]["assessment"].get("review_load_tier") in LOADS
                     and assessments[case_id]["snapshot"]["assessment"].get("review_load_tier") != "unrateable"]
    matching_load = sum(labels[case_id]["load"] ==
                        assessments[case_id]["snapshot"]["assessment"]["review_load_tier"]
                        for case_id in eligible_load)

    def stratum(group):
        return {"case_count": len(group),
                "cases_without_assessment_or_baseline": sum(_measurements(assessments[case_id]) is None
                                                            for case_id in group),
                "cases_with_unknown_priority": sum(labels[case_id]["priority"] is None for case_id in group),
                "prisk": _method_statistics(group, labels, assessments, risk_predict),
                "baseline": _method_statistics(group, labels, assessments, baseline_predict)}

    projects = sorted({case["repository"] for case in cases.values()})
    coverage_groups = ("native_and_report_gaps", "native_gaps_only", "report_gaps_only",
                       "no_reported_gaps", "assessment_unavailable")
    return {
        "case_count": len(selected),
        "cases_without_assessment_or_baseline": sum(_measurements(assessments[case_id]) is None
                                                    for case_id in selected),
        "cases_with_native_gaps": sum(assessments[case_id]["status"] == "assessed"
                                      and bool(assessments[case_id]["snapshot"]["coverage"]["gaps"])
                                      for case_id in selected),
        "cases_with_report_gaps": sum(assessments[case_id]["status"] == "assessed"
                                      and bool(assessments[case_id]["snapshot"]["report_gaps"])
                                      for case_id in selected),
        "cases_with_priority_disagreement": sum(labels[case_id]["priority_disagreement"] for case_id in selected),
        "cases_with_unrateable_priority": sum(labels[case_id]["priority_unrateable"] for case_id in selected),
        "cases_with_unknown_priority": sum(labels[case_id]["priority"] is None for case_id in selected),
        "cases_with_unmatched_load_tier": sum(assessments[case_id]["status"] == "assessed"
                                              and assessments[case_id]["snapshot"]["assessment"]["review_load_tier"]
                                              == "very_large" for case_id in selected),
        "load_consensus": {"count": len(eligible_load), "matches": matching_load,
                           "mismatches": len(eligible_load) - matching_load,
                           "unknown": len(selected) - len(eligible_load)},
        "prisk": _method_statistics(selected, labels, assessments, risk_predict),
        "baseline": _method_statistics(selected, labels, assessments, baseline_predict),
        "breakdowns": {
            "by_project": {repo: stratum([case_id for case_id in selected
                                          if cases[case_id]["repository"] == repo]) for repo in projects},
            "by_coverage": {name: stratum([case_id for case_id in selected
                                           if _coverage_stratum(assessments[case_id]) == name])
                            for name in coverage_groups},
        },
    }


def report(sample, assessments, development_ratings, holdout_ratings, frozen):
    """Compute matched holdout statistics without retuning or leaking ratings."""
    _validate_frozen(sample, frozen)
    if (frozen["assessments_sha256"] != _digest(assessments)
            or frozen["development_labels_sha256"] != _digest(development_ratings)):
        raise StudyError("study inputs changed after development thresholds were frozen")
    results = _assessment_map(sample, assessments)
    if set(_ratings_map(sample, "development", development_ratings)) != set(
        _ratings_map(sample, "holdout", holdout_ratings)
    ):
        raise StudyError("holdout ratings must come from the same two reviewers")
    cases = _case_map(sample)
    development = [case_id for case_id, case in cases.items() if case["split"] == "development"]
    labels = _consensus(development, _ratings_map(sample, "development", development_ratings))
    risk_candidates, baseline_candidates = _candidates()
    if (frozen["risk_threshold"] != _select(risk_candidates, development, labels, results)
            or frozen["baseline_threshold"] != _select(baseline_candidates, development, labels, results)):
        raise StudyError("frozen thresholds differ from the development selection")
    return {
        "format_version": 1,
        "sample_sha256": frozen["sample_sha256"],
        "freeze_sha256": _digest(frozen),
        "metric_definition": "review-priority concern relative to two blinded reviewer ratings, not defects",
        "chosen_thresholds": {"risk": frozen["risk_threshold"],
                              "baseline": frozen["baseline_threshold"],
                              "development_fpr_cap": FPR_CAP},
        "development_candidates": {
            "risk": [{"threshold": choice, **_statistics(development, labels, results, predict)}
                     for choice, predict in risk_candidates],
            "baseline": [{"threshold": choice, **_statistics(development, labels, results, predict)}
                         for choice, predict in baseline_candidates],
        },
        "development": _split_report(sample, "development", development_ratings, results, frozen),
        "holdout": _split_report(sample, "holdout", holdout_ratings, results, frozen),
        "competitor": {"status": "not_evaluated", "reason": "This pilot uses a same-snapshot size baseline"},
        "limitations": ["The selected sample may not represent other projects or unmerged PRs",
                        "Unresolved disagreement and abstentions excluded from denominators",
                        "Native and report coverage gaps remain visible; no merge or defect prediction"],
    }


def _read_json(path, limit):
    try:
        with Path(path).open("rb") as source:
            contents = source.read(limit + 1)
    except OSError as error:
        raise StudyError("study input unavailable") from error
    if len(contents) > limit:
        raise StudyError("study input exceeds its size bound")

    def unique_fields(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError("duplicate key")
            result[key] = value
        return result

    def reject_constant(value):
        raise ValueError("nonfinite value")

    try:
        return json.loads(contents, object_pairs_hook=unique_fields, parse_constant=reject_constant)
    except (UnicodeError, ValueError, RecursionError) as error:
        raise StudyError("study input is not valid UTF-8 JSON with unique keys") from error


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("packet", "freeze", "report"))
    parser.add_argument("--sample", type=Path, required=True)
    parser.add_argument("--split", choices=("development", "holdout"), default="development")
    parser.add_argument("--assessments", type=Path)
    parser.add_argument("--ratings-dev", type=Path, action="append", default=[])
    parser.add_argument("--ratings-holdout", type=Path, action="append", default=[])
    parser.add_argument("--frozen", type=Path)
    args = parser.parse_args(argv)
    try:
        sample = _read_json(args.sample, MAX_SAMPLE_BYTES)
        if args.mode == "packet":
            frozen = _read_json(args.frozen, MAX_FROZEN_BYTES) if args.frozen else None
            outcome = review_packet(sample, args.split, frozen)
        else:
            if not args.assessments:
                raise StudyError("assessment collection is required")
            assessments = _read_json(args.assessments, MAX_ASSESSMENTS_BYTES)
            dev = [_read_json(path, MAX_RATINGS_BYTES) for path in args.ratings_dev]
            if args.mode == "freeze":
                if args.ratings_holdout or args.frozen:
                    raise StudyError("holdout labels must not be supplied during development freeze")
                outcome = freeze(sample, assessments, dev)
            else:
                if not args.frozen:
                    raise StudyError("frozen development thresholds are required")
                holdout = [_read_json(path, MAX_RATINGS_BYTES) for path in args.ratings_holdout]
                outcome = report(sample, assessments, dev, holdout,
                                 _read_json(args.frozen, MAX_FROZEN_BYTES))
    except StudyError as error:
        print("error: " + str(error), file=sys.stderr)
        return 2
    print(json.dumps(outcome, sort_keys=True, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
