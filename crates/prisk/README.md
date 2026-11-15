# prisk

`prisk` is the command-line interface for [PRisk](https://github.com/LunaticConglomerateLLC/prisk).
It assesses a Git changeset and reports risk, review load, coherence, and
verification evidence as separate dimensions. Review readiness does not mean
the change is safe to merge.

Version 2.0.0 is published on crates.io. Install it with `cargo install prisk`.
Optional SARIF, LCOV, and JUnit report inputs are in the development source
for the next major release, not in 2.0.0. Build a reviewed revision with those
inputs if you need them now. A native assessment does not need a network
connection or API token:

```sh
prisk assess --base main --head HEAD
```

Use `prisk compare` with two saved JSON snapshots to see whether risk or
review load changed across revisions. PRisk keeps gaps in coverage visible;
it never substitutes a passing result for missing evidence.

Read the [manual](https://wearelunatic.com/prisk) or the
[CLI reference](../../docs/getting-started/usage.md) for flags and examples.

Licensed under the Apache License, Version 2.0.
