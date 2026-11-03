# Releasing

This page records how PRisk is versioned, built and distributed, and what
must be true before a release is cut.

## Two versioned contracts

PRisk publishes two things that consumers depend on, and they move
independently.

| Contract | Versioning |
| --- | --- |
| The tool — CLI, library, Action | Semantic Versioning, the crate version |
| The assessment snapshot schema | Its own semantic version, carried inside every snapshot |

Separating them matters because the useful output of PRisk is a portable
JSON snapshot. A consumer parsing snapshots should pin against the schema,
not against the tool, and should not have to re-read release notes for a tool
version bump that did not touch the contract.

For the schema specifically:

- **Major** — a field is removed or renamed, a type changes, or the meaning
  of an existing field changes. Adding a new assessment dimension is major,
  because consumers that average or aggregate would silently misread it.
- **Minor** — a field is added, or a new optional value appears in an open
  enumeration.
- **Patch** — documentation and clarification only, with no change to what a
  correct consumer reads.

While PRisk is at `0.x`, both contracts may break between minor versions.
That ends at `1.0`, not before.

## Supported targets

Binaries are built for:

| Target | Runner |
| --- | --- |
| `x86_64-unknown-linux-gnu` | `ubuntu-latest` |
| `aarch64-apple-darwin` | `macos-latest` |
| `x86_64-apple-darwin` | `macos-latest` |
| `x86_64-pc-windows-msvc` | `windows-latest` |

**Deferred: `linux-musl` and `aarch64-unknown-linux-gnu`.** Both the Git
backend and the Tree-sitter grammars compile C, so these need a cross
toolchain in CI rather than a bare `rustup target add`. This is a direct
consequence of the backend choices and is the main cost of them.

Building from source needs a C toolchain and zlib for the same reason.

## Minimum supported Rust version

The MSRV is the pinned toolchain in `rust-toolchain.toml`, currently
**1.94.0**, declared as `rust-version` in the workspace manifest.

Raising it is a minor version bump while at `0.x`, and is done deliberately —
alongside a changelog entry, never as an incidental consequence of a
dependency update.

## Distribution

- **crates.io** — both `prisk-engine` and `prisk` are published. `cargo
  install prisk` is a supported installation route.
- **GitHub Releases** — archives per supported target, each with a SHA-256
  checksum file.

Publication order is `prisk-engine` first: `prisk` depends on it, and
crates.io rejects a package whose dependency version is not yet in the index.

This has a consequence worth knowing before the first release: `cargo package
-p prisk` fails with "no matching package named `prisk-engine` found" until
`prisk-engine` has actually been published. That is expected, not a
misconfiguration — the dependency carries both a path and a version, and only
the path resolves locally. The CLI crate cannot be fully dry-run ahead of the
engine's first publication.

Artefacts currently carry checksums but **not** build provenance attestation.
Attestation requires a third-party action pinned to a verified commit SHA,
and is tracked as a TODO in the release workflow to be closed before the
first stable release.

## Definition of done for a release

A release is not ready until all of these hold. The release workflow enforces
the first three mechanically and refuses to build otherwise.

1. The tag matches the workspace version.
2. `CHANGELOG.md` has a section for the version being released.
3. The documentation site builds with `--strict`.
4. Documentation reflects the release — new or changed behaviour is
   documented, not deferred. **A release with undocumented user-visible
   change is not done.**
5. CI is green on the commit being tagged, including `cargo-deny`.
6. The assessment snapshot schema version is correct for the changes made,
   and any schema change is recorded under its own changelog heading.
7. Any new dependency has been through the licence and advisory policy in
   `deny.toml`.

## Cutting a release

On each push to `main`, Release Please examines Conventional Commits and opens
or updates a release pull request. `fix` produces a patch release, `feat` a
minor release, and `BREAKING CHANGE` or `!` a major release. Review its
generated changelog and the curated Unreleased section before merging:
remove duplicate notes and ensure every user-visible change is represented.
The assessment snapshot schema is still versioned manually and independently.

Release Please uses a single root `simple` release because the root
`Cargo.toml` is a virtual workspace, not a package manifest. Its `version.txt`
tracks the tool version, and `release-please-config.json` updates the shared
workspace version, the `prisk-engine` dependency and both local crates in
`Cargo.lock`. Tags are `vX.Y.Z`, with no package-name prefix. The manifest
starts at `0.0.0` and the bootstrap commit limits
the first proposal to changes made after release automation was introduced.

Only `CARGO_REGISTRY_TOKEN` is needed as a secret for crates.io. The built-in
`GITHUB_TOKEN` creates release PRs, drafts and tags. GitHub does not start
workflows from resources created with this token, so Release Please explicitly
dispatches CI and docs checks for its PR and the publishing workflow for its
draft. Repository settings must allow GitHub Actions to create pull requests;
branch protection must allow the release PR to merge after the dispatched
checks pass.

Merging a release PR creates a **draft** GitHub release and a `vX.Y.Z` tag.
The publishing workflow waits for CI on the *exact* tagged main commit and
checks versions, changelog and docs. It then builds and uploads checksummed
binaries, publishes `prisk-engine` followed by `prisk`, and finally makes the
release visible. If CI fails or times out, the release remains a draft.

The release workflow still supports manually triggered **dry runs** without
publishing. Do not manually push release tags during normal operation.

To rehearse without publishing, run the workflow manually: it builds and
packages every target and skips every publish step.
