# GitHub Action usage

!!! warning "Use a trusted revision"

    The example uses a placeholder for PRisk's revision: replace it with an
    immutable, reviewed revision from the protected base that includes the
    report inputs you intend to use. Do not select a feature-branch revision
    or use `uses: ./` from the pull request being assessed. Older releases
    may not support all inputs shown here.

## The required pattern

```yaml
name: PRisk

on:
  pull_request:

# This is the entire permission grant PRisk needs. The action cannot declare
# this itself — only the calling workflow can — so it must be set here.
permissions:
  contents: read

jobs:
  assess:
    runs-on: ubuntu-latest
    steps:
      - name: Checkout
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          # The explicit head SHA, not the ambiguous default merge ref, so
          # PRisk analyzes exactly the commit the PR actually points at.
          ref: ${{ github.event.pull_request.head.sha }}
          fetch-depth: 0 # merge-base resolution needs real history

      - name: PRisk
        uses: LunaticConglomerateLLC/prisk@<reviewed-immutable-revision>
```

## Supplying optional external reports

Add inputs to the same trusted Action invocation when reports already exist
as files in the job. Paths are explicit, one per line, relative to the
checked-out repository (or absolute paths to separately produced files):

```yaml
      - name: PRisk with external evidence
        id: prisk
        uses: LunaticConglomerateLLC/prisk@<reviewed-immutable-revision>
        with:
          sarif-reports: |
            reports/static.sarif
          lcov-reports: |
            reports/coverage.info
          junit-reports: |
            reports/tests.xml

      - name: Upload assessment
        uses: actions/upload-artifact@<a-sha-you-have-verified>
        with:
          name: prisk-assessment
          path: ${{ steps.prisk.outputs.snapshot-path }}
```

Each input accepts multiple newline-separated paths; leave out formats you
do not have. SARIF is the default for the CLI's `--report` flag; the Action
names its report inputs explicitly. A missing file produces a report gap and
does not make the assessment pass or fail. Reports are read as untrusted data,
never executed; their Git revision and completeness are **not verified**.
Generate reports elsewhere under a separate trust policy and supply the files
explicitly. Do not build, test, or run the untrusted branch in the PRisk job
to produce these files. If you have no reports, use the simple invocation
above: external status remains unknown. See the [CLI report profiles](../getting-started/usage.md#optional-external-reports)
and [snapshot fields](../reference/assessment-snapshot.md#external-reports).

## Why `pull_request`, never `pull_request_target`

On `pull_request`, PRisk authenticates the event's base repository and branch
with the calling workflow's built-in token. Set `permissions: contents: read`
as above; a composite action cannot enforce the caller's token scope. It
applies the base policy only if GitHub reports the branch protected **and** its
current commit matches the locally
checked-out base SHA. If verification fails or the branch advanced, the
snapshot explicitly records a policy coverage gap instead. The action refuses
`pull_request_target` outright.

`pull_request_target` runs with the **base** repository's token and secrets,
even for a pull request from a fork — and the whole point of this action is
to analyze content from the pull request. Combining an elevated token with
analyzing untrusted fork content is the dangerous pattern GitHub itself warns
about: it is how a workflow that merely *looks at* a PR can be tricked into
leaking a secret or taking an action with more authority than the PR author
should have.

PRisk itself never executes anything from the content it analyzes (the
engine's own invariant), but that guarantee covers PRisk's own code — not
whatever else runs in the same job. Using `pull_request_target` would still
be the wrong choice: it would hand a fork-provided workflow run more trust
than it needs for something that is, structurally, read-only analysis.

`pull_request` gives a fork PR a token scoped to `contents: read`
automatically, platform-enforced, regardless of what the workflow's
`permissions:` block says. That is the correct trust boundary for this
action, and the one documented example to copy.

## What the action cannot enforce

Composite actions cannot declare `permissions:`. The `contents: read`
requirement above is a recommendation this page states as plainly as
possible — it is not, and cannot be, enforced by `action.yml` itself. A
workflow that grants broader permissions than necessary is a choice made at
the call site, not something PRisk can prevent.

## Persisting the JSON snapshot

The action does not include an `actions/upload-artifact` step. Every
third-party action in this repository is pinned to a commit SHA the
maintainers have personally verified, and there is no equivalent to the `gh`
CLI for uploading a workflow-run artifact — so rather than embed an
unverified SHA in a file every consumer invokes blindly, the action exposes
the snapshot path as an output and leaves persistence to the caller, who
already has their own trusted pin for this:

```yaml
      - name: PRisk
        id: prisk
        uses: LunaticConglomerateLLC/prisk@<reviewed-immutable-revision>

      - name: Upload assessment
        uses: actions/upload-artifact@<a-sha-you-have-verified>
        with:
          name: prisk-assessment
          path: ${{ steps.prisk.outputs.snapshot-path }}
```

`snapshot-path` is an absolute path in the runner's temporary directory, not
in the checked-out pull request. Upload it in the same job; the runner removes
temporary files when the job ends.

This repository's Docs PR job checks the output path with a stub CLI, so the
branch carrying an Action change can test its own snapshot contract in CI
without running PRisk against that branch. A hosted PRisk assessment of those
changes must instead load the Action from a trusted protected-base revision
after it lands; `uses: ./` from the PR checkout would violate that boundary.

The workflow summary ($GITHUB_STEP_SUMMARY) always shows a compact
human-readable result with no extra step required, consistent with the
action being read-only by default.
