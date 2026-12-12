# Clean-slate v1: proposal, plan and migration request

Status: **partly superseded on 2026-12-12**. Nothing in this document has been executed.
Product scope, languages, detector set, evidence gates, naming and milestones are superseded by
[`prisk-v1-product-definition.md`](prisk-v1-product-definition.md), [`prisk-v1-architecture.md`](prisk-v1-architecture.md) and
the rewritten [`v1-github-issues-draft.md`](v1-github-issues-draft.md) (informed by [`prisk-v1-pilot-findings.md`](prisk-v1-pilot-findings.md)).
The clean-slate decision and the v4 evidence analysis in this document remain valid. Read it as history, not as the plan. Date: 2026-12-11.
Inputs: [`prisk-v4-briefing.md`](prisk-v4-briefing.md) (cited as *Briefing*),
[`calibration-review.md`](calibration-review.md) (cited as *Calibration*), the v4 code on `main`,
and registry/ecosystem checks run on 2026-12-11 (section 12).

Evidence tags: **[V]** verified by running or reading code, **[R]** reproduced from data,
**[W]** external source, **[I]** inference or recommendation.

## 1. Decision summary

| Question | Decision (autonomous, provisional where marked) |
|---|---|
| Rebuild or fix v4? | **Rebuild** in a new repository with a new package identity. v4 is archived, not deleted. |
| Language | Stay on **Rust**. The reason is structural (single static binary, native tree-sitter, memory-safe parsing of hostile input), not historical. |
| What is v1? | A deterministic, offline **change-facts engine**: evidence-linked observations about a diff plus a mandatory coverage ledger. |
| Scores | **No composite risk score. No review-load tier. No merge-readiness claim.** v4's risk tier is inversely correlated with the only outcome proxy available (AUC 0.357, [R] *Calibration*); the load tier is no better than changed lines (0.678 vs 0.673). |
| Ordering of files/changes | Not in v1 GA. Debate DB-2 (section 9) decides whether a later minor version may add one, under a pre-registered gate. |
| Consumers | Machine-first (agents, CI, MCP), with a minimal human renderer. Debate DB-1 stress-tests this. |
| Languages at GA | TypeScript/TSX, JavaScript, Python, Go, Rust, Java. Any other file is accounted for as an explicit gap, never skipped silently. |
| Planning system | GitHub Issues and Milestones (drafts in [`v1-github-issues-draft.md`](v1-github-issues-draft.md), unpublished). Only ADRs live in `docs/adr/`. |
| Engineering standards | Mandatory and CI-enforced from M0, defined once in [`v1-AGENTS.md`](v1-AGENTS.md): strict TDD, line coverage of production code **strictly > 85%**, functional and integration tests for all user-visible behaviour, Conventional Commits, SemVer 2.0.0 with a tested compatibility contract (ADR 0009), docs in the same PR, mandatory quality gates before "done". Methods come from the existing GodMode skills (`test-first`, `quality-gates`, `code-review`, `completion-gate`); mise pins tools and runs every gate locally and in CI. |
| Destructive actions | None taken. Approval requested in section 11. |

## 2. Essential value proposition

> Given a base revision and a head revision, produce a byte-identical, schema-validated
> statement of **what changed, in structural terms, with a pointer to the evidence for every
> claim, and an explicit ledger of what was not analysed.**

Why this and not more [I]:

1. It is the only part of v4 that is both verified and uncommon. Verified: three runs on the same input
   produced byte-identical 114,439-byte JSON, 272 tests pass, the threat model is explicit [V] (*Briefing*).
   Uncommon: the neighbours either run LLMs (CodeRabbit, PR-Agent, Qodo, Greptile, Copilot review), are
   server-side and proprietary (CodeScene, Sonar), or are rule runners with no coverage ledger
   (Danger, gitStream) [W] (*Briefing*, competitor section).
2. Every claim v4 made beyond that (risk tier, review load, coherence, criticality) failed or was never
   tested. 0 of 537 study cases exercised external report ingestion; coherence is path-name matching;
   the risk tier saturates (44% of PRs "high") [V][R].
3. A facts contract is falsifiable per detector (precision/recall against a mutation corpus), which a
   composite score is not. This is what makes v1 *measurable* rather than aspirational.

Non-goals (carried over from AGENTS.md scope discipline, still correct): no merge-readiness claims, no
review prose, no scanner/test-runner replacement, no author ranking, no AI-authorship guessing.

## 3. Rationale: options considered (godmode:rationale)

| Option | Description | Verdict |
|---|---|---|
| A | Keep v4, remove unsupported metrics, continue incrementally | Rejected. The scoring model is the load-bearing abstraction (`overall` tiers, baselines, `unsupported` handling) and the Action rebuilds from source per run; removing the score touches every crate boundary, so the "fix" is a rewrite carrying legacy shapes. Cost of keeping compatibility is zero value because there is no adoption (0 stars, 33 downloads [V]). |
| B | Clean-slate rebuild, facts-not-scores, new repo and identity | **Recommended.** |
| C | Abandon, or contribute the idea to an existing tool | Rejected as default. Existing tools do not offer the deterministic + coverage-ledger + adversarial-trust combination. Kept as the kill-criterion fallback (section 8). |
| D | Thin wrapper over ast-grep/Semgrep rules | Rejected for the core: no structural diff of definitions, no coverage ledger, and rule engines do not give byte-stable cross-OS output. Their rule syntax remains a candidate for **future** user-authored detectors. |

## 4. Reuse and discard inventory

"Reuse" means read, port, or lift tests; it never means keep crate boundaries.

| v4 asset | Disposition | Why |
|---|---|---|
| Threat model invariants (`docs/security/threat-model.md`) | **Keep, become ADR 0004** | The strongest, most distinctive artifact. |
| `trusted_gh` refusing executables inside the checkout (`crates/prisk/src/main.rs:319-331`) | Port the control | Correct and cheap. |
| Git acquisition edge-case handling (shallow, submodule, binary, rename) and its tests | Port tests, reimplement | Real-world failure knowledge. |
| Tree-sitter complexity and test-weakening logic (`crates/prisk-engine/src/syntax.rs`, `test_weakening.rs`) | Port logic, replace wall-clock deadline with work-unit budgets | `Instant::now()` deadlines (`syntax.rs:434-451`) are the one verified nondeterminism source. |
| File classification rules | Port as data tables | Good seed for the inventory detector. |
| Report ingestion (`external_reports.rs`, 1020 lines) | **Defer past GA** | Unexercised on 537 cases; bounds code is reusable later. |
| Observational study sampler (hash-ranked fixed seed, fail-closed) and 444-case paired corpus | **Keep as `eval/` seed** | Reproducible (`sample_sha256` reproduces) [R]. Becomes the natural-prevalence audit input. |
| Risk tier, baselines, load tier, coherence, criticality/churn hints, provenance block | **Discard** | Unvalidated or contradicted by data. |
| FNV-1a fingerprint (`orchestrate.rs:614`) | **Discard** | Not collision-resistant; replace with SHA-256 over canonical bytes. |
| Python PR publisher (`scripts/pr_review.py`, `pr_presentation.py`) and Cloudflare docs publication | **Discard** | Outside the narrowed scope; adds a second language and a second trust surface. |
| Study tooling (`scripts/v4_*.py`, ~1800 lines) | Port to `eval/` only what the new gates need | Keep the pre-registration discipline, not the code. |
| TASK-111 (labelled calibration) | **Discard as framed** | Blocked because the owner cannot recruit reviewers [V]. Replace with outcome proxies that need no recruits (section 7). |

## 5. Target architecture (summary; decisions in `docs/adr/`)

```
repo: base rev + head rev  ──►  acquire (vendored libgit2, no git subprocess, no hooks/filters)
                                  │
                                  ▼
                       change model: files × hunks × blobs (content-addressed)
                                  │
              ┌───────────────────┼────────────────────┐
              ▼                   ▼                    ▼
        inventory           analyzer packs        manifest/lockfile
     (classify, ledger)   (tree-sitter, per lang)     detectors
              └───────────────────┼────────────────────┘
                                  ▼
          facts[]  { id, detector, version, file, span, evidence, measured_values }
          coverage[] { file, reason ∈ {analysed, unsupported, binary, too_large, budget, parse_error, …} }
                                  ▼
                 canonical serialisation (sorted, UTF-8, no floats) ──► SHA-256 digest
                                  ▼
             CLI · JSON Schema · MCP server (rmcp) · GitHub Action (prebuilt, verified)
```

Contract rules [I]:

- **Total accounting.** Every changed path appears in `coverage[]` exactly once. Property-tested.
- **No floats, no timestamps, no host data, no map-order dependence** in the canonical output.
- **Budgets are work units** (bytes parsed, nodes visited, files) so budget exhaustion is deterministic.
  Wall-clock is only a non-semantic kill switch that fails the run loudly instead of emitting different data.
- **Detector = definition + fixtures + version + measured precision.** A detector without all four cannot be registered.
- **Policy only from the protected base** and **never execute the change under review** (v4 invariants 1-5 retained).
- **Git backend** (provisional, resolved by spike M0-04): `git2` with `vendored-libgit2` (feature exists in 0.21.0 [W]) so the libgit2 used is pinned and not discovered by `pkg-config`; a `gix` (0.91.0 [W]) spike compares determinism, size and diff fidelity. No debate needed: the spike is cheap and decisive.

## 6. v1 scope: detectors (initial set)

Each emits measurements and spans, never a verdict.

1. **Inventory**: language, role (source/test/docs/config/lockfile/generated/vendored/binary), size, rename/copy.
2. **Definition delta** (tree-sitter): functions/types/exports added, removed, signature-changed, body-changed.
3. **Public surface delta**: change to exported names per language convention.
4. **Test-weakening**: removed assertions, added skip/ignore markers, deleted test files, loosened expectations.
5. **Dependency delta**: manifest additions/removals/version changes; manifest without lockfile change and the reverse.
6. **Execution-surface touch**: CI workflows, build scripts, install hooks, permission/ownership files (explicit rule list, versioned).
7. **Complexity delta**: per-definition cyclomatic/nesting counts before and after, as integers.
8. **Coverage ledger** (not optional).

## 7. Measurable acceptance criteria for v1 GA

| # | Criterion | Measurement |
|---|---|---|
| AC1 | Determinism | Zero byte difference on Linux/macOS/Windows for 500-case corpus, 3 runs each, CI-enforced. |
| AC2 | Total accounting | 100% of changed paths in `coverage[]` (property test, 10k generated changesets). |
| AC3 | Detector correctness | Per detector: precision ≥ 0.98 and recall ≥ 0.90 on a mutation-generated conformance corpus (seeded real transformations on real repos). |
| AC4 | Natural precision | Per detector: ≥ 90% precision on 50 randomly sampled real firings from the paired corpus, adjudicated by two reviewers with documented protocol (agent adjudication allowed, human spot-check ≥ 20%). |
| AC5 | Non-saturation | No single "headline" fact class fires on > 25% of natural PRs. |
| AC6 | Performance | p95 ≤ 2 s for a 500-file / 20k-line change on a reference runner; peak RSS ≤ 512 MiB via work-unit budgets. |
| AC7 | Interface | 100% of outputs validate against the published JSON Schema; compact agent mode ≤ 8 KiB for the median PR. |
| AC8 | Adoption friction | Action cold start < 15 s using a prebuilt, signature-verified binary (no build from source). |
| AC9 | Robustness | Fuzz + decompression-bomb + pathological-nesting corpus: no panic, no unbounded memory, gap emitted. |
| AC10 | Supply chain | Tag ruleset in force, actions pinned by SHA, `cargo deny` clean, build provenance attestation on releases. |
| AC11 | Utility (kill gate, post-M3) | Seeded-defect agent study: agents given facts miss fewer seeded defects than agents given the raw diff, by a pre-registered margin (section 8). |
| AC12 | Engineering standards (continuous, from M0) | On every PR to `main`, as required checks: all gates in `v1-AGENTS.md` section 10 pass; production line coverage strictly > 85% (integer comparison, `covered*100 > 85*total`) and above the ratchet floor; every user-visible behaviour has a functional test and every boundary an integration test; every commit and the PR title are Conventional Commits; the compatibility snapshot (CLI, JSON Schema, golden outputs) is additive-only unless a breaking marker is present; docs build strict with generated references and examples checked. Each gate is proven by a deliberate-violation case (M0-08 to M0-16). |

Post-GA (not claims at GA): a revert-based outcome study (SZZ-like, no human recruitment) to test whether any fact class predicts
later reverts or fixes beyond size.

## 8. Milestones, gates and kill criteria

| Milestone | Outcome | Gate |
|---|---|---|
| **M0 Foundations** | New repo, ADR set accepted, mise-pinned dev environment, CI with the full engineering gate set (3-OS tests, strict coverage, Conventional Commits, SemVer/compat, docs, workflow lint), test infrastructure, issue forms/PR template, rulesets, supply-chain controls, eval harness skeleton, spikes (git backend, tree-sitter ABI/version matrix) | ADRs 0001-0009 accepted; spike decisions recorded; **AC12 demonstrated: every gate is a required check and fails on a deliberate violation** |
| **M1 Core and determinism** | Acquisition, change model, canonical serialiser, inventory, coverage ledger | **Go/no-go**: AC1 and AC2 pass. If cross-OS byte identity cannot be achieved at reasonable cost, the product premise is dead: stop. |
| **M2 Detectors and packs** | Detectors 2-7 across the six languages; mutation corpus | AC3, AC9 pass |
| **M3 Interfaces and distribution** | JSON Schema, CLI, MCP server, Action with prebuilt binaries, attestations | AC6, AC7, AC8, AC10 pass |
| **M4 Evidence and GA** | Natural-precision audit, prevalence audit, seeded-defect agent study, security review | AC4, AC5, **AC11** pass → tag 1.0.0 |

Kill / pivot criteria [I]:

- M1 fails AC1 → stop.
- M4 AC11 fails (facts do not help agents beyond the raw diff) → do **not** ship GA as a product claim; publish as a determinism-focused library/CLI only and re-run DB-1 with the new evidence.
- No external user or agent integration is willing to try it after M3 → re-run DB-1 before spending M4.

AC11 protocol (pre-register in an ADR-linked issue before running): ≥ 60 PRs with seeded defects (mutations
inserted by script into real merged PRs), agents of two families with the raw diff vs raw diff + facts, 3 seeds each; success = defect
detection rate difference ≥ +10 points, 95% bootstrap CI lower bound > 0. Evaluator model family differs from the generator family.

## 9. Debates recommended

Only decisions with credible competing approaches that current evidence cannot settle. The git backend, the repository
name, and Rust vs another language are **not** debates: they are decided by spike or by the constraints above.

### DB-1: Primary wedge and consumer

- Competing approaches: (a) **Agent/CI-facing deterministic facts** (machine-first schema, MCP, minimal human text);
  (b) **Reviewer-facing PR summary** (a human sees a rendered comment, competing with CodeScene/gitStream UX);
  (c) **Library/rule-pack** embedded in others' tools.
- Why evidence cannot resolve it: zero adoption data; the only outcome data (*Calibration*) tests the score, not the facts;
  no study of whether agents or reviewers use such facts.
- **Provisional recommendation: (a)**, with a minimal renderer so humans can inspect. Reasons: LLM reviewers dominate the human-reviewer UX category;
  deterministic, schema-stable facts are a complement they lack; (a) is testable by AC11 without recruiting reviewers
  (the constraint that killed TASK-111). Weakness: demand is unproven.
- Decision owner outcome used: provisional (a) is built; the debate result can reorder M3 only.

Ready-to-run prompt:

```
You are two independent senior reviewers (A and B) debating a product decision. Do not seek consensus for its own sake.
Round 1: each writes a position (max 400 words) on the question below, citing only the evidence provided.
Round 2: each attacks the other's strongest claim with a concrete falsifier.
Round 3: each states its final recommendation, confidence (0-1), and the cheapest experiment that would flip it.
Question: PRisk v1 is a deterministic, offline "change facts" engine (structural observations about a diff + a coverage ledger,
no scores). Which wedge should v1 optimise: (a) agent/CI-facing JSON + MCP, (b) a human-reviewer-facing PR summary, or (c) an embeddable
library? Evidence: [attach docs/reviews/prisk-v4-briefing.md, docs/reviews/calibration-review.md, docs/reviews/prisk-v1-clean-slate-proposal.md].
Constraints: no human reviewers can be recruited; one maintainer; Rust; GA requires measurable acceptance criteria AC1-AC12.
Output: a table of options x criteria (time-to-first-user, testability without recruits, differentiation vs LLM reviewers,
maintenance load), a recommendation, and what evidence from M1-M3 would change it.
```

### DB-2: Whether v1.x may emit any attention ordering

- Competing approaches: (a) **facts only** (no ordering, ever, until proven); (b) a **simple transparent ordering** (e.g. by diff size or by
  count of structural facts) clearly labelled as a heuristic; (c) a learned/calibrated model.
- Why evidence cannot resolve it: v4's ordering failed (AUC 0.357) but the proxy is weak (inline-comment counts, 5 change-requests in 444)
  and a changed-lines baseline reaches 0.673; it is unknown whether reviewers' attention is *the right* target at all.
- **Provisional recommendation: (a) for 1.0.** Permit (b) only in a later minor version if it beats the changed-lines baseline by a
  pre-registered margin (lower CI bound of AUC lift ≥ +0.03) on a held-out set, and is labelled as "ordering by X", never "risk".
  (c) is out of scope.

Ready-to-run prompt:

```
Two independent analysts (A, B) debate: should PRisk v1.x ever emit an ordering of files/changes for reviewer attention?
Positions to defend or refute: (a) never in 1.0, facts only; (b) allow a simple, transparent, labelled ordering once it beats a
changed-lines baseline by a pre-registered margin; (c) a learned model.
Evidence: calibration-review.md (risk-tier AUC 0.357, load-tier 0.678, changed-lines 0.673, 444 paired PRs, proxy = inline comments,
5 change-requests), and the proposal. Round 1: positions (400 words). Round 2: each proposes the strongest falsifier of the other.
Round 3: final recommendation, the minimum pre-registration (outcome, margin, sample size, holdout), and the harm if wrong.
Flag any step that relies on the proxy being valid.
```

## 10. Risks

| Risk | Likelihood | Mitigation |
|---|---|---|
| Facts are unwanted (no demand) | Medium-high | AC11 kill gate; DB-1; M3 external trial before M4 spend. |
| Tree-sitter grammar drift between pinned versions (typescript 0.23.2 last updated 2024-11, java 0.23.5 2024-12 [W]) | Medium | Pin versions, grammar ABI test in CI, vendor corpus snapshots; budget a grammar-upgrade task each milestone. |
| Cross-OS byte identity harder than expected | Low-medium | M1 go/no-go; canonical serialiser forbids floats/maps; early Windows CI. |
| Single-maintainer bus factor (43 of 51 v4 commits by one human [V]) | High | ADRs, small scope, schema-first interfaces; accept it as a known project risk. |
| Metric/claim creep returning | Medium | ADR 0002 and ADR 0007 make "no detector without measured precision" a registry-level invariant. |
| Name/trademark collision on the new identity | Low-medium | Trademark and GitHub-org check before approval of identity (M0-01). |
| Crate name `prisk` permanently occupied by 4.x | Certain | Yank does not delete [W]; new identity avoids version-number confusion. |

## 11. Migration plan and approval request

All steps are reversible unless stated. **No step has been executed.** The first
approval is requested only for the actions marked ▶.

| Step | Action | Reversible | Needs approval |
|---|---|---|---|
| 0 | Commit this proposal, the ADRs (status `proposed`), and the issue drafts to a **branch** of the current repo (no merge to main) | Yes | No (docs only; will be done on request) |
| 1 | Create a new repository (working name in section 12) under the same owner; push only the ADRs, README, licence, root `AGENTS.md` (from [`v1-AGENTS.md`](v1-AGENTS.md)), `mise.toml`/`mise.lock`, and CI skeleton | Yes (can delete the new empty repo) | ▶ Yes |
| 2 | Create labels, milestones M0-M4 and publish the issues from `v1-github-issues-draft.md` in the **new** repo | Yes (issues can be closed/deleted) | ▶ Yes |
| 3 | Add to the old repo a final README notice, a `SUPERSEDED.md`, and the 4.x line marked "unmaintained" | Yes | ▶ Yes |
| 4 | **Archive** the old GitHub repo (read-only) | Yes (unarchive) | ▶ Yes |
| 5 | Publish a final crates.io 4.x patch whose README points to the new identity; do **not** yank (yank removes from resolution and does not delete data [W]; it would break pinned users for no benefit) | **No** (a published version is permanent) | ▶ Yes |
| 6 | Delete old crates from the workspace | n/a: the old repo is archived intact, nothing is deleted | Not applicable |
| 7 | Rewrite Git history | **Not recommended and not planned** | Would require separate approval |
| 8 | Delete GitHub releases/tags | **Not recommended and not planned** | Would require separate approval |
| 9 | Delete the old repository | **Not recommended**; archive gives the same outcome without loss | Would require separate approval |

Approval requested (explicit): steps **1, 2, 3, 4, 5**, in that order, step 5 last and only after
M1 passes the go/no-go gate (so a premise-killing result does not leave a published redirect to a dead project).
Steps 1-4 may be approved now; step 5 is deferred by recommendation. Steps 7-9 are recommended against.

Repository rule conflict to note: `AGENTS.md` here says planning lives in a private Backlog.md repo and forbids planning documents in
the repository. The product owner's new instruction (GitHub Issues/Milestones authoritative, ADRs in `docs/adr/`) supersedes it for the
**new** repository; the new repo's `AGENTS.md` ([`v1-AGENTS.md`](v1-AGENTS.md), task M0-02) says so, and keeps `docs/adr/` for architectural decisions only (engineering process lives in `AGENTS.md`). In this repository the drafts stay under `docs/reviews/` only until step 0 is approved.

## 12. Identity and verification notes

- Registry check on 2026-12-11: `prisk` is taken on crates.io; these names returned "not found" [W]: `changefacts`, `diffledger`,
  `deltaledger`, `patchlens`, `diffsense`, `changelens`, `reviewmap`, `diffbrief`, `changebrief`, `deltafacts`, `diffwatch`, `hunkwise`,
  `patchfacts`, `diffatlas`. Trademark, GitHub org/repo and domain availability were **not** checked.
- **Provisional working name: `changefacts`** (describes the contract, avoids "risk"). Binary `changefacts`; schema id `changefacts/1`.
  Decision is cheap to revisit in M0-01 before step 1 is approved.
- Dependency versions verified 2026-12-11: tree-sitter 0.27.2, tree-sitter-typescript 0.23.2, -go 0.25.0, -java 0.23.5, -rust 0.24.2,
  -python 0.25.0, -javascript 0.25.0, git2 0.21.0 (feature `vendored-libgit2`), gix 0.91.0, rmcp 3.13.0 (Apache-2.0), jsonschema 0.65.0, insta 1.49.0.
  Grammar crates depend on `tree-sitter-language ^0.1`; compatibility with core 0.27 must be proven in spike M0-05, not assumed.

## 13. Evidence index

- `docs/reviews/prisk-v4-briefing.md`: verified v4 inventory, determinism tests, competitor table.
- `docs/reviews/calibration-review.md`: AUCs, caveats, corpus provenance.
- `crates/prisk-engine/src/syntax.rs:83-97` (language support), `:434-451` (deadline), `crates/prisk-engine/src/coherence.rs`, `crates/prisk-engine/src/external_reports.rs`, `crates/prisk/src/main.rs:235-331`, `crates/prisk/src/orchestrate.rs:614`, `action.yml`, `docs/security/threat-model.md`.
- `study/public-review-cases.json`, `study/public-review-observed-results.json` (on `main`).
- External: Cargo Book, `cargo yank` (yank "does not delete any data") [W]; crates.io metadata API queried 2026-12-11 [W].
