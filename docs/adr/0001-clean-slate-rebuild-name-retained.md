# 0001. Clean-slate rebuild, product name retained

- Date: 2026-12-12
- Status: accepted (2026-12-15)
- Deciders: product owner (authorised clean-slate planning), maintainer agent

## Context

PRisk v4 has no meaningful external adoption (0 stars, 33 downloads) and no backward-compatibility obligation. Its
central abstraction is a composite risk tier plus a review-load tier. The observational study (444 paired PRs) shows
the risk tier is inversely related to the available outcome proxy (AUC 0.357) and the load tier is no better than changed
lines (0.678 vs 0.673). Wall-clock deadlines, an FNV-1a fingerprint, optional system libgit2 and per-run source builds
undermine the determinism the product claims. Published crate versions of `prisk` (2.0.0, 3.0.0, 4.0.0) are permanent, so a 1.x line published under that name would never be selected
by default; the product name stays PRisk.

## Decision

Rebuild from the product's essential value proposition (deterministic change facts with a coverage ledger) **in place**: the repository
has no commits, so the first commit contains only the v1 baseline (`AGENTS.md`, ADRs, documentation, pilot study). The v4 sources are
reference material, not a base to modify; they are archived outside the history of the new line.

- **Name: PRisk.** The earlier working name `changefacts` is withdrawn.
- **Distribution: GitHub Releases only** (binaries, checksums, attestations). Nothing is published to crates.io under `prisk` at 1.0;
  versions 2.0.0 to 4.0.0 of that crate remain as they are (no deletion, no yank).
- Version line: the new product starts at `1.0.0` for the schema and CLI contract, tagged in the new history. Documentation states
  that crate versions 2 to 4 are the previous, unrelated line.
- Existing v4 releases and tags, wherever they exist, are not rewritten or deleted.

## Alternatives considered

- New name and repository (`changefacts`): rejected: the owner refers to the product as PRisk v1, and keeping the name removes the identity work (trademark, crate and domain checks).
- Incremental removal of unsupported features in place: rejected because the score is the load-bearing abstraction and
  compatibility has no value.
- Publish v1 as `prisk` 5.0.0: not rejected permanently; deferred until the v1 contract is released and a major-version bump on the
  existing crate is judged worth the confusion. It is a reversible release decision, not an architectural one.
- Abandon: retained as a kill criterion (external trial, post-M2), not as the default.

## Consequences

- Good: no legacy shapes; the schema, budgets and correctness gates are designed together; no identity work.
- Bad: v4 users (if any) must stay on 4.x; the README must say v1 makes no risk claim although the name suggests one.
- Remote operations (publishing, tagging, repository rules) still require explicit approval.
- **Planning system.** GitHub Issues and Milestones are the only authoritative planning system for v1 (see "Revision notes"). The
  private Backlog.md repository used for v4 is not used for v1.

## Revision notes (accepted 2026-12-15)

- **Planning system corrected (2026-12-14).** The first draft said the new `AGENTS.md` "states" that GitHub Issues and Milestones
  are the planning system, while the `AGENTS.md` of that moment still named a separate private Backlog.md repository. That
  contradiction is closed in the repository: `AGENTS.md` section 3 (commit `3d12eb5`) now states that GitHub Issues and Milestones
  are the only authoritative planning system, with no second backlog, tracker or planning repository; durable requirements,
  architecture and ADRs live in `docs/` and `docs/adr/`; `planning/` holds working notes, superseded proposals and issue drafts
  staged for publication and is neither authoritative nor published. This ADR therefore **supersedes the Backlog.md rule for v1**
  and does not depend on a future `AGENTS.md`.
- **Not yet done.** No GitHub Issues or Milestones exist yet. The drafts in `planning/github/` are unpublished, and creating the
  issues and milestones needs the maintainer's explicit instruction. Until then the working record of decisions is this directory
  and the acceptance report; the authority lies with the issues once they exist.
- The statement "the repository has no commits" describes the starting point of the rebuild, not the present state.
