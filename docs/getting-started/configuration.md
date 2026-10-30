# Configuration

!!! warning "Not implemented yet"

    No configuration format exists yet. This page records the constraints the
    eventual format must satisfy, because several of them are security
    properties rather than conveniences.

## Trusted and untrusted configuration

PRisk distinguishes two configuration sources:

- **Trusted policy** — read from the protected base branch. Governs enforcement,
  resource bounds, and anything that could weaken analysis.
- **Candidate configuration** — present in the pull request under review. It is
  untrusted input: it can describe the change, but it cannot relax policy,
  disable rules, or widen resource limits.

A pull request can therefore never weaken its own assessment.

## Configuration fingerprint

Every assessment snapshot records a fingerprint of the effective configuration.
Two snapshots are only comparable when their fingerprints, tool versions and
analyzer versions agree; the snapshot carries all three so a consumer can tell.

A minimal version of this already exists: with no configuration file yet,
the fingerprint covers exactly the classification overrides supplied for
that run. It will be extended to cover a real configuration file once one
exists.

## Resource bounds

Analysis runs under explicit bounds (wall clock, memory, maximum file size,
maximum file count, maximum parse depth). Exceeding a bound produces an explicit
coverage gap in the snapshot. It never produces a low-risk result by omission.

Concrete default values are set alongside the threat model.
