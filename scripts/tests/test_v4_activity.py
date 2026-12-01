"""Historical PR review-activity selection must not manufacture outcome labels."""

import copy
import unittest
from unittest.mock import patch

from scripts import v4_activity


BASE = "a" * 40
FIRST = "b" * 40
FINAL = "c" * 40


class ActivityTests(unittest.TestCase):
    def setUp(self):
        self.details = {
            "number": 17, "merged_at": "2026-05-04T12:00:00Z",
            "created_at": "2026-05-01T10:00:00Z",
            "user": {"login": "author"},
            "base": {"sha": BASE, "repo": {"full_name": "pallets/click"}},
            "head": {"sha": FINAL},
        }
        self.reviews = [
            {"id": 1, "user": {"login": "author", "type": "User"},
             "submitted_at": "2026-05-01T11:00:00Z", "commit_id": FIRST, "state": "APPROVED"},
            {"id": 2, "user": {"login": "reviewer", "type": "User"},
             "submitted_at": "2026-05-02T11:00:00Z", "commit_id": FIRST, "state": "CHANGES_REQUESTED"},
            {"id": 3, "user": {"login": "reviewer2", "type": "User"},
             "submitted_at": "2026-05-03T11:00:00Z", "commit_id": FINAL, "state": "APPROVED"},
        ]
        self.comments = []
        self.calls = []

    def api(self, endpoint, **params):
        self.calls.append((endpoint, params))
        if endpoint.endswith("/pulls/17"):
            return copy.deepcopy(self.details)
        if endpoint.endswith("/pulls/17/reviews"):
            return copy.deepcopy(self.reviews) if params["page"] == 1 else []
        if endpoint.endswith("/pulls/17/comments"):
            return copy.deepcopy(self.comments) if params["page"] == 1 else []
        if "/compare/" in endpoint:
            left, right = endpoint.split("/compare/")[1].split("...")
            if (left, right) == (BASE, FIRST):
                return {"status": "diverged", "total_commits": 2,
                        "merge_base_commit": {"sha": "d" * 40}}
            if (left, right) == (FIRST, FINAL):
                return {"status": "ahead", "merge_base_commit": {"sha": FIRST}}
            if (left, right) == (BASE, FINAL):
                return {"status": "ahead", "total_commits": 3,
                        "merge_base_commit": {"sha": BASE}}
            if (left, right) == (FINAL, FINAL):
                return {"status": "identical", "merge_base_commit": {"sha": FINAL}}
            raise AssertionError((left, right))
        raise AssertionError(endpoint)

    def test_selects_first_independent_human_review_revision_not_merged_head(self):
        case = v4_activity._case(self.api, "pallets/click", "BSD-3-Clause", 17)
        self.assertEqual((case["base_sha"], case["head_sha"]), ("d" * 40, FIRST))
        self.assertEqual(case["anchor_at"], "2026-05-02T11:00:00Z")
        self.assertEqual(case["activity"]["submitted_reviews"],
                         {"APPROVED": 0, "COMMENTED": 0, "CHANGES_REQUESTED": 1})
        self.assertEqual(case["activity"]["inline_comments"], 0)
        self.assertEqual(case["activity"]["has_submitted_human_review"], True)
        self.assertNotIn("risk", case)

    def test_inline_comment_before_review_is_first_event_when_revision_unambiguous(self):
        self.comments = [{"id": 44, "user": {"login": "reviewer", "type": "User"},
                          "created_at": "2026-05-01T12:00:00Z", "commit_id": FIRST,
                          "original_commit_id": FIRST}]
        case = v4_activity._case(self.api, "pallets/click", "BSD-3-Clause", 17)
        self.assertEqual(case["anchor_kind"], "inline_review_comment")
        self.assertEqual(case["head_sha"], FIRST)
        self.assertEqual(case["activity"]["inline_comments"], 1)

    def test_ambiguous_inline_revision_is_gap_not_later_approved_case(self):
        self.comments = [{"id": 44, "user": {"login": "reviewer", "type": "User"},
                          "created_at": "2026-05-01T12:00:00Z", "commit_id": FINAL,
                          "original_commit_id": FIRST}]
        case = v4_activity._case(self.api, "pallets/click", "BSD-3-Clause", 17)
        self.assertEqual(case["status"], "gap")
        self.assertEqual(case["reason"], "ambiguous_review_revision")

    def test_unreviewed_history_is_unknown_not_clean(self):
        self.reviews = []
        case = v4_activity._case(self.api, "pallets/click", "BSD-3-Clause", 17)
        self.assertEqual(case["head_sha"], FINAL)
        self.assertEqual(case["activity"]["has_submitted_human_review"], False)
        self.assertEqual(case["anchor_kind"], "no_recorded_human_review")
        self.assertNotIn("priority", case["activity"])

    def test_bot_and_author_events_do_not_anchor_or_supply_activity(self):
        self.reviews[1]["user"]["type"] = "Bot"
        self.reviews[2]["user"]["login"] = "author"
        self.comments = [{"id": 9, "user": {"login": "author", "type": "User"},
                          "created_at": "2026-05-01T10:30:00Z", "commit_id": FIRST,
                          "original_commit_id": FIRST}]
        case = v4_activity._case(self.api, "pallets/click", "BSD-3-Clause", 17)
        self.assertEqual(case["anchor_kind"], "no_recorded_human_review")
        self.assertEqual(case["head_sha"], FINAL)
        self.assertEqual(sum(case["activity"]["submitted_reviews"].values()), 0)
        self.assertEqual(case["activity"]["inline_comments"], 0)

    def test_malformed_page_and_history_chronology_are_gaps(self):
        def malformed(endpoint, **params):
            if endpoint.endswith("/pulls/17/reviews"):
                return {"message": "partial"}
            return self.api(endpoint, **params)

        self.assertEqual(v4_activity._case(malformed, "pallets/click", "BSD-3-Clause", 17)["reason"],
                         "review_history_unavailable")
        self.reviews[1]["submitted_at"] = "2027-01-01T00:00:00Z"
        self.assertEqual(v4_activity._case(self.api, "pallets/click", "BSD-3-Clause", 17)["reason"],
                         "invalid_review_chronology")

    def test_nonancestor_review_commit_is_gap(self):
        original = self.api

        def invalid(endpoint, **params):
            response = original(endpoint, **params)
            if endpoint.endswith(f"/compare/{FIRST}...{FINAL}"):
                response["merge_base_commit"]["sha"] = BASE
            return response

        self.assertEqual(v4_activity._case(invalid, "pallets/click", "BSD-3-Clause", 17)["reason"],
                         "unverified_review_ancestry")

    def test_duplicate_or_bounded_history_is_explicit_gap(self):
        self.reviews.append(copy.deepcopy(self.reviews[1]))
        self.assertEqual(v4_activity._case(self.api, "pallets/click", "BSD-3-Clause", 17)["reason"],
                         "review_history_unavailable")
        self.reviews = [{"id": index, "user": {"login": "reviewer", "type": "User"},
                         "submitted_at": "2026-05-02T11:00:00Z", "commit_id": FIRST,
                         "state": "COMMENTED"} for index in range(1, 1002)]
        self.assertEqual(v4_activity._case(self.api, "pallets/click", "BSD-3-Clause", 17)["reason"],
                         "review_history_unavailable")

    def test_search_truncation_or_missing_page_is_not_success(self):
        def partial(endpoint, **params):
            if endpoint == "search/issues":
                return {"total_count": 1100, "incomplete_results": False, "items": []}
            raise AssertionError(endpoint)

        with self.assertRaisesRegex(v4_activity.ActivityError, "incomplete"):
            v4_activity._numbers(partial, "pallets/click")

        def page_missing(endpoint, **params):
            if endpoint == "search/issues":
                return {"total_count": 101, "incomplete_results": False,
                        "items": ([{"number": index, "pull_request": {}}
                                   for index in range(1, 101)] if params["page"] == 1 else [])}
            raise AssertionError(endpoint)

        with self.assertRaisesRegex(v4_activity.ActivityError, "incomplete"):
            v4_activity._numbers(page_missing, "pallets/click")

    def test_selection_does_not_replace_gaps_with_favorable_cases(self):
        def select_api(endpoint, **params):
            if endpoint == "repos/pallets/click":
                return {"private": False, "full_name": "pallets/click",
                        "license": {"spdx_id": "BSD-3-Clause"}}
            if endpoint == "search/issues":
                return {"total_count": 2, "incomplete_results": False,
                        "items": [{"number": 17, "pull_request": {}},
                                  {"number": 18, "pull_request": {}}]}
            if endpoint.endswith("/pulls/18"):
                return {**self.details, "number": 18, "head": {"sha": "e" * 40}}
            if endpoint.endswith("/pulls/18/reviews"):
                return {"message": "rate limit"}
            if endpoint.endswith("/pulls/18/comments"):
                return []
            return self.api(endpoint, **params)

        with patch.object(v4_activity, "REPOSITORIES", {"pallets/click": "BSD-3-Clause"}), \
             patch.object(v4_activity, "PER_REPOSITORY", 2):
            sample = v4_activity.select_cases(select_api, min_pinned=1)
        self.assertEqual([case["pull_request"] for case in sample["cases"]], [17, 18])
        self.assertEqual(sample["pinned_count"], 1)
        self.assertEqual(sample["gaps"], {"review_history_unavailable": 1})
        with patch.object(v4_activity, "REPOSITORIES", {"pallets/click": "BSD-3-Clause"}), \
             patch.object(v4_activity, "PER_REPOSITORY", 2):
            with self.assertRaisesRegex(v4_activity.ActivityError, "only 1 pinned"):
                v4_activity.select_cases(select_api, min_pinned=2)


if __name__ == "__main__":
    unittest.main()
