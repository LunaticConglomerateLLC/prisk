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

> **Status: pre-release.** All four assessment dimensions are implemented:
>
> ```sh
> prisk assess --base main --head HEAD
> ```
>
> `prisk compare` compares two saved snapshots — e.g. across PR revisions —
> for a material risk or review-load change.

Documentation: <https://lunaticconglomeratellc.github.io/prisk/>

Licensed under the Apache License, Version 2.0.
