"""Keep manual release checks bound to the code that is actually published."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml


WORKFLOW = Path(".github/workflows/release.yml")


def step(workflow, name):
    return next(item for item in workflow["jobs"]["verify"]["steps"] if item["name"] == name)


def git(*args, cwd=None):
    result = subprocess.run(["git", "-c", "core.hooksPath=/dev/null", *args], cwd=cwd,
                            capture_output=True, text=True, check=True)
    return result.stdout.strip()


class ReleaseWorkflowTests(unittest.TestCase):
    def setUp(self):
        self.workflow = yaml.safe_load(WORKFLOW.read_text(encoding="utf-8"))

    def resolve(self, version, ref, publish="false"):
        with tempfile.TemporaryDirectory() as temp:
            output = Path(temp) / "output"
            env = {**os.environ, "INPUT_VERSION": version, "INPUT_PUBLISH": publish,
                   "GITHUB_REF": ref, "GITHUB_REF_NAME": ref.rsplit("/", 1)[-1],
                   "GITHUB_OUTPUT": str(output)}
            result = subprocess.run(["bash", "-e", "-c", step(self.workflow, "Resolve release tag")["run"]],
                                    env=env, capture_output=True, text=True, check=False)
            return result, output.read_text(encoding="utf-8") if output.exists() else None

    def test_bad_version_and_mismatched_tag_are_rejected_before_outputs(self):
        for version, ref in (("4.0.0; echo unsafe", "refs/heads/main"),
                             ("04.0.0", "refs/heads/main"),
                             ("4.0.0-rc.1", "refs/heads/main"),
                             ("4.0.0", "refs/tags/v3.2.0")):
            with self.subTest(version=version, ref=ref):
                result, output = self.resolve(version, ref, publish="true")
                self.assertNotEqual(result.returncode, 0)
                self.assertIsNone(output)
                self.assertNotIn("unsafe", result.stdout + result.stderr)

    def test_valid_version_and_branch_dry_run_resolve_without_publication(self):
        result, output = self.resolve("4.0.0", "refs/heads/main", publish="false")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "tag=v4.0.0\nversion=4.0.0\n")
        result, output = self.resolve("", "refs/heads/main", publish="false")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "tag=\nversion=\n")

    def test_tagged_dispatch_uses_tag_without_version_input(self):
        result, output = self.resolve("", "refs/tags/v4.0.0", publish="true")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "tag=v4.0.0\nversion=4.0.0\n")

    def test_manual_dispatch_cannot_check_main_instead_of_an_unreviewed_tag(self):
        with tempfile.TemporaryDirectory() as temp:
            origin = Path(temp) / "origin.git"
            checkout = Path(temp) / "checkout"
            git("init", "--bare", "--initial-branch=main", str(origin))
            git("clone", str(origin), str(checkout))
            git("config", "user.name", "PRisk test", cwd=checkout)
            git("config", "user.email", "prisk-test@example.invalid", cwd=checkout)
            git("commit", "--allow-empty", "-m", "trusted main", cwd=checkout)
            trusted = git("rev-parse", "HEAD", cwd=checkout)
            git("push", "origin", "main", cwd=checkout)
            git("switch", "--orphan", "unreviewed", cwd=checkout)
            git("commit", "--allow-empty", "-m", "unreviewed tag", cwd=checkout)
            git("tag", "v4.0.0", cwd=checkout)
            git("checkout", "v4.0.0", cwd=checkout)
            env = {**os.environ, "GITHUB_SHA": trusted, "RELEASE_TAG": "v4.0.0",
                   "GITHUB_OUTPUT": str(Path(temp) / "output")}
            result = subprocess.run(["bash", "-e", "-c", step(self.workflow, "Require tag to point to a main commit")["run"]],
                                    cwd=checkout, env=env, capture_output=True, text=True, check=False)
            self.assertNotEqual(result.returncode, 0, "an unreviewed tag must not pass using the dispatch main SHA")

    def test_main_tag_passes_even_if_dispatch_ref_sha_is_different(self):
        with tempfile.TemporaryDirectory() as temp:
            origin = Path(temp) / "origin.git"
            checkout = Path(temp) / "checkout"
            git("init", "--bare", "--initial-branch=main", str(origin))
            git("clone", str(origin), str(checkout))
            git("config", "user.name", "PRisk test", cwd=checkout)
            git("config", "user.email", "prisk-test@example.invalid", cwd=checkout)
            git("commit", "--allow-empty", "-m", "trusted main", cwd=checkout)
            trusted = git("rev-parse", "HEAD", cwd=checkout)
            git("tag", "v4.0.0", cwd=checkout)
            git("push", "origin", "main", cwd=checkout)
            git("switch", "--orphan", "dispatch-ref", cwd=checkout)
            git("commit", "--allow-empty", "-m", "dispatch ref", cwd=checkout)
            unrelated = git("rev-parse", "HEAD", cwd=checkout)
            git("checkout", "v4.0.0", cwd=checkout)
            env = {**os.environ, "GITHUB_SHA": unrelated, "RELEASE_TAG": "v4.0.0",
                   "GITHUB_OUTPUT": str(Path(temp) / "output")}
            result = subprocess.run(["bash", "-e", "-c", step(self.workflow, "Require tag to point to a main commit")["run"]],
                                    cwd=checkout, env=env, capture_output=True, text=True, check=False)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(Path(env["GITHUB_OUTPUT"]).read_text(encoding="utf-8"), f"sha={trusted}\n")

    def test_all_release_jobs_use_the_same_verified_commit(self):
        verify = self.workflow["jobs"]["verify"]
        self.assertEqual(verify.get("outputs", {}).get("sha"), "${{ steps.verified_tag.outputs.sha }}")
        self.assertIn('--commit "$RELEASE_SHA"', step(self.workflow, "Require green CI on the tagged commit")["run"])
        self.assertNotIn("GITHUB_SHA", step(self.workflow, "Require green CI on the tagged commit")["run"])
        self.assertIn("--branch main --event push", step(self.workflow, "Require green CI on the tagged commit")["run"])
        self.assertEqual(self.workflow["jobs"]["build"]["steps"][0]["with"]["ref"],
                         "${{ needs.verify.outputs.sha || github.ref }}")
        self.assertEqual(self.workflow["jobs"]["publish"]["steps"][0]["with"]["ref"],
                         "${{ needs.verify.outputs.sha }}")

    def test_ci_query_uses_the_verified_main_sha_not_the_dispatch_sha(self):
        with tempfile.TemporaryDirectory() as temp:
            gh = Path(temp) / "gh"
            capture = Path(temp) / "arguments"
            gh.write_text("#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$GH_CAPTURE\"\nprintf 'success\\n'\n",
                          encoding="utf-8")
            gh.chmod(0o700)
            checked_out = "a" * 40
            env = {**os.environ, "PATH": f"{temp}:{os.environ['PATH']}",
                   "RELEASE_SHA": checked_out, "GITHUB_SHA": "b" * 40,
                   "GH_CAPTURE": str(capture)}
            result = subprocess.run(["bash", "-e", "-c", step(self.workflow, "Require green CI on the tagged commit")["run"]],
                                    env=env, capture_output=True, text=True, check=False)
            self.assertEqual(result.returncode, 0, result.stderr)
            arguments = capture.read_text(encoding="utf-8").splitlines()
            self.assertEqual(arguments[arguments.index("--commit") + 1], checked_out)
            self.assertEqual(arguments[arguments.index("--branch") + 1], "main")
            self.assertEqual(arguments[arguments.index("--event") + 1], "push")

    def test_untrusted_version_never_becomes_shell_source(self):
        resolve = step(self.workflow, "Resolve release tag")
        self.assertEqual(resolve.get("env", {}).get("INPUT_VERSION"), "${{ inputs.version }}")
        self.assertIn("invalid release version", resolve["run"])
        for item in self.workflow["jobs"]["verify"]["steps"]:
            if "run" in item:
                self.assertNotIn("${{ inputs.version }}", item["run"])
                self.assertNotIn("${{ steps.release.outputs.version }}", item["run"])

    def test_release_regressions_run_in_docs_ci(self):
        docs = yaml.safe_load(Path(".github/workflows/docs.yml").read_text(encoding="utf-8"))
        commands = "\n".join(item.get("run", "") for item in docs["jobs"]["build"]["steps"])
        self.assertIn("python3 -m unittest discover -s scripts/tests -p 'test_release_workflow.py'", commands)


if __name__ == "__main__":
    unittest.main()
