# ADR review packet (v1)

Purpose: give the reviewer what is needed to accept, amend or reject ADRs 0001–0009 without re-deriving the evidence. All nine
ADRs are `Status: proposed`. Nothing here was accepted by an agent. Revisions made after implementation are appended to the ADRs
under "Revision notes (proposed, not accepted)"; the original decision text was changed only where it contradicted what was
built (ADR 0008 `detectors`, ADR 0009 decision 5).

Evidence base: branch `feat/v1`, pushed, pull request #1 open and not merged. Model verdicts in the audits are model verdicts; no human has
labelled anything (see "Human review" below).

*Superseded as the entry point by `planning/v1-approval-packet.md` (2026-12-15), which carries the final decisions, the revised A5, the A4 sheet, the settings and the release sequence. ADR 0007's reconciliation note is appended to the ADR itself.*

## Decision table (2026-12-15, after the security and governance pass)

Verdicts are a recommendation. All nine ADRs are still `Status: proposed`; the agent accepted none. "Ready" means the text
matches the code and the evidence, and nothing the ADR claims is outstanding. "Amend" names the text change that must be made (or
the evidence that must exist) first.

| ADR | Decision in one line | Verdict | Why, and what is outstanding |
|---|---|---|---|
| 0001 | Clean-slate rebuild, name retained, not published as `prisk` on crates.io | **Ready** | Matches the repository. Accepting it also accepts its revision note that GitHub Issues and Milestones replace the Backlog.md rule (the `AGENTS.md` on `main` still names a private Backlog.md repository; the merge changes that file). No issues exist yet. |
| 0002 | Observations, not scores | **Ready** | No score field exists in the schema; the scope guard is in `AGENTS.md` and the docs. |
| 0003 | Determinism contract | **Ready after the revision note is accepted** | Cross-OS byte identity now measured on five hosted platforms (A1). The revision note adds the always-on wall-clock limit enforced by a supervising process: whether a hang gives a document or exit 4 may depend on the machine; a produced document never does. |
| 0004 | Trust model, no execution of the change | **Ready after the revision note is accepted** | Adds the one exception: `prisk facts` starts a copy of itself as a watchdog. Enforced by `only_the_supervisor_starts_a_process`; invariant 2 holds because nothing from a repository selects the program or its arguments. |
| 0005 | Rust, pinned libgit2, three product crates | **Amend (done, proposed)** | Revision notes record four crates and the libgit2 hang mitigation. Residual: the pinned library has an unfixed hang and a leak. The title still says "three-crate"; renaming it is an optional wording change. Revisit when libgit2 2.0.0 is stable. |
| 0006 | Language analyzer packs | **Ready with a named limitation** | TypeScript variance modifiers are a loud `parse_error` gap (22 of 50 commits in one trial). Accept the limitation or schedule a grammar change; either way is not blocking. |
| 0007 | Detector validation gate | **Not ready: hold** | Its own protocol calls for a 20 % human spot-check; none exists (A4 incomplete). The rare detectors rest on 20-firing audits that cannot show 48 of 50, `export_added` scored 15/20 on its sample, and every verdict is model-made. Accept only with the human spot-check done, or after amending the text to say what the 1.0 evidence tier actually is (model-adjudicated, small rare-kind samples). |
| 0008 | Interfaces and distribution | **Ready after the revision note is accepted** | The Action's `repository` input is gone (own repository only, `path` inside the workspace); `detectors` was dropped. Live attestation and the real release download are still unproven until a release exists (A8, A9). |
| 0009 | Compatibility contract and versioning | **Ready, with two named residuals** | The tag comparison in `scripts/check-compat.sh` and the baseline re-freeze only run once `v1.0.0` exists; the id-churn trade-off (decisions 7 and 8) is accepted by the text, and whether it is right for machine consumers is a judgement. Status text still says "not accepted". |

Summary: five ADRs can be accepted as written once the maintainer reads them (0001, 0002, 0006, 0009 and, after revision notes, 0003,
0004, 0008); 0005 is amended; **0007 should not be accepted** on the current evidence.

## Contradictions

### C1. Planning system (ADR 0001, `docs/adr/README.md`, `AGENTS.md`) - resolved in the text, pending the maintainer

- Resolved on 2026-12-14: `AGENTS.md` section 3 (commit `3d12eb5`) states that GitHub Issues and Milestones are the only
  authoritative planning system, and ADR 0001 now carries a revision note that supersedes the Backlog.md rule for v1.
  `docs/adr/README.md:3` already said so.
- Still open: no GitHub Issues or Milestones exist yet. `planning/github/` holds unpublished drafts, and creating the issues and
  milestones needs the maintainer's instruction.

### C2. Crate count (ADR 0005)

- ADR 0005 says three crates. A fourth exists: `prisk-testkit` (test fixtures built with libgit2 plumbing, no `git` executable,
  `crates/prisk-testkit/src/*.rs`). It is a dev-dependency of `prisk-cli` and `prisk-git`
  (`crates/prisk-cli/Cargo.toml:24`, `crates/prisk-git/Cargo.toml:19`), and `publish` is inherited from the workspace (`false`).
- The ADR cites a 1.3 MB binary for the git backend; the release `prisk` binary measures 5.65 MB (`target/release/prisk`, with
  tree-sitter grammars and the rest of the CLI). The two numbers measure different things; the ADR figure is not a size budget.
- Suggested handling: amend the ADR to "three product crates plus a test-only fixture crate".

## Evidence per decision

### D1. Determinism (ADR 0003)

Verified locally:
- `crates/prisk-core/src` contains no `HashMap`, `HashSet`, `Instant`, `SystemTime`, `f32`, `f64` or threads (grep empty).
- `clippy.toml` disallows `std::process::Command` and `std::env::var`.
- Document digest is SHA-256 over the canonical bytes without the digest field (`crates/prisk-core/src/document.rs:246-270`).
- Repeated runs byte-identical: external trial, 112 changesets, all byte-deterministic (study 003).

Not verified:
- Cross-platform byte equality. The CI job `.github/workflows/ci.yml:41-102` builds four targets, runs
  `scripts/determinism-fixture.sh` and `scripts/determinism-corpus.py`, and compares with `scripts/compare-determinism.sh`.
  It has never run on GitHub. Windows and Linux were never run locally. The claim rests on design (no floats, ordered maps,
  no locale/time/env input), not on measurement.

### G1. Language packs (ADR 0006)

- Pinned: tree-sitter 0.27.2, typescript 0.23.2, javascript 0.25.0, python 0.25.0 (`Cargo.toml:21-24`).
- The tracked risk "grammar crate staleness" materialised: `tree-sitter-typescript` 0.23.2, the latest official release, does not
  parse variance modifiers on type parameters (`interface X<out T>`). Each such file is a `parse_error` gap, never a silent skip
  (invariant 3 holds). In the last 50 commits of one large TypeScript library, 22 were affected (study 003).
- Reviewer question: accept the gap and the documented limitation (`docs/product/limitations.md`), or schedule a grammar
  replacement or patch before 1.0. The replacement path is not decided.

### V1/V2. Detector validation gate (ADR 0007)

- Thresholds in the ADR: natural-precision audit of 50 random real firings per detector, at least 48 correct; role accuracy at
  least 95 % of 300 sampled files; below threshold means disabled by default.
- Role accuracy (A4): holdout of 300 files, adjudicated by a blind model; 285/300 unchanged after the final rules, the
  re-classification is byte-identical to the recorded result. Details in `study/v1-pilot/data/role_audit_holdout_results.json`.
  The protocol's human spot-check of at least 20 % is prepared (60 blind rows, `study/v1-pilot/data/role_audit_human_sheet.csv`,
  scorer `study/v1-pilot/human_spotcheck.py score`) and **not done**: no human labelled it. The scorer refuses to report without
  labels.
- Natural precision: the seven commonly firing kinds were audited at 50 firings; the rare groups at 20 per group. That cannot
  support "48 of 50" for the rare groups (20 of 20 correct allows a true precision near 84 %). Four kinds (`focus_marker_added`
  and the three `install_script_*` kinds) never fired in the sampled history and rest on designed cases only.
- Stratified audit re-run for test-weakening rules 3 and manifest rules 2 (`docs/research/study-002-product-audits.md` section 2c,
  95 firings judged afresh): execution surface 20/20, dependency pairing 20/20 (seven literal-true items with a caveat: no governing
  lockfile exists), test weakening 35/35, **`export_added` 15/20**. The five failures are one Vite commit that replaced
  `export * from` by explicit names; confirmed against the git objects. Earlier passes had scored them "ambiguous, correct" and
  reported 20/20; that was too generous and is corrected in the study. Reviewer question: fix the detector, suppress the kind, or
  accept the documented limitation; no detector was changed.
- All verdicts are model verdicts. The reviewer decides whether ADR 0007 is satisfied by this evidence, satisfied in part, or
  needs the human spot-check and a larger rare-kind sample first.

### I1. Interfaces (ADR 0008)

- CLI is `facts` and `schema` only. Exit codes verified against `crates/prisk-cli/src/cli.rs:13-18`
  (0 ok, 1 internal, 2 usage, 3 input, 4 killed by `--kill-after-ms`, 5 gaps with `--fail-on-gaps`).
- Action is a composite `action.yml`; install verifies `gh attestation verify` and sha256 (`scripts/action/install.sh:67-80`).
  Release workflow builds five targets (`.github/workflows/release.yml`).
- None of this has run on GitHub: the Action cold-start (A8, under 15 s) and the attestation path are unmeasured.
- Resolved for 1.0.0 (proposed): the `repository` input was removed; the Action verifies only its own repository's release.

### S1. Versioning (ADR 0009)

- Decision 5 was reworded: before the first release tag there is nothing to be compatible with, so baselines are drafts; the gate
  `scripts/check-compat.sh` compares against the last `v*` tag once one exists.
- Open question: fact ids embed the detector rule version (for example `manifest/2:...`). A PATCH-level rule correction therefore
  changes fact ids, in tension with decision 2 (rule corrections are PATCH). Resolutions: drop the rule version from ids, or
  count id-changing rule corrections as MINOR after 1.0. Neither chosen.
- Release state: `release-please-config.json` sets `release-as: 1.0.0`, `version.txt` is `0.0.0`, no tags exist.

### ADR 0009 acceptance checklist (prepared, not accepted)

Status stays `proposed`. Each decision, the evidence that it holds on `feat/v1`, and what the reviewer still has to judge:

| Decision | Evidence | Left to the reviewer |
|---|---|---|
| 1 Public contract | `docs/reference/` lists the CLI, schema and Action inputs; library crates are `publish = false` (`Cargo.toml`) | None; the Action has no `repository` input |
| 2 SemVer, MINOR before 1.0 | `release-please-config.json` (`release-as: 1.0.0`); `scripts/tests/test-release-config.sh` | None |
| 3 Schema has its own major | `schema` is `prisk-facts/1` in every golden; `crates/prisk-cli/tests/compat.rs` rejects removed properties, changed types and narrowed enums | None |
| 4 Bytes stable per version triple | 120 changesets x 3 runs identical locally and in CI; byte-identical across five platforms in the `compare` job (see the validation report) | None |
| 5 Baselines compared with the last tag | `scripts/check-compat.sh` compares against `git tag --list 'v[0-9]*'`; no tag exists, so only the draft-baseline checks run | Accept that the tag comparison is unexercised until `v1.0.0` |
| 6 What baselines guarantee | `compat.rs` tests above; `compat/README.md` | None |
| 7 Detector correction is PATCH with a version bump | Exercised twice on this branch: definitions rules 1 to 2 (`1259e0d`), manifest rules 2 to 3 (`b0c8df7`) and 3 to 4 (`66d5bc9`); each bumped the pin in tests and goldens | Nothing automated checks that a PATCH changed only the facts its changelog names (stated in the ADR's limitations) |
| 8 Ids embed the rule version | `id` field in `crates/prisk-core/src/document.rs:67`; goldens changed ids when manifest rules went 3 to 4 | Whether a version-free `key` should be added in a later MINOR (the ADR defers it) |
| 9 Snapshots valid per version | Documented in `docs/reference/`; golden regeneration needs `PRISK_UPDATE_GOLDEN=1` | None |

Resolved by the evidence above: open question S1 as written (id churn versus PATCH rule corrections) is answered by decisions 7 and 8,
which accept the churn and tell consumers not to persist ids. Not resolved: whether that is the right trade for machine consumers.

## Human review

The agent cannot supply any of: the 20 % human role spot-check, a human second opinion on the model-adjudicated firings, or an
independent platform run. Everything in the "Needs the reviewer" column above that touches those is therefore listed as a
limitation, not as a pass.

## Edits that accompany this packet (all proposed)

- `docs/adr/0006-language-analyzer-packs.md`, `0007-detector-validation-gate.md`, `0008-interfaces-and-distribution.md`,
  `0009-compatibility-contract-and-versioning.md`: revision notes, plus the two text corrections named at the top.
- Added later (2026-12-14, still proposed): ADR 0001 revision note (C1), ADR 0005 revision note (crate count, libgit2 hang), and
  ADR 0009 restated into three separately governed parts (schema compatibility, detector corrections, fact-id stability).
