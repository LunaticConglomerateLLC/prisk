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
| `--max-priorities <N>` | Ranked paths shown in text output. Defaults to `3`; the versioned JSON snapshot contains evidence, not the ranked presentation list. |
| `--report <FILE>` | Optional SARIF 2.1.0 report input; repeat for more reports. SARIF is the default report format. |
| `--lcov <FILE>` | Optional LCOV line-coverage input; repeat or combine with other formats. |
| `--junit <FILE>` | Optional JUnit XML common-subset test-result input; repeat or combine with other formats. |
| `--github-repo <OWNER/REPO>` and `--github-base-branch <NAME>` | Optional paired flags for authenticating the protected base with GitHub. Require `--base`, an authenticated system `gh` CLI and network access. No caller-supplied trust boolean is accepted. |

The comparison mode actually used is always recorded in the output — never
left for a consumer to infer.

### Optional external reports

Reports are **inputs**, not alternative PRisk output formats: `--format text`
and `--format json` remain the assessment output choices. Without any report
input, test, coverage, and scan status from external tools remain **unknown**;
no tool, account, network access, or report is required for a native assessment.
To import several formats together:

```sh
prisk assess --base main --head HEAD \
  --report reports/static.sarif \
  --lcov reports/coverage.info \
  --junit reports/tests.xml \
  --format json > assessment.json
```

`--report` defaults to SARIF 2.1.0 (validated against the bundled JSON schema
offline); LCOV supports `SF`/`DA` line records, not function/branch coverage;
JUnit XML supports `testsuite(s)`/`testcase`, `failure`/`error`/`skipped`
and optional file/line attributes. JUnit has no universal canonical schema,
so unsupported nesting/attributes or malformed records become report gaps.
Provide report paths explicitly. Relative paths resolve from `--repo`, while
absolute paths can refer to separately produced files. Never execute the
change being assessed to generate reports in PRisk's assessment job.

Every imported item is **untrusted**: a report's digest identifies its bytes,
not the Git revision or whether a scan ran. Passing tests or covered lines do
not establish safety or change the native risk assessment. Only references to
changed repository files are attached to a path; locationless results stay
unranked. Invalid, missing, empty, unsupported and oversized inputs produce
`report_gaps` rather than a clean result. Limits are 8 reports, 5 MiB per
report, 20 MiB combined, 4,096 records and 20 levels of nesting. See the
[snapshot contract](../reference/assessment-snapshot.md#external-reports) and
[threat model](../security/threat-model.md#tb-4-external-evidence).

A local `--base` value cannot prove that the branch is protected. By default,
the CLI remains offline, reports a critical-path-policy coverage gap, and does
not apply `.prisk-policy.json`. To opt in to an authenticated GitHub check:

```sh
prisk assess --base main --head HEAD \
  --github-repo OWNER/REPO --github-base-branch main
```

The system `gh` CLI queries GitHub's branch API and confirms **both** that
the named branch is protected and that its current commit equals the locally
resolved `--base` commit. The comparison then pins that commit by SHA so a
moving local ref cannot change the policy after verification. An unavailable
CLI, insufficient token permission, unprotected branch, API failure, or SHA
mismatch falls back to a visible policy coverage gap; it does not prevent
offline assessment. Never put executables from the repository under review on
`PATH`; PRisk also refuses to use a `gh` executable located in that checkout.
The GitHub Action supplies the event's base repository and branch and the
calling workflow's built-in token on `pull_request` events. Configure that
workflow with `permissions: contents: read` as shown in the Action example;
the composite action cannot restrict the caller's token itself. Staged
comparisons cannot use this check. Passing `--base main` alone is never an
attestation.

### Text output

Compact by design: a one-line comparison summary, the risk and review-load
summaries, a coverage-gap count, external-report status and any critical-path-policy trust warning,
and at most `--max-priorities` ranked findings. This bound is
enforced in code, not left as a formatting convention — PRisk reports review
effort, not a review essay.
When optional reports contain related results, priorities show up to three
abbreviated, **unverified** source references; the complete content-derived
IDs and grouped evidence indices remain in JSON. Repeated results from the
same report do not inflate native severity, while distinct diagnostics on one
line remain distinct. A concerning path reported only by an external tool
can appear as a `none`-severity follow-up; this is not a native risk claim.

```
PRisk assessment: main -> HEAD (merge-base)
Risk: High risk: Cargo.toml (dependency role).
Review load: Small review load: 2 line(s) across 1 file(s) (1 substantive).

Top priorities:
  1. Cargo.toml — dependency role (high)
```

### JSON output

The exact serialized [assessment snapshot](../reference/assessment-snapshot.md)
— the same contract the GitHub Action emits, with no separate machine format
to maintain. It includes all coverage and report gaps, report provenance and
normalized evidence independent
of `--max-priorities`, but **not** the per-file ranked presentation list. For
all ranked paths in text, rerun with a larger `--max-priorities` value.

### Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Assessment completed. |
| `1` | A requested revision could not be resolved, or the repository could not be opened. |
| `2` | Invalid command-line arguments. |

PRisk separates *assessment* from *policy enforcement*: exit `0` means
analysis completed, regardless of what it found. There is no `--fail-on-risk`
flag or equivalent yet; enforcement is left to the caller.

## Comparing snapshots across PR revisions

A single `prisk assess` run answers "what does this changeset look like
right now". `prisk compare` answers a different question: "has anything
material changed since the last time this PR was assessed" — comparing
today's snapshot against one saved from an earlier run, so a reviewer is
not shown the same findings again on every push.

```sh
prisk assess --base main --head HEAD~1 --format json > previous.json
# ...more commits pushed to the same PR...
prisk assess --base main --head HEAD --format json > current.json

prisk compare --previous previous.json --current current.json
```

```
Risk changed: none -> high
  previous: No elevated risk indicators found.
  current:  High risk: Cargo.toml (dependency role).
```

Only risk and review load are compared, and only by their structured
severity/tier — not by diffing summary text character by character, which
would read nearly every push as "changed" over wording alone. An unchanged
dimension is omitted entirely; if neither dimension changed, `prisk compare`
says so in one line rather than silently printing nothing.

Comparing across a schema **major** version difference is refused outright,
never attempted with an unverified assumption that the shapes still line
up:

```
Cannot compare: schema versions 0.2.0 and 1.0.0 have different major
versions and are not safely comparable.
```

### Compare options

| Flag | Meaning |
| --- | --- |
| `--previous <PATH>` | Path to a previously saved `--format json` snapshot. |
| `--current <PATH>` | Path to the current snapshot to compare against. |
| `--format <text\|json>` | Output format. Defaults to `text`. |

`--format json` serializes the comparison result itself — a derived report,
not a second assessment snapshot, so it carries no schema version of its
own.

An incompatible-schema result exits `0`, the same as a comparison that
succeeds: it is a complete, correct answer to "can these be compared", not a
failure. Exit `1` is reserved for a snapshot file that could not be read or
parsed as valid JSON.

## GitHub Action

`action.yml` at the repository root wraps the same `prisk` binary — a
composite action, not a separate implementation, so there is no second code
path to drift from the CLI. It writes the assessment to the workflow summary
and exposes the JSON snapshot's path as an output.

It cannot declare its own `permissions:` — only the calling workflow can —
and needs nothing beyond `contents: read`. See
[GitHub Action usage](../examples/github-action.md) for the required
pattern, including why `pull_request` rather than `pull_request_target` is
the one safe way to invoke it.
