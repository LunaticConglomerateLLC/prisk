# Security policy

## Supported versions

Maintainers accept security reports about the latest released version and the
current `main` branch. There is no committed maintenance window or
response-time commitment.

## Reporting a vulnerability

Please report suspected vulnerabilities privately through GitHub's
[security advisory form](https://github.com/LunaticConglomerateLLC/prisk/security/advisories/new)
rather than opening a public issue.

Include, where possible: affected version or commit, a minimal reproduction,
and the impact you believe it has.

If the private advisory form is unavailable, open an issue asking for a
private reporting channel without including exploit details.

## Scope

PRisk's trust boundaries, threats, safeguards and explicit non-goals are
documented in the [security model](docs/architecture/security.md). Reports
outside that scope, including incorrect facts, are welcome as ordinary issues.

A way to make PRisk **silently** skip analysis, producing a clean-looking
result instead of a recorded coverage gap, or to make it execute or follow
content from an analysed repository, is in scope and is treated as a genuine
vulnerability.
