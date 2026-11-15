# Backend evaluation

This page records the measurements behind the choice of `git2` for Git
access and Tree-sitter for syntax analysis. It also names what the harness
could not measure.

The temporary benchmark harness is in the repository history, not the current
build.

## Method

A fixture repository built with the system `git` CLI supplies the same history
to each backend. Its branch has a merge base older than the base tip. The
diff includes a renamed and edited file, an addition, an edit, a deletion,
and a binary file across Rust, Python, and JavaScript.

Each operation runs 50 times; the table shows the fastest wall-clock result.
That reduces some short-run noise but does not estimate typical latency.
The system `git` CLI provides the correctness comparison.

| | |
| --- | --- |
| Platform | macOS, arm64 |
| Rust | 1.94.0 |
| `git` CLI | 2.50.1 |
| Repeats | best of 50 |

## Git backends

Resolved versions: `git2` 0.21.0 (`libgit2-sys` 0.18.8, libgit2 1.9.7),
`gix` 0.89.0.

### merge-base

| Backend | Result | Best time | Agrees with `git` CLI |
| --- | --- | --- | --- |
| `git` CLI | `e1b973fd5185` | not measured | reference |
| `git2` | `e1b973fd5185` | 378 µs | yes |
| `gix` | not measured | not measured | not measured |

### Diff `merge-base..head`, rename detection enabled

| Backend | Changed paths | Renames detected | Best time |
| --- | --- | --- | --- |
| `git` CLI (`-M`) | 5 | 1 | not measured |
| `git2` | 5 | 1 | 745 µs |
| `gix` | not measured | not measured | not measured |

`git2` returned the same merge base and five changed paths as `git`,
including the rename. These microsecond figures do not predict assessment
runtime on a full pull request.

### Why gix is not measured

The crate source available to the benchmark refused dependencies needed by
`gix` 0.89, 0.70, 0.66, and 0.63. Failures involved `gix-submodule`,
`gix-validate`, and `gix` itself; testing an older version did not resolve
the constraint.

An unconditional `gix` dependency would have blocked the other measurements
because `cargo fetch` must resolve the whole dependency graph. The harness
put it behind an off-by-default `gix-backend` feature.

!!! warning "This is an environment constraint, not a judgement on gix"

    The refusal reflects one machine's crate source policy. It says nothing
    about gix's quality, and it should not by itself decide an open-source
    project's architecture. It does mean gix cannot currently be developed or
    tested against here.

### Known tradeoffs not captured by the numbers

| | `git2` | `gix` |
| --- | --- | --- |
| Implementation | Rust bindings to libgit2 (C) | Pure Rust |
| Build requirements | C compiler and `libz` at build time (vendored libgit2) | Rust toolchain only |
| Maturity for this use | Long-established, matches `git` CLI here | Actively developed; API surface shifts between releases |
| Availability here | Fetches cleanly | Blocked entirely |

`git2` needs a C toolchain; `gix` could not be obtained in this environment.
The decision is based on those constraints and `git2`'s observed correctness,
not a speed comparison between the two libraries.

## Tree-sitter

Resolved versions: `tree-sitter` 0.27.1, with grammars `tree-sitter-rust`
0.24.2, `tree-sitter-python` 0.25.0, `tree-sitter-javascript` 0.25.0.

| Grammar | Source bytes | AST nodes | Best parse time | Throughput |
| --- | --- | --- | --- | --- |
| Rust | 28 600 | 16 201 | 2.995 ms | ~9.5 MB/s |
| Python | 24 000 | 10 601 | 2.597 ms | ~9.2 MB/s |
| JavaScript | 22 600 | 12 201 | 2.494 ms | ~9.1 MB/s |

The three fixture files parsed at roughly 9 MB/s on this machine. That
measurement does not establish a worst-case parse time for hostile input or
prove the proposed 2-second per-file limit in the
[threat model](../security/threat-model.md#resource-bounds) is enforced.

Each grammar links a C parser, so the same C-toolchain requirement applies as
for `git2`.

### What Tree-sitter does not provide

Tree-sitter gives a concrete syntax tree per file. It does **not** give symbol
resolution, cross-file references, a call graph, or any semantic equivalence
between languages. Any such capability is PRisk's own work layered on top, and
must be scoped and validated separately rather than assumed.

## Licensing

All candidates are permissively licensed and compatible with PRisk's Apache-2.0
distribution.

| Crate | License |
| --- | --- |
| `git2`, `libgit2-sys` | MIT OR Apache-2.0 |
| `tree-sitter` | MIT |
| `tree-sitter-rust`, `tree-sitter-python`, `tree-sitter-javascript` | MIT |
| `gix` | MIT OR Apache-2.0 (per its published manifest; not verified locally, as the crate could not be downloaded) |

## Offline distribution

The grammar crates bundle their C sources, so the build needs no grammar
download. The benchmark binary linking `git2`, Tree-sitter, and three grammars
was 2.65 MB unstripped. The release profile strips binaries, but this
measurement is not a size guarantee for a packaged release.

## Outcome

- Tree-sitter supplies the syntax trees PRisk needs today. It does not
  resolve symbols or establish behavioral equivalence.
- `git2` agreed with the `git` CLI on this fixture and was available to build.
  Its C-toolchain requirement remains a cost. Reconsider `gix` if it becomes
  available or cross-compilation becomes difficult; the measurement harness
  remains in history.

Tree-sitter was chosen without a head-to-head Arborist comparison; that
comparison is only warranted if syntax analysis proves limiting. The
[manual](https://wearelunatic.com/prisk) explains what the current assessment
can and cannot report.
