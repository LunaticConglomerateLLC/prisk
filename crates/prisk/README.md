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

> **Status: pre-release.** Universal (language-independent) risk and
> review-load assessment is implemented:
>
> ```sh
> prisk assess --base main --head HEAD
> ```
>
> Coherence, review readiness and syntax-aware analysis are not implemented
> yet.

Documentation: <https://lunaticconglomeratellc.github.io/prisk/>

Licensed under the Apache License, Version 2.0.
