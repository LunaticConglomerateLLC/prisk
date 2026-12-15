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
   reads objects through the vendored libgit2 library. The one process it starts
   is a copy of itself, as a [watchdog](#resource-bounds).
3. **Absence of analysis is never absence of risk.** Every skip, size or budget
   breach, parse failure, missing object, submodule and symlink is a ledger gap
   ([coverage ledger](../reference/coverage-ledger.md)). Every changed path appears
   exactly once; a run that cannot guarantee that fails rather than emitting a
   partial result.
4. **Policy comes from the protected base only.** Version 1 reads no policy or
   configuration files at all, so a candidate branch cannot weaken analysis.
5. **No unsafe code, no panics as flow control.** `unsafe_code` is forbidden in
   the workspace; `unwrap`, `expect`, `panic!`, `todo!` and indexing are denied by
   lint outside tests. Parsers of repository content are exercised with
   bounded robustness tests and fuzz targets ([fuzzing](fuzzing.md)); a clean
   run is evidence about the inputs tried, not a proof.

## Trust guarantees

The guarantees ADR 0004 and invariant 1 require, and where each is enforced.

| # | Guarantee | Enforced by | Test |
|---|---|---|---|
| T1 | Every location in the JSON document that can hold repository text is declared in `untrusted`, and no repository text appears anywhere else (`facts[].id` is derived from the path and subject, so it is declared too). | `UNTRUSTED_FIELDS` in `crates/prisk-core/src/document.rs` | `repository_text_appears_only_in_fields_the_document_declares_untrusted` and `every_declared_untrusted_field_is_exercised_and_no_entry_is_dead` (core), `real_output_confines_repository_text_to_the_declared_fields` (binary) |
| T2 | The schema carries the same declaration as an annotation. | `x-prisk-untrusted` in `schema/prisk-facts-1.schema.json` | `the_schema_marks_exactly_the_fields_the_document_declares_untrusted` |
| T3 | The text view shows repository text only inside quotes, with control, invisible and direction-changing characters escaped. | `prisk_core::text::untrusted` | `the_text_view_shows_repository_text_only_quoted_and_escaped`, `quotes_and_escapes_control_and_direction_characters` |
| T4 | Diagnostics never echo raw repository or revision text: it is escaped and cut at 200 characters. | `prisk_core::text::untrusted_bounded`, `GitError::Library` | `diagnostics_never_echo_raw_repository_or_revision_text`, `diagnostics_escape_revision_text` |
| T5 | Nothing from the repository is executed: the only process the workspace starts is the watchdog's copy of `prisk` itself, from one file, with arguments that never come from a repository; repository configuration, attributes and hooks do nothing. | `clippy.toml` disallows `std::process::Command`, with one `allow` in `crates/prisk-cli/src/supervise.rs`; libgit2 reads objects only | `cargo clippy` gate; `only_the_supervisor_starts_a_process`; `repository_configuration_and_attributes_cannot_run_code` |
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
crash.

Wall-clock time is bounded from outside. The Git library can spin in native code
(libgit2 1.9.7 never returns from a loose object whose zlib stream is truncated),
and a timer thread cannot interrupt that, so `prisk facts` runs the analysis in a
second process, a copy of its own executable, and kills it when `--kill-after-ms`
(default 120 s) elapses. The result is exit status 4 and no output, never a
partial or a clean document. What remains: the parent is a process that waits and
kills, so a process-wide stop such as `SIGKILL` of the parent leaves the child
running until its own backstop timer ends it five seconds after the deadline, and
a host that forbids starting a process makes `prisk facts` fail closed (status 1)
rather than run unsupervised. `--backstop-ms` is internal and not part of the CLI
contract; giving it runs the analysis in the calling process with only that
timer.

## Supply chain

Locked and verified:

- Rust dependencies are locked (`Cargo.lock`) and checked with `cargo deny` for
  advisories, licences and sources.
- GitHub Actions are pinned by full commit SHA, and workflows are linted with
  `actionlint` and `zizmor` (`scripts/check-workflows.sh`).
- Build tools (Rust helpers, Node, Python) are pinned in `mise.toml` and
  `mise.lock` with checksums; the Node runtime used by the credential-bearing
  workflows comes from the same lock.
- Every JavaScript tool the workflows run (`wrangler`, `release-please`) is a
  project under `tools/` with an exact version and a committed
  `package-lock.json` carrying an integrity hash for every package. It is
  installed with `npm ci --ignore-scripts` in a step of its own, and the run
  step then calls the installed binary. A workflow may not fetch and run a tool
  in one step (`npx`, `dlx`, `curl | sh`, unpinned `pip` or `cargo` installs);
  `scripts/check-workflows.sh` rejects it.
- The documentation toolchain installs from `tools/docs-build/requirements.txt`,
  every dependency pinned by version and SHA-256 (`--require-hashes
  --no-deps`); there is no fallback to an unhashed install. Edit
  `requirements.in` and regenerate. `scripts/check-tools.sh` checks the shape
  of all of the above.

Trust boundaries in the workflows:

- Every workflow starts with `permissions: {}` and grants each job only what it
  needs. Checkouts do not persist credentials.
- Release, documentation deployment and release-PR creation run only on manual
  dispatch. Publishing and deployment need approval in the protected
  `release` and `docs-production` environments; the Cloudflare credentials are
  referenced only by the single deployment step of the job bound to
  `docs-production`.
- Third-party code never shares a step with a credential at install time: the
  install step has none, and the credential-bearing job restores no cache
  (`cache: false`).
- The release-PR job runs only on the default branch.
- Release artefacts are built from an immutable tag, the tag is re-checked
  against the verified commit before building and before deploying, and the
  release workflow refuses to run from anything but the tag itself, so the
  provenance names `refs/tags/<tag>` as its source.
- Checksums are generated, then every archive and `SHA256SUMS` receives a
  build-provenance attestation in a job of its own (the only job with
  `id-token: write`). A separate job verifies the attestations the way a
  consumer does, and one job per supported platform verifies, extracts and runs
  its archive before anything is published (as a draft).
- The GitHub Action downloads a release, verifies its attestation against the
  repository, the signing workflow, the tag and GitHub-hosted runners, checks
  the checksum, and only then extracts and runs it. It never builds from
  source and passes the token only to the install step.

Not enforced by this repository, and therefore the maintainer's to verify in
GitHub settings: required reviewers on the two environments, restriction of the
environments to protected tags, and branch protection on the default branch.

## Reporting a vulnerability

Report privately as described in
[`SECURITY.md`](https://github.com/LunaticConglomerateLLC/prisk/blob/main/SECURITY.md).

## Residual risks

- Provenance proves where a binary was built, not that the source is sound. A
  compromised maintainer account or release workflow can produce a valid
  attestation for a malicious build; the protections are review, the protected
  environment and tag restrictions listed above, and the fact that the Action
  pins the signing workflow and tag.

- `wrangler` and `release-please` still run with credentials, and a malicious
  version published under the pinned number is excluded only by the lockfile
  integrity hashes; a malicious *new* pin would have to pass review. Their
  transitive dependencies are many (about 130 and 160 packages), and
  `npm audit` reports moderate advisories in the `release-please` tree
  (`css-what`, reached through an HTML parser). These affect parsing of content
  the release job generates itself, not repository content; they are accepted
  and reviewed whenever the pin is raised.

- libgit2 and the tree-sitter grammars are C code that parse untrusted input;
  memory-safety bugs in them are possible. Limits and the absence of any
  network or write access bound the impact.
- Output strings from the repository are untrusted data for *consumers*. A
  consumer that feeds them to a shell, a prompt or a template is responsible for
  treating them as data.
