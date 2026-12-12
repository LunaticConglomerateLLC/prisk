import hashlib
import unittest

import pilot


class RankingTests(unittest.TestCase):
    def test_rank_key_is_sha256_of_seed_repo_number(self):
        expected = hashlib.sha256(b"prisk-v1-pilot-2026-12/pytest-dev/pytest/123").hexdigest()
        self.assertEqual(pilot.rank_key("pytest-dev/pytest", 123), expected)

    def test_select_takes_lowest_rank_and_is_order_independent(self):
        prs = [{"number": n} for n in range(1, 40)]
        a = pilot.select("o/r", prs, 5)
        b = pilot.select("o/r", list(reversed(prs)), 5)
        self.assertEqual([p["number"] for p in a], [p["number"] for p in b])
        self.assertEqual(len(a), 5)
        keys = [pilot.rank_key("o/r", p["number"]) for p in a]
        self.assertEqual(keys, sorted(keys))


class EligibilityTests(unittest.TestCase):
    def base(self, **kw):
        pr = {
            "mergedAt": "2026-03-01T00:00:00Z",
            "baseRefName": "main",
            "author": {"login": "a", "__typename": "User"},
        }
        pr.update(kw)
        return pr

    def test_accepts_user_authored_default_branch_pr_in_window(self):
        self.assertTrue(pilot.eligible(self.base(), "main"))

    def test_rejects_bot_author(self):
        self.assertFalse(pilot.eligible(self.base(author={"login": "x", "__typename": "Bot"}), "main"))

    def test_rejects_deleted_author(self):
        self.assertFalse(pilot.eligible(self.base(author=None), "main"))

    def test_rejects_other_base_branch(self):
        self.assertFalse(pilot.eligible(self.base(baseRefName="release"), "main"))

    def test_window_bounds_are_inclusive_start_and_end(self):
        self.assertTrue(pilot.eligible(self.base(mergedAt="2026-01-01T00:00:00Z"), "main"))
        self.assertTrue(pilot.eligible(self.base(mergedAt="2026-08-31T23:59:59Z"), "main"))
        self.assertFalse(pilot.eligible(self.base(mergedAt="2025-12-31T23:59:59Z"), "main"))
        self.assertFalse(pilot.eligible(self.base(mergedAt="2026-09-01T00:00:00Z"), "main"))


class RoleTests(unittest.TestCase):
    def test_roles(self):
        cases = {
            "package-lock.json": "lockfile",
            "Cargo.lock": "lockfile",
            "go.sum": "lockfile",
            "package.json": "manifest",
            "crates/x/Cargo.toml": "manifest",
            "pom.xml": "manifest",
            ".github/workflows/ci.yml": "ci",
            "docs/guide.md": "docs",
            "README.md": "docs",
            "src/a_test.go": "test",
            "tests/test_a.py": "test",
            "src/a.test.ts": "test",
            "src/main/java/FooTests.java": "test",
            "spec/models/user_spec.rb": "test",
            "vendor/x/y.go": "generated",
            "dist/app.min.js": "generated",
            "api/foo.pb.go": "generated",
            "config/app.yaml": "data",
            "src/lib.rs": "code",
            "src/app.tsx": "code",
            "Makefile": "other",
            "image.png": "binary",
        }
        for path, role in cases.items():
            with self.subTest(path=path):
                self.assertEqual(pilot.classify_role(path), role)

    def test_test_beats_docs_directory_name(self):
        self.assertEqual(pilot.classify_role("docs/tests/test_x.py"), "test")


class LanguageTests(unittest.TestCase):
    def test_language_by_extension(self):
        self.assertEqual(pilot.language_of("a.tsx"), "typescript")
        self.assertEqual(pilot.language_of("a.ts"), "typescript")
        self.assertEqual(pilot.language_of("a.js"), "javascript")
        self.assertEqual(pilot.language_of("a.py"), "python")
        self.assertEqual(pilot.language_of("a.go"), "go")
        self.assertEqual(pilot.language_of("a.rs"), "rust")
        self.assertEqual(pilot.language_of("a.java"), "java")
        self.assertEqual(pilot.language_of("a.rb"), "ruby")
        self.assertEqual(pilot.language_of("a.xyz"), "other")

    def test_candidate_languages(self):
        self.assertTrue(pilot.in_candidate_set("typescript"))
        self.assertFalse(pilot.in_candidate_set("ruby"))


class HunkTests(unittest.TestCase):
    def test_parse_hunk_ranges_new_side(self):
        diff = (
            "diff --git a/x.py b/x.py\n--- a/x.py\n+++ b/x.py\n"
            "@@ -3,0 +4,2 @@\n+a\n+b\n"
            "@@ -10 +12 @@\n-c\n+d\n"
            "@@ -20,2 +21,0 @@\n-e\n-f\n"
        )
        self.assertEqual(pilot.parse_new_ranges(diff), {"x.py": [(4, 5), (12, 12), (21, 21)]})

    def test_hunk_count(self):
        self.assertEqual(pilot.count_hunks("@@ -1 +1 @@\n@@ -5 +5 @@\n"), 2)


class OutcomeTests(unittest.TestCase):
    def test_revert_matches_merge_or_pr_commit(self):
        msg = 'Revert "x (#5)"\n\nThis reverts commit abc123def.\n'
        self.assertTrue(pilot.is_revert_of(msg, {"abc123def"}))
        self.assertFalse(pilot.is_revert_of(msg, {"zzz"}))

    def test_followup_requires_reference_and_keyword(self):
        self.assertTrue(pilot.is_followup(5, "fix: regression from #5"))
        self.assertTrue(pilot.is_followup(5, "Follow-up to #5"))
        self.assertFalse(pilot.is_followup(5, "refactor things (#6)"))
        self.assertFalse(pilot.is_followup(5, "fix thing in #55"))
        self.assertFalse(pilot.is_followup(5, "add docs for #5"))

    def test_review_rounds_counts_distinct_commits(self):
        events = [
            {"commit": "a", "time": "2026-01-01T00:00:00Z"},
            {"commit": "a", "time": "2026-01-01T01:00:00Z"},
            {"commit": "b", "time": "2026-01-02T00:00:00Z"},
        ]
        self.assertEqual(pilot.review_rounds(events), 2)


class StatsTests(unittest.TestCase):
    def test_auc_perfect_inverse_and_tie(self):
        self.assertEqual(pilot.auc([1, 2, 3, 4], [0, 0, 1, 1]), 1.0)
        self.assertEqual(pilot.auc([4, 3, 2, 1], [0, 0, 1, 1]), 0.0)
        self.assertEqual(pilot.auc([1, 1, 1, 1], [0, 0, 1, 1]), 0.5)

    def test_auc_undefined_without_both_classes(self):
        self.assertIsNone(pilot.auc([1, 2], [1, 1]))

    def test_wilson_interval_known_value(self):
        lo, hi = pilot.wilson(5, 100)
        self.assertAlmostEqual(lo, 0.0215, places=3)
        self.assertAlmostEqual(hi, 0.1118, places=3)

    def test_wilson_zero_denominator_is_none(self):
        self.assertIsNone(pilot.wilson(0, 0))

    def test_spearman_monotone(self):
        self.assertAlmostEqual(pilot.spearman([1, 2, 3, 4], [10, 20, 30, 40]), 1.0)
        self.assertAlmostEqual(pilot.spearman([1, 2, 3, 4], [4, 3, 2, 1]), -1.0)

    def test_quantile(self):
        self.assertEqual(pilot.quantile([1, 2, 3, 4, 5], 0.5), 3)
        self.assertEqual(pilot.quantile([], 0.5), None)


class WeakeningTests(unittest.TestCase):
    def test_removed_assertions_exceed_added(self):
        removed = ["  assert x == 1", "  assert y"]
        added = ["  assert x"]
        self.assertTrue(pilot.weakened(removed, added))
        self.assertFalse(pilot.weakened(added, removed))
        self.assertFalse(pilot.weakened(["print(1)"], []))


if __name__ == "__main__":
    unittest.main()
