# PRisk

PRisk is a deterministic, offline command-line tool that states what a Git
change contains and what it could not analyse.

```sh
prisk facts --base main --head my-branch
```

The command writes canonical JSON conforming to the `prisk-facts/1` schema: a
ledger accounting for every changed path, and evidence-linked facts about
dependencies, lockfiles, execution surfaces, definitions and test weakening.

PRisk does not predict defects, score risk, rank files, approve merges or write
review prose. Incomplete analysis is always reported as a coverage gap, never
as safety.

> **Status:** pre-release. The v1 implementation is being built from scratch;
> see the [documentation](docs/index.md) for what is implemented.

## Principles

- **Deterministic.** The same inputs produce byte-identical output on every
  supported operating system.
- **Offline.** Native assessment never touches the network.
- **Safe on hostile input.** Repository content is data. Nothing from the
  analysed change is executed.
- **Explicit about gaps.** Every changed path appears in the coverage ledger.

## Documentation

Published from `docs/` with MkDocs. Architecture decisions are in
[`docs/adr/`](docs/adr/README.md); engineering rules for contributors and
coding agents are in [`AGENTS.md`](AGENTS.md).

## Licence

Apache-2.0. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
