# prisk-engine

`prisk-engine` is the shared analysis library for [PRisk](https://github.com/LunaticConglomerateLLC/prisk).
The CLI and GitHub Action call the same engine, so they use the same comparison
and assessment logic. The library produces a versioned JSON snapshot with the
Git revisions, analyzer versions, evidence, and explicit coverage gaps.

Version 2.0.0 is published on crates.io. The development source adds optional
SARIF, LCOV, and JUnit input for the next major release. Those inputs are not
in 2.0.0. Reports are untrusted data: they cannot change native risk or
establish that a scan covered the changeset.

PRisk uses local Git data and static analysis. It does not build or run the
change being assessed. Unsupported files and failed parsing produce coverage
gaps; missing or invalid optional reports produce separate report gaps.
Some time and memory limits remain proposals in the
[threat model](../../docs/security/threat-model.md#resource-bounds), not
implemented guarantees.

Read the [manual](https://wearelunatic.com/prisk) or the
[snapshot reference](../../docs/reference/assessment-snapshot.md) for the
output contract and its limits.

Licensed under the Apache License, Version 2.0.
