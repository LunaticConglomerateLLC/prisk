# Assessment snapshot

!!! warning "Not implemented yet"

    No schema is published yet. This page states the contract the schema must
    satisfy. The machine-readable schema, versioning policy and worked examples
    arrive with the first feature release, and the examples on this page are
    validated against the schema in CI once it exists.

The assessment snapshot is PRisk's primary output and its public contract. It is
**self-contained and versioned**: a consumer can interpret a snapshot without
access to the repository that produced it.

## Required content

A snapshot carries:

- **Schema version** — versioned independently of the binary version.
- **Git identity** — base and head revisions, and the comparison mode used.
- **Tool and analyzer versions** — every component that contributed a finding.
- **Configuration fingerprint** — so two snapshots can be known comparable.
- **Coverage** — what was analyzed, what was skipped, and why.
- **Provenance and evidence** — per finding: source, location, metric,
  before/after, reliability, limitations, and trust level of the source.
- **Assessments** — risk, review load, coherence and review readiness, kept
  separate.

## Invariants

- Unknown and unsupported analysis is represented explicitly. Absence of a
  finding is never encoded as a low-risk finding.
- Measured facts, inferred heuristics and missing evidence are distinguishable
  by a consumer.
- Review readiness describes verification evidence and gaps. It is never a
  merge-readiness claim.
- External evidence carries its trust provenance and never silently acquires the
  authority of a native measurement.

## Compatibility

The schema follows its own semantic-versioning policy, independent of the PRisk
binary version, so downstream consumers can pin against the contract rather than
the tool.
