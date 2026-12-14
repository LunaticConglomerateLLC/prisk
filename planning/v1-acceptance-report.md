# PRisk v1 acceptance report

Branch `feat/v1`, 61 commits ahead of `main` when the measurements below were taken (this report is committed on top), local only:
nothing has been pushed, merged, tagged, published or deployed. Built and measured on macOS arm64 only, from the release build of
the head commit `b13f253` (crates identical to the final commit; later commits change this report only). Version in the binary is
`0.0.0`; `release-please-config.json` pins `release-as: 1.0.0`. This report replaces the earlier one for the same branch: every
measurement was repeated on the final local build after the export-surface, governing-lockfile, robustness and planning fixes, and
the precision figures that the fixes made stale were redrawn and re-judged, not edited.

Criteria are those of `planning/product-definition.md` section 10 (A1 to A11). Status vocabulary:

- **Met, independently verified**: checked by a tool or procedure that does not depend on the author's own judgement.
- **Met with documented limitations**: the measured result meets the criterion; something in the verification is weaker than the
  criterion asks for, and the weakness is named.
- **Not met**: evidence shows the criterion is not satisfied as written.
- **Not verified**: cannot be checked from this machine without the GitHub validation phase.

No criterion is marked "Met, independently verified" on the strength of a model verdict. No human has labelled any audit. No
threshold was lowered or redefined in this report.

## Local verification run for this report

| Check | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets --all-features` | no warnings |
| `cargo test --workspace --all-features` | 268 passed, 0 failed, 13 suites (includes the 7 robustness smoke tests, about 26 s in a debug build) |
| `cargo deny --all-features check` | advisories, bans, licenses, sources ok |
| `mkdocs build --strict` equivalent | `scripts/check-docs.sh` link check 0 errors (2,322 links); `scripts/check-example.sh` matches the committed example |
| `scripts/check-compat.sh`, `check-no-network-features.sh`, `check-workflows.sh`, `check-tools.sh`, `check-shell.sh`, `check-commits.sh` (61 commits) | pass |
| `scripts/tests/run.sh` (self-tests of the gates, `lints.sh` rejects deliberate violations) | exit 0 |
| `scripts/coverage.sh` | production line coverage 2786/2894 = 96.26 %, gate passed (rule `covered*100 > 85*total`) |
| `scripts/bench-perf.py --bin target/release/prisk` | 500 files, 20,000 lines, 20 runs: p95 0.710 s (max 2.0), peak RSS 338.0 MiB (max 512) |
| `scripts/determinism-corpus.py` | 120 changesets x 3 runs byte-identical; corpus sha256 `e19feb7fb948b48703eabd32893d2585b87fa10a4e43d294b090af3576dad2a6` (the earlier `64a0dc58...` is not comparable: fact ids and kinds changed with the rule versions) |
| `study/v1-pilot` unit tests | 29 pass |
| Designed cases (`study/v1-pilot/synthetic_cases.py`) | 38/38 agree with the published definitions |
| Role audits on the final build | holdout 285/300 = 95.0 %, pilot 291/300 = 97.0 %; both classification files byte-identical to the committed ones |
| Uniform firing audit, sample drawn again (study 002 section 2d) | 50/50 model verdict (Wilson 95 % 92.9 to 100 %); all 50 items differ from the earlier sample because identifiers changed; 6 flagged ambiguous |
| Stratified firing audit, redrawn (study 002 section 2d) | 99 items: execution surface 20/20, test weakening 35/35, `export_added` 20/20, dependency pairing 22/24 (23/24 after re-verification) |
| External trial repeated (study 003) | 112 changesets, 0 failures, all byte-identical on repeat, no repository modified |
| Fuzz targets, one 45 s run each | `source` 248,944, `manifest` 555,484, `pairing` 476,995, `paths` 555,063, `assess` 93,987 executions; no crash, timeout or memory-limit hit; `fuzz/artifacts` empty |
| SHA pins in workflows | unchanged since the earlier check: all five third-party actions match the tag they are commented with (checkout v7.0.1, attest v4.2.2, download-artifact v8.0.2, upload-artifact v7.0.2, mise-action v5.6.0) |

## Matrix

| # | Criterion | Status | Evidence | What is missing |
|---|---|---|---|---|
| A1 | Cross-OS byte-identical determinism, 100+ changesets | **Not verified** | Local macOS arm64: 120 generated changesets x 3 runs identical; external trial 112 changesets byte-deterministic (re-run on the final build); every robustness entry point also asserts run-to-run equality; negative case `scripts/tests/test-determinism.sh`; CI job `.github/workflows/ci.yml:41-102` compares four platforms | The cross-OS job has never executed. Linux and Windows were never run, so the criterion's actual claim (identical across OSs) rests on design: no floats, no hash-ordered maps, no clock or environment in `prisk-core` |
| A2 | Every changed path exactly once | **Met with documented limitations** | `crates/prisk-cli/tests/functional.rs:52` (`every_changed_path_has_exactly_one_ledger_entry`), `adversarial_changeset_is_fully_accounted_for_without_a_crash`; the `assess` fuzz entry point (`crates/prisk-testkit/src/untrusted.rs`) asserts the ledger has exactly one entry for a generated one-file changeset; trial 112/112 | The criterion names a property test over generated changesets; the fuzz entry point checks one-file changesets only, and the proptests cover ordering and canonical JSON, not accounting over many-file changesets |
| A3 | Per-detector correctness; natural precision at least 48 of 50 | **Met with documented limitations** (was **Not met**) | Fixture categories and the git oracle for line counts (`crates/prisk-git/tests/acquire.rs:447`) pass; designed cases 38/38. The literal criterion, a natural-precision audit of 50 random firings: 50/50 on the sample redrawn for the final build (the earlier sample scored 50/50 too, after a documented protocol deviation, see study 002 section 2). Stratified re-run on the final build: execution surface 20/20, test weakening 35/35, `export_added` 20/20, dependency pairing 22/24 (two `dependency_removed` items: a move between dependency sections, and a copy compared with its source, a documented limitation) | The status moved only because the two defects behind the old 15/20 `export_added` and the unlimited `manifest_changed_lockfile_unchanged` were fixed (`1259e0d`, `b0c8df7`); that is a re-measurement on a changed detector, not the same detector passing. ADR 0007 asks 48 of 50 per detector and the stratified groups have 20 items each (20/20 still allows a true precision of about 84 %); `focus_marker_added` and the three `install_script_*` kinds never fired in the sampled history and rest on designed cases written by the detector author. Recall was not measured. All verdicts are model verdicts, with author re-verification of the contested items |
| A4 | Role accuracy at least 95 % of 300 files; agent adjudication plus at least 20 % human spot-check | **Met with documented limitations** | Frozen holdout 285/300 = 95.0 % (Wilson 91.9 to 96.9 %) with role rules 4 on the final build, classification byte-identical. Development sample 291/300 = 97.0 % (not a validation figure: rules were tuned on it) | The human spot-check has not been done. Sheet prepared (60 blind rows, `study/v1-pilot/data/role_audit_human_sheet.csv`), scorer `study/v1-pilot/human_spotcheck.py score` refuses to report without labels. 95.0 % is exactly at the threshold; the interval's lower bound is below it. The criterion was not redefined as a confidence bound |
| A5 | Robustness: fuzz, bomb, deep-nesting corpus never panics or exceeds memory | **Not met** as written (partly met; was not met, nothing existed) | Bounded smoke tests run with `cargo test` and so in CI once CI runs: seeds, 250 seeded mutations each, 28 resource bombs, every one-byte input, determinism assertions (`crates/prisk-testkit/tests/robustness.rs`, entry points `crates/prisk-testkit/src/untrusted.rs`); libFuzzer targets in `fuzz/` run through `scripts/fuzz.sh` (45 s per target here, counts above, no finding); a bounded 20 s per target smoke (`scripts/fuzz-smoke.sh`, 64 KiB inputs, 2 GiB RSS, 10 s per input, hard kill, 25 min job limit) is defined as the `fuzz` job in `.github/workflows/ci.yml` and ran locally with no finding (peak 533 MiB); regression inputs are replayed with a 30 s ceiling (`crates/prisk-testkit/regressions/`, red-green shown on the pre-fix Python code). The harness found one real defect before release, quadratic time in the Python call-signal pass (16,384 nested calls took about 94 s), fixed in `c27e7e9` with regression tests. Deep-nesting tests, byte, node and fact budgets with gap tests (`crates/prisk-core/src/assess/tests.rs:382,635,800`, `crates/prisk-git/tests/acquire.rs:259`); `clippy` denies `unwrap`, `expect`, `panic`, indexing outside tests. Method and limits: `docs/architecture/fuzzing.md` | The CI fuzz job has not yet run on GitHub (see the validation results). No long run (hours) and no scheduled job exist, and no corpus persists between runs. The memory bound is checked only by libFuzzer's resident-memory limit, not by an assertion in the smoke test. Time is not bounded: parsing is bounded by bytes and nodes, so a slow input would show as a test that does not finish. Malformed Git objects, packfiles and trees are not generated; libgit2 and tree-sitter (C) are reached only through well-formed objects and the entry points. The CLI, text renderer and schema validation are not fuzzed. A clean run is evidence about the inputs tried, not a safety claim |
| A6 | Interface: outputs validate against the schema; exit codes as documented | **Met with documented limitations** | `crates/prisk-cli/tests/functional.rs:33` validates fixture and golden outputs against `schema/prisk-facts-1.schema.json`; exit codes 0 to 5 each tested (`cli.rs:13-18`); compat baselines intact; `scripts/check-compat.sh` passes | "100 % of outputs on the corpus": the 120-changeset corpus and the 112 trial outputs were not individually schema-validated in this pass (no JSON Schema validator in the local Python environment) |
| A7 | p95 at most 2 s and RSS at most 512 MiB on 500 files, 20k lines, reference runner | **Met with documented limitations** | p95 0.710 s, peak RSS 338.0 MiB, 20 runs; external trial medians 34 and 50 ms per commit | Measured on a developer laptop, not the reference runner; CI benchmark gate has not run |
| A8 | Action cold start under 15 s, attestation and checksum verified, tampered artifact refused | **Not verified** | `action.yml`, `scripts/action/install.sh:67-80`, `scripts/tests/test-action.sh` (local, against fixtures); `.github/workflows/action-selftest.yml` exists | Needs a published release and GitHub runners. Cold start never measured. Live attestation (`scripts/tests/live-attestation.sh`) never run |
| A9 | Supply chain: SHA-pinned actions, `cargo deny` clean, tag ruleset, provenance | **Met with documented limitations** (pins and deny); **Not verified** (ruleset, provenance) | Pins match upstream tags (table above); `cargo deny` clean; the fuzz crate adds `libfuzzer-sys` in a separate workspace that is outside `cargo deny --all-features check` of the main workspace and never built by CI; `check-no-network-features.sh`; `check-workflows.sh` passes; `libgit2-sys 0.18.8+1.9.7` pinned in `Cargo.lock` | The tag ruleset is a GitHub setting and does not exist yet; the `release` protected environment likewise; attestation generation and verification never ran. `fuzz/Cargo.lock` is not covered by the dependency gate |
| A10 | Engineering standards: coverage above 85 % plus ratchet, tests, Conventional Commits, SemVer check, docs gate | **Met with documented limitations** | Coverage 96.26 %; 61 commits pass `check-commits.sh`; `scripts/tests/*` and `lints.sh` show gates failing on deliberate violations; compat and docs gates pass | The ratchet floor file `coverage-floor.txt` still reads 85.00 against 96.26 measured, so the ratchet does not yet protect the gain. TDD evidence is the commit history, read by the author. Every gate has run locally; none has run in CI |
| A11 | External trial on at least two public repositories | **Met with documented limitations** | `docs/research/study-003-external-trial.md`, `study/external-trial/results.json`: flask and zod, 112 changesets, 0 failures, all deterministic, repos unmodified; re-run on the final build with the same result; findings drove role rules 4 and the limitations page | Run by the agent, not by a maintainer. Two repositories, two languages. Found a real gap: 22 of 50 recent TypeScript commits hit a `parse_error` from the grammar |

Count: Met with limitations 7 (A2, A3, A4, A6, A7, A10, A11); Not met as written 1 (A5, partly met); Not verified 2 (A1, A8); A9
splits into met with limitations and not verified. Zero are "met, independently verified". Compared with the earlier report, A3
moved from not met to met with limitations by re-measurement after two detector fixes, and A5 from nothing to partly met.

## Defects and contradictions found in this phase

Resolved in this phase (local commits):

1. **`export_added` false positive on `export *` replaced by explicit names** (A3): fixed in `1259e0d` (definitions rules 2). A name
   change next to a wildcard is now `export_declaration_*`; wildcards are `export_wildcard_*`. Residual limits stay in
   `docs/product/limitations.md`: a name that moves between files still reads as a removal plus an addition, and `export =` and
   `module.exports` are not read.
2. **`manifest_changed_lockfile_unchanged` fired when no lockfile governs the manifest** (create-vite templates): fixed in
   `b0c8df7` (manifest rules 3). The population on the audit frame fell from 93 to 7 firings; the sampled drops were 13 template
   manifests and one lockfile-less root. Recall of the narrower rule was not measured.
3. **Planning-system contradiction** between ADR 0001 / `docs/adr/README.md` and `AGENTS.md`: `AGENTS.md` now states that GitHub
   Issues and Milestones are the only planning system and that durable requirements and decisions live in the repository
   (`3d12eb5`). ADR 0001 line 43 still records the historical supersession of the private Backlog.md rule, deliberately.
4. **Fact ids embed detector rule versions** against ADR 0009 decision 2: ADR 0009 was revised (`90b8f1d`) to separate schema
   compatibility, detector corrections and identity: a detector correction bumps its `detector_version` and is a PATCH, ids are
   unique per document but not stable across releases, and the baselines guarantee schema shape, not byte or fact equality. The
   ADR is still `proposed`.
5. **Quadratic time in the Python call-signal pass** (new, found by the A5 smoke test): `node.parent()` in tree-sitter walks from
   the root, so 16,384 nested calls took about 94 s in a debug build. Fixed in `c27e7e9`; output unchanged, so no rule version
   was bumped. Other bombs still take up to 1.7 s per input in a debug build (`**/` x 21,845 in a Python source, `"` x 65,536,
   3,276 duplicate `export const a`); they are bounded by the byte and node budgets, not by time.

Open:

6. **`dependency_removed` on a move between sections and on a copied manifest.** Two of 24 items in the redrawn dependency-pairing
   sample. The first is a literal per-section claim whose sibling `dependency_added` is also reported; the second is the documented
   copy-source limitation. Not changed.
7. **A name or function that moves between files** is reported as removed in one and added in the other (6 ambiguous items in the
   uniform sample). Documented, not changed.
8. `study/v1-pilot/role_audit.py classify` had a flaky temporary-directory cleanup error on macOS in an earlier run; it did not
   occur in this phase. Not fixed.

## Remaining security concerns

- **Memory-unsafe C on hostile input.** libgit2 and the tree-sitter parsers run on attacker-controlled objects and source. Rust
  `unsafe` is forbidden in the workspace, but that does not cover these. Mitigations: no network transport (gate), no filters,
  hooks or `git` process, byte, node and fact budgets, a kill switch. Partly mitigated by the bounded smoke tests and the fuzz targets (A5); not covered: malformed Git objects and packfiles, long fuzz runs, and a fuzz job in CI.
- **Grammar staleness.** `tree-sitter-typescript` 0.23.2 cannot parse variance modifiers; the result is a loud gap, not a silent
  one (invariant 3 holds), but TypeScript coverage is lower than the pack name suggests.
- **Action trust.** The Action verifies the release it installs, but an input can point it at another repository; what that means
  for trust is an open question in ADR 0008.
- **Release pipeline untested.** Attestation identity, the protected `release` environment and the tag ruleset are designed and
  linted, not exercised. A mistake there is a supply-chain defect that no local check can show.
- **Evidence is model-judged.** Both audits and the role holdout used blind model adjudicators; a shared blind spot between model
  and detector author would not appear. Audits sample firings, so they cannot show missed facts: the narrower rules of this phase
  raised precision with an unmeasured effect on recall.
- **Fuzz crate outside the dependency gate.** `fuzz/` is a separate workspace with its own lockfile; `cargo deny` runs on the main
  workspace only, and the crate is never built by CI. It ships no code to users.

## Operational risks

- CI has never run. Every gate here passed locally on one OS; the first hosted run may fail for reasons unrelated to the code
  (tool pins such as mise 2026.12.6, runner images `macos-15-intel`, `windows-2025`, path separators on Windows).
- Windows and Linux behaviour of path handling, line endings and golden files is unobserved (`output_matches_the_golden_file_on_every_platform`
  has only run on macOS).
- `action-selftest.yml` needs a published release, but `release.yml` only creates a draft: a human must publish before the
  self-test can run, and a flawed release then exists publicly. Consider a pre-release for the first run.
- Release-please opens the release PR only; nothing creates the tag, so tagging is a manual step that the tag ruleset must permit.
- `version.txt` is `0.0.0` while `release-as` forces `1.0.0`; the first release PR is the first place that mismatch is exercised.

## Unresolved decisions (for the maintainer; none changes a threshold)

- Accept, amend or reject ADR 0009 as revised (decisions 7 to 9): in particular that detector corrections are PATCH releases,
  fact ids are not a cross-version key, and a version-free `key` field is deferred. All ADRs remain `proposed`.
- Whether to raise `coverage-floor.txt` from 85.00 so the ratchet protects the measured 96.26 %.
- Whether a scheduled coverage-guided fuzz job (hours) and a malformed-Git-object generator are in scope for 1.0; without them A5
  stays not met as written.
- Whether `dependency_removed` should treat a move between sections as a move (open defect 6).
- Whether the human spot-check of the role audit is performed before 1.0 (A4).
- The Action input that can point at another repository (ADR 0008 open question).

## Exact release steps (not authorised; for the GitHub validation phase)

Everything below needs the owner's authorisation, because each step writes to GitHub.

1. Decide the open items below (accept ADR 0009 as revised, or amend it) and record them.
2. Optionally label the 60-row human spot-check, score it, and update study 002 and the A4 status.
3. Push `feat/v1` to the remote as a branch and open a pull request against `main`; do not merge. Let `ci` run on all matrix
   platforms. Read the determinism comparison artifact (`scripts/compare-determinism.sh`) and the A7 benchmark result.
4. Fix whatever hosted CI finds, on the branch, with Conventional Commits.
5. Configure the repository: tag ruleset for `v*`, the protected `release` environment with a required reviewer, attestations
   enabled, branch protection on `main`.
6. After approval, merge. Dispatch `release-please` on `main`; review the release pull request (changelog, `1.0.0`, `Cargo.lock`
   versions); merge it.
7. Create the annotated tag `v1.0.0` on the merge commit (manual).
8. Dispatch `release` from the tag with `publish` false first; read the verify, attest and verify-attestation jobs. Repeat with
   `publish` true, approve the `release` environment; this creates a draft.
9. Inspect the draft assets, checksums and attestation with `scripts/verify-release.sh`; publish the draft.
10. Dispatch `action-selftest` with `1.0.0`; record the cold start per platform for A8. Run `scripts/tests/live-attestation.sh`.
11. Deploy the documentation only after that, through the docs workflow.

## Stop point

Local work is complete and committed on `feat/v1`. The next phase (release steps 3 onward) changes GitHub state and has not been
authorised. No push, merge, tag, publish, deployment, repository setting, Issue or Milestone has been created.
