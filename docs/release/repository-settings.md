# Repository settings checklist

This is the list of GitHub settings that the release process depends on and
that no file in the repository can enforce. **Nothing here has been changed.**
Every item is for the maintainer to apply, and each has a read-only command to
confirm it afterwards. The "Observed" column is the state read through the API
on 2026-12-14 for `LunaticConglomerateLLC/prisk`; it is evidence of what was
true then, not a claim about now.

Replace `R` once: `R=LunaticConglomerateLLC/prisk`. All commands are `GET`
requests and change nothing. Reading some of them needs repository admin rights.

## Why these settings matter

The workflows are written so that publishing and deploying need a protected
environment, and so that provenance names `refs/tags/<tag>` as its source (see
[security](../architecture/security.md)). Those properties hold only if three
things are true outside the repository: nobody can move or create a `v*` tag
without review, the `release` and `docs-production` environments really require
approval and are reachable only from release tags, and the default branch cannot
be changed without review. Without them a valid attestation proves where a
binary was built, not that the source was reviewed.

## 1. Default branch (`main`)

Use a **repository ruleset** (Settings, Rules, Rulesets) rather than classic
branch protection: it can be exported, has no bypass by default and also
covers tags.

| Setting | Value | Observed |
|---|---|---|
| Target | default branch | no ruleset exists; branch not protected |
| Restrict deletions | on | off |
| Block force pushes | on | off |
| Require a pull request | on, 1 approving review, dismiss stale approvals on push, require approval of the most recent reviewable push | off |
| Require review from Code Owners | on, once a `CODEOWNERS` file exists (item 6) | no `CODEOWNERS` |
| Require conversation resolution | on | off |
| Require status checks | strict (branch up to date), the checks below | none |
| Require linear history | on, together with the merge-method decision below | merge commits, squash and rebase all allowed |
| Bypass list | empty | n/a |

Required status checks, by the job names that appear on a run:

- from `ci`: `check (mise run check)`, `tests and determinism (linux-x86_64)`,
  `tests and determinism (linux-arm64)`, `tests and determinism (macos-arm64)`,
  `tests and determinism (macos-x86_64)`, `tests and determinism (windows-x86_64)`,
  `byte-identical output across platforms`, `fuzz smoke (5 targets, bounded)`;
- from `action-validate`: the five `action on <platform>` jobs.

Not required, on purpose: `release-rehearsal` and `fuzz-extended`. They run only
when their files change, and a required check that does not run blocks the merge
(see "Pitfalls").

**Merge method.** Release Please derives the version and the changelog from
Conventional Commits on the default branch, and the repository's commit rule
applies to every commit of a pull request. Decide one: *squash only* (the pull
request title becomes the commit and must be a Conventional Commit, and a title
check is then needed) or *rebase or merge commits* (every commit is checked by
CI as it is today). The checklist assumes **rebase merge only**, because the
existing check already covers every commit; turn the other two methods off in
Settings, General, Pull Requests.

**Single maintainer.** The repository has one administrator
(`LunaticMuch`). A required approving review then cannot be given by the author.
Options: add a second reviewer with write access (preferred), or accept that an
administrator merges with the review requirement not met by anyone else and keep
the other rules. Do not add the administrator to the bypass list to get around
this; it removes the protection from exactly the account the rule is for.

Verify:

```sh
gh api repos/$R/rulesets --jq '.[]|[.id,.name,.target,.enforcement]|@tsv'
gh api repos/$R/rules/branches/main --jq '.[].type'
# expect: deletion, non_fast_forward, pull_request, required_status_checks, required_linear_history
```

## 2. Release tags (`v*`)

A second ruleset targeting **tags** matching `v*`.

| Setting | Value | Observed |
|---|---|---|
| Restrict creations | on; only the maintainer role may create `v*` tags | no ruleset; any writer can create a tag |
| Restrict updates | on (a tag, once created, never moves) | off |
| Restrict deletions | on | off |
| Block force pushes | on | off |
| Bypass list | empty | n/a |

The release workflow refuses to run from anything but the tag, and checks that
the tag still points at the verified commit before building. These rules make
that check unnecessary to rely on, rather than replacing it.

Also turn on **immutable releases** (Settings, General, Releases) before the
first release. It is available on this repository and currently off
(`enabled: false`). It makes a published release's assets and tag permanent, so
a release cannot be altered after consumers verified it. Decision for the
maintainer: it cannot be undone for a release once published, which is the point.

Verify:

```sh
id="$(gh api repos/$R/rulesets --jq '.[]|select(.target=="tag")|.id')"
gh api repos/$R/rulesets/$id --jq '{enforcement, include:.conditions.ref_name.include, rules:[.rules[].type], bypass:.bypass_actors}'
# expect: active; ["refs/tags/v*"]; creation, update, deletion, non_fast_forward; bypass []
gh api repos/$R/immutable-releases
# expect: {"enabled":true,...}
```

## 3. The `release` environment

Created under Settings, Environments. It does not exist yet.

| Setting | Value |
|---|---|
| Required reviewers | the maintainer (and a second person if there is one) |
| Prevent self-review | on if there are two reviewers; **off** if the maintainer is the only reviewer, because on would make the release impossible |
| Deployment branches and tags | selected: tag pattern `v*.*.*` only; no branch |
| Environment secrets | none. The release needs only `GITHUB_TOKEN`; adding a secret here would be a mistake |
| Wait timer | optional; a short one (a few minutes) gives time to cancel |

The only job bound to this environment is `draft GitHub release (needs
approval)` in `release.yml`. It has `contents: write` and nothing else.

Verify:

```sh
gh api repos/$R/environments/release --jq '{reviewers:[.protection_rules[]|select(.type=="required_reviewer")|.reviewers[].reviewer.login], policy:.deployment_branch_policy}'
gh api repos/$R/environments/release/deployment-branch-policies --jq '.branch_policies[]|[.name,.type]|@tsv'
# expect: reviewer present; custom policy; v*.*.* of type tag
```

## 4. The `docs-production` environment and documentation deployment

| Setting | Value |
|---|---|
| Required reviewers | as for `release` |
| Deployment branches and tags | selected: `v*.*.*` tags only |
| Environment secrets | `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`, here and **nowhere else** (not repository secrets, not organisation secrets). Observed: no repository secrets exist, which is correct |
| Cloudflare API token | one token for this purpose only, scoped to the single account, with the minimum for deploying the `prisk-docs` Worker (Workers Scripts: Edit) and its route on the `wearelunatic.com` zone; no other permission, no wildcard zone access; an expiry date; stored only in the environment |

`docs.yml` builds with `contents: read`, uploads the site as an artifact and
deploys in a separate job bound to the environment. The Cloudflare credentials
appear only in the single `Deploy` step; the install step has none and the job
restores no cache. GitHub Pages is not used (`pages` returns not found); leave it
off so that there is one place the site can be published from.

Verify:

```sh
gh api repos/$R/environments/docs-production --jq '{reviewers:[.protection_rules[]|select(.type=="required_reviewer")|.reviewers[].reviewer.login], policy:.deployment_branch_policy}'
gh api repos/$R/environments/docs-production/secrets --jq '.secrets[].name'
# expect: CLOUDFLARE_ACCOUNT_ID and CLOUDFLARE_API_TOKEN
gh api repos/$R/actions/secrets --jq '.total_count'
# expect: 0
```

The Cloudflare token's scope is checked in Cloudflare, not through GitHub.

## 5. Actions permissions

| Setting | Value | Observed |
|---|---|---|
| Workflow permissions, default | **read** repository contents | **write** |
| Allow GitHub Actions to create and approve pull requests | on only while the `release-please` workflow is used, and then only because a reviewer outside Actions must still approve (item 1) | on |
| Require actions to be pinned to a full-length commit SHA | on. Every `uses:` in the repository is pinned and `scripts/check-workflows.sh` fails otherwise | off |
| Allowed actions | selected: GitHub-owned, plus the exact third-party actions used (`jdx/mise-action`, and none other) | all allowed |
| Fork pull request workflows | require approval for all outside contributors | first-time contributors only |
| Artifact and log retention | default is acceptable; the rehearsal sets seven days on its own artifacts | n/a |

Every workflow starts with `permissions: {}` and grants per job, so the default
`write` does not widen any current job. It is still the wrong default for a
repository that will accept contributions: the next workflow someone adds
inherits it.

Verify:

```sh
gh api repos/$R/actions/permissions/workflow
# expect: {"default_workflow_permissions":"read", ...}
gh api repos/$R/actions/permissions
# expect: "sha_pinning_required": true
gh api repos/$R/actions/permissions/fork-pr-contributor-approval
```

## 6. Review ownership and reporting

| Item | Value | Observed |
|---|---|---|
| `.github/CODEOWNERS` | owner for `/.github/`, `/scripts/`, `/compat/`, `/schema/`, `/docs/adr/`, `/action.yml`, `release-please-config.json`, `wrangler.jsonc`, `tools/` | file absent; **not created** (a repository change for the maintainer to approve) |
| Private vulnerability reporting | **enable** (Settings, Advisories) | **disabled** |
| Secret scanning and push protection | enable | disabled |
| Dependabot security updates | enable | disabled |
| Two-factor authentication for the organisation | require | not required |

`SECURITY.md` tells reporters to use the private advisory form. While private
vulnerability reporting is off, that form is unavailable and the document's own
fallback applies (open an issue, which is public). This is a release blocker for
the security policy as written, and it is a one-click fix.

Verify:

```sh
gh api repos/$R/private-vulnerability-reporting          # expect {"enabled":true}
gh api repos/$R --jq '.security_and_analysis'            # expect enabled for secret scanning and push protection
gh api orgs/LunaticConglomerateLLC --jq .two_factor_requirement_enabled
```

## Pitfalls

- A required status check that is skipped by a path filter blocks the merge. The
  checks listed above run on every pull request; `release-rehearsal` (manual
  only) and `fuzz-extended` (path-filtered) do not and must not be required.
- A new workflow file does not appear in the list of workflows, and a
  `workflow_dispatch` on it is refused, until it exists on the default branch or a
  triggered run registers it. Dispatching the rehearsal from a branch therefore
  needs the workflow on the default branch first; the first dispatch happens after
  the merge, from a reviewed branch, and is part of the release sequence.
- A ruleset in *evaluate* mode reports but does not block. Use *active*.
- Changing a setting is not a repository change and leaves no commit. Record
  who changed what and when in the release issue, and run the verification
  commands again before the release, not only after the change.

## Order

1. Enable private vulnerability reporting, secret scanning and push protection.
2. Set the Actions defaults (item 5).
3. Create the `main` ruleset in *evaluate* mode, check it against a test pull
   request, then make it *active* (item 1).
4. Create the tag ruleset (item 2) and enable immutable releases.
5. Create both environments with their restrictions, then add the secrets to
   `docs-production` (items 3 and 4).
6. Add `CODEOWNERS` in a reviewed pull request, then turn on code-owner review.
7. Run every verification command and keep the output with the release record.
