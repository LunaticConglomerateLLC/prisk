# PRisk v1: architecture proposal

Status: **recommended, pending owner approval before build work**. Date: 2026-12-12. Product scope:
[`prisk-v1-product-definition.md`](prisk-v1-product-definition.md). Decisions are recorded in `docs/adr/` (amended in this change set).
Evidence tags: **[V]** verified in this session by running code, **[R]** pilot result, **[I]** inference.

## 1. Principles

1. **One pure core.** Everything that decides a fact is a pure function of an in-memory change model; I/O sits at the edges.
2. **Smallest structure that keeps the trust boundary visible.** Three crates, not eight. Modules inside a crate are free; crates are
   only for boundaries that carry a guarantee.
3. **Determinism is structural, not tested-in.** No floats, no wall clock, no hash-map iteration order, no thread-dependent merge in the
   core, so the test is a confirmation rather than the mechanism.
4. **Every exit from the happy path is data.** A bound, a skip or a failure becomes a ledger entry, never an empty result.
5. **Nothing from the analysed repository is ever interpreted as an instruction.**

## 2. Components

```
            ┌────────────────────────── prisk-cli (binary `prisk`) ───────────────────────────┐
 argv ─────▶│ arg parsing · exit-code contract · text renderer · kill switch (wall clock)      │
            └───────────────┬───────────────────────────────────────────────┬──────────────────┘
                            │ RevisionSpec                                   │ Facts (canonical bytes)
                            ▼                                                │
            ┌──────── prisk-git ─────────┐                        ┌──────── prisk-core ────────────────────────┐
            │ git2 (vendored libgit2)    │  ChangeSet             │ model · roles · detectors · packs ·       │
            │ read-only object access,   │───────────────────────▶│ budgets · ledger · canonical writer ·     │
            │ merge-base, tree diff,     │  (paths, status,       │ digest · schema types                      │
            │ rename, blob reads         │   blobs as bytes)      │ no I/O, no clock, no git, `forbid(unsafe)` │
            └────────────────────────────┘                        └────────────────────────────────────────────┘
```

| Crate | Responsibility | Depends on | Must not |
|---|---|---|---|
| `prisk-core` | `ChangeSet` model, role table, inventory, manifest, execution-surface, definitions and test-weakening detectors, analyzer packs, work-unit budgets, ledger, canonical JSON writer, SHA-256 digest, schema types | `serde` only for the schema types, `sha2`, `tree-sitter` and the three grammar crates | read a file, spawn a process, read the clock, use threads, depend on `git2` |
| `prisk-git` | Turn `(repo path, base, head)` into a `ChangeSet`: resolve revisions, merge base, tree-to-tree diff, rename detection with fixed similarity, blob bytes with size caps, submodule and symlink classification, missing-object reporting | `git2` (`vendored-libgit2`, default features off) | check out, run hooks or filters, spawn `git`, follow symlinks, write anywhere |
| `prisk-cli` | `prisk facts`, `prisk schema`, `prisk detectors`; exit-code contract; text renderer over the JSON; wall-clock kill switch; the only place that prints | `prisk-core`, `prisk-git`, `clap` | contain detector logic, parse repository content |

Not crates: a pack framework (a module `prisk-core::pack`), a renderer (a module in the CLI, and consumes only the canonical JSON
value), an `xtask` (mise tasks suffice and the extra crate adds a build graph), an MCP crate (post-1.0).

### Why not the alternatives

| Alternative | Why not |
|---|---|
| Eight crates (v4 style) | Boundaries that carry no guarantee; v4's engine crate mixed git, parsing and output, and the split did not stop the determinism defects |
| Single crate | Loses the machine-checkable boundary "the core cannot touch the filesystem or the clock", which is the strongest cheap determinism guarantee |
| `gix` instead of `git2` | No spike was needed to decide: `git2` is a known quantity, builds in 17 s and 1.3 MB with the vendored feature [V]; revisit only if a requirement (blobless support, pure-Rust build) blocks |
| Shelling out to `git` | Violates ADR 0004 (an untrusted repository's config, filters and hooks are in scope for the process) |
| Python or Node for glue | Second language and trust surface; v4's publisher is the cautionary example |

## 3. Data flow

1. `prisk-cli` parses arguments into `RevisionSpec { repo, base, head, limits }` and starts the kill-switch timer.
2. `prisk-git` opens the repository **read-only**, resolves both revisions to full object ids, computes `merge_base(base, head)` and
   the tree diff `merge_base..head` with rename detection at a fixed similarity threshold. It returns a `ChangeSet`:
   an ordered list of `FileChange { path, old_path, status, mode_base, mode_head, blob_base, blob_head }` where blobs are
   `Content(bytes) | TooLarge(size) | Missing(oid) | Binary`. Reading is capped at a byte limit per blob and per run; breaching a cap
   produces `TooLarge`, not a failure. Missing objects become `Missing`, because libgit2 cannot fetch from a promisor remote [V].
3. `prisk-core::analyse(ChangeSet, Limits)`:
   1. classify every file (role table, language by extension) → inventory;
   2. run language-agnostic detectors (manifest, execution surface) on paths and, for dependency formats, on blobs;
   3. for files with a pack, parse base and head with tree-sitter under a node-count and byte budget, then run definitions and
      test-weakening;
   4. assemble the ledger so every input path has exactly one disposition;
   5. sort facts and ledger by their total orders; build the `Facts` value.
4. The canonical writer serialises `Facts` (excluding `digest`), computes SHA-256, inserts `digest`, and returns bytes.
5. `prisk-cli` writes bytes to stdout (or the text renderer reads the same value) and picks the exit code.

## 4. Determinism mechanics

| Source of nondeterminism | Mechanism that removes it |
|---|---|
| Parse deadlines (`Instant::now()` in v4 `syntax.rs:434-451`) | Work-unit budgets: bytes, tree-sitter node visits, facts emitted. Exhaustion yields `budget_exhausted` ledger gap. Wall clock only in `prisk-cli` as a kill switch that writes nothing |
| Hash-map iteration | `BTreeMap`/sorted `Vec` in `prisk-core`; a clippy `disallowed-types` rule forbids `HashMap`/`HashSet` there |
| Floating point | No `f32`/`f64` in the output types; production share is integer permille; `disallowed-types` forbids floats in `prisk-core` |
| Concurrency | Single-threaded in 1.0 (p95 target of 2 s on 20k lines leaves room, to be measured); if parallelism is added, results are merged by sorted key |
| libgit2 version drift | `vendored-libgit2` pins the library through `Cargo.lock` [V] |
| Rename heuristics | Fixed similarity and rename limit passed explicitly, recorded in `input.diff` |
| Platform paths and line endings | Paths are repository-relative byte strings, serialised as UTF-8 when valid, otherwise as a ledger entry with `path_encoding: invalid` and escaped form; no CRLF normalisation of content |
| Tool/grammar versions | Version triple in `tool` (tool, rules, packs); grammar crates pinned exactly |
| Hashing | SHA-256 of canonical bytes (replaces v4 FNV-1a) |

Acceptance: A1 (three-OS identical hashes, three runs) is the check; the structure above is the mechanism.

## 5. Language-agnostic by default

Roles, line counts, manifests, execution surface, rename status and the ledger need no parser. Analysis in a language is an
**optional capability** of a pack:

```rust
pub trait Pack {
    fn id(&self) -> &'static str;               // "typescript", "javascript", "python"
    fn version(&self) -> u32;
    fn matches(&self, path: &str) -> bool;
    fn definitions(&self, src: &[u8], budget: &mut Budget) -> Result<Vec<Definition>, PackError>;
    fn test_markers(&self, src: &[u8], budget: &mut Budget) -> Result<Vec<TestMarker>, PackError>;
}
```

A file with no matching pack keeps all language-agnostic facts and gets `disposition: unsupported_language`. A parse error or budget
breach inside a pack becomes `parse_error` or `budget_exhausted`, with language-agnostic facts retained. Adding a language is a data
and query task plus fixtures; there is no registry of plugins and no runtime loading (ADR 0004). Packs are compiled in and registered in
one static table, ordered by id.

## 6. Trust boundary, in one place

| Threat | Control | Test |
|---|---|---|
| Hooks, filters, textconv, `core.fsmonitor`, includes | Never invoked: object database only, in-process, no config-driven programs | Canary-file fixtures |
| Symlink escape, path traversal | Trees are read as objects; nothing is written to or resolved on disk; symlinks recorded as such | Hostile fixtures |
| Decompression bomb, huge blob, pathological nesting | Per-blob and per-run byte caps, node budget, depth limit in pack walkers | Bomb and nesting corpus; fuzz smoke |
| Prompt injection in paths, identifiers | Output has no free-text from the repo except identifiers in schema-marked `untrusted` positions; renderer escapes control characters | Golden renderer outputs |
| Malicious configuration | No configuration is read in 1.0 | None needed; stated in the contract |
| Supply chain of PRisk itself | SHA-pinned actions, `cargo deny`, tag ruleset, attestations | CI gates |
| Process abuse (no network) | The core and git crate have no network code; `git2` is built without the `https`/`ssh` features | `cargo tree` check in CI |

## 7. Performance and resources

Targets (A7): p95 at most 2 s and RSS at most 512 MiB for 500 files and 20,000 changed lines on the reference runner. Basis **[I]**: the
pilot median PR is 2 files and 34.5 lines [R]; p99 is 54 files and 2,750 lines, so the target is far above typical use and the budgets
(not time) protect the tail. Parsing is the cost centre; tree-sitter parses on the order of megabytes per second, and only files with packs
are parsed. Measure first (`performance-tuning`); no optimisation before the benchmark gate shows a miss.

## 8. Quality architecture

| Layer | Tests |
|---|---|
| `prisk-core` | Unit, property (total accounting, ordering independence, integers only) and golden tests; no I/O so tests are fast and need no fixtures on disk |
| `prisk-git` | Integration tests against fixture repositories built by a deterministic builder (fixed author, dates, config) |
| `prisk-cli` | Functional tests spawn the built binary over fixture repositories and assert stdout, stderr, exit code and schema validity |
| Cross-cutting | Cross-OS determinism job; hostile-repository suite; fuzz targets in CI smoke runs; differential oracle against `git diff --numstat` |

Coverage is measured over the whole workspace including subprocess runs of the binary so that CLI-only code counts, with the strict gate
in `v1-AGENTS.md`. Engineering gates and TDD discipline are unchanged from `v1-AGENTS.md` and issues F-01 to F-11.

## 9. Distribution

Prebuilt binaries for Linux (x86_64, aarch64, musl), macOS (aarch64, x86_64) and Windows (x86_64) on GitHub Releases, each with a
checksum file and a build-provenance attestation. The GitHub Action downloads the binary for the runner, verifies checksum and attestation,
then runs it; it never builds from source and has no network access after the download. **No crates.io publication under `prisk`** (crates
2.0.0 to 4.0.0 exist there, and a 1.x line would never be selected by default) [V]. Installing from source with `cargo install --git ... --tag`
remains possible.

## 10. What this architecture deliberately postpones

MCP server (post-1.0, gated by trial feedback), multi-threading, an `order` field, additional packs, report ingestion, a configuration file,
a library API stability promise (the library crates are `publish = false` at 1.0; only the CLI and the schema are the public contract).

## 11. ADR changes implied

| ADR | Change |
|---|---|
| 0001 | Identity: name stays **PRisk**; repository reinitialised in place (no commits existed); no crates.io publication under `prisk`; supersede the `changefacts` working name |
| 0002 | Add the pilot evidence; ordering is closed for 1.0 (DB-2 resolved), reopened only through the study gate |
| 0003 | Add mechanism table (no maps, no floats, single thread); name `prisk-facts/1` |
| 0004 | No configuration read in 1.0; no network crates in the dependency tree |
| 0005 | `git2` + vendored decided; `gix` spike removed; missing-object finding; three-crate layout |
| 0006 | Packs at 1.0 are TS/TSX, JS and Python; ABI facts; pack interface |
| 0007 | Two tiers: factual detectors need correctness evidence (fixtures, oracle, natural-precision audit); predictive, ranking or utility claims need a pre-registered sealed study. Drop the mutation corpus and the prevalence cap |
| 0008 | CLI and schema primary; no MCP or compact format at 1.0; schema id `prisk-facts/1`; no crates.io |
| 0009 | Schema id and public-contract list updated; library crates not public at 1.0 |
