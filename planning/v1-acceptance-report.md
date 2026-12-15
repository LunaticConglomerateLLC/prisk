# PRisk v1 acceptance report

> **Update 2026-12-15 (second hosted phase).** Head `52ee642f` (remote id): `ci` 49510263652, `action-validate` 49510263823,
> `release-rehearsal` 49510263588 and `fuzz-extended` 49510263610 all green; see "Second hosted phase" below for what moved and
> what did not. Rows A5, A8 and A9 below carry the new evidence in their last paragraph. The measurements in the first paragraph
> that follows are from the earlier head and are kept as recorded.

Branch `feat/v1`, pull request #1 against `main` of the GitHub repository (open, not merged). Local measurements below were taken
on macOS arm64 from the release build of `b13f253`; the GitHub validation section records what hosted runners measured on the
pull-request head `7ce6b17` (run 49329396370) and the Action validation of the same head (run 49329396375). Version in the binary is
`0.0.0`; `release-please-config.json` pins `release-as: 1.0.0`. Nothing has been merged, tagged, published or deployed.

The remote repository uses the SHA-256 object format, so the branch was pushed as a converted copy of the local SHA-1 history
(identical trees, different commit ids, so the ids above are the remote ones). A placeholder commit that the repository's own
bootstrap had created on `main` was replaced by the converted baseline; no other history existed.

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
| `scripts/check-compat.sh`, `check-no-network-features.sh`, `check-workflows.sh`, `check-tools.sh`, `check-shell.sh`, `check-commits.sh` (71 commits) | pass |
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
| A1 | Cross-OS byte-identical determinism, 100+ changesets | **Met, independently verified** (on hosted runners; limits below) | GitHub run 49329396370 (head `7ce6b17`, PR #1): `.github/workflows/ci.yml` builds and runs the fixed fixture and the 120-changeset generated corpus on linux-x86_64, linux-arm64, macos-arm64, macos-x86_64 and windows-x86_64, uploads each output, and the `compare` job (`scripts/compare-determinism.sh`) reports "5 outputs are byte-identical". Also: 120 changesets x 3 runs identical on every runner and locally; external trial 112 changesets byte-deterministic on macOS; negative case `scripts/tests/test-determinism.sh` | One run on one toolchain pin; the corpus is generated by the author, and the real-repository trial ran on macOS only. Targets other than the five above (for example musl) were not run. The comparison is mechanical, but a shared blind spot in the generator would not show. The first Windows run failed after the corpus had passed, only because the script printed a check mark under cp1252 (fixed in `cab367d`; the output itself was never at fault) |
| A2 | Every changed path exactly once | **Met with documented limitations** | `crates/prisk-cli/tests/functional.rs:52` (`every_changed_path_has_exactly_one_ledger_entry`), `adversarial_changeset_is_fully_accounted_for_without_a_crash`; the `assess` fuzz entry point (`crates/prisk-testkit/src/untrusted.rs`) asserts the ledger has exactly one entry for a generated one-file changeset; trial 112/112 | The criterion names a property test over generated changesets; the fuzz entry point checks one-file changesets only, and the proptests cover ordering and canonical JSON, not accounting over many-file changesets |
| A3 | Per-detector correctness; natural precision at least 48 of 50 | **Met with documented limitations** (was **Not met**) | Fixture categories and the git oracle for line counts (`crates/prisk-git/tests/acquire.rs:447`) pass; designed cases 38/38. The literal criterion, a natural-precision audit of 50 random firings: 50/50 on the sample redrawn for the final build (the earlier sample scored 50/50 too, after a documented protocol deviation, see study 002 section 2). Stratified re-run on the final build: execution surface 20/20, test weakening 35/35, `export_added` 20/20, dependency pairing 22/24 (two `dependency_removed` items: a move between dependency sections, and a copy compared with its source, a documented limitation) | The status moved only because the two defects behind the old 15/20 `export_added` and the unlimited `manifest_changed_lockfile_unchanged` were fixed (`1259e0d`, `b0c8df7`); that is a re-measurement on a changed detector, not the same detector passing. ADR 0007 asks 48 of 50 per detector and the stratified groups have 20 items each (20/20 still allows a true precision of about 84 %); `focus_marker_added` and the three `install_script_*` kinds never fired in the sampled history and rest on designed cases written by the detector author. Recall was not measured. All verdicts are model verdicts, with author re-verification of the contested items. After the last two detector corrections: the two `dependency_removed` errors in the dependency-pairing sample are fixed (manifest rules 4) with regression tests but the audit sample was not drawn again; the pairing rework (93 to 7 firings) was assessed in study 002 section 2e: all 86 lost firings were checked against the lockfile and none was a true positive, and on 27 labelled cases precision went from 11/16 to 11/11 with recall unchanged at 11/16. Recall of the whole product on real histories is still unmeasured |
| A4 | Role accuracy at least 95 % of 300 files; agent adjudication plus at least 20 % human spot-check | **Met with documented limitations** | Frozen holdout 285/300 = 95.0 % (Wilson 91.9 to 96.9 %) with role rules 4 on the final build, classification byte-identical. Development sample 291/300 = 97.0 % (not a validation figure: rules were tuned on it) | The human spot-check has not been done. Sheet prepared (60 blind rows, `study/v1-pilot/data/role_audit_human_sheet.csv`), scorer `study/v1-pilot/human_spotcheck.py score` refuses to report without labels. 95.0 % is exactly at the threshold; the interval's lower bound is below it. The criterion was not redefined as a confidence bound |
| A5 | Robustness: fuzz, bomb, deep-nesting corpus never panics or exceeds memory | **Not met** as written (partly met) | Bounded smoke tests run with `cargo test` and so in CI once CI runs: seeds, 250 seeded mutations each, 28 resource bombs, every one-byte input, determinism assertions (`crates/prisk-testkit/tests/robustness.rs`, entry points `crates/prisk-testkit/src/untrusted.rs`); libFuzzer targets in `fuzz/` run through `scripts/fuzz.sh` (45 s per target here, counts above, no finding); a bounded 20 s per target smoke (`scripts/fuzz-smoke.sh`, 64 KiB inputs, 2 GiB RSS, 10 s per input, hard kill, 25 min job limit) is the `fuzz` job in `.github/workflows/ci.yml`; it passed on GitHub (run 49329396370, ubuntu-24.04, 4 min 04 s of a 25 min limit, 20 s per target: `source` 66,654, `manifest` 228,670, `pairing` 104,805, `paths` 286,454, `assess` 21,307 executions, no artifact) and locally with no finding (peak 533 MiB); regression inputs are replayed with a 30 s ceiling (`crates/prisk-testkit/regressions/`, red-green shown on the pre-fix Python code). The harness found one real defect before release, quadratic time in the Python call-signal pass (16,384 nested calls took about 94 s), fixed in `c27e7e9` with regression tests. Deep-nesting tests, byte, node and fact budgets with gap tests (`crates/prisk-core/src/assess/tests.rs:382,635,800`, `crates/prisk-git/tests/acquire.rs:259`); `clippy` denies `unwrap`, `expect`, `panic`, indexing outside tests. Method and limits: `docs/architecture/fuzzing.md` | No long run (hours) and no scheduled job exist, and no corpus persists between runs. The memory bound is checked only by libFuzzer's resident-memory limit, not by an assertion in the smoke test. Time is not bounded: parsing is bounded by bytes and nodes, so a slow input would show as a test that does not finish. Malformed Git objects, packfiles and trees are not generated; libgit2 and tree-sitter (C) are reached only through well-formed objects and the entry points. The CLI, text renderer and schema validation are not fuzzed. A clean run is evidence about the inputs tried, not a safety claim. **Second hosted phase:** a sixth target, `gitobjects`, generates malformed Git objects, trees, commits, loose-object replacements and corrupted packfiles through `prisk_git::acquire` (`crates/prisk-git/tests/malformed/mod.rs`, replayed on every `cargo test`: 10 pass, 1 ignored). A scheduled and dispatchable `fuzz-extended` workflow runs all six targets with a persistent corpus; its first runs were red, for the reasons under "Defects, second phase", and a 30 s per target run on head `52ee642f` is green (run 49510263610: `source` 106,376, `manifest` 312,228, `pairing` 145,165, `paths` 375,681, `assess` 32,575, `gitobjects` 5,862 executions). Still missing for the criterion as written: a run of hours (none has been scheduled yet, the schedule fires only from the default branch), the CLI and renderer are not fuzzed, and `gitobjects` runs with leak detection off (a libgit2 error-path leak, below). The status stays **Not met as written** |
| A6 | Interface: outputs validate against the schema; exit codes as documented | **Met with documented limitations** | `crates/prisk-cli/tests/functional.rs:33` validates fixture and golden outputs against `schema/prisk-facts-1.schema.json`; exit codes 0 to 5 each tested (`cli.rs:13-18`); compat baselines intact; `scripts/check-compat.sh` passes | "100 % of outputs on the corpus": the 120-changeset corpus and the 112 trial outputs were not individually schema-validated in this pass (no JSON Schema validator in the local Python environment) |
| A7 | p95 at most 2 s and RSS at most 512 MiB on 500 files, 20k lines, reference runner | **Met with documented limitations** | Hosted ubuntu-24.04 runner (the CI `check` job, run 49329396370): 500 files, 20,000 lines, 20 runs: p95 1.293 s (max 2.0), peak RSS 338.6 MiB (max 512); an earlier hosted run measured p95 1.120 s; local macOS arm64 0.710 s and 338.0 MiB; external trial medians 34 and 50 ms per commit | The only reference runner defined is the CI runner, so this is that measurement, but p95 sits at 65 % of the budget and varied by 15 % between two hosted runs; macOS and Windows were not benchmarked. Hosted runners are shared, so a slow neighbour could fail the gate without a regression |
| A8 | Action cold start under 15 s, attestation and checksum verified, tampered artifact refused | **Met with documented limitations** (cold start and refusal paths, simulated download and attestation); **Not verified** (live attestation, real release download) | `.github/workflows/action-validate.yml` (run 49329396375, `permissions: {}`, job `contents: read`, no credential): on all five platforms the real composite action (`action.yml`, `scripts/action/install.sh`) installed a real packaged archive with a stubbed `gh`: the passing case succeeded; an archive changed after its checksums were made was refused; a refused attestation was refused; a nonexistent release (real `gh`) was refused. Step wall clock: linux-x86_64 166 ms, linux-arm64 238 ms, macos-arm64 330 ms, macos-x86_64 971 ms, windows-x86_64 1,970 ms (install 88 to 1,530 ms, assessment 22 to 310 ms). `scripts/tests/test-action.sh` 45 checks | The 15 s budget is met by a wide margin for everything except network time: a real release download and a real `gh attestation verify` lookup were not exercised and not measured. There is no release or attestation to verify yet, so the attestation identity (signer workflow, source ref, hosted-runner denial) has only been checked against a stub. This phase found a real Windows defect: `sha256sum` escapes a leading backslash into the digest when given a Windows path, so the checksum comparison failed on windows-x86_64 (fixed in `c4a4214` with a regression test; Linux and macOS never showed it). **Second hosted phase:** `release-rehearsal` (run 49510263588, head `52ee642f`; first green on 49507889297) makes a real attestation and verifies it with the real `gh attestation verify`, and shows the real installer refusing the rehearsal artifacts for the right reason (signer is not `release.yml`); see `docs/release/rehearsal.md`. This is real evidence for the verification and refusal logic with a real Sigstore bundle; it is not evidence that `release.yml` signs from a tag. Status for the live path stays **Not verified** |
| A9 | Supply chain: SHA-pinned actions, `cargo deny` clean, tag ruleset, provenance | **Met with documented limitations** (pins, deny, workflow permissions); **Not verified** (ruleset, provenance) | Pins match upstream tags (table above) and every pinned action resolved on GitHub; `cargo deny` clean in the CI `check` job; PR workflows hold `contents: read` only (`action-validate.yml` top-level `permissions: {}`), no publishing job or secret is reachable from `pull_request`; `check-no-network-features.sh`; `check-workflows.sh` passes; `libgit2-sys 0.18.8+1.9.7` pinned in `Cargo.lock`. The fuzz crate is built by CI now (`fuzz` job) but is a separate workspace outside `cargo deny --all-features check` | The tag ruleset and the protected `release` environment do not exist (a GitHub setting, not changed here); attestation generation and verification never ran (`release.yml` was not triggered). `fuzz/Cargo.lock` is not covered by the dependency gate. **Second hosted phase:** provenance is partly verified: a real `actions/attest` attestation was created and verified on a hosted runner, with a wrong ref, wrong signing workflow, wrong commit and wrong repository each refused and a regenerated-checksum tamper refused on provenance (`release-rehearsal`, run 49507889297 and again 49510263588). The tag ruleset and the `release` environment are still not created: `docs/release/repository-settings.md` lists the exact settings and a read-only command for each, and records the observed state (no rulesets, `main` unprotected, default workflow token permission `write`, private vulnerability reporting disabled, immutable releases off, secret scanning off). Status: **Met with documented limitations** for pins, deny and workflow permissions; provenance **partly verified**; ruleset **Not verified** (does not exist) |
| A10 | Engineering standards: coverage above 85 % plus ratchet, tests, Conventional Commits, SemVer check, docs gate | **Met with documented limitations** | Coverage 96.28 % (2796/2904) with the gate passing in the hosted `check` job; all gates (fmt, clippy, deny, docs, compat, commit messages, shell and workflow lints, `scripts/tests/*`) passed in run 49329396370 after the PR title and two Windows fixes; `scripts/check-commits.sh` over all commits on the branch; `scripts/tests/*` and `lints.sh` show gates failing on deliberate violations | The ratchet floor `coverage-floor.txt` stays at 85.00 by decision, so it does not protect the gain over 85 %. The compat gate compares against the last `v*` tag and none exists, so only the draft-baseline checks ran. TDD evidence is the commit history, read by the author |
| A11 | External trial on at least two public repositories | **Met with documented limitations** | `docs/research/study-003-external-trial.md`, `study/external-trial/results.json`: flask and zod, 112 changesets, 0 failures, all deterministic, repos unmodified; re-run on the final build with the same result; findings drove role rules 4 and the limitations page | Run by the agent, not by a maintainer. Two repositories, two languages. Found a real gap: 22 of 50 recent TypeScript commits hit a `parse_error` from the grammar |

Count: Met, independently verified 1 (A1, on hosted runners); met with documented limitations 8 (A2, A3, A4, A6, A7, A8, A10,
A11) and A9 in part; Not met as written 1 (A5, partly met); Not verified: live attestation and the real release download (part
of A8), the tag ruleset and provenance (part of A9). The human spot-check (A4), a human second opinion on model-adjudicated audits,
and any release evidence are still absent. No threshold was lowered or redefined. Compared with the earlier report: A1 moved
from not verified to met, A7 and A10 gained hosted evidence, A8 moved from not verified to met with limitations for the paths that
need no release, and A5 gained a green CI smoke job. After the second hosted phase: A5 gained malformed-Git-object fuzzing and an extended workflow (still not met as written), A8 and A9 gained a real attestation and its refusals, and A4 is unchanged (human spot-check not done).

## GitHub validation (this phase)

Pull request: head `7ce6b1784a2ccdb712ae863f7032735bc2129432cee13fad4419b1cc0878f82f`; `ci` run 49329396370 and
`action-validate` run 49329396375, both green.

| Job | Result | Duration |
|---|---|---|
| check (`mise run check`, ubuntu-24.04) | pass | 6 min 18 s |
| tests and determinism, linux-x86_64 | pass | 2 min 18 s |
| tests and determinism, linux-arm64 | pass | 3 min 44 s |
| tests and determinism, macos-arm64 | pass | 3 min 32 s |
| tests and determinism, macos-x86_64 (`macos-15-intel`) | pass | 14 min 37 s (queue and build) |
| tests and determinism, windows-x86_64 | pass | 4 min 30 s |
| byte-identical output across platforms | pass, "5 outputs are byte-identical" | 13 s |
| fuzz smoke (5 targets, bounded) | pass | 4 min 04 s |
| Action, each of the five platforms | pass | 1 min 09 s to 3 min 19 s |

Problems the hosted runs found, none visible locally, all fixed on the branch with a regression test where one is possible:

1. The pull-request title was capitalised and failed the Conventional Commits check (title edited).
2. Windows: a test fixture built hostile configuration paths with backslashes and libgit2 rejected them (`63b14d4`).
3. Windows: the Action's checksum comparison failed because `sha256sum` escapes a backslash into the digest field when given a
   Windows path (`c4a4214`, regression test in `scripts/tests/test-action.sh`, shown failing before the fix). This was a real
   defect in the Action on Windows.
4. Windows: `scripts/determinism-corpus.py` printed a check mark under cp1252 and exited 1 after the corpus had passed
   (`cab367d`, regression test in `scripts/tests/test-determinism-corpus.sh`, shown failing before the fix).

Evidence kinds. Real hosted-runner evidence: tests, coverage, determinism comparison, performance, the fuzz smoke, and the
Action's own scripts, binary and checksum check. Simulated: `gh release download` (a local directory) and
`gh attestation verify` (a stub that approves or refuses). Not exercised: any real release, signed attestation, tag ruleset,
protected environment, or the release and documentation workflows.

## Second hosted phase (2026-12-15)

Heads: `d7a654c3` (first run of the new workflows), `5157c55f`, `52ee642f` (remote ids, SHA-256 mirror of the local commits).

| Workflow | Run | Result |
|---|---|---|
| `ci` | 49510263652 on `52ee642f` | success: 5 platforms byte-identical, coverage 2805/2904 = 96.59 %, p95 1.081 s, peak RSS 338.5 MiB |
| `action-validate` | 49510263823 | success on five platforms |
| `release-rehearsal` | 49347066213 on `d7a654c3` | failed on windows only (below); 49507889297 on `5157c55f` and 49510263588 on `52ee642f` success |
| `fuzz-extended` | 49347066178 on `d7a654c3` | failed in `gitobjects` (below); 49507889503 on `5157c55f` failed again; 49510263610 on `52ee642f` success |

Each rehearsal run left a permanent public attestation naming the rehearsal workflow, a pull-request ref and the commit (three
runs so far). Nothing was published, tagged or deployed; no repository setting, ruleset, environment, Issue or Milestone was changed.

### Defects, second phase

9. **Rehearsal smoke on Windows used `unzip`**, which the Git Bash on `windows-2025` does not have (exit 127 after provenance had
   verified). Fixed in `14e9a18`: extract with PowerShell when `unzip` is absent, as `scripts/action/install.sh` already did.
10. **A leak in the fuzz harness's own helper**: `git2::PackBuilder::write` in git2 0.21.0 never frees a callback box, so every
    `CorruptPack` run leaked 16 bytes. LeakSanitizer found it on the first hosted run (input `[4, 0, 0]`); macOS cannot detect
    leaks, so it never showed locally. Reproduced in a Linux container with the pinned nightly, fixed in the harness
    (`43cdf5f`: build the pack in memory and index it with `git2::Indexer`). Not a product defect.
11. **A leak in libgit2 1.9.7 itself**: `paint_down_to_common` (`libgit2/src/libgit2/merge.c`) returns `-1` on several error paths
    after `git_pqueue_init` without freeing the queue, so a failed `git_merge_base` leaks 64 bytes. Reached from
    `prisk_git::acquire` on a repository whose history cannot be parsed. Bounded, one process, no wrong or clean result. Not
    reported upstream (maintainer action). Handling: the extended `gitobjects` run disables leak detection (`-detect_leaks=0` and
    `ASAN_OPTIONS=detect_leaks=0`; the first alone failed the second hosted run at process exit), the other five targets keep it,
    and `docs/architecture/fuzzing.md` explains why a narrower suppression was not used. AddressSanitizer memory errors, crashes and
    timeouts still fail the run.

### What a green fuzz run does and does not say

`fuzz-extended` on a pull request runs 30 s per target. The six targets reached 5,862 to 375,681 executions with no crash, no
timeout and no memory-limit hit. That is bounded, not a long campaign.

### Dependency pairing: recall is limited, stated explicitly

The pairing rework (manifest rules 4) raised precision on 27 labelled cases from 11/16 to 11/11 and left recall at 11/16, about
69 %, on that small set. All 86 firings the rework dropped were checked against the lockfile and none was a true positive, but this
is evidence about firings, not about what the detector misses. Recall of the whole product on real histories is **not measured**.
A reader must not treat "precision 22/24" or "11/11" as "the detector finds the dependency changes".

## Defects and contradictions found in this phase (first phase)

Resolved in this phase (and the Windows defects listed under GitHub validation):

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
6. **`dependency_removed` on a move between sections and on a copied manifest** (resolved): fixed in `66d5bc9` (manifest rules 4)
   with regression tests in `crates/prisk-core/src/detect/manifest/tests.rs` and `crates/prisk-core/src/assess/tests.rs`. The
   audit sample was not drawn again after the fix.

Open:

7. **A name or function that moves between files** is reported as removed in one and added in the other (6 ambiguous items in the
   uniform sample). Documented, not changed.
8. `study/v1-pilot/role_audit.py classify` had a flaky temporary-directory cleanup error on macOS in an earlier run; it did not
   occur in this phase. Not fixed.

## Remaining security concerns

- **Memory-unsafe C on hostile input.** libgit2 and the tree-sitter parsers run on attacker-controlled objects and source. Rust
  `unsafe` is forbidden in the workspace, but that does not cover these. Mitigations: no network transport (gate), no filters,
  hooks or `git` process, byte, node and fact budgets, a kill switch. Mitigated by the bounded smoke tests and the fuzz targets (A5), including malformed Git objects and packfiles (`gitobjects`); not covered: long fuzz runs and leak detection inside libgit2 (disabled for `gitobjects`, see defect 11). libgit2 1.9.7 also hangs on a truncated loose object (libgit2/libgit2#7342, fixed only in 2.0.0-rc.1); the harness avoids it and an ignored test documents it.
- **Grammar staleness.** `tree-sitter-typescript` 0.23.2 cannot parse variance modifiers; the result is a loud gap, not a silent
  one (invariant 3 holds), but TypeScript coverage is lower than the pack name suggests.
- **Action trust.** The Action verifies the release it installs, but an input can point it at another repository; what that means
  for trust is an open question in ADR 0008.
- **Release pipeline partly tested.** A rehearsal exercises build, packaging, a real attestation and consumer-side verification and
  refusal. The identity of `release.yml` from a tag, the protected `release` environment and the tag ruleset are designed and
  linted, not exercised. A mistake there is a supply-chain defect that no local check can show.
- **Evidence is model-judged.** Both audits and the role holdout used blind model adjudicators; a shared blind spot between model
  and detector author would not appear. Audits sample firings, so they cannot show missed facts: the narrower rules of this phase
  raised precision with an unmeasured effect on recall.
- **Fuzz crate outside the dependency gate.** `fuzz/` is a separate workspace with its own lockfile; `cargo deny` runs on the main
  workspace only. CI builds it (the `fuzz` job and `fuzz-extended`). It ships no code to users.

## Operational risks

- Hosted CI has run once per platform on one head, not repeatedly. Runner images (`macos-15-intel` took 14 min 37 s with queueing)
  and tool pins may drift; the p95 budget (A7) is used to 65 %.
- Platform behaviour was observed only on hosted runners; the two Windows-specific defects found suggest more may exist in paths
  not covered by the test suite (CRLF checkouts, long paths and non-ASCII paths on Windows were not varied).
- `action-selftest.yml` needs a published release, but `release.yml` only creates a draft: a human must publish before the
  self-test can run, and a flawed release then exists publicly. Consider a pre-release for the first run.
- Release-please opens the release PR only; nothing creates the tag, so tagging is a manual step that the tag ruleset must permit.
- `release-rehearsal` is path-filtered on `pull_request`, but GitHub evaluates a pull request's paths against the whole diff against
  the base, so while this branch touches those files the rehearsal (and its permanent public attestation) runs on every push. Before
  merge, decide whether to make it `workflow_dispatch` only.
- `version.txt` is `0.0.0` while `release-as` forces `1.0.0`; the first release PR is the first place that mismatch is exercised.

## Unresolved decisions (for the maintainer; none changes a threshold)

- Accept, amend or reject ADR 0009 (acceptance checklist in `planning/adr-review-packet.md`; not accepted by the agent) as revised (decisions 7 to 9): in particular that detector corrections are PATCH releases,
  fact ids are not a cross-version key, and a version-free `key` field is deferred. All ADRs remain `proposed`.
- Whether to raise `coverage-floor.txt` from 85.00 so the ratchet protects the measured 96.28 %. The maintainer decided to keep 85 for v1.0.0.
- Whether a multi-hour coverage-guided run is required for 1.0. The scheduled workflow and the malformed-Git-object generator
  exist now; the schedule fires only from the default branch, so no long run has happened. Without one A5 stays not met as written.
- How to treat libgit2 1.9.7: the truncated-loose-object hang (#7342) and the `paint_down_to_common` error-path leak. Options
  already listed in `docs/architecture/fuzzing.md`: accept and document, a wall-clock watchdog, or adopt a libgit2 release with
  the fix. Reporting the leak upstream is also a maintainer action.
- Whether the human spot-check of the role audit is performed before 1.0 (A4).
- The Action input that can point at another repository (ADR 0008 open question).
- The repository settings in `docs/release/repository-settings.md`: main ruleset, `v*` tag ruleset, `release` and `docs-production`
  environments, default workflow token permission `read`, private vulnerability reporting (the security policy links to it and it is
  disabled), immutable releases. Nothing was changed.

## Exact release steps (not authorised)

Steps 1 to 4 of the earlier plan are done: the branch is pushed, the pull request is open and hosted CI is green. What remains
needs the owner's authorisation, because each step writes to GitHub.

1. Review ADR 0009 and the other proposed ADRs; record the decisions.
2. Optionally label the 60-row human spot-check, score it, and update study 002 and the A4 status.
3. Configure the repository as `docs/release/repository-settings.md` says: tag ruleset for `v*`, the protected `release`
   environment with a required reviewer, branch protection on `main`, default token permission `read`, private vulnerability
   reporting. Confirm each with the read-only command beside it.
4. After approval, merge. Dispatch `release-please` on `main`; review the release pull request (changelog, `1.0.0`, `Cargo.lock`
   versions); merge it.
5. Create the annotated tag `v1.0.0` on the merge commit (manual).
6. Dispatch `release` from the tag with `publish` false first; read the verify, attest and verify-attestation jobs. Repeat with
   `publish` true, approve the `release` environment; this creates a draft.
7. Inspect the draft assets, checksums and attestation with `scripts/verify-release.sh`; publish the draft.
8. Dispatch `action-selftest` with `1.0.0`; record the real cold start per platform for A8. Run `scripts/tests/live-attestation.sh`.
9. Deploy the documentation only after that, through the docs workflow.

## Stop point

GitHub validation is complete for everything that can run without a release. `feat/v1` is pushed and pull request #1 is open;
nothing is merged, tagged, published or deployed, and no repository setting, ruleset, environment, Issue or Milestone was changed.
The release steps above need approval.
