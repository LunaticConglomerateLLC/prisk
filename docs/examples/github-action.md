# GitHub Action usage

The [PRisk manual](https://wearelunatic.com/prisk) includes the CLI and Action
guides. Use this example with an Action revision you have reviewed and trust.

## Review a PR in this repository

After the `PRisk review` workflow is merged into `main`, it runs from the
protected default branch when the `CI` workflow finishes on a pull request.
It also supports a manual run by PR number. It fetches Git objects without
checking out the PR, builds PRisk from trusted default-branch source, and
verifies the protected base and exact head SHA before assessing. A failed CI
run can still lead to an assessment; PRisk does not treat CI status as proof
of safety.

To read the result, open **Actions → PRisk review**, choose the run for your
PR, then read the run's **Summary** (or the `assess PR Git objects` job). The
summary identifies the PR and compared SHAs and gives the compact text
assessment. It is not a PR check or merge recommendation. By default it is not
a PR comment. The
in-repository workflow does not upload a JSON artifact.

### Optional PR assessment comment (in-repository only)

Maintainers can set the repository Actions variable `PRISK_PR_COMMENT_ENABLED`
to the exact string `true` to publish a bot-authored, **snapshot-bound** PR
comment. The default (unset or any other value) is off. This setting belongs
to the protected repository, never a PR branch or report. The comment shows
the compared base/head SHAs, four separate assessment dimensions, the number
of native and external coverage gaps, whether external reports were supplied,
up to three bounded priorities and a link to the Actions run. It is **not**
an approval, a merge verdict, a claim that tests passed or a complete evidence
listing; check the run and full local JSON for details. Without supplied
external reports, test, scan and coverage status remain unknown.

On repeated runs PRisk edits its own marked bot comment, not a human comment.
It replaces an old comment with an explicit unavailable notice when a run
fails or the PR head/protected base has changed; failed publishing fails the
workflow visibly. If you disable the variable, manually dispatch **PRisk
review** with the number of each open PR previously assessed, so the next run
removes its bot comment; toggling a repository variable does not itself run a
workflow. Comment and Actions-summary SHAs should always be checked against
the current PR: neither can guarantee that a new commit arrived after the
last run. The separate publisher job receives `pull-requests: write` only for
an enabled mode or to clear an existing managed comment. The read-only
assessment job still never checks out or executes candidate content. This
opt-in does **not** change permissions or behavior of the reusable composite
Action below.

### Optional PR assessment labels (in-repository only)

Separately, set `PRISK_PR_LABELS_ENABLED` to the exact string `true` to enable
PR labels. Comment and label switches work independently; with neither set,
the workflow remains summary-only unless a prior managed signal needs
cleanup; without such a signal, all running jobs have read-only permissions.
Before enabling, a maintainer must create these three labels once in the
repository (under Issues → Labels, or with `gh label create`):

| Reserved label | Applied when the *current snapshot* reports |
| --- | --- |
| `prisk:risk-medium` | Medium native risk severity |
| `prisk:risk-high` | High native risk severity |
| `prisk:analysis-gap` | At least one native coverage or external-report gap |

Missing external reports are themselves a report gap (`not_provided`), so
the analysis-gap label is expected if no reports were supplied. No label
means **neither low risk nor complete coverage**; there is no green, safe,
approval, or merge-ready label. Labels omit the other dimensions and aren't
revision-stamped: use the Actions run (and, when enabled, the PR comment) to
check which base/head SHAs were assessed. PRisk reserves these exact three
names for its own reconciliation; do not apply them manually for other
purposes. The write job individually adds/removes only these labels, never
replaces human or unrelated labels. It does not create repository labels or
request permission to manage their definitions.

After a new PR head, changed protected base, failed/stale review, or disabled
mode, the **next review run** removes outdated reserved labels. To clear them
immediately after toggling the variable, manually dispatch **PRisk review**
for each affected open PR; a variable change or base-branch advance alone
does not launch a review. A failed GitHub API request fails the workflow
visibly but may prevent cleanup until a successful rerun. Labels are
presentation, never a substitute for reading native findings, coverage gaps
and external evidence in the versioned snapshot.

If the run fails because GitHub did not associate its CI run with exactly one
PR, open **Actions → PRisk review → Run workflow**, select `main`, and enter
the PR number in `pr_number`. A stale head SHA, an unprotected or moved base,
or an API failure is reported as an error rather than a clean assessment.
After a new push, wait for that commit's CI run or rerun manually. To inspect
individual `coverage.gaps`, `report_gaps`, and evidence, use the
[local PR walkthrough](../getting-started/usage.md#assess-a-pull-request) and
rerun it with `--format json`. A missing external report remains unknown.

The workflow file is `.github/workflows/prisk-review.yml`. It must be on the
default branch before automatic or manual runs can use it. It deliberately
uses the trusted CLI rather than the composite Action below, whose base-branch
inputs are populated only on `pull_request` events.

## Composite Action example (requires a trusted calling workflow)

The following YAML shows the composite Action inputs for a separate calling
workflow. **It does not establish a trusted workflow by itself.** GitHub can
run `pull_request` workflow definitions from the candidate merge commit. If
the PR author can change that workflow file, they can change its steps even
when this Action is loaded from a reviewed revision. For this repository, use
the default-branch workflow above instead.

!!! warning "Use a trusted revision"

    The example uses a placeholder for PRisk's revision: replace it with an
    immutable, reviewed revision from the protected base that includes the
    report inputs you intend to use. Do not select a feature-branch revision
    or use `uses: ./` from the pull request being assessed. Older releases
    may not support all inputs shown here.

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

## Composite Action event and trust limits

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
not to other steps in the same job or to a candidate-controlled workflow
definition. Do not copy this `pull_request` example as a substitute for the
trusted default-branch workflow above. Keep untrusted build or test steps out
of any PRisk assessment job.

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

The composite Action also writes a short result to `$GITHUB_STEP_SUMMARY`.
Open the calling workflow's run in **Actions** to read that job summary. If
you uploaded the JSON snapshot, download it from the same run's **Artifacts**
section and inspect `coverage.gaps`, `report_gaps`, and `evidence` before
drawing conclusions. The in-repository workflow above has no artifact upload.
