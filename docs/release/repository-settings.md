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

Two rulesets, because one ruleset cannot both forbid creation and let the
maintainer create the tag (a creation rule with an empty bypass list blocks
everyone, including the person releasing):

| Ruleset | Rules | Bypass | Observed |
|---|---|---|---|
| `release-tags-immutable` | restrict updates, restrict deletions, block force pushes | empty | no ruleset |
| `release-tags-create` | restrict creations | the maintainer account only, mode `always` | no ruleset; any writer can create a tag |

A `v*` tag, once created, then never moves and cannot be deleted by anyone. If a
tag is created by mistake before publication, recovery means disabling
`release-tags-immutable` for the time it takes, and recording that in the
release record; that is deliberate friction.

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
for id in $(gh api repos/$R/rulesets --jq '.[]|select(.target=="tag")|.id'); do
  gh api repos/$R/rulesets/$id --jq '{name, enforcement, include:.conditions.ref_name.include, rules:[.rules[].type], bypass:.bypass_actors}'
done
# expect: two rulesets, both active, both ["refs/tags/v*"]: update, deletion, non_fast_forward (bypass []) and creation (bypass: the maintainer only)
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
| Allow GitHub Actions to create and approve pull requests | **off**. One switch covers `GITHUB_TOKEN` creating and approving pull requests; release-please uses a narrower token instead (see part A) | on |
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

## Exact changes (proposed, not applied)

Everything below changes the repository's settings. **None of it has been run.**
It was written against the GitHub REST API description (`api.github.com.json`
from `github/rest-api-description`, read 2026-12-15) and every field name was
checked in it; the read-only verification commands above confirm the result. The
required status check names are the ones that appeared on the pull-request head
`2f1b0ee`. Run the commands in this order, as the maintainer, with `gh` logged in
with administration rights.

```sh
R=LunaticConglomerateLLC/prisk
ME=1659414   # numeric id of the maintainer account: gh api users/LunaticMuch --jq .id
```

### A. Default `GITHUB_TOKEN` permissions and Actions policy

Observed now: default `write`, workflows may approve pull requests, SHA pinning
not required, all actions allowed, fork approval for first-time contributors only.

```sh
gh api -X PUT repos/$R/actions/permissions/workflow \
  -f default_workflow_permissions=read -F can_approve_pull_request_reviews=false
gh api -X PUT repos/$R/actions/permissions \
  -F enabled=true -f allowed_actions=selected -F sha_pinning_required=true
gh api -X PUT repos/$R/actions/permissions/selected-actions \
  -F github_owned_allowed=true -F verified_allowed=false \
  -f 'patterns_allowed[]=jdx/mise-action@*'
gh api -X PUT repos/$R/actions/permissions/fork-pr-contributor-approval \
  -f approval_policy=all_external_contributors
```

Consequences to know before applying:

- `can_approve_pull_request_reviews=false` also stops a `GITHUB_TOKEN`-based `release-please` from *opening* its pull request: GitHub
  documents the "create and approve" setting as one switch for `GITHUB_TOKEN`, with no separate creation permission. Job-level
  `contents: write` and `pull-requests: write` are necessary and sufficient only while the switch is on. Do not toggle the switch
  for a release step. Give release-please a token that is limited to this repository and to Contents and Pull requests write
  instead: a GitHub App installation token (`actions/create-github-app-token`) for steady state, or a one-off fine-grained personal
  access token with a short expiry run from the maintainer's machine for 1.0.0. A pull request authored by such a token also
  triggers `ci`, which a `GITHUB_TOKEN` one does not. The comparison and exact commands are in `planning/v1-approval-packet.md`,
  section 5 ("release-please permission").
- Every workflow already declares `permissions: {}` and per-job grants, so the
  read default changes no current job. It protects the next workflow added.
- Third-party actions in use today: `jdx/mise-action`, plus the GitHub-owned
  `actions/*` (`checkout`, `attest`, `upload-artifact`, `download-artifact`).
  Re-check `grep -rhn "uses:" .github` before applying; an action missing from the
  allow list fails the workflow at start.
- `selected-actions` is a replace, not a merge.

### B. Private vulnerability reporting, secret scanning, dependency alerts

```sh
gh api -X PUT repos/$R/private-vulnerability-reporting
gh api -X PATCH repos/$R -F 'security_and_analysis[secret_scanning][status]=enabled' \
  -F 'security_and_analysis[secret_scanning_push_protection][status]=enabled'
gh api -X PUT repos/$R/vulnerability-alerts
gh api -X PUT repos/$R/automated-security-fixes
```

Verify with the commands in item 6. Until the first line has run, `SECURITY.md`
points reporters at a form that does not exist; this is the one setting that
should not wait for the release.

### C. Branch protection for `main` (ruleset, first in `evaluate` mode)

One maintainer cannot approve their own pull request, so the proposal requires
the pull request, the checks and linear history, with **zero** required approvals
while the maintainer is alone. Raise `required_approving_review_count` to 1 when
a second reviewer exists. Nobody is on the bypass list.

```sh
gh api -X POST repos/$R/rulesets --input - <<'JSON'
{
  "name": "main",
  "target": "branch",
  "enforcement": "evaluate",
  "bypass_actors": [],
  "conditions": { "ref_name": { "include": ["~DEFAULT_BRANCH"], "exclude": [] } },
  "rules": [
    { "type": "deletion" },
    { "type": "non_fast_forward" },
    { "type": "required_linear_history" },
    { "type": "pull_request", "parameters": {
        "required_approving_review_count": 0,
        "dismiss_stale_reviews_on_push": true,
        "require_code_owner_review": false,
        "require_last_push_approval": false,
        "required_review_thread_resolution": true,
        "allowed_merge_methods": ["rebase"] } },
    { "type": "required_status_checks", "parameters": {
        "strict_required_status_checks_policy": true,
        "required_status_checks": [
          { "context": "check (mise run check)" },
          { "context": "tests and determinism (linux-x86_64)" },
          { "context": "tests and determinism (linux-arm64)" },
          { "context": "tests and determinism (macos-arm64)" },
          { "context": "tests and determinism (macos-x86_64)" },
          { "context": "tests and determinism (windows-x86_64)" },
          { "context": "byte-identical output across platforms" },
          { "context": "fuzz smoke (5 targets, bounded)" },
          { "context": "action on linux-x86_64" },
          { "context": "action on linux-arm64" },
          { "context": "action on macos-arm64" },
          { "context": "action on macos-x86_64" },
          { "context": "action on windows-x86_64" }
        ] } }
  ]
}
JSON
```

After a test pull request behaves as expected, switch it on:
`gh api -X PUT repos/$R/rulesets/<id> -f enforcement=active` (use `--input` with
the full body if the API insists on it). Do not apply this before pull request #1
has been merged or the merge itself will be blocked by the rule; the order in the
release sequence matters.

Merge-method note: `allowed_merge_methods: ["rebase"]` is the checklist's
assumption (every commit is already checked by CI). The repository-level switches
in Settings, General, Pull Requests are the second place to turn merge commits and
squash off; the ruleset restricts them for this branch already.

### D. Tag ruleset

```sh
gh api -X POST repos/$R/rulesets --input - <<'JSON'
{
  "name": "release-tags-immutable",
  "target": "tag",
  "enforcement": "active",
  "bypass_actors": [],
  "conditions": { "ref_name": { "include": ["refs/tags/v*"], "exclude": [] } },
  "rules": [
    { "type": "update", "parameters": { "update_allows_fetch_and_merge": false } },
    { "type": "deletion" },
    { "type": "non_fast_forward" }
  ]
}
JSON
gh api -X POST repos/$R/rulesets --input - <<JSON
{
  "name": "release-tags-create",
  "target": "tag",
  "enforcement": "active",
  "bypass_actors": [ { "actor_id": $ME, "actor_type": "User", "bypass_mode": "always" } ],
  "conditions": { "ref_name": { "include": ["refs/tags/v*"], "exclude": [] } },
  "rules": [ { "type": "creation" } ]
}
JSON
gh api -X PUT repos/$R/immutable-releases
```

The second body is not quoted so that `$ME` expands; the first is. If the API
rejects a `User` bypass actor on a repository owned by an organisation, the
alternative is the `RepositoryRole` actor `5` (admin), which is wider (every
administrator can create tags) and should be reported to the maintainer instead
of being chosen silently. Immutable releases cannot be undone for a release once
published.

### E. `release` environment

Only the `draft GitHub release (needs approval)` job uses it. With one
maintainer, self-review must stay allowed or no release can ever be approved.

```sh
gh api -X PUT repos/$R/environments/release --input - <<JSON
{
  "wait_timer": 5,
  "prevent_self_review": false,
  "reviewers": [ { "type": "User", "id": $ME } ],
  "deployment_branch_policy": { "protected_branches": false, "custom_branch_policies": true }
}
JSON
gh api -X POST repos/$R/environments/release/deployment-branch-policies \
  -f name='v*.*.*' -f type=tag
```

No secrets are added to this environment. `GITHUB_TOKEN` is all that the job needs.

### F. `docs-production` environment and documentation deployment

```sh
gh api -X PUT repos/$R/environments/docs-production --input - <<JSON
{
  "wait_timer": 5,
  "prevent_self_review": false,
  "reviewers": [ { "type": "User", "id": $ME } ],
  "deployment_branch_policy": { "protected_branches": false, "custom_branch_policies": true }
}
JSON
gh api -X POST repos/$R/environments/docs-production/deployment-branch-policies \
  -f name='v*.*.*' -f type=tag
# the maintainer pastes the Cloudflare values into these two prompts; nothing is echoed or stored in a file
gh secret set CLOUDFLARE_API_TOKEN     --env docs-production --repo $R
gh secret set CLOUDFLARE_ACCOUNT_ID    --env docs-production --repo $R
```

`docs.yml` refuses to run unless it was dispatched from the tag itself, and only
its `Deploy` job names the environment, so the two secrets are reachable from that
one step on a tag that passed the tag ruleset. Pull-request workflows cannot see
them: environment secrets are released only to jobs that name the environment, and
the environment accepts only `v*.*.*` tags. The Cloudflare token itself (scope,
expiry) is created in Cloudflare and is not covered by this file.

### Verify, then keep the output

Run every verification command above after the change and again immediately
before dispatching the release. A setting that was changed back or relaxed in
between leaves no commit.
