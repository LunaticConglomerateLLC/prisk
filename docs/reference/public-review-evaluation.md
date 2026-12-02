# Public review activity study

This V4 study asks whether PRisk's **risk severity** and **review-load tier**
are associated with recorded, revision-linked human review activity on public
pull requests. It does **not** evaluate correctness, defects, merge readiness,
reviewer effort, or false-positive rates. An approval does not mean a change
was routine; an unreviewed PR does not mean it was safe. Verified priority
labels for false-positive calibration are a separate future study. The
earlier 30-case reviewer pilot (`study/methodology.md`) was not rated by
humans and must not be used as if it were observational evidence.

## Selection fixed before assessment

The trusted metadata sampler `scripts/v4_activity.py` uses GitHub API data
from five public licensed repositories: `pallets/click` and `django/django`
(BSD-3-Clause), and `tokio-rs/axum`, `tokio-rs/tokio`, and `eslint/eslint`
(MIT). Within PRs merged from **2026-01-01 through 2026-11-30**, it ranks
every unique PR number by SHA-256 of
`prisk-v4-public-review-activity-2026-v1/<owner/repo>/<number>` and retains
the first **150 per repository**, regardless of review or PRisk outcome.
It requires complete API search pages and public-license checks; sampling is
not stratified by size, author, risk, or review state. Search queries exceeding
GitHub's 1,000-result limit fail instead of silently truncating. A 50-PR
eligibility-only feasibility pass (10 per repository) found 34 provable
comparisons; the original planned 100 per repository increased to 150 **before
any PRisk outputs were inspected**. This adjustment is recorded in the
private project decision/task history. Do not substitute easier cases for
failed ones. The full sample must contain at least 400 pinned revisions from
at least five projects, or V4's evidence criterion remains unmet.

The completed fixed selection is recorded in `study/public-review-cases.json`:
750 selected, 537 pinned (444 with recorded independent human review activity
and 93 with unknown activity), and 213 explicit acquisition gaps. This meets
the **metadata** threshold independently of the assessments and results
reported below. No association can be inferred from sample counts alone.

For each sampled PR, the earliest submitted human review or inline review
comment **before merge** (excluding bots and the PR author) anchors a review
revision. Comments with different `original_commit_id` and `commit_id`,
partial history, invalid chronology, or multiple earliest revisions become
explicit acquisition gaps. If there is no recorded independent review, the
final head can be pinned for inventory, but its outcome stays **unknown**;
it is never a routine/negative example. The selected review SHA must be an
ancestor of the final head. To get a stable Git comparison, the collector
uses the merge-base of the final recorded base and the review SHA and proves
the comparison's ancestry. **That base is not guaranteed to be the PR's
contemporaneous base when the review was written.** Rebased/force-pushed or
unprovable histories remain gaps. A GitHub compare URL alone is not proof of
the original reviewed diff. General PR conversation comments do not carry a
revision ID and are not collected here; the anchored revision is therefore
**not proven to precede every form of human feedback**.

The sampler stores public PR URLs, licensed repo names, immutable 40-hex
comparisons, event counts and gap reasons, but no review bodies, reviewer
identities or candidate code. Missing individual records and incomplete history
become explicit per-case acquisition gaps. Transient transport, authentication,
proxy and API-quota failures instead stop the run; they are not sampled PR
outcomes. Reproduction requires authenticated `gh` and sufficient API budget:

```sh
python3 scripts/v4_activity.py --checkpoint-dir /private/study-checkpoints \
  > /private/public-review-cases.json
```

Keep the checkpoint directory outside the repository. The sampler writes each
completed case atomically to private checkpoints, then rechecks the full fixed
selection against GitHub before resuming; changed rankings or edited
checkpoints fail visibly. It prints a complete sample only after all 750 cases
have been considered and at least 400 are pinned. A failed shell redirect can
leave an empty private output file; do not publish it. The verified metadata
sample is versioned alongside results when acquisition succeeds.
Running this command again later can reveal changed GitHub history or deleted
revisions; compare the exact manifest SHA-256 before interpreting new runs.

## Bounded, trusted assessments

Supply private **no-checkout** Git object stores with both pinned commits for
each project, and a PRisk binary built from trusted source **outside every
sampled repository**. Fetch public Git objects only; never check out, build,
execute, install dependencies, or run hooks/scripts from the sampled changes.
For example, prepare one project with **full** bare Git objects, disabling
hooks, then fetch any pinned commits absent from its default branch:

```sh
git -c core.hooksPath=/dev/null clone --bare --single-branch --no-tags \
  https://github.com/pallets/click.git /private/objects/click.git
git -c core.hooksPath=/dev/null -C /private/objects/click.git fetch --no-tags \
  origin "${HEAD_SHA:?set to a pinned public head SHA}"
git -c core.hooksPath=/dev/null -C /private/objects/click.git fetch --no-tags \
  origin "${BASE_SHA:?set to its pinned public base SHA}"
```

Repeat for the other projects and missing pinned commits, using the exact
validated 40-hex SHAs in the public sample. Do not use partial blob filters
or fetch a changed branch name instead of the pinned SHA; unavailable objects
remain assessment gaps. The established offline intake constraints still
apply. Keep machine-specific paths, full assessment snapshots, errors and
private intermediate files outside the project. Example private map:

```json
{
  "pallets/click": "/private/objects/click.git",
  "django/django": "/private/objects/django.git",
  "tokio-rs/axum": "/private/objects/axum.git",
  "tokio-rs/tokio": "/private/objects/tokio.git",
  "eslint/eslint": "/private/objects/eslint.git"
}
```

Use the **actual** local paths in a private `repo-paths.json`. The planning
command splits pinned cases into manifests of 2–64 `observational` cases,
without mixing the historical development/holdout pilot. If a pinned object
cannot be fetched, its assessment becomes an explicit gap; it does not become
a zero-risk case. For each manifest, run the collector against a separately
built, trusted PRisk binary, writing a same-named result in the private
assessments directory. The collector can exit nonzero when individual cases
are unavailable; preserve the `incomplete` JSON and coverage reasons.

```sh
python3 -m scripts.v4_activity_report plan \
  --sample study/public-review-cases.json \
  --repos /private/repo-paths.json \
  --manifest-dir /private/study/manifests

python3 scripts/v4_corpus.py \
  --manifest /private/study/manifests/shard-000.json \
  --prisk-bin /private/trusted/prisk \
  > /private/study/assessments/shard-000.json
# Repeat the same command for every numbered manifest (including incomplete ones).

python3 -m scripts.v4_activity_report report \
  --sample study/public-review-cases.json \
  --manifest-dir /private/study/manifests \
  --assessment-dir /private/study/assessments \
  > /private/study/observed-summary.json
```

The reporter binds each result to the original manifest's SHA-256 and exact
case IDs, revisions and complete shard count; it rejects mismatched or
duplicated results. It requires snapshot schema `0.4.0`, matching SHAs,
explicit native and external coverage, and a measured native change-size
baseline on the **same assessed cases**. Missing size measurements are
excluded from both PRisk and baseline tables and counted separately. Missing
external reports remain gaps rather than a passing scan. No PR contents are
executed or treated as instructions by the sampler or reporter.

Use complete Git object stores, not blob-filtered clones: in a pre-result
smoke check a filtered clone returned zero measured lines and nine native
`parse_failure` gaps for a comparison whose full Git objects yielded 208
measured lines. The reporter excludes assessments with native `parse_failure`,
`timeout`, `size_exceeded`, `file_count_exceeded`, or an unrecognized gap reason
from **both** PRisk and size-baseline outcome denominators, and counts these
excluded assessments separately. It still reports `unsupported`, `binary`,
and `symlink` coverage gaps; those can retain a measured native size. This
fail-closed measurement rule was recorded before the full cohort was acquired
or aggregate outcomes computed. Never interpret `assessed` alone as fully
measured or an absent report as no risk.

## What the tables measure

The two descriptive outcomes are (1) at least one `CHANGES_REQUESTED` review
and (2) at least one inline review comment **on the selected revision before
merge**. The first event itself anchors the revision; later activity on other
commits is not attributed to it. `APPROVED` and `COMMENTED` are retained in the
public sample metadata as activity context, **not** as verified routine or
priority-negative labels.
Only cases with recorded independent human submitted/inline review and a
complete paired size measurement **without incomplete native coverage** enter
these outcome denominators. Unreviewed, ambiguous-history, unassessed and
incompletely measured cases have their own explicit counts.

Tables show outcome counts and Wilson 95% descriptive intervals by project
and pooled, separately for native risk (`none`/`low`/`medium`/`high`), review
load (including `very_large`), and a preregistered size baseline of measured
changed-lines: `0–24`, `25–74`, `75–199`, `200+`. Each comparison uses the
same eligible cases, and zero denominators render `null`, not zero. Coverage
includes acquisition, assessment, native/report gaps and missing size.
These intervals do not account for project clustering, codebase differences,
reviewer selection, or the bias of studying merged PRs only. None of the
categories is a tuned decision threshold; the study makes no sensitivity,
specificity, defect or false-positive claim. Approval, no recorded review,
and missing data are not evidence of a safe change.

## Observed activity in the fixed cohort (2026-12-02)

The nine private, no-checkout assessment shards matched all **537** pinned
comparisons to their recorded Git SHAs. All 537 yielded PRisk snapshots;
there were no unavailable commit objects or assessment failures. Of these,
**444** have recorded independent human review activity on the selected
revision and a paired native changed-lines measurement. The remaining 93
have unknown review activity and do **not** enter the outcome denominators.
One snapshot lacked a native size measurement; that case had unknown review
activity and was excluded from both matched signals. No case had an unreliable
native-content gap requiring exclusion under the preregistered rule.

Each cell below shows the observed event count / paired denominator, the
observed percentage, and its Wilson 95% descriptive interval. These are
**not** false-positive rates, probabilities that a change needs review, or
population confidence intervals; the sampled PRs are merged, reviewed cases
are selected, and events within projects are not independent.

| Project | Selected | Pinned | Paired n | Change requests (Wilson 95%) | Inline comments (Wilson 95%) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `django/django` | 150 | 65 | 62 | 0/62 (0.0%; 0.0–5.8%) | 1/62 (1.6%; 0.3–8.6%) |
| `eslint/eslint` | 150 | 124 | 122 | 2/122 (1.6%; 0.5–5.8%) | 24/122 (19.7%; 13.6–27.6%) |
| `pallets/click` | 150 | 113 | 26 | 0/26 (0.0%; 0.0–12.9%) | 0/26 (0.0%; 0.0–12.9%) |
| `tokio-rs/axum` | 150 | 129 | 128 | 3/128 (2.3%; 0.8–6.7%) | 13/128 (10.2%; 6.0–16.6%) |
| `tokio-rs/tokio` | 150 | 106 | 106 | 0/106 (0.0%; 0.0–3.5%) | 26/106 (24.5%; 17.3–33.5%) |
| **Pooled** | **750** | **537** | **444** | **5/444 (1.1%; 0.5–2.6%)** | **64/444 (14.4%; 11.5–18.0%)** |

The pooled, **same-case** stratifications expose both PRisk dimensions and
the measured native-size baseline separately. Each row retains its own
denominator and Wilson interval; a larger percentage is not a validated
priority label or a calibrated threshold.

| Native risk tier | Paired n | Change requests (Wilson 95%) | Inline comments (Wilson 95%) |
| --- | ---: | ---: | ---: |
| `none` | 54 | 0/54 (0.0%; 0.0–6.6%) | 9/54 (16.7%; 9.0–28.7%) |
| `low` | 114 | 3/114 (2.6%; 0.9–7.5%) | 31/114 (27.2%; 19.9–36.0%) |
| `medium` | 79 | 1/79 (1.3%; 0.2–6.8%) | 9/79 (11.4%; 6.1–20.3%) |
| `high` | 197 | 1/197 (0.5%; 0.1–2.8%) | 15/197 (7.6%; 4.7–12.2%) |

| Review-load tier | Paired n | Change requests (Wilson 95%) | Inline comments (Wilson 95%) |
| --- | ---: | ---: | ---: |
| `trivial` | 169 | 0/169 (0.0%; 0.0–2.2%) | 14/169 (8.3%; 5.0–13.4%) |
| `small` | 128 | 2/128 (1.6%; 0.4–5.5%) | 10/128 (7.8%; 4.3–13.8%) |
| `medium` | 108 | 3/108 (2.8%; 0.9–7.9%) | 26/108 (24.1%; 17.0–32.9%) |
| `large` | 27 | 0/27 (0.0%; 0.0–12.5%) | 12/27 (44.4%; 27.6–62.7%) |
| `very_large` | 12 | 0/12 (0.0%; 0.0–24.2%) | 2/12 (16.7%; 4.7–44.8%) |

| Changed lines | Paired n | Change requests (Wilson 95%) | Inline comments (Wilson 95%) |
| --- | ---: | ---: | ---: |
| `0–24` | 260 | 0/260 (0.0%; 0.0–1.5%) | 20/260 (7.7%; 5.0–11.6%) |
| `25–74` | 109 | 4/109 (3.7%; 1.4–9.1%) | 24/109 (22.0%; 15.3–30.7%) |
| `75–199` | 41 | 1/41 (2.4%; 0.4–12.6%) | 7/41 (17.1%; 8.5–31.3%) |
| `200+` | 34 | 0/34 (0.0%; 0.0–10.2%) | 13/34 (38.2%; 23.9–55.0%) |

**Coverage is the dominant limitation:** 536/537 assessed cases had native
coverage gaps, comprising 2,133 `unsupported` file entries. All 537 had an
external-report gap (`not_provided`). Although these native gaps retain a
measured changed-lines baseline, PRisk's risk/readiness analysis is partial;
`none` and missing reports must **never** be read as no risk. The initial
metadata selection also had 213 explicit gaps (126 unverifiable ancestries,
54 ambiguous review revisions, 33 invalid chronologies). Only **five**
revision-linked change requests were observed, too few to distinguish risk
tiers or to justify a threshold. Project mix, review culture, and partial
analysis can confound the differing inline-comment percentages. This study
does not validate risk calibration or claim that higher risk predicts a
reviewer's action.

The complete [machine-readable aggregate](public-review-observed-results.json)
includes all per-project risk, load, and size strata, their denominators,
Wilson intervals, zero-denominator nulls, and explicit coverage gaps. Its
`sample_sha256` is the canonical, sorted-key JSON digest
`8e3ad4348599c2d55d340bd62a6c2dc1786de58d7562f22203d719dc8158d201`;
the committed source file's raw-byte SHA-256 differs because of formatting.
Private assessment snapshots, Git stores, and paths were **not** published.
