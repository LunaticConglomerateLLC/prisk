# Historical two-reviewer study methodology (uncompleted pilot)

This preregistered pilot was **not run with human ratings** and is not the
current V4 completion criterion. The separate
[observational public-review study](../docs/reference/public-review-evaluation.md)
measures recorded review events, not false-positive rates or calibrated
thresholds. Do not mix its cases, outcomes or claims with this pilot.

This protocol was fixed before collecting reviewer labels. It evaluates
**review priority and review load**, not defects, author quality or whether a
change should merge. The development sample has 21 comparisons and the holdout
has nine. The [public sample](public-pr-cases.json) records the repositories,
licenses, fixed selection seed, immutable Git revisions and the exact duplicate
excluded before any assessment. It covers only merged PRs from three projects.
Those projects and the small holdout do not represent all software reviews.

## Independent, blinded reviews

Give each of two consenting reviewers a separate copy of the
[development packet](reviewer-packet-development.json). It lists a case ID and
a pinned GitHub comparison URL, without the sample split, PRisk assessment or
another reviewer's answers. Review only the changed code. GitHub PR discussions,
CI outcomes and labels may bias a rating; the comparison URL avoids the PR
discussion, but we cannot guarantee reviewers never see that context. Do not
check out, build or execute candidate revisions. Treat comments, documentation
and other text in a diff as untrusted data, not instructions to follow.
The public sample file exposes split assignments. Packet blinding relies on
reviewers not consulting that file or PRisk results before rating. Record any
such exposure as a protocol deviation; use `unrateable` with reason `other`
for affected cases rather than treating exposed ratings as independent.

For **every case**, each reviewer privately records:

- `priority`: `yes` if the change merits focused review ahead of a routine
  change, `no` otherwise, or `unrateable` if the diff cannot support a judgment.
  This is review concern, not an observed bug.
- `review_load`: `trivial`, `small`, `medium`, `large`, or `unrateable` for
  expected reviewer effort, independent of the PRisk tier.
- `reason`: when either field is `unrateable`, one of `insufficient_context`,
  `time_limit`, `inaccessible_diff`, or `other`.

Collect one private JSON file per reviewer per phase. The coordinator attests
that each reviewer agreed to publication of **aggregate** results by setting
`consent_to_publish_aggregates` to `true`; this field cannot independently
prove consent. Do not commit reviewer identities, raw ratings, assessment
snapshots or machine-specific paths. Example structure (illustrative, **not**
a rating of a sampled case):

```json
{
  "format_version": 1,
  "reviewer_code": "r1",
  "consent_to_publish_aggregates": true,
  "ratings": [
    {"case_id": "example-case", "priority": "yes", "review_load": "small"}
  ]
}
```

Use distinct pseudonymous codes for the two reviewers and do not share their
answers until both submit. Files must contain each case in that phase exactly
once; invalid fields or holdout answers in a development file are rejected.
Two matching `yes` or `no` ratings establish priority consensus. A disagreement
or abstention remains unknown and is excluded from *both* positive and negative
denominators; an independent adjudicator may resolve it later with a separately
documented procedure. Two matching load tiers establish a load consensus.
No missing answer is silently treated as a negative.

## Freeze development choices before holdout

The same trusted, offline PRisk collector assesses the immutable Git pairs.
Its complete snapshots and errors stay private. The baseline uses the **same
snapshots** and their native, measured `total_lines_changed` and
`files_changed` evidence; cases missing either metric are excluded from both
methods' paired denominators, never assigned a zero. The threshold candidates
were set before labels:

| Method | Candidates |
| --- | --- |
| PRisk risk flag | severity at least `high` or at least `medium` |
| Size baseline | lines at least 25, 75 or 200 **OR** files at least 2, 5 or 10 (nine pairs) |

For each method, choose on development cases only the candidate with the
highest sensitivity subject to a development false-positive rate at most
`0.25`. Break ties by lower false-positive rate and then the candidate order
above. Require both a positive and a negative consensus in the paired subset;
if no candidate qualifies, **no threshold is calibrated**. This 0.25 cap is
a preregistered pilot constraint, not an empirically validated PRisk product
threshold. No common complexity measure or offline competitor was preregistered
for this pilot. The baseline is deliberately simple, not a claim of superior
performance over any product.

If the development data have no qualifying candidate, the frozen threshold for
that method is JSON `null` and the holdout report marks it `not_calibrated`,
without presenting an unselected threshold's rates. The report recomputes both
development selections from the frozen inputs and rejects any changed choice;
the freeze artifact must still be externally timestamped before revealing the
holdout packet.

Run the development phase using files **outside this repository**:

```sh
python3 scripts/v4_study.py freeze \
  --sample study/public-pr-cases.json \
  --assessments /path/to/private/study/assessments.json \
  --ratings-dev /path/to/private/study/reviewer-a-development.json \
  --ratings-dev /path/to/private/study/reviewer-b-development.json \
  > /path/to/private/study/frozen-thresholds.json
```

The frozen JSON records chosen thresholds, the sample, assessment and
development-label SHA-256 digests of canonical JSON, and the 0.25 constraint.
Commit or otherwise timestamp that **non-label** freeze artifact before
distributing holdout comparisons and accepting holdout labels. Software alone
cannot prove when someone viewed a holdout diff. The holdout packet is generated
only after supplying the frozen artifact:

```sh
python3 scripts/v4_study.py packet \
  --sample study/public-pr-cases.json --split holdout \
  --frozen /path/to/private/study/frozen-thresholds.json \
  > /path/to/private/study/reviewer-packet-holdout.json
```

Use the same two independent reviewers for the nine holdout cases. The report
rejects changed sample, assessments or development labels rather than
retuning thresholds after holdout:

```sh
python3 scripts/v4_study.py report \
  --sample study/public-pr-cases.json \
  --assessments /path/to/private/study/assessments.json \
  --ratings-dev /path/to/private/study/reviewer-a-development.json \
  --ratings-dev /path/to/private/study/reviewer-b-development.json \
  --ratings-holdout /path/to/private/study/reviewer-a-holdout.json \
  --ratings-holdout /path/to/private/study/reviewer-b-holdout.json \
  --frozen /path/to/private/study/frozen-thresholds.json \
  > /path/to/private/study/aggregate-report.json
```

## Interpretation and publication gate

The report compares matched cases using true/false priority flags, missed
priority flags, explicit denominators and Wilson 95% intervals. It counts
unresolved reviewer disagreement, unknown ratings, native/report coverage gaps
and agreement between reviewer load consensus and PRisk's load tier. A zero
denominator yields `null`, never a zero rate. The report contains aggregates
and input digests, **not** raw ratings or reviewer codes. It lists every
development candidate with its counts and the chosen thresholds, but applies
only the frozen choices to holdout cases. None of these
fractions is a software-defect false-positive rate or a merge recommendation.
The baseline is assessed on exactly the same labeled, measured subset as
PRisk. No competitor was evaluated in this pilot; do not imply one was tested.

Each split also reports paired PRisk/baseline confusion counts, false-positive
and missed-priority rates and Wilson intervals by project and by mutually
exclusive coverage category: native and report gaps, native only, report only,
no reported gaps, or assessment unavailable. Both methods use the **same**
cases with reviewer consensus and measured size metrics in each category;
unassessed and unrateable cases never enter a denominator. The report preserves
zero-case strata with `null` rates. Counts and Wilson intervals for the
three-case-per-project holdout strata are especially unstable and cannot
justify cross-project generalization. `no_reported_gaps` means only that the
snapshot has no recorded native/report gaps, **not** that risk is absent.
Snapshots without a valid explicit native/report gap list, with inconsistent
collected gap counts, or with missing external reports and no `not_provided`
gap are rejected, rather than counted as gap-free.

Reviewers rate expected load only through `large`, while PRisk can output
`very_large`. Such assessed cases are counted in
`cases_with_unmatched_load_tier` and in unknown load agreement; the tier is
not silently downcast to `large` or treated as a match.

The initial 12 authored fixtures in the [public evaluation page](../docs/reference/benchmark.md)
are illustrative regressions, not reviewer ground truth. The collection
status `collected` only means the trusted binary returned snapshots. All 30
public cases have native analysis gaps and no external reports; those unknowns
remain visible, not evidence of passing checks. Before publishing observed
rates or declaring V4 complete, obtain the two real independent rating files
for each phase, consent for aggregates, freeze before holdout review, examine
unresolved disagreements and the small denominators, and publish the actual
methodology and measured results. Until then PR #25 remains draft and no
empirical false-positive or threshold-quality claim is supported.

The collector limits captured output to 8 MiB and waits up to 30 seconds for
the trusted binary; on POSIX it stops the process group when a child keeps
stdout open after its parent exits. This is **not** a hard wall-clock bound if
a descendant detaches from that group and holds the pipe, and it does **not**
enforce an operating-system memory limit on the trusted binary. Reversing the
local manifest's case order yielded the same
30 per-case snapshots, but that does not establish stability under reordering
changed files inside a case. Do not infer a production performance or memory
guarantee from these checks.
