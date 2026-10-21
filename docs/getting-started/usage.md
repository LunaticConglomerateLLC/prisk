# Usage

## Command-line interface

PRisk compares two Git revisions and emits a versioned assessment snapshot.
No network access, API token, or hosted service is required.

```sh
prisk assess --base main --head HEAD --format json > assessment.json
```

Or assess what is currently staged, before committing:

```sh
prisk assess --staged
```

### Options

| Flag | Meaning |
| --- | --- |
| `--repo <PATH>` | Repository to analyze. Defaults to the current directory. |
| `--base <REVISION>` | Base revision. Required unless `--staged` is given. |
| `--head <REVISION>` | Head revision. Defaults to `HEAD` when `--base` is given. |
| `--staged` | Compare the index against `HEAD` instead of two revisions. Mutually exclusive with `--base`/`--head`. |
| `--mode <merge-base\|two-dot>` | How `--base` and `--head` are compared. Ignored with `--staged`. Defaults to `merge-base`. |
| `--format <text\|json>` | Output format. Defaults to `text`. |
| `--max-priorities <N>` | Priorities shown in text output. Defaults to `3`; has no effect on `--format json`, which includes every finding. |

The comparison mode actually used is always recorded in the output — never
left for a consumer to infer.

### Text output

Compact by design: a one-line comparison summary, the risk and review-load
summaries, and at most `--max-priorities` ranked findings. This bound is
enforced in code, not left as a formatting convention — PRisk reports review
effort, not a review essay.

```
PRisk assessment: main -> HEAD (merge-base)
Risk: High risk: Cargo.toml (dependency role).
Review load: Small review load: 2 line(s) across 1 file(s) (1 substantive).

Top priorities:
  1. Cargo.toml — dependency role (high)
```

### JSON output

The exact serialized [assessment snapshot](../reference/assessment-snapshot.md)
— the same contract the GitHub Action will eventually emit, with no separate
machine format to maintain. Every finding is included, independent of
`--max-priorities`.

### Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Assessment completed. |
| `1` | A requested revision could not be resolved, or the repository could not be opened. |
| `2` | Invalid command-line arguments. |

PRisk separates *assessment* from *policy enforcement*: exit `0` means
analysis completed, regardless of what it found. There is no `--fail-on-risk`
flag or equivalent yet; enforcement is left to the caller.

## GitHub Action

A GitHub Action adapter reusing the same engine is planned. It runs the
identical analysis as the CLI and publishes the snapshot as a workflow
artifact.

The Action treats all pull-request-provided content and configuration as
untrusted input. Policy configuration is read from the protected base branch,
never from the candidate pull request. See the
[threat model](../security/threat-model.md).
