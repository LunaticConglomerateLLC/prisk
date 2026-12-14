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

1. **Repository content is data, never instructions.** Four guarantees, each
   with a test (see [trust guarantees](#trust-guarantees)):
   the document lists every location that can hold repository text in its
   `untrusted` member and the schema marks the same properties
   `x-prisk-untrusted`; the text view quotes those strings and writes control and
   invisible characters, such as bidirectional overrides, as escapes; diagnostics
   written to standard error escape and bound any repository or revision text
   they quote; and nothing read from the repository selects, configures or
   launches anything.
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

## Trust guarantees

The guarantees ADR 0004 and invariant 1 require, and where each is enforced.

| # | Guarantee | Enforced by | Test |
|---|---|---|---|
| T1 | Every location in the JSON document that can hold repository text is declared in `untrusted`, and no repository text appears anywhere else (`facts[].id` is derived from the path and subject, so it is declared too). | `UNTRUSTED_FIELDS` in `crates/prisk-core/src/document.rs` | `repository_text_appears_only_in_fields_the_document_declares_untrusted` and `every_declared_untrusted_field_is_exercised_and_no_entry_is_dead` (core), `real_output_confines_repository_text_to_the_declared_fields` (binary) |
| T2 | The schema carries the same declaration as an annotation. | `x-prisk-untrusted` in `schema/prisk-facts-1.schema.json` | `the_schema_marks_exactly_the_fields_the_document_declares_untrusted` |
| T3 | The text view shows repository text only inside quotes, with control, invisible and direction-changing characters escaped. | `prisk_core::text::untrusted` | `the_text_view_shows_repository_text_only_quoted_and_escaped`, `quotes_and_escapes_control_and_direction_characters` |
| T4 | Diagnostics never echo raw repository or revision text: it is escaped and cut at 200 characters. | `prisk_core::text::untrusted_bounded`, `GitError::Library` | `diagnostics_never_echo_raw_repository_or_revision_text`, `diagnostics_escape_revision_text` |
| T5 | Nothing is executed: no subprocess can be spawned in the workspace, and repository configuration, attributes and hooks do nothing. | `clippy.toml` disallows `std::process::Command`; libgit2 reads objects only | `cargo clippy` gate; `repository_configuration_and_attributes_cannot_run_code` |
| T6 | Candidate-side configuration files (`prisk.toml`, `.priskignore`, `.gitattributes` and similar) change nothing about how other files are analysed; v1 reads no configuration. | No code path reads configuration; `std::env::var` is also disallowed | `candidate_side_configuration_cannot_change_the_analysis_of_other_files` |

What is **not** guaranteed: the marker identifies untrusted text but cannot
stop a consumer from obeying it. A consumer that places these strings into a
prompt, shell command or template must keep them delimited as data. A string
that is not in `untrusted` is produced by PRisk itself (enumerations, counts,
object ids, versions).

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
