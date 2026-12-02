# prisk

`prisk` is the command-line interface for [PRisk](https://github.com/LunaticConglomerateLLC/prisk).
It assesses a Git changeset and reports risk, review load, coherence, and
verification evidence as separate dimensions. Review readiness does not mean
the change is safe to merge.

Install the [current published CLI](https://crates.io/crates/prisk) with
`cargo install prisk`. It accepts optional SARIF, LCOV, and JUnit report
inputs. A native assessment does not need a network connection or API token;
see the [safe PR walkthrough](../../docs/getting-started/usage.md#assess-a-pull-request)
before choosing the comparison refs. To see the available commands:

```sh
prisk --help
```

Use `prisk compare` with two saved JSON snapshots to see whether risk or
review load changed across revisions. PRisk keeps gaps in coverage visible;
it never substitutes a passing result for missing evidence.

Read the [manual](https://wearelunatic.com/prisk) or the
[CLI reference](../../docs/getting-started/usage.md) for flags and examples.

Licensed under the Apache License, Version 2.0.
