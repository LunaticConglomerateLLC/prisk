# prisk

Command-line interface for [PRisk](https://github.com/LunaticConglomerateLLC/prisk),
an open-source, offline-first tool that reports **change-intelligence** for
pull requests.

PRisk assesses a changeset and separates — never averages — four things:
risk, review load, coherence, and review readiness. Review readiness means
the availability of verification evidence for the changed surfaces. It is
**not** a merge-readiness claim.

Analysis runs locally with no network access, API token or hosted service,
and emits a portable, versioned JSON snapshot.

> **Status: pre-release.** No analysis features are implemented yet. This
> crate is a placeholder so the name and the published contract exist; the
> change-intelligence work begins in V0.

Documentation: <https://lunaticconglomeratellc.github.io/prisk/>

Licensed under the Apache License, Version 2.0.
