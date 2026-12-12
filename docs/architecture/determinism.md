# Determinism

**Contract** ([ADR 0003](../adr/0003-determinism-contract.md)): for the same base
and head commits (and therefore the same objects), the same PRisk version and the
same schema version, the output bytes are identical on Linux, macOS and Windows.

## How it is achieved

| Source of non-determinism | How it is excluded |
|---|---|
| Hash-map iteration order | `prisk-core` uses ordered maps and explicitly sorted vectors; facts and the ledger have a total order. |
| Floating point | No floats anywhere in the output; proportions are integer permille. |
| Time | The assessment never reads a clock. Resource limits count bytes and syntax nodes. The only wall-clock feature, `--kill-after-ms`, aborts with no output. |
| Threads | Analysis is single-threaded; nothing depends on scheduling. |
| Host data | No absolute paths, user names, host names, environment variables or locale in output. Paths are repository-relative with `/` separators. |
| Filesystem | `prisk-core` performs no I/O. `prisk-git` reads repository objects only. |
| Git library version | libgit2 is vendored and pinned by `Cargo.lock`, so rename detection and merge-base results do not depend on a system library. |
| Grammar versions | Tree-sitter grammars are pinned; their versions are reported in `tool.packs`. |
| Serialisation | A single canonical writer ([JSON schema](../reference/json-schema.md#canonical-serialisation)). |
| Non-UTF-8 paths | Encoded losslessly by a documented escape and flagged by `path_encoding`. |

## Version triple

Output is stable per *(base commit, head commit, tool version, schema version)*.
`tool.rules` and `tool.packs` record the rule and grammar versions inside the
output, so a change in any of them changes the digest and is visible.

## What is verified

- Unit tests for ordering, escaping and canonical bytes.
- A functional test runs the same assessment repeatedly, from different working
  directories, and compares bytes.
- Golden files fix exact expected bytes for fixture repositories; they are marked
  `-text` in `.gitattributes` so line-ending conversion on Windows cannot alter
  them.
- Clippy `disallowed-types` in `crates/prisk-core/clippy.toml` rejects hash maps,
  hash sets and floating point in the analysis crate, and
  `scripts/tests/lints.sh` proves each rule fails on a deliberate violation.
  Clocks, threads, filesystem and process access are absent from `prisk-core` and
  `prisk-git` by design; this is verified by code review, not by a lint.
- The CI matrix runs the golden and determinism tests on Linux, macOS and Windows
  against identical fixtures and compares canonical bytes.

!!! warning "Verification status"
    Cross-platform identity is claimed only for what CI has actually executed.
    The matrix is defined in `.github/workflows/ci.yml`; until it has run on all
    three systems for a given commit, that commit has been verified on the
    systems where it ran.

## What determinism does not mean

Determinism means the same inputs give the same bytes. It does not mean the facts
are complete: the ledger states what was not analysed. A different PRisk version
may produce different bytes, which the version fields make explicit.
