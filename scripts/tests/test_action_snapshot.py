"""Exercise the composite action's snapshot output without running a PR checkout."""

import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml


class ActionSnapshotTest(unittest.TestCase):
    def test_snapshot_output_is_an_uploadable_absolute_path(self):
        action = yaml.safe_load(Path("action.yml").read_text())
        assess = next(step for step in action["runs"]["steps"] if step.get("id") == "assess")

        with tempfile.TemporaryDirectory() as root:
            root = Path(root)
            action_dir = root / "trusted-action"
            binary = action_dir / "target" / "release" / "prisk"
            binary.parent.mkdir(parents=True)
            binary.write_text(
                "#!/bin/sh\n"
                "case \" $* \" in\n"
                "  *' --format json '*) printf '{\"test\":true}\\n' ;;\n"
                "  *) printf 'test summary\\n' ;;\n"
                "esac\n"
            )
            binary.chmod(0o700)

            runner_temp = root / "runner-temp"
            runner_temp.mkdir()
            output_file = root / "outputs"
            summary_file = root / "summary"
            env = os.environ.copy()
            env.update(
                PRISK_REPO=str(root / "untrusted-checkout"),
                PRISK_BASE="base-sha",
                PRISK_HEAD="head-sha",
                PRISK_MODE="merge-base",
                PRISK_MAX_PRIORITIES="3",
                BASE_REPO="example/prisk",
                BASE_BRANCH="main",
                GH_TOKEN="",
                RUNNER_TEMP=str(runner_temp),
                GITHUB_OUTPUT=str(output_file),
                GITHUB_STEP_SUMMARY=str(summary_file),
            )
            subprocess.run(["bash", "-e", "-c", assess["run"]], cwd=action_dir, env=env, check=True)

            snapshot = Path(output_file.read_text().strip().removeprefix("snapshot-path="))
            self.assertTrue(snapshot.is_absolute(), "snapshot-path must be absolute")
            self.assertTrue(snapshot.is_relative_to(runner_temp), "snapshot must stay outside the checkout")
            self.assertEqual(json.loads(snapshot.read_text()), {"test": True})
            self.assertIn("test summary", summary_file.read_text())


if __name__ == "__main__":
    unittest.main()
