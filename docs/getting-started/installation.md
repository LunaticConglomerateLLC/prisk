# Installation

PRisk 3.0.0 is available as two crates, `prisk` and `prisk-engine`. The CLI is
the `prisk` binary. Install the published version with:

```sh
cargo install prisk
```

The [manual](https://wearelunatic.com/prisk) covers assessment and Action
usage. Version 3.0.0 accepts optional SARIF, LCOV, and JUnit report inputs;
see the [usage guide](usage.md#optional-external-reports) for the flags.

## Build from source

PRisk pins Rust 1.94.0 with `rustfmt` and `clippy` in
`rust-toolchain.toml`. You need a working Rust toolchain, a C compiler, and
zlib for the Git and Tree-sitter dependencies.

```sh
git clone https://github.com/LunaticConglomerateLLC/prisk.git
cd prisk
cargo build --workspace --release
```

The CLI binary is `target/release/prisk`. A clone of `main` builds the latest
committed development code, which may be ahead of the published version. Check
out the appropriate reviewed revision for the inputs you need.

To review a pull request without checking out or running its code, keep this
trusted clone on `main`. Fetch the PR as Git objects, then assess its head
against the base:

```sh
# Replace 123 with the pull request number.
git fetch --no-tags origin main:refs/remotes/origin/main
git fetch --no-tags origin +pull/123/head:refs/remotes/origin/pr-review
./target/release/prisk assess --base origin/main --head refs/remotes/origin/pr-review
```

The [PR review walkthrough](usage.md#assess-a-pull-request) explains how to
read the output and what to do when the base moves or coverage is incomplete.

## GitHub Action

For PRs in this repository, the trusted default-branch workflow posts its
assessment in the Actions run summary. Other repositories can call the
composite Action from a reviewed revision, but must also protect the calling
workflow from candidate changes. See the [Action guide](../examples/github-action.md)
for both paths and their limits. Version 3.0.0 supports optional report inputs.

## Dependency sourcing

PRisk does not commit registry or mirror configuration. Configure any custom
crate source on your own machine, for example in `~/.cargo/config.toml`.
The committed `Cargo.lock` records package versions and checksums, not a
registry host.

## Distribution

Both crates are published on crates.io. The release workflow can build
archives and checksums for its supported targets; check the
[GitHub release](https://github.com/LunaticConglomerateLLC/prisk/releases) for
the assets actually attached to a particular version. Do not assume every
release has a binary archive. The [release process](../project/releasing.md)
describes the workflow.
