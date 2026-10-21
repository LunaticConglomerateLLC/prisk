# Contributing to PRisk

Thank you for considering a contribution. This document covers what you need
to build the project, what CI will check, and the few project-specific rules
that are not obvious from the code.

## Getting set up

PRisk pins its toolchain in [`rust-toolchain.toml`](rust-toolchain.toml)
(Rust 1.94.0 with `rustfmt` and `clippy`). With `rustup` installed, the right
toolchain is fetched on your first `cargo` command.

```sh
cargo build --workspace
cargo test --workspace
```

Building also requires a **C toolchain and zlib**, because the Git backend
compiles libgit2 and the Tree-sitter grammars compile C parsers. This is a
known cost of those choices, recorded in the backend decisions.

For the documentation site:

```sh
python3 -m venv .venv
.venv/bin/pip install -r docs/requirements.txt
.venv/bin/python -m mkdocs serve
```

## Dependency sourcing

The repository contains **no** registry, proxy, or mirror configuration, and
pull requests adding any will be declined. Where your crates come from is a
machine-level concern for your own `~/.cargo/config.toml`. The committed
`Cargo.lock` records versions and checksums only — never a registry host — so
the repository builds identically everywhere.

## What CI enforces

| Check | Command |
| --- | --- |
| Formatting | `cargo fmt --all --check` |
| Lints (warnings are errors) | `cargo clippy --workspace --all-targets --all-features` |
| Tests | `cargo test --workspace --all-features` |
| Supply chain | `cargo deny --all-features check` |
| Documentation | `mkdocs build --strict` |

Run them locally before opening a pull request; all of them are fast except
the first `cargo-deny` install.

One caveat: `cargo-deny` itself depends on `gix`. If the crate source your
machine is configured to use does not carry those crates, you will not be
able to install it locally — rely on the CI job for that check.

`unsafe_code` is forbidden workspace-wide. `unwrap` and `expect` warn: in a
tool whose entire value is accurate reporting, a panic is a wrong answer
delivered loudly.

## Project rules worth knowing

These are not style preferences. They come from the
[threat model](docs/security/threat-model.md) and are load-bearing.

- **Repository content is data, never instructions.** File contents,
  metadata, configuration and external reports are parsed, never executed or
  interpreted as commands.
- **Never execute the change under review.** No build step, test, hook or
  script from an analysed branch is run.
- **Absence of analysis is never absence of risk.** Every skip, timeout,
  bound breach and parse failure must surface as an explicit coverage gap in
  the assessment snapshot. A code path that quietly produces a clean result
  from a failed analysis is a bug of the most serious kind.
- **Policy comes from the protected base branch only.** A pull request can
  describe its own change but cannot weaken the analysis applied to it.
- **No merge-readiness claims.** PRisk reports review readiness — the
  availability of verification evidence. It does not tell anyone whether to
  merge.

## Dependencies

Adding a dependency means adding its licence, its advisories and its
maintenance risk. `cargo-deny` enforces the permissive-licence policy in
[`deny.toml`](deny.toml), and git dependencies are banned outright. Expect a
new dependency to be discussed on its merits in review.

## Commits and pull requests

Commit messages follow [Conventional Commits 1.0.0][cc], and CI checks every
commit in a pull request, not just the title:

```
<type>[(scope)][!]: <description>

[body explaining why]

[footers, e.g. BREAKING CHANGE: ...]
```

| Rule | |
| --- | --- |
| Type | `build`, `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`, `revert`, `style`, `test` |
| Scope | optional, lowercase — `(cli)`, `(git)`, `(security)`, `(bench)` |
| Description | lowercase, no trailing full stop, imperative mood |
| Header length | 72 characters or fewer |
| Breaking change | `!` after the type or scope, plus a `BREAKING CHANGE:` footer |

Catch mistakes before pushing by enabling the repository's hooks once per
clone:

```sh
git config core.hooksPath .githooks
```

This is opt-in rather than automatic: cloning a repository should never be
enough to make it run code on your machine. You can also check a message
directly with `scripts/check-commit-message.sh`.

Explain **why** in the commit body, not just what — the diff already says
what. Keep each pull request to one reviewable change.

[cc]: https://www.conventionalcommits.org/en/v1.0.0/

A change is ready when the checks above pass, the documentation reflects it,
and `CHANGELOG.md` has an entry under `## [Unreleased]` if the change is
user-visible.

## Reporting security issues

Do not open a public issue. See [`SECURITY.md`](SECURITY.md).

## Licence

Contributions are accepted under the [Apache License 2.0](LICENSE), the
project's licence.
