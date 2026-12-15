# PRisk v1: product definition

Status: **recommended, pending owner approval before any build work**. Date: 2026-12-12. Supersedes the product sections of
[`prisk-v1-clean-slate-proposal.md`](prisk-v1-clean-slate-proposal.md) where they differ (section 2 lists every change).
The clean-slate decision itself is settled and is not reopened here.

Inputs: [`prisk-v1-pilot-findings.md`](prisk-v1-pilot-findings.md) (new public-PR pilot, 300 PRs),
[`calibration-review.md`](calibration-review.md) (v4 study), [`prisk-v4-briefing.md`](prisk-v4-briefing.md), the previous v1
proposal, ADRs 0001 to 0009 (amended in this change set), and `../backlog` (reference only).
Evidence tags: **[R]** reproduced by the pilot, **[V]** verified by running or reading code in this session, **[W]** external source,
**[I]** inference.

## 1. The recommendation in one paragraph

PRisk v1.0 is a **deterministic, offline command-line tool that states, for a base and head revision, what a pull request
contains and what it was unable to analyse**. It reports file roles and the real production-code share of a change, dependency and
CI/build-surface changes, definition-level changes and test weakening in TypeScript/JavaScript and Python, and a ledger that accounts
for every changed path. It emits **facts, not scores and not an ordering**. It is built for the people who write automation around pull
request diffs (agent harnesses, CI and platform engineers) and renders a minimal text view for humans. It claims correctness and
determinism, and nothing about defects, risk, review priority or usefulness until independent evidence exists.

## 2. What changed relative to the previous v1 proposal, and why

| Topic | Previous proposal | This definition | Evidence for the change |
|---|---|---|---|
| Identity | New name (`changefacts`), new repository | **Name stays PRisk**; the repository is already reinitialised; no crates.io publication under `prisk` | Owner decision on the clean slate; crates.io already holds `prisk` 2.0.0, 3.0.0, 4.0.0, so a 1.x line would never be resolved by default [V: crates.io API, 2026-12-12] |
| Languages at 1.0 | Six (TS, JS, Python, Go, Rust, Java) | **TypeScript/TSX + JavaScript, and Python**; every other language is a named ledger gap | Largest ecosystems (Octoverse 2025) and most of what coding agents touch (AIDev: TS/TSX/JS about 57%, Python 17.5% of agentic source files) [W]; pilot shows language packs cannot cover most PRs anyway, so breadth is not the lever [R] |
| Detectors | Seven plus ledger, including complexity delta and public-surface delta | Inventory with role split, dependency/lockfile, execution surface, definition delta, test weakening, ledger. **No complexity delta, no public-surface delta** | Complexity did not beat changed lines on any outcome [R]; public-surface needs per-language export semantics with no demand evidence |
| Conformance gate | Mutation-generated corpus, precision >= 0.98 and recall >= 0.90 | Fixture suite, differential oracle where one exists, natural-precision audit of firings (at least 48 of 50 correct) | Factual detectors need correctness evidence, not defect-prediction metrics; a mutation generator is heavy infrastructure for facts that can be checked against an oracle |
| Prevalence cap | No fact class on more than 25% of PRs | Dropped; prevalence is reported, not gated | A factual observation may legitimately be common; the cap was a guard for alerts, which v1 does not emit |
| Utility gate | Seeded-defect agent study blocks 1.0 | **Utility is not claimed at 1.0**; the study gates the *claim*, not the release | A costly LLM study should not delay a correct, deterministic tool; making no claim is cheaper and safer |
| MCP server | In M3 | Post-1.0, gated by external-trial feedback | A shell-callable CLI with a published schema is already usable by agents; MCP without demand evidence is speculative infrastructure |
| Configuration | Policy from the base branch | **No configuration file in 1.0**, only explicit flags | Smallest trust surface; invariant 4 is trivially satisfied; add policy when a detector needs it |
| Git spike | Compare `git2` with `gix` | `git2` + `vendored-libgit2`, decided; `gix` revisited only if it blocks | Spike evidence below; a second backend evaluation is cost without a decision at stake |
| Evidence milestone | M4 as a release gate | Moved to a post-1.0 milestone with a sized study design | Pilot gives the sample size (section 11 of findings) and shows 1.0 needs none of it |

Verified in this session while deciding **[V]**: the six tree-sitter grammar crates parse a sample cleanly with tree-sitter 0.27.2
(`typescript` 0.23.2 and `java` 0.23.5 report ABI 14, the others 15); `git2` 0.21.0 with `vendored-libgit2` builds in 17 s to a
1.3 MB binary; libgit2 cannot read blobs that are absent from a blobless clone (`object not found`), whereas the `git` CLI fetches them
on demand. v1 therefore requires full objects for both revisions and reports a missing object as an explicit acquisition error and
`object_unavailable` ledger gap, never as an empty diff.

## 3. Problem, users and use cases

**Problem.** Anyone (or anything) reading a pull request starts from a text diff and a line count. The pilot shows the line count
overstates production code by a median factor of 1.9 and a p90 of 11.6, 27% of PRs contain no production-code line at all, and a
tool that silently ignores what it cannot parse reports a clean result on 10% of PRs with a coverage gap [R]. There is no tool that
gives a **byte-stable, schema-validated, offline** statement of structure with an **accounting of what was not analysed**. Existing
tools either run LLMs (non-deterministic, hosted), run server-side behavioural analysis on 30+ languages (CodeScene, proprietary), or
are rule runners where the user writes every check (Danger, gitStream) [W: briefing section 5; the "no coverage ledger elsewhere"
statement is unverified because the search was not exhaustive].

**Primary user.** An engineer who builds automation that reads PRs: an agent-harness or CI/platform author who needs facts a program
can trust and compare run to run.
**Secondary user.** A human reviewer or maintainer who wants a one-screen, honest summary and the list of what was not analysed.
**Non-user.** Anyone wanting a verdict, a risk number or "is this safe to merge".

**Use cases at 1.0.**

1. CI step: `prisk facts --base <rev> --head <rev>` emits JSON as an artifact; a downstream step or agent reads the schema.
2. Agent pre-read: an agent receives the facts (role split, dependency and CI-surface changes, changed definitions, ledger) alongside or
   instead of the raw diff, and knows which files PRisk could not analyse.
3. Reviewer summary: `--format text` prints the same facts for a human, derived only from the JSON.
4. Audit trail: the output digest identifies the exact tool, rule and grammar versions that produced the facts.

## 4. v1.0 scope: facts and detectors

Every fact carries: id, detector name and integer version, path(s), spans in base and head where applicable, evidence references (not
copied prose), and integer or enum values. Nothing carries a severity or a verdict.

| Detector | Facts | Applies to | Why in v1 |
|---|---|---|---|
| `inventory` | Per path: status (added, modified, deleted, renamed, copied, type-changed), old path, role (code, test, docs, lockfile, manifest, ci, data, generated, vendored, binary, other), language by extension, lines added and deleted. Summary: lines by role, production-code share (integer permille) | All files | Pilot: production code is 19.9% of changed lines; median PR has 8 production lines and 34.5 total [R]. The strongest observation, language-agnostic |
| `manifest` | Manifest touched, lockfile touched, lockfile changed without manifest, manifest changed without lockfile; dependency added, removed, version changed for `package.json`, `pyproject.toml`, `requirements*.txt` | Filename table (all ecosystems), dependency delta only for the listed formats | Manifest touched in 8.0% and lockfile without manifest in 0.7% of pilot PRs [R]; consequential and cheap to verify |
| `execution_surface` | CI workflow files, build scripts, container files, install-time script entries (`preinstall`, `postinstall`), hook directories, ownership files touched | Versioned rule list | CI touched in 4.7% [R]; these files run with privileges, so their changes are the facts security-minded consumers want |
| `definitions` | Function, class, method, and exported-name added, removed, signature changed, body changed | TS/TSX, JavaScript, Python packs | What an agent most needs from a diff beyond lines; checkable against an oracle |
| `test_weakening` | Test file deleted, assertion removed, skip/only/xfail marker added, expectation loosened (explicit rule list) | TS/JS and Python packs | Ported from v4's verified rule set; rare (0.3% in pilot) so precision matters more than volume |
| `ledger` | One entry per changed path: disposition `analysed`, `inventory_only`, `unsupported_language`, `binary`, `too_large`, `budget_exhausted`, `parse_error`, `submodule`, `symlink`, `object_unavailable`; a reason code and counts | All files | Invariant 3. Mandatory, never empty-by-omission |

Not in 1.0, each with a reason: complexity delta and any complexity score (no lift over lines, section 5 of the findings; reserve for a
study-backed later version); public-surface delta; report ingestion (SARIF, LCOV, JUnit) because v4 never exercised it on 537 cases
[R]; coherence, criticality and churn hints; PR-comment publishing; MCP server; policy files.

## 5. Facts only, or a minimal prioritisation engine?

| Criterion | Facts only | Minimal deterministic review-priority ordering |
|---|---|---|
| Evidence that the ordering is better than a free baseline | n/a | **None.** Every signal lands at AUC 0.58 to 0.71 for review outcomes, none separates from changed lines; changed lines alone gives 0.67, which replicates v4's 0.673 on a disjoint sample [R] |
| What the ordering would be | n/a | Ordering by size or by production-code lines: what `git diff --stat` already gives; no differentiation |
| Falsifiability | Each fact checkable against an oracle or by audit | Only against a proxy (inline comments) that measures reviewer behaviour, not risk |
| Harm if wrong | A missed fact is visible in the ledger | An ordering is interpreted as "the first files matter, the rest do not", which pushes attention away from where defects are |
| Differentiation | Determinism, ledger, role truth | Reproducible by any script |
| Cost | Lowest | Adds a ranking semantics to the contract that must then be versioned |
| Supporting literature | n/a | Order does change attention [W: Fregnan et al. 2022], so ordering is *consequential*, which is exactly why it must not be shipped unvalidated |

**Recommendation: facts only.** The role partition (code, test, docs, lockfile, generated and so on) gives consumers the structure to
order or skip for themselves without PRisk asserting an order. If a later pre-registered study (findings, section 9) shows a signal whose
lower interval bound of AUC lift over changed lines is at least +0.03 on a sealed set, an `order` field can be added as a minor,
additive, explicitly labelled feature. No debate is needed: the pilot already settles the 1.0 decision, and the previous proposal's
DB-2 is closed.

## 6. Languages

Supported at 1.0 with analyzer packs: **TypeScript (including TSX), JavaScript (including JSX, `.mjs`, `.cjs`), Python.**

| Language | 1.0 | Planned | Rationale |
|---|---|---|---|
| TypeScript, JavaScript | pack | | Octoverse 2025: TypeScript the most used language on GitHub by contributors, JavaScript third; AIDev agentic PRs: TS/TSX/JS about 57% of source files [W] |
| Python | pack | | Second by contributors; 17.5% of agentic source files [W] |
| Rust, Go | role and ledger only | 1.1 packs | Rust is the project's own language, which makes dogfooding possible through the language-agnostic detectors immediately |
| Java, C#, others | role and ledger only | by demand | Named in the ledger as `unsupported_language`, never skipped |

The pack abstraction is proven by having two unrelated grammars (ECMAScript and Python) ship together, which is the minimum that tests
whether the abstraction generalises (ADR 0006).

## 7. Output contract and coverage semantics

Schema id `prisk-facts/1` (JSON Schema 2020-12, published). Sketch (non-normative; the schema is normative):

```json
{
  "schema": "prisk-facts/1",
  "tool": { "name": "prisk", "version": "1.0.0", "rules": {"roles": 1, "execution_surface": 1}, "packs": {"typescript": "...", "python": "..."} },
  "input": { "base": "<40-hex>", "head": "<40-hex>", "merge_base": "<40-hex>" },
  "ledger": [ { "path": "src/a.ts", "old_path": null, "status": "modified", "role": "code", "language": "typescript",
                "added": 12, "deleted": 3, "disposition": "analysed", "reason": null } ],
  "facts": [ { "id": "definitions/1:src/a.ts:function:parse", "detector": "definitions", "detector_version": 1,
               "kind": "function_signature_changed", "path": "src/a.ts", "base_span": [10, 22], "head_span": [10, 24],
               "values": { "params_before": 2, "params_after": 3 } } ],
  "summary": { "files": 1, "lines_by_role": {"code": 15}, "production_code_permille": 1000, "gaps": 0 },
  "digest": "sha256:..."
}
```

Rules:

- **Total accounting.** Each changed path appears in `ledger` exactly once; summaries are derived from the ledger.
- **Gaps are data, not errors.** A skip, size bound, parse failure or unsupported language produces a ledger entry with a reason; the
  process still exits 0. `--fail-on-gaps` makes gaps exit 5 for CI users who want them to fail.
- **Exit codes:** 0 facts written (gaps allowed); 2 usage error; 3 input error (unknown revision, missing objects, not a repository);
  4 aborted by the kill switch (no output written); 5 gaps present with `--fail-on-gaps` (output written); 1 internal error.
- **Compare range:** the diff is `merge_base(base, head)` to `head` (pull-request semantics), recorded under `input`.
- **Untrusted strings.** Every string that originates in the repository (paths, identifiers) sits in a schema-declared untrusted
  position; the text renderer marks and escapes it; the output never embeds file content or comments as free text.
- **Canonical bytes.** UTF-8, keys sorted, arrays in a stated total order, integers only, no timestamps, no host paths or environment data.
  `digest` is SHA-256 over the canonical bytes with the `digest` field omitted.
- **Versioning.** Additive changes (new optional fields, new fact kinds, new ledger reasons) are minor; changing or removing anything is major
  (ADR 0009). Consumers must ignore unknown fact kinds.

## 8. Guarantees: security and determinism

Determinism (ADR 0003, verified by CI): identical `(base, head, tool version, grammar and rule versions)` produce identical bytes on
Linux, macOS and Windows; budgets are work units; wall-clock is only a kill switch that produces no output; concurrency never affects order.
Security (ADR 0004): the revisions are read through an in-process library, never checked out; no hook, filter, textconv, build, script or
test from the analysed repository runs; symlinks are recorded and not followed; hostile input (decompression bombs, deep nesting, huge
files) ends in a ledger gap or exit 3/4, never a panic or unbounded memory; no network access at all; no telemetry; `unsafe_code`
forbidden; `unwrap`/`expect` linted. What is **not** guaranteed: that any fact is complete for languages without a pack, and that the
facts say anything about quality.

## 9. Explicit non-goals

No risk score, review-load tier, merge-readiness claim, review prose, author or reviewer ranking, AI-authorship detection, defect
prediction, file ordering, scanner or test-runner replacement, auto-fix, hosted service, accounts, telemetry, plugin loading, PR-comment
bot, LLM calls of any kind. Not in 1.0 but possible later: MCP server, more packs, report ingestion, ordering (only through the gate in
section 5).

## 10. Functional acceptance criteria for 1.0

| # | Criterion | Verified by |
|---|---|---|
| A1 | Determinism: byte-identical output across Linux, macOS, Windows, on three runs each, over a pinned corpus of at least 100 changesets (generated fixtures plus pinned public PRs) | Cross-OS CI job; negative case with injected nondeterminism |
| A2 | Total accounting: every changed path appears exactly once in the ledger | Property test over generated changesets; functional test on real fixtures |
| A3 | Per-detector correctness: required fixture categories pass, differential oracle agrees where one exists (line counts against `git diff --numstat`, renames against git's detection with the pinned similarity), natural-precision audit of 50 random firings from the pilot corpus has at least 48 correct | Test suites; audit sheets with seed committed |
| A4 | Role accuracy: at least 95% of 300 randomly sampled pilot files classified into the correct role | Audit with documented protocol (agent adjudication plus at least 20% human spot-check) |
| A5 | Robustness: fuzz, decompression-bomb and deep-nesting corpus never panic or exceed the memory bound and each yields a gap or exit code per contract | Fuzz smoke in CI, fixtures |
| A6 | Interface: 100% of outputs on the corpus validate against the published schema; exit codes as documented | Functional tests on the built binary |
| A7 | Performance: p95 at most 2 s and RSS at most 512 MiB on a 500-file, 20k-line change on the reference runner | Benchmark gate |
| A8 | Distribution: Action cold start under 15 s using a prebuilt binary whose checksum and build attestation are verified; no build from source | Integration test, negative case with a tampered artifact |
| A9 | Supply chain: SHA-pinned actions, `cargo deny` clean, tag ruleset, provenance attestation | CI gates, recorded violation cases |
| A10 | Engineering standards from M0, continuously: TDD evidence, production line coverage strictly above 85% (integer test `covered*100 > 85*total`) plus ratchet, functional and integration tests, Conventional Commits, SemVer compatibility check, docs gate | The gates in `v1-AGENTS.md` section 10, each shown to fail on a deliberate violation |
| A11 | External trial: maintainer-run on at least two public repositories, findings written | Findings document; may reorder post-1.0 work, never changes 1.0 claims |

**A5, revised 2026-12-15** (approved by the maintainer on 2026-12-15 as the v1.0.0 baseline; the A5 row above is the original wording, was not met as written and is not claimed to be met unchanged; that history is kept). Revised: untrusted input cannot crash, hang or exhaust the tool silently, and every known residual is documented, shown by (a) a bounded deterministic robustness workload with regression fixtures on every pull request, (b) a bounded fuzz smoke of five targets on every pull request under explicit resource limits, (c) an extended campaign of all six maintained targets before release with no crash, timeout, out-of-memory or sanitizer finding and a scheduled campaign configured, (d) a fail-closed wall-clock limit enforced by a supervising process, and (e) every known dependency defect documented with its disposition. It does not claim that no crashing, hanging or exhausting input exists. Full wording, evidence and residuals: `docs/architecture/fuzzing.md` ("Revised A5 criterion").

**A4, deferred 2026-12-15** (maintainer decision): the human spot-check is not done before v1.0.0. A4 is recorded as incomplete, independent human validation is not claimed, and the role figure is reported only as model-adjudicated agreement.

## 11. What may be claimed, and the evidence required

| Claim class | Example | Evidence required | Status at 1.0 |
|---|---|---|---|
| Factual | "These files changed; this is a manifest; this function's signature changed" | Fixtures, oracle, audit (A3, A4) | **Claimed** |
| Determinism | "Same inputs give identical bytes on every supported OS" | A1 in CI | **Claimed** |
| Accounting | "Everything not analysed is listed" | A2 property test | **Claimed** |
| Security posture | "Never executes analysed code" | Hostile-repo tests, trust-boundary review | **Claimed** with the review recorded |
| Ranking or prediction | "Review these files first", "this PR is riskier" | Pre-registered, sealed, out-of-sample, beats changed lines by a stated margin (findings, section 9) | **Not claimed**; no such feature exists |
| Utility | "Agents or reviewers do better with these facts" | Separate pre-registered study | **Not claimed** |
| Factual-detector quality metrics | Precision and recall of predicting defects | Never required, never reported: a factual observation is judged on correctness only | Out of scope by design |

## 12. Positioning

"Deterministic, offline facts about a pull request, with an honest list of what was not analysed." Against LLM reviewers: not an LLM,
no data leaves the machine, same input same bytes. Against CodeScene and SonarQube: no server, no score, open source, smaller and
narrower. Against Danger and gitStream: opinionated built-in facts and a coverage ledger instead of user-written rules. The name
"PRisk" suggests a risk score; the README states that v1 makes no risk claim, and renaming is a reversible later decision if the
mismatch hurts adoption.

## 13. Risks and uncertainty

| Risk | Level | Handling |
|---|---|---|
| Demand for facts is unproven (zero adoption data) | High | External trial A11 before 1.0; debate DB-1 below; scope kept small so a wrong bet is cheap |
| Facts are too thin to matter without a ranking | Medium | The role split and ledger are the demonstrated value; ordering is reachable additively if the study supports it |
| Heuristic role rules are wrong on unusual repositories | Medium | A4 audit; ledger records the role rule version; disputes are fixable as data |
| Grammar crates for TypeScript are old (0.23.2) | Low-medium | ABI check in CI; grammar upgrades versioned and re-audited |
| One maintainer | High | Small scope, ADRs, schema-first |
| Name implies risk scoring | Low | README statement; reversible |

## 14. Decision register

| Decision | Resolved by | Needs debate? |
|---|---|---|
| Facts only, no ordering at 1.0 | Pilot evidence | No |
| Languages TS/JS and Python | External usage data plus pilot | No |
| Git backend | Spike result | No |
| Configuration, MCP, complexity, ingestion deferred | Scope discipline | No |
| Name stays PRisk | Owner's statement | No |
| **Primary wedge: automation consumers first or human-reviewer-facing first** | Cannot be resolved with available evidence | **Yes, optional, non-blocking** |

### Debate DB-1: primary wedge

Value: moderate. The choice affects only the order of M3 work and the packaging of the first release (text renderer and Action first,
or schema and agent examples first); M0 to M2 are identical either way. A two-model debate adds reasoning about demand, not data, so it
should run **in parallel with M0** and its outcome may only reorder M3 and the README. Provisional recommendation: automation
consumers first (schema and CLI), minimal renderer second.

Prompt for `opencode-discuss` (mode: debate, attach `docs/reviews/prisk-v1-product-definition.md`,
`docs/reviews/prisk-v1-pilot-findings.md`, `docs/reviews/calibration-review.md`):

```
Two independent senior reviewers, A and B, debate one product decision. Do not seek consensus for its own sake; cite only attached evidence.

Context: PRisk v1.0 is a deterministic, offline CLI that emits facts about a pull request (file roles with production-code share,
dependency and CI-surface changes, definition-level changes and test weakening for TypeScript/JavaScript and Python) plus a ledger
of everything not analysed. It emits no score and no ordering. Evidence: pilot of 300 public PRs shows production code is 19.9% of changed
lines and 27% of PRs have none; 10.3% of PRs have an analysis gap; no structural signal beat changed lines for review outcomes
(AUC 0.58 to 0.71, all intervals include zero); v4's score was inversely related to outcomes. Constraints: one maintainer, no ability to
recruit human reviewers, Rust, zero adoption data.

Question: which wedge should 1.0 optimise first?
 (a) automation consumers: published schema, CLI, agent-oriented examples, text renderer minimal;
 (b) human reviewers: polished text/Markdown summary and GitHub Action comment-style output first, schema second;
 (c) embeddable library for other tools first, CLI second.

Round 1: each writes a position, maximum 400 words, with a table of options against: time to first real user, testability without
recruiting reviewers, differentiation from LLM reviewers and from CodeScene/gitStream, maintenance load.
Round 2: each states the strongest falsifier of the other's position and the cheapest observation that would settle it.
Round 3: each gives a final recommendation, confidence 0 to 1, and the single piece of evidence from the planned external trial
(two public repositories) that would flip it.
Also state explicitly whether the facts-only decision (no ordering) makes any option unviable.
```

## 15. Concrete first implementation sequence

Detail and acceptance criteria per issue are in [`v1-github-issues-draft.md`](v1-github-issues-draft.md).

0. **Prerequisite P0, foundation state.** In this working tree the v4 sources (`crates/`, `scripts/`, `study/` v4 material, `.github/`
   workflows, v4 `AGENTS.md`) are still present as untracked files and there are no commits. Neither the v1 `AGENTS.md` nor ADRs
   are installed as authoritative. Issue F-01 makes the first commit contain only the v1 baseline: root `AGENTS.md` from
   [`v1-AGENTS.md`](v1-AGENTS.md), `docs/adr/`, this documentation set, licence, README, and the pilot under `study/v1-pilot/`.
   Until F-01 lands, the v1 rules are proposals and nothing is enforced.
1. **M0 Foundation**: F-01 baseline, F-02 workspace skeleton and lints, F-03 mise, F-04 CI core, F-05 test infrastructure, F-06 coverage
   gate, F-07 Conventional Commits gate, F-08 SemVer and compatibility gate, F-09 documentation gate, F-10 workflow and supply-chain lint,
   F-11 repository rules and templates. Rules go last so the checks they require already exist.
2. **M1 Walking skeleton**: C-01 canonical writer and digest (pure, first red test is a golden), C-02 change model and git acquisition,
   C-03 ledger, C-04 inventory and role split, C-05 budgets, C-06 `prisk facts` CLI, C-07 trust-boundary tests, C-08 cross-OS
   determinism, C-09 role audit. The first demonstrable output is the role split and ledger on the pilot PRs.
3. **M2 Facts and packs**, **M3 1.0 release** as in the issue plan.
4. In parallel with M0, optionally run DB-1.

Execution mode and model by issue (GodMode `model-routing`, cheapest capable): F-02 to F-10 and C-04 tables are mechanical and
well-specified, run inline with a mid-tier model and one review; F-06, F-08, C-01, C-02, C-07 are correctness-critical (coverage maths,
compat, canonical bytes, acquisition, trust boundary) and use the strongest available model with a reviewer from a different model
family for C-07 and the final release review. All work follows `test-first` (red commit before green), `quality-gates` and
`completion-gate`; independent issues in M2 (D-01, D-02, packs) can run in parallel in separate worktrees.
