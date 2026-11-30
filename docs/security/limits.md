# Limits and trust

PRisk reads Git changes without building or running code from the change being
assessed. Its output helps you decide what to inspect; it does not approve a
pull request or predict defects.

## Read the gaps first

The text summary counts coverage gaps. Run the same assessment with
`--format json` to inspect `coverage.gaps` for files PRisk could not fully
analyze and `report_gaps` for optional reports it could not use. Missing
external reports are recorded as unknown, not as passing checks. An exit code
of zero means the assessment completed, not that every file was analyzed.

The native assessment supports syntax analysis for Rust, Python and JavaScript.
Other file types, malformed or oversized content and symlinks may be assessed
from metadata but have explicit content-analysis gaps. SQL and Terraform
reversibility signals and public-contract detection cover documented forms,
not every dialect or possible consumer. See [how assessment works](../reference/assessment-methodology.md)
and the [snapshot reference](../reference/assessment-snapshot.md) for details.

## Protected policy and external reports

Critical-path policy is read only from an authenticated protected base. A
local branch name alone cannot establish that trust; the offline CLI records
a policy gap rather than applying the file. The trusted in-repository GitHub
workflow authenticates the protected base and checks the exact SHA. See the
[critical-path reference](../reference/assessment-snapshot.md#critical-paths-and-offline-history)
and [GitHub review guide](../examples/github-action.md).

SARIF, LCOV and JUnit reports are optional, untrusted data. Their content
digest identifies the report bytes, not the revision scanned or whether a
scanner actually ran. Passing tests or covered lines cannot lower native
risk or prove review readiness. Report locations are matched to changed
repository files and unsupported or invalid records produce report gaps.

## Enforced and proposed bounds

Native content analysis has a 5 MiB per-file limit and a 500-level syntax
walk limit. Symlink targets are not read as file content. External inputs
are limited to eight reports, 5 MiB per report, 20 MiB combined, 4,096
records per report and 20 levels of nesting. A bound breach produces an
explicit gap. Overall wall-clock, memory and per-file parse-time limits are
**not** enforced yet. Do not rely on a proposed timeout to contain hostile
input.

The [indicator benchmark](../reference/benchmark.md) uses constructed
examples labeled by its authors. It does not establish a false-positive
rate, a probability of defects or agreement with independent reviewers.
