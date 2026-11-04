# Assessment snapshot

The assessment snapshot is PRisk's primary output and its public contract.
The schema is defined as Rust types in `prisk-engine::snapshot`
(`SCHEMA_VERSION = "0.3.0"`) and round-trip tested against JSON there — this
page is the narrative reference, not a duplicate source of truth.

It is **self-contained and versioned**: a consumer can interpret a snapshot
without access to the repository that produced it.

## Shape

```json
{
  "schema_version": "0.3.0",
  "tool_version": "0.0.0",
  "comparison": {
    "base": { "revision": "main", "resolved_sha": "a1b2c3…" },
    "head": { "revision": "feature/x", "resolved_sha": "d4e5f6…" },
    "merge_base": "9f8e7d…",
    "mode": "merge_base"
  },
  "configuration_fingerprint": "sha256:…",
  "analyzers": [
    { "name": "git", "version": "2.50.1" }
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

## Fields

| Field | Meaning |
| --- | --- |
| `schema_version` | This schema's own semantic version — see [Compatibility](#compatibility). |
| `tool_version` | The `prisk-engine` build that produced this snapshot. Independent of `schema_version`. |
| `comparison` | The Git revisions compared, their resolved SHAs, the merge base when used, and the comparison mode. |
| `configuration_fingerprint` | A fingerprint of the effective configuration. Two snapshots are comparable only when this, `tool_version` and every analyzer version agree. |
| `analyzers` | Every analyzer that contributed, each with its own version. |
| `coverage` | What was and was not analyzed. `gaps` is populated explicitly — never inferred from an absent finding. |
| `evidence` | Normalized evidence: source, trust level, location, metric, before/after, reliability, limitations. |
| `assessment` | The four dimensions — risk, review load, coherence, review readiness — kept separate. |
| `assessment.risk_severity` | The ordinal severity (`none`/`low`/`medium`/`high`) behind `assessment.risk.summary`, structured for comparing two snapshots without parsing prose — see [comparing snapshots](../getting-started/usage.md#comparing-snapshots-across-pr-revisions). |
| `assessment.review_load_tier` | The ordinal tier (`trivial`/`small`/`medium`/`large`/`very_large`) behind `assessment.review_load.summary`, for the same reason. |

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
Files ending
`.schema.json` are parsed as JSON and compared by structure, not whitespace;
changes under an `events/` directory are labeled event contract changes.
Newly added public declarations and schema files are flagged as changes to
review, not as proof that an existing consumer breaks. Renaming a schema file
to a non-schema extension is reported as a removed schema contract.
JSON Schema validity and consumer compatibility are **not** verified. Invalid
JSON, unsupported constructs, and parse failures produce explicit coverage
gaps, not a clean finding.
These are heuristic review signals, not proof of a breaking change.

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
during review. It names, scores, and
ranks **no contributors**. This is a churn heuristic, not evidence that a
file is defective or that an individual owns it. A shallow clone, missing
parent history, failed walk, or more than 128 changed files reports a gap
instead of treating missing history as low churn. Neither policy nor history
requires network access or executes candidate-branch code.

## Invariants

- Unknown and unsupported analysis is represented explicitly in
  `coverage.gaps`. Absence of a finding is never encoded as a low-risk
  finding.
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
`tool_version`** — a consumer should pin against the schema, not the tool.

- **Major** — a field is removed or renamed, a field's type changes, an
  existing field's meaning changes, or a new assessment dimension is added.
  Adding a dimension is major because a consumer that aggregates dimensions
  would silently misread it.
- **Minor** — a field is added, or a new variant appears in one of the open
  enumerations (`mode`, `reason`, `trust`, `reliability`). Every such
  enumeration is `#[non_exhaustive]` in the Rust type, which means a consumer
  matching on it must already handle a value it does not recognize.
- **Patch** — documentation only; no change to what a correct consumer reads.

While the schema is below `1.0.0`, it may still break between minor engine
versions; that stops being true once the schema itself reaches `1.0.0`.

## History

| Version | Change |
| --- | --- |
| `0.1.0` | First defined shape. |
| `0.2.0` | Added `mode: "staged"` — the index compared against `HEAD`. Its `head.resolved_sha` is the all-zero SHA Git itself uses for "no object," since the index is not a commit. |
| `0.3.0` | Added `assessment.risk_severity` and `assessment.review_load_tier` — structured ordinal values alongside the existing free-text summaries, so two snapshots can be compared for a material change without parsing prose. |
