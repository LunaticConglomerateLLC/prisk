"""Bounded PR presentation from a trusted assessment, never candidate code.

Only the read-only review job creates the payload. This module also runs in a
separate, narrowly authorized job; it rechecks the PR before every write.
"""

import base64
import html
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from urllib.parse import quote

from scripts import pr_review


MARKER = "<!-- prisk-assessment:v1 -->"
BOT = "github-actions[bot]"
MAX_PAYLOAD = 24_000
MAX_BODY = 16_000
MAX_API = 8_000_000
MAX_PAGES = 5
RISK = {"none", "low", "medium", "high"}
RISK_LABEL = {"medium": "prisk:risk-medium", "high": "prisk:risk-high"}
GAP_LABEL = "prisk:analysis-gap"
OWNED_LABELS = set(RISK_LABEL.values()) | {GAP_LABEL}
PRIORITY = re.compile(r"^\s*[1-3]\. .{1,500}$")


class PresentationError(Exception):
    """Publication cannot be shown as a current, trustworthy assessment."""


def text_field(value, limit=500):
    if not isinstance(value, str) or not value or len(value) > limit:
        raise PresentationError("invalid or oversized assessment field")
    return value


def project(pr, raw_json, text):
    """Project a verified snapshot onto a small, revision-bound job output."""
    if len(raw_json) > 4_000_000 or len(text) > pr_review.MAX_SUMMARY_CHARS:
        raise PresentationError("assessment exceeds publication limit")
    try:
        snapshot = json.loads(raw_json)
        comparison = snapshot["comparison"]
        assessment = snapshot["assessment"]
        coverage = snapshot["coverage"]
        report_gaps = snapshot["report_gaps"]
        reports = snapshot["reports"]
        if snapshot["schema_version"] != "0.4.0" or comparison["mode"] != "merge_base":
            raise PresentationError("unsupported assessment snapshot")
        if (pr_review.sha(comparison["base"]["resolved_sha"]) != pr.base_sha or
                pr_review.sha(comparison["head"]["resolved_sha"]) != pr.head_sha):
            raise PresentationError("assessment revision differs from PR")
        if not isinstance(coverage["gaps"], list) or not isinstance(report_gaps, list) or not isinstance(reports, list):
            raise PresentationError("missing coverage information")
        if not isinstance(coverage["analyzed_files"], int) or coverage["analyzed_files"] < 0:
            raise PresentationError("invalid analyzed file count")
        if not reports and not any(isinstance(g, dict) and g.get("reason") == "not_provided" for g in report_gaps):
            raise PresentationError("missing external-report status")
        risk = assessment["risk_severity"]
        if risk not in RISK:
            raise PresentationError("unknown risk severity")
        dimensions = {name: text_field(assessment[name]["summary"]) for name in (
            "risk", "review_load", "coherence", "review_readiness"
        )}
        top = []
        if "Top priorities:\n" in text:
            for line in text.split("Top priorities:\n", 1)[1].splitlines():
                if PRIORITY.fullmatch(line):
                    top.append(line.strip())
                elif line.strip().startswith("...and "):
                    break
                elif not line.strip():
                    break
                else:
                    raise PresentationError("unrecognized priority presentation")
        payload = {
            "number": pr.number, "repository": pr.repository,
            "base": pr.base_sha, "head": pr.head_sha,
            "dimensions": dimensions, "risk": risk,
            "analyzed_files": coverage["analyzed_files"],
            "coverage_gaps": len(coverage["gaps"]), "report_gaps": len(report_gaps),
            "reports": len(reports), "priorities": top[:3],
        }
    except (KeyError, TypeError, ValueError, pr_review.ReviewError) as error:
        raise PresentationError("invalid assessment snapshot") from error
    encoded = base64.b64encode(json.dumps(payload, ensure_ascii=True, separators=(",", ":")).encode()).decode("ascii")
    if len(encoded) > MAX_PAYLOAD:
        raise PresentationError("presentation payload exceeds job output limit")
    return encoded


def decode(encoded):
    if not isinstance(encoded, str) or len(encoded) > MAX_PAYLOAD or not encoded:
        raise PresentationError("missing or oversized assessment payload")
    try:
        payload = json.loads(base64.b64decode(encoded, validate=True))
        if not isinstance(payload, dict) or not isinstance(payload.get("dimensions"), dict):
            raise PresentationError("invalid presentation payload")
        pr_review.sha(payload["base"])
        pr_review.sha(payload["head"])
        if not pr_review.REPOSITORY.fullmatch(payload["repository"]):
            raise PresentationError("invalid presentation repository")
        if not isinstance(payload["number"], int) or isinstance(payload["number"], bool) or payload["number"] <= 0:
            raise PresentationError("invalid presentation PR number")
        if payload["risk"] not in RISK:
            raise PresentationError("invalid presentation risk")
        for value in (payload["coverage_gaps"], payload["report_gaps"], payload["reports"], payload["analyzed_files"]):
            if not isinstance(value, int) or isinstance(value, bool) or value < 0:
                raise PresentationError("invalid presentation coverage")
        for name in ("risk", "review_load", "coherence", "review_readiness"):
            text_field(payload["dimensions"][name])
        if not isinstance(payload["priorities"], list) or len(payload["priorities"]) > 3:
            raise PresentationError("invalid presentation priorities")
        for line in payload["priorities"]:
            if not isinstance(line, str) or not PRIORITY.fullmatch(line):
                raise PresentationError("invalid presentation priority")
        return payload
    except (ValueError, KeyError, TypeError, UnicodeError, pr_review.ReviewError) as error:
        raise PresentationError("invalid presentation payload") from error


def safe(value):
    """Do not let paths or reports create HTML, Markdown or @ notifications."""
    visible = "".join(char if char.isprintable() else " " for char in value)
    return html.escape(visible, quote=True).replace("@", "@\u200b")


def run_link(repository, run_id):
    if not isinstance(run_id, str) or not re.fullmatch(r"[1-9][0-9]{0,17}", run_id):
        raise PresentationError("invalid GitHub run ID")
    return "https://github.com/" + repository + "/actions/runs/" + run_id


def comment(payload, run_id):
    link = run_link(payload["repository"], run_id)
    body = [MARKER, "## PRisk assessment", "", "**Snapshot, not a merge-readiness decision.** "
            "Check the compared SHAs and [Actions run](" + link + ") for later changes or failures.", "",
            "Base `" + payload["base"] + "` → head `" + payload["head"] + "` (merge-base).", "",
            "| Dimension | Assessment |", "| --- | --- |"]
    for name, title in (("risk", "Risk"), ("review_load", "Review load"),
                        ("coherence", "Coherence"), ("review_readiness", "Review readiness")):
        value = payload["dimensions"][name].replace("\r", " ").replace("\n", " ")
        body.append("| " + title + " | <code>" + safe(value).replace("|", "&#124;") + "</code> |")
    body.extend(("", "**Coverage:** " + str(payload["analyzed_files"]) + " fully analyzed changed files; " +
                 str(payload["coverage_gaps"]) + " native gaps; " + str(payload["report_gaps"]) + " report gaps.",
                 "**External evidence:** " + ("No reports supplied; test, scan and coverage status unknown."
                 if payload["reports"] == 0 else str(payload["reports"]) +
                 " untrusted reports supplied; their completeness and revision are unverified.")))
    if payload["priorities"]:
        body.extend(("", "**Top priorities (at most three):**", "<pre>" +
                     "\n".join(safe(line) for line in payload["priorities"]) + "</pre>"))
    else:
        body.extend(("", "No ranked priorities displayed; this does not establish safety or coverage."))
    body.extend(("", "[Run the CLI for the full versioned JSON snapshot and individual gaps](https://wearelunatic.com/prisk/getting-started/usage/)."))
    output = "\n".join(body) + "\n"
    if len(output) > MAX_BODY:
        raise PresentationError("assessment comment exceeds publication limit")
    return output


def _api_route(path):
    """Use only fixed route categories in diagnostics, never PR metadata."""
    parts = path.split("?", 1)[0].split("/")
    if len(parts) < 5 or parts[0] != "repos":
        return "other"
    if parts[3] == "pulls" and len(parts) == 5:
        return "pull"
    if parts[3] == "branches" and len(parts) == 5:
        return "base-branch"
    if parts[3] == "issues":
        if len(parts) == 6 and parts[4] == "comments":
            return "comment"
        if len(parts) == 6 and parts[4].isdigit():
            return {"comments": "comments", "labels": "labels"}.get(parts[5], "other")
        if len(parts) == 7 and parts[4].isdigit() and parts[5] == "labels":
            return "label"
    return "other"


def api(path, method="GET", body=None):
    if method not in {"GET", "POST", "PATCH", "DELETE"}:
        raise PresentationError("unsupported GitHub API method")
    context = "GitHub API " + method + " " + _api_route(path) + ": "
    command = ["gh", "api", "--hostname", "github.com", "--method", method, path]
    if body is not None:
        command.extend(("--input", "-"))
    try:
        completed = subprocess.run(command, input=json.dumps(body) if body is not None else None,
                                   capture_output=True, text=True, timeout=30, check=False)
    except subprocess.TimeoutExpired as error:
        raise PresentationError(context + "timeout") from error
    except OSError as error:
        raise PresentationError(context + "transport error") from error
    if completed.returncode != 0:
        status = re.search(r"\(HTTP ([1-5][0-9]{2})\)", (completed.stderr or "")[-4096:])
        raise PresentationError(context + ("HTTP " + status.group(1) if status else "command failed"))
    if len(completed.stdout) > MAX_API:
        raise PresentationError(context + "response limit")
    try:
        return json.loads(completed.stdout) if completed.stdout else None
    except json.JSONDecodeError as error:
        raise PresentationError(context + "invalid response") from error


def current_pr():
    repository = os.environ.get("GITHUB_REPOSITORY", "")
    if os.environ.get("GITHUB_REF") != "refs/heads/main":
        raise PresentationError("publication must run from protected main")
    event_path = Path(os.environ["GITHUB_EVENT_PATH"])
    if event_path.stat().st_size > pr_review.MAX_EVENT_BYTES:
        raise PresentationError("event exceeds publication limit")
    event = json.loads(event_path.read_text(encoding="utf-8"))
    number, _ = pr_review.select_pr(os.environ.get("GITHUB_EVENT_NAME"), event, repository)
    pr = pr_review.validate_pull_request(api("repos/" + repository + "/pulls/" + str(number)), number, repository, None)
    branch = api("repos/" + repository + "/branches/" + quote(pr.base_branch, safe=""))
    if not isinstance(branch, dict) or branch.get("protected") is not True or not isinstance(branch.get("commit"), dict):
        raise PresentationError("PR base is not a protected branch")
    return pr, pr_review.sha(branch["commit"].get("sha"))


def comments(pr):
    found = []
    for page in range(1, MAX_PAGES + 1):
        response = api("repos/" + pr.repository + "/issues/" + str(pr.number) +
                       "/comments?per_page=100&page=" + str(page))
        if not isinstance(response, list):
            raise PresentationError("invalid PR comment list")
        for item in response:
            if not isinstance(item, dict) or not isinstance(item.get("user"), dict):
                raise PresentationError("invalid PR comment metadata")
            if item["user"].get("login") == BOT and isinstance(item.get("body"), str) and item["body"].startswith(MARKER):
                identifier = item.get("id")
                if not isinstance(identifier, int) or isinstance(identifier, bool) or identifier <= 0:
                    raise PresentationError("invalid PR comment ID")
                found.append(identifier)
        if len(response) < 100:
            return sorted(found)
    raise PresentationError("PR comment pagination exceeded limit")


def labels(pr):
    """Find only the three reserved PRisk labels, never unrelated labels."""
    found = set()
    for page in range(1, MAX_PAGES + 1):
        response = api("repos/" + pr.repository + "/issues/" + str(pr.number) +
                       "/labels?per_page=100&page=" + str(page))
        if not isinstance(response, list):
            raise PresentationError("invalid PR label list")
        for item in response:
            if not isinstance(item, dict) or not isinstance(item.get("name"), str):
                raise PresentationError("invalid PR label metadata")
            if item["name"] in OWNED_LABELS:
                found.add(item["name"])
        if len(response) < 100:
            return found
    raise PresentationError("PR label pagination exceeded limit")


def desired_labels(payload):
    """Only elevated native risk and explicit coverage gaps are label signals."""
    desired = set()
    if payload["risk"] in RISK_LABEL:
        desired.add(RISK_LABEL[payload["risk"]])
    if payload["coverage_gaps"] or payload["report_gaps"]:
        desired.add(GAP_LABEL)
    return desired


def revision_matches(pr, base):
    current, protected_base = current_pr()
    return current.head_sha == pr.head_sha and protected_base == base and current.number == pr.number


def reconcile_labels(pr, base, current, desired):
    path = "repos/" + pr.repository + "/issues/" + str(pr.number) + "/labels"
    for name in sorted(current - desired):
        # Removing an obsolete or disabled signal is always safe; a concurrent
        # newer run must converge with another reconciliation, never reset all.
        api(path + "/" + quote(name, safe=""), "DELETE")
    for name in sorted(desired - current):
        if not revision_matches(pr, base):
            raise PresentationError("PR revisions changed while adding labels")
        api(path, "POST", {"labels": [name]})


def probe():
    pr, _ = current_pr()
    managed = bool(comments(pr) or labels(pr))
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
        output.write("managed=" + str(managed).lower() + "\n")


def publish():
    pr, base = current_pr()
    managed = comments(pr)
    managed_labels = labels(pr)
    comment_enabled = os.environ.get("PRISK_PR_COMMENT_ENABLED") == "true"
    label_enabled = os.environ.get("PRISK_PR_LABELS_ENABLED") == "true"
    collection = "repos/" + pr.repository + "/issues/" + str(pr.number) + "/comments"
    comment_path = "repos/" + pr.repository + "/issues/comments/"
    if not comment_enabled and not label_enabled:
        reconcile_labels(pr, base, managed_labels, set())
        for identifier in managed:
            api(comment_path + str(identifier), "DELETE")
        return
    reason = None
    payload = None
    if os.environ.get("ASSESS_RESULT") != "success":
        reason = "the read-only assessment did not complete"
    else:
        try:
            payload = decode(os.environ.get("ASSESS_PAYLOAD", ""))
            if (payload["number"] != pr.number or payload["repository"].casefold() != pr.repository.casefold() or
                    payload["base"] != base or payload["head"] != pr.head_sha):
                reason = "the PR head or protected base changed since assessment"
        except PresentationError:
            reason = "the assessment result is missing or invalid"
    run_id = os.environ.get("GITHUB_RUN_ID", "")
    if reason:
        body = MARKER + "\n## PRisk assessment unavailable\n\n" + reason + ". " + \
               "Previous results are obsolete; no current assessment is available. " + \
               "[See the failed/stale run](" + run_link(pr.repository, run_id) + ").\n"
    else:
        body = comment(payload, run_id)
    if not revision_matches(pr, base):
        reason = "PR revisions changed during publication"
        body = MARKER + "\n## PRisk assessment unavailable\n\n" + reason + ". " + \
               "Previous results are obsolete; [rerun the review](" + run_link(pr.repository, run_id) + ").\n"
    try:
        reconcile_labels(pr, base, managed_labels, desired_labels(payload) if label_enabled and not reason else set())
    except PresentationError:
        # If the head changed mid-reconciliation, remove any old signals and
        # mark a prior comment unavailable. API failures still fail visibly.
        if not revision_matches(pr, base):
            reconcile_labels(pr, base, labels(pr), set())
            if comment_enabled and managed:
                api(comment_path + str(managed[0]), "PATCH", {"body": MARKER +
                    "\n## PRisk assessment unavailable\n\nPR revisions changed during publication.\n"})
        raise
    if not comment_enabled:
        for identifier in managed:
            api(comment_path + str(identifier), "DELETE")
        if not revision_matches(pr, base):
            reconcile_labels(pr, base, labels(pr), set())
            raise PresentationError("PR revisions changed during publication")
        if reason:
            raise PresentationError(reason)
        return
    for identifier in managed[1:]:
        api(comment_path + str(identifier), "DELETE")
    if managed:
        api(comment_path + str(managed[0]), "PATCH", {"body": body})
        comment_id = managed[0]
    else:
        created = api(collection, "POST", {"body": body})
        comment_id = created.get("id") if isinstance(created, dict) else None
        if not isinstance(comment_id, int) or isinstance(comment_id, bool) or comment_id <= 0:
            raise PresentationError("comment creation did not return an ID")
    if not revision_matches(pr, base):
        reconcile_labels(pr, base, labels(pr), set())
        api(comment_path + str(comment_id), "PATCH", {"body": MARKER +
            "\n## PRisk assessment unavailable\n\nPR revisions changed during publication. Previous results are obsolete.\n"})
        raise PresentationError("PR revisions changed during publication")
    if reason:
        raise PresentationError(reason)


def main():
    try:
        if len(sys.argv) != 2 or sys.argv[1] not in {"probe", "publish"}:
            raise PresentationError("expected probe or publish")
        (probe if sys.argv[1] == "probe" else publish)()
        return 0
    except (PresentationError, pr_review.ReviewError, KeyError, OSError, ValueError, TypeError,
            UnicodeError, json.JSONDecodeError) as error:
        print("::error::PRisk PR presentation unavailable: " +
              (str(error) if isinstance(error, PresentationError) else "invalid event or PR metadata"), file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
