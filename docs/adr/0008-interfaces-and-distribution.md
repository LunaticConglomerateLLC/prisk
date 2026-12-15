# 0008. Interfaces and distribution

- Date: 2026-12-12
- Status: proposed
- Deciders: maintainer agent

## Context

v4's GitHub Action built the tool from source on every run, a Python publisher posted PR comments (a second language and trust surface),
and output was a large JSON document without a published schema contract for agent consumption. The value of consumer-specific interfaces
(agent protocol, PR bot, human renderer) is unproven; debate DB-1 stress-tests which comes first and may only reorder work.

## Decision

- Primary interface: the **`prisk` CLI** (`facts` and `schema`; detectors and their rule versions are listed in the output's `tool.rules` and in the reference documentation, not by a command) emitting canonical JSON with the schema id `prisk-facts/1`,
  validated against a published JSON Schema. Exit codes: 0 facts written (gaps allowed), 1 internal error, 2 usage, 3 input error,
  4 stopped by the wall-clock limit (`--kill-after-ms`, default 120000, enforced by a supervising process; no output), 5 gaps present with `--fail-on-gaps`.
- A minimal text renderer derived from the JSON only; untrusted strings are marked and control characters escaped.
- A GitHub Action (a composite action, `action.yml`) that downloads a prebuilt release binary and verifies its build-provenance attestation (`gh attestation verify`) and its checksum before running it; it never builds from source. Its inputs and outputs are public contract (ADR 0009). The release workflow builds for five targets, attests the archives, and re-verifies and smoke-tests them before the release is made.
- Distribution through GitHub Releases. Not published to crates.io under `prisk` (ADR 0001). Library crates are `publish = false`.
- **Post-1.0:** MCP server on `rmcp` (read-only tools), gated by external-trial feedback; compact agent format only if measured to matter.

## Alternatives considered

- MCP server and compact format at 1.0 (previous version): infrastructure without a demand signal; a shell-callable CLI with a schema is
  already usable by agent harnesses.
- Reviewer-facing PR bot as the primary surface: deferred to the outcome of DB-1.
- Library crate as the primary product: not the v1 wedge.

## Consequences

- No hosted service. No account system. No telemetry.
- Backward compatibility is governed by schema versioning from day one (`prisk-facts/1`).

## Revision notes (proposed, not accepted)

- Revised after implementation: the `detectors` subcommand named in the first draft was never built and is dropped from the decision
  rather than left as an unmet promise; the Action and release verification are described as built.
- Resolved for 1.0.0 (proposed, not accepted): the Action downloads and verifies only the release of the repository it was run
  from (`github.action_repository`). There is no `repository` input and no way to point it at another publisher, because every
  such use would trust that publisher's signing workflow without the consumer having decided to. `path` still selects the
  checkout to assess but must be inside the workspace, so the Action analyses the checked-out repository of the workflow that uses
  it and nothing outside it. The CLI is unchanged: `prisk facts --repo <path>` assesses any repository available locally. A fork
  that publishes its own releases is served by the fork's own copy of the Action. Re-adding an input is a minor-version
  change under ADR 0009 and needs a concrete supported use case and a trust analysis.
