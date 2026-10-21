# Engine modules

PRisk is a Rust workspace with a shared analysis engine, independent of
GitHub APIs, consumed by thin adapters.

| Crate | Purpose |
| --- | --- |
| `crates/prisk-engine` | Shared, offline-first analysis engine (library). |
| `crates/prisk` | Command-line interface (`prisk` binary). |

`action.yml` is a GitHub Action adapter reusing the same engine — see
[GitHub Action usage](../examples/github-action.md).

## Modules implemented so far

| Module | Responsibility |
| --- | --- |
| `snapshot` | The versioned assessment-snapshot schema — PRisk's public output contract. |
| `git` | Revision resolution, merge base, two-dot and staged comparison, rename detection, submodule boundaries, binary detection, line-level change counts. |
| `classification` | Universal, language-independent path classification into nine roles, with a documented precedence order and an override escape hatch. |
| `indicators` | Universal risk and review-load assessment from classification, aggregated by maximum rather than average. See [How assessment works](assessment-methodology.md). |
| `orchestrate` | Assembles a complete snapshot from a repository on disk, shared by the CLI and the GitHub Action. |
| `reporting` | Renders a snapshot as compact text, bounded to a configurable number of priorities. |

## Not implemented yet

| Module | Responsibility |
| --- | --- |
| `syntax` | Language-specific syntax analysis over changed regions (Tree-sitter — see [backend evaluation](backend-evaluation.md)). |
| — | Coherence and review-readiness assessment. The snapshot reports both dimensions as explicitly unimplemented today, never a fabricated value. |

These, and the boundary names above, are **conceptual, not a commitment to
exact crate or module layout** — they describe the flow of a single
assessment, not a frozen file structure.

## Evidence normalization

Every native analyzer produces evidence in a normalized form carrying:
source, location, metric, before/after values, reliability, and known
limitations.

Critical findings are never averaged away into an aggregate. Aggregation
preserves the distinction between measured facts, inferred heuristics, and
missing evidence — concretely, by aggregating with maximum rather than mean
wherever one finding's severity should not be diluted by its neighbours.

## Backend selection

The Git backend (`git2`) and the syntax foundation (Tree-sitter) were
selected empirically, not assumed — see
[backend evaluation](backend-evaluation.md) and `decision-19`/`decision-20`.
Tree-sitter is explicitly **not** assumed to provide semantic call graphs or
proven behavioral equivalence between languages; it supplies syntax only.
