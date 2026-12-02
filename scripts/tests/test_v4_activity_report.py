"""Matched observable review-activity tables, never proxy false-positive rates."""

import copy
import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from scripts import v4_activity_report as study, v4_study


BASE = "a" * 40
HEAD = "b" * 40


class ActivityReportTests(unittest.TestCase):
    def setUp(self):
        self.repo = "pallets/click"
        self.cases = [self.case(1, True, 1, 0), self.case(2, True, 0, 1),
                      self.case(3, False, 0, 0), self.case(4, True, 0, 0)]
        self.sample = {"format_version": 2, "selection_seed": "fixed", "merged_window": "2026",
                       "per_repository": 4, "eligible_counts": {self.repo: 200},
                       "selected_count": 4, "pinned_count": 4, "gaps": {}, "cases": self.cases}
        self.temp = tempfile.TemporaryDirectory(prefix="prisk-observed-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.repo_dir = self.root / "objects"
        self.repo_dir.mkdir()

    def case(self, number, reviewed, changed, commented):
        return {"id": f"pallets-click-{number}", "repository": self.repo,
                "license": "BSD-3-Clause", "pull_request": number,
                "url": f"https://github.com/{self.repo}/pull/{number}",
                "merged_at": "2026-05-04T12:00:00Z", "status": "pinned",
                "base_sha": BASE, "head_sha": f"{number:040x}",
                "anchor_at": "2026-05-02T11:00:00Z" if reviewed else None,
                "anchor_kind": "submitted_review" if reviewed else "no_recorded_human_review",
                "activity": {"has_submitted_human_review": reviewed,
                             "submitted_reviews": {"APPROVED": 1 if reviewed and not changed else 0,
                                                   "CHANGES_REQUESTED": changed, "COMMENTED": 0},
                             "inline_comments": commented}}

    def row(self, case, risk, load, lines):
        snapshot = {"schema_version": "0.4.0",
                    "comparison": {"base": {"resolved_sha": case["base_sha"]},
                                   "head": {"resolved_sha": case["head_sha"]}},
                    "assessment": {"risk_severity": risk, "review_load_tier": load},
                    "coverage": {"gaps": [{"reason": "unsupported"}]},
                    "report_gaps": [{"reason": "not_provided"}], "reports": [],
                    "evidence": [
                        {"metric": "total_lines_changed", "after": str(lines), "trust": "native",
                         "reliability": "measured"},
                        {"metric": "files_changed", "after": "2", "trust": "native",
                         "reliability": "measured"}]}
        return {"id": case["id"], "status": "assessed", "split": "observational",
                "base_sha": case["base_sha"], "head_sha": case["head_sha"],
                "snapshot": snapshot, "gap_counts": {"file": 1, "report": 1}}

    def rows(self):
        return [self.row(case, *metrics) for case, metrics in zip(self.cases, [
            ("high", "large", 75), ("low", "small", 5), ("medium", "medium", 28),
            ("high", "trivial", 10)
        ])]

    def test_matched_reviewed_denominators_are_not_clean_labels(self):
        result = study.summarize(self.sample, self.rows(), min_pinned=2, min_repos=1)
        overall = result["overall"]
        self.assertEqual(overall["selected"], 4)
        self.assertEqual(overall["reviewed_and_measured"], 3)
        self.assertEqual(overall["unreviewed_or_unclassified"], 1)
        self.assertEqual(overall["change_request_observed"]["numerator"], 1)
        self.assertEqual(overall["change_request_observed"]["denominator"], 3)
        self.assertEqual(overall["inline_comment_observed"]["numerator"], 1)
        self.assertEqual(overall["risk"]["high"]["change_request_observed"]["denominator"], 2)
        self.assertEqual(overall["baseline_changed_lines"]["75-199"]["change_request_observed"]["denominator"], 1)
        self.assertNotIn("false_positive_rate", json.dumps(result))
        self.assertNotIn('"priority":', json.dumps(result))

    def test_missing_size_is_excluded_from_both_methods_and_reported(self):
        rows = self.rows()
        rows[0]["snapshot"]["evidence"] = []
        result = study.summarize(self.sample, rows, min_pinned=2, min_repos=1)
        self.assertEqual(result["overall"]["reviewed_and_measured"], 2)
        self.assertEqual(result["overall"]["missing_size_baseline"], 1)
        self.assertEqual(result["overall"]["risk"]["high"]["change_request_observed"]["denominator"], 1)

    def test_incomplete_native_coverage_excludes_both_paired_signals(self):
        for reason in ("parse_failure", "timeout", "size_exceeded", "file_count_exceeded",
                       "future_unrecognized_gap"):
            with self.subTest(reason=reason):
                rows = self.rows()
                rows[0]["snapshot"]["coverage"]["gaps"].append({"reason": reason})
                rows[0]["gap_counts"]["file"] = 2
                result = study.summarize(self.sample, rows, min_pinned=2, min_repos=1)
                overall = result["overall"]
                self.assertEqual(overall["assessed"], 4)
                self.assertEqual(overall["cases_with_unreliable_native_coverage"], 1)
                self.assertEqual(overall["reviewed_and_measured"], 2)
                self.assertEqual(overall["change_request_observed"]["numerator"], 0)
                self.assertEqual(overall["change_request_observed"]["denominator"], 2)
                self.assertEqual(overall["baseline_changed_lines"]["75-199"]
                                 ["change_request_observed"]["denominator"], 0)

    def test_inline_only_review_is_included_without_guessing_priority(self):
        sample = copy.deepcopy(self.sample)
        activity = sample["cases"][2]["activity"]
        activity["inline_comments"] = 1
        sample["cases"][2]["anchor_at"] = "2026-05-02T11:00:00Z"
        sample["cases"][2]["anchor_kind"] = "inline_review_comment"
        result = study.summarize(sample, self.rows(), min_pinned=2, min_repos=1)["overall"]
        self.assertEqual(result["reviewed_and_measured"], 4)
        self.assertEqual(result["inline_comment_observed"]["numerator"], 2)
        self.assertEqual(result["unreviewed_or_unclassified"], 0)

    def test_assessment_gap_and_missing_shard_are_not_converted_to_zeros(self):
        rows = self.rows()
        rows[0] = {"id": self.cases[0]["id"], "status": "gap", "reason": "assessment_timeout",
                   "split": "observational", "base_sha": BASE, "head_sha": self.cases[0]["head_sha"]}
        result = study.summarize(self.sample, rows, min_pinned=2, min_repos=1)
        self.assertEqual(result["overall"]["assessment_gaps"], {"assessment_timeout": 1})
        self.assertEqual(result["overall"]["change_request_observed"]["denominator"], 2)
        with self.assertRaisesRegex(study.ReportError, "missing assessment"):
            study.summarize(self.sample, rows[1:], min_pinned=2, min_repos=1)

    def test_wrong_sha_or_contradictory_snapshot_is_rejected(self):
        rows = self.rows()
        rows[0]["snapshot"]["comparison"]["head"]["resolved_sha"] = "0" * 40
        with self.assertRaises(study.ReportError):
            study.summarize(self.sample, rows, min_pinned=2, min_repos=1)
        rows = self.rows()
        rows[0]["gap_counts"]["file"] = 0
        with self.assertRaises(study.ReportError):
            study.summarize(self.sample, rows, min_pinned=2, min_repos=1)

    def test_revision_history_mismatch_is_not_a_usable_outcome(self):
        sample = copy.deepcopy(self.sample)
        sample["cases"][0]["anchor_at"] = "2027-01-01T00:00:00Z"
        with self.assertRaisesRegex(study.ReportError, "chronology"):
            study.summarize(sample, self.rows(), min_pinned=2, min_repos=1)
        sample = copy.deepcopy(self.sample)
        sample["cases"][0]["activity"]["submitted_reviews"]["CHANGES_REQUESTED"] = 0
        with self.assertRaisesRegex(study.ReportError, "verified revisions"):
            study.summarize(sample, self.rows(), min_pinned=2, min_repos=1)

    def test_plan_produces_bounded_observational_shards_only(self):
        sample = copy.deepcopy(self.sample)
        sample["cases"] = [self.case(n, True, 0, 0) for n in range(1, 131)]
        sample["selected_count"] = sample["pinned_count"] = 130
        sample["per_repository"] = 130
        manifests = study.plan(sample, {self.repo: str(self.repo_dir)}, min_pinned=2, min_repos=1)
        self.assertEqual([len(chunk["cases"]) for chunk in manifests], [64, 64, 2])
        self.assertEqual({row["split"] for chunk in manifests for row in chunk["cases"]},
                         {"observational"})
        with self.assertRaises(study.ReportError):
            study.plan(sample, {self.repo: str(self.root / "missing")}, min_pinned=2, min_repos=1)

    def test_zero_denominators_and_duplicate_rows_are_explicit(self):
        sample = copy.deepcopy(self.sample)
        for case in sample["cases"]:
            case["activity"]["has_submitted_human_review"] = False
            case["activity"]["submitted_reviews"] = dict.fromkeys(
                ("APPROVED", "COMMENTED", "CHANGES_REQUESTED"), 0)
            case["activity"]["inline_comments"] = 0
            case["anchor_kind"] = "no_recorded_human_review"
            case["anchor_at"] = None
        report = study.summarize(sample, self.rows(), min_pinned=2, min_repos=1)
        self.assertIsNone(report["overall"]["change_request_observed"]["rate"])
        with self.assertRaises(study.ReportError):
            study.summarize(sample, [*self.rows()[:-1], self.rows()[0]], min_pinned=2, min_repos=1)

    def test_private_shard_hash_and_complete_coverage_are_verified(self):
        manifests = self.root / "manifests"
        assessments = self.root / "assessments"
        manifests.mkdir()
        assessments.mkdir()
        path = manifests / "shard-000.json"
        contents = study._manifest_bytes(study.plan(
            self.sample, {self.repo: str(self.repo_dir)}, min_pinned=2, min_repos=1)[0])
        path.write_bytes(contents)
        result = {"format_version": 1, "status": "collected", "cases": self.rows(),
                  "manifest_sha256": hashlib.sha256(contents).hexdigest()}
        assessment = assessments / path.name
        assessment.write_text(json.dumps(result), encoding="utf-8")
        self.assertEqual(study.load_results(
            self.sample, manifests, assessments, min_pinned=2, min_repos=1
        )["overall"]["reviewed_and_measured"], 3)
        result["manifest_sha256"] = "0" * 64
        assessment.write_text(json.dumps(result), encoding="utf-8")
        with self.assertRaisesRegex(study.ReportError, "mismatched"):
            study.load_results(self.sample, manifests, assessments, min_pinned=2, min_repos=1)
        assessment.unlink()
        with self.assertRaisesRegex(study.ReportError, "missing or extra"):
            study.load_results(self.sample, manifests, assessments, min_pinned=2, min_repos=1)

    def test_json_duplicate_keys_fail_closed(self):
        duplicate = self.root / "duplicate.json"
        duplicate.write_text('{"format_version": 2, "format_version": 1}', encoding="utf-8")
        with self.assertRaisesRegex(study.ReportError, "unique keys"):
            study._read(duplicate, 1024)


class PublishedStudyTests(unittest.TestCase):
    def test_fixed_public_cohort_and_aggregate_reconcile(self):
        root = Path(__file__).resolve().parents[2]
        sample = study._read(root / "study/public-review-cases.json", study.MAX_SAMPLE_BYTES)
        result = study._read(root / "study/public-review-observed-results.json",
                             study.MAX_ASSESSMENT_BYTES)
        self.assertEqual((root / "study/public-review-observed-results.json").read_bytes(),
                         (root / "docs/reference/public-review-observed-results.json").read_bytes())
        pinned = study._validate_sample(sample, min_pinned=400, min_repos=5)
        self.assertEqual((len(sample["cases"]), len(pinned)), (750, 537))
        self.assertEqual(result["sample_sha256"], study._digest(sample))
        self.assertEqual(result["format_version"], 2)
        overall = result["overall"]
        self.assertEqual((overall["selected"], overall["pinned"], overall["assessed"],
                          overall["reviewed_and_measured"]), (750, 537, 537, 444))
        self.assertEqual(overall["assessment_gaps"], {})
        self.assertEqual(overall["cases_with_native_gaps"], 536)
        self.assertEqual(overall["cases_with_report_gaps"], 537)
        self.assertEqual(overall["cases_with_unreliable_native_coverage"], 0)
        self.assertEqual(overall["unreviewed_or_unclassified"], 93)
        self.assertEqual(overall["missing_size_baseline"], 1)
        projects = result["by_repository"]
        self.assertEqual(set(projects), set(sample["eligible_counts"]))
        for key in ("selected", "pinned", "assessed", "reviewed_and_measured",
                    "cases_with_native_gaps", "cases_with_report_gaps",
                    "unreviewed_or_unclassified", "missing_size_baseline"):
            self.assertEqual(overall[key], sum(project[key] for project in projects.values()), key)
        for metric in ("change_request_observed", "inline_comment_observed"):
            for key in ("numerator", "denominator"):
                self.assertEqual(overall[metric][key], sum(
                    project[metric][key] for project in projects.values()), (metric, key))
            for group in (overall, *projects.values()):
                for category in ("risk", "review_load", "baseline_changed_lines"):
                    self.assertEqual(group[metric]["numerator"], sum(
                        stratum[metric]["numerator"] for stratum in group[category].values()))
                    self.assertEqual(group[metric]["denominator"], sum(
                        stratum[metric]["denominator"] for stratum in group[category].values()))
                    for stratum in group[category].values():
                        self.assertEqual(stratum[metric], v4_study._rate(
                            stratum[metric]["numerator"], stratum["case_count"]))
        reviewed = [case for case in pinned if (case["activity"]["has_submitted_human_review"]
                    or case["activity"]["inline_comments"] > 0)]
        self.assertEqual(len(reviewed), overall["reviewed_and_measured"])
        self.assertEqual(overall["change_request_observed"]["numerator"], sum(
            case["activity"]["submitted_reviews"]["CHANGES_REQUESTED"] > 0
            for case in reviewed))
        self.assertEqual(overall["inline_comment_observed"]["numerator"], sum(
            case["activity"]["inline_comments"] > 0 for case in reviewed))


if __name__ == "__main__":
    unittest.main()
