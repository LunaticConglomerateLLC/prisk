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
