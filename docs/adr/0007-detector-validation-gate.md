# 0007. Detector validation gate: two evidence tiers

- Date: 2026-12-12
- Status: proposed
- Deciders: maintainer agent

## Context

v4 shipped metrics without validation, and the later study showed the headline signal was inversely related to the available
outcome proxy and saturated. The v1 pilot shows the proxy itself (review outcomes) is dominated by size and by reviewer culture, so
it cannot validate factual detectors, and detecting defects is not what a factual detector claims.

## Decision

Claims fall in two tiers with different evidence.

**Tier 1, factual detectors** (inventory, manifest, execution surface, definitions, test weakening, ledger). A detector can be registered
only with: (1) a written definition, (2) positive and negative fixtures, (3) a version, and (4) a correctness oracle where one exists
(line counts against `git diff --numstat`, renames against git's own detection with the pinned similarity, parse results against the
grammar). Before 1.0 each detector additionally needs a natural-precision audit: 50 random real firings from the pilot corpus,
a documented adjudication protocol, at least 48 judged correct. File roles need an accuracy audit (at least 95% of 300 sampled files).
A detector whose measured precision falls below threshold is disabled by default in the next release. The registry refuses to build
without the metadata. Prevalence is reported, not gated.

**Tier 2, predictive, ranking or utility claims** ("riskier", "review these first", "agents do better"): never made at 1.0. They require a
pre-registered study with a sealed evaluation set, repository-level hold-out, a free baseline (changed lines), and a stated margin.
The sampled pilot design and sizes are in `docs/research/study-001-public-pr-pilot.md`.

## Alternatives considered

- Mutation-generated conformance corpus with precision >= 0.98 and recall >= 0.90 (previous version of this ADR): heavy infrastructure
  for facts that are checkable against an oracle or an audit; reconsidered if a detector turns out to need it.
- 25% prevalence cap on fact classes: it guards alert fatigue; v1 emits no alerts, and a true observation may be common.
- Post-hoc validation: rejected; v4 shows it never happens.
- Human-labelled calibration: rejected as a gate; the owner cannot recruit reviewers. Adjudication may use agents with human spot checks.

## Consequences

- Slower detector addition; detector count stays small.
- Evaluation infrastructure (`eval/`) holds the audit sheets and seeds, and is a first-class part of the repository.

## Revision notes (proposed, not accepted)

- The evaluation material lives in `study/`, not `eval/` as the first draft said.
- The natural-precision audit of 50 firings covers the seven kinds that fire commonly. The rare detectors were audited with 20
  firings per group (a stratified supplement), which cannot support "at least 48 of 50"; a 20/20 result allows a true precision of
  about 84 %. This is recorded in study 002 as a limit. Four kinds (`focus_marker_added` and the three `install_script_*` kinds)
  never fired in the sampled history and rest on designed cases. Whether that satisfies the ADR or only part of it is for the reviewer.
- Every verdict in the audits is a model verdict; the human spot-check the protocol asks for has not been done (a sheet and scorer exist).
- A fresh blind pass over the stratified sample (study 002 section 2c) found `export_added` at 15/20: five false positives from one
  commit that replaced `export * from` by explicit names. Earlier passes scored the same five as ambiguous-correct and reported
  20/20; that figure was too generous. The other rare groups scored 20/20, 20/20 and 35/35. At 20 firings per group the ADR's
  48-of-50 threshold cannot be shown to be met for any of them, and for `export_added` it is not met on this sample.

## Reconciliation (2026-12-15, proposed, not accepted; status stays proposed)

This note reconciles the claims above with study 002 sections 2d and 2e; it changes no decision text.

- **Correction of the `export_added` revision note.** The 15/20 result above was measured before the definitions rules were corrected
  (commit `1259e0d`). After that change the same stratified sample scores 20/20 (study 002 section 2e). The sentence "for
  `export_added` it is not met on this sample" is superseded; the limit that remains is the sample size, not the result.
- **Evidence now on record.** Uniform redraw of the natural-precision audit: 50/50 correct (Wilson 92.9 % to 100 %), six items
  ambiguous (moved between files). Stratified supplement: `execution_surface` 20/20, test weakening 35/35, `export_added` 20/20,
  dependency pairing 22/24 (23/24 after re-verification; the two errors were fixed by manifest rule 4 and the audit was not repeated).
  Role holdout 285/300 = 95.0 % exactly at the threshold (Wilson 91.9 % to 96.9 %).
- **What is still not shown.** The "at least 48 of 50" threshold cannot be demonstrated for any detector with fewer than 50 firings
  in the sample (a 20/20 result allows a true precision of about 84 %). Four kinds never fired and rest on designed cases (38/38).
  Pairing recall is 11/16 on 27 author-written cases, not blind. Every verdict is a model verdict and no human spot-check exists, so
  the role figure must keep the words "model-adjudicated" and A4 is incomplete.
- **Proposed amendment (maintainer's choice).** (A) Amend the gate: a 50-firing audit with a Wilson interval for every kind that has
  at least 50 firings in the frame; rarer kinds are reported with their counts and labelled "limited evidence", not gated; the word
  "verified" for a detector or the role figure requires the human spot-check. (B) Keep the gate as written and meet it: complete the
  human spot-check and audit at least 50 firings for each rare kind from a larger sample. Until one is chosen no detector is disabled
  and the ADR stays proposed.
