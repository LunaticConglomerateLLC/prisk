# Security policy

## Supported versions

Maintainers accept security reports about published releases. See the
[current release](https://crates.io/crates/prisk) for the latest crate version.
There is no committed maintenance window or response-time SLA.

## Reporting a vulnerability

Please report suspected vulnerabilities privately through GitHub's
[security advisory form](https://github.com/LunaticConglomerateLLC/prisk/security/advisories/new)
rather than opening a public issue.

Include, where possible: affected version or commit, a minimal reproduction,
and the impact you believe it has.

If the private advisory form is unavailable, open an issue asking for a
private reporting channel without including exploit details. No response-time
commitment is promised.

## Scope

PRisk's trust boundaries, threats, safeguards and explicit non-goals are
documented in the [threat model](docs/security/threat-model.md). Reports outside
that scope, including incorrect but non-suppressible findings, are welcome as
ordinary issues instead.

A finding that PRisk can be made to **silently** skip analysis, producing a
clean-looking result rather than a recorded coverage gap, is in scope and is
treated as a genuine vulnerability.
