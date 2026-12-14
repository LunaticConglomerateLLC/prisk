# PRisk v1 acceptance report

Branch `feat/v1`, 53 commits ahead of `main`, local only: nothing has been pushed, merged, tagged, published or deployed. Built and
measured on macOS arm64 only. Version in the binary is `0.0.0`; `release-please-config.json` pins `release-as: 1.0.0`.

Criteria are those of `planning/product-definition.md` section 10 (A1 to A11). Status vocabulary:

- **Met, independently verified**: checked by a tool or procedure that does not depend on the author's own judgement.
- **Met with documented limitations**: the measured result meets the criterion; something in the verification is weaker than the
  criterion asks for, and the weakness is named.
- **Not met**: evidence shows the criterion is not satisfied as written.
- **Not verified**: cannot be checked from this machine without the GitHub validation phase.

No criterion is marked "Met, independently verified" on the strength of a model verdict. No human has labelled any audit.

## Local verification run for this report

| Check | Result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets --all-features` | no warnings |
| `cargo test --workspace --all-features` | 229 passed, 0 failed, 12 suites |
| `cargo deny --all-features check` | advisories, bans, licenses, sources ok |
| `mkdocs build --strict` | builds; `check-docs.sh` link check 0 errors |
| `scripts/check-compat.sh`, `check-no-network-features.sh`, `check-workflows.sh`, `check-tools.sh`, `check-shell.sh`, `check-commits.sh` (53 commits) | pass |
| `scripts/tests/run.sh` (self-tests of the gates, `lints.sh` rejects deliberate violations) | exit 0, no failing suite |
| `scripts/coverage.sh` | production line coverage 2468/2572 = 95.95 %, gate passed (rule `covered*100 > 85*total`) |
| `scripts/bench-perf.py` | 500 files, 20,000 lines, 20 runs: p95 0.854 s, peak RSS 337.8 MiB |
| `scripts/determinism-corpus.py` | 120 changesets x 3 runs byte-identical; corpus sha256 `64a0dc58285966c146b462ee0fc115f00783b8dbdae6f096da271bd5828a5c1b` |
| SHA pins in workflows | all five third-party actions match the tag they are commented with, checked against the upstream tags with `git ls-remote` (checkout v7.0.1, attest v4.2.2, download-artifact v8.0.2, upload-artifact v7.0.2, mise-action v5.6.0) |

## Matrix

| # | Criterion | Status | Evidence | What is missing |
|---|---|---|---|---|
| A1 | Cross-OS byte-identical determinism, 100+ changesets | **Not verified** | Local macOS arm64: 120 generated changesets x 3 runs identical; external trial 112 changesets byte-deterministic; negative case `scripts/tests/test-determinism.sh` (7 pass); CI job `.github/workflows/ci.yml:41-102` compares four platforms | The cross-OS job has never executed. Linux and Windows were never run, so the criterion's actual claim (identical across OSs) rests on design: no floats, no hash-ordered maps, no clock or environment in `prisk-core` |
| A2 | Every changed path exactly once | **Met with documented limitations** | `crates/prisk-cli/tests/functional.rs:52` (`every_changed_path_has_exactly_one_ledger_entry`), `adversarial_changeset_is_fully_accounted_for_without_a_crash`; trial 112/112 | The criterion names a property test over generated changesets; only functional and adversarial fixtures exist. Proptests cover ordering and canonical JSON, not accounting |
| A3 | Per-detector correctness; natural precision at least 48 of 50 | **Not met** (partly met) | Fixture categories and the git oracle for line counts (`crates/prisk-git/tests/acquire.rs:447`, `git diff --numstat -M50%`) pass. Uniform audit of 50 firings: 50/50 model verdict across seven common kinds (study 002 section 1), reached on run 2 after a documented protocol deviation (run 1 scored 36/50 because the sheet cut diffs; the sample was unchanged). Stratified re-run (section 2c, 95 firings): execution surface 20/20, dependency pairing 20/20, test weakening 35/35, **`export_added` 15/20** | `export_added` fails on this sample: five false positives from one Vite commit that replaced `export * from` by explicit names (confirmed against git objects). Rare groups have 20 firings, which cannot show 48 of 50. `focus_marker_added` and the three `install_script_*` kinds never fired in the sampled history and rest on 38 designed cases written by the detector author. Seven dependency-pairing items are literally true but concern manifests no lockfile governs. All verdicts are model verdicts |
| A4 | Role accuracy at least 95 % of 300 files; agent adjudication plus at least 20 % human spot-check | **Met with documented limitations** | Frozen holdout 285/300 = 95.0 % (Wilson 91.9 to 96.9 %) with role rules 3; re-classified with role rules 4 the file is byte-identical. Development sample 291/300 = 97.0 % (not a validation figure: rules were tuned on it) | The human spot-check has not been done. Sheet prepared (60 blind rows, `study/v1-pilot/data/role_audit_human_sheet.csv`), scorer `study/v1-pilot/human_spotcheck.py score` refuses to report without labels. 95.0 % is exactly at the threshold; the interval's lower bound is below it. The criterion was not redefined as a confidence bound |
| A5 | Robustness: fuzz, bomb, deep-nesting corpus never panics or exceeds memory | **Not met** as written | Deep nesting: `pathologically_nested_source_is_a_gap_not_a_crash`, `deeply_nested_json_is_an_error_not_a_crash`; budgets on bytes, nodes and facts with gap tests (`crates/prisk-core/src/assess/tests.rs:382,635,800`, `crates/prisk-git/tests/acquire.rs:259`); `clippy` denies `unwrap`, `expect`, `panic`, indexing outside tests | No fuzz harness exists in the repository and no fuzz smoke runs in CI, which is what the criterion names. No decompression-bomb fixture beyond the byte budget. Parsers are C code (libgit2, tree-sitter) handling hostile input |
| A6 | Interface: outputs validate against the schema; exit codes as documented | **Met with documented limitations** | `crates/prisk-cli/tests/functional.rs:33` validates fixture and golden outputs against `schema/prisk-facts-1.schema.json`; exit codes 0 to 5 each tested (`cli.rs:13-18`); compat baselines intact | "100 % of outputs on the corpus": the 120-changeset corpus and the 112 trial outputs were not individually schema-validated in this pass (no JSON Schema validator in the local Python environment) |
| A7 | p95 at most 2 s and RSS at most 512 MiB on 500 files, 20k lines, reference runner | **Met with documented limitations** | p95 0.854 s, peak RSS 337.8 MiB, 20 runs; external trial medians 33 and 56 ms per commit | Measured on a developer laptop, not the reference runner; CI benchmark gate has not run |
| A8 | Action cold start under 15 s, attestation and checksum verified, tampered artifact refused | **Not verified** | `action.yml`, `scripts/action/install.sh:67-80`, `scripts/tests/test-action.sh` (local, against fixtures); `.github/workflows/action-selftest.yml` exists | Needs a published release and GitHub runners. Cold start never measured. Live attestation (`scripts/tests/live-attestation.sh`) never run |
| A9 | Supply chain: SHA-pinned actions, `cargo deny` clean, tag ruleset, provenance | **Met with documented limitations** (pins and deny); **Not verified** (ruleset, provenance) | Pins match upstream tags (table above); `cargo deny` clean; `check-no-network-features.sh`; `check-workflows.sh` (actionlint and zizmor rules) passes; `libgit2-sys 0.18.8+1.9.7` pinned in `Cargo.lock` | The tag ruleset is a GitHub setting and does not exist yet; the `release` protected environment likewise; attestation generation and verification never ran |
| A10 | Engineering standards: coverage above 85 % plus ratchet, tests, Conventional Commits, SemVer check, docs gate | **Met with documented limitations** | Coverage 95.95 %; 53 commits pass `check-commits.sh`; `scripts/tests/*` and `lints.sh` show gates failing on deliberate violations; compat and docs gates pass | The ratchet floor file `coverage-floor.txt` still reads 85.00 against 95.95 measured, so the ratchet does not yet protect the gain. TDD evidence is the commit history, read by the author. Every gate has run locally; none has run in CI |
| A11 | External trial on at least two public repositories | **Met with documented limitations** | `docs/research/study-003-external-trial.md`, `study/external-trial/results.json`: flask and zod, 112 changesets, 0 failures, all deterministic, repos unmodified; findings drove role rules 4 and the limitations page | Run by the agent, not by a maintainer. Two repositories, two languages. Found a real gap: 22 of 50 recent TypeScript commits hit a `parse_error` from the grammar |

Count: Met with limitations 6 (A2, A4, A6, A7, A10, A11); Not met 2 (A3, A5); Not verified 2 (A1, A8); A9 splits into met with
limitations and not verified. Zero are "met, independently verified".

## Defects and contradictions found in this phase

1. **`export_added` false positive on `export *` replaced by explicit names** (A3). Documented as a limitation; the precision
   cost is five in 20 sampled firings. The earlier audit passes scored these as "ambiguous, correct" and reported 20/20; the study
   now states the correction. Options for the reviewer: resolve star re-exports, suppress the fact when a star re-export existed,
   or disable the kind by default.
2. **`manifest_changed_lockfile_unchanged` fires when no lockfile governs the manifest** (create-vite templates). Literally true;
   a consumer may read it as a missing lockfile update. Not changed.
3. **Planning system contradiction** between ADR 0001 / `docs/adr/README.md` and `AGENTS.md` (see `planning/adr-review-packet.md`
   C1). `AGENTS.md` was not edited.
4. **Fact ids embed detector rule versions**, so a PATCH-level rule correction changes ids, in tension with ADR 0009 decision 2.
5. `study/v1-pilot/role_audit.py classify` has a flaky temporary-directory cleanup error on macOS; a retry succeeds. Not fixed.

## Remaining security concerns

- **Memory-unsafe C on hostile input.** libgit2 and the tree-sitter parsers run on attacker-controlled objects and source. Rust
  `unsafe` is forbidden in the workspace, but that does not cover these. Mitigations: no network transport (gate), no filters,
  hooks or `git` process, byte, node and fact budgets, a kill switch. Not mitigated: no fuzzing (A5).
- **Grammar staleness.** `tree-sitter-typescript` 0.23.2 cannot parse variance modifiers; the result is a loud gap, not a silent
  one (invariant 3 holds), but TypeScript coverage is lower than the pack name suggests.
- **Action trust.** The Action verifies the release it installs, but an input can point it at another repository; what that means
  for trust is an open question in ADR 0008.
- **Release pipeline untested.** Attestation identity, the protected `release` environment and the tag ruleset are designed and
  linted, not exercised. A mistake there is a supply-chain defect that no local check can show.
- **Evidence is model-judged.** Both audits and the role holdout used blind model adjudicators; a shared blind spot between model
  and detector author would not appear.

## Operational risks

- CI has never run. Every gate here passed locally on one OS; the first hosted run may fail for reasons unrelated to the code
  (tool pins such as mise 2026.12.6, runner images `macos-15-intel`, `windows-2025`, path separators on Windows).
- Windows and Linux behaviour of path handling, line endings and golden files is unobserved (`output_matches_the_golden_file_on_every_platform`
  has only run on macOS).
- `action-selftest.yml` needs a published release, but `release.yml` only creates a draft: a human must publish before the
  self-test can run, and a flawed release then exists publicly. Consider a pre-release for the first run.
- Release-please opens the release PR only; nothing creates the tag, so tagging is a manual step that the tag ruleset must permit.
- `version.txt` is `0.0.0` while `release-as` forces `1.0.0`; the first release PR is the first place that mismatch is exercised.
- Planning lives in two places (see defect 3), so work items may be tracked in a system the other one ignores.

## Exact release steps (not authorised; for the GitHub validation phase)

Everything below needs the owner's authorisation, because each step writes to GitHub.

1. Resolve defect 3 and decide on defect 1 (fix, suppress, or accept with the limitation).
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

Local work is complete and committed on `feat/v1`. The next phase (steps 3 onward) changes GitHub state and has not been
authorised. No push, merge, tag, publish, deployment, repository setting, Issue or Milestone has been created.
