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

    def test_all_release_jobs_use_the_same_verified_commit(self):
        verify = self.workflow["jobs"]["verify"]
        self.assertEqual(verify.get("outputs", {}).get("sha"), "${{ steps.verified_tag.outputs.sha }}")
        self.assertIn('--commit "$RELEASE_SHA"', step(self.workflow, "Require green CI on the tagged commit")["run"])
        self.assertNotIn("GITHUB_SHA", step(self.workflow, "Require green CI on the tagged commit")["run"])
        self.assertEqual(self.workflow["jobs"]["build"]["steps"][0]["with"]["ref"],
                         "${{ needs.verify.outputs.sha || github.ref }}")
        self.assertEqual(self.workflow["jobs"]["publish"]["steps"][0]["with"]["ref"],
                         "${{ needs.verify.outputs.sha }}")

    def test_untrusted_version_never_becomes_shell_source(self):
        resolve = step(self.workflow, "Resolve release tag")
        self.assertEqual(resolve.get("env", {}).get("INPUT_VERSION"), "${{ inputs.version }}")
        self.assertIn("invalid release version", resolve["run"])
        for item in self.workflow["jobs"]["verify"]["steps"]:
            if "run" in item:
                self.assertNotIn("${{ inputs.version }}", item["run"])
                self.assertNotIn("${{ steps.release.outputs.version }}", item["run"])


if __name__ == "__main__":
    unittest.main()
