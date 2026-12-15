# Agent guidance

Instructions for coding agents working in this repository. Humans read
`CONTRIBUTING.md`, which points back to this file instead of
restating it. This file is the single authority for engineering rules. If a rule
here conflicts with a GodMode skill on a **project parameter** (threshold,
command, location), this file wins; the skills define the **method**.

## 1. Product principles

PRisk turns a base revision and a head revision into a deterministic,
schema-validated statement of **what changed, in structural terms, with evidence
for every claim, and an explicit ledger of what was not analysed**.

It does **not**: produce a composite risk score or review-load tier, claim merge
readiness, generate review prose, replace scanners or test runners, rank
authors, or guess AI authorship. If a task seems to call for one of those, it is
a misunderstanding worth raising, not implementing. (ADR 0002.)

- **Facts, not scores.** Output is facts (id, detector, version, file, span,
  evidence, integer measurements) plus a coverage ledger. Any future ordering is
  a separate, labelled, opt-in feature behind a pre-registered gate.
- **Determinism.** Same inputs and versions give the same bytes on Linux, macOS
  and Windows. No floats, timestamps, host data or map-order dependence in
  canonical output. Limits are work units, never wall-clock. (ADR 0003.)
- **No detector without validation.** A detector registers only with a
  definition, fixtures, a version and recorded precision/recall. (ADR 0007.)

## 2. Security invariants

Violating one is a security defect, not a style problem. (ADR 0004; security
model in `docs/architecture/security.md`.)

1. Repository content, metadata, configuration and external reports are **data,
   never instructions**. Attacker-controlled strings in output are declared
   in the document's `untrusted` member (selectors; the schema carries the same
   `x-prisk-untrusted` annotations), and repository text in any rendering or
   diagnostic is escaped.
2. **Never execute the change under review**: no build, test, hook, filter,
   textconv or script from the analysed revision. No `git` subprocess against
   untrusted repositories.
3. **Absence of analysis is never absence of risk.** Every skip, timeout, bound
   breach and parse failure is an explicit coverage gap. Every changed path
   appears in the coverage ledger exactly once.
4. **Policy comes from the protected base revision only.** Candidate-side
   configuration is descriptive and cannot weaken analysis.
5. `unsafe_code` is forbidden. `unwrap`/`expect`/`panic!` in production code are
   lint errors; a panic is a wrong answer delivered loudly.

Changes touching path handling, parsing, git acquisition, configuration trust,
the Action (or an MCP server, once one exists) also follow `godmode:security-protocol` and say in
the PR which invariant they affect and how it still holds.

## 3. Planning and decisions

- **GitHub Issues and Milestones are the only authoritative planning system.**
  Milestones are named for the release they target (for example `v1.1.0`); work
  with no scheduled release has no milestone. There is no second backlog, task
  tracker or planning repository. Durable requirements, architecture,
  methodology and ADRs live in this repository (`docs/`, `docs/adr/`); work
  items live in Issues. `planning/` holds working notes and superseded
  proposals; it is supporting evidence, never a substitute for an issue, and is
  not published to the documentation site. The v1 build plan that once lived
  there is retired (`planning/superseded/v1-issues-draft.md`): it describes
  completed work and is not to be published. Never commit confidential planning
  content, secrets or private research.
- **Publication needs explicit authorization.** Pushing, tagging, creating or
  editing remote issues, milestones, pull requests, releases or settings,
  publishing packages and deploying documentation are done only on an explicit
  instruction from the maintainer for that action.
- **Every change starts from an issue** and its acceptance criteria. If none
  exists, create one before coding (use `godmode:rationale` for new work,
  `godmode:task-planning` for multi-file work, `godmode:fault-diagnosis` for
  bugs).
- **`docs/adr/` holds architectural decisions only.** A decision belongs there
  if it constrains structure, contracts or trust boundaries and would be costly
  to reverse. Engineering process, tooling choices, thresholds and conventions
  belong in this file, not in an ADR. ADRs follow `godmode:architecture-decision-records`
  and are numbered, never rewritten: supersede instead.
- **Selective two-model debate.** Escalate only when a consequential decision
  has credible competing approaches that available evidence (a spike, a
  benchmark, the constraints above) cannot resolve. Then: record a provisional
  recommendation, file an issue labelled `debate` with a ready-to-run debate
  prompt, continue on the provisional choice where it is cheap to reverse, and
  record the outcome as an ADR if it is architectural. Do not escalate what a
  spike or this file already settles, and do not hand the owner a list of
  options: decide, and say why.
- **Verify what can change.** Versions, flags, limits and licences are checked
  against a current source before use (`godmode:grounding`), not recalled.

## 4. Development environment

[mise](https://mise.jdx.dev) is the single entry point for tools and tasks, so
local runs, agents and CI execute the same commands.

```sh
mise install --locked     # install exactly the tools recorded in mise.lock
mise run check            # every gate, same as CI
```

- `mise.toml` declares tools and tasks; `mise.lock` is committed and pins
  versions and checksums. CI runs `mise lock --check` and `mise install --locked`.
- The Rust toolchain is pinned in `rust-toolchain.toml` (rustup reads it); it is
  the one source of truth for `rustc`, so `mise.toml` does not also declare Rust.
- Update tools with `mise lock --bump <tool>`, review the lockfile diff, run
  `mise run check`, commit as `build(deps): ...`.
- Do not call `cargo`/`gh`/linters directly in CI or docs when a `mise run`
  task exists; add a task instead.
- Never commit registry, proxy or mirror configuration (that is machine-level
  `~/.cargo/config.toml`), and never commit hostnames, internal URLs, usernames
  or ticket links. Build directories hold environment dumps and stay ignored.

| Task | Runs |
|---|---|
| `mise run fmt` | `cargo fmt --all --check` |
| `mise run lint` | `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `actionlint`, `zizmor`, `shellcheck` |
| `mise run test` | `cargo nextest run --workspace --all-features --locked` and `cargo test --doc` |
| `mise run cov` | coverage run and the strict gate in section 6 |
| `mise run deny` | `cargo deny --all-features check` |
| `mise run docs` | docs build with `--strict`, link check, generated-reference drift check, docs-example tests |
| `mise run commits` | Conventional Commits check over `origin/main..HEAD` |
| `mise run compat` | compatibility snapshot gate (section 8) |
| `mise run check` | all of the above, plus `cargo build --workspace --all-targets --locked` |

## 5. How work flows (GodMode skills, no parallel process)

One issue, one branch, one PR. Use the existing GodMode skills at these points;
this file adds parameters, not a competing workflow.

| Step | Skill | Project parameter |
|---|---|---|
| Start new work | `godmode:rationale`, `godmode:intent-discovery`, `godmode:task-planning` | Output is an issue with the acceptance criteria in section 7 |
| Bug | `godmode:fault-diagnosis`, then `godmode:test-first` | Reproducing test first, as its own commit |
| Implement | `godmode:test-first` | Red, Green, Refactor (section 6) |
| Gates | `godmode:quality-gates` | `mise run check` is the gate set |
| Review | `godmode:code-review` | Fresh reviewer, base/head diff files, walkthrough, unsolicited changes disclosed |
| Before landing | `godmode:cross-model-review` | Required for changes to the trust boundary, the canonical output, the schema, or releases |
| Claim done | `godmode:completion-gate` | Evidence table in the PR description (section 11) |
| Land | `godmode:merge-protocol` | Squash merge only, after required checks pass |

Feedback from reviewers or tools goes through `godmode:review-response`. Do not
mark an issue, task or PR complete without passing the completion gate.

## 6. Testing standards

### Test-driven development is mandatory

Red, Green, Refactor, per `godmode:test-first`. No production code without a
failing test that you watched fail for the expected reason.

1. **Red**: write one test for one behaviour. Run it alone; confirm it fails with
   the predicted message (not a compile error or fixture typo).
2. **Green**: write the least code that passes; run the whole suite.
3. **Refactor**: only on green, suite run after each edit; no new behaviour.

Rules specific to this repository:

- **Bug fixes**: commit the reproducing test first (`test(scope): reproduce
  <bug>`), then the fix (`fix(scope): ...`), so the red state is checkable in
  history. Prove the guard by reverting the fix and watching it fail.
- **Expected values are independent of the code under test**: literals,
  hand-checked fixtures or golden files reviewed by a human; never recomputed
  with the implementation. Updating a golden file is a reviewed behaviour change.
- **Real collaborators over mocks**: real libgit2 against fixture repositories
  built by a deterministic helper, real tree-sitter grammars, real clients.
  Mock only what is outside the trust boundary and slow or non-deterministic.
- **Determinism and totality are tested as properties**: property tests for
  "every changed path appears once in the coverage ledger" and "output bytes are
  independent of input ordering and thread count".
- **Untrusted-input parsers have a robustness smoke test.** A parser or
  decoder of repository content is reachable from an entry point in
  `crates/prisk-testkit/src/untrusted.rs`, which the bounded smoke test
  (`crates/prisk-testkit/tests/robustness.rs`) and the fuzz targets in `fuzz/`
  share (`docs/architecture/fuzzing.md`). A clean run is evidence about the
  inputs tried, never a safety claim.
- Deleting or weakening a test requires the PR to say why the behaviour it
  guarded is gone. A flaky test is a defect: fix or delete, never retry-loop.
- Pure configuration with no logic and generated code are the only test-first
  exemptions; configuration that changes behaviour is verified by the
  completion gate.

### Required test levels

| Level | Scope | Required for |
|---|---|---|
| Unit | Functions and modules in isolation | Every behaviour |
| Property / golden | Invariants, canonical output, detectors against fixtures | Core, detectors, serialiser |
| **Functional** | Black-box: run the built binary against a fixture repository; assert stdout, stderr, exit code, schema validity | **Every user-visible behaviour** |
| **Integration** | Real git backend, real grammars, the Action against a fixture PR | **Every boundary crossed by user-visible behaviour** |

**User-visible behaviour** is anything a user or agent can observe or depend on:
CLI arguments, defaults, help text, output formats, exit codes, the JSON output
and its schema, Action inputs/outputs, error
messages that are part of the documented contract, and documented limits. Each
such behaviour needs at least one functional test; behaviour that crosses a
crate or process boundary also needs an integration test. A PR that changes
user-visible behaviour without a functional test is incomplete.

### Coverage: strictly greater than 85%

- **Metric**: line coverage of **production code**, aggregated over the
  workspace, measured with `cargo llvm-cov` on Linux in CI, including code
  executed by the built binary when functional tests spawn it.
- **Rule**: `covered_lines * 100 > 85 * total_lines`, evaluated on the integer
  counts from the JSON summary. Exactly 85.00% **fails**. `cargo llvm-cov
  --fail-under-lines 85` is not used because it permits equality.
- **Ratchet**: `coverage-floor.txt` holds the floor (initially `85.00`). The
  gate requires coverage strictly above the floor; the file may be raised in a
  reviewed PR and CI fails if a PR lowers it relative to `main`. Raise it when
  coverage has risen by two or more points.
- **What counts as non-production** is limited to: `tests/`, `benches/`,
  `examples/`, files named `tests.rs`/`*_tests.rs`, the `xtask` and `eval`
  crates, and generated code. The exclusion list lives in one file
  (`coverage-exclude.txt`); extending it is a reviewed gate change. No
  `#[coverage(off)]`, no `// coverage:ignore`, no other in-source exclusion.
- Coverage sits on top of test-first; it never replaces it. Tests written only
  to raise the number are rejected in review.

## 7. Planning items: required acceptance criteria

Every implementation issue (feature, enhancement, bug, chore touching behaviour)
uses the issue form and must state:

- **Behaviour**: observable outcomes, written as "When X, the system does Y".
- **Tests**: the named red test(s); the functional/integration tests for each
  user-visible behaviour; any property/golden tests; for a bug, the reproducing
  test.
- **Documentation**: the pages and generated references that change in the same
  PR (or "none: no user-visible change", with the reason).
- **Compatibility**: expected SemVer impact (`semver:none|patch|minor|major`) and,
  if breaking, the migration note.
- **Gates**: `mise run check` green; coverage gate green.

An issue without Tests and Documentation lines is not ready for work. Spike and
eval issues state the decision or measurement they produce and where it is
recorded (an ADR amendment for architecture, an issue comment otherwise).

## 8. Commits and versioning

### Conventional Commits 1.0.0 (validated automatically)

`<type>[(scope)][!]: <description>`: lowercase description, imperative mood, no
trailing full stop, header at most 72 characters.

- Types: `build`, `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`,
  `revert`, `style`, `test`.
- Scopes (lowercase): `core`, `git`, `model`, `serialize`, `inventory`, `packs`,
  `detect`, `cli`, `schema`, `mcp`, `action`, `eval`, `docs`, `ci`, `deps`,
  `release`.
- `!` and a `BREAKING CHANGE:` footer mark a breaking change; use both.
- Validation: `scripts/check-commit-message.sh` (dependency-free shell, with its
  own tests) runs in the `commit-msg` hook (`git config core.hooksPath .githooks`,
  set by `mise run setup`), in `mise run commits`, and in CI for **every commit
  and for the PR title**. Merges are squash-only and the PR title becomes the
  commit on `main`, so the title is written for the changelog reader.
- Commits are small and each is green at the commit point (except the isolated
  `test: reproduce` commit for a bug).

### Semantic Versioning 2.0.0

Versions are `MAJOR.MINOR.PATCH` per semver.org 2.0.0. The version bump is
derived from the commit history by the release tooling; `CHANGELOG.md` is
generated from Conventional Commits and is not edited by hand.

The **public contract** (ADR 0009) is all of:

1. CLI: commands, flags, defaults, exit codes, stdout/stderr formats that are
   documented.
2. JSON output and its schema (`prisk-facts/N`), including fact kinds, field
   names, enum values and detector identifiers.
3. GitHub Action inputs, outputs and behaviour. (MCP tool names and schemas
   join the contract if and when an MCP server ships.)
4. Determinism: for a given (base, head, policy, tool version, schema version)
   the bytes are identical. Bytes may differ between tool versions.

| Change | Bump | Commit |
|---|---|---|
| Remove/rename a command, flag, field, enum value, fact kind or detector id; change meaning of an exit code; change schema major; change documented semantics of an existing fact | **major** | `feat!`/`fix!` + `BREAKING CHANGE:` |
| Add a command, flag, optional field, fact kind, detector or language pack | **minor** | `feat` |
| Fix behaviour to match its documented definition (including detector corrections), performance, internal changes | **patch** | `fix`, `perf` |
| Docs, tests, CI, refactor with no observable change | none | `docs`, `test`, `ci`, `refactor` |

- The schema carries its own major (`prisk-facts/1`). Additive schema changes
  are minor; any incompatible schema change raises the schema major and the
  tool major together.
- Before 1.0.0 (`0.y.z`), a breaking change bumps the minor version and is still
  marked `!`. From 1.0.0, the table applies strictly.
- Deprecate before removing: a deprecated item keeps working for at least one
  minor release and is flagged in `--help`, schema description and docs.
- **Compatibility is tested, not asserted.** `mise run compat` compares the
  current CLI help/exit-code snapshot, JSON Schema and golden outputs with the
  frozen baselines of the last release. A diff that is not purely additive fails
  unless the commit history of the PR contains a breaking-change marker, and the
  baselines are only re-frozen by the release process.
- Pre-release and build metadata follow SemVer precedence rules; release
  candidates use `-rc.N`.

## 9. Documentation ships with behaviour

Documentation is updated **in the same PR** as the behaviour change; a PR that
changes user-visible behaviour without its docs is incomplete.

| Change | Update in the same PR |
|---|---|
| CLI flag/command/exit code | Generated CLI reference (committed, drift-checked), relevant guide page |
| Output or schema | Generated schema reference, schema examples, determinism notes if affected |
| New or changed detector or pack | Detector page (definition, fixtures, measured precision/recall, limitations), supported-languages table |
| Action input (or MCP tool, once one exists) | Integration guide page |
| Trust boundary or limits | `docs/architecture/security.md` and `docs/product/limitations.md` |
| Architectural decision | An ADR in `docs/adr/` (nothing else goes there) |

- `mise run docs` builds with `--strict`, checks links, fails when generated
  references drift from the code, and runs every `console` example in `docs/` as
  a test against its recorded output, so documented examples cannot rot.
- `CHANGELOG.md` is generated; do not edit it. Write commit/PR titles so a user
  can read them as release notes.
- Limitations are documented as plainly as features (unsupported languages,
  coverage-gap reasons).

## 10. Quality gates (mandatory)

Gates follow `godmode:quality-gates`: when a gate fails, the code changes; the
gate does not. Never disable, skip or loosen a check, add a bare suppression or
lower a threshold to make something pass. Changing a gate's configuration is a
disclosed, reviewed change with the reason in the PR.

| Gate | Standard | Command |
|---|---|---|
| Format | No diff | `mise run fmt` |
| Lint | Zero warnings (clippy pedantic as configured, `-D warnings`), workflow and shell linters | `mise run lint` |
| Tests | All levels green on Linux, macOS and Windows; determinism job compares bytes across all three | `mise run test` (+ CI matrix) |
| Coverage | Line coverage of production code strictly > 85% and > recorded floor | `mise run cov` |
| Supply chain | `cargo deny` clean; third-party Actions pinned by verified commit SHA; no unpinned tool | `mise run deny` |
| Docs | Strict build, links, reference drift, examples | `mise run docs` |
| Commits | Conventional Commits on every commit and the PR title | `mise run commits` |
| Compatibility | No non-additive public-contract change without a breaking marker | `mise run compat` |
| Build | Clean build, zero warnings, from the lockfile | `cargo build --workspace --all-targets --locked` |

A suppression (`#[allow(...)]`, `deny.toml` ignore) needs a reason on the same
line and, for advisories, a review date. **Pin every third-party GitHub Action
by commit SHA**; if a SHA cannot be verified, do not use the action: use the
preinstalled `gh` CLI, runner tooling or a mise-managed tool. Required status
checks on `main` are the jobs above; they are never made non-required to
unblock a merge.

## 11. Definition of done

Before saying work is done, fixed, passing or ready (`godmode:completion-gate`),
run the commands fresh and put the evidence in the PR description:

| Claim | Evidence (from this session) |
|---|---|
| Behaviour implemented test-first | Red output of the new test, then green output; for a bug, red with fix reverted |
| User-visible behaviour covered | Names of the functional/integration tests |
| All gates pass | `mise run check` result: counts of tests passed/failed/skipped, exit code |
| Coverage | Line coverage percent and the strict comparison result |
| Docs updated | Files changed under `docs/`; `mise run docs` output |
| Compatibility declared | `semver:` impact and `mise run compat` result |
| Review | `godmode:code-review` verdict, reviewer model, findings fixed/declined; cross-model review where required |
| Not verified | Anything not run, stated first |

Never use "should work" or "looks good" in place of evidence, and never pass on
a subagent's "done" without reading its diff and running the checks yourself.

## 12. Pull requests

- One issue per PR, linked with `Closes #N`; PR title is a Conventional Commit.
- The PR template requires: what and why, test evidence (red/green), functional
  and integration tests named, coverage figure, docs changed, SemVer impact, the
  security-invariant statement where applicable, disclosed unsolicited changes.
- Squash merge only, linear history, no bypass of required checks, no
  force-push to `main`, `v*` tags protected by a ruleset.
- Releases are cut by the release tooling from `main`; artifacts are built in CI,
  attested and signature-verified by the Action before use. Never build from
  source in a user-facing workflow.

## 13. Repository layout

```
crates/            prisk-core, prisk-git, prisk-cli, prisk-testkit (test support); publish = false
fuzz/              coverage-guided fuzz targets (nightly, outside the workspace)
docs/              published documentation (mkdocs): product, getting-started,
                   reference, research, architecture; docs/adr/ holds ADRs only
planning/          unpublished working notes and superseded proposals
study/             reproducible research harness and datasets (study/v1-pilot)
schema/            JSON Schema and frozen compatibility baselines
scripts/           dependency-free shell scripts, each with tests
mise.toml, mise.lock, rust-toolchain.toml, deny.toml, coverage-floor.txt, coverage-exclude.txt
```

When unsure how to proceed, read the issue, the relevant ADR and the threat
model; if they do not settle it, decide using these principles, record the
reasoning in the PR, and escalate through section 3 only if the decision is
consequential and unresolved by evidence.
