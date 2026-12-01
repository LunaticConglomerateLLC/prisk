# Public PR sample for V4

`public-pr-cases.json` holds **metadata only** for a frozen sample of public
pull requests. It contains no checked-out source, reviewer identities, ratings,
assessment snapshots, or results. The sample is not a claim that PRisk has
been calibrated or that its false-positive rate is known.

Selection was specified before PRisk assessed the cases: among PRs merged
between 2026-01-01 and 2026-11-30 in the three listed public repositories,
`scripts/v4_public_cases.py` ranks PR numbers by a SHA-256 digest of a fixed
seed, repository, and PR number. It selects ten per repository, then assigns
seven development and three holdout cases with a separate digest. The script
rejects partial search results, changed licensing, or missing immutable base
and head commit IDs instead of replacing a selected case. Its output can be
reproduced with a trusted GitHub CLI:

```sh
python3 scripts/v4_public_cases.py > study/public-pr-cases.json
```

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

Before a case can be assessed, fetch its pinned Git objects into an isolated
repository **without checking out or running candidate files**. Confirm that
`refs/pull/<number>/head` still resolves to its recorded `head_sha`, and that
its `base_sha` is available. If either is missing or changed, record a gap.
See [evaluation intake](../docs/project/evaluation-intake.md) for the offline
collector. Do not select substitute cases after seeing PRisk output.

At least two independent reviewers must rate each case without access to the
PRisk assessment. Provide the ratings to the evaluation tool only after
collection and consent. The review study, same-case baselines, development-only
threshold choice, held-out rates, uncertainty and coverage limitations must
all be reported before the V4 milestone can be considered complete.
