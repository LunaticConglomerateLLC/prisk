# 0002. Emit evidence-linked observations, not scores

- Date: 2026-12-12
- Status: accepted (2026-12-15)
- Deciders: maintainer agent

## Context

Composite scores (v4 risk tier) were unvalidated, saturated (44% "high"), and contradicted by the only outcome proxy
available. A score hides which input drove it and cannot be tested per component.

## Decision

The output contract is a list of **facts** and a **coverage ledger**. A fact has: stable id, detector name and version,
file, span, evidence (the bytes or structure that support it), and integer/enum measured values. There is no composite
risk, no review-load tier, no merge-readiness claim, no author ranking. Any future ordering is a separate, labelled,
opt-in feature and may ship only after beating a changed-lines baseline under a pre-registered margin (debate DB-2).

Evidence added by the v1 pilot (300 public PRs, 2026; `docs/research/study-001-public-pr-pilot.md`): no structural signal (code lines,
touched complexity, complexity delta) separated from changed lines for review outcomes (AUC 0.58 to 0.71 against 0.67 for changed
lines, every paired interval containing zero), and changed lines alone replicated v4's 0.673 on a disjoint sample. **Ordering is
therefore closed for 1.0** (debate DB-2 resolved: facts only). It reopens only through a pre-registered, sealed-set study whose
lower interval bound of AUC lift over changed lines is at least +0.03.

## Alternatives considered

- Keep a score but renamed: rejected; renaming does not add validity.
- Learned model: rejected for now; no labelled data and the owner cannot recruit reviewers.

## Consequences

- Each claim is falsifiable per detector (ADR 0007).
- Consumers must interpret facts themselves; the product is less "turnkey" and demand is unproven (risk tracked in the proposal).
