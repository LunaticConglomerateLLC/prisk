# PRisk

> Open-source, offline-first, transparent **change-intelligence** for pull requests.

PRisk helps humans and coding agents understand what a changeset actually does:
its composition, review effort, potential consequences, and missing verification
evidence — without generating a review essay. A single deterministic engine backs
both a native CLI and a GitHub Action, and every assessment is emitted as a
portable, versioned JSON snapshot.

> **Status: pre-release.** All four dimensions — risk, review load,
> coherence, and review readiness — are implemented and usable via the CLI
> and a GitHub Action (not yet referenceable from a tagged release),
> including syntax-aware complexity and test-weakening detection for Rust,
> Python and JavaScript, and comparing two snapshots across PR revisions
> for a material risk or review-load change. Scores are heuristic — see the
> [indicator benchmark](https://lunaticconglomeratellc.github.io/prisk/reference/benchmark/)
> (`decision-18`).

## What PRisk is (and is not)

PRisk assesses the **changeset**, not the whole codebase. It separates, and never
averages together:

- **Risk** — potential consequence of the change.
- **Review load** — cognitive effort to review it.
- **Coherence** — how focused the change is.
- **Review readiness** — availability of verification evidence appropriate to the
  changed surfaces. This is **never** a merge-readiness claim.

Unknown or unsupported analysis is always visible, never silently treated as
low-risk. PRisk distinguishes measured facts, inferred heuristics, and missing
evidence.

**Non-goals:** merge-readiness decisions, AI-generated review essays, replacing
vulnerability scanners or test runners, author productivity ranking, guessed AI
authorship, hosted dashboards, automatic PR splitting, or unvalidated defect
probabilities.

## Workspace layout

| Crate | Purpose |
| --- | --- |
| `crates/prisk-engine` | Shared, offline-first analysis engine (library). |
| `crates/prisk` | Command-line interface (`prisk` binary). |

`action.yml` is a GitHub Action adapter reusing the same engine — see
[GitHub Action usage](https://lunaticconglomeratellc.github.io/prisk/examples/github-action/).

## Building

PRisk pins its toolchain in [`rust-toolchain.toml`](rust-toolchain.toml)
(Rust 1.94.0 with `rustfmt` and `clippy`). With a working Rust install:

```sh
cargo build --workspace
cargo test --workspace
cargo run -p prisk -- assess --base main --head HEAD
```

See [usage](https://lunaticconglomeratellc.github.io/prisk/getting-started/usage/)
for the full command reference.

CI enforces `cargo fmt --all --check`, `cargo clippy` with warnings denied, and
the full test suite on every push and pull request.

## Dependency sourcing

PRisk keeps **no** registry, proxy, or mirror configuration in the repository.
Where your crates come from is a machine-level concern, configured in your own
`~/.cargo/config.toml`. The committed `Cargo.lock` records crate versions and
checksums only — never a registry host — so the repository is identical and
portable whether built against a private registry mirror or the open internet.

## License

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE).
