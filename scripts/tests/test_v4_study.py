"""Synthetic labels test the study protocol; they are not reviewer results."""

import copy
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from scripts import v4_study


def sample_and_assessments():
    cases = []
    assessments = []
    for index, (split, risk, lines, files) in enumerate([
        ("development", "high", 120, 6),
        ("development", "medium", 8, 1),
        ("holdout", "high", 120, 6),
        ("holdout", "low", 8, 1),
    ], start=1):
        case_id = f"test-{index}"
        base, head = f"{index:040x}", f"{index + 10:040x}"
        cases.append({
            "id": case_id, "repository": "tokio-rs/tracing", "pull_request": index,
            "base_sha": base, "head_sha": head, "split": split,
            "url": f"https://github.com/tokio-rs/tracing/pull/{index}",
        })
        assessments.append({
            "id": case_id, "split": split, "base_sha": base, "head_sha": head,
            "status": "assessed", "gap_counts": {"file": 1, "report": 1},
            "snapshot": {
                "comparison": {"base": {"resolved_sha": base}, "head": {"resolved_sha": head}},
                "assessment": {"risk_severity": risk, "review_load_tier": "small"},
                "coverage": {"gaps": [{"path": "src/lib.rs", "reason": "unsupported"}]},
                "reports": [], "report_gaps": [{"reason": "not_provided"}],
                "evidence": [
                    {"metric": "total_lines_changed", "after": str(lines), "trust": "native", "reliability": "measured"},
                    {"metric": "files_changed", "after": str(files), "trust": "native", "reliability": "measured"},
                ],
            },
        })
    sample = {"format_version": 1, "cases": cases}
    results = {"format_version": 1, "status": "collected", "cases": assessments}
    return sample, results


def ratings(sample, split, reviewer_code):
    return {
        "format_version": 1, "reviewer_code": reviewer_code,
        "consent_to_publish_aggregates": True,
        "ratings": [
            {"case_id": case["id"],
             "priority": {"test-1": "yes", "test-2": "no", "test-3": "no", "test-4": "yes"}[case["id"]],
             "review_load": "small"}
            for case in sample["cases"] if case["split"] == split
        ],
    }


class StudyTests(unittest.TestCase):
    def setUp(self):
        self.sample, self.assessments = sample_and_assessments()
        self.dev = [ratings(self.sample, "development", code) for code in ("r1", "r2")]
        self.holdout = [ratings(self.sample, "holdout", code) for code in ("r1", "r2")]

    def test_blind_packet_has_only_case_id_and_pinned_diff_url(self):
        packet = v4_study.review_packet(self.sample, "development")
        self.assertEqual(len(packet["cases"]), 2)
        self.assertEqual(set(packet["cases"][0]), {"case_id", "diff_url"})
        for case in packet["cases"]:
            self.assertRegex(case["diff_url"], r"/compare/[0-9a-f]{40}\.\.\.[0-9a-f]{40}$")
        self.assertNotIn("risk", json.dumps(packet).lower())
        self.assertNotIn("holdout", json.dumps(packet).lower())
        with self.assertRaises(v4_study.StudyError):
            v4_study.review_packet(self.sample, "holdout")

    def test_freeze_requires_two_independent_consented_complete_dev_ratings(self):
        with self.assertRaises(v4_study.StudyError):
            v4_study.freeze(self.sample, self.assessments, self.dev[:1])
        duplicate = copy.deepcopy(self.dev)
        duplicate[1]["reviewer_code"] = "r1"
        with self.assertRaises(v4_study.StudyError):
            v4_study.freeze(self.sample, self.assessments, duplicate)
        unconsented = copy.deepcopy(self.dev)
        unconsented[1]["consent_to_publish_aggregates"] = False
        with self.assertRaises(v4_study.StudyError):
            v4_study.freeze(self.sample, self.assessments, unconsented)
        leaked_holdout = copy.deepcopy(self.dev)
        leaked_holdout[0]["ratings"].append(self.holdout[0]["ratings"][0])
        with self.assertRaises(v4_study.StudyError):
            v4_study.freeze(self.sample, self.assessments, leaked_holdout)

    def test_holdout_requires_the_same_two_reviewers(self):
        frozen = v4_study.freeze(self.sample, self.assessments, self.dev)
        different = copy.deepcopy(self.holdout)
        different[1]["reviewer_code"] = "r3"
        with self.assertRaises(v4_study.StudyError):
            v4_study.report(self.sample, self.assessments, self.dev, different, frozen)

    def test_no_development_negative_class_freezes_no_calibrated_threshold(self):
        no_negatives = copy.deepcopy(self.dev)
        for reviewer in no_negatives:
            for rating in reviewer["ratings"]:
                rating["priority"] = "yes"
        frozen = v4_study.freeze(self.sample, self.assessments, no_negatives)
        self.assertIsNone(frozen["risk_threshold"])
        self.assertIsNone(frozen["baseline_threshold"])
        self.assertEqual(len(v4_study.review_packet(self.sample, "holdout", frozen)["cases"]), 2)
        outcome = v4_study.report(self.sample, self.assessments, no_negatives, self.holdout, frozen)
        self.assertIsNone(outcome["chosen_thresholds"]["risk"])
        self.assertEqual(outcome["holdout"]["prisk"]["status"], "not_calibrated")
        self.assertEqual(outcome["holdout"]["baseline"]["status"], "not_calibrated")

    def test_false_positive_cap_can_reject_only_one_method(self):
        reversed_priorities = copy.deepcopy(self.dev)
        for reviewer in reversed_priorities:
            for rating in reviewer["ratings"]:
                rating["priority"] = "no" if rating["case_id"] == "test-1" else "yes"
        frozen = v4_study.freeze(self.sample, self.assessments, reversed_priorities)
        self.assertIsNone(frozen["risk_threshold"])
        self.assertIsNotNone(frozen["baseline_threshold"])
        result = v4_study.report(self.sample, self.assessments,
                                 reversed_priorities, self.holdout, frozen)
        self.assertEqual(result["holdout"]["prisk"]["status"], "not_calibrated")
        self.assertIn("false_positive_rate", result["holdout"]["baseline"])

    def test_reporting_rejects_replaced_frozen_development_choices(self):
        frozen = v4_study.freeze(self.sample, self.assessments, self.dev)
        altered = copy.deepcopy(frozen)
        altered["risk_threshold"] = "medium"
        with self.assertRaisesRegex(v4_study.StudyError, "frozen thresholds differ"):
            v4_study.report(self.sample, self.assessments, self.dev, self.holdout, altered)
        altered = copy.deepcopy(frozen)
        altered["baseline_threshold"] = {"lines": 200, "files": 10}
        with self.assertRaisesRegex(v4_study.StudyError, "frozen thresholds differ"):
            v4_study.report(self.sample, self.assessments, self.dev, self.holdout, altered)

    def test_holdout_is_locked_and_reports_real_denominators(self):
        frozen = v4_study.freeze(self.sample, self.assessments, self.dev)
        self.assertEqual(frozen["risk_threshold"], "high")
        with self.assertRaises(v4_study.StudyError):
            v4_study.review_packet(self.sample, "holdout", {"risk_threshold": "high"})
        forged = {"sample_sha256": frozen["sample_sha256"], "risk_threshold": "high",
                  "baseline_threshold": {}}
        with self.assertRaises(v4_study.StudyError):
            v4_study.review_packet(self.sample, "holdout", forged)
        packet = v4_study.review_packet(self.sample, "holdout", frozen)
        self.assertEqual(len(packet["cases"]), 2)
        report = v4_study.report(self.sample, self.assessments, self.dev, self.holdout, frozen)
        self.assertEqual(report["chosen_thresholds"]["risk"], "high")
        self.assertEqual(report["chosen_thresholds"]["baseline"], frozen["baseline_threshold"])
        self.assertEqual(report["development_candidates"]["risk"][1]["false_positive_rate"]["numerator"], 1)
        self.assertEqual(report["holdout"]["prisk"]["false_positive_rate"]["numerator"], 1)
        self.assertEqual(report["holdout"]["prisk"]["false_positive_rate"]["denominator"], 1)
        self.assertEqual(report["holdout"]["prisk"]["missed_priority_rate"]["numerator"], 1)
        self.assertEqual(report["holdout"]["baseline"]["false_positive_rate"]["denominator"], 1)
        self.assertNotIn("reviewer_code", json.dumps(report))
        self.assertNotIn('"priority": "yes"', json.dumps(report))

    def test_changed_study_inputs_or_disagreements_never_become_negative_labels(self):
        frozen = v4_study.freeze(self.sample, self.assessments, self.dev)
        changed_assessments = copy.deepcopy(self.assessments)
        changed_assessments["cases"][2]["snapshot"]["assessment"]["risk_severity"] = "none"
        with self.assertRaises(v4_study.StudyError):
            v4_study.report(self.sample, changed_assessments, self.dev, self.holdout, frozen)
        changed_dev = copy.deepcopy(self.dev)
        changed_dev[0]["ratings"][0]["priority"] = "no"
        with self.assertRaises(v4_study.StudyError):
            v4_study.report(self.sample, self.assessments, changed_dev, self.holdout, frozen)
        discordant = copy.deepcopy(self.holdout)
        discordant[1]["ratings"][0]["priority"] = "yes"
        result = v4_study.report(self.sample, self.assessments, self.dev, discordant, frozen)
        self.assertEqual(result["holdout"]["cases_with_priority_disagreement"], 1)
        self.assertEqual(result["holdout"]["prisk"]["false_positive_rate"]["denominator"], 0)
        self.assertIsNone(result["holdout"]["prisk"]["false_positive_rate"]["rate"])

    def test_load_agreement_counts_unknowns_instead_of_guessing(self):
        frozen = v4_study.freeze(self.sample, self.assessments, self.dev)
        result = v4_study.report(self.sample, self.assessments, self.dev, self.holdout, frozen)
        self.assertEqual(result["holdout"]["load_consensus"],
                         {"count": 2, "matches": 2, "mismatches": 0, "unknown": 0})
        discordant = copy.deepcopy(self.holdout)
        discordant[1]["ratings"][0]["review_load"] = "large"
        result = v4_study.report(self.sample, self.assessments, self.dev, discordant, frozen)
        self.assertEqual(result["holdout"]["load_consensus"],
                         {"count": 1, "matches": 1, "mismatches": 0, "unknown": 1})

    def test_unrateable_holdout_remains_unknown_and_is_counted(self):
        frozen = v4_study.freeze(self.sample, self.assessments, self.dev)
        abstained = copy.deepcopy(self.holdout)
        abstained[0]["ratings"][0].update(priority="unrateable", reason="insufficient_context")
        result = v4_study.report(self.sample, self.assessments, self.dev, abstained, frozen)
        self.assertEqual(result["holdout"]["cases_with_unrateable_priority"], 1)
        self.assertEqual(result["holdout"]["cases_with_unknown_priority"], 1)
        self.assertEqual(result["holdout"]["prisk"]["false_positive_rate"]["denominator"], 0)

    def test_incomplete_collection_cannot_claim_all_cases_assessed(self):
        conflicting = copy.deepcopy(self.assessments)
        conflicting["cases"][0].update(status="gap", reason="assessment_failed")
        conflicting["cases"][0].pop("snapshot")
        with self.assertRaises(v4_study.StudyError):
            v4_study.freeze(self.sample, conflicting, self.dev)

    def test_missing_holdout_assessment_is_a_gap_not_a_negative(self):
        incomplete = copy.deepcopy(self.assessments)
        incomplete["status"] = "incomplete"
        case = incomplete["cases"][2]
        case.pop("snapshot")
        case.pop("gap_counts")
        case.update(status="gap", reason="assessment_timeout")
        frozen = v4_study.freeze(self.sample, incomplete, self.dev)
        result = v4_study.report(self.sample, incomplete, self.dev, self.holdout, frozen)
        self.assertEqual(result["holdout"]["cases_without_assessment_or_baseline"], 1)
        self.assertEqual(result["holdout"]["prisk"]["false_positive_rate"]["denominator"], 0)
        self.assertEqual(result["holdout"]["prisk"]["missed_priority_rate"]["denominator"], 1)

    def test_untrusted_rating_shapes_fail_closed(self):
        invalid = copy.deepcopy(self.dev)
        invalid[0]["ratings"][0]["priority"] = ["yes"]
        with self.assertRaises(v4_study.StudyError):
            v4_study.freeze(self.sample, self.assessments, invalid)
        invalid = copy.deepcopy(self.dev)
        invalid[0]["ratings"][0].update(priority="unrateable", reason=["other"])
        with self.assertRaises(v4_study.StudyError):
            v4_study.freeze(self.sample, self.assessments, invalid)
        invalid_assessments = copy.deepcopy(self.assessments)
        invalid_assessments["cases"][0]["snapshot"]["assessment"]["risk_severity"] = ["high"]
        with self.assertRaises(v4_study.StudyError):
            v4_study.freeze(self.sample, invalid_assessments, self.dev)

    def test_untrusted_sample_paths_and_gap_counts_fail_closed(self):
        invalid_sample = copy.deepcopy(self.sample)
        invalid_sample["cases"][0]["repository"] = "../.."
        with self.assertRaises(v4_study.StudyError):
            v4_study.review_packet(invalid_sample, "development")
        invalid_assessments = copy.deepcopy(self.assessments)
        invalid_assessments["cases"][0]["gap_counts"]["file"] = "many"
        with self.assertRaises(v4_study.StudyError):
            v4_study.freeze(self.sample, invalid_assessments, self.dev)

    def test_snapshot_gap_counts_must_match_explicit_native_and_report_gaps(self):
        for field in ("coverage", "report_gaps", "reports"):
            altered = copy.deepcopy(self.assessments)
            del altered["cases"][0]["snapshot"][field]
            with self.subTest(field=field), self.assertRaises(v4_study.StudyError):
                v4_study.freeze(self.sample, altered, self.dev)
        for key in ("file", "report"):
            altered = copy.deepcopy(self.assessments)
            altered["cases"][0]["gap_counts"][key] = 0
            with self.subTest(key=key), self.assertRaisesRegex(v4_study.StudyError, "gap counts"):
                v4_study.freeze(self.sample, altered, self.dev)
        altered = copy.deepcopy(self.assessments)
        altered["cases"][0]["snapshot"]["report_gaps"] = []
        altered["cases"][0]["gap_counts"]["report"] = 0
        with self.assertRaisesRegex(v4_study.StudyError, "missing external reports"):
            v4_study.freeze(self.sample, altered, self.dev)

    def test_project_and_coverage_breakdowns_use_paired_denominators(self):
        sample = copy.deepcopy(self.sample)
        sample["cases"][1]["repository"] = "pallets/click"
        sample["cases"][3]["repository"] = "pallets/click"
        assessments = copy.deepcopy(self.assessments)
        cleared = assessments["cases"][3]
        cleared["gap_counts"] = {"file": 0, "report": 0}
        cleared["snapshot"]["coverage"]["gaps"] = []
        cleared["snapshot"]["reports"] = [{"format": "junit"}]
        cleared["snapshot"]["report_gaps"] = []
        frozen = v4_study.freeze(sample, assessments, self.dev)
        outcome = v4_study.report(sample, assessments, self.dev, self.holdout, frozen)
        groups = outcome["holdout"]["breakdowns"]
        self.assertEqual(groups["by_project"]["pallets/click"]["case_count"], 1)
        self.assertEqual(groups["by_project"]["tokio-rs/tracing"]["case_count"], 1)
        self.assertEqual(groups["by_coverage"]["native_and_report_gaps"]["case_count"], 1)
        self.assertEqual(groups["by_coverage"]["no_reported_gaps"]["case_count"], 1)
        self.assertEqual(groups["by_coverage"]["native_gaps_only"]["prisk"]["false_positive_rate"],
                         {"numerator": 0, "denominator": 0, "rate": None, "wilson_95": None})
        for category in ("by_project", "by_coverage"):
            for group in groups[category].values():
                self.assertEqual(group["prisk"]["false_positive_rate"]["denominator"],
                                 group["baseline"]["false_positive_rate"]["denominator"])

    def test_engine_very_large_load_is_reported_as_unmatched(self):
        assessments = copy.deepcopy(self.assessments)
        assessments["cases"][2]["snapshot"]["assessment"]["review_load_tier"] = "very_large"
        frozen = v4_study.freeze(self.sample, assessments, self.dev)
        outcome = v4_study.report(self.sample, assessments, self.dev, self.holdout, frozen)
        self.assertEqual(outcome["holdout"]["cases_with_unmatched_load_tier"], 1)
        self.assertEqual(outcome["holdout"]["load_consensus"]["unknown"], 1)

    def test_unavailable_assessment_is_its_own_coverage_stratum(self):
        incomplete = copy.deepcopy(self.assessments)
        incomplete["status"] = "incomplete"
        missing = incomplete["cases"][2]
        missing.pop("snapshot")
        missing.pop("gap_counts")
        missing.update(status="gap", reason="assessment_timeout")
        frozen = v4_study.freeze(self.sample, incomplete, self.dev)
        outcome = v4_study.report(self.sample, incomplete, self.dev, self.holdout, frozen)
        unavailable = outcome["holdout"]["breakdowns"]["by_coverage"]["assessment_unavailable"]
        self.assertEqual(unavailable["case_count"], 1)
        self.assertEqual(unavailable["cases_without_assessment_or_baseline"], 1)
        self.assertIsNone(unavailable["prisk"]["false_positive_rate"]["rate"])

    def test_boolean_format_versions_are_not_accepted_as_one(self):
        invalid_sample = copy.deepcopy(self.sample)
        invalid_sample["format_version"] = True
        with self.assertRaises(v4_study.StudyError):
            v4_study.review_packet(invalid_sample, "development")
        invalid_assessments = copy.deepcopy(self.assessments)
        invalid_assessments["format_version"] = True
        with self.assertRaises(v4_study.StudyError):
            v4_study.freeze(self.sample, invalid_assessments, self.dev)
        invalid_ratings = copy.deepcopy(self.dev)
        invalid_ratings[0]["format_version"] = True
        with self.assertRaises(v4_study.StudyError):
            v4_study.freeze(self.sample, self.assessments, invalid_ratings)

    def test_committed_public_sample_produces_blind_development_packet(self):
        sample_path = Path(__file__).resolve().parents[2] / "study" / "public-pr-cases.json"
        sample = json.loads(sample_path.read_text(encoding="utf-8"))
        packet = v4_study.review_packet(sample, "development")
        published_packet = json.loads((sample_path.parent / "reviewer-packet-development.json").read_text(encoding="utf-8"))
        self.assertEqual(published_packet, packet)
        self.assertEqual(len(packet["cases"]), 21)
        self.assertEqual(len({case["case_id"] for case in packet["cases"]}), 21)
        for case in packet["cases"]:
            self.assertEqual(set(case), {"case_id", "diff_url"})
            self.assertTrue(case["diff_url"].startswith("https://github.com/"))

    def test_cli_cannot_freeze_without_reviewer_files(self):
        script = Path(__file__).resolve().parents[1] / "v4_study.py"
        with tempfile.TemporaryDirectory() as temporary:
            sample_path = Path(temporary) / "sample.json"
            assessment_path = Path(temporary) / "assessments.json"
            sample_path.write_text(json.dumps(self.sample), encoding="utf-8")
            assessment_path.write_text(json.dumps(self.assessments), encoding="utf-8")
            result = subprocess.run(
                [sys.executable, str(script), "freeze", "--sample", str(sample_path),
                 "--assessments", str(assessment_path)],
                capture_output=True, text=True, timeout=5, check=False,
            )
            self.assertEqual(result.returncode, 2)
            self.assertEqual(result.stdout, "")
            self.assertIn("two independent reviewer files", result.stderr)

    def test_json_reader_rejects_duplicate_keys_and_nonfinite_values(self):
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "untrusted.json"
            for contents in ('{"format_version":1,"format_version":1}',
                             '{"format_version":NaN}'):
                source.write_text(contents, encoding="utf-8")
                with self.assertRaises(v4_study.StudyError):
                    v4_study._read_json(source, 100)


if __name__ == "__main__":
    unittest.main()
