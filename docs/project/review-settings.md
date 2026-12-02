# Repository review settings

This is a maintainer guide. The public manual explains how to read an
assessment; the settings below belong to the protected repository and must
never be read from a pull request or an imported report.

## Optional comment

Set the repository Actions variable `PRISK_PR_COMMENT_ENABLED` to the exact
string `true` to enable one bounded, revision-bound bot comment per PR. Any
other value, including an unset variable, leaves comments off. The separate
publisher job gets `pull-requests: write` only when needed to post a comment
or clear a previously managed one. The assessment job remains read-only and
never checks out candidate content.

The publisher edits only its own marked comment. On a failed or stale run, it
replaces the prior result with an unavailable notice. An API error fails the
workflow visibly and may leave an older comment until a successful retry.
Changing a repository variable does not start a review. After turning the
switch off, manually run **Actions → PRisk review → Run workflow** with the PR
number for each open PR that has a managed comment, so the next run removes
it. PR comments are not approvals or merge recommendations.

## Optional labels

Set `PRISK_PR_LABELS_ENABLED` to the exact string `true` to enable labels
independently of the comment setting. Create these three labels once in the
repository under **Issues → Labels** before enabling the setting:

| Reserved label | Applied for |
| --- | --- |
| `prisk:risk-medium` | Medium native risk severity |
| `prisk:risk-high` | High native risk severity |
| `prisk:analysis-gap` | At least one native coverage or external-report gap |

No report supplied produces a `not_provided` report gap. No label implies
neither low risk nor complete coverage, and labels are not revision-stamped.
The publisher changes only these reserved labels, leaving human and unrelated
labels alone. It does not create labels or request permission to manage label
definitions. The next review run removes outdated labels when the PR head or
base changes, an assessment fails, or the switch is disabled. To clear them
after disabling the switch, manually run the workflow for each affected open
PR. If an API request fails, old labels may remain until a successful retry.

Only the bounded Actions summary is shown by default. Keep the workflow
defined on the protected default branch; do not run a calling workflow
supplied by a candidate pull request. Read
[`docs/security/threat-model.md`](../security/threat-model.md) for the trust
boundary and [`docs/examples/github-action.md`](../examples/github-action.md)
for the reviewer-facing explanation.
