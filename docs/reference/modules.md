# Engine modules

PRisk has one Rust analysis engine and two ways to call it: the `prisk` CLI
and the composite GitHub Action in `action.yml`. The Action runs the CLI; it
does not implement a second assessment pipeline.

| Module in `prisk-engine` | Responsibility |
| --- | --- |
| `git` | Resolve revisions and staged changes, detect renames, and read bounded blob content without following symlinks. |
| `classification` | Classify changed paths into nine roles, including unknown. |
| `syntax` | Measure per-function complexity in Rust, Python, and JavaScript with Tree-sitter. |
| `test_weakening` | Find removed or newly disabled tests and reduced assertion counts in those languages. |
| `reversibility` | Flag certain destructive SQL statements and removed Terraform resource declarations. These are static heuristics, not an execution of a migration. |
| `contracts` | Compare selected public declarations and JSON schema files; report unsupported constructs as gaps. |
| `contextual` | Apply authenticated protected-base critical paths and examine bounded local path history without ranking authors. |
| `external_reports` | Import explicitly supplied SARIF, LCOV, and JUnit reports as bounded, untrusted evidence. |
| `correlation` | Group compatible report findings without dropping their source evidence or multiplying native severity. |
| `indicators` | Compute separate risk, review load, and review readiness from native findings; a maximum, not an average, determines severity. |
| `coherence` | Compare changed path prefixes and filename stems to describe structural focus. |
| `provenance` | Surface declared assistant or bot metadata without guessing authorship or changing risk. |
| `orchestrate` | Run acquisition and analysis once, then assemble the snapshot. |
| `snapshot` | Define the versioned JSON output, its evidence, gaps, and separate dimensions. |
| `compare` | Compare the structured risk and review-load values in two saved snapshots. |
| `reporting` | Render compact text with bounded priorities and escaped control characters. |

The engine is in `crates/prisk-engine`; the CLI is in `crates/prisk`. See
[how assessment works](assessment-methodology.md) and the
[snapshot reference](assessment-snapshot.md) for what each signal means.
The [manual](https://wearelunatic.com/prisk) is the entry point for users of
either interface.

Tree-sitter provides syntax, not a call graph or proof that two programs
behave alike. The [backend evaluation](backend-evaluation.md) records why
`git2` and Tree-sitter were chosen and which capabilities remain outside
their scope.
