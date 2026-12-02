# Configuration

PRisk has one file-based policy today: `.prisk-policy.json` on an authenticated
protected base branch. It marks paths that deserve additional review. A file
in the pull request under assessment cannot override that policy.

```json
{"critical_paths": ["src/auth/", "*.proto", "db/schema.sql"]}
```

The supported patterns are exact paths, directory prefixes ending in `/`, or
extensions beginning with `*.`. They are not general globs. The policy accepts
up to 128 patterns. See the [snapshot reference](../reference/assessment-snapshot.md#critical-paths-and-offline-history)
for the details and the [manual](https://wearelunatic.com/prisk) for usage.

## When the policy is trusted

An arbitrary local branch name does not prove branch protection. The offline
CLI therefore records a policy coverage gap and does not apply the file by
default. Pass both `--github-repo` and `--github-base-branch` if you want the
CLI to check the branch's protection and exact commit through GitHub. The
Action can make the same check using the pull request's base repository and
the calling workflow's read-only token. If verification fails, the policy
remains unapplied and the gap stays visible.

You can supply path-classification overrides through the engine API, but the
CLI does not currently read a general configuration file. Candidate-branch
content is data, never a way to disable checks or change resource limits.
See [limits and trust](../security/limits.md#protected-policy-and-external-reports)
for the difference between protected policy and untrusted input.

## Fingerprint and bounds

Snapshots include a fingerprint of classification overrides and the effective
trusted base policy. Compare snapshots only when their fingerprint, tool
version, and analyzer versions agree. A policy that cannot be authenticated
does not enter the fingerprint.

Content and external report inputs have explicit size and structure bounds;
breaches produce gaps. Some broader time and memory limits remain
[proposals](../security/limits.md#enforced-and-proposed-bounds) and are not yet
enforced. Do not mistake a proposed limit for protection the current binary
provides.
