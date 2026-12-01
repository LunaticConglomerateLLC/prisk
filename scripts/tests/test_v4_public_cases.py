"""Deterministic, metadata-only public PR sampling tests."""

import json
import unittest
from collections import Counter
from pathlib import Path

from scripts import v4_public_cases


class PublicCaseTests(unittest.TestCase):
    def setUp(self):
        self.calls = []

    def api(self, endpoint, **params):
        self.calls.append((endpoint, params))
        if endpoint.startswith("repos/") and endpoint.endswith("/pulls/"):
            raise AssertionError("unexpected endpoint")
        if endpoint.startswith("repos/") and "/pulls/" in endpoint:
            repo = endpoint.removeprefix("repos/").split("/pulls/")[0]
            number = int(endpoint.rsplit("/", 1)[-1])
            return {
                "number": number,
                "merged_at": "2026-05-01T12:00:00Z",
                "base": {"sha": f"{number:040x}", "repo": {"full_name": repo}},
                "head": {"sha": f"{number + 100:040x}"},
                "changed_files": 2,
                "additions": 12,
                "deletions": 3,
            }
        if endpoint.startswith("repos/"):
            repo = endpoint.removeprefix("repos/")
            return {"full_name": repo, "private": False, "license": {"spdx_id": v4_public_cases.REPOSITORIES[repo]}}
        self.assertEqual(endpoint, "search/issues")
        repo = params["q"].split(" ", 1)[0].removeprefix("repo:")
        page = params["page"]
        numbers = range(1000, 1012) if page == 1 else []
        return {"total_count": 12, "incomplete_results": False,
                "items": [{"number": n, "pull_request": {}} for n in numbers]}

    def test_sample_is_reproducible_balanced_and_contains_only_public_metadata(self):
        first = v4_public_cases.select_cases(self.api)
        second = v4_public_cases.select_cases(self.api)
        self.assertEqual(first, second)
        self.assertEqual(len(first["cases"]), 30)
        self.assertEqual({case["split"] for case in first["cases"]}, {"development", "holdout"})
        for repo, license_id in v4_public_cases.REPOSITORIES.items():
            cases = [case for case in first["cases"] if case["repository"] == repo]
            self.assertEqual(len(cases), 10)
            self.assertEqual(sum(case["split"] == "development" for case in cases), 7)
            self.assertEqual(sum(case["split"] == "holdout" for case in cases), 3)
            self.assertTrue(all(case["license"] == license_id for case in cases))
        self.assertFalse(any("body" in case or "author" in case or "review" in case for case in first["cases"]))

    def test_fails_closed_on_license_incomplete_search_and_missing_commit(self):
        original = self.api

        def malformed(endpoint, **params):
            response = original(endpoint, **params)
            if endpoint == "repos/tokio-rs/tracing":
                response["private"] = True
            return response

        with self.assertRaises(v4_public_cases.SampleError):
            v4_public_cases.select_cases(malformed)

        def incomplete(endpoint, **params):
            response = original(endpoint, **params)
            if endpoint == "search/issues":
                response["incomplete_results"] = True
            return response

        with self.assertRaises(v4_public_cases.SampleError):
            v4_public_cases.select_cases(incomplete)

        def missing(endpoint, **params):
            response = original(endpoint, **params)
            if "/pulls/" in endpoint:
                response["head"]["sha"] = "HEAD"
            return response

        with self.assertRaises(v4_public_cases.SampleError):
            v4_public_cases.select_cases(missing)

    def test_fails_closed_if_search_is_short_or_has_duplicate_identifiers(self):
        original = self.api

        def short(endpoint, **params):
            response = original(endpoint, **params)
            if endpoint == "search/issues":
                response["total_count"] = 9
                response["items"] = response["items"][:9]
            return response

        with self.assertRaises(v4_public_cases.SampleError):
            v4_public_cases.select_cases(short)

        def duplicates(endpoint, **params):
            response = original(endpoint, **params)
            if endpoint == "search/issues":
                response["items"][1]["number"] = response["items"][0]["number"]
            return response

        with self.assertRaises(v4_public_cases.SampleError):
            v4_public_cases.select_cases(duplicates)

    def test_exact_duplicate_comparisons_are_excluded_before_assessment(self):
        original = self.api
        first_two = sorted(range(1000, 1012), key=lambda n: v4_public_cases._rank(
            "selection", "tokio-rs/tracing", n
        ))[:2]

        def duplicate_git_comparison(endpoint, **params):
            response = original(endpoint, **params)
            if endpoint.startswith("repos/tokio-rs/tracing/pulls/") and response["number"] in first_two:
                response["base"]["sha"] = "a" * 40
                response["head"]["sha"] = "b" * 40
            return response

        sample = v4_public_cases.select_cases(duplicate_git_comparison)
        tracing = [case for case in sample["cases"] if case["repository"] == "tokio-rs/tracing"]
        self.assertEqual(len(tracing), 10)
        self.assertEqual(len({(case["base_sha"], case["head_sha"]) for case in tracing}), 10)
        self.assertEqual(len(sample["excluded_duplicate_comparisons"]["tokio-rs/tracing"]), 1)

    def test_committed_sample_has_only_pinned_public_metadata(self):
        path = Path(__file__).resolve().parents[2] / "study" / "public-pr-cases.json"
        sample = json.loads(path.read_text(encoding="utf-8"))
        self.assertEqual(sample["merged_window"], v4_public_cases.WINDOW)
        self.assertEqual(sample["selection_seed"], v4_public_cases.SEED)
        self.assertEqual(len(sample["cases"]), 30)
        self.assertEqual(Counter(case["split"] for case in sample["cases"]),
                         {"development": 21, "holdout": 9})
        self.assertEqual(len({case["id"] for case in sample["cases"]}), 30)
        self.assertEqual(len({(case["repository"], case["base_sha"], case["head_sha"])
                              for case in sample["cases"]}), 30)
        for repository, excluded in sample["excluded_duplicate_comparisons"].items():
            self.assertTrue(all(case["pull_request"] not in excluded
                                for case in sample["cases"] if case["repository"] == repository))
        for case in sample["cases"]:
            self.assertEqual(case["license"], v4_public_cases.REPOSITORIES[case["repository"]])
            self.assertEqual(case["url"],
                             f'https://github.com/{case["repository"]}/pull/{case["pull_request"]}')
            self.assertRegex(case["base_sha"], v4_public_cases.SHA)
            self.assertRegex(case["head_sha"], v4_public_cases.SHA)
            self.assertNotEqual(case["base_sha"], case["head_sha"])
            self.assertTrue(all(key not in case for key in ("author", "reviewer", "rating", "labels")))


if __name__ == "__main__":
    unittest.main()
