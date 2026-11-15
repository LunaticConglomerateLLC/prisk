# GitHub Action usage

The [PRisk manual](https://wearelunatic.com/prisk) includes the CLI and Action
guides. Use this example with an Action revision you have reviewed and trust.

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

# Set this in the calling workflow; a composite action cannot set permissions.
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

On `pull_request`, PRisk uses the calling workflow's token to check the base
repository and branch. Set `permissions: contents: read` as above. PRisk
applies base policy only if GitHub reports a protected branch at the same
commit as the locally resolved base SHA. If that check fails, the snapshot
records a policy gap instead. The Action refuses `pull_request_target`.

`pull_request_target` can run with the base repository's token and secrets,
including on fork pull requests. PRisk reads content supplied by the pull
request author, so that extra authority does not belong in the assessment
job. A read-only scanner should not have access to write-scoped credentials.

PRisk does not execute the change it reads. That guarantee applies to PRisk,
not to other steps in the same job. Use a `pull_request` workflow and keep
untrusted build or test steps out of the PRisk job.

GitHub restricts a fork pull request's token according to its event and
repository settings. The example grants only `contents: read`; verify your
calling workflow's settings rather than assuming the composite Action can
restrict its token.

## What the action cannot enforce

Composite actions cannot declare `permissions:`. The calling workflow must
set the read-only token scope. PRisk cannot prevent a caller from granting
more permissions than the analysis needs.

## Persisting the JSON snapshot

The Action does not upload artifacts. It returns an absolute snapshot path,
so the calling workflow can choose how to store the file. The example uses
an upload action placeholder: replace it with a revision you have reviewed.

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

The Docs PR job checks the output path using a stub CLI. This tests the
snapshot contract without executing code from the pull request. A hosted
assessment of an Action change must load the Action from a trusted base
revision, not `uses: ./` from the pull request checkout.

The Action also writes a short result to `$GITHUB_STEP_SUMMARY`.
