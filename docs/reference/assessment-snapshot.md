# Assessment snapshot

The assessment snapshot is PRisk's primary output and its public contract.
The schema is defined as Rust types in `prisk-engine::snapshot`
(`SCHEMA_VERSION = "0.4.0"`) and round-trip tested against JSON there. This
page explains how to read it. The [manual](https://wearelunatic.com/prisk)
has CLI and Action examples.

It is **self-contained and versioned**: a consumer can interpret a snapshot
without access to the repository that produced it.

## Shape

```json
{
  "schema_version": "0.4.0",
  "tool_version": "<engine-version>",
  "comparison": {
    "base": { "revision": "main", "resolved_sha": "a1b2c3…" },
    "head": { "revision": "feature/x", "resolved_sha": "d4e5f6…" },
    "merge_base": "9f8e7d…",
    "mode": "merge_base"
  },
  "configuration_fingerprint": "fnv1a:…",
  "analyzers": [
    { "name": "libgit2", "version": "1.9.7" }
  ],
  "coverage": {
    "analyzed_files": 3,
    "gaps": [
      { "path": "vendor/blob.bin", "reason": "binary", "detail": null }
    ]
  },
  "evidence": [
    {
      "source": "native:git-diff",
      "trust": "native",
      "location": { "path": "src/lib.rs", "line": 42 },
      "metric": "lines_changed",
      "before": "10",
      "after": "25",
      "reliability": "measured",
      "limitations": []
    }
  ],
  "reports": [],
  "report_gaps": [{ "report_id": null, "reason": "not_provided", "detail": "no external reports supplied; test, coverage and scan status unknown" }],
  "correlation_groups": [],
  "assessment": {
    "risk": { "summary": "Low: isolated change to a single module.", "evidence_indices": [0] },
    "risk_severity": "low",
    "review_load": { "summary": "Small: one file, fifteen lines changed.", "evidence_indices": [0] },
    "review_load_tier": "small",
    "coherence": { "summary": "Focused: a single concern.", "evidence_indices": [] },
    "review_readiness": { "summary": "No verification evidence found for this change.", "evidence_indices": [] }
  }
}
```

This example shows the JSON fields, not literal output from the current
release. The engine-version placeholder, SHAs and analyzer version are
illustrative. Real snapshots contain their actual tool and analyzer versions
and full Git SHAs; check `schema_version` independently of the tool version.
The three analyzed files exclude the binary path listed under `coverage.gaps`.

## Fields

| Field | Meaning |
| --- | --- |
| `schema_version` | This schema's own semantic version. See [Compatibility](#compatibility). |
| `tool_version` | The `prisk-engine` build that produced this snapshot. Independent of `schema_version`. |
| `comparison` | The Git revisions compared, their resolved SHAs, the merge base when used, and the comparison mode. |
| `configuration_fingerprint` | A fingerprint of the effective configuration. Check it alongside `tool_version` and analyzer versions before interpreting a comparison across runs. `prisk compare` currently checks only the schema major version; it does not enforce equality of these fields. |
| `analyzers` | Every analyzer that contributed, each with its own version. |
| `coverage` | What was and was not analyzed. `analyzed_files` counts changed files without a native file-specific gap; `gaps` records what was skipped. |
| `evidence` | Normalized evidence: source, trust level, location, metric, before/after, reliability, limitations. |
| `reports` | Caller-supplied untrusted reports, identified by format, SHA-256 digest and accepted-record count. Empty means none were imported, not "passed." |
| `report_gaps` | Report-level failures and omitted records, separate from `coverage.gaps` whose paths are always repository-relative. `report_id` is null when no digest could be read. |
| `correlation_groups` | Conservative groups of related external evidence, with indices into the unchanged `evidence` array; never a score or replacement for raw findings. |
| `assessment` | Four separate dimensions: risk, review load, coherence, and review readiness. |
| `assessment.risk_severity` | The ordinal severity (`none`/`low`/`medium`/`high`) behind `assessment.risk.summary`. See [comparing snapshots](../getting-started/usage.md#comparing-snapshots-across-pr-revisions). |
| `assessment.review_load_tier` | The ordinal tier (`trivial`/`small`/`medium`/`large`/`very_large`) behind `assessment.review_load.summary`, for the same reason. |

`coverage.analyzed_files` counts changed paths with **no native file-specific
coverage gap**. Unsupported, unreadable, binary, or skipped changed paths do
not count as fully analyzed, even if metadata was collected. Assessment-wide
gaps such as `(history)` or an unavailable protected-base policy stay visible
in `coverage.gaps`; they do not subtract an unrelated changed path from this
file-level count. Optional external reports cannot change the count.

Reversibility evidence (`source: native:reversibility`) flags newly introduced
single-line `DROP TABLE`, `TRUNCATE TABLE`, `DELETE FROM`, or
`ALTER TABLE … DROP COLUMN` statements in `.sql` files, and removed
`resource` declarations in `.tf` files. It is a **heuristic** about possible
persistent-state loss, not an assertion that a migration or infrastructure
plan ran. SQL embedded in other statements, multiline statements, dialect
extensions, and dynamic SQL are not comprehensively parsed. Terraform `#`,
`//` and `/* ... */` comments are ignored when finding resource declarations;
this is still a static text heuristic, not a Terraform parser. Reverting a
change in Git cannot restore deleted database rows or deployed resources;
check backups and deployment history separately. Unsupported formats and
unreadable content remain explicit coverage gaps.

Public contract evidence (`source: native:contract`) compares **top-level**
Rust `pub` declarations, JavaScript named `export function`/`export class`
declarations, and Python top-level functions/classes without a leading
underscore (a convention, not a language visibility guarantee). It checks
function signatures without bodies and whole type declarations; top-level
Rust `pub use` and public modules, methods inside `impl`, JavaScript
re-exports and other unsupported export forms, CommonJS, TypeScript, Python
decorated definitions, and Python `__all__` are not modeled. Supported-language
files containing these recognized unsupported forms report a per-file
coverage gap even when other declarations in the same file are compared.
Files ending in `.schema.json` are parsed as JSON and compared by structure,
not whitespace. Changes under an `events/` directory are labeled event
contract changes.
Newly added public declarations and schema files are flagged as changes to
review, not as proof that an existing consumer breaks. Renaming a schema file
to a non-schema extension is reported as a removed schema contract.
JSON Schema validity and consumer compatibility are **not** verified. Invalid
JSON, unsupported constructs, and parse failures produce explicit coverage
gaps, not a clean finding.
These are heuristic review signals, not proof of a breaking change.

## External reports

The optional importer accepts **SARIF 2.1.0** (`--report`, validated against
the bundled official JSON schema), **LCOV** `SF`/`DA` line records (`--lcov`),
and a documented **JUnit XML** common subset (`--junit`): `testsuite(s)`,
`testcase`, failure/error/skipped outcome and optional `file`/`line` on a
testcase. Branch/function coverage and unsupported XML forms are not treated
as analyzed. Each report is explicitly supplied; no vendor or network is
required. See [CLI usage](../getting-started/usage.md#optional-external-reports)
and the [Action example](../examples/github-action.md#supplying-optional-external-reports).

For imported items, `evidence[].source` is
`external:<format>:sha256:<content-digest>` and `trust` is `external`;
`reports[].id` is the same identifier without the `external:` prefix. The
digest identifies the report **bytes**, not the analyzed Git revision,
scanner authenticity, or completeness. Report-supplied messages and test
names are not copied into prose; test names are hashed. Locations are attached
only after validating changed repository paths, including deleted files and
old rename paths, without following symlinks. Locationless diagnostics retain
evidence but cannot claim a file-level priority. A missing or empty input gets
an explicit `report_gaps` entry, leaving its status unknown. Every parse, validation,
unsupported-format or bound failure also produces a report-scoped gap;
usable records from another report are preserved. Limits: 8 reports, 5 MiB
each, 20 MiB total, 4,096 records and strings of at most 4,096 bytes, and
20 nesting levels. External evidence cannot lower native risk or validate
review readiness, and is never part of trusted policy fingerprinting.
SARIF evidence records both `kind` and `level` in `after` as
`<kind>:<level>` (omitted values default to `fail:warning` per SARIF 2.1.0).
Passing and informational results do not create review priorities even if a
scanner marks their level as warning or error; an explicit failed result
remains visible even if its level is `none`. `open` results remain unknown,
not evidence of a passing scan.
Snapshots produced before schema `0.4.0` did not have these fields; the
backward-compatible empty defaults when reading one do **not** prove that
external reports were present, valid, or unnecessary.

### Correlated findings

`correlation_groups` are deterministic presentation aids, not new risk
measurements. A group requires the same validated changed path, compatible
report-specific identity and line where needed: SARIF requires the same
driver name, exact rule ID and line (a length-prefixed driver name separates
otherwise ambiguous IDs); LCOV uses the exact source line, and JUnit uses the
hashed test identity (not the result status). An unrelated rule on the same
line is a different finding. A SARIF diagnostic without a line remains raw
evidence but is not assumed to be equivalent to another diagnostic. Old names
of renamed files resolve to their changed path. A repeated result from one
report contributes one representative; independent reports contribute one
source each. **All raw evidence remains available**, even when deduplicated
for review. Groups store indices into `evidence` and up to 4,096 groups are
formed; hitting the bound creates a `report_gaps` entry.

The text view shows at most three source references per displayed priority
(format and abbreviated digest); the JSON snapshot retains complete IDs and
all evidence indices. An external-only concerning path can appear as a
`none`-severity priority labeled **unverified external report finding**. It
does not increase native risk, improve review readiness or establish that a
scan or test was complete. A missing report stays explicitly unknown.

## Critical paths and offline history

To configure critical paths, commit `.prisk-policy.json` on the **protected
base** branch:

```json
{"critical_paths": ["src/auth/", "*.proto", "db/schema.sql"]}
```

Patterns match exact paths, directory prefixes ending in `/`, or extensions
starting with `*.` (not general globs). At most 128 patterns are accepted.
Only the selected base revision's policy is read; changes to the candidate
revision's policy cannot weaken it. The default offline CLI and engine API
treat local refs as **unverified**: they do not apply critical-path policy and
report an explicit coverage gap, even if a policy file exists. An authenticated
CLI call with both `--github-repo` and `--github-base-branch` checks the GitHub
branch API's `protected` flag **and** the exact base SHA, pins the checked
revision, and then uses `BaseTrust::AttestedProtected`. The GitHub Action passes
the `pull_request` event's base repository and branch for this check using
the caller's built-in token (configure `contents: read`). A failed check is a
gap, never an empty safe policy. Other integrations may use
`assess_repository_with_base_trust` only
after independent authentication; a local ref alone proves nothing. Staged
assessments never treat local `HEAD` as protected and report
a policy coverage gap. Missing, invalid, symlinked, or oversized base policies
also produce gaps rather than an empty "safe" policy. The
`configuration_fingerprint` includes only the effective trusted base policy;
an unverified policy does not affect it.

`native:history` reports each changed path's prior change count across at
most 64 first-parent commits preceding the selected base revision, from
local history only (using the old path for renamed files). Reaching the
64-commit bound reports a coverage gap for older history. Paths with three
or more prior changes get a contextual expertise hint: seek domain context
during review. It does not name, score, or rank contributors. This is a churn
heuristic, not evidence that a file is defective or that an individual owns it.
A shallow clone, missing parent history, failed walk, or more than 128 changed
files reports a gap
instead of treating missing history as low churn. Neither policy nor history
requires network access or executes candidate-branch code.

## Invariants

- Unknown and unsupported file analysis is represented in `coverage.gaps`;
  external-report omissions and failures use `report_gaps`. Neither is
  encoded as a low-risk finding.
- `evidence[].reliability` distinguishes measured facts from inferred
  heuristics; a consumer must not treat a heuristic as a measured fact.
- `evidence[].trust` distinguishes PRisk's own measurements from ingested
  external reports; external evidence never silently acquires the authority
  of a native measurement.
- `assessment.review_readiness` describes verification evidence and gaps. It
  is **never** a merge-readiness claim.
- The four `assessment` fields are never averaged into a single score.

## Compatibility

`schema_version` follows Semantic Versioning, **independently of
`tool_version`**. Check the schema independently of the tool version.

- **Major:** a field is removed or renamed, a field's type changes, an
  existing field's meaning changes, or a new assessment dimension is added.
  Adding a dimension is major because a consumer that aggregates dimensions
  would silently misread it.
- **Minor:** a field is added, or a new variant appears in one of the open
  enumerations (`mode`, `reason`, `trust`, `reliability`). Every such
  enumeration is `#[non_exhaustive]` in the Rust type, which means a consumer
  matching on it must already handle a value it does not recognize.
- **Patch:** documentation only; no change to what a correct consumer reads.

While the schema is below `1.0.0`, it may still break between minor engine
versions; that stops being true once the schema itself reaches `1.0.0`.

## History

| Version | Change |
| --- | --- |
| `0.1.0` | First defined shape. |
| `0.2.0` | Added `mode: "staged"`, comparing the index against `HEAD`. Its `head.resolved_sha` is Git's all-zero "no object" SHA because the index is not a commit. |
| `0.3.0` | Added `assessment.risk_severity` and `assessment.review_load_tier`, structured ordinal values alongside the summaries for snapshot comparison. |
| `0.4.0` | Added `reports`, `report_gaps` and `correlation_groups` for optional untrusted inputs; missing fields in older snapshots deserialize as empty. Existing assessment dimensions retain their meanings. |
