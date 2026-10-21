# Security policy

## Supported versions

PRisk is pre-release (M0). No version is supported for security maintenance
yet. This section is completed when the first release exists.

## Reporting a vulnerability

Please report suspected vulnerabilities privately through GitHub's
[security advisory form](https://github.com/LunaticConglomerateLLC/prisk/security/advisories/new)
rather than opening a public issue.

Include, where possible: affected version or commit, a minimal reproduction,
and the impact you believe it has.

> **TODO:** confirm or replace this reporting channel as part of the release
> and contributor infrastructure work, and state a response-time commitment
> that the project can actually honor.

## Scope

PRisk's trust boundaries, threats, safeguards and explicit non-goals are
documented in the [threat model](docs/security/threat-model.md). Reports that
fall outside that scope — particularly a finding being wrong rather than
suppressible — are welcome as ordinary issues instead.

A finding that PRisk can be made to **silently** skip analysis, producing a
clean-looking result rather than a recorded coverage gap, is in scope and is
treated as a genuine vulnerability.
