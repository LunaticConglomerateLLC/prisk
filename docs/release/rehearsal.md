# Release rehearsal

A rehearsal is a run of the release chain that cannot publish. It exists so that
the parts of the supply-chain story that **can** be tested before the first
release are tested, and the parts that cannot are named, not implied.

The workflow is `.github/workflows/release-rehearsal.yml`. It runs on
`workflow_dispatch` only, never automatically: it holds `id-token: write` and
`attestations: write`, and a workflow that pull-request code can trigger would let
anyone who can open a pull request obtain a signature in the repository's name
(`scripts/check-workflows.sh` fails any workflow that runs on `pull_request` and
holds a write permission, an environment or a secret). It has
no `contents: write`, no publish job, no environment and no secret, creates no
tag, no release and no draft release, and its artifacts expire after seven days.

!!! warning "A rehearsal leaves a permanent record"
    The repository is public, so each attestation is written to the public
    Sigstore transparency log and cannot be deleted. It names this workflow, the
    ref and the commit. Run it deliberately, not in a loop.

## What a rehearsal verifies

| Property | How | Result on the last green run |
|---|---|---|
| The five archives build and package from one commit with the release's own commands | `scripts/package-release.py`, `scripts/make-checksums.sh`, `scripts/verify-release.sh` | success on all five targets |
| `SHA256SUMS` lists exactly the archives and each matches | `scripts/verify-release.sh` | success |
| A **real** build-provenance attestation can be created in this repository | `actions/attest`, job `attest build provenance` | success |
| `gh attestation verify` accepts each archive and `SHA256SUMS` against this repository, this signing workflow, this ref, this commit, and denies self-hosted runners | job `verify the attestation as a consumer would…` | six `ok` lines |
| An offline bundle verifies `SHA256SUMS` | same job, `--bundle` | `ok` |
| A **wrong source ref**, a **wrong signing workflow**, a **wrong commit digest** and a **wrong repository** are each refused | same job | four `(refused)` lines |
| A tampered archive whose `SHA256SUMS` was regenerated passes the checksum check and **fails provenance** | same job | `ok`; a checksum alone is shown not to be provenance |
| The archive extracts and runs `assess` on all five target platforms, on native runners | `scripts/rehearsal-smoke.sh`, `scripts/smoke-assess.sh` | success on linux-x86_64 (two images), linux-arm64, macos-arm64, macos-x86_64, windows-x86_64 |
| The real installer, `scripts/action/install.sh`, with its real pins, **refuses** these artifacts because their signer is the rehearsal workflow, not `release.yml` | same smoke step | success on every platform |

Hosted runs (repository `LunaticConglomerateLLC/prisk`, pull request #1):

| Run | Head | Result | Notes |
|---|---|---|---|
| [49347066213](https://github.com/LunaticConglomerateLLC/prisk/actions/runs/49347066213) | `d7a654c3` | failed on `windows-2025` only | every other job passed, including attestation and negative verification; the Windows smoke step had no `unzip` |
| [49507889297](https://github.com/LunaticConglomerateLLC/prisk/actions/runs/49507889297) | `5157c55f` | **success**, every job | the Windows step now extracts with PowerShell when `unzip` is absent, as `scripts/action/install.sh` already did |

The first failure is a rehearsal-script defect, not a product defect, and it is
the kind of thing a rehearsal is for.

## What a rehearsal cannot verify

These need the real release and are **not** shown by any rehearsal run:

- **The signer identity of `release.yml`.** The attestation names
  `release-rehearsal.yml` and a pull-request or branch ref. The installer's
  pins name `release.yml` and `refs/tags/v<version>`, which is why it refuses a
  rehearsal artifact. That the real workflow signs from the real tag has never
  run.
- **That `release.yml` can be dispatched from a tag** and that its `verify` job
  accepts the tag.
- **The `release` environment**: that it exists, requires a reviewer and is
  reachable only from release tags. It does not exist yet (see
  [repository settings](repository-settings.md)).
- **Draft-release creation** with `contents: write`, and the content of the
  draft.
- **The tag ruleset** blocking creation, update and deletion of `v*` tags.
- **The Action against a real release**: a real `gh release download` and a
  real attestation lookup for a published asset, and so the cold-start time of
  the Action including network time.
- **`action-selftest`**, which needs a published release.
- **Immutable releases**, which are a repository setting.

## What the official release must then check

After the first draft exists and before publishing it, in this order:

1. `scripts/verify-release.sh <dir>` on the downloaded assets.
2. `gh attestation verify` for each asset against `release.yml` and
   `refs/tags/v<version>`, with `--deny-self-hosted-runners`.
3. After publishing, the `action-selftest` workflow and
   `scripts/tests/live-attestation.sh`, whose output belongs in the acceptance
   report as the first real evidence for acceptance criteria A8 and A9.

## Running one

```sh
gh workflow run release-rehearsal.yml --ref <branch>   # once the workflow is on the default branch
```

Run it again whenever the release tooling changes; nothing starts it for you.
Read the job named `verify the attestation as a consumer would, and refuse what
must be refused`: each line is `ok` or `FAIL`, and a `FAIL` on a refusal line
means the consumer-side policy would have accepted something it must not.
