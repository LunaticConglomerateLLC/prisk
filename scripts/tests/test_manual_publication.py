"""Check that the built manual stays focused on users across releases."""

import json
import re
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
SITE = ROOT / "site"
ENTRIES = (
    "README.md",
    "SECURITY.md",
    "crates/prisk/README.md",
    "crates/prisk-engine/README.md",
    "docs/index.md",
    "docs/getting-started/installation.md",
)
MAINTAINER_PATHS = (
    "project/",
    "getting-started/configuration/",
    "reference/modules/",
    "reference/backend-evaluation/",
    "security/threat-model/",
)


class PublishedManualTests(unittest.TestCase):
    def test_maintainer_pages_are_not_in_site_or_search(self):
        index = json.loads((SITE / "search/search_index.json").read_text())
        locations = {entry["location"].split("#", 1)[0] for entry in index["docs"]}
        for path in MAINTAINER_PATHS:
            with self.subTest(path=path):
                self.assertNotIn(path.rstrip("/"), locations)
                self.assertNotIn(path, locations)
                self.assertFalse((SITE / path / "index.html").exists())

    def test_user_entry_points_do_not_name_a_current_version(self):
        # Schema histories and historical changelogs are allowed to name versions.
        # A current-release claim in a user entry point will go stale on the
        # next release. Link to the authoritative latest release instead.
        claim = re.compile(
            r"\b(?:Version|PRisk)\s+v?\d+\.\d+\.\d+\b.{0,80}"
            r"\b(?:published|current|latest|available)\b",
            re.IGNORECASE,
        )
        for path in ENTRIES:
            with self.subTest(path=path):
                self.assertIsNone(claim.search((ROOT / path).read_text()), path)

    def test_home_and_installation_offer_real_paths_not_edit_links(self):
        home = (SITE / "index.html").read_text()
        install = (SITE / "getting-started/installation/index.html").read_text()
        self.assertIn("examples/github-action/", home)
        self.assertIn("security/limits/", home)
        self.assertIn("https://crates.io/crates/prisk", install)
        self.assertNotIn("edit/main/docs/", home)


if __name__ == "__main__":
    unittest.main()
