"""Offline evaluation intake tests. No candidate repository code is run."""

import json
import io
import os
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

from scripts import v4_corpus


class CorpusTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="prisk-v4-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.repo = self.root / "candidate"
        subprocess.run(["git", "init", "-q", "-b", "main", str(self.repo)], check=True)
        self.git("config", "user.name", "fixture")
        self.git("config", "user.email", "fixture@example.invalid")
        (self.repo / "README.md").write_text("base\n")
        self.git("add", "README.md")
        self.git("commit", "-qm", "base")
        self.base = self.git("rev-parse", "HEAD").stdout.strip()
        (self.repo / "README.md").write_text("head\n")
        self.git("commit", "-qam", "head")
        self.head = self.git("rev-parse", "HEAD").stdout.strip()
        (self.repo / "README.md").write_text("holdout\n")
        self.git("commit", "-qam", "holdout")
        self.holdout_head = self.git("rev-parse", "HEAD").stdout.strip()
        self.manifest_path = self.root / "manifest.json"

    def git(self, *args):
        return subprocess.run(
            ["git", "-C", str(self.repo), *args],
            check=True,
            capture_output=True,
            text=True,
        )

    def manifest(self, cases=None):
        if cases is None:
            cases = [
                self.case("case-b", "holdout"),
                self.case("case-a", "development"),
            ]
        self.manifest_path.write_text(json.dumps({"format_version": 1, "cases": cases}))
        return self.manifest_path

    def case(self, name, split):
        return {
            "id": name,
            "repository": "candidate",
            "base_sha": self.base,
            "head_sha": self.holdout_head if split == "holdout" else self.head,
            "split": split,
        }

    def trusted_binary(self, snapshot=None, exit_code=0):
        trusted = self.root / "trusted"
        trusted.mkdir(exist_ok=True)
        path = trusted / "prisk"
        dynamic_head = snapshot is None
        if snapshot is None:
            snapshot = {
                "schema_version": "0.4.0",
                "tool_version": "3.2.0",
                "comparison": {
                    "base": {"resolved_sha": self.base},
                    "head": {"resolved_sha": self.head},
                },
                "assessment": {
                    "risk": {},
                    "review_load": {},
                    "coherence": {},
                    "review_readiness": {},
                },
                "coverage": {"analyzed_files": 0, "gaps": [{"path": "README.md"}]},
                "report_gaps": [{"reason": "not_provided"}],
            }
        # This test stub is created outside the analyzed repository. The
        # candidate's similarly named script must never be launched.
        if dynamic_head:
            path.write_text(
                f"#!{sys.executable}\n"
                "import json, sys\n"
                f"snapshot = {snapshot!r}\n"
                "for arg in sys.argv[1:]:\n"
                "    if arg.startswith('--head='):\n"
                "        snapshot['comparison']['head']['resolved_sha'] = arg.partition('=')[2]\n"
                "print(json.dumps(snapshot))\n"
                f"sys.exit({exit_code})\n"
            )
        else:
            path.write_text(
                "#!/bin/sh\n"
                + "printf '%s\\n' '" + json.dumps(snapshot) + "'\n"
                + "exit " + str(exit_code) + "\n"
            )
        path.chmod(0o755)
        return path

    def test_manifest_requires_pinned_distinct_commits_and_unlabeled_splits(self):
        path = self.manifest()
        cases = v4_corpus.read_manifest(path)
        self.assertEqual([case.case_id for case in cases], ["case-a", "case-b"])

        for invalid in (
            [self.case("duplicate", "development"), self.case("duplicate", "holdout")],
            [dict(self.case("bad", "development"), head_sha="HEAD"), self.case("ok", "holdout")],
            [dict(self.case("bad", "development"), labels=["safe"]), self.case("ok", "holdout")],
            [self.case("a", "development"), self.case("b", "development")],
            [self.case("a", "development"), dict(self.case("b", "holdout"), base_sha=self.holdout_head)],
        ):
            with self.subTest(invalid=invalid):
                with self.assertRaises(v4_corpus.CorpusError):
                    v4_corpus.read_manifest(self.manifest(invalid))

        observational = [self.case("ob-a", "observational"),
                         dict(self.case("ob-b", "observational"), head_sha=self.holdout_head)]
        self.assertEqual(len(v4_corpus.read_manifest(self.manifest(observational))), 2)
        with self.assertRaises(v4_corpus.CorpusError):
            v4_corpus.read_manifest(self.manifest([
                self.case("ob-a", "observational"), self.case("ob-b", "development")
            ]))

    def test_real_git_objects_are_assessed_without_running_candidate_script(self):
        marker = self.root / "candidate-executed"
        candidate_bin = self.repo / "prisk"
        candidate_bin.write_text("#!/bin/sh\ntouch '" + str(marker) + "'\n")
        candidate_bin.chmod(0o755)
        trusted = self.trusted_binary()

        result = v4_corpus.evaluate(self.manifest(), trusted)
        # A successful run can still contain native and report-level gaps.
        self.assertEqual(result["status"], "collected")
        self.assertEqual([case["id"] for case in result["cases"]], ["case-a", "case-b"])
        self.assertEqual(result["cases"][0]["snapshot"]["coverage"]["gaps"], [{"path": "README.md"}])
        self.assertEqual(result["cases"][0]["gap_counts"], {"file": 1, "report": 1})
        self.assertFalse(marker.exists())
        self.assertEqual(self.git("rev-parse", "HEAD").stdout.strip(), self.holdout_head)

        with self.assertRaises(v4_corpus.CorpusError):
            v4_corpus.evaluate(self.manifest(), candidate_bin)
        self.assertFalse(marker.exists())

    def test_failures_are_explicit_and_never_reported_as_clean(self):
        failed = v4_corpus.evaluate(self.manifest(), self.trusted_binary(exit_code=1))
        self.assertEqual(failed["status"], "incomplete")
        self.assertEqual([case["status"] for case in failed["cases"]], ["gap", "gap"])
        self.assertEqual([case["reason"] for case in failed["cases"]], ["assessment_failed"] * 2)
        self.assertNotIn("snapshot", failed["cases"][0])

        mismatch = self.trusted_binary(snapshot={
            "schema_version": "0.4.0",
            "comparison": {"base": {"resolved_sha": "0" * 40}, "head": {"resolved_sha": self.head}},
            "assessment": {"risk": {}, "review_load": {}, "coherence": {}, "review_readiness": {}},
        })
        result = v4_corpus.evaluate(self.manifest(), mismatch)
        self.assertEqual([case["reason"] for case in result["cases"]], ["revision_mismatch"] * 2)

    def test_command_exit_code_reflects_collection_not_snapshot_gaps(self):
        output = io.StringIO()
        with redirect_stdout(output):
            code = v4_corpus.main([
                "--manifest", str(self.manifest()),
                "--prisk-bin", str(self.trusted_binary()),
            ])
        self.assertEqual(code, 0)
        collected = json.loads(output.getvalue())
        self.assertEqual(collected["status"], "collected")
        self.assertEqual(collected["cases"][0]["gap_counts"], {"file": 1, "report": 1})

        with redirect_stdout(io.StringIO()):
            failed = v4_corpus.main([
                "--manifest", str(self.manifest()),
                "--prisk-bin", str(self.trusted_binary(exit_code=1)),
            ])
        self.assertEqual(failed, 1)

    def test_oversized_snapshot_is_a_gap_without_leaking_its_contents(self):
        binary = self.trusted_binary(snapshot={
            "comparison": {"base": {"resolved_sha": self.base}, "head": {"resolved_sha": self.head}},
            "untrusted_payload": "x" * 1024,
        })
        with patch.object(v4_corpus, "MAX_SNAPSHOT_BYTES", 128):
            result = v4_corpus.evaluate(self.manifest(), binary)
        self.assertEqual(result["status"], "incomplete")
        self.assertEqual([case["reason"] for case in result["cases"]], ["snapshot_size_exceeded"] * 2)
        self.assertNotIn("untrusted_payload", json.dumps(result))

    def test_unbounded_stdout_is_stopped_at_the_snapshot_limit(self):
        # A trusted test fixture is deliberately noisy. Candidate code is not
        # run; a size breach must stop collection rather than fill the disk.
        binary = self.trusted_binary()
        binary.write_text("#!/bin/sh\nwhile :; do printf '0123456789abcdef'; done\n")
        with patch.object(v4_corpus, "MAX_SNAPSHOT_BYTES", 1024), patch.object(
            v4_corpus, "CASE_TIMEOUT_SECONDS", 5
        ):
            result = v4_corpus.evaluate(self.manifest(), binary)
        self.assertEqual([case["reason"] for case in result["cases"]], ["snapshot_size_exceeded"] * 2)

    def test_timeout_does_not_wait_for_child_holding_stdout(self):
        # A trusted test fixture spawns a child with the output pipe open.
        # The collector must still return a gap within the per-case bound.
        binary = self.trusted_binary()
        # A longer-lived child makes a six-second allowance generous on CI
        # while still detecting a leaked child in either comparison.
        binary.write_text("#!/bin/sh\nsleep 8 &\nwait\n")
        manifest = self.manifest()
        start = time.monotonic()
        with patch.object(v4_corpus, "CASE_TIMEOUT_SECONDS", 0.25):
            result = v4_corpus.evaluate(manifest, binary)
        self.assertEqual([case["reason"] for case in result["cases"]], ["assessment_timeout"] * 2)
        self.assertLess(time.monotonic() - start, 6)

    @unittest.skipUnless(os.name == "posix", "process-group cleanup is POSIX-specific")
    def test_parent_exit_with_inherited_stdout_stops_its_child(self):
        trusted = self.trusted_binary()
        child_pid_path = self.root / "child.pid"
        trusted.write_text(
            f"#!{sys.executable}\n"
            "import subprocess, sys\n"
            "child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(20)'], "
            "stdout=sys.stdout, stderr=subprocess.DEVNULL)\n"
            "with open(sys.argv[1], 'w', encoding='utf-8') as output:\n"
            "    output.write(str(child.pid))\n"
        )
        start = time.monotonic()
        _, failure = v4_corpus._run_bounded([str(trusted), str(child_pid_path)], os.environ.copy())
        child_pid = int(child_pid_path.read_text(encoding="utf-8"))

        def child_running():
            try:
                os.kill(child_pid, 0)
            except ProcessLookupError:
                return False
            return True

        try:
            self.assertEqual(failure, "assessment_timeout")
            self.assertLess(time.monotonic() - start, 6)
            deadline = time.monotonic() + 2
            while child_running() and time.monotonic() < deadline:
                time.sleep(0.05)
            self.assertFalse(child_running(), "trusted descendant survived its timed-out parent")
        finally:
            if child_running():
                os.kill(child_pid, signal.SIGKILL)

    def test_deeply_nested_snapshot_returns_a_gap(self):
        binary = self.trusted_binary()
        binary.write_text(
            f"#!{sys.executable}\n"
            "import sys\n"
            "sys.stdout.write('[' * 2000 + ']' * 2000)\n"
        )
        result = v4_corpus.evaluate(self.manifest(), binary)
        self.assertEqual([case["reason"] for case in result["cases"]], ["invalid_assessment"] * 2)

    def test_manifest_size_and_case_count_are_bounded(self):
        self.manifest_path.write_bytes(b" " * (v4_corpus.MAX_MANIFEST_BYTES + 1))
        with self.assertRaises(v4_corpus.CorpusError):
            v4_corpus.read_manifest(self.manifest_path)
        cases = [self.case("case-" + str(i), "development") for i in range(v4_corpus.MAX_CASES)]
        cases.append(self.case("extra", "holdout"))
        with self.assertRaises(v4_corpus.CorpusError):
            v4_corpus.read_manifest(self.manifest(cases))

    def test_same_commit_comparison_cannot_appear_in_both_splits(self):
        cases = [self.case("development", "development"), dict(self.case("holdout", "holdout"), head_sha=self.head)]
        with self.assertRaises(v4_corpus.CorpusError):
            v4_corpus.read_manifest(self.manifest(cases))

    def test_duplicate_manifest_keys_are_not_silently_overridden(self):
        path = self.manifest()
        path.write_text(path.read_text().replace('"format_version": 1', '"format_version": 1, "format_version": 1'))
        with self.assertRaises(v4_corpus.CorpusError):
            v4_corpus.read_manifest(path)


if __name__ == "__main__":
    unittest.main()
