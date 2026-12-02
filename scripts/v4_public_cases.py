"""Select public pull-request metadata for an independent V4 reviewer study.

This opt-in maintainer tool queries GitHub metadata through a trusted `gh`
installation. It never clones repositories or executes code from a PR. The
selection does not depend on PRisk outputs, authors, labels, or review results.
"""

import hashlib
import json
import re
import subprocess
import sys


REPOSITORIES = {
    "tokio-rs/tracing": "MIT",
    "pallets/click": "BSD-3-Clause",
    "ljharb/qs": "BSD-3-Clause",
}
WINDOW = "2026-01-01..2026-11-30"
FIRST_MERGE = "2026-01-01T00:00:00Z"
AFTER_LAST_MERGE = "2026-12-01T00:00:00Z"
SEED = "prisk-v4-public-prs-2026-12-01-v1"
PER_REPOSITORY = 10
DEVELOPMENT_PER_REPOSITORY = 7
SHA = re.compile(r"[0-9a-f]{40}\Z")
MAX_API_BYTES = 4 * 1024 * 1024


class SampleError(ValueError):
    """The public sample cannot be reproduced without missing or changed data."""


def _api(endpoint, **params):
    command = ["gh", "api", "-X", "GET", endpoint]
    for key, value in params.items():
        command.extend(("-f", f"{key}={value}"))
    try:
        result = subprocess.run(command, capture_output=True, timeout=45, check=False)
    except (OSError, subprocess.TimeoutExpired) as error:
        raise SampleError("GitHub metadata is unavailable") from error
    # Never echo GitHub error bodies or tokens into the study artifact.
    if result.returncode or len(result.stdout) > MAX_API_BYTES:
        raise SampleError("GitHub metadata is unavailable or exceeds the size bound")
    try:
        response = json.loads(result.stdout)
    except (UnicodeError, ValueError, RecursionError) as error:
        raise SampleError("GitHub metadata is not valid JSON") from error
    if not isinstance(response, dict):
        raise SampleError("GitHub metadata has an invalid shape")
    return response


def _rank(purpose, repository, number):
    return hashlib.sha256(f"{SEED}/{purpose}/{repository}/{number}".encode("ascii")).hexdigest()


def _eligible_numbers(api, repository):
    query = f"repo:{repository} is:pr is:merged merged:{WINDOW}"
    numbers = []
    count = None
    for page in range(1, 11):
        response = api("search/issues", q=query, per_page=100, page=page)
        total = response.get("total_count")
        items = response.get("items")
        if (response.get("incomplete_results") is not False or type(total) is not int
                or not 0 <= total <= 1000 or not isinstance(items, list)
                or len(items) != min(100, total - len(numbers))):
            raise SampleError(f"incomplete public PR search for {repository}")
        if count is not None and count != total:
            raise SampleError(f"public PR search changed during collection for {repository}")
        count = total
        for item in items:
            if (not isinstance(item, dict) or type(item.get("number")) is not int
                    or item["number"] <= 0 or "pull_request" not in item):
                raise SampleError(f"invalid public PR search result for {repository}")
            numbers.append(item["number"])
        if len(numbers) == total:
            break
    if len(numbers) != count or len(set(numbers)) != count or count < PER_REPOSITORY:
        raise SampleError(f"not enough unique public PRs for {repository}")
    return numbers


def _case(api, repository, license_id, number, split):
    details = api(f"repos/{repository}/pulls/{number}")
    base = details.get("base")
    head = details.get("head")
    if not isinstance(base, dict) or not isinstance(head, dict):
        raise SampleError(f"missing immutable PR revisions for {repository}#{number}")
    base_repo = base.get("repo")
    merged = details.get("merged_at")
    base_sha = base.get("sha")
    head_sha = head.get("sha")
    if (details.get("number") != number or not isinstance(base_repo, dict)
            or base_repo.get("full_name") != repository
            or not isinstance(merged, str) or not FIRST_MERGE <= merged < AFTER_LAST_MERGE
            or not isinstance(base_sha, str) or not SHA.fullmatch(base_sha)
            or not isinstance(head_sha, str) or not SHA.fullmatch(head_sha)
            or base_sha == head_sha):
        raise SampleError(f"public PR metadata changed or is incomplete for {repository}#{number}")
    statistics = {}
    for field in ("changed_files", "additions", "deletions"):
        value = details.get(field)
        if type(value) is not int or value < 0:
            raise SampleError(f"public PR diff statistics unavailable for {repository}#{number}")
        statistics[field] = value
    return {
        "id": repository.replace("/", "-") + f"-{number}",
        "repository": repository,
        "license": license_id,
        "pull_request": number,
        "url": f"https://github.com/{repository}/pull/{number}",
        "base_sha": base_sha,
        "head_sha": head_sha,
        "merged_at": merged,
        "split": split,
        **statistics,
    }


def select_cases(api=None):
    """Select ten distinct Git comparisons per repo before running PRisk."""
    fetch = _api if api is None else api
    cases = []
    eligible_counts = {}
    excluded_duplicates = {}
    for repository, license_id in REPOSITORIES.items():
        metadata = fetch(f"repos/{repository}")
        license_metadata = metadata.get("license")
        if (metadata.get("private") is not False or metadata.get("full_name") != repository
                or not isinstance(license_metadata, dict)
                or license_metadata.get("spdx_id") != license_id):
            raise SampleError(f"repository license or public visibility changed for {repository}")
        numbers = _eligible_numbers(fetch, repository)
        eligible_counts[repository] = len(numbers)
        selected = []
        seen_comparisons = set()
        excluded_duplicates[repository] = []
        for number in sorted(numbers, key=lambda value: _rank("selection", repository, value)):
            candidate = _case(fetch, repository, license_id, number, "development")
            comparison = (candidate["base_sha"], candidate["head_sha"])
            if comparison in seen_comparisons:
                # Exclude exact same Git comparison before looking at any
                # PRisk output, then take the next number in the fixed order.
                excluded_duplicates[repository].append(number)
                continue
            selected.append(candidate)
            seen_comparisons.add(comparison)
            if len(selected) == PER_REPOSITORY:
                break
        if len(selected) != PER_REPOSITORY:
            raise SampleError(f"not enough distinct Git comparisons for {repository}")
        development = set(sorted(
            (case["pull_request"] for case in selected),
            key=lambda number: _rank("split", repository, number),
        )[:DEVELOPMENT_PER_REPOSITORY])
        for case in selected:
            case["split"] = "development" if case["pull_request"] in development else "holdout"
            cases.append(case)
    cases.sort(key=lambda case: case["id"])
    return {
        "format_version": 1,
        "merged_window": WINDOW,
        "selection_seed": SEED,
        "eligible_counts": eligible_counts,
        "excluded_duplicate_comparisons": excluded_duplicates,
        "cases": cases,
    }


def main():
    try:
        sample = select_cases()
    except SampleError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    print(json.dumps(sample, sort_keys=True, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
