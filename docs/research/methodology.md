# Methodology

## Objectives

The research supports three bounded product questions:

1. What do real changesets look like in terms a deterministic tool can observe
   (size, file roles, languages, coverage gaps)?
2. How often do review and post-merge outcomes occur, and so how large would a
   confirmatory study have to be?
3. Do candidate structural signals separate from trivial size baselines?

It is deliberately small. It exists to scope version 1 honestly, not to validate a
predictor.

## Two evidence tiers

PRisk separates claims by the evidence they need
([ADR 0007](../adr/0007-detector-validation-gate.md), `proposed`).

| Tier | Claim | Evidence required | Status |
|---|---|---|---|
| 1 – factual | "This fact is correctly derived from the change" | Written definition, positive and negative fixtures, versioned rules, a correctness oracle where one exists (for example line counts against `git diff --numstat`), and an audit of real firings | Fixtures and oracles are in the test suite; audits are described in the [status note](#audit-status) |
| 2 – predictive or utility | "Riskier", "review these first", "agents do better" | Pre-registered study, sealed evaluation set, repository-level hold-out, a free baseline (changed lines), a stated margin | **Not made in version 1** |

## Design principles

- **Descriptive is not predictive.** Sections of a study that describe the sample
  are labelled as such. Association statistics are reported with intervals and
  are never presented as validation.
- **Freeze before looking.** The protocol and the feature file are hashed before
  outcomes are computed; later stages refuse to run if either changed.
- **Fixed seeds, no substitution.** Samples are ranked by a SHA-256 of a seed and
  the repository and PR number; a PR that cannot be acquired stays in the
  denominator as a recorded gap.
- **Leakage control.** Features are computed from Git objects at a pinned commit
  only; outcomes are counted from that point forward.
- **Baselines first.** Any signal is compared with changed lines and changed files.
- **Personal data minimised.** Committed data holds PR numbers, commit ids and
  derived counts. The raw acquisition file, which contains public logins, is not
  committed and is regenerated.
- **Bounded.** Studies have a stated size and a stated question; they do not
  grow to chase a result.

## Required content of every study record

Objective; repository selection criteria; sampling method; collection dates;
exact Git references; exclusion criteria; dataset provenance; reproduction
commands; baseline calculations; statistical uncertainty; limitations and threats
to validity. `study-001` follows this structure.

## Audit status

The ADR calls for natural-precision audits of each factual detector and an
accuracy audit of the file-role rules before 1.0. This documentation does not
claim that those audits have passed: see the release-readiness notes in the
repository for their current state. What is already measured is stated in the
[study record](study-001-public-pr-pilot.md): the role rules used by the pilot
were a heuristic whose precision had *not* been audited.

## Threats to validity (summary)

Selection (only reviewed PRs have review outcomes); proxy outcomes; ten
repositories, one per language, so language and repository are confounded; merged
PRs only; heuristic feature definitions; low statistical power for lift; and
data that changes over time. The full discussion is in section 7 of the
[study record](study-001-public-pr-pilot.md#7-limits-stated-not-hidden).
