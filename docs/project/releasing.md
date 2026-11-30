# Releasing

PRisk has separate versions for the tool and its JSON snapshot. This page
describes the release workflow and the checks to make before publishing.
The [manual](https://wearelunatic.com/prisk) covers how to use a release.

## Versioned contracts

| Contract | Version |
| --- | --- |
| CLI, library, and Action | Shared crate version, following Semantic Versioning. |
| Assessment snapshot | Its own `schema_version` inside every JSON snapshot. |

Consumers of snapshots should check `schema_version`. A new tool release
does not necessarily change the JSON contract. For that contract, removing
or changing the meaning of an existing field requires a major schema
version; adding a field or an open-enum value requires a minor version;
clarifying documentation without changing the contract requires a patch.
The current tool version is recorded in `version.txt`; the snapshot schema is
versioned independently. Read the
[snapshot reference](../reference/assessment-snapshot.md#compatibility)
before comparing output across releases.

## Builds and distribution

The release workflow targets `x86_64-unknown-linux-gnu`,
`aarch64-apple-darwin`, `x86_64-apple-darwin`, and
`x86_64-pc-windows-msvc`. The two deferred targets are `linux-musl` and
`aarch64-unknown-linux-gnu`. Both `git2` and Tree-sitter compile C, so
cross-compiling needs more than `rustup target add`. A source build also
needs a C compiler and zlib.

The minimum supported Rust version is the version pinned in
`rust-toolchain.toml`, currently 1.94.0. Raise it deliberately with a
changelog entry, not incidentally through a dependency update.

Both `prisk-engine` and `prisk` are published on crates.io. The release
workflow can attach archives and SHA-256 checksum files to GitHub Releases.
Check the assets on a particular release rather than assuming every public
release has a binary attached. The workflow does not produce build-provenance
attestations today.

Publish `prisk-engine` first. The CLI has both a local path dependency and
a crates.io version requirement, so crates.io cannot accept `prisk` until
the corresponding engine version appears in its index. If
`cargo package -p prisk` reports that no matching `prisk-engine` package is
available for a new version, wait for the engine package to appear.

## Release checks

Before publishing, confirm all of the following:

1. The tag and workspace version match.
2. `CHANGELOG.md` has an entry for that version, without duplicating curated
   Unreleased notes.
3. The documentation builds with `mkdocs build --strict` and describes any
   new user-facing behavior.
4. CI is green on the exact commit being tagged, including `cargo-deny`.
5. Any snapshot schema change has the correct independent schema version and
   a changelog entry.
6. New dependencies comply with the license and advisory policy in
   `deny.toml`.

The release workflow checks the tag, changelog, documentation, and tagged
commit's CI before publishing. The remaining items need human review.

## Release Please and publishing

On pushes to `main`, Release Please examines Conventional Commits and opens
or updates a release pull request. `fix` calls for a patch, `feat` for a
minor, and a breaking commit marked with `!` or `BREAKING CHANGE` for a
major. Review the generated notes and the curated Unreleased section
before merging the release PR. The snapshot schema is versioned manually.

The root `Cargo.toml` is a virtual workspace, so Release Please uses one
`simple` release at the root. `version.txt` tracks the tool version, and
`release-please-config.json` updates the shared workspace version, the
engine dependency, and both local crate entries in `Cargo.lock`. Tags have
the form `vX.Y.Z`, with no crate-name prefix. The original manifest began
at `0.0.0` and used a bootstrap commit for its first proposal.

The built-in `GITHUB_TOKEN` opens the release PR and creates its tag and
GitHub release after the PR merges. Repository settings must allow Actions
to open pull requests. A tag created with that token does not itself trigger
another workflow. Release Please explicitly dispatches the Docs workflow on
its new tag so the manual is built and published after strict checks; it does
**not** dispatch CI or crate publishing. Arrange the release PR's checks before
merging. Merging a release PR is not the same as publishing both crates or
attaching binary assets.

Before enabling Cloudflare deployment credentials, protect `v*` tag creation
and rewrites as described in the [documentation hosting guide](documentation-hosting.md#before-the-first-tagged-deployment).
The Docs workflow's main-ancestry check cannot protect secrets if an untrusted
tag carries a modified workflow. Verify the trusted Release Please identity
can still create release tags under the tag ruleset.

`.github/workflows/release.yml` supports manual dispatch. The default
`publish: false` verifies docs and builds archives without uploading or
publishing them. To publish from a tag, dispatch the workflow against the
reviewed `vX.Y.Z` ref with `publish: true` after confirming CI is green on
the exact tagged main commit and the version is not already published. The
workflow checks the tag, changelog, and docs; uploads archives; publishes
`prisk-engine` and then `prisk` using the `CARGO_REGISTRY_TOKEN` secret;
and sets the GitHub release to public. It does not require the release to
start as a draft. Do not retry a publish job against crates that are
already live.

Do not push release tags manually in the normal process. Release Please
creates them from the reviewed release PR.
