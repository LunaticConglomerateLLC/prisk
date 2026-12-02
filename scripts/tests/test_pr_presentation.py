"""Exercise the unprivileged projection and privileged publication boundary."""

import base64
import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from scripts import pr_presentation as presentation
from scripts import pr_review


LIST_LABELS = presentation.labels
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

    def test_only_elevated_risk_and_real_gaps_are_label_signals(self):
        for risk in ("none", "low", "medium", "high"):
            for native_gap in (False, True):
                for missing_report in (False, True):
                    with self.subTest(risk=risk, native_gap=native_gap, missing_report=missing_report):
                        report_gaps = [{"reason": "not_provided"}] if missing_report else []
                        report_list = [] if missing_report else [{"name": "external"}]
                        projected = payload(risk=risk, gaps=[{"reason": "unsupported"}] if native_gap else [],
                                            reports=report_list, report_gaps=report_gaps)
                        expected = set()
                        if risk in presentation.RISK_LABEL:
                            expected.add(presentation.RISK_LABEL[risk])
                        if native_gap or missing_report:
                            expected.add(presentation.GAP_LABEL)
                        self.assertEqual(presentation.desired_labels(projected), expected)


class APIDiagnosticsTests(unittest.TestCase):
    def test_http_failure_reports_only_method_route_category_and_status(self):
        failures = (
            ("repos/example/prisk/pulls/7", "GET", "pull"),
            ("repos/example/prisk/branches/main", "GET", "base-branch"),
            ("repos/example/prisk/issues/7/comments?page=1", "GET", "comments"),
            ("repos/example/prisk/issues/comments/31", "PATCH", "comment"),
            ("repos/example/prisk/issues/7/labels", "POST", "labels"),
            ("repos/example/prisk/issues/7/labels/prisk%3Arisk-high", "DELETE", "label"),
        )
        for path, method, route in failures:
            with self.subTest(path=path, method=method), patch.object(presentation.subprocess, "run",
                return_value=subprocess.CompletedProcess([], 1, "private response", "gh: token=private-key (HTTP 403)")):
                with self.assertRaises(presentation.PresentationError) as result:
                    presentation.api(path, method)
                self.assertEqual(str(result.exception), f"GitHub API {method} {route}: HTTP 403")
                for private in ("example", "prisk", "private", "token", "7", "31"):
                    self.assertNotIn(private, str(result.exception))

    def test_api_transport_and_response_failures_do_not_log_untrusted_details(self):
        path = "repos/example/prisk/issues/7/comments"
        failures = (
            (OSError("secret hostname"), "transport error"),
            (subprocess.TimeoutExpired("gh", 30, stderr=b"private token"), "timeout"),
        )
        for error, kind in failures:
            with self.subTest(kind=kind), patch.object(presentation.subprocess, "run", side_effect=error):
                with self.assertRaises(presentation.PresentationError) as result:
                    presentation.api(path)
                self.assertEqual(str(result.exception), f"GitHub API GET comments: {kind}")
        with patch.object(presentation.subprocess, "run", return_value=subprocess.CompletedProcess([], 1, "", "private body")):
            with self.assertRaisesRegex(presentation.PresentationError, "GitHub API GET comments: command failed"):
                presentation.api(path)
        with patch.object(presentation, "MAX_API", 4), patch.object(presentation.subprocess, "run",
            return_value=subprocess.CompletedProcess([], 0, "private body", "")):
            with self.assertRaisesRegex(presentation.PresentationError, "GitHub API GET comments: response limit"):
                presentation.api(path)
        with patch.object(presentation.subprocess, "run", return_value=subprocess.CompletedProcess([], 0, "private body", "")):
            with self.assertRaisesRegex(presentation.PresentationError, "GitHub API GET comments: invalid response"):
                presentation.api(path)

    def test_api_method_and_unknown_route_cannot_inject_diagnostics(self):
        with patch.object(presentation.subprocess, "run", return_value=subprocess.CompletedProcess([], 0, "{}", "")):
            with self.assertRaisesRegex(presentation.PresentationError, "unsupported GitHub API method"):
                presentation.api("repos/example/prisk/issues/7/comments", "POST\nsecret")
        with patch.object(presentation.subprocess, "run", return_value=subprocess.CompletedProcess([], 1, "", "gh: forbidden (HTTP 403)")):
            with self.assertRaises(presentation.PresentationError) as result:
                presentation.api("repos/example/prisk/other/secret-path")
            self.assertEqual(str(result.exception), "GitHub API GET other: HTTP 403")

    def test_failed_publication_never_appears_current_or_echoes_api_body(self):
        encoded = presentation.project(PR, json.dumps(snapshot()), "Risk: high\n")
        env = {"PRISK_PR_COMMENT_ENABLED": "true", "ASSESS_RESULT": "success",
               "ASSESS_PAYLOAD": encoded, "GITHUB_RUN_ID": "123"}
        output = io.StringIO()
        with patch.dict(os.environ, env), patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
             patch.object(presentation, "comments", return_value=[21]), \
             patch.object(presentation, "labels", return_value=set()), \
             patch.object(presentation.subprocess, "run", return_value=subprocess.CompletedProcess(
                 [], 1, "body=private", "gh: token=private (HTTP 403)")), \
             patch.object(sys, "argv", ["pr_presentation.py", "publish"]), contextlib.redirect_stderr(output):
            self.assertEqual(presentation.main(), 1)
        self.assertIn("GitHub API PATCH comment: HTTP 403", output.getvalue())
        self.assertNotIn("body=private", output.getvalue())
        self.assertNotIn("token=private", output.getvalue())


class PublisherTests(unittest.TestCase):
    def setUp(self):
        self.encoded = presentation.project(PR, json.dumps(snapshot()), "Risk: high\n")
        self.env = {"PRISK_PR_COMMENT_ENABLED": "true", "ASSESS_RESULT": "success",
                    "ASSESS_PAYLOAD": self.encoded, "GITHUB_RUN_ID": "123"}
        patcher = patch.object(presentation, "labels", return_value=set())
        patcher.start()
        self.addCleanup(patcher.stop)

    def fake_api(self, seen):
        def invoke(path, method="GET", body=None):
            seen.append((path, method, body))
            if method == "POST":
                return {"id": 31}
            return None
        return invoke

    def test_repeated_runs_update_one_bot_comment_and_remove_duplicates(self):
        seen = []
        with patch.dict(os.environ, self.env), patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
             patch.object(presentation, "comments", return_value=[21, 22]), \
             patch.object(presentation, "api", side_effect=self.fake_api(seen)):
            presentation.publish()
        self.assertEqual([x[1] for x in seen], ["DELETE", "PATCH"])
        self.assertEqual([x[0] for x in seen], [
            f"repos/{REPO}/issues/comments/22", f"repos/{REPO}/issues/comments/21"])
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
        self.assertEqual(seen[0][0], f"repos/{REPO}/issues/comments/21")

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
                self.assertEqual(sum(x[1] == "POST" and x[2] is not None and "body" in x[2] for x in seen),
                                 1 if comments_enabled == "true" else 0)
                self.assertEqual(sum(x[1] == "POST" and x[2] is not None and "labels" in x[2] for x in seen),
                                  2 if labels_enabled == "true" else 0)
                if comments_enabled == "true":
                    self.assertIn((f"repos/{REPO}/issues/7/comments", "POST"),
                                  [(path, method) for path, method, _ in seen])

    def test_label_only_rerun_replaces_risk_and_keeps_human_labels(self):
        seen = []
        env = {**self.env, "PRISK_PR_COMMENT_ENABLED": "false", "PRISK_PR_LABELS_ENABLED": "true"}
        encoded = presentation.project(PR, json.dumps(snapshot(risk="medium", reports=[{"name": "external"}],
                                                               report_gaps=[])), "Risk: medium\n")
        env["ASSESS_PAYLOAD"] = encoded
        with patch.dict(os.environ, env), \
             patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
             patch.object(presentation, "comments", return_value=[]), \
             patch.object(presentation, "labels", return_value={"prisk:risk-high"}), \
             patch.object(presentation, "api", side_effect=self.fake_api(seen)):
            presentation.publish()
        self.assertEqual([x[1] for x in seen], ["DELETE", "POST"])
        self.assertTrue(seen[0][0].endswith("prisk%3Arisk-high"))
        self.assertEqual(seen[1][2], {"labels": ["prisk:risk-medium"]})
        self.assertNotIn("PUT", [x[1] for x in seen], "must never replace human labels")

    def test_failed_or_disabled_labels_remove_only_reserved_signals(self):
        for enabled, result in (("true", "failure"), ("false", "success")):
            seen = []
            env = {**self.env, "PRISK_PR_COMMENT_ENABLED": "false",
                   "PRISK_PR_LABELS_ENABLED": enabled, "ASSESS_RESULT": result}
            with self.subTest(enabled=enabled, result=result), patch.dict(os.environ, env), \
                 patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
                 patch.object(presentation, "comments", return_value=[]), \
                 patch.object(presentation, "labels", return_value=presentation.OWNED_LABELS), \
                 patch.object(presentation, "api", side_effect=self.fake_api(seen)):
                if result == "failure":
                    with self.assertRaises(presentation.PresentationError):
                        presentation.publish()
                else:
                    presentation.publish()
            self.assertEqual(len(seen), 3)
            self.assertTrue(all(x[1] == "DELETE" and "prisk%3A" in x[0] for x in seen))

    def test_label_race_cleans_signals_and_fails_visibly(self):
        seen = []
        changed = pr_review.PullRequest(7, REPO, "main", BASE, "c" * 40)
        env = {**self.env, "PRISK_PR_COMMENT_ENABLED": "false", "PRISK_PR_LABELS_ENABLED": "true"}
        with patch.dict(os.environ, env), \
             patch.object(presentation, "current_pr", side_effect=[(PR, BASE), (PR, BASE),
                 (PR, BASE), (PR, BASE), (changed, BASE)]), \
             patch.object(presentation, "comments", return_value=[]), \
             patch.object(presentation, "labels", side_effect=[set(),
                 {"prisk:risk-high", "prisk:analysis-gap"}]), \
             patch.object(presentation, "api", side_effect=self.fake_api(seen)), \
             self.assertRaisesRegex(presentation.PresentationError, "revisions changed"):
            presentation.publish()
        self.assertEqual([x[1] for x in seen], ["POST", "POST", "DELETE", "DELETE"])

    def test_label_api_failure_never_reports_success(self):
        env = {**self.env, "PRISK_PR_COMMENT_ENABLED": "false", "PRISK_PR_LABELS_ENABLED": "true"}
        with patch.dict(os.environ, env), patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
             patch.object(presentation, "comments", return_value=[]), \
             patch.object(presentation, "api", side_effect=presentation.PresentationError("label API refused")), \
             self.assertRaisesRegex(presentation.PresentationError, "label API refused"):
            presentation.publish()

    def test_reserved_label_discovery_ignores_human_labels(self):
        with patch.object(presentation, "api", return_value=[{"name": "bug"},
                {"name": "prisk:risk-high"}, {"name": "reviewed"}]):
            self.assertEqual(LIST_LABELS(PR), {"prisk:risk-high"})

    def test_probe_detects_labels_when_no_bot_comment_exists(self):
        with tempfile.TemporaryDirectory() as temp:
            output = Path(temp) / "output"
            with patch.dict(os.environ, {"GITHUB_OUTPUT": str(output)}), \
                 patch.object(presentation, "current_pr", return_value=(PR, BASE)), \
                 patch.object(presentation, "comments", return_value=[]), \
                 patch.object(presentation, "labels", return_value={presentation.GAP_LABEL}):
                presentation.probe()
            self.assertEqual(output.read_text(), "managed=true\n")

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
            self.assertEqual(seen[-1][0], f"repos/{REPO}/issues/comments/21")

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
            self.assertEqual(seen[-1][0], f"repos/{REPO}/issues/comments/21")
        seen = []
        changed = pr_review.PullRequest(7, REPO, "main", BASE, "c" * 40)
        with patch.dict(os.environ, self.env), \
             patch.object(presentation, "current_pr", side_effect=[(PR, BASE), (changed, BASE), (changed, BASE)]), \
             patch.object(presentation, "comments", return_value=[21]), \
             patch.object(presentation, "api", side_effect=self.fake_api(seen)), \
             self.assertRaises(presentation.PresentationError):
            presentation.publish()
        self.assertIn("revisions changed", seen[-1][2]["body"])
        self.assertEqual(seen[-1][0], f"repos/{REPO}/issues/comments/21")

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
        self.assertIn("vars.PRISK_PR_LABELS_ENABLED == 'true'", workflow["jobs"]["publish"]["if"])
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
