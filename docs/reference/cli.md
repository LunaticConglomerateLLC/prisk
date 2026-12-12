# CLI reference

```text
prisk <COMMAND>

Commands:
  facts   Emit the facts about the changes between two Git references
  schema  Print the JSON Schema of the facts document
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```

## `prisk facts`

```text
prisk facts [OPTIONS] --base <BASE> --head <HEAD>
```

| Option | Default | Meaning |
|---|---|---|
| `--base <BASE>` | required | Base reference. The diff starts at its merge base with the head. |
| `--head <HEAD>` | required | Head reference. |
| `--repo <REPO>` | `.` | The repository, or a directory inside it. |
| `--format <json\|text>` | `json` | `json` is canonical; `text` is rendered from the JSON document only. |
| `--fail-on-gaps` | off | Exit with status 5 when any path was not fully analysed. Output is still written. |
| `--kill-after-ms <N>` | off | Abort without any output after `N` milliseconds. |

References are anything the repository can resolve to a commit (branch, tag, commit
id, `HEAD~2`). A reference is rejected, with exit code 3, if it is empty, contains a
control character, starts with `-` or `:`, or contains `@{` (reflog and upstream
selectors depend on local state and would make output non-reproducible).

`--kill-after-ms` is a wall-clock safety net for callers that cannot impose their
own timeout. It never produces partial output. Analysis limits themselves count
work and are deterministic (see [Coverage ledger](coverage-ledger.md#limits)).

### Standard streams

- `stdout`: the document (JSON followed by one newline, or the text view).
- `stderr`: one-line error messages and usage errors. Never part of the contract
  beyond "non-empty on failure".

## `prisk schema`

Prints the JSON Schema (draft 2020-12) of the `prisk-facts/1` document to
`stdout`. The schema is also published in the repository at
`schema/prisk-facts-1.schema.json`.

## Exit codes

| Code | Name | Meaning |
|---:|---|---|
| 0 | ok | The document was written. Gaps may exist unless `--fail-on-gaps` was given. |
| 1 | internal | An internal error. This is a defect; please report it. |
| 2 | usage | Invalid command line. |
| 3 | input | A reference or repository could not be resolved or read. |
| 4 | killed | `--kill-after-ms` elapsed. No output was written. |
| 5 | gaps | `--fail-on-gaps` was given and at least one path was not fully analysed. The document was written. |

Exit codes are public contract: changing the meaning of an existing code is a
breaking change.

## Error handling

PRisk fails closed. It never returns a successful result for an input it could
not read: unresolved references, unreadable repositories and malformed arguments
produce a non-zero exit code and a message on `stderr`, and nothing on `stdout`.
Content *inside* a repository that cannot be analysed (binary, oversized,
unsupported, unparsable) is not an error: it is reported as a gap in the ledger.

## Environment

PRisk reads no configuration files and no environment variables that affect
output. It does not use the network.
