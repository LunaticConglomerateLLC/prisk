# Install PRisk

If you are reviewing a pull request in this repository, **you do not need to
install anything**. Open the [PRisk review run in GitHub
Actions](../examples/github-action.md#review-a-pr-in-this-repository) and read
its summary. The run reports the compared revisions and any analysis gaps.

## Install the CLI

Install the current published `prisk` crate with Cargo:

```sh
cargo install prisk
prisk --version
```

You need Rust, a C compiler and zlib for dependencies that compile native code.
The [crates.io listing](https://crates.io/crates/prisk) and
[latest release notes](https://github.com/LunaticConglomerateLLC/prisk/releases/latest)
show the published version without relying on a number in this manual. The
analysis library, `prisk-engine`, is published separately; CLI users do not
need to install it.

## Review with the CLI

Use a trusted local copy of the repository. Fetch the pull request as Git
objects, without checking out or running its code, then assess it against the
base. The [PR review walkthrough](usage.md#assess-a-pull-request) gives the
commands and explains the text result, JSON evidence and coverage gaps.

The native assessment works offline. Optional SARIF, LCOV and JUnit reports
are [untrusted inputs](usage.md#optional-external-reports), not prerequisites
for running PRisk. A passing report does not override the native assessment.

For supported targets, GitHub releases may also contain binary archives and
checksums. Check the [release assets](https://github.com/LunaticConglomerateLLC/prisk/releases/latest)
for the version you intend to use; not every release has an archive.
