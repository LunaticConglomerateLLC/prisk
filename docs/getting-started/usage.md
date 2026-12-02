# Usage

The [PRisk manual](https://wearelunatic.com/prisk) is the entry point for
CLI and GitHub Action users. This page lists the CLI flags and their limits.

## Command-line interface

PRisk compares two Git revisions and emits a versioned assessment snapshot.
The native assessment needs no network access, API token, or hosted service.

### Assess a pull request

Start in a trusted clone, with `prisk` installed or built from trusted source
as shown in [Installation](installation.md). Replace `123` with the PR number:

```sh
git fetch --no-tags origin main:refs/remotes/origin/main
git fetch --no-tags origin +pull/123/head:refs/remotes/origin/pr-review
prisk assess --base origin/main --head refs/remotes/origin/pr-review
```

Do not check out, build, test, or execute the PR head. The two fetches read Git
objects; the CLI then compares the actual PR head with the current base. Read
the text result first: it shows risk, review load, coherence, review readiness,
and any coverage or report gaps. Exit `0` means assessment completed, not that
the PR is safe to merge. Local refs cannot prove that the base is protected, so
the offline result has a critical-path-policy gap. You can optionally [verify
the protected base with GitHub](#authenticate-a-protected-base-optional), or use the
[trusted in-repo workflow](../examples/github-action.md#review-a-pr-in-this-repository)
for an automatically authenticated base.

To inspect all evidence and gaps, rerun the same comparison with JSON output:

```sh
prisk assess --base origin/main --head refs/remotes/origin/pr-review \
  --format json > assessment.json
```

The `+` updates only the temporary PR review ref if the author force-pushes;
it never updates `main`. If the base or PR head moves, fetch both refs again
before reassessing. For a local change not yet committed, assess what is
currently staged:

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

The output records the comparison mode actually used. Consumers do not have
to infer it from the command line.

### Optional external reports

Reports are **inputs**, not alternative PRisk output formats: `--format text`
and `--format json` remain the assessment output choices. Without any report
input, test, coverage, and scan status from external tools remain **unknown**;
no tool, account, network access, or report is required for a native assessment.
To import several formats together:

```sh
prisk assess --base origin/main --head refs/remotes/origin/pr-review \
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
[limits and trust](../security/limits.md#protected-policy-and-external-reports).

### Authenticate a protected base (optional)

A local `--base` value cannot prove that the branch is protected. By default,
the CLI remains offline, reports a critical-path-policy coverage gap, and does
not apply `.prisk-policy.json`. To opt in to an authenticated GitHub check:

```sh
prisk assess --base origin/main --head refs/remotes/origin/pr-review \
  --github-repo LunaticConglomerateLLC/prisk --github-base-branch main
```

The system `gh` CLI queries GitHub's branch API and confirms **both** that
the named branch is protected and that its current commit equals the locally
resolved `--base` commit. The comparison then pins that commit by SHA so a
moving local ref cannot change the policy after verification. An unavailable
CLI, insufficient token permission, unprotected branch, API failure, or SHA
mismatch falls back to a visible policy coverage gap; it does not prevent
offline assessment. Never put executables from the repository under review on
`PATH`; PRisk also refuses to use a `gh` executable located in that checkout.
The composite GitHub Action supplies the event's base repository and branch
and the calling workflow's built-in token on `pull_request` events. The
in-repository trusted workflow authenticates the same base through the CLI.
Configure the calling workflow with read-only permissions; the composite
Action cannot restrict its token. Staged comparisons cannot use this check.
Passing `--base main` alone is never an attestation.

### Text output

Text output gives the comparison, risk, review load, coherence, review readiness,
coverage-gap count, external-report status, and any critical-path-policy trust
warning. It lists at most `--max-priorities` ranked paths. PRisk enforces the
limit in code.
When optional reports contain related results, priorities show up to three
abbreviated, **unverified** source references; the complete content-derived
IDs and grouped evidence indices remain in JSON. Repeated results from the
same report do not inflate native severity, while distinct diagnostics on one
line remain distinct. A concerning path reported only by an external tool
can appear as a `none`-severity follow-up; this is not a native risk claim.

For example, assessing a synthetic PR that adds `Cargo.toml` and `Cargo.lock`
produces the following complete text result. The gap count is specific to
this fixture; inspect JSON for the actual paths and reasons in your PR:

```
PRisk assessment: origin/main -> refs/remotes/origin/pr-review (merge-base)
Risk: High risk: Cargo.lock (dependency role), Cargo.toml (dependency role).
Review load: Small review load: 4 line(s) across 2 file(s) (2 substantive).
Coherence: Focused: 2 file(s) changed, sharing a 0-level common directory prefix (average path depth 0.0); 100% share a filename stem with another changed file.
Review readiness: Missing: 2 sensitive file(s) changed with no test-related change anywhere in this changeset. This is not a claim that the change is unsafe or that a test is required — only that none accompanies it here.
Coverage gaps: 4 (see --format json for details)
Critical-path policy: unverified base revision: critical-path policy is not applied
External reports: not provided (status unknown)

Top priorities:
  1. Cargo.lock — dependency role (high)
  2. Cargo.toml — dependency role (high)
```

### JSON output

JSON serializes the [assessment snapshot](../reference/assessment-snapshot.md)
used by both the CLI and Action. It includes every coverage gap, report gap,
report ID, and evidence entry regardless of `--max-priorities`. It does
**not** include the ranked text presentation list. To see more ranked paths,
rerun with a larger `--max-priorities` value.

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

`prisk assess` describes a changeset at one point in time. `prisk compare`
asks whether risk or review load has changed since an earlier snapshot of
the same pull request. Save JSON from both assessments to make that
comparison.

```sh
prisk assess --base origin/main --head refs/remotes/origin/pr-review \
  --format json > previous.json
# After more commits are pushed, fetch that PR head again:
git fetch --no-tags origin +pull/123/head:refs/remotes/origin/pr-review
prisk assess --base origin/main --head refs/remotes/origin/pr-review \
  --format json > current.json

prisk compare --previous previous.json --current current.json
```

```
Risk changed: none -> high
  previous: No elevated risk indicators found.
  current:  High risk: Cargo.toml (dependency role).
```

The comparison uses structured risk severity and review-load tier, not
wording in the summaries. Unchanged dimensions are omitted. If neither
changed, `prisk compare` says so in one line.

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

`--format json` serializes the comparison result. It is not another
assessment snapshot and has no separate schema version.

An incompatible-schema result exits `0`, the same as a comparison that
succeeds: it is a complete, correct answer to "can these be compared", not a
failure. Exit `1` is reserved for a snapshot file that could not be read or
parsed as valid JSON.

## GitHub Action

The composite Action in `action.yml` runs the same `prisk` binary. It puts a
text assessment in its job summary and returns a JSON snapshot path. The
trusted in-repo workflow uses that binary directly and writes an Actions run
summary, without uploading JSON or creating a PR check.

Only the calling workflow can set `permissions:`. See
[GitHub Action usage](../examples/github-action.md) for the in-repository
workflow, how to locate its result, and the limitations of invoking the
composite Action from another workflow.
