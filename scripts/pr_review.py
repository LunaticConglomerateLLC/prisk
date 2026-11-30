"""Assess a PR from a trusted checkout without materializing its worktree.

This program is run only from the default-branch checkout prepared by the
PRisk review workflow. It treats the event, PR metadata, and candidate Git
objects as data, and builds only the trusted version of the CLI.
"""

import html
import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass, replace
from pathlib import Path
from urllib.parse import quote


REPOSITORY = re.compile(r"[A-Za-z0-9._-]+/[A-Za-z0-9._-]+\Z")
SHA = re.compile(r"[0-9a-f]{40}\Z")
PR_NUMBER = re.compile(r"[1-9][0-9]{0,8}\Z")
MAX_EVENT_BYTES = 1024 * 1024
MAX_SUMMARY_CHARS = 32_000


class ReviewError(Exception):
    """An assessment could not be completed; never present it as clean."""


@dataclass(frozen=True)
class PullRequest:
    number: int
    repository: str
    base_branch: str
    base_sha: str
    head_sha: str


def sha(value):
    if not isinstance(value, str) or not SHA.fullmatch(value):
        raise ReviewError("invalid or missing Git commit SHA")
    return value


def select_pr(event_name, event, repository):
    """Return the PR number and CI association, if this is an automatic run."""
    if not isinstance(repository, str) or not REPOSITORY.fullmatch(repository):
        raise ReviewError("invalid repository identity from GitHub")
    if not isinstance(event, dict):
        raise ReviewError("GitHub event payload is not an object")
    if event_name == "workflow_dispatch":
        inputs = event.get("inputs")
        value = inputs.get("pr_number") if isinstance(inputs, dict) else None
        value = str(value) if isinstance(value, int) and not isinstance(value, bool) else value
        if not isinstance(value, str) or not PR_NUMBER.fullmatch(value):
            raise ReviewError("enter one positive pull request number for manual review")
        return int(value), None
    if event_name != "workflow_run":
        raise ReviewError("unsupported event; use CI completion or manual dispatch")
    run = event.get("workflow_run")
    if not isinstance(run, dict) or (
        run.get("event") != "pull_request"
        or run.get("name") != "CI"
        or run.get("status") != "completed"
    ):
        raise ReviewError("this is not a completed pull request CI run")
    associated = run.get("pull_requests")
    if not isinstance(associated, list) or len(associated) != 1:
        raise ReviewError("CI run has no unique PR association; use manual dispatch")
    item = associated[0]
    number = item.get("number") if isinstance(item, dict) else None
    if not isinstance(number, int) or isinstance(number, bool) or not PR_NUMBER.fullmatch(str(number)):
        raise ReviewError("CI run has an invalid PR number; use manual dispatch")
    return number, item


def validate_pull_request(data, number, repository, associated):
    """Bind untrusted event metadata to the authenticated current PR state."""
    if not isinstance(data, dict) or data.get("number") != number or data.get("state") != "open":
        raise ReviewError("PR is missing, closed, or has an unexpected number")
    base = data.get("base")
    head = data.get("head")
    if not isinstance(base, dict) or not isinstance(head, dict):
        raise ReviewError("PR base or head metadata is missing")
    base_repo = base.get("repo")
    if not isinstance(base_repo, dict) or str(base_repo.get("full_name", "")).casefold() != repository.casefold():
        raise ReviewError("PR base repository does not match this workflow")
    branch = base.get("ref")
    if not isinstance(branch, str) or not branch or len(branch) > 255 or any(
        ord(char) < 32 or ord(char) == 127 for char in branch
    ):
        raise ReviewError("PR base branch is invalid")
    base_sha, head_sha = sha(base.get("sha")), sha(head.get("sha"))
    if associated is not None:
        if not isinstance(associated, dict):
            raise ReviewError("CI PR association is malformed; use manual dispatch")
        if not isinstance(associated.get("base"), dict) or not isinstance(associated.get("head"), dict):
            raise ReviewError("CI PR association lacks revisions; use manual dispatch")
        # GitHub can leave a PR's base.sha at its original value after the
        # protected branch advances. Bind automatic reviews to the CI run's
        # base instead; the protected-branch API must still attest that SHA.
        base_sha = sha(associated["base"].get("sha"))
        if sha(associated["head"].get("sha")) != head_sha:
            raise ReviewError("CI PR head changed; use a new CI run or manual dispatch")
    return PullRequest(number, repository, branch, base_sha, head_sha)


def run(command, label, *, authenticated=False, cwd=None):
    """Run only trusted runner tools, never a program from the candidate."""
    env = os.environ.copy()
    if not authenticated:
        env.pop("GH_TOKEN", None)
        env.pop("GITHUB_TOKEN", None)
    try:
        completed = subprocess.run(
            command,
            cwd=cwd,
            env=env,
            capture_output=True,
            text=True,
            timeout=900 if label == "build trusted PRisk" else 120,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        raise ReviewError("unable to " + label) from error
    if completed.returncode != 0:
        # stderr from GitHub/Git or a report is not trusted log content.
        raise ReviewError("unable to " + label)
    return completed.stdout


def acquire_repositories(pr, repository, trusted_sha, trusted_dir, candidate_dir):
    """Fetch verified Git objects, never check out the PR's working tree."""
    actual = run(["git", "-C", str(trusted_dir), "rev-parse", "HEAD"], "verify trusted checkout")
    if actual.strip() != sha(trusted_sha):
        raise ReviewError("trusted checkout does not match the workflow SHA")
    run(
        ["gh", "repo", "clone", repository, str(candidate_dir), "--", "--no-checkout"],
        "clone candidate Git objects",
        authenticated=True,
    )
    base_ref = "refs/heads/" + pr.base_branch
    run(["git", "-C", str(candidate_dir), "check-ref-format", base_ref], "validate base branch")
    run(
        [
            # gh repo clone authenticates its own Git process, but a fresh
            # clone has no persistent credential helper for this later fetch.
            # Use only the runner's gh for this command; never put the token
            # in an argv value, remote URL, or repository configuration.
            "git", "-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential",
            "-C", str(candidate_dir), "fetch", "--no-tags", "origin",
            "+" + base_ref + ":refs/remotes/origin/prisk-base",
            "+refs/pull/" + str(pr.number) + "/head:refs/remotes/origin/prisk-head",
        ],
        "fetch PR revisions", authenticated=True,
    )
    base = run(
        ["git", "-C", str(candidate_dir), "rev-parse", "--verify", "refs/remotes/origin/prisk-base^{commit}"],
        "verify fetched base",
    ).strip()
    head = run(
        ["git", "-C", str(candidate_dir), "rev-parse", "--verify", "refs/remotes/origin/prisk-head^{commit}"],
        "verify fetched head",
    ).strip()
    if base != pr.base_sha:
        raise ReviewError("PR base SHA mismatch after fetch; retry or run manually")
    if head != pr.head_sha:
        raise ReviewError("PR head SHA mismatch after fetch; retry or run manually")
    return candidate_dir


def render_summary(pr, text):
    """Escape untrusted paths and prose before writing the Actions summary."""
    clipped = text[:MAX_SUMMARY_CHARS]
    if len(text) > MAX_SUMMARY_CHARS:
        clipped += "\n[Output truncated; run the CLI for the full assessment.]"
    escaped = html.escape(clipped).replace("`", "&#96;")
    return (
        "## PRisk review of [PR #" + str(pr.number) + "](https://github.com/"
        + pr.repository + "/pull/" + str(pr.number) + ")\n\n"
        + "Base `" + pr.base_sha + "` → head `" + pr.head_sha + "` (merge-base).\n\n"
        + "This is an assessment, not a merge-readiness decision. "
        + "External reports are not collected in this workflow; their status remains unknown.\n\n"
        + "<pre>" + escaped + "</pre>\n\n"
        + "For complete evidence and coverage gaps, run `prisk assess --format json` locally "
        + "against these revisions. This workflow does not upload an artifact.\n"
    )


def review():
    repository = os.environ.get("GITHUB_REPOSITORY", "")
    trusted_sha = sha(os.environ.get("GITHUB_SHA"))
    if os.environ.get("GITHUB_REF") != "refs/heads/main":
        raise ReviewError("review must run from the protected default branch")
    event_path = Path(os.environ["GITHUB_EVENT_PATH"])
    if event_path.stat().st_size > MAX_EVENT_BYTES:
        raise ReviewError("GitHub event payload exceeds review limit")
    event = json.loads(event_path.read_text(encoding="utf-8"))
    number, associated = select_pr(os.environ.get("GITHUB_EVENT_NAME"), event, repository)
    payload = json.loads(
        run(
            ["gh", "api", "--hostname", "github.com", "repos/" + repository + "/pulls/" + str(number)],
            "retrieve PR metadata",
            authenticated=True,
        )
    )
    pr = validate_pull_request(payload, number, repository, associated)
    # A failed protected-branch check is not a successful review. The CLI also
    # verifies this independently before applying protected-base policy.
    branch = json.loads(
        run(
            [
                "gh", "api", "--hostname", "github.com",
                "repos/" + repository + "/branches/" + quote(pr.base_branch, safe=""),
            ],
            "verify protected PR base",
            authenticated=True,
        )
    )
    if (
        not isinstance(branch, dict)
        or not isinstance(branch.get("commit"), dict)
        or branch.get("protected") is not True
    ):
        raise ReviewError("PR base is not a protected branch")
    current_base_sha = sha(branch["commit"].get("sha"))
    if associated is not None and current_base_sha != pr.base_sha:
        raise ReviewError("CI base is no longer the current protected branch; use manual dispatch")
    # Manual reviews have no CI revision to bind. Use only the freshly
    # authenticated protected branch tip, never the PR API's stale base.sha.
    # Acquisition and the CLI independently verify this exact commit again.
    pr = replace(pr, base_sha=current_base_sha)
    root = Path(os.environ["RUNNER_TEMP"])
    trusted_dir = root / "prisk-trusted"
    candidate_dir = root / "prisk-candidate"
    acquire_repositories(pr, repository, trusted_sha, trusted_dir, candidate_dir)
    run(["rustup", "show"], "install trusted Rust toolchain", cwd=trusted_dir)
    run(["cargo", "build", "--locked", "--release", "-p", "prisk"], "build trusted PRisk", cwd=trusted_dir)
    binary = trusted_dir / "target" / "release" / "prisk"
    result = run(
        [
            str(binary), "assess", "--repo", str(candidate_dir), "--base", pr.base_sha,
            "--head", pr.head_sha, "--mode", "merge-base", "--max-priorities", "3",
            "--github-repo", repository, "--github-base-branch", pr.base_branch,
        ],
        "assess PR Git objects", authenticated=True,
    )
    if os.environ.get("PRISK_PR_COMMENT_ENABLED") == "true" or os.environ.get("PRISK_PR_LABELS_ENABLED") == "true":
        # A separate write-scoped job receives only this bounded projection,
        # never a candidate-controlled filename, script or full snapshot.
        from scripts import pr_presentation

        snapshot = run(
            [
                str(binary), "assess", "--repo", str(candidate_dir), "--base", pr.base_sha,
                "--head", pr.head_sha, "--mode", "merge-base", "--max-priorities", "3",
                "--github-repo", repository, "--github-base-branch", pr.base_branch,
                "--format", "json",
            ],
            "assess PR Git objects as JSON", authenticated=True,
        )
        try:
            payload = pr_presentation.project(pr, snapshot, result)
        except pr_presentation.PresentationError as error:
            raise ReviewError(str(error)) from error
        with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
            output.write("payload=" + payload + "\n")
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a", encoding="utf-8") as summary:
        summary.write(render_summary(pr, result))


def main():
    try:
        review()
        return 0
    except (ReviewError, KeyError, OSError, ValueError, json.JSONDecodeError) as error:
        message = str(error) if isinstance(error, ReviewError) else "invalid GitHub event or review environment"
        failure = "## PRisk review unavailable\n\n" + html.escape(message) + ". No assessment was produced.\n"
        path = os.environ.get("GITHUB_STEP_SUMMARY")
        if path:
            try:
                with Path(path).open("a", encoding="utf-8") as summary:
                    summary.write(failure)
            except OSError:
                pass
        print("::error::PRisk review unavailable: " + message, file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
