# 0009. Compatibility contract and versioning

- Date: 2026-12-12
- Status: proposed
- Deciders: maintainer agent

## Context

v1 is consumed by machines (CI, agents, MCP clients), which pin to its output shape. The determinism contract (ADR 0003) states
bytes are stable per version triple but does not say what may change between versions. Without a stated contract, SemVer 2.0.0
compliance cannot be tested and every output change is a surprise.

## Decision

1. The **public contract** is: documented CLI (commands, flags, defaults, exit codes, output formats), the JSON output and its
   schema (including fact kinds, field names, enum values, detector identifiers), GitHub Action
   inputs/outputs (and MCP tool names and schemas, once an MCP server exists), and the determinism guarantee. Nothing else (the library crates, which are `publish = false`, and undocumented log text) is public.
2. The product follows **Semantic Versioning 2.0.0** against that contract. Breaking changes to any item raise MAJOR; additive
   changes raise MINOR; corrections to match a documented definition raise PATCH. Before 1.0.0 a breaking change raises MINOR.
3. The **JSON schema has its own major version** (`prisk-facts/1`). An incompatible schema change raises the schema major and the
   tool major together; additive changes are minor.
4. Output bytes may change between tool versions; they never change for a fixed (base, head, policy, tool version, schema version).
5. Compatibility is enforced by frozen baselines (CLI snapshot, JSON Schema, golden outputs) compared in CI against the last
   release tag; re-freezing happens only in the release process. Until the first release tag exists there is nothing to be
   compatible with: the baselines are checksummed working drafts, and a pre-release change that alters them re-freezes them in the
   same commit and says so in its message.

## Alternatives considered

- Calendar versioning: rejected; it conveys no compatibility information to machine consumers.
- Unversioned schema: rejected; consumers cannot detect incompatibility.
- Treat detector tuning as non-breaking always: rejected; a changed meaning of an existing fact is a contract change.

## Consequences

- Detector identifiers and fact kinds are permanent API names; renaming is a major change.
- A deprecation window of at least one minor release precedes removal.
- The release process owns baseline updates; PRs cannot silently re-freeze them.
- Engineering process (how this is checked, tooling, commit rules) lives in `AGENTS.md`, not in ADRs.

## Revision notes (proposed, not accepted)

- Decision 5 now says what is true before the first tag. The gate (`scripts/check-compat.sh`) already compares against the last
  `v*` tag only once one exists; the first draft read as if every baseline change needed the release process, which the
  pre-release history (`d2c9428`, `049d5c6`, and the role and manifest rule revisions that moved fact ids to `manifest/2`) did not follow.
- Open for the reviewer: fact ids embed the detector rule version (`manifest/2:...`). Decision 2 treats a rule correction as PATCH
  while a fact id changes with it, so consumers that key on ids see a change on a PATCH release. Either ids drop the rule version
  or rule corrections that change ids count as MINOR after 1.0. Neither is chosen here.
