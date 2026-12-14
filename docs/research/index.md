# Research

PRisk's scope was shaped by a bounded study of real, public pull requests. This
section publishes that study, how it was run and how to reproduce it.

| Page | Contents |
|---|---|
| [Methodology](methodology.md) | Objectives, principles, evidence tiers and what the studies can and cannot establish |
| [Public PR baselines](public-pr-baselines.md) | The descriptive numbers that motivate the product, with intervals and caveats |
| [Study 001: public PR pilot](study-001-public-pr-pilot.md) | The complete study record |
| [Study 002: v1 audits](study-002-product-audits.md) | Role-accuracy and detector-precision audits of the v1 tool |
| [Study 003: external trial](study-003-external-trial.md) | A read-only run over real changesets of two public repositories: timing, gaps, classification problems |
| [Reproducibility](reproducibility.md) | Exactly how to regenerate the data and results |

## Study register

| Identifier | Title | Product version | Collected | Data |
|---|---|---|---|---|
| `study-001` | Public pull-request pilot | none (before any v1 code) | 2026-12-12 | `study/v1-pilot/data/` |
| `study-002` | v1 role and detector audits | `049d5c6` | 2026-12-12 | `study/v1-pilot/data/role_audit_*`, `firing_audit_*` |
| `study-003` | External trial on two public repositories | `prisk 0.0.0` (rules roles 4, manifest 2) | 2026-12-14 | `study/external-trial/results.json` |

Studies are identified by a stable `study-NNN` identifier rather than a product
version, so a report stays identifiable after later releases. Each record states
the product version, Git commit, dataset revision, collection period and
protocol it used.

## What this research does not claim

- It does **not** show that any PRisk fact predicts defects.
- It does **not** show that PRisk improves reviews.
- It treats review comments, change requests and reverts as reviewer and
  maintainer behaviour, never as defect labels.

A predictive or utility claim would need a separate, pre-registered study with a
sealed evaluation set; the design is outlined in section 9 of the
[study record](study-001-public-pr-pilot.md#9-recommended-follow-up-study-to-substantiate-any-ranking-or-utility-claim)
and is not part of version 1.0.
