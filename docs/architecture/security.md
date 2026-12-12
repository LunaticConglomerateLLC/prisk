# Security model

PRisk analyses repositories that may be hostile: the change under review can be
written by an attacker. The model is in
[ADR 0004](../adr/0004-trust-model-and-execution-boundary.md); this page states
what is implemented.

## Trust boundary

```text
untrusted:  everything inside the repository (paths, blobs, commit metadata)
trusted:    the prisk binary, its pinned dependencies, the invoking command line
```

## The five invariants

1. **Repository content is data, never instructions.** Strings that originate in
   the repository are escaped when rendered for a terminal (control and invisible
   characters, such as bidirectional overrides, are written as escapes). JSON
   output is escaped by the canonical writer.
2. **The change under review is never executed.** PRisk does not build, test, run
   hooks, filters, textconv or any script, and does not spawn a `git` process. It
   reads objects through the vendored libgit2 library.
3. **Absence of analysis is never absence of risk.** Every skip, size or budget
   breach, parse failure, missing object, submodule and symlink is a ledger gap
   ([coverage ledger](../reference/coverage-ledger.md)). Every changed path appears
   exactly once; a run that cannot guarantee that fails rather than emitting a
   partial result.
4. **Policy comes from the protected base only.** Version 1 reads no policy or
   configuration files at all, so a candidate branch cannot weaken analysis.
5. **No unsafe code, no panics as flow control.** `unsafe_code` is forbidden in
   the workspace; `unwrap`, `expect`, `panic!`, `todo!` and indexing are denied by
   lint outside tests.

## Network and filesystem

- No network access: no HTTP client dependency exists, and
  `scripts/check-no-network-features.sh` fails the build if a dependency enables
  network features.
- No filesystem writes. The only reads are the repository's Git objects.
- Paths from the repository are never joined to a filesystem path or opened;
  they are only strings in the output, so path traversal has nothing to act on.

## Resource bounds

Every unbounded dimension has a limit: file size, total bytes, syntax-tree nodes
visited, facts and changed paths ([limits](../reference/coverage-ledger.md#limits)).
Tree-sitter traversal is iterative, and a test feeds a 40,000-level nested
expression to confirm that pathological nesting becomes a gap rather than a
crash. `--kill-after-ms` provides a hard wall-clock stop for callers.

## Supply chain

- Dependencies are locked (`Cargo.lock`) and checked with `cargo deny` for
  advisories, licences and sources.
- GitHub Actions are pinned by full commit SHA, and workflows are linted with
  `actionlint` and `zizmor` (`scripts/check-workflows.sh`).
- Release workflows run only on manual dispatch and publish through protected
  environments.

## Reporting a vulnerability

Report privately as described in
[`SECURITY.md`](https://github.com/LunaticConglomerateLLC/prisk/blob/main/SECURITY.md).

## Residual risks

- libgit2 and the tree-sitter grammars are C code that parse untrusted input;
  memory-safety bugs in them are possible. Limits and the absence of any
  network or write access bound the impact.
- Output strings from the repository are untrusted data for *consumers*. A
  consumer that feeds them to a shell, a prompt or a template is responsible for
  treating them as data.
