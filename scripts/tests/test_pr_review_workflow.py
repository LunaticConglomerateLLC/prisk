"""Check trusted PR discovery, Git acquisition and review-summary boundaries."""

import io
import json
import os
import subprocess
import tempfile
import unittest
from contextlib import redirect_stderr
from pathlib import Path
from unittest.mock import patch

from scripts import pr_review


REPO = "example/prisk"
BASE = "a" * 40
HEAD = "b" * 40
TRUSTED = "c" * 40
CURRENT_BASE = "d" * 40


def pr_payload(number=7, base=BASE, head=HEAD, head_repo="contributor/fork"):
    return {
        "number": number,
        "state": "open",
        "base": {"ref": "main", "sha": base, "repo": {"full_name": REPO}},
        "head": {"sha": head, "repo": {"full_name": head_repo}},
    }


def ci_event(associated=None):
    return {
        "workflow_run": {
            "event": "pull_request",
            "name": "CI",
            "status": "completed",
            "pull_requests": associated
            if associated is not None
            else [{"number": 7, "base": {"sha": BASE}, "head": {"sha": HEAD}}],
        }
    }


class PrReviewWorkflowTests(unittest.TestCase):
    def test_manual_input_requires_a_single_valid_pr_number(self):
        self.assertEqual(
            pr_review.select_pr("workflow_dispatch", {"inputs": {"pr_number": "17"}}, REPO),
            (17, None),
        )
        for value in ("", "0", "-1", "1;touch marker", " 2", "1\n2", "1" * 30):
            with self.subTest(value=value), self.assertRaises(pr_review.ReviewError):
                pr_review.select_pr("workflow_dispatch", {"inputs": {"pr_number": value}}, REPO)

    def test_automatic_run_requires_one_ci_pr_and_matching_revision_metadata(self):
        self.assertEqual(pr_review.select_pr("workflow_run", ci_event(), REPO)[0], 7)
        for associated in ([], [{"number": 7}, {"number": 8}]):
            with self.subTest(associated=associated), self.assertRaises(pr_review.ReviewError):
                pr_review.select_pr("workflow_run", ci_event(associated), REPO)
        with self.assertRaises(pr_review.ReviewError):
            pr_review.select_pr("workflow_run", {"workflow_run": {"event": "push"}}, REPO)

    def test_stale_ci_head_and_foreign_base_fail_closed(self):
        number, associated = pr_review.select_pr("workflow_run", ci_event(), REPO)
        pr_review.validate_pull_request(pr_payload(), number, REPO, associated)
        for candidate in (
            pr_payload(head="d" * 40),
            {**pr_payload(), "base": {"ref": "main", "sha": BASE, "repo": {"full_name": "other/repo"}}},
        ):
            with self.subTest(candidate=candidate), self.assertRaises(pr_review.ReviewError):
                pr_review.validate_pull_request(candidate, number, REPO, associated)
        # A fork head is valid when the base repository and fetched PR ref agree.
        self.assertEqual(
            pr_review.validate_pull_request(pr_payload(), number, REPO, associated).head_sha,
            HEAD,
        )

    def test_ci_base_comes_from_ci_association_not_stale_pr_metadata(self):
        number, associated = pr_review.select_pr(
            "workflow_run", ci_event([{"number": 7, "base": {"sha": CURRENT_BASE}, "head": {"sha": HEAD}}]), REPO
        )
        self.assertEqual(
            pr_review.validate_pull_request(pr_payload(), number, REPO, associated).base_sha,
            CURRENT_BASE,
        )

    def test_manual_review_uses_current_pr_metadata_without_ci_association(self):
        number, associated = pr_review.select_pr(
            "workflow_dispatch", {"inputs": {"pr_number": 7}}, REPO
        )
        self.assertIsNone(associated)
        self.assertEqual(
            pr_review.validate_pull_request(pr_payload(head="d" * 40), number, REPO, associated).head_sha,
            "d" * 40,
        )

    def test_malformed_event_and_pr_metadata_fail_with_review_error(self):
        with self.assertRaises(pr_review.ReviewError):
            pr_review.select_pr("workflow_dispatch", [], REPO)
        with self.assertRaises(pr_review.ReviewError):
            pr_review.validate_pull_request(pr_payload(), 7, REPO, ["not-a-pr"])

    def test_git_acquisition_checks_exact_shas_without_candidate_checkout(self):
        with tempfile.TemporaryDirectory() as root:
            root = Path(root)
            seen = []

            def fake_run(command, label, *, authenticated=False, cwd=None):
                seen.append((command, label, authenticated, cwd))
                if command[-2:] == ["--", "--no-checkout"]:
                    Path(command[4]).mkdir()
                if "rev-parse" in command:
                    if any("prisk-base^{commit}" in part for part in command):
                        return BASE + "\n"
                    if any("prisk-head^{commit}" in part for part in command):
                        return HEAD + "\n"
                    return TRUSTED + "\n"
                return ""

            with patch.object(pr_review, "run", side_effect=fake_run):
                pr_review.acquire_repositories(
                    pr_review.validate_pull_request(pr_payload(), 7, REPO, None),
                    REPO,
                    TRUSTED,
                    root / "trusted",
                    root / "candidate",
                )
            candidate = root / "candidate"
            self.assertTrue(candidate.is_dir())
            self.assertFalse(any(candidate.iterdir()), "candidate worktree must remain empty")
            self.assertFalse(any("checkout" in cmd for cmd, _, _, _ in seen if str(candidate) in cmd))
            self.assertTrue(any("refs/pull/7/head" in " ".join(cmd) for cmd, _, _, _ in seen))
            self.assertTrue(any("refs/heads/main" in " ".join(cmd) for cmd, _, _, _ in seen))

    def test_private_repo_fetch_uses_runner_credentials_without_token_in_argv(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            seen = []

            def fake_run(command, label, *, authenticated=False, cwd=None):
                seen.append((command, label, authenticated))
                if label == "verify trusted checkout":
                    return TRUSTED + "\n"
                if label == "verify fetched base":
                    return BASE + "\n"
                if label == "verify fetched head":
                    return HEAD + "\n"
                return ""

            secret = "not-a-real-token"
            with patch.dict(os.environ, {"GH_TOKEN": secret}), patch.object(
                pr_review, "run", side_effect=fake_run
            ):
                pr_review.acquire_repositories(
                    pr_review.PullRequest(7, REPO, "main", BASE, HEAD),
                    REPO, TRUSTED, root / "trusted", root / "candidate",
                )
            command, _, authenticated = next(entry for entry in seen if entry[1] == "fetch PR revisions")
            self.assertTrue(authenticated)
            self.assertIn("credential.helper=", command)
            self.assertIn("credential.helper=!gh auth git-credential", command)
            self.assertNotIn(secret, " ".join(command))

    def test_auth_token_only_reaches_authenticated_commands(self):
        secret = "not-a-real-token"
        result = subprocess.CompletedProcess(args=[], returncode=0, stdout="", stderr="")
        with patch.dict(os.environ, {"GH_TOKEN": secret}), patch.object(
            pr_review.subprocess, "run", return_value=result
        ) as invoke:
            pr_review.run(["git", "fetch"], "fetch PR revisions", authenticated=True)
            self.assertEqual(invoke.call_args.kwargs["env"]["GH_TOKEN"], secret)
            pr_review.run(["cargo", "build"], "build trusted PRisk")
            self.assertNotIn("GH_TOKEN", invoke.call_args.kwargs["env"])

    def test_fetched_head_mismatch_fails_before_analysis(self):
        with tempfile.TemporaryDirectory() as root:
            def fake_run(command, label, *, authenticated=False, cwd=None):
                if command[-2:] == ["--", "--no-checkout"]:
                    Path(command[4]).mkdir()
                if "rev-parse" in command:
                    if any("prisk-head^{commit}" in part for part in command):
                        return "d" * 40 + "\n"
                    return BASE + "\n" if any("prisk-base^{commit}" in part for part in command) else TRUSTED + "\n"
                return ""

            with patch.object(pr_review, "run", side_effect=fake_run):
                with self.assertRaisesRegex(pr_review.ReviewError, "PR head.*mismatch"):
                    pr_review.acquire_repositories(
                        pr_review.validate_pull_request(pr_payload(), 7, REPO, None),
                        REPO,
                        TRUSTED,
                        Path(root) / "trusted",
                        Path(root) / "candidate",
                    )

    def test_fetched_base_mismatch_fails_before_analysis(self):
        with tempfile.TemporaryDirectory() as root:
            def fake_run(command, label, *, authenticated=False, cwd=None):
                if command[-2:] == ["--", "--no-checkout"]:
                    Path(command[4]).mkdir()
                if "rev-parse" in command:
                    if any("prisk-base^{commit}" in part for part in command):
                        return BASE + "\n"
                    if any("prisk-head^{commit}" in part for part in command):
                        return HEAD + "\n"
                    return TRUSTED + "\n"
                return ""

            with patch.object(pr_review, "run", side_effect=fake_run):
                with self.assertRaisesRegex(pr_review.ReviewError, "PR base SHA mismatch"):
                    pr_review.acquire_repositories(
                        pr_review.PullRequest(7, REPO, "main", CURRENT_BASE, HEAD),
                        REPO, TRUSTED, Path(root) / "trusted", Path(root) / "candidate",
                    )

    def test_real_git_fetch_never_materializes_candidate_and_detects_stale_sha(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            origin = root / "origin.git"
            work = root / "work"
            trusted = root / "trusted"
            candidate = root / "candidate"

            def git(*args, cwd=None):
                result = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, check=True)
                return result.stdout.strip()

            git("init", "--bare", "-q", "-b", "main", str(origin))
            git("init", "-q", "-b", "main", str(work))
            git("config", "user.name", "prisk-test", cwd=work)
            git("config", "user.email", "test@example.invalid", cwd=work)
            (work / "README.md").write_text("base\n")
            git("add", "-A", cwd=work)
            git("commit", "-qm", "base", cwd=work)
            base_sha = git("rev-parse", "HEAD", cwd=work)
            git("remote", "add", "origin", str(origin), cwd=work)
            git("push", "-q", "origin", "HEAD:refs/heads/main", cwd=work)
            (work / "candidate.sh").write_text("#!/bin/sh\nexit 9\n")
            git("add", "-A", cwd=work)
            git("commit", "-qm", "candidate data", cwd=work)
            head_sha = git("rev-parse", "HEAD", cwd=work)
            git("push", "-q", "origin", "HEAD:refs/pull/7/head", cwd=work)
            git("clone", "-q", "--no-checkout", str(origin), str(trusted))
            git("checkout", "-q", "--detach", base_sha, cwd=trusted)
            pr = pr_review.validate_pull_request(
                pr_payload(base=base_sha, head=head_sha), 7, REPO, None
            )
            real_run = pr_review.run

            def local_clone(command, label, **kwargs):
                if command[:3] == ["gh", "repo", "clone"]:
                    git("clone", "-q", "--no-checkout", str(origin), command[4])
                    return ""
                return real_run(command, label, **kwargs)

            with patch.object(pr_review, "run", side_effect=local_clone):
                self.assertEqual(
                    pr_review.acquire_repositories(pr, REPO, base_sha, trusted, candidate), candidate
                )
                self.assertFalse((candidate / "candidate.sh").exists())
                self.assertTrue((candidate / ".git").exists())
                stale = pr_review.PullRequest(7, REPO, "main", base_sha, "d" * 40)
                with self.assertRaisesRegex(pr_review.ReviewError, "PR head SHA mismatch"):
                    pr_review.acquire_repositories(stale, REPO, base_sha, trusted, root / "stale")

    def test_summary_escapes_untrusted_markdown_and_reports_compared_shas(self):
        summary = pr_review.render_summary(
            pr_review.validate_pull_request(pr_payload(), 7, REPO, None),
            "Risk: <img src=x onerror=alert(1)>\n```\n::error::forged",
        )
        self.assertIn(f"{REPO}/pull/7", summary)
        self.assertIn(BASE, summary)
        self.assertIn(HEAD, summary)
        self.assertIn("&lt;img", summary)
        self.assertIn("&lt;", summary)
        self.assertIn("not a merge-readiness decision", summary)
        self.assertNotIn("<img", summary)
        self.assertNotIn("```\n::error", summary)

    def test_manual_review_uses_trusted_binary_and_writes_escaped_summary(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            event = root / "event.json"
            event.write_text(json.dumps({"inputs": {"pr_number": "7"}}))
            summary_path = root / "summary.md"
            commands = []

            def fake_run(command, label, *, authenticated=False, cwd=None):
                commands.append((command, label, authenticated, cwd))
                if label == "retrieve PR metadata":
                    return json.dumps(pr_payload())
                if label == "verify protected PR base":
                    return json.dumps({"protected": True, "commit": {"sha": BASE}})
                if label == "assess PR Git objects":
                    return "Risk: <img src=x onerror=alert(1)>\n"
                return ""

            env = {
                "GITHUB_REPOSITORY": REPO,
                "GITHUB_SHA": TRUSTED,
                "GITHUB_REF": "refs/heads/main",
                "GITHUB_EVENT_NAME": "workflow_dispatch",
                "GITHUB_EVENT_PATH": str(event),
                "GITHUB_STEP_SUMMARY": str(summary_path),
                "RUNNER_TEMP": str(root),
            }
            with patch.dict(os.environ, env), patch.object(
                pr_review, "run", side_effect=fake_run
            ), patch.object(
                pr_review, "acquire_repositories", return_value=root / "prisk-candidate"
            ) as acquire:
                pr_review.review()
            acquire.assert_called_once()
            body = summary_path.read_text()
            self.assertIn("PR #7", body)
            self.assertIn("&lt;img", body)
            self.assertIn("status remains unknown", body)
            assess = next(cmd for cmd, label, _, _ in commands if label == "assess PR Git objects")
            self.assertIn("--github-base-branch", assess)
            self.assertIn(BASE, assess)
            self.assertIn(HEAD, assess)
            self.assertTrue(str(assess[0]).startswith(str(root / "prisk-trusted")))
            self.assertFalse(next(auth for _, label, auth, _ in commands if label == "build trusted PRisk"))

    def test_opt_in_payload_is_emitted_only_after_verified_json_assessment(self):
        from scripts.tests.test_pr_presentation import snapshot
        from scripts import pr_presentation

        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            event = root / "event.json"
            event.write_text(json.dumps({"inputs": {"pr_number": "7"}}))
            summary = root / "summary.md"
            output = root / "output"
            calls = []

            def fake_run(command, label, *, authenticated=False, cwd=None):
                calls.append((label, authenticated, command))
                if label == "retrieve PR metadata":
                    return json.dumps(pr_payload())
                if label == "verify protected PR base":
                    return json.dumps({"protected": True, "commit": {"sha": BASE}})
                if label == "assess PR Git objects as JSON":
                    return json.dumps(snapshot())
                return "Risk: high\n" if label == "assess PR Git objects" else ""

            env = {
                "GITHUB_REPOSITORY": REPO, "GITHUB_SHA": TRUSTED, "GITHUB_REF": "refs/heads/main",
                "GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_EVENT_PATH": str(event),
                "GITHUB_STEP_SUMMARY": str(summary), "GITHUB_OUTPUT": str(output),
                "RUNNER_TEMP": str(root), "PRISK_PR_COMMENT_ENABLED": "true",
            }
            with patch.dict(os.environ, env), patch.object(pr_review, "run", side_effect=fake_run), \
                 patch.object(pr_review, "acquire_repositories", return_value=root / "prisk-candidate"):
                pr_review.review()
            encoded = output.read_text().removeprefix("payload=").strip()
            self.assertEqual(pr_presentation.decode(encoded)["head"], HEAD)
            self.assertIn("Risk", summary.read_text())
            self.assertTrue(next(auth for label, auth, _ in calls if label == "assess PR Git objects as JSON"))

            def broken_run(command, label, *, authenticated=False, cwd=None):
                if label == "assess PR Git objects as JSON":
                    bad = snapshot()
                    bad["comparison"]["head"]["resolved_sha"] = "d" * 40
                    return json.dumps(bad)
                return fake_run(command, label, authenticated=authenticated, cwd=cwd)

            output.unlink()
            summary.unlink()
            with patch.dict(os.environ, env), patch.object(pr_review, "run", side_effect=broken_run), \
                 patch.object(pr_review, "acquire_repositories", return_value=root / "prisk-candidate"), \
                 redirect_stderr(io.StringIO()):
                self.assertEqual(pr_review.main(), 1)
            self.assertFalse(output.exists(), "invalid snapshot must never reach write-scoped job")
            self.assertIn("No assessment was produced", summary.read_text())

    def test_manual_review_uses_current_protected_base_when_pr_base_is_stale(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            event = root / "event.json"
            event.write_text(json.dumps({"inputs": {"pr_number": "7"}}))
            summary_path = root / "summary.md"
            commands = []

            def fake_run(command, label, *, authenticated=False, cwd=None):
                commands.append((command, label))
                if label == "retrieve PR metadata":
                    return json.dumps(pr_payload(base=BASE))
                if label == "verify protected PR base":
                    return json.dumps({"protected": True, "commit": {"sha": CURRENT_BASE}})
                return "Risk: current protected base\n" if label == "assess PR Git objects" else ""

            env = {
                "GITHUB_REPOSITORY": REPO,
                "GITHUB_SHA": TRUSTED,
                "GITHUB_REF": "refs/heads/main",
                "GITHUB_EVENT_NAME": "workflow_dispatch",
                "GITHUB_EVENT_PATH": str(event),
                "GITHUB_STEP_SUMMARY": str(summary_path),
                "RUNNER_TEMP": str(root),
            }
            with patch.dict(os.environ, env), patch.object(pr_review, "run", side_effect=fake_run), patch.object(
                pr_review, "acquire_repositories", return_value=root / "prisk-candidate"
            ) as acquire:
                pr_review.review()
            self.assertEqual(acquire.call_args.args[0].base_sha, CURRENT_BASE)
            assess = next(cmd for cmd, label in commands if label == "assess PR Git objects")
            self.assertEqual(assess[assess.index("--base") + 1], CURRENT_BASE)
            self.assertIn(CURRENT_BASE, summary_path.read_text())
            self.assertNotIn(BASE, summary_path.read_text())

    def test_automatic_review_accepts_fresh_ci_base_with_stale_pr_base_metadata(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            event = root / "event.json"
            event.write_text(json.dumps(ci_event([
                {"number": 7, "base": {"sha": CURRENT_BASE}, "head": {"sha": HEAD}}
            ])))
            summary_path = root / "summary.md"

            def fake_run(command, label, *, authenticated=False, cwd=None):
                if label == "retrieve PR metadata":
                    return json.dumps(pr_payload(base=BASE))
                if label == "verify protected PR base":
                    return json.dumps({"protected": True, "commit": {"sha": CURRENT_BASE}})
                return "Risk: CI-bound base\n" if label == "assess PR Git objects" else ""

            env = {
                "GITHUB_REPOSITORY": REPO,
                "GITHUB_SHA": TRUSTED,
                "GITHUB_REF": "refs/heads/main",
                "GITHUB_EVENT_NAME": "workflow_run",
                "GITHUB_EVENT_PATH": str(event),
                "GITHUB_STEP_SUMMARY": str(summary_path),
                "RUNNER_TEMP": str(root),
            }
            with patch.dict(os.environ, env), patch.object(pr_review, "run", side_effect=fake_run), patch.object(
                pr_review, "acquire_repositories", return_value=root / "prisk-candidate"
            ) as acquire:
                pr_review.review()
            self.assertEqual(acquire.call_args.args[0].base_sha, CURRENT_BASE)
            self.assertIn(CURRENT_BASE, summary_path.read_text())

    def test_automatic_review_rejects_stale_ci_base_with_manual_fallback(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            event = root / "event.json"
            event.write_text(json.dumps(ci_event()))
            summary_path = root / "summary.md"
            labels = []

            def fake_run(command, label, *, authenticated=False, cwd=None):
                labels.append(label)
                if label == "retrieve PR metadata":
                    return json.dumps(pr_payload(base=BASE))
                if label == "verify protected PR base":
                    return json.dumps({"protected": True, "commit": {"sha": CURRENT_BASE}})
                self.fail("stale CI base must stop before any Git acquisition or build")

            env = {
                "GITHUB_REPOSITORY": REPO,
                "GITHUB_SHA": TRUSTED,
                "GITHUB_REF": "refs/heads/main",
                "GITHUB_EVENT_NAME": "workflow_run",
                "GITHUB_EVENT_PATH": str(event),
                "GITHUB_STEP_SUMMARY": str(summary_path),
                "RUNNER_TEMP": str(root),
            }
            with patch.dict(os.environ, env), patch.object(
                pr_review, "run", side_effect=fake_run
            ), redirect_stderr(io.StringIO()):
                self.assertEqual(pr_review.main(), 1)
            self.assertEqual(labels, ["retrieve PR metadata", "verify protected PR base"])
            self.assertIn("use manual dispatch", summary_path.read_text())

    def test_unprotected_branch_fails_before_build_with_explicit_summary(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            event = root / "event.json"
            event.write_text(json.dumps({"inputs": {"pr_number": "7"}}))
            summary = root / "summary.md"
            labels = []

            def fake_run(command, label, *, authenticated=False, cwd=None):
                labels.append(label)
                if label == "retrieve PR metadata":
                    return json.dumps(pr_payload())
                if label == "verify protected PR base":
                    return json.dumps({"protected": False, "commit": {"sha": BASE}})
                self.fail("review must stop before build")

            env = {
                "GITHUB_REPOSITORY": REPO,
                "GITHUB_SHA": TRUSTED,
                "GITHUB_REF": "refs/heads/main",
                "GITHUB_EVENT_NAME": "workflow_dispatch",
                "GITHUB_EVENT_PATH": str(event),
                "GITHUB_STEP_SUMMARY": str(summary),
                "RUNNER_TEMP": str(root),
            }
            with patch.dict(os.environ, env), patch.object(
                pr_review, "run", side_effect=fake_run
            ), redirect_stderr(io.StringIO()):
                self.assertEqual(pr_review.main(), 1)
            self.assertEqual(labels, ["retrieve PR metadata", "verify protected PR base"])
            self.assertIn("No assessment was produced", summary.read_text())

    def test_invalid_utf8_event_fails_with_explicit_summary(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            event = root / "event.json"
            event.write_bytes(b"\xff")
            summary = root / "summary.md"
            env = {
                "GITHUB_REPOSITORY": REPO,
                "GITHUB_SHA": TRUSTED,
                "GITHUB_REF": "refs/heads/main",
                "GITHUB_EVENT_NAME": "workflow_dispatch",
                "GITHUB_EVENT_PATH": str(event),
                "GITHUB_STEP_SUMMARY": str(summary),
                "RUNNER_TEMP": str(root),
            }
            with patch.dict(os.environ, env), redirect_stderr(io.StringIO()):
                self.assertEqual(pr_review.main(), 1)
            self.assertIn("No assessment was produced", summary.read_text())

    def test_workflow_uses_default_branch_read_only_triggers_and_no_untrusted_checkout(self):
        import yaml

        workflow = yaml.safe_load(Path(".github/workflows/prisk-review.yml").read_text())
        triggers = workflow.get("on", workflow.get(True))
        self.assertIn("workflow_run", triggers)
        self.assertIn("workflow_dispatch", triggers)
        self.assertNotIn("pull_request", triggers)
        self.assertNotIn("pull_request_target", triggers)
        self.assertEqual(workflow["permissions"], {"contents": "read", "pull-requests": "read"})
        self.assertFalse(any("uses" in step for job in workflow["jobs"].values() for step in job["steps"]))


if __name__ == "__main__":
    unittest.main()
