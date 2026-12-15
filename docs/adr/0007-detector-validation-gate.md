# 0007. Detector validation gate: two evidence tiers

- Date: 2026-12-12
- Status: accepted (2026-12-15)
- Deciders: maintainer agent

## Context

v4 shipped metrics without validation, and the later study showed the headline signal was inversely related to the available
outcome proxy and saturated. The v1 pilot shows the proxy itself (review outcomes) is dominated by size and by reviewer culture, so
it cannot validate factual detectors, and detecting defects is not what a factual detector claims.

## Decision

Claims fall in two tiers with different evidence. For v1.0.0 the validation evidence is governed by the "Revised v1.0.0 validation
contract" below, which keeps the original thresholds as the target and records what was and was not shown.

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

## Revision notes (accepted 2026-12-15)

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

## Reconciliation (2026-12-15, accepted)

This note reconciles the claims above with study 002 sections 2d and 2e; it changes no decision text. The Reconciliation and the revised contract below were accepted by the maintainer on 2026-12-15.

- **Correction of the `export_added` revision note.** The 15/20 result above was measured before the definitions rules were corrected
  (commit `1259e0d`). After that change the same stratified sample scores 20/20 (study 002 section 2e). The sentence "for
  `export_added` it is not met on this sample" is superseded; the limit that remains is the sample size, not the result.
- **Evidence now on record.** Uniform redraw of the natural-precision audit: 50/50 correct (Wilson 92.9 % to 100 %), six items
  ambiguous (moved between files). Stratified supplement: `execution_surface` 20/20, test weakening 35/35, `export_added` 20/20,
  dependency pairing 22/24 (23/24 after re-verification; the two errors were fixed by manifest rule 4 and the audit was not repeated).
  Role holdout 285/300 = 95.0 % exactly at the threshold (Wilson 91.9 % to 96.9 %).
- **What is still not shown.** The "at least 48 of 50" threshold cannot be demonstrated for any detector with fewer than 50 firings
  in the sample (a 20/20 result allows a true precision of about 84 %). Four kinds never fired and rest on designed cases (38/38).
  Pairing recall is 11/16 on 27 scored author-written cases, not blind. Every verdict is a model verdict and no human spot-check exists, so
  the role figure must keep the words "model-adjudicated" and A4 is incomplete.

## Revised v1.0.0 validation contract (accepted 2026-12-15)

The maintainer accepted this revised empirical-validation contract for v1.0.0 on 2026-12-15, on the condition that it claims neither
independent human validation nor defect-prediction capability. The original decision text, the original thresholds and every result
above are preserved unchanged. This section applies to v1.0.0 only, and the original thresholds remain the target for later
releases.

**What PRisk claims.** PRisk is a deterministic change-assessment tool. It reports facts about a changeset and the coverage of its own
analysis. It is not a defect-prediction service. "Validated" in this ADR means only: the fact matches its written definition on the
inspected sample, the output is deterministic, and what was not analysed is reported as a gap. It never means that a fact predicts a
defect, a regression, review effort or merge-readiness.

**Revised criteria for v1.0.0.**

1. *Registration (unchanged).* Every Tier 1 detector has a written definition, positive and negative fixtures, a version and, where
   one exists, a correctness oracle. The registry refuses to build without the metadata.
2. *Natural-precision audit (target kept, reporting made honest).* The 48-of-50 target stays for the pooled uniform sample, which
   scored 50/50 (Wilson 92.9 % to 100 %) on the final build. Per-kind counts are reported with their Wilson interval. A kind with
   fewer than 50 audited firings is labelled "limited evidence"; it is not gated and is not claimed to meet 48-of-50. A kind that
   never fired in the sampled history is labelled "designed cases only".
3. *File roles.* Reported as "model-adjudicated agreement 285/300 = 95.0 % (Wilson 91.9 % to 96.9 %)". The threshold is met at the point
   estimate and not at the lower bound; this is not called accuracy and not called verified.
4. *Adjudication.* Every verdict is a model verdict. The human spot-check required by the original protocol is deferred, not done, and
   independent human validation is marked incomplete (acceptance item A4). The words "human-verified", "independently verified" and
   "validated against ground truth" are not used for any figure.
5. *Corrective rule (unchanged in spirit).* A detector found below threshold on an audited kind is disabled by default in the next
   release. A false-positive pattern found by an audit is fixed and the fix is recorded (as for `export_added`, commit `1259e0d`).
6. *Tier 2 (unchanged).* No predictive, ranking, utility or "riskier" claim is made at 1.0. A fact says nothing about whether a change
   contains a defect.

**Claim vocabulary for the documentation and release notes.**

| Allowed | Not allowed |
|---|---|
| "model-adjudicated precision of 50/50 on a uniform sample of seven fact kinds" | "verified", "human-verified", "independently validated" |
| "limited evidence: 20/20 on 20 firings" | "meets the 48-of-50 threshold" for a kind with fewer than 50 firings |
| "reports facts about the change and the coverage of its own analysis" | "predicts defects", "finds bugs", "riskier", "safe to merge" |
| "deterministic: same inputs and options produce the same bytes" | "accurate" without the sample and the adjudicator named |

**Rationale for the revision.**

- The original threshold cannot be demonstrated for a kind that fires rarely: 20/20 allows a true precision of about 84 %. Only a larger
  corpus could do so, and the corpus is the recent history of three repositories in two language families.
- The original protocol assumed human spot checks. The ADR itself rejects human labelling as a gate because the owner cannot recruit
  reviewers, so making human verification a release condition would contradict the decision text. Declaring it incomplete is more
  honest than waiting for it or implying it.
- PRisk's claims are definitional (the fact is true of the diff), so an audit of definitional fit against complete diffs is
  proportionate. Evidence for predictive claims would be a different, pre-registered study (Tier 2), which is out of scope.
- Choosing wording over a larger audit keeps the release honest at no change to behaviour: no detector is changed or disabled by
  this revision.

**Remaining evidence limitations (carried into the release notes).**

- Model adjudicators only; no human check; agreement between a model and PRisk's rules is not ground truth.
- Python and TypeScript/JavaScript repositories only; recent default-branch history, not the study 001 pull requests; one macOS machine.
- Seven kinds are covered by the pooled 50-firing audit; the rest rest on 20-firing groups or designed cases.
- `focus_marker_added` and the three `install_script_*` kinds never fired in 1,200 analysed commits (designed cases 38/38).
- Dependency pairing: precision 23/24 on the blind stratified sample after re-verification (the two errors found were fixed in manifest
  rules 4 and the audit was not repeated); recall 11/16 on 27 scored hand-built cases written by the detector's author, not blind, and
  one label revised after the first run. `Cargo.toml`, `Gemfile`, `go.mod` and `composer.json` are not parsed for dependencies.
- Role audits: the development audit informed the role rules; the holdout of 300 files was frozen afterwards and scored by one blind
  model pass. Its lower Wilson bound (91.9 %) is under 95 %.
- Test weakening and definitions exist only for languages with a pack; other languages report `test_file_deleted` and coverage gaps.

**Alternative not chosen.** Keeping the gate as written and meeting it (complete the human spot-check and audit at least 50 firings
for each rare kind from a larger sample) was available and was not chosen for v1.0.0, because the maintainer ruled out further
evidence-gathering before the release. No detector is disabled by this decision. Independent human validation remains incomplete
(acceptance item A4) and no figure may be described as human-verified.
