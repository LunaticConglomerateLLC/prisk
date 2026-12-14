# 0005. Rust implementation, pinned git backend, three-crate layout

- Date: 2026-12-12
- Status: proposed
- Deciders: maintainer agent

## Context

The product needs a single static, fast, memory-safe binary that parses hostile input in-process, runs tree-sitter natively,
and ships as a prebuilt artifact. v4 used Rust with `git2` configured `default-features = false`, which can link a system libgit2 when
discoverable, so the libgit2 version (and therefore diff behaviour) was not pinned.

## Decision

- Implementation language: Rust, chosen on structural grounds above, not on prior investment.
- Git backend: **`git2` with `vendored-libgit2`**, default features off (no https/ssh). Verified: `git2` 0.21.0 builds in about 17 s
  to a 1.3 MB binary with libgit2 1.9.7 fixed by the lockfile. No comparison spike with `gix` is scheduled; it is revisited only if
  a requirement (pure-Rust build, partial-clone support) blocks `git2`.
- **Full objects are required.** libgit2 cannot read blobs missing from a blobless (promisor) clone (`object not found - cannot read
  header`), unlike the `git` CLI. A missing object is reported as an acquisition error and an `object_unavailable` ledger gap, never as
  an empty or partial diff.
- No `git` subprocess against untrusted repositories; no hooks, filters or textconv.
- Layout: three crates. `prisk-core` (pure: model, detectors, packs, budgets, ledger, canonical writer; no I/O, no clock, no threads),
  `prisk-git` (acquisition through `git2`) and `prisk-cli` (binary, renderer, kill switch). See `planning/architecture-proposal.md`.

## Alternatives considered

- Go or TypeScript: weaker tree-sitter ergonomics and no single-binary memory-safe parsing guarantee comparable to Rust.
- System libgit2: rejected, version drift breaks the determinism contract.
- `gix`: not rejected on merit; deferred because no requirement blocks `git2`.
- Many small crates (v4 style): boundaries that carry no guarantee.

## Consequences

- Vendored C code is compiled from source; build time and the C supply chain are accepted costs.
- Shallow, partial or blobless clones need `git fetch` (or a full clone) before analysis; documented in the CLI reference.

## Revision notes (proposed, not accepted)

- **Crate count.** Three product crates plus a test-only fixture crate, `prisk-testkit` (fixtures built through libgit2 plumbing,
  no `git` executable; a dev-dependency of `prisk-cli` and `prisk-git`; `publish = false`). The 1.3 MB figure above measured the
  git backend alone; a release `prisk` binary with the tree-sitter grammars and the CLI measured 5.65 MB. Neither is a size budget.
- **A defect in the pinned libgit2.** libgit2 1.9.7 (`libgit2-sys 0.18.8+1.9.7`) never returns when it reads a loose object whose
  zlib stream ends early (libgit2/libgit2#7342, fixed on its main branch by #7346; the only release containing the fix is
  2.0.0-rc.1). The effect on PRisk is a hang, never a wrong or clean result, and it needs an object database that is hostile on
  disk. It is documented, with the options (accept, add a wall-clock watchdog that reports a coverage gap, or adopt a fixed
  libgit2), in [fuzzing](../architecture/fuzzing.md#a-hang-in-the-pinned-libgit2). The choice is the maintainer's; it is not made here.
