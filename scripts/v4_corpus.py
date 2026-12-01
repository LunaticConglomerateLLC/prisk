"""Collect offline PRisk snapshots for a future, independently rated study.

This development tool does not assign labels, estimate false-positive rates,
clone repositories, or run anything from a candidate revision. Supply a
trusted PRisk executable built outside every repository being assessed.
"""

import argparse
import hashlib
import json
import os
import re
import signal
import subprocess
import sys
import threading
from dataclasses import dataclass
from pathlib import Path


MAX_MANIFEST_BYTES = 1024 * 1024
MAX_CASES = 64
MAX_SNAPSHOT_BYTES = 8 * 1024 * 1024
CASE_TIMEOUT_SECONDS = 30
CASE_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,95}\Z")
COMMIT_SHA = re.compile(r"[0-9a-f]{40}\Z")
DIMENSIONS = {"risk", "review_load", "coherence", "review_readiness"}


class CorpusError(ValueError):
    """The study input is invalid; no evaluation should be reported."""


@dataclass(frozen=True)
class Case:
    case_id: str
    repository: Path
    base_sha: str
    head_sha: str
    split: str


def _load_manifest(path):
    """Validate the entire bounded manifest before invoking any executable."""
    try:
        with Path(path).open("rb") as manifest:
            contents = manifest.read(MAX_MANIFEST_BYTES + 1)
    except OSError as error:
        raise CorpusError("manifest is unavailable") from error
    if len(contents) > MAX_MANIFEST_BYTES:
        raise CorpusError("manifest exceeds the 1 MiB limit")

    def unique_fields(pairs):
        fields = {}
        for key, value in pairs:
            if key in fields:
                raise ValueError("duplicate manifest key")
            fields[key] = value
        return fields

    try:
        data = json.loads(contents, object_pairs_hook=unique_fields)
    except (UnicodeError, ValueError, RecursionError) as error:
        raise CorpusError("manifest is not valid UTF-8 JSON") from error
    if not isinstance(data, dict) or set(data) != {"format_version", "cases"}:
        raise CorpusError("manifest needs only format_version and cases")
    if type(data["format_version"]) is not int or data["format_version"] != 1:
        raise CorpusError("unsupported manifest format_version")
    entries = data["cases"]
    if not isinstance(entries, list) or not 2 <= len(entries) <= MAX_CASES:
        raise CorpusError("manifest needs 2 to 64 cases")

    cases = []
    ids = set()
    comparisons = set()
    splits = set()
    for entry in entries:
        if not isinstance(entry, dict) or set(entry) != {
            "id", "repository", "base_sha", "head_sha", "split"
        }:
            raise CorpusError("each case needs id, repository, base_sha, head_sha and split only")
        case_id = entry["id"]
        repository = entry["repository"]
        base_sha = entry["base_sha"]
        head_sha = entry["head_sha"]
        split = entry["split"]
        if not isinstance(case_id, str) or not CASE_ID.fullmatch(case_id) or case_id in ids:
            raise CorpusError("case IDs must be unique, short and portable")
        if not isinstance(repository, str) or not repository or len(repository) > 1024 or any(
            ord(char) < 32 for char in repository
        ):
            raise CorpusError("invalid repository path")
        if not isinstance(base_sha, str) or not COMMIT_SHA.fullmatch(base_sha):
            raise CorpusError("base_sha must be an immutable 40-character commit ID")
        if not isinstance(head_sha, str) or not COMMIT_SHA.fullmatch(head_sha) or head_sha == base_sha:
            raise CorpusError("head_sha must be a different immutable 40-character commit ID")
        if split not in ("development", "holdout", "observational"):
            raise CorpusError("split must be development, holdout or observational")
        repo_path = Path(repository)
        if not repo_path.is_absolute():
            repo_path = Path(path).resolve().parent / repo_path
        repo_path = repo_path.resolve()
        if not repo_path.is_dir():
            raise CorpusError("a case repository is unavailable")
        comparison = (repo_path, base_sha, head_sha)
        if comparison in comparisons:
            raise CorpusError("a Git comparison cannot appear in more than one case")
        cases.append(Case(case_id, repo_path, base_sha, head_sha, split))
        ids.add(case_id)
        comparisons.add(comparison)
        splits.add(split)
    if splits not in ({"development", "holdout"}, {"observational"}):
        raise CorpusError("manifest needs both development and holdout cases, or only observational cases")
    return sorted(cases, key=lambda case: case.case_id), hashlib.sha256(contents).hexdigest()


def read_manifest(path):
    """Read immutable case descriptions without acquiring or executing content."""
    return _load_manifest(path)[0]


def _run_bounded(command, environment):
    """Stop a noisy trusted binary as soon as its output exceeds the limit."""
    try:
        process = subprocess.Popen(
            command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=environment,
            start_new_session=(os.name == "posix"),
        )
    except OSError:
        return None, "assessment_unavailable"

    output = bytearray()
    exceeded = threading.Event()
    read_failed = threading.Event()

    def stop_group():
        # A child may inherit stdout; killing only the parent leaves the pipe
        # open and lets process cleanup outlive the per-case timeout.
        try:
            if os.name == "posix":
                os.killpg(process.pid, signal.SIGKILL)
            else:
                process.kill()
        except ProcessLookupError:
            pass

    def drain():
        try:
            while True:
                # Read one byte beyond the limit to distinguish exactly-full
                # output from a bound breach without retaining excess bytes.
                chunk = process.stdout.read(min(65536, MAX_SNAPSHOT_BYTES + 1 - len(output)))
                if not chunk:
                    return
                if len(output) + len(chunk) > MAX_SNAPSHOT_BYTES:
                    exceeded.set()
                    stop_group()
                    return
                output.extend(chunk)
        except (OSError, ValueError):
            read_failed.set()

    with process:
        reader = threading.Thread(target=drain, daemon=True)
        reader.start()
        timed_out = False
        try:
            process.wait(timeout=CASE_TIMEOUT_SECONDS)
        except subprocess.TimeoutExpired:
            timed_out = True
            stop_group()
            process.wait()
        reader.join(timeout=1)
        # A parent can exit successfully while its child still owns stdout.
        # Stop the session before closing the pipe in Popen.__exit__, which
        # otherwise waits for that child despite the per-case timeout.
        reader_stalled = reader.is_alive()
        if reader_stalled:
            stop_group()
            reader.join(timeout=1)
        if exceeded.is_set():
            return None, "snapshot_size_exceeded"
        if timed_out or reader_stalled:
            return None, "assessment_timeout"
        if read_failed.is_set():
            return None, "assessment_unavailable"
        if process.returncode != 0:
            return None, "assessment_failed"
        return bytes(output), None


def _assess(case, binary):
    result = {
        "id": case.case_id,
        "split": case.split,
        "base_sha": case.base_sha,
        "head_sha": case.head_sha,
    }
    command = [
        str(binary), "assess", "--repo=" + str(case.repository),
        "--base=" + case.base_sha, "--head=" + case.head_sha,
        "--format=json",
    ]
    environment = os.environ.copy()
    for name in ("GH_TOKEN", "GITHUB_TOKEN", "GITHUB_ACTOR"):
        environment.pop(name, None)
    contents, failure = _run_bounded(command, environment)
    if failure:
        result.update(status="gap", reason=failure)
        return result
    try:
        snapshot = json.loads(contents)
    except (UnicodeError, ValueError, RecursionError):
        result.update(status="gap", reason="invalid_assessment")
        return result

    if not isinstance(snapshot, dict):
        result.update(status="gap", reason="invalid_assessment")
        return result
    comparison = snapshot.get("comparison")
    if not isinstance(comparison, dict) or not all(
        isinstance(comparison.get(side), dict) for side in ("base", "head")
    ):
        result.update(status="gap", reason="invalid_assessment")
        return result
    if (comparison["base"].get("resolved_sha") != case.base_sha
            or comparison["head"].get("resolved_sha") != case.head_sha):
        result.update(status="gap", reason="revision_mismatch")
        return result
    if (not isinstance(snapshot.get("schema_version"), str)
            or not isinstance(snapshot.get("assessment"), dict)
            or not DIMENSIONS <= snapshot["assessment"].keys()
            or not isinstance(snapshot.get("coverage"), dict)
            or not isinstance(snapshot["coverage"].get("gaps"), list)
            or not isinstance(snapshot.get("report_gaps"), list)):
        result.update(status="gap", reason="invalid_assessment")
        return result
    result.update(
        status="assessed",
        gap_counts={"file": len(snapshot["coverage"]["gaps"]), "report": len(snapshot["report_gaps"])},
        snapshot=snapshot,
    )
    return result


def evaluate(manifest, prisk_binary):
    """Assess pinned Git objects without building or checking out their code."""
    cases, digest = _load_manifest(manifest)
    binary = Path(prisk_binary).resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise CorpusError("trusted PRisk binary is unavailable or not executable")
    for case in cases:
        if binary == case.repository or case.repository in binary.parents:
            raise CorpusError("trusted PRisk binary must be outside every candidate repository")
    results = [_assess(case, binary) for case in cases]
    return {
        "format_version": 1,
        "manifest_sha256": digest,
        # Collection success does not imply full analysis: even an assessed
        # case may carry native or report-level coverage gaps in its snapshot.
        "status": "collected" if all(case["status"] == "assessed" for case in results) else "incomplete",
        "cases": results,
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", required=True, type=Path, help="Private corpus JSON manifest")
    parser.add_argument("--prisk-bin", required=True, type=Path, help="Trusted binary outside case repos")
    args = parser.parse_args(argv)
    try:
        result = evaluate(args.manifest, args.prisk_bin)
    except CorpusError as error:
        print("error: " + str(error), file=sys.stderr)
        return 2
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0 if result["status"] == "collected" else 1


if __name__ == "__main__":
    sys.exit(main())
