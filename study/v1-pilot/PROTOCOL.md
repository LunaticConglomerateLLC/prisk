# v1 public pull-request pilot: protocol (frozen before outcomes are computed)

Status: **frozen at the `freeze` step** (see `data/freeze.json`, which records the SHA-256 of this file and of
`data/features.jsonl`). `pilot.py analyse` refuses to run if either changed. A definition, signal or threshold may not be
changed after freeze; a change requires a new sample.

Purpose: a small, reproducible, **exploratory** pilot. It (1) describes what real pull requests look like in structural terms,
(2) measures how often each candidate outcome occurs so a properly powered study can be sized, and (3) checks whether any
candidate structural signal is distinguishable from the trivial size baselines. It does **not** validate a defect predictor and
supports no predictive claim.

## 1. Population and sampling

- Repositories (fixed list, chosen for language and review-culture diversity and for permissive licences; none was part of the v4
  study): `vitejs/vite` (TypeScript), `prettier/prettier` (JavaScript), `pytest-dev/pytest` and `fastapi/fastapi` (Python),
  `caddyserver/caddy` and `prometheus/prometheus` (Go), `astral-sh/ruff` (Rust), `spring-projects/spring-boot` (Java),
  `rails/rails` (Ruby), `laravel/framework` (PHP). Ruby and PHP are deliberate out-of-candidate-set languages.
- Eligible PR: merged between 2026-01-01T00:00:00Z and 2026-08-31T23:59:59Z; base branch is the repository default branch; author
  GraphQL `__typename` is `User` (not `Bot`). Draft state is not used (a merged PR is by definition no longer a draft).
- Window rationale: every eligible PR has at least 60 days of post-merge history before data collection (2026-12-12), so the
  outcome horizon is complete for all of them.
- Ranking: ascending `sha256("prisk-v1-pilot-2026-12/<owner>/<repo>/<number>")` (lowercase hex). Take the first **30** per
  repository. **No substitution**: a selected PR that cannot be acquired is recorded as a gap and stays in the denominator of the
  acquisition table.
- Sample size is a pilot size, not a power calculation. Its purpose is to observe outcome frequencies (section 5).

## 2. Cutoffs and leakage control

A PR has two feature revisions, each with its own legitimate outcomes:

| Revision | Definition | Used for outcomes |
|---|---|---|
| **Anchor** | The commit the first eligible reviewer looked at: `commit_id` of the earliest eligible review, or `original_commit_id` of the earliest eligible inline comment, whichever is earlier | Review outcomes O1-O3, counted from the anchor time onward |
| **Merged head** | The PR head commit at merge (`refs/pull/N/head`) | Post-merge outcomes O4-O5, counted from `mergedAt` onward |

Eligible reviewer: a GitHub user with `type == "User"` who is not the PR author. Features for a revision use only objects
reachable from that revision and its merge base with the PR base commit; nothing from later commits, comments, labels, reviews or
merge state enters them. A PR with no eligible review has no anchor; it is excluded from review-outcome analyses and counted as
**unknown**, never as zero. Features are computed and frozen **before any outcome is computed**.

Git objects are fetched into bare, blobless repositories and read with `--no-textconv --no-ext-diff`. Nothing is checked out,
built or executed.

## 3. Features (descriptive layer)

For each revision, with rename detection (`-M`):

- Size: `files_changed`, `lines_added`, `lines_deleted`, `lines_changed` (= added + deleted), `hunks` (`-U0`).
- Role per file, by documented path rules (table in `pilot.py`, tested): `code`, `test`, `docs`, `lockfile`, `manifest`, `ci`,
  `data` (json/yaml/toml/ini), `generated`, `other`, plus `binary`.
- Language per file by extension (table in `pilot.py`). `lizard_supported` = a lizard reader exists for the extension (lizard
  1.26.1, regex-based, no execution).
- Structure for supported, non-binary files of at most 1 MiB, with a 5 s per-file limit: function count, total cyclomatic
  complexity (CCN) in base and in revision; `ccn_delta`; and `touched_ccn` = sum of CCN of revision functions whose line range
  intersects an added or changed line (from `-U0` hunks).
- Coverage ledger: every changed path gets exactly one disposition: `analysed`, `unsupported_language`, `non_code_role`,
  `binary`, `too_large`, `timeout`, `parse_error`, `submodule`, `deleted_no_head` (deleted files are analysed on the base side
  only and counted as `deleted`).
- Facts (deterministic, descriptive): `test_weakening` (a test-role file with more assertion-like lines removed than added, or a
  test file deleted; assertion-like = line matching `\b(assert|expect|should|verify|require)\b` case-insensitive), `manifest_touch`,
  `lockfile_without_manifest`, `ci_touch`.

## 4. Outcomes (proxies, never labels of defect risk)

| Id | Definition | Revision |
|---|---|---|
| O1 | `review_rounds`: number of distinct commit ids among eligible reviews and inline comments | Anchor |
| O2 | `inline_comments`: eligible inline comments created at or after the anchor time | Anchor |
| O3 | `changes_requested`: at least one eligible review with state `CHANGES_REQUESTED` | Anchor |
| O4 | `revert`: a commit within 60 days after merge on the default branch whose message contains `This reverts commit <sha>` for the merge commit or any PR commit | Merged head |
| O5 | `followup_fix`: a commit within 60 days after merge on the default branch, other than the merge commit and a revert, whose message references `#<number>` and matches `\b(fix|fixes|fixed|regression|hotfix|follow[- ]?up)\b` (case-insensitive) | Merged head |

Descriptive only, never an analysis target: `time_to_merge_hours`, `eligible_reviewers`, `issue_comments`.

Reviews and comments measure reviewer behaviour and project culture; reverts and fix references are sparse and incompletely
traced (a fix that does not name the PR is missed). None is a defect label. O4 and O5 are reported separately and never merged.

## 5. Analyses (all pre-specified)

1. **Descriptive** (all acquired PRs, merged head): distributions (median, p75, p90, p99, max) of files and lines; role,
   language and extension mix; share of changed lines per coverage disposition, overall and for the six candidate languages
   (TypeScript/TSX, JavaScript, Python, Go, Rust, Java); share of PRs with at least one gap; per-repository tables.
2. **Outcome frequencies** with Wilson 95% intervals, per outcome and per repository, and the unknown count for review outcomes.
3. **Association with baselines and candidates** (exploratory, not predictive). Signals, each parameter-free:
   - Baselines: `B1 = lines_changed`, `B2 = files_changed`.
   - Candidates: `S1 = code_lines_changed` (lines in `code`-role files only), `S2 = touched_ccn`, `S3 = ccn_delta` in absolute value.
   - For each outcome with at least 10 events: rank-based AUC (binary) or Spearman correlation (counts) for every signal;
     within-repository pooled AUC (pairs formed inside a repository only); the paired difference of each candidate against `B1`
     with a 95% bootstrap interval (2,000 resamples, seed 20261212), resampling PRs within repository.
   - Outcomes with fewer than 10 events are reported as frequencies only.
4. **Fact prevalence**: `test_weakening`, `manifest_touch`, `lockfile_without_manifest`, `ci_touch` prevalence with intervals; no
   outcome association is claimed for them.
5. **Required sample for a confirmatory study.** For each outcome: events needed for a stated precision = 50 events minimum
   (a binary AUC interval no wider than about +/-0.08 needs roughly 50 events per class); required N = 50 / observed frequency.
   For a paired AUC difference of target size 0.05: required N = N_pilot * (SE_pilot / (0.05 / 2.8))^2 where SE_pilot is the
   bootstrap standard error of the difference (80% power, two-sided alpha 0.05, normal approximation, flagged as approximate).

## 6. Rules

- No signal, threshold, weight or outcome definition may be modified after freeze. Nothing is fitted in this pilot.
- A positive association with a baseline-sized signal is not evidence of risk detection; it is evidence of size.
- Outcome analyses never include PRs with unknown review activity as negatives.
- Results that contradict expectations are reported as found.
- Provenance recorded per PR: repository, number, base commit, merge commit, anchor commit, merged-head commit, timestamps, and the
  sampling rank; the script, protocol hash and library versions are recorded in `data/freeze.json`.

## 7. Known limits (stated before seeing data)

Ten open-source repositories with active review cultures; merged PRs only (abandoned PRs are invisible); one eight-month window;
regex-based complexity (lizard) rather than a syntax tree; role and language tables are heuristics; O4/O5 miss unreferenced fixes;
anchor commits can be unreachable after force-pushes (recorded as a gap); a pilot of about 300 PRs cannot show small effects.
