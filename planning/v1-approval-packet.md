# PRisk v1.0.0: maintainer approval packet

> **Stage 1 recorded 2026-12-15.** The maintainer authorised stage 1 only. ADRs 0001 to 0009 are accepted (0005 retitled; 0007 with its
> revised v1.0.0 validation contract), the revised A5 baseline is approved, and A4 is deferred and incomplete; the status lines and the
> acceptance records now say so. Sections 2 to 4 and 10 below are the record of what was decided; they are not open questions. Stages
> 2 to 12 remain unauthorised and each needs its own authorisation.

Written 2026-12-15 on `feat/v1` for the maintainer. It asks for decisions and authorises nothing. Nothing described as "proposed"
has been applied: no merge, tag, release, deployment, repository setting, ruleset, environment, secret, GitHub Issue, Milestone or
upstream report exists because of this packet.

Direction recorded from the maintainer on 2026-12-15 (two messages): hardening is complete; no feature or general hardening work
before 1.0.0 unless a material security or correctness defect is found; the watchdog is the mitigation for the libgit2 hang and the
libgit2 leak is a bounded upstream limitation; ADRs 0001 to 0006, 0008 and 0009 are provisionally approved in principle, pending
confirmation of their exact text; the ADR 0005 retitle is acceptable if it describes the repository accurately (it does, section 2);
A5 is approved as the revised v1.0.0 fuzzing baseline with the original unmet requirement preserved; A4 is deferred and independent
human validation is marked incomplete, so the 95 % role figure is never called human-verified; ADR 0007 may carry a revised
validation contract if it claims neither independent human validation nor defect prediction (section 2 has the final wording);
consequential actions are approved in stages, not as one sequence (section 6).

Contents: 1 head and CI, 2 the nine ADRs and the final ADR 0007 wording, 3 revised A5, 4 A4 human review, 5 repository settings
and the release-please permission, 6 release stages, 7 release-note limitations, 8 the two libgit2 dispositions, 9 what is not
authorised, 10 exact maintainer decisions and the first authorisable step.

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

All nine were `Status: proposed` when this packet was written and were accepted in stage 1. Status in the maintainer's direction: 0001 to 0006, 0008, 0009 provisionally approved pending exact text; 0007 see below. "Final decision" is the decision text as it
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
| 0007 detector validation gate | Tier 1 factual detectors need definition, fixtures, version, oracle where one exists and, before 1.0, a 50-firing audit with at least 48 correct; roles at least 95 % of 300; below threshold means disabled by default. Tier 2 (ranking, utility) is never claimed at 1.0 | v4 shipped metrics without validation | Reconciliation note (2026-12-15) corrects the stale 15/20 `export_added` note (now 20/20 after `1259e0d`). **Packet:** a revised v1.0.0 validation contract is written into the ADR as a proposal (final wording below); the original decision text and results are untouched | **Accept the revised contract** (the maintainer's stated condition is met by its wording) |
| 0008 interfaces | CLI `prisk facts` and `prisk schema`, canonical JSON `prisk-facts/1`, exit codes 0, 1, 2, 3, 4 (limit elapsed, no output), 5 (gaps with `--fail-on-gaps`); text renderer from JSON only; composite GitHub Action that verifies attestation and checksum and never builds; releases for five targets; MCP is post-1.0 | One contract, verifiable downloads | Revision note: Action accepts no `repository` input (own repository only, `path` inside the workspace); `detectors` command dropped | Accept with the note |
| 0009 compatibility | Three separate things: schema compatibility (SemVer against the frozen schema, CI-checked against the last tag), detector correction (PATCH, recorded in `tool.rules`), fact-ID stability (not guaranteed across versions); public contract is CLI, JSON, Action inputs and outputs, determinism | A rule correction must not look like a breaking change | Residuals: the tag comparison in `scripts/check-compat.sh` and the baseline re-freeze first run once `v1.0.0` exists; fact IDs change whenever a detector version changes | Accept, residuals documented |

### ADR 0007: final proposed wording

Where it lives: `docs/adr/0007-detector-validation-gate.md`, section "Proposed revised v1.0.0 validation contract". The original
Decision, Alternatives, Consequences, Revision notes and Reconciliation sections are kept as written, so the original thresholds and
results stay on the record. On acceptance the agent changes only the `Status:` line and adds one line to the Decision pointing at the
revised contract; it does not rewrite the original text. Summary of the wording (the ADR is authoritative):

- **Claim.** PRisk is a deterministic change-assessment tool that reports facts about a changeset and the coverage of its own
  analysis. It is not a defect-prediction service. "Validated" means only: the fact matches its written definition on the inspected
  sample, output is deterministic, and what was not analysed is reported as a gap. It never means that a fact predicts a defect, a
  regression, review effort or merge-readiness.
- **Criteria for v1.0.0.** (1) Registration requirements unchanged. (2) The 48-of-50 target is kept for the pooled uniform sample
  (scored 50/50, Wilson 92.9 % to 100 %); every kind is reported with its count and Wilson interval; a kind with fewer than 50 audited
  firings is labelled "limited evidence" and is not claimed to meet 48-of-50; a kind that never fired is labelled "designed cases only".
  (3) Roles are reported as "model-adjudicated agreement 285/300 = 95.0 % (Wilson 91.9 % to 96.9 %)", never as accuracy or verified.
  (4) Every verdict is a model verdict; the human spot-check is deferred; independent human validation is marked incomplete (A4); the
  words "human-verified", "independently verified" and "validated against ground truth" are not used. (5) A detector found below
  threshold on an audited kind is disabled by default in the next release; false-positive patterns found are fixed and recorded.
  (6) Tier 2 unchanged: no predictive, ranking, utility or "riskier" claim at 1.0.
- **Claim vocabulary table** (allowed and not allowed phrases) for the documentation and release notes.
- **Rationale.** 48-of-50 cannot be shown for rare kinds (20/20 allows about 84 %); the original protocol relied on human spot checks
  that the ADR itself rejects as a gate because the owner cannot recruit reviewers; PRisk's claims are definitional so an audit of
  definitional fit against complete diffs is proportionate; no detector is changed or disabled by the revision.
- **Remaining evidence limitations.** Model adjudicators only; two language families and three repositories, recent history, one macOS
  machine; seven kinds in the pooled audit and 20-firing groups for the rest; four kinds never fired (38 designed cases); pairing
  recall 11/16 on 27 scored hand-written cases, not blind, and `Cargo.toml`, `Gemfile`, `go.mod`, `composer.json` not parsed; role
  holdout lower bound 91.9 % under 95 %.
- **If not accepted.** Keep the gate as written and meet it (human spot-check, 50 firings per rare kind from a larger sample); the ADR
  stays proposed meanwhile. The agent does not recommend this before 1.0.0 because the direction rules out further evidence-gathering.

**ADR 0005 retitle** (checked against the repository): the title becomes "Rust implementation, pinned git backend, three product crates
plus a test-only fixture crate". `Cargo.toml` lists four workspace members (`prisk-core`, `prisk-git`, `prisk-cli`, `prisk-testkit`);
`prisk-testkit` is described as "Deterministic fixture repositories for PRisk tests (not production code)" and the ADR's own "Crate
count" revision note already says the same. The current title ("three-crate layout") is therefore the inaccurate one.

## 3. Revised A5

Original wording (`planning/product-definition.md`, section 10): "Robustness: fuzz, decompression-bomb and deep-nesting corpus
never panic or exceed the memory bound and each yields a gap or exit code per contract." **Not met as written and not claimed to be.**
A fuzzer cannot establish "never".

**Maintainer direction (2026-12-15): the revised wording is approved as the v1.0.0 fuzzing baseline, with the original unmet requirement
preserved in the record.** It is recorded as approved in stage 1 (section 6); nothing else changes.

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

A4 stays **Incomplete**. **Maintainer direction (2026-12-15): the human spot-check is deferred; independent human validation is
marked incomplete and the 95 % figure is never called human-verified.** The material below is kept so the review can be done after 1.0.0.

 The role figure (285 of 300, 95.0 %, Wilson 91.9 % to 96.9 %) must keep the words "model-adjudicated"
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
| Workflows may approve pull requests | `true` | `false`, held `false` throughout; release-please uses a narrower token (below) | A |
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

- Setting `can_approve_pull_request_reviews` to `false` stops a `GITHUB_TOKEN`-based release-please from opening its pull request.
  This packet no longer proposes toggling it for a release step; see "release-please permission" below for the narrower
  alternatives. `selected` actions replaces the whole list; it is not a merge.
- `release-tags-create` bypass for your user is the narrow form. The fallback if the bypass actor is refused is the
  repository-admin role, which is wider; report it, do not accept it silently.
- Immutable releases and Sigstore attestations are permanent once used; the rehearsal workflow is therefore not on the path.
- The `main` ruleset should not be active before PR #1 merges: its required check names and strict-up-to-date rule are meant for
  later pull requests, so it is created in evaluate mode first and switched to active at step 4.

### release-please permission: what it needs, verified

Checked 2026-12-15 against GitHub's documentation and the repository's live settings; nothing was changed and the behaviour below was
not exercised, because exercising it would mean changing a setting.

**What the workflow holds today** (`.github/workflows/release-please.yml`): `contents: write` (push the release branch) and
`pull-requests: write` (open or update the release pull request), granted to the job's `GITHUB_TOKEN`, which is passed to
`release-please release-pr --token`. Those two are the only token permissions release-please needs; `issues: write` is not required
(GitHub's label endpoints accept Issues write **or** Pull requests write, and release-please only manages its `autorelease:` labels).

**Creation and approval are one switch for `GITHUB_TOKEN`.** The repository setting "Allow GitHub Actions to create and approve pull
requests" (REST field `can_approve_pull_request_reviews`, `PUT /repos/{owner}/{repo}/actions/permissions/workflow`) is documented
as configuring "whether `GITHUB_TOKEN` can create and approve pull requests". There is no separate creation setting. Job-level
`pull-requests: write` is necessary but not sufficient: with the switch off, a `GITHUB_TOKEN` is refused with "GitHub Actions is not
permitted to create or approve pull requests." Whether an update of an existing pull request is also refused is not documented and
is not claimed. Observed now: the repository and its organisation (`LunaticConglomerateLLC`) both return `default_workflow_permissions
= write` and `can_approve_pull_request_reviews = true`; no organisation override exists.

**The approval half is not wanted here, and is mostly harmless in practice.** The planned `main` ruleset requires 0 approvals, so
nothing is gated on an Actions approval; the reason to keep the switch off is only the general principle that a compromised or
mistaken workflow should not be able to approve pull requests. A pull request opened with `GITHUB_TOKEN` also does not trigger the
`ci` workflow, so the sequence already needed a close-and-reopen to get checks onto the release pull request.

| Mechanism | Repository setting change | New credential | What the token can do | Triggers `ci` on the release PR | Verdict |
|---|---|---|---|---|---|
| 1. GitHub App installation token (`actions/create-github-app-token`, `permission-contents: write`, `permission-pull-requests: write`, `repositories: prisk`) | none; switch stays `false` | App (org-owned, installed on `prisk` only) with its private key and client id as secrets in a new restricted environment | this repository only, those two permissions, expires in about an hour | yes (authored by the App) | **Preferred for steady state.** Costs a new part G and one workflow edit |
| 2. Fine-grained personal access token used one-off from the maintainer's machine | none; switch stays `false` | PAT limited to `prisk`, Contents RW and Pull requests RW, 7-day expiry, not stored in GitHub | the same two permissions, repository only, until it expires or is revoked | yes (authored by the maintainer) | **Recommended for 1.0.0.** No new GitHub state, no workflow edit; the workflow stays for later use |
| 3. Fine-grained PAT stored as a repository secret | none | long-lived secret tied to a person | as above | yes | Not recommended: standing credential, person-bound |
| 4. `gh auth token` from the maintainer's machine | none | none new | the `gh` login's scopes, typically all of `repo` across every repository of the account | yes | Not recommended: far broader than the task |
| 5. Toggle `can_approve_pull_request_reviews` on for one dispatch (the previous plan) | repository-wide, minutes | none | `GITHUB_TOKEN` with the two grants, but any workflow in the repository may approve PRs meanwhile | **no** (close and reopen needed) | Rejected: the widest of the options, and still needs the reopen trick |

Mechanism 2 as exact commands (proposed, not run; run from a clean checkout of `main` after merge, with the token in `GH_TOKEN` only
for the one process, never in shell history, never echoed):

```sh
npm ci --ignore-scripts --no-audit --no-fund --prefix tools/release-please
GH_TOKEN=<fine-grained token> tools/release-please/node_modules/.bin/release-please release-pr \
  --token "$GH_TOKEN" --repo-url LunaticConglomerateLLC/prisk \
  --config-file release-please-config.json --manifest-file .release-please-manifest.json
```

The pinned tool and flags are the ones the workflow uses. Unverified: that the organisation allows fine-grained PATs on its
repositories (an organisation policy; visible in the organisation's settings, not through the repository), and that rebase merging of
the release pull request (the planned only-rebase method) leaves release-please state consistent; the release is tagged by hand
(stage 6), so release-please's own tagging is not relied on.

Mechanism 1 as a proposed workflow diff (not applied; the action must be pinned by a commit SHA that is re-verified when applied;
`actions/create-github-app-token` v3.4.0 resolves to `f418cff399f7aef4c2f0ad47e25ca7a6abbdd6fc` as of 2026-11-18 and lives under the
GitHub-owned `actions/` namespace, so the proposed `github_owned_allowed=true` already permits it):

```yaml
    permissions:
      contents: read # checkout only; the write token comes from the App
    environment: release-please # restricted to main; holds the App secrets
    steps:
      # after the checkout, mise and npm ci steps, before "Release Please":
      - id: app-token
        uses: actions/create-github-app-token@f418cff399f7aef4c2f0ad47e25ca7a6abbdd6fc # v3.4.0
        with:
          client-id: ${{ vars.RELEASE_PLEASE_CLIENT_ID }}
          private-key: ${{ secrets.RELEASE_PLEASE_PRIVATE_KEY }}
          repositories: prisk
          permission-contents: write
          permission-pull-requests: write
      # and in "Release Please": GH_TOKEN: ${{ steps.app-token.outputs.token }}
```

An App with Pull requests write can technically submit reviews, so mechanism 1 does not remove approval ability, only moves it from
"every workflow" to "this one App, whose key is in one restricted environment". The App itself is new GitHub state and needs the
maintainer's separate authorisation (stage 5a below); it is not needed for 1.0.0 under mechanism 2.

## 6. v1.0.0 release stages

The maintainer will approve consequential actions in stages. Each stage below is authorised on its own; the agent performs only that
stage, verifies it with the stated read-only check, reports the evidence and stops. Authorising a stage authorises no later stage.
Column "State": **GH** writes repository or organisation state on GitHub; **PUB** publishes artifacts or content others can fetch;
**PERM** cannot be undone or leaves a permanent public record; **branch** pushes a commit to `feat/v1` only (reversible by revert);
**local** changes nothing on GitHub.

| Stage | Action | State | Needs first | Undo |
|---|---|---|---|---|
| **1** | Record the decisions: accept ADRs 0001 to 0006, 0008, 0009 and 0007 (status lines; 0005 retitle; one pointer line in 0007's Decision), record A5 revised baseline as approved, record A4 as deferred and incomplete, update the acceptance report; one docs commit on `feat/v1`, hosted CI rerun | **branch** | your confirmation of the exact ADR text (section 10) | revert the commit |
| 2 | Create the Milestones and Issues from `planning/github/` | **GH** | stage 1 (ADR 0001's revision) | close or delete the Issues |
| 3A | Settings part A: token default `read`, workflows may not approve PRs, selected actions, SHA pinning required, fork approval | **GH** | none | re-run with the old values (recorded in part A) |
| 3B | Settings part B: private vulnerability reporting, secret scanning, push protection, Dependabot alerts and security updates | **GH** | none | disable each |
| 3C | Settings part C: `main` ruleset in **evaluate** mode, rebase-only merges | **GH** | none; do not activate before stage 4 | delete the ruleset |
| 3D | Settings part D: tag rulesets and immutable releases | **GH**, **PERM** in effect for each later published release | none | rulesets deletable; immutability is not undone for releases already published |
| 3E | Settings part E: `release` environment | **GH** | none | delete the environment |
| 3F | Settings part F: `docs-production` environment and Cloudflare secrets | **GH** | a Cloudflare token with the scope in `docs/release/repository-settings.md` | delete environment and secrets |
| 4 | Merge PR #1 by rebase; then activate ruleset 3C (authorise separately as 4b) | **GH** | stage 1 merged green; 3C created; head and CI re-confirmed (section 1) | none cheap: new commits on `main` |
| 5A | Only if mechanism 1 is chosen: create the GitHub App, install it on `prisk`, create the `release-please` environment with its secrets, apply the workflow diff | **GH** | stage 4 | uninstall the App, delete environment |
| 5B | Run release-please with the chosen mechanism (section 5) on `main`; check that `ci` ran on the release pull request; review changelog, `1.0.0`, `Cargo.lock` versions | **GH** (creates a branch and a pull request) | stage 4 | close the PR, delete the branch |
| 5C | Merge the release pull request by rebase | **GH** | 5B reviewed | none cheap |
| 6 | Create the annotated tag `v1.0.0` on the release commit as the tag-create bypass actor | **GH**, **PUB** (tag), **PERM** under the immutable-tag ruleset | 3D, 5C | none once the ruleset is active |
| 7 | Dispatch `release` from the tag with `publish` false; read the verify, build, attest and verify-attestation jobs | **GH** (workflow run; writes a public Sigstore attestation), **PERM** (attestation cannot be deleted) | 3E, 6 | none (no release is created) |
| 8 | Dispatch `release` with `publish` true and approve the `release` environment | **GH**, **PUB** (creates a **draft** release with assets) | 7 clean | delete the draft |
| 9 | Run `scripts/verify-release.sh` on the draft; then publish the release | **PUB**, **PERM** (immutable release) | 8 | none |
| 10 | Dispatch `action-selftest` with `1.0.0`; run `scripts/tests/live-attestation.sh`; record the cold start per platform for A8 | **GH** (workflow run), local | 9 | none needed (evidence only) |
| 11 | Dispatch `docs` from `v1.0.0` with `deploy` true | **PUB** (Cloudflare Workers site) | 3F, 9 | redeploy |
| 12 | Optional: file the libgit2 report (section 8) | public post on another project's tracker | none | close the issue |
| later | A4 human review (section 4) | local | none | n/a |

Stages 2, 3B, 3F, 10, 11 and 12 are off the critical path of the tag and can be authorised, deferred or skipped independently.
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
7. Validation: all audits are model-adjudicated; independent human validation is incomplete (A4: the human spot-check of file roles
   is deferred), so no figure is called verified; rare detectors rest on 20-firing audits or designed cases and some kinds never fired
   in the sample (ADR 0007's revised contract states this). PRisk is a deterministic change-assessment tool, not a defect-prediction
   service: nothing in the audits shows that a fact predicts a defect.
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

Everything in section 6 until you authorise that stage by name: merge or rebase of PR #1; any tag; any release, draft release,
attestation, deployment or workflow dispatch; any repository, organisation, ruleset, environment, App, token or secret change; GitHub
Issues or Milestones; the upstream libgit2 issue; changing a `Status:` line; applying the ADR 0005 retitle; the A4 review. This
packet, and the documentation commits that carry it on `feat/v1`, are the only changes made so far.

## 10. Exact maintainer decisions, and the first authorisable step

**Decisions (each a one-word answer is enough; the agent picks the recommendation if you say "as recommended").**

| # | Decision | Recommendation |
|---|---|---|
| D1 | Confirm the exact text of ADRs 0001 to 0006, 0008, 0009 as they stand at the head in section 1 (`docs/adr/*.md`), apart from the 0005 retitle in section 2 | Confirm |
| D2 | Accept ADR 0007 with the revised v1.0.0 validation contract (final wording in `docs/adr/0007-detector-validation-gate.md`, summarised in section 2) | Accept |
| D3 | Accept the revised A5 as the v1.0.0 baseline (section 3) | Accept (already your direction) |
| D4 | Record A4 as deferred and incomplete (section 4) | Record (already your direction) |
| D5 | release-please mechanism: 2 (one-off fine-grained token) for 1.0.0, mechanism 1 (App) for later releases, or another from section 5 | 2 now, 1 later if releases continue |
| D6 | Whether the libgit2 report is filed (stage 12) and whether stage 2 (Issues, Milestones) happens before or after the tag | File after the tag; Issues after the tag |

**First independently authorisable step: stage 1, "record the decisions".** It needs D1 to D4 and nothing else.

- *What the agent will do:* set `Status: accepted` (with the date) in `docs/adr/0001` to `0009` (0009 loses "(not accepted: acceptance is
  the maintainer's decision)"), retitle ADR 0005 as in section 2, add one pointer line to ADR 0007's Decision, add an approval record
  (your direction of 2026-12-15, by decision number) to `planning/v1-acceptance-report.md` and `planning/product-definition.md` (A5
  revised baseline approved; A4 deferred, independent human validation incomplete), update the status of this packet, add a
  `CHANGELOG.md` line under `## [Unreleased]` only if a user-visible claim changes (none is expected), and make one Conventional
  Commit, e.g. `docs: record the accepted ADRs and the v1.0.0 validation baseline`.
- *What it will not do:* touch a GitHub setting, merge, tag, run a workflow other than the pull-request checks that a push triggers,
  create Issues or Milestones, or change code.
- *Checks it will run and report:* `mkdocs build --strict`, `scripts/check-docs.sh`, `cargo fmt --all --check`,
  `scripts/check-shell.sh`, the hosted `ci`, `action-validate` and `fuzz-extended` runs on the new head, and the pull request's merge
  state.
- *Authorisation sentence that suffices:* "Stage 1 authorised: D1 confirmed for the text at head `<sha>`, D2 accept, D3 accept, D4 record."
  Anything not named stays unauthorised.

After stage 1 the next stages are yours to name in any order consistent with the "Needs first" column. The agent suggests 3A, 3B, 3C
and 3E next (none is irreversible), then 4.
