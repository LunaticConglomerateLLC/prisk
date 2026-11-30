"""Exercise the unprivileged projection and privileged publication boundary."""

import base64
import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from scripts import pr_presentation as presentation
from scripts import pr_review


REPO = "example/prisk"
BASE = "a" * 40
HEAD = "b" * 40
PR = pr_review.PullRequest(7, REPO, "main", BASE, HEAD)


def snapshot(risk="high", gaps=None, reports=None, report_gaps=None):
    return {
        "schema_version": "0.4.0",
        "comparison": {"base": {"resolved_sha": BASE}, "head": {"resolved_sha": HEAD}, "mode": "merge_base"},
        "assessment": {
            "risk": {"summary": "High: <script> @somebody | linked [bad](https://bad.invalid)"},
            "risk_severity": risk,
            "review_load": {"summary": "Large: 10 paths"},
            "coherence": {"summary": "Mixed"},
            "review_readiness": {"summary": "Evidence is incomplete"},
        },
        "coverage": {"analyzed_files": 3, "gaps": [] if gaps is None else gaps},
        "reports": [] if reports is None else reports,
        "report_gaps": [{"reason": "not_provided"}] if report_gaps is None else report_gaps,
    }


def payload(**options):
    return presentation.decode(presentation.project(PR, json.dumps(snapshot(**options)),
                                                       "Top priorities:\n  1. bad | @someone — risk (high)\n"))


class ProjectionTests(unittest.TestCase):
    def test_snapshot_is_revision_bound_and_presents_four_dimensions(self):
        projected = payload(gaps=[{"reason": "binary"}])
        self.assertEqual((projected["head"], projected["base"]), (HEAD, BASE))
        self.assertEqual(projected["coverage_gaps"], 1)
        self.assertEqual(projected["report_gaps"], 1)
        self.assertEqual(set(projected["dimensions"]), {"risk", "review_load", "coherence", "review_readiness"})
        body = presentation.comment(projected, "123")
        self.assertIn("not a merge-readiness decision", body)
        self.assertIn("status unknown", body)
        self.assertIn("&lt;script&gt;", body)
        self.assertIn("@\u200bsomebody", body)
        self.assertNotIn("@somebody", body)
        self.assertNotIn("<script>", body)
        self.assertIn("/actions/runs/123", body)
        self.assertLess(len(body), presentation.MAX_BODY)

    def test_snapshot_omissions_and_unverified_coverage_fail_closed(self):
        for mutation in (
            lambda x: x["comparison"]["head"].update(resolved_sha="c" * 40),
            lambda x: x.pop("coverage"),
            lambda x: x.update(report_gaps=[]),
            lambda x: x["assessment"].update(risk_severity="approved"),
            lambda x: x["assessment"]["risk"].update(summary="x" * 501),
            lambda x: x.update(schema_version="1.0.0"),
        ):
            with self.subTest(mutation=mutation):
                result = snapshot()
                mutation(result)
                with self.assertRaises(presentation.PresentationError):
                    presentation.project(PR, json.dumps(result), "Risk: high\n")

    def test_bounded_priorities_and_invalid_payload(self):
        projected = presentation.project(PR, json.dumps(snapshot()), "Top priorities:\n  1. first (high)\n"
                                         "  2. second (medium)\n  ...and 10 more; rerun\n")
        self.assertEqual(len(presentation.decode(projected)["priorities"]), 2)
        for value in ("", "!", "Z" * (presentation.MAX_PAYLOAD + 1), base64.b64encode(b"{}").decode()):
            with self.subTest(value=value[:10]), self.assertRaises(presentation.PresentationError):
                presentation.decode(value)


class PublisherTests(unittest.TestCase):
    def setUp(self):
        self.encoded = presentation.project(PR, json.dumps(snapshot()), "Risk: high\n")
        self.env = {"PRISK_PR_COMMENT_ENABLED": "true", "ASSESS_RESULT": "success",
                    "ASSESS_PAYLOAD": self.encoded, "GITHUB_RUN_ID": "123"}

    def fake_api(self, seen):
        def invoke(path, method="GET", body=None):
            seen.append((path, method, body))
            return None
        return invoke

    def test_repeated_runs_update_one_bot_comment_and_remove_duplicates(self):
        seen = []
        with patch.dict(os.environ, self.env), patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
             patch.object(presentation, "comments", return_value=[21, 22]), \
             patch.object(presentation, "api", side_effect=self.fake_api(seen)):
            presentation.publish()
        self.assertEqual([x[1] for x in seen], ["DELETE", "PATCH"])
        self.assertTrue(seen[-1][2]["body"].startswith(presentation.MARKER))
        self.assertIn("Risk", seen[-1][2]["body"])

    def test_disabled_comment_removes_only_managed_bot_comments(self):
        seen = []
        with patch.dict(os.environ, {**self.env, "PRISK_PR_COMMENT_ENABLED": "false"}), \
             patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
             patch.object(presentation, "comments", return_value=[21]), \
             patch.object(presentation, "api", side_effect=self.fake_api(seen)):
            presentation.publish()
        self.assertEqual([(x[0].split("/")[-1], x[1]) for x in seen], [("21", "DELETE")])

    def test_comment_and_future_labels_opt_in_independently(self):
        for comments_enabled in ("true", "false"):
            for labels_enabled in ("true", "false"):
                seen = []
                env = {**self.env, "PRISK_PR_COMMENT_ENABLED": comments_enabled,
                       "PRISK_PR_LABELS_ENABLED": labels_enabled}
                with self.subTest(comments=comments_enabled, labels=labels_enabled), \
                     patch.dict(os.environ, env), \
                     patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
                     patch.object(presentation, "comments", return_value=[]), \
                     patch.object(presentation, "api", side_effect=self.fake_api(seen)):
                    presentation.publish()
                self.assertEqual([x[1] for x in seen], ["POST"] if comments_enabled == "true" else [])

    def test_stale_or_failed_assessment_invalidates_old_comment_and_fails_visibly(self):
        for env in ({**self.env, "ASSESS_RESULT": "failure"}, {**self.env, "ASSESS_PAYLOAD": "broken"}):
            seen = []
            with self.subTest(env=env), patch.dict(os.environ, env), \
                 patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
                 patch.object(presentation, "comments", return_value=[21]), \
                 patch.object(presentation, "api", side_effect=self.fake_api(seen)), \
                 self.assertRaises(presentation.PresentationError):
                presentation.publish()
            self.assertIn("assessment unavailable", seen[-1][2]["body"])
            self.assertNotIn("| Risk |", seen[-1][2]["body"])

    def test_changed_head_or_base_and_race_do_not_publish_old_result(self):
        for pr, base in ((PR, "c" * 40), (pr_review.PullRequest(7, REPO, "main", BASE, "c" * 40), BASE)):
            seen = []
            with self.subTest(pr=pr, base=base), patch.dict(os.environ, self.env), \
                 patch.object(presentation, "current_pr", return_value=(pr, base)), \
                 patch.object(presentation, "comments", return_value=[21]), \
                 patch.object(presentation, "api", side_effect=self.fake_api(seen)), \
                 self.assertRaises(presentation.PresentationError):
                presentation.publish()
            self.assertIn("unavailable", seen[-1][2]["body"])
        seen = []
        changed = pr_review.PullRequest(7, REPO, "main", BASE, "c" * 40)
        with patch.dict(os.environ, self.env), \
             patch.object(presentation, "current_pr", side_effect=[(PR, BASE), (changed, BASE)]), \
             patch.object(presentation, "comments", return_value=[21]), \
             patch.object(presentation, "api", side_effect=self.fake_api(seen)), \
             self.assertRaises(presentation.PresentationError):
            presentation.publish()
        self.assertIn("revisions changed", seen[-1][2]["body"])

    def test_api_failure_cannot_be_reported_as_success(self):
        with patch.dict(os.environ, self.env), patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
             patch.object(presentation, "comments", return_value=[21]), \
             patch.object(presentation, "api", side_effect=presentation.PresentationError("API failed")), \
             self.assertRaisesRegex(presentation.PresentationError, "API failed"):
            presentation.publish()

    def test_comment_discovery_ignores_human_and_other_bot_comments(self):
        def fake_api(path):
            return [
                {"id": 1, "user": {"login": "human"}, "body": presentation.MARKER},
                {"id": 2, "user": {"login": presentation.BOT}, "body": "some unrelated CI note"},
                {"id": 3, "user": {"login": presentation.BOT}, "body": presentation.MARKER + "\nold"},
            ]
        with patch.object(presentation, "api", side_effect=fake_api):
            self.assertEqual(presentation.comments(PR), [3])

    def test_manual_fork_pr_identity_is_checked_against_authenticated_base(self):
        data = {"number": 7, "state": "open",
                "base": {"ref": "main", "sha": BASE, "repo": {"full_name": REPO}},
                "head": {"sha": HEAD, "repo": {"full_name": "someone/fork"}}}
        with tempfile.TemporaryDirectory() as temp:
            event = Path(temp) / "event.json"
            event.write_text(json.dumps({"inputs": {"pr_number": "7"}}))
            env = {"GITHUB_REF": "refs/heads/main", "GITHUB_REPOSITORY": REPO,
                   "GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_EVENT_PATH": str(event)}
            with patch.dict(os.environ, env), patch.object(presentation, "api", side_effect=[data, {
                "protected": True, "commit": {"sha": BASE}}]):
                self.assertEqual(presentation.current_pr(), (PR, BASE))

    def test_probe_runs_after_assessment_failure_and_detects_existing_comment(self):
        with tempfile.TemporaryDirectory() as temp:
            output = Path(temp) / "output"
            with patch.dict(os.environ, {"GITHUB_OUTPUT": str(output)}), \
                 patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
                 patch.object(presentation, "comments", return_value=[21]):
                presentation.probe()
            self.assertEqual(output.read_text(), "managed=true\n")


class WorkflowTests(unittest.TestCase):
    def test_workflow_keeps_assessment_read_only_and_gates_writer(self):
        import yaml

        workflow = yaml.safe_load(Path(".github/workflows/prisk-review.yml").read_text())
        self.assertEqual(workflow["permissions"], {"contents": "read", "pull-requests": "read"})
        self.assertEqual(workflow["jobs"]["publish"]["permissions"], {
            "contents": "read", "pull-requests": "write"})
        self.assertIn("vars.PRISK_PR_COMMENT_ENABLED == 'true'", workflow["jobs"]["publish"]["if"])
        self.assertEqual(workflow["jobs"]["publish"]["needs"], ["assess", "probe"])
        self.assertIn("needs.probe.outputs.managed == 'true'", workflow["jobs"]["publish"]["if"])
        self.assertIn("!cancelled()", workflow["jobs"]["publish"]["if"])
        self.assertEqual(workflow["jobs"]["probe"]["outputs"]["managed"],
                         "${{ steps.find.outputs.managed }}")
        self.assertNotIn("permissions", workflow["jobs"]["probe"])
        for job in workflow["jobs"].values():
            self.assertFalse(any("uses" in step for step in job["steps"]))


if __name__ == "__main__":
    unittest.main()
