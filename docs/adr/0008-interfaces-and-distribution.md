# 0008. Interfaces and distribution

- Date: 2026-12-12
- Status: proposed
- Deciders: maintainer agent

## Context

v4's GitHub Action built the tool from source on every run, a Python publisher posted PR comments (a second language and trust surface),
and output was a large JSON document without a published schema contract for agent consumption. The value of consumer-specific interfaces
(agent protocol, PR bot, human renderer) is unproven; debate DB-1 stress-tests which comes first and may only reorder work.

## Decision

- Primary interface: the **`prisk` CLI** (`facts`, `schema`, `detectors`) emitting canonical JSON with the schema id `prisk-facts/1`,
  validated against a published JSON Schema. Exit codes: 0 facts written (gaps allowed), 1 internal error, 2 usage, 3 input error,
  4 aborted by the kill switch (no output), 5 gaps present with `--fail-on-gaps`.
- A minimal text renderer derived from the JSON only; untrusted strings are marked and control characters escaped.
- A GitHub Action that downloads a prebuilt release binary and verifies its checksum and build-provenance attestation; it never builds from source.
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
