# PRisk

PRisk is a deterministic, offline command-line tool that states, for a base and
a head revision of a Git repository, **what the change contains** and **what it
could not analyse**.

```sh
prisk facts --base main --head feature
```

The output is canonical JSON conforming to the `prisk-facts/1` schema: a ledger
that accounts for every changed path, a list of evidence-linked facts, a
summary and a SHA-256 digest. The same inputs produce byte-identical output on
every supported platform.

PRisk deliberately does **not** compute a risk score, rank reviews, predict
defects or say whether a change is safe to merge. See
[Principles](product/principles.md) and [Limitations](product/limitations.md).

## Where to start

| If you want to… | Read |
|---|---|
| Understand what PRisk is for | [Overview](product/overview.md) |
| Install it and run it | [Installation](getting-started/installation.md), [First assessment](getting-started/first-assessment.md) |
| Consume the output in automation | [Facts](reference/facts.md), [Coverage ledger](reference/coverage-ledger.md), [JSON schema](reference/json-schema.md) |
| Look up flags and exit codes | [CLI reference](reference/cli.md) |
| See the evidence behind the design | [Research](research/index.md) |
| Understand how it is built and secured | [Architecture](architecture/overview.md) |

!!! note "Status"
    This documentation describes behaviour that is implemented and tested.
    Anything not yet built is labelled *planned* and is not a commitment.
