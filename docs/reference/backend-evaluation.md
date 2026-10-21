# Backend evaluation

PRisk's Git backend and syntax foundation were chosen by measurement rather
than assumption. This page records what was measured, what could not be
measured, and what follows from it.

The benchmark harness that produced these numbers was deliberately temporary
and is removed once this page exists; it remains in the repository history.

## Method

A fixture repository is built with the system `git` CLI, so every backend is
measured against identical history. The fixture contains a non-trivial
scenario: a branch whose merge base is a real ancestor rather than the base
head, with a rename plus content change, an added file, an edited file, a
deletion, and a binary file, across Rust, Python and JavaScript.

Each operation is repeated and the best (minimum) wall-clock time is reported,
which is the standard way to reduce noise for short operations. Correctness is
checked by comparing each backend's answer against the `git` CLI.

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
| `git` CLI | `e1b973fd5185` | — | — |
| `git2` | `e1b973fd5185` | 378 µs | yes |
| `gix` | not measured | — | — |

### Diff `merge-base..head`, rename detection enabled

| Backend | Changed paths | Renames detected | Best time |
| --- | --- | --- | --- |
| `git` CLI (`-M`) | 5 | 1 | — |
| `git2` | 5 | 1 | 745 µs |
| `gix` | not measured | — | — |

`git2` agreed with the `git` CLI on both the merge base and the full changed-path
set including rename detection. For the fixture's size the absolute times are
irrelevant to tool-level performance; what matters is that the answers match.

### Why gix is not measured

Every `gix-*` crate is refused by the crate source available on the development
machine. This is not a version-specific problem: `gix` 0.89, 0.70, 0.66 and
0.63 each fail on a different refused transitive crate (`gix-submodule`,
`gix-validate`, and `gix`'s own crate respectively), so pinning an older line
does not work around it.

Because `cargo fetch` is all-or-nothing, an unconditional `gix` dependency also
blocked the `git2` and Tree-sitter measurements. The harness therefore puts
`gix` behind an off-by-default `gix-backend` feature, which is what made the
rest of this page possible.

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

The C toolchain requirement is the main argument against `git2` for an
offline-first, easily-cross-compiled tool. Availability is the argument against
`gix`. These pull in opposite directions and the decision below is made on
that basis, not on performance — nothing measured here separates them on speed.

## Tree-sitter

Resolved versions: `tree-sitter` 0.27.1, with grammars `tree-sitter-rust`
0.24.2, `tree-sitter-python` 0.25.0, `tree-sitter-javascript` 0.25.0.

| Grammar | Source bytes | AST nodes | Best parse time | Throughput |
| --- | --- | --- | --- | --- |
| Rust | 28 600 | 16 201 | 2.995 ms | ~9.5 MB/s |
| Python | 24 000 | 10 601 | 2.597 ms | ~9.2 MB/s |
| JavaScript | 22 600 | 12 201 | 2.494 ms | ~9.1 MB/s |

Throughput is consistent across the three grammars at roughly 9 MB/s on this
hardware. Against the 2-second per-file parse bound in the
[threat model](../security/threat-model.md), that leaves ample headroom for the
5 MiB file-size bound: a worst-case 5 MiB file parses in well under a second on
this machine, so the parse-time bound protects against pathological input
rather than merely large input, which is what it is for.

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

Grammars are ordinary crates and vendor their C sources, so they bundle offline
with no build-time fetching. A benchmark binary linking `git2`, `tree-sitter`
and three grammars is **2.65 MB** unstripped; the product's release profile
enables `strip`, so the shipped figure is lower. Either way it is an acceptable
baseline for a distributed CLI. The product will not necessarily
link every grammar unconditionally; per-language gating is a later decision.

## Outcome

- **Tree-sitter is confirmed** as the syntax foundation, with the explicit
  caveat that it supplies syntax only. Parse throughput and licensing are both
  comfortable.
- **The Git backend decision is `git2`**, on availability and on demonstrated
  agreement with the `git` CLI, accepting the C-toolchain build requirement.
  This is revisited if gix becomes obtainable, since gix's pure-Rust build is
  genuinely preferable for cross-compilation; the measurement harness is
  recoverable from history for that purpose.

Both outcomes are accepted decisions. The evidence above is what they rest on,
and the revisit triggers are recorded with them: the Tree-sitter adoption is
non-comparative and is re-examined only if syntax analysis proves limiting in
practice, and the git2 choice is re-examined if gix becomes obtainable or if
cross-compilation friction becomes a real cost.
