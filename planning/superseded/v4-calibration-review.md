# Review: does the v4 calibration work help?

Read-only review. Date: 2026-12-11. Branch checked out: `feat/v4-review-calibration`
(local `ba81fe3`; `origin/feat/v4-review-calibration` is 12 commits ahead at `c4ed199`;
`main` already holds the same study files). Confidence tags: **[V]** verified by me
against files or by re-running, **[D]** derived by me from published aggregates,
**[C]** claimed by the repo and not independently checkable, **[H]** hypothesis.

## 1. Verdict

1. The branch has **no calibration data**. It has a sampling design, tooling, and (on
   origin/main) an *observational* dataset. Nothing carries a human priority or defect
   label. The repo says this itself (`study/methodology.md`: "no empirical
   false-positive or threshold-quality claim is supported"). [V]
2. The observational study is honest and reproducible, but the result does **not**
   support PRisk's risk tier. By my reanalysis, higher native risk tier is associated
   with *less* recorded review activity, not more. [D]
3. The review-load tier performs the same as a plain changed-lines count. The study
   shows no value added over the baseline. [D]
4. The work does help in one way: it is a working, fail-closed evaluation harness and
   an unflattering result that was published rather than hidden. It does not yet help
   as evidence that PRisk's scoring works.

## 2. What exists, by location

| Location | Contents | Calibration data? |
| --- | --- | --- |
| Local HEAD `ba81fe3` | `study/public-pr-cases.json` (30 PRs, 3 repos, 21 dev / 9 holdout), `study/reviewer-packet-development.json`, `scripts/v4_study.py`, `v4_corpus.py`, `v4_public_cases.py`, tests | No. Metadata only. No ratings, no snapshots, no thresholds. |
| `origin/feat/v4-review-calibration`, `main` | Adds `study/public-review-cases.json` (750 selected, 537 pinned), `study/public-review-observed-results.json` (byte-identical to main's), `docs/reference/public-review-evaluation.md`, `scripts/v4_activity.py`, `v4_activity_report.py` | Proxy outcomes only (see 3.2). |
| Filesystem | No reviewer rating files, `frozen-thresholds.json` or `assessments.json` found in the repo. A whole-disk search timed out and was aborted, so absence outside the repo is unproven. | None found |

Two studies exist and must not be conflated:

- **Pilot (30 cases)**: preregistered design for two independent human reviewers,
  development-only threshold freeze (FPR cap 0.25), then 9-case holdout. No
  reviewer has rated anything. **Never executed.** [V: methodology.md; no rating files]
- **Observational study (750 selected / 444 analysed)**: replaces the human labels
  with recorded GitHub review activity. This is the only data that exists.

## 3. Methodology

### 3.1 Sampling (observational study)
- Five public repos: click, django (BSD-3), axum, tokio, eslint (MIT). Merged
  2026-01-01..2026-11-30. Rank by SHA-256 of `seed/repo/number`, take 150 each.
  Not stratified. [V: `docs/reference/public-review-evaluation.md`]
- Planned 100/repo was raised to 150 after a feasibility pass, "before any PRisk
  outputs were inspected". The record of this lives in the private backlog. [C]
- Git history is consistent with the order: sample metadata commit `d8cee6a`
  precedes results commit `b6cca61`. [V]

### 3.2 Outcome definitions (proxies, not labels)
- Anchor revision = first non-bot, non-author submitted review or inline comment
  before merge. Cases with ambiguous, partial, or non-chronological history become
  gaps.
- Outcome A: at least one `CHANGES_REQUESTED`. Outcome B: at least one inline comment
  on the anchored revision.
- A PR with no recorded review is *unknown*, never negative. Fail-closed exclusion of
  assessments with `parse_failure`, `timeout`, `size_exceeded` etc.
- Baseline: measured changed lines in four buckets, on the same cases. Intervals:
  Wilson 95%.

### 3.3 Trust and safety of the pipeline
Private no-checkout bare repos, trusted binary outside the sampled repos, no execution
of candidate code. This matches the repo's invariant 2. [C for the run, V for the design text]

## 4. The data

Counts recomputed from `study/public-review-cases.json`:

| Stage | n |
| --- | ---: |
| Selected | 750 |
| Acquisition gaps (126 unverified ancestry, 54 ambiguous revision, 33 invalid chronology) | 213 |
| Pinned | 537 |
| Pinned with recorded independent human review (= analysed) | 444 |
| Pinned, no recorded review (unknown) | 93 |
| Analysed with an inline comment | 64 |
| Analysed with a change request | 5 |

[V] recounted from case-level records. All of these match the published aggregate.
`sample_sha256` `8e3ad434…201` reproduces from the sample file using
`json.dumps(..., sort_keys=True, separators=(",", ":"))`. [V]

Imbalance worth knowing: `pallets/click` has only 26 analysed of 150 selected (87 of
113 pinned have no recorded review). `django` has 62 of 150. `axum`, `tokio`, `eslint`
supply 356 of 444 (80%). [V]

Coverage: 536 of 537 assessments have native `unsupported` gaps (2,133 file entries);
all 537 lack external reports. [C: from the repo's private snapshots, not published]

## 5. Findings

### 5.1 Repo-reported pooled results (inline-comment outcome)

| Tier | n | Inline comments | CR |
| --- | ---: | ---: | ---: |
| risk none | 54 | 9 (16.7%) | 0 |
| risk low | 114 | 31 (27.2%) | 3 |
| risk medium | 79 | 9 (11.4%) | 1 |
| risk high | 197 | 15 (7.6%) | 1 |
| load trivial / small / medium / large / very_large | 169 / 128 / 108 / 27 / 12 | 8.3% / 7.8% / 24.1% / 44.4% / 16.7% | 0/2/3/0/0 |
| lines 0-24 / 25-74 / 75-199 / 200+ | 260 / 109 / 41 / 34 | 7.7% / 22.0% / 17.1% / 38.2% | 0/4/1/0 |

### 5.2 My reanalysis of those aggregates [D]
Computed from the published stratum counts (tie-aware AUC of tier vs inline comment;
bootstrap over cases, 4,000 resamples; Cochran-Armitage trend). Not in the repo.

| Signal | AUC (95% bootstrap) | Trend |
| --- | --- | --- |
| PRisk risk tier | **0.357** (0.289-0.425) | z = -3.77, p = 0.0002, *negative* |
| PRisk review-load tier | 0.678 (0.603-0.749) | z = +4.86 |
| Changed-lines baseline | 0.673 (0.605-0.740) | z = +5.04 |

Within-repo pooled AUCs (pairs formed only inside a project, to remove project mix):
risk 0.373, load 0.682, lines 0.682. The risk inversion survives. Per repo, risk AUC is
0.27 (eslint), 0.41 (tokio), 0.46 (django), 0.47 (axum); click is undefined (1 non-high
case).

Reading:
- **Risk tier is inversely associated with the proxy.** The "high" tier is the largest
  (197 of 444, 44%), and has the lowest inline-comment rate (7.6%). A signal that flags
  44% of changes and points the wrong way is not a useful review-priority signal on
  this proxy.
- **Load tier ≈ line count.** AUC difference 0.005, intervals overlap almost entirely.
  The tier adds no demonstrated information over size. Its buckets are even
  non-monotone at the top (very_large 16.7%, n=12).
- **Change requests (5 events) cannot discriminate anything.** The repo says so too.

Limits of my own numbers: strata only, so no adjustment for size, project or coverage
jointly; bootstrap ignores project clustering; AUC of a 4-level score is coarse.
Per-case snapshots are private, so I could not fit a joint model.

### 5.3 Why risk might invert [H]
Not tested. Candidates: (a) risk driven by features that attract few inline comments
(config, CI, lockfiles, docs, generated files) while real code changes in small PRs get
`low`; (b) 536/537 partial native coverage means the tier reflects what PRisk can parse
rather than what matters; (c) maintainers' own sensitive changes get approved without
comment (reviewer-culture confound); (d) inline comments measure reviewer-visible
*discussability*, not risk. Any of these makes the proxy a poor oracle, so the inversion
is evidence against *this proxy as calibration* at least as much as against the tier.

## 6. Does the methodology support its conclusions?

Strengths [V unless noted]:
- Pre-fixed hash-ranked sampling, no cherry-picking; duplicates excluded before assessment.
- Unknown ≠ negative; every exclusion counted; zero denominators give `null`.
- Fail-closed treatment of parse failures, timeouts, blob-filter artefacts.
- Same-case baseline comparison, which most vendor evidence lacks.
- Reproducible digests; 65 Python tests (12+14+12+5+22) pass on the origin branch. [V]
- Candid limitations section; "not a false-positive rate" repeated.

Weaknesses:
1. **Wrong outcome for the claim.** Inline comments and change requests measure
   reviewer behaviour, not risk or priority. The study cannot validate or falsify
   "high risk deserves attention".
2. **Selection on the outcome's precondition.** Only reviewed PRs are analysed; 93 of
   537 pinned are dropped, 87 of them in click. Review presence correlates with both
   size and risk, which is a collider-type bias.
3. **Anchor revision is not contemporaneous**: merge-base with the *final* base. [C by docs]
4. **Merged-only, 5 repos, 3 languages**, clustering ignored in intervals.
5. **Coverage**: PRisk analysed only part of each change. The test evaluates a degraded
   PRisk, not the engine's potential.
6. **Preregistration is partly unverifiable**: the 100→150 change and thresholds
   decisions live in the private backlog.
7. **Not language-agnostic evidence**: all repos are Rust, Python or JS/TS; eslint
   and others are JavaScript.
8. The 21/9 reviewer pilot is a tiny design: a 9-case holdout gives intervals too wide
   to judge any threshold, even if executed.

## 7. Does it help?

| Question | Answer |
| --- | --- |
| Does the branch contain calibration data? | No. Observational proxy data on origin/main only. |
| Does it validate the risk tier? | No. It points against it on this proxy. |
| Does it validate the load tier? | Partly: tracks review activity, but no better than line count. |
| Does it justify any threshold? | No. The repo correctly states none is calibrated. |
| Is it worth keeping? | Yes, as harness and as a published negative result. |
| Is the harness reusable for real labels? | Yes: `v4_study.py` freeze/packet/report already implements the labelled path. |

## 8. For the strategic debate

- The honest product position today is: PRisk reports *review load* that is about as
  informative as lines changed, and a *risk* tier that has no measured predictive value.
  Its differentiators are determinism, transparency, offline operation and coverage
  gap disclosure, not accuracy.
- Cheapest informative next steps (not implemented here): (1) run the preregistered
  human-label pilot; (2) publish per-case, non-sensitive features so a joint model can
  separate size, language, file type and coverage; (3) test the risk tier against
  an outcome such as post-merge revert/fix commits; (4) stratify by supported language
  to see whether the inversion is a coverage artefact.
- Risk to the project: shipping tier names such as "high" at 44% prevalence invites
  alert fatigue; the data now gives critics a ready-made figure.

## 9. Evidence

- `study/README.md`, `study/methodology.md` (local HEAD) - pilot design, "no calibration" statements.
- `study/public-pr-cases.json`, `study/reviewer-packet-development.json` - pilot metadata.
- `git show main:study/public-review-cases.json` - 750-case sample, recounted.
- `git show main:study/public-review-observed-results.json` - aggregates; identical to origin branch.
- `origin/feat/v4-review-calibration:docs/reference/public-review-evaluation.md` - protocol and tables.
- `scripts/v4_study.py` (`freeze`, `report`, `FPR_CAP = 0.25`), `scripts/v4_activity.py`, `scripts/v4_activity_report.py`, `scripts/tests/test_v4_*.py`.
- Commits: `d8cee6a` (cohort pinned), `b6cca61` (results), `c4ed199` (anchor caveats).
- Not verified: pinned SHAs against GitHub, correctness of the anchor rule against GitHub data, the per-tier risk table from private snapshots.
