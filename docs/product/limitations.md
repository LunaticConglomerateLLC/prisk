# Limitations and non-goals

## Non-goals

PRisk does not and will not, in version 1:

- compute a composite risk score or review-priority ranking;
- predict defects or give a merge-readiness verdict;
- generate review prose or detect AI authorship;
- provide a hosted service or dashboard;
- use the network during assessment;
- read configuration files that change analysis;
- ingest SARIF, LCOV or JUnit reports;
- ship an MCP server or a published Rust library crate.

## Known limitations

- **Language coverage.** Definition and test-weakening facts exist only for
  TypeScript, TSX, JavaScript, JSX, `.mjs`, `.cjs` and Python. Other languages,
  including Rust, Go and Java, are inventoried; their files appear as
  `unsupported_language` gaps. Further packs are *planned*, not available.
- **Manifest depth.** Dependency changes are extracted from `package.json`,
  `pyproject.toml` and pip requirements files (`requirements*.txt`, `requirements*.in`, and `.txt` or `.in` files under a `requirements*/` directory). Other manifests (for example
  `Cargo.toml`, `go.mod`) produce path-level facts only. Lockfile *contents* are
  never parsed; PRisk reports that a lockfile changed, not what changed in it.
- **Line attribution for markers.** A skip or focus marker gets a source span
  only when the file had none before; otherwise a new occurrence cannot be
  attributed reliably.
- **Syntactic, not semantic.** Definitions are compared by their syntax. Renaming
  a callee, changing behaviour through configuration or editing generated code
  is invisible to the detectors.
- **Heuristic classification.** Roles and languages come from paths and
  extensions ([classification](../reference/facts.md#roles)). A test helper in
  an unconventional location is classified as code. On a frozen holdout
  sample role agreement with an independent model reader was 95.0 % (94.0 %
  before the latest rule revision; interval 91.9 to 96.9 %; see
  [study 002](../research/study-002-product-audits.md)).
- **Copies are compared with their source.** When Git detects a copy, facts
  describe the difference from the copy's source, so a definition missing from
  the copy is reported as removed although the file is new.
- **Unrecognised languages in excluded roles.** A source file whose extension is not in the language table (for example `.lua`) or an extensionless script is classified by path only. Under a vendored, generated or documentation directory it is `inventory_only`, not a gap. Known source languages in those roles are reported as `role_excluded` gaps.
- **Top-level definitions only.** JavaScript and TypeScript definitions are collected from top-level declarations; nested functions, module-level statements and `module.exports` assignments produce no facts although the file is `analysed`.
- **Lockfile governance is partial.** `manifest_changed_lockfile_unchanged` is raised only when the head tree holds a lockfile that governs the changed manifest. Node workspace membership is evaluated from `pnpm-workspace.yaml` and `package.json` `workspaces` (block lists, `*`, `?`, `**`, `!`); Cargo and uv/Poetry workspaces are not, so an ancestor lockfile there yields `governance: unverified`. The lookup is by exact, case-sensitive file name, uses the head tree only, and is skipped for manifest paths that are not valid UTF-8, so a repository with only unusual lockfile names or non-UTF-8 paths produces no pairing fact. A lockfile that changed in the same change anywhere above a manifest satisfies the pairing without checking membership.
- **Export surface is not resolved.** Export facts are per file and syntactic. An `export * from './x'` (or a non-literal Python `__all__`) is recorded as a wildcard whose names are unknown, so name changes next to a wildcard are reported as `export_declaration_added`/`export_declaration_removed` rather than as public-surface changes, and the wildcard itself as `export_wildcard_added`/`export_wildcard_removed`. This replaced an earlier rule that reported 5 false `export_added` firings out of 20 sampled, all from one commit that replaced `export *` by the same names written out ([study 002](../research/study-002-product-audits.md), section 2c). A name that moves between files, or is re-exported through a barrel file in another directory, still appears as an addition in one file and a removal in another; `export =` and `module.exports` are not read.
- **Grammar gaps.** The TypeScript grammar PRisk uses (`tree-sitter-typescript` 0.23.2, the latest official release) does not accept variance modifiers on type parameters (`interface X<out T>`). A file that uses them is reported as a `parse_error` gap and yields no definition facts. In an external trial 22 of the last 50 commits of a large TypeScript library were affected (see [study 003](../research/study-003-external-trial.md)). Line counts for such a file are known but it is counted as unknown in the production-code share.
- **Directory names decide roles.** A source tree below a directory named `docs` (for example a documentation site written in TSX) is classified `docs` and reported as `role_excluded`, not analysed.
- **Counts, not intent.** Test-weakening counts assertion calls. Merging several assertions into one reports a removal although the test checks the same things.
- **Complete objects required.** The Git backend needs the commit objects for
  both revisions. In a shallow clone, missing blobs are reported as
  `object_unavailable` gaps rather than guessed.
- **Fixed limits.** File size, total bytes, parser work, fact count and path
  count are bounded; exceeding a bound yields a gap (see
  [coverage ledger](../reference/coverage-ledger.md)). The parsers are
  robustness-tested, not proven safe; see [fuzzing](../architecture/fuzzing.md).
- **Wall-clock limit, not a gap.** A run is stopped after two minutes by default
  (`--kill-after-ms`) and then produces no document and exits with status 4. This
  bounds a hang in the vendored libgit2 1.9.7 on a malformed object database (see
  [fuzzing](../architecture/fuzzing.md#a-hang-in-the-pinned-libgit2)); it is also
  the one way the same input can give a document on one machine and no document
  on another. The tool starts a copy of itself to enforce it.
- **No judgement.** Facts are not findings of defects. The
  [research](../research/index.md) explicitly does not establish that any fact
  predicts defects or improves review outcomes.
