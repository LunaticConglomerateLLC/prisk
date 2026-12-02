# Historical public PR pilot and observational V4 study

The 30-case two-reviewer pilot below is **not the current V4 completion gate**.
Independent ratings could not be arranged, so its snapshots and blinded packet
do not establish false-positive rates or calibrated thresholds. V4 instead
studies [recorded public review activity](../docs/reference/public-review-evaluation.md)
on a separately sampled, larger set of revisions linked to the earliest
recorded eligible human review or inline comment. Earlier general PR
conversation is not checked, so this is not proof of no prior feedback.
Verified priority-label calibration remains future work. Never use the final
heads in this historical pilot as if they were review-anchored revisions.

## Current public-review metadata cohort

[`public-review-cases.json`](public-review-cases.json) is the completed fixed
selection of **750 merged PRs**, 150 from each of five licensed public
repositories, obtained before calculating any PRisk outcome associations.
It pins **537** Git comparisons, including **444** with a recorded independent
human review or inline comment on the selected revision. The other 93 pinned
cases have **unknown** review activity, not routine/negative labels. The
remaining 213 cases are explicit metadata gaps: 126 unverifiable revision
ancestries, 54 ambiguous review revisions, and 33 invalid review chronologies.

| Repository | Pinned | Metadata gaps |
| --- | ---: | ---: |
| `pallets/click` | 113 | 37 |
| `django/django` | 65 | 85 |
| `tokio-rs/axum` | 129 | 21 |
| `tokio-rs/tokio` | 106 | 44 |
| `eslint/eslint` | 124 | 26 |

SHA-256 of the committed JSON bytes:
`1b166f4f06245e00450f42611e8a850ab3b251a85fddb9f4e7a94b99da0ebda4`.
The [public review protocol](../docs/reference/public-review-evaluation.md)
defines the selection and limits. These cohort counts alone are **not measured
accuracy or associations**. Git object intake and trusted offline assessments
were conducted separately; their descriptive results follow. No false-positive
rate or clean-label claim is justified.

[`public-review-observed-results.json`](public-review-observed-results.json)
contains the completed, matched **descriptive** study: all 537 pinned
comparisons were assessed without candidate checkout/execution, and 444 had
both revision-linked independent human review activity and a usable native
changed-lines baseline. Five of those 444 recorded `CHANGES_REQUESTED`;
64 recorded inline comments. None of the 93 cases with unknown review activity
were treated as negative. The report retains the 213 acquisition gaps and
counts **536/537** cases with native `unsupported` coverage gaps and **537/537**
with missing external reports; one case lacked a measured native size. These
are observational review events, **not** verified priority ratings, reviewer
effort, false-positive rates, or threshold justification. See the
[published tables and limitations](../docs/reference/public-review-evaluation.md#observed-activity-in-the-fixed-cohort-2026-12-02).
The report's `sample_sha256` hashes canonical sorted-key JSON; the sample
file SHA-256 above hashes its actual formatted bytes.

## Uncompleted historical reviewer pilot

`public-pr-cases.json` holds **metadata only** for a frozen sample of public
pull requests. It contains no checked-out source, reviewer identities, ratings,
assessment snapshots, or results. The sample is not a claim that PRisk has
been calibrated or that its false-positive rate is known.

The [development reviewer packet](reviewer-packet-development.json) lists
21 pinned code comparisons without PRisk outputs or split labels. Give each
reviewer that packet separately and use the
[preregistered study methodology](methodology.md) to collect independent
ratings. The nine holdout comparisons are withheld from the reviewer packet
until the development thresholds have been frozen.

Selection was specified before PRisk assessed the cases: among PRs merged
between 2026-01-01 and 2026-11-30 in the three listed public repositories,
`scripts/v4_public_cases.py` ranks PR numbers by a SHA-256 digest of a fixed
seed, repository, and PR number. It selects ten per repository, then assigns
seven development and three holdout cases with a separate digest. The script
skips an exact duplicate base/head comparison before assessing any case and
tries the next PR in the fixed rank order. The excluded PR numbers are recorded
in the metadata; this prevents the same change appearing in both study splits.
The script rejects partial search results, changed licensing, or missing
immutable base and head commit IDs instead of silently substituting a case.
Its output can be reproduced with a trusted GitHub CLI:

```sh
python3 scripts/v4_public_cases.py > study/public-pr-cases.json
```

The metadata collector checks a 4 MiB response limit **after** the trusted
GitHub CLI has captured a response in memory. That limit rejects oversized
data for the study but is not an operating-system memory limit on the CLI.

The three repositories were chosen for Rust, Python and JavaScript coverage
and their public MIT or BSD-3-Clause licenses. This is a fixed sample of
**merged PRs in those three projects**, not a random sample of all software
changes. PRs from other languages, unmerged changes and unavailable revisions
are outside its scope. The selection does not use PRisk findings, reviewer
ratings, authors or historical reverts as labels. It does not stratify by
diff size; report the observed mix and any unassessable cases rather than
substituting easier examples. Some PRs were created earlier than the merge
window. The public metadata is safe to share; keep cloned repositories,
machine-specific paths, ratings and snapshots outside this repository until
the reviewers' consent and publication terms are confirmed.

During pre-assessment availability checks, `ljharb/qs` PR #568 proved to have
the same base and head commits as PR #567. The fixed selection rule excluded
#568 and chose the next hash-ranked PR, #433. This was done before any PRisk
assessment; the excluded number is retained in `public-pr-cases.json`.
On 2026-12-01, all 30 selected head refs matched their recorded SHAs, all
30 base objects were available, and a trusted PRisk binary collected 30
snapshots from no-checkout clones. Those snapshots contain analysis gaps;
neither their contents nor any accuracy claims are part of this metadata file.
Reversing the case order in the local manifest produced identical per-case
snapshots; the manifest digest differed, as expected. This checks corpus
collection order, not file-order stability inside the engine.

Before a case can be assessed, fetch its pinned Git objects into an isolated
repository **without checking out or running candidate files**. Confirm that
`refs/pull/<number>/head` still resolves to its recorded `head_sha`, and that
its `base_sha` is available. If either is missing or changed, record a gap.
See [evaluation intake](../docs/project/evaluation-intake.md) for the offline
collector. Do not select substitute cases after seeing PRisk output.

If the historical pilot is resumed as a separate study, at least two
independent reviewers must rate each case without access to the PRisk
assessment. Provide ratings only after collection and consent. The uncollected
ratings cannot be inferred from GitHub approvals or an absence of comments.
