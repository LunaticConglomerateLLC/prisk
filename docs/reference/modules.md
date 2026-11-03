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
| `indicators` | Universal risk and review-load assessment from classification, aggregated by maximum rather than average. Also combines syntax-aware complexity deltas and test-weakening findings into risk and review load, and assesses review readiness — whether verification evidence accompanies the sensitive parts of a changeset, never a merge-readiness claim. See [How assessment works](assessment-methodology.md). |
| `syntax` | Per-function cyclomatic and cognitive complexity, before and after, for Rust, Python and JavaScript (Tree-sitter — see [backend evaluation](backend-evaluation.md)). Every unsupported extension, binary file, oversized blob, symlink or parse failure is an explicit coverage gap, never a silent skip. |
| `test_weakening` | Per-test findings — removed, newly disabled, or fewer assertions — for the same three languages. Not gated by a file's classified role: idiomatic Rust keeps tests inline in the production file they test, which a path-based role would miss entirely. Detects weakening, never claims inadequacy. |
| `provenance` | Declared AI-assistant involvement — commit trailers, author/committer identity, and an optional supplied actor. Evidence only, never a dimension and never a risk penalty: this project does not guess AI authorship from code style, and detecting one does not rank a changeset. |
| `coherence` | Change coherence from two independent structural signals — common directory-prefix depth and filename-stem relatedness — combined by maximum, never a directory-count proxy alone. Describes how scattered or clustered a changeset is; never a merge-readiness claim. |
| `orchestrate` | Assembles a complete snapshot from a repository on disk, shared by the CLI and the GitHub Action. |
| `compare` | Compares two assessment snapshots — e.g. across consecutive CI runs on the same pull request — for a material risk or review-load change, by their structured severity/tier rather than diffing free text. Refuses to compare across an incompatible schema major version rather than guessing. |
| `reporting` | Renders a snapshot as compact text, bounded to a configurable number of priorities. |

## Not implemented yet

| Module | Responsibility |
| --- | --- |
| — | Comparing Tree-sitter against Arborist on syntax analysis's actual needs, tracked as a follow-up and only pursued if Tree-sitter proves limiting in practice (`decision-19`). |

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
