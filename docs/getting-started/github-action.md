# GitHub Action

The Action runs a verified prebuilt `prisk` binary on a pull request and prints
the facts in the job log and the step summary. It adds no analysis of its own,
never builds from source, needs no write permission and says so prominently
when the analysis was incomplete.

!!! note "Release status"
    The Action installs a published release. PRisk 1.0.0 has not been
    published, so the Action cannot be used yet. The scripts are tested locally
    against a model of attestation verification and against real, attested
    releases of another project; the first run against a published release of
    this repository has not happened.

## Use it

```yaml
name: prisk
on: pull_request

permissions:
  contents: read

jobs:
  facts:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@<full commit SHA> # v7
        with:
          fetch-depth: 0
          persist-credentials: false
      - uses: LunaticConglomerateLLC/prisk@<full commit SHA> # v1.0.0
```

Pin the Action by full commit SHA, as for any third-party Action. Use the
`pull_request` event. Do not use `pull_request_target` with this Action: it
would assess untrusted code with a privileged token.

`fetch-depth: 0` is required. On a shallow checkout the merge base may be
missing, and the step summary says so.

## Inputs

| Input | Default | Meaning |
|---|---|---|
| `base`, `head` | the pull request or merge group commits | Range to assess. Required on other events. |
| `version` | the version of the Action's own checkout | Release to install. |
| `repository` | the repository the Action came from | Where releases and attestations are published. |
| `path` | `.` | The checkout to assess. |
| `fail-on-gaps` | `false` | Fail the step when analysis was incomplete. |
| `json-path` | none | Also write the canonical JSON document here. |
| `max-summary-lines` | `400` | Limit on output lines in the step summary. |
| `token` | `github.token` | Used only to download the release and verify its attestation. |

## Outputs

| Output | Meaning |
|---|---|
| `incomplete` | `true` when the analysis was incomplete or failed. |
| `exit-code` | The `prisk` exit code: `0` complete, `5` incomplete, anything else a failure. |
| `files`, `gaps` | Counts from the report. |
| `json-path` | Where the JSON document was written, if requested. |
| `version`, `binary` | What ran. |
| `install-seconds`, `run-seconds` | Whole seconds spent installing and assessing. |

An incomplete analysis is a warning by default, not a failure, because
repositories with languages that have no analyzer pack always have gaps. Set
`fail-on-gaps: true` to make it a failure. A failed run (a bad range, a killed
process) always fails the step.

## What the Action verifies

Before running anything, the install step:

1. downloads the archive for the runner's platform and `SHA256SUMS` from the
   release `v<version>`;
2. verifies the build-provenance attestation of both files with
   `gh attestation verify`, requiring the signing workflow to be the
   repository's `release.yml` running at `refs/tags/v<version>` on a
   GitHub-hosted runner;
3. checks the archive against `SHA256SUMS`;
4. extracts only the `prisk` binary, after checking the archive contains
   nothing unexpected, and checks that it reports the requested version.

Any failure stops the step with no binary left behind. This establishes that
the binary was built by the repository's release workflow from the tagged
source. It does not establish that the source is free of defects.

## Platforms

Prebuilt archives are produced for Linux x86-64 and arm64, macOS arm64 and
x86-64, and Windows x86-64. The Linux binaries are built on Ubuntu 24.04 and
need glibc 2.39 or newer. Runners on older distributions are not supported.
