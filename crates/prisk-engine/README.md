# prisk-engine

Shared analysis engine behind [PRisk](https://github.com/LunaticConglomerateLLC/prisk),
an open-source, offline-first tool that reports **change-intelligence** for
pull requests.

The engine is independent of GitHub APIs: the CLI and the GitHub Action are
thin adapters over this crate, so both produce identical assessments. Output
is a self-contained, versioned JSON snapshot carrying the Git revisions,
comparison mode, tool and analyzer versions, configuration fingerprint,
coverage, provenance and evidence.

Analysis is designed to be deterministic and bounded, so that anything not
analyzed — a skip, a timeout, a parse failure, a breached resource bound —
is recorded as an explicit coverage gap rather than silently treated as low
risk. Resource-bound enforcement itself is not implemented yet; `coverage`
is currently always empty.

> **Status: pre-release.** Git acquisition, path classification, universal
> risk/review-load indicators, syntax-aware complexity, test-weakening
> detection for Rust, Python and JavaScript, review readiness, change
> coherence, and cross-snapshot comparison are implemented.

Documentation: <https://lunaticconglomeratellc.github.io/prisk/>

Licensed under the Apache License, Version 2.0.
