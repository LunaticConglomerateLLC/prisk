# Determinism

**Contract** ([ADR 0003](../adr/0003-determinism-contract.md)): for the same base
and head commits (and therefore the same objects), the same PRisk version and the
same schema version, the output bytes are identical on Linux, macOS and Windows.

## How it is achieved

| Source of non-determinism | How it is excluded |
|---|---|
| Hash-map iteration order | `prisk-core` uses ordered maps and explicitly sorted vectors; facts and the ledger have a total order. |
| Floating point | No floats anywhere in the output; proportions are integer permille. |
| Time | The assessment never reads a clock. Resource limits count bytes and syntax nodes. The only wall-clock feature, the limit enforced by `--kill-after-ms` (default 120 s) from a supervising process, terminates the run with no output and exit status 4. Whether a very slow or hung input produces a document or status 4 can depend on the machine; a document, when produced, never does. |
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

## Platform assumptions

Output bytes depend on repository objects, not on the host: paths come from git
tree entries (bytes, `/`-separated), repository content is read through the
vendored libgit2, and the analysis crates perform no I/O. The assumptions that
remain, and how far each has been checked:

| Assumption | Why it matters | Status |
|---|---|---|
| Fixtures are built in memory, not on disk | Windows cannot create non-UTF-8 or symlink entries on disk; `prisk-testkit` writes them straight into the git index | by construction (`crates/prisk-testkit/src/lib.rs`) |
| Checkouts keep LF in scripts, goldens and schemas | `core.autocrlf` on a Windows runner would change bytes | `.gitattributes` (`* text=auto eol=lf`; goldens and `compat/v1` are `-text`) |
| A `git` executable is on `PATH` for one differential test and the determinism scripts | The test uses real `git diff --numstat` as the line-count oracle | provided by GitHub-hosted runners; the test fails loudly without it |
| Determinism scripts run under bash (Git Bash on Windows) | `scripts/determinism-fixture.sh` uses `/dev/null` for git configuration | CI selects `shell: bash` |
| Same output on Linux and macOS | The contract | **executed**: Linux (aarch64, Debian 12 container, rustc 1.94.1) and macOS (arm64, rustc 1.94.0) produced identical `facts.json` and a 120-changeset corpus; the full test suite passed on both |
| Same output on Windows, and across all five CI platforms | The contract | **executed on GitHub-hosted runners**: Windows (x86-64) matches Linux x86-64 and arm64 and macOS arm64 and x86-64 byte for byte on the fixture output and the 120-changeset corpus (the `compare` job of `ci`) |
| x86-64 targets | Release matrix builds `x86_64-unknown-linux-gnu`, `x86_64-apple-darwin`, `x86_64-pc-windows-msvc` | executed in CI for Linux, macOS and Windows x86-64, in the same comparison; musl and other x86-64 targets were not run |
| Vendored C builds (libgit2, tree-sitter) compile with MSVC | A build failure is loud, not silent | executed on `windows-2025` in CI |
| Memory measurement (`scripts/bench-perf.py`) | RSS is read from the platform's interface | Unix only; not part of the determinism claim |

## What determinism does not mean

Determinism means the same inputs give the same bytes. It does not mean the facts
are complete: the ledger states what was not analysed. A different PRisk version
may produce different bytes, which the version fields make explicit.
