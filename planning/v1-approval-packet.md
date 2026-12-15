# PRisk v1.0.0: maintainer approval packet

Written 2026-12-15 on `feat/v1` for the maintainer. It asks for decisions and authorises nothing. Nothing described as "proposed"
has been applied: no merge, tag, release, deployment, repository setting, ruleset, environment, secret, GitHub Issue, Milestone or
upstream report exists because of this packet. Direction recorded from the maintainer on 2026-12-15: hardening is complete, no
redesign or feature work before 1.0.0, the watchdog is the mitigation for the libgit2 hang, the libgit2 leak is a bounded upstream
limitation, A5 is revised (not claimed met unchanged), A4 stays incomplete, ADR 0007 stays proposed.

Contents: 1 head and CI, 2 the nine ADRs, 3 revised A5, 4 A4 human review, 5 repository settings, 6 release sequence,
7 release-note limitations, 8 the two libgit2 dispositions, 9 what is not authorised, 10 decisions requested.

## 1. Pull request head and hosted CI

| Item | Value |
|---|---|
| Pull request | #1, `feat/v1` into `main`, open, not draft, mergeable |
| Last code-bearing head checked | `57b9138ad32c6b93d0f901aec040b6631f6173302ea92594345aa98dda08e376` |
| Hosted runs on that head | `ci` 49530876330 (20 checks, all success), `action-validate` 49530876363, `fuzz-extended` 49530876329 |
| Commits after that head | documentation only (this packet, A5 wording, ADR 0007 reconciliation note, libgit2 filing section); no file under `crates/`, `scripts/`, `.github/`, `fuzz/` or `compat/` changed |
| Determinism | five platforms byte-identical on that head (`byte-identical output across platforms` check) |

Because the packet cannot contain the hash of the commit that adds it, compare at approval time:

```sh
gh pr view 1 --json headRefOid,mergeStateStatus,statusCheckRollup \
  --jq '{head: .headRefOid, merge: .mergeStateStatus, checks: [.statusCheckRollup[] | {n: .name, c: .conclusion}]}'
```

The head must equal the one in the agent's hand-off message and every `c` must be `SUCCESS`. The 13 required contexts for the
`main` ruleset (section 5, C) are the names that appear there.

## 2. ADRs 0001 to 0009

All nine are `Status: proposed`; accepting means the maintainer changes the status line. "Final decision" is the decision text as it
stands in `docs/adr/`, in one line; amendments are revision notes already appended (proposed, not accepted) unless marked
**packet**, which means the packet proposes it and it is not yet in the ADR.

| ADR | Final decision | Rationale | Amendment or residual | Recommendation |
|---|---|---|---|---|
| 0001 clean-slate rebuild | Rebuild in place from the facts-with-a-coverage-ledger value proposition; name **PRisk**; distribute through **GitHub Releases only**, nothing under `prisk` on crates.io (2.0.0 to 4.0.0 stay, not yanked); new line starts at 1.0.0; old tags are not rewritten | The v4 line made claims it never validated; a clean history lets every 1.0 claim carry evidence | Revision note: GitHub Issues and Milestones replace the Backlog.md rule (`AGENTS.md` updated in `3d12eb5`). Accepting 0001 accepts that change; no Issues exist yet | Accept |
| 0002 facts, not scores | Output is evidence-linked facts plus a coverage ledger; no composite risk, load tier, merge-readiness or author ranking; ordering **closed for 1.0**, reopens only through a sealed-set study with lower AUC-lift bound at least +0.03 over changed lines | Pilot of 300 PRs: no structural signal separated from changed lines (AUC 0.58 to 0.71 against 0.67) | None | Accept |
| 0003 determinism | Same (base, head, policy, tool, schema) gives identical bytes on Linux, macOS, Windows; canonical JSON, integers and enums only, no timestamps or paths; SHA-256 envelope; limits are work units; concurrency never orders output; cross-OS CI blocks release | Determinism is the product's checkable promise | Revision note: the wall-clock limit is always on (120 s) and ends the process with no result (exit 4). For an input near the limit, whether a document or exit 4 appears can depend on the machine; every document produced is still byte-identical | Accept with the note |
| 0004 trust model | Five invariants: repository content is data; the change is never executed; absence of analysis is never absence of risk; policy from the base only (1.0 reads no configuration file); `unsafe` forbidden, panics are defects. No network code in analysis crates, no `git` subprocess on untrusted repositories | These are the threat model | Revision note: one exception, `prisk facts` starts a copy of its own executable as a watchdog (`crates/prisk-cli/src/supervise.rs`, test `only_the_supervisor_starts_a_process`) | Accept with the note |
| 0005 Rust and git backend | Rust; `git2` with vendored libgit2 1.9.7, no network features; full objects required (blobless clones give an `object_unavailable` gap, never a partial diff); no `git` subprocess | A fixed diff algorithm is needed for determinism | **Packet:** retitle "three product crates plus a test-only fixture crate" (four crates exist: `prisk-core`, `prisk-git`, `prisk-cli`, `prisk-testkit`). Revision notes record the libgit2 hang (watchdog) and leak (bounded upstream limitation). The 1.3 MB figure is a backend build size, not a budget (release binary is 5.65 MB) | Accept with the retitle |
| 0006 analyzer packs | Compiled-in tree-sitter packs; 1.0 ships TypeScript/TSX, JavaScript and Python; other languages are an `unsupported_language` gap; Rust and Go in 1.1; no runtime plugins | Two unrelated grammar families test the abstraction; these cover most agent-authored source | Named limitation: tree-sitter-typescript 0.23.2 rejects variance modifiers, giving a loud `parse_error` gap (22 of 50 commits in one trial). Not a silent failure | Accept, limitation documented |
| 0007 detector validation gate | Tier 1 factual detectors need definition, fixtures, version, oracle where one exists and, before 1.0, a 50-firing audit with at least 48 correct; roles at least 95 % of 300; below threshold means disabled by default. Tier 2 (ranking, utility) is never claimed at 1.0 | v4 shipped metrics without validation | Reconciliation note appended 2026-12-15 (status stays proposed): corrects the stale 15/20 `export_added` note (now 20/20 after `1259e0d`) and lists what is still not shown, see below | **Keep proposed** |
| 0008 interfaces | CLI `prisk facts` and `prisk schema`, canonical JSON `prisk-facts/1`, exit codes 0, 1, 2, 3, 4 (limit elapsed, no output), 5 (gaps with `--fail-on-gaps`); text renderer from JSON only; composite GitHub Action that verifies attestation and checksum and never builds; releases for five targets; MCP is post-1.0 | One contract, verifiable downloads | Revision note: Action accepts no `repository` input (own repository only, `path` inside the workspace); `detectors` command dropped | Accept with the note |
| 0009 compatibility | Three separate things: schema compatibility (SemVer against the frozen schema, CI-checked against the last tag), detector correction (PATCH, recorded in `tool.rules`), fact-ID stability (not guaranteed across versions); public contract is CLI, JSON, Action inputs and outputs, determinism | A rule correction must not look like a breaking change | Residuals: the tag comparison in `scripts/check-compat.sh` and the baseline re-freeze first run once `v1.0.0` exists; fact IDs change whenever a detector version changes | Accept, residuals documented |

### ADR 0007: why it stays proposed, and the two ways out

Evidence on record (`docs/research/study-002-product-audits.md`, sections 2d and 2e): natural-precision audit 50/50 (Wilson 92.9 % to
100 %), six ambiguous items; stratified `execution_surface` 20/20, test weakening 35/35, `export_added` 20/20, dependency pairing
22/24 (23/24 after re-verification, two errors fixed and not re-audited); role holdout 285/300 = 95.0 %, exactly at the threshold
(Wilson 91.9 % to 96.9 %). Not shown: 48/50 for any detector with fewer than 50 firings (20/20 allows about 84 %); four kinds never
fired (`focus_marker_added`, three `install_script_*`) and rest on 38 designed cases; pairing recall 11/16 on author-written cases;
every verdict is a model verdict and no human has labelled anything. No detector is disabled.

- **Option A, amend the gate** (the agent's recommendation, because the maintainer has said no further evidence-gathering before
  1.0.0): 50-firing audit with a Wilson interval for kinds with at least 50 firings in the frame; rarer kinds reported with counts
  and labelled "limited evidence"; "verified" for a detector or for the role figure requires the human spot-check. Then 0007 can be
  accepted, with A4 still incomplete and the release notes saying so.
- **Option B, meet the gate as written:** complete the human spot-check and audit 50 firings per rare kind from a larger sample.
  This is more work than the direction allows before 1.0.0.

## 3. Revised A5

Original wording (`planning/product-definition.md`, section 10): "Robustness: fuzz, decompression-bomb and deep-nesting corpus
never panic or exceed the memory bound and each yields a gap or exit code per contract." **Not met as written and not claimed to be.**
A fuzzer cannot establish "never".

Revised wording (full text in `docs/architecture/fuzzing.md`, "Revised A5 criterion"):

> A5. Untrusted input cannot crash, hang or exhaust the tool silently, and every known residual is documented. (a) A bounded
> deterministic robustness workload, including malformed Git objects, resource bombs and deep nesting, passes on every pull request,
> and every input that ever exposed a defect is replayed as a regression fixture. (b) A bounded fuzz smoke of the five source,
> manifest, pairing, paths and assess targets passes on every pull request under explicit resource limits. (c) All six maintained
> targets (those five plus `gitobjects`) were run in an extended campaign under explicit resource limits before release with no
> crash, timeout, out-of-memory or sanitizer finding, and a scheduled campaign with a persistent corpus is configured. (d) A
> wall-clock limit enforced by a supervising process ends a stuck analysis with no output and a distinct exit status that no consumer
> can read as a result. (e) Every known defect in a dependency that this layer reaches is documented with its effect and its
> disposition. **Not claimed:** that no input exists that crashes, hangs or exhausts the tool; that the scheduled campaign has run;
> that libgit2 internals are leak-checked under `gitobjects`.

| Clause | Evidence | Status |
|---|---|---|
| (a) | `crates/prisk-testkit/tests/robustness.rs` (seeds, 250 mutations each, 28 bombs, every one-byte input); `crates/prisk-git/tests/malformed/mod.rs` (10 pass, 1 ignored); regression fixture `crates/prisk-testkit/regressions/source/python-16384-nested-calls` (quadratic Python call-signal pass, fixed in `c27e7e9`); green in `ci` on five platforms | Met |
| (b) | `fuzz smoke (5 targets, bounded)` in `.github/workflows/ci.yml`: 20 s per target, 64 KiB input, 2 GiB RSS, 10 s per input; green on `57b9138` | Met |
| (c) | One extended campaign, 2026-12-15, Linux arm64 container, 600 s per target from seeds: `source` 1,492,506, `manifest` 6,651,770, `pairing` 6,375,851, `paths` 5,240,304, `assess` 852,926, `gitobjects` 284,970 executions (20,898,327 in all), all exit 0, no artifact, highest sampled RSS 999 MiB; `.github/workflows/fuzz-extended.yml` weekly schedule with persistent corpus | Met for the campaign; the schedule has not run (it fires only from the default branch) |
| (d) | `crates/prisk-cli/src/supervise.rs`; `crates/prisk-cli/tests/watchdog.rs` `a_truncated_loose_object_ends_in_exit_four_with_no_output` green on five platforms; `scripts/action/run.sh:61-65` | Met, see section 8 |
| (e) | `docs/architecture/upstream/libgit2-merge-base-leak.md`; hang in `docs/architecture/fuzzing.md` ("A hang in the pinned libgit2") | Met |

Residuals kept in the text: one regression fixture, for the `source` target only; one platform for the extended campaign; leak
detection off for `gitobjects`; the CLI, text renderer and schema validation are not fuzzed; a clean run is evidence about the inputs
tried. The acceptance report (`planning/v1-acceptance-report.md`) now reads: original A5 wording not met; revised wording met with
documented limitations, pending your approval of the wording.

## 4. A4: blind human review

A4 stays **Incomplete**. The role figure (285 of 300, 95.0 %, Wilson 91.9 % to 96.9 %) must keep the words "model-adjudicated"
wherever it appears until the steps below are finished. No model may stand in for the human.

**The sheet.** `study/v1-pilot/a4-package/role_audit_human_sheet.csv`: 60 rows (20 % of 300) plus a header; columns `id, repo, pr,
path, pull_request_files_url, role, confidence, note`; `role`, `confidence` and `note` empty. It contains no tool or model label.
SHA-256 `d748f48af634794549fd154bdd5a836fef490184956ad106678de69e38f04d49` (`study/v1-pilot/a4-package/SHA256SUMS`, checked
today with `shasum -a 256 -c`). An identical copy is `study/v1-pilot/data/role_audit_human_sheet.csv`, which the scorer reads.

**Instructions for the labeller** (the package `README.md` is what you send; it is self-contained):

1. Send only the folder `study/v1-pilot/a4-package/` (README, sheet, checksum). Do not send the study, the audits or the tool output.
2. The labeller fills `role` on every row with one of `vendored, generated, lockfile, ci, test, manifest, docs, binary, code, data,
   other`, optionally `confidence` (`high`, `medium`, `low`) and a short `note`; they must not run PRisk or an AI system.
3. They return the file as `role_audit_human_labels.csv` with the same header, rows and order. A second independent labeller
   is welcome; the two must not discuss rows until both finish.

**Instructions for you after the file comes back** (full runbook: `study/v1-pilot/HUMAN_SPOTCHECK.md`):

1. Save it as `study/v1-pilot/data/role_audit_human_labels.csv` (and the second as another file).
2. `cd study/v1-pilot && python3 human_spotcheck.py score --labeller "<name>"` (add `--second <file> --second-labeller "<name>"`). It
   verifies the other columns against `SHA256SUMS`, writes `data/role_audit_human_results.json` and
   `data/role_audit_human_disagreements.csv`, and changes no label. The scorer has 19 passing tests
   (`python3 -m unittest test_human_spotcheck`).
3. Humans resolve human-against-human disagreements; you record `tool wrong`, `label disputed` or `table unclear` for each
   human-against-PRisk disagreement; the human label is never overwritten.
4. Add the section to `docs/research/study-002-product-audits.md` (names, number of `low` rows, three agreement figures with
   intervals, kappa for two labellers, every disagreement with resolution, and whether the human figure confirms or contradicts the
   model's). A4 is complete only after this step. If no review happens before release, the release notes say A4 is incomplete.

Cost to you: about 60 files, a few minutes each at most. It is optional for tagging 1.0.0; it is required for the word "verified".

## 5. Repository settings: current and proposed

Read on 2026-12-15 with read-only `gh api` calls against the repository (organisation-owned, public, default branch `main`).
Exact `gh api` commands, each with a read-only verification beside it, are in `docs/release/repository-settings.md`, section
"Exact changes (proposed, not applied)", parts A to F. None has been run.

| Setting | Current | Proposed | Part |
|---|---|---|---|
| Default workflow token permission | `write` | `read` | A |
| Workflows may approve pull requests | `true` | `false` (turn on for the release-please step only) | A |
| Allowed actions | `all` | `selected`: GitHub-owned, plus `jdx/mise-action@*`; verified creators off | A |
| Require actions pinned by full SHA | `false` | `true` | A |
| Fork pull request approval | first-time contributors | all external contributors | A |
| Private vulnerability reporting | disabled | enabled | B |
| Secret scanning | disabled | enabled | B |
| Push protection | disabled | enabled | B |
| Dependabot alerts (vulnerability alerts) | disabled | enabled | B |
| Dependabot security updates | disabled | enabled | B |
| Rulesets | none | `main`: no deletion, no force push, linear history, pull request required (0 approvals, stale review dismissal, thread resolution, rebase only), 13 required status checks (strict), no bypass; created in evaluate mode, activated after PR #1 merges | C |
| Branch protection on `main` | none | none (the ruleset replaces it) | C |
| Tag rulesets | none | `release-tags-immutable` (`refs/tags/v*`: no update, deletion or force push, no bypass) and `release-tags-create` (creation only, bypass for user 1659414) | D |
| Immutable releases | disabled | enabled (irreversible per published release) | D |
| Environment `release` | none | wait 5 minutes, reviewer user 1659414, `prevent_self_review` false, deployment tag policy `v*.*.*`, no secrets | E |
| Environment `docs-production` | none | same protection, plus secrets `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` set with `gh secret set --env` | F |
| Merge methods | merge, squash, rebase all allowed | rebase only (inside the `main` ruleset) | C |
| Delete branch on merge | false | unchanged unless you choose otherwise | none |
| Pages, tags, releases | none, none, none | unchanged | none |

Points that need your eye, none of which the agent chose silently:

- Setting `can_approve_pull_request_reviews` to `false` stops release-please from opening its pull request, so the sequence
  (section 6, step 9) turns it on for that one step. `selected` actions replaces the whole list; it is not a merge.
- `release-tags-create` bypass for your user is the narrow form. The fallback if the bypass actor is refused is the
  repository-admin role, which is wider; report it, do not accept it silently.
- Immutable releases and Sigstore attestations are permanent once used; the rehearsal workflow is therefore not on the path.
- The `main` ruleset should not be active before PR #1 merges: its required check names and strict-up-to-date rule are meant for
  later pull requests, so it is created in evaluate mode first and switched to active at step 4.

## 6. v1.0.0 release sequence

Column "State" says what each step changes. **GH** writes repository or organisation state on GitHub; **PUB** publishes artifacts or
content others can fetch; **PERM** cannot be undone or leaves a permanent public record; **local** changes nothing on GitHub.
Each needs your authorisation; none has been taken.

| # | Step | State | Notes |
|---|---|---|---|
| 0 | Review this packet; accept or amend ADRs 0001 to 0006, 0008, 0009; choose A or B for 0007; approve A5 wording | local (edits to `docs/adr/` status lines) | Committing the accepted statuses is a docs commit on `feat/v1`; CI reruns |
| 1 | Optional: A4 human review (section 4) | local | Not required to tag; required for "verified" |
| 2 | Create the Milestones and Issues from `planning/github/` | **GH** | Only if ADR 0001's revision is accepted; drafts are unpublished |
| 3 | Settings A to F, in the settings page order, each confirmed with its read-only command | **GH** (E and F also store secrets) | C starts in evaluate mode; D is **PERM** in effect for later releases |
| 4 | Merge PR #1 by rebase | **GH** | Rebase creates new commits on `main` (new hashes); linear history. Then switch ruleset C to active | 
| 5 | Dispatch `release-please` on `main` with workflow-approval turned on for this step; turn it off again; close and reopen the release PR so `ci` runs; review changelog, `1.0.0`, `Cargo.lock` versions; merge it | **GH** | Creates a branch and a pull request, then a merge commit on `main` |
| 6 | Create the annotated tag `v1.0.0` on the merge commit as the tag-create bypass actor | **GH**, **PUB** (tag), **PERM** under the immutable-tag ruleset | The first moment the tag comparison in `scripts/check-compat.sh` can run |
| 7 | Dispatch `release` from the tag with `publish` false; read the verify, build, attest and verify-attestation jobs | **GH** (workflow run; writes a public Sigstore attestation), **PERM** (attestation cannot be deleted) | Dry: creates no release. First real run of `release.yml`'s tag identity |
| 8 | Dispatch `release` again with `publish` true and approve the `release` environment | **GH**, **PUB** (creates a **draft** release with assets) | A draft is not public |
| 9 | Run `scripts/verify-release.sh` on the draft; then publish the release | **PUB**, **PERM** (immutable release) | The first public availability of binaries |
| 10 | Dispatch `action-selftest` with `1.0.0`; run `scripts/tests/live-attestation.sh`; record the cold start per platform for A8 | **GH** (workflow run), local | Evidence only |
| 11 | Dispatch `docs` from `v1.0.0` with `deploy` true | **PUB** (Cloudflare Workers site) | Refuses any other ref |
| 12 | Optional: file the libgit2 report (section 8) | public post on another project's tracker | Independent of the release |

`release-rehearsal` is not on this path: every dispatch leaves a permanent public attestation naming the workflow and commit.

## 7. Limitations for the release notes

From `docs/product/limitations.md` and the evidence above. Each is already documented; the release notes should repeat them briefly.

1. Languages: TypeScript/TSX, JavaScript and Python only; other source is a coverage gap `unsupported_language`. Known TypeScript
   grammar gap: variance modifiers give a `parse_error` gap.
2. Facts are syntactic, not semantic; roles are heuristic and directory names influence them; counts are not intent. Definitions
   are top-level only; the export surface is not resolved.
3. Complete objects are required: blobless (promisor) clones give an `object_unavailable` gap, never a partial result.
4. Fixed resource limits (bytes, nodes, facts); a breach is a coverage gap. Manifest and lockfile governance is partial.
5. The wall-clock limit (default 120 s, `--kill-after-ms`) ends the run with **exit status 4, no output and no coverage gap**. It
   is not a result. Callers other than the GitHub Action must check the exit status; an input near the limit may succeed on one
   machine and hit the limit on another. Every document that is produced is byte-identical.
6. libgit2 1.9.7 (vendored) can spin forever on some malformed loose objects (mitigated by the limit above) and leaks one 64-byte
   allocation on a read error in its merge-base search (bounded; report prepared, not yet filed).
7. Validation: all audits are model-adjudicated; the human spot-check of file roles (A4) has not been done; rare detectors rest on
   20-firing audits or designed cases and some kinds never fired in the sample (ADR 0007 is proposed).
8. A5 is met only against its revised wording: one regression fixture, one platform for the extended campaign, leak detection off
   for the malformed-object target, the CLI, renderer and schema validation not fuzzed, the scheduled campaign not yet run.
9. No judgement is made: no score, no merge-readiness claim, no review text, no author ranking, no AI-authorship guess.
10. Not verified before release: the live attestation and real release download (A8), the tag ruleset and provenance from a tag
    (A9); they are verified in steps 6 to 10 and the results recorded afterwards.
11. Fact IDs are not stable across versions of a detector (ADR 0009).

## 8. The two libgit2 dispositions

**Hang (the watchdog is the 1.0.0 mitigation).** The condition you set: timeouts fail closed and cannot be mistaken for success.
Evidence that they do, from the code on the head in section 1:

- `crates/prisk-cli/src/supervise.rs`: the parent spawns a copy of itself and, at the deadline, kills it and exits with status 4
  and an empty standard output; a spawn or observation error exits 1; a child without an exit status exits 1. The parent never calls
  libgit2.
- `docs/reference/cli.md`: status 4 means the limit elapsed, no output, not a coverage gap.
- `scripts/action/run.sh:61-65`: only 0 (`complete`) and 5 (`incomplete`) are results; any other status, including 4, sets
  `status=error`, `incomplete=true`, writes "Analysis FAILED (exit N). No result should be read from this run." and exits 1.
- Test `a_truncated_loose_object_ends_in_exit_four_with_no_output` (five platforms).
- Residual, stated in the release notes: a script that ignores the exit status of the raw CLI sees empty output, not a clean
  document; an empty document is not valid `prisk-facts/1`.

**Leak (a bounded upstream limitation).** One 64-byte allocation per process, only when `git_merge_base` hits a read error; one
`prisk facts` run is one analysis process, stops at the first acquisition error, so the loss is at most 64 bytes once and the
process then exits. The prepared report is `docs/architecture/upstream/libgit2-merge-base-leak.md` (title, body, reproducer, ASAN
result on 1.9.7 and `main`, suggested fix); a search of libgit2 on 2026-12-15 found no existing report. It now carries a "Filing"
section with the exact commands. **Not filed.** Filing is a public post and needs your go-ahead.

## 9. Not authorised

Merge or rebase of PR #1; any tag; any release, draft release, attestation, deployment or workflow dispatch; any repository,
organisation, ruleset, environment or secret change; GitHub Issues or Milestones; the upstream libgit2 issue; accepting an ADR
(changing a `Status:` line); the A4 review. The agent will stop after this packet.

## 10. Decisions requested

1. ADRs 0001 to 0006, 0008, 0009: accept as listed (including the 0005 retitle, which the agent will apply on your word).
2. ADR 0007: option A (amend the gate) or B; it stays proposed until you choose.
3. The revised A5 wording in section 3.
4. Whether to do the A4 human review before or after tagging, and who labels.
5. Authorisation of release steps 2 to 12, individually or as a block; in particular step 3 parts C and D (the rulesets) and the
   fallback if the narrow bypass actor is refused.
6. Whether to file the libgit2 report (step 12).
