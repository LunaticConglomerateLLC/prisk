# Engine modules

PRisk is a Rust workspace with a shared analysis engine, independent of GitHub
APIs, consumed by thin adapters.

| Crate | Purpose |
| --- | --- |
| `crates/prisk-engine` | Shared, offline-first analysis engine (library). |
| `crates/prisk` | Command-line interface (`prisk` binary). |

A GitHub Action adapter reusing the same engine is added in V0.

## Conceptual boundaries

The following are **conceptual module boundaries, not mandated crate
boundaries**. They describe the flow of a single assessment.

| Module | Responsibility |
| --- | --- |
| `git` | Revision resolution, merge base, diff acquisition, renames, submodules, shallow clones, binary detection. |
| `classification` | Universal, language-independent change classification by file role and composition. |
| `syntax` | Optional language-specific syntax analysis over changed regions. |
| `risk` | Specialized rules producing risk signals from classification and syntax. |
| `evidence` | Normalized evidence from native analyzers and external reports. |
| `assessment` | Aggregation into risk, review load, coherence and review readiness — kept separate, never averaged. |
| `reporting` | Rendering a snapshot into human- and machine-readable form. |
| `cli` | Local command-line adapter. |
| `action` | GitHub Action adapter. |

## Evidence normalization

Every native analyzer produces evidence in a normalized form carrying: source,
location, metric, before/after values, reliability, and known limitations.

Critical findings are never averaged away into an aggregate. Aggregation
preserves the distinction between measured facts, inferred heuristics, and
missing evidence.

## Backend selection

The Git backend (`gix` versus `git2`) and the syntax foundation (Tree-sitter,
pending validation) are selected empirically rather than assumed. Tree-sitter is
explicitly **not** assumed to provide semantic call graphs or proven behavioral
equivalence between languages. Measured tradeoffs, licensing and
offline-distribution findings are recorded with the corresponding decision
records.
