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
assessment. It is not a PR check or merge recommendation. By default it is
not a PR comment. The in-repository workflow does not upload a JSON artifact.

### Optional PR assessment comment

If enabled by the repository, PRisk posts one bot comment with the compared
base and head SHAs, four separate dimensions, gap counts, up to three
priorities and a link to the Actions run. Later assessments update that
comment. It is not an approval, a test result or a complete evidence listing.
Check its SHAs against the current PR and open the Actions run for context.
An old comment may remain until the next review run, which can replace stale
results with an unavailable notice.

### Optional PR assessment labels

You may also see these labels if the repository has enabled them:

| Reserved label | Meaning when set by an assessment |
| --- | --- |
| `prisk:risk-medium` | Medium native risk severity |
| `prisk:risk-high` | High native risk severity |
| `prisk:analysis-gap` | At least one native coverage or external-report gap |

Missing external reports are a report gap (`not_provided`), so the gap label
can appear even when no scanner ran. Labels are not stamped with a revision.
No label means neither low risk nor complete coverage, and none of these
labels says a PR is safe to merge. Compare the SHAs in the Actions run before
using a label. Outdated labels are reconciled on the next review run, not
necessarily as soon as the PR or base branch changes.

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

## Use the composite Action in another repository

PRisk also provides a composite Action for repositories that already have a
**trusted** review workflow. It cannot protect the workflow that calls it.
GitHub may load a `pull_request` workflow file from the PR's merge commit,
where the author can change its steps. Copying a `pull_request` YAML snippet
into this guide would not make that workflow safe. The in-repository workflow
above runs from the protected default branch instead.

If you administer a separate repository, review its calling workflow before
using the [Action inputs](https://github.com/LunaticConglomerateLLC/prisk/blob/main/action.yml):

- Run only workflow code you trust, with `contents: read` and no candidate
  code execution in the assessment job. The composite Action cannot set its
  caller's permissions or prevent other steps from executing the PR.
- Load PRisk from an immutable, reviewed release revision, never `uses: ./`
  from the PR checkout. Supply the actual PR base and head SHAs, not an
  ambiguous default merge ref. Fetch enough Git history for a merge base.
- Do not use `pull_request_target` for this assessment. The composite Action
  rejects that event. A plain `pull_request` trigger alone does not establish
  that its workflow definition is trusted.

If those conditions cannot be guaranteed, use the
[CLI walkthrough](../getting-started/usage.md#assess-a-pull-request) from
trusted code instead of installing an unsafe calling workflow.

## Supplying optional external reports

The optional `sarif-reports`, `lcov-reports` and `junit-reports` inputs accept
explicit file paths, one per line, in a trusted calling workflow. Leave out
formats you do not have. A missing file produces a report gap; no report means
external status is unknown. Reports are untrusted data, never executed, and
their Git revision and completeness are **not verified**. Do not build, test,
or run the PR branch in the PRisk assessment job to generate them. See the
[CLI profiles](../getting-started/usage.md#optional-external-reports) and
[snapshot fields](../reference/assessment-snapshot.md#external-reports).

On `pull_request` events, the composite Action can use the caller's read-only
token to check the protected base. It applies base policy only when the
branch and its exact SHA are verified; otherwise the result includes a
policy gap. It writes a short result to the calling workflow's Actions run
summary and returns `snapshot-path`, an absolute JSON file path in the
runner's temporary directory. If you want to keep that JSON, upload it in
the same job with an Action revision you have reviewed. The file is not
uploaded automatically; runner temporary files are removed when the job ends.
