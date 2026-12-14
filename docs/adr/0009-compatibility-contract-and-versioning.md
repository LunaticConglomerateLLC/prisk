# 0009. Compatibility contract and versioning

- Date: 2026-12-12 (revised 2026-12-14)
- Status: proposed
- Deciders: maintainer agent

## Context

v1 is consumed by machines (CI, agents, MCP clients), which pin to its output shape. The determinism contract (ADR 0003) states
bytes are stable per version triple but does not say what may change between versions. Without a stated contract, SemVer 2.0.0
compliance cannot be tested and every output change is a surprise.

## Decision

Three things can change between releases and they are governed separately. Conflating them made a rule correction look like a
breaking change.

| Layer | What it is | Where it is recorded | Governed by |
|---|---|---|---|
| Schema | The shape of the document: field names, types, enum values, fact kinds, detector identifiers | `schema` (`prisk-facts/1`), `compat/v1/prisk-facts-1.schema.json` | Decisions 3 and 6 |
| Detector implementation | Which facts a rule reports for a given input | `tool.rules` and each fact's `detector_version` | Decision 7 |
| Identity | The `id` string of a fact | `facts[].id` | Decision 8 |

1. The **public contract** is: documented CLI (commands, flags, defaults, exit codes, output formats), the JSON output and its
   schema (including fact kinds, field names, enum values, detector identifiers), GitHub Action
   inputs/outputs (and MCP tool names and schemas, once an MCP server exists), and the determinism guarantee. Nothing else (the
   library crates, which are `publish = false`, and undocumented log text) is public.
2. The product follows **Semantic Versioning 2.0.0** against that contract. Breaking changes to any item raise MAJOR; additive
   changes raise MINOR; corrections to match a documented definition raise PATCH. Before 1.0.0 a breaking change raises MINOR.
3. The **JSON schema has its own major version** (`prisk-facts/1`). Only an incompatible schema change (removing or renaming a
   field, changing a type, narrowing an enum, removing a fact kind or detector identifier) raises the schema major and the tool
   major together; additive changes are minor. A detector correction never changes the schema version.
4. Output bytes may change between tool versions; they never change for a fixed (base, head, policy, tool version, schema version).
5. Compatibility is enforced by frozen baselines (CLI snapshot, JSON Schema, golden outputs) compared in CI against the last
   release tag; re-freezing happens only in the release process. Until the first release tag exists there is nothing to be
   compatible with: the baselines are checksummed working drafts, and a pre-release change that alters them re-freezes them in the
   same commit and says so in its message.
6. What the baselines actually guarantee (`scripts/check-compat.sh`, `crates/prisk-cli/tests/compat.rs`): the current schema is a
   compatible evolution of the frozen one (no property removed, no type or constant changed, no enum narrowed); the frozen golden
   documents still validate against the current schema; every frozen command and flag is still accepted. They do **not** guarantee
   that the current build reproduces the frozen golden documents byte for byte, or that it reports the same facts for the same
   input. That second guarantee is decision 7.
7. A **detector correction** changes which facts a rule reports for some input, to match its documented definition (for example a
   false positive removed). It bumps that detector's `detector_version`, is listed in the changelog with the affected fact kinds,
   leaves the schema version unchanged, and is a PATCH release. Introducing a new fact kind or detector is MINOR. Changing what an
   existing kind is documented to mean, or removing a kind, is MAJOR. Consumers that depend on a fact being present must
   therefore read `tool.rules` and `detector_version`, not only the schema version. A correction does not by itself imply a
   breaking schema change.
8. **Identity.** A fact `id` has the form `detector/version:path:kind:subject` (with `#n` appended to disambiguate duplicates, in
   the total order of the facts). It is guaranteed to be unique within one document and identical for identical (base, head,
   tool version, schema version) inputs. It is **not** guaranteed stable across tool versions: it embeds the detector version, so
   any detector correction changes the ids of that detector's facts, including facts whose meaning did not change, and `#n`
   suffixes shift when a duplicate appears or disappears. Consumers must not persist ids across versions as a join key. The tuple
   (`detector`, `kind`, `path`, `subject`) is the intended cross-version locator, but it is best effort, not contract: a correction
   may change what a `subject` denotes, and a path that is renamed or a definition that is moved yields a different tuple.
9. **Snapshots.** An output snapshot (a stored document, a CI baseline, a test expectation) is valid for the tool version and rule
   versions that produced it. Comparing snapshots across versions is supported at the level of schema validity and fact kinds;
   a textual or digest comparison across versions is expected to differ whenever any rule version, pack version or limit changed.

## Alternatives considered

- Calendar versioning: rejected; it conveys no compatibility information to machine consumers.
- Unversioned schema: rejected; consumers cannot detect incompatibility.
- Treat detector tuning as non-breaking always: rejected; a changed meaning of an existing fact is a contract change (MAJOR by
  decision 7).
- Treat every detector correction as a schema change: rejected; it would force a new schema major (and tool major) for every false
  positive fixed, which hides real breakage among routine corrections.
- Drop the rule version from `id` so ids survive corrections: not chosen for 1.0. It would let two different rule versions produce
  the same id for facts that differ in meaning, which is worse than an honest change. A separate version-free `key` field could be
  added later as an additive MINOR change if consumers need one.

## Consequences

- Detector identifiers and fact kinds are permanent API names; renaming is a major change.
- A deprecation window of at least one minor release precedes removal.
- The release process owns baseline updates; PRs cannot silently re-freeze them.
- Engineering process (how this is checked, tooling, commit rules) lives in `AGENTS.md`, not in ADRs.
- Every detector correction needs a rule-version bump and a changelog entry; a correction with no version bump is a defect, because
  the output of two builds would differ under an unchanged version triple.

## Limitations

- The compatibility gate checks schema shape and command surface. Nothing automated checks that a PATCH release changed only the
  facts its changelog names; that rests on the golden and firing audits and on review.
- Ids and `#n` suffixes are unstable across versions (decision 8). Tools that track a finding across releases must expect to lose
  and re-match it.
- Before the first release tag nothing is compared against a tag; the guarantees above describe intent until `v1.0.0` exists.
- Pack changes that alter extraction without changing a rule (grammar upgrades) are recorded in `tool.packs` but have no
  per-fact marker; a grammar upgrade that changes output is treated as a detector correction for versioning purposes.
