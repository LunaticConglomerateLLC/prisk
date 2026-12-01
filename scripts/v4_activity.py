"""Select public PR revisions before recorded human review activity.

This trusted metadata-only collector never checks out or executes sampled code.
GitHub review activity is an observation, NOT a reviewer-priority ground truth.
Missing history and unprovable revision ancestry remain explicit gaps.
"""

import hashlib
import json
import re
import subprocess
import sys
from collections import Counter


REPOSITORIES = {
    "pallets/click": "BSD-3-Clause",
    "django/django": "BSD-3-Clause",
    "tokio-rs/axum": "MIT",
    "tokio-rs/tokio": "MIT",
    "eslint/eslint": "MIT",
}
WINDOW = "2026-01-01..2026-11-30"
FIRST_MERGE = "2026-01-01T00:00:00Z"
AFTER_LAST_MERGE = "2026-12-01T00:00:00Z"
SEED = "prisk-v4-public-review-activity-2026-v1"
PER_REPOSITORY = 100
TARGET_PINNED = 400
SHA = re.compile(r"[0-9a-f]{40}\Z")
DATE = re.compile(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ\Z")
STATES = ("APPROVED", "COMMENTED", "CHANGES_REQUESTED")
MAX_API_BYTES = 4 * 1024 * 1024
MAX_PAGE = 10


class ActivityError(ValueError):
    """The public study could not confirm the requested metadata coverage."""


def _api(endpoint, **params):
    command = ["gh", "api", "--hostname", "github.com", "-X", "GET", endpoint]
    for key, value in params.items():
        command.extend(("-f", f"{key}={value}"))
    try:
        result = subprocess.run(command, capture_output=True, timeout=45, check=False)
    except (OSError, subprocess.TimeoutExpired) as error:
        raise ActivityError("GitHub metadata unavailable") from error
    # Never include external response bodies, hostnames or credentials in errors.
    if result.returncode or len(result.stdout) > MAX_API_BYTES:
        raise ActivityError("GitHub metadata unavailable or too large")
    try:
        return json.loads(result.stdout)
    except (UnicodeError, ValueError, RecursionError) as error:
        raise ActivityError("GitHub metadata is not valid JSON") from error


def _rank(repository, number):
    return hashlib.sha256(f"{SEED}/{repository}/{number}".encode("ascii")).hexdigest()


def _numbers(api, repository):
    query = f"repo:{repository} is:pr is:merged merged:{WINDOW}"
    numbers = []
    count = None
    for page in range(1, MAX_PAGE + 1):
        response = api("search/issues", q=query, per_page=100, page=page)
        if not isinstance(response, dict):
            raise ActivityError(f"incomplete public PR search for {repository}")
        total, items = response.get("total_count"), response.get("items")
        if (response.get("incomplete_results") is not False or type(total) is not int
                or not 0 <= total <= 1000 or not isinstance(items, list)
                or len(items) != min(100, total - len(numbers)) or count not in (None, total)):
            raise ActivityError(f"incomplete public PR search for {repository}")
        count = total
        for item in items:
            if (not isinstance(item, dict) or type(item.get("number")) is not int
                    or item["number"] <= 0 or "pull_request" not in item):
                raise ActivityError(f"invalid public PR search for {repository}")
            numbers.append(item["number"])
        if len(numbers) == total:
            break
    if len(numbers) != count or len(set(numbers)) != count or count < PER_REPOSITORY:
        raise ActivityError(f"not enough unique complete public PR results for {repository}")
    return sorted(numbers, key=lambda number: _rank(repository, number))[:PER_REPOSITORY], count


def _pages(api, endpoint):
    rows = []
    seen = set()
    for page in range(1, MAX_PAGE + 1):
        batch = api(endpoint, per_page=100, page=page)
        if not isinstance(batch, list) or len(batch) > 100:
            raise ActivityError("history page has an invalid shape")
        for row in batch:
            if (not isinstance(row, dict) or type(row.get("id")) is not int
                    or row["id"] in seen):
                raise ActivityError("history contains duplicate or invalid entries")
            seen.add(row["id"])
        rows.extend(batch)
        if len(batch) < 100:
            return rows
    raise ActivityError("history exceeds the pagination bound")


def _date(value, start, end):
    return isinstance(value, str) and DATE.fullmatch(value) and start <= value <= end


def _human(row, author):
    user = row.get("user")
    if not isinstance(user, dict) or not isinstance(user.get("login"), str):
        raise ActivityError("review attribution unavailable")
    return user.get("type") == "User" and user["login"].casefold() != author.casefold()


def _gap(info, reason):
    return {**info, "status": "gap", "reason": reason}


def _case(api, repository, license_id, number):
    info = {"id": repository.replace("/", "-") + f"-{number}",
            "repository": repository, "license": license_id, "pull_request": number,
            "url": f"https://github.com/{repository}/pull/{number}"}
    try:
        details = api(f"repos/{repository}/pulls/{number}")
    except ActivityError:
        return _gap(info, "pr_metadata_unavailable")
    if not isinstance(details, dict):
        return _gap(info, "pr_metadata_unavailable")
    base, head, user = details.get("base"), details.get("head"), details.get("user")
    created, merged = details.get("created_at"), details.get("merged_at")
    if (details.get("number") != number or not isinstance(base, dict)
            or not isinstance(base.get("repo"), dict) or base["repo"].get("full_name") != repository
            or not isinstance(head, dict) or not isinstance(user, dict)
            or not isinstance(user.get("login"), str) or not user["login"]
            or not _date(merged, FIRST_MERGE, AFTER_LAST_MERGE)
            or not isinstance(created, str) or not DATE.fullmatch(created) or created > merged
            or not isinstance(base.get("sha"), str) or not SHA.fullmatch(base["sha"])
            or not isinstance(head.get("sha"), str) or not SHA.fullmatch(head["sha"])):
        return _gap(info, "pr_metadata_unavailable")
    info["merged_at"] = merged
    try:
        reviews = _pages(api, f"repos/{repository}/pulls/{number}/reviews")
        comments = _pages(api, f"repos/{repository}/pulls/{number}/comments")
    except ActivityError:
        return _gap(info, "review_history_unavailable")
    events = []
    try:
        for review in reviews:
            if not _human(review, user["login"]):
                continue
            if review.get("state") == "PENDING" and review.get("submitted_at") is None:
                continue
            if (review.get("state") not in STATES
                    or not _date(review.get("submitted_at"), created, merged)
                    or not isinstance(review.get("commit_id"), str)
                    or not SHA.fullmatch(review["commit_id"])):
                raise ActivityError("invalid human review chronology or revision")
            events.append((review["submitted_at"], "submitted_review", review["id"],
                           review["commit_id"], review["state"]))
        for comment in comments:
            if not _human(comment, user["login"]):
                continue
            if not _date(comment.get("created_at"), created, merged):
                raise ActivityError("invalid human comment chronology")
            original, current = comment.get("original_commit_id"), comment.get("commit_id")
            if (not isinstance(original, str) or not SHA.fullmatch(original)
                    or not isinstance(current, str) or not SHA.fullmatch(current)):
                raise ActivityError("invalid human comment revision")
            events.append((comment["created_at"], "inline_review_comment", comment["id"],
                           original, None if original == current else "ambiguous"))
    except ActivityError as error:
        reason = ("invalid_review_chronology" if "chronology" in str(error)
                  else "ambiguous_review_revision")
        return _gap(info, reason)
    events.sort(key=lambda event: (event[0], event[1], event[2]))
    if events and (events[0][4] == "ambiguous" or any(event[0] == events[0][0]
                                                       and event[3] != events[0][3] for event in events)):
        return _gap(info, "ambiguous_review_revision")
    selected = events[0][3] if events else head["sha"]
    if selected == base["sha"]:
        return _gap(info, "unverified_review_ancestry")
    try:
        ancestry = api(f"repos/{repository}/compare/{selected}...{head['sha']}", per_page=1)
        comparison = api(f"repos/{repository}/compare/{base['sha']}...{selected}", per_page=1)
    except ActivityError:
        return _gap(info, "comparison_unavailable")
    if (not isinstance(ancestry, dict) or ancestry.get("status") not in ("ahead", "identical")
            or not isinstance(ancestry.get("merge_base_commit"), dict)
            or ancestry["merge_base_commit"].get("sha") != selected):
        return _gap(info, "unverified_review_ancestry")
    merge_base = comparison.get("merge_base_commit") if isinstance(comparison, dict) else None
    if (not isinstance(comparison, dict) or comparison.get("status") not in ("ahead", "diverged")
            or type(comparison.get("total_commits")) is not int
            or comparison["total_commits"] < 1 or not isinstance(merge_base, dict)
            or not isinstance(merge_base.get("sha"), str) or not SHA.fullmatch(merge_base["sha"])
            or merge_base["sha"] == selected):
        return _gap(info, "unverified_comparison_base")
    state_counts = Counter(event[4] for event in events if event[1] == "submitted_review"
                           and event[3] == selected)
    return {**info, "status": "pinned", "base_sha": merge_base["sha"], "head_sha": selected,
            "anchor_at": events[0][0] if events else None,
            "anchor_kind": events[0][1] if events else "no_recorded_human_review",
            "activity": {
                "has_submitted_human_review": sum(state_counts.values()) > 0,
                "submitted_reviews": {state: state_counts[state] for state in STATES},
                "inline_comments": sum(event[1] == "inline_review_comment" and event[3] == selected
                                       for event in events),
            }}


def select_cases(api=None, min_pinned=TARGET_PINNED):
    """Pre-registered fixed-size sample; retain gaps rather than replacing them."""
    fetch = _api if api is None else api
    cases = []
    counts = {}
    for repository, license_id in REPOSITORIES.items():
        metadata = fetch(f"repos/{repository}")
        if (not isinstance(metadata, dict) or metadata.get("full_name") != repository
                or metadata.get("private") is not False
                or not isinstance(metadata.get("license"), dict)
                or metadata["license"].get("spdx_id") != license_id):
            raise ActivityError(f"repository license or public visibility changed for {repository}")
        numbers, counts[repository] = _numbers(fetch, repository)
        for number in numbers:
            cases.append(_case(fetch, repository, license_id, number))
    seen = set()
    for case in cases:
        if case["status"] == "pinned":
            comparison = (case["repository"], case["base_sha"], case["head_sha"])
            if comparison in seen:
                original = {key: case[key] for key in (
                    "id", "repository", "license", "pull_request", "url", "merged_at"
                )}
                case.clear()
                case.update(_gap(original, "duplicate_comparison"))
            else:
                seen.add(comparison)
    cases.sort(key=lambda case: case["id"])
    pinned = sum(case["status"] == "pinned" for case in cases)
    gaps = dict(sorted(Counter(case["reason"] for case in cases
                               if case["status"] == "gap").items()))
    if pinned < min_pinned:
        raise ActivityError(f"only {pinned} pinned revisions, fewer than the required {min_pinned}; gaps: {gaps}")
    return {"format_version": 2, "merged_window": WINDOW, "selection_seed": SEED,
            "per_repository": PER_REPOSITORY, "eligible_counts": counts,
            "selected_count": len(cases), "pinned_count": pinned, "gaps": gaps, "cases": cases}


def main():
    try:
        sample = select_cases()
    except ActivityError as error:
        print("error: " + str(error), file=sys.stderr)
        return 2
    print(json.dumps(sample, sort_keys=True, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
