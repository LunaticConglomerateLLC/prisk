# Study 001: public pull-request pilot

Status: **research record, not a product claim**.

| Field | Value |
|---|---|
| Study identifier | `study-001` |
| Product version at collection | none (collected before any v1 product code existed) |
| Collection date | 2026-12-12 |
| Merge window sampled | 2026-01-01 to 2026-08-31 |
| Dataset revision | `study/v1-pilot/data/` as committed with this document; protocol and feature hashes in `study/v1-pilot/data/freeze.json` |
| Protocol | `study/v1-pilot/PROTOCOL.md` (frozen and hashed before outcomes were computed) |
| Code and data | `study/v1-pilot/` |
| Prior exploratory evidence | A v4-era study of 444 paired PRs, retained for provenance in the internal planning archive only; it is exploratory and is not a validation dataset for v1 |

Evidence tags: **[R]** reproduced by the pilot scripts, **[W]** external source, **[I]** inference.

## 1. Purpose and what this can and cannot show

The pilot answers three scoping questions for v1 before any product code exists:

1. What do real PRs look like in terms a deterministic tool can observe (size, file roles, languages, gaps)?
2. How often do the observable review and post-merge outcomes occur, and therefore how large a real study must be?
3. Do the candidate structural signals separate from trivial size baselines on these outcomes?

It cannot show that any signal predicts defects. Review comments, change requests and reverts are behaviour of reviewers and
maintainers, not labels of defect risk. Sections 4 to 6 are descriptive; section 7 is the only place with association statistics and
it is reported with intervals, not as a validation.

## 2. Design (summary)

| Item | Value |
|---|---|
| Population | Merged PRs, 2026-01-01 to 2026-08-31, base = default branch, human author, ten public repositories |
| Repositories | vitejs/vite (TS), prettier/prettier (JS), pytest-dev/pytest and fastapi/fastapi (Python), caddyserver/caddy and prometheus/prometheus (Go), astral-sh/ruff (Rust), spring-projects/spring-boot (Java), rails/rails (Ruby), laravel/framework (PHP) |
| Sample | 30 per repository = 300 PRs, ranked by `sha256(seed/owner/repo/number)` with the fixed seed in the protocol; no substitution; none from the v4 study |
| Leakage control | Two pinned revisions per PR: the **anchor** (commit the first eligible human reviewer saw) for review outcomes, and the **merged head** for post-merge outcomes. Features are computed from git objects at those commits only. The merge window ends 2026-08-31 and outcomes use a 60-day follow-up |
| Outcomes | O1 review rounds, O2 inline comments, O3 changes-requested, O4 revert (`This reverts commit <sha>` within 60 days), O5 follow-up fix (later commit referencing `#N` with fix/regression/hotfix/follow-up) |
| Candidate signals | S1 code lines changed, S2 touched cyclomatic complexity (lizard 1.26.1), S3 absolute complexity delta |
| Baselines | B1 changed lines, B2 changed files |
| Tests | Association with outcomes only when at least 10 events and 10 non-events; AUC, within-repository AUC, paired bootstrap against B1 (2000 resamples within repository, seed 20261212) |
| Freeze | SHA-256 of the protocol and the feature file recorded in `data/freeze.json`; later stages refuse to run if either changed |

No scoring rule was tuned. There was no final evaluation sample to protect because nothing was fitted. The `language_sets.py` and
`role_split.py` tabulations were added after the freeze, read only features (never outcomes), and are descriptive.

Acquisition: 300 of 300 PRs acquired, 0 API gaps. 174 PRs have an anchor, 6 have a human reviewer but the anchor commit could not be
resolved (`anchor_missing_commit` 2, `anchor_unavailable` 4), 120 have no eligible human reviewer before merge. Features were computed
for all 300 merged heads and 174 anchors with no feature-extraction gaps. 10.3% of PRs have at least one coverage gap (section 4).

## 3. Outcome frequencies **[R]**

| Outcome | Events / n | Rate | 95% Wilson interval |
|---|---|---|---|
| Any human review before merge | 180 / 300 | 60% | n/a |
| Changes requested | 22 / 174 | 12.6% | 8.5% to 18.4% |
| At least one inline comment | 72 / 174 | 41.4% | 34.3% to 48.8% |
| Two or more review rounds | 52 / 174 | 29.9% | 23.6% to 37.1% |
| Revert within 60 days | 1 / 300 | 0.3% | 0.06% to 1.9% |
| Follow-up fix within 60 days | 6 / 300 | 2.0% | 0.9% to 4.3% |

Review coverage differs sharply by repository: laravel/framework had a human reviewer on 1 of 30 sampled PRs, spring-boot 4, prettier
11, fastapi 10, versus 30 of 30 for caddy, prometheus and pytest. Outcome frequencies are therefore properties of project review
culture before they are properties of changes. Any pooled model needs repository as a stratum.

**Consequence for study design [I]:** reverts (1 in 300) and traceable follow-up fixes (6 in 300) are too rare to use as outcomes in a
random sample of this kind. Fifty events would need roughly 15,000 and 2,500 sampled PRs respectively. They need a different design
(section 9).

## 4. What a changeset looks like **[R]**

| Measure (300 PRs) | median | p75 | p90 | p99 | max |
|---|---|---|---|---|---|
| Files changed | 2 | 5 | 10 | 54 | 84 |
| Lines changed (added + deleted) | 34.5 | 165 | 444 | 2,750 | 11,972 |
| Production-code lines changed | 8 | 31 | 115 | 452 | 1,103 |

**The raw line count is mostly not production code.** Pooled across all changed lines: test 35.3%, docs 30.5%, **production code
19.9%**, lockfile 9.4%, manifest 0.9%, CI 1.3%, data 0.4%, other 2.3%. Per PR, code is a median 28% of changed lines; 185 of 300 PRs
(62%) have less than half their lines in production code and 80 of 300 (27%) have no production-code line at all. Among PRs with any
production code, the raw-to-code ratio has median 1.9, p75 4.8, p90 11.6. This is the cleanest deterministic observation in the
pilot: the number most tools and reviewers quote (lines changed) overstates the code under review by a large and highly variable
factor, and the factor is computable without understanding any language.

Roles come from a path-and-extension rule table in `study/v1-pilot/pilot.py`; it is a heuristic whose precision has **not** been
audited (a limit, and an acceptance criterion for v1).

File types (1,694 changed files): 910 analysed by the pilot's complexity step, 671 non-code roles (mostly `.md` 405, `.rst` 97,
`.snap` 79, lockfiles, configuration), 110 unsupported language, 3 binary. By lines: analysed 38.8%, non-code role 44.8%, unsupported
language 16.5%. 20.7% of PRs contain no analysable production-code line at all, and 10.3% have at least one coverage gap (unsupported
language, binary, oversize or parse failure).

**Language coverage is stratified by design, so these are not market shares.** Each language is one repository. Within the sample, the
fraction of PRs touching any programming language that a candidate language set would fully cover:

| Candidate set | PRs fully covered (of 241 touching a programming language) | PRs touching none of the set |
|---|---|---|
| Python | 35 | 203 |
| TypeScript + JavaScript | 49 | 192 |
| TypeScript + JavaScript + Python | 84 | 154 |
| + Go | 133 | 105 |
| + Rust | 157 | 84 |
| + Java (six languages) | 182 | 59 |

The table mostly measures which repositories were drawn. What it does show: no small language set covers most PRs of a
multi-language sample, and every uncovered PR still has a role split, a size, manifests, CI touches and a coverage ledger. This is
why the language-agnostic layer has to carry v1 and language packs have to be additive. For which languages to pick first, the pilot
is not evidence; external usage data is (section 8).

Fact prevalence among 300 merged heads: manifest touched 8.0% (24), CI configuration touched 4.7% (14), lockfile changed without
manifest 0.7% (2), test weakening 0.3% (1; the pilot's weakening rule was a crude removed-assertion heuristic).

## 5. Review outcomes are mostly a size story **[R]**

Association with outcomes among the 174 anchored PRs (AUC, 1.0 = perfect separation, 0.5 = chance):

| Outcome | Events | B1 lines | B2 files | S1 code lines | S2 touched complexity | S3 abs complexity delta |
|---|---|---|---|---|---|---|
| Any inline comment | 72 | 0.668 | 0.645 | 0.688 | 0.599 | 0.686 |
| Changes requested | 22 | 0.636 | 0.587 | 0.666 | 0.583 | 0.615 |
| Within-repo AUC, inline comment | 72 | 0.706 | 0.653 | 0.700 | 0.637 | 0.713 |
| Within-repo AUC, changes requested | 22 | 0.552 | 0.574 | 0.627 | 0.585 | 0.596 |

Paired bootstrap difference against B1 (AUC, 95% interval):

| Signal | Inline comment | Changes requested |
|---|---|---|
| B2 files | -0.023 (-0.089 to +0.046) | -0.047 (-0.155 to +0.061) |
| S1 code lines | +0.020 (-0.057 to +0.098) | +0.028 (-0.111 to +0.153) |
| S2 touched complexity | -0.069 (-0.149 to +0.014) | -0.055 (-0.198 to +0.070) |
| S3 abs complexity delta | +0.019 (-0.049 to +0.091) | -0.024 (-0.152 to +0.088) |

Review rounds (Spearman with the signal): S1 0.31, S3 0.29, S2 0.21, B1 0.23, B2 0.17.

Reading **[I]**:

- Every size-derived quantity lands at AUC 0.58 to 0.71. No candidate separates from the changed-lines baseline: every interval
  contains zero. The pilot is **underpowered** to detect a 0.05 lift (the observed standard errors imply roughly 600 to 950 anchored PRs
  for inline comments and 1,700 to 2,500 for changes-requested), so the honest statement is "no evidence of lift", not "no lift".
- The independent replication matters more than any single number: on a disjoint sample, ten different repositories and 2026 data,
  changed lines gives AUC 0.67 for inline comments, the same as v4's 0.673 (exploratory v4 study). The size baseline is stable; v4's
  inverted score (0.357) has no counterpart here because no composite was computed.
- Structural complexity (lizard cyclomatic complexity of touched functions) did **not** beat counting lines on these outcomes. This is
  consistent with the literature that other code metrics are only as good as their correlation with size [W: Gil and Lalouche,
  *On the correlation between size and metric validity*, Empirical Software Engineering 22(5), 2017].
- Review outcomes are partly a function of who is reviewing (section 3). A within-repository AUC close to the pooled AUC for lines (0.71
  versus 0.67) says size separation is not an artefact of pooling repositories.

## 6. Why a facts product is still justified by the data

1. **The raw size number is misleading and a language-agnostic fact corrects it** (section 4): production code is one fifth of changed
   lines; 27% of PRs have none.
2. **Coverage gaps are common, not exotic:** 10.3% of PRs have an explicit gap and 20.7% have no analysable production line. A tool that
   returns "clean" when it did not analyse would be wrong on a large share of real PRs. v4 reported a native gap on 536 of 537 PRs [R: exploratory v4 study];
   this pilot's gaps are lower because it counts only dispositions it could not classify, but the conclusion is the same.
3. **Ordering is attention-relevant but ordering by a validated risk signal is unsupported.** File position affects what reviewers see:
   files shown first received more comments independent of lines changed, and a seeded defect had 64% lower odds of being found when
   its file was last rather than first [W: Fregnan et al., *First come first served*, ESEC/FSE 2022, arXiv 2208.04259]. That supports
   exposing a review-surface structure to consumers, not shipping our own ranking: the pilot shows no signal that beats changed lines.

## 7. Limits (stated, not hidden)

- **Selection (collider).** Outcomes exist only for reviewed PRs (58%); the reviewed subset differs by repository. Pooled results
  are conditional on being reviewed.
- **Outcomes are proxies.** Inline comments measure reviewer effort and style; a change request can be procedural; a revert or a
  keyword-linked follow-up is a lower bound on post-merge correction. None is a defect label.
- **Ten repositories, one per language, 30 PRs each.** Not representative of all projects, and language and repository are confounded.
- **Merged PRs only.** Closed-unmerged PRs and PRs rewritten by squash/rebase before review are not represented. Rebased branches can hide the true first-seen
  commit; six PRs lost their anchor for this reason.
- **Heuristic feature definitions.** Roles and the weakening rule are the pilot's own; complexity is lizard's per-file function metric,
  not a per-language-validated definition.
- **Low power** for the lift question (section 5) and **no power** for revert and follow-up outcomes.
- **Time.** GitHub data keeps changing; `acquisition.json` is regenerated, not archived (it holds user logins). Features and outcomes
  derived from it are archived.

## 8. External evidence used for scope decisions **[W]**

| Question | Source | Finding | Use |
|---|---|---|---|
| Which languages first? | GitHub Octoverse 2025 | TypeScript became the most used language by contributors in August 2025 (about 2.64 M monthly contributors), ahead of Python and JavaScript; about 80% of new repositories use six languages (Python, JavaScript, TypeScript, Java, C++, C#) | TypeScript/JavaScript and Python are the largest ecosystems |
| Which languages do coding agents touch? | "On the Security of Agentic Pull Requests in GitHub" (ldklab.github.io/assets/papers/fps26-prs.pdf), 21,454 agentic PRs from the AIDev dataset | Source files by language: TypeScript 32.4%, Python 17.5%, TSX 15.5%, C# 13.1%, Go 12.4%, JavaScript 9.1% | TS/TSX/JS about 57% and Python 17.5% of agentic source files in that dataset |
| Is order consequential? | Fregnan et al., FSE 2022 | See section 6 | Do not use alphabetical order as the only presentation order; do not claim a ranking |
| Is size the baseline to beat? | Gil and Lalouche 2017 | Metrics correlate with, and rarely exceed, size | Size baselines mandatory in any ranking claim |
| Do structural diffs exist? | difftastic (tree-sitter based, active December 2026), diffsitter, GumTree, mergiraf | Human-facing structural diff exists and is open source | v1 does not compete on diff rendering |

## 9. Recommended follow-up study (to substantiate any ranking or utility claim)

Not part of v1.0. Sized from the pilot:

- **Sample:** 3,000 PRs (about 100 repositories x 30, stratified by language and by review-culture tier, same hash-ranked fixed-seed
  method), giving about 1,740 reviewed PRs, about 720 inline-comment events and about 220 changes-requested events. That is above the
  roughly 600 to 950 anchored PRs and 1,700 to 2,500 anchored PRs the pilot standard errors imply for detecting a +0.05 AUC lift over changed lines on the two outcomes; the
  changes-requested requirement is the binding one, so claims are limited to inline comments unless the sample doubles.
- **Outcome design for post-merge correction:** revert-first collection (enumerate reverts in the window, trace back to originating PRs, then
  match controls by repository and time), because random sampling yields 1 revert in 300.
- **Split:** the 1,000 PRs of the earliest merge dates are the development set where signals may be proposed; the later 2,000 are sealed and
  scored once. Repository-level hold-out for at least 20% of repositories.
- **Pre-registration:** outcome, margin (lower interval bound of lift over B1 at least +0.03), strata, exclusion rules and the analysis script
  committed before the sealed set is opened (in a dedicated evaluation harness).
- **Utility claims** ("agents miss fewer seeded defects with facts") are a separate study with a separate pre-registration, because
  they are not about PR outcomes.

## 10. Reproduction

See `study/v1-pilot/README.md`. Hashes at freeze: protocol
`78aa3777...8126cf` (full value in `data/freeze.json`), features `0c7ec42c...3e`. Tool versions recorded there: git 2.54.0, lizard
1.26.1, Python 3.12.16. 23 unit tests cover the sampling, classification, anchoring and statistics functions.
