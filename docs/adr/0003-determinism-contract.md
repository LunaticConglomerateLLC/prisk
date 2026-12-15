# 0003. Determinism contract and canonical output

- Date: 2026-12-12
- Status: accepted (2026-12-15)
- Deciders: maintainer agent

## Context

v4 produced byte-identical output on repeated runs on one machine, but: parse deadlines used `Instant::now()`
(`crates/prisk-engine/src/syntax.rs:434-451`), resource bounds were only partly enforced, libgit2 could be a
system library, the fingerprint was FNV-1a, and no test compared output across operating systems.

## Decision

1. For identical (base, head, policy, tool version, schema version) the output bytes are identical on Linux, macOS and Windows.
2. Canonical serialisation: UTF-8 JSON, sorted keys and arrays by explicit total order, integers and enums only (no floats),
   no timestamps, no host paths, no environment data. A SHA-256 digest of the canonical bytes is included in a
   separate envelope field computed over the body.
3. Resource limits are **work units** (bytes parsed, nodes visited, files processed). Exhaustion yields a deterministic
   coverage gap. Wall-clock is permitted only as an external kill switch that fails the process with no result.
4. Concurrency must not influence ordering; results are merged by sorted key.
5. Determinism is checked in CI across three operating systems on a pinned corpus. Failure blocks release.
6. The mechanism is structural: the core crate has no I/O, no clock, no threads, no hash maps and no floats (enforced by lint),
   the analysis is single-threaded in 1.0, and the git library is vendored so the diff algorithm is fixed by the lockfile.
   The schema id is `prisk-facts/1`; the digest is SHA-256 over the canonical bytes with the digest field omitted.

## Alternatives considered

- Best-effort determinism (same machine): rejected; it is the premise of the product.
- Wall-clock budgets: rejected; they make outputs depend on machine load.

## Consequences

- Detectors must be written with integer metrics; some convenient statistics are excluded.
- Toolchain and grammar versions are part of the version triple and must be pinned.
- The M1 go/no-go gate tests this ADR first.

## Revision notes (accepted 2026-12-15)

- The wall-clock kill switch of decision 3 is now always on (default 120 s, `--kill-after-ms` to change) and is enforced by a supervising
  process, because libgit2 1.9.7 can spin forever in native code. It still fails the process with no result (exit 4); it never yields a
  partial or clean document. Consequence for decision 1: for an input that takes close to the limit, whether a document or exit 4
  is produced depends on the machine. Every document that is produced is still byte-identical.
