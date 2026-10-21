# PRisk

> Open-source, offline-first, transparent **change-intelligence** for pull requests.

PRisk helps humans and coding agents understand what a changeset actually does:
its composition, review effort, potential consequences, and missing verification
evidence — without generating a review essay. A single deterministic engine backs
both a native CLI and a GitHub Action, and every assessment is emitted as a
portable, versioned JSON snapshot.

!!! warning "Status: bootstrap (M0)"

    The repository scaffolding, toolchain, CI, documentation site and project
    foundations are being put in place. **No change-intelligence features are
    implemented yet** — those begin in V0. Pages below describe the intended
    shape of the system and are marked where they document something that does
    not exist yet. Any scores PRisk eventually reports are heuristic until
    empirically benchmarked.

## What PRisk is (and is not)

PRisk assesses the **changeset**, not the whole codebase. It separates, and never
averages together:

| Dimension | Question it answers |
| --- | --- |
| **Risk** | What is the potential consequence of this change? |
| **Review load** | How much cognitive effort does reviewing it take? |
| **Coherence** | How focused is the change? |
| **Review readiness** | Is verification evidence available for the changed surfaces? |

Review readiness is **never** a merge-readiness claim. PRisk does not tell you
whether to merge.

Unknown or unsupported analysis is always visible, never silently treated as
low-risk. PRisk distinguishes measured facts, inferred heuristics, and missing
evidence.

**Non-goals:** merge-readiness decisions, AI-generated review essays, replacing
vulnerability scanners or test runners, author productivity ranking, guessed AI
authorship, hosted dashboards, automatic PR splitting, and unvalidated defect
probabilities.

## Design commitments

- **Offline-first.** No mandatory network access, LLM, or hosted service.
- **Deterministic.** The same inputs produce the same assessment snapshot.
- **Bounded.** Analysis runs under explicit time, memory and size limits; a
  breached bound surfaces as an explicit unknown, never as "low risk".
- **Transparent.** Every finding records its source, reliability and
  limitations.

## Where to go next

- [Installation](getting-started/installation.md) — building from source today.
- [Usage](getting-started/usage.md) — the intended CLI and Action surfaces.
- [Engine modules](reference/modules.md) — how the system is decomposed.
- [Assessment snapshot](reference/assessment-snapshot.md) — the portable output
  contract.
- [Threat model](security/threat-model.md) — trust boundaries and safeguards.
