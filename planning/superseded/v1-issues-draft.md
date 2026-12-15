# PRisk v1: milestones and planning items (DRAFT, unpublished)

> **Retired.** This is the historical v1 build plan (milestones M0 to M3, items F-, C-, D-, R-). Every item describes work
> that is complete, and none of it was published. It is kept as a record only. The authoritative plan is GitHub Issues and
> Milestones (see `AGENTS.md` section 3). The generator and publisher that consumed this file were removed; they remain in
> Git history.

Status: **draft, not published, replaces the previous draft**. Nothing here has been created in any tracker. Product scope is in
[`prisk-v1-product-definition.md`](prisk-v1-product-definition.md), structure in [`prisk-v1-architecture.md`](prisk-v1-architecture.md),
decisions in `docs/adr/`, and engineering rules (defined once) in [`v1-AGENTS.md`](v1-AGENTS.md). Item ids (`F-01`) are draft labels.
The same items fit the private Backlog.md repository or GitHub Issues (`v1-AGENTS.md` section 3).

Labels: `type:feature`, `type:spike`, `type:eval`, `type:security`, `type:docs`, `type:chore`, `gate`, `adr`, `kill-criterion`,
`debate`, `breaking`, `semver:none|patch|minor|major`.

## Standard acceptance block (applies to every item)

- **Tests**: the red test(s) are named and committed first (bug: reproducing test as its own commit). Each user-visible behaviour has a
  functional test (built binary, fixture repository); each boundary it crosses has an integration test. Property or golden tests where
  the row says so.
- **Documentation**: pages and generated references that change are updated in the same PR; "none" requires "no user-visible change".
- **Compatibility**: one `semver:*` label; `semver:major` requires `breaking` and a migration note.
- **Gates**: `mise run check` green, coverage strictly above 85% and the recorded floor, Conventional Commit PR title.
- **Decisions**: an architectural decision made or changed is an ADR; process, tooling and thresholds are not ADRs.

Spike, eval and `adr` items replace "Tests" with the evidence they produce and where it is recorded.

## Dependency map

`F-01` → (`F-02`, `F-03`) → (`F-04` to `F-10` in parallel where independent) → `F-11`. `C-01`, `C-02` start after `F-05`. `C-03` to
`C-06` follow `C-01` and `C-02`. `D-*` start after `C-06`. `R-*` start after `C-06` and finish after `D-08`. `R-09` last.

## M0 Foundation (milestone)

Goal: a repository whose first commit is the v1 baseline and whose engineering gates exist before product code.
Exit gate: ADRs 0001 to 0009 accepted; every gate in `v1-AGENTS.md` section 10 is a required check and has been shown to fail on a
deliberate violation (F-03 to F-10), then rules enabled (F-11).

| Id | Purpose and outcome | Scope | Acceptance | Tests | Docs | Depends | SemVer |
|---|---|---|---|---|---|---|---|
| F-01 | Make the clean slate real: the first commit holds only the v1 baseline | Archive v4 sources outside history (e.g. a tarball and the old tree under a non-committed path), install `v1-AGENTS.md` as root `AGENTS.md`, accept ADRs, add licence, README (states v1 makes no risk claim), `study/v1-pilot/`, docs. Does **not** push or publish | `git log` shows one baseline commit; `AGENTS.md` equals `v1-AGENTS.md` verbatim; v4 files absent from the tree; docs build | Evidence: tree listing and `mkdocs build --strict`; a test that `AGENTS.md` matches the source file | README, `docs/index.md`, `docs/adr/README.md`, `CHANGELOG.md` skeleton | none | none |
| F-02 | A buildable empty workspace with the lints that make the invariants structural | `crates/prisk-core`, `prisk-git`, `prisk-cli`; `forbid(unsafe_code)`; clippy pedantic; `unwrap`/`expect`/`panic` denied in production; `disallowed-types` (HashMap, HashSet, f32, f64) in `prisk-core`; `cargo deny` config; `publish = false` on library crates | Zero warnings; each lint shown to fail on a violation | Lint tests (a fixture using `unwrap`, a `HashMap`, a float, each rejected); per-crate smoke test | README | F-01 | none |
| F-03 | Same toolchain on every machine and in CI | `mise.toml` (tools and tasks `fmt lint test cov deny docs commits compat check setup`), committed `mise.lock`, `rust-toolchain.toml` | Clean machine: `mise install --locked && mise run check` passes; editing a tool version without relocking fails | CI job `env` with a negative case | CONTRIBUTING, `docs/development.md` | F-01 | none |
| F-04 | A single required status for correctness on all platforms | CI: fmt, clippy `-D warnings`, `cargo build --locked`, nextest + doctests on Linux, macOS, Windows, aggregate `ci-ok`; every third-party action pinned by verified SHA | Four deliberately broken PRs (format, clippy, test, warning-only build) each fail on every OS | Recorded broken-PR evidence | `docs/development.md` | F-02, F-03 | none |
| F-05 | Make behaviour testable from the outside and deterministic fixtures cheap | Fixture-repository builder (fixed author, dates, no host config), black-box harness spawning the binary (stdout, stderr, exit code, schema check), `insta` golden workflow, `proptest` with fixed seed | Builder output byte-identical across three OSs; harness fails when binary exits unexpectedly; placeholder `--version` functional test | The tests above; property test that the builder is order-independent | `docs/development.md` "Writing tests" | F-02 | none |
| F-06 | A coverage gate that cannot be argued with | `cargo llvm-cov` JSON, `scripts/check-coverage.sh` enforcing `covered*100 > 85*total` and strictly above `coverage-floor.txt`; exclusion list limited; subprocess coverage counted | Fails at 85.00% and at a lowered floor, passes at 85.01%; a line reachable only through the CLI counts as covered | Shell tests with synthetic summaries (84.99, 85.00, 85.01, zero, malformed); fixture-crate CI self-test; `coverage(off)` rejected by grep gate | `docs/development.md` "Coverage" | F-04, F-05 | none |
| F-07 | Conventional Commits enforced locally and in CI | Port `scripts/check-commit-message.sh` with tests, `.githooks/commit-msg`, `mise run setup`, CI checks every commit and the PR title | Rejects uppercase description, unknown type, trailing full stop, header over 72, bad `!` pairing; accepts merge/revert | Table-driven shell tests (at least 25 cases); CI negative case | CONTRIBUTING "Commits" | F-03 | none |
| F-08 | Machine consumers are never surprised | Release-please (versions, `CHANGELOG.md`), `mise run compat` comparing CLI help/exit-code snapshot, JSON Schema, golden outputs with baselines under `schema/baselines/`, breaking-marker check | Additive change passes; removed flag, renamed field or changed exit code fails without `!`; hand edits to changelog and baselines fail | Tests on synthetic baseline pairs; release-please dry run in a scratch repository | `docs/versioning.md` linking ADR 0009 | F-04 | none |
| F-09 | Documentation can neither break nor drift | mkdocs `--strict`, link check, generated CLI and schema reference drift check, executable `console` examples tested against recorded output | Broken link, stale generated reference and example mismatch each fail CI | Negative cases for each; unit tests for the example runner | `docs/development.md` "Documentation" | F-04 | none |
| F-10 | Workflow and supply-chain lint | `actionlint`, `zizmor`, `shellcheck`, `cargo deny`, pinned-SHA check, least-privilege `permissions:`, no `pull_request_target` of untrusted code; `cargo tree` check that `git2` has no network features | Unpinned action, over-broad permission, unquoted shell variable, network feature each fail CI | Negative-case fixtures | `docs/security/supply-chain.md` | F-04 | none |
| F-11 | Rules last, so the checks they require already exist | Branch ruleset (PR only, squash only, linear history, required checks), `v*` tag ruleset, secret scanning, issue forms and PR template. **Remote operation: requires explicit approval** | Direct push and tag deletion rejected; forms cannot submit without Tests, Documentation, Compatibility | Recorded rejected attempts; form YAML lint | CONTRIBUTING | F-04 to F-10 | none |

## M1 Walking skeleton: model, canonical bytes, ledger, role split, CLI

Goal: end to end `prisk facts` over a fixture and over real pilot PRs, language-agnostic facts only.
Exit gate (**go/no-go**): A1 (cross-OS determinism), A2 (total accounting), A4 (role accuracy). Failure of A1 is a kill criterion.

| Id | Purpose and outcome | Scope | Acceptance | Tests | Docs | Depends | SemVer |
|---|---|---|---|---|---|---|---|
| C-01 | Canonical bytes and digest first, because every contract rests on them | `prisk-core`: facts types, canonical JSON writer (sorted keys, total orders, integers only, no timestamps or host data), SHA-256 digest | Output independent of insertion order; no floats | Golden outputs; property: ordering- and construction-independent; first red test is a golden | `docs/concepts/determinism.md` | F-05 | minor |
| C-02 | Turn a repository and two revisions into a `ChangeSet` safely | `prisk-git`: resolve revisions, merge base, tree diff with fixed rename similarity, blob reads with caps, submodule/symlink/binary classes, missing objects reported | Edge fixtures (rename, copy, binary, submodule, symlink, type change, empty diff, unrelated histories) pass; blobless clone yields `object_unavailable`, not an empty diff | Integration against real fixture repositories; differential test of line counts against `git diff --numstat` | `docs/concepts/change-model.md` | F-05 | minor |
| C-03 | Make "nothing silently skipped" a property of the type system | Ledger: one entry per changed path with disposition and reason code; summary derived from it | Every changed path exactly once over 10,000 generated changesets | Property test; functional: oversized file appears as a gap with reason | `docs/concepts/coverage-ledger.md` | C-01, C-02 | minor |
| C-04 | The headline fact: role split and production-code share | Role table (versioned data), language by extension, generated/vendored markers, lines by role, production share in integer permille | A4 audit target met on a sample (see C-09); table is data, not code | Fixture and golden tests per role; functional output check | `docs/detectors/inventory.md` | C-03 | minor |
| C-05 | Deterministic limits | Work-unit budgets (bytes, node visits, facts), gap emission on breach, wall-clock only as external kill switch (exit 4, no output) | Same output regardless of machine load (induced slowdown test); limit-1/limit/limit+1 boundary | Induced-slowdown test; boundary tests; functional: breach emits gap and exits per contract | `docs/concepts/limits.md` | C-03 | minor |
| C-06 | The first usable binary | `prisk facts --base --head [--repo] [--format json|text] [--fail-on-gaps]`, `prisk schema`, `prisk detectors`; exit codes 0 to 5; text renderer from JSON only with untrusted markers | Every exit code documented and tested; text output derived only from the JSON value | Functional test per command and exit code; renderer golden tests; test that the renderer cannot read the repository | CLI reference (generated), `docs/guide/cli.md` | C-01 to C-05 | minor |
| C-07 | Prove the trust boundary | Hostile-repository fixtures: hooks, filters, textconv, symlink escape, includes, malicious config, bomb, deep nesting | None executes; canary file never created; each hostile input yields a gap or exit 3/4 | Integration fixtures; functional canary test; invariant 2 and 3 statements in PR | `docs/security/threat-model.md` | C-02, C-06 | patch |
| C-08 | A1 in CI | Cross-OS job on a pinned corpus of at least 100 changesets (generated plus pinned public PRs), three runs each, hash comparison | Zero diffs; injected nondeterminism is caught | CI negative case with injected nondeterminism | `docs/concepts/determinism.md` (how verified) | C-06 | none |
| C-09 | Measure role accuracy on real files | Audit protocol and sheets: 300 random pilot files, agent adjudication, at least 20% human spot check, seed committed | At least 95% correct, otherwise table fixed and re-audited | Evidence: sheets and seed in `eval/` | `docs/evaluation/role-audit.md` | C-04 | none |

## M2 Facts and packs: manifest, execution surface, definitions, test weakening

Goal: the remaining 1.0 detectors with the Tier 1 evidence of ADR 0007. Exit gate: A3 and A5.

| Id | Purpose and outcome | Scope | Acceptance | Tests | Docs | Depends | SemVer |
|---|---|---|---|---|---|---|---|
| D-01 | Dependency and lockfile facts | Manifest touched, lockfile touched, lockfile without manifest and the reverse; dependency add/remove/version change for `package.json`, `pyproject.toml`, `requirements*.txt` | Fixture categories pass, including real manifests and lockfiles; oracle: manifest parse agrees with ecosystem tools on fixtures | Fixture, golden, integration with real files | Detector page | C-06 | minor |
| D-02 | Execution-surface facts | Versioned rule list (CI workflows, build scripts, containers, install-time scripts, hook directories, ownership files); rule-list version in output | Rule list is data; version visible in output | Fixture and golden; test that the version appears | Detector page, rule list reference | C-06 | minor |
| D-03 | The pack abstraction proven by one grammar family | `Pack` trait and static registry; TypeScript/TSX and JavaScript packs (definitions, test markers); budgets and error mapping | Registration rejects incomplete metadata; ABI test; parse errors and budget breaches become ledger dispositions | Unit; integration with real grammars; functional: `prisk detectors` lists packs | `docs/packs/authoring.md`, supported-languages | C-05, C-06 | minor |
| D-04 | The abstraction proven by a second family | Python pack | Same acceptance as D-03; no change to the `Pack` trait needed (if needed, ADR amendment) | As D-03 | Supported-languages | D-03 | minor |
| D-05 | Definition-level facts | Added, removed, signature-changed, body-changed for functions, classes, methods, exported names in TS/TSX, JS, Python | Fixture categories pass; oracle: parser agrees with the language's own parser (TypeScript compiler, Python `ast`) on fixture definitions, run only in the test harness | Fixtures, golden, differential oracle | Detector page | D-03, D-04 | minor |
| D-06 | Test-weakening facts | Test file deleted, assertion removed, skip/only/xfail added, expectation loosened (explicit rules) for TS/JS and Python, with v4 regression fixtures | Fixture categories pass; v4 cases ported | Fixtures, golden | Detector page | D-03, D-04 | minor |
| D-07 | Correctness evidence harness | `eval/`: oracles and fixture categories per detector, reproducible run task | Every detector has its category matrix and result | The harness tests itself with a known-wrong detector (must fail) | `docs/evaluation/conformance.md` | D-01, D-02, D-05, D-06 | none |
| D-08 | Natural-precision audit | 50 random real firings per detector from the pilot corpus, protocol, at least 48 correct | Meets threshold or the detector is disabled by default | Evidence: audit sheets and seed | Measured precision on each detector page | D-07 | none |
| D-09 | Robustness | Fuzz targets (CI smoke), decompression-bomb and pathological-nesting corpus | A5: no panic, bounded memory, gap or exit code per contract | Fuzz smoke; fixtures; functional | `docs/security/limitations.md` | D-03 | patch |

## M3 Release 1.0

Goal: installable by a pipeline without a source build, verified, documented, trialled. Exit gate: A6 to A11.
Kill check: if the external trial (R-06) finds no one willing to try the CLI output, stop and reassess (ADR 0001 kill criterion).

| Id | Purpose and outcome | Scope | Acceptance | Tests | Docs | Depends | SemVer |
|---|---|---|---|---|---|---|---|
| R-01 | A published, frozen output contract | JSON Schema `prisk-facts/1` generated from the types; baselines frozen at release | 100% of corpus outputs validate; consumers can ignore unknown fact kinds | Functional: every corpus output validates; compat baseline | Generated schema reference | C-06, D-* | minor |
| R-02 | Human-readable output | Polish of the text renderer (still JSON-derived) | Unchanged derived-only property; untrusted marker present | Golden renderer outputs | `docs/guide/rendering.md` | C-06 | minor |
| R-03 | Pipeline integration without building | GitHub Action: downloads the release binary, verifies checksum and attestation, runs | Cold start under 15 s; tampered artifact refused | Integration against a fixture PR; negative tampered-artifact case | `docs/integrations/github-action.md` | R-04 | minor |
| R-04 | Verifiable binaries | Release pipeline: reproducible build flags, Linux/macOS/Windows binaries, checksums, provenance attestation, tag ruleset enforced. **Remote operation: requires explicit approval to publish** | Pre-release `-rc.N` dry run passes; rebuild hash comparison | Dry-run release; verification test | `docs/security/releases.md` | F-11, C-08 | none |
| R-05 | Meet A7 | Benchmark job on a 500-file, 20k-line change: p95 at most 2 s, RSS at most 512 MiB | Thresholds enforced, failing case demonstrated | Benchmark job with recorded results | `docs/performance.md` | D-* | none |
| R-06 | Observe a real user before declaring victory | Maintainer-run integration in at least two public repositories (A11), written findings | Findings document; may reorder post-1.0 work | Evidence: findings and run logs | `docs/evaluation/trial.md` | R-03 | none |
| R-07 | Independent look at the trust boundary | Review by a different model family and by a human where available | No high-severity finding open; regression test per fix | Report; regression tests | Threat model updated | C-07, D-09 | patch |
| R-08 | Documentation completeness | Threat model, schema reference, determinism guarantees, limitations including language gaps; every public-contract item has a page | `mise run docs` green including executable examples | Docs gate | The pages | R-01, R-02 | none |
| R-09 | Ship 1.0.0 | All gates passed; baselines frozen at 1.0.0; completion-gate evidence table in the release PR. **Tagging and publishing require explicit approval** | Release candidate soak; checklist of A1 to A11 attached | Release dry run | Release notes from commits | all | major (first stable) |

## Post-1.0 (not scheduled; each is gated)

| Id | Item | Gate |
|---|---|---|
| E-01 | MCP server on `rmcp`, read-only tools | R-06 shows demand for protocol access over CLI |
| E-02 | Rust and Go packs | 1.1; same Tier 1 evidence as D-05 and D-06 |
| E-03 | Java and other packs | Demand |
| E-04 | Public-PR follow-up study (3,000 PRs, sealed split, pre-registered) | Findings, section 9 |
| E-05 | `order` field | Only if E-04 shows lower-bound AUC lift of at least +0.03 over changed lines on the sealed set |
| E-06 | Report ingestion (SARIF, LCOV, JUnit) | Demand; v4 never exercised it |
| E-07 | Utility study (do agents or reviewers do better with the facts) | Separate pre-registration; gates a claim, not a release |

## Debate

- **DB-1** primary wedge: optional, non-blocking, may reorder M3 only; prompt in the product definition, section 14. DB-2 (ordering) is closed.
