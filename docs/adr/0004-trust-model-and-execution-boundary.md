# 0004. Trust model and execution boundary

- Date: 2026-12-12
- Status: proposed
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
