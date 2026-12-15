# 0004. Trust model and execution boundary

- Date: 2026-12-12
- Status: accepted (2026-12-15)
- Deciders: maintainer agent

## Context

v4's threat model is the project's most distinctive property. The input is hostile by
definition: a pull request can contain malicious content, hooks, filters, symlinks, decompression bombs and prompt-injection text.

## Decision

Carry the five v4 invariants forward as binding architecture constraints:

1. Repository content, metadata, configuration and external reports are data, never instructions.
2. The change under review is never executed: no build, test, hook, filter, script or textconv from the analysed revision.
3. Absence of analysis is never absence of risk: every skip, bound breach and parse failure is an explicit coverage gap.
4. Policy comes from the protected base revision only; candidate-side configuration is descriptive.
5. `unsafe_code` is forbidden in the workspace; panics are defects (`unwrap`/`expect` linted).

Additional rules: v1.0 reads **no configuration file**, only explicit command-line flags, so invariant 4 holds trivially; the
analysis crates contain no network code (`git2` is built without its network features, checked in CI); revisions are read as
objects and never checked out. Further rules: no `git` subprocess against untrusted repositories; any helper executable (for example `gh`) must resolve outside
the checkout; facts never embed raw repository text into fields that an agent consumer might treat as instructions without a
`untrusted: true` marker (a schema-level property).

## Alternatives considered

- Sandbox (container/seccomp) as the main defence: rejected as the primary control; it complements but does not replace not-executing.

## Consequences

- Detectors cannot shell out to language toolchains; all language analysis is in-process parsing.
- Output schema must label attacker-controlled strings.

## Implementation note (hardening pass, before 1.0.0)

The `untrusted: true` marker is realised as a document-level `untrusted` member listing the selector of every attacker-controlled location, with the same properties annotated `x-prisk-untrusted: true` in the schema, rather than wrapping each value (which would change every field type). The list includes `facts[].id`, which is built from the path and subject. Diagnostics and the text view escape repository text. The enforcing tests are listed in `docs/architecture/security.md`. This is an elaboration of the decision, not a change to it.

## Revision notes (accepted 2026-12-15)

- Exception to "no subprocess", for the watchdog only. `prisk facts` re-executes its own executable (`std::env::current_exe`) with its
  own arguments plus an integer, and kills it at the wall-clock limit. Reason: libgit2 can hang in native code (libgit2/libgit2#7342) and
  only a separate process can be stopped for certain. Nothing from a repository selects the program or its arguments, so invariant 2 holds.
  The `clippy.toml` ban stays for the whole workspace; one `allow` exists in `crates/prisk-cli/src/supervise.rs`, and the test
  `only_the_supervisor_starts_a_process` fails if another file starts a process or adds an `allow`.
