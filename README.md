# PRisk

PRisk reads a Git changeset and tells you what deserves attention during review.
It reports risk, review load, coherence, and the availability of verification
evidence separately. It does not decide whether a pull request should merge.
The CLI and GitHub Action use the same Rust engine, and both can produce a
versioned JSON snapshot you can save or compare later.

[Manual](https://wearelunatic.com/prisk) · [Documentation in this repository](docs/index.md) · [Security policy](SECURITY.md)

Version 2.0.0 is published. The development source also includes optional
SARIF, LCOV, and JUnit report inputs for the next major release. These inputs
are not in 2.0.0; build a reviewed revision that includes them if you need
them before they appear in a tagged release.

## What it measures

| Dimension | What it tells you |
| --- | --- |
| Risk | The possible consequences of the change. |
| Review load | How much effort the change may take to review. |
| Coherence | Whether the changed files appear related by path and name. |
| Review readiness | Whether verification evidence is available for the changed surfaces. This is not a merge recommendation. |

PRisk does not average these dimensions into a score. Files it cannot analyze
appear in `coverage.gaps`; problems with optional reports appear separately
in `report_gaps`. Neither means the change is safe. Measurements, heuristics,
and untrusted external reports are labeled separately. The
[benchmark](docs/reference/benchmark.md) uses illustrative fixtures, not a
validated estimate of defects in real pull requests.

PRisk does not write review essays, replace scanners or test runners, rank
contributors, guess who used AI, or host a dashboard.

## Install and try it

You can install the published CLI with `cargo install prisk`. To build from
source instead, use the toolchain pinned in
[`rust-toolchain.toml`](rust-toolchain.toml) (Rust 1.94.0 with `rustfmt` and
`clippy`):

```sh
cargo build --workspace
cargo test --workspace
cargo run -p prisk -- assess --base main --head HEAD
```

The shared engine is in `crates/prisk-engine`; the CLI is in `crates/prisk`.
The root `action.yml` wraps that same CLI. See the [usage guide](docs/getting-started/usage.md)
and [GitHub Action example](docs/examples/github-action.md), or open the
[manual](https://wearelunatic.com/prisk) for the documentation site.

The native assessment works offline. An optional check against GitHub is
needed only when you want PRisk to authenticate a protected base branch for
critical-path policy. External reports must be supplied explicitly; PRisk
never runs tools from the change it is assessing.

## Dependencies and license

The repository does not configure a registry or mirror. Configure crate
sourcing on your machine, for example in `~/.cargo/config.toml`.
`Cargo.lock` records package versions and checksums, not a registry host.

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE).
