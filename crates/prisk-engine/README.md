# prisk-engine

Shared analysis engine behind [PRisk](https://github.com/LunaticConglomerateLLC/prisk),
an open-source, offline-first tool that reports **change-intelligence** for
pull requests.

The engine is independent of GitHub APIs: the CLI and the GitHub Action are
thin adapters over this crate, so both produce identical assessments. Output
is a self-contained, versioned JSON snapshot carrying the Git revisions,
comparison mode, tool and analyzer versions, configuration fingerprint,
coverage, provenance and evidence.

Analysis is deterministic and bounded. Anything not analyzed — a skip, a
timeout, a parse failure, a breached resource bound — is recorded as an
explicit coverage gap, never silently treated as low risk.

> **Status: pre-release.** No analysis features are implemented yet. This
> crate is a placeholder so the name and the published contract exist; the
> change-intelligence work begins in V0.

Documentation: <https://lunaticconglomeratellc.github.io/prisk/>

Licensed under the Apache License, Version 2.0.
