"""Guard the documentation URL, route scope and deploy trust boundary."""

import json
import unittest
from pathlib import Path

import yaml


ROOT = Path(__file__).resolve().parents[2]


class DocsDeploymentTests(unittest.TestCase):
    def test_assets_are_mounted_only_on_the_documentation_subpath(self):
        config = json.loads((ROOT / "wrangler.jsonc").read_text())
        self.assertEqual(config["name"], "prisk-docs")
        # Newer compatibility dates need a newer workerd than pinned Wrangler.
        self.assertEqual(config["compatibility_date"], "2026-10-13")
        self.assertFalse(config["workers_dev"])
        self.assertEqual(
            config["routes"],
            [
                {"pattern": "wearelunatic.com/prisk", "zone_name": "wearelunatic.com"},
                {"pattern": "wearelunatic.com/prisk/*", "zone_name": "wearelunatic.com"},
            ],
        )
        self.assertEqual(config["assets"]["directory"], "./site")
        self.assertEqual(config["assets"]["base_path"], "/prisk")
        self.assertEqual(config["assets"]["not_found_handling"], "404-page")

    def test_canonical_url_matches_the_route(self):
        site = yaml.safe_load((ROOT / "mkdocs.yml").read_text())
        self.assertEqual(site["site_url"], "https://wearelunatic.com/prisk/")

    def test_only_a_successful_release_tag_build_can_deploy(self):
        workflow = yaml.load(
            (ROOT / ".github/workflows/docs.yml").read_text(), Loader=yaml.BaseLoader
        )
        self.assertEqual(workflow["permissions"], {"contents": "read"})
        self.assertEqual(workflow["on"]["push"], {"tags": ["v*"]})
        self.assertIn("pull_request", workflow["on"])
        self.assertIn("workflow_dispatch", workflow["on"])
        build = workflow["jobs"]["build"]
        publish = workflow["jobs"]["publish"]
        self.assertEqual(publish["needs"], "build")
        self.assertEqual(
            publish["if"],
            "startsWith(github.ref, 'refs/tags/v') && "
            "(github.event_name == 'push' || github.event_name == 'workflow_dispatch')",
        )
        self.assertNotIn("CLOUDFLARE_API_TOKEN", str(build))
        self.assertEqual(publish["steps"][0]["with"]["fetch-depth"], "0")
        self.assertIn(
            "git merge-base --is-ancestor HEAD origin/main", publish["steps"][1]["run"]
        )
        self.assertNotIn("CLOUDFLARE_API_TOKEN", str(publish["steps"][1]))
        deploy = publish["steps"][-1]
        self.assertEqual(
            deploy["run"], "npx --yes wrangler@4.148.0 deploy --config wrangler.jsonc"
        )
        self.assertEqual(
            deploy["env"]["CLOUDFLARE_API_TOKEN"], "${{ secrets.CLOUDFLARE_API_TOKEN }}"
        )
        self.assertEqual(
            deploy["env"]["CLOUDFLARE_ACCOUNT_ID"], "${{ secrets.CLOUDFLARE_ACCOUNT_ID }}"
        )

    def test_release_please_dispatches_docs_on_the_new_tag(self):
        release = yaml.load(
            (ROOT / ".github/workflows/release-please.yml").read_text(),
            Loader=yaml.BaseLoader,
        )
        self.assertEqual(release["permissions"]["actions"], "write")
        steps = release["jobs"]["release-please"]["steps"]
        self.assertEqual(steps[0]["id"], "release")
        self.assertRegex(
            steps[0]["uses"], r"^googleapis/release-please-action@[0-9a-f]{40}$"
        )
        dispatch = steps[-1]
        self.assertEqual(dispatch["if"], "steps.release.outputs.release_created == 'true'")
        self.assertEqual(
            dispatch["run"], 'gh workflow run docs.yml --repo "$GH_REPO" --ref "$TAG"'
        )
        self.assertEqual(dispatch["env"]["GH_REPO"], "${{ github.repository }}")
        self.assertEqual(dispatch["env"]["TAG"], "${{ steps.release.outputs.tag_name }}")
        self.assertEqual(dispatch["env"]["GH_TOKEN"], "${{ github.token }}")


if __name__ == "__main__":
    unittest.main()
