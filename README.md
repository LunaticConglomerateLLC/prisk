# PRisk

PRisk reads a Git changeset and tells you what deserves attention during review.
It reports risk, review load, coherence, and the availability of verification
evidence separately. It does not decide whether a pull request should merge.
The CLI and GitHub Action use the same Rust engine, and both can produce a
versioned JSON snapshot you can save or compare later.

[Manual](https://wearelunatic.com/prisk) · [Documentation in this repository](docs/index.md) · [Security policy](SECURITY.md)

Install the [current published CLI](https://crates.io/crates/prisk) or read
the [latest release notes](https://github.com/LunaticConglomerateLLC/prisk/releases/latest).
Optional SARIF, LCOV and JUnit inputs remain untrusted evidence and cannot
override the native assessment.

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

You can install the published CLI with:

```sh
cargo install prisk
```

To review a pull request in this repository, open its
[PRisk Actions run](docs/examples/github-action.md#review-a-pr-in-this-repository)
and read the summary. To use the CLI against another PR, follow the
[Git-object-only walkthrough](docs/getting-started/usage.md#assess-a-pull-request).
See the [manual](https://wearelunatic.com/prisk) for help reading results
and the [limits](docs/security/limits.md) behind them.

The native assessment works offline. An optional check against GitHub is
needed only when you want PRisk to authenticate a protected base branch for
critical-path policy. External reports must be supplied explicitly; PRisk
never runs tools from the change it is assessing.

## Contributing and license

For source builds and development, see [CONTRIBUTING.md](CONTRIBUTING.md).

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE).
