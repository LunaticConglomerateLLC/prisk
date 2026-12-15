# Coverage ledger

The ledger is the part of the output that prevents false reassurance. It lists
**every changed path exactly once** and states what PRisk did with it. A path can
never disappear from the output because it was unsupported, unreadable or too
large.

## Entry

```json
{
  "path": "tool.lua",
  "old_path": null,
  "path_encoding": "utf8",
  "status": "added",
  "role": "other",
  "language": null,
  "added": 1,
  "deleted": 0,
  "disposition": "inventory_only",
  "reason": "role_not_analysed"
}
```

| Field | Meaning |
|---|---|
| `path` | Path in the head revision (base path for deletions). |
| `old_path` | The previous path for renames and copies, else `null`. |
| `path_encoding` | `utf8`, or `escaped` when the path contained bytes that are not valid UTF-8: such bytes are written `\xHH` and literal backslashes as `\\`. |
| `status` | `added`, `modified`, `deleted`, `renamed`, `copied`, `type_changed`. |
| `role`, `language` | Classification (see [Facts](facts.md#roles)); `language` is `null` when unknown. |
| `added`, `deleted` | Changed line counts, or `null` when unknown (binary, over a limit). |
| `disposition` | What happened (table below). |
| `reason` | Why, when the disposition is not `analysed`. |

## Dispositions

A **gap** is any disposition other than `analysed` or `inventory_only`. Skipped rename detection (below) also counts as one gap in `summary.gaps`, because it can make facts about renamed paths wrong.

| Disposition | Gap? | Meaning | Typical `reason` |
|---|:-:|---|---|
| `analysed` | no | Content detectors ran to completion. | – |
| `inventory_only` | no | The path was inventoried and no content detector applies to its role (docs, data, lockfiles, …). | `role_not_analysed` |
| `role_excluded` | **yes** | A file in a known source language sits in a role PRisk does not analyse (vendored, generated, documentation, CI, manifest such as `setup.py`). The role comes from the path, so the content was not examined. | `role_excluded` |
| `unsupported_language` | **yes** | Code or test file in a language without a pack. | `no_language_pack` |
| `binary` | **yes** | Binary content; no line counts. | `binary_content` |
| `too_large` | **yes** | A blob exceeds the per-file limit. | `file_over_limit` |
| `budget_exhausted` | **yes** | A per-run budget ran out. | `total_bytes_budget`, `node_budget`, `fact_budget` |
| `parse_error` | **yes** | A file or manifest could not be parsed. | `syntax_error_base`, `syntax_error_head`, `manifest_invalid` |
| `submodule` | **yes** | The path is a submodule; it is never followed. | `submodule_not_followed` |
| `symlink` | **yes** | The path is a symlink; it is never followed. | `symlink_not_followed` |
| `object_unavailable` | **yes** | A needed Git object is missing (shallow or partial clone). | `object_missing_base`, `object_missing_head` |

When content analysis of a file fails part-way (a syntax error, an exhausted
budget, an invalid manifest), the content facts from that file are discarded and
its line counts are cleared: PRisk does not report half-analysed results as if
they were complete. Path-level facts, such as `execution_surface_touched`, remain
because they depend only on the path.

`summary.dispositions` counts entries per disposition (every disposition is
always present, with zero where none occurred) and `summary.gaps` counts the gap
entries (plus one when rename detection was skipped). `--fail-on-gaps` turns a non-zero `gaps` into exit code 5.

## Limits

Limits count work, never time, so they behave identically on every machine.

| Limit | Default | Effect when exceeded |
|---|---:|---|
| Bytes per file | 1 MiB | `too_large` gap for that file |
| Total bytes inspected | 128 MiB | `budget_exhausted` gap for remaining files |
| Syntax-tree nodes visited | 50,000,000 | `budget_exhausted` gap for the file that hit it |
| Facts emitted | 100,000 | `budget_exhausted` gap for the files whose facts did not fit |
| Changed paths | 100,000 | The run fails with exit code 3 and no output; a partial ledger would violate "every path appears once" |

Limits are recorded in the output under `tool.limits`. Rename and copy detection
uses a similarity threshold of 50 and is skipped when more than 1000 paths
changed; `input.diff.rename_detection` is then `skipped` and renames appear as a
deletion plus an addition, facts about such paths (a deleted test file, a removed and re-added definition) can be wrong, and `summary.gaps` is raised by one so that `--fail-on-gaps` fails.

## Reading a result

A result with `gaps: 0` means every changed path was accounted for and analysed
as far as the role requires. It does **not** mean the change is safe, correct or
low risk. A result with gaps means exactly the listed paths were not analysed (and, when rename detection was skipped, that renames are not recognised).

Files in a language PRisk does not recognise at all are `inventory_only` when their role is not analysed (for example a `.lua` file under `vendor/`), and extensionless scripts are classified by name only; see [Limitations](../product/limitations.md).
