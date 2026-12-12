# Architecture overview

PRisk is a Rust workspace of four crates. The decisions behind the layout are
recorded in [ADR 0005](../adr/0005-rust-and-git-backend.md) and
[ADR 0006](../adr/0006-language-analyzer-packs.md).

```text
git repository ──▶ prisk-git ──▶ ChangeSet ──▶ prisk-core ──▶ FactsDocument ──▶ prisk-cli ──▶ stdout
 (untrusted)       acquire       (plain data)   assess        canonical JSON     render/exit
```

| Crate | Responsibility | Performs I/O? |
|---|---|:-:|
| `prisk-git` | Opens the repository with libgit2 (vendored), validates references, computes the merge base and diff, reads blobs under a size limit and returns a plain `ChangeSet`. | Reads repository objects only |
| `prisk-core` | Classifies paths, runs detectors and the tree-sitter packs, builds the ledger and facts, serialises canonically and computes the digest. | **No** |
| `prisk-cli` | Parses arguments, calls the two crates, renders text, maps outcomes to exit codes. | stdout, stderr |
| `prisk-testkit` | Builds deterministic fixture repositories for tests. | Tests only |

The library crates are `publish = false`; the only public interface is the CLI and
the JSON schema.

## Data flow

1. **Acquire.** `prisk-git` resolves `--base` and `--head` to commits, finds the
   merge base, diffs its tree against the head tree with rename and copy
   detection, and loads the old and new blob of every changed path. Blobs larger
   than the per-file limit are not read; submodules and symlinks are not
   followed; missing objects are recorded, not guessed.
2. **Assess.** `prisk-core` sorts files by path and, for each, assigns a role and
   language, then runs the detectors that apply: path facts (manifest, lockfile,
   execution surface), manifest parsing, and syntax analysis for supported
   languages. Per-run budgets are charged as work is done. Lockfile/manifest
   pairing is computed across the whole changeset.
3. **Finalise.** Facts are totally ordered and assigned ids; the ledger and
   summary are built; the digest is computed.
4. **Render.** `prisk-cli` writes canonical JSON, or a text view derived only from
   the JSON document.

## Detectors and rules versions

Each detector has a version constant (`tool.rules`). Language packs report the
grammar crate versions they were built from (`tool.packs`), and a test keeps these
equal to `Cargo.lock`. Any change to what a detector reports for the same input
bumps its version and is recorded in the changelog.

## Language packs

A pack turns source bytes into definitions (kind, name, signature hash, body
hash, span) and test signals (assertion, weak-expectation and marker counts) with
tree-sitter. Packs are compiled in; there is no plugin loading. Adding a language
means adding a grammar dependency and a pack with tests, and is a minor release.
The current packs are TypeScript/TSX, JavaScript/JSX and Python.

## Compatibility policy

The public contract is the documented CLI (commands, flags, defaults, exit codes,
formats), the JSON output and its schema (field names, fact kinds, enum values,
detector identifiers), and the determinism guarantee. Nothing else is public
([ADR 0009](../adr/0009-compatibility-contract-and-versioning.md), currently
`proposed`).

- PRisk follows [Semantic Versioning 2.0.0](https://semver.org/). Breaking
  changes to the contract raise the major version; additive changes raise the
  minor version; corrections to match documented behaviour raise the patch
  version. Before 1.0.0 a breaking change raises the minor version.
- The JSON schema has its own major (`prisk-facts/1`). An incompatible schema
  change raises both majors together.
- Output bytes may differ between tool versions but never for a fixed base, head,
  tool version and schema version.
- Compatibility is enforced by frozen baselines (schema, CLI help, golden
  outputs) compared in CI; they are re-frozen only by the release process.
- Fact kinds and detector identifiers are permanent names. Removal is preceded by
  at least one minor release of deprecation.

## Testing methodology

| Layer | What it proves | Where |
|---|---|---|
| Unit | Each rule, parser and edge case; written test-first | `crates/*/src/**/tests.rs` |
| Integration | Real libgit2 against fixture repositories: renames, deletions, merge bases, non-UTF-8 paths, missing objects | `crates/prisk-git/tests` |
| Functional | The built `prisk` binary: stdout, stderr, exit codes, schema validity, digest, golden bytes, adversarial inputs | `crates/prisk-cli/tests` |
| Golden | Byte-exact expected output for fixture repositories | `crates/prisk-cli/tests/golden` |
| Determinism | Identical bytes across runs, and across operating systems in CI | functional tests + CI matrix |
| Documentation | Docs build strictly; the example script runs and matches | `scripts/check-docs.sh` |

Production-code line coverage must stay strictly above 85% (enforced by
`scripts/check-coverage.sh`; exactly 85% fails). The common entry point is
`mise run check`, which CI also runs.

## Contributing

The engineering rules are in
[`AGENTS.md`](https://github.com/LunaticConglomerateLLC/prisk/blob/main/AGENTS.md)
and the short guide in
[`CONTRIBUTING.md`](https://github.com/LunaticConglomerateLLC/prisk/blob/main/CONTRIBUTING.md).
Work starts from a GitHub issue; tests come first; commits follow Conventional
Commits; user-visible changes update these docs in the same change; vulnerabilities are
reported privately per
[`SECURITY.md`](https://github.com/LunaticConglomerateLLC/prisk/blob/main/SECURITY.md).
